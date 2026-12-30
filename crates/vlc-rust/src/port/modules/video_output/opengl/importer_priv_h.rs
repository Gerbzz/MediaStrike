//! Pure-Rust port of `videolan/vlc` header `modules/video_output/opengl/importer_priv.h`
//! (Private state definitions for the OpenGL picture importer).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/video_output/opengl/importer_priv.h`
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`),
//!   also compatible with `GPL-2.0-or-later` in MediaStrike.
//!
//! Defines [`VlcGlImporter`] (`struct vlc_gl_importer`) and its supporting
//! format, picture, API/vtable, interop, source-crop tracking, and 2x3
//! column-major affine texture-coordinate transformation matrix state.

use std::fmt;

use crate::prelude::*;

/// Maximum number of picture planes supported by VLC (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Number of `f32` elements in a 2x3 column-major affine transformation matrix (`2 * 3`).
pub const MATRIX2X3_LEN: usize = 2 * 3;

/// Identity 2x3 affine matrix in column-major order (`MATRIX2x3_IDENTITY`).
///
/// Layout `[a, d, b, e, c, f]` corresponds to:
/// ```text
/// / a  b  c \   / 1  0  0 \
/// \ d  e  f / = \ 0  1  0 /
/// ```
pub const MATRIX2X3_IDENTITY: [f32; MATRIX2X3_LEN] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// OpenGL texture target (`GLenum`).
pub type GlEnum = u32;

/// OpenGL size type (`GLsizei`).
pub type GlSizei = i32;

/// OpenGL texture handle (`GLuint`).
pub type GlUint = u32;

/// Minimal video format fields used by [`VlcGlFormat`] and source-crop tracking.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcGlVideoFormat {
    pub chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub sar: VlcRational,
}

/// Format of an OpenGL picture (`struct vlc_gl_format` from `picture.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcGlFormat {
    pub fmt: VlcGlVideoFormat,
    pub tex_target: GlEnum,
    pub tex_count: u32,
    pub tex_widths: [GlSizei; PICTURE_PLANE_MAX],
    pub tex_heights: [GlSizei; PICTURE_PLANE_MAX],
    pub formats: [u32; PICTURE_PLANE_MAX],
    pub half_float: bool,
}

/// OpenGL picture state (`struct vlc_gl_picture` from `vlc_opengl_picture.h`).
///
/// Holds texture handles for each plane and the column-major 2x3 affine matrix
/// `mtx` (`[a, d, b, e, c, f]`) mapping picture coordinates to texture coordinates.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcGlPicture {
    /// Texture handles for each plane (`textures[PICTURE_PLANE_MAX]`).
    pub textures: [GlUint; PICTURE_PLANE_MAX],
    /// Matrix converting 2D picture coordinates to texture coordinates,
    /// stored in column-major order: `[a, d, b, e, c, f]`.
    pub mtx: [f32; MATRIX2X3_LEN],
    /// Indicates whether `mtx` changed on the last imported picture.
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
    /// Transforms a single `(pic_x, pic_y)` coordinate into `(tex_x, tex_y)`
    /// using `self.mtx` in column-major order (`[a, d, b, e, c, f]`):
    ///
    /// ```text
    /// / tex_x \   / a b c \   / pic_x \
    /// \ tex_y / = \ d e f / * | pic_y |
    ///                         \   1   /
    /// ```
    pub fn to_tex_coord(&self, pic_x: f32, pic_y: f32) -> (f32, f32) {
        let m = &self.mtx;
        let tex_x = m[0] * pic_x + m[2] * pic_y + m[4];
        let tex_y = m[1] * pic_x + m[3] * pic_y + m[5];
        (tex_x, tex_y)
    }

    /// Transforms an array of `[x, y]` picture coordinates into texture
    /// coordinates in place (`vlc_gl_picture_ToTexCoords` semantics).
    pub fn to_tex_coords_in_place(&self, coords: &mut [[f32; 2]]) {
        for pair in coords.iter_mut() {
            let (tx, ty) = self.to_tex_coord(pair[0], pair[1]);
            pair[0] = tx;
            pair[1] = ty;
        }
    }
}

/// OpenGL function virtual table descriptor (`opengl_vtable_t` from `gl_common.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OpenglVtable {
    /// Optional human-readable driver/backend tag.
    pub backend_name: String,
    /// Whether vertex-array / texture bindings are initialized.
    pub initialized: bool,
}

/// OpenGL API capability descriptor (`struct vlc_gl_api` from `gl_api.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcGlApi {
    pub vt: OpenglVtable,
    /// Highest GLSL version supported by the API.
    pub glsl_version: i32,
    /// `true` if the current API is OpenGL ES.
    pub is_gles: bool,
    /// Multisampling for anti-aliasing.
    pub supports_multisample: bool,
    /// `sampler3D` feature and syntax support.
    pub supports_sampler3d: bool,
}

/// Optional interop transform-matrix provider callback signature.
pub type VlcGlInteropTransformMatrixFn = fn(&VlcGlInterop) -> Option<[f32; MATRIX2X3_LEN]>;

/// Interop state referenced by [`VlcGlImporter`] (`struct vlc_gl_interop`).
#[derive(Clone)]
pub struct VlcGlInterop {
    pub api: Option<VlcGlApi>,
    pub tex_target: GlEnum,
    pub tex_count: u32,
    pub fmt_out: VlcGlVideoFormat,
    /// Optional callback returning a 2x3 column-major transform matrix.
    pub get_transform_matrix: Option<VlcGlInteropTransformMatrixFn>,
    /// Optional static override matrix when no callback is provided.
    pub static_transform_matrix: Option<[f32; MATRIX2X3_LEN]>,
}

impl Default for VlcGlInterop {
    fn default() -> Self {
        Self {
            api: None,
            tex_target: 0,
            tex_count: 0,
            fmt_out: VlcGlVideoFormat::default(),
            get_transform_matrix: None,
            static_transform_matrix: None,
        }
    }
}

impl fmt::Debug for VlcGlInterop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcGlInterop")
            .field("api", &self.api)
            .field("tex_target", &self.tex_target)
            .field("tex_count", &self.tex_count)
            .field("fmt_out", &self.fmt_out)
            .field("has_get_transform_matrix", &self.get_transform_matrix.is_some())
            .field("static_transform_matrix", &self.static_transform_matrix)
            .finish()
    }
}

impl PartialEq for VlcGlInterop {
    fn eq(&self, other: &Self) -> bool {
        self.api == other.api
            && self.tex_target == other.tex_target
            && self.tex_count == other.tex_count
            && self.fmt_out == other.fmt_out
            && self.static_transform_matrix == other.static_transform_matrix
            && self.get_transform_matrix.is_some() == other.get_transform_matrix.is_some()
    }
}

impl VlcGlInterop {
    /// Resolves the interop's optional 2x3 column-major transform matrix.
    pub fn transform_matrix(&self) -> Option<[f32; MATRIX2X3_LEN]> {
        if let Some(cb) = self.get_transform_matrix {
            cb(self)
        } else {
            self.static_transform_matrix
        }
    }
}

/// Last seen source-crop dimensions (`importer->last_source` in `importer_priv.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcGlImporterLastSource {
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
}

impl VlcGlImporterLastSource {
    /// Captures visible crop coordinates from a [`VlcGlVideoFormat`].
    pub const fn from_video_format(fmt: &VlcGlVideoFormat) -> Self {
        Self {
            i_x_offset: fmt.i_x_offset,
            i_y_offset: fmt.i_y_offset,
            i_visible_width: fmt.i_visible_width,
            i_visible_height: fmt.i_visible_height,
        }
    }
}

/// Private state of an OpenGL picture importer (`struct vlc_gl_importer`).
///
/// Mirrors every field from `modules/video_output/opengl/importer_priv.h`:
/// - `glfmt`: OpenGL picture format (`struct vlc_gl_format`)
/// - `interop`: Underlying interop instance
/// - `api` / `vt`: Convenience snapshots matching `interop->api` and `interop->api->vt`
/// - `pic`: Current OpenGL picture state (`struct vlc_gl_picture`)
/// - `last_source`: Last picture visible crop rectangle
/// - `mtx_orientation`, `mtx_coords_map`, `mtx_transform`, `mtx_stereo`:
///   2x3 column-major affine matrices
/// - `mtx_transform_defined`, `pic_mtx_defined`: Matrix validity flags
#[derive(Debug, Clone, PartialEq)]
pub struct VlcGlImporter {
    pub glfmt: VlcGlFormat,
    pub interop: Option<VlcGlInterop>,

    /// Convenience copy of `interop.api`.
    pub api: Option<VlcGlApi>,
    /// Convenience copy of `interop.api.vt`.
    pub vt: Option<OpenglVtable>,

    pub pic: VlcGlPicture,

    pub last_source: VlcGlImporterLastSource,

    // All matrices below are stored in column-major order: [a, d, b, e, c, f].
    pub mtx_orientation: [f32; MATRIX2X3_LEN],
    pub mtx_coords_map: [f32; MATRIX2X3_LEN],

    pub mtx_transform: [f32; MATRIX2X3_LEN],
    pub mtx_transform_defined: bool,

    pub mtx_stereo: [f32; MATRIX2X3_LEN],

    /// Marks whether `pic.mtx` currently holds the composed transformation:
    ///
    /// `mtx_stereo * get_transform_matrix() * mtx_coords_map * mtx_orientation`
    ///
    /// with each 2x3 matrix implicitly expanded to 3x3 with `[0, 0, 1]` as the
    /// last row, stored in column-major order `[a, d, b, e, c, f]`.
    pub pic_mtx_defined: bool,
}

/// C-style type alias for `struct vlc_gl_importer`.
pub type vlc_gl_importer = VlcGlImporter;

impl Default for VlcGlImporter {
    fn default() -> Self {
        Self {
            glfmt: VlcGlFormat::default(),
            interop: None,
            api: None,
            vt: None,
            pic: VlcGlPicture::default(),
            last_source: VlcGlImporterLastSource::default(),
            mtx_orientation: MATRIX2X3_IDENTITY,
            mtx_coords_map: MATRIX2X3_IDENTITY,
            mtx_transform: MATRIX2X3_IDENTITY,
            mtx_transform_defined: false,
            mtx_stereo: MATRIX2X3_IDENTITY,
            pic_mtx_defined: false,
        }
    }
}

/// Multiplies two 2x3 column-major affine matrices `lhs * rhs`, treating each as
/// a 3x3 matrix whose third row is `[0.0, 0.0, 1.0]`.
///
/// Column-major layout `[a, d, b, e, c, f]`:
/// ```text
/// / a  b  c \
/// | d  e  f |
/// \ 0  0  1 /
/// ```
pub fn matrix2x3_mul(lhs: &[f32; MATRIX2X3_LEN], rhs: &[f32; MATRIX2X3_LEN]) -> [f32; MATRIX2X3_LEN] {
    [
        lhs[0] * rhs[0] + lhs[2] * rhs[1],
        lhs[1] * rhs[0] + lhs[3] * rhs[1],
        lhs[0] * rhs[2] + lhs[2] * rhs[3],
        lhs[1] * rhs[2] + lhs[3] * rhs[3],
        lhs[0] * rhs[4] + lhs[2] * rhs[5] + lhs[4],
        lhs[1] * rhs[4] + lhs[3] * rhs[5] + lhs[5],
    ]
}

impl VlcGlImporter {
    /// Creates a new [`VlcGlImporter`] attached to an optional [`VlcGlInterop`],
    /// populating convenience `api` and `vt` fields and resetting matrices to identity.
    pub fn new(interop: Option<VlcGlInterop>) -> Self {
        let api = interop.as_ref().and_then(|i| i.api.clone());
        let vt = api.as_ref().map(|a| a.vt.clone());
        Self {
            interop,
            api,
            vt,
            ..Self::default()
        }
    }

    /// Synchronizes the convenience `api` and `vt` fields from `self.interop`.
    pub fn sync_interop_api(&mut self) {
        self.api = self.interop.as_ref().and_then(|i| i.api.clone());
        self.vt = self.api.as_ref().map(|a| a.vt.clone());
    }

    /// Invalidates `pic_mtx_defined` so the next update recomputes `pic.mtx`.
    pub fn invalidate_pic_matrix(&mut self) {
        self.pic_mtx_defined = false;
    }

    /// Sets the interop transform matrix explicitly and invalidates the
    /// cached picture matrix if it changed.
    pub fn set_transform_matrix(&mut self, mtx: Option<[f32; MATRIX2X3_LEN]>) {
        match mtx {
            Some(m) => {
                if !self.mtx_transform_defined || self.mtx_transform != m {
                    self.mtx_transform = m;
                    self.mtx_transform_defined = true;
                    self.pic_mtx_defined = false;
                }
            }
            None => {
                if self.mtx_transform_defined {
                    self.mtx_transform = MATRIX2X3_IDENTITY;
                    self.mtx_transform_defined = false;
                    self.pic_mtx_defined = false;
                }
            }
        }
    }

    /// Recomputes `self.pic.mtx` according to the documented composition order:
    ///
    /// `mtx_stereo * get_transform_matrix() * mtx_coords_map * mtx_orientation`
    ///
    /// If `self.mtx_transform_defined` is false and `self.interop` provides a
    /// transform matrix, it is cached into `self.mtx_transform`. Returns
    /// `true` if `self.pic.mtx` changed or was not previously defined.
    pub fn recompute_pic_matrix(&mut self) -> bool {
        if !self.mtx_transform_defined {
            if let Some(m) = self.interop.as_ref().and_then(VlcGlInterop::transform_matrix) {
                self.mtx_transform = m;
                self.mtx_transform_defined = true;
            }
        }

        let mut composed = matrix2x3_mul(&self.mtx_coords_map, &self.mtx_orientation);
        if self.mtx_transform_defined {
            composed = matrix2x3_mul(&self.mtx_transform, &composed);
        }
        composed = matrix2x3_mul(&self.mtx_stereo, &composed);

        let changed = !self.pic_mtx_defined || self.pic.mtx != composed;
        self.pic.mtx = composed;
        self.pic_mtx_defined = true;
        self.pic.mtx_has_changed = changed;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_and_default_state() {
        let imp = VlcGlImporter::default();
        assert_eq!(imp.mtx_orientation, MATRIX2X3_IDENTITY);
        assert_eq!(imp.mtx_coords_map, MATRIX2X3_IDENTITY);
        assert_eq!(imp.mtx_transform, MATRIX2X3_IDENTITY);
        assert_eq!(imp.mtx_stereo, MATRIX2X3_IDENTITY);
        assert!(!imp.mtx_transform_defined);
        assert!(!imp.pic_mtx_defined);
        assert_eq!(imp.pic.textures, [0; PICTURE_PLANE_MAX]);
        assert_eq!(imp.pic.to_tex_coord(0.25, 0.75), (0.25, 0.75));
    }

    #[test]
    fn recompute_composes_stereo_transform_coords_and_orientation() {
        fn interop_flip(_interop: &VlcGlInterop) -> Option<[f32; MATRIX2X3_LEN]> {
            // Vertical flip: tex_y = 1 - y -> [1, 0, 0, -1, 0, 1]
            Some([1.0, 0.0, 0.0, -1.0, 0.0, 1.0])
        }

        let interop = VlcGlInterop {
            api: Some(VlcGlApi {
                vt: OpenglVtable {
                    backend_name: "test-gl".to_string(),
                    initialized: true,
                },
                glsl_version: 330,
                is_gles: false,
                supports_multisample: true,
                supports_sampler3d: true,
            }),
            get_transform_matrix: Some(interop_flip),
            ..VlcGlInterop::default()
        };

        let mut imp = VlcGlImporter::new(Some(interop));
        assert_eq!(imp.api.as_ref().map(|a| a.glsl_version), Some(330));
        assert_eq!(imp.vt.as_ref().map(|v| v.backend_name.as_str()), Some("test-gl"));

        // Rotate 90: x' = 1 - y, y' = x -> [0, 1, -1, 0, 1, 0]
        imp.mtx_orientation = [0.0, 1.0, -1.0, 0.0, 1.0, 0.0];
        // Scale coords by (0.5, 0.5) -> [0.5, 0, 0, 0.5, 0, 0]
        imp.mtx_coords_map = [0.5, 0.0, 0.0, 0.5, 0.0, 0.0];
        // Left-half SBS stereo: x'' = 0.5 * x + 0, y'' = y -> [0.5, 0, 0, 1, 0, 0]
        imp.mtx_stereo = [0.5, 0.0, 0.0, 1.0, 0.0, 0.0];

        assert!(imp.recompute_pic_matrix());
        assert!(imp.pic_mtx_defined);
        assert!(imp.pic.mtx_has_changed);
        assert!(imp.mtx_transform_defined);

        // Point (pic_x=1, pic_y=0):
        // orientation -> (1, 1)
        // coords_map  -> (0.5, 0.5)
        // transform   -> (0.5, 0.5)
        // stereo      -> (0.25, 0.5)
        let (tx, ty) = imp.pic.to_tex_coord(1.0, 0.0);
        assert!((tx - 0.25).abs() < 1e-6);
        assert!((ty - 0.5).abs() < 1e-6);

        // Recomputing without changes reports unchanged.
        assert!(!imp.recompute_pic_matrix());
        assert!(!imp.pic.mtx_has_changed);
    }

    #[test]
    fn in_place_tex_coord_transform_and_source_tracking() {
        let mut pic = VlcGlPicture {
            textures: [10, 11, 0, 0, 0],
            mtx: [2.0, 0.0, 0.0, 0.5, 0.1, 0.2],
            mtx_has_changed: true,
        };
        let mut pts = [[0.5, 0.4], [1.0, 1.0]];
        pic.to_tex_coords_in_place(&mut pts);
        assert!((pts[0][0] - 1.1).abs() < 1e-6);
        assert!((pts[0][1] - 0.4).abs() < 1e-6);
        assert!((pts[1][0] - 2.1).abs() < 1e-6);
        assert!((pts[1][1] - 0.7).abs() < 1e-6);

        let fmt = VlcGlVideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            i_width: 1920,
            i_height: 1088,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: 1920,
            i_visible_height: 1080,
            sar: VlcRational::new(1, 1),
        };
        let last = VlcGlImporterLastSource::from_video_format(&fmt);
        assert_eq!(last.i_visible_width, 1920);
        assert_eq!(last.i_visible_height, 1080);

        pic.mtx = MATRIX2X3_IDENTITY;
        assert_eq!(pic.to_tex_coord(0.3, 0.6), (0.3, 0.6));
    }
}
