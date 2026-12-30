//! Pure-Rust port of `videolan/vlc` header `modules/video_output/opengl/sub_renderer.h`.
//!
//! Upstream provenance:
//! - Source file: `modules/video_output/opengl/sub_renderer.h`
//! - Copyright (C) 2020 Videolabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Declares the opaque `VlcGlSubRenderer` (`struct vlc_gl_sub_renderer`) and
//! `VlcRenderSubpicture` (`struct vlc_render_subpicture`) RGB subpicture
//! rendering interface, along with the five lifecycle and rendering functions:
//! - [`vlc_gl_sub_renderer_new`] (`vlc_gl_sub_renderer_New`)
//! - [`vlc_gl_sub_renderer_delete`] (`vlc_gl_sub_renderer_Delete`)
//! - [`vlc_gl_sub_renderer_prepare`] (`vlc_gl_sub_renderer_Prepare`)
//! - [`vlc_gl_sub_renderer_set_output_size`] (`vlc_gl_sub_renderer_SetOutputSize`)
//! - [`vlc_gl_sub_renderer_draw`] (`vlc_gl_sub_renderer_Draw`)

#[allow(unused_imports)]
use crate::prelude::*;

/// OpenGL unsigned integer handle (`GLuint`).
pub type GlUint = u32;
/// OpenGL signed integer location (`GLint`).
pub type GlInt = i32;
/// OpenGL dimension type (`GLsizei`).
pub type GlSizei = i32;
/// OpenGL scalar float (`GLfloat`).
pub type GlFloat = f32;
/// OpenGL enumeration constant (`GLenum`).
pub type GlEnum = u32;

/// OpenGL `GL_TEXTURE_2D` target constant.
pub const GL_TEXTURE_2D: GlEnum = 0x0DE1;
/// Initial buffer object pool count allocated per renderer.
pub const INITIAL_BUFFER_OBJECT_COUNT: usize = 8;
/// Maximum desktop GLSL shader version targeted by the subpicture renderer.
pub const MAX_DESKTOP_GLSL_VERSION: u32 = 410;

/// OpenGL context flavor (`vlc_gl_api_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum GlApiType {
    #[default]
    OpenGl,
    OpenGlEs2,
}

/// Video display orientation (`video_orientation_t`).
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
    /// Returns `true` if the orientation includes mirroring (`ORIENT_IS_MIRROR`).
    pub const fn is_mirror(self) -> bool {
        matches!(
            self,
            Self::TopRight | Self::BottomLeft | Self::LeftTop | Self::RightBottom
        )
    }
}

/// OpenGL context descriptor (`vlc_gl_t` subset passed to `vlc_gl_sub_renderer_New`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcGl {
    pub api_type: GlApiType,
    pub orientation: VideoOrientation,
}

/// OpenGL API capability descriptor (`struct vlc_gl_api` passed to `vlc_gl_sub_renderer_New`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcGlApi {
    pub glsl_version: u32,
}

impl Default for VlcGlApi {
    fn default() -> Self {
        Self { glsl_version: 120 }
    }
}

/// OpenGL texture interop descriptor (`struct vlc_gl_interop` passed to `vlc_gl_sub_renderer_New`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcGlInterop {
    /// Must be `false` for RGB subpicture rendering (renderer allocates its own textures).
    pub handle_texs_gen: bool,
    /// OpenGL texture target (typically `GL_TEXTURE_2D`).
    pub tex_target: GlEnum,
}

impl Default for VlcGlInterop {
    fn default() -> Self {
        Self {
            handle_texs_gen: false,
            tex_target: GL_TEXTURE_2D,
        }
    }
}

/// Subpicture region placement rectangle in output pixel coordinates.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SubpicturePlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// Rendered RGB subpicture region input (`struct subpicture_region_rendered`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubpictureRegionRendered {
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub alpha: u8,
    pub place: SubpicturePlace,
    pub pixels: Vec<u8>,
}

/// Subpicture descriptor (`struct vlc_render_subpicture`) forward-declared in `sub_renderer.h`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcRenderSubpicture {
    pub regions: Vec<SubpictureRegionRendered>,
}

/// Prepared OpenGL subpicture region (`gl_region_t`).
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

/// Shader attribute locations bound by the subpicture program.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SubRendererAttribLocations {
    pub vertex_pos: GlInt,
    pub tex_coords_in: GlInt,
}

impl Default for SubRendererAttribLocations {
    fn default() -> Self {
        Self {
            vertex_pos: 0,
            tex_coords_in: 1,
        }
    }
}

/// Shader uniform locations bound by the subpicture program.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SubRendererUniformLocations {
    pub sampler: GlInt,
    pub alpha: GlInt,
}

impl Default for SubRendererUniformLocations {
    fn default() -> Self {
        Self {
            sampler: 0,
            alpha: 1,
        }
    }
}

/// Per-region quad draw payload produced during `vlc_gl_sub_renderer_Draw`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct SubRendererDrawQuad {
    pub texture: GlUint,
    pub tex_target: GlEnum,
    pub alpha: GlFloat,
    /// 4 `(x, y)` NDC vertex coordinates in triangle-strip order.
    pub vertex_coords: [GlFloat; 8],
    /// 4 `(u, v)` texture coordinates in triangle-strip order.
    pub tex_coords: [GlFloat; 8],
}

/// Abstract interface mirroring `modules/video_output/opengl/sub_renderer.h`.
pub trait SubpictureRenderer {
    /// Prepare textures and coordinates for `subpicture` (`vlc_gl_sub_renderer_Prepare`).
    fn prepare(&mut self, subpicture: Option<&VlcRenderSubpicture>) -> VlcResult<()>;

    /// Set the target output viewport dimensions (`vlc_gl_sub_renderer_SetOutputSize`).
    fn set_output_size(&mut self, width: u32, height: u32);

    /// Draw the currently prepared subpicture regions (`vlc_gl_sub_renderer_Draw`).
    fn draw(&mut self) -> VlcResult<()>;
}

/// RGB subpictures renderer (`struct vlc_gl_sub_renderer`).
///
/// Manages shader metadata, output viewport dimensions, power-of-two texture
/// allocation/recycling across frames, and oriented quad draw commands.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlSubRenderer {
    pub gl: VlcGl,
    pub api: VlcGlApi,
    pub interop: VlcGlInterop,
    pub regions: Vec<GlRegion>,
    pub output_width: u32,
    pub output_height: u32,
    pub program_id: GlUint,
    pub aloc: SubRendererAttribLocations,
    pub uloc: SubRendererUniformLocations,
    pub buffer_objects: Vec<GlUint>,
    pub last_draw_quads: Vec<SubRendererDrawQuad>,
    next_texture_id: GlUint,
    next_buffer_id: GlUint,
}

impl VlcGlSubRenderer {
    /// Compute the effective GLSL version line selected during renderer creation.
    pub fn target_glsl_version(&self) -> String {
        match self.gl.api_type {
            GlApiType::OpenGlEs2 => "#version 100\n".to_owned(),
            GlApiType::OpenGl => {
                let target = self.api.glsl_version.min(MAX_DESKTOP_GLSL_VERSION);
                format!("#version {target}\n")
            }
        }
    }

    /// Return the currently prepared regions.
    pub fn regions(&self) -> &[GlRegion] {
        &self.regions
    }

    /// Return the quad commands emitted by the most recent `draw()` call.
    pub fn last_draw_quads(&self) -> &[SubRendererDrawQuad] {
        &self.last_draw_quads
    }

    fn alloc_texture_id(&mut self) -> GlUint {
        let id = self.next_texture_id;
        self.next_texture_id = self.next_texture_id.saturating_add(1).max(1);
        id
    }

    fn alloc_buffer_id(&mut self) -> GlUint {
        let id = self.next_buffer_id;
        self.next_buffer_id = self.next_buffer_id.saturating_add(1).max(1);
        id
    }
}

impl SubpictureRenderer for VlcGlSubRenderer {
    fn prepare(&mut self, subpicture: Option<&VlcRenderSubpicture>) -> VlcResult<()> {
        vlc_gl_sub_renderer_prepare(self, subpicture)
    }

    fn set_output_size(&mut self, width: u32, height: u32) {
        vlc_gl_sub_renderer_set_output_size(self, width, height);
    }

    fn draw(&mut self) -> VlcResult<()> {
        vlc_gl_sub_renderer_draw(self)
    }
}

/// Create a new subpictures renderer (`vlc_gl_sub_renderer_New`).
///
/// Mirrors upstream validation that `interop.handle_texs_gen` is `false`,
/// initializes the shader program identifier and location bindings, and
/// pre-allocates [`INITIAL_BUFFER_OBJECT_COUNT`] buffer object handles.
pub fn vlc_gl_sub_renderer_new(
    gl: VlcGl,
    api: VlcGlApi,
    interop: VlcGlInterop,
) -> VlcResult<VlcGlSubRenderer> {
    if interop.handle_texs_gen {
        return Err(VlcError::InvalidArg(
            "sub_renderer requires interop.handle_texs_gen == false".to_owned(),
        ));
    }

    let mut buffer_objects = Vec::with_capacity(INITIAL_BUFFER_OBJECT_COUNT);
    for idx in 1..=INITIAL_BUFFER_OBJECT_COUNT {
        buffer_objects.push(idx as GlUint);
    }

    Ok(VlcGlSubRenderer {
        gl,
        api,
        interop,
        regions: Vec::new(),
        output_width: 0,
        output_height: 0,
        program_id: 1,
        aloc: SubRendererAttribLocations::default(),
        uloc: SubRendererUniformLocations::default(),
        buffer_objects,
        last_draw_quads: Vec::new(),
        next_texture_id: 1,
        next_buffer_id: (INITIAL_BUFFER_OBJECT_COUNT + 1) as GlUint,
    })
}

/// Delete a subpictures renderer (`vlc_gl_sub_renderer_Delete`).
///
/// Releases owned buffer objects, prepared region textures, and program state.
pub fn vlc_gl_sub_renderer_delete(mut sr: VlcGlSubRenderer) {
    sr.buffer_objects.clear();
    sr.regions.clear();
    sr.last_draw_quads.clear();
    sr.program_id = 0;
}

/// Change the output size (`vlc_gl_sub_renderer_SetOutputSize`).
pub fn vlc_gl_sub_renderer_set_output_size(
    sr: &mut VlcGlSubRenderer,
    width: u32,
    height: u32,
) {
    sr.output_width = width;
    sr.output_height = height;
}

/// Prepare the fragment shader and upload/recycle subpicture textures (`vlc_gl_sub_renderer_Prepare`).
///
/// Requires non-zero `output_width` and `output_height`. When `subpicture` is
/// `None`, clears all previously prepared regions. When `subpicture` is `Some`,
/// computes power-of-two texture dimensions, normalized texture ratios, NDC
/// placement coordinates, and recycles matching textures from the prior frame.
pub fn vlc_gl_sub_renderer_prepare(
    sr: &mut VlcGlSubRenderer,
    subpicture: Option<&VlcRenderSubpicture>,
) -> VlcResult<()> {
    if sr.output_width == 0 || sr.output_height == 0 {
        return Err(VlcError::InvalidArg(
            "sub_renderer output dimensions must be non-zero before prepare".to_owned(),
        ));
    }

    let mut previous = std::mem::take(&mut sr.regions);

    let Some(subpic) = subpicture else {
        return Ok(());
    };

    let out_w = sr.output_width as f32;
    let out_h = sr.output_height as f32;
    let mut prepared = Vec::with_capacity(subpic.regions.len());

    for r in &subpic.regions {
        if r.visible_width == 0 || r.visible_height == 0 {
            return Err(VlcError::InvalidArg(
                "subpicture region visible dimensions must be non-zero".to_owned(),
            ));
        }

        let tex_w_pow2 = r
            .visible_width
            .checked_next_power_of_two()
            .ok_or_else(|| VlcError::InvalidArg("region width overflow".to_owned()))?;
        let tex_h_pow2 = r
            .visible_height
            .checked_next_power_of_two()
            .ok_or_else(|| VlcError::InvalidArg("region height overflow".to_owned()))?;

        let width = i32::try_from(tex_w_pow2)
            .map_err(|_| VlcError::InvalidArg("region width exceeds GLsizei".to_owned()))?;
        let height = i32::try_from(tex_h_pow2)
            .map_err(|_| VlcError::InvalidArg("region height exceeds GLsizei".to_owned()))?;
        let tex_width = r.visible_width as f32 / tex_w_pow2 as f32;
        let tex_height = r.visible_height as f32 / tex_h_pow2 as f32;
        let alpha = r.alpha as f32 / 255.0;

        let x0 = r.place.x as f32;
        let y0 = r.place.y as f32;
        let x1 = x0 + r.place.width as f32;
        let y1 = y0 + r.place.height as f32;

        let left = 2.0 * x0 / out_w - 1.0;
        let top = -2.0 * y0 / out_h + 1.0;
        let right = 2.0 * x1 / out_w - 1.0;
        let bottom = -2.0 * y1 / out_h + 1.0;

        let mut texture = 0;
        for prev in &mut previous {
            if prev.texture != 0 && prev.width == width && prev.height == height {
                texture = prev.texture;
                *prev = GlRegion::default();
                break;
            }
        }
        if texture == 0 {
            texture = sr.alloc_texture_id();
        }

        prepared.push(GlRegion {
            texture,
            width,
            height,
            alpha,
            top,
            left,
            bottom,
            right,
            tex_width,
            tex_height,
        });
    }

    sr.regions = prepared;
    Ok(())
}

/// Draw the prepared subpicture (`vlc_gl_sub_renderer_Draw`).
///
/// Ensures at least `2 * regions.len()` buffer objects are allocated, applies
/// the active [`VideoOrientation`] rotation and mirroring transforms, and records
/// the resulting triangle-strip quad draw payloads in `sr.last_draw_quads`.
pub fn vlc_gl_sub_renderer_draw(sr: &mut VlcGlSubRenderer) -> VlcResult<()> {
    if sr.program_id == 0 {
        return Err(VlcError::Generic(
            "sub_renderer shader program is not initialized".to_owned(),
        ));
    }

    let needed_buffers = sr.regions.len().saturating_mul(2);
    if needed_buffers > sr.buffer_objects.len() {
        sr.buffer_objects.clear();
        sr.buffer_objects.reserve(needed_buffers);
        for _ in 0..needed_buffers {
            let id = sr.alloc_buffer_id();
            sr.buffer_objects.push(id);
        }
    }

    sr.last_draw_quads.clear();
    sr.last_draw_quads.reserve(sr.regions.len());

    let tex_target = sr.interop.tex_target;
    let orientation = sr.gl.orientation;

    for glr in &sr.regions {
        if glr.texture == 0 {
            return Err(VlcError::Generic(
                "cannot draw subpicture region without an allocated texture".to_owned(),
            ));
        }

        let tex_normal: [GlFloat; 8] = [
            0.0, 0.0,
            0.0, glr.tex_height,
            glr.tex_width, 0.0,
            glr.tex_width, glr.tex_height,
        ];
        let tex_90: [GlFloat; 8] = [
            0.0, glr.tex_height,
            glr.tex_width, glr.tex_height,
            0.0, 0.0,
            glr.tex_width, 0.0,
        ];

        let (mut left, mut right, mut top, mut bottom, tex_coords) = match orientation {
            VideoOrientation::TopLeft | VideoOrientation::TopRight => {
                (glr.left, glr.right, glr.top, glr.bottom, tex_normal)
            }
            VideoOrientation::LeftTop | VideoOrientation::LeftBottom => {
                (glr.bottom, glr.top, -glr.left, -glr.right, tex_90)
            }
            VideoOrientation::BottomLeft | VideoOrientation::BottomRight => {
                (-glr.left, -glr.right, -glr.top, -glr.bottom, tex_normal)
            }
            VideoOrientation::RightTop | VideoOrientation::RightBottom => {
                (-glr.bottom, -glr.top, glr.left, glr.right, tex_90)
            }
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

        let vertex_coords: [GlFloat; 8] = [
            left, top,
            left, bottom,
            right, top,
            right, bottom,
        ];

        sr.last_draw_quads.push(SubRendererDrawQuad {
            texture: glr.texture,
            tex_target,
            alpha: glr.alpha,
            vertex_coords,
            tex_coords,
        });
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_region(w: u32, h: u32, place: SubpicturePlace, alpha: u8) -> SubpictureRegionRendered {
        SubpictureRegionRendered {
            visible_width: w,
            visible_height: h,
            x_offset: 0,
            y_offset: 0,
            pitch: (w as usize) * 4,
            pixel_pitch: 4,
            alpha,
            place,
            pixels: vec![0xFF; (w as usize) * (h as usize) * 4],
        }
    }

    #[test]
    fn new_validates_interop_and_initializes_buffer_pool() {
        let bad_interop = VlcGlInterop {
            handle_texs_gen: true,
            tex_target: GL_TEXTURE_2D,
        };
        assert!(matches!(
            vlc_gl_sub_renderer_new(VlcGl::default(), VlcGlApi::default(), bad_interop),
            Err(VlcError::InvalidArg(_))
        ));

        let sr = vlc_gl_sub_renderer_new(
            VlcGl {
                api_type: GlApiType::OpenGl,
                orientation: VideoOrientation::TopLeft,
            },
            VlcGlApi { glsl_version: 460 },
            VlcGlInterop::default(),
        )
        .expect("renderer creation should succeed");

        assert_eq!(sr.buffer_objects.len(), INITIAL_BUFFER_OBJECT_COUNT);
        assert_eq!(sr.target_glsl_version(), "#version 410\n");
        assert_eq!(sr.program_id, 1);

        vlc_gl_sub_renderer_delete(sr);
    }

    #[test]
    fn prepare_requires_output_size_and_recycles_matching_textures() {
        let mut sr = vlc_gl_sub_renderer_new(
            VlcGl::default(),
            VlcGlApi::default(),
            VlcGlInterop::default(),
        )
        .unwrap();

        let subpic = VlcRenderSubpicture {
            regions: vec![sample_region(
                300,
                100,
                SubpicturePlace {
                    x: 100,
                    y: 200,
                    width: 400,
                    height: 100,
                },
                255,
            )],
        };

        assert!(matches!(
            vlc_gl_sub_renderer_prepare(&mut sr, Some(&subpic)),
            Err(VlcError::InvalidArg(_))
        ));

        vlc_gl_sub_renderer_set_output_size(&mut sr, 800, 600);
        vlc_gl_sub_renderer_prepare(&mut sr, Some(&subpic)).unwrap();
        assert_eq!(sr.regions.len(), 1);
        let first_tex = sr.regions[0].texture;
        assert_eq!(sr.regions[0].width, 512);
        assert_eq!(sr.regions[0].height, 128);
        assert!((sr.regions[0].tex_width - (300.0 / 512.0)).abs() < 1e-6);
        assert!((sr.regions[0].tex_height - (100.0 / 128.0)).abs() < 1e-6);
        assert!((sr.regions[0].left - (2.0 * 100.0 / 800.0 - 1.0)).abs() < 1e-6);
        assert!((sr.regions[0].top - (-2.0 * 200.0 / 600.0 + 1.0)).abs() < 1e-6);

        // Second prepare with identical POT dimensions must recycle the texture ID.
        vlc_gl_sub_renderer_prepare(&mut sr, Some(&subpic)).unwrap();
        assert_eq!(sr.regions[0].texture, first_tex);

        // Passing None clears active regions.
        vlc_gl_sub_renderer_prepare(&mut sr, None).unwrap();
        assert!(sr.regions.is_empty());
    }

    #[test]
    fn draw_grows_buffers_and_applies_orientation_and_mirroring() {
        let mut sr = vlc_gl_sub_renderer_new(
            VlcGl {
                api_type: GlApiType::OpenGlEs2,
                orientation: VideoOrientation::TopRight,
            },
            VlcGlApi::default(),
            VlcGlInterop::default(),
        )
        .unwrap();
        assert_eq!(sr.target_glsl_version(), "#version 100\n");

        vlc_gl_sub_renderer_set_output_size(&mut sr, 1000, 1000);
        let regions = (0..5)
            .map(|i| {
                sample_region(
                    64,
                    32,
                    SubpicturePlace {
                        x: i * 50,
                        y: 0,
                        width: 50,
                        height: 50,
                    },
                    128,
                )
            })
            .collect();
        let subpic = VlcRenderSubpicture { regions };

        sr.prepare(Some(&subpic)).unwrap();
        sr.draw().unwrap();

        // 5 regions require 2 * 5 = 10 buffer objects (> initial 8).
        assert_eq!(sr.buffer_objects.len(), 10);
        assert_eq!(sr.last_draw_quads().len(), 5);

        // First region x=[0, 50] -> unmirrored left=-1.0, right=-0.9;
        // TopRight mirrors horizontally so left=+1.0, right=+0.9.
        let quad = sr.last_draw_quads()[0];
        assert!((quad.vertex_coords[0] - 1.0).abs() < 1e-6);
        assert!((quad.vertex_coords[4] - 0.9).abs() < 1e-6);
        assert!((quad.alpha - (128.0 / 255.0)).abs() < 1e-6);
    }
}
