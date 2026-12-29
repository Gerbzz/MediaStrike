//! Pure-Rust port of `videolan/vlc` `include/vlc_opengl_sampler.h` (VLC OpenGL sampler API).
//!
//! Upstream provenance:
//! - Source: `include/vlc_opengl_sampler.h` from `videolan/vlc`
//! - Copyright (C) 2020-2026 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GPL-2.0-or-later.
//!
//! The purpose of an OpenGL sampler is to provide pixel values of a VLC input
//! picture stored in any format. Concretely, a GLSL function:
//!
//! ```glsl
//! vec4 vlc_texture(vec2 coords)
//! ```
//!
//! returns the RGBA values for the given coordinates, abstracting the input
//! picture planes, chroma conversion, transfer functions, and color space
//! mapping from the filter.

use std::any::Any;
use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// Maximum number of planes for a picture (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Identity 2x3 picture-to-texture coordinate matrix in column-major order:
/// `[a, d, b, e, c, f]` representing:
/// ```text
/// / 1 0 0 \
/// \ 0 1 0 /
/// ```
pub const IDENTITY_PIC_TO_TEX_MATRIX: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal = 0,
    Flipped,
    Rotated90,
    Rotated180,
    Rotated270,
    Transposed,
    AntiTransposed,
}

/// Video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef = 0,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
    Fcc1953,
}

/// Video transfer functions (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef = 0,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Smpte240,
    Hlg,
}

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef = 0,
    Bt601,
    Bt709,
    Bt2020,
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef = 0,
    Full,
    Limited,
}

/// Video chroma location (`video_chroma_location_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoChromaLocation {
    #[default]
    Undef = 0,
    Left,
    Center,
    TopLeft,
    TopCenter,
    BottomLeft,
    BottomCenter,
}

/// Self-contained representation of `video_format_t` for sampler input format description.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    /// Picture chroma (`i_chroma`).
    pub chroma: VlcFourcc,
    /// Picture width (`i_width`).
    pub width: u32,
    /// Picture height (`i_height`).
    pub height: u32,
    /// Start X offset of visible area (`i_x_offset`).
    pub x_offset: u32,
    /// Start Y offset of visible area (`i_y_offset`).
    pub y_offset: u32,
    /// Width of visible area (`i_visible_width`).
    pub visible_width: u32,
    /// Height of visible area (`i_visible_height`).
    pub visible_height: u32,
    /// Sample aspect ratio numerator (`i_sar_num`).
    pub sar_num: u32,
    /// Sample aspect ratio denominator (`i_sar_den`).
    pub sar_den: u32,
    /// Frame rate numerator (`i_frame_rate`).
    pub frame_rate: u32,
    /// Frame rate denominator (`i_frame_rate_base`).
    pub frame_rate_base: u32,
    /// Picture orientation.
    pub orientation: VideoOrientation,
    /// Color primaries.
    pub primaries: VideoColorPrimaries,
    /// Transfer function.
    pub transfer: VideoTransferFunc,
    /// YCbCr color space.
    pub space: VideoColorSpace,
    /// Color range (full vs limited).
    pub color_range: VideoColorRange,
    /// YCbCr chroma location.
    pub chroma_location: VideoChromaLocation,
}

impl VideoFormat {
    /// Initialize a `VideoFormat` with the given chroma (`video_format_Init`).
    pub fn new(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            sar_num: 1,
            sar_den: 1,
            ..Self::default()
        }
    }
}

/// OpenGL context metadata mirroring `struct vlc_gl_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcGlContext {
    /// Context identifier or backend name (e.g. `"opengl"`, `"opengles2"`).
    pub name: String,
    /// Whether this context uses OpenGL ES rather than desktop OpenGL.
    pub is_gles: bool,
    /// GL major version.
    pub version_major: u16,
    /// GL minor version.
    pub version_minor: u16,
}

/// An OpenGL picture state, with textures and a coordinate transformation matrix
/// (`struct vlc_gl_picture`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlPicture {
    /// Texture handles for each plane.
    pub textures: [u32; PICTURE_PLANE_MAX],
    /// Matrix to convert from 2D picture coordinates to texture coordinates,
    /// stored in column-major order: `[a, d, b, e, c, f]`.
    pub mtx: [f32; 6],
    /// Indicates if the coordinate transform has changed due to the last picture.
    pub mtx_has_changed: bool,
}

impl Default for VlcGlPicture {
    fn default() -> Self {
        Self {
            textures: [0; PICTURE_PLANE_MAX],
            mtx: IDENTITY_PIC_TO_TEX_MATRIX,
            mtx_has_changed: true,
        }
    }
}

impl VlcGlPicture {
    /// Convert a slice of picture coordinates `(x, y)` to texture coordinates
    /// using this picture's transformation matrix (`vlc_gl_picture_ToTexCoords`).
    pub fn to_tex_coords(&self, pic_coords: &[[f32; 2]]) -> Vec<[f32; 2]> {
        pic_coords
            .iter()
            .map(|&coord| transform_pic_to_tex(&self.mtx, coord))
            .collect()
    }
}

/// Multiply a 2x3 column-major matrix `[a, d, b, e, c, f]` by 2D picture
/// coordinates `[x, y]`.
#[inline]
pub fn transform_pic_to_tex(mtx: &[f32; 6], pic_coords: [f32; 2]) -> [f32; 2] {
    let x = pic_coords[0];
    let y = pic_coords[1];
    [
        mtx[0] * x + mtx[2] * y + mtx[4],
        mtx[1] * x + mtx[3] * y + mtx[5],
    ]
}

/// Fragment shader code fragments generated by a `VlcGlSampler`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcGlSamplerShader {
    /// Version header appropriate for this shader (e.g. `"#version 150\n"`).
    pub version: String,
    /// Precision preamble appropriate for this shader.
    pub precision: String,
    /// Piece of fragment shader code declaring OpenGL extensions.
    ///
    /// Initialized by the sampler; `None` if no extensions are required.
    /// If `Some`, users of this sampler must inject this code into their
    /// fragment shader immediately after the `"version"` line.
    pub extensions: Option<String>,
    /// Piece of fragment shader code providing the GLSL function
    /// `vec4 vlc_texture(vec2 coords)`.
    ///
    /// Users of this sampler should inject this code into their fragment
    /// shader before any call to `vlc_texture()`.
    pub body: String,
}

impl VlcGlSamplerShader {
    /// Assemble the shader preamble in the required GLSL injection order:
    /// `version`, optional `extensions`, `precision`, and `body`.
    pub fn assemble_preamble(&self) -> String {
        let mut out = String::new();
        out.push_str(&self.version);
        if let Some(ext) = &self.extensions {
            out.push_str(ext);
        }
        out.push_str(&self.precision);
        out.push_str(&self.body);
        out
    }
}

/// Public state fields of an OpenGL sampler (`struct vlc_gl_sampler`).
///
/// Separated from `ops` so that `VlcGlSamplerOps` implementations can borrow and
/// mutate the sampler state cleanly without violating Rust's aliasing rules.
#[derive(Debug)]
pub struct VlcGlSamplerState {
    /// Object label / identifier (`vlc_object_t obj`).
    pub obj_name: String,
    /// Loaded module name (`module_t *module`), if any.
    pub module_name: Option<String>,
    /// OpenGL context (`struct vlc_gl_t *gl`).
    pub gl: Option<VlcGlContext>,
    /// Input video format (`video_format_t fmt_in`).
    pub fmt_in: VideoFormat,
    /// Number of texture planes (`unsigned tex_count`).
    pub tex_count: u32,
    /// Per-plane texture widths (`int32_t tex_widths[PICTURE_PLANE_MAX]`).
    pub tex_widths: [i32; PICTURE_PLANE_MAX],
    /// Per-plane texture heights (`int32_t tex_heights[PICTURE_PLANE_MAX]`).
    pub tex_heights: [i32; PICTURE_PLANE_MAX],
    /// GL texture target, e.g. `GL_TEXTURE_2D` (`0x0DE1`).
    pub tex_target: u32,
    /// Per-plane GL format (`GLenum` values).
    pub formats: [u32; PICTURE_PLANE_MAX],
    /// Whether textures use half-float storage.
    pub half_float: bool,
    /// Matrix to convert from picture coordinates to texture coordinates.
    ///
    /// Stored as 2x3 column-major `[a, d, b, e, c, f]`.
    /// `None` before the first picture is available, and may change on every
    /// picture.
    pub pic_to_tex_matrix: Option<[f32; 6]>,
    /// Generated GLSL shader components.
    pub shader: VlcGlSamplerShader,
    /// Private data for the sampler implementation (`void *sys`).
    pub sys: Option<Box<dyn Any + Send + Sync>>,
}

impl Default for VlcGlSamplerState {
    fn default() -> Self {
        Self {
            obj_name: "opengl sampler".to_owned(),
            module_name: None,
            gl: None,
            fmt_in: VideoFormat::default(),
            tex_count: 0,
            tex_widths: [0; PICTURE_PLANE_MAX],
            tex_heights: [0; PICTURE_PLANE_MAX],
            tex_target: 0,
            formats: [0; PICTURE_PLANE_MAX],
            half_float: false,
            pic_to_tex_matrix: None,
            shader: VlcGlSamplerShader::default(),
            sys: None,
        }
    }
}

/// Operations vtable for an OpenGL sampler implementation (`struct vlc_gl_sampler_ops`).
pub trait VlcGlSamplerOps {
    /// Callback to fetch locations of uniform or attribute variables.
    ///
    /// Called one time after the GL program is linked.
    fn fetch_locations(&mut self, sampler: &mut VlcGlSamplerState, program: u32);

    /// Callback to load sampler data (e.g. uniform variable values).
    fn load(&mut self, sampler: &mut VlcGlSamplerState);

    /// Update the input picture.
    fn update(&mut self, sampler: &mut VlcGlSamplerState, picture: &VlcGlPicture) -> VlcResult<()>;

    /// Select the plane to expose via `vlc_texture()` when planes are exposed
    /// separately (for plane filters).
    fn select_plane(&mut self, sampler: &mut VlcGlSamplerState, plane: u32);

    /// Close the sampler, releasing resources.
    fn close(&mut self, _sampler: &mut VlcGlSamplerState) {}
}

/// OpenGL sampler (`struct vlc_gl_sampler`).
///
/// Generates GLSL code for sampling input textures and handles chroma
/// conversion, transfer functions, and color space mapping.
pub struct VlcGlSampler {
    /// Public sampler state fields.
    pub state: VlcGlSamplerState,
    /// Operations implementation (`const struct vlc_gl_sampler_ops *ops`).
    ops: Option<Box<dyn VlcGlSamplerOps>>,
    closed: bool,
}

impl Default for VlcGlSampler {
    fn default() -> Self {
        Self::new(VideoFormat::default())
    }
}

impl Deref for VlcGlSampler {
    type Target = VlcGlSamplerState;

    fn deref(&self) -> &Self::Target {
        &self.state
    }
}

impl DerefMut for VlcGlSampler {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.state
    }
}

impl Drop for VlcGlSampler {
    fn drop(&mut self) {
        if !self.closed {
            if let Some(mut ops) = self.ops.take() {
                ops.close(&mut self.state);
            }
            self.closed = true;
        }
    }
}

impl VlcGlSampler {
    /// Create a new sampler initialized with an input `VideoFormat`.
    pub fn new(fmt_in: VideoFormat) -> Self {
        Self {
            state: VlcGlSamplerState {
                fmt_in,
                ..VlcGlSamplerState::default()
            },
            ops: None,
            closed: false,
        }
    }

    /// Attach or replace the sampler operations implementation.
    pub fn set_ops(&mut self, ops: Box<dyn VlcGlSamplerOps>) {
        self.ops = Some(ops);
        self.closed = false;
    }

    /// Return `true` if the sampler has an active operations table attached.
    pub fn has_ops(&self) -> bool {
        self.ops.is_some() && !self.closed
    }

    /// Fetch uniform/attribute locations on the linked GL program (`vlc_gl_sampler_FetchLocations`).
    pub fn fetch_locations(&mut self, program: u32) -> VlcResult<()> {
        let ops = self
            .ops
            .as_mut()
            .filter(|_| !self.closed)
            .ok_or_else(|| VlcError::Generic("sampler ops not initialized".to_owned()))?;
        ops.fetch_locations(&mut self.state, program);
        Ok(())
    }

    /// Load sampler uniform data (`vlc_gl_sampler_Load`).
    pub fn load(&mut self) -> VlcResult<()> {
        let ops = self
            .ops
            .as_mut()
            .filter(|_| !self.closed)
            .ok_or_else(|| VlcError::Generic("sampler ops not initialized".to_owned()))?;
        ops.load(&mut self.state);
        Ok(())
    }

    /// Update the sampler with a new OpenGL picture (`vlc_gl_sampler_Update`).
    pub fn update(&mut self, picture: &VlcGlPicture) -> VlcResult<()> {
        let ops = self
            .ops
            .as_mut()
            .filter(|_| !self.closed)
            .ok_or_else(|| VlcError::Generic("sampler ops not initialized".to_owned()))?;
        ops.update(&mut self.state, picture)
    }

    /// Select the plane to expose via `vlc_texture()` (`vlc_gl_sampler_SelectPlane`).
    pub fn select_plane(&mut self, plane: u32) -> VlcResult<()> {
        if plane as usize >= PICTURE_PLANE_MAX
            || (self.state.tex_count > 0 && plane >= self.state.tex_count)
        {
            return Err(VlcError::InvalidArg(format!(
                "plane index {plane} out of range (tex_count={})",
                self.state.tex_count
            )));
        }
        let ops = self
            .ops
            .as_mut()
            .filter(|_| !self.closed)
            .ok_or_else(|| VlcError::Generic("sampler ops not initialized".to_owned()))?;
        ops.select_plane(&mut self.state, plane);
        Ok(())
    }

    /// Explicitly close the sampler and release implementation resources.
    pub fn close(&mut self) {
        if !self.closed {
            if let Some(mut ops) = self.ops.take() {
                ops.close(&mut self.state);
            }
            self.closed = true;
        }
    }
}

/// Mirror of C inline `vlc_gl_sampler_FetchLocations`.
#[inline]
#[allow(non_snake_case)]
pub fn vlc_gl_sampler_FetchLocations(sampler: &mut VlcGlSampler, program: u32) -> VlcResult<()> {
    sampler.fetch_locations(program)
}

/// Mirror of C inline `vlc_gl_sampler_Load`.
#[inline]
#[allow(non_snake_case)]
pub fn vlc_gl_sampler_Load(sampler: &mut VlcGlSampler) -> VlcResult<()> {
    sampler.load()
}

/// Mirror of C inline `vlc_gl_sampler_Update`.
#[inline]
#[allow(non_snake_case)]
pub fn vlc_gl_sampler_Update(
    sampler: &mut VlcGlSampler,
    picture: &VlcGlPicture,
) -> VlcResult<()> {
    sampler.update(picture)
}

/// Mirror of C inline `vlc_gl_sampler_SelectPlane`.
#[inline]
#[allow(non_snake_case)]
pub fn vlc_gl_sampler_SelectPlane(sampler: &mut VlcGlSampler, plane: u32) -> VlcResult<()> {
    sampler.select_plane(plane)
}

/// Activation function signature for OpenGL sampler module implementations
/// (`vlc_gl_sampler_open_fn`).
///
/// The input format is described by the public fields of `sampler`, which are
/// populated before the module is opened. If `expose_planes` is `true`,
/// `vlc_texture()` exposes a single plane at a time.
pub type VlcGlSamplerOpenFn =
    fn(sampler: &mut VlcGlSampler, expose_planes: bool) -> VlcResult<()>;

/// Type-checking helper corresponding to `set_callback_opengl_sampler(open)`.
#[inline]
pub const fn set_callback_opengl_sampler(open: VlcGlSamplerOpenFn) -> VlcGlSamplerOpenFn {
    open
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };

    struct MockSamplerOps {
        linked_program: Option<u32>,
        load_calls: u32,
        selected_plane: u32,
        expose_planes: bool,
        closed_flag: Arc<AtomicBool>,
    }

    impl VlcGlSamplerOps for MockSamplerOps {
        fn fetch_locations(&mut self, _sampler: &mut VlcGlSamplerState, program: u32) {
            self.linked_program = Some(program);
        }

        fn load(&mut self, sampler: &mut VlcGlSamplerState) {
            self.load_calls += 1;
            if self.expose_planes {
                sampler.shader.body = format!(
                    "vec4 vlc_texture(vec2 coords) {{ return texture2D(Tex{}, coords); }}",
                    self.selected_plane
                );
            }
        }

        fn update(
            &mut self,
            sampler: &mut VlcGlSamplerState,
            picture: &VlcGlPicture,
        ) -> VlcResult<()> {
            if picture.mtx_has_changed {
                sampler.pic_to_tex_matrix = Some(picture.mtx);
            }
            Ok(())
        }

        fn select_plane(&mut self, _sampler: &mut VlcGlSamplerState, plane: u32) {
            self.selected_plane = plane;
        }

        fn close(&mut self, _sampler: &mut VlcGlSamplerState) {
            self.closed_flag.store(true, Ordering::SeqCst);
        }
    }

    fn open_mock_sampler(sampler: &mut VlcGlSampler, expose_planes: bool) -> VlcResult<()> {
        sampler.tex_count = 3;
        sampler.tex_widths = [1920, 960, 960, 0, 0];
        sampler.tex_heights = [1080, 540, 540, 0, 0];
        sampler.tex_target = 0x0DE1; // GL_TEXTURE_2D
        sampler.shader = VlcGlSamplerShader {
            version: "#version 150\n".to_owned(),
            precision: "precision mediump float;\n".to_owned(),
            extensions: Some("#extension GL_OES_EGL_image_external : require\n".to_owned()),
            body: "vec4 vlc_texture(vec2 coords) { return vec4(1.0); }".to_owned(),
        };
        let closed_flag = Arc::new(AtomicBool::new(false));
        sampler.sys = Some(Box::new(closed_flag.clone()));
        sampler.set_ops(Box::new(MockSamplerOps {
            linked_program: None,
            load_calls: 0,
            selected_plane: 0,
            expose_planes,
            closed_flag,
        }));
        Ok(())
    }

    #[test]
    fn sampler_lifecycle_and_callbacks() {
        let open = set_callback_opengl_sampler(open_mock_sampler);
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"I420"));
        let mut sampler = VlcGlSampler::new(fmt);
        assert!(!sampler.has_ops());
        assert!(sampler.pic_to_tex_matrix.is_none());

        open(&mut sampler, true).expect("open should succeed");
        assert!(sampler.has_ops());
        assert_eq!(sampler.tex_count, 3);
        assert_eq!(sampler.fmt_in.chroma, VlcFourcc::from_bytes(*b"I420"));

        vlc_gl_sampler_FetchLocations(&mut sampler, 42).unwrap();
        let pic = VlcGlPicture {
            textures: [10, 11, 12, 0, 0],
            mtx: [0.5, 0.0, 0.0, 0.5, 0.25, 0.25],
            mtx_has_changed: true,
        };
        vlc_gl_sampler_Update(&mut sampler, &pic).unwrap();
        assert_eq!(sampler.pic_to_tex_matrix, Some(pic.mtx));

        vlc_gl_sampler_SelectPlane(&mut sampler, 2).unwrap();
        vlc_gl_sampler_Load(&mut sampler).unwrap();
        assert!(sampler.shader.body.contains("Tex2"));

        let closed_flag = sampler
            .sys
            .as_ref()
            .and_then(|s| s.downcast_ref::<Arc<AtomicBool>>())
            .cloned()
            .unwrap();
        assert!(!closed_flag.load(Ordering::SeqCst));
        sampler.close();
        assert!(closed_flag.load(Ordering::SeqCst));
        assert!(!sampler.has_ops());
        assert!(vlc_gl_sampler_Load(&mut sampler).is_err());
    }

    #[test]
    fn select_plane_rejects_out_of_bounds() {
        let mut sampler = VlcGlSampler::default();
        open_mock_sampler(&mut sampler, true).unwrap();
        assert!(sampler.select_plane(3).is_err());
        assert!(sampler.select_plane(PICTURE_PLANE_MAX as u32).is_err());
        assert!(sampler.select_plane(1).is_ok());
    }

    #[test]
    fn shader_preamble_and_matrix_transform() {
        let shader = VlcGlSamplerShader {
            version: "#version 300 es\n".to_owned(),
            precision: "precision highp float;\n".to_owned(),
            extensions: Some("#extension GL_EXT_YUV_target : require\n".to_owned()),
            body: "vec4 vlc_texture(vec2 c) { return vec4(c, 0.0, 1.0); }\n".to_owned(),
        };
        let assembled = shader.assemble_preamble();
        let ver_idx = assembled.find("#version").unwrap();
        let ext_idx = assembled.find("#extension").unwrap();
        let prec_idx = assembled.find("precision").unwrap();
        let body_idx = assembled.find("vlc_texture").unwrap();
        assert!(ver_idx < ext_idx && ext_idx < prec_idx && prec_idx < body_idx);

        // Column-major 2x3 matrix:
        // / 0.0  1.0  0.1 \   / 0.25 \   / 0.85 \
        // \ -1.0 0.0  1.0 / * | 0.75 | = \ 0.75 /
        //                     \ 1.0  /
        let pic = VlcGlPicture {
            textures: [1, 0, 0, 0, 0],
            mtx: [0.0, -1.0, 1.0, 0.0, 0.1, 1.0],
            mtx_has_changed: true,
        };
        let out = pic.to_tex_coords(&[[0.25, 0.75]]);
        assert!((out[0][0] - 0.85).abs() < 1e-6);
        assert!((out[0][1] - 0.75).abs() < 1e-6);
    }
}
