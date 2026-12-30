//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_win7.hpp`.
//!
//! Upstream source: `modules/gui/qt/maininterface/compositor_win7.hpp` (~94 LOC)
//! and its paired implementation contract in `compositor_win7.cpp` / `compositor.hpp`.
//!
//! License provenance:
//! Copyright (C) 2020 VLC authors and VideoLAN.
//! Upstream licensed under the GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`) / GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).

#![allow(dead_code)]

use std::collections::HashMap;

use crate::prelude::*;

/// Upstream header guard identifier (`COMPOSITORDUMMYWIN32_H`).
pub const COMPOSITOR_WIN7_HEADER_GUARD: &str = "COMPOSITORDUMMYWIN32_H";

/// Win32 message identifier for window style changes (`WM_STYLECHANGED`).
pub const WM_STYLECHANGED: u32 = 0x007D;

/// Desktop Window Manager attribute: exclude window from Aero Peek (`DWMWA_EXCLUDED_FROM_PEEK`).
pub const DWMWA_EXCLUDED_FROM_PEEK: u32 = 12;

/// Desktop Window Manager attribute: disallow Aero Peek (`DWMWA_DISALLOW_PEEK`).
pub const DWMWA_DISALLOW_PEEK: u32 = 11;

/// Win32 `GetWindow` flag for querying a window's owner (`GW_OWNER`).
pub const GW_OWNER: u32 = 4;

/// Win32 `SetWindowPos` flags used when resetting video Z-order.
pub const SWP_NOSIZE: u32 = 0x0001;
pub const SWP_NOMOVE: u32 = 0x0002;
pub const SWP_NOACTIVATE: u32 = 0x0010;

/// Standard VLC success status code (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// Standard VLC generic error status code (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// Opaque object identifier replacing Qt `QObject*` parent pointers.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ObjectId(pub u64);

/// Opaque Win32 window handle replacing `HWND`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Hwnd(pub u64);

/// 2D integer point (`QPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct PointI {
    pub x: i32,
    pub y: i32,
}

impl PointI {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// 2D floating-point point (`QPointF`).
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

/// 2D integer size (`QSize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SizeI {
    pub width: i32,
    pub height: i32,
}

impl SizeI {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// 2D floating-point size (`QSizeF`).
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

/// 2D integer rectangle (`QRect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct RectI {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl RectI {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Compositor backend discriminant (`vlc::Compositor::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CompositorType {
    DummyCompositor,
    Win7Compositor,
    DirectCompositionCompositor,
    X11Compositor,
    WaylandCompositor,
    PlatformCompositor,
}

/// Capability flags for video-embedding compositors (`CompositorVideo::Flag`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CompositorFlags(pub u32);

impl CompositorFlags {
    pub const NONE: Self = Self(0);
    pub const CAN_SHOW_PIP: Self = Self(1);
    pub const HAS_ACRYLIC: Self = Self(2);
    pub const HAS_EXTENDED_FRAME: Self = Self(4);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Forward-declared taskbar widget handle (`WinTaskbarWidget`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct WinTaskbarWidget {
    pub attached_hwnd: Option<Hwnd>,
}

/// Forward-declared Win32 interface window handler (`InterfaceWindowHandlerWin32`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InterfaceWindowHandlerWin32 {
    pub active: bool,
}

/// Qt interface context descriptor (`qt_intf_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct QtIntf {
    pub platform_name: String,
    pub dwm_composition_enabled: bool,
}

impl Default for QtIntf {
    fn default() -> Self {
        Self {
            platform_name: String::from("windows"),
            dwm_composition_enabled: true,
        }
    }
}

/// Main QML UI context (`MainCtx`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MainCtx {
    pub name: String,
}

/// VLC window type (`enum vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    Dummy,
    Hwnd,
    Xid,
    Wayland,
}

/// Video output window configuration (`vlc_window_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

/// Video output window state (`vlc_window_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub handle_hwnd: Option<Hwnd>,
    pub has_x11_display: bool,
    pub enabled: bool,
}

/// Destroy callback signature (`Compositor::VoutDestroyCb`).
pub type VoutDestroyCb = fn(&mut VlcWindow);

/// Callback invoked just before showing the QML window.
pub type AboutToShowQuickWindowCallback = Box<dyn FnOnce(&mut QQuickWindow)>;

/// Qt widget attribute flags modeled from `CompositorWin7::makeMainInterface`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct WidgetAttributes {
    pub native_window: bool,
    pub paint_on_screen: bool,
    pub show_without_activating: bool,
    pub mouse_tracking: bool,
    pub auto_fill_background: bool,
    pub prevent_context_menu: bool,
    pub tool_frameless: bool,
}

/// Pure-Rust representation of a `QWidget` managed by `CompositorWin7`.
#[derive(Debug, Clone, PartialEq)]
pub struct QWidgetState {
    pub win_id: Hwnd,
    pub parent_win_id: Option<Hwnd>,
    pub geometry: RectI,
    pub visible: bool,
    pub background_black: bool,
    pub attributes: WidgetAttributes,
    pub dwm_attributes: HashMap<u32, bool>,
    pub device_pixel_ratio: f64,
}

impl QWidgetState {
    pub fn new(win_id: Hwnd, parent_win_id: Option<Hwnd>) -> Self {
        Self {
            win_id,
            parent_win_id,
            geometry: RectI::default(),
            visible: false,
            background_black: false,
            attributes: WidgetAttributes::default(),
            dwm_attributes: HashMap::new(),
            device_pixel_ratio: 1.0,
        }
    }

    pub fn set_geometry(&mut self, x: i32, y: i32, width: i32, height: i32) {
        self.geometry = RectI::new(x, y, width, height);
    }

    pub fn set_geometry_rect(&mut self, rect: RectI) {
        self.geometry = rect;
    }

    pub fn resize(&mut self, size: SizeI) {
        self.geometry.width = size.width;
        self.geometry.height = size.height;
    }

    pub fn r#move(&mut self, pos: PointI) {
        self.geometry.x = pos.x;
        self.geometry.y = pos.y;
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    pub fn hide(&mut self) {
        self.visible = false;
    }

    pub fn set_dwm_attribute(&mut self, attr: u32, value: bool) {
        self.dwm_attributes.insert(attr, value);
    }
}

/// Focused QML item descriptor (`QQuickItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QQuickItem {
    pub object_name: String,
    pub has_active_focus: bool,
}

/// Window state bitmask matching Qt window states (`Qt::WindowState`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct WindowStates(pub u32);

impl WindowStates {
    pub const WINDOW_NO_STATE: Self = Self(0);
    pub const WINDOW_MINIMIZED: Self = Self(1);
    pub const WINDOW_MAXIMIZED: Self = Self(2);
    pub const WINDOW_FULL_SCREEN: Self = Self(4);

    pub const fn is_minimized(self) -> bool {
        (self.0 & Self::WINDOW_MINIMIZED.0) != 0
    }
}

/// Quick window handle (`QQuickWindow` / `QWindow`).
#[derive(Debug, Clone, PartialEq)]
pub struct QQuickWindow {
    pub win_id: Hwnd,
    pub geometry: RectI,
    pub visible: bool,
    pub window_states: WindowStates,
    pub transparent_background: bool,
    pub owner_hwnd: Option<Hwnd>,
}

impl QQuickWindow {
    pub fn new(win_id: Hwnd) -> Self {
        Self {
            win_id,
            geometry: RectI::default(),
            visible: false,
            window_states: WindowStates::WINDOW_NO_STATE,
            transparent_background: false,
            owner_hwnd: None,
        }
    }
}

/// QML view state (`QQuickView`).
#[derive(Debug, Clone, PartialEq)]
pub struct QQuickViewState {
    pub window: QQuickWindow,
    pub resize_root_object_to_view: bool,
    pub event_filter_installed: bool,
    pub active_focus_item: Option<QQuickItem>,
}

impl QQuickViewState {
    pub fn new(win_id: Hwnd) -> Self {
        Self {
            window: QQuickWindow::new(win_id),
            resize_root_object_to_view: false,
            event_filter_installed: false,
            active_focus_item: None,
        }
    }
}

/// Qt event types handled by `CompositorWin7::eventFilter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtEventType {
    Move,
    Resize,
    ApplicationStateChange,
    WindowStateChange,
    FocusIn,
    Show,
    Hide,
    Other(u32),
}

/// Qt event payload (`QEvent`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct QtEvent {
    pub event_type: QtEventType,
}

impl QtEvent {
    pub const fn new(event_type: QtEventType) -> Self {
        Self { event_type }
    }
}

/// Win32 native message passed to `Win7NativeEventFilter::nativeEventFilter` (`MSG`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Win32Message {
    pub hwnd: Hwnd,
    pub message: u32,
    pub wparam: usize,
    pub lparam: isize,
}

/// Recorded Z-order placement operation (`SetWindowPos`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ZOrderPlacement {
    pub target_hwnd: Hwnd,
    pub insert_after_hwnd: Hwnd,
    pub flags: u32,
}

/// Native Windows event filter monitoring style changes (`vlc::Win7NativeEventFilter`).
///
/// Mirrors `Win7NativeEventFilter` (`QObject` + `QAbstractNativeEventFilter`) from
/// `modules/gui/qt/maininterface/compositor_win7.hpp`.
pub struct Win7NativeEventFilter {
    parent: Option<ObjectId>,
    style_changed_count: u64,
    window_style_changed_listeners: Vec<Box<dyn FnMut()>>,
}

impl std::fmt::Debug for Win7NativeEventFilter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Win7NativeEventFilter")
            .field("parent", &self.parent)
            .field("style_changed_count", &self.style_changed_count)
            .field("listeners_len", &self.window_style_changed_listeners.len())
            .finish()
    }
}

impl Default for Win7NativeEventFilter {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Win7NativeEventFilter {
    /// Constructs a new `Win7NativeEventFilter`.
    pub fn new(parent: Option<ObjectId>) -> Self {
        Self {
            parent,
            style_changed_count: 0,
            window_style_changed_listeners: Vec::new(),
        }
    }

    /// Returns the parent object identifier, if any.
    pub fn parent(&self) -> Option<ObjectId> {
        self.parent
    }

    /// Registers a slot callback for the `windowStyleChanged()` signal.
    pub fn connect_window_style_changed<F>(&mut self, listener: F)
    where
        F: FnMut() + 'static,
    {
        self.window_style_changed_listeners.push(Box::new(listener));
    }

    /// Number of `windowStyleChanged()` signals emitted so far.
    pub fn style_changed_count(&self) -> u64 {
        self.style_changed_count
    }

    /// Emits `windowStyleChanged()`.
    fn emit_window_style_changed(&mut self) {
        self.style_changed_count = self.style_changed_count.saturating_add(1);
        for listener in &mut self.window_style_changed_listeners {
            listener();
        }
    }

    /// Filters native Win32 events not reported by Qt (`nativeEventFilter`).
    ///
    /// Emits `windowStyleChanged()` when `message.message == WM_STYLECHANGED`,
    /// and always returns `false` so Qt continues processing the message.
    pub fn native_event_filter(
        &mut self,
        _event_type: &[u8],
        message: &Win32Message,
        _result: Option<&mut isize>,
    ) -> bool {
        if message.message == WM_STYLECHANGED {
            self.emit_window_style_changed();
        }
        false
    }
}

/// Abstract compositor interface (`vlc::Compositor`).
pub trait Compositor {
    fn init(&mut self) -> bool;
    fn make_main_interface(
        &mut self,
        main_ctx: MainCtx,
        about_to_show_quick_window_callback: Option<AboutToShowQuickWindowCallback>,
    ) -> bool;
    fn destroy_main_interface(&mut self);
    fn unload_gui(&mut self);
    fn setup_vout_window(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> bool;
    fn interface_main_window(&self) -> Option<&QQuickWindow>;
    fn compositor_type(&self) -> CompositorType;
    fn active_focus_item(&self) -> Option<&QQuickItem>;
}

/// Windows 7 DWM-backed video compositor (`vlc::CompositorWin7`).
///
/// Mirrors `CompositorWin7 : public CompositorVideo` from
/// `modules/gui/qt/maininterface/compositor_win7.hpp`.
pub struct CompositorWin7 {
    m_intf: QtIntf,
    m_parent: Option<ObjectId>,
    m_main_ctx: Option<MainCtx>,
    m_wnd_active: bool,
    m_destroy_cb: Option<VoutDestroyCb>,
    m_common_window_enabled: bool,
    m_gui_created: bool,
    m_gui_flags: CompositorFlags,

    m_video_widget: Option<QWidgetState>,
    m_stable: Option<QWidgetState>,
    m_qml_view: Option<Box<QQuickViewState>>,
    m_native_event_filter: Option<Box<Win7NativeEventFilter>>,

    m_qml_window_hwnd: Option<Hwnd>,
    m_video_window_hwnd: Option<Hwnd>,

    m_pending_size: Option<SizeI>,
    m_pending_position: Option<PointI>,

    m_interface_window_handler: Option<InterfaceWindowHandlerWin32>,
    m_taskbar_widget: Option<WinTaskbarWidget>,
    m_last_z_order: Option<ZOrderPlacement>,
    m_z_order_reset_count: u64,
    m_hwnd_owner_map: HashMap<Hwnd, Hwnd>,
}

impl std::fmt::Debug for CompositorWin7 {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CompositorWin7")
            .field("m_intf", &self.m_intf)
            .field("m_parent", &self.m_parent)
            .field("m_main_ctx", &self.m_main_ctx)
            .field("m_wnd_active", &self.m_wnd_active)
            .field("m_common_window_enabled", &self.m_common_window_enabled)
            .field("m_gui_created", &self.m_gui_created)
            .field("m_qml_window_hwnd", &self.m_qml_window_hwnd)
            .field("m_video_window_hwnd", &self.m_video_window_hwnd)
            .field("m_pending_size", &self.m_pending_size)
            .field("m_pending_position", &self.m_pending_position)
            .field("m_z_order_reset_count", &self.m_z_order_reset_count)
            .finish()
    }
}

impl CompositorWin7 {
    /// Constructs a new `CompositorWin7` instance.
    pub fn new(intf: QtIntf, parent: Option<ObjectId>) -> Self {
        Self {
            m_intf: intf,
            m_parent: parent,
            m_main_ctx: None,
            m_wnd_active: false,
            m_destroy_cb: None,
            m_common_window_enabled: false,
            m_gui_created: false,
            m_gui_flags: CompositorFlags::NONE,
            m_video_widget: None,
            m_stable: None,
            m_qml_view: None,
            m_native_event_filter: None,
            m_qml_window_hwnd: None,
            m_video_window_hwnd: None,
            m_pending_size: None,
            m_pending_position: None,
            m_interface_window_handler: None,
            m_taskbar_widget: None,
            m_last_z_order: None,
            m_z_order_reset_count: 0,
            m_hwnd_owner_map: HashMap::new(),
        }
    }

    /// Returns whether the compositor supports combined surface updates (`true`).
    pub fn can_do_combined_surface_updates(&self) -> bool {
        true
    }

    /// Commits pending size and/or position updates to `m_stable` atomically.
    pub fn commit_surface(&mut self) {
        let Some(stable) = self.m_stable.as_mut() else {
            return;
        };

        match (self.m_pending_position.take(), self.m_pending_size.take()) {
            (Some(pos), Some(size)) => {
                stable.set_geometry(pos.x, pos.y, size.width, size.height);
            }
            (None, Some(size)) => {
                stable.resize(size);
            }
            (Some(pos), None) => {
                stable.r#move(pos);
            }
            (None, None) => {}
        }
    }

    /// Enables the video window (`windowEnable`).
    pub fn window_enable(&mut self, _cfg: &VlcWindowCfg) -> i32 {
        self.m_common_window_enabled = true;
        VLC_SUCCESS
    }

    /// Checked Rust wrapper around `window_enable`.
    pub fn window_enable_checked(&mut self, cfg: &VlcWindowCfg) -> VlcResult<()> {
        if self.window_enable(cfg) == VLC_SUCCESS {
            Ok(())
        } else {
            Err(VlcError::Generic(String::from("failed to enable win7 window")))
        }
    }

    /// Disables the video window (`windowDisable`).
    pub fn window_disable(&mut self) {
        self.m_common_window_enabled = false;
    }

    /// Registers a Win32 owner relationship (`GW_OWNER`) for Z-order resolution.
    pub fn set_window_owner(&mut self, child: Hwnd, owner: Hwnd) {
        self.m_hwnd_owner_map.insert(child, owner);
    }

    /// Places `m_video_window_hwnd` immediately behind the root owner of `m_qml_window_hwnd`.
    pub fn reset_video_z_order(&mut self) {
        let Some(video_hwnd) = self.m_video_window_hwnd else {
            return;
        };
        let Some(mut bottom_hwnd) = self.m_qml_window_hwnd else {
            return;
        };

        // Guard against synthetic cycles in the owner map.
        let mut hops = 0usize;
        let max_hops = self.m_hwnd_owner_map.len().saturating_add(1);
        while let Some(&owner) = self.m_hwnd_owner_map.get(&bottom_hwnd) {
            if owner == bottom_hwnd || hops >= max_hops {
                break;
            }
            bottom_hwnd = owner;
            hops += 1;
        }

        self.m_last_z_order = Some(ZOrderPlacement {
            target_hwnd: video_hwnd,
            insert_after_hwnd: bottom_hwnd,
            flags: SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        });
        self.m_z_order_reset_count = self.m_z_order_reset_count.saturating_add(1);
    }

    /// Handles surface position changes in logical coordinates (`onSurfacePositionChanged`).
    pub fn on_surface_position_changed(&mut self, position: PointF) {
        let dpr = self
            .m_stable
            .as_ref()
            .map(|w| w.device_pixel_ratio)
            .filter(|&r| r > 0.0)
            .unwrap_or(1.0);
        let point_x = position.x / dpr;
        let point_y = position.y / dpr;
        self.m_pending_position = Some(PointI::new(point_x as i32, point_y as i32));
    }

    /// Handles surface size changes in logical coordinates (`onSurfaceSizeChanged`).
    pub fn on_surface_size_changed(&mut self, size: SizeF) {
        let dpr = self
            .m_stable
            .as_ref()
            .map(|w| w.device_pixel_ratio)
            .filter(|&r| r > 0.0)
            .unwrap_or(1.0);
        let width = (size.width / dpr).ceil() as i32;
        let height = (size.height / dpr).ceil() as i32;
        self.m_pending_size = Some(SizeI::new(width, height));
    }

    /// Dispatches combined surface property changes per `CompositorVideo::onSurfacePropertiesChanged`.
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

    /// Filters Qt events on `m_qmlView` (`CompositorWin7::eventFilter`).
    pub fn event_filter(&mut self, _obj: Option<ObjectId>, ev: &QtEvent) -> bool {
        let (Some(video_widget), Some(qml_view)) =
            (self.m_video_widget.as_mut(), self.m_qml_view.as_ref())
        else {
            return false;
        };

        let qml_geom = qml_view.window.geometry;
        let qml_states = qml_view.window.window_states;
        let mut need_reset_z_order = false;

        match ev.event_type {
            QtEventType::Move
            | QtEventType::Resize
            | QtEventType::ApplicationStateChange => {
                video_widget.set_geometry_rect(qml_geom);
                need_reset_z_order = true;
            }
            QtEventType::WindowStateChange => {
                if qml_states.is_minimized() {
                    video_widget.hide();
                } else {
                    video_widget.set_visible(true);
                    video_widget.set_geometry_rect(qml_geom);
                    need_reset_z_order = true;
                }
            }
            QtEventType::FocusIn => {
                need_reset_z_order = true;
            }
            QtEventType::Show => {
                video_widget.set_visible(true);
                need_reset_z_order = true;
            }
            QtEventType::Hide => {
                video_widget.hide();
            }
            QtEventType::Other(_) => {}
        }

        if need_reset_z_order {
            self.reset_video_z_order();
        }

        false
    }

    /// Processes a Win32 message through `m_native_event_filter` and resets Z-order on style change.
    pub fn process_native_event(
        &mut self,
        event_type: &[u8],
        message: &Win32Message,
        result: Option<&mut isize>,
    ) -> bool {
        let Some(filter) = self.m_native_event_filter.as_mut() else {
            return false;
        };
        let before = filter.style_changed_count();
        let handled = filter.native_event_filter(event_type, message, result);
        if filter.style_changed_count() > before {
            self.reset_video_z_order();
        }
        handled
    }

    /// Returns a reference to the backing video widget, if created.
    pub fn video_widget(&self) -> Option<&QWidgetState> {
        self.m_video_widget.as_ref()
    }

    /// Returns a reference to the stable native video child widget, if created.
    pub fn stable_widget(&self) -> Option<&QWidgetState> {
        self.m_stable.as_ref()
    }

    /// Returns a mutable reference to the stable widget (for configuring DPI/test state).
    pub fn stable_widget_mut(&mut self) -> Option<&mut QWidgetState> {
        self.m_stable.as_mut()
    }

    /// Returns a mutable reference to the QML view (for geometry/focus updates).
    pub fn qml_view_mut(&mut self) -> Option<&mut QQuickViewState> {
        self.m_qml_view.as_deref_mut()
    }

    /// Returns the QML window HWND (`m_qmlWindowHWND`).
    pub fn qml_window_hwnd(&self) -> Option<Hwnd> {
        self.m_qml_window_hwnd
    }

    /// Returns the video window HWND (`m_videoWindowHWND`).
    pub fn video_window_hwnd(&self) -> Option<Hwnd> {
        self.m_video_window_hwnd
    }

    /// Returns pending uncommitted size (`m_pendingSize`).
    pub fn pending_size(&self) -> Option<SizeI> {
        self.m_pending_size
    }

    /// Returns pending uncommitted position (`m_pendingPosition`).
    pub fn pending_position(&self) -> Option<PointI> {
        self.m_pending_position
    }

    /// Returns the last recorded Z-order placement, if any.
    pub fn last_z_order(&self) -> Option<ZOrderPlacement> {
        self.m_last_z_order
    }

    /// Returns the number of Z-order resets performed.
    pub fn z_order_reset_count(&self) -> u64 {
        self.m_z_order_reset_count
    }

    /// Returns whether `commonWindowEnable()` is currently active.
    pub fn is_common_window_enabled(&self) -> bool {
        self.m_common_window_enabled
    }

    /// Releases the vout window handle when destroyed.
    pub fn release_vout_window(&mut self, wnd: &mut VlcWindow) {
        if let Some(cb) = self.m_destroy_cb.take() {
            cb(wnd);
        }
        self.m_wnd_active = false;
    }
}

impl Compositor for CompositorWin7 {
    fn init(&mut self) -> bool {
        let platform = self.m_intf.platform_name.as_str();
        platform == "windows" || platform == "direct2d"
    }

    fn make_main_interface(
        &mut self,
        main_ctx: MainCtx,
        about_to_show_quick_window_callback: Option<AboutToShowQuickWindowCallback>,
    ) -> bool {
        self.m_main_ctx = Some(main_ctx);

        let video_hwnd = Hwnd(0x1001);
        let stable_hwnd = Hwnd(0x1002);
        let qml_hwnd = Hwnd(0x1003);

        let mut video_widget = QWidgetState::new(video_hwnd, None);
        video_widget.attributes.tool_frameless = true;
        video_widget.set_visible(true);
        video_widget.set_dwm_attribute(DWMWA_EXCLUDED_FROM_PEEK, true);
        video_widget.set_dwm_attribute(DWMWA_DISALLOW_PEEK, true);

        let mut stable = QWidgetState::new(stable_hwnd, Some(video_hwnd));
        stable.background_black = true;
        stable.attributes = WidgetAttributes {
            native_window: true,
            paint_on_screen: true,
            show_without_activating: true,
            mouse_tracking: true,
            auto_fill_background: true,
            prevent_context_menu: true,
            tool_frameless: false,
        };
        stable.set_visible(true);

        let mut qml_view = Box::new(QQuickViewState::new(qml_hwnd));
        qml_view.resize_root_object_to_view = true;
        qml_view.window.transparent_background = true;
        qml_view.event_filter_installed = true;

        self.m_video_window_hwnd = Some(video_hwnd);
        self.m_qml_window_hwnd = Some(qml_hwnd);
        self.m_video_widget = Some(video_widget);
        self.m_stable = Some(stable);
        self.m_native_event_filter = Some(Box::new(Win7NativeEventFilter::new(None)));

        self.m_gui_flags = CompositorFlags::CAN_SHOW_PIP;
        self.m_gui_created = true;
        self.m_interface_window_handler = Some(InterfaceWindowHandlerWin32 { active: true });
        self.m_taskbar_widget = Some(WinTaskbarWidget {
            attached_hwnd: Some(qml_hwnd),
        });

        if let Some(cb) = about_to_show_quick_window_callback {
            cb(&mut qml_view.window);
        }
        qml_view.window.visible = true;
        self.m_qml_view = Some(qml_view);

        true
    }

    fn destroy_main_interface(&mut self) {
        self.m_taskbar_widget = None;
        self.m_main_ctx = None;
        self.m_video_widget = None;
        self.m_stable = None;
        self.m_video_window_hwnd = None;
    }

    fn unload_gui(&mut self) {
        self.m_interface_window_handler = None;
        self.m_qml_view = None;
        self.m_qml_window_hwnd = None;
        self.m_native_event_filter = None;
        self.m_gui_created = false;
    }

    fn setup_vout_window(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> bool {
        if self.m_wnd_active {
            return false;
        }
        if !self.m_intf.dwm_composition_enabled {
            return false;
        }
        let Some(stable) = self.m_stable.as_ref() else {
            return false;
        };

        self.m_wnd_active = true;
        self.m_destroy_cb = destroy_cb;
        wnd.window_type = VlcWindowType::Hwnd;
        wnd.handle_hwnd = Some(stable.win_id);
        wnd.has_x11_display = false;
        true
    }

    fn interface_main_window(&self) -> Option<&QQuickWindow> {
        self.m_qml_view.as_deref().map(|view| &view.window)
    }

    fn compositor_type(&self) -> CompositorType {
        CompositorType::Win7Compositor
    }

    fn active_focus_item(&self) -> Option<&QQuickItem> {
        self.m_qml_view
            .as_deref()
            .and_then(|view| view.active_focus_item.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_checks_windows_or_direct2d_platform() {
        let mut win_comp = CompositorWin7::new(
            QtIntf {
                platform_name: String::from("windows"),
                dwm_composition_enabled: true,
            },
            None,
        );
        assert!(win_comp.init());
        assert_eq!(win_comp.compositor_type(), CompositorType::Win7Compositor);
        assert!(win_comp.can_do_combined_surface_updates());

        let mut d2d_comp = CompositorWin7::new(
            QtIntf {
                platform_name: String::from("direct2d"),
                dwm_composition_enabled: true,
            },
            None,
        );
        assert!(d2d_comp.init());

        let mut xcb_comp = CompositorWin7::new(
            QtIntf {
                platform_name: String::from("xcb"),
                dwm_composition_enabled: true,
            },
            None,
        );
        assert!(!xcb_comp.init());
    }

    #[test]
    fn make_interface_setup_vout_and_teardown() {
        use std::cell::Cell;
        use std::rc::Rc;

        let mut comp = CompositorWin7::new(QtIntf::default(), None);
        let callback_called = Rc::new(Cell::new(false));
        let callback_flag = Rc::clone(&callback_called);
        let ok = comp.make_main_interface(
            MainCtx {
                name: String::from("vlc-main"),
            },
            Some(Box::new(move |win| {
                assert!(win.transparent_background);
                callback_flag.set(true);
            })),
        );
        assert!(ok);
        assert!(callback_called.get());
        assert!(comp.interface_main_window().is_some());
        assert!(comp.interface_main_window().unwrap().visible);

        let video_widget = comp.video_widget().unwrap();
        assert_eq!(video_widget.dwm_attributes.get(&DWMWA_EXCLUDED_FROM_PEEK), Some(&true));
        assert_eq!(video_widget.dwm_attributes.get(&DWMWA_DISALLOW_PEEK), Some(&true));

        let mut wnd = VlcWindow::default();
        assert!(comp.setup_vout_window(&mut wnd, None));
        assert_eq!(wnd.window_type, VlcWindowType::Hwnd);
        assert_eq!(wnd.handle_hwnd, comp.stable_widget().map(|s| s.win_id));
        assert!(!comp.setup_vout_window(&mut wnd, None));

        comp.unload_gui();
        assert!(comp.interface_main_window().is_none());
        comp.destroy_main_interface();
        assert!(comp.video_widget().is_none());
    }

    #[test]
    fn setup_vout_window_fails_when_dwm_disabled() {
        let mut comp = CompositorWin7::new(
            QtIntf {
                platform_name: String::from("windows"),
                dwm_composition_enabled: false,
            },
            None,
        );
        assert!(comp.make_main_interface(MainCtx::default(), None));
        let mut wnd = VlcWindow::default();
        assert!(!comp.setup_vout_window(&mut wnd, None));
    }

    #[test]
    fn combined_surface_updates_scale_and_commit_atomically() {
        let mut comp = CompositorWin7::new(QtIntf::default(), None);
        assert!(comp.make_main_interface(MainCtx::default(), None));
        comp.stable_widget_mut().unwrap().device_pixel_ratio = 2.0;

        comp.on_surface_position_changed(PointF::new(25.0, 41.0));
        comp.on_surface_size_changed(SizeF::new(301.0, 200.0));
        assert_eq!(comp.pending_position(), Some(PointI::new(12, 20)));
        assert_eq!(comp.pending_size(), Some(SizeI::new(151, 100)));

        comp.commit_surface();
        assert_eq!(comp.pending_position(), None);
        assert_eq!(comp.pending_size(), None);
        assert_eq!(
            comp.stable_widget().unwrap().geometry,
            RectI::new(12, 20, 151, 100)
        );
    }

    #[test]
    fn native_event_filter_and_qt_event_filter_update_z_order_and_visibility() {
        let mut comp = CompositorWin7::new(QtIntf::default(), None);
        assert!(comp.make_main_interface(MainCtx::default(), None));

        let qml_hwnd = comp.qml_window_hwnd().unwrap();
        let owner_hwnd = Hwnd(0x9999);
        comp.set_window_owner(qml_hwnd, owner_hwnd);

        let msg = Win32Message {
            hwnd: qml_hwnd,
            message: WM_STYLECHANGED,
            wparam: 0,
            lparam: 0,
        };
        assert!(!comp.process_native_event(b"windows_generic_MSG", &msg, None));
        assert_eq!(comp.z_order_reset_count(), 1);
        assert_eq!(
            comp.last_z_order().unwrap(),
            ZOrderPlacement {
                target_hwnd: comp.video_window_hwnd().unwrap(),
                insert_after_hwnd: owner_hwnd,
                flags: SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            }
        );

        comp.qml_view_mut().unwrap().window.geometry = RectI::new(10, 20, 1280, 720);
        comp.qml_view_mut().unwrap().window.window_states = WindowStates::WINDOW_MINIMIZED;
        assert!(!comp.event_filter(None, &QtEvent::new(QtEventType::WindowStateChange)));
        assert!(!comp.video_widget().unwrap().visible);

        comp.qml_view_mut().unwrap().window.window_states = WindowStates::WINDOW_NO_STATE;
        assert!(!comp.event_filter(None, &QtEvent::new(QtEventType::WindowStateChange)));
        assert!(comp.video_widget().unwrap().visible);
        assert_eq!(
            comp.video_widget().unwrap().geometry,
            RectI::new(10, 20, 1280, 720)
        );
        assert_eq!(comp.z_order_reset_count(), 2);
    }
}
