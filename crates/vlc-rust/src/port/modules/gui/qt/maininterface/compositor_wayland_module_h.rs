//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_wayland_module.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/maininterface/compositor_wayland_module.h`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (compatible with upstream VLC module licensing)
//!
//! Defines the Qt Wayland compositor module interface (`qtwayland_t` / [`QtWayland`]),
//! window/surface lifecycle callbacks (`QtWaylandOps`), and compositor entry point
//! (`OpenCompositor` / [`open_compositor`]).

use crate::prelude::*;
use std::any::Any;

/// Opaque Wayland display handle (`wl_display *` equivalent in safe Rust).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WaylandDisplayHandle(pub u64);

impl WaylandDisplayHandle {
    /// Creates a new display handle if the identifier is non-zero.
    pub fn new(id: u64) -> VlcResult<Self> {
        if id == 0 {
            Err(VlcError::InvalidArg("wayland display handle must be non-zero".into()))
        } else {
            Ok(Self(id))
        }
    }
}

/// Opaque Wayland surface handle (`wl_surface *` equivalent in safe Rust).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WaylandSurfaceHandle(pub u64);

impl WaylandSurfaceHandle {
    /// Creates a new surface handle if the identifier is non-zero.
    pub fn new(id: u64) -> VlcResult<Self> {
        if id == 0 {
            Err(VlcError::InvalidArg("wayland surface handle must be non-zero".into()))
        } else {
            Ok(Self(id))
        }
    }
}

/// Lightweight safe representation of VLC's `struct vlc_object_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcObject {
    pub id: u64,
    pub type_name: String,
    pub name: Option<String>,
    pub meta: VlcMeta,
}

impl Default for VlcObject {
    fn default() -> Self {
        Self {
            id: 1,
            type_name: String::from("qtwayland"),
            name: None,
            meta: VlcMeta::new(),
        }
    }
}

impl VlcObject {
    /// Creates a new VLC object descriptor.
    pub fn new(id: u64, type_name: impl Into<String>) -> Self {
        Self {
            id,
            type_name: type_name.into(),
            name: None,
            meta: VlcMeta::new(),
        }
    }
}

/// Lightweight safe representation of VLC's `module_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcModule {
    pub name: String,
    pub capability: String,
    pub score: i32,
}

impl VlcModule {
    /// Creates a module descriptor for the Wayland compositor plugin.
    pub fn new(name: impl Into<String>, capability: impl Into<String>, score: i32) -> Self {
        Self {
            name: name.into(),
            capability: capability.into(),
            score,
        }
    }
}

/// Window configuration mirroring `vlc_window_cfg_t` from `<vlc_window.h>`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

impl Default for VlcWindowCfg {
    fn default() -> Self {
        Self {
            is_fullscreen: false,
            is_decorated: true,
            width: 0,
            height: 0,
        }
    }
}

/// Minimal safe representation of `vlc_window_t` from `<vlc_window.h>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcWindow {
    pub id: u64,
    pub title: String,
    pub cfg: VlcWindowCfg,
    pub wayland_surface: Option<WaylandSurfaceHandle>,
    pub active: bool,
}

impl VlcWindow {
    /// Creates a new `VlcWindow` with default configuration.
    pub fn new(id: u64, title: impl Into<String>) -> Self {
        Self {
            id,
            title: title.into(),
            cfg: VlcWindowCfg::default(),
            wayland_surface: None,
            active: false,
        }
    }
}

/// Lifecycle state tracked by the Wayland compositor module (`p_sys` equivalent).
#[derive(Debug, Clone, PartialEq)]
pub struct QtWaylandState {
    pub initialized: bool,
    pub closed: bool,
    pub display: Option<WaylandDisplayHandle>,
    pub interface_surface: Option<WaylandSurfaceHandle>,
    pub vout_window_id: Option<u64>,
    pub enabled: bool,
    pub x: i32,
    pub y: i32,
    pub width: usize,
    pub height: usize,
    pub scale: f64,
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub pending_commit: bool,
    pub commit_count: u64,
}

impl Default for QtWaylandState {
    fn default() -> Self {
        Self {
            initialized: false,
            closed: false,
            display: None,
            interface_surface: None,
            vout_window_id: None,
            enabled: false,
            x: 0,
            y: 0,
            width: 0,
            height: 0,
            scale: 1.0,
            is_fullscreen: false,
            is_decorated: true,
            pending_commit: false,
            commit_count: 0,
        }
    }
}

/// Operations table mirroring the function pointers on `struct qtwayland_t`.
pub trait QtWaylandOps {
    /// Initializes the Wayland compositor against a display connection (`init`).
    fn init(&mut self, display: WaylandDisplayHandle) -> bool;

    /// Binds the Qt interface video surface and initial DPI scale (`setupInterface`).
    fn setup_interface(&mut self, video_surface: WaylandSurfaceHandle, scale: f64) -> VlcResult<()>;

    /// Configures a video output window for Wayland sub-surface embedding (`setupVoutWindow`).
    fn setup_vout_window(&mut self, wnd: &mut VlcWindow) -> VlcResult<()>;

    /// Detaches and cleans up the active video output window (`teardownVoutWindow`).
    fn teardown_vout_window(&mut self);

    /// Enables the video surface with the provided window configuration (`enable`).
    fn enable(&mut self, cfg: &VlcWindowCfg);

    /// Disables the active video surface (`disable`).
    fn disable(&mut self);

    /// Moves the video surface to `(x, y)` and optionally commits (`move`).
    fn move_surface(&mut self, x: i32, y: i32, commit_surface: bool);

    /// Resizes the video surface to `(width, height)` and optionally commits (`resize`).
    fn resize(&mut self, width: usize, height: usize, commit_surface: bool);

    /// Updates the surface scale factor and optionally commits (`rescale`).
    fn rescale(&mut self, scale: f64, commit_surface: bool);

    /// Commits pending Wayland surface state (`commitSurface`).
    fn commit_surface(&mut self);

    /// Closes the compositor and releases associated Wayland resources (`close`).
    fn close(&mut self);
}

/// Rust counterpart of `struct qtwayland_t` in `compositor_wayland_module.h`.
#[derive(Debug)]
pub struct QtWayland {
    /// Equivalent of `struct vlc_object_t obj`.
    pub obj: VlcObject,
    /// Equivalent of `module_t* p_module`.
    pub module: Option<VlcModule>,
    /// Typed state tracking display/surface/window geometry (`p_sys` core state).
    pub state: QtWaylandState,
    /// Optional opaque module-private extension payload (`void* p_sys`).
    pub sys: Option<Box<dyn Any + Send + Sync>>,
}

impl Default for QtWayland {
    fn default() -> Self {
        Self::new(VlcObject::default())
    }
}

impl QtWayland {
    /// Constructs a new uninitialized `QtWayland` compositor instance.
    pub fn new(obj: VlcObject) -> Self {
        Self {
            obj,
            module: None,
            state: QtWaylandState::default(),
            sys: None,
        }
    }

    /// Attaches a typed private state payload (`p_sys`).
    pub fn set_sys<T: Any + Send + Sync>(&mut self, payload: T) {
        self.sys = Some(Box::new(payload));
    }

    /// Downcasts the private state payload (`p_sys`) immutably.
    pub fn sys_ref<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.sys.as_deref().and_then(|b| b.downcast_ref::<T>())
    }

    /// Downcasts the private state payload (`p_sys`) mutably.
    pub fn sys_mut<T: Any + Send + Sync>(&mut self) -> Option<&mut T> {
        self.sys.as_deref_mut().and_then(|b| b.downcast_mut::<T>())
    }
}

impl QtWaylandOps for QtWayland {
    fn init(&mut self, display: WaylandDisplayHandle) -> bool {
        if self.state.closed || display.0 == 0 {
            return false;
        }
        self.state.display = Some(display);
        self.state.initialized = true;
        true
    }

    fn setup_interface(&mut self, video_surface: WaylandSurfaceHandle, scale: f64) -> VlcResult<()> {
        if !self.state.initialized || self.state.closed {
            return Err(VlcError::Generic("wayland compositor is not initialized".into()));
        }
        if video_surface.0 == 0 {
            return Err(VlcError::InvalidArg("video_surface handle must be non-zero".into()));
        }
        if !scale.is_finite() || scale <= 0.0 {
            return Err(VlcError::InvalidArg("scale must be a positive finite number".into()));
        }
        self.state.interface_surface = Some(video_surface);
        self.state.scale = scale;
        self.state.pending_commit = true;
        Ok(())
    }

    fn setup_vout_window(&mut self, wnd: &mut VlcWindow) -> VlcResult<()> {
        if !self.state.initialized || self.state.closed {
            return Err(VlcError::Generic("wayland compositor is not initialized".into()));
        }
        let surface = self.state.interface_surface.ok_or_else(|| {
            VlcError::Generic("interface surface must be set up before vout window".into())
        })?;
        wnd.wayland_surface = Some(surface);
        wnd.active = true;
        self.state.vout_window_id = Some(wnd.id);
        self.state.width = wnd.cfg.width as usize;
        self.state.height = wnd.cfg.height as usize;
        self.state.is_fullscreen = wnd.cfg.is_fullscreen;
        self.state.is_decorated = wnd.cfg.is_decorated;
        Ok(())
    }

    fn teardown_vout_window(&mut self) {
        self.state.vout_window_id = None;
        self.state.enabled = false;
        self.state.pending_commit = true;
    }

    fn enable(&mut self, cfg: &VlcWindowCfg) {
        if !self.state.initialized || self.state.closed {
            return;
        }
        self.state.enabled = true;
        self.state.is_fullscreen = cfg.is_fullscreen;
        self.state.is_decorated = cfg.is_decorated;
        self.state.width = cfg.width as usize;
        self.state.height = cfg.height as usize;
        self.state.pending_commit = true;
    }

    fn disable(&mut self) {
        if !self.state.initialized || self.state.closed {
            return;
        }
        self.state.enabled = false;
        self.state.pending_commit = true;
    }

    fn move_surface(&mut self, x: i32, y: i32, commit_surface: bool) {
        if !self.state.initialized || self.state.closed {
            return;
        }
        self.state.x = x;
        self.state.y = y;
        self.state.pending_commit = true;
        if commit_surface {
            self.commit_surface();
        }
    }

    fn resize(&mut self, width: usize, height: usize, commit_surface: bool) {
        if !self.state.initialized || self.state.closed {
            return;
        }
        self.state.width = width;
        self.state.height = height;
        self.state.pending_commit = true;
        if commit_surface {
            self.commit_surface();
        }
    }

    fn rescale(&mut self, scale: f64, commit_surface: bool) {
        if !self.state.initialized || self.state.closed || !scale.is_finite() || scale <= 0.0 {
            return;
        }
        self.state.scale = scale;
        self.state.pending_commit = true;
        if commit_surface {
            self.commit_surface();
        }
    }

    fn commit_surface(&mut self) {
        if !self.state.initialized || self.state.closed {
            return;
        }
        self.state.pending_commit = false;
        self.state.commit_count = self.state.commit_count.saturating_add(1);
    }

    fn close(&mut self) {
        self.state.enabled = false;
        self.state.vout_window_id = None;
        self.state.interface_surface = None;
        self.state.display = None;
        self.state.pending_commit = false;
        self.state.initialized = false;
        self.state.closed = true;
        self.sys = None;
    }
}

/// Entry point mirroring `int OpenCompositor(vlc_object_t* p_this);`.
///
/// Validates the passed VLC object and returns a ready-to-initialize [`QtWayland`]
/// instance bound to the `qtwayland` compositor capability.
pub fn open_compositor(p_this: &mut VlcObject) -> VlcResult<QtWayland> {
    if p_this.id == 0 {
        return Err(VlcError::NoObj);
    }
    let mut compositor = QtWayland::new(p_this.clone());
    compositor.module = Some(VlcModule::new("qtwayland", "qt-compositor-wayland", 10));
    Ok(compositor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_compositor_requires_valid_object_and_binds_module() {
        let mut invalid = VlcObject::new(0, "qt");
        assert_eq!(open_compositor(&mut invalid).unwrap_err(), VlcError::NoObj);

        let mut valid = VlcObject::new(42, "qt");
        let comp = open_compositor(&mut valid).expect("valid object should open compositor");
        assert_eq!(comp.obj.id, 42);
        assert_eq!(
            comp.module.as_ref().map(|m| m.name.as_str()),
            Some("qtwayland")
        );
        assert!(!comp.state.initialized);
    }

    #[test]
    fn wayland_lifecycle_and_geometry_commits() {
        let mut obj = VlcObject::new(7, "qt");
        let mut comp = open_compositor(&mut obj).unwrap();

        let display = WaylandDisplayHandle::new(100).unwrap();
        let surface = WaylandSurfaceHandle::new(200).unwrap();

        assert!(comp.init(display));
        comp.setup_interface(surface, 1.5).unwrap();
        assert!(comp.state.pending_commit);
        assert_eq!(comp.state.scale, 1.5);

        let mut wnd = VlcWindow::new(9, "Video");
        wnd.cfg = VlcWindowCfg {
            is_fullscreen: false,
            is_decorated: true,
            width: 1280,
            height: 720,
        };
        comp.setup_vout_window(&mut wnd).unwrap();
        assert!(wnd.active);
        assert_eq!(wnd.wayland_surface, Some(surface));
        assert_eq!(comp.state.vout_window_id, Some(9));

        comp.enable(&wnd.cfg);
        assert!(comp.state.enabled);

        comp.move_surface(10, 20, false);
        assert!(comp.state.pending_commit);
        assert_eq!(comp.state.commit_count, 0);

        comp.resize(1920, 1080, true);
        assert!(!comp.state.pending_commit);
        assert_eq!(comp.state.commit_count, 1);
        assert_eq!((comp.state.x, comp.state.y), (10, 20));
        assert_eq!((comp.state.width, comp.state.height), (1920, 1080));

        comp.rescale(2.0, true);
        assert_eq!(comp.state.scale, 2.0);
        assert_eq!(comp.state.commit_count, 2);

        comp.disable();
        assert!(!comp.state.enabled);
        comp.teardown_vout_window();
        assert_eq!(comp.state.vout_window_id, None);

        comp.close();
        assert!(comp.state.closed);
        assert!(!comp.state.initialized);
        assert!(!comp.init(display));
    }

    #[test]
    fn setup_interface_validates_scale_and_handles() {
        assert!(WaylandDisplayHandle::new(0).is_err());
        assert!(WaylandSurfaceHandle::new(0).is_err());

        let mut comp = QtWayland::default();
        let surface = WaylandSurfaceHandle::new(1).unwrap();
        assert!(comp.setup_interface(surface, 1.0).is_err());

        assert!(comp.init(WaylandDisplayHandle::new(1).unwrap()));
        assert!(comp.setup_interface(surface, 0.0).is_err());
        assert!(comp.setup_interface(surface, f64::NAN).is_err());
        assert!(comp.setup_interface(surface, -1.0).is_err());
    }
}
