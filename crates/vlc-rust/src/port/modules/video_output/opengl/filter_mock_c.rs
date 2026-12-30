//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/filter_mock.c`.
//!
//! Copyright (C) 2020 VLC authors and VideoLAN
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
//!
//! ---
//!
//! Mock OpenGL filter supporting three operating modes:
//! - **Blend** (default): draws a rotating semi-transparent RGB triangle.
//! - **Mask** (`mock-mask`): masks the input video picture inside a rotating triangle.
//! - **Plane** (`mock-plane`): filters each video plane separately with a per-plane UV offset.

use std::collections::HashMap;
use std::mem::size_of;

use crate::prelude::*;

/// Configuration option prefix (`MOCK_CFG_PREFIX`).
pub const MOCK_CFG_PREFIX: &str = "mock-";

/// Supported filter chain option names (`filter_options`).
pub const FILTER_OPTIONS: [&str; 5] = ["angle", "mask", "msaa", "plane", "speed"];

/// Default option values matching `vlc_module_begin()` declarations.
pub const DEFAULT_ANGLE_DEG: f32 = 0.0;
pub const DEFAULT_SPEED_RPM: f32 = 0.0;
pub const DEFAULT_MASK: bool = false;
pub const DEFAULT_PLANE: bool = false;
pub const DEFAULT_MSAA: i32 = 4;

/// Per-plane texture coordinate offset factor (`0.02 * meta->plane` in `DrawPlane`).
pub const PLANE_OFFSET_STEP: f32 = 0.02;

/// Full rotation cycle constant (`2 * 3.141592f / 60` radians per second at `speed = 1`).
const ROTATION_RAD_PER_SEC_PER_RPM: f32 = 2.0 * 3.141592_f32 / 60.0;

/// VLC module descriptor constants matching `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "mock";
pub const MODULE_DESCRIPTION: &str = "mock OpenGL filter";
pub const MODULE_SUBCATEGORY: &str = "video_vfilter";
pub const MODULE_CAPABILITY: &str = "opengl filter";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUT: &str = "mock";

/// OpenGL constants used by `filter_mock.c`.
pub const GL_FALSE: bool = false;
pub const GL_TRIANGLES: u32 = 0x0004;
pub const GL_TRIANGLE_STRIP: u32 = 0x0005;
pub const GL_SRC_ALPHA: u32 = 0x0302;
pub const GL_ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
pub const GL_BLEND: u32 = 0x0BE2;
pub const GL_FLOAT: u32 = 0x1406;
pub const GL_COLOR_BUFFER_BIT: u32 = 0x4000;
pub const GL_ARRAY_BUFFER: u32 = 0x8892;
pub const GL_STATIC_DRAW: u32 = 0x88E4;

/// GLSL vertex shader body for blend mode (`InitBlend`).
pub const BLEND_VERTEX_SHADER_BODY: &str = "\
attribute vec2 vertex_pos;\n\
attribute vec3 vertex_color;\n\
uniform mat4 rotation_matrix;\n\
varying vec3 color;\n\
void main() {\n\
  gl_Position = rotation_matrix * vec4(vertex_pos, 0.0, 1.0);\n\
  color = vertex_color;\n\
}\n";

/// GLSL fragment shader body for blend mode (`InitBlend`).
pub const BLEND_FRAGMENT_SHADER_BODY: &str = "\
varying vec3 color;\n\
void main() {\n\
  gl_FragColor = vec4(color, 0.5);\n\
}\n";

/// Interleaved `[x, y, R, G, B]` triangle vertex data for blend mode (`InitBlend`).
pub const BLEND_VERTEX_DATA: [f32; 15] = [
    0.0, 1.0, 1.0, 0.0, 0.0, // top: red
    -1.0, -1.0, 0.0, 1.0, 0.0, // bottom-left: green
    1.0, -1.0, 0.0, 0.0, 1.0, // bottom-right: blue
];

/// GLSL vertex shader body for mask mode (`InitMask`).
pub const MASK_VERTEX_SHADER_BODY: &str = "\
attribute vec2 vertex_pos;\n\
uniform mat4 rotation_matrix;\n\
uniform mat3 pix_to_tex;\n\
varying vec2 tex_coords;\n\
void main() {\n\
  vec4 pos = rotation_matrix * vec4(vertex_pos, 0.0, 1.0);\n\
  vec2 pic_coords = (pos.xy + vec2(1.0)) / 2.0;\n\
  tex_coords = (pix_to_tex * vec3(pic_coords, 1.0)).xy;\n\
  gl_Position = pos\n;\n\
}\n";

/// GLSL fragment shader body for mask mode (`InitMask`).
pub const MASK_FRAGMENT_SHADER_BODY: &str = "\
varying vec2 tex_coords;\n\
void main() {\n\
  gl_FragColor = vlc_texture(tex_coords);\n\
}\n";

/// `[x, y]` triangle vertex data for mask mode (`InitMask`).
pub const MASK_VERTEX_DATA: [f32; 6] = [
    0.0, 1.0, // top
    -1.0, -1.0, // bottom-left
    1.0, -1.0, // bottom-right
];

/// GLSL vertex shader body for plane mode (`InitPlane`).
pub const PLANE_VERTEX_SHADER_BODY: &str = "\
attribute vec2 vertex_pos;\n\
attribute vec2 tex_coords_in;\n\
varying vec2 tex_coords;\n\
uniform float offset;\n\
void main() {\n\
  gl_Position = vec4(vertex_pos, 0.0, 1.0);\n\
  tex_coords = tex_coords_in + offset;\n\
}\n";

/// GLSL fragment shader body for plane mode (`InitPlane`).
pub const PLANE_FRAGMENT_SHADER_BODY: &str = "\
varying vec2 tex_coords;\n\
void main() {\n\
  gl_FragColor = vlc_texture(fract(tex_coords));\n\
}\n";

/// Base normalized texture coordinates for the fullscreen quad (`DrawPlane`).
pub const PLANE_BASE_TEX_COORDS: [f32; 8] = [
    0.0, 1.0, // top-left
    0.0, 0.0, // bottom-left
    1.0, 1.0, // top-right
    1.0, 0.0, // bottom-right
];

/// Convert a `VlcTick` timestamp into floating-point seconds (`secf_from_vlc_tick`).
#[inline]
pub fn secf_from_vlc_tick(tick: VlcTick) -> f32 {
    (tick as f64 / CLOCK_FREQ as f64) as f32
}

/// Strongly typed OpenGL program handle (`GLuint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct GlProgramId(pub u32);

/// Strongly typed OpenGL buffer handle (`GLuint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct GlBufferId(pub u32);

/// Strongly typed OpenGL attribute or uniform location (`GLint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct GlLocation(pub i32);

impl Default for GlLocation {
    fn default() -> Self {
        Self(-1)
    }
}

impl GlLocation {
    /// Returns `true` if the location is valid (`!= -1`).
    pub const fn is_valid(self) -> bool {
        self.0 != -1
    }
}

/// OpenGL texture dimensions (`struct vlc_gl_tex_size`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcGlTexSize {
    pub width: u32,
    pub height: u32,
}

/// Filter output configuration flags (`filter->config`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlFilterConfig {
    pub blend: bool,
    pub filter_planes: bool,
    pub msaa_level: i32,
}

/// Per-frame metadata passed to `draw` (`struct vlc_gl_input_meta`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcGlInputMeta {
    pub pts: VlcTick,
    pub plane: u32,
}

impl Default for VlcGlInputMeta {
    fn default() -> Self {
        Self {
            pts: VLC_TICK_0,
            plane: 0,
        }
    }
}

/// OpenGL picture descriptor (`struct vlc_gl_picture`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlPicture {
    /// Column-major 2x3 picture-to-texture affine matrix (`mtx[6]`).
    pub mtx: [f32; 6],
    /// Whether `mtx` changed since the previous draw call.
    pub mtx_has_changed: bool,
}

impl Default for VlcGlPicture {
    fn default() -> Self {
        Self {
            mtx: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            mtx_has_changed: true,
        }
    }
}

impl VlcGlPicture {
    /// Expand the 2x3 column-major matrix into a 3x3 column-major matrix (`DrawMask`).
    pub const fn expand_mtx_3x3(&self) -> [f32; 9] {
        [
            self.mtx[0],
            self.mtx[1],
            0.0,
            self.mtx[2],
            self.mtx[3],
            0.0,
            self.mtx[4],
            self.mtx[5],
            1.0,
        ]
    }

    /// Transform 2D normalized picture coordinates into texture coordinates (`vlc_gl_picture_ToTexCoords`).
    ///
    /// Supports in-place transformation when `src` and `dst` carry the same values.
    pub fn to_tex_coords(&self, count: usize, src: &[f32], dst: &mut [f32]) -> VlcResult<()> {
        let needed = count
            .checked_mul(2)
            .ok_or_else(|| VlcError::InvalidArg("coordinate count overflow".into()))?;
        if src.len() < needed || dst.len() < needed {
            return Err(VlcError::InvalidArg(format!(
                "expected at least {needed} floats, got src={} dst={}",
                src.len(),
                dst.len()
            )));
        }

        for i in 0..count {
            let x = src[2 * i];
            let y = src[2 * i + 1];
            dst[2 * i] = self.mtx[0] * x + self.mtx[2] * y + self.mtx[4];
            dst[2 * i + 1] = self.mtx[1] * x + self.mtx[3] * y + self.mtx[5];
        }
        Ok(())
    }

    /// In-place variant of [`Self::to_tex_coords`].
    pub fn to_tex_coords_in_place(&self, count: usize, coords: &mut [f32]) -> VlcResult<()> {
        let needed = count
            .checked_mul(2)
            .ok_or_else(|| VlcError::InvalidArg("coordinate count overflow".into()))?;
        if coords.len() < needed {
            return Err(VlcError::InvalidArg(format!(
                "expected at least {needed} floats, got {}",
                coords.len()
            )));
        }

        for i in 0..count {
            let x = coords[2 * i];
            let y = coords[2 * i + 1];
            coords[2 * i] = self.mtx[0] * x + self.mtx[2] * y + self.mtx[4];
            coords[2 * i + 1] = self.mtx[1] * x + self.mtx[3] * y + self.mtx[5];
        }
        Ok(())
    }
}

/// Shader fragments exposed by a `vlc_gl_sampler` (`sampler->shader`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcGlSamplerShader {
    pub version: String,
    pub extensions: Option<String>,
    pub precision: String,
    pub body: String,
}

impl Default for VlcGlSamplerShader {
    fn default() -> Self {
        Self {
            version: "#version 120\n".to_owned(),
            extensions: None,
            precision: String::new(),
            body: "vec4 vlc_texture(vec2 tex_coords) { return vec4(0.0); }\n".to_owned(),
        }
    }
}

/// Safe Rust abstraction over `struct vlc_gl_sampler` operations used by `filter_mock.c`.
pub trait VlcGlSampler {
    /// Return the shader snippet metadata for this sampler.
    fn shader(&self) -> &VlcGlSamplerShader;

    /// Resolve sampler uniform/attribute locations (`vlc_gl_sampler_FetchLocations`).
    fn fetch_locations(&mut self, program: GlProgramId) -> VlcResult<()>;

    /// Update the sampler with the current frame picture (`vlc_gl_sampler_Update`).
    fn update(&mut self, pic: &VlcGlPicture) -> VlcResult<()>;

    /// Select an individual plane when plane-filtering is enabled (`vlc_gl_sampler_SelectPlane`).
    fn select_plane(&mut self, plane: u32) -> VlcResult<()>;

    /// Bind textures and upload sampler uniforms (`vlc_gl_sampler_Load`).
    fn load(&mut self) -> VlcResult<()>;
}

/// Safe Rust abstraction over `opengl_vtable_t` and `vlc_gl_BuildProgram`.
pub trait GlBackend {
    /// Whether the active OpenGL context is OpenGL ES (`sys->api.is_gles`).
    fn is_gles(&self) -> bool;

    /// Compile and link a shader program from vertex and fragment sources (`vlc_gl_BuildProgram`).
    fn build_program(&mut self, vertex_sources: &[&str], fragment_sources: &[&str]) -> VlcResult<GlProgramId>;

    /// Delete a shader program (`vt->DeleteProgram`).
    fn delete_program(&mut self, program: GlProgramId) -> VlcResult<()>;

    /// Allocate a vertex buffer object (`vt->GenBuffers(1, ...)`).
    fn gen_buffer(&mut self) -> VlcResult<GlBufferId>;

    /// Delete a vertex buffer object (`vt->DeleteBuffers(1, ...)`).
    fn delete_buffer(&mut self, buffer: GlBufferId) -> VlcResult<()>;

    /// Query a vertex attribute location (`vt->GetAttribLocation`).
    fn get_attrib_location(&self, program: GlProgramId, name: &str) -> GlLocation;

    /// Query a uniform location (`vt->GetUniformLocation`).
    fn get_uniform_location(&self, program: GlProgramId, name: &str) -> GlLocation;

    /// Activate a shader program (`vt->UseProgram`).
    fn use_program(&mut self, program: GlProgramId) -> VlcResult<()>;

    /// Bind a buffer to a GL target (`vt->BindBuffer`).
    fn bind_buffer(&mut self, target: u32, buffer: GlBufferId) -> VlcResult<()>;

    /// Upload float slice data to the currently bound buffer (`vt->BufferData`).
    fn buffer_data_f32(&mut self, target: u32, data: &[f32], usage: u32) -> VlcResult<()>;

    /// Enable a vertex attribute array (`vt->EnableVertexAttribArray`).
    fn enable_vertex_attrib_array(&mut self, loc: GlLocation) -> VlcResult<()>;

    /// Describe vertex attribute layout (`vt->VertexAttribPointer`).
    fn vertex_attrib_pointer(
        &mut self,
        loc: GlLocation,
        size: i32,
        ty: u32,
        normalized: bool,
        stride: usize,
        offset: usize,
    ) -> VlcResult<()>;

    /// Set a 4x4 matrix uniform (`vt->UniformMatrix4fv`).
    fn uniform_matrix4fv(&mut self, loc: GlLocation, transpose: bool, value: &[f32; 16]) -> VlcResult<()>;

    /// Set a 3x3 matrix uniform (`vt->UniformMatrix3fv`).
    fn uniform_matrix3fv(&mut self, loc: GlLocation, transpose: bool, value: &[f32; 9]) -> VlcResult<()>;

    /// Set a scalar float uniform (`vt->Uniform1f`).
    fn uniform_1f(&mut self, loc: GlLocation, value: f32) -> VlcResult<()>;

    /// Enable a GL capability (`vt->Enable`).
    fn enable(&mut self, cap: u32) -> VlcResult<()>;

    /// Disable a GL capability (`vt->Disable`).
    fn disable(&mut self, cap: u32) -> VlcResult<()>;

    /// Configure blending factors (`vt->BlendFunc`).
    fn blend_func(&mut self, sfactor: u32, dfactor: u32) -> VlcResult<()>;

    /// Clear buffers (`vt->Clear`).
    fn clear(&mut self, mask: u32) -> VlcResult<()>;

    /// Issue a non-indexed draw call (`vt->DrawArrays`).
    fn draw_arrays(&mut self, mode: u32, first: i32, count: usize) -> VlcResult<()>;

    /// Verify no OpenGL error occurred (`GL_ASSERT_NOERROR`).
    fn assert_no_error(&self) -> VlcResult<()>;
}

/// Operating mode selected in `Open()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MockFilterMode {
    Blend,
    Mask,
    Plane,
}

/// Parsed configuration options for the mock OpenGL filter.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct MockFilterConfig {
    /// Initial rotation angle in degrees (`mock-angle`).
    pub angle: f32,
    /// Rotation speed in rotations per minute (`mock-speed`).
    pub speed: f32,
    /// Mask video with the triangle instead of blending (`mock-mask`).
    pub mask: bool,
    /// Filter each plane independently with an offset (`mock-plane`).
    pub plane: bool,
    /// Multi-sampling anti-aliasing level (`mock-msaa`).
    pub msaa: i32,
}

impl Default for MockFilterConfig {
    fn default() -> Self {
        Self {
            angle: DEFAULT_ANGLE_DEG,
            speed: DEFAULT_SPEED_RPM,
            mask: DEFAULT_MASK,
            plane: DEFAULT_PLANE,
            msaa: DEFAULT_MSAA,
        }
    }
}

impl MockFilterConfig {
    /// Determine the active [`MockFilterMode`] matching `Open()` precedence (`plane` > `mask` > `blend`).
    pub const fn mode(&self) -> MockFilterMode {
        if self.plane {
            MockFilterMode::Plane
        } else if self.mask {
            MockFilterMode::Mask
        } else {
            MockFilterMode::Blend
        }
    }

    /// Populate configuration from a `VlcValue` variable map (supports both bare and `mock-`-prefixed keys).
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> VlcResult<Self> {
        let mut cfg = Self::default();
        for (raw_key, val) in vars {
            let key = raw_key.strip_prefix(MOCK_CFG_PREFIX).unwrap_or(raw_key.as_str());
            match key {
                "angle" => cfg.angle = value_as_f32(key, val)?,
                "speed" => cfg.speed = value_as_f32(key, val)?,
                "mask" => cfg.mask = value_as_bool(key, val)?,
                "plane" => cfg.plane = value_as_bool(key, val)?,
                "msaa" => cfg.msaa = value_as_i32(key, val)?,
                _ => {
                    return Err(VlcError::NoVar);
                }
            }
        }
        Ok(cfg)
    }

    /// Parse a VLC filter option chain string (e.g. `"mask,angle=45,speed=-1"`).
    pub fn parse_chain(chain: &str) -> VlcResult<Self> {
        let mut cfg = Self::default();
        let trimmed = chain.trim();
        if trimmed.is_empty() {
            return Ok(cfg);
        }

        for token in trimmed.split(',') {
            let item = token.trim();
            if item.is_empty() {
                continue;
            }
            let (raw_key, raw_val) = match item.split_once('=') {
                Some((k, v)) => (k.trim(), Some(v.trim())),
                None => (item, None),
            };
            let key = raw_key.strip_prefix(MOCK_CFG_PREFIX).unwrap_or(raw_key);
            if !FILTER_OPTIONS.contains(&key) {
                return Err(VlcError::NoVar);
            }
            match (key, raw_val) {
                ("angle", Some(v)) => {
                    cfg.angle = v
                        .parse::<f32>()
                        .map_err(|_| VlcError::BadVar)?;
                }
                ("speed", Some(v)) => {
                    cfg.speed = v
                        .parse::<f32>()
                        .map_err(|_| VlcError::BadVar)?;
                }
                ("msaa", Some(v)) => {
                    cfg.msaa = v
                        .parse::<i32>()
                        .map_err(|_| VlcError::BadVar)?;
                }
                ("mask", None) => cfg.mask = true,
                ("mask", Some(v)) => cfg.mask = parse_bool_str(v)?,
                ("plane", None) => cfg.plane = true,
                ("plane", Some(v)) => cfg.plane = parse_bool_str(v)?,
                _ => return Err(VlcError::BadVar),
            }
        }

        Ok(cfg)
    }
}

fn value_as_f32(_key: &str, val: &VlcValue) -> VlcResult<f32> {
    match val {
        VlcValue::Float(f) => Ok(*f),
        VlcValue::Int(i) => Ok(*i as f32),
        VlcValue::String(s) => s.trim().parse::<f32>().map_err(|_| VlcError::BadVar),
        _ => Err(VlcError::BadVar),
    }
}

fn value_as_bool(_key: &str, val: &VlcValue) -> VlcResult<bool> {
    match val {
        VlcValue::Bool(b) => Ok(*b),
        VlcValue::Int(i) => Ok(*i != 0),
        VlcValue::String(s) => parse_bool_str(s.trim()),
        _ => Err(VlcError::BadVar),
    }
}

fn value_as_i32(_key: &str, val: &VlcValue) -> VlcResult<i32> {
    match val {
        VlcValue::Int(i) => i32::try_from(*i).map_err(|_| VlcError::BadVar),
        VlcValue::Float(f) => Ok(*f as i32),
        VlcValue::String(s) => s.trim().parse::<i32>().map_err(|_| VlcError::BadVar),
        _ => Err(VlcError::BadVar),
    }
}

fn parse_bool_str(s: &str) -> VlcResult<bool> {
    match s {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(VlcError::BadVar),
    }
}

/// Cached shader attribute and uniform locations (`sys->loc`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MockShaderLocations {
    pub vertex_pos: GlLocation,
    pub rotation_matrix: GlLocation,
    /// Mask mode only (`pix_to_tex` uniform).
    pub pic_to_tex: GlLocation,
    /// Blend (non-mask) mode only (`vertex_color` attribute).
    pub vertex_color: GlLocation,
    /// Plane mode only (`tex_coords_in` attribute).
    pub tex_coords_in: GlLocation,
    /// Plane mode only (`offset` uniform).
    pub offset: GlLocation,
}

/// Internal filter state mirroring `struct sys`.
#[derive(Debug, Clone, PartialEq)]
pub struct MockSys {
    pub program_id: GlProgramId,
    pub vbo: GlBufferId,
    pub loc: MockShaderLocations,
    /// Initial angle in radians (`theta0`).
    pub theta0: f32,
    /// Rotation speed in rotations per minute.
    pub speed: f32,
    /// Column-major 4x4 rotation matrix (`rotation_matrix[16]`).
    pub rotation_matrix: [f32; 16],
    /// Output aspect ratio (`width / height`).
    pub ar: f32,
}

impl MockSys {
    /// Compute `rotation_matrix` in column-major order for timestamp `pts` (`InitMatrix`).
    pub fn init_matrix(&mut self, pts: VlcTick) {
        let time_sec = secf_from_vlc_tick(pts);
        // Full cycle in 60 seconds if speed = 1
        let theta = self.theta0 + self.speed * time_sec * ROTATION_RAD_PER_SEC_PER_RPM;
        let cos_theta = theta.cos();
        let sin_theta = theta.sin();
        let ar = self.ar;

        // Defined in column-major order (exact match with upstream `filter_mock.c`).
        self.rotation_matrix = [
            cos_theta,
            sin_theta * ar,
            0.0,
            0.0,
            -sin_theta / ar,
            cos_theta,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
        ];
    }
}

/// Pure-Rust representation of an opened `mock` OpenGL filter (`struct vlc_gl_filter`).
#[derive(Debug, Clone, PartialEq)]
pub struct MockGlFilter {
    pub mode: MockFilterMode,
    pub config: VlcGlFilterConfig,
    pub sys: MockSys,
    closed: bool,
}

impl MockGlFilter {
    /// Open and initialize the mock OpenGL filter (`Open`).
    pub fn open<G: GlBackend>(
        cfg: MockFilterConfig,
        size_out: VlcGlTexSize,
        gl: &mut G,
        sampler: Option<&mut dyn VlcGlSampler>,
    ) -> VlcResult<Self> {
        if size_out.width == 0 || size_out.height == 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid output texture dimensions: {}x{}",
                size_out.width, size_out.height
            )));
        }

        let mode = cfg.mode();
        let mut sys = MockSys {
            program_id: GlProgramId::default(),
            vbo: GlBufferId::default(),
            loc: MockShaderLocations::default(),
            theta0: cfg.angle * std::f32::consts::PI / 180.0,
            speed: cfg.speed,
            rotation_matrix: [0.0; 16],
            ar: size_out.width as f32 / size_out.height as f32,
        };
        let mut filter_cfg = VlcGlFilterConfig::default();

        let init_res = match mode {
            MockFilterMode::Plane => {
                let s = sampler.ok_or_else(|| {
                    VlcError::InvalidArg("plane mode requires a vlc_gl_sampler".into())
                })?;
                init_plane(&mut sys, &mut filter_cfg, gl, s)
            }
            MockFilterMode::Mask => {
                let s = sampler.ok_or_else(|| {
                    VlcError::InvalidArg("mask mode requires a vlc_gl_sampler".into())
                })?;
                init_mask(&mut sys, &mut filter_cfg, gl, s)
            }
            MockFilterMode::Blend => init_blend(&mut sys, &mut filter_cfg, gl),
        };

        if let Err(err) = init_res {
            // Clean up any partial GL resources if initialization failed mid-way.
            if sys.program_id.0 != 0 {
                let _ = gl.delete_program(sys.program_id);
            }
            if sys.vbo.0 != 0 {
                let _ = gl.delete_buffer(sys.vbo);
            }
            return Err(err);
        }

        // MSAA is not supported for plane filters.
        filter_cfg.msaa_level = if cfg.plane { 0 } else { cfg.msaa };

        Ok(Self {
            mode,
            config: filter_cfg,
            sys,
            closed: false,
        })
    }

    /// Execute one frame draw pass (`DrawBlend` / `DrawMask` / `DrawPlane`).
    pub fn draw<G: GlBackend>(
        &mut self,
        gl: &mut G,
        sampler: Option<&mut dyn VlcGlSampler>,
        pic: Option<&VlcGlPicture>,
        meta: &VlcGlInputMeta,
    ) -> VlcResult<()> {
        if self.closed {
            return Err(VlcError::InvalidArg("mock filter already closed".into()));
        }
        match self.mode {
            MockFilterMode::Blend => draw_blend(&mut self.sys, gl, pic, meta),
            MockFilterMode::Mask => {
                let s = sampler.ok_or_else(|| {
                    VlcError::InvalidArg("mask mode requires a vlc_gl_sampler".into())
                })?;
                let p = pic.ok_or_else(|| {
                    VlcError::InvalidArg("mask mode requires an input picture".into())
                })?;
                draw_mask(&mut self.sys, gl, s, p, meta)
            }
            MockFilterMode::Plane => {
                let s = sampler.ok_or_else(|| {
                    VlcError::InvalidArg("plane mode requires a vlc_gl_sampler".into())
                })?;
                let p = pic.ok_or_else(|| {
                    VlcError::InvalidArg("plane mode requires an input picture".into())
                })?;
                draw_plane(&mut self.sys, gl, s, p, meta)
            }
        }
    }

    /// Release OpenGL shader program and vertex buffer resources (`Close`).
    pub fn close<G: GlBackend>(&mut self, gl: &mut G) -> VlcResult<()> {
        if self.closed {
            return Ok(());
        }
        self.closed = true;
        gl.delete_program(self.sys.program_id)?;
        gl.delete_buffer(self.sys.vbo)?;
        Ok(())
    }

    /// Whether [`Self::close`] has been invoked.
    pub const fn is_closed(&self) -> bool {
        self.closed
    }
}

fn require_location(gl: &impl GlBackend, program: GlProgramId, name: &str, is_attrib: bool) -> VlcResult<GlLocation> {
    let loc = if is_attrib {
        gl.get_attrib_location(program, name)
    } else {
        gl.get_uniform_location(program, name)
    };
    if !loc.is_valid() {
        return Err(VlcError::NotFound(format!(
            "missing GLSL {} `{name}`",
            if is_attrib { "attribute" } else { "uniform" }
        )));
    }
    Ok(loc)
}

fn init_blend(
    sys: &mut MockSys,
    filter_cfg: &mut VlcGlFilterConfig,
    gl: &mut impl GlBackend,
) -> VlcResult<()> {
    let (shader_version, shader_precision) = if gl.is_gles() {
        ("#version 100\n", "precision highp float;\n")
    } else {
        ("#version 120\n", "")
    };

    let vertex_shader = [shader_version, BLEND_VERTEX_SHADER_BODY];
    let fragment_shader = [shader_version, shader_precision, BLEND_FRAGMENT_SHADER_BODY];

    let program_id = gl.build_program(&vertex_shader, &fragment_shader)?;
    sys.program_id = program_id;

    sys.loc.vertex_pos = require_location(gl, program_id, "vertex_pos", true)?;
    sys.loc.rotation_matrix = require_location(gl, program_id, "rotation_matrix", false)?;
    sys.loc.vertex_color = require_location(gl, program_id, "vertex_color", true)?;

    sys.vbo = gl.gen_buffer()?;
    gl.bind_buffer(GL_ARRAY_BUFFER, sys.vbo)?;
    gl.buffer_data_f32(GL_ARRAY_BUFFER, &BLEND_VERTEX_DATA, GL_STATIC_DRAW)?;
    gl.bind_buffer(GL_ARRAY_BUFFER, GlBufferId(0))?;

    filter_cfg.blend = true;
    Ok(())
}

fn init_mask(
    sys: &mut MockSys,
    filter_cfg: &mut VlcGlFilterConfig,
    gl: &mut impl GlBackend,
    sampler: &mut dyn VlcGlSampler,
) -> VlcResult<()> {
    let shader = sampler.shader().clone();
    let extensions = shader.extensions.as_deref().unwrap_or("");
    let vertex_shader = [shader.version.as_str(), MASK_VERTEX_SHADER_BODY];
    let fragment_shader = [
        shader.version.as_str(),
        extensions,
        shader.precision.as_str(),
        shader.body.as_str(),
        MASK_FRAGMENT_SHADER_BODY,
    ];

    let program_id = gl.build_program(&vertex_shader, &fragment_shader)?;
    sys.program_id = program_id;

    sampler.fetch_locations(program_id)?;

    sys.loc.vertex_pos = require_location(gl, program_id, "vertex_pos", true)?;
    sys.loc.rotation_matrix = require_location(gl, program_id, "rotation_matrix", false)?;
    sys.loc.pic_to_tex = require_location(gl, program_id, "pix_to_tex", false)?;

    sys.vbo = gl.gen_buffer()?;
    gl.bind_buffer(GL_ARRAY_BUFFER, sys.vbo)?;
    gl.buffer_data_f32(GL_ARRAY_BUFFER, &MASK_VERTEX_DATA, GL_STATIC_DRAW)?;
    gl.bind_buffer(GL_ARRAY_BUFFER, GlBufferId(0))?;

    filter_cfg.blend = false;
    Ok(())
}

fn init_plane(
    sys: &mut MockSys,
    filter_cfg: &mut VlcGlFilterConfig,
    gl: &mut impl GlBackend,
    sampler: &mut dyn VlcGlSampler,
) -> VlcResult<()> {
    filter_cfg.filter_planes = true;

    let shader = sampler.shader().clone();
    let extensions = shader.extensions.as_deref().unwrap_or("");
    let vertex_shader = [shader.version.as_str(), PLANE_VERTEX_SHADER_BODY];
    let fragment_shader = [
        shader.version.as_str(),
        extensions,
        shader.precision.as_str(),
        shader.body.as_str(),
        PLANE_FRAGMENT_SHADER_BODY,
    ];

    let program_id = gl.build_program(&vertex_shader, &fragment_shader)?;
    sys.program_id = program_id;

    sampler.fetch_locations(program_id)?;

    sys.loc.vertex_pos = require_location(gl, program_id, "vertex_pos", true)?;
    sys.loc.tex_coords_in = require_location(gl, program_id, "tex_coords_in", true)?;
    sys.loc.offset = require_location(gl, program_id, "offset", false)?;

    sys.vbo = gl.gen_buffer()?;
    gl.bind_buffer(GL_ARRAY_BUFFER, sys.vbo)?;
    Ok(())
}

fn draw_blend(
    sys: &mut MockSys,
    gl: &mut impl GlBackend,
    pic: Option<&VlcGlPicture>,
    meta: &VlcGlInputMeta,
) -> VlcResult<()> {
    if pic.is_some() {
        return Err(VlcError::InvalidArg(
            "blend filter must not receive an input picture".into(),
        ));
    }

    gl.use_program(sys.program_id)?;
    gl.enable(GL_BLEND)?;
    gl.blend_func(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA)?;

    let stride = 5 * size_of::<f32>();
    gl.bind_buffer(GL_ARRAY_BUFFER, sys.vbo)?;

    gl.enable_vertex_attrib_array(sys.loc.vertex_pos)?;
    gl.vertex_attrib_pointer(sys.loc.vertex_pos, 2, GL_FLOAT, GL_FALSE, stride, 0)?;

    let offset = 2 * size_of::<f32>();
    gl.enable_vertex_attrib_array(sys.loc.vertex_color)?;
    gl.vertex_attrib_pointer(sys.loc.vertex_color, 3, GL_FLOAT, GL_FALSE, stride, offset)?;

    sys.init_matrix(meta.pts);
    gl.uniform_matrix4fv(sys.loc.rotation_matrix, GL_FALSE, &sys.rotation_matrix)?;

    gl.draw_arrays(GL_TRIANGLES, 0, 3)?;
    gl.disable(GL_BLEND)?;
    gl.assert_no_error()?;
    Ok(())
}

fn draw_mask(
    sys: &mut MockSys,
    gl: &mut impl GlBackend,
    sampler: &mut dyn VlcGlSampler,
    pic: &VlcGlPicture,
    meta: &VlcGlInputMeta,
) -> VlcResult<()> {
    gl.use_program(sys.program_id)?;

    sampler.update(pic)?;
    sampler.load()?;

    gl.bind_buffer(GL_ARRAY_BUFFER, sys.vbo)?;
    gl.enable_vertex_attrib_array(sys.loc.vertex_pos)?;
    gl.vertex_attrib_pointer(sys.loc.vertex_pos, 2, GL_FLOAT, GL_FALSE, 0, 0)?;

    sys.init_matrix(meta.pts);
    gl.uniform_matrix4fv(sys.loc.rotation_matrix, GL_FALSE, &sys.rotation_matrix)?;

    let pic_to_tex = pic.expand_mtx_3x3();
    gl.uniform_matrix3fv(sys.loc.pic_to_tex, GL_FALSE, &pic_to_tex)?;

    gl.clear(GL_COLOR_BUFFER_BIT)?;
    gl.draw_arrays(GL_TRIANGLES, 0, 3)?;
    gl.assert_no_error()?;
    Ok(())
}

fn draw_plane(
    sys: &mut MockSys,
    gl: &mut impl GlBackend,
    sampler: &mut dyn VlcGlSampler,
    pic: &VlcGlPicture,
    meta: &VlcGlInputMeta,
) -> VlcResult<()> {
    gl.use_program(sys.program_id)?;

    sampler.update(pic)?;
    sampler.select_plane(meta.plane)?;
    sampler.load()?;

    gl.uniform_1f(sys.loc.offset, PLANE_OFFSET_STEP * meta.plane as f32)?;
    gl.bind_buffer(GL_ARRAY_BUFFER, sys.vbo)?;

    if pic.mtx_has_changed {
        let mut coords = PLANE_BASE_TEX_COORDS;
        pic.to_tex_coords_in_place(4, &mut coords)?;

        let data: [f32; 16] = [
            -1.0, 1.0, coords[0], coords[1],
            -1.0, -1.0, coords[2], coords[3],
            1.0, 1.0, coords[4], coords[5],
            1.0, -1.0, coords[6], coords[7],
        ];
        gl.buffer_data_f32(GL_ARRAY_BUFFER, &data, GL_STATIC_DRAW)?;
    }

    let stride = 4 * size_of::<f32>();
    gl.enable_vertex_attrib_array(sys.loc.vertex_pos)?;
    gl.vertex_attrib_pointer(sys.loc.vertex_pos, 2, GL_FLOAT, GL_FALSE, stride, 0)?;

    let offset = 2 * size_of::<f32>();
    gl.enable_vertex_attrib_array(sys.loc.tex_coords_in)?;
    gl.vertex_attrib_pointer(sys.loc.tex_coords_in, 2, GL_FLOAT, GL_FALSE, stride, offset)?;

    gl.clear(GL_COLOR_BUFFER_BIT)?;
    gl.draw_arrays(GL_TRIANGLE_STRIP, 0, 4)?;
    gl.assert_no_error()?;
    Ok(())
}

/// Recorded draw primitive call in [`RecordingGlBackend`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RecordedDrawCall {
    pub mode: u32,
    pub first: i32,
    pub count: usize,
    pub blend_enabled: bool,
}

/// Deterministic in-memory [`GlBackend`] implementation for verification and headless inspection.
#[derive(Debug, Clone)]
pub struct RecordingGlBackend {
    pub gles: bool,
    next_program_id: u32,
    next_buffer_id: u32,
    pub programs: HashMap<u32, (String, String)>,
    pub buffers: HashMap<u32, Vec<f32>>,
    pub active_program: GlProgramId,
    pub bound_array_buffer: GlBufferId,
    pub blend_enabled: bool,
    pub blend_sfactor: u32,
    pub blend_dfactor: u32,
    pub clear_count: usize,
    pub uniform_mat4: HashMap<i32, [f32; 16]>,
    pub uniform_mat3: HashMap<i32, [f32; 9]>,
    pub uniform_1f: HashMap<i32, f32>,
    pub enabled_attribs: Vec<i32>,
    pub draws: Vec<RecordedDrawCall>,
}

impl Default for RecordingGlBackend {
    fn default() -> Self {
        Self::new(false)
    }
}

impl RecordingGlBackend {
    /// Create a new recording GL backend (`gles = true` selects `#version 100` + highp).
    pub fn new(gles: bool) -> Self {
        Self {
            gles,
            next_program_id: 1,
            next_buffer_id: 1,
            programs: HashMap::new(),
            buffers: HashMap::new(),
            active_program: GlProgramId(0),
            bound_array_buffer: GlBufferId(0),
            blend_enabled: false,
            blend_sfactor: 0,
            blend_dfactor: 0,
            clear_count: 0,
            uniform_mat4: HashMap::new(),
            uniform_mat3: HashMap::new(),
            uniform_1f: HashMap::new(),
            enabled_attribs: Vec::new(),
            draws: Vec::new(),
        }
    }

    fn known_symbol_location(name: &str) -> i32 {
        match name {
            "vertex_pos" => 1,
            "vertex_color" => 2,
            "tex_coords_in" => 3,
            "rotation_matrix" => 10,
            "pix_to_tex" => 11,
            "offset" => 12,
            _ => -1,
        }
    }
}

impl GlBackend for RecordingGlBackend {
    fn is_gles(&self) -> bool {
        self.gles
    }

    fn build_program(&mut self, vertex_sources: &[&str], fragment_sources: &[&str]) -> VlcResult<GlProgramId> {
        let id = self.next_program_id;
        self.next_program_id = self.next_program_id.saturating_add(1);
        self.programs
            .insert(id, (vertex_sources.concat(), fragment_sources.concat()));
        Ok(GlProgramId(id))
    }

    fn delete_program(&mut self, program: GlProgramId) -> VlcResult<()> {
        if program.0 != 0 {
            self.programs.remove(&program.0);
        }
        Ok(())
    }

    fn gen_buffer(&mut self) -> VlcResult<GlBufferId> {
        let id = self.next_buffer_id;
        self.next_buffer_id = self.next_buffer_id.saturating_add(1);
        self.buffers.insert(id, Vec::new());
        Ok(GlBufferId(id))
    }

    fn delete_buffer(&mut self, buffer: GlBufferId) -> VlcResult<()> {
        if buffer.0 != 0 {
            self.buffers.remove(&buffer.0);
        }
        Ok(())
    }

    fn get_attrib_location(&self, program: GlProgramId, name: &str) -> GlLocation {
        match self.programs.get(&program.0) {
            Some((vs, _)) if vs.contains(name) => GlLocation(Self::known_symbol_location(name)),
            _ => GlLocation(-1),
        }
    }

    fn get_uniform_location(&self, program: GlProgramId, name: &str) -> GlLocation {
        match self.programs.get(&program.0) {
            Some((vs, fs)) if vs.contains(name) || fs.contains(name) => {
                GlLocation(Self::known_symbol_location(name))
            }
            _ => GlLocation(-1),
        }
    }

    fn use_program(&mut self, program: GlProgramId) -> VlcResult<()> {
        if !self.programs.contains_key(&program.0) {
            return Err(VlcError::NotFound(format!("unknown program {}", program.0)));
        }
        self.active_program = program;
        Ok(())
    }

    fn bind_buffer(&mut self, target: u32, buffer: GlBufferId) -> VlcResult<()> {
        if target != GL_ARRAY_BUFFER {
            return Err(VlcError::Unsupported(format!("unsupported buffer target {target}")));
        }
        if buffer.0 != 0 && !self.buffers.contains_key(&buffer.0) {
            return Err(VlcError::NotFound(format!("unknown buffer {}", buffer.0)));
        }
        self.bound_array_buffer = buffer;
        Ok(())
    }

    fn buffer_data_f32(&mut self, target: u32, data: &[f32], _usage: u32) -> VlcResult<()> {
        if target != GL_ARRAY_BUFFER || self.bound_array_buffer.0 == 0 {
            return Err(VlcError::InvalidArg("no array buffer bound".into()));
        }
        let buf = self
            .buffers
            .get_mut(&self.bound_array_buffer.0)
            .ok_or(VlcError::NoObj)?;
        buf.clear();
        buf.extend_from_slice(data);
        Ok(())
    }

    fn enable_vertex_attrib_array(&mut self, loc: GlLocation) -> VlcResult<()> {
        if !loc.is_valid() {
            return Err(VlcError::InvalidArg("invalid attribute location".into()));
        }
        if !self.enabled_attribs.contains(&loc.0) {
            self.enabled_attribs.push(loc.0);
        }
        Ok(())
    }

    fn vertex_attrib_pointer(
        &mut self,
        loc: GlLocation,
        size: i32,
        ty: u32,
        _normalized: bool,
        _stride: usize,
        _offset: usize,
    ) -> VlcResult<()> {
        if !loc.is_valid() || size <= 0 || ty != GL_FLOAT {
            return Err(VlcError::InvalidArg("invalid vertex attrib pointer".into()));
        }
        Ok(())
    }

    fn uniform_matrix4fv(&mut self, loc: GlLocation, _transpose: bool, value: &[f32; 16]) -> VlcResult<()> {
        if !loc.is_valid() {
            return Err(VlcError::InvalidArg("invalid mat4 location".into()));
        }
        self.uniform_mat4.insert(loc.0, *value);
        Ok(())
    }

    fn uniform_matrix3fv(&mut self, loc: GlLocation, _transpose: bool, value: &[f32; 9]) -> VlcResult<()> {
        if !loc.is_valid() {
            return Err(VlcError::InvalidArg("invalid mat3 location".into()));
        }
        self.uniform_mat3.insert(loc.0, *value);
        Ok(())
    }

    fn uniform_1f(&mut self, loc: GlLocation, value: f32) -> VlcResult<()> {
        if !loc.is_valid() {
            return Err(VlcError::InvalidArg("invalid float uniform location".into()));
        }
        self.uniform_1f.insert(loc.0, value);
        Ok(())
    }

    fn enable(&mut self, cap: u32) -> VlcResult<()> {
        if cap == GL_BLEND {
            self.blend_enabled = true;
        }
        Ok(())
    }

    fn disable(&mut self, cap: u32) -> VlcResult<()> {
        if cap == GL_BLEND {
            self.blend_enabled = false;
        }
        Ok(())
    }

    fn blend_func(&mut self, sfactor: u32, dfactor: u32) -> VlcResult<()> {
        self.blend_sfactor = sfactor;
        self.blend_dfactor = dfactor;
        Ok(())
    }

    fn clear(&mut self, _mask: u32) -> VlcResult<()> {
        self.clear_count += 1;
        Ok(())
    }

    fn draw_arrays(&mut self, mode: u32, first: i32, count: usize) -> VlcResult<()> {
        self.draws.push(RecordedDrawCall {
            mode,
            first,
            count,
            blend_enabled: self.blend_enabled,
        });
        Ok(())
    }

    fn assert_no_error(&self) -> VlcResult<()> {
        Ok(())
    }
}

/// Recording sampler stub implementing [`VlcGlSampler`] for headless testing.
#[derive(Debug, Clone, Default)]
pub struct RecordingGlSampler {
    pub shader_parts: VlcGlSamplerShader,
    pub fetched_program: Option<GlProgramId>,
    pub update_count: usize,
    pub load_count: usize,
    pub selected_plane: Option<u32>,
}

impl VlcGlSampler for RecordingGlSampler {
    fn shader(&self) -> &VlcGlSamplerShader {
        &self.shader_parts
    }

    fn fetch_locations(&mut self, program: GlProgramId) -> VlcResult<()> {
        self.fetched_program = Some(program);
        Ok(())
    }

    fn update(&mut self, _pic: &VlcGlPicture) -> VlcResult<()> {
        self.update_count += 1;
        Ok(())
    }

    fn select_plane(&mut self, plane: u32) -> VlcResult<()> {
        self.selected_plane = Some(plane);
        Ok(())
    }

    fn load(&mut self) -> VlcResult<()> {
        self.load_count += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_chain_and_vars_parsing() {
        let defaults = MockFilterConfig::default();
        assert_eq!(defaults.angle, 0.0);
        assert_eq!(defaults.speed, 0.0);
        assert!(!defaults.mask);
        assert!(!defaults.plane);
        assert_eq!(defaults.msaa, 4);
        assert_eq!(defaults.mode(), MockFilterMode::Blend);

        let parsed = MockFilterConfig::parse_chain("mask,angle=45,speed=-1.5,msaa=0")
            .expect("valid chain");
        assert!(parsed.mask);
        assert!(!parsed.plane);
        assert_eq!(parsed.angle, 45.0);
        assert_eq!(parsed.speed, -1.5);
        assert_eq!(parsed.msaa, 0);
        assert_eq!(parsed.mode(), MockFilterMode::Mask);

        let mut vars = HashMap::new();
        vars.insert("mock-plane".to_owned(), VlcValue::Bool(true));
        vars.insert("mock-mask".to_owned(), VlcValue::Bool(true));
        vars.insert("mock-msaa".to_owned(), VlcValue::Int(8));
        let from_vars = MockFilterConfig::from_vars(&vars).expect("valid vars");
        assert_eq!(from_vars.mode(), MockFilterMode::Plane);
        assert_eq!(from_vars.msaa, 8);

        assert_eq!(
            MockFilterConfig::parse_chain("unknown=1"),
            Err(VlcError::NoVar)
        );
    }

    #[test]
    fn init_matrix_aspect_ratio_and_rotation() {
        let mut sys = MockSys {
            program_id: GlProgramId(1),
            vbo: GlBufferId(1),
            loc: MockShaderLocations::default(),
            theta0: 0.0,
            speed: 1.0, // 1 rotation per 60 seconds
            rotation_matrix: [0.0; 16],
            ar: 2.0,
        };

        // At pts = 0, theta = 0 -> cos=1, sin=0
        sys.init_matrix(0);
        assert!((sys.rotation_matrix[0] - 1.0).abs() < 1e-6);
        assert!(sys.rotation_matrix[1].abs() < 1e-6);
        assert!(sys.rotation_matrix[4].abs() < 1e-6);
        assert!((sys.rotation_matrix[5] - 1.0).abs() < 1e-6);
        assert_eq!(sys.rotation_matrix[10], 0.0);
        assert_eq!(sys.rotation_matrix[15], 1.0);

        // At pts = 15s and speed = 1 RPM, theta = pi/2 -> cos=0, sin=1
        sys.init_matrix(vlc_tick_from_sec(15));
        assert!(sys.rotation_matrix[0].abs() < 1e-5);
        assert!((sys.rotation_matrix[1] - 2.0).abs() < 1e-5); // sin * ar
        assert!((sys.rotation_matrix[4] + 0.5).abs() < 1e-5); // -sin / ar
        assert!(sys.rotation_matrix[5].abs() < 1e-5);
    }

    #[test]
    fn blend_mode_lifecycle_and_gles_headers() {
        let mut gl = RecordingGlBackend::new(true);
        let cfg = MockFilterConfig {
            angle: 90.0,
            msaa: 4,
            ..Default::default()
        };
        let mut filter = MockGlFilter::open(
            cfg,
            VlcGlTexSize {
                width: 1920,
                height: 1080,
            },
            &mut gl,
            None,
        )
        .expect("open blend");

        assert!(filter.config.blend);
        assert!(!filter.config.filter_planes);
        assert_eq!(filter.config.msaa_level, 4);

        let (vs, fs) = gl.programs.get(&filter.sys.program_id.0).expect("program");
        assert!(vs.starts_with("#version 100\n"));
        assert!(fs.starts_with("#version 100\nprecision highp float;\n"));
        assert_eq!(
            gl.buffers.get(&filter.sys.vbo.0).map(Vec::as_slice),
            Some(BLEND_VERTEX_DATA.as_slice())
        );

        // Blend mode must reject a picture
        let pic = VlcGlPicture::default();
        let meta = VlcGlInputMeta {
            pts: vlc_tick_from_ms(500),
            plane: 0,
        };
        assert!(filter.draw(&mut gl, None, Some(&pic), &meta).is_err());

        filter.draw(&mut gl, None, None, &meta).expect("draw blend");
        assert_eq!(
            gl.draws,
            vec![RecordedDrawCall {
                mode: GL_TRIANGLES,
                first: 0,
                count: 3,
                blend_enabled: true,
            }]
        );
        assert!(!gl.blend_enabled);

        filter.close(&mut gl).expect("close blend");
        assert!(filter.is_closed());
        assert!(gl.programs.is_empty());
        assert!(gl.buffers.is_empty());
    }

    #[test]
    fn mask_mode_expands_2x3_matrix() {
        let mut gl = RecordingGlBackend::new(false);
        let mut sampler = RecordingGlSampler::default();
        let cfg = MockFilterConfig {
            mask: true,
            ..Default::default()
        };
        let mut filter = MockGlFilter::open(
            cfg,
            VlcGlTexSize {
                width: 1280,
                height: 720,
            },
            &mut gl,
            Some(&mut sampler),
        )
        .expect("open mask");

        assert!(!filter.config.blend);
        assert_eq!(sampler.fetched_program, Some(filter.sys.program_id));

        let pic = VlcGlPicture {
            mtx: [0.5, 0.1, -0.2, 0.8, 0.25, 0.75],
            mtx_has_changed: true,
        };
        let meta = VlcGlInputMeta {
            pts: VLC_TICK_0,
            plane: 0,
        };
        filter
            .draw(&mut gl, Some(&mut sampler), Some(&pic), &meta)
            .expect("draw mask");

        assert_eq!(sampler.update_count, 1);
        assert_eq!(sampler.load_count, 1);
        assert_eq!(gl.clear_count, 1);
        assert_eq!(
            gl.uniform_mat3.get(&filter.sys.loc.pic_to_tex.0),
            Some(&[0.5, 0.1, 0.0, -0.2, 0.8, 0.0, 0.25, 0.75, 1.0])
        );
    }

    #[test]
    fn plane_mode_disables_msaa_and_transforms_quad() {
        let mut gl = RecordingGlBackend::new(false);
        let mut sampler = RecordingGlSampler::default();
        let cfg = MockFilterConfig {
            plane: true,
            msaa: 8,
            ..Default::default()
        };
        let mut filter = MockGlFilter::open(
            cfg,
            VlcGlTexSize {
                width: 640,
                height: 480,
            },
            &mut gl,
            Some(&mut sampler),
        )
        .expect("open plane");

        assert!(filter.config.filter_planes);
        // MSAA is disabled for plane filters
        assert_eq!(filter.config.msaa_level, 0);

        let pic = VlcGlPicture {
            mtx: [0.5, 0.0, 0.0, 0.5, 0.1, 0.2],
            mtx_has_changed: true,
        };
        let meta = VlcGlInputMeta {
            pts: VLC_TICK_0,
            plane: 2,
        };
        filter
            .draw(&mut gl, Some(&mut sampler), Some(&pic), &meta)
            .expect("draw plane");

        assert_eq!(sampler.selected_plane, Some(2));
        let offset = gl
            .uniform_1f
            .get(&filter.sys.loc.offset.0)
            .copied()
            .expect("offset uniform");
        assert!((offset - 0.04).abs() < 1e-6);

        let vbo_data = gl.buffers.get(&filter.sys.vbo.0).expect("plane vbo");
        assert_eq!(vbo_data.len(), 16);
        // Top-left vertex (-1, 1) -> tex (0, 1) -> (0.5*0 + 0.1, 0.5*1 + 0.2) = (0.1, 0.7)
        assert_eq!(vbo_data[0], -1.0);
        assert_eq!(vbo_data[1], 1.0);
        assert!((vbo_data[2] - 0.1).abs() < 1e-6);
        assert!((vbo_data[3] - 0.7).abs() < 1e-6);
        assert_eq!(
            gl.draws.last(),
            Some(&RecordedDrawCall {
                mode: GL_TRIANGLE_STRIP,
                first: 0,
                count: 4,
                blend_enabled: false,
            })
        );
    }
}
