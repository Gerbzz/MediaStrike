//! Pure-Rust port of `videolan/vlc` `modules/video_output/opengl/picture.c`.
//!
//! Upstream provenance:
//! - Source: `modules/video_output/opengl/picture.c` (and `include/vlc_opengl_picture.h`)
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - License: LGPL-2.1-or-later

use crate::prelude::*;

/// Maximum number of planes in a picture (`PICTURE_PLANE_MAX` / `VOUT_MAX_PLANES`).
pub const PICTURE_PLANE_MAX: usize = 5;

/// An OpenGL picture state, with plane texture handles and a 2x3 column-major
/// affine coordinate transformation matrix (`vlc_gl_picture`).
///
/// The transformation matrix converts 2D picture coordinates to texture coordinates:
///
/// ```text
/// / tex_x \   / a b c \   / pic_x \
/// \ tex_y / = \ d e f / * | pic_y |
///                         \   1   /
/// ```
///
/// Stored in column-major order as `[a, d, b, e, c, f]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VlcGlPicture {
    /// Texture handles for each plane.
    pub textures: [u32; PICTURE_PLANE_MAX],
    /// Column-major 2x3 affine matrix `[a, d, b, e, c, f]`.
    pub mtx: [f32; 2 * 3],
    /// Indicates whether `mtx` has changed for the current picture
    /// (guaranteed `true` for the initial picture).
    pub mtx_has_changed: bool,
}

impl Default for VlcGlPicture {
    fn default() -> Self {
        Self {
            textures: [0; PICTURE_PLANE_MAX],
            mtx: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            mtx_has_changed: true,
        }
    }
}

impl VlcGlPicture {
    /// Creates a new `VlcGlPicture` with the given texture handles and column-major 2x3 matrix.
    pub const fn new(textures: [u32; PICTURE_PLANE_MAX], mtx: [f32; 6], mtx_has_changed: bool) -> Self {
        Self {
            textures,
            mtx,
            mtx_has_changed,
        }
    }

    /// Creates a `VlcGlPicture` initialized with an identity transform and `mtx_has_changed = true`.
    pub const fn identity() -> Self {
        Self {
            textures: [0; PICTURE_PLANE_MAX],
            mtx: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            mtx_has_changed: true,
        }
    }

    /// Converts `coords_count` 2D picture coordinates to texture coordinates.
    pub fn to_tex_coords(
        &self,
        coords_count: usize,
        pic_coords: &[f32],
        tex_coords_out: &mut [f32],
    ) -> VlcResult<()> {
        vlc_gl_picture_to_tex_coords(self, coords_count, pic_coords, tex_coords_out)
    }

    /// Converts `coords_count` 2D picture coordinates to texture coordinates in place.
    pub fn to_tex_coords_in_place(&self, coords_count: usize, coords: &mut [f32]) -> VlcResult<()> {
        vlc_gl_picture_to_tex_coords_in_place(self, coords_count, coords)
    }

    /// Computes and returns the 2x2 column-major normalized direction matrix.
    pub fn compute_direction_matrix(&self) -> [f32; 4] {
        let mut direction = [0.0f32; 4];
        vlc_gl_picture_compute_direction_matrix(self, &mut direction);
        direction
    }
}

#[inline]
const fn mtx_at(mtx: &[f32; 6], row: usize, col: usize) -> f32 {
    mtx[col * 2 + row]
}

/// Converts 2D picture coordinates to texture coordinates using `pic.mtx`
/// (`vlc_gl_picture_ToTexCoords`).
///
/// `pic_coords` and `tex_coords_out` must each contain at least `coords_count * 2` floats.
pub fn vlc_gl_picture_to_tex_coords(
    pic: &VlcGlPicture,
    coords_count: usize,
    pic_coords: &[f32],
    tex_coords_out: &mut [f32],
) -> VlcResult<()> {
    let needed = coords_count
        .checked_mul(2)
        .ok_or_else(|| VlcError::InvalidArg("coords_count overflow".to_owned()))?;
    if pic_coords.len() < needed || tex_coords_out.len() < needed {
        return Err(VlcError::InvalidArg(format!(
            "coordinate buffer too small: need {needed}, got in={} out={}",
            pic_coords.len(),
            tex_coords_out.len()
        )));
    }

    let mtx = &pic.mtx;
    for i in 0..coords_count {
        let base = i * 2;
        let x = pic_coords[base];
        let y = pic_coords[base + 1];
        tex_coords_out[base] = mtx_at(mtx, 0, 0) * x + mtx_at(mtx, 0, 1) * y + mtx_at(mtx, 0, 2);
        tex_coords_out[base + 1] =
            mtx_at(mtx, 1, 0) * x + mtx_at(mtx, 1, 1) * y + mtx_at(mtx, 1, 2);
    }

    Ok(())
}

/// In-place variant of [`vlc_gl_picture_to_tex_coords`], mirroring the C contract
/// where `pic_coords == tex_coords_out`.
pub fn vlc_gl_picture_to_tex_coords_in_place(
    pic: &VlcGlPicture,
    coords_count: usize,
    coords: &mut [f32],
) -> VlcResult<()> {
    let needed = coords_count
        .checked_mul(2)
        .ok_or_else(|| VlcError::InvalidArg("coords_count overflow".to_owned()))?;
    if coords.len() < needed {
        return Err(VlcError::InvalidArg(format!(
            "coordinate buffer too small: need {needed}, got {}",
            coords.len()
        )));
    }

    let mtx = &pic.mtx;
    for i in 0..coords_count {
        let base = i * 2;
        // Store the coordinates before overwriting in place.
        let x = coords[base];
        let y = coords[base + 1];
        coords[base] = mtx_at(mtx, 0, 0) * x + mtx_at(mtx, 0, 1) * y + mtx_at(mtx, 0, 2);
        coords[base + 1] = mtx_at(mtx, 1, 0) * x + mtx_at(mtx, 1, 1) * y + mtx_at(mtx, 1, 2);
    }

    Ok(())
}

/// Computes the 2x2 column-major direction matrix from `pic.mtx`
/// (`vlc_gl_picture_ComputeDirectionMatrix`).
///
/// Discards the translation column `(c, f)` and normalizes each of the two
/// remaining column vectors `(a, d)` and `(b, e)` to unit length to remove scaling.
pub fn vlc_gl_picture_compute_direction_matrix(pic: &VlcGlPicture, direction: &mut [f32; 4]) {
    let ux = pic.mtx[0];
    let uy = pic.mtx[1];
    let vx = pic.mtx[2];
    let vy = pic.mtx[3];

    let unorm = (ux * ux + uy * uy).sqrt();
    let vnorm = (vx * vx + vy * vy).sqrt();

    direction[0] = ux / unorm;
    direction[1] = uy / unorm;
    direction[2] = vx / vnorm;
    direction[3] = vy / vnorm;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_slice_close(actual: &[f32], expected: &[f32], eps: f32) {
        assert_eq!(actual.len(), expected.len());
        for (idx, (a, e)) in actual.iter().zip(expected.iter()).enumerate() {
            assert!(
                (a - e).abs() <= eps,
                "mismatch at index {idx}: actual={a}, expected={e}"
            );
        }
    }

    #[test]
    fn default_picture_is_identity_and_marked_changed() {
        let pic = VlcGlPicture::default();
        assert_eq!(pic.textures, [0; PICTURE_PLANE_MAX]);
        assert_eq!(pic.mtx, [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
        assert!(pic.mtx_has_changed);

        let coords = [0.25, 0.75, 1.0, 0.0];
        let mut out = [0.0; 4];
        pic.to_tex_coords(2, &coords, &mut out).unwrap();
        assert_slice_close(&out, &coords, 1e-6);
    }

    #[test]
    fn to_tex_coords_affine_transform() {
        // Matrix representing:
        //   tex_x = 0.5 * pic_x + 0.25
        //   tex_y = -0.8 * pic_y + 0.9
        // Column-major [a, d, b, e, c, f]
        let pic = VlcGlPicture::new([1, 2, 0, 0, 0], [0.5, 0.0, 0.0, -0.8, 0.25, 0.9], false);
        let pic_coords = [0.0, 0.0, 1.0, 1.0, 0.5, 0.25];
        let mut out = [0.0; 6];

        vlc_gl_picture_to_tex_coords(&pic, 3, &pic_coords, &mut out).unwrap();
        assert_slice_close(&out, &[0.25, 0.9, 0.75, 0.1, 0.5, 0.7], 1e-6);
    }

    #[test]
    fn to_tex_coords_in_place_and_bounds_checks() {
        // 90-degree rotation + translation:
        //   tex_x = -pic_y + 1.0
        //   tex_y =  pic_x + 0.0
        let pic = VlcGlPicture::new([7, 0, 0, 0, 0], [0.0, 1.0, -1.0, 0.0, 1.0, 0.0], true);
        let initial = [0.2, 0.3, 0.8, 0.1];
        let mut out_of_place = [0.0; 4];
        let mut in_place = initial;

        vlc_gl_picture_to_tex_coords(&pic, 2, &initial, &mut out_of_place).unwrap();
        vlc_gl_picture_to_tex_coords_in_place(&pic, 2, &mut in_place).unwrap();

        assert_slice_close(&in_place, &out_of_place, 1e-6);
        assert_slice_close(&in_place, &[0.7, 0.2, 0.9, 0.8], 1e-6);

        // Zero count succeeds even with empty slices.
        vlc_gl_picture_to_tex_coords(&pic, 0, &[], &mut []).unwrap();
        vlc_gl_picture_to_tex_coords_in_place(&pic, 0, &mut []).unwrap();

        // Undersized buffers fail cleanly with InvalidArg.
        assert!(matches!(
            vlc_gl_picture_to_tex_coords(&pic, 2, &[0.0; 2], &mut [0.0; 4]),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_gl_picture_to_tex_coords_in_place(&pic, 2, &mut [0.0; 3]),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn compute_direction_matrix_scaled_rotated_and_flipped() {
        // Column 0 = (0, 3), Column 1 = (-4, 0), Translation = (0.5, 0.75) (must be discarded)
        let pic = VlcGlPicture::new([0; PICTURE_PLANE_MAX], [0.0, 3.0, -4.0, 0.0, 0.5, 0.75], true);
        let mut direction = [0.0; 4];
        vlc_gl_picture_compute_direction_matrix(&pic, &mut direction);
        assert_slice_close(&direction, &[0.0, 1.0, -1.0, 0.0], 1e-6);
        assert_eq!(pic.compute_direction_matrix(), direction);

        // Diagonal/non-axis scaling check
        let pic_diag = VlcGlPicture::new([0; PICTURE_PLANE_MAX], [3.0, 4.0, -6.0, 8.0, 1.0, 2.0], false);
        let diag_dir = pic_diag.compute_direction_matrix();
        assert_slice_close(&diag_dir, &[0.6, 0.8, -0.6, 0.8], 1e-6);
    }
}
