//! Pure-Rust port of `videolan/vlc` header
//! `modules/gui/qt/maininterface/compositor_x11_uisurface.hpp`.
//!
//! Upstream provenance:
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - Licensed under the GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later version
//!   (GPL-2.0-or-later / LGPL-2.1-or-later compatible upstream VLC module interface).
//!
//! This module models `vlc::CompositorX11RenderControl`, the `QmlUISurface` contract from
//! `vlc::CompositorVideo::QmlUISurface`, and `vlc::CompositorX11UISurface`, including its
//! OpenGL FBO / software backing-store dual backend, XWayland NVIDIA single-buffer
//! workaround, DPR-scaled sizing, offscreen window forwarding, and Qt signal/event flows.

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::HashSet;

/// Default OpenGL depth buffer bit width requested for Qt Quick rendering.
pub const DEFAULT_DEPTH_BUFFER_SIZE: u8 = 16;
/// Default OpenGL stencil buffer bit width requested for Qt Quick rendering.
pub const DEFAULT_STENCIL_BUFFER_SIZE: u8 = 8;
/// Default OpenGL alpha channel bit width requested for Qt Quick rendering.
pub const DEFAULT_ALPHA_BUFFER_SIZE: u8 = 8;
/// Default swap interval (`0` disables vsync throttling on the offscreen UI surface).
pub const DEFAULT_SWAP_INTERVAL: u32 = 0;
/// OpenGL vendor string that triggers the XWayland single-buffer workaround.
pub const NVIDIA_GL_VENDOR: &str = "NVIDIA Corporation";

/// Surface backing mode (`QWindow::SurfaceType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SurfaceType {
    #[default]
    RasterSurface,
    OpenGLSurface,
}

/// OpenGL swap behavior (`QSurfaceFormat::SwapBehavior`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SwapBehavior {
    #[default]
    DefaultSwapBehavior,
    SingleBuffer,
    DoubleBuffer,
    TripleBuffer,
}

/// Surface pixel and buffer format (`QSurfaceFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SurfaceFormat {
    pub depth_buffer_size: u8,
    pub stencil_buffer_size: u8,
    pub alpha_buffer_size: u8,
    pub swap_interval: u32,
    pub swap_behavior: SwapBehavior,
}

impl Default for SurfaceFormat {
    fn default() -> Self {
        Self {
            depth_buffer_size: DEFAULT_DEPTH_BUFFER_SIZE,
            stencil_buffer_size: DEFAULT_STENCIL_BUFFER_SIZE,
            alpha_buffer_size: DEFAULT_ALPHA_BUFFER_SIZE,
            swap_interval: DEFAULT_SWAP_INTERVAL,
            swap_behavior: SwapBehavior::DefaultSwapBehavior,
        }
    }
}

/// Integer 2D size (`QSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SurfaceSize {
    pub width: u32,
    pub height: u32,
}

impl SurfaceSize {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// Scales logical dimensions by `dpr` (`size() * devicePixelRatio()`), clamping negatives to 0.
    pub fn scaled(self, dpr: f64) -> Self {
        let factor = if dpr.is_finite() && dpr > 0.0 { dpr } else { 1.0 };
        Self {
            width: ((self.width as f64) * factor).round().max(0.0) as u32,
            height: ((self.height as f64) * factor).round().max(0.0) as u32,
        }
    }

    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }
}

/// Integer 2D point (`QPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SurfacePoint {
    pub x: i32,
    pub y: i32,
}

impl SurfacePoint {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Floating-point 2D point (`QPointF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SurfacePointF {
    pub x: f64,
    pub y: f64,
}

impl SurfacePointF {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Floating-point 2D rectangle (`QRectF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SurfaceRectF {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl SurfaceRectF {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Screen descriptor (`QScreen` metadata relevant to DPR and surface attachment).
#[derive(Debug, Clone, PartialEq)]
pub struct ScreenInfo {
    pub id: u32,
    pub device_pixel_ratio: f64,
}

impl Default for ScreenInfo {
    fn default() -> Self {
        Self {
            id: 0,
            device_pixel_ratio: 1.0,
        }
    }
}

/// Lightweight handle describing the host `QWindow` passed to the compositor surface.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WindowRef {
    pub id: u64,
    pub visible: bool,
    pub global_origin: SurfacePoint,
    pub focus_object_id: Option<u64>,
    pub event_filter_installed: bool,
}

impl WindowRef {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            visible: false,
            global_origin: SurfacePoint::default(),
            focus_object_id: None,
            event_filter_installed: false,
        }
    }
}

/// Minimal representation of a `QQuickItem` hosted in the QML scene.
#[derive(Debug, Clone, PartialEq)]
pub struct QuickItem {
    pub id: u64,
    pub size: SurfaceSize,
    pub active_focus: bool,
    pub visible: bool,
    pub parent_id: Option<u64>,
    pub scene_offset: SurfacePointF,
}

impl QuickItem {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            size: SurfaceSize::default(),
            active_focus: false,
            visible: true,
            parent_id: None,
            scene_offset: SurfacePointF::default(),
        }
    }

    pub fn map_to_scene(&self, pt: SurfacePointF) -> SurfacePointF {
        SurfacePointF::new(pt.x + self.scene_offset.x, pt.y + self.scene_offset.y)
    }

    pub fn map_rect_to_scene(&self, rect: SurfaceRectF) -> SurfaceRectF {
        SurfaceRectF::new(
            rect.x + self.scene_offset.x,
            rect.y + self.scene_offset.y,
            rect.width,
            rect.height,
        )
    }
}

/// Input-method query payload remapped by `eventFilter` for `QEvent::InputMethodQuery`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputMethodQueryData {
    pub cursor_rect: Option<SurfaceRectF>,
    pub anchor_rect: Option<SurfaceRectF>,
    pub input_item_clip_rect: Option<SurfaceRectF>,
    pub cursor_position: Option<SurfacePointF>,
}

/// Qt events handled by `CompositorX11UISurface::event`, `eventFilter`, and `handleWindowEvent`.
#[derive(Debug, Clone, PartialEq)]
pub enum SurfaceEvent {
    UpdateRequest,
    Move { global_pos: SurfacePoint },
    Resize { size: SurfaceSize },
    Expose { exposed: bool },
    WindowActivate,
    WindowDeactivate,
    Leave,
    Enter {
        position: SurfacePointF,
        scene_position: SurfacePointF,
        global_position: SurfacePointF,
        accepted: bool,
    },
    FocusAboutToChange,
    FocusIn,
    FocusOut,
    Show,
    Hide,
    TouchBegin,
    TouchCancel,
    TouchEnd,
    MouseButtonPress,
    MouseButtonDblClick,
    MouseButtonRelease,
    MouseMove,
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
    InputMethod,
    InputMethodQuery(InputMethodQueryData),
    ScreenChangeInternal { screen_id: u32, dpr: f64 },
}

/// Signals emitted by `CompositorX11UISurface` (matching `signals:` in the header).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum UiSurfaceSignal {
    BeforeRendering,
    AfterRendering,
    SizeChanged(SurfaceSize),
    Updated,
    RequestPixmapReset,
    RequestUpdate,
    FrameSwapped,
    FocusObjectChanged(Option<u64>),
}

/// Render control matching `vlc::CompositorX11RenderControl : public QQuickRenderControl`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CompositorX11RenderControl {
    window: Option<u64>,
    parent_id: Option<u64>,
    initialized: bool,
    frame_active: bool,
    polish_count: u64,
    sync_count: u64,
    render_count: u64,
}

impl CompositorX11RenderControl {
    /// Constructs a render control bound to `window` (and optional `parent_id`).
    pub fn new(window: Option<u64>, parent_id: Option<u64>) -> Self {
        Self {
            window,
            parent_id,
            initialized: false,
            frame_active: false,
            polish_count: 0,
            sync_count: 0,
            render_count: 0,
        }
    }

    /// Mirrors `QWindow *renderWindow(QPoint *offset) override`.
    /// When `offset` is `Some`, writes `SurfacePoint::new(0, 0)` and returns the bound window id.
    pub fn render_window(&self, offset: Option<&mut SurfacePoint>) -> Option<u64> {
        if let Some(out_offset) = offset {
            *out_offset = SurfacePoint::new(0, 0);
        }
        self.window
    }

    pub fn parent_id(&self) -> Option<u64> {
        self.parent_id
    }

    pub fn initialize(&mut self) {
        self.initialized = true;
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    pub fn begin_frame(&mut self) {
        self.frame_active = true;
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
        self.frame_active = false;
    }

    pub fn render_count(&self) -> u64 {
        self.render_count
    }
}

/// Offscreen QQuickWindow state (`CompositorOffscreenWindow* m_uiWindow`).
#[derive(Debug, Clone, PartialEq)]
pub struct OffscreenWindow {
    pub size: SurfaceSize,
    pub position: SurfacePoint,
    pub default_alpha_buffer: bool,
    pub format: SurfaceFormat,
    pub transparent_color: bool,
    pub pseudo_visible: bool,
    pub screen_id: u32,
    pub content_item_id: u64,
    pub render_target_texture_id: Option<u32>,
    pub render_target_size: SurfaceSize,
    pub graphics_device_attached: bool,
    pub frame_swapped_count: u64,
    pub delivered_events: Vec<String>,
}

impl OffscreenWindow {
    pub fn new(format: SurfaceFormat, screen_id: u32) -> Self {
        Self {
            size: SurfaceSize::default(),
            position: SurfacePoint::default(),
            default_alpha_buffer: true,
            format,
            transparent_color: true,
            pseudo_visible: false,
            screen_id,
            content_item_id: 1,
            render_target_texture_id: None,
            render_target_size: SurfaceSize::default(),
            graphics_device_attached: false,
            frame_swapped_count: 0,
            delivered_events: Vec::new(),
        }
    }

    pub fn set_pseudo_visible(&mut self, visible: bool) {
        self.pseudo_visible = visible;
    }

    pub fn resize(&mut self, size: SurfaceSize) {
        self.size = size;
    }

    pub fn set_position(&mut self, pos: SurfacePoint) {
        self.position = pos;
    }

    pub fn set_render_target(&mut self, texture_id: u32, size: SurfaceSize) {
        self.render_target_texture_id = Some(texture_id);
        self.render_target_size = size;
    }
}

/// Minimal `QQmlEngine` model (`QQmlEngine* m_qmlEngine`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QmlEngineState {
    pub incubation_controller_attached: bool,
}

/// OpenGL context state (`QOpenGLContext* m_context`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GlContextState {
    pub screen_id: u32,
    pub format: SurfaceFormat,
    pub is_current: bool,
    pub vendor: String,
    next_texture_id: u32,
    next_fbo_id: u32,
    allocated_textures: HashSet<u32>,
    allocated_fbos: HashSet<u32>,
    pub blit_count: u64,
    pub swap_count: u64,
}

impl GlContextState {
    pub fn new(screen_id: u32, format: SurfaceFormat, vendor: impl Into<String>) -> Self {
        Self {
            screen_id,
            format,
            is_current: false,
            vendor: vendor.into(),
            next_texture_id: 1,
            next_fbo_id: 1,
            allocated_textures: HashSet::new(),
            allocated_fbos: HashSet::new(),
            blit_count: 0,
            swap_count: 0,
        }
    }

    pub fn make_current(&mut self) -> bool {
        self.is_current = true;
        true
    }

    pub fn done_current(&mut self) {
        self.is_current = false;
    }

    pub fn gen_texture(&mut self) -> u32 {
        let id = self.next_texture_id;
        self.next_texture_id = self.next_texture_id.saturating_add(1);
        self.allocated_textures.insert(id);
        id
    }

    pub fn delete_texture(&mut self, id: u32) {
        self.allocated_textures.remove(&id);
    }

    pub fn gen_framebuffer(&mut self) -> u32 {
        let id = self.next_fbo_id;
        self.next_fbo_id = self.next_fbo_id.saturating_add(1);
        self.allocated_fbos.insert(id);
        id
    }

    pub fn delete_framebuffer(&mut self, id: u32) {
        self.allocated_fbos.remove(&id);
    }

    pub fn has_texture(&self, id: u32) -> bool {
        self.allocated_textures.contains(&id)
    }

    pub fn has_framebuffer(&self, id: u32) -> bool {
        self.allocated_fbos.contains(&id)
    }
}

/// Software fallback backing-store state (`QBackingStore*` + `QPainter*`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BackingStoreState {
    pub size: SurfaceSize,
    pub painting: bool,
    pub flushed_count: u64,
}

/// Trait mirroring `vlc::CompositorVideo::QmlUISurface` from `compositor.hpp`.
pub trait QmlUISurface {
    fn set_content(&mut self, root_item: QuickItem) -> VlcResult<()>;
    fn engine(&self) -> Option<&QmlEngineState>;
    fn active_focus_item(&self) -> Option<&QuickItem>;
}

/// Offscreen X11 QML UI surface (`vlc::CompositorX11UISurface`).
#[derive(Debug, Clone, PartialEq)]
pub struct CompositorX11UISurface {
    root_item: Option<QuickItem>,
    context: Option<GlContextState>,
    backing_store: Option<BackingStoreState>,
    backing_store_painter_active: bool,
    ui_window: OffscreenWindow,
    qml_engine: Option<QmlEngineState>,
    render_window: WindowRef,
    ui_render_control: CompositorX11RenderControl,
    onscreen_size: SurfaceSize,
    texture_id: u32,
    dpr: f64,
    initialized: bool,
    fbo_id: u32,

    surface_type: SurfaceType,
    format: SurfaceFormat,
    size: SurfaceSize,
    exposed: bool,
    screen: ScreenInfo,
    overlay_visible: bool,
    emitted_signals: Vec<UiSurfaceSignal>,
}

impl CompositorX11UISurface {
    /// Creates a new `CompositorX11UISurface` bound to `window` and optional `screen`.
    ///
    /// Mirrors `CompositorX11UISurface::CompositorX11UISurface(QWindow* window, QScreen* screen)`:
    /// - When `use_software_backend` is `false`, configures `SurfaceType::OpenGLSurface`,
    ///   16-bit depth, 8-bit stencil, 8-bit alpha, swap interval 0, `SingleBuffer`,
    ///   applies the XWayland NVIDIA workaround when applicable, and creates an OpenGL context.
    /// - When `use_software_backend` is `true`, initializes `BackingStoreState` and `QPainter` mode.
    pub fn new(
        mut window: WindowRef,
        screen: Option<ScreenInfo>,
        use_software_backend: bool,
        is_xwayland: bool,
        gl_vendor: Option<&str>,
    ) -> Self {
        let screen = screen.unwrap_or_default();
        let mut format = SurfaceFormat::default();
        let mut surface_type = SurfaceType::RasterSurface;
        let mut context = None;
        let mut backing_store = None;
        let mut backing_store_painter_active = false;

        if !use_software_backend {
            surface_type = SurfaceType::OpenGLSurface;
            format.depth_buffer_size = DEFAULT_DEPTH_BUFFER_SIZE;
            format.stencil_buffer_size = DEFAULT_STENCIL_BUFFER_SIZE;
            format.alpha_buffer_size = DEFAULT_ALPHA_BUFFER_SIZE;
            format.swap_interval = DEFAULT_SWAP_INTERVAL;
            format.swap_behavior = SwapBehavior::SingleBuffer;

            if is_xwayland {
                Self::apply_nvidia_workaround(&mut format, gl_vendor);
            }

            context = Some(GlContextState::new(
                screen.id,
                format,
                gl_vendor.unwrap_or("Mesa/Generic"),
            ));
        } else {
            backing_store = Some(BackingStoreState::default());
            backing_store_painter_active = true;
        }

        let ui_render_control = CompositorX11RenderControl::new(Some(window.id), None);
        let mut ui_window = OffscreenWindow::new(format, screen.id);
        let qml_engine = Some(QmlEngineState {
            incubation_controller_attached: true,
        });

        window.event_filter_installed = true;
        if window.visible {
            ui_window.set_pseudo_visible(true);
        }

        Self {
            root_item: None,
            context,
            backing_store,
            backing_store_painter_active,
            ui_window,
            qml_engine,
            render_window: window,
            ui_render_control,
            onscreen_size: SurfaceSize::default(),
            texture_id: 0,
            dpr: screen.device_pixel_ratio,
            initialized: false,
            fbo_id: 0,
            surface_type,
            format,
            size: SurfaceSize::default(),
            exposed: false,
            screen,
            overlay_visible: false,
            emitted_signals: Vec::new(),
        }
    }

    /// Convenience constructor using OpenGL backend, default screen, and non-XWayland defaults.
    pub fn new_default(window: WindowRef) -> Self {
        Self::new(window, None, false, false, None)
    }

    /// Applies the NVIDIA XWayland workaround (`applyNvidiaWorkaround`):
    /// resets `SwapBehavior::SingleBuffer` to `SwapBehavior::DefaultSwapBehavior`
    /// when the OpenGL vendor is `"NVIDIA Corporation"`.
    pub fn apply_nvidia_workaround(format: &mut SurfaceFormat, gl_vendor: Option<&str>) {
        if gl_vendor == Some(NVIDIA_GL_VENDOR) {
            format.swap_behavior = SwapBehavior::DefaultSwapBehavior;
        }
    }

    /// Mirrors `~CompositorX11UISurface()` cleanup in deterministic safe Rust.
    pub fn close_and_cleanup(&mut self) {
        self.render_window.event_filter_installed = false;
        self.root_item = None;

        if let Some(ctx) = self.context.as_mut() {
            let _ = ctx.make_current();
        }
        if self.context.is_some() {
            self.destroy_fbo();
            if let Some(ctx) = self.context.as_mut() {
                ctx.done_current();
            }
        }

        self.context = None;
        self.qml_engine = None;
        self.backing_store_painter_active = false;
        self.initialized = false;
    }

    /// Mirrors `setContent(QQuickItem* rootItem) override`.
    pub fn set_content(&mut self, mut root_item: QuickItem) -> VlcResult<()> {
        root_item.parent_id = Some(self.ui_window.content_item_id);
        root_item.size = self.size;
        root_item.active_focus = true;

        self.root_item = Some(root_item);

        if let Some(ctx) = self.context.as_mut() {
            if !ctx.make_current() {
                return Err(VlcError::Generic(
                    "failed to make OpenGL context current during set_content".to_owned(),
                ));
            }
            self.ui_window.graphics_device_attached = true;
            self.ui_render_control.initialize();
            self.create_fbo()?;
            if let Some(ctx) = self.context.as_mut() {
                ctx.done_current();
            }
        }

        self.initialized = true;
        Ok(())
    }

    /// Mirrors `QQmlEngine* engine() const override`.
    pub fn engine(&self) -> Option<&QmlEngineState> {
        self.qml_engine.as_ref()
    }

    /// Mirrors `QQuickItem* activeFocusItem() const override`.
    pub fn active_focus_item(&self) -> Option<&QuickItem> {
        self.root_item.as_ref().filter(|item| item.active_focus)
    }

    /// Mirrors `QQuickWindow* getOffscreenWindow() const`.
    pub fn get_offscreen_window(&self) -> &OffscreenWindow {
        &self.ui_window
    }

    /// Mirrors `createFbo()`. Assumes an OpenGL context is present and current.
    pub fn create_fbo(&mut self) -> VlcResult<()> {
        let fbo_size = self.size.scaled(self.screen.device_pixel_ratio);
        let ctx = self
            .context
            .as_mut()
            .ok_or_else(|| VlcError::Unsupported("no OpenGL context on software surface".to_owned()))?;

        self.dpr = self.screen.device_pixel_ratio;
        let tex_id = ctx.gen_texture();
        let fbo_id = ctx.gen_framebuffer();

        self.texture_id = tex_id;
        self.fbo_id = fbo_id;
        self.ui_window.set_render_target(tex_id, fbo_size);
        self.emitted_signals
            .push(UiSurfaceSignal::SizeChanged(fbo_size));
        Ok(())
    }

    /// Mirrors `destroyFbo()`.
    pub fn destroy_fbo(&mut self) {
        if let Some(ctx) = self.context.as_mut() {
            if self.texture_id != 0 {
                ctx.delete_texture(self.texture_id);
                self.texture_id = 0;
            }
            if self.fbo_id != 0 {
                ctx.delete_framebuffer(self.fbo_id);
                self.fbo_id = 0;
            }
        } else {
            self.texture_id = 0;
            self.fbo_id = 0;
        }
    }

    /// Mirrors `bool resizeFbo()`.
    pub fn resize_fbo(&mut self) -> bool {
        if self.root_item.is_none() {
            return false;
        }
        let made_current = self
            .context
            .as_mut()
            .map(GlContextState::make_current)
            .unwrap_or(false);
        if !made_current {
            return false;
        }

        self.destroy_fbo();
        if self.create_fbo().is_err() {
            if let Some(ctx) = self.context.as_mut() {
                ctx.done_current();
            }
            return false;
        }
        if let Some(ctx) = self.context.as_mut() {
            ctx.done_current();
        }
        self.update_sizes();
        self.render();
        true
    }

    /// Mirrors `virtual bool render()`.
    pub fn render(&mut self) -> bool {
        if !self.exposed {
            return false;
        }

        if let Some(ctx) = self.context.as_mut() {
            if !ctx.make_current() {
                return false;
            }
            self.ui_render_control.begin_frame();
        }

        self.emitted_signals.push(UiSurfaceSignal::BeforeRendering);
        self.ui_render_control.polish_items();
        self.ui_render_control.sync();
        self.ui_render_control.render();
        self.emitted_signals.push(UiSurfaceSignal::AfterRendering);

        if let Some(ctx) = self.context.as_mut() {
            self.ui_render_control.end_frame();
            ctx.blit_count = ctx.blit_count.saturating_add(1);
            ctx.swap_count = ctx.swap_count.saturating_add(1);
            ctx.done_current();
        } else if let Some(bs) = self.backing_store.as_mut() {
            bs.painting = true;
            bs.painting = false;
            bs.flushed_count = bs.flushed_count.saturating_add(1);
        }

        self.ui_window.frame_swapped_count = self.ui_window.frame_swapped_count.saturating_add(1);
        self.emitted_signals.push(UiSurfaceSignal::FrameSwapped);
        self.emitted_signals.push(UiSurfaceSignal::Updated);
        true
    }

    /// Mirrors `void updateSizes()`.
    pub fn update_sizes(&mut self) {
        let dpr = self.screen.device_pixel_ratio;
        let window_size = self.size;
        self.onscreen_size = window_size.scaled(dpr);

        if let Some(bs) = self.backing_store.as_mut() {
            bs.size = self.onscreen_size;
        }
        if let Some(root) = self.root_item.as_mut() {
            root.size = window_size;
        }
        self.ui_window.resize(window_size);
    }

    /// Mirrors `bool event(QEvent* event) override`.
    pub fn event(&mut self, event: &mut SurfaceEvent) -> bool {
        match event {
            SurfaceEvent::UpdateRequest => {
                self.render();
                true
            }
            _ => false,
        }
    }

    /// Mirrors `bool handleWindowEvent(QEvent* event)`.
    pub fn handle_window_event(&mut self, event: &mut SurfaceEvent) -> bool {
        self.event_filter(self.render_window.id, event)
    }

    /// Mirrors `bool eventFilter(QObject* object, QEvent* event) override`.
    pub fn event_filter(&mut self, _object_id: u64, event: &mut SurfaceEvent) -> bool {
        match event {
            SurfaceEvent::TouchBegin
            | SurfaceEvent::TouchCancel
            | SurfaceEvent::TouchEnd
            | SurfaceEvent::MouseButtonPress
            | SurfaceEvent::MouseButtonDblClick
            | SurfaceEvent::MouseButtonRelease => {
                if self.overlay_visible {
                    self.ui_window
                        .delivered_events
                        .push("overlay_pointer".to_owned());
                }
            }
            _ => {}
        }

        match event {
            SurfaceEvent::Move { global_pos } => {
                if self.ui_window.position != *global_pos {
                    self.ui_window.set_position(*global_pos);
                }
                false
            }
            SurfaceEvent::Resize { size } => {
                self.ui_window.resize(*size);
                self.size = *size;
                if self.context.is_some() {
                    self.resize_fbo();
                }
                self.update_sizes();
                false
            }
            SurfaceEvent::WindowActivate
            | SurfaceEvent::WindowDeactivate
            | SurfaceEvent::Leave => {
                self.ui_window
                    .delivered_events
                    .push("window_activation_or_leave".to_owned());
                true
            }
            SurfaceEvent::Enter { accepted, .. } => {
                *accepted = true;
                self.ui_window.delivered_events.push("enter".to_owned());
                true
            }
            SurfaceEvent::FocusAboutToChange | SurfaceEvent::FocusIn | SurfaceEvent::FocusOut => {
                self.ui_window.delivered_events.push("focus".to_owned());
                true
            }
            SurfaceEvent::Show => {
                self.ui_window.set_pseudo_visible(true);
                false
            }
            SurfaceEvent::Hide => {
                self.ui_window.set_pseudo_visible(false);
                false
            }
            SurfaceEvent::InputMethod => {
                self.ui_window
                    .delivered_events
                    .push("input_method".to_owned());
                true
            }
            SurfaceEvent::InputMethodQuery(query) => {
                if let Some(item) = self.active_focus_item() {
                    if let Some(r) = query.cursor_rect.as_mut() {
                        *r = item.map_rect_to_scene(*r);
                    }
                    if let Some(r) = query.anchor_rect.as_mut() {
                        *r = item.map_rect_to_scene(*r);
                    }
                    if let Some(r) = query.input_item_clip_rect.as_mut() {
                        *r = item.map_rect_to_scene(*r);
                    }
                    if let Some(p) = query.cursor_position.as_mut() {
                        *p = item.map_to_scene(*p);
                    }
                }
                self.ui_window
                    .delivered_events
                    .push("input_method_query".to_owned());
                true
            }
            SurfaceEvent::MouseButtonPress
            | SurfaceEvent::MouseButtonRelease
            | SurfaceEvent::MouseButtonDblClick
            | SurfaceEvent::MouseMove => {
                self.ui_window.delivered_events.push("mouse".to_owned());
                true
            }
            SurfaceEvent::Wheel
            | SurfaceEvent::HoverEnter
            | SurfaceEvent::HoverLeave
            | SurfaceEvent::HoverMove
            | SurfaceEvent::DragEnter
            | SurfaceEvent::DragMove
            | SurfaceEvent::DragLeave
            | SurfaceEvent::DragResponse
            | SurfaceEvent::Drop
            | SurfaceEvent::KeyPress
            | SurfaceEvent::KeyRelease => {
                self.ui_window
                    .delivered_events
                    .push("input_or_dnd".to_owned());
                true
            }
            SurfaceEvent::ScreenChangeInternal { screen_id, dpr } => {
                self.screen.id = *screen_id;
                if *dpr > 0.0 && dpr.is_finite() {
                    self.screen.device_pixel_ratio = *dpr;
                }
                self.ui_window.screen_id = *screen_id;
                false
            }
            SurfaceEvent::UpdateRequest
            | SurfaceEvent::Expose { .. }
            | SurfaceEvent::TouchBegin
            | SurfaceEvent::TouchCancel
            | SurfaceEvent::TouchEnd => false,
        }
    }

    /// Mirrors `void resizeEvent(QResizeEvent*) override`.
    pub fn resize_event(&mut self, new_size: SurfaceSize) {
        self.size = new_size;
        if self.onscreen_size != self.size.scaled(self.screen.device_pixel_ratio) {
            if self.context.is_some() {
                self.resize_fbo();
            }
            self.update_sizes();
        }
    }

    /// Mirrors `void exposeEvent(QExposeEvent*) override`.
    pub fn expose_event(&mut self, exposed: bool) {
        self.exposed = exposed;
        if self.exposed {
            if self.backing_store.is_none() && !self.initialized {
                self.ui_render_control.initialize();
            }
            self.emitted_signals
                .push(UiSurfaceSignal::RequestPixmapReset);
            self.emitted_signals.push(UiSurfaceSignal::RequestUpdate);
        }
    }

    /// Mirrors `void handleScreenChange()`.
    pub fn handle_screen_change(&mut self, new_dpr: Option<f64>) {
        if let Some(dpr) = new_dpr {
            if dpr.is_finite() && dpr > 0.0 {
                self.screen.device_pixel_ratio = dpr;
            }
        }
        self.emitted_signals
            .push(UiSurfaceSignal::RequestPixmapReset);
        self.emitted_signals.push(UiSurfaceSignal::RequestUpdate);
    }

    /// Mirrors `void forwardFocusObjectChanged(QObject* focusObject)`.
    pub fn forward_focus_object_changed(&mut self, focus_object: Option<u64>) {
        self.render_window.focus_object_id = focus_object;
        self.emitted_signals
            .push(UiSurfaceSignal::FocusObjectChanged(focus_object));
    }

    pub fn set_overlay_visible(&mut self, visible: bool) {
        self.overlay_visible = visible;
    }

    pub fn surface_type(&self) -> SurfaceType {
        self.surface_type
    }

    pub fn format(&self) -> SurfaceFormat {
        self.format
    }

    pub fn size(&self) -> SurfaceSize {
        self.size
    }

    pub fn onscreen_size(&self) -> SurfaceSize {
        self.onscreen_size
    }

    pub fn texture_id(&self) -> u32 {
        self.texture_id
    }

    pub fn fbo_id(&self) -> u32 {
        self.fbo_id
    }

    pub fn dpr(&self) -> f64 {
        self.dpr
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    pub fn is_exposed(&self) -> bool {
        self.exposed
    }

    pub fn render_control(&self) -> &CompositorX11RenderControl {
        &self.ui_render_control
    }

    pub fn render_window_ref(&self) -> &WindowRef {
        &self.render_window
    }

    pub fn emitted_signals(&self) -> &[UiSurfaceSignal] {
        &self.emitted_signals
    }

    pub fn drain_signals(&mut self) -> Vec<UiSurfaceSignal> {
        std::mem::take(&mut self.emitted_signals)
    }

    pub fn has_gl_context(&self) -> bool {
        self.context.is_some()
    }

    pub fn has_backing_store(&self) -> bool {
        self.backing_store.is_some()
    }
}

impl QmlUISurface for CompositorX11UISurface {
    fn set_content(&mut self, root_item: QuickItem) -> VlcResult<()> {
        CompositorX11UISurface::set_content(self, root_item)
    }

    fn engine(&self) -> Option<&QmlEngineState> {
        CompositorX11UISurface::engine(self)
    }

    fn active_focus_item(&self) -> Option<&QuickItem> {
        CompositorX11UISurface::active_focus_item(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_control_reports_window_and_zero_offset() {
        let rc = CompositorX11RenderControl::new(Some(42), Some(7));
        let mut offset = SurfacePoint::new(99, -15);
        let win = rc.render_window(Some(&mut offset));
        assert_eq!(win, Some(42));
        assert_eq!(offset, SurfacePoint::new(0, 0));
        assert_eq!(rc.parent_id(), Some(7));
    }

    #[test]
    fn nvidia_xwayland_workaround_resets_single_buffer() {
        let win = WindowRef::new(1);
        let surface = CompositorX11UISurface::new(
            win.clone(),
            None,
            false,
            true,
            Some(NVIDIA_GL_VENDOR),
        );
        assert_eq!(surface.surface_type(), SurfaceType::OpenGLSurface);
        assert_eq!(surface.format().swap_behavior, SwapBehavior::DefaultSwapBehavior);
        assert_eq!(surface.format().depth_buffer_size, 16);
        assert_eq!(surface.format().stencil_buffer_size, 8);
        assert_eq!(surface.format().alpha_buffer_size, 8);

        let non_nvidia = CompositorX11UISurface::new(win, None, false, true, Some("AMD"));
        assert_eq!(non_nvidia.format().swap_behavior, SwapBehavior::SingleBuffer);
    }

    #[test]
    fn gl_lifecycle_create_resize_render_and_cleanup() {
        let mut win = WindowRef::new(10);
        win.visible = true;
        let screen = ScreenInfo {
            id: 2,
            device_pixel_ratio: 2.0,
        };
        let mut surface = CompositorX11UISurface::new(win, Some(screen), false, false, None);
        assert!(surface.get_offscreen_window().pseudo_visible);
        assert!(surface.render_window_ref().event_filter_installed);

        // Not exposed yet => render returns false.
        assert!(!surface.render());

        surface.resize_event(SurfaceSize::new(800, 600));
        surface
            .set_content(QuickItem::new(99))
            .expect("set_content should succeed");
        assert!(surface.is_initialized());
        assert_ne!(surface.texture_id(), 0);
        assert_ne!(surface.fbo_id(), 0);
        assert_eq!(surface.onscreen_size(), SurfaceSize::new(1600, 1200));

        surface.expose_event(true);
        assert!(surface.render());
        assert_eq!(surface.render_control().render_count(), 1);
        assert!(surface
            .emitted_signals()
            .contains(&UiSurfaceSignal::Updated));

        // Resize recreates FBO with updated DPR-scaled size.
        let prev_fbo = surface.fbo_id();
        let mut resize_ev = SurfaceEvent::Resize {
            size: SurfaceSize::new(1024, 768),
        };
        surface.handle_window_event(&mut resize_ev);
        assert_ne!(surface.fbo_id(), prev_fbo);
        assert_eq!(surface.onscreen_size(), SurfaceSize::new(2048, 1536));

        surface.close_and_cleanup();
        assert_eq!(surface.texture_id(), 0);
        assert_eq!(surface.fbo_id(), 0);
        assert!(!surface.render_window_ref().event_filter_installed);
    }

    #[test]
    fn software_backend_and_input_method_remapping() {
        let win = WindowRef::new(5);
        let mut surface = CompositorX11UISurface::new(win, None, true, false, None);
        assert!(surface.has_backing_store());
        assert!(!surface.has_gl_context());
        assert_eq!(surface.surface_type(), SurfaceType::RasterSurface);

        let mut item = QuickItem::new(3);
        item.scene_offset = SurfacePointF::new(12.0, 24.0);
        surface.set_content(item).expect("software set_content");
        assert_eq!(surface.active_focus_item().map(|i| i.id), Some(3));

        let mut im_query = SurfaceEvent::InputMethodQuery(InputMethodQueryData {
            cursor_rect: Some(SurfaceRectF::new(1.0, 2.0, 10.0, 20.0)),
            anchor_rect: None,
            input_item_clip_rect: None,
            cursor_position: Some(SurfacePointF::new(5.0, 6.0)),
        });
        assert!(surface.event_filter(5, &mut im_query));
        if let SurfaceEvent::InputMethodQuery(data) = im_query {
            assert_eq!(
                data.cursor_rect,
                Some(SurfaceRectF::new(13.0, 26.0, 10.0, 20.0))
            );
            assert_eq!(data.cursor_position, Some(SurfacePointF::new(17.0, 30.0)));
        } else {
            panic!("expected InputMethodQuery");
        }

        surface.expose_event(true);
        assert!(surface.event(&mut SurfaceEvent::UpdateRequest));
        surface.forward_focus_object_changed(Some(77));
        assert_eq!(surface.render_window_ref().focus_object_id, Some(77));
    }
}
