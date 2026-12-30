//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/gl_util.c`.
//!
//! Upstream provenance:
//! - File: `modules/video_output/opengl/gl_util.c`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - Copyright (C) 2020 Videolabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later) as part of VLC.
//!
//! Provides OpenGL shader compilation, program linking with line-numbered source
//! and info-log diagnostics, and the `"opengl"` video filter wrapper helper.

use std::collections::HashMap;

use crate::prelude::*;

/// OpenGL unsigned integer object/name handle (`GLuint`).
pub type GLuint = u32;

/// OpenGL signed integer parameter value (`GLint`).
pub type GLint = i32;

/// OpenGL size/count integer (`GLsizei`).
pub type GLsizei = i32;

/// OpenGL enumerant identifier (`GLenum`).
pub type GLenum = u32;

/// OpenGL `GL_VERTEX_SHADER` enumerant.
pub const GL_VERTEX_SHADER: GLenum = 0x8B31;
/// OpenGL `GL_FRAGMENT_SHADER` enumerant.
pub const GL_FRAGMENT_SHADER: GLenum = 0x8B30;
/// OpenGL `GL_SHADER_TYPE` query enumerant.
pub const GL_SHADER_TYPE: GLenum = 0x8B4F;
/// OpenGL `GL_COMPILE_STATUS` query enumerant.
pub const GL_COMPILE_STATUS: GLenum = 0x8B81;
/// OpenGL `GL_LINK_STATUS` query enumerant.
pub const GL_LINK_STATUS: GLenum = 0x8B82;
/// OpenGL `GL_INFO_LOG_LENGTH` query enumerant.
pub const GL_INFO_LOG_LENGTH: GLenum = 0x8B84;
/// OpenGL `GL_SHADER_SOURCE_LENGTH` query enumerant.
pub const GL_SHADER_SOURCE_LENGTH: GLenum = 0x8B88;

/// Maximum attached shaders inspected by `LogProgramErrors` (matching upstream `GetAttachedShaders(id, 2, ...)`).
const MAX_PROGRAM_SHADERS_LOGGED: GLsizei = 2;

/// Logging sink abstraction mirroring `vlc_object_t *` + `msg_Err(...)`.
pub trait GlObjectLog {
    /// Records an error diagnostic message for the VLC object.
    fn log_err(&mut self, message: &str);
}

/// Simple in-memory [`GlObjectLog`] implementation capturing formatted error messages.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct GlLogSink {
    pub errors: Vec<String>,
}

impl GlLogSink {
    pub fn new() -> Self {
        Self::default()
    }
}

impl GlObjectLog for GlLogSink {
    fn log_err(&mut self, message: &str) {
        self.errors.push(message.to_owned());
    }
}

/// Safe Rust abstraction over VLC's `opengl_vtable_t` shader/program entry points.
pub trait OpenGlVtable {
    fn create_shader(&mut self, shader_type: GLenum) -> GLuint;
    fn shader_source(&mut self, shader: GLuint, sources: &[&str]);
    fn compile_shader(&mut self, shader: GLuint);
    fn delete_shader(&mut self, shader: GLuint);
    fn get_shader_iv(&self, shader: GLuint, pname: GLenum) -> GLint;
    fn get_shader_info_log(&self, shader: GLuint, max_len: GLsizei) -> String;
    fn get_shader_source(&self, shader: GLuint, max_len: GLsizei) -> String;

    fn create_program(&mut self) -> GLuint;
    fn attach_shader(&mut self, program: GLuint, shader: GLuint);
    fn link_program(&mut self, program: GLuint);
    fn delete_program(&mut self, program: GLuint);
    fn get_program_iv(&self, program: GLuint, pname: GLenum) -> GLint;
    fn get_program_info_log(&self, program: GLuint, max_len: GLsizei) -> String;
    fn get_attached_shaders(&self, program: GLuint, max_count: GLsizei) -> Vec<GLuint>;
}

/// Formats shader source with 1-based `%4zu: ` line numbers matching upstream `LogShader`.
///
/// Each `\n`-terminated line preserves its trailing newline; a final unterminated
/// line is emitted without adding an extra newline.
pub fn format_numbered_shader_source(source: &str) -> String {
    let mut out = String::new();
    let mut cursor = source;
    let mut line: usize = 1;

    while !cursor.is_empty() {
        if let Some(pos) = cursor.find('\n') {
            let segment = &cursor[..pos];
            out.push_str(&format!("{line:4}: {segment}\n"));
            cursor = &cursor[pos + 1..];
        } else {
            out.push_str(&format!("{line:4}: {cursor}"));
            break;
        }
        line += 1;
    }

    out
}

fn log_shader<O: GlObjectLog, V: OpenGlVtable>(obj: &mut O, prefix: &str, vt: &V, id: GLuint) {
    let size = vt.get_shader_iv(id, GL_SHADER_SOURCE_LENGTH);
    if size < 0 {
        return;
    }

    let source = vt.get_shader_source(id, size.saturating_add(1));
    let numbered = format_numbered_shader_source(&source);
    obj.log_err(&format!("{prefix}{numbered}"));
}

fn log_shader_errors<O: GlObjectLog, V: OpenGlVtable>(obj: &mut O, vt: &V, id: GLuint) {
    let info_len = vt.get_shader_iv(id, GL_INFO_LOG_LENGTH);
    if info_len <= 0 {
        return;
    }

    let info_log = vt.get_shader_info_log(id, info_len);
    log_shader(obj, "Shader source:\n", vt, id);
    obj.log_err(&format!("shader: {info_log}"));
}

fn log_program_errors<O: GlObjectLog, V: OpenGlVtable>(obj: &mut O, vt: &V, id: GLuint) {
    let info_len = vt.get_program_iv(id, GL_INFO_LOG_LENGTH);
    if info_len <= 0 {
        return;
    }

    let shaders = vt.get_attached_shaders(id, MAX_PROGRAM_SHADERS_LOGGED);
    for shader in shaders.into_iter().take(MAX_PROGRAM_SHADERS_LOGGED as usize) {
        let shader_type = vt.get_shader_iv(shader, GL_SHADER_TYPE) as GLenum;
        let prefix = match shader_type {
            GL_VERTEX_SHADER => "vertex shader:\n",
            GL_FRAGMENT_SHADER => "fragment shader:\n",
            _ => "unknown shader:\n",
        };
        log_shader(obj, prefix, vt, shader);
    }

    let info_log = vt.get_program_info_log(id, info_len);
    obj.log_err(&format!("program: {info_log}"));
}

fn create_shader<O: GlObjectLog, V: OpenGlVtable>(
    obj: &mut O,
    vt: &mut V,
    shader_type: GLenum,
    sources: &[&str],
) -> GLuint {
    let shader = vt.create_shader(shader_type);
    if shader == 0 {
        return 0;
    }

    vt.shader_source(shader, sources);
    vt.compile_shader(shader);

    log_shader_errors(obj, vt, shader);

    let compiled = vt.get_shader_iv(shader, GL_COMPILE_STATUS);
    if compiled == 0 {
        obj.log_err("Failed to compile shader");
        vt.delete_shader(shader);
        return 0;
    }

    shader
}

/// Builds and links an OpenGL shader program from vertex and fragment shader source slices.
///
/// Mirrors `vlc_gl_BuildProgram` in `modules/video_output/opengl/gl_util.c`:
/// compiles both shaders, links them into a program, logs any shader/program info logs,
/// always deletes the temporary shader objects, and returns `0` on failure.
pub fn vlc_gl_build_program<O: GlObjectLog, V: OpenGlVtable>(
    obj: &mut O,
    vt: &mut V,
    vstrings: &[&str],
    fstrings: &[&str],
) -> GLuint {
    let vertex_shader = create_shader(obj, vt, GL_VERTEX_SHADER, vstrings);
    if vertex_shader == 0 {
        return 0;
    }

    let fragment_shader = create_shader(obj, vt, GL_FRAGMENT_SHADER, fstrings);
    if fragment_shader == 0 {
        vt.delete_shader(vertex_shader);
        return 0;
    }

    let mut program = vt.create_program();
    if program != 0 {
        vt.attach_shader(program, vertex_shader);
        vt.attach_shader(program, fragment_shader);

        vt.link_program(program);

        log_program_errors(obj, vt, program);

        let linked = vt.get_program_iv(program, GL_LINK_STATUS);
        if linked == 0 {
            obj.log_err("Failed to link program");
            vt.delete_program(program);
            program = 0;
        }
    }

    vt.delete_shader(fragment_shader);
    vt.delete_shader(vertex_shader);

    program
}

/// Checked variant of [`vlc_gl_build_program`] returning `VlcResult<GLuint>`.
pub fn vlc_gl_build_program_checked<O: GlObjectLog, V: OpenGlVtable>(
    obj: &mut O,
    vt: &mut V,
    vstrings: &[&str],
    fstrings: &[&str],
) -> VlcResult<GLuint> {
    let program = vlc_gl_build_program(obj, vt, vstrings, fstrings);
    if program == 0 {
        Err(VlcError::Generic(
            "failed to build OpenGL shader program".to_owned(),
        ))
    } else {
        Ok(program)
    }
}

/// Filter configuration chain (`config_chain_t`) preserved across module wrapping.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfigChain {
    pub options: Vec<(String, String)>,
}

/// Loaded VLC filter module descriptor (`module_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlFilterModule {
    pub capability: String,
    pub name: String,
    pub strict: bool,
    pub opengl_filter: Option<String>,
}

/// Minimal pure-Rust representation of `filter_t` for `vlc_gl_WrapOpenGLFilter`.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct GlFilter {
    pub p_cfg: Option<ConfigChain>,
    pub vars: HashMap<String, VlcValue>,
}

impl GlFilter {
    pub fn new(p_cfg: Option<ConfigChain>) -> Self {
        Self {
            p_cfg,
            vars: HashMap::new(),
        }
    }

    /// Mirrors `var_Create` for a typed variable slot on the filter object.
    pub fn var_create(&mut self, name: &str, default_value: VlcValue) {
        self.vars.insert(name.to_owned(), default_value);
    }

    /// Mirrors `var_SetString` on an existing variable.
    pub fn var_set_string(&mut self, name: &str, value: &str) -> VlcResult<()> {
        match self.vars.get_mut(name) {
            Some(slot @ VlcValue::String(_)) => {
                *slot = VlcValue::String(value.to_owned());
                Ok(())
            }
            Some(_) => Err(VlcError::BadVar),
            None => Err(VlcError::NoVar),
        }
    }

    /// Mirrors `var_GetString` on the filter object.
    pub fn var_get_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Mirrors `var_Destroy` on the filter object.
    pub fn var_destroy(&mut self, name: &str) {
        self.vars.remove(name);
    }
}

/// Abstraction over `vlc_filter_LoadModule(filter, capability, name, strict)`.
pub trait GlFilterModuleLoader {
    fn load_module(
        &mut self,
        filter: &mut GlFilter,
        capability: &str,
        name: &str,
        strict: bool,
    ) -> Option<GlFilterModule>;
}

/// Wraps an `"opengl filter"` inside a `"video filter"` named `"opengl"`.
///
/// Mirrors `vlc_gl_WrapOpenGLFilter` in `modules/video_output/opengl/gl_util.c`:
/// creates and sets `"opengl-filter"`, temporarily clears `filter.p_cfg`, invokes
/// `load_module(filter, "video filter", "opengl", true)`, restores `filter.p_cfg`,
/// and destroys the `"opengl-filter"` variable before returning.
pub fn vlc_gl_wrap_opengl_filter<L: GlFilterModuleLoader>(
    filter: &mut GlFilter,
    opengl_filter_name: &str,
    loader: &mut L,
) -> Option<GlFilterModule> {
    let prev_chain = filter.p_cfg.take();
    filter.var_create("opengl-filter", VlcValue::String(String::new()));
    let _ = filter.var_set_string("opengl-filter", opengl_filter_name);

    let module = loader.load_module(filter, "video filter", "opengl", true);
    filter.p_cfg = prev_chain;

    filter.var_destroy("opengl-filter");
    module
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct ShaderObj {
        shader_type: GLenum,
        source: String,
        compile_ok: bool,
        info_log: String,
        deleted: bool,
    }

    #[derive(Default)]
    struct ProgramObj {
        attached: Vec<GLuint>,
        link_ok: bool,
        info_log: String,
        deleted: bool,
    }

    #[derive(Default)]
    struct MockGl {
        next_id: GLuint,
        shaders: HashMap<GLuint, ShaderObj>,
        programs: HashMap<GLuint, ProgramObj>,
        fail_vertex_compile: bool,
        fail_program_link: bool,
        fail_create_program: bool,
    }

    impl MockGl {
        fn new() -> Self {
            Self {
                next_id: 1,
                ..Self::default()
            }
        }

        fn alloc_id(&mut self) -> GLuint {
            let id = self.next_id;
            self.next_id += 1;
            id
        }
    }

    impl OpenGlVtable for MockGl {
        fn create_shader(&mut self, shader_type: GLenum) -> GLuint {
            let id = self.alloc_id();
            self.shaders.insert(
                id,
                ShaderObj {
                    shader_type,
                    ..ShaderObj::default()
                },
            );
            id
        }

        fn shader_source(&mut self, shader: GLuint, sources: &[&str]) {
            if let Some(s) = self.shaders.get_mut(&shader) {
                s.source = sources.concat();
            }
        }

        fn compile_shader(&mut self, shader: GLuint) {
            let fail = self.fail_vertex_compile;
            if let Some(s) = self.shaders.get_mut(&shader) {
                if fail && s.shader_type == GL_VERTEX_SHADER {
                    s.compile_ok = false;
                    s.info_log = "syntax error at line 2".to_owned();
                } else {
                    s.compile_ok = true;
                }
            }
        }

        fn delete_shader(&mut self, shader: GLuint) {
            if let Some(s) = self.shaders.get_mut(&shader) {
                s.deleted = true;
            }
        }

        fn get_shader_iv(&self, shader: GLuint, pname: GLenum) -> GLint {
            let Some(s) = self.shaders.get(&shader) else {
                return 0;
            };
            match pname {
                GL_SHADER_TYPE => s.shader_type as GLint,
                GL_COMPILE_STATUS => i32::from(s.compile_ok),
                GL_INFO_LOG_LENGTH => s.info_log.len() as GLint,
                GL_SHADER_SOURCE_LENGTH => s.source.len() as GLint,
                _ => 0,
            }
        }

        fn get_shader_info_log(&self, shader: GLuint, max_len: GLsizei) -> String {
            self.shaders
                .get(&shader)
                .map(|s| s.info_log.chars().take(max_len.max(0) as usize).collect())
                .unwrap_or_default()
        }

        fn get_shader_source(&self, shader: GLuint, max_len: GLsizei) -> String {
            self.shaders
                .get(&shader)
                .map(|s| s.source.chars().take(max_len.max(0) as usize).collect())
                .unwrap_or_default()
        }

        fn create_program(&mut self) -> GLuint {
            if self.fail_create_program {
                return 0;
            }
            let id = self.alloc_id();
            self.programs.insert(id, ProgramObj::default());
            id
        }

        fn attach_shader(&mut self, program: GLuint, shader: GLuint) {
            if let Some(p) = self.programs.get_mut(&program) {
                p.attached.push(shader);
            }
        }

        fn link_program(&mut self, program: GLuint) {
            let fail = self.fail_program_link;
            if let Some(p) = self.programs.get_mut(&program) {
                if fail {
                    p.link_ok = false;
                    p.info_log = "varying mismatch".to_owned();
                } else {
                    p.link_ok = true;
                }
            }
        }

        fn delete_program(&mut self, program: GLuint) {
            if let Some(p) = self.programs.get_mut(&program) {
                p.deleted = true;
            }
        }

        fn get_program_iv(&self, program: GLuint, pname: GLenum) -> GLint {
            let Some(p) = self.programs.get(&program) else {
                return 0;
            };
            match pname {
                GL_LINK_STATUS => i32::from(p.link_ok),
                GL_INFO_LOG_LENGTH => p.info_log.len() as GLint,
                _ => 0,
            }
        }

        fn get_program_info_log(&self, program: GLuint, max_len: GLsizei) -> String {
            self.programs
                .get(&program)
                .map(|p| p.info_log.chars().take(max_len.max(0) as usize).collect())
                .unwrap_or_default()
        }

        fn get_attached_shaders(&self, program: GLuint, max_count: GLsizei) -> Vec<GLuint> {
            self.programs
                .get(&program)
                .map(|p| {
                    p.attached
                        .iter()
                        .copied()
                        .take(max_count.max(0) as usize)
                        .collect()
                })
                .unwrap_or_default()
        }
    }

    #[test]
    fn format_numbered_shader_source_matches_c_behavior() {
        assert_eq!(format_numbered_shader_source(""), "");
        assert_eq!(format_numbered_shader_source("void main() {}"), "   1: void main() {}");
        assert_eq!(
            format_numbered_shader_source("line1\nline2\n"),
            "   1: line1\n   2: line2\n"
        );
        assert_eq!(
            format_numbered_shader_source("line1\nline2"),
            "   1: line1\n   2: line2"
        );
    }

    #[test]
    fn build_program_succeeds_and_cleans_up_shaders() {
        let mut log = GlLogSink::new();
        let mut gl = MockGl::new();

        let prog = vlc_gl_build_program(
            &mut log,
            &mut gl,
            &["#version 100\n", "void main() {}"],
            &["void main() {}"],
        );

        assert_ne!(prog, 0);
        assert!(log.errors.is_empty());
        assert_eq!(gl.shaders.len(), 2);
        assert!(gl.shaders.values().all(|s| s.deleted));
        assert!(!gl.programs[&prog].deleted);
    }

    #[test]
    fn build_program_logs_shader_compile_and_program_link_failures() {
        let mut log = GlLogSink::new();
        let mut gl = MockGl::new();
        gl.fail_vertex_compile = true;

        let res = vlc_gl_build_program_checked(
            &mut log,
            &mut gl,
            &["#version 100\nbad_token"],
            &["void main() {}"],
        );
        assert!(res.is_err());
        assert_eq!(gl.shaders.len(), 1);
        assert!(gl.shaders.values().all(|s| s.deleted));
        assert!(log.errors.iter().any(|e| e.contains("   1: #version 100\n   2: bad_token")));
        assert!(log.errors.iter().any(|e| e == "shader: syntax error at line 2"));
        assert!(log.errors.iter().any(|e| e == "Failed to compile shader"));

        let mut link_log = GlLogSink::new();
        let mut link_gl = MockGl::new();
        link_gl.fail_program_link = true;
        let prog = vlc_gl_build_program(
            &mut link_log,
            &mut link_gl,
            &["void main() {}"],
            &["void main() {}"],
        );
        assert_eq!(prog, 0);
        assert!(link_gl.shaders.values().all(|s| s.deleted));
        assert!(link_gl.programs.values().all(|p| p.deleted));
        assert!(link_log.errors.iter().any(|e| e.starts_with("vertex shader:\n")));
        assert!(link_log.errors.iter().any(|e| e.starts_with("fragment shader:\n")));
        assert!(link_log.errors.iter().any(|e| e == "program: varying mismatch"));
        assert!(link_log.errors.iter().any(|e| e == "Failed to link program"));
    }

    #[test]
    fn wrap_opengl_filter_clears_and_restores_cfg_and_var() {
        struct RecordingLoader {
            saw_empty_cfg: bool,
            saw_filter_name: Option<String>,
        }

        impl GlFilterModuleLoader for RecordingLoader {
            fn load_module(
                &mut self,
                filter: &mut GlFilter,
                capability: &str,
                name: &str,
                strict: bool,
            ) -> Option<GlFilterModule> {
                self.saw_empty_cfg = filter.p_cfg.is_none();
                self.saw_filter_name = filter.var_get_string("opengl-filter").map(str::to_owned);
                Some(GlFilterModule {
                    capability: capability.to_owned(),
                    name: name.to_owned(),
                    strict,
                    opengl_filter: self.saw_filter_name.clone(),
                })
            }
        }

        let original_cfg = ConfigChain {
            options: vec![("key".to_owned(), "val".to_owned())],
        };
        let mut filter = GlFilter::new(Some(original_cfg.clone()));
        let mut loader = RecordingLoader {
            saw_empty_cfg: false,
            saw_filter_name: None,
        };

        let module = vlc_gl_wrap_opengl_filter(&mut filter, "mock_gl_filter", &mut loader)
            .expect("module should load");

        assert!(loader.saw_empty_cfg);
        assert_eq!(loader.saw_filter_name.as_deref(), Some("mock_gl_filter"));
        assert_eq!(module.capability, "video filter");
        assert_eq!(module.name, "opengl");
        assert!(module.strict);
        assert_eq!(module.opengl_filter.as_deref(), Some("mock_gl_filter"));
        assert_eq!(filter.p_cfg, Some(original_cfg));
        assert!(filter.var_get_string("opengl-filter").is_none());
    }
}
