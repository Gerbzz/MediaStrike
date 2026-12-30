//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/filter.c`.
//!
//! Copyright (C) 2020 VLC authors and VideoLAN
//! Copyright (C) 2020 Videolabs
//!
//! Ported from `modules/video_output/opengl/filter.c` under LGPL-2.1-or-later /
//! GPL-2.0-or-later provenance.

use std::fmt;

use crate::prelude::*;

/// Maximum number of picture planes (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// OpenGL scalar / handle / enum types used by the filter pipeline.
pub type GLenum = u32;
pub type GLuint = u32;
pub type GLsizei = i32;
pub type GLint = i32;

/// OpenGL constants referenced by `modules/video_output/opengl/filter.c`.
pub const GL_NO_ERROR: GLenum = 0;
pub const GL_TEXTURE_2D: GLenum = 0x0DE1;
pub const GL_UNSIGNED_BYTE: GLenum = 0x1401;
pub const GL_RGBA: GLenum = 0x1908;
pub const GL_LINEAR: GLint = 0x2601;
pub const GL_TEXTURE_MAG_FILTER: GLenum = 0x2800;
pub const GL_TEXTURE_MIN_FILTER: GLenum = 0x2801;
pub const GL_TEXTURE_WRAP_S: GLenum = 0x2802;
pub const GL_TEXTURE_WRAP_T: GLenum = 0x2803;
pub const GL_RGBA8: GLenum = 0x8058;
pub const GL_CLAMP_TO_EDGE: GLint = 0x812F;
pub const GL_FRAMEBUFFER_COMPLETE: GLenum = 0x8CD5;
pub const GL_COLOR_ATTACHMENT0: GLenum = 0x8CE0;
pub const GL_FRAMEBUFFER: GLenum = 0x8D40;
pub const GL_RENDERBUFFER: GLenum = 0x8D41;

/// OpenGL texture dimensions (`struct vlc_gl_tex_size`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlTexSize {
    pub width: u32,
    pub height: u32,
}

impl VlcGlTexSize {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
}

/// Per-frame metadata passed into a filter draw call (`struct vlc_gl_input_meta`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlInputMeta {
    pub pts: VlcTick,
    pub plane: u32,
    pub orientation: u32,
}

/// OpenGL picture format descriptor (`struct vlc_gl_format`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcGlFormat {
    pub chroma: VlcFourcc,
    pub tex_target: GLenum,
    pub tex_count: usize,
    pub tex_widths: [GLsizei; PICTURE_PLANE_MAX],
    pub tex_heights: [GLsizei; PICTURE_PLANE_MAX],
    pub formats: [u32; PICTURE_PLANE_MAX],
    pub half_float: bool,
}

impl Default for VlcGlFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            tex_target: GL_TEXTURE_2D,
            tex_count: 0,
            tex_widths: [0; PICTURE_PLANE_MAX],
            tex_heights: [0; PICTURE_PLANE_MAX],
            formats: [0; PICTURE_PLANE_MAX],
            half_float: false,
        }
    }
}

/// OpenGL picture texture handles passed to `draw` (`struct vlc_gl_picture`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcGlPicture {
    pub textures: [GLuint; PICTURE_PLANE_MAX],
    pub mtx_has_changed: bool,
}

/// Filter configuration flags set during module activation (`vlc_gl_filter::config`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlFilterConfig {
    /// Operate on individual input planes instead of converted RGBA.
    pub filter_planes: bool,
    /// Blend filter drawing over the input picture without reading it.
    pub blend: bool,
    /// Requested MSAA sample count (0 = disabled).
    pub msaa_level: u32,
    /// Output is already projected/flattened (e.g. a renderer).
    pub flat_output: bool,
}

/// Module option chain entry (`config_chain_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcGlConfigChain {
    pub options: Vec<(String, Option<String>)>,
}

impl VlcGlConfigChain {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, key: impl Into<String>, value: Option<String>) {
        self.options.push((key.into(), value));
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.options
            .iter()
            .find(|(k, _)| k == key)
            .and_then(|(_, v)| v.as_deref())
    }
}

/// Lightweight OpenGL sampler representation (`struct vlc_gl_sampler`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcGlSampler {
    pub glfmt: VlcGlFormat,
    pub active: bool,
}

/// Loaded module metadata (`module_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcGlModuleInfo {
    pub name: String,
    pub capability: String,
}

/// Abstract OpenGL function table (`opengl_vtable_t`) backing `vlc_gl_api`.
pub trait OpenGlVtable: fmt::Debug {
    fn gen_framebuffers(&mut self, count: usize, out: &mut [GLuint]);
    fn delete_framebuffers(&mut self, ids: &[GLuint]);
    fn bind_framebuffer(&mut self, target: GLenum, framebuffer: GLuint);
    fn framebuffer_texture_2d(
        &mut self,
        target: GLenum,
        attachment: GLenum,
        textarget: GLenum,
        texture: GLuint,
        level: GLint,
    );
    fn framebuffer_renderbuffer(
        &mut self,
        target: GLenum,
        attachment: GLenum,
        renderbuffertarget: GLenum,
        renderbuffer: GLuint,
    );
    fn check_framebuffer_status(&mut self, target: GLenum) -> GLenum;

    fn gen_textures(&mut self, count: usize, out: &mut [GLuint]);
    fn delete_textures(&mut self, ids: &[GLuint]);
    fn bind_texture(&mut self, target: GLenum, texture: GLuint);
    #[allow(clippy::too_many_arguments)]
    fn tex_image_2d(
        &mut self,
        target: GLenum,
        level: GLint,
        internalformat: GLint,
        width: GLsizei,
        height: GLsizei,
        border: GLint,
        format: GLenum,
        pixel_type: GLenum,
        pixels: Option<&[u8]>,
    );
    fn tex_parameter_i(&mut self, target: GLenum, pname: GLenum, param: GLint);

    fn gen_renderbuffers(&mut self, count: usize, out: &mut [GLuint]);
    fn delete_renderbuffers(&mut self, ids: &[GLuint]);
    fn bind_renderbuffer(&mut self, target: GLenum, renderbuffer: GLuint);
    fn renderbuffer_storage_multisample(
        &mut self,
        target: GLenum,
        samples: GLsizei,
        internalformat: GLenum,
        width: GLsizei,
        height: GLsizei,
    );

    fn get_error(&mut self) -> GLenum {
        GL_NO_ERROR
    }
}

/// Resolved OpenGL API capabilities and vtable (`struct vlc_gl_api`).
#[derive(Debug)]
pub struct VlcGlApi {
    pub vt: Box<dyn OpenGlVtable>,
    pub glsl_version: i32,
    pub is_gles: bool,
    pub supports_multisample: bool,
    pub supports_sampler3d: bool,
}

impl VlcGlApi {
    /// Mirrors `vlc_gl_api_Init(&priv->api, gl)`.
    pub fn init(gl: &mut VlcGlContext) -> VlcResult<Self> {
        let vt = (gl.create_vtable)()?;
        Ok(Self {
            vt,
            glsl_version: gl.glsl_version,
            is_gles: gl.is_gles,
            supports_multisample: gl.supports_multisample,
            supports_sampler3d: gl.supports_sampler3d,
        })
    }
}

/// OpenGL display/context descriptor (`struct vlc_gl_t`).
pub struct VlcGlContext {
    pub is_gles: bool,
    pub glsl_version: i32,
    pub supports_multisample: bool,
    pub supports_sampler3d: bool,
    pub create_vtable: Box<dyn FnMut() -> VlcResult<Box<dyn OpenGlVtable>>>,
}

impl fmt::Debug for VlcGlContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcGlContext")
            .field("is_gles", &self.is_gles)
            .field("glsl_version", &self.glsl_version)
            .field("supports_multisample", &self.supports_multisample)
            .field("supports_sampler3d", &self.supports_sampler3d)
            .finish()
    }
}

/// Filter callbacks (`struct vlc_gl_filter_ops`).
pub trait VlcGlFilterOps: fmt::Debug {
    /// Draw the filter output into the currently bound framebuffer.
    fn draw(
        &mut self,
        state: &mut VlcGlFilterState,
        pic: &VlcGlPicture,
        meta: &VlcGlInputMeta,
    ) -> VlcResult<()>;

    /// Free filter-specific resources.
    fn close(&mut self, _state: &mut VlcGlFilterState) {}

    /// Request a responsive filter to adapt its output size.
    fn request_output_size(
        &mut self,
        _state: &mut VlcGlFilterState,
        _size_out: &mut VlcGlTexSize,
        _optimal_in: &mut VlcGlTexSize,
    ) -> bool {
        false
    }

    /// Notify the filter that its input texture dimensions changed.
    fn on_input_size_change(&mut self, _state: &mut VlcGlFilterState, _size: &VlcGlTexSize) {}
}

/// Public and internal state of an OpenGL filter (`vlc_gl_filter` + `vlc_gl_filter_priv`).
#[derive(Debug)]
pub struct VlcGlFilterState {
    pub config: VlcGlFilterConfig,
    pub api: VlcGlApi,
    pub module: Option<VlcGlModuleInfo>,
    pub sampler: Option<VlcGlSampler>,

    pub size_out: VlcGlTexSize,
    pub size_default: VlcGlTexSize,
    pub glfmt_in: VlcGlFormat,

    pub plane_count: usize,
    pub plane_widths: [GLsizei; PICTURE_PLANE_MAX],
    pub plane_heights: [GLsizei; PICTURE_PLANE_MAX],

    pub framebuffers_out: [GLuint; PICTURE_PLANE_MAX],
    pub textures_out: [GLuint; PICTURE_PLANE_MAX],
    pub tex_widths: [GLsizei; PICTURE_PLANE_MAX],
    pub tex_heights: [GLsizei; PICTURE_PLANE_MAX],
    pub tex_count: usize,

    pub framebuffer_msaa: GLuint,
    pub renderbuffer_msaa: GLuint,

    pub has_picture: bool,
}

/// OpenGL filter instance (`struct vlc_gl_filter` + `struct vlc_gl_filter_priv`).
#[derive(Debug)]
pub struct VlcGlFilter {
    pub state: VlcGlFilterState,
    pub ops: Option<Box<dyn VlcGlFilterOps>>,
    pub blend_subfilters: Vec<VlcGlFilter>,
}

/// Filter module activation signature (`vlc_gl_filter_open_fn`).
pub type VlcGlFilterOpenFn = fn(
    filter: &mut VlcGlFilter,
    config: &VlcGlConfigChain,
    sampler: Option<&mut VlcGlSampler>,
    size_out: &mut VlcGlTexSize,
) -> VlcResult<()>;

/// Module descriptor for `vlc_gl_filter_load_module`.
#[derive(Clone)]
pub struct VlcGlModuleEntry {
    pub name: String,
    pub capability: String,
    pub open: VlcGlFilterOpenFn,
}

impl fmt::Debug for VlcGlModuleEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcGlModuleEntry")
            .field("name", &self.name)
            .field("capability", &self.capability)
            .finish()
    }
}

/// Allocates and initializes a new OpenGL filter (`vlc_gl_filter_New`).
pub fn vlc_gl_filter_new(gl: &mut VlcGlContext) -> VlcResult<VlcGlFilter> {
    let api = VlcGlApi::init(gl)?;

    Ok(VlcGlFilter {
        state: VlcGlFilterState {
            config: VlcGlFilterConfig::default(),
            api,
            module: None,
            sampler: None,
            size_out: VlcGlTexSize::default(),
            size_default: VlcGlTexSize::default(),
            glfmt_in: VlcGlFormat::default(),
            plane_count: 0,
            plane_widths: [0; PICTURE_PLANE_MAX],
            plane_heights: [0; PICTURE_PLANE_MAX],
            framebuffers_out: [0; PICTURE_PLANE_MAX],
            textures_out: [0; PICTURE_PLANE_MAX],
            tex_widths: [0; PICTURE_PLANE_MAX],
            tex_heights: [0; PICTURE_PLANE_MAX],
            tex_count: 0,
            framebuffer_msaa: 0,
            renderbuffer_msaa: 0,
            has_picture: false,
        },
        ops: None,
        blend_subfilters: Vec::new(),
    })
}

/// Activates an OpenGL filter module callback (`ActivateGLFilter`).
pub fn activate_gl_filter(
    activate: VlcGlFilterOpenFn,
    filter: &mut VlcGlFilter,
    config: &VlcGlConfigChain,
    sampler: Option<&mut VlcGlSampler>,
    size_out: &mut VlcGlTexSize,
) -> VlcResult<()> {
    activate(filter, config, sampler, size_out)
}

/// Loads and activates an `"opengl filter"` module (`vlc_gl_filter_LoadModule`).
pub fn vlc_gl_filter_load_module(
    registry: &[VlcGlModuleEntry],
    name: Option<&str>,
    filter: &mut VlcGlFilter,
    config: &VlcGlConfigChain,
    mut sampler: Option<&mut VlcGlSampler>,
    size_out: &mut VlcGlTexSize,
) -> VlcResult<()> {
    let target_name = name.unwrap_or("");
    let candidates = registry.iter().filter(|entry| {
        entry.capability == "opengl filter"
            && (target_name.is_empty() || entry.name == target_name)
    });

    for entry in candidates {
        let sampler_ref = sampler.as_mut().map(|s| &mut **s);
        if activate_gl_filter(entry.open, filter, config, sampler_ref, size_out).is_ok() {
            if filter.ops.is_none() {
                return Err(VlcError::Generic(format!(
                    "opengl filter module '{}' did not register ops",
                    entry.name
                )));
            }
            filter.state.module = Some(VlcGlModuleInfo {
                name: entry.name.clone(),
                capability: entry.capability.clone(),
            });
            return Ok(());
        }
    }

    Err(VlcError::Generic(format!(
        "failed to load opengl filter module '{}'",
        target_name
    )))
}

fn delete_framebuffers_out(state: &mut VlcGlFilterState) {
    let count = state.tex_count.min(PICTURE_PLANE_MAX);
    if count == 0 {
        return;
    }
    state
        .api
        .vt
        .delete_framebuffers(&state.framebuffers_out[..count]);
    state.api.vt.delete_textures(&state.textures_out[..count]);
    state.framebuffers_out[..count].fill(0);
    state.textures_out[..count].fill(0);
    state.tex_count = 0;
}

fn delete_framebuffer_msaa(state: &mut VlcGlFilterState) {
    if state.framebuffer_msaa != 0 {
        state
            .api
            .vt
            .delete_framebuffers(&[state.framebuffer_msaa]);
        state.framebuffer_msaa = 0;
    }
    if state.renderbuffer_msaa != 0 {
        state
            .api
            .vt
            .delete_renderbuffers(&[state.renderbuffer_msaa]);
        state.renderbuffer_msaa = 0;
    }
}

/// Closes and releases all GPU and module resources owned by a filter (`vlc_gl_filter_Delete`).
pub fn vlc_gl_filter_delete(mut filter: VlcGlFilter) {
    if let Some(mut ops) = filter.ops.take() {
        ops.close(&mut filter.state);
    }

    filter.state.module = None;
    filter.state.sampler = None;

    for subfilter in filter.blend_subfilters.drain(..) {
        vlc_gl_filter_delete(subfilter);
    }

    if filter.state.tex_count > 0 {
        delete_framebuffers_out(&mut filter.state);
    }

    if filter.state.config.msaa_level > 0 {
        delete_framebuffer_msaa(&mut filter.state);
    }
}

fn init_plane(
    state: &mut VlcGlFilterState,
    plane: usize,
    width: GLsizei,
    height: GLsizei,
) -> VlcResult<()> {
    let framebuffer = state.framebuffers_out[plane];
    let texture = state.textures_out[plane];
    let vt = &mut *state.api.vt;

    vt.bind_texture(GL_TEXTURE_2D, texture);
    vt.tex_image_2d(
        GL_TEXTURE_2D,
        0,
        GL_RGBA as GLint,
        width,
        height,
        0,
        GL_RGBA,
        GL_UNSIGNED_BYTE,
        None,
    );
    vt.tex_parameter_i(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
    vt.tex_parameter_i(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);

    /* iOS needs GL_CLAMP_TO_EDGE or power-of-two textures */
    vt.tex_parameter_i(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    vt.tex_parameter_i(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);

    /* Create a framebuffer and attach the texture */
    vt.bind_framebuffer(GL_FRAMEBUFFER, framebuffer);
    vt.framebuffer_texture_2d(
        GL_FRAMEBUFFER,
        GL_COLOR_ATTACHMENT0,
        GL_TEXTURE_2D,
        texture,
        0,
    );

    let status = vt.check_framebuffer_status(GL_FRAMEBUFFER);
    if status != GL_FRAMEBUFFER_COMPLETE {
        return Err(VlcError::Generic(format!(
            "framebuffer incomplete for plane {plane}: 0x{status:x}"
        )));
    }

    Ok(())
}

fn init_framebuffers_out(state: &mut VlcGlFilterState) -> VlcResult<()> {
    if state.size_out.width == 0 || state.size_out.height == 0 {
        return Err(VlcError::InvalidArg(
            "size_out dimensions must be non-zero".into(),
        ));
    }
    if state.tex_count != 0 {
        return Err(VlcError::InvalidArg(
            "output framebuffers already initialized".into(),
        ));
    }

    let tex_count = if state.config.filter_planes {
        state.glfmt_in.tex_count
    } else {
        1
    };

    if tex_count == 0 || tex_count > PICTURE_PLANE_MAX {
        return Err(VlcError::InvalidArg(format!(
            "invalid tex_count {tex_count}"
        )));
    }

    state.tex_count = tex_count;
    state
        .api
        .vt
        .gen_framebuffers(tex_count, &mut state.framebuffers_out[..tex_count]);
    state
        .api
        .vt
        .gen_textures(tex_count, &mut state.textures_out[..tex_count]);

    state.tex_widths[..tex_count].copy_from_slice(&state.plane_widths[..tex_count]);
    state.tex_heights[..tex_count].copy_from_slice(&state.plane_heights[..tex_count]);

    for i in 0..tex_count {
        let w = state.tex_widths[i];
        let h = state.tex_heights[i];
        if let Err(err) = init_plane(state, i, w, h) {
            delete_framebuffers_out(state);
            return Err(err);
        }
    }

    Ok(())
}

fn init_framebuffer_msaa(state: &mut VlcGlFilterState, msaa_level: u32) -> VlcResult<()> {
    if msaa_level == 0 {
        return Err(VlcError::InvalidArg("msaa_level must be non-zero".into()));
    }
    if state.size_out.width == 0 || state.size_out.height == 0 {
        return Err(VlcError::InvalidArg(
            "size_out dimensions must be non-zero".into(),
        ));
    }

    let width = state.size_out.width as GLsizei;
    let height = state.size_out.height as GLsizei;

    let status = {
        let vt = &mut *state.api.vt;

        let mut rb = [0u32; 1];
        vt.gen_renderbuffers(1, &mut rb);
        state.renderbuffer_msaa = rb[0];
        vt.bind_renderbuffer(GL_RENDERBUFFER, state.renderbuffer_msaa);
        vt.renderbuffer_storage_multisample(
            GL_RENDERBUFFER,
            msaa_level as GLsizei,
            GL_RGBA8,
            width,
            height,
        );

        let mut fb = [0u32; 1];
        vt.gen_framebuffers(1, &mut fb);
        state.framebuffer_msaa = fb[0];
        vt.bind_framebuffer(GL_FRAMEBUFFER, state.framebuffer_msaa);
        vt.framebuffer_renderbuffer(
            GL_FRAMEBUFFER,
            GL_COLOR_ATTACHMENT0,
            GL_RENDERBUFFER,
            state.renderbuffer_msaa,
        );

        vt.check_framebuffer_status(GL_FRAMEBUFFER)
    };

    if status != GL_FRAMEBUFFER_COMPLETE {
        delete_framebuffer_msaa(state);
        return Err(VlcError::Generic(format!(
            "MSAA framebuffer incomplete: 0x{status:x}"
        )));
    }

    Ok(())
}

/// Initializes MSAA and/or output framebuffers for a filter (`vlc_gl_filter_InitFramebuffers`).
pub fn vlc_gl_filter_init_framebuffers(filter: &mut VlcGlFilter, has_out: bool) -> VlcResult<()> {
    let msaa_level = filter.state.config.msaa_level;
    if msaa_level > 0 {
        init_framebuffer_msaa(&mut filter.state, msaa_level)?;
    }

    /* Every non-blend filter needs its own framebuffer, except the last one */
    if has_out {
        if let Err(err) = init_framebuffers_out(&mut filter.state) {
            if msaa_level > 0 {
                delete_framebuffer_msaa(&mut filter.state);
            }
            return Err(err);
        }
    }

    Ok(())
}

/// Recomputes output plane count, widths, and heights from `size_out` (`vlc_gl_filter_InitPlaneSizes`).
pub fn vlc_gl_filter_init_plane_sizes(filter: &mut VlcGlFilter) -> VlcResult<()> {
    let state = &mut filter.state;

    if state.config.filter_planes {
        let tex_count = state.glfmt_in.tex_count;
        if tex_count == 0 || tex_count > PICTURE_PLANE_MAX {
            return Err(VlcError::InvalidArg(format!(
                "invalid glfmt_in.tex_count {tex_count}"
            )));
        }
        let base_w = state.glfmt_in.tex_widths[0] as i64;
        let base_h = state.glfmt_in.tex_heights[0] as i64;
        if base_w <= 0 || base_h <= 0 {
            return Err(VlcError::InvalidArg(
                "glfmt_in base plane dimensions must be positive".into(),
            ));
        }

        state.plane_count = tex_count;
        for i in 0..tex_count {
            let pw = (state.size_out.width as i64) * (state.glfmt_in.tex_widths[i] as i64) / base_w;
            let ph =
                (state.size_out.height as i64) * (state.glfmt_in.tex_heights[i] as i64) / base_h;
            state.plane_widths[i] = pw as GLsizei;
            state.plane_heights[i] = ph as GLsizei;
        }
    } else {
        state.plane_count = 1;
        state.plane_widths[0] = state.size_out.width as GLsizei;
        state.plane_heights[0] = state.size_out.height as GLsizei;
    }

    Ok(())
}

fn gl_assert_noerror(vt: &mut dyn OpenGlVtable) -> VlcResult<()> {
    let err = vt.get_error();
    if err != GL_NO_ERROR {
        return Err(VlcError::Generic(format!("OpenGL error 0x{err:x}")));
    }
    Ok(())
}

/// Applies an updated `size_out` to plane sizes, MSAA renderbuffers, and output textures
/// (`vlc_gl_filter_ApplyOutputSize`).
pub fn vlc_gl_filter_apply_output_size(filter: &mut VlcGlFilter) -> VlcResult<()> {
    vlc_gl_filter_init_plane_sizes(filter)?;

    let state = &mut filter.state;
    gl_assert_noerror(&mut *state.api.vt)?;

    let msaa_level = state.config.msaa_level;
    if msaa_level > 0 {
        let vt = &mut *state.api.vt;
        vt.bind_renderbuffer(GL_RENDERBUFFER, state.renderbuffer_msaa);
        vt.renderbuffer_storage_multisample(
            GL_RENDERBUFFER,
            msaa_level as GLsizei,
            GL_RGBA8,
            state.size_out.width as GLsizei,
            state.size_out.height as GLsizei,
        );
    }

    if state.tex_count > 0 {
        let tex_count = state.tex_count;
        state.tex_widths[..tex_count].copy_from_slice(&state.plane_widths[..tex_count]);
        state.tex_heights[..tex_count].copy_from_slice(&state.plane_heights[..tex_count]);

        let vt = &mut *state.api.vt;
        for plane in 0..tex_count {
            vt.bind_texture(GL_TEXTURE_2D, state.textures_out[plane]);
            vt.tex_image_2d(
                GL_TEXTURE_2D,
                0,
                GL_RGBA as GLint,
                state.tex_widths[plane],
                state.tex_heights[plane],
                0,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
                None,
            );
        }
    }

    gl_assert_noerror(&mut *state.api.vt)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    #[derive(Debug, Default)]
    struct MockGlState {
        next_id: GLuint,
        framebuffers: HashMap<GLuint, GLuint>,
        renderbuffers: HashMap<GLuint, (GLsizei, GLsizei, GLsizei)>,
        textures: HashMap<GLuint, (GLsizei, GLsizei)>,
        deleted_framebuffers: Vec<GLuint>,
        deleted_textures: Vec<GLuint>,
        deleted_renderbuffers: Vec<GLuint>,
        fail_framebuffer_status: Option<GLenum>,
        gl_error: GLenum,
    }

    #[derive(Debug, Clone)]
    struct SharedMockGl(Rc<RefCell<MockGlState>>);

    impl SharedMockGl {
        fn new() -> Self {
            Self(Rc::new(RefCell::new(MockGlState::default())))
        }
    }

    impl OpenGlVtable for SharedMockGl {
        fn gen_framebuffers(&mut self, count: usize, out: &mut [GLuint]) {
            let mut st = self.0.borrow_mut();
            for slot in out.iter_mut().take(count) {
                st.next_id += 1;
                let id = st.next_id;
                st.framebuffers.insert(id, 0);
                *slot = id;
            }
        }

        fn delete_framebuffers(&mut self, ids: &[GLuint]) {
            let mut st = self.0.borrow_mut();
            for &id in ids {
                st.framebuffers.remove(&id);
                st.deleted_framebuffers.push(id);
            }
        }

        fn bind_framebuffer(&mut self, _target: GLenum, _framebuffer: GLuint) {}

        fn framebuffer_texture_2d(
            &mut self,
            _target: GLenum,
            _attachment: GLenum,
            _textarget: GLenum,
            texture: GLuint,
            _level: GLint,
        ) {
            let mut st = self.0.borrow_mut();
            if let Some((&fb, _)) = st.framebuffers.iter().max_by_key(|(k, _)| *k) {
                st.framebuffers.insert(fb, texture);
            }
        }

        fn framebuffer_renderbuffer(
            &mut self,
            _target: GLenum,
            _attachment: GLenum,
            _renderbuffertarget: GLenum,
            renderbuffer: GLuint,
        ) {
            let mut st = self.0.borrow_mut();
            if let Some((&fb, _)) = st.framebuffers.iter().max_by_key(|(k, _)| *k) {
                st.framebuffers.insert(fb, renderbuffer);
            }
        }

        fn check_framebuffer_status(&mut self, _target: GLenum) -> GLenum {
            self.0
                .borrow()
                .fail_framebuffer_status
                .unwrap_or(GL_FRAMEBUFFER_COMPLETE)
        }

        fn gen_textures(&mut self, count: usize, out: &mut [GLuint]) {
            let mut st = self.0.borrow_mut();
            for slot in out.iter_mut().take(count) {
                st.next_id += 1;
                let id = st.next_id;
                st.textures.insert(id, (0, 0));
                *slot = id;
            }
        }

        fn delete_textures(&mut self, ids: &[GLuint]) {
            let mut st = self.0.borrow_mut();
            for &id in ids {
                st.textures.remove(&id);
                st.deleted_textures.push(id);
            }
        }

        fn bind_texture(&mut self, _target: GLenum, _texture: GLuint) {}

        fn tex_image_2d(
            &mut self,
            _target: GLenum,
            _level: GLint,
            _internalformat: GLint,
            width: GLsizei,
            height: GLsizei,
            _border: GLint,
            _format: GLenum,
            _pixel_type: GLenum,
            _pixels: Option<&[u8]>,
        ) {
            let mut st = self.0.borrow_mut();
            if let Some((&tex, _)) = st.textures.iter().max_by_key(|(k, _)| *k) {
                st.textures.insert(tex, (width, height));
            }
        }

        fn tex_parameter_i(&mut self, _target: GLenum, _pname: GLenum, _param: GLint) {}

        fn gen_renderbuffers(&mut self, count: usize, out: &mut [GLuint]) {
            let mut st = self.0.borrow_mut();
            for slot in out.iter_mut().take(count) {
                st.next_id += 1;
                let id = st.next_id;
                st.renderbuffers.insert(id, (0, 0, 0));
                *slot = id;
            }
        }

        fn delete_renderbuffers(&mut self, ids: &[GLuint]) {
            let mut st = self.0.borrow_mut();
            for &id in ids {
                st.renderbuffers.remove(&id);
                st.deleted_renderbuffers.push(id);
            }
        }

        fn bind_renderbuffer(&mut self, _target: GLenum, _renderbuffer: GLuint) {}

        fn renderbuffer_storage_multisample(
            &mut self,
            _target: GLenum,
            samples: GLsizei,
            _internalformat: GLenum,
            width: GLsizei,
            height: GLsizei,
        ) {
            let mut st = self.0.borrow_mut();
            if let Some((&rb, _)) = st.renderbuffers.iter().max_by_key(|(k, _)| *k) {
                st.renderbuffers.insert(rb, (samples, width, height));
            }
        }

        fn get_error(&mut self) -> GLenum {
            self.0.borrow().gl_error
        }
    }

    fn make_gl_context(mock: SharedMockGl) -> VlcGlContext {
        VlcGlContext {
            is_gles: false,
            glsl_version: 330,
            supports_multisample: true,
            supports_sampler3d: true,
            create_vtable: Box::new(move || Ok(Box::new(mock.clone()))),
        }
    }

    #[derive(Debug)]
    struct DummyOps {
        closed_flag: Rc<RefCell<bool>>,
    }

    impl VlcGlFilterOps for DummyOps {
        fn draw(
            &mut self,
            state: &mut VlcGlFilterState,
            _pic: &VlcGlPicture,
            _meta: &VlcGlInputMeta,
        ) -> VlcResult<()> {
            state.has_picture = true;
            Ok(())
        }

        fn close(&mut self, _state: &mut VlcGlFilterState) {
            *self.closed_flag.borrow_mut() = true;
        }
    }

    #[test]
    fn test_new_and_plane_sizes_chroma_subsampling() {
        let mock = SharedMockGl::new();
        let mut gl = make_gl_context(mock);
        let mut filter = vlc_gl_filter_new(&mut gl).expect("filter creation should succeed");

        // Single RGBA output mode
        filter.state.size_out = VlcGlTexSize::new(1920, 1080);
        vlc_gl_filter_init_plane_sizes(&mut filter).expect("single plane sizes");
        assert_eq!(filter.state.plane_count, 1);
        assert_eq!(filter.state.plane_widths[0], 1920);
        assert_eq!(filter.state.plane_heights[0], 1080);

        // Multi-plane YUV 4:2:0 mode
        filter.state.config.filter_planes = true;
        filter.state.glfmt_in.tex_count = 3;
        filter.state.glfmt_in.tex_widths[..3].copy_from_slice(&[1920, 960, 960]);
        filter.state.glfmt_in.tex_heights[..3].copy_from_slice(&[1080, 540, 540]);

        vlc_gl_filter_init_plane_sizes(&mut filter).expect("multi-plane sizes");
        assert_eq!(filter.state.plane_count, 3);
        assert_eq!(filter.state.plane_widths[..3], [1920, 960, 960]);
        assert_eq!(filter.state.plane_heights[..3], [1080, 540, 540]);
    }

    #[test]
    fn test_init_apply_and_delete_framebuffers_with_msaa() {
        let mock = SharedMockGl::new();
        let mut gl = make_gl_context(mock.clone());
        let mut filter = vlc_gl_filter_new(&mut gl).expect("filter creation");
        let closed = Rc::new(RefCell::new(false));
        filter.ops = Some(Box::new(DummyOps {
            closed_flag: closed.clone(),
        }));
        filter.state.config.msaa_level = 4;
        filter.state.size_out = VlcGlTexSize::new(1280, 720);

        vlc_gl_filter_init_plane_sizes(&mut filter).expect("init plane sizes");
        vlc_gl_filter_init_framebuffers(&mut filter, true).expect("init framebuffers + msaa");

        assert_eq!(filter.state.tex_count, 1);
        assert_ne!(filter.state.framebuffer_msaa, 0);
        assert_ne!(filter.state.renderbuffer_msaa, 0);
        assert_eq!(filter.state.tex_widths[0], 1280);
        assert_eq!(filter.state.tex_heights[0], 720);

        // Resize output and apply
        filter.state.size_out = VlcGlTexSize::new(1920, 1080);
        vlc_gl_filter_apply_output_size(&mut filter).expect("apply resized output");
        assert_eq!(filter.state.tex_widths[0], 1920);
        assert_eq!(filter.state.tex_heights[0], 1080);

        let rb_id = filter.state.renderbuffer_msaa;
        let tex_id = filter.state.textures_out[0];
        let fb_out_id = filter.state.framebuffers_out[0];
        let fb_msaa_id = filter.state.framebuffer_msaa;

        {
            let st = mock.0.borrow();
            assert_eq!(st.renderbuffers.get(&rb_id), Some(&(4, 1920, 1080)));
            assert_eq!(st.textures.get(&tex_id), Some(&(1920, 1080)));
        }

        vlc_gl_filter_delete(filter);
        assert!(*closed.borrow());

        let st = mock.0.borrow();
        assert!(st.deleted_textures.contains(&tex_id));
        assert!(st.deleted_framebuffers.contains(&fb_out_id));
        assert!(st.deleted_framebuffers.contains(&fb_msaa_id));
        assert!(st.deleted_renderbuffers.contains(&rb_id));
    }

    #[test]
    fn test_init_framebuffers_cleans_up_msaa_on_out_failure() {
        let mock = SharedMockGl::new();
        let mut gl = make_gl_context(mock.clone());
        let mut filter = vlc_gl_filter_new(&mut gl).expect("filter creation");
        filter.state.config.msaa_level = 2;
        filter.state.size_out = VlcGlTexSize::new(640, 480);
        vlc_gl_filter_init_plane_sizes(&mut filter).expect("plane sizes");

        // Force out framebuffer creation failure via invalid filter_planes tex_count = 0
        filter.state.config.filter_planes = true;
        filter.state.glfmt_in.tex_count = 0;

        let res = vlc_gl_filter_init_framebuffers(&mut filter, true);
        assert!(res.is_err());
        assert_eq!(filter.state.framebuffer_msaa, 0);
        assert_eq!(filter.state.renderbuffer_msaa, 0);

        let st = mock.0.borrow();
        assert!(st.framebuffers.is_empty());
        assert!(st.renderbuffers.is_empty());
    }

    #[test]
    fn test_load_module_activation_and_subfilter_deletion() {
        fn open_test_filter(
            filter: &mut VlcGlFilter,
            config: &VlcGlConfigChain,
            _sampler: Option<&mut VlcGlSampler>,
            size_out: &mut VlcGlTexSize,
        ) -> VlcResult<()> {
            if config.get("scale") == Some("2x") {
                size_out.width *= 2;
                size_out.height *= 2;
            }
            filter.ops = Some(Box::new(DummyOps {
                closed_flag: Rc::new(RefCell::new(false)),
            }));
            Ok(())
        }

        let registry = [VlcGlModuleEntry {
            name: "mock_upscale".into(),
            capability: "opengl filter".into(),
            open: open_test_filter,
        }];

        let mock = SharedMockGl::new();
        let mut gl = make_gl_context(mock.clone());
        let mut filter = vlc_gl_filter_new(&mut gl).expect("filter creation");
        let mut config = VlcGlConfigChain::new();
        config.push("scale", Some("2x".into()));
        let mut size_out = VlcGlTexSize::new(320, 240);
        let mut sampler = VlcGlSampler::default();

        vlc_gl_filter_load_module(
            &registry,
            Some("mock_upscale"),
            &mut filter,
            &config,
            Some(&mut sampler),
            &mut size_out,
        )
        .expect("module should load");

        assert_eq!(size_out, VlcGlTexSize::new(640, 480));
        assert_eq!(
            filter.state.module.as_ref().map(|m| m.name.as_str()),
            Some("mock_upscale")
        );

        let sub_closed = Rc::new(RefCell::new(false));
        let mut subfilter = vlc_gl_filter_new(&mut gl).expect("subfilter creation");
        subfilter.ops = Some(Box::new(DummyOps {
            closed_flag: sub_closed.clone(),
        }));
        filter.blend_subfilters.push(subfilter);

        vlc_gl_filter_delete(filter);
        assert!(*sub_closed.borrow());
    }
}
