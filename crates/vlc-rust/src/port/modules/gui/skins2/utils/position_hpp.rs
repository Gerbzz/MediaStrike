//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/position.hpp`
//! (and its inline/companion definitions from `modules/gui/skins2/utils/position.cpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/utils/position.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

/// Type identifier for [`VarBox`], matching `VarBox::m_type` (`"box"`).
pub const VAR_BOX_TYPE: &str = "box";

/// Interface for rectangular objects (`Box` in `position.hpp`).
pub trait Box {
    /// Get the width of the box.
    fn get_width(&self) -> i32;
    /// Get the height of the box.
    fn get_height(&self) -> i32;
}

/// Interface for rectangular objects with a position (`GenericRect` in `position.hpp`).
pub trait GenericRect: Box {
    /// Get the left coordinate of the rectangle.
    fn get_left(&self) -> i32;
    /// Get the top coordinate of the rectangle.
    fn get_top(&self) -> i32;
}

impl<T: Box + ?Sized> Box for &T {
    fn get_width(&self) -> i32 {
        (**self).get_width()
    }

    fn get_height(&self) -> i32 {
        (**self).get_height()
    }
}

impl<T: GenericRect + ?Sized> GenericRect for &T {
    fn get_left(&self) -> i32 {
        (**self).get_left()
    }

    fn get_top(&self) -> i32 {
        (**self).get_top()
    }
}

impl<T: Box + ?Sized> Box for Rc<T> {
    fn get_width(&self) -> i32 {
        (**self).get_width()
    }

    fn get_height(&self) -> i32 {
        (**self).get_height()
    }
}

impl<T: GenericRect + ?Sized> GenericRect for Rc<T> {
    fn get_left(&self) -> i32 {
        (**self).get_left()
    }

    fn get_top(&self) -> i32 {
        (**self).get_top()
    }
}

impl<T: Box + ?Sized> Box for Arc<T> {
    fn get_width(&self) -> i32 {
        (**self).get_width()
    }

    fn get_height(&self) -> i32 {
        (**self).get_height()
    }
}

impl<T: GenericRect + ?Sized> GenericRect for Arc<T> {
    fn get_left(&self) -> i32 {
        (**self).get_left()
    }

    fn get_top(&self) -> i32 {
        (**self).get_top()
    }
}

/// Characterization of a rectangle (`SkinsRect` in `position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SkinsRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl SkinsRect {
    /// Create a new [`SkinsRect`] with the given bounds.
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Get the left edge coordinate.
    pub const fn left(&self) -> i32 {
        self.left
    }

    /// Get the top edge coordinate.
    pub const fn top(&self) -> i32 {
        self.top
    }

    /// Get the right edge coordinate.
    pub const fn right(&self) -> i32 {
        self.right
    }

    /// Get the bottom edge coordinate.
    pub const fn bottom(&self) -> i32 {
        self.bottom
    }

    /// Get the right edge coordinate (`getRight` in C++).
    pub const fn get_right(&self) -> i32 {
        self.right
    }

    /// Get the bottom edge coordinate (`getBottom` in C++).
    pub const fn get_bottom(&self) -> i32 {
        self.bottom
    }
}

impl Box for SkinsRect {
    fn get_width(&self) -> i32 {
        self.right - self.left
    }

    fn get_height(&self) -> i32 {
        self.bottom - self.top
    }
}

impl GenericRect for SkinsRect {
    fn get_left(&self) -> i32 {
        self.left
    }

    fn get_top(&self) -> i32 {
        self.top
    }
}

/// Type for reference edge/corner (`Position::Ref_t` in `position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PositionRef {
    /// Coordinates are relative to the upper left corner (`kLeftTop`).
    LeftTop,
    /// Coordinates are relative to the upper right corner (`kRightTop`).
    RightTop,
    /// Coordinates are relative to the lower left corner (`kLeftBottom`).
    LeftBottom,
    /// Coordinates are relative to the lower right corner (`kRightBottom`).
    RightBottom,
}

/// Alias matching the upstream `Position::Ref_t` naming.
pub type RefT = PositionRef;

/// Relative position of a rectangle in a box (`Position` in `position.hpp`).
///
/// Note: Even if the object is tied to its direct container rectangle, the
/// coordinates returned by [`GenericRect::get_left`], [`GenericRect::get_top`],
/// [`Position::get_right`], and [`Position::get_bottom`] are relative to the
/// root container (i.e. the layout) when the container `rect` is in root coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct Position<R: GenericRect> {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    rect: R,
    ref_left_top: PositionRef,
    ref_right_bottom: PositionRef,
    x_keep_ratio: bool,
    y_keep_ratio: bool,
    x_ratio: f64,
    y_ratio: f64,
}

/// Reference-counted handle to a [`Position`] (`PositionPtr` / `CountedPtr<Position>` in `position.hpp`).
pub type PositionPtr<R> = Arc<Position<R>>;

impl<R: GenericRect> Position<R> {
    /// Create a new position relative to the given box.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        rect: R,
        ref_left_top: PositionRef,
        ref_right_bottom: PositionRef,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
    ) -> Self {
        let x_ratio = if x_keep_ratio {
            let free_space = rect.get_width() - (right - left);
            if free_space != 0 {
                (left as f64) / (free_space as f64)
            } else {
                0.5
            }
        } else {
            0.0
        };

        let y_ratio = if y_keep_ratio {
            let free_space = rect.get_height() - (bottom - top);
            if free_space != 0 {
                (top as f64) / (free_space as f64)
            } else {
                0.5
            }
        } else {
            0.0
        };

        Self {
            left,
            top,
            right,
            bottom,
            rect,
            ref_left_top,
            ref_right_bottom,
            x_keep_ratio,
            y_keep_ratio,
            x_ratio,
            y_ratio,
        }
    }

    /// Get the right coordinate relative to the left top corner of the box.
    pub fn get_right(&self) -> i32 {
        if self.x_keep_ratio {
            // The width of the control being constant, reuse get_left() to avoid rounding issues.
            self.get_left() + self.right - self.left
        } else {
            match self.ref_right_bottom {
                PositionRef::LeftTop | PositionRef::LeftBottom => self.rect.get_left() + self.right,
                PositionRef::RightTop | PositionRef::RightBottom => {
                    self.rect.get_left() + self.rect.get_width() + self.right - 1
                }
            }
        }
    }

    /// Get the bottom coordinate relative to the left top corner of the box.
    pub fn get_bottom(&self) -> i32 {
        if self.y_keep_ratio {
            // The height of the control being constant, reuse get_top() to avoid rounding issues.
            self.get_top() + self.bottom - self.top
        } else {
            match self.ref_right_bottom {
                PositionRef::LeftTop | PositionRef::RightTop => self.rect.get_top() + self.bottom,
                PositionRef::LeftBottom | PositionRef::RightBottom => {
                    self.rect.get_top() + self.rect.get_height() + self.bottom - 1
                }
            }
        }
    }

    /// Get the reference corner for the left-top edge.
    pub const fn get_ref_left_top(&self) -> PositionRef {
        self.ref_left_top
    }

    /// Get the reference corner for the right-bottom edge.
    pub const fn get_ref_right_bottom(&self) -> PositionRef {
        self.ref_right_bottom
    }

    /// Borrow the underlying container rectangle.
    pub const fn container(&self) -> &R {
        &self.rect
    }
}

impl<R: GenericRect> Box for Position<R> {
    fn get_width(&self) -> i32 {
        self.get_right() - self.get_left() + 1
    }

    fn get_height(&self) -> i32 {
        self.get_bottom() - self.get_top() + 1
    }
}

impl<R: GenericRect> GenericRect for Position<R> {
    fn get_left(&self) -> i32 {
        if self.x_keep_ratio {
            let free_space = self.rect.get_width() - (self.right - self.left);
            self.rect.get_left() + (self.x_ratio * (free_space as f64)) as i32
        } else {
            match self.ref_left_top {
                PositionRef::LeftTop | PositionRef::LeftBottom => self.rect.get_left() + self.left,
                PositionRef::RightTop | PositionRef::RightBottom => {
                    self.rect.get_left() + self.rect.get_width() + self.left - 1
                }
            }
        }
    }

    fn get_top(&self) -> i32 {
        if self.y_keep_ratio {
            let free_space = self.rect.get_height() - (self.bottom - self.top);
            self.rect.get_top() + (self.y_ratio * (free_space as f64)) as i32
        } else {
            match self.ref_left_top {
                PositionRef::LeftTop | PositionRef::RightTop => self.rect.get_top() + self.top,
                PositionRef::RightBottom | PositionRef::LeftBottom => {
                    self.rect.get_top() + self.rect.get_height() + self.top - 1
                }
            }
        }
    }
}

/// Callback type for observers of [`VarBox`].
pub type VarBoxObserverFn = Arc<dyn Fn(&VarBox) + Send + Sync>;

/// Variable implementing the [`Box`] interface and subject notifications (`VarBox` in `position.hpp`).
#[derive(Clone)]
pub struct VarBox {
    var_type: String,
    width: i32,
    height: i32,
    next_observer_id: u64,
    observers: Vec<(u64, VarBoxObserverFn)>,
}

impl fmt::Debug for VarBox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarBox")
            .field("var_type", &self.var_type)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("observer_count", &self.observers.len())
            .finish()
    }
}

impl Default for VarBox {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl VarBox {
    /// Create a new [`VarBox`] with the given dimensions (defaults to `0, 0` via [`Default`]).
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            var_type: VAR_BOX_TYPE.to_owned(),
            width,
            height,
            next_observer_id: 1,
            observers: Vec::new(),
        }
    }

    /// Get the variable type string (`"box"`).
    pub fn get_type(&self) -> &str {
        &self.var_type
    }

    /// Change the size of the box and notify registered observers.
    pub fn set_size(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
        self.notify();
    }

    /// Register an observer callback, returning an identifier for removal.
    pub fn add_observer(&mut self, observer: VarBoxObserverFn) -> u64 {
        let id = self.next_observer_id;
        self.next_observer_id = self.next_observer_id.wrapping_add(1);
        self.observers.push((id, observer));
        id
    }

    /// Remove a previously registered observer by its identifier.
    /// Returns `true` if an observer was removed.
    pub fn del_observer(&mut self, observer_id: u64) -> bool {
        if let Some(pos) = self.observers.iter().position(|(id, _)| *id == observer_id) {
            self.observers.remove(pos);
            true
        } else {
            false
        }
    }

    /// Notify all registered observers of the current box state.
    pub fn notify(&self) {
        for (_, cb) in &self.observers {
            cb(self);
        }
    }
}

impl Box for VarBox {
    fn get_width(&self) -> i32 {
        self.width
    }

    fn get_height(&self) -> i32 {
        self.height
    }
}

/// Inclusive integer rectangle with set-like geometry operations (`rect` in `position.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    /// Construct a new [`Rect`].
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Check whether `rect2` is fully included in `rect1`.
    pub const fn is_included(rect2: &Rect, rect1: &Rect) -> bool {
        let x1 = rect1.x;
        let y1 = rect1.y;
        let w1 = rect1.width;
        let h1 = rect1.height;

        let x2 = rect2.x;
        let y2 = rect2.y;
        let w2 = rect2.width;
        let h2 = rect2.height;

        x2 >= x1 && x2 + w2 <= x1 + w1 && y2 >= y1 && y2 + h2 <= y1 + h1
    }

    /// Check whether `rect2` and `rect1` are completely disjoint.
    pub const fn are_disjunct(rect2: &Rect, rect1: &Rect) -> bool {
        let x1 = rect1.x;
        let y1 = rect1.y;
        let w1 = rect1.width;
        let h1 = rect1.height;

        let x2 = rect2.x;
        let y2 = rect2.y;
        let w2 = rect2.width;
        let h2 = rect2.height;

        y2 + h2 - 1 < y1
            || y2 > y1 + h1 - 1
            || x2 > x1 + w1 - 1
            || x2 + w2 - 1 < x1
    }

    /// Compute the intersection of `rect1` and `rect2`, writing into `out` if non-empty.
    pub fn intersect_into(rect1: &Rect, rect2: &Rect, out: &mut Rect) -> bool {
        if Self::are_disjunct(rect1, rect2) {
            return false;
        }

        let left = Self::max(rect1.x, rect2.x);
        let right = Self::min(rect1.x + rect1.width - 1, rect2.x + rect2.width - 1);
        let top = Self::max(rect1.y, rect2.y);
        let bottom = Self::min(rect1.y + rect1.height - 1, rect2.y + rect2.height - 1);

        out.x = left;
        out.y = top;
        out.width = right - left + 1;
        out.height = bottom - top + 1;

        out.width > 0 && out.height > 0
    }

    /// Compute the intersection of `rect1` and `rect2`.
    pub fn intersect(rect1: &Rect, rect2: &Rect) -> Option<Rect> {
        let mut out = Rect::default();
        if Self::intersect_into(rect1, rect2, &mut out) {
            Some(out)
        } else {
            None
        }
    }

    /// Compute the bounding join of `rect1` and `rect2`, writing into `out`.
    pub fn join_into(rect1: &Rect, rect2: &Rect, out: &mut Rect) -> bool {
        let left = Self::min(rect1.x, rect2.x);
        let right = Self::max(rect1.x + rect1.width - 1, rect2.x + rect2.width - 1);
        let top = Self::min(rect1.y, rect2.y);
        let bottom = Self::max(rect1.y + rect1.height - 1, rect2.y + rect2.height - 1);

        out.x = left;
        out.y = top;
        out.width = right - left + 1;
        out.height = bottom - top + 1;

        out.width > 0 && out.height > 0
    }

    /// Compute the bounding join of `rect1` and `rect2`.
    pub fn join(rect1: &Rect, rect2: &Rect) -> Option<Rect> {
        let mut out = Rect::default();
        if Self::join_into(rect1, rect2, &mut out) {
            Some(out)
        } else {
            None
        }
    }

    /// Return the smaller of two integers (`rect::min` in `position.hpp`).
    pub const fn min(x: i32, y: i32) -> i32 {
        if x < y { x } else { y }
    }

    /// Return the larger of two integers (`rect::max` in `position.hpp`).
    pub const fn max(x: i32, y: i32) -> i32 {
        if x < y { y } else { x }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn skins_rect_bounds_and_size() {
        let r = SkinsRect::new(10, 20, 110, 70);
        assert_eq!(r.get_left(), 10);
        assert_eq!(r.get_top(), 20);
        assert_eq!(r.get_right(), 110);
        assert_eq!(r.get_bottom(), 70);
        assert_eq!(r.get_width(), 100);
        assert_eq!(r.get_height(), 50);
    }

    #[test]
    fn position_anchored_corners_and_resizing() {
        let initial = SkinsRect::new(0, 0, 200, 100);
        let pos = Position::new(
            10,
            5,
            -10,
            -5,
            &initial,
            PositionRef::LeftTop,
            PositionRef::RightBottom,
            false,
            false,
        );
        assert_eq!(pos.get_left(), 10);
        assert_eq!(pos.get_top(), 5);
        // right = 0 + 200 + (-10) - 1 = 189
        assert_eq!(pos.get_right(), 189);
        // bottom = 0 + 100 + (-5) - 1 = 94
        assert_eq!(pos.get_bottom(), 94);
        assert_eq!(pos.get_width(), 180);
        assert_eq!(pos.get_height(), 90);
        assert_eq!(pos.get_ref_left_top(), PositionRef::LeftTop);
        assert_eq!(pos.get_ref_right_bottom(), PositionRef::RightBottom);
    }

    #[test]
    fn position_keep_ratio_centers_when_free_space_zero_or_scales() {
        // Box width 100, control width (right - left) = 20 -> freeSpace = 80, left = 40 -> ratio = 0.5
        let box1 = SkinsRect::new(0, 0, 100, 50);
        let pos_scaled = Position::new(
            40,
            10,
            60,
            20,
            box1,
            PositionRef::LeftTop,
            PositionRef::LeftTop,
            true,
            true,
        );
        assert_eq!(pos_scaled.get_left(), 40);
        assert_eq!(pos_scaled.get_right(), 60);
        assert_eq!(pos_scaled.get_width(), 21);

        // Zero free space falls back to 0.5 ratio
        let box_exact = SkinsRect::new(5, 10, 25, 30);
        let pos_exact = Position::new(
            0,
            0,
            20,
            20,
            &box_exact,
            PositionRef::LeftTop,
            PositionRef::LeftTop,
            true,
            true,
        );
        assert_eq!(pos_exact.get_left(), 5);
        assert_eq!(pos_exact.get_top(), 10);
    }

    #[test]
    fn var_box_notifies_observers_on_set_size() {
        let mut vb = VarBox::new(640, 480);
        assert_eq!(vb.get_type(), "box");
        assert_eq!(vb.get_width(), 640);
        assert_eq!(vb.get_height(), 480);

        let hits = Arc::new(AtomicUsize::new(0));
        let hits_clone = Arc::clone(&hits);
        let obs_id = vb.add_observer(Arc::new(move |b| {
            assert_eq!(b.get_width(), 1280);
            assert_eq!(b.get_height(), 720);
            hits_clone.fetch_add(1, Ordering::SeqCst);
        }));

        vb.set_size(1280, 720);
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        assert!(vb.del_observer(obs_id));
        vb.set_size(800, 600);
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn rect_inclusion_disjoint_intersect_and_join() {
        let a = Rect::new(0, 0, 100, 100);
        let b = Rect::new(20, 30, 40, 50);
        let c = Rect::new(100, 0, 20, 20);
        let d = Rect::new(50, 50, 100, 100);

        assert!(Rect::is_included(&b, &a));
        assert!(!Rect::is_included(&a, &b));
        assert!(Rect::are_disjunct(&c, &a));
        assert!(!Rect::are_disjunct(&d, &a));
        assert_eq!(Rect::intersect(&a, &c), None);
        assert_eq!(Rect::intersect(&a, &d), Some(Rect::new(50, 50, 50, 50)));
        assert_eq!(Rect::join(&a, &d), Some(Rect::new(0, 0, 150, 150)));
    }
}
