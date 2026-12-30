//! Pure-Rust port of `videolan/vlc` `modules/video_output/glx.c` (GLX OpenGL extension module).
//!
//! Upstream provenance:
//! - Source file: `modules/video_output/glx.c`
//! - Copyright © 2010-2012 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later) as distributed in `videolan/vlc`.

use std::collections::HashMap;

use crate::prelude::*;

/// VLC module short name (`set_shortname(N_("GLX"))`).
pub const MODULE_SHORTNAME: &str = "GLX";
/// VLC module description (`set_description(N_("GLX extension for OpenGL"))`).
pub const MODULE_DESCRIPTION: &str = "GLX extension for OpenGL";
/// VLC module subcategory (`SUBCAT_VIDEO_VOUT`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VOUT";
/// VLC OpenGL module capability (`set_callback_opengl(Open, 20)`).
pub const MODULE_CAPABILITY: &str = "opengl";
/// VLC module priority score (`set_callback_opengl(Open, 20)`).
pub const MODULE_SCORE: i32 = 20;

/// Minimum required GLX major version (`CheckGLX`: `major == 1`).
pub const GLX_REQUIRED_MAJOR: i32 = 1;
/// Minimum required GLX minor version (`CheckGLX`: `minor >= 3`).
pub const GLX_REQUIRED_MINOR: i32 = 3;

/// Standard GLX attribute tokens and query constants used by `glx.c`.
pub const GLX_NONE: i32 = 0;
pub const GLX_TRUE: i32 = 1;
pub const GLX_FALSE: i32 = 0;
pub const GLX_VENDOR: i32 = 1;
pub const GLX_DOUBLEBUFFER: i32 = 5;
pub const GLX_RED_SIZE: i32 = 8;
pub const GLX_GREEN_SIZE: i32 = 9;
pub const GLX_BLUE_SIZE: i32 = 10;
pub const GLX_DRAWABLE_TYPE: i32 = 0x8010;
pub const GLX_X_RENDERABLE: i32 = 0x8012;
pub const GLX_RGBA_TYPE: i32 = 0x8014;
pub const GLX_WINDOW_BIT: i32 = 0x0000_0001;

/// GLX swap control extension names.
pub const GLX_SGI_SWAP_CONTROL_EXT: &str = "GLX_SGI_swap_control";
pub const GLX_EXT_SWAP_CONTROL_EXT: &str = "GLX_EXT_swap_control";

/// X11 `XSetWindowAttributes` mask bits used in `Open`.
pub const CW_BACK_PIXEL: u64 = 1 << 1;
pub const CW_BORDER_PIXEL: u64 = 1 << 3;
pub const CW_BIT_GRAVITY: u64 = 1 << 4;
pub const CW_COLORMAP: u64 = 1 << 13;

/// X11 `NorthWestGravity` and `InputOutput` window class constants.
pub const NORTH_WEST_GRAVITY: i32 = 1;
pub const INPUT_OUTPUT: u32 = 1;

/// Default GLX framebuffer configuration attributes (`attr[]` in `Open`).
pub const DEFAULT_FBCONFIG_ATTRIBS: [i32; 13] = [
    GLX_RED_SIZE,
    5,
    GLX_GREEN_SIZE,
    5,
    GLX_BLUE_SIZE,
    5,
    GLX_DOUBLEBUFFER,
    GLX_TRUE,
    GLX_X_RENDERABLE,
    GLX_TRUE,
    GLX_DRAWABLE_TYPE,
    GLX_WINDOW_BIT,
    GLX_NONE,
];

/// VLC window surface handle type (`vlc_window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcWindowType {
    #[default]
    Invalid,
    Xid,
    Hwnd,
    NsObject,
    AndroidNative,
    Wayland,
}

/// VLC variable type tag (`VLC_VAR_*`) for window surface variables.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcVarType {
    Bool,
    Integer,
    Float,
    String,
    Coords,
    Void,
}

/// VLC OpenGL surface descriptor (`vlc_window_t` subset used by `glx.c`).
#[derive(Debug, Clone, Default)]
pub struct VlcWindowSurface {
    pub window_type: VlcWindowType,
    pub display_x11: Option<String>,
    pub handle_xid: u64,
    pub vars: HashMap<String, (VlcVarType, VlcValue)>,
}

impl VlcWindowSurface {
    /// Creates an X11 window surface descriptor.
    pub fn new_x11(display_x11: Option<String>, handle_xid: u64) -> Self {
        Self {
            window_type: VlcWindowType::Xid,
            display_x11,
            handle_xid,
            vars: HashMap::new(),
        }
    }

    /// Mirrors `var_Create(surface, name, type)`.
    pub fn var_create(&mut self, name: impl Into<String>, var_type: VlcVarType) {
        let key = name.into();
        let default_val = match var_type {
            VlcVarType::Bool => VlcValue::Bool(false),
            VlcVarType::Integer => VlcValue::Int(0),
            VlcVarType::Float => VlcValue::Float(0.0),
            VlcVarType::String => VlcValue::String(String::new()),
            VlcVarType::Coords => VlcValue::Coords { x: 0, y: 0 },
            VlcVarType::Void => VlcValue::Void,
        };
        self.vars.entry(key).or_insert((var_type, default_val));
    }

    /// Mirrors `var_SetString(surface, name, value)`.
    pub fn var_set_string(&mut self, name: &str, value: impl Into<String>) -> VlcResult<()> {
        match self.vars.get_mut(name) {
            Some((VlcVarType::String, slot)) => {
                *slot = VlcValue::String(value.into());
                Ok(())
            }
            Some(_) => Err(VlcError::BadVar),
            None => Err(VlcError::NoVar),
        }
    }

    /// Retrieves a string variable if set.
    pub fn var_get_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some((VlcVarType::String, VlcValue::String(s))) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// OpenGL context configuration (`struct vlc_gl_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlCfg {
    pub need_alpha: bool,
}

/// X11 window attributes (`XWindowAttributes` subset used by `glx.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XWindowAttributes {
    pub screen_num: i32,
    pub visual_id: u64,
    pub black_pixel: u64,
    pub default_depth: i32,
    pub default_colormap: u64,
    pub default_visual_id: u64,
}

/// X11 window creation attributes (`XSetWindowAttributes` subset used by `glx.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct XSetWindowAttributes {
    pub background_pixel: u64,
    pub border_pixel: u64,
    pub bit_gravity: i32,
    pub colormap: u64,
}

/// GLX framebuffer configuration (`GLXFBConfig` + visual metadata).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GlxFbConfig {
    pub config_id: u64,
    pub visual_id: Option<u64>,
    pub red_size: i32,
    pub green_size: i32,
    pub blue_size: i32,
    pub double_buffer: bool,
    pub x_renderable: bool,
    pub drawable_type: i32,
}

/// Snapshot of the currently bound GLX display, draw/read drawables, and context.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct GlxCurrentState {
    pub display: Option<u64>,
    pub draw: u64,
    pub read: u64,
    pub context: Option<u64>,
}

/// GLX module private state (`vlc_gl_sys_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcGlSys {
    pub display: u64,
    pub win: u64,
    pub ctx: u64,
    pub x11_win: u64,
}

/// OpenGL operation callback table descriptor (`struct vlc_gl_operations`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcGlOperationsInfo {
    pub has_make_current: bool,
    pub has_release_current: bool,
    pub has_resize: bool,
    pub has_swap: bool,
    pub has_get_proc_address: bool,
    pub has_close: bool,
}

impl VlcGlOperationsInfo {
    pub const GLX_OPS: Self = Self {
        has_make_current: true,
        has_release_current: true,
        has_resize: true,
        has_swap: true,
        has_get_proc_address: true,
        has_close: true,
    };
}

/// Resolved GLX procedure handle returned by `GetSymbol`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GlProcSymbol {
    pub name: String,
    pub address: usize,
}

/// Pure-Rust abstraction over X11/GLX system calls used in `modules/video_output/glx.c`.
pub trait GlxDisplayBackend {
    fn vlc_xlib_init(&mut self) -> bool;
    fn x_open_display(&mut self, name: Option<&str>) -> Option<u64>;
    fn x_close_display(&mut self, display: u64);

    fn glx_query_version(&self, display: u64) -> Option<(i32, i32)>;
    fn glx_query_extensions_string(&self, display: u64, screen_num: i32) -> Option<&str>;
    fn glx_get_client_string(&self, display: u64, name: i32) -> Option<&str>;

    fn x_get_window_attributes(&self, display: u64, window: u64) -> Option<XWindowAttributes>;
    fn x_create_window(
        &mut self,
        display: u64,
        parent: u64,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
        border_width: u32,
        depth: i32,
        class: u32,
        visual_id: u64,
        value_mask: u64,
        attrs: &XSetWindowAttributes,
    ) -> u64;
    fn x_map_window(&mut self, display: u64, window: u64);
    fn x_resize_window(&mut self, display: u64, window: u64, width: u32, height: u32);
    fn x_last_known_request_processed(&self, display: u64) -> u64;
    fn x_next_request(&mut self, display: u64) -> u64;
    fn x_sync(&mut self, display: u64, discard: bool);

    fn glx_choose_fb_config(
        &self,
        display: u64,
        screen_num: i32,
        attribs: &[i32],
    ) -> Option<Vec<GlxFbConfig>>;
    fn glx_create_window(&mut self, display: u64, config: &GlxFbConfig, x11_win: u64) -> u64;
    fn glx_destroy_window(&mut self, display: u64, glx_win: u64);
    fn glx_create_new_context(
        &mut self,
        display: u64,
        config: &GlxFbConfig,
        render_type: i32,
        share_list: Option<u64>,
        direct: bool,
    ) -> Option<u64>;
    fn glx_destroy_context(&mut self, display: u64, ctx: u64);

    fn glx_get_current_state(&self) -> GlxCurrentState;
    fn glx_make_context_current(
        &mut self,
        display: u64,
        draw: u64,
        read: u64,
        ctx: Option<u64>,
    ) -> bool;
    fn glx_wait_gl(&mut self);
    fn glx_wait_x(&mut self);
    fn glx_swap_buffers(&mut self, display: u64, drawable: u64);
    fn glx_get_proc_address(&self, procname: &str) -> Option<GlProcSymbol>;

    fn glx_swap_interval_sgi(&mut self, interval: i32) -> i32;
    fn glx_swap_interval_ext(&mut self, display: u64, drawable: u64, interval: i32);
}

/// Pure-Rust representation of `vlc_gl_t` with bound GLX state and diagnostics.
#[derive(Debug, Clone)]
pub struct VlcGl {
    pub surface: VlcWindowSurface,
    pub sys: Option<VlcGlSys>,
    pub ops: Option<VlcGlOperationsInfo>,
    pub swap_interval_set: bool,
    pub logs: Vec<String>,
}

impl VlcGl {
    pub fn new(surface: VlcWindowSurface) -> Self {
        Self {
            surface,
            sys: None,
            ops: None,
            swap_interval_set: false,
            logs: Vec::new(),
        }
    }

    fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("dbg: {}", msg.into()));
    }

    fn msg_err(&mut self, msg: impl Into<String>) {
        self.logs.push(format!("err: {}", msg.into()));
    }
}

/// Checks whether the GLX version on `display` is supported (`CheckGLX`).
///
/// Mirrors `glx.c`: requires `glXQueryVersion` to succeed with `major == 1` and `minor >= 3`.
pub fn check_glx<B: GlxDisplayBackend>(gl: &mut VlcGl, backend: &B, display: u64) -> bool {
    match backend.glx_query_version(display) {
        None => {
            gl.msg_dbg("GLX extension not available");
            false
        }
        Some((major, minor)) if major != GLX_REQUIRED_MAJOR => {
            gl.msg_dbg(format!("GLX extension version {major}.{minor} unknown"));
            false
        }
        Some((major, minor)) if minor < GLX_REQUIRED_MINOR => {
            gl.msg_dbg(format!("GLX extension version {major}.{minor} too old"));
            false
        }
        Some((major, minor)) => {
            gl.msg_dbg(format!("using GLX extension version {major}.{minor}"));
            true
        }
    }
}

/// Checks whether a space-delimited extension token is present in a GLX extensions string (`CheckGLXext`).
pub fn check_glx_ext_in_string(exts: &str, ext: &str) -> bool {
    if ext.is_empty() {
        return false;
    }
    exts.split(' ').any(|token| !token.is_empty() && token == ext)
}

/// Queries the backend's extension string for `screen_num` and checks for `ext` (`CheckGLXext`).
pub fn check_glx_ext<B: GlxDisplayBackend>(
    backend: &B,
    display: u64,
    screen_num: i32,
    ext: &str,
) -> bool {
    match backend.glx_query_extensions_string(display, screen_num) {
        Some(exts) => check_glx_ext_in_string(exts, ext),
        None => false,
    }
}

/// Checks whether a `GlxFbConfig` satisfies a `None`-terminated GLX attribute list.
pub fn fbconfig_matches_attribs(config: &GlxFbConfig, attribs: &[i32]) -> bool {
    let mut i = 0usize;
    while i < attribs.len() {
        let key = attribs[i];
        if key == GLX_NONE {
            break;
        }
        let Some(&val) = attribs.get(i + 1) else {
            return false;
        };
        i += 2;
        match key {
            GLX_RED_SIZE => {
                if config.red_size < val {
                    return false;
                }
            }
            GLX_GREEN_SIZE => {
                if config.green_size < val {
                    return false;
                }
            }
            GLX_BLUE_SIZE => {
                if config.blue_size < val {
                    return false;
                }
            }
            GLX_DOUBLEBUFFER => {
                let want = val != GLX_FALSE;
                if config.double_buffer != want {
                    return false;
                }
            }
            GLX_X_RENDERABLE => {
                let want = val != GLX_FALSE;
                if config.x_renderable != want {
                    return false;
                }
            }
            GLX_DRAWABLE_TYPE => {
                if (config.drawable_type & val) != val {
                    return false;
                }
            }
            _ => {}
        }
    }
    true
}

/// Makes the GLX context current on the bound window (`MakeCurrent`).
pub fn make_current<B: GlxDisplayBackend>(gl: &VlcGl, backend: &mut B) -> VlcResult<()> {
    let sys = gl.sys.ok_or(VlcError::NoObj)?;
    if !backend.glx_make_context_current(sys.display, sys.win, sys.win, Some(sys.ctx)) {
        return Err(VlcError::Generic("glXMakeContextCurrent failed".into()));
    }
    Ok(())
}

/// Releases the current GLX context (`ReleaseCurrent`).
pub fn release_current<B: GlxDisplayBackend>(gl: &VlcGl, backend: &mut B) -> VlcResult<()> {
    let sys = gl.sys.ok_or(VlcError::NoObj)?;
    backend.glx_make_context_current(sys.display, 0, 0, None);
    Ok(())
}

/// Resizes the underlying X11 window while synchronizing GL and X11 (`Resize`).
pub fn resize<B: GlxDisplayBackend>(
    gl: &VlcGl,
    backend: &mut B,
    width: u32,
    height: u32,
) -> VlcResult<()> {
    let sys = gl.sys.ok_or(VlcError::NoObj)?;

    let old = backend.glx_get_current_state();
    let made_current =
        backend.glx_make_context_current(sys.display, sys.win, sys.win, Some(sys.ctx));
    if made_current {
        backend.glx_wait_gl();
    }

    let init_serial = backend.x_last_known_request_processed(sys.display);
    let resize_serial = backend.x_next_request(sys.display);
    backend.x_resize_window(sys.display, sys.x11_win, width, height);

    if made_current {
        backend.glx_wait_x();
        if let Some(old_display) = old.display {
            backend.glx_make_context_current(old_display, old.draw, old.read, old.context);
        } else {
            backend.glx_make_context_current(sys.display, 0, 0, None);
        }
    }

    let processed = backend.x_last_known_request_processed(sys.display);
    if processed.wrapping_sub(init_serial) < resize_serial.wrapping_sub(init_serial) {
        backend.x_sync(sys.display, false);
    }
    Ok(())
}

/// Swaps front and back GLX buffers, preserving any pre-existing foreign context (`SwapBuffers`).
pub fn swap_buffers<B: GlxDisplayBackend>(gl: &VlcGl, backend: &mut B) -> VlcResult<()> {
    let sys = gl.sys.ok_or(VlcError::NoObj)?;
    let previous = backend.glx_get_current_state();

    if previous.display != Some(sys.display) || previous.context != Some(sys.ctx) {
        backend.glx_make_context_current(sys.display, sys.win, sys.win, Some(sys.ctx));
        backend.glx_swap_buffers(sys.display, sys.win);
        if let Some(prev_dpy) = previous.display {
            backend.glx_make_context_current(
                prev_dpy,
                previous.draw,
                previous.read,
                previous.context,
            );
        } else {
            backend.glx_make_context_current(sys.display, 0, 0, None);
        }
    } else {
        backend.glx_swap_buffers(sys.display, sys.win);
    }
    Ok(())
}

/// Resolves an OpenGL/GLX procedure symbol (`GetSymbol`).
pub fn get_symbol<B: GlxDisplayBackend>(backend: &B, procname: &str) -> Option<GlProcSymbol> {
    backend.glx_get_proc_address(procname)
}

/// Destroys the GLX context, GLX window, and X11 display connection (`Close`).
pub fn close<B: GlxDisplayBackend>(gl: &mut VlcGl, backend: &mut B) {
    if let Some(sys) = gl.sys.take() {
        backend.glx_destroy_context(sys.display, sys.ctx);
        backend.glx_destroy_window(sys.display, sys.win);
        backend.x_close_display(sys.display);
    }
    gl.ops = None;
}

/// Opens and initializes the GLX OpenGL module (`Open`).
pub fn open<B: GlxDisplayBackend>(
    gl: &mut VlcGl,
    backend: &mut B,
    width: u32,
    height: u32,
    gl_cfg: &VlcGlCfg,
) -> VlcResult<()> {
    if gl_cfg.need_alpha {
        gl.msg_err("Cannot support alpha yet");
        return Err(VlcError::Unsupported("Cannot support alpha yet".into()));
    }

    if gl.surface.window_type != VlcWindowType::Xid || !backend.vlc_xlib_init() {
        return Err(VlcError::Generic(
            "X11 window surface or xlib initialization unavailable".into(),
        ));
    }

    let dpy = backend
        .x_open_display(gl.surface.display_x11.as_deref())
        .ok_or_else(|| VlcError::Generic("XOpenDisplay failed".into()))?;

    let mut sys = VlcGlSys {
        display: dpy,
        win: 0,
        ctx: 0,
        x11_win: 0,
    };

    if !check_glx(gl, backend, dpy) {
        backend.x_close_display(dpy);
        return Err(VlcError::Generic("CheckGLX failed".into()));
    }

    let Some(wa) = backend.x_get_window_attributes(dpy, gl.surface.handle_xid) else {
        backend.x_close_display(dpy);
        return Err(VlcError::Generic("XGetWindowAttributes failed".into()));
    };

    let mask = CW_BACK_PIXEL | CW_BORDER_PIXEL | CW_BIT_GRAVITY | CW_COLORMAP;
    let swa = XSetWindowAttributes {
        background_pixel: wa.black_pixel,
        border_pixel: wa.black_pixel,
        bit_gravity: NORTH_WEST_GRAVITY,
        colormap: wa.default_colormap,
    };

    sys.x11_win = backend.x_create_window(
        dpy,
        gl.surface.handle_xid,
        0,
        0,
        width,
        height,
        0,
        wa.default_depth,
        INPUT_OUTPUT,
        wa.default_visual_id,
        mask,
        &swa,
    );
    backend.x_map_window(dpy, sys.x11_win);

    let snum = wa.screen_num;
    let visual = wa.visual_id;

    let Some(confs) = backend.glx_choose_fb_config(dpy, snum, &DEFAULT_FBCONFIG_ATTRIBS) else {
        gl.msg_err("cannot choose GLX frame buffer configurations");
        backend.x_close_display(dpy);
        return Err(VlcError::Generic(
            "cannot choose GLX frame buffer configurations".into(),
        ));
    };

    let matched_conf = confs
        .into_iter()
        .find(|conf| conf.visual_id == Some(visual));

    let Some(conf) = matched_conf else {
        gl.msg_err("cannot match GLX frame buffer configuration");
        backend.x_close_display(dpy);
        return Err(VlcError::Generic(
            "cannot match GLX frame buffer configuration".into(),
        ));
    };

    sys.win = backend.glx_create_window(dpy, &conf, sys.x11_win);
    if sys.win == 0 {
        gl.msg_err("cannot create GLX window");
        backend.x_close_display(dpy);
        return Err(VlcError::Generic("cannot create GLX window".into()));
    }

    let Some(ctx) = backend.glx_create_new_context(dpy, &conf, GLX_RGBA_TYPE, None, true) else {
        backend.glx_destroy_window(dpy, sys.win);
        gl.msg_err("cannot create GLX context");
        backend.x_close_display(dpy);
        return Err(VlcError::Generic("cannot create GLX context".into()));
    };
    sys.ctx = ctx;

    gl.sys = Some(sys);
    gl.ops = Some(VlcGlOperationsInfo::GLX_OPS);

    let mut is_swap_interval_set = false;
    let _ = make_current(gl, backend);

    if !is_swap_interval_set && check_glx_ext(backend, dpy, snum, GLX_SGI_SWAP_CONTROL_EXT) {
        if backend.glx_get_proc_address("glXSwapIntervalSGI").is_some() {
            is_swap_interval_set = backend.glx_swap_interval_sgi(1) == 0;
        }
    }

    if !is_swap_interval_set && check_glx_ext(backend, dpy, snum, GLX_EXT_SWAP_CONTROL_EXT) {
        if backend.glx_get_proc_address("glXSwapIntervalEXT").is_some() {
            backend.glx_swap_interval_ext(dpy, sys.win, 1);
            is_swap_interval_set = true;
        }
    }

    let _ = release_current(gl, backend);
    gl.swap_interval_set = is_swap_interval_set;

    // Prevent other GL backends (like EGL) from opening on the same X11 window
    // on NVIDIA drivers, avoiding libEGL_nvidia.so SEGFAULT after GLX.
    if let Some(vendor) = backend.glx_get_client_string(dpy, GLX_VENDOR) {
        if vendor.starts_with("NVIDIA") {
            gl.surface.var_create("gl", VlcVarType::String);
            gl.surface.var_set_string("gl", "glx")?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone)]
    struct MockGlxBackend {
        xlib_ok: bool,
        open_display_ok: bool,
        display_id: u64,
        closed_displays: Vec<u64>,
        glx_version: Option<(i32, i32)>,
        extensions: String,
        vendor: Option<String>,
        window_attrs: Option<XWindowAttributes>,
        fb_configs: Option<Vec<GlxFbConfig>>,
        next_x11_win: u64,
        next_glx_win: u64,
        next_ctx: u64,
        fail_glx_win: bool,
        fail_ctx: bool,
        current: GlxCurrentState,
        processed_serial: u64,
        next_req_serial: u64,
        auto_advance_processed_on_resize: bool,
        sync_calls: u32,
        swap_calls: u32,
        wait_gl_calls: u32,
        wait_x_calls: u32,
        sgi_swap_interval_ret: i32,
        sgi_calls: Vec<i32>,
        ext_calls: Vec<(u64, u64, i32)>,
        symbols: HashMap<String, usize>,
        resized_to: Option<(u32, u32)>,
    }

    impl Default for MockGlxBackend {
        fn default() -> Self {
            let mut symbols = HashMap::new();
            symbols.insert("glXSwapIntervalSGI".into(), 0x1001);
            symbols.insert("glXSwapIntervalEXT".into(), 0x1002);
            symbols.insert("glClear".into(), 0x2001);
            Self {
                xlib_ok: true,
                open_display_ok: true,
                display_id: 100,
                closed_displays: Vec::new(),
                glx_version: Some((1, 4)),
                extensions: "GLX_ARB_get_proc_address GLX_SGI_swap_control GLX_EXT_swap_control"
                    .into(),
                vendor: Some("Mesa Project and SGI".into()),
                window_attrs: Some(XWindowAttributes {
                    screen_num: 0,
                    visual_id: 0x21,
                    black_pixel: 0,
                    default_depth: 24,
                    default_colormap: 0x40,
                    default_visual_id: 0x21,
                }),
                fb_configs: Some(vec![GlxFbConfig {
                    config_id: 1,
                    visual_id: Some(0x21),
                    red_size: 8,
                    green_size: 8,
                    blue_size: 8,
                    double_buffer: true,
                    x_renderable: true,
                    drawable_type: GLX_WINDOW_BIT,
                }]),
                next_x11_win: 500,
                next_glx_win: 600,
                next_ctx: 700,
                fail_glx_win: false,
                fail_ctx: false,
                current: GlxCurrentState::default(),
                processed_serial: 10,
                next_req_serial: 11,
                auto_advance_processed_on_resize: false,
                sync_calls: 0,
                swap_calls: 0,
                wait_gl_calls: 0,
                wait_x_calls: 0,
                sgi_swap_interval_ret: 0,
                sgi_calls: Vec::new(),
                ext_calls: Vec::new(),
                symbols,
                resized_to: None,
            }
        }
    }

    impl GlxDisplayBackend for MockGlxBackend {
        fn vlc_xlib_init(&mut self) -> bool {
            self.xlib_ok
        }

        fn x_open_display(&mut self, _name: Option<&str>) -> Option<u64> {
            self.open_display_ok.then_some(self.display_id)
        }

        fn x_close_display(&mut self, display: u64) {
            self.closed_displays.push(display);
        }

        fn glx_query_version(&self, _display: u64) -> Option<(i32, i32)> {
            self.glx_version
        }

        fn glx_query_extensions_string(&self, _display: u64, _screen_num: i32) -> Option<&str> {
            Some(self.extensions.as_str())
        }

        fn glx_get_client_string(&self, _display: u64, name: i32) -> Option<&str> {
            if name == GLX_VENDOR {
                self.vendor.as_deref()
            } else {
                None
            }
        }

        fn x_get_window_attributes(&self, _display: u64, _window: u64) -> Option<XWindowAttributes> {
            self.window_attrs
        }

        fn x_create_window(
            &mut self,
            _display: u64,
            _parent: u64,
            _x: i32,
            _y: i32,
            _width: u32,
            _height: u32,
            _border_width: u32,
            _depth: i32,
            _class: u32,
            _visual_id: u64,
            _value_mask: u64,
            _attrs: &XSetWindowAttributes,
        ) -> u64 {
            self.next_x11_win += 1;
            self.next_x11_win
        }

        fn x_map_window(&mut self, _display: u64, _window: u64) {}

        fn x_resize_window(&mut self, _display: u64, _window: u64, width: u32, height: u32) {
            self.resized_to = Some((width, height));
            if self.auto_advance_processed_on_resize {
                self.processed_serial = self.next_req_serial;
            }
        }

        fn x_last_known_request_processed(&self, _display: u64) -> u64 {
            self.processed_serial
        }

        fn x_next_request(&mut self, _display: u64) -> u64 {
            let r = self.next_req_serial;
            self.next_req_serial = self.next_req_serial.wrapping_add(1);
            r
        }

        fn x_sync(&mut self, _display: u64, _discard: bool) {
            self.sync_calls += 1;
            self.processed_serial = self.next_req_serial;
        }

        fn glx_choose_fb_config(
            &self,
            _display: u64,
            _screen_num: i32,
            attribs: &[i32],
        ) -> Option<Vec<GlxFbConfig>> {
            self.fb_configs.as_ref().map(|configs| {
                configs
                    .iter()
                    .copied()
                    .filter(|c| fbconfig_matches_attribs(c, attribs))
                    .collect()
            })
        }

        fn glx_create_window(&mut self, _display: u64, _config: &GlxFbConfig, _x11_win: u64) -> u64 {
            if self.fail_glx_win {
                0
            } else {
                self.next_glx_win += 1;
                self.next_glx_win
            }
        }

        fn glx_destroy_window(&mut self, _display: u64, _glx_win: u64) {}

        fn glx_create_new_context(
            &mut self,
            _display: u64,
            _config: &GlxFbConfig,
            _render_type: i32,
            _share_list: Option<u64>,
            _direct: bool,
        ) -> Option<u64> {
            if self.fail_ctx {
                None
            } else {
                self.next_ctx += 1;
                Some(self.next_ctx)
            }
        }

        fn glx_destroy_context(&mut self, _display: u64, _ctx: u64) {}

        fn glx_get_current_state(&self) -> GlxCurrentState {
            self.current
        }

        fn glx_make_context_current(
            &mut self,
            display: u64,
            draw: u64,
            read: u64,
            ctx: Option<u64>,
        ) -> bool {
            self.current = GlxCurrentState {
                display: ctx.map(|_| display),
                draw,
                read,
                context: ctx,
            };
            true
        }

        fn glx_wait_gl(&mut self) {
            self.wait_gl_calls += 1;
        }

        fn glx_wait_x(&mut self) {
            self.wait_x_calls += 1;
        }

        fn glx_swap_buffers(&mut self, _display: u64, _drawable: u64) {
            self.swap_calls += 1;
        }

        fn glx_get_proc_address(&self, procname: &str) -> Option<GlProcSymbol> {
            self.symbols.get(procname).map(|&address| GlProcSymbol {
                name: procname.to_owned(),
                address,
            })
        }

        fn glx_swap_interval_sgi(&mut self, interval: i32) -> i32 {
            self.sgi_calls.push(interval);
            self.sgi_swap_interval_ret
        }

        fn glx_swap_interval_ext(&mut self, display: u64, drawable: u64, interval: i32) {
            self.ext_calls.push((display, drawable, interval));
        }
    }

    #[test]
    fn test_check_glx_version_and_extensions() {
        let surface = VlcWindowSurface::new_x11(Some(":0".into()), 42);
        let mut gl = VlcGl::new(surface);
        let mut backend = MockGlxBackend::default();

        backend.glx_version = Some((1, 3));
        assert!(check_glx(&mut gl, &backend, 100));

        backend.glx_version = Some((1, 2));
        assert!(!check_glx(&mut gl, &backend, 100));

        backend.glx_version = Some((2, 0));
        assert!(!check_glx(&mut gl, &backend, 100));

        backend.glx_version = None;
        assert!(!check_glx(&mut gl, &backend, 100));

        assert!(check_glx_ext_in_string(
            "  GLX_ARB_get_proc_address   GLX_EXT_swap_control ",
            "GLX_EXT_swap_control"
        ));
        assert!(!check_glx_ext_in_string(
            "GLX_EXT_swap_control_tear",
            "GLX_EXT_swap_control"
        ));
        assert!(!check_glx_ext_in_string("GLX_EXT_swap_control", ""));
    }

    #[test]
    fn test_open_rejects_alpha_and_non_x11_and_cleans_up_on_visual_mismatch() {
        let mut backend = MockGlxBackend::default();

        let mut gl_alpha = VlcGl::new(VlcWindowSurface::new_x11(None, 1));
        let err = open(&mut gl_alpha, &mut backend, 640, 480, &VlcGlCfg { need_alpha: true });
        assert!(matches!(err, Err(VlcError::Unsupported(_))));

        let mut gl_wayland = VlcGl::new(VlcWindowSurface {
            window_type: VlcWindowType::Wayland,
            ..VlcWindowSurface::default()
        });
        let err = open(&mut gl_wayland, &mut backend, 640, 480, &VlcGlCfg::default());
        assert!(matches!(err, Err(VlcError::Generic(_))));

        // Visual mismatch must close the opened X11 display and return error.
        backend.fb_configs.as_mut().unwrap()[0].visual_id = Some(0x99);
        let mut gl_mismatch = VlcGl::new(VlcWindowSurface::new_x11(None, 1));
        let err = open(&mut gl_mismatch, &mut backend, 640, 480, &VlcGlCfg::default());
        assert!(matches!(err, Err(VlcError::Generic(_))));
        assert_eq!(backend.closed_displays, vec![100]);
    }

    #[test]
    fn test_lifecycle_resize_swap_and_symbol_lookup() {
        let mut backend = MockGlxBackend::default();
        let mut gl = VlcGl::new(VlcWindowSurface::new_x11(Some(":0".into()), 77));

        open(&mut gl, &mut backend, 1280, 720, &VlcGlCfg::default()).expect("open should succeed");
        assert!(gl.sys.is_some());
        assert_eq!(gl.ops, Some(VlcGlOperationsInfo::GLX_OPS));
        assert!(gl.swap_interval_set);
        assert_eq!(backend.sgi_calls, vec![1]);
        assert!(backend.ext_calls.is_empty());

        // Foreign context bound prior to resize & swap must be restored.
        let foreign = GlxCurrentState {
            display: Some(999),
            draw: 88,
            read: 89,
            context: Some(777),
        };
        backend.current = foreign;

        resize(&gl, &mut backend, 1920, 1080).expect("resize should succeed");
        assert_eq!(backend.resized_to, Some((1920, 1080)));
        assert_eq!(backend.wait_gl_calls, 1);
        assert_eq!(backend.wait_x_calls, 1);
        assert_eq!(backend.sync_calls, 1);
        assert_eq!(backend.current, foreign);

        swap_buffers(&gl, &mut backend).expect("swap should succeed");
        assert_eq!(backend.swap_calls, 1);
        assert_eq!(backend.current, foreign);

        let sym = get_symbol(&backend, "glClear").expect("glClear symbol expected");
        assert_eq!(sym.address, 0x2001);

        close(&mut gl, &mut backend);
        assert!(gl.sys.is_none());
        assert!(gl.ops.is_none());
        assert_eq!(backend.closed_displays, vec![100]);
    }

    #[test]
    fn test_swap_interval_ext_fallback_and_nvidia_egl_guard() {
        let mut backend = MockGlxBackend {
            extensions: "GLX_EXT_swap_control".into(),
            vendor: Some("NVIDIA Corporation".into()),
            ..MockGlxBackend::default()
        };
        let mut gl = VlcGl::new(VlcWindowSurface::new_x11(None, 55));

        open(&mut gl, &mut backend, 800, 600, &VlcGlCfg::default()).expect("open should succeed");
        assert!(gl.swap_interval_set);
        assert!(backend.sgi_calls.is_empty());
        assert_eq!(backend.ext_calls.len(), 1);
        assert_eq!(backend.ext_calls[0].2, 1);
        assert_eq!(gl.surface.var_get_string("gl"), Some("glx"));
    }

    #[test]
    fn test_module_metadata_and_fbconfig_attribs() {
        assert_eq!(MODULE_SHORTNAME, "GLX");
        assert_eq!(MODULE_CAPABILITY, "opengl");
        assert_eq!(MODULE_SCORE, 20);
        assert_eq!(*DEFAULT_FBCONFIG_ATTRIBS.last().unwrap(), GLX_NONE);

        let valid = GlxFbConfig {
            config_id: 2,
            visual_id: Some(0x21),
            red_size: 8,
            green_size: 8,
            blue_size: 8,
            double_buffer: true,
            x_renderable: true,
            drawable_type: GLX_WINDOW_BIT,
        };
        assert!(fbconfig_matches_attribs(&valid, &DEFAULT_FBCONFIG_ATTRIBS));

        let non_double = GlxFbConfig {
            double_buffer: false,
            ..valid
        };
        assert!(!fbconfig_matches_attribs(&non_double, &DEFAULT_FBCONFIG_ATTRIBS));
    }
}
