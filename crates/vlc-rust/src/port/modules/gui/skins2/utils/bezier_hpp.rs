//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/bezier.hpp`
//! (with implementation from `modules/gui/skins2/utils/bezier.cpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version
//! (`GPL-2.0-or-later`).

use std::sync::Arc;

use crate::prelude::*;

/// Maximum number of sampled segments along a skins2 Bezier curve (`MAX_BEZIER_POINT`).
pub const MAX_BEZIER_POINT: usize = 1023;

/// Values to indicate which coordinate(s) must be checked to consider
/// that two sampled curve points are distinct (`Bezier::Flag_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BezierFlag {
    /// `x` or `y` must be different (`kCoordsBoth`, default).
    #[default]
    CoordsBoth,
    /// Only `x` must be different (`kCoordsX`).
    CoordsX,
    /// Only `y` must be different (`kCoordsY`).
    CoordsY,
}

/// Alias matching the upstream nested `Bezier::Flag_t` name.
pub type Flag = BezierFlag;

/// Reference-counted handle to a [`Bezier`] curve (`BezierPtr`).
pub type BezierPtr = Arc<Bezier>;

/// Parametric Bezier curve sampled to integer pixel coordinates for VLC skins2.
#[derive(Debug, Clone, PartialEq)]
pub struct Bezier {
    /// Number of control points.
    nb_ctrl_pt: usize,
    /// Control point abscissas.
    ptx: Vec<f32>,
    /// Control point ordinates.
    pty: Vec<f32>,
    /// Precalculated factorials `0!..=(nb_ctrl_pt - 1)!`.
    ft: Vec<f32>,

    /// Number of sampled pixel points along the curve.
    nb_points: usize,
    /// Sampled X coordinates (`m_leftVect`).
    left_vect: Vec<i32>,
    /// Sampled Y coordinates (`m_topVect`).
    top_vect: Vec<i32>,
    /// Normalized parameter percentages in `[0.0, 1.0]` (`m_percVect`).
    perc_vect: Vec<f32>,
}

impl Bezier {
    /// Constructs a new sampled [`Bezier`] curve from control-point coordinates.
    ///
    /// If `abscissas` and `ordinates` differ in length, the shorter length is used.
    /// If no control points are supplied, the curve degenerates safely to `(0, 0)`.
    pub fn new(abscissas: &[f32], ordinates: &[f32], flag: BezierFlag) -> Self {
        let nb_ctrl_pt = abscissas.len().min(ordinates.len());
        let ptx = abscissas[..nb_ctrl_pt].to_vec();
        let pty = ordinates[..nb_ctrl_pt].to_vec();

        // Precalculate the factorials
        let mut ft = Vec::with_capacity(nb_ctrl_pt.max(1));
        ft.push(1.0_f32);
        for i in 1..nb_ctrl_pt {
            ft.push((i as f32) * ft[i - 1]);
        }

        let mut bezier = Self {
            nb_ctrl_pt,
            ptx,
            pty,
            ft,
            nb_points: 0,
            left_vect: Vec::new(),
            top_vect: Vec::new(),
            perc_vect: Vec::new(),
        };

        // Calculate the first point
        let (mut oldx, mut oldy) = bezier.compute_point(0.0);
        bezier.left_vect.push(oldx);
        bezier.top_vect.push(oldy);
        bezier.perc_vect.push(0.0);

        // Calculate the other points
        for j in 1..=MAX_BEZIER_POINT {
            let percentage = (j as f32) / (MAX_BEZIER_POINT as f32);
            let (cx, cy) = bezier.compute_point(percentage);
            let distinct = match flag {
                BezierFlag::CoordsBoth => cx != oldx || cy != oldy,
                BezierFlag::CoordsX => cx != oldx,
                BezierFlag::CoordsY => cy != oldy,
            };
            if distinct {
                bezier.perc_vect.push(percentage);
                bezier.left_vect.push(cx);
                bezier.top_vect.push(cy);
                oldx = cx;
                oldy = cy;
            }
        }

        // If we have only one distinct sampled point, duplicate it to simplify lookups.
        if bezier.left_vect.len() == 1 {
            bezier.left_vect.push(bezier.left_vect[0]);
            bezier.top_vect.push(bezier.top_vect[0]);
            bezier.perc_vect.push(1.0);
        }

        bezier.nb_points = bezier.left_vect.len();
        // Ensure that the percentage of the last point is always 1
        bezier.perc_vect[bezier.nb_points - 1] = 1.0;

        bezier
    }

    /// Validated constructor returning `Err` when control-point slices are empty
    /// or have mismatched lengths.
    pub fn try_new(
        abscissas: &[f32],
        ordinates: &[f32],
        flag: BezierFlag,
    ) -> VlcResult<Self> {
        if abscissas.is_empty() || ordinates.is_empty() {
            return Err(VlcError::InvalidArg(
                "bezier curve requires at least one control point".to_string(),
            ));
        }
        if abscissas.len() != ordinates.len() {
            return Err(VlcError::InvalidArg(format!(
                "mismatched control point coordinate lengths: {} vs {}",
                abscissas.len(),
                ordinates.len()
            )));
        }
        Ok(Self::new(abscissas, ordinates, flag))
    }

    /// Get the number of control points used to define the curve (`getNbCtrlPoints`).
    pub fn get_nb_ctrl_points(&self) -> usize {
        self.nb_ctrl_pt
    }

    /// Return the percentage (between `0.0` and `1.0`) of the curve point nearest
    /// to `(x, y)` (`getNearestPercent`).
    pub fn get_nearest_percent(&self, x: i32, y: i32) -> f32 {
        let nearest = self.find_nearest_point(x, y);
        self.perc_vect[nearest]
    }

    /// Return the distance of `(x, y)` to the curve, corrected by the given
    /// `x_scale` and `y_scale` factors (`getMinDist`).
    pub fn get_min_dist(&self, x: i32, y: i32, x_scale: f32, y_scale: f32) -> f32 {
        let nearest = self.find_nearest_point(x, y);
        let x_dist = (x_scale as f64) * ((self.left_vect[nearest] - x) as f64);
        let y_dist = (y_scale as f64) * ((self.top_vect[nearest] - y) as f64);
        (x_dist * x_dist + y_dist * y_dist).sqrt() as f32
    }

    /// Convenience wrapper for [`Self::get_min_dist`] with unit scale factors `(1.0, 1.0)`.
    pub fn get_min_dist_unscaled(&self, x: i32, y: i32) -> f32 {
        self.get_min_dist(x, y, 1.0, 1.0)
    }

    /// Get the coordinates `(x, y)` of the point at `t` percent of the curve
    /// (`t` in `[0.0, 1.0]`) (`getPoint`).
    pub fn get_point(&self, t: f32) -> (i32, i32) {
        let mut ref_point = 0usize;
        let mut min_diff = (self.perc_vect[0] - t).abs();
        if min_diff.is_nan() {
            return (self.left_vect[0], self.top_vect[0]);
        }

        // The percentages are stored in increasing order, so we can stop as soon
        // as `diff` starts increasing.
        while ref_point < self.nb_points {
            let diff = (self.perc_vect[ref_point] - t).abs();
            if diff <= min_diff {
                ref_point += 1;
                min_diff = diff;
            } else {
                break;
            }
        }

        let idx = ref_point.saturating_sub(1);
        (self.left_vect[idx], self.top_vect[idx])
    }

    /// Get the width (maximum abscissa + 1) of the curve (`getWidth`).
    pub fn get_width(&self) -> i32 {
        let mut width = 0;
        for i in 0..self.nb_points {
            if self.left_vect[i] >= width {
                width = self.left_vect[i] + 1;
            }
        }
        width
    }

    /// Get the height (maximum ordinate + 1) of the curve (`getHeight`).
    pub fn get_height(&self) -> i32 {
        let mut height = 0;
        for i in 0..self.nb_points {
            if self.top_vect[i] >= height {
                height = self.top_vect[i] + 1;
            }
        }
        height
    }

    /// Return the index of the curve point nearest to `(x, y)`.
    fn find_nearest_point(&self, x: i32, y: i32) -> usize {
        let mut ref_point = 0usize;
        let dx0 = (self.left_vect[0] as i64) - (x as i64);
        let dy0 = (self.top_vect[0] as i64) - (y as i64);
        let mut min_dist = dx0 * dx0 + dy0 * dy0;

        for i in 1..self.nb_points {
            let dx = (self.left_vect[i] as i64) - (x as i64);
            let dy = (self.top_vect[i] as i64) - (y as i64);
            let dist = dx * dx + dy * dy;
            if dist < min_dist {
                min_dist = dist;
                ref_point = i;
            }
        }

        ref_point
    }

    /// Compute the rounded integer coordinates `(x, y)` for parameter `t`.
    fn compute_point(&self, t: f32) -> (i32, i32) {
        let mut x_pos = 0.0_f32;
        let mut y_pos = 0.0_f32;
        if self.nb_ctrl_pt > 0 {
            let degree = self.nb_ctrl_pt - 1;
            for i in 0..self.nb_ctrl_pt {
                let coeff = self.compute_coeff(i, degree, t);
                x_pos += self.ptx[i] * coeff;
                y_pos += self.pty[i] * coeff;
            }
        }
        (x_pos.round_ties_even() as i32, y_pos.round_ties_even() as i32)
    }

    /// Compute the Bernstein basis polynomial coefficient `C(n, i) * t^i * (1 - t)^(n - i)`.
    #[inline]
    fn compute_coeff(&self, i: usize, n: usize, t: f32) -> f32 {
        Self::power(t, i) * Self::power(1.0 - t, n - i) * (self.ft[n] / self.ft[i] / self.ft[n - i])
    }

    /// Compute `x^n`.
    #[inline]
    fn power(x: f32, n: usize) -> f32 {
        x.powi(n as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_bezier_endpoints_midpoint_and_bounds() {
        let curve = Bezier::new(&[0.0, 100.0], &[0.0, 50.0], BezierFlag::CoordsBoth);
        assert_eq!(curve.get_nb_ctrl_points(), 2);
        assert_eq!(curve.get_point(0.0), (0, 0));
        assert_eq!(curve.get_point(0.5), (50, 25));
        assert_eq!(curve.get_point(1.0), (100, 50));
        assert_eq!(curve.get_width(), 101);
        assert_eq!(curve.get_height(), 51);
    }

    #[test]
    fn single_control_point_duplicates_and_computes_distance() {
        let curve = Bezier::new(&[12.0], &[34.0], BezierFlag::CoordsBoth);
        assert_eq!(curve.get_nb_ctrl_points(), 1);
        assert_eq!(curve.get_point(0.0), (12, 34));
        assert_eq!(curve.get_point(1.0), (12, 34));
        assert_eq!(curve.get_nearest_percent(12, 34), 0.0);
        assert!((curve.get_min_dist_unscaled(15, 38) - 5.0).abs() < 1e-5);
        let scaled = curve.get_min_dist(15, 38, 2.0, 1.5);
        let expected = (6.0_f32 * 6.0 + 6.0 * 6.0).sqrt();
        assert!((scaled - expected).abs() < 1e-4);
    }

    #[test]
    fn quadratic_bezier_nearest_percent_and_scaled_dist() {
        let curve = Bezier::new(
            &[0.0, 50.0, 100.0],
            &[0.0, 100.0, 0.0],
            BezierFlag::CoordsBoth,
        );
        assert_eq!(curve.get_point(0.5), (50, 50));
        assert!((curve.get_nearest_percent(50, 50) - 0.5).abs() < 0.01);
        assert!(curve.get_min_dist_unscaled(50, 50) < 1e-5);
        assert!((curve.get_min_dist(50, 60, 2.0, 1.5) - 15.0).abs() < 1e-4);
    }

    #[test]
    fn coord_flags_and_validation() {
        let x_only = Bezier::new(&[10.0, 10.0], &[0.0, 20.0], BezierFlag::CoordsX);
        assert_eq!(x_only.get_point(0.0), (10, 0));
        assert_eq!(x_only.get_point(0.5), (10, 0));
        assert_eq!(x_only.get_point(1.0), (10, 0));

        let y_only = Bezier::new(&[10.0, 10.0], &[0.0, 20.0], BezierFlag::CoordsY);
        assert_eq!(y_only.get_point(0.0), (10, 0));
        assert_eq!(y_only.get_point(0.5), (10, 10));
        assert_eq!(y_only.get_point(1.0), (10, 20));
        assert_eq!(y_only.get_point(f32::NAN), (10, 0));

        assert!(matches!(
            Bezier::try_new(&[], &[], BezierFlag::CoordsBoth),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            Bezier::try_new(&[0.0, 1.0], &[0.0], BezierFlag::CoordsBoth),
            Err(VlcError::InvalidArg(_))
        ));
        assert_eq!(MAX_BEZIER_POINT, 1023);
    }
}
