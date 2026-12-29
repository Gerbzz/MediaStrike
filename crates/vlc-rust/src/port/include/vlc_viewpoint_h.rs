//! Pure-Rust port of `videolan/vlc` `include/vlc_viewpoint.h`
//! (with transform/Euler implementations matching `src/misc/viewpoint.c`).
//!
//! Upstream copyright (C) 2017, 2019 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).

use crate::prelude::*;
use std::f32::consts::PI;

/// Default horizontal field of view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;
/// Maximum horizontal field of view in degrees (`FIELD_OF_VIEW_DEGREES_MAX`).
pub const FIELD_OF_VIEW_DEGREES_MAX: f32 = 150.0;
/// Minimum horizontal field of view in degrees (`FIELD_OF_VIEW_DEGREES_MIN`).
pub const FIELD_OF_VIEW_DEGREES_MIN: f32 = 20.0;

/// Video and audio 360-degree viewpoint (`vlc_viewpoint_t`).
///
/// Angles and field of view are expressed in degrees.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct vlc_viewpoint_t {
    /// Yaw angle in degrees.
    pub yaw: f32,
    /// Pitch angle in degrees.
    pub pitch: f32,
    /// Roll angle in degrees.
    pub roll: f32,
    /// Field of view in degrees.
    pub fov: f32,
}

/// Idiomatic Rust type alias for [`vlc_viewpoint_t`].
pub type VlcViewpoint = vlc_viewpoint_t;

impl Default for vlc_viewpoint_t {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }
}

impl vlc_viewpoint_t {
    /// Creates a new viewpoint initialized to default orientation and FOV.
    pub const fn new() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }

    /// Resets this viewpoint to zero rotation and [`FIELD_OF_VIEW_DEGREES_DEFAULT`].
    pub fn init(&mut self) {
        vlc_viewpoint_init(self);
    }

    /// Wraps `yaw`, `pitch`, and `roll` modulo `360.0` and clamps `fov` to
    /// `[FIELD_OF_VIEW_DEGREES_MIN, FIELD_OF_VIEW_DEGREES_MAX]`.
    pub fn clip(&mut self) {
        vlc_viewpoint_clip(self);
    }

    /// Sets `yaw`, `pitch`, and `roll` in degrees without modifying `fov`.
    pub fn set_euler(&mut self, yaw: f32, pitch: f32, roll: f32) {
        vlc_viewpoint_from_euler(self, yaw, pitch, roll);
    }

    /// Returns `(yaw, pitch, roll)` in degrees.
    pub const fn to_euler(&self) -> (f32, f32, f32) {
        (self.yaw, self.pitch, self.roll)
    }

    /// Converts this viewpoint into a column-major 4x4 transformation matrix.
    pub fn to_4x4(&self) -> [f32; 16] {
        let mut matrix = [0.0_f32; 16];
        vlc_viewpoint_to_4x4(self, &mut matrix);
        matrix
    }
}

/// Initializes a viewpoint to zero yaw/pitch/roll and default FOV (`vlc_viewpoint_init`).
pub fn vlc_viewpoint_init(p_vp: &mut vlc_viewpoint_t) {
    p_vp.yaw = 0.0;
    p_vp.pitch = 0.0;
    p_vp.roll = 0.0;
    p_vp.fov = FIELD_OF_VIEW_DEGREES_DEFAULT;
}

/// Normalizes viewpoint angles via `fmod(..., 360.0)` and clips `fov` (`vlc_viewpoint_clip`).
pub fn vlc_viewpoint_clip(p_vp: &mut vlc_viewpoint_t) {
    p_vp.yaw %= 360.0;
    p_vp.pitch %= 360.0;
    p_vp.roll %= 360.0;
    p_vp.fov = p_vp
        .fov
        .clamp(FIELD_OF_VIEW_DEGREES_MIN, FIELD_OF_VIEW_DEGREES_MAX);
}

/// Generates a column-major 4x4 rotation transform matrix for `vp` (`vlc_viewpoint_to_4x4`).
///
/// The resulting column-major matrix equals `z_rot * x_rot * y_rot` for
/// negated Euler angles in radians, matching `src/misc/viewpoint.c`.
pub fn vlc_viewpoint_to_4x4(vp: &vlc_viewpoint_t, matrix: &mut [f32; 16]) {
    let deg_to_rad = PI / 180.0;
    let yaw = -vp.yaw * deg_to_rad;
    let pitch = -vp.pitch * deg_to_rad;
    let roll = -vp.roll * deg_to_rad;

    let (sp, cp) = pitch.sin_cos();
    let x_rot = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, cp, -sp, 0.0],
        [0.0, sp, cp, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];

    let (sy, cy) = yaw.sin_cos();
    let y_rot = [
        [cy, 0.0, sy, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-sy, 0.0, cy, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];

    let (sr, cr) = roll.sin_cos();
    let z_rot = [
        [cr, sr, 0.0, 0.0],
        [-sr, cr, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];

    matrix.fill(0.0);
    for i in 0..4 {
        for j in 0..4 {
            for k in 0..4 {
                for l in 0..4 {
                    matrix[4 * i + l] += y_rot[i][j] * x_rot[j][k] * z_rot[k][l];
                }
            }
        }
    }
}

/// Assigns Euler angles (in degrees) to `vp` (`vlc_viewpoint_from_euler`).
pub fn vlc_viewpoint_from_euler(vp: &mut vlc_viewpoint_t, yaw: f32, pitch: f32, roll: f32) {
    vp.yaw = yaw;
    vp.pitch = pitch;
    vp.roll = roll;
}

/// Extracts Euler angles (in degrees) from `vp` (`vlc_viewpoint_to_euler`).
pub fn vlc_viewpoint_to_euler(
    vp: &vlc_viewpoint_t,
    yaw: &mut f32,
    pitch: &mut f32,
    roll: &mut f32,
) {
    *yaw = vp.yaw;
    *pitch = vp.pitch;
    *roll = vp.roll;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_init_defaults() {
        assert_eq!(FIELD_OF_VIEW_DEGREES_DEFAULT, 80.0);
        assert_eq!(FIELD_OF_VIEW_DEGREES_MIN, 20.0);
        assert_eq!(FIELD_OF_VIEW_DEGREES_MAX, 150.0);

        let mut vp = vlc_viewpoint_t {
            yaw: 45.0,
            pitch: -15.0,
            roll: 90.0,
            fov: 120.0,
        };
        vlc_viewpoint_init(&mut vp);
        assert_eq!(vp, vlc_viewpoint_t::default());
        assert_eq!(vp.yaw, 0.0);
        assert_eq!(vp.pitch, 0.0);
        assert_eq!(vp.roll, 0.0);
        assert_eq!(vp.fov, FIELD_OF_VIEW_DEGREES_DEFAULT);
    }

    #[test]
    fn clip_wraps_angles_and_clamps_fov() {
        let mut vp = vlc_viewpoint_t {
            yaw: 375.0,
            pitch: -405.0,
            roll: 720.0,
            fov: 5.0,
        };
        vlc_viewpoint_clip(&mut vp);
        assert!((vp.yaw - 15.0).abs() < 1e-6);
        assert!((vp.pitch - (-45.0)).abs() < 1e-6);
        assert!((vp.roll - 0.0).abs() < 1e-6);
        assert_eq!(vp.fov, FIELD_OF_VIEW_DEGREES_MIN);

        vp.fov = 210.0;
        vp.clip();
        assert_eq!(vp.fov, FIELD_OF_VIEW_DEGREES_MAX);

        vp.fov = 95.0;
        vp.clip();
        assert_eq!(vp.fov, 95.0);
    }

    #[test]
    fn euler_round_trip_preserves_fov() {
        let mut vp = VlcViewpoint::new();
        vp.fov = 110.0;
        vlc_viewpoint_from_euler(&mut vp, 33.5, -22.25, 11.75);

        let (mut y, mut p, mut r) = (0.0, 0.0, 0.0);
        vlc_viewpoint_to_euler(&vp, &mut y, &mut p, &mut r);
        assert_eq!((y, p, r), (33.5, -22.25, 11.75));
        assert_eq!(vp.to_euler(), (33.5, -22.25, 11.75));
        assert_eq!(vp.fov, 110.0);
    }

    #[test]
    fn to_4x4_identity_and_orthonormal_rotation() {
        let id_vp = vlc_viewpoint_t::default();
        let id = id_vp.to_4x4();
        let expected_id = [
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
        ];
        for (a, b) in id.iter().zip(expected_id.iter()) {
            assert!((a - b).abs() < 1e-6);
        }

        let mut rot_vp = vlc_viewpoint_t::default();
        vlc_viewpoint_from_euler(&mut rot_vp, 30.0, -45.0, 60.0);
        let mut m = [0.0_f32; 16];
        vlc_viewpoint_to_4x4(&rot_vp, &mut m);

        // Verify homogeneous coordinates in row 3 and column 3.
        assert!((m[3]).abs() < 1e-6);
        assert!((m[7]).abs() < 1e-6);
        assert!((m[11]).abs() < 1e-6);
        assert!((m[12]).abs() < 1e-6);
        assert!((m[13]).abs() < 1e-6);
        assert!((m[14]).abs() < 1e-6);
        assert!((m[15] - 1.0).abs() < 1e-6);

        // Verify upper-left 3x3 columns are orthonormal (M^T * M == I).
        for col_a in 0..3 {
            for col_b in 0..3 {
                let dot = (0..3)
                    .map(|row| m[4 * col_a + row] * m[4 * col_b + row])
                    .sum::<f32>();
                let expected = if col_a == col_b { 1.0 } else { 0.0 };
                assert!(
                    (dot - expected).abs() < 1e-5,
                    "col_a={col_a}, col_b={col_b}, dot={dot}"
                );
            }
        }
    }
}
