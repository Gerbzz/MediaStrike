//! Pure-Rust port of `videolan/vlc` `modules/video_output/macosx.m` (MacOS X OpenGL provider).
//!
//! Upstream provenance:
//! - Original file: `modules/video_output/macosx.m` (~646 LOC)
//! - Copyright (C) 2001-2013 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! This module provides a safe, self-contained Rust model of the macOS OpenGL
//! video output (`VLCOpenGLVideoView`, `vout_display_sys_t`, `gl_sys`, display
//! callbacks, CGL context locking/swapping, HiDPI backing-coordinate reshape,
//! and Y-inverted OpenGL viewport placement).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Module shortname (`set_shortname("Mac OS X")`).
pub const MODULE_SHORTNAME: &str = "Mac OS X";
/// Module description (`set_description("Mac OS X OpenGL video output")`).
pub const MODULE_DESCRIPTION: &str = "Mac OS X OpenGL video output";
/// Module subcategory (`SUBCAT_VIDEO_VOUT`).
pub const MODULE_SUBCATEGORY: u32 = 202;
/// Module display callback priority (`set_callback_display(Open, 290)`).
pub const MODULE_CAPABILITY_SCORE: i32 = 290;
/// Module shortcuts (`add_shortcut("macosx", "vout_macosx")`).
pub const MODULE_SHORTCUTS: [&str; 2] = ["macosx", "vout_macosx"];
/// OpenGL submodule capability (`add_opengl_submodule_renderer()`).
pub const OPENGL_SUBMODULE_NAME: &str = "opengl_renderer";
/// OpenGL API identifier (`VLC_OPENGL`).
pub const VLC_OPENGL_API_TYPE: u32 = 1;

/// OpenGL color buffer clear bit (`GL_COLOR_BUFFER_BIT`).
pub const GL_COLOR_BUFFER_BIT: u32 = 0x0000_4000;
/// CGL swap interval parameter key (`kCGLCPSwapInterval`).
pub const CGL_CP_SWAP_INTERVAL: u32 = 222;
/// Cocoa notification name (`NSApplicationDidChangeScreenParametersNotification`).
pub const NS_APPLICATION_DID_CHANGE_SCREEN_PARAMETERS_NOTIFICATION: &str =
    "NSApplicationDidChangeScreenParametersNotification";
/// Variable name destroyed during `Close()` (`drawable-nsobject`).
pub const VAR_DRAWABLE_NSOBJECT: &str = "drawable-nsobject";

/// `NSViewWidthSizable` autoresizing mask flag.
pub const NS_VIEW_WIDTH_SIZABLE: u32 = 1 << 1;
/// `NSViewHeightSizable` autoresizing mask flag.
pub const NS_VIEW_HEIGHT_SIZABLE: u32 = 1 << 4;

/// Default initial view frame `(0, 0, 10, 10)` from `-[VLCOpenGLVideoView init]`.
pub const DEFAULT_INITIAL_FRAME: NsRect = NsRect {
    x: 0.0,
    y: 0.0,
    width: 10.0,
    height: 10.0,
};

/// Default OpenGL pixel format attribute list configured in `-[VLCOpenGLVideoView init]`.
pub const DEFAULT_PIXEL_FORMAT_ATTRIBS: [NsOpenGlPixelFormatAttribute; 7] = [
    NsOpenGlPixelFormatAttribute::DoubleBuffer,
    NsOpenGlPixelFormatAttribute::Accelerated,
    NsOpenGlPixelFormatAttribute::NoRecovery,
    NsOpenGlPixelFormatAttribute::ColorSize(24),
    NsOpenGlPixelFormatAttribute::AlphaSize(8),
    NsOpenGlPixelFormatAttribute::DepthSize(24),
    NsOpenGlPixelFormatAttribute::AllowOfflineRenderers,
];

/// Window type (`vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    /// macOS `NSObject` / `NSView` drawable (`VLC_WINDOW_TYPE_NSOBJECT`).
    NsObject,
    /// Any non-macOS window type.
    Other(u32),
}

/// Window handle payload (`vlc_window_t::handle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowHandle {
    /// Opaque `drawable-nsobject` identifier.
    NsObject(u64),
    /// Missing or non-macOS handle.
    None,
}

/// Minimal window descriptor referenced by `VoutDisplayCfg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub handle: VlcWindowHandle,
}

impl VlcWindow {
    pub const fn new_nsobject(handle_id: u64) -> Self {
        Self {
            window_type: VlcWindowType::NsObject,
            handle: VlcWindowHandle::NsObject(handle_id),
        }
    }
}

/// 3D / 360° viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 80.0,
        }
    }
}

/// Display pixel dimensions (`vout_display_cfg_t::display`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplaySize {
    pub width: u32,
    pub height: u32,
}

/// Video placement rectangle (`vout_display_place_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Horizontal/vertical alignment inside the display surface.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayAlign {
    /// `< 0` left, `0` center, `> 0` right.
    pub horizontal: i32,
    /// `< 0` top, `0` center, `> 0` bottom.
    pub vertical: i32,
}

/// Video output display configuration (`vout_display_cfg_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoutDisplayCfg {
    pub window: VlcWindow,
    pub display: VoutDisplaySize,
    pub sar: VlcRational,
    pub align: VoutDisplayAlign,
    pub is_display_filled: bool,
    pub viewpoint: VlcViewpoint,
}

impl VoutDisplayCfg {
    pub fn new(window: VlcWindow, width: u32, height: u32) -> Self {
        Self {
            window,
            display: VoutDisplaySize { width, height },
            sar: VlcRational::new(1, 1),
            align: VoutDisplayAlign::default(),
            is_display_filled: true,
            viewpoint: VlcViewpoint::default(),
        }
    }
}

/// Source video format (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar: VlcRational,
}

impl VideoFormat {
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            x_offset: 0,
            y_offset: 0,
            sar: VlcRational::new(1, 1),
        }
    }
}

/// Decoded video frame (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub frame: VlcFrame,
    pub date: VlcTick,
}

impl Picture {
    pub fn new(format: VideoFormat, frame: VlcFrame, date: VlcTick) -> Self {
        Self {
            format,
            frame,
            date,
        }
    }
}

/// Rendered subpicture payload (`vlc_render_subpicture`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RenderSubpicture {
    pub region_count: usize,
    pub pts: VlcTick,
}

/// Video decoder/hardware context (`vlc_video_context`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcVideoContext {
    pub context_id: u64,
    pub hardware_accelerated: bool,
}

/// Display capability output (`vout_display_info_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayInfo {
    pub subpicture_chromas: Vec<VlcFourcc>,
}

/// AppKit rectangle (`NSRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl NsRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }

    /// Converts point coordinates to backing pixel coordinates (`convertRectToBacking:`).
    pub fn convert_to_backing(self, backing_scale_factor: f64) -> Self {
        let scale = if backing_scale_factor > 0.0 && backing_scale_factor.is_finite() {
            backing_scale_factor
        } else {
            1.0
        };
        Self {
            x: self.x * scale,
            y: self.y * scale,
            width: self.width * scale,
            height: self.height * scale,
        }
    }
}

/// `NSOpenGLPixelFormatAttribute` entries used to configure `NSOpenGLPixelFormat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum NsOpenGlPixelFormatAttribute {
    DoubleBuffer,
    Accelerated,
    NoRecovery,
    ColorSize(u32),
    AlphaSize(u32),
    DepthSize(u32),
    AllowOfflineRenderers,
}

/// `CGLError` status codes returned by `CGLLockContext` / `CGLUnlockContext`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CglError {
    NoError,
    BadAttribute,
    BadContext,
    InvalidOperation,
}

/// Trait mirroring `@protocol VLCVideoViewEmbedding`.
pub trait VlcVideoViewEmbedding: Send {
    fn add_vout_subview(&mut self, view_id: u64);
    fn remove_vout_subview(&mut self, view_id: u64);
}

/// Container passed via `drawable-nsobject` (`id container`).
///
/// Mirrors the branch in `Open()`:
/// 1. Responds to `addVoutSubview:` (`VLCVideoViewEmbedding`), or
/// 2. Is an `NSView` (`addSubview:` + `setFrame:[parentView bounds]`), or
/// 3. Invalid object -> returns `VlcError::Generic`.
pub enum DrawableContainer {
    Embedding(Box<dyn VlcVideoViewEmbedding>),
    NsView {
        bounds: NsRect,
        subviews: Vec<u64>,
    },
    Invalid,
}

impl DrawableContainer {
    pub fn new_nsview(bounds: NsRect) -> Self {
        Self::NsView {
            bounds,
            subviews: Vec::new(),
        }
    }

    fn attach_view(&mut self, view: &mut VlcOpenGlVideoView) -> VlcResult<()> {
        match self {
            Self::Embedding(embedder) => {
                embedder.add_vout_subview(view.view_id);
                Ok(())
            }
            Self::NsView { bounds, subviews } => {
                if !subviews.contains(&view.view_id) {
                    subviews.push(view.view_id);
                }
                view.set_frame(*bounds);
                Ok(())
            }
            Self::Invalid => Err(VlcError::Generic(
                "Invalid drawable-nsobject object: must be an NSView or implement VLCVideoViewEmbedding".into(),
            )),
        }
    }

    fn detach_view(&mut self, view_id: u64) {
        match self {
            Self::Embedding(embedder) => embedder.remove_vout_subview(view_id),
            Self::NsView { subviews, .. } => subviews.retain(|&id| id != view_id),
            Self::Invalid => {}
        }
    }
}

/// State of the underlying `NSOpenGLContext` / `CGLContextObj`.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenGlContextState {
    pub cgl_context_id: u64,
    pub available: bool,
    pub lock_error: CglError,
    pub is_locked: bool,
    pub is_current: bool,
    pub swap_interval: i32,
    pub flush_count: u64,
}

impl OpenGlContextState {
    pub fn new(cgl_context_id: u64) -> Self {
        Self {
            cgl_context_id,
            available: true,
            lock_error: CglError::NoError,
            is_locked: false,
            is_current: false,
            swap_interval: 0,
            flush_count: 0,
        }
    }

    /// `CGLSetParameter(..., kCGLCPSwapInterval, ...)`
    pub fn set_parameter(&mut self, param: u32, value: i32) -> CglError {
        if param == CGL_CP_SWAP_INTERVAL {
            self.swap_interval = value;
            CglError::NoError
        } else {
            CglError::BadAttribute
        }
    }

    /// `CGLLockContext` + `[context makeCurrentContext]`
    pub fn lock_and_make_current(&mut self) -> Result<u64, CglError> {
        if !self.available {
            return Err(CglError::BadContext);
        }
        if self.lock_error != CglError::NoError {
            return Err(self.lock_error);
        }
        if self.is_locked {
            return Err(CglError::InvalidOperation);
        }
        self.is_locked = true;
        self.is_current = true;
        Ok(self.cgl_context_id)
    }

    /// `CGLUnlockContext`
    pub fn unlock(&mut self) -> CglError {
        if !self.is_locked {
            return CglError::InvalidOperation;
        }
        self.is_locked = false;
        self.is_current = false;
        CglError::NoError
    }

    /// `[[self openGLContext] flushBuffer]`
    pub fn flush_buffer(&mut self) {
        self.flush_count += 1;
    }
}

/// Pure-Rust representation of `@implementation VLCOpenGLVideoView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcOpenGlVideoView {
    pub view_id: u64,
    pub frame: NsRect,
    pub backing_scale_factor: f64,
    pub pixel_format: Vec<NsOpenGlPixelFormatAttribute>,
    pub wants_best_resolution_opengl_surface: bool,
    pub wants_extended_dynamic_range_opengl_surface: bool,
    pub autoresizing_mask: u32,
    pub screen_observer_registered: bool,
    pub screen_updates_disabled_until_flush: bool,
    pub super_update_count: u64,
    pub super_reshape_count: u64,
    pub vout_flushing: bool,
    pub vout_attached: bool,
    pub context: OpenGlContextState,
}

impl VlcOpenGlVideoView {
    /// Mirrors `-[VLCOpenGLVideoView init]`.
    ///
    /// Returns `None` if pixel format creation fails (empty attributes) or the
    /// caller requests `simulate_pixel_format_failure`.
    pub fn init(view_id: u64, pixel_format: Vec<NsOpenGlPixelFormatAttribute>) -> Option<Self> {
        if pixel_format.is_empty() {
            return None;
        }

        let mut context = OpenGlContextState::new(view_id.saturating_mul(10).saturating_add(1));
        // Swap buffers only during vertical retrace (`kCGLCPSwapInterval = 1`).
        let _ = context.set_parameter(CGL_CP_SWAP_INTERVAL, 1);

        Some(Self {
            view_id,
            frame: DEFAULT_INITIAL_FRAME,
            backing_scale_factor: 1.0,
            pixel_format,
            wants_best_resolution_opengl_surface: true,
            wants_extended_dynamic_range_opengl_surface: true,
            autoresizing_mask: NS_VIEW_WIDTH_SIZABLE | NS_VIEW_HEIGHT_SIZABLE,
            screen_observer_registered: true,
            screen_updates_disabled_until_flush: false,
            super_update_count: 0,
            super_reshape_count: 0,
            vout_flushing: false,
            vout_attached: false,
            context,
        })
    }

    /// Creates a `VLCOpenGLVideoView` with VLC's default macOS OpenGL pixel format attributes.
    pub fn new_default(view_id: u64) -> Option<Self> {
        Self::init(view_id, DEFAULT_PIXEL_FORMAT_ATTRIBS.to_vec())
    }

    /// Mirrors `-[VLCOpenGLVideoView dealloc]`.
    pub fn dealloc(&mut self) {
        self.screen_observer_registered = false;
        self.vout_attached = false;
    }

    /// Mirrors `-[VLCOpenGLVideoView setFrame:]`.
    pub fn set_frame(&mut self, frame: NsRect) {
        self.frame = frame;
    }

    /// Mirrors `-[VLCOpenGLVideoView convertRectToBacking:[self bounds]]`.
    pub fn backing_bounds(&self) -> NsRect {
        let bounds = NsRect::new(0.0, 0.0, self.frame.width, self.frame.height);
        bounds.convert_to_backing(self.backing_scale_factor)
    }

    /// Mirrors `-[VLCOpenGLVideoView setVoutDisplay:]`.
    pub fn set_vout_display(&mut self, attached: bool) {
        self.vout_attached = attached;
    }

    /// Mirrors `-[VLCOpenGLVideoView setVoutFlushing:]`.
    pub fn set_vout_flushing(&mut self, flushing: bool) {
        if !flushing {
            return;
        }
        self.vout_flushing = true;
    }

    /// Clears the flushing flag after a display cycle finishes.
    pub fn clear_vout_flushing(&mut self) {
        self.vout_flushing = false;
    }

    /// Mirrors `-[VLCOpenGLVideoView lockgl]`.
    pub fn lock_gl(&mut self) -> Result<(), CglError> {
        self.context.lock_and_make_current().map(|_| ())
    }

    /// Mirrors `-[VLCOpenGLVideoView unlockgl]`.
    pub fn unlock_gl(&mut self) {
        let _ = self.context.unlock();
    }

    /// Mirrors `-[VLCOpenGLVideoView update]`.
    pub fn update(&mut self) -> bool {
        if self.lock_gl().is_err() {
            return false;
        }
        self.super_update_count += 1;
        self.unlock_gl();
        true
    }

    /// Mirrors `-[VLCOpenGLVideoView renewGState]`.
    pub fn renew_g_state(&mut self) {
        self.screen_updates_disabled_until_flush = true;
    }

    /// Mirrors `-[VLCOpenGLVideoView isOpaque]`.
    pub const fn is_opaque(&self) -> bool {
        true
    }

    /// Mirrors `-[VLCOpenGLVideoView acceptsFirstResponder]`.
    pub const fn accepts_first_responder(&self) -> bool {
        true
    }

    /// Mirrors `-[VLCOpenGLVideoView mouseDownCanMoveWindow]`.
    pub const fn mouse_down_can_move_window(&self) -> bool {
        true
    }
}

/// Pure-Rust representation of `struct gl_sys`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GlSys {
    pub locked_ctx: Option<u64>,
    pub proc_symbols: HashMap<String, usize>,
}

impl GlSys {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `OurGetProcAddress(vlc_gl_t *, const char *name)`.
    pub fn get_proc_address(&self, name: &str) -> Option<usize> {
        self.proc_symbols.get(name).copied()
    }

    /// Registers a GL symbol address for `get_proc_address` lookups.
    pub fn register_proc_address(&mut self, name: impl Into<String>, addr: usize) {
        self.proc_symbols.insert(name.into(), addr);
    }
}

/// OpenGL context abstraction (`vlc_gl_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGl {
    pub api_type: u32,
    pub sys: GlSys,
}

impl VlcGl {
    pub fn new() -> Self {
        Self {
            api_type: VLC_OPENGL_API_TYPE,
            sys: GlSys::new(),
        }
    }

    /// Mirrors `OpenglLock(vlc_gl_t *)` / `vlc_gl_MakeCurrent`.
    pub fn make_current(&mut self, view: &mut VlcOpenGlVideoView) -> VlcResult<()> {
        if self.sys.locked_ctx.is_some() {
            return Err(VlcError::Generic(
                "CGL context is already locked by this vlc_gl_t".into(),
            ));
        }
        match view.context.lock_and_make_current() {
            Ok(ctx_id) => {
                self.sys.locked_ctx = Some(ctx_id);
                Ok(())
            }
            Err(err) => Err(VlcError::Generic(format!("CGLLockContext failed: {err:?}"))),
        }
    }

    /// Mirrors `OpenglUnlock(vlc_gl_t *)` / `vlc_gl_ReleaseCurrent`.
    pub fn release_current(&mut self, view: &mut VlcOpenGlVideoView) -> VlcResult<()> {
        if self.sys.locked_ctx.is_none() {
            return Err(VlcError::Generic("no CGL context is currently locked".into()));
        }
        let err = view.context.unlock();
        self.sys.locked_ctx = None;
        if err == CglError::NoError {
            Ok(())
        } else {
            Err(VlcError::Generic(format!("CGLUnlockContext failed: {err:?}")))
        }
    }

    /// Mirrors `OpenglSwap(vlc_gl_t *)` / `vlc_gl_Swap`.
    pub fn swap(&mut self, view: &mut VlcOpenGlVideoView) {
        view.context.flush_buffer();
    }
}

impl Default for VlcGl {
    fn default() -> Self {
        Self::new()
    }
}

/// Abstract OpenGL video renderer (`vout_display_opengl_t`).
pub trait OpenglRenderer: Send {
    fn subpicture_chromas(&self) -> &[VlcFourcc];
    fn prepare(&mut self, pic: &Picture, subpicture: Option<&RenderSubpicture>) -> VlcResult<()>;
    fn display(&mut self) -> VlcResult<()>;
    fn set_viewpoint(&mut self, vp: &VlcViewpoint) -> VlcResult<()>;
    fn set_viewport(&mut self, x: i32, y: i32, width: u32, height: u32);
    fn set_output_size(&mut self, width: u32, height: u32);
    fn gl_clear(&mut self, mask: u32);
}

/// Concrete in-process OpenGL renderer tracking every call issued by `macosx.m`.
#[derive(Debug, Clone, PartialEq)]
pub struct MacOsxGlRenderer {
    pub chromas: Vec<VlcFourcc>,
    pub viewpoint: VlcViewpoint,
    pub viewport: VoutDisplayPlace,
    pub output_size: VoutDisplaySize,
    pub prepared_frames: u64,
    pub displayed_frames: u64,
    pub clear_calls: u64,
    pub last_clear_mask: u32,
    pub last_prepared_pts: VlcTick,
}

impl Default for MacOsxGlRenderer {
    fn default() -> Self {
        Self {
            chromas: vec![
                VlcFourcc::from_bytes(*b"RGBA"),
                VlcFourcc::from_bytes(*b"BGRA"),
            ],
            viewpoint: VlcViewpoint::default(),
            viewport: VoutDisplayPlace::default(),
            output_size: VoutDisplaySize::default(),
            prepared_frames: 0,
            displayed_frames: 0,
            clear_calls: 0,
            last_clear_mask: 0,
            last_prepared_pts: VLC_TICK_INVALID,
        }
    }
}

impl OpenglRenderer for MacOsxGlRenderer {
    fn subpicture_chromas(&self) -> &[VlcFourcc] {
        &self.chromas
    }

    fn prepare(&mut self, pic: &Picture, _subpicture: Option<&RenderSubpicture>) -> VlcResult<()> {
        self.prepared_frames += 1;
        self.last_prepared_pts = pic.date;
        Ok(())
    }

    fn display(&mut self) -> VlcResult<()> {
        self.displayed_frames += 1;
        Ok(())
    }

    fn set_viewpoint(&mut self, vp: &VlcViewpoint) -> VlcResult<()> {
        self.viewpoint = *vp;
        Ok(())
    }

    fn set_viewport(&mut self, x: i32, y: i32, width: u32, height: u32) {
        self.viewport = VoutDisplayPlace {
            x,
            y,
            width,
            height,
        };
    }

    fn set_output_size(&mut self, width: u32, height: u32) {
        self.output_size = VoutDisplaySize { width, height };
    }

    fn gl_clear(&mut self, mask: u32) {
        self.clear_calls += 1;
        self.last_clear_mask = mask;
    }
}

/// Computes `vout_display_PlacePicture` before macOS OpenGL Y-inversion.
pub fn place_picture(source: &VideoFormat, cfg: &VoutDisplayCfg) -> VoutDisplayPlace {
    if cfg.display.width == 0 || cfg.display.height == 0 {
        return VoutDisplayPlace::default();
    }

    let vis_w = if source.visible_width > 0 {
        source.visible_width
    } else {
        source.width
    };
    let vis_h = if source.visible_height > 0 {
        source.visible_height
    } else {
        source.height
    };

    if vis_w == 0 || vis_h == 0 {
        return VoutDisplayPlace::default();
    }

    let src_sar_num = u64::from(source.sar.num.max(1));
    let src_sar_den = u64::from(source.sar.den.max(1));
    let dst_sar_num = u64::from(cfg.sar.num.max(1));
    let dst_sar_den = u64::from(cfg.sar.den.max(1));

    let (width, height) = if cfg.is_display_filled {
        let num = u128::from(cfg.display.height)
            * u128::from(vis_w)
            * u128::from(src_sar_num)
            * u128::from(dst_sar_den);
        let den = u128::from(vis_h) * u128::from(src_sar_den) * u128::from(dst_sar_num);
        let scaled_w = (num / den) as u64;

        if scaled_w <= u64::from(cfg.display.width) {
            (scaled_w as u32, cfg.display.height)
        } else {
            let h_num = u128::from(cfg.display.width)
                * u128::from(vis_h)
                * u128::from(src_sar_den)
                * u128::from(dst_sar_num);
            let h_den = u128::from(vis_w) * u128::from(src_sar_num) * u128::from(dst_sar_den);
            let scaled_h = (h_num / h_den) as u64;
            (cfg.display.width, scaled_h.min(u64::from(cfg.display.height)) as u32)
        }
    } else {
        let raw_w = (u128::from(vis_w) * u128::from(src_sar_num) * u128::from(dst_sar_den))
            / (u128::from(src_sar_den) * u128::from(dst_sar_num));
        (raw_w.min(u128::from(u32::MAX)) as u32, vis_h)
    };

    let dx = cfg.display.width as i64 - width as i64;
    let dy = cfg.display.height as i64 - height as i64;

    let x = if cfg.align.horizontal < 0 {
        0
    } else if cfg.align.horizontal > 0 {
        dx
    } else {
        dx / 2
    };

    let y = if cfg.align.vertical < 0 {
        0
    } else if cfg.align.vertical > 0 {
        dy
    } else {
        dy / 2
    };

    VoutDisplayPlace {
        x: x.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        y: y.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        width,
        height,
    }
}

/// Core state corresponding to `vout_display_sys_t`.
pub struct VoutDisplaySys<R: OpenglRenderer = MacOsxGlRenderer> {
    pub gl_view: VlcOpenGlVideoView,
    pub container: DrawableContainer,
    pub gl: VlcGl,
    pub vgl: Option<R>,
    pub has_first_frame: bool,
    pub cfg: VoutDisplayCfg,
    pub place: VoutDisplayPlace,
}

/// Options supplied to `MacOsxVoutDisplay::open`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacOsxOpenEnvironment {
    /// Result of `CGDisplayUsesOpenGLAcceleration(kCGDirectMainDisplay)`.
    pub display_uses_opengl_acceleration: bool,
    /// View identifier assigned to `VLCOpenGLVideoView`.
    pub view_id: u64,
    /// Optional custom pixel format attributes (defaults to `DEFAULT_PIXEL_FORMAT_ATTRIBS`).
    pub pixel_format: Option<Vec<NsOpenGlPixelFormatAttribute>>,
}

impl Default for MacOsxOpenEnvironment {
    fn default() -> Self {
        Self {
            display_uses_opengl_acceleration: true,
            view_id: 1,
            pixel_format: None,
        }
    }
}

/// Complete pure-Rust port of the `macosx.m` OpenGL `vout_display_t` lifecycle.
pub struct MacOsxVoutDisplay<R: OpenglRenderer = MacOsxGlRenderer> {
    pub source: VideoFormat,
    pub info: VoutDisplayInfo,
    pub drawable_var_present: bool,
    pub hardware_accelerated_warning: bool,
    pub closed: bool,
    sync_lock: Arc<Mutex<()>>,
    pub sys: Option<VoutDisplaySys<R>>,
}

impl<R: OpenglRenderer> MacOsxVoutDisplay<R> {
    /// Mirrors `Open(vout_display_t *, video_format_t *, vlc_video_context *)`.
    pub fn open<F>(
        source: VideoFormat,
        cfg: VoutDisplayCfg,
        _context: Option<&VlcVideoContext>,
        mut container: DrawableContainer,
        env: MacOsxOpenEnvironment,
        create_renderer: F,
    ) -> VlcResult<Self>
    where
        F: FnOnce(&VideoFormat, &VlcViewpoint) -> VlcResult<R>,
    {
        if cfg.window.window_type != VlcWindowType::NsObject {
            return Err(VlcError::Generic(
                "Mac OS X OpenGL display requires VLC_WINDOW_TYPE_NSOBJECT".into(),
            ));
        }

        if matches!(cfg.window.handle, VlcWindowHandle::None) {
            return Err(VlcError::InvalidArg("drawable-nsobject handle is nil".into()));
        }

        let hardware_accelerated_warning = !env.display_uses_opengl_acceleration;

        let attribs = env
            .pixel_format
            .unwrap_or_else(|| DEFAULT_PIXEL_FORMAT_ATTRIBS.to_vec());
        let mut gl_view = VlcOpenGlVideoView::init(env.view_id, attribs).ok_or_else(|| {
            VlcError::Generic("Initialization of OpenGL view failed".into())
        })?;
        gl_view.set_vout_display(true);

        if let Err(err) = container.attach_view(&mut gl_view) {
            gl_view.set_vout_display(false);
            return Err(err);
        }

        let mut gl = VlcGl::new();
        if let Err(err) = gl.make_current(&mut gl_view) {
            container.detach_view(gl_view.view_id);
            gl_view.set_vout_display(false);
            return Err(err);
        }

        let renderer = match create_renderer(&source, &cfg.viewpoint) {
            Ok(r) => r,
            Err(err) => {
                let _ = gl.release_current(&mut gl_view);
                container.detach_view(gl_view.view_id);
                gl_view.set_vout_display(false);
                return Err(err);
            }
        };
        let _ = gl.release_current(&mut gl_view);

        let info = VoutDisplayInfo {
            subpicture_chromas: renderer.subpicture_chromas().to_vec(),
        };

        let mut display = Self {
            source,
            info,
            drawable_var_present: true,
            hardware_accelerated_warning,
            closed: false,
            sync_lock: Arc::new(Mutex::new(())),
            sys: Some(VoutDisplaySys {
                gl_view,
                container,
                gl,
                vgl: Some(renderer),
                has_first_frame: false,
                cfg: cfg.clone(),
                place: VoutDisplayPlace::default(),
            }),
        };
        display.update_place(&cfg);
        Ok(display)
    }

    /// Mirrors `Close(vout_display_t *)`.
    pub fn close(&mut self) -> VlcResult<()> {
        if self.closed {
            return Ok(());
        }
        let Some(mut sys) = self.sys.take() else {
            self.closed = true;
            return Ok(());
        };

        sys.gl_view.set_vout_display(false);
        self.drawable_var_present = false;

        if let Some(vgl) = sys.vgl.take() {
            if sys.gl.make_current(&mut sys.gl_view).is_ok() {
                drop(vgl);
                let _ = sys.gl.release_current(&mut sys.gl_view);
            }
        }

        if sys.gl.sys.locked_ctx.is_some() {
            return Err(VlcError::Generic(
                "gl_sys.locked_ctx must be NULL during Close()".into(),
            ));
        }

        sys.container.detach_view(sys.gl_view.view_id);
        sys.gl_view.dealloc();
        self.closed = true;
        Ok(())
    }

    /// Mirrors `PictureRender(vout_display_t *, picture_t *, const vlc_render_subpicture *, vlc_tick_t)`.
    pub fn picture_render(
        &mut self,
        pic: &Picture,
        subpicture: Option<&RenderSubpicture>,
        _date: VlcTick,
    ) -> VlcResult<()> {
        let sys = self
            .sys
            .as_mut()
            .ok_or_else(|| VlcError::Generic("display is closed".into()))?;
        let vgl = sys
            .vgl
            .as_mut()
            .ok_or_else(|| VlcError::Generic("OpenGL renderer not initialized".into()))?;

        if sys.gl.make_current(&mut sys.gl_view).is_ok() {
            let res = vgl.prepare(pic, subpicture);
            let _ = sys.gl.release_current(&mut sys.gl_view);
            res
        } else {
            Ok(())
        }
    }

    /// Mirrors `PictureDisplay(vout_display_t *, picture_t *)`.
    pub fn picture_display(&mut self, _pic: Option<&Picture>) -> VlcResult<()> {
        let _guard = self
            .sync_lock
            .lock()
            .map_err(|_| VlcError::Generic("display sync lock poisoned".into()))?;
        let sys = self
            .sys
            .as_mut()
            .ok_or_else(|| VlcError::Generic("display is closed".into()))?;

        sys.gl_view.set_vout_flushing(true);
        if sys.gl.make_current(&mut sys.gl_view).is_ok() {
            Self::render_inner(sys)?;
            let _ = sys.gl.release_current(&mut sys.gl_view);
        }
        sys.gl_view.clear_vout_flushing();
        sys.has_first_frame = true;
        Ok(())
    }

    /// Mirrors `SetViewpoint(vout_display_t *, const vlc_viewpoint_t *)`.
    pub fn set_viewpoint(&mut self, vp: &VlcViewpoint) -> VlcResult<()> {
        let sys = self
            .sys
            .as_mut()
            .ok_or_else(|| VlcError::Generic("display is closed".into()))?;
        let vgl = sys
            .vgl
            .as_mut()
            .ok_or_else(|| VlcError::Generic("OpenGL renderer not initialized".into()))?;
        vgl.set_viewpoint(vp)
    }

    /// Mirrors `PlacementChanged(vout_display_t *, const vout_display_place_t *)`.
    pub fn placement_changed(&mut self, new_cfg: &VoutDisplayCfg) -> VlcResult<()> {
        let _guard = self
            .sync_lock
            .lock()
            .map_err(|_| VlcError::Generic("display sync lock poisoned".into()))?;
        let Some(sys) = self.sys.as_mut() else {
            return Err(VlcError::Generic("display is closed".into()));
        };

        // Preserve current display dimensions owned by VLCOpenGLVideoView::reshape.
        let mut cfg = new_cfg.clone();
        cfg.display.width = sys.cfg.display.width;
        cfg.display.height = sys.cfg.display.height;
        sys.cfg = cfg.clone();
        Self::update_place_inner(&self.source, sys, &cfg);
        Ok(())
    }

    /// Mirrors `AspectChanged(vout_display_t *, const video_format_t *)`.
    pub fn aspect_changed(&mut self, new_source: &VideoFormat, new_cfg: &VoutDisplayCfg) -> VlcResult<()> {
        self.source = *new_source;
        self.placement_changed(new_cfg)
    }

    /// Mirrors `UpdatePlace(vout_display_t *, const vout_display_cfg_t *)`.
    pub fn update_place(&mut self, cfg: &VoutDisplayCfg) {
        if let Some(sys) = self.sys.as_mut() {
            Self::update_place_inner(&self.source, sys, cfg);
        }
    }

    fn update_place_inner(
        source: &VideoFormat,
        sys: &mut VoutDisplaySys<R>,
        cfg: &VoutDisplayCfg,
    ) {
        let mut place = place_picture(source, cfg);
        // Reverse vertical alignment because OpenGL textures/viewport are Y-inverted.
        let inverted_y = i64::from(cfg.display.height) - (i64::from(place.y) + i64::from(place.height));
        place.y = inverted_y.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
        sys.place = place;
    }

    /// Mirrors `-[VLCOpenGLVideoView render]`.
    pub fn view_render(&mut self) -> VlcResult<()> {
        let sys = self
            .sys
            .as_mut()
            .ok_or_else(|| VlcError::Generic("display is closed".into()))?;
        Self::render_inner(sys)
    }

    fn render_inner(sys: &mut VoutDisplaySys<R>) -> VlcResult<()> {
        let Some(vgl) = sys.vgl.as_mut() else {
            return Ok(());
        };

        if !sys.gl_view.vout_attached {
            vgl.gl_clear(GL_COLOR_BUFFER_BIT);
            return Ok(());
        }

        vgl.set_viewport(sys.place.x, sys.place.y, sys.place.width, sys.place.height);
        vgl.set_output_size(sys.cfg.display.width, sys.cfg.display.height);

        if sys.has_first_frame {
            vgl.display()?;
        } else {
            vgl.gl_clear(GL_COLOR_BUFFER_BIT);
        }
        sys.gl.swap(&mut sys.gl_view);
        Ok(())
    }

    /// Mirrors `-[VLCOpenGLVideoView reshape]`.
    pub fn view_reshape(&mut self, new_frame: NsRect, backing_scale_factor: f64) -> VlcResult<()> {
        let _guard = self
            .sync_lock
            .lock()
            .map_err(|_| VlcError::Generic("display sync lock poisoned".into()))?;
        let Some(sys) = self.sys.as_mut() else {
            return Ok(());
        };

        sys.gl_view.frame = new_frame;
        sys.gl_view.backing_scale_factor = backing_scale_factor;
        let backing = sys.gl_view.backing_bounds();

        if sys.gl_view.vout_attached {
            sys.cfg.display.width = backing.width.max(0.0).round() as u32;
            sys.cfg.display.height = backing.height.max(0.0).round() as u32;
            let cfg_snapshot = sys.cfg.clone();
            Self::update_place_inner(&self.source, sys, &cfg_snapshot);
        }
        sys.gl_view.super_reshape_count += 1;
        Ok(())
    }

    /// Mirrors `-[VLCOpenGLVideoView drawRect:]`.
    pub fn view_draw_rect(&mut self, _rect: NsRect) -> VlcResult<()> {
        let _guard = self
            .sync_lock
            .lock()
            .map_err(|_| VlcError::Generic("display sync lock poisoned".into()))?;
        let Some(sys) = self.sys.as_mut() else {
            return Ok(());
        };

        if sys.gl_view.lock_gl().is_err() {
            return Ok(());
        }
        let render_res = Self::render_inner(sys);
        sys.gl_view.context.flush_buffer();
        sys.gl_view.unlock_gl();
        render_res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Default)]
    struct TestEmbedder {
        events: Arc<Mutex<(Vec<u64>, Vec<u64>)>>,
    }

    impl VlcVideoViewEmbedding for TestEmbedder {
        fn add_vout_subview(&mut self, view_id: u64) {
            self.events.lock().unwrap().0.push(view_id);
        }

        fn remove_vout_subview(&mut self, view_id: u64) {
            self.events.lock().unwrap().1.push(view_id);
        }
    }

    #[test]
    fn open_requires_nsobject_and_valid_container() {
        let source = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 1920, 1080);
        let bad_window_cfg = VoutDisplayCfg::new(
            VlcWindow {
                window_type: VlcWindowType::Other(99),
                handle: VlcWindowHandle::NsObject(1),
            },
            1280,
            720,
        );
        let res = MacOsxVoutDisplay::open(
            source,
            bad_window_cfg,
            None,
            DrawableContainer::new_nsview(NsRect::new(0.0, 0.0, 1280.0, 720.0)),
            MacOsxOpenEnvironment::default(),
            |_, _| Ok(MacOsxGlRenderer::default()),
        );
        assert!(res.is_err());

        let valid_cfg = VoutDisplayCfg::new(VlcWindow::new_nsobject(42), 1280, 720);
        let bad_container = MacOsxVoutDisplay::open(
            source,
            valid_cfg,
            None,
            DrawableContainer::Invalid,
            MacOsxOpenEnvironment::default(),
            |_, _| Ok(MacOsxGlRenderer::default()),
        );
        assert!(bad_container.is_err());
    }

    #[test]
    fn update_place_inverts_y_and_preserves_aspect_ratio() {
        let source = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 1920, 1080);
        let cfg = VoutDisplayCfg::new(VlcWindow::new_nsobject(1), 1000, 1000);

        let mut display = MacOsxVoutDisplay::open(
            source,
            cfg.clone(),
            None,
            DrawableContainer::new_nsview(NsRect::new(0.0, 0.0, 1000.0, 1000.0)),
            MacOsxOpenEnvironment::default(),
            |_, _| Ok(MacOsxGlRenderer::default()),
        )
        .expect("open should succeed");

        let sys = display.sys.as_ref().unwrap();
        // 16:9 inside 1000x1000 -> 1000x562, centered top-down y = (1000 - 562)/2 = 219.
        // Inverted for OpenGL: 1000 - (219 + 562) = 219.
        assert_eq!(sys.place.width, 1000);
        assert_eq!(sys.place.height, 562);
        assert_eq!(sys.place.x, 0);
        assert_eq!(sys.place.y, 219);

        // Top-aligned video should map to top of screen in OpenGL coordinates (y = display_h - h).
        let mut top_cfg = cfg;
        top_cfg.align.vertical = -1;
        display.update_place(&top_cfg);
        let sys = display.sys.as_ref().unwrap();
        assert_eq!(sys.place.y, 1000 - 562);
    }

    #[test]
    fn hidpi_reshape_and_render_lifecycle() {
        let source = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), 1280, 720);
        let cfg = VoutDisplayCfg::new(VlcWindow::new_nsobject(7), 640, 360);
        let embedder = TestEmbedder::default();
        let events = embedder.events.clone();

        let mut display = MacOsxVoutDisplay::open(
            source,
            cfg,
            None,
            DrawableContainer::Embedding(Box::new(embedder)),
            MacOsxOpenEnvironment {
                display_uses_opengl_acceleration: false,
                view_id: 99,
                pixel_format: None,
            },
            |_, _| Ok(MacOsxGlRenderer::default()),
        )
        .expect("open should succeed even without HW acceleration flag");

        assert!(display.hardware_accelerated_warning);
        assert_eq!(events.lock().unwrap().0, vec![99]);

        // Reshape on a 2x Retina display: 800x600 points -> 1600x1200 backing pixels.
        display
            .view_reshape(NsRect::new(0.0, 0.0, 800.0, 600.0), 2.0)
            .expect("reshape succeeds");
        {
            let sys = display.sys.as_ref().unwrap();
            assert_eq!(sys.cfg.display.width, 1600);
            assert_eq!(sys.cfg.display.height, 1200);
            assert_eq!(sys.gl_view.context.swap_interval, 1);
            assert_eq!(sys.gl_view.autoresizing_mask, NS_VIEW_WIDTH_SIZABLE | NS_VIEW_HEIGHT_SIZABLE);
        }

        // Before first frame, drawRect clears color buffer instead of displaying stale texture.
        display
            .view_draw_rect(NsRect::new(0.0, 0.0, 800.0, 600.0))
            .expect("drawRect before first frame");
        {
            let vgl = display.sys.as_ref().unwrap().vgl.as_ref().unwrap();
            assert_eq!(vgl.clear_calls, 1);
            assert_eq!(vgl.last_clear_mask, GL_COLOR_BUFFER_BIT);
            assert_eq!(vgl.displayed_frames, 0);
        }

        // Prepare + display first frame, then verify drawRect displays texture.
        let pic = Picture::new(source, VlcFrame::new(vec![1, 2, 3, 4]), vlc_tick_from_ms(33));
        display
            .picture_render(&pic, None, pic.date)
            .expect("picture_render");
        display.picture_display(Some(&pic)).expect("picture_display");
        display
            .view_draw_rect(NsRect::new(0.0, 0.0, 800.0, 600.0))
            .expect("drawRect after first frame");

        {
            let sys = display.sys.as_ref().unwrap();
            assert!(sys.has_first_frame);
            assert!(!sys.gl_view.vout_flushing);
            assert!(sys.gl.sys.locked_ctx.is_none());
            let vgl = sys.vgl.as_ref().unwrap();
            assert_eq!(vgl.prepared_frames, 1);
            assert_eq!(vgl.displayed_frames, 1);
        }

        display.close().expect("close succeeds");
        assert!(display.closed);
        assert!(!display.drawable_var_present);
        assert_eq!(events.lock().unwrap().1, vec![99]);
    }

    #[test]
    fn pixel_format_and_gl_proc_address_behavior() {
        assert!(VlcOpenGlVideoView::init(1, Vec::new()).is_none());
        let mut view = VlcOpenGlVideoView::new_default(5).expect("default pixel format valid");
        assert!(view.wants_best_resolution_opengl_surface);
        assert!(view.wants_extended_dynamic_range_opengl_surface);
        assert!(view.is_opaque());
        assert!(view.accepts_first_responder());
        assert!(view.mouse_down_can_move_window());
        view.renew_g_state();
        assert!(view.screen_updates_disabled_until_flush);
        assert!(view.update());

        let mut gl = VlcGl::new();
        gl.sys.register_proc_address("glClear", 0x1234_5678);
        assert_eq!(gl.sys.get_proc_address("glClear"), Some(0x1234_5678));
        assert_eq!(gl.sys.get_proc_address("missing"), None);

        gl.make_current(&mut view).expect("lock succeeds");
        assert!(gl.make_current(&mut view).is_err());
        gl.release_current(&mut view).expect("unlock succeeds");
    }
}
