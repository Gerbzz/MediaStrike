//! Pure-Rust port of `videolan/vlc` `modules/video_filter/deinterlace/glblend.c`.
//!
//! Copyright (C) 2021 VLC authors and VideoLAN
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

use crate::prelude::*;

/// Module short name (`set_shortname("blend")`).
pub const MODULE_SHORTNAME: &str = "blend";
/// Module description (`set_description("OpenGL blend deinterlace filter")`).
pub const MODULE_DESCRIPTION: &str = "OpenGL blend deinterlace filter";
/// Module subcategory (`SUBCAT_VIDEO_VFILTER`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VFILTER";
/// Module shortcut (`add_shortcut("glblend")`).
pub const MODULE_SHORTCUT: &str = "glblend";
/// Submodule capability (`set_capability("opengl filter", 0)`).
pub const OPENGL_FILTER_CAPABILITY: &str = "opengl filter";
/// Submodule priority (`0`).
pub const OPENGL_FILTER_PRIORITY: i32 = 0;

/// OpenGL buffer target `GL_ARRAY_BUFFER`.
pub const GL_ARRAY_BUFFER: u32 = 0x8892;
/// OpenGL buffer usage `GL_STATIC_DRAW`.
pub const GL_STATIC_DRAW: u32 = 0x88E4;
/// OpenGL scalar type `GL_FLOAT`.
pub const GL_FLOAT: u32 = 0x1406;
/// OpenGL color buffer clear bit `GL_COLOR_BUFFER_BIT`.
pub const GL_COLOR_BUFFER_BIT: u32 = 0x0000_4000;
/// OpenGL primitive mode `GL_TRIANGLE_STRIP`.
pub const GL_TRIANGLE_STRIP: u32 = 0x0005;

/// Vertex shader body from `glblend.c` (`VERTEX_SHADER`).
pub const VERTEX_SHADER: &str = "\
attribute vec2 vertex_pos;\n\
attribute vec2 tex_coords_in;\n\
varying vec2 tex_coords;\n\
varying vec2 tex_coords_up;\n\
uniform vec2 one_pixel_up;\n\
void main() {\n\
  gl_Position = vec4(vertex_pos, 0.0, 1.0);\n\
  tex_coords = tex_coords_in;\n\
  tex_coords_up = tex_coords_in + one_pixel_up;\n\
}\n";

/// Fragment shader body from `glblend.c` (`FRAGMENT_SHADER`).
pub const FRAGMENT_SHADER: &str = "\
varying vec2 tex_coords;\n\
varying vec2 tex_coords_up;\n\
void main() {\n\
  vec4 pix = vlc_texture(tex_coords);\n\
  vec4 pix_up = vlc_texture(tex_coords_up);\n\
  gl_FragColor = (pix + pix_up) / 2.0;\n\
}\n";

/// Base unit-square texture coordinates before `vlc_gl_picture_ToTexCoords`.
const BASE_TEX_COORDS: [f32; 8] = [0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0];

/// Shader preamble snippets supplied by `struct vlc_gl_sampler::shader`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GlShaderSnippets {
    pub version: String,
    pub extensions: Option<String>,
    pub precision: String,
    pub body: String,
}

/// Filter configuration flags (`filter->config`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GlFilterConfig {
    pub filter_planes: bool,
}

/// Per-draw plane metadata (`struct vlc_gl_input_meta`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GlInputMeta {
    pub plane: usize,
}

/// OpenGL picture transform state (`struct vlc_gl_picture`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlPicture {
    pub mtx_has_changed: bool,
    /// Column-major 2x3 affine matrix `[a, b, c, d, tx, ty]` mapping `(u, v)` to
    /// `(a*u + c*v + tx, b*u + d*v + ty)`.
    pub mtx: [f32; 6],
}

impl Default for GlPicture {
    fn default() -> Self {
        Self {
            mtx_has_changed: true,
            mtx: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        }
    }
}

impl GlPicture {
    /// Creates a `GlPicture` with an identity texture coordinate matrix.
    pub const fn identity(mtx_has_changed: bool) -> Self {
        Self {
            mtx_has_changed,
            mtx: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        }
    }

    /// Transforms `(x, y)` texture coordinate pairs in place (`vlc_gl_picture_ToTexCoords`).
    pub fn to_tex_coords(&self, coords: &mut [f32]) -> VlcResult<()> {
        if coords.len() % 2 != 0 {
            return Err(VlcError::InvalidArg(
                "coordinate buffer length must be even".to_owned(),
            ));
        }
        let [a, b, c, d, tx, ty] = self.mtx;
        for pair in coords.chunks_exact_mut(2) {
            let u = pair[0];
            let v = pair[1];
            pair[0] = a * u + c * v + tx;
            pair[1] = b * u + d * v + ty;
        }
        Ok(())
    }

    /// Computes the normalized 2x2 direction matrix (`vlc_gl_picture_ComputeDirectionMatrix`).
    ///
    /// Column 0 (`[0..2]`) is the normalized right axis; column 1 (`[2..4]`) is the
    /// normalized up axis in texture coordinate space.
    pub fn compute_direction_matrix(&self) -> [f32; 4] {
        let [a, b, c, d, _, _] = self.mtx;
        let rx_len = (a * a + b * b).sqrt();
        let uy_len = (c * c + d * d).sqrt();

        let (rx, ry) = if rx_len > 0.0 {
            (a / rx_len, b / rx_len)
        } else {
            (1.0, 0.0)
        };
        let (ux, uy) = if uy_len > 0.0 {
            (c / uy_len, d / uy_len)
        } else {
            (0.0, 1.0)
        };

        [rx, ry, ux, uy]
    }
}

/// Safe OpenGL function table abstraction mirroring `opengl_vtable_t` + `vlc_gl_BuildProgram`.
pub trait GlVtable {
    fn build_program(
        &mut self,
        vertex_shaders: &[&str],
        fragment_shaders: &[&str],
    ) -> VlcResult<u32>;
    fn delete_program(&mut self, program_id: u32);
    fn use_program(&mut self, program_id: u32);
    fn get_attrib_location(&self, program_id: u32, name: &str) -> i32;
    fn get_uniform_location(&self, program_id: u32, name: &str) -> i32;
    fn gen_buffer(&mut self) -> VlcResult<u32>;
    fn delete_buffer(&mut self, buffer: u32);
    fn bind_buffer(&mut self, target: u32, buffer: u32);
    fn buffer_data_f32(&mut self, target: u32, data: &[f32], usage: u32);
    fn enable_vertex_attrib_array(&mut self, index: u32);
    fn vertex_attrib_pointer(
        &mut self,
        index: u32,
        size: i32,
        ty: u32,
        normalized: bool,
        stride: usize,
        offset: usize,
    );
    fn uniform_2f(&mut self, location: i32, v0: f32, v1: f32);
    fn clear(&mut self, mask: u32);
    fn draw_arrays(&mut self, mode: u32, first: i32, count: i32);
}

/// Safe abstraction mirroring `struct vlc_gl_sampler`.
pub trait GlSampler {
    fn shader(&self) -> &GlShaderSnippets;
    fn fetch_locations(&mut self, program_id: u32) -> VlcResult<()>;
    fn select_plane(&mut self, plane: usize) -> VlcResult<()>;
    fn update(&mut self, pic: &GlPicture) -> VlcResult<()>;
    fn load(&mut self) -> VlcResult<()>;
    fn tex_size(&self, plane: usize) -> VlcResult<(u32, u32)>;
}

/// Shader attribute and uniform locations cached by `glblend`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlBlendLocations {
    pub vertex_pos: i32,
    pub tex_coords_in: i32,
    pub one_pixel_up: i32,
}

/// Pure-Rust state for the `glblend` OpenGL deinterlacing filter (`struct sys`).
#[derive(Debug, Clone, PartialEq)]
pub struct GlBlendFilter {
    pub config: GlFilterConfig,
    pub program_id: u32,
    pub vbo: u32,
    pub loc: GlBlendLocations,
    pub up_vector: [f32; 2],
    closed: bool,
}

impl GlBlendFilter {
    /// Opens and initializes the `glblend` OpenGL filter (`Open` in `glblend.c`).
    pub fn open<V: GlVtable, S: GlSampler>(
        vt: &mut V,
        sampler: &mut S,
    ) -> VlcResult<Self> {
        let config = GlFilterConfig {
            filter_planes: true,
        };

        let snippets = sampler.shader().clone();
        let extensions = snippets.extensions.as_deref().unwrap_or("");
        let vertex_shaders = [snippets.version.as_str(), VERTEX_SHADER];
        let fragment_shaders = [
            snippets.version.as_str(),
            extensions,
            snippets.precision.as_str(),
            snippets.body.as_str(),
            FRAGMENT_SHADER,
        ];

        let program_id = vt.build_program(&vertex_shaders, &fragment_shaders)?;
        if program_id == 0 {
            return Err(VlcError::Generic(
                "failed to build glblend shader program".to_owned(),
            ));
        }

        if let Err(err) = sampler.fetch_locations(program_id) {
            vt.delete_program(program_id);
            return Err(err);
        }

        let vertex_pos = vt.get_attrib_location(program_id, "vertex_pos");
        let tex_coords_in = vt.get_attrib_location(program_id, "tex_coords_in");
        let one_pixel_up = vt.get_uniform_location(program_id, "one_pixel_up");

        if vertex_pos < 0 || tex_coords_in < 0 || one_pixel_up < 0 {
            vt.delete_program(program_id);
            return Err(VlcError::Generic(
                "missing required shader attribute or uniform location".to_owned(),
            ));
        }

        let vbo = match vt.gen_buffer() {
            Ok(id) => id,
            Err(err) => {
                vt.delete_program(program_id);
                return Err(err);
            }
        };

        Ok(Self {
            config,
            program_id,
            vbo,
            loc: GlBlendLocations {
                vertex_pos,
                tex_coords_in,
                one_pixel_up,
            },
            up_vector: [0.0, 0.0],
            closed: false,
        })
    }

    /// Executes a single blend-deinterlace draw pass (`Draw` in `glblend.c`).
    pub fn draw<V: GlVtable, S: GlSampler>(
        &mut self,
        vt: &mut V,
        sampler: &mut S,
        pic: &GlPicture,
        meta: &GlInputMeta,
    ) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::Generic(
                "cannot draw with closed glblend filter".to_owned(),
            ));
        }

        vt.use_program(self.program_id);

        sampler.select_plane(meta.plane)?;
        sampler.update(pic)?;
        sampler.load()?;

        vt.bind_buffer(GL_ARRAY_BUFFER, self.vbo);

        if pic.mtx_has_changed {
            let mut coords = BASE_TEX_COORDS;
            pic.to_tex_coords(&mut coords)?;

            let data: [f32; 16] = [
                -1.0, 1.0, coords[0], coords[1],
                -1.0, -1.0, coords[2], coords[3],
                1.0, 1.0, coords[4], coords[5],
                1.0, -1.0, coords[6], coords[7],
            ];
            vt.buffer_data_f32(GL_ARRAY_BUFFER, &data, GL_STATIC_DRAW);

            let direction = pic.compute_direction_matrix();
            self.up_vector[0] = direction[2];
            self.up_vector[1] = direction[3];
        }

        let stride = 4 * std::mem::size_of::<f32>();
        let vertex_pos = u32::try_from(self.loc.vertex_pos)
            .map_err(|_| VlcError::InvalidArg("negative vertex_pos location".to_owned()))?;
        let tex_coords_in = u32::try_from(self.loc.tex_coords_in)
            .map_err(|_| VlcError::InvalidArg("negative tex_coords_in location".to_owned()))?;

        vt.enable_vertex_attrib_array(vertex_pos);
        vt.vertex_attrib_pointer(vertex_pos, 2, GL_FLOAT, false, stride, 0);

        let offset = 2 * std::mem::size_of::<f32>();
        vt.enable_vertex_attrib_array(tex_coords_in);
        vt.vertex_attrib_pointer(tex_coords_in, 2, GL_FLOAT, false, stride, offset);

        let (width, height) = sampler.tex_size(meta.plane)?;
        if width == 0 || height == 0 {
            return Err(VlcError::InvalidArg(
                "plane texture dimensions must be non-zero".to_owned(),
            ));
        }

        vt.uniform_2f(
            self.loc.one_pixel_up,
            self.up_vector[0] / width as f32,
            self.up_vector[1] / height as f32,
        );

        vt.clear(GL_COLOR_BUFFER_BIT);
        vt.draw_arrays(GL_TRIANGLE_STRIP, 0, 4);

        Ok(())
    }

    /// Releases the shader program and VBO (`Close` in `glblend.c`).
    pub fn close<V: GlVtable>(&mut self, vt: &mut V) {
        if !self.closed {
            vt.delete_program(self.program_id);
            vt.delete_buffer(self.vbo);
            self.closed = true;
        }
    }

    /// Returns whether `close` has already been called.
    pub const fn is_closed(&self) -> bool {
        self.closed
    }
}

/// Checks whether a `"deinterlace-mode"` setting is handled by `glblend`
/// (`OpenVideoFilter` in `glblend.c`).
pub fn is_deinterlace_mode_supported(mode: Option<&str>) -> bool {
    matches!(mode, None | Some("auto") | Some("blend"))
}

/// Result of opening the video filter wrapper (`OpenVideoFilter` in `glblend.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlFilterWrapperSpec {
    pub filter_name: &'static str,
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: &'static str,
}

/// Validates `"deinterlace-mode"` and returns the wrapped OpenGL filter descriptor
/// (`OpenVideoFilter` in `glblend.c`).
pub fn open_video_filter(deinterlace_mode: Option<&str>) -> VlcResult<GlFilterWrapperSpec> {
    if !is_deinterlace_mode_supported(deinterlace_mode) {
        return Err(VlcError::Unsupported(format!(
            "unsupported deinterlace-mode for glblend: {}",
            deinterlace_mode.unwrap_or("")
        )));
    }

    Ok(GlFilterWrapperSpec {
        filter_name: MODULE_SHORTCUT,
        shortname: MODULE_SHORTNAME,
        description: MODULE_DESCRIPTION,
        subcategory: MODULE_SUBCATEGORY,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockGl {
        next_program: u32,
        next_vbo: u32,
        deleted_programs: Vec<u32>,
        deleted_buffers: Vec<u32>,
        used_programs: Vec<u32>,
        uploaded_vertices: Vec<f32>,
        one_pixel_up_uniforms: Vec<(f32, f32)>,
        draw_calls: Vec<(u32, i32, i32)>,
        built_vertex_sources: Vec<String>,
        built_fragment_sources: Vec<String>,
    }

    impl Default for MockGl {
        fn default() -> Self {
            Self {
                next_program: 10,
                next_vbo: 20,
                deleted_programs: Vec::new(),
                deleted_buffers: Vec::new(),
                used_programs: Vec::new(),
                uploaded_vertices: Vec::new(),
                one_pixel_up_uniforms: Vec::new(),
                draw_calls: Vec::new(),
                built_vertex_sources: Vec::new(),
                built_fragment_sources: Vec::new(),
            }
        }
    }

    impl GlVtable for MockGl {
        fn build_program(
            &mut self,
            vertex_shaders: &[&str],
            fragment_shaders: &[&str],
        ) -> VlcResult<u32> {
            self.built_vertex_sources =
                vertex_shaders.iter().map(|s| (*s).to_owned()).collect();
            self.built_fragment_sources =
                fragment_shaders.iter().map(|s| (*s).to_owned()).collect();
            let id = self.next_program;
            self.next_program += 1;
            Ok(id)
        }

        fn delete_program(&mut self, program_id: u32) {
            self.deleted_programs.push(program_id);
        }

        fn use_program(&mut self, program_id: u32) {
            self.used_programs.push(program_id);
        }

        fn get_attrib_location(&self, _program_id: u32, name: &str) -> i32 {
            match name {
                "vertex_pos" => 0,
                "tex_coords_in" => 1,
                _ => -1,
            }
        }

        fn get_uniform_location(&self, _program_id: u32, name: &str) -> i32 {
            match name {
                "one_pixel_up" => 2,
                _ => -1,
            }
        }

        fn gen_buffer(&mut self) -> VlcResult<u32> {
            let id = self.next_vbo;
            self.next_vbo += 1;
            Ok(id)
        }

        fn delete_buffer(&mut self, buffer: u32) {
            self.deleted_buffers.push(buffer);
        }

        fn bind_buffer(&mut self, _target: u32, _buffer: u32) {}

        fn buffer_data_f32(&mut self, _target: u32, data: &[f32], _usage: u32) {
            self.uploaded_vertices = data.to_vec();
        }

        fn enable_vertex_attrib_array(&mut self, _index: u32) {}

        fn vertex_attrib_pointer(
            &mut self,
            _index: u32,
            _size: i32,
            _ty: u32,
            _normalized: bool,
            _stride: usize,
            _offset: usize,
        ) {
        }

        fn uniform_2f(&mut self, _location: i32, v0: f32, v1: f32) {
            self.one_pixel_up_uniforms.push((v0, v1));
        }

        fn clear(&mut self, _mask: u32) {}

        fn draw_arrays(&mut self, mode: u32, first: i32, count: i32) {
            self.draw_calls.push((mode, first, count));
        }
    }

    struct MockSampler {
        snippets: GlShaderSnippets,
        sizes: Vec<(u32, u32)>,
        selected_planes: Vec<usize>,
        fetched_for_program: Option<u32>,
    }

    impl Default for MockSampler {
        fn default() -> Self {
            Self {
                snippets: GlShaderSnippets {
                    version: "#version 100\n".to_owned(),
                    extensions: None,
                    precision: "precision mediump float;\n".to_owned(),
                    body: "vec4 vlc_texture(vec2 c) { return vec4(c, 0.0, 1.0); }\n"
                        .to_owned(),
                },
                sizes: vec![(1920, 1080), (960, 540)],
                selected_planes: Vec::new(),
                fetched_for_program: None,
            }
        }
    }

    impl GlSampler for MockSampler {
        fn shader(&self) -> &GlShaderSnippets {
            &self.snippets
        }

        fn fetch_locations(&mut self, program_id: u32) -> VlcResult<()> {
            self.fetched_for_program = Some(program_id);
            Ok(())
        }

        fn select_plane(&mut self, plane: usize) -> VlcResult<()> {
            if plane >= self.sizes.len() {
                return Err(VlcError::InvalidArg("plane out of range".to_owned()));
            }
            self.selected_planes.push(plane);
            Ok(())
        }

        fn update(&mut self, _pic: &GlPicture) -> VlcResult<()> {
            Ok(())
        }

        fn load(&mut self) -> VlcResult<()> {
            Ok(())
        }

        fn tex_size(&self, plane: usize) -> VlcResult<(u32, u32)> {
            self.sizes
                .get(plane)
                .copied()
                .ok_or_else(|| VlcError::InvalidArg("plane out of range".to_owned()))
        }
    }

    #[test]
    fn open_draw_and_close_with_identity_and_rotation() {
        let mut gl = MockGl::default();
        let mut sampler = MockSampler::default();

        let mut filter = GlBlendFilter::open(&mut gl, &mut sampler).expect("open succeeds");
        assert!(filter.config.filter_planes);
        assert_eq!(sampler.fetched_for_program, Some(10));
        assert_eq!(gl.built_vertex_sources[1], VERTEX_SHADER);
        assert_eq!(gl.built_fragment_sources[1], "");
        assert_eq!(gl.built_fragment_sources[4], FRAGMENT_SHADER);

        let identity_pic = GlPicture::identity(true);
        filter
            .draw(&mut gl, &mut sampler, &identity_pic, &GlInputMeta { plane: 0 })
            .expect("draw plane 0 succeeds");

        assert_eq!(filter.up_vector, [0.0, 1.0]);
        assert_eq!(gl.uploaded_vertices.len(), 16);
        assert_eq!(gl.draw_calls, vec![(GL_TRIANGLE_STRIP, 0, 4)]);
        let (dx, dy) = gl.one_pixel_up_uniforms[0];
        assert!((dx - 0.0).abs() < 1e-7);
        assert!((dy - 1.0 / 1080.0).abs() < 1e-7);

        // 90-degree rotation: up axis aligns horizontally, so one_pixel_up divides by width.
        let rotated_pic = GlPicture {
            mtx_has_changed: true,
            mtx: [0.0, 1.0, -1.0, 0.0, 1.0, 0.0],
        };
        filter
            .draw(&mut gl, &mut sampler, &rotated_pic, &GlInputMeta { plane: 1 })
            .expect("draw plane 1 succeeds");
        assert_eq!(filter.up_vector, [-1.0, 0.0]);
        let (rdx, rdy) = gl.one_pixel_up_uniforms[1];
        assert!((rdx + 1.0 / 960.0).abs() < 1e-7);
        assert!((rdy - 0.0).abs() < 1e-7);

        filter.close(&mut gl);
        assert!(filter.is_closed());
        assert_eq!(gl.deleted_programs, vec![10]);
        assert_eq!(gl.deleted_buffers, vec![20]);
    }

    #[test]
    fn video_filter_mode_support_matches_upstream() {
        assert!(is_deinterlace_mode_supported(None));
        assert!(is_deinterlace_mode_supported(Some("auto")));
        assert!(is_deinterlace_mode_supported(Some("blend")));
        assert!(!is_deinterlace_mode_supported(Some("yadif")));
        assert!(!is_deinterlace_mode_supported(Some("bob")));

        let spec = open_video_filter(Some("blend")).expect("blend supported");
        assert_eq!(spec.filter_name, "glblend");
        assert_eq!(spec.shortname, "blend");
        assert!(open_video_filter(Some("yadif")).is_err());
    }

    #[test]
    fn zero_texture_dimension_is_rejected_safely() {
        let mut gl = MockGl::default();
        let mut sampler = MockSampler {
            sizes: vec![(0, 480)],
            ..MockSampler::default()
        };
        let mut filter = GlBlendFilter::open(&mut gl, &mut sampler).expect("open succeeds");
        let pic = GlPicture::identity(true);
        let err = filter
            .draw(&mut gl, &mut sampler, &pic, &GlInputMeta { plane: 0 })
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        filter.close(&mut gl);
    }
}
