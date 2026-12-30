//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/qt/maininterface/compositor_dcomp.hpp`
//!
//! Upstream copyright & license:
//! Copyright (C) 2020 VLC authors and VideoLAN
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! This module provides the safe, self-contained Rust representation of
//! `vlc::CompositorDirectComposition`, its `SetupState` synchronization state
//! machine, DirectComposition visual tree model, fractional surface positioning,
//! combined surface commit protocol, and vout window lifecycle contracts.

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::prelude::*;

/// Upstream header include guard identifier (`VLC_COMPOSITOR_DIRECT_COMPOSITION`).
pub const VLC_COMPOSITOR_DIRECT_COMPOSITION: &str = "VLC_COMPOSITOR_DIRECT_COMPOSITION";

/// Default wait timeout when waiting for DirectComposition RHI initialization.
pub const DEFAULT_SETUP_WAIT_TIMEOUT: Duration = Duration::from_millis(50);

/// Compositor backend enumeration mirroring `vlc::Compositor::Type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CompositorType {
    DummyCompositor,
    Win7Compositor,
    DirectCompositionCompositor,
    X11Compositor,
    WaylandCompositor,
    PlatformCompositor,
}

/// Capability flags mirroring `vlc::CompositorVideo::Flag`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CompositorFlags(pub u32);

impl CompositorFlags {
    pub const CAN_SHOW_PIP: Self = Self(1 << 0);
    pub const HAS_ACRYLIC: Self = Self(1 << 1);
    pub const HAS_EXTENDED_FRAME: Self = Self(1 << 2);

    /// Returns the union of two flag sets.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Returns `true` if all bits of `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// 2D floating-point point mirroring `QPointF`.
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

/// 2D floating-point size mirroring `QSizeF`.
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

/// Setup synchronization state mirroring `CompositorDirectComposition::SetupState`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SetupState {
    #[default]
    Uninitialized,
    Success,
    Fail,
}

/// Graphics RHI backend supported by DirectComposition.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RhiBackend {
    #[default]
    Direct3D11,
    Direct3D12,
    Software,
    OpenVg,
    Vulkan,
    OpenGl,
}

/// Minimal `qt_intf_t` descriptor passed to the compositor constructor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QtIntf {
    pub platform_name: String,
    pub quick_backend_env: Option<String>,
    pub scene_graph_backend: Option<String>,
    pub graphics_api: RhiBackend,
    pub d3d_no_flip: bool,
    pub backdrop_blur: bool,
}

impl Default for QtIntf {
    fn default() -> Self {
        Self {
            platform_name: String::from("windows"),
            quick_backend_env: None,
            scene_graph_backend: None,
            graphics_api: RhiBackend::Direct3D11,
            d3d_no_flip: false,
            backdrop_blur: false,
        }
    }
}

/// Minimal `MainCtx` handle mirroring `class MainCtx`.
#[derive(Debug, Clone, Default)]
pub struct MainCtx {
    pub has_acrylic_surface: bool,
    pub quit_requested: bool,
}

impl MainCtx {
    pub fn ask_to_quit(&mut self) {
        self.quit_requested = true;
    }

    pub const fn has_acrylic_surface(&self) -> bool {
        self.has_acrylic_surface
    }
}

/// Focusable QML item representation (`QQuickItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickItem {
    pub id: u64,
    pub object_name: String,
}

/// Resize mode mirroring `QQuickView::ResizeMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QuickViewResizeMode {
    SizeViewToRootObject,
    #[default]
    SizeRootObjectToView,
}

/// Minimal `QQuickWindow` state exposed to `makeMainInterface` callbacks.
#[derive(Debug, Clone, Default)]
pub struct QuickWindow {
    pub id: u64,
    pub visible: bool,
    pub transparent_background: bool,
    pub backend: RhiBackend,
    pub no_redirection_surface: bool,
    pub source_url: Option<String>,
}

/// Minimal `QQuickView` representation (`std::unique_ptr<QQuickView>`).
#[derive(Debug, Clone)]
pub struct QuickView {
    pub window: QuickWindow,
    pub resize_mode: QuickViewResizeMode,
    pub active_focus: Option<QuickItem>,
    pub event_filter_installed: bool,
    pub frame_swapped_connected: bool,
    pub scene_graph_error_connected: bool,
}

impl QuickView {
    pub fn new(id: u64, backend: RhiBackend) -> Self {
        Self {
            window: QuickWindow {
                id,
                visible: false,
                transparent_background: false,
                backend,
                no_redirection_surface: false,
                source_url: Some(String::from("qrc:/qt/qml/VLC/MainInterface/MainInterface.qml")),
            },
            resize_mode: QuickViewResizeMode::SizeRootObjectToView,
            active_focus: None,
            event_filter_installed: false,
            frame_swapped_connected: false,
            scene_graph_error_connected: false,
        }
    }

    pub fn set_resize_mode(&mut self, mode: QuickViewResizeMode) {
        self.resize_mode = mode;
    }

    pub fn set_transparent(&mut self, transparent: bool) {
        self.window.transparent_background = transparent;
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.window.visible = visible;
    }

    pub fn set_source(&mut self, url: Option<String>) {
        self.window.source_url = url;
    }
}

/// DirectComposition visual node (`IDCompositionVisual`).
#[derive(Debug, Clone, PartialEq)]
pub struct DCompVisual {
    pub id: u64,
    pub label: String,
    pub offset_x: f64,
    pub offset_y: f64,
    pub children: Vec<u64>,
}

impl DCompVisual {
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
            offset_x: 0.0,
            offset_y: 0.0,
            children: Vec::new(),
        }
    }

    /// Mirrors `IDCompositionVisual::SetOffsetX`.
    pub fn set_offset_x(&mut self, offset_x: f64) {
        self.offset_x = offset_x;
    }

    /// Mirrors `IDCompositionVisual::SetOffsetY`.
    pub fn set_offset_y(&mut self, offset_y: f64) {
        self.offset_y = offset_y;
    }

    /// Mirrors `IDCompositionVisual::AddVisual(visual, insertAbove, referenceVisual)`.
    pub fn add_child(&mut self, child_id: u64, insert_above: bool, reference_id: Option<u64>) -> VlcResult<()> {
        if self.children.contains(&child_id) {
            return Err(VlcError::InvalidArg(format!(
                "visual {child_id} is already attached to visual {}",
                self.id
            )));
        }

        match reference_id {
            None => {
                if insert_above {
                    self.children.push(child_id);
                } else {
                    self.children.insert(0, child_id);
                }
            }
            Some(ref_id) => {
                let pos = self.children.iter().position(|&id| id == ref_id).ok_or_else(|| {
                    VlcError::NotFound(format!("reference visual {ref_id} not found"))
                })?;
                let insert_idx = if insert_above { pos + 1 } else { pos };
                self.children.insert(insert_idx, child_id);
            }
        }
        Ok(())
    }

    /// Mirrors `IDCompositionVisual::RemoveVisual(visual)`.
    pub fn remove_child(&mut self, child_id: u64) -> VlcResult<()> {
        let pos = self.children.iter().position(|&id| id == child_id).ok_or_else(|| {
            VlcError::NotFound(format!("visual {child_id} is not a child of {}", self.id))
        })?;
        self.children.remove(pos);
        Ok(())
    }
}

/// DirectComposition target (`IDCompositionTarget`) bound to the root visual.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DCompTarget {
    pub root_visual_id: Option<u64>,
}

/// DirectComposition device (`IDCompositionDevice`) managing visual allocations and commits.
#[derive(Debug, Clone, Default)]
pub struct DCompDevice {
    pub id: u64,
    next_visual_id: u64,
    pub commit_count: u64,
    pub target: DCompTarget,
}

impl DCompDevice {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            next_visual_id: 1,
            commit_count: 0,
            target: DCompTarget::default(),
        }
    }

    /// Mirrors `IDCompositionDevice::CreateVisual`.
    pub fn create_visual(&mut self, label: impl Into<String>) -> DCompVisual {
        let visual_id = self.next_visual_id;
        self.next_visual_id = self.next_visual_id.saturating_add(1);
        DCompVisual::new(visual_id, label)
    }

    /// Mirrors `IDCompositionTarget::SetRoot`.
    pub fn set_target_root(&mut self, root_visual_id: Option<u64>) {
        self.target.root_visual_id = root_visual_id;
    }

    /// Mirrors `IDCompositionDevice::Commit`.
    pub fn commit(&mut self) -> u64 {
        self.commit_count = self.commit_count.saturating_add(1);
        self.commit_count
    }
}

/// Acrylic backdrop surface (`CompositorDCompositionAcrylicSurface`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompositorDCompositionAcrylicSurface {
    pub device_id: u64,
    pub active: bool,
}

/// Window type constants mirroring `VLC_WINDOW_TYPE_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    Dummy,
    DComp,
    Hwnd,
}

/// Window configuration mirroring `vlc_window_cfg_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub width: u32,
    pub height: u32,
    pub is_fullscreen: bool,
    pub is_decorated: bool,
}

/// Callback invoked when a vout `vlc_window_t` is destroyed.
pub type VoutDestroyCb = fn(&mut VlcWindow);

/// Pure-Rust representation of `vlc_window_t` for DirectComposition video embedding.
#[derive(Debug, Clone, Default)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub dcomp_device_id: Option<u64>,
    pub dcomp_visual_id: Option<u64>,
    pub enabled: bool,
    pub cfg: VlcWindowCfg,
}

/// Platform events inspected by `CompositorDirectComposition::eventFilter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlatformEvent {
    SurfaceCreated,
    SurfaceAboutToBeDestroyed,
    Other,
}

/// Synchronization cell holding `SetupState`, `QMutex`, and `QWaitCondition`.
#[derive(Debug)]
struct SetupSync {
    lock: Mutex<SetupState>,
    cond: Condvar,
}

impl SetupSync {
    fn new() -> Self {
        Self {
            lock: Mutex::new(SetupState::Uninitialized),
            cond: Condvar::new(),
        }
    }

    fn state(&self) -> SetupState {
        *self.lock.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn set_state(&self, next: SetupState) {
        let mut guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        *guard = next;
        self.cond.notify_all();
    }

    fn wait_ready(&self, timeout: Duration) -> SetupState {
        let guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let (guard, _) = self
            .cond
            .wait_timeout_while(guard, timeout, |state| *state == SetupState::Uninitialized)
            .unwrap_or_else(|e| e.into_inner());
        *guard
    }
}

/// Common compositor trait mirroring `vlc::Compositor` and `vlc::CompositorVideo`.
pub trait Compositor {
    fn init(&mut self) -> bool;
    fn make_main_interface(
        &mut self,
        main_ctx: MainCtx,
        about_to_show_callback: Option<Box<dyn FnOnce(&mut QuickWindow)>>,
    ) -> bool;
    fn destroy_main_interface(&mut self);
    fn unload_gui(&mut self);
    fn setup_vout_window(&mut self, wnd: &mut VlcWindow, destroy_cb: Option<VoutDestroyCb>) -> bool;
    fn interface_main_window(&self) -> Option<&QuickView>;
    fn compositor_type(&self) -> CompositorType;
    fn active_focus_item(&self) -> Option<&QuickItem>;
}

/// Pure-Rust port of `vlc::CompositorDirectComposition`.
///
/// Manages a DirectComposition visual hierarchy consisting of:
/// - `m_rootVisual`: root `IDCompositionVisual` attached to the swapchain's `IDCompositionTarget`
/// - `m_uiVisual`: Qt Quick RHI UI visual (kept in `m_rootVisual`)
/// - `m_videoVisual`: optional VLC video output visual inserted behind `m_uiVisual`
/// - external overlay visuals added/removed via [`add_visual`](Self::add_visual) / [`remove_visual`](Self::remove_visual)
pub struct CompositorDirectComposition {
    m_intf: QtIntf,
    m_main_ctx: Option<MainCtx>,
    m_wnd_bound: bool,
    m_vout_destroy_cb: Option<VoutDestroyCb>,
    m_common_flags: CompositorFlags,
    m_window_enabled: bool,
    m_gui_created: bool,

    // `SetupState` + `QWaitCondition` + `QMutex`
    m_setup_sync: Arc<SetupSync>,
    setup_wait_timeout: Duration,

    // `std::unique_ptr<QQuickView> m_quickView`
    m_quick_view: Option<QuickView>,

    // DirectComposition objects
    m_dcomp_device: Option<DCompDevice>,
    m_root_visual: Option<DCompVisual>,
    m_video_visual: Option<DCompVisual>,
    m_ui_visual: Option<DCompVisual>,
    extra_visuals: Vec<DCompVisual>,

    // `std::unique_ptr<CompositorDCompositionAcrylicSurface> m_acrylicSurface`
    m_acrylic_surface: Option<CompositorDCompositionAcrylicSurface>,
}

impl CompositorDirectComposition {
    /// Constructs a new `CompositorDirectComposition` for the given `qt_intf_t` config.
    pub fn new(intf: QtIntf) -> Self {
        Self {
            m_intf: intf,
            m_main_ctx: None,
            m_wnd_bound: false,
            m_vout_destroy_cb: None,
            m_common_flags: CompositorFlags::default(),
            m_window_enabled: false,
            m_gui_created: false,
            m_setup_sync: Arc::new(SetupSync::new()),
            setup_wait_timeout: DEFAULT_SETUP_WAIT_TIMEOUT,
            m_quick_view: None,
            m_dcomp_device: None,
            m_root_visual: None,
            m_video_visual: None,
            m_ui_visual: None,
            extra_visuals: Vec::new(),
            m_acrylic_surface: None,
        }
    }

    /// Sets the bounded timeout used by `setup_vout_window` when awaiting `SetupState`.
    pub fn set_setup_wait_timeout(&mut self, timeout: Duration) {
        self.setup_wait_timeout = timeout;
    }

    /// Returns the current `SetupState`.
    pub fn setup_state(&self) -> SetupState {
        self.m_setup_sync.state()
    }

    /// Marks setup as failed (e.g. from `QQuickWindow::sceneGraphError`), waking waiters.
    pub fn mark_setup_failed(&self) {
        self.m_setup_sync.set_state(SetupState::Fail);
    }

    /// Mirrors `CompositorDirectComposition::canDoThreadedSurfaceUpdates()`.
    pub const fn can_do_threaded_surface_updates(&self) -> bool {
        true
    }

    /// Mirrors `CompositorDirectComposition::supportsFractionalPositioning()`.
    /// See `IDCompositionVisual::SetOffset{X,Y}()`.
    pub const fn supports_fractional_positioning(&self) -> bool {
        true
    }

    /// Mirrors protected `CompositorDirectComposition::canDoCombinedSurfaceUpdates()`.
    pub const fn can_do_combined_surface_updates(&self) -> bool {
        true
    }

    /// Mirrors `CompositorDirectComposition::commitSurface()`.
    pub fn commit_surface(&mut self) -> VlcResult<u64> {
        let device = self.m_dcomp_device.as_mut().ok_or_else(|| {
            VlcError::NoObj
        })?;
        Ok(device.commit())
    }

    /// Mirrors `CompositorDirectComposition::addVisual(IDCompositionVisual *visual)`.
    ///
    /// Inserts the visual above existing visuals in `m_rootVisual` and commits the device.
    pub fn add_visual(&mut self, visual: DCompVisual) -> VlcResult<()> {
        let visual_id = visual.id;
        let root = self.m_root_visual.as_mut().ok_or(VlcError::NoObj)?;
        let device = self.m_dcomp_device.as_mut().ok_or(VlcError::NoObj)?;

        root.add_child(visual_id, true, None)?;
        self.extra_visuals.push(visual);
        device.commit();
        Ok(())
    }

    /// Mirrors `CompositorDirectComposition::removeVisual(IDCompositionVisual *visual)`.
    ///
    /// Removes the visual from `m_rootVisual` and commits the device.
    pub fn remove_visual(&mut self, visual_id: u64) -> VlcResult<()> {
        let root = self.m_root_visual.as_mut().ok_or(VlcError::NoObj)?;
        let device = self.m_dcomp_device.as_mut().ok_or(VlcError::NoObj)?;

        root.remove_child(visual_id)?;
        self.extra_visuals.retain(|v| v.id != visual_id);
        device.commit();
        Ok(())
    }

    /// Mirrors `CompositorDirectComposition::eventFilter(QObject *watched, QEvent *event)`.
    pub fn event_filter(&mut self, watched_window_id: u64, event: PlatformEvent) -> bool {
        let is_target = self
            .m_quick_view
            .as_ref()
            .is_some_and(|view| view.window.id == watched_window_id);
        if event == PlatformEvent::SurfaceAboutToBeDestroyed && is_target {
            self.cleanup();
        }
        false
    }

    /// Mirrors private `CompositorDirectComposition::setup()`.
    ///
    /// Transitions `SetupState::Uninitialized` -> `SetupState::Success`, initializes
    /// `m_dcompDevice`, `m_rootVisual`, and `m_uiVisual`, attaches `m_uiVisual` to the
    /// root visual, notifies waiting vout window setup threads, and commits.
    pub fn setup(&mut self) -> bool {
        match self.m_setup_sync.state() {
            SetupState::Fail => return false,
            SetupState::Success => return true,
            SetupState::Uninitialized => {}
        }

        let Some(main_ctx) = self.m_main_ctx.as_ref() else {
            return false;
        };
        let Some(quick_view) = self.m_quick_view.as_ref() else {
            return false;
        };
        if quick_view.window.backend != RhiBackend::Direct3D11
            && quick_view.window.backend != RhiBackend::Direct3D12
        {
            return false;
        }

        let mut device = DCompDevice::new(1);
        let mut root_visual = device.create_visual("root");
        let ui_visual = device.create_visual("ui");

        device.set_target_root(Some(root_visual.id));
        if root_visual.add_child(ui_visual.id, false, None).is_err() {
            self.m_setup_sync.set_state(SetupState::Fail);
            return false;
        }

        device.commit();

        if !main_ctx.has_acrylic_surface() && self.m_intf.backdrop_blur {
            self.m_acrylic_surface = Some(CompositorDCompositionAcrylicSurface {
                device_id: device.id,
                active: true,
            });
        }

        self.m_dcomp_device = Some(device);
        self.m_root_visual = Some(root_visual);
        self.m_ui_visual = Some(ui_visual);
        self.m_setup_sync.set_state(SetupState::Success);
        true
    }

    /// Mirrors private `CompositorDirectComposition::cleanup()`.
    pub fn cleanup(&mut self) {
        self.m_video_visual = None;
        self.m_acrylic_surface = None;

        if let (Some(root), Some(ui)) = (self.m_root_visual.as_mut(), self.m_ui_visual.as_ref()) {
            let _ = root.remove_child(ui.id);
        }
        self.extra_visuals.clear();
        self.m_root_visual = None;
        self.m_dcomp_device = None;
        self.m_ui_visual = None;
    }

    /// Mirrors private slot `CompositorDirectComposition::onSurfacePositionChanged(const QPointF&)`.
    ///
    /// Applies fractional offsets to `m_videoVisual`; caller commits via `commit_surface()`
    /// because `can_do_combined_surface_updates()` is `true`.
    pub fn on_surface_position_changed(&mut self, position: PointF) {
        if let Some(video_visual) = self.m_video_visual.as_mut() {
            video_visual.set_offset_x(position.x);
            video_visual.set_offset_y(position.y);
        }
    }

    /// Mirrors private slot `CompositorDirectComposition::onSurfaceSizeChanged(const QSizeF&)`.
    pub fn on_surface_size_changed(&mut self, _size: SizeF) {
        // N/A in DirectComposition compositor; video swapchain handles surface sizing.
    }

    /// Mirrors `CompositorVideo::onSurfacePropertiesChanged`.
    pub fn on_surface_properties_changed(
        &mut self,
        size: Option<SizeF>,
        position: Option<PointF>,
        _scale: Option<f64>,
    ) -> VlcResult<()> {
        if let Some(sz) = size {
            self.on_surface_size_changed(sz);
        }
        if let Some(pos) = position {
            self.on_surface_position_changed(pos);
        }
        if self.can_do_combined_surface_updates() {
            self.commit_surface()?;
        }
        Ok(())
    }

    /// Mirrors protected `CompositorDirectComposition::windowEnable(const vlc_window_cfg_t *)`.
    pub fn window_enable(&mut self, _cfg: &VlcWindowCfg) -> VlcResult<()> {
        let ui_id = self.m_ui_visual.as_ref().ok_or(VlcError::NoObj)?.id;
        let video_id = self.m_video_visual.as_ref().ok_or(VlcError::NoObj)?.id;
        let root = self.m_root_visual.as_mut().ok_or(VlcError::NoObj)?;
        let device = self.m_dcomp_device.as_mut().ok_or(VlcError::NoObj)?;

        self.m_window_enabled = true;
        // Insert video visual behind UI visual (`insertAbove = FALSE`, `reference = m_uiVisual`).
        root.add_child(video_id, false, Some(ui_id))?;
        device.commit();
        Ok(())
    }

    /// Mirrors protected `CompositorDirectComposition::windowDisable()`.
    pub fn window_disable(&mut self) -> VlcResult<()> {
        let video_id = self.m_video_visual.as_ref().ok_or(VlcError::NoObj)?.id;
        let root = self.m_root_visual.as_mut().ok_or(VlcError::NoObj)?;
        let device = self.m_dcomp_device.as_mut().ok_or(VlcError::NoObj)?;

        self.m_window_enabled = false;
        root.remove_child(video_id)?;
        device.commit();
        Ok(())
    }

    /// Mirrors protected `CompositorDirectComposition::windowDestroy()`.
    pub fn window_destroy(&mut self, wnd: Option<&mut VlcWindow>) {
        if self.m_window_enabled {
            let _ = self.window_disable();
        }
        self.m_video_visual = None;
        self.m_wnd_bound = false;
        if let (Some(cb), Some(window)) = (self.m_vout_destroy_cb.take(), wnd) {
            cb(window);
        } else {
            self.m_vout_destroy_cb = None;
        }
    }

    /// Returns an immutable reference to the root visual, if initialized.
    pub fn root_visual(&self) -> Option<&DCompVisual> {
        self.m_root_visual.as_ref()
    }

    /// Returns an immutable reference to the UI visual, if initialized.
    pub fn ui_visual(&self) -> Option<&DCompVisual> {
        self.m_ui_visual.as_ref()
    }

    /// Returns an immutable reference to the video visual, if created.
    pub fn video_visual(&self) -> Option<&DCompVisual> {
        self.m_video_visual.as_ref()
    }

    /// Returns an immutable reference to the DComp device, if initialized.
    pub fn dcomp_device(&self) -> Option<&DCompDevice> {
        self.m_dcomp_device.as_ref()
    }

    /// Returns whether the acrylic backdrop surface is active.
    pub fn has_acrylic_surface(&self) -> bool {
        self.m_acrylic_surface.as_ref().is_some_and(|s| s.active)
    }

    /// Returns the common GUI flags configured during `make_main_interface`.
    pub const fn common_flags(&self) -> CompositorFlags {
        self.m_common_flags
    }
}

impl Compositor for CompositorDirectComposition {
    /// Mirrors `CompositorDirectComposition::init()`.
    fn init(&mut self) -> bool {
        if self.m_intf.platform_name != "windows" && self.m_intf.platform_name != "direct2d" {
            return false;
        }

        if let Some(env_backend) = self.m_intf.quick_backend_env.as_deref() {
            if !env_backend.is_empty() && env_backend != "rhi" {
                return false;
            }
        } else if let Some(sg_backend) = self.m_intf.scene_graph_backend.as_deref() {
            if !sg_backend.is_empty() && sg_backend != "rhi" {
                return false;
            }
        }

        if self.m_intf.graphics_api != RhiBackend::Direct3D11
            && self.m_intf.graphics_api != RhiBackend::Direct3D12
        {
            return false;
        }

        if self.m_intf.d3d_no_flip {
            return false;
        }

        true
    }

    /// Mirrors `CompositorDirectComposition::makeMainInterface(...)`.
    fn make_main_interface(
        &mut self,
        main_ctx: MainCtx,
        about_to_show_callback: Option<Box<dyn FnOnce(&mut QuickWindow)>>,
    ) -> bool {
        self.m_main_ctx = Some(main_ctx);

        let mut quick_view = QuickView::new(1, self.m_intf.graphics_api);
        quick_view.set_resize_mode(QuickViewResizeMode::SizeRootObjectToView);
        quick_view.set_transparent(true);
        quick_view.event_filter_installed = true;
        quick_view.frame_swapped_connected = true;
        quick_view.window.no_redirection_surface = true;

        self.m_common_flags = CompositorFlags::CAN_SHOW_PIP.union(CompositorFlags::HAS_ACRYLIC);
        self.m_gui_created = true;
        quick_view.scene_graph_error_connected = true;

        if let Some(cb) = about_to_show_callback {
            cb(&mut quick_view.window);
        }

        quick_view.set_visible(true);
        self.m_quick_view = Some(quick_view);
        true
    }

    /// Mirrors `CompositorDirectComposition::destroyMainInterface()`.
    fn destroy_main_interface(&mut self) {
        self.m_gui_created = false;
        self.cleanup();
        self.m_quick_view = None;
        self.m_main_ctx = None;
    }

    /// Mirrors `CompositorDirectComposition::unloadGUI()`.
    fn unload_gui(&mut self) {
        self.m_acrylic_surface = None;

        if let Some(view) = self.m_quick_view.as_mut() {
            view.frame_swapped_connected = false;
            view.set_source(None);
        }
        self.m_setup_sync.set_state(SetupState::Fail);
        self.m_gui_created = false;
    }

    /// Mirrors `CompositorDirectComposition::setupVoutWindow(vlc_window_t *, VoutDestroyCb)`.
    fn setup_vout_window(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> bool {
        if self.m_wnd_bound {
            return false;
        }

        let state = self.m_setup_sync.wait_ready(self.setup_wait_timeout);
        if state != SetupState::Success {
            return false;
        }

        let Some(device) = self.m_dcomp_device.as_mut() else {
            return false;
        };

        let video_visual = device.create_visual("video");
        let video_id = video_visual.id;
        let device_id = device.id;

        self.m_video_visual = Some(video_visual);
        self.m_wnd_bound = true;
        self.m_vout_destroy_cb = destroy_cb;

        wnd.window_type = VlcWindowType::DComp;
        wnd.dcomp_device_id = Some(device_id);
        wnd.dcomp_visual_id = Some(video_id);
        true
    }

    /// Mirrors `CompositorDirectComposition::interfaceMainWindow() const`.
    fn interface_main_window(&self) -> Option<&QuickView> {
        self.m_quick_view.as_ref()
    }

    /// Mirrors `CompositorDirectComposition::type() const`.
    fn compositor_type(&self) -> CompositorType {
        CompositorType::DirectCompositionCompositor
    }

    /// Mirrors `CompositorDirectComposition::activeFocusItem() const`.
    fn active_focus_item(&self) -> Option<&QuickItem> {
        self.m_quick_view.as_ref()?.active_focus.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init_platform_and_rhi_guards() {
        let mut comp = CompositorDirectComposition::new(QtIntf::default());
        assert_eq!(comp.compositor_type(), CompositorType::DirectCompositionCompositor);
        assert!(comp.can_do_threaded_surface_updates());
        assert!(comp.supports_fractional_positioning());
        assert!(comp.can_do_combined_surface_updates());
        assert!(comp.init());

        let mut d3d12 = CompositorDirectComposition::new(QtIntf {
            platform_name: "direct2d".into(),
            graphics_api: RhiBackend::Direct3D12,
            ..QtIntf::default()
        });
        assert!(d3d12.init());

        let mut software_env = CompositorDirectComposition::new(QtIntf {
            quick_backend_env: Some("software".into()),
            ..QtIntf::default()
        });
        assert!(!software_env.init());

        let mut no_flip = CompositorDirectComposition::new(QtIntf {
            d3d_no_flip: true,
            ..QtIntf::default()
        });
        assert!(!no_flip.init());
    }

    #[test]
    fn test_setup_vout_window_visual_tree_and_positioning() {
        use std::sync::atomic::{AtomicBool, Ordering};

        let mut comp = CompositorDirectComposition::new(QtIntf {
            backdrop_blur: true,
            ..QtIntf::default()
        });
        comp.set_setup_wait_timeout(Duration::from_millis(1));

        let callback_ran = Arc::new(AtomicBool::new(false));
        let callback_flag = Arc::clone(&callback_ran);
        assert!(comp.make_main_interface(
            MainCtx::default(),
            Some(Box::new(move |win| {
                callback_flag.store(true, Ordering::SeqCst);
                assert!(win.transparent_background);
            })),
        ));
        assert!(callback_ran.load(Ordering::SeqCst));
        assert!(comp.common_flags().contains(CompositorFlags::CAN_SHOW_PIP));
        assert!(comp.common_flags().contains(CompositorFlags::HAS_ACRYLIC));
        assert_eq!(comp.setup_state(), SetupState::Uninitialized);

        // Before setup completes, setup_vout_window times out cleanly and fails.
        let mut wnd = VlcWindow::default();
        assert!(!comp.setup_vout_window(&mut wnd, None));

        // Setup creates root + ui visuals and enables acrylic surface.
        assert!(comp.setup());
        assert_eq!(comp.setup_state(), SetupState::Success);
        assert!(comp.has_acrylic_surface());

        assert!(comp.setup_vout_window(&mut wnd, None));
        assert_eq!(wnd.window_type, VlcWindowType::DComp);
        let video_id = wnd.dcomp_visual_id.expect("video visual id must be set");
        let ui_id = comp.ui_visual().expect("ui visual").id;

        // Enabling window places video visual behind UI visual.
        comp.window_enable(&VlcWindowCfg::default()).expect("window_enable");
        assert_eq!(comp.root_visual().unwrap().children, vec![video_id, ui_id]);

        // Fractional surface positioning updates offset without premature commit,
        // then commit_surface increments the commit counter.
        let commits_before = comp.dcomp_device().unwrap().commit_count;
        comp.on_surface_position_changed(PointF::new(12.5, 48.25));
        assert_eq!(comp.dcomp_device().unwrap().commit_count, commits_before);
        assert_eq!(comp.video_visual().unwrap().offset_x, 12.5);
        assert_eq!(comp.video_visual().unwrap().offset_y, 48.25);

        comp.commit_surface().expect("commit_surface");
        assert_eq!(comp.dcomp_device().unwrap().commit_count, commits_before + 1);

        comp.window_disable().expect("window_disable");
        assert_eq!(comp.root_visual().unwrap().children, vec![ui_id]);
    }

    #[test]
    fn test_add_remove_visual_and_unload_cleanup() {
        let mut comp = CompositorDirectComposition::new(QtIntf::default());
        comp.set_setup_wait_timeout(Duration::from_millis(1));
        assert!(comp.make_main_interface(MainCtx::default(), None));
        assert!(comp.setup());

        let overlay = DCompVisual::new(999, "overlay");
        comp.add_visual(overlay).expect("add_visual");
        let ui_id = comp.ui_visual().unwrap().id;
        assert_eq!(comp.root_visual().unwrap().children, vec![ui_id, 999]);

        comp.remove_visual(999).expect("remove_visual");
        assert_eq!(comp.root_visual().unwrap().children, vec![ui_id]);

        // SurfaceAboutToBeDestroyed triggers cleanup() via event_filter.
        let win_id = comp.interface_main_window().unwrap().window.id;
        comp.event_filter(win_id, PlatformEvent::SurfaceAboutToBeDestroyed);
        assert!(comp.root_visual().is_none());
        assert!(comp.dcomp_device().is_none());

        comp.unload_gui();
        assert_eq!(comp.setup_state(), SetupState::Fail);
        assert!(comp.interface_main_window().unwrap().window.source_url.is_none());

        comp.destroy_main_interface();
        assert!(comp.interface_main_window().is_none());
    }
}
