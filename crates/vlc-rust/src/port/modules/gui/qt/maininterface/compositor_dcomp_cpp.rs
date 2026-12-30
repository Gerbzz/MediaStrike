//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_dcomp.cpp`
//! (with declarations from `modules/gui/qt/maininterface/compositor_dcomp.hpp`).
//!
//! Copyright (C) 2020 VLC authors and VideoLAN
//! License: GPL-2.0-or-later (preserving upstream VideoLAN VLC provenance).
//!
//! Implements the Windows DirectComposition (`IDCompositionDevice` / `IDCompositionVisual` /
//! `IDCompositionTarget`) Qt Quick RHI compositor lifecycle, platform capability probing,
//! setup-state synchronization, visual z-order management, and video output window binding.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::prelude::*;

/// VLC success status code (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;
/// VLC generic error status code (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// Capability flags mirrored from `CompositorVideo::Flag`.
pub mod compositor_flags {
    pub const CAN_SHOW_PIP: u32 = 1 << 0;
    pub const HAS_ACRYLIC: u32 = 1 << 1;
}

/// Compositor backend discriminator (`vlc::Compositor::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CompositorType {
    DummyCompositor,
    Win7Compositor,
    DirectCompositionCompositor,
    WaylandCompositor,
    X11Compositor,
}

/// Qt RHI / SceneGraph graphics API (`QSGRendererInterface::GraphicsApi` / `QRhi::Implementation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GraphicsApi {
    Unknown,
    Software,
    OpenVG,
    OpenGL,
    Direct3D11,
    Direct3D12,
    Vulkan,
    Metal,
}

/// VLC window handle type (`enum vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    Dummy,
    Hwnd,
    DComp,
}

/// Synchronization state for DComp RHI initialization (`CompositorDirectComposition::SetupState`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SetupState {
    Uninitialized,
    Success,
    Fail,
}

/// 2D floating-point position (`QPointF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PointF {
    pub x: f32,
    pub y: f32,
}

impl PointF {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// 2D floating-point size (`QSizeF`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct SizeF {
    pub width: f32,
    pub height: f32,
}

impl SizeF {
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

/// QQuickView resize mode (`QQuickView::ResizeMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum QuickViewResizeMode {
    #[default]
    SizeViewToRootObject,
    SizeRootObjectToView,
}

/// QColor abstraction for window clear color.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowColor {
    #[default]
    OpaqueBlack,
    Transparent,
}

/// Qt platform surface event subtypes (`QPlatformSurfaceEvent::SurfaceEventType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlatformSurfaceEventType {
    SurfaceCreated,
    SurfaceAboutToBeDestroyed,
}

/// Filtered Qt events handled by `CompositorDirectComposition::eventFilter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlatformEvent {
    PlatformSurface(PlatformSurfaceEventType),
    Other,
}

/// Unique identifier for a DirectComposition visual (`IDCompositionVisual*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VisualId(pub u64);

/// State of a DirectComposition visual node (`IDCompositionVisual`).
#[derive(Debug, Clone, PartialEq)]
pub struct DCompVisual {
    pub id: VisualId,
    pub offset_x: f32,
    pub offset_y: f32,
    /// Ordered back-to-front (index 0 is bottom-most, last element is top-most).
    pub children: Vec<VisualId>,
}

impl DCompVisual {
    pub fn new(id: VisualId) -> Self {
        Self {
            id,
            offset_x: 0.0,
            offset_y: 0.0,
            children: Vec::new(),
        }
    }

    pub fn set_offset_x(&mut self, offset_x: f32) {
        self.offset_x = offset_x;
    }

    pub fn set_offset_y(&mut self, offset_y: f32) {
        self.offset_y = offset_y;
    }

    /// Mirrors `IDCompositionVisual::AddVisual(visual, insertAbove, referenceVisual)`.
    pub fn add_visual(
        &mut self,
        visual: VisualId,
        insert_above: bool,
        reference_visual: Option<VisualId>,
    ) -> VlcResult<()> {
        if visual == self.id {
            return Err(VlcError::InvalidArg(
                "cannot add a visual as a child of itself".to_string(),
            ));
        }
        if self.children.contains(&visual) {
            return Err(VlcError::InvalidArg(format!(
                "visual {:?} is already attached",
                visual
            )));
        }

        match reference_visual {
            None => {
                if insert_above {
                    self.children.push(visual);
                } else {
                    self.children.insert(0, visual);
                }
                Ok(())
            }
            Some(ref_id) => {
                let pos = self
                    .children
                    .iter()
                    .position(|&id| id == ref_id)
                    .ok_or_else(|| {
                        VlcError::NotFound(format!("reference visual {:?} not found", ref_id))
                    })?;
                let insert_idx = if insert_above { pos + 1 } else { pos };
                self.children.insert(insert_idx, visual);
                Ok(())
            }
        }
    }

    /// Mirrors `IDCompositionVisual::RemoveVisual(visual)`.
    pub fn remove_visual(&mut self, visual: VisualId) -> VlcResult<()> {
        let pos = self
            .children
            .iter()
            .position(|&id| id == visual)
            .ok_or_else(|| VlcError::NotFound(format!("visual {:?} not attached", visual)))?;
        self.children.remove(pos);
        Ok(())
    }
}

/// State of a DirectComposition swap-chain target (`IDCompositionTarget`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DCompTarget {
    pub root_visual: Option<VisualId>,
}

impl DCompTarget {
    /// Mirrors `IDCompositionTarget::SetRoot(visual)`.
    pub fn set_root(&mut self, visual: Option<VisualId>) {
        self.root_visual = visual;
    }
}

/// Pure-Rust representation of `IDCompositionDevice`.
#[derive(Debug, Clone, Default)]
pub struct DCompDevice {
    next_visual_id: u64,
    visuals: HashMap<VisualId, DCompVisual>,
    pub target: DCompTarget,
    pub commit_count: u64,
}

impl DCompDevice {
    pub fn new() -> Self {
        Self {
            next_visual_id: 1,
            visuals: HashMap::new(),
            target: DCompTarget::default(),
            commit_count: 0,
        }
    }

    /// Allocates a new `DCompVisual` (`IDCompositionDevice::CreateVisual`).
    pub fn create_visual(&mut self) -> VisualId {
        let id = VisualId(self.next_visual_id);
        self.next_visual_id = self.next_visual_id.saturating_add(1);
        self.visuals.insert(id, DCompVisual::new(id));
        id
    }

    pub fn visual(&self, id: VisualId) -> Option<&DCompVisual> {
        self.visuals.get(&id)
    }

    pub fn visual_mut(&mut self, id: VisualId) -> Option<&mut DCompVisual> {
        self.visuals.get_mut(&id)
    }

    pub fn add_visual_to(
        &mut self,
        parent: VisualId,
        child: VisualId,
        insert_above: bool,
        reference_visual: Option<VisualId>,
    ) -> VlcResult<()> {
        if !self.visuals.contains_key(&child) {
            return Err(VlcError::NotFound(format!("child visual {:?} unknown", child)));
        }
        let parent_vis = self
            .visuals
            .get_mut(&parent)
            .ok_or_else(|| VlcError::NotFound(format!("parent visual {:?} unknown", parent)))?;
        parent_vis.add_visual(child, insert_above, reference_visual)
    }

    pub fn remove_visual_from(&mut self, parent: VisualId, child: VisualId) -> VlcResult<()> {
        let parent_vis = self
            .visuals
            .get_mut(&parent)
            .ok_or_else(|| VlcError::NotFound(format!("parent visual {:?} unknown", parent)))?;
        parent_vis.remove_visual(child)
    }

    /// Mirrors `IDCompositionDevice::Commit()`.
    pub fn commit(&mut self) {
        self.commit_count = self.commit_count.saturating_add(1);
    }
}

/// Environment & platform probe used by `CompositorDirectComposition::init()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DCompInitProbe {
    pub has_d3d11_or_d3d12_support: bool,
    pub platform_name: String,
    pub env_qt_quick_backend: Option<String>,
    pub scene_graph_backend: Option<String>,
    pub graphics_api: GraphicsApi,
    pub qt_d3d_no_flip: i32,
    pub dcomp_dll_create_device_ok: bool,
}

impl Default for DCompInitProbe {
    fn default() -> Self {
        Self {
            has_d3d11_or_d3d12_support: true,
            platform_name: "windows".to_string(),
            env_qt_quick_backend: None,
            scene_graph_backend: None,
            graphics_api: GraphicsApi::Direct3D11,
            qt_d3d_no_flip: 0,
            dcomp_dll_create_device_ok: true,
        }
    }
}

/// Swap-chain RHI state extracted during `CompositorDirectComposition::setup()`.
#[derive(Debug, Clone)]
pub struct RhiSwapChainContext {
    pub backend: GraphicsApi,
    pub device: Arc<Mutex<DCompDevice>>,
    pub ui_visual: VisualId,
}

impl RhiSwapChainContext {
    pub fn new(backend: GraphicsApi) -> VlcResult<Self> {
        if backend != GraphicsApi::Direct3D11 && backend != GraphicsApi::Direct3D12 {
            return Err(VlcError::Unsupported(
                "QRhi backend must be Direct3D11 or Direct3D12".to_string(),
            ));
        }
        let mut dev = DCompDevice::new();
        let ui_visual = dev.create_visual();
        Ok(Self {
            backend,
            device: Arc::new(Mutex::new(dev)),
            ui_visual,
        })
    }
}

/// Subset of `MainCtx` state referenced by `CompositorDirectComposition`.
#[derive(Debug, Clone, Default)]
pub struct MainCtxState {
    pub has_acrylic_surface: bool,
    pub qt_backdrop_blur: bool,
    pub quit_requested: bool,
}

impl MainCtxState {
    pub fn ask_to_quit(&mut self) {
        self.quit_requested = true;
    }
}

/// Placeholder for `CompositorDCompositionAcrylicSurface`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcrylicSurfaceHandle {
    pub active: bool,
}

/// Subset of `QQuickView` / `QQuickWindow` state managed by the compositor.
#[derive(Debug, Clone, Default)]
pub struct QuickViewState {
    pub resize_mode: QuickViewResizeMode,
    pub color: WindowColor,
    pub event_filter_installed: bool,
    pub frame_swapped_connected: bool,
    pub scene_graph_error_connected: bool,
    pub no_redirection_surface: bool,
    pub visible: bool,
    pub source_url: String,
    pub active_focus_item: Option<u64>,
    pub rhi_context: Option<RhiSwapChainContext>,
}

/// Configuration passed to `windowEnable(const vlc_window_cfg_t *)`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct VlcWindowCfg {
    pub width: u32,
    pub height: u32,
    pub is_fullscreen: bool,
    pub is_decorated: bool,
}

/// Callback type invoked when destroying a vout window (`VoutDestroyCb`).
pub type VoutDestroyCb = fn(&VlcWindow);

/// Pure-Rust representation of `vlc_window_t` fields touched by DComp compositor.
#[derive(Debug, Clone)]
pub struct VlcWindow {
    pub id: u64,
    pub window_type: VlcWindowType,
    pub dcomp_device: Option<Arc<Mutex<DCompDevice>>>,
    pub dcomp_visual: Option<VisualId>,
}

impl VlcWindow {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            window_type: VlcWindowType::Dummy,
            dcomp_device: None,
            dcomp_visual: None,
        }
    }
}

/// Pure-Rust port of `vlc::CompositorDirectComposition`.
#[derive(Debug)]
pub struct CompositorDirectComposition {
    setup_state: Arc<(Mutex<SetupState>, Condvar)>,
    main_ctx: Option<MainCtxState>,
    quick_view: Option<QuickViewState>,
    interface_window_handler_active: bool,
    common_gui_flags: u32,
    common_gui_active: bool,
    window_enabled: bool,
    bound_wnd_id: Option<u64>,
    vout_destroy_cb: Option<VoutDestroyCb>,
    dcomp_device: Option<Arc<Mutex<DCompDevice>>>,
    root_visual: Option<VisualId>,
    video_visual: Option<VisualId>,
    ui_visual: Option<VisualId>,
    acrylic_surface: Option<AcrylicSurfaceHandle>,
    warnings: Vec<String>,
    errors: Vec<String>,
}

impl Default for CompositorDirectComposition {
    fn default() -> Self {
        Self::new()
    }
}

impl CompositorDirectComposition {
    pub fn new() -> Self {
        Self {
            setup_state: Arc::new((Mutex::new(SetupState::Uninitialized), Condvar::new())),
            main_ctx: None,
            quick_view: None,
            interface_window_handler_active: false,
            common_gui_flags: 0,
            common_gui_active: false,
            window_enabled: false,
            bound_wnd_id: None,
            vout_destroy_cb: None,
            dcomp_device: None,
            root_visual: None,
            video_visual: None,
            ui_visual: None,
            acrylic_surface: None,
            warnings: Vec::new(),
            errors: Vec::new(),
        }
    }

    pub fn compositor_type(&self) -> CompositorType {
        CompositorType::DirectCompositionCompositor
    }

    pub fn can_do_threaded_surface_updates(&self) -> bool {
        true
    }

    /// See `IDCompositionVisual::SetOffset{X,Y}()`.
    pub fn supports_fractional_positioning(&self) -> bool {
        true
    }

    pub fn can_do_combined_surface_updates(&self) -> bool {
        true
    }

    pub fn setup_state(&self) -> SetupState {
        *self
            .setup_state
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    pub fn setup_state_handle(&self) -> Arc<(Mutex<SetupState>, Condvar)> {
        Arc::clone(&self.setup_state)
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    pub fn common_gui_flags(&self) -> u32 {
        self.common_gui_flags
    }

    pub fn is_window_enabled(&self) -> bool {
        self.window_enabled
    }

    pub fn dcomp_device(&self) -> Option<&Arc<Mutex<DCompDevice>>> {
        self.dcomp_device.as_ref()
    }

    pub fn root_visual(&self) -> Option<VisualId> {
        self.root_visual
    }

    pub fn video_visual(&self) -> Option<VisualId> {
        self.video_visual
    }

    pub fn ui_visual(&self) -> Option<VisualId> {
        self.ui_visual
    }

    pub fn acrylic_surface(&self) -> Option<&AcrylicSurfaceHandle> {
        self.acrylic_surface.as_ref()
    }

    pub fn main_ctx(&self) -> Option<&MainCtxState> {
        self.main_ctx.as_ref()
    }

    /// Mirrors `CompositorDirectComposition::init()`.
    pub fn init(&mut self, probe: &DCompInitProbe) -> bool {
        if !probe.has_d3d11_or_d3d12_support {
            self.warnings.push(
                "compositor_dcomp was not built with D3D11 or D3D12 headers. It will not work."
                    .to_string(),
            );
            return false;
        }

        if probe.platform_name != "windows" && probe.platform_name != "direct2d" {
            return false;
        }

        if let Some(ref backend) = probe.env_qt_quick_backend {
            if !backend.is_empty() && backend != "rhi" {
                return false;
            }
        } else if let Some(ref backend) = probe.scene_graph_backend {
            if !backend.is_empty() && backend != "rhi" {
                return false;
            }
        }

        if probe.graphics_api != GraphicsApi::Direct3D11
            && probe.graphics_api != GraphicsApi::Direct3D12
        {
            return false;
        }

        if probe.qt_d3d_no_flip != 0 {
            // Qt does not use Direct Composition with the legacy swapchain model.
            return false;
        }

        if !probe.dcomp_dll_create_device_ok {
            self.warnings.push(
                "Can not create DCompositionDevice. CompositorDirectComposition will not work."
                    .to_string(),
            );
            return false;
        }

        true
    }

    /// Mirrors `CompositorDirectComposition::makeMainInterface(...)`.
    pub fn make_main_interface(
        &mut self,
        main_ctx: MainCtxState,
        rhi_context: Option<RhiSwapChainContext>,
        no_redirection_surface: bool,
        about_to_show_cb: Option<&mut dyn FnMut(&mut QuickViewState)>,
    ) -> VlcResult<()> {
        self.main_ctx = Some(main_ctx);

        let mut qv = QuickViewState {
            resize_mode: QuickViewResizeMode::SizeRootObjectToView,
            color: WindowColor::Transparent,
            event_filter_installed: true,
            frame_swapped_connected: true,
            scene_graph_error_connected: true,
            no_redirection_surface,
            visible: false,
            source_url: "qrc:///MainInterface.qml".to_string(),
            active_focus_item: None,
            rhi_context,
        };

        self.common_gui_flags =
            compositor_flags::CAN_SHOW_PIP | compositor_flags::HAS_ACRYLIC;
        self.common_gui_active = true;
        self.interface_window_handler_active = true;

        if let Some(cb) = about_to_show_cb {
            cb(&mut qv);
        }

        qv.visible = true;
        self.quick_view = Some(qv);
        Ok(())
    }

    /// Mirrors the `QQuickWindow::frameSwapped` slot invoking `setup()`.
    pub fn on_frame_swapped(&mut self) -> bool {
        let connected = self
            .quick_view
            .as_ref()
            .is_some_and(|qv| qv.frame_swapped_connected);
        if !connected {
            return false;
        }
        if let Some(qv) = self.quick_view.as_mut() {
            qv.frame_swapped_connected = false;
        }
        if !self.setup() {
            if let Some(ctx) = self.main_ctx.as_mut() {
                ctx.ask_to_quit();
            }
            return false;
        }
        true
    }

    /// Mirrors the `QQuickWindow::sceneGraphError` handler.
    pub fn on_scene_graph_error(&mut self, error_code: u32, message: &str) {
        self.warnings.push(format!(
            "CompositorDComp: Scene Graph Error: {error_code}, Message: {message}"
        ));
        {
            let (lock, cond) = &*self.setup_state;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            *state = SetupState::Fail;
            cond.notify_all();
        }
        if let Some(ctx) = self.main_ctx.as_mut() {
            ctx.ask_to_quit();
        }
    }

    /// Mirrors `CompositorDirectComposition::setup()`.
    pub fn setup(&mut self) -> bool {
        let (lock, cond) = &*self.setup_state;
        let mut state_guard = lock.lock().unwrap_or_else(|e| e.into_inner());

        match *state_guard {
            SetupState::Fail => return false,
            SetupState::Success => return true,
            SetupState::Uninitialized => {}
        }

        let Some(qv) = self.quick_view.as_ref() else {
            *state_guard = SetupState::Fail;
            cond.notify_all();
            return false;
        };
        let Some(rhi) = qv.rhi_context.as_ref() else {
            *state_guard = SetupState::Fail;
            cond.notify_all();
            return false;
        };
        if rhi.backend != GraphicsApi::Direct3D11 && rhi.backend != GraphicsApi::Direct3D12 {
            *state_guard = SetupState::Fail;
            cond.notify_all();
            return false;
        }

        let device_arc = Arc::clone(&rhi.device);
        let ui_visual = rhi.ui_visual;
        let root_visual = {
            let mut dev = device_arc.lock().unwrap_or_else(|e| e.into_inner());
            let root = dev.create_visual();
            dev.target.set_root(Some(root));
            if dev.add_visual_to(root, ui_visual, false, None).is_err() {
                *state_guard = SetupState::Fail;
                cond.notify_all();
                return false;
            }
            root
        };

        self.dcomp_device = Some(Arc::clone(&device_arc));
        self.root_visual = Some(root_visual);
        self.ui_visual = Some(ui_visual);

        *state_guard = SetupState::Success;
        cond.notify_all();
        drop(state_guard);

        device_arc.lock().unwrap_or_else(|e| e.into_inner()).commit();

        if let Some(ctx) = self.main_ctx.as_ref() {
            if !ctx.has_acrylic_surface
                && ctx.qt_backdrop_blur
                && self.dcomp_device.is_some()
                && self.quick_view.is_some()
            {
                self.acrylic_surface = Some(AcrylicSurfaceHandle { active: true });
            }
        }

        true
    }

    /// Mirrors `CompositorDirectComposition::cleanup()`.
    pub fn cleanup(&mut self) {
        self.video_visual = None;
        self.acrylic_surface = None;

        if let (Some(dev_arc), Some(root), Some(ui)) = (
            self.dcomp_device.as_ref(),
            self.root_visual,
            self.ui_visual,
        ) {
            let mut dev = dev_arc.lock().unwrap_or_else(|e| e.into_inner());
            let _ = dev.remove_visual_from(root, ui);
        }

        self.root_visual = None;
        self.dcomp_device = None;
        self.ui_visual = None;
    }

    /// Mirrors `CompositorDirectComposition::windowEnable(const vlc_window_cfg_t *)`.
    pub fn window_enable(&mut self, _cfg: &VlcWindowCfg) -> i32 {
        let (Some(dev_arc), Some(root), Some(video), Some(ui)) = (
            self.dcomp_device.as_ref(),
            self.root_visual,
            self.video_visual,
            self.ui_visual,
        ) else {
            return VLC_EGENERIC;
        };

        self.window_enabled = true;
        let mut dev = dev_arc.lock().unwrap_or_else(|e| e.into_inner());
        let res = dev.add_visual_to(root, video, false, Some(ui));
        dev.commit();

        if res.is_ok() {
            VLC_SUCCESS
        } else {
            VLC_EGENERIC
        }
    }

    /// Mirrors `CompositorDirectComposition::windowDisable()`.
    pub fn window_disable(&mut self) -> VlcResult<()> {
        let (Some(dev_arc), Some(root), Some(video)) = (
            self.dcomp_device.as_ref(),
            self.root_visual,
            self.video_visual,
        ) else {
            return Err(VlcError::Generic(
                "DComp resources unavailable for windowDisable".to_string(),
            ));
        };

        self.window_enabled = false;
        let mut dev = dev_arc.lock().unwrap_or_else(|e| e.into_inner());
        dev.remove_visual_from(root, video)?;
        dev.commit();
        Ok(())
    }

    /// Mirrors `CompositorDirectComposition::windowDestroy()`.
    pub fn window_destroy(&mut self, wnd: Option<&VlcWindow>) {
        self.video_visual = None;
        self.window_enabled = false;
        if let (Some(cb), Some(window)) = (self.vout_destroy_cb, wnd) {
            cb(window);
        }
        self.bound_wnd_id = None;
        self.vout_destroy_cb = None;
    }

    /// Mirrors `CompositorDirectComposition::onSurfacePositionChanged(const QPointF&)`.
    pub fn on_surface_position_changed(&mut self, position: PointF) -> VlcResult<()> {
        let (Some(dev_arc), Some(video_id)) = (self.dcomp_device.as_ref(), self.video_visual)
        else {
            return Err(VlcError::Generic(
                "video visual or dcomp device missing".to_string(),
            ));
        };
        let mut dev = dev_arc.lock().unwrap_or_else(|e| e.into_inner());
        let vis = dev
            .visual_mut(video_id)
            .ok_or_else(|| VlcError::NotFound("video visual missing from device".to_string()))?;
        vis.set_offset_x(position.x);
        vis.set_offset_y(position.y);
        // Commit is requested explicitly via `commit_surface()`.
        Ok(())
    }

    /// Mirrors `CompositorDirectComposition::onSurfaceSizeChanged(const QSizeF&)`.
    pub fn on_surface_size_changed(&mut self, _size: SizeF) {
        // N/A in upstream DirectComposition compositor.
    }

    /// Mirrors `CompositorDirectComposition::destroyMainInterface()`.
    pub fn destroy_main_interface(&mut self) {
        if self.video_visual.is_some() {
            self.errors
                .push("video surface still active while destroying main interface".to_string());
        }

        self.cleanup();
        self.quick_view = None;
        self.main_ctx = None;
        self.common_gui_active = false;
    }

    /// Mirrors `CompositorDirectComposition::unloadGUI()`.
    pub fn unload_gui(&mut self) {
        self.acrylic_surface = None;
        self.interface_window_handler_active = false;

        {
            let (lock, cond) = &*self.setup_state;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(qv) = self.quick_view.as_mut() {
                qv.frame_swapped_connected = false;
            }
            *state = SetupState::Fail;
            cond.notify_all();
        }

        if let Some(qv) = self.quick_view.as_mut() {
            qv.source_url.clear();
        }
        self.common_gui_active = false;
    }

    /// Mirrors `CompositorDirectComposition::setupVoutWindow(...)` with a bounded wait timeout
    /// to avoid deadlocks if setup has not yet been signaled.
    pub fn setup_vout_window_with_timeout(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
        timeout: Duration,
    ) -> bool {
        if self.bound_wnd_id.is_some() {
            return false;
        }

        {
            let (lock, cond) = &*self.setup_state;
            let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
            while *state == SetupState::Uninitialized {
                let (next_state, wait_res) = cond
                    .wait_timeout(state, timeout)
                    .unwrap_or_else(|e| e.into_inner());
                state = next_state;
                if wait_res.timed_out() && *state == SetupState::Uninitialized {
                    return false;
                }
            }
            if *state != SetupState::Success {
                return false;
            }
        }

        let Some(dev_arc) = self.dcomp_device.as_ref() else {
            return false;
        };
        let video_visual = dev_arc.lock().unwrap_or_else(|e| e.into_inner()).create_visual();

        self.video_visual = Some(video_visual);
        self.bound_wnd_id = Some(wnd.id);
        self.vout_destroy_cb = destroy_cb;

        wnd.window_type = VlcWindowType::DComp;
        wnd.dcomp_device = Some(Arc::clone(dev_arc));
        wnd.dcomp_visual = Some(video_visual);

        true
    }

    /// Convenience non-blocking check matching `setupVoutWindow` when setup already ran.
    pub fn setup_vout_window(
        &mut self,
        wnd: &mut VlcWindow,
        destroy_cb: Option<VoutDestroyCb>,
    ) -> bool {
        self.setup_vout_window_with_timeout(wnd, destroy_cb, Duration::from_millis(0))
    }

    /// Mirrors `CompositorDirectComposition::interfaceMainWindow() const`.
    pub fn interface_main_window(&self) -> Option<&QuickViewState> {
        self.quick_view.as_ref()
    }

    /// Mirrors `CompositorDirectComposition::addVisual(IDCompositionVisual *visual)`.
    pub fn add_visual(&mut self, visual: VisualId) -> VlcResult<()> {
        let (Some(dev_arc), Some(root)) = (self.dcomp_device.as_ref(), self.root_visual) else {
            return Err(VlcError::Generic(
                "root visual or dcomp device missing".to_string(),
            ));
        };
        let mut dev = dev_arc.lock().unwrap_or_else(|e| e.into_inner());
        if let Err(err) = dev.add_visual_to(root, visual, true, None) {
            self.errors.push(format!("failed to add visual: {err}"));
            dev.commit();
            return Err(err);
        }
        dev.commit();
        Ok(())
    }

    /// Mirrors `CompositorDirectComposition::removeVisual(IDCompositionVisual *visual)`.
    pub fn remove_visual(&mut self, visual: VisualId) -> VlcResult<()> {
        let (Some(dev_arc), Some(root)) = (self.dcomp_device.as_ref(), self.root_visual) else {
            return Err(VlcError::Generic(
                "root visual or dcomp device missing".to_string(),
            ));
        };
        let mut dev = dev_arc.lock().unwrap_or_else(|e| e.into_inner());
        if let Err(err) = dev.remove_visual_from(root, visual) {
            self.errors.push(format!("failed to remove visual: {err}"));
            dev.commit();
            return Err(err);
        }
        dev.commit();
        Ok(())
    }

    /// Mirrors `CompositorDirectComposition::activeFocusItem() const`.
    pub fn active_focus_item(&self) -> Option<u64> {
        self.quick_view
            .as_ref()
            .and_then(|qv| qv.active_focus_item)
    }

    /// Mirrors `CompositorDirectComposition::eventFilter(QObject *watched, QEvent *event)`.
    pub fn event_filter(&mut self, watched_is_quick_view: bool, event: PlatformEvent) -> bool {
        if matches!(
            event,
            PlatformEvent::PlatformSurface(PlatformSurfaceEventType::SurfaceAboutToBeDestroyed)
        ) && watched_is_quick_view
            && self.quick_view.is_some()
        {
            self.cleanup();
        }
        false
    }

    /// Mirrors `CompositorDirectComposition::commitSurface()`.
    pub fn commit_surface(&mut self) -> VlcResult<()> {
        let dev_arc = self
            .dcomp_device
            .as_ref()
            .ok_or_else(|| VlcError::Generic("dcomp device not initialized".to_string()))?;
        dev_arc.lock().unwrap_or_else(|e| e.into_inner()).commit();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_probe_rejects_non_dcomp_configurations_and_accepts_d3d11_d3d12() {
        let mut comp = CompositorDirectComposition::new();

        // Valid D3D11 on Windows
        assert!(comp.init(&DCompInitProbe::default()));

        // Valid D3D12 on direct2d
        let d3d12 = DCompInitProbe {
            platform_name: "direct2d".to_string(),
            graphics_api: GraphicsApi::Direct3D12,
            env_qt_quick_backend: Some("rhi".to_string()),
            ..DCompInitProbe::default()
        };
        assert!(comp.init(&d3d12));

        // Legacy swapchain flag disables DComp
        let no_flip = DCompInitProbe {
            qt_d3d_no_flip: 1,
            ..DCompInitProbe::default()
        };
        assert!(!comp.init(&no_flip));

        // Non-RHI backend disables DComp
        let software = DCompInitProbe {
            env_qt_quick_backend: Some("software".to_string()),
            ..DCompInitProbe::default()
        };
        assert!(!comp.init(&software));

        // Missing dcomp.dll creation logs warning and returns false
        let no_dll = DCompInitProbe {
            dcomp_dll_create_device_ok: false,
            ..DCompInitProbe::default()
        };
        assert!(!comp.init(&no_dll));
        assert!(!comp.warnings().is_empty());
    }

    #[test]
    fn full_lifecycle_setup_vout_visual_z_order_and_cleanup() {
        let mut comp = CompositorDirectComposition::new();
        assert_eq!(
            comp.compositor_type(),
            CompositorType::DirectCompositionCompositor
        );
        assert!(comp.can_do_threaded_surface_updates());
        assert!(comp.supports_fractional_positioning());
        assert!(comp.can_do_combined_surface_updates());

        let rhi = RhiSwapChainContext::new(GraphicsApi::Direct3D11).unwrap();
        let main_ctx = MainCtxState {
            has_acrylic_surface: false,
            qt_backdrop_blur: true,
            quit_requested: false,
        };
        comp.make_main_interface(main_ctx, Some(rhi), true, None)
            .unwrap();
        assert_eq!(
            comp.common_gui_flags(),
            compositor_flags::CAN_SHOW_PIP | compositor_flags::HAS_ACRYLIC
        );
        assert!(comp.interface_main_window().unwrap().visible);

        // Frame swap triggers setup()
        assert!(comp.on_frame_swapped());
        assert_eq!(comp.setup_state(), SetupState::Success);
        assert!(comp.acrylic_surface().is_some());

        // Setup vout window binds DComp device and video visual
        let mut wnd = VlcWindow::new(42);
        assert!(comp.setup_vout_window(&mut wnd, None));
        assert_eq!(wnd.window_type, VlcWindowType::DComp);
        let video_id = wnd.dcomp_visual.unwrap();
        let ui_id = comp.ui_visual().unwrap();
        let root_id = comp.root_visual().unwrap();

        // Enable window inserts video_visual below ui_visual
        assert_eq!(comp.window_enable(&VlcWindowCfg::default()), VLC_SUCCESS);
        assert!(comp.is_window_enabled());

        // Add an overlay visual above everything
        let overlay_id = comp
            .dcomp_device()
            .unwrap()
            .lock()
            .unwrap()
            .create_visual();
        comp.add_visual(overlay_id).unwrap();

        {
            let dev = comp.dcomp_device().unwrap().lock().unwrap();
            let root = dev.visual(root_id).unwrap();
            assert_eq!(root.children, vec![video_id, ui_id, overlay_id]);
        }

        // Update fractional position and commit explicitly
        comp.on_surface_position_changed(PointF::new(12.5, 24.25))
            .unwrap();
        comp.commit_surface().unwrap();
        {
            let dev = comp.dcomp_device().unwrap().lock().unwrap();
            let v = dev.visual(video_id).unwrap();
            assert!((v.offset_x - 12.5).abs() < f32::EPSILON);
            assert!((v.offset_y - 24.25).abs() < f32::EPSILON);
        }

        // Remove overlay, disable window, destroy window & main interface
        comp.remove_visual(overlay_id).unwrap();
        comp.window_disable().unwrap();
        comp.window_destroy(Some(&wnd));
        comp.destroy_main_interface();
        assert!(comp.dcomp_device().is_none());
        assert!(comp.ui_visual().is_none());
        assert!(comp.root_visual().is_none());
    }

    #[test]
    fn scene_graph_error_and_unload_gui_fail_setup_and_request_quit() {
        let mut comp = CompositorDirectComposition::new();
        let rhi = RhiSwapChainContext::new(GraphicsApi::Direct3D12).unwrap();
        comp.make_main_interface(MainCtxState::default(), Some(rhi), true, None)
            .unwrap();

        comp.on_scene_graph_error(7, "device lost");
        assert_eq!(comp.setup_state(), SetupState::Fail);
        assert!(comp.main_ctx().unwrap().quit_requested);

        let mut wnd = VlcWindow::new(1);
        assert!(!comp.setup_vout_window(&mut wnd, None));

        comp.unload_gui();
        assert!(comp.interface_main_window().unwrap().source_url.is_empty());
    }

    #[test]
    fn platform_surface_about_to_be_destroyed_runs_cleanup() {
        let mut comp = CompositorDirectComposition::new();
        let rhi = RhiSwapChainContext::new(GraphicsApi::Direct3D11).unwrap();
        comp.make_main_interface(MainCtxState::default(), Some(rhi), true, None)
            .unwrap();
        assert!(comp.on_frame_swapped());
        assert!(comp.dcomp_device().is_some());

        let handled = comp.event_filter(
            true,
            PlatformEvent::PlatformSurface(PlatformSurfaceEventType::SurfaceAboutToBeDestroyed),
        );
        assert!(!handled);
        assert!(comp.dcomp_device().is_none());
        assert!(comp.root_visual().is_none());
    }
}
