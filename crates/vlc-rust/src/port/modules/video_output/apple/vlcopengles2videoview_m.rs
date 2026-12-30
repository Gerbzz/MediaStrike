//! Pure-Rust port of `videolan/vlc` `modules/video_output/apple/VLCOpenGLES2VideoView.m`.
//!
//! iOS OpenGL ES 2 video output provider backed by `CAEAGLLayer` and `EAGLContext`.
//!
//! # Upstream Provenance
//! - Source: `modules/video_output/apple/VLCOpenGLES2VideoView.m` (`videolan/vlc`)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later.
//! - Copyright (C) 2001-2017 VLC authors and VideoLAN
//! - Copyright (C) 2021 Videolabs

#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// RunLoop custom mode used by `vlc_dispatch_sync` to avoid deadlocks between
/// the window module (main thread) and the display module.
pub const VLC_RUNLOOP_WINDOW_MODE: &str = "org.videolan.vlccore.window";

/// Default Apple `CFRunLoopCommonModes` mode name.
pub const CF_RUNLOOP_COMMON_MODES: &str = "kCFRunLoopCommonModes";

/// OpenGL ES 2 API selector matching `kEAGLRenderingAPIOpenGLES2`.
pub const EAGL_RENDERING_API_OPENGLES2: u32 = 2;

/// Default EAGL drawable color format (`kEAGLColorFormatRGBA8`).
pub const EAGL_COLOR_FORMAT_RGBA8: &str = "kEAGLColorFormatRGBA8";

/// `CAEAGLLayer` drawable property key for color format.
pub const EAGL_DRAWABLE_PROPERTY_COLOR_FORMAT: &str = "kEAGLDrawablePropertyColorFormat";

/// OpenGL ES 2 constants used during framebuffer/renderbuffer reset and presentation.
pub const GL_FRAMEBUFFER: u32 = 0x8D40;
pub const GL_RENDERBUFFER: u32 = 0x8D41;
pub const GL_COLOR_ATTACHMENT0: u32 = 0x8CE0;
pub const GL_FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;

/// Module descriptor metadata mirroring `vlc_module_begin()` in `VLCOpenGLES2VideoView.m`.
pub const MODULE_SHORTNAME: &str = "CAEAGL";
pub const MODULE_DESCRIPTION: &str = "CAEAGL provider for OpenGL";
pub const MODULE_CAPABILITY: &str = "opengl es2";
pub const MODULE_SCORE: i32 = 50;
pub const MODULE_SHORTCUT: &str = "caeagl";
pub const SUBCAT_VIDEO_VOUT: i32 = 303;

/// Default bounded wait timeout when waiting for an attached GL context to release
/// before entering the background.
pub const DEFAULT_GL_DETACH_TIMEOUT: Duration = Duration::from_secs(2);

/// UIView autoresizing mask flags (`UIViewAutoresizingFlexibleWidth | UIViewAutoresizingFlexibleHeight`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct UiViewAutoresizing(pub u32);

impl UiViewAutoresizing {
    pub const NONE: Self = Self(0);
    pub const FLEXIBLE_WIDTH: Self = Self(1 << 1);
    pub const FLEXIBLE_HEIGHT: Self = Self(1 << 4);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }
}

/// UIView content mode (`UIViewContentMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum UiViewContentMode {
    #[default]
    ScaleToFill,
    ScaleAspectFit,
    ScaleAspectFill,
}

/// 2D point (`CGPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgPoint {
    pub x: f64,
    pub y: f64,
}

/// 2D size (`CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgSize {
    pub width: f64,
    pub height: f64,
}

/// 2D rectangle (`CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgRect {
    pub origin: CgPoint,
    pub size: CgSize,
}

impl CgRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: CgPoint { x, y },
            size: CgSize { width, height },
        }
    }
}

/// Opaque identifier for an `EAGLContext` managed by a backend.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EaglContextId(pub u64);

/// Opaque identifier for a parent `UIView` container.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ViewContainerId(pub u64);

/// Opaque identifier for a `CAEAGLLayer`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct CaeaglLayerId(pub u64);

/// Drawable properties of a `CAEAGLLayer`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EaglDrawableProperties {
    pub color_format: String,
    pub opaque: bool,
}

impl Default for EaglDrawableProperties {
    fn default() -> Self {
        Self {
            color_format: EAGL_COLOR_FORMAT_RGBA8.to_string(),
            opaque: true,
        }
    }
}

/// iOS application lifecycle states (`UIApplicationState`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum UiApplicationState {
    #[default]
    Active,
    Inactive,
    Background,
}

/// Application state notifications registered on `NSNotificationCenter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ApplicationNotification {
    WillEnterForeground,
    DidEnterBackground,
    WillResignActive,
    DidBecomeActive,
}

impl ApplicationNotification {
    /// Returns the exact Objective-C `NSNotificationName` string.
    pub const fn as_notification_name(self) -> &'static str {
        match self {
            Self::WillEnterForeground => "UIApplicationWillEnterForegroundNotification",
            Self::DidEnterBackground => "UIApplicationDidEnterBackgroundNotification",
            Self::WillResignActive => "UIApplicationWillResignActiveNotification",
            Self::DidBecomeActive => "UIApplicationDidBecomeActiveNotification",
        }
    }

    /// Parses an `NSNotificationName` string into an `ApplicationNotification`.
    pub fn from_notification_name(name: &str) -> Option<Self> {
        match name {
            "UIApplicationWillEnterForegroundNotification" => Some(Self::WillEnterForeground),
            "UIApplicationDidEnterBackgroundNotification" => Some(Self::DidEnterBackground),
            "UIApplicationWillResignActiveNotification" => Some(Self::WillResignActive),
            "UIApplicationDidBecomeActiveNotification" => Some(Self::DidBecomeActive),
            _ => None,
        }
    }
}

/// Window type (`vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    Dummy,
    NsObject,
    Xid,
    Hwnd,
    Wayland,
    AndroidNative,
}

/// Window handle payload modeled safely for `attachToWindow:`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum VlcWindowHandle {
    #[default]
    Nil,
    /// Pointer does not respond to `isKindOfClass:`.
    NotObjCObject,
    /// Objective-C object is not a subclass of `UIView`.
    NotUiView,
    /// Simulates an Objective-C `NSException` raised while interacting with the container.
    Exception { name: String, reason: String },
    /// Valid `UIView` container reference.
    UiView(ViewContainerId),
}

/// VLC window descriptor (`vlc_window_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub handle: VlcWindowHandle,
    pub bounds: CgRect,
    pub screen_scale: f64,
}

impl Default for VlcWindow {
    fn default() -> Self {
        Self {
            window_type: VlcWindowType::NsObject,
            handle: VlcWindowHandle::Nil,
            bounds: CgRect::new(0.0, 0.0, 0.0, 0.0),
            screen_scale: 1.0,
        }
    }
}

/// OpenGL surface configuration (`struct vlc_gl_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlCfg {
    pub need_alpha: bool,
}

/// Diagnostic log entry emitted by the video view or OpenGL provider.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GlLogMessage {
    pub is_error: bool,
    pub message: String,
}

/// Safe abstraction over the iOS `UIKit` + `EAGL` + OpenGL ES 2 host runtime.
///
/// Production bindings implement this trait over Apple frameworks; unit tests
/// use [`SimulatedEaglBackend`].
pub trait EaglHostBackend: Send + Sync + 'static {
    /// Returns the current `[UIApplication sharedApplication].applicationState`.
    fn application_state(&self) -> UiApplicationState;

    /// Executes `work` synchronously on the main `CFRunLoop` under the given modes
    /// (mirroring `vlc_dispatch_sync`).
    fn dispatch_sync_main(&self, modes: &[&str], work: &mut dyn FnMut());

    /// Enqueues `work` asynchronously on the main queue (`dispatch_async(dispatch_get_main_queue(), ...)`).
    fn dispatch_async_main(&self, work: Box<dyn FnOnce() + Send>);

    /// Creates a new `EAGLContext` for `api` (e.g. `EAGL_RENDERING_API_OPENGLES2`).
    fn create_eagl_context(&self, api: u32) -> Option<EaglContextId>;

    /// Drops an `EAGLContext` reference (`_eaglContext = nil`).
    fn release_eagl_context(&self, ctx: EaglContextId);

    /// Returns `[EAGLContext currentContext]`.
    fn current_eagl_context(&self) -> Option<EaglContextId>;

    /// Sets `[EAGLContext setCurrentContext:ctx]`.
    fn set_current_eagl_context(&self, ctx: Option<EaglContextId>) -> bool;

    /// Creates/configures the `CAEAGLLayer` associated with the view.
    fn create_layer(&self, props: &EaglDrawableProperties) -> CaeaglLayerId;

    /// Attaches the view to a parent `UIView` container (`[viewContainer addSubview:self]`).
    fn add_subview(&self, container: ViewContainerId, view_id: u64, frame: CgRect) -> VlcResult<()>;

    /// Detaches the view from its superview (`[self removeFromSuperview]`).
    fn remove_from_superview(&self, view_id: u64);

    /// Registers a notification observer on `[NSNotificationCenter defaultCenter]`.
    fn add_observer(&self, view_id: u64, notification: ApplicationNotification);

    /// Unregisters a notification observer on `[NSNotificationCenter defaultCenter]`.
    fn remove_observer(&self, view_id: u64, notification: ApplicationNotification);

    /// `glDeleteFramebuffers(1, &fb)`
    fn gl_delete_framebuffer(&self, fb: u32);

    /// `glDeleteRenderbuffers(1, &rb)`
    fn gl_delete_renderbuffer(&self, rb: u32);

    /// `glGenFramebuffers(1, &fb)` + `glBindFramebuffer(GL_FRAMEBUFFER, fb)`
    fn gl_gen_and_bind_framebuffer(&self) -> u32;

    /// `glGenRenderbuffers(1, &rb)` + `glBindRenderbuffer(GL_RENDERBUFFER, rb)`
    fn gl_gen_and_bind_renderbuffer(&self) -> u32;

    /// `[eaglContext renderbufferStorage:GL_RENDERBUFFER fromDrawable:layer]`
    fn renderbuffer_storage_from_drawable(
        &self,
        ctx: EaglContextId,
        target: u32,
        layer: CaeaglLayerId,
    ) -> bool;

    /// `glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_RENDERBUFFER, rb)`
    fn gl_framebuffer_renderbuffer(
        &self,
        target: u32,
        attachment: u32,
        renderbuffer_target: u32,
        rb: u32,
    );

    /// `glCheckFramebufferStatus(GL_FRAMEBUFFER)`
    fn gl_check_framebuffer_status(&self, target: u32) -> u32;

    /// `[eaglContext presentRenderbuffer:GL_RENDERBUFFER]`
    fn present_renderbuffer(&self, ctx: EaglContextId, target: u32) -> bool;

    /// `glFinish()`
    fn gl_finish(&self);

    /// `dlsym(RTLD_DEFAULT, name)` symbol lookup.
    fn get_proc_address(&self, name: &str) -> Option<usize>;
}

/// Deterministic, thread-safe in-memory [`EaglHostBackend`] faithfully tracking
/// contexts, framebuffers, renderbuffers, observers, subviews, and GL flushes.
#[derive(Debug)]
pub struct SimulatedEaglBackend {
    inner: Mutex<SimulatedState>,
}

#[derive(Debug)]
struct SimulatedState {
    app_state: UiApplicationState,
    next_id: u64,
    next_fb: u32,
    next_rb: u32,
    current_context: Option<EaglContextId>,
    live_contexts: HashSet<EaglContextId>,
    live_framebuffers: HashSet<u32>,
    live_renderbuffers: HashSet<u32>,
    bound_framebuffer: u32,
    bound_renderbuffer: u32,
    framebuffer_status: u32,
    fail_context_creation: bool,
    fail_set_current_context: bool,
    subviews: HashMap<u64, (ViewContainerId, CgRect)>,
    observers: HashMap<u64, HashSet<ApplicationNotification>>,
    layers: HashMap<CaeaglLayerId, EaglDrawableProperties>,
    last_dispatch_modes: Vec<String>,
    present_count: u64,
    gl_finish_count: u64,
    symbols: HashMap<String, usize>,
}

impl Default for SimulatedEaglBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl SimulatedEaglBackend {
    pub fn new() -> Self {
        let mut symbols = HashMap::new();
        symbols.insert("glClear".to_string(), 0x1001);
        symbols.insert("glDrawArrays".to_string(), 0x1002);
        symbols.insert("glUseProgram".to_string(), 0x1003);

        Self {
            inner: Mutex::new(SimulatedState {
                app_state: UiApplicationState::Active,
                next_id: 1,
                next_fb: 1,
                next_rb: 1,
                current_context: None,
                live_contexts: HashSet::new(),
                live_framebuffers: HashSet::new(),
                live_renderbuffers: HashSet::new(),
                bound_framebuffer: 0,
                bound_renderbuffer: 0,
                framebuffer_status: GL_FRAMEBUFFER_COMPLETE,
                fail_context_creation: false,
                fail_set_current_context: false,
                subviews: HashMap::new(),
                observers: HashMap::new(),
                layers: HashMap::new(),
                last_dispatch_modes: Vec::new(),
                present_count: 0,
                gl_finish_count: 0,
                symbols,
            }),
        }
    }

    pub fn set_application_state(&self, state: UiApplicationState) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.app_state = state;
        }
    }

    pub fn set_framebuffer_status(&self, status: u32) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.framebuffer_status = status;
        }
    }

    pub fn set_fail_context_creation(&self, fail: bool) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.fail_context_creation = fail;
        }
    }

    pub fn set_fail_set_current_context(&self, fail: bool) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.fail_set_current_context = fail;
        }
    }

    pub fn register_symbol(&self, name: impl Into<String>, addr: usize) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.symbols.insert(name.into(), addr);
        }
    }

    pub fn present_count(&self) -> u64 {
        self.inner.lock().map(|g| g.present_count).unwrap_or(0)
    }

    pub fn gl_finish_count(&self) -> u64 {
        self.inner.lock().map(|g| g.gl_finish_count).unwrap_or(0)
    }

    pub fn live_context_count(&self) -> usize {
        self.inner.lock().map(|g| g.live_contexts.len()).unwrap_or(0)
    }

    pub fn live_framebuffer_count(&self) -> usize {
        self.inner.lock().map(|g| g.live_framebuffers.len()).unwrap_or(0)
    }

    pub fn live_renderbuffer_count(&self) -> usize {
        self.inner.lock().map(|g| g.live_renderbuffers.len()).unwrap_or(0)
    }

    pub fn subview_count(&self) -> usize {
        self.inner.lock().map(|g| g.subviews.len()).unwrap_or(0)
    }

    pub fn observer_count(&self, view_id: u64) -> usize {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.observers.get(&view_id).map(|s| s.len()))
            .unwrap_or(0)
    }

    pub fn last_dispatch_modes(&self) -> Vec<String> {
        self.inner
            .lock()
            .map(|g| g.last_dispatch_modes.clone())
            .unwrap_or_default()
    }
}

impl EaglHostBackend for SimulatedEaglBackend {
    fn application_state(&self) -> UiApplicationState {
        self.inner
            .lock()
            .map(|g| g.app_state)
            .unwrap_or(UiApplicationState::Background)
    }

    fn dispatch_sync_main(&self, modes: &[&str], work: &mut dyn FnMut()) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.last_dispatch_modes = modes.iter().map(|s| (*s).to_string()).collect();
        }
        work();
    }

    fn dispatch_async_main(&self, work: Box<dyn FnOnce() + Send>) {
        work();
    }

    fn create_eagl_context(&self, api: u32) -> Option<EaglContextId> {
        if api != EAGL_RENDERING_API_OPENGLES2 {
            return None;
        }
        let mut guard = self.inner.lock().ok()?;
        if guard.fail_context_creation {
            return None;
        }
        let id = EaglContextId(guard.next_id);
        guard.next_id += 1;
        guard.live_contexts.insert(id);
        Some(id)
    }

    fn release_eagl_context(&self, ctx: EaglContextId) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.live_contexts.remove(&ctx);
            if guard.current_context == Some(ctx) {
                guard.current_context = None;
            }
        }
    }

    fn current_eagl_context(&self) -> Option<EaglContextId> {
        self.inner.lock().ok().and_then(|g| g.current_context)
    }

    fn set_current_eagl_context(&self, ctx: Option<EaglContextId>) -> bool {
        let Ok(mut guard) = self.inner.lock() else {
            return false;
        };
        if guard.fail_set_current_context && ctx.is_some() {
            return false;
        }
        if let Some(id) = ctx {
            if !guard.live_contexts.contains(&id) {
                return false;
            }
        }
        guard.current_context = ctx;
        true
    }

    fn create_layer(&self, props: &EaglDrawableProperties) -> CaeaglLayerId {
        let mut guard = self.inner.lock().expect("simulated backend lock poisoned");
        let id = CaeaglLayerId(guard.next_id);
        guard.next_id += 1;
        guard.layers.insert(id, props.clone());
        id
    }

    fn add_subview(&self, container: ViewContainerId, view_id: u64, frame: CgRect) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("backend lock poisoned".into()))?;
        guard.subviews.insert(view_id, (container, frame));
        Ok(())
    }

    fn remove_from_superview(&self, view_id: u64) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.subviews.remove(&view_id);
        }
    }

    fn add_observer(&self, view_id: u64, notification: ApplicationNotification) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.observers.entry(view_id).or_default().insert(notification);
        }
    }

    fn remove_observer(&self, view_id: u64, notification: ApplicationNotification) {
        if let Ok(mut guard) = self.inner.lock() {
            if let Some(set) = guard.observers.get_mut(&view_id) {
                set.remove(&notification);
            }
        }
    }

    fn gl_delete_framebuffer(&self, fb: u32) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.live_framebuffers.remove(&fb);
            if guard.bound_framebuffer == fb {
                guard.bound_framebuffer = 0;
            }
        }
    }

    fn gl_delete_renderbuffer(&self, rb: u32) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.live_renderbuffers.remove(&rb);
            if guard.bound_renderbuffer == rb {
                guard.bound_renderbuffer = 0;
            }
        }
    }

    fn gl_gen_and_bind_framebuffer(&self) -> u32 {
        let mut guard = self.inner.lock().expect("simulated backend lock poisoned");
        let fb = guard.next_fb;
        guard.next_fb += 1;
        guard.live_framebuffers.insert(fb);
        guard.bound_framebuffer = fb;
        fb
    }

    fn gl_gen_and_bind_renderbuffer(&self) -> u32 {
        let mut guard = self.inner.lock().expect("simulated backend lock poisoned");
        let rb = guard.next_rb;
        guard.next_rb += 1;
        guard.live_renderbuffers.insert(rb);
        guard.bound_renderbuffer = rb;
        rb
    }

    fn renderbuffer_storage_from_drawable(
        &self,
        ctx: EaglContextId,
        target: u32,
        layer: CaeaglLayerId,
    ) -> bool {
        let Ok(guard) = self.inner.lock() else {
            return false;
        };
        target == GL_RENDERBUFFER
            && guard.live_contexts.contains(&ctx)
            && guard.layers.contains_key(&layer)
            && guard.bound_renderbuffer != 0
    }

    fn gl_framebuffer_renderbuffer(
        &self,
        _target: u32,
        _attachment: u32,
        _renderbuffer_target: u32,
        _rb: u32,
    ) {
    }

    fn gl_check_framebuffer_status(&self, _target: u32) -> u32 {
        self.inner
            .lock()
            .map(|g| g.framebuffer_status)
            .unwrap_or(0)
    }

    fn present_renderbuffer(&self, ctx: EaglContextId, target: u32) -> bool {
        let Ok(mut guard) = self.inner.lock() else {
            return false;
        };
        if target != GL_RENDERBUFFER || !guard.live_contexts.contains(&ctx) {
            return false;
        }
        guard.present_count += 1;
        true
    }

    fn gl_finish(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.gl_finish_count += 1;
        }
    }

    fn get_proc_address(&self, name: &str) -> Option<usize> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.symbols.get(name).copied())
    }
}

/// Internal mutex-guarded synchronization state matching `VLCOpenGLES2VideoView`'s
/// ivars (`_mutex`, `_gl_attached_wait`, `_gl_attached`, `_bufferNeedReset`,
/// `_appActive`, `_eaglEnabled`, `_eaglContext`, `_previousEaglContext`,
/// `_renderBuffer`, `_frameBuffer`).
#[derive(Debug)]
struct ViewSyncState {
    gl_attached: bool,
    buffer_need_reset: bool,
    app_active: bool,
    eagl_enabled: bool,
    eagl_context: Option<EaglContextId>,
    previous_eagl_context: Option<EaglContextId>,
    render_buffer: u32,
    frame_buffer: u32,
    frame: CgRect,
    content_scale_factor: f64,
    attached_container: Option<ViewContainerId>,
    logs: Vec<GlLogMessage>,
}

/// Pure-Rust representation of `VLCOpenGLES2VideoView`.
pub struct VlcOpenGles2VideoView<B: EaglHostBackend> {
    view_id: u64,
    backend: Arc<B>,
    layer_id: CaeaglLayerId,
    layer_properties: EaglDrawableProperties,
    autoresizing_mask: UiViewAutoresizing,
    content_mode: UiViewContentMode,
    state: Mutex<ViewSyncState>,
    gl_attached_wait: Condvar,
}

impl<B: EaglHostBackend> VlcOpenGles2VideoView<B> {
    /// Initializes a `VLCOpenGLES2VideoView` (`initWithFrame:gl:`).
    ///
    /// Returns `None` if the application is currently in the background
    /// (`UIApplicationStateBackground`), if `EAGLContext` creation fails, or if
    /// `attach_to_window` fails.
    pub fn init_with_frame(
        view_id: u64,
        frame: CgRect,
        window: &VlcWindow,
        backend: Arc<B>,
    ) -> VlcResult<Arc<Self>> {
        let app_active = backend.application_state() != UiApplicationState::Background;
        if !app_active {
            return Err(VlcError::Generic(
                "Creating OpenGL ES 2 view failed: application is in background".into(),
            ));
        }

        let eagl_context = backend.create_eagl_context(EAGL_RENDERING_API_OPENGLES2).ok_or_else(
            || VlcError::Generic("Creating EAGLContext for OpenGL ES 2 failed".into()),
        )?;

        let layer_properties = EaglDrawableProperties {
            color_format: EAGL_COLOR_FORMAT_RGBA8.to_string(),
            opaque: true,
        };
        let layer_id = backend.create_layer(&layer_properties);

        let view = Arc::new(Self {
            view_id,
            backend: Arc::clone(&backend),
            layer_id,
            layer_properties,
            autoresizing_mask: UiViewAutoresizing::FLEXIBLE_WIDTH
                .union(UiViewAutoresizing::FLEXIBLE_HEIGHT),
            content_mode: UiViewContentMode::ScaleToFill,
            state: Mutex::new(ViewSyncState {
                gl_attached: false,
                buffer_need_reset: true,
                app_active,
                eagl_enabled: true,
                eagl_context: Some(eagl_context),
                previous_eagl_context: None,
                render_buffer: 0,
                frame_buffer: 0,
                frame,
                content_scale_factor: window.screen_scale,
                attached_container: None,
                logs: Vec::new(),
            }),
            gl_attached_wait: Condvar::new(),
        });

        if let Err(err) = view.attach_to_window(window) {
            backend.release_eagl_context(eagl_context);
            return Err(err);
        }

        backend.add_observer(view_id, ApplicationNotification::WillEnterForeground);
        backend.add_observer(view_id, ApplicationNotification::DidEnterBackground);
        backend.add_observer(view_id, ApplicationNotification::WillResignActive);
        backend.add_observer(view_id, ApplicationNotification::DidBecomeActive);

        Ok(view)
    }

    pub fn view_id(&self) -> u64 {
        self.view_id
    }

    pub fn layer_id(&self) -> CaeaglLayerId {
        self.layer_id
    }

    pub fn layer_properties(&self) -> &EaglDrawableProperties {
        &self.layer_properties
    }

    pub fn autoresizing_mask(&self) -> UiViewAutoresizing {
        self.autoresizing_mask
    }

    pub fn content_mode(&self) -> UiViewContentMode {
        self.content_mode
    }

    /// Returns `YES` (`isOpaque`).
    pub const fn is_opaque(&self) -> bool {
        true
    }

    /// Mirrors `- (UIView *)hitTest:(CGPoint)point withEvent:(UIEvent *)event`:
    /// always returns `None` so the `vout_window` view handles input events.
    pub const fn hit_test(&self, _point: CgPoint) -> Option<u64> {
        None
    }

    /// Mirrors `- (void)updateConstraints`.
    pub fn update_constraints(&self) {}

    /// Snapshot of diagnostic log messages emitted by this view.
    pub fn logs(&self) -> Vec<GlLogMessage> {
        self.state
            .lock()
            .map(|g| g.logs.clone())
            .unwrap_or_default()
    }

    /// Returns `(gl_attached, buffer_need_reset, app_active, eagl_enabled)`.
    pub fn status_flags(&self) -> (bool, bool, bool, bool) {
        self.state
            .lock()
            .map(|g| (g.gl_attached, g.buffer_need_reset, g.app_active, g.eagl_enabled))
            .unwrap_or((false, false, false, false))
    }

    pub fn frame(&self) -> CgRect {
        self.state
            .lock()
            .map(|g| g.frame)
            .unwrap_or_default()
    }

    pub fn content_scale_factor(&self) -> f64 {
        self.state
            .lock()
            .map(|g| g.content_scale_factor)
            .unwrap_or(1.0)
    }

    pub fn framebuffer_ids(&self) -> (u32, u32) {
        self.state
            .lock()
            .map(|g| (g.frame_buffer, g.render_buffer))
            .unwrap_or((0, 0))
    }

    fn log_err(&self, msg: impl Into<String>) {
        if let Ok(mut guard) = self.state.lock() {
            guard.logs.push(GlLogMessage {
                is_error: true,
                message: msg.into(),
            });
        }
    }

    /// Mirrors `- (BOOL)attachToWindow:(vlc_window_t*)wnd`.
    pub fn attach_to_window(&self, wnd: &VlcWindow) -> VlcResult<()> {
        let container_id = match &wnd.handle {
            VlcWindowHandle::Nil => {
                let msg = "provided view container is nil";
                self.log_err(msg);
                return Err(VlcError::InvalidArg(msg.into()));
            }
            VlcWindowHandle::NotObjCObject => {
                let msg = "void pointer not an ObjC object";
                self.log_err(msg);
                return Err(VlcError::InvalidArg(msg.into()));
            }
            VlcWindowHandle::NotUiView => {
                let msg = "passed ObjC object not of class UIView";
                self.log_err(msg);
                return Err(VlcError::InvalidArg(msg.into()));
            }
            VlcWindowHandle::Exception { name, reason } => {
                let msg = format!(
                    "Handling the view container failed due to an Obj-C exception ({name}, {reason})"
                );
                self.log_err(msg.clone());
                return Err(VlcError::Generic(msg));
            }
            VlcWindowHandle::UiView(id) => *id,
        };

        {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| VlcError::Generic("view mutex poisoned".into()))?;
            guard.frame = wnd.bounds;
            guard.attached_container = Some(container_id);
        }

        self.backend.add_subview(container_id, self.view_id, wnd.bounds)
    }

    /// Mirrors `- (void)detachFromWindow`.
    pub fn detach_from_window(&self) {
        let dropped_ctx = {
            let mut guard = match self.state.lock() {
                Ok(g) => g,
                Err(_) => return,
            };
            if guard.eagl_enabled {
                self.flush_eagl_locked(&guard);
            }
            guard.eagl_enabled = false;
            guard.attached_container = None;
            guard.eagl_context.take()
        };

        if let Some(ctx) = dropped_ctx {
            self.backend.release_eagl_context(ctx);
        }

        let backend = Arc::clone(&self.backend);
        let view_id = self.view_id;
        self.backend.dispatch_async_main(Box::new(move || {
            backend.remove_observer(view_id, ApplicationNotification::WillResignActive);
            backend.remove_observer(view_id, ApplicationNotification::DidBecomeActive);
            backend.remove_observer(view_id, ApplicationNotification::WillEnterForeground);
            backend.remove_observer(view_id, ApplicationNotification::DidEnterBackground);
            backend.remove_from_superview(view_id);
        }));
    }

    /// Mirrors `- (void)didMoveToWindow`.
    pub fn did_move_to_window(&self, screen_scale: f64) {
        if let Ok(mut guard) = self.state.lock() {
            guard.content_scale_factor = screen_scale;
            guard.buffer_need_reset = true;
        }
    }

    /// Mirrors `- (void)layoutSubviews`.
    pub fn layout_subviews(&self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.buffer_need_reset = true;
        }
    }

    /// Mirrors `- (BOOL)doResetBuffers:(vlc_gl_t *)gl`.
    pub fn do_reset_buffers(&self) -> VlcResult<()> {
        let (old_fb, old_rb, ctx) = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| VlcError::Generic("view mutex poisoned".into()))?;
            let old_fb = guard.frame_buffer;
            let old_rb = guard.render_buffer;
            guard.frame_buffer = 0;
            guard.render_buffer = 0;
            (old_fb, old_rb, guard.eagl_context)
        };

        if old_fb != 0 {
            self.backend.gl_delete_framebuffer(old_fb);
        }
        if old_rb != 0 {
            self.backend.gl_delete_renderbuffer(old_rb);
        }

        let Some(ctx) = ctx else {
            return Err(VlcError::Generic("no EAGLContext while resetting buffers".into()));
        };

        let fb = self.backend.gl_gen_and_bind_framebuffer();
        let rb = self.backend.gl_gen_and_bind_renderbuffer();

        let storage_ok = self.backend.renderbuffer_storage_from_drawable(
            ctx,
            GL_RENDERBUFFER,
            self.layer_id,
        );
        self.backend.gl_framebuffer_renderbuffer(
            GL_FRAMEBUFFER,
            GL_COLOR_ATTACHMENT0,
            GL_RENDERBUFFER,
            rb,
        );

        let status = self.backend.gl_check_framebuffer_status(GL_FRAMEBUFFER);
        if let Ok(mut guard) = self.state.lock() {
            guard.frame_buffer = fb;
            guard.render_buffer = rb;
        }

        if !storage_ok || status != GL_FRAMEBUFFER_COMPLETE {
            let msg = format!("Failed to make complete framebuffer object {status:x}");
            self.log_err(msg.clone());
            return Err(VlcError::Generic(msg));
        }

        Ok(())
    }

    /// Mirrors `- (BOOL)makeCurrent`.
    pub fn make_current(&self) -> VlcResult<()> {
        let reset_buffers = {
            let mut guard = self
                .state
                .lock()
                .map_err(|_| VlcError::Generic("view mutex poisoned".into()))?;

            if guard.gl_attached {
                return Err(VlcError::Generic("GL context already attached".into()));
            }
            if !guard.app_active {
                return Err(VlcError::Generic("application is not active".into()));
            }
            if !guard.eagl_enabled {
                return Err(VlcError::Generic("EAGL is disabled".into()));
            }
            let Some(eagl_ctx) = guard.eagl_context else {
                return Err(VlcError::Generic("missing EAGLContext".into()));
            };

            guard.previous_eagl_context = self.backend.current_eagl_context();
            if !self.backend.set_current_eagl_context(Some(eagl_ctx)) {
                guard.previous_eagl_context = None;
                return Err(VlcError::Generic("failed to set current EAGLContext".into()));
            }

            let reset = if guard.buffer_need_reset {
                guard.buffer_need_reset = false;
                true
            } else {
                false
            };
            guard.gl_attached = true;
            reset
        };

        if reset_buffers {
            if let Err(err) = self.do_reset_buffers() {
                let _ = self.release_current();
                return Err(err);
            }
        }

        Ok(())
    }

    /// Mirrors `- (void)releaseCurrent`.
    pub fn release_current(&self) -> VlcResult<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("view mutex poisoned".into()))?;

        if !guard.gl_attached {
            return Err(VlcError::Generic("GL context is not attached".into()));
        }

        guard.gl_attached = false;
        let prev = guard.previous_eagl_context.take();
        self.backend.set_current_eagl_context(prev);
        self.gl_attached_wait.notify_all();
        Ok(())
    }

    /// Mirrors `- (void)presentRenderbuffer`.
    pub fn present_renderbuffer(&self) -> VlcResult<()> {
        let ctx = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("view mutex poisoned".into()))?
            .eagl_context
            .ok_or_else(|| VlcError::Generic("missing EAGLContext for present".into()))?;

        if !self.backend.present_renderbuffer(ctx, GL_RENDERBUFFER) {
            return Err(VlcError::Generic("presentRenderbuffer failed".into()));
        }
        Ok(())
    }

    /// Mirrors `- (void)flushEAGLLocked`.
    fn flush_eagl_locked(&self, guard: &ViewSyncState) {
        if !guard.eagl_enabled {
            return;
        }
        let previous = self.backend.current_eagl_context();
        if let Some(ctx) = guard.eagl_context {
            if self.backend.set_current_eagl_context(Some(ctx)) {
                self.backend.gl_finish();
            }
        }
        self.backend.set_current_eagl_context(previous);
    }

    /// Mirrors `- (void)applicationStateChanged:(NSNotification *)notification`
    /// with a bounded wait timeout so a stuck GL thread cannot deadlock the app.
    pub fn application_state_changed(
        &self,
        notification: ApplicationNotification,
    ) -> VlcResult<()> {
        self.application_state_changed_with_timeout(notification, DEFAULT_GL_DETACH_TIMEOUT)
    }

    /// Same as [`Self::application_state_changed`], with an explicit timeout for
    /// waiting on `_gl_attached_wait` during `DidEnterBackground`.
    pub fn application_state_changed_with_timeout(
        &self,
        notification: ApplicationNotification,
        wait_timeout: Duration,
    ) -> VlcResult<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("view mutex poisoned".into()))?;

        match notification {
            ApplicationNotification::WillResignActive => {
                guard.app_active = false;
            }
            ApplicationNotification::DidEnterBackground => {
                guard.app_active = false;
                let deadline = Instant::now() + wait_timeout;
                while guard.gl_attached && guard.eagl_enabled {
                    let now = Instant::now();
                    if now >= deadline {
                        return Err(VlcError::Timeout);
                    }
                    let remaining = deadline.saturating_duration_since(now);
                    let (next_guard, wait_res) =
                        self.gl_attached_wait.wait_timeout(guard, remaining).map_err(|_| {
                            VlcError::Generic("condvar wait failed on poisoned mutex".into())
                        })?;
                    guard = next_guard;
                    if wait_res.timed_out() && guard.gl_attached && guard.eagl_enabled {
                        return Err(VlcError::Timeout);
                    }
                }

                // Re-check `_eaglEnabled` after `wait_timeout` as it may have changed
                // while the mutex was unlocked.
                if guard.eagl_enabled {
                    self.flush_eagl_locked(&guard);
                    guard.eagl_enabled = false;
                }
            }
            ApplicationNotification::WillEnterForeground => {
                guard.eagl_enabled = true;
            }
            ApplicationNotification::DidBecomeActive => {
                guard.app_active = true;
            }
        }

        Ok(())
    }
}

/// Pure-Rust representation of `vlc_gl_t` + `vlc_gl_operations` created by `Open`.
pub struct VlcGlCaeaglSession<B: EaglHostBackend> {
    pub surface: VlcWindow,
    pub width: u32,
    pub height: u32,
    backend: Arc<B>,
    view: Option<Arc<VlcOpenGles2VideoView<B>>>,
}

impl<B: EaglHostBackend> VlcGlCaeaglSession<B> {
    /// Entry point matching `Open(vlc_gl_t *gl, unsigned width, unsigned height, const struct vlc_gl_cfg *gl_cfg)`.
    pub fn open(
        surface: VlcWindow,
        width: u32,
        height: u32,
        gl_cfg: VlcGlCfg,
        backend: Arc<B>,
    ) -> VlcResult<Self> {
        if gl_cfg.need_alpha {
            return Err(VlcError::Unsupported("Cannot support alpha yet".into()));
        }

        if surface.window_type != VlcWindowType::NsObject {
            return Err(VlcError::Generic(
                "CAEAGL only supports VLC_WINDOW_TYPE_NSOBJECT".into(),
            ));
        }

        let modes = [CF_RUNLOOP_COMMON_MODES, VLC_RUNLOOP_WINDOW_MODE];
        let initial_frame = CgRect::new(0.0, 0.0, f64::from(width), f64::from(height));
        let mut created: Option<VlcResult<Arc<VlcOpenGles2VideoView<B>>>> = None;
        let backend_for_dispatch = Arc::clone(&backend);

        backend.dispatch_sync_main(&modes, &mut || {
            created = Some(VlcOpenGles2VideoView::init_with_frame(
                1,
                initial_frame,
                &surface,
                Arc::clone(&backend_for_dispatch),
            ));
        });

        let view = match created {
            Some(Ok(v)) => v,
            Some(Err(e)) => return Err(e),
            None => {
                return Err(VlcError::Generic(
                    "Creating OpenGL ES 2 view failed".into(),
                ));
            }
        };

        Ok(Self {
            surface,
            width,
            height,
            backend,
            view: Some(view),
        })
    }

    /// Returns a reference to the underlying `VLCOpenGLES2VideoView`, if not closed.
    pub fn view(&self) -> Option<&Arc<VlcOpenGles2VideoView<B>>> {
        self.view.as_ref()
    }

    /// `vlc_gl_operations.get_proc_address` (`GetSymbol`).
    pub fn get_symbol(&self, name: &str) -> Option<usize> {
        self.backend.get_proc_address(name)
    }

    /// `vlc_gl_operations.make_current` (`MakeCurrent`).
    pub fn make_current(&self) -> VlcResult<()> {
        let view = self
            .view
            .as_ref()
            .ok_or_else(|| VlcError::Generic("GL session is closed".into()))?;
        view.make_current()
    }

    /// `vlc_gl_operations.release_current` (`ReleaseCurrent`).
    pub fn release_current(&self) -> VlcResult<()> {
        let view = self
            .view
            .as_ref()
            .ok_or_else(|| VlcError::Generic("GL session is closed".into()))?;
        view.release_current()
    }

    /// `vlc_gl_operations.swap` (`Swap`).
    pub fn swap(&self) -> VlcResult<()> {
        let view = self
            .view
            .as_ref()
            .ok_or_else(|| VlcError::Generic("GL session is closed".into()))?;
        view.present_renderbuffer()
    }

    /// `vlc_gl_operations.resize` (`Resize`).
    /// Upstream keeps this as a no-op because parent frame bounds drive layout.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
    }

    /// `vlc_gl_operations.close` (`Close`).
    pub fn close(&mut self) {
        if let Some(view) = self.view.take() {
            view.detach_from_window();
        }
    }
}

impl<B: EaglHostBackend> Drop for VlcGlCaeaglSession<B> {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_window() -> VlcWindow {
        VlcWindow {
            window_type: VlcWindowType::NsObject,
            handle: VlcWindowHandle::UiView(ViewContainerId(42)),
            bounds: CgRect::new(0.0, 0.0, 1920.0, 1080.0),
            screen_scale: 2.0,
        }
    }

    #[test]
    fn open_rejects_alpha_and_non_nsobject_windows() {
        let backend = Arc::new(SimulatedEaglBackend::new());

        let alpha_err = VlcGlCaeaglSession::open(
            valid_window(),
            1280,
            720,
            VlcGlCfg { need_alpha: true },
            Arc::clone(&backend),
        );
        assert!(matches!(alpha_err, Err(VlcError::Unsupported(_))));

        let mut wrong_wnd = valid_window();
        wrong_wnd.window_type = VlcWindowType::Xid;
        let type_err = VlcGlCaeaglSession::open(
            wrong_wnd,
            1280,
            720,
            VlcGlCfg::default(),
            Arc::clone(&backend),
        );
        assert!(matches!(type_err, Err(VlcError::Generic(_))));

        let mut nil_wnd = valid_window();
        nil_wnd.handle = VlcWindowHandle::Nil;
        let nil_err = VlcGlCaeaglSession::open(
            nil_wnd,
            1280,
            720,
            VlcGlCfg::default(),
            Arc::clone(&backend),
        );
        assert!(matches!(nil_err, Err(VlcError::InvalidArg(_))));
        assert_eq!(backend.live_context_count(), 0);
    }

    #[test]
    fn open_make_current_swap_resize_and_close_lifecycle() {
        let backend = Arc::new(SimulatedEaglBackend::new());
        let mut session = VlcGlCaeaglSession::open(
            valid_window(),
            800,
            600,
            VlcGlCfg::default(),
            Arc::clone(&backend),
        )
        .expect("session open should succeed");

        assert_eq!(
            backend.last_dispatch_modes(),
            vec![
                CF_RUNLOOP_COMMON_MODES.to_string(),
                VLC_RUNLOOP_WINDOW_MODE.to_string()
            ]
        );
        assert_eq!(backend.live_context_count(), 1);
        assert_eq!(backend.subview_count(), 1);
        assert_eq!(backend.observer_count(1), 4);
        assert!(session.get_symbol("glClear").is_some());

        let view = session.view().expect("view present").clone();
        assert!(view.is_opaque());
        assert_eq!(view.hit_test(CgPoint { x: 10.0, y: 10.0 }), None);
        assert_eq!(
            view.frame(),
            CgRect::new(0.0, 0.0, 1920.0, 1080.0)
        );
        assert_eq!(view.content_scale_factor(), 2.0);
        assert_eq!(view.status_flags(), (false, true, true, true));

        session.make_current().expect("first makeCurrent resets buffers");
        assert_eq!(view.status_flags(), (true, false, true, true));
        assert_eq!(backend.live_framebuffer_count(), 1);
        assert_eq!(backend.live_renderbuffer_count(), 1);
        let (fb1, rb1) = view.framebuffer_ids();
        assert_ne!(fb1, 0);
        assert_ne!(rb1, 0);

        session.swap().expect("swap presents renderbuffer");
        assert_eq!(backend.present_count(), 1);
        session.release_current().expect("releaseCurrent succeeds");
        assert_eq!(view.status_flags(), (false, false, true, true));

        // Layout change triggers buffer reset on next makeCurrent.
        view.layout_subviews();
        view.did_move_to_window(3.0);
        assert_eq!(view.content_scale_factor(), 3.0);
        session.make_current().expect("makeCurrent after layout reset");
        let (fb2, rb2) = view.framebuffer_ids();
        assert_ne!(fb2, fb1);
        assert_ne!(rb2, rb1);
        assert_eq!(backend.live_framebuffer_count(), 1);
        assert_eq!(backend.live_renderbuffer_count(), 1);
        session.release_current().expect("releaseCurrent succeeds");

        session.resize(1024, 768);
        assert_eq!(session.width, 1024);
        assert_eq!(session.height, 768);

        session.close();
        assert_eq!(backend.gl_finish_count(), 1);
        assert_eq!(backend.live_context_count(), 0);
        assert_eq!(backend.subview_count(), 0);
        assert_eq!(backend.observer_count(1), 0);
    }

    #[test]
    fn incomplete_framebuffer_releases_current_context_and_returns_error() {
        let backend = Arc::new(SimulatedEaglBackend::new());
        let session = VlcGlCaeaglSession::open(
            valid_window(),
            640,
            480,
            VlcGlCfg::default(),
            Arc::clone(&backend),
        )
        .expect("open succeeds");

        backend.set_framebuffer_status(0x8CD6); // GL_FRAMEBUFFER_INCOMPLETE_ATTACHMENT
        let res = session.make_current();
        assert!(matches!(res, Err(VlcError::Generic(_))));

        let view = session.view().unwrap();
        let (attached, _, _, _) = view.status_flags();
        assert!(!attached, "makeCurrent must releaseCurrent if doResetBuffers fails");
        assert!(backend.current_eagl_context().is_none());
    }

    #[test]
    fn background_lifecycle_waits_for_release_and_flushes_eagl() {
        let backend = Arc::new(SimulatedEaglBackend::new());
        let session = VlcGlCaeaglSession::open(
            valid_window(),
            640,
            480,
            VlcGlCfg::default(),
            Arc::clone(&backend),
        )
        .expect("open succeeds");
        let view = session.view().unwrap().clone();

        view.make_current().expect("makeCurrent succeeds");

        // While attached, DidEnterBackground with a short timeout returns Timeout rather than hanging.
        let timeout_res = view.application_state_changed_with_timeout(
            ApplicationNotification::DidEnterBackground,
            Duration::from_millis(1),
        );
        assert_eq!(timeout_res, Err(VlcError::Timeout));

        // Spawn a worker that releases GL immediately so DidEnterBackground wakes up cleanly.
        let view_releaser = Arc::clone(&view);
        let handle = std::thread::spawn(move || {
            view_releaser.release_current().expect("release succeeds");
        });

        view.application_state_changed_with_timeout(
            ApplicationNotification::DidEnterBackground,
            Duration::from_millis(500),
        )
        .expect("background transition completes once GL detaches");
        handle.join().expect("releaser thread joins");

        assert_eq!(view.status_flags(), (false, false, false, false));
        assert_eq!(backend.gl_finish_count(), 1);
        assert!(view.make_current().is_err());

        // Foreground + BecomeActive re-enables EAGL and active flag.
        view.application_state_changed(ApplicationNotification::WillEnterForeground)
            .unwrap();
        view.application_state_changed(ApplicationNotification::DidBecomeActive)
            .unwrap();
        assert_eq!(view.status_flags(), (false, false, true, true));
        view.make_current().expect("makeCurrent succeeds after returning active");
        view.release_current().unwrap();
    }

    #[test]
    fn notification_name_roundtrip_and_background_init_rejection() {
        let all = [
            ApplicationNotification::WillEnterForeground,
            ApplicationNotification::DidEnterBackground,
            ApplicationNotification::WillResignActive,
            ApplicationNotification::DidBecomeActive,
        ];
        for n in all {
            assert_eq!(
                ApplicationNotification::from_notification_name(n.as_notification_name()),
                Some(n)
            );
        }
        assert_eq!(ApplicationNotification::from_notification_name("Unknown"), None);

        let backend = Arc::new(SimulatedEaglBackend::new());
        backend.set_application_state(UiApplicationState::Background);
        let res = VlcGlCaeaglSession::open(
            valid_window(),
            320,
            240,
            VlcGlCfg::default(),
            backend,
        );
        assert!(res.is_err());
    }
}
