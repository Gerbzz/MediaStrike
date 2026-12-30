//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_platform.cpp`
//! (and matching header declarations from `compositor_platform.hpp` / `compositor.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/maininterface/compositor_platform.cpp`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC Qt interface)

use crate::prelude::{VlcError, VlcResult};

/// VLC success return code (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// Compositor capability flags (`CompositorVideo::Flag`).
pub const COMPOSITOR_FLAG_CAN_SHOW_PIP: u32 = 1;
pub const COMPOSITOR_FLAG_HAS_ACRYLIC: u32 = 2;
pub const COMPOSITOR_FLAG_HAS_EXTENDED_FRAME: u32 = 4;

/// Environment variable selecting the Qt Quick rendering backend.
pub const QT_QUICK_BACKEND_ENV: &str = "QT_QUICK_BACKEND";
/// Default Qt Quick backend when `QT_QUICK_BACKEND` is unset.
pub const QT_QUICK_BACKEND_DEFAULT: &str = "rhi";

/// Compositor backend variants (`vlc::Compositor::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CompositorType {
    DummyCompositor,
    Win7Compositor,
    DirectCompositionCompositor,
    X11Compositor,
    WaylandCompositor,
    PlatformCompositor,
}

/// Native VLC window handle type (`enum vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    Invalid,
    Xid,
    Hwnd,
    Nsobject,
    Wayland,
}

/// Native window handle payload (`vlc_window_t::handle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowHandle {
    #[default]
    None,
    Hwnd(u64),
    Nsobject(u64),
}

/// Host operating system target used for platform compositor gating and handle setup.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TargetPlatform {
    Windows { is_win8_or_later: bool },
    Apple,
    Other,
}

impl TargetPlatform {
    /// Detects the compile-time host target platform.
    pub const fn host() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows {
                is_win8_or_later: true,
            }
        } else if cfg!(any(target_os = "macos", target_os = "ios")) {
            Self::Apple
        } else {
            Self::Other
        }
    }
}

/// Resize behavior for the quick view (`QQuickView::ResizeMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QuickResizeMode {
    #[default]
    SizeViewToRootObject,
    SizeRootObjectToView,
}

/// Subset of Qt event types inspected by `CompositorPlatform::eventFilter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtEventType {
    DragEnter,
    DragLeave,
    DragMove,
    DragResponse,
    Drop,
    Other(u32),
}

impl QtEventType {
    /// Returns `true` for drag-and-drop events forwarded from the root window to the quick view.
    pub const fn is_drag_event(self) -> bool {
        matches!(
            self,
            Self::DragEnter
                | Self::DragLeave
                | Self::DragMove
                | Self::DragResponse
                | Self::Drop
        )
    }
}

/// Event payload passed to `CompositorPlatform::event_filter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QtEvent {
    pub event_type: QtEventType,
    pub payload: String,
}

impl QtEvent {
    pub fn new(event_type: QtEventType, payload: impl Into<String>) -> Self {
        Self {
            event_type,
            payload: payload.into(),
        }
    }
}

/// Target object selector for `event_filter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum EventTarget {
    RootWindow,
    QuickWindow,
    VideoWindow,
    Other(u64),
}

/// Integer 2D point (`QPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PointI {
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
pub struct SizeI {
    pub width: i32,
    pub height: i32,
}

/// Floating-point 2D size (`QSizeF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SizeF {
    pub width: f64,
    pub height: f64,
}

/// Integer rectangle (`QRect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RectI {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Surface format configuration (`QSurfaceFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SurfaceFormat {
    pub alpha_buffer_size: u8,
}

/// RGBA color (`QColor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ColorRgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl ColorRgba {
    /// Fully transparent color (`Qt::transparent`).
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
}

/// Minimal QML item focus representation (`QQuickItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QuickItem {
    pub id: u64,
    pub object_name: String,
    pub has_focus: bool,
}

/// Platform environment snapshot used by `CompositorPlatform::init_with_env`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlatformInitEnv {
    pub platform_name: String,
    pub target_platform: TargetPlatform,
    pub qt_quick_backend: String,
}

impl PlatformInitEnv {
    /// Captures the current host environment and `QT_QUICK_BACKEND` variable.
    pub fn from_host(platform_name: impl Into<String>) -> Self {
        let qt_quick_backend = std::env::var(QT_QUICK_BACKEND_ENV)
            .unwrap_or_else(|_| QT_QUICK_BACKEND_DEFAULT.to_string());
        Self {
            platform_name: platform_name.into(),
            target_platform: TargetPlatform::host(),
            qt_quick_backend,
        }
    }
}

/// Main Qt interface context placeholder (`MainCtx`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MainCtx {
    pub id: u64,
    pub has_video: bool,
}

/// Interface window event handler placeholder (`InterfaceWindowHandler`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InterfaceWindowHandler {
    pub attached_root_id: u64,
}

/// VLC vout window configuration (`vlc_window_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

/// Callback type invoked when a vout window is torn down (`Compositor::VoutDestroyCb`).
pub type VoutDestroyCb = fn(&mut VlcWindow);

/// Pure-Rust representation of `vlc_window_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub handle: VlcWindowHandle,
    pub enabled: bool,
    pub destroy_registered: bool,
}

/// Pure-Rust representation of `QWindow`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlatformWindow {
    pub id: u64,
    pub parent_id: Option<u64>,
    pub geometry: RectI,
    pub visible: bool,
    pub device_pixel_ratio: f64,
    pub event_filter_installed: bool,
    pub native_win_id: u64,
}

impl PlatformWindow {
    fn new(id: u64, parent_id: Option<u64>, native_win_id: u64) -> Self {
        Self {
            id,
            parent_id,
            geometry: RectI::default(),
            visible: false,
            device_pixel_ratio: 1.0,
            event_filter_installed: false,
            native_win_id,
        }
    }

    pub fn set_geometry(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.geometry = RectI {
            x,
            y,
            width,
            height,
        };
    }

    pub fn set_position(&mut self, pos: PointI) {
        self.geometry.x = pos.x;
        self.geometry.y = pos.y;
    }

    pub fn resize(&mut self, size: SizeI) {
        self.geometry.width = size.width;
        self.geometry.height = size.height;
    }

    pub const fn win_id(&self) -> u64 {
        self.native_win_id
    }

    pub const fn device_pixel_ratio(&self) -> f64 {
        if self.device_pixel_ratio > 0.0 {
            self.device_pixel_ratio
        } else {
            1.0
        }
    }
}

/// Pure-Rust representation of `QQuickView`.
#[derive(Debug, Clone, PartialEq)]
pub struct QuickView {
    pub id: u64,
    pub parent_id: u64,
    pub resize_mode: QuickResizeMode,
    pub color: ColorRgba,
    pub format: SurfaceFormat,
    pub size: SizeI,
    pub created: bool,
    pub frameless_window_hint: bool,
    pub opacity: f64,
    pub opacity_history: Vec<f64>,
    pub visible: bool,
    pub raised: bool,
    pub source: Option<String>,
    pub active_focus_item: Option<QuickItem>,
    pub forwarded_events: Vec<QtEvent>,
}

impl QuickView {
    fn new(id: u64, parent_id: u64) -> Self {
        Self {
            id,
            parent_id,
            resize_mode: QuickResizeMode::SizeViewToRootObject,
            color: ColorRgba::default(),
            format: SurfaceFormat::default(),
            size: SizeI::default(),
            created: false,
            frameless_window_hint: false,
            opacity: 1.0,
            opacity_history: Vec::new(),
            visible: false,
            raised: false,
            source: Some("qrc:/qt/qml/VLC/MainInterface/MainInterface.qml".to_string()),
            active_focus_item: None,
            forwarded_events: Vec::new(),
        }
    }

    pub fn set_opacity(&mut self, opacity: f64) {
        self.opacity = opacity;
        self.opacity_history.push(opacity);
    }

    pub fn set_source(&mut self, source: Option<String>) {
        self.source = source.filter(|s| !s.is_empty());
    }
}

/// Platform window-embedding compositor (`vlc::CompositorPlatform`).
///
/// Supports Windows 8+ (`windows` / `direct2d` QPA plugins in non-RHI modes)
/// and Apple (`cocoa` / `ios` QPA plugins) by parenting a video `QWindow`
/// underneath a transparent, frameless `QQuickView` UI overlay.
#[derive(Debug, Clone)]
pub struct CompositorPlatform {
    target_platform: TargetPlatform,
    main_ctx: Option<MainCtx>,
    wnd: Option<VlcWindow>,
    vout_destroy_cb: Option<VoutDestroyCb>,
    interface_window_handler: Option<InterfaceWindowHandler>,
    gui_flags: u32,
    gui_created: bool,
    root_window: Option<PlatformWindow>,
    video_window: Option<PlatformWindow>,
    quick_window: Option<QuickView>,
    pending_size: Option<SizeI>,
    pending_position: Option<PointI>,
    window_enabled: bool,
}

impl Default for CompositorPlatform {
    fn default() -> Self {
        Self::new(TargetPlatform::host())
    }
}

impl CompositorPlatform {
    /// Creates a new `CompositorPlatform` bound to `target_platform`.
    pub fn new(target_platform: TargetPlatform) -> Self {
        Self {
            target_platform,
            main_ctx: None,
            wnd: None,
            vout_destroy_cb: None,
            interface_window_handler: None,
            gui_flags: 0,
            gui_created: false,
            root_window: None,
            video_window: None,
            quick_window: None,
            pending_size: None,
            pending_position: None,
            window_enabled: false,
        }
    }

    /// Probes whether the platform compositor can operate on the current host.
    ///
    /// Uses `QT_QUICK_BACKEND` from the process environment (defaulting to `"rhi"`)
    /// and assumes the host QPA plugin matches `self.target_platform`.
    pub fn init(&self) -> bool {
        let default_platform = match self.target_platform {
            TargetPlatform::Windows { .. } => "windows",
            TargetPlatform::Apple => "cocoa",
            TargetPlatform::Other => "",
        };
        let env = PlatformInitEnv {
            platform_name: default_platform.to_string(),
            target_platform: self.target_platform,
            qt_quick_backend: std::env::var(QT_QUICK_BACKEND_ENV)
                .unwrap_or_else(|_| QT_QUICK_BACKEND_DEFAULT.to_string()),
        };
        self.init_with_env(&env)
    }

    /// Evaluates `CompositorPlatform::init()` against an explicit environment snapshot.
    ///
    /// - Windows 8+: allows `"windows"` and `"direct2d"` only when `QT_QUICK_BACKEND != "rhi"`
    ///   (non-RHI modes such as `"software"` or `"openvg"`).
    /// - Apple: allows `"cocoa"` and `"ios"`.
    /// - All other combinations return `false`.
    pub fn init_with_env(&self, env: &PlatformInitEnv) -> bool {
        match env.target_platform {
            TargetPlatform::Windows { is_win8_or_later } => {
                if is_win8_or_later
                    && (env.platform_name == "windows" || env.platform_name == "direct2d")
                {
                    if env.qt_quick_backend == QT_QUICK_BACKEND_DEFAULT {
                        return false;
                    }
                    return true;
                }
                false
            }
            TargetPlatform::Apple => {
                env.platform_name == "cocoa" || env.platform_name == "ios"
            }
            TargetPlatform::Other => false,
        }
    }

    /// Creates the root window, embedded video window, and transparent QQuickView overlay.
    pub fn make_main_interface<F>(
        &mut self,
        main_ctx: MainCtx,
        about_to_show_quick_window_cb: Option<F>,
    ) -> bool
    where
        F: FnOnce(&mut QuickView),
    {
        self.main_ctx = Some(main_ctx);

        let mut root_window = PlatformWindow::new(1, None, 0x1001);
        let mut video_window = PlatformWindow::new(2, Some(root_window.id), 0x2002);
        let mut quick_window = QuickView::new(3, root_window.id);

        quick_window.resize_mode = QuickResizeMode::SizeRootObjectToView;

        // Transparency set-up:
        quick_window.color = ColorRgba::TRANSPARENT;
        quick_window.format.alpha_buffer_size = 8;

        // Synchronize initial size with root parent window:
        quick_window.size = SizeI {
            width: root_window.geometry.width,
            height: root_window.geometry.height,
        };

        quick_window.created = true;

        let ret = self.common_gui_create(
            root_window.id,
            COMPOSITOR_FLAG_CAN_SHOW_PIP | COMPOSITOR_FLAG_HAS_ACRYLIC,
        );

        quick_window.frameless_window_hint = true;
        // Qt QPA workaround (qwindows, qdirect2d): trigger WS_EX_LAYERED setup.
        quick_window.set_opacity(0.0);
        quick_window.set_opacity(1.0);

        root_window.event_filter_installed = true;

        if let Some(cb) = about_to_show_quick_window_cb {
            cb(&mut quick_window);
        }

        root_window.visible = true;
        video_window.visible = true;
        quick_window.visible = true;
        quick_window.raised = true;

        self.root_window = Some(root_window);
        self.video_window = Some(video_window);
        self.quick_window = Some(quick_window);

        ret
    }

    /// Mirrors `widthChanged` / `heightChanged` connections from `m_rootWindow` to `m_quickWindow`.
    pub fn sync_root_window_size(&mut self, width: i32, height: i32) {
        if let Some(root) = &mut self.root_window {
            root.geometry.width = width;
            root.geometry.height = height;
        }
        if let Some(quick) = &mut self.quick_window {
            quick.size = SizeI { width, height };
        }
    }

    /// Releases interface-level resources (`destroyMainInterface`).
    pub fn destroy_main_interface(&mut self) {
        self.common_intf_destroy();
    }

    /// Unloads QML/UI resources while preserving the video window (`unloadGUI`).
    pub fn unload_gui(&mut self) {
        if let Some(root) = &mut self.root_window {
            root.event_filter_installed = false;
        }
        self.interface_window_handler = None;
        if let Some(quick) = &mut self.quick_window {
            quick.set_source(None);
        }
        self.common_gui_destroy();
    }

    /// Binds a `vlc_window_t` to the underlying native video window handle.
    pub fn setup_vout_window(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> bool {
        self.setup_vout_window_result(wnd, destroy_cb).is_ok()
    }

    /// Checked variant of `setup_vout_window` returning diagnostic `VlcError` on failure.
    pub fn setup_vout_window_result(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> VlcResult<()> {
        if self.wnd.is_some() {
            return Err(VlcError::Generic(
                "vout window is already configured".to_string(),
            ));
        }

        let Some(video_window) = &self.video_window else {
            return Err(VlcError::NoObj);
        };

        let win_id = video_window.win_id();
        match self.target_platform {
            TargetPlatform::Windows { .. } => {
                wnd.window_type = VlcWindowType::Hwnd;
                wnd.handle = VlcWindowHandle::Hwnd(win_id);
            }
            TargetPlatform::Apple => {
                wnd.window_type = VlcWindowType::Nsobject;
                wnd.handle = VlcWindowHandle::Nsobject(win_id);
            }
            TargetPlatform::Other => {
                return Err(VlcError::Unsupported(
                    "CompositorPlatform is only supported on Windows and Apple".to_string(),
                ));
            }
        }

        self.common_setup_vout_window(wnd, destroy_cb);
        Ok(())
    }

    /// Returns the root main interface window (`interfaceMainWindow`).
    pub fn interface_main_window(&self) -> Option<&PlatformWindow> {
        self.root_window.as_ref()
    }

    /// Returns the embedded video window.
    pub fn video_window(&self) -> Option<&PlatformWindow> {
        self.video_window.as_ref()
    }

    /// Updates the device pixel ratio of the embedded video window.
    pub fn set_video_device_pixel_ratio(&mut self, dpr: f64) {
        if dpr > 0.0 {
            if let Some(video) = &mut self.video_window {
                video.device_pixel_ratio = dpr;
            }
        }
    }

    /// Returns the QML overlay view (`quickWindow`).
    pub fn quick_window(&self) -> Option<&QuickView> {
        self.quick_window.as_ref()
    }

    /// Mutable access to the QML overlay view.
    pub fn quick_window_mut(&mut self) -> Option<&mut QuickView> {
        self.quick_window.as_mut()
    }

    /// Returns `CompositorType::PlatformCompositor`.
    pub const fn compositor_type(&self) -> CompositorType {
        CompositorType::PlatformCompositor
    }

    /// Returns the active focus item from `quickWindow`, if present.
    pub fn active_focus_item(&self) -> Option<&QuickItem> {
        self.quick_window
            .as_ref()
            .and_then(|q| q.active_focus_item.as_ref())
    }

    /// Forwards drag-and-drop events targeted at the root window to `quickWindow`.
    pub fn event_filter(&mut self, watched: EventTarget, event: QtEvent) -> bool {
        if matches!(watched, EventTarget::RootWindow)
            && self.root_window.is_some()
            && event.event_type.is_drag_event()
        {
            if let Some(quick) = &mut self.quick_window {
                quick.forwarded_events.push(event);
                return true;
            }
        }
        false
    }

    /// Indicates that position and size changes are batched until `commit_surface`.
    pub const fn can_do_combined_surface_updates(&self) -> bool {
        true
    }

    /// Applies any pending video surface geometry, size, or position updates.
    pub fn commit_surface(&mut self) {
        let Some(video) = &mut self.video_window else {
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

    /// Enables the vout window (`windowEnable`).
    pub fn window_enable(&mut self, _cfg: &VlcWindowCfg) -> VlcResult<i32> {
        self.common_window_enable();
        Ok(VLC_SUCCESS)
    }

    /// Disables the vout window (`windowDisable`).
    pub fn window_disable(&mut self) {
        self.common_window_disable();
    }

    /// Queues a scaled surface position update (`onSurfacePositionChanged`).
    pub fn on_surface_position_changed(&mut self, position: PointF) {
        let Some(video) = &self.video_window else {
            return;
        };
        let dpr = video.device_pixel_ratio();
        let point = PointF {
            x: position.x / dpr,
            y: position.y / dpr,
        };
        self.pending_position = Some(PointI {
            x: point.x as i32,
            y: point.y as i32,
        });
    }

    /// Queues a scaled and ceiling-rounded surface size update (`onSurfaceSizeChanged`).
    pub fn on_surface_size_changed(&mut self, size: SizeF) {
        let Some(video) = &self.video_window else {
            return;
        };
        let dpr = video.device_pixel_ratio();
        let area = SizeF {
            width: size.width / dpr,
            height: size.height / dpr,
        };
        self.pending_size = Some(SizeI {
            width: area.width.ceil() as i32,
            height: area.height.ceil() as i32,
        });
    }

    /// Applies combined surface property changes (`onSurfacePropertiesChanged`) and commits.
    pub fn on_surface_properties_changed(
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

    fn common_gui_create(&mut self, root_id: u64, flags: u32) -> bool {
        self.gui_flags = flags;
        self.gui_created = true;
        self.interface_window_handler = Some(InterfaceWindowHandler {
            attached_root_id: root_id,
        });
        true
    }

    fn common_gui_destroy(&mut self) {
        self.gui_created = false;
        self.gui_flags = 0;
    }

    fn common_intf_destroy(&mut self) {
        if let (Some(cb), Some(wnd)) = (self.vout_destroy_cb.take(), self.wnd.as_mut()) {
            cb(wnd);
        }
        self.wnd = None;
        self.main_ctx = None;
        self.quick_window = None;
        self.video_window = None;
        self.root_window = None;
    }

    fn common_setup_vout_window(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) {
        wnd.destroy_registered = destroy_cb.is_some();
        self.vout_destroy_cb = destroy_cb;
        self.wnd = Some(wnd.clone());
    }

    fn common_window_enable(&mut self) {
        self.window_enabled = true;
        if let Some(wnd) = &mut self.wnd {
            wnd.enabled = true;
        }
    }

    fn common_window_disable(&mut self) {
        self.window_enabled = false;
        if let Some(wnd) = &mut self.wnd {
            wnd.enabled = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_platform_and_backend_gating() {
        let comp = CompositorPlatform::new(TargetPlatform::Other);

        // Windows 8+ rejects default RHI backend, accepts software/openvg.
        assert!(!comp.init_with_env(&PlatformInitEnv {
            platform_name: "windows".to_string(),
            target_platform: TargetPlatform::Windows {
                is_win8_or_later: true,
            },
            qt_quick_backend: "rhi".to_string(),
        }));
        assert!(comp.init_with_env(&PlatformInitEnv {
            platform_name: "direct2d".to_string(),
            target_platform: TargetPlatform::Windows {
                is_win8_or_later: true,
            },
            qt_quick_backend: "software".to_string(),
        }));
        // Pre-Windows 8 is rejected.
        assert!(!comp.init_with_env(&PlatformInitEnv {
            platform_name: "windows".to_string(),
            target_platform: TargetPlatform::Windows {
                is_win8_or_later: false,
            },
            qt_quick_backend: "software".to_string(),
        }));

        // Apple allows cocoa and ios regardless of backend.
        assert!(comp.init_with_env(&PlatformInitEnv {
            platform_name: "cocoa".to_string(),
            target_platform: TargetPlatform::Apple,
            qt_quick_backend: "rhi".to_string(),
        }));
        assert!(!comp.init_with_env(&PlatformInitEnv {
            platform_name: "xcb".to_string(),
            target_platform: TargetPlatform::Other,
            qt_quick_backend: "software".to_string(),
        }));
    }

    #[test]
    fn make_main_interface_and_unload_lifecycle() {
        let mut comp = CompositorPlatform::new(TargetPlatform::Windows {
            is_win8_or_later: true,
        });
        let mut callback_called = false;
        let ok = comp.make_main_interface(
            MainCtx {
                id: 42,
                has_video: true,
            },
            Some(|qv: &mut QuickView| {
                callback_called = true;
                qv.active_focus_item = Some(QuickItem {
                    id: 9,
                    object_name: "player".to_string(),
                    has_focus: true,
                });
            }),
        );

        assert!(ok);
        assert!(callback_called);
        assert_eq!(comp.compositor_type(), CompositorType::PlatformCompositor);
        assert_eq!(
            comp.active_focus_item().map(|i| i.object_name.as_str()),
            Some("player")
        );

        let qv = comp.quick_window().expect("quick window created");
        assert_eq!(qv.resize_mode, QuickResizeMode::SizeRootObjectToView);
        assert_eq!(qv.color, ColorRgba::TRANSPARENT);
        assert_eq!(qv.format.alpha_buffer_size, 8);
        assert!(qv.frameless_window_hint);
        assert_eq!(qv.opacity_history, vec![0.0, 1.0]);
        assert!(qv.visible && qv.raised);

        comp.sync_root_window_size(1280, 720);
        assert_eq!(
            comp.quick_window().map(|q| q.size),
            Some(SizeI {
                width: 1280,
                height: 720
            })
        );

        comp.unload_gui();
        assert!(!comp.interface_main_window().unwrap().event_filter_installed);
        assert!(comp.quick_window().unwrap().source.is_none());

        comp.destroy_main_interface();
        assert!(comp.interface_main_window().is_none());
        assert!(comp.quick_window().is_none());
    }

    #[test]
    fn event_filter_forwards_only_root_drag_events() {
        let mut comp = CompositorPlatform::new(TargetPlatform::Apple);
        assert!(comp.make_main_interface::<fn(&mut QuickView)>(MainCtx::default(), None));

        assert!(comp.event_filter(
            EventTarget::RootWindow,
            QtEvent::new(QtEventType::DragEnter, "file:///movie.mkv"),
        ));
        assert!(comp.event_filter(
            EventTarget::RootWindow,
            QtEvent::new(QtEventType::Drop, "file:///movie.mkv"),
        ));
        assert!(!comp.event_filter(
            EventTarget::RootWindow,
            QtEvent::new(QtEventType::Other(10), "resize"),
        ));
        assert!(!comp.event_filter(
            EventTarget::QuickWindow,
            QtEvent::new(QtEventType::DragMove, "ignored"),
        ));

        let forwarded = &comp.quick_window().unwrap().forwarded_events;
        assert_eq!(forwarded.len(), 2);
        assert_eq!(forwarded[0].event_type, QtEventType::DragEnter);
        assert_eq!(forwarded[1].event_type, QtEventType::Drop);
    }

    #[test]
    fn surface_scaling_and_combined_commit() {
        let mut comp = CompositorPlatform::new(TargetPlatform::Windows {
            is_win8_or_later: true,
        });
        assert!(comp.make_main_interface::<fn(&mut QuickView)>(MainCtx::default(), None));
        comp.set_video_device_pixel_ratio(1.5);

        // Position truncates toward zero; size uses ceil().
        comp.on_surface_properties_changed(
            Some(SizeF {
                width: 100.0,
                height: 200.0,
            }),
            Some(PointF { x: 15.9, y: 30.2 }),
        );

        let geom = comp.video_window().unwrap().geometry;
        assert_eq!(
            geom,
            RectI {
                x: 10,
                y: 20,
                width: 67,
                height: 134,
            }
        );

        // Single-axis updates only mutate size or position independently.
        comp.on_surface_position_changed(PointF { x: 45.0, y: 60.0 });
        comp.commit_surface();
        assert_eq!(
            comp.video_window().unwrap().geometry,
            RectI {
                x: 30,
                y: 40,
                width: 67,
                height: 134,
            }
        );
    }

    #[test]
    fn setup_vout_window_and_enable_disable() {
        fn on_destroy(w: &mut VlcWindow) {
            w.enabled = false;
        }

        let mut comp = CompositorPlatform::new(TargetPlatform::Apple);
        assert!(comp.make_main_interface::<fn(&mut QuickView)>(MainCtx::default(), None));

        let mut wnd = VlcWindow::default();
        assert!(comp.setup_vout_window(&mut wnd, Some(on_destroy)));
        assert_eq!(wnd.window_type, VlcWindowType::Nsobject);
        assert_eq!(wnd.handle, VlcWindowHandle::Nsobject(0x2002));
        assert!(wnd.destroy_registered);

        // Second setup attempt must fail while m_wnd is active.
        let mut second = VlcWindow::default();
        assert!(!comp.setup_vout_window(&mut second, None));

        assert_eq!(comp.window_enable(&VlcWindowCfg::default()), Ok(VLC_SUCCESS));
        assert!(comp.window_enabled);
        comp.window_disable();
        assert!(!comp.window_enabled);
    }
}
