//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/maininterface/compositor.hpp`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Defines the Qt main-interface compositor abstraction (`Compositor`), the
//! video-embedding compositor base (`CompositorVideo`, its capability `CompositorFlag`
//! bitflags, `QmlUiSurface` interface, surface property dispatch, and common
//! window/GUI lifecycle helpers), and the ordered fallback `CompositorFactory`.

use std::fmt;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, BitXor, BitXorAssign, Not};
use std::str::FromStr;

use crate::prelude::*;

/// Floating-point scalar type corresponding to Qt `qreal`.
pub type QReal = f64;

/// 2D floating-point point (`QPointF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PointF {
    pub x: QReal,
    pub y: QReal,
}

impl PointF {
    pub const fn new(x: QReal, y: QReal) -> Self {
        Self { x, y }
    }
}

/// 2D floating-point size (`QSizeF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SizeF {
    pub width: QReal,
    pub height: QReal,
}

impl SizeF {
    pub const fn new(width: QReal, height: QReal) -> Self {
        Self { width, height }
    }

    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

/// Integer rectangle representing a blur/mask region (`QRegion` bounding rect).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RegionRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl RegionRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }
}

/// Graphics API reported by Qt's scene graph renderer (`QSGRendererInterface::GraphicsApi`).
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

/// Window stacking/visibility state (`vlc_window_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcWindowState {
    #[default]
    Normal = 0,
    Above = 1,
    Below = 2,
}

impl TryFrom<u32> for VlcWindowState {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            0 => Ok(Self::Normal),
            1 => Ok(Self::Above),
            2 => Ok(Self::Below),
            other => Err(VlcError::InvalidArg(format!(
                "invalid vlc_window_state value: {other}"
            ))),
        }
    }
}

/// Window configuration passed to `windowEnable` (`vlc_window_cfg_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

/// Callback invoked when a `VlcWindow` is destroyed (`Compositor::VoutDestroyCb`).
pub type VoutDestroyCb = fn(&mut VlcWindow);

/// Callback invoked right before showing a `QQuickWindow` in `makeMainInterface`.
pub type AboutToShowQuickWindowCb = Box<dyn FnMut(&mut QQuickWindow)>;

/// Window info flags exposed on `vlc_window_t::info`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowInfo {
    pub has_double_click: bool,
}

/// Opaque/managed VLC video output window handle (`vlc_window_t`).
#[derive(Debug, Clone, Default)]
pub struct VlcWindow {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    pub fullscreen_output_id: Option<String>,
    pub state: VlcWindowState,
    pub info: VlcWindowInfo,
    pub has_compositor_ops: bool,
    pub destroy_cb: Option<VoutDestroyCb>,
}

/// Qt interface context handle (`qt_intf_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QtIntf {
    pub pip_mode_enabled: bool,
    pub backdrop_blur_enabled: bool,
    pub platform_name: String,
}

/// Qt main context state (`MainCtx`) referenced by `Compositor` and `CompositorVideo`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MainCtx {
    pub can_show_video_pip: bool,
    pub window_support_extended_frame: bool,
    pub has_acrylic_surface: bool,
    pub use_client_side_decoration: bool,
    pub window_extended_margin: i32,
    pub video_surface_provider_attached: bool,
}

impl MainCtx {
    pub fn set_can_show_video_pip(&mut self, can_show: bool) {
        self.can_show_video_pip = can_show;
    }

    pub fn set_window_support_extended_frame(&mut self, support: bool) {
        self.window_support_extended_frame = support;
    }

    pub fn window_support_extended_frame(&self) -> bool {
        self.window_support_extended_frame
    }

    pub fn set_has_acrylic_surface(&mut self, has_acrylic: bool) {
        self.has_acrylic_surface = has_acrylic;
    }

    pub fn has_acrylic_surface(&self) -> bool {
        self.has_acrylic_surface
    }

    pub fn use_client_side_decoration(&self) -> bool {
        self.use_client_side_decoration
    }

    pub fn window_extended_margin(&self) -> i32 {
        self.window_extended_margin
    }

    pub fn set_video_surface_provider(&mut self, attached: bool) {
        self.video_surface_provider_attached = attached;
    }
}

/// Forward-declared QML engine handle (`QQmlEngine`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QmlEngine {
    pub id: u64,
}

/// Forward-declared QML component handle (`QQmlComponent`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QmlComponent {
    pub url: String,
}

/// Forward-declared Qt Quick scene item (`QQuickItem`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QQuickItem {
    pub object_name: String,
    pub has_active_focus: bool,
}

/// Forward-declared Qt Quick window (`QQuickWindow`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QQuickWindow {
    pub has_handle: bool,
    pub depth_buffer_size: i32,
    pub graphics_api: GraphicsApi,
    pub active_focus_item: Option<QQuickItem>,
}

/// Forward-declared Qt top-level window (`QWindow`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QWindow {
    pub width: i32,
    pub height: i32,
    pub active: bool,
    pub mask: Option<RegionRect>,
    pub quick_window: Option<QQuickWindow>,
}

impl QWindow {
    pub fn as_quick_window(&self) -> Option<&QQuickWindow> {
        self.quick_window.as_ref()
    }
}

/// Forward-declared Qt Quick view (`QQuickView`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct QQuickView {
    pub engine: QmlEngine,
    pub root_item: Option<QQuickItem>,
}

impl QQuickView {
    pub fn engine(&self) -> &QmlEngine {
        &self.engine
    }

    pub fn set_content(&mut self, item: QQuickItem) {
        self.root_item = Some(item);
    }
}

/// Video window handler (`VideoWindowHandler`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoWindowHandler {
    pub bound_window: bool,
    pub enabled: bool,
    pub requested_width: u32,
    pub requested_height: u32,
    pub requested_state: VlcWindowState,
    pub fullscreen_requested: bool,
    pub fullscreen_output_id: Option<String>,
}

impl VideoWindowHandler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_window(&mut self, has_window: bool) {
        self.bound_window = has_window;
    }

    pub fn request_resize_video(&mut self, width: u32, height: u32) {
        self.requested_width = width;
        self.requested_height = height;
    }

    pub fn request_video_state(&mut self, state: VlcWindowState) {
        self.requested_state = state;
    }

    pub fn request_video_windowed(&mut self) {
        self.fullscreen_requested = false;
        self.fullscreen_output_id = None;
    }

    pub fn request_video_fullscreen(&mut self, id: Option<&str>) {
        self.fullscreen_requested = true;
        self.fullscreen_output_id = id.map(str::to_owned);
    }

    pub fn disable(&mut self) {
        self.enabled = false;
    }
}

/// Video surface provider (`VideoSurfaceProvider`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VideoSurfaceProvider {
    pub threaded_updates: bool,
    pub enabled: bool,
    pub video_embed: bool,
    pub connected: bool,
    pub bound_window_id: Option<u64>,
}

impl VideoSurfaceProvider {
    pub fn new(threaded_updates: bool) -> Self {
        Self {
            threaded_updates,
            enabled: false,
            video_embed: false,
            connected: false,
            bound_window_id: None,
        }
    }

    pub fn enable(&mut self, wnd: &VlcWindow) {
        self.enabled = true;
        self.bound_window_id = Some(wnd.id);
    }

    pub fn set_video_embed(&mut self, embed: bool) {
        self.video_embed = embed;
    }

    pub fn disable(&mut self) {
        self.enabled = false;
        self.bound_window_id = None;
    }
}

/// Interface window handler (`InterfaceWindowHandler`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InterfaceWindowHandler {
    pub attached: bool,
}

/// Windows taskbar integration widget (`WinTaskbarWidget`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct WinTaskbarWidget {
    pub native_filter_installed: bool,
}

/// Main QML UI controller (`MainUI`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MainUi {
    pub setup_complete: bool,
    pub root_created: bool,
}

impl MainUi {
    pub fn setup(&mut self, _engine: &QmlEngine) -> bool {
        self.setup_complete = true;
        true
    }

    pub fn create_root_item(&mut self) -> Option<QQuickItem> {
        if !self.setup_complete {
            return None;
        }
        self.root_created = true;
        Some(QQuickItem {
            object_name: String::from("MainUIRoot"),
            has_active_focus: false,
        })
    }
}

/// Window backdrop/effects module (`WindowEffectsModule`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct WindowEffectsModule {
    pub module_loaded: bool,
    pub blur_behind_available: bool,
    pub blur_enabled: bool,
    pub blur_region: Option<RegionRect>,
}

impl WindowEffectsModule {
    pub fn is_blur_behind_available(&self) -> bool {
        self.module_loaded && self.blur_behind_available
    }

    pub fn set_blur_behind(&mut self, enable: bool, region: Option<RegionRect>) {
        self.blur_enabled = enable;
        self.blur_region = region;
    }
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

impl CompositorType {
    /// Returns the VLC configuration name associated with this compositor type.
    pub const fn as_name(self) -> &'static str {
        match self {
            Self::DummyCompositor => "dummy",
            Self::Win7Compositor => "win7",
            Self::DirectCompositionCompositor => "dcomp",
            Self::X11Compositor => "x11",
            Self::WaylandCompositor => "wayland",
            Self::PlatformCompositor => "platform",
        }
    }
}

impl fmt::Display for CompositorType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_name())
    }
}

impl FromStr for CompositorType {
    type Err = VlcError;

    fn from_str(s: &str) -> VlcResult<Self> {
        match s {
            "dummy" => Ok(Self::DummyCompositor),
            "win7" => Ok(Self::Win7Compositor),
            "dcomp" => Ok(Self::DirectCompositionCompositor),
            "x11" => Ok(Self::X11Compositor),
            "wayland" => Ok(Self::WaylandCompositor),
            "platform" => Ok(Self::PlatformCompositor),
            _ => Err(VlcError::NotFound(format!("unknown compositor type: {s}"))),
        }
    }
}

/// Abstract Qt compositor interface (`vlc::Compositor`).
pub trait Compositor {
    /// Initializes the compositor backend before creating the main interface.
    fn init(&mut self) -> bool;

    /// Builds the main interface UI and attaches optional pre-show hook.
    fn make_main_interface(
        &mut self,
        intf: &mut MainCtx,
        about_to_show_quick_window: Option<AboutToShowQuickWindowCb>,
    ) -> bool;

    /// Releases all resources before destroying the compositor.
    fn destroy_main_interface(&mut self);

    /// Destroys QML/UI resources while preserving video-surface dependencies.
    fn unload_gui(&mut self);

    /// Configures a `VlcWindow` for embedded video output.
    fn setup_vout_window(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> bool;

    /// Returns the concrete `CompositorType`.
    fn compositor_type(&self) -> CompositorType;

    /// Returns the interface main `QWindow`, if created.
    fn interface_main_window(&self) -> Option<&QWindow>;

    /// Returns the `QQuickWindow` if separate from or backed by `interface_main_window`.
    fn quick_window(&self) -> Option<&QQuickWindow> {
        self.interface_main_window()
            .and_then(QWindow::as_quick_window)
    }

    /// Returns the currently focused `QQuickItem`, if any.
    fn active_focus_item(&self) -> Option<&QQuickItem>;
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
pub struct CompositorFlags(u32);

impl CompositorFlags {
    pub const fn empty() -> Self {
        Self(0)
    }

    pub const fn from_bits_truncate(bits: u32) -> Self {
        let mask = (CompositorFlag::CanShowPip as u32)
            | (CompositorFlag::HasAcrylic as u32)
            | (CompositorFlag::HasExtendedFrame as u32);
        Self(bits & mask)
    }

    pub const fn from_flag(flag: CompositorFlag) -> Self {
        Self(flag as u32)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub const fn contains(self, flag: CompositorFlag) -> bool {
        (self.0 & (flag as u32)) != 0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl From<CompositorFlag> for CompositorFlags {
    fn from(flag: CompositorFlag) -> Self {
        Self::from_flag(flag)
    }
}

impl BitOr for CompositorFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOr<CompositorFlag> for CompositorFlags {
    type Output = Self;

    fn bitor(self, rhs: CompositorFlag) -> Self::Output {
        Self(self.0 | (rhs as u32))
    }
}

impl BitOr<CompositorFlags> for CompositorFlag {
    type Output = CompositorFlags;

    fn bitor(self, rhs: CompositorFlags) -> Self::Output {
        CompositorFlags((self as u32) | rhs.0)
    }
}

impl BitOr for CompositorFlag {
    type Output = CompositorFlags;

    fn bitor(self, rhs: Self) -> Self::Output {
        CompositorFlags((self as u32) | (rhs as u32))
    }
}

impl BitOrAssign for CompositorFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitOrAssign<CompositorFlag> for CompositorFlags {
    fn bitor_assign(&mut self, rhs: CompositorFlag) {
        self.0 |= rhs as u32;
    }
}

impl BitAnd for CompositorFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAnd<CompositorFlag> for CompositorFlags {
    type Output = Self;

    fn bitand(self, rhs: CompositorFlag) -> Self::Output {
        Self(self.0 & (rhs as u32))
    }
}

impl BitAndAssign for CompositorFlags {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

impl BitXor for CompositorFlags {
    type Output = Self;

    fn bitxor(self, rhs: Self) -> Self::Output {
        Self(self.0 ^ rhs.0)
    }
}

impl BitXorAssign for CompositorFlags {
    fn bitxor_assign(&mut self, rhs: Self) {
        self.0 ^= rhs.0;
    }
}

impl Not for CompositorFlags {
    type Output = Self;

    fn not(self) -> Self::Output {
        Self::from_bits_truncate(!self.0)
    }
}

/// Abstract QML UI surface (`CompositorVideo::QmlUISurface`).
pub trait QmlUiSurface {
    fn engine(&self) -> Option<&QmlEngine>;
    fn set_content(&mut self, item: QQuickItem);
    fn active_focus_item(&self) -> Option<&QQuickItem>;
}

/// Virtual surface/window hooks implemented by concrete `CompositorVideo` backends.
pub trait CompositorVideoBackend {
    fn window_enable(&mut self, cfg: &VlcWindowCfg) -> VlcResult<()>;
    fn window_disable(&mut self);

    fn can_do_threaded_surface_updates(&self) -> bool {
        false
    }

    fn supports_fractional_positioning(&self) -> bool {
        false
    }

    fn can_do_combined_surface_updates(&self) -> bool {
        false
    }

    fn commit_surface(&mut self) {}
    fn on_surface_position_changed(&mut self, _position: PointF) {}
    fn on_surface_size_changed(&mut self, _size: SizeF) {}
    fn on_surface_scale_changed(&mut self, _scale: QReal) {}
}

/// Base state and shared video-embedding compositor logic (`vlc::CompositorVideo`).
#[derive(Debug, Clone, Default)]
pub struct CompositorVideo {
    pub intf: QtIntf,
    pub wnd: Option<VlcWindow>,
    pub main_ctx: Option<MainCtx>,
    pub main_window: Option<QWindow>,
    pub video_window_handler: Option<VideoWindowHandler>,
    pub interface_window_handler: Option<InterfaceWindowHandler>,
    pub ui: Option<MainUi>,
    pub video_surface_provider: Option<VideoSurfaceProvider>,
    pub taskbar_widget: Option<WinTaskbarWidget>,
    pub window_effects_module: Option<WindowEffectsModule>,
    pub failed_to_load_window_effects_module: bool,
    pub blur_connections_active: bool,
    pub last_surface_size: Option<SizeF>,
    pub last_surface_position: Option<PointF>,
    pub last_surface_scale: Option<QReal>,
    pub last_commit_tick: VlcTick,
    pub commit_count: u64,
}

impl CompositorVideo {
    /// Creates a new `CompositorVideo` bound to `intf` (`CompositorVideo::CompositorVideo`).
    pub fn new(intf: QtIntf) -> Self {
        Self {
            intf,
            last_commit_tick: VLC_TICK_INVALID,
            ..Self::default()
        }
    }

    /// Sets up common `VlcWindow` state and connects surface-property tracking (`commonSetupVoutWindow`).
    pub fn common_setup_vout_window(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> VlcResult<()> {
        if self.wnd.is_some() {
            return Err(VlcError::Generic(String::from(
                "CompositorVideo supports only a single active vout window",
            )));
        }

        wnd.info.has_double_click = true;
        wnd.has_compositor_ops = true;
        wnd.destroy_cb = destroy_cb;

        if let Some(provider) = self.video_surface_provider.as_mut() {
            provider.connected = true;
        }

        self.wnd = Some(wnd.clone());
        Ok(())
    }

    /// Enables the embedded video surface for the active window (`commonWindowEnable`).
    pub fn common_window_enable(&mut self) -> VlcResult<()> {
        let wnd = self
            .wnd
            .as_ref()
            .ok_or_else(|| VlcError::NoObj)?;
        let provider = self
            .video_surface_provider
            .as_mut()
            .ok_or_else(|| VlcError::NoObj)?;
        provider.enable(wnd);
        provider.set_video_embed(true);
        Ok(())
    }

    /// Disables the embedded video surface and window handler (`commonWindowDisable`).
    pub fn common_window_disable(&mut self) {
        if let Some(provider) = self.video_surface_provider.as_mut() {
            provider.set_video_embed(false);
            provider.disable();
        }
        if let Some(handler) = self.video_window_handler.as_mut() {
            handler.disable();
        }
    }

    /// Detaches the active `VlcWindow` during `windowDestroy`.
    pub fn window_destroy(&mut self) {
        if let Some(provider) = self.video_surface_provider.as_mut() {
            provider.connected = false;
        }
        if let Some(mut wnd) = self.wnd.take() {
            if let Some(cb) = wnd.destroy_cb.take() {
                cb(&mut wnd);
            }
        }
    }

    /// Requests a video resize through `VideoWindowHandler` (`windowResize`).
    pub fn window_resize(&mut self, width: u32, height: u32) {
        if let Some(handler) = self.video_window_handler.as_mut() {
            handler.request_resize_video(width, height);
        }
    }

    /// Requests a window state change (`windowSetState`).
    pub fn window_set_state(&mut self, state: u32) -> VlcResult<()> {
        let parsed = VlcWindowState::try_from(state)?;
        if let Some(handler) = self.video_window_handler.as_mut() {
            handler.request_video_state(parsed);
        }
        Ok(())
    }

    /// Leaves fullscreen mode (`windowUnsetFullscreen`).
    pub fn window_unset_fullscreen(&mut self) {
        if let Some(handler) = self.video_window_handler.as_mut() {
            handler.request_video_windowed();
        }
    }

    /// Enters fullscreen mode on optional output `id` (`windowSetFullscreen`).
    pub fn window_set_fullscreen(&mut self, id: Option<&str>) {
        if let Some(handler) = self.video_window_handler.as_mut() {
            handler.request_video_fullscreen(id);
        }
    }

    /// Enables or disables backdrop blur behind `window` (`setBlurBehind`).
    pub fn set_blur_behind(&mut self, window: &QWindow, enable: bool) -> bool {
        if enable && !self.intf.backdrop_blur_enabled {
            return false;
        }
        if self.failed_to_load_window_effects_module {
            return false;
        }

        let extended_frame = {
            let effects = self
                .window_effects_module
                .get_or_insert_with(WindowEffectsModule::default);
            if !effects.module_loaded {
                self.failed_to_load_window_effects_module = true;
                self.window_effects_module = None;
                return false;
            }
            if !effects.is_blur_behind_available() {
                return false;
            }

            let Some(main_ctx) = self.main_ctx.as_mut() else {
                return false;
            };
            main_ctx.set_has_acrylic_surface(enable);
            main_ctx.window_support_extended_frame()
        };

        if extended_frame {
            self.blur_connections_active = enable;
            self.main_window = Some(window.clone());
            self.adjust_blur_behind();
        } else if let Some(effects) = self.window_effects_module.as_mut() {
            effects.set_blur_behind(enable, None);
        }
        true
    }

    /// Recomputes the extended-frame blur region (`adjustBlurBehind`).
    pub fn adjust_blur_behind(&mut self) {
        let (Some(main_ctx), Some(effects), Some(window)) = (
            self.main_ctx.as_ref(),
            self.window_effects_module.as_mut(),
            self.main_window.as_ref(),
        ) else {
            return;
        };

        if !effects.is_blur_behind_available() {
            return;
        }

        let blur_behind = main_ctx.has_acrylic_surface();
        if blur_behind
            && main_ctx.window_support_extended_frame()
            && main_ctx.use_client_side_decoration()
        {
            let has_mask = window.mask.is_some_and(|m| !m.is_empty());
            let blur_region = if !has_mask {
                let margin = main_ctx.window_extended_margin();
                let w = window.width.saturating_sub(margin.saturating_mul(2));
                let h = window.height.saturating_sub(margin.saturating_mul(2));
                Some(RegionRect::new(margin, margin, w, h))
            } else {
                None
            };
            effects.set_blur_behind(true, blur_region);
        } else {
            effects.set_blur_behind(blur_behind, None);
        }
    }

    /// Shared GUI initialization logic (`commonGUICreateImpl`).
    fn common_gui_create_impl(
        &mut self,
        window: &QWindow,
        flags: CompositorFlags,
        threaded_updates: bool,
    ) -> bool {
        let Some(quick_window) = window.as_quick_window() else {
            return false;
        };
        if !quick_window.has_handle {
            return false;
        }

        let mut provider = VideoSurfaceProvider::new(threaded_updates);
        provider.connected = false;
        self.video_surface_provider = Some(provider);
        self.main_window = Some(window.clone());

        let has_depth_or_sw = quick_window.depth_buffer_size > 0
            || quick_window.graphics_api == GraphicsApi::Software;

        if let Some(main_ctx) = self.main_ctx.as_mut() {
            main_ctx.set_video_surface_provider(true);
            if has_depth_or_sw
                && flags.contains(CompositorFlag::CanShowPip)
                && self.intf.pip_mode_enabled
            {
                main_ctx.set_can_show_video_pip(true);
            }
            main_ctx.set_window_support_extended_frame(
                flags.contains(CompositorFlag::HasExtendedFrame),
            );
        } else {
            return false;
        }

        if has_depth_or_sw && flags.contains(CompositorFlag::HasAcrylic) {
            let _ = self.set_blur_behind(window, true);
        }

        let mut vwh = VideoWindowHandler::new();
        vwh.set_window(true);
        self.video_window_handler = Some(vwh);
        self.interface_window_handler = Some(InterfaceWindowHandler { attached: true });
        #[cfg(target_os = "windows")]
        {
            self.taskbar_widget = Some(WinTaskbarWidget {
                native_filter_installed: true,
            });
        }
        self.ui = Some(MainUi::default());
        true
    }

    /// Sets up QML composition on a `QmlUiSurface` (`commonGUICreate` overload 1).
    pub fn common_gui_create_surface<S: QmlUiSurface>(
        &mut self,
        window: &QWindow,
        qml_surface: &mut S,
        flags: CompositorFlags,
        threaded_updates: bool,
    ) -> bool {
        if !self.common_gui_create_impl(window, flags, threaded_updates) {
            return false;
        }
        let Some(engine) = qml_surface.engine() else {
            return false;
        };
        let Some(ui) = self.ui.as_mut() else {
            return false;
        };
        if !ui.setup(engine) {
            return false;
        }
        let Some(root_item) = ui.create_root_item() else {
            return false;
        };
        qml_surface.set_content(root_item);
        true
    }

    /// Sets up QML composition on a `QQuickView` (`commonGUICreate` overload 2).
    pub fn common_gui_create_view(
        &mut self,
        window: &QWindow,
        qml_view: &mut QQuickView,
        flags: CompositorFlags,
        threaded_updates: bool,
    ) -> bool {
        if !self.common_gui_create_impl(window, flags, threaded_updates) {
            return false;
        }
        let Some(ui) = self.ui.as_mut() else {
            return false;
        };
        if !ui.setup(qml_view.engine()) {
            return false;
        }
        let Some(root_item) = ui.create_root_item() else {
            return false;
        };
        qml_view.set_content(root_item);
        true
    }

    /// Releases GUI resources allocated by `common_gui_create_*` (`commonGUIDestroy`).
    pub fn common_gui_destroy(&mut self) {
        self.ui = None;
        self.taskbar_widget = None;
        self.interface_window_handler = None;
        self.main_ctx = None;
    }

    /// Releases interface resources allocated by `common_gui_create_*` (`commonIntfDestroy`).
    pub fn common_intf_destroy(&mut self, unload_gui_fn: impl FnOnce(&mut Self)) {
        self.video_window_handler = None;
        self.video_surface_provider = None;
        unload_gui_fn(self);
    }

    /// Dispatches combined or individual surface property updates (`onSurfacePropertiesChanged`).
    pub fn on_surface_properties_changed<B: CompositorVideoBackend>(
        &mut self,
        backend: &mut B,
        size: Option<SizeF>,
        position: Option<PointF>,
        scale: Option<QReal>,
    ) {
        if let Some(sz) = size {
            self.last_surface_size = Some(sz);
            backend.on_surface_size_changed(sz);
        }
        if let Some(pos) = position {
            self.last_surface_position = Some(pos);
            backend.on_surface_position_changed(pos);
        }
        if let Some(sc) = scale {
            self.last_surface_scale = Some(sc);
            backend.on_surface_scale_changed(sc);
        }

        if backend.can_do_combined_surface_updates() {
            backend.commit_surface();
            self.commit_count = self.commit_count.saturating_add(1);
        }
    }
}

/// Ordered candidate entry used by `CompositorFactory` (matching `compositorList` in `compositor.cpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CompositorDescriptor {
    pub name: &'static str,
    pub compositor_type: CompositorType,
}

/// Ordered compositor fallback list matching upstream declaration order.
pub const DEFAULT_COMPOSITOR_LIST: &[CompositorDescriptor] = &[
    CompositorDescriptor {
        name: "dcomp",
        compositor_type: CompositorType::DirectCompositionCompositor,
    },
    CompositorDescriptor {
        name: "platform",
        compositor_type: CompositorType::PlatformCompositor,
    },
    CompositorDescriptor {
        name: "win7",
        compositor_type: CompositorType::Win7Compositor,
    },
    CompositorDescriptor {
        name: "wayland",
        compositor_type: CompositorType::WaylandCompositor,
    },
    CompositorDescriptor {
        name: "x11",
        compositor_type: CompositorType::X11Compositor,
    },
    CompositorDescriptor {
        name: "dummy",
        compositor_type: CompositorType::DummyCompositor,
    },
];

/// Instantiates a `Compositor` in `"auto"` fallback order or by explicit name (`vlc::CompositorFactory`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CompositorFactory {
    intf: QtIntf,
    compositor_name: String,
    compositor_index: usize,
}

impl CompositorFactory {
    /// Creates a new factory targeting `compositor` (defaults to `"auto"` when `None`).
    pub fn new(intf: QtIntf, compositor: Option<&str>) -> Self {
        Self {
            intf,
            compositor_name: compositor.unwrap_or("auto").to_owned(),
            compositor_index: 0,
        }
    }

    pub fn compositor_name(&self) -> &str {
        &self.compositor_name
    }

    pub fn compositor_index(&self) -> usize {
        self.compositor_index
    }

    pub fn intf(&self) -> &QtIntf {
        &self.intf
    }

    /// Attempts to instantiate and `init()` the next matching compositor from `DEFAULT_COMPOSITOR_LIST`.
    ///
    /// Preserves upstream cursor advancement: if `init()` returns `true`, `compositor_index`
    /// advances past the chosen candidate so a subsequent retry moves on to the next backend.
    pub fn create_compositor<F>(&mut self, mut instantiate: F) -> Option<Box<dyn Compositor>>
    where
        F: FnMut(CompositorType, &QtIntf) -> Option<Box<dyn Compositor>>,
    {
        self.create_compositor_from_list(DEFAULT_COMPOSITOR_LIST, &mut instantiate)
    }

    /// Same as [`Self::create_compositor`] using a custom ordered descriptor slice.
    pub fn create_compositor_from_list<F>(
        &mut self,
        list: &[CompositorDescriptor],
        mut instantiate: F,
    ) -> Option<Box<dyn Compositor>>
    where
        F: FnMut(CompositorType, &QtIntf) -> Option<Box<dyn Compositor>>,
    {
        while self.compositor_index < list.len() {
            let desc = list[self.compositor_index];
            if self.compositor_name == "auto" || self.compositor_name == desc.name {
                if let Some(mut compositor) = instantiate(desc.compositor_type, &self.intf) {
                    if compositor.init() {
                        self.compositor_index += 1;
                        return Some(compositor);
                    }
                }
            }
            self.compositor_index += 1;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockCompositor {
        kind: CompositorType,
        init_ok: bool,
        window: Option<QWindow>,
    }

    impl Compositor for MockCompositor {
        fn init(&mut self) -> bool {
            self.init_ok
        }

        fn make_main_interface(
            &mut self,
            _intf: &mut MainCtx,
            _about_to_show_quick_window: Option<AboutToShowQuickWindowCb>,
        ) -> bool {
            true
        }

        fn destroy_main_interface(&mut self) {}

        fn unload_gui(&mut self) {}

        fn setup_vout_window(
            &mut self,
            _wnd: &mut VlcWindow,
            _destroy_cb: Option<VoutDestroyCb>,
        ) -> bool {
            true
        }

        fn compositor_type(&self) -> CompositorType {
            self.kind
        }

        fn interface_main_window(&self) -> Option<&QWindow> {
            self.window.as_ref()
        }

        fn active_focus_item(&self) -> Option<&QQuickItem> {
            None
        }
    }

    #[derive(Default)]
    struct MockBackend {
        combined: bool,
        size_events: Vec<SizeF>,
        pos_events: Vec<PointF>,
        scale_events: Vec<QReal>,
        commits: u32,
    }

    impl CompositorVideoBackend for MockBackend {
        fn window_enable(&mut self, _cfg: &VlcWindowCfg) -> VlcResult<()> {
            Ok(())
        }

        fn window_disable(&mut self) {}

        fn can_do_combined_surface_updates(&self) -> bool {
            self.combined
        }

        fn commit_surface(&mut self) {
            self.commits += 1;
        }

        fn on_surface_position_changed(&mut self, position: PointF) {
            self.pos_events.push(position);
        }

        fn on_surface_size_changed(&mut self, size: SizeF) {
            self.size_events.push(size);
        }

        fn on_surface_scale_changed(&mut self, scale: QReal) {
            self.scale_events.push(scale);
        }
    }

    #[test]
    fn compositor_flags_bitwise_ops_match_qflags() {
        let flags = CompositorFlag::CanShowPip | CompositorFlag::HasAcrylic;
        assert!(flags.contains(CompositorFlag::CanShowPip));
        assert!(flags.contains(CompositorFlag::HasAcrylic));
        assert!(!flags.contains(CompositorFlag::HasExtendedFrame));
        assert_eq!(flags.bits(), 3);

        let masked = flags & CompositorFlag::HasAcrylic;
        assert_eq!(masked, CompositorFlags::from(CompositorFlag::HasAcrylic));

        let inverted = !flags;
        assert!(!inverted.contains(CompositorFlag::CanShowPip));
        assert!(inverted.contains(CompositorFlag::HasExtendedFrame));
    }

    #[test]
    fn factory_auto_fallback_and_index_progression() {
        let mut factory = CompositorFactory::new(QtIntf::default(), None);
        assert_eq!(factory.compositor_name(), "auto");

        // Reject dcomp and platform, accept win7, then subsequent call falls back to dummy.
        let first = factory
            .create_compositor(|kind, _| {
                let init_ok = matches!(
                    kind,
                    CompositorType::Win7Compositor | CompositorType::DummyCompositor
                );
                Some(Box::new(MockCompositor {
                    kind,
                    init_ok,
                    window: None,
                }))
            })
            .expect("win7 should initialize");
        assert_eq!(first.compositor_type(), CompositorType::Win7Compositor);
        assert_eq!(factory.compositor_index(), 3);

        let second = factory
            .create_compositor(|kind, _| {
                let init_ok = kind == CompositorType::DummyCompositor;
                Some(Box::new(MockCompositor {
                    kind,
                    init_ok,
                    window: None,
                }))
            })
            .expect("dummy fallback should initialize");
        assert_eq!(second.compositor_type(), CompositorType::DummyCompositor);

        let exhausted = factory.create_compositor(|_, _| None);
        assert!(exhausted.is_none());
    }

    #[test]
    fn factory_explicit_name_filters_candidates() {
        let mut factory = CompositorFactory::new(QtIntf::default(), Some("x11"));
        let mut tried = Vec::new();
        let res = factory.create_compositor(|kind, _| {
            tried.push(kind);
            Some(Box::new(MockCompositor {
                kind,
                init_ok: true,
                window: None,
            }))
        });

        assert_eq!(tried, vec![CompositorType::X11Compositor]);
        assert_eq!(
            res.expect("x11 should match").compositor_type(),
            CompositorType::X11Compositor
        );
        assert_eq!(
            "wayland".parse::<CompositorType>().ok(),
            Some(CompositorType::WaylandCompositor)
        );
        assert!("invalid".parse::<CompositorType>().is_err());
    }

    #[test]
    fn surface_properties_dispatch_and_combined_commit() {
        let mut cv = CompositorVideo::new(QtIntf::default());
        let mut backend = MockBackend {
            combined: true,
            ..MockBackend::default()
        };

        cv.on_surface_properties_changed(
            &mut backend,
            Some(SizeF::new(1920.0, 1080.0)),
            Some(PointF::new(10.0, 20.0)),
            Some(1.5),
        );

        assert_eq!(backend.size_events, vec![SizeF::new(1920.0, 1080.0)]);
        assert_eq!(backend.pos_events, vec![PointF::new(10.0, 20.0)]);
        assert_eq!(backend.scale_events, vec![1.5]);
        assert_eq!(backend.commits, 1);
        assert_eq!(cv.commit_count, 1);

        backend.combined = false;
        cv.on_surface_properties_changed(&mut backend, None, Some(PointF::new(0.0, 0.0)), None);
        assert_eq!(backend.commits, 1);
        assert_eq!(cv.commit_count, 1);
    }

    #[test]
    fn common_gui_create_and_blur_region_calculation() {
        let intf = QtIntf {
            pip_mode_enabled: true,
            backdrop_blur_enabled: true,
            platform_name: String::from("windows"),
        };
        let mut cv = CompositorVideo::new(intf);
        cv.main_ctx = Some(MainCtx {
            use_client_side_decoration: true,
            window_extended_margin: 8,
            ..MainCtx::default()
        });
        cv.window_effects_module = Some(WindowEffectsModule {
            module_loaded: true,
            blur_behind_available: true,
            blur_enabled: false,
            blur_region: None,
        });

        let window = QWindow {
            width: 800,
            height: 600,
            active: true,
            mask: None,
            quick_window: Some(QQuickWindow {
                has_handle: true,
                depth_buffer_size: 24,
                graphics_api: GraphicsApi::Direct3D11,
                active_focus_item: None,
            }),
        };
        let mut view = QQuickView::default();
        let flags = CompositorFlag::CanShowPip
            | CompositorFlag::HasAcrylic
            | CompositorFlag::HasExtendedFrame;

        assert!(cv.common_gui_create_view(&window, &mut view, flags, true));
        let ctx = cv.main_ctx.as_ref().expect("main_ctx present");
        assert!(ctx.can_show_video_pip);
        assert!(ctx.window_support_extended_frame);
        assert!(ctx.has_acrylic_surface);
        assert!(ctx.video_surface_provider_attached);
        assert_eq!(
            cv.window_effects_module.as_ref().and_then(|m| m.blur_region),
            Some(RegionRect::new(8, 8, 784, 584))
        );

        cv.common_intf_destroy(|c| c.common_gui_destroy());
        assert!(cv.ui.is_none());
        assert!(cv.main_ctx.is_none());
    }
}
