//! Pure-Rust port of `videolan/vlc` `modules/video_output/android/display.c`.
//!
//! Copyright (C) 2014 VLC authors and VideoLAN
//!
//! Authors: Thomas Guillem <thomas@gllm.fr>
//!          Felix Abecassis <felix.abecassis@gmail.com>
//!          Ming Hu <tewilove@gmail.com>
//!          Ludovic Fauvet <etix@l0cal.com>
//!          Sébastien Toque <xilasz@gmail.com>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).

use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Module metadata & codec/capability constants
// ---------------------------------------------------------------------------

pub const MODULE_DESCRIPTION: &str = "Android video output";
pub const MODULE_SHORTCUT: &str = "android-display";
pub const MODULE_OBSOLETE_OPTION: &str = "android-display-chroma";
pub const MODULE_DISPLAY_PRIORITY: i32 = 280;
pub const SUBPICTURE_WINDOW_SHORTCUT: &str = "android-subpicture";
pub const SUBPICTURE_WINDOW_PRIORITY: i32 = 0;

pub const VLC_CODEC_ANDROID_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"ANOP");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");

/// AWindowHandler capability: can set the Java-side video layout.
pub const AWH_CAPS_SET_VIDEO_LAYOUT: u32 = 0x1;
/// AWindowHandler capability: backed by an Android `SurfaceView`.
pub const AWH_CAPS_SURFACE_VIEW: u32 = 0x2;

// ---------------------------------------------------------------------------
// Android NDK ADataSpace & ASurfaceTransaction constants
// ---------------------------------------------------------------------------

pub const ADATASPACE_UNKNOWN: i32 = 0;

pub const ADATASPACE_STANDARD_UNSPECIFIED: i32 = 0;
pub const ADATASPACE_STANDARD_BT709: i32 = 1 << 16;
pub const ADATASPACE_STANDARD_BT601_625: i32 = 2 << 16;
pub const ADATASPACE_STANDARD_BT601_525: i32 = 4 << 16;
pub const ADATASPACE_STANDARD_BT2020: i32 = 6 << 16;
pub const ADATASPACE_STANDARD_DCI_P3: i32 = 10 << 16;

pub const ADATASPACE_TRANSFER_UNSPECIFIED: i32 = 0;
pub const ADATASPACE_TRANSFER_LINEAR: i32 = 1 << 22;
pub const ADATASPACE_TRANSFER_SRGB: i32 = 2 << 22;
pub const ADATASPACE_TRANSFER_SMPTE_170M: i32 = 3 << 22;
pub const ADATASPACE_TRANSFER_ST2084: i32 = 7 << 22;
pub const ADATASPACE_TRANSFER_HLG: i32 = 8 << 22;

pub const ADATASPACE_RANGE_UNSPECIFIED: i32 = 0;
pub const ADATASPACE_RANGE_FULL: i32 = 1 << 27;
pub const ADATASPACE_RANGE_LIMITED: i32 = 2 << 27;

pub const ASURFACE_TRANSACTION_VISIBILITY_HIDE: i8 = 0;
pub const ASURFACE_TRANSACTION_VISIBILITY_SHOW: i8 = 1;

pub const ASURFACE_TRANSACTION_TRANSPARENCY_TRANSPARENT: i8 = 0;
pub const ASURFACE_TRANSACTION_TRANSPARENCY_TRANSLUCENT: i8 = 1;
pub const ASURFACE_TRANSACTION_TRANSPARENCY_OPAQUE: i8 = 2;

/// Converts a `VlcTick` (microseconds, `CLOCK_FREQ = 1_000_000`) to nanoseconds
/// (`NS_FROM_VLC_TICK`).
pub const fn ns_from_vlc_tick(tick: VlcTick) -> i64 {
    tick.saturating_mul(1_000_000_000 / CLOCK_FREQ)
}

// ---------------------------------------------------------------------------
// Video format, colorimetry & placement types
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorPrimaries {
    #[default]
    Undefined,
    Bt709,
    Bt601_625,
    Bt601_525,
    Bt2020,
    DciP3,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransferFunc {
    #[default]
    Undefined,
    Linear,
    Srgb,
    Bt709,
    SmpteSt2084,
    Hlg,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorRange {
    #[default]
    Undefined,
    Full,
    Limited,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub primaries: ColorPrimaries,
    pub transfer: TransferFunc,
    pub color_range: ColorRange,
    pub projection_mode: ProjectionMode,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar: VlcRational::new(1, 1),
            primaries: ColorPrimaries::Undefined,
            transfer: TransferFunc::Undefined,
            color_range: ColorRange::Undefined,
            projection_mode: ProjectionMode::Rectangular,
        }
    }
}

/// Maps VLC `video_format_t` colorimetry fields (`primaries`, `transfer`,
/// `color_range`) into an Android `ADataSpace` bitmask.
pub fn video_format_to_adataspace(fmt: &VideoFormat) -> i32 {
    let standard = match fmt.primaries {
        ColorPrimaries::Bt709 => ADATASPACE_STANDARD_BT709,
        ColorPrimaries::Bt601_625 => ADATASPACE_STANDARD_BT601_625,
        ColorPrimaries::Bt601_525 => ADATASPACE_STANDARD_BT601_525,
        ColorPrimaries::Bt2020 => ADATASPACE_STANDARD_BT2020,
        ColorPrimaries::DciP3 => ADATASPACE_STANDARD_DCI_P3,
        ColorPrimaries::Undefined => ADATASPACE_STANDARD_UNSPECIFIED,
    };

    let transfer = match fmt.transfer {
        TransferFunc::Linear => ADATASPACE_TRANSFER_LINEAR,
        TransferFunc::Srgb => ADATASPACE_TRANSFER_SRGB,
        TransferFunc::Bt709 => ADATASPACE_TRANSFER_SMPTE_170M,
        TransferFunc::SmpteSt2084 => ADATASPACE_TRANSFER_ST2084,
        TransferFunc::Hlg => ADATASPACE_TRANSFER_HLG,
        TransferFunc::Undefined => ADATASPACE_TRANSFER_UNSPECIFIED,
    };

    let range = match fmt.color_range {
        ColorRange::Full => ADATASPACE_RANGE_FULL,
        ColorRange::Limited => ADATASPACE_RANGE_LIMITED,
        ColorRange::Undefined => ADATASPACE_RANGE_UNSPECIFIED,
    };

    standard | transfer | range
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl VoutDisplayPlace {
    /// Mirrors `vout_display_PlaceEquals`.
    pub fn place_equals(&self, other: &Self) -> bool {
        self.x == other.x
            && self.y == other.y
            && self.width == other.width
            && self.height == other.height
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ARect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DisplaySize {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AWindowId {
    Video,
    Subtitles,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    AndroidNative,
    Other,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcWindowConfig {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub android_id: Option<AWindowId>,
    pub enabled: bool,
    pub acked_size: Option<DisplaySize>,
}

impl VlcWindow {
    pub fn new(window_type: VlcWindowType) -> Self {
        Self {
            window_type,
            android_id: None,
            enabled: false,
            acked_size: None,
        }
    }

    /// Mirrors `subpicture_window_Open`.
    pub fn open_subpicture_window(_cfg: &VlcWindowConfig) -> VlcResult<Self> {
        Ok(Self {
            window_type: VlcWindowType::AndroidNative,
            android_id: Some(AWindowId::Subtitles),
            enabled: false,
            acked_size: None,
        })
    }

    /// Mirrors `subpicture_window_Resized`.
    pub fn ack_resized(&mut self, width: u32, height: u32) {
        self.acked_size = Some(DisplaySize { width, height });
    }
}

#[derive(Debug, Clone)]
pub struct VoutDisplayConfig {
    pub display: DisplaySize,
    pub window_type: VlcWindowType,
}

// ---------------------------------------------------------------------------
// Subpicture state & GL subpicture renderer abstraction
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubpictureRegionRendered {
    pub place: VoutDisplayPlace,
    pub id: u64,
}

#[derive(Debug, Clone, Default)]
pub struct RenderSubpicture {
    pub i_order: i64,
    pub regions: Vec<SubpictureRegionRendered>,
}

pub trait GlSubRendererOps {
    fn set_output_size(&mut self, width: u32, height: u32);
    fn resize_gl(&mut self, width: u32, height: u32);
    fn make_current(&mut self) -> VlcResult<()>;
    fn release_current(&mut self);
    fn clear_color_and_buffer(&mut self, r: f32, g: f32, b: f32, a: f32);
    fn viewport(&mut self, x: i32, y: i32, width: u32, height: u32);
    fn prepare(&mut self, subpicture: &RenderSubpicture) -> VlcResult<()>;
    fn draw(&mut self) -> VlcResult<()>;
    fn flush(&mut self);
    fn swap(&mut self);
}

#[derive(Debug, Default)]
pub struct SubpictureState {
    pub window: Option<VlcWindow>,
    pub place_changed: bool,
    pub is_dirty: bool,
    pub clear: bool,
    pub last_order: i64,
    pub regions: Vec<VoutDisplayPlace>,
    pub subpicture_chromas: Vec<VlcFourcc>,
}

impl SubpictureState {
    pub fn new() -> Self {
        Self {
            window: None,
            place_changed: false,
            is_dirty: false,
            clear: false,
            last_order: -1,
            regions: Vec::new(),
            subpicture_chromas: Vec::new(),
        }
    }

    /// Mirrors `subpicture_SetDisplaySize`.
    pub fn set_display_size(
        &mut self,
        gl: &mut dyn GlSubRendererOps,
        width: u32,
        height: u32,
    ) {
        gl.set_output_size(width, height);
        gl.resize_gl(width, height);
        self.place_changed = true;
    }

    /// Mirrors `subpicture_PlacementChanged`.
    pub fn placement_changed(&mut self, _place: &VoutDisplayPlace) -> VlcResult<()> {
        self.place_changed = true;
        Ok(())
    }

    /// Mirrors `subpicture_Control`.
    pub fn control(&self, _query: i32) -> VlcResult<()> {
        Err(VlcError::Generic("unsupported subpicture control query".into()))
    }

    /// Mirrors `subpicture_NeedDraw`.
    pub fn need_draw(&mut self, subpicture: Option<&RenderSubpicture>) -> bool {
        let Some(sp) = subpicture else {
            if !self.clear {
                return false;
            }
            self.clear = false;
            self.last_order = -1;
            self.regions.clear();
            // Need to draw one last time in order to clear the current subpicture.
            return true;
        };

        self.clear = true;

        let count = sp.regions.len();
        // If the window/surface size changed, we MUST redraw while still recording
        // the latest subpicture order and regions.
        let mut needs_update = self.place_changed;

        if sp.i_order != self.last_order {
            self.last_order = sp.i_order;
            needs_update = true;
        } else if count != self.regions.len() {
            needs_update = true;
        } else {
            for (cmp, r) in self.regions.iter().zip(sp.regions.iter()) {
                if !cmp.place_equals(&r.place) {
                    needs_update = true;
                    break;
                }
            }
        }

        if !needs_update {
            return false;
        }

        self.regions.clear();
        self.regions.reserve(count);
        for r in &sp.regions {
            self.regions.push(r.place);
        }
        true
    }

    /// Mirrors `subpicture_Prepare`.
    pub fn prepare(
        &mut self,
        gl: &mut dyn GlSubRendererOps,
        display_size: DisplaySize,
        subpicture: Option<&RenderSubpicture>,
    ) {
        if !self.need_draw(subpicture) {
            self.is_dirty = false;
            return;
        }

        if gl.make_current().is_err() {
            return;
        }

        gl.clear_color_and_buffer(0.0, 0.0, 0.0, 0.0);

        let prepared = match subpicture {
            Some(sp) => gl.prepare(sp),
            None => Ok(()),
        };
        if prepared.is_ok() {
            gl.flush();
            if self.place_changed {
                gl.viewport(0, 0, display_size.width, display_size.height);
                self.place_changed = false;
            }
            if gl.draw().is_ok() {
                gl.flush();
                self.is_dirty = true;
            }
        }

        gl.release_current();
    }

    /// Mirrors `subpicture_Display`.
    pub fn display(&self, gl: &mut dyn GlSubRendererOps) {
        if self.is_dirty {
            gl.swap();
        }
    }

    /// Mirrors `subpicture_OpenDisplay`.
    pub fn open_display(
        &mut self,
        gl: &mut dyn GlSubRendererOps,
        source: &VideoFormat,
        display_size: DisplaySize,
    ) -> VlcResult<()> {
        self.is_dirty = false;
        self.clear = false;
        self.last_order = -1;
        self.regions.clear();

        let win_cfg = VlcWindowConfig {
            is_fullscreen: true,
            is_decorated: false,
            width: source.width,
            height: source.height,
        };
        let mut window = VlcWindow::open_subpicture_window(&win_cfg)?;
        window.enabled = true;

        self.place_changed = true;
        gl.resize_gl(display_size.width, display_size.height);
        gl.make_current()?;
        gl.set_output_size(display_size.width, display_size.height);
        gl.release_current();

        self.window = Some(window);
        self.subpicture_chromas = vec![VLC_CODEC_RGBA];
        Ok(())
    }

    /// Mirrors `subpicture_CloseDisplay`.
    pub fn close_display(&mut self, gl: &mut dyn GlSubRendererOps) {
        if gl.make_current().is_ok() {
            gl.clear_color_and_buffer(0.0, 0.0, 0.0, 0.0);
            gl.swap();
            gl.release_current();
        }
        if let Some(wnd) = self.window.as_mut() {
            wnd.enabled = false;
        }
        self.window = None;
        self.regions.clear();
        self.subpicture_chromas.clear();
    }
}

// ---------------------------------------------------------------------------
// Picture context, AImageReader & ASurfaceControl abstractions
// ---------------------------------------------------------------------------

/// Mirrors `struct android_picture_ctx` and its fence/ref-count helpers.
#[derive(Debug)]
pub struct AndroidPictureCtx {
    pub image_id: u64,
    pub buffer_id: u64,
    pub fence_fd: Option<i32>,
    pub read_fence_fd: AtomicI32,
    pub ref_count: AtomicUsize,
    pub surface_control_id: Option<u64>,
}

impl AndroidPictureCtx {
    pub fn new(image_id: u64, buffer_id: u64, fence_fd: Option<i32>) -> Self {
        Self {
            image_id,
            buffer_id,
            fence_fd,
            read_fence_fd: AtomicI32::new(-1),
            ref_count: AtomicUsize::new(1),
            surface_control_id: None,
        }
    }

    pub fn hold(self: &Arc<Self>) -> Arc<Self> {
        self.ref_count.fetch_add(1, Ordering::Relaxed);
        Arc::clone(self)
    }

    pub fn release(&self) -> usize {
        self.ref_count.fetch_sub(1, Ordering::AcqRel).saturating_sub(1)
    }

    /// Mirrors `android_picture_ctx_get_fence_fd`.
    pub fn get_fence_fd(&self) -> i32 {
        self.fence_fd.unwrap_or(-1)
    }

    /// Mirrors `android_picture_ctx_set_read_fence` using a fence-merge helper.
    pub fn set_read_fence<F>(&self, fd: i32, sync_merge: F)
    where
        F: FnOnce(i32, i32) -> i32,
    {
        if fd < 0 {
            return;
        }
        let prev = self.read_fence_fd.load(Ordering::Acquire);
        if prev < 0 {
            self.read_fence_fd.store(fd, Ordering::Release);
        } else {
            let merged = sync_merge(prev, fd);
            self.read_fence_fd.store(merged, Ordering::Release);
        }
    }
}

/// Recorded state of a single `ASurfaceTransaction` for deterministic
/// inspection and execution.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SurfaceTransactionOp {
    pub surface_control_id: u64,
    pub visibility: Option<i8>,
    pub transparency: Option<i8>,
    pub dataspace: Option<i32>,
    pub crop: Option<ARect>,
    pub position: Option<(i32, i32)>,
    pub scale: Option<(f32, f32)>,
    pub buffer_id: Option<u64>,
    pub acquire_fence_fd: Option<i32>,
    pub desired_present_time_ns: Option<i64>,
    pub has_on_complete: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceControlHandle {
    pub id: u64,
    pub debug_name: String,
}

pub trait AndroidSurfaceBackend {
    fn get_capabilities(&self) -> u32;
    fn has_native_window(&self, id: AWindowId) -> bool;
    fn release_native_window(&mut self, id: AWindowId);
    fn set_video_layout(
        &mut self,
        display_width: i32,
        display_height: i32,
        place: &VoutDisplayPlace,
    ) -> VlcResult<()>;

    fn get_hardware_buffer(&self, apctx: &AndroidPictureCtx) -> VlcResult<u64>;
    fn create_surface_control(&mut self, debug_name: &str) -> VlcResult<SurfaceControlHandle>;
    fn release_surface_control(&mut self, sc_id: u64);
    fn apply_transaction(
        &mut self,
        txn: SurfaceTransactionOp,
        previous_picture: Option<Arc<AndroidPictureCtx>>,
    ) -> VlcResult<()>;

    fn render_picture(&mut self, apctx: &AndroidPictureCtx) -> bool;
    fn render_picture_ts(&mut self, apctx: &AndroidPictureCtx, ts: VlcTick) -> bool;
}

/// Context capability flags mirroring `android_video_context_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AndroidVideoContext {
    pub has_texture: bool,
    pub has_air: bool,
    pub supports_render_ts: bool,
}

/// Mirrors `ASC_OnComplete`: extracts the previous release fence from
/// transaction stats, updates the previous picture's read fence, and releases
/// the picture reference.
pub fn asc_on_complete(
    previous_picture: &Arc<AndroidPictureCtx>,
    previous_release_fence_fd: i32,
) -> usize {
    if previous_release_fence_fd >= 0 {
        previous_picture.set_read_fence(previous_release_fence_fd, |a, b| a.max(b));
    }
    previous_picture.release()
}

// ---------------------------------------------------------------------------
// AndroidDisplay (mirrors `struct sys` and `vlc_display_operations`)
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DisplayMode {
    /// Uses `ASurfaceControl` + `AImageReader` (`PrepareWithASC` / `DisplayWithASC`).
    SurfaceControl,
    /// Uses `android_video_context_t::render` / `render_ts` (`Prepare` / `Display`).
    Legacy,
}

pub struct AndroidDisplay {
    pub can_set_video_layout: bool,
    pub avctx: AndroidVideoContext,
    pub mode: DisplayMode,
    pub sub: SubpictureState,
    pub asc_sc: Option<SurfaceControlHandle>,
    pub previous_picture: Option<Arc<AndroidPictureCtx>>,
    pub cfg: VoutDisplayConfig,
    pub source: VideoFormat,
    pub place: VoutDisplayPlace,
    pub subpicture_chromas: Vec<VlcFourcc>,
}

impl AndroidDisplay {
    /// Mirrors `Open(vout_display_t *vd, video_format_t *fmtp, vlc_video_context *context)`.
    pub fn open(
        cfg: VoutDisplayConfig,
        source: VideoFormat,
        place: VoutDisplayPlace,
        force: bool,
        avctx: Option<AndroidVideoContext>,
        backend: &mut dyn AndroidSurfaceBackend,
        gl_sub: Option<&mut dyn GlSubRendererOps>,
    ) -> VlcResult<Self> {
        if cfg.window_type != VlcWindowType::AndroidNative
            || source.chroma != VLC_CODEC_ANDROID_OPAQUE
        {
            return Err(VlcError::Generic(
                "unsupported window type or chroma for android display".into(),
            ));
        }

        let Some(avctx) = avctx else {
            return Err(VlcError::Generic("missing android video context".into()));
        };

        let can_set_video_layout = (backend.get_capabilities() & AWH_CAPS_SET_VIDEO_LAYOUT) != 0;
        if !force
            && (source.projection_mode != ProjectionMode::Rectangular || !can_set_video_layout)
        {
            // Let the gles2 vout handle projection or unsupported layout.
            return Err(VlcError::Generic(
                "projection or missing video layout capability".into(),
            ));
        }

        if avctx.has_texture {
            // Video context configured for OpenGL.
            return Err(VlcError::Generic(
                "video context configured for opengl texture".into(),
            ));
        }

        let mut display = Self {
            can_set_video_layout,
            avctx,
            mode: DisplayMode::Legacy,
            sub: SubpictureState::new(),
            asc_sc: None,
            previous_picture: None,
            cfg,
            source,
            place,
            subpicture_chromas: Vec::new(),
        };

        if display.avctx.has_air {
            display.create_surface_control(backend)?;
            display.mode = DisplayMode::SurfaceControl;
        }

        if backend.has_native_window(AWindowId::Subtitles) {
            if let Some(gl) = gl_sub {
                if let Err(err) = display
                    .sub
                    .open_display(gl, &display.source, display.cfg.display)
                {
                    if !force {
                        display.cleanup_asc(backend);
                        return Err(err);
                    }
                } else {
                    display.subpicture_chromas = display.sub.subpicture_chromas.clone();
                }
            } else if !force {
                display.cleanup_asc(backend);
                return Err(VlcError::Generic(
                    "cannot blend subtitle with an opaque surface, trying next vout".into(),
                ));
            }
        } else {
            display.sub.window = None;
        }

        if display.asc_sc.is_some() {
            display.update_asc_geometry(backend)?;
        } else {
            display.set_video_layout(backend)?;
        }

        Ok(display)
    }

    /// Mirrors `CreateSurfaceControl`.
    fn create_surface_control(&mut self, backend: &mut dyn AndroidSurfaceBackend) -> VlcResult<()> {
        if !backend.has_native_window(AWindowId::Video) {
            return Err(VlcError::Generic("missing AWindow_Video native window".into()));
        }

        let sc = backend.create_surface_control("vlc_video_control")?;
        let dataspace = video_format_to_adataspace(&self.source);
        let txn = SurfaceTransactionOp {
            surface_control_id: sc.id,
            visibility: Some(ASURFACE_TRANSACTION_VISIBILITY_SHOW),
            transparency: Some(ASURFACE_TRANSACTION_TRANSPARENCY_OPAQUE),
            dataspace: if dataspace != ADATASPACE_UNKNOWN {
                Some(dataspace)
            } else {
                None
            },
            ..Default::default()
        };

        if let Err(err) = backend.apply_transaction(txn, None) {
            backend.release_surface_control(sc.id);
            return Err(err);
        }

        self.asc_sc = Some(sc);
        self.previous_picture = None;
        Ok(())
    }

    fn cleanup_asc(&mut self, backend: &mut dyn AndroidSurfaceBackend) {
        if let Some(prev) = self.previous_picture.take() {
            prev.release();
        }
        if let Some(sc) = self.asc_sc.take() {
            backend.release_surface_control(sc.id);
            backend.release_native_window(AWindowId::Video);
        }
    }

    /// Mirrors `SetVideoLayout`.
    pub fn set_video_layout(&self, backend: &mut dyn AndroidSurfaceBackend) -> VlcResult<()> {
        if !self.can_set_video_layout {
            return Ok(());
        }
        backend.set_video_layout(
            self.cfg.display.width as i32,
            self.cfg.display.height as i32,
            &self.place,
        )
    }

    /// Mirrors `UpdateASCGeometry`.
    pub fn update_asc_geometry(&self, backend: &mut dyn AndroidSurfaceBackend) -> VlcResult<()> {
        let sc = self
            .asc_sc
            .as_ref()
            .ok_or_else(|| VlcError::Generic("ASurfaceControl not initialized".into()))?;

        let crop = ARect {
            left: self.source.x_offset as i32,
            top: self.source.y_offset as i32,
            right: (self.source.x_offset + self.source.visible_width) as i32,
            bottom: (self.source.y_offset + self.source.visible_height) as i32,
        };

        let x_scale = if self.source.visible_width > 0 {
            self.place.width as f32 / self.source.visible_width as f32
        } else {
            1.0
        };
        let y_scale = if self.source.visible_height > 0 {
            self.place.height as f32 / self.source.visible_height as f32
        } else {
            1.0
        };

        let txn = SurfaceTransactionOp {
            surface_control_id: sc.id,
            crop: Some(crop),
            position: Some((self.place.x, self.place.y)),
            scale: Some((x_scale, y_scale)),
            ..Default::default()
        };
        backend.apply_transaction(txn, None)
    }

    /// Mirrors `Prepare` / `PrepareWithASC`.
    pub fn prepare(
        &mut self,
        pic: &Arc<AndroidPictureCtx>,
        subpicture: Option<&RenderSubpicture>,
        date: VlcTick,
        backend: &mut dyn AndroidSurfaceBackend,
        gl_sub: Option<&mut dyn GlSubRendererOps>,
    ) -> VlcResult<()> {
        match self.mode {
            DisplayMode::SurfaceControl => {
                let sc_id = self
                    .asc_sc
                    .as_ref()
                    .ok_or_else(|| VlcError::Generic("missing ASurfaceControl".into()))?
                    .id;
                let buffer_id = backend.get_hardware_buffer(pic)?;
                let prev = self.previous_picture.take();
                let fence_fd = pic.get_fence_fd();

                let txn = SurfaceTransactionOp {
                    surface_control_id: sc_id,
                    buffer_id: Some(buffer_id),
                    acquire_fence_fd: Some(fence_fd),
                    desired_present_time_ns: Some(ns_from_vlc_tick(date)),
                    has_on_complete: prev.is_some(),
                    ..Default::default()
                };
                backend.apply_transaction(txn, prev)?;
                self.previous_picture = Some(pic.hold());
            }
            DisplayMode::Legacy => {
                if self.avctx.supports_render_ts {
                    backend.render_picture_ts(pic, date);
                }
            }
        }

        if self.sub.window.is_some() {
            if let Some(gl) = gl_sub {
                self.sub.prepare(gl, self.cfg.display, subpicture);
            }
        }
        Ok(())
    }

    /// Mirrors `Display` / `DisplayWithASC`.
    pub fn display(
        &mut self,
        pic: &AndroidPictureCtx,
        backend: &mut dyn AndroidSurfaceBackend,
        gl_sub: Option<&mut dyn GlSubRendererOps>,
    ) {
        if self.mode == DisplayMode::Legacy {
            backend.render_picture(pic);
        }
        if self.sub.window.is_some() {
            if let Some(gl) = gl_sub {
                self.sub.display(gl);
            }
        }
    }

    /// Mirrors `SetDisplaySize`.
    pub fn set_display_size(
        &mut self,
        width: u32,
        height: u32,
        backend: &mut dyn AndroidSurfaceBackend,
        gl_sub: Option<&mut dyn GlSubRendererOps>,
    ) -> VlcResult<()> {
        self.cfg.display = DisplaySize { width, height };
        if self.sub.window.is_some() {
            if let Some(gl) = gl_sub {
                self.sub.set_display_size(gl, width, height);
            }
        }
        if self.asc_sc.is_some() {
            self.update_asc_geometry(backend)?;
        }
        Ok(())
    }

    /// Mirrors `PlacementChanged`.
    pub fn placement_changed(
        &mut self,
        place: VoutDisplayPlace,
        backend: &mut dyn AndroidSurfaceBackend,
    ) -> VlcResult<()> {
        self.place = place;
        if self.sub.window.is_some() {
            self.sub.placement_changed(&place)?;
        }
        if self.asc_sc.is_some() {
            self.update_asc_geometry(backend)
        } else {
            self.set_video_layout(backend)
        }
    }

    /// Mirrors `AspectChanged` (`set_source_aspect` / `set_source_crop`).
    pub fn aspect_changed(
        &mut self,
        source: VideoFormat,
        backend: &mut dyn AndroidSurfaceBackend,
    ) -> VlcResult<()> {
        self.source = source;
        if self.asc_sc.is_some() {
            self.update_asc_geometry(backend)
        } else {
            self.set_video_layout(backend)
        }
    }

    /// Mirrors `Close`.
    pub fn close(
        &mut self,
        backend: &mut dyn AndroidSurfaceBackend,
        gl_sub: Option<&mut dyn GlSubRendererOps>,
    ) {
        if self.can_set_video_layout {
            let _ = backend.set_video_layout(0, 0, &self.place);
        }
        self.cleanup_asc(backend);
        if self.sub.window.is_some() {
            if let Some(gl) = gl_sub {
                self.sub.close_display(gl);
            }
        }
    }
}

/// Thread-safe helper wrapper for inspecting transaction history in tests or
/// host integration layers.
#[derive(Debug, Default, Clone)]
pub struct RecordedSurfaceBackend {
    pub capabilities: u32,
    pub has_video_window: bool,
    pub has_subtitles_window: bool,
    pub layouts: Vec<(i32, i32, VoutDisplayPlace)>,
    pub transactions: Vec<SurfaceTransactionOp>,
    pub released_controls: Vec<u64>,
    pub released_windows: Vec<AWindowId>,
    pub rendered_frames: Vec<(u64, Option<VlcTick>)>,
    pub next_sc_id: u64,
    pub shared_log: Option<Arc<Mutex<Vec<String>>>>,
}

impl AndroidSurfaceBackend for RecordedSurfaceBackend {
    fn get_capabilities(&self) -> u32 {
        self.capabilities
    }

    fn has_native_window(&self, id: AWindowId) -> bool {
        match id {
            AWindowId::Video => self.has_video_window,
            AWindowId::Subtitles => self.has_subtitles_window,
        }
    }

    fn release_native_window(&mut self, id: AWindowId) {
        self.released_windows.push(id);
    }

    fn set_video_layout(
        &mut self,
        display_width: i32,
        display_height: i32,
        place: &VoutDisplayPlace,
    ) -> VlcResult<()> {
        self.layouts.push((display_width, display_height, *place));
        Ok(())
    }

    fn get_hardware_buffer(&self, apctx: &AndroidPictureCtx) -> VlcResult<u64> {
        Ok(apctx.buffer_id)
    }

    fn create_surface_control(&mut self, debug_name: &str) -> VlcResult<SurfaceControlHandle> {
        self.next_sc_id += 1;
        Ok(SurfaceControlHandle {
            id: self.next_sc_id,
            debug_name: debug_name.to_string(),
        })
    }

    fn release_surface_control(&mut self, sc_id: u64) {
        self.released_controls.push(sc_id);
    }

    fn apply_transaction(
        &mut self,
        txn: SurfaceTransactionOp,
        previous_picture: Option<Arc<AndroidPictureCtx>>,
    ) -> VlcResult<()> {
        if let Some(prev) = previous_picture {
            asc_on_complete(&prev, 7);
        }
        self.transactions.push(txn);
        Ok(())
    }

    fn render_picture(&mut self, apctx: &AndroidPictureCtx) -> bool {
        self.rendered_frames.push((apctx.image_id, None));
        true
    }

    fn render_picture_ts(&mut self, apctx: &AndroidPictureCtx, ts: VlcTick) -> bool {
        self.rendered_frames.push((apctx.image_id, Some(ts)));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockGlSub {
        output_size: (u32, u32),
        viewport: (i32, i32, u32, u32),
        clears: usize,
        draws: usize,
        swaps: usize,
    }

    impl GlSubRendererOps for MockGlSub {
        fn set_output_size(&mut self, width: u32, height: u32) {
            self.output_size = (width, height);
        }
        fn resize_gl(&mut self, _width: u32, _height: u32) {}
        fn make_current(&mut self) -> VlcResult<()> {
            Ok(())
        }
        fn release_current(&mut self) {}
        fn clear_color_and_buffer(&mut self, _r: f32, _g: f32, _b: f32, _a: f32) {
            self.clears += 1;
        }
        fn viewport(&mut self, x: i32, y: i32, width: u32, height: u32) {
            self.viewport = (x, y, width, height);
        }
        fn prepare(&mut self, _subpicture: &RenderSubpicture) -> VlcResult<()> {
            Ok(())
        }
        fn draw(&mut self) -> VlcResult<()> {
            self.draws += 1;
            Ok(())
        }
        fn flush(&mut self) {}
        fn swap(&mut self) {
            self.swaps += 1;
        }
    }

    #[test]
    fn adataspace_mapping_matches_ndk_bits() {
        let fmt = VideoFormat {
            primaries: ColorPrimaries::Bt2020,
            transfer: TransferFunc::SmpteSt2084,
            color_range: ColorRange::Limited,
            ..Default::default()
        };
        let ds = video_format_to_adataspace(&fmt);
        assert_eq!(
            ds,
            ADATASPACE_STANDARD_BT2020 | ADATASPACE_TRANSFER_ST2084 | ADATASPACE_RANGE_LIMITED
        );
        assert_eq!(video_format_to_adataspace(&VideoFormat::default()), ADATASPACE_UNKNOWN);
    }

    #[test]
    fn subpicture_dirty_and_clear_state_machine() {
        let mut sub = SubpictureState::new();
        let mut gl = MockGlSub::default();
        let fmt = VideoFormat {
            width: 1920,
            height: 1080,
            ..Default::default()
        };
        sub.open_display(
            &mut gl,
            &fmt,
            DisplaySize {
                width: 1920,
                height: 1080,
            },
        )
        .unwrap();

        // Initially no subpicture and clear == false -> no draw needed.
        sub.prepare(&mut gl, DisplaySize { width: 1920, height: 1080 }, None);
        assert!(!sub.is_dirty);

        // First subpicture draws and updates viewport because place_changed was true.
        let sp = RenderSubpicture {
            i_order: 1,
            regions: vec![SubpictureRegionRendered {
                place: VoutDisplayPlace {
                    x: 10,
                    y: 20,
                    width: 200,
                    height: 50,
                },
                id: 1,
            }],
        };
        sub.prepare(&mut gl, DisplaySize { width: 1920, height: 1080 }, Some(&sp));
        assert!(sub.is_dirty);
        assert!(!sub.place_changed);
        sub.display(&mut gl);
        assert_eq!(gl.draws, 1);
        assert_eq!(gl.swaps, 1);

        // Identical subpicture with same order & place -> skipped.
        sub.prepare(&mut gl, DisplaySize { width: 1920, height: 1080 }, Some(&sp));
        assert!(!sub.is_dirty);

        // Passing None clears once, then stays clean.
        sub.prepare(&mut gl, DisplaySize { width: 1920, height: 1080 }, None);
        assert!(sub.is_dirty);
        sub.prepare(&mut gl, DisplaySize { width: 1920, height: 1080 }, None);
        assert!(!sub.is_dirty);
    }

    #[test]
    fn open_prepare_display_close_with_asc_and_fences() {
        let mut backend = RecordedSurfaceBackend {
            capabilities: AWH_CAPS_SET_VIDEO_LAYOUT | AWH_CAPS_SURFACE_VIEW,
            has_video_window: true,
            has_subtitles_window: false,
            ..Default::default()
        };

        let cfg = VoutDisplayConfig {
            display: DisplaySize {
                width: 1920,
                height: 1080,
            },
            window_type: VlcWindowType::AndroidNative,
        };
        let source = VideoFormat {
            chroma: VLC_CODEC_ANDROID_OPAQUE,
            width: 1280,
            height: 720,
            x_offset: 0,
            y_offset: 0,
            visible_width: 1280,
            visible_height: 720,
            primaries: ColorPrimaries::Bt709,
            transfer: TransferFunc::Bt709,
            color_range: ColorRange::Limited,
            ..Default::default()
        };
        let place = VoutDisplayPlace {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let avctx = AndroidVideoContext {
            has_texture: false,
            has_air: true,
            supports_render_ts: false,
        };

        let mut disp = AndroidDisplay::open(
            cfg,
            source,
            place,
            false,
            Some(avctx),
            &mut backend,
            None,
        )
        .unwrap();
        assert_eq!(disp.mode, DisplayMode::SurfaceControl);
        assert_eq!(backend.transactions.len(), 2); // CreateSurfaceControl + UpdateASCGeometry

        let pic1 = Arc::new(AndroidPictureCtx::new(100, 1001, Some(3)));
        let pic2 = Arc::new(AndroidPictureCtx::new(101, 1002, Some(4)));

        disp.prepare(&pic1, None, vlc_tick_from_ms(16), &mut backend, None)
            .unwrap();
        disp.display(&pic1, &mut backend, None);
        assert_eq!(pic1.ref_count.load(Ordering::Relaxed), 2);

        disp.prepare(&pic2, None, vlc_tick_from_ms(33), &mut backend, None)
            .unwrap();
        // pic1 was passed to ASC_OnComplete, received release fence 7, and released back to 1.
        assert_eq!(pic1.read_fence_fd.load(Ordering::Relaxed), 7);
        assert_eq!(pic1.ref_count.load(Ordering::Relaxed), 1);

        let last_txn = backend.transactions.last().unwrap();
        assert_eq!(last_txn.desired_present_time_ns, Some(33_000_000));
        assert!(last_txn.has_on_complete);

        disp.close(&mut backend, None);
        assert_eq!(backend.released_controls, vec![1]);
        assert_eq!(backend.released_windows, vec![AWindowId::Video]);
    }

    #[test]
    fn open_rejects_opengl_texture_or_wrong_chroma() {
        let mut backend = RecordedSurfaceBackend {
            capabilities: AWH_CAPS_SET_VIDEO_LAYOUT,
            has_video_window: true,
            ..Default::default()
        };
        let cfg = VoutDisplayConfig {
            display: DisplaySize {
                width: 800,
                height: 600,
            },
            window_type: VlcWindowType::AndroidNative,
        };
        let bad_chroma = VideoFormat {
            chroma: VLC_CODEC_RGBA,
            ..Default::default()
        };
        assert!(AndroidDisplay::open(
            cfg.clone(),
            bad_chroma,
            VoutDisplayPlace::default(),
            false,
            Some(AndroidVideoContext::default()),
            &mut backend,
            None,
        )
        .is_err());

        let ok_source = VideoFormat {
            chroma: VLC_CODEC_ANDROID_OPAQUE,
            ..Default::default()
        };
        let gl_avctx = AndroidVideoContext {
            has_texture: true,
            ..Default::default()
        };
        assert!(AndroidDisplay::open(
            cfg,
            ok_source,
            VoutDisplayPlace::default(),
            false,
            Some(gl_avctx),
            &mut backend,
            None,
        )
        .is_err());
    }
}
