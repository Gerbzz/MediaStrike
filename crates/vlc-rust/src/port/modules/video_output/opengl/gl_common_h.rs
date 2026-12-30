//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/gl_common.h`.
//!
//! Copyright (C) 2019 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::fmt;

use crate::prelude::*;

/// Maximum number of picture planes/textures managed in VLC's OpenGL pipeline.
pub const VLCGL_PICTURE_MAX: usize = 128;

// ---------------------------------------------------------------------------
// OpenGL scalar type aliases (safe pure-Rust equivalents of GL/GLES typedefs)
// ---------------------------------------------------------------------------

#[allow(non_camel_case_types)]
pub type GLenum = u32;
#[allow(non_camel_case_types)]
pub type GLuint = u32;
#[allow(non_camel_case_types)]
pub type GLint = i32;
#[allow(non_camel_case_types)]
pub type GLsizei = i32;
#[allow(non_camel_case_types)]
pub type GLsizeiptr = isize;
#[allow(non_camel_case_types)]
pub type GLintptr = isize;
#[allow(non_camel_case_types)]
pub type GLbitfield = u32;
#[allow(non_camel_case_types)]
pub type GLfloat = f32;
#[allow(non_camel_case_types)]
pub type GLboolean = u8;
#[allow(non_camel_case_types)]
pub type GLubyte = u8;
#[allow(non_camel_case_types)]
pub type GLuint64 = u64;

pub const GL_FALSE: GLboolean = 0;
pub const GL_TRUE: GLboolean = 1;

// ---------------------------------------------------------------------------
// OpenGL constants defined/ensured by `gl_common.h`
// ---------------------------------------------------------------------------

pub const GL_MAJOR_VERSION: GLenum = 0x821B;
pub const GL_MINOR_VERSION: GLenum = 0x821C;

pub const GL_TEXTURE_RECTANGLE: GLenum = 0x84F5;
pub const GL_TEXTURE_EXTERNAL_OES: GLenum = 0x8D65;
pub const GL_RED: GLenum = 0x1903;
pub const GL_RG: GLenum = 0x8227;
pub const GL_R16: GLenum = 0x822A;
pub const GL_R16UI: GLenum = 0x8234;
pub const GL_R16F: GLenum = 0x822D;
pub const GL_BGRA: GLenum = 0x80E1;
pub const GL_RG16: GLenum = 0x822C;
pub const GL_RGBA8: GLenum = 0x8058;
pub const GL_LUMINANCE16: GLenum = 0x8042;
pub const GL_LUMINANCE16_ALPHA16: GLenum = 0x8048;
pub const GL_R8: GLenum = 0x8229;
pub const GL_RG8: GLenum = 0x822B;
pub const GL_RG_INTEGER: GLenum = 0x8228;
pub const GL_RED_INTEGER: GLenum = 0x8D94;
pub const GL_RG16UI: GLenum = 0x823A;
pub const GL_TEXTURE_RED_SIZE: GLenum = 0x805C;
pub const GL_TEXTURE_LUMINANCE_SIZE: GLenum = 0x8060;
pub const GL_TEXTURE_WRAP_R: GLenum = 0x8072;
pub const GL_CLAMP_TO_EDGE: GLenum = 0x812F;
pub const GL_UNPACK_ROW_LENGTH: GLenum = 0x0CF2;
pub const GL_PIXEL_UNPACK_BUFFER: GLenum = 0x88EC;
pub const GL_DYNAMIC_DRAW: GLenum = 0x88E8;
pub const GL_HALF_FLOAT: GLenum = 0x140B;

pub const GL_READ_FRAMEBUFFER: GLenum = 0x8CA8;
pub const GL_READ_FRAMEBUFFER_BINDING: GLenum = 0x8CAA;
pub const GL_DRAW_FRAMEBUFFER: GLenum = 0x8CA9;
pub const GL_DRAW_FRAMEBUFFER_BINDING: GLenum = 0x8CA6;
pub const GL_MULTISAMPLE: GLenum = 0x809D;

pub const GL_COLOR_ATTACHMENT0: GLenum = 0x8CE0;
pub const GL_COLOR_ATTACHMENT1: GLenum = 0x8CE1;
pub const GL_COLOR_ATTACHMENT2: GLenum = 0x8CE2;
pub const GL_COLOR_ATTACHMENT3: GLenum = 0x8CE3;
pub const GL_COLOR_ATTACHMENT4: GLenum = 0x8CE4;
pub const GL_COLOR_ATTACHMENT5: GLenum = 0x8CE5;
pub const GL_COLOR_ATTACHMENT6: GLenum = 0x8CE6;
pub const GL_COLOR_ATTACHMENT7: GLenum = 0x8CE7;

pub const GL_PIXEL_PACK_BUFFER: GLenum = 0x88EB;
pub const GL_PACK_ROW_LENGTH: GLenum = 0x0D02;
pub const GL_STREAM_READ: GLenum = 0x88E1;
pub const GL_NUM_EXTENSIONS: GLenum = 0x821D;

// Standard OpenGL error codes checked by `GL_ASSERT_NOERROR`.
pub const GL_NO_ERROR: GLenum = 0x0000;
pub const GL_INVALID_ENUM: GLenum = 0x0500;
pub const GL_INVALID_VALUE: GLenum = 0x0501;
pub const GL_INVALID_OPERATION: GLenum = 0x0502;
pub const GL_OUT_OF_MEMORY: GLenum = 0x0505;
pub const GL_INVALID_FRAMEBUFFER_OPERATION: GLenum = 0x0506;

/// Maps a zero-based color attachment index (`0..=7`) to its `GL_COLOR_ATTACHMENT*` constant.
pub const fn gl_color_attachment(index: u32) -> Option<GLenum> {
    match index {
        0 => Some(GL_COLOR_ATTACHMENT0),
        1 => Some(GL_COLOR_ATTACHMENT1),
        2 => Some(GL_COLOR_ATTACHMENT2),
        3 => Some(GL_COLOR_ATTACHMENT3),
        4 => Some(GL_COLOR_ATTACHMENT4),
        5 => Some(GL_COLOR_ATTACHMENT5),
        6 => Some(GL_COLOR_ATTACHMENT6),
        7 => Some(GL_COLOR_ATTACHMENT7),
        _ => None,
    }
}

/// Target OpenGL API flavor (`USE_OPENGL_ES2` vs desktop OpenGL).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum GlProfile {
    #[default]
    OpenGl,
    OpenGlEs2,
}

/// Opaque synchronization fence handle (`GLsync`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct GlSync(pub u64);

/// OpenGL error status decoded from `GetError()`, matching `GL_ASSERT_NOERROR`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GlError {
    NoError,
    InvalidEnum,
    InvalidValue,
    InvalidOperation,
    InvalidFramebufferOperation,
    OutOfMemory,
    Unknown(GLenum),
}

impl GlError {
    /// Decodes a raw `GLenum` error code returned by `GetError()`.
    pub const fn from_gl_enum(code: GLenum) -> Self {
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

    /// Returns the underlying `GLenum` error code.
    pub const fn as_gl_enum(self) -> GLenum {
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

    /// Returns `true` when no OpenGL error occurred.
    pub const fn is_ok(self) -> bool {
        matches!(self, Self::NoError)
    }

    /// Returns the symbolic OpenGL error name used in `GL_ASSERT_NOERROR`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoError => "GL_NO_ERROR",
            Self::InvalidEnum => "GL_INVALID_ENUM",
            Self::InvalidValue => "GL_INVALID_VALUE",
            Self::InvalidOperation => "GL_INVALID_OPERATION",
            Self::InvalidFramebufferOperation => "GL_INVALID_FRAMEBUFFER_OPERATION",
            Self::OutOfMemory => "GL_OUT_OF_MEMORY",
            Self::Unknown(_) => "GL_UNKNOWN_ERROR",
        }
    }
}

impl fmt::Display for GlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unknown(code) => write!(f, "GL_UNKNOWN_ERROR (0x{code:04x})"),
            _ => f.write_str(self.as_str()),
        }
    }
}

impl std::error::Error for GlError {}

impl From<GlError> for VlcError {
    fn from(err: GlError) -> Self {
        VlcError::Generic(err.to_string())
    }
}

/// Safe source descriptor for `TexImage2D` / `TexSubImage2D` pixel uploads.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum GlPixelSource<'a> {
    /// No pixel payload (`NULL`), e.g. allocating an empty texture.
    None,
    /// Client-side pixel bytes.
    Client(&'a [u8]),
    /// Byte offset into the currently bound `GL_PIXEL_UNPACK_BUFFER`.
    PboOffset(usize),
}

/// Safe destination descriptor for `ReadPixels`.
#[derive(Debug)]
pub enum GlPixelReadTarget<'a> {
    /// Write pixels into a client-side buffer.
    Client(&'a mut [u8]),
    /// Write pixels at a byte offset into the bound `GL_PIXEL_PACK_BUFFER`.
    PboOffset(usize),
}

/// Safe index source descriptor for `DrawElements`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum GlIndexSource<'a> {
    /// Client-side index bytes.
    Client(&'a [u8]),
    /// Byte offset into the currently bound `GL_ELEMENT_ARRAY_BUFFER`.
    BufferOffset(usize),
}

/// Availability flags for optional (`/* can be NULL */`) entries in `opengl_vtable_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct GlOptionalSupport {
    pub get_tex_level_parameteriv: bool,
    pub tex_envf: bool,
    pub buffer_sub_data: bool,
    pub buffer_storage: bool,
    pub map_buffer_range: bool,
    pub flush_mapped_buffer_range: bool,
    pub map_buffer: bool,
    pub unmap_buffer: bool,
    pub sync: bool,
    pub get_stringi: bool,
}

impl GlOptionalSupport {
    /// Returns `true` if desktop-GL-only core functions (`GetTexLevelParameteriv`, `TexEnvf`) exist.
    pub const fn has_desktop_gl_core(self) -> bool {
        self.get_tex_level_parameteriv && self.tex_envf
    }

    /// Returns `true` if persistent buffer mapping and fence sync are supported.
    pub const fn supports_persistent_mapping(self) -> bool {
        self.buffer_storage
            && self.map_buffer_range
            && self.flush_mapped_buffer_range
            && self.unmap_buffer
            && self.sync
    }

    /// Returns `true` if PBO uploads via `BufferSubData` or `MapBufferRange` are supported.
    pub const fn supports_pbo_upload(self) -> bool {
        self.buffer_sub_data || (self.map_buffer_range && self.unmap_buffer)
    }
}

/// Safe pure-Rust equivalent of VLC's `opengl_vtable_t` function-pointer table.
///
/// Required OpenGL / OpenGL ES core, shader, program, buffer, vertex array, and
/// framebuffer operations are trait methods; nullable entry points from
/// `opengl_vtable_t` default to `Err(VlcError::Unsupported(...))`.
#[allow(clippy::too_many_arguments)]
pub trait OpenGlVtable {
    /// Returns the OpenGL profile (`OpenGl` or `OpenGlEs2`).
    fn profile(&self) -> GlProfile {
        GlProfile::OpenGl
    }

    /// Reports which optional (`/* can be NULL */`) vtable methods are supported.
    fn optional_support(&self) -> GlOptionalSupport {
        GlOptionalSupport::default()
    }

    // -----------------------------------------------------------------------
    // GL / GLES core functions
    // -----------------------------------------------------------------------

    fn bind_texture(&mut self, target: GLenum, texture: GLuint);
    fn blend_func(&mut self, sfactor: GLenum, dfactor: GLenum);
    fn clear_color(&mut self, red: GLfloat, green: GLfloat, blue: GLfloat, alpha: GLfloat);
    fn clear(&mut self, mask: GLbitfield);
    fn delete_textures(&mut self, textures: &[GLuint]);
    fn depth_mask(&mut self, flag: GLboolean);
    fn disable(&mut self, cap: GLenum);
    fn draw_arrays(&mut self, mode: GLenum, first: GLint, count: GLsizei);
    fn draw_elements(
        &mut self,
        mode: GLenum,
        count: GLsizei,
        elem_type: GLenum,
        indices: GlIndexSource<'_>,
    );
    fn enable(&mut self, cap: GLenum);
    fn finish(&mut self);
    fn flush(&mut self);
    fn gen_textures(&mut self, textures: &mut [GLuint]);
    fn get_error(&mut self) -> GLenum;
    fn get_integerv(&mut self, pname: GLenum, data: &mut [GLint]);
    fn get_string(&mut self, name: GLenum) -> Option<String>;
    fn pixel_storei(&mut self, pname: GLenum, param: GLint);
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
        pixels: GlPixelSource<'_>,
    );
    fn tex_parameterf(&mut self, target: GLenum, pname: GLenum, param: GLfloat);
    fn tex_parameteri(&mut self, target: GLenum, pname: GLenum, param: GLint);
    fn tex_sub_image_2d(
        &mut self,
        target: GLenum,
        level: GLint,
        xoffset: GLint,
        yoffset: GLint,
        width: GLsizei,
        height: GLsizei,
        format: GLenum,
        pixel_type: GLenum,
        pixels: GlPixelSource<'_>,
    );
    fn viewport(&mut self, x: GLint, y: GLint, width: GLsizei, height: GLsizei);

    // -----------------------------------------------------------------------
    // GL only core functions: NULL for GLES2
    // -----------------------------------------------------------------------

    fn get_tex_level_parameteriv(
        &mut self,
        target: GLenum,
        level: GLint,
        pname: GLenum,
        params: &mut [GLint],
    ) -> VlcResult<()> {
        let _ = (target, level, pname, params);
        Err(VlcError::Unsupported("glGetTexLevelParameteriv not available".into()))
    }

    fn tex_envf(&mut self, target: GLenum, pname: GLenum, param: GLfloat) -> VlcResult<()> {
        let _ = (target, pname, param);
        Err(VlcError::Unsupported("glTexEnvf not available".into()))
    }

    // -----------------------------------------------------------------------
    // Shader commands
    // -----------------------------------------------------------------------

    fn create_shader(&mut self, shader_type: GLenum) -> GLuint;
    fn shader_source(&mut self, shader: GLuint, sources: &[&str]);
    fn compile_shader(&mut self, shader: GLuint);
    fn attach_shader(&mut self, program: GLuint, shader: GLuint);
    fn delete_shader(&mut self, shader: GLuint);

    // -----------------------------------------------------------------------
    // Shader log commands
    // -----------------------------------------------------------------------

    fn get_programiv(&mut self, program: GLuint, pname: GLenum, params: &mut [GLint]);
    fn get_shaderiv(&mut self, shader: GLuint, pname: GLenum, params: &mut [GLint]);
    fn get_program_info_log(&mut self, program: GLuint, max_length: GLsizei) -> String;
    fn get_shader_info_log(&mut self, shader: GLuint, max_length: GLsizei) -> String;
    fn get_shader_source(&mut self, shader: GLuint, buf_size: GLsizei) -> String;

    // -----------------------------------------------------------------------
    // Shader variables commands
    // -----------------------------------------------------------------------

    fn get_uniform_location(&mut self, program: GLuint, name: &str) -> GLint;
    fn get_attrib_location(&mut self, program: GLuint, name: &str) -> GLint;
    fn vertex_attrib_pointer(
        &mut self,
        index: GLuint,
        size: GLint,
        elem_type: GLenum,
        normalized: GLboolean,
        stride: GLsizei,
        offset: usize,
    );
    fn enable_vertex_attrib_array(&mut self, index: GLuint);
    fn uniform_matrix4fv(
        &mut self,
        location: GLint,
        count: GLsizei,
        transpose: GLboolean,
        value: &[GLfloat],
    );
    fn uniform_matrix3fv(
        &mut self,
        location: GLint,
        count: GLsizei,
        transpose: GLboolean,
        value: &[GLfloat],
    );
    fn uniform_matrix2fv(
        &mut self,
        location: GLint,
        count: GLsizei,
        transpose: GLboolean,
        value: &[GLfloat],
    );
    fn uniform4fv(&mut self, location: GLint, count: GLsizei, value: &[GLfloat]);
    fn uniform3fv(&mut self, location: GLint, count: GLsizei, value: &[GLfloat]);
    fn uniform2fv(&mut self, location: GLint, count: GLsizei, value: &[GLfloat]);
    fn uniform1fv(&mut self, location: GLint, count: GLsizei, value: &[GLfloat]);
    fn uniform4f(
        &mut self,
        location: GLint,
        v0: GLfloat,
        v1: GLfloat,
        v2: GLfloat,
        v3: GLfloat,
    );
    fn uniform3f(&mut self, location: GLint, v0: GLfloat, v1: GLfloat, v2: GLfloat);
    fn uniform2f(&mut self, location: GLint, v0: GLfloat, v1: GLfloat);
    fn uniform1f(&mut self, location: GLint, v0: GLfloat);
    fn uniform1i(&mut self, location: GLint, v0: GLint);

    // -----------------------------------------------------------------------
    // Program commands
    // -----------------------------------------------------------------------

    fn create_program(&mut self) -> GLuint;
    fn link_program(&mut self, program: GLuint);
    fn use_program(&mut self, program: GLuint);
    fn delete_program(&mut self, program: GLuint);
    fn get_attached_shaders(&mut self, program: GLuint, max_count: GLsizei) -> Vec<GLuint>;

    // -----------------------------------------------------------------------
    // Texture commands
    // -----------------------------------------------------------------------

    fn active_texture(&mut self, texture: GLenum);

    // -----------------------------------------------------------------------
    // Buffers commands
    // -----------------------------------------------------------------------

    fn gen_buffers(&mut self, buffers: &mut [GLuint]);
    fn bind_buffer(&mut self, target: GLenum, buffer: GLuint);
    fn buffer_data(
        &mut self,
        target: GLenum,
        size: GLsizeiptr,
        data: Option<&[u8]>,
        usage: GLenum,
    );
    fn delete_buffers(&mut self, buffers: &[GLuint]);

    // -----------------------------------------------------------------------
    // Vertex arrays commands
    // -----------------------------------------------------------------------

    fn gen_vertex_arrays(&mut self, arrays: &mut [GLuint]);
    fn bind_vertex_array(&mut self, array: GLuint);
    fn delete_vertex_arrays(&mut self, arrays: &[GLuint]);

    // -----------------------------------------------------------------------
    // Framebuffers commands
    // -----------------------------------------------------------------------

    fn get_framebuffer_attachment_parameteriv(
        &mut self,
        target: GLenum,
        attachment: GLenum,
        pname: GLenum,
        params: &mut [GLint],
    );
    fn gen_framebuffers(&mut self, framebuffers: &mut [GLuint]);
    fn delete_framebuffers(&mut self, framebuffers: &[GLuint]);
    fn bind_framebuffer(&mut self, target: GLenum, framebuffer: GLuint);
    fn framebuffer_texture_2d(
        &mut self,
        target: GLenum,
        attachment: GLenum,
        textarget: GLenum,
        texture: GLuint,
        level: GLint,
    );
    fn check_framebuffer_status(&mut self, target: GLenum) -> GLenum;
    fn gen_renderbuffers(&mut self, renderbuffers: &mut [GLuint]);
    fn delete_renderbuffers(&mut self, renderbuffers: &[GLuint]);
    fn bind_renderbuffer(&mut self, target: GLenum, renderbuffer: GLuint);
    fn renderbuffer_storage_multisample(
        &mut self,
        target: GLenum,
        samples: GLsizei,
        internalformat: GLenum,
        width: GLsizei,
        height: GLsizei,
    );
    fn framebuffer_renderbuffer(
        &mut self,
        target: GLenum,
        attachment: GLenum,
        renderbuffertarget: GLenum,
        renderbuffer: GLuint,
    );
    fn blit_framebuffer(
        &mut self,
        src_x0: GLint,
        src_y0: GLint,
        src_x1: GLint,
        src_y1: GLint,
        dst_x0: GLint,
        dst_y0: GLint,
        dst_x1: GLint,
        dst_y1: GLint,
        mask: GLbitfield,
        filter: GLenum,
    );

    fn read_pixels(
        &mut self,
        x: GLint,
        y: GLint,
        width: GLsizei,
        height: GLsizei,
        format: GLenum,
        pixel_type: GLenum,
        target: GlPixelReadTarget<'_>,
    );

    // -----------------------------------------------------------------------
    // Commands used for PBO and/or Persistent mapping (nullable in C)
    // -----------------------------------------------------------------------

    fn buffer_sub_data(
        &mut self,
        target: GLenum,
        offset: GLintptr,
        data: &[u8],
    ) -> VlcResult<()> {
        let _ = (target, offset, data);
        Err(VlcError::Unsupported("glBufferSubData not available".into()))
    }

    fn buffer_storage(
        &mut self,
        target: GLenum,
        size: GLsizeiptr,
        data: Option<&[u8]>,
        flags: GLbitfield,
    ) -> VlcResult<()> {
        let _ = (target, size, data, flags);
        Err(VlcError::Unsupported("glBufferStorage not available".into()))
    }

    fn map_buffer_range(
        &mut self,
        target: GLenum,
        offset: GLintptr,
        length: GLsizeiptr,
        access: GLbitfield,
    ) -> VlcResult<&mut [u8]> {
        let _ = (target, offset, length, access);
        Err(VlcError::Unsupported("glMapBufferRange not available".into()))
    }

    fn flush_mapped_buffer_range(
        &mut self,
        target: GLenum,
        offset: GLintptr,
        length: GLsizeiptr,
    ) -> VlcResult<()> {
        let _ = (target, offset, length);
        Err(VlcError::Unsupported("glFlushMappedBufferRange not available".into()))
    }

    fn map_buffer(&mut self, target: GLenum, access: GLenum) -> VlcResult<&mut [u8]> {
        let _ = (target, access);
        Err(VlcError::Unsupported("glMapBuffer not available".into()))
    }

    fn unmap_buffer(&mut self, target: GLenum) -> VlcResult<GLboolean> {
        let _ = target;
        Err(VlcError::Unsupported("glUnmapBuffer not available".into()))
    }

    fn fence_sync(&mut self, condition: GLenum, flags: GLbitfield) -> VlcResult<GlSync> {
        let _ = (condition, flags);
        Err(VlcError::Unsupported("glFenceSync not available".into()))
    }

    fn delete_sync(&mut self, sync: GlSync) -> VlcResult<()> {
        let _ = sync;
        Err(VlcError::Unsupported("glDeleteSync not available".into()))
    }

    fn client_wait_sync(
        &mut self,
        sync: GlSync,
        flags: GLbitfield,
        timeout: GLuint64,
    ) -> VlcResult<GLenum> {
        let _ = (sync, flags, timeout);
        Err(VlcError::Unsupported("glClientWaitSync not available".into()))
    }

    /// Optional indexed extension query (`GetStringi`).
    fn get_stringi(&mut self, name: GLenum, index: GLint) -> VlcResult<Option<String>> {
        let _ = (name, index);
        Err(VlcError::Unsupported("glGetStringi not available".into()))
    }
}

/// Checks `vt.get_error()` and returns `Err(GlError)` if an OpenGL error is pending.
pub fn gl_check_error(vt: &mut dyn OpenGlVtable) -> Result<(), GlError> {
    let err = GlError::from_gl_enum(vt.get_error());
    if err.is_ok() { Ok(()) } else { Err(err) }
}

/// Debug-only OpenGL error assertion mirroring `GL_ASSERT_NOERROR(vt)`.
pub fn gl_assert_noerror(vt: &mut dyn OpenGlVtable) {
    if cfg!(debug_assertions) {
        if let Err(err) = gl_check_error(vt) {
            panic!("{}", err.as_str());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockGl {
        pending_error: GLenum,
        bound_texture: GLuint,
        next_id: GLuint,
        pbo_storage: Vec<u8>,
        support: GlOptionalSupport,
    }

    impl MockGl {
        fn new(pending_error: GLenum) -> Self {
            Self {
                pending_error,
                bound_texture: 0,
                next_id: 1,
                pbo_storage: vec![0; 16],
                support: GlOptionalSupport {
                    get_tex_level_parameteriv: true,
                    tex_envf: true,
                    buffer_sub_data: true,
                    buffer_storage: true,
                    map_buffer_range: true,
                    flush_mapped_buffer_range: true,
                    map_buffer: true,
                    unmap_buffer: true,
                    sync: true,
                    get_stringi: true,
                },
            }
        }
    }

    impl OpenGlVtable for MockGl {
        fn optional_support(&self) -> GlOptionalSupport {
            self.support
        }

        fn bind_texture(&mut self, _target: GLenum, texture: GLuint) {
            self.bound_texture = texture;
        }
        fn blend_func(&mut self, _sfactor: GLenum, _dfactor: GLenum) {}
        fn clear_color(&mut self, _r: GLfloat, _g: GLfloat, _b: GLfloat, _a: GLfloat) {}
        fn clear(&mut self, _mask: GLbitfield) {}
        fn delete_textures(&mut self, _textures: &[GLuint]) {}
        fn depth_mask(&mut self, _flag: GLboolean) {}
        fn disable(&mut self, _cap: GLenum) {}
        fn draw_arrays(&mut self, _mode: GLenum, _first: GLint, _count: GLsizei) {}
        fn draw_elements(
            &mut self,
            _mode: GLenum,
            _count: GLsizei,
            _elem_type: GLenum,
            _indices: GlIndexSource<'_>,
        ) {
        }
        fn enable(&mut self, _cap: GLenum) {}
        fn finish(&mut self) {}
        fn flush(&mut self) {}
        fn gen_textures(&mut self, textures: &mut [GLuint]) {
            for slot in textures {
                *slot = self.next_id;
                self.next_id += 1;
            }
        }
        fn get_error(&mut self) -> GLenum {
            let err = self.pending_error;
            self.pending_error = GL_NO_ERROR;
            err
        }
        fn get_integerv(&mut self, pname: GLenum, data: &mut [GLint]) {
            if let Some(first) = data.first_mut() {
                *first = match pname {
                    GL_MAJOR_VERSION => 4,
                    GL_MINOR_VERSION => 6,
                    _ => 0,
                };
            }
        }
        fn get_string(&mut self, _name: GLenum) -> Option<String> {
            Some("MockGL 4.6".into())
        }
        fn pixel_storei(&mut self, _pname: GLenum, _param: GLint) {}
        fn tex_image_2d(
            &mut self,
            _target: GLenum,
            _level: GLint,
            _internalformat: GLint,
            _width: GLsizei,
            _height: GLsizei,
            _border: GLint,
            _format: GLenum,
            _pixel_type: GLenum,
            _pixels: GlPixelSource<'_>,
        ) {
        }
        fn tex_parameterf(&mut self, _target: GLenum, _pname: GLenum, _param: GLfloat) {}
        fn tex_parameteri(&mut self, _target: GLenum, _pname: GLenum, _param: GLint) {}
        fn tex_sub_image_2d(
            &mut self,
            _target: GLenum,
            _level: GLint,
            _xoffset: GLint,
            _yoffset: GLint,
            _width: GLsizei,
            _height: GLsizei,
            _format: GLenum,
            _pixel_type: GLenum,
            _pixels: GlPixelSource<'_>,
        ) {
        }
        fn viewport(&mut self, _x: GLint, _y: GLint, _width: GLsizei, _height: GLsizei) {}
        fn create_shader(&mut self, _shader_type: GLenum) -> GLuint {
            1
        }
        fn shader_source(&mut self, _shader: GLuint, _sources: &[&str]) {}
        fn compile_shader(&mut self, _shader: GLuint) {}
        fn attach_shader(&mut self, _program: GLuint, _shader: GLuint) {}
        fn delete_shader(&mut self, _shader: GLuint) {}
        fn get_programiv(&mut self, _program: GLuint, _pname: GLenum, _params: &mut [GLint]) {}
        fn get_shaderiv(&mut self, _shader: GLuint, _pname: GLenum, _params: &mut [GLint]) {}
        fn get_program_info_log(&mut self, _program: GLuint, _max_length: GLsizei) -> String {
            String::new()
        }
        fn get_shader_info_log(&mut self, _shader: GLuint, _max_length: GLsizei) -> String {
            String::new()
        }
        fn get_shader_source(&mut self, _shader: GLuint, _buf_size: GLsizei) -> String {
            String::new()
        }
        fn get_uniform_location(&mut self, _program: GLuint, _name: &str) -> GLint {
            0
        }
        fn get_attrib_location(&mut self, _program: GLuint, _name: &str) -> GLint {
            0
        }
        fn vertex_attrib_pointer(
            &mut self,
            _index: GLuint,
            _size: GLint,
            _elem_type: GLenum,
            _normalized: GLboolean,
            _stride: GLsizei,
            _offset: usize,
        ) {
        }
        fn enable_vertex_attrib_array(&mut self, _index: GLuint) {}
        fn uniform_matrix4fv(
            &mut self,
            _location: GLint,
            _count: GLsizei,
            _transpose: GLboolean,
            _value: &[GLfloat],
        ) {
        }
        fn uniform_matrix3fv(
            &mut self,
            _location: GLint,
            _count: GLsizei,
            _transpose: GLboolean,
            _value: &[GLfloat],
        ) {
        }
        fn uniform_matrix2fv(
            &mut self,
            _location: GLint,
            _count: GLsizei,
            _transpose: GLboolean,
            _value: &[GLfloat],
        ) {
        }
        fn uniform4fv(&mut self, _location: GLint, _count: GLsizei, _value: &[GLfloat]) {}
        fn uniform3fv(&mut self, _location: GLint, _count: GLsizei, _value: &[GLfloat]) {}
        fn uniform2fv(&mut self, _location: GLint, _count: GLsizei, _value: &[GLfloat]) {}
        fn uniform1fv(&mut self, _location: GLint, _count: GLsizei, _value: &[GLfloat]) {}
        fn uniform4f(
            &mut self,
            _location: GLint,
            _v0: GLfloat,
            _v1: GLfloat,
            _v2: GLfloat,
            _v3: GLfloat,
        ) {
        }
        fn uniform3f(&mut self, _location: GLint, _v0: GLfloat, _v1: GLfloat, _v2: GLfloat) {}
        fn uniform2f(&mut self, _location: GLint, _v0: GLfloat, _v1: GLfloat) {}
        fn uniform1f(&mut self, _location: GLint, _v0: GLfloat) {}
        fn uniform1i(&mut self, _location: GLint, _v0: GLint) {}
        fn create_program(&mut self) -> GLuint {
            1
        }
        fn link_program(&mut self, _program: GLuint) {}
        fn use_program(&mut self, _program: GLuint) {}
        fn delete_program(&mut self, _program: GLuint) {}
        fn get_attached_shaders(&mut self, _program: GLuint, _max_count: GLsizei) -> Vec<GLuint> {
            Vec::new()
        }
        fn active_texture(&mut self, _texture: GLenum) {}
        fn gen_buffers(&mut self, _buffers: &mut [GLuint]) {}
        fn bind_buffer(&mut self, _target: GLenum, _buffer: GLuint) {}
        fn buffer_data(
            &mut self,
            _target: GLenum,
            _size: GLsizeiptr,
            _data: Option<&[u8]>,
            _usage: GLenum,
        ) {
        }
        fn delete_buffers(&mut self, _buffers: &[GLuint]) {}
        fn gen_vertex_arrays(&mut self, _arrays: &mut [GLuint]) {}
        fn bind_vertex_array(&mut self, _array: GLuint) {}
        fn delete_vertex_arrays(&mut self, _arrays: &[GLuint]) {}
        fn get_framebuffer_attachment_parameteriv(
            &mut self,
            _target: GLenum,
            _attachment: GLenum,
            _pname: GLenum,
            _params: &mut [GLint],
        ) {
        }
        fn gen_framebuffers(&mut self, _framebuffers: &mut [GLuint]) {}
        fn delete_framebuffers(&mut self, _framebuffers: &[GLuint]) {}
        fn bind_framebuffer(&mut self, _target: GLenum, _framebuffer: GLuint) {}
        fn framebuffer_texture_2d(
            &mut self,
            _target: GLenum,
            _attachment: GLenum,
            _textarget: GLenum,
            _texture: GLuint,
            _level: GLint,
        ) {
        }
        fn check_framebuffer_status(&mut self, _target: GLenum) -> GLenum {
            0x8CD5
        }
        fn gen_renderbuffers(&mut self, _renderbuffers: &mut [GLuint]) {}
        fn delete_renderbuffers(&mut self, _renderbuffers: &[GLuint]) {}
        fn bind_renderbuffer(&mut self, _target: GLenum, _renderbuffer: GLuint) {}
        fn renderbuffer_storage_multisample(
            &mut self,
            _target: GLenum,
            _samples: GLsizei,
            _internalformat: GLenum,
            _width: GLsizei,
            _height: GLsizei,
        ) {
        }
        fn framebuffer_renderbuffer(
            &mut self,
            _target: GLenum,
            _attachment: GLenum,
            _renderbuffertarget: GLenum,
            _renderbuffer: GLuint,
        ) {
        }
        fn blit_framebuffer(
            &mut self,
            _src_x0: GLint,
            _src_y0: GLint,
            _src_x1: GLint,
            _src_y1: GLint,
            _dst_x0: GLint,
            _dst_y0: GLint,
            _dst_x1: GLint,
            _dst_y1: GLint,
            _mask: GLbitfield,
            _filter: GLenum,
        ) {
        }
        fn read_pixels(
            &mut self,
            _x: GLint,
            _y: GLint,
            _width: GLsizei,
            _height: GLsizei,
            _format: GLenum,
            _pixel_type: GLenum,
            _target: GlPixelReadTarget<'_>,
        ) {
        }
        fn map_buffer_range(
            &mut self,
            _target: GLenum,
            offset: GLintptr,
            length: GLsizeiptr,
            _access: GLbitfield,
        ) -> VlcResult<&mut [u8]> {
            let start = usize::try_from(offset).map_err(|_| VlcError::InvalidArg("offset".into()))?;
            let len = usize::try_from(length).map_err(|_| VlcError::InvalidArg("length".into()))?;
            let end = start.checked_add(len).ok_or_else(|| VlcError::InvalidArg("overflow".into()))?;
            self.pbo_storage
                .get_mut(start..end)
                .ok_or_else(|| VlcError::InvalidArg("out of range".into()))
        }
    }

    #[test]
    fn constants_and_attachments_match_upstream() {
        assert_eq!(VLCGL_PICTURE_MAX, 128);
        assert_eq!(GL_MAJOR_VERSION, 0x821B);
        assert_eq!(GL_MINOR_VERSION, 0x821C);
        assert_eq!(GL_TEXTURE_RECTANGLE, 0x84F5);
        assert_eq!(GL_TEXTURE_EXTERNAL_OES, 0x8D65);
        assert_eq!(GL_PIXEL_UNPACK_BUFFER, 0x88EC);
        assert_eq!(GL_PIXEL_PACK_BUFFER, 0x88EB);
        assert_eq!(GL_NUM_EXTENSIONS, 0x821D);
        assert_eq!(gl_color_attachment(0), Some(GL_COLOR_ATTACHMENT0));
        assert_eq!(gl_color_attachment(7), Some(GL_COLOR_ATTACHMENT7));
        assert_eq!(gl_color_attachment(8), None);
    }

    #[test]
    fn gl_error_decoding_and_vtable_check() {
        let mut gl = MockGl::new(GL_INVALID_FRAMEBUFFER_OPERATION);
        let err = gl_check_error(&mut gl).unwrap_err();
        assert_eq!(err, GlError::InvalidFramebufferOperation);
        assert_eq!(err.as_gl_enum(), GL_INVALID_FRAMEBUFFER_OPERATION);
        assert_eq!(err.as_str(), "GL_INVALID_FRAMEBUFFER_OPERATION");
        assert!(matches!(VlcError::from(err), VlcError::Generic(_)));
        // Second call sees cleared GL_NO_ERROR.
        assert_eq!(gl_check_error(&mut gl), Ok(()));
        gl_assert_noerror(&mut gl);
    }

    #[test]
    fn optional_support_and_mapped_buffer_work() {
        let mut gl = MockGl::new(GL_NO_ERROR);
        assert!(gl.optional_support().has_desktop_gl_core());
        assert!(gl.optional_support().supports_persistent_mapping());
        assert!(gl.optional_support().supports_pbo_upload());

        let mapped = gl.map_buffer_range(GL_PIXEL_UNPACK_BUFFER, 4, 4, 0).unwrap();
        mapped.copy_from_slice(&[10, 20, 30, 40]);
        assert_eq!(&gl.pbo_storage[4..8], &[10, 20, 30, 40]);

        let mut tex = [0; 2];
        gl.gen_textures(&mut tex);
        assert_eq!(tex, [1, 2]);
        gl.bind_texture(GL_TEXTURE_RECTANGLE, tex[1]);
        assert_eq!(gl.bound_texture, 2);
    }

    #[test]
    fn default_optional_methods_return_unsupported() {
        let mut gl = MockGl::new(GL_NO_ERROR);
        assert!(matches!(
            gl.tex_envf(0, 0, 1.0),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(
            gl.fence_sync(0, 0),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(
            gl.get_stringi(GL_NUM_EXTENSIONS, 0),
            Err(VlcError::Unsupported(_))
        ));
    }
}
