//! Pure-Rust port of `videolan/vlc` `modules/video_filter/egl_pbuffer.c`.
//!
//! OpenGL filter in an EGL offscreen framebuffer (PBuffer or surfaceless
//! context) using a 4-deep Pixel Buffer Object (PBO) / Framebuffer Object (FBO)
//! ring buffer to read back rendered `RGBA` frames as `Picture` instances.
//!
//! # Upstream Provenance
//! - Source: `videolan/vlc` — `modules/video_filter/egl_pbuffer.c`
//! - Copyright (C) 2020 Videolabs
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//!   (GPL-2.0-or-later), matching upstream `videolan/vlc`.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::*;

/// Number of PBO/FBO/texture slots in the offscreen ring buffer (`BUFFER_COUNT`).
pub const BUFFER_COUNT: usize = 4;

/// FourCC chroma code for packed 8-bit RGBA (`VLC_CODEC_RGBA`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// EGL boolean constants and sentinel handles.
pub const EGL_FALSE: u32 = 0;
pub const EGL_TRUE: u32 = 1;
pub const EGL_NO_DISPLAY: usize = 0;
pub const EGL_NO_SURFACE: usize = 0;
pub const EGL_NO_CONTEXT: usize = 0;

/// EGL attribute keys and enum values used by `InitEGL` / `CreateContext`.
pub const EGL_NONE: i32 = 0x3038;
pub const EGL_BLUE_SIZE: i32 = 0x3022;
pub const EGL_GREEN_SIZE: i32 = 0x3023;
pub const EGL_RED_SIZE: i32 = 0x3024;
pub const EGL_SURFACE_TYPE: i32 = 0x3033;
pub const EGL_PBUFFER_BIT: i32 = 0x0001;
pub const EGL_RENDERABLE_TYPE: i32 = 0x3040;
pub const EGL_OPENGL_ES2_BIT: i32 = 0x0004;
pub const EGL_OPENGL_BIT: i32 = 0x0008;
pub const EGL_HEIGHT: i32 = 0x3056;
pub const EGL_WIDTH: i32 = 0x3057;
pub const EGL_CONTEXT_CLIENT_VERSION: i32 = 0x3098;
pub const EGL_OPENGL_ES_API: i32 = 0x30A0;
pub const EGL_OPENGL_API: i32 = 0x30A2;
pub const EGL_VENDOR: i32 = 0x3053;
pub const EGL_VERSION: i32 = 0x3054;
pub const EGL_EXTENSIONS: i32 = 0x3055;

/// OpenGL / GLES constants used by `egl_pbuffer.c`.
pub const GL_TEXTURE_2D: u32 = 0x0DE1;
pub const GL_UNSIGNED_BYTE: u32 = 0x1401;
pub const GL_RGBA: u32 = 0x1908;
pub const GL_PACK_ROW_LENGTH: u32 = 0x0D02;
pub const GL_PIXEL_PACK_BUFFER: u32 = 0x88EB;
pub const GL_STREAM_READ: u32 = 0x88E1;
pub const GL_MAP_READ_BIT: u32 = 0x0001;
pub const GL_FRAMEBUFFER: u32 = 0x8D40;
pub const GL_DRAW_FRAMEBUFFER: u32 = 0x8CA9;
pub const GL_COLOR_ATTACHMENT0: u32 = 0x8CE0;

/// EGL extension checked to determine whether a PBuffer surface can be omitted.
pub const EGL_KHR_SURFACELESS_CONTEXT: &str = "EGL_KHR_surfaceless_context";

/// Opaque EGL display handle (`EGLDisplay`).
pub type EglDisplay = usize;
/// Opaque EGL surface handle (`EGLSurface`).
pub type EglSurface = usize;
/// Opaque EGL context handle (`EGLContext`).
pub type EglContext = usize;
/// Opaque EGL configuration handle (`EGLConfig`).
pub type EglConfig = usize;
/// OpenGL object name (`GLuint`).
pub type GlUint = u32;

/// OpenGL API selection (`vlc_gl_t.api_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum GlApiType {
    #[default]
    OpenGl,
    OpenGlEs2,
}

/// Video picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    VFlipped,
}

/// Offscreen OpenGL context configuration (`struct vlc_gl_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlCfg {
    pub need_alpha: bool,
}

/// Video format description (`video_format_t` subset used by `egl_pbuffer`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

impl VideoFormat {
    /// Mirrors `video_format_Init(&fmt_out, chroma)`.
    pub const fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
        }
    }
}

/// Single-plane picture storage (`plane_t` / `picture_resource_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub lines: u32,
    pub pitch: u32,
}

/// Reference-counted PBO slot tracking (`struct pbo_picture_context`).
#[derive(Debug, Clone, Default)]
struct PboSlotState {
    buffer_mapping: Option<Vec<u8>>,
    rc: usize,
}

#[derive(Debug)]
struct PboRingSync {
    slots: Mutex<[PboSlotState; BUFFER_COUNT]>,
    cond: Condvar,
}

impl PboRingSync {
    fn new() -> Self {
        Self {
            slots: Mutex::new(std::array::from_fn(|_| PboSlotState::default())),
            cond: Condvar::new(),
        }
    }
}

/// RAII handle mirroring `picture_context_t` with `copy` and `destroy` hooks.
///
/// Cloning increments `rc` under the shared ring mutex; dropping decrements
/// `rc` and signals the condition variable (`picture_context_destroy`).
#[derive(Debug)]
pub struct PboPictureContext {
    index: usize,
    sync: Arc<PboRingSync>,
}

impl PboPictureContext {
    /// Returns the ring-buffer slot index owned by this context.
    pub fn slot_index(&self) -> usize {
        self.index
    }

    /// Returns the current reference count of this slot (`rc`).
    pub fn ref_count(&self) -> usize {
        let guard = self
            .sync
            .slots
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard[self.index].rc
    }
}

impl Clone for PboPictureContext {
    /// Mirrors `picture_context_copy`.
    fn clone(&self) -> Self {
        let mut guard = self
            .sync
            .slots
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard[self.index].rc += 1;
        Self {
            index: self.index,
            sync: Arc::clone(&self.sync),
        }
    }
}

impl Drop for PboPictureContext {
    /// Mirrors `picture_context_destroy`.
    fn drop(&mut self) {
        let mut guard = self
            .sync
            .slots
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        debug_assert!(guard[self.index].rc > 0);
        guard[self.index].rc = guard[self.index].rc.saturating_sub(1);
        self.sync.cond.notify_one();
    }
}

/// Output picture returned by `VlcGlPbuffer::swap_offscreen` (`picture_t`).
#[derive(Debug, Clone)]
pub struct Picture {
    pub format: VideoFormat,
    pub plane: PicturePlane,
    pub context: PboPictureContext,
}

/// Module metadata mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcModuleDescriptor {
    pub shortcut: &'static str,
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub es2_capability: &'static str,
    pub score: i32,
}

/// Descriptor for the `egl_pbuffer` module and its OpenGL ES2 submodule.
pub const EGL_PBUFFER_MODULE: VlcModuleDescriptor = VlcModuleDescriptor {
    shortcut: "egl_pbuffer",
    shortname: "egl_pbuffer",
    description: "EGL PBuffer offscreen opengl provider",
    capability: "opengl offscreen",
    es2_capability: "opengl es2 offscreen",
    score: 1,
};

/// Checks if a space-separated GL/EGL extension string contains `token`.
///
/// Mirrors `vlc_gl_StrHasToken(extensions, token)`.
pub fn vlc_gl_str_has_token(extensions: &str, token: &str) -> bool {
    if token.is_empty() {
        return false;
    }
    extensions.split(' ').any(|entry| entry == token)
}

/// Abstract EGL + OpenGL backend operations used by `VlcGlPbuffer`.
///
/// Keeping this behind a safe trait allows pure-Rust verification with an
/// in-memory backend as well as plugging in an actual platform EGL/GL bridge.
pub trait EglGlBackend {
    /// Mirrors `vlc_egl_display_New`.
    fn create_display(&mut self) -> VlcResult<EglDisplay>;

    /// Mirrors `vlc_egl_display_Delete`.
    fn delete_display(&mut self, display: EglDisplay);

    /// Mirrors `eglInitialize(display, &major, &minor)`.
    fn egl_initialize(&mut self, display: EglDisplay) -> VlcResult<(i32, i32)>;

    /// Mirrors `eglTerminate(display)`.
    fn egl_terminate(&mut self, display: EglDisplay);

    /// Mirrors `eglQueryString(display, name)`.
    fn egl_query_string(&self, display: EglDisplay, name: i32) -> Option<String>;

    /// Mirrors `eglChooseConfig(display, conf_attr, cfgv, 1, &cfgc)`.
    fn egl_choose_config(
        &mut self,
        display: EglDisplay,
        attrib_list: &[i32],
    ) -> Option<EglConfig>;

    /// Mirrors `eglCreatePbufferSurface(display, cfg, surface_attr)`.
    fn egl_create_pbuffer_surface(
        &mut self,
        display: EglDisplay,
        config: EglConfig,
        attrib_list: &[i32],
    ) -> VlcResult<EglSurface>;

    /// Mirrors `eglBindAPI(api)`.
    fn egl_bind_api(&mut self, api: i32) -> VlcResult<()>;

    /// Mirrors `eglCreateContext(display, cfg, EGL_NO_CONTEXT, ctx_attr)`.
    fn egl_create_context(
        &mut self,
        display: EglDisplay,
        config: EglConfig,
        attrib_list: &[i32],
    ) -> VlcResult<EglContext>;

    /// Mirrors `eglMakeCurrent(display, draw, read, ctx)`.
    fn egl_make_current(
        &mut self,
        display: EglDisplay,
        draw: EglSurface,
        read: EglSurface,
        context: EglContext,
    ) -> VlcResult<()>;

    /// Mirrors `eglGetProcAddress(procname)`.
    fn egl_get_proc_address(&self, proc_name: &str) -> Option<usize>;

    /// Mirrors `vlc_gl_api_Init`.
    fn gl_api_init(&mut self, api_type: GlApiType) -> VlcResult<()>;

    /// Mirrors `vt->GenBuffers(count, out)`.
    fn gl_gen_buffers(&mut self, count: usize) -> Vec<GlUint>;

    /// Mirrors `vt->GenFramebuffers(count, out)`.
    fn gl_gen_framebuffers(&mut self, count: usize) -> Vec<GlUint>;

    /// Mirrors `vt->GenTextures(count, out)`.
    fn gl_gen_textures(&mut self, count: usize) -> Vec<GlUint>;

    /// Mirrors `vt->DeleteBuffers(count, ids)`.
    fn gl_delete_buffers(&mut self, buffers: &[GlUint]);

    /// Mirrors `vt->DeleteFramebuffers(count, ids)`.
    fn gl_delete_framebuffers(&mut self, framebuffers: &[GlUint]);

    /// Mirrors `vt->DeleteTextures(count, ids)`.
    fn gl_delete_textures(&mut self, textures: &[GlUint]);

    /// Mirrors `vt->BindBuffer(target, buffer)`.
    fn gl_bind_buffer(&mut self, target: u32, buffer: GlUint);

    /// Mirrors `vt->BufferData(target, size, NULL, usage)`.
    fn gl_buffer_data(&mut self, target: u32, size: usize, usage: u32);

    /// Mirrors `vt->BindFramebuffer(target, framebuffer)`.
    fn gl_bind_framebuffer(&mut self, target: u32, framebuffer: GlUint);

    /// Mirrors `vt->BindTexture(target, texture)`.
    fn gl_bind_texture(&mut self, target: u32, texture: GlUint);

    /// Mirrors `vt->TexImage2D(...)`.
    fn gl_tex_image_2d(
        &mut self,
        target: u32,
        level: i32,
        internal_format: u32,
        width: u32,
        height: u32,
        border: i32,
        format: u32,
        pixel_type: u32,
    );

    /// Mirrors `vt->FramebufferTexture2D(...)`.
    fn gl_framebuffer_texture_2d(
        &mut self,
        target: u32,
        attachment: u32,
        tex_target: u32,
        texture: GlUint,
        level: i32,
    );

    /// Mirrors `vt->UnmapBuffer(target)`.
    fn gl_unmap_buffer(&mut self, target: u32);

    /// Mirrors `vt->ReadPixels(x, y, width, height, format, type, 0)`.
    fn gl_read_pixels(
        &mut self,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        format: u32,
        pixel_type: u32,
    );

    /// Mirrors `vt->MapBufferRange(target, offset, length, access)`.
    fn gl_map_buffer_range(
        &mut self,
        target: u32,
        offset: usize,
        length: usize,
        access: u32,
    ) -> VlcResult<Vec<u8>>;

    /// Mirrors `vt->GetIntegerv(pname, &val)`.
    fn gl_get_integerv(&self, pname: u32) -> i32;
}

/// Deterministic in-memory software EGL/GL backend for pure-Rust execution & tests.
#[derive(Debug, Clone)]
pub struct SimulatedEglGlBackend {
    pub extensions: String,
    pub version: String,
    pub vendor: String,
    pub supported_client_versions: Vec<i32>,
    pub fail_choose_config: bool,
    pub fail_create_pbuffer: bool,
    pub fail_gl_api_init: bool,

    next_id: u32,
    display_alive: bool,
    initialized: bool,
    bound_api: Option<i32>,
    active_context: EglContext,
    active_draw_surface: EglSurface,
    active_read_surface: EglSurface,
    last_config_attribs: Vec<i32>,
    last_surface_attribs: Vec<i32>,

    bound_pbo: GlUint,
    bound_fbo: GlUint,
    bound_draw_fbo: GlUint,
    bound_tex: GlUint,
    pbos: HashMap<GlUint, Vec<u8>>,
    fbos: HashMap<GlUint, Option<GlUint>>,
    textures: HashMap<GlUint, (u32, u32)>,
    mapped_pbos: HashMap<GlUint, bool>,
    pub frame_seed: u8,
    pub proc_table: HashMap<String, usize>,
}

impl Default for SimulatedEglGlBackend {
    fn default() -> Self {
        let mut proc_table = HashMap::new();
        proc_table.insert("glReadPixels".to_string(), 0x1001);
        proc_table.insert("glMapBufferRange".to_string(), 0x1002);
        Self {
            extensions: EGL_KHR_SURFACELESS_CONTEXT.to_string(),
            version: "1.5 Simulated".to_string(),
            vendor: "MediaStrike".to_string(),
            supported_client_versions: vec![3, 2],
            fail_choose_config: false,
            fail_create_pbuffer: false,
            fail_gl_api_init: false,
            next_id: 1,
            display_alive: false,
            initialized: false,
            bound_api: None,
            active_context: EGL_NO_CONTEXT,
            active_draw_surface: EGL_NO_SURFACE,
            active_read_surface: EGL_NO_SURFACE,
            last_config_attribs: Vec::new(),
            last_surface_attribs: Vec::new(),
            bound_pbo: 0,
            bound_fbo: 0,
            bound_draw_fbo: 0,
            bound_tex: 0,
            pbos: HashMap::new(),
            fbos: HashMap::new(),
            textures: HashMap::new(),
            mapped_pbos: HashMap::new(),
            frame_seed: 0x20,
            proc_table,
        }
    }
}

impl SimulatedEglGlBackend {
    fn alloc_id(&mut self) -> GlUint {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    /// Returns the last EGL config attribute list passed to `eglChooseConfig`.
    pub fn last_config_attribs(&self) -> &[i32] {
        &self.last_config_attribs
    }

    /// Returns the last PBuffer surface attribute list passed to `eglCreatePbufferSurface`.
    pub fn last_surface_attribs(&self) -> &[i32] {
        &self.last_surface_attribs
    }

    /// Returns currently live PBO, FBO, and texture counts.
    pub fn live_object_counts(&self) -> (usize, usize, usize) {
        (self.pbos.len(), self.fbos.len(), self.textures.len())
    }

    /// Returns the currently bound `GL_DRAW_FRAMEBUFFER`.
    pub fn bound_draw_framebuffer(&self) -> GlUint {
        self.bound_draw_fbo
    }
}

impl EglGlBackend for SimulatedEglGlBackend {
    fn create_display(&mut self) -> VlcResult<EglDisplay> {
        self.display_alive = true;
        Ok(1)
    }

    fn delete_display(&mut self, display: EglDisplay) {
        if display != EGL_NO_DISPLAY {
            self.display_alive = false;
        }
    }

    fn egl_initialize(&mut self, display: EglDisplay) -> VlcResult<(i32, i32)> {
        if display == EGL_NO_DISPLAY || !self.display_alive {
            return Err(VlcError::Generic("invalid EGL display".into()));
        }
        self.initialized = true;
        Ok((1, 5))
    }

    fn egl_terminate(&mut self, _display: EglDisplay) {
        self.initialized = false;
        self.active_context = EGL_NO_CONTEXT;
        self.active_draw_surface = EGL_NO_SURFACE;
        self.active_read_surface = EGL_NO_SURFACE;
    }

    fn egl_query_string(&self, _display: EglDisplay, name: i32) -> Option<String> {
        match name {
            EGL_VERSION => Some(self.version.clone()),
            EGL_VENDOR => Some(self.vendor.clone()),
            EGL_EXTENSIONS => Some(self.extensions.clone()),
            _ => None,
        }
    }

    fn egl_choose_config(
        &mut self,
        _display: EglDisplay,
        attrib_list: &[i32],
    ) -> Option<EglConfig> {
        self.last_config_attribs = attrib_list.to_vec();
        if self.fail_choose_config {
            None
        } else {
            Some(1)
        }
    }

    fn egl_create_pbuffer_surface(
        &mut self,
        _display: EglDisplay,
        _config: EglConfig,
        attrib_list: &[i32],
    ) -> VlcResult<EglSurface> {
        self.last_surface_attribs = attrib_list.to_vec();
        if self.fail_create_pbuffer {
            Ok(EGL_NO_SURFACE)
        } else {
            Ok(self.alloc_id() as usize)
        }
    }

    fn egl_bind_api(&mut self, api: i32) -> VlcResult<()> {
        if api == EGL_OPENGL_API || api == EGL_OPENGL_ES_API {
            self.bound_api = Some(api);
            Ok(())
        } else {
            Err(VlcError::InvalidArg("unsupported EGL API".into()))
        }
    }

    fn egl_create_context(
        &mut self,
        _display: EglDisplay,
        _config: EglConfig,
        attrib_list: &[i32],
    ) -> VlcResult<EglContext> {
        let version = attrib_list
            .chunks_exact(2)
            .find_map(|pair| {
                if pair[0] == EGL_CONTEXT_CLIENT_VERSION {
                    Some(pair[1])
                } else {
                    None
                }
            })
            .unwrap_or(0);
        if self.supported_client_versions.contains(&version) {
            Ok(self.alloc_id() as usize)
        } else {
            Ok(EGL_NO_CONTEXT)
        }
    }

    fn egl_make_current(
        &mut self,
        display: EglDisplay,
        draw: EglSurface,
        read: EglSurface,
        context: EglContext,
    ) -> VlcResult<()> {
        if display == EGL_NO_DISPLAY || !self.initialized {
            return Err(VlcError::Generic("EGL not initialized".into()));
        }
        self.active_draw_surface = draw;
        self.active_read_surface = read;
        self.active_context = context;
        Ok(())
    }

    fn egl_get_proc_address(&self, proc_name: &str) -> Option<usize> {
        self.proc_table.get(proc_name).copied()
    }

    fn gl_api_init(&mut self, _api_type: GlApiType) -> VlcResult<()> {
        if self.fail_gl_api_init {
            Err(VlcError::Generic("failed to initialize gl_api".into()))
        } else {
            Ok(())
        }
    }

    fn gl_gen_buffers(&mut self, count: usize) -> Vec<GlUint> {
        (0..count)
            .map(|_| {
                let id = self.alloc_id();
                self.pbos.insert(id, Vec::new());
                id
            })
            .collect()
    }

    fn gl_gen_framebuffers(&mut self, count: usize) -> Vec<GlUint> {
        (0..count)
            .map(|_| {
                let id = self.alloc_id();
                self.fbos.insert(id, None);
                id
            })
            .collect()
    }

    fn gl_gen_textures(&mut self, count: usize) -> Vec<GlUint> {
        (0..count)
            .map(|_| {
                let id = self.alloc_id();
                self.textures.insert(id, (0, 0));
                id
            })
            .collect()
    }

    fn gl_delete_buffers(&mut self, buffers: &[GlUint]) {
        for id in buffers {
            self.pbos.remove(id);
            self.mapped_pbos.remove(id);
        }
    }

    fn gl_delete_framebuffers(&mut self, framebuffers: &[GlUint]) {
        for id in framebuffers {
            self.fbos.remove(id);
        }
    }

    fn gl_delete_textures(&mut self, textures: &[GlUint]) {
        for id in textures {
            self.textures.remove(id);
        }
    }

    fn gl_bind_buffer(&mut self, target: u32, buffer: GlUint) {
        if target == GL_PIXEL_PACK_BUFFER {
            self.bound_pbo = buffer;
        }
    }

    fn gl_buffer_data(&mut self, target: u32, size: usize, _usage: u32) {
        if target == GL_PIXEL_PACK_BUFFER
            && let Some(buf) = self.pbos.get_mut(&self.bound_pbo)
        {
            buf.resize(size, 0);
        }
    }

    fn gl_bind_framebuffer(&mut self, target: u32, framebuffer: GlUint) {
        match target {
            GL_FRAMEBUFFER => {
                self.bound_fbo = framebuffer;
                self.bound_draw_fbo = framebuffer;
            }
            GL_DRAW_FRAMEBUFFER => {
                self.bound_draw_fbo = framebuffer;
            }
            _ => {}
        }
    }

    fn gl_bind_texture(&mut self, target: u32, texture: GlUint) {
        if target == GL_TEXTURE_2D {
            self.bound_tex = texture;
        }
    }

    fn gl_tex_image_2d(
        &mut self,
        target: u32,
        _level: i32,
        _internal_format: u32,
        width: u32,
        height: u32,
        _border: i32,
        _format: u32,
        _pixel_type: u32,
    ) {
        if target == GL_TEXTURE_2D
            && let Some(dims) = self.textures.get_mut(&self.bound_tex)
        {
            *dims = (width, height);
        }
    }

    fn gl_framebuffer_texture_2d(
        &mut self,
        target: u32,
        attachment: u32,
        tex_target: u32,
        texture: GlUint,
        _level: i32,
    ) {
        if target == GL_FRAMEBUFFER
            && attachment == GL_COLOR_ATTACHMENT0
            && tex_target == GL_TEXTURE_2D
            && let Some(slot) = self.fbos.get_mut(&self.bound_fbo)
        {
            *slot = Some(texture);
        }
    }

    fn gl_unmap_buffer(&mut self, target: u32) {
        if target == GL_PIXEL_PACK_BUFFER {
            self.mapped_pbos.insert(self.bound_pbo, false);
        }
    }

    fn gl_read_pixels(
        &mut self,
        _x: i32,
        _y: i32,
        width: u32,
        height: u32,
        _format: u32,
        _pixel_type: u32,
    ) {
        let byte_len = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);
        let fill = self.frame_seed;
        self.frame_seed = self.frame_seed.wrapping_add(1);
        if let Some(buf) = self.pbos.get_mut(&self.bound_pbo) {
            buf.resize(byte_len, fill);
            buf.fill(fill);
        }
    }

    fn gl_map_buffer_range(
        &mut self,
        target: u32,
        offset: usize,
        length: usize,
        _access: u32,
    ) -> VlcResult<Vec<u8>> {
        if target != GL_PIXEL_PACK_BUFFER {
            return Err(VlcError::InvalidArg("expected GL_PIXEL_PACK_BUFFER".into()));
        }
        let buf = self
            .pbos
            .get(&self.bound_pbo)
            .ok_or_else(|| VlcError::Generic("no PBO bound".into()))?;
        let end = offset.saturating_add(length);
        if end > buf.len() {
            return Err(VlcError::InvalidArg("MapBufferRange out of bounds".into()));
        }
        self.mapped_pbos.insert(self.bound_pbo, true);
        Ok(buf[offset..end].to_vec())
    }

    fn gl_get_integerv(&self, pname: u32) -> i32 {
        match pname {
            GL_PACK_ROW_LENGTH => 0,
            _ => 0,
        }
    }
}

/// EGL PBuffer offscreen OpenGL provider (`struct vlc_gl_pbuffer` + `vlc_gl_t`).
#[derive(Debug)]
pub struct VlcGlPbuffer<B: EglGlBackend> {
    backend: B,
    sync: Arc<PboRingSync>,
    api_type: GlApiType,
    fmt_out: VideoFormat,
    offscreen_chroma_out: VlcFourcc,
    orientation: VideoOrientation,

    current_flip: usize,
    pixelbuffers: [GlUint; BUFFER_COUNT],
    framebuffers: [GlUint; BUFFER_COUNT],
    textures: [GlUint; BUFFER_COUNT],

    display: EglDisplay,
    surface: EglSurface,
    context: EglContext,
    current: bool,
    closed: bool,
}

impl<B: EglGlBackend> VlcGlPbuffer<B> {
    /// Opens and initializes the offscreen EGL PBuffer OpenGL provider.
    ///
    /// Mirrors `Open(vlc_gl_t *gl, unsigned width, unsigned height, const struct vlc_gl_cfg *gl_cfg)`.
    pub fn open(
        mut backend: B,
        api_type: GlApiType,
        width: u32,
        height: u32,
        gl_cfg: &VlcGlCfg,
    ) -> VlcResult<Self> {
        if gl_cfg.need_alpha {
            return Err(VlcError::Unsupported("Cannot support alpha yet".into()));
        }

        let mut fmt_out = VideoFormat::init(VLC_CODEC_RGBA);
        fmt_out.width = width;
        fmt_out.visible_width = width;
        fmt_out.height = height;
        fmt_out.visible_height = height;

        let (display, surface, context) = Self::init_egl(&mut backend, api_type, width, height)?;

        if let Err(err) = backend.egl_make_current(display, surface, surface, context) {
            backend.egl_terminate(display);
            backend.delete_display(display);
            return Err(err);
        }

        if let Err(err) = backend.gl_api_init(api_type) {
            let _ = backend.egl_make_current(display, surface, surface, EGL_NO_CONTEXT);
            backend.egl_terminate(display);
            backend.delete_display(display);
            return Err(err);
        }

        let pbos = backend.gl_gen_buffers(BUFFER_COUNT);
        let fbos = backend.gl_gen_framebuffers(BUFFER_COUNT);
        let texs = backend.gl_gen_textures(BUFFER_COUNT);
        if pbos.len() != BUFFER_COUNT || fbos.len() != BUFFER_COUNT || texs.len() != BUFFER_COUNT {
            backend.gl_delete_buffers(&pbos);
            backend.gl_delete_framebuffers(&fbos);
            backend.gl_delete_textures(&texs);
            let _ = backend.egl_make_current(display, surface, surface, EGL_NO_CONTEXT);
            backend.egl_terminate(display);
            backend.delete_display(display);
            return Err(VlcError::Generic("failed to allocate GL ring objects".into()));
        }

        let pixelbuffers: [GlUint; BUFFER_COUNT] = [pbos[0], pbos[1], pbos[2], pbos[3]];
        let framebuffers: [GlUint; BUFFER_COUNT] = [fbos[0], fbos[1], fbos[2], fbos[3]];
        let textures: [GlUint; BUFFER_COUNT] = [texs[0], texs[1], texs[2], texs[3]];

        let byte_size = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);

        for i in 0..BUFFER_COUNT {
            backend.gl_bind_buffer(GL_PIXEL_PACK_BUFFER, pixelbuffers[i]);
            backend.gl_buffer_data(GL_PIXEL_PACK_BUFFER, byte_size, GL_STREAM_READ);
            backend.gl_bind_framebuffer(GL_FRAMEBUFFER, framebuffers[i]);
            backend.gl_bind_texture(GL_TEXTURE_2D, textures[i]);
            backend.gl_tex_image_2d(
                GL_TEXTURE_2D,
                0,
                GL_RGBA,
                width,
                height,
                0,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
            );
            backend.gl_framebuffer_texture_2d(
                GL_FRAMEBUFFER,
                GL_COLOR_ATTACHMENT0,
                GL_TEXTURE_2D,
                textures[i],
                0,
            );
        }

        let mut instance = Self {
            backend,
            sync: Arc::new(PboRingSync::new()),
            api_type,
            fmt_out,
            offscreen_chroma_out: VLC_CODEC_RGBA,
            orientation: VideoOrientation::VFlipped,
            current_flip: BUFFER_COUNT - 1,
            pixelbuffers,
            framebuffers,
            textures,
            display,
            surface,
            context,
            current: false,
            closed: false,
        };

        instance.bind_draw_framebuffer();
        instance
            .backend
            .egl_make_current(display, surface, surface, EGL_NO_CONTEXT)?;

        Ok(instance)
    }

    fn create_context(
        backend: &mut B,
        display: EglDisplay,
        cfg: EglConfig,
        client_version: i32,
    ) -> VlcResult<EglContext> {
        let ctx_attr = [EGL_CONTEXT_CLIENT_VERSION, client_version, EGL_NONE];
        backend.egl_create_context(display, cfg, &ctx_attr)
    }

    /// Mirrors `InitEGL(vlc_gl_t *gl, int opengl_api, unsigned width, unsigned height)`.
    fn init_egl(
        backend: &mut B,
        opengl_api: GlApiType,
        width: u32,
        height: u32,
    ) -> VlcResult<(EglDisplay, EglSurface, EglContext)> {
        let display = backend.create_display()?;
        if display == EGL_NO_DISPLAY {
            return Err(VlcError::Generic("EGL_NO_DISPLAY".into()));
        }

        if let Err(err) = backend.egl_initialize(display) {
            backend.delete_display(display);
            return Err(err);
        }

        let extensions = backend
            .egl_query_string(display, EGL_EXTENSIONS)
            .unwrap_or_default();
        let need_surface = !vlc_gl_str_has_token(&extensions, EGL_KHR_SURFACELESS_CONTEXT);

        let renderable_type = match opengl_api {
            GlApiType::OpenGl => EGL_OPENGL_BIT,
            GlApiType::OpenGlEs2 => EGL_OPENGL_ES2_BIT,
        };

        let conf_attr_surface = [
            EGL_RED_SIZE,
            8,
            EGL_GREEN_SIZE,
            8,
            EGL_BLUE_SIZE,
            8,
            EGL_RENDERABLE_TYPE,
            renderable_type,
            EGL_SURFACE_TYPE,
            EGL_PBUFFER_BIT,
            EGL_NONE,
        ];
        let conf_attr_surfaceless = [EGL_RENDERABLE_TYPE, renderable_type, EGL_NONE];
        let conf_attr: &[i32] = if need_surface {
            &conf_attr_surface
        } else {
            &conf_attr_surfaceless
        };

        let cfg = match backend.egl_choose_config(display, conf_attr) {
            Some(c) => c,
            None => {
                backend.egl_terminate(display);
                backend.delete_display(display);
                return Err(VlcError::Generic("cannot choose EGL configuration".into()));
            }
        };

        let surface = if need_surface {
            let surface_attr = [EGL_WIDTH, width as i32, EGL_HEIGHT, height as i32, EGL_NONE];
            match backend.egl_create_pbuffer_surface(display, cfg, &surface_attr) {
                Ok(s) if s != EGL_NO_SURFACE => s,
                _ => {
                    backend.egl_terminate(display);
                    backend.delete_display(display);
                    return Err(VlcError::Generic("cannot create EGL window surface".into()));
                }
            }
        } else {
            EGL_NO_SURFACE
        };

        let egl_api = match opengl_api {
            GlApiType::OpenGlEs2 => EGL_OPENGL_ES_API,
            GlApiType::OpenGl => EGL_OPENGL_API,
        };
        if backend.egl_bind_api(egl_api).is_err() {
            backend.egl_terminate(display);
            backend.delete_display(display);
            return Err(VlcError::Generic("cannot bind EGL OPENGL API".into()));
        }

        let ctx3 = Self::create_context(backend, display, cfg, 3)?;
        let context = if ctx3 != EGL_NO_CONTEXT {
            ctx3
        } else {
            let ctx2 = Self::create_context(backend, display, cfg, 2)?;
            if ctx2 != EGL_NO_CONTEXT {
                ctx2
            } else {
                backend.egl_terminate(display);
                backend.delete_display(display);
                return Err(VlcError::Generic("cannot create EGL context".into()));
            }
        };

        Ok((display, surface, context))
    }

    /// Mirrors `MakeCurrent(vlc_gl_t *gl)`.
    pub fn make_current(&mut self) -> VlcResult<()> {
        if self.current {
            return Err(VlcError::InvalidArg("EGL context is already current".into()));
        }
        self.backend.egl_make_current(
            self.display,
            self.surface,
            self.surface,
            self.context,
        )?;
        self.current = true;
        self.backend
            .gl_bind_buffer(GL_PIXEL_PACK_BUFFER, self.pixelbuffers[self.current_flip]);
        self.backend
            .gl_bind_framebuffer(GL_FRAMEBUFFER, self.framebuffers[self.current_flip]);
        Ok(())
    }

    /// Mirrors `ReleaseCurrent(vlc_gl_t *gl)`.
    pub fn release_current(&mut self) -> VlcResult<()> {
        if !self.current {
            return Err(VlcError::InvalidArg("EGL context is not current".into()));
        }
        self.backend.egl_make_current(
            self.display,
            EGL_NO_SURFACE,
            EGL_NO_SURFACE,
            EGL_NO_CONTEXT,
        )?;
        self.current = false;
        Ok(())
    }

    /// Mirrors `GetSymbol(vlc_gl_t *gl, const char *procname)`.
    pub fn get_proc_address(&self, proc_name: &str) -> Option<usize> {
        self.backend.egl_get_proc_address(proc_name)
    }

    /// Mirrors `BindDrawFramebuffer(struct vlc_gl_pbuffer *sys)`.
    fn bind_draw_framebuffer(&mut self) {
        self.backend
            .gl_bind_framebuffer(GL_DRAW_FRAMEBUFFER, self.framebuffers[self.current_flip]);
    }

    /// Mirrors `UpdateBuffer(vlc_gl_t *gl)` — acquires the first slot with `rc == 0`.
    fn update_buffer(&mut self) {
        let mut guard = self
            .sync
            .slots
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let index = loop {
            if let Some(idx) = (0..BUFFER_COUNT).find(|&idx| guard[idx].rc == 0) {
                break idx;
            }
            guard = self
                .sync
                .cond
                .wait(guard)
                .unwrap_or_else(|poisoned| poisoned.into_inner());
        };
        drop(guard);

        self.current_flip = index;
        self.bind_draw_framebuffer();
    }

    /// Reads the current framebuffer into its PBO, flips to a free slot, and returns a `Picture`.
    ///
    /// Mirrors `Swap(vlc_gl_t *gl)`.
    pub fn swap_offscreen(&mut self) -> VlcResult<Picture> {
        let was_current = self.current;
        if !was_current {
            self.backend.egl_make_current(
                self.display,
                self.surface,
                self.surface,
                self.context,
            )?;
        }

        let slot = self.current_flip;
        self.backend
            .gl_bind_buffer(GL_PIXEL_PACK_BUFFER, self.pixelbuffers[slot]);
        self.backend
            .gl_bind_framebuffer(GL_FRAMEBUFFER, self.framebuffers[slot]);

        {
            let mut guard = self
                .sync
                .slots
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if guard[slot].buffer_mapping.is_some() {
                self.backend.gl_unmap_buffer(GL_PIXEL_PACK_BUFFER);
                guard[slot].buffer_mapping = None;
            }
        }

        let width = self.fmt_out.visible_width;
        let height = self.fmt_out.visible_height;
        self.backend
            .gl_read_pixels(0, 0, width, height, GL_RGBA, GL_UNSIGNED_BYTE);

        let byte_len = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(4);
        let mapped_res = self.backend.gl_map_buffer_range(
            GL_PIXEL_PACK_BUFFER,
            0,
            byte_len,
            GL_MAP_READ_BIT,
        );

        let pixels = match mapped_res {
            Ok(data) => data,
            Err(err) => {
                if !was_current {
                    let _ = self.backend.egl_make_current(
                        self.display,
                        EGL_NO_SURFACE,
                        EGL_NO_SURFACE,
                        EGL_NO_CONTEXT,
                    );
                }
                return Err(err);
            }
        };

        let _pack_row_length = self.backend.gl_get_integerv(GL_PACK_ROW_LENGTH);
        let stride = width;

        {
            let mut guard = self
                .sync
                .slots
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            guard[slot].buffer_mapping = Some(pixels.clone());
            guard[slot].rc += 1;
        }

        let context = PboPictureContext {
            index: slot,
            sync: Arc::clone(&self.sync),
        };

        self.update_buffer();

        if !was_current {
            self.backend.egl_make_current(
                self.display,
                EGL_NO_SURFACE,
                EGL_NO_SURFACE,
                EGL_NO_CONTEXT,
            )?;
        }

        Ok(Picture {
            format: self.fmt_out,
            plane: PicturePlane {
                pixels,
                lines: height,
                pitch: stride.saturating_mul(4),
            },
            context,
        })
    }

    /// Destroys GL buffers/framebuffers/textures and terminates the EGL display.
    ///
    /// Mirrors `Close(vlc_gl_t *gl)`.
    pub fn close(&mut self) -> VlcResult<()> {
        if self.closed {
            return Ok(());
        }
        self.make_current()?;
        self.backend.gl_delete_buffers(&self.pixelbuffers);
        self.backend.gl_delete_framebuffers(&self.framebuffers);
        self.backend.gl_delete_textures(&self.textures);
        self.release_current()?;

        self.backend.egl_terminate(self.display);
        self.backend.delete_display(self.display);
        self.closed = true;
        Ok(())
    }

    /// Returns the configured OpenGL API type.
    pub fn api_type(&self) -> GlApiType {
        self.api_type
    }

    /// Returns the output video format (`fmt_out`).
    pub fn format_out(&self) -> VideoFormat {
        self.fmt_out
    }

    /// Returns `offscreen_chroma_out` (`VLC_CODEC_RGBA`).
    pub fn offscreen_chroma_out(&self) -> VlcFourcc {
        self.offscreen_chroma_out
    }

    /// Returns the output orientation (`VideoOrientation::VFlipped`).
    pub fn orientation(&self) -> VideoOrientation {
        self.orientation
    }

    /// Returns the active ring-buffer index (`current_flip`).
    pub fn current_flip(&self) -> usize {
        self.current_flip
    }

    /// Returns whether the EGL context is currently bound (`current`).
    pub fn is_current(&self) -> bool {
        self.current
    }

    /// Returns the created `EGLSurface` (`EGL_NO_SURFACE` when surfaceless).
    pub fn surface(&self) -> EglSurface {
        self.surface
    }

    /// Returns a shared reference to the underlying backend.
    pub fn backend(&self) -> &B {
        &self.backend
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    #[test]
    fn test_module_descriptor_and_alpha_rejection() {
        assert_eq!(BUFFER_COUNT, 4);
        assert_eq!(VLC_CODEC_RGBA, VlcFourcc::from_bytes(*b"RGBA"));
        assert_eq!(EGL_PBUFFER_MODULE.shortcut, "egl_pbuffer");
        assert_eq!(EGL_PBUFFER_MODULE.capability, "opengl offscreen");
        assert_eq!(EGL_PBUFFER_MODULE.es2_capability, "opengl es2 offscreen");
        assert_eq!(EGL_PBUFFER_MODULE.score, 1);

        let backend = SimulatedEglGlBackend::default();
        let err = VlcGlPbuffer::open(
            backend,
            GlApiType::OpenGl,
            640,
            480,
            &VlcGlCfg { need_alpha: true },
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn test_str_has_token_and_init_egl_surfaceless_vs_pbuffer() {
        assert!(vlc_gl_str_has_token(
            "EGL_EXT_base EGL_KHR_surfaceless_context EGL_KHR_image",
            EGL_KHR_SURFACELESS_CONTEXT
        ));
        assert!(!vlc_gl_str_has_token(
            "EGL_KHR_surfaceless_context_v2",
            EGL_KHR_SURFACELESS_CONTEXT
        ));
        assert!(!vlc_gl_str_has_token("", EGL_KHR_SURFACELESS_CONTEXT));
        assert!(!vlc_gl_str_has_token("EGL_KHR_surfaceless_context", ""));

        // Surfaceless mode omits PBuffer surface and EGL_SURFACE_TYPE attribute.
        let pbuf_surfaceless = VlcGlPbuffer::open(
            SimulatedEglGlBackend::default(),
            GlApiType::OpenGl,
            320,
            240,
            &VlcGlCfg::default(),
        )
        .unwrap();
        assert_eq!(pbuf_surfaceless.surface(), EGL_NO_SURFACE);
        assert_eq!(pbuf_surfaceless.orientation(), VideoOrientation::VFlipped);
        assert_eq!(pbuf_surfaceless.offscreen_chroma_out(), VLC_CODEC_RGBA);
        assert_eq!(pbuf_surfaceless.current_flip(), BUFFER_COUNT - 1);
        assert!(
            !pbuf_surfaceless
                .backend()
                .last_config_attribs()
                .contains(&EGL_SURFACE_TYPE)
        );

        // Without EGL_KHR_surfaceless_context, creates a PBuffer surface and falls back GL 3 -> 2.
        let mut pbuffer_backend = SimulatedEglGlBackend::default();
        pbuffer_backend.extensions = "EGL_KHR_image".to_string();
        pbuffer_backend.supported_client_versions = vec![2];
        let mut pbuf = VlcGlPbuffer::open(
            pbuffer_backend,
            GlApiType::OpenGlEs2,
            128,
            64,
            &VlcGlCfg::default(),
        )
        .unwrap();
        assert_ne!(pbuf.surface(), EGL_NO_SURFACE);
        assert_eq!(
            pbuf.backend().last_surface_attribs(),
            &[EGL_WIDTH, 128, EGL_HEIGHT, 64, EGL_NONE]
        );
        assert_eq!(pbuf.get_proc_address("glReadPixels"), Some(0x1001));
        assert_eq!(pbuf.backend().live_object_counts(), (4, 4, 4));
        pbuf.close().unwrap();
        assert_eq!(pbuf.backend().live_object_counts(), (0, 0, 0));
    }

    #[test]
    fn test_pbo_ring_swap_flip_and_refcount_reuse() {
        let mut pbuf = VlcGlPbuffer::open(
            SimulatedEglGlBackend::default(),
            GlApiType::OpenGl,
            16,
            8,
            &VlcGlCfg::default(),
        )
        .unwrap();

        pbuf.make_current().unwrap();
        assert!(pbuf.is_current());

        // Starts at slot 3; first swap writes slot 3 and flips to first free slot 0.
        let pic0 = pbuf.swap_offscreen().unwrap();
        assert_eq!(pic0.context.slot_index(), 3);
        assert_eq!(pic0.context.ref_count(), 1);
        assert_eq!(pic0.plane.lines, 8);
        assert_eq!(pic0.plane.pitch, 16 * 4);
        assert_eq!(pic0.plane.pixels.len(), 16 * 8 * 4);
        assert_eq!(pbuf.current_flip(), 0);

        // Clone increments refcount (picture_context_copy).
        let pic0_clone = pic0.clone();
        assert_eq!(pic0.context.ref_count(), 2);

        let pic1 = pbuf.swap_offscreen().unwrap();
        assert_eq!(pic1.context.slot_index(), 0);
        assert_eq!(pbuf.current_flip(), 1);

        // Drop pic1 -> slot 0 becomes free again (rc == 0) and is picked next.
        drop(pic1);
        let pic2 = pbuf.swap_offscreen().unwrap();
        assert_eq!(pic2.context.slot_index(), 1);
        assert_eq!(pbuf.current_flip(), 0);

        drop(pic0_clone);
        assert_eq!(pic0.context.ref_count(), 1);
        drop(pic0);
        drop(pic2);

        pbuf.release_current().unwrap();
        assert!(!pbuf.is_current());
        pbuf.close().unwrap();
    }

    #[test]
    fn test_update_buffer_unblocks_when_picture_context_destroyed() {
        let mut pbuf = VlcGlPbuffer::open(
            SimulatedEglGlBackend::default(),
            GlApiType::OpenGl,
            4,
            4,
            &VlcGlCfg::default(),
        )
        .unwrap();

        // Hold 3 slots (3, 0, 1) and keep 1 slot (2) for the 4th swap.
        let p0 = pbuf.swap_offscreen().unwrap();
        let p1 = pbuf.swap_offscreen().unwrap();
        let p2 = pbuf.swap_offscreen().unwrap();
        assert_eq!(pbuf.current_flip(), 2);

        // Release slot 3 (`p0`) from another thread while the 4th swap enters update_buffer.
        let handle = thread::spawn(move || {
            thread::yield_now();
            drop(p0);
        });

        let p3 = pbuf.swap_offscreen().unwrap();
        handle.join().unwrap();

        assert_eq!(p3.context.slot_index(), 2);
        assert_eq!(pbuf.current_flip(), 3);

        drop(p1);
        drop(p2);
        drop(p3);
        pbuf.close().unwrap();
    }
}
