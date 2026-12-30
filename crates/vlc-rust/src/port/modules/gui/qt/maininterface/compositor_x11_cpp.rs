//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_x11.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/maininterface/compositor_x11.cpp` (~337 LOC)
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (GNU General Public License v2.0 or later)
//!
//! This module implements the Qt/X11 video compositor orchestration logic in safe,
//! self-contained pure Rust: X11/XCB extension verification (`DAMAGE`, `RENDER`,
//! `Composite`, `XFIXES`), XWayland version gating, `DummyNativeWidget` surface
//! attribute/alpha-channel setup, video/UI window lifecycle, and DPR-aware
//! deferred geometry commits.

use crate::prelude::*;
use std::collections::HashMap;

/// Minimum required XCB Render major version (`0.11+` for Blend mode operators).
pub const XCB_RENDER_MIN_MAJOR_VERSION: u32 = 0;
/// Minimum required XCB Render minor version (`0.11+` for Blend mode operators).
pub const XCB_RENDER_MIN_MINOR_VERSION: u32 = 11;

/// Minimum required XCB Composite major version (`0.2+` for `NameWindowPixmap`).
pub const XCB_COMPOSITE_MIN_MAJOR_VERSION: u32 = 0;
/// Minimum required XCB Composite minor version (`0.2+` for `NameWindowPixmap`).
pub const XCB_COMPOSITE_MIN_MINOR_VERSION: u32 = 2;

/// Minimum required XCB XFixes major version (`2.0+` for `SetWindowShapeRegion`).
pub const XCB_XFIXES_MIN_MAJOR_VERSION: u32 = 2;
/// Minimum required XCB XFixes minor version (`2.0+` for `SetWindowShapeRegion`).
pub const XCB_XFIXES_MIN_MINOR_VERSION: u32 = 0;

/// Minimum required XCB Damage major version.
pub const XCB_DAMAGE_MAJOR_VERSION: u32 = 1;
/// Minimum required XCB Damage minor version.
pub const XCB_DAMAGE_MINOR_VERSION: u32 = 1;

/// Minimum XWayland `release_number` (`12100000u`) without broken X11 composition.
pub const XWAYLAND_MIN_RELEASE_NUMBER: u32 = 12_100_000;

/// Screen name prefix identifying an XWayland output.
pub const XWAYLAND_SCREEN_PREFIX: &str = "XWAYLAND";

/// XCB window attribute mask bit for event mask (`XCB_CW_EVENT_MASK`).
pub const XCB_CW_EVENT_MASK: u32 = 1 << 11;
/// XCB event mask: exposure events (`XCB_EVENT_MASK_EXPOSURE`).
pub const XCB_EVENT_MASK_EXPOSURE: u32 = 1 << 15;
/// XCB event mask: structure notify events (`XCB_EVENT_MASK_STRUCTURE_NOTIFY`).
pub const XCB_EVENT_MASK_STRUCTURE_NOTIFY: u32 = 1 << 17;
/// XCB event mask: focus change events (`XCB_EVENT_MASK_FOCUS_CHANGE`).
pub const XCB_EVENT_MASK_FOCUS_CHANGE: u32 = 1 << 21;
/// XCB event mask: property change events (`XCB_EVENT_MASK_PROPERTY_CHANGE`).
pub const XCB_EVENT_MASK_PROPERTY_CHANGE: u32 = 1 << 22;

/// Combined event mask applied to the X11 native video widget.
pub const VIDEO_WIDGET_EVENT_MASK: u32 = XCB_EVENT_MASK_EXPOSURE
    | XCB_EVENT_MASK_STRUCTURE_NOTIFY
    | XCB_EVENT_MASK_PROPERTY_CHANGE
    | XCB_EVENT_MASK_FOCUS_CHANGE;

/// Required X11 extension names checked during [`CompositorX11::init`].
pub const EXT_DAMAGE: &str = "DAMAGE";
pub const EXT_RENDER: &str = "RENDER";
pub const EXT_COMPOSITE: &str = "Composite";
pub const EXT_XFIXES: &str = "XFIXES";

/// Compositor backend identifier (`vlc::Compositor::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CompositorType {
    DummyCompositor,
    Win7Compositor,
    DirectCompositionCompositor,
    X11Compositor,
    WaylandCompositor,
    PlatformCompositor,
}

/// Compositor capability flags (`vlc::CompositorVideo::Flags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CompositorFlags(pub u32);

impl CompositorFlags {
    pub const NONE: Self = Self(0);
    pub const CAN_SHOW_PIP: Self = Self(1 << 0);
    pub const HAS_ACRYLIC: Self = Self(1 << 1);
    pub const HAS_EXTENDED_FRAME: Self = Self(1 << 2);

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Qt Quick graphics API (`QSGRendererInterface::GraphicsApi`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GraphicsApi {
    Unknown,
    Software,
    OpenVg,
    OpenGl,
    Direct3d11,
    Vulkan,
    Metal,
    Null,
}

/// Integer 2D point (`QPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// Floating-point 2D point (`QPointF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PointF {
    pub x: f64,
    pub y: f64,
}

/// Integer 2D size (`QSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

/// Floating-point 2D size (`QSizeF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SizeF {
    pub width: f64,
    pub height: f64,
}

/// Widget attribute flags mirrored from `Qt::WidgetAttribute`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WidgetAttribute {
    NativeWindow,
    OpaquePaintEvent,
    PaintOnScreen,
    MouseTracking,
    TranslucentBackground,
}

/// Window type flags mirrored from `Qt::WindowType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowFlag {
    WindowTransparentForInput,
}

/// Surface pixel format (`QSurfaceFormat`), preserving alpha buffer control.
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

/// Native widget hosting the embedded X11 video surface (`vlc::DummyNativeWidget`).
///
/// Forces `alpha_buffer_size = 0` on the underlying window format so that
/// inheriting an alpha channel from a parent window does not render the
/// video surface semi-transparent.
#[derive(Debug, Clone, PartialEq)]
pub struct DummyNativeWidget {
    pub win_id: u32,
    pub visible: bool,
    pub device_pixel_ratio: f64,
    pub surface_format: SurfaceFormat,
    pub attributes: WidgetAttributesState,
    pub has_parent: bool,
    pub event_mask: u32,
    pub transparent_for_mouse: bool,
}

/// Tracked Qt widget attributes on [`DummyNativeWidget`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WidgetAttributesState {
    pub native_window: bool,
    pub opaque_paint_event: bool,
    pub paint_on_screen: bool,
    pub mouse_tracking: bool,
    pub translucent_background: bool,
}

impl DummyNativeWidget {
    /// Constructs a `DummyNativeWidget` mirroring the upstream C++ constructor:
    /// sets native/opaque/paint-on-screen/mouse-tracking attributes, disables
    /// translucent background, and forces `alpha_buffer_size` to `0`.
    pub fn new(win_id: u32, initial_format: SurfaceFormat, device_pixel_ratio: f64) -> Self {
        let mut format = initial_format;
        format.alpha_buffer_size = 0;

        Self {
            win_id,
            visible: false,
            device_pixel_ratio: if device_pixel_ratio > 0.0 {
                device_pixel_ratio
            } else {
                1.0
            },
            surface_format: format,
            attributes: WidgetAttributesState {
                native_window: true,
                opaque_paint_event: true,
                paint_on_screen: true,
                mouse_tracking: true,
                translucent_background: false,
            },
            has_parent: false,
            event_mask: 0,
            transparent_for_mouse: false,
        }
    }

    /// Mirrors `DummyNativeWidget::paintEngine() const { return nullptr; }`.
    pub const fn paint_engine(&self) -> Option<()> {
        None
    }

    pub const fn win_id(&self) -> u32 {
        self.win_id
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn set_attribute(&mut self, attr: WidgetAttribute, enabled: bool) {
        match attr {
            WidgetAttribute::NativeWindow => self.attributes.native_window = enabled,
            WidgetAttribute::OpaquePaintEvent => self.attributes.opaque_paint_event = enabled,
            WidgetAttribute::PaintOnScreen => self.attributes.paint_on_screen = enabled,
            WidgetAttribute::MouseTracking => self.attributes.mouse_tracking = enabled,
            WidgetAttribute::TranslucentBackground => {
                self.attributes.translucent_background = enabled
            }
        }
    }
}

/// VLC window type (`vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    Dummy,
    Xid,
    Wayland,
    Hwnd,
    NsObject,
}

/// VLC window handle union (`vlc_window_handle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowHandle {
    #[default]
    None,
    Xid(u32),
}

/// VLC window configuration (`vlc_window_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

/// Destroy callback signature (`Compositor::VoutDestroyCb`).
pub type VoutDestroyCb = fn(&mut VlcWindow);

/// VLC video output window descriptor (`vlc_window_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub handle: VlcWindowHandle,
    pub display_x11: Option<String>,
    pub has_destroy_cb: bool,
}

/// Version pair reported by an X11 extension query.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct XcbExtensionVersion {
    pub major: u32,
    pub minor: u32,
}

/// Active XCB connection state tracked by [`CompositorX11`].
#[derive(Debug, Clone, PartialEq)]
pub struct XcbConnectionState {
    pub connected: bool,
    pub has_error: bool,
    pub display_string: String,
    pub release_number: Option<u32>,
    pub extensions: HashMap<String, XcbExtensionVersion>,
    pub applied_window_masks: Vec<(u32, u32)>,
    pub transparent_mouse_windows: Vec<u32>,
}

impl Default for XcbConnectionState {
    fn default() -> Self {
        Self {
            connected: false,
            has_error: false,
            display_string: ":0".to_string(),
            release_number: Some(XWAYLAND_MIN_RELEASE_NUMBER),
            extensions: HashMap::new(),
            applied_window_masks: Vec::new(),
            transparent_mouse_windows: Vec::new(),
        }
    }
}

impl XcbConnectionState {
    /// Creates a connection state pre-populated with all required X11 extensions
    /// (`DAMAGE`, `RENDER` 0.11, `Composite` 0.2, `XFIXES` 2.0).
    pub fn with_required_extensions() -> Self {
        let mut extensions = HashMap::new();
        extensions.insert(
            EXT_DAMAGE.to_string(),
            XcbExtensionVersion {
                major: XCB_DAMAGE_MAJOR_VERSION,
                minor: XCB_DAMAGE_MINOR_VERSION,
            },
        );
        extensions.insert(
            EXT_RENDER.to_string(),
            XcbExtensionVersion {
                major: XCB_RENDER_MIN_MAJOR_VERSION,
                minor: XCB_RENDER_MIN_MINOR_VERSION,
            },
        );
        extensions.insert(
            EXT_COMPOSITE.to_string(),
            XcbExtensionVersion {
                major: XCB_COMPOSITE_MIN_MAJOR_VERSION,
                minor: XCB_COMPOSITE_MIN_MINOR_VERSION,
            },
        );
        extensions.insert(
            EXT_XFIXES.to_string(),
            XcbExtensionVersion {
                major: XCB_XFIXES_MIN_MAJOR_VERSION,
                minor: XCB_XFIXES_MIN_MINOR_VERSION,
            },
        );
        Self {
            connected: true,
            has_error: false,
            display_string: ":0".to_string(),
            release_number: Some(XWAYLAND_MIN_RELEASE_NUMBER),
            extensions,
            applied_window_masks: Vec::new(),
            transparent_mouse_windows: Vec::new(),
        }
    }

    pub fn query_extension(&self, name: &str) -> Option<XcbExtensionVersion> {
        self.extensions.get(name).copied()
    }

    pub fn change_window_attributes(&mut self, win_id: u32, mask: u32, values: u32) {
        if mask == XCB_CW_EVENT_MASK {
            self.applied_window_masks.push((win_id, values));
        }
    }

    pub fn set_transparent_for_mouse_event(&mut self, win_id: u32) {
        if !self.transparent_mouse_windows.contains(&win_id) {
            self.transparent_mouse_windows.push(win_id);
        }
    }
}

/// Platform environment snapshot inspected during [`CompositorX11::init`].
#[derive(Debug, Clone, PartialEq)]
pub struct X11Environment {
    pub is_x11_platform: bool,
    pub qt_quick_backend: String,
    pub graphics_api: GraphicsApi,
    pub screen_names: Vec<String>,
    pub x11_display_name: Option<String>,
    pub xcb_connection: XcbConnectionState,
    pub accessibility_enabled: bool,
}

impl Default for X11Environment {
    fn default() -> Self {
        Self {
            is_x11_platform: true,
            qt_quick_backend: String::new(),
            graphics_api: GraphicsApi::OpenGl,
            screen_names: vec!["DP-1".to_string()],
            x11_display_name: Some(":0".to_string()),
            xcb_connection: XcbConnectionState::with_required_extensions(),
            accessibility_enabled: true,
        }
    }
}

/// Main interface context (`MainCtx`) properties consumed by [`CompositorX11`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MainCtx {
    pub has_acrylic_surface: bool,
}

/// Offscreen Quick window owned by [`CompositorX11UISurface`].
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OffscreenQuickWindow {
    pub created: bool,
    pub initialized_by_callback: bool,
}

impl OffscreenQuickWindow {
    pub fn create(&mut self) {
        self.created = true;
    }
}

/// QML UI surface (`vlc::CompositorX11UISurface`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CompositorX11UISurface {
    pub transparent_for_input: bool,
    pub has_parent: bool,
    pub created: bool,
    pub visible: bool,
    pub offscreen_window: Option<OffscreenQuickWindow>,
    pub active_focus_item_id: Option<u64>,
}

impl CompositorX11UISurface {
    pub fn new() -> Self {
        Self {
            transparent_for_input: false,
            has_parent: false,
            created: false,
            visible: false,
            offscreen_window: Some(OffscreenQuickWindow::default()),
            active_focus_item_id: None,
        }
    }

    pub fn set_flag(&mut self, flag: WindowFlag, enabled: bool) {
        match flag {
            WindowFlag::WindowTransparentForInput => self.transparent_for_input = enabled,
        }
    }

    pub fn create(&mut self) {
        self.created = true;
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn get_offscreen_window(&self) -> Option<&OffscreenQuickWindow> {
        self.offscreen_window.as_ref()
    }

    pub fn get_offscreen_window_mut(&mut self) -> Option<&mut OffscreenQuickWindow> {
        self.offscreen_window.as_mut()
    }

    pub fn active_focus_item(&self) -> Option<u64> {
        self.active_focus_item_id
    }
}

/// X11 render window (`vlc::CompositorX11RenderWindow`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CompositorX11RenderWindow {
    pub initialized: bool,
    pub init_should_succeed: bool,
    pub extended_frame_supported: bool,
    pub has_acrylic: bool,
    pub video_window_enabled: bool,
    pub rendering_active: bool,
    pub interface_window_attached: bool,
    pub video_window_attached: bool,
    pub video_position: Option<Point>,
    pub video_size: Option<Size>,
}

impl Default for CompositorX11RenderWindow {
    fn default() -> Self {
        Self {
            initialized: false,
            init_should_succeed: true,
            extended_frame_supported: false,
            has_acrylic: false,
            video_window_enabled: false,
            rendering_active: false,
            interface_window_attached: false,
            video_window_attached: false,
            video_position: None,
            video_size: None,
        }
    }
}

impl CompositorX11RenderWindow {
    pub fn init(&mut self) -> bool {
        if !self.init_should_succeed {
            return false;
        }
        self.initialized = true;
        true
    }

    pub fn enable_video_window(&mut self) {
        self.video_window_enabled = true;
    }

    pub fn disable_video_window(&mut self) {
        self.video_window_enabled = false;
    }

    pub const fn support_extended_frame(&self) -> bool {
        self.extended_frame_supported
    }

    pub fn set_acrylic(&mut self, enable: bool) {
        self.has_acrylic = enable;
    }

    pub fn set_interface_window(&mut self, attached: bool) {
        self.interface_window_attached = attached;
    }

    pub fn set_video_window(&mut self, attached: bool) {
        self.video_window_attached = attached;
    }

    pub fn start_rendering(&mut self) {
        self.rendering_active = true;
    }

    pub fn stop_rendering(&mut self) {
        self.rendering_active = false;
    }

    pub fn set_video_geometry(&mut self, position: Option<Point>, size: Option<Size>) {
        self.video_position = position;
        self.video_size = size;
    }
}

/// Checks whether an X11 extension is present on the connection (`checkExtensionPresent`).
pub fn check_extension_present(conn: &XcbConnectionState, extension: &str) -> bool {
    conn.query_extension(extension).is_some()
}

/// Checks whether an X11 extension is present and meets `(min_major, min_minor)`.
///
/// Mirrors `checkExtensionPresent` + `REGISTER_XCB_EXTENSION` in `compositor_x11.cpp`:
/// - `RENDER`: requires `major == 0 && minor >= 11` (or newer major)
/// - `Composite`: requires `major == 0 && minor >= 2` (or newer major)
/// - `XFIXES`: requires `major >= 2`
/// - `DAMAGE`: requires `major >= 1`
pub fn verify_xcb_extension(
    conn: &XcbConnectionState,
    extension: &str,
    min_major: u32,
    min_minor: u32,
) -> bool {
    let Some(ver) = conn.query_extension(extension) else {
        return false;
    };
    (ver.major, ver.minor) >= (min_major, min_minor)
}

/// Evaluates whether `QT_QUICK_BACKEND` allows X11 RHI OpenGL or software composition.
pub fn is_supported_scene_graph_backend(backend: &str) -> bool {
    backend.is_empty() || backend == "rhi" || backend == "software"
}

/// Evaluates whether `QQuickWindow::graphicsApi()` is supported by `CompositorX11`.
pub const fn is_supported_graphics_api(api: GraphicsApi) -> bool {
    matches!(api, GraphicsApi::OpenGl | GraphicsApi::Software)
}

/// Checks if any screen name begins with `"XWAYLAND"`.
pub fn is_xwayland_session(screen_names: &[String]) -> bool {
    screen_names
        .iter()
        .any(|name| name.starts_with(XWAYLAND_SCREEN_PREFIX))
}

/// Pure-Rust port of `vlc::CompositorX11` (`modules/gui/qt/maininterface/compositor_x11.cpp`).
#[derive(Debug)]
pub struct CompositorX11 {
    conn: Option<XcbConnectionState>,
    x11_display_name: Option<String>,
    main_ctx: Option<MainCtx>,
    video_widget: Option<DummyNativeWidget>,
    qml_view: Option<CompositorX11UISurface>,
    render_window: Option<CompositorX11RenderWindow>,
    pending_size: Option<Size>,
    pending_position: Option<Point>,
    vout_window: Option<VlcWindow>,
    vout_destroy_cb: Option<VoutDestroyCb>,
    common_window_enabled: bool,
    common_gui_created: bool,
    common_gui_flags: CompositorFlags,
    accessibility_factory_installed: bool,
    diagnostics: Vec<String>,
}

impl Default for CompositorX11 {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for CompositorX11 {
    /// Mirrors `CompositorX11::~CompositorX11()`: disconnects `m_conn` if open.
    fn drop(&mut self) {
        self.disconnect_xcb();
    }
}

impl CompositorX11 {
    /// Constructs a new uninitialized [`CompositorX11`] instance.
    pub fn new() -> Self {
        Self {
            conn: None,
            x11_display_name: None,
            main_ctx: None,
            video_widget: None,
            qml_view: None,
            render_window: None,
            pending_size: None,
            pending_position: None,
            vout_window: None,
            vout_destroy_cb: None,
            common_window_enabled: false,
            common_gui_created: false,
            common_gui_flags: CompositorFlags::NONE,
            accessibility_factory_installed: false,
            diagnostics: Vec::new(),
        }
    }

    fn disconnect_xcb(&mut self) {
        if let Some(mut conn) = self.conn.take() {
            conn.connected = false;
        }
    }

    /// Returns diagnostic/log messages recorded during initialization or checks.
    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }

    /// Returns the compositor type (`CompositorType::X11Compositor`).
    pub const fn compositor_type(&self) -> CompositorType {
        CompositorType::X11Compositor
    }

    /// Returns `true` as `CompositorX11` batches position and size updates into [`Self::commit_surface`].
    pub const fn can_do_combined_surface_updates(&self) -> bool {
        true
    }

    /// Mirrors `CompositorX11::windowEnable(const vlc_window_cfg_t *)`.
    pub fn window_enable(&mut self, _cfg: &VlcWindowCfg) -> VlcResult<()> {
        let render_window = self
            .render_window
            .as_mut()
            .ok_or_else(|| VlcError::NoObj)?;
        self.common_window_enabled = true;
        render_window.enable_video_window();
        Ok(())
    }

    /// Mirrors `CompositorX11::windowDisable()`.
    pub fn window_disable(&mut self) {
        if let Some(render_window) = self.render_window.as_mut() {
            render_window.disable_video_window();
        }
        self.common_window_enabled = false;
    }

    /// Mirrors `CompositorX11::init()`.
    ///
    /// Validates:
    /// 1. Running on an X11 platform (`QX11Application`).
    /// 2. `QT_QUICK_BACKEND` is empty, `"rhi"`, or `"software"`.
    /// 3. `QQuickWindow::graphicsApi()` is `OpenGL` or `Software`.
    /// 4. Separate XCB connection succeeds without connection error.
    /// 5. Required extensions (`DAMAGE`, `RENDER` >= 0.11, `Composite` >= 0.2, `XFIXES` >= 2.0).
    /// 6. If running on XWayland, `release_number >= 12100000`.
    pub fn init(&mut self, env: &X11Environment) -> bool {
        self.diagnostics.clear();

        if !env.is_x11_platform {
            self.diagnostics
                .push("not running an X11 platform".to_string());
            return false;
        }

        if !is_supported_scene_graph_backend(&env.qt_quick_backend) {
            return false;
        }

        if !is_supported_graphics_api(env.graphics_api) {
            self.diagnostics.push(
                "CompositorX11: Only software mode and rhi opengl are supported!".to_string(),
            );
            return false;
        }

        if !env.xcb_connection.connected || env.xcb_connection.has_error {
            self.diagnostics
                .push("can't open X11 connection".to_string());
            return false;
        }

        let mut conn = env.xcb_connection.clone();
        conn.connected = true;

        if !check_extension_present(&conn, EXT_DAMAGE) {
            self.diagnostics
                .push(format!("X11 extension {EXT_DAMAGE} is missing"));
            return false;
        }
        if !verify_xcb_extension(&conn, EXT_DAMAGE, 1, 0) {
            self.diagnostics
                .push("X11 extension damage is too old".to_string());
            return false;
        }

        if !check_extension_present(&conn, EXT_RENDER) {
            self.diagnostics
                .push(format!("X11 extension {EXT_RENDER} is missing"));
            return false;
        }
        if !verify_xcb_extension(
            &conn,
            EXT_RENDER,
            XCB_RENDER_MIN_MAJOR_VERSION,
            XCB_RENDER_MIN_MINOR_VERSION,
        ) {
            self.diagnostics
                .push("X11 extension render is too old".to_string());
            return false;
        }

        if !check_extension_present(&conn, EXT_COMPOSITE) {
            self.diagnostics
                .push(format!("X11 extension {EXT_COMPOSITE} is missing"));
            return false;
        }
        if !verify_xcb_extension(
            &conn,
            EXT_COMPOSITE,
            XCB_COMPOSITE_MIN_MAJOR_VERSION,
            XCB_COMPOSITE_MIN_MINOR_VERSION,
        ) {
            self.diagnostics
                .push("X11 extension composite is too old".to_string());
            return false;
        }

        if !check_extension_present(&conn, EXT_XFIXES) {
            self.diagnostics
                .push(format!("X11 extension {EXT_XFIXES} is missing"));
            return false;
        }
        if !verify_xcb_extension(
            &conn,
            EXT_XFIXES,
            XCB_XFIXES_MIN_MAJOR_VERSION,
            XCB_XFIXES_MIN_MINOR_VERSION,
        ) {
            self.diagnostics
                .push("X11 extension xfixes is too old".to_string());
            return false;
        }

        if is_xwayland_session(&env.screen_names) {
            match conn.release_number {
                None => {
                    self.diagnostics
                        .push("error checking for XWayland version".to_string());
                    return false;
                }
                Some(release) if release < XWAYLAND_MIN_RELEASE_NUMBER => {
                    self.diagnostics.push(
                        "running a broken XWayland version, disabling X11 composition".to_string(),
                    );
                    return false;
                }
                Some(_) => {}
            }
        }

        if env.accessibility_enabled {
            self.accessibility_factory_installed = true;
        }

        self.x11_display_name = env
            .x11_display_name
            .clone()
            .or_else(|| Some(conn.display_string.clone()));
        self.conn = Some(conn);
        true
    }

    /// Mirrors `CompositorX11::makeMainInterface(MainCtx*, callback)` with default
    /// render-window configuration (`device_pixel_ratio = 1.0`, `video_win_id = 1`).
    pub fn make_main_interface<F>(
        &mut self,
        main_ctx: MainCtx,
        about_to_show_quick_window: Option<F>,
    ) -> bool
    where
        F: FnOnce(&mut OffscreenQuickWindow),
    {
        self.make_main_interface_with_options(
            main_ctx,
            CompositorX11RenderWindow::default(),
            1,
            1.0,
            about_to_show_quick_window,
        )
    }

    /// Full parameterized form of `CompositorX11::makeMainInterface`.
    pub fn make_main_interface_with_options<F>(
        &mut self,
        main_ctx: MainCtx,
        render_window_cfg: CompositorX11RenderWindow,
        video_win_id: u32,
        device_pixel_ratio: f64,
        about_to_show_quick_window: Option<F>,
    ) -> bool
    where
        F: FnOnce(&mut OffscreenQuickWindow),
    {
        self.main_ctx = Some(main_ctx);

        let mut render_window = render_window_cfg;
        if !render_window.init() {
            return false;
        }

        let mut video_widget =
            DummyNativeWidget::new(video_win_id, SurfaceFormat::default(), device_pixel_ratio);
        video_widget.has_parent = true;
        video_widget.event_mask = VIDEO_WIDGET_EVENT_MASK;
        video_widget.transparent_for_mouse = true;
        video_widget.set_visible(true);

        if let Some(conn) = self.conn.as_mut() {
            conn.change_window_attributes(
                video_widget.win_id(),
                XCB_CW_EVENT_MASK,
                VIDEO_WIDGET_EVENT_MASK,
            );
            conn.set_transparent_for_mouse_event(video_widget.win_id());
        }

        let mut qml_view = CompositorX11UISurface::new();
        qml_view.set_flag(WindowFlag::WindowTransparentForInput, true);
        qml_view.has_parent = true;
        qml_view.create();

        let mut flags = CompositorFlags::CAN_SHOW_PIP.union(CompositorFlags::HAS_ACRYLIC);
        if render_window.support_extended_frame() {
            flags = flags.union(CompositorFlags::HAS_EXTENDED_FRAME);
        }

        let Some(offscreen) = qml_view.get_offscreen_window_mut() else {
            return false;
        };
        offscreen.create();

        // Mirrors commonGUICreate(m_renderWindow.get(), m_qmlView.get(), flags).
        self.common_gui_created = true;
        self.common_gui_flags = flags;

        if let Some(cb) = about_to_show_quick_window {
            if let Some(offscreen_mut) = qml_view.get_offscreen_window_mut() {
                cb(offscreen_mut);
            }
        }

        qml_view.set_visible(true);

        if main_ctx.has_acrylic_surface {
            render_window.has_acrylic = true;
        }

        render_window.set_interface_window(true);
        render_window.set_video_window(true);
        render_window.start_rendering();

        self.video_widget = Some(video_widget);
        self.qml_view = Some(qml_view);
        self.render_window = Some(render_window);
        true
    }

    /// Mirrors `CompositorX11::destroyMainInterface()`.
    pub fn destroy_main_interface(&mut self) {
        self.common_window_enabled = false;
        self.vout_window = None;
        self.video_widget = None;
        self.render_window = None;
    }

    /// Mirrors `CompositorX11::unloadGUI()`.
    pub fn unload_gui(&mut self) {
        if let Some(render_window) = self.render_window.as_mut() {
            render_window.stop_rendering();
        }
        self.qml_view = None;
        self.common_gui_created = false;
        self.common_gui_flags = CompositorFlags::NONE;
    }

    /// Mirrors `CompositorX11::onSurfacePositionChanged(const QPointF&)`.
    pub fn on_surface_position_changed(&mut self, position: PointF) {
        self.pending_position = Some(Point {
            x: position.x as i32,
            y: position.y as i32,
        });
    }

    /// Mirrors `CompositorX11::onSurfaceSizeChanged(const QSizeF&)`.
    pub fn on_surface_size_changed(&mut self, size: SizeF) {
        let dpr = self
            .video_widget
            .as_ref()
            .map(|w| w.device_pixel_ratio)
            .filter(|&r| r > 0.0)
            .unwrap_or(1.0);
        let scaled_width = size.width / dpr;
        let scaled_height = size.height / dpr;
        self.pending_size = Some(Size {
            width: scaled_width.ceil() as i32,
            height: scaled_height.ceil() as i32,
        });
    }

    /// Mirrors `CompositorX11::commitSurface()`.
    pub fn commit_surface(&mut self) {
        if let Some(render_window) = self.render_window.as_mut() {
            render_window.set_video_geometry(self.pending_position, self.pending_size);
        }
    }

    /// Mirrors `CompositorX11::setupVoutWindow(vlc_window_t*, VoutDestroyCb)`.
    pub fn setup_vout_window(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> bool {
        if self.vout_window.is_some() {
            return false;
        }
        let Some(video_widget) = self.video_widget.as_ref() else {
            return false;
        };

        wnd.window_type = VlcWindowType::Xid;
        wnd.handle = VlcWindowHandle::Xid(video_widget.win_id());
        wnd.display_x11 = self.x11_display_name.clone();
        wnd.has_destroy_cb = destroy_cb.is_some();

        self.vout_destroy_cb = destroy_cb;
        self.vout_window = Some(wnd.clone());
        true
    }

    /// Mirrors `CompositorX11::interfaceMainWindow() const`.
    pub fn interface_main_window(&self) -> Option<&CompositorX11RenderWindow> {
        self.render_window.as_ref()
    }

    /// Mirrors `CompositorX11::quickWindow() const`.
    pub fn quick_window(&self) -> Option<&OffscreenQuickWindow> {
        self.qml_view
            .as_ref()
            .and_then(|view| view.get_offscreen_window())
    }

    /// Mirrors `CompositorX11::activeFocusItem() const`.
    pub fn active_focus_item(&self) -> Option<u64> {
        self.qml_view
            .as_ref()
            .and_then(|view| view.active_focus_item())
    }

    /// Exposes the underlying XCB connection state for inspection.
    pub fn xcb_connection(&self) -> Option<&XcbConnectionState> {
        self.conn.as_ref()
    }

    /// Exposes the native video widget for inspection.
    pub fn video_widget(&self) -> Option<&DummyNativeWidget> {
        self.video_widget.as_ref()
    }

    /// Exposes the GUI flags passed to `commonGUICreate`.
    pub const fn common_gui_flags(&self) -> CompositorFlags {
        self.common_gui_flags
    }

    /// Exposes whether the Qt accessibility factory was registered.
    pub const fn accessibility_factory_installed(&self) -> bool {
        self.accessibility_factory_installed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_validates_platform_backend_extensions_and_xwayland() {
        let mut comp = CompositorX11::new();

        // Non-X11 platform fails.
        let mut env = X11Environment::default();
        env.is_x11_platform = false;
        assert!(!comp.init(&env));
        assert_eq!(comp.diagnostics(), &["not running an X11 platform"]);

        // Unsupported QT_QUICK_BACKEND (e.g. openvg) fails.
        env.is_x11_platform = true;
        env.qt_quick_backend = "openvg".to_string();
        assert!(!comp.init(&env));

        // Unsupported graphics API fails.
        env.qt_quick_backend = "rhi".to_string();
        env.graphics_api = GraphicsApi::Vulkan;
        assert!(!comp.init(&env));

        // Missing or too-old RENDER extension fails.
        env.graphics_api = GraphicsApi::OpenGl;
        env.xcb_connection.extensions.insert(
            EXT_RENDER.to_string(),
            XcbExtensionVersion {
                major: 0,
                minor: 10,
            },
        );
        assert!(!comp.init(&env));

        // Broken XWayland release (< 12100000) fails.
        env.xcb_connection = XcbConnectionState::with_required_extensions();
        env.screen_names = vec!["XWAYLAND0".to_string()];
        env.xcb_connection.release_number = Some(12_099_999);
        assert!(!comp.init(&env));

        // Fixed XWayland release succeeds.
        env.xcb_connection.release_number = Some(XWAYLAND_MIN_RELEASE_NUMBER);
        assert!(comp.init(&env));
        assert!(comp.accessibility_factory_installed());
    }

    #[test]
    fn dummy_native_widget_clears_alpha_channel_and_paint_engine() {
        let widget = DummyNativeWidget::new(
            42,
            SurfaceFormat {
                alpha_buffer_size: 8,
            },
            2.0,
        );
        assert_eq!(widget.win_id(), 42);
        assert_eq!(widget.surface_format.alpha_buffer_size, 0);
        assert!(widget.attributes.native_window);
        assert!(widget.attributes.opaque_paint_event);
        assert!(widget.attributes.paint_on_screen);
        assert!(widget.attributes.mouse_tracking);
        assert!(!widget.attributes.translucent_background);
        assert_eq!(widget.paint_engine(), None);
    }

    #[test]
    fn make_main_interface_vout_setup_and_geometry_commit() {
        let mut comp = CompositorX11::new();
        let env = X11Environment::default();
        assert!(comp.init(&env));

        let mut render_cfg = CompositorX11RenderWindow::default();
        render_cfg.extended_frame_supported = true;

        let ok = comp.make_main_interface_with_options(
            MainCtx {
                has_acrylic_surface: true,
            },
            render_cfg,
            0x00ab_cdef,
            2.0,
            Some(|win: &mut OffscreenQuickWindow| {
                win.initialized_by_callback = true;
            }),
        );
        assert!(ok);
        assert!(comp.can_do_combined_surface_updates());
        assert_eq!(comp.compositor_type(), CompositorType::X11Compositor);

        let flags = comp.common_gui_flags();
        assert!(flags.contains(CompositorFlags::CAN_SHOW_PIP));
        assert!(flags.contains(CompositorFlags::HAS_ACRYLIC));
        assert!(flags.contains(CompositorFlags::HAS_EXTENDED_FRAME));

        let rw = comp.interface_main_window().expect("render window present");
        assert!(rw.has_acrylic);
        assert!(rw.rendering_active);
        assert!(rw.interface_window_attached);
        assert!(rw.video_window_attached);

        let quick = comp.quick_window().expect("offscreen quick window present");
        assert!(quick.created);
        assert!(quick.initialized_by_callback);

        // Setup vout window once; second call must be rejected.
        let mut wnd = VlcWindow::default();
        assert!(comp.setup_vout_window(&mut wnd, None));
        assert_eq!(wnd.window_type, VlcWindowType::Xid);
        assert_eq!(wnd.handle, VlcWindowHandle::Xid(0x00ab_cdef));
        assert_eq!(wnd.display_x11.as_deref(), Some(":0"));
        assert!(!comp.setup_vout_window(&mut wnd, None));

        // Window enable/disable and DPR-scaled ceil geometry commit.
        assert_eq!(comp.window_enable(&VlcWindowCfg::default()), Ok(()));
        assert!(comp.interface_main_window().unwrap().video_window_enabled);

        comp.on_surface_position_changed(PointF { x: 12.9, y: 34.1 });
        comp.on_surface_size_changed(SizeF {
            width: 301.0,
            height: 201.0,
        });
        comp.commit_surface();

        let rw = comp.interface_main_window().unwrap();
        assert_eq!(rw.video_position, Some(Point { x: 12, y: 34 }));
        assert_eq!(
            rw.video_size,
            Some(Size {
                width: 151,
                height: 101
            })
        );

        comp.window_disable();
        assert!(!comp.interface_main_window().unwrap().video_window_enabled);

        comp.unload_gui();
        assert!(comp.quick_window().is_none());
        assert!(!comp.interface_main_window().unwrap().rendering_active);

        comp.destroy_main_interface();
        assert!(comp.interface_main_window().is_none());
        assert!(comp.video_widget().is_none());
    }
}
