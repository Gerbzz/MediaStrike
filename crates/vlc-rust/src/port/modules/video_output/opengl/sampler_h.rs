//! Pure-Rust port of `videolan/vlc` header `modules/video_output/opengl/sampler.h`
//! (Private OpenGL sampler creation and destruction API).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/video_output/opengl/sampler.h`
//! - Copyright (C) 2020 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::fmt;

use crate::prelude::*;

/// Standard VLC success status code (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;

/// Standard VLC generic error code (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;

/// Maximum number of planes in a picture (`PICTURE_PLANE_MAX`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// OpenGL enum type (`GLenum`).
pub type GlEnum = u32;

/// OpenGL size type (`GLsizei`).
pub type GlSizei = i32;

/// Standard OpenGL 2D texture target (`GL_TEXTURE_2D`).
pub const GL_TEXTURE_2D: GlEnum = 0x0DE1;

/// OpenGL rectangle texture target (`GL_TEXTURE_RECTANGLE`).
pub const GL_TEXTURE_RECTANGLE: GlEnum = 0x84F5;

/// OpenGL ES external OES texture target (`GL_TEXTURE_EXTERNAL_OES`).
pub const GL_TEXTURE_EXTERNAL_OES: GlEnum = 0x8D65;

/// OpenGL single-channel red format (`GL_RED`).
pub const GL_RED: GlEnum = 0x1903;

/// OpenGL RGBA format (`GL_RGBA`).
pub const GL_RGBA: GlEnum = 0x1908;

/// OpenGL two-channel red-green format (`GL_RG`).
pub const GL_RG: GlEnum = 0x8227;

/// OpenGL integer red format (`GL_RED_INTEGER`).
pub const GL_RED_INTEGER: GlEnum = 0x8D94;

/// OpenGL integer red-green format (`GL_RG_INTEGER`).
pub const GL_RG_INTEGER: GlEnum = 0x8228;

/// OpenGL 8-bit RGBA internal format (`GL_RGBA8`).
pub const GL_RGBA8: GlEnum = 0x8058;

/// Identity 2x3 column-major texture coordinate matrix (`MATRIX2x3_IDENTITY`).
pub const MATRIX2X3_IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// OpenGL API flavor (`vlc_gl_api_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcGlApiType {
    /// Desktop OpenGL.
    #[default]
    OpenGl,
    /// OpenGL ES 2.0 / 3.x.
    OpenGlEs2,
}

/// Picture orientation (`enum video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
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

/// Video color space (`enum video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoColorSpace {
    #[default]
    Undef = 0,
    Bt601 = 1,
    Bt709 = 2,
    Bt2020 = 3,
}

/// Video color range (`enum video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoColorRange {
    #[default]
    Undef = 0,
    Full = 1,
    Limited = 2,
}

/// Video color primaries (`enum video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoColorPrimaries {
    #[default]
    Undef = 0,
    Bt601_525 = 1,
    Bt601_625 = 2,
    Bt709 = 3,
    Bt2020 = 4,
    DciP3 = 5,
    Fcc1953 = 6,
}

/// Video transfer function (`enum video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoTransferFunc {
    #[default]
    Undef = 0,
    Linear = 1,
    Srgb = 2,
    Bt470Bg = 3,
    Bt470M = 4,
    Bt709 = 5,
    SmpteSt2084 = 6,
    Smpte240 = 7,
    Hlg = 8,
}

/// Video chroma sample location (`enum video_chroma_location_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoChromaLocation {
    #[default]
    Undef = 0,
    Left = 1,
    Center = 2,
    TopLeft = 3,
    TopCenter = 4,
    BottomLeft = 5,
    BottomCenter = 6,
}

/// Minimal pure-Rust video format descriptor (`video_format_t`) used by [`VlcGlFormat`]
/// and [`VlcGlSampler`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub orientation: VideoOrientation,
    pub space: VideoColorSpace,
    pub range: VideoColorRange,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub chroma_location: VideoChromaLocation,
    /// True when `p_palette` is non-null in C (`sampler_loader.c` rejects paletted formats).
    pub has_palette: bool,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::from_bytes(*b"RGBA"),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar: VlcRational::new(1, 1),
            orientation: VideoOrientation::TopLeft,
            space: VideoColorSpace::Undef,
            range: VideoColorRange::Undef,
            primaries: VideoColorPrimaries::Undef,
            transfer: VideoTransferFunc::Undef,
            chroma_location: VideoChromaLocation::Undef,
            has_palette: false,
        }
    }
}

/// Format of an OpenGL picture (`struct vlc_gl_format` from `picture.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcGlFormat {
    pub fmt: VideoFormat,
    pub tex_target: GlEnum,
    pub tex_count: usize,
    pub tex_widths: [GlSizei; PICTURE_PLANE_MAX],
    pub tex_heights: [GlSizei; PICTURE_PLANE_MAX],
    pub formats: [GlEnum; PICTURE_PLANE_MAX],
    pub half_float: bool,
}

impl Default for VlcGlFormat {
    fn default() -> Self {
        Self {
            fmt: VideoFormat::default(),
            tex_target: GL_TEXTURE_2D,
            tex_count: 1,
            tex_widths: [0; PICTURE_PLANE_MAX],
            tex_heights: [0; PICTURE_PLANE_MAX],
            formats: [GL_RGBA; PICTURE_PLANE_MAX],
            half_float: false,
        }
    }
}

impl VlcGlFormat {
    /// Validates that the OpenGL format satisfies `vlc_gl_sampler_New` invariants.
    pub fn validate(&self) -> VlcResult<()> {
        if self.fmt.has_palette {
            return Err(VlcError::Unsupported(
                "paletted video formats are not supported by OpenGL sampler".to_string(),
            ));
        }
        if self.tex_count == 0 || self.tex_count > PICTURE_PLANE_MAX {
            return Err(VlcError::InvalidArg(format!(
                "invalid OpenGL texture plane count {} (expected 1..={})",
                self.tex_count, PICTURE_PLANE_MAX
            )));
        }
        Ok(())
    }
}

/// OpenGL context descriptor (`struct vlc_gl_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcGlContext {
    pub api_type: VlcGlApiType,
    pub glsl_version: i32,
    pub supports_sampler3d: bool,
    pub sampler_name: Option<String>,
}

impl Default for VlcGlContext {
    fn default() -> Self {
        Self {
            api_type: VlcGlApiType::OpenGl,
            glsl_version: 120,
            supports_sampler3d: false,
            sampler_name: None,
        }
    }
}

/// An OpenGL picture state (`struct vlc_gl_picture` from `vlc_opengl_picture.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlPicture {
    /// Texture handles for each plane.
    pub textures: [u32; PICTURE_PLANE_MAX],
    /// Column-major 2x3 transform matrix `[a, d, b, e, c, f]` mapping picture
    /// coordinates to texture coordinates.
    pub mtx: [f32; 6],
    /// Indicates whether `mtx` changed since the previous picture.
    pub mtx_has_changed: bool,
}

impl Default for VlcGlPicture {
    fn default() -> Self {
        Self {
            textures: [0; PICTURE_PLANE_MAX],
            mtx: MATRIX2X3_IDENTITY,
            mtx_has_changed: true,
        }
    }
}

impl VlcGlPicture {
    /// Converts `(x, y)` picture coordinates to texture coordinates (`vlc_gl_picture_ToTexCoords`).
    pub fn to_tex_coords(&self, pic_coords: &[[f32; 2]]) -> Vec<[f32; 2]> {
        let m = &self.mtx;
        pic_coords
            .iter()
            .map(|&[x, y]| [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]])
            .collect()
    }
}

/// GLSL shader fragments generated by a sampler (`vlc_gl_sampler::shader`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcGlSamplerShader {
    /// Version header appropriate for this shader (e.g. `#version 300 es\n`).
    pub version: Option<String>,
    /// Precision preamble appropriate for this shader.
    pub precision: Option<String>,
    /// Optional OpenGL extension declarations injected after `version`.
    pub extensions: Option<String>,
    /// Fragment shader code defining `vec4 vlc_texture(vec2 coords)`.
    pub body: Option<String>,
}

/// Public state fields of `struct vlc_gl_sampler`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlSamplerState {
    /// OpenGL context.
    pub gl: VlcGlContext,
    /// Input video format.
    pub fmt_in: VideoFormat,
    /// Number of texture planes.
    pub tex_count: usize,
    /// Per-plane texture widths.
    pub tex_widths: [GlSizei; PICTURE_PLANE_MAX],
    /// Per-plane texture heights.
    pub tex_heights: [GlSizei; PICTURE_PLANE_MAX],
    /// GL texture target (e.g. `GL_TEXTURE_2D`).
    pub tex_target: GlEnum,
    /// Per-plane GL format (`GLenum` values).
    pub formats: [GlEnum; PICTURE_PLANE_MAX],
    /// Whether textures use half-float storage.
    pub half_float: bool,
    /// Whether `vlc_texture()` exposes one plane at a time.
    pub expose_planes: bool,
    /// Column-major 2x3 matrix converting picture coordinates to texture coordinates.
    pub pic_to_tex_matrix: Option<[f32; 6]>,
    /// Generated GLSL shader snippets.
    pub shader: VlcGlSamplerShader,
    /// Loaded sampler module name.
    pub module_name: String,
}

/// Sampler operations table (`struct vlc_gl_sampler_ops`).
pub trait VlcGlSamplerOps {
    /// Fetch uniform/attribute locations after program link (`fetch_locations`).
    fn fetch_locations(&mut self, state: &mut VlcGlSamplerState, program: u32);

    /// Load uniform values before drawing (`load`).
    fn load(&mut self, state: &mut VlcGlSamplerState);

    /// Update the sampler with the current OpenGL picture (`update`).
    fn update(&mut self, state: &mut VlcGlSamplerState, picture: &VlcGlPicture) -> VlcResult<()>;

    /// Select the active plane when `expose_planes` is enabled (`select_plane`).
    fn select_plane(&mut self, state: &mut VlcGlSamplerState, plane: u32);

    /// Release sampler implementation resources (`close`).
    fn close(&mut self, state: &mut VlcGlSamplerState);
}

/// Activation callback signature (`vlc_gl_sampler_open_fn`).
pub type VlcGlSamplerOpenFn =
    fn(state: &mut VlcGlSamplerState, expose_planes: bool) -> VlcResult<Box<dyn VlcGlSamplerOps>>;

/// OpenGL sampler handle (`struct vlc_gl_sampler`).
pub struct VlcGlSampler {
    pub state: VlcGlSamplerState,
    ops: Option<Box<dyn VlcGlSamplerOps>>,
    closed: bool,
}

impl fmt::Debug for VlcGlSampler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcGlSampler")
            .field("state", &self.state)
            .field("has_ops", &self.ops.is_some())
            .field("closed", &self.closed)
            .finish()
    }
}

impl Drop for VlcGlSampler {
    fn drop(&mut self) {
        if !self.closed {
            self.release_inner();
        }
    }
}

impl VlcGlSampler {
    fn release_inner(&mut self) {
        if let Some(mut ops) = self.ops.take() {
            ops.close(&mut self.state);
        }
        self.state.shader.precision = None;
        self.state.shader.extensions = None;
        self.state.shader.body = None;
        self.state.shader.version = None;
        self.state.pic_to_tex_matrix = None;
        self.closed = true;
    }

    /// Calls `ops.fetch_locations` (`vlc_gl_sampler_FetchLocations`).
    pub fn fetch_locations(&mut self, program: u32) {
        if let Some(ops) = self.ops.as_mut() {
            ops.fetch_locations(&mut self.state, program);
        }
    }

    /// Calls `ops.load` (`vlc_gl_sampler_Load`).
    pub fn load(&mut self) {
        if let Some(ops) = self.ops.as_mut() {
            ops.load(&mut self.state);
        }
    }

    /// Calls `ops.update` (`vlc_gl_sampler_Update`).
    pub fn update(&mut self, picture: &VlcGlPicture) -> VlcResult<()> {
        match self.ops.as_mut() {
            Some(ops) => ops.update(&mut self.state, picture),
            None => Err(VlcError::Generic("sampler has no active ops".to_string())),
        }
    }

    /// Calls `ops.select_plane` (`vlc_gl_sampler_SelectPlane`).
    pub fn select_plane(&mut self, plane: u32) {
        if let Some(ops) = self.ops.as_mut() {
            ops.select_plane(&mut self.state, plane);
        }
    }

    /// Returns `true` if `vlc_gl_sampler_Delete` (or drop cleanup) has run.
    pub fn is_closed(&self) -> bool {
        self.closed
    }
}

/// Built-in default sampler ops mirroring `modules/video_output/opengl/sampler.c`.
#[derive(Debug, Clone)]
pub struct BuiltinSamplerOps {
    pub program: Option<u32>,
    pub selected_plane: u32,
    pub load_count: u64,
    pub last_pic: VlcGlPicture,
}

impl BuiltinSamplerOps {
    pub fn open(
        state: &mut VlcGlSamplerState,
        expose_planes: bool,
    ) -> VlcResult<Box<dyn VlcGlSamplerOps>> {
        let unsigned_sampler = matches!(state.formats[0], GL_RED_INTEGER | GL_RG_INTEGER);

        match state.gl.api_type {
            VlcGlApiType::OpenGlEs2 => {
                let mut precision = String::from(
                    "precision highp float;\nprecision highp sampler2D;\n",
                );
                if state.gl.supports_sampler3d {
                    precision.push_str("precision highp sampler3D;\n");
                }
                if unsigned_sampler {
                    precision.push_str("precision highp usampler2D;\n");
                }
                state.shader.precision = Some(precision);
                let version = if state.gl.glsl_version >= 300 {
                    "#version 300 es\n"
                } else {
                    "#version 100\n"
                };
                state.shader.version = Some(version.to_string());
            }
            VlcGlApiType::OpenGl => {
                state.shader.precision = Some("// no precision\n".to_string());
                let clamped = state.gl.glsl_version.clamp(110, 410);
                state.shader.version = Some(format!("#version {clamped}\n"));
            }
        }

        state.shader.extensions = match state.tex_target {
            GL_TEXTURE_EXTERNAL_OES => {
                Some("#extension GL_OES_EGL_image_external : require\n".to_string())
            }
            GL_TEXTURE_RECTANGLE => {
                Some("#extension GL_ARB_texture_rectangle : require\n".to_string())
            }
            _ => None,
        };

        let sampler_type = match state.tex_target {
            GL_TEXTURE_EXTERNAL_OES => "samplerExternalOES",
            GL_TEXTURE_RECTANGLE => "sampler2DRect",
            _ if unsigned_sampler => "usampler2D",
            _ => "sampler2D",
        };
        let lookup_fn = if state.gl.api_type == VlcGlApiType::OpenGlEs2
            && state.gl.glsl_version >= 300
        {
            "texture"
        } else {
            "texture2D"
        };

        let mut body = String::new();
        for idx in 0..state.tex_count {
            body.push_str(&format!("uniform {sampler_type} Texture{idx};\n"));
        }
        if expose_planes {
            body.push_str(&format!(
                "uniform int CurrentPlane;\n\
                 vec4 vlc_texture(vec2 coords) {{\n\
                     return vec4({lookup_fn}(Texture0, coords).rgb, 1.0);\n\
                 }}\n"
            ));
        } else {
            body.push_str(&format!(
                "vec4 vlc_texture(vec2 coords) {{\n\
                     return {lookup_fn}(Texture0, coords);\n\
                 }}\n"
            ));
        }
        state.shader.body = Some(body);
        state.pic_to_tex_matrix = Some(MATRIX2X3_IDENTITY);

        Ok(Box::new(Self {
            program: None,
            selected_plane: 0,
            load_count: 0,
            last_pic: VlcGlPicture::default(),
        }))
    }
}

impl VlcGlSamplerOps for BuiltinSamplerOps {
    fn fetch_locations(&mut self, _state: &mut VlcGlSamplerState, program: u32) {
        self.program = Some(program);
    }

    fn load(&mut self, _state: &mut VlcGlSamplerState) {
        self.load_count = self.load_count.saturating_add(1);
    }

    fn update(&mut self, state: &mut VlcGlSamplerState, picture: &VlcGlPicture) -> VlcResult<()> {
        self.last_pic = picture.clone();
        state.pic_to_tex_matrix = Some(picture.mtx);
        Ok(())
    }

    fn select_plane(&mut self, state: &mut VlcGlSamplerState, plane: u32) {
        if (plane as usize) < state.tex_count {
            self.selected_plane = plane;
        }
    }

    fn close(&mut self, state: &mut VlcGlSamplerState) {
        self.program = None;
        state.pic_to_tex_matrix = None;
    }
}

/// Creates a new OpenGL sampler (`vlc_gl_sampler_New` in `modules/video_output/opengl/sampler.h`).
///
/// Populates the sampler's input format and plane geometry from `glfmt`, activates
/// the built-in sampler implementation (or fails cleanly on invalid/paletted formats),
/// and returns the initialized [`VlcGlSampler`].
#[allow(non_snake_case)]
pub fn vlc_gl_sampler_New(
    gl: &VlcGlContext,
    glfmt: &VlcGlFormat,
    expose_planes: bool,
) -> VlcResult<VlcGlSampler> {
    vlc_gl_sampler_NewWithActivator(gl, glfmt, expose_planes, BuiltinSamplerOps::open)
}

/// Creates a new OpenGL sampler using an explicit sampler module activation callback.
#[allow(non_snake_case)]
pub fn vlc_gl_sampler_NewWithActivator(
    gl: &VlcGlContext,
    glfmt: &VlcGlFormat,
    expose_planes: bool,
    activate: VlcGlSamplerOpenFn,
) -> VlcResult<VlcGlSampler> {
    glfmt.validate()?;

    let mut tex_widths = [0; PICTURE_PLANE_MAX];
    let mut tex_heights = [0; PICTURE_PLANE_MAX];
    let mut formats = [0; PICTURE_PLANE_MAX];
    for i in 0..glfmt.tex_count {
        tex_widths[i] = glfmt.tex_widths[i];
        tex_heights[i] = glfmt.tex_heights[i];
        formats[i] = glfmt.formats[i];
    }

    let module_name = gl
        .sampler_name
        .clone()
        .unwrap_or_else(|| "glsampler".to_string());

    let mut state = VlcGlSamplerState {
        gl: gl.clone(),
        fmt_in: glfmt.fmt.clone(),
        tex_count: glfmt.tex_count,
        tex_widths,
        tex_heights,
        tex_target: glfmt.tex_target,
        formats,
        half_float: glfmt.half_float,
        expose_planes,
        pic_to_tex_matrix: None,
        shader: VlcGlSamplerShader::default(),
        module_name,
    };

    let ops = activate(&mut state, expose_planes)?;

    Ok(VlcGlSampler {
        state,
        ops: Some(ops),
        closed: false,
    })
}

/// Deletes an OpenGL sampler (`vlc_gl_sampler_Delete` in `modules/video_output/opengl/sampler.h`).
///
/// Invokes `ops.close()` if present, releases shader source strings, and drops the sampler.
#[allow(non_snake_case)]
pub fn vlc_gl_sampler_Delete(mut sampler: VlcGlSampler) {
    sampler.release_inner();
}

/// Convenience wrapper matching `vlc_gl_sampler_FetchLocations`.
#[allow(non_snake_case)]
pub fn vlc_gl_sampler_FetchLocations(sampler: &mut VlcGlSampler, program: u32) {
    sampler.fetch_locations(program);
}

/// Convenience wrapper matching `vlc_gl_sampler_Load`.
#[allow(non_snake_case)]
pub fn vlc_gl_sampler_Load(sampler: &mut VlcGlSampler) {
    sampler.load();
}

/// Convenience wrapper matching `vlc_gl_sampler_Update`.
#[allow(non_snake_case)]
pub fn vlc_gl_sampler_Update(
    sampler: &mut VlcGlSampler,
    picture: &VlcGlPicture,
) -> VlcResult<()> {
    sampler.update(picture)
}

/// Convenience wrapper matching `vlc_gl_sampler_SelectPlane`.
#[allow(non_snake_case)]
pub fn vlc_gl_sampler_SelectPlane(sampler: &mut VlcGlSampler, plane: u32) {
    sampler.select_plane(plane);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn test_sampler_new_and_delete_populates_format_fields() {
        let gl = VlcGlContext {
            api_type: VlcGlApiType::OpenGl,
            glsl_version: 330,
            supports_sampler3d: true,
            sampler_name: None,
        };
        let mut glfmt = VlcGlFormat {
            fmt: VideoFormat {
                chroma: VlcFourcc::from_bytes(*b"I420"),
                width: 1920,
                height: 1080,
                visible_width: 1920,
                visible_height: 1080,
                ..VideoFormat::default()
            },
            tex_target: GL_TEXTURE_2D,
            tex_count: 3,
            half_float: false,
            ..VlcGlFormat::default()
        };
        glfmt.tex_widths[..3].copy_from_slice(&[1920, 960, 960]);
        glfmt.tex_heights[..3].copy_from_slice(&[1080, 540, 540]);
        glfmt.formats[..3].copy_from_slice(&[GL_RED, GL_RED, GL_RED]);

        let sampler = vlc_gl_sampler_New(&gl, &glfmt, false).expect("sampler creation succeeds");
        assert_eq!(sampler.state.tex_count, 3);
        assert_eq!(sampler.state.tex_widths[..3], [1920, 960, 960]);
        assert_eq!(sampler.state.tex_heights[..3], [1080, 540, 540]);
        assert_eq!(sampler.state.formats[..3], [GL_RED, GL_RED, GL_RED]);
        assert_eq!(sampler.state.shader.version.as_deref(), Some("#version 330\n"));
        assert!(sampler
            .state
            .shader
            .body
            .as_deref()
            .unwrap()
            .contains("vlc_texture"));
        assert_eq!(sampler.state.pic_to_tex_matrix, Some(MATRIX2X3_IDENTITY));

        vlc_gl_sampler_Delete(sampler);
    }

    #[test]
    fn test_sampler_new_rejects_palette_and_invalid_plane_count() {
        let gl = VlcGlContext::default();

        let mut paletted = VlcGlFormat::default();
        paletted.fmt.has_palette = true;
        assert!(matches!(
            vlc_gl_sampler_New(&gl, &paletted, false),
            Err(VlcError::Unsupported(_))
        ));

        let zero_planes = VlcGlFormat {
            tex_count: 0,
            ..VlcGlFormat::default()
        };
        assert!(matches!(
            vlc_gl_sampler_New(&gl, &zero_planes, false),
            Err(VlcError::InvalidArg(_))
        ));

        let too_many_planes = VlcGlFormat {
            tex_count: PICTURE_PLANE_MAX + 1,
            ..VlcGlFormat::default()
        };
        assert!(matches!(
            vlc_gl_sampler_New(&gl, &too_many_planes, false),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_sampler_lifecycle_ops_and_tex_coord_transform() {
        let gl = VlcGlContext::default();
        let mut glfmt = VlcGlFormat {
            tex_count: 2,
            ..VlcGlFormat::default()
        };
        glfmt.tex_widths[..2].copy_from_slice(&[640, 320]);
        glfmt.tex_heights[..2].copy_from_slice(&[480, 240]);
        glfmt.formats[..2].copy_from_slice(&[GL_RED, GL_RG]);

        let mut sampler = vlc_gl_sampler_New(&gl, &glfmt, true).expect("sampler creation succeeds");
        vlc_gl_sampler_FetchLocations(&mut sampler, 42);
        vlc_gl_sampler_SelectPlane(&mut sampler, 1);
        vlc_gl_sampler_Load(&mut sampler);

        let pic = VlcGlPicture {
            textures: [10, 11, 0, 0, 0],
            mtx: [0.5, 0.0, 0.0, -0.5, 0.25, 0.75],
            mtx_has_changed: true,
        };
        vlc_gl_sampler_Update(&mut sampler, &pic).expect("update succeeds");
        assert_eq!(sampler.state.pic_to_tex_matrix, Some(pic.mtx));

        let coords = pic.to_tex_coords(&[[0.0, 0.0], [1.0, 1.0]]);
        assert!((coords[0][0] - 0.25).abs() < 1e-6);
        assert!((coords[0][1] - 0.75).abs() < 1e-6);
        assert!((coords[1][0] - 0.75).abs() < 1e-6);
        assert!((coords[1][1] - 0.25).abs() < 1e-6);

        vlc_gl_sampler_Delete(sampler);
    }

    #[test]
    fn test_sampler_gles_integer_format_and_custom_close_hook() {
        static CLOSED_FLAG: AtomicBool = AtomicBool::new(false);
        CLOSED_FLAG.store(false, Ordering::SeqCst);

        struct MockOps;

        impl VlcGlSamplerOps for MockOps {
            fn fetch_locations(&mut self, _state: &mut VlcGlSamplerState, _program: u32) {}
            fn load(&mut self, _state: &mut VlcGlSamplerState) {}
            fn update(
                &mut self,
                state: &mut VlcGlSamplerState,
                picture: &VlcGlPicture,
            ) -> VlcResult<()> {
                state.pic_to_tex_matrix = Some(picture.mtx);
                Ok(())
            }
            fn select_plane(&mut self, _state: &mut VlcGlSamplerState, _plane: u32) {}
            fn close(&mut self, state: &mut VlcGlSamplerState) {
                CLOSED_FLAG.store(true, Ordering::SeqCst);
                state.pic_to_tex_matrix = None;
            }
        }

        fn custom_open(
            state: &mut VlcGlSamplerState,
            _expose_planes: bool,
        ) -> VlcResult<Box<dyn VlcGlSamplerOps>> {
            state.shader.version = Some("#version 300 es\n".to_string());
            state.shader.body = Some("vec4 vlc_texture(vec2 c) { return vec4(0.0); }\n".to_string());
            Ok(Box::new(MockOps))
        }

        let gl = VlcGlContext {
            api_type: VlcGlApiType::OpenGlEs2,
            glsl_version: 300,
            supports_sampler3d: true,
            sampler_name: Some("custom_sampler".to_string()),
        };
        let mut glfmt = VlcGlFormat {
            tex_target: GL_TEXTURE_EXTERNAL_OES,
            tex_count: 1,
            ..VlcGlFormat::default()
        };
        glfmt.formats[0] = GL_RED_INTEGER;

        // First verify built-in ES2 + GL_RED_INTEGER preamble generation.
        let builtin = vlc_gl_sampler_New(&gl, &glfmt, false).expect("builtin ES sampler succeeds");
        assert_eq!(builtin.state.shader.version.as_deref(), Some("#version 300 es\n"));
        let prec = builtin.state.shader.precision.as_deref().unwrap();
        assert!(prec.contains("precision highp sampler3D;"));
        assert!(prec.contains("precision highp usampler2D;"));
        assert!(builtin
            .state
            .shader
            .extensions
            .as_deref()
            .unwrap()
            .contains("GL_OES_EGL_image_external"));
        vlc_gl_sampler_Delete(builtin);

        // Then verify custom activator close hook fires on vlc_gl_sampler_Delete.
        let custom = vlc_gl_sampler_NewWithActivator(&gl, &glfmt, false, custom_open)
            .expect("custom sampler succeeds");
        assert_eq!(custom.state.module_name, "custom_sampler");
        assert!(!CLOSED_FLAG.load(Ordering::SeqCst));
        vlc_gl_sampler_Delete(custom);
        assert!(CLOSED_FLAG.load(Ordering::SeqCst));
    }
}
