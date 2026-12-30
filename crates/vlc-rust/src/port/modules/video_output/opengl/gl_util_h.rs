//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/gl_util.h`.
//!
//! Upstream provenance:
//! - Source file: `modules/video_output/opengl/gl_util.h`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - Copyright (C) 2020 Videolabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::prelude::*;

/// OpenGL unsigned enumerated type (`GLenum`).
pub type GlEnum = u32;
/// OpenGL signed integer type (`GLint`).
pub type GlInt = i32;
/// OpenGL unsigned integer handle (`GLuint`).
pub type GlUint = u32;
/// OpenGL size type (`GLsizei`).
pub type GlSizei = i32;
/// OpenGL floating-point type (`GLfloat`).
pub type GlFloat = f32;
/// OpenGL unsigned byte type (`GLubyte`).
pub type GlUbyte = u8;
/// OpenGL character type (`GLchar`).
pub type GlChar = u8;

/// OpenGL `GL_FALSE` boolean value.
pub const GL_FALSE: GlInt = 0;
/// OpenGL `GL_TRUE` boolean value.
pub const GL_TRUE: GlInt = 1;

/// OpenGL `GL_NO_ERROR` status code.
pub const GL_NO_ERROR: GlEnum = 0;
/// OpenGL `GL_EXTENSIONS` string query enum.
pub const GL_EXTENSIONS: GlEnum = 0x1F03;
/// OpenGL `GL_MAJOR_VERSION` integer query enum.
pub const GL_MAJOR_VERSION: GlEnum = 0x821B;
/// OpenGL `GL_MINOR_VERSION` integer query enum.
pub const GL_MINOR_VERSION: GlEnum = 0x821C;
/// OpenGL `GL_NUM_EXTENSIONS` integer query enum.
pub const GL_NUM_EXTENSIONS: GlEnum = 0x821D;

/// OpenGL shader and program enums used by `vlc_gl_BuildProgram`.
pub const GL_FRAGMENT_SHADER: GlEnum = 0x8B30;
pub const GL_VERTEX_SHADER: GlEnum = 0x8B31;
pub const GL_SHADER_TYPE: GlEnum = 0x8B4F;
pub const GL_COMPILE_STATUS: GlEnum = 0x8B81;
pub const GL_LINK_STATUS: GlEnum = 0x8B82;
pub const GL_INFO_LOG_LENGTH: GlEnum = 0x8B84;
pub const GL_SHADER_SOURCE_LENGTH: GlEnum = 0x8B88;

/// 4x4 identity matrix (`MATRIX4_IDENTITY`).
pub const MATRIX4_IDENTITY: [GlFloat; 4 * 4] = [
    1.0, 0.0, 0.0, 0.0,
    0.0, 1.0, 0.0, 0.0,
    0.0, 0.0, 1.0, 0.0,
    0.0, 0.0, 0.0, 1.0,
];

/// 2x3 affine identity matrix in column-major order (`MATRIX2x3_IDENTITY`).
pub const MATRIX2X3_IDENTITY: [GlFloat; 2 * 3] = [
    1.0, 0.0,
    0.0, 1.0,
    0.0, 0.0,
];

/// Exact C-name alias for [`MATRIX2X3_IDENTITY`].
#[allow(non_upper_case_globals)]
pub const MATRIX2x3_IDENTITY: [GlFloat; 2 * 3] = MATRIX2X3_IDENTITY;

/// Diagnostic log sink corresponding to `vlc_object_t *obj` error logging.
pub trait VlcGlLogSink {
    /// Record an error message (`msg_Err`).
    fn msg_err(&mut self, msg: &str);
}

impl VlcGlLogSink for Vec<String> {
    fn msg_err(&mut self, msg: &str) {
        self.push(msg.to_owned());
    }
}

/// No-op log sink when diagnostics are discarded.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoopGlLogSink;

impl VlcGlLogSink for NoopGlLogSink {
    fn msg_err(&mut self, _msg: &str) {}
}

/// Virtual table subset of `opengl_vtable_t` needed to compile and link GLSL programs.
pub trait OpenglVtable {
    fn create_shader(&mut self, shader_type: GlEnum) -> GlUint;
    fn shader_source(&mut self, shader: GlUint, sources: &[&str]);
    fn compile_shader(&mut self, shader: GlUint);
    fn delete_shader(&mut self, shader: GlUint);
    fn get_shader_iv(&self, shader: GlUint, pname: GlEnum) -> GlInt;
    fn get_shader_info_log(&self, shader: GlUint) -> String;
    fn get_shader_source(&self, shader: GlUint) -> String;

    fn create_program(&mut self) -> GlUint;
    fn attach_shader(&mut self, program: GlUint, shader: GlUint);
    fn link_program(&mut self, program: GlUint);
    fn delete_program(&mut self, program: GlUint);
    fn get_program_iv(&self, program: GlUint, pname: GlEnum) -> GlInt;
    fn get_program_info_log(&self, program: GlUint) -> String;
    fn get_attached_shaders(&self, program: GlUint, max_count: GlSizei) -> Vec<GlUint>;
}

fn log_shader(obj: &mut dyn VlcGlLogSink, prefix: &str, vt: &dyn OpenglVtable, id: GlUint) {
    let source = vt.get_shader_source(id);
    let mut formatted = String::from(prefix);
    for (idx, line) in source.split_terminator('\n').enumerate() {
        let _ = writeln!(formatted, "{:4}: {}", idx + 1, line);
    }
    if !source.is_empty() && !source.ends_with('\n') {
        // `split_terminator` already emitted the final line; trim the trailing newline added above
        // to match upstream `vlc_memstream_printf("%4zu: %s", line, cursor)` formatting.
        if formatted.ends_with('\n') {
            formatted.pop();
        }
    }
    obj.msg_err(&formatted);
}

fn log_shader_errors(obj: &mut dyn VlcGlLogSink, vt: &dyn OpenglVtable, id: GlUint) {
    let info_len = vt.get_shader_iv(id, GL_INFO_LOG_LENGTH);
    if info_len <= 0 {
        return;
    }
    let info_log = vt.get_shader_info_log(id);
    log_shader(obj, "Shader source:\n", vt, id);
    obj.msg_err(&format!("shader: {info_log}"));
}

fn log_program_errors(obj: &mut dyn VlcGlLogSink, vt: &dyn OpenglVtable, id: GlUint) {
    let info_len = vt.get_program_iv(id, GL_INFO_LOG_LENGTH);
    if info_len <= 0 {
        return;
    }
    let shaders = vt.get_attached_shaders(id, 2);
    for shader_id in shaders {
        let shader_type = vt.get_shader_iv(shader_id, GL_SHADER_TYPE) as GlEnum;
        let prefix = match shader_type {
            GL_VERTEX_SHADER => "vertex shader:\n",
            GL_FRAGMENT_SHADER => "fragment shader:\n",
            _ => "unknown shader:\n",
        };
        log_shader(obj, prefix, vt, shader_id);
    }
    let info_log = vt.get_program_info_log(id);
    obj.msg_err(&format!("program: {info_log}"));
}

fn create_shader(
    obj: &mut dyn VlcGlLogSink,
    vt: &mut dyn OpenglVtable,
    shader_type: GlEnum,
    src: &[&str],
) -> GlUint {
    let shader = vt.create_shader(shader_type);
    if shader == 0 {
        return 0;
    }

    vt.shader_source(shader, src);
    vt.compile_shader(shader);

    log_shader_errors(obj, vt, shader);

    let compiled = vt.get_shader_iv(shader, GL_COMPILE_STATUS);
    if compiled == GL_FALSE {
        obj.msg_err("Failed to compile shader");
        vt.delete_shader(shader);
        return 0;
    }

    shader
}

/// Build an OpenGL program from vertex and fragment shader source slices (`vlc_gl_BuildProgram`).
///
/// Returns the linked program handle, or `0` on shader compilation or program link failure.
pub fn vlc_gl_build_program(
    obj: &mut dyn VlcGlLogSink,
    vt: &mut dyn OpenglVtable,
    vstrings: &[&str],
    fstrings: &[&str],
) -> GlUint {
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
        if linked == GL_FALSE {
            obj.msg_err("Failed to link program");
            vt.delete_program(program);
            program = 0;
        }
    }

    vt.delete_shader(fragment_shader);
    vt.delete_shader(vertex_shader);

    program
}

/// C-name wrapper for [`vlc_gl_build_program`].
pub fn vlc_gl_BuildProgram(
    obj: &mut dyn VlcGlLogSink,
    vt: &mut dyn OpenglVtable,
    vstrings: &[&str],
    fstrings: &[&str],
) -> GlUint {
    vlc_gl_build_program(obj, vt, vstrings, fstrings)
}

/// Minimal pure-Rust representation of `filter_t` state needed by `vlc_gl_WrapOpenGLFilter`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcGlFilter {
    /// Dynamic object variables (`var_Create` / `var_SetString` / `var_Destroy`).
    pub vars: HashMap<String, VlcValue>,
    /// Filter configuration chain (`filter->p_cfg`).
    pub p_cfg: Option<String>,
}

impl VlcGlFilter {
    pub fn new(p_cfg: Option<String>) -> Self {
        Self {
            vars: HashMap::new(),
            p_cfg,
        }
    }
}

/// Loaded module handle returned by [`vlc_gl_WrapOpenGLFilter`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcGlModule {
    pub capability: String,
    pub name: String,
    pub opengl_filter: Option<String>,
}

/// Wrap an OpenGL filter from a video filter (`vlc_gl_WrapOpenGLFilter`).
///
/// Sets `"opengl-filter"` on `filter`, temporarily clears `filter.p_cfg` while loading the
/// `"video filter"` module `"opengl"`, then restores `filter.p_cfg` and destroys `"opengl-filter"`.
pub fn vlc_gl_wrap_opengl_filter<F>(
    filter: &mut VlcGlFilter,
    opengl_filter_name: &str,
    load_module: F,
) -> VlcResult<VlcGlModule>
where
    F: FnOnce(&VlcGlFilter, &str, &str, bool) -> VlcResult<VlcGlModule>,
{
    let prev_chain = filter.p_cfg.take();
    filter.vars.insert(
        "opengl-filter".to_owned(),
        VlcValue::String(opengl_filter_name.to_owned()),
    );

    let result = load_module(filter, "video filter", "opengl", true);

    filter.p_cfg = prev_chain;
    filter.vars.remove("opengl-filter");

    result
}

/// C-name wrapper for [`vlc_gl_wrap_opengl_filter`].
pub fn vlc_gl_WrapOpenGLFilter<F>(
    filter: &mut VlcGlFilter,
    opengl_filter_name: &str,
    load_module: F,
) -> VlcResult<VlcGlModule>
where
    F: FnOnce(&VlcGlFilter, &str, &str, bool) -> VlcResult<VlcGlModule>,
{
    vlc_gl_wrap_opengl_filter(filter, opengl_filter_name, load_module)
}

/// Resolved OpenGL extension procedure callback returned by [`VlcGlProcLoader::get_proc_address`].
pub enum VlcGlExtensionProc {
    GetString(Box<dyn FnMut(GlEnum) -> Option<String>>),
    GetStringi(Box<dyn FnMut(GlEnum, GlUint) -> Option<String>>),
    GetIntegerv(Box<dyn FnMut(GlEnum, &mut GlInt)>),
    GetError(Box<dyn FnMut() -> GlEnum>),
}

/// Provider of OpenGL function addresses (`vlc_gl_GetProcAddress` on `vlc_gl_t`).
pub trait VlcGlProcLoader {
    fn get_proc_address(&mut self, symbol: &str) -> Option<VlcGlExtensionProc>;
}

/// Virtual table of OpenGL extension inspection functions (`struct vlc_gl_extension_vt`).
#[derive(Default)]
pub struct VlcGlExtensionVt {
    pub GetString: Option<Box<dyn FnMut(GlEnum) -> Option<String>>>,
    pub GetStringi: Option<Box<dyn FnMut(GlEnum, GlUint) -> Option<String>>>,
    pub GetIntegerv: Option<Box<dyn FnMut(GlEnum, &mut GlInt)>>,
    pub GetError: Option<Box<dyn FnMut() -> GlEnum>>,
}

impl VlcGlExtensionVt {
    /// Construct an empty extension virtual table.
    pub fn new() -> Self {
        Self::default()
    }

    fn call_get_string(&mut self, name: GlEnum) -> Option<String> {
        self.GetString.as_mut().and_then(|f| f(name))
    }

    fn call_get_stringi(&mut self, name: GlEnum, index: GlUint) -> Option<String> {
        self.GetStringi.as_mut().and_then(|f| f(name, index))
    }

    fn call_get_integerv(&mut self, pname: GlEnum, params: &mut GlInt) {
        if let Some(f) = self.GetIntegerv.as_mut() {
            f(pname, params);
        }
    }

    fn call_get_error(&mut self) -> GlEnum {
        self.GetError.as_mut().map_or(GL_NO_ERROR, |f| f())
    }
}

/// Check whether a space-delimited OpenGL extension/API string contains `api` (`vlc_gl_StrHasToken`).
pub fn vlc_gl_str_has_token(apis: Option<&str>, api: &str) -> bool {
    let Some(apis) = apis else {
        return false;
    };
    if api.is_empty() || api.contains(' ') {
        return false;
    }
    apis.split(' ').any(|token| token == api)
}

/// C-name wrapper for [`vlc_gl_str_has_token`].
pub fn vlc_gl_StrHasToken(apis: Option<&str>, api: &str) -> bool {
    vlc_gl_str_has_token(apis, api)
}

/// Query `GL_MAJOR_VERSION` and drain pending GL errors, falling back to `2` on error
/// (`vlc_gl_GetVersionMajor`).
pub fn vlc_gl_get_version_major(vt: &mut VlcGlExtensionVt) -> u32 {
    let mut version: GlInt = 0;
    vt.call_get_integerv(GL_MAJOR_VERSION, &mut version);
    let mut error = vt.call_get_error();

    if error != GL_NO_ERROR {
        version = 2;
    }

    // Drain the errors before continuing.
    while error != GL_NO_ERROR {
        error = vt.call_get_error();
    }

    version as u32
}

/// C-name wrapper for [`vlc_gl_get_version_major`].
pub fn vlc_gl_GetVersionMajor(vt: &mut VlcGlExtensionVt) -> u32 {
    vlc_gl_get_version_major(vt)
}

/// Load OpenGL extension query functions into `vt` (`vlc_gl_LoadExtensionFunctions`).
///
/// `glGetStringi` is only queried when the detected OpenGL major version is `>= 3`.
pub fn vlc_gl_load_extension_functions(gl: &mut dyn VlcGlProcLoader, vt: &mut VlcGlExtensionVt) {
    vt.GetString = match gl.get_proc_address("glGetString") {
        Some(VlcGlExtensionProc::GetString(f)) => Some(f),
        _ => None,
    };
    vt.GetIntegerv = match gl.get_proc_address("glGetIntegerv") {
        Some(VlcGlExtensionProc::GetIntegerv(f)) => Some(f),
        _ => None,
    };
    vt.GetError = match gl.get_proc_address("glGetError") {
        Some(VlcGlExtensionProc::GetError(f)) => Some(f),
        _ => None,
    };
    vt.GetStringi = None;

    let version = vlc_gl_get_version_major(vt);

    // glGetStringi is available in OpenGL >= 3 and GLES >= 3.
    if version >= 3 {
        vt.GetStringi = match gl.get_proc_address("glGetStringi") {
            Some(VlcGlExtensionProc::GetStringi(f)) => Some(f),
            _ => None,
        };
    }
}

/// C-name wrapper for [`vlc_gl_load_extension_functions`].
pub fn vlc_gl_LoadExtensionFunctions(gl: &mut dyn VlcGlProcLoader, vt: &mut VlcGlExtensionVt) {
    vlc_gl_load_extension_functions(gl, vt);
}

/// Return `true` if extension `name` is supported by the context (`vlc_gl_HasExtension`).
pub fn vlc_gl_has_extension(vt: &mut VlcGlExtensionVt, name: &str) -> bool {
    if vt.GetStringi.is_none() {
        let extensions = vt.call_get_string(GL_EXTENSIONS);
        return vlc_gl_str_has_token(extensions.as_deref(), name);
    }

    let mut count: GlInt = 0;
    vt.call_get_integerv(GL_NUM_EXTENSIONS, &mut count);
    for i in 0..count {
        if vt.call_get_stringi(GL_EXTENSIONS, i as GlUint).as_deref() == Some(name) {
            return true;
        }
    }
    false
}

/// C-name wrapper for [`vlc_gl_has_extension`].
pub fn vlc_gl_HasExtension(vt: &mut VlcGlExtensionVt, name: &str) -> bool {
    vlc_gl_has_extension(vt, name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    struct MockProcLoader {
        major_version: GlInt,
        errors: Rc<RefCell<VecDeque<GlEnum>>>,
        extensions_str: String,
        extensions_list: Vec<String>,
        requested_get_stringi: bool,
    }

    impl VlcGlProcLoader for MockProcLoader {
        fn get_proc_address(&mut self, symbol: &str) -> Option<VlcGlExtensionProc> {
            match symbol {
                "glGetString" => {
                    let s = self.extensions_str.clone();
                    Some(VlcGlExtensionProc::GetString(Box::new(move |pname| {
                        if pname == GL_EXTENSIONS {
                            Some(s.clone())
                        } else {
                            None
                        }
                    })))
                }
                "glGetStringi" => {
                    self.requested_get_stringi = true;
                    let list = self.extensions_list.clone();
                    Some(VlcGlExtensionProc::GetStringi(Box::new(move |pname, idx| {
                        if pname == GL_EXTENSIONS {
                            list.get(idx as usize).cloned()
                        } else {
                            None
                        }
                    })))
                }
                "glGetIntegerv" => {
                    let major = self.major_version;
                    let num_ext = self.extensions_list.len() as GlInt;
                    Some(VlcGlExtensionProc::GetIntegerv(Box::new(move |pname, out| {
                        *out = match pname {
                            GL_MAJOR_VERSION => major,
                            GL_NUM_EXTENSIONS => num_ext,
                            _ => 0,
                        };
                    })))
                }
                "glGetError" => {
                    let errs = Rc::clone(&self.errors);
                    Some(VlcGlExtensionProc::GetError(Box::new(move || {
                        errs.borrow_mut().pop_front().unwrap_or(GL_NO_ERROR)
                    })))
                }
                _ => None,
            }
        }
    }

    struct MockShader {
        shader_type: GlEnum,
        source: String,
        compiled: bool,
        info_log: String,
    }

    struct MockProgram {
        attached: Vec<GlUint>,
        linked: bool,
        info_log: String,
    }

    struct MockOpenglVtable {
        next_id: GlUint,
        shaders: HashMap<GlUint, MockShader>,
        programs: HashMap<GlUint, MockProgram>,
        fail_fragment: bool,
        deleted_shaders: Vec<GlUint>,
        deleted_programs: Vec<GlUint>,
    }

    impl MockOpenglVtable {
        fn new(fail_fragment: bool) -> Self {
            Self {
                next_id: 1,
                shaders: HashMap::new(),
                programs: HashMap::new(),
                fail_fragment,
                deleted_shaders: Vec::new(),
                deleted_programs: Vec::new(),
            }
        }
    }

    impl OpenglVtable for MockOpenglVtable {
        fn create_shader(&mut self, shader_type: GlEnum) -> GlUint {
            let id = self.next_id;
            self.next_id += 1;
            self.shaders.insert(
                id,
                MockShader {
                    shader_type,
                    source: String::new(),
                    compiled: false,
                    info_log: String::new(),
                },
            );
            id
        }

        fn shader_source(&mut self, shader: GlUint, sources: &[&str]) {
            if let Some(s) = self.shaders.get_mut(&shader) {
                s.source = sources.concat();
            }
        }

        fn compile_shader(&mut self, shader: GlUint) {
            let fail = self.fail_fragment;
            if let Some(s) = self.shaders.get_mut(&shader) {
                if fail && s.shader_type == GL_FRAGMENT_SHADER {
                    s.compiled = false;
                    s.info_log = "syntax error".to_owned();
                } else {
                    s.compiled = true;
                }
            }
        }

        fn delete_shader(&mut self, shader: GlUint) {
            self.deleted_shaders.push(shader);
            self.shaders.remove(&shader);
        }

        fn get_shader_iv(&self, shader: GlUint, pname: GlEnum) -> GlInt {
            let Some(s) = self.shaders.get(&shader) else {
                return 0;
            };
            match pname {
                GL_COMPILE_STATUS => {
                    if s.compiled {
                        GL_TRUE
                    } else {
                        GL_FALSE
                    }
                }
                GL_INFO_LOG_LENGTH => s.info_log.len() as GlInt,
                GL_SHADER_SOURCE_LENGTH => s.source.len() as GlInt,
                GL_SHADER_TYPE => s.shader_type as GlInt,
                _ => 0,
            }
        }

        fn get_shader_info_log(&self, shader: GlUint) -> String {
            self.shaders
                .get(&shader)
                .map(|s| s.info_log.clone())
                .unwrap_or_default()
        }

        fn get_shader_source(&self, shader: GlUint) -> String {
            self.shaders
                .get(&shader)
                .map(|s| s.source.clone())
                .unwrap_or_default()
        }

        fn create_program(&mut self) -> GlUint {
            let id = self.next_id;
            self.next_id += 1;
            self.programs.insert(
                id,
                MockProgram {
                    attached: Vec::new(),
                    linked: false,
                    info_log: String::new(),
                },
            );
            id
        }

        fn attach_shader(&mut self, program: GlUint, shader: GlUint) {
            if let Some(p) = self.programs.get_mut(&program) {
                p.attached.push(shader);
            }
        }

        fn link_program(&mut self, program: GlUint) {
            if let Some(p) = self.programs.get_mut(&program) {
                p.linked = p.attached.len() == 2;
            }
        }

        fn delete_program(&mut self, program: GlUint) {
            self.deleted_programs.push(program);
            self.programs.remove(&program);
        }

        fn get_program_iv(&self, program: GlUint, pname: GlEnum) -> GlInt {
            let Some(p) = self.programs.get(&program) else {
                return 0;
            };
            match pname {
                GL_LINK_STATUS => {
                    if p.linked {
                        GL_TRUE
                    } else {
                        GL_FALSE
                    }
                }
                GL_INFO_LOG_LENGTH => p.info_log.len() as GlInt,
                _ => 0,
            }
        }

        fn get_program_info_log(&self, program: GlUint) -> String {
            self.programs
                .get(&program)
                .map(|p| p.info_log.clone())
                .unwrap_or_default()
        }

        fn get_attached_shaders(&self, program: GlUint, max_count: GlSizei) -> Vec<GlUint> {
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
    fn identity_matrices_match_upstream_layout() {
        assert_eq!(MATRIX4_IDENTITY[0], 1.0);
        assert_eq!(MATRIX4_IDENTITY[5], 1.0);
        assert_eq!(MATRIX4_IDENTITY[10], 1.0);
        assert_eq!(MATRIX4_IDENTITY[15], 1.0);
        assert_eq!(MATRIX4_IDENTITY.iter().filter(|&&v| v == 1.0).count(), 4);

        assert_eq!(MATRIX2x3_IDENTITY, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        assert_eq!(MATRIX2X3_IDENTITY, MATRIX2x3_IDENTITY);
    }

    #[test]
    fn version_major_drains_errors_and_falls_back_to_2() {
        let errors = Rc::new(RefCell::new(VecDeque::from([0x0500, 0x0501])));
        let mut loader = MockProcLoader {
            major_version: 4,
            errors: Rc::clone(&errors),
            extensions_str: "GL_ARB_foo GL_EXT_bar".to_owned(),
            extensions_list: Vec::new(),
            requested_get_stringi: false,
        };
        let mut vt = VlcGlExtensionVt::new();
        vlc_gl_LoadExtensionFunctions(&mut loader, &mut vt);

        // Error queue caused fallback to version 2 and must be completely drained.
        assert!(errors.borrow().is_empty());
        assert!(!loader.requested_get_stringi);
        assert!(vt.GetStringi.is_none());
        assert!(vlc_gl_HasExtension(&mut vt, "GL_ARB_foo"));
        assert!(!vlc_gl_HasExtension(&mut vt, "GL_ARB_f"));
    }

    #[test]
    fn extension_detection_uses_get_stringi_for_gl3_plus() {
        let errors = Rc::new(RefCell::new(VecDeque::new()));
        let mut loader = MockProcLoader {
            major_version: 3,
            errors,
            extensions_str: String::new(),
            extensions_list: vec![
                "GL_ARB_pixel_buffer_object".to_owned(),
                "GL_EXT_unpack_subimage".to_owned(),
            ],
            requested_get_stringi: false,
        };
        let mut vt = VlcGlExtensionVt::new();
        vlc_gl_LoadExtensionFunctions(&mut loader, &mut vt);

        assert!(loader.requested_get_stringi);
        assert!(vt.GetStringi.is_some());
        assert!(vlc_gl_HasExtension(&mut vt, "GL_EXT_unpack_subimage"));
        assert!(!vlc_gl_HasExtension(&mut vt, "GL_EXT_unpack"));
    }

    #[test]
    fn build_program_succeeds_and_logs_failures_cleanly() {
        let mut log = Vec::new();
        let mut vt_ok = MockOpenglVtable::new(false);
        let prog = vlc_gl_BuildProgram(
            &mut log,
            &mut vt_ok,
            &["void main() {}"],
            &["void main() {}"],
        );
        assert_ne!(prog, 0);
        assert!(log.is_empty());
        assert_eq!(vt_ok.deleted_shaders.len(), 2);

        let mut log_err = Vec::new();
        let mut vt_fail = MockOpenglVtable::new(true);
        let prog_fail = vlc_gl_BuildProgram(
            &mut log_err,
            &mut vt_fail,
            &["void main() {}"],
            &["line1\n", "bad_code();"],
        );
        assert_eq!(prog_fail, 0);
        assert!(log_err.iter().any(|m| m.contains("1: line1")));
        assert!(log_err.iter().any(|m| m.contains("Failed to compile shader")));
        assert_eq!(vt_fail.deleted_shaders.len(), 2);
    }

    #[test]
    fn wrap_opengl_filter_sets_and_restores_var_and_cfg() {
        let mut filter = VlcGlFilter::new(Some("original_cfg".to_owned()));
        let module = vlc_gl_WrapOpenGLFilter(&mut filter, "mock_gl_filter", |f, cap, name, strict| {
            assert_eq!(cap, "video filter");
            assert_eq!(name, "opengl");
            assert!(strict);
            assert!(f.p_cfg.is_none());
            let val = f.vars.get("opengl-filter").cloned();
            assert_eq!(val, Some(VlcValue::String("mock_gl_filter".to_owned())));
            Ok(VlcGlModule {
                capability: cap.to_owned(),
                name: name.to_owned(),
                opengl_filter: Some("mock_gl_filter".to_owned()),
            })
        })
        .expect("module load should succeed");

        assert_eq!(module.name, "opengl");
        assert_eq!(filter.p_cfg.as_deref(), Some("original_cfg"));
        assert!(!filter.vars.contains_key("opengl-filter"));
    }
}
