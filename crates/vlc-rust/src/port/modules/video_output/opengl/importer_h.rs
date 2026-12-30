//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/importer.h`.
//!
//! Upstream file: `modules/video_output/opengl/importer.h`
//! Copyright (C) 2020-2021 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License as published by the Free
//! Software Foundation; either version 2.1 of the License, or (at your option)
//! any later version (LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! An importer uses a [`VlcGlInterop`] to convert a [`VlcPicture`] (`picture_t`)
//! into a valid [`VlcGlPicture`] (`vlc_gl_picture`), with all necessary 2D affine
//! texture-coordinate transformations (orientation, crop/padding, interop
//! transform matrix, and stereoscopic eye selection) computed.

use crate::prelude::*;

/// Maximum number of picture planes supported (`PICTURE_PLANE_MAX`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// OpenGL constant for 2D textures (`GL_TEXTURE_2D`).
pub const GL_TEXTURE_2D: u32 = 0x0DE1;

/// OpenGL constant for 16-bit half-float pixel component type (`GL_HALF_FLOAT`).
pub const GL_HALF_FLOAT: u32 = 0x140B;

/// Column-major 2x3 identity matrix representing the upper two rows of a 3x3
/// affine transformation matrix with implicit bottom row `[0, 0, 1]`.
pub const MATRIX2X3_IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// Stereoscopic display mode (`vlc_stereoscopic_mode_t` from `vlc_vout.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcStereoscopicMode {
    #[default]
    Auto = 0,
    Stereo = 1,
    LeftOnly = 2,
    RightOnly = 3,
    SideBySide = 4,
}

impl VlcStereoscopicMode {
    /// Maximum defined stereoscopic output mode (`VIDEO_STEREO_OUTPUT_MAX`).
    pub const MAX: Self = Self::SideBySide;
}

/// Video picture orientation (`video_orientation_t` from `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    Rotated90,
    Rotated180,
    Rotated270,
    HFlipped,
    VFlipped,
    Transposed,
    AntiTransposed,
}

/// Multiview / stereoscopic layout mode (`video_multiview_mode_t` from `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoMultiviewMode {
    #[default]
    Mode2D,
    StereoSbs,
    StereoTb,
    StereoRow,
    StereoCol,
    StereoFrame,
    StereoCheckerboard,
}

/// Video format description (`video_format_t` subset needed by the GL importer).
#[derive(Debug, Clone, PartialEq, Eq)]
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
    pub has_palette: bool,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            orientation: VideoOrientation::Normal,
            multiview_mode: VideoMultiviewMode::Mode2D,
            has_palette: false,
        }
    }
}

/// Picture container passed to the importer (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPicture {
    pub format: VideoFormat,
    pub frame: VlcFrame,
}

impl VlcPicture {
    /// Creates a new [`VlcPicture`] with the given format and frame data.
    pub fn new(format: VideoFormat, frame: VlcFrame) -> Self {
        Self { format, frame }
    }
}

/// Format of an OpenGL picture (`struct vlc_gl_format`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcGlFormat {
    pub fmt: VideoFormat,
    pub tex_target: u32,
    pub tex_count: usize,
    pub tex_widths: [u32; PICTURE_PLANE_MAX],
    pub tex_heights: [u32; PICTURE_PLANE_MAX],
    pub formats: [u32; PICTURE_PLANE_MAX],
    pub half_float: bool,
}

impl Default for VlcGlFormat {
    fn default() -> Self {
        Self {
            fmt: VideoFormat::default(),
            tex_target: GL_TEXTURE_2D,
            tex_count: 0,
            tex_widths: [0; PICTURE_PLANE_MAX],
            tex_heights: [0; PICTURE_PLANE_MAX],
            formats: [0; PICTURE_PLANE_MAX],
            half_float: false,
        }
    }
}

/// Imported OpenGL picture state (`struct vlc_gl_picture`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlPicture {
    pub textures: [u32; PICTURE_PLANE_MAX],
    /// Column-major 2x3 affine matrix `[a, d, b, e, c, f]` mapping picture
    /// coordinates `[0, 1]^2` to texture coordinates.
    pub mtx: [f32; 6],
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

/// Per-plane texture descriptor in `struct vlc_gl_interop`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct GlTexturePlane {
    pub w: VlcRational,
    pub h: VlcRational,
    pub format: u32,
    pub tex_type: u32,
}

impl Default for GlTexturePlane {
    fn default() -> Self {
        Self {
            w: VlcRational::new(1, 1),
            h: VlcRational::new(1, 1),
            format: 0,
            tex_type: 0,
        }
    }
}

/// Operations implemented by an OpenGL interop backend (`struct vlc_gl_interop_ops`).
pub trait GlInteropOps {
    /// Generates GPU texture handles for each plane when `handle_texs_gen` is `false`.
    fn generate_textures(
        &mut self,
        _tex_widths: &[u32],
        _tex_heights: &[u32],
        textures: &mut [u32],
    ) -> VlcResult<()> {
        for (idx, tex) in textures.iter_mut().enumerate() {
            *tex = (idx as u32) + 1;
        }
        Ok(())
    }

    /// Deletes previously generated GPU texture handles when `handle_texs_gen` is `false`.
    fn delete_textures(&mut self, textures: &[u32]) {
        let _ = textures;
    }

    /// Uploads or binds `picture` into `textures` for the configured plane dimensions.
    fn update_textures(
        &mut self,
        textures: &[u32],
        tex_widths: &[u32],
        tex_heights: &[u32],
        picture: &VlcPicture,
    ) -> VlcResult<()>;

    /// Returns an optional column-major 2x3 transform matrix from the interop.
    fn get_transform_matrix(&self) -> Option<[f32; 6]> {
        None
    }
}

/// OpenGL interop context (`struct vlc_gl_interop`) consumed by [`VlcGlImporter`].
pub struct VlcGlInterop {
    pub fmt_out: VideoFormat,
    pub tex_target: u32,
    pub tex_count: usize,
    pub texs: [GlTexturePlane; PICTURE_PLANE_MAX],
    pub handle_texs_gen: bool,
    pub ops: Box<dyn GlInteropOps>,
}

impl VlcGlInterop {
    /// Creates a new [`VlcGlInterop`] descriptor with the supplied ops backend.
    pub fn new(
        fmt_out: VideoFormat,
        tex_target: u32,
        tex_count: usize,
        texs: [GlTexturePlane; PICTURE_PLANE_MAX],
        handle_texs_gen: bool,
        ops: Box<dyn GlInteropOps>,
    ) -> Self {
        Self {
            fmt_out,
            tex_target,
            tex_count,
            texs,
            handle_texs_gen,
            ops,
        }
    }
}

#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
struct LastSourceCrop {
    x_offset: u32,
    y_offset: u32,
    visible_width: u32,
    visible_height: u32,
}

/// OpenGL picture importer (`struct vlc_gl_importer`).
///
/// Uses a [`VlcGlInterop`] to convert [`VlcPicture`] inputs into a [`VlcGlPicture`]
/// with texture handles and the combined 2x3 column-major texture coordinate
/// transformation matrix computed.
pub struct VlcGlImporter {
    glfmt: VlcGlFormat,
    interop: VlcGlInterop,
    pic: VlcGlPicture,
    last_source: LastSourceCrop,
    mtx_orientation: [f32; 6],
    mtx_coords_map: [f32; 6],
    mtx_transform: [f32; 6],
    mtx_transform_defined: bool,
    mtx_stereo: [f32; 6],
    pic_mtx_defined: bool,
}

impl VlcGlImporter {
    /// Creates a new OpenGL importer (`vlc_gl_importer_New`).
    pub fn new(mut interop: VlcGlInterop) -> VlcResult<Self> {
        if interop.fmt_out.has_palette {
            return Err(VlcError::InvalidArg(
                "palettized video formats are not supported by vlc_gl_importer".to_string(),
            ));
        }
        if interop.tex_count == 0 || interop.tex_count > PICTURE_PLANE_MAX {
            return Err(VlcError::InvalidArg(format!(
                "invalid tex_count {} (expected 1..={PICTURE_PLANE_MAX})",
                interop.tex_count
            )));
        }

        let mut glfmt = VlcGlFormat {
            fmt: interop.fmt_out.clone(),
            tex_target: interop.tex_target,
            tex_count: interop.tex_count,
            half_float: interop.texs[0].tex_type == GL_HALF_FLOAT,
            ..VlcGlFormat::default()
        };

        let base_w = interop
            .fmt_out
            .visible_width
            .saturating_add(interop.fmt_out.x_offset);
        let base_h = interop
            .fmt_out
            .visible_height
            .saturating_add(interop.fmt_out.y_offset);

        for j in 0..interop.tex_count {
            let plane = &interop.texs[j];
            if plane.w.den == 0 || plane.h.den == 0 {
                return Err(VlcError::InvalidArg(format!(
                    "plane {j} has zero texture ratio denominator"
                )));
            }
            glfmt.tex_widths[j] = base_w.saturating_mul(plane.w.num) / plane.w.den;
            glfmt.tex_heights[j] = base_h.saturating_mul(plane.h.num) / plane.h.den;
            glfmt.formats[j] = plane.format;
        }

        let mut pic = VlcGlPicture::default();
        if !interop.handle_texs_gen {
            let count = interop.tex_count;
            interop.ops.generate_textures(
                &glfmt.tex_widths[..count],
                &glfmt.tex_heights[..count],
                &mut pic.textures[..count],
            )?;
        }

        let mtx_orientation = orientation_matrix(glfmt.fmt.orientation);

        Ok(Self {
            glfmt,
            interop,
            pic,
            last_source: LastSourceCrop::default(),
            mtx_orientation,
            mtx_coords_map: MATRIX2X3_IDENTITY,
            mtx_transform: MATRIX2X3_IDENTITY,
            mtx_transform_defined: false,
            mtx_stereo: MATRIX2X3_IDENTITY,
            pic_mtx_defined: false,
        })
    }

    /// Selects the stereoscopic eye to import (`vlc_gl_importer_SetStereoMode`).
    ///
    /// By default, both eyes are imported (identity transform).
    pub fn set_stereo_mode(&mut self, stereo_mode: VlcStereoscopicMode) {
        self.mtx_stereo = MATRIX2X3_IDENTITY;
        self.pic_mtx_defined = false;

        let start = match stereo_mode {
            VlcStereoscopicMode::Auto | VlcStereoscopicMode::LeftOnly => 0.0f32,
            VlcStereoscopicMode::RightOnly => 0.5f32,
            VlcStereoscopicMode::Stereo | VlcStereoscopicMode::SideBySide => return,
        };

        match self.glfmt.fmt.multiview_mode {
            VideoMultiviewMode::StereoSbs => {
                self.mtx_stereo = matrix_from_rows(0.5, 0.0, start, 0.0, 1.0, 0.0);
            }
            VideoMultiviewMode::StereoTb => {
                self.mtx_stereo = matrix_from_rows(1.0, 0.0, 0.0, 0.0, 0.5, start);
            }
            _ => {}
        }
    }

    /// Imports and updates the OpenGL textures and transformation matrix for `picture`
    /// (`vlc_gl_importer_Update`).
    pub fn update(&mut self, picture: &VlcPicture) -> VlcResult<()> {
        let source = &picture.format;
        let mut mtx_changed = false;

        let crop_changed = source.x_offset != self.last_source.x_offset
            || source.y_offset != self.last_source.y_offset
            || source.visible_width != self.last_source.visible_width
            || source.visible_height != self.last_source.visible_height;

        if !self.pic_mtx_defined || crop_changed {
            let plane0 = &self.interop.texs[0];
            if plane0.w.num == 0
                || plane0.h.num == 0
                || self.glfmt.tex_widths[0] == 0
                || self.glfmt.tex_heights[0] == 0
            {
                return Err(VlcError::InvalidArg(
                    "plane 0 texture scale cannot be zero".to_string(),
                ));
            }

            let scale_w =
                self.glfmt.tex_widths[0] as f32 * plane0.w.den as f32 / plane0.w.num as f32;
            let scale_h =
                self.glfmt.tex_heights[0] as f32 * plane0.h.den as f32 / plane0.h.num as f32;

            let left = source.x_offset as f32 / scale_w;
            let top = source.y_offset as f32 / scale_h;
            let right = (source.x_offset + source.visible_width) as f32 / scale_w;
            let bottom = (source.y_offset + source.visible_height) as f32 / scale_h;

            self.mtx_coords_map = [
                right - left,
                0.0,
                0.0,
                bottom - top,
                left,
                top,
            ];
            mtx_changed = true;

            self.last_source = LastSourceCrop {
                x_offset: source.x_offset,
                y_offset: source.y_offset,
                visible_width: source.visible_width,
                visible_height: source.visible_height,
            };
        }

        let count = self.glfmt.tex_count;
        self.interop.ops.update_textures(
            &self.pic.textures[..count],
            &self.glfmt.tex_widths[..count],
            &self.glfmt.tex_heights[..count],
            picture,
        )?;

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

        Ok(())
    }

    /// Returns the resolved OpenGL picture format.
    pub fn format(&self) -> &VlcGlFormat {
        &self.glfmt
    }

    /// Returns the current imported OpenGL picture state (textures and matrix).
    pub fn picture(&self) -> &VlcGlPicture {
        &self.pic
    }

    /// Returns a reference to the underlying interop context.
    pub fn interop(&self) -> &VlcGlInterop {
        &self.interop
    }

    fn update_picture_matrix(&mut self) {
        let tmp = matrix_multiply(&self.mtx_coords_map, &self.mtx_orientation);
        let combined = if self.mtx_transform_defined {
            matrix_multiply(&self.mtx_transform, &tmp)
        } else {
            tmp
        };
        self.pic.mtx = matrix_multiply(&self.mtx_stereo, &combined);
    }
}

impl Drop for VlcGlImporter {
    fn drop(&mut self) {
        if !self.interop.handle_texs_gen {
            let count = self.glfmt.tex_count.min(PICTURE_PLANE_MAX);
            self.interop.ops.delete_textures(&self.pic.textures[..count]);
        }
    }
}

/// Allocates and initializes a new [`VlcGlImporter`] (`vlc_gl_importer_New`).
pub fn vlc_gl_importer_new(interop: VlcGlInterop) -> VlcResult<VlcGlImporter> {
    VlcGlImporter::new(interop)
}

/// Destroys a [`VlcGlImporter`] and releases its textures (`vlc_gl_importer_Delete`).
pub fn vlc_gl_importer_delete(importer: VlcGlImporter) {
    drop(importer);
}

/// Selects the eye to import from stereo pictures (`vlc_gl_importer_SetStereoMode`).
pub fn vlc_gl_importer_set_stereo_mode(
    importer: &mut VlcGlImporter,
    stereo_mode: VlcStereoscopicMode,
) {
    importer.set_stereo_mode(stereo_mode);
}

/// Updates the importer with a new picture (`vlc_gl_importer_Update`).
pub fn vlc_gl_importer_update(
    importer: &mut VlcGlImporter,
    picture: &VlcPicture,
) -> VlcResult<()> {
    importer.update(picture)
}

/// Builds a column-major 2x3 matrix from row-major coefficients:
/// `[c0r0, c1r0, c2r0]` (top row), `[c0r1, c1r1, c2r1]` (bottom row).
const fn matrix_from_rows(
    c0r0: f32,
    c1r0: f32,
    c2r0: f32,
    c0r1: f32,
    c1r1: f32,
    c2r1: f32,
) -> [f32; 6] {
    [c0r0, c0r1, c1r0, c1r1, c2r0, c2r1]
}

/// Computes the 2x3 orientation matrix mapping picture coordinates to texture
/// coordinates for `orientation`.
pub const fn orientation_matrix(orientation: VideoOrientation) -> [f32; 6] {
    match orientation {
        VideoOrientation::Normal => MATRIX2X3_IDENTITY,
        VideoOrientation::Rotated90 => matrix_from_rows(0.0, -1.0, 1.0, 1.0, 0.0, 0.0),
        VideoOrientation::Rotated180 => matrix_from_rows(-1.0, 0.0, 1.0, 0.0, -1.0, 1.0),
        VideoOrientation::Rotated270 => matrix_from_rows(0.0, 1.0, 0.0, -1.0, 0.0, 1.0),
        VideoOrientation::HFlipped => matrix_from_rows(-1.0, 0.0, 1.0, 0.0, 1.0, 0.0),
        VideoOrientation::VFlipped => matrix_from_rows(1.0, 0.0, 0.0, 0.0, -1.0, 1.0),
        VideoOrientation::Transposed => matrix_from_rows(0.0, -1.0, 1.0, -1.0, 0.0, 1.0),
        VideoOrientation::AntiTransposed => matrix_from_rows(0.0, 1.0, 0.0, 1.0, 0.0, 0.0),
    }
}

/// Multiplies two column-major 2x3 matrices `a * b` as if expanded to 3x3 with
/// `[0, 0, 1]` as the implicit third row.
pub fn matrix_multiply(a: &[f32; 6], b: &[f32; 6]) -> [f32; 6] {
    let mut out = [0.0f32; 6];
    for i in 0..3 {
        for j in 0..2 {
            out[i * 2 + j] = a[j] * b[i * 2] + a[2 + j] * b[i * 2 + 1];
        }
    }
    out[4] += a[4];
    out[5] += a[5];
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    struct TestInteropOps {
        generated: Rc<Cell<usize>>,
        deleted: Rc<Cell<usize>>,
        updated: Rc<Cell<usize>>,
        transform: Option<[f32; 6]>,
    }

    impl GlInteropOps for TestInteropOps {
        fn generate_textures(
            &mut self,
            _tex_widths: &[u32],
            _tex_heights: &[u32],
            textures: &mut [u32],
        ) -> VlcResult<()> {
            for (idx, slot) in textures.iter_mut().enumerate() {
                *slot = 100 + idx as u32;
            }
            self.generated.set(self.generated.get() + textures.len());
            Ok(())
        }

        fn delete_textures(&mut self, textures: &[u32]) {
            self.deleted.set(self.deleted.get() + textures.len());
        }

        fn update_textures(
            &mut self,
            _textures: &[u32],
            _tex_widths: &[u32],
            _tex_heights: &[u32],
            _picture: &VlcPicture,
        ) -> VlcResult<()> {
            self.updated.set(self.updated.get() + 1);
            Ok(())
        }

        fn get_transform_matrix(&self) -> Option<[f32; 6]> {
            self.transform
        }
    }

    fn make_yuv420_interop(
        orientation: VideoOrientation,
        multiview_mode: VideoMultiviewMode,
        transform: Option<[f32; 6]>,
    ) -> (
        VlcGlInterop,
        Rc<Cell<usize>>,
        Rc<Cell<usize>>,
        Rc<Cell<usize>>,
    ) {
        let generated = Rc::new(Cell::new(0));
        let deleted = Rc::new(Cell::new(0));
        let updated = Rc::new(Cell::new(0));

        let fmt_out = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 1920,
            height: 1080,
            x_offset: 0,
            y_offset: 0,
            visible_width: 1920,
            visible_height: 1080,
            orientation,
            multiview_mode,
            has_palette: false,
        };

        let mut texs = [GlTexturePlane::default(); PICTURE_PLANE_MAX];
        texs[0] = GlTexturePlane {
            w: VlcRational::new(1, 1),
            h: VlcRational::new(1, 1),
            format: 0x1903,
            tex_type: 0x1401,
        };
        texs[1] = GlTexturePlane {
            w: VlcRational::new(1, 2),
            h: VlcRational::new(1, 2),
            format: 0x1903,
            tex_type: 0x1401,
        };
        texs[2] = texs[1];

        let ops = Box::new(TestInteropOps {
            generated: Rc::clone(&generated),
            deleted: Rc::clone(&deleted),
            updated: Rc::clone(&updated),
            transform,
        });

        let interop = VlcGlInterop::new(fmt_out, GL_TEXTURE_2D, 3, texs, false, ops);
        (interop, generated, deleted, updated)
    }

    fn apply_matrix(m: &[f32; 6], x: f32, y: f32) -> (f32, f32) {
        (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
    }

    #[test]
    fn importer_lifecycle_and_plane_dimensions() {
        let (interop, generated, deleted, updated) =
            make_yuv420_interop(VideoOrientation::Normal, VideoMultiviewMode::Mode2D, None);

        let mut importer = vlc_gl_importer_new(interop).expect("importer creation succeeds");
        assert_eq!(generated.get(), 3);
        assert_eq!(deleted.get(), 0);
        assert_eq!(importer.format().tex_widths[..3], [1920, 960, 960]);
        assert_eq!(importer.format().tex_heights[..3], [1080, 540, 540]);
        assert_eq!(importer.picture().textures[..3], [100, 101, 102]);

        let pic = VlcPicture::new(importer.format().fmt.clone(), VlcFrame::new(Vec::new()));
        vlc_gl_importer_update(&mut importer, &pic).expect("first update succeeds");
        assert_eq!(updated.get(), 1);
        assert!(importer.picture().mtx_has_changed);
        assert_eq!(importer.picture().mtx, MATRIX2X3_IDENTITY);

        vlc_gl_importer_update(&mut importer, &pic).expect("second identical update succeeds");
        assert_eq!(updated.get(), 2);
        assert!(!importer.picture().mtx_has_changed);

        vlc_gl_importer_delete(importer);
        assert_eq!(deleted.get(), 3);
    }

    #[test]
    fn stereo_mode_and_crop_transform_composition() {
        let (mut interop, _, _, _) = make_yuv420_interop(
            VideoOrientation::Normal,
            VideoMultiviewMode::StereoSbs,
            None,
        );
        interop.fmt_out.width = 2000;
        interop.fmt_out.visible_width = 2000;
        let mut importer = vlc_gl_importer_new(interop).expect("importer creation succeeds");

        let mut pic_fmt = importer.format().fmt.clone();
        pic_fmt.x_offset = 100;
        pic_fmt.visible_width = 1800;
        let pic = VlcPicture::new(pic_fmt, VlcFrame::new(Vec::new()));

        vlc_gl_importer_set_stereo_mode(&mut importer, VlcStereoscopicMode::RightOnly);
        vlc_gl_importer_update(&mut importer, &pic).expect("update succeeds");
        assert!(importer.picture().mtx_has_changed);

        // Picture x=0 maps via coords_map to 100/2000 = 0.05, then right-eye SBS maps
        // x' = 0.5 * 0.05 + 0.5 = 0.525.
        let (u0, v0) = apply_matrix(&importer.picture().mtx, 0.0, 0.0);
        let (u1, v1) = apply_matrix(&importer.picture().mtx, 1.0, 1.0);
        assert!((u0 - 0.525).abs() < 1e-6);
        assert!((v0 - 0.0).abs() < 1e-6);
        assert!((u1 - 0.975).abs() < 1e-6);
        assert!((v1 - 1.0).abs() < 1e-6);
    }

    #[test]
    fn orientation_matrix_rotations_map_unit_corners() {
        let rot90 = orientation_matrix(VideoOrientation::Rotated90);
        assert_eq!(apply_matrix(&rot90, 0.0, 0.0), (1.0, 0.0));
        assert_eq!(apply_matrix(&rot90, 1.0, 1.0), (0.0, 1.0));

        let rot180 = orientation_matrix(VideoOrientation::Rotated180);
        assert_eq!(apply_matrix(&rot180, 0.0, 0.0), (1.0, 1.0));
        assert_eq!(apply_matrix(&rot180, 1.0, 1.0), (0.0, 0.0));

        let vflip = orientation_matrix(VideoOrientation::VFlipped);
        assert_eq!(apply_matrix(&vflip, 0.25, 0.0), (0.25, 1.0));
        assert_eq!(apply_matrix(&vflip, 0.25, 1.0), (0.25, 0.0));
    }

    #[test]
    fn rejects_palettized_format_and_applies_interop_transform() {
        let (mut bad_interop, _, _, _) =
            make_yuv420_interop(VideoOrientation::Normal, VideoMultiviewMode::Mode2D, None);
        bad_interop.fmt_out.has_palette = true;
        assert!(matches!(
            vlc_gl_importer_new(bad_interop),
            Err(VlcError::InvalidArg(_))
        ));

        let custom_tm = matrix_from_rows(1.0, 0.0, 0.0, 0.0, -1.0, 1.0);
        let (interop, _, _, _) = make_yuv420_interop(
            VideoOrientation::Normal,
            VideoMultiviewMode::Mode2D,
            Some(custom_tm),
        );
        let mut importer = vlc_gl_importer_new(interop).expect("importer creation succeeds");
        let pic = VlcPicture::new(importer.format().fmt.clone(), VlcFrame::new(Vec::new()));
        vlc_gl_importer_update(&mut importer, &pic).expect("update succeeds");
        assert!(importer.picture().mtx_has_changed);
        assert_eq!(importer.picture().mtx, custom_tm);
    }
}
