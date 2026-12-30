//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/gl_api.h`.
//!
//! Original C header: OpenGL / OpenGL ES API vtable & capability descriptor
//! (`struct vlc_gl_api`, `vlc_gl_api_Init`).
//! Copyright (C) 2020 VLC authors and VideoLAN
//! Copyright (C) 2020 Videolabs
//! Licensed under LGPL-2.1-or-later (compatible with GPL-2.0-or-later).

use std::fmt;

use crate::prelude::*;

/// OpenGL `GL_NO_ERROR`.
pub const GL_NO_ERROR: u32 = 0;
/// OpenGL `GL_INVALID_ENUM`.
pub const GL_INVALID_ENUM: u32 = 0x0500;
/// OpenGL `GL_INVALID_VALUE`.
pub const GL_INVALID_VALUE: u32 = 0x0501;
/// OpenGL `GL_INVALID_OPERATION`.
pub const GL_INVALID_OPERATION: u32 = 0x0502;
/// OpenGL `GL_OUT_OF_MEMORY`.
pub const GL_OUT_OF_MEMORY: u32 = 0x0505;
/// OpenGL `GL_INVALID_FRAMEBUFFER_OPERATION`.
pub const GL_INVALID_FRAMEBUFFER_OPERATION: u32 = 0x0506;

/// OpenGL `GL_EXTENSIONS` query enum.
pub const GL_EXTENSIONS: u32 = 0x1F03;
/// OpenGL `GL_MAJOR_VERSION` query enum.
pub const GL_MAJOR_VERSION: u32 = 0x821B;
/// OpenGL `GL_MINOR_VERSION` query enum.
pub const GL_MINOR_VERSION: u32 = 0x821C;
/// OpenGL `GL_NUM_EXTENSIONS` query enum.
pub const GL_NUM_EXTENSIONS: u32 = 0x821D;
/// OpenGL `GL_SHADING_LANGUAGE_VERSION` query enum.
pub const GL_SHADING_LANGUAGE_VERSION: u32 = 0x8B8C;

/// OpenGL API type (`enum vlc_gl_api_type` from `include/vlc_opengl.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcGlApiType {
    /// Desktop OpenGL (`VLC_OPENGL`).
    #[default]
    OpenGl,
    /// OpenGL ES 2+ (`VLC_OPENGL_ES2`).
    OpenGlEs2,
}

/// Decoded OpenGL error status (`GLenum` from `glGetError()`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum GlError {
    #[default]
    NoError,
    InvalidEnum,
    InvalidValue,
    InvalidOperation,
    InvalidFramebufferOperation,
    OutOfMemory,
    Unknown(u32),
}

impl GlError {
    /// Converts a raw `GLenum` error code into a typed `GlError`.
    pub const fn from_raw(code: u32) -> Self {
        match code {
            GL_NO_ERROR => Self::NoError,
            GL_INVALID_ENUM => Self::InvalidEnum,
            GL_INVALID_VALUE => Self::InvalidValue,
            GL_INVALID_OPERATION => Self::InvalidOperation,
            GL_INVALID_FRAMEBUFFER_OPERATION => Self::InvalidFramebufferOperation,
            GL_OUT_OF_MEMORY => Self::OutOfMemory,
            other => Self::Unknown(other),
        }
    }

    /// Returns the raw `GLenum` error code.
    pub const fn to_raw(self) -> u32 {
        match self {
            Self::NoError => GL_NO_ERROR,
            Self::InvalidEnum => GL_INVALID_ENUM,
            Self::InvalidValue => GL_INVALID_VALUE,
            Self::InvalidOperation => GL_INVALID_OPERATION,
            Self::InvalidFramebufferOperation => GL_INVALID_FRAMEBUFFER_OPERATION,
            Self::OutOfMemory => GL_OUT_OF_MEMORY,
            Self::Unknown(code) => code,
        }
    }

    /// Returns `true` when `self` represents `GL_NO_ERROR`.
    pub const fn is_ok(self) -> bool {
        matches!(self, Self::NoError)
    }
}

impl fmt::Display for GlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoError => write!(f, "GL_NO_ERROR"),
            Self::InvalidEnum => write!(f, "GL_INVALID_ENUM"),
            Self::InvalidValue => write!(f, "GL_INVALID_VALUE"),
            Self::InvalidOperation => write!(f, "GL_INVALID_OPERATION"),
            Self::InvalidFramebufferOperation => write!(f, "GL_INVALID_FRAMEBUFFER_OPERATION"),
            Self::OutOfMemory => write!(f, "GL_OUT_OF_MEMORY"),
            Self::Unknown(code) => write!(f, "GL_UNKNOWN_ERROR(0x{code:04x})"),
        }
    }
}

/// Binding state of an entry in `OpenGlVtable` (`opengl_vtable_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum GlProcSlot {
    /// Function pointer is null / unavailable.
    #[default]
    Unbound,
    /// Bound to a native OpenGL / OpenGL ES symbol resolved via `vlc_gl_GetProcAddress`.
    Native(&'static str),
    /// Bound to an internal compatibility stub (e.g., `StubGenVertexArrays` for GL < 3.0).
    Stub(&'static str),
}

impl GlProcSlot {
    /// Returns `true` if the slot is bound to either a native symbol or a stub.
    pub const fn is_bound(self) -> bool {
        !matches!(self, Self::Unbound)
    }

    /// Returns `true` if the slot is bound to a native GL symbol.
    pub const fn is_native(self) -> bool {
        matches!(self, Self::Native(_))
    }

    /// Returns `true` if the slot uses a compatibility stub.
    pub const fn is_stub(self) -> bool {
        matches!(self, Self::Stub(_))
    }

    /// Returns the bound symbol or stub name, if any.
    pub const fn name(self) -> Option<&'static str> {
        match self {
            Self::Unbound => None,
            Self::Native(s) | Self::Stub(s) => Some(s),
        }
    }
}

/// OpenGL virtual function table (`opengl_vtable_t` from `gl_common.h`).
///
/// Tracks resolved core, shader, program, texture, buffer, vertex-array,
/// framebuffer, and PBO/sync procedures used by `struct vlc_gl_api`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OpenGlVtable {
    // GL / GLES core functions
    pub BindTexture: GlProcSlot,
    pub BlendFunc: GlProcSlot,
    pub ClearColor: GlProcSlot,
    pub Clear: GlProcSlot,
    pub DeleteTextures: GlProcSlot,
    pub DepthMask: GlProcSlot,
    pub Disable: GlProcSlot,
    pub DrawArrays: GlProcSlot,
    pub DrawElements: GlProcSlot,
    pub Enable: GlProcSlot,
    pub Finish: GlProcSlot,
    pub Flush: GlProcSlot,
    pub GenTextures: GlProcSlot,
    pub GetError: GlProcSlot,
    pub GetIntegerv: GlProcSlot,
    pub GetString: GlProcSlot,
    pub PixelStorei: GlProcSlot,
    pub TexImage2D: GlProcSlot,
    pub TexParameterf: GlProcSlot,
    pub TexParameteri: GlProcSlot,
    pub TexSubImage2D: GlProcSlot,
    pub Viewport: GlProcSlot,

    // GL-only core functions (optional / NULL for GLES2)
    pub GetTexLevelParameteriv: GlProcSlot,
    pub TexEnvf: GlProcSlot,

    // Shader commands
    pub CreateShader: GlProcSlot,
    pub ShaderSource: GlProcSlot,
    pub CompileShader: GlProcSlot,
    pub AttachShader: GlProcSlot,
    pub DeleteShader: GlProcSlot,

    // Shader log commands
    pub GetProgramiv: GlProcSlot,
    pub GetShaderiv: GlProcSlot,
    pub GetProgramInfoLog: GlProcSlot,
    pub GetShaderInfoLog: GlProcSlot,
    pub GetShaderSource: GlProcSlot,

    // Shader variable commands
    pub GetUniformLocation: GlProcSlot,
    pub GetAttribLocation: GlProcSlot,
    pub VertexAttribPointer: GlProcSlot,
    pub EnableVertexAttribArray: GlProcSlot,
    pub UniformMatrix4fv: GlProcSlot,
    pub UniformMatrix3fv: GlProcSlot,
    pub UniformMatrix2fv: GlProcSlot,
    pub Uniform4fv: GlProcSlot,
    pub Uniform3fv: GlProcSlot,
    pub Uniform2fv: GlProcSlot,
    pub Uniform1fv: GlProcSlot,
    pub Uniform4f: GlProcSlot,
    pub Uniform3f: GlProcSlot,
    pub Uniform2f: GlProcSlot,
    pub Uniform1f: GlProcSlot,
    pub Uniform1i: GlProcSlot,

    // Program commands
    pub CreateProgram: GlProcSlot,
    pub LinkProgram: GlProcSlot,
    pub UseProgram: GlProcSlot,
    pub DeleteProgram: GlProcSlot,
    pub GetAttachedShaders: GlProcSlot,

    // Texture commands
    pub ActiveTexture: GlProcSlot,

    // Buffer commands
    pub GenBuffers: GlProcSlot,
    pub BindBuffer: GlProcSlot,
    pub BufferData: GlProcSlot,
    pub DeleteBuffers: GlProcSlot,

    // Vertex array commands
    pub GenVertexArrays: GlProcSlot,
    pub BindVertexArray: GlProcSlot,
    pub DeleteVertexArrays: GlProcSlot,

    // Framebuffer commands
    pub GetFramebufferAttachmentParameteriv: GlProcSlot,
    pub GenFramebuffers: GlProcSlot,
    pub DeleteFramebuffers: GlProcSlot,
    pub BindFramebuffer: GlProcSlot,
    pub FramebufferTexture2D: GlProcSlot,
    pub CheckFramebufferStatus: GlProcSlot,
    pub GenRenderbuffers: GlProcSlot,
    pub DeleteRenderbuffers: GlProcSlot,
    pub BindRenderbuffer: GlProcSlot,
    pub RenderbufferStorageMultisample: GlProcSlot,
    pub FramebufferRenderbuffer: GlProcSlot,
    pub BlitFramebuffer: GlProcSlot,

    pub ReadPixels: GlProcSlot,

    // PBO and persistent mapping / sync commands (optional)
    pub BufferSubData: GlProcSlot,
    pub BufferStorage: GlProcSlot,
    pub MapBufferRange: GlProcSlot,
    pub FlushMappedBufferRange: GlProcSlot,
    pub MapBuffer: GlProcSlot,
    pub UnmapBuffer: GlProcSlot,
    pub FenceSync: GlProcSlot,
    pub DeleteSync: GlProcSlot,
    pub ClientWaitSync: GlProcSlot,
}

/// C-compatible type alias matching `opengl_vtable_t`.
pub type opengl_vtable_t = OpenGlVtable;

/// Abstraction over a `vlc_gl_t` context providing symbol lookup and GL queries.
pub trait VlcGlProvider {
    /// Returns the GL API flavor (`VLC_OPENGL` or `VLC_OPENGL_ES2`).
    fn api_type(&self) -> VlcGlApiType;

    /// Returns `true` if `vlc_gl_GetProcAddress(gl, symbol)` returns a non-null function pointer.
    fn has_proc_address(&self, symbol: &str) -> bool;

    /// Queries an integer parameter (`glGetIntegerv(pname, &val)`).
    fn get_integer(&self, pname: u32) -> i32;

    /// Queries a string parameter (`glGetString(name)`).
    fn get_string(&self, name: u32) -> Option<&str>;

    /// Queries an indexed string parameter (`glGetStringi(name, index)`).
    fn get_string_i(&self, name: u32, index: u32) -> Option<&str>;

    /// Pops and returns the next pending GL error (`glGetError()`).
    fn pop_error(&self) -> u32;
}

/// Pure-Rust representation of `struct vlc_gl_api` from `modules/video_output/opengl/gl_api.h`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcGlApi {
    /// OpenGL virtual table (`opengl_vtable_t vt`).
    pub vt: OpenGlVtable,

    /// Highest GLSL version supported by the API (e.g., `100`, `120`, `300`, `330`, `460`).
    pub glsl_version: i32,

    /// True if the current API is OpenGL ES, set by the caller/initializer.
    pub is_gles: bool,

    /// Multisampling support for anti-aliasing (OpenGL >= 3.0 or OpenGL ES >= 3.0).
    pub supports_multisample: bool,

    /// `sampler3D` feature and syntax support.
    pub supports_sampler3D: bool,
}

/// C-compatible type alias matching `struct vlc_gl_api`.
pub type vlc_gl_api = VlcGlApi;

impl VlcGlApi {
    /// Creates an empty, uninitialized `VlcGlApi` descriptor.
    pub fn new() -> Self {
        Self::default()
    }

    /// Initializes this `VlcGlApi` from a `VlcGlProvider` (`vlc_gl_api_Init`).
    pub fn init(&mut self, gl: &dyn VlcGlProvider) -> VlcResult<()> {
        vlc_gl_api_Init(self, gl)
    }

    /// Idiomatic snake_case accessor for `supports_sampler3D`.
    pub const fn supports_sampler_3d(&self) -> bool {
        self.supports_sampler3D
    }

    /// Returns `true` if `glsl_version` meets or exceeds `minimum_version`.
    pub const fn supports_glsl(&self, minimum_version: i32) -> bool {
        self.glsl_version >= minimum_version
    }

    /// Returns `true` if VAO commands are backed by the OpenGL 2 / GLES 2 default-VAO stubs.
    pub const fn uses_vao_stubs(&self) -> bool {
        self.vt.GenVertexArrays.is_stub()
            && self.vt.BindVertexArray.is_stub()
            && self.vt.DeleteVertexArrays.is_stub()
    }

    /// Pure-Rust equivalent of `StubGenVertexArrays(GLsizei n, GLuint *arrays)`.
    ///
    /// OpenGL ES 2.0 only supports the default vertex array (`0`), so generating
    /// more than one array is unsupported.
    pub fn stub_gen_vertex_arrays(n: usize) -> VlcResult<Vec<u32>> {
        if n != 1 {
            return Err(VlcError::Unsupported(format!(
                "OpenGL ES 2.0 VAO stub only supports n == 1, got {n}"
            )));
        }
        Ok(vec![0])
    }
}

/// Parses a `GL_SHADING_LANGUAGE_VERSION` string using VLC's `sscanf("%d.%d")` convention,
/// returning `major * 100 + minor`.
pub fn parse_glsl_version(version_str: &str) -> Option<i32> {
    let trimmed = version_str.trim_start();
    let dot_idx = trimmed.find('.')?;
    let major_str = &trimmed[..dot_idx];
    let major: i32 = major_str.parse().ok()?;

    let after_dot = &trimmed[dot_idx + 1..];
    let minor_len = after_dot
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(after_dot.len());
    if minor_len == 0 {
        return None;
    }
    let minor: i32 = after_dot[..minor_len].parse().ok()?;
    Some(major * 100 + minor)
}

/// Checks whether a space-delimited token list contains `token` (`vlc_gl_StrHasToken`).
pub fn vlc_gl_str_has_token(apis: &str, token: &str) -> bool {
    if token.is_empty() {
        return false;
    }
    apis.split(' ').any(|entry| entry == token)
}

/// Checks whether an OpenGL extension is advertised by `gl` (`vlc_gl_HasExtension`).
pub fn vlc_gl_has_extension(gl: &dyn VlcGlProvider, version_major: i32, name: &str) -> bool {
    let has_get_stringi = version_major >= 3 && gl.has_proc_address("glGetStringi");
    if !has_get_stringi {
        return gl
            .get_string(GL_EXTENSIONS)
            .is_some_and(|exts| vlc_gl_str_has_token(exts, name));
    }

    let count = gl.get_integer(GL_NUM_EXTENSIONS);
    if count <= 0 {
        return false;
    }
    for i in 0..(count as u32) {
        if gl.get_string_i(GL_EXTENSIONS, i) == Some(name) {
            return true;
        }
    }
    false
}

fn resolve_proc(
    gl: &dyn VlcGlProvider,
    symbol: &'static str,
    critical: bool,
) -> VlcResult<GlProcSlot> {
    if gl.has_proc_address(symbol) {
        Ok(GlProcSlot::Native(symbol))
    } else if critical {
        Err(VlcError::Generic(format!(
            "{symbol} symbol not found, bailing out"
        )))
    } else {
        Ok(GlProcSlot::Unbound)
    }
}

/// Initializes a `VlcGlApi` struct from an active OpenGL context (`vlc_gl_api_Init`).
///
/// Mirrors `modules/video_output/opengl/gl_api.c`:
/// - Binds required core, shader, program, texture, and buffer symbols (failing if critical
///   symbols are missing).
/// - Binds optional GL-only core and GL 3+ / PBO / sync symbols.
/// - Queries `GL_MAJOR_VERSION` and `GL_SHADING_LANGUAGE_VERSION`, computes `glsl_version`
///   and `supports_multisample`, and drains pending GL errors.
/// - Sets `is_gles`, fallback `glsl_version` (`300`/`100` for GLES, `120` for desktop GL),
///   `supports_sampler3D`, and VAO compatibility stubs when `version < 3`.
pub fn vlc_gl_api_Init(api: &mut VlcGlApi, gl: &dyn VlcGlProvider) -> VlcResult<()> {
    let is_gles = gl.api_type() == VlcGlApiType::OpenGlEs2;
    let vt = &mut api.vt;

    // Core GL / GLES functions
    vt.BindTexture = resolve_proc(gl, "glBindTexture", true)?;
    vt.BlendFunc = resolve_proc(gl, "glBlendFunc", true)?;
    vt.Clear = resolve_proc(gl, "glClear", true)?;
    vt.ClearColor = resolve_proc(gl, "glClearColor", true)?;
    vt.DeleteTextures = resolve_proc(gl, "glDeleteTextures", true)?;
    vt.DepthMask = resolve_proc(gl, "glDepthMask", true)?;
    vt.Disable = resolve_proc(gl, "glDisable", true)?;
    vt.DrawArrays = resolve_proc(gl, "glDrawArrays", true)?;
    vt.DrawElements = resolve_proc(gl, "glDrawElements", true)?;
    vt.Enable = resolve_proc(gl, "glEnable", true)?;
    vt.Finish = resolve_proc(gl, "glFinish", true)?;
    vt.Flush = resolve_proc(gl, "glFlush", true)?;
    vt.GenTextures = resolve_proc(gl, "glGenTextures", true)?;
    vt.GetError = resolve_proc(gl, "glGetError", true)?;
    vt.GetIntegerv = resolve_proc(gl, "glGetIntegerv", true)?;
    vt.GetString = resolve_proc(gl, "glGetString", true)?;
    vt.PixelStorei = resolve_proc(gl, "glPixelStorei", true)?;
    vt.TexImage2D = resolve_proc(gl, "glTexImage2D", true)?;
    vt.TexParameterf = resolve_proc(gl, "glTexParameterf", true)?;
    vt.TexParameteri = resolve_proc(gl, "glTexParameteri", true)?;
    vt.TexSubImage2D = resolve_proc(gl, "glTexSubImage2D", true)?;
    vt.Viewport = resolve_proc(gl, "glViewport", true)?;

    // GL-only core functions (optional on GLES2)
    vt.GetTexLevelParameteriv = resolve_proc(gl, "glGetTexLevelParameteriv", !is_gles)?;
    vt.TexEnvf = resolve_proc(gl, "glTexEnvf", !is_gles)?;

    // Shader commands
    vt.CreateShader = resolve_proc(gl, "glCreateShader", true)?;
    vt.ShaderSource = resolve_proc(gl, "glShaderSource", true)?;
    vt.CompileShader = resolve_proc(gl, "glCompileShader", true)?;
    vt.AttachShader = resolve_proc(gl, "glAttachShader", true)?;
    vt.DeleteShader = resolve_proc(gl, "glDeleteShader", true)?;

    // Shader log commands
    vt.GetProgramiv = resolve_proc(gl, "glGetProgramiv", true)?;
    vt.GetShaderiv = resolve_proc(gl, "glGetShaderiv", true)?;
    vt.GetProgramInfoLog = resolve_proc(gl, "glGetProgramInfoLog", true)?;
    vt.GetAttachedShaders = resolve_proc(gl, "glGetAttachedShaders", true)?;
    vt.GetShaderInfoLog = resolve_proc(gl, "glGetShaderInfoLog", true)?;
    vt.GetShaderSource = resolve_proc(gl, "glGetShaderSource", true)?;

    // Shader variable commands
    vt.GetUniformLocation = resolve_proc(gl, "glGetUniformLocation", true)?;
    vt.GetAttribLocation = resolve_proc(gl, "glGetAttribLocation", true)?;
    vt.VertexAttribPointer = resolve_proc(gl, "glVertexAttribPointer", true)?;
    vt.EnableVertexAttribArray = resolve_proc(gl, "glEnableVertexAttribArray", true)?;
    vt.UniformMatrix4fv = resolve_proc(gl, "glUniformMatrix4fv", true)?;
    vt.UniformMatrix3fv = resolve_proc(gl, "glUniformMatrix3fv", true)?;
    vt.UniformMatrix2fv = resolve_proc(gl, "glUniformMatrix2fv", true)?;
    vt.Uniform4fv = resolve_proc(gl, "glUniform4fv", true)?;
    vt.Uniform3fv = resolve_proc(gl, "glUniform3fv", true)?;
    vt.Uniform2fv = resolve_proc(gl, "glUniform2fv", true)?;
    vt.Uniform1fv = resolve_proc(gl, "glUniform1fv", true)?;
    vt.Uniform4f = resolve_proc(gl, "glUniform4f", true)?;
    vt.Uniform3f = resolve_proc(gl, "glUniform3f", true)?;
    vt.Uniform2f = resolve_proc(gl, "glUniform2f", true)?;
    vt.Uniform1f = resolve_proc(gl, "glUniform1f", true)?;
    vt.Uniform1i = resolve_proc(gl, "glUniform1i", true)?;

    // Program commands
    vt.CreateProgram = resolve_proc(gl, "glCreateProgram", true)?;
    vt.LinkProgram = resolve_proc(gl, "glLinkProgram", true)?;
    vt.UseProgram = resolve_proc(gl, "glUseProgram", true)?;
    vt.DeleteProgram = resolve_proc(gl, "glDeleteProgram", true)?;

    // Texture commands
    vt.ActiveTexture = resolve_proc(gl, "glActiveTexture", true)?;

    // Buffer commands
    vt.GenBuffers = resolve_proc(gl, "glGenBuffers", true)?;
    vt.BindBuffer = resolve_proc(gl, "glBindBuffer", true)?;
    vt.BufferData = resolve_proc(gl, "glBufferData", true)?;
    vt.DeleteBuffers = resolve_proc(gl, "glDeleteBuffers", true)?;

    // Optional GL 3+ framebuffer / readback / PBO / sync commands
    vt.GetFramebufferAttachmentParameteriv =
        resolve_proc(gl, "glGetFramebufferAttachmentParameteriv", false)?;
    vt.GenFramebuffers = resolve_proc(gl, "glGenFramebuffers", false)?;
    vt.DeleteFramebuffers = resolve_proc(gl, "glDeleteFramebuffers", false)?;
    vt.BindFramebuffer = resolve_proc(gl, "glBindFramebuffer", false)?;
    vt.FramebufferTexture2D = resolve_proc(gl, "glFramebufferTexture2D", false)?;
    vt.CheckFramebufferStatus = resolve_proc(gl, "glCheckFramebufferStatus", false)?;
    vt.GenRenderbuffers = resolve_proc(gl, "glGenRenderbuffers", false)?;
    vt.DeleteRenderbuffers = resolve_proc(gl, "glDeleteRenderbuffers", false)?;
    vt.BindRenderbuffer = resolve_proc(gl, "glBindRenderbuffer", false)?;
    vt.RenderbufferStorageMultisample =
        resolve_proc(gl, "glRenderbufferStorageMultisample", false)?;
    vt.FramebufferRenderbuffer = resolve_proc(gl, "glFramebufferRenderbuffer", false)?;
    vt.BlitFramebuffer = resolve_proc(gl, "glBlitFramebuffer", false)?;

    vt.ReadPixels = resolve_proc(gl, "glReadPixels", false)?;

    vt.BufferSubData = resolve_proc(gl, "glBufferSubData", false)?;
    vt.BufferStorage = resolve_proc(gl, "glBufferStorage", false)?;
    vt.MapBufferRange = resolve_proc(gl, "glMapBufferRange", false)?;
    vt.FlushMappedBufferRange = resolve_proc(gl, "glFlushMappedBufferRange", false)?;
    vt.MapBuffer = resolve_proc(gl, "glMapBuffer", false)?;
    vt.UnmapBuffer = resolve_proc(gl, "glUnmapBuffer", false)?;
    vt.FenceSync = resolve_proc(gl, "glFenceSync", false)?;
    vt.DeleteSync = resolve_proc(gl, "glDeleteSync", false)?;
    vt.ClientWaitSync = resolve_proc(gl, "glClientWaitSync", false)?;

    // Verify clean initial error state and query GL version & GLSL version
    let pre_err = GlError::from_raw(gl.pop_error());
    if !pre_err.is_ok() {
        return Err(VlcError::Generic(format!("unexpected GL error before init: {pre_err}")));
    }

    let version = gl.get_integer(GL_MAJOR_VERSION);
    let glsl_version_str = gl.get_string(GL_SHADING_LANGUAGE_VERSION);
    let mut error = gl.pop_error();

    api.glsl_version = glsl_version_str.and_then(parse_glsl_version).unwrap_or(0);
    api.supports_multisample = version >= 3 && error == GL_NO_ERROR;

    // Drain any remaining GL errors before querying extensions
    let mut drain_guard = 0usize;
    while error != GL_NO_ERROR && drain_guard < 64 {
        error = gl.pop_error();
        drain_guard += 1;
    }

    if is_gles {
        api.is_gles = true;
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
            api.supports_sampler3D = vlc_gl_has_extension(gl, version, "GL_OES_texture_3D");
        } else {
            api.supports_sampler3D = true;
        }
    } else {
        api.supports_sampler3D = false;
    }

    // OpenGL 3.0+ / OpenGL ES 3.0+ provide native VAOs; earlier contexts use stubs.
    if version >= 3 {
        api.vt.GenVertexArrays = resolve_proc(gl, "glGenVertexArrays", true)?;
        api.vt.BindVertexArray = resolve_proc(gl, "glBindVertexArray", true)?;
        api.vt.DeleteVertexArrays = resolve_proc(gl, "glDeleteVertexArrays", true)?;
    } else {
        api.vt.GenVertexArrays = GlProcSlot::Stub("StubGenVertexArrays");
        api.vt.BindVertexArray = GlProcSlot::Stub("StubBindVertexArray");
        api.vt.DeleteVertexArrays = GlProcSlot::Stub("StubDeleteVertexArrays");
    }

    Ok(())
}

/// Idiomatic snake_case alias for `vlc_gl_api_Init`.
pub fn vlc_gl_api_init(api: &mut VlcGlApi, gl: &dyn VlcGlProvider) -> VlcResult<()> {
    vlc_gl_api_Init(api, gl)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashSet;

    struct MockGl {
        api_type: VlcGlApiType,
        major_version: i32,
        glsl_version: Option<String>,
        extensions_legacy: String,
        extensions_indexed: Vec<String>,
        missing_symbols: HashSet<&'static str>,
        errors: RefCell<Vec<u32>>,
    }

    impl MockGl {
        fn new(api_type: VlcGlApiType, major_version: i32) -> Self {
            Self {
                api_type,
                major_version,
                glsl_version: None,
                extensions_legacy: String::new(),
                extensions_indexed: Vec::new(),
                missing_symbols: HashSet::new(),
                errors: RefCell::new(Vec::new()),
            }
        }
    }

    impl VlcGlProvider for MockGl {
        fn api_type(&self) -> VlcGlApiType {
            self.api_type
        }

        fn has_proc_address(&self, symbol: &str) -> bool {
            !self.missing_symbols.contains(symbol)
        }

        fn get_integer(&self, pname: u32) -> i32 {
            match pname {
                GL_MAJOR_VERSION => self.major_version,
                GL_NUM_EXTENSIONS => self.extensions_indexed.len() as i32,
                _ => 0,
            }
        }

        fn get_string(&self, name: u32) -> Option<&str> {
            match name {
                GL_SHADING_LANGUAGE_VERSION => self.glsl_version.as_deref(),
                GL_EXTENSIONS => Some(self.extensions_legacy.as_str()),
                _ => None,
            }
        }

        fn get_string_i(&self, name: u32, index: u32) -> Option<&str> {
            if name == GL_EXTENSIONS {
                self.extensions_indexed.get(index as usize).map(|s| s.as_str())
            } else {
                None
            }
        }

        fn pop_error(&self) -> u32 {
            let mut q = self.errors.borrow_mut();
            if q.is_empty() {
                GL_NO_ERROR
            } else {
                q.remove(0)
            }
        }
    }

    #[test]
    fn desktop_gl_modern_initializes_multisample_and_native_vao() {
        let mut gl = MockGl::new(VlcGlApiType::OpenGl, 4);
        gl.glsl_version = Some("4.60 NVIDIA".to_string());
        gl.missing_symbols.insert("glBufferStorage");

        let mut api = VlcGlApi::new();
        api.init(&gl).expect("desktop GL 4.60 should initialize");

        assert!(!api.is_gles);
        assert_eq!(api.glsl_version, 460);
        assert!(api.supports_multisample);
        assert!(!api.supports_sampler3D);
        assert!(!api.uses_vao_stubs());
        assert!(api.vt.GenVertexArrays.is_native());
        assert!(api.vt.TexImage2D.is_native());
        assert_eq!(api.vt.BufferStorage, GlProcSlot::Unbound);
    }

    #[test]
    fn gles2_vs_gles3_sampler3d_and_vao_stubs() {
        let mut gles2 = MockGl::new(VlcGlApiType::OpenGlEs2, 2);
        // Simulate GL_MAJOR_VERSION invalid enum on ES2 and GL_OES_texture_3D present
        gles2.errors = RefCell::new(vec![GL_NO_ERROR, GL_INVALID_ENUM]);
        gles2.glsl_version = Some("OpenGL ES GLSL ES 1.00".to_string());
        gles2.extensions_legacy = "GL_EXT_foo GL_OES_texture_3D GL_EXT_bar".to_string();
        gles2.missing_symbols.insert("glTexEnvf");

        let mut api2 = VlcGlApi::new();
        vlc_gl_api_init(&mut api2, &gles2).expect("GLES2 should initialize");

        assert!(api2.is_gles);
        assert_eq!(api2.glsl_version, 100);
        assert!(!api2.supports_multisample);
        assert!(api2.supports_sampler_3d());
        assert!(api2.uses_vao_stubs());
        assert_eq!(api2.vt.TexEnvf, GlProcSlot::Unbound);

        let mut gles3 = MockGl::new(VlcGlApiType::OpenGlEs2, 3);
        let mut api3 = VlcGlApi::new();
        vlc_gl_api_init(&mut api3, &gles3).expect("GLES3 should initialize");

        assert!(api3.is_gles);
        assert_eq!(api3.glsl_version, 300);
        assert!(api3.supports_multisample);
        assert!(api3.supports_sampler3D);
        assert!(!api3.uses_vao_stubs());
    }

    #[test]
    fn missing_critical_symbol_fails_and_vao_stub_validates_count() {
        let mut gl = MockGl::new(VlcGlApiType::OpenGl, 3);
        gl.missing_symbols.insert("glCreateShader");

        let mut api = VlcGlApi::new();
        let err = vlc_gl_api_Init(&mut api, &gl).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        assert_eq!(VlcGlApi::stub_gen_vertex_arrays(1).unwrap(), vec![0]);
        assert!(matches!(
            VlcGlApi::stub_gen_vertex_arrays(2),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn glsl_parsing_token_matching_and_error_roundtrip() {
        assert_eq!(parse_glsl_version("3.30"), Some(330));
        assert_eq!(parse_glsl_version(" 4.50 core"), Some(450));
        assert_eq!(parse_glsl_version("OpenGL ES GLSL ES 3.20"), None);
        assert_eq!(parse_glsl_version("4."), None);

        assert!(vlc_gl_str_has_token("GL_A GL_OES_texture_3D GL_B", "GL_OES_texture_3D"));
        assert!(!vlc_gl_str_has_token("GL_OES_texture_3D_ext", "GL_OES_texture_3D"));
        assert!(!vlc_gl_str_has_token("GL_A", ""));

        assert_eq!(GlError::from_raw(GL_NO_ERROR), GlError::NoError);
        assert_eq!(GlError::InvalidOperation.to_raw(), GL_INVALID_OPERATION);
        assert_eq!(
            GlError::from_raw(GL_INVALID_FRAMEBUFFER_OPERATION).to_string(),
            "GL_INVALID_FRAMEBUFFER_OPERATION"
        );
    }
}
