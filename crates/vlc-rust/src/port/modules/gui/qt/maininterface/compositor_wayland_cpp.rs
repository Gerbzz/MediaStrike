//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_wayland.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/maininterface/compositor_wayland.cpp` (~341 LOC)
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - Upstream license: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Implements the Qt Wayland video compositor (`vlc::CompositorWayland`),
//! coordinating `QQuickView` lifecycle, `qtwayland` backend module loading,
//! DPI-aware surface positioning/resizing/rescaling, deferred surface commits,
//! frame-margin synchronization, and custom CSD window masking.

use crate::prelude::*;

/// Name of the native VLC Wayland Qt integration module (`module_need`).
pub const QT_WAYLAND_MODULE_NAME: &str = "qtwayland";

/// QPA native resource key for the Wayland display (`wl_display`, not generic `display`).
pub const WL_DISPLAY_RESOURCE_KEY: &str = "wl_display";

/// QPA native resource key for a window's Wayland `wl_surface`.
pub const WAYLAND_SURFACE_RESOURCE_KEY: &str = "surface";

/// Diagnostic message logged when `qtwayland` cannot be loaded.
pub const QT_WAYLAND_MISSING_MODULE_MSG: &str =
    "the qtwayland module is not available, wayland embedded video output will not be possible";

/// Capability flag: compositor supports Picture-in-Picture (`CompositorVideo::CAN_SHOW_PIP`).
pub const COMPOSITOR_FLAG_CAN_SHOW_PIP: u32 = 1 << 0;

/// Capability flag: compositor supports acrylic blur (`CompositorVideo::HAS_ACRYLIC`).
pub const COMPOSITOR_FLAG_HAS_ACRYLIC: u32 = 1 << 1;

/// Capability flag: compositor supports extended CSD frame (`CompositorVideo::HAS_EXTENDED_FRAME`).
pub const COMPOSITOR_FLAG_HAS_EXTENDED_FRAME: u32 = 1 << 2;

/// Bitmask of compositor capabilities (`CompositorVideo::Flags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CompositorFlags(pub u32);

impl CompositorFlags {
    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn contains(self, flag: u32) -> bool {
        (self.0 & flag) == flag
    }

    pub fn insert(&mut self, flag: u32) {
        self.0 |= flag;
    }

    pub const fn bits(self) -> u32 {
        self.0
    }
}

/// Active Qt compositor backend (`Compositor::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CompositorType {
    DummyCompositor,
    Win7Compositor,
    DirectCompositionCompositor,
    X11Compositor,
    WaylandCompositor,
    PlatformCompositor,
}

/// QML view resize policy (`QQuickView::ResizeMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ResizeMode {
    #[default]
    SizeViewToRootObject,
    SizeRootObjectToView,
}

/// Platform surface lifecycle event (`QPlatformSurfaceEvent::SurfaceEventType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SurfaceEventType {
    SurfaceCreated,
    SurfaceAboutToBeDestroyed,
}

/// Filtered Qt window events (`QEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum WindowEvent {
    PlatformSurface(SurfaceEventType),
    Other(u32),
}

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

/// Integer 2D dimensions (`QSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// Floating-point 2D dimensions (`QSizeF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SizeF {
    pub width: f64,
    pub height: f64,
}

impl SizeF {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Window margins (`QMargins`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Margins {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Margins {
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn uniform(margin: i32) -> Self {
        Self::new(margin, margin, margin, margin)
    }
}

/// Integer rectangle (`QRect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Mirrors `QRect::marginsRemoved(const QMargins&)`.
    pub const fn margins_removed(self, margins: Margins) -> Self {
        let new_x = self.x.saturating_add(margins.left);
        let new_y = self.y.saturating_add(margins.top);
        let h_trim = margins.left.saturating_add(margins.right);
        let v_trim = margins.top.saturating_add(margins.bottom);
        Self {
            x: new_x,
            y: new_y,
            width: self.width.saturating_sub(h_trim),
            height: self.height.saturating_sub(v_trim),
        }
    }
}

/// Window input/render mask (`QRegion`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum MaskRegion {
    #[default]
    Empty,
    Rect(Rect),
}

/// RGBA color (`QColor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ColorRgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl ColorRgba {
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
}

/// Video window configuration (`vlc_window_cfg_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

impl Default for VlcWindowCfg {
    fn default() -> Self {
        Self {
            is_fullscreen: false,
            is_decorated: true,
            width: 0,
            height: 0,
        }
    }
}

/// Video output window handle (`vlc_window_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcWindow {
    pub id: u64,
    pub title: String,
    pub config: VlcWindowCfg,
}

impl VlcWindow {
    pub fn new(id: u64, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            config: VlcWindowCfg::default(),
        }
    }
}

/// Destruction callback invoked when tearing down the embedded `vlc_window_t` (`VoutDestroyCb`).
pub type VoutDestroyCb = Box<dyn FnMut(&mut VlcWindow)>;

/// Native QPA platform window handle (`QPlatformWindow` / `QWaylandWindow`).
#[derive(Debug, Clone, PartialEq)]
pub struct PlatformWindow {
    pub device_pixel_ratio: f64,
    pub custom_margins: Option<Margins>,
}

impl Default for PlatformWindow {
    fn default() -> Self {
        Self {
            device_pixel_ratio: 1.0,
            custom_margins: None,
        }
    }
}

impl PlatformWindow {
    pub fn new(device_pixel_ratio: f64) -> Self {
        Self {
            device_pixel_ratio,
            custom_margins: None,
        }
    }

    pub fn set_custom_margins(&mut self, margins: Margins) {
        self.custom_margins = Some(margins);
    }
}

/// Managed Qt Quick view hosting the main QML interface (`QQuickView`).
#[derive(Debug, Clone, PartialEq)]
pub struct QuickView {
    pub resize_mode: ResizeMode,
    pub color: ColorRgba,
    pub event_filter_installed: bool,
    pub created: bool,
    pub visible: bool,
    pub source_url: Option<String>,
    pub size: Size,
    pub frame_margins: Margins,
    pub effective_dpr: f64,
    pub platform_window: Option<PlatformWindow>,
    pub mask: MaskRegion,
    pub active_focus_item: Option<u64>,
    pub mask_width_connected: bool,
    pub mask_height_connected: bool,
}

impl Default for QuickView {
    fn default() -> Self {
        Self {
            resize_mode: ResizeMode::SizeViewToRootObject,
            color: ColorRgba::TRANSPARENT,
            event_filter_installed: false,
            created: false,
            visible: false,
            source_url: None,
            size: Size::new(1280, 720),
            frame_margins: Margins::default(),
            effective_dpr: 1.0,
            platform_window: None,
            mask: MaskRegion::Empty,
            active_focus_item: None,
            mask_width_connected: false,
            mask_height_connected: false,
        }
    }
}

impl QuickView {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_resize_mode(&mut self, mode: ResizeMode) {
        self.resize_mode = mode;
    }

    pub fn set_color(&mut self, color: ColorRgba) {
        self.color = color;
    }

    pub fn install_event_filter(&mut self) {
        self.event_filter_installed = true;
    }

    pub fn create(&mut self) {
        self.created = true;
        if self.platform_window.is_none() {
            self.platform_window = Some(PlatformWindow::new(self.effective_dpr));
        }
    }

    pub fn handle(&self) -> Option<&PlatformWindow> {
        self.platform_window.as_ref()
    }

    pub fn handle_mut(&mut self) -> Option<&mut PlatformWindow> {
        self.platform_window.as_mut()
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn set_source(&mut self, url: Option<String>) {
        self.source_url = url;
    }

    pub fn set_mask(&mut self, mask: MaskRegion) {
        self.mask = mask;
    }

    pub fn frame_margins(&self) -> Margins {
        self.frame_margins
    }

    pub fn effective_device_pixel_ratio(&self) -> f64 {
        self.effective_dpr
    }
}

/// Returns the native `QPlatformWindow::devicePixelRatio()`, or `1.0` if no native handle exists.
///
/// Direct port of static `dprForWindow(QQuickWindow* window)`.
pub fn dpr_for_window(window: Option<&QuickView>) -> f64 {
    let Some(win) = window else {
        return 1.0;
    };
    let Some(native_window) = win.handle() else {
        return 1.0;
    };
    native_window.device_pixel_ratio
}

fn normalize_dpr(dpr: f64) -> f64 {
    if dpr.is_finite() && dpr > 0.0 {
        dpr
    } else {
        1.0
    }
}

/// Abstraction over `QPlatformNativeInterface`.
pub trait PlatformNativeInterface {
    fn native_resource_for_integration(&self, key: &str) -> Option<u64>;
    fn native_resource_for_window(&self, key: &str, view: &QuickView) -> Option<u64>;
}

/// Abstraction over the `qtwayland_t` vtable (`compositor_wayland_module.h`).
pub trait QtWaylandBackend {
    fn init(&mut self, display: u64) -> bool;
    fn setup_interface(&mut self, video_surface: u64, scale: f64) -> i32;
    fn setup_vout_window(&mut self, wnd: &mut VlcWindow) -> VlcResult<()>;
    fn teardown_vout_window(&mut self);
    fn enable(&mut self, cfg: &VlcWindowCfg);
    fn disable(&mut self);
    fn move_surface(&mut self, x: i32, y: i32, commit_surface: bool);
    fn resize_surface(&mut self, width: usize, height: usize, commit_surface: bool);
    fn rescale_surface(&mut self, scale: f64, commit_surface: bool);
    fn commit_surface(&mut self);
    fn close(&mut self);
}

/// Abstraction over VLC's `module_need(..., "qtwayland", ...)` loader.
pub trait WaylandModuleLoader {
    fn load_qtwayland(&mut self) -> Option<Box<dyn QtWaylandBackend>>;
}

struct WaylandImplHolder {
    backend: Box<dyn QtWaylandBackend>,
    module_loaded: bool,
}

/// Main Qt interface context metadata (`MainCtx`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MainCtx {
    pub window_extended_margin: u32,
    pub csd_border_size: i32,
    pub custom_margin_support: bool,
}

impl MainCtx {
    pub fn window_extended_margin(&self) -> u32 {
        self.window_extended_margin
    }

    pub fn csd_border_size(&self) -> i32 {
        self.csd_border_size
    }
}

/// Embedded video surface handle (`VideoSurface`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoSurface {
    pub position_invalidations: u64,
}

impl VideoSurface {
    pub fn invalidate_position(&mut self) {
        self.position_invalidations = self.position_invalidations.saturating_add(1);
    }
}

/// Provider holding the optional active `VideoSurface` (`VideoSurfaceProvider`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoSurfaceProvider {
    pub surface: Option<VideoSurface>,
}

impl VideoSurfaceProvider {
    pub fn video_surface(&self) -> Option<&VideoSurface> {
        self.surface.as_ref()
    }

    pub fn video_surface_mut(&mut self) -> Option<&mut VideoSurface> {
        self.surface.as_mut()
    }
}

/// Qt module interface context (`qt_intf_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QtIntf {
    pub error_logs: Vec<String>,
}

impl QtIntf {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.error_logs.push(msg.into());
    }
}

/// Pure-Rust port of `vlc::CompositorWayland`.
pub struct CompositorWayland {
    intf: QtIntf,
    wnd: Option<VlcWindow>,
    vout_destroy_cb: Option<VoutDestroyCb>,
    window_enabled: bool,
    gui_created: bool,
    gui_flags: CompositorFlags,
    main_ctx: Option<MainCtx>,
    qml_view: Option<QuickView>,
    frame_offset: Point,
    wayland_impl: Option<WaylandImplHolder>,
    interface_window_handler_active: bool,
    video_surface_provider: VideoSurfaceProvider,
    custom_margin_support: bool,
}

impl CompositorWayland {
    /// Constructs a new `CompositorWayland` bound to `p_intf`.
    pub fn new(intf: QtIntf) -> Self {
        Self {
            intf,
            wnd: None,
            vout_destroy_cb: None,
            window_enabled: false,
            gui_created: false,
            gui_flags: CompositorFlags::empty(),
            main_ctx: None,
            qml_view: None,
            frame_offset: Point::default(),
            wayland_impl: None,
            interface_window_handler_active: false,
            video_surface_provider: VideoSurfaceProvider::default(),
            custom_margin_support: false,
        }
    }

    /// Initializes the Wayland compositor by resolving `"wl_display"` and loading `"qtwayland"`.
    pub fn init(
        &mut self,
        platform: &dyn PlatformNativeInterface,
        loader: &mut dyn WaylandModuleLoader,
    ) -> VlcResult<()> {
        // Request "wl_display" specifically rather than generic "display" so non-Wayland QPAs fail cleanly.
        let Some(qpni_display) = platform.native_resource_for_integration(WL_DISPLAY_RESOURCE_KEY)
        else {
            return Err(VlcError::Unsupported(
                "QPA native integration does not expose wl_display".to_string(),
            ));
        };

        if self.wayland_impl.is_some() {
            return Err(VlcError::InvalidArg(
                "qtwayland implementation already initialized".to_string(),
            ));
        }

        let Some(mut backend) = loader.load_qtwayland() else {
            self.intf.msg_err(QT_WAYLAND_MISSING_MODULE_MSG);
            return Err(VlcError::NotFound(QT_WAYLAND_MODULE_NAME.to_string()));
        };

        let ok = backend.init(qpni_display);
        self.wayland_impl = Some(WaylandImplHolder {
            backend,
            module_loaded: true,
        });

        if ok {
            Ok(())
        } else {
            Err(VlcError::Generic(
                "qtwayland backend init failed".to_string(),
            ))
        }
    }

    /// Creates and configures the `QQuickView` main interface and Wayland surface integration.
    pub fn make_main_interface(
        &mut self,
        main_ctx: MainCtx,
        platform: &dyn PlatformNativeInterface,
        native_dpr: f64,
        effective_dpr: f64,
        about_to_show_callback: Option<&mut dyn FnMut(&mut QuickView)>,
    ) -> VlcResult<()> {
        self.custom_margin_support = main_ctx.custom_margin_support;
        self.main_ctx = Some(main_ctx);

        let mut view = QuickView::new();
        view.set_resize_mode(ResizeMode::SizeRootObjectToView);
        view.set_color(ColorRgba::TRANSPARENT);
        view.effective_dpr = normalize_dpr(effective_dpr);
        view.install_event_filter();
        view.create();
        if let Some(handle) = view.handle_mut() {
            handle.device_pixel_ratio = normalize_dpr(native_dpr);
        }

        let Some(interface_surface) =
            platform.native_resource_for_window(WAYLAND_SURFACE_RESOURCE_KEY, &view)
        else {
            self.qml_view = Some(view);
            return Err(VlcError::NotFound(
                "native Wayland surface resource unavailable for QQuickView".to_string(),
            ));
        };

        let dpr = dpr_for_window(Some(&view));
        let Some(impl_holder) = self.wayland_impl.as_mut() else {
            self.qml_view = Some(view);
            return Err(VlcError::NoObj);
        };
        impl_holder.backend.setup_interface(interface_surface, dpr);

        let mut flags =
            CompositorFlags(COMPOSITOR_FLAG_CAN_SHOW_PIP | COMPOSITOR_FLAG_HAS_ACRYLIC);
        if self.custom_margin_support {
            flags.insert(COMPOSITOR_FLAG_HAS_EXTENDED_FRAME);
        }

        self.qml_view = Some(view);
        self.common_gui_create(flags);

        if let Some(view_mut) = self.qml_view.as_mut() {
            if let Some(cb) = about_to_show_callback {
                cb(view_mut);
            }
            view_mut.set_visible(true);
        }

        Ok(())
    }

    /// Returns the main interface window if created.
    pub fn interface_main_window(&self) -> Option<&QuickView> {
        self.qml_view.as_ref()
    }

    /// Returns a mutable reference to the main interface window if created.
    pub fn interface_main_window_mut(&mut self) -> Option<&mut QuickView> {
        self.qml_view.as_mut()
    }

    /// Releases all GUI and Wayland compositor resources.
    pub fn destroy_main_interface(&mut self) {
        self.unload_gui();
        // Explicitly unload because Qt may skip SurfaceAboutToBeDestroyed when we destroy the view.
        self.unload_wayland_module();
        self.qml_view = None;
    }

    /// Unloads QML UI content while keeping the underlying window valid for active vout surfaces.
    pub fn unload_gui(&mut self) {
        // Must be released before the window.
        self.interface_window_handler_active = false;

        if self.custom_margin_support {
            if let Some(view) = self.qml_view.as_mut() {
                view.mask_width_connected = false;
                view.mask_height_connected = false;
            }
        }

        if let Some(view) = self.qml_view.as_mut() {
            view.set_source(None);
        }

        self.common_gui_destroy();
    }

    /// Filters Qt window events on `QQuickView` to unload the Wayland module before surface destruction.
    pub fn event_filter(&mut self, watched_is_qml_view: bool, event: &WindowEvent) -> bool {
        if let WindowEvent::PlatformSurface(SurfaceEventType::SurfaceAboutToBeDestroyed) = event {
            if watched_is_qml_view {
                self.unload_wayland_module();
            }
        }
        false
    }

    /// Returns `CompositorType::WaylandCompositor`.
    pub const fn compositor_type(&self) -> CompositorType {
        CompositorType::WaylandCompositor
    }

    /// Returns the currently focused QML item ID, if any.
    pub fn active_focus_item(&self) -> Option<u64> {
        self.qml_view.as_ref().and_then(|v| v.active_focus_item)
    }

    /// Sets up an embedded video output window (`vlc_window_t`).
    pub fn setup_vout_window(
        &mut self,
        mut wnd: VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> VlcResult<()> {
        if self.wnd.is_some() {
            return Err(VlcError::Generic(
                "vout window is already registered".to_string(),
            ));
        }

        let Some(impl_holder) = self.wayland_impl.as_mut() else {
            return Err(VlcError::NoObj);
        };
        impl_holder.backend.setup_vout_window(&mut wnd)?;

        self.common_setup_vout_window(wnd, destroy_cb);
        Ok(())
    }

    /// Tears down the active video output window.
    pub fn window_destroy(&mut self) {
        if let Some(impl_holder) = self.wayland_impl.as_mut() {
            impl_holder.backend.teardown_vout_window();
        }
        self.common_window_destroy();
    }

    /// Enables the embedded video output window with the provided configuration.
    pub fn window_enable(&mut self, cfg: &VlcWindowCfg) -> VlcResult<()> {
        let Some(impl_holder) = self.wayland_impl.as_mut() else {
            return Err(VlcError::NoObj);
        };
        impl_holder.backend.enable(cfg);
        if let Some(wnd) = self.wnd.as_mut() {
            wnd.config = cfg.clone();
        }
        self.common_window_enable();
        Ok(())
    }

    /// Disables the embedded video output window.
    pub fn window_disable(&mut self) {
        if let Some(impl_holder) = self.wayland_impl.as_mut() {
            impl_holder.backend.disable();
        }
        self.common_window_disable();
    }

    /// Wayland supports threaded surface updates.
    pub const fn can_do_threaded_surface_updates(&self) -> bool {
        true
    }

    /// Wayland supports batching position, size, and scale changes prior to `commit_surface`.
    pub const fn can_do_combined_surface_updates(&self) -> bool {
        true
    }

    /// Commits pending subsurface state changes atomically.
    pub fn commit_surface(&mut self) -> VlcResult<()> {
        let Some(impl_holder) = self.wayland_impl.as_mut() else {
            return Err(VlcError::NoObj);
        };
        impl_holder.backend.commit_surface();
        Ok(())
    }

    /// Updates video subsurface position without committing (deferred to `commit_surface`).
    pub fn on_surface_position_changed(&mut self, position: PointF) {
        let Some(view) = self.qml_view.as_ref() else {
            return;
        };
        let qt_dpr = view.effective_device_pixel_ratio();
        let native_dpr = normalize_dpr(dpr_for_window(Some(view)));

        let x = ((self.frame_offset.x as f64 * qt_dpr + position.x) / native_dpr) as i32;
        let y = ((self.frame_offset.y as f64 * qt_dpr + position.y) / native_dpr) as i32;

        if let Some(impl_holder) = self.wayland_impl.as_mut() {
            impl_holder.backend.move_surface(x, y, false);
        }
    }

    /// Updates video subsurface size without committing (deferred to `commit_surface`).
    pub fn on_surface_size_changed(&mut self, size: SizeF) {
        let Some(view) = self.qml_view.as_ref() else {
            return;
        };
        let native_dpr = normalize_dpr(dpr_for_window(Some(view)));
        let width = (size.width / native_dpr).ceil().max(0.0) as usize;
        let height = (size.height / native_dpr).ceil().max(0.0) as usize;

        if let Some(impl_holder) = self.wayland_impl.as_mut() {
            impl_holder.backend.resize_surface(width, height, false);
        }
    }

    /// Updates video subsurface scale without committing (deferred to `commit_surface`).
    pub fn on_surface_scale_changed(&mut self, dpr: f64) -> VlcResult<()> {
        let Some(impl_holder) = self.wayland_impl.as_mut() else {
            return Err(VlcError::NoObj);
        };
        impl_holder.backend.rescale_surface(dpr, false);
        Ok(())
    }

    /// Synchronizes decoration frame margins during `QQuickWindow::beforeSynchronizing`
    /// and invalidates video surface position when the frame offset changes.
    pub fn on_before_synchronizing(&mut self) {
        let Some(view) = self.qml_view.as_ref() else {
            return;
        };
        let margins = view.frame_margins();
        let offset = Point::new(margins.left, margins.top);
        if offset == self.frame_offset {
            return;
        }
        self.frame_offset = offset;
        if let Some(surface) = self.video_surface_provider.video_surface_mut() {
            surface.invalidate_position();
        }
    }

    /// Handles `MainCtx::windowExtendedMarginChanged` when custom margin support is active.
    pub fn on_window_extended_margin_changed(&mut self, margin: u32) {
        if !self.custom_margin_support {
            return;
        }
        if let Some(ctx) = self.main_ctx.as_mut() {
            ctx.window_extended_margin = margin;
        }
        if let Some(view) = self.qml_view.as_mut() {
            view.mask_width_connected = true;
            view.mask_height_connected = true;
            if let Some(wayland_window) = view.handle_mut() {
                let m = margin as i32;
                wayland_window.set_custom_margins(Margins::uniform(m));
            }
        }
        self.adjust_quick_window_mask();
    }

    /// Updates the `QQuickView` input/render mask from extended margin and CSD border size.
    pub fn adjust_quick_window_mask(&mut self) {
        if !self.custom_margin_support {
            return;
        }
        let Some(ctx) = self.main_ctx.as_ref() else {
            return;
        };
        let Some(view) = self.qml_view.as_mut() else {
            return;
        };

        let mask_margin = (ctx.window_extended_margin() as i64) - (ctx.csd_border_size() as i64);
        if mask_margin > 0 {
            let m = mask_margin.min(i32::MAX as i64) as i32;
            let mask_margins = Margins::uniform(m);
            let rect = Rect::new(0, 0, view.size.width, view.size.height)
                .margins_removed(mask_margins);
            view.set_mask(MaskRegion::Rect(rect));
        } else {
            view.set_mask(MaskRegion::Empty);
        }
    }

    /// Attaches an active `VideoSurface` for testing/coordination of margin invalidations.
    pub fn set_video_surface(&mut self, surface: Option<VideoSurface>) {
        self.video_surface_provider.surface = surface;
    }

    /// Returns a reference to the current `VideoSurfaceProvider`.
    pub fn video_surface_provider(&self) -> &VideoSurfaceProvider {
        &self.video_surface_provider
    }

    /// Returns accumulated interface error log messages.
    pub fn error_logs(&self) -> &[String] {
        &self.intf.error_logs
    }

    /// Returns the last recorded frame offset.
    pub const fn frame_offset(&self) -> Point {
        self.frame_offset
    }

    /// Returns whether the Wayland backend module is currently loaded.
    pub const fn has_wayland_impl(&self) -> bool {
        self.wayland_impl.is_some()
    }

    /// Returns whether the GUI has been created and not yet unloaded.
    pub const fn is_gui_created(&self) -> bool {
        self.gui_created
    }

    /// Returns the flags passed to `commonGUICreate`.
    pub const fn gui_flags(&self) -> CompositorFlags {
        self.gui_flags
    }

    /// Returns whether the embedded vout window is currently enabled.
    pub const fn is_window_enabled(&self) -> bool {
        self.window_enabled
    }

    /// Closes and unloads the `qtwayland` backend module if present.
    pub fn unload_wayland_module(&mut self) -> bool {
        if let Some(mut impl_holder) = self.wayland_impl.take() {
            if impl_holder.module_loaded {
                impl_holder.backend.close();
                impl_holder.module_loaded = false;
            }
            true
        } else {
            false
        }
    }

    fn common_gui_create(&mut self, flags: CompositorFlags) {
        self.gui_flags = flags;
        self.gui_created = true;
        self.interface_window_handler_active = true;
    }

    fn common_gui_destroy(&mut self) {
        self.gui_created = false;
    }

    fn common_setup_vout_window(&mut self, wnd: VlcWindow, destroy_cb: Option<VoutDestroyCb>) {
        self.wnd = Some(wnd);
        self.vout_destroy_cb = destroy_cb;
    }

    fn common_window_enable(&mut self) {
        self.window_enabled = true;
    }

    fn common_window_disable(&mut self) {
        self.window_enabled = false;
    }

    fn common_window_destroy(&mut self) {
        self.window_enabled = false;
        if let Some(mut wnd) = self.wnd.take() {
            if let Some(mut cb) = self.vout_destroy_cb.take() {
                cb(&mut wnd);
            }
        } else {
            self.vout_destroy_cb = None;
        }
    }
}

impl Drop for CompositorWayland {
    fn drop(&mut self) {
        self.unload_wayland_module();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct MockLog {
        init_displays: Vec<u64>,
        setup_interface_calls: Vec<(u64, f64)>,
        moved: Vec<(i32, i32, bool)>,
        resized: Vec<(usize, usize, bool)>,
        rescaled: Vec<(f64, bool)>,
        commits: usize,
        enabled_cfgs: Vec<VlcWindowCfg>,
        disabled: usize,
        teardowns: usize,
        closed: usize,
    }

    struct MockBackend {
        log: Rc<RefCell<MockLog>>,
        init_ok: bool,
    }

    impl QtWaylandBackend for MockBackend {
        fn init(&mut self, display: u64) -> bool {
            self.log.borrow_mut().init_displays.push(display);
            self.init_ok
        }
        fn setup_interface(&mut self, video_surface: u64, scale: f64) -> i32 {
            self.log
                .borrow_mut()
                .setup_interface_calls
                .push((video_surface, scale));
            0
        }
        fn setup_vout_window(&mut self, _wnd: &mut VlcWindow) -> VlcResult<()> {
            Ok(())
        }
        fn teardown_vout_window(&mut self) {
            self.log.borrow_mut().teardowns += 1;
        }
        fn enable(&mut self, cfg: &VlcWindowCfg) {
            self.log.borrow_mut().enabled_cfgs.push(cfg.clone());
        }
        fn disable(&mut self) {
            self.log.borrow_mut().disabled += 1;
        }
        fn move_surface(&mut self, x: i32, y: i32, commit_surface: bool) {
            self.log.borrow_mut().moved.push((x, y, commit_surface));
        }
        fn resize_surface(&mut self, width: usize, height: usize, commit_surface: bool) {
            self.log
                .borrow_mut()
                .resized
                .push((width, height, commit_surface));
        }
        fn rescale_surface(&mut self, scale: f64, commit_surface: bool) {
            self.log
                .borrow_mut()
                .rescaled
                .push((scale, commit_surface));
        }
        fn commit_surface(&mut self) {
            self.log.borrow_mut().commits += 1;
        }
        fn close(&mut self) {
            self.log.borrow_mut().closed += 1;
        }
    }

    struct MockPlatform {
        wl_display: Option<u64>,
        surface: Option<u64>,
    }

    impl PlatformNativeInterface for MockPlatform {
        fn native_resource_for_integration(&self, key: &str) -> Option<u64> {
            if key == WL_DISPLAY_RESOURCE_KEY {
                self.wl_display
            } else {
                None
            }
        }
        fn native_resource_for_window(&self, key: &str, _view: &QuickView) -> Option<u64> {
            if key == WAYLAND_SURFACE_RESOURCE_KEY {
                self.surface
            } else {
                None
            }
        }
    }

    struct MockLoader {
        log: Rc<RefCell<MockLog>>,
        available: bool,
    }

    impl WaylandModuleLoader for MockLoader {
        fn load_qtwayland(&mut self) -> Option<Box<dyn QtWaylandBackend>> {
            if self.available {
                Some(Box::new(MockBackend {
                    log: Rc::clone(&self.log),
                    init_ok: true,
                }))
            } else {
                None
            }
        }
    }

    #[test]
    fn init_rejects_missing_wl_display_and_missing_module() {
        let log = Rc::new(RefCell::new(MockLog::default()));
        let mut comp = CompositorWayland::new(QtIntf::new());
        let no_wayland = MockPlatform {
            wl_display: None,
            surface: Some(42),
        };
        let mut loader = MockLoader {
            log: Rc::clone(&log),
            available: true,
        };
        assert!(matches!(
            comp.init(&no_wayland, &mut loader),
            Err(VlcError::Unsupported(_))
        ));
        assert!(!comp.has_wayland_impl());

        let with_wayland = MockPlatform {
            wl_display: Some(0x1001),
            surface: Some(42),
        };
        let mut missing_loader = MockLoader {
            log,
            available: false,
        };
        assert!(matches!(
            comp.init(&with_wayland, &mut missing_loader),
            Err(VlcError::NotFound(_))
        ));
        assert_eq!(comp.error_logs(), &[QT_WAYLAND_MISSING_MODULE_MSG]);
    }

    #[test]
    fn surface_geometry_updates_defer_commit_and_use_dpr() {
        let log = Rc::new(RefCell::new(MockLog::default()));
        let mut comp = CompositorWayland::new(QtIntf::new());
        let platform = MockPlatform {
            wl_display: Some(10),
            surface: Some(20),
        };
        let mut loader = MockLoader {
            log: Rc::clone(&log),
            available: true,
        };
        comp.init(&platform, &mut loader).expect("init succeeds");
        comp.make_main_interface(
            MainCtx::default(),
            &platform,
            2.0,
            2.0,
            None,
        )
        .expect("main interface succeeds");

        comp.set_video_surface(Some(VideoSurface::default()));
        if let Some(view) = comp.interface_main_window_mut() {
            view.frame_margins = Margins::new(10, 20, 10, 10);
        }
        comp.on_before_synchronizing();
        assert_eq!(comp.frame_offset(), Point::new(10, 20));
        assert_eq!(
            comp.video_surface_provider()
                .video_surface()
                .map(|s| s.position_invalidations),
            Some(1)
        );

        // (frame_offset * qt_dpr + pos) / native_dpr => (10*2 + 40)/2 = 30, (20*2 + 10)/2 = 25
        comp.on_surface_position_changed(PointF::new(40.0, 10.0));
        // ceil(301 / 2.0) = 151, ceil(200 / 2.0) = 100
        comp.on_surface_size_changed(SizeF::new(301.0, 200.0));
        comp.on_surface_scale_changed(2.0).expect("rescale");
        comp.commit_surface().expect("commit");

        let recorded = log.borrow();
        assert_eq!(recorded.init_displays, vec![10]);
        assert_eq!(recorded.setup_interface_calls, vec![(20, 2.0)]);
        assert_eq!(recorded.moved, vec![(30, 25, false)]);
        assert_eq!(recorded.resized, vec![(151, 100, false)]);
        assert_eq!(recorded.rescaled, vec![(2.0, false)]);
        assert_eq!(recorded.commits, 1);
        assert_eq!(dpr_for_window(None), 1.0);
        let uncreated_view = QuickView::new();
        assert_eq!(dpr_for_window(Some(&uncreated_view)), 1.0);
    }

    #[test]
    fn custom_margin_mask_and_event_filter_lifecycle() {
        let log = Rc::new(RefCell::new(MockLog::default()));
        let mut comp = CompositorWayland::new(QtIntf::new());
        let platform = MockPlatform {
            wl_display: Some(1),
            surface: Some(2),
        };
        let mut loader = MockLoader {
            log: Rc::clone(&log),
            available: true,
        };
        comp.init(&platform, &mut loader).expect("init");
        let ctx = MainCtx {
            window_extended_margin: 0,
            csd_border_size: 4,
            custom_margin_support: true,
        };
        comp.make_main_interface(ctx, &platform, 1.0, 1.0, None)
            .expect("make_main_interface");
        assert!(comp.gui_flags().contains(COMPOSITOR_FLAG_HAS_EXTENDED_FRAME));

        if let Some(view) = comp.interface_main_window_mut() {
            view.size = Size::new(1000, 800);
        }
        comp.on_window_extended_margin_changed(12);
        // mask_margin = 12 - 4 = 8 -> Rect(8, 8, 984, 784)
        let view = comp.interface_main_window().expect("view exists");
        assert_eq!(
            view.mask,
            MaskRegion::Rect(Rect::new(8, 8, 984, 784))
        );
        assert_eq!(
            view.handle().and_then(|h| h.custom_margins),
            Some(Margins::uniform(12))
        );

        // When extended margin <= csd border, mask is disabled (Empty).
        comp.on_window_extended_margin_changed(4);
        assert_eq!(
            comp.interface_main_window().map(|v| v.mask),
            Some(MaskRegion::Empty)
        );

        // SurfaceAboutToBeDestroyed unloads the Wayland module cleanly.
        assert!(!comp.event_filter(
            true,
            &WindowEvent::PlatformSurface(SurfaceEventType::SurfaceAboutToBeDestroyed)
        ));
        assert!(!comp.has_wayland_impl());
        assert_eq!(log.borrow().closed, 1);

        comp.destroy_main_interface();
        assert!(comp.interface_main_window().is_none());
        assert!(!comp.is_gui_created());
    }

    #[test]
    fn vout_window_setup_enable_disable_destroy() {
        let log = Rc::new(RefCell::new(MockLog::default()));
        let mut comp = CompositorWayland::new(QtIntf::new());
        let platform = MockPlatform {
            wl_display: Some(7),
            surface: Some(8),
        };
        let mut loader = MockLoader {
            log: Rc::clone(&log),
            available: true,
        };
        comp.init(&platform, &mut loader).expect("init");

        let destroyed = Rc::new(RefCell::new(false));
        let destroyed_clone = Rc::clone(&destroyed);
        comp.setup_vout_window(
            VlcWindow::new(99, "VLC Video"),
            Some(Box::new(move |w| {
                assert_eq!(w.id, 99);
                *destroyed_clone.borrow_mut() = true;
            })),
        )
        .expect("setup vout");

        // Second setup_vout_window must fail while first is active.
        assert!(comp
            .setup_vout_window(VlcWindow::new(100, "Duplicate"), None)
            .is_err());

        let cfg = VlcWindowCfg {
            is_fullscreen: true,
            is_decorated: false,
            width: 1920,
            height: 1080,
        };
        comp.window_enable(&cfg).expect("enable");
        assert!(comp.is_window_enabled());

        comp.window_disable();
        assert!(!comp.is_window_enabled());

        comp.window_destroy();
        assert!(*destroyed.borrow());
        assert_eq!(log.borrow().teardowns, 1);
        assert_eq!(log.borrow().disabled, 1);
        assert_eq!(log.borrow().enabled_cfgs, vec![cfg]);
    }
}
