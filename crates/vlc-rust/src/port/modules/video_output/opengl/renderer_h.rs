//! Pure-Rust port of `videolan/vlc` header `modules/video_output/opengl/renderer.h`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// OpenGL scalar / handle types matching `<vlc_opengl.h>` / GL headers.
pub type GlUint = u32;
pub type GlInt = i32;
pub type GlFloat = f32;

/// 4x4 column-major OpenGL matrix (`GLfloat[16]`).
pub type GlMat4 = [GlFloat; 16];

/// 4x4 identity matrix (`MATRIX4_IDENTITY`).
pub const MATRIX4_IDENTITY: GlMat4 = [
    1.0, 0.0, 0.0, 0.0,
    0.0, 1.0, 0.0, 0.0,
    0.0, 0.0, 1.0, 0.0,
    0.0, 0.0, 0.0, 1.0,
];

/// Default field of view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;
/// Maximum supported field of view in degrees (`FIELD_OF_VIEW_DEGREES_MAX`).
pub const FIELD_OF_VIEW_DEGREES_MAX: f32 = 150.0;
/// Minimum supported field of view in degrees (`FIELD_OF_VIEW_DEGREES_MIN`).
pub const FIELD_OF_VIEW_DEGREES_MIN: f32 = 20.0;

/// Unit sphere radius used for 360° projection zoom bounds (`SPHERE_RADIUS`).
pub const SPHERE_RADIUS: f32 = 1.0;

/// Descriptor mirroring `add_opengl_submodule_renderer()` in `renderer.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OpenGlSubmoduleDescriptor {
    pub shortcut: &'static str,
    pub shortname: &'static str,
    pub capability: &'static str,
    pub score: i32,
}

/// Metadata equivalent of `add_opengl_submodule_renderer()`.
pub const OPENGL_RENDERER_SUBMODULE: OpenGlSubmoduleDescriptor = OpenGlSubmoduleDescriptor {
    shortcut: "renderer",
    shortname: "renderer",
    capability: "opengl filter",
    score: 0,
};

/// Video projection mode (`video_projection_mode_t` from `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular = 0,
    Equirectangular = 1,
    CubemapLayoutStandard = 0x100,
}

/// Video stereoscopic multiview mode (`video_multiview_mode_t` from `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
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

/// Camera viewpoint (`vlc_viewpoint_t` from `vlc_viewpoint.h`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    /// Yaw in degrees.
    pub yaw: f32,
    /// Pitch in degrees.
    pub pitch: f32,
    /// Roll in degrees.
    pub roll: f32,
    /// Field of view in degrees.
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcViewpoint {
    /// Initialize viewpoint with zero orientation and default 80° FOV (`vlc_viewpoint_init`).
    pub const fn new() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }

    /// Normalize angles modulo 360° and clamp FOV to `[20°, 150°]` (`vlc_viewpoint_clip`).
    pub fn clip(&mut self) {
        self.yaw %= 360.0;
        self.pitch %= 360.0;
        self.roll %= 360.0;
        self.fov = self
            .fov
            .clamp(FIELD_OF_VIEW_DEGREES_MIN, FIELD_OF_VIEW_DEGREES_MAX);
    }

    /// Convert Euler viewpoint angles (degrees) into a 4x4 column-major transform matrix.
    pub fn to_4x4(&self) -> GlMat4 {
        let yaw = self.yaw.to_radians();
        let pitch = self.pitch.to_radians();
        let roll = self.roll.to_radians();

        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let (sr, cr) = roll.sin_cos();

        // Column-major Y * X * Z rotation matrix (identity when yaw = pitch = roll = 0).
        [
            cy * cr + sy * sp * sr,
            cp * sr,
            -sy * cr + cy * sp * sr,
            0.0,
            -cy * sr + sy * sp * cr,
            cp * cr,
            sy * sr + cy * sp * cr,
            0.0,
            sy * cp,
            -sp,
            cy * cp,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
        ]
    }
}

/// OpenGL API capability descriptor (`struct vlc_gl_api` from `gl_api.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlApi {
    /// Highest GLSL version supported by the API.
    pub glsl_version: i32,
    /// True if the current API is OpenGL ES.
    pub is_gles: bool,
    /// Multisampling for anti-aliasing.
    pub supports_multisample: bool,
    /// `sampler3D` feature and syntax support.
    pub supports_sampler3d: bool,
}

/// Sampler format metadata visible to the renderer (`struct vlc_gl_sampler`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGlSamplerInfo {
    /// Input picture chroma (`fmt_in.i_chroma`).
    pub chroma: VlcFourcc,
    /// Input multiview mode (`fmt_in.multiview_mode`).
    pub multiview_mode: VideoMultiviewMode,
}

/// Shader uniform matrices stored in `struct vlc_gl_renderer::var`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcGlRendererVars {
    pub projection_matrix: GlMat4,
    pub zoom_matrix: GlMat4,
    pub view_matrix: GlMat4,
}

impl Default for VlcGlRendererVars {
    fn default() -> Self {
        Self {
            projection_matrix: MATRIX4_IDENTITY,
            zoom_matrix: MATRIX4_IDENTITY,
            view_matrix: MATRIX4_IDENTITY,
        }
    }
}

/// Shader uniform locations stored in `struct vlc_gl_renderer::uloc`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcGlRendererUniformLocations {
    pub projection_matrix: GlInt,
    pub view_matrix: GlInt,
    pub zoom_matrix: GlInt,
    pub orientation_matrix: GlInt,
}

impl Default for VlcGlRendererUniformLocations {
    fn default() -> Self {
        Self {
            projection_matrix: -1,
            view_matrix: -1,
            zoom_matrix: -1,
            orientation_matrix: -1,
        }
    }
}

/// Shader attribute locations stored in `struct vlc_gl_renderer::aloc`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcGlRendererAttribLocations {
    pub pic_coords_in: GlInt,
    pub vertex_position: GlInt,
}

impl Default for VlcGlRendererAttribLocations {
    fn default() -> Self {
        Self {
            pic_coords_in: -1,
            vertex_position: -1,
        }
    }
}

/// OpenGL picture renderer (`struct vlc_gl_renderer`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlRenderer {
    pub api: VlcGlApi,

    /// True to dump shaders.
    pub dump_shaders: bool,

    pub program_id: GlUint,

    pub var: VlcGlRendererVars,
    pub uloc: VlcGlRendererUniformLocations,
    pub aloc: VlcGlRendererAttribLocations,

    pub sampler: Option<VlcGlSamplerInfo>,

    pub nb_indices: u32,
    pub vertex_buffer_object: GlUint,
    pub index_buffer_object: GlUint,
    pub texture_buffer_object: GlUint,
    pub vertex_array_object: GlUint,

    pub valid_coords: bool,

    // Viewpoint state
    pub vp: VlcViewpoint,
    pub f_teta: f32,
    pub f_phi: f32,
    pub f_roll: f32,
    /// Horizontal field of view in radians (`f_fovx` and `f_fovy` are linked).
    pub f_fovx: f32,
    /// Vertical field of view in radians.
    pub f_fovy: f32,
    /// Position of the camera on the sphere radius vector.
    pub f_z: f32,
    /// Sample/display aspect ratio computed as `target_width as f32 / target_height as f32`.
    pub f_sar: f32,

    /// Target render width from which `f_sar` is computed.
    pub target_width: u32,
    /// Target render height from which `f_sar` is computed.
    pub target_height: u32,

    /// Projection mode for the input data.
    pub projection_mode: VideoProjectionMode,
    pub multiview_mode: VideoMultiviewMode,
}

impl Default for VlcGlRenderer {
    fn default() -> Self {
        Self::new()
    }
}

/// Callback signature equivalent of `vlc_gl_filter_open_fn vlc_gl_renderer_Open`.
pub type VlcGlRendererOpenFn = fn(&mut VlcGlRenderer) -> VlcResult<()>;

impl VlcGlRenderer {
    /// Create a renderer state initialized with default viewpoint and identity matrices.
    pub fn new() -> Self {
        let vp = VlcViewpoint::new();
        let f_fovx = vp.fov.to_radians();
        let f_sar = 1.0;
        let f_fovy = compute_fovy(f_fovx, f_sar);
        let f_z = compute_z(f_fovx, f_fovy);

        Self {
            api: VlcGlApi::default(),
            dump_shaders: false,
            program_id: 0,
            var: VlcGlRendererVars::default(),
            uloc: VlcGlRendererUniformLocations::default(),
            aloc: VlcGlRendererAttribLocations::default(),
            sampler: None,
            nb_indices: 0,
            vertex_buffer_object: 0,
            index_buffer_object: 0,
            texture_buffer_object: 0,
            vertex_array_object: 0,
            valid_coords: false,
            vp,
            f_teta: 0.0,
            f_phi: 0.0,
            f_roll: 0.0,
            f_fovx,
            f_fovy,
            f_z,
            f_sar,
            target_width: 0,
            target_height: 0,
            projection_mode: VideoProjectionMode::Rectangular,
            multiview_mode: VideoMultiviewMode::Mode2D,
        }
    }

    /// Update the viewpoint (`vlc_gl_renderer_SetViewpoint`).
    ///
    /// Validates `vp.fov` within `[FIELD_OF_VIEW_DEGREES_MIN, FIELD_OF_VIEW_DEGREES_MAX]`,
    /// recomputes vertical FOV and camera zoom offset when FOV changes, and refreshes the
    /// renderer's projection/zoom/view matrices.
    pub fn set_viewpoint(&mut self, vp: &VlcViewpoint) -> VlcResult<()> {
        vlc_gl_renderer_set_viewpoint(self, vp)
    }

    /// Update the renderer output size (`vlc_gl_renderer_SetOutputSize`).
    pub fn set_output_size(&mut self, width: u32, height: u32) -> VlcResult<()> {
        if width == 0 || height == 0 {
            return Err(VlcError::InvalidArg(
                "renderer output dimensions must be non-zero".to_owned(),
            ));
        }
        self.target_width = width;
        self.target_height = height;
        self.f_sar = width as f32 / height as f32;
        self.f_fovy = compute_fovy(self.f_fovx, self.f_sar);
        self.f_z = compute_z(self.f_fovx, self.f_fovy);
        self.update_viewpoint_matrices();
        Ok(())
    }

    /// Recompute `var.projection_matrix`, `var.zoom_matrix`, and `var.view_matrix`
    /// according to the active projection and multiview modes.
    pub fn update_viewpoint_matrices(&mut self) {
        let sampler_multiview = self
            .sampler
            .map(|s| s.multiview_mode)
            .unwrap_or(self.multiview_mode);

        let is_360 = matches!(
            self.projection_mode,
            VideoProjectionMode::Equirectangular | VideoProjectionMode::CubemapLayoutStandard
        );

        if is_360 && self.multiview_mode == sampler_multiview {
            self.var.projection_matrix = projection_matrix(self.f_sar, self.f_fovy);
            self.var.zoom_matrix = zoom_matrix(self.f_z);
            self.var.view_matrix = self.vp.to_4x4();
        } else {
            self.var.projection_matrix = MATRIX4_IDENTITY;
            self.var.zoom_matrix = MATRIX4_IDENTITY;
            self.var.view_matrix = MATRIX4_IDENTITY;
        }
    }
}

/// Free-function equivalent of `vlc_gl_renderer_SetViewpoint`.
pub fn vlc_gl_renderer_set_viewpoint(
    renderer: &mut VlcGlRenderer,
    vp: &VlcViewpoint,
) -> VlcResult<()> {
    if !vp.fov.is_finite()
        || vp.fov > FIELD_OF_VIEW_DEGREES_MAX
        || vp.fov < FIELD_OF_VIEW_DEGREES_MIN
    {
        return Err(VlcError::InvalidArg(format!(
            "viewpoint fov {} out of range [{}, {}]",
            vp.fov, FIELD_OF_VIEW_DEGREES_MIN, FIELD_OF_VIEW_DEGREES_MAX
        )));
    }

    let f_fovx = vp.fov * std::f32::consts::PI / 180.0;
    renderer.vp = *vp;

    if (f_fovx - renderer.f_fovx).abs() >= 0.001 {
        renderer.f_fovx = f_fovx;
        renderer.f_fovy = compute_fovy(renderer.f_fovx, renderer.f_sar);
        renderer.f_z = compute_z(renderer.f_fovx, renderer.f_fovy);
    }

    renderer.update_viewpoint_matrices();
    Ok(())
}

fn compute_fovy(f_fovx: f32, f_sar: f32) -> f32 {
    if f_sar <= 0.0 {
        return f_fovx;
    }
    2.0 * ((f_fovx / 2.0).tan() / f_sar).atan()
}

fn compute_z(f_fovx: f32, f_fovy: f32) -> f32 {
    let tan_fovx_2 = (f_fovx / 2.0).tan();
    let tan_fovy_2 = (f_fovy / 2.0).tan();
    let diag_tan = (tan_fovx_2 * tan_fovx_2 + tan_fovy_2 * tan_fovy_2).sqrt();
    let z_min = -SPHERE_RADIUS / diag_tan.atan().sin();

    let z_thresh_deg = 90.0_f32;
    let z_thresh_rad = z_thresh_deg * std::f32::consts::PI / 180.0;

    if f_fovx <= z_thresh_rad {
        0.0
    } else {
        let f = z_min / ((FIELD_OF_VIEW_DEGREES_MAX - z_thresh_deg) * std::f32::consts::PI / 180.0);
        let z = f * f_fovx - f * z_thresh_rad;
        z.max(z_min)
    }
}

fn zoom_matrix(zoom: f32) -> GlMat4 {
    [
        1.0, 0.0, 0.0, 0.0,
        0.0, 1.0, 0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        0.0, 0.0, zoom, 1.0,
    ]
}

fn projection_matrix(sar: f32, fovy: f32) -> GlMat4 {
    let z_far = 1000.0_f32;
    let z_near = 0.01_f32;
    let f = 1.0 / (fovy / 2.0).tan();
    let safe_sar = if sar > 0.0 { sar } else { 1.0 };

    [
        f / safe_sar,
        0.0,
        0.0,
        0.0,
        0.0,
        f,
        0.0,
        0.0,
        0.0,
        0.0,
        (z_near + z_far) / (z_near - z_far),
        -1.0,
        0.0,
        0.0,
        (2.0 * z_near * z_far) / (z_near - z_far),
        0.0,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_submodule_descriptor_match_upstream() {
        let renderer = VlcGlRenderer::new();
        assert_eq!(OPENGL_RENDERER_SUBMODULE.shortcut, "renderer");
        assert_eq!(OPENGL_RENDERER_SUBMODULE.capability, "opengl filter");
        assert_eq!(OPENGL_RENDERER_SUBMODULE.score, 0);
        assert_eq!(renderer.program_id, 0);
        assert_eq!(renderer.uloc.projection_matrix, -1);
        assert_eq!(renderer.aloc.pic_coords_in, -1);
        assert_eq!(renderer.var.projection_matrix, MATRIX4_IDENTITY);
        assert_eq!(renderer.vp.fov, FIELD_OF_VIEW_DEGREES_DEFAULT);
        assert_eq!(renderer.projection_mode, VideoProjectionMode::Rectangular);
        assert_eq!(renderer.multiview_mode, VideoMultiviewMode::Mode2D);
    }

    #[test]
    fn viewpoint_fov_validation_rejects_out_of_range() {
        let mut renderer = VlcGlRenderer::new();

        let too_small = VlcViewpoint {
            fov: FIELD_OF_VIEW_DEGREES_MIN - 1.0,
            ..VlcViewpoint::new()
        };
        assert!(matches!(
            vlc_gl_renderer_set_viewpoint(&mut renderer, &too_small),
            Err(VlcError::InvalidArg(_))
        ));

        let too_large = VlcViewpoint {
            fov: FIELD_OF_VIEW_DEGREES_MAX + 1.0,
            ..VlcViewpoint::new()
        };
        assert!(matches!(
            vlc_gl_renderer_set_viewpoint(&mut renderer, &too_large),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn equirectangular_output_size_and_wide_fov_compute_matrices_and_zoom() {
        let mut renderer = VlcGlRenderer::new();
        renderer.projection_mode = VideoProjectionMode::Equirectangular;
        renderer.set_output_size(1920, 1080).unwrap();
        assert!((renderer.f_sar - (1920.0 / 1080.0)).abs() < 1e-6);

        let wide_vp = VlcViewpoint {
            yaw: 45.0,
            pitch: 15.0,
            roll: 0.0,
            fov: 120.0,
        };
        renderer.set_viewpoint(&wide_vp).unwrap();
        assert!(renderer.f_z < 0.0);
        assert_ne!(renderer.var.projection_matrix, MATRIX4_IDENTITY);
        assert_ne!(renderer.var.zoom_matrix, MATRIX4_IDENTITY);
        assert_ne!(renderer.var.view_matrix, MATRIX4_IDENTITY);
    }

    #[test]
    fn rectangular_mode_keeps_identity_matrices_on_viewpoint_change() {
        let mut renderer = VlcGlRenderer::new();
        renderer.set_output_size(1280, 720).unwrap();
        let vp = VlcViewpoint {
            yaw: 30.0,
            pitch: -10.0,
            roll: 5.0,
            fov: 100.0,
        };
        renderer.set_viewpoint(&vp).unwrap();
        assert_eq!(renderer.var.projection_matrix, MATRIX4_IDENTITY);
        assert_eq!(renderer.var.zoom_matrix, MATRIX4_IDENTITY);
        assert_eq!(renderer.var.view_matrix, MATRIX4_IDENTITY);
    }
}
