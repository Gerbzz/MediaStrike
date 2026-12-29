//! Pure-Rust port of `videolan/vlc` `include/vlc_opengl_picture.h`.
//!
//! Upstream provenance:
//! - File: `include/vlc_opengl_picture.h`
//! - Copyright (C) 2020-2026 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! Defines the public OpenGL picture interface (`VlcGlPicture`), storing the
//! OpenGL texture handles and 2D affine picture-to-texture coordinate
//! transformation matrix associated with a VLC picture.

use crate::prelude::*;

/// Maximum number of planes for a picture (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// Number of `f32` elements in a column-major 2x3 affine texture transform matrix.
pub const VLC_GL_PICTURE_MTX_LEN: usize = 2 * 3;

/// Number of `f32` elements in a column-major 2x2 direction matrix.
pub const VLC_GL_PICTURE_DIR_MTX_LEN: usize = 2 * 2;

/// Identity 2x3 affine matrix in column-major order `[a, d, b, e, c, f]`.
pub const VLC_GL_PICTURE_IDENTITY_MTX: [f32; VLC_GL_PICTURE_MTX_LEN] =
    [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// An OpenGL picture state, with textures and a coordinate transformation matrix.
///
/// Mirrors `struct vlc_gl_picture` from `include/vlc_opengl_picture.h`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcGlPicture {
    /// Texture handles for each plane.
    pub textures: [u32; PICTURE_PLANE_MAX],

    /// Matrix to convert from 2D picture coordinates to texture coordinates:
    ///
    /// ```text
    /// tex_coords = mtx × pic_coords
    ///
    /// / tex_x \   / a b c \   / pic_x \
    /// \ tex_y / = \ d e f / × | pic_y |
    ///                         \   1   /
    /// ```
    ///
    /// Stored in column-major order: `[a, d, b, e, c, f]`.
    pub mtx: [f32; VLC_GL_PICTURE_MTX_LEN],

    /// Indicates whether the transform to convert picture coordinates to texture
    /// coordinates has changed due to the last picture.
    ///
    /// Filters should check this flag on every `draw()` call and update their
    /// coordinates if necessary. Guaranteed to be `true` for the first picture.
    pub mtx_has_changed: bool,
}

/// C-name type alias for `VlcGlPicture` (`struct vlc_gl_picture`).
#[allow(non_camel_case_types)]
pub type vlc_gl_picture = VlcGlPicture;

impl VlcGlPicture {
    /// Creates a `VlcGlPicture` initialized with zero texture handles, an
    /// identity transform matrix, and `mtx_has_changed = true`.
    pub const fn identity() -> Self {
        Self {
            textures: [0; PICTURE_PLANE_MAX],
            mtx: VLC_GL_PICTURE_IDENTITY_MTX,
            mtx_has_changed: true,
        }
    }

    /// Reads entry `(row, col)` from the column-major 2x3 matrix `self.mtx`.
    ///
    /// Matches `#define MTX(ROW, COL) mtx[(COL)*2 + (ROW)]`.
    #[inline]
    pub const fn mtx_at(&self, row: usize, col: usize) -> f32 {
        assert!(row < 2, "matrix row index out of bounds (expected < 2)");
        assert!(col < 3, "matrix column index out of bounds (expected < 3)");
        self.mtx[col * 2 + row]
    }

    /// Converts a single 2D picture coordinate `(x, y)` to texture coordinates.
    #[inline]
    pub fn to_tex_coord(&self, x: f32, y: f32) -> (f32, f32) {
        let tex_x = self.mtx_at(0, 0) * x + self.mtx_at(0, 1) * y + self.mtx_at(0, 2);
        let tex_y = self.mtx_at(1, 0) * x + self.mtx_at(1, 1) * y + self.mtx_at(1, 2);
        (tex_x, tex_y)
    }

    /// Converts packed 2D picture coordinates `[x0, y0, x1, y1, ...]` to texture
    /// coordinates into `tex_coords_out`.
    pub fn to_tex_coords(
        &self,
        pic_coords: &[f32],
        tex_coords_out: &mut [f32],
    ) -> VlcResult<()> {
        if pic_coords.len() % 2 != 0 {
            return Err(VlcError::InvalidArg(format!(
                "pic_coords length ({}) must be a multiple of 2",
                pic_coords.len()
            )));
        }
        if tex_coords_out.len() < pic_coords.len() {
            return Err(VlcError::InvalidArg(format!(
                "tex_coords_out length ({}) is smaller than pic_coords length ({})",
                tex_coords_out.len(),
                pic_coords.len()
            )));
        }

        for (src, dst) in pic_coords
            .chunks_exact(2)
            .zip(tex_coords_out.chunks_exact_mut(2))
        {
            let (tx, ty) = self.to_tex_coord(src[0], src[1]);
            dst[0] = tx;
            dst[1] = ty;
        }
        Ok(())
    }

    /// Converts packed 2D picture coordinates `[x0, y0, x1, y1, ...]` to texture
    /// coordinates in place.
    ///
    /// Mirrors the in-place behavior (`pic_coords == tex_coords_out`) supported by
    /// `vlc_gl_picture_ToTexCoords` in `include/vlc_opengl_picture.h`.
    pub fn to_tex_coords_in_place(&self, coords: &mut [f32]) -> VlcResult<()> {
        if coords.len() % 2 != 0 {
            return Err(VlcError::InvalidArg(format!(
                "coords length ({}) must be a multiple of 2",
                coords.len()
            )));
        }

        for pair in coords.chunks_exact_mut(2) {
            let (tx, ty) = self.to_tex_coord(pair[0], pair[1]);
            pair[0] = tx;
            pair[1] = ty;
        }
        Ok(())
    }

    /// Computes the 2x2 column-major direction matrix from `self.mtx`.
    ///
    /// The translation column `(c, f)` is discarded and the remaining two column
    /// vectors `(a, d)` and `(b, e)` are normalized to unit length to remove
    /// any scaling:
    ///
    /// ```text
    /// direction = / a/unorm  b/vnorm \
    ///             \ d/unorm  e/vnorm /
    /// ```
    ///
    /// Stored in column-major order: `[Ux, Uy, Vx, Vy]`.
    #[inline]
    pub fn compute_direction_matrix(&self) -> [f32; VLC_GL_PICTURE_DIR_MTX_LEN] {
        let ux = self.mtx[0];
        let uy = self.mtx[1];
        let vx = self.mtx[2];
        let vy = self.mtx[3];

        let unorm = (ux * ux + uy * uy).sqrt();
        let vnorm = (vx * vx + vy * vy).sqrt();

        [ux / unorm, uy / unorm, vx / vnorm, vy / vnorm]
    }

    /// Checked variant of [`Self::compute_direction_matrix`] that returns
    /// `VlcError::InvalidArg` if either direction column has a zero or
    /// non-finite norm.
    pub fn try_compute_direction_matrix(&self) -> VlcResult<[f32; VLC_GL_PICTURE_DIR_MTX_LEN]> {
        let ux = self.mtx[0];
        let uy = self.mtx[1];
        let vx = self.mtx[2];
        let vy = self.mtx[3];

        let unorm = (ux * ux + uy * uy).sqrt();
        let vnorm = (vx * vx + vy * vy).sqrt();

        if unorm == 0.0 || !unorm.is_finite() {
            return Err(VlcError::InvalidArg(
                "first column of picture matrix has zero or non-finite norm".to_string(),
            ));
        }
        if vnorm == 0.0 || !vnorm.is_finite() {
            return Err(VlcError::InvalidArg(
                "second column of picture matrix has zero or non-finite norm".to_string(),
            ));
        }

        Ok([ux / unorm, uy / unorm, vx / vnorm, vy / vnorm])
    }
}

/// Converts `coords_count` picture `(x, y)` coordinates to texture coordinates.
///
/// Mirrors `vlc_gl_picture_ToTexCoords` from `include/vlc_opengl_picture.h`.
pub fn vlc_gl_picture_to_tex_coords(
    pic: &VlcGlPicture,
    coords_count: usize,
    pic_coords: &[f32],
    tex_coords_out: &mut [f32],
) -> VlcResult<()> {
    let needed = coords_count.checked_mul(2).ok_or_else(|| {
        VlcError::InvalidArg("coords_count overflows coordinate buffer length".to_string())
    })?;
    if pic_coords.len() < needed {
        return Err(VlcError::InvalidArg(format!(
            "pic_coords length ({}) is smaller than needed ({needed})",
            pic_coords.len()
        )));
    }
    if tex_coords_out.len() < needed {
        return Err(VlcError::InvalidArg(format!(
            "tex_coords_out length ({}) is smaller than needed ({needed})",
            tex_coords_out.len()
        )));
    }

    pic.to_tex_coords(&pic_coords[..needed], &mut tex_coords_out[..needed])
}

/// Converts `coords_count` picture `(x, y)` coordinates to texture coordinates
/// in place.
///
/// Mirrors the aliasing `pic_coords == tex_coords_out` usage of
/// `vlc_gl_picture_ToTexCoords` from `include/vlc_opengl_picture.h`.
pub fn vlc_gl_picture_to_tex_coords_in_place(
    pic: &VlcGlPicture,
    coords_count: usize,
    coords: &mut [f32],
) -> VlcResult<()> {
    let needed = coords_count.checked_mul(2).ok_or_else(|| {
        VlcError::InvalidArg("coords_count overflows coordinate buffer length".to_string())
    })?;
    if coords.len() < needed {
        return Err(VlcError::InvalidArg(format!(
            "coords length ({}) is smaller than needed ({needed})",
            coords.len()
        )));
    }

    pic.to_tex_coords_in_place(&mut coords[..needed])
}

/// Computes the 2x2 column-major direction matrix to orient texture coordinates.
///
/// Mirrors `vlc_gl_picture_ComputeDirectionMatrix` from
/// `include/vlc_opengl_picture.h`.
#[inline]
pub fn vlc_gl_picture_compute_direction_matrix(
    pic: &VlcGlPicture,
    direction: &mut [f32; VLC_GL_PICTURE_DIR_MTX_LEN],
) {
    *direction = pic.compute_direction_matrix();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_slice_approx_eq(actual: &[f32], expected: &[f32], eps: f32) {
        assert_eq!(actual.len(), expected.len());
        for (i, (&a, &e)) in actual.iter().zip(expected.iter()).enumerate() {
            assert!(
                (a - e).abs() <= eps,
                "mismatch at index {i}: actual={a}, expected={e}"
            );
        }
    }

    #[test]
    fn identity_picture_preserves_coordinates() {
        assert_eq!(PICTURE_PLANE_MAX, 5);
        let pic = VlcGlPicture::identity();
        assert!(pic.mtx_has_changed);
        assert_eq!(pic.textures, [0; PICTURE_PLANE_MAX]);

        let input = [0.0, 0.0, 1.0, 0.0, 0.25, 0.75, 1.0, 1.0];
        let mut output = [0.0_f32; 8];
        vlc_gl_picture_to_tex_coords(&pic, 4, &input, &mut output).unwrap();
        assert_slice_approx_eq(&output, &input, 1e-6);
    }

    #[test]
    fn affine_transform_out_of_place_and_in_place() {
        // Matrix:
        //   / 0.5  0.0  0.1 \
        //   \ 0.0 -0.5  0.9 /
        // Column-major: [a=0.5, d=0.0, b=0.0, e=-0.5, c=0.1, f=0.9]
        let pic = VlcGlPicture {
            textures: [10, 11, 0, 0, 0],
            mtx: [0.5, 0.0, 0.0, -0.5, 0.1, 0.9],
            mtx_has_changed: true,
        };

        let pic_coords = [0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.5, 0.4];
        let expected = [0.1, 0.9, 0.6, 0.9, 0.1, 0.4, 0.35, 0.7];

        let mut tex_coords = [0.0_f32; 8];
        vlc_gl_picture_to_tex_coords(&pic, 4, &pic_coords, &mut tex_coords).unwrap();
        assert_slice_approx_eq(&tex_coords, &expected, 1e-6);

        let mut in_place = pic_coords;
        vlc_gl_picture_to_tex_coords_in_place(&pic, 4, &mut in_place).unwrap();
        assert_slice_approx_eq(&in_place, &expected, 1e-6);
    }

    #[test]
    fn invalid_coordinate_slices_return_error() {
        let pic = VlcGlPicture::identity();
        let mut out = [0.0_f32; 4];

        assert!(matches!(
            pic.to_tex_coords(&[0.0, 1.0, 2.0], &mut out),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            pic.to_tex_coords_in_place(&mut [0.0, 1.0, 2.0]),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_gl_picture_to_tex_coords(&pic, 3, &[0.0, 1.0, 2.0, 3.0], &mut [0.0; 6]),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_gl_picture_to_tex_coords(&pic, usize::MAX, &[0.0; 2], &mut out),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn compute_direction_matrix_normalizes_and_discards_translation() {
        // 90-degree rotation + vertical flip + non-uniform scaling + translation:
        // U = (0, -3), V = (2, 0), translation = (0.5, 0.25)
        let pic = VlcGlPicture {
            textures: [1, 0, 0, 0, 0],
            mtx: [0.0, -3.0, 2.0, 0.0, 0.5, 0.25],
            mtx_has_changed: false,
        };

        let mut dir = [0.0_f32; VLC_GL_PICTURE_DIR_MTX_LEN];
        vlc_gl_picture_compute_direction_matrix(&pic, &mut dir);
        assert_slice_approx_eq(&dir, &[0.0, -1.0, 1.0, 0.0], 1e-6);

        let checked = pic.try_compute_direction_matrix().unwrap();
        assert_slice_approx_eq(&checked, &[0.0, -1.0, 1.0, 0.0], 1e-6);
    }

    #[test]
    fn try_compute_direction_matrix_rejects_degenerate_columns() {
        let degenerate_u = VlcGlPicture {
            mtx: [0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            ..VlcGlPicture::default()
        };
        assert!(matches!(
            degenerate_u.try_compute_direction_matrix(),
            Err(VlcError::InvalidArg(_))
        ));

        let degenerate_v = VlcGlPicture {
            mtx: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            ..VlcGlPicture::default()
        };
        assert!(matches!(
            degenerate_v.try_compute_direction_matrix(),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
