//! Pure-Rust port of `videolan/vlc` `modules/video_output/vgl.c`
//! ("virtual LibVLC OpenGL extension").
//!
//! Copyright (c) 2018 VLC authors and VideoLAN
//! Authors: Pierre Lamot <pierre@videolabs.io>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).

use std::any::Any;
use std::fmt;

use crate::prelude::*;

/// OpenGL RGBA pixel format constant (`GL_RGBA = 0x1908`).
pub const GL_RGBA: u32 = 0x1908;

/// Module descriptor metadata matching `vlc_module_begin()` in `vgl.c`.
pub const VGL_MODULE_SHORTNAME: &str = "GL texture";
pub const VGL_MODULE_DESCRIPTION: &str = "GL texture output";
pub const VGL_MODULE_SHORTCUT: &str = "vglmem";
pub const VGL_MODULE_CAPABILITY_OPENGL: &str = "opengl";
pub const VGL_MODULE_CAPABILITY_OPENGL_ES2: &str = "opengl es2";
pub const VGL_MODULE_SCORE: i32 = 0;

/// VLC object variable names inherited by `vgl.c`.
pub const VGL_VAR_CB_TYPE: &str = "vout-cb-type";
pub const VGL_VAR_CB_OPAQUE: &str = "vout-cb-opaque";
pub const VGL_VAR_CB_SETUP: &str = "vout-cb-setup";
pub const VGL_VAR_CB_CLEANUP: &str = "vout-cb-cleanup";
pub const VGL_VAR_CB_UPDATE_OUTPUT: &str = "vout-cb-update-output";
pub const VGL_VAR_CB_SWAP: &str = "vout-cb-swap";
pub const VGL_VAR_CB_MAKE_CURRENT: &str = "vout-cb-make-current";
pub const VGL_VAR_CB_GET_PROC_ADDRESS: &str = "vout-cb-get-proc-address";

/// LibVLC video output engine selection (`libvlc_video_engine_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibvlcVideoEngine {
    Disable,
    OpenGl,
    Gles2,
    Other(i64),
}

impl LibvlcVideoEngine {
    /// Convert from integer value inherited via `"vout-cb-type"`.
    pub const fn from_i64(value: i64) -> Self {
        match value {
            0 => Self::Disable,
            1 => Self::OpenGl,
            2 => Self::Gles2,
            other => Self::Other(other),
        }
    }

    /// Convert to integer representation.
    pub const fn to_i64(self) -> i64 {
        match self {
            Self::Disable => 0,
            Self::OpenGl => 1,
            Self::Gles2 => 2,
            Self::Other(v) => v,
        }
    }
}

/// VLC OpenGL API type (`vlc_gl_api_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcGlApiType {
    OpenGl,
    OpenGlEs2,
}

/// OpenGL context configuration (`struct vlc_gl_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlCfg {
    pub need_alpha: bool,
}

/// Video orientation (`video_orientation_t` / `libvlc_video_orient_t`).
///
/// Upstream `vgl.c` relies on `video_orientation_t` matching `libvlc_video_orient_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

/// LibVLC video color space (`libvlc_video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcVideoColorspace {
    Bt601,
    #[default]
    Bt709,
    Bt2020,
}

/// LibVLC video color primaries (`libvlc_video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcVideoPrimaries {
    Bt601_525,
    Bt601_625,
    #[default]
    Bt709,
    Bt2020,
    DciP3,
    Srgb,
}

/// LibVLC video transfer function (`libvlc_video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibvlcVideoTransferFunc {
    Linear,
    #[default]
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    Pq,
    Hlg,
}

/// Device setup input configuration (`libvlc_video_setup_device_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LibvlcVideoSetupDeviceCfg {
    pub hardware_decoding: bool,
}

/// Device setup output information (`libvlc_video_setup_device_info_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct LibvlcVideoSetupDeviceInfo {
    pub d3d11_device_context: Option<usize>,
    pub d3d9_adapter: Option<i32>,
}

/// Render surface configuration passed to `resizeCb` (`libvlc_video_render_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LibvlcVideoRenderCfg {
    pub width: u32,
    pub height: u32,
    pub bitdepth: u32,
    pub full_range: bool,
    pub colorspace: LibvlcVideoColorspace,
    pub primaries: LibvlcVideoPrimaries,
    pub transfer: LibvlcVideoTransferFunc,
    pub device: Option<usize>,
}

/// Output format configuration returned by `resizeCb` (`libvlc_video_output_cfg_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct LibvlcVideoOutputCfg {
    pub opengl_format: u32,
    pub full_range: bool,
    pub colorspace: LibvlcVideoColorspace,
    pub primaries: LibvlcVideoPrimaries,
    pub transfer: LibvlcVideoTransferFunc,
    pub orientation: VideoOrientation,
}

impl Default for LibvlcVideoOutputCfg {
    fn default() -> Self {
        Self {
            opengl_format: GL_RGBA,
            full_range: true,
            colorspace: LibvlcVideoColorspace::Bt709,
            primaries: LibvlcVideoPrimaries::Bt709,
            transfer: LibvlcVideoTransferFunc::Srgb,
            orientation: VideoOrientation::TopLeft,
        }
    }
}

/// Safe representation of the `void *opaque` user context pointer.
pub type OpaqueState = Option<Box<dyn Any + Send>>;

pub type SetupCb = Box<
    dyn FnMut(&mut OpaqueState, &LibvlcVideoSetupDeviceCfg, &mut LibvlcVideoSetupDeviceInfo) -> bool
        + Send,
>;
pub type CleanupCb = Box<dyn FnMut(&mut OpaqueState) + Send>;
pub type ResizeCb =
    Box<dyn FnMut(&mut OpaqueState, &LibvlcVideoRenderCfg, &mut LibvlcVideoOutputCfg) -> bool + Send>;
pub type SwapCb = Box<dyn FnMut(&mut OpaqueState) + Send>;
pub type MakeCurrentCb = Box<dyn FnMut(&mut OpaqueState, bool) -> bool + Send>;
pub type GetProcAddressCb = Box<dyn FnMut(&mut OpaqueState, &str) -> Option<usize> + Send>;

/// Inherited callback & variable configuration equivalent to `var_Inherit*` in `Open()`.
pub struct VglCallbackConfig {
    pub engine_type: LibvlcVideoEngine,
    pub opaque: OpaqueState,
    pub setup_cb: Option<SetupCb>,
    pub cleanup_cb: Option<CleanupCb>,
    pub resize_cb: Option<ResizeCb>,
    pub swap_cb: Option<SwapCb>,
    pub make_current_cb: Option<MakeCurrentCb>,
    pub get_proc_address_cb: Option<GetProcAddressCb>,
}

impl Default for VglCallbackConfig {
    fn default() -> Self {
        Self {
            engine_type: LibvlcVideoEngine::OpenGl,
            opaque: None,
            setup_cb: None,
            cleanup_cb: None,
            resize_cb: None,
            swap_cb: None,
            make_current_cb: None,
            get_proc_address_cb: None,
        }
    }
}

impl fmt::Debug for VglCallbackConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VglCallbackConfig")
            .field("engine_type", &self.engine_type)
            .field("has_opaque", &self.opaque.is_some())
            .field("has_setup_cb", &self.setup_cb.is_some())
            .field("has_cleanup_cb", &self.cleanup_cb.is_some())
            .field("has_resize_cb", &self.resize_cb.is_some())
            .field("has_swap_cb", &self.swap_cb.is_some())
            .field("has_make_current_cb", &self.make_current_cb.is_some())
            .field("has_get_proc_address_cb", &self.get_proc_address_cb.is_some())
            .finish()
    }
}

/// Private display system state (`vout_display_sys_t`).
pub struct VoutDisplaySys {
    cleanup_cb: Option<CleanupCb>,
    setup_cb: Option<SetupCb>,
    resize_cb: ResizeCb,
    swap_cb: SwapCb,
    make_current_cb: MakeCurrentCb,
    get_proc_address_cb: GetProcAddressCb,
    opaque: OpaqueState,
    width: u32,
    height: u32,
}

impl VoutDisplaySys {
    /// Current negotiated surface width.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Current negotiated surface height.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Immutable reference to the user opaque context.
    pub fn opaque(&self) -> &OpaqueState {
        &self.opaque
    }

    /// Mutable reference to the user opaque context.
    pub fn opaque_mut(&mut self) -> &mut OpaqueState {
        &mut self.opaque
    }

    /// Whether an optional setup callback was provided.
    pub fn has_setup_cb(&self) -> bool {
        self.setup_cb.is_some()
    }

    /// Whether an optional cleanup callback was provided.
    pub fn has_cleanup_cb(&self) -> bool {
        self.cleanup_cb.is_some()
    }
}

impl fmt::Debug for VoutDisplaySys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VoutDisplaySys")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("has_opaque", &self.opaque.is_some())
            .field("has_setup_cb", &self.setup_cb.is_some())
            .field("has_cleanup_cb", &self.cleanup_cb.is_some())
            .finish()
    }
}

/// OpenGL operations table (`struct vlc_gl_operations`).
#[derive(Copy, Clone)]
pub struct VlcGlOperations {
    pub make_current: fn(&mut VlcGl) -> VlcResult<()>,
    pub release_current: fn(&mut VlcGl),
    pub resize: fn(&mut VlcGl, u32, u32),
    pub swap: fn(&mut VlcGl),
    pub get_proc_address: fn(&mut VlcGl, &str) -> Option<usize>,
    pub close: fn(&mut VlcGl),
}

impl fmt::Debug for VlcGlOperations {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcGlOperations").finish_non_exhaustive()
    }
}

/// Static operations table mirroring `gl_ops` in `vgl.c`.
pub const VGL_GL_OPS: VlcGlOperations = VlcGlOperations {
    make_current,
    release_current,
    resize,
    swap: vgl_swap_buffers,
    get_proc_address: our_get_proc_address,
    close,
};

/// Virtual OpenGL context (`vlc_gl_t`) hosting the `vgl` module instance.
#[derive(Debug)]
pub struct VlcGl {
    pub api_type: VlcGlApiType,
    pub orientation: VideoOrientation,
    pub sys: Option<VoutDisplaySys>,
    pub ops: Option<VlcGlOperations>,
    pub logs: Vec<String>,
}

impl VlcGl {
    /// Create a new uninitialized `VlcGl` handle for the given OpenGL API type.
    pub fn new(api_type: VlcGlApiType) -> Self {
        Self {
            api_type,
            orientation: VideoOrientation::TopLeft,
            sys: None,
            ops: None,
            logs: Vec::new(),
        }
    }

    fn log_err(&mut self, msg: impl Into<String>) {
        self.logs.push(msg.into());
    }
}

/// `OurGetProcAddress(vlc_gl_t *gl, const char *name)`
pub fn our_get_proc_address(gl: &mut VlcGl, name: &str) -> Option<usize> {
    let sys = gl.sys.as_mut()?;
    (sys.get_proc_address_cb)(&mut sys.opaque, name)
}

/// `MakeCurrent(vlc_gl_t *gl)`
pub fn make_current(gl: &mut VlcGl) -> VlcResult<()> {
    let sys = gl.sys.as_mut().ok_or(VlcError::NoObj)?;
    let success = (sys.make_current_cb)(&mut sys.opaque, true);
    if success {
        Ok(())
    } else {
        Err(VlcError::Generic("makeCurrent callback failed".into()))
    }
}

/// `ReleaseCurrent(vlc_gl_t *gl)`
pub fn release_current(gl: &mut VlcGl) {
    if let Some(sys) = gl.sys.as_mut() {
        let _ = (sys.make_current_cb)(&mut sys.opaque, false);
    }
}

/// `VglSwapBuffers(vlc_gl_t *gl)`
pub fn vgl_swap_buffers(gl: &mut VlcGl) {
    let _ = make_current(gl);
    if let Some(sys) = gl.sys.as_mut() {
        (sys.swap_cb)(&mut sys.opaque);
    }
    release_current(gl);
}

/// `ResizeInternal(vlc_gl_t *gl, unsigned w, unsigned h)`
pub fn resize_internal(gl: &mut VlcGl, w: u32, h: u32) -> VlcResult<()> {
    {
        let sys = gl.sys.as_ref().ok_or(VlcError::NoObj)?;
        if sys.width == w && sys.height == h {
            return Ok(());
        }
    }

    let _ = make_current(gl);

    let output_cfg = LibvlcVideoRenderCfg {
        width: w,
        height: h,
        bitdepth: 8,
        full_range: true,
        colorspace: LibvlcVideoColorspace::Bt709,
        primaries: LibvlcVideoPrimaries::Bt709,
        transfer: LibvlcVideoTransferFunc::Srgb,
        device: None,
    };

    let mut render_cfg = LibvlcVideoOutputCfg {
        opengl_format: GL_RGBA,
        full_range: true,
        colorspace: LibvlcVideoColorspace::Bt709,
        primaries: LibvlcVideoPrimaries::Bt709,
        transfer: LibvlcVideoTransferFunc::Srgb,
        orientation: VideoOrientation::TopLeft,
    };

    let ret = {
        let sys = gl.sys.as_mut().ok_or(VlcError::NoObj)?;
        (sys.resize_cb)(&mut sys.opaque, &output_cfg, &mut render_cfg)
    };

    release_current(gl);

    if !ret {
        return Err(VlcError::Generic("resize callback failed".into()));
    }

    assert_eq!(render_cfg.opengl_format, GL_RGBA);
    assert!(render_cfg.full_range);
    assert_eq!(render_cfg.colorspace, LibvlcVideoColorspace::Bt709);
    assert_eq!(render_cfg.primaries, LibvlcVideoPrimaries::Bt709);
    assert_eq!(render_cfg.transfer, LibvlcVideoTransferFunc::Srgb);

    /* video_orientation_t enum is matching libvlc_video_orient_t. */
    gl.orientation = render_cfg.orientation;

    if let Some(sys) = gl.sys.as_mut() {
        sys.width = w;
        sys.height = h;
    }

    Ok(())
}

/// `Resize(vlc_gl_t *gl, unsigned w, unsigned h)`
pub fn resize(gl: &mut VlcGl, w: u32, h: u32) {
    let _ = resize_internal(gl, w, h);
}

/// `Close(vlc_gl_t *gl)`
pub fn close(gl: &mut VlcGl) {
    if let Some(mut sys) = gl.sys.take() {
        if let Some(mut cleanup_cb) = sys.cleanup_cb.take() {
            cleanup_cb(&mut sys.opaque);
        }
    }
    gl.ops = None;
}

fn require_callback<T>(
    gl: &mut VlcGl,
    cb: Option<T>,
    varname: &str,
) -> VlcResult<T> {
    match cb {
        Some(v) => Ok(v),
        None => {
            let msg = format!("{varname} address is missing");
            gl.log_err(msg.clone());
            Err(VlcError::Generic(msg))
        }
    }
}

/// `Open(vlc_gl_t *gl, unsigned width, unsigned height, const struct vlc_gl_cfg *gl_cfg)`
pub fn open(
    gl: &mut VlcGl,
    width: u32,
    height: u32,
    gl_cfg: &VlcGlCfg,
    config: VglCallbackConfig,
) -> VlcResult<()> {
    match config.engine_type {
        LibvlcVideoEngine::OpenGl => {
            if gl.api_type != VlcGlApiType::OpenGl {
                return Err(VlcError::Unsupported(
                    "OpenGL engine requires VLC_OPENGL".into(),
                ));
            }
        }
        LibvlcVideoEngine::Gles2 => {
            if gl.api_type != VlcGlApiType::OpenGlEs2 {
                return Err(VlcError::Unsupported(
                    "GLES2 engine requires VLC_OPENGL_ES2".into(),
                ));
            }
        }
        _ => {
            return Err(VlcError::Unsupported(
                "unsupported vout-cb-type engine".into(),
            ));
        }
    }

    if gl_cfg.need_alpha {
        gl.log_err("Cannot support alpha yet");
        return Err(VlcError::Unsupported("Cannot support alpha yet".into()));
    }

    let resize_cb = require_callback(gl, config.resize_cb, VGL_VAR_CB_UPDATE_OUTPUT)?;
    let swap_cb = require_callback(gl, config.swap_cb, VGL_VAR_CB_SWAP)?;
    let make_current_cb = require_callback(gl, config.make_current_cb, VGL_VAR_CB_MAKE_CURRENT)?;
    let get_proc_address_cb =
        require_callback(gl, config.get_proc_address_cb, VGL_VAR_CB_GET_PROC_ADDRESS)?;

    let mut sys = VoutDisplaySys {
        cleanup_cb: config.cleanup_cb,
        setup_cb: config.setup_cb,
        resize_cb,
        swap_cb,
        make_current_cb,
        get_proc_address_cb,
        opaque: config.opaque,
        width: 0,
        height: 0,
    };

    if let Some(setup_cb) = sys.setup_cb.as_mut() {
        let setup_cfg = LibvlcVideoSetupDeviceCfg {
            hardware_decoding: false,
        };
        let mut configured_cfg = LibvlcVideoSetupDeviceInfo::default();
        if !setup_cb(&mut sys.opaque, &setup_cfg, &mut configured_cfg) {
            gl.log_err("user setup failed");
            return Err(VlcError::Generic("user setup failed".into()));
        }
    }

    gl.sys = Some(sys);

    if let Err(err) = resize_internal(gl, width, height) {
        if let Some(mut sys) = gl.sys.take() {
            if let Some(mut cleanup_cb) = sys.cleanup_cb.take() {
                cleanup_cb(&mut sys.opaque);
            }
        }
        return Err(err);
    }

    gl.ops = Some(VGL_GL_OPS);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Default)]
    struct TestState {
        setup_calls: usize,
        cleanup_calls: usize,
        resize_calls: Vec<(u32, u32)>,
        swap_calls: usize,
        current_transitions: Vec<bool>,
        last_proc_query: Option<String>,
        fail_setup: bool,
        fail_resize: bool,
        fail_make_current: bool,
        next_orientation: VideoOrientation,
    }

    fn make_config(state: Arc<Mutex<TestState>>, engine: LibvlcVideoEngine) -> VglCallbackConfig {
        let s_setup = Arc::clone(&state);
        let s_clean = Arc::clone(&state);
        let s_resize = Arc::clone(&state);
        let s_swap = Arc::clone(&state);
        let s_mc = Arc::clone(&state);
        let s_gpa = Arc::clone(&state);

        VglCallbackConfig {
            engine_type: engine,
            opaque: Some(Box::new(state)),
            setup_cb: Some(Box::new(move |opaque, cfg, _out| {
                assert!(!cfg.hardware_decoding);
                assert!(opaque.is_some());
                let mut guard = s_setup.lock().unwrap();
                guard.setup_calls += 1;
                !guard.fail_setup
            })),
            cleanup_cb: Some(Box::new(move |_opaque| {
                s_clean.lock().unwrap().cleanup_calls += 1;
            })),
            resize_cb: Some(Box::new(move |_opaque, cfg, out| {
                let mut guard = s_resize.lock().unwrap();
                guard.resize_calls.push((cfg.width, cfg.height));
                assert_eq!(cfg.bitdepth, 8);
                assert!(cfg.full_range);
                assert_eq!(cfg.colorspace, LibvlcVideoColorspace::Bt709);
                assert_eq!(cfg.primaries, LibvlcVideoPrimaries::Bt709);
                assert_eq!(cfg.transfer, LibvlcVideoTransferFunc::Srgb);
                assert_eq!(cfg.device, None);
                out.orientation = guard.next_orientation;
                !guard.fail_resize
            })),
            swap_cb: Some(Box::new(move |_opaque| {
                s_swap.lock().unwrap().swap_calls += 1;
            })),
            make_current_cb: Some(Box::new(move |_opaque, enter| {
                let mut guard = s_mc.lock().unwrap();
                guard.current_transitions.push(enter);
                !(enter && guard.fail_make_current)
            })),
            get_proc_address_cb: Some(Box::new(move |_opaque, name| {
                let mut guard = s_gpa.lock().unwrap();
                guard.last_proc_query = Some(name.to_string());
                if name == "glClear" {
                    Some(0xDEAD_BEEF)
                } else {
                    None
                }
            })),
        }
    }

    #[test]
    fn open_resize_swap_proc_and_close_lifecycle() {
        let state = Arc::new(Mutex::new(TestState {
            next_orientation: VideoOrientation::BottomLeft,
            ..Default::default()
        }));
        let cfg = make_config(Arc::clone(&state), LibvlcVideoEngine::OpenGl);
        let mut gl = VlcGl::new(VlcGlApiType::OpenGl);

        open(&mut gl, 1280, 720, &VlcGlCfg { need_alpha: false }, cfg).unwrap();

        assert!(gl.ops.is_some());
        assert_eq!(gl.orientation, VideoOrientation::BottomLeft);
        assert_eq!(gl.sys.as_ref().unwrap().width(), 1280);
        assert_eq!(gl.sys.as_ref().unwrap().height(), 720);

        // Resizing to the same dimensions is a no-op.
        (gl.ops.unwrap().resize)(&mut gl, 1280, 720);
        // Resizing to new dimensions invokes resize_cb again.
        (gl.ops.unwrap().resize)(&mut gl, 1920, 1080);
        assert_eq!(gl.sys.as_ref().unwrap().width(), 1920);
        assert_eq!(gl.sys.as_ref().unwrap().height(), 1080);

        // Swap and GetProcAddress through ops table.
        (gl.ops.unwrap().swap)(&mut gl);
        assert_eq!((gl.ops.unwrap().get_proc_address)(&mut gl, "glClear"), Some(0xDEAD_BEEF));
        assert_eq!((gl.ops.unwrap().get_proc_address)(&mut gl, "missing"), None);

        (gl.ops.unwrap().close)(&mut gl);
        assert!(gl.sys.is_none());
        assert!(gl.ops.is_none());

        let guard = state.lock().unwrap();
        assert_eq!(guard.setup_calls, 1);
        assert_eq!(guard.cleanup_calls, 1);
        assert_eq!(guard.resize_calls, vec![(1280, 720), (1920, 1080)]);
        assert_eq!(guard.swap_calls, 1);
        assert_eq!(
            guard.current_transitions,
            vec![true, false, true, false, true, false]
        );
        assert_eq!(guard.last_proc_query.as_deref(), Some("missing"));
    }

    #[test]
    fn open_rejects_mismatched_engine_and_alpha() {
        let state = Arc::new(Mutex::new(TestState::default()));

        let mut gl = VlcGl::new(VlcGlApiType::OpenGl);
        let cfg_gles2 = make_config(Arc::clone(&state), LibvlcVideoEngine::Gles2);
        let err = open(&mut gl, 640, 480, &VlcGlCfg::default(), cfg_gles2).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        let mut gl_es2 = VlcGl::new(VlcGlApiType::OpenGlEs2);
        let cfg_gl = make_config(Arc::clone(&state), LibvlcVideoEngine::OpenGl);
        let err = open(&mut gl_es2, 640, 480, &VlcGlCfg::default(), cfg_gl).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        let mut gl_alpha = VlcGl::new(VlcGlApiType::OpenGl);
        let cfg_ok = make_config(Arc::clone(&state), LibvlcVideoEngine::OpenGl);
        let err = open(&mut gl_alpha, 640, 480, &VlcGlCfg { need_alpha: true }, cfg_ok).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
        assert_eq!(gl_alpha.logs.last().map(String::as_str), Some("Cannot support alpha yet"));
    }

    #[test]
    fn open_requires_mandatory_callbacks() {
        let state = Arc::new(Mutex::new(TestState::default()));
        let mut cfg = make_config(Arc::clone(&state), LibvlcVideoEngine::OpenGl);
        cfg.swap_cb = None;

        let mut gl = VlcGl::new(VlcGlApiType::OpenGl);
        let err = open(&mut gl, 640, 480, &VlcGlCfg::default(), cfg).unwrap_err();
        assert_eq!(
            err,
            VlcError::Generic("vout-cb-swap address is missing".into())
        );
        assert_eq!(
            gl.logs.last().map(String::as_str),
            Some("vout-cb-swap address is missing")
        );
    }

    #[test]
    fn open_calls_cleanup_when_initial_resize_fails() {
        let state = Arc::new(Mutex::new(TestState {
            fail_resize: true,
            ..Default::default()
        }));
        let cfg = make_config(Arc::clone(&state), LibvlcVideoEngine::Gles2);

        let mut gl = VlcGl::new(VlcGlApiType::OpenGlEs2);
        let err = open(&mut gl, 800, 600, &VlcGlCfg::default(), cfg).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(gl.sys.is_none());
        assert!(gl.ops.is_none());

        let guard = state.lock().unwrap();
        assert_eq!(guard.setup_calls, 1);
        assert_eq!(guard.cleanup_calls, 1);
    }

    #[test]
    fn make_current_failure_returns_generic_error() {
        let state = Arc::new(Mutex::new(TestState {
            fail_make_current: true,
            ..Default::default()
        }));
        let cfg = make_config(Arc::clone(&state), LibvlcVideoEngine::OpenGl);

        let mut gl = VlcGl::new(VlcGlApiType::OpenGl);
        // Zero-dimension open skips resize_cb so open succeeds without calling make_current.
        open(&mut gl, 0, 0, &VlcGlCfg::default(), cfg).unwrap();

        let err = make_current(&mut gl).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        close(&mut gl);
    }
}
