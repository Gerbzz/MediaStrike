//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/sub_renderer.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/video_output/opengl/sub_renderer.c` (and `sub_renderer.h`)
//! - Copyright (C) 2004-2020 VLC authors and VideoLAN
//! - Copyright (C) 2009, 2011 Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Renders RGB subpicture regions into OpenGL textures, recycling matching
//! power-of-two textures across frames and applying display orientation and
//! mirroring transforms during draw.

#[allow(unused_imports)]
use crate::prelude::*;

/// OpenGL scalar/enum aliases matching `<GL/gl.h>` / VLC `opengl_vtable_t`.
pub type GlUint = u32;
pub type GlInt = i32;
pub type GlSizei = i32;
pub type GlFloat = f32;
pub type GlEnum = u32;

/// OpenGL constants used by the subpicture renderer.
pub const GL_NO_ERROR: GlEnum = 0;
pub const GL_TRIANGLE_STRIP: GlEnum = 0x0005;
pub const GL_SRC_ALPHA: GlEnum = 0x0302;
pub const GL_ONE_MINUS_SRC_ALPHA: GlEnum = 0x0303;
pub const GL_BLEND: GlEnum = 0x0BE2;
pub const GL_TEXTURE_2D: GlEnum = 0x0DE1;
pub const GL_FLOAT: GlEnum = 0x1406;
pub const GL_TEXTURE0: GlEnum = 0x84C0;
pub const GL_ARRAY_BUFFER: GlEnum = 0x8892;
pub const GL_STATIC_DRAW: GlEnum = 0x88E4;

/// Initial number of allocated buffer objects for subpictures (grows dynamically).
pub const INITIAL_BUFFER_OBJECT_COUNT: usize = 8;

/// Maximum desktop GLSL version requested by the subpicture shader.
pub const MAX_DESKTOP_GLSL_VERSION: u32 = 410;

/// Subpicture vertex shader source (excluding leading `#version` line).
pub const VERTEX_SHADER_SRC: &str = concat!(
    "#ifdef GL_ES\n",
    "precision mediump float;\n",
    "#endif\n",
    "#if __VERSION__ < 300\n",
    "attribute vec2 vertex_pos;\n",
    "attribute vec2 tex_coords_in;\n",
    "varying vec2 tex_coords;\n",
    "#else\n",
    "in vec2 vertex_pos;\n",
    "in vec2 tex_coords_in;\n",
    "out vec2 tex_coords;\n",
    "#endif\n",
    "void main() {\n",
    "  tex_coords = tex_coords_in;\n",
    "  gl_Position = vec4(vertex_pos, 0.0, 1.0);\n",
    "}\n",
);

/// Subpicture fragment shader source (excluding leading `#version` line).
pub const FRAGMENT_SHADER_SRC: &str = concat!(
    "#ifdef GL_ES\n",
    "precision mediump float;\n",
    "#endif\n",
    "#if (defined(GL_ES) && __VERSION__ >= 300) || (!defined(GL_ES) && __VERSION__ >= 130)\n",
    "#define vlc_texture texture\n",
    "#else\n",
    "#define vlc_texture texture2D\n",
    "#endif\n",
    "#if __VERSION__ < 300\n",
    "#define FragColor gl_FragColor\n",
    "#else\n",
    "out vec4 FragColor;\n",
    "#endif\n",
    "uniform sampler2D sampler;\n",
    "uniform float alpha;\n",
    "#if __VERSION__ < 300\n",
    "varying vec2 tex_coords;\n",
    "#else\n",
    "in vec2 tex_coords;\n",
    "#endif\n",
    "void main() {\n",
    "  vec4 color = vlc_texture(sampler, tex_coords);\n",
    "  color.a *= alpha;\n",
    "  FragColor = color;\n",
    "}\n",
);

/// OpenGL context API flavor (`vlc_gl_api_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum GlApiType {
    #[default]
    OpenGl,
    OpenGlEs2,
}

/// Video display orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

impl VideoOrientation {
    /// Returns `true` when the orientation includes horizontal/vertical mirroring
    /// (`ORIENT_IS_MIRROR`).
    pub const fn is_mirror(self) -> bool {
        matches!(
            self,
            Self::TopRight | Self::BottomLeft | Self::LeftTop | Self::RightBottom
        )
    }
}

/// Minimal OpenGL context metadata (`vlc_gl_t`) needed by the subpicture renderer.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlContext {
    pub api_type: GlApiType,
    pub orientation: VideoOrientation,
}

/// OpenGL API capability metadata (`struct vlc_gl_api`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcGlApi {
    pub glsl_version: u32,
}

impl Default for VlcGlApi {
    fn default() -> Self {
        Self { glsl_version: 120 }
    }
}

/// Picture plane buffer descriptor (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PicturePlane {
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_pitch: usize,
    pub pixels: Vec<u8>,
}

/// Picture format dimensions and offsets (`video_format_t` subset).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PictureFormat {
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
}

/// Subpicture picture data (`picture_t` subset).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubpicturePicture {
    pub format: PictureFormat,
    pub planes: Vec<PicturePlane>,
}

/// Placement rectangle of a rendered subpicture region in output pixel space.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SubpicturePlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Rendered subpicture region (`struct subpicture_region_rendered`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubpictureRegionRendered {
    pub picture: SubpicturePicture,
    pub place: SubpicturePlace,
    pub alpha: u8,
}

/// Subpicture frame passed to `prepare` (`struct vlc_render_subpicture`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct RenderSubpicture {
    pub regions: Vec<SubpictureRegionRendered>,
}

/// Per-region OpenGL texture and normalized device coordinates (`gl_region_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct GlRegion {
    pub texture: GlUint,
    pub width: GlSizei,
    pub height: GlSizei,
    pub alpha: GlFloat,
    pub top: GlFloat,
    pub left: GlFloat,
    pub bottom: GlFloat,
    pub right: GlFloat,
    pub tex_width: GlFloat,
    pub tex_height: GlFloat,
}

/// Vertex attribute locations cached from the compiled shader program.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AttribLocations {
    pub vertex_pos: GlInt,
    pub tex_coords_in: GlInt,
}

impl Default for AttribLocations {
    fn default() -> Self {
        Self {
            vertex_pos: -1,
            tex_coords_in: -1,
        }
    }
}

/// Uniform locations cached from the compiled shader program.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct UniformLocations {
    pub sampler: GlInt,
    pub alpha: GlInt,
}

impl Default for UniformLocations {
    fn default() -> Self {
        Self {
            sampler: -1,
            alpha: -1,
        }
    }
}

/// Safe Rust abstraction over VLC's `opengl_vtable_t` and `vlc_gl_BuildProgram`.
pub trait OpenGlVtable {
    fn build_program(
        &mut self,
        vertex_sources: &[&str],
        fragment_sources: &[&str],
    ) -> VlcResult<GlUint>;
    fn delete_program(&mut self, program: GlUint);
    fn use_program(&mut self, program: GlUint);
    fn get_uniform_location(&self, program: GlUint, name: &str) -> GlInt;
    fn get_attrib_location(&self, program: GlUint, name: &str) -> GlInt;
    fn gen_buffers(&mut self, buffers: &mut [GlUint]);
    fn delete_buffers(&mut self, buffers: &[GlUint]);
    fn bind_buffer(&mut self, target: GlEnum, buffer: GlUint);
    fn buffer_data_f32(&mut self, target: GlEnum, data: &[GlFloat], usage: GlEnum);
    fn enable_vertex_attrib_array(&mut self, index: GlUint);
    fn vertex_attrib_pointer(
        &mut self,
        index: GlUint,
        size: GlInt,
        data_type: GlEnum,
        normalized: bool,
        stride: GlSizei,
        offset: usize,
    );
    fn enable(&mut self, cap: GlEnum);
    fn disable(&mut self, cap: GlEnum);
    fn blend_func(&mut self, sfactor: GlEnum, dfactor: GlEnum);
    fn viewport(&mut self, x: GlInt, y: GlInt, width: GlSizei, height: GlSizei);
    fn active_texture(&mut self, texture: GlEnum);
    fn bind_texture(&mut self, target: GlEnum, texture: GlUint);
    fn uniform_1f(&mut self, location: GlInt, v0: GlFloat);
    fn draw_arrays(&mut self, mode: GlEnum, first: GlInt, count: GlSizei);
    fn get_error(&self) -> GlEnum;
}

/// Safe Rust abstraction over VLC's `struct vlc_gl_interop` texture lifecycle.
pub trait GlInterop {
    fn handle_texs_gen(&self) -> bool;
    fn tex_target(&self) -> GlEnum;
    fn generate_textures(
        &mut self,
        tex_width: &mut GlSizei,
        tex_height: &mut GlSizei,
        textures: &mut [GlUint],
    ) -> VlcResult<()>;
    fn delete_textures(&mut self, textures: &[GlUint]);
    fn update_textures(
        &mut self,
        textures: &[GlUint],
        width: &[GlSizei],
        height: &[GlSizei],
        picture: &mut SubpicturePicture,
        plane_offsets: &[usize],
    ) -> VlcResult<()>;
}

/// OpenGL subpicture renderer (`struct vlc_gl_sub_renderer`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlSubRenderer {
    gl: VlcGlContext,
    api: VlcGlApi,
    regions: Vec<GlRegion>,
    output_width: u32,
    output_height: u32,
    program_id: GlUint,
    aloc: AttribLocations,
    uloc: UniformLocations,
    buffer_objects: Vec<GlUint>,
}

/// Formats the `#version` header line matching `vlc_gl_sub_renderer_New`.
pub fn format_glsl_version_header(api_type: GlApiType, api: &VlcGlApi) -> String {
    match api_type {
        GlApiType::OpenGlEs2 => "#version 100\n".to_string(),
        GlApiType::OpenGl => {
            let target_version = api.glsl_version.min(MAX_DESKTOP_GLSL_VERSION);
            format!("#version {target_version}\n")
        }
    }
}

/// Verifies `glGetError() == GL_NO_ERROR` (`GL_ASSERT_NOERROR`).
fn check_gl_no_error(vt: &dyn OpenGlVtable) -> VlcResult<()> {
    let err = vt.get_error();
    if err == GL_NO_ERROR {
        Ok(())
    } else {
        Err(VlcError::Generic(format!("OpenGL error state: 0x{err:04x}")))
    }
}

/// Fetches and validates required shader uniform and attribute locations (`FetchLocations`).
fn fetch_locations(
    vt: &dyn OpenGlVtable,
    program_id: GlUint,
) -> VlcResult<(UniformLocations, AttribLocations)> {
    if program_id == 0 {
        return Err(VlcError::InvalidArg("program_id must be non-zero".into()));
    }

    let get_uniform = |name: &str| -> VlcResult<GlInt> {
        let loc = vt.get_uniform_location(program_id, name);
        if loc == -1 {
            Err(VlcError::Generic(format!(
                "Unable to GetUniformLocation({name})"
            )))
        } else {
            Ok(loc)
        }
    };

    let get_attrib = |name: &str| -> VlcResult<GlInt> {
        let loc = vt.get_attrib_location(program_id, name);
        if loc == -1 {
            Err(VlcError::Generic(format!(
                "Unable to GetAttribLocation({name})"
            )))
        } else {
            Ok(loc)
        }
    };

    let uloc = UniformLocations {
        sampler: get_uniform("sampler")?,
        alpha: get_uniform("alpha")?,
    };
    let aloc = AttribLocations {
        vertex_pos: get_attrib("vertex_pos")?,
        tex_coords_in: get_attrib("tex_coords_in")?,
    };

    Ok((uloc, aloc))
}

/// Computes `(vertex_coords, tex_coords)` for a region under `orientation` and mirror flags.
pub fn compute_oriented_quad(
    glr: &GlRegion,
    orientation: VideoOrientation,
) -> ([GlFloat; 8], [GlFloat; 8]) {
    let texture_coord_normal: [GlFloat; 8] = [
        0.0,
        0.0,
        0.0,
        glr.tex_height,
        glr.tex_width,
        0.0,
        glr.tex_width,
        glr.tex_height,
    ];

    let texture_coord_90: [GlFloat; 8] = [
        0.0,
        glr.tex_height,
        glr.tex_width,
        glr.tex_height,
        0.0,
        0.0,
        glr.tex_width,
        0.0,
    ];

    let (mut left, mut right, mut top, mut bottom, texture_coord) = match orientation {
        VideoOrientation::TopLeft | VideoOrientation::TopRight => {
            (glr.left, glr.right, glr.top, glr.bottom, texture_coord_normal)
        }
        VideoOrientation::LeftTop | VideoOrientation::LeftBottom => (
            glr.bottom,
            glr.top,
            -glr.left,
            -glr.right,
            texture_coord_90,
        ),
        VideoOrientation::BottomLeft | VideoOrientation::BottomRight => (
            -glr.left,
            -glr.right,
            -glr.top,
            -glr.bottom,
            texture_coord_normal,
        ),
        VideoOrientation::RightTop | VideoOrientation::RightBottom => (
            -glr.bottom,
            -glr.top,
            glr.left,
            glr.right,
            texture_coord_90,
        ),
    };

    if orientation.is_mirror() {
        match orientation {
            VideoOrientation::TopRight | VideoOrientation::BottomLeft => {
                left = -left;
                right = -right;
            }
            VideoOrientation::LeftTop | VideoOrientation::RightBottom => {
                top = -top;
                bottom = -bottom;
            }
            _ => {}
        }
    }

    let vertex_coord: [GlFloat; 8] = [left, top, left, bottom, right, top, right, bottom];
    (vertex_coord, texture_coord)
}

/// Releases any non-zero OpenGL textures stored in `regions`.
fn delete_region_textures(interop: &mut dyn GlInterop, regions: &[GlRegion]) {
    for region in regions {
        if region.texture != 0 {
            interop.delete_textures(&[region.texture]);
        }
    }
}

/// Computes `stdc_bit_ceil(v)` safely as `GlSizei` (returning at least `1`).
fn bit_ceil_gl_sizei(v: u32) -> VlcResult<GlSizei> {
    let ceil = v
        .checked_next_power_of_two()
        .ok_or_else(|| VlcError::InvalidArg(format!("dimension {v} overflows power-of-two")))?;
    GlSizei::try_from(ceil)
        .map_err(|_| VlcError::InvalidArg(format!("dimension {ceil} exceeds GLsizei::MAX")))
}

/// Populates `regions` for `subpic`, recycling matching textures from `last`.
fn prepare_regions(
    interop: &mut dyn GlInterop,
    subpic: &mut RenderSubpicture,
    out_w: f64,
    out_h: f64,
    last: &mut [GlRegion],
    regions: &mut Vec<GlRegion>,
) -> VlcResult<()> {
    for r in &mut subpic.regions {
        let vis_w = r.picture.format.visible_width;
        let vis_h = r.picture.format.visible_height;
        let tex_pot_w = bit_ceil_gl_sizei(vis_w)?;
        let tex_pot_h = bit_ceil_gl_sizei(vis_h)?;

        let mut glr = GlRegion {
            texture: 0,
            width: tex_pot_w,
            height: tex_pot_h,
            tex_width: vis_w as f32 / tex_pot_w as f32,
            tex_height: vis_h as f32 / tex_pot_h as f32,
            alpha: r.alpha as f32 / 255.0,
            left: (2.0 * (r.place.x as f64) / out_w - 1.0) as f32,
            top: (-2.0 * (r.place.y as f64) / out_h + 1.0) as f32,
            right: (2.0 * (r.place.x as f64 + r.place.width as f64) / out_w - 1.0) as f32,
            bottom: (-2.0 * (r.place.y as f64 + r.place.height as f64) / out_h + 1.0) as f32,
        };

        // Try to recycle a texture allocated by the previous call.
        for prev in last.iter_mut() {
            if prev.texture != 0 && prev.width == glr.width && prev.height == glr.height {
                glr.texture = prev.texture;
                *prev = GlRegion::default();
                break;
            }
        }

        let first_plane = match r.picture.planes.first() {
            Some(plane) => plane,
            None => {
                if glr.texture != 0 {
                    interop.delete_textures(&[glr.texture]);
                }
                return Err(VlcError::InvalidArg(
                    "subpicture region picture has no planes".into(),
                ));
            }
        };

        let pixels_offset = (r.picture.format.y_offset as usize)
            .saturating_mul(first_plane.pitch)
            .saturating_add(
                (r.picture.format.x_offset as usize).saturating_mul(first_plane.pixel_pitch),
            );

        let mut newly_generated = false;
        if glr.texture == 0 {
            let mut tex = 0;
            if interop
                .generate_textures(
                    &mut glr.width,
                    &mut glr.height,
                    std::slice::from_mut(&mut tex),
                )
                .is_err()
            {
                break;
            }
            glr.texture = tex;
            newly_generated = true;
        }

        // Use the visible pitch of the region.
        if let Some(plane0) = r.picture.planes.get_mut(0) {
            plane0.visible_pitch = (vis_w as usize).saturating_mul(plane0.pixel_pitch);
        }

        let width = GlSizei::try_from(vis_w).map_err(|_| {
            if newly_generated && glr.texture != 0 {
                interop.delete_textures(&[glr.texture]);
            }
            VlcError::InvalidArg("visible_width exceeds GLsizei::MAX".into())
        })?;
        let height = GlSizei::try_from(vis_h).map_err(|_| {
            if newly_generated && glr.texture != 0 {
                interop.delete_textures(&[glr.texture]);
            }
            VlcError::InvalidArg("visible_height exceeds GLsizei::MAX".into())
        })?;

        if interop
            .update_textures(
                &[glr.texture],
                &[width],
                &[height],
                &mut r.picture,
                &[pixels_offset],
            )
            .is_err()
        {
            if newly_generated && glr.texture != 0 {
                interop.delete_textures(&[glr.texture]);
            }
            break;
        }

        regions.push(glr);
    }

    Ok(())
}

impl VlcGlSubRenderer {
    /// Creates a new subpictures renderer (`vlc_gl_sub_renderer_New`).
    pub fn new(
        gl: VlcGlContext,
        api: VlcGlApi,
        vt: &mut dyn OpenGlVtable,
        interop: &dyn GlInterop,
    ) -> VlcResult<Self> {
        if interop.handle_texs_gen() {
            return Err(VlcError::InvalidArg(
                "sub_renderer requires interop with handle_texs_gen == false".into(),
            ));
        }

        let glsl_version = format_glsl_version_header(gl.api_type, &api);
        let vertex_shader = [glsl_version.as_str(), VERTEX_SHADER_SRC];
        let fragment_shader = [glsl_version.as_str(), FRAGMENT_SHADER_SRC];

        let program_id = vt.build_program(&vertex_shader, &fragment_shader)?;
        if program_id == 0 {
            return Err(VlcError::Generic("vlc_gl_BuildProgram returned 0".into()));
        }

        let (uloc, aloc) = match fetch_locations(vt, program_id) {
            Ok(locs) => locs,
            Err(err) => {
                vt.delete_program(program_id);
                return Err(err);
            }
        };

        let mut buffer_objects = vec![0; INITIAL_BUFFER_OBJECT_COUNT];
        vt.gen_buffers(&mut buffer_objects);

        Ok(Self {
            gl,
            api,
            regions: Vec::new(),
            output_width: 0,
            output_height: 0,
            program_id,
            aloc,
            uloc,
            buffer_objects,
        })
    }

    /// Deletes all GL buffers, cached textures, and the shader program (`vlc_gl_sub_renderer_Delete`).
    pub fn delete(mut self, vt: &mut dyn OpenGlVtable, interop: &mut dyn GlInterop) {
        if !self.buffer_objects.is_empty() {
            vt.delete_buffers(&self.buffer_objects);
            self.buffer_objects.clear();
        }

        delete_region_textures(interop, &self.regions);
        self.regions.clear();

        if self.program_id != 0 {
            vt.delete_program(self.program_id);
            self.program_id = 0;
        }
    }

    /// Sets the target output viewport size (`vlc_gl_sub_renderer_SetOutputSize`).
    pub fn set_output_size(&mut self, width: u32, height: u32) {
        self.output_width = width;
        self.output_height = height;
    }

    /// Updates the GL context orientation (e.g., if display orientation changes).
    pub fn set_orientation(&mut self, orientation: VideoOrientation) {
        self.gl.orientation = orientation;
    }

    /// Prepares textures and coordinates for the given subpicture (`vlc_gl_sub_renderer_Prepare`).
    pub fn prepare(
        &mut self,
        vt: &dyn OpenGlVtable,
        interop: &mut dyn GlInterop,
        subpicture: Option<&mut RenderSubpicture>,
    ) -> VlcResult<()> {
        check_gl_no_error(vt)?;

        if self.output_width == 0 || self.output_height == 0 {
            return Err(VlcError::InvalidArg(
                "output_width and output_height must be non-zero".into(),
            ));
        }

        let mut last = std::mem::take(&mut self.regions);
        let out_w = self.output_width as f64;
        let out_h = self.output_height as f64;

        if let Some(subpic) = subpicture {
            let mut regions = Vec::with_capacity(subpic.regions.len());

            if let Err(err) = prepare_regions(interop, subpic, out_w, out_h, &mut last, &mut regions)
            {
                delete_region_textures(interop, &regions);
                delete_region_textures(interop, &last);
                return Err(err);
            }

            self.regions = regions;
        }

        delete_region_textures(interop, &last);
        check_gl_no_error(vt)
    }

    /// Draws the prepared subpicture regions (`vlc_gl_sub_renderer_Draw`).
    pub fn draw(&mut self, vt: &mut dyn OpenGlVtable, interop: &dyn GlInterop) -> VlcResult<()> {
        check_gl_no_error(vt)?;

        if self.program_id == 0 {
            return Err(VlcError::InvalidArg("shader program is not initialized".into()));
        }

        vt.use_program(self.program_id);
        vt.enable(GL_BLEND);
        vt.blend_func(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);

        let vp_w = GlSizei::try_from(self.output_width)
            .map_err(|_| VlcError::InvalidArg("output_width exceeds GLsizei::MAX".into()))?;
        let vp_h = GlSizei::try_from(self.output_height)
            .map_err(|_| VlcError::InvalidArg("output_height exceeds GLsizei::MAX".into()))?;
        vt.viewport(0, 0, vp_w, vp_h);

        // We need two buffer objects for each region: vertex and texture coordinates.
        let needed_buffers = self.regions.len().saturating_mul(2);
        if needed_buffers > self.buffer_objects.len() {
            if !self.buffer_objects.is_empty() {
                vt.delete_buffers(&self.buffer_objects);
                self.buffer_objects.clear();
            }
            self.buffer_objects.resize(needed_buffers, 0);
            vt.gen_buffers(&mut self.buffer_objects);
        }

        vt.active_texture(GL_TEXTURE0);
        let tex_target = interop.tex_target();
        let tex_coords_loc = GlUint::try_from(self.aloc.tex_coords_in)
            .map_err(|_| VlcError::Generic("invalid tex_coords_in attribute location".into()))?;
        let vertex_pos_loc = GlUint::try_from(self.aloc.vertex_pos)
            .map_err(|_| VlcError::Generic("invalid vertex_pos attribute location".into()))?;

        for (i, glr) in self.regions.iter().enumerate() {
            if glr.texture == 0 {
                return Err(VlcError::Generic(
                    "attempted to draw region with null texture".into(),
                ));
            }

            let (vertex_coord, texture_coord) = compute_oriented_quad(glr, self.gl.orientation);

            vt.bind_texture(tex_target, glr.texture);
            vt.uniform_1f(self.uloc.alpha, glr.alpha);

            vt.bind_buffer(GL_ARRAY_BUFFER, self.buffer_objects[2 * i]);
            vt.buffer_data_f32(GL_ARRAY_BUFFER, &texture_coord, GL_STATIC_DRAW);
            vt.enable_vertex_attrib_array(tex_coords_loc);
            vt.vertex_attrib_pointer(tex_coords_loc, 2, GL_FLOAT, false, 0, 0);

            vt.bind_buffer(GL_ARRAY_BUFFER, self.buffer_objects[2 * i + 1]);
            vt.buffer_data_f32(GL_ARRAY_BUFFER, &vertex_coord, GL_STATIC_DRAW);
            vt.enable_vertex_attrib_array(vertex_pos_loc);
            vt.vertex_attrib_pointer(vertex_pos_loc, 2, GL_FLOAT, false, 0, 0);

            vt.draw_arrays(GL_TRIANGLE_STRIP, 0, 4);
        }

        vt.disable(GL_BLEND);
        check_gl_no_error(vt)
    }

    pub fn regions(&self) -> &[GlRegion] {
        &self.regions
    }

    pub fn output_size(&self) -> (u32, u32) {
        (self.output_width, self.output_height)
    }

    pub fn program_id(&self) -> GlUint {
        self.program_id
    }

    pub fn api(&self) -> VlcGlApi {
        self.api
    }

    pub fn buffer_object_count(&self) -> usize {
        self.buffer_objects.len()
    }

    pub fn attrib_locations(&self) -> AttribLocations {
        self.aloc
    }

    pub fn uniform_locations(&self) -> UniformLocations {
        self.uloc
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[derive(Debug, Default)]
    struct MockVtable {
        next_program: GlUint,
        next_buffer: GlUint,
        active_programs: Vec<GlUint>,
        deleted_programs: Vec<GlUint>,
        active_buffers: Vec<GlUint>,
        deleted_buffers: Vec<GlUint>,
        current_bound_buffer: GlUint,
        bound_buffers: HashMap<GlUint, Vec<GlFloat>>,
        bound_textures: Vec<(GlEnum, GlUint)>,
        uniforms_1f: Vec<(GlInt, GlFloat)>,
        draw_calls: Vec<(GlEnum, GlInt, GlSizei)>,
        blend_enabled_history: Vec<bool>,
        viewport_calls: Vec<(GlInt, GlInt, GlSizei, GlSizei)>,
        last_vertex_sources: Vec<String>,
        last_fragment_sources: Vec<String>,
        missing_location: Option<String>,
        gl_error: GlEnum,
    }

    impl MockVtable {
        fn new() -> Self {
            Self {
                next_program: 10,
                next_buffer: 100,
                ..Self::default()
            }
        }
    }

    impl OpenGlVtable for MockVtable {
        fn build_program(
            &mut self,
            vertex_sources: &[&str],
            fragment_sources: &[&str],
        ) -> VlcResult<GlUint> {
            self.last_vertex_sources = vertex_sources.iter().map(|s| (*s).to_string()).collect();
            self.last_fragment_sources = fragment_sources.iter().map(|s| (*s).to_string()).collect();
            let id = self.next_program;
            self.next_program += 1;
            self.active_programs.push(id);
            Ok(id)
        }

        fn delete_program(&mut self, program: GlUint) {
            self.deleted_programs.push(program);
            self.active_programs.retain(|&p| p != program);
        }

        fn use_program(&mut self, _program: GlUint) {}

        fn get_uniform_location(&self, _program: GlUint, name: &str) -> GlInt {
            if self.missing_location.as_deref() == Some(name) {
                return -1;
            }
            match name {
                "sampler" => 1,
                "alpha" => 2,
                _ => -1,
            }
        }

        fn get_attrib_location(&self, _program: GlUint, name: &str) -> GlInt {
            if self.missing_location.as_deref() == Some(name) {
                return -1;
            }
            match name {
                "vertex_pos" => 3,
                "tex_coords_in" => 4,
                _ => -1,
            }
        }

        fn gen_buffers(&mut self, buffers: &mut [GlUint]) {
            for slot in buffers {
                *slot = self.next_buffer;
                self.active_buffers.push(*slot);
                self.next_buffer += 1;
            }
        }

        fn delete_buffers(&mut self, buffers: &[GlUint]) {
            self.deleted_buffers.extend_from_slice(buffers);
            self.active_buffers.retain(|id| !buffers.contains(id));
        }

        fn bind_buffer(&mut self, _target: GlEnum, buffer: GlUint) {
            self.current_bound_buffer = buffer;
            self.bound_buffers.entry(buffer).or_default();
        }

        fn buffer_data_f32(&mut self, _target: GlEnum, data: &[GlFloat], _usage: GlEnum) {
            self.bound_buffers
                .insert(self.current_bound_buffer, data.to_vec());
        }

        fn enable_vertex_attrib_array(&mut self, _index: GlUint) {}

        fn vertex_attrib_pointer(
            &mut self,
            _index: GlUint,
            _size: GlInt,
            _data_type: GlEnum,
            _normalized: bool,
            _stride: GlSizei,
            _offset: usize,
        ) {
        }

        fn enable(&mut self, cap: GlEnum) {
            if cap == GL_BLEND {
                self.blend_enabled_history.push(true);
            }
        }

        fn disable(&mut self, cap: GlEnum) {
            if cap == GL_BLEND {
                self.blend_enabled_history.push(false);
            }
        }

        fn blend_func(&mut self, _sfactor: GlEnum, _dfactor: GlEnum) {}

        fn viewport(&mut self, x: GlInt, y: GlInt, width: GlSizei, height: GlSizei) {
            self.viewport_calls.push((x, y, width, height));
        }

        fn active_texture(&mut self, _texture: GlEnum) {}

        fn bind_texture(&mut self, target: GlEnum, texture: GlUint) {
            self.bound_textures.push((target, texture));
        }

        fn uniform_1f(&mut self, location: GlInt, v0: GlFloat) {
            self.uniforms_1f.push((location, v0));
        }

        fn draw_arrays(&mut self, mode: GlEnum, first: GlInt, count: GlSizei) {
            self.draw_calls.push((mode, first, count));
        }

        fn get_error(&self) -> GlEnum {
            self.gl_error
        }
    }

    #[derive(Debug, Default)]
    struct MockInterop {
        handle_texs_gen: bool,
        next_tex: GlUint,
        generated: Vec<(GlUint, GlSizei, GlSizei)>,
        deleted: Vec<GlUint>,
        updates: Vec<(GlUint, GlSizei, GlSizei, usize, usize)>,
    }

    impl MockInterop {
        fn new() -> Self {
            Self {
                next_tex: 500,
                ..Self::default()
            }
        }
    }

    impl GlInterop for MockInterop {
        fn handle_texs_gen(&self) -> bool {
            self.handle_texs_gen
        }

        fn tex_target(&self) -> GlEnum {
            GL_TEXTURE_2D
        }

        fn generate_textures(
            &mut self,
            tex_width: &mut GlSizei,
            tex_height: &mut GlSizei,
            textures: &mut [GlUint],
        ) -> VlcResult<()> {
            for tex in textures {
                *tex = self.next_tex;
                self.generated.push((*tex, *tex_width, *tex_height));
                self.next_tex += 1;
            }
            Ok(())
        }

        fn delete_textures(&mut self, textures: &[GlUint]) {
            self.deleted.extend_from_slice(textures);
        }

        fn update_textures(
            &mut self,
            textures: &[GlUint],
            width: &[GlSizei],
            height: &[GlSizei],
            picture: &mut SubpicturePicture,
            plane_offsets: &[usize],
        ) -> VlcResult<()> {
            self.updates.push((
                textures[0],
                width[0],
                height[0],
                plane_offsets[0],
                picture.planes[0].visible_pitch,
            ));
            Ok(())
        }
    }

    fn make_region(vis_w: u32, vis_h: u32, x: i32, y: i32, w: u32, h: u32, alpha: u8) -> SubpictureRegionRendered {
        SubpictureRegionRendered {
            picture: SubpicturePicture {
                format: PictureFormat {
                    visible_width: vis_w,
                    visible_height: vis_h,
                    x_offset: 2,
                    y_offset: 3,
                },
                planes: vec![PicturePlane {
                    pitch: 256,
                    pixel_pitch: 4,
                    visible_pitch: 0,
                    pixels: Vec::new(),
                }],
            },
            place: SubpicturePlace {
                x,
                y,
                width: w,
                height: h,
            },
            alpha,
        }
    }

    #[test]
    fn test_shader_version_and_init_cleanup() {
        assert_eq!(
            format_glsl_version_header(GlApiType::OpenGlEs2, &VlcGlApi { glsl_version: 320 }),
            "#version 100\n"
        );
        assert_eq!(
            format_glsl_version_header(GlApiType::OpenGl, &VlcGlApi { glsl_version: 460 }),
            "#version 410\n"
        );
        assert_eq!(
            format_glsl_version_header(GlApiType::OpenGl, &VlcGlApi { glsl_version: 330 }),
            "#version 330\n"
        );

        let mut vt = MockVtable::new();
        let mut interop = MockInterop::new();
        let sr = VlcGlSubRenderer::new(
            VlcGlContext::default(),
            VlcGlApi { glsl_version: 450 },
            &mut vt,
            &interop,
        )
        .expect("renderer init should succeed");

        assert_eq!(sr.buffer_object_count(), INITIAL_BUFFER_OBJECT_COUNT);
        assert_eq!(vt.last_vertex_sources[0], "#version 410\n");
        assert_eq!(vt.last_fragment_sources[0], "#version 410\n");
        assert_eq!(sr.uniform_locations(), UniformLocations { sampler: 1, alpha: 2 });
        assert_eq!(
            sr.attrib_locations(),
            AttribLocations {
                vertex_pos: 3,
                tex_coords_in: 4
            }
        );

        sr.delete(&mut vt, &mut interop);
        assert!(vt.active_programs.is_empty());
        assert_eq!(vt.deleted_programs, vec![10]);
        assert!(vt.active_buffers.is_empty());

        // Missing uniform/attribute cleans up compiled program.
        vt.missing_location = Some("alpha".into());
        let err = VlcGlSubRenderer::new(
            VlcGlContext::default(),
            VlcGlApi::default(),
            &mut vt,
            &interop,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(vt.active_programs.is_empty());
    }

    #[test]
    fn test_prepare_pot_coords_and_texture_recycling() {
        let mut vt = MockVtable::new();
        let mut interop = MockInterop::new();
        let mut sr = VlcGlSubRenderer::new(
            VlcGlContext::default(),
            VlcGlApi::default(),
            &mut vt,
            &interop,
        )
        .unwrap();

        // Rejects zero output dimensions (VLC_EINVAL).
        assert!(matches!(
            sr.prepare(&vt, &mut interop, None),
            Err(VlcError::InvalidArg(_))
        ));

        sr.set_output_size(1000, 500);
        let mut subpic = RenderSubpicture {
            regions: vec![make_region(13, 9, 250, 125, 500, 250, 255)],
        };
        sr.prepare(&vt, &mut interop, Some(&mut subpic)).unwrap();

        assert_eq!(sr.regions().len(), 1);
        let r = &sr.regions()[0];
        assert_eq!(r.texture, 500);
        assert_eq!((r.width, r.height), (16, 16));
        assert!((r.tex_width - 13.0 / 16.0).abs() < 1e-6);
        assert!((r.tex_height - 9.0 / 16.0).abs() < 1e-6);
        assert!((r.alpha - 1.0).abs() < 1e-6);
        assert!((r.left - (-0.5)).abs() < 1e-6);
        assert!((r.top - 0.5).abs() < 1e-6);
        assert!((r.right - 0.5).abs() < 1e-6);
        assert!((r.bottom - (-0.5)).abs() < 1e-6);

        // Verify pixels_offset = 3 * 256 + 2 * 4 = 776, visible_pitch = 13 * 4 = 52.
        assert_eq!(interop.updates[0], (500, 13, 9, 776, 52));

        // Second frame with 15x12 still rounds to 16x16 -> recycles texture 500.
        let mut subpic2 = RenderSubpicture {
            regions: vec![make_region(15, 12, 0, 0, 500, 250, 128)],
        };
        sr.prepare(&vt, &mut interop, Some(&mut subpic2)).unwrap();
        assert_eq!(interop.generated.len(), 1);
        assert!(interop.deleted.is_empty());
        assert_eq!(sr.regions()[0].texture, 500);

        // Empty subpicture releases recycled texture 500.
        sr.prepare(&vt, &mut interop, None).unwrap();
        assert!(sr.regions().is_empty());
        assert_eq!(interop.deleted, vec![500]);

        sr.delete(&mut vt, &mut interop);
    }

    #[test]
    fn test_draw_dynamic_vbo_growth_and_orientations() {
        let mut vt = MockVtable::new();
        let mut interop = MockInterop::new();
        let mut sr = VlcGlSubRenderer::new(
            VlcGlContext::default(),
            VlcGlApi::default(),
            &mut vt,
            &interop,
        )
        .unwrap();
        sr.set_output_size(800, 600);

        // 5 regions require 10 buffer objects (> INITIAL_BUFFER_OBJECT_COUNT = 8).
        let mut subpic = RenderSubpicture {
            regions: (0..5)
                .map(|i| make_region(10, 10, i * 20, 10, 20, 20, 200))
                .collect(),
        };
        sr.prepare(&vt, &mut interop, Some(&mut subpic)).unwrap();
        sr.draw(&mut vt, &interop).unwrap();

        assert_eq!(sr.buffer_object_count(), 10);
        assert_eq!(vt.deleted_buffers.len(), 8);
        assert_eq!(vt.active_buffers.len(), 10);
        assert_eq!(vt.draw_calls.len(), 5);
        assert_eq!(vt.bound_textures.len(), 5);
        assert_eq!(vt.uniforms_1f.len(), 5);
        assert_eq!(vt.bound_buffers.len(), 10);
        assert_eq!(vt.blend_enabled_history, vec![true, false]);
        assert_eq!(vt.viewport_calls, vec![(0, 0, 800, 600)]);

        // Orientation + mirror checks on a known quad.
        let sample = GlRegion {
            texture: 1,
            width: 16,
            height: 16,
            alpha: 1.0,
            left: -0.5,
            top: 0.8,
            right: 0.2,
            bottom: -0.4,
            tex_width: 0.75,
            tex_height: 0.5,
        };

        let (v_tl, t_tl) = compute_oriented_quad(&sample, VideoOrientation::TopLeft);
        assert_eq!(v_tl, [-0.5, 0.8, -0.5, -0.4, 0.2, 0.8, 0.2, -0.4]);
        assert_eq!(t_tl, [0.0, 0.0, 0.0, 0.5, 0.75, 0.0, 0.75, 0.5]);

        let (v_tr, t_tr) = compute_oriented_quad(&sample, VideoOrientation::TopRight);
        assert_eq!(v_tr, [0.5, 0.8, 0.5, -0.4, -0.2, 0.8, -0.2, -0.4]);
        assert_eq!(t_tr, t_tl);

        let (v_lt, t_lt) = compute_oriented_quad(&sample, VideoOrientation::LeftTop);
        assert_eq!(v_lt, [-0.4, -0.5, -0.4, 0.2, 0.8, -0.5, 0.8, 0.2]);
        assert_eq!(t_lt, [0.0, 0.5, 0.75, 0.5, 0.0, 0.0, 0.75, 0.0]);

        sr.delete(&mut vt, &mut interop);
    }

    #[test]
    fn test_interop_validation_and_error_handling() {
        let mut vt = MockVtable::new();
        let mut interop = MockInterop::new();
        interop.handle_texs_gen = true;

        let err = VlcGlSubRenderer::new(
            VlcGlContext::default(),
            VlcGlApi::default(),
            &mut vt,
            &interop,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        interop.handle_texs_gen = false;
        let mut sr = VlcGlSubRenderer::new(
            VlcGlContext::default(),
            VlcGlApi::default(),
            &mut vt,
            &interop,
        )
        .unwrap();
        sr.set_output_size(640, 480);

        let mut bad_subpic = RenderSubpicture {
            regions: vec![SubpictureRegionRendered::default()],
        };
        assert!(matches!(
            sr.prepare(&vt, &mut interop, Some(&mut bad_subpic)),
            Err(VlcError::InvalidArg(_))
        ));

        sr.delete(&mut vt, &mut interop);
    }
}
