//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_x11_uisurface.cpp`
//! (paired with declarations in `modules/gui/qt/maininterface/compositor_x11_uisurface.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with MediaStrike pure-Rust port provenance;
//!   see upstream `COPYING` / `COPYING.LIB` for GPL-2.0-or-later and LGPL-2.1-or-later terms).
//!
//! This module provides a self-contained, safe pure-Rust state machine and rendering
//! abstraction for the Qt/X11 offscreen QML UI surface compositor (`CompositorX11UISurface`
//! and `CompositorX11RenderControl`), including:
//! - OpenGL offscreen texture + FBO lifecycle (`create_fbo`, `destroy_fbo`, `resize_fbo`)
//! - Software `QT_QUICK_BACKEND=software` backing-store fallback (`CompositionMode::Source`)
//! - XWayland NVIDIA single-buffer workaround (`apply_nvidia_workaround`)
//! - Event filtering, overlay popup dismissal forwarding, and `QInputMethodQueryEvent`
//!   coordinate remapping into scene space.

use std::collections::BTreeMap;

#[allow(unused_imports)]
use crate::prelude::*;

/// Environment variable selecting the Qt Quick backend (`"software"` disables OpenGL).
pub const ENV_QT_QUICK_BACKEND: &str = "QT_QUICK_BACKEND";
/// Value of `QT_QUICK_BACKEND` that selects software backing-store rendering.
pub const QT_QUICK_BACKEND_SOFTWARE: &str = "software";
/// Environment variable identifying the desktop session type (`"wayland"` for XWayland check).
pub const ENV_XDG_SESSION_TYPE: &str = "XDG_SESSION_TYPE";
/// Qt X11 platform plugin name.
pub const QT_PLATFORM_XCB: &str = "xcb";
/// Session type value indicating Wayland (used with `xcb` to detect XWayland).
pub const SESSION_TYPE_WAYLAND: &str = "wayland";
/// OpenGL vendor string matching NVIDIA drivers requiring `DefaultSwapBehavior` on XWayland.
pub const NVIDIA_GL_VENDOR: &str = "NVIDIA Corporation";
/// Offscreen window dynamic property name for the Qt Quick overlay item.
pub const QQUICK_OVERLAY_PROPERTY: &str = "_q_QQuickOverlay";

/// Default depth buffer size (bits) requested for the UI surface.
pub const DEFAULT_DEPTH_BUFFER_SIZE: u32 = 16;
/// Default stencil buffer size (bits) requested for the UI surface.
pub const DEFAULT_STENCIL_BUFFER_SIZE: u32 = 8;
/// Default alpha buffer size (bits) requested for the UI surface.
pub const DEFAULT_ALPHA_BUFFER_SIZE: u32 = 8;
/// Default swap interval (`0` = unthrottled offscreen rendering).
pub const DEFAULT_SWAP_INTERVAL: i32 = 0;

/// Integer 2D point (`QPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Floating-point 2D point (`QPointF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PointF {
    pub x: f64,
    pub y: f64,
}

impl PointF {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Integer 2D size (`QSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

impl Size {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// Scales logical window dimensions by `device_pixel_ratio`, matching `QSize * qreal`.
    pub fn scaled_by_dpr(self, dpr: f64) -> Self {
        if !dpr.is_finite() || dpr <= 0.0 {
            return Self::new(0, 0);
        }
        let w = (self.width as f64 * dpr).round();
        let h = (self.height as f64 * dpr).round();
        Self {
            width: w.max(0.0) as u32,
            height: h.max(0.0) as u32,
        }
    }
}

/// Integer 2D rectangle (`QRect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Floating-point 2D rectangle (`QRectF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct RectF {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl RectF {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Surface backing type (`QSurface::SurfaceType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SurfaceType {
    #[default]
    RasterSurface,
    OpenGLSurface,
}

/// Swap buffering behavior (`QSurfaceFormat::SwapBehavior`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SwapBehavior {
    #[default]
    DefaultSwapBehavior,
    SingleBuffer,
    DoubleBuffer,
    TripleBuffer,
}

/// Surface pixel and buffering configuration (`QSurfaceFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SurfaceFormat {
    pub depth_buffer_size: u32,
    pub stencil_buffer_size: u32,
    pub alpha_buffer_size: u32,
    pub swap_interval: i32,
    pub swap_behavior: SwapBehavior,
}

/// Painter composition mode (`QPainter::CompositionMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CompositionMode {
    #[default]
    SourceOver,
    Source,
}

/// OpenGL texture filter mode.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GlFilter {
    Nearest,
    Linear,
}

/// OpenGL pixel format.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GlFormat {
    RgbaUnsignedByte,
}

/// OpenGL framebuffer binding target.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GlFramebufferTarget {
    ReadFramebuffer,
    DrawFramebuffer,
}

/// Recorded OpenGL framebuffer blit operation.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GlBlitOp {
    pub src_rect: Rect,
    pub dst_rect: Rect,
    pub read_fbo: u32,
    pub draw_fbo: u32,
    pub filter: GlFilter,
}

/// Texture metadata tracked by the OpenGL state machine.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GlTextureDesc {
    pub id: u32,
    pub width: u32,
    pub height: u32,
    pub min_filter: GlFilter,
    pub mag_filter: GlFilter,
    pub format: GlFormat,
}

/// Framebuffer object metadata tracked by the OpenGL state machine.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GlFramebufferDesc {
    pub id: u32,
    pub color_attachment0: Option<u32>,
}

/// Pure-Rust OpenGL context & offscreen FBO state (`QOpenGLContext` + `QOpenGLFunctions`).
#[derive(Debug, Clone)]
pub struct OpenGlContext {
    pub screen_id: u32,
    pub format: SurfaceFormat,
    pub created: bool,
    pub current_surface_id: Option<u64>,
    pub vendor: String,
    pub default_fbo: u32,
    pub fail_make_current: bool,
    next_texture_id: u32,
    next_fbo_id: u32,
    pub bound_texture_2d: u32,
    pub bound_read_fbo: u32,
    pub bound_draw_fbo: u32,
    pub scissor_rect: Rect,
    pub viewport_rect: Rect,
    pub flush_count: u64,
    pub swap_count: u64,
    pub last_blit: Option<GlBlitOp>,
    pub textures: BTreeMap<u32, GlTextureDesc>,
    pub framebuffers: BTreeMap<u32, GlFramebufferDesc>,
}

impl OpenGlContext {
    pub fn new(vendor: impl Into<String>) -> Self {
        Self {
            screen_id: 0,
            format: SurfaceFormat::default(),
            created: false,
            current_surface_id: None,
            vendor: vendor.into(),
            default_fbo: 0,
            fail_make_current: false,
            next_texture_id: 1,
            next_fbo_id: 1,
            bound_texture_2d: 0,
            bound_read_fbo: 0,
            bound_draw_fbo: 0,
            scissor_rect: Rect::default(),
            viewport_rect: Rect::default(),
            flush_count: 0,
            swap_count: 0,
            last_blit: None,
            textures: BTreeMap::new(),
            framebuffers: BTreeMap::new(),
        }
    }

    pub fn set_screen(&mut self, screen_id: u32) {
        self.screen_id = screen_id;
    }

    pub fn set_format(&mut self, format: SurfaceFormat) {
        self.format = format;
    }

    pub fn create(&mut self) -> bool {
        self.created = true;
        true
    }

    pub fn make_current(&mut self, surface_id: u64) -> bool {
        if !self.created || self.fail_make_current {
            return false;
        }
        self.current_surface_id = Some(surface_id);
        true
    }

    pub fn done_current(&mut self) {
        self.current_surface_id = None;
    }

    pub fn is_current(&self) -> bool {
        self.current_surface_id.is_some()
    }

    pub fn gl_get_vendor(&self) -> Option<&str> {
        if self.created && self.is_current() {
            Some(self.vendor.as_str())
        } else {
            None
        }
    }

    pub fn gl_gen_texture(&mut self) -> u32 {
        let id = self.next_texture_id;
        self.next_texture_id = self.next_texture_id.saturating_add(1);
        self.textures.insert(
            id,
            GlTextureDesc {
                id,
                width: 0,
                height: 0,
                min_filter: GlFilter::Nearest,
                mag_filter: GlFilter::Nearest,
                format: GlFormat::RgbaUnsignedByte,
            },
        );
        id
    }

    pub fn gl_bind_texture_2d(&mut self, texture_id: u32) {
        self.bound_texture_2d = texture_id;
    }

    pub fn gl_tex_parameters_nearest(&mut self) {
        if let Some(tex) = self.textures.get_mut(&self.bound_texture_2d) {
            tex.min_filter = GlFilter::Nearest;
            tex.mag_filter = GlFilter::Nearest;
        }
    }

    pub fn gl_tex_image_2d_rgba(&mut self, width: u32, height: u32) {
        if let Some(tex) = self.textures.get_mut(&self.bound_texture_2d) {
            tex.width = width;
            tex.height = height;
            tex.format = GlFormat::RgbaUnsignedByte;
        }
    }

    pub fn gl_delete_texture(&mut self, texture_id: u32) {
        if texture_id != 0 {
            self.textures.remove(&texture_id);
            if self.bound_texture_2d == texture_id {
                self.bound_texture_2d = 0;
            }
        }
    }

    pub fn gl_gen_framebuffer(&mut self) -> u32 {
        let id = self.next_fbo_id;
        self.next_fbo_id = self.next_fbo_id.saturating_add(1);
        self.framebuffers.insert(
            id,
            GlFramebufferDesc {
                id,
                color_attachment0: None,
            },
        );
        id
    }

    pub fn gl_bind_framebuffer(&mut self, target: GlFramebufferTarget, fbo_id: u32) {
        match target {
            GlFramebufferTarget::ReadFramebuffer => self.bound_read_fbo = fbo_id,
            GlFramebufferTarget::DrawFramebuffer => self.bound_draw_fbo = fbo_id,
        }
    }

    pub fn gl_framebuffer_texture_2d_color0(
        &mut self,
        target: GlFramebufferTarget,
        texture_id: u32,
    ) {
        let fbo_id = match target {
            GlFramebufferTarget::ReadFramebuffer => self.bound_read_fbo,
            GlFramebufferTarget::DrawFramebuffer => self.bound_draw_fbo,
        };
        if let Some(fbo) = self.framebuffers.get_mut(&fbo_id) {
            fbo.color_attachment0 = Some(texture_id);
        }
    }

    pub fn gl_delete_framebuffer(&mut self, fbo_id: u32) {
        if fbo_id != 0 {
            self.framebuffers.remove(&fbo_id);
            if self.bound_read_fbo == fbo_id {
                self.bound_read_fbo = 0;
            }
            if self.bound_draw_fbo == fbo_id {
                self.bound_draw_fbo = 0;
            }
        }
    }

    pub fn gl_flush(&mut self) {
        self.flush_count = self.flush_count.saturating_add(1);
    }

    pub fn gl_scissor(&mut self, x: i32, y: i32, width: u32, height: u32) {
        self.scissor_rect = Rect::new(x, y, width, height);
    }

    pub fn gl_viewport(&mut self, x: i32, y: i32, width: u32, height: u32) {
        self.viewport_rect = Rect::new(x, y, width, height);
    }

    pub fn gl_blit_framebuffer(
        &mut self,
        src_rect: Rect,
        dst_rect: Rect,
        filter: GlFilter,
    ) {
        self.last_blit = Some(GlBlitOp {
            src_rect,
            dst_rect,
            read_fbo: self.bound_read_fbo,
            draw_fbo: self.bound_draw_fbo,
            filter,
        });
    }

    pub fn swap_buffers(&mut self, _surface_id: u64) {
        self.swap_count = self.swap_count.saturating_add(1);
    }
}

/// Software backing store (`QBackingStore`) used when `QT_QUICK_BACKEND=software`.
#[derive(Debug, Clone, Default)]
pub struct BackingStore {
    pub size: Size,
    pub painting: bool,
    pub last_paint_rect: Option<Rect>,
    pub flush_count: u64,
    pub last_flushed_rect: Option<Rect>,
}

impl BackingStore {
    pub fn resize(&mut self, size: Size) {
        self.size = size;
    }

    pub fn begin_paint(&mut self, region: Rect) {
        self.painting = true;
        self.last_paint_rect = Some(region);
    }

    pub fn end_paint(&mut self) {
        self.painting = false;
    }

    pub fn flush(&mut self, region: Rect) {
        self.flush_count = self.flush_count.saturating_add(1);
        self.last_flushed_rect = Some(region);
    }
}

/// Software painter (`QPainter`) paired with [`BackingStore`].
#[derive(Debug, Clone, Default)]
pub struct BackingStorePainter {
    pub composition_mode: CompositionMode,
    pub active: bool,
    pub draws_count: u64,
    pub last_draw_origin: Option<Point>,
    pub last_drawn_size: Option<Size>,
}

impl BackingStorePainter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_composition_mode(&mut self, mode: CompositionMode) {
        self.composition_mode = mode;
    }

    pub fn begin(&mut self) -> bool {
        self.active = true;
        true
    }

    pub fn draw_image(&mut self, origin: Point, image_size: Size) {
        if self.active {
            self.draws_count = self.draws_count.saturating_add(1);
            self.last_draw_origin = Some(origin);
            self.last_drawn_size = Some(image_size);
        }
    }

    pub fn end(&mut self) {
        self.active = false;
    }
}

/// Input method query keys (`Qt::InputMethodQuery`) remapped in `remapInputMethodQueryEvent`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum InputMethodQuery {
    CursorRectangle,
    AnchorRectangle,
    InputItemClipRectangle,
    CursorPosition,
    Other(u32),
}

/// Input method query value (`QVariant` subset).
#[derive(Debug, Clone, PartialEq)]
pub enum InputMethodValue {
    Rect(RectF),
    Point(PointF),
    Other(VlcValue),
}

/// Input method query event (`QInputMethodQueryEvent`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputMethodQueryEvent {
    pub queries: Vec<InputMethodQuery>,
    pub values: BTreeMap<InputMethodQuery, InputMethodValue>,
}

impl InputMethodQueryEvent {
    pub fn new(queries: Vec<InputMethodQuery>) -> Self {
        Self {
            queries,
            values: BTreeMap::new(),
        }
    }

    pub fn contains_query(&self, query: InputMethodQuery) -> bool {
        self.queries.contains(&query)
    }

    pub fn value(&self, query: InputMethodQuery) -> Option<&InputMethodValue> {
        self.values.get(&query)
    }

    pub fn set_value(&mut self, query: InputMethodQuery, value: InputMethodValue) {
        self.values.insert(query, value);
    }
}

/// Qt Quick item abstraction (`QQuickItem`) for root content, focus object, and overlay.
#[derive(Debug, Clone, PartialEq)]
pub struct QuickItem {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub scene_origin: PointF,
    pub size: Size,
    pub visible: bool,
    pub active_focus: bool,
    pub received_events: Vec<UiEventKind>,
}

impl QuickItem {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            parent_id: None,
            scene_origin: PointF::new(0.0, 0.0),
            size: Size::default(),
            visible: true,
            active_focus: false,
            received_events: Vec::new(),
        }
    }

    pub fn set_parent(&mut self, parent_id: u64) {
        self.parent_id = Some(parent_id);
    }

    pub fn set_size(&mut self, size: Size) {
        self.size = size;
    }

    pub fn force_active_focus(&mut self) {
        self.active_focus = true;
    }

    /// Maps a local point to scene coordinates (`QQuickItem::mapToScene`).
    pub fn map_to_scene(&self, point: PointF) -> PointF {
        PointF::new(self.scene_origin.x + point.x, self.scene_origin.y + point.y)
    }

    /// Maps a local rectangle to scene coordinates (`QQuickItem::mapRectToScene`).
    pub fn map_rect_to_scene(&self, rect: RectF) -> RectF {
        RectF::new(
            self.scene_origin.x + rect.x,
            self.scene_origin.y + rect.y,
            rect.width,
            rect.height,
        )
    }
}

/// Discriminant for [`UiEvent`] tracking without owning payloads.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum UiEventKind {
    UpdateRequest,
    TouchBegin,
    TouchCancel,
    TouchEnd,
    MouseButtonPress,
    MouseButtonRelease,
    MouseButtonDblClick,
    MouseMove,
    Move,
    Resize,
    WindowActivate,
    WindowDeactivate,
    Leave,
    Enter,
    FocusAboutToChange,
    FocusIn,
    FocusOut,
    Show,
    Hide,
    InputMethod,
    InputMethodQuery,
    Wheel,
    HoverEnter,
    HoverLeave,
    HoverMove,
    DragEnter,
    DragMove,
    DragLeave,
    DragResponse,
    Drop,
    KeyPress,
    KeyRelease,
    ScreenChangeInternal,
    Other,
}

/// Pointer/mouse event payload (`QMouseEvent`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct MouseEventData {
    pub local_pos: PointF,
    pub scene_pos: PointF,
    pub global_pos: PointF,
    pub button: u32,
    pub buttons: u32,
    pub modifiers: u32,
    pub source: u32,
}

/// Enter event payload (`QEnterEvent`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct EnterEventData {
    pub position: PointF,
    pub scene_position: PointF,
    pub global_position: PointF,
    pub accepted: bool,
}

/// Event union mirroring Qt events processed in `CompositorX11UISurface::event`
/// and `CompositorX11UISurface::eventFilter`.
#[derive(Debug, Clone, PartialEq)]
pub enum UiEvent {
    UpdateRequest,
    TouchBegin,
    TouchCancel,
    TouchEnd,
    MouseButtonPress(MouseEventData),
    MouseButtonRelease(MouseEventData),
    MouseButtonDblClick(MouseEventData),
    MouseMove(MouseEventData),
    Move,
    Resize(Size),
    WindowActivate,
    WindowDeactivate,
    Leave,
    Enter(EnterEventData),
    FocusAboutToChange,
    FocusIn,
    FocusOut,
    Show,
    Hide,
    InputMethod,
    InputMethodQuery(InputMethodQueryEvent),
    Wheel,
    HoverEnter,
    HoverLeave,
    HoverMove,
    DragEnter,
    DragMove,
    DragLeave,
    DragResponse,
    Drop,
    KeyPress,
    KeyRelease,
    ScreenChangeInternal,
    Other,
}

impl UiEvent {
    pub fn kind(&self) -> UiEventKind {
        match self {
            Self::UpdateRequest => UiEventKind::UpdateRequest,
            Self::TouchBegin => UiEventKind::TouchBegin,
            Self::TouchCancel => UiEventKind::TouchCancel,
            Self::TouchEnd => UiEventKind::TouchEnd,
            Self::MouseButtonPress(_) => UiEventKind::MouseButtonPress,
            Self::MouseButtonRelease(_) => UiEventKind::MouseButtonRelease,
            Self::MouseButtonDblClick(_) => UiEventKind::MouseButtonDblClick,
            Self::MouseMove(_) => UiEventKind::MouseMove,
            Self::Move => UiEventKind::Move,
            Self::Resize(_) => UiEventKind::Resize,
            Self::WindowActivate => UiEventKind::WindowActivate,
            Self::WindowDeactivate => UiEventKind::WindowDeactivate,
            Self::Leave => UiEventKind::Leave,
            Self::Enter(_) => UiEventKind::Enter,
            Self::FocusAboutToChange => UiEventKind::FocusAboutToChange,
            Self::FocusIn => UiEventKind::FocusIn,
            Self::FocusOut => UiEventKind::FocusOut,
            Self::Show => UiEventKind::Show,
            Self::Hide => UiEventKind::Hide,
            Self::InputMethod => UiEventKind::InputMethod,
            Self::InputMethodQuery(_) => UiEventKind::InputMethodQuery,
            Self::Wheel => UiEventKind::Wheel,
            Self::HoverEnter => UiEventKind::HoverEnter,
            Self::HoverLeave => UiEventKind::HoverLeave,
            Self::HoverMove => UiEventKind::HoverMove,
            Self::DragEnter => UiEventKind::DragEnter,
            Self::DragMove => UiEventKind::DragMove,
            Self::DragLeave => UiEventKind::DragLeave,
            Self::DragResponse => UiEventKind::DragResponse,
            Self::Drop => UiEventKind::Drop,
            Self::KeyPress => UiEventKind::KeyPress,
            Self::KeyRelease => UiEventKind::KeyRelease,
            Self::ScreenChangeInternal => UiEventKind::ScreenChangeInternal,
            Self::Other => UiEventKind::Other,
        }
    }
}

/// Custom `QQuickRenderControl` subclass returning the main render window and zero offset.
///
/// Mirrors `vlc::CompositorX11RenderControl` from `compositor_x11_uisurface.hpp` / `.cpp`.
#[derive(Debug, Clone, Default)]
pub struct CompositorX11RenderControl {
    window_id: u64,
    pub initialized: bool,
    pub in_frame: bool,
    pub polish_count: u64,
    pub sync_count: u64,
    pub render_count: u64,
    pub end_frame_count: u64,
    pub render_requested_count: u64,
    pub scene_changed_count: u64,
}

impl CompositorX11RenderControl {
    pub fn new(window_id: u64) -> Self {
        Self {
            window_id,
            initialized: false,
            in_frame: false,
            polish_count: 0,
            sync_count: 0,
            render_count: 0,
            end_frame_count: 0,
            render_requested_count: 0,
            scene_changed_count: 0,
        }
    }

    /// Returns the underlying render window identifier and zeroes `offset` when provided.
    ///
    /// Matches `QWindow* CompositorX11RenderControl::renderWindow(QPoint* offset)`.
    pub fn render_window(&self, offset: Option<&mut Point>) -> u64 {
        if let Some(off) = offset {
            *off = Point::new(0, 0);
        }
        self.window_id
    }

    pub fn initialize(&mut self) {
        self.initialized = true;
    }

    pub fn begin_frame(&mut self) {
        self.in_frame = true;
    }

    pub fn polish_items(&mut self) {
        self.polish_count = self.polish_count.saturating_add(1);
    }

    pub fn sync(&mut self) {
        self.sync_count = self.sync_count.saturating_add(1);
    }

    pub fn render(&mut self) {
        self.render_count = self.render_count.saturating_add(1);
    }

    pub fn end_frame(&mut self) {
        self.in_frame = false;
        self.end_frame_count = self.end_frame_count.saturating_add(1);
    }
}

/// Offscreen QQuickWindow model (`CompositorOffscreenWindow`).
#[derive(Debug, Clone)]
pub struct CompositorOffscreenWindow {
    pub default_alpha_buffer: bool,
    pub format: SurfaceFormat,
    pub clear_color_rgba: [u8; 4],
    pub pseudo_visible: bool,
    pub position: Point,
    pub size: Size,
    pub screen_id: u32,
    pub has_incubation_controller: bool,
    pub graphics_device_bound: bool,
    pub render_target_texture: Option<u32>,
    pub render_target_size: Option<Size>,
    pub content_item: QuickItem,
    pub focus_object: Option<QuickItem>,
    pub overlay_item: Option<QuickItem>,
    pub frame_swapped_count: u64,
    pub received_events: Vec<UiEvent>,
    pub reject_enter_events: bool,
}

impl CompositorOffscreenWindow {
    pub fn new() -> Self {
        Self {
            default_alpha_buffer: false,
            format: SurfaceFormat::default(),
            clear_color_rgba: [0, 0, 0, 255],
            pseudo_visible: false,
            position: Point::default(),
            size: Size::default(),
            screen_id: 0,
            has_incubation_controller: true,
            graphics_device_bound: false,
            render_target_texture: None,
            render_target_size: None,
            content_item: QuickItem::new(1),
            focus_object: None,
            overlay_item: None,
            frame_swapped_count: 0,
            received_events: Vec::new(),
            reject_enter_events: false,
        }
    }

    pub fn set_default_alpha_buffer(&mut self, enabled: bool) {
        self.default_alpha_buffer = enabled;
    }

    pub fn set_format(&mut self, format: SurfaceFormat) {
        self.format = format;
    }

    pub fn set_color_transparent(&mut self) {
        self.clear_color_rgba = [0, 0, 0, 0];
    }

    pub fn set_pseudo_visible(&mut self, visible: bool) {
        self.pseudo_visible = visible;
    }

    pub fn set_position(&mut self, pos: Point) {
        self.position = pos;
    }

    pub fn resize(&mut self, size: Size) {
        self.size = size;
    }

    pub fn set_screen(&mut self, screen_id: u32) {
        self.screen_id = screen_id;
    }

    pub fn set_render_target(&mut self, texture_id: u32, size: Size) {
        self.render_target_texture = Some(texture_id);
        self.render_target_size = Some(size);
    }

    pub fn active_focus_item(&self) -> Option<&QuickItem> {
        self.focus_object.as_ref()
    }

    pub fn send_event(&mut self, event: &mut UiEvent) -> bool {
        if let UiEvent::Enter(enter) = event {
            let accepted = !self.reject_enter_events;
            enter.accepted = accepted;
            self.received_events.push(event.clone());
            return accepted;
        }
        self.received_events.push(event.clone());
        true
    }
}

impl Default for CompositorOffscreenWindow {
    fn default() -> Self {
        Self::new()
    }
}

/// Minimal QML engine placeholder matching `QQmlEngine` lifecycle and incubation controller setup.
#[derive(Debug, Clone, Default)]
pub struct QmlEngine {
    pub has_incubation_controller: bool,
}

impl QmlEngine {
    pub fn new() -> Self {
        Self {
            has_incubation_controller: false,
        }
    }
}

/// Signal telemetry recorded by [`CompositorX11UISurface`] instead of Qt signal/slot callbacks.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SurfaceSignals {
    pub before_rendering_count: u64,
    pub after_rendering_count: u64,
    pub size_changed: Vec<Size>,
    pub updated_count: u64,
    pub request_pixmap_reset_count: u64,
    pub request_update_count: u64,
    pub forwarded_focus_objects: Vec<Option<u64>>,
}

/// Runtime platform & environment inputs read during surface creation and event handling.
#[derive(Debug, Clone)]
pub struct PlatformEnvironment {
    pub qt_quick_backend: String,
    pub platform_name: String,
    pub xdg_session_type: String,
    pub gl_vendor: String,
    pub device_pixel_ratio: f64,
    pub initial_size: Size,
    pub screen_id: u32,
    pub global_origin: Point,
    pub render_window_visible: bool,
    pub exposed: bool,
}

impl Default for PlatformEnvironment {
    fn default() -> Self {
        Self {
            qt_quick_backend: String::new(),
            platform_name: QT_PLATFORM_XCB.to_string(),
            xdg_session_type: String::new(),
            gl_vendor: String::new(),
            device_pixel_ratio: 1.0,
            initial_size: Size::new(1280, 720),
            screen_id: 0,
            global_origin: Point::new(0, 0),
            render_window_visible: true,
            exposed: true,
        }
    }
}

/// Remaps `InputMethodQueryEvent` values from offscreen focus-item coordinates to scene coordinates.
///
/// Mirrors `static void remapInputMethodQueryEvent(QObject *object, QInputMethodQueryEvent *e)`.
pub fn remap_input_method_query_event(item: Option<&QuickItem>, event: &mut InputMethodQueryEvent) {
    let Some(item) = item else {
        return;
    };

    for query in [
        InputMethodQuery::CursorRectangle,
        InputMethodQuery::AnchorRectangle,
        InputMethodQuery::InputItemClipRectangle,
    ] {
        if event.contains_query(query) {
            if let Some(InputMethodValue::Rect(rect)) = event.value(query).cloned() {
                event.set_value(query, InputMethodValue::Rect(item.map_rect_to_scene(rect)));
            }
        }
    }

    if event.contains_query(InputMethodQuery::CursorPosition) {
        if let Some(InputMethodValue::Point(pt)) = event.value(InputMethodQuery::CursorPosition).cloned() {
            event.set_value(
                InputMethodQuery::CursorPosition,
                InputMethodValue::Point(item.map_to_scene(pt)),
            );
        }
    }
}

/// Offscreen QML UI surface compositor for X11 (`vlc::CompositorX11UISurface`).
#[derive(Debug, Clone)]
pub struct CompositorX11UISurface {
    pub surface_id: u64,
    pub surface_type: SurfaceType,
    pub format: SurfaceFormat,
    pub size: Size,
    pub device_pixel_ratio: f64,
    pub screen_id: u32,
    pub global_origin: Point,
    pub exposed: bool,
    pub event_filter_installed: bool,

    pub render_window_id: u64,
    pub root_item: Option<QuickItem>,
    pub context: Option<OpenGlContext>,
    pub backing_store: Option<BackingStore>,
    pub backing_store_painter: Option<BackingStorePainter>,
    pub ui_window: CompositorOffscreenWindow,
    pub qml_engine: QmlEngine,
    pub ui_render_control: CompositorX11RenderControl,

    pub onscreen_size: Size,
    pub texture_id: u32,
    pub dpr: f64,
    pub initialized: bool,
    pub fbo_id: u32,

    pub signals: SurfaceSignals,
}

impl CompositorX11UISurface {
    /// Creates and initializes a `CompositorX11UISurface` from platform/environment state.
    ///
    /// Mirrors `CompositorX11UISurface::CompositorX11UISurface(QWindow* window, QScreen* screen)`.
    pub fn new(render_window_id: u64, env: &PlatformEnvironment) -> Self {
        let mut surface_type = SurfaceType::RasterSurface;
        let mut format = SurfaceFormat::default();
        let mut context = None;
        let mut backing_store = None;
        let mut backing_store_painter = None;

        // `qgetenv("QT_QUICK_BACKEND").compare("software")` returns non-zero when NOT software.
        if env.qt_quick_backend != QT_QUICK_BACKEND_SOFTWARE {
            surface_type = SurfaceType::OpenGLSurface;

            // Qt Quick may need a depth and stencil buffer. Always make sure these are available.
            format.depth_buffer_size = DEFAULT_DEPTH_BUFFER_SIZE;
            format.stencil_buffer_size = DEFAULT_STENCIL_BUFFER_SIZE;
            format.alpha_buffer_size = DEFAULT_ALPHA_BUFFER_SIZE;
            format.swap_interval = DEFAULT_SWAP_INTERVAL;

            // UI is rendered on offscreen, no need for double buffering.
            format.swap_behavior = SwapBehavior::SingleBuffer;

            // Check if this is XWayland (`platformName == "xcb" && XDG_SESSION_TYPE == "wayland"`).
            if env.platform_name == QT_PLATFORM_XCB && env.xdg_session_type == SESSION_TYPE_WAYLAND
            {
                Self::apply_nvidia_workaround(&mut format, &env.gl_vendor);
            }

            let mut ctx = OpenGlContext::new(&env.gl_vendor);
            ctx.set_screen(env.screen_id);
            ctx.set_format(format);
            ctx.create();
            context = Some(ctx);
        } else {
            let bs = BackingStore::default();
            let mut painter = BackingStorePainter::new();
            painter.set_composition_mode(CompositionMode::Source);
            backing_store = Some(bs);
            backing_store_painter = Some(painter);
        }

        let ui_render_control = CompositorX11RenderControl::new(render_window_id);

        let mut ui_window = CompositorOffscreenWindow::new();
        ui_window.set_default_alpha_buffer(true);
        ui_window.set_format(format);
        ui_window.set_color_transparent();
        if env.render_window_visible {
            ui_window.set_pseudo_visible(true);
        }

        let mut qml_engine = QmlEngine::new();
        if !qml_engine.has_incubation_controller {
            qml_engine.has_incubation_controller = ui_window.has_incubation_controller;
        }

        Self {
            surface_id: render_window_id.wrapping_add(0x1000),
            surface_type,
            format,
            size: env.initial_size,
            device_pixel_ratio: env.device_pixel_ratio,
            screen_id: env.screen_id,
            global_origin: env.global_origin,
            exposed: env.exposed,
            event_filter_installed: true,
            render_window_id,
            root_item: None,
            context,
            backing_store,
            backing_store_painter,
            ui_window,
            qml_engine,
            ui_render_control,
            onscreen_size: Size::default(),
            texture_id: 0,
            dpr: 0.0,
            initialized: false,
            fbo_id: 0,
            signals: SurfaceSignals::default(),
        }
    }

    /// Queries an offscreen probe context and disables `SingleBuffer` on NVIDIA XWayland.
    ///
    /// Mirrors `CompositorX11UISurface::applyNvidiaWorkaround(QSurfaceFormat &format)`.
    pub fn apply_nvidia_workaround(format: &mut SurfaceFormat, gl_vendor: &str) {
        let mut probe_ctx = OpenGlContext::new(gl_vendor);
        probe_ctx.set_format(*format);
        let offscreen_surface_id = u64::MAX;
        if probe_ctx.create() && probe_ctx.make_current(offscreen_surface_id) {
            if let Some(vendor) = probe_ctx.gl_get_vendor() {
                if vendor == NVIDIA_GL_VENDOR {
                    // For some reason SingleBuffer is not supported on NVIDIA XWayland.
                    format.swap_behavior = SwapBehavior::DefaultSwapBehavior;
                }
            }
        }
    }

    /// Performs deterministic destructor cleanup (`~CompositorX11UISurface`), releasing GL FBOs
    /// using an offscreen surface so cleanup does not depend on the platform window still existing.
    pub fn shutdown(&mut self) {
        self.event_filter_installed = false;

        let offscreen_cleanup_surface_id = u64::MAX - 1;
        if let Some(ctx) = self.context.as_mut() {
            ctx.make_current(offscreen_cleanup_surface_id);
        }

        self.root_item = None;

        if self.context.is_some() {
            self.destroy_fbo();
            if let Some(ctx) = self.context.as_mut() {
                ctx.done_current();
            }
        }

        self.context = None;
        self.backing_store_painter = None;
    }

    /// Attaches the root QML item and initializes the render control (`setContent`).
    pub fn set_content(&mut self, mut root_item: QuickItem) -> VlcResult<()> {
        let content_item_id = self.ui_window.content_item.id;
        root_item.set_parent(content_item_id);
        root_item.set_size(self.size);
        root_item.force_active_focus();
        self.root_item = Some(root_item);

        if let Some(ctx) = self.context.as_mut() {
            if !ctx.make_current(self.surface_id) {
                return Err(VlcError::Generic(
                    "failed to make OpenGL context current during set_content".into(),
                ));
            }
            self.ui_window.graphics_device_bound = true;
            self.ui_render_control.initialize();
        }

        self.initialized = true;
        Ok(())
    }

    pub fn active_focus_item(&self) -> Option<&QuickItem> {
        self.ui_window.active_focus_item()
    }

    pub fn get_offscreen_window(&self) -> &CompositorOffscreenWindow {
        &self.ui_window
    }

    /// Handles `QQuickWindow::sceneGraphInitialized`.
    pub fn on_scene_graph_initialized(&mut self) -> VlcResult<()> {
        let Some(ctx) = self.context.as_mut() else {
            return Err(VlcError::NoObj);
        };
        if !ctx.make_current(self.surface_id) {
            return Err(VlcError::Generic(
                "initial FBO creation makeCurrent failed".into(),
            ));
        }
        self.create_fbo();
        if let Some(ctx) = self.context.as_mut() {
            ctx.done_current();
        }
        Ok(())
    }

    /// Handles `QQuickWindow::sceneGraphInvalidated`.
    pub fn on_scene_graph_invalidated(&mut self) {
        let made_current = self
            .context
            .as_mut()
            .is_some_and(|ctx| ctx.make_current(self.surface_id));
        if made_current {
            self.destroy_fbo();
            if let Some(ctx) = self.context.as_mut() {
                ctx.done_current();
            }
        }
    }

    /// Allocates the offscreen RGBA texture and FBO (`createFbo`).
    ///
    /// Precondition: the OpenGL context must already be current against this surface.
    pub fn create_fbo(&mut self) {
        self.dpr = self.device_pixel_ratio;
        let fbo_size = self.size.scaled_by_dpr(self.device_pixel_ratio);

        let (tex_id, fbo_id) = {
            let Some(ctx) = self.context.as_mut() else {
                return;
            };
            let tex_id = ctx.gl_gen_texture();
            ctx.gl_bind_texture_2d(tex_id);
            ctx.gl_tex_parameters_nearest();
            ctx.gl_tex_image_2d_rgba(fbo_size.width, fbo_size.height);

            let fbo_id = ctx.gl_gen_framebuffer();
            ctx.gl_bind_framebuffer(GlFramebufferTarget::ReadFramebuffer, fbo_id);
            ctx.gl_framebuffer_texture_2d_color0(GlFramebufferTarget::ReadFramebuffer, tex_id);
            (tex_id, fbo_id)
        };

        self.texture_id = tex_id;
        self.fbo_id = fbo_id;
        self.ui_window.set_render_target(tex_id, fbo_size);
        self.signals.size_changed.push(fbo_size);
    }

    /// Releases the offscreen texture and FBO (`destroyFbo`).
    pub fn destroy_fbo(&mut self) {
        let Some(ctx) = self.context.as_mut() else {
            self.texture_id = 0;
            self.fbo_id = 0;
            return;
        };

        if self.texture_id != 0 {
            ctx.gl_delete_texture(self.texture_id);
            self.texture_id = 0;
        }
        if self.fbo_id != 0 {
            ctx.gl_delete_framebuffer(self.fbo_id);
            self.fbo_id = 0;
        }
    }

    /// Renders the offscreen QML scene and presents via GL FBO blit or software backing store.
    ///
    /// Mirrors `bool CompositorX11UISurface::render()`.
    pub fn render(&mut self) -> bool {
        if !self.exposed {
            return false;
        }

        if let Some(ctx) = self.context.as_mut() {
            if !ctx.make_current(self.surface_id) {
                return false;
            }
            self.ui_render_control.begin_frame();
        }

        self.signals.before_rendering_count =
            self.signals.before_rendering_count.saturating_add(1);

        self.ui_render_control.polish_items();
        self.ui_render_control.sync();
        self.ui_render_control.render();

        self.signals.after_rendering_count = self.signals.after_rendering_count.saturating_add(1);

        if let Some(ctx) = self.context.as_mut() {
            self.ui_render_control.end_frame();
            ctx.gl_flush();

            let fbo_size = self.size.scaled_by_dpr(self.device_pixel_ratio);
            let rect = Rect::new(0, 0, fbo_size.width, fbo_size.height);

            // Qt may mutate scissor/viewport during scene graph rendering.
            ctx.gl_scissor(0, 0, fbo_size.width, fbo_size.height);
            ctx.gl_viewport(0, 0, fbo_size.width, fbo_size.height);
            ctx.gl_bind_framebuffer(GlFramebufferTarget::ReadFramebuffer, self.fbo_id);
            let default_fbo = ctx.default_fbo;
            ctx.gl_bind_framebuffer(GlFramebufferTarget::DrawFramebuffer, default_fbo);
            ctx.gl_blit_framebuffer(rect, rect, GlFilter::Nearest);
            ctx.swap_buffers(self.surface_id);
        } else if let (Some(bs), Some(painter)) = (
            self.backing_store.as_mut(),
            self.backing_store_painter.as_mut(),
        ) {
            let geometry = Rect::new(0, 0, self.size.width, self.size.height);
            bs.begin_paint(geometry);
            painter.begin();
            painter.draw_image(Point::new(0, 0), self.ui_window.size);
            painter.end();
            bs.end_paint();
            bs.flush(geometry);
        }

        self.ui_window.frame_swapped_count = self.ui_window.frame_swapped_count.saturating_add(1);
        self.signals.updated_count = self.signals.updated_count.saturating_add(1);
        true
    }

    /// Synchronizes offscreen window, root item, and software backing-store dimensions.
    ///
    /// Mirrors `void CompositorX11UISurface::updateSizes()`.
    pub fn update_sizes(&mut self) {
        let dpr = self.device_pixel_ratio;
        let window_size = self.size;
        self.onscreen_size = window_size.scaled_by_dpr(dpr);

        if let Some(bs) = self.backing_store.as_mut() {
            bs.resize(self.onscreen_size);
        }

        // Behave like SizeRootObjectToView.
        if let Some(root) = self.root_item.as_mut() {
            root.set_size(window_size);
        }
        self.ui_window.resize(window_size);
    }

    /// Recreates the GL FBO when resized and triggers a render (`resizeFbo`).
    pub fn resize_fbo(&mut self) -> bool {
        if self.root_item.is_none() {
            return false;
        }
        let Some(ctx) = self.context.as_mut() else {
            return false;
        };
        if !ctx.make_current(self.surface_id) {
            return false;
        }
        self.destroy_fbo();
        self.create_fbo();
        if let Some(ctx) = self.context.as_mut() {
            ctx.done_current();
        }
        self.update_sizes();
        self.render();
        true
    }

    /// Handles events targeted directly at the surface (`CompositorX11UISurface::event`).
    pub fn event(&mut self, event: &UiEvent) -> bool {
        match event {
            UiEvent::UpdateRequest => {
                self.render();
                true
            }
            _ => false,
        }
    }

    /// Filters events from the host render window and forwards them to the offscreen window
    /// (`CompositorX11UISurface::eventFilter`).
    pub fn event_filter(&mut self, event: &mut UiEvent) -> bool {
        // Forward press/touch events to any visible Qt Quick overlay so popups dismiss on click outside.
        match event {
            UiEvent::TouchBegin
            | UiEvent::TouchCancel
            | UiEvent::TouchEnd
            | UiEvent::MouseButtonPress(_)
            | UiEvent::MouseButtonDblClick(_)
            | UiEvent::MouseButtonRelease(_) => {
                if let Some(overlay) = self.ui_window.overlay_item.as_mut() {
                    if overlay.visible {
                        overlay.received_events.push(event.kind());
                    }
                }
            }
            _ => {}
        }

        match event {
            UiEvent::Move => {
                let window_position = self.global_origin;
                if self.ui_window.position != window_position {
                    self.ui_window.set_position(window_position);
                }
                false
            }
            UiEvent::Resize(new_size) => {
                let new_size = *new_size;
                self.ui_window.resize(new_size);
                self.size = new_size;
                if self.context.is_some() {
                    self.resize_fbo();
                }
                self.update_sizes();
                false
            }
            UiEvent::WindowActivate | UiEvent::WindowDeactivate | UiEvent::Leave => {
                self.ui_window.send_event(event)
            }
            UiEvent::Enter(enter_data) => {
                let mut mapped = UiEvent::Enter(EnterEventData {
                    position: enter_data.position,
                    scene_position: enter_data.scene_position,
                    global_position: enter_data.global_position,
                    accepted: false,
                });
                let ret = self.ui_window.send_event(&mut mapped);
                if let UiEvent::Enter(mapped_data) = mapped {
                    enter_data.accepted = mapped_data.accepted;
                }
                ret
            }
            UiEvent::FocusAboutToChange | UiEvent::FocusIn | UiEvent::FocusOut => {
                self.ui_window.send_event(event)
            }
            UiEvent::Show => {
                self.ui_window.set_pseudo_visible(true);
                false
            }
            UiEvent::Hide => {
                self.ui_window.set_pseudo_visible(false);
                false
            }
            UiEvent::InputMethod => {
                if let Some(focus_obj) = self.ui_window.focus_object.as_mut() {
                    focus_obj.received_events.push(event.kind());
                    true
                } else {
                    false
                }
            }
            UiEvent::InputMethodQuery(im_event) => {
                let handled = if let Some(focus_obj) = self.ui_window.focus_object.as_mut() {
                    focus_obj.received_events.push(UiEventKind::InputMethodQuery);
                    true
                } else {
                    false
                };
                remap_input_method_query_event(self.ui_window.focus_object.as_ref(), im_event);
                handled
            }
            UiEvent::MouseButtonPress(data)
            | UiEvent::MouseButtonRelease(data)
            | UiEvent::MouseButtonDblClick(data)
            | UiEvent::MouseMove(data) => {
                let remapped_data = MouseEventData {
                    local_pos: data.local_pos,
                    scene_pos: data.local_pos,
                    global_pos: data.global_pos,
                    button: data.button,
                    buttons: data.buttons,
                    modifiers: data.modifiers,
                    source: data.source,
                };
                let mut mapped = match event {
                    UiEvent::MouseButtonPress(_) => UiEvent::MouseButtonPress(remapped_data),
                    UiEvent::MouseButtonRelease(_) => UiEvent::MouseButtonRelease(remapped_data),
                    UiEvent::MouseButtonDblClick(_) => UiEvent::MouseButtonDblClick(remapped_data),
                    UiEvent::MouseMove(_) => UiEvent::MouseMove(remapped_data),
                    _ => unreachable!(),
                };
                self.ui_window.send_event(&mut mapped);
                true
            }
            UiEvent::Wheel
            | UiEvent::HoverEnter
            | UiEvent::HoverLeave
            | UiEvent::HoverMove
            | UiEvent::DragEnter
            | UiEvent::DragMove
            | UiEvent::DragLeave
            | UiEvent::DragResponse
            | UiEvent::Drop
            | UiEvent::KeyPress
            | UiEvent::KeyRelease => self.ui_window.send_event(event),
            UiEvent::ScreenChangeInternal => {
                self.ui_window.set_screen(self.screen_id);
                false
            }
            _ => false,
        }
    }

    /// Handles surface resize notifications (`resizeEvent`).
    pub fn resize_event(&mut self) {
        if self.onscreen_size != self.size.scaled_by_dpr(self.device_pixel_ratio) {
            if self.context.is_some() {
                self.resize_fbo();
            }
            self.update_sizes();
        }
    }

    /// Handles surface expose notifications (`exposeEvent`).
    pub fn expose_event(&mut self) {
        if self.exposed {
            if self.backing_store.is_none() && !self.initialized {
                self.ui_render_control.initialize();
            }
            self.signals.request_pixmap_reset_count =
                self.signals.request_pixmap_reset_count.saturating_add(1);
            self.request_update();
        }
    }

    /// Handles screen-change signals (`handleScreenChange`).
    pub fn handle_screen_change(&mut self) {
        self.signals.request_pixmap_reset_count =
            self.signals.request_pixmap_reset_count.saturating_add(1);
        self.request_update();
    }

    /// Forwards `focusObjectChanged` from the offscreen window to the render window.
    pub fn forward_focus_object_changed(&mut self, object_id: Option<u64>) {
        self.signals.forwarded_focus_objects.push(object_id);
    }

    /// Records an update request (`QWindow::requestUpdate`).
    pub fn request_update(&mut self) {
        self.signals.request_update_count = self.signals.request_update_count.saturating_add(1);
    }

    /// Records a render-control `renderRequested` / `sceneChanged` notification.
    pub fn notify_render_control_update(&mut self, scene_changed: bool) {
        if scene_changed {
            self.ui_render_control.scene_changed_count =
                self.ui_render_control.scene_changed_count.saturating_add(1);
        } else {
            self.ui_render_control.render_requested_count = self
                .ui_render_control
                .render_requested_count
                .saturating_add(1);
        }
        self.request_update();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xwayland_nvidia_workaround_switches_off_single_buffer() {
        let env = PlatformEnvironment {
            qt_quick_backend: String::new(),
            platform_name: QT_PLATFORM_XCB.to_string(),
            xdg_session_type: SESSION_TYPE_WAYLAND.to_string(),
            gl_vendor: NVIDIA_GL_VENDOR.to_string(),
            ..PlatformEnvironment::default()
        };
        let surface = CompositorX11UISurface::new(42, &env);
        assert_eq!(surface.surface_type, SurfaceType::OpenGLSurface);
        assert_eq!(surface.format.depth_buffer_size, DEFAULT_DEPTH_BUFFER_SIZE);
        assert_eq!(surface.format.stencil_buffer_size, DEFAULT_STENCIL_BUFFER_SIZE);
        assert_eq!(surface.format.alpha_buffer_size, DEFAULT_ALPHA_BUFFER_SIZE);
        assert_eq!(surface.format.swap_behavior, SwapBehavior::DefaultSwapBehavior);

        let non_nvidia_env = PlatformEnvironment {
            gl_vendor: "Mesa".to_string(),
            ..env
        };
        let non_nvidia_surface = CompositorX11UISurface::new(43, &non_nvidia_env);
        assert_eq!(
            non_nvidia_surface.format.swap_behavior,
            SwapBehavior::SingleBuffer
        );
    }

    #[test]
    fn gl_fbo_creation_render_and_resize_lifecycle() {
        let env = PlatformEnvironment {
            device_pixel_ratio: 2.0,
            initial_size: Size::new(640, 360),
            exposed: true,
            ..PlatformEnvironment::default()
        };
        let mut surface = CompositorX11UISurface::new(7, &env);
        surface.set_content(QuickItem::new(100)).expect("set_content");
        surface
            .on_scene_graph_initialized()
            .expect("sceneGraphInitialized");

        assert_ne!(surface.texture_id, 0);
        assert_ne!(surface.fbo_id, 0);
        assert_eq!(
            surface.ui_window.render_target_size,
            Some(Size::new(1280, 720))
        );

        assert!(surface.event(&UiEvent::UpdateRequest));
        let ctx = surface.context.as_ref().expect("GL context");
        let blit = ctx.last_blit.expect("blit recorded");
        assert_eq!(blit.src_rect, Rect::new(0, 0, 1280, 720));
        assert_eq!(blit.dst_rect, Rect::new(0, 0, 1280, 720));
        assert_eq!(ctx.swap_count, 1);

        let mut resize_ev = UiEvent::Resize(Size::new(800, 600));
        surface.event_filter(&mut resize_ev);
        assert_eq!(surface.onscreen_size, Size::new(1600, 1200));
        assert_eq!(
            surface.ui_window.render_target_size,
            Some(Size::new(1600, 1200))
        );

        surface.shutdown();
        assert_eq!(surface.texture_id, 0);
        assert_eq!(surface.fbo_id, 0);
        assert!(!surface.event_filter_installed);
    }

    #[test]
    fn software_backend_uses_backing_store_with_source_composition() {
        let env = PlatformEnvironment {
            qt_quick_backend: QT_QUICK_BACKEND_SOFTWARE.to_string(),
            initial_size: Size::new(400, 300),
            device_pixel_ratio: 1.5,
            ..PlatformEnvironment::default()
        };
        let mut surface = CompositorX11UISurface::new(9, &env);
        assert!(surface.context.is_none());
        assert_eq!(
            surface
                .backing_store_painter
                .as_ref()
                .map(|p| p.composition_mode),
            Some(CompositionMode::Source)
        );

        surface.update_sizes();
        assert!(surface.render());

        let bs = surface.backing_store.as_ref().expect("backing store");
        assert_eq!(bs.size, Size::new(600, 450));
        assert_eq!(bs.flush_count, 1);
        assert_eq!(surface.ui_window.frame_swapped_count, 1);
        assert_eq!(surface.signals.updated_count, 1);
    }

    #[test]
    fn input_method_query_remaps_rects_and_cursor_to_scene_and_render_control_zeroes_offset() {
        let env = PlatformEnvironment::default();
        let mut surface = CompositorX11UISurface::new(55, &env);

        let mut focus_item = QuickItem::new(200);
        focus_item.scene_origin = PointF::new(100.0, 50.0);
        surface.ui_window.focus_object = Some(focus_item);

        let mut query = InputMethodQueryEvent::new(vec![
            InputMethodQuery::CursorRectangle,
            InputMethodQuery::CursorPosition,
        ]);
        query.set_value(
            InputMethodQuery::CursorRectangle,
            InputMethodValue::Rect(RectF::new(10.0, 20.0, 4.0, 16.0)),
        );
        query.set_value(
            InputMethodQuery::CursorPosition,
            InputMethodValue::Point(PointF::new(12.0, 28.0)),
        );

        let mut ev = UiEvent::InputMethodQuery(query);
        assert!(surface.event_filter(&mut ev));

        if let UiEvent::InputMethodQuery(remapped) = ev {
            assert_eq!(
                remapped.value(InputMethodQuery::CursorRectangle),
                Some(&InputMethodValue::Rect(RectF::new(110.0, 70.0, 4.0, 16.0)))
            );
            assert_eq!(
                remapped.value(InputMethodQuery::CursorPosition),
                Some(&InputMethodValue::Point(PointF::new(112.0, 78.0)))
            );
        } else {
            panic!("expected InputMethodQuery event");
        }

        let mut offset = Point::new(99, -42);
        assert_eq!(surface.ui_render_control.render_window(Some(&mut offset)), 55);
        assert_eq!(offset, Point::new(0, 0));
    }

    #[test]
    fn overlay_forwarding_mouse_scene_pos_and_expose_signals() {
        let env = PlatformEnvironment::default();
        let mut surface = CompositorX11UISurface::new(77, &env);
        surface.ui_window.overlay_item = Some(QuickItem::new(300));

        let mut mouse = UiEvent::MouseButtonPress(MouseEventData {
            local_pos: PointF::new(24.0, 36.0),
            scene_pos: PointF::new(0.0, 0.0),
            global_pos: PointF::new(524.0, 536.0),
            button: 1,
            buttons: 1,
            modifiers: 0,
            source: 0,
        });
        assert!(surface.event_filter(&mut mouse));

        let overlay = surface.ui_window.overlay_item.as_ref().expect("overlay");
        assert_eq!(overlay.received_events, vec![UiEventKind::MouseButtonPress]);

        match surface.ui_window.received_events.last() {
            Some(UiEvent::MouseButtonPress(forwarded)) => {
                assert_eq!(forwarded.scene_pos, PointF::new(24.0, 36.0));
                assert_eq!(forwarded.global_pos, PointF::new(524.0, 536.0));
            }
            other => panic!("unexpected forwarded event: {other:?}"),
        }

        surface.expose_event();
        assert!(surface.ui_render_control.initialized);
        assert_eq!(surface.signals.request_pixmap_reset_count, 1);
        assert_eq!(surface.signals.request_update_count, 1);

        surface.handle_screen_change();
        assert_eq!(surface.signals.request_pixmap_reset_count, 2);
        assert_eq!(surface.signals.request_update_count, 2);
    }
}
