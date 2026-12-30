//! Pure-Rust port of `videolan/vlc` `modules/video_output/caopengllayer.m`.
//!
//! Core Animation OpenGL Layer (macOS) video output module.
//!
//! # Upstream Provenance
//! - Source: `modules/video_output/caopengllayer.m` (~898 LOC)
//! - Copyright (C) 2014-2017 VLC authors and VideoLAN
//! - Authors: David Fuhrmann, Felix Paul Kühne, Pierre d'Herbemont, Alexandre Janniaux
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, ThreadId};

use crate::prelude::*;

/// Module capability string for VLC video output displays.
pub const MODULE_CAPABILITY: &str = "vout display";
/// Module human-readable description (`N_("Core Animation OpenGL Layer (Mac OS X)")`).
pub const MODULE_DESCRIPTION: &str = "Core Animation OpenGL Layer (Mac OS X)";
/// Module priority score configured in `set_callback_display(Open, 300)`.
pub const MODULE_SCORE: i32 = 300;
/// Module subcategory (`SUBCAT_VIDEO_VOUT`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VOUT";

/// Minimum macOS version supported without `force` (`@available(macOS 10.14, *)`).
pub const MIN_MACOS_MAJOR: u32 = 10;
pub const MIN_MACOS_MINOR: u32 = 14;

/// Intel renderer family bitmask (`kRendererIntelFamilyMask` in `caopengllayer.m`).
pub const K_RENDERER_INTEL_FAMILY_MASK: i32 = 0x0002_4000;

/// Static module descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleDescriptor {
    pub description: &'static str,
    pub capability: &'static str,
    pub subcategory: &'static str,
    pub score: i32,
    pub has_opengl_submodule_renderer: bool,
}

pub const CAOPENGLLAYER_MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    description: MODULE_DESCRIPTION,
    capability: MODULE_CAPABILITY,
    subcategory: MODULE_SUBCATEGORY,
    score: MODULE_SCORE,
    has_opengl_submodule_renderer: true,
};

/// macOS operating system version used for availability gating in `Open`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MacOsVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl MacOsVersion {
    pub const fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Mirrors `@available(macOS 10.14, *)`.
    pub const fn is_at_least_10_14(self) -> bool {
        self.major > MIN_MACOS_MAJOR
            || (self.major == MIN_MACOS_MAJOR && self.minor >= MIN_MACOS_MINOR)
    }
}

/// 2D size mirroring `NSSize` / `CGSize`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CaSize {
    pub width: f64,
    pub height: f64,
}

impl CaSize {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };

    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    pub fn is_zero(self) -> bool {
        self.width == 0.0 && self.height == 0.0
    }
}

/// 2D rectangle mirroring `NSRect` / `CGRect`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CaRect {
    pub x: f64,
    pub y: f64,
    pub size: CaSize,
}

impl CaRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            size: CaSize::new(width, height),
        }
    }
}

/// Autoresizing flags for `NSView` and `CALayer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AutoresizingMask {
    pub width_sizable: bool,
    pub height_sizable: bool,
}

impl AutoresizingMask {
    pub const WIDTH_AND_HEIGHT_SIZABLE: Self = Self {
        width_sizable: true,
        height_sizable: true,
    };
}

/// CoreVideo timestamp (`CVTimeStamp`) passed to `CAOpenGLLayer` callbacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CvTimeStamp {
    pub version: u32,
    pub video_time_scale: i32,
    pub video_time: i64,
    pub host_time: u64,
    pub rate_scalar: u64,
    pub video_refresh_period: i64,
}

/// `CGL` renderer vendor classifications checked by `vlc_IsLowPowerDevice`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CglRendererVendor {
    Intel900,
    IntelX3100,
    IntelHd,
    IntelHd4000,
    IntelHd5000,
    DiscreteOrOther(i32),
}

/// `CGL` renderer entry returned by `CGLQueryRendererInfo` / `CGLDescribeRenderer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CglRendererInfo {
    pub renderer_id: i32,
    pub vendor: CglRendererVendor,
    pub accelerated: bool,
    pub display_id: u32,
}

/// `CGL` pixel format attributes used in `vlc_CreateCGLContext`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CglPixelFormatAttribute {
    AllRenderers,
    AllowOfflineRenderers,
    DoubleBuffer,
    Accelerated,
    NoRecovery,
    ColorSize(u32),
    AlphaSize(u32),
    DepthSize(u32),
    SupportsAutomaticGraphicsSwitching,
    RendererId(i32),
}

/// `CGLError` status codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CglError {
    NoError,
    BadAttribute,
    BadProperty,
    BadPixelFormat,
    BadRendererInfo,
    BadContext,
    BadDrawable,
    BadDisplay,
    BadState,
    BadValue,
    BadMatch,
    BadEnumeration,
    BadOffScreen,
    BadFullScreen,
    BadWindow,
    BadAddress,
    BadCodeModule,
    BadAlloc,
    BadConnection,
}

impl CglError {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoError => "no error",
            Self::BadAttribute => "invalid pixel format attribute",
            Self::BadProperty => "invalid renderer property",
            Self::BadPixelFormat => "invalid pixel format",
            Self::BadRendererInfo => "invalid renderer info",
            Self::BadContext => "invalid context",
            Self::BadDrawable => "invalid drawable",
            Self::BadDisplay => "invalid display",
            Self::BadState => "invalid context state",
            Self::BadValue => "invalid numerical value",
            Self::BadMatch => "invalid share context",
            Self::BadEnumeration => "invalid enumerant",
            Self::BadOffScreen => "invalid offscreen drawable",
            Self::BadFullScreen => "invalid fullscreen drawable",
            Self::BadWindow => "invalid window",
            Self::BadAddress => "invalid pointer",
            Self::BadCodeModule => "invalid code module",
            Self::BadAlloc => "invalid memory allocation",
            Self::BadConnection => "invalid CoreGraphics connection",
        }
    }
}

/// Opaque CGL pixel format descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CglPixelFormat {
    pub id: u64,
    pub attributes: Vec<CglPixelFormatAttribute>,
    pub selected_renderer_id: Option<i32>,
    pub retain_count: u32,
}

#[derive(Debug)]
struct CglContextInner {
    id: u64,
    pixel_format: CglPixelFormat,
    retain_count: u32,
    lock_count: usize,
    lock_owner: Option<ThreadId>,
    flush_count: u64,
}

/// Thread-safe handle modeling a macOS `CGLContextObj`.
#[derive(Debug)]
pub struct CglContext {
    inner: Mutex<CglContextInner>,
}

impl CglContext {
    pub fn id(&self) -> u64 {
        self.inner.lock().map(|g| g.id).unwrap_or(0)
    }

    pub fn pixel_format(&self) -> Option<CglPixelFormat> {
        self.inner.lock().ok().map(|g| g.pixel_format.clone())
    }

    pub fn flush_count(&self) -> u64 {
        self.inner.lock().map(|g| g.flush_count).unwrap_or(0)
    }

    pub fn lock_count(&self) -> usize {
        self.inner.lock().map(|g| g.lock_count).unwrap_or(0)
    }

    pub fn retain_count(&self) -> u32 {
        self.inner.lock().map(|g| g.retain_count).unwrap_or(0)
    }

    pub fn retain(self: &Arc<Self>) -> Arc<Self> {
        if let Ok(mut g) = self.inner.lock() {
            g.retain_count = g.retain_count.saturating_add(1);
        }
        Arc::clone(self)
    }

    pub fn release(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.retain_count = g.retain_count.saturating_sub(1);
        }
    }

    /// Mirrors `CGLLockContext`.
    pub fn lock_context(&self) -> Result<(), CglError> {
        let tid = thread::current().id();
        let mut g = self.inner.lock().map_err(|_| CglError::BadState)?;
        match g.lock_owner {
            None => {
                g.lock_owner = Some(tid);
                g.lock_count = 1;
                Ok(())
            }
            Some(owner) if owner == tid => {
                g.lock_count = g.lock_count.saturating_add(1);
                Ok(())
            }
            Some(_) => Err(CglError::BadState),
        }
    }

    /// Mirrors `CGLUnlockContext`.
    pub fn unlock_context(&self) -> Result<(), CglError> {
        let tid = thread::current().id();
        let mut g = self.inner.lock().map_err(|_| CglError::BadState)?;
        if g.lock_owner != Some(tid) || g.lock_count == 0 {
            return Err(CglError::BadState);
        }
        g.lock_count -= 1;
        if g.lock_count == 0 {
            g.lock_owner = None;
        }
        Ok(())
    }

    /// Mirrors `CGLFlushDrawable`.
    pub fn flush_drawable(&self) -> Result<(), CglError> {
        let mut g = self.inner.lock().map_err(|_| CglError::BadContext)?;
        g.flush_count = g.flush_count.saturating_add(1);
        Ok(())
    }
}

/// Host CGL runtime environment modeling renderer enumeration and per-thread
/// `CGLGetCurrentContext` / `CGLSetCurrentContext`.
#[derive(Debug)]
pub struct CglRuntime {
    main_display_id: u32,
    renderers: Vec<CglRendererInfo>,
    next_id: AtomicU64,
    current_by_thread: Mutex<HashMap<ThreadId, Arc<CglContext>>>,
    proc_addresses: Mutex<HashMap<String, usize>>,
}

impl Default for CglRuntime {
    fn default() -> Self {
        Self::new(1, Vec::new())
    }
}

impl CglRuntime {
    pub fn new(main_display_id: u32, renderers: Vec<CglRendererInfo>) -> Self {
        Self {
            main_display_id,
            renderers,
            next_id: AtomicU64::new(1),
            current_by_thread: Mutex::new(HashMap::new()),
            proc_addresses: Mutex::new(HashMap::new()),
        }
    }

    pub fn register_proc_address(&self, name: impl Into<String>, addr: usize) {
        if let Ok(mut map) = self.proc_addresses.lock() {
            map.insert(name.into(), addr);
        }
    }

    pub fn get_proc_address(&self, name: &str) -> Option<usize> {
        self.proc_addresses
            .lock()
            .ok()
            .and_then(|map| map.get(name).copied())
    }

    pub fn current_context(&self) -> Option<Arc<CglContext>> {
        let tid = thread::current().id();
        self.current_by_thread
            .lock()
            .ok()
            .and_then(|map| map.get(&tid).cloned())
    }

    pub fn set_current_context(&self, ctx: Option<Arc<CglContext>>) -> Result<(), CglError> {
        let tid = thread::current().id();
        let mut map = self
            .current_by_thread
            .lock()
            .map_err(|_| CglError::BadState)?;
        match ctx {
            Some(c) => {
                map.insert(tid, c);
            }
            None => {
                map.remove(&tid);
            }
        }
        Ok(())
    }

    /// Mirrors `vlc_IsLowPowerDevice`.
    ///
    /// Considers Intel family GPUs on macOS as low-power integrated devices.
    pub fn vlc_is_low_power_device(info: &CglRendererInfo) -> bool {
        matches!(
            info.vendor,
            CglRendererVendor::Intel900
                | CglRendererVendor::IntelX3100
                | CglRendererVendor::IntelHd
                | CglRendererVendor::IntelHd4000
                | CglRendererVendor::IntelHd5000
        ) || ((info.renderer_id & K_RENDERER_INTEL_FAMILY_MASK) == K_RENDERER_INTEL_FAMILY_MASK
            && !matches!(info.vendor, CglRendererVendor::DiscreteOrOther(_)))
    }

    /// Mirrors `vlc_SearchGLRendererId`.
    ///
    /// Searches available renderers attached to `main_display_id` that are
    /// accelerated and low power, returning the first match.
    pub fn vlc_search_gl_renderer_id(&self) -> Option<i32> {
        for info in &self.renderers {
            if !info.accelerated {
                continue;
            }
            if info.display_id != self.main_display_id {
                continue;
            }
            if Self::vlc_is_low_power_device(info) {
                return Some(info.renderer_id);
            }
        }
        None
    }

    /// Mirrors `vlc_CreateCGLContext`.
    pub fn vlc_create_cgl_context(&self) -> VlcResult<Arc<CglContext>> {
        let renderer_id = self.vlc_search_gl_renderer_id();

        let mut attribs = vec![
            CglPixelFormatAttribute::AllRenderers,
            CglPixelFormatAttribute::AllowOfflineRenderers,
            CglPixelFormatAttribute::DoubleBuffer,
            CglPixelFormatAttribute::Accelerated,
            CglPixelFormatAttribute::NoRecovery,
            CglPixelFormatAttribute::ColorSize(24),
            CglPixelFormatAttribute::AlphaSize(8),
            CglPixelFormatAttribute::DepthSize(24),
            CglPixelFormatAttribute::SupportsAutomaticGraphicsSwitching,
        ];

        if let Some(id) = renderer_id {
            attribs.push(CglPixelFormatAttribute::RendererId(id));
        }

        let pix = CglPixelFormat {
            id: self.next_id.fetch_add(1, Ordering::Relaxed),
            attributes: attribs,
            selected_renderer_id: renderer_id,
            retain_count: 1,
        };

        let ctx_id = self.next_id.fetch_add(1, Ordering::Relaxed);
        Ok(Arc::new(CglContext {
            inner: Mutex::new(CglContextInner {
                id: ctx_id,
                pixel_format: pix,
                retain_count: 1,
                lock_count: 0,
                lock_owner: None,
                flush_count: 0,
            }),
        }))
    }
}

/// Projection mode (`video_projection_mode_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
}

/// Camera viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

/// Window handle type (`enum vlc_window_type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VlcWindowType {
    NsObject,
    Xid,
    Hwnd,
    Wayland,
    Other,
}

/// Display dimensions in pixels (`vout_display_cfg_t::display`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VoutDisplaySize {
    pub width: u32,
    pub height: u32,
}

/// Picture placement rectangle (`vout_display_place_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Video format subset needed by `vout_display_PlacePicture` and `Open`.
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
    pub projection_mode: VideoProjectionMode,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
            projection_mode: VideoProjectionMode::Rectangular,
        }
    }
}

/// Video output display configuration (`vout_display_cfg_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoutDisplayCfg {
    pub window_type: VlcWindowType,
    pub display: VoutDisplaySize,
    pub projection: VideoProjectionMode,
    pub viewpoint: VlcViewpoint,
    pub is_display_filled: bool,
}

impl Default for VoutDisplayCfg {
    fn default() -> Self {
        Self {
            window_type: VlcWindowType::NsObject,
            display: VoutDisplaySize::default(),
            projection: VideoProjectionMode::Rectangular,
            viewpoint: VlcViewpoint::default(),
            is_display_filled: true,
        }
    }
}

/// Computes aspect-ratio-preserving placement (`vout_display_PlacePicture`).
pub fn vout_display_place_picture(source: &VideoFormat, display: &VoutDisplaySize) -> VoutDisplayPlace {
    if display.width == 0 || display.height == 0 {
        return VoutDisplayPlace::default();
    }

    let src_w = if source.visible_width > 0 {
        source.visible_width
    } else {
        source.width
    };
    let src_h = if source.visible_height > 0 {
        source.visible_height
    } else {
        source.height
    };

    if src_w == 0 || src_h == 0 {
        return VoutDisplayPlace {
            x: 0,
            y: 0,
            width: display.width,
            height: display.height,
        };
    }

    let sar_num = source.sar.num.max(1) as u64;
    let sar_den = source.sar.den.max(1) as u64;

    let scaled_w = (display.height as u64 * src_w as u64 * sar_num) / (src_h as u64 * sar_den);
    let (width, height) = if scaled_w <= display.width as u64 {
        (scaled_w.max(1) as u32, display.height)
    } else {
        let scaled_h =
            (display.width as u64 * src_h as u64 * sar_den) / (src_w as u64 * sar_num);
        (display.width, scaled_h.max(1) as u32)
    };

    let x = ((display.width as i64 - width as i64) / 2) as i32;
    let y = ((display.height as i64 - height as i64) / 2) as i32;

    VoutDisplayPlace {
        x,
        y,
        width,
        height,
    }
}

/// Reverses vertical alignment because OpenGL textures are Y-inverted:
/// `place.y = display_height - (place.y + place.height)`.
pub fn invert_place_y(place: &mut VoutDisplayPlace, display_height: u32) {
    place.y = display_height as i32 - (place.y + place.height as i32);
}

/// Protocol mirroring `@protocol VLCOpenGLVideoViewEmbedding`.
pub trait OpenGlVideoViewEmbedding: Send + Sync {
    fn add_vout_subview(&mut self, view_id: u64);
    fn remove_vout_subview(&mut self, view_id: u64);
    fn bounds(&self) -> CaRect;
    fn is_embedding_container(&self) -> bool {
        true
    }
}

/// Default in-memory `NSObject`/`NSView` drawable container for testing and
/// headless operation.
#[derive(Debug, Default)]
pub struct DrawableNsContainer {
    pub bounds: CaRect,
    pub supports_vout_subview_protocol: bool,
    pub is_ns_view: bool,
    pub attached_subviews: Vec<u64>,
}

impl DrawableNsContainer {
    pub fn new(width: f64, height: f64, supports_vout_subview_protocol: bool) -> Self {
        Self {
            bounds: CaRect::new(0.0, 0.0, width, height),
            supports_vout_subview_protocol,
            is_ns_view: true,
            attached_subviews: Vec::new(),
        }
    }
}

impl OpenGlVideoViewEmbedding for DrawableNsContainer {
    fn add_vout_subview(&mut self, view_id: u64) {
        if !self.attached_subviews.contains(&view_id) {
            self.attached_subviews.push(view_id);
        }
    }

    fn remove_vout_subview(&mut self, view_id: u64) {
        self.attached_subviews.retain(|&id| id != view_id);
    }

    fn bounds(&self) -> CaRect {
        self.bounds
    }

    fn is_embedding_container(&self) -> bool {
        self.supports_vout_subview_protocol || self.is_ns_view
    }
}

/// OpenGL configuration passed to `OpenOpenGL` (`struct vlc_gl_cfg`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VlcGlCfg {
    pub need_alpha: bool,
}

/// OpenGL API kind (`VLC_OPENGL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VlcGlApiType {
    OpenGl,
    OpenGlEs2,
}

/// Picture passed to `PictureRender` / `PictureDisplay` (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub frame: VlcFrame,
}

/// Subpicture overlay passed to `PictureRender` (`vlc_render_subpicture`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RenderSubpicture {
    pub regions_count: usize,
}

/// Abstraction over `vout_display_opengl_t` from `opengl/vout_helper.h`.
pub trait VoutDisplayOpenGl: Send + Sync {
    fn subpicture_chromas(&self) -> Vec<VlcFourcc>;
    fn set_viewpoint(&mut self, viewpoint: &VlcViewpoint) -> VlcResult<()>;
    fn change_projection(&mut self, projection: VideoProjectionMode);
    fn viewport(&mut self, x: i32, y: i32, width: u32, height: u32);
    fn set_output_size(&mut self, width: u32, height: u32);
    fn prepare(&mut self, pic: &Picture, subpicture: Option<&RenderSubpicture>) -> VlcResult<()>;
    fn display(&mut self) -> VlcResult<()>;
}

/// Recorded calls for verifying `vout_display_opengl_*` interactions.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct OpenGlRenderer {
    pub viewpoint: VlcViewpoint,
    pub projection: VideoProjectionMode,
    pub viewport: (i32, i32, u32, u32),
    pub output_size: (u32, u32),
    pub prepared_frames: u64,
    pub displayed_frames: u64,
    pub spu_chromas: Vec<VlcFourcc>,
}

impl OpenGlRenderer {
    pub fn new(viewpoint: VlcViewpoint) -> Self {
        Self {
            viewpoint,
            projection: VideoProjectionMode::Rectangular,
            viewport: (0, 0, 0, 0),
            output_size: (0, 0),
            prepared_frames: 0,
            displayed_frames: 0,
            spu_chromas: vec![
                VlcFourcc::from_bytes(*b"RGBA"),
                VlcFourcc::from_bytes(*b"YUVA"),
            ],
        }
    }
}

impl VoutDisplayOpenGl for OpenGlRenderer {
    fn subpicture_chromas(&self) -> Vec<VlcFourcc> {
        self.spu_chromas.clone()
    }

    fn set_viewpoint(&mut self, viewpoint: &VlcViewpoint) -> VlcResult<()> {
        self.viewpoint = *viewpoint;
        Ok(())
    }

    fn change_projection(&mut self, projection: VideoProjectionMode) {
        self.projection = projection;
    }

    fn viewport(&mut self, x: i32, y: i32, width: u32, height: u32) {
        self.viewport = (x, y, width, height);
    }

    fn set_output_size(&mut self, width: u32, height: u32) {
        self.output_size = (width, height);
    }

    fn prepare(&mut self, _pic: &Picture, _subpicture: Option<&RenderSubpicture>) -> VlcResult<()> {
        self.prepared_frames = self.prepared_frames.saturating_add(1);
        Ok(())
    }

    fn display(&mut self) -> VlcResult<()> {
        self.displayed_frames = self.displayed_frames.saturating_add(1);
        Ok(())
    }
}

pub type RenderCallback = Arc<dyn Fn(CaSize) + Send + Sync>;

/// `VLCCAOpenGLLayer` — Core Animation `CAOpenGLLayer` subclass that drives
/// OpenGL rendering for VLC video frames.
pub struct VlcCaOpenGlLayer {
    display_lock: Mutex<()>,
    gl: Mutex<Option<Arc<VlcGl>>>,
    gl_context: Arc<CglContext>,
    is_ready: AtomicBool,
    asynchronous: AtomicBool,
    pub needs_display_on_bounds_change: bool,
    pub autoresizing_mask: AutoresizingMask,
    pub opaque: f64,
    pub hidden: bool,
    bounds: Mutex<CaRect>,
    contents_scale: Mutex<f64>,
    render: Mutex<Option<RenderCallback>>,
    transaction_flushes: AtomicU64,
}

impl VlcCaOpenGlLayer {
    /// Mirrors `-[VLCCAOpenGLLayer init:context:]`.
    pub fn new(gl: Arc<VlcGl>, context: Arc<CglContext>) -> Arc<Self> {
        let retained = context.retain();
        Arc::new(Self {
            display_lock: Mutex::new(()),
            gl: Mutex::new(Some(gl)),
            gl_context: retained,
            is_ready: AtomicBool::new(false),
            asynchronous: AtomicBool::new(false),
            needs_display_on_bounds_change: true,
            autoresizing_mask: AutoresizingMask::WIDTH_AND_HEIGHT_SIZABLE,
            opaque: 1.0,
            hidden: false,
            bounds: Mutex::new(CaRect::default()),
            contents_scale: Mutex::new(1.0),
            render: Mutex::new(None),
            transaction_flushes: AtomicU64::new(0),
        })
    }

    pub fn set_render(&self, callback: Option<RenderCallback>) {
        if let Ok(mut guard) = self.render.lock() {
            *guard = callback;
        }
    }

    pub fn set_bounds(&self, bounds: CaRect) {
        if let Ok(mut guard) = self.bounds.lock() {
            *guard = bounds;
        }
    }

    pub fn set_contents_scale(&self, scale: f64) {
        if let Ok(mut guard) = self.contents_scale.lock() {
            *guard = scale;
        }
    }

    pub fn set_asynchronous(&self, asynchronous: bool) {
        self.asynchronous.store(asynchronous, Ordering::Release);
    }

    pub fn is_asynchronous(&self) -> bool {
        self.asynchronous.load(Ordering::Acquire)
    }

    pub fn is_ready(&self) -> bool {
        self.is_ready.load(Ordering::Acquire)
    }

    pub fn transaction_flushes(&self) -> u64 {
        self.transaction_flushes.load(Ordering::Acquire)
    }

    /// Mirrors `-[VLCCAOpenGLLayer markReady]`.
    pub fn mark_ready(&self) {
        self.is_ready.store(true, Ordering::Release);
    }

    /// Mirrors `-[VLCCAOpenGLLayer vlcClose]`.
    ///
    /// Invalidates the reference to `vlc_gl_t` and resets `_is_ready`.
    pub fn vlc_close(&self) {
        self.is_ready.store(false, Ordering::Release);
        if let Ok(mut guard) = self.gl.lock() {
            *guard = None;
        }
    }

    /// Mirrors `-[VLCCAOpenGLLayer display]`.
    pub fn display(&self, viewport_dims: [i32; 4]) -> VlcResult<()> {
        let _display_guard = self
            .display_lock
            .lock()
            .map_err(|_| VlcError::Generic("display lock poisoned".into()))?;

        let now = CvTimeStamp::default();
        if self.can_draw_in_cgl_context(0.0, &now) {
            self.draw_in_cgl_context(viewport_dims, 0.0, &now)?;
        }
        self.transaction_flushes.fetch_add(1, Ordering::AcqRel);
        Ok(())
    }

    /// Mirrors `-[VLCCAOpenGLLayer displayFromVout]`.
    ///
    /// Skips forced vout updates while `asynchronous` is `true` (live window resize).
    pub fn display_from_vout(&self, viewport_dims: [i32; 4]) -> VlcResult<()> {
        if self.is_asynchronous() {
            return Ok(());
        }
        self.display(viewport_dims)
    }

    /// Mirrors `-[VLCCAOpenGLLayer canDrawInCGLContext:pixelFormat:forLayerTime:displayTime:]`.
    pub fn can_draw_in_cgl_context(&self, _time_interval: f64, _time_stamp: &CvTimeStamp) -> bool {
        let has_gl = self.gl.lock().map(|g| g.is_some()).unwrap_or(false);
        if !has_gl {
            return false;
        }
        self.is_ready.load(Ordering::Acquire)
    }

    /// Mirrors `-[VLCCAOpenGLLayer drawInCGLContext:pixelFormat:forLayerTime:displayTime:]`.
    pub fn draw_in_cgl_context(
        &self,
        viewport_dims: [i32; 4],
        _time_interval: f64,
        _time_stamp: &CvTimeStamp,
    ) -> VlcResult<()> {
        let gl = self
            .gl
            .lock()
            .map_err(|_| VlcError::Generic("layer gl lock poisoned".into()))?
            .clone();

        let Some(gl) = gl else {
            return Ok(());
        };

        gl.make_current()?;

        let mut new_size = CaSize::new(viewport_dims[2] as f64, viewport_dims[3] as f64);
        if new_size.is_zero() {
            let bounds = self.bounds.lock().map(|b| *b).unwrap_or_default();
            let scale = self.contents_scale.lock().map(|s| *s).unwrap_or(1.0);
            new_size = CaSize::new(bounds.size.width * scale, bounds.size.height * scale);
        }

        let render_cb = self.render.lock().ok().and_then(|g| g.clone());
        if let Some(cb) = render_cb {
            cb(new_size);
        }

        gl.release_current()?;
        gl.swap()?;
        Ok(())
    }

    /// Mirrors `-[VLCCAOpenGLLayer copyCGLPixelFormatForDisplayMask:]`.
    pub fn copy_cgl_pixel_format_for_display_mask(&self, _mask: u32) -> Option<CglPixelFormat> {
        self.gl_context.pixel_format().map(|mut fmt| {
            fmt.retain_count = fmt.retain_count.saturating_add(1);
            fmt
        })
    }

    /// Mirrors `-[VLCCAOpenGLLayer copyCGLContextForPixelFormat:]`.
    pub fn copy_cgl_context_for_pixel_format(&self) -> Arc<CglContext> {
        self.gl_context.retain()
    }
}

impl Drop for VlcCaOpenGlLayer {
    fn drop(&mut self) {
        self.gl_context.release();
    }
}

/// `VLCVideoLayerView` — `NSView` subclass backed by `VlcCaOpenGlLayer`.
pub struct VlcVideoLayerView {
    view_id: u64,
    runtime: Arc<CglRuntime>,
    container: Arc<Mutex<dyn OpenGlVideoViewEmbedding>>,
    context: Arc<CglContext>,
    context_previous: Mutex<Option<Arc<CglContext>>>,
    gl_attached: Mutex<bool>,
    layer: Mutex<Option<Arc<VlcCaOpenGlLayer>>>,
    pub frame: CaRect,
    pub autoresizing_mask: AutoresizingMask,
    pub wants_layer: bool,
}

static NEXT_VIEW_ID: AtomicU64 = AtomicU64::new(1);

impl VlcVideoLayerView {
    /// Mirrors `-[VLCVideoLayerView init:]`.
    pub fn new(
        runtime: Arc<CglRuntime>,
        container: Arc<Mutex<dyn OpenGlVideoViewEmbedding>>,
    ) -> VlcResult<Arc<Self>> {
        let context = runtime.vlc_create_cgl_context()?;
        let view_id = NEXT_VIEW_ID.fetch_add(1, Ordering::Relaxed);

        let frame = {
            let mut cont = container
                .lock()
                .map_err(|_| VlcError::Generic("container lock poisoned".into()))?;
            if !cont.is_embedding_container() {
                context.release();
                return Err(VlcError::Unsupported(
                    "drawable-nsobject is neither embedding delegate nor NSView".into(),
                ));
            }
            cont.add_vout_subview(view_id);
            cont.bounds()
        };

        Ok(Arc::new(Self {
            view_id,
            runtime,
            container,
            context,
            context_previous: Mutex::new(None),
            gl_attached: Mutex::new(true),
            layer: Mutex::new(None),
            frame,
            autoresizing_mask: AutoresizingMask::WIDTH_AND_HEIGHT_SIZABLE,
            wants_layer: true,
        }))
    }

    pub fn view_id(&self) -> u64 {
        self.view_id
    }

    pub fn context(&self) -> &Arc<CglContext> {
        &self.context
    }

    pub fn layer(&self) -> Option<Arc<VlcCaOpenGlLayer>> {
        self.layer.lock().ok().and_then(|g| g.clone())
    }

    /// Mirrors `-[VLCVideoLayerView makeBackingLayer]`.
    pub fn make_backing_layer(&self, gl: Arc<VlcGl>) -> VlcResult<Arc<VlcCaOpenGlLayer>> {
        let attached = self
            .gl_attached
            .lock()
            .map(|g| *g)
            .unwrap_or(false);
        if !attached {
            return Err(VlcError::Generic(
                "Cannot create backing layer without vout display!".into(),
            ));
        }

        let layer = VlcCaOpenGlLayer::new(gl, Arc::clone(&self.context));
        layer.set_bounds(self.frame);
        if let Ok(mut guard) = self.layer.lock() {
            *guard = Some(Arc::clone(&layer));
        }
        Ok(layer)
    }

    /// Mirrors `-[VLCVideoLayerView lockContext]`.
    pub fn lock_context(&self) -> VlcResult<()> {
        let prev = self.runtime.current_context();
        let switching = prev
            .as_ref()
            .map(|p| p.id() != self.context.id())
            .unwrap_or(true);

        if switching {
            self.runtime
                .set_current_context(Some(Arc::clone(&self.context)))
                .map_err(|e| {
                    VlcError::Generic(format!("Failure setting current CGLContext: {}", e.as_str()))
                })?;
        }

        if let Ok(mut guard) = self.context_previous.lock() {
            *guard = prev;
        }

        self.context.lock_context().map_err(|e| {
            VlcError::Generic(format!("Failure locking CGLContext: {}", e.as_str()))
        })
    }

    /// Mirrors `-[VLCVideoLayerView unlockContext]`.
    pub fn unlock_context(&self) -> VlcResult<()> {
        let current = self.runtime.current_context();
        if current.as_ref().map(|c| c.id()) != Some(self.context.id()) {
            return Err(VlcError::Generic(
                "unlockContext called when managed CGLContext is not current".into(),
            ));
        }

        self.context.unlock_context().map_err(|e| {
            VlcError::Generic(format!("Failure unlocking CGLContext: {}", e.as_str()))
        })?;

        let prev = self
            .context_previous
            .lock()
            .map_err(|_| VlcError::Generic("context_previous lock poisoned".into()))?
            .take();

        let restoring = prev
            .as_ref()
            .map(|p| p.id() != self.context.id())
            .unwrap_or(true);

        if restoring {
            self.runtime.set_current_context(prev).map_err(|e| {
                VlcError::Generic(format!(
                    "Failure restoring previous CGLContext: {}",
                    e.as_str()
                ))
            })?;
        }

        Ok(())
    }

    /// Mirrors `-[VLCVideoLayerView swap]`.
    pub fn swap(&self) -> VlcResult<()> {
        self.context.flush_drawable().map_err(|e| {
            VlcError::Generic(format!("Failure flushing CGLContext: {}", e.as_str()))
        })
    }

    /// Mirrors `-[VLCVideoLayerView viewWillStartLiveResize]`.
    pub fn view_will_start_live_resize(&self) {
        if let Some(layer) = self.layer() {
            layer.set_asynchronous(true);
        }
    }

    /// Mirrors `-[VLCVideoLayerView viewDidEndLiveResize]`.
    pub fn view_did_end_live_resize(&self) {
        if let Some(layer) = self.layer() {
            layer.set_asynchronous(false);
        }
    }

    /// Mirrors `-[VLCVideoLayerView layer:shouldInheritContentsScale:fromWindow:]`.
    pub fn should_inherit_contents_scale(&self, _new_scale: f64) -> bool {
        true
    }

    /// Mirrors `-[VLCVideoLayerView isOpaque]`.
    pub fn is_opaque(&self) -> bool {
        true
    }

    /// Mirrors `-[VLCVideoLayerView vlcClose]`.
    pub fn vlc_close(&self) -> VlcResult<()> {
        if let Some(layer) = self.layer() {
            layer.vlc_close();
        }

        if let Ok(mut attached) = self.gl_attached.lock() {
            *attached = false;
        }

        let has_prev = self
            .context_previous
            .lock()
            .map(|g| g.is_some())
            .unwrap_or(false);
        if has_prev {
            return Err(VlcError::Generic(
                "vlcClose called with unbalanced MakeCurrent/ReleaseCurrent".into(),
            ));
        }

        self.context.release();

        if let Ok(mut cont) = self.container.lock() {
            cont.remove_vout_subview(self.view_id);
        }
        Ok(())
    }
}

/// Pure-Rust representation of `vlc_gl_t` with callbacks bound to `VlcVideoLayerView`.
pub struct VlcGl {
    pub api_type: VlcGlApiType,
    pub cfg: VlcGlCfg,
    view: Arc<VlcVideoLayerView>,
    runtime: Arc<CglRuntime>,
}

impl VlcGl {
    /// Mirrors `OpenOpenGL`.
    pub fn open(
        runtime: Arc<CglRuntime>,
        container: Arc<Mutex<dyn OpenGlVideoViewEmbedding>>,
        cfg: VlcGlCfg,
    ) -> VlcResult<Arc<Self>> {
        let view = VlcVideoLayerView::new(Arc::clone(&runtime), container)?;
        let gl = Arc::new(Self {
            api_type: VlcGlApiType::OpenGl,
            cfg,
            view,
            runtime,
        });
        gl.view.make_backing_layer(Arc::clone(&gl))?;
        Ok(gl)
    }

    pub fn view(&self) -> &Arc<VlcVideoLayerView> {
        &self.view
    }

    pub fn layer(&self) -> Option<Arc<VlcCaOpenGlLayer>> {
        self.view.layer()
    }

    /// Mirrors `gl_cb_MakeCurrent`.
    pub fn make_current(&self) -> VlcResult<()> {
        self.view.lock_context()
    }

    /// Mirrors `gl_cb_ReleaseCurrent`.
    pub fn release_current(&self) -> VlcResult<()> {
        self.view.unlock_context()
    }

    /// Mirrors `gl_cb_Swap`.
    pub fn swap(&self) -> VlcResult<()> {
        self.view.swap()
    }

    /// Mirrors `gl_cb_GetProcAddress`.
    pub fn get_proc_address(&self, name: &str) -> Option<usize> {
        self.runtime.get_proc_address(name)
    }

    /// Mirrors `CloseOpenGL`.
    pub fn close(&self) -> VlcResult<()> {
        self.view.vlc_close()
    }
}

/// Shared mutable state inside `vout_display_sys_t`.
struct DisplaySysState<R: VoutDisplayOpenGl> {
    vgl: Option<R>,
    place: VoutDisplayPlace,
    cfg: VoutDisplayCfg,
    source: VideoFormat,
    change_projection: bool,
    projection: VideoProjectionMode,
    viewpoint: VlcViewpoint,
}

/// Port of `vout_display_sys_t` and the `caopengllayer` `vout_display_t` module.
pub struct CaOpenGlLayerDisplay<R: VoutDisplayOpenGl> {
    gl: Option<Arc<VlcGl>>,
    state: Arc<Mutex<DisplaySysState<R>>>,
    pub subpicture_chromas: Vec<VlcFourcc>,
}

impl<R: VoutDisplayOpenGl + 'static> CaOpenGlLayerDisplay<R> {
    /// Mirrors `Open(vout_display_t *vd, video_format_t *fmt, vlc_video_context *context)`.
    pub fn open<F>(
        cfg: &VoutDisplayCfg,
        source: &VideoFormat,
        macos_version: MacOsVersion,
        force: bool,
        runtime: Arc<CglRuntime>,
        container: Option<Arc<Mutex<dyn OpenGlVideoViewEmbedding>>>,
        create_renderer: F,
    ) -> VlcResult<Self>
    where
        F: FnOnce(&VideoFormat, &Arc<VlcGl>, &VlcViewpoint) -> VlcResult<R>,
    {
        if cfg.window_type != VlcWindowType::NsObject {
            return Err(VlcError::Generic(
                "window type is not VLC_WINDOW_TYPE_NSOBJECT".into(),
            ));
        }

        if !macos_version.is_at_least_10_14() && !force {
            return Err(VlcError::Generic(
                "caopengllayer requires macOS 10.14 or higher unless forced".into(),
            ));
        }

        let Some(container) = container else {
            return Err(VlcError::Generic("No drawable-nsobject found!".into()));
        };

        let gl_cfg = VlcGlCfg { need_alpha: false };
        let gl = VlcGl::open(runtime, container, gl_cfg)?;

        let mut place = vout_display_place_picture(source, &cfg.display);
        invert_place_y(&mut place, cfg.display.height);

        let state = Arc::new(Mutex::new(DisplaySysState::<R> {
            vgl: None,
            place,
            cfg: cfg.clone(),
            source: source.clone(),
            change_projection: false,
            projection: cfg.projection,
            viewpoint: cfg.viewpoint,
        }));

        if let Some(layer) = gl.layer() {
            let state_ref = Arc::clone(&state);
            layer.set_render(Some(Arc::new(move |display_size: CaSize| {
                if let Ok(mut sys) = state_ref.lock() {
                    sys.cfg.display.width = display_size.width.max(0.0) as u32;
                    sys.cfg.display.height = display_size.height.max(0.0) as u32;
                    let updated_place =
                        vout_display_place_picture(&sys.source, &sys.cfg.display);
                    sys.place = updated_place;

                    let place = sys.place;
                    let out_w = sys.cfg.display.width;
                    let out_h = sys.cfg.display.height;
                    if let Some(vgl) = sys.vgl.as_mut() {
                        vgl.viewport(place.x, place.y, place.width, place.height);
                        vgl.set_output_size(out_w, out_h);
                        let _ = vgl.display();
                    }
                }
            })));
        }

        gl.make_current()?;
        let renderer_res = create_renderer(source, &gl, &cfg.viewpoint);
        let release_res = gl.release_current();

        let vgl = match (renderer_res, release_res) {
            (Ok(r), Ok(())) => r,
            (Err(e), _) | (_, Err(e)) => {
                let _ = gl.close();
                return Err(e);
            }
        };

        let spu_chromas = vgl.subpicture_chromas();
        if let Ok(mut sys) = state.lock() {
            sys.vgl = Some(vgl);
        }

        Ok(Self {
            gl: Some(gl),
            state,
            subpicture_chromas: spu_chromas,
        })
    }

    /// Mirrors `SetViewpoint`.
    pub fn set_viewpoint(&mut self, viewpoint: &VlcViewpoint) -> VlcResult<()> {
        let Some(gl) = self.gl.as_ref() else {
            return Err(VlcError::Generic("missing gl context".into()));
        };
        gl.make_current()?;
        let res = (|| {
            let mut sys = self
                .state
                .lock()
                .map_err(|_| VlcError::Generic("sys lock poisoned".into()))?;
            sys.viewpoint = *viewpoint;
            if let Some(vgl) = sys.vgl.as_mut() {
                vgl.set_viewpoint(viewpoint)
            } else {
                Err(VlcError::Generic("missing OpenGL renderer".into()))
            }
        })();
        let _ = gl.release_current();
        res
    }

    /// Mirrors `ChangeSourceProjection`.
    pub fn change_source_projection(&mut self, projection: VideoProjectionMode) -> VlcResult<()> {
        let mut sys = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("sys lock poisoned".into()))?;
        sys.projection = projection;
        sys.change_projection = true;
        Ok(())
    }

    /// Mirrors `PictureRender`.
    pub fn picture_render(
        &mut self,
        pic: &Picture,
        subpicture: Option<&RenderSubpicture>,
        _date: VlcTick,
    ) -> VlcResult<()> {
        let Some(gl) = self.gl.as_ref() else {
            return Err(VlcError::Generic("missing gl context".into()));
        };

        if gl.make_current().is_ok() {
            let prep_res = {
                let sys = self
                    .state
                    .lock()
                    .map_err(|_| VlcError::Generic("sys lock poisoned".into()));
                match sys {
                    Ok(mut sys) => {
                        let projection = sys.projection;
                        let place = sys.place;
                        let out_w = sys.cfg.display.width;
                        let out_h = sys.cfg.display.height;
                        let need_proj = sys.change_projection;

                        let res = if let Some(vgl) = sys.vgl.as_mut() {
                            if need_proj {
                                vgl.change_projection(projection);
                                vgl.viewport(place.x, place.y, place.width, place.height);
                                vgl.set_output_size(out_w, out_h);
                            }
                            vgl.prepare(pic, subpicture)
                        } else {
                            Ok(())
                        };
                        if need_proj {
                            sys.change_projection = false;
                        }
                        res
                    }
                    Err(e) => Err(e),
                }
            };
            gl.release_current()?;
            prep_res?;
            if let Some(layer) = gl.layer() {
                layer.mark_ready();
            }
        }

        Ok(())
    }

    /// Mirrors `PictureDisplay`.
    pub fn picture_display(&mut self, _pic: &Picture) -> VlcResult<()> {
        let Some(gl) = self.gl.as_ref() else {
            return Err(VlcError::Generic("missing gl context".into()));
        };
        let layer = gl
            .layer()
            .ok_or_else(|| VlcError::Generic("missing backing layer".into()))?;
        let display_size = self
            .state
            .lock()
            .map(|s| s.cfg.display)
            .unwrap_or_default();
        layer.display_from_vout([0, 0, display_size.width as i32, display_size.height as i32])
    }

    /// Mirrors `PlacementChanged`.
    pub fn placement_changed(
        &mut self,
        new_cfg: &VoutDisplayCfg,
        _place: &VoutDisplayPlace,
    ) -> VlcResult<()> {
        let mut sys = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("sys lock poisoned".into()))?;

        let mut cfg = new_cfg.clone();
        cfg.display.width = sys.cfg.display.width;
        cfg.display.height = sys.cfg.display.height;
        sys.cfg = cfg;

        let mut place = vout_display_place_picture(&sys.source, &sys.cfg.display);
        invert_place_y(&mut place, sys.cfg.display.height);
        sys.place = place;
        Ok(())
    }

    /// Mirrors `AspectChanged`.
    pub fn aspect_changed(
        &mut self,
        new_source: &VideoFormat,
        new_cfg: &VoutDisplayCfg,
    ) -> VlcResult<()> {
        let mut sys = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("sys lock poisoned".into()))?;

        let mut cfg = new_cfg.clone();
        cfg.display.width = sys.cfg.display.width;
        cfg.display.height = sys.cfg.display.height;
        sys.cfg = cfg;
        sys.source = new_source.clone();

        let mut place = vout_display_place_picture(&sys.source, &sys.cfg.display);
        invert_place_y(&mut place, sys.cfg.display.height);
        sys.place = place;
        Ok(())
    }

    pub fn current_place(&self) -> VlcResult<VoutDisplayPlace> {
        self.state
            .lock()
            .map(|s| s.place)
            .map_err(|_| VlcError::Generic("sys lock poisoned".into()))
    }

    pub fn current_viewpoint(&self) -> VlcResult<VlcViewpoint> {
        self.state
            .lock()
            .map(|s| s.viewpoint)
            .map_err(|_| VlcError::Generic("sys lock poisoned".into()))
    }

    pub fn with_renderer<F, T>(&self, f: F) -> VlcResult<T>
    where
        F: FnOnce(&R) -> T,
    {
        let sys = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("sys lock poisoned".into()))?;
        let vgl = sys
            .vgl
            .as_ref()
            .ok_or_else(|| VlcError::Generic("renderer already closed".into()))?;
        Ok(f(vgl))
    }

    pub fn gl(&self) -> Option<&Arc<VlcGl>> {
        self.gl.as_ref()
    }

    /// Mirrors `Close(vout_display_t *vd)`.
    pub fn close(&mut self) -> VlcResult<()> {
        if let Some(gl) = self.gl.take() {
            let has_vgl = self
                .state
                .lock()
                .map(|s| s.vgl.is_some())
                .unwrap_or(false);
            if has_vgl && gl.make_current().is_ok() {
                if let Ok(mut sys) = self.state.lock() {
                    sys.vgl = None;
                }
                let _ = gl.release_current();
            }
            gl.close()?;
        }
        Ok(())
    }
}

impl<R: VoutDisplayOpenGl> Drop for CaOpenGlLayerDisplay<R> {
    fn drop(&mut self) {
        if let Some(gl) = self.gl.take() {
            if let Ok(mut sys) = self.state.lock() {
                sys.vgl = None;
            }
            let _ = gl.close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_power_renderer_selection_picks_accelerated_main_display_intel() {
        let renderers = vec![
            CglRendererInfo {
                renderer_id: 0x0002_2600,
                vendor: CglRendererVendor::DiscreteOrOther(0x0002_2600),
                accelerated: true,
                display_id: 1,
            },
            CglRendererInfo {
                renderer_id: 0x0002_4400,
                vendor: CglRendererVendor::IntelHd4000,
                accelerated: false,
                display_id: 1,
            },
            CglRendererInfo {
                renderer_id: 0x0002_4500,
                vendor: CglRendererVendor::IntelHd5000,
                accelerated: true,
                display_id: 2,
            },
            CglRendererInfo {
                renderer_id: 0x0002_4300,
                vendor: CglRendererVendor::IntelHd,
                accelerated: true,
                display_id: 1,
            },
        ];

        let runtime = CglRuntime::new(1, renderers);
        assert_eq!(runtime.vlc_search_gl_renderer_id(), Some(0x0002_4300));

        let ctx = runtime.vlc_create_cgl_context().expect("create CGL context");
        let pf = ctx.pixel_format().expect("pixel format exists");
        assert_eq!(pf.selected_renderer_id, Some(0x0002_4300));
        assert!(pf
            .attributes
            .contains(&CglPixelFormatAttribute::SupportsAutomaticGraphicsSwitching));
        assert!(pf
            .attributes
            .contains(&CglPixelFormatAttribute::RendererId(0x0002_4300)));
    }

    #[test]
    fn open_gates_window_type_and_macos_version() {
        let runtime = Arc::new(CglRuntime::default());
        let container: Arc<Mutex<dyn OpenGlVideoViewEmbedding>> =
            Arc::new(Mutex::new(DrawableNsContainer::new(1280.0, 720.0, true)));

        let source = VideoFormat {
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            sar: VlcRational::new(1, 1),
            ..Default::default()
        };

        let mut bad_win_cfg = VoutDisplayCfg::default();
        bad_win_cfg.window_type = VlcWindowType::Xid;
        assert!(CaOpenGlLayerDisplay::open(
            &bad_win_cfg,
            &source,
            MacOsVersion::new(10, 15, 0),
            false,
            Arc::clone(&runtime),
            Some(Arc::clone(&container)),
            |_, _, vp| Ok(OpenGlRenderer::new(*vp)),
        )
        .is_err());

        let old_os = MacOsVersion::new(10, 13, 6);
        let cfg = VoutDisplayCfg {
            window_type: VlcWindowType::NsObject,
            display: VoutDisplaySize {
                width: 1280,
                height: 720,
            },
            ..Default::default()
        };
        assert!(CaOpenGlLayerDisplay::open(
            &cfg,
            &source,
            old_os,
            false,
            Arc::clone(&runtime),
            Some(Arc::clone(&container)),
            |_, _, vp| Ok(OpenGlRenderer::new(*vp)),
        )
        .is_err());

        let mut forced = CaOpenGlLayerDisplay::open(
            &cfg,
            &source,
            old_os,
            true,
            Arc::clone(&runtime),
            Some(Arc::clone(&container)),
            |_, _, vp| Ok(OpenGlRenderer::new(*vp)),
        )
        .expect("force=true allows older macOS");
        forced.close().expect("clean close");
    }

    #[test]
    fn render_display_and_live_resize_lifecycle() {
        let runtime = Arc::new(CglRuntime::default());
        let container_raw = Arc::new(Mutex::new(DrawableNsContainer::new(1280.0, 720.0, true)));
        let container: Arc<Mutex<dyn OpenGlVideoViewEmbedding>> = container_raw.clone();

        let source = VideoFormat {
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            sar: VlcRational::new(1, 1),
            ..Default::default()
        };
        let cfg = VoutDisplayCfg {
            window_type: VlcWindowType::NsObject,
            display: VoutDisplaySize {
                width: 1280,
                height: 720,
            },
            ..Default::default()
        };

        let mut vd = CaOpenGlLayerDisplay::open(
            &cfg,
            &source,
            MacOsVersion::new(14, 0, 0),
            false,
            Arc::clone(&runtime),
            Some(container),
            |_, _, vp| Ok(OpenGlRenderer::new(*vp)),
        )
        .expect("open display");

        assert_eq!(container_raw.lock().unwrap().attached_subviews.len(), 1);

        let pic = Picture {
            format: source.clone(),
            frame: VlcFrame::new(vec![0u8; 16]),
        };

        vd.change_source_projection(VideoProjectionMode::Equirectangular)
            .expect("set projection");
        vd.picture_render(&pic, None, VLC_TICK_0)
            .expect("prepare picture");

        let layer = vd.gl().unwrap().layer().unwrap();
        assert!(layer.is_ready());

        // Normal display renders and flushes drawable.
        vd.picture_display(&pic).expect("display picture");
        assert_eq!(layer.transaction_flushes(), 1);
        assert_eq!(vd.with_renderer(|r| r.displayed_frames).unwrap(), 1);
        assert_eq!(
            vd.with_renderer(|r| r.projection).unwrap(),
            VideoProjectionMode::Equirectangular
        );

        // During live resize, displayFromVout becomes a no-op.
        vd.gl().unwrap().view().view_will_start_live_resize();
        vd.picture_display(&pic).expect("skipped during live resize");
        assert_eq!(layer.transaction_flushes(), 1);
        vd.gl().unwrap().view().view_did_end_live_resize();

        vd.close().expect("close display");
        assert!(container_raw.lock().unwrap().attached_subviews.is_empty());
    }

    #[test]
    fn placement_y_inversion_and_viewpoint_updates() {
        let runtime = Arc::new(CglRuntime::default());
        let container: Arc<Mutex<dyn OpenGlVideoViewEmbedding>> =
            Arc::new(Mutex::new(DrawableNsContainer::new(800.0, 600.0, false)));

        let source = VideoFormat {
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            sar: VlcRational::new(1, 1),
            ..Default::default()
        };
        let cfg = VoutDisplayCfg {
            window_type: VlcWindowType::NsObject,
            display: VoutDisplaySize {
                width: 800,
                height: 600,
            },
            ..Default::default()
        };

        let mut vd = CaOpenGlLayerDisplay::open(
            &cfg,
            &source,
            MacOsVersion::new(13, 0, 0),
            false,
            runtime,
            Some(container),
            |_, _, vp| Ok(OpenGlRenderer::new(*vp)),
        )
        .expect("open display");

        // 16:9 inside 800x600 => 800x450 centered at y = 75; Y-inverted => 600 - (75 + 450) = 75.
        let place = vd.current_place().expect("place");
        assert_eq!(
            place,
            VoutDisplayPlace {
                x: 0,
                y: 75,
                width: 800,
                height: 450,
            }
        );

        let new_vp = VlcViewpoint {
            yaw: 45.0,
            pitch: -10.0,
            roll: 0.0,
            fov: 80.0,
        };
        vd.set_viewpoint(&new_vp).expect("set viewpoint");
        assert_eq!(vd.current_viewpoint().unwrap(), new_vp);
        assert_eq!(vd.with_renderer(|r| r.viewpoint).unwrap(), new_vp);

        let square_source = VideoFormat {
            width: 600,
            height: 600,
            visible_width: 600,
            visible_height: 600,
            sar: VlcRational::new(1, 1),
            ..Default::default()
        };
        vd.aspect_changed(&square_source, &cfg)
            .expect("aspect changed");
        assert_eq!(
            vd.current_place().unwrap(),
            VoutDisplayPlace {
                x: 100,
                y: 0,
                width: 600,
                height: 600,
            }
        );
    }
}
