//! Pure-Rust port of `modules/video_output/opengl/renderer.c` from `videolan/vlc`.
//!
//! Copyright (C) 2004-2020 VLC authors and VideoLAN
//! Copyright (C) 2009, 2011 Laurent Aimar
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), matching upstream `videolan/vlc` provenance.

use std::f32::consts::PI;

use crate::prelude::*;

/// Radius of the projection sphere used for equirectangular 360 rendering.
pub const SPHERE_RADIUS: f32 = 1.0;

/// Default horizontal field of view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;
/// Maximum allowed horizontal field of view in degrees (`FIELD_OF_VIEW_DEGREES_MAX`).
pub const FIELD_OF_VIEW_DEGREES_MAX: f32 = 150.0;
/// Minimum allowed horizontal field of view in degrees (`FIELD_OF_VIEW_DEGREES_MIN`).
pub const FIELD_OF_VIEW_DEGREES_MIN: f32 = 20.0;

/// FOV threshold in degrees above which camera zoom `f_z` is dynamically adjusted.
pub const VIEWPOINT_Z_THRESH_DEGREES: f32 = 90.0;

/// Latitude and longitude subdivisions for `build_sphere`.
pub const SPHERE_LAT_BANDS: usize = 128;
pub const SPHERE_LON_BANDS: usize = 128;

/// OpenGL buffer / draw constants mirrored for self-contained rendering calls.
pub const GL_FALSE: u8 = 0;
pub const GL_TRIANGLES: u32 = 0x0004;
pub const GL_UNSIGNED_SHORT: u32 = 0x1403;
pub const GL_FLOAT: u32 = 0x1406;
pub const GL_COLOR_BUFFER_BIT: u32 = 0x0000_4000;
pub const GL_ARRAY_BUFFER: u32 = 0x8892;
pub const GL_ELEMENT_ARRAY_BUFFER: u32 = 0x8893;
pub const GL_STATIC_DRAW: u32 = 0x88E4;

/// 4x4 column-major identity matrix (`MATRIX4_IDENTITY`).
pub const MATRIX4_IDENTITY: [f32; 16] = [
    1.0, 0.0, 0.0, 0.0,
    0.0, 1.0, 0.0, 0.0,
    0.0, 0.0, 1.0, 0.0,
    0.0, 0.0, 0.0, 1.0,
];

/// Vertex shader body appended after the sampler's GLSL `#version` header.
pub const VERTEX_SHADER_BODY: &str = "\
#if __VERSION__ < 300\n\
attribute vec2 PicCoordsIn;\n\
varying vec2 PicCoords;\n\
attribute vec3 VertexPosition;\n\
#else\n\
in vec2 PicCoordsIn;\n\
out vec2 PicCoords;\n\
in vec3 VertexPosition;\n\
#endif\n\
uniform mat4 ProjectionMatrix;\n\
uniform mat4 ZoomMatrix;\n\
uniform mat4 ViewMatrix;\n\
uniform mat4 OrientationMatrix;\n\
void main() {\n\
 PicCoords = PicCoordsIn;\n\
 gl_Position = OrientationMatrix * ProjectionMatrix * ZoomMatrix * ViewMatrix\n\
               * vec4(VertexPosition, 1.0);\n\
}\n";

/// Fragment shader body appended after the sampler's `version`, `extensions`,
/// `precision`, and `body` (`vlc_texture`) chunks.
pub const FRAGMENT_SHADER_BODY: &str = "\
#if __VERSION__ < 300\n\
#define FragColor gl_FragColor\n\
varying vec2 PicCoords;\n\
#else\n\
in vec2 PicCoords;\n\
out vec4 FragColor;\n\
#endif\n\
void main() {\n\
 FragColor = vlc_texture(PicCoords);\n\
}\n";

/// Picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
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
    pub const NORMAL: Self = Self::TopLeft;
    pub const HFLIPPED: Self = Self::TopRight;
    pub const VFLIPPED: Self = Self::BottomLeft;
    pub const ROTATED_180: Self = Self::BottomRight;
    pub const TRANSPOSED: Self = Self::LeftTop;
    pub const ROTATED_270: Self = Self::LeftBottom;
    pub const ROTATED_90: Self = Self::RightTop;
    pub const ANTI_TRANSPOSED: Self = Self::RightBottom;

    /// Returns `true` if the orientation includes a mirror reflection (`ORIENT_IS_MIRROR`).
    #[inline]
    pub const fn is_mirror(self) -> bool {
        ((self as u8) & 1) != 0
    }

    /// Returns `true` if the orientation swaps width and height (`ORIENT_IS_SWAP`).
    #[inline]
    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }
}

/// Video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular = 0,
    Equirectangular = 1,
    CubemapLayoutStandard = 0x100,
}

/// Video stereoscopic multiview mode (`video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoMultiviewMode {
    #[default]
    Mode2D = 0,
    StereoSbs = 1,
    StereoTb = 2,
    StereoRow = 3,
    StereoCol = 4,
    StereoFrame = 5,
    StereoCheckerboard = 6,
}

/// Stereoscopic display output mode (`vlc_stereoscopic_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VlcStereoscopicMode {
    #[default]
    Auto = 0,
    Stereo = 1,
    LeftOnly = 2,
    RightOnly = 3,
    SideBySide = 4,
}

/// Viewpoint angles and field of view in degrees (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcViewpoint {
    /// Initializes a viewpoint to level orientation with default 80-degree FOV (`vlc_viewpoint_init`).
    pub const fn new() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }

    /// Creates a viewpoint from Euler angles in degrees (`vlc_viewpoint_from_euler`).
    pub const fn from_euler(yaw: f32, pitch: f32, roll: f32) -> Self {
        Self {
            yaw,
            pitch,
            roll,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }

    /// Builds a viewpoint representing a 2D picture orientation (`vlc_viewpoint_from_orientation`).
    pub const fn from_orientation(orient: VideoOrientation) -> Self {
        match orient {
            VideoOrientation::TopLeft | VideoOrientation::TopRight => {
                Self::from_euler(0.0, 0.0, 0.0)
            }
            VideoOrientation::RightTop | VideoOrientation::RightBottom => {
                Self::from_euler(0.0, 0.0, -90.0)
            }
            VideoOrientation::BottomRight | VideoOrientation::BottomLeft => {
                Self::from_euler(0.0, 0.0, -180.0)
            }
            VideoOrientation::LeftBottom | VideoOrientation::LeftTop => {
                Self::from_euler(0.0, 0.0, -270.0)
            }
        }
    }

    /// Converts the viewpoint into a column-major 4x4 transformation matrix (`vlc_viewpoint_to_4x4`).
    pub fn to_4x4(&self) -> [f32; 16] {
        let yaw = -self.yaw * PI / 180.0;
        let pitch = -self.pitch * PI / 180.0;
        let roll = -self.roll * PI / 180.0;

        let (sp, cp) = pitch.sin_cos();
        let x_rot = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, cp, -sp, 0.0],
            [0.0, sp, cp, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];

        let (sy, cy) = yaw.sin_cos();
        let y_rot = [
            [cy, 0.0, sy, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [-sy, 0.0, cy, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];

        let (sr, cr) = roll.sin_cos();
        let z_rot = [
            [cr, sr, 0.0, 0.0],
            [-sr, cr, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];

        let mut m = [0.0f32; 16];
        for i in 0..4 {
            for j in 0..4 {
                for k in 0..4 {
                    for l in 0..4 {
                        m[4 * i + l] += y_rot[i][j] * x_rot[j][k] * z_rot[k][l];
                    }
                }
            }
        }
        m
    }
}

/// Texture dimensions (`struct vlc_gl_tex_size`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlTexSize {
    pub width: u32,
    pub height: u32,
}

/// OpenGL picture handle and 2x3 column-major picture-to-texture matrix (`struct vlc_gl_picture`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlPicture {
    pub textures: [u32; 4],
    /// Column-major 2x3 matrix `[a, d, b, e, c, f]`.
    pub mtx: [f32; 6],
    pub mtx_has_changed: bool,
}

impl Default for VlcGlPicture {
    fn default() -> Self {
        Self {
            textures: [0; 4],
            mtx: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            mtx_has_changed: true,
        }
    }
}

impl VlcGlPicture {
    /// Transforms `(x, y)` picture coordinates into texture coordinates in place
    /// (`vlc_gl_picture_ToTexCoords`).
    pub fn to_tex_coords_in_place(&self, coords: &mut [f32]) {
        let m = &self.mtx;
        for pair in coords.chunks_exact_mut(2) {
            let x = pair[0];
            let y = pair[1];
            pair[0] = m[0] * x + m[2] * y + m[4];
            pair[1] = m[1] * x + m[3] * y + m[5];
        }
    }
}

/// Per-frame metadata passed to `Draw` (`struct vlc_gl_input_meta`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcGlInputMeta {
    pub pts: VlcTick,
    pub plane: u32,
    pub orientation: VideoOrientation,
}

impl Default for VlcGlInputMeta {
    fn default() -> Self {
        Self {
            pts: VLC_TICK_INVALID,
            plane: 0,
            orientation: VideoOrientation::NORMAL,
        }
    }
}

/// Subset of `video_format_t` inspected by the OpenGL renderer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RendererVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub space: i32,
    pub projection_mode: VideoProjectionMode,
    pub multiview_mode: VideoMultiviewMode,
    pub cubemap_padding: u32,
}

/// Shader fragments exposed by an OpenGL sampler (`sampler->shader`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GlSamplerShader {
    pub version: String,
    pub precision: String,
    pub extensions: Option<String>,
    pub body: String,
}

/// Trait abstracting `struct vlc_gl_sampler` and `struct vlc_gl_sampler_ops`.
pub trait VlcGlSampler {
    fn fmt_in(&self) -> &RendererVideoFormat;
    fn shader(&self) -> &GlSamplerShader;
    fn fetch_locations(&mut self, program_id: u32);
    fn load(&mut self);
    fn update(&mut self, pic: &VlcGlPicture) -> VlcResult<()>;
}

/// Trait abstracting `opengl_vtable_t` + `vlc_gl_BuildProgram`.
pub trait GlVtable {
    fn build_program(
        &mut self,
        vertex_shader: &[&str],
        fragment_shader: &[&str],
    ) -> VlcResult<u32>;
    fn delete_program(&mut self, program: u32);
    fn get_uniform_location(&self, program: u32, name: &str) -> i32;
    fn get_attrib_location(&self, program: u32, name: &str) -> i32;

    fn gen_vertex_array(&mut self) -> u32;
    fn delete_vertex_array(&mut self, vao: u32);
    fn bind_vertex_array(&mut self, vao: u32);

    fn gen_buffer(&mut self) -> u32;
    fn delete_buffer(&mut self, buf: u32);
    fn bind_buffer(&mut self, target: u32, buf: u32);
    fn buffer_data_f32(&mut self, target: u32, data: &[f32], usage: u32);
    fn buffer_data_u16(&mut self, target: u32, data: &[u16], usage: u32);

    fn clear_color(&mut self, r: f32, g: f32, b: f32, a: f32);
    fn clear(&mut self, mask: u32);
    fn use_program(&mut self, program: u32);

    fn enable_vertex_attrib_array(&mut self, index: u32);
    fn vertex_attrib_pointer(
        &mut self,
        index: u32,
        size: i32,
        type_: u32,
        normalized: bool,
        stride: i32,
        offset: usize,
    );
    fn uniform_matrix4fv(&mut self, location: i32, count: i32, transpose: bool, value: &[f32; 16]);
    fn draw_elements(&mut self, mode: u32, count: i32, type_: u32, offset: usize);
}

/// Generated mesh buffers for rectangle, sphere, or cubemap geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshGeometry {
    pub vertices: Vec<f32>,
    pub tex_coords: Vec<f32>,
    pub indices: Vec<u16>,
    pub nb_vertices: usize,
    pub nb_indices: usize,
}

/// Transformation matrices uploaded as uniforms (`renderer->var`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct RendererMatrices {
    pub projection_matrix: [f32; 16],
    pub zoom_matrix: [f32; 16],
    pub view_matrix: [f32; 16],
}

impl Default for RendererMatrices {
    fn default() -> Self {
        Self {
            projection_matrix: MATRIX4_IDENTITY,
            zoom_matrix: MATRIX4_IDENTITY,
            view_matrix: MATRIX4_IDENTITY,
        }
    }
}

/// Cached GL uniform locations (`renderer->uloc`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RendererUniformLocations {
    pub projection_matrix: i32,
    pub view_matrix: i32,
    pub zoom_matrix: i32,
    pub orientation_matrix: i32,
}

impl Default for RendererUniformLocations {
    fn default() -> Self {
        Self {
            projection_matrix: -1,
            view_matrix: -1,
            zoom_matrix: -1,
            orientation_matrix: -1,
        }
    }
}

/// Cached GL vertex attribute locations (`renderer->aloc`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RendererAttribLocations {
    pub pic_coords_in: i32,
    pub vertex_position: i32,
}

impl Default for RendererAttribLocations {
    fn default() -> Self {
        Self {
            pic_coords_in: -1,
            vertex_position: -1,
        }
    }
}

/// Configuration options read during `VlcGlRenderer::open`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RendererConfig {
    /// VLC verbosity level (`verbose >= 4` enables shader dump logs).
    pub verbose: i32,
    /// Optional explicit `"projection-mode"` override (`None` / `-1` uses `sampler->fmt_in`).
    pub projection_mode: Option<VideoProjectionMode>,
    /// `"video-stereo-mode"` setting.
    pub stereo_mode: VlcStereoscopicMode,
}

/// Pure-Rust OpenGL picture renderer (`struct vlc_gl_renderer`).
#[derive(Debug, Clone)]
pub struct VlcGlRenderer {
    pub dump_shaders: bool,
    pub shader_dump_log: Vec<String>,
    pub program_id: u32,

    pub var: RendererMatrices,
    pub uloc: RendererUniformLocations,
    pub aloc: RendererAttribLocations,

    pub nb_indices: u32,
    pub vertex_buffer_object: u32,
    pub index_buffer_object: u32,
    pub texture_buffer_object: u32,
    pub vertex_array_object: u32,

    pub valid_coords: bool,

    pub vp: VlcViewpoint,
    pub f_teta: f32,
    pub f_phi: f32,
    pub f_roll: f32,
    pub f_fovx: f32,
    pub f_fovy: f32,
    pub f_z: f32,
    pub f_sar: f32,

    pub target_width: u32,
    pub target_height: u32,

    pub projection_mode: VideoProjectionMode,
    pub multiview_mode: VideoMultiviewMode,
    pub flat_output: bool,
}

/// Computes the 4x4 column-major zoom translation matrix (`getZoomMatrix`).
pub fn get_zoom_matrix(zoom: f32) -> [f32; 16] {
    [
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        0.0, 0.0, zoom, 1.0,
    ]
}

/// Computes a perspective projection matrix (`getProjectionMatrix`, `gluPerspective` layout).
pub fn get_projection_matrix(sar: f32, fovy: f32) -> [f32; 16] {
    let z_far = 1000.0f32;
    let z_near = 0.01f32;
    let f = 1.0f32 / (fovy / 2.0f32).tan();

    [
        f / sar, 0.0, 0.0, 0.0,
        0.0, f, 0.0, 0.0,
        0.0, 0.0, (z_near + z_far) / (z_near - z_far), -1.0,
        0.0, 0.0, (2.0 * z_near * z_far) / (z_near - z_far), 0.0,
    ]
}

/// Generates a unit sphere mesh (`BuildSphere`) for equirectangular 360 playback.
pub fn build_sphere() -> VlcResult<MeshGeometry> {
    let nb_lat = SPHERE_LAT_BANDS;
    let nb_lon = SPHERE_LON_BANDS;

    let nb_vertices = (nb_lat + 1) * (nb_lon + 1);
    let nb_indices = nb_lat * nb_lon * 3 * 2;

    let mut vertices = vec![0.0f32; nb_vertices * 3];
    let mut tex_coords = vec![0.0f32; nb_vertices * 2];
    let mut indices = vec![0u16; nb_indices];

    for lat in 0..=nb_lat {
        let theta = (lat as f32) * PI / (nb_lat as f32);
        let (sin_theta, cos_theta) = theta.sin_cos();

        for lon in 0..=nb_lon {
            let phi = 2.0 * PI * (lon as f32) / (nb_lon as f32);
            let (sin_phi, cos_phi) = phi.sin_cos();

            let x = -sin_phi * sin_theta;
            let y = cos_theta;
            let z = cos_phi * sin_theta;

            let off1 = (lat * (nb_lon + 1) + lon) * 3;
            vertices[off1] = SPHERE_RADIUS * x;
            vertices[off1 + 1] = SPHERE_RADIUS * y;
            vertices[off1 + 2] = SPHERE_RADIUS * z;

            let off2 = (lat * (nb_lon + 1) + lon) * 2;
            let u = (lon as f32) / (nb_lon as f32);
            let v = 1.0 - (lat as f32) / (nb_lat as f32);
            tex_coords[off2] = u;
            tex_coords[off2 + 1] = v;
        }
    }

    for lat in 0..nb_lat {
        for lon in 0..nb_lon {
            let first = (lat * (nb_lon + 1)) + lon;
            let second = first + nb_lon + 1;
            let off = (lat * nb_lon + lon) * 3 * 2;

            indices[off] = first as u16;
            indices[off + 1] = second as u16;
            indices[off + 2] = (first + 1) as u16;

            indices[off + 3] = second as u16;
            indices[off + 4] = (second + 1) as u16;
            indices[off + 5] = (first + 1) as u16;
        }
    }

    Ok(MeshGeometry {
        vertices,
        tex_coords,
        indices,
        nb_vertices,
        nb_indices,
    })
}

/// Generates a 6-face cubemap mesh (`BuildCube`) with normalized face padding `pad_w` / `pad_h`.
pub fn build_cube(pad_w: f32, pad_h: f32) -> VlcResult<MeshGeometry> {
    let nb_vertices = 4 * 6;
    let nb_indices = 6 * 6;

    let vertices = vec![
        // FRONT (z = -1)
        -1.0,  1.0, -1.0,   -1.0, -1.0, -1.0,    1.0,  1.0, -1.0,    1.0, -1.0, -1.0,
        // BACK (z = +1)
        -1.0,  1.0,  1.0,   -1.0, -1.0,  1.0,    1.0,  1.0,  1.0,    1.0, -1.0,  1.0,
        // LEFT (x = -1)
        -1.0,  1.0, -1.0,   -1.0, -1.0, -1.0,   -1.0,  1.0,  1.0,   -1.0, -1.0,  1.0,
        // RIGHT (x = +1)
         1.0,  1.0, -1.0,    1.0, -1.0, -1.0,    1.0,  1.0,  1.0,    1.0, -1.0,  1.0,
        // BOTTOM (y = -1)
        -1.0, -1.0,  1.0,   -1.0, -1.0, -1.0,    1.0, -1.0,  1.0,    1.0, -1.0, -1.0,
        // TOP (y = +1)
        -1.0,  1.0,  1.0,   -1.0,  1.0, -1.0,    1.0,  1.0,  1.0,    1.0,  1.0, -1.0,
    ];

    let col = [0.0f32, 1.0 / 3.0, 2.0 / 3.0, 1.0];
    let row = [0.0f32, 0.5, 1.0];

    let tex_coords = vec![
        col[1] + pad_w, row[1] - pad_h, // front
        col[1] + pad_w, row[0] + pad_h,
        col[2] - pad_w, row[1] - pad_h,
        col[2] - pad_w, row[0] + pad_h,

        col[3] - pad_w, row[1] - pad_h, // back
        col[3] - pad_w, row[0] + pad_h,
        col[2] + pad_w, row[1] - pad_h,
        col[2] + pad_w, row[0] + pad_h,

        col[2] - pad_w, row[2] - pad_h, // left
        col[2] - pad_w, row[1] + pad_h,
        col[1] + pad_w, row[2] - pad_h,
        col[1] + pad_w, row[1] + pad_h,

        col[0] + pad_w, row[2] - pad_h, // right
        col[0] + pad_w, row[1] + pad_h,
        col[1] - pad_w, row[2] - pad_h,
        col[1] - pad_w, row[1] + pad_h,

        col[0] + pad_w, row[0] + pad_h, // bottom
        col[0] + pad_w, row[1] - pad_h,
        col[1] - pad_w, row[0] + pad_h,
        col[1] - pad_w, row[1] - pad_h,

        col[2] + pad_w, row[2] - pad_h, // top
        col[2] + pad_w, row[1] + pad_h,
        col[3] - pad_w, row[2] - pad_h,
        col[3] - pad_w, row[1] + pad_h,
    ];

    let indices = vec![
         0,  1,  2,   2,  1,  3, // front
         6,  7,  4,   4,  7,  5, // back
        10, 11,  8,   8, 11,  9, // left
        12, 13, 14,  14, 13, 15, // right
        18, 19, 16,  16, 19, 17, // bottom
        20, 21, 22,  22, 21, 23, // top
    ];

    Ok(MeshGeometry {
        vertices,
        tex_coords,
        indices,
        nb_vertices,
        nb_indices,
    })
}

/// Generates a fullscreen quad (`BuildRectangle`) with optional horizontal mirroring.
pub fn build_rectangle(orientation: VideoOrientation) -> VlcResult<MeshGeometry> {
    let vertices = vec![
        -1.0,  1.0, -1.0,
        -1.0, -1.0, -1.0,
         1.0,  1.0, -1.0,
         1.0, -1.0, -1.0,
    ];

    let tex_coords = if orientation.is_mirror() {
        vec![
            1.0, 1.0,
            1.0, 0.0,
            0.0, 1.0,
            0.0, 0.0,
        ]
    } else {
        vec![
            0.0, 1.0,
            0.0, 0.0,
            1.0, 1.0,
            1.0, 0.0,
        ]
    };

    let indices = vec![0, 1, 2, 2, 1, 3];

    Ok(MeshGeometry {
        vertices,
        tex_coords,
        indices,
        nb_vertices: 4,
        nb_indices: 6,
    })
}

impl VlcGlRenderer {
    /// Opens and initializes a `VlcGlRenderer` (`vlc_gl_renderer_Open`).
    pub fn open(
        config: &RendererConfig,
        vt: &mut dyn GlVtable,
        sampler: &mut dyn VlcGlSampler,
    ) -> VlcResult<Self> {
        let fmt_in = sampler.fmt_in().clone();

        let projection_mode = match config.projection_mode {
            Some(VideoProjectionMode::Rectangular) => VideoProjectionMode::Rectangular,
            _ => fmt_in.projection_mode,
        };

        let multiview_mode = match config.stereo_mode {
            VlcStereoscopicMode::LeftOnly
            | VlcStereoscopicMode::RightOnly
            | VlcStereoscopicMode::Auto => fmt_in.multiview_mode,
            VlcStereoscopicMode::SideBySide | VlcStereoscopicMode::Stereo => {
                VideoMultiviewMode::Mode2D
            }
        };

        let mut renderer = Self {
            dump_shaders: config.verbose >= 4,
            shader_dump_log: Vec::new(),
            program_id: 0,
            var: RendererMatrices::default(),
            uloc: RendererUniformLocations::default(),
            aloc: RendererAttribLocations::default(),
            nb_indices: 0,
            vertex_buffer_object: 0,
            index_buffer_object: 0,
            texture_buffer_object: 0,
            vertex_array_object: 0,
            valid_coords: false,
            vp: VlcViewpoint::default(),
            f_teta: 0.0,
            f_phi: 0.0,
            f_roll: 0.0,
            f_fovx: 0.0,
            f_fovy: 0.0,
            f_z: 0.0,
            f_sar: 1.0,
            target_width: 0,
            target_height: 0,
            projection_mode,
            multiview_mode,
            flat_output: true,
        };

        renderer.opengl_link_program(vt, sampler)?;
        renderer.get_viewpoint_matrices(renderer.projection_mode, fmt_in.multiview_mode);

        renderer.vertex_array_object = vt.gen_vertex_array();
        renderer.vertex_buffer_object = vt.gen_buffer();
        renderer.index_buffer_object = vt.gen_buffer();
        renderer.texture_buffer_object = vt.gen_buffer();
        renderer.valid_coords = false;

        Ok(renderer)
    }

    /// Updates projection, zoom, and view matrices for the active projection mode (`getViewpointMatrixes`).
    pub fn get_viewpoint_matrices(
        &mut self,
        projection_mode: VideoProjectionMode,
        sampler_multiview_mode: VideoMultiviewMode,
    ) {
        if matches!(
            projection_mode,
            VideoProjectionMode::Equirectangular | VideoProjectionMode::CubemapLayoutStandard
        ) && self.multiview_mode == sampler_multiview_mode
        {
            self.var.projection_matrix = get_projection_matrix(self.f_sar, self.f_fovy);
            self.var.zoom_matrix = get_zoom_matrix(self.f_z);
            self.var.view_matrix = self.vp.to_4x4();
        } else {
            self.var.projection_matrix = MATRIX4_IDENTITY;
            self.var.zoom_matrix = MATRIX4_IDENTITY;
            self.var.view_matrix = MATRIX4_IDENTITY;
        }
    }

    /// Links the vertex and fragment shaders and resolves all required locations (`opengl_link_program`).
    pub fn opengl_link_program(
        &mut self,
        vt: &mut dyn GlVtable,
        sampler: &mut dyn VlcGlSampler,
    ) -> VlcResult<()> {
        let shader = sampler.shader().clone();
        let extensions = shader.extensions.as_deref().unwrap_or("");

        let vertex_shader = [shader.version.as_str(), VERTEX_SHADER_BODY];
        let fragment_shader = [
            shader.version.as_str(),
            extensions,
            shader.precision.as_str(),
            shader.body.as_str(),
            FRAGMENT_SHADER_BODY,
        ];

        if self.dump_shaders {
            let fmt = sampler.fmt_in();
            self.shader_dump_log.push(format!(
                "\n=== Vertex shader for fourcc: {} ===",
                fmt.chroma
            ));
            for (i, part) in vertex_shader.iter().enumerate() {
                self.shader_dump_log.push(format!("[{i}] {part}"));
            }
            self.shader_dump_log.push(format!(
                "\n=== Fragment shader for fourcc: {}, colorspace: {} ===",
                fmt.chroma, fmt.space
            ));
            for (i, part) in fragment_shader.iter().enumerate() {
                self.shader_dump_log.push(format!("[{i}] {part}"));
            }
        }

        let program_id = vt.build_program(&vertex_shader, &fragment_shader)?;
        if program_id == 0 {
            return Err(VlcError::Generic("vlc_gl_BuildProgram returned 0".into()));
        }

        let get_uniform = |name: &str| -> VlcResult<i32> {
            let loc = vt.get_uniform_location(program_id, name);
            if loc == -1 {
                Err(VlcError::Generic(format!(
                    "Unable to GetUniformLocation({name})"
                )))
            } else {
                Ok(loc)
            }
        };
        let get_attrib = |name: &str| -> VlcResult<i32> {
            let loc = vt.get_attrib_location(program_id, name);
            if loc == -1 {
                Err(VlcError::Generic(format!(
                    "Unable to GetAttribLocation({name})"
                )))
            } else {
                Ok(loc)
            }
        };

        let locs = (|| -> VlcResult<(RendererUniformLocations, RendererAttribLocations)> {
            let uloc = RendererUniformLocations {
                projection_matrix: get_uniform("ProjectionMatrix")?,
                view_matrix: get_uniform("ViewMatrix")?,
                zoom_matrix: get_uniform("ZoomMatrix")?,
                orientation_matrix: get_uniform("OrientationMatrix")?,
            };
            let aloc = RendererAttribLocations {
                pic_coords_in: get_attrib("PicCoordsIn")?,
                vertex_position: get_attrib("VertexPosition")?,
            };
            Ok((uloc, aloc))
        })();

        match locs {
            Ok((uloc, aloc)) => {
                self.uloc = uloc;
                self.aloc = aloc;
                sampler.fetch_locations(program_id);
                self.program_id = program_id;
                Ok(())
            }
            Err(err) => {
                vt.delete_program(program_id);
                self.program_id = 0;
                Err(err)
            }
        }
    }

    /// Recomputes `f_z` so zooming out never exposes black borders outside the unit sphere (`UpdateZ`).
    pub fn update_z(&mut self) {
        let thresh_rad = VIEWPOINT_Z_THRESH_DEGREES * PI / 180.0;
        if self.f_fovx <= thresh_rad {
            self.f_z = 0.0;
            return;
        }

        let tan_fovx_2 = (self.f_fovx / 2.0).tan();
        let tan_fovy_2 = (self.f_fovy / 2.0).tan();
        let diag_tan = (tan_fovx_2 * tan_fovx_2 + tan_fovy_2 * tan_fovy_2).sqrt();
        let sin_angle = diag_tan.atan().sin();
        let z_min = if sin_angle > 0.0 {
            -SPHERE_RADIUS / sin_angle
        } else {
            -SPHERE_RADIUS
        };

        let f = z_min / ((FIELD_OF_VIEW_DEGREES_MAX - VIEWPOINT_Z_THRESH_DEGREES) * PI / 180.0);
        self.f_z = f * self.f_fovx - f * thresh_rad;
        if self.f_z < z_min {
            self.f_z = z_min;
        }
    }

    /// Recomputes vertical FOV from horizontal FOV and sample aspect ratio (`UpdateFOVy`).
    pub fn update_fovy(&mut self) {
        if self.f_sar > 0.0 {
            self.f_fovy = 2.0 * ((self.f_fovx / 2.0).tan() / self.f_sar).atan();
        }
    }

    /// Updates the active viewpoint and recalculates projection matrices (`vlc_gl_renderer_SetViewpoint`).
    pub fn set_viewpoint(
        &mut self,
        vp: &VlcViewpoint,
        sampler_multiview_mode: VideoMultiviewMode,
    ) -> VlcResult<()> {
        if vp.fov > FIELD_OF_VIEW_DEGREES_MAX || vp.fov < FIELD_OF_VIEW_DEGREES_MIN {
            return Err(VlcError::InvalidArg(format!(
                "viewpoint fov {} out of [{}, {}]",
                vp.fov, FIELD_OF_VIEW_DEGREES_MIN, FIELD_OF_VIEW_DEGREES_MAX
            )));
        }

        let f_fovx = vp.fov * PI / 180.0;
        self.vp = *vp;

        if (f_fovx - self.f_fovx).abs() >= 0.001 {
            self.f_fovx = f_fovx;
            self.update_fovy();
            self.update_z();
        }

        self.get_viewpoint_matrices(self.projection_mode, sampler_multiview_mode);
        Ok(())
    }

    /// Updates output dimensions and aspect ratio (`vlc_gl_renderer_SetOutputSize`).
    pub fn set_output_size(
        &mut self,
        width: u32,
        height: u32,
        sampler_multiview_mode: VideoMultiviewMode,
    ) {
        let f_sar = if height > 0 {
            (width as f32) / (height as f32)
        } else {
            1.0
        };

        self.target_width = width;
        self.target_height = height;
        self.f_sar = f_sar;
        self.update_fovy();
        self.update_z();

        self.get_viewpoint_matrices(self.projection_mode, sampler_multiview_mode);
    }

    /// Handles output resize negotiation (`RequestOutputSize`).
    pub fn request_output_size(
        &mut self,
        req: VlcGlTexSize,
        optimal_in: &mut VlcGlTexSize,
        sampler_multiview_mode: VideoMultiviewMode,
    ) -> VlcResult<()> {
        self.set_output_size(req.width, req.height, sampler_multiview_mode);

        if self.projection_mode != VideoProjectionMode::Rectangular
            && self.multiview_mode == sampler_multiview_mode
        {
            return Ok(());
        }

        optimal_in.width = self.target_width;
        optimal_in.height = self.target_height;
        Ok(())
    }

    /// Builds and uploads vertex, texture-coordinate, and index buffers (`SetupCoords`).
    pub fn setup_coords(
        &mut self,
        vt: &mut dyn GlVtable,
        sampler: &dyn VlcGlSampler,
        pic: &VlcGlPicture,
        orientation: VideoOrientation,
    ) -> VlcResult<()> {
        let fmt = sampler.fmt_in();
        let projection_mode = if self.multiview_mode != fmt.multiview_mode {
            VideoProjectionMode::Rectangular
        } else {
            self.projection_mode
        };

        let mut mesh = match projection_mode {
            VideoProjectionMode::Rectangular => build_rectangle(orientation)?,
            VideoProjectionMode::Equirectangular => build_sphere()?,
            VideoProjectionMode::CubemapLayoutStandard => {
                if fmt.width == 0 || fmt.height == 0 {
                    return Err(VlcError::InvalidArg(
                        "cubemap video format must have non-zero width and height".into(),
                    ));
                }
                build_cube(
                    (fmt.cubemap_padding as f32) / (fmt.width as f32),
                    (fmt.cubemap_padding as f32) / (fmt.height as f32),
                )?
            }
        };

        pic.to_tex_coords_in_place(&mut mesh.tex_coords);

        vt.bind_buffer(GL_ARRAY_BUFFER, self.texture_buffer_object);
        vt.buffer_data_f32(GL_ARRAY_BUFFER, &mesh.tex_coords, GL_STATIC_DRAW);

        vt.bind_buffer(GL_ARRAY_BUFFER, self.vertex_buffer_object);
        vt.buffer_data_f32(GL_ARRAY_BUFFER, &mesh.vertices, GL_STATIC_DRAW);

        vt.bind_buffer(GL_ELEMENT_ARRAY_BUFFER, self.index_buffer_object);
        vt.buffer_data_u16(GL_ELEMENT_ARRAY_BUFFER, &mesh.indices, GL_STATIC_DRAW);

        self.nb_indices = mesh.nb_indices as u32;
        Ok(())
    }

    /// Draws the picture using the linked OpenGL shader program (`Draw`).
    pub fn draw(
        &mut self,
        vt: &mut dyn GlVtable,
        sampler: &mut dyn VlcGlSampler,
        pic: &VlcGlPicture,
        meta: &VlcGlInputMeta,
    ) -> VlcResult<()> {
        vt.clear_color(0.0, 0.0, 0.0, 1.0);
        vt.clear(GL_COLOR_BUFFER_BIT);

        vt.use_program(self.program_id);

        sampler.update(pic)?;
        sampler.load();

        if pic.mtx_has_changed {
            self.valid_coords = false;
        }

        if !self.valid_coords {
            self.setup_coords(vt, sampler, pic, meta.orientation)?;
            self.valid_coords = true;
        }

        let orientation_matrix = if meta.orientation != VideoOrientation::NORMAL {
            VlcViewpoint::from_orientation(meta.orientation).to_4x4()
        } else {
            MATRIX4_IDENTITY
        };

        if self.aloc.pic_coords_in < 0 || self.aloc.vertex_position < 0 {
            return Err(VlcError::Generic("attribute locations not initialized".into()));
        }

        vt.bind_buffer(GL_ARRAY_BUFFER, self.texture_buffer_object);
        vt.bind_vertex_array(self.vertex_array_object);
        vt.enable_vertex_attrib_array(self.aloc.pic_coords_in as u32);
        vt.vertex_attrib_pointer(self.aloc.pic_coords_in as u32, 2, GL_FLOAT, false, 0, 0);

        vt.bind_buffer(GL_ARRAY_BUFFER, self.vertex_buffer_object);
        vt.bind_buffer(GL_ELEMENT_ARRAY_BUFFER, self.index_buffer_object);
        vt.enable_vertex_attrib_array(self.aloc.vertex_position as u32);
        vt.vertex_attrib_pointer(self.aloc.vertex_position as u32, 3, GL_FLOAT, false, 0, 0);

        vt.uniform_matrix4fv(
            self.uloc.projection_matrix,
            1,
            false,
            &self.var.projection_matrix,
        );
        vt.uniform_matrix4fv(self.uloc.view_matrix, 1, false, &self.var.view_matrix);
        vt.uniform_matrix4fv(self.uloc.zoom_matrix, 1, false, &self.var.zoom_matrix);
        vt.uniform_matrix4fv(
            self.uloc.orientation_matrix,
            1,
            false,
            &orientation_matrix,
        );

        vt.draw_elements(GL_TRIANGLES, self.nb_indices as i32, GL_UNSIGNED_SHORT, 0);
        Ok(())
    }

    /// Releases OpenGL buffer, vertex-array, and shader program resources (`Close`).
    pub fn close(&mut self, vt: &mut dyn GlVtable) {
        if self.vertex_buffer_object != 0 {
            vt.delete_buffer(self.vertex_buffer_object);
            self.vertex_buffer_object = 0;
        }
        if self.index_buffer_object != 0 {
            vt.delete_buffer(self.index_buffer_object);
            self.index_buffer_object = 0;
        }
        if self.texture_buffer_object != 0 {
            vt.delete_buffer(self.texture_buffer_object);
            self.texture_buffer_object = 0;
        }
        if self.vertex_array_object != 0 {
            vt.delete_vertex_array(self.vertex_array_object);
            self.vertex_array_object = 0;
        }
        if self.program_id != 0 {
            vt.delete_program(self.program_id);
            self.program_id = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockSampler {
        fmt: RendererVideoFormat,
        shader: GlSamplerShader,
        fetched_program: Option<u32>,
        updates: usize,
        loads: usize,
    }

    impl MockSampler {
        fn new(projection_mode: VideoProjectionMode) -> Self {
            Self {
                fmt: RendererVideoFormat {
                    chroma: VlcFourcc::from_bytes(*b"RGBA"),
                    width: 1920,
                    height: 1080,
                    space: 0,
                    projection_mode,
                    multiview_mode: VideoMultiviewMode::Mode2D,
                    cubemap_padding: 0,
                },
                shader: GlSamplerShader {
                    version: "#version 100\n".into(),
                    precision: "precision mediump float;\n".into(),
                    extensions: None,
                    body: "vec4 vlc_texture(vec2 c) { return vec4(c, 0.0, 1.0); }\n".into(),
                },
                fetched_program: None,
                updates: 0,
                loads: 0,
            }
        }
    }

    impl VlcGlSampler for MockSampler {
        fn fmt_in(&self) -> &RendererVideoFormat {
            &self.fmt
        }

        fn shader(&self) -> &GlSamplerShader {
            &self.shader
        }

        fn fetch_locations(&mut self, program_id: u32) {
            self.fetched_program = Some(program_id);
        }

        fn load(&mut self) {
            self.loads += 1;
        }

        fn update(&mut self, _pic: &VlcGlPicture) -> VlcResult<()> {
            self.updates += 1;
            Ok(())
        }
    }

    struct MockGl {
        next_id: u32,
        deleted_programs: Vec<u32>,
        deleted_buffers: Vec<u32>,
        deleted_vaos: Vec<u32>,
        uploaded_f32_bytes: usize,
        uploaded_u16_len: usize,
        draw_calls: usize,
        last_orientation_mtx: [f32; 16],
    }

    impl MockGl {
        fn new() -> Self {
            Self {
                next_id: 1,
                deleted_programs: Vec::new(),
                deleted_buffers: Vec::new(),
                deleted_vaos: Vec::new(),
                uploaded_f32_bytes: 0,
                uploaded_u16_len: 0,
                draw_calls: 0,
                last_orientation_mtx: [0.0; 16],
            }
        }

        fn alloc_id(&mut self) -> u32 {
            let id = self.next_id;
            self.next_id += 1;
            id
        }
    }

    impl GlVtable for MockGl {
        fn build_program(&mut self, _v: &[&str], _f: &[&str]) -> VlcResult<u32> {
            Ok(self.alloc_id())
        }

        fn delete_program(&mut self, program: u32) {
            self.deleted_programs.push(program);
        }

        fn get_uniform_location(&self, _program: u32, name: &str) -> i32 {
            match name {
                "ProjectionMatrix" => 10,
                "ViewMatrix" => 11,
                "ZoomMatrix" => 12,
                "OrientationMatrix" => 13,
                _ => -1,
            }
        }

        fn get_attrib_location(&self, _program: u32, name: &str) -> i32 {
            match name {
                "PicCoordsIn" => 0,
                "VertexPosition" => 1,
                _ => -1,
            }
        }

        fn gen_vertex_array(&mut self) -> u32 {
            self.alloc_id()
        }

        fn delete_vertex_array(&mut self, vao: u32) {
            self.deleted_vaos.push(vao);
        }

        fn bind_vertex_array(&mut self, _vao: u32) {}

        fn gen_buffer(&mut self) -> u32 {
            self.alloc_id()
        }

        fn delete_buffer(&mut self, buf: u32) {
            self.deleted_buffers.push(buf);
        }

        fn bind_buffer(&mut self, _target: u32, _buf: u32) {}

        fn buffer_data_f32(&mut self, _target: u32, data: &[f32], _usage: u32) {
            self.uploaded_f32_bytes += data.len() * 4;
        }

        fn buffer_data_u16(&mut self, _target: u32, data: &[u16], _usage: u32) {
            self.uploaded_u16_len = data.len();
        }

        fn clear_color(&mut self, _r: f32, _g: f32, _b: f32, _a: f32) {}
        fn clear(&mut self, _mask: u32) {}
        fn use_program(&mut self, _program: u32) {}
        fn enable_vertex_attrib_array(&mut self, _index: u32) {}
        fn vertex_attrib_pointer(&mut self, _i: u32, _s: i32, _t: u32, _n: bool, _st: i32, _o: usize) {}

        fn uniform_matrix4fv(&mut self, location: i32, _c: i32, _t: bool, value: &[f32; 16]) {
            if location == 13 {
                self.last_orientation_mtx = *value;
            }
        }

        fn draw_elements(&mut self, _mode: u32, _count: i32, _type_: u32, _offset: usize) {
            self.draw_calls += 1;
        }
    }

    #[test]
    fn viewpoint_fov_bounds_and_zoom_math() {
        let mut gl = MockGl::new();
        let mut sampler = MockSampler::new(VideoProjectionMode::Equirectangular);
        let mut renderer =
            VlcGlRenderer::open(&RendererConfig::default(), &mut gl, &mut sampler)
                .expect("renderer open");

        renderer.set_output_size(1920, 1080, VideoMultiviewMode::Mode2D);
        assert!((renderer.f_sar - (1920.0 / 1080.0)).abs() < 1e-5);

        let too_low = VlcViewpoint {
            fov: FIELD_OF_VIEW_DEGREES_MIN - 1.0,
            ..VlcViewpoint::default()
        };
        assert!(renderer
            .set_viewpoint(&too_low, VideoMultiviewMode::Mode2D)
            .is_err());

        let wide = VlcViewpoint {
            yaw: 15.0,
            pitch: -10.0,
            roll: 0.0,
            fov: 120.0,
        };
        renderer
            .set_viewpoint(&wide, VideoMultiviewMode::Mode2D)
            .expect("valid wide fov");
        assert!(renderer.f_z < 0.0);
        assert_eq!(renderer.var.zoom_matrix[14], renderer.f_z);
        assert_ne!(renderer.var.projection_matrix, MATRIX4_IDENTITY);

        renderer.close(&mut gl);
        assert_eq!(gl.deleted_buffers.len(), 3);
        assert_eq!(gl.deleted_vaos.len(), 1);
        assert_eq!(gl.deleted_programs.len(), 1);
    }

    #[test]
    fn geometry_builders_match_expected_counts_and_mirroring() {
        let rect = build_rectangle(VideoOrientation::NORMAL).unwrap();
        assert_eq!(rect.nb_vertices, 4);
        assert_eq!(rect.nb_indices, 6);
        assert_eq!(rect.tex_coords[0], 0.0);

        let rect_mirrored = build_rectangle(VideoOrientation::HFLIPPED).unwrap();
        assert_eq!(rect_mirrored.tex_coords[0], 1.0);

        let sphere = build_sphere().unwrap();
        assert_eq!(sphere.nb_vertices, 129 * 129);
        assert_eq!(sphere.nb_indices, 128 * 128 * 6);
        assert!((sphere.vertices[1] - 1.0).abs() < 1e-6);

        let cube = build_cube(0.01, 0.02).unwrap();
        assert_eq!(cube.nb_vertices, 24);
        assert_eq!(cube.nb_indices, 36);
    }

    #[test]
    fn open_draw_and_request_output_size_workflow() {
        let mut gl = MockGl::new();
        let mut sampler = MockSampler::new(VideoProjectionMode::Rectangular);
        let cfg = RendererConfig {
            verbose: 4,
            projection_mode: None,
            stereo_mode: VlcStereoscopicMode::Auto,
        };
        let mut renderer = VlcGlRenderer::open(&cfg, &mut gl, &mut sampler).unwrap();
        assert!(renderer.flat_output);
        assert!(!renderer.shader_dump_log.is_empty());
        assert_eq!(sampler.fetched_program, Some(renderer.program_id));

        let mut optimal_in = VlcGlTexSize::default();
        renderer
            .request_output_size(
                VlcGlTexSize {
                    width: 1280,
                    height: 720,
                },
                &mut optimal_in,
                VideoMultiviewMode::Mode2D,
            )
            .unwrap();
        assert_eq!(
            optimal_in,
            VlcGlTexSize {
                width: 1280,
                height: 720
            }
        );

        let pic = VlcGlPicture::default();
        let meta = VlcGlInputMeta {
            orientation: VideoOrientation::ROTATED_90,
            ..VlcGlInputMeta::default()
        };
        renderer.draw(&mut gl, &mut sampler, &pic, &meta).unwrap();
        assert!(renderer.valid_coords);
        assert_eq!(gl.draw_calls, 1);
        assert_eq!(gl.uploaded_u16_len, 6);
        assert_eq!(sampler.updates, 1);
        assert_eq!(sampler.loads, 1);
        assert!((gl.last_orientation_mtx[1] - 1.0).abs() < 1e-6);
        assert!((gl.last_orientation_mtx[4] - (-1.0)).abs() < 1e-6);
    }
}
