//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/importer.c`.
//!
//! Upstream provenance:
//! - Source: `modules/video_output/opengl/importer.c` (and associated headers
//!   `importer.h`, `importer_priv.h`, `picture.h`, `gl_util.h`, `gl_common.h`)
//! - Copyright (C) 2020-2021 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! An OpenGL picture importer uses a `VlcGlInterop` implementation to upload
//! `Picture` planes into OpenGL textures (`VlcGlPicture`) and computes the
//! combined 2x3 column-major affine texture coordinate transformation matrix:
//!
//! `mtx = mtx_stereo * mtx_transform * mtx_coords_map * mtx_orientation`

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Maximum number of planes in a picture (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// OpenGL `GL_HALF_FLOAT` pixel data type constant (`0x140B`).
pub const GL_HALF_FLOAT: u32 = 0x140B;

/// 2x3 column-major identity matrix (`MATRIX2x3_IDENTITY`).
///
/// Layout: `[C0R0, C0R1, C1R0, C1R1, C2R0, C2R1]`.
pub const MATRIX2X3_IDENTITY: [f32; 6] = [
    1.0, 0.0,
    0.0, 1.0,
    0.0, 0.0,
];

/// Picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    /// Top line represents top, left column left (`ORIENT_TOP_LEFT` / `ORIENT_NORMAL`).
    #[default]
    TopLeft = 0,
    /// Flipped horizontally (`ORIENT_TOP_RIGHT` / `ORIENT_HFLIPPED`).
    TopRight = 1,
    /// Flipped vertically (`ORIENT_BOTTOM_LEFT` / `ORIENT_VFLIPPED`).
    BottomLeft = 2,
    /// Rotated 180 degrees (`ORIENT_BOTTOM_RIGHT` / `ORIENT_ROTATED_180`).
    BottomRight = 3,
    /// Transposed (`ORIENT_LEFT_TOP` / `ORIENT_TRANSPOSED`).
    LeftTop = 4,
    /// Rotated 90 degrees anti-clockwise (`ORIENT_LEFT_BOTTOM` / `ORIENT_ROTATED_270`).
    LeftBottom = 5,
    /// Rotated 90 degrees clockwise (`ORIENT_RIGHT_TOP` / `ORIENT_ROTATED_90`).
    RightTop = 6,
    /// Anti-transposed (`ORIENT_RIGHT_BOTTOM` / `ORIENT_ANTI_TRANSPOSED`).
    RightBottom = 7,
}

impl VideoOrientation {
    pub const NORMAL: Self = Self::TopLeft;
    pub const TRANSPOSED: Self = Self::LeftTop;
    pub const ANTI_TRANSPOSED: Self = Self::RightBottom;
    pub const HFLIPPED: Self = Self::TopRight;
    pub const VFLIPPED: Self = Self::BottomLeft;
    pub const ROTATED_180: Self = Self::BottomRight;
    pub const ROTATED_270: Self = Self::LeftBottom;
    pub const ROTATED_90: Self = Self::RightTop;
}

/// Stereoscopic multiview packing mode (`video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoMultiviewMode {
    /// No stereoscopy: 2D picture (`MULTIVIEW_2D`).
    #[default]
    TwoD = 0,
    /// Side-by-side with left eye first (`MULTIVIEW_STEREO_SBS`).
    StereoSbs = 1,
    /// Top-bottom with left eye first (`MULTIVIEW_STEREO_TB`).
    StereoTb = 2,
    /// Row sequential with left eye first (`MULTIVIEW_STEREO_ROW`).
    StereoRow = 3,
    /// Column sequential with left eye first (`MULTIVIEW_STEREO_COL`).
    StereoCol = 4,
    /// Frame sequential with left eye first (`MULTIVIEW_STEREO_FRAME`).
    StereoFrame = 5,
    /// Checkerboard pattern with left eye first (`MULTIVIEW_STEREO_CHECKERBOARD`).
    StereoCheckerboard = 6,
}

/// Stereoscopic display mode (`vlc_stereoscopic_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcStereoscopicMode {
    /// Automatic selection (`VIDEO_STEREO_OUTPUT_AUTO`).
    #[default]
    Auto = 0,
    /// Render stereoscopic output (`VIDEO_STEREO_OUTPUT_STEREO`).
    Stereo = 1,
    /// Render left eye only (`VIDEO_STEREO_OUTPUT_LEFT_ONLY`).
    LeftOnly = 2,
    /// Render right eye only (`VIDEO_STEREO_OUTPUT_RIGHT_ONLY`).
    RightOnly = 3,
    /// Render side-by-side (`VIDEO_STEREO_OUTPUT_SIDE_BY_SIDE`).
    SideBySide = 4,
}

/// Video format descriptor fields used by OpenGL import (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub orientation: VideoOrientation,
    pub multiview_mode: VideoMultiviewMode,
    /// Whether the format carries a color palette (`p_palette != NULL`).
    pub has_palette: bool,
}

/// Video picture passed to `VlcGlImporter::update` (`picture_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    /// Optional plane buffers / frame payloads passed to the interop backend.
    pub planes: Vec<VlcFrame>,
}

/// Per-plane OpenGL texture configuration (`struct vlc_gl_tex_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcGlTexCfg {
    /// Texture width scale factor (must have `den != 0`).
    pub w: VlcRational,
    /// Texture height scale factor (must have `den != 0`).
    pub h: VlcRational,
    pub internal: i32,
    pub format: u32,
    pub tex_type: u32,
}

impl Default for VlcGlTexCfg {
    fn default() -> Self {
        Self {
            w: VlcRational::new(1, 1),
            h: VlcRational::new(1, 1),
            internal: 0,
            format: 0,
            tex_type: 0,
        }
    }
}

/// Format of an OpenGL picture (`struct vlc_gl_format`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcGlFormat {
    pub fmt: VideoFormat,
    pub tex_target: u32,
    pub tex_count: usize,
    pub tex_widths: [i32; PICTURE_PLANE_MAX],
    pub tex_heights: [i32; PICTURE_PLANE_MAX],
    pub formats: [u32; PICTURE_PLANE_MAX],
    pub half_float: bool,
}

/// OpenGL picture state with texture handles and coordinate transform (`struct vlc_gl_picture`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlPicture {
    /// Texture handles for each plane.
    pub textures: [u32; PICTURE_PLANE_MAX],
    /// Column-major 2x3 matrix converting picture coords to texture coords:
    /// `[a, d, b, e, c, f]` where `tex_x = a*x + b*y + c`, `tex_y = d*x + e*y + f`.
    pub mtx: [f32; 6],
    /// True if `mtx` changed during the most recent `update()`.
    pub mtx_has_changed: bool,
}

impl Default for VlcGlPicture {
    fn default() -> Self {
        Self {
            textures: [0; PICTURE_PLANE_MAX],
            mtx: MATRIX2X3_IDENTITY,
            mtx_has_changed: false,
        }
    }
}

impl VlcGlPicture {
    /// Convert picture coordinates `(x, y)` in `[0, 1]` to texture coordinates
    /// (`vlc_gl_picture_ToTexCoords`).
    pub fn to_tex_coords(&self, pic_coords: [f32; 2]) -> [f32; 2] {
        let [a, d, b, e, c, f] = self.mtx;
        let [x, y] = pic_coords;
        [a * x + b * y + c, d * x + e * y + f]
    }

    /// Extract normalized 2x2 column-major direction matrix
    /// (`vlc_gl_picture_ComputeDirectionMatrix`).
    pub fn compute_direction_matrix(&self) -> [f32; 4] {
        let [ux, uy, vx, vy, _, _] = self.mtx;
        let unorm = (ux * ux + uy * uy).sqrt();
        let vnorm = (vx * vx + vy * vy).sqrt();
        let u_div = if unorm == 0.0 { 1.0 } else { unorm };
        let v_div = if vnorm == 0.0 { 1.0 } else { vnorm };
        [ux / u_div, uy / u_div, vx / v_div, vy / v_div]
    }
}

/// Callback operations implemented by an OpenGL interop backend (`struct vlc_gl_interop_ops`).
pub trait VlcGlInteropOps {
    /// Generate and optionally allocate textures for all planes (`vlc_gl_interop_GenerateTextures`).
    fn generate_textures(
        &mut self,
        _tex_target: u32,
        _tex_widths: &[i32],
        _tex_heights: &[i32],
        _textures: &mut [u32],
    ) -> VlcResult<()> {
        Ok(())
    }

    /// Deallocate and delete previously generated textures (`vlc_gl_interop_DeleteTextures`).
    fn delete_textures(&mut self, _textures: &mut [u32]) {}

    /// Upload picture planes into OpenGL textures (`ops->update_textures`).
    fn update_textures(
        &mut self,
        textures: &[u32],
        tex_widths: &[i32],
        tex_heights: &[i32],
        picture: &Picture,
        plane_offsets: Option<&[usize]>,
    ) -> VlcResult<()>;

    /// Optional dynamic 2x3 column-major texture transform matrix (`ops->get_transform_matrix`).
    fn get_transform_matrix(&self) -> Option<[f32; 6]> {
        None
    }
}

/// OpenGL interop state passed to `VlcGlImporter::new` (`struct vlc_gl_interop`).
pub struct VlcGlInterop {
    pub tex_target: u32,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    /// Set to `true` if textures are generated inside `update_textures` instead of upfront.
    pub handle_texs_gen: bool,
    pub texs: [VlcGlTexCfg; PICTURE_PLANE_MAX],
    pub tex_count: usize,
    pub ops: Box<dyn VlcGlInteropOps>,
}

impl fmt::Debug for VlcGlInterop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcGlInterop")
            .field("tex_target", &self.tex_target)
            .field("fmt_in", &self.fmt_in)
            .field("fmt_out", &self.fmt_out)
            .field("handle_texs_gen", &self.handle_texs_gen)
            .field("texs", &self.texs)
            .field("tex_count", &self.tex_count)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
struct LastSourceRect {
    x_offset: u32,
    y_offset: u32,
    visible_width: u32,
    visible_height: u32,
}

/// OpenGL picture importer (`struct vlc_gl_importer`).
pub struct VlcGlImporter {
    glfmt: VlcGlFormat,
    interop: VlcGlInterop,
    pic: VlcGlPicture,
    last_source: LastSourceRect,
    mtx_orientation: [f32; 6],
    mtx_coords_map: [f32; 6],
    mtx_transform: [f32; 6],
    mtx_transform_defined: bool,
    mtx_stereo: [f32; 6],
    pic_mtx_defined: bool,
}

impl fmt::Debug for VlcGlImporter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcGlImporter")
            .field("glfmt", &self.glfmt)
            .field("interop", &self.interop)
            .field("pic", &self.pic)
            .field("last_source", &self.last_source)
            .field("mtx_orientation", &self.mtx_orientation)
            .field("mtx_coords_map", &self.mtx_coords_map)
            .field("mtx_transform", &self.mtx_transform)
            .field("mtx_transform_defined", &self.mtx_transform_defined)
            .field("mtx_stereo", &self.mtx_stereo)
            .field("pic_mtx_defined", &self.pic_mtx_defined)
            .finish()
    }
}

impl Drop for VlcGlImporter {
    fn drop(&mut self) {
        if !self.interop.handle_texs_gen {
            let count = self.glfmt.tex_count.min(PICTURE_PLANE_MAX);
            self.interop
                .ops
                .delete_textures(&mut self.pic.textures[..count]);
            self.pic.textures[..count].fill(0);
        }
    }
}

/// Construct a 2x3 matrix in column-major order from row-major arguments:
///
/// ```text
/// / c0r0  c1r0  c2r0 \
/// \ c0r1  c1r1  c2r1 /
/// ```
pub const fn matrix_set(
    c0r0: f32,
    c1r0: f32,
    c2r0: f32,
    c0r1: f32,
    c1r1: f32,
    c2r1: f32,
) -> [f32; 6] {
    [c0r0, c0r1, c1r0, c1r1, c2r0, c2r1]
}

/// Build the orientation matrix mapping normalized picture coordinates to
/// texture coordinates (`InitOrientationMatrix`).
pub fn init_orientation_matrix(orientation: VideoOrientation) -> [f32; 6] {
    match orientation {
        VideoOrientation::TopLeft => MATRIX2X3_IDENTITY,
        // x = 1 - Y, y = X
        VideoOrientation::RightTop => matrix_set(
            0.0, -1.0, 1.0,
            1.0,  0.0, 0.0,
        ),
        // x = 1 - X, y = 1 - Y
        VideoOrientation::BottomRight => matrix_set(
            -1.0,  0.0, 1.0,
             0.0, -1.0, 1.0,
        ),
        // x = Y, y = 1 - X
        VideoOrientation::LeftBottom => matrix_set(
             0.0, 1.0, 0.0,
            -1.0, 0.0, 1.0,
        ),
        // x = 1 - X, y = Y
        VideoOrientation::TopRight => matrix_set(
            -1.0, 0.0, 1.0,
             0.0, 1.0, 0.0,
        ),
        // x = X, y = 1 - Y
        VideoOrientation::BottomLeft => matrix_set(
            1.0,  0.0, 0.0,
            0.0, -1.0, 1.0,
        ),
        // x = 1 - Y, y = 1 - X
        VideoOrientation::LeftTop => matrix_set(
             0.0, -1.0, 1.0,
            -1.0,  0.0, 1.0,
        ),
        // x = Y, y = X
        VideoOrientation::RightBottom => matrix_set(
            0.0, 1.0, 0.0,
            1.0, 0.0, 0.0,
        ),
    }
}

/// Compute `out = a * b` as if the 2x3 column-major matrices were expanded to
/// 3x3 with `[0, 0, 1]` as the last row (`MatrixMultiply`).
pub fn matrix_multiply(a: &[f32; 6], b: &[f32; 6]) -> [f32; 6] {
    let mut out = [0.0f32; 6];
    for i in 0..3 {
        for j in 0..2 {
            out[i * 2 + j] = a[j] * b[i * 2] + a[2 + j] * b[i * 2 + 1];
        }
    }
    // Multiply the last implicit row [0 0 1] of b, expanded to 3x3.
    out[4] += a[4];
    out[5] += a[5];
    out
}

impl VlcGlImporter {
    /// Create a new OpenGL picture importer (`vlc_gl_importer_New`).
    pub fn new(mut interop: VlcGlInterop) -> VlcResult<Self> {
        if interop.fmt_out.has_palette {
            return Err(VlcError::Unsupported(
                "paletted video formats are not supported by OpenGL importer".into(),
            ));
        }
        if interop.tex_count > PICTURE_PLANE_MAX {
            return Err(VlcError::InvalidArg(format!(
                "tex_count {} exceeds PICTURE_PLANE_MAX ({PICTURE_PLANE_MAX})",
                interop.tex_count
            )));
        }
        for j in 0..interop.tex_count {
            if interop.texs[j].w.den == 0 || interop.texs[j].h.den == 0 {
                return Err(VlcError::InvalidArg(format!(
                    "texture plane {j} has zero scale denominator"
                )));
            }
        }

        let mut glfmt = VlcGlFormat {
            fmt: interop.fmt_out.clone(),
            tex_target: interop.tex_target,
            tex_count: interop.tex_count,
            tex_widths: [0; PICTURE_PLANE_MAX],
            tex_heights: [0; PICTURE_PLANE_MAX],
            formats: [0; PICTURE_PLANE_MAX],
            half_float: interop.texs[0].tex_type == GL_HALF_FLOAT,
        };

        let mtx_orientation = init_orientation_matrix(glfmt.fmt.orientation);

        let vis_w = u64::from(interop.fmt_out.visible_width) + u64::from(interop.fmt_out.x_offset);
        let vis_h = u64::from(interop.fmt_out.visible_height) + u64::from(interop.fmt_out.y_offset);

        for j in 0..interop.tex_count {
            let w = (vis_w * u64::from(interop.texs[j].w.num) / u64::from(interop.texs[j].w.den))
                as i32;
            let h = (vis_h * u64::from(interop.texs[j].h.num) / u64::from(interop.texs[j].h.den))
                as i32;
            glfmt.tex_widths[j] = w;
            glfmt.tex_heights[j] = h;
            glfmt.formats[j] = interop.texs[j].format;
        }

        let mut pic = VlcGlPicture::default();
        if !interop.handle_texs_gen {
            let count = glfmt.tex_count;
            interop.ops.generate_textures(
                glfmt.tex_target,
                &glfmt.tex_widths[..count],
                &glfmt.tex_heights[..count],
                &mut pic.textures[..count],
            )?;
        }

        Ok(Self {
            glfmt,
            interop,
            pic,
            last_source: LastSourceRect::default(),
            mtx_orientation,
            mtx_coords_map: MATRIX2X3_IDENTITY,
            mtx_transform: [0.0; 6],
            mtx_transform_defined: false,
            mtx_stereo: MATRIX2X3_IDENTITY,
            pic_mtx_defined: false,
        })
    }

    /// Delete the importer and release generated textures (`vlc_gl_importer_Delete`).
    pub fn delete(self) {
        drop(self);
    }

    /// Select the eye to import from stereoscopic pictures (`vlc_gl_importer_SetStereoMode`).
    ///
    /// By default, both eyes are imported.
    pub fn set_stereo_mode(&mut self, stereo_mode: VlcStereoscopicMode) {
        self.mtx_stereo = MATRIX2X3_IDENTITY;
        self.pic_mtx_defined = false; // compute it again

        // The left eye is in the first half of the texture.
        let start = match stereo_mode {
            VlcStereoscopicMode::Auto | VlcStereoscopicMode::LeftOnly => 0.0f32,
            VlcStereoscopicMode::RightOnly => 0.5f32,
            _ => return, // both eyes
        };

        match self.glfmt.fmt.multiview_mode {
            VideoMultiviewMode::StereoSbs => {
                self.mtx_stereo = matrix_set(
                    0.5, 0.0, start,
                    0.0, 1.0, 0.0,
                );
            }
            VideoMultiviewMode::StereoTb => {
                self.mtx_stereo = matrix_set(
                    1.0, 0.0, 0.0,
                    0.0, 0.5, start,
                );
            }
            _ => {}
        }
    }

    fn update_picture_matrix(&mut self) {
        // tmp = mtx_coords_map * mtx_orientation
        let tmp = matrix_multiply(&self.mtx_coords_map, &self.mtx_orientation);

        let inner = if self.mtx_transform_defined {
            // transformed = mtx_transform * tmp
            matrix_multiply(&self.mtx_transform, &tmp)
        } else {
            tmp
        };

        // mtx_all = mtx_stereo * in
        self.pic.mtx = matrix_multiply(&self.mtx_stereo, &inner);
    }

    /// Upload a `Picture` to OpenGL textures and refresh the picture transform matrix
    /// (`vlc_gl_importer_Update`).
    pub fn update(&mut self, picture: &Picture) -> VlcResult<()> {
        let source = &picture.format;
        let mut mtx_changed = false;

        if !self.pic_mtx_defined
            || source.x_offset != self.last_source.x_offset
            || source.y_offset != self.last_source.y_offset
            || source.visible_width != self.last_source.visible_width
            || source.visible_height != self.last_source.visible_height
        {
            if self.interop.texs[0].w.num == 0 || self.interop.texs[0].h.num == 0 {
                return Err(VlcError::InvalidArg(
                    "plane 0 texture scale numerator must be non-zero".into(),
                ));
            }

            self.mtx_coords_map = [0.0; 6];

            // The transformation is the same for all planes, even with power-of-two textures.
            let scale_w = ((self.glfmt.tex_widths[0].max(0) as u64)
                * u64::from(self.interop.texs[0].w.den)
                / u64::from(self.interop.texs[0].w.num)) as f32;
            let scale_h = ((self.glfmt.tex_heights[0].max(0) as u64)
                * u64::from(self.interop.texs[0].h.den)
                / u64::from(self.interop.texs[0].h.num)) as f32;

            let left = source.x_offset as f32 / scale_w;
            let top = source.y_offset as f32 / scale_h;
            let right = (u64::from(source.x_offset) + u64::from(source.visible_width)) as f32 / scale_w;
            let bottom = (u64::from(source.y_offset) + u64::from(source.visible_height)) as f32 / scale_h;

            // matrix = / (r-l)   0     l \
            //          \   0   (b-t)   t /
            // Stored in column-major order.
            self.mtx_coords_map[0] = right - left;
            self.mtx_coords_map[3] = bottom - top;
            self.mtx_coords_map[4] = left;
            self.mtx_coords_map[5] = top;

            mtx_changed = true;

            self.last_source = LastSourceRect {
                x_offset: source.x_offset,
                y_offset: source.y_offset,
                visible_width: source.visible_width,
                visible_height: source.visible_height,
            };
        }

        // Update the texture
        let count = self.glfmt.tex_count.min(PICTURE_PLANE_MAX);
        let update_res = self.interop.ops.update_textures(
            &self.pic.textures[..count],
            &self.glfmt.tex_widths[..count],
            &self.glfmt.tex_heights[..count],
            picture,
            None,
        );

        if let Some(tm) = self.interop.ops.get_transform_matrix() {
            self.mtx_transform = tm;
            self.mtx_transform_defined = true;
            mtx_changed = true;
        } else if self.mtx_transform_defined {
            self.mtx_transform_defined = false;
            mtx_changed = true;
        }

        if !self.pic_mtx_defined || mtx_changed {
            self.update_picture_matrix();
            self.pic_mtx_defined = true;
            self.pic.mtx_has_changed = true;
        } else {
            self.pic.mtx_has_changed = false;
        }

        update_res
    }

    /// Borrow the OpenGL picture format computed at importer creation.
    pub fn gl_format(&self) -> &VlcGlFormat {
        &self.glfmt
    }

    /// Borrow the current OpenGL picture state (textures and transform matrix).
    pub fn picture(&self) -> &VlcGlPicture {
        &self.pic
    }

    /// Borrow the underlying interop object.
    pub fn interop(&self) -> &VlcGlInterop {
        &self.interop
    }

    /// Mutably borrow the underlying interop object.
    pub fn interop_mut(&mut self) -> &mut VlcGlInterop {
        &mut self.interop
    }
}

/// Functional wrapper matching `vlc_gl_importer_New`.
pub fn vlc_gl_importer_new(interop: VlcGlInterop) -> VlcResult<VlcGlImporter> {
    VlcGlImporter::new(interop)
}

/// Functional wrapper matching `vlc_gl_importer_Delete`.
pub fn vlc_gl_importer_delete(importer: VlcGlImporter) {
    importer.delete();
}

/// Functional wrapper matching `vlc_gl_importer_SetStereoMode`.
pub fn vlc_gl_importer_set_stereo_mode(
    importer: &mut VlcGlImporter,
    stereo_mode: VlcStereoscopicMode,
) {
    importer.set_stereo_mode(stereo_mode);
}

/// Functional wrapper matching `vlc_gl_importer_Update`.
pub fn vlc_gl_importer_update(
    importer: &mut VlcGlImporter,
    picture: &Picture,
) -> VlcResult<()> {
    importer.update(picture)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[derive(Default)]
    struct MockOpsState {
        generated_calls: usize,
        deleted_calls: usize,
        update_calls: usize,
        last_textures: Vec<u32>,
        last_widths: Vec<i32>,
        last_heights: Vec<i32>,
        transform_matrix: Option<[f32; 6]>,
        fail_update: bool,
    }

    struct MockOps {
        state: Rc<std::cell::RefCell<MockOpsState>>,
    }

    impl VlcGlInteropOps for MockOps {
        fn generate_textures(
            &mut self,
            _tex_target: u32,
            _tex_widths: &[i32],
            _tex_heights: &[i32],
            textures: &mut [u32],
        ) -> VlcResult<()> {
            let mut s = self.state.borrow_mut();
            s.generated_calls += 1;
            for (idx, tex) in textures.iter_mut().enumerate() {
                *tex = (idx as u32) + 100;
            }
            Ok(())
        }

        fn delete_textures(&mut self, textures: &mut [u32]) {
            let mut s = self.state.borrow_mut();
            s.deleted_calls += 1;
            s.last_textures = textures.to_vec();
        }

        fn update_textures(
            &mut self,
            textures: &[u32],
            tex_widths: &[i32],
            tex_heights: &[i32],
            _picture: &Picture,
            _plane_offsets: Option<&[usize]>,
        ) -> VlcResult<()> {
            let mut s = self.state.borrow_mut();
            s.update_calls += 1;
            s.last_textures = textures.to_vec();
            s.last_widths = tex_widths.to_vec();
            s.last_heights = tex_heights.to_vec();
            if s.fail_update {
                Err(VlcError::Generic("simulated upload error".into()))
            } else {
                Ok(())
            }
        }

        fn get_transform_matrix(&self) -> Option<[f32; 6]> {
            self.state.borrow().transform_matrix
        }
    }

    fn approx_eq_slice(a: &[f32], b: &[f32]) -> bool {
        a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 1e-6)
    }

    fn make_i420_interop(
        state: Rc<std::cell::RefCell<MockOpsState>>,
        orientation: VideoOrientation,
        multiview_mode: VideoMultiviewMode,
    ) -> VlcGlInterop {
        let fmt = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 1936,
            height: 1088,
            x_offset: 8,
            y_offset: 4,
            visible_width: 1920,
            visible_height: 1080,
            orientation,
            multiview_mode,
            has_palette: false,
        };
        let mut texs = [VlcGlTexCfg::default(); PICTURE_PLANE_MAX];
        texs[0] = VlcGlTexCfg {
            w: VlcRational::new(1, 1),
            h: VlcRational::new(1, 1),
            internal: 0x1903,
            format: 0x1903,
            tex_type: GL_HALF_FLOAT,
        };
        texs[1] = VlcGlTexCfg {
            w: VlcRational::new(1, 2),
            h: VlcRational::new(1, 2),
            internal: 0x1903,
            format: 0x1903,
            tex_type: GL_HALF_FLOAT,
        };
        texs[2] = texs[1];

        VlcGlInterop {
            tex_target: 0x0DE1,
            fmt_in: fmt.clone(),
            fmt_out: fmt,
            handle_texs_gen: false,
            texs,
            tex_count: 3,
            ops: Box::new(MockOps { state }),
        }
    }

    #[test]
    fn test_orientation_matrices_transform_coordinates() {
        let cases = [
            (VideoOrientation::NORMAL, [0.25, 0.75], [0.25, 0.75]),
            (VideoOrientation::ROTATED_90, [0.25, 0.75], [0.25, 0.25]),
            (VideoOrientation::ROTATED_180, [0.25, 0.75], [0.75, 0.25]),
            (VideoOrientation::ROTATED_270, [0.25, 0.75], [0.75, 0.75]),
            (VideoOrientation::HFLIPPED, [0.25, 0.75], [0.75, 0.75]),
            (VideoOrientation::VFLIPPED, [0.25, 0.75], [0.25, 0.25]),
            (VideoOrientation::TRANSPOSED, [0.25, 0.75], [0.25, 0.75]),
            (VideoOrientation::ANTI_TRANSPOSED, [0.25, 0.75], [0.75, 0.25]),
        ];

        for (orient, pt, expected) in cases {
            let pic = VlcGlPicture {
                mtx: init_orientation_matrix(orient),
                ..Default::default()
            };
            let out = pic.to_tex_coords(pt);
            assert!(
                approx_eq_slice(&out, &expected),
                "orientation {orient:?}: got {out:?}, expected {expected:?}"
            );
        }
    }

    #[test]
    fn test_matrix_multiply_affine_composition() {
        // Scale by (0.5, 0.5) and translate by (0.25, 0.1)
        let a = matrix_set(0.5, 0.0, 0.25, 0.0, 0.5, 0.1);
        assert!(approx_eq_slice(
            &matrix_multiply(&a, &MATRIX2X3_IDENTITY),
            &a
        ));
        assert!(approx_eq_slice(
            &matrix_multiply(&MATRIX2X3_IDENTITY, &a),
            &a
        ));

        let rot90 = init_orientation_matrix(VideoOrientation::ROTATED_90);
        let composed = matrix_multiply(&a, &rot90);
        // First apply rot90 to (0.0, 1.0) -> (0.0, 0.0), then scale/translate -> (0.25, 0.1)
        let pic = VlcGlPicture {
            mtx: composed,
            ..Default::default()
        };
        assert!(approx_eq_slice(&pic.to_tex_coords([0.0, 1.0]), &[0.25, 0.1]));
        // First apply rot90 to (1.0, 0.0) -> (1.0, 1.0), then scale/translate -> (0.75, 0.6)
        assert!(approx_eq_slice(&pic.to_tex_coords([1.0, 0.0]), &[0.75, 0.6]));
    }

    #[test]
    fn test_importer_new_update_padding_and_caching() {
        let state = Rc::new(std::cell::RefCell::new(MockOpsState::default()));
        let interop = make_i420_interop(state.clone(), VideoOrientation::NORMAL, VideoMultiviewMode::TwoD);
        let mut importer = vlc_gl_importer_new(interop).expect("importer creation");

        assert!(importer.gl_format().half_float);
        assert_eq!(&importer.gl_format().tex_widths[..3], &[1928, 964, 964]);
        assert_eq!(&importer.gl_format().tex_heights[..3], &[1084, 542, 542]);
        assert_eq!(&importer.picture().textures[..3], &[100, 101, 102]);
        assert_eq!(state.borrow().generated_calls, 1);

        let mut pic = Picture {
            format: importer.gl_format().fmt.clone(),
            planes: Vec::new(),
        };
        vlc_gl_importer_update(&mut importer, &pic).unwrap();
        assert!(importer.picture().mtx_has_changed);

        let expected_left = 8.0f32 / 1928.0f32;
        let expected_top = 4.0f32 / 1084.0f32;
        let expected_right = 1928.0f32 / 1928.0f32;
        let expected_bottom = 1084.0f32 / 1084.0f32;
        assert!(approx_eq_slice(
            &importer.picture().to_tex_coords([0.0, 0.0]),
            &[expected_left, expected_top]
        ));
        assert!(approx_eq_slice(
            &importer.picture().to_tex_coords([1.0, 1.0]),
            &[expected_right, expected_bottom]
        ));

        // Unchanged source dimensions -> mtx_has_changed is false
        vlc_gl_importer_update(&mut importer, &pic).unwrap();
        assert!(!importer.picture().mtx_has_changed);

        // Changed visible width -> mtx_has_changed becomes true again
        pic.format.visible_width = 1900;
        vlc_gl_importer_update(&mut importer, &pic).unwrap();
        assert!(importer.picture().mtx_has_changed);

        vlc_gl_importer_delete(importer);
        assert_eq!(state.borrow().deleted_calls, 1);
    }

    #[test]
    fn test_stereo_mode_and_dynamic_transform_matrix() {
        let state = Rc::new(std::cell::RefCell::new(MockOpsState::default()));
        let interop = make_i420_interop(
            state.clone(),
            VideoOrientation::NORMAL,
            VideoMultiviewMode::StereoSbs,
        );
        let mut importer = VlcGlImporter::new(interop).unwrap();
        // Override offsets to 0 for clean unit-square stereo math.
        let pic = Picture {
            format: VideoFormat {
                x_offset: 0,
                y_offset: 0,
                visible_width: 1928,
                visible_height: 1084,
                ..importer.gl_format().fmt.clone()
            },
            planes: Vec::new(),
        };

        vlc_gl_importer_set_stereo_mode(&mut importer, VlcStereoscopicMode::LeftOnly);
        importer.update(&pic).unwrap();
        assert!(importer.picture().mtx_has_changed);
        assert!(approx_eq_slice(&importer.picture().to_tex_coords([1.0, 1.0]), &[0.5, 1.0]));

        vlc_gl_importer_set_stereo_mode(&mut importer, VlcStereoscopicMode::RightOnly);
        importer.update(&pic).unwrap();
        assert!(importer.picture().mtx_has_changed);
        assert!(approx_eq_slice(&importer.picture().to_tex_coords([0.0, 0.0]), &[0.5, 0.0]));
        assert!(approx_eq_slice(&importer.picture().to_tex_coords([1.0, 1.0]), &[1.0, 1.0]));

        // Dynamic transform matrix appears, then disappears
        state.borrow_mut().transform_matrix = Some(matrix_set(1.0, 0.0, 0.0, 0.0, -1.0, 1.0));
        importer.update(&pic).unwrap();
        assert!(importer.picture().mtx_has_changed);
        assert!(approx_eq_slice(&importer.picture().to_tex_coords([0.0, 0.0]), &[0.5, 1.0]));

        state.borrow_mut().transform_matrix = None;
        importer.update(&pic).unwrap();
        assert!(importer.picture().mtx_has_changed);
        assert!(approx_eq_slice(&importer.picture().to_tex_coords([0.0, 0.0]), &[0.5, 0.0]));
    }

    #[test]
    fn test_validation_and_handle_texs_gen_lifecycle() {
        let state = Rc::new(std::cell::RefCell::new(MockOpsState::default()));
        let mut interop = make_i420_interop(state.clone(), VideoOrientation::NORMAL, VideoMultiviewMode::TwoD);
        interop.fmt_out.has_palette = true;
        assert!(matches!(VlcGlImporter::new(interop), Err(VlcError::Unsupported(_))));

        struct NoTexGenOps(Rc<Cell<usize>>);
        impl VlcGlInteropOps for NoTexGenOps {
            fn generate_textures(
                &mut self,
                _: u32,
                _: &[i32],
                _: &[i32],
                _: &mut [u32],
            ) -> VlcResult<()> {
                self.0.set(self.0.get() + 1);
                Ok(())
            }
            fn delete_textures(&mut self, _: &mut [u32]) {
                self.0.set(self.0.get() + 1);
            }
            fn update_textures(
                &mut self,
                _: &[u32],
                _: &[i32],
                _: &[i32],
                _: &Picture,
                _: Option<&[usize]>,
            ) -> VlcResult<()> {
                Ok(())
            }
        }

        let gen_del_calls = Rc::new(Cell::new(0));
        let mut interop = make_i420_interop(state.clone(), VideoOrientation::NORMAL, VideoMultiviewMode::TwoD);
        interop.handle_texs_gen = true;
        interop.ops = Box::new(NoTexGenOps(gen_del_calls.clone()));
        let importer = VlcGlImporter::new(interop).unwrap();
        drop(importer);
        assert_eq!(gen_del_calls.get(), 0);

        state.borrow_mut().fail_update = true;
        let interop_fail = make_i420_interop(state, VideoOrientation::NORMAL, VideoMultiviewMode::TwoD);
        let mut importer_fail = VlcGlImporter::new(interop_fail).unwrap();
        let pic = Picture {
            format: importer_fail.gl_format().fmt.clone(),
            planes: Vec::new(),
        };
        assert!(importer_fail.update(&pic).is_err());
        assert!(importer_fail.picture().mtx_has_changed);
    }
}
