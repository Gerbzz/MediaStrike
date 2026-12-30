//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor.cpp`
//! (with companion interface contracts from `compositor.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/maininterface/compositor.cpp` (~499 LOC)
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with upstream LGPL-2.1-or-later /
//!   GPL-2.0-or-later VideoLAN licensing).
//!
//! This module provides the Qt main-interface compositor abstraction, the
//! ordered `CompositorFactory` selection state machine, `CompositorVideo`
//! lifecycle/window-callback management, vout window operation dispatching,
//! and extended-frame backdrop blur adjustment logic.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::{BitAnd, BitOr, BitOrAssign};
use std::rc::Rc;

use crate::prelude::*;

/// Log severity emitted by compositor diagnostics (`msg_Err`, `msg_Dbg`, `qWarning`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Warning,
    Error,
}

/// Supported Qt compositor backend identifiers (`vlc::Compositor::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CompositorType {
    Dummy,
    Win7,
    DirectComposition,
    X11,
    Wayland,
    Platform,
}

impl CompositorType {
    /// Returns the canonical VLC compositor selection name used in `compositorList`.
    pub const fn as_name(self) -> &'static str {
        match self {
            Self::DirectComposition => "dcomp",
            Self::Platform => "platform",
            Self::Win7 => "win7",
            Self::Wayland => "wayland",
            Self::X11 => "x11",
            Self::Dummy => "dummy",
        }
    }
}

/// Capability flags passed to `CompositorVideo::common_gui_create_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CompositorFlags(u32);

impl CompositorFlags {
    pub const EMPTY: Self = Self(0);
    pub const CAN_SHOW_PIP: Self = Self(1 << 0);
    pub const HAS_ACRYLIC: Self = Self(1 << 1);
    pub const HAS_EXTENDED_FRAME: Self = Self(1 << 2);

    pub const fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }
}

impl BitOr for CompositorFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for CompositorFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for CompositorFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

/// Qt scene-graph graphics API (`QSGRendererInterface::GraphicsApi`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum GraphicsApi {
    #[default]
    Unknown,
    Software,
    OpenGl,
    Vulkan,
    Direct3D11,
    Direct3D12,
    Metal,
}

/// Rectangular 2D region mirroring `QRegion` for backdrop blur clipping.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Region {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Region {
    /// Constructs a region; matches `QRegion(x, y, w, h)` where non-positive
    /// dimensions produce an empty region.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        if width <= 0 || height <= 0 {
            Self {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            }
        } else {
            Self {
                x,
                y,
                width,
                height,
            }
        }
    }

    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }
}

/// Minimal abstraction over `QWindow` / `QQuickWindow` properties inspected by
/// `CompositorVideo` and `Compositor::quick_window`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Window {
    pub id: u64,
    pub width: i32,
    pub height: i32,
    pub active: bool,
    pub mask: Region,
    pub depth_buffer_size: i32,
    pub graphics_api: GraphicsApi,
    pub has_handle: bool,
    pub has_renderer_interface: bool,
    pub is_quick_window: bool,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            id: 1,
            width: 1280,
            height: 720,
            active: true,
            mask: Region::default(),
            depth_buffer_size: 24,
            graphics_api: GraphicsApi::OpenGl,
            has_handle: true,
            has_renderer_interface: true,
            is_quick_window: true,
        }
    }
}

/// Opaque handle representing a `QQmlEngine`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct QmlEngine {
    pub id: u64,
}

/// Opaque handle representing a `QQuickItem`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct QuickItem {
    pub id: u64,
}

/// Trait matching `CompositorVideo::QmlUISurface`.
pub trait QmlUISurface {
    fn engine(&self) -> QmlEngine;
    fn set_content(&mut self, item: QuickItem);
    fn active_focus_item(&self) -> Option<QuickItem>;
}

/// Minimal representation of `QQuickView` for `common_gui_create_view`.
#[derive(Debug, Clone, Default)]
pub struct QuickView {
    pub engine: QmlEngine,
    pub content: Option<QuickItem>,
    pub source_url: String,
}

impl QuickView {
    pub fn set_content(&mut self, url: &str, item: QuickItem) {
        self.source_url = url.to_string();
        self.content = Some(item);
    }
}

/// Window stacking/fullscreen state (`vlc_window_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(u32)]
pub enum VlcWindowState {
    #[default]
    Normal = 0,
    Above = 1,
    Below = 2,
}

impl From<u32> for VlcWindowState {
    fn from(value: u32) -> Self {
        match value {
            1 => Self::Above,
            2 => Self::Below,
            _ => Self::Normal,
        }
    }
}

/// Configuration passed to `windowEnable` (`vlc_window_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub width: u32,
    pub height: u32,
    pub is_fullscreen: bool,
    pub is_decorated: bool,
}

/// Window capability info (`vlc_window::info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowInfo {
    pub has_double_click: bool,
}

/// Callback invoked when a vout window is destroyed (`Compositor::VoutDestroyCb`).
pub type VoutDestroyCb = fn(&mut VlcWindow);

/// Interface context (`qt_intf_t`) holding Qt settings variables and log messages.
#[derive(Debug, Clone)]
pub struct QtIntf {
    pub vars: HashMap<String, VlcValue>,
    pub platform_name: String,
    pub is_windows: bool,
    pub logs: Vec<(LogLevel, String)>,
}

impl Default for QtIntf {
    fn default() -> Self {
        Self {
            vars: HashMap::new(),
            platform_name: if cfg!(target_os = "windows") {
                "windows".to_string()
            } else if cfg!(target_os = "macos") {
                "cocoa".to_string()
            } else {
                "xcb".to_string()
            },
            is_windows: cfg!(target_os = "windows"),
            logs: Vec::new(),
        }
    }
}

impl QtIntf {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_bool(&mut self, name: impl Into<String>, value: bool) {
        self.vars.insert(name.into(), VlcValue::Bool(value));
    }

    /// Mirrors `var_InheritBool(m_intf, name)`.
    pub fn var_inherit_bool(&self, name: &str) -> bool {
        matches!(self.vars.get(name), Some(VlcValue::Bool(true)))
    }

    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.logs.push((LogLevel::Error, msg.into()));
    }

    pub fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push((LogLevel::Debug, msg.into()));
    }

    pub fn msg_warn(&mut self, msg: impl Into<String>) {
        self.logs.push((LogLevel::Warning, msg.into()));
    }
}

/// Main Qt UI context (`MainCtx`).
#[derive(Debug, Clone, Default)]
pub struct MainCtx {
    pub video_surface_provider_attached: bool,
    pub can_show_video_pip: bool,
    pub window_support_extended_frame: bool,
    pub has_acrylic_surface: bool,
    pub use_client_side_decoration: bool,
    pub window_extended_margin: i32,
}

impl MainCtx {
    pub fn set_video_surface_provider_attached(&mut self, attached: bool) {
        self.video_surface_provider_attached = attached;
    }

    pub fn set_can_show_video_pip(&mut self, can_show: bool) {
        self.can_show_video_pip = can_show;
    }

    pub fn set_window_support_extended_frame(&mut self, supported: bool) {
        self.window_support_extended_frame = supported;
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
}

/// Video surface provider (`VideoSurfaceProvider`).
#[derive(Debug, Clone, Default)]
pub struct VideoSurfaceProvider {
    pub threaded_updates: bool,
    pub enabled_window_id: Option<u64>,
    pub video_embed: bool,
    pub surface_properties_connected: bool,
}

impl VideoSurfaceProvider {
    pub fn new(threaded_updates: bool) -> Self {
        Self {
            threaded_updates,
            enabled_window_id: None,
            video_embed: false,
            surface_properties_connected: false,
        }
    }

    pub fn enable(&mut self, wnd_id: u64) {
        self.enabled_window_id = Some(wnd_id);
    }

    pub fn disable(&mut self) {
        self.enabled_window_id = None;
    }

    pub fn set_video_embed(&mut self, embed: bool) {
        self.video_embed = embed;
    }
}

/// Video window handler (`VideoWindowHandler`).
#[derive(Debug, Clone, Default)]
pub struct VideoWindowHandler {
    pub window_id: Option<u64>,
    pub requested_size: Option<(u32, u32)>,
    pub requested_state: Option<VlcWindowState>,
    pub fullscreen_target: Option<Option<String>>,
    pub disabled_count: u32,
}

impl VideoWindowHandler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_window(&mut self, window_id: u64) {
        self.window_id = Some(window_id);
    }

    pub fn request_resize_video(&mut self, width: u32, height: u32) {
        self.requested_size = Some((width, height));
    }

    pub fn request_video_state(&mut self, state: VlcWindowState) {
        self.requested_state = Some(state);
    }

    pub fn request_video_windowed(&mut self) {
        self.fullscreen_target = Some(None);
    }

    pub fn request_video_full_screen(&mut self, id: Option<&str>) {
        self.fullscreen_target = Some(id.map(str::to_owned));
    }

    pub fn disable(&mut self) {
        self.disabled_count += 1;
    }
}

/// Interface window handler (`InterfaceWindowHandler` / `InterfaceWindowHandlerWin32`).
#[derive(Debug, Clone)]
pub struct InterfaceWindowHandler {
    pub is_win32: bool,
    pub window_id: u64,
}

/// Windows taskbar integration helper (`WinTaskbarWidget`).
#[derive(Debug, Clone)]
pub struct WinTaskbarWidget {
    pub window_id: u64,
    pub native_event_filter_installed: bool,
}

/// Main QML UI controller (`MainUI`).
#[derive(Debug, Clone, Default)]
pub struct MainUI {
    pub window_id: u64,
    pub engine: Option<QmlEngine>,
    pub root_item: Option<QuickItem>,
}

impl MainUI {
    pub fn new(window_id: u64) -> Self {
        Self {
            window_id,
            engine: None,
            root_item: None,
        }
    }

    pub fn setup(&mut self, engine: QmlEngine) -> bool {
        self.engine = Some(engine);
        true
    }

    pub fn create_root_item(&mut self) -> Option<QuickItem> {
        let item = QuickItem {
            id: self.window_id.max(1),
        };
        self.root_item = Some(item);
        Some(item)
    }
}

/// Window effect type (`WindowEffectsModule::Effect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum WindowEffect {
    BlurBehind,
}

/// Recorded blur operation applied by `WindowEffectsModule`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BlurCommand {
    pub window_id: u64,
    pub enable: bool,
    pub region: Option<Region>,
}

/// Abstraction over VLC's `WindowEffectsModule` (`"qtwindoweffects"`).
#[derive(Debug, Clone)]
pub struct WindowEffectsModule {
    pub module_loaded: bool,
    pub blur_behind_available: bool,
    pub allow_module_load: bool,
    pub applied_blurs: Vec<BlurCommand>,
}

impl Default for WindowEffectsModule {
    fn default() -> Self {
        Self {
            module_loaded: false,
            blur_behind_available: true,
            allow_module_load: true,
            applied_blurs: Vec::new(),
        }
    }
}

impl WindowEffectsModule {
    pub fn ensure_loaded(&mut self) -> bool {
        if self.module_loaded {
            return true;
        }
        if self.allow_module_load {
            self.module_loaded = true;
            true
        } else {
            false
        }
    }

    pub fn is_effect_available(&self, _window: &Window, effect: WindowEffect) -> bool {
        match effect {
            WindowEffect::BlurBehind => self.blur_behind_available,
        }
    }

    pub fn set_blur_behind(&mut self, window: &Window, enable: bool, region: Option<Region>) {
        self.applied_blurs.push(BlurCommand {
            window_id: window.id,
            enable,
            region,
        });
    }
}

/// Trait implemented by concrete video compositors to handle vout window callbacks
/// and surface updates (`CompositorVideo` virtual methods).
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
    fn on_surface_position_changed(&mut self, _x: f64, _y: f64) {}
    fn on_surface_size_changed(&mut self, _width: f64, _height: f64) {}
    fn on_surface_scale_changed(&mut self, _scale: f64) {}
    fn unload_gui(&mut self) {}
}

/// Per-window binding stored in `VlcWindow::sys` (`struct CompositorWindow`).
pub struct CompositorWindow {
    pub video: Option<Rc<RefCell<CompositorVideo>>>,
    pub backend: Option<Rc<RefCell<dyn CompositorVideoBackend>>>,
    pub destroy_cb: Option<VoutDestroyCb>,
}

/// Table of vout window operations wired by `common_setup_vout_window`
/// (`struct vlc_window_operations`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcWindowOperations {
    pub has_enable: bool,
    pub has_disable: bool,
    pub has_resize: bool,
    pub has_destroy: bool,
    pub has_set_state: bool,
    pub has_unset_fullscreen: bool,
    pub has_set_fullscreen: bool,
    pub has_set_title: bool,
}

impl VlcWindowOperations {
    pub const COMPOSITOR_DEFAULT: Self = Self {
        has_enable: true,
        has_disable: true,
        has_resize: true,
        has_destroy: true,
        has_set_state: true,
        has_unset_fullscreen: true,
        has_set_fullscreen: true,
        has_set_title: false,
    };
}

/// Pure-Rust representation of `vlc_window_t`.
pub struct VlcWindow {
    pub id: u64,
    pub info: VlcWindowInfo,
    pub ops: Option<VlcWindowOperations>,
    pub sys: Option<CompositorWindow>,
}

impl VlcWindow {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            info: VlcWindowInfo::default(),
            ops: None,
            sys: None,
        }
    }

    /// Dispatches `windowEnableCb(vlc_window_t*, const vlc_window_cfg_t*)`.
    pub fn enable(&mut self, cfg: &VlcWindowCfg) -> VlcResult<()> {
        let sys = self
            .sys
            .as_ref()
            .ok_or_else(|| VlcError::Generic("window sys not initialized".into()))?;
        let backend = sys
            .backend
            .as_ref()
            .ok_or_else(|| VlcError::Generic("compositor backend detached".into()))?;
        backend.borrow_mut().window_enable(cfg)
    }

    /// Dispatches `windowDisableCb(vlc_window_t*)`.
    pub fn disable(&mut self) -> VlcResult<()> {
        let sys = self
            .sys
            .as_ref()
            .ok_or_else(|| VlcError::Generic("window sys not initialized".into()))?;
        let backend = sys
            .backend
            .as_ref()
            .ok_or_else(|| VlcError::Generic("compositor backend detached".into()))?;
        backend.borrow_mut().window_disable();
        Ok(())
    }

    /// Dispatches `windowResizeCb(vlc_window_t*, unsigned width, unsigned height)`.
    pub fn resize(&mut self, width: u32, height: u32) -> VlcResult<()> {
        let sys = self
            .sys
            .as_ref()
            .ok_or_else(|| VlcError::Generic("window sys not initialized".into()))?;
        let video = sys
            .video
            .as_ref()
            .ok_or_else(|| VlcError::Generic("compositor video detached".into()))?;
        video.borrow_mut().window_resize(width, height);
        Ok(())
    }

    /// Dispatches `windowSetStateCb(vlc_window_t*, unsigned state)`.
    pub fn set_state(&mut self, state: u32) -> VlcResult<()> {
        let sys = self
            .sys
            .as_ref()
            .ok_or_else(|| VlcError::Generic("window sys not initialized".into()))?;
        let video = sys
            .video
            .as_ref()
            .ok_or_else(|| VlcError::Generic("compositor video detached".into()))?;
        video
            .borrow_mut()
            .window_set_state(VlcWindowState::from(state));
        Ok(())
    }

    /// Dispatches `windowUnsetFullscreenCb(vlc_window_t*)`.
    pub fn unset_fullscreen(&mut self) -> VlcResult<()> {
        let sys = self
            .sys
            .as_ref()
            .ok_or_else(|| VlcError::Generic("window sys not initialized".into()))?;
        let video = sys
            .video
            .as_ref()
            .ok_or_else(|| VlcError::Generic("compositor video detached".into()))?;
        video.borrow_mut().window_unset_fullscreen();
        Ok(())
    }

    /// Dispatches `windowSetFullscreenCb(vlc_window_t*, const char *id)`.
    pub fn set_fullscreen(&mut self, id: Option<&str>) -> VlcResult<()> {
        let sys = self
            .sys
            .as_ref()
            .ok_or_else(|| VlcError::Generic("window sys not initialized".into()))?;
        let video = sys
            .video
            .as_ref()
            .ok_or_else(|| VlcError::Generic("compositor video detached".into()))?;
        video.borrow_mut().window_set_fullscreen(id);
        Ok(())
    }

    /// Dispatches `windowDestroyCb(struct vlc_window *p_wnd)`.
    pub fn destroy(&mut self) {
        if let Some(mut sys) = self.sys.take() {
            if let Some(video) = sys.video.take() {
                video.borrow_mut().window_destroy();
            }
            sys.backend = None;
            if let Some(cb) = sys.destroy_cb {
                cb(self);
            }
        }
        self.ops = None;
    }
}

/// Core `vlc::Compositor` trait.
pub trait Compositor {
    fn init(&mut self) -> bool;
    fn make_main_interface(&mut self, main_ctx: MainCtx) -> bool;
    fn destroy_main_interface(&mut self);
    fn unload_gui(&mut self);
    fn setup_vout_window(&mut self, wnd: &mut VlcWindow, destroy_cb: Option<VoutDestroyCb>)
        -> bool;
    fn compositor_type(&self) -> CompositorType;
    fn interface_main_window(&self) -> Option<&Window>;

    /// Mirrors `QQuickWindow *Compositor::quickWindow() const`:
    /// returns the interface main window if it is a `QQuickWindow`.
    fn quick_window(&self) -> Option<&Window> {
        self.interface_main_window()
            .filter(|w| w.is_quick_window)
    }

    fn active_focus_item(&self) -> Option<QuickItem>;
}

/// Shared base implementation for video-embedding compositors (`vlc::CompositorVideo`).
pub struct CompositorVideo {
    pub intf: QtIntf,
    pub bound_wnd_id: Option<u64>,
    pub main_ctx: Option<MainCtx>,
    pub video_window_handler: Option<VideoWindowHandler>,
    pub interface_window_handler: Option<InterfaceWindowHandler>,
    pub ui: Option<MainUI>,
    pub video_surface_provider: Option<VideoSurfaceProvider>,
    pub taskbar_widget: Option<WinTaskbarWidget>,
    pub window_effects_module: Option<WindowEffectsModule>,
    pub failed_to_load_window_effects_module: bool,
    pub pending_wayland_blur_on_activate: bool,
    pub blur_signals_connected: bool,
    pub allow_effects_module_alloc: bool,
    pub allow_effects_module_load: bool,
    pub effects_blur_available: bool,
}

impl CompositorVideo {
    pub fn new(intf: QtIntf) -> Self {
        Self {
            intf,
            bound_wnd_id: None,
            main_ctx: None,
            video_window_handler: None,
            interface_window_handler: None,
            ui: None,
            video_surface_provider: None,
            taskbar_widget: None,
            window_effects_module: None,
            failed_to_load_window_effects_module: false,
            pending_wayland_blur_on_activate: false,
            blur_signals_connected: false,
            allow_effects_module_alloc: true,
            allow_effects_module_load: true,
            effects_blur_available: true,
        }
    }

    /// Binds a `VlcWindow` to this compositor (`commonSetupVoutWindow`).
    /// Only a single active vout window is supported at a time.
    pub fn common_setup_vout_window(
        self_rc: &Rc<RefCell<Self>>,
        backend: Rc<RefCell<dyn CompositorVideoBackend>>,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> VlcResult<()> {
        {
            let mut this = self_rc.borrow_mut();
            if this.bound_wnd_id.is_some() {
                return Err(VlcError::Generic(
                    "compositor already owns an active vout window".into(),
                ));
            }
            this.bound_wnd_id = Some(wnd.id);
            if let Some(provider) = this.video_surface_provider.as_mut() {
                provider.surface_properties_connected = true;
            }
        }

        wnd.sys = Some(CompositorWindow {
            video: Some(Rc::clone(self_rc)),
            backend: Some(backend),
            destroy_cb,
        });
        wnd.ops = Some(VlcWindowOperations::COMPOSITOR_DEFAULT);
        wnd.info.has_double_click = true;
        Ok(())
    }

    /// Mirrors `CompositorVideo::windowDestroy()`.
    pub fn window_destroy(&mut self) {
        if let Some(provider) = self.video_surface_provider.as_mut() {
            provider.surface_properties_connected = false;
        }
        self.bound_wnd_id = None;
    }

    /// Mirrors `CompositorVideo::windowResize(unsigned width, unsigned height)`.
    pub fn window_resize(&mut self, width: u32, height: u32) {
        if let Some(handler) = self.video_window_handler.as_mut() {
            handler.request_resize_video(width, height);
        }
    }

    /// Mirrors `CompositorVideo::windowSetState(unsigned state)`.
    pub fn window_set_state(&mut self, state: VlcWindowState) {
        if let Some(handler) = self.video_window_handler.as_mut() {
            handler.request_video_state(state);
        }
    }

    /// Mirrors `CompositorVideo::windowUnsetFullscreen()`.
    pub fn window_unset_fullscreen(&mut self) {
        if let Some(handler) = self.video_window_handler.as_mut() {
            handler.request_video_windowed();
        }
    }

    /// Mirrors `CompositorVideo::windowSetFullscreen(const char *id)`.
    pub fn window_set_fullscreen(&mut self, id: Option<&str>) {
        if let Some(handler) = self.video_window_handler.as_mut() {
            handler.request_video_full_screen(id);
        }
    }

    /// Mirrors `CompositorVideo::commonWindowEnable()`.
    pub fn common_window_enable(&mut self) {
        if let (Some(wnd_id), Some(provider)) =
            (self.bound_wnd_id, self.video_surface_provider.as_mut())
        {
            provider.enable(wnd_id);
            provider.set_video_embed(true);
        }
    }

    /// Mirrors `CompositorVideo::commonWindowDisable()`.
    pub fn common_window_disable(&mut self) {
        if let Some(provider) = self.video_surface_provider.as_mut() {
            provider.set_video_embed(false);
            provider.disable();
        }
        if let Some(handler) = self.video_window_handler.as_mut() {
            handler.disable();
        }
    }

    /// Mirrors `CompositorVideo::commonGUICreateImpl`.
    fn common_gui_create_impl(
        &mut self,
        window: &Window,
        quick_window: Option<&Window>,
        flags: CompositorFlags,
        can_do_threaded_surface_updates: bool,
    ) -> VlcResult<()> {
        if self.main_ctx.is_none() {
            return Err(VlcError::InvalidArg("m_mainCtx must be initialized".into()));
        }
        let qw = quick_window
            .ok_or_else(|| VlcError::InvalidArg("quickWindow() returned None".into()))?;
        if !qw.has_handle || !qw.has_renderer_interface {
            return Err(VlcError::Generic(
                "quickWindow must have a platform handle and renderer interface".into(),
            ));
        }

        let mut provider = VideoSurfaceProvider::new(can_do_threaded_surface_updates);
        provider.surface_properties_connected = false;
        self.video_surface_provider = Some(provider);
        if let Some(ctx) = self.main_ctx.as_mut() {
            ctx.set_video_surface_provider_attached(true);
        }

        let has_depth_buffer_or_software_mode =
            (qw.depth_buffer_size > 0) || (qw.graphics_api == GraphicsApi::Software);
        if !has_depth_buffer_or_software_mode {
            self.intf.msg_warn(
                "interface window has no depth buffer, pip player and backdrop blur will not be functional!",
            );
        }

        if has_depth_buffer_or_software_mode
            && flags.contains(CompositorFlags::CAN_SHOW_PIP)
            && self.intf.var_inherit_bool("qt-pip-mode")
        {
            if let Some(ctx) = self.main_ctx.as_mut() {
                ctx.set_can_show_video_pip(true);
            }
        }

        if let Some(ctx) = self.main_ctx.as_mut() {
            ctx.set_window_support_extended_frame(
                flags.contains(CompositorFlags::HAS_EXTENDED_FRAME),
            );
        }

        if has_depth_buffer_or_software_mode && flags.contains(CompositorFlags::HAS_ACRYLIC) {
            if !self.intf.is_windows
                && self.intf.platform_name.starts_with("wayland")
                && !window.active
            {
                self.pending_wayland_blur_on_activate = true;
            } else {
                self.set_blur_behind(window, true);
            }
        }

        let mut vwh = VideoWindowHandler::new();
        vwh.set_window(window.id);
        self.video_window_handler = Some(vwh);

        self.interface_window_handler = Some(InterfaceWindowHandler {
            is_win32: self.intf.is_windows,
            window_id: window.id,
        });

        if self.intf.is_windows {
            self.taskbar_widget = Some(WinTaskbarWidget {
                window_id: window.id,
                native_event_filter_installed: true,
            });
        }

        self.ui = Some(MainUI::new(window.id));
        Ok(())
    }

    /// Completes deferred Wayland blur-behind activation once the window becomes active.
    pub fn on_window_active_changed(&mut self, window: &Window) {
        if self.pending_wayland_blur_on_activate && window.active {
            self.pending_wayland_blur_on_activate = false;
            self.set_blur_behind(window, true);
        }
    }

    /// Mirrors `CompositorVideo::adjustBlurBehind()`.
    pub fn adjust_blur_behind(&mut self, window: &Window) {
        let (Some(ctx), Some(module)) = (
            self.main_ctx.as_ref(),
            self.window_effects_module.as_mut(),
        ) else {
            return;
        };

        if !module.is_effect_available(window, WindowEffect::BlurBehind) {
            return;
        }

        let blur_behind = ctx.has_acrylic_surface();
        if blur_behind && ctx.window_support_extended_frame() && ctx.use_client_side_decoration() {
            let blur_region = if window.mask.is_empty() {
                let margin = ctx.window_extended_margin();
                let w = window.width.saturating_sub(2 * margin);
                let h = window.height.saturating_sub(2 * margin);
                Region::new(margin, margin, w, h)
            } else {
                Region::default()
            };
            module.set_blur_behind(window, true, Some(blur_region));
        } else {
            module.set_blur_behind(window, blur_behind, None);
        }
    }

    /// Mirrors `CompositorVideo::commonGUICreate(QWindow*, QmlUISurface*, Flags)`.
    pub fn common_gui_create_surface(
        &mut self,
        window: &Window,
        quick_window: Option<&Window>,
        qml_surface: &mut dyn QmlUISurface,
        flags: CompositorFlags,
        can_do_threaded_surface_updates: bool,
    ) -> bool {
        if self
            .common_gui_create_impl(
                window,
                quick_window,
                flags,
                can_do_threaded_surface_updates,
            )
            .is_err()
        {
            return false;
        }
        let Some(ui) = self.ui.as_mut() else {
            return false;
        };
        if !ui.setup(qml_surface.engine()) {
            return false;
        }
        let Some(root_item) = ui.create_root_item() else {
            return false;
        };
        qml_surface.set_content(root_item);
        true
    }

    /// Mirrors `CompositorVideo::commonGUICreate(QWindow*, QQuickView*, Flags)`.
    pub fn common_gui_create_view(
        &mut self,
        window: &Window,
        quick_window: Option<&Window>,
        qml_view: &mut QuickView,
        flags: CompositorFlags,
        can_do_threaded_surface_updates: bool,
    ) -> bool {
        if self
            .common_gui_create_impl(
                window,
                quick_window,
                flags,
                can_do_threaded_surface_updates,
            )
            .is_err()
        {
            return false;
        }
        let Some(ui) = self.ui.as_mut() else {
            return false;
        };
        if !ui.setup(qml_view.engine) {
            return false;
        }
        let Some(root_item) = ui.create_root_item() else {
            return false;
        };
        qml_view.set_content("", root_item);
        true
    }

    /// Mirrors `CompositorVideo::commonGUIDestroy()`.
    pub fn common_gui_destroy(&mut self) {
        self.ui = None;
        if let Some(mut widget) = self.taskbar_widget.take() {
            widget.native_event_filter_installed = false;
        }
        self.interface_window_handler = None;
        self.main_ctx = None;
        self.blur_signals_connected = false;
    }

    /// Mirrors `CompositorVideo::commonIntfDestroy()`.
    pub fn common_intf_destroy(&mut self, backend: &mut dyn CompositorVideoBackend) {
        self.video_window_handler = None;
        self.video_surface_provider = None;
        backend.unload_gui();
    }

    /// Mirrors `CompositorVideo::setBlurBehind(QWindow *window, bool enable)`.
    pub fn set_blur_behind(&mut self, window: &Window, enable: bool) -> bool {
        if enable && !self.intf.var_inherit_bool("qt-backdrop-blur") {
            return false;
        }

        if self.failed_to_load_window_effects_module {
            return false;
        }

        if self.window_effects_module.is_none() {
            if !self.allow_effects_module_alloc {
                // Do not set failed_to_load_window_effects_module here, matching upstream.
                return false;
            }
            self.window_effects_module = Some(WindowEffectsModule {
                allow_module_load: self.allow_effects_module_load,
                blur_behind_available: self.effects_blur_available,
                ..WindowEffectsModule::default()
            });
        }

        let loaded = self
            .window_effects_module
            .as_mut()
            .is_some_and(WindowEffectsModule::ensure_loaded);
        if !loaded {
            self.intf.msg_dbg(
                "A module providing window effects capability could not be instantiated. \
                 Native background blur effect will not be available. \
                 The application may compensate this with a simulated effect on certain platform(s).",
            );
            self.failed_to_load_window_effects_module = true;
            self.window_effects_module = None;
            return false;
        }

        let effect_ok = self
            .window_effects_module
            .as_ref()
            .is_some_and(|m| m.is_effect_available(window, WindowEffect::BlurBehind));
        if !effect_ok {
            return false;
        }

        let extended_frame = if let Some(ctx) = self.main_ctx.as_mut() {
            ctx.set_has_acrylic_surface(enable);
            ctx.window_support_extended_frame()
        } else {
            return false;
        };

        if extended_frame {
            self.blur_signals_connected = enable;
            self.adjust_blur_behind(window);
        } else if let Some(module) = self.window_effects_module.as_mut() {
            module.set_blur_behind(window, enable, None);
        }

        true
    }

    /// Mirrors `CompositorVideo::onSurfacePropertiesChanged(...)` from `compositor.hpp`.
    pub fn on_surface_properties_changed(
        backend: &mut dyn CompositorVideoBackend,
        size: Option<(f64, f64)>,
        position: Option<(f64, f64)>,
        scale: Option<f64>,
    ) {
        if let Some((w, h)) = size {
            backend.on_surface_size_changed(w, h);
        }
        if let Some((x, y)) = position {
            backend.on_surface_position_changed(x, y);
        }
        if let Some(s) = scale {
            backend.on_surface_scale_changed(s);
        }
        if backend.can_do_combined_surface_updates() {
            backend.commit_surface();
        }
    }
}

/// Entry in the compositor factory registry (`compositorList`).
#[derive(Copy, Clone)]
pub struct CompositorEntry {
    pub name: &'static str,
    pub instantiate: fn(&QtIntf) -> Box<dyn Compositor>,
}

/// Ordered `CompositorFactory` matching `vlc::CompositorFactory` in `compositor.cpp`.
pub struct CompositorFactory {
    intf: QtIntf,
    compositor_name: String,
    compositor_index: usize,
    entries: Vec<CompositorEntry>,
}

impl CompositorFactory {
    /// Creates a factory using the provided entries and requested compositor name
    /// (`"auto"` tries every matching entry in order).
    pub fn with_entries(
        intf: QtIntf,
        compositor_name: impl Into<String>,
        entries: Vec<CompositorEntry>,
    ) -> Self {
        Self {
            intf,
            compositor_name: compositor_name.into(),
            compositor_index: 0,
            entries,
        }
    }

    /// Creates a factory populated with the platform's default `compositorList`.
    pub fn new(intf: QtIntf, compositor_name: impl Into<String>) -> Self {
        Self::with_entries(intf, compositor_name, Self::default_entries())
    }

    /// Default platform-ordered compositor list matching `compositorList[]` in
    /// `modules/gui/qt/maininterface/compositor.cpp`.
    pub fn default_entries() -> Vec<CompositorEntry> {
        let mut entries = Vec::new();
        if cfg!(target_os = "windows") {
            entries.push(CompositorEntry {
                name: "dcomp",
                instantiate: |intf| Box::new(BuiltinDummyCompositor::new(intf, CompositorType::DirectComposition, false)),
            });
        }
        if cfg!(any(target_os = "windows", target_os = "macos")) {
            entries.push(CompositorEntry {
                name: "platform",
                instantiate: |intf| Box::new(BuiltinDummyCompositor::new(intf, CompositorType::Platform, false)),
            });
        }
        if cfg!(target_os = "windows") {
            entries.push(CompositorEntry {
                name: "win7",
                instantiate: |intf| Box::new(BuiltinDummyCompositor::new(intf, CompositorType::Win7, false)),
            });
        }
        if cfg!(all(unix, not(target_os = "macos"))) {
            entries.push(CompositorEntry {
                name: "wayland",
                instantiate: |intf| Box::new(BuiltinDummyCompositor::new(intf, CompositorType::Wayland, false)),
            });
            entries.push(CompositorEntry {
                name: "x11",
                instantiate: |intf| Box::new(BuiltinDummyCompositor::new(intf, CompositorType::X11, false)),
            });
        }
        entries.push(CompositorEntry {
            name: "dummy",
            instantiate: |intf| Box::new(BuiltinDummyCompositor::new(intf, CompositorType::Dummy, true)),
        });
        entries
    }

    pub fn current_index(&self) -> usize {
        self.compositor_index
    }

    pub fn intf(&self) -> &QtIntf {
        &self.intf
    }

    /// Attempts to instantiate and initialize the next matching compositor in the list.
    /// Mirrors `CompositorFactory::createCompositor()`.
    pub fn create_compositor(&mut self) -> Option<Box<dyn Compositor>> {
        while self.compositor_index < self.entries.len() {
            let entry = self.entries[self.compositor_index];
            if self.compositor_name == "auto" || self.compositor_name == entry.name {
                let mut compositor = (entry.instantiate)(&self.intf);
                if compositor.init() {
                    // Avoid looping over the same compositor if further init fails.
                    self.compositor_index += 1;
                    return Some(compositor);
                }
            }
            self.compositor_index += 1;
        }
        self.intf.msg_err("no suitable compositor found");
        None
    }
}

/// Built-in lightweight compositor adapter used by `CompositorFactory::default_entries`.
struct BuiltinDummyCompositor {
    compositor_type: CompositorType,
    should_init: bool,
    window: Option<Window>,
    main_ctx: Option<MainCtx>,
}

impl BuiltinDummyCompositor {
    fn new(_intf: &QtIntf, compositor_type: CompositorType, should_init: bool) -> Self {
        Self {
            compositor_type,
            should_init,
            window: None,
            main_ctx: None,
        }
    }
}

impl Compositor for BuiltinDummyCompositor {
    fn init(&mut self) -> bool {
        self.should_init
    }

    fn make_main_interface(&mut self, main_ctx: MainCtx) -> bool {
        self.main_ctx = Some(main_ctx);
        self.window = Some(Window::default());
        true
    }

    fn destroy_main_interface(&mut self) {
        self.window = None;
        self.main_ctx = None;
    }

    fn unload_gui(&mut self) {
        self.main_ctx = None;
    }

    fn setup_vout_window(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> bool {
        wnd.info.has_double_click = true;
        if let Some(cb) = destroy_cb {
            wnd.sys = Some(CompositorWindow {
                video: None,
                backend: None,
                destroy_cb: Some(cb),
            });
        }
        true
    }

    fn compositor_type(&self) -> CompositorType {
        self.compositor_type
    }

    fn interface_main_window(&self) -> Option<&Window> {
        self.window.as_ref()
    }

    fn active_focus_item(&self) -> Option<QuickItem> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestBackend {
        enable_calls: u32,
        disable_calls: u32,
        last_size: Option<(f64, f64)>,
        last_pos: Option<(f64, f64)>,
        last_scale: Option<f64>,
        commits: u32,
        combined: bool,
        unloaded: bool,
    }

    impl TestBackend {
        fn new(combined: bool) -> Self {
            Self {
                enable_calls: 0,
                disable_calls: 0,
                last_size: None,
                last_pos: None,
                last_scale: None,
                commits: 0,
                combined,
                unloaded: false,
            }
        }
    }

    impl CompositorVideoBackend for TestBackend {
        fn window_enable(&mut self, _cfg: &VlcWindowCfg) -> VlcResult<()> {
            self.enable_calls += 1;
            Ok(())
        }

        fn window_disable(&mut self) {
            self.disable_calls += 1;
        }

        fn can_do_combined_surface_updates(&self) -> bool {
            self.combined
        }

        fn commit_surface(&mut self) {
            self.commits += 1;
        }

        fn on_surface_position_changed(&mut self, x: f64, y: f64) {
            self.last_pos = Some((x, y));
        }

        fn on_surface_size_changed(&mut self, width: f64, height: f64) {
            self.last_size = Some((width, height));
        }

        fn on_surface_scale_changed(&mut self, scale: f64) {
            self.last_scale = Some(scale);
        }

        fn unload_gui(&mut self) {
            self.unloaded = true;
        }
    }

    fn failing_compositor(intf: &QtIntf) -> Box<dyn Compositor> {
        Box::new(BuiltinDummyCompositor::new(intf, CompositorType::X11, false))
    }

    fn succeeding_wayland(intf: &QtIntf) -> Box<dyn Compositor> {
        Box::new(BuiltinDummyCompositor::new(intf, CompositorType::Wayland, true))
    }

    fn succeeding_dummy(intf: &QtIntf) -> Box<dyn Compositor> {
        Box::new(BuiltinDummyCompositor::new(intf, CompositorType::Dummy, true))
    }

    #[test]
    fn compositor_factory_auto_advances_index_and_handles_exhaustion() {
        let entries = vec![
            CompositorEntry {
                name: "x11",
                instantiate: failing_compositor,
            },
            CompositorEntry {
                name: "wayland",
                instantiate: succeeding_wayland,
            },
            CompositorEntry {
                name: "dummy",
                instantiate: succeeding_dummy,
            },
        ];
        let mut factory = CompositorFactory::with_entries(QtIntf::new(), "auto", entries);

        let first = factory.create_compositor().expect("wayland should init");
        assert_eq!(first.compositor_type(), CompositorType::Wayland);
        assert_eq!(factory.current_index(), 2);

        let second = factory.create_compositor().expect("dummy fallback should init");
        assert_eq!(second.compositor_type(), CompositorType::Dummy);
        assert_eq!(factory.current_index(), 3);

        assert!(factory.create_compositor().is_none());
        assert!(factory
            .intf()
            .logs
            .iter()
            .any(|(lvl, msg)| *lvl == LogLevel::Error && msg == "no suitable compositor found"));
    }

    #[test]
    fn vout_window_callbacks_dispatch_and_destroy_cleanly() {
        let video = Rc::new(RefCell::new(CompositorVideo::new(QtIntf::new())));
        video.borrow_mut().video_window_handler = Some(VideoWindowHandler::new());
        video.borrow_mut().video_surface_provider = Some(VideoSurfaceProvider::new(false));
        let backend = Rc::new(RefCell::new(TestBackend::new(true)));

        let mut wnd = VlcWindow::new(42);
        CompositorVideo::common_setup_vout_window(&video, backend.clone(), &mut wnd, None)
            .expect("setup should succeed");
        assert!(wnd.info.has_double_click);
        assert_eq!(wnd.ops, Some(VlcWindowOperations::COMPOSITOR_DEFAULT));

        // Second concurrent window must be rejected.
        let mut wnd2 = VlcWindow::new(43);
        assert!(
            CompositorVideo::common_setup_vout_window(&video, backend.clone(), &mut wnd2, None)
                .is_err()
        );

        wnd.enable(&VlcWindowCfg {
            width: 800,
            height: 600,
            is_fullscreen: false,
            is_decorated: true,
        })
        .unwrap();
        wnd.resize(1920, 1080).unwrap();
        wnd.set_state(1).unwrap();
        wnd.set_fullscreen(Some("HDMI-1")).unwrap();
        wnd.unset_fullscreen().unwrap();
        wnd.disable().unwrap();
        wnd.destroy();

        assert_eq!(backend.borrow().enable_calls, 1);
        assert_eq!(backend.borrow().disable_calls, 1);
        let v = video.borrow();
        assert!(v.bound_wnd_id.is_none());
        let handler = v.video_window_handler.as_ref().unwrap();
        assert_eq!(handler.requested_size, Some((1920, 1080)));
        assert_eq!(handler.requested_state, Some(VlcWindowState::Above));
        assert_eq!(handler.fullscreen_target, Some(None));
    }

    #[test]
    fn extended_frame_blur_behind_computes_margin_region_and_respects_vars() {
        let mut intf = QtIntf::new();
        intf.is_windows = true;
        let mut video = CompositorVideo::new(intf);
        video.main_ctx = Some(MainCtx {
            window_support_extended_frame: true,
            use_client_side_decoration: true,
            window_extended_margin: 12,
            ..MainCtx::default()
        });

        let window = Window {
            id: 7,
            width: 1024,
            height: 768,
            ..Window::default()
        };

        // Disabled by qt-backdrop-blur variable when false.
        assert!(!video.set_blur_behind(&window, true));

        video.intf.set_bool("qt-backdrop-blur", true);
        assert!(video.set_blur_behind(&window, true));
        assert!(video.blur_signals_connected);
        assert!(video.main_ctx.as_ref().unwrap().has_acrylic_surface());

        let blurs = &video.window_effects_module.as_ref().unwrap().applied_blurs;
        assert_eq!(blurs.len(), 1);
        assert_eq!(
            blurs[0],
            BlurCommand {
                window_id: 7,
                enable: true,
                region: Some(Region::new(12, 12, 1000, 744)),
            }
        );

        assert!(video.set_blur_behind(&window, false));
        assert!(!video.blur_signals_connected);
        assert!(!video.main_ctx.as_ref().unwrap().has_acrylic_surface());
    }

    #[test]
    fn gui_create_view_checks_depth_buffer_pip_and_combined_surface_updates() {
        let mut intf = QtIntf::new();
        intf.set_bool("qt-pip-mode", true);
        let mut video = CompositorVideo::new(intf);
        video.main_ctx = Some(MainCtx::default());

        let window = Window {
            id: 9,
            depth_buffer_size: 0,
            graphics_api: GraphicsApi::OpenGl,
            ..Window::default()
        };
        let mut view = QuickView {
            engine: QmlEngine { id: 55 },
            ..QuickView::default()
        };

        assert!(video.common_gui_create_view(
            &window,
            Some(&window),
            &mut view,
            CompositorFlags::CAN_SHOW_PIP | CompositorFlags::HAS_EXTENDED_FRAME,
            true,
        ));
        // No depth buffer and not software mode -> PIP disabled & warning logged.
        assert!(!video.main_ctx.as_ref().unwrap().can_show_video_pip);
        assert!(video.main_ctx.as_ref().unwrap().window_support_extended_frame);
        assert_eq!(view.content, Some(QuickItem { id: 9 }));
        assert!(video
            .intf
            .logs
            .iter()
            .any(|(lvl, _)| *lvl == LogLevel::Warning));

        let mut backend = TestBackend::new(true);
        CompositorVideo::on_surface_properties_changed(
            &mut backend,
            Some((640.0, 480.0)),
            Some((10.0, 20.0)),
            Some(2.0),
        );
        assert_eq!(backend.last_size, Some((640.0, 480.0)));
        assert_eq!(backend.last_pos, Some((10.0, 20.0)));
        assert_eq!(backend.last_scale, Some(2.0));
        assert_eq!(backend.commits, 1);

        video.common_gui_destroy();
        video.common_intf_destroy(&mut backend);
        assert!(backend.unloaded);
        assert!(video.main_ctx.is_none());
    }
}
