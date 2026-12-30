//! Pure-Rust port of `modules/gui/qt/maininterface/compositor_win7.cpp`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/maininterface/compositor_win7.cpp`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Standard VLC success status code (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// DWM window attribute: exclude window from Aero Peek (`DWMWA_EXCLUDED_FROM_PEEK`).
pub const DWMWA_EXCLUDED_FROM_PEEK: u32 = 12;

/// DWM window attribute: disallow Aero Peek on window (`DWMWA_DISALLOW_PEEK`).
pub const DWMWA_DISALLOW_PEEK: u32 = 11;

/// Win32 `GetWindow` relationship flag for owner window (`GW_OWNER`).
pub const GW_OWNER: u32 = 4;

/// Win32 `SetWindowPos` flags used when updating video Z-order.
pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOACTIVATE: u32 = 0x0010;

/// Win32 message emitted when a window's style changes (`WM_STYLECHANGED`).
pub const WM_STYLECHANGED: u32 = 0x007D;

/// Opaque Win32 window handle (`HWND`), where `0` represents `nullptr`.
pub type Hwnd = u64;

/// 2D integer point (`QPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// 2D floating-point point (`QPointF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PointF {
    pub x: f64,
    pub y: f64,
}

/// 2D integer size (`QSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

/// 2D floating-point size (`QSizeF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SizeF {
    pub width: f64,
    pub height: f64,
}

/// 2D integer geometry rectangle (`QRect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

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

/// Capability flags passed to `commonGUICreate` (`vlc::CompositorVideo::Flag`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CompositorVideoFlags(pub u32);

impl CompositorVideoFlags {
    pub const CAN_SHOW_PIP: Self = Self(1);
    pub const HAS_ACRYLIC: Self = Self(2);
    pub const HAS_EXTENDED_FRAME: Self = Self(4);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Window type for `vlc_window_t` (`vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VlcWindowType {
    #[default]
    Unknown,
    Hwnd,
    Xid,
    Wayland,
    Cocoa,
    AndroidNative,
}

/// Configuration passed to `windowEnable` (`vlc_window_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

/// Representation of VLC video output window (`vlc_window_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindow {
    pub id: u64,
    pub window_type: VlcWindowType,
    pub hwnd: Hwnd,
    pub x11_display_cleared: bool,
    pub destroy_cb_id: Option<u64>,
}

/// Qt widget creation flags relevant to `CompositorWin7`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WidgetWindowFlags {
    pub tool: bool,
    pub frameless_window_hint: bool,
}

/// Qt context menu policy (`Qt::ContextMenuPolicy`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ContextMenuPolicy {
    #[default]
    DefaultContextMenu,
    PreventContextMenu,
}

/// Qt widget attributes configured on `m_stable`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WidgetAttributes {
    pub native_window: bool,
    pub paint_on_screen: bool,
    pub show_without_activating: bool,
}

/// Qt QQuickView resize mode (`QQuickView::ResizeMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum QuickViewResizeMode {
    #[default]
    SizeViewToRootObject,
    SizeRootObjectToView,
}

/// Simplified RGBA color value for widget/view background configuration.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const BLACK: Self = Self { r: 0, g: 0, b: 0, a: 255 };
    pub const TRANSPARENT: Self = Self { r: 0, g: 0, b: 0, a: 0 };
}

/// Model of a Qt `QWidget` used for `m_videoWidget` and `m_stable`.
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetState {
    pub win_id: Hwnd,
    pub flags: WidgetWindowFlags,
    pub context_menu_policy: ContextMenuPolicy,
    pub window_color: Option<Color>,
    pub auto_fill_background: bool,
    pub attributes: WidgetAttributes,
    pub mouse_tracking: bool,
    pub visible: bool,
    pub geometry: Rect,
    pub device_pixel_ratio: f64,
}

impl WidgetState {
    pub fn new(win_id: Hwnd, flags: WidgetWindowFlags) -> Self {
        Self {
            win_id,
            flags,
            context_menu_policy: ContextMenuPolicy::DefaultContextMenu,
            window_color: None,
            auto_fill_background: false,
            attributes: WidgetAttributes::default(),
            mouse_tracking: false,
            visible: false,
            geometry: Rect::default(),
            device_pixel_ratio: 1.0,
        }
    }

    pub fn set_geometry(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.geometry = Rect { x, y, width, height };
    }

    pub fn resize(&mut self, size: Size) {
        self.geometry.width = size.width;
        self.geometry.height = size.height;
    }

    pub fn move_to(&mut self, pos: Point) {
        self.geometry.x = pos.x;
        self.geometry.y = pos.y;
    }
}

/// Model of the Qt `QQuickView` hosting the QML interface (`m_qmlView`).
#[derive(Debug, Clone, PartialEq)]
pub struct QmlViewState {
    pub win_id: Hwnd,
    pub resize_mode: QuickViewResizeMode,
    pub color: Color,
    pub event_filter_installed: bool,
    pub visible: bool,
    pub minimized: bool,
    pub geometry: Rect,
    pub active_focus_item: Option<u64>,
}

impl QmlViewState {
    pub fn new(win_id: Hwnd) -> Self {
        Self {
            win_id,
            resize_mode: QuickViewResizeMode::SizeViewToRootObject,
            color: Color::BLACK,
            event_filter_installed: false,
            visible: false,
            minimized: false,
            geometry: Rect::default(),
            active_focus_item: None,
        }
    }
}

/// Qt event types handled by `CompositorWin7::eventFilter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum QtEvent {
    Move,
    Resize,
    ApplicationStateChange,
    WindowStateChange,
    FocusIn,
    Show,
    Hide,
    Other,
}

/// Native Win32 event filter (`vlc::Win7NativeEventFilter`).
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct Win7NativeEventFilter {
    pub style_changed_count: usize,
}

impl Win7NativeEventFilter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses native Win32 messages not reported by Qt (`WM_STYLECHANGED`).
    /// Always returns `false` so Qt continues standard message dispatch.
    pub fn native_event_filter(&mut self, message: u32) -> bool {
        if message == WM_STYLECHANGED {
            self.style_changed_count += 1;
        }
        false
    }
}

/// Recorded `DwmSetWindowAttribute` call for verification and state tracking.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DwmAttrCall {
    pub hwnd: Hwnd,
    pub attribute: u32,
    pub value: bool,
}

/// Recorded `SetWindowPos` call for Z-order verification.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SetWindowPosCall {
    pub hwnd: Hwnd,
    pub hwnd_insert_after: Hwnd,
    pub x: i32,
    pub y: i32,
    pub cx: i32,
    pub cy: i32,
    pub flags: u32,
}

/// Abstraction over Win32/DWM and Qt windowing queries used by `CompositorWin7`.
pub trait Win7SystemBackend {
    fn dwm_is_composition_enabled(&self) -> VlcResult<bool>;
    fn dwm_set_window_attribute(&mut self, hwnd: Hwnd, attribute: u32, value: bool);
    fn get_window_owner(&self, hwnd: Hwnd) -> Hwnd;
    fn set_window_pos(
        &mut self,
        hwnd: Hwnd,
        hwnd_insert_after: Hwnd,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    );
    fn allocate_hwnd(&mut self) -> Hwnd;
}

/// Deterministic pure-Rust Win32/DWM backend suitable for tests and headless composition.
#[derive(Debug, Clone)]
pub struct VirtualWin7Backend {
    pub composition_enabled: bool,
    pub dwm_check_fails: bool,
    pub next_hwnd: Hwnd,
    pub owners: std::collections::HashMap<Hwnd, Hwnd>,
    pub dwm_attr_calls: Vec<DwmAttrCall>,
    pub window_pos_calls: Vec<SetWindowPosCall>,
}

impl Default for VirtualWin7Backend {
    fn default() -> Self {
        Self {
            composition_enabled: true,
            dwm_check_fails: false,
            next_hwnd: 0x1000,
            owners: std::collections::HashMap::new(),
            dwm_attr_calls: Vec::new(),
            window_pos_calls: Vec::new(),
        }
    }
}

impl Win7SystemBackend for VirtualWin7Backend {
    fn dwm_is_composition_enabled(&self) -> VlcResult<bool> {
        if self.dwm_check_fails {
            Err(VlcError::Generic("DwmIsCompositionEnabled failed".to_string()))
        } else {
            Ok(self.composition_enabled)
        }
    }

    fn dwm_set_window_attribute(&mut self, hwnd: Hwnd, attribute: u32, value: bool) {
        self.dwm_attr_calls.push(DwmAttrCall { hwnd, attribute, value });
    }

    fn get_window_owner(&self, hwnd: Hwnd) -> Hwnd {
        self.owners.get(&hwnd).copied().unwrap_or(0)
    }

    fn set_window_pos(
        &mut self,
        hwnd: Hwnd,
        hwnd_insert_after: Hwnd,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) {
        self.window_pos_calls.push(SetWindowPosCall {
            hwnd,
            hwnd_insert_after,
            x,
            y,
            cx,
            cy,
            flags,
        });
    }

    fn allocate_hwnd(&mut self) -> Hwnd {
        let hwnd = self.next_hwnd;
        self.next_hwnd = self.next_hwnd.saturating_add(1);
        hwnd
    }
}

/// Pure-Rust state machine for `vlc::CompositorWin7`.
#[derive(Debug, Clone)]
pub struct CompositorWin7 {
    pub intf_id: u64,
    pub main_ctx_id: Option<u64>,
    pub wnd: Option<VlcWindow>,
    pub window_enabled: bool,
    pub gui_created: bool,
    pub gui_flags: CompositorVideoFlags,
    pub interface_window_handler_active: bool,
    pub video_widget: Option<WidgetState>,
    pub stable: Option<WidgetState>,
    pub qml_view: Option<QmlViewState>,
    pub native_event_filter: Option<Win7NativeEventFilter>,
    pub qml_window_hwnd: Hwnd,
    pub video_window_hwnd: Hwnd,
    pub pending_size: Option<Size>,
    pub pending_position: Option<Point>,
}

impl CompositorWin7 {
    pub fn new(intf_id: u64) -> Self {
        Self {
            intf_id,
            main_ctx_id: None,
            wnd: None,
            window_enabled: false,
            gui_created: false,
            gui_flags: CompositorVideoFlags::default(),
            interface_window_handler_active: false,
            video_widget: None,
            stable: None,
            qml_view: None,
            native_event_filter: None,
            qml_window_hwnd: 0,
            video_window_hwnd: 0,
            pending_size: None,
            pending_position: None,
        }
    }

    /// `CompositorWin7::init()`: only accepts `"windows"` or `"direct2d"` Qt platform plugins.
    pub fn init(&self, platform_name: &str) -> bool {
        platform_name == "windows" || platform_name == "direct2d"
    }

    /// `CompositorWin7::windowEnable(const vlc_window_cfg_t *)`
    pub fn window_enable(&mut self, _cfg: &VlcWindowCfg) -> i32 {
        self.common_window_enable();
        VLC_SUCCESS
    }

    /// `CompositorWin7::windowDisable()`
    pub fn window_disable(&mut self) {
        self.common_window_disable();
    }

    fn common_window_enable(&mut self) {
        self.window_enabled = true;
    }

    fn common_window_disable(&mut self) {
        self.window_enabled = false;
    }

    /// `CompositorWin7::makeMainInterface(...)`
    pub fn make_main_interface<F>(
        &mut self,
        main_ctx_id: u64,
        backend: &mut impl Win7SystemBackend,
        common_gui_create_ok: bool,
        about_to_show_callback: Option<F>,
    ) -> bool
    where
        F: FnOnce(&mut QmlViewState),
    {
        self.main_ctx_id = Some(main_ctx_id);

        let video_hwnd = backend.allocate_hwnd();
        let mut video_widget = WidgetState::new(
            video_hwnd,
            WidgetWindowFlags {
                tool: true,
                frameless_window_hint: true,
            },
        );
        video_widget.visible = true;
        self.video_window_hwnd = video_hwnd;

        let stable_hwnd = backend.allocate_hwnd();
        let mut stable = WidgetState::new(stable_hwnd, WidgetWindowFlags::default());
        stable.context_menu_policy = ContextMenuPolicy::PreventContextMenu;
        stable.window_color = Some(Color::BLACK);
        stable.auto_fill_background = true;
        stable.attributes = WidgetAttributes {
            native_window: true,
            paint_on_screen: true,
            show_without_activating: true,
        };
        stable.mouse_tracking = true;
        stable.visible = true;

        self.video_widget = Some(video_widget);
        self.stable = Some(stable);

        backend.dwm_set_window_attribute(self.video_window_hwnd, DWMWA_EXCLUDED_FROM_PEEK, true);
        backend.dwm_set_window_attribute(self.video_window_hwnd, DWMWA_DISALLOW_PEEK, true);

        let qml_hwnd = backend.allocate_hwnd();
        let mut qml_view = QmlViewState::new(qml_hwnd);
        qml_view.resize_mode = QuickViewResizeMode::SizeRootObjectToView;
        qml_view.color = Color::TRANSPARENT;
        qml_view.event_filter_installed = true;

        self.qml_window_hwnd = qml_hwnd;
        self.native_event_filter = Some(Win7NativeEventFilter::new());

        let ret = common_gui_create_ok;
        if ret {
            self.gui_created = true;
            self.gui_flags = CompositorVideoFlags::CAN_SHOW_PIP;
            self.interface_window_handler_active = true;
            if let Some(cb) = about_to_show_callback {
                cb(&mut qml_view);
            }
            qml_view.visible = true;
        }

        self.qml_view = Some(qml_view);
        ret
    }

    /// `CompositorWin7::destroyMainInterface()`
    pub fn destroy_main_interface(&mut self) {
        self.common_intf_destroy();
        self.stable = None;
        self.video_widget = None;
        self.video_window_hwnd = 0;
    }

    /// `CompositorWin7::unloadGUI()`
    pub fn unload_gui(&mut self) {
        self.interface_window_handler_active = false;
        self.qml_view = None;
        self.qml_window_hwnd = 0;
        self.common_gui_destroy();
    }

    fn common_gui_destroy(&mut self) {
        self.gui_created = false;
    }

    fn common_intf_destroy(&mut self) {
        self.wnd = None;
        self.main_ctx_id = None;
    }

    /// `CompositorWin7::setupVoutWindow(vlc_window_t *p_wnd, VoutDestroyCb destroyCb)`
    pub fn setup_vout_window(
        &mut self,
        p_wnd: &mut VlcWindow,
        destroy_cb_id: Option<u64>,
        backend: &impl Win7SystemBackend,
    ) -> bool {
        if self.wnd.is_some() {
            return false;
        }

        let composition_enabled = match backend.dwm_is_composition_enabled() {
            Ok(enabled) => enabled,
            Err(_) => return false,
        };

        // Composition is disabled; video cannot be seen through the interface,
        // so fall back to a separate window.
        if !composition_enabled {
            return false;
        }

        let stable_hwnd = match &self.stable {
            Some(stable) => stable.win_id,
            None => return false,
        };

        p_wnd.destroy_cb_id = destroy_cb_id;
        p_wnd.window_type = VlcWindowType::Hwnd;
        p_wnd.hwnd = stable_hwnd;
        p_wnd.x11_display_cleared = true;
        self.wnd = Some(p_wnd.clone());
        true
    }

    /// `CompositorWin7::interfaceMainWindow() const`
    pub fn interface_main_window(&self) -> Option<&QmlViewState> {
        self.qml_view.as_ref()
    }

    /// `CompositorWin7::type() const`
    pub fn compositor_type(&self) -> CompositorType {
        CompositorType::Win7Compositor
    }

    /// `CompositorWin7::activeFocusItem() const`
    pub fn active_focus_item(&self) -> Option<u64> {
        self.qml_view.as_ref().and_then(|v| v.active_focus_item)
    }

    /// `CompositorWin7::canDoCombinedSurfaceUpdates() const`
    pub fn can_do_combined_surface_updates(&self) -> bool {
        true
    }

    /// `CompositorWin7::eventFilter(QObject*, QEvent* ev)`
    pub fn event_filter(&mut self, ev: QtEvent, backend: &mut impl Win7SystemBackend) -> bool {
        if self.video_widget.is_none() || self.qml_view.is_none() {
            return false;
        }

        let qml_geom = self.qml_view.as_ref().map(|v| v.geometry).unwrap_or_default();
        let qml_minimized = self.qml_view.as_ref().map(|v| v.minimized).unwrap_or(false);
        let mut need_reset_z = false;

        if let Some(video_widget) = self.video_widget.as_mut() {
            match ev {
                QtEvent::Move | QtEvent::Resize | QtEvent::ApplicationStateChange => {
                    video_widget.geometry = qml_geom;
                    need_reset_z = true;
                }
                QtEvent::WindowStateChange => {
                    if qml_minimized {
                        video_widget.visible = false;
                    } else {
                        video_widget.visible = true;
                        video_widget.geometry = qml_geom;
                        need_reset_z = true;
                    }
                }
                QtEvent::FocusIn => {
                    need_reset_z = true;
                }
                QtEvent::Show => {
                    video_widget.visible = true;
                    need_reset_z = true;
                }
                QtEvent::Hide => {
                    video_widget.visible = false;
                }
                QtEvent::Other => {}
            }
        }

        if need_reset_z {
            self.reset_video_z_order(backend);
        }

        false
    }

    /// `CompositorWin7::commitSurface()`
    pub fn commit_surface(&mut self) {
        let Some(stable) = self.stable.as_mut() else {
            return;
        };

        if let (Some(pos), Some(size)) = (self.pending_position, self.pending_size) {
            stable.set_geometry(pos.x, pos.y, size.width, size.height);
            self.pending_position = None;
            self.pending_size = None;
        } else if let Some(size) = self.pending_size.take() {
            stable.resize(size);
        } else if let Some(pos) = self.pending_position.take() {
            stable.move_to(pos);
        }
    }

    /// `CompositorWin7::resetVideoZOrder()`
    pub fn reset_video_z_order(&mut self, backend: &mut impl Win7SystemBackend) {
        // Place the video widget right behind the interface (and its root owner window).
        let mut bottom_hwnd = self.qml_window_hwnd;
        let mut current_hwnd = bottom_hwnd;
        while current_hwnd != 0 {
            bottom_hwnd = current_hwnd;
            current_hwnd = backend.get_window_owner(bottom_hwnd);
        }

        backend.set_window_pos(
            self.video_window_hwnd,
            bottom_hwnd,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }

    /// `CompositorWin7::onSurfacePositionChanged(const QPointF& position)`
    pub fn on_surface_position_changed(&mut self, position: PointF) {
        let dpr = self
            .stable
            .as_ref()
            .map(|s| s.device_pixel_ratio)
            .filter(|&r| r > 0.0)
            .unwrap_or(1.0);
        let point = PointF {
            x: position.x / dpr,
            y: position.y / dpr,
        };
        self.pending_position = Some(Point {
            x: point.x as i32,
            y: point.y as i32,
        });
    }

    /// `CompositorWin7::onSurfaceSizeChanged(const QSizeF& size)`
    pub fn on_surface_size_changed(&mut self, size: SizeF) {
        let dpr = self
            .stable
            .as_ref()
            .map(|s| s.device_pixel_ratio)
            .filter(|&r| r > 0.0)
            .unwrap_or(1.0);
        let area = SizeF {
            width: size.width / dpr,
            height: size.height / dpr,
        };
        self.pending_size = Some(Size {
            width: area.width.ceil() as i32,
            height: area.height.ceil() as i32,
        });
    }

    /// Combined property change handler mirroring `CompositorVideo::onSurfacePropertiesChanged`.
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

    /// Feeds a native Win32 message through `m_nativeEventFilter` and emits
    /// `windowStyleChanged` -> `resetVideoZOrder` on `WM_STYLECHANGED`.
    pub fn dispatch_native_message(
        &mut self,
        message: u32,
        backend: &mut impl Win7SystemBackend,
    ) -> bool {
        let prev_count = self
            .native_event_filter
            .as_ref()
            .map(|f| f.style_changed_count)
            .unwrap_or(0);
        let handled = self
            .native_event_filter
            .as_mut()
            .map(|f| f.native_event_filter(message))
            .unwrap_or(false);
        let new_count = self
            .native_event_filter
            .as_ref()
            .map(|f| f.style_changed_count)
            .unwrap_or(0);
        if new_count > prev_count {
            self.reset_video_z_order(backend);
        }
        handled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_accepts_only_windows_and_direct2d_platforms() {
        let comp = CompositorWin7::new(1);
        assert!(comp.init("windows"));
        assert!(comp.init("direct2d"));
        assert!(!comp.init("xcb"));
        assert!(!comp.init("wayland"));
        assert_eq!(comp.compositor_type(), CompositorType::Win7Compositor);
    }

    #[test]
    fn make_main_interface_and_setup_vout_window_configure_dwm_and_handles() {
        let mut comp = CompositorWin7::new(42);
        let mut backend = VirtualWin7Backend::default();
        let mut callback_ran = false;

        let ok = comp.make_main_interface(
            7,
            &mut backend,
            true,
            Some(|view: &mut QmlViewState| {
                view.active_focus_item = Some(99);
                callback_ran = true;
            }),
        );
        assert!(ok);
        assert!(callback_ran);
        assert!(comp.gui_created);
        assert!(comp.gui_flags.contains(CompositorVideoFlags::CAN_SHOW_PIP));
        assert_eq!(comp.active_focus_item(), Some(99));
        assert_eq!(
            backend.dwm_attr_calls,
            vec![
                DwmAttrCall {
                    hwnd: comp.video_window_hwnd,
                    attribute: DWMWA_EXCLUDED_FROM_PEEK,
                    value: true,
                },
                DwmAttrCall {
                    hwnd: comp.video_window_hwnd,
                    attribute: DWMWA_DISALLOW_PEEK,
                    value: true,
                },
            ]
        );

        let mut vout = VlcWindow::default();
        backend.composition_enabled = false;
        assert!(!comp.setup_vout_window(&mut vout, Some(5), &backend));

        backend.composition_enabled = true;
        assert!(comp.setup_vout_window(&mut vout, Some(5), &backend));
        assert_eq!(vout.window_type, VlcWindowType::Hwnd);
        assert_eq!(vout.hwnd, comp.stable.as_ref().unwrap().win_id);
        assert!(vout.x11_display_cleared);
        // Second setup_vout_window fails while m_wnd is already set.
        assert!(!comp.setup_vout_window(&mut vout, Some(6), &backend));
    }

    #[test]
    fn surface_scaling_and_combined_commit_update_stable_geometry() {
        let mut comp = CompositorWin7::new(1);
        let mut backend = VirtualWin7Backend::default();
        assert!(comp.make_main_interface::<fn(&mut QmlViewState)>(1, &mut backend, true, None));
        comp.stable.as_mut().unwrap().device_pixel_ratio = 1.5;

        comp.on_surface_properties_changed(
            Some(SizeF { width: 100.0, height: 50.0 }),
            Some(PointF { x: 15.0, y: 31.0 }),
        );

        let geom = comp.stable.as_ref().unwrap().geometry;
        assert_eq!(geom.x, 10);
        assert_eq!(geom.y, 20);
        // ceil(100.0 / 1.5) = ceil(66.666...) = 67; ceil(50.0 / 1.5) = ceil(33.333...) = 34
        assert_eq!(geom.width, 67);
        assert_eq!(geom.height, 34);
        assert!(comp.pending_position.is_none());
        assert!(comp.pending_size.is_none());
    }

    #[test]
    fn event_filter_and_native_style_changed_reset_video_z_order_to_root_owner() {
        let mut comp = CompositorWin7::new(1);
        let mut backend = VirtualWin7Backend::default();
        assert!(comp.make_main_interface::<fn(&mut QmlViewState)>(1, &mut backend, true, None));

        let qml_hwnd = comp.qml_window_hwnd;
        let owner_hwnd = 0x5000;
        let root_owner_hwnd = 0x6000;
        backend.owners.insert(qml_hwnd, owner_hwnd);
        backend.owners.insert(owner_hwnd, root_owner_hwnd);

        comp.qml_view.as_mut().unwrap().geometry = Rect {
            x: 10,
            y: 20,
            width: 1280,
            height: 720,
        };
        assert!(!comp.event_filter(QtEvent::Resize, &mut backend));
        assert_eq!(
            comp.video_widget.as_ref().unwrap().geometry,
            Rect { x: 10, y: 20, width: 1280, height: 720 }
        );

        comp.qml_view.as_mut().unwrap().minimized = true;
        assert!(!comp.event_filter(QtEvent::WindowStateChange, &mut backend));
        assert!(!comp.video_widget.as_ref().unwrap().visible);

        assert!(!comp.dispatch_native_message(WM_STYLECHANGED, &mut backend));
        assert_eq!(backend.window_pos_calls.len(), 2);
        assert_eq!(
            backend.window_pos_calls[1],
            SetWindowPosCall {
                hwnd: comp.video_window_hwnd,
                hwnd_insert_after: root_owner_hwnd,
                x: 0,
                y: 0,
                cx: 0,
                cy: 0,
                flags: SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            }
        );

        assert_eq!(comp.window_enable(&VlcWindowCfg::default()), VLC_SUCCESS);
        assert!(comp.window_enabled);
        comp.window_disable();
        assert!(!comp.window_enabled);

        comp.unload_gui();
        assert!(comp.interface_main_window().is_none());
        comp.destroy_main_interface();
        assert!(comp.video_widget.is_none());
    }
}
