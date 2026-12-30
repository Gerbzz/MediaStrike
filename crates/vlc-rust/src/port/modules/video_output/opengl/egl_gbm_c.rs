//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/egl_gbm.c`.
//!
//! EGL for Wayland using GBM-allocated DMA-BUF buffers.
//!
//! Upstream source: `modules/video_output/opengl/egl_gbm.c`
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::collections::HashMap;
use std::sync::{Mutex, Once};

use crate::prelude::*;

/// Number of preallocated buffer-object user-data slots in `GbmState`.
pub const BO_DATA_PREALLOCATED_COUNT: usize = 4;

/// Maximum number of DMA-BUF planes supported per GBM buffer object.
pub const MAX_DMABUF_PLANES: usize = 4;

/// Maximum number of DRM devices queried in `open_drm_device`.
pub const MAX_DRM_DEVICES: usize = 64;

/// Module registration metadata matching `vlc_module_begin ()`.
pub const MODULE_SHORTNAME: &str = "EGL GBM Wayland";
pub const MODULE_DESCRIPTION: &str = "EGL GBM wayland extension for OpenGL";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VOUT";
pub const MODULE_PRIORITY: i32 = 40;
pub const MODULE_SHORTCUT: &str = "egl";

/// Minimum required `zwp_linux_dmabuf_v1` protocol version.
pub const ZWP_LINUX_DMABUF_V1_MIN_VERSION: u32 = 4;

// EGL constants
pub const EGL_FALSE: i32 = 0;
pub const EGL_TRUE: i32 = 1;
pub const EGL_NONE: i32 = 0x3038;
pub const EGL_RED_SIZE: i32 = 0x3024;
pub const EGL_GREEN_SIZE: i32 = 0x3023;
pub const EGL_BLUE_SIZE: i32 = 0x3022;
pub const EGL_ALPHA_SIZE: i32 = 0x3021;
pub const EGL_SURFACE_TYPE: i32 = 0x3033;
pub const EGL_NATIVE_VISUAL_ID: i32 = 0x302E;
pub const EGL_RENDERABLE_TYPE: i32 = 0x3040;
pub const EGL_WINDOW_BIT: i32 = 0x0004;
pub const EGL_OPENGL_ES2_BIT: i32 = 0x0004;
pub const EGL_OPENGL_BIT: i32 = 0x0008;
pub const EGL_CONTEXT_CLIENT_VERSION: i32 = 0x3098;
pub const EGL_OPENGL_ES_API: u32 = 0x30A0;
pub const EGL_OPENGL_API: u32 = 0x30A2;
pub const EGL_VENDOR: i32 = 0x3053;
pub const EGL_VERSION: i32 = 0x3054;
pub const EGL_EXTENSIONS: i32 = 0x3055;
pub const EGL_CLIENT_APIS: i32 = 0x308D;
pub const EGL_DRAW: i32 = 0x3059;
pub const EGL_READ: i32 = 0x305A;
pub const EGL_PLATFORM_GBM_KHR: u32 = 0x31D7;
pub const EGL_DEVICE_EXT: i32 = 0x322C;
pub const EGL_RENDERER_EXT: i32 = 0x335F;
pub const EGL_DRM_DEVICE_FILE_EXT: i32 = 0x3233;
pub const EGL_DRM_RENDER_NODE_FILE_EXT: i32 = 0x3377;

// GBM constants
pub const GBM_BO_USE_SCANOUT: u32 = 1 << 0;
pub const GBM_BO_USE_RENDERING: u32 = 1 << 2;
pub const GBM_FORMAT_XRGB8888: u32 = u32::from_le_bytes(*b"XR24");
pub const GBM_FORMAT_ARGB8888: u32 = u32::from_le_bytes(*b"AR24");

// DRM constants
pub const DRM_NODE_RENDER: u32 = 2;

/// Opaque handle to an `EGLDisplay`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglDisplay(pub u64);

/// Opaque handle to an `EGLSurface`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglSurface(pub u64);

/// Opaque handle to an `EGLContext`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglContext(pub u64);

/// Opaque handle to an `EGLConfig`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglConfig(pub u64);

/// Opaque handle to an `EGLDeviceEXT`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglDeviceExt(pub u64);

/// Opaque handle to a `wl_buffer`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlBufferHandle(pub u64);

/// Opaque handle to a `wl_display`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlDisplayHandle(pub u64);

/// Opaque handle to a `wl_surface`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlSurfaceHandle(pub u64);

/// Opaque handle to a `wl_event_queue`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlEventQueueHandle(pub u64);

/// Opaque handle to a `wl_registry`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WlRegistryHandle(pub u64);

/// Opaque handle to `zwp_linux_dmabuf_v1`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ZwpLinuxDmabufV1Handle(pub u64);

/// Opaque handle to `zwp_linux_dmabuf_feedback_v1`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ZwpLinuxDmabufFeedbackV1Handle(pub u64);

/// Opaque handle to `zwp_linux_buffer_params_v1`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ZwpLinuxBufferParamsV1Handle(pub u64);

/// Opaque handle to a `gbm_device`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct GbmDeviceHandle(pub u64);

/// Opaque handle to a `gbm_surface`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct GbmSurfaceHandle(pub u64);

/// Opaque handle to a `gbm_bo`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct GbmBoHandle(pub u64);

/// Mirrors `bo_data_t` (`struct bo_data_s`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BoData {
    pub wl_buffer: Option<WlBufferHandle>,
    pub plane_count: usize,
    pub fd: [i32; MAX_DMABUF_PLANES],
    pub used: bool,
}

impl Default for BoData {
    fn default() -> Self {
        Self {
            wl_buffer: None,
            plane_count: 0,
            fd: [-1; MAX_DMABUF_PLANES],
            used: false,
        }
    }
}

/// Identifies where a `BoData` instance lives (preallocated array or dynamic heap storage).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BoDataSlot {
    Preallocated(usize),
    Dynamic(usize),
}

/// Mirrors the `egl` sub-struct of `vlc_gl_sys_t`.
#[derive(Debug, Clone, Default)]
pub struct EglState {
    pub display: Option<EglDisplay>,
    pub surface: Option<EglSurface>,
    pub context: Option<EglContext>,
    pub config: Option<EglConfig>,
    pub is_current: bool,
}

/// Mirrors the `wayland` sub-struct of `vlc_gl_sys_t`.
#[derive(Debug, Clone, Default)]
pub struct WaylandState {
    pub wl_queue: Option<WlEventQueueHandle>,
    pub need_roundtrip: bool,
    pub dmabuf: Option<ZwpLinuxDmabufV1Handle>,
    pub feedback: Option<ZwpLinuxDmabufFeedbackV1Handle>,
}

/// Mirrors the `gbm` sub-struct of `vlc_gl_sys_t`.
#[derive(Debug, Clone, Default)]
pub struct GbmState {
    pub device: Option<GbmDeviceHandle>,
    pub surface: Option<GbmSurfaceHandle>,
    pub bo_prev: Option<GbmBoHandle>,
    pub bo_next: Option<GbmBoHandle>,
    pub bo_data: [BoData; BO_DATA_PREALLOCATED_COUNT],
    pub extra_bo_data: Vec<Option<BoData>>,
    pub bo_user_data: HashMap<GbmBoHandle, BoDataSlot>,
    pub format: u32,
}

/// Mirrors `vlc_gl_sys_t`.
#[derive(Debug, Clone, Default)]
pub struct VlcGlSys {
    pub egl: EglState,
    pub wayland: WaylandState,
    pub gbm: GbmState,
}

/// Mirrors `struct gl_api`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GlApi {
    pub name: &'static str,
    pub api: u32,
    pub min_minor: i32,
    pub render_bit: i32,
    pub attr: [i32; 3],
}

pub const GL_API_GLES2: GlApi = GlApi {
    name: "OpenGL_ES",
    api: EGL_OPENGL_ES_API,
    min_minor: 4,
    render_bit: EGL_OPENGL_ES2_BIT,
    attr: [EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE],
};

pub const GL_API_OPENGL: GlApi = GlApi {
    name: "OpenGL",
    api: EGL_OPENGL_API,
    min_minor: 4,
    render_bit: EGL_OPENGL_BIT,
    attr: [EGL_NONE, 0, 0],
};

/// Mirrors `vlc_gl_t::api_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcGlApiType {
    OpenGl,
    OpenGlEs2,
}

/// Mirrors `vlc_window_t::type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcWindowType {
    Wayland,
    Other(u32),
}

/// Mirrors `struct vlc_gl_cfg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlCfg {
    pub need_alpha: bool,
}

/// Mirrors `vlc_window_t` surface/display handles needed by `egl_gbm.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcWindowSurface {
    pub window_type: VlcWindowType,
    pub wl_surface: WlSurfaceHandle,
    pub wl_display: WlDisplayHandle,
}

/// Log severity level matching `msg_Dbg` / `msg_Info` / `msg_Warn` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

/// Recorded log message from `vlc_gl_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogMessage {
    pub level: LogLevel,
    pub message: String,
}

/// Operation table installed by `Open` (`struct vlc_gl_operations`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcGlOperations {
    pub has_make_current: bool,
    pub has_release_current: bool,
    pub has_resize: bool,
    pub has_swap: bool,
    pub has_get_proc_address: bool,
    pub has_close: bool,
}

impl VlcGlOperations {
    pub const EGL_GBM_OPS: Self = Self {
        has_make_current: true,
        has_release_current: true,
        has_resize: true,
        has_swap: true,
        has_get_proc_address: true,
        has_close: true,
    };
}

/// Mirrors `vlc_gl_t`.
#[derive(Debug, Clone)]
pub struct VlcGl {
    pub api_type: VlcGlApiType,
    pub surface: VlcWindowSurface,
    pub sys: Option<Box<VlcGlSys>>,
    pub ops: Option<VlcGlOperations>,
    pub logs: Vec<LogMessage>,
}

impl VlcGl {
    pub fn new(api_type: VlcGlApiType, surface: VlcWindowSurface) -> Self {
        Self {
            api_type,
            surface,
            sys: None,
            ops: None,
            logs: Vec::new(),
        }
    }

    pub fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.logs.push(LogMessage {
            level,
            message: message.into(),
        });
    }
}

/// Represents a candidate EGLConfig and its queryable attributes.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EglConfigDescriptor {
    pub handle: EglConfig,
    pub red_size: i32,
    pub green_size: i32,
    pub blue_size: i32,
    pub alpha_size: i32,
    pub renderable_type: i32,
    pub surface_type: i32,
    pub native_visual_id: i32,
}

/// Represents a DRM device returned by `drmGetDevices2` / `drmGetDeviceFromDevId`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DrmDeviceInfo {
    pub dev_id: u64,
    pub available_nodes: u32,
    pub render_node: Option<String>,
}

/// Metadata for a single Wayland registry global advertisement.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WlRegistryGlobal {
    pub id: u32,
    pub iface: String,
    pub version: u32,
}

/// DMA-BUF feedback event delivered during a Wayland queue roundtrip.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DmabufFeedbackEvent {
    FormatTable { fd: i32, size: u32 },
    MainDevice { dev_id: u64 },
    TrancheTargetDevice { dev_id: u64 },
    TrancheFormats { indices: Vec<u16> },
    TrancheFlags { flags: u32 },
    TrancheDone,
    Done,
}

/// Metadata describing a single plane of a `gbm_bo`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GbmBoPlaneInfo {
    pub fd: i32,
    pub stride: u32,
    pub offset: u32,
}

/// Metadata describing a `gbm_bo`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GbmBoDescriptor {
    pub width: u32,
    pub height: u32,
    pub format: u32,
    pub modifier: u64,
    pub planes: Vec<GbmBoPlaneInfo>,
}

/// Process-global once-initialized EGL client state (mirrors `InitEGL` + `vlc_once_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct EglClientGlobalState {
    pub initialized: bool,
    pub client_exts: String,
    pub has_get_platform_display_ext: bool,
    pub has_create_platform_window_surface_ext: bool,
    pub has_gl_finish: bool,
}

static EGL_INIT_ONCE: Once = Once::new();
static EGL_CLIENT_STATE: Mutex<EglClientGlobalState> = Mutex::new(EglClientGlobalState {
    initialized: false,
    client_exts: String::new(),
    has_get_platform_display_ext: false,
    has_create_platform_window_surface_ext: false,
    has_gl_finish: false,
});

/// Trait abstracting the native EGL, GBM, DRM, and Wayland calls used by `egl_gbm.c`.
pub trait EglGbmBackend {
    // --- EGL queries & lifecycle ---
    fn egl_query_client_extensions(&mut self) -> Option<String>;
    fn egl_get_proc_address(&mut self, procname: &str) -> Option<usize>;
    fn egl_get_platform_display_gbm(&mut self, gbm_device: GbmDeviceHandle) -> Option<EglDisplay>;
    fn egl_initialize(&mut self, display: EglDisplay) -> Result<(i32, i32), ()>;
    fn egl_terminate(&mut self, display: EglDisplay);
    fn egl_query_string(&mut self, display: EglDisplay, name: i32) -> Option<String>;
    fn egl_bind_api(&mut self, api: u32) -> bool;

    // --- EGL device enumeration/query extensions ---
    fn egl_query_devices_ext(&mut self) -> Result<Vec<EglDeviceExt>, ()>;
    fn egl_query_display_attrib_device_ext(&mut self, display: EglDisplay) -> Option<EglDeviceExt>;
    fn egl_query_device_string_ext(&mut self, device: EglDeviceExt, name: i32) -> Option<String>;
    fn egl_get_display_driver_name(&mut self, display: EglDisplay) -> Option<String>;

    // --- EGL config, surface, context, current state ---
    fn egl_get_configs(&mut self, display: EglDisplay) -> Result<Vec<EglConfigDescriptor>, ()>;
    fn egl_create_platform_window_surface(
        &mut self,
        display: EglDisplay,
        config: EglConfig,
        gbm_surface: GbmSurfaceHandle,
    ) -> Option<EglSurface>;
    fn egl_destroy_surface(&mut self, display: EglDisplay, surface: EglSurface);
    fn egl_create_context(
        &mut self,
        display: EglDisplay,
        config: EglConfig,
        share_context: Option<EglContext>,
        attrib_list: &[i32; 3],
    ) -> Option<EglContext>;
    fn egl_destroy_context(&mut self, display: EglDisplay, context: EglContext);
    fn egl_make_current(
        &mut self,
        display: EglDisplay,
        draw: Option<EglSurface>,
        read: Option<EglSurface>,
        context: Option<EglContext>,
    ) -> bool;
    fn egl_get_current_surface(&mut self, readdraw: i32) -> Option<EglSurface>;
    fn egl_get_current_context(&mut self) -> Option<EglContext>;
    fn egl_swap_buffers(&mut self, display: EglDisplay, surface: EglSurface) -> bool;
    fn gl_finish(&mut self);

    // --- GBM ---
    fn gbm_create_device(&mut self, fd: i32) -> Option<GbmDeviceHandle>;
    fn gbm_device_get_fd(&mut self, device: GbmDeviceHandle) -> i32;
    fn gbm_device_destroy(&mut self, device: GbmDeviceHandle);
    fn gbm_surface_create(
        &mut self,
        device: GbmDeviceHandle,
        width: u32,
        height: u32,
        format: u32,
        flags: u32,
    ) -> Option<GbmSurfaceHandle>;
    fn gbm_surface_destroy(&mut self, surface: GbmSurfaceHandle);
    fn gbm_surface_has_free_buffers(&mut self, surface: GbmSurfaceHandle) -> bool;
    fn gbm_surface_lock_front_buffer(&mut self, surface: GbmSurfaceHandle) -> Option<GbmBoHandle>;
    fn gbm_surface_release_buffer(&mut self, surface: GbmSurfaceHandle, bo: GbmBoHandle);
    fn gbm_bo_describe(&mut self, bo: GbmBoHandle) -> Option<GbmBoDescriptor>;

    // --- DRM & OS file descriptors ---
    fn drm_get_devices(&mut self) -> Vec<DrmDeviceInfo>;
    fn drm_get_device_from_dev_id(&mut self, dev_id: u64) -> Option<DrmDeviceInfo>;
    fn vlc_open_rw(&mut self, path: &str) -> Result<i32, ()>;
    fn close_fd(&mut self, fd: i32);

    // --- Wayland ---
    fn wl_display_create_queue(&mut self, display: WlDisplayHandle) -> Option<WlEventQueueHandle>;
    fn wl_event_queue_destroy(&mut self, queue: WlEventQueueHandle);
    fn wl_registry_discover(&mut self, display: WlDisplayHandle, queue: WlEventQueueHandle)
    -> Option<Vec<WlRegistryGlobal>>;
    fn wl_registry_bind_dmabuf(
        &mut self,
        id: u32,
        version: u32,
    ) -> Option<(ZwpLinuxDmabufV1Handle, ZwpLinuxDmabufFeedbackV1Handle, Vec<DmabufFeedbackEvent>)>;
    fn wl_display_roundtrip_queue(
        &mut self,
        display: WlDisplayHandle,
        queue: WlEventQueueHandle,
    ) -> Vec<DmabufFeedbackEvent>;
    fn zwp_linux_dmabuf_feedback_destroy(&mut self, feedback: ZwpLinuxDmabufFeedbackV1Handle);
    fn zwp_linux_dmabuf_destroy(&mut self, dmabuf: ZwpLinuxDmabufV1Handle);
    fn zwp_linux_buffer_params_create(
        &mut self,
        dmabuf: ZwpLinuxDmabufV1Handle,
    ) -> Option<ZwpLinuxBufferParamsV1Handle>;
    fn zwp_linux_buffer_params_add(
        &mut self,
        params: ZwpLinuxBufferParamsV1Handle,
        fd: i32,
        plane_idx: u32,
        offset: u32,
        stride: u32,
        modifier_hi: u32,
        modifier_lo: u32,
    );
    fn zwp_linux_buffer_params_create_immed(
        &mut self,
        params: ZwpLinuxBufferParamsV1Handle,
        width: u32,
        height: u32,
        format: u32,
        flags: u32,
    ) -> Option<WlBufferHandle>;
    fn zwp_linux_buffer_params_destroy(&mut self, params: ZwpLinuxBufferParamsV1Handle);
    fn wl_buffer_destroy(&mut self, buffer: WlBufferHandle);
    fn wl_surface_attach(&mut self, surface: WlSurfaceHandle, buffer: WlBufferHandle, x: i32, y: i32);
    fn wl_surface_damage(&mut self, surface: WlSurfaceHandle, x: i32, y: i32, width: u32, height: u32);
    fn wl_surface_commit(&mut self, surface: WlSurfaceHandle);
}

/// Token check mirroring `vlc_gl_StrHasToken` from `gl_common.h`.
pub fn vlc_gl_str_has_token(haystack: Option<&str>, needle: &str) -> bool {
    let Some(list) = haystack else {
        return false;
    };
    if needle.is_empty() || needle.chars().any(char::is_whitespace) {
        return false;
    }
    list.split_whitespace().any(|tok| tok == needle)
}

/// Mirrors `CheckAPI`.
pub fn check_api<B: EglGbmBackend>(backend: &mut B, dpy: EglDisplay, api: &str) -> bool {
    let apis = backend.egl_query_string(dpy, EGL_CLIENT_APIS);
    vlc_gl_str_has_token(apis.as_deref(), api)
}

/// Mirrors `CheckClientExt`.
pub fn check_client_ext(client_exts: &str, name: &str) -> bool {
    vlc_gl_str_has_token(Some(client_exts), name)
}

/// Mirrors `CheckDisplayExt`.
pub fn check_display_ext<B: EglGbmBackend>(
    backend: &mut B,
    display: EglDisplay,
    name: &str,
) -> bool {
    let exts = backend.egl_query_string(display, EGL_EXTENSIONS);
    vlc_gl_str_has_token(exts.as_deref(), name)
}

/// Mirrors `LogDeviceInfo`.
pub fn log_device_info<B: EglGbmBackend>(
    gl: &mut VlcGl,
    backend: &mut B,
    device: EglDeviceExt,
) {
    let device_ext = backend
        .egl_query_device_string_ext(device, EGL_EXTENSIONS)
        .unwrap_or_default();

    // EGL_EXT_device_query_name is a device extension, so it must be tested
    // against the device's own extension string, not the client one.
    if vlc_gl_str_has_token(Some(&device_ext), "EGL_EXT_device_query_name") {
        let vendor = backend
            .egl_query_device_string_ext(device, EGL_VENDOR)
            .unwrap_or_else(|| "unknown".to_string());
        let renderer = backend
            .egl_query_device_string_ext(device, EGL_RENDERER_EXT)
            .unwrap_or_else(|| "unknown".to_string());
        gl.log(
            LogLevel::Debug,
            format!("   vendor='{vendor}' renderer='{renderer}'"),
        );
    }

    gl.log(LogLevel::Debug, format!("   extensions: {device_ext}"));

    if vlc_gl_str_has_token(Some(&device_ext), "EGL_EXT_device_drm") {
        if let Some(path) = backend.egl_query_device_string_ext(device, EGL_DRM_DEVICE_FILE_EXT) {
            gl.log(LogLevel::Debug, format!("   drm device: {path}"));
        }
    }

    if vlc_gl_str_has_token(Some(&device_ext), "EGL_EXT_device_drm_render_node") {
        if let Some(path) =
            backend.egl_query_device_string_ext(device, EGL_DRM_RENDER_NODE_FILE_EXT)
        {
            gl.log(LogLevel::Debug, format!("   drm render node: {path}"));
        }
    }
}

/// Mirrors `DisplayAvailableDevices`.
pub fn display_available_devices<B: EglGbmBackend>(gl: &mut VlcGl, backend: &mut B) {
    let Ok(devices) = backend.egl_query_devices_ext() else {
        gl.log(LogLevel::Debug, "could not enumerate EGL devices");
        return;
    };
    if devices.is_empty() {
        gl.log(LogLevel::Debug, "could not enumerate EGL devices");
        return;
    }

    gl.log(
        LogLevel::Debug,
        format!("EGL has {} devices:", devices.len()),
    );
    for (i, device) in devices.into_iter().enumerate() {
        gl.log(LogLevel::Debug, format!(" - device {i}:"));
        log_device_info(gl, backend, device);
    }
}

/// Mirrors `MakeCurrent`.
pub fn make_current<B: EglGbmBackend>(gl: &mut VlcGl, backend: &mut B) -> VlcResult<()> {
    let (display, surface, context) = {
        let Some(sys) = gl.sys.as_ref() else {
            return Err(VlcError::Generic("missing sys".to_string()));
        };
        (sys.egl.display, sys.egl.surface, sys.egl.context)
    };

    let Some(surface) = surface else {
        gl.log(LogLevel::Error, "no surface to make current");
        return Err(VlcError::Generic("no surface to make current".to_string()));
    };
    let Some(display) = display else {
        return Err(VlcError::Generic("no EGL display".to_string()));
    };

    if !backend.egl_make_current(display, Some(surface), Some(surface), context) {
        gl.log(LogLevel::Error, "failed to make current");
        return Err(VlcError::Generic("failed to make current".to_string()));
    }
    if let Some(sys) = gl.sys.as_mut() {
        sys.egl.is_current = true;
    }
    Ok(())
}

/// Mirrors `ReleaseCurrent`.
pub fn release_current<B: EglGbmBackend>(gl: &mut VlcGl, backend: &mut B) {
    if let Some(sys) = gl.sys.as_mut() {
        if let Some(display) = sys.egl.display {
            backend.egl_make_current(display, None, None, None);
        }
        sys.egl.is_current = false;
    }
}

/// Mirrors `CreateSurface`.
pub fn create_surface<B: EglGbmBackend>(
    gl: &mut VlcGl,
    backend: &mut B,
    width: u32,
    height: u32,
) -> Option<EglSurface> {
    let (device, format, display, config) = {
        let sys = gl.sys.as_ref()?;
        (
            sys.gbm.device?,
            sys.gbm.format,
            sys.egl.display?,
            sys.egl.config?,
        )
    };

    let mut gbm_surface = backend.gbm_surface_create(
        device,
        width,
        height,
        format,
        GBM_BO_USE_RENDERING | GBM_BO_USE_SCANOUT,
    );

    if gbm_surface.is_none() {
        // Nvidia proprietary driver doesn't support creation flags
        gbm_surface = backend.gbm_surface_create(device, width, height, format, 0);
    }

    let Some(gbm_surface) = gbm_surface else {
        gl.log(LogLevel::Error, "can't create gbm surface");
        return None;
    };

    if let Some(sys) = gl.sys.as_mut() {
        sys.gbm.surface = Some(gbm_surface);
    }

    backend.egl_create_platform_window_surface(display, config, gbm_surface)
}

/// Releases all BO user data slots tracked on the current `GbmState` (mirrors GBM BO destroy callbacks).
fn release_all_bo_data<B: EglGbmBackend>(sys: &mut VlcGlSys, backend: &mut B) {
    let slots: Vec<(GbmBoHandle, BoDataSlot)> = sys.gbm.bo_user_data.drain().collect();
    for (_, slot) in slots {
        release_bo_private_data_slot(sys, backend, slot);
    }
}

/// Mirrors `Resize`.
pub fn resize<B: EglGbmBackend>(gl: &mut VlcGl, backend: &mut B, width: u32, height: u32) {
    if let Some(sys) = gl.sys.as_mut() {
        if let (Some(display), Some(egl_surface)) = (sys.egl.display, sys.egl.surface.take()) {
            backend.egl_destroy_surface(display, egl_surface);
        }

        release_all_bo_data(sys, backend);

        if let Some(gbm_surface) = sys.gbm.surface.take() {
            backend.gbm_surface_destroy(gbm_surface);
        }

        sys.gbm.bo_prev = None;
        sys.gbm.bo_next = None;
    }

    let new_surface = create_surface(gl, backend, width, height);
    if let Some(sys) = gl.sys.as_mut() {
        sys.egl.surface = new_surface;
    }
}

/// Mirrors `ReleaseBoPrivateData` / `ReleaseAndFreeBoPrivateData`.
pub fn release_bo_private_data<B: EglGbmBackend>(bo_data: &mut BoData, backend: &mut B) {
    if let Some(wl_buffer) = bo_data.wl_buffer.take() {
        backend.wl_buffer_destroy(wl_buffer);
    }
    for i in 0..bo_data.plane_count {
        backend.close_fd(bo_data.fd[i]);
        bo_data.fd[i] = -1;
    }
    bo_data.plane_count = 0;
    assert!(bo_data.used);
    bo_data.used = false;
}

fn release_bo_private_data_slot<B: EglGbmBackend>(
    sys: &mut VlcGlSys,
    backend: &mut B,
    slot: BoDataSlot,
) {
    match slot {
        BoDataSlot::Preallocated(idx) => {
            if let Some(bo_data) = sys.gbm.bo_data.get_mut(idx) {
                if bo_data.used {
                    release_bo_private_data(bo_data, backend);
                }
            }
        }
        BoDataSlot::Dynamic(idx) => {
            if let Some(Some(mut bo_data)) = sys.gbm.extra_bo_data.get_mut(idx).map(Option::take) {
                if bo_data.used {
                    release_bo_private_data(&mut bo_data, backend);
                }
            }
        }
    }
}

/// Mirrors `LockNext`.
pub fn lock_next<B: EglGbmBackend>(gl: &mut VlcGl, backend: &mut B) {
    let Some(sys) = gl.sys.as_mut() else {
        return;
    };
    let Some(surface) = sys.gbm.surface else {
        return;
    };

    let bo = backend.gbm_surface_lock_front_buffer(surface);
    sys.gbm.bo_prev = sys.gbm.bo_next;
    sys.gbm.bo_next = bo;
}

/// Mirrors `BindBuffer`.
pub fn bind_buffer<B: EglGbmBackend>(gl: &mut VlcGl, backend: &mut B) {
    let (bo, dmabuf, wl_queue, existing_slot) = {
        let Some(sys) = gl.sys.as_ref() else {
            return;
        };
        let Some(bo) = sys.gbm.bo_next else {
            return;
        };
        (
            bo,
            sys.wayland.dmabuf,
            sys.wayland.wl_queue,
            sys.gbm.bo_user_data.get(&bo).copied(),
        )
    };

    let Some(desc) = backend.gbm_bo_describe(bo) else {
        return;
    };

    let slot = if let Some(existing) = existing_slot {
        existing
    } else {
        let Some(dmabuf_handle) = dmabuf else {
            return;
        };

        let prealloc_idx = gl
            .sys
            .as_ref()
            .and_then(|sys| sys.gbm.bo_data.iter().position(|d| !d.used));

        if prealloc_idx.is_none() && BO_DATA_PREALLOCATED_COUNT > 0 {
            gl.log(
                LogLevel::Debug,
                "no available preallocated private bo data, allocating a new one",
            );
        }

        let plane_count = desc.planes.len();
        assert!(plane_count <= MAX_DMABUF_PLANES);

        let Some(params) = backend.zwp_linux_buffer_params_create(dmabuf_handle) else {
            return;
        };

        let mut new_bo_data = BoData::default();
        new_bo_data.plane_count = plane_count;

        for (i, plane) in desc.planes.iter().enumerate() {
            new_bo_data.fd[i] = plane.fd;
            if plane.fd <= 0 {
                gl.log(LogLevel::Warn, "no fd for plane");
                continue;
            }
            backend.zwp_linux_buffer_params_add(
                params,
                plane.fd,
                i as u32,
                plane.offset,
                plane.stride,
                (desc.modifier >> 32) as u32,
                (desc.modifier & 0xffff_ffff) as u32,
            );
        }

        new_bo_data.wl_buffer = backend.zwp_linux_buffer_params_create_immed(
            params,
            desc.width,
            desc.height,
            desc.format,
            0,
        );
        backend.zwp_linux_buffer_params_destroy(params);
        new_bo_data.used = true;

        if new_bo_data.wl_buffer.is_none() {
            release_bo_private_data(&mut new_bo_data, backend);
            return;
        }

        let Some(sys) = gl.sys.as_mut() else {
            release_bo_private_data(&mut new_bo_data, backend);
            return;
        };

        let assigned_slot = if let Some(idx) = prealloc_idx {
            sys.gbm.bo_data[idx] = new_bo_data;
            BoDataSlot::Preallocated(idx)
        } else {
            let idx = sys.gbm.extra_bo_data.len();
            sys.gbm.extra_bo_data.push(Some(new_bo_data));
            BoDataSlot::Dynamic(idx)
        };
        sys.gbm.bo_user_data.insert(bo, assigned_slot);
        assigned_slot
    };

    let wl_buffer = {
        let Some(sys) = gl.sys.as_ref() else {
            return;
        };
        let bo_data = match slot {
            BoDataSlot::Preallocated(idx) => sys.gbm.bo_data.get(idx),
            BoDataSlot::Dynamic(idx) => sys.gbm.extra_bo_data.get(idx).and_then(|o| o.as_ref()),
        };
        let Some(wl_buf) = bo_data.and_then(|d| d.wl_buffer) else {
            return;
        };
        wl_buf
    };

    let wl_surface = gl.surface.wl_surface;
    let wl_display = gl.surface.wl_display;

    backend.wl_surface_attach(wl_surface, wl_buffer, 0, 0);
    backend.wl_surface_damage(wl_surface, 0, 0, desc.width, desc.height);
    backend.wl_surface_commit(wl_surface);

    if let Some(queue) = wl_queue {
        let _ = backend.wl_display_roundtrip_queue(wl_display, queue);
    }
}

/// Mirrors `FreePrev`.
pub fn free_prev<B: EglGbmBackend>(gl: &mut VlcGl, backend: &mut B) {
    let Some(sys) = gl.sys.as_mut() else {
        return;
    };
    if let (Some(surface), Some(bo_prev)) = (sys.gbm.surface, sys.gbm.bo_prev.take()) {
        backend.gbm_surface_release_buffer(surface, bo_prev);
    }
}

/// Mirrors `SwapBuffers`.
pub fn swap_buffers<B: EglGbmBackend>(gl: &mut VlcGl, backend: &mut B) {
    let (gbm_surface, is_current, display, egl_surface, context) = {
        let Some(sys) = gl.sys.as_ref() else {
            return;
        };
        (
            sys.gbm.surface,
            sys.egl.is_current,
            sys.egl.display,
            sys.egl.surface,
            sys.egl.context,
        )
    };

    let Some(gbm_surface) = gbm_surface else {
        return;
    };

    if !backend.gbm_surface_has_free_buffers(gbm_surface) {
        gl.log(LogLevel::Warn, "no free buffers");
        return;
    }

    if let (Some(display), Some(egl_surface)) = (display, egl_surface) {
        if !is_current {
            let s_read = backend.egl_get_current_surface(EGL_READ);
            let s_draw = backend.egl_get_current_surface(EGL_DRAW);
            let previous_context = backend.egl_get_current_context();

            backend.egl_make_current(display, Some(egl_surface), Some(egl_surface), context);
            backend.egl_swap_buffers(display, egl_surface);
            backend.gl_finish();

            backend.egl_make_current(display, s_draw, s_read, previous_context);
        } else {
            backend.egl_swap_buffers(display, egl_surface);
            backend.gl_finish();
        }
    }

    lock_next(gl, backend);
    bind_buffer(gl, backend);
    free_prev(gl, backend);
}

/// Mirrors `DestroySurface`.
pub fn destroy_surface<B: EglGbmBackend>(gl: &mut VlcGl, backend: &mut B) {
    if let Some(sys) = gl.sys.as_mut() {
        release_all_bo_data(sys, backend);
        if let Some(surface) = sys.gbm.surface.take() {
            backend.gbm_surface_destroy(surface);
        }
    }
}

/// Mirrors `MatchEglConfigToGBM`.
pub fn match_egl_config_to_gbm(
    configs: &[EglConfigDescriptor],
    target_format: i32,
) -> Option<EglConfig> {
    configs
        .iter()
        .find(|cfg| cfg.native_visual_id == target_format)
        .map(|cfg| cfg.handle)
}

/// Mirrors `FindEglConfig`.
pub fn find_egl_config<B: EglGbmBackend>(
    gl: &mut VlcGl,
    backend: &mut B,
    need_alpha: bool,
) -> bool {
    let Some(display) = gl.sys.as_ref().and_then(|s| s.egl.display) else {
        return false;
    };

    let Ok(all_configs) = backend.egl_get_configs(display) else {
        return false;
    };
    if all_configs.is_empty() {
        return false;
    }

    let required_alpha = if need_alpha { 8 } else { 0 };
    let required_renderable = match gl.api_type {
        VlcGlApiType::OpenGlEs2 => EGL_OPENGL_ES2_BIT,
        VlcGlApiType::OpenGl => EGL_OPENGL_BIT,
    };

    let chosen: Vec<EglConfigDescriptor> = all_configs
        .into_iter()
        .filter(|cfg| {
            cfg.red_size >= 8
                && cfg.green_size >= 8
                && cfg.blue_size >= 8
                && cfg.alpha_size >= required_alpha
                && (cfg.renderable_type & required_renderable) == required_renderable
                && (cfg.surface_type & EGL_WINDOW_BIT) == EGL_WINDOW_BIT
        })
        .collect();

    if chosen.is_empty() {
        gl.log(LogLevel::Error, "cannot choose EGL configuration");
        return false;
    }

    const RGBA_FORMATS: [u32; 1] = [GBM_FORMAT_ARGB8888];
    const RGB_FORMATS: [u32; 2] = [GBM_FORMAT_XRGB8888, GBM_FORMAT_ARGB8888];

    let formats: &[u32] = if need_alpha {
        &RGBA_FORMATS
    } else {
        &RGB_FORMATS
    };

    let mut matched_config = None;
    let mut matched_format = 0u32;

    for &gbm_format in formats {
        if let Some(cfg) = match_egl_config_to_gbm(&chosen, gbm_format as i32) {
            matched_config = Some(cfg);
            matched_format = gbm_format;
            break;
        }
    }

    let Some(config) = matched_config else {
        gl.log(
            LogLevel::Error,
            "cannot choose EGL configuration matching gbm format",
        );
        return false;
    };

    if let Some(sys) = gl.sys.as_mut() {
        sys.gbm.format = matched_format;
        sys.egl.config = Some(config);
    }

    true
}

/// Mirrors `OpenDrmDevice`.
pub fn open_drm_device<B: EglGbmBackend>(
    gl: &mut VlcGl,
    backend: &mut B,
    target_device: Option<&DrmDeviceInfo>,
) -> bool {
    let devices = backend.drm_get_devices();
    let mut render_node: Option<String> = None;

    for dev in devices.iter().take(MAX_DRM_DEVICES) {
        if let Some(target) = target_device {
            if target.dev_id != dev.dev_id {
                continue;
            }
        }
        if (dev.available_nodes & (1 << DRM_NODE_RENDER)) == 0 {
            continue;
        }
        if let Some(path) = dev.render_node.as_ref() {
            render_node = Some(path.clone());
            break;
        }
    }

    let Some(node_path) = render_node else {
        return false;
    };

    gl.log(LogLevel::Debug, format!("open drm device {node_path}"));
    let Ok(fd) = backend.vlc_open_rw(&node_path) else {
        gl.log(
            LogLevel::Error,
            format!("can't open drm device {node_path}"),
        );
        return false;
    };

    let gbm_device = backend.gbm_create_device(fd);
    let created = gbm_device.is_some();
    if let Some(sys) = gl.sys.as_mut() {
        sys.gbm.device = gbm_device;
    }
    created
}

/// Mirrors `linux_dmabuf_feedback_handle_main_device`.
pub fn linux_dmabuf_feedback_handle_main_device<B: EglGbmBackend>(
    gl: &mut VlcGl,
    backend: &mut B,
    dev_id: u64,
) {
    let Some(drm_dev) = backend.drm_get_device_from_dev_id(dev_id) else {
        gl.log(LogLevel::Warn, "unable to open main device");
        return;
    };

    if let Some(sys) = gl.sys.as_ref() {
        assert!(sys.gbm.device.is_none());
    }

    let _ = open_drm_device(gl, backend, Some(&drm_dev));
}

/// Dispatches a `zwp_linux_dmabuf_feedback_v1_listener` event.
pub fn dispatch_dmabuf_feedback_event<B: EglGbmBackend>(
    gl: &mut VlcGl,
    backend: &mut B,
    event: DmabufFeedbackEvent,
) {
    match event {
        DmabufFeedbackEvent::Done
        | DmabufFeedbackEvent::FormatTable { .. }
        | DmabufFeedbackEvent::TrancheDone
        | DmabufFeedbackEvent::TrancheTargetDevice { .. }
        | DmabufFeedbackEvent::TrancheFormats { .. }
        | DmabufFeedbackEvent::TrancheFlags { .. } => {}
        DmabufFeedbackEvent::MainDevice { dev_id } => {
            linux_dmabuf_feedback_handle_main_device(gl, backend, dev_id);
        }
    }
}

/// Mirrors `registry_global_cb`.
pub fn registry_global_cb<B: EglGbmBackend>(
    gl: &mut VlcGl,
    backend: &mut B,
    global: &WlRegistryGlobal,
) -> Vec<DmabufFeedbackEvent> {
    if global.iface != "zwp_linux_dmabuf_v1" {
        return Vec::new();
    }

    if global.version < ZWP_LINUX_DMABUF_V1_MIN_VERSION {
        gl.log(LogLevel::Warn, "unsupported zwp_linux_dmabuf_v1 version");
        return Vec::new();
    }

    let Some((dmabuf, feedback, events)) = backend.wl_registry_bind_dmabuf(global.id, 4) else {
        return Vec::new();
    };

    if let Some(sys) = gl.sys.as_mut() {
        sys.wayland.dmabuf = Some(dmabuf);
        sys.wayland.feedback = Some(feedback);
        sys.wayland.need_roundtrip = true;
    }

    events
}

/// Mirrors `GetWaylandRegistryInfo`.
pub fn get_wayland_registry_info<B: EglGbmBackend>(gl: &mut VlcGl, backend: &mut B) -> bool {
    let wl_display = gl.surface.wl_display;
    let Some(wl_queue) = backend.wl_display_create_queue(wl_display) else {
        return false;
    };

    if let Some(sys) = gl.sys.as_mut() {
        sys.wayland.wl_queue = Some(wl_queue);
    }

    let Some(globals) = backend.wl_registry_discover(wl_display, wl_queue) else {
        return false;
    };

    let mut pending_feedback_events = Vec::new();
    for global in &globals {
        pending_feedback_events.extend(registry_global_cb(gl, backend, global));
    }

    if let Some(sys) = gl.sys.as_mut() {
        sys.wayland.need_roundtrip = true;
    }

    // Drain roundtrip iterations until `need_roundtrip` settles.
    loop {
        let should_roundtrip = gl
            .sys
            .as_ref()
            .map(|s| s.wayland.need_roundtrip)
            .unwrap_or(false);
        if !should_roundtrip {
            break;
        }
        if let Some(sys) = gl.sys.as_mut() {
            sys.wayland.need_roundtrip = false;
        }
        for ev in pending_feedback_events.drain(..) {
            dispatch_dmabuf_feedback_event(gl, backend, ev);
        }
        let roundtrip_events = backend.wl_display_roundtrip_queue(wl_display, wl_queue);
        for ev in roundtrip_events {
            dispatch_dmabuf_feedback_event(gl, backend, ev);
        }
    }

    gl.sys
        .as_ref()
        .and_then(|s| s.gbm.device)
        .is_some()
}

/// Mirrors `OpenDisplay`.
pub fn open_display<B: EglGbmBackend>(
    gl: &mut VlcGl,
    backend: &mut B,
    client_exts: &str,
) -> Option<EglDisplay> {
    if !check_client_ext(client_exts, "EGL_KHR_platform_gbm") {
        return None;
    }

    if !get_wayland_registry_info(gl, backend) {
        gl.log(LogLevel::Info, "can't find gbm device");
        return None;
    }

    let Some(gbm_device) = gl.sys.as_ref().and_then(|s| s.gbm.device) else {
        gl.log(LogLevel::Error, "can't create GBM device");
        return None;
    };

    let display = backend.egl_get_platform_display_gbm(gbm_device);
    if display.is_none() {
        gl.log(LogLevel::Error, "can't get egl display from gbm device");
        if let Some(sys) = gl.sys.as_mut() {
            if let Some(dev) = sys.gbm.device.take() {
                let fd = backend.gbm_device_get_fd(dev);
                backend.gbm_device_destroy(dev);
                backend.close_fd(fd);
            }
        }
        return None;
    }

    display
}

/// Mirrors `ReleaseDisplay`.
pub fn release_display<B: EglGbmBackend>(gl: &mut VlcGl, backend: &mut B) {
    let Some(sys) = gl.sys.as_mut() else {
        return;
    };

    if let Some(feedback) = sys.wayland.feedback.take() {
        backend.zwp_linux_dmabuf_feedback_destroy(feedback);
    }

    if let Some(dmabuf) = sys.wayland.dmabuf.take() {
        backend.zwp_linux_dmabuf_destroy(dmabuf);
    }

    if let Some(device) = sys.gbm.device.take() {
        let fd = backend.gbm_device_get_fd(device);
        backend.gbm_device_destroy(device);
        backend.close_fd(fd);
    }

    if let Some(wl_queue) = sys.wayland.wl_queue.take() {
        backend.wl_event_queue_destroy(wl_queue);
    }
}

/// Mirrors `GetSymbol`.
pub fn get_symbol<B: EglGbmBackend>(backend: &mut B, procname: &str) -> Option<usize> {
    backend.egl_get_proc_address(procname)
}

/// Mirrors `Close`.
pub fn close<B: EglGbmBackend>(gl: &mut VlcGl, backend: &mut B) {
    let had_surface = if let Some(sys) = gl.sys.as_mut() {
        if let (Some(display), Some(context)) = (sys.egl.display, sys.egl.context.take()) {
            backend.egl_destroy_context(display, context);
        }

        if let (Some(display), Some(surface)) = (sys.egl.display, sys.egl.surface.take()) {
            backend.egl_destroy_surface(display, surface);
            true
        } else {
            false
        }
    } else {
        false
    };

    if had_surface {
        destroy_surface(gl, backend);
    }

    if let Some(sys) = gl.sys.as_mut() {
        if let Some(display) = sys.egl.display.take() {
            backend.egl_terminate(display);
        }
    }

    release_display(gl, backend);
    gl.sys = None;
    gl.ops = None;
}

/// Mirrors `InitEGL` using `std::sync::Once` for one-time client initialization.
pub fn init_egl<B: EglGbmBackend>(backend: &mut B) -> EglClientGlobalState {
    EGL_INIT_ONCE.call_once(|| {
        let exts = backend.egl_query_client_extensions().unwrap_or_default();
        let has_get_platform_display_ext = backend
            .egl_get_proc_address("eglGetPlatformDisplayEXT")
            .is_some();
        let has_create_platform_window_surface_ext = backend
            .egl_get_proc_address("eglCreatePlatformWindowSurfaceEXT")
            .is_some();
        let has_gl_finish = backend.egl_get_proc_address("glFinish").is_some();

        if let Ok(mut guard) = EGL_CLIENT_STATE.lock() {
            *guard = EglClientGlobalState {
                initialized: true,
                client_exts: exts,
                has_get_platform_display_ext,
                has_create_platform_window_surface_ext,
                has_gl_finish,
            };
        }
    });

    EGL_CLIENT_STATE
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default()
}

/// Helper for isolated testing / deterministic client extension probing without locking the process-wide `Once`.
pub fn probe_egl_client_state<B: EglGbmBackend>(backend: &mut B) -> EglClientGlobalState {
    EglClientGlobalState {
        initialized: true,
        client_exts: backend.egl_query_client_extensions().unwrap_or_default(),
        has_get_platform_display_ext: backend
            .egl_get_proc_address("eglGetPlatformDisplayEXT")
            .is_some(),
        has_create_platform_window_surface_ext: backend
            .egl_get_proc_address("eglCreatePlatformWindowSurfaceEXT")
            .is_some(),
        has_gl_finish: backend.egl_get_proc_address("glFinish").is_some(),
    }
}

/// Core `Open` implementation parameterized by client extension state so unit tests remain isolated.
pub fn open_with_client_state<B: EglGbmBackend>(
    gl: &mut VlcGl,
    backend: &mut B,
    api: &GlApi,
    width: u32,
    height: u32,
    gl_cfg: &VlcGlCfg,
    client_state: &EglClientGlobalState,
) -> VlcResult<()> {
    // Only wayland surfaces are supported.
    if gl.surface.window_type != VlcWindowType::Wayland {
        return Err(VlcError::Generic(
            "only wayland surfaces are supported".to_string(),
        ));
    }

    gl.sys = Some(Box::new(VlcGlSys::default()));
    gl.log(
        LogLevel::Debug,
        format!("EGL client extensions: {}", client_state.client_exts),
    );

    let Some(display) = open_display(gl, backend, &client_state.client_exts) else {
        gl.sys = None;
        return Err(VlcError::Unsupported(
            "cannot open EGL GBM display".to_string(),
        ));
    };

    if let Some(sys) = gl.sys.as_mut() {
        sys.egl.display = Some(display);
    }

    let Ok((major, minor)) = backend.egl_initialize(display) else {
        close(gl, backend);
        return Err(VlcError::Generic("eglInitialize failed".to_string()));
    };

    let version = backend
        .egl_query_string(display, EGL_VERSION)
        .unwrap_or_default();
    let vendor = backend
        .egl_query_string(display, EGL_VENDOR)
        .unwrap_or_default();
    gl.log(
        LogLevel::Debug,
        format!("EGL version {version} by {vendor}"),
    );

    let ext = backend
        .egl_query_string(display, EGL_EXTENSIONS)
        .unwrap_or_default();
    if !ext.is_empty() {
        gl.log(LogLevel::Debug, format!("EGL display extensions: {ext}"));
    }

    if major != 1 || minor < api.min_minor || !check_api(backend, display, api.name) {
        gl.log(LogLevel::Error, format!("cannot select {} API", api.name));
        close(gl, backend);
        return Err(VlcError::Generic(format!("cannot select {} API", api.name)));
    }

    let has_device_enum = check_client_ext(&client_state.client_exts, "EGL_EXT_device_enumeration");
    let has_device_query = check_client_ext(&client_state.client_exts, "EGL_EXT_device_query");

    if has_device_query && has_device_enum {
        display_available_devices(gl, backend);
        if let Some(device) = backend.egl_query_display_attrib_device_ext(display) {
            gl.log(LogLevel::Debug, "Using EGL device:");
            log_device_info(gl, backend, device);
        } else {
            gl.log(LogLevel::Debug, "could not query the EGL device in use");
        }
    }

    let has_query_driver = check_display_ext(backend, display, "EGL_MESA_query_driver");
    if has_query_driver {
        let driver = backend
            .egl_get_display_driver_name(display)
            .unwrap_or_else(|| "unknown".to_string());
        gl.log(LogLevel::Debug, format!("Using EGL driver: {driver}"));
    } else {
        gl.log(LogLevel::Debug, "EGL_MESA_query_driver is unavailable");
    }

    if !find_egl_config(gl, backend, gl_cfg.need_alpha) {
        close(gl, backend);
        return Err(VlcError::Generic(
            "cannot choose EGL configuration".to_string(),
        ));
    }

    let egl_surface = create_surface(gl, backend, width, height);
    let Some(egl_surface) = egl_surface else {
        gl.log(LogLevel::Error, "cannot create EGL window surface");
        close(gl, backend);
        return Err(VlcError::Generic(
            "cannot create EGL window surface".to_string(),
        ));
    };
    if let Some(sys) = gl.sys.as_mut() {
        sys.egl.surface = Some(egl_surface);
    }

    if !backend.egl_bind_api(api.api) {
        gl.log(LogLevel::Error, "cannot bind EGL API");
        close(gl, backend);
        return Err(VlcError::Generic("cannot bind EGL API".to_string()));
    }

    let config = gl
        .sys
        .as_ref()
        .and_then(|s| s.egl.config)
        .ok_or_else(|| VlcError::Generic("missing EGL config".to_string()))?;

    let Some(ctx) = backend.egl_create_context(display, config, None, &api.attr) else {
        gl.log(LogLevel::Error, "cannot create EGL context");
        close(gl, backend);
        return Err(VlcError::Generic("cannot create EGL context".to_string()));
    };

    if let Some(sys) = gl.sys.as_mut() {
        sys.egl.context = Some(ctx);
    }

    gl.ops = Some(VlcGlOperations::EGL_GBM_OPS);
    Ok(())
}

/// Mirrors `Open`.
pub fn open<B: EglGbmBackend>(
    gl: &mut VlcGl,
    backend: &mut B,
    api: &GlApi,
    width: u32,
    height: u32,
    gl_cfg: &VlcGlCfg,
) -> VlcResult<()> {
    if gl.surface.window_type != VlcWindowType::Wayland {
        return Err(VlcError::Generic(
            "only wayland surfaces are supported".to_string(),
        ));
    }
    let client_state = init_egl(backend);
    open_with_client_state(gl, backend, api, width, height, gl_cfg, &client_state)
}

/// Mirrors `OpenGLES2`.
pub fn open_gles2<B: EglGbmBackend>(
    gl: &mut VlcGl,
    backend: &mut B,
    width: u32,
    height: u32,
    gl_cfg: &VlcGlCfg,
) -> VlcResult<()> {
    open(gl, backend, &GL_API_GLES2, width, height, gl_cfg)
}

/// Mirrors `OpenGL`.
pub fn open_gl<B: EglGbmBackend>(
    gl: &mut VlcGl,
    backend: &mut B,
    width: u32,
    height: u32,
    gl_cfg: &VlcGlCfg,
) -> VlcResult<()> {
    open(gl, backend, &GL_API_OPENGL, width, height, gl_cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockBackend {
        client_exts: String,
        display_exts: String,
        client_apis: String,
        egl_version: (i32, i32),
        dmabuf_version: u32,
        reject_scanout_flag: bool,
        free_buffers: bool,
        next_handle: u64,
        next_fd: i32,
        open_fds: Vec<i32>,
        closed_fds: Vec<i32>,
        bo_pool: Vec<GbmBoHandle>,
        bo_descriptors: HashMap<GbmBoHandle, GbmBoDescriptor>,
        configs: Vec<EglConfigDescriptor>,
        current_draw: Option<EglSurface>,
        current_read: Option<EglSurface>,
        current_ctx: Option<EglContext>,
        make_current_history: Vec<(Option<EglSurface>, Option<EglSurface>, Option<EglContext>)>,
        attached_buffers: Vec<WlBufferHandle>,
        released_bos: Vec<GbmBoHandle>,
        destroyed_wl_buffers: Vec<WlBufferHandle>,
        param_adds: Vec<(i32, u32, u32, u32, u32, u32)>,
        surface_create_flags: Vec<u32>,
        gl_finish_calls: usize,
        swap_calls: usize,
    }

    impl MockBackend {
        fn standard() -> Self {
            Self {
                client_exts: "EGL_KHR_platform_gbm EGL_EXT_device_enumeration EGL_EXT_device_query".to_string(),
                display_exts: "EGL_KHR_image_base EGL_MESA_query_driver".to_string(),
                client_apis: "OpenGL OpenGL_ES".to_string(),
                egl_version: (1, 5),
                dmabuf_version: 4,
                reject_scanout_flag: false,
                free_buffers: true,
                next_handle: 100,
                next_fd: 10,
                configs: vec![
                    EglConfigDescriptor {
                        handle: EglConfig(1),
                        red_size: 8,
                        green_size: 8,
                        blue_size: 8,
                        alpha_size: 0,
                        renderable_type: EGL_OPENGL_BIT | EGL_OPENGL_ES2_BIT,
                        surface_type: EGL_WINDOW_BIT,
                        native_visual_id: GBM_FORMAT_XRGB8888 as i32,
                    },
                    EglConfigDescriptor {
                        handle: EglConfig(2),
                        red_size: 8,
                        green_size: 8,
                        blue_size: 8,
                        alpha_size: 8,
                        renderable_type: EGL_OPENGL_BIT | EGL_OPENGL_ES2_BIT,
                        surface_type: EGL_WINDOW_BIT,
                        native_visual_id: GBM_FORMAT_ARGB8888 as i32,
                    },
                ],
                ..Default::default()
            }
        }

        fn alloc_id(&mut self) -> u64 {
            self.next_handle += 1;
            self.next_handle
        }
    }

    impl EglGbmBackend for MockBackend {
        fn egl_query_client_extensions(&mut self) -> Option<String> {
            Some(self.client_exts.clone())
        }

        fn egl_get_proc_address(&mut self, procname: &str) -> Option<usize> {
            match procname {
                "eglGetPlatformDisplayEXT"
                | "eglCreatePlatformWindowSurfaceEXT"
                | "glFinish" => Some(0x1234),
                _ => None,
            }
        }

        fn egl_get_platform_display_gbm(
            &mut self,
            _gbm_device: GbmDeviceHandle,
        ) -> Option<EglDisplay> {
            Some(EglDisplay(self.alloc_id()))
        }

        fn egl_initialize(&mut self, _display: EglDisplay) -> Result<(i32, i32), ()> {
            Ok(self.egl_version)
        }

        fn egl_terminate(&mut self, _display: EglDisplay) {}

        fn egl_query_string(&mut self, _display: EglDisplay, name: i32) -> Option<String> {
            match name {
                EGL_VERSION => Some("1.5".to_string()),
                EGL_VENDOR => Some("Mesa Project".to_string()),
                EGL_EXTENSIONS => Some(self.display_exts.clone()),
                EGL_CLIENT_APIS => Some(self.client_apis.clone()),
                _ => None,
            }
        }

        fn egl_bind_api(&mut self, _api: u32) -> bool {
            true
        }

        fn egl_query_devices_ext(&mut self) -> Result<Vec<EglDeviceExt>, ()> {
            Ok(vec![EglDeviceExt(1)])
        }

        fn egl_query_display_attrib_device_ext(
            &mut self,
            _display: EglDisplay,
        ) -> Option<EglDeviceExt> {
            Some(EglDeviceExt(1))
        }

        fn egl_query_device_string_ext(
            &mut self,
            _device: EglDeviceExt,
            name: i32,
        ) -> Option<String> {
            match name {
                EGL_EXTENSIONS => {
                    Some("EGL_EXT_device_query_name EGL_EXT_device_drm_render_node".to_string())
                }
                EGL_VENDOR => Some("Mesa".to_string()),
                EGL_RENDERER_EXT => Some("MockGPU".to_string()),
                EGL_DRM_RENDER_NODE_FILE_EXT => Some("/dev/dri/renderD128".to_string()),
                _ => None,
            }
        }

        fn egl_get_display_driver_name(&mut self, _display: EglDisplay) -> Option<String> {
            Some("iris".to_string())
        }

        fn egl_get_configs(&mut self, _display: EglDisplay) -> Result<Vec<EglConfigDescriptor>, ()> {
            Ok(self.configs.clone())
        }

        fn egl_create_platform_window_surface(
            &mut self,
            _display: EglDisplay,
            _config: EglConfig,
            _gbm_surface: GbmSurfaceHandle,
        ) -> Option<EglSurface> {
            Some(EglSurface(self.alloc_id()))
        }

        fn egl_destroy_surface(&mut self, _display: EglDisplay, _surface: EglSurface) {}

        fn egl_create_context(
            &mut self,
            _display: EglDisplay,
            _config: EglConfig,
            _share_context: Option<EglContext>,
            _attrib_list: &[i32; 3],
        ) -> Option<EglContext> {
            Some(EglContext(self.alloc_id()))
        }

        fn egl_destroy_context(&mut self, _display: EglDisplay, _context: EglContext) {}

        fn egl_make_current(
            &mut self,
            _display: EglDisplay,
            draw: Option<EglSurface>,
            read: Option<EglSurface>,
            context: Option<EglContext>,
        ) -> bool {
            self.current_draw = draw;
            self.current_read = read;
            self.current_ctx = context;
            self.make_current_history.push((draw, read, context));
            true
        }

        fn egl_get_current_surface(&mut self, readdraw: i32) -> Option<EglSurface> {
            if readdraw == EGL_READ {
                self.current_read
            } else {
                self.current_draw
            }
        }

        fn egl_get_current_context(&mut self) -> Option<EglContext> {
            self.current_ctx
        }

        fn egl_swap_buffers(&mut self, _display: EglDisplay, _surface: EglSurface) -> bool {
            self.swap_calls += 1;
            true
        }

        fn gl_finish(&mut self) {
            self.gl_finish_calls += 1;
        }

        fn gbm_create_device(&mut self, _fd: i32) -> Option<GbmDeviceHandle> {
            Some(GbmDeviceHandle(self.alloc_id()))
        }

        fn gbm_device_get_fd(&mut self, _device: GbmDeviceHandle) -> i32 {
            self.open_fds.first().copied().unwrap_or(10)
        }

        fn gbm_device_destroy(&mut self, _device: GbmDeviceHandle) {}

        fn gbm_surface_create(
            &mut self,
            _device: GbmDeviceHandle,
            _width: u32,
            _height: u32,
            _format: u32,
            flags: u32,
        ) -> Option<GbmSurfaceHandle> {
            self.surface_create_flags.push(flags);
            if self.reject_scanout_flag && flags != 0 {
                return None;
            }
            Some(GbmSurfaceHandle(self.alloc_id()))
        }

        fn gbm_surface_destroy(&mut self, _surface: GbmSurfaceHandle) {}

        fn gbm_surface_has_free_buffers(&mut self, _surface: GbmSurfaceHandle) -> bool {
            self.free_buffers
        }

        fn gbm_surface_lock_front_buffer(
            &mut self,
            _surface: GbmSurfaceHandle,
        ) -> Option<GbmBoHandle> {
            if !self.bo_pool.is_empty() {
                return Some(self.bo_pool.remove(0));
            }
            let bo = GbmBoHandle(self.alloc_id());
            self.next_fd += 1;
            let fd = self.next_fd;
            self.open_fds.push(fd);
            self.bo_descriptors.insert(
                bo,
                GbmBoDescriptor {
                    width: 1280,
                    height: 720,
                    format: GBM_FORMAT_XRGB8888,
                    modifier: 0x0100_0000_0000_0002,
                    planes: vec![GbmBoPlaneInfo {
                        fd,
                        stride: 5120,
                        offset: 0,
                    }],
                },
            );
            Some(bo)
        }

        fn gbm_surface_release_buffer(&mut self, _surface: GbmSurfaceHandle, bo: GbmBoHandle) {
            self.released_bos.push(bo);
        }

        fn gbm_bo_describe(&mut self, bo: GbmBoHandle) -> Option<GbmBoDescriptor> {
            self.bo_descriptors.get(&bo).cloned()
        }

        fn drm_get_devices(&mut self) -> Vec<DrmDeviceInfo> {
            vec![DrmDeviceInfo {
                dev_id: (226 << 8) | 128,
                available_nodes: 1 << DRM_NODE_RENDER,
                render_node: Some("/dev/dri/renderD128".to_string()),
            }]
        }

        fn drm_get_device_from_dev_id(&mut self, dev_id: u64) -> Option<DrmDeviceInfo> {
            Some(DrmDeviceInfo {
                dev_id,
                available_nodes: 1 << DRM_NODE_RENDER,
                render_node: Some("/dev/dri/renderD128".to_string()),
            })
        }

        fn vlc_open_rw(&mut self, _path: &str) -> Result<i32, ()> {
            self.next_fd += 1;
            let fd = self.next_fd;
            self.open_fds.push(fd);
            Ok(fd)
        }

        fn close_fd(&mut self, fd: i32) {
            self.closed_fds.push(fd);
        }

        fn wl_display_create_queue(
            &mut self,
            _display: WlDisplayHandle,
        ) -> Option<WlEventQueueHandle> {
            Some(WlEventQueueHandle(self.alloc_id()))
        }

        fn wl_event_queue_destroy(&mut self, _queue: WlEventQueueHandle) {}

        fn wl_registry_discover(
            &mut self,
            _display: WlDisplayHandle,
            _queue: WlEventQueueHandle,
        ) -> Option<Vec<WlRegistryGlobal>> {
            Some(vec![WlRegistryGlobal {
                id: 7,
                iface: "zwp_linux_dmabuf_v1".to_string(),
                version: self.dmabuf_version,
            }])
        }

        fn wl_registry_bind_dmabuf(
            &mut self,
            _id: u32,
            _version: u32,
        ) -> Option<(
            ZwpLinuxDmabufV1Handle,
            ZwpLinuxDmabufFeedbackV1Handle,
            Vec<DmabufFeedbackEvent>,
        )> {
            Some((
                ZwpLinuxDmabufV1Handle(self.alloc_id()),
                ZwpLinuxDmabufFeedbackV1Handle(self.alloc_id()),
                vec![
                    DmabufFeedbackEvent::MainDevice {
                        dev_id: (226 << 8) | 128,
                    },
                    DmabufFeedbackEvent::Done,
                ],
            ))
        }

        fn wl_display_roundtrip_queue(
            &mut self,
            _display: WlDisplayHandle,
            _queue: WlEventQueueHandle,
        ) -> Vec<DmabufFeedbackEvent> {
            Vec::new()
        }

        fn zwp_linux_dmabuf_feedback_destroy(&mut self, _feedback: ZwpLinuxDmabufFeedbackV1Handle) {}

        fn zwp_linux_dmabuf_destroy(&mut self, _dmabuf: ZwpLinuxDmabufV1Handle) {}

        fn zwp_linux_buffer_params_create(
            &mut self,
            _dmabuf: ZwpLinuxDmabufV1Handle,
        ) -> Option<ZwpLinuxBufferParamsV1Handle> {
            Some(ZwpLinuxBufferParamsV1Handle(self.alloc_id()))
        }

        fn zwp_linux_buffer_params_add(
            &mut self,
            _params: ZwpLinuxBufferParamsV1Handle,
            fd: i32,
            plane_idx: u32,
            offset: u32,
            stride: u32,
            modifier_hi: u32,
            modifier_lo: u32,
        ) {
            self.param_adds
                .push((fd, plane_idx, offset, stride, modifier_hi, modifier_lo));
        }

        fn zwp_linux_buffer_params_create_immed(
            &mut self,
            _params: ZwpLinuxBufferParamsV1Handle,
            _width: u32,
            _height: u32,
            _format: u32,
            _flags: u32,
        ) -> Option<WlBufferHandle> {
            Some(WlBufferHandle(self.alloc_id()))
        }

        fn zwp_linux_buffer_params_destroy(&mut self, _params: ZwpLinuxBufferParamsV1Handle) {}

        fn wl_buffer_destroy(&mut self, buffer: WlBufferHandle) {
            self.destroyed_wl_buffers.push(buffer);
        }

        fn wl_surface_attach(
            &mut self,
            _surface: WlSurfaceHandle,
            buffer: WlBufferHandle,
            _x: i32,
            _y: i32,
        ) {
            self.attached_buffers.push(buffer);
        }

        fn wl_surface_damage(
            &mut self,
            _surface: WlSurfaceHandle,
            _x: i32,
            _y: i32,
            _width: u32,
            _height: u32,
        ) {
        }

        fn wl_surface_commit(&mut self, _surface: WlSurfaceHandle) {}
    }

    fn wayland_window() -> VlcWindowSurface {
        VlcWindowSurface {
            window_type: VlcWindowType::Wayland,
            wl_surface: WlSurfaceHandle(1),
            wl_display: WlDisplayHandle(2),
        }
    }

    #[test]
    fn token_lookup_and_config_matching() {
        assert!(vlc_gl_str_has_token(
            Some("EGL_KHR_image EGL_KHR_platform_gbm"),
            "EGL_KHR_platform_gbm"
        ));
        assert!(!vlc_gl_str_has_token(
            Some("EGL_KHR_platform_gbm_extra"),
            "EGL_KHR_platform_gbm"
        ));
        assert!(!vlc_gl_str_has_token(None, "EGL_KHR_platform_gbm"));

        let mut backend = MockBackend::standard();
        let client_state = probe_egl_client_state(&mut backend);

        // Non-alpha OpenGL selects XRGB8888 first
        let mut gl = VlcGl::new(VlcGlApiType::OpenGl, wayland_window());
        open_with_client_state(
            &mut gl,
            &mut backend,
            &GL_API_OPENGL,
            1280,
            720,
            &VlcGlCfg { need_alpha: false },
            &client_state,
        )
        .expect("OpenGL should open");
        assert_eq!(gl.sys.as_ref().unwrap().gbm.format, GBM_FORMAT_XRGB8888);
        close(&mut gl, &mut backend);

        // Alpha OpenGL ES2 selects ARGB8888
        let mut gles = VlcGl::new(VlcGlApiType::OpenGlEs2, wayland_window());
        open_with_client_state(
            &mut gles,
            &mut backend,
            &GL_API_GLES2,
            800,
            600,
            &VlcGlCfg { need_alpha: true },
            &client_state,
        )
        .expect("OpenGLES2 should open");
        assert_eq!(gles.sys.as_ref().unwrap().gbm.format, GBM_FORMAT_ARGB8888);
        close(&mut gles, &mut backend);
    }

    #[test]
    fn nvidia_surface_fallback_and_window_type_guard() {
        let mut backend = MockBackend::standard();
        backend.reject_scanout_flag = true;
        let client_state = probe_egl_client_state(&mut backend);

        let non_wl = VlcWindowSurface {
            window_type: VlcWindowType::Other(99),
            wl_surface: WlSurfaceHandle(1),
            wl_display: WlDisplayHandle(2),
        };
        let mut bad_gl = VlcGl::new(VlcGlApiType::OpenGl, non_wl);
        assert!(
            open_with_client_state(
                &mut bad_gl,
                &mut backend,
                &GL_API_OPENGL,
                640,
                480,
                &VlcGlCfg::default(),
                &client_state,
            )
            .is_err()
        );

        let mut gl = VlcGl::new(VlcGlApiType::OpenGl, wayland_window());
        open_with_client_state(
            &mut gl,
            &mut backend,
            &GL_API_OPENGL,
            1280,
            720,
            &VlcGlCfg::default(),
            &client_state,
        )
        .expect("fallback flags=0 should succeed");
        assert_eq!(
            backend.surface_create_flags,
            vec![GBM_BO_USE_RENDERING | GBM_BO_USE_SCANOUT, 0]
        );
        close(&mut gl, &mut backend);
    }

    #[test]
    fn dmabuf_version_check_and_missing_ext_rejection() {
        let mut backend = MockBackend::standard();
        backend.dmabuf_version = 3; // <= 3 is unsupported
        let client_state = probe_egl_client_state(&mut backend);

        let mut gl = VlcGl::new(VlcGlApiType::OpenGl, wayland_window());
        let err = open_with_client_state(
            &mut gl,
            &mut backend,
            &GL_API_OPENGL,
            1280,
            720,
            &VlcGlCfg::default(),
            &client_state,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
        assert!(
            gl.logs
                .iter()
                .any(|l| l.level == LogLevel::Warn && l.message.contains("unsupported zwp_linux_dmabuf_v1"))
        );
    }

    #[test]
    fn swap_buffers_restores_context_and_cycles_bo_slots() {
        let mut backend = MockBackend::standard();
        let client_state = probe_egl_client_state(&mut backend);
        let mut gl = VlcGl::new(VlcGlApiType::OpenGl, wayland_window());
        open_with_client_state(
            &mut gl,
            &mut backend,
            &GL_API_OPENGL,
            1280,
            720,
            &VlcGlCfg::default(),
            &client_state,
        )
        .unwrap();

        // Simulate an unrelated EGL context being current before SwapBuffers.
        let prev_surf = EglSurface(999);
        let prev_ctx = EglContext(888);
        backend.current_draw = Some(prev_surf);
        backend.current_read = Some(prev_surf);
        backend.current_ctx = Some(prev_ctx);

        // Swap 5 distinct BOs so the 4 preallocated slots fill and the 5th uses dynamic fallback.
        for _ in 0..5 {
            swap_buffers(&mut gl, &mut backend);
        }

        assert_eq!(backend.swap_calls, 5);
        assert_eq!(backend.gl_finish_calls, 5);
        // Previous context/surface must be restored after non-current SwapBuffers.
        assert_eq!(backend.current_ctx, Some(prev_ctx));
        assert_eq!(backend.current_draw, Some(prev_surf));
        // 4 BOs released (bo_prev from swaps 2..=5)
        assert_eq!(backend.released_bos.len(), 4);
        // Dynamic overflow slot allocated for 5th BO
        assert_eq!(gl.sys.as_ref().unwrap().gbm.extra_bo_data.len(), 1);
        // Modifier hi/lo split verified: 0x0100_0000_0000_0002 -> (0x0100_0000, 0x0000_0002)
        assert_eq!(backend.param_adds[0].4, 0x0100_0000);
        assert_eq!(backend.param_adds[0].5, 0x0000_0002);

        resize(&mut gl, &mut backend, 1920, 1080);
        assert_eq!(backend.destroyed_wl_buffers.len(), 5);
        close(&mut gl, &mut backend);
    }
}
