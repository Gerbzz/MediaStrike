//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/bezier.cpp`
//! (and its companion declaration in `modules/gui/skins2/utils/bezier.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! Licensed under GPL-2.0-or-later (GNU General Public License, version 2 or later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Maximum number of sampling steps along the Bézier curve (`MAX_BEZIER_POINT`).
pub const MAX_BEZIER_POINT: usize = 1023;

/// Values to indicate which coordinate(s) must be checked to consider
/// that two sampled curve points are distinct (`Bezier::Flag_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BezierFlag {
    /// Either `x` or `y` must be different (`kCoordsBoth`, default).
    #[default]
    CoordsBoth,
    /// Only `x` must be different (`kCoordsX`).
    CoordsX,
    /// Only `y` must be different (`kCoordsY`).
    CoordsY,
}

/// Alias matching the upstream C++ enum name `Bezier::Flag_t`.
pub type FlagT = BezierFlag;

/// Pre-sampled integer-coordinate Bézier curve used by `skins2` sliders and paths.
#[derive(Debug, Clone, PartialEq)]
pub struct Bezier {
    /// Number of control points (`m_nbCtrlPt`).
    nb_ctrl_pt: usize,
    /// Abscissas of the control points (`m_ptx`).
    ptx: Vec<f32>,
    /// Ordinates of the control points (`m_pty`).
    pty: Vec<f32>,
    /// Precalculated factorials `0!..=(nb_ctrl_pt - 1)!` (`m_ft`).
    ft: Vec<f32>,
    /// Number of distinct sampled points used by the curve (`m_nbPoints`).
    nb_points: usize,
    /// Sampled integer x-coordinates (`m_leftVect`).
    left_vect: Vec<i32>,
    /// Sampled integer y-coordinates (`m_topVect`).
    top_vect: Vec<i32>,
    /// Percentages in `[0.0, 1.0]` associated with each sampled point (`m_percVect`).
    perc_vect: Vec<f32>,
}

impl Bezier {
    /// Construct a `Bezier` curve from matching slices of control point abscissas
    /// and ordinates, returning `Err(VlcError::InvalidArg(_))` if the slice lengths differ.
    pub fn try_new(abscissas: &[f32], ordinates: &[f32], flag: BezierFlag) -> VlcResult<Self> {
        if abscissas.len() != ordinates.len() {
            return Err(VlcError::InvalidArg(format!(
                "bezier control point length mismatch: {} abscissas vs {} ordinates",
                abscissas.len(),
                ordinates.len()
            )));
        }
        Ok(Self::from_matched_slices(abscissas, ordinates, flag))
    }

    /// Construct a `Bezier` curve from control point abscissas and ordinates.
    ///
    /// # Panics
    /// Panics if `abscissas.len() != ordinates.len()`.
    pub fn new(abscissas: &[f32], ordinates: &[f32], flag: BezierFlag) -> Self {
        assert_eq!(
            abscissas.len(),
            ordinates.len(),
            "abscissas and ordinates must have the same length"
        );
        Self::from_matched_slices(abscissas, ordinates, flag)
    }

    fn from_matched_slices(abscissas: &[f32], ordinates: &[f32], flag: BezierFlag) -> Self {
        let nb_ctrl_pt = abscissas.len();

        // Precalculate the factorials
        let mut ft = Vec::with_capacity(nb_ctrl_pt.max(1));
        ft.push(1.0_f32);
        for i in 1..nb_ctrl_pt {
            ft.push((i as f32) * ft[i - 1]);
        }

        let mut bezier = Self {
            nb_ctrl_pt,
            ptx: abscissas.to_vec(),
            pty: ordinates.to_vec(),
            ft,
            nb_points: 0,
            left_vect: Vec::new(),
            top_vect: Vec::new(),
            perc_vect: Vec::new(),
        };

        // Calculate the first point
        let (mut old_x, mut old_y) = bezier.compute_point(0.0);
        bezier.left_vect.push(old_x);
        bezier.top_vect.push(old_y);
        bezier.perc_vect.push(0.0);

        // Calculate the other points
        for j in 1..=MAX_BEZIER_POINT {
            let percentage = (j as f32) / (MAX_BEZIER_POINT as f32);
            let (cx, cy) = bezier.compute_point(percentage);
            let is_distinct = match flag {
                BezierFlag::CoordsBoth => cx != old_x || cy != old_y,
                BezierFlag::CoordsX => cx != old_x,
                BezierFlag::CoordsY => cy != old_y,
            };
            if is_distinct {
                bezier.perc_vect.push(percentage);
                bezier.left_vect.push(cx);
                bezier.top_vect.push(cy);
                old_x = cx;
                old_y = cy;
            }
        }
        bezier.nb_points = bezier.left_vect.len();

        // If we have only one distinct point, duplicate it to simplify lookup algorithms.
        if bezier.nb_points == 1 {
            let x0 = bezier.left_vect[0];
            let y0 = bezier.top_vect[0];
            bezier.left_vect.push(x0);
            bezier.top_vect.push(y0);
            bezier.perc_vect.push(1.0);
            bezier.nb_points = 2;
        }

        // Ensure that the percentage of the last point is always 1.
        let last = bezier.nb_points - 1;
        bezier.perc_vect[last] = 1.0;

        bezier
    }

    /// Get the number of control points used to define the curve.
    pub fn get_nb_ctrl_points(&self) -> usize {
        self.nb_ctrl_pt
    }

    /// Get the number of distinct sampled points stored by the curve.
    pub fn get_nb_points(&self) -> usize {
        self.nb_points
    }

    /// Return the percentage (between `0.0` and `1.0`) of the curve point nearest to `(x, y)`.
    pub fn get_nearest_percent(&self, x: i32, y: i32) -> f32 {
        let nearest = self.find_nearest_point(x, y);
        self.perc_vect[nearest]
    }

    /// Return the distance of `(x, y)` to the curve, corrected by the given scale factors.
    pub fn get_min_dist(&self, x: i32, y: i32, x_scale: f32, y_scale: f32) -> f32 {
        let nearest = self.find_nearest_point(x, y);
        let x_dist = (x_scale as f64) * ((self.left_vect[nearest] - x) as f64);
        let y_dist = (y_scale as f64) * ((self.top_vect[nearest] - y) as f64);
        (x_dist * x_dist + y_dist * y_dist).sqrt() as f32
    }

    /// Return the unscaled distance of `(x, y)` to the curve (`x_scale = 1.0`, `y_scale = 1.0`).
    pub fn get_min_dist_unscaled(&self, x: i32, y: i32) -> f32 {
        self.get_min_dist(x, y, 1.0, 1.0)
    }

    /// Get the coordinates `(x, y)` of the point at `t` percent of the curve (`t` in `0.0..=1.0`).
    pub fn get_point(&self, t: f32) -> (i32, i32) {
        if t.is_nan() {
            return (self.left_vect[0], self.top_vect[0]);
        }

        // Find the precalculated point whose percentage is nearest to t.
        let mut ref_point = 0usize;
        let mut min_diff = (self.perc_vect[0] - t).abs();

        // The percentages are stored in increasing order, so we can stop the loop
        // as soon as `diff` starts increasing.
        while ref_point < self.nb_points {
            let diff = (self.perc_vect[ref_point] - t).abs();
            if diff <= min_diff {
                ref_point += 1;
                min_diff = diff;
            } else {
                break;
            }
        }

        // The searched point is (ref_point - 1).
        let idx = ref_point.saturating_sub(1);
        (self.left_vect[idx], self.top_vect[idx])
    }

    /// Get the width (maximum abscissa + 1, or 0 if all abscissas are negative) of the curve.
    pub fn get_width(&self) -> i32 {
        let mut width = 0i32;
        for i in 0..self.nb_points {
            if self.left_vect[i] >= width {
                width = self.left_vect[i] + 1;
            }
        }
        width
    }

    /// Get the height (maximum ordinate + 1, or 0 if all ordinates are negative) of the curve.
    pub fn get_height(&self) -> i32 {
        let mut height = 0i32;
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
        let dx0 = (self.left_vect[0] - x) as i64;
        let dy0 = (self.top_vect[0] - y) as i64;
        let mut min_dist = dx0 * dx0 + dy0 * dy0;

        for i in 1..self.nb_points {
            let dx = (self.left_vect[i] - x) as i64;
            let dy = (self.top_vect[i] - y) as i64;
            let dist = dx * dx + dy * dy;
            if dist < min_dist {
                min_dist = dist;
                ref_point = i;
            }
        }

        ref_point
    }

    #[inline]
    fn power(x: f32, n: i32) -> f32 {
        x.powi(n)
    }

    #[inline]
    fn compute_coeff(&self, i: usize, n: usize, t: f32) -> f32 {
        Self::power(t, i as i32)
            * Self::power(1.0 - t, (n - i) as i32)
            * (self.ft[n] / self.ft[i] / self.ft[n - i])
    }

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

        (
            x_pos.round_ties_even() as i32,
            y_pos.round_ties_even() as i32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_control_point_duplicates_endpoint() {
        let curve = Bezier::new(&[42.0], &[17.0], BezierFlag::CoordsBoth);
        assert_eq!(curve.get_nb_ctrl_points(), 1);
        assert_eq!(curve.get_nb_points(), 2);
        assert_eq!(curve.get_point(0.0), (42, 17));
        assert_eq!(curve.get_point(0.5), (42, 17));
        assert_eq!(curve.get_point(1.0), (42, 17));
        assert_eq!(curve.get_width(), 43);
        assert_eq!(curve.get_height(), 18);
        assert_eq!(curve.get_nearest_percent(42, 17), 0.0);
        assert_eq!(curve.get_min_dist_unscaled(42, 17), 0.0);
    }

    #[test]
    fn linear_segment_sampling_and_flags() {
        let horiz = Bezier::new(&[0.0, 100.0], &[0.0, 0.0], BezierFlag::CoordsBoth);
        assert_eq!(horiz.get_nb_points(), 101);
        assert_eq!(horiz.get_point(0.0), (0, 0));
        assert_eq!(horiz.get_point(0.5), (50, 0));
        assert_eq!(horiz.get_point(1.0), (100, 0));
        assert!((horiz.get_nearest_percent(25, 10) - 0.25).abs() < 0.005);
        assert!((horiz.get_min_dist_unscaled(25, 10) - 10.0).abs() < 1e-5);
        assert!((horiz.get_min_dist(25, 10, 1.0, 2.0) - 20.0).abs() < 1e-5);

        let horiz_y_only = Bezier::new(&[0.0, 100.0], &[0.0, 0.0], BezierFlag::CoordsY);
        assert_eq!(horiz_y_only.get_nb_points(), 2);
        assert_eq!(horiz_y_only.get_point(1.0), (0, 0));

        let vert_x_only = Bezier::new(&[5.0, 5.0], &[0.0, 50.0], BezierFlag::CoordsX);
        assert_eq!(vert_x_only.get_nb_points(), 2);
        assert_eq!(vert_x_only.get_point(1.0), (5, 0));
    }

    #[test]
    fn cubic_bezier_midpoint_bounds_and_distance() {
        let cubic = Bezier::new(
            &[0.0, 0.0, 100.0, 100.0],
            &[0.0, 100.0, 100.0, 0.0],
            BezierFlag::CoordsBoth,
        );
        assert_eq!(cubic.get_nb_ctrl_points(), 4);
        assert_eq!(cubic.get_point(0.0), (0, 0));
        assert_eq!(cubic.get_point(0.5), (50, 75));
        assert_eq!(cubic.get_point(1.0), (100, 0));
        assert_eq!(cubic.get_width(), 101);
        assert_eq!(cubic.get_height(), 76);
        assert_eq!(cubic.get_min_dist_unscaled(50, 75), 0.0);
        assert!((cubic.get_nearest_percent(50, 75) - 0.5).abs() < 0.005);
    }

    #[test]
    fn try_new_and_extreme_t_values() {
        let err = Bezier::try_new(&[0.0, 10.0], &[0.0], BezierFlag::CoordsBoth).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let curve = Bezier::try_new(&[0.0, 10.0], &[0.0, 20.0], BezierFlag::CoordsBoth).unwrap();
        assert_eq!(curve.get_point(-0.5), (0, 0));
        assert_eq!(curve.get_point(1.5), (10, 20));
        assert_eq!(curve.get_point(f32::NAN), (0, 0));
    }
}
