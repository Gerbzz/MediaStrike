//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/anchor.hpp`.
//!
//! Original C++ copyright (C) 2003 the VideoLAN team.
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>.
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option) any
//! later version (GPL-2.0-or-later / LGPL-2.1-or-later).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};

use crate::prelude::*;

/// Maximum number of sampling steps used to discretize a [`Bezier`] curve.
pub const MAX_BEZIER_POINT: usize = 1023;

/// Axis filter determining when two sampled points on a [`Bezier`] curve are
/// considered distinct (mirrors `Bezier::Flag_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BezierFlag {
    /// Either `x` or `y` must differ from the previous sampled point.
    #[default]
    CoordsBoth,
    /// Only `x` is checked for distinctness.
    CoordsX,
    /// Only `y` is checked for distinctness.
    CoordsY,
}

/// Discretized Bezier curve used to describe the active geometry of an [`Anchor`].
#[derive(Debug, Clone, PartialEq)]
pub struct Bezier {
    nb_ctrl_pt: usize,
    ptx: Vec<f32>,
    pty: Vec<f32>,
    ft: Vec<f64>,
    left_vect: Vec<i32>,
    top_vect: Vec<i32>,
    perc_vect: Vec<f32>,
}

impl Bezier {
    /// Construct a Bezier curve from control-point abscissas and ordinates.
    pub fn new(abscissas: &[f32], ordinates: &[f32], flag: BezierFlag) -> VlcResult<Self> {
        if abscissas.is_empty() {
            return Err(VlcError::InvalidArg(
                "bezier curve requires at least one control point".to_string(),
            ));
        }
        if abscissas.len() != ordinates.len() {
            return Err(VlcError::InvalidArg(format!(
                "bezier control point length mismatch: {} vs {}",
                abscissas.len(),
                ordinates.len()
            )));
        }

        let nb_ctrl_pt = abscissas.len();
        let mut ft = Vec::with_capacity(nb_ctrl_pt);
        ft.push(1.0_f64);
        for i in 1..nb_ctrl_pt {
            ft.push((i as f64) * ft[i - 1]);
        }

        let mut left_vect = Vec::new();
        let mut top_vect = Vec::new();
        let mut perc_vect = Vec::new();

        let (mut old_x, mut old_y) = Self::compute_point_raw(abscissas, ordinates, &ft, 0.0);
        left_vect.push(old_x);
        top_vect.push(old_y);
        perc_vect.push(0.0_f32);

        for j in 1..=MAX_BEZIER_POINT {
            let percentage = (j as f32) / (MAX_BEZIER_POINT as f32);
            let (cx, cy) = Self::compute_point_raw(abscissas, ordinates, &ft, percentage);
            let distinct = match flag {
                BezierFlag::CoordsBoth => cx != old_x || cy != old_y,
                BezierFlag::CoordsX => cx != old_x,
                BezierFlag::CoordsY => cy != old_y,
            };
            if distinct {
                perc_vect.push(percentage);
                left_vect.push(cx);
                top_vect.push(cy);
                old_x = cx;
                old_y = cy;
            }
        }

        // Duplicate single-point curves so nearest-point and percentage lookups
        // behave identically to multi-point curves (mirrors upstream bezier.cpp).
        if left_vect.len() == 1 {
            left_vect.push(left_vect[0]);
            top_vect.push(top_vect[0]);
            perc_vect.push(1.0_f32);
        }

        if let Some(last) = perc_vect.last_mut() {
            *last = 1.0_f32;
        }

        Ok(Self {
            nb_ctrl_pt,
            ptx: abscissas.to_vec(),
            pty: ordinates.to_vec(),
            ft,
            left_vect,
            top_vect,
            perc_vect,
        })
    }

    /// Convenience constructor for a single-point Bezier anchor.
    pub fn from_point(x: f32, y: f32) -> Self {
        Self {
            nb_ctrl_pt: 1,
            ptx: vec![x],
            pty: vec![y],
            ft: vec![1.0],
            left_vect: vec![x.round() as i32, x.round() as i32],
            top_vect: vec![y.round() as i32, y.round() as i32],
            perc_vect: vec![0.0, 1.0],
        }
    }

    /// Number of control points defining the curve.
    pub fn get_nb_ctrl_points(&self) -> usize {
        self.nb_ctrl_pt
    }

    /// Return the percentage `[0.0, 1.0]` of the sampled curve point nearest `(x, y)`.
    pub fn get_nearest_percent(&self, x: i32, y: i32) -> f32 {
        let nearest = self.find_nearest_point(x, y);
        self.perc_vect[nearest]
    }

    /// Return the Euclidean distance from `(x, y)` to the curve, scaled by `(x_scale, y_scale)`.
    pub fn get_min_dist(&self, x: i32, y: i32, x_scale: f32, y_scale: f32) -> f32 {
        let nearest = self.find_nearest_point(x, y);
        let x_dist = (x_scale as f64) * ((self.left_vect[nearest] - x) as f64);
        let y_dist = (y_scale as f64) * ((self.top_vect[nearest] - y) as f64);
        (x_dist * x_dist + y_dist * y_dist).sqrt() as f32
    }

    /// Return the `(x, y)` coordinates of the sampled point closest to parameter `t`.
    pub fn get_point(&self, t: f32) -> (i32, i32) {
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

    /// Maximum abscissa extent (`max(x) + 1`, or `0` if all points have negative `x`).
    pub fn get_width(&self) -> i32 {
        let mut width = 0;
        for &x in &self.left_vect {
            if x >= width {
                width = x + 1;
            }
        }
        width
    }

    /// Maximum ordinate extent (`max(y) + 1`, or `0` if all points have negative `y`).
    pub fn get_height(&self) -> i32 {
        let mut height = 0;
        for &y in &self.top_vect {
            if y >= height {
                height = y + 1;
            }
        }
        height
    }

    fn find_nearest_point(&self, x: i32, y: i32) -> usize {
        let mut ref_point = 0usize;
        let dx0 = (self.left_vect[0] - x) as i64;
        let dy0 = (self.top_vect[0] - y) as i64;
        let mut min_dist = dx0 * dx0 + dy0 * dy0;

        for i in 1..self.left_vect.len() {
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

    fn compute_coeff(i: usize, n: usize, t: f32, ft: &[f64]) -> f64 {
        let t64 = t as f64;
        let one_minus_t = 1.0_f64 - t64;
        let pow_t = t64.powi(i as i32);
        let pow_1_t = one_minus_t.powi((n - i) as i32);
        pow_t * pow_1_t * (ft[n] / ft[i] / ft[n - i])
    }

    fn compute_point_raw(ptx: &[f32], pty: &[f32], ft: &[f64], t: f32) -> (i32, i32) {
        let n = ptx.len() - 1;
        let mut x_pos = 0.0_f64;
        let mut y_pos = 0.0_f64;
        for i in 0..ptx.len() {
            let coeff = Self::compute_coeff(i, n, t, ft);
            x_pos += (ptx[i] as f64) * coeff;
            y_pos += (pty[i] as f64) * coeff;
        }
        (x_pos.round() as i32, y_pos.round() as i32)
    }
}

/// Reference corner for relative layout positioning (mirrors `Position::Ref_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PositionRef {
    #[default]
    LeftTop,
    RightTop,
    LeftBottom,
    RightBottom,
}

/// Rectangular position within a layout (mirrors `Position`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Position {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    ref_left_top: PositionRef,
    ref_right_bottom: PositionRef,
    x_keep_ratio: bool,
    y_keep_ratio: bool,
}

impl Position {
    /// Create a position from bounding coordinates relative to the top-left corner.
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
            ref_left_top: PositionRef::LeftTop,
            ref_right_bottom: PositionRef::LeftTop,
            x_keep_ratio: false,
            y_keep_ratio: false,
        }
    }

    /// Create a zero-size position at `(left, top)`.
    pub const fn at(left: i32, top: i32) -> Self {
        Self::new(left, top, left, top)
    }

    /// Create a position with explicit reference corners and ratio preservation flags.
    #[allow(clippy::too_many_arguments)]
    pub const fn with_refs(
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        ref_left_top: PositionRef,
        ref_right_bottom: PositionRef,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
    ) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
            ref_left_top,
            ref_right_bottom,
            x_keep_ratio,
            y_keep_ratio,
        }
    }

    /// Left coordinate relative to the root layout.
    pub const fn get_left(&self) -> i32 {
        self.left
    }

    /// Top coordinate relative to the root layout.
    pub const fn get_top(&self) -> i32 {
        self.top
    }

    /// Right coordinate relative to the root layout.
    pub const fn get_right(&self) -> i32 {
        self.right
    }

    /// Bottom coordinate relative to the root layout.
    pub const fn get_bottom(&self) -> i32 {
        self.bottom
    }

    /// Width of the rectangle.
    pub const fn get_width(&self) -> i32 {
        self.right - self.left
    }

    /// Height of the rectangle.
    pub const fn get_height(&self) -> i32 {
        self.bottom - self.top
    }

    /// Reference corner for the top-left edge.
    pub const fn get_ref_left_top(&self) -> PositionRef {
        self.ref_left_top
    }

    /// Reference corner for the bottom-right edge.
    pub const fn get_ref_right_bottom(&self) -> PositionRef {
        self.ref_right_bottom
    }

    /// Whether horizontal ratio is preserved when the parent box resizes.
    pub const fn x_keep_ratio(&self) -> bool {
        self.x_keep_ratio
    }

    /// Whether vertical ratio is preserved when the parent box resizes.
    pub const fn y_keep_ratio(&self) -> bool {
        self.y_keep_ratio
    }
}

/// Parent skin layout owning anchors and providing screen-space origin coordinates
/// (mirrors `GenericLayout` surface required by `Anchor`).
#[derive(Debug)]
pub struct GenericLayout {
    left: AtomicI32,
    top: AtomicI32,
    width: AtomicI32,
    height: AtomicI32,
    min_width: i32,
    max_width: i32,
    min_height: i32,
    max_height: i32,
    visible: AtomicBool,
}

impl GenericLayout {
    /// Construct a new layout with size bounds and screen-space origin `(0, 0)`.
    pub fn new(
        width: i32,
        height: i32,
        min_width: i32,
        max_width: i32,
        min_height: i32,
        max_height: i32,
    ) -> Self {
        Self {
            left: AtomicI32::new(0),
            top: AtomicI32::new(0),
            width: AtomicI32::new(width),
            height: AtomicI32::new(height),
            min_width,
            max_width,
            min_height,
            max_height,
            visible: AtomicBool::new(false),
        }
    }

    /// Convenience constructor for a layout positioned at `(left, top)` with `(width, height)`.
    pub fn at(left: i32, top: i32, width: i32, height: i32) -> Self {
        let layout = Self::new(width, height, 0, i32::MAX, 0, i32::MAX);
        layout.set_position(left, top);
        layout
    }

    /// Get the layout's left coordinate relative to the screen.
    pub fn get_left(&self) -> i32 {
        self.left.load(Ordering::Relaxed)
    }

    /// Get the layout's top coordinate relative to the screen.
    pub fn get_top(&self) -> i32 {
        self.top.load(Ordering::Relaxed)
    }

    /// Move the layout's screen-space origin (updates all attached anchors dynamically).
    pub fn set_position(&self, left: i32, top: i32) {
        self.left.store(left, Ordering::Relaxed);
        self.top.store(top, Ordering::Relaxed);
    }

    /// Current layout width.
    pub fn get_width(&self) -> i32 {
        self.width.load(Ordering::Relaxed)
    }

    /// Current layout height.
    pub fn get_height(&self) -> i32 {
        self.height.load(Ordering::Relaxed)
    }

    /// Minimum allowed width.
    pub const fn get_min_width(&self) -> i32 {
        self.min_width
    }

    /// Maximum allowed width.
    pub const fn get_max_width(&self) -> i32 {
        self.max_width
    }

    /// Minimum allowed height.
    pub const fn get_min_height(&self) -> i32 {
        self.min_height
    }

    /// Maximum allowed height.
    pub const fn get_max_height(&self) -> i32 {
        self.max_height
    }

    /// Resize the layout, clamping to its configured `[min, max]` bounds.
    pub fn resize(&self, width: i32, height: i32) {
        let clamped_w = width.clamp(self.min_width, self.max_width.max(self.min_width));
        let clamped_h = height.clamp(self.min_height, self.max_height.max(self.min_height));
        self.width.store(clamped_w, Ordering::Relaxed);
        self.height.store(clamped_h, Ordering::Relaxed);
    }

    /// Whether the layout is currently visible.
    pub fn is_visible(&self) -> bool {
        self.visible.load(Ordering::Relaxed)
    }

    /// Mark the layout visible.
    pub fn on_show(&self) {
        self.visible.store(true, Ordering::Relaxed);
    }

    /// Mark the layout hidden.
    pub fn on_hide(&self) {
        self.visible.store(false, Ordering::Relaxed);
    }
}

/// Window anchor used for magnetic docking / snapping between skin windows
/// (ports `Anchor` from `modules/gui/skins2/src/anchor.hpp`).
#[derive(Debug, Clone)]
pub struct Anchor {
    /// Position in the layout (`m_position`).
    position: Position,
    /// Curve of the anchor (`m_rCurve`).
    curve: Bezier,
    /// Range of action in pixels (`m_range`).
    range: i32,
    /// Priority (`m_priority`).
    priority: i32,
    /// Parent layout (`m_rLayout`).
    layout: Arc<GenericLayout>,
}

impl Anchor {
    /// Create a new anchor bound to `layout` with the given position, snap
    /// `range`, `priority`, and Bezier `curve`.
    pub fn new(
        position: Position,
        range: i32,
        priority: i32,
        curve: Bezier,
        layout: impl Into<Arc<GenericLayout>>,
    ) -> Self {
        Self {
            position,
            curve,
            range,
            priority,
            layout: layout.into(),
        }
    }

    /// Return `true` if `other` is currently hanged by `self`.
    ///
    /// Two conditions are required:
    /// - `other` must be in position of anchoring (`min_dist == 0` with one
    ///   anchor reduced to a single point), and
    /// - `other`'s priority must be strictly lower than `self`'s priority.
    pub fn is_hanging(&self, other: &Anchor) -> bool {
        if self.priority <= other.priority {
            return false;
        }

        let delta_x = self.get_x_pos_abs() - other.get_x_pos_abs();
        let delta_y = self.get_y_pos_abs() - other.get_y_pos_abs();

        // At least one of the anchors must be a point, otherwise anchoring has no meaning.
        (self.is_point() && other.curve.get_min_dist(delta_x, delta_y, 1.0, 1.0) == 0.0)
            || (other.is_point() && self.curve.get_min_dist(-delta_x, -delta_y, 1.0, 1.0) == 0.0)
    }

    /// Return `true` if `other`, moved by `(*x_offset, *y_offset)`, is hangable
    /// by `self` (i.e. within `self.range` of action), else return `false`.
    ///
    /// When returning `true`, `x_offset` and `y_offset` are updated to the
    /// snapped offset that minimizes displacement from the candidate offset.
    pub fn can_hang(&self, other: &Anchor, x_offset: &mut i32, y_offset: &mut i32) -> bool {
        let delta_x = self.get_x_pos_abs() - (other.get_x_pos_abs() + *x_offset);
        let delta_y = self.get_y_pos_abs() - (other.get_y_pos_abs() + *y_offset);
        let range_f = self.range as f32;

        // At least one of the anchors must be a point, otherwise anchoring has no meaning.
        if self.is_point() && other.curve.get_min_dist(delta_x, delta_y, 1.0, 1.0) < range_f {
            let p = other.curve.get_nearest_percent(delta_x, delta_y);
            let (xx, yy) = other.curve.get_point(p);
            *x_offset = self.get_x_pos_abs() - (other.get_x_pos_abs() + xx);
            *y_offset = self.get_y_pos_abs() - (other.get_y_pos_abs() + yy);
            true
        } else if other.is_point() && self.curve.get_min_dist(-delta_x, -delta_y, 1.0, 1.0) < range_f
        {
            let p = self.curve.get_nearest_percent(-delta_x, -delta_y);
            let (xx, yy) = self.curve.get_point(p);
            *x_offset = (self.get_x_pos_abs() + xx) - other.get_x_pos_abs();
            *y_offset = (self.get_y_pos_abs() + yy) - other.get_y_pos_abs();
            true
        } else {
            false
        }
    }

    /// Indicate whether this anchor is reduced to a single control point.
    pub fn is_point(&self) -> bool {
        self.curve.get_nb_ctrl_points() == 1
    }

    /// Get the anchor's relative position within its parent layout.
    pub const fn get_position(&self) -> &Position {
        &self.position
    }

    /// Get the anchor's absolute X coordinate (`position.left + layout.left`).
    pub fn get_x_pos_abs(&self) -> i32 {
        self.position.get_left() + self.layout.get_left()
    }

    /// Get the anchor's absolute Y coordinate (`position.top + layout.top`).
    pub fn get_y_pos_abs(&self) -> i32 {
        self.position.get_top() + self.layout.get_top()
    }

    /// Get the anchor's snap range in pixels.
    pub const fn get_range(&self) -> i32 {
        self.range
    }

    /// Get the anchor's priority.
    pub const fn get_priority(&self) -> i32 {
        self.priority
    }

    /// Get the anchor's Bezier curve.
    pub const fn get_curve(&self) -> &Bezier {
        &self.curve
    }

    /// Get the parent layout.
    pub const fn get_layout(&self) -> &Arc<GenericLayout> {
        &self.layout
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abs_position_tracks_layout_origin() {
        let layout = Arc::new(GenericLayout::at(100, 200, 400, 300));
        let anchor = Anchor::new(
            Position::at(15, 25),
            10,
            5,
            Bezier::from_point(0.0, 0.0),
            Arc::clone(&layout),
        );

        assert!(anchor.is_point());
        assert_eq!(anchor.get_x_pos_abs(), 115);
        assert_eq!(anchor.get_y_pos_abs(), 225);

        layout.set_position(300, 50);
        assert_eq!(anchor.get_x_pos_abs(), 315);
        assert_eq!(anchor.get_y_pos_abs(), 75);
    }

    #[test]
    fn is_hanging_requires_higher_priority_and_zero_distance() {
        let layout_a = Arc::new(GenericLayout::at(100, 100, 200, 200));
        let layout_b = Arc::new(GenericLayout::at(120, 100, 200, 200));

        // Horizontal segment curve from (0, 0) to (50, 0)
        let line_curve = Bezier::new(&[0.0, 50.0], &[0.0, 0.0], BezierFlag::CoordsBoth).unwrap();
        let point_curve = Bezier::from_point(0.0, 0.0);

        let master = Anchor::new(Position::at(0, 0), 10, 10, line_curve.clone(), layout_a);
        let slave = Anchor::new(Position::at(0, 0), 10, 5, point_curve.clone(), Arc::clone(&layout_b));

        assert!(!master.is_point());
        assert!(slave.is_point());
        assert!(master.is_hanging(&slave));
        assert!(!slave.is_hanging(&master));

        // Equal priority must not hang.
        let peer = Anchor::new(Position::at(0, 0), 10, 10, point_curve, layout_b);
        assert!(!master.is_hanging(&peer));
    }

    #[test]
    fn can_hang_snaps_offset_onto_curve_within_range() {
        let layout_a = Arc::new(GenericLayout::at(100, 100, 200, 200));
        let layout_b = Arc::new(GenericLayout::at(120, 106, 200, 200));

        let line_curve = Bezier::new(&[0.0, 50.0], &[0.0, 0.0], BezierFlag::CoordsBoth).unwrap();
        let master = Anchor::new(Position::at(0, 0), 10, 10, line_curve, layout_a);
        let slave = Anchor::new(
            Position::at(0, 0),
            10,
            1,
            Bezier::from_point(0.0, 0.0),
            Arc::clone(&layout_b),
        );

        let mut x_off = 0;
        let mut y_off = 0;
        assert!(master.can_hang(&slave, &mut x_off, &mut y_off));
        assert_eq!((x_off, y_off), (0, -6));

        // Outside snap range (distance 12 >= range 10) must return false and leave offsets untouched.
        layout_b.set_position(120, 112);
        let mut x_far = 0;
        let mut y_far = 0;
        assert!(!master.can_hang(&slave, &mut x_far, &mut y_far));
        assert_eq!((x_far, y_far), (0, 0));
    }

    #[test]
    fn can_hang_with_point_master_and_curve_slave() {
        let layout_a = Arc::new(GenericLayout::at(100, 100, 200, 200));
        let layout_b = Arc::new(GenericLayout::at(80, 105, 200, 200));

        let master = Anchor::new(
            Position::at(0, 0),
            10,
            10,
            Bezier::from_point(0.0, 0.0),
            layout_a,
        );
        let slave_curve = Bezier::new(&[0.0, 50.0], &[0.0, 0.0], BezierFlag::CoordsBoth).unwrap();
        let slave = Anchor::new(Position::at(0, 0), 10, 1, slave_curve, layout_b);

        let mut x_off = 0;
        let mut y_off = 0;
        assert!(master.can_hang(&slave, &mut x_off, &mut y_off));
        assert_eq!((x_off, y_off), (0, -5));
    }

    #[test]
    fn neither_anchor_being_a_point_cannot_hang() {
        let layout_a = Arc::new(GenericLayout::at(0, 0, 100, 100));
        let layout_b = Arc::new(GenericLayout::at(0, 0, 100, 100));
        let line = Bezier::new(&[0.0, 20.0], &[0.0, 0.0], BezierFlag::CoordsBoth).unwrap();

        let a = Anchor::new(Position::at(0, 0), 10, 10, line.clone(), layout_a);
        let b = Anchor::new(Position::at(0, 0), 10, 1, line, layout_b);

        assert!(!a.is_hanging(&b));
        let mut x_off = 0;
        let mut y_off = 0;
        assert!(!a.can_hang(&b, &mut x_off, &mut y_off));
    }
}
