//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/gl_api.c` (and `gl_api.h`).
//!
//! Upstream source: `modules/video_output/opengl/gl_api.c` (~247 LOC)
//! Copyright (C) 2020 VLC authors and VideoLAN
//! Copyright (C) 2020 Videolabs
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::HashSet;

use crate::prelude::*;

/// OpenGL scalar aliases mirroring `<GL/gl.h>` / `<GLES2/gl2.h>`.
pub type GLenum = u32;
pub type GLint = i32;
pub type GLuint = u32;
pub type GLsizei = i32;
pub type GLboolean = u8;
pub type GLchar = u8;
pub type GLubyte = u8;

/// OpenGL error and query constants from `gl_common.h` and standard GL headers.
pub const GL_NO_ERROR: GLenum = 0;
pub const GL_INVALID_ENUM: GLenum = 0x0500;
pub const GL_INVALID_VALUE: GLenum = 0x0501;
pub const GL_INVALID_OPERATION: GLenum = 0x0502;
pub const GL_OUT_OF_MEMORY: GLenum = 0x0505;
pub const GL_INVALID_FRAMEBUFFER_OPERATION: GLenum = 0x0506;

pub const GL_EXTENSIONS: GLenum = 0x1F03;
pub const GL_MAJOR_VERSION: GLenum = 0x821B;
pub const GL_MINOR_VERSION: GLenum = 0x821C;
pub const GL_NUM_EXTENSIONS: GLenum = 0x821D;
pub const GL_SHADING_LANGUAGE_VERSION: GLenum = 0x8B8C;

pub const GL_OES_TEXTURE_3D_EXT: &str = "GL_OES_texture_3D";

const MAX_ERROR_DRAIN_ITERATIONS: usize = 256;

/// OpenGL API profile type (`enum vlc_gl_api_type` from `vlc_opengl.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcGlApiType {
    #[default]
    VlcOpengl,
    VlcOpenglEs2,
}

/// Resolved OpenGL symbol entry in safe Rust.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GlProc {
    pub symbol: String,
    pub is_core: bool,
    pub is_stub: bool,
}

impl GlProc {
    /// Symbol resolved dynamically via `vlc_gl_GetProcAddress`.
    pub fn external(symbol: impl Into<String>) -> Self {
        Self {
            symbol: symbol.into(),
            is_core: false,
            is_stub: false,
        }
    }

    /// Core OpenGL / OpenGL ES symbol linked statically (`HAVE_GL_CORE_SYMBOLS`).
    pub fn core(symbol: impl Into<String>) -> Self {
        Self {
            symbol: symbol.into(),
            is_core: true,
            is_stub: false,
        }
    }

    /// Fallback stub symbol (e.g. VAO stubs on OpenGL 2 / OpenGL ES 2).
    pub fn stub(symbol: impl Into<String>) -> Self {
        Self {
            symbol: symbol.into(),
            is_core: false,
            is_stub: true,
        }
    }
}

/// OpenGL virtual table (`opengl_vtable_t` from `gl_common.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct OpenGlVtable {
    // GL / GLES core functions
    pub bind_texture: Option<GlProc>,
    pub blend_func: Option<GlProc>,
    pub clear_color: Option<GlProc>,
    pub clear: Option<GlProc>,
    pub delete_textures: Option<GlProc>,
    pub depth_mask: Option<GlProc>,
    pub disable: Option<GlProc>,
    pub draw_arrays: Option<GlProc>,
    pub draw_elements: Option<GlProc>,
    pub enable: Option<GlProc>,
    pub finish: Option<GlProc>,
    pub flush: Option<GlProc>,
    pub gen_textures: Option<GlProc>,
    pub get_error: Option<GlProc>,
    pub get_integerv: Option<GlProc>,
    pub get_string: Option<GlProc>,
    pub pixel_storei: Option<GlProc>,
    pub tex_image_2d: Option<GlProc>,
    pub tex_parameterf: Option<GlProc>,
    pub tex_parameteri: Option<GlProc>,
    pub tex_sub_image_2d: Option<GlProc>,
    pub viewport: Option<GlProc>,

    // GL only core functions: None for GLES2
    pub get_tex_level_parameteriv: Option<GlProc>,
    pub tex_envf: Option<GlProc>,

    // Shader commands
    pub create_shader: Option<GlProc>,
    pub shader_source: Option<GlProc>,
    pub compile_shader: Option<GlProc>,
    pub attach_shader: Option<GlProc>,
    pub delete_shader: Option<GlProc>,

    // Shader log commands
    pub get_programiv: Option<GlProc>,
    pub get_shaderiv: Option<GlProc>,
    pub get_program_info_log: Option<GlProc>,
    pub get_shader_info_log: Option<GlProc>,
    pub get_shader_source: Option<GlProc>,

    // Shader variables commands
    pub get_uniform_location: Option<GlProc>,
    pub get_attrib_location: Option<GlProc>,
    pub vertex_attrib_pointer: Option<GlProc>,
    pub enable_vertex_attrib_array: Option<GlProc>,
    pub uniform_matrix4fv: Option<GlProc>,
    pub uniform_matrix3fv: Option<GlProc>,
    pub uniform_matrix2fv: Option<GlProc>,
    pub uniform4fv: Option<GlProc>,
    pub uniform3fv: Option<GlProc>,
    pub uniform2fv: Option<GlProc>,
    pub uniform1fv: Option<GlProc>,
    pub uniform4f: Option<GlProc>,
    pub uniform3f: Option<GlProc>,
    pub uniform2f: Option<GlProc>,
    pub uniform1f: Option<GlProc>,
    pub uniform1i: Option<GlProc>,

    // Program commands
    pub create_program: Option<GlProc>,
    pub link_program: Option<GlProc>,
    pub use_program: Option<GlProc>,
    pub delete_program: Option<GlProc>,
    pub get_attached_shaders: Option<GlProc>,

    // Texture commands
    pub active_texture: Option<GlProc>,

    // Buffers commands
    pub gen_buffers: Option<GlProc>,
    pub bind_buffer: Option<GlProc>,
    pub buffer_data: Option<GlProc>,
    pub delete_buffers: Option<GlProc>,

    // Vertex arrays commands
    pub gen_vertex_arrays: Option<GlProc>,
    pub bind_vertex_array: Option<GlProc>,
    pub delete_vertex_arrays: Option<GlProc>,

    // Framebuffers commands
    pub get_framebuffer_attachment_parameteriv: Option<GlProc>,
    pub gen_framebuffers: Option<GlProc>,
    pub delete_framebuffers: Option<GlProc>,
    pub bind_framebuffer: Option<GlProc>,
    pub framebuffer_texture_2d: Option<GlProc>,
    pub check_framebuffer_status: Option<GlProc>,
    pub gen_renderbuffers: Option<GlProc>,
    pub delete_renderbuffers: Option<GlProc>,
    pub bind_renderbuffer: Option<GlProc>,
    pub renderbuffer_storage_multisample: Option<GlProc>,
    pub framebuffer_renderbuffer: Option<GlProc>,
    pub blit_framebuffer: Option<GlProc>,

    pub read_pixels: Option<GlProc>,

    // Commands used for PBO and/or Persistent mapping
    pub buffer_sub_data: Option<GlProc>,
    pub buffer_storage: Option<GlProc>,
    pub map_buffer_range: Option<GlProc>,
    pub flush_mapped_buffer_range: Option<GlProc>,
    pub map_buffer: Option<GlProc>,
    pub unmap_buffer: Option<GlProc>,
    pub fence_sync: Option<GlProc>,
    pub delete_sync: Option<GlProc>,
    pub client_wait_sync: Option<GlProc>,
}

/// Extension query virtual table (`struct vlc_gl_extension_vt` from `gl_util.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcGlExtensionVt {
    pub get_string: Option<GlProc>,
    pub get_stringi: Option<GlProc>,
    pub get_integerv: Option<GlProc>,
    pub get_error: Option<GlProc>,
}

/// Backend operations implemented by a VLC OpenGL context (`vlc_gl_operations`).
pub trait VlcGlOps {
    fn get_proc_address(&self, name: &str) -> Option<GlProc>;
    fn gl_get_integerv(&mut self, pname: GLenum) -> Option<GLint>;
    fn gl_get_string(&self, name: GLenum) -> Option<String>;
    fn gl_get_stringi(&self, name: GLenum, index: GLuint) -> Option<String>;
    fn gl_get_error(&mut self) -> GLenum;
}

/// VLC OpenGL context descriptor (`vlc_gl_t` subset needed by `gl_api.c`).
pub struct VlcGl<'a> {
    pub api_type: VlcGlApiType,
    pub have_gl_core_symbols: bool,
    pub ops: &'a mut dyn VlcGlOps,
    pub error_logs: Vec<String>,
}

impl<'a> VlcGl<'a> {
    pub fn new(api_type: VlcGlApiType, ops: &'a mut dyn VlcGlOps) -> Self {
        Self {
            api_type,
            have_gl_core_symbols: false,
            ops,
            error_logs: Vec::new(),
        }
    }

    pub fn with_core_symbols(
        api_type: VlcGlApiType,
        have_gl_core_symbols: bool,
        ops: &'a mut dyn VlcGlOps,
    ) -> Self {
        Self {
            api_type,
            have_gl_core_symbols,
            ops,
            error_logs: Vec::new(),
        }
    }

    /// Equivalent to `vlc_gl_GetProcAddress(gl, name)`.
    pub fn get_proc_address(&self, name: &str) -> Option<GlProc> {
        self.ops.get_proc_address(name)
    }

    fn log_err(&mut self, msg: String) {
        self.error_logs.push(msg);
    }
}

/// Initialized OpenGL API capabilities and virtual table (`struct vlc_gl_api`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcGlApi {
    pub vt: OpenGlVtable,
    /// Highest GLSL version supported by the API (e.g. `100`, `120`, `300`, `460`).
    pub glsl_version: i32,
    /// True if the current API is OpenGL ES.
    pub is_gles: bool,
    /// Multisampling support for anti-aliasing.
    pub supports_multisample: bool,
    /// `sampler3D` feature and syntax support.
    pub supports_sampler3d: bool,
}

/// OpenGL ES 2.0 vertex array generation stub (`StubGenVertexArrays`).
///
/// OpenGL ES 2.0 only uses the default vertex array; generating more than one
/// indicates unsupported usage.
pub fn stub_gen_vertex_arrays(n: GLsizei, arrays: &mut [GLuint]) {
    assert_eq!(n, 1);
    assert!(!arrays.is_empty());
    arrays[0] = 0;
}

/// OpenGL ES 2.0 vertex array bind stub (`StubBindVertexArray`).
pub fn stub_bind_vertex_array(_id: GLuint) {}

/// OpenGL ES 2.0 vertex array deletion stub (`StubDeleteVertexArrays`).
pub fn stub_delete_vertex_arrays(_n: GLsizei, _arrays: &[GLuint]) {}

/// Map an OpenGL error code to its symbolic name (matching `GL_ASSERT_NOERROR`).
pub const fn gl_error_name(err: GLenum) -> &'static str {
    match err {
        GL_NO_ERROR => "GL_NO_ERROR",
        GL_INVALID_ENUM => "GL_INVALID_ENUM",
        GL_INVALID_VALUE => "GL_INVALID_VALUE",
        GL_INVALID_OPERATION => "GL_INVALID_OPERATION",
        GL_INVALID_FRAMEBUFFER_OPERATION => "GL_INVALID_FRAMEBUFFER_OPERATION",
        GL_OUT_OF_MEMORY => "GL_OUT_OF_MEMORY",
        _ => "GL_UNKNOWN_ERROR",
    }
}

/// Assert in debug builds that no OpenGL error is pending (`GL_ASSERT_NOERROR`).
pub fn gl_assert_noerror(ops: &mut dyn VlcGlOps) {
    #[cfg(debug_assertions)]
    {
        let gl_error = ops.gl_get_error();
        assert_eq!(
            gl_error,
            GL_NO_ERROR,
            "unexpected OpenGL error: {}",
            gl_error_name(gl_error)
        );
    }
    #[cfg(not(debug_assertions))]
    let _ = ops;
}

/// Parse `"%d.%d"` from a `GL_SHADING_LANGUAGE_VERSION` string, returning `major * 100 + minor`.
///
/// Mirrors `sscanf(glsl_version, "%d.%d", &major, &minor) == 2`.
pub fn parse_glsl_version(glsl_version: &str) -> Option<i32> {
    let s = glsl_version.trim_start();
    let (major, rest) = parse_signed_int_prefix(s)?;
    let rest = rest.strip_prefix('.')?;
    let rest = rest.trim_start();
    let (minor, _) = parse_signed_int_prefix(rest)?;
    major.checked_mul(100)?.checked_add(minor)
}

fn parse_signed_int_prefix(s: &str) -> Option<(i32, &str)> {
    let bytes = s.as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut idx = 0usize;
    if bytes[0] == b'+' || bytes[0] == b'-' {
        idx = 1;
    }
    let digit_start = idx;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        idx += 1;
    }
    if idx == digit_start {
        return None;
    }
    let val = s[..idx].parse::<i32>().ok()?;
    Some((val, &s[idx..]))
}

/// Space-delimited token check (`vlc_gl_StrHasToken` from `vlc_opengl.h`).
pub fn vlc_gl_str_has_token(apis: &str, api: &str) -> bool {
    if api.is_empty() {
        return false;
    }
    apis.split(' ').any(|token| token == api)
}

/// Query OpenGL major version with GL 2.x error fallback (`vlc_gl_GetVersionMajor` in `gl_util.h`).
pub fn vlc_gl_get_version_major(ops: &mut dyn VlcGlOps) -> u32 {
    let mut version = ops.gl_get_integerv(GL_MAJOR_VERSION).unwrap_or(0);
    let mut error = ops.gl_get_error();

    if error != GL_NO_ERROR {
        version = 2;
    }

    for _ in 0..MAX_ERROR_DRAIN_ITERATIONS {
        if error == GL_NO_ERROR {
            break;
        }
        error = ops.gl_get_error();
    }

    version.max(0) as u32
}

/// Populate extension query functions (`vlc_gl_LoadExtensionFunctions` in `gl_util.h`).
pub fn vlc_gl_load_extension_functions(gl: &mut VlcGl<'_>, vt: &mut VlcGlExtensionVt) {
    vt.get_string = gl.get_proc_address("glGetString");
    vt.get_integerv = gl.get_proc_address("glGetIntegerv");
    vt.get_error = gl.get_proc_address("glGetError");
    vt.get_stringi = None;

    let version = vlc_gl_get_version_major(gl.ops);
    if version >= 3 {
        vt.get_stringi = gl.get_proc_address("glGetStringi");
    }
}

/// Check whether an OpenGL extension is advertised (`vlc_gl_HasExtension` in `gl_util.h`).
pub fn vlc_gl_has_extension(ops: &mut dyn VlcGlOps, vt: &VlcGlExtensionVt, name: &str) -> bool {
    if vt.get_stringi.is_none() {
        let Some(extensions) = ops.gl_get_string(GL_EXTENSIONS) else {
            return false;
        };
        return vlc_gl_str_has_token(&extensions, name);
    }

    let count = ops.gl_get_integerv(GL_NUM_EXTENSIONS).unwrap_or(0);
    if count <= 0 {
        return false;
    }
    for i in 0..(count as GLuint) {
        if ops.gl_get_stringi(GL_EXTENSIONS, i).as_deref() == Some(name) {
            return true;
        }
    }
    false
}

fn get_proc_addr_ext(
    gl: &mut VlcGl<'_>,
    name: &str,
    critical: bool,
) -> VlcResult<Option<GlProc>> {
    let symbol = format!("gl{name}");
    let proc_entry = gl.get_proc_address(&symbol);
    if proc_entry.is_none() && critical {
        let msg = format!("{symbol} symbol not found, bailing out");
        gl.log_err(msg.clone());
        return Err(VlcError::Generic(msg));
    }
    Ok(proc_entry)
}

fn get_proc_addr_core(gl: &mut VlcGl<'_>, name: &str) -> VlcResult<Option<GlProc>> {
    if gl.have_gl_core_symbols {
        Ok(Some(GlProc::core(format!("gl{name}"))))
    } else {
        get_proc_addr_ext(gl, name, true)
    }
}

fn get_proc_addr(gl: &mut VlcGl<'_>, name: &str) -> VlcResult<Option<GlProc>> {
    if gl.api_type == VlcGlApiType::VlcOpenglEs2 {
        get_proc_addr_core(gl, name)
    } else {
        get_proc_addr_ext(gl, name, true)
    }
}

fn get_proc_addr_core_gl(gl: &mut VlcGl<'_>, name: &str) -> VlcResult<Option<GlProc>> {
    if gl.api_type == VlcGlApiType::VlcOpenglEs2 {
        get_proc_addr_ext(gl, name, false)
    } else {
        get_proc_addr_core(gl, name)
    }
}

fn get_proc_addr_optional(gl: &mut VlcGl<'_>, name: &str) -> VlcResult<Option<GlProc>> {
    get_proc_addr_ext(gl, name, false)
}

/// Initialize the OpenGL API vtable and capability flags (`vlc_gl_api_Init`).
pub fn vlc_gl_api_init(api: &mut VlcGlApi, gl: &mut VlcGl<'_>) -> VlcResult<()> {
    *api = VlcGlApi::default();

    // Core GL / GLES symbols
    api.vt.bind_texture = get_proc_addr_core(gl, "BindTexture")?;
    api.vt.blend_func = get_proc_addr_core(gl, "BlendFunc")?;
    api.vt.clear = get_proc_addr_core(gl, "Clear")?;
    api.vt.clear_color = get_proc_addr_core(gl, "ClearColor")?;
    api.vt.delete_textures = get_proc_addr_core(gl, "DeleteTextures")?;
    api.vt.depth_mask = get_proc_addr_core(gl, "DepthMask")?;
    api.vt.disable = get_proc_addr_core(gl, "Disable")?;
    api.vt.draw_arrays = get_proc_addr_core(gl, "DrawArrays")?;
    api.vt.draw_elements = get_proc_addr_core(gl, "DrawElements")?;
    api.vt.enable = get_proc_addr_core(gl, "Enable")?;
    api.vt.finish = get_proc_addr_core(gl, "Finish")?;
    api.vt.flush = get_proc_addr_core(gl, "Flush")?;
    api.vt.gen_textures = get_proc_addr_core(gl, "GenTextures")?;
    api.vt.get_error = get_proc_addr_core(gl, "GetError")?;
    api.vt.get_integerv = get_proc_addr_core(gl, "GetIntegerv")?;
    api.vt.get_string = get_proc_addr_core(gl, "GetString")?;
    api.vt.pixel_storei = get_proc_addr_core(gl, "PixelStorei")?;
    api.vt.tex_image_2d = get_proc_addr_core(gl, "TexImage2D")?;
    api.vt.tex_parameterf = get_proc_addr_core(gl, "TexParameterf")?;
    api.vt.tex_parameteri = get_proc_addr_core(gl, "TexParameteri")?;
    api.vt.tex_sub_image_2d = get_proc_addr_core(gl, "TexSubImage2D")?;
    api.vt.viewport = get_proc_addr_core(gl, "Viewport")?;

    // GL-only core functions (optional for GLES)
    api.vt.get_tex_level_parameteriv = get_proc_addr_core_gl(gl, "GetTexLevelParameteriv")?;
    api.vt.tex_envf = get_proc_addr_core_gl(gl, "TexEnvf")?;

    // Shaders & shader introspection
    api.vt.create_shader = get_proc_addr(gl, "CreateShader")?;
    api.vt.shader_source = get_proc_addr(gl, "ShaderSource")?;
    api.vt.compile_shader = get_proc_addr(gl, "CompileShader")?;
    api.vt.attach_shader = get_proc_addr(gl, "AttachShader")?;
    api.vt.delete_shader = get_proc_addr(gl, "DeleteShader")?;

    api.vt.get_programiv = get_proc_addr(gl, "GetProgramiv")?;
    api.vt.get_shaderiv = get_proc_addr(gl, "GetShaderiv")?;
    api.vt.get_program_info_log = get_proc_addr(gl, "GetProgramInfoLog")?;
    api.vt.get_attached_shaders = get_proc_addr_ext(gl, "GetAttachedShaders", true)?;
    api.vt.get_shader_info_log = get_proc_addr(gl, "GetShaderInfoLog")?;
    api.vt.get_shader_source = get_proc_addr(gl, "GetShaderSource")?;

    // Uniforms & vertex attributes
    api.vt.get_uniform_location = get_proc_addr(gl, "GetUniformLocation")?;
    api.vt.get_attrib_location = get_proc_addr(gl, "GetAttribLocation")?;
    api.vt.vertex_attrib_pointer = get_proc_addr(gl, "VertexAttribPointer")?;
    api.vt.enable_vertex_attrib_array = get_proc_addr(gl, "EnableVertexAttribArray")?;
    api.vt.uniform_matrix4fv = get_proc_addr(gl, "UniformMatrix4fv")?;
    api.vt.uniform_matrix3fv = get_proc_addr(gl, "UniformMatrix3fv")?;
    api.vt.uniform_matrix2fv = get_proc_addr(gl, "UniformMatrix2fv")?;
    api.vt.uniform4fv = get_proc_addr(gl, "Uniform4fv")?;
    api.vt.uniform3fv = get_proc_addr(gl, "Uniform3fv")?;
    api.vt.uniform2fv = get_proc_addr(gl, "Uniform2fv")?;
    api.vt.uniform1fv = get_proc_addr(gl, "Uniform1fv")?;
    api.vt.uniform4f = get_proc_addr(gl, "Uniform4f")?;
    api.vt.uniform3f = get_proc_addr(gl, "Uniform3f")?;
    api.vt.uniform2f = get_proc_addr(gl, "Uniform2f")?;
    api.vt.uniform1f = get_proc_addr(gl, "Uniform1f")?;
    api.vt.uniform1i = get_proc_addr(gl, "Uniform1i")?;

    // Programs
    api.vt.create_program = get_proc_addr(gl, "CreateProgram")?;
    api.vt.link_program = get_proc_addr(gl, "LinkProgram")?;
    api.vt.use_program = get_proc_addr(gl, "UseProgram")?;
    api.vt.delete_program = get_proc_addr(gl, "DeleteProgram")?;

    // Textures & Buffers
    api.vt.active_texture = get_proc_addr(gl, "ActiveTexture")?;

    api.vt.gen_buffers = get_proc_addr(gl, "GenBuffers")?;
    api.vt.bind_buffer = get_proc_addr(gl, "BindBuffer")?;
    api.vt.buffer_data = get_proc_addr(gl, "BufferData")?;
    api.vt.delete_buffers = get_proc_addr(gl, "DeleteBuffers")?;

    // Optional GL 3+ functions
    api.vt.get_framebuffer_attachment_parameteriv =
        get_proc_addr_optional(gl, "GetFramebufferAttachmentParameteriv")?;
    api.vt.gen_framebuffers = get_proc_addr_optional(gl, "GenFramebuffers")?;
    api.vt.delete_framebuffers = get_proc_addr_optional(gl, "DeleteFramebuffers")?;
    api.vt.bind_framebuffer = get_proc_addr_optional(gl, "BindFramebuffer")?;
    api.vt.framebuffer_texture_2d = get_proc_addr_optional(gl, "FramebufferTexture2D")?;
    api.vt.check_framebuffer_status = get_proc_addr_optional(gl, "CheckFramebufferStatus")?;
    api.vt.gen_renderbuffers = get_proc_addr_optional(gl, "GenRenderbuffers")?;
    api.vt.delete_renderbuffers = get_proc_addr_optional(gl, "DeleteRenderbuffers")?;
    api.vt.bind_renderbuffer = get_proc_addr_optional(gl, "BindRenderbuffer")?;
    api.vt.renderbuffer_storage_multisample =
        get_proc_addr_optional(gl, "RenderbufferStorageMultisample")?;
    api.vt.framebuffer_renderbuffer = get_proc_addr_optional(gl, "FramebufferRenderbuffer")?;
    api.vt.blit_framebuffer = get_proc_addr_optional(gl, "BlitFramebuffer")?;

    api.vt.read_pixels = get_proc_addr_optional(gl, "ReadPixels")?;

    api.vt.buffer_sub_data = get_proc_addr_optional(gl, "BufferSubData")?;
    api.vt.buffer_storage = get_proc_addr_optional(gl, "BufferStorage")?;
    api.vt.map_buffer_range = get_proc_addr_optional(gl, "MapBufferRange")?;
    api.vt.flush_mapped_buffer_range = get_proc_addr_optional(gl, "FlushMappedBufferRange")?;
    api.vt.map_buffer = get_proc_addr_optional(gl, "MapBuffer")?;
    api.vt.unmap_buffer = get_proc_addr_optional(gl, "UnmapBuffer")?;
    api.vt.fence_sync = get_proc_addr_optional(gl, "FenceSync")?;
    api.vt.delete_sync = get_proc_addr_optional(gl, "DeleteSync")?;
    api.vt.client_wait_sync = get_proc_addr_optional(gl, "ClientWaitSync")?;

    gl_assert_noerror(gl.ops);
    let version = gl.ops.gl_get_integerv(GL_MAJOR_VERSION).unwrap_or(0);
    let glsl_version = gl.ops.gl_get_string(GL_SHADING_LANGUAGE_VERSION);
    let mut error = gl.ops.gl_get_error();

    if let Some(ref version_str) = glsl_version {
        if let Some(parsed) = parse_glsl_version(version_str) {
            api.glsl_version = parsed;
        }
    }

    // OpenGL >= 3.0 / OpenGL ES >= 3.0 support glRenderbufferStorageMultisample.
    api.supports_multisample = version >= 3 && error == GL_NO_ERROR;

    // Drain the errors before continuing.
    for _ in 0..MAX_ERROR_DRAIN_ITERATIONS {
        if error == GL_NO_ERROR {
            break;
        }
        error = gl.ops.gl_get_error();
    }

    let mut extension_vt = VlcGlExtensionVt::default();
    vlc_gl_load_extension_functions(gl, &mut extension_vt);

    if gl.api_type == VlcGlApiType::VlcOpenglEs2 {
        api.is_gles = true;
        // OpenGL ES 2 includes support for non-power of 2 textures by specification
        // so checks for extensions are bound to fail. Check for OpenGL ES version instead.
        if api.glsl_version == 0 {
            api.glsl_version = if version >= 3 { 300 } else { 100 };
        }
    } else {
        api.is_gles = false;
        if api.glsl_version == 0 {
            api.glsl_version = 120;
        }
    }

    if api.is_gles {
        if api.glsl_version < 300 {
            api.supports_sampler3d =
                vlc_gl_has_extension(gl.ops, &extension_vt, GL_OES_TEXTURE_3D_EXT);
        } else {
            api.supports_sampler3d = true;
        }
    } else {
        api.supports_sampler3d = false;
    }

    // OpenGL 3.0+ / OpenGL ES 3.0+ provide VAO functions; OpenGL 2 / GLES 2 use stubs.
    if version >= 3 {
        api.vt.gen_vertex_arrays = get_proc_addr(gl, "GenVertexArrays")?;
        api.vt.bind_vertex_array = get_proc_addr(gl, "BindVertexArray")?;
        api.vt.delete_vertex_arrays = get_proc_addr(gl, "DeleteVertexArrays")?;
    } else {
        api.vt.gen_vertex_arrays = Some(GlProc::stub("StubGenVertexArrays"));
        api.vt.bind_vertex_array = Some(GlProc::stub("StubBindVertexArray"));
        api.vt.delete_vertex_arrays = Some(GlProc::stub("StubDeleteVertexArrays"));
    }

    Ok(())
}

/// Helper returning all mandatory symbol names for a given `VlcGlApiType` (without `gl` prefix).
pub fn required_symbol_names(api_type: VlcGlApiType) -> HashSet<&'static str> {
    let mut set = HashSet::from([
        "BindTexture",
        "BlendFunc",
        "Clear",
        "ClearColor",
        "DeleteTextures",
        "DepthMask",
        "Disable",
        "DrawArrays",
        "DrawElements",
        "Enable",
        "Finish",
        "Flush",
        "GenTextures",
        "GetError",
        "GetIntegerv",
        "GetString",
        "PixelStorei",
        "TexImage2D",
        "TexParameterf",
        "TexParameteri",
        "TexSubImage2D",
        "Viewport",
        "CreateShader",
        "ShaderSource",
        "CompileShader",
        "AttachShader",
        "DeleteShader",
        "GetProgramiv",
        "GetShaderiv",
        "GetProgramInfoLog",
        "GetAttachedShaders",
        "GetShaderInfoLog",
        "GetShaderSource",
        "GetUniformLocation",
        "GetAttribLocation",
        "VertexAttribPointer",
        "EnableVertexAttribArray",
        "UniformMatrix4fv",
        "UniformMatrix3fv",
        "UniformMatrix2fv",
        "Uniform4fv",
        "Uniform3fv",
        "Uniform2fv",
        "Uniform1fv",
        "Uniform4f",
        "Uniform3f",
        "Uniform2f",
        "Uniform1f",
        "Uniform1i",
        "CreateProgram",
        "LinkProgram",
        "UseProgram",
        "DeleteProgram",
        "ActiveTexture",
        "GenBuffers",
        "BindBuffer",
        "BufferData",
        "DeleteBuffers",
    ]);
    if api_type == VlcGlApiType::VlcOpengl {
        set.insert("GetTexLevelParameteriv");
        set.insert("TexEnvf");
    }
    set
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockGlOps {
        major_version: Option<GLint>,
        glsl_version: Option<String>,
        extensions: Vec<String>,
        available_symbols: HashSet<String>,
        error_queue: VecDeque<GLenum>,
        fail_major_version_query: bool,
    }

    impl MockGlOps {
        fn new_desktop(major: GLint, glsl: &str) -> Self {
            let mut available = HashSet::new();
            for sym in required_symbol_names(VlcGlApiType::VlcOpengl) {
                available.insert(format!("gl{sym}"));
            }
            for sym in [
                "GenVertexArrays",
                "BindVertexArray",
                "DeleteVertexArrays",
                "GetStringi",
            ] {
                available.insert(format!("gl{sym}"));
            }
            Self {
                major_version: Some(major),
                glsl_version: Some(glsl.to_string()),
                extensions: Vec::new(),
                available_symbols: available,
                error_queue: VecDeque::new(),
                fail_major_version_query: false,
            }
        }

        fn new_gles2(glsl: &str, extensions: &[&str]) -> Self {
            let mut available = HashSet::new();
            for sym in required_symbol_names(VlcGlApiType::VlcOpenglEs2) {
                available.insert(format!("gl{sym}"));
            }
            Self {
                major_version: None,
                glsl_version: Some(glsl.to_string()),
                extensions: extensions.iter().map(|s| (*s).to_string()).collect(),
                available_symbols: available,
                error_queue: VecDeque::new(),
                fail_major_version_query: true,
            }
        }
    }

    impl VlcGlOps for MockGlOps {
        fn get_proc_address(&self, name: &str) -> Option<GlProc> {
            self.available_symbols
                .contains(name)
                .then(|| GlProc::external(name))
        }

        fn gl_get_integerv(&mut self, pname: GLenum) -> Option<GLint> {
            match pname {
                GL_MAJOR_VERSION => {
                    if self.fail_major_version_query {
                        self.error_queue.push_back(GL_INVALID_ENUM);
                        None
                    } else {
                        self.major_version
                    }
                }
                GL_NUM_EXTENSIONS => Some(self.extensions.len() as GLint),
                _ => None,
            }
        }

        fn gl_get_string(&self, name: GLenum) -> Option<String> {
            match name {
                GL_SHADING_LANGUAGE_VERSION => self.glsl_version.clone(),
                GL_EXTENSIONS => Some(self.extensions.join(" ")),
                _ => None,
            }
        }

        fn gl_get_stringi(&self, name: GLenum, index: GLuint) -> Option<String> {
            if name == GL_EXTENSIONS {
                self.extensions.get(index as usize).cloned()
            } else {
                None
            }
        }

        fn gl_get_error(&mut self) -> GLenum {
            self.error_queue.pop_front().unwrap_or(GL_NO_ERROR)
        }
    }

    #[test]
    fn glsl_version_parsing_and_extension_tokens() {
        assert_eq!(parse_glsl_version("4.60 NVIDIA"), Some(460));
        assert_eq!(parse_glsl_version("1.20"), Some(120));
        assert_eq!(parse_glsl_version("OpenGL ES GLSL ES 3.20"), None);
        assert_eq!(parse_glsl_version(""), None);

        let exts = "GL_EXT_bgra  GL_OES_texture_3D GL_OES_EGL_image";
        assert!(vlc_gl_str_has_token(exts, "GL_OES_texture_3D"));
        assert!(!vlc_gl_str_has_token(exts, "GL_OES_texture"));
        assert!(!vlc_gl_str_has_token(exts, ""));
    }

    #[test]
    fn desktop_opengl4_initializes_non_gles_with_vao_and_multisample() {
        let mut ops = MockGlOps::new_desktop(4, "4.60 NVIDIA");
        let mut gl = VlcGl::new(VlcGlApiType::VlcOpengl, &mut ops);
        let mut api = VlcGlApi::default();

        vlc_gl_api_init(&mut api, &mut gl).expect("OpenGL 4 init should succeed");

        assert!(!api.is_gles);
        assert_eq!(api.glsl_version, 460);
        assert!(api.supports_multisample);
        assert!(!api.supports_sampler3d);

        let vao = api.vt.gen_vertex_arrays.as_ref().expect("VAO symbol present");
        assert!(!vao.is_stub);
        assert_eq!(vao.symbol, "glGenVertexArrays");
    }

    #[test]
    fn gles2_drains_major_version_error_detects_sampler3d_and_installs_vao_stubs() {
        let mut ops = MockGlOps::new_gles2(
            "OpenGL ES GLSL ES 1.00",
            &["GL_EXT_unpack_subimage", "GL_OES_texture_3D"],
        );
        let mut gl = VlcGl::new(VlcGlApiType::VlcOpenglEs2, &mut ops);
        let mut api = VlcGlApi::default();

        vlc_gl_api_init(&mut api, &mut gl).expect("GLES 2 init should succeed");

        assert!(api.is_gles);
        assert_eq!(api.glsl_version, 100);
        assert!(!api.supports_multisample);
        assert!(api.supports_sampler3d);
        assert_eq!(gl.ops.gl_get_error(), GL_NO_ERROR);

        let gen_vao = api.vt.gen_vertex_arrays.as_ref().expect("VAO stub present");
        assert!(gen_vao.is_stub);

        let mut arrays = [42u32; 1];
        stub_gen_vertex_arrays(1, &mut arrays);
        assert_eq!(arrays[0], 0);
        stub_bind_vertex_array(0);
        stub_delete_vertex_arrays(1, &arrays);
    }

    #[test]
    fn gles3_enables_sampler3d_and_missing_critical_symbol_errors() {
        let mut ops = MockGlOps::new_gles2("OpenGL ES GLSL ES 3.00", &[]);
        ops.fail_major_version_query = false;
        ops.major_version = Some(3);
        ops.available_symbols.insert("glGenVertexArrays".into());
        ops.available_symbols.insert("glBindVertexArray".into());
        ops.available_symbols.insert("glDeleteVertexArrays".into());
        ops.available_symbols.insert("glGetStringi".into());

        let mut gl = VlcGl::new(VlcGlApiType::VlcOpenglEs2, &mut ops);
        let mut api = VlcGlApi::default();
        vlc_gl_api_init(&mut api, &mut gl).expect("GLES 3 init should succeed");
        assert!(api.is_gles);
        assert_eq!(api.glsl_version, 300);
        assert!(api.supports_multisample);
        assert!(api.supports_sampler3d);

        // Missing glGetAttachedShaders must bail out even with core symbols enabled.
        let mut missing_ops = MockGlOps::new_gles2("OpenGL ES GLSL ES 3.00", &[]);
        missing_ops.available_symbols.remove("glGetAttachedShaders");
        let mut missing_gl =
            VlcGl::with_core_symbols(VlcGlApiType::VlcOpenglEs2, true, &mut missing_ops);
        let mut missing_api = VlcGlApi::default();
        let err = vlc_gl_api_init(&mut missing_api, &mut missing_gl).unwrap_err();
        assert!(matches!(err, VlcError::Generic(ref m) if m.contains("glGetAttachedShaders")));
    }
}
