//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/anchor.cpp`.
//!
//! Upstream source: `modules/gui/skins2/src/anchor.cpp` (with supporting interface
//! definitions from `anchor.hpp`, `bezier.cpp`/`bezier.hpp`, and `position.hpp`).
//!
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later)
//! / GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use crate::prelude::*;

/// Maximum number of sample steps used when rasterizing a Bezier curve.
pub const MAX_BEZIER_POINT: usize = 1023;

/// Coordinate comparison mode when deduplicating sampled Bezier curve points.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CoordsFlag {
    /// Either `x` or `y` must differ from the previous sampled point.
    #[default]
    Both,
    /// Only `x` must differ from the previous sampled point.
    X,
    /// Only `y` must differ from the previous sampled point.
    Y,
}

/// Discretized Bezier curve in anchor-local coordinates `(0, 0)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Bezier {
    nb_ctrl_pt: usize,
    pt_x: Vec<f32>,
    pt_y: Vec<f32>,
    factorials: Vec<f32>,
    left_vect: Vec<i32>,
    top_vect: Vec<i32>,
    perc_vect: Vec<f32>,
}

impl Bezier {
    /// Construct a new discretized Bezier curve from control-point abscissas and ordinates.
    pub fn try_new(abscissas: &[f32], ordinates: &[f32], flag: CoordsFlag) -> VlcResult<Self> {
        if abscissas.is_empty() || abscissas.len() != ordinates.len() {
            return Err(VlcError::InvalidArg(
                "Bezier control points must be non-empty and have matching x/y lengths".into(),
            ));
        }

        let nb_ctrl_pt = abscissas.len();
        let pt_x = abscissas.to_vec();
        let pt_y = ordinates.to_vec();

        let mut factorials = Vec::with_capacity(nb_ctrl_pt);
        factorials.push(1.0_f32);
        for i in 1..nb_ctrl_pt {
            factorials.push((i as f32) * factorials[i - 1]);
        }

        let mut left_vect = Vec::new();
        let mut top_vect = Vec::new();
        let mut perc_vect = Vec::new();

        let (mut old_x, mut old_y) = Self::compute_point_raw(&pt_x, &pt_y, &factorials, 0.0);
        left_vect.push(old_x);
        top_vect.push(old_y);
        perc_vect.push(0.0);

        for j in 1..=MAX_BEZIER_POINT {
            let percentage = (j as f32) / (MAX_BEZIER_POINT as f32);
            let (cx, cy) = Self::compute_point_raw(&pt_x, &pt_y, &factorials, percentage);
            let distinct = match flag {
                CoordsFlag::Both => cx != old_x || cy != old_y,
                CoordsFlag::X => cx != old_x,
                CoordsFlag::Y => cy != old_y,
            };
            if distinct {
                perc_vect.push(percentage);
                left_vect.push(cx);
                top_vect.push(cy);
                old_x = cx;
                old_y = cy;
            }
        }

        // Duplicate a single-point curve so distance/percent algorithms always have >= 2 points.
        if left_vect.len() == 1 {
            left_vect.push(left_vect[0]);
            top_vect.push(top_vect[0]);
            perc_vect.push(1.0);
        }

        if let Some(last) = perc_vect.last_mut() {
            *last = 1.0;
        }

        Ok(Self {
            nb_ctrl_pt,
            pt_x,
            pt_y,
            factorials,
            left_vect,
            top_vect,
            perc_vect,
        })
    }

    /// Construct a single-point curve at `(x, y)`.
    pub fn point_curve(x: f32, y: f32) -> Self {
        let rx = x.round_ties_even() as i32;
        let ry = y.round_ties_even() as i32;
        Self {
            nb_ctrl_pt: 1,
            pt_x: vec![x],
            pt_y: vec![y],
            factorials: vec![1.0],
            left_vect: vec![rx, rx],
            top_vect: vec![ry, ry],
            perc_vect: vec![0.0, 1.0],
        }
    }

    /// Construct a straight line segment curve between `(x1, y1)` and `(x2, y2)`.
    pub fn line(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self::try_new(&[x1, x2], &[y1, y2], CoordsFlag::Both)
            .expect("two control points always form a valid Bezier curve")
    }

    /// Number of control points defining the curve.
    pub fn nb_ctrl_points(&self) -> usize {
        self.nb_ctrl_pt
    }

    /// Number of discretized points stored along the curve.
    pub fn nb_points(&self) -> usize {
        self.left_vect.len()
    }

    /// Percentage (`0.0..=1.0`) of the curve point nearest to `(x, y)`.
    pub fn nearest_percent(&self, x: i32, y: i32) -> f32 {
        let nearest = self.find_nearest_point(x, y);
        self.perc_vect[nearest]
    }

    /// Euclidean distance from `(x, y)` to the nearest point on the curve.
    pub fn min_dist(&self, x: i32, y: i32) -> f32 {
        self.min_dist_scaled(x, y, 1.0, 1.0)
    }

    /// Euclidean distance from `(x, y)` to the nearest point on the curve, scaled by `(x_scale, y_scale)`.
    pub fn min_dist_scaled(&self, x: i32, y: i32, x_scale: f32, y_scale: f32) -> f32 {
        let nearest = self.find_nearest_point(x, y);
        let x_dist = (x_scale as f64) * f64::from(self.left_vect[nearest] - x);
        let y_dist = (y_scale as f64) * f64::from(self.top_vect[nearest] - y);
        (x_dist * x_dist + y_dist * y_dist).sqrt() as f32
    }

    /// Coordinates of the discretized point whose percentage is nearest to `t` (`0.0..=1.0`).
    pub fn point(&self, t: f32) -> (i32, i32) {
        let mut ref_point = 0usize;
        let mut min_diff = (self.perc_vect[0] - t).abs();

        while ref_point < self.perc_vect.len() {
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

    /// Maximum abscissa extent (`max_x + 1`, or `0` if all points have negative `x`).
    pub fn width(&self) -> i32 {
        let mut width = 0;
        for &lx in &self.left_vect {
            if lx >= width {
                width = lx + 1;
            }
        }
        width
    }

    /// Maximum ordinate extent (`max_y + 1`, or `0` if all points have negative `y`).
    pub fn height(&self) -> i32 {
        let mut height = 0;
        for &ty in &self.top_vect {
            if ty >= height {
                height = ty + 1;
            }
        }
        height
    }

    fn find_nearest_point(&self, x: i32, y: i32) -> usize {
        let mut ref_point = 0usize;
        let dx0 = i64::from(self.left_vect[0]) - i64::from(x);
        let dy0 = i64::from(self.top_vect[0]) - i64::from(y);
        let mut min_dist = dx0 * dx0 + dy0 * dy0;

        for i in 1..self.left_vect.len() {
            let dx = i64::from(self.left_vect[i]) - i64::from(x);
            let dy = i64::from(self.top_vect[i]) - i64::from(y);
            let dist = dx * dx + dy * dy;
            if dist < min_dist {
                min_dist = dist;
                ref_point = i;
            }
        }

        ref_point
    }

    fn compute_coeff(i: usize, n: usize, t: f32, factorials: &[f32]) -> f32 {
        t.powi(i as i32)
            * (1.0_f32 - t).powi((n - i) as i32)
            * (factorials[n] / factorials[i] / factorials[n - i])
    }

    fn compute_point_raw(
        pt_x: &[f32],
        pt_y: &[f32],
        factorials: &[f32],
        t: f32,
    ) -> (i32, i32) {
        let nb_ctrl_pt = pt_x.len();
        let mut x_pos = 0.0_f32;
        let mut y_pos = 0.0_f32;
        for i in 0..nb_ctrl_pt {
            let coeff = Self::compute_coeff(i, nb_ctrl_pt - 1, t, factorials);
            x_pos += pt_x[i] * coeff;
            y_pos += pt_y[i] * coeff;
        }
        (x_pos.round_ties_even() as i32, y_pos.round_ties_even() as i32)
    }
}

/// Position of an anchor relative to its parent layout.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Position {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Position {
    /// Create a position from `(left, top)` with zero extent.
    pub const fn from_origin(left: i32, top: i32) -> Self {
        Self {
            left,
            top,
            right: left,
            bottom: top,
        }
    }

    /// Create a position from `(left, top, right, bottom)`.
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub const fn get_left(&self) -> i32 {
        self.left
    }

    pub const fn get_top(&self) -> i32 {
        self.top
    }

    pub const fn get_right(&self) -> i32 {
        self.right
    }

    pub const fn get_bottom(&self) -> i32 {
        self.bottom
    }

    pub const fn get_width(&self) -> i32 {
        self.right - self.left + 1
    }

    pub const fn get_height(&self) -> i32 {
        self.bottom - self.top + 1
    }
}

/// Screen-space origin of the parent `GenericLayout` owning an `Anchor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct LayoutOrigin {
    pub left: i32,
    pub top: i32,
}

impl LayoutOrigin {
    pub const fn new(left: i32, top: i32) -> Self {
        Self { left, top }
    }

    pub const fn get_left(&self) -> i32 {
        self.left
    }

    pub const fn get_top(&self) -> i32 {
        self.top
    }
}

/// Window anchor used for magnetic snapping between skin layouts (`Anchor` in `anchor.cpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct Anchor {
    position: Position,
    curve: Bezier,
    range: i32,
    priority: i32,
    layout: LayoutOrigin,
}

impl Anchor {
    /// Construct a new `Anchor`.
    pub fn new(
        position: Position,
        range: i32,
        priority: i32,
        curve: Bezier,
        layout: LayoutOrigin,
    ) -> Self {
        Self {
            position,
            curve,
            range,
            priority,
            layout,
        }
    }

    /// Return `true` if `other` is currently hanged by `self`.
    ///
    /// Two conditions are required:
    /// - `self.priority > other.priority`
    /// - at least one anchor is a single point lying at zero distance on the other's curve.
    pub fn is_hanging(&self, other: &Anchor) -> bool {
        if self.priority <= other.priority {
            return false;
        }

        // Compute delta coordinates between anchors, since the Bezier class
        // uses coordinates relative to (0;0).
        let delta_x = self.x_pos_abs() - other.x_pos_abs();
        let delta_y = self.y_pos_abs() - other.y_pos_abs();

        // One of the anchors (at least) must be a point, else it has no meaning.
        (self.is_point() && other.curve.min_dist(delta_x, delta_y) == 0.0)
            || (other.is_point() && self.curve.min_dist(-delta_x, -delta_y) == 0.0)
    }

    /// Return `true` if `other`, moved by `(x_offset, y_offset)`, can be hanged by `self`
    /// (i.e., lies strictly within `self.range` of the curve).
    ///
    /// When `true` is returned, `x_offset` and `y_offset` are updated to the snapped offset
    /// corresponding to the nearest point on the curve.
    pub fn can_hang(&self, other: &Anchor, x_offset: &mut i32, y_offset: &mut i32) -> bool {
        let delta_x = self.x_pos_abs() - (other.x_pos_abs() + *x_offset);
        let delta_y = self.y_pos_abs() - (other.y_pos_abs() + *y_offset);
        let range = self.range as f32;

        // One of the anchors (at least) must be a point, else it has no meaning.
        if self.is_point() && other.curve.min_dist(delta_x, delta_y) < range {
            let p = other.curve.nearest_percent(delta_x, delta_y);
            let (xx, yy) = other.curve.point(p);

            *x_offset = self.x_pos_abs() - (other.x_pos_abs() + xx);
            *y_offset = self.y_pos_abs() - (other.y_pos_abs() + yy);
            true
        } else if other.is_point() && self.curve.min_dist(-delta_x, -delta_y) < range {
            let p = self.curve.nearest_percent(-delta_x, -delta_y);
            let (xx, yy) = self.curve.point(p);

            *x_offset = (self.x_pos_abs() + xx) - other.x_pos_abs();
            *y_offset = (self.y_pos_abs() + yy) - other.y_pos_abs();
            true
        } else {
            false
        }
    }

    /// Indicate whether this anchor is reduced to a single point.
    pub fn is_point(&self) -> bool {
        self.curve.nb_ctrl_points() == 1
    }

    /// Get the anchor position relative to its parent layout.
    pub fn position(&self) -> &Position {
        &self.position
    }

    /// Get the Bezier curve of the anchor.
    pub fn curve(&self) -> &Bezier {
        &self.curve
    }

    /// Get the range of action.
    pub const fn range(&self) -> i32 {
        self.range
    }

    /// Get the anchor priority.
    pub const fn priority(&self) -> i32 {
        self.priority
    }

    /// Get the parent layout origin.
    pub const fn layout(&self) -> LayoutOrigin {
        self.layout
    }

    /// Update the parent layout origin (e.g., when the owning window moves).
    pub fn set_layout(&mut self, layout: LayoutOrigin) {
        self.layout = layout;
    }

    /// Absolute X coordinate on screen.
    pub const fn x_pos_abs(&self) -> i32 {
        self.position.get_left() + self.layout.get_left()
    }

    /// Absolute Y coordinate on screen.
    pub const fn y_pos_abs(&self) -> i32 {
        self.position.get_top() + self.layout.get_top()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_hanging_priority_and_exact_contact() {
        let point_curve = Bezier::point_curve(0.0, 0.0);
        let line_curve = Bezier::line(0.0, 0.0, 100.0, 0.0);

        let master_point = Anchor::new(
            Position::from_origin(50, 20),
            10,
            2,
            point_curve.clone(),
            LayoutOrigin::new(100, 100),
        );
        let slave_line = Anchor::new(
            Position::from_origin(0, 20),
            10,
            1,
            line_curve.clone(),
            LayoutOrigin::new(100, 100),
        );

        // Master has higher priority and its point (150, 120) lies on slave's line [(100,120)..(200,120)].
        assert!(master_point.is_hanging(&slave_line));
        // Equal or lower priority cannot hang higher/equal priority.
        assert!(!slave_line.is_hanging(&master_point));

        // Reversed roles: higher-priority curve hangs lower-priority point.
        let master_line = Anchor::new(
            Position::from_origin(0, 20),
            10,
            5,
            line_curve,
            LayoutOrigin::new(100, 100),
        );
        let slave_point = Anchor::new(
            Position::from_origin(50, 20),
            10,
            2,
            point_curve,
            LayoutOrigin::new(100, 100),
        );
        assert!(master_line.is_hanging(&slave_point));

        // Off the curve by 1 pixel -> not hanging.
        let mut shifted_point = slave_point;
        shifted_point.set_layout(LayoutOrigin::new(100, 101));
        assert!(!master_line.is_hanging(&shifted_point));
    }

    #[test]
    fn test_can_hang_point_onto_line_curve() {
        let anchor_point = Anchor::new(
            Position::from_origin(50, 10),
            10,
            1,
            Bezier::point_curve(0.0, 0.0),
            LayoutOrigin::new(100, 100),
        );
        // Line runs horizontally from x=0..=100 at y=0 in curve coords; abs origin = (100, 110).
        let anchor_line = Anchor::new(
            Position::from_origin(0, 10),
            10,
            1,
            Bezier::line(0.0, 0.0, 100.0, 0.0),
            LayoutOrigin::new(100, 100),
        );

        // With y_offset = -5, moved line is at y = 105 (distance 5 < range 10 from point y = 110).
        let mut x_off = 3;
        let mut y_off = -5;
        assert!(anchor_point.can_hang(&anchor_line, &mut x_off, &mut y_off));
        // Snapped to nearest point on line (xx=47, yy=0):
        // x_offset = 150 - (100 + 47) = 3, y_offset = 110 - (110 + 0) = 0.
        assert_eq!(x_off, 3);
        assert_eq!(y_off, 0);

        // At distance == range (10.0), strict `< m_range` must return false and preserve offsets.
        let mut x_out = 2;
        let mut y_out = -10;
        assert!(!anchor_point.can_hang(&anchor_line, &mut x_out, &mut y_out));
        assert_eq!((x_out, y_out), (2, -10));
    }

    #[test]
    fn test_can_hang_curve_onto_point() {
        let anchor_line = Anchor::new(
            Position::from_origin(0, 0),
            12,
            1,
            Bezier::line(0.0, 0.0, 0.0, 80.0),
            LayoutOrigin::new(200, 50),
        );
        let anchor_point = Anchor::new(
            Position::from_origin(10, 40),
            5,
            2,
            Bezier::point_curve(0.0, 0.0),
            LayoutOrigin::new(200, 50),
        );

        // Moved point is at (210 - 4, 90 + 0) = (206, 90), distance 6 < 12 from vertical line at x=200.
        let mut x_off = -4;
        let mut y_off = 0;
        assert!(anchor_line.can_hang(&anchor_point, &mut x_off, &mut y_off));
        // Snapped point on vertical line is (0, 40) -> abs (200, 90);
        // x_offset = 200 - 210 = -10, y_offset = 90 - 90 = 0.
        assert_eq!(x_off, -10);
        assert_eq!(y_off, 0);
    }

    #[test]
    fn test_two_non_point_curves_cannot_hang() {
        let line_a = Anchor::new(
            Position::from_origin(0, 0),
            20,
            10,
            Bezier::line(0.0, 0.0, 50.0, 0.0),
            LayoutOrigin::new(0, 0),
        );
        let line_b = Anchor::new(
            Position::from_origin(0, 0),
            20,
            1,
            Bezier::line(0.0, 0.0, 0.0, 50.0),
            LayoutOrigin::new(0, 0),
        );

        assert!(!line_a.is_point());
        assert!(!line_b.is_point());
        assert!(!line_a.is_hanging(&line_b));

        let mut x_off = 0;
        let mut y_off = 0;
        assert!(!line_a.can_hang(&line_b, &mut x_off, &mut y_off));
    }

    #[test]
    fn test_layout_offset_and_bezier_validation() {
        let err = Bezier::try_new(&[], &[], CoordsFlag::Both).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let err_mismatch = Bezier::try_new(&[0.0, 10.0], &[0.0], CoordsFlag::Both).unwrap_err();
        assert!(matches!(err_mismatch, VlcError::InvalidArg(_)));

        let mut anchor = Anchor::new(
            Position::new(12, 34, 20, 40),
            8,
            3,
            Bezier::point_curve(0.0, 0.0),
            LayoutOrigin::new(100, 200),
        );
        assert_eq!(anchor.x_pos_abs(), 112);
        assert_eq!(anchor.y_pos_abs(), 234);

        anchor.set_layout(LayoutOrigin::new(-2, 16));
        assert_eq!(anchor.x_pos_abs(), 10);
        assert_eq!(anchor.y_pos_abs(), 50);
        assert_eq!(anchor.curve().point(0.5), (0, 0));
    }
}
