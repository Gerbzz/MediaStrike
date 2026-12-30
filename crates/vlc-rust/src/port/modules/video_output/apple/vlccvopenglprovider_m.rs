//! Pure-Rust port of `videolan/vlc` `modules/video_output/apple/VLCCVOpenGLProvider.m`.
//!
//! Original work:
//! - File: `modules/video_output/apple/VLCCVOpenGLProvider.m`
//! - Copyright (C) 2021 Videolabs (Author: Alexandre Janniaux)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Provides an offscreen OpenGL / OpenGL ES 2 provider backed by CoreVideo
//! `CVPixelBuffer` (`IOSurface`-backed) buffers and FBOs for both iOS/tvOS
//! (`EAGLContext` + `GL_TEXTURE_2D`) and macOS (`CGLContextObj` +
//! `GL_TEXTURE_RECTANGLE`).

use std::collections::{BTreeMap, HashMap, VecDeque};

use crate::prelude::*;

/// Number of CVPixelBuffer-backed pictures/FBOs managed in the provider pool (`BUFFER_COUNT`).
pub const BUFFER_COUNT: usize = 3;

/// OpenGL `GL_TEXTURE_RECTANGLE` target (`0x84F5`), used on macOS `CVOpenGLTextureCache`.
pub const GL_TEXTURE_RECTANGLE: u32 = 0x84F5;
/// OpenGL `GL_TEXTURE_2D` target (`0x0DE1`), used on iOS/tvOS `CVOpenGLESTextureCache`.
pub const GL_TEXTURE_2D: u32 = 0x0DE1;
/// OpenGL `GL_RGBA` internal format (`0x1908`).
pub const GL_RGBA: u32 = 0x1908;
/// OpenGL `GL_BGRA` native pixel format (`0x80E1`).
pub const GL_BGRA: u32 = 0x80E1;
/// OpenGL `GL_UNSIGNED_BYTE` pixel data type (`0x1401`).
pub const GL_UNSIGNED_BYTE: u32 = 0x1401;
/// OpenGL `GL_FRAMEBUFFER` binding target (`0x8D40`).
pub const GL_FRAMEBUFFER: u32 = 0x8D40;
/// OpenGL `GL_COLOR_ATTACHMENT0` attachment point (`0x8CE0`).
pub const GL_COLOR_ATTACHMENT0: u32 = 0x8CE0;
/// OpenGL `GL_FRAMEBUFFER_COMPLETE` completeness status (`0x8CD5`).
pub const GL_FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;
/// OpenGL `GL_TEXTURE_WRAP_S` parameter (`0x2802`).
pub const GL_TEXTURE_WRAP_S: u32 = 0x2802;
/// OpenGL `GL_TEXTURE_WRAP_T` parameter (`0x2803`).
pub const GL_TEXTURE_WRAP_T: u32 = 0x2803;
/// OpenGL `GL_CLAMP_TO_EDGE` wrap mode (`0x812F`).
pub const GL_CLAMP_TO_EDGE: u32 = 0x812F;
/// OpenGL `GL_TEXTURE_MAG_FILTER` parameter (`0x2800`).
pub const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
/// OpenGL `GL_TEXTURE_MIN_FILTER` parameter (`0x2801`).
pub const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
/// OpenGL `GL_LINEAR` filter mode (`0x2601`).
pub const GL_LINEAR: u32 = 0x2601;

/// CoreVideo `kCVPixelFormatType_32BGRA` (`'BGRA'`).
pub const CV_PIXEL_FORMAT_TYPE_32BGRA: u32 = 0x4247_5241;
/// Required CoreVideo row byte alignment (`16`).
pub const CV_BYTES_PER_ROW_ALIGNMENT: u32 = 16;
/// CoreVideo `kCVReturnSuccess` (`0`).
pub const CV_RETURN_SUCCESS: i32 = 0;

/// CGL pixel format attribute `kCGLPFAAccelerated`.
pub const CGL_PFA_ACCELERATED: u32 = 73;
/// CGL pixel format attribute `kCGLPFAAllowOfflineRenderers`.
pub const CGL_PFA_ALLOW_OFFLINE_RENDERERS: u32 = 96;
/// EAGL rendering API `kEAGLRenderingAPIOpenGLES2`.
pub const EAGL_RENDERING_API_OPENGLES2: u32 = 2;

/// VLC chroma code `VLC_CODEC_CVPX_BGRA` (`VLC_FOURCC('C','V','P','B')`).
pub const VLC_CODEC_CVPX_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"CVPB");

/// VLC module short name (`set_shortname("cvpx_gl")`).
pub const MODULE_SHORTNAME: &str = "cvpx_gl";
/// VLC module description (`set_description("OpenGL backed by CVPixelBuffer")`).
pub const MODULE_DESCRIPTION: &str = "OpenGL backed by CVPixelBuffer";
/// VLC module capability priority score.
pub const MODULE_SCORE: u32 = 100;
/// VLC module shortcut (`add_shortcut("cvpx_gl")`).
pub const MODULE_SHORTCUT: &str = "cvpx_gl";

/// Apple target family matching `#if TARGET_OS_IPHONE` vs macOS in `VLCCVOpenGLProvider.m`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ApplePlatformTarget {
    /// iOS / tvOS (`EAGLContext`, `CVOpenGLESTextureCache`, `GL_TEXTURE_2D`).
    IosTvOs,
    /// macOS (`CGLContextObj`, `CVOpenGLTextureCache`, `GL_TEXTURE_RECTANGLE`).
    MacOs,
}

impl ApplePlatformTarget {
    /// Returns the expected OpenGL texture target for this Apple platform.
    pub const fn expected_texture_target(self) -> u32 {
        match self {
            Self::IosTvOs => GL_TEXTURE_2D,
            Self::MacOs => GL_TEXTURE_RECTANGLE,
        }
    }

    /// Returns the VLC module capability string registered by `vlc_module_begin()`.
    pub const fn module_capability(self) -> &'static str {
        match self {
            Self::IosTvOs => "opengl es2 offscreen",
            Self::MacOs => "opengl offscreen",
        }
    }
}

/// Video orientation (`video_orientation_t` from `vlc_es.h`).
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
    /// Alias for `ORIENT_NORMAL`.
    pub const NORMAL: Self = Self::TopLeft;
    /// Alias for `ORIENT_VFLIPPED` (assigned to `gl->orientation` in `initWithGL`).
    pub const VFLIPPED: Self = Self::BottomLeft;
}

/// CVPX video context subtype (`enum cvpx_video_context_type` from `vt_utils.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CvpxVideoContextType {
    #[default]
    Default,
    VideoToolbox,
    CiFilters,
}

/// Opaque CVPX video context (`struct vlc_video_context`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CvpxVideoContext {
    pub id: u64,
    pub device: Option<String>,
    pub context_type: CvpxVideoContextType,
    pub private_size: usize,
}

/// Minimal video format descriptor (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

impl VideoFormat {
    /// Equivalent to `video_format_Init(&fmt, chroma)`.
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
        }
    }

    /// Equivalent to `video_format_Clean(&fmt)`.
    pub fn clean(&mut self) {
        self.chroma = VlcFourcc(0);
        self.width = 0;
        self.height = 0;
        self.visible_width = 0;
        self.visible_height = 0;
    }

    /// Computes 16-byte aligned row stride for 32-bit BGRA pixel buffers.
    pub fn aligned_bytes_per_row(&self, alignment: u32) -> usize {
        let raw = (self.visible_width as usize).saturating_mul(4);
        let align = alignment.max(1) as usize;
        let rem = raw % align;
        if rem == 0 {
            raw
        } else {
            raw.saturating_add(align - rem)
        }
    }
}

/// Configuration passed to `Open()` (`struct vlc_gl_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlCfg {
    pub need_alpha: bool,
}

/// Static VLC module metadata matching `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: u32,
    pub shortcut: &'static str,
}

/// Returns the static VLC module descriptor for the specified Apple platform.
pub const fn module_descriptor(platform: ApplePlatformTarget) -> ModuleDescriptor {
    ModuleDescriptor {
        shortname: MODULE_SHORTNAME,
        description: MODULE_DESCRIPTION,
        capability: platform.module_capability(),
        score: MODULE_SCORE,
        shortcut: MODULE_SHORTCUT,
    }
}

/// CoreVideo pixel buffer attribute dictionary (`cvpx_attr`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CvPixelBufferAttributes {
    pub pixel_format_type: u32,
    pub width: u32,
    pub height: u32,
    pub bytes_per_row_alignment: u32,
    pub io_surface_properties: BTreeMap<String, String>,
    pub open_gles_compatibility: Option<bool>,
    pub io_surface_open_gles_fbo_compatibility: Option<bool>,
    pub io_surface_open_gles_texture_compatibility: Option<bool>,
}

impl CvPixelBufferAttributes {
    /// Builds the attribute dictionary used in `-[VLCCVOpenGLProvider initBuffer]`.
    pub fn for_offscreen_bgra(platform: ApplePlatformTarget, width: u32, height: u32) -> Self {
        let gles_flags = match platform {
            ApplePlatformTarget::IosTvOs => Some(true),
            ApplePlatformTarget::MacOs => None,
        };
        Self {
            pixel_format_type: CV_PIXEL_FORMAT_TYPE_32BGRA,
            width,
            height,
            bytes_per_row_alignment: CV_BYTES_PER_ROW_ALIGNMENT,
            io_surface_properties: BTreeMap::new(),
            open_gles_compatibility: gles_flags,
            io_surface_open_gles_fbo_compatibility: gles_flags,
            io_surface_open_gles_texture_compatibility: gles_flags,
        }
    }
}

/// Handle representing an IOSurface-backed `CVPixelBufferRef`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CvPixelBuffer {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub bytes_per_row: usize,
    pub pixel_format: u32,
    pub attributes: CvPixelBufferAttributes,
}

/// Handle representing a `CVOpenGLESTextureRef` or `CVOpenGLTextureRef`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CvOpenGlTexture {
    pub id: u64,
    pub target: u32,
    pub name: u32,
    pub internal_format: u32,
    pub format: u32,
    pub pixel_type: u32,
    pub width: u32,
    pub height: u32,
}

/// Per-slot CoreVideo / OpenGL backing state (`struct vlc_cvbuffer`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcCvBuffer {
    pub cvpx: Option<CvPixelBuffer>,
    pub fbo: u32,
    pub texture: Option<CvOpenGlTexture>,
}

impl Default for VlcCvBuffer {
    fn default() -> Self {
        Self {
            cvpx: None,
            fbo: 0,
            texture: None,
        }
    }
}

/// Offscreen picture produced and recycled by `VLCCVOpenGLProvider` (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CvPicture {
    pub id: u64,
    pub format: VideoFormat,
    pub cvpx: Option<CvPixelBuffer>,
    pub vctx: Option<CvpxVideoContext>,
    /// Mirrors `picture->p_sys`; cleared to `None` when returned from `swap()`.
    pub sys_buffer: Option<VlcCvBuffer>,
}

impl CvPicture {
    fn from_format(id: u64, format: VideoFormat, buffer: VlcCvBuffer) -> Self {
        Self {
            id,
            format,
            cvpx: None,
            vctx: None,
            sys_buffer: Some(buffer),
        }
    }

    /// Equivalent to `cvpxpic_attach(picture, buffer->cvpx, _vctx_out, NULL)`.
    pub fn attach_cvpx(&mut self, cvpx: CvPixelBuffer, vctx: CvpxVideoContext) {
        self.cvpx = Some(cvpx);
        self.vctx = Some(vctx);
    }

    /// Detaches `p_sys` (`output->p_sys = NULL`) while keeping the attached `cvpx` ref.
    pub fn detach_sys(&mut self) -> Option<VlcCvBuffer> {
        self.sys_buffer.take()
    }
}

/// Fixed-capacity picture pool (`picture_pool_t`).
#[derive(Debug, Clone)]
pub struct CvPicturePool {
    capacity: usize,
    available: VecDeque<CvPicture>,
}

impl CvPicturePool {
    /// Equivalent to `picture_pool_New(count, pictures)`.
    pub fn new(pictures: Vec<CvPicture>) -> VlcResult<Self> {
        if pictures.is_empty() {
            return Err(VlcError::NoMem);
        }
        let capacity = pictures.len();
        Ok(Self {
            capacity,
            available: VecDeque::from(pictures),
        })
    }

    /// Equivalent to `picture_pool_Wait(pool)` (non-blocking in pure Rust).
    pub fn wait(&mut self) -> VlcResult<CvPicture> {
        self.available.pop_front().ok_or(VlcError::NoMem)
    }

    /// Returns a released picture back to the pool (`picture_Release`).
    pub fn release_picture(&mut self, picture: CvPicture) -> VlcResult<()> {
        if self.available.len() >= self.capacity {
            return Err(VlcError::InvalidArg(
                "picture pool is already at capacity".into(),
            ));
        }
        self.available.push_back(picture);
        Ok(())
    }

    /// Number of pictures currently available in the pool.
    pub fn available_len(&self) -> usize {
        self.available.len()
    }

    /// Total configured capacity of the pool.
    pub fn capacity(&self) -> usize {
        self.capacity
    }
}

/// Descriptor for the VLC OpenGL instance passed to `Open()` (`vlc_gl_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcGl {
    pub device: Option<String>,
    pub orientation: VideoOrientation,
    pub offscreen_vctx_out: Option<CvpxVideoContext>,
    pub offscreen_chroma_out: VlcFourcc,
    pub ops_bound: bool,
    pub active_provider_attached: bool,
}

impl VlcGl {
    /// Creates an uninitialized `vlc_gl_t` descriptor with an optional decoder device name.
    pub fn new(device: Option<String>) -> Self {
        Self {
            device,
            orientation: VideoOrientation::NORMAL,
            offscreen_vctx_out: None,
            offscreen_chroma_out: VlcFourcc(0),
            ops_bound: false,
            active_provider_attached: false,
        }
    }
}

/// Native CoreVideo / OpenGL context handle identifier.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct GlContextHandle(pub u64);

/// Native CoreVideo texture cache handle identifier.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct TextureCacheHandle(pub u64);

/// Platform OpenGL + CoreVideo abstraction so `VlcCvOpenGlProvider` runs its
/// complete resource, FBO, context-refcount, and texture setup state machine in
/// pure safe Rust.
pub trait CvOpenGlBackend {
    fn create_eagl_context(&mut self, api: u32) -> VlcResult<GlContextHandle>;
    fn create_cgl_context(&mut self, attributes: &[u32]) -> VlcResult<GlContextHandle>;
    fn current_context(&self) -> Option<GlContextHandle>;
    fn set_current_context(&mut self, ctx: Option<GlContextHandle>) -> VlcResult<()>;

    fn create_texture_cache(
        &mut self,
        platform: ApplePlatformTarget,
        ctx: GlContextHandle,
    ) -> VlcResult<TextureCacheHandle>;
    fn release_texture_cache(&mut self, cache: TextureCacheHandle);

    fn create_pixel_buffer(
        &mut self,
        width: u32,
        height: u32,
        pixel_format: u32,
        attributes: CvPixelBufferAttributes,
    ) -> VlcResult<CvPixelBuffer>;

    fn create_texture_from_image(
        &mut self,
        platform: ApplePlatformTarget,
        cache: TextureCacheHandle,
        cvpx: &CvPixelBuffer,
        target: u32,
        internal_format: u32,
        width: u32,
        height: u32,
        format: u32,
        pixel_type: u32,
    ) -> VlcResult<CvOpenGlTexture>;

    fn gen_framebuffer(&mut self) -> VlcResult<u32>;
    fn delete_framebuffers(&mut self, fbos: &[u32]);
    fn bind_texture(&mut self, target: u32, name: u32) -> VlcResult<()>;
    fn tex_parameter_i(&mut self, target: u32, pname: u32, param: u32) -> VlcResult<()>;
    fn bind_framebuffer(&mut self, target: u32, fbo: u32) -> VlcResult<()>;
    fn framebuffer_texture_2d(
        &mut self,
        target: u32,
        attachment: u32,
        textarget: u32,
        texture: u32,
        level: i32,
    ) -> VlcResult<()>;
    fn check_framebuffer_status(&self, target: u32) -> u32;
    fn finish(&mut self);
    fn get_proc_address(&self, name: &str) -> Option<usize>;
}

/// Internal texture record tracked by [`SimulatedAppleGlBackend`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SimulatedTextureRecord {
    pub target: u32,
    pub params: BTreeMap<u32, u32>,
}

/// Internal FBO attachment record tracked by [`SimulatedAppleGlBackend`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SimulatedFboRecord {
    pub color_attachment0_target: Option<u32>,
    pub color_attachment0_texture: Option<u32>,
}

/// Deterministic in-memory Apple OpenGL + CoreVideo backend for pure-Rust
/// execution and verification.
#[derive(Debug, Clone)]
pub struct SimulatedAppleGlBackend {
    next_id: u64,
    next_gl_id: u32,
    current_context: Option<GlContextHandle>,
    contexts: Vec<GlContextHandle>,
    texture_caches: Vec<TextureCacheHandle>,
    fbos: BTreeMap<u32, SimulatedFboRecord>,
    textures: BTreeMap<u32, SimulatedTextureRecord>,
    bound_fbo: u32,
    bound_textures: BTreeMap<u32, u32>,
    symbols: HashMap<String, usize>,
    pub finish_calls: u64,
    pub fail_after_buffers: Option<usize>,
    allocated_buffers: usize,
    pub force_incomplete_fbo: bool,
}

impl Default for SimulatedAppleGlBackend {
    fn default() -> Self {
        let mut symbols = HashMap::new();
        symbols.insert("glFinish".to_string(), 0x1001);
        symbols.insert("glBindFramebuffer".to_string(), 0x1002);
        symbols.insert("glCheckFramebufferStatus".to_string(), 0x1003);
        Self {
            next_id: 1,
            next_gl_id: 1,
            current_context: None,
            contexts: Vec::new(),
            texture_caches: Vec::new(),
            fbos: BTreeMap::new(),
            textures: BTreeMap::new(),
            bound_fbo: 0,
            bound_textures: BTreeMap::new(),
            symbols,
            finish_calls: 0,
            fail_after_buffers: None,
            allocated_buffers: 0,
            force_incomplete_fbo: false,
        }
    }
}

impl SimulatedAppleGlBackend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_symbol(&mut self, name: impl Into<String>, addr: usize) {
        self.symbols.insert(name.into(), addr);
    }

    pub fn bound_framebuffer(&self) -> u32 {
        self.bound_fbo
    }

    pub fn live_fbo_count(&self) -> usize {
        self.fbos.len()
    }

    pub fn live_texture_cache_count(&self) -> usize {
        self.texture_caches.len()
    }

    pub fn fbo_record(&self, fbo: u32) -> Option<&SimulatedFboRecord> {
        self.fbos.get(&fbo)
    }

    pub fn texture_record(&self, tex: u32) -> Option<&SimulatedTextureRecord> {
        self.textures.get(&tex)
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn alloc_gl_id(&mut self) -> u32 {
        let id = self.next_gl_id;
        self.next_gl_id += 1;
        id
    }
}

impl CvOpenGlBackend for SimulatedAppleGlBackend {
    fn create_eagl_context(&mut self, api: u32) -> VlcResult<GlContextHandle> {
        if api != EAGL_RENDERING_API_OPENGLES2 {
            return Err(VlcError::Unsupported(format!(
                "unsupported EAGL API version {api}"
            )));
        }
        let handle = GlContextHandle(self.alloc_id());
        self.contexts.push(handle);
        Ok(handle)
    }

    fn create_cgl_context(&mut self, attributes: &[u32]) -> VlcResult<GlContextHandle> {
        if !attributes.ends_with(&[0]) {
            return Err(VlcError::InvalidArg(
                "CGL pixel format attribute list must be 0-terminated".into(),
            ));
        }
        let handle = GlContextHandle(self.alloc_id());
        self.contexts.push(handle);
        Ok(handle)
    }

    fn current_context(&self) -> Option<GlContextHandle> {
        self.current_context
    }

    fn set_current_context(&mut self, ctx: Option<GlContextHandle>) -> VlcResult<()> {
        if let Some(handle) = ctx {
            if !self.contexts.contains(&handle) {
                return Err(VlcError::InvalidArg("unknown GL context handle".into()));
            }
        }
        self.current_context = ctx;
        Ok(())
    }

    fn create_texture_cache(
        &mut self,
        _platform: ApplePlatformTarget,
        ctx: GlContextHandle,
    ) -> VlcResult<TextureCacheHandle> {
        if !self.contexts.contains(&ctx) {
            return Err(VlcError::InvalidArg("invalid GL context for texture cache".into()));
        }
        let handle = TextureCacheHandle(self.alloc_id());
        self.texture_caches.push(handle);
        Ok(handle)
    }

    fn release_texture_cache(&mut self, cache: TextureCacheHandle) {
        self.texture_caches.retain(|&c| c != cache);
    }

    fn create_pixel_buffer(
        &mut self,
        width: u32,
        height: u32,
        pixel_format: u32,
        attributes: CvPixelBufferAttributes,
    ) -> VlcResult<CvPixelBuffer> {
        if width == 0 || height == 0 {
            return Err(VlcError::InvalidArg(
                "CVPixelBuffer dimensions must be non-zero".into(),
            ));
        }
        if let Some(limit) = self.fail_after_buffers {
            if self.allocated_buffers >= limit {
                return Err(VlcError::NoMem);
            }
        }
        self.allocated_buffers += 1;

        let raw_bpr = (width as usize).saturating_mul(4);
        let align = attributes.bytes_per_row_alignment.max(1) as usize;
        let rem = raw_bpr % align;
        let bytes_per_row = if rem == 0 { raw_bpr } else { raw_bpr + (align - rem) };

        Ok(CvPixelBuffer {
            id: self.alloc_id(),
            width,
            height,
            bytes_per_row,
            pixel_format,
            attributes,
        })
    }

    fn create_texture_from_image(
        &mut self,
        platform: ApplePlatformTarget,
        cache: TextureCacheHandle,
        cvpx: &CvPixelBuffer,
        target: u32,
        internal_format: u32,
        width: u32,
        height: u32,
        format: u32,
        pixel_type: u32,
    ) -> VlcResult<CvOpenGlTexture> {
        if !self.texture_caches.contains(&cache) {
            return Err(VlcError::InvalidArg("released texture cache".into()));
        }
        let expected = platform.expected_texture_target();
        if target != expected {
            return Err(VlcError::InvalidArg(format!(
                "unexpected texture target {target:#x}, expected {expected:#x}"
            )));
        }
        let name = self.alloc_gl_id();
        self.textures.insert(
            name,
            SimulatedTextureRecord {
                target,
                params: BTreeMap::new(),
            },
        );
        Ok(CvOpenGlTexture {
            id: self.alloc_id(),
            target,
            name,
            internal_format,
            format,
            pixel_type,
            width: width.min(cvpx.width),
            height: height.min(cvpx.height),
        })
    }

    fn gen_framebuffer(&mut self) -> VlcResult<u32> {
        if self.current_context.is_none() {
            return Err(VlcError::Generic("no active OpenGL context".into()));
        }
        let fbo = self.alloc_gl_id();
        self.fbos.insert(fbo, SimulatedFboRecord::default());
        Ok(fbo)
    }

    fn delete_framebuffers(&mut self, fbos: &[u32]) {
        for &fbo in fbos {
            if fbo != 0 {
                self.fbos.remove(&fbo);
                if self.bound_fbo == fbo {
                    self.bound_fbo = 0;
                }
            }
        }
    }

    fn bind_texture(&mut self, target: u32, name: u32) -> VlcResult<()> {
        if self.current_context.is_none() {
            return Err(VlcError::Generic("no active OpenGL context".into()));
        }
        if !self.textures.contains_key(&name) {
            return Err(VlcError::InvalidArg("unknown OpenGL texture".into()));
        }
        self.bound_textures.insert(target, name);
        Ok(())
    }

    fn tex_parameter_i(&mut self, target: u32, pname: u32, param: u32) -> VlcResult<()> {
        let tex_name = self
            .bound_textures
            .get(&target)
            .copied()
            .ok_or_else(|| VlcError::InvalidArg("no texture bound for target".into()))?;
        let rec = self
            .textures
            .get_mut(&tex_name)
            .ok_or_else(|| VlcError::InvalidArg("missing texture record".into()))?;
        rec.params.insert(pname, param);
        Ok(())
    }

    fn bind_framebuffer(&mut self, target: u32, fbo: u32) -> VlcResult<()> {
        if target != GL_FRAMEBUFFER {
            return Err(VlcError::InvalidArg("unsupported framebuffer target".into()));
        }
        if fbo != 0 && !self.fbos.contains_key(&fbo) {
            return Err(VlcError::InvalidArg("unknown framebuffer object".into()));
        }
        self.bound_fbo = fbo;
        Ok(())
    }

    fn framebuffer_texture_2d(
        &mut self,
        target: u32,
        attachment: u32,
        textarget: u32,
        texture: u32,
        _level: i32,
    ) -> VlcResult<()> {
        if target != GL_FRAMEBUFFER || attachment != GL_COLOR_ATTACHMENT0 {
            return Err(VlcError::InvalidArg(
                "invalid framebuffer attachment configuration".into(),
            ));
        }
        let rec = self
            .fbos
            .get_mut(&self.bound_fbo)
            .ok_or_else(|| VlcError::Generic("no framebuffer bound".into()))?;
        rec.color_attachment0_target = Some(textarget);
        rec.color_attachment0_texture = Some(texture);
        Ok(())
    }

    fn check_framebuffer_status(&self, target: u32) -> u32 {
        if target != GL_FRAMEBUFFER || self.force_incomplete_fbo {
            return 0;
        }
        match self.fbos.get(&self.bound_fbo) {
            Some(rec) if rec.color_attachment0_texture.is_some() => GL_FRAMEBUFFER_COMPLETE,
            _ => 0,
        }
    }

    fn finish(&mut self) {
        self.finish_calls += 1;
    }

    fn get_proc_address(&self, name: &str) -> Option<usize> {
        self.symbols.get(name).copied()
    }
}

/// Pure-Rust equivalent of `@interface VLCCVOpenGLProvider` in
/// `modules/video_output/apple/VLCCVOpenGLProvider.m`.
#[derive(Debug)]
pub struct VlcCvOpenGlProvider<B: CvOpenGlBackend> {
    platform: ApplePlatformTarget,
    backend: B,
    context: Option<GlContextHandle>,
    previous_context: Option<GlContextHandle>,
    texture_cache: Option<TextureCacheHandle>,
    /// Framebuffer object handles stored independently so deletion always happens
    /// while the owning OpenGL context is current.
    fbos: [u32; BUFFER_COUNT],
    vctx_out: Option<CvpxVideoContext>,
    pool: Option<CvPicturePool>,
    current_picture: Option<CvPicture>,
    count_current: usize,
    fmt_out: VideoFormat,
    next_picture_id: u64,
    next_vctx_id: u64,
}

impl<B: CvOpenGlBackend> VlcCvOpenGlProvider<B> {
    /// Module entry point equivalent to `Open()` + `-[VLCCVOpenGLProvider initWithGL:width:height:]`.
    pub fn open(
        gl: &mut VlcGl,
        width: u32,
        height: u32,
        gl_cfg: &VlcGlCfg,
        platform: ApplePlatformTarget,
        mut backend: B,
    ) -> VlcResult<Self> {
        if gl_cfg.need_alpha {
            return Err(VlcError::Unsupported("Cannot support alpha yet".into()));
        }

        let mut fmt_out = VideoFormat::init(VLC_CODEC_CVPX_BGRA);
        fmt_out.width = width;
        fmt_out.visible_width = width;
        fmt_out.height = height;
        fmt_out.visible_height = height;

        let vctx_out = CvpxVideoContext {
            id: 1,
            device: gl.device.clone(),
            context_type: CvpxVideoContextType::Default,
            private_size: std::mem::size_of::<usize>(),
        };

        let context = match platform {
            ApplePlatformTarget::IosTvOs => {
                backend.create_eagl_context(EAGL_RENDERING_API_OPENGLES2)?
            }
            ApplePlatformTarget::MacOs => {
                let pixel_attr = [CGL_PFA_ACCELERATED, CGL_PFA_ALLOW_OFFLINE_RENDERERS, 0];
                backend.create_cgl_context(&pixel_attr)?
            }
        };

        let texture_cache = backend.create_texture_cache(platform, context)?;

        let mut provider = Self {
            platform,
            backend,
            context: Some(context),
            previous_context: None,
            texture_cache: Some(texture_cache),
            fbos: [0; BUFFER_COUNT],
            vctx_out: Some(vctx_out.clone()),
            pool: None,
            current_picture: None,
            count_current: 0,
            fmt_out,
            next_picture_id: 1,
            next_vctx_id: 2,
        };

        provider.resize(width, height)?;

        gl.orientation = VideoOrientation::VFLIPPED;
        gl.offscreen_vctx_out = Some(vctx_out);
        gl.offscreen_chroma_out = VLC_CODEC_CVPX_BGRA;
        gl.ops_bound = true;
        gl.active_provider_attached = true;

        Ok(provider)
    }

    /// Equivalent to `-[VLCCVOpenGLProvider makeCurrent]`.
    pub fn make_current(&mut self) -> VlcResult<()> {
        if self.count_current > 0 {
            self.count_current += 1;
            return Ok(());
        }
        let ctx = self
            .context
            .ok_or_else(|| VlcError::Generic("provider context not initialized".into()))?;
        self.previous_context = self.backend.current_context();
        self.backend.set_current_context(Some(ctx))?;
        self.count_current = 1;
        Ok(())
    }

    /// Equivalent to `-[VLCCVOpenGLProvider releaseCurrent]`.
    pub fn release_current(&mut self) -> VlcResult<()> {
        if self.count_current == 0 {
            return Ok(());
        }
        self.count_current -= 1;
        if self.count_current > 0 {
            return Ok(());
        }
        let prev = self.previous_context.take();
        self.backend.set_current_context(prev)
    }

    /// Equivalent to `-[VLCCVOpenGLProvider initBuffer]`.
    pub fn init_buffer(&mut self) -> VlcResult<CvPicture> {
        let width = self.fmt_out.visible_width;
        let height = self.fmt_out.visible_height;
        let cache = self
            .texture_cache
            .ok_or_else(|| VlcError::Generic("texture cache not initialized".into()))?;
        let vctx = self
            .vctx_out
            .clone()
            .ok_or_else(|| VlcError::Generic("video context not initialized".into()))?;

        let cvpx_attr = CvPixelBufferAttributes::for_offscreen_bgra(self.platform, width, height);
        let cvpx = self.backend.create_pixel_buffer(
            width,
            height,
            CV_PIXEL_FORMAT_TYPE_32BGRA,
            cvpx_attr,
        )?;

        let texture_target = self.platform.expected_texture_target();
        let texture = self.backend.create_texture_from_image(
            self.platform,
            cache,
            &cvpx,
            texture_target,
            GL_RGBA,
            width,
            height,
            GL_BGRA,
            GL_UNSIGNED_BYTE,
        )?;

        if texture.target != self.platform.expected_texture_target() {
            return Err(VlcError::Generic(format!(
                "unexpected CVOpenGL texture target {:#x}",
                texture.target
            )));
        }

        let fbo = self.backend.gen_framebuffer()?;
        let target = texture.target;
        let name = texture.name;

        self.backend.bind_texture(target, name)?;
        self.backend
            .tex_parameter_i(target, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE)?;
        self.backend
            .tex_parameter_i(target, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE)?;
        self.backend
            .tex_parameter_i(target, GL_TEXTURE_MAG_FILTER, GL_LINEAR)?;
        self.backend
            .tex_parameter_i(target, GL_TEXTURE_MIN_FILTER, GL_LINEAR)?;
        self.backend.bind_framebuffer(GL_FRAMEBUFFER, fbo)?;
        self.backend.framebuffer_texture_2d(
            GL_FRAMEBUFFER,
            GL_COLOR_ATTACHMENT0,
            target,
            name,
            0,
        )?;

        let status = self.backend.check_framebuffer_status(GL_FRAMEBUFFER);
        if status != GL_FRAMEBUFFER_COMPLETE {
            self.backend.delete_framebuffers(&[fbo]);
            return Err(VlcError::Generic(format!(
                "incomplete framebuffer status: {status:#x}"
            )));
        }

        let pic_id = self.next_picture_id;
        self.next_picture_id += 1;

        let buffer = VlcCvBuffer {
            cvpx: Some(cvpx.clone()),
            fbo,
            texture: Some(texture),
        };
        let mut picture = CvPicture::from_format(pic_id, self.fmt_out.clone(), buffer);
        picture.attach_cvpx(cvpx, vctx);
        Ok(picture)
    }

    /// Equivalent to `-[VLCCVOpenGLProvider swap]` (`gl->ops->swap_offscreen`).
    pub fn swap(&mut self) -> VlcResult<CvPicture> {
        self.make_current()?;

        let mut output = match self.current_picture.take() {
            Some(pic) => pic,
            None => {
                let _ = self.release_current();
                return Err(VlcError::Generic("no current picture to swap".into()));
            }
        };
        output.detach_sys();

        let next_picture = match self.pool.as_mut().map(CvPicturePool::wait) {
            Some(Ok(pic)) => pic,
            Some(Err(err)) => {
                self.current_picture = Some(output);
                let _ = self.release_current();
                return Err(err);
            }
            None => {
                self.current_picture = Some(output);
                let _ = self.release_current();
                return Err(VlcError::Generic("picture pool not initialized".into()));
            }
        };

        let next_fbo = next_picture
            .sys_buffer
            .as_ref()
            .map(|b| b.fbo)
            .ok_or_else(|| VlcError::Generic("pool picture missing vlc_cvbuffer".into()))?;

        self.current_picture = Some(next_picture);
        self.backend.finish();
        self.backend.bind_framebuffer(GL_FRAMEBUFFER, next_fbo)?;
        self.release_current()?;

        Ok(output)
    }

    /// Equivalent to `-[VLCCVOpenGLProvider resize:]`.
    pub fn resize(&mut self, width: u32, height: u32) -> VlcResult<()> {
        if width == 0 || height == 0 {
            return Err(VlcError::InvalidArg(
                "resize dimensions must be non-zero".into(),
            ));
        }

        self.make_current()?;

        if let Some(_pool) = self.pool.take() {
            self.backend.delete_framebuffers(&self.fbos);
            self.fbos = [0; BUFFER_COUNT];
        }
        self.current_picture = None;

        self.fmt_out.width = width;
        self.fmt_out.visible_width = width;
        self.fmt_out.height = height;
        self.fmt_out.visible_height = height;

        let mut pictures = Vec::with_capacity(BUFFER_COUNT);
        let mut new_fbos = [0u32; BUFFER_COUNT];

        for slot in &mut new_fbos {
            match self.init_buffer() {
                Ok(pic) => {
                    let fbo = pic.sys_buffer.as_ref().map(|b| b.fbo).unwrap_or(0);
                    *slot = fbo;
                    pictures.push(pic);
                }
                Err(_) => {
                    let count = pictures.len();
                    drop(pictures);
                    self.backend.delete_framebuffers(&new_fbos[..count]);
                    let _ = self.release_current();
                    return Err(VlcError::NoMem);
                }
            }
        }

        self.fbos = new_fbos;
        let mut pool = match CvPicturePool::new(pictures) {
            Ok(pool) => pool,
            Err(_) => {
                self.backend.delete_framebuffers(&self.fbos);
                self.fbos = [0; BUFFER_COUNT];
                let _ = self.release_current();
                return Err(VlcError::NoMem);
            }
        };

        let current = pool.wait()?;
        let current_fbo = current
            .sys_buffer
            .as_ref()
            .map(|b| b.fbo)
            .ok_or_else(|| VlcError::Generic("current picture missing vlc_cvbuffer".into()))?;

        self.pool = Some(pool);
        self.current_picture = Some(current);
        self.backend.bind_framebuffer(GL_FRAMEBUFFER, current_fbo)?;
        self.release_current()?;

        Ok(())
    }

    /// Returns a previously swapped-out picture back into the internal pool
    /// (with its slot's FBO handle restored) so subsequent `swap()` calls can
    /// reuse the 3-buffer ring.
    pub fn recycle_swapped_picture(&mut self, mut picture: CvPicture, slot_index: usize) -> VlcResult<()> {
        let fbo = *self
            .fbos
            .get(slot_index)
            .ok_or_else(|| VlcError::InvalidArg("invalid FBO slot index".into()))?;
        let pool = self
            .pool
            .as_mut()
            .ok_or_else(|| VlcError::Generic("picture pool not initialized".into()))?;
        if picture.sys_buffer.is_none() {
            picture.sys_buffer = Some(VlcCvBuffer {
                cvpx: picture.cvpx.clone(),
                fbo,
                texture: None,
            });
        }
        pool.release_picture(picture)
    }

    /// Equivalent to `GetSymbol(vlc_gl_t *, const char *)` (`dlsym(RTLD_DEFAULT, name)`).
    pub fn get_proc_address(&self, name: &str) -> Option<usize> {
        self.backend.get_proc_address(name)
    }

    /// Equivalent to `Close(vlc_gl_t *)` + `-[VLCCVOpenGLProvider dealloc]`.
    pub fn close(mut self, gl: &mut VlcGl) {
        self.cleanup_resources();
        gl.ops_bound = false;
        gl.active_provider_attached = false;
        gl.offscreen_vctx_out = None;
    }

    /// Current re-entrant `makeCurrent` depth.
    pub fn current_refcount(&self) -> usize {
        self.count_current
    }

    /// Output format configured on the provider.
    pub fn output_format(&self) -> &VideoFormat {
        &self.fmt_out
    }

    /// Active FBO IDs allocated by the provider.
    pub fn fbos(&self) -> &[u32; BUFFER_COUNT] {
        &self.fbos
    }

    /// Read-only access to the underlying backend for inspection.
    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// Allocates a new `CvpxVideoContext` identifier (utility for sub-context creation).
    pub fn next_video_context_id(&mut self) -> u64 {
        let id = self.next_vctx_id;
        self.next_vctx_id += 1;
        id
    }

    fn cleanup_resources(&mut self) {
        if self.context.is_some() && self.pool.is_some() {
            if self.make_current().is_ok() {
                self.backend.finish();
                self.backend.delete_framebuffers(&self.fbos);
                self.fbos = [0; BUFFER_COUNT];
                let _ = self.release_current();
            }
        }
        if let Some(cache) = self.texture_cache.take() {
            self.backend.release_texture_cache(cache);
        }
        self.current_picture = None;
        self.pool = None;
        self.vctx_out = None;
        self.fmt_out.clean();
    }
}

impl<B: CvOpenGlBackend> Drop for VlcCvOpenGlProvider<B> {
    fn drop(&mut self) {
        self.cleanup_resources();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_rejects_alpha_and_sets_vflipped_bgra_on_both_platforms() {
        let mut gl = VlcGl::new(Some("videotoolbox".into()));
        let alpha_cfg = VlcGlCfg { need_alpha: true };
        let err = VlcCvOpenGlProvider::open(
            &mut gl,
            640,
            480,
            &alpha_cfg,
            ApplePlatformTarget::MacOs,
            SimulatedAppleGlBackend::new(),
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        let cfg = VlcGlCfg { need_alpha: false };
        let provider_mac = VlcCvOpenGlProvider::open(
            &mut gl,
            1280,
            720,
            &cfg,
            ApplePlatformTarget::MacOs,
            SimulatedAppleGlBackend::new(),
        )
        .expect("macOS open should succeed");

        assert_eq!(gl.orientation, VideoOrientation::VFLIPPED);
        assert_eq!(gl.offscreen_chroma_out, VLC_CODEC_CVPX_BGRA);
        assert!(gl.ops_bound);
        assert_eq!(provider_mac.backend().live_fbo_count(), BUFFER_COUNT);
        let first_fbo = provider_mac.fbos()[0];
        let fbo_rec = provider_mac.backend().fbo_record(first_fbo).unwrap();
        assert_eq!(fbo_rec.color_attachment0_target, Some(GL_TEXTURE_RECTANGLE));

        let mut gl_ios = VlcGl::new(None);
        let provider_ios = VlcCvOpenGlProvider::open(
            &mut gl_ios,
            800,
            600,
            &cfg,
            ApplePlatformTarget::IosTvOs,
            SimulatedAppleGlBackend::new(),
        )
        .expect("iOS open should succeed");
        let ios_fbo = provider_ios.fbos()[0];
        let ios_rec = provider_ios.backend().fbo_record(ios_fbo).unwrap();
        assert_eq!(ios_rec.color_attachment0_target, Some(GL_TEXTURE_2D));
        assert_eq!(
            module_descriptor(ApplePlatformTarget::IosTvOs).capability,
            "opengl es2 offscreen"
        );
    }

    #[test]
    fn nested_make_current_restores_previous_context_on_last_release() {
        let mut backend = SimulatedAppleGlBackend::new();
        let host_ctx = backend.create_cgl_context(&[0]).unwrap();
        backend.set_current_context(Some(host_ctx)).unwrap();

        let mut gl = VlcGl::new(None);
        let mut provider = VlcCvOpenGlProvider::open(
            &mut gl,
            320,
            240,
            &VlcGlCfg::default(),
            ApplePlatformTarget::MacOs,
            backend,
        )
        .unwrap();

        assert_eq!(provider.backend().current_context(), Some(host_ctx));
        provider.make_current().unwrap();
        provider.make_current().unwrap();
        assert_eq!(provider.current_refcount(), 2);
        assert_ne!(provider.backend().current_context(), Some(host_ctx));

        provider.release_current().unwrap();
        assert_eq!(provider.current_refcount(), 1);
        assert_ne!(provider.backend().current_context(), Some(host_ctx));

        provider.release_current().unwrap();
        assert_eq!(provider.current_refcount(), 0);
        assert_eq!(provider.backend().current_context(), Some(host_ctx));
    }

    #[test]
    fn swap_detaches_sys_and_binds_next_fbo_then_resize_replaces_pool() {
        let mut gl = VlcGl::new(None);
        let mut provider = VlcCvOpenGlProvider::open(
            &mut gl,
            640,
            360,
            &VlcGlCfg::default(),
            ApplePlatformTarget::IosTvOs,
            SimulatedAppleGlBackend::new(),
        )
        .unwrap();

        let initial_fbos = *provider.fbos();
        assert_eq!(provider.backend().bound_framebuffer(), initial_fbos[0]);

        let swapped = provider.swap().unwrap();
        assert!(swapped.sys_buffer.is_none());
        assert!(swapped.cvpx.is_some());
        assert_eq!(provider.backend().finish_calls, 1);
        assert_eq!(provider.backend().bound_framebuffer(), initial_fbos[1]);

        provider.recycle_swapped_picture(swapped, 0).unwrap();
        provider.resize(1920, 1080).unwrap();
        assert_eq!(provider.output_format().visible_width, 1920);
        assert_eq!(provider.output_format().visible_height, 1080);
        assert_ne!(*provider.fbos(), initial_fbos);
        assert_eq!(provider.backend().live_fbo_count(), BUFFER_COUNT);

        provider.close(&mut gl);
        assert!(!gl.ops_bound);
        assert!(gl.offscreen_vctx_out.is_none());
    }

    #[test]
    fn partial_buffer_allocation_failure_cleans_up_fbos_and_returns_nomem() {
        let mut backend = SimulatedAppleGlBackend::new();
        backend.fail_after_buffers = Some(2);
        let mut gl = VlcGl::new(None);
        let err = VlcCvOpenGlProvider::open(
            &mut gl,
            640,
            480,
            &VlcGlCfg::default(),
            ApplePlatformTarget::MacOs,
            backend,
        )
        .unwrap_err();
        assert_eq!(err, VlcError::NoMem);
        assert!(!gl.ops_bound);
    }
}
