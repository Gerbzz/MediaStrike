//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/sampler_loader.c`
//! (OpenGL sampler module loader).
//!
//! Upstream provenance:
//! - Source: `modules/video_output/opengl/sampler_loader.c`
//! - Copyright (C) 2020-2026 VLC authors and VideoLAN
//! - Copyright (C) 2022-2026 Alexandre Janniaux <ajanni@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Maximum number of planes in a picture (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// VLC module capability string used to probe OpenGL sampler modules.
pub const SAMPLER_CAPABILITY: &str = "opengl sampler";

/// VLC variable name controlling explicit OpenGL sampler module selection.
pub const GL_SAMPLER_VAR: &str = "gl-sampler";

/// Minimal pure-Rust representation of `video_format_t` fields used by the
/// OpenGL sampler loader.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    /// Mirrors `fmt.p_palette != NULL` in C; paletted formats are rejected by
    /// `vlc_gl_sampler_new`.
    pub has_palette: bool,
}

/// Format of an OpenGL picture (`struct vlc_gl_format` from `picture.h`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcGlFormat {
    pub fmt: VideoFormat,
    pub tex_target: u32,
    pub tex_count: usize,
    pub tex_widths: [i32; PICTURE_PLANE_MAX],
    pub tex_heights: [i32; PICTURE_PLANE_MAX],
    pub formats: [u32; PICTURE_PLANE_MAX],
    pub half_float: bool,
}

/// Minimal pure-Rust representation of `struct vlc_gl_picture` passed to
/// `VlcGlSamplerOps::update`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcGlPicture {
    pub textures: [u32; PICTURE_PLANE_MAX],
    pub mtx: Option<[f32; 6]>,
    pub has_mtx: bool,
}

/// Generated GLSL shader fragments attached to a `VlcGlSampler`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcGlShader {
    /// GLSL version header appropriate for this shader.
    pub version: Option<String>,
    /// GLSL precision preamble appropriate for this shader.
    pub precision: Option<String>,
    /// Fragment shader extension declarations injected after the version line.
    pub extensions: Option<String>,
    /// Fragment shader body defining `vec4 vlc_texture(vec2 coords)`.
    pub body: Option<String>,
}

impl VlcGlShader {
    /// Releases all owned shader strings, mirroring the four `free()` calls in
    /// `vlc_gl_sampler_Delete`.
    pub fn clear(&mut self) {
        self.precision = None;
        self.extensions = None;
        self.body = None;
        self.version = None;
    }
}

/// Public sampler metadata and shader state populated before activating an
/// `"opengl sampler"` module (`struct vlc_gl_sampler` data fields).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlSamplerState {
    pub gl_id: u64,
    pub fmt_in: VideoFormat,
    pub tex_count: usize,
    pub tex_widths: [i32; PICTURE_PLANE_MAX],
    pub tex_heights: [i32; PICTURE_PLANE_MAX],
    pub tex_target: u32,
    pub formats: [u32; PICTURE_PLANE_MAX],
    pub half_float: bool,
    /// Optional 2x3 column-major matrix `[a, d, b, e, c, f]` converting picture
    /// coordinates to texture coordinates.
    pub pic_to_tex_matrix: Option<[f32; 6]>,
    pub shader: VlcGlShader,
}

impl VlcGlSamplerState {
    fn from_gl_format(gl_id: u64, glfmt: &VlcGlFormat) -> VlcResult<Self> {
        if glfmt.fmt.has_palette {
            return Err(VlcError::Unsupported(
                "formats with palette are not supported by OpenGL sampler".to_string(),
            ));
        }
        if glfmt.tex_count > PICTURE_PLANE_MAX {
            return Err(VlcError::InvalidArg(format!(
                "tex_count {} exceeds PICTURE_PLANE_MAX ({PICTURE_PLANE_MAX})",
                glfmt.tex_count
            )));
        }

        let mut tex_widths = [0i32; PICTURE_PLANE_MAX];
        let mut tex_heights = [0i32; PICTURE_PLANE_MAX];
        let mut formats = [0u32; PICTURE_PLANE_MAX];

        for i in 0..glfmt.tex_count {
            tex_widths[i] = glfmt.tex_widths[i];
            tex_heights[i] = glfmt.tex_heights[i];
            formats[i] = glfmt.formats[i];
        }

        Ok(Self {
            gl_id,
            fmt_in: glfmt.fmt.clone(),
            tex_count: glfmt.tex_count,
            tex_widths,
            tex_heights,
            tex_target: glfmt.tex_target,
            formats,
            half_float: glfmt.half_float,
            pic_to_tex_matrix: None,
            shader: VlcGlShader::default(),
        })
    }
}

/// Operations table implemented by an OpenGL sampler module
/// (`struct vlc_gl_sampler_ops`).
pub trait VlcGlSamplerOps {
    /// Fetch uniform/attribute locations after the GL program is linked.
    fn fetch_locations(&mut self, state: &mut VlcGlSamplerState, program: u32);

    /// Load sampler uniforms/state prior to rendering.
    fn load(&mut self, state: &mut VlcGlSamplerState);

    /// Update the sampler with a new input OpenGL picture.
    fn update(&mut self, state: &mut VlcGlSamplerState, picture: &VlcGlPicture) -> VlcResult<()>;

    /// Select an individual plane when `expose_planes` is enabled.
    fn select_plane(&mut self, state: &mut VlcGlSamplerState, plane: usize) {
        let _ = (state, plane);
    }

    /// Release sampler resources before the module is unloaded.
    fn close(&mut self, state: &mut VlcGlSamplerState) {
        let _ = state;
    }
}

/// Callback signature matching `vlc_gl_sampler_open_fn`:
/// receives a mutable `VlcGlSamplerState` and `expose_planes`, returning the
/// concrete `VlcGlSamplerOps` implementation on success.
pub type VlcGlSamplerOpenFn =
    fn(&mut VlcGlSamplerState, bool) -> VlcResult<Box<dyn VlcGlSamplerOps>>;

/// Registered `"opengl sampler"` module descriptor used by the pure-Rust
/// module loader (`vlc_module_load` equivalent).
#[derive(Clone)]
pub struct SamplerModuleEntry {
    pub name: String,
    pub capability: String,
    pub priority: i32,
    pub open: VlcGlSamplerOpenFn,
}

impl fmt::Debug for SamplerModuleEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SamplerModuleEntry")
            .field("name", &self.name)
            .field("capability", &self.capability)
            .field("priority", &self.priority)
            .finish()
    }
}

/// OpenGL context & module registry host (`struct vlc_gl_t` + `var_InheritString`
/// + `vlc_module_load` + `msg_Err` diagnostics).
#[derive(Debug, Default)]
pub struct VlcGlContext {
    pub id: u64,
    vars: HashMap<String, VlcValue>,
    modules: Vec<SamplerModuleEntry>,
    pub errors: Vec<String>,
}

impl VlcGlContext {
    pub fn new(id: u64) -> Self {
        Self {
            id,
            vars: HashMap::new(),
            modules: Vec::new(),
            errors: Vec::new(),
        }
    }

    /// Sets an inherited variable on the GL context (e.g. `"gl-sampler"`).
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Mirrors `var_InheritString(gl, name)`.
    pub fn inherit_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s.as_str()),
            _ => None,
        }
    }

    /// Registers an OpenGL sampler module candidate.
    pub fn register_sampler_module(
        &mut self,
        name: impl Into<String>,
        priority: i32,
        open: VlcGlSamplerOpenFn,
    ) {
        self.modules.push(SamplerModuleEntry {
            name: name.into(),
            capability: SAMPLER_CAPABILITY.to_string(),
            priority,
            open,
        });
    }

    fn log_err(&mut self, msg: impl Into<String>) {
        self.errors.push(msg.into());
    }
}

/// Pure-Rust representation of `struct vlc_gl_sampler` created by
/// `vlc_gl_sampler_new` and destroyed by `vlc_gl_sampler_delete`.
pub struct VlcGlSampler {
    pub module_name: String,
    pub state: VlcGlSamplerState,
    ops: Option<Box<dyn VlcGlSamplerOps>>,
    closed: bool,
}

impl fmt::Debug for VlcGlSampler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcGlSampler")
            .field("module_name", &self.module_name)
            .field("state", &self.state)
            .field("has_ops", &self.ops.is_some())
            .field("closed", &self.closed)
            .finish()
    }
}

impl VlcGlSampler {
    /// Mirrors `vlc_gl_sampler_FetchLocations`.
    pub fn fetch_locations(&mut self, program: u32) {
        if let Some(ops) = self.ops.as_mut() {
            ops.fetch_locations(&mut self.state, program);
        }
    }

    /// Mirrors `vlc_gl_sampler_Load`.
    pub fn load(&mut self) {
        if let Some(ops) = self.ops.as_mut() {
            ops.load(&mut self.state);
        }
    }

    /// Mirrors `vlc_gl_sampler_Update`.
    pub fn update(&mut self, picture: &VlcGlPicture) -> VlcResult<()> {
        match self.ops.as_mut() {
            Some(ops) => ops.update(&mut self.state, picture),
            None => Err(VlcError::NoObj),
        }
    }

    /// Mirrors `vlc_gl_sampler_SelectPlane`.
    pub fn select_plane(&mut self, plane: usize) {
        if let Some(ops) = self.ops.as_mut() {
            ops.select_plane(&mut self.state, plane);
        }
    }

    /// Internal cleanup shared by `vlc_gl_sampler_delete` and `Drop`.
    fn close_and_release(&mut self) {
        if self.closed {
            return;
        }
        if let Some(mut ops) = self.ops.take() {
            ops.close(&mut self.state);
        }
        self.state.shader.clear();
        self.closed = true;
    }
}

impl Drop for VlcGlSampler {
    fn drop(&mut self) {
        self.close_and_release();
    }
}

/// Safe Rust equivalent of `ActivateSampler`: invokes the module's
/// `vlc_gl_sampler_open_fn` callback with `(sampler_state, expose_planes)`.
pub fn activate_sampler(
    activate: VlcGlSamplerOpenFn,
    sampler: &mut VlcGlSamplerState,
    expose_planes: bool,
) -> VlcResult<Box<dyn VlcGlSamplerOps>> {
    activate(sampler, expose_planes)
}

/// Selects and activates a matching `"opengl sampler"` module, mirroring
/// `vlc_module_load(logger, "opengl sampler", sampler_name, true, ActivateSampler, ...)`.
fn load_sampler_module(
    gl: &VlcGlContext,
    preferred_name: Option<&str>,
    state: &mut VlcGlSamplerState,
    expose_planes: bool,
) -> Option<(String, Box<dyn VlcGlSamplerOps>)> {
    let mut candidates: Vec<&SamplerModuleEntry> = gl
        .modules
        .iter()
        .filter(|m| m.capability == SAMPLER_CAPABILITY && m.priority > 0)
        .collect();

    // Sort descending by priority while preserving registration order on ties.
    candidates.sort_by(|a, b| b.priority.cmp(&a.priority));

    if let Some(name) = preferred_name {
        // Strict match when `"gl-sampler"` is explicitly configured (matches
        // `strict = true` in C `vlc_module_load`).
        for entry in candidates.into_iter().filter(|m| m.name == name) {
            let mut probe_state = state.clone();
            if let Ok(ops) = activate_sampler(entry.open, &mut probe_state, expose_planes) {
                *state = probe_state;
                return Some((entry.name.clone(), ops));
            }
        }
        return None;
    }

    for entry in candidates {
        let mut probe_state = state.clone();
        if let Ok(ops) = activate_sampler(entry.open, &mut probe_state, expose_planes) {
            *state = probe_state;
            return Some((entry.name.clone(), ops));
        }
    }

    None
}

/// Create a new OpenGL sampler (`vlc_gl_sampler_New`).
///
/// Populates the sampler state from `glfmt`, reads `"gl-sampler"` from `gl`,
/// and probes registered `"opengl sampler"` modules via `activate_sampler`.
pub fn vlc_gl_sampler_new(
    gl: &mut VlcGlContext,
    glfmt: &VlcGlFormat,
    expose_planes: bool,
) -> VlcResult<VlcGlSampler> {
    let mut state = VlcGlSamplerState::from_gl_format(gl.id, glfmt)?;
    let preferred_name = gl.inherit_string(GL_SAMPLER_VAR).map(str::to_owned);

    let Some((module_name, ops)) =
        load_sampler_module(gl, preferred_name.as_deref(), &mut state, expose_planes)
    else {
        gl.log_err("Could not load OpenGL sampler module");
        return Err(VlcError::NotFound(
            "Could not load OpenGL sampler module".to_string(),
        ));
    };

    Ok(VlcGlSampler {
        module_name,
        state,
        ops: Some(ops),
        closed: false,
    })
}

/// Delete an OpenGL sampler (`vlc_gl_sampler_Delete`).
///
/// Calls `ops.close` if present, unloads the module, and frees all shader
/// strings before dropping the sampler.
pub fn vlc_gl_sampler_delete(mut sampler: VlcGlSampler) {
    sampler.close_and_release();
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    static PROBE_CLOSE_COUNT: AtomicUsize = AtomicUsize::new(0);
    static PROBE_FAIL_OPEN_COUNT: AtomicUsize = AtomicUsize::new(0);
    static DELETE_CLOSE_COUNT: AtomicUsize = AtomicUsize::new(0);

    struct DummySamplerOps {
        expose_planes: bool,
        selected_plane: usize,
        last_program: u32,
        loaded_count: usize,
        close_counter: &'static AtomicUsize,
    }

    impl VlcGlSamplerOps for DummySamplerOps {
        fn fetch_locations(&mut self, _state: &mut VlcGlSamplerState, program: u32) {
            self.last_program = program;
        }

        fn load(&mut self, _state: &mut VlcGlSamplerState) {
            self.loaded_count += 1;
        }

        fn update(&mut self, state: &mut VlcGlSamplerState, picture: &VlcGlPicture) -> VlcResult<()> {
            state.pic_to_tex_matrix = if picture.has_mtx { picture.mtx } else { None };
            Ok(())
        }

        fn select_plane(&mut self, _state: &mut VlcGlSamplerState, plane: usize) {
            if self.expose_planes {
                self.selected_plane = plane;
            }
        }

        fn close(&mut self, _state: &mut VlcGlSamplerState) {
            self.close_counter.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn open_with_counter(
        state: &mut VlcGlSamplerState,
        expose_planes: bool,
        close_counter: &'static AtomicUsize,
    ) -> VlcResult<Box<dyn VlcGlSamplerOps>> {
        state.shader.version = Some("#version 330\n".to_string());
        state.shader.precision = Some("precision highp float;\n".to_string());
        state.shader.extensions =
            Some("#extension GL_OES_EGL_image_external : require\n".to_string());
        state.shader.body =
            Some("vec4 vlc_texture(vec2 coords) { return vec4(1.0); }\n".to_string());
        Ok(Box::new(DummySamplerOps {
            expose_planes,
            selected_plane: 0,
            last_program: 0,
            loaded_count: 0,
            close_counter,
        }))
    }

    fn open_ok_probe(
        state: &mut VlcGlSamplerState,
        expose_planes: bool,
    ) -> VlcResult<Box<dyn VlcGlSamplerOps>> {
        open_with_counter(state, expose_planes, &PROBE_CLOSE_COUNT)
    }

    fn open_ok_delete(
        state: &mut VlcGlSamplerState,
        expose_planes: bool,
    ) -> VlcResult<Box<dyn VlcGlSamplerOps>> {
        open_with_counter(state, expose_planes, &DELETE_CLOSE_COUNT)
    }

    fn open_fail(
        _state: &mut VlcGlSamplerState,
        _expose_planes: bool,
    ) -> VlcResult<Box<dyn VlcGlSamplerOps>> {
        PROBE_FAIL_OPEN_COUNT.fetch_add(1, Ordering::SeqCst);
        Err(VlcError::Generic("probe failed".to_string()))
    }

    fn sample_gl_format() -> VlcGlFormat {
        let mut glfmt = VlcGlFormat {
            fmt: VideoFormat {
                chroma: VlcFourcc::from_bytes(*b"I420"),
                width: 1920,
                height: 1080,
                visible_width: 1920,
                visible_height: 1080,
                has_palette: false,
            },
            tex_target: 0x0DE1, // GL_TEXTURE_2D
            tex_count: 3,
            half_float: false,
            ..Default::default()
        };
        glfmt.tex_widths[..3].copy_from_slice(&[1920, 960, 960]);
        glfmt.tex_heights[..3].copy_from_slice(&[1080, 540, 540]);
        glfmt.formats[..3].copy_from_slice(&[0x1903, 0x1903, 0x1903]);
        glfmt
    }

    #[test]
    fn sampler_new_populates_format_and_probes_priority() {
        PROBE_FAIL_OPEN_COUNT.store(0, Ordering::SeqCst);
        PROBE_CLOSE_COUNT.store(0, Ordering::SeqCst);

        let mut gl = VlcGlContext::new(42);
        gl.register_sampler_module("failing-hi", 200, open_fail);
        gl.register_sampler_module("good-lo", 50, open_ok_probe);

        let glfmt = sample_gl_format();
        let mut sampler = vlc_gl_sampler_new(&mut gl, &glfmt, true).expect("sampler should load");

        assert_eq!(PROBE_FAIL_OPEN_COUNT.load(Ordering::SeqCst), 1);
        assert_eq!(sampler.module_name, "good-lo");
        assert_eq!(sampler.state.gl_id, 42);
        assert_eq!(sampler.state.tex_count, 3);
        assert_eq!(sampler.state.tex_widths[..3], [1920, 960, 960]);
        assert_eq!(sampler.state.tex_heights[..3], [1080, 540, 540]);
        assert_eq!(sampler.state.tex_target, 0x0DE1);
        assert!(sampler.state.pic_to_tex_matrix.is_none());
        assert!(sampler.state.shader.body.is_some());

        sampler.fetch_locations(7);
        sampler.load();
        sampler.select_plane(2);
        let pic = VlcGlPicture {
            textures: [1, 2, 3, 0, 0],
            mtx: Some([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
            has_mtx: true,
        };
        sampler.update(&pic).expect("update succeeds");
        assert_eq!(
            sampler.state.pic_to_tex_matrix,
            Some([1.0, 0.0, 0.0, 1.0, 0.0, 0.0])
        );

        vlc_gl_sampler_delete(sampler);
        assert_eq!(PROBE_CLOSE_COUNT.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn sampler_new_honors_gl_sampler_var_and_logs_on_missing() {
        let mut gl = VlcGlContext::new(1);
        gl.register_sampler_module("default-sampler", 100, open_ok_probe);
        gl.set_var(GL_SAMPLER_VAR, VlcValue::String("nonexistent".to_string()));

        let glfmt = sample_gl_format();
        let err = vlc_gl_sampler_new(&mut gl, &glfmt, false).unwrap_err();
        assert!(matches!(err, VlcError::NotFound(_)));
        assert_eq!(
            gl.errors.last().map(String::as_str),
            Some("Could not load OpenGL sampler module")
        );
    }

    #[test]
    fn sampler_new_rejects_palette_and_excess_planes() {
        let mut gl = VlcGlContext::new(9);
        gl.register_sampler_module("default", 100, open_ok_probe);

        let mut paletted = sample_gl_format();
        paletted.fmt.has_palette = true;
        assert!(matches!(
            vlc_gl_sampler_new(&mut gl, &paletted, false),
            Err(VlcError::Unsupported(_))
        ));

        let mut too_many = sample_gl_format();
        too_many.tex_count = PICTURE_PLANE_MAX + 1;
        assert!(matches!(
            vlc_gl_sampler_new(&mut gl, &too_many, false),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn sampler_delete_clears_shader_and_does_not_double_close() {
        DELETE_CLOSE_COUNT.store(0, Ordering::SeqCst);

        let mut gl = VlcGlContext::new(11);
        gl.register_sampler_module("default", 100, open_ok_delete);

        let mut sampler = vlc_gl_sampler_new(&mut gl, &sample_gl_format(), false).unwrap();
        sampler.close_and_release();
        assert!(sampler.state.shader.version.is_none());
        assert!(sampler.state.shader.precision.is_none());
        assert!(sampler.state.shader.extensions.is_none());
        assert!(sampler.state.shader.body.is_none());

        // Explicit delete after close_and_release must not invoke close() a second time.
        vlc_gl_sampler_delete(sampler);
        assert_eq!(DELETE_CLOSE_COUNT.load(Ordering::SeqCst), 1);
    }
}
