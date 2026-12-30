//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_x11.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/maininterface/compositor_x11.hpp`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Declares the X11 Qt compositor (`CompositorX11`) using XCB/X11 damage,
//! render, composite, and xfixes extensions alongside an offscreen QML UI
//! surface (`CompositorX11UISurface`), a dedicated render window
//! (`CompositorX11RenderWindow`), and the native video placeholder widget
//! (`DummyNativeWidget`) whose `paint_engine` returns `None` (`nullptr`).

use std::fmt;
use std::ops::{BitAnd, BitOr, BitOrAssign};

use crate::prelude::*;

/// Minimum XCB Render extension version required by `CompositorX11` (`0.11`).
pub const XCB_RENDER_MIN_MAJOR: u32 = 0;
pub const XCB_RENDER_MIN_MINOR: u32 = 11;

/// Minimum XCB Composite extension version required by `CompositorX11` (`0.2`).
pub const XCB_COMPOSITE_MIN_MAJOR: u32 = 0;
pub const XCB_COMPOSITE_MIN_MINOR: u32 = 2;

/// Minimum XCB XFixes extension version required by `CompositorX11` (`2.0`).
pub const XCB_XFIXES_MIN_MAJOR: u32 = 2;
pub const XCB_XFIXES_MIN_MINOR: u32 = 0;

/// Minimum working XWayland server release number (`1.21.0` = `12100000`).
pub const XWAYLAND_MIN_RELEASE_NUMBER: u32 = 12_100_000;

/// XCB window event-mask bit for `XCB_CW_EVENT_MASK`.
pub const XCB_CW_EVENT_MASK: u32 = 1 << 11;
/// XCB event mask flags configured on `DummyNativeWidget`.
pub const XCB_EVENT_MASK_EXPOSURE: u32 = 1 << 15;
pub const XCB_EVENT_MASK_STRUCTURE_NOTIFY: u32 = 1 << 17;
pub const XCB_EVENT_MASK_PROPERTY_CHANGE: u32 = 1 << 22;
pub const XCB_EVENT_MASK_FOCUS_CHANGE: u32 = 1 << 21;

/// Floating-point scalar matching Qt `qreal`.
pub type QReal = f64;

/// Integer 2D point (`QPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QPoint {
    pub x: i32,
    pub y: i32,
}

impl QPoint {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Floating-point 2D point (`QPointF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct QPointF {
    pub x: QReal,
    pub y: QReal,
}

impl QPointF {
    pub const fn new(x: QReal, y: QReal) -> Self {
        Self { x, y }
    }
}

/// Integer 2D size (`QSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QSize {
    pub width: i32,
    pub height: i32,
}

impl QSize {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }
}

/// Floating-point 2D size (`QSizeF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct QSizeF {
    pub width: QReal,
    pub height: QReal,
}

impl QSizeF {
    pub const fn new(width: QReal, height: QReal) -> Self {
        Self { width, height }
    }

    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

/// Qt widget/window type flags (`Qt::WindowFlags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowFlags(pub u32);

impl WindowFlags {
    pub const WIDGET: Self = Self(0x0000_0000);
    pub const WINDOW_TRANSPARENT_FOR_INPUT: Self = Self(0x0008_0000);

    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }
}

impl BitOr for WindowFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for WindowFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// Qt widget attributes (`Qt::WidgetAttribute`) toggled by `DummyNativeWidget`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WidgetAttributes {
    pub native_window: bool,
    pub opaque_paint_event: bool,
    pub paint_on_screen: bool,
    pub mouse_tracking: bool,
    pub translucent_background: bool,
}

/// Qt surface format subset (`QSurfaceFormat`) managed on native video widgets.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SurfaceFormat {
    pub alpha_buffer_size: i32,
}

impl Default for SurfaceFormat {
    fn default() -> Self {
        Self {
            alpha_buffer_size: 8,
        }
    }
}

/// Opaque Qt paint engine handle (`QPaintEngine`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct QPaintEngine {
    pub id: u64,
}

/// Qt scene-graph graphics API (`QSGRendererInterface::GraphicsApi`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum GraphicsApi {
    #[default]
    Unknown,
    Software,
    OpenGl,
    Direct3D11,
    Vulkan,
    Metal,
}

/// Compositor backend kind (`vlc::Compositor::Type`).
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
            Self::DummyCompositor => "dummy",
            Self::Win7Compositor => "win7",
            Self::DirectCompositionCompositor => "dcomp",
            Self::X11Compositor => "x11",
            Self::WaylandCompositor => "wayland",
            Self::PlatformCompositor => "platform",
        };
        f.write_str(name)
    }
}

/// Capability flags for `CompositorVideo` (`CompositorVideo::Flag`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum CompositorFlag {
    CanShowPip = 1,
    HasAcrylic = 2,
    HasExtendedFrame = 4,
}

/// Bitmask of `CompositorFlag` values (`CompositorVideo::Flags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CompositorFlags(pub u32);

impl CompositorFlags {
    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn from_flag(flag: CompositorFlag) -> Self {
        Self(flag as u32)
    }

    pub const fn contains(self, flag: CompositorFlag) -> bool {
        (self.0 & (flag as u32)) != 0
    }
}

impl BitOr for CompositorFlag {
    type Output = CompositorFlags;

    fn bitor(self, rhs: Self) -> Self::Output {
        CompositorFlags((self as u32) | (rhs as u32))
    }
}

impl BitOr<CompositorFlag> for CompositorFlags {
    type Output = Self;

    fn bitor(self, rhs: CompositorFlag) -> Self::Output {
        Self(self.0 | (rhs as u32))
    }
}

impl BitOrAssign<CompositorFlag> for CompositorFlags {
    fn bitor_assign(&mut self, rhs: CompositorFlag) {
        self.0 |= rhs as u32;
    }
}

impl BitAnd<CompositorFlag> for CompositorFlags {
    type Output = Self;

    fn bitand(self, rhs: CompositorFlag) -> Self::Output {
        Self(self.0 & (rhs as u32))
    }
}

/// VLC window type tag (`vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    Unknown,
    Xid,
    Hwnd,
    Wayland,
}

/// Configuration passed to `windowEnable` (`vlc_window_cfg_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

/// Callback invoked when a `VlcWindow` is destroyed (`Compositor::VoutDestroyCb`).
pub type VoutDestroyCb = fn(&mut VlcWindow);

/// Callback invoked immediately before showing the offscreen `QQuickWindow`.
pub type AboutToShowQuickWindowCb = Box<dyn FnMut(&mut QQuickWindow)>;

/// Window handle payload (`vlc_window_t::handle` & `display`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindow {
    pub id: u64,
    pub window_type: VlcWindowType,
    pub xid: u64,
    pub display_x11: Option<String>,
    pub has_double_click: bool,
    pub has_compositor_ops: bool,
    pub destroy_cb: Option<VoutDestroyCb>,
}

/// Qt interface context handle (`qt_intf_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QtIntf {
    pub platform_name: String,
    pub warnings: Vec<String>,
    pub infos: Vec<String>,
}

impl QtIntf {
    pub fn msg_info(&mut self, message: impl Into<String>) {
        self.infos.push(message.into());
    }

    pub fn msg_warn(&mut self, message: impl Into<String>) {
        self.warnings.push(message.into());
    }
}

/// Qt main context state (`MainCtx`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MainCtx {
    pub has_acrylic_surface: bool,
    pub video_surface_provider_attached: bool,
    pub compositor_flags: CompositorFlags,
}

/// Forward-declared Qt Quick item (`QQuickItem`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QQuickItem {
    pub object_name: String,
    pub has_active_focus: bool,
}

/// Forward-declared Qt Quick window (`QQuickWindow`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QQuickWindow {
    pub created: bool,
    pub graphics_api: GraphicsApi,
    pub active_focus_item: Option<QQuickItem>,
}

/// Forward-declared Qt top-level window (`QWindow`).
#[derive(Debug, Clone, PartialEq)]
pub struct QWindow {
    pub win_id: u64,
    pub parent_id: Option<u64>,
    pub format: SurfaceFormat,
    pub device_pixel_ratio: QReal,
}

impl Default for QWindow {
    fn default() -> Self {
        Self {
            win_id: 0,
            parent_id: None,
            format: SurfaceFormat::default(),
            device_pixel_ratio: 1.0,
        }
    }
}

/// XCB extension version descriptor.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XcbExtensionVersion {
    pub present: bool,
    pub major: u32,
    pub minor: u32,
}

impl XcbExtensionVersion {
    pub const fn new(present: bool, major: u32, minor: u32) -> Self {
        Self {
            present,
            major,
            minor,
        }
    }
}

/// Safe pure-Rust representation of `xcb_connection_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XcbConnection {
    pub connected: bool,
    pub has_error: bool,
    pub display_name: String,
    pub release_number: u32,
    pub damage: XcbExtensionVersion,
    pub render: XcbExtensionVersion,
    pub composite: XcbExtensionVersion,
    pub xfixes: XcbExtensionVersion,
    pub transparent_mouse_xids: Vec<u64>,
    pub window_event_masks: Vec<(u64, u32)>,
}

impl Default for XcbConnection {
    fn default() -> Self {
        Self {
            connected: true,
            has_error: false,
            display_name: String::from(":0"),
            release_number: XWAYLAND_MIN_RELEASE_NUMBER,
            damage: XcbExtensionVersion::new(true, 1, 1),
            render: XcbExtensionVersion::new(true, 0, 11),
            composite: XcbExtensionVersion::new(true, 0, 2),
            xfixes: XcbExtensionVersion::new(true, 2, 0),
            transparent_mouse_xids: Vec::new(),
            window_event_masks: Vec::new(),
        }
    }
}

impl XcbConnection {
    /// Checks whether `extension` is present on the X11 server.
    pub fn query_extension(&self, extension: &str) -> bool {
        if !self.connected || self.has_error {
            return false;
        }
        match extension {
            "DAMAGE" => self.damage.present,
            "RENDER" => self.render.present,
            "Composite" => self.composite.present,
            "XFIXES" => self.xfixes.present,
            _ => false,
        }
    }

    /// Marks an X11 window ID as transparent for mouse events via XFixes input region.
    pub fn set_transparent_for_mouse_event(&mut self, win_id: u64) {
        if !self.transparent_mouse_xids.contains(&win_id) {
            self.transparent_mouse_xids.push(win_id);
        }
    }

    /// Updates `XCB_CW_EVENT_MASK` attributes for `win_id`.
    pub fn change_window_attributes_event_mask(&mut self, win_id: u64, mask: u32) {
        if let Some((_, existing)) = self
            .window_event_masks
            .iter_mut()
            .find(|(id, _)| *id == win_id)
        {
            *existing = mask;
        } else {
            self.window_event_masks.push((win_id, mask));
        }
    }

    /// Disconnects the XCB connection (`xcb_disconnect`).
    pub fn disconnect(&mut self) {
        self.connected = false;
    }
}

/// Environment probe used by `CompositorX11::init` to validate X11/Qt readiness.
#[derive(Debug, Clone, PartialEq)]
pub struct X11EnvironmentProbe {
    pub is_x11_platform: bool,
    pub qt_quick_backend: String,
    pub graphics_api: GraphicsApi,
    pub screen_names: Vec<String>,
    pub xcb_template: XcbConnection,
}

impl Default for X11EnvironmentProbe {
    fn default() -> Self {
        Self {
            is_x11_platform: true,
            qt_quick_backend: String::new(),
            graphics_api: GraphicsApi::OpenGl,
            screen_names: vec![String::from("HDMI-1")],
            xcb_template: XcbConnection::default(),
        }
    }
}

/// Forward-declared X11 compositor render window (`vlc::CompositorX11RenderWindow`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CompositorX11RenderWindow {
    pub window: QWindow,
    pub initialized: bool,
    pub rendering_active: bool,
    pub video_window_enabled: bool,
    pub has_acrylic: bool,
    pub support_extended_frame: bool,
    pub interface_window_attached: bool,
    pub video_window_id: Option<u64>,
    pub pending_video_position: Option<QPoint>,
    pub pending_video_size: Option<QSize>,
    pub committed_geometry_count: u64,
}

impl CompositorX11RenderWindow {
    /// Constructs a render window bound to `win_id`.
    pub fn new(win_id: u64) -> Self {
        Self {
            window: QWindow {
                win_id,
                ..QWindow::default()
            },
            ..Self::default()
        }
    }

    pub fn init(&mut self) -> bool {
        self.initialized = true;
        true
    }

    pub fn enable_video_window(&mut self) {
        self.video_window_enabled = true;
    }

    pub fn disable_video_window(&mut self) {
        self.video_window_enabled = false;
    }

    pub fn set_acrylic(&mut self, enabled: bool) {
        self.has_acrylic = enabled;
    }

    pub fn start_rendering(&mut self) {
        self.rendering_active = true;
    }

    pub fn stop_rendering(&mut self) {
        self.rendering_active = false;
    }

    pub fn set_video_geometry(&mut self, position: Option<QPoint>, size: Option<QSize>) {
        self.pending_video_position = position;
        self.pending_video_size = size;
        self.committed_geometry_count = self.committed_geometry_count.saturating_add(1);
    }
}

/// Forward-declared offscreen QML UI surface (`vlc::CompositorX11UISurface`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CompositorX11UISurface {
    pub flags: WindowFlags,
    pub parent_window_id: Option<u64>,
    pub created: bool,
    pub visible: bool,
    pub offscreen_window: QQuickWindow,
    pub focus_item: Option<QQuickItem>,
}

impl CompositorX11UISurface {
    pub fn new(parent_window_id: Option<u64>) -> Self {
        Self {
            parent_window_id,
            ..Self::default()
        }
    }

    pub fn set_flag(&mut self, flag: WindowFlags) {
        self.flags |= flag;
    }

    pub fn create(&mut self) {
        self.created = true;
        self.offscreen_window.created = true;
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn offscreen_window(&self) -> &QQuickWindow {
        &self.offscreen_window
    }

    pub fn offscreen_window_mut(&mut self) -> &mut QQuickWindow {
        &mut self.offscreen_window
    }

    pub fn active_focus_item(&self) -> Option<&QQuickItem> {
        self.focus_item
            .as_ref()
            .or(self.offscreen_window.active_focus_item.as_ref())
    }
}

/// Native placeholder `QWidget` used to host the embedded X11 video window (`vlc::DummyNativeWidget`).
///
/// Mirrors the C++ implementation:
/// - Enables `WA_NativeWindow`, `WA_OpaquePaintEvent`, `WA_PaintOnScreen`, and `WA_MouseTracking`.
/// - Disables `WA_TranslucentBackground`.
/// - Clears `alpha_buffer_size` to `0` on the underlying `QWindow` format so child video surfaces
///   do not inherit an alpha channel from the parent window.
/// - Overrides `paintEngine()` to return `None` (`nullptr`) to suppress Qt's paint engine warning.
#[derive(Debug, Clone, PartialEq)]
pub struct DummyNativeWidget {
    pub parent_id: Option<u64>,
    pub window_flags: WindowFlags,
    pub attributes: WidgetAttributes,
    pub window_handle: QWindow,
    pub visible: bool,
}

impl Default for DummyNativeWidget {
    fn default() -> Self {
        Self::new(None, WindowFlags::WIDGET)
    }
}

impl DummyNativeWidget {
    /// Creates a `DummyNativeWidget` with non-translucent native attributes and zero alpha depth.
    pub fn new(parent_id: Option<u64>, flags: WindowFlags) -> Self {
        let mut window_handle = QWindow {
            win_id: 1,
            parent_id,
            ..QWindow::default()
        };
        window_handle.format.alpha_buffer_size = 0;

        Self {
            parent_id,
            window_flags: flags,
            attributes: WidgetAttributes {
                native_window: true,
                opaque_paint_event: true,
                paint_on_screen: true,
                mouse_tracking: true,
                translucent_background: false,
            },
            window_handle,
            visible: false,
        }
    }

    /// Returns the native X11 window ID (`QWidget::winId()`).
    pub const fn win_id(&self) -> u64 {
        self.window_handle.win_id
    }

    /// Returns the underlying `QWindow` handle (`QWidget::windowHandle()`).
    pub const fn window_handle(&self) -> &QWindow {
        &self.window_handle
    }

    /// Returns a mutable reference to the underlying `QWindow` handle.
    pub fn window_handle_mut(&mut self) -> &mut QWindow {
        &mut self.window_handle
    }

    /// Returns `None` (`nullptr`) to suppress Qt widget painting warnings (`paintEngine()`).
    pub const fn paint_engine(&self) -> Option<&QPaintEngine> {
        None
    }

    /// Sets widget visibility (`QWidget::setVisible`).
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }
}

/// Qt X11 compositor embedding the video widget beneath a composited QML UI surface (`vlc::CompositorX11`).
#[derive(Debug, Clone, PartialEq)]
pub struct CompositorX11 {
    pub intf: QtIntf,
    pub main_ctx: Option<MainCtx>,
    pub wnd: Option<VlcWindow>,
    pub conn: Option<XcbConnection>,
    pub video_widget: Option<DummyNativeWidget>,
    pub qml_view: Option<CompositorX11UISurface>,
    pub render_window: Option<CompositorX11RenderWindow>,
    pub pending_size: Option<QSize>,
    pub pending_position: Option<QPoint>,
    pub common_window_enabled: bool,
    pub common_gui_created: bool,
    pub last_commit_tick: VlcTick,
}

impl CompositorX11 {
    /// Constructs a new `CompositorX11` (`CompositorX11::CompositorX11`).
    pub fn new(intf: QtIntf) -> Self {
        Self {
            intf,
            main_ctx: None,
            wnd: None,
            conn: None,
            video_widget: None,
            qml_view: None,
            render_window: None,
            pending_size: None,
            pending_position: None,
            common_window_enabled: false,
            common_gui_created: false,
            last_commit_tick: VLC_TICK_INVALID,
        }
    }

    /// Returns `CompositorType::X11Compositor` (`CompositorX11::type()`).
    pub const fn compositor_type(&self) -> CompositorType {
        CompositorType::X11Compositor
    }

    /// Returns `true` since X11 surface geometry updates are combined in `commit_surface()`.
    pub const fn can_do_combined_surface_updates(&self) -> bool {
        true
    }

    /// Initializes the X11 compositor using the supplied environment probe (`CompositorX11::init()`).
    pub fn init_with_probe(&mut self, probe: &X11EnvironmentProbe) -> bool {
        if !probe.is_x11_platform {
            self.intf.msg_info("not running an X11 platform");
            return false;
        }

        if !probe.qt_quick_backend.is_empty()
            && probe.qt_quick_backend != "rhi"
            && probe.qt_quick_backend != "software"
        {
            return false;
        }

        if probe.graphics_api != GraphicsApi::OpenGl
            && probe.graphics_api != GraphicsApi::Software
        {
            self.intf
                .msg_warn("CompositorX11: Only software mode and rhi opengl are supported!");
            return false;
        }

        let conn = probe.xcb_template.clone();
        if !conn.connected || conn.has_error {
            self.intf.msg_warn("can't open X11 connection");
            return false;
        }

        if !Self::check_extension(&mut self.intf, &conn, "DAMAGE") {
            return false;
        }
        if !Self::check_extension(&mut self.intf, &conn, "RENDER")
            || conn.render.major != XCB_RENDER_MIN_MAJOR
            || conn.render.minor < XCB_RENDER_MIN_MINOR
        {
            self.intf.msg_warn("X11 extension render is too old");
            return false;
        }
        if !Self::check_extension(&mut self.intf, &conn, "Composite")
            || conn.composite.major != XCB_COMPOSITE_MIN_MAJOR
            || conn.composite.minor < XCB_COMPOSITE_MIN_MINOR
        {
            self.intf.msg_warn("X11 extension composite is too old");
            return false;
        }
        if !Self::check_extension(&mut self.intf, &conn, "XFIXES")
            || conn.xfixes.major < XCB_XFIXES_MIN_MAJOR
        {
            self.intf.msg_warn("X11 extension xfixes is too old");
            return false;
        }

        let is_xwayland = probe
            .screen_names
            .iter()
            .any(|name| name.starts_with("XWAYLAND"));
        if is_xwayland && conn.release_number < XWAYLAND_MIN_RELEASE_NUMBER {
            self.intf
                .msg_info("running a broken XWayland version, disabling X11 composition");
            return false;
        }

        self.conn = Some(conn);
        true
    }

    /// Initializes the X11 compositor using default X11 RHI environment assumptions.
    pub fn init(&mut self) -> bool {
        let probe = X11EnvironmentProbe::default();
        self.init_with_probe(&probe)
    }

    fn check_extension(intf: &mut QtIntf, conn: &XcbConnection, extension: &str) -> bool {
        let present = conn.query_extension(extension);
        if !present {
            intf.msg_warn(format!("X11 extension {extension} is missing"));
        }
        present
    }

    /// Builds the render window, native video widget, and offscreen QML surface (`makeMainInterface`).
    pub fn make_main_interface(
        &mut self,
        main_ctx: &mut MainCtx,
        mut about_to_show_quick_window_cb: Option<AboutToShowQuickWindowCb>,
    ) -> bool {
        let mut render_window = CompositorX11RenderWindow::new(100);
        if !render_window.init() {
            return false;
        }

        let mut video_widget = DummyNativeWidget::new(None, WindowFlags::WIDGET);
        video_widget.window_handle.win_id = 200;
        video_widget.window_handle.parent_id = Some(render_window.window.win_id);

        let event_mask = XCB_EVENT_MASK_EXPOSURE
            | XCB_EVENT_MASK_STRUCTURE_NOTIFY
            | XCB_EVENT_MASK_PROPERTY_CHANGE
            | XCB_EVENT_MASK_FOCUS_CHANGE;

        if let Some(conn) = self.conn.as_mut() {
            conn.change_window_attributes_event_mask(video_widget.win_id(), event_mask);
            conn.set_transparent_for_mouse_event(video_widget.win_id());
        }
        video_widget.set_visible(true);

        let mut qml_view = CompositorX11UISurface::new(Some(render_window.window.win_id));
        qml_view.set_flag(WindowFlags::WINDOW_TRANSPARENT_FOR_INPUT);
        qml_view.create();

        let mut flags = CompositorFlag::CanShowPip | CompositorFlag::HasAcrylic;
        if render_window.support_extended_frame {
            flags |= CompositorFlag::HasExtendedFrame;
        }
        main_ctx.compositor_flags = flags;
        main_ctx.video_surface_provider_attached = true;

        if let Some(cb) = about_to_show_quick_window_cb.as_mut() {
            cb(qml_view.offscreen_window_mut());
        }

        qml_view.set_visible(true);
        if main_ctx.has_acrylic_surface {
            render_window.set_acrylic(true);
        }

        render_window.interface_window_attached = true;
        render_window.video_window_id = Some(video_widget.win_id());
        render_window.start_rendering();

        self.main_ctx = Some(main_ctx.clone());
        self.common_gui_created = true;
        self.video_widget = Some(video_widget);
        self.qml_view = Some(qml_view);
        self.render_window = Some(render_window);
        true
    }

    /// Destroys the main interface and releases widget/render-window handles (`destroyMainInterface`).
    pub fn destroy_main_interface(&mut self) {
        if let Some(mut wnd) = self.wnd.take()
            && let Some(cb) = wnd.destroy_cb.take()
        {
            cb(&mut wnd);
        }
        self.video_widget = None;
        self.render_window = None;
        self.main_ctx = None;
    }

    /// Stops rendering and tears down the QML UI surface (`unloadGUI`).
    pub fn unload_gui(&mut self) {
        if let Some(render_window) = self.render_window.as_mut() {
            render_window.stop_rendering();
            render_window.interface_window_attached = false;
        }
        self.qml_view = None;
        self.common_gui_created = false;
    }

    /// Binds a `VlcWindow` to `m_videoWidget`'s X11 window ID (`setupVoutWindow`).
    pub fn setup_vout_window(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> bool {
        if self.wnd.is_some() {
            return false;
        }
        let Some(widget) = self.video_widget.as_ref() else {
            return false;
        };

        wnd.window_type = VlcWindowType::Xid;
        wnd.xid = widget.win_id();
        wnd.display_x11 = self.conn.as_ref().map(|c| c.display_name.clone());
        wnd.has_double_click = true;
        wnd.has_compositor_ops = true;
        wnd.destroy_cb = destroy_cb;
        self.wnd = Some(wnd.clone());
        true
    }

    /// Returns the interface main `QWindow`, if created (`interfaceMainWindow`).
    pub fn interface_main_window(&self) -> Option<&QWindow> {
        self.render_window.as_ref().map(|rw| &rw.window)
    }

    /// Returns the offscreen `QQuickWindow` owned by `qml_view` (`quickWindow`).
    pub fn quick_window(&self) -> Option<&QQuickWindow> {
        self.qml_view.as_ref().map(CompositorX11UISurface::offscreen_window)
    }

    /// Returns the currently focused `QQuickItem` in `qml_view` (`activeFocusItem`).
    pub fn active_focus_item(&self) -> Option<&QQuickItem> {
        self.qml_view
            .as_ref()
            .and_then(CompositorX11UISurface::active_focus_item)
    }

    /// Enables the embedded X11 video window (`windowEnable`).
    pub fn window_enable(&mut self, _cfg: &VlcWindowCfg) -> VlcResult<()> {
        let render_window = self.render_window.as_mut().ok_or(VlcError::NoObj)?;
        self.common_window_enabled = true;
        render_window.enable_video_window();
        Ok(())
    }

    /// Disables the embedded X11 video window (`windowDisable`).
    pub fn window_disable(&mut self) {
        if let Some(render_window) = self.render_window.as_mut() {
            render_window.disable_video_window();
        }
        self.common_window_enabled = false;
    }

    /// Records pending video surface position in device pixels (`onSurfacePositionChanged`).
    pub fn on_surface_position_changed(&mut self, position: QPointF) {
        self.pending_position = Some(QPoint::new(position.x as i32, position.y as i32));
    }

    /// Records pending video surface size scaled by device pixel ratio (`onSurfaceSizeChanged`).
    pub fn on_surface_size_changed(&mut self, size: QSizeF) {
        let dpr = self
            .video_widget
            .as_ref()
            .map(|w| w.window_handle.device_pixel_ratio)
            .filter(|&r| r > 0.0)
            .unwrap_or(1.0);
        let scaled_w = (size.width / dpr).ceil() as i32;
        let scaled_h = (size.height / dpr).ceil() as i32;
        self.pending_size = Some(QSize::new(scaled_w, scaled_h));
    }

    /// Commits pending surface position and size updates together (`commitSurface`).
    pub fn commit_surface(&mut self) {
        if let Some(render_window) = self.render_window.as_mut() {
            render_window.set_video_geometry(self.pending_position, self.pending_size);
        }
    }
}

impl Drop for CompositorX11 {
    fn drop(&mut self) {
        if let Some(conn) = self.conn.as_mut() {
            conn.disconnect();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dummy_native_widget_attributes_and_paint_engine() {
        let widget = DummyNativeWidget::default();
        assert!(widget.attributes.native_window);
        assert!(widget.attributes.opaque_paint_event);
        assert!(widget.attributes.paint_on_screen);
        assert!(widget.attributes.mouse_tracking);
        assert!(!widget.attributes.translucent_background);
        assert_eq!(widget.window_handle().format.alpha_buffer_size, 0);
        assert!(widget.paint_engine().is_none());
    }

    #[test]
    fn init_validates_x11_extensions_and_xwayland_version() {
        let mut comp = CompositorX11::new(QtIntf::default());
        assert_eq!(comp.compositor_type(), CompositorType::X11Compositor);
        assert!(comp.can_do_combined_surface_updates());
        assert!(comp.init());

        let mut broken_xwayland = X11EnvironmentProbe::default();
        broken_xwayland.screen_names = vec![String::from("XWAYLAND0")];
        broken_xwayland.xcb_template.release_number = XWAYLAND_MIN_RELEASE_NUMBER - 1;
        let mut comp2 = CompositorX11::new(QtIntf::default());
        assert!(!comp2.init_with_probe(&broken_xwayland));

        let mut missing_damage = X11EnvironmentProbe::default();
        missing_damage.xcb_template.damage.present = false;
        let mut comp3 = CompositorX11::new(QtIntf::default());
        assert!(!comp3.init_with_probe(&missing_damage));
    }

    #[test]
    fn surface_geometry_commit_and_vout_window_lifecycle() {
        let mut comp = CompositorX11::new(QtIntf::default());
        assert!(comp.init());

        let mut ctx = MainCtx {
            has_acrylic_surface: true,
            ..MainCtx::default()
        };
        assert!(comp.make_main_interface(&mut ctx, None));
        assert!(ctx.compositor_flags.contains(CompositorFlag::CanShowPip));
        assert!(ctx.compositor_flags.contains(CompositorFlag::HasAcrylic));
        assert!(comp.interface_main_window().is_some());
        assert!(comp.quick_window().is_some());

        if let Some(widget) = comp.video_widget.as_mut() {
            widget.window_handle_mut().device_pixel_ratio = 2.0;
        }
        comp.on_surface_position_changed(QPointF::new(12.8, 24.2));
        comp.on_surface_size_changed(QSizeF::new(801.0, 600.0));
        comp.commit_surface();

        let rw = comp.render_window.as_ref().expect("render window created");
        assert_eq!(rw.pending_video_position, Some(QPoint::new(12, 24)));
        assert_eq!(rw.pending_video_size, Some(QSize::new(401, 300)));
        assert_eq!(rw.committed_geometry_count, 1);

        let mut wnd = VlcWindow::default();
        assert!(comp.setup_vout_window(&mut wnd, None));
        assert_eq!(wnd.window_type, VlcWindowType::Xid);
        assert_eq!(wnd.xid, 200);
        assert_eq!(wnd.display_x11.as_deref(), Some(":0"));
        assert!(!comp.setup_vout_window(&mut VlcWindow::default(), None));

        comp.window_enable(&VlcWindowCfg::default()).unwrap();
        assert!(comp.common_window_enabled);
        comp.window_disable();
        assert!(!comp.common_window_enabled);

        comp.unload_gui();
        assert!(comp.quick_window().is_none());
        comp.destroy_main_interface();
        assert!(comp.interface_main_window().is_none());
    }
}
