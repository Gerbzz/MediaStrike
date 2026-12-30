//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_wayland.hpp`.
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//!
//! Upstream license: GPL-2.0-or-later (compatible with MediaStrike's
//! LGPL-2.1-or-later / GPL-2.0-or-later VLC provenance).
//!
//! Declares [`CompositorWayland`], the Qt Wayland compositor backend
//! (`vlc::CompositorWayland : public CompositorVideo`) that coordinates an
//! external `qtwayland` VLC module (`qtwayland_t`) for Wayland subsurface
//! embedding, threaded and combined surface updates, device-pixel-ratio
//! scaling, and optional custom client-side decoration window masking.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Mirrors `#define QT_WAYLAND_HAS_CUSTOM_MARGIN_SUPPORT` when `QT_GUI_PRIVATE`
/// is enabled in upstream `compositor_wayland.hpp`.
pub const QT_WAYLAND_HAS_CUSTOM_MARGIN_SUPPORT: bool = true;

/// Standard VLC success status code (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// Standard VLC generic error status code (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// Callback invoked when a video output window (`vlc_window_t`) is destroyed
/// (`Compositor::VoutDestroyCb`).
pub type VoutDestroyCb = fn(&mut VlcWindow);

/// Callback invoked right before showing the quick window in
/// [`Compositor::make_main_interface`].
pub type AboutToShowQuickWindowCb = Box<dyn FnOnce(&mut QQuickWindow)>;

/// Available Qt compositor backends (`vlc::Compositor::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CompositorType {
    DummyCompositor,
    Win7Compositor,
    DirectCompositionCompositor,
    X11Compositor,
    WaylandCompositor,
    PlatformCompositor,
}

impl fmt::Display for CompositorType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::DummyCompositor => "DummyCompositor",
            Self::Win7Compositor => "Win7Compositor",
            Self::DirectCompositionCompositor => "DirectCompositionCompositor",
            Self::X11Compositor => "X11Compositor",
            Self::WaylandCompositor => "WaylandCompositor",
            Self::PlatformCompositor => "PlatformCompositor",
        };
        f.write_str(name)
    }
}

/// Feature capability flags declared by `CompositorVideo::Flag`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CompositorFlags(u32);

impl CompositorFlags {
    pub const NONE: Self = Self(0);
    pub const CAN_SHOW_PIP: Self = Self(1);
    pub const HAS_ACRYLIC: Self = Self(2);
    pub const HAS_EXTENDED_FRAME: Self = Self(4);

    /// Creates a [`CompositorFlags`] mask from raw bits.
    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    /// Returns the raw flag bits.
    pub const fn bits(self) -> u32 {
        self.0
    }

    /// Returns `true` if all bits in `other` are present in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Combines two [`CompositorFlags`] values.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Integer 2D point (`QPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QPoint {
    pub x: i32,
    pub y: i32,
}

impl QPoint {
    /// Creates a new [`QPoint`].
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Floating-point 2D point (`QPointF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct QPointF {
    pub x: f64,
    pub y: f64,
}

impl QPointF {
    /// Creates a new [`QPointF`].
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Floating-point 2D size (`QSizeF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct QSizeF {
    pub width: f64,
    pub height: f64,
}

impl QSizeF {
    /// Creates a new [`QSizeF`].
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D margins (`QMargins`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QMargins {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl QMargins {
    /// Creates a [`QMargins`] with identical edge values.
    pub const fn uniform(margin: i32) -> Self {
        Self {
            left: margin,
            top: margin,
            right: margin,
            bottom: margin,
        }
    }
}

/// Integer rectangle (`QRect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl QRect {
    /// Creates a new [`QRect`].
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Shrinks this rectangle by `margins` (`QRect::marginsRemoved`).
    pub const fn margins_removed(self, margins: QMargins) -> Self {
        let new_w = self.width - margins.left - margins.right;
        let new_h = self.height - margins.top - margins.bottom;
        Self {
            x: self.x + margins.left,
            y: self.y + margins.top,
            width: if new_w > 0 { new_w } else { 0 },
            height: if new_h > 0 { new_h } else { 0 },
        }
    }
}

/// Clipping region (`QRegion`) used for window masks.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QRegion {
    rect: Option<QRect>,
}

impl QRegion {
    /// Creates an empty/null region (`QRegion()`), disabling the window mask.
    pub const fn empty() -> Self {
        Self { rect: None }
    }

    /// Creates a rectangular region (`QRegion(const QRect&)`).
    pub const fn from_rect(rect: QRect) -> Self {
        Self { rect: Some(rect) }
    }

    /// Returns `true` if the region is empty/null.
    pub const fn is_empty(&self) -> bool {
        match self.rect {
            None => true,
            Some(r) => r.width <= 0 || r.height <= 0,
        }
    }

    /// Returns the bounding rectangle if non-empty.
    pub const fn rect(&self) -> Option<QRect> {
        if self.is_empty() {
            None
        } else {
            self.rect
        }
    }
}

/// Opaque Qt interface descriptor (`qt_intf_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QtIntf {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub title: String,
    pub has_video_on_top: bool,
}

impl Default for QtIntf {
    fn default() -> Self {
        Self {
            id: 0,
            parent_id: None,
            title: String::from("VLC media player"),
            has_video_on_top: false,
        }
    }
}

impl QtIntf {
    /// Creates a new Qt interface descriptor with the given identifier.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            ..Self::default()
        }
    }
}

/// Main Qt UI context passed to compositor initialization (`MainCtx`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MainCtx {
    pub id: u64,
    pub ui_ready: bool,
    pub root_item_available: bool,
    pub interface_visible: bool,
    pub window_extended_margin: u32,
    pub csd_border_size: i32,
}

impl Default for MainCtx {
    fn default() -> Self {
        Self {
            id: 1,
            ui_ready: true,
            root_item_available: true,
            interface_visible: true,
            window_extended_margin: 0,
            csd_border_size: 0,
        }
    }
}

impl MainCtx {
    /// Creates a default ready [`MainCtx`] instance.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            ..Self::default()
        }
    }
}

/// Video output window configuration (`vlc_window_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
}

/// Opaque VLC video output window handle (`vlc_window_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindow {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub active: bool,
}

/// Focused QML scene item (`QQuickItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QQuickItem {
    pub object_name: String,
    pub has_focus: bool,
    pub enabled: bool,
}

impl QQuickItem {
    /// Creates a named QML item.
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            has_focus: false,
            enabled: true,
        }
    }
}

/// Base window handle (`QWindow`).
#[derive(Debug, Clone, PartialEq)]
pub struct QWindow {
    pub id: u64,
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub visible: bool,
    pub created: bool,
    pub transparent_background: bool,
    pub frame_margins: QMargins,
    pub effective_dpr: f64,
    pub native_dpr: f64,
    pub custom_margins: Option<QMargins>,
    pub mask: QRegion,
}

impl Default for QWindow {
    fn default() -> Self {
        Self {
            id: 1,
            title: String::new(),
            width: 800,
            height: 600,
            visible: false,
            created: false,
            transparent_background: false,
            frame_margins: QMargins::default(),
            effective_dpr: 1.0,
            native_dpr: 1.0,
            custom_margins: None,
            mask: QRegion::empty(),
        }
    }
}

/// Quick window state (`QQuickWindow`) wrapping [`QWindow`] properties.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QQuickWindow {
    pub window: QWindow,
    pub default_alpha_buffer: bool,
}

/// Resize behavior for [`QQuickView`] (`QQuickView::ResizeMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QuickViewResizeMode {
    SizeViewToRootObject,
    #[default]
    SizeRootObjectToView,
}

/// QML view surface hosting the root interface item (`QQuickView`).
#[derive(Debug, Clone, PartialEq)]
pub struct QQuickView {
    pub quick_window: QQuickWindow,
    pub resize_mode: QuickViewResizeMode,
    pub source_url: Option<String>,
    pub root_item: Option<QQuickItem>,
    pub active_focus: Option<QQuickItem>,
    pub wayland_surface_handle: Option<u64>,
    pub event_filter_installed: bool,
}

impl Default for QQuickView {
    fn default() -> Self {
        Self {
            quick_window: QQuickWindow::default(),
            resize_mode: QuickViewResizeMode::SizeRootObjectToView,
            source_url: None,
            root_item: None,
            active_focus: None,
            wayland_surface_handle: Some(1),
            event_filter_installed: false,
        }
    }
}

impl QQuickView {
    /// Creates a new unshown [`QQuickView`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the resize mode (`QQuickView::setResizeMode`).
    pub fn set_resize_mode(&mut self, mode: QuickViewResizeMode) {
        self.resize_mode = mode;
    }

    /// Allocates native window resources (`QWindow::create`).
    pub fn create(&mut self) {
        self.quick_window.window.created = true;
    }

    /// Sets the QML source URL (`QQuickView::setSource`), unloading when empty.
    pub fn set_source(&mut self, url: Option<String>) {
        self.source_url = url.filter(|u| !u.is_empty());
        if self.source_url.is_none() {
            self.root_item = None;
            self.active_focus = None;
        }
    }

    /// Attaches the root QML item (`QQuickView::setContent`).
    pub fn set_content(&mut self, root_item: QQuickItem) {
        let focus_item = if root_item.has_focus {
            Some(root_item.clone())
        } else {
            None
        };
        self.root_item = Some(root_item);
        if focus_item.is_some() {
            self.active_focus = focus_item;
        }
    }

    /// Controls window visibility (`QWindow::setVisible`).
    pub fn set_visible(&mut self, visible: bool) {
        self.quick_window.window.visible = visible;
    }

    /// Sets the window clip mask (`QWindow::setMask`).
    pub fn set_mask(&mut self, region: QRegion) {
        self.quick_window.window.mask = region;
    }

    /// Returns the underlying [`QWindow`] reference.
    pub fn as_window(&self) -> &QWindow {
        &self.quick_window.window
    }

    /// Returns a mutable reference to the underlying [`QWindow`].
    pub fn as_window_mut(&mut self) -> &mut QWindow {
        &mut self.quick_window.window
    }

    /// Returns the currently active focus item, if any.
    pub fn active_focus_item(&self) -> Option<&QQuickItem> {
        self.active_focus.as_ref()
    }
}

/// Coordinates interface window events between `qt_intf_t`, `MainCtx`, and
/// the QML window (`InterfaceWindowHandler`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InterfaceWindowHandler {
    pub intf_id: u64,
    pub main_ctx_id: u64,
    pub window_title: String,
}

impl InterfaceWindowHandler {
    /// Binds a window handler to the interface, main context, and view window.
    pub fn new(intf: &QtIntf, main_ctx: &MainCtx, window: &QWindow) -> Self {
        Self {
            intf_id: intf.id,
            main_ctx_id: main_ctx.id,
            window_title: window.title.clone(),
        }
    }
}

/// Native platform surface lifecycle event kind (`QPlatformSurfaceEvent::SurfaceEventType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlatformSurfaceEventType {
    SurfaceCreated,
    SurfaceAboutToBeDestroyed,
}

/// Event passed to [`CompositorWayland::event_filter`] (`QEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QEvent {
    PlatformSurface(PlatformSurfaceEventType),
    Other(u32),
}

/// Loaded `qtwayland` module state (`qtwayland_t` in `compositor_wayland_module.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct QtWayland {
    pub module_loaded: bool,
    pub initialized: bool,
    pub display_handle: Option<u64>,
    pub interface_surface: Option<u64>,
    pub interface_scale: f64,
    pub vout_window_id: Option<u64>,
    pub enabled: bool,
    pub position: QPoint,
    pub size: (usize, usize),
    pub scale: f64,
    pub pending_commit: bool,
    pub commit_count: u64,
    pub closed: bool,
}

impl Default for QtWayland {
    fn default() -> Self {
        Self {
            module_loaded: false,
            initialized: false,
            display_handle: None,
            interface_surface: None,
            interface_scale: 1.0,
            vout_window_id: None,
            enabled: false,
            position: QPoint::default(),
            size: (0, 0),
            scale: 1.0,
            pending_commit: false,
            commit_count: 0,
            closed: false,
        }
    }
}

impl QtWayland {
    /// Initializes the `qtwayland` module against a `wl_display` handle.
    pub fn init(&mut self, display: u64) -> bool {
        if display == 0 || !self.module_loaded {
            return false;
        }
        self.display_handle = Some(display);
        self.initialized = true;
        true
    }

    /// Binds the Qt interface Wayland surface and its native DPR scale.
    pub fn setup_interface(&mut self, video_surface: u64, scale: f64) -> i32 {
        self.interface_surface = Some(video_surface);
        self.interface_scale = scale;
        VLC_SUCCESS
    }

    /// Binds a VLC video output window to the Wayland subsurface.
    pub fn setup_vout_window(&mut self, wnd: &VlcWindow) -> i32 {
        self.vout_window_id = Some(wnd.id);
        VLC_SUCCESS
    }

    /// Tears down the bound VLC video output window.
    pub fn teardown_vout_window(&mut self) {
        self.vout_window_id = None;
    }

    /// Enables the video subsurface using the requested configuration.
    pub fn enable(&mut self, cfg: &VlcWindowCfg) {
        self.enabled = true;
        self.size = (cfg.width as usize, cfg.height as usize);
        self.position = QPoint::new(cfg.x, cfg.y);
    }

    /// Disables the video subsurface.
    pub fn disable(&mut self) {
        self.enabled = false;
    }

    /// Moves the video subsurface and optionally commits immediately.
    pub fn move_surface(&mut self, x: i32, y: i32, commit_surface: bool) {
        self.position = QPoint::new(x, y);
        if commit_surface {
            self.commit_surface();
        } else {
            self.pending_commit = true;
        }
    }

    /// Resizes the video subsurface and optionally commits immediately.
    pub fn resize(&mut self, width: usize, height: usize, commit_surface: bool) {
        self.size = (width, height);
        if commit_surface {
            self.commit_surface();
        } else {
            self.pending_commit = true;
        }
    }

    /// Rescales the video subsurface and optionally commits immediately.
    pub fn rescale(&mut self, scale: f64, commit_surface: bool) {
        self.scale = scale;
        if commit_surface {
            self.commit_surface();
        } else {
            self.pending_commit = true;
        }
    }

    /// Commits pending surface geometry/scale updates (`qtwayland_t::commitSurface`).
    pub fn commit_surface(&mut self) {
        self.pending_commit = false;
        self.commit_count = self.commit_count.saturating_add(1);
    }

    /// Closes the Wayland module (`qtwayland_t::close`).
    pub fn close(&mut self) {
        self.closed = true;
        self.enabled = false;
        self.vout_window_id = None;
    }
}

/// Pure-virtual compositor interface (`vlc::Compositor` in `compositor.hpp`).
pub trait Compositor {
    /// Initializes the compositor backend.
    fn init(&mut self) -> bool;

    /// Builds the main interface window and loads QML content.
    fn make_main_interface(
        &mut self,
        main_ctx: MainCtx,
        about_to_show_quick_window_callback: Option<AboutToShowQuickWindowCb>,
    ) -> bool;

    /// Releases all resources used by the compositor (GUI and video surfaces).
    fn destroy_main_interface(&mut self);

    /// Unloads the UI view from the composition while video may remain active.
    fn unload_gui(&mut self);

    /// Configures a video output window, returning `false` if unsupported.
    fn setup_vout_window(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> bool;

    /// Returns the main interface [`QWindow`], if constructed.
    fn interface_main_window(&self) -> Option<&QWindow>;

    /// Returns the concrete [`CompositorType`] identifier.
    fn compositor_type(&self) -> CompositorType;

    /// Returns the currently focused [`QQuickItem`], if any.
    fn active_focus_item(&self) -> Option<&QQuickItem>;
}

/// Video-embedding compositor base interface (`vlc::CompositorVideo`).
pub trait CompositorVideo: Compositor {
    /// Enables the embedded video window with `cfg`.
    fn window_enable(&mut self, cfg: &VlcWindowCfg) -> i32;

    /// Disables the embedded video window.
    fn window_disable(&mut self);

    /// Destroys the embedded video window and invokes its destroy callback.
    fn window_destroy(&mut self);

    /// Returns `true` if surface updates can occur on a dedicated thread.
    fn can_do_threaded_surface_updates(&self) -> bool {
        false
    }

    /// Returns `true` if position/size/scale updates can be batched until `commit_surface`.
    fn can_do_combined_surface_updates(&self) -> bool {
        false
    }

    /// Commits batched surface updates.
    fn commit_surface(&mut self) {}

    /// Handles video surface position updates.
    fn on_surface_position_changed(&mut self, _position: QPointF) {}

    /// Handles video surface size updates.
    fn on_surface_size_changed(&mut self, _size: QSizeF) {}

    /// Handles video surface DPR scale updates.
    fn on_surface_scale_changed(&mut self, _dpr: f64) {}
}

/// Qt Wayland video compositor (`vlc::CompositorWayland`).
///
/// Integrates VLC video subsurfaces into a Wayland `QQuickView` via the
/// `qtwayland` module (`qtwayland_t`), supporting threaded and combined
/// surface updates as well as custom CSD window masking when
/// [`QT_WAYLAND_HAS_CUSTOM_MARGIN_SUPPORT`] is active.
#[derive(Debug)]
pub struct CompositorWayland {
    intf: QtIntf,
    main_ctx: Option<MainCtx>,
    intf_window_handler: Option<InterfaceWindowHandler>,
    wnd: Option<VlcWindow>,
    destroy_cb: Option<VoutDestroyCb>,
    qml_view: Option<QQuickView>,
    frame_offset: QPoint,
    wayland_impl: Option<QtWayland>,
    wl_display_handle: Option<u64>,
    qtwayland_module_available: bool,
    compositor_flags: CompositorFlags,
    window_enabled: bool,
    vout_setup_ok: bool,
    gui_created: bool,
}

impl Drop for CompositorWayland {
    fn drop(&mut self) {
        self.unload_wayland_module();
    }
}

impl CompositorWayland {
    /// Constructs a [`CompositorWayland`] for `intf`
    /// (`CompositorWayland(qt_intf_t *p_intf, QObject* parent = nullptr)`).
    pub fn new(intf: QtIntf) -> Self {
        Self {
            intf,
            main_ctx: None,
            intf_window_handler: None,
            wnd: None,
            destroy_cb: None,
            qml_view: None,
            frame_offset: QPoint::default(),
            wayland_impl: None,
            wl_display_handle: Some(1),
            qtwayland_module_available: true,
            compositor_flags: CompositorFlags::NONE,
            window_enabled: false,
            vout_setup_ok: true,
            gui_created: false,
        }
    }

    /// Constructs a [`CompositorWayland`] with an explicit `QObject* parent` id.
    pub fn with_parent(mut intf: QtIntf, parent_id: Option<u64>) -> Self {
        intf.parent_id = parent_id;
        Self::new(intf)
    }

    /// Configures the simulated QPA `"wl_display"` native resource handle.
    pub fn set_wl_display_handle(&mut self, handle: Option<u64>) {
        self.wl_display_handle = handle;
    }

    /// Configures whether the `qtwayland` VLC module is available to load.
    pub fn set_qtwayland_module_available(&mut self, available: bool) {
        self.qtwayland_module_available = available;
    }

    /// Configures whether `qtwayland_t::setupVoutWindow` succeeds.
    pub fn set_vout_setup_ok(&mut self, ok: bool) {
        self.vout_setup_ok = ok;
    }

    /// Initializes the Wayland compositor (`CompositorWayland::init`).
    ///
    /// Probes for `"wl_display"` via the Qt platform native interface, loads
    /// the `qtwayland` module (`qtwayland_t`), and calls `m_waylandImpl->init`.
    pub fn init(&mut self) -> bool {
        let Some(display) = self.wl_display_handle else {
            return false;
        };
        if display == 0 || !self.qtwayland_module_available {
            return false;
        }

        let mut impl_state = QtWayland {
            module_loaded: true,
            ..QtWayland::default()
        };
        if !impl_state.init(display) {
            return false;
        }

        self.wayland_impl = Some(impl_state);
        true
    }

    /// Creates the `QQuickView`, binds its Wayland surface, and initializes the
    /// QML main interface (`CompositorWayland::makeMainInterface`).
    pub fn make_main_interface(
        &mut self,
        main_ctx: MainCtx,
        about_to_show_quick_window_callback: Option<AboutToShowQuickWindowCb>,
    ) -> bool {
        let ui_ready = main_ctx.ui_ready;
        let root_item_available = main_ctx.root_item_available;
        self.main_ctx = Some(main_ctx);

        let mut view = QQuickView::new();
        view.set_resize_mode(QuickViewResizeMode::SizeRootObjectToView);
        view.quick_window.window.title = self.intf.title.clone();
        view.quick_window.window.transparent_background = true;
        view.event_filter_installed = true;
        view.create();

        let Some(interface_surface) = view.wayland_surface_handle else {
            self.qml_view = Some(view);
            return false;
        };

        let Some(ref mut wayland) = self.wayland_impl else {
            self.qml_view = Some(view);
            return false;
        };

        let native_dpr = view.quick_window.window.native_dpr;
        wayland.setup_interface(interface_surface, native_dpr);

        let mut flags = CompositorFlags::CAN_SHOW_PIP.union(CompositorFlags::HAS_ACRYLIC);
        if QT_WAYLAND_HAS_CUSTOM_MARGIN_SUPPORT {
            flags = flags.union(CompositorFlags::HAS_EXTENDED_FRAME);
        }
        self.compositor_flags = flags;

        if let Some(ref ctx) = self.main_ctx {
            self.intf_window_handler = Some(InterfaceWindowHandler::new(
                &self.intf,
                ctx,
                view.as_window(),
            ));
        }

        if !ui_ready || !root_item_available {
            self.qml_view = Some(view);
            self.gui_created = false;
            return false;
        }

        view.set_source(Some(String::from("qrc:///MainInterface.qml")));
        let mut root_item = QQuickItem::new("MainInterfaceRoot");
        root_item.has_focus = true;
        view.set_content(root_item);
        self.gui_created = true;

        let margins = view.quick_window.window.frame_margins;
        self.frame_offset = QPoint::new(margins.left, margins.top);

        if let Some(cb) = about_to_show_quick_window_callback {
            cb(&mut view.quick_window);
        }

        view.set_visible(true);
        self.qml_view = Some(view);
        true
    }

    /// Releases all resources used by the compositor, including GUI and video
    /// surfaces (`CompositorWayland::destroyMainInterface`).
    pub fn destroy_main_interface(&mut self) {
        self.unload_gui();
        self.unload_wayland_module();
        self.qml_view = None;
        self.main_ctx = None;
    }

    /// Unloads the QML UI view while keeping the `QQuickView` alive if needed
    /// by an active video window (`CompositorWayland::unloadGUI`).
    pub fn unload_gui(&mut self) {
        self.intf_window_handler = None;
        if let Some(ref mut view) = self.qml_view {
            view.set_source(None);
        }
        self.gui_created = false;
    }

    /// Filters events on `m_qmlView` and unloads the `qtwayland` module on
    /// `SurfaceAboutToBeDestroyed` (`CompositorWayland::eventFilter`).
    pub fn event_filter(&mut self, watched_window_id: Option<u64>, event: &QEvent) -> bool {
        if let QEvent::PlatformSurface(PlatformSurfaceEventType::SurfaceAboutToBeDestroyed) = event
        {
            let matches_qml_view = self
                .qml_view
                .as_ref()
                .is_some_and(|v| Some(v.as_window().id) == watched_window_id);
            if matches_qml_view {
                self.unload_wayland_module();
            }
        }
        false
    }

    /// Returns the main interface window (`CompositorWayland::interfaceMainWindow`).
    pub fn interface_main_window(&self) -> Option<&QWindow> {
        self.qml_view.as_ref().map(QQuickView::as_window)
    }

    /// Returns [`CompositorType::WaylandCompositor`] (`CompositorWayland::type`).
    pub fn compositor_type(&self) -> CompositorType {
        CompositorType::WaylandCompositor
    }

    /// Returns the active focus item of `m_qmlView`
    /// (`CompositorWayland::activeFocusItem`).
    pub fn active_focus_item(&self) -> Option<&QQuickItem> {
        self.qml_view.as_ref().and_then(QQuickView::active_focus_item)
    }

    /// Binds a VLC video output window to the Wayland subsurface
    /// (`CompositorWayland::setupVoutWindow`).
    pub fn setup_vout_window(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> bool {
        if self.wnd.is_some() || !self.vout_setup_ok {
            return false;
        }
        let Some(ref mut wayland) = self.wayland_impl else {
            return false;
        };

        if wayland.setup_vout_window(wnd) != VLC_SUCCESS {
            return false;
        }

        wnd.active = true;
        self.wnd = Some(wnd.clone());
        self.destroy_cb = destroy_cb;
        true
    }

    /// Tears down the active video output window (`CompositorWayland::windowDestroy`).
    pub fn window_destroy(&mut self) {
        if let Some(ref mut wayland) = self.wayland_impl {
            wayland.teardown_vout_window();
        }
        self.window_enabled = false;
        if let Some(mut wnd) = self.wnd.take() {
            wnd.active = false;
            if let Some(cb) = self.destroy_cb.take() {
                cb(&mut wnd);
            }
        } else {
            self.destroy_cb = None;
        }
    }

    /// Enables the video subsurface (`CompositorWayland::windowEnable`).
    pub fn window_enable(&mut self, cfg: &VlcWindowCfg) -> i32 {
        let Some(ref mut wayland) = self.wayland_impl else {
            return VLC_EGENERIC;
        };
        wayland.enable(cfg);
        self.window_enabled = true;
        VLC_SUCCESS
    }

    /// Disables the video subsurface (`CompositorWayland::windowDisable`).
    pub fn window_disable(&mut self) {
        if let Some(ref mut wayland) = self.wayland_impl {
            wayland.disable();
        }
        self.window_enabled = false;
    }

    /// Returns `true` — Wayland surface updates may be threaded
    /// (`CompositorWayland::canDoThreadedSurfaceUpdates`).
    pub const fn can_do_threaded_surface_updates(&self) -> bool {
        true
    }

    /// Returns `true` — Wayland geometry/scale updates are batched until
    /// [`Self::commit_surface`] (`CompositorWayland::canDoCombinedSurfaceUpdates`).
    pub const fn can_do_combined_surface_updates(&self) -> bool {
        true
    }

    /// Commits batched surface position, size, and scale updates
    /// (`CompositorWayland::commitSurface`).
    pub fn commit_surface(&mut self) {
        if let Some(ref mut wayland) = self.wayland_impl {
            wayland.commit_surface();
        }
    }

    /// Updates the video subsurface position without committing immediately
    /// (`CompositorWayland::onSurfacePositionChanged`).
    pub fn on_surface_position_changed(&mut self, position: QPointF) {
        let (Some(view), Some(wayland)) = (self.qml_view.as_ref(), self.wayland_impl.as_mut())
        else {
            return;
        };
        let win = view.as_window();
        let qt_dpr = win.effective_dpr;
        let native_dpr = if win.native_dpr > 0.0 {
            win.native_dpr
        } else {
            1.0
        };
        let x = ((self.frame_offset.x as f64 * qt_dpr + position.x) / native_dpr) as i32;
        let y = ((self.frame_offset.y as f64 * qt_dpr + position.y) / native_dpr) as i32;
        wayland.move_surface(x, y, false);
    }

    /// Updates the video subsurface size without committing immediately
    /// (`CompositorWayland::onSurfaceSizeChanged`).
    pub fn on_surface_size_changed(&mut self, size: QSizeF) {
        let (Some(view), Some(wayland)) = (self.qml_view.as_ref(), self.wayland_impl.as_mut())
        else {
            return;
        };
        let native_dpr = view.as_window().native_dpr;
        let dpr = if native_dpr > 0.0 { native_dpr } else { 1.0 };
        let width = (size.width / dpr).ceil().max(0.0) as usize;
        let height = (size.height / dpr).ceil().max(0.0) as usize;
        wayland.resize(width, height, false);
    }

    /// Updates the video subsurface DPR scale without committing immediately
    /// (`CompositorWayland::onSurfaceScaleChanged`).
    pub fn on_surface_scale_changed(&mut self, dpr: f64) {
        if let Some(ref mut wayland) = self.wayland_impl {
            wayland.rescale(dpr, false);
        }
    }

    /// Adjusts `m_qmlView`'s input/window mask to exclude extended CSD margins
    /// (`CompositorWayland::adjustQuickWindowMask` under
    /// `QT_WAYLAND_HAS_CUSTOM_MARGIN_SUPPORT`).
    pub fn adjust_quick_window_mask(&mut self) {
        if !QT_WAYLAND_HAS_CUSTOM_MARGIN_SUPPORT {
            return;
        }
        let (Some(ctx), Some(view)) = (self.main_ctx.as_ref(), self.qml_view.as_mut()) else {
            return;
        };

        let mask_margin = ctx.window_extended_margin as i32 - ctx.csd_border_size;
        if mask_margin > 0 {
            let win = view.as_window();
            let full_rect = QRect::new(0, 0, win.width as i32, win.height as i32);
            let masked_rect = full_rect.margins_removed(QMargins::uniform(mask_margin));
            view.set_mask(QRegion::from_rect(masked_rect));
        } else {
            view.set_mask(QRegion::empty());
        }
    }

    /// Updates `m_frameOffset` from the view's current decoration margins.
    pub fn sync_frame_offset(&mut self) {
        if let Some(ref view) = self.qml_view {
            let margins = view.as_window().frame_margins;
            self.frame_offset = QPoint::new(margins.left, margins.top);
        }
    }

    /// Unloads `m_waylandImpl` (`CompositorWayland::unloadWaylandModule`).
    fn unload_wayland_module(&mut self) -> bool {
        if let Some(mut wayland) = self.wayland_impl.take() {
            if wayland.module_loaded {
                wayland.close();
                wayland.module_loaded = false;
            }
            true
        } else {
            false
        }
    }

    /// Returns the associated [`QtIntf`] descriptor (`m_intf`).
    pub fn intf(&self) -> &QtIntf {
        &self.intf
    }

    /// Returns the active [`MainCtx`], if bound (`m_mainCtx`).
    pub fn main_ctx(&self) -> Option<&MainCtx> {
        self.main_ctx.as_ref()
    }

    /// Returns a reference to the `QQuickView`, if created (`m_qmlView`).
    pub fn qml_view(&self) -> Option<&QQuickView> {
        self.qml_view.as_ref()
    }

    /// Returns a mutable reference to the `QQuickView`, if created (`m_qmlView`).
    pub fn qml_view_mut(&mut self) -> Option<&mut QQuickView> {
        self.qml_view.as_mut()
    }

    /// Returns the current window frame margin offset (`m_frameOffset`).
    pub const fn frame_offset(&self) -> QPoint {
        self.frame_offset
    }

    /// Returns the loaded [`QtWayland`] module handle, if active (`m_waylandImpl`).
    pub fn wayland_impl(&self) -> Option<&QtWayland> {
        self.wayland_impl.as_ref()
    }

    /// Returns the compositor capability flags negotiated in [`Self::make_main_interface`].
    pub const fn compositor_flags(&self) -> CompositorFlags {
        self.compositor_flags
    }

    /// Returns whether the video output window is currently enabled.
    pub const fn is_window_enabled(&self) -> bool {
        self.window_enabled
    }

    /// Returns whether the QML GUI has been created and not yet unloaded.
    pub const fn is_gui_created(&self) -> bool {
        self.gui_created
    }
}

impl Compositor for CompositorWayland {
    fn init(&mut self) -> bool {
        Self::init(self)
    }

    fn make_main_interface(
        &mut self,
        main_ctx: MainCtx,
        about_to_show_quick_window_callback: Option<AboutToShowQuickWindowCb>,
    ) -> bool {
        Self::make_main_interface(self, main_ctx, about_to_show_quick_window_callback)
    }

    fn destroy_main_interface(&mut self) {
        Self::destroy_main_interface(self);
    }

    fn unload_gui(&mut self) {
        Self::unload_gui(self);
    }

    fn setup_vout_window(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> bool {
        Self::setup_vout_window(self, wnd, destroy_cb)
    }

    fn interface_main_window(&self) -> Option<&QWindow> {
        Self::interface_main_window(self)
    }

    fn compositor_type(&self) -> CompositorType {
        Self::compositor_type(self)
    }

    fn active_focus_item(&self) -> Option<&QQuickItem> {
        Self::active_focus_item(self)
    }
}

impl CompositorVideo for CompositorWayland {
    fn window_enable(&mut self, cfg: &VlcWindowCfg) -> i32 {
        Self::window_enable(self, cfg)
    }

    fn window_disable(&mut self) {
        Self::window_disable(self);
    }

    fn window_destroy(&mut self) {
        Self::window_destroy(self);
    }

    fn can_do_threaded_surface_updates(&self) -> bool {
        Self::can_do_threaded_surface_updates(self)
    }

    fn can_do_combined_surface_updates(&self) -> bool {
        Self::can_do_combined_surface_updates(self)
    }

    fn commit_surface(&mut self) {
        Self::commit_surface(self);
    }

    fn on_surface_position_changed(&mut self, position: QPointF) {
        Self::on_surface_position_changed(self, position);
    }

    fn on_surface_size_changed(&mut self, size: QSizeF) {
        Self::on_surface_size_changed(self, size);
    }

    fn on_surface_scale_changed(&mut self, dpr: f64) {
        Self::on_surface_scale_changed(self, dpr);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    static DESTROY_CALLED: AtomicBool = AtomicBool::new(false);

    fn record_vout_destroy(wnd: &mut VlcWindow) {
        assert!(!wnd.active);
        DESTROY_CALLED.store(true, Ordering::SeqCst);
    }

    #[test]
    fn init_checks_wl_display_and_qtwayland_module() {
        let mut no_display = CompositorWayland::with_parent(QtIntf::new(1), Some(9));
        assert_eq!(no_display.intf().parent_id, Some(9));
        assert_eq!(
            no_display.compositor_type(),
            CompositorType::WaylandCompositor
        );
        assert!(no_display.can_do_threaded_surface_updates());
        assert!(no_display.can_do_combined_surface_updates());

        no_display.set_wl_display_handle(None);
        assert!(!no_display.init());
        assert!(no_display.wayland_impl().is_none());

        let mut no_module = CompositorWayland::new(QtIntf::new(2));
        no_module.set_qtwayland_module_available(false);
        assert!(!no_module.init());

        let mut ok = CompositorWayland::new(QtIntf::new(3));
        assert!(ok.init());
        let impl_state = ok.wayland_impl().expect("qtwayland loaded");
        assert!(impl_state.module_loaded);
        assert!(impl_state.initialized);
        assert_eq!(impl_state.display_handle, Some(1));
    }

    #[test]
    fn make_main_interface_event_filter_and_destroy_lifecycle() {
        let mut compositor = CompositorWayland::new(QtIntf::new(10));
        assert!(compositor.init());

        let cb: AboutToShowQuickWindowCb = Box::new(|qw| {
            qw.window.width = 1920;
            qw.window.height = 1080;
            qw.window.native_dpr = 2.0;
        });
        assert!(compositor.make_main_interface(MainCtx::new(20), Some(cb)));
        assert!(compositor.is_gui_created());
        assert!(compositor
            .compositor_flags()
            .contains(CompositorFlags::CAN_SHOW_PIP));
        assert!(compositor
            .compositor_flags()
            .contains(CompositorFlags::HAS_ACRYLIC));
        assert!(compositor
            .compositor_flags()
            .contains(CompositorFlags::HAS_EXTENDED_FRAME));

        let win = compositor
            .interface_main_window()
            .expect("main window present");
        let win_id = win.id;
        assert!(win.created);
        assert!(win.visible);
        assert!(win.transparent_background);
        assert_eq!(win.width, 1920);
        assert_eq!(win.height, 1080);

        let focus = compositor
            .active_focus_item()
            .expect("root focus item present");
        assert_eq!(focus.object_name, "MainInterfaceRoot");

        // Unrelated event does not unload qtwayland.
        assert!(!compositor.event_filter(Some(win_id), &QEvent::Other(42)));
        assert!(compositor.wayland_impl().is_some());

        // SurfaceAboutToBeDestroyed on m_qmlView unloads qtwayland.
        assert!(!compositor.event_filter(
            Some(win_id),
            &QEvent::PlatformSurface(PlatformSurfaceEventType::SurfaceAboutToBeDestroyed)
        ));
        assert!(compositor.wayland_impl().is_none());

        compositor.destroy_main_interface();
        assert!(!compositor.is_gui_created());
        assert!(compositor.interface_main_window().is_none());
        assert!(compositor.main_ctx().is_none());
    }

    #[test]
    fn vout_window_and_combined_surface_updates_scale_by_dpr() {
        DESTROY_CALLED.store(false, Ordering::SeqCst);

        let mut compositor = CompositorWayland::new(QtIntf::new(5));
        assert!(compositor.init());
        assert!(compositor.make_main_interface(MainCtx::new(6), None));

        {
            let view = compositor.qml_view_mut().expect("view exists");
            let w = view.as_window_mut();
            w.frame_margins = QMargins {
                left: 10,
                top: 20,
                right: 10,
                bottom: 10,
            };
            w.effective_dpr = 2.0;
            w.native_dpr = 2.0;
        }
        compositor.sync_frame_offset();
        assert_eq!(compositor.frame_offset(), QPoint::new(10, 20));

        let mut wnd = VlcWindow {
            id: 77,
            width: 1280,
            height: 720,
            active: false,
        };
        assert!(compositor.setup_vout_window(&mut wnd, Some(record_vout_destroy)));
        assert!(wnd.active);
        // Second window setup is rejected while one is active.
        let mut second = VlcWindow::default();
        assert!(!compositor.setup_vout_window(&mut second, None));

        let cfg = VlcWindowCfg {
            width: 1280,
            height: 720,
            x: 0,
            y: 0,
            ..VlcWindowCfg::default()
        };
        assert_eq!(compositor.window_enable(&cfg), VLC_SUCCESS);
        assert!(compositor.is_window_enabled());

        compositor.on_surface_position_changed(QPointF::new(40.0, 60.0));
        compositor.on_surface_size_changed(QSizeF::new(641.0, 361.0));
        compositor.on_surface_scale_changed(2.0);

        let wl = compositor.wayland_impl().expect("wayland active");
        assert!(wl.pending_commit);
        assert_eq!(wl.commit_count, 0);
        // (10 * 2.0 + 40.0) / 2.0 = 30, (20 * 2.0 + 60.0) / 2.0 = 50
        assert_eq!(wl.position, QPoint::new(30, 50));
        // ceil(641 / 2) = 321, ceil(361 / 2) = 181
        assert_eq!(wl.size, (321, 181));
        assert_eq!(wl.scale, 2.0);

        compositor.commit_surface();
        let wl = compositor.wayland_impl().expect("wayland active");
        assert!(!wl.pending_commit);
        assert_eq!(wl.commit_count, 1);

        compositor.window_disable();
        assert!(!compositor.is_window_enabled());

        compositor.window_destroy();
        assert!(DESTROY_CALLED.load(Ordering::SeqCst));
    }

    #[test]
    fn adjust_quick_window_mask_applies_and_clears_margins() {
        let mut compositor = CompositorWayland::new(QtIntf::new(12));
        assert!(compositor.init());

        let mut ctx = MainCtx::new(13);
        ctx.window_extended_margin = 16;
        ctx.csd_border_size = 4;
        assert!(compositor.make_main_interface(ctx, None));

        compositor.adjust_quick_window_mask();
        let masked_rect = compositor
            .interface_main_window()
            .unwrap()
            .mask
            .rect()
            .expect("mask rect applied");
        assert_eq!(masked_rect, QRect::new(12, 12, 776, 576));

        // When extended margin <= CSD border size, mask is cleared to empty region.
        let mut ctx2 = MainCtx::new(14);
        ctx2.window_extended_margin = 4;
        ctx2.csd_border_size = 4;
        compositor.main_ctx = Some(ctx2);
        compositor.adjust_quick_window_mask();
        assert!(compositor.interface_main_window().unwrap().mask.is_empty());
    }
}
