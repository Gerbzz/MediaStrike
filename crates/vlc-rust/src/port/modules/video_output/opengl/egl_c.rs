//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/egl.c`.
//!
//! Upstream file: `modules/video_output/opengl/egl.c` (~902 LOC)
//! Copyright (C) 2010-2014 Rémi Denis-Courmont (upstream VLC)
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! EGL OpenGL / OpenGL ES 2 extension module for VLC video output.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::prelude::*;

// ============================================================================
// EGL & Platform Constants
// ============================================================================

pub type EglInt = i32;
pub type EglEnum = u32;
pub type EglAttrib = isize;

pub const EGL_FALSE: EglInt = 0;
pub const EGL_TRUE: EglInt = 1;

pub const EGL_NONE: EglInt = 0x3038;
pub const EGL_ATTRIB_NONE: EglAttrib = 0x3038;

// Config attributes
pub const EGL_ALPHA_SIZE: EglInt = 0x3021;
pub const EGL_BLUE_SIZE: EglInt = 0x3022;
pub const EGL_GREEN_SIZE: EglInt = 0x3023;
pub const EGL_RED_SIZE: EglInt = 0x3024;
pub const EGL_NATIVE_VISUAL_ID: EglInt = 0x302E;
pub const EGL_RENDERABLE_TYPE: EglInt = 0x3040;

// QueryString / Surface / Engine constants
pub const EGL_VENDOR: EglInt = 0x3053;
pub const EGL_VERSION: EglInt = 0x3054;
pub const EGL_EXTENSIONS: EglInt = 0x3055;
pub const EGL_HEIGHT: EglInt = 0x3056;
pub const EGL_DRAW: EglInt = 0x3059;
pub const EGL_READ: EglInt = 0x305A;
pub const EGL_CORE_NATIVE_ENGINE: EglEnum = 0x305B;
pub const EGL_CLIENT_APIS: EglInt = 0x308D;

// Context attributes & client APIs
pub const EGL_CONTEXT_CLIENT_VERSION: EglInt = 0x3098;
pub const EGL_OPENGL_ES_API: EglEnum = 0x30A0;
pub const EGL_OPENVG_API: EglEnum = 0x30A1;
pub const EGL_OPENGL_API: EglEnum = 0x30A2;

pub const EGL_OPENGL_ES2_BIT: EglInt = 0x0004;
pub const EGL_OPENGL_BIT: EglInt = 0x0008;

// Platform & device extensions
pub const EGL_PLATFORM_X11_KHR: EglEnum = 0x31D5;
pub const EGL_PLATFORM_X11_EXT: EglEnum = 0x31D5;
pub const EGL_PLATFORM_X11_SCREEN_KHR: EglInt = 0x31D6;
pub const EGL_PLATFORM_X11_SCREEN_EXT: EglInt = 0x31D6;
pub const EGL_PLATFORM_WAYLAND_KHR: EglEnum = 0x31D8;
pub const EGL_PLATFORM_WAYLAND_EXT: EglEnum = 0x31D8;
pub const EGL_PLATFORM_XCB_EXT: EglEnum = 0x31DC;
pub const EGL_PLATFORM_XCB_SCREEN_EXT: EglInt = 0x31DE;
pub const EGL_DEVICE_EXT: EglInt = 0x322C;
pub const EGL_DRM_DEVICE_FILE_EXT: EglInt = 0x3233;
pub const EGL_TRACK_REFERENCES_KHR: EglAttrib = 0x3352;
pub const EGL_RENDERER_EXT: EglInt = 0x335F;
pub const EGL_DRM_RENDER_NODE_FILE_EXT: EglInt = 0x3377;

// Android / X11 / XCB constants mirrored from upstream platform branches
pub const AWH_CAPS_SURFACE_VIEW: i32 = 0x0001;
pub const AHARDWAREBUFFER_FORMAT_BLOB: i32 = 0x21;

pub const XCB_GRAVITY_NORTH_WEST: u32 = 1;
pub const XCB_WINDOW_CLASS_INPUT_OUTPUT: u16 = 1;
pub const XCB_CW_BACK_PIXEL: u32 = 1 << 1;
pub const XCB_CW_BORDER_PIXEL: u32 = 1 << 3;
pub const XCB_CW_BIT_GRAVITY: u32 = 1 << 4;
pub const XCB_CW_COLORMAP: u32 = 1 << 13;
pub const XCB_CONFIG_WINDOW_WIDTH: u16 = 1 << 2;
pub const XCB_CONFIG_WINDOW_HEIGHT: u16 = 1 << 3;

// VLC module priorities & descriptors
pub const VLC_PRIORITY_DEFAULT: i32 = 50;
pub const VLC_PRIORITY_XCB: i32 = 60;
pub const EGL_MODULE_SHORTNAME: &str = "EGL";
pub const EGL_MODULE_DESCRIPTION: &str = "EGL extension for OpenGL";
pub const EGL_MODULE_SUBCATEGORY: &str = "VIDEO_VOUT";
pub const EGL_MODULE_SHORTCUT: &str = "egl";

// ============================================================================
// Opaque Handle Types & Window / API Descriptors
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglDisplay(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglSurface(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglContext(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglConfig(pub u64);

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EglDevice(pub u64);

/// Target window system matching `#ifdef USE_PLATFORM_*` branches in `egl.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum EglPlatform {
    Wayland,
    X11,
    Xcb,
    Android,
    Win32,
}

impl EglPlatform {
    /// Returns the VLC module priority for this platform.
    pub const fn module_priority(self) -> i32 {
        match self {
            Self::Xcb => VLC_PRIORITY_XCB,
            _ => VLC_PRIORITY_DEFAULT,
        }
    }

    /// Returns whether the platform provides a `resize` callback (`Resize` is
    /// defined as `NULL` on Android and Win32 in `egl.c`).
    pub const fn supports_resize(self) -> bool {
        matches!(self, Self::Wayland | Self::X11 | Self::Xcb)
    }
}

/// VLC window type (`enum vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcWindowType {
    Wayland,
    Xid,
    AndroidNative,
    Hwnd,
    Other,
}

/// Native window descriptor corresponding to `vlc_window_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcWindow {
    pub window_type: VlcWindowType,
    pub display_name: Option<String>,
    pub native_display_id: u64,
    pub native_window_id: u64,
    pub android_id: u32,
    pub x11_screen: i32,
    pub x11_default_screen: i32,
    pub black_pixel: u32,
}

impl Default for VlcWindow {
    fn default() -> Self {
        Self {
            window_type: VlcWindowType::Other,
            display_name: None,
            native_display_id: 0,
            native_window_id: 0,
            android_id: 0,
            x11_screen: 0,
            x11_default_screen: 0,
            black_pixel: 0,
        }
    }
}

/// OpenGL surface configuration (`struct vlc_gl_cfg`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VlcGlCfg {
    pub need_alpha: bool,
}

/// OpenGL API selection descriptor (`struct gl_api` in `egl.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GlApi {
    pub name: &'static str,
    pub api: EglEnum,
    pub min_minor: EglInt,
    pub render_bit: EglInt,
    pub attr: &'static [EglInt],
}

pub const GL_API_OPENGL: GlApi = GlApi {
    name: "OpenGL",
    api: EGL_OPENGL_API,
    min_minor: 4,
    render_bit: EGL_OPENGL_BIT,
    attr: &[EGL_NONE],
};

pub const GL_API_OPENGL_ES2: GlApi = GlApi {
    name: "OpenGL_ES",
    api: EGL_OPENGL_ES_API,
    min_minor: 4,
    render_bit: EGL_OPENGL_ES2_BIT,
    attr: &[EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE],
};

/// Log severity mirroring VLC `msg_Dbg` / `msg_Warn` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Warning,
    Error,
}

/// Recorded log message for diagnostics and verification.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// XCB screen / depth / visual metadata used by `GetScreenNum` and `VisualIdToDepth`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XcbVisualInfo {
    pub visual_id: u32,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XcbDepthInfo {
    pub depth: u8,
    pub visuals: Vec<XcbVisualInfo>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XcbScreenInfo {
    pub screen_id: u64,
    pub black_pixel: u32,
    pub allowed_depths: Vec<XcbDepthInfo>,
}

/// Platform-specific handle state inside `vlc_gl_sys_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PlatformHandle {
    None,
    Wayland {
        wl_egl_window: u64,
    },
    X11 {
        x11_display: u64,
        x11_black_pixel: u32,
        x11_win: u64,
    },
    Xcb {
        conn: u64,
        xcb_black_pixel: u32,
        xcb_win: u64,
    },
    Android {
        anative_window: u64,
        android_id: u32,
    },
    Win32 {
        hwnd: u64,
    },
}

/// Private EGL state (`struct vlc_gl_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcGlSys {
    pub display: Option<EglDisplay>,
    pub surface: Option<EglSurface>,
    pub context: Option<EglContext>,
    pub platform: PlatformHandle,
    pub is_current: bool,
}

impl Default for VlcGlSys {
    fn default() -> Self {
        Self {
            display: None,
            surface: None,
            context: None,
            platform: PlatformHandle::None,
            is_current: false,
        }
    }
}

/// Cached client capabilities initialized once via `InitEGL`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct EglClientCaps {
    pub client_exts: String,
    pub has_get_platform_display_ext: bool,
    pub has_create_platform_window_surface_ext: bool,
}

/// Active GL operations table mirroring `struct vlc_gl_operations`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcGlOperationsInfo {
    pub has_make_current: bool,
    pub has_release_current: bool,
    pub has_resize: bool,
    pub has_swap: bool,
    pub has_get_proc_address: bool,
    pub has_close: bool,
}

/// Submodule descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: &'static str,
    pub capability: &'static str,
    pub priority: i32,
    pub shortcut: &'static str,
}

/// Returns the two module descriptors declared at the bottom of `egl.c`
/// (OpenGL and OpenGL ES 2).
pub const fn egl_module_descriptors(platform: EglPlatform) -> [VlcModuleDescriptor; 2] {
    let priority = platform.module_priority();
    [
        VlcModuleDescriptor {
            shortname: EGL_MODULE_SHORTNAME,
            description: EGL_MODULE_DESCRIPTION,
            subcategory: EGL_MODULE_SUBCATEGORY,
            capability: "opengl",
            priority,
            shortcut: EGL_MODULE_SHORTCUT,
        },
        VlcModuleDescriptor {
            shortname: EGL_MODULE_SHORTNAME,
            description: EGL_MODULE_DESCRIPTION,
            subcategory: EGL_MODULE_SUBCATEGORY,
            capability: "opengl es2",
            priority,
            shortcut: EGL_MODULE_SHORTCUT,
        },
    ]
}

// ============================================================================
// Pure Utility & Helper Functions
// ============================================================================

/// Equivalent to `vlc_gl_StrHasToken(list, token)`.
///
/// Checks whether `token` is present as a space-delimited token in `list`.
pub fn vlc_gl_str_has_token(list: Option<&str>, token: &str) -> bool {
    let Some(list) = list else {
        return false;
    };
    if token.is_empty() || token.contains(char::is_whitespace) {
        return false;
    }
    list.split_ascii_whitespace().any(|entry| entry == token)
}

/// Equivalent to `CheckClientExt`.
pub fn check_client_ext(client_exts: &str, name: &str) -> bool {
    vlc_gl_str_has_token(Some(client_exts), name)
}

/// Builds the EGL config attribute list used in `Open()`.
pub fn build_egl_config_attribs(api: &GlApi, gl_cfg: &VlcGlCfg) -> Vec<EglInt> {
    vec![
        EGL_RED_SIZE,
        5,
        EGL_GREEN_SIZE,
        5,
        EGL_BLUE_SIZE,
        5,
        EGL_ALPHA_SIZE,
        if gl_cfg.need_alpha { 5 } else { 0 },
        EGL_RENDERABLE_TYPE,
        api.render_bit,
        EGL_NONE,
    ]
}

/// Equivalent to `GetScreenNum` in the XCB branch of `egl.c`.
pub fn xcb_get_screen_num(screens: &[XcbScreenInfo], target_screen_id: u64) -> Option<usize> {
    screens.iter().position(|s| s.screen_id == target_screen_id)
}

/// Equivalent to `VisualIdToDepth` in the XCB branch of `egl.c`.
pub fn xcb_visual_id_to_depth(screens: &[XcbScreenInfo], vid: u32) -> u8 {
    for screen in screens {
        for depth_info in &screen.allowed_depths {
            if depth_info.visuals.iter().any(|v| v.visual_id == vid) {
                return depth_info.depth;
            }
        }
    }
    0
}

// ============================================================================
// Safe Pure-Rust Backend Trait
// ============================================================================

/// Platform-native & EGL operations abstracted behind a safe Rust trait so that
/// the complete `egl.c` state machine, extension queries, surface creation,
/// save/restore swap & resize logic, and teardown run without FFI or `unsafe`.
pub trait EglBackend {
    fn platform(&self) -> EglPlatform;

    // Core EGL queries & proc lookup
    fn query_string(&self, dpy: Option<EglDisplay>, name: EglInt) -> Option<&str>;
    fn has_proc(&self, procname: &str) -> bool;
    fn get_proc_address(&self, procname: &str) -> Option<u64>;

    // Display lifecycle
    fn get_display(&mut self, native_display: u64) -> Option<EglDisplay>;
    fn get_platform_display(
        &mut self,
        platform: EglEnum,
        native_display: u64,
        attribs: &[EglAttrib],
    ) -> Option<EglDisplay>;
    fn initialize(&mut self, dpy: EglDisplay) -> Result<(EglInt, EglInt), VlcError>;
    fn terminate(&mut self, dpy: EglDisplay) -> bool;

    // Device & driver inspection
    fn query_devices(&self) -> Result<Vec<EglDevice>, VlcError>;
    fn query_device_string(&self, device: EglDevice, name: EglInt) -> Option<&str>;
    fn query_display_attrib(&self, dpy: EglDisplay, attribute: EglInt) -> Option<EglAttrib>;
    fn get_display_driver_name(&self, dpy: EglDisplay) -> Option<&str>;

    // Config, API, surface & context
    fn choose_config(&mut self, dpy: EglDisplay, attribs: &[EglInt]) -> Option<EglConfig>;
    fn get_config_attrib(&self, dpy: EglDisplay, cfg: EglConfig, attribute: EglInt) -> Option<EglInt>;
    fn bind_api(&mut self, api: EglEnum) -> bool;
    fn create_window_surface(
        &mut self,
        dpy: EglDisplay,
        cfg: EglConfig,
        native_window: u64,
    ) -> Option<EglSurface>;
    fn create_platform_window_surface(
        &mut self,
        dpy: EglDisplay,
        cfg: EglConfig,
        native_window: u64,
    ) -> Option<EglSurface>;
    fn destroy_surface(&mut self, dpy: EglDisplay, surface: EglSurface) -> bool;
    fn create_context(
        &mut self,
        dpy: EglDisplay,
        cfg: EglConfig,
        share_context: Option<EglContext>,
        attribs: &[EglInt],
    ) -> Option<EglContext>;
    fn destroy_context(&mut self, dpy: EglDisplay, context: EglContext) -> bool;

    // Currentness, sync & buffer swap
    fn get_current_display(&self) -> Option<EglDisplay>;
    fn get_current_surface(&self, readdraw: EglInt) -> Option<EglSurface>;
    fn get_current_context(&self) -> Option<EglContext>;
    fn make_current(
        &mut self,
        dpy: EglDisplay,
        draw: Option<EglSurface>,
        read: Option<EglSurface>,
        ctx: Option<EglContext>,
    ) -> bool;
    fn swap_buffers(&mut self, dpy: EglDisplay, surface: EglSurface) -> bool;
    fn wait_client(&mut self) -> bool;
    fn wait_native(&mut self, engine: EglEnum) -> bool;
    fn query_surface(&self, dpy: EglDisplay, surface: EglSurface, attribute: EglInt) -> Option<EglInt>;

    // Native platform helpers (Wayland / X11 / XCB / Android)
    fn wl_egl_window_create(&mut self, wl_surface: u64, width: u32, height: u32) -> Option<u64>;
    fn wl_egl_window_resize(&mut self, wl_window: u64, width: u32, height: u32);
    fn wl_egl_window_destroy(&mut self, wl_window: u64);

    fn x11_init(&mut self) -> bool;
    fn x11_open_display(&mut self, name: Option<&str>) -> Option<u64>;
    fn x11_get_window_screen(&self, x11: u64, xid: u64) -> Option<(i32, i32, u32)>;
    fn x11_find_visual_depth(&self, x11: u64, visual_id: u32) -> Option<i32>;
    fn x11_create_and_map_window(
        &mut self,
        x11: u64,
        parent: u64,
        width: u32,
        height: u32,
        depth: i32,
        visual_id: u32,
        black_pixel: u32,
    ) -> Option<u64>;
    fn x11_resize_window(&mut self, x11: u64, win: u64, width: u32, height: u32);
    fn x11_unmap_window(&mut self, x11: u64, win: u64);
    fn x11_close_display(&mut self, x11: u64);

    fn xcb_parent_create(&mut self, window: &VlcWindow) -> Result<(u64, Vec<XcbScreenInfo>, usize), VlcError>;
    fn xcb_create_and_map_window(
        &mut self,
        conn: u64,
        parent: u64,
        depth: u8,
        vid: u32,
        width: u32,
        height: u32,
        black_pixel: u32,
    ) -> Option<u64>;
    fn xcb_configure_window(&mut self, conn: u64, win: u64, width: u32, height: u32);
    fn xcb_unmap_window(&mut self, conn: u64, win: u64);
    fn xcb_disconnect(&mut self, conn: u64);

    fn android_get_native_window(&mut self, display_handle: u64, android_id: u32) -> Option<(u64, i32)>;
    fn android_set_buffers_geometry(&mut self, anw: u64, width: u32, height: u32, format: i32);
    fn android_release_native_window(&mut self, display_handle: u64, android_id: u32);
}

// ============================================================================
// EglGlModule: Faithful Port of egl.c State Machine & Operations
// ============================================================================

/// Pure-Rust representation of an initialized VLC EGL OpenGL context (`vlc_gl_t`).
pub struct EglGlModule<B: EglBackend> {
    pub backend: B,
    pub window: VlcWindow,
    pub sys: VlcGlSys,
    pub ops: Option<VlcGlOperationsInfo>,
    pub logs: Vec<LogEntry>,
    client_init: OnceLock<EglClientCaps>,
}

impl<B: EglBackend> EglGlModule<B> {
    /// Creates a new un-opened EGL module instance bound to `backend` and `window`.
    pub fn new(backend: B, window: VlcWindow) -> Self {
        Self {
            backend,
            window,
            sys: VlcGlSys::default(),
            ops: None,
            logs: Vec::new(),
            client_init: OnceLock::new(),
        }
    }

    fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.logs.push(LogEntry {
            level,
            message: message.into(),
        });
    }

    /// Equivalent to `InitEGL()`. Uses `OnceLock` in place of `vlc_once_t`.
    pub fn init_egl(&self) -> &EglClientCaps {
        self.client_init.get_or_init(|| {
            let client_exts = self
                .backend
                .query_string(None, EGL_EXTENSIONS)
                .unwrap_or("")
                .to_string();
            EglClientCaps {
                client_exts,
                has_get_platform_display_ext: self.backend.has_proc("eglGetPlatformDisplayEXT"),
                has_create_platform_window_surface_ext: self
                    .backend
                    .has_proc("eglCreatePlatformWindowSurfaceEXT"),
            }
        })
    }

    fn check_client_ext(&self, name: &str) -> bool {
        let caps = self.init_egl();
        check_client_ext(&caps.client_exts, name)
    }

    fn check_api(&self, dpy: EglDisplay, api: &str) -> bool {
        let apis = self.backend.query_string(Some(dpy), EGL_CLIENT_APIS);
        vlc_gl_str_has_token(apis, api)
    }

    fn check_display_ext(&self, dpy: EglDisplay, name: &str) -> bool {
        let exts = self.backend.query_string(Some(dpy), EGL_EXTENSIONS);
        vlc_gl_str_has_token(exts, name)
    }

    /// Equivalent to `LogDeviceInfo`.
    fn log_device_info(&mut self, device: EglDevice) {
        let device_ext = self
            .backend
            .query_device_string(device, EGL_EXTENSIONS)
            .unwrap_or("")
            .to_string();

        if vlc_gl_str_has_token(Some(&device_ext), "EGL_EXT_device_query_name") {
            let vendor = self
                .backend
                .query_device_string(device, EGL_VENDOR)
                .unwrap_or("unknown")
                .to_string();
            let renderer = self
                .backend
                .query_device_string(device, EGL_RENDERER_EXT)
                .unwrap_or("unknown")
                .to_string();
            self.log(
                LogLevel::Debug,
                format!("   vendor='{vendor}' renderer='{renderer}'"),
            );
        }

        self.log(LogLevel::Debug, format!("   extensions: {device_ext}"));

        if vlc_gl_str_has_token(Some(&device_ext), "EGL_EXT_device_drm") {
            if let Some(path) = self
                .backend
                .query_device_string(device, EGL_DRM_DEVICE_FILE_EXT)
                .map(str::to_string)
            {
                self.log(LogLevel::Debug, format!("   drm device: {path}"));
            }
        }
        if vlc_gl_str_has_token(Some(&device_ext), "EGL_EXT_device_drm_render_node") {
            if let Some(path) = self
                .backend
                .query_device_string(device, EGL_DRM_RENDER_NODE_FILE_EXT)
                .map(str::to_string)
            {
                self.log(LogLevel::Debug, format!("   drm render node: {path}"));
            }
        }
    }

    /// Equivalent to `DisplayAvailableDevices`.
    fn display_available_devices(&mut self) {
        let Ok(devices) = self.backend.query_devices() else {
            self.log(LogLevel::Debug, "could not enumerate EGL devices");
            return;
        };
        if devices.is_empty() {
            self.log(LogLevel::Debug, "could not enumerate EGL devices");
            return;
        }
        self.log(
            LogLevel::Debug,
            format!("EGL has {} devices:", devices.len()),
        );
        for (i, device) in devices.into_iter().enumerate() {
            self.log(LogLevel::Debug, format!(" - device {i}:"));
            self.log_device_info(device);
        }
    }

    /// Equivalent to platform `OpenDisplay`.
    fn open_display(&mut self) -> Option<EglDisplay> {
        match self.backend.platform() {
            EglPlatform::Wayland => {
                if self.window.window_type != VlcWindowType::Wayland {
                    return None;
                }
                if !self.check_client_ext("EGL_KHR_display_reference") {
                    self.log(
                        LogLevel::Warning,
                        "EGL display reference counting not supported",
                    );
                    return None;
                }
                let attrs = [EGL_TRACK_REFERENCES_KHR, EGL_TRUE as EglAttrib, EGL_ATTRIB_NONE];
                if self.check_client_ext("EGL_KHR_platform_wayland") {
                    return self.backend.get_platform_display(
                        EGL_PLATFORM_WAYLAND_KHR,
                        self.window.native_display_id,
                        &attrs,
                    );
                }
                if self.check_client_ext("EGL_EXT_platform_wayland")
                    && self.init_egl().has_get_platform_display_ext
                {
                    return self.backend.get_platform_display(
                        EGL_PLATFORM_WAYLAND_EXT,
                        self.window.native_display_id,
                        &attrs,
                    );
                }
                None
            }
            EglPlatform::X11 => {
                if self.window.window_type != VlcWindowType::Xid || !self.backend.x11_init() {
                    return None;
                }
                let name = self.window.display_name.clone();
                let x11 = self.backend.x11_open_display(name.as_deref())?;
                let Some((snum, default_screen, black_pixel)) = self
                    .backend
                    .x11_get_window_screen(x11, self.window.native_window_id)
                else {
                    self.backend.x11_close_display(x11);
                    return None;
                };

                let display = if self.check_client_ext("EGL_KHR_platform_x11") {
                    let attrs = [
                        EGL_PLATFORM_X11_SCREEN_KHR as EglAttrib,
                        snum as EglAttrib,
                        EGL_ATTRIB_NONE,
                    ];
                    self.backend.get_platform_display(EGL_PLATFORM_X11_KHR, x11, &attrs)
                } else if self.check_client_ext("EGL_EXT_platform_x11")
                    && self.init_egl().has_get_platform_display_ext
                {
                    let attrs = [
                        EGL_PLATFORM_X11_SCREEN_EXT as EglAttrib,
                        snum as EglAttrib,
                        EGL_ATTRIB_NONE,
                    ];
                    self.backend.get_platform_display(EGL_PLATFORM_X11_EXT, x11, &attrs)
                } else if snum == default_screen {
                    self.backend.get_display(x11)
                } else {
                    None
                };

                let Some(display) = display else {
                    self.backend.x11_close_display(x11);
                    return None;
                };
                self.sys.platform = PlatformHandle::X11 {
                    x11_display: x11,
                    x11_black_pixel: black_pixel,
                    x11_win: 0,
                };
                Some(display)
            }
            EglPlatform::Xcb => {
                if self.window.window_type != VlcWindowType::Xid {
                    return None;
                }
                if !self.check_client_ext("EGL_EXT_platform_xcb")
                    || !self.init_egl().has_get_platform_display_ext
                {
                    return None;
                }
                let Ok((conn, screens, scr_idx)) = self.backend.xcb_parent_create(&self.window) else {
                    return None;
                };
                let Some(scr) = screens.get(scr_idx) else {
                    self.backend.xcb_disconnect(conn);
                    return None;
                };
                let attrs = [
                    EGL_PLATFORM_XCB_SCREEN_EXT as EglAttrib,
                    scr_idx as EglAttrib,
                    EGL_ATTRIB_NONE,
                ];
                let Some(display) = self.backend.get_platform_display(EGL_PLATFORM_XCB_EXT, conn, &attrs) else {
                    self.backend.xcb_disconnect(conn);
                    return None;
                };
                self.sys.platform = PlatformHandle::Xcb {
                    conn,
                    xcb_black_pixel: scr.black_pixel,
                    xcb_win: 0,
                };
                Some(display)
            }
            EglPlatform::Android => {
                if self.window.window_type == VlcWindowType::AndroidNative {
                    self.backend.get_display(0)
                } else {
                    None
                }
            }
            EglPlatform::Win32 => {
                if self.window.window_type == VlcWindowType::Hwnd {
                    self.backend.get_display(0)
                } else {
                    None
                }
            }
        }
    }

    /// Equivalent to platform `ReleaseDisplay`.
    fn release_display(&mut self) {
        match self.sys.platform {
            PlatformHandle::X11 { x11_display, .. } => {
                self.backend.x11_close_display(x11_display);
            }
            PlatformHandle::Xcb { conn, .. } => {
                self.backend.xcb_disconnect(conn);
            }
            _ => {}
        }
        self.sys.platform = PlatformHandle::None;
    }

    /// Equivalent to platform `CreateSurface`.
    fn create_surface(
        &mut self,
        dpy: EglDisplay,
        config: EglConfig,
        width: u32,
        height: u32,
    ) -> Option<EglSurface> {
        match self.backend.platform() {
            EglPlatform::Wayland => {
                let wl_win =
                    self.backend
                        .wl_egl_window_create(self.window.native_window_id, width, height)?;
                self.sys.platform = PlatformHandle::Wayland {
                    wl_egl_window: wl_win,
                };
                let surface = if self.check_client_ext("EGL_KHR_platform_wayland")
                    || (self.check_client_ext("EGL_EXT_platform_wayland")
                        && self.init_egl().has_create_platform_window_surface_ext)
                {
                    self.backend
                        .create_platform_window_surface(dpy, config, wl_win)
                } else {
                    None
                };
                if surface.is_none() {
                    self.backend.wl_egl_window_destroy(wl_win);
                    self.sys.platform = PlatformHandle::None;
                }
                surface
            }
            EglPlatform::X11 => {
                let PlatformHandle::X11 {
                    x11_display,
                    x11_black_pixel,
                    ..
                } = self.sys.platform
                else {
                    return None;
                };
                let vid = self
                    .backend
                    .get_config_attrib(dpy, config, EGL_NATIVE_VISUAL_ID)?;
                let depth = self
                    .backend
                    .x11_find_visual_depth(x11_display, vid as u32)?;
                let win = self.backend.x11_create_and_map_window(
                    x11_display,
                    self.window.native_window_id,
                    width,
                    height,
                    depth,
                    vid as u32,
                    x11_black_pixel,
                )?;
                self.sys.platform = PlatformHandle::X11 {
                    x11_display,
                    x11_black_pixel,
                    x11_win: win,
                };
                if self.check_client_ext("EGL_KHR_platform_x11")
                    || (self.check_client_ext("EGL_EXT_platform_x11")
                        && self.init_egl().has_create_platform_window_surface_ext)
                {
                    self.backend
                        .create_platform_window_surface(dpy, config, win)
                } else {
                    self.backend.create_window_surface(dpy, config, win)
                }
            }
            EglPlatform::Xcb => {
                let PlatformHandle::Xcb {
                    conn,
                    xcb_black_pixel,
                    ..
                } = self.sys.platform
                else {
                    return None;
                };
                if !self.init_egl().has_create_platform_window_surface_ext
                    || !self.check_client_ext("EGL_EXT_platform_xcb")
                {
                    return None;
                }
                let vid = self
                    .backend
                    .get_config_attrib(dpy, config, EGL_NATIVE_VISUAL_ID)? as u32;
                let screens = self
                    .backend
                    .xcb_parent_create(&self.window)
                    .ok()
                    .map(|(_, s, _)| s)
                    .unwrap_or_default();
                let depth = xcb_visual_id_to_depth(&screens, vid);
                if depth == 0 {
                    return None;
                }
                let win = self.backend.xcb_create_and_map_window(
                    conn,
                    self.window.native_window_id,
                    depth,
                    vid,
                    width,
                    height,
                    xcb_black_pixel,
                )?;
                self.sys.platform = PlatformHandle::Xcb {
                    conn,
                    xcb_black_pixel,
                    xcb_win: win,
                };
                self.backend
                    .create_platform_window_surface(dpy, config, win)
            }
            EglPlatform::Android => {
                let (anw, awh_caps) = self.backend.android_get_native_window(
                    self.window.native_display_id,
                    self.window.android_id,
                )?;
                if (awh_caps & AWH_CAPS_SURFACE_VIEW) == 0 {
                    self.backend.android_set_buffers_geometry(
                        anw,
                        width,
                        height,
                        AHARDWAREBUFFER_FORMAT_BLOB,
                    );
                }
                self.sys.platform = PlatformHandle::Android {
                    anative_window: anw,
                    android_id: self.window.android_id,
                };
                self.backend.create_window_surface(dpy, config, anw)
            }
            EglPlatform::Win32 => {
                let hwnd = self.window.native_window_id;
                self.sys.platform = PlatformHandle::Win32 { hwnd };
                self.backend.create_window_surface(dpy, config, hwnd)
            }
        }
    }

    /// Equivalent to platform `DestroySurface`.
    fn destroy_surface(&mut self) {
        match self.sys.platform {
            PlatformHandle::Wayland { wl_egl_window } => {
                self.backend.wl_egl_window_destroy(wl_egl_window);
            }
            PlatformHandle::X11 {
                x11_display,
                x11_win,
                ..
            } => {
                if x11_win != 0 {
                    self.backend.x11_unmap_window(x11_display, x11_win);
                }
            }
            PlatformHandle::Xcb { conn, xcb_win, .. } => {
                if xcb_win != 0 {
                    self.backend.xcb_unmap_window(conn, xcb_win);
                }
            }
            PlatformHandle::Android { android_id, .. } => {
                self.backend
                    .android_release_native_window(self.window.native_display_id, android_id);
            }
            PlatformHandle::Win32 { .. } | PlatformHandle::None => {}
        }
    }

    /// Equivalent to `Open(vlc_gl_t *, const struct gl_api *, width, height, gl_cfg)`.
    pub fn open(
        &mut self,
        api: &GlApi,
        width: u32,
        height: u32,
        gl_cfg: &VlcGlCfg,
    ) -> VlcResult<()> {
        let client_exts = self.init_egl().client_exts.clone();
        self.log(
            LogLevel::Debug,
            format!("EGL client extensions: {client_exts}"),
        );

        self.sys = VlcGlSys::default();
        let Some(display) = self.open_display() else {
            return Err(VlcError::Unsupported(
                "EGL display is not available for window".into(),
            ));
        };
        self.sys.display = Some(display);

        let Ok((major, minor)) = self.backend.initialize(display) else {
            self.close();
            return Err(VlcError::Generic("eglInitialize failed".into()));
        };

        let ver = self
            .backend
            .query_string(Some(display), EGL_VERSION)
            .unwrap_or("unknown")
            .to_string();
        let vendor = self
            .backend
            .query_string(Some(display), EGL_VENDOR)
            .unwrap_or("unknown")
            .to_string();
        self.log(LogLevel::Debug, format!("EGL version {ver} by {vendor}"));

        if let Some(ext) = self
            .backend
            .query_string(Some(display), EGL_EXTENSIONS)
            .map(str::to_string)
        {
            if !ext.is_empty() {
                self.log(LogLevel::Debug, format!("EGL display extensions: {ext}"));
            }
        }

        if major != 1 || minor < api.min_minor || !self.check_api(display, api.name) {
            self.log(LogLevel::Error, format!("cannot select {} API", api.name));
            self.close();
            return Err(VlcError::Generic(format!("cannot select {} API", api.name)));
        }

        let has_device_enum = self.check_client_ext("EGL_EXT_device_enumeration");
        let has_device_query = self.check_client_ext("EGL_EXT_device_query");

        if has_device_query && has_device_enum {
            self.display_available_devices();
            if let Some(device_attr) = self.backend.query_display_attrib(display, EGL_DEVICE_EXT) {
                let device = EglDevice(device_attr as u64);
                self.log(LogLevel::Debug, "Using EGL device:");
                self.log_device_info(device);
            } else {
                self.log(LogLevel::Debug, "could not query the EGL device in use");
            }
        }

        if self.check_display_ext(display, "EGL_MESA_query_driver") {
            let driver = self
                .backend
                .get_display_driver_name(display)
                .unwrap_or("unknown")
                .to_string();
            self.log(LogLevel::Debug, format!("Using EGL driver: {driver}"));
        } else {
            self.log(LogLevel::Debug, "EGL_MESA_query_driver is unavailable");
        }

        let conf_attr = build_egl_config_attribs(api, gl_cfg);
        let Some(cfg) = self.backend.choose_config(display, &conf_attr) else {
            self.log(LogLevel::Error, "cannot choose EGL configuration");
            self.close();
            return Err(VlcError::Generic("cannot choose EGL configuration".into()));
        };

        let Some(surface) = self.create_surface(display, cfg, width, height) else {
            self.log(LogLevel::Error, "cannot create EGL window surface");
            self.close();
            return Err(VlcError::Generic(
                "cannot create EGL window surface".into(),
            ));
        };
        self.sys.surface = Some(surface);

        if !self.backend.bind_api(api.api) {
            self.log(LogLevel::Error, "cannot bind EGL API");
            self.close();
            return Err(VlcError::Generic("cannot bind EGL API".into()));
        }

        let Some(ctx) = self.backend.create_context(display, cfg, None, api.attr) else {
            self.log(LogLevel::Error, "cannot create EGL context");
            self.close();
            return Err(VlcError::Generic("cannot create EGL context".into()));
        };
        self.sys.context = Some(ctx);

        self.ops = Some(VlcGlOperationsInfo {
            has_make_current: true,
            has_release_current: true,
            has_resize: self.backend.platform().supports_resize(),
            has_swap: true,
            has_get_proc_address: true,
            has_close: true,
        });

        Ok(())
    }

    /// Equivalent to `OpenGL()`.
    pub fn open_gl(&mut self, width: u32, height: u32, gl_cfg: &VlcGlCfg) -> VlcResult<()> {
        self.open(&GL_API_OPENGL, width, height, gl_cfg)
    }

    /// Equivalent to `OpenGLES2()`.
    pub fn open_gles2(&mut self, width: u32, height: u32, gl_cfg: &VlcGlCfg) -> VlcResult<()> {
        self.open(&GL_API_OPENGL_ES2, width, height, gl_cfg)
    }

    /// Equivalent to `MakeCurrent()`.
    pub fn make_current(&mut self) -> VlcResult<()> {
        let display = self
            .sys
            .display
            .ok_or_else(|| VlcError::Generic("EGL display not initialized".into()))?;
        if !self
            .backend
            .make_current(display, self.sys.surface, self.sys.surface, self.sys.context)
        {
            return Err(VlcError::Generic("eglMakeCurrent failed".into()));
        }
        self.sys.is_current = true;
        Ok(())
    }

    /// Equivalent to `ReleaseCurrent()`.
    pub fn release_current(&mut self) {
        if let Some(display) = self.sys.display {
            self.backend.make_current(display, None, None, None);
        }
        self.sys.is_current = false;
    }

    /// Equivalent to `SwapBuffers()`.
    ///
    /// Saves and restores any previously current `(display, draw, read, context)`
    /// if `sys.is_current` is `false`.
    pub fn swap_buffers(&mut self) {
        let (Some(display), Some(surface), Some(context)) =
            (self.sys.display, self.sys.surface, self.sys.context)
        else {
            return;
        };

        if !self.sys.is_current {
            let prev_display = self.backend.get_current_display();
            let s_read = self.backend.get_current_surface(EGL_READ);
            let s_draw = self.backend.get_current_surface(EGL_DRAW);
            let prev_context = self.backend.get_current_context();

            self.backend
                .make_current(display, Some(surface), Some(surface), Some(context));
            self.backend.swap_buffers(display, surface);

            if let Some(prev_dpy) = prev_display {
                self.backend
                    .make_current(prev_dpy, s_draw, s_read, prev_context);
            } else {
                self.backend.make_current(display, None, None, None);
            }
        } else {
            self.backend.swap_buffers(display, surface);
        }
    }

    /// Equivalent to `Resize()`. No-op when the platform does not support resize.
    pub fn resize(&mut self, width: u32, height: u32) {
        match self.backend.platform() {
            EglPlatform::Wayland => {
                if let PlatformHandle::Wayland { wl_egl_window } = self.sys.platform {
                    self.backend.wl_egl_window_resize(wl_egl_window, width, height);
                }
            }
            EglPlatform::X11 | EglPlatform::Xcb => {
                let (Some(display), Some(surface), Some(context)) =
                    (self.sys.display, self.sys.surface, self.sys.context)
                else {
                    return;
                };

                let old_display = self.backend.get_current_display();
                let old_draw = self.backend.get_current_surface(EGL_DRAW);
                let old_read = self.backend.get_current_surface(EGL_READ);
                let old_ctx = self.backend.get_current_context();

                let made_current =
                    self.backend
                        .make_current(display, Some(surface), Some(surface), Some(context));
                if made_current {
                    self.backend.wait_client();
                }

                match self.sys.platform {
                    PlatformHandle::X11 {
                        x11_display,
                        x11_win,
                        ..
                    } => {
                        self.backend
                            .x11_resize_window(x11_display, x11_win, width, height);
                    }
                    PlatformHandle::Xcb { conn, xcb_win, .. } => {
                        self.backend.xcb_configure_window(conn, xcb_win, width, height);
                    }
                    _ => {}
                }

                if made_current {
                    // Force Mesa to see the new surface height before the next draw.
                    let _ = self.backend.query_surface(display, surface, EGL_HEIGHT);
                    self.backend.wait_native(EGL_CORE_NATIVE_ENGINE);
                    if let Some(old_dpy) = old_display {
                        self.backend
                            .make_current(old_dpy, old_draw, old_read, old_ctx);
                    } else {
                        self.backend.make_current(display, None, None, None);
                    }
                }
            }
            EglPlatform::Android | EglPlatform::Win32 => {}
        }
    }

    /// Equivalent to `GetSymbol()`.
    pub fn get_symbol(&self, procname: &str) -> Option<u64> {
        self.backend.get_proc_address(procname)
    }

    /// Equivalent to `Close()`.
    pub fn close(&mut self) {
        if let Some(display) = self.sys.display {
            if let Some(ctx) = self.sys.context.take() {
                self.backend.destroy_context(display, ctx);
            }
            if let Some(surface) = self.sys.surface.take() {
                self.backend.destroy_surface(display, surface);
                self.destroy_surface();
            }
            self.backend.terminate(display);
            self.sys.display = None;
        }
        self.release_display();
        self.sys.is_current = false;
        self.ops = None;
    }
}

// ============================================================================
// Pure-Rust In-Memory EGL Simulation Backend (for testing & headless tooling)
// ============================================================================

/// Stateful in-memory EGL backend modeling displays, configs, surfaces, contexts,
/// devices, and native X11/XCB/Wayland/Android/Win32 window handles.
#[derive(Debug, Clone)]
pub struct InMemoryEglBackend {
    pub platform: EglPlatform,
    pub client_exts: String,
    pub display_exts: String,
    pub client_apis: String,
    pub egl_version: (EglInt, EglInt),
    pub vendor: String,
    pub driver_name: Option<String>,
    pub devices: Vec<(EglDevice, String, String, String, Option<String>, Option<String>)>,
    pub xcb_screens: Vec<XcbScreenInfo>,
    pub procs: HashMap<String, u64>,
    pub fail_choose_config: bool,
    pub fail_bind_api: bool,
    pub fail_create_context: bool,
    pub android_caps: i32,
    pub current_display: Option<EglDisplay>,
    pub current_draw: Option<EglSurface>,
    pub current_read: Option<EglSurface>,
    pub current_context: Option<EglContext>,
    pub swap_count: u64,
    pub terminated_displays: Vec<EglDisplay>,
    pub surface_sizes: HashMap<u64, (u32, u32)>,
    pub android_buffer_geometries: Vec<(u64, u32, u32, i32)>,
    next_id: u64,
}

impl InMemoryEglBackend {
    pub fn new(platform: EglPlatform) -> Self {
        let client_exts = match platform {
            EglPlatform::Wayland => {
                "EGL_KHR_display_reference EGL_KHR_platform_wayland EGL_EXT_device_enumeration EGL_EXT_device_query"
            }
            EglPlatform::X11 => {
                "EGL_KHR_platform_x11 EGL_EXT_device_enumeration EGL_EXT_device_query"
            }
            EglPlatform::Xcb => {
                "EGL_EXT_platform_xcb EGL_EXT_platform_base EGL_EXT_device_enumeration EGL_EXT_device_query"
            }
            _ => "EGL_EXT_device_enumeration EGL_EXT_device_query",
        };

        let mut procs = HashMap::new();
        procs.insert("eglGetPlatformDisplayEXT".into(), 0x1001);
        procs.insert("eglCreatePlatformWindowSurfaceEXT".into(), 0x1002);
        procs.insert("glClear".into(), 0x2001);

        Self {
            platform,
            client_exts: client_exts.into(),
            display_exts: "EGL_KHR_image_base EGL_MESA_query_driver".into(),
            client_apis: "OpenGL OpenGL_ES".into(),
            egl_version: (1, 5),
            vendor: "Mesa Project".into(),
            driver_name: Some("iris".into()),
            devices: vec![(
                EglDevice(1),
                "EGL_EXT_device_query_name EGL_EXT_device_drm EGL_EXT_device_drm_render_node".into(),
                "Intel".into(),
                "Mesa Intel Iris".into(),
                Some("/dev/dri/card0".into()),
                Some("/dev/dri/renderD128".into()),
            )],
            xcb_screens: vec![XcbScreenInfo {
                screen_id: 1,
                black_pixel: 0x0000_0000,
                allowed_depths: vec![XcbDepthInfo {
                    depth: 24,
                    visuals: vec![XcbVisualInfo { visual_id: 0x21 }],
                }],
            }],
            procs,
            fail_choose_config: false,
            fail_bind_api: false,
            fail_create_context: false,
            android_caps: 0,
            current_display: None,
            current_draw: None,
            current_read: None,
            current_context: None,
            swap_count: 0,
            terminated_displays: Vec::new(),
            surface_sizes: HashMap::new(),
            android_buffer_geometries: Vec::new(),
            next_id: 100,
        }
    }

    fn alloc_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
}

impl EglBackend for InMemoryEglBackend {
    fn platform(&self) -> EglPlatform {
        self.platform
    }

    fn query_string(&self, dpy: Option<EglDisplay>, name: EglInt) -> Option<&str> {
        match (dpy, name) {
            (None, EGL_EXTENSIONS) => Some(&self.client_exts),
            (Some(_), EGL_EXTENSIONS) => Some(&self.display_exts),
            (Some(_), EGL_CLIENT_APIS) => Some(&self.client_apis),
            (Some(_), EGL_VENDOR) => Some(&self.vendor),
            (Some(_), EGL_VERSION) => Some("1.5"),
            _ => None,
        }
    }

    fn has_proc(&self, procname: &str) -> bool {
        self.procs.contains_key(procname)
    }

    fn get_proc_address(&self, procname: &str) -> Option<u64> {
        self.procs.get(procname).copied()
    }

    fn get_display(&mut self, _native_display: u64) -> Option<EglDisplay> {
        Some(EglDisplay(self.alloc_id()))
    }

    fn get_platform_display(
        &mut self,
        _platform: EglEnum,
        _native_display: u64,
        _attribs: &[EglAttrib],
    ) -> Option<EglDisplay> {
        Some(EglDisplay(self.alloc_id()))
    }

    fn initialize(&mut self, _dpy: EglDisplay) -> Result<(EglInt, EglInt), VlcError> {
        Ok(self.egl_version)
    }

    fn terminate(&mut self, dpy: EglDisplay) -> bool {
        self.terminated_displays.push(dpy);
        true
    }

    fn query_devices(&self) -> Result<Vec<EglDevice>, VlcError> {
        Ok(self.devices.iter().map(|d| d.0).collect())
    }

    fn query_device_string(&self, device: EglDevice, name: EglInt) -> Option<&str> {
        let entry = self.devices.iter().find(|d| d.0 == device)?;
        match name {
            EGL_EXTENSIONS => Some(&entry.1),
            EGL_VENDOR => Some(&entry.2),
            EGL_RENDERER_EXT => Some(&entry.3),
            EGL_DRM_DEVICE_FILE_EXT => entry.4.as_deref(),
            EGL_DRM_RENDER_NODE_FILE_EXT => entry.5.as_deref(),
            _ => None,
        }
    }

    fn query_display_attrib(&self, _dpy: EglDisplay, attribute: EglInt) -> Option<EglAttrib> {
        if attribute == EGL_DEVICE_EXT {
            self.devices.first().map(|d| d.0 .0 as EglAttrib)
        } else {
            None
        }
    }

    fn get_display_driver_name(&self, _dpy: EglDisplay) -> Option<&str> {
        self.driver_name.as_deref()
    }

    fn choose_config(&mut self, _dpy: EglDisplay, _attribs: &[EglInt]) -> Option<EglConfig> {
        if self.fail_choose_config {
            None
        } else {
            Some(EglConfig(self.alloc_id()))
        }
    }

    fn get_config_attrib(
        &self,
        _dpy: EglDisplay,
        _cfg: EglConfig,
        attribute: EglInt,
    ) -> Option<EglInt> {
        if attribute == EGL_NATIVE_VISUAL_ID {
            Some(0x21)
        } else {
            None
        }
    }

    fn bind_api(&mut self, _api: EglEnum) -> bool {
        !self.fail_bind_api
    }

    fn create_window_surface(
        &mut self,
        _dpy: EglDisplay,
        _cfg: EglConfig,
        native_window: u64,
    ) -> Option<EglSurface> {
        let id = self.alloc_id();
        if let Some(&sz) = self.surface_sizes.get(&native_window) {
            self.surface_sizes.insert(id, sz);
        }
        Some(EglSurface(id))
    }

    fn create_platform_window_surface(
        &mut self,
        dpy: EglDisplay,
        cfg: EglConfig,
        native_window: u64,
    ) -> Option<EglSurface> {
        self.create_window_surface(dpy, cfg, native_window)
    }

    fn destroy_surface(&mut self, _dpy: EglDisplay, _surface: EglSurface) -> bool {
        true
    }

    fn create_context(
        &mut self,
        _dpy: EglDisplay,
        _cfg: EglConfig,
        _share_context: Option<EglContext>,
        _attribs: &[EglInt],
    ) -> Option<EglContext> {
        if self.fail_create_context {
            None
        } else {
            Some(EglContext(self.alloc_id()))
        }
    }

    fn destroy_context(&mut self, _dpy: EglDisplay, _context: EglContext) -> bool {
        true
    }

    fn get_current_display(&self) -> Option<EglDisplay> {
        self.current_display
    }

    fn get_current_surface(&self, readdraw: EglInt) -> Option<EglSurface> {
        match readdraw {
            EGL_DRAW => self.current_draw,
            EGL_READ => self.current_read,
            _ => None,
        }
    }

    fn get_current_context(&self) -> Option<EglContext> {
        self.current_context
    }

    fn make_current(
        &mut self,
        dpy: EglDisplay,
        draw: Option<EglSurface>,
        read: Option<EglSurface>,
        ctx: Option<EglContext>,
    ) -> bool {
        if draw.is_none() && read.is_none() && ctx.is_none() {
            self.current_display = None;
            self.current_draw = None;
            self.current_read = None;
            self.current_context = None;
        } else {
            self.current_display = Some(dpy);
            self.current_draw = draw;
            self.current_read = read;
            self.current_context = ctx;
        }
        true
    }

    fn swap_buffers(&mut self, _dpy: EglDisplay, _surface: EglSurface) -> bool {
        self.swap_count += 1;
        true
    }

    fn wait_client(&mut self) -> bool {
        true
    }

    fn wait_native(&mut self, _engine: EglEnum) -> bool {
        true
    }

    fn query_surface(
        &self,
        _dpy: EglDisplay,
        surface: EglSurface,
        attribute: EglInt,
    ) -> Option<EglInt> {
        if attribute == EGL_HEIGHT {
            self.surface_sizes.get(&surface.0).map(|&(_, h)| h as EglInt)
        } else {
            None
        }
    }

    fn wl_egl_window_create(&mut self, _wl_surface: u64, width: u32, height: u32) -> Option<u64> {
        let id = self.alloc_id();
        self.surface_sizes.insert(id, (width, height));
        Some(id)
    }

    fn wl_egl_window_resize(&mut self, wl_window: u64, width: u32, height: u32) {
        self.surface_sizes.insert(wl_window, (width, height));
    }

    fn wl_egl_window_destroy(&mut self, wl_window: u64) {
        self.surface_sizes.remove(&wl_window);
    }

    fn x11_init(&mut self) -> bool {
        true
    }

    fn x11_open_display(&mut self, _name: Option<&str>) -> Option<u64> {
        Some(self.alloc_id())
    }

    fn x11_get_window_screen(&self, _x11: u64, _xid: u64) -> Option<(i32, i32, u32)> {
        Some((0, 0, 0))
    }

    fn x11_find_visual_depth(&self, _x11: u64, visual_id: u32) -> Option<i32> {
        let d = xcb_visual_id_to_depth(&self.xcb_screens, visual_id);
        if d > 0 { Some(d as i32) } else { None }
    }

    fn x11_create_and_map_window(
        &mut self,
        _x11: u64,
        _parent: u64,
        width: u32,
        height: u32,
        _depth: i32,
        _visual_id: u32,
        _black_pixel: u32,
    ) -> Option<u64> {
        let id = self.alloc_id();
        self.surface_sizes.insert(id, (width, height));
        Some(id)
    }

    fn x11_resize_window(&mut self, _x11: u64, win: u64, width: u32, height: u32) {
        self.surface_sizes.insert(win, (width, height));
    }

    fn x11_unmap_window(&mut self, _x11: u64, _win: u64) {}

    fn x11_close_display(&mut self, _x11: u64) {}

    fn xcb_parent_create(
        &mut self,
        _window: &VlcWindow,
    ) -> Result<(u64, Vec<XcbScreenInfo>, usize), VlcError> {
        Ok((self.alloc_id(), self.xcb_screens.clone(), 0))
    }

    fn xcb_create_and_map_window(
        &mut self,
        _conn: u64,
        _parent: u64,
        _depth: u8,
        _vid: u32,
        width: u32,
        height: u32,
        _black_pixel: u32,
    ) -> Option<u64> {
        let id = self.alloc_id();
        self.surface_sizes.insert(id, (width, height));
        Some(id)
    }

    fn xcb_configure_window(&mut self, _conn: u64, win: u64, width: u32, height: u32) {
        self.surface_sizes.insert(win, (width, height));
    }

    fn xcb_unmap_window(&mut self, _conn: u64, _win: u64) {}

    fn xcb_disconnect(&mut self, _conn: u64) {}

    fn android_get_native_window(
        &mut self,
        _display_handle: u64,
        _android_id: u32,
    ) -> Option<(u64, i32)> {
        Some((self.alloc_id(), self.android_caps))
    }

    fn android_set_buffers_geometry(&mut self, anw: u64, width: u32, height: u32, format: i32) {
        self.android_buffer_geometries
            .push((anw, width, height, format));
    }

    fn android_release_native_window(&mut self, _display_handle: u64, _android_id: u32) {}
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_matching_and_config_attribs() {
        let exts = "EGL_KHR_image_base EGL_EXT_platform_xcb EGL_MESA_query_driver";
        assert!(vlc_gl_str_has_token(Some(exts), "EGL_EXT_platform_xcb"));
        assert!(!vlc_gl_str_has_token(Some(exts), "EGL_EXT_platform"));
        assert!(!vlc_gl_str_has_token(None, "EGL_EXT_platform_xcb"));
        assert!(!vlc_gl_str_has_token(Some(exts), ""));
        assert!(!vlc_gl_str_has_token(Some(exts), "EGL_KHR_image_base EGL_MESA"));

        let attribs = build_egl_config_attribs(&GL_API_OPENGL_ES2, &VlcGlCfg { need_alpha: true });
        assert_eq!(
            attribs,
            vec![
                EGL_RED_SIZE,
                5,
                EGL_GREEN_SIZE,
                5,
                EGL_BLUE_SIZE,
                5,
                EGL_ALPHA_SIZE,
                5,
                EGL_RENDERABLE_TYPE,
                EGL_OPENGL_ES2_BIT,
                EGL_NONE,
            ]
        );
    }

    #[test]
    fn xcb_screen_and_visual_depth_lookup() {
        let screens = vec![
            XcbScreenInfo {
                screen_id: 10,
                black_pixel: 0,
                allowed_depths: vec![XcbDepthInfo {
                    depth: 24,
                    visuals: vec![XcbVisualInfo { visual_id: 0x11 }],
                }],
            },
            XcbScreenInfo {
                screen_id: 20,
                black_pixel: 0,
                allowed_depths: vec![XcbDepthInfo {
                    depth: 32,
                    visuals: vec![XcbVisualInfo { visual_id: 0x42 }],
                }],
            },
        ];
        assert_eq!(xcb_get_screen_num(&screens, 20), Some(1));
        assert_eq!(xcb_get_screen_num(&screens, 99), None);
        assert_eq!(xcb_visual_id_to_depth(&screens, 0x42), 32);
        assert_eq!(xcb_visual_id_to_depth(&screens, 0x9999), 0);
        assert_eq!(EglPlatform::Xcb.module_priority(), VLC_PRIORITY_XCB);
        assert_eq!(EglPlatform::Wayland.module_priority(), VLC_PRIORITY_DEFAULT);
    }

    #[test]
    fn open_swap_restore_and_close_lifecycle() {
        let backend = InMemoryEglBackend::new(EglPlatform::Wayland);
        let window = VlcWindow {
            window_type: VlcWindowType::Wayland,
            native_display_id: 1,
            native_window_id: 2,
            ..Default::default()
        };
        let mut module = EglGlModule::new(backend, window);

        module
            .open_gles2(1280, 720, &VlcGlCfg { need_alpha: false })
            .expect("Wayland OpenGLES2 should succeed");
        assert!(module.sys.display.is_some());
        assert!(module.sys.surface.is_some());
        assert!(module.sys.context.is_some());
        assert!(module.ops.unwrap().has_resize);
        assert_eq!(module.get_symbol("glClear"), Some(0x2001));

        // Seed an external current context to verify SwapBuffers restores it when !is_current.
        let prev_dpy = EglDisplay(777);
        let prev_surf = EglSurface(778);
        let prev_ctx = EglContext(779);
        module.backend.current_display = Some(prev_dpy);
        module.backend.current_draw = Some(prev_surf);
        module.backend.current_read = Some(prev_surf);
        module.backend.current_context = Some(prev_ctx);

        module.swap_buffers();
        assert_eq!(module.backend.swap_count, 1);
        assert_eq!(module.backend.current_display, Some(prev_dpy));
        assert_eq!(module.backend.current_context, Some(prev_ctx));

        module.make_current().expect("make_current should succeed");
        assert!(module.sys.is_current);
        module.swap_buffers();
        assert_eq!(module.backend.swap_count, 2);

        module.release_current();
        assert!(!module.sys.is_current);
        assert!(module.backend.current_context.is_none());

        module.close();
        assert!(module.sys.display.is_none());
        assert!(module.sys.surface.is_none());
        assert!(module.sys.context.is_none());
        assert_eq!(module.backend.terminated_displays.len(), 1);
    }

    #[test]
    fn x11_resize_and_error_cleanup() {
        let mut backend = InMemoryEglBackend::new(EglPlatform::X11);
        backend.fail_create_context = true;
        let window = VlcWindow {
            window_type: VlcWindowType::Xid,
            native_window_id: 42,
            ..Default::default()
        };
        let mut module = EglGlModule::new(backend, window);

        let err = module
            .open_gl(800, 600, &VlcGlCfg::default())
            .expect_err("should fail when context creation fails");
        assert!(matches!(err, VlcError::Generic(_)));
        // Close must have run and terminated the display on failure.
        assert_eq!(module.backend.terminated_displays.len(), 1);
        assert!(module.sys.surface.is_none());

        // Retry with context creation enabled and test resize.
        module.backend.fail_create_context = false;
        module
            .open_gl(800, 600, &VlcGlCfg::default())
            .expect("X11 OpenGL should succeed");
        module.resize(1920, 1080);
        if let PlatformHandle::X11 { x11_win, .. } = module.sys.platform {
            assert_eq!(module.backend.surface_sizes.get(&x11_win), Some(&(1920, 1080)));
        } else {
            panic!("expected X11 platform handle");
        }
        module.close();
    }

    #[test]
    fn android_buffer_geometry_win32_no_resize_and_module_descriptors() {
        let android_backend = InMemoryEglBackend::new(EglPlatform::Android);
        let android_win = VlcWindow {
            window_type: VlcWindowType::AndroidNative,
            native_display_id: 10,
            android_id: 3,
            ..Default::default()
        };
        let mut android_mod = EglGlModule::new(android_backend, android_win);
        android_mod
            .open_gles2(640, 480, &VlcGlCfg::default())
            .expect("Android OpenGLES2 should succeed");
        assert!(!android_mod.ops.unwrap().has_resize);
        assert_eq!(android_mod.backend.android_buffer_geometries.len(), 1);
        let geom = android_mod.backend.android_buffer_geometries[0];
        assert_eq!((geom.1, geom.2, geom.3), (640, 480, AHARDWAREBUFFER_FORMAT_BLOB));
        android_mod.close();

        let win32_backend = InMemoryEglBackend::new(EglPlatform::Win32);
        let win32_win = VlcWindow {
            window_type: VlcWindowType::Hwnd,
            native_window_id: 0xDEAD_BEEF,
            ..Default::default()
        };
        let mut win32_mod = EglGlModule::new(win32_backend, win32_win);
        win32_mod
            .open_gl(1024, 768, &VlcGlCfg { need_alpha: true })
            .expect("Win32 OpenGL should succeed");
        assert!(!win32_mod.ops.unwrap().has_resize);
        win32_mod.close();

        let descs = egl_module_descriptors(EglPlatform::Xcb);
        assert_eq!(descs[0].capability, "opengl");
        assert_eq!(descs[1].capability, "opengl es2");
        assert_eq!(descs[0].priority, VLC_PRIORITY_XCB);
        assert_eq!(descs[1].shortcut, "egl");
    }
}
