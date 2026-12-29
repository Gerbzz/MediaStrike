//! Pure-Rust port of `videolan/vlc` `modules/video_filter/egl_surfacetexture.c`.
//!
//! OpenGL ES2 offscreen provider backed by Android `SurfaceTexture` and EGL
//! window surfaces.
//!
//! Upstream provenance:
//! - Original file: `modules/video_filter/egl_surfacetexture.c`
//! - Copyright (C) 2021 Videolabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Number of offscreen surface/picture buffers allocated in the pool (`BUFFER_COUNT`).
pub const BUFFER_COUNT: usize = 3;

/// Priority score registered by `set_callback_opengl_es2_offscreen(Open, 100)`.
pub const MODULE_SCORE: i32 = 100;

/// Module short name and shortcut (`"egl_surfacetexture"`).
pub const MODULE_SHORTNAME: &str = "egl_surfacetexture";

/// Module human-readable description.
pub const MODULE_DESCRIPTION: &str = "EGL Android SurfaceTexture offscreen opengl provider";

/// Required OpenGL ES extension for `SurfaceTexture` external sampling.
pub const REQUIRED_GL_EXTENSION: &str = "GL_OES_EGL_image_external";

/// VLC FourCC for Android opaque hardware-backed frames (`VLC_CODEC_ANDROID_OPAQUE`).
pub const VLC_CODEC_ANDROID_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"ANOP");

/// Android `AHARDWAREBUFFER_FORMAT_BLOB` pixel format constant (`0x21`).
pub const AHARDWAREBUFFER_FORMAT_BLOB: u32 = 0x21;

/// EGL boolean and sentinel constants used by the offscreen provider.
pub const EGL_TRUE: i32 = 1;
pub const EGL_FALSE: i32 = 0;
pub const EGL_RED_SIZE: i32 = 0x3024;
pub const EGL_GREEN_SIZE: i32 = 0x3023;
pub const EGL_BLUE_SIZE: i32 = 0x3022;
pub const EGL_RENDERABLE_TYPE: i32 = 0x3040;
pub const EGL_SURFACE_TYPE: i32 = 0x3033;
pub const EGL_NONE: i32 = 0x3038;
pub const EGL_OPENGL_ES2_BIT: i32 = 0x0004;
pub const EGL_WINDOW_BIT: i32 = 0x0004;
pub const EGL_OPENGL_ES_API: u32 = 0x30A0;
pub const EGL_CONTEXT_CLIENT_VERSION: i32 = 0x3098;
pub const EGL_VERSION: i32 = 0x3054;
pub const EGL_VENDOR: i32 = 0x3053;

/// EGL configuration attribute list passed to `eglChooseConfig` in `InitEGL`.
pub const EGL_CONFIG_ATTRS: &[i32] = &[
    EGL_RED_SIZE,
    8,
    EGL_GREEN_SIZE,
    8,
    EGL_BLUE_SIZE,
    8,
    EGL_RENDERABLE_TYPE,
    EGL_OPENGL_ES2_BIT,
    EGL_SURFACE_TYPE,
    EGL_WINDOW_BIT,
    EGL_NONE,
];

/// EGL context attribute list passed to `eglCreateContext` in `InitEGL`.
pub const EGL_CONTEXT_ATTRS: &[i32] = &[EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE];

/// Opaque EGL display handle (`EGLDisplay`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglDisplay(pub u64);

/// Opaque EGL context handle (`EGLContext`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglContext(pub u64);

/// Opaque EGL config handle (`EGLConfig`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglConfig(pub u64);

/// Opaque EGL surface handle (`EGLSurface`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglSurface(pub u64);

/// Decoder device type corresponding to `enum vlc_decoder_device_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecoderDeviceType {
    None,
    AWindow,
    Other(u32),
}

/// Video context type corresponding to `enum vlc_video_context_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoContextType {
    None,
    AWindow,
    Other(u32),
}

/// Decoder device descriptor (`vlc_decoder_device`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecoderDevice {
    pub device_type: DecoderDeviceType,
    pub opaque_id: u64,
}

impl DecoderDevice {
    pub fn awindow(opaque_id: u64) -> Self {
        Self {
            device_type: DecoderDeviceType::AWindow,
            opaque_id,
        }
    }
}

/// OpenGL context configuration (`struct vlc_gl_cfg`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct VlcGlConfig {
    pub need_alpha: bool,
}

/// Video format subset used by `surfacetexture_sys::fmt_out`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub chroma: VlcFourcc,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            chroma: VlcFourcc::default(),
        }
    }
}

/// Native Android window handle (`struct ANativeWindow`) attached to a `SurfaceTexture`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeWindow {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub format: u32,
}

/// Android `SurfaceTexture` wrapper (`struct vlc_asurfacetexture`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceTexture {
    pub id: u64,
    pub window: NativeWindow,
    pub single_buffer_mode: bool,
}

/// Per-picture Android/EGL context (`struct picture_ctx`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PictureContext {
    pub surface: EglSurface,
    pub texture: SurfaceTexture,
    pub video_context_id: u64,
    pub hold_count: usize,
}

impl PictureContext {
    /// Mirrors `CopyPictureContext`, incrementing the video context hold count.
    pub fn copy_ref(&mut self) -> usize {
        self.hold_count = self.hold_count.saturating_add(1);
        self.hold_count
    }

    /// Mirrors `PictureContextGetTexture`.
    pub fn texture(&self) -> &SurfaceTexture {
        &self.texture
    }
}

/// Picture slot managed by the `picture_pool_t` ring (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OffscreenPicture {
    pub index: usize,
    pub format: VideoFormat,
    pub context: Option<PictureContext>,
    pub released: bool,
}

/// Android video context hook state (`android_video_context_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AndroidVideoContext {
    pub has_texture: bool,
    pub has_render: bool,
    pub has_render_ts: bool,
    pub has_get_texture: bool,
}

/// Safe Rust representation of `picture_pool_t` for `BUFFER_COUNT` pictures.
#[derive(Debug)]
pub struct PicturePool {
    pictures: Vec<OffscreenPicture>,
    available: VecDeque<usize>,
    in_flight: HashSet<usize>,
}

impl PicturePool {
    /// Creates a new pool owning `pictures` (`picture_pool_New`).
    pub fn new(pictures: Vec<OffscreenPicture>) -> VlcResult<Self> {
        if pictures.is_empty() {
            return Err(VlcError::InvalidArg("picture pool cannot be empty".into()));
        }
        let mut available = VecDeque::with_capacity(pictures.len());
        for pic in &pictures {
            available.push_back(pic.index);
        }
        Ok(Self {
            pictures,
            available,
            in_flight: HashSet::new(),
        })
    }

    /// Acquires the next available picture (`picture_pool_Get` / `picture_pool_Wait`).
    pub fn acquire(&mut self) -> VlcResult<usize> {
        let idx = self
            .available
            .pop_front()
            .ok_or_else(|| VlcError::Generic("picture pool exhausted".into()))?;
        self.in_flight.insert(idx);
        Ok(idx)
    }

    /// Releases a previously acquired picture back into the pool (`picture_Release`).
    pub fn release(&mut self, index: usize) -> VlcResult<()> {
        if !self.in_flight.remove(&index) {
            return Err(VlcError::InvalidArg(format!(
                "picture index {index} is not checked out"
            )));
        }
        self.available.push_back(index);
        Ok(())
    }

    /// Returns a shared reference to the picture at `index`.
    pub fn get(&self, index: usize) -> Option<&OffscreenPicture> {
        self.pictures.get(index)
    }

    /// Returns a mutable reference to the picture at `index`.
    pub fn get_mut(&mut self, index: usize) -> Option<&mut OffscreenPicture> {
        self.pictures.get_mut(index)
    }

    /// Returns all pictures in the pool.
    pub fn pictures(&self) -> &[OffscreenPicture] {
        &self.pictures
    }

    /// Returns mutable access to all pictures in the pool.
    pub fn pictures_mut(&mut self) -> &mut [OffscreenPicture] {
        &mut self.pictures
    }

    /// Number of pictures currently available for checkout.
    pub fn available_count(&self) -> usize {
        self.available.len()
    }

    /// Number of pictures currently checked out.
    pub fn in_flight_count(&self) -> usize {
        self.in_flight.len()
    }
}

/// Private state stored on the `vlc_video_context` (`struct video_ctx`).
#[derive(Debug)]
pub struct VideoCtx {
    pub id: u64,
    pub context_type: VideoContextType,
    pub android: AndroidVideoContext,
    pub pool: Option<PicturePool>,
    pub display: Option<EglDisplay>,
    pub context: Option<EglContext>,
    pub ref_count: usize,
    pub destroyed: bool,
}

impl VideoCtx {
    /// Increments the video context reference count (`vlc_video_context_Hold`).
    pub fn hold(&mut self) {
        self.ref_count = self.ref_count.saturating_add(1);
    }
}

/// Abstraction over platform EGL + Android `AWindow` / `SurfaceTexture` operations.
///
/// Mirrors the C calls in `egl_surfacetexture.c` without requiring unsafe FFI.
pub trait EglSurfaceTextureBackend {
    fn egl_get_display(&mut self) -> Option<EglDisplay>;
    fn egl_initialize(&mut self, display: EglDisplay) -> Result<(i32, i32), VlcError>;
    fn egl_query_string(&self, display: EglDisplay, name: i32) -> Option<&str>;
    fn egl_choose_config(
        &mut self,
        display: EglDisplay,
        attrs: &[i32],
    ) -> Result<EglConfig, VlcError>;
    fn egl_bind_api(&mut self, api: u32) -> Result<(), VlcError>;
    fn egl_create_context(
        &mut self,
        display: EglDisplay,
        config: EglConfig,
        attrs: &[i32],
    ) -> Result<EglContext, VlcError>;
    fn egl_destroy_context(&mut self, display: EglDisplay, context: EglContext);
    fn egl_terminate(&mut self, display: EglDisplay);
    fn egl_make_current(
        &mut self,
        display: EglDisplay,
        draw: Option<EglSurface>,
        read: Option<EglSurface>,
        context: Option<EglContext>,
    ) -> Result<(), VlcError>;
    fn egl_swap_buffers(&mut self, display: EglDisplay, surface: EglSurface) -> Result<(), VlcError>;
    fn egl_get_proc_address(&self, procname: &str) -> Option<usize>;

    fn asurfacetexture_new(
        &mut self,
        awindow_opaque_id: u64,
        single_buffer_mode: bool,
    ) -> Result<SurfaceTexture, VlcError>;
    fn asurfacetexture_delete(&mut self, texture_id: u64);
    fn anative_window_set_buffers_geometry(
        &mut self,
        window: &mut NativeWindow,
        width: u32,
        height: u32,
        format: u32,
    );
    fn egl_create_window_surface(
        &mut self,
        display: EglDisplay,
        config: EglConfig,
        window: &NativeWindow,
    ) -> Result<EglSurface, VlcError>;
    fn egl_destroy_surface(&mut self, display: EglDisplay, surface: EglSurface);

    /// Checks GL extensions when the context is current (`vlc_gl_HasExtension`).
    fn gl_has_extension(&self, ext: &str) -> bool;
}

/// Deterministic in-memory EGL/SurfaceTexture backend for testing and simulation.
#[derive(Debug, Clone)]
pub struct InMemoryEglBackend {
    next_id: u64,
    pub version: String,
    pub vendor: String,
    pub extensions: HashSet<String>,
    pub proc_addresses: HashMap<String, usize>,
    pub initialized_displays: HashSet<EglDisplay>,
    pub active_contexts: HashSet<EglContext>,
    pub active_surfaces: HashSet<EglSurface>,
    pub active_textures: HashSet<u64>,
    pub current_draw: Option<EglSurface>,
    pub current_read: Option<EglSurface>,
    pub current_context: Option<EglContext>,
    pub bound_api: Option<u32>,
    pub swap_count: usize,
    pub fail_get_display: bool,
    pub fail_choose_config: bool,
    pub fail_create_surface: bool,
    pub fail_make_current: bool,
}

impl Default for InMemoryEglBackend {
    fn default() -> Self {
        let mut extensions = HashSet::new();
        extensions.insert(REQUIRED_GL_EXTENSION.to_string());
        let mut proc_addresses = HashMap::new();
        proc_addresses.insert("glGetString".to_string(), 0x1001);
        proc_addresses.insert("glGetIntegerv".to_string(), 0x1002);
        Self {
            next_id: 1,
            version: "1.5 Android META-EGL".to_string(),
            vendor: "Android".to_string(),
            extensions,
            proc_addresses,
            initialized_displays: HashSet::new(),
            active_contexts: HashSet::new(),
            active_surfaces: HashSet::new(),
            active_textures: HashSet::new(),
            current_draw: None,
            current_read: None,
            current_context: None,
            bound_api: None,
            swap_count: 0,
            fail_get_display: false,
            fail_choose_config: false,
            fail_create_surface: false,
            fail_make_current: false,
        }
    }
}

impl InMemoryEglBackend {
    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}

impl EglSurfaceTextureBackend for InMemoryEglBackend {
    fn egl_get_display(&mut self) -> Option<EglDisplay> {
        if self.fail_get_display {
            None
        } else {
            Some(EglDisplay(self.alloc_id()))
        }
    }

    fn egl_initialize(&mut self, display: EglDisplay) -> Result<(i32, i32), VlcError> {
        self.initialized_displays.insert(display);
        Ok((1, 5))
    }

    fn egl_query_string(&self, display: EglDisplay, name: i32) -> Option<&str> {
        if !self.initialized_displays.contains(&display) {
            return None;
        }
        match name {
            EGL_VERSION => Some(&self.version),
            EGL_VENDOR => Some(&self.vendor),
            _ => None,
        }
    }

    fn egl_choose_config(
        &mut self,
        display: EglDisplay,
        attrs: &[i32],
    ) -> Result<EglConfig, VlcError> {
        if self.fail_choose_config || !self.initialized_displays.contains(&display) {
            return Err(VlcError::Generic("cannot choose EGL configuration".into()));
        }
        if !attrs.ends_with(&[EGL_NONE]) {
            return Err(VlcError::InvalidArg("EGL config attrs must end with EGL_NONE".into()));
        }
        Ok(EglConfig(self.alloc_id()))
    }

    fn egl_bind_api(&mut self, api: u32) -> Result<(), VlcError> {
        if api != EGL_OPENGL_ES_API {
            return Err(VlcError::Generic("cannot bind EGL OPENGL ES API".into()));
        }
        self.bound_api = Some(api);
        Ok(())
    }

    fn egl_create_context(
        &mut self,
        display: EglDisplay,
        _config: EglConfig,
        attrs: &[i32],
    ) -> Result<EglContext, VlcError> {
        if !self.initialized_displays.contains(&display) || !attrs.ends_with(&[EGL_NONE]) {
            return Err(VlcError::Generic("cannot create EGL context".into()));
        }
        let ctx = EglContext(self.alloc_id());
        self.active_contexts.insert(ctx);
        Ok(ctx)
    }

    fn egl_destroy_context(&mut self, _display: EglDisplay, context: EglContext) {
        self.active_contexts.remove(&context);
    }

    fn egl_terminate(&mut self, display: EglDisplay) {
        self.initialized_displays.remove(&display);
    }

    fn egl_make_current(
        &mut self,
        display: EglDisplay,
        draw: Option<EglSurface>,
        read: Option<EglSurface>,
        context: Option<EglContext>,
    ) -> Result<(), VlcError> {
        if self.fail_make_current || !self.initialized_displays.contains(&display) {
            return Err(VlcError::Generic("eglMakeCurrent failed".into()));
        }
        self.current_draw = draw;
        self.current_read = read;
        self.current_context = context;
        Ok(())
    }

    fn egl_swap_buffers(
        &mut self,
        display: EglDisplay,
        surface: EglSurface,
    ) -> Result<(), VlcError> {
        if !self.initialized_displays.contains(&display)
            || !self.active_surfaces.contains(&surface)
        {
            return Err(VlcError::Generic("eglSwapBuffers failed".into()));
        }
        self.swap_count += 1;
        Ok(())
    }

    fn egl_get_proc_address(&self, procname: &str) -> Option<usize> {
        self.proc_addresses.get(procname).copied()
    }

    fn asurfacetexture_new(
        &mut self,
        _awindow_opaque_id: u64,
        single_buffer_mode: bool,
    ) -> Result<SurfaceTexture, VlcError> {
        let tex_id = self.alloc_id();
        let win_id = self.alloc_id();
        self.active_textures.insert(tex_id);
        Ok(SurfaceTexture {
            id: tex_id,
            window: NativeWindow {
                id: win_id,
                width: 0,
                height: 0,
                format: 0,
            },
            single_buffer_mode,
        })
    }

    fn asurfacetexture_delete(&mut self, texture_id: u64) {
        self.active_textures.remove(&texture_id);
    }

    fn anative_window_set_buffers_geometry(
        &mut self,
        window: &mut NativeWindow,
        width: u32,
        height: u32,
        format: u32,
    ) {
        window.width = width;
        window.height = height;
        window.format = format;
    }

    fn egl_create_window_surface(
        &mut self,
        display: EglDisplay,
        _config: EglConfig,
        _window: &NativeWindow,
    ) -> Result<EglSurface, VlcError> {
        if self.fail_create_surface || !self.initialized_displays.contains(&display) {
            return Err(VlcError::Generic("cannot create EGL window surface".into()));
        }
        let surface = EglSurface(self.alloc_id());
        self.active_surfaces.insert(surface);
        Ok(surface)
    }

    fn egl_destroy_surface(&mut self, _display: EglDisplay, surface: EglSurface) {
        self.active_surfaces.remove(&surface);
    }

    fn gl_has_extension(&self, ext: &str) -> bool {
        self.current_context.is_some() && self.extensions.contains(ext)
    }
}

/// Offscreen OpenGL ES2 `SurfaceTexture` provider (`struct surfacetexture_sys` + `vlc_gl_t`).
#[derive(Debug)]
pub struct EglSurfaceTextureProvider<B: EglSurfaceTextureBackend> {
    backend: Arc<Mutex<B>>,
    device: DecoderDevice,
    fmt_out: VideoFormat,
    offscreen_chroma_out: VlcFourcc,
    current_flip: usize,
    cfgv: Option<EglConfig>,
    current_picture: Option<usize>,
    vctx: VideoCtx,
    egl_info: Option<(String, String)>,
    closed: bool,
}

static NEXT_VCTX_ID: AtomicUsize = AtomicUsize::new(1);

impl<B: EglSurfaceTextureBackend> EglSurfaceTextureProvider<B> {
    /// Opens an offscreen OpenGL ES2 provider (`Open` in `egl_surfacetexture.c`).
    pub fn open(
        backend: Arc<Mutex<B>>,
        device: Option<DecoderDevice>,
        width: u32,
        height: u32,
        gl_cfg: VlcGlConfig,
    ) -> VlcResult<Self> {
        if gl_cfg.need_alpha {
            return Err(VlcError::Unsupported("Cannot support alpha yet".into()));
        }

        let device = match device {
            Some(dev) if dev.device_type == DecoderDeviceType::AWindow => dev,
            _ => return Err(VlcError::Generic("Wrong decoder device".into())),
        };

        let fmt_out = VideoFormat {
            width,
            height,
            visible_width: width,
            visible_height: height,
            chroma: VLC_CODEC_ANDROID_OPAQUE,
        };

        let vctx_id = NEXT_VCTX_ID.fetch_add(1, Ordering::Relaxed) as u64;
        let vctx = VideoCtx {
            id: vctx_id,
            context_type: VideoContextType::AWindow,
            android: AndroidVideoContext::default(),
            pool: None,
            display: None,
            context: None,
            ref_count: 1,
            destroyed: false,
        };

        let mut provider = Self {
            backend,
            device,
            fmt_out,
            offscreen_chroma_out: VLC_CODEC_ANDROID_OPAQUE,
            current_flip: 0,
            cfgv: None,
            current_picture: None,
            vctx,
            egl_info: None,
            closed: false,
        };

        if let Err(err) = provider.init_egl() {
            provider.release_video_context();
            return Err(err);
        }

        if let Err(err) = provider.init_picture_pool() {
            provider.terminate_display_on_error();
            provider.release_video_context();
            return Err(err);
        }

        let first_pic = {
            let pool = provider
                .vctx
                .pool
                .as_mut()
                .ok_or_else(|| VlcError::Generic("picture pool missing".into()))?;
            pool.acquire()?
        };
        provider.current_picture = Some(first_pic);

        provider.vctx.android = AndroidVideoContext {
            has_texture: false,
            has_render: false,
            has_render_ts: false,
            has_get_texture: true,
        };

        if let Err(err) = provider.make_current() {
            provider.cleanup_on_open_error();
            return Err(err);
        }

        let has_image_external = {
            let b = provider
                .backend
                .lock()
                .map_err(|_| VlcError::Generic("backend mutex poisoned".into()))?;
            b.gl_has_extension(REQUIRED_GL_EXTENSION)
        };
        provider.release_current();

        if !has_image_external {
            provider.cleanup_on_open_error();
            return Err(VlcError::Generic(format!(
                "{REQUIRED_GL_EXTENSION} is not available, disabling egl_surfacetexture."
            )));
        }

        Ok(provider)
    }

    /// Initializes EGL display, config, OpenGL ES2 API, and context (`InitEGL`).
    fn init_egl(&mut self) -> VlcResult<()> {
        let mut b = self
            .backend
            .lock()
            .map_err(|_| VlcError::Generic("backend mutex poisoned".into()))?;

        let display = b
            .egl_get_display()
            .ok_or_else(|| VlcError::Generic("EGL_NO_DISPLAY".into()))?;
        self.vctx.display = Some(display);

        if let Err(err) = b.egl_initialize(display) {
            b.egl_terminate(display);
            self.vctx.display = None;
            return Err(err);
        }

        let ver = b.egl_query_string(display, EGL_VERSION).unwrap_or("").to_string();
        let vendor = b.egl_query_string(display, EGL_VENDOR).unwrap_or("").to_string();
        self.egl_info = Some((ver, vendor));

        let cfg = match b.egl_choose_config(display, EGL_CONFIG_ATTRS) {
            Ok(c) => c,
            Err(err) => {
                b.egl_terminate(display);
                self.vctx.display = None;
                return Err(err);
            }
        };
        self.cfgv = Some(cfg);

        if let Err(err) = b.egl_bind_api(EGL_OPENGL_ES_API) {
            b.egl_terminate(display);
            self.vctx.display = None;
            return Err(err);
        }

        let ctx = match b.egl_create_context(display, cfg, EGL_CONTEXT_ATTRS) {
            Ok(c) => c,
            Err(err) => {
                b.egl_terminate(display);
                self.vctx.display = None;
                return Err(err);
            }
        };
        self.vctx.context = Some(ctx);

        Ok(())
    }

    /// Creates a `PictureContext` backed by a `SurfaceTexture` and `EGLSurface` (`CreatePictureContext`).
    fn create_picture_context(&mut self) -> VlcResult<PictureContext> {
        let display = self
            .vctx
            .display
            .ok_or_else(|| VlcError::Generic("EGL display not initialized".into()))?;
        let cfg = self
            .cfgv
            .ok_or_else(|| VlcError::Generic("EGL config not selected".into()))?;

        let mut b = self
            .backend
            .lock()
            .map_err(|_| VlcError::Generic("backend mutex poisoned".into()))?;

        let mut texture = b.asurfacetexture_new(self.device.opaque_id, false)?;
        b.anative_window_set_buffers_geometry(
            &mut texture.window,
            self.fmt_out.width,
            self.fmt_out.height,
            AHARDWAREBUFFER_FORMAT_BLOB,
        );

        let surface = match b.egl_create_window_surface(display, cfg, &texture.window) {
            Ok(s) => s,
            Err(err) => {
                b.asurfacetexture_delete(texture.id);
                return Err(err);
            }
        };

        Ok(PictureContext {
            surface,
            texture,
            video_context_id: self.vctx.id,
            hold_count: 1,
        })
    }

    /// Allocates `BUFFER_COUNT` pictures and wraps them in a `PicturePool` (`InitPicturePool`).
    fn init_picture_pool(&mut self) -> VlcResult<()> {
        let mut pictures = Vec::with_capacity(BUFFER_COUNT);
        for index in 0..BUFFER_COUNT {
            match self.create_picture_context() {
                Ok(ctx) => {
                    pictures.push(OffscreenPicture {
                        index,
                        format: self.fmt_out,
                        context: Some(ctx),
                        released: false,
                    });
                }
                Err(err) => {
                    // Roll back already-created surfaces/textures cleanly.
                    if let Some(display) = self.vctx.display {
                        if let Ok(mut b) = self.backend.lock() {
                            for pic in pictures {
                                if let Some(ctx) = pic.context {
                                    b.egl_destroy_surface(display, ctx.surface);
                                    b.asurfacetexture_delete(ctx.texture.id);
                                }
                            }
                        }
                    }
                    return Err(err);
                }
            }
        }

        self.vctx.pool = Some(PicturePool::new(pictures)?);
        Ok(())
    }

    /// Binds the current picture's EGL surface and context (`MakeCurrent`).
    pub fn make_current(&mut self) -> VlcResult<()> {
        let current_idx = self
            .current_picture
            .ok_or_else(|| VlcError::Generic("no current offscreen picture mapped".into()))?;
        let display = self
            .vctx
            .display
            .ok_or_else(|| VlcError::Generic("no EGL display".into()))?;
        let context = self
            .vctx
            .context
            .ok_or_else(|| VlcError::Generic("no EGL context".into()))?;
        let surface = self
            .vctx
            .pool
            .as_ref()
            .and_then(|pool| pool.get(current_idx))
            .and_then(|pic| pic.context.as_ref())
            .map(|ctx| ctx.surface)
            .ok_or_else(|| VlcError::Generic("current picture missing context".into()))?;

        let mut b = self
            .backend
            .lock()
            .map_err(|_| VlcError::Generic("backend mutex poisoned".into()))?;
        b.egl_make_current(display, Some(surface), Some(surface), Some(context))
    }

    /// Unbinds the active EGL surface and context (`ReleaseCurrent`).
    pub fn release_current(&mut self) {
        if let Some(display) = self.vctx.display {
            if let Ok(mut b) = self.backend.lock() {
                let _ = b.egl_make_current(display, None, None, None);
            }
        }
    }

    /// Looks up an OpenGL ES2 / EGL extension symbol (`GetSymbol`).
    pub fn get_proc_address(&self, procname: &str) -> Option<usize> {
        self.backend
            .lock()
            .ok()
            .and_then(|b| b.egl_get_proc_address(procname))
    }

    /// Swaps the active offscreen surface and switches to the next pooled picture (`SwapOffscreen`).
    ///
    /// Returns the index of the swapped-out picture whose `SurfaceTexture` now holds
    /// the rendered frame.
    pub fn swap_offscreen(&mut self) -> VlcResult<usize> {
        let current_idx = self
            .current_picture
            .ok_or_else(|| VlcError::Generic("no current picture to swap".into()))?;
        let display = self
            .vctx
            .display
            .ok_or_else(|| VlcError::Generic("no EGL display".into()))?;
        let context = self
            .vctx
            .context
            .ok_or_else(|| VlcError::Generic("no EGL context".into()))?;

        let current_surface = self
            .vctx
            .pool
            .as_ref()
            .and_then(|pool| pool.get(current_idx))
            .and_then(|pic| pic.context.as_ref())
            .map(|ctx| ctx.surface)
            .ok_or_else(|| VlcError::Generic("current picture missing context".into()))?;

        let next_idx = {
            let pool = self
                .vctx
                .pool
                .as_mut()
                .ok_or_else(|| VlcError::Generic("picture pool missing".into()))?;
            pool.acquire()?
        };

        // Resolve the newly acquired surface before mutating EGL state.
        let next_surface = match self
            .vctx
            .pool
            .as_ref()
            .and_then(|pool| pool.get(next_idx))
            .and_then(|pic| pic.context.as_ref())
            .map(|ctx| ctx.surface)
        {
            Some(surface) => surface,
            None => {
                let _ = self.release_picture(next_idx);
                return Err(VlcError::Generic("next picture missing context".into()));
            }
        };

        let swap_res: VlcResult<()> = {
            match self.backend.lock() {
                Ok(mut b) => b.egl_swap_buffers(display, current_surface).and_then(|()| {
                    b.egl_make_current(
                        display,
                        Some(next_surface),
                        Some(next_surface),
                        Some(context),
                    )
                }),
                Err(_) => Err(VlcError::Generic("backend mutex poisoned".into())),
            }
        };
        if let Err(err) = swap_res {
            let _ = self.release_picture(next_idx);
            return Err(err);
        }

        self.current_picture = Some(next_idx);
        self.current_flip = self.current_flip.wrapping_add(1);
        Ok(current_idx)
    }

    /// Returns a checked-out picture back to the pool (`picture_Release`).
    pub fn release_picture(&mut self, index: usize) -> VlcResult<()> {
        let pool = self
            .vctx
            .pool
            .as_mut()
            .ok_or_else(|| VlcError::Generic("picture pool missing".into()))?;
        pool.release(index)
    }

    /// Returns the `SurfaceTexture` associated with a picture (`PictureContextGetTexture`).
    pub fn picture_get_texture(&self, index: usize) -> Option<&SurfaceTexture> {
        self.vctx
            .pool
            .as_ref()?
            .get(index)?
            .context
            .as_ref()
            .map(|ctx| ctx.texture())
    }

    /// Closes the OpenGL offscreen provider (`Close`).
    ///
    /// Releases `current_picture` and drops the provider's reference to `offscreen_vctx_out`.
    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        if let Some(current_idx) = self.current_picture.take() {
            let _ = self.release_picture(current_idx);
        }
        self.release_video_context();
    }

    /// Decrements the video context reference count and destroys resources at zero.
    pub fn release_video_context(&mut self) {
        if self.vctx.destroyed {
            return;
        }
        if self.vctx.ref_count > 1 {
            self.vctx.ref_count -= 1;
            return;
        }
        self.vctx.ref_count = 0;
        self.destroy_video_context();
    }

    /// Destroys all surfaces, textures, picture pool, EGL context, and EGL display (`DestroyVideoContext`).
    ///
    /// Kept separate from `close()` to avoid `eglDestroySurface()` deadlocks when
    /// external downstream consumers still hold a picture/video-context reference.
    fn destroy_video_context(&mut self) {
        if self.vctx.destroyed {
            return;
        }
        self.vctx.destroyed = true;

        let display = self.vctx.display.take();
        let context = self.vctx.context.take();

        if let Ok(mut b) = self.backend.lock() {
            if let Some(mut pool) = self.vctx.pool.take() {
                for pic in pool.pictures_mut() {
                    if let Some(ctx) = pic.context.take() {
                        if let Some(dpy) = display {
                            b.egl_destroy_surface(dpy, ctx.surface);
                        }
                        b.asurfacetexture_delete(ctx.texture.id);
                    }
                    pic.released = true;
                }
            }
            if let (Some(dpy), Some(ctx)) = (display, context) {
                b.egl_destroy_context(dpy, ctx);
            }
            if let Some(dpy) = display {
                b.egl_terminate(dpy);
            }
        }
    }

    fn terminate_display_on_error(&mut self) {
        if let Some(display) = self.vctx.display.take() {
            if let Ok(mut b) = self.backend.lock() {
                if let Some(ctx) = self.vctx.context.take() {
                    b.egl_destroy_context(display, ctx);
                }
                b.egl_terminate(display);
            }
        }
    }

    fn cleanup_on_open_error(&mut self) {
        if let Some(current_idx) = self.current_picture.take() {
            let _ = self.release_picture(current_idx);
        }
        self.destroy_video_context();
    }

    pub fn fmt_out(&self) -> VideoFormat {
        self.fmt_out
    }

    pub fn offscreen_chroma_out(&self) -> VlcFourcc {
        self.offscreen_chroma_out
    }

    pub fn current_picture_index(&self) -> Option<usize> {
        self.current_picture
    }

    pub fn current_flip(&self) -> usize {
        self.current_flip
    }

    pub fn egl_info(&self) -> Option<(&str, &str)> {
        self.egl_info
            .as_ref()
            .map(|(ver, vendor)| (ver.as_str(), vendor.as_str()))
    }

    pub fn video_ctx(&self) -> &VideoCtx {
        &self.vctx
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }
}

impl<B: EglSurfaceTextureBackend> Drop for EglSurfaceTextureProvider<B> {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_rejects_alpha_and_invalid_device() {
        let backend = Arc::new(Mutex::new(InMemoryEglBackend::default()));

        let alpha_err = EglSurfaceTextureProvider::open(
            Arc::clone(&backend),
            Some(DecoderDevice::awindow(42)),
            1920,
            1080,
            VlcGlConfig { need_alpha: true },
        )
        .unwrap_err();
        assert_eq!(
            alpha_err,
            VlcError::Unsupported("Cannot support alpha yet".into())
        );

        let dev_err = EglSurfaceTextureProvider::open(
            Arc::clone(&backend),
            Some(DecoderDevice {
                device_type: DecoderDeviceType::None,
                opaque_id: 0,
            }),
            1920,
            1080,
            VlcGlConfig { need_alpha: false },
        )
        .unwrap_err();
        assert_eq!(dev_err, VlcError::Generic("Wrong decoder device".into()));
    }

    #[test]
    fn open_swap_release_and_close_lifecycle() {
        let backend = Arc::new(Mutex::new(InMemoryEglBackend::default()));
        let mut provider = EglSurfaceTextureProvider::open(
            Arc::clone(&backend),
            Some(DecoderDevice::awindow(7)),
            1280,
            720,
            VlcGlConfig::default(),
        )
        .expect("open should succeed");

        assert_eq!(provider.offscreen_chroma_out(), VLC_CODEC_ANDROID_OPAQUE);
        assert_eq!(provider.fmt_out().width, 1280);
        assert_eq!(provider.fmt_out().height, 720);
        assert_eq!(provider.current_picture_index(), Some(0));
        assert_eq!(
            provider.egl_info(),
            Some(("1.5 Android META-EGL", "Android"))
        );

        // Verify buffer geometry and SurfaceTexture accessor.
        let tex0 = provider.picture_get_texture(0).expect("texture 0");
        assert_eq!(tex0.window.width, 1280);
        assert_eq!(tex0.window.height, 720);
        assert_eq!(tex0.window.format, AHARDWAREBUFFER_FORMAT_BLOB);

        // Swap offscreen twice across the 3-buffer pool, then release the first frame.
        provider.make_current().expect("make_current");
        let out0 = provider.swap_offscreen().expect("swap 0");
        assert_eq!(out0, 0);
        assert_eq!(provider.current_picture_index(), Some(1));

        let out1 = provider.swap_offscreen().expect("swap 1");
        assert_eq!(out1, 1);
        assert_eq!(provider.current_picture_index(), Some(2));

        // Pool is now exhausted until a consumer releases an exported picture.
        assert!(provider.swap_offscreen().is_err());

        provider.release_picture(out0).expect("release picture 0");
        let out2 = provider.swap_offscreen().expect("swap 2");
        assert_eq!(out2, 2);
        assert_eq!(provider.current_picture_index(), Some(0));
        assert_eq!(provider.current_flip(), 3);

        provider.release_picture(out1).expect("release picture 1");
        provider.release_picture(out2).expect("release picture 2");
        provider.close();

        assert!(provider.is_closed());
        assert!(provider.video_ctx().destroyed);

        let b = backend.lock().unwrap();
        assert!(b.active_surfaces.is_empty());
        assert!(b.active_textures.is_empty());
        assert!(b.active_contexts.is_empty());
        assert!(b.initialized_displays.is_empty());
        assert_eq!(b.swap_count, 3);
    }

    #[test]
    fn open_fails_cleanly_without_image_external_extension() {
        let mut raw_backend = InMemoryEglBackend::default();
        raw_backend.extensions.remove(REQUIRED_GL_EXTENSION);
        let backend = Arc::new(Mutex::new(raw_backend));

        let err = EglSurfaceTextureProvider::open(
            Arc::clone(&backend),
            Some(DecoderDevice::awindow(99)),
            640,
            480,
            VlcGlConfig::default(),
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Generic(msg) if msg.contains(REQUIRED_GL_EXTENSION)));

        let b = backend.lock().unwrap();
        assert!(b.active_surfaces.is_empty());
        assert!(b.active_textures.is_empty());
        assert!(b.active_contexts.is_empty());
        assert!(b.initialized_displays.is_empty());
    }

    #[test]
    fn get_proc_address_and_surface_failure_rollback() {
        let backend = Arc::new(Mutex::new(InMemoryEglBackend::default()));
        {
            let provider = EglSurfaceTextureProvider::open(
                Arc::clone(&backend),
                Some(DecoderDevice::awindow(1)),
                320,
                240,
                VlcGlConfig::default(),
            )
            .expect("open");
            assert_eq!(provider.get_proc_address("glGetString"), Some(0x1001));
            assert_eq!(provider.get_proc_address("glUnknown"), None);
        }

        let failing_backend = Arc::new(Mutex::new(InMemoryEglBackend {
            fail_create_surface: true,
            ..InMemoryEglBackend::default()
        }));
        let err = EglSurfaceTextureProvider::open(
            Arc::clone(&failing_backend),
            Some(DecoderDevice::awindow(1)),
            320,
            240,
            VlcGlConfig::default(),
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        let b = failing_backend.lock().unwrap();
        assert!(b.active_textures.is_empty());
        assert!(b.initialized_displays.is_empty());
    }
}
