//! Pure-Rust port of `videolan/vlc` `src/video_output/opengl.c` (VLC GL API).
//!
//! Upstream source: `src/video_output/opengl.c` (Copyright (C) 2011 Rémi Denis-Courmont)
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) / GNU General Public License v2.0 or later (`GPL-2.0-or-later`).
//!
//! This module implements OpenGL and OpenGL ES2 context creation (both on-screen
//! and off-screen), lifecycle management (`vlc_gl_create`, `vlc_gl_create_offscreen`,
//! `vlc_gl_delete`), and thread-safe window-backed OpenGL surface management
//! (`vlc_gl_surface_create`, `vlc_gl_surface_check_size`, `vlc_gl_surface_destroy`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Flag selecting desktop OpenGL (`VLC_OPENGL`).
pub const VLC_OPENGL: u32 = 0;
/// Flag selecting OpenGL ES 2.0 (`VLC_OPENGL_ES2`).
pub const VLC_OPENGL_ES2: u32 = 1;

/// Sentinel unknown fourcc (`VLC_CODEC_UNKNOWN`).
pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc(0);

/// Default OpenGL configuration (`gl_cfg_default` in `opengl.c`).
pub const VLC_GL_CFG_DEFAULT: VlcGlCfg = VlcGlCfg { need_alpha: false };

/// OpenGL API kind (`enum vlc_gl_api_type` in `include/vlc_opengl.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcGlApiType {
    /// Desktop OpenGL (`VLC_OPENGL`).
    #[default]
    OpenGl = VLC_OPENGL,
    /// OpenGL ES 2.0 (`VLC_OPENGL_ES2`).
    OpenGlEs2 = VLC_OPENGL_ES2,
}

impl VlcGlApiType {
    /// Maps a `flags` value from `vlc_gl_create` / `vlc_gl_create_offscreen` to an API type
    /// and VLC module capability string.
    pub fn from_flags(flags: u32, offscreen: bool) -> VlcResult<(Self, &'static str)> {
        match (flags, offscreen) {
            (VLC_OPENGL, false) => Ok((Self::OpenGl, "opengl")),
            (VLC_OPENGL_ES2, false) => Ok((Self::OpenGlEs2, "opengl es2")),
            (VLC_OPENGL, true) => Ok((Self::OpenGl, "opengl offscreen")),
            (VLC_OPENGL_ES2, true) => Ok((Self::OpenGlEs2, "opengl es2 offscreen")),
            _ => Err(VlcError::InvalidArg(format!("unsupported GL flags: {flags}"))),
        }
    }
}

/// Picture orientation (`enum video_orientation_t` in `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoOrientation {
    /// Top line represents top, left column represents left (`ORIENT_NORMAL`).
    #[default]
    OrientTopLeft = 0,
    /// Flipped horizontally (`ORIENT_HFLIPPED`).
    OrientTopRight = 1,
    /// Flipped vertically (`ORIENT_VFLIPPED`).
    OrientBottomLeft = 2,
    /// Rotated 180 degrees (`ORIENT_ROTATED_180`).
    OrientBottomRight = 3,
    /// Transposed (`ORIENT_TRANSPOSED`).
    OrientLeftTop = 4,
    /// Rotated 90 degrees anti-clockwise (`ORIENT_ROTATED_270`).
    OrientLeftBottom = 5,
    /// Rotated 90 degrees clockwise (`ORIENT_ROTATED_90`).
    OrientRightTop = 6,
    /// Anti-transposed (`ORIENT_ANTI_TRANSPOSED`).
    OrientRightBottom = 7,
}

impl VideoOrientation {
    /// Normal orientation alias (`ORIENT_NORMAL`).
    pub const NORMAL: Self = Self::OrientTopLeft;
    /// Horizontal flip alias (`ORIENT_HFLIPPED`).
    pub const HFLIPPED: Self = Self::OrientTopRight;
    /// Vertical flip alias (`ORIENT_VFLIPPED`).
    pub const VFLIPPED: Self = Self::OrientBottomLeft;
    /// 180-degree rotation alias (`ORIENT_ROTATED_180`).
    pub const ROTATED_180: Self = Self::OrientBottomRight;
    /// Transposed alias (`ORIENT_TRANSPOSED`).
    pub const TRANSPOSED: Self = Self::OrientLeftTop;
    /// 270-degree rotation alias (`ORIENT_ROTATED_270`).
    pub const ROTATED_270: Self = Self::OrientLeftBottom;
    /// 90-degree rotation alias (`ORIENT_ROTATED_90`).
    pub const ROTATED_90: Self = Self::OrientRightTop;
    /// Anti-transposed alias (`ORIENT_ANTI_TRANSPOSED`).
    pub const ANTI_TRANSPOSED: Self = Self::OrientRightBottom;
}

/// OpenGL context configuration (`struct vlc_gl_cfg` in `include/vlc_opengl.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlCfg {
    /// Whether the GL surface requires an alpha channel (`false` by default).
    pub need_alpha: bool,
}

/// Lightweight VLC object resource tracker (`vlc_objres_*`).
///
/// Tracks cleanup callbacks attached to an object and runs them in LIFO order
/// on `clear()`.
#[derive(Default)]
pub struct VlcObjRes {
    cleanups: Vec<Box<dyn FnOnce() + Send>>,
}

impl std::fmt::Debug for VlcObjRes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcObjRes")
            .field("pending_cleanups", &self.cleanups.len())
            .finish()
    }
}

impl VlcObjRes {
    /// Creates an empty object resource list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a cleanup callback (`vlc_objres_add`).
    pub fn add<F>(&mut self, cleanup: F)
    where
        F: FnOnce() + Send + 'static,
    {
        self.cleanups.push(Box::new(cleanup));
    }

    /// Returns the number of registered object resources.
    pub fn len(&self) -> usize {
        self.cleanups.len()
    }

    /// Returns `true` if no resources are registered.
    pub fn is_empty(&self) -> bool {
        self.cleanups.is_empty()
    }

    /// Releases all registered resources in reverse order (`vlc_objres_clear`).
    pub fn clear(&mut self) {
        while let Some(cleanup) = self.cleanups.pop() {
            cleanup();
        }
    }
}

impl Drop for VlcObjRes {
    fn drop(&mut self) {
        self.clear();
    }
}

/// Minimal VLC object base (`vlc_object_t`) providing variable lookup and logging.
#[derive(Debug, Clone, Default)]
pub struct VlcObject {
    /// Object type name (e.g. `"gl"`, `"window"`).
    pub type_name: String,
    /// Object variables queried by `var_inherit_*`.
    pub vars: HashMap<String, VlcValue>,
    /// Captured debug log lines (`msg_Dbg`).
    pub debug_logs: Arc<Mutex<Vec<String>>>,
}

impl VlcObject {
    /// Creates a new VLC object descriptor (`vlc_custom_create`).
    pub fn new(type_name: impl Into<String>) -> Self {
        Self {
            type_name: type_name.into(),
            vars: HashMap::new(),
            debug_logs: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Sets an object variable value.
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Inherits a string variable (`var_InheritString`).
    pub fn var_inherit_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        }
    }

    /// Appends a debug log message (`msg_Dbg`).
    pub fn log_dbg(&self, msg: impl Into<String>) {
        if let Ok(mut logs) = self.debug_logs.lock() {
            logs.push(msg.into());
        }
    }
}

/// Decoder device reference (`struct vlc_decoder_device`), managed via `Arc`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDecoderDevice {
    /// Device backend identifier (e.g. `"vaapi"`, `"nvdec"`, `"d3d11"`).
    pub kind: String,
}

impl VlcDecoderDevice {
    /// Creates a new decoder device handle.
    pub fn new(kind: impl Into<String>) -> Arc<Self> {
        Arc::new(Self { kind: kind.into() })
    }
}

/// Window desired configuration (`vlc_window_cfg_t` in `include/vlc_window.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcWindowCfg {
    /// Whether the window should be fullscreen.
    pub is_fullscreen: bool,
    /// Whether the window should have decorations.
    pub is_decorated: bool,
    /// Intended pixel width of the window.
    pub width: u32,
    /// Intended pixel height of the window.
    pub height: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct VlcGlSurfaceInner {
    /// Pending width (`None` corresponds to `-1` in C).
    width: Option<u32>,
    /// Pending height (`None` corresponds to `-1` in C).
    height: Option<u32>,
}

/// Thread-safe pending resize state (`vlc_gl_surface_t` in `opengl.c`).
#[derive(Debug)]
pub struct VlcGlSurface {
    lock: Mutex<VlcGlSurfaceInner>,
}

impl VlcGlSurface {
    /// Allocates and initializes a surface resize tracker with initial dimensions.
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            lock: Mutex::new(VlcGlSurfaceInner {
                width: Some(width),
                height: Some(height),
            }),
        }
    }
}

/// Window resize acknowledgement callback (`vlc_window_ack_cb`).
pub type VlcWindowAckFn<'a> = &'a (dyn for<'b> Fn(&'b VlcWindow, u32, u32) + 'a);

/// Window resize callback type (`vlc_window_callbacks::resized`).
pub type VlcWindowResizedFn =
    Arc<dyn for<'a, 'b> Fn(&'a VlcWindow, u32, u32, Option<VlcWindowAckFn<'b>>) + Send + Sync>;

/// Window owner callbacks and private surface pointer (`vlc_window_owner_t`).
#[derive(Clone, Default)]
pub struct VlcWindowOwner {
    /// Callback invoked on window resize events.
    pub resized: Option<VlcWindowResizedFn>,
    /// Opaque owner state (`vlc_gl_surface_t *sys` in `opengl.c`).
    pub sys: Option<Arc<VlcGlSurface>>,
}

impl std::fmt::Debug for VlcWindowOwner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcWindowOwner")
            .field("has_resized", &self.resized.is_some())
            .field("has_sys", &self.sys.is_some())
            .finish()
    }
}

/// Video window abstraction (`vlc_window_t`).
#[derive(Debug)]
pub struct VlcWindow {
    /// Base VLC object metadata/logs.
    pub obj: VlcObject,
    /// Active window module name.
    pub module_name: String,
    /// Whether the window is currently enabled (`vlc_window_Enable`).
    pub enabled: bool,
    /// Current window configuration.
    pub cfg: VlcWindowCfg,
    /// Owner callbacks and `vlc_gl_surface_t` handle.
    pub owner: VlcWindowOwner,
}

impl VlcWindow {
    /// Creates a new window instance (`vlc_window_New` fallback helper).
    pub fn new(module_name: impl Into<String>, owner: VlcWindowOwner, cfg: VlcWindowCfg) -> Self {
        Self {
            obj: VlcObject::new("window"),
            module_name: module_name.into(),
            enabled: false,
            cfg,
            owner,
        }
    }

    /// Enables the window (`vlc_window_Enable`).
    pub fn enable(&mut self) -> VlcResult<()> {
        self.enabled = true;
        Ok(())
    }

    /// Disables the window (`vlc_window_Disable`).
    pub fn disable(&mut self) {
        self.enabled = false;
    }

    /// Reports a resize event from the windowing system through `owner.resized`.
    pub fn report_resized(&self, width: u32, height: u32, ack: Option<VlcWindowAckFn<'_>>) {
        if let Some(ref resized) = self.owner.resized {
            resized(self, width, height, ack);
        }
    }
}

/// Window resize notification handler (`vlc_gl_surface_ResizeNotify` in `opengl.c`).
pub fn vlc_gl_surface_resize_notify(
    surface: &VlcWindow,
    width: u32,
    height: u32,
    cb: Option<VlcWindowAckFn<'_>>,
) {
    let Some(ref sys) = surface.owner.sys else {
        return;
    };

    surface
        .obj
        .log_dbg(format!("resized to {width}x{height}"));

    if let Ok(mut guard) = sys.lock.lock() {
        guard.width = Some(width);
        guard.height = Some(height);

        if let Some(ack) = cb {
            ack(surface, width, height);
        }
    }
}

/// Display placement configuration (`struct vout_display_placement` in `include/vlc_vout_display.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VoutDisplayPlacement {
    /// Requested display pixel width.
    pub width: u32,
    /// Requested display pixel height.
    pub height: u32,
    /// Requested sample aspect ratio.
    pub sar: VlcRational,
}

/// Video output display configuration (`struct vout_display_cfg` in `include/vlc_vout_display.h`).
#[derive(Debug, Clone, Default)]
pub struct VoutDisplayCfg {
    /// Window to use as the OpenGL surface.
    pub window: Option<Arc<Mutex<VlcWindow>>>,
    /// Display placement properties.
    pub display: VoutDisplayPlacement,
}

/// Non-callback fields of `vlc_gl_t`, passed to `VlcGlOperations` callbacks.
#[derive(Debug, Clone)]
pub struct VlcGlInfo {
    /// Activated module name.
    pub module_name: Option<String>,
    /// Associated hardware decoder device (for off-screen rendering).
    pub device: Option<Arc<VlcDecoderDevice>>,
    /// Associated window surface (for on-screen rendering).
    pub surface: Option<Arc<Mutex<VlcWindow>>>,
    /// Output pixel chroma initialized by off-screen GL modules.
    pub offscreen_chroma_out: VlcFourcc,
    /// Optional video context identifier initialized by off-screen GL modules.
    pub offscreen_vctx_out: Option<String>,
    /// Content orientation requested of the OpenGL client.
    pub orientation: VideoOrientation,
    /// OpenGL vs OpenGL ES2 API type.
    pub api_type: VlcGlApiType,
}

impl Default for VlcGlInfo {
    fn default() -> Self {
        Self {
            module_name: None,
            device: None,
            surface: None,
            offscreen_chroma_out: VLC_CODEC_UNKNOWN,
            offscreen_vctx_out: None,
            orientation: VideoOrientation::NORMAL,
            api_type: VlcGlApiType::OpenGl,
        }
    }
}

/// OpenGL provider operation callbacks (`struct vlc_gl_operations` in `include/vlc_opengl.h`).
#[derive(Default)]
pub struct VlcGlOperations {
    /// On-screen buffer swap (`swap`).
    pub swap: Option<Box<dyn FnMut(&VlcGlInfo) + Send>>,
    /// Off-screen buffer swap returning a rendered frame (`swap_offscreen`).
    pub swap_offscreen: Option<Box<dyn FnMut(&VlcGlInfo) -> Option<VlcFrame> + Send>>,
    /// Make the GL context current on the calling thread (`make_current`).
    pub make_current: Option<Box<dyn FnMut(&VlcGlInfo) -> VlcResult<()> + Send>>,
    /// Release the GL context from the calling thread (`release_current`).
    pub release_current: Option<Box<dyn FnMut(&VlcGlInfo) + Send>>,
    /// Notify the GL provider of a surface resize (`resize`).
    pub resize: Option<Box<dyn FnMut(&VlcGlInfo, u32, u32) + Send>>,
    /// Resolve an OpenGL procedure address by symbol name (`get_proc_address`).
    pub get_proc_address: Option<Box<dyn FnMut(&VlcGlInfo, &str) -> Option<usize> + Send>>,
    /// Tear down module state (`close`).
    pub close: Option<Box<dyn FnMut(&VlcGlInfo) + Send>>,
}

impl std::fmt::Debug for VlcGlOperations {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VlcGlOperations")
            .field("has_swap", &self.swap.is_some())
            .field("has_swap_offscreen", &self.swap_offscreen.is_some())
            .field("has_make_current", &self.make_current.is_some())
            .field("has_release_current", &self.release_current.is_some())
            .field("has_resize", &self.resize.is_some())
            .field("has_get_proc_address", &self.get_proc_address.is_some())
            .field("has_close", &self.close.is_some())
            .finish()
    }
}

/// A VLC OpenGL context and its underlying surface/off-screen target (`vlc_gl_t`).
#[derive(Debug)]
pub struct VlcGl {
    /// VLC object base (`obj`).
    pub obj: VlcObject,
    /// OpenGL metadata, surface/device handles, and off-screen output format.
    pub info: VlcGlInfo,
    /// OpenGL provider operation callbacks (`ops`).
    pub ops: VlcGlOperations,
    /// Object-bound resources cleared on failure or deletion.
    pub objres: VlcObjRes,
}

impl VlcGl {
    fn new(api_type: VlcGlApiType) -> Self {
        Self {
            obj: VlcObject::new("gl"),
            info: VlcGlInfo {
                api_type,
                orientation: VideoOrientation::NORMAL,
                ..VlcGlInfo::default()
            },
            ops: VlcGlOperations::default(),
            objres: VlcObjRes::new(),
        }
    }
}

/// Trait implemented by OpenGL provider plugins (`set_callback_opengl*`).
pub trait VlcGlModule: Send + Sync {
    /// Module identifier (e.g. `"glx"`, `"egl_x11"`, `"wgl"`).
    fn name(&self) -> &str;
    /// Capability string (`"opengl"`, `"opengl es2"`, `"opengl offscreen"`, or `"opengl es2 offscreen"`).
    fn capability(&self) -> &str;
    /// Probe priority (higher values are tried first; `0` requires explicit naming).
    fn priority(&self) -> i32 {
        50
    }
    /// Activates the OpenGL provider (`vlc_gl_activate`).
    fn activate(
        &self,
        gl: &mut VlcGl,
        width: u32,
        height: u32,
        cfg: &VlcGlCfg,
    ) -> VlcResult<()>;
}

/// Trait implemented by window provider plugins (`vlc_window_New`).
pub trait VlcWindowModule: Send + Sync {
    /// Module identifier (e.g. `"xdg-shell"`, `"win32"`, `"dummy"`).
    fn name(&self) -> &str;
    /// Probe priority (higher values are tried first; `0` requires explicit naming).
    fn priority(&self) -> i32 {
        50
    }
    /// Opens and configures a `VlcWindow` for the given configuration.
    fn open(
        &self,
        parent: &VlcObject,
        owner: VlcWindowOwner,
        cfg: &VlcWindowCfg,
    ) -> VlcResult<VlcWindow>;
}

fn select_candidates<'a, T>(
    items: &'a [T],
    name_filter: Option<&str>,
    strict: bool,
    get_name: impl Fn(&T) -> &str,
    get_priority: impl Fn(&T) -> i32,
) -> Vec<&'a T> {
    let mut by_priority: Vec<&'a T> = items.iter().collect();
    by_priority.sort_by(|a, b| get_priority(b).cmp(&get_priority(a)));

    let Some(raw) = name_filter.map(str::trim).filter(|s| !s.is_empty()) else {
        return by_priority
            .into_iter()
            .filter(|m| get_priority(m) > 0)
            .collect();
    };

    let mut out: Vec<&'a T> = Vec::new();
    let mut hit_none = false;
    let mut allow_any = !strict;

    for token in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if token == "none" {
            hit_none = true;
            break;
        }
        if token == "any" {
            allow_any = true;
            continue;
        }
        for m in &by_priority {
            if get_name(m) == token && !out.iter().any(|x| std::ptr::eq::<T>(*x, *m)) {
                out.push(*m);
            }
        }
    }

    if !hit_none && allow_any {
        for m in by_priority {
            if get_priority(m) > 0 && !out.iter().any(|x| std::ptr::eq::<T>(*x, m)) {
                out.push(m);
            }
        }
    }

    out
}

/// Registry of OpenGL modules used by `vlc_gl_create` / `vlc_gl_create_offscreen`.
#[derive(Default)]
pub struct VlcGlRegistry {
    modules: Vec<Box<dyn VlcGlModule>>,
}

impl VlcGlRegistry {
    /// Creates an empty OpenGL module registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers an OpenGL provider module.
    pub fn register<M: VlcGlModule + 'static>(&mut self, module: M) {
        self.modules.push(Box::new(module));
    }

    fn probe_and_start(
        &self,
        capability: &str,
        name: Option<&str>,
        strict: bool,
        gl: &mut VlcGl,
        width: u32,
        height: u32,
        gl_cfg: &VlcGlCfg,
    ) -> VlcResult<()> {
        let matching: Vec<&dyn VlcGlModule> = self
            .modules
            .iter()
            .filter(|m| m.capability() == capability)
            .map(|m| m.as_ref())
            .collect();

        let candidates = select_candidates(
            &matching,
            name,
            strict,
            |m| m.name(),
            |m| m.priority(),
        );

        let mut last_err = None;
        for &module in candidates {
            match vlc_gl_start(module, gl, width, height, gl_cfg) {
                Ok(()) => {
                    gl.info.module_name = Some(module.name().to_string());
                    return Ok(());
                }
                Err(err) => {
                    gl.ops = VlcGlOperations::default();
                    gl.info.offscreen_chroma_out = VLC_CODEC_UNKNOWN;
                    gl.info.offscreen_vctx_out = None;
                    last_err = Some(err);
                }
            }
        }

        Err(last_err.unwrap_or_else(|| {
            VlcError::NotFound(format!("no OpenGL module for capability '{capability}'"))
        }))
    }
}

/// Registry of window modules used by `vlc_gl_surface_create`.
#[derive(Default)]
pub struct VlcWindowRegistry {
    modules: Vec<Box<dyn VlcWindowModule>>,
}

impl VlcWindowRegistry {
    /// Creates an empty window module registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a window provider module.
    pub fn register<M: VlcWindowModule + 'static>(&mut self, module: M) {
        self.modules.push(Box::new(module));
    }

    /// Creates a new `VlcWindow` via registered window modules (`vlc_window_New`).
    pub fn new_window(
        &self,
        parent: &VlcObject,
        modlist: Option<&str>,
        owner: VlcWindowOwner,
        cfg: &VlcWindowCfg,
    ) -> VlcResult<Arc<Mutex<VlcWindow>>> {
        let all: Vec<&dyn VlcWindowModule> =
            self.modules.iter().map(|m| m.as_ref()).collect();
        let candidates = select_candidates(
            &all,
            modlist,
            false,
            |m| m.name(),
            |m| m.priority(),
        );

        let mut last_err = None;
        for &module in candidates {
            match module.open(parent, owner.clone(), cfg) {
                Ok(win) => return Ok(Arc::new(Mutex::new(win))),
                Err(err) => last_err = Some(err),
            }
        }

        Err(last_err.unwrap_or_else(|| VlcError::NotFound("no window module available".into())))
    }
}

/// Probing trampoline matching `vlc_gl_start` in `opengl.c`.
///
/// Calls `module.activate(gl, width, height, gl_cfg)` and clears `gl.objres` if
/// activation fails.
pub fn vlc_gl_start(
    module: &dyn VlcGlModule,
    gl: &mut VlcGl,
    width: u32,
    height: u32,
    gl_cfg: &VlcGlCfg,
) -> VlcResult<()> {
    let res = module.activate(gl, width, height, gl_cfg);
    if res.is_err() {
        gl.objres.clear();
    }
    res
}

/// Creates an on-screen OpenGL context (`vlc_gl_Create` in `opengl.c`).
pub fn vlc_gl_create(
    cfg: &VoutDisplayCfg,
    flags: u32,
    name: Option<&str>,
    gl_cfg: Option<&VlcGlCfg>,
    registry: &VlcGlRegistry,
) -> VlcResult<VlcGl> {
    let Some(wnd) = cfg.window.as_ref() else {
        return Err(VlcError::InvalidArg(
            "vout_display_cfg.window must be set for on-screen GL".into(),
        ));
    };

    let gl_cfg = gl_cfg.unwrap_or(&VLC_GL_CFG_DEFAULT);
    let (api_type, cap_type) = VlcGlApiType::from_flags(flags, false)?;

    let mut gl = VlcGl::new(api_type);
    gl.info.surface = Some(Arc::clone(wnd));
    gl.info.device = None;

    registry.probe_and_start(
        cap_type,
        name,
        true,
        &mut gl,
        cfg.display.width,
        cfg.display.height,
        gl_cfg,
    )?;

    if gl.ops.make_current.is_none()
        || gl.ops.release_current.is_none()
        || gl.ops.swap.is_none()
        || gl.ops.get_proc_address.is_none()
    {
        if let Some(ref mut close) = gl.ops.close {
            close(&gl.info);
        }
        gl.objres.clear();
        return Err(VlcError::InvalidArg(
            "GL module missing required on-screen operations".into(),
        ));
    }

    Ok(gl)
}

/// Creates an off-screen OpenGL context (`vlc_gl_CreateOffscreen` in `opengl.c`).
pub fn vlc_gl_create_offscreen(
    _parent: Option<&VlcObject>,
    device: Option<Arc<VlcDecoderDevice>>,
    width: u32,
    height: u32,
    flags: u32,
    name: Option<&str>,
    gl_cfg: Option<&VlcGlCfg>,
    registry: &VlcGlRegistry,
) -> VlcResult<VlcGl> {
    let gl_cfg = gl_cfg.unwrap_or(&VLC_GL_CFG_DEFAULT);
    let (api_type, cap_type) = VlcGlApiType::from_flags(flags, true)?;

    let mut gl = VlcGl::new(api_type);
    gl.info.offscreen_chroma_out = VLC_CODEC_UNKNOWN;
    gl.info.offscreen_vctx_out = None;
    gl.info.surface = None;
    gl.info.device = device;

    if let Err(err) =
        registry.probe_and_start(cap_type, name, true, &mut gl, width, height, gl_cfg)
    {
        gl.info.device = None;
        return Err(err);
    }

    if gl.info.offscreen_chroma_out == VLC_CODEC_UNKNOWN
        || gl.ops.make_current.is_none()
        || gl.ops.release_current.is_none()
        || gl.ops.swap_offscreen.is_none()
        || gl.ops.get_proc_address.is_none()
    {
        if let Some(ref mut close) = gl.ops.close {
            close(&gl.info);
        }
        gl.info.device = None;
        gl.objres.clear();
        return Err(VlcError::InvalidArg(
            "off-screen GL module did not initialize output chroma or required ops".into(),
        ));
    }

    Ok(gl)
}

/// Destroys an OpenGL context and releases its resources (`vlc_gl_Delete` in `opengl.c`).
pub fn vlc_gl_delete(mut gl: VlcGl) {
    if let Some(ref mut close) = gl.ops.close {
        close(&gl.info);
    }
    gl.info.device = None;
    gl.objres.clear();
}

/// Makes the OpenGL context current on the calling thread (`vlc_gl_MakeCurrent`).
pub fn vlc_gl_make_current(gl: &mut VlcGl) -> VlcResult<()> {
    match gl.ops.make_current {
        Some(ref mut f) => f(&gl.info),
        None => Err(VlcError::Unsupported("make_current not implemented".into())),
    }
}

/// Releases the OpenGL context from the calling thread (`vlc_gl_ReleaseCurrent`).
pub fn vlc_gl_release_current(gl: &mut VlcGl) {
    if let Some(ref mut f) = gl.ops.release_current {
        f(&gl.info);
    }
}

/// Resizes the OpenGL viewport/surface (`vlc_gl_Resize`).
pub fn vlc_gl_resize(gl: &mut VlcGl, width: u32, height: u32) {
    if let Some(ref mut f) = gl.ops.resize {
        f(&gl.info, width, height);
    }
}

/// Swaps front/back buffers on an on-screen OpenGL context (`vlc_gl_Swap`).
pub fn vlc_gl_swap(gl: &mut VlcGl) {
    if let Some(ref mut f) = gl.ops.swap {
        f(&gl.info);
    }
}

/// Swaps and returns the rendered frame on an off-screen OpenGL context (`vlc_gl_SwapOffscreen`).
pub fn vlc_gl_swap_offscreen(gl: &mut VlcGl) -> Option<VlcFrame> {
    gl.ops
        .swap_offscreen
        .as_mut()
        .and_then(|f| f(&gl.info))
}

/// Resolves an OpenGL function address (`vlc_gl_GetProcAddress`).
pub fn vlc_gl_get_proc_address(gl: &mut VlcGl, symbol: &str) -> Option<usize> {
    gl.ops
        .get_proc_address
        .as_mut()
        .and_then(|f| f(&gl.info, symbol))
}

/// Creates a window and binds a desktop OpenGL context to it (`vlc_gl_surface_Create` in `opengl.c`).
pub fn vlc_gl_surface_create(
    obj: &VlcObject,
    cfg: &VlcWindowCfg,
    wp: Option<&mut Option<Arc<Mutex<VlcWindow>>>>,
    gl_cfg: Option<&VlcGlCfg>,
    gl_registry: &VlcGlRegistry,
    win_registry: &VlcWindowRegistry,
) -> VlcResult<VlcGl> {
    let sys = Arc::new(VlcGlSurface::new(cfg.width, cfg.height));

    let owner = VlcWindowOwner {
        resized: Some(Arc::new(vlc_gl_surface_resize_notify)),
        sys: Some(Arc::clone(&sys)),
    };

    let modlist = obj.var_inherit_string("window");
    let surface = win_registry.new_window(obj, modlist.as_deref(), owner, cfg)?;

    {
        let mut win = surface
            .lock()
            .map_err(|_| VlcError::Generic("window mutex poisoned".into()))?;
        if let Err(err) = win.enable() {
            drop(win);
            drop(surface);
            return Err(err);
        }
    }

    if let Some(out_wp) = wp {
        *out_wp = Some(Arc::clone(&surface));
    }

    let mut dcfg = VoutDisplayCfg {
        window: Some(Arc::clone(&surface)),
        display: VoutDisplayPlacement {
            width: cfg.width,
            height: cfg.height,
            sar: VlcRational::default(),
        },
    };

    if let Ok(mut guard) = sys.lock.lock() {
        if let (Some(w), Some(h)) = (guard.width.take(), guard.height.take()) {
            dcfg.display.width = w;
            dcfg.display.height = h;
        }
    }

    match vlc_gl_create(&dcfg, VLC_OPENGL, None, gl_cfg, gl_registry) {
        Ok(gl) => Ok(gl),
        Err(err) => {
            if let Ok(mut win) = surface.lock() {
                win.disable();
            }
            drop(surface);
            Err(err)
        }
    }
}

/// Checks whether the surface dimensions changed since the previous call and
/// updates the GL context via `vlc_gl_resize` (`vlc_gl_surface_CheckSize` in `opengl.c`).
pub fn vlc_gl_surface_check_size(
    gl: &mut VlcGl,
    width: &mut u32,
    height: &mut u32,
) -> VlcResult<bool> {
    let Some(surface_arc) = gl.info.surface.clone() else {
        return Err(VlcError::InvalidArg("GL context has no window surface".into()));
    };

    let sys = {
        let surface = surface_arc
            .lock()
            .map_err(|_| VlcError::Generic("window mutex poisoned".into()))?;
        surface.owner.sys.clone().ok_or_else(|| {
            VlcError::InvalidArg("window has no vlc_gl_surface state".into())
        })?
    };

    let mut ret = false;
    if let Ok(mut guard) = sys.lock.lock() {
        if let (Some(w), Some(h)) = (guard.width.take(), guard.height.take()) {
            *width = w;
            *height = h;
            vlc_gl_resize(gl, w, h);
            ret = true;
        }
    }
    Ok(ret)
}

/// Destroys a surface-backed OpenGL context and disables its window
/// (`vlc_gl_surface_Destroy` in `opengl.c`).
pub fn vlc_gl_surface_destroy(gl: VlcGl) -> VlcResult<()> {
    let surface_arc = gl.info.surface.clone();
    vlc_gl_delete(gl);

    if let Some(surface) = surface_arc {
        let mut win = surface
            .lock()
            .map_err(|_| VlcError::Generic("window mutex poisoned".into()))?;
        win.disable();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    struct TestGlModule {
        name: &'static str,
        capability: &'static str,
        priority: i32,
        fail_activate: bool,
        missing_swap: bool,
        offscreen_chroma: VlcFourcc,
        resize_log: Arc<Mutex<Vec<(u32, u32)>>>,
        closed: Arc<AtomicBool>,
        last_need_alpha: Arc<AtomicBool>,
    }

    impl TestGlModule {
        fn onscreen(name: &'static str, capability: &'static str, priority: i32) -> Self {
            Self {
                name,
                capability,
                priority,
                fail_activate: false,
                missing_swap: false,
                offscreen_chroma: VLC_CODEC_UNKNOWN,
                resize_log: Arc::new(Mutex::new(Vec::new())),
                closed: Arc::new(AtomicBool::new(false)),
                last_need_alpha: Arc::new(AtomicBool::new(false)),
            }
        }
    }

    impl VlcGlModule for TestGlModule {
        fn name(&self) -> &str {
            self.name
        }

        fn capability(&self) -> &str {
            self.capability
        }

        fn priority(&self) -> i32 {
            self.priority
        }

        fn activate(
            &self,
            gl: &mut VlcGl,
            _width: u32,
            _height: u32,
            cfg: &VlcGlCfg,
        ) -> VlcResult<()> {
            self.last_need_alpha
                .store(cfg.need_alpha, Ordering::SeqCst);

            let objres_flag = Arc::new(AtomicBool::new(false));
            let objres_flag_clone = Arc::clone(&objres_flag);
            gl.objres.add(move || {
                objres_flag_clone.store(true, Ordering::SeqCst);
            });

            if self.fail_activate {
                return Err(VlcError::Generic("activate failed".into()));
            }

            if self.capability.ends_with("offscreen") {
                gl.info.offscreen_chroma_out = self.offscreen_chroma;
                gl.ops.swap_offscreen = Some(Box::new(|info| {
                    let mut frame = VlcFrame::new(vec![1, 2, 3, 4]);
                    frame.flags = info.offscreen_chroma_out.0;
                    Some(frame)
                }));
            } else if !self.missing_swap {
                gl.ops.swap = Some(Box::new(|_| {}));
            }

            let rlog = Arc::clone(&self.resize_log);
            let closed = Arc::clone(&self.closed);
            gl.ops.make_current = Some(Box::new(|_| Ok(())));
            gl.ops.release_current = Some(Box::new(|_| {}));
            gl.ops.resize = Some(Box::new(move |_, w, h| {
                rlog.lock().unwrap().push((w, h));
            }));
            gl.ops.get_proc_address = Some(Box::new(|_, sym| {
                if sym == "glClear" { Some(0x1234) } else { None }
            }));
            gl.ops.close = Some(Box::new(move |_| {
                closed.store(true, Ordering::SeqCst);
            }));

            Ok(())
        }
    }

    struct TestWindowModule {
        name: &'static str,
        sync_resize: Option<(u32, u32)>,
        fail_open: bool,
    }

    impl VlcWindowModule for TestWindowModule {
        fn name(&self) -> &str {
            self.name
        }

        fn open(
            &self,
            _parent: &VlcObject,
            owner: VlcWindowOwner,
            cfg: &VlcWindowCfg,
        ) -> VlcResult<VlcWindow> {
            if self.fail_open {
                return Err(VlcError::Generic("window open failed".into()));
            }
            let win = VlcWindow::new(self.name, owner, *cfg);
            if let Some((rw, rh)) = self.sync_resize {
                win.report_resized(rw, rh, None);
            }
            Ok(win)
        }
    }

    #[test]
    fn onscreen_create_ops_and_delete() {
        let mut reg = VlcGlRegistry::new();
        let mod_gl = TestGlModule::onscreen("test_gl", "opengl", 50);
        let closed = Arc::clone(&mod_gl.closed);
        let need_alpha = Arc::clone(&mod_gl.last_need_alpha);
        reg.register(mod_gl);
        reg.register(TestGlModule::onscreen("test_es2", "opengl es2", 50));

        let win = Arc::new(Mutex::new(VlcWindow::new(
            "dummy",
            VlcWindowOwner::default(),
            VlcWindowCfg::default(),
        )));
        let cfg = VoutDisplayCfg {
            window: Some(win),
            display: VoutDisplayPlacement {
                width: 1280,
                height: 720,
                sar: VlcRational::new(1, 1),
            },
        };

        assert!(vlc_gl_create(&cfg, 99, None, None, &reg).is_err());

        let mut gl = vlc_gl_create(&cfg, VLC_OPENGL, None, None, &reg).unwrap();
        assert_eq!(gl.info.api_type, VlcGlApiType::OpenGl);
        assert_eq!(gl.info.orientation, VideoOrientation::NORMAL);
        assert_eq!(gl.info.module_name.as_deref(), Some("test_gl"));
        assert!(!need_alpha.load(Ordering::SeqCst));
        assert!(vlc_gl_make_current(&mut gl).is_ok());
        assert_eq!(vlc_gl_get_proc_address(&mut gl, "glClear"), Some(0x1234));
        assert_eq!(vlc_gl_get_proc_address(&mut gl, "missing"), None);
        vlc_gl_swap(&mut gl);
        vlc_gl_release_current(&mut gl);
        vlc_gl_delete(gl);
        assert!(closed.load(Ordering::SeqCst));

        let es2_gl = vlc_gl_create(
            &cfg,
            VLC_OPENGL_ES2,
            Some("test_es2"),
            Some(&VlcGlCfg { need_alpha: true }),
            &reg,
        )
        .unwrap();
        assert_eq!(es2_gl.info.api_type, VlcGlApiType::OpenGlEs2);
        vlc_gl_delete(es2_gl);
    }

    #[test]
    fn offscreen_chroma_validation_and_swap() {
        let mut reg = VlcGlRegistry::new();

        let mut bad_offscreen = TestGlModule::onscreen("bad_off", "opengl offscreen", 50);
        bad_offscreen.offscreen_chroma = VLC_CODEC_UNKNOWN;
        reg.register(bad_offscreen);

        let mut good_offscreen = TestGlModule::onscreen("good_off", "opengl es2 offscreen", 50);
        let rgba = VlcFourcc::from_bytes(*b"RGBA");
        good_offscreen.offscreen_chroma = rgba;
        reg.register(good_offscreen);

        let dev = VlcDecoderDevice::new("vaapi");
        let err = vlc_gl_create_offscreen(
            None,
            Some(Arc::clone(&dev)),
            640,
            480,
            VLC_OPENGL,
            None,
            None,
            &reg,
        );
        assert!(err.is_err());

        let mut gl = vlc_gl_create_offscreen(
            None,
            Some(Arc::clone(&dev)),
            640,
            480,
            VLC_OPENGL_ES2,
            None,
            None,
            &reg,
        )
        .unwrap();
        assert_eq!(gl.info.offscreen_chroma_out, rgba);
        assert_eq!(
            gl.info.device.as_ref().map(|d| d.kind.as_str()),
            Some("vaapi")
        );
        let frame = vlc_gl_swap_offscreen(&mut gl).unwrap();
        assert_eq!(frame.flags, rgba.0);
        vlc_gl_delete(gl);
    }

    #[test]
    fn gl_start_clears_objres_on_failure() {
        let mut fail_mod = TestGlModule::onscreen("failing", "opengl", 50);
        fail_mod.fail_activate = true;

        let mut gl = VlcGl::new(VlcGlApiType::OpenGl);
        let res = vlc_gl_start(&fail_mod, &mut gl, 800, 600, &VLC_GL_CFG_DEFAULT);
        assert!(res.is_err());
        assert!(gl.objres.is_empty());
    }

    #[test]
    fn surface_create_resize_check_size_and_destroy() {
        let mut gl_reg = VlcGlRegistry::new();
        let gl_mod = TestGlModule::onscreen("gl_win", "opengl", 50);
        let resize_log = Arc::clone(&gl_mod.resize_log);
        let closed = Arc::clone(&gl_mod.closed);
        gl_reg.register(gl_mod);

        let mut win_reg = VlcWindowRegistry::new();
        win_reg.register(TestWindowModule {
            name: "test_win",
            sync_resize: Some((1024, 768)),
            fail_open: false,
        });

        let mut obj = VlcObject::new("vout");
        obj.set_var("window", VlcValue::String("test_win".into()));

        let win_cfg = VlcWindowCfg {
            is_fullscreen: false,
            is_decorated: true,
            width: 800,
            height: 600,
        };
        let mut wp = None;
        let mut gl = vlc_gl_surface_create(
            &obj,
            &win_cfg,
            Some(&mut wp),
            None,
            &gl_reg,
            &win_reg,
        )
        .unwrap();

        let surface_arc = wp.expect("wp should receive window handle");
        let mut w = 0;
        let mut h = 0;
        // Initial synchronous resize (1024x768) was consumed during vlc_gl_surface_create.
        assert!(!vlc_gl_surface_check_size(&mut gl, &mut w, &mut h).unwrap());

        let ack_w = Arc::new(AtomicU32::new(0));
        let ack_h = Arc::new(AtomicU32::new(0));
        let ack_w_c = Arc::clone(&ack_w);
        let ack_h_c = Arc::clone(&ack_h);
        {
            let win = surface_arc.lock().unwrap();
            assert!(win.enabled);
            let ack_cb: VlcWindowAckFn<'_> = &move |_w, nw, nh| {
                ack_w_c.store(nw, Ordering::SeqCst);
                ack_h_c.store(nh, Ordering::SeqCst);
            };
            win.report_resized(1920, 1080, Some(ack_cb));
        }
        assert_eq!(ack_w.load(Ordering::SeqCst), 1920);
        assert_eq!(ack_h.load(Ordering::SeqCst), 1080);

        assert!(vlc_gl_surface_check_size(&mut gl, &mut w, &mut h).unwrap());
        assert_eq!((w, h), (1920, 1080));
        assert_eq!(*resize_log.lock().unwrap(), vec![(1920, 1080)]);
        // Subsequent check without new resize returns false.
        assert!(!vlc_gl_surface_check_size(&mut gl, &mut w, &mut h).unwrap());

        vlc_gl_surface_destroy(gl).unwrap();
        assert!(closed.load(Ordering::SeqCst));
        assert!(!surface_arc.lock().unwrap().enabled);
    }

    #[test]
    fn module_priority_and_none_filter() {
        let mut reg = VlcGlRegistry::new();
        reg.register(TestGlModule::onscreen("low_prio", "opengl", 10));
        reg.register(TestGlModule::onscreen("high_prio", "opengl", 90));

        let win = Arc::new(Mutex::new(VlcWindow::new(
            "dummy",
            VlcWindowOwner::default(),
            VlcWindowCfg::default(),
        )));
        let cfg = VoutDisplayCfg {
            window: Some(win),
            display: VoutDisplayPlacement {
                width: 320,
                height: 240,
                sar: VlcRational::new(1, 1),
            },
        };

        let gl_auto = vlc_gl_create(&cfg, VLC_OPENGL, None, None, &reg).unwrap();
        assert_eq!(gl_auto.info.module_name.as_deref(), Some("high_prio"));
        vlc_gl_delete(gl_auto);

        let gl_named = vlc_gl_create(&cfg, VLC_OPENGL, Some("low_prio"), None, &reg).unwrap();
        assert_eq!(gl_named.info.module_name.as_deref(), Some("low_prio"));
        vlc_gl_delete(gl_named);

        assert!(vlc_gl_create(&cfg, VLC_OPENGL, Some("none"), None, &reg).is_err());
    }
}
