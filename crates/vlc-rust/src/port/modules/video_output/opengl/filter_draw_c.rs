//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/filter_draw.c`.
//!
//! Copyright (C) 2020 VLC authors and VideoLAN
//! Copyright (C) 2020 Videolabs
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

use std::collections::HashMap;
use std::mem::size_of;

use crate::prelude::*;

/// Short description for the `draw-vflip` option.
pub const DRAW_VFLIP_SHORTTEXT: &str = "VFlip the video";

/// Long description for the `draw-vflip` option.
pub const DRAW_VFLIP_LONGTEXT: &str = "Apply a vertical flip to the video";

/// Configuration prefix for the draw OpenGL filter.
pub const DRAW_CFG_PREFIX: &str = "draw-";

/// Full configuration key for vertical flip.
pub const DRAW_VFLIP_OPTION: &str = "draw-vflip";

/// Module option names parsed from the VLC config chain.
pub const FILTER_OPTIONS: &[&str] = &["vflip"];

/// Module descriptor metadata mirroring `vlc_module_begin()` in `filter_draw.c`.
pub const MODULE_SHORTNAME: &str = "draw";
pub const MODULE_SHORTCUT: &str = "draw";
pub const MODULE_CAPABILITY: &str = "opengl filter";
pub const MODULE_SCORE: i32 = 0;

/// Standard OpenGL constants used by `filter_draw.c`.
pub const GL_NO_ERROR: u32 = 0;
pub const GL_TRIANGLE_STRIP: u32 = 0x0005;
pub const GL_FLOAT: u32 = 0x1406;
pub const GL_COLOR_BUFFER_BIT: u32 = 0x0000_4000;
pub const GL_ARRAY_BUFFER: u32 = 0x8892;
pub const GL_STATIC_DRAW: u32 = 0x88E4;

/// Number of vertices in the full-screen quad triangle strip.
pub const QUAD_VERTEX_COUNT: i32 = 4;

/// Number of floats per vertex (`vec2 vertex_pos` + `vec2 tex_coords_in`).
pub const VERTEX_FLOAT_STRIDE: usize = 4;

/// Vertex shader body from `filter_draw.c`.
pub const VERTEX_SHADER_BODY: &str = "\
#if __VERSION__ < 300\n\
attribute vec2 vertex_pos;\n\
attribute vec2 tex_coords_in;\n\
varying vec2 tex_coords;\n\
#else\n\
in vec2 vertex_pos;\n\
in vec2 tex_coords_in;\n\
out vec2 tex_coords;\n\
#endif\n\
void main() {\n\
  gl_Position = vec4(vertex_pos, 0.0, 1.0);\n\
  tex_coords = tex_coords_in;\n\
}\n";

/// Fragment shader body from `filter_draw.c`.
pub const FRAGMENT_SHADER_BODY: &str = "\
#if __VERSION__ < 300\n\
#define FragColor gl_FragColor\n\
varying vec2 tex_coords;\n\
#else\n\
in vec2 tex_coords;\n\
out vec4 FragColor;\n\
#endif\n\
void main() {\n\
  FragColor = vlc_texture(tex_coords);\n\
}\n";

/// Identity 2x3 column-major coordinate transform matrix (`MATRIX2x3_IDENTITY`).
pub const MATRIX2X3_IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// Output texture dimensions passed to `Open()` (`struct vlc_gl_tex_size`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct GlTexSize {
    pub width: u32,
    pub height: u32,
}

/// Per-picture metadata passed to `Draw()` (`struct vlc_gl_input_meta`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct GlInputMeta {
    pub pts: VlcTick,
    pub plane: u32,
    pub orientation: u32,
}

/// OpenGL picture state (`struct vlc_gl_picture`).
///
/// `mtx` stores a 2x3 affine matrix in column-major order `[a, d, b, e, c, f]`
/// mapping picture coordinates `[0, 1]^2` to texture coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct GlPicture {
    pub textures: [u32; 4],
    pub mtx: [f32; 6],
    pub mtx_has_changed: bool,
}

impl Default for GlPicture {
    fn default() -> Self {
        Self {
            textures: [0; 4],
            mtx: MATRIX2X3_IDENTITY,
            mtx_has_changed: true,
        }
    }
}

impl GlPicture {
    /// Converts `pic_coords` (packed `[x, y]` pairs) to texture coordinates in place,
    /// matching `vlc_gl_picture_ToTexCoords()`.
    pub fn to_tex_coords_in_place(&self, coords: &mut [f32]) -> VlcResult<()> {
        if coords.len() % 2 != 0 {
            return Err(VlcError::InvalidArg(
                "coordinate buffer length must be even".to_owned(),
            ));
        }
        let m = &self.mtx;
        // Column-major 2x3 matrix: MTX(row, col) = m[col * 2 + row]
        for pair in coords.chunks_exact_mut(2) {
            let x = pair[0];
            let y = pair[1];
            pair[0] = m[0] * x + m[2] * y + m[4];
            pair[1] = m[1] * x + m[3] * y + m[5];
        }
        Ok(())
    }
}

/// GLSL shader snippets exposed by a `vlc_gl_sampler`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct GlShaderSnippets {
    pub version: String,
    pub precision: String,
    pub extensions: Option<String>,
    pub body: String,
}

/// Key-value configuration chain mimicking `config_chain_t` + `var_InheritBool`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ConfigChain {
    entries: HashMap<String, VlcValue>,
}

impl ConfigChain {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, key: impl Into<String>, value: VlcValue) {
        self.entries.insert(key.into(), value);
    }

    /// Parses matching `options` under `prefix` from `raw_chain`, populating `parsed`.
    pub fn parse_into(
        prefix: &str,
        options: &[&str],
        raw_chain: &ConfigChain,
        parsed: &mut HashMap<String, VlcValue>,
    ) {
        for &opt in options {
            let prefixed = format!("{prefix}{opt}");
            if let Some(val) = raw_chain.entries.get(&prefixed) {
                parsed.insert(prefixed, val.clone());
            } else if let Some(val) = raw_chain.entries.get(opt) {
                parsed.insert(prefixed, val.clone());
            }
        }
    }

    /// Reads a boolean option with `default_val` fallback (`var_InheritBool`).
    pub fn inherit_bool(
        parsed: &HashMap<String, VlcValue>,
        name: &str,
        default_val: bool,
    ) -> bool {
        match parsed.get(name) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            Some(VlcValue::String(s)) => matches!(
                s.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            ),
            _ => default_val,
        }
    }
}

/// Trait abstracting `struct vlc_gl_sampler` operations used by `filter_draw.c`.
pub trait GlSampler {
    fn shader(&self) -> &GlShaderSnippets;
    fn fetch_locations(&mut self, program_id: u32);
    fn update(&mut self, pic: &GlPicture) -> VlcResult<()>;
    fn load(&mut self);
}

/// Trait abstracting `opengl_vtable_t` and `vlc_gl_BuildProgram` used by `filter_draw.c`.
pub trait GlApi {
    fn build_program(
        &mut self,
        vertex_sources: &[&str],
        fragment_sources: &[&str],
    ) -> VlcResult<u32>;
    fn get_attrib_location(&self, program_id: u32, name: &str) -> i32;
    fn gen_buffer(&mut self) -> u32;
    fn delete_buffer(&mut self, vbo: u32);
    fn delete_program(&mut self, program_id: u32);
    fn use_program(&mut self, program_id: u32);
    fn bind_buffer(&mut self, target: u32, buffer: u32);
    fn buffer_data_f32(&mut self, target: u32, data: &[f32], usage: u32);
    fn enable_vertex_attrib_array(&mut self, index: u32);
    fn vertex_attrib_pointer(
        &mut self,
        index: u32,
        size: i32,
        data_type: u32,
        normalized: bool,
        stride: usize,
        offset: usize,
    );
    fn clear(&mut self, mask: u32);
    fn draw_arrays(&mut self, mode: u32, first: i32, count: i32);
    fn get_error(&mut self) -> u32;
}

/// Attribute locations cached during `Open()` (`sys->loc`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DrawAttribLocations {
    pub vertex_pos: u32,
    pub tex_coords_in: u32,
}

/// Pure-Rust state of the OpenGL `draw` filter (`struct sys` in `filter_draw.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DrawFilter {
    program_id: u32,
    vbo: u32,
    loc: DrawAttribLocations,
    vflip: bool,
}

/// Assembles the vertex shader source slices matching `Open()` in `filter_draw.c`.
pub fn assemble_vertex_shader<'a>(shader: &'a GlShaderSnippets) -> [&'a str; 2] {
    [shader.version.as_str(), VERTEX_SHADER_BODY]
}

/// Assembles the fragment shader source slices matching `Open()` in `filter_draw.c`.
pub fn assemble_fragment_shader<'a>(shader: &'a GlShaderSnippets) -> [&'a str; 5] {
    let extensions = shader.extensions.as_deref().unwrap_or("");
    [
        shader.version.as_str(),
        extensions,
        shader.precision.as_str(),
        shader.body.as_str(),
        FRAGMENT_SHADER_BODY,
    ]
}

/// Computes the interleaved quad vertex buffer `[x, y, u, v; 4]` for a triangle strip.
pub fn build_quad_vertex_data(pic: &GlPicture, vflip: bool) -> VlcResult<[f32; 16]> {
    let mut coords = if vflip {
        [0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0]
    } else {
        [0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0]
    };

    pic.to_tex_coords_in_place(&mut coords)?;

    Ok([
        -1.0, 1.0, coords[0], coords[1],
        -1.0, -1.0, coords[2], coords[3],
        1.0, 1.0, coords[4], coords[5],
        1.0, -1.0, coords[6], coords[7],
    ])
}

impl DrawFilter {
    /// Opens and initializes the `draw` OpenGL filter (`Open()` in `filter_draw.c`).
    pub fn open<G: GlApi, S: GlSampler>(
        gl: &mut G,
        sampler: &mut S,
        config: &ConfigChain,
        _size_out: Option<&mut GlTexSize>,
    ) -> VlcResult<Self> {
        let mut parsed = HashMap::new();
        ConfigChain::parse_into(DRAW_CFG_PREFIX, FILTER_OPTIONS, config, &mut parsed);
        let vflip = ConfigChain::inherit_bool(&parsed, DRAW_VFLIP_OPTION, false);

        let program_id = {
            let shader = sampler.shader();
            let vertex_shader = assemble_vertex_shader(shader);
            let fragment_shader = assemble_fragment_shader(shader);
            gl.build_program(&vertex_shader, &fragment_shader)?
        };

        if program_id == 0 {
            return Err(VlcError::Generic(
                "vlc_gl_BuildProgram returned invalid program 0".to_owned(),
            ));
        }

        sampler.fetch_locations(program_id);

        let vertex_pos = gl.get_attrib_location(program_id, "vertex_pos");
        if vertex_pos < 0 {
            gl.delete_program(program_id);
            return Err(VlcError::Generic(
                "missing vertex attribute 'vertex_pos'".to_owned(),
            ));
        }

        let tex_coords_in = gl.get_attrib_location(program_id, "tex_coords_in");
        if tex_coords_in < 0 {
            gl.delete_program(program_id);
            return Err(VlcError::Generic(
                "missing vertex attribute 'tex_coords_in'".to_owned(),
            ));
        }

        let vbo = gl.gen_buffer();

        Ok(Self {
            program_id,
            vbo,
            loc: DrawAttribLocations {
                vertex_pos: vertex_pos as u32,
                tex_coords_in: tex_coords_in as u32,
            },
            vflip,
        })
    }

    /// Draws the input picture into the current framebuffer (`Draw()` in `filter_draw.c`).
    pub fn draw<G: GlApi, S: GlSampler>(
        &self,
        gl: &mut G,
        sampler: &mut S,
        pic: &GlPicture,
        meta: Option<&GlInputMeta>,
    ) -> VlcResult<()> {
        let _ = meta;

        gl.use_program(self.program_id);

        sampler.update(pic)?;
        sampler.load();

        gl.bind_buffer(GL_ARRAY_BUFFER, self.vbo);

        if pic.mtx_has_changed {
            let data = build_quad_vertex_data(pic, self.vflip)?;
            gl.buffer_data_f32(GL_ARRAY_BUFFER, &data, GL_STATIC_DRAW);
        }

        let stride = VERTEX_FLOAT_STRIDE * size_of::<f32>();

        gl.enable_vertex_attrib_array(self.loc.vertex_pos);
        gl.vertex_attrib_pointer(
            self.loc.vertex_pos,
            2,
            GL_FLOAT,
            false,
            stride,
            0,
        );

        let offset = 2 * size_of::<f32>();
        gl.enable_vertex_attrib_array(self.loc.tex_coords_in);
        gl.vertex_attrib_pointer(
            self.loc.tex_coords_in,
            2,
            GL_FLOAT,
            false,
            stride,
            offset,
        );

        gl.clear(GL_COLOR_BUFFER_BIT);
        gl.draw_arrays(GL_TRIANGLE_STRIP, 0, QUAD_VERTEX_COUNT);

        let err = gl.get_error();
        if err != GL_NO_ERROR {
            return Err(VlcError::Generic(format!(
                "OpenGL error during draw: 0x{err:04x}"
            )));
        }

        Ok(())
    }

    /// Releases OpenGL program and vertex buffer resources (`Close()` in `filter_draw.c`).
    pub fn close<G: GlApi>(self, gl: &mut G) {
        gl.delete_program(self.program_id);
        gl.delete_buffer(self.vbo);
    }

    /// Returns the compiled GL program handle.
    pub const fn program_id(&self) -> u32 {
        self.program_id
    }

    /// Returns the allocated VBO handle.
    pub const fn vbo(&self) -> u32 {
        self.vbo
    }

    /// Returns the cached attribute locations.
    pub const fn attrib_locations(&self) -> DrawAttribLocations {
        self.loc
    }

    /// Returns whether vertical flip (`draw-vflip`) is enabled.
    pub const fn vflip(&self) -> bool {
        self.vflip
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockGl {
        next_program_id: u32,
        next_vbo: u32,
        built_vertex: Vec<String>,
        built_fragment: Vec<String>,
        used_program: Option<u32>,
        bound_buffer: Option<(u32, u32)>,
        uploaded_vbo_data: Vec<f32>,
        upload_count: usize,
        enabled_attribs: Vec<u32>,
        attrib_pointers: Vec<(u32, i32, u32, bool, usize, usize)>,
        cleared_masks: Vec<u32>,
        draw_calls: Vec<(u32, i32, i32)>,
        deleted_programs: Vec<u32>,
        deleted_buffers: Vec<u32>,
        fail_program_zero: bool,
        gl_error: u32,
    }

    impl GlApi for MockGl {
        fn build_program(
            &mut self,
            vertex_sources: &[&str],
            fragment_sources: &[&str],
        ) -> VlcResult<u32> {
            self.built_vertex = vertex_sources.iter().map(|s| (*s).to_owned()).collect();
            self.built_fragment = fragment_sources.iter().map(|s| (*s).to_owned()).collect();
            if self.fail_program_zero {
                return Ok(0);
            }
            self.next_program_id += 1;
            Ok(self.next_program_id)
        }

        fn get_attrib_location(&self, _program_id: u32, name: &str) -> i32 {
            match name {
                "vertex_pos" => 0,
                "tex_coords_in" => 1,
                _ => -1,
            }
        }

        fn gen_buffer(&mut self) -> u32 {
            self.next_vbo += 1;
            self.next_vbo
        }

        fn delete_buffer(&mut self, vbo: u32) {
            self.deleted_buffers.push(vbo);
        }

        fn delete_program(&mut self, program_id: u32) {
            self.deleted_programs.push(program_id);
        }

        fn use_program(&mut self, program_id: u32) {
            self.used_program = Some(program_id);
        }

        fn bind_buffer(&mut self, target: u32, buffer: u32) {
            self.bound_buffer = Some((target, buffer));
        }

        fn buffer_data_f32(&mut self, _target: u32, data: &[f32], _usage: u32) {
            self.uploaded_vbo_data = data.to_vec();
            self.upload_count += 1;
        }

        fn enable_vertex_attrib_array(&mut self, index: u32) {
            self.enabled_attribs.push(index);
        }

        fn vertex_attrib_pointer(
            &mut self,
            index: u32,
            size: i32,
            data_type: u32,
            normalized: bool,
            stride: usize,
            offset: usize,
        ) {
            self.attrib_pointers
                .push((index, size, data_type, normalized, stride, offset));
        }

        fn clear(&mut self, mask: u32) {
            self.cleared_masks.push(mask);
        }

        fn draw_arrays(&mut self, mode: u32, first: i32, count: i32) {
            self.draw_calls.push((mode, first, count));
        }

        fn get_error(&mut self) -> u32 {
            self.gl_error
        }
    }

    struct MockSampler {
        snippets: GlShaderSnippets,
        fetched_program: Option<u32>,
        update_count: usize,
        load_count: usize,
    }

    impl MockSampler {
        fn new(extensions: Option<&str>) -> Self {
            Self {
                snippets: GlShaderSnippets {
                    version: "#version 300 es\n".to_owned(),
                    precision: "precision mediump float;\n".to_owned(),
                    extensions: extensions.map(str::to_owned),
                    body: "vec4 vlc_texture(vec2 c) { return vec4(c, 0.0, 1.0); }\n".to_owned(),
                },
                fetched_program: None,
                update_count: 0,
                load_count: 0,
            }
        }
    }

    impl GlSampler for MockSampler {
        fn shader(&self) -> &GlShaderSnippets {
            &self.snippets
        }

        fn fetch_locations(&mut self, program_id: u32) {
            self.fetched_program = Some(program_id);
        }

        fn update(&mut self, _pic: &GlPicture) -> VlcResult<()> {
            self.update_count += 1;
            Ok(())
        }

        fn load(&mut self) {
            self.load_count += 1;
        }
    }

    #[test]
    fn open_assembles_shaders_and_parses_vflip() {
        let mut gl = MockGl::default();
        let mut sampler = MockSampler::new(None);
        let mut cfg = ConfigChain::new();
        cfg.set("draw-vflip", VlcValue::Bool(true));

        let filter = DrawFilter::open(&mut gl, &mut sampler, &cfg, None).unwrap();
        assert!(filter.vflip());
        assert_eq!(filter.program_id(), 1);
        assert_eq!(filter.vbo(), 1);
        assert_eq!(sampler.fetched_program, Some(1));
        assert_eq!(
            filter.attrib_locations(),
            DrawAttribLocations {
                vertex_pos: 0,
                tex_coords_in: 1,
            }
        );
        assert_eq!(gl.built_vertex.len(), 2);
        assert_eq!(gl.built_fragment.len(), 5);
        assert_eq!(gl.built_fragment[1], "");

        filter.close(&mut gl);
        assert_eq!(gl.deleted_programs, vec![1]);
        assert_eq!(gl.deleted_buffers, vec![1]);
    }

    #[test]
    fn quad_vertex_data_respects_vflip_and_matrix_transform() {
        let pic = GlPicture::default();
        let normal = build_quad_vertex_data(&pic, false).unwrap();
        assert_eq!(
            normal,
            [
                -1.0, 1.0, 0.0, 1.0,
                -1.0, -1.0, 0.0, 0.0,
                1.0, 1.0, 1.0, 1.0,
                1.0, -1.0, 1.0, 0.0,
            ]
        );

        let flipped = build_quad_vertex_data(&pic, true).unwrap();
        assert_eq!(
            flipped,
            [
                -1.0, 1.0, 0.0, 0.0,
                -1.0, -1.0, 0.0, 1.0,
                1.0, 1.0, 1.0, 0.0,
                1.0, -1.0, 1.0, 1.0,
            ]
        );

        // Scale X by 0.5 and translate Y by +0.25 (column-major 2x3: [0.5, 0, 0, 1, 0, 0.25])
        let scaled_pic = GlPicture {
            textures: [1, 0, 0, 0],
            mtx: [0.5, 0.0, 0.0, 1.0, 0.0, 0.25],
            mtx_has_changed: true,
        };
        let transformed = build_quad_vertex_data(&scaled_pic, false).unwrap();
        assert_eq!(transformed[2], 0.0);
        assert_eq!(transformed[3], 1.25);
        assert_eq!(transformed[10], 0.5);
        assert_eq!(transformed[11], 1.25);
    }

    #[test]
    fn draw_uploads_vbo_only_when_matrix_changed_and_sets_attribs() {
        let mut gl = MockGl::default();
        let mut sampler = MockSampler::new(Some("#extension GL_OES_EGL_image_external : require\n"));
        let cfg = ConfigChain::new();
        let filter = DrawFilter::open(&mut gl, &mut sampler, &cfg, None).unwrap();

        let mut pic = GlPicture::default();
        filter.draw(&mut gl, &mut sampler, &pic, None).unwrap();
        assert_eq!(gl.upload_count, 1);
        assert_eq!(gl.uploaded_vbo_data.len(), 16);
        assert_eq!(gl.used_program, Some(1));
        assert_eq!(gl.bound_buffer, Some((GL_ARRAY_BUFFER, 1)));
        assert_eq!(gl.cleared_masks, vec![GL_COLOR_BUFFER_BIT]);
        assert_eq!(gl.draw_calls, vec![(GL_TRIANGLE_STRIP, 0, 4)]);
        assert_eq!(gl.enabled_attribs, vec![0, 1]);
        assert_eq!(
            gl.attrib_pointers,
            vec![
                (0, 2, GL_FLOAT, false, 16, 0),
                (1, 2, GL_FLOAT, false, 16, 8),
            ]
        );

        pic.mtx_has_changed = false;
        filter.draw(&mut gl, &mut sampler, &pic, None).unwrap();
        assert_eq!(gl.upload_count, 1);
        assert_eq!(sampler.update_count, 2);
        assert_eq!(sampler.load_count, 2);
    }

    #[test]
    fn open_returns_error_on_zero_program_and_draw_checks_gl_error() {
        let mut gl = MockGl {
            fail_program_zero: true,
            ..MockGl::default()
        };
        let mut sampler = MockSampler::new(None);
        let err = DrawFilter::open(&mut gl, &mut sampler, &ConfigChain::new(), None).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        let mut ok_gl = MockGl::default();
        let filter = DrawFilter::open(&mut ok_gl, &mut sampler, &ConfigChain::new(), None).unwrap();
        ok_gl.gl_error = 0x0502; // GL_INVALID_OPERATION
        let draw_err = filter
            .draw(&mut ok_gl, &mut sampler, &GlPicture::default(), None)
            .unwrap_err();
        assert!(matches!(draw_err, VlcError::Generic(_)));
    }
}
