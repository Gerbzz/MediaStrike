//! Pure-Rust port of `videolan/vlc` `modules/video_output/libplacebo/instance_opengl.c`.
//!
//! OpenGL / OpenGL ES2 specific `libplacebo` GPU instance wrapper.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/video_output/libplacebo/instance_opengl.c`
//! - Copyright © 2021 Niklas Haas
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// Module UI string for OpenGL extension selection (`GL_TEXT`).
pub const GL_TEXT: &str = "OpenGL extension";
/// Module UI string for OpenGL ES 2 extension selection (`GLES2_TEXT`).
pub const GLES2_TEXT: &str = "OpenGL ES 2 extension";
/// Module UI description for OpenGL provider selection (`PROVIDER_LONGTEXT`).
pub const PROVIDER_LONGTEXT: &str =
    "Extension through which to use the Open Graphics Library (OpenGL).";

/// Option label for software rasterizer fallback (`ALLOWSW_TEXT`).
pub const ALLOWSW_TEXT: &str = "Allow software rasterizers";
/// Option long description for software rasterizer fallback (`ALLOWSW_LONGTEXT`).
pub const ALLOWSW_LONGTEXT: &str = "If enabled, allow the use of OpenGL contexts detected as software rasterizers (e.g. llvmpipe, swrast).";

/// Option label for swapchain depth limit (`SWAP_DEPTH_TEXT`).
pub const SWAP_DEPTH_TEXT: &str = "Maximum frame latency";
/// Option long description for swapchain depth limit (`SWAP_DEPTH_LONGTEXT`).
pub const SWAP_DEPTH_LONGTEXT: &str = "Attempt limiting the maximum frame latency. The true frame latency may be lower than this setting, depending on OpenGL driver internals and the VLC clock settings.";

/// VLC module capability string.
pub const CAPABILITY: &str = "libplacebo gpu";
/// VLC module capability priority score.
pub const CAPABILITY_PRIORITY: i32 = 40;

/// Option name for OpenGL module selection when targeting desktop OpenGL.
pub const OPT_PL_GL: &str = "pl-gl";
/// Option name for OpenGL ES2 module selection when targeting OpenGL ES2.
pub const OPT_PL_GLES2: &str = "pl-gles2";
/// Option name enabling software rasterizers (`"gl-allow-sw"`).
pub const OPT_GL_ALLOW_SW: &str = "gl-allow-sw";
/// Option name controlling maximum swapchain depth (`"gl-swap-depth"`).
pub const OPT_GL_SWAP_DEPTH: &str = "gl-swap-depth";

/// Minimum allowed value for `"gl-swap-depth"`.
pub const SWAP_DEPTH_MIN: i64 = 0;
/// Maximum allowed value for `"gl-swap-depth"`.
pub const SWAP_DEPTH_MAX: i64 = 4;
/// Default value for `"gl-swap-depth"`.
pub const SWAP_DEPTH_DEFAULT: i64 = 0;

/// OpenGL API flavor selected at build/configuration time (`VLC_OPENGL` vs `VLC_OPENGL_ES2`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OpenGlApi {
    #[default]
    OpenGl,
    OpenGlEs2,
}

impl OpenGlApi {
    /// Returns the VLC module option name (`MODULE_VARNAME`).
    pub const fn module_varname(self) -> &'static str {
        match self {
            Self::OpenGl => OPT_PL_GL,
            Self::OpenGlEs2 => OPT_PL_GLES2,
        }
    }

    /// Returns the VLC OpenGL module capability filter (`"opengl"` or `"opengl es2"`).
    pub const fn gl_capability(self) -> &'static str {
        match self {
            Self::OpenGl => "opengl",
            Self::OpenGlEs2 => "opengl es2",
        }
    }

    /// Returns the module shortname.
    pub const fn shortname(self) -> &'static str {
        match self {
            Self::OpenGl => "libplacebo OpenGL",
            Self::OpenGlEs2 => "libplacebo OpenGL ES2",
        }
    }

    /// Returns the module description.
    pub const fn description(self) -> &'static str {
        match self {
            Self::OpenGl => "OpenGL based GPU instance",
            Self::OpenGlEs2 => "OpenGL ES2 based GPU instance",
        }
    }

    /// Returns the module shortcuts registered in `vlc_module_begin()`.
    pub const fn shortcuts(self) -> [&'static str; 2] {
        match self {
            Self::OpenGl => ["pl_opengl", "pl_gl"],
            Self::OpenGlEs2 => ["pl_opengles2", "pl_gles2"],
        }
    }

    /// Returns the provider option short text (`GL_TEXT` or `GLES2_TEXT`).
    pub const fn provider_text(self) -> &'static str {
        match self {
            Self::OpenGl => GL_TEXT,
            Self::OpenGlEs2 => GLES2_TEXT,
        }
    }

    /// Returns the complete module descriptor equivalent to `vlc_module_begin() ... vlc_module_end()`.
    pub const fn module_descriptor(self) -> GlModuleDescriptor {
        GlModuleDescriptor {
            api: self,
            capability: CAPABILITY,
            priority: CAPABILITY_PRIORITY,
            shortname: self.shortname(),
            description: self.description(),
            shortcuts: self.shortcuts(),
            provider_varname: self.module_varname(),
            provider_capability: self.gl_capability(),
            provider_default: "any",
            provider_text: self.provider_text(),
            provider_longtext: PROVIDER_LONGTEXT,
            allow_sw_default: false,
            swap_depth_default: SWAP_DEPTH_DEFAULT,
            swap_depth_min: SWAP_DEPTH_MIN,
            swap_depth_max: SWAP_DEPTH_MAX,
        }
    }
}

/// Static descriptor capturing the VLC plugin metadata for this module.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct GlModuleDescriptor {
    pub api: OpenGlApi,
    pub capability: &'static str,
    pub priority: i32,
    pub shortname: &'static str,
    pub description: &'static str,
    pub shortcuts: [&'static str; 2],
    pub provider_varname: &'static str,
    pub provider_capability: &'static str,
    pub provider_default: &'static str,
    pub provider_text: &'static str,
    pub provider_longtext: &'static str,
    pub allow_sw_default: bool,
    pub swap_depth_default: i64,
    pub swap_depth_min: i64,
    pub swap_depth_max: i64,
}

/// Display configuration passed to `InitInstance` (`vout_display_cfg_t` subset).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoutDisplayCfg {
    pub width: u32,
    pub height: u32,
    pub is_display_filled: bool,
}

impl Default for VoutDisplayCfg {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            is_display_filled: true,
        }
    }
}

impl VoutDisplayCfg {
    /// Creates a display configuration with the specified pixel dimensions.
    pub const fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            is_display_filled: true,
        }
    }
}

/// Configuration variable store mirroring `var_Inherit*` lookups on `vlc_placebo_t`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlaceboConfigVars {
    vars: HashMap<String, VlcValue>,
}

impl PlaceboConfigVars {
    /// Creates an empty configuration variable table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or updates a typed variable.
    pub fn set(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Mirrors `var_InheritString`.
    pub fn inherit_string(&self, name: &str) -> Option<String> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.clone()),
            _ => None,
        }
    }

    /// Mirrors `var_InheritBool`.
    pub fn inherit_bool(&self, name: &str) -> Option<bool> {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => Some(*b),
            _ => None,
        }
    }

    /// Mirrors `var_InheritInteger`.
    pub fn inherit_integer(&self, name: &str) -> Option<i64> {
        match self.vars.get(name) {
            Some(VlcValue::Int(i)) => Some(*i),
            _ => None,
        }
    }
}

/// Clamps `"gl-swap-depth"` to the VLC declared range `[0, 4]`.
pub const fn clamp_swap_depth(depth: i64) -> u32 {
    if depth < SWAP_DEPTH_MIN {
        SWAP_DEPTH_MIN as u32
    } else if depth > SWAP_DEPTH_MAX {
        SWAP_DEPTH_MAX as u32
    } else {
        depth as u32
    }
}

/// Parameters passed to `pl_opengl_create` (`struct pl_opengl_params`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlOpenGlParams {
    pub allow_software: bool,
    pub debug: bool,
    pub has_proc_resolver: bool,
}

/// Parameters passed to `pl_opengl_create_swapchain` (`struct pl_opengl_swapchain_params`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlOpenGlSwapchainParams {
    pub max_swapchain_depth: u32,
}

/// Abstraction over a VLC OpenGL context (`vlc_gl_t`).
pub trait VlcGlContext {
    /// Makes the OpenGL context current on the calling thread (`vlc_gl_MakeCurrent`).
    fn make_current(&mut self) -> VlcResult<()>;
    /// Releases the OpenGL context from the calling thread (`vlc_gl_ReleaseCurrent`).
    fn release_current(&mut self);
    /// Resizes the OpenGL surface (`vlc_gl_Resize`).
    fn resize(&mut self, width: u32, height: u32);
    /// Swaps the OpenGL front and back buffers (`vlc_gl_Swap`).
    fn swap(&mut self);
    /// Resolves an OpenGL function symbol by name (`gl->ops->get_proc_address`).
    fn get_proc_address(&self, procname: &str) -> Option<usize>;
}

/// Wrapper equivalent to `get_proc_addr_wrapper` (`PL_API_VER >= 215`).
pub fn get_proc_addr_wrapper(gl: &dyn VlcGlContext, procname: &str) -> Option<usize> {
    gl.get_proc_address(procname)
}

/// Abstraction over a `libplacebo` GPU handle (`pl_gpu`).
pub trait PlGpu {
    /// Returns a human-readable backend/device identifier.
    fn name(&self) -> &str;
}

/// Abstraction over a `libplacebo` OpenGL swapchain (`pl_swapchain`).
pub trait PlSwapchain {
    /// Returns the configured maximum swapchain depth.
    fn max_depth(&self) -> u32;
    /// Presents a frame using the OpenGL swap callback (`SwapBuffers`).
    fn swap_buffers(&mut self, gl: &mut dyn VlcGlContext);
}

/// Abstraction over a `libplacebo` OpenGL instance (`pl_opengl`).
pub trait PlOpenGl {
    /// Returns the underlying `pl_gpu` handle (`opengl->gpu`).
    fn gpu(&self) -> &dyn PlGpu;
    /// Creates a swapchain bound to this OpenGL instance (`pl_opengl_create_swapchain`).
    fn create_swapchain(&mut self, params: &PlOpenGlSwapchainParams) -> VlcResult<Box<dyn PlSwapchain>>;
}

/// Factory interface supplying `vlc_gl_Create` and `pl_opengl_create` for safe dependency injection.
pub trait OpenGlPlaceboBackend {
    /// Creates a `vlc_gl_t` context for `cfg`, `api`, and optional module name.
    fn create_gl(
        &mut self,
        cfg: &VoutDisplayCfg,
        api: OpenGlApi,
        module_name: Option<&str>,
    ) -> VlcResult<Box<dyn VlcGlContext>>;

    /// Creates a `pl_opengl` wrapper with the given parameters and symbol resolver.
    fn create_pl_opengl(
        &mut self,
        params: &PlOpenGlParams,
        proc_resolver: &dyn Fn(&str) -> Option<usize>,
    ) -> VlcResult<Box<dyn PlOpenGl>>;
}

struct VlcPlaceboSystem {
    gl: Option<Box<dyn VlcGlContext>>,
    opengl: Option<Box<dyn PlOpenGl>>,
}

/// Safe pure-Rust representation of an initialized OpenGL `vlc_placebo_t` instance.
///
/// Implements the lifecycle and operations from `instance_opts`:
/// `InitInstance`, `CloseInstance`, `MakeCurrent`, `ReleaseCurrent`, `Resize`, and `SwapBuffers`.
pub struct VlcPlaceboOpenGl {
    api: OpenGlApi,
    sys: Option<VlcPlaceboSystem>,
    swapchain: Option<Box<dyn PlSwapchain>>,
}

impl VlcPlaceboOpenGl {
    /// Initializes an OpenGL `libplacebo` instance (`InitInstance`).
    ///
    /// Mirrors the exact acquisition and error-rollback sequence in `instance_opengl.c`:
    /// 1. Create `vlc_gl_t` using inherited module name (`"pl-gl"` / `"pl-gles2"`).
    /// 2. Acquire GL context (`vlc_gl_MakeCurrent`).
    /// 3. Create `pl_opengl` with `gl-allow-sw`, `debug = true`, and `get_proc_addr_wrapper`.
    /// 4. Create `pl_swapchain` with clamped `gl-swap-depth`.
    /// 5. Release GL context (`vlc_gl_ReleaseCurrent`).
    pub fn init_instance(
        api: OpenGlApi,
        cfg: &VoutDisplayCfg,
        vars: &PlaceboConfigVars,
        backend: &mut dyn OpenGlPlaceboBackend,
    ) -> VlcResult<Self> {
        let mut sys = Some(VlcPlaceboSystem {
            gl: None,
            opengl: None,
        });
        let mut swapchain: Option<Box<dyn PlSwapchain>> = None;
        let mut current = false;

        let init_res = (|| -> VlcResult<()> {
            let name = vars.inherit_string(api.module_varname());
            let mut gl = backend.create_gl(cfg, api, name.as_deref())?;
            if let Err(err) = gl.make_current() {
                if let Some(s) = sys.as_mut() {
                    s.gl = Some(gl);
                }
                return Err(err);
            }
            current = true;

            let allow_software = vars.inherit_bool(OPT_GL_ALLOW_SW).unwrap_or(false);
            let opengl_params = PlOpenGlParams {
                allow_software,
                debug: true,
                has_proc_resolver: true,
            };

            let opengl_res = backend.create_pl_opengl(&opengl_params, &|procname| {
                get_proc_addr_wrapper(gl.as_ref(), procname)
            });
            let mut opengl = match opengl_res {
                Ok(op) => op,
                Err(err) => {
                    if let Some(s) = sys.as_mut() {
                        s.gl = Some(gl);
                    }
                    return Err(err);
                }
            };

            let raw_depth = vars
                .inherit_integer(OPT_GL_SWAP_DEPTH)
                .unwrap_or(SWAP_DEPTH_DEFAULT);
            let swap_params = PlOpenGlSwapchainParams {
                max_swapchain_depth: clamp_swap_depth(raw_depth),
            };
            let sc = match opengl.create_swapchain(&swap_params) {
                Ok(sc) => sc,
                Err(err) => {
                    if let Some(s) = sys.as_mut() {
                        s.opengl = Some(opengl);
                        s.gl = Some(gl);
                    }
                    return Err(err);
                }
            };

            gl.release_current();
            current = false;

            if let Some(s) = sys.as_mut() {
                s.opengl = Some(opengl);
                s.gl = Some(gl);
            }
            swapchain = Some(sc);
            Ok(())
        })();

        if let Err(err) = init_res {
            if current {
                if let Some(gl) = sys.as_mut().and_then(|s| s.gl.as_mut()) {
                    gl.release_current();
                }
            }
            close_instance_inner(&mut sys, &mut swapchain);
            return Err(VlcError::Generic(format!(
                "libplacebo OpenGL InitInstance failed: {err}"
            )));
        }

        Ok(Self {
            api,
            sys,
            swapchain,
        })
    }

    /// Closes the instance and releases all GL/libplacebo resources (`CloseInstance`).
    pub fn close(&mut self) {
        close_instance_inner(&mut self.sys, &mut self.swapchain);
    }

    /// Makes the underlying OpenGL context current (`MakeCurrent`).
    pub fn make_current(&mut self) -> VlcResult<()> {
        let gl = self
            .sys
            .as_mut()
            .and_then(|s| s.gl.as_mut())
            .ok_or(VlcError::NoObj)?;
        gl.make_current()
    }

    /// Releases the underlying OpenGL context (`ReleaseCurrent`).
    pub fn release_current(&mut self) {
        if let Some(gl) = self.sys.as_mut().and_then(|s| s.gl.as_mut()) {
            gl.release_current();
        }
    }

    /// Notifies the OpenGL surface of new display dimensions (`Resize`).
    pub fn resize(&mut self, width: u32, height: u32) {
        if let Some(gl) = self.sys.as_mut().and_then(|s| s.gl.as_mut()) {
            gl.resize(width, height);
        }
    }

    /// Swaps the OpenGL buffers (`SwapBuffers`).
    pub fn swap_buffers(&mut self) {
        if let Some(gl) = self.sys.as_mut().and_then(|s| s.gl.as_mut()) {
            if let Some(sc) = self.swapchain.as_mut() {
                sc.swap_buffers(gl.as_mut());
            } else {
                gl.swap();
            }
        }
    }

    /// Returns the configured OpenGL API flavor.
    pub const fn api(&self) -> OpenGlApi {
        self.api
    }

    /// Returns `true` if the instance is still open and holds an active system state.
    pub const fn is_open(&self) -> bool {
        self.sys.is_some()
    }

    /// Returns the `pl_gpu` handle if the instance is open.
    pub fn gpu(&self) -> Option<&dyn PlGpu> {
        self.sys
            .as_ref()
            .and_then(|s| s.opengl.as_deref())
            .map(|op| op.gpu())
    }

    /// Returns the `pl_swapchain` handle if the instance is open.
    pub fn swapchain(&self) -> Option<&dyn PlSwapchain> {
        self.swapchain.as_deref()
    }
}

impl Drop for VlcPlaceboOpenGl {
    fn drop(&mut self) {
        self.close();
    }
}

fn close_instance_inner(
    sys: &mut Option<VlcPlaceboSystem>,
    swapchain: &mut Option<Box<dyn PlSwapchain>>,
) {
    if let Some(mut s) = sys.take() {
        if let Some(mut gl) = s.gl.take() {
            if gl.make_current().is_ok() {
                drop(swapchain.take());
                drop(s.opengl.take());
                gl.release_current();
            }
            drop(gl);
        }
        drop(s.opengl.take());
    }
    drop(swapchain.take());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Debug, Default)]
    struct TraceLog {
        events: Vec<String>,
        created_api: Option<OpenGlApi>,
        created_module: Option<String>,
        allow_software: bool,
        debug: bool,
        swap_depth: u32,
        probed_proc: Option<usize>,
    }

    struct MockGl {
        trace: Rc<RefCell<TraceLog>>,
        fail_make_current: bool,
    }

    impl VlcGlContext for MockGl {
        fn make_current(&mut self) -> VlcResult<()> {
            if self.fail_make_current {
                self.trace.borrow_mut().events.push("gl_make_current_err".into());
                return Err(VlcError::Generic("make_current failed".into()));
            }
            self.trace.borrow_mut().events.push("gl_make_current".into());
            Ok(())
        }

        fn release_current(&mut self) {
            self.trace.borrow_mut().events.push("gl_release_current".into());
        }

        fn resize(&mut self, width: u32, height: u32) {
            self.trace
                .borrow_mut()
                .events
                .push(format!("gl_resize:{width}x{height}"));
        }

        fn swap(&mut self) {
            self.trace.borrow_mut().events.push("gl_swap".into());
        }

        fn get_proc_address(&self, procname: &str) -> Option<usize> {
            match procname {
                "glGetString" => Some(0x1234_5678),
                _ => None,
            }
        }
    }

    impl Drop for MockGl {
        fn drop(&mut self) {
            self.trace.borrow_mut().events.push("gl_delete".into());
        }
    }

    struct MockGpu;
    impl PlGpu for MockGpu {
        fn name(&self) -> &str {
            "mock-pl-opengl-gpu"
        }
    }

    struct MockSwapchain {
        depth: u32,
        trace: Rc<RefCell<TraceLog>>,
    }

    impl PlSwapchain for MockSwapchain {
        fn max_depth(&self) -> u32 {
            self.depth
        }

        fn swap_buffers(&mut self, gl: &mut dyn VlcGlContext) {
            gl.swap();
        }
    }

    impl Drop for MockSwapchain {
        fn drop(&mut self) {
            self.trace.borrow_mut().events.push("pl_swapchain_destroy".into());
        }
    }

    struct MockPlOpenGl {
        gpu: MockGpu,
        trace: Rc<RefCell<TraceLog>>,
        fail_swapchain: bool,
    }

    impl PlOpenGl for MockPlOpenGl {
        fn gpu(&self) -> &dyn PlGpu {
            &self.gpu
        }

        fn create_swapchain(
            &mut self,
            params: &PlOpenGlSwapchainParams,
        ) -> VlcResult<Box<dyn PlSwapchain>> {
            if self.fail_swapchain {
                self.trace.borrow_mut().events.push("pl_swapchain_err".into());
                return Err(VlcError::Generic("swapchain failure".into()));
            }
            self.trace.borrow_mut().swap_depth = params.max_swapchain_depth;
            self.trace.borrow_mut().events.push("pl_swapchain_create".into());
            Ok(Box::new(MockSwapchain {
                depth: params.max_swapchain_depth,
                trace: Rc::clone(&self.trace),
            }))
        }
    }

    impl Drop for MockPlOpenGl {
        fn drop(&mut self) {
            self.trace.borrow_mut().events.push("pl_opengl_destroy".into());
        }
    }

    struct MockBackend {
        trace: Rc<RefCell<TraceLog>>,
        fail_gl_create: bool,
        fail_make_current: bool,
        fail_pl_opengl: bool,
        fail_swapchain: bool,
    }

    impl OpenGlPlaceboBackend for MockBackend {
        fn create_gl(
            &mut self,
            _cfg: &VoutDisplayCfg,
            api: OpenGlApi,
            module_name: Option<&str>,
        ) -> VlcResult<Box<dyn VlcGlContext>> {
            let mut t = self.trace.borrow_mut();
            t.created_api = Some(api);
            t.created_module = module_name.map(str::to_owned);
            t.events.push("gl_create".into());
            if self.fail_gl_create {
                return Err(VlcError::NotFound("no gl".into()));
            }
            Ok(Box::new(MockGl {
                trace: Rc::clone(&self.trace),
                fail_make_current: self.fail_make_current,
            }))
        }

        fn create_pl_opengl(
            &mut self,
            params: &PlOpenGlParams,
            proc_resolver: &dyn Fn(&str) -> Option<usize>,
        ) -> VlcResult<Box<dyn PlOpenGl>> {
            let mut t = self.trace.borrow_mut();
            t.allow_software = params.allow_software;
            t.debug = params.debug;
            t.probed_proc = proc_resolver("glGetString");
            t.events.push("pl_opengl_create".into());
            if self.fail_pl_opengl {
                return Err(VlcError::Generic("pl_opengl failed".into()));
            }
            Ok(Box::new(MockPlOpenGl {
                gpu: MockGpu,
                trace: Rc::clone(&self.trace),
                fail_swapchain: self.fail_swapchain,
            }))
        }
    }

    #[test]
    fn module_descriptors_and_swap_depth_clamp() {
        let gl_desc = OpenGlApi::OpenGl.module_descriptor();
        assert_eq!(gl_desc.capability, "libplacebo gpu");
        assert_eq!(gl_desc.priority, 40);
        assert_eq!(gl_desc.provider_varname, "pl-gl");
        assert_eq!(gl_desc.provider_capability, "opengl");
        assert_eq!(gl_desc.shortcuts, ["pl_opengl", "pl_gl"]);

        let es2_desc = OpenGlApi::OpenGlEs2.module_descriptor();
        assert_eq!(es2_desc.provider_varname, "pl-gles2");
        assert_eq!(es2_desc.provider_capability, "opengl es2");
        assert_eq!(es2_desc.shortcuts, ["pl_opengles2", "pl_gles2"]);

        assert_eq!(clamp_swap_depth(-5), 0);
        assert_eq!(clamp_swap_depth(2), 2);
        assert_eq!(clamp_swap_depth(99), 4);
    }

    #[test]
    fn init_operations_and_close_lifecycle() {
        let trace = Rc::new(RefCell::new(TraceLog::default()));
        let mut backend = MockBackend {
            trace: Rc::clone(&trace),
            fail_gl_create: false,
            fail_make_current: false,
            fail_pl_opengl: false,
            fail_swapchain: false,
        };
        let mut vars = PlaceboConfigVars::new();
        vars.set(OPT_PL_GL, VlcValue::String("egl_x11".into()));
        vars.set(OPT_GL_ALLOW_SW, VlcValue::Bool(true));
        vars.set(OPT_GL_SWAP_DEPTH, VlcValue::Int(7));

        let cfg = VoutDisplayCfg::new(1920, 1080);
        let mut inst = VlcPlaceboOpenGl::init_instance(OpenGlApi::OpenGl, &cfg, &vars, &mut backend)
            .expect("init_instance should succeed");

        assert!(inst.is_open());
        assert_eq!(inst.gpu().map(|g| g.name()), Some("mock-pl-opengl-gpu"));
        assert_eq!(inst.swapchain().map(|s| s.max_depth()), Some(4));

        inst.make_current().expect("make_current should succeed");
        inst.resize(1280, 720);
        inst.swap_buffers();
        inst.release_current();
        inst.close();

        assert!(!inst.is_open());
        assert!(inst.make_current().is_err());

        let t = trace.borrow();
        assert_eq!(t.created_api, Some(OpenGlApi::OpenGl));
        assert_eq!(t.created_module.as_deref(), Some("egl_x11"));
        assert!(t.allow_software);
        assert!(t.debug);
        assert_eq!(t.probed_proc, Some(0x1234_5678));
        assert_eq!(t.swap_depth, 4);
        assert_eq!(
            t.events,
            vec![
                "gl_create",
                "gl_make_current",
                "pl_opengl_create",
                "pl_swapchain_create",
                "gl_release_current",
                "gl_make_current",
                "gl_resize:1280x720",
                "gl_swap",
                "gl_release_current",
                "gl_make_current",
                "pl_swapchain_destroy",
                "pl_opengl_destroy",
                "gl_release_current",
                "gl_delete",
            ]
        );
    }

    #[test]
    fn rollback_releases_current_context_on_swapchain_failure() {
        let trace = Rc::new(RefCell::new(TraceLog::default()));
        let mut backend = MockBackend {
            trace: Rc::clone(&trace),
            fail_gl_create: false,
            fail_make_current: false,
            fail_pl_opengl: false,
            fail_swapchain: true,
        };
        let vars = PlaceboConfigVars::new();
        let cfg = VoutDisplayCfg::default();

        let res = VlcPlaceboOpenGl::init_instance(OpenGlApi::OpenGlEs2, &cfg, &vars, &mut backend);
        assert!(matches!(res, Err(VlcError::Generic(_))));

        let t = trace.borrow();
        assert_eq!(t.created_api, Some(OpenGlApi::OpenGlEs2));
        assert_eq!(
            t.events,
            vec![
                "gl_create",
                "gl_make_current",
                "pl_opengl_create",
                "pl_swapchain_err",
                "gl_release_current",
                "gl_make_current",
                "pl_opengl_destroy",
                "gl_release_current",
                "gl_delete",
            ]
        );
    }
}
