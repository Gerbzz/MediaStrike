//! Pure-Rust port of `videolan/vlc` `src/misc/viewpoint.c` (with required
//! definitions from `include/vlc_viewpoint.h` and `include/vlc_es.h`).
//!
//! Upstream provenance:
//! - File: `src/misc/viewpoint.c`
//! - Copyright (C) 2017–2019 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// Default vertical/horizontal field of view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;
/// Maximum allowed field of view in degrees (`FIELD_OF_VIEW_DEGREES_MAX`).
pub const FIELD_OF_VIEW_DEGREES_MAX: f32 = 150.0;
/// Minimum allowed field of view in degrees (`FIELD_OF_VIEW_DEGREES_MIN`).
pub const FIELD_OF_VIEW_DEGREES_MIN: f32 = 20.0;

/// Picture orientation (`video_orientation_t` in `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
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

/// Video and audio viewpoint (`vlc_viewpoint_t` in `vlc_viewpoint.h`).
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
    /// Creates an initialized viewpoint with zero angles and default FOV (`80.0` deg).
    pub const fn new() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }

    /// Resets the viewpoint to zero Euler angles and default FOV.
    pub fn init(&mut self) {
        vlc_viewpoint_init(self);
    }

    /// Wraps Euler angles modulo 360 degrees and clamps `fov` to `[20.0, 150.0]`.
    pub fn clip(&mut self) {
        vlc_viewpoint_clip(self);
    }

    /// Converts this viewpoint into a column-major 4x4 transformation matrix.
    pub fn to_4x4(&self) -> [f32; 16] {
        let mut m = [0.0f32; 16];
        vlc_viewpoint_to_4x4(self, &mut m);
        m
    }

    /// Sets yaw, pitch, and roll from a picture orientation without modifying `fov`.
    pub fn set_from_orientation(&mut self, orient: VideoOrientation) {
        vlc_viewpoint_from_orientation(self, orient);
    }

    /// Sets yaw, pitch, and roll in degrees without modifying `fov`.
    pub fn set_from_euler(&mut self, yaw: f32, pitch: f32, roll: f32) {
        vlc_viewpoint_from_euler(self, yaw, pitch, roll);
    }

    /// Returns `(yaw, pitch, roll)` in degrees.
    pub const fn to_euler(&self) -> (f32, f32, f32) {
        (self.yaw, self.pitch, self.roll)
    }
}

/// Initializes a viewpoint to zero yaw/pitch/roll and `FIELD_OF_VIEW_DEGREES_DEFAULT`.
pub fn vlc_viewpoint_init(vp: &mut VlcViewpoint) {
    vp.yaw = 0.0;
    vp.pitch = 0.0;
    vp.roll = 0.0;
    vp.fov = FIELD_OF_VIEW_DEGREES_DEFAULT;
}

/// Normalizes yaw/pitch/roll with `fmodf(..., 360.0)` and clamps `fov` to
/// `[FIELD_OF_VIEW_DEGREES_MIN, FIELD_OF_VIEW_DEGREES_MAX]`.
pub fn vlc_viewpoint_clip(vp: &mut VlcViewpoint) {
    vp.yaw %= 360.0;
    vp.pitch %= 360.0;
    vp.roll %= 360.0;
    vp.fov = vp
        .fov
        .clamp(FIELD_OF_VIEW_DEGREES_MIN, FIELD_OF_VIEW_DEGREES_MAX);
}

/// Generates a column-major 4x4 rotation matrix corresponding to `vp`.
///
/// Mathematically equivalent to `z_rot * x_rot * y_rot` stored in column-major layout.
pub fn vlc_viewpoint_to_4x4(vp: &VlcViewpoint, m: &mut [f32; 16]) {
    let yaw = -vp.yaw * std::f32::consts::PI / 180.0;
    let pitch = -vp.pitch * std::f32::consts::PI / 180.0;
    let roll = -vp.roll * std::f32::consts::PI / 180.0;

    let (s, c) = pitch.sin_cos();
    let x_rot: [[f32; 4]; 4] = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, c, -s, 0.0],
        [0.0, s, c, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];

    let (s, c) = yaw.sin_cos();
    let y_rot: [[f32; 4]; 4] = [
        [c, 0.0, s, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-s, 0.0, c, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];

    let (s, c) = roll.sin_cos();
    let z_rot: [[f32; 4]; 4] = [
        [c, s, 0.0, 0.0],
        [-s, c, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];

    // Column-major matrix multiplication mathematically equal to
    // z_rot * x_rot * y_rot
    m.fill(0.0);
    for i in 0..4 {
        for j in 0..4 {
            for k in 0..4 {
                for l in 0..4 {
                    m[4 * i + l] += y_rot[i][j] * x_rot[j][k] * z_rot[k][l];
                }
            }
        }
    }
}

/// Sets the viewpoint's Euler angles from a `VideoOrientation`.
pub fn vlc_viewpoint_from_orientation(vp: &mut VlcViewpoint, orient: VideoOrientation) {
    match orient {
        VideoOrientation::TopLeft | VideoOrientation::TopRight => {
            vlc_viewpoint_from_euler(vp, 0.0, 0.0, 0.0);
        }
        VideoOrientation::RightTop | VideoOrientation::RightBottom => {
            vlc_viewpoint_from_euler(vp, 0.0, 0.0, -90.0);
        }
        VideoOrientation::BottomRight | VideoOrientation::BottomLeft => {
            vlc_viewpoint_from_euler(vp, 0.0, 0.0, -180.0);
        }
        VideoOrientation::LeftBottom | VideoOrientation::LeftTop => {
            vlc_viewpoint_from_euler(vp, 0.0, 0.0, -270.0);
        }
    }
}

/// Sets the viewpoint's yaw, pitch, and roll Euler angles in degrees.
pub fn vlc_viewpoint_from_euler(vp: &mut VlcViewpoint, yaw: f32, pitch: f32, roll: f32) {
    vp.yaw = yaw;
    vp.pitch = pitch;
    vp.roll = roll;
}

/// Extracts the viewpoint's yaw, pitch, and roll Euler angles in degrees.
pub fn vlc_viewpoint_to_euler(
    vp: &VlcViewpoint,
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

    fn assert_mat_approx_eq(actual: &[f32; 16], expected: &[f32; 16], eps: f32) {
        for (idx, (&a, &e)) in actual.iter().zip(expected.iter()).enumerate() {
            assert!(
                (a - e).abs() <= eps,
                "matrix element {idx} mismatch: actual={a}, expected={e}"
            );
        }
    }

    #[test]
    fn test_viewpoint_init_and_clip() {
        let mut vp = VlcViewpoint {
            yaw: 405.0,
            pitch: -375.0,
            roll: 720.0,
            fov: 200.0,
        };
        vlc_viewpoint_clip(&mut vp);
        assert!((vp.yaw - 45.0).abs() < 1e-6);
        assert!((vp.pitch - -15.0).abs() < 1e-6);
        assert!(vp.roll.abs() < 1e-6);
        assert_eq!(vp.fov, FIELD_OF_VIEW_DEGREES_MAX);

        vp.fov = 5.0;
        vlc_viewpoint_clip(&mut vp);
        assert_eq!(vp.fov, FIELD_OF_VIEW_DEGREES_MIN);

        vlc_viewpoint_init(&mut vp);
        assert_eq!(vp, VlcViewpoint::new());
        assert_eq!(vp.fov, FIELD_OF_VIEW_DEGREES_DEFAULT);
    }

    #[test]
    fn test_viewpoint_identity_matrix() {
        let vp = VlcViewpoint::new();
        let mut m = [0.0f32; 16];
        vlc_viewpoint_to_4x4(&vp, &mut m);
        #[rustfmt::skip]
        let identity = [
            1.0, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
        ];
        assert_mat_approx_eq(&m, &identity, 1e-6);
    }

    #[test]
    fn test_viewpoint_to_4x4_axis_rotations_and_orthonormality() {
        // +90 deg yaw => angle = -pi/2 => sin=-1, cos=0 in y_rot
        let mut vp = VlcViewpoint::new();
        vlc_viewpoint_from_euler(&mut vp, 90.0, 0.0, 0.0);
        let m_yaw = vp.to_4x4();
        #[rustfmt::skip]
        let expected_yaw = [
            0.0, 0.0, -1.0, 0.0,
            0.0, 1.0,  0.0, 0.0,
            1.0, 0.0,  0.0, 0.0,
            0.0, 0.0,  0.0, 1.0,
        ];
        assert_mat_approx_eq(&m_yaw, &expected_yaw, 1e-5);

        // Combined Euler angles produce an orthonormal rotation matrix (M^T * M == I)
        vlc_viewpoint_from_euler(&mut vp, 33.0, -24.0, 57.0);
        let m = vp.to_4x4();
        for col_a in 0..4 {
            for col_b in 0..4 {
                let dot: f32 = (0..4).map(|r| m[4 * col_a + r] * m[4 * col_b + r]).sum();
                let expected = if col_a == col_b { 1.0 } else { 0.0 };
                assert!(
                    (dot - expected).abs() < 1e-5,
                    "dot({col_a}, {col_b}) = {dot}, expected {expected}"
                );
            }
        }
    }

    #[test]
    fn test_viewpoint_from_orientation_and_euler() {
        let mut vp = VlcViewpoint::new();
        vp.fov = 95.0;

        let cases = [
            (VideoOrientation::NORMAL, 0.0),
            (VideoOrientation::HFLIPPED, 0.0),
            (VideoOrientation::ROTATED_90, -90.0),
            (VideoOrientation::ANTI_TRANSPOSED, -90.0),
            (VideoOrientation::ROTATED_180, -180.0),
            (VideoOrientation::VFLIPPED, -180.0),
            (VideoOrientation::ROTATED_270, -270.0),
            (VideoOrientation::TRANSPOSED, -270.0),
        ];

        for (orient, expected_roll) in cases {
            vlc_viewpoint_from_orientation(&mut vp, orient);
            let (mut yaw, mut pitch, mut roll) = (99.0, 99.0, 99.0);
            vlc_viewpoint_to_euler(&vp, &mut yaw, &mut pitch, &mut roll);
            assert_eq!(yaw, 0.0);
            assert_eq!(pitch, 0.0);
            assert_eq!(roll, expected_roll);
            assert_eq!(vp.fov, 95.0);
        }
    }
}
