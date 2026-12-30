//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/maininterface/compositor_wayland_module.c`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/maininterface/compositor_wayland_module.c` (and paired header
//!   `modules/gui/qt/maininterface/compositor_wayland_module.h`)
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (project-wide VLC provenance: LGPL-2.1-or-later / GPL-2.0-or-later)
//!
//! Implements the Qt Wayland video compositor subsurface lifecycle: registry global
//! binding (`wl_compositor`, `wl_subcompositor`, optional `wp_viewporter`), input-less
//! video surface creation, subsurface placement below the Qt interface surface,
//! desynchronized subsurface commits, positioning, viewport sizing, and integer/fractional
//! HiDPI scaling.

use crate::prelude::*;

/// Wayland global interface name for the core compositor.
pub const WL_COMPOSITOR_INTERFACE: &str = "wl_compositor";
/// Wayland global interface name for the subcompositor.
pub const WL_SUBCOMPOSITOR_INTERFACE: &str = "wl_subcompositor";
/// Wayland global interface name for the viewporter protocol (`wp_viewporter`).
pub const WP_VIEWPORTER_INTERFACE: &str = "wp_viewporter";

/// Minimum `wl_compositor` interface version required for `wl_surface_set_buffer_scale`.
pub const MIN_COMPOSITOR_BUFFER_SCALE_VERSION: u32 = 3;

/// Opaque handle to a Wayland `wl_display`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlDisplay(pub u64);

/// Opaque handle to a Wayland `wl_event_queue`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlEventQueue(pub u64);

/// Opaque handle to a Wayland `wl_proxy` wrapper.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlProxy(pub u64);

/// Opaque handle to a Wayland `wl_registry`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlRegistry(pub u64);

/// Opaque handle to a Wayland `wl_compositor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlCompositor(pub u64);

/// Opaque handle to a Wayland `wl_subcompositor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlSubcompositor(pub u64);

/// Opaque handle to a Wayland `wl_surface`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlSurface(pub u64);

/// Opaque handle to a Wayland `wl_subsurface`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlSubsurface(pub u64);

/// Opaque handle to a Wayland `wl_region`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlRegion(pub u64);

/// Opaque handle to a Wayland `wp_viewporter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WpViewporter(pub u64);

/// Opaque handle to a Wayland `wp_viewport`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WpViewport(pub u64);

/// Advertised Wayland registry global entry passed to `registry_global_cb`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WaylandGlobal {
    pub id: u32,
    pub interface: String,
    pub version: u32,
}

/// Window backend type matching `vlc_window_type` (`VLC_WINDOW_TYPE_WAYLAND`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    Unknown,
    Wayland,
}

/// Minimal window configuration passed to `enable` (`vlc_window_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    pub is_fullscreen: bool,
    pub is_decorated: bool,
    pub width: u32,
    pub height: u32,
}

/// Minimal VLC video output window descriptor (`vlc_window_t`) populated by `setup_vout_window`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub handle_wl: Option<WlSurface>,
    pub display_wl: Option<WlDisplay>,
}

/// Diagnostic log level emitted by compositor operations (`msg_Err`, `msg_Dbg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Error,
}

/// Recorded diagnostic log message.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Safe Wayland protocol backend abstraction mirroring `wayland-client` and
/// `viewporter-client-protocol` calls used by `compositor_wayland_module.c`.
pub trait WaylandBackend {
    fn wl_display_connect(&mut self, name: Option<&str>) -> Option<WlDisplay>;
    fn wl_display_disconnect(&mut self, display: WlDisplay);
    fn wl_display_flush(&mut self, display: WlDisplay);
    fn wl_display_create_queue(&mut self, display: WlDisplay) -> WlEventQueue;
    fn wl_event_queue_destroy(&mut self, queue: WlEventQueue);

    fn wl_proxy_create_wrapper(&mut self, display: WlDisplay) -> WlProxy;
    fn wl_proxy_set_queue(&mut self, proxy: WlProxy, queue: WlEventQueue);
    fn wl_proxy_wrapper_destroy(&mut self, wrapper: WlProxy);

    fn wl_display_get_registry(&mut self, proxy_wrapper: WlProxy) -> WlRegistry;
    fn wl_registry_destroy(&mut self, registry: WlRegistry);
    fn wl_display_roundtrip_queue(
        &mut self,
        display: WlDisplay,
        queue: WlEventQueue,
    ) -> Vec<WaylandGlobal>;

    fn wl_registry_bind_compositor(
        &mut self,
        registry: WlRegistry,
        id: u32,
        version: u32,
    ) -> WlCompositor;
    fn wl_registry_bind_subcompositor(
        &mut self,
        registry: WlRegistry,
        id: u32,
        version: u32,
    ) -> WlSubcompositor;
    fn wl_registry_bind_viewporter(
        &mut self,
        registry: WlRegistry,
        id: u32,
        version: u32,
    ) -> WpViewporter;

    fn wl_compositor_destroy(&mut self, compositor: WlCompositor);
    fn wl_subcompositor_destroy(&mut self, subcompositor: WlSubcompositor);
    fn wp_viewporter_destroy(&mut self, viewporter: WpViewporter);

    fn wl_compositor_create_surface(&mut self, compositor: WlCompositor) -> Option<WlSurface>;
    fn wl_surface_destroy(&mut self, surface: WlSurface);
    fn wl_surface_commit(&mut self, surface: WlSurface);
    fn wl_surface_set_buffer_scale(&mut self, surface: WlSurface, scale: i32);
    fn wl_surface_set_input_region(&mut self, surface: WlSurface, region: WlRegion);

    fn wl_compositor_create_region(&mut self, compositor: WlCompositor) -> Option<WlRegion>;
    fn wl_region_add(&mut self, region: WlRegion, x: i32, y: i32, width: i32, height: i32);
    fn wl_region_destroy(&mut self, region: WlRegion);

    fn wl_subcompositor_get_subsurface(
        &mut self,
        subcompositor: WlSubcompositor,
        surface: WlSurface,
        parent: WlSurface,
    ) -> WlSubsurface;
    fn wl_subsurface_destroy(&mut self, subsurface: WlSubsurface);
    fn wl_subsurface_place_below(&mut self, subsurface: WlSubsurface, sibling: WlSurface);
    fn wl_subsurface_set_desync(&mut self, subsurface: WlSubsurface);
    fn wl_subsurface_set_position(&mut self, subsurface: WlSubsurface, x: i32, y: i32);

    fn wp_viewporter_get_viewport(
        &mut self,
        viewporter: WpViewporter,
        surface: WlSurface,
    ) -> WpViewport;
    fn wp_viewport_set_destination(&mut self, viewport: WpViewport, width: i32, height: i32);
    fn wp_viewport_destroy(&mut self, viewport: WpViewport);
}

/// Private state mirroring `qtwayland_priv_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct QtWaylandPriv {
    pub display: Option<WlDisplay>,
    pub queue: Option<WlEventQueue>,
    pub compositor: Option<WlCompositor>,
    pub subcompositor: Option<WlSubcompositor>,

    pub viewport: Option<WpViewport>,
    pub viewporter: Option<WpViewporter>,

    pub interface_surface: Option<WlSurface>,
    pub video_surface: Option<WlSurface>,
    pub video_subsurface: Option<WlSubsurface>,

    pub buffer_scale: i32,
    pub fractional_scale: bool,

    /// Stored target size, needed when fractional scale changes to update the viewport.
    pub width: i32,
    pub height: i32,

    /// Stored position, preserved across `disable`/`enable` when the subsurface role is recreated.
    pub x: i32,
    pub y: i32,

    pub compositor_interface_version: u32,
}

impl Default for QtWaylandPriv {
    fn default() -> Self {
        Self {
            display: None,
            queue: None,
            compositor: None,
            subcompositor: None,
            viewport: None,
            viewporter: None,
            interface_surface: None,
            video_surface: None,
            video_subsurface: None,
            buffer_scale: 0,
            fractional_scale: false,
            width: 0,
            height: 0,
            x: -1,
            y: -1,
            compositor_interface_version: 0,
        }
    }
}

/// Qt Wayland compositor instance mirroring `qtwayland_t` and its `p_sys` (`QtWaylandPriv`).
#[derive(Debug, Clone)]
pub struct QtWaylandCompositor {
    pub sys: QtWaylandPriv,
    /// Mirrors compile-time `QT_HAS_WAYLAND_FRACTIONAL_SCALING`.
    pub has_fractional_scaling_support: bool,
    /// Captured `msg_Dbg` / `msg_Err` diagnostics.
    pub logs: Vec<LogEntry>,
}

impl Default for QtWaylandCompositor {
    fn default() -> Self {
        Self::new(true)
    }
}

impl QtWaylandCompositor {
    /// Creates an uninitialized `QtWaylandCompositor` with default initial coordinates `(-1, -1)`.
    pub fn new(has_fractional_scaling_support: bool) -> Self {
        Self {
            sys: QtWaylandPriv::default(),
            has_fractional_scaling_support,
            logs: Vec::new(),
        }
    }

    fn log_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(LogEntry {
            level: LogLevel::Debug,
            message: msg.into(),
        });
    }

    fn log_err(&mut self, msg: impl Into<String>) {
        self.logs.push(LogEntry {
            level: LogLevel::Error,
            message: msg.into(),
        });
    }

    /// Mirrors `registry_global_cb`: binds `wl_subcompositor`, `wl_compositor`, and
    /// optionally `wp_viewporter`.
    pub fn registry_global_cb<B: WaylandBackend>(
        &mut self,
        backend: &mut B,
        registry: WlRegistry,
        id: u32,
        iface: &str,
        version: u32,
    ) {
        if iface == WL_SUBCOMPOSITOR_INTERFACE {
            self.sys.subcompositor =
                Some(backend.wl_registry_bind_subcompositor(registry, id, version));
        }
        if iface == WL_COMPOSITOR_INTERFACE {
            self.sys.compositor_interface_version = version;
            self.sys.compositor = Some(backend.wl_registry_bind_compositor(registry, id, version));
        }
        if self.has_fractional_scaling_support && iface == WP_VIEWPORTER_INTERFACE {
            self.sys.viewporter = Some(backend.wl_registry_bind_viewporter(registry, id, version));
        }
    }

    /// Mirrors `registry_global_remove_cb` (no-op in upstream).
    pub fn registry_global_remove_cb(&mut self, _registry: WlRegistry, _id: u32) {}

    /// Mirrors `SetSize`.
    pub fn set_size(&mut self, width: usize, height: usize) {
        self.sys.width = width as i32;
        self.sys.height = height as i32;
    }

    /// Mirrors `CommitSize`.
    pub fn commit_size<B: WaylandBackend>(
        &mut self,
        backend: &mut B,
        commit_surface: bool,
    ) -> bool {
        if !self.has_fractional_scaling_support {
            return false;
        }
        if self.sys.video_surface.is_none() {
            return false;
        }
        if let Some(viewport) = self.sys.viewport {
            // Non-positive size (except (-1, -1) pair) causes a Wayland protocol error.
            let valid_positive = self.sys.width > 0 && self.sys.height > 0;
            let valid_unset = self.sys.height == -1 && self.sys.width == -1;
            if !(valid_positive || valid_unset) {
                return false;
            }

            // width and height represent the final size after scaling is taken into account.
            backend.wp_viewport_set_destination(viewport, self.sys.width, self.sys.height);
            if commit_surface {
                self.commit_surface(backend);
            }
            return true;
        }

        false
    }

    /// Mirrors `SetScale`.
    pub fn set_scale(&mut self, scale: f64) {
        assert!(scale > 0.0, "scale must be strictly positive");
        self.sys.buffer_scale = scale.ceil() as i32;

        if (f64::from(self.sys.buffer_scale) - scale) < f64::EPSILON {
            self.sys.fractional_scale = false;
        } else {
            self.sys.fractional_scale = true;
        }
    }

    /// Mirrors `CommitScale`.
    pub fn commit_scale<B: WaylandBackend>(&mut self, backend: &mut B, commit_surface: bool) {
        let Some(video_surface) = self.sys.video_surface else {
            return;
        };

        // Once the scale becomes fractional, viewport is used.
        // If the scale becomes an integer number after that, viewport is still used.
        if self.sys.fractional_scale {
            if self.has_fractional_scaling_support {
                if let Some(viewporter) = self.sys.viewporter {
                    if self.sys.viewport.is_none() {
                        let viewport = backend.wp_viewporter_get_viewport(viewporter, video_surface);
                        self.sys.viewport = Some(viewport);

                        // The buffer scale must remain 1 when fractional scaling is used.
                        if self.sys.compositor_interface_version >= MIN_COMPOSITOR_BUFFER_SCALE_VERSION
                        {
                            backend.wl_surface_set_buffer_scale(video_surface, 1);
                            // `commit_size()` below will commit the surface.
                        }

                        // Started using viewport; commit size so viewport destination is set.
                        self.commit_size(backend, commit_surface);
                    }
                    return;
                }
            }

            self.log_dbg(
                "Viewporter protocol is not available or Qt version is less than \
                 6.5.0, and scale is fractional. Only integer scaling may be possible.",
            );

            if self.sys.compositor_interface_version >= MIN_COMPOSITOR_BUFFER_SCALE_VERSION {
                backend.wl_surface_set_buffer_scale(video_surface, self.sys.buffer_scale);
                if commit_surface {
                    self.commit_surface(backend);
                }
            } else {
                self.log_dbg(
                    "Compositor interface version is below 3, integer scaling is not possible.",
                );
            }
        } else if !self.has_fractional_scaling_support || self.sys.viewport.is_none() {
            if self.sys.compositor_interface_version >= MIN_COMPOSITOR_BUFFER_SCALE_VERSION {
                backend.wl_surface_set_buffer_scale(video_surface, self.sys.buffer_scale);
                if commit_surface {
                    self.commit_surface(backend);
                }
            } else {
                self.log_dbg(
                    "Compositor interface version is below 3, integer scaling is not possible.",
                );
            }
        }
    }

    /// Mirrors `SetupInterface`.
    pub fn setup_interface(
        &mut self,
        interface_surface: Option<WlSurface>,
        scale: f64,
    ) -> VlcResult<()> {
        let Some(surface) = interface_surface else {
            return Err(VlcError::Generic(
                "interface surface pointer is missing".to_owned(),
            ));
        };

        self.sys.interface_surface = Some(surface);
        self.set_scale(scale);
        Ok(())
    }

    /// Mirrors `SetupVoutWindow`.
    pub fn setup_vout_window<B: WaylandBackend>(
        &mut self,
        backend: &mut B,
        wnd: &mut VlcWindow,
    ) -> VlcResult<()> {
        let Some(compositor) = self.sys.compositor else {
            return Err(VlcError::Generic("wl_compositor is not bound".to_owned()));
        };

        let Some(video_surface) = backend.wl_compositor_create_surface(compositor) else {
            return Err(VlcError::Generic(
                "failed to create Wayland video surface".to_owned(),
            ));
        };
        self.sys.video_surface = Some(video_surface);

        self.commit_scale(backend, true);

        let Some(region) = backend.wl_compositor_create_region(compositor) else {
            backend.wl_surface_destroy(video_surface);
            self.sys.video_surface = None;
            return Err(VlcError::Generic(
                "failed to create Wayland input region".to_owned(),
            ));
        };

        backend.wl_region_add(region, 0, 0, 0, 0);
        backend.wl_surface_set_input_region(video_surface, region);
        backend.wl_region_destroy(region);
        self.commit_surface(backend);

        wnd.window_type = VlcWindowType::Wayland;
        wnd.handle_wl = Some(video_surface);
        wnd.display_wl = self.sys.display;

        Ok(())
    }

    /// Mirrors `TeardownVoutWindow`.
    pub fn teardown_vout_window<B: WaylandBackend>(&mut self, backend: &mut B) {
        if self.has_fractional_scaling_support {
            if let Some(viewport) = self.sys.viewport.take() {
                backend.wp_viewport_destroy(viewport);
            }
        }

        let video_surface = self
            .sys
            .video_surface
            .take()
            .expect("video_surface must be active during teardown");
        backend.wl_surface_destroy(video_surface);
    }

    /// Mirrors `Enable`.
    pub fn enable<B: WaylandBackend>(&mut self, backend: &mut B, _conf: Option<&VlcWindowCfg>) {
        assert!(
            self.sys.video_subsurface.is_none(),
            "video_subsurface must be None before Enable"
        );
        let video_surface = self
            .sys
            .video_surface
            .expect("video_surface must exist before Enable");
        let interface_surface = self
            .sys
            .interface_surface
            .expect("interface_surface must exist before Enable");
        let subcompositor = self
            .sys
            .subcompositor
            .expect("subcompositor must be bound before Enable");

        let subsurface =
            backend.wl_subcompositor_get_subsurface(subcompositor, video_surface, interface_surface);
        backend.wl_subsurface_place_below(subsurface, interface_surface);
        backend.wl_subsurface_set_desync(subsurface);

        if self.sys.x >= 0 && self.sys.y >= 0 {
            backend.wl_subsurface_set_position(subsurface, self.sys.x, self.sys.y);
        }

        self.sys.video_subsurface = Some(subsurface);
        self.commit_surface(backend);
    }

    /// Mirrors `Disable`.
    pub fn disable<B: WaylandBackend>(&mut self, backend: &mut B) {
        let subsurface = self
            .sys
            .video_subsurface
            .take()
            .expect("video_subsurface must exist before Disable");
        backend.wl_subsurface_destroy(subsurface);
        self.commit_surface(backend);
    }

    /// Mirrors `Move`.
    pub fn move_surface<B: WaylandBackend>(
        &mut self,
        backend: &mut B,
        x: i32,
        y: i32,
        commit_surface: bool,
    ) {
        let Some(subsurface) = self.sys.video_subsurface else {
            // `enable()` will respect the stored coordinates when re-enabled.
            self.sys.x = x;
            self.sys.y = y;
            return;
        };

        if self.sys.x != x || self.sys.y != y {
            backend.wl_subsurface_set_position(subsurface, x, y);
            self.sys.x = x;
            self.sys.y = y;

            if commit_surface {
                self.commit_surface(backend);
            }
        }
    }

    /// Mirrors `Resize`.
    pub fn resize<B: WaylandBackend>(
        &mut self,
        backend: &mut B,
        width: usize,
        height: usize,
        commit_surface: bool,
    ) {
        let old_width = self.sys.width;
        let old_height = self.sys.height;

        self.set_size(width, height);

        let commit_necessary = old_width != self.sys.width || old_height != self.sys.height;
        if commit_necessary {
            self.commit_size(backend, commit_surface);
        }
    }

    /// Mirrors `Rescale`.
    pub fn rescale<B: WaylandBackend>(
        &mut self,
        backend: &mut B,
        scale: f64,
        commit_surface: bool,
    ) {
        let old_buffer_scale = self.sys.buffer_scale;
        let old_fractional_scale = self.sys.fractional_scale;

        self.set_scale(scale);

        let commit_necessary = old_buffer_scale != self.sys.buffer_scale
            || old_fractional_scale != self.sys.fractional_scale;
        if commit_necessary {
            self.commit_scale(backend, commit_surface);
        }
    }

    /// Mirrors `CommitSurface`.
    pub fn commit_surface<B: WaylandBackend>(&mut self, backend: &mut B) {
        let (Some(video_surface), Some(interface_surface)) =
            (self.sys.video_surface, self.sys.interface_surface)
        else {
            return;
        };

        backend.wl_surface_commit(video_surface);
        backend.wl_surface_commit(interface_surface);
    }

    /// Mirrors `Close`.
    pub fn close<B: WaylandBackend>(&mut self, backend: &mut B) {
        if let Some(display) = self.sys.display {
            backend.wl_display_flush(display);
        }

        if self.has_fractional_scaling_support {
            if let Some(viewporter) = self.sys.viewporter.take() {
                backend.wp_viewporter_destroy(viewporter);
            }
        }

        if let Some(subcompositor) = self.sys.subcompositor.take() {
            backend.wl_subcompositor_destroy(subcompositor);
        }
        if let Some(compositor) = self.sys.compositor.take() {
            backend.wl_compositor_destroy(compositor);
        }
        if let Some(queue) = self.sys.queue.take() {
            backend.wl_event_queue_destroy(queue);
        }
    }

    /// Mirrors `Init`.
    pub fn init<B: WaylandBackend>(
        &mut self,
        backend: &mut B,
        display: Option<WlDisplay>,
    ) -> bool {
        self.sys.display = display;
        let Some(display) = display else {
            self.log_err("wayland display is missing");
            self.cleanup_init_failure(backend);
            return false;
        };

        let queue = backend.wl_display_create_queue(display);
        self.sys.queue = Some(queue);
        let wrapper = backend.wl_proxy_create_wrapper(display);
        backend.wl_proxy_set_queue(wrapper, queue);

        if self.has_fractional_scaling_support {
            self.sys.viewporter = None;
            self.sys.viewport = None;
        }

        let registry = backend.wl_display_get_registry(wrapper);
        backend.wl_proxy_wrapper_destroy(wrapper);

        let globals = backend.wl_display_roundtrip_queue(display, queue);
        for g in globals {
            self.registry_global_cb(backend, registry, g.id, &g.interface, g.version);
        }

        backend.wl_registry_destroy(registry);

        if self.sys.compositor.is_none() || self.sys.subcompositor.is_none() {
            self.cleanup_init_failure(backend);
            return false;
        }

        true
    }

    fn cleanup_init_failure<B: WaylandBackend>(&mut self, backend: &mut B) {
        if let Some(subcompositor) = self.sys.subcompositor.take() {
            backend.wl_subcompositor_destroy(subcompositor);
        }
        if let Some(compositor) = self.sys.compositor.take() {
            backend.wl_compositor_destroy(compositor);
        }
        if let Some(queue) = self.sys.queue.take() {
            backend.wl_event_queue_destroy(queue);
        }
        self.sys.compositor = None;
        self.sys.subcompositor = None;
        self.sys.queue = None;
    }
}

/// Mirrors `OpenCompositor(vlc_object_t* p_this)`: checks Wayland display connectivity,
/// disconnects the probe display, and returns a configured `QtWaylandCompositor`.
pub fn open_compositor<B: WaylandBackend>(
    backend: &mut B,
    has_fractional_scaling_support: bool,
) -> VlcResult<QtWaylandCompositor> {
    let Some(probe_dpy) = backend.wl_display_connect(None) else {
        // Not using Wayland.
        return Err(VlcError::Generic(
            "unable to connect to Wayland display".to_owned(),
        ));
    };

    backend.wl_display_disconnect(probe_dpy);

    Ok(QtWaylandCompositor::new(has_fractional_scaling_support))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Eq, PartialEq)]
    enum Call {
        Connect,
        Disconnect(WlDisplay),
        Flush(WlDisplay),
        SetBufferScale(WlSurface, i32),
        SetInputRegion(WlSurface, WlRegion),
        Commit(WlSurface),
        CreateViewport(WlSurface),
        SetViewportDestination(WpViewport, i32, i32),
        DestroyViewport(WpViewport),
        PlaceBelow(WlSubsurface, WlSurface),
        SetDesync(WlSubsurface),
        SetPosition(WlSubsurface, i32, i32),
        DestroySubsurface(WlSubsurface),
        DestroySurface(WlSurface),
        DestroyViewporter(WpViewporter),
        DestroySubcompositor(WlSubcompositor),
        DestroyCompositor(WlCompositor),
        DestroyQueue(WlEventQueue),
    }

    struct MockWaylandBackend {
        allow_connect: bool,
        allow_create_surface: bool,
        allow_create_region: bool,
        globals: Vec<WaylandGlobal>,
        next_id: u64,
        calls: Vec<Call>,
    }

    impl MockWaylandBackend {
        fn new(globals: Vec<WaylandGlobal>) -> Self {
            Self {
                allow_connect: true,
                allow_create_surface: true,
                allow_create_region: true,
                globals,
                next_id: 10,
                calls: Vec::new(),
            }
        }

        fn alloc_id(&mut self) -> u64 {
            self.next_id += 1;
            self.next_id
        }
    }

    impl WaylandBackend for MockWaylandBackend {
        fn wl_display_connect(&mut self, _name: Option<&str>) -> Option<WlDisplay> {
            self.calls.push(Call::Connect);
            if self.allow_connect {
                Some(WlDisplay(1))
            } else {
                None
            }
        }

        fn wl_display_disconnect(&mut self, display: WlDisplay) {
            self.calls.push(Call::Disconnect(display));
        }

        fn wl_display_flush(&mut self, display: WlDisplay) {
            self.calls.push(Call::Flush(display));
        }

        fn wl_display_create_queue(&mut self, _display: WlDisplay) -> WlEventQueue {
            WlEventQueue(self.alloc_id())
        }

        fn wl_event_queue_destroy(&mut self, queue: WlEventQueue) {
            self.calls.push(Call::DestroyQueue(queue));
        }

        fn wl_proxy_create_wrapper(&mut self, _display: WlDisplay) -> WlProxy {
            WlProxy(self.alloc_id())
        }

        fn wl_proxy_set_queue(&mut self, _proxy: WlProxy, _queue: WlEventQueue) {}

        fn wl_proxy_wrapper_destroy(&mut self, _wrapper: WlProxy) {}

        fn wl_display_get_registry(&mut self, _proxy_wrapper: WlProxy) -> WlRegistry {
            WlRegistry(self.alloc_id())
        }

        fn wl_registry_destroy(&mut self, _registry: WlRegistry) {}

        fn wl_display_roundtrip_queue(
            &mut self,
            _display: WlDisplay,
            _queue: WlEventQueue,
        ) -> Vec<WaylandGlobal> {
            self.globals.clone()
        }

        fn wl_registry_bind_compositor(
            &mut self,
            _registry: WlRegistry,
            _id: u32,
            _version: u32,
        ) -> WlCompositor {
            WlCompositor(self.alloc_id())
        }

        fn wl_registry_bind_subcompositor(
            &mut self,
            _registry: WlRegistry,
            _id: u32,
            _version: u32,
        ) -> WlSubcompositor {
            WlSubcompositor(self.alloc_id())
        }

        fn wl_registry_bind_viewporter(
            &mut self,
            _registry: WlRegistry,
            _id: u32,
            _version: u32,
        ) -> WpViewporter {
            WpViewporter(self.alloc_id())
        }

        fn wl_compositor_destroy(&mut self, compositor: WlCompositor) {
            self.calls.push(Call::DestroyCompositor(compositor));
        }

        fn wl_subcompositor_destroy(&mut self, subcompositor: WlSubcompositor) {
            self.calls.push(Call::DestroySubcompositor(subcompositor));
        }

        fn wp_viewporter_destroy(&mut self, viewporter: WpViewporter) {
            self.calls.push(Call::DestroyViewporter(viewporter));
        }

        fn wl_compositor_create_surface(&mut self, _compositor: WlCompositor) -> Option<WlSurface> {
            if self.allow_create_surface {
                Some(WlSurface(self.alloc_id()))
            } else {
                None
            }
        }

        fn wl_surface_destroy(&mut self, surface: WlSurface) {
            self.calls.push(Call::DestroySurface(surface));
        }

        fn wl_surface_commit(&mut self, surface: WlSurface) {
            self.calls.push(Call::Commit(surface));
        }

        fn wl_surface_set_buffer_scale(&mut self, surface: WlSurface, scale: i32) {
            self.calls.push(Call::SetBufferScale(surface, scale));
        }

        fn wl_surface_set_input_region(&mut self, surface: WlSurface, region: WlRegion) {
            self.calls.push(Call::SetInputRegion(surface, region));
        }

        fn wl_compositor_create_region(&mut self, _compositor: WlCompositor) -> Option<WlRegion> {
            if self.allow_create_region {
                Some(WlRegion(self.alloc_id()))
            } else {
                None
            }
        }

        fn wl_region_add(&mut self, _region: WlRegion, _x: i32, _y: i32, _width: i32, _height: i32) {}

        fn wl_region_destroy(&mut self, _region: WlRegion) {}

        fn wl_subcompositor_get_subsurface(
            &mut self,
            _subcompositor: WlSubcompositor,
            _surface: WlSurface,
            _parent: WlSurface,
        ) -> WlSubsurface {
            WlSubsurface(self.alloc_id())
        }

        fn wl_subsurface_destroy(&mut self, subsurface: WlSubsurface) {
            self.calls.push(Call::DestroySubsurface(subsurface));
        }

        fn wl_subsurface_place_below(&mut self, subsurface: WlSubsurface, sibling: WlSurface) {
            self.calls.push(Call::PlaceBelow(subsurface, sibling));
        }

        fn wl_subsurface_set_desync(&mut self, subsurface: WlSubsurface) {
            self.calls.push(Call::SetDesync(subsurface));
        }

        fn wl_subsurface_set_position(&mut self, subsurface: WlSubsurface, x: i32, y: i32) {
            self.calls.push(Call::SetPosition(subsurface, x, y));
        }

        fn wp_viewporter_get_viewport(
            &mut self,
            _viewporter: WpViewporter,
            surface: WlSurface,
        ) -> WpViewport {
            self.calls.push(Call::CreateViewport(surface));
            WpViewport(self.alloc_id())
        }

        fn wp_viewport_set_destination(&mut self, viewport: WpViewport, width: i32, height: i32) {
            self.calls
                .push(Call::SetViewportDestination(viewport, width, height));
        }

        fn wp_viewport_destroy(&mut self, viewport: WpViewport) {
            self.calls.push(Call::DestroyViewport(viewport));
        }
    }

    fn standard_globals() -> Vec<WaylandGlobal> {
        vec![
            WaylandGlobal {
                id: 1,
                interface: WL_COMPOSITOR_INTERFACE.to_owned(),
                version: 5,
            },
            WaylandGlobal {
                id: 2,
                interface: WL_SUBCOMPOSITOR_INTERFACE.to_owned(),
                version: 1,
            },
            WaylandGlobal {
                id: 3,
                interface: WP_VIEWPORTER_INTERFACE.to_owned(),
                version: 1,
            },
        ]
    }

    #[test]
    fn open_compositor_probes_wayland_and_initializes_coords() {
        let mut backend = MockWaylandBackend::new(standard_globals());
        backend.allow_connect = false;
        assert!(matches!(
            open_compositor(&mut backend, true),
            Err(VlcError::Generic(_))
        ));

        backend.allow_connect = true;
        let comp = open_compositor(&mut backend, true).expect("Wayland connect should succeed");
        assert_eq!(comp.sys.x, -1);
        assert_eq!(comp.sys.y, -1);
        assert!(backend.calls.contains(&Call::Disconnect(WlDisplay(1))));
    }

    #[test]
    fn init_failure_cleans_up_bound_globals_and_missing_display() {
        let mut backend = MockWaylandBackend::new(vec![WaylandGlobal {
            id: 1,
            interface: WL_COMPOSITOR_INTERFACE.to_owned(),
            version: 4,
        }]);
        let mut comp = open_compositor(&mut backend, true).unwrap();

        assert!(!comp.init(&mut backend, None));
        assert_eq!(comp.logs.last().map(|l| l.level), Some(LogLevel::Error));

        // Missing wl_subcompositor should fail and destroy compositor + queue.
        assert!(!comp.init(&mut backend, Some(WlDisplay(2))));
        assert!(comp.sys.compositor.is_none());
        assert!(comp.sys.subcompositor.is_none());
        assert!(comp.sys.queue.is_none());
        assert!(backend
            .calls
            .iter()
            .any(|c| matches!(c, Call::DestroyCompositor(_))));
        assert!(backend
            .calls
            .iter()
            .any(|c| matches!(c, Call::DestroyQueue(_))));
    }

    #[test]
    fn full_vout_lifecycle_enable_move_disable_teardown_close() {
        let mut backend = MockWaylandBackend::new(standard_globals());
        let mut comp = open_compositor(&mut backend, true).unwrap();
        assert!(comp.init(&mut backend, Some(WlDisplay(42))));

        let iface_surface = WlSurface(900);
        comp.setup_interface(Some(iface_surface), 2.0).unwrap();

        let mut wnd = VlcWindow::default();
        comp.setup_vout_window(&mut backend, &mut wnd).unwrap();
        assert_eq!(wnd.window_type, VlcWindowType::Wayland);
        assert_eq!(wnd.display_wl, Some(WlDisplay(42)));
        let video_surface = wnd.handle_wl.expect("video_surface assigned");

        // Move while disabled caches coordinates; Enable applies them.
        comp.move_surface(&mut backend, 120, 80, true);
        assert_eq!(comp.sys.x, 120);
        assert_eq!(comp.sys.y, 80);

        comp.enable(&mut backend, None);
        let sub = comp.sys.video_subsurface.expect("subsurface active");
        assert!(backend
            .calls
            .contains(&Call::PlaceBelow(sub, iface_surface)));
        assert!(backend.calls.contains(&Call::SetDesync(sub)));
        assert!(backend.calls.contains(&Call::SetPosition(sub, 120, 80)));

        // Move while enabled updates subsurface and commits both surfaces.
        backend.calls.clear();
        comp.move_surface(&mut backend, 200, 150, true);
        assert!(backend.calls.contains(&Call::SetPosition(sub, 200, 150)));
        assert!(backend.calls.contains(&Call::Commit(video_surface)));
        assert!(backend.calls.contains(&Call::Commit(iface_surface)));

        comp.disable(&mut backend);
        assert!(comp.sys.video_subsurface.is_none());
        assert!(backend.calls.contains(&Call::DestroySubsurface(sub)));

        comp.teardown_vout_window(&mut backend);
        assert!(comp.sys.video_surface.is_none());
        assert!(backend
            .calls
            .contains(&Call::DestroySurface(video_surface)));

        comp.close(&mut backend);
        assert!(backend.calls.contains(&Call::Flush(WlDisplay(42))));
        assert!(backend
            .calls
            .iter()
            .any(|c| matches!(c, Call::DestroyViewporter(_))));
    }

    #[test]
    fn fractional_scaling_creates_sticky_viewport_and_validates_sizes() {
        let mut backend = MockWaylandBackend::new(standard_globals());
        let mut comp = open_compositor(&mut backend, true).unwrap();
        assert!(comp.init(&mut backend, Some(WlDisplay(7))));

        comp.setup_interface(Some(WlSurface(50)), 1.5).unwrap();
        assert!(comp.sys.fractional_scale);
        assert_eq!(comp.sys.buffer_scale, 2);

        let mut wnd = VlcWindow::default();
        comp.setup_vout_window(&mut backend, &mut wnd).unwrap();
        let video_surface = wnd.handle_wl.unwrap();
        let viewport = comp.sys.viewport.expect("viewport created for 1.5x");

        // Buffer scale must be pinned to 1 when viewport is used.
        assert!(backend
            .calls
            .contains(&Call::SetBufferScale(video_surface, 1)));

        // Non-positive size (0, 100) must not trigger viewport destination update.
        backend.calls.clear();
        comp.resize(&mut backend, 0, 100, true);
        assert!(!backend
            .calls
            .iter()
            .any(|c| matches!(c, Call::SetViewportDestination(_, _, _))));

        // Positive size updates destination and commits.
        comp.resize(&mut backend, 1280, 720, true);
        assert!(backend
            .calls
            .contains(&Call::SetViewportDestination(viewport, 1280, 720)));
        assert!(backend.calls.contains(&Call::Commit(video_surface)));

        // Redundant resize with identical dimensions performs no work.
        backend.calls.clear();
        comp.resize(&mut backend, 1280, 720, false);
        assert!(backend.calls.is_empty());

        // Switching back to integer scale keeps using existing viewport without setting buffer_scale.
        backend.calls.clear();
        comp.rescale(&mut backend, 2.0, true);
        assert!(!comp.sys.fractional_scale);
        assert_eq!(comp.sys.viewport, Some(viewport));
        assert!(backend.calls.is_empty());
    }

    #[test]
    fn fallback_without_viewporter_or_old_compositor_logs_debug() {
        let mut backend = MockWaylandBackend::new(vec![
            WaylandGlobal {
                id: 1,
                interface: WL_COMPOSITOR_INTERFACE.to_owned(),
                version: 2,
            },
            WaylandGlobal {
                id: 2,
                interface: WL_SUBCOMPOSITOR_INTERFACE.to_owned(),
                version: 1,
            },
        ]);
        let mut comp = open_compositor(&mut backend, true).unwrap();
        assert!(comp.init(&mut backend, Some(WlDisplay(9))));
        comp.setup_interface(Some(WlSurface(60)), 1.25).unwrap();

        let mut wnd = VlcWindow::default();
        comp.setup_vout_window(&mut backend, &mut wnd).unwrap();
        let video_surface = wnd.handle_wl.unwrap();

        assert!(comp.sys.viewport.is_none());
        assert!(!backend
            .calls
            .iter()
            .any(|c| matches!(c, Call::SetBufferScale(_, _))));
        assert!(comp.logs.iter().any(|l| {
            l.level == LogLevel::Debug && l.message.contains("Viewporter protocol is not available")
        }));
        assert!(comp.logs.iter().any(|l| {
            l.level == LogLevel::Debug
                && l.message
                    .contains("Compositor interface version is below 3")
        }));

        // Region creation failure cleans up video_surface and returns error.
        comp.teardown_vout_window(&mut backend);
        backend.calls.clear();
        backend.allow_create_region = false;
        let mut wnd2 = VlcWindow::default();
        assert!(comp.setup_vout_window(&mut backend, &mut wnd2).is_err());
        assert!(comp.sys.video_surface.is_none());
        assert!(backend
            .calls
            .iter()
            .any(|c| matches!(c, Call::DestroySurface(s) if *s != video_surface)));
    }
}
