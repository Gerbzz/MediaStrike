//! Pure-Rust port of `videolan/vlc` `modules/video_filter/gladjust.c`
//! (Contrast/Hue/Saturation/Brightness GPU video filter).
//!
//! Upstream provenance:
//! - Source: `modules/video_filter/gladjust.c`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - Copyright (C) 2020 Videolabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::mem::size_of;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::prelude::*;

/// Variable name placed on the outer `filter_t` object so the inner
/// `opengl filter` submodule can locate its parameter host.
pub const GLADJUST_OUTER_MARKER: &str = "gladjust-outer";

/// Module metadata constants matching `vlc_module_begin()` in `gladjust.c`.
pub const MODULE_SHORTNAME: &str = "gladjust";
pub const MODULE_DESCRIPTION: &str = "OpenGL Adjust Filter";
pub const VIDEO_FILTER_CAPABILITY: &str = "video filter";
pub const VIDEO_FILTER_SCORE: i32 = 1;
pub const VIDEO_FILTER_SHORTCUT: &str = "adjust";
pub const OPENGL_FILTER_CAPABILITY: &str = "opengl filter";
pub const OPENGL_FILTER_SCORE: i32 = 0;
pub const OPENGL_FILTER_SHORTCUT: &str = "gladjust";

/// Option defaults, ranges, and help strings from `gladjust.c`.
pub const CONTRAST_DEFAULT: f32 = 1.0;
pub const CONTRAST_MIN: f32 = 0.0;
pub const CONTRAST_MAX: f32 = 2.0;
pub const CONT_TEXT: &str = "Image contrast (0-2)";
pub const CONT_LONGTEXT: &str = "Set the image contrast, between 0 and 2. Defaults to 1.";

pub const BRIGHTNESS_DEFAULT: f32 = 1.0;
pub const BRIGHTNESS_MIN: f32 = 0.0;
pub const BRIGHTNESS_MAX: f32 = 2.0;
pub const LUM_TEXT: &str = "Image brightness (0-2)";
pub const LUM_LONGTEXT: &str = "Set the image brightness, between 0 and 2. Defaults to 1.";

pub const HUE_DEFAULT: f32 = 0.0;
pub const HUE_MIN: f32 = -180.0;
pub const HUE_MAX: f32 = 180.0;
pub const HUE_TEXT: &str = "Image hue (-180..180)";
pub const HUE_LONGTEXT: &str = "Set the image hue, between -180 and 180. Defaults to 0.";

pub const SATURATION_DEFAULT: f32 = 1.0;
pub const SATURATION_MIN: f32 = 0.0;
pub const SATURATION_MAX: f32 = 3.0;
pub const SAT_TEXT: &str = "Image saturation (0-3)";
pub const SAT_LONGTEXT: &str = "Set the image saturation, between 0 and 3. Defaults to 1.";

pub const GAMMA_DEFAULT: f32 = 1.0;
pub const GAMMA_MIN: f32 = 0.01;
pub const GAMMA_MAX: f32 = 10.0;
pub const GAMMA_TEXT: &str = "Image gamma (0-10)";
pub const GAMMA_LONGTEXT: &str = "Set the image gamma, between 0.01 and 10. Defaults to 1.";

pub const VIDEO_FILTER_OPENGL_DEFAULT: bool = true;
pub const VIDEO_FILTER_OPENGL_TEXT: &str = "Use OpenGL video filters";
pub const VIDEO_FILTER_OPENGL_LONGTEXT: &str =
    "Use OpenGL accelerated video filters for software chromas.";

/// Vertex shader body verbatim from `gladjust.c`.
pub const VERTEX_SHADER: &str = "\
in vec2 vertex_pos;
in vec2 tex_coords_in;
out vec2 tex_coords;
void main() {
  gl_Position = vec4(vertex_pos, 0.0, 1.0);
  tex_coords = tex_coords_in;
}
";

/// Fragment shader body verbatim from `gladjust.c`.
pub const FRAGMENT_SHADER: &str = "\
in vec2 tex_coords;
out vec4 fragColor;
uniform float contrast;
uniform float brightness;
uniform float hue;
uniform float saturation;
uniform float gamma;

vec3 rgb_to_hsl(float r, float g, float b) {
  float h = 0.0, s = 0.0, l = 0.0;
  float cmin = min(min(r, g), b);
  float cmax = max(max(r, g), b);
  l = (cmin + cmax) / 2.0;
  float diff = cmax - cmin;
  if (diff < 0.001) {
    return vec3(h, s, l);
  }
  s = diff / (1.0 - abs(2.0 * l - 1.0));
  if (cmax == r) {
    h = mod((g - b) / diff, 6.0);
  }
  else if (cmax == g) {
    h = 2.0 + (b - r) / diff;
  }
  else {
    h = 4.0 + (r - g) / diff;
  }
  h *= 60.0;
  return vec3(h, s, l);
}

vec3 hsl_to_rgb(float h, float s, float l) {
  vec3 res = vec3(0.0);
  
  float c = (1.0 - abs(2.0 * l - 1.0)) * s;
  float x = c * (1.0 - abs(mod(h / 60.0, 2.0) - 1.0));
  float m = l - c * 0.5;
  
  if (h < 60.0) {
    res = vec3(c, x, 0.0);
  }
  else if (h < 120.0) {
    res = vec3(x, c, 0.0);
  }
  else if (h < 180.0) {
    res = vec3(0.0, c, x);
  }
  else if (h < 240.0) {
    res = vec3(0.0, x, c);
  }
  else if (h < 300.0) {
    res = vec3(x, 0.0, c);
  }
  else if (h < 360.0) {
    res = vec3(c, 0.0, x);
  }
  return res + m;
}

void main() {
  vec3 color = vlc_texture(tex_coords).rgb;
  color = rgb_to_hsl(color.r, color.g, color.b);
  color = hsl_to_rgb(
    mod(color.r - hue + 360.0, 360.0),
    clamp(color.g * saturation, 0.0, 1.0),
    clamp(color.b, 0.0, 1.0)
  );
  color = pow(clamp(contrast * color + brightness + 0.5
                    - contrast * 0.5, 0.0, 1.0), vec3(gamma));
  fragColor = vec4(color, 1.0);
}
";

/// Base quad texture coordinates `(0, 1), (0, 0), (1, 1), (1, 0)` used in `Draw`.
pub const BASE_QUAD_TEX_COORDS: [f32; 8] = [0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0];

/// Interleaved vertex stride in bytes (`4 * sizeof(float)`).
pub const VERTEX_STRIDE_BYTES: usize = 4 * size_of::<f32>();

/// Byte offset of `tex_coords_in` inside the interleaved vertex buffer (`2 * sizeof(float)`).
pub const TEX_COORDS_OFFSET_BYTES: usize = 2 * size_of::<f32>();

/// Static configuration populated on `vlc_gl_filter::config` during `Open`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GlFilterConfig {
    pub filter_planes: bool,
    pub blend: bool,
    pub msaa_level: u32,
}

/// Shader attribute and uniform locations cached in `struct sys::loc`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShaderLocations {
    pub vertex_pos: i32,
    pub tex_coords_in: i32,
    pub contrast: i32,
    pub brightness: i32,
    pub hue: i32,
    pub saturation: i32,
    pub gamma: i32,
}

/// Snapshot of user-facing adjust parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdjustParams {
    pub contrast: f32,
    pub brightness: f32,
    pub hue: f32,
    pub saturation: f32,
    pub gamma: f32,
}

impl Default for AdjustParams {
    fn default() -> Self {
        Self {
            contrast: CONTRAST_DEFAULT,
            brightness: BRIGHTNESS_DEFAULT,
            hue: HUE_DEFAULT,
            saturation: SATURATION_DEFAULT,
            gamma: GAMMA_DEFAULT,
        }
    }
}

impl AdjustParams {
    /// Clamp all parameters to the configured VLC module ranges.
    pub fn clamped(self) -> Self {
        Self {
            contrast: self.contrast.clamp(CONTRAST_MIN, CONTRAST_MAX),
            brightness: self.brightness.clamp(BRIGHTNESS_MIN, BRIGHTNESS_MAX),
            hue: self.hue.clamp(HUE_MIN, HUE_MAX),
            saturation: self.saturation.clamp(SATURATION_MIN, SATURATION_MAX),
            gamma: self.gamma.clamp(GAMMA_MIN, GAMMA_MAX),
        }
    }

    /// Convert user-facing parameters into the GPU uniform values sent by `Draw`:
    /// `brightness` is offset by `- 1.0`, and `gamma` is inverted (`1.0 / gamma`).
    pub fn to_uniforms(self) -> AdjustUniforms {
        AdjustUniforms {
            contrast: self.contrast,
            brightness: self.brightness - 1.0,
            hue: self.hue,
            saturation: self.saturation,
            gamma: 1.0 / self.gamma,
        }
    }
}

/// Uniform values uploaded to the fragment shader in `Draw`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdjustUniforms {
    pub contrast: f32,
    pub brightness: f32,
    pub hue: f32,
    pub saturation: f32,
    pub gamma: f32,
}

/// Lock-free atomic float matching `_Atomic float` usage with relaxed ordering.
#[derive(Debug)]
pub struct AtomicF32 {
    bits: AtomicU32,
}

impl AtomicF32 {
    pub fn new(value: f32) -> Self {
        Self {
            bits: AtomicU32::new(value.to_bits()),
        }
    }

    pub fn load_relaxed(&self) -> f32 {
        f32::from_bits(self.bits.load(Ordering::Relaxed))
    }

    pub fn store_relaxed(&self, value: f32) {
        self.bits.store(value.to_bits(), Ordering::Relaxed);
    }
}

/// Live atomic parameters shared between VLC variable callbacks and `Draw`.
#[derive(Debug)]
pub struct AtomicAdjustParams {
    pub contrast: AtomicF32,
    pub brightness: AtomicF32,
    pub hue: AtomicF32,
    pub saturation: AtomicF32,
    pub gamma: AtomicF32,
}

impl AtomicAdjustParams {
    pub fn new(initial: AdjustParams) -> Self {
        Self {
            contrast: AtomicF32::new(initial.contrast),
            brightness: AtomicF32::new(initial.brightness),
            hue: AtomicF32::new(initial.hue),
            saturation: AtomicF32::new(initial.saturation),
            gamma: AtomicF32::new(initial.gamma),
        }
    }

    pub fn snapshot(&self) -> AdjustParams {
        AdjustParams {
            contrast: self.contrast.load_relaxed(),
            brightness: self.brightness.load_relaxed(),
            hue: self.hue.load_relaxed(),
            saturation: self.saturation.load_relaxed(),
            gamma: self.gamma.load_relaxed(),
        }
    }

    /// Update the matching atomic field from a VLC variable callback (`varFloatCallback`).
    pub fn apply_var_callback(&self, name: &str, new_value: &VlcValue) -> VlcResult<()> {
        let VlcValue::Float(val) = *new_value else {
            return Err(VlcError::BadVar);
        };
        match name {
            "contrast" => self.contrast.store_relaxed(val),
            "brightness" => self.brightness.store_relaxed(val),
            "hue" => self.hue.store_relaxed(val),
            "saturation" => self.saturation.store_relaxed(val),
            "gamma" => self.gamma.store_relaxed(val),
            _ => return Err(VlcError::NoVar),
        }
        Ok(())
    }
}

/// Pure-Rust representation of a VLC object's variable table and callback bindings.
#[derive(Debug, Default)]
pub struct VlcObjectVars {
    vars: HashMap<String, VlcValue>,
    callbacks: HashMap<String, Vec<Arc<AtomicAdjustParams>>>,
}

impl VlcObjectVars {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn var_create(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    pub fn var_type_exists(&self, name: &str) -> bool {
        self.vars.contains_key(name)
    }

    pub fn var_get_float_or_default(&mut self, name: &str, default: f32) -> f32 {
        match self.vars.get(name) {
            Some(VlcValue::Float(v)) => *v,
            _ => {
                self.vars.insert(name.to_string(), VlcValue::Float(default));
                default
            }
        }
    }

    pub fn var_get_bool(&self, name: &str) -> Option<bool> {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => Some(*b),
            _ => None,
        }
    }

    pub fn var_add_float_callback(&mut self, name: &str, target: Arc<AtomicAdjustParams>) {
        self.callbacks
            .entry(name.to_string())
            .or_default()
            .push(target);
    }

    pub fn var_del_float_callback(&mut self, name: &str, target: &Arc<AtomicAdjustParams>) {
        if let Some(list) = self.callbacks.get_mut(name) {
            list.retain(|entry| !Arc::ptr_eq(entry, target));
        }
    }

    /// Set a variable and notify any registered `varFloatCallback` observers.
    pub fn var_set_float(&mut self, name: &str, value: f32) -> VlcResult<()> {
        let new_val = VlcValue::Float(value);
        self.vars.insert(name.to_string(), new_val.clone());
        if let Some(list) = self.callbacks.get(name) {
            for target in list {
                target.apply_var_callback(name, &new_val)?;
            }
        }
        Ok(())
    }
}

/// Tree node modeling `vlc_object_parent` traversal in `FindOuterFilter`.
#[derive(Debug)]
pub struct VlcObjectNode {
    pub vars: VlcObjectVars,
    pub parent: Option<usize>,
}

/// Locate the nearest ancestor object carrying `GLADJUST_OUTER_MARKER`.
pub fn find_outer_filter(objects: &[VlcObjectNode], start_index: usize) -> Option<usize> {
    let mut current = objects.get(start_index)?.parent;
    while let Some(idx) = current {
        let node = objects.get(idx)?;
        if node.vars.var_type_exists(GLADJUST_OUTER_MARKER) {
            return Some(idx);
        }
        current = node.parent;
    }
    None
}

/// Sampler shader header/body snippets provided by `vlc_gl_sampler`.
#[derive(Debug, Clone, Default)]
pub struct GlSamplerShader {
    pub version: String,
    pub precision: String,
    pub extensions: Option<String>,
    pub body: String,
}

/// Input picture metadata and 2D texture-coordinate transform passed to `Draw`.
#[derive(Debug, Clone)]
pub struct GlPicture {
    pub mtx_has_changed: bool,
    /// Optional 2x3 column-major-compatible affine transform `[a, b, c, d, tx, ty]`
    /// mapping `(u, v)` to `(a*u + c*v + tx, b*u + d*v + ty)`. `None` is identity.
    pub tex_mtx: Option<[f32; 6]>,
}

impl Default for GlPicture {
    fn default() -> Self {
        Self {
            mtx_has_changed: true,
            tex_mtx: None,
        }
    }
}

impl GlPicture {
    /// Mirror `vlc_gl_picture_ToTexCoords(pic, 4, coords, coords)`.
    pub fn to_tex_coords(&self, coords: &mut [f32; 8]) {
        if let Some([a, b, c, d, tx, ty]) = self.tex_mtx {
            for pair in coords.chunks_exact_mut(2) {
                let u = pair[0];
                let v = pair[1];
                pair[0] = a * u + c * v + tx;
                pair[1] = b * u + d * v + ty;
            }
        }
    }
}

/// Abstraction over OpenGL vtable, program builder, and sampler operations.
pub trait GlBackend {
    fn build_program(
        &mut self,
        vertex_shaders: &[&str],
        fragment_shaders: &[&str],
    ) -> VlcResult<u32>;
    fn fetch_sampler_locations(&mut self, program_id: u32);
    fn get_attrib_location(&self, program_id: u32, name: &str) -> i32;
    fn get_uniform_location(&self, program_id: u32, name: &str) -> i32;
    fn gen_buffer(&mut self) -> u32;
    fn use_program(&mut self, program_id: u32);
    fn sampler_update_and_load(&mut self, pic: &GlPicture);
    fn bind_array_buffer(&mut self, buffer_id: u32);
    fn buffer_data_static_draw(&mut self, data: &[f32]);
    fn enable_vertex_attrib_array(&mut self, location: i32);
    fn vertex_attrib_pointer_float2(
        &mut self,
        location: i32,
        stride_bytes: usize,
        offset_bytes: usize,
    );
    fn uniform_1f(&mut self, location: i32, value: f32);
    fn clear_color_buffer(&mut self);
    fn draw_arrays_triangle_strip(&mut self, first: i32, count: i32);
    fn delete_program(&mut self, program_id: u32);
    fn delete_buffer(&mut self, buffer_id: u32);
}

/// OpenGL `gladjust` filter instance (`struct sys` + filter config).
#[derive(Debug)]
pub struct GlAdjustFilter {
    pub config: GlFilterConfig,
    pub program_id: u32,
    pub vbo: u32,
    pub loc: ShaderLocations,
    pub params: Arc<AtomicAdjustParams>,
    pub outer_object_index: usize,
}

impl GlAdjustFilter {
    /// Port of `Open` from `gladjust.c`.
    pub fn open<B: GlBackend>(
        objects: &mut [VlcObjectNode],
        filter_object_index: usize,
        sampler_shader: &GlSamplerShader,
        backend: &mut B,
    ) -> VlcResult<Self> {
        let outer_idx = find_outer_filter(objects, filter_object_index)
            .ok_or_else(|| VlcError::Generic("gladjust outer filter not found".to_string()))?;

        let initial = {
            let outer_vars = &mut objects[outer_idx].vars;
            AdjustParams {
                contrast: outer_vars.var_get_float_or_default("contrast", CONTRAST_DEFAULT),
                brightness: outer_vars.var_get_float_or_default("brightness", BRIGHTNESS_DEFAULT),
                hue: outer_vars.var_get_float_or_default("hue", HUE_DEFAULT),
                saturation: outer_vars.var_get_float_or_default("saturation", SATURATION_DEFAULT),
                gamma: outer_vars.var_get_float_or_default("gamma", GAMMA_DEFAULT),
            }
        };

        let params = Arc::new(AtomicAdjustParams::new(initial));

        {
            let outer_vars = &mut objects[outer_idx].vars;
            for name in ["contrast", "brightness", "hue", "saturation", "gamma"] {
                outer_vars.var_add_float_callback(name, Arc::clone(&params));
            }
        }

        let extensions = sampler_shader.extensions.as_deref().unwrap_or("");
        let vertex_shaders = [sampler_shader.version.as_str(), VERTEX_SHADER];
        let fragment_shaders = [
            sampler_shader.version.as_str(),
            extensions,
            sampler_shader.precision.as_str(),
            sampler_shader.body.as_str(),
            FRAGMENT_SHADER,
        ];

        let program_id = backend.build_program(&vertex_shaders, &fragment_shaders)?;
        if program_id == 0 {
            Self::unregister_callbacks(&mut objects[outer_idx].vars, &params);
            return Err(VlcError::Generic("failed to build GL shader program".to_string()));
        }

        backend.fetch_sampler_locations(program_id);

        let loc = ShaderLocations {
            vertex_pos: backend.get_attrib_location(program_id, "vertex_pos"),
            tex_coords_in: backend.get_attrib_location(program_id, "tex_coords_in"),
            contrast: backend.get_uniform_location(program_id, "contrast"),
            brightness: backend.get_uniform_location(program_id, "brightness"),
            hue: backend.get_uniform_location(program_id, "hue"),
            saturation: backend.get_uniform_location(program_id, "saturation"),
            gamma: backend.get_uniform_location(program_id, "gamma"),
        };

        if loc.vertex_pos == -1
            || loc.tex_coords_in == -1
            || loc.contrast == -1
            || loc.brightness == -1
            || loc.hue == -1
            || loc.saturation == -1
            || loc.gamma == -1
        {
            backend.delete_program(program_id);
            Self::unregister_callbacks(&mut objects[outer_idx].vars, &params);
            return Err(VlcError::Generic(
                "missing required shader attribute or uniform location".to_string(),
            ));
        }

        let vbo = backend.gen_buffer();

        Ok(Self {
            config: GlFilterConfig {
                filter_planes: false,
                blend: false,
                msaa_level: 0,
            },
            program_id,
            vbo,
            loc,
            params,
            outer_object_index: outer_idx,
        })
    }

    fn unregister_callbacks(vars: &mut VlcObjectVars, params: &Arc<AtomicAdjustParams>) {
        for name in ["contrast", "brightness", "hue", "saturation", "gamma"] {
            vars.var_del_float_callback(name, params);
        }
    }

    /// Port of `Draw` from `gladjust.c`.
    pub fn draw<B: GlBackend>(&self, pic: &GlPicture, backend: &mut B) -> VlcResult<()> {
        backend.use_program(self.program_id);
        backend.sampler_update_and_load(pic);
        backend.bind_array_buffer(self.vbo);

        if pic.mtx_has_changed {
            let mut coords = BASE_QUAD_TEX_COORDS;
            pic.to_tex_coords(&mut coords);
            let data: [f32; 16] = [
                -1.0,  1.0, coords[0], coords[1],
                -1.0, -1.0, coords[2], coords[3],
                 1.0,  1.0, coords[4], coords[5],
                 1.0, -1.0, coords[6], coords[7],
            ];
            backend.buffer_data_static_draw(&data);
        }

        backend.enable_vertex_attrib_array(self.loc.vertex_pos);
        backend.vertex_attrib_pointer_float2(self.loc.vertex_pos, VERTEX_STRIDE_BYTES, 0);

        backend.enable_vertex_attrib_array(self.loc.tex_coords_in);
        backend.vertex_attrib_pointer_float2(
            self.loc.tex_coords_in,
            VERTEX_STRIDE_BYTES,
            TEX_COORDS_OFFSET_BYTES,
        );

        let uniforms = self.params.snapshot().to_uniforms();
        backend.uniform_1f(self.loc.contrast, uniforms.contrast);
        backend.uniform_1f(self.loc.brightness, uniforms.brightness);
        backend.uniform_1f(self.loc.hue, uniforms.hue);
        backend.uniform_1f(self.loc.saturation, uniforms.saturation);
        backend.uniform_1f(self.loc.gamma, uniforms.gamma);

        backend.clear_color_buffer();
        backend.draw_arrays_triangle_strip(0, 4);

        Ok(())
    }

    /// Port of `Close` from `gladjust.c`.
    pub fn close<B: GlBackend>(self, objects: &mut [VlcObjectNode], backend: &mut B) {
        if let Some(outer) = objects.get_mut(self.outer_object_index) {
            Self::unregister_callbacks(&mut outer.vars, &self.params);
        }
        backend.delete_program(self.program_id);
        backend.delete_buffer(self.vbo);
    }
}

/// Port of `OpenVideoFilter` from `gladjust.c`.
///
/// For software chromas (`has_vctx_in == false`), only accepts the OpenGL filter
/// if `"video-filter-opengl"` is enabled; otherwise rejects so the CPU adjust
/// filter can be selected instead. Marks the outer filter with `GLADJUST_OUTER_MARKER`.
pub fn open_video_filter(has_vctx_in: bool, outer_vars: &mut VlcObjectVars) -> VlcResult<()> {
    let use_opengl = outer_vars
        .var_get_bool("video-filter-opengl")
        .unwrap_or(VIDEO_FILTER_OPENGL_DEFAULT);
    if !has_vctx_in && !use_opengl {
        return Err(VlcError::Generic(
            "OpenGL video filter disabled for software chroma".to_string(),
        ));
    }

    outer_vars.var_create(GLADJUST_OUTER_MARKER, VlcValue::Void);
    Ok(())
}

/// GLSL-compatible floating-point `mod(x, y) = x - y * floor(x / y)`.
#[inline]
pub fn glsl_mod(x: f32, y: f32) -> f32 {
    x - y * (x / y).floor()
}

/// Exact pure-Rust CPU equivalent of `rgb_to_hsl` in `FRAGMENT_SHADER`.
pub fn rgb_to_hsl(r: f32, g: f32, b: f32) -> [f32; 3] {
    let mut h = 0.0_f32;
    let mut s = 0.0_f32;
    let cmin = r.min(g).min(b);
    let cmax = r.max(g).max(b);
    let l = (cmin + cmax) * 0.5;
    let diff = cmax - cmin;
    if diff < 0.001 {
        return [h, s, l];
    }
    s = diff / (1.0 - (2.0 * l - 1.0).abs());
    if (cmax - r).abs() == 0.0 {
        h = glsl_mod((g - b) / diff, 6.0);
    } else if (cmax - g).abs() == 0.0 {
        h = 2.0 + (b - r) / diff;
    } else {
        h = 4.0 + (r - g) / diff;
    }
    h *= 60.0;
    [h, s, l]
}

/// Exact pure-Rust CPU equivalent of `hsl_to_rgb` in `FRAGMENT_SHADER`.
pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [f32; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - (glsl_mod(h / 60.0, 2.0) - 1.0).abs());
    let m = l - c * 0.5;

    let res = if h < 60.0 {
        [c, x, 0.0]
    } else if h < 120.0 {
        [x, c, 0.0]
    } else if h < 180.0 {
        [0.0, c, x]
    } else if h < 240.0 {
        [0.0, x, c]
    } else if h < 300.0 {
        [x, 0.0, c]
    } else if h < 360.0 {
        [c, 0.0, x]
    } else {
        [0.0, 0.0, 0.0]
    };

    [res[0] + m, res[1] + m, res[2] + m]
}

/// Exact pure-Rust CPU equivalent of `main()` in `FRAGMENT_SHADER`.
pub fn apply_adjust_rgb(rgb: [f32; 3], uniforms: AdjustUniforms) -> [f32; 3] {
    let hsl = rgb_to_hsl(rgb[0], rgb[1], rgb[2]);
    let adjusted = hsl_to_rgb(
        glsl_mod(hsl[0] - uniforms.hue + 360.0, 360.0),
        (hsl[1] * uniforms.saturation).clamp(0.0, 1.0),
        hsl[2].clamp(0.0, 1.0),
    );
    [
        (uniforms.contrast * adjusted[0] + uniforms.brightness + 0.5 - uniforms.contrast * 0.5)
            .clamp(0.0, 1.0)
            .powf(uniforms.gamma),
        (uniforms.contrast * adjusted[1] + uniforms.brightness + 0.5 - uniforms.contrast * 0.5)
            .clamp(0.0, 1.0)
            .powf(uniforms.gamma),
        (uniforms.contrast * adjusted[2] + uniforms.brightness + 0.5 - uniforms.contrast * 0.5)
            .clamp(0.0, 1.0)
            .powf(uniforms.gamma),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockGlBackend {
        next_id: u32,
        vertex_parts: Vec<String>,
        fragment_parts: Vec<String>,
        vbo_data: Vec<f32>,
        uniforms_set: HashMap<i32, f32>,
        draw_calls: usize,
        deleted_programs: Vec<u32>,
        deleted_buffers: Vec<u32>,
    }

    impl GlBackend for MockGlBackend {
        fn build_program(
            &mut self,
            vertex_shaders: &[&str],
            fragment_shaders: &[&str],
        ) -> VlcResult<u32> {
            self.vertex_parts = vertex_shaders.iter().map(|s| (*s).to_string()).collect();
            self.fragment_parts = fragment_shaders.iter().map(|s| (*s).to_string()).collect();
            self.next_id += 1;
            Ok(self.next_id)
        }

        fn fetch_sampler_locations(&mut self, _program_id: u32) {}

        fn get_attrib_location(&self, _program_id: u32, name: &str) -> i32 {
            match name {
                "vertex_pos" => 1,
                "tex_coords_in" => 2,
                _ => -1,
            }
        }

        fn get_uniform_location(&self, _program_id: u32, name: &str) -> i32 {
            match name {
                "contrast" => 10,
                "brightness" => 11,
                "hue" => 12,
                "saturation" => 13,
                "gamma" => 14,
                _ => -1,
            }
        }

        fn gen_buffer(&mut self) -> u32 {
            self.next_id += 1;
            self.next_id
        }

        fn use_program(&mut self, _program_id: u32) {}
        fn sampler_update_and_load(&mut self, _pic: &GlPicture) {}
        fn bind_array_buffer(&mut self, _buffer_id: u32) {}

        fn buffer_data_static_draw(&mut self, data: &[f32]) {
            self.vbo_data = data.to_vec();
        }

        fn enable_vertex_attrib_array(&mut self, _location: i32) {}
        fn vertex_attrib_pointer_float2(
            &mut self,
            _location: i32,
            _stride_bytes: usize,
            _offset_bytes: usize,
        ) {
        }

        fn uniform_1f(&mut self, location: i32, value: f32) {
            self.uniforms_set.insert(location, value);
        }

        fn clear_color_buffer(&mut self) {}

        fn draw_arrays_triangle_strip(&mut self, _first: i32, _count: i32) {
            self.draw_calls += 1;
        }

        fn delete_program(&mut self, program_id: u32) {
            self.deleted_programs.push(program_id);
        }

        fn delete_buffer(&mut self, buffer_id: u32) {
            self.deleted_buffers.push(buffer_id);
        }
    }

    #[test]
    fn open_draw_callback_and_close_lifecycle() {
        let mut outer = VlcObjectVars::new();
        outer.var_create("video-filter-opengl", VlcValue::Bool(true));
        open_video_filter(false, &mut outer).expect("outer filter should open");

        let mut objects = vec![
            VlcObjectNode {
                vars: outer,
                parent: None,
            },
            VlcObjectNode {
                vars: VlcObjectVars::new(),
                parent: Some(0),
            },
        ];

        let sampler = GlSamplerShader {
            version: "#version 300 es\n".to_string(),
            precision: "precision mediump float;\n".to_string(),
            extensions: None,
            body: "vec4 vlc_texture(vec2 tc) { return vec4(0.0); }\n".to_string(),
        };

        let mut backend = MockGlBackend::default();
        let filter = GlAdjustFilter::open(&mut objects, 1, &sampler, &mut backend)
            .expect("gladjust open must succeed");

        assert!(!filter.config.filter_planes);
        assert!(!filter.config.blend);
        assert_eq!(filter.config.msaa_level, 0);
        assert_eq!(backend.vertex_parts.len(), 2);
        assert_eq!(backend.fragment_parts.len(), 5);

        objects[0].vars.var_set_float("brightness", 1.25).unwrap();
        objects[0].vars.var_set_float("gamma", 2.0).unwrap();

        let pic = GlPicture::default();
        filter.draw(&pic, &mut backend).unwrap();

        assert_eq!(backend.draw_calls, 1);
        assert_eq!(backend.vbo_data.len(), 16);
        assert!((backend.uniforms_set[&11] - 0.25).abs() < 1e-6);
        assert!((backend.uniforms_set[&14] - 0.5).abs() < 1e-6);

        let prog = filter.program_id;
        let vbo = filter.vbo;
        filter.close(&mut objects, &mut backend);
        assert_eq!(backend.deleted_programs, vec![prog]);
        assert_eq!(backend.deleted_buffers, vec![vbo]);
    }

    #[test]
    fn open_video_filter_rejects_sw_chroma_when_disabled() {
        let mut vars = VlcObjectVars::new();
        vars.var_create("video-filter-opengl", VlcValue::Bool(false));
        assert!(open_video_filter(false, &mut vars).is_err());
        assert!(!vars.var_type_exists(GLADJUST_OUTER_MARKER));
        assert!(open_video_filter(true, &mut vars).is_ok());
        assert!(vars.var_type_exists(GLADJUST_OUTER_MARKER));
    }

    #[test]
    fn shader_rgb_hsl_identity_and_hue_shift() {
        let identity = AdjustParams::default().to_uniforms();
        let src = [0.25, 0.75, 0.5];
        let out = apply_adjust_rgb(src, identity);
        for i in 0..3 {
            assert!((out[i] - src[i]).abs() < 1e-5);
        }

        // Shifting hue by -120 degrees maps pure red (0 deg) -> pure green (120 deg).
        let shift = AdjustParams {
            hue: -120.0,
            ..AdjustParams::default()
        }
        .to_uniforms();
        let shifted = apply_adjust_rgb([1.0, 0.0, 0.0], shift);
        assert!(shifted[0].abs() < 1e-5);
        assert!((shifted[1] - 1.0).abs() < 1e-5);
        assert!(shifted[2].abs() < 1e-5);
    }

    #[test]
    fn tex_coords_matrix_transform() {
        let pic = GlPicture {
            mtx_has_changed: true,
            // Flip V: v' = 1.0 - v
            tex_mtx: Some([1.0, 0.0, 0.0, -1.0, 0.0, 1.0]),
        };
        let mut coords = BASE_QUAD_TEX_COORDS;
        pic.to_tex_coords(&mut coords);
        assert_eq!(coords, [0.0, 0.0, 0.0, 1.0, 1.0, 0.0, 1.0, 1.0]);
    }
}
