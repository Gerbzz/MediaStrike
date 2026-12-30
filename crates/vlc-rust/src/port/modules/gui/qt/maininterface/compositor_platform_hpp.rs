//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_platform.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/maininterface/compositor_platform.hpp`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::HashSet;

/// Standard VLC C integer return code for success (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// Standard VLC C integer return code for generic failure (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// Compositor backend classification (`vlc::Compositor::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CompositorType {
    DummyCompositor,
    Win7Compositor,
    DirectCompositionCompositor,
    X11Compositor,
    WaylandCompositor,
    PlatformCompositor,
}

/// Capability flags for `CompositorVideo` (`CompositorVideo::Flag`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CompositorFlags(u32);

impl CompositorFlags {
    pub const NONE: Self = Self(0);
    pub const CAN_SHOW_PIP: Self = Self(1 << 0);
    pub const HAS_ACRYLIC: Self = Self(1 << 1);
    pub const HAS_EXTENDED_FRAME: Self = Self(1 << 2);

    pub const fn empty() -> Self {
        Self::NONE
    }

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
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

/// Integer 2D size (`QSize`).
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

/// Floating-point 2D size (`QSizeF`).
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

/// Integer 2D rectangle (`QRect`).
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
}

/// Native window handle type (`vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowHandle {
    #[default]
    None,
    Hwnd(u64),
    NsObject(u64),
}

/// Window configuration passed to `windowEnable` (`vlc_window_cfg_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

/// Video output window descriptor (`vlc_window_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindow {
    pub id: u64,
    pub handle: VlcWindowHandle,
    pub width: u32,
    pub height: u32,
    pub enabled: bool,
}

/// Destruction callback invoked when a vout window is torn down (`VoutDestroyCb`).
pub type VoutDestroyCb = fn(&mut VlcWindow);

/// Focusable QML item descriptor (`QQuickItem`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QuickItem {
    pub id: u64,
    pub object_name: String,
    pub has_focus: bool,
}

/// Qt event category relevant to `CompositorPlatform::eventFilter` (`QEvent::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowEventKind {
    DragEnter,
    DragLeave,
    DragMove,
    DragResponse,
    Drop,
    Other(u32),
}

/// Qt event envelope delivered to `event_filter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WindowEvent {
    pub kind: WindowEventKind,
    pub accepted: bool,
}

impl WindowEvent {
    pub const fn new(kind: WindowEventKind) -> Self {
        Self {
            kind,
            accepted: false,
        }
    }
}

/// Surface alpha and format properties (`QSurfaceFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SurfaceFormat {
    pub alpha_buffer_size: u8,
}

/// Resize behavior for `QQuickView` (`QQuickView::ResizeMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QuickResizeMode {
    SizeViewToRootObject,
    #[default]
    SizeRootObjectToView,
}

/// Platform runtime environment probed during `CompositorPlatform::init`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlatformEnvironment {
    pub os_family: PlatformOs,
    pub os_major_version: u32,
    pub qpa_platform_name: String,
    pub qt_quick_backend: String,
}

impl Default for PlatformEnvironment {
    fn default() -> Self {
        #[cfg(target_os = "windows")]
        let os_family = PlatformOs::Windows;
        #[cfg(target_os = "macos")]
        let os_family = PlatformOs::MacOs;
        #[cfg(target_os = "ios")]
        let os_family = PlatformOs::Ios;
        #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "ios")))]
        let os_family = PlatformOs::Other;

        Self {
            os_family,
            os_major_version: 10,
            qpa_platform_name: match os_family {
                PlatformOs::Windows => "windows".to_string(),
                PlatformOs::MacOs => "cocoa".to_string(),
                PlatformOs::Ios => "ios".to_string(),
                PlatformOs::Other => "xcb".to_string(),
            },
            qt_quick_backend: "software".to_string(),
        }
    }
}

/// Host operating system family relevant to `CompositorPlatform::init`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlatformOs {
    Windows,
    MacOs,
    Ios,
    Other,
}

/// Pure-Rust representation of a native `QWindow`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlatformWindow {
    pub id: u64,
    pub native_win_id: u64,
    pub parent_id: Option<u64>,
    pub geometry: Rect,
    pub device_pixel_ratio: f64,
    pub visible: bool,
    pub opacity: f64,
    pub frameless: bool,
    pub transparent_background: bool,
    pub surface_format: SurfaceFormat,
    pub event_filters: HashSet<u64>,
}

impl PlatformWindow {
    pub fn new(id: u64, parent_id: Option<u64>) -> Self {
        Self {
            id,
            native_win_id: id.saturating_mul(0x1000).max(1),
            parent_id,
            geometry: Rect::default(),
            device_pixel_ratio: 1.0,
            visible: false,
            opacity: 1.0,
            frameless: false,
            transparent_background: false,
            surface_format: SurfaceFormat::default(),
            event_filters: HashSet::new(),
        }
    }

    pub fn set_geometry(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.geometry = Rect::new(x, y, width, height);
    }

    pub fn resize(&mut self, size: Size) {
        self.geometry.width = size.width;
        self.geometry.height = size.height;
    }

    pub fn set_position(&mut self, position: Point) {
        self.geometry.x = position.x;
        self.geometry.y = position.y;
    }

    pub fn install_event_filter(&mut self, filter_id: u64) {
        self.event_filters.insert(filter_id);
    }

    pub fn remove_event_filter(&mut self, filter_id: u64) {
        self.event_filters.remove(&filter_id);
    }
}

/// Pure-Rust representation of `QQuickView` (`QQuickWindow` subclass).
#[derive(Debug, Clone, PartialEq)]
pub struct QuickView {
    pub window: PlatformWindow,
    pub resize_mode: QuickResizeMode,
    pub source_url: String,
    pub created: bool,
    pub z_order_raised: bool,
    pub active_focus_item: Option<QuickItem>,
    pub forwarded_events: Vec<WindowEventKind>,
}

impl QuickView {
    pub fn new(id: u64, parent_id: Option<u64>) -> Self {
        Self {
            window: PlatformWindow::new(id, parent_id),
            resize_mode: QuickResizeMode::SizeRootObjectToView,
            source_url: String::new(),
            created: false,
            z_order_raised: false,
            active_focus_item: None,
            forwarded_events: Vec::new(),
        }
    }

    pub fn create(&mut self) {
        self.created = true;
    }

    pub fn raise(&mut self) {
        self.z_order_raised = true;
    }
}

/// Main UI context handle (`MainCtx`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MainCtx {
    pub id: u64,
    pub interface_ready: bool,
}

/// Base contract for Qt video compositors (`vlc::Compositor` + `vlc::CompositorVideo`).
pub trait CompositorVideo {
    fn init(&mut self) -> bool;

    fn make_main_interface(
        &mut self,
        main_ctx: MainCtx,
        about_to_show_quick_window: Option<&mut dyn FnMut(&mut QuickView)>,
    ) -> bool;

    fn destroy_main_interface(&mut self);

    fn unload_gui(&mut self);

    fn setup_vout_window(&mut self, wnd: &mut VlcWindow, destroy_cb: Option<VoutDestroyCb>)
        -> bool;

    fn interface_main_window(&self) -> Option<&PlatformWindow>;

    fn quick_window(&self) -> Option<&QuickView>;

    fn compositor_type(&self) -> CompositorType;

    fn active_focus_item(&self) -> Option<&QuickItem>;

    fn event_filter(&mut self, watched_window_id: u64, event: &mut WindowEvent) -> bool;

    fn can_do_combined_surface_updates(&self) -> bool {
        false
    }

    fn commit_surface(&mut self) {}

    fn window_enable(&mut self, cfg: &VlcWindowCfg) -> i32;

    fn window_disable(&mut self);

    fn on_surface_position_changed(&mut self, position: PointF);

    fn on_surface_size_changed(&mut self, size: SizeF);

    fn on_surface_properties_changed(
        &mut self,
        size: Option<SizeF>,
        position: Option<PointF>,
    ) {
        if let Some(s) = size {
            self.on_surface_size_changed(s);
        }
        if let Some(p) = position {
            self.on_surface_position_changed(p);
        }
        if self.can_do_combined_surface_updates() {
            self.commit_surface();
        }
    }
}

/// Cross-platform Qt compositor (`vlc::CompositorPlatform`) using nested native windows
/// for hardware/platform video embedding beneath a transparent `QQuickView` overlay.
#[derive(Debug, Clone)]
pub struct CompositorPlatform {
    intf_id: u64,
    parent_id: Option<u64>,
    object_id: u64,
    platform_env: PlatformEnvironment,
    main_ctx: Option<MainCtx>,
    gui_flags: CompositorFlags,
    gui_created: bool,
    intf_destroyed: bool,
    vout_bound: bool,
    vout_enabled: bool,
    vout_destroy_cb: Option<VoutDestroyCb>,
    root_window: Option<Box<PlatformWindow>>,
    video_window: Option<PlatformWindow>,
    quick_window: Option<QuickView>,
    pending_size: Option<Size>,
    pending_position: Option<Point>,
}

impl CompositorPlatform {
    /// Constructs a new `CompositorPlatform` bound to `intf_id` and optional `parent_id`.
    pub fn new(intf_id: u64, parent_id: Option<u64>) -> Self {
        Self {
            intf_id,
            parent_id,
            object_id: intf_id.max(1),
            platform_env: PlatformEnvironment::default(),
            main_ctx: None,
            gui_flags: CompositorFlags::empty(),
            gui_created: false,
            intf_destroyed: false,
            vout_bound: false,
            vout_enabled: false,
            vout_destroy_cb: None,
            root_window: None,
            video_window: None,
            quick_window: None,
            pending_size: None,
            pending_position: None,
        }
    }

    /// Constructs a `CompositorPlatform` with an explicit `PlatformEnvironment` for testing/probing.
    pub fn with_environment(
        intf_id: u64,
        parent_id: Option<u64>,
        platform_env: PlatformEnvironment,
    ) -> Self {
        let mut compositor = Self::new(intf_id, parent_id);
        compositor.platform_env = platform_env;
        compositor
    }

    /// Returns the associated `qt_intf_t` identifier.
    pub const fn intf_id(&self) -> u64 {
        self.intf_id
    }

    /// Returns the optional `QObject` parent identifier.
    pub const fn parent_id(&self) -> Option<u64> {
        self.parent_id
    }

    /// Returns the configured GUI composition flags (`CAN_SHOW_PIP | HAS_ACRYLIC`).
    pub const fn gui_flags(&self) -> CompositorFlags {
        self.gui_flags
    }

    /// Returns whether the vout window is currently enabled (`windowEnable`/`windowDisable`).
    pub const fn is_vout_enabled(&self) -> bool {
        self.vout_enabled
    }

    /// Returns the pending surface size queued for the next `commit_surface`.
    pub const fn pending_size(&self) -> Option<Size> {
        self.pending_size
    }

    /// Returns the pending surface position queued for the next `commit_surface`.
    pub const fn pending_position(&self) -> Option<Point> {
        self.pending_position
    }

    /// Returns a mutable reference to the embedded video `QWindow` if present.
    pub fn video_window_mut(&mut self) -> Option<&mut PlatformWindow> {
        self.video_window.as_mut()
    }

    /// Returns a reference to the embedded video `QWindow` if present.
    pub fn video_window(&self) -> Option<&PlatformWindow> {
        self.video_window.as_ref()
    }

    /// Returns a mutable reference to the overlay `QQuickView` if present.
    pub fn quick_window_mut(&mut self) -> Option<&mut QuickView> {
        self.quick_window.as_mut()
    }

    /// Synchronizes the root window dimensions to the child `QQuickView`, mirroring
    /// the Qt `widthChanged`/`heightChanged` signal connections established in `makeMainInterface`.
    pub fn sync_root_dimensions(&mut self, width: i32, height: i32) {
        if let Some(root) = self.root_window.as_mut() {
            root.geometry.width = width;
            root.geometry.height = height;
        }
        if let Some(quick) = self.quick_window.as_mut() {
            quick.window.geometry.width = width;
            quick.window.geometry.height = height;
        }
    }

    /// Tears down the bound vout window through its stored `VoutDestroyCb`, if any.
    pub fn release_vout_window(&mut self, wnd: &mut VlcWindow) {
        if let Some(cb) = self.vout_destroy_cb.take() {
            cb(wnd);
        }
        self.vout_bound = false;
        self.vout_enabled = false;
    }

    fn effective_dpr(&self) -> f64 {
        match self.video_window.as_ref() {
            Some(win) if win.device_pixel_ratio.is_finite() && win.device_pixel_ratio > 0.0 => {
                win.device_pixel_ratio
            }
            _ => 1.0,
        }
    }
}

impl Default for CompositorPlatform {
    fn default() -> Self {
        Self::new(0, None)
    }
}

impl CompositorVideo for CompositorPlatform {
    fn init(&mut self) -> bool {
        let name = self.platform_env.qpa_platform_name.as_str();
        match self.platform_env.os_family {
            PlatformOs::Windows => {
                // Supported on Windows 8+ with qwindows/qdirect2d and non-RHI Qt Quick backends.
                self.platform_env.os_major_version >= 8
                    && (name == "windows" || name == "direct2d")
                    && self.platform_env.qt_quick_backend != "rhi"
            }
            PlatformOs::MacOs | PlatformOs::Ios => name == "cocoa" || name == "ios",
            PlatformOs::Other => false,
        }
    }

    fn make_main_interface(
        &mut self,
        mut main_ctx: MainCtx,
        about_to_show_quick_window: Option<&mut dyn FnMut(&mut QuickView)>,
    ) -> bool {
        main_ctx.interface_ready = true;
        self.main_ctx = Some(main_ctx);
        self.intf_destroyed = false;

        let root_id = self.object_id.saturating_mul(10).saturating_add(1);
        let video_id = self.object_id.saturating_mul(10).saturating_add(2);
        let quick_id = self.object_id.saturating_mul(10).saturating_add(3);

        let mut root = Box::new(PlatformWindow::new(root_id, None));
        let mut video = PlatformWindow::new(video_id, Some(root_id));
        let mut quick = QuickView::new(quick_id, Some(root_id));

        quick.resize_mode = QuickResizeMode::SizeRootObjectToView;
        quick.window.transparent_background = true;
        quick.window.surface_format.alpha_buffer_size = 8;
        quick.create();

        self.gui_flags = CompositorFlags::CAN_SHOW_PIP.union(CompositorFlags::HAS_ACRYLIC);
        self.gui_created = true;

        quick.window.frameless = true;
        // Mirrors the opacity toggle used on qwindows/qdirect2d to activate layered composition.
        quick.window.opacity = 0.0;
        quick.window.opacity = 1.0;

        root.install_event_filter(self.object_id);

        if let Some(cb) = about_to_show_quick_window {
            cb(&mut quick);
        }

        root.visible = true;
        video.visible = true;
        quick.window.visible = true;
        quick.raise();

        self.root_window = Some(root);
        self.video_window = Some(video);
        self.quick_window = Some(quick);

        self.gui_created
    }

    fn destroy_main_interface(&mut self) {
        self.intf_destroyed = true;
        self.main_ctx = None;
        self.video_window = None;
        self.quick_window = None;
        self.root_window = None;
        self.pending_size = None;
        self.pending_position = None;
    }

    fn unload_gui(&mut self) {
        if let Some(root) = self.root_window.as_mut() {
            root.remove_event_filter(self.object_id);
        }
        if let Some(quick) = self.quick_window.as_mut() {
            quick.source_url.clear();
        }
        self.gui_created = false;
        self.gui_flags = CompositorFlags::empty();
    }

    fn setup_vout_window(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> bool {
        if self.vout_bound {
            return false;
        }
        let Some(video) = self.video_window.as_ref() else {
            return false;
        };

        let handle = match self.platform_env.os_family {
            PlatformOs::Windows => VlcWindowHandle::Hwnd(video.native_win_id),
            PlatformOs::MacOs | PlatformOs::Ios => VlcWindowHandle::NsObject(video.native_win_id),
            PlatformOs::Other => return false,
        };

        wnd.handle = handle;
        self.vout_bound = true;
        self.vout_destroy_cb = destroy_cb;
        true
    }

    fn interface_main_window(&self) -> Option<&PlatformWindow> {
        self.root_window.as_deref()
    }

    fn quick_window(&self) -> Option<&QuickView> {
        self.quick_window.as_ref()
    }

    fn compositor_type(&self) -> CompositorType {
        CompositorType::PlatformCompositor
    }

    fn active_focus_item(&self) -> Option<&QuickItem> {
        self.quick_window
            .as_ref()
            .and_then(|quick| quick.active_focus_item.as_ref())
    }

    fn event_filter(&mut self, watched_window_id: u64, event: &mut WindowEvent) -> bool {
        let Some(root) = self.root_window.as_ref() else {
            return false;
        };
        if watched_window_id != root.id {
            return false;
        }
        let Some(quick) = self.quick_window.as_mut() else {
            return false;
        };

        match event.kind {
            WindowEventKind::DragEnter
            | WindowEventKind::DragLeave
            | WindowEventKind::DragMove
            | WindowEventKind::DragResponse
            | WindowEventKind::Drop => {
                event.accepted = true;
                quick.forwarded_events.push(event.kind);
                true
            }
            WindowEventKind::Other(_) => false,
        }
    }

    fn can_do_combined_surface_updates(&self) -> bool {
        true
    }

    fn commit_surface(&mut self) {
        let Some(video) = self.video_window.as_mut() else {
            return;
        };

        match (self.pending_position.take(), self.pending_size.take()) {
            (Some(pos), Some(size)) => {
                video.set_geometry(pos.x, pos.y, size.width, size.height);
            }
            (None, Some(size)) => {
                video.resize(size);
            }
            (Some(pos), None) => {
                video.set_position(pos);
            }
            (None, None) => {}
        }
    }

    fn window_enable(&mut self, cfg: &VlcWindowCfg) -> i32 {
        self.vout_enabled = true;
        if let Some(video) = self.video_window.as_mut() {
            if cfg.width > 0 && cfg.height > 0 {
                video.resize(Size::new(
                    i32::try_from(cfg.width).unwrap_or(i32::MAX),
                    i32::try_from(cfg.height).unwrap_or(i32::MAX),
                ));
            }
        }
        VLC_SUCCESS
    }

    fn window_disable(&mut self) {
        self.vout_enabled = false;
    }

    fn on_surface_position_changed(&mut self, position: PointF) {
        if self.video_window.is_none() {
            return;
        }
        let dpr = self.effective_dpr();
        let px = position.x / dpr;
        let py = position.y / dpr;
        self.pending_position = Some(Point::new(px as i32, py as i32));
    }

    fn on_surface_size_changed(&mut self, size: SizeF) {
        if self.video_window.is_none() {
            return;
        }
        let dpr = self.effective_dpr();
        let w = (size.width / dpr).ceil();
        let h = (size.height / dpr).ceil();
        self.pending_size = Some(Size::new(w as i32, h as i32));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_checks_supported_platforms_and_rhi_exclusion() {
        let win_sw = PlatformEnvironment {
            os_family: PlatformOs::Windows,
            os_major_version: 10,
            qpa_platform_name: "windows".to_string(),
            qt_quick_backend: "software".to_string(),
        };
        assert!(CompositorPlatform::with_environment(1, None, win_sw).init());

        let win_rhi = PlatformEnvironment {
            os_family: PlatformOs::Windows,
            os_major_version: 10,
            qpa_platform_name: "direct2d".to_string(),
            qt_quick_backend: "rhi".to_string(),
        };
        assert!(!CompositorPlatform::with_environment(1, None, win_rhi).init());

        let mac_cocoa = PlatformEnvironment {
            os_family: PlatformOs::MacOs,
            os_major_version: 14,
            qpa_platform_name: "cocoa".to_string(),
            qt_quick_backend: "rhi".to_string(),
        };
        assert!(CompositorPlatform::with_environment(1, None, mac_cocoa).init());
    }

    #[test]
    fn combined_surface_updates_scale_and_commit_geometry() {
        let env = PlatformEnvironment {
            os_family: PlatformOs::Windows,
            os_major_version: 10,
            qpa_platform_name: "windows".to_string(),
            qt_quick_backend: "software".to_string(),
        };
        let mut comp = CompositorPlatform::with_environment(7, None, env);
        assert!(comp.can_do_combined_surface_updates());
        assert_eq!(comp.compositor_type(), CompositorType::PlatformCompositor);

        let mut callback_ran = false;
        let mut cb = |view: &mut QuickView| {
            callback_ran = true;
            view.source_url = "qrc:/MainInterface.qml".to_string();
        };
        assert!(comp.make_main_interface(MainCtx { id: 1, interface_ready: false }, Some(&mut cb)));
        assert!(callback_ran);

        comp.video_window_mut().expect("video window").device_pixel_ratio = 2.0;
        comp.on_surface_properties_changed(
            Some(SizeF::new(1921.0, 1080.0)),
            Some(PointF::new(20.5, 40.0)),
        );

        assert!(comp.pending_position().is_none());
        assert!(comp.pending_size().is_none());
        let video = comp.video_window().expect("video window");
        assert_eq!(video.geometry, Rect::new(10, 20, 961, 540));
    }

    #[test]
    fn event_filter_forwards_only_drag_and_drop_events_from_root() {
        let env = PlatformEnvironment {
            os_family: PlatformOs::MacOs,
            os_major_version: 14,
            qpa_platform_name: "cocoa".to_string(),
            qt_quick_backend: "software".to_string(),
        };
        let mut comp = CompositorPlatform::with_environment(3, None, env);
        assert!(comp.make_main_interface(MainCtx::default(), None));

        let root_id = comp.interface_main_window().expect("root window").id;
        let mut drop_ev = WindowEvent::new(WindowEventKind::Drop);
        assert!(comp.event_filter(root_id, &mut drop_ev));
        assert!(drop_ev.accepted);

        let mut other_ev = WindowEvent::new(WindowEventKind::Other(99));
        assert!(!comp.event_filter(root_id, &mut other_ev));
        assert!(!other_ev.accepted);

        assert_eq!(
            comp.quick_window().expect("quick window").forwarded_events,
            vec![WindowEventKind::Drop]
        );
    }

    #[test]
    fn vout_setup_enable_disable_and_unload_lifecycle() {
        fn on_destroy(wnd: &mut VlcWindow) {
            wnd.handle = VlcWindowHandle::None;
        }

        let env = PlatformEnvironment {
            os_family: PlatformOs::Windows,
            os_major_version: 11,
            qpa_platform_name: "windows".to_string(),
            qt_quick_backend: "software".to_string(),
        };
        let mut comp = CompositorPlatform::with_environment(5, Some(99), env);
        assert!(comp.make_main_interface(MainCtx::default(), None));
        assert!(comp.gui_flags().contains(CompositorFlags::CAN_SHOW_PIP));
        assert!(comp.gui_flags().contains(CompositorFlags::HAS_ACRYLIC));

        let mut wnd = VlcWindow {
            id: 42,
            ..VlcWindow::default()
        };
        assert!(comp.setup_vout_window(&mut wnd, Some(on_destroy)));
        assert!(!comp.setup_vout_window(&mut wnd, None));
        assert!(matches!(wnd.handle, VlcWindowHandle::Hwnd(h) if h > 0));

        assert_eq!(
            comp.window_enable(&VlcWindowCfg {
                is_fullscreen: false,
                is_decorated: true,
                width: 1280,
                height: 720,
            }),
            VLC_SUCCESS
        );
        assert!(comp.is_vout_enabled());
        comp.window_disable();
        assert!(!comp.is_vout_enabled());

        comp.unload_gui();
        assert!(comp.interface_main_window().expect("root").event_filters.is_empty());
        comp.release_vout_window(&mut wnd);
        assert_eq!(wnd.handle, VlcWindowHandle::None);
        comp.destroy_main_interface();
        assert!(comp.interface_main_window().is_none());
        assert!(comp.quick_window().is_none());
    }
}
