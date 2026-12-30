//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/utils/position.cpp`
//! (with companion interface definitions from `modules/gui/skins2/utils/position.hpp`).
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - Licensed under the GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later version
//!   (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

/// Type identifier for [`VarBox`] (`VarBox::m_type` in upstream C++).
pub const VAR_BOX_TYPE: &str = "box";

/// Interface for rectangular objects (`Box` in upstream `position.hpp`).
pub trait Box {
    /// Get the width of the box.
    fn get_width(&self) -> i32;
    /// Get the height of the box.
    fn get_height(&self) -> i32;
}

/// Interface for rectangular objects with a position (`GenericRect` in upstream `position.hpp`).
pub trait GenericRect: Box {
    /// Get the left coordinate of the rectangle.
    fn get_left(&self) -> i32;
    /// Get the top coordinate of the rectangle.
    fn get_top(&self) -> i32;
}

impl<T: Box + ?Sized> Box for &T {
    fn get_width(&self) -> i32 {
        (*self).get_width()
    }

    fn get_height(&self) -> i32 {
        (*self).get_height()
    }
}

impl<T: GenericRect + ?Sized> GenericRect for &T {
    fn get_left(&self) -> i32 {
        (*self).get_left()
    }

    fn get_top(&self) -> i32 {
        (*self).get_top()
    }
}

impl<T: Box + ?Sized> Box for std::boxed::Box<T> {
    fn get_width(&self) -> i32 {
        (**self).get_width()
    }

    fn get_height(&self) -> i32 {
        (**self).get_height()
    }
}

impl<T: GenericRect + ?Sized> GenericRect for std::boxed::Box<T> {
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

/// Characterization of a rectangle (`SkinsRect` in upstream `position.cpp`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SkinsRect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl SkinsRect {
    /// Create a new `SkinsRect` from its bounds.
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Get the right coordinate.
    pub const fn get_right(&self) -> i32 {
        self.right
    }

    /// Get the bottom coordinate.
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

/// Type for reference edge/corner (`Position::Ref_t` in upstream `position.hpp`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Ref {
    /// Coordinates are relative to the upper left corner (`kLeftTop`).
    LeftTop,
    /// Coordinates are relative to the upper right corner (`kRightTop`).
    RightTop,
    /// Coordinates are relative to the lower left corner (`kLeftBottom`).
    LeftBottom,
    /// Coordinates are relative to the lower right corner (`kRightBottom`).
    RightBottom,
}

/// Relative position of a rectangle in a box (`Position` in upstream `position.cpp`).
///
/// Note: Even if the object is tied to its direct container rectangle, the
/// coordinates returned by `get_left()`, `get_top()`, `get_right()` and `get_bottom()`
/// are relative to the root container (i.e. the layout).
#[derive(Debug, Clone, PartialEq)]
pub struct Position<R: GenericRect = SkinsRect> {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    r_rect: R,
    ref_left_top: Ref,
    ref_right_bottom: Ref,
    x_keep_ratio: bool,
    y_keep_ratio: bool,
    x_ratio: f64,
    y_ratio: f64,
}

impl<R: GenericRect> Position<R> {
    /// Create a new position relative to the given box.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        r_rect: R,
        ref_left_top: Ref,
        ref_right_bottom: Ref,
        x_keep_ratio: bool,
        y_keep_ratio: bool,
    ) -> Self {
        // Initialize the horizontal ratio.
        let x_ratio = if x_keep_ratio {
            // First compute the width of the box minus the width of the control.
            let free_space = r_rect.get_width() - (right - left);
            // Instead of computing left/right, compute left/(left+right).
            if free_space != 0 {
                (left as f64) / (free_space as f64)
            } else {
                // Control has the same size as the box: treat as centered to avoid division by zero.
                0.5
            }
        } else {
            0.0
        };

        // Initialize the vertical ratio.
        let y_ratio = if y_keep_ratio {
            // First compute the height of the box minus the height of the control.
            let free_space = r_rect.get_height() - (bottom - top);
            // Instead of computing top/bottom, compute top/(top+bottom).
            if free_space != 0 {
                (top as f64) / (free_space as f64)
            } else {
                // Control has the same size as the box: treat as centered to avoid division by zero.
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
            r_rect,
            ref_left_top,
            ref_right_bottom,
            x_keep_ratio,
            y_keep_ratio,
            x_ratio,
            y_ratio,
        }
    }

    /// Get the right coordinate relative to the left top corner of the root box.
    pub fn get_right(&self) -> i32 {
        if self.x_keep_ratio {
            // The width of the control being constant, reuse get_left() to avoid rounding issues.
            self.get_left() + self.right - self.left
        } else {
            match self.ref_right_bottom {
                Ref::LeftTop | Ref::LeftBottom => self.r_rect.get_left() + self.right,
                Ref::RightTop | Ref::RightBottom => {
                    self.r_rect.get_left() + self.r_rect.get_width() + self.right - 1
                }
            }
        }
    }

    /// Get the bottom coordinate relative to the left top corner of the root box.
    pub fn get_bottom(&self) -> i32 {
        if self.y_keep_ratio {
            // The height of the control being constant, reuse get_top() to avoid rounding issues.
            self.get_top() + self.bottom - self.top
        } else {
            match self.ref_right_bottom {
                Ref::LeftTop | Ref::RightTop => self.r_rect.get_top() + self.bottom,
                Ref::LeftBottom | Ref::RightBottom => {
                    self.r_rect.get_top() + self.r_rect.get_height() + self.bottom - 1
                }
            }
        }
    }

    /// Get the left-top reference corner.
    pub const fn get_ref_left_top(&self) -> Ref {
        self.ref_left_top
    }

    /// Get the right-bottom reference corner.
    pub const fn get_ref_right_bottom(&self) -> Ref {
        self.ref_right_bottom
    }

    /// Borrow the underlying container rectangle.
    pub const fn rect(&self) -> &R {
        &self.r_rect
    }

    /// Mutably borrow the underlying container rectangle.
    pub fn rect_mut(&mut self) -> &mut R {
        &mut self.r_rect
    }

    /// Return the stored horizontal ratio.
    pub const fn x_ratio(&self) -> f64 {
        self.x_ratio
    }

    /// Return the stored vertical ratio.
    pub const fn y_ratio(&self) -> f64 {
        self.y_ratio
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
            let free_space = self.r_rect.get_width() - (self.right - self.left);
            self.r_rect.get_left() + (self.x_ratio * (free_space as f64)) as i32
        } else {
            match self.ref_left_top {
                Ref::LeftTop | Ref::LeftBottom => self.r_rect.get_left() + self.left,
                Ref::RightTop | Ref::RightBottom => {
                    self.r_rect.get_left() + self.r_rect.get_width() + self.left - 1
                }
            }
        }
    }

    fn get_top(&self) -> i32 {
        if self.y_keep_ratio {
            let free_space = self.r_rect.get_height() - (self.bottom - self.top);
            self.r_rect.get_top() + (self.y_ratio * (free_space as f64)) as i32
        } else {
            match self.ref_left_top {
                Ref::LeftTop | Ref::RightTop => self.r_rect.get_top() + self.top,
                Ref::RightBottom | Ref::LeftBottom => {
                    self.r_rect.get_top() + self.r_rect.get_height() + self.top - 1
                }
            }
        }
    }
}

type VarBoxObserver = std::boxed::Box<dyn FnMut(i32, i32) + Send>;

/// Variable implementing the [`Box`] interface (`VarBox` in upstream `position.cpp`).
pub struct VarBox {
    width: i32,
    height: i32,
    observers: Vec<VarBoxObserver>,
}

impl VarBox {
    /// Create a new `VarBox` with the given dimensions.
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width,
            height,
            observers: Vec::new(),
        }
    }

    /// Get the variable type (`"box"`).
    pub const fn get_type(&self) -> &'static str {
        VAR_BOX_TYPE
    }

    /// Change the size of the box and notify registered observers.
    pub fn set_size(&mut self, width: i32, height: i32) {
        self.width = width;
        self.height = height;
        self.notify();
    }

    /// Register an observer callback invoked with `(width, height)` on size updates.
    pub fn add_observer<F>(&mut self, observer: F)
    where
        F: FnMut(i32, i32) + Send + 'static,
    {
        self.observers.push(std::boxed::Box::new(observer));
    }

    /// Remove all registered observers.
    pub fn clear_observers(&mut self) {
        self.observers.clear();
    }

    fn notify(&mut self) {
        for observer in &mut self.observers {
            observer(self.width, self.height);
        }
    }
}

impl Default for VarBox {
    fn default() -> Self {
        Self::new(0, 0)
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

impl fmt::Debug for VarBox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VarBox")
            .field("type", &VAR_BOX_TYPE)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("observer_count", &self.observers.len())
            .finish()
    }
}

/// Axis-aligned rectangle helper (`rect` in upstream `position.hpp`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    /// Create a new `Rect`.
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Return `true` if `rect2` is fully included in `rect1`.
    pub const fn is_included(rect2: &Self, rect1: &Self) -> bool {
        rect2.x >= rect1.x
            && rect2.x + rect2.width <= rect1.x + rect1.width
            && rect2.y >= rect1.y
            && rect2.y + rect2.height <= rect1.y + rect1.height
    }

    /// Return `true` if `rect2` and `rect1` are disjunct (do not overlap).
    pub const fn are_disjunct(rect2: &Self, rect1: &Self) -> bool {
        rect2.y + rect2.height - 1 < rect1.y
            || rect2.y > rect1.y + rect1.height - 1
            || rect2.x > rect1.x + rect1.width - 1
            || rect2.x + rect2.width - 1 < rect1.x
    }

    /// Compute the intersection of `rect1` and `rect2`, if non-empty.
    pub fn intersect(rect1: &Self, rect2: &Self) -> Option<Self> {
        if Self::are_disjunct(rect1, rect2) {
            return None;
        }
        let left = rect1.x.max(rect2.x);
        let right = (rect1.x + rect1.width - 1).min(rect2.x + rect2.width - 1);
        let top = rect1.y.max(rect2.y);
        let bottom = (rect1.y + rect1.height - 1).min(rect2.y + rect2.height - 1);
        let width = right - left + 1;
        let height = bottom - top + 1;
        if width > 0 && height > 0 {
            Some(Self::new(left, top, width, height))
        } else {
            None
        }
    }

    /// Compute the bounding union of `rect1` and `rect2`, if non-empty.
    pub fn join(rect1: &Self, rect2: &Self) -> Option<Self> {
        let left = rect1.x.min(rect2.x);
        let right = (rect1.x + rect1.width - 1).max(rect2.x + rect2.width - 1);
        let top = rect1.y.min(rect2.y);
        let bottom = (rect1.y + rect1.height - 1).max(rect2.y + rect2.height - 1);
        let width = right - left + 1;
        let height = bottom - top + 1;
        if width > 0 && height > 0 {
            Some(Self::new(left, top, width, height))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicI32, Ordering};

    #[test]
    fn skins_rect_bounds_and_dimensions() {
        let r = SkinsRect::new(10, 20, 110, 70);
        assert_eq!(r.get_left(), 10);
        assert_eq!(r.get_top(), 20);
        assert_eq!(r.get_right(), 110);
        assert_eq!(r.get_bottom(), 70);
        assert_eq!(r.get_width(), 100);
        assert_eq!(r.get_height(), 50);
    }

    #[test]
    fn position_corner_anchored_resizing() {
        // Parent box: 200x100 at (10, 5)
        let parent = SkinsRect::new(10, 5, 210, 105);
        // Control spans from (-20, 10) relative to RightTop to (-5, -10) relative to RightBottom.
        let mut pos = Position::new(
            -20,
            10,
            -5,
            -10,
            parent,
            Ref::RightTop,
            Ref::RightBottom,
            false,
            false,
        );
        assert_eq!(pos.get_ref_left_top(), Ref::RightTop);
        assert_eq!(pos.get_ref_right_bottom(), Ref::RightBottom);
        assert_eq!(pos.get_left(), 10 + 200 - 20 - 1); // 189
        assert_eq!(pos.get_top(), 5 + 10); // 15
        assert_eq!(pos.get_right(), 10 + 200 - 5 - 1); // 204
        assert_eq!(pos.get_bottom(), 5 + 100 - 10 - 1); // 94
        assert_eq!(pos.get_width(), 16);
        assert_eq!(pos.get_height(), 80);

        // Resize parent to 300x150 at (10, 5): width stays 16, height grows by 50 -> 130.
        *pos.rect_mut() = SkinsRect::new(10, 5, 310, 155);
        assert_eq!(pos.get_left(), 289);
        assert_eq!(pos.get_top(), 15);
        assert_eq!(pos.get_right(), 304);
        assert_eq!(pos.get_bottom(), 144);
        assert_eq!(pos.get_width(), 16);
        assert_eq!(pos.get_height(), 130);
    }

    #[test]
    fn position_keep_ratio_and_zero_freespace() {
        // Box 200x100, control width delta 100 (left=50, right=150), height delta 50 (top=25, bottom=75).
        let parent = SkinsRect::new(0, 0, 200, 100);
        let mut pos = Position::new(50, 25, 150, 75, parent, Ref::LeftTop, Ref::LeftTop, true, true);
        assert!((pos.x_ratio() - 0.5).abs() < 1e-12);
        assert!((pos.y_ratio() - 0.5).abs() < 1e-12);
        assert_eq!(pos.get_left(), 50);
        assert_eq!(pos.get_top(), 25);
        assert_eq!(pos.get_width(), 101);
        assert_eq!(pos.get_height(), 51);

        // Expand parent to 400x200: control stays centered with constant size.
        *pos.rect_mut() = SkinsRect::new(0, 0, 400, 200);
        assert_eq!(pos.get_left(), 150);
        assert_eq!(pos.get_top(), 75);
        assert_eq!(pos.get_width(), 101);
        assert_eq!(pos.get_height(), 51);

        // Zero free space fallback defaults ratio to 0.5.
        let exact_parent = SkinsRect::new(0, 0, 100, 50);
        let centered = Position::new(
            0,
            0,
            100,
            50,
            exact_parent,
            Ref::LeftTop,
            Ref::LeftTop,
            true,
            true,
        );
        assert!((centered.x_ratio() - 0.5).abs() < 1e-12);
        assert!((centered.y_ratio() - 0.5).abs() < 1e-12);
    }

    #[test]
    fn var_box_notifies_observers_and_rect_ops() {
        let mut vb = VarBox::new(320, 240);
        assert_eq!(vb.get_type(), "box");
        assert_eq!(vb.get_width(), 320);
        assert_eq!(vb.get_height(), 240);

        let last_w = Arc::new(AtomicI32::new(0));
        let last_h = Arc::new(AtomicI32::new(0));
        let lw = Arc::clone(&last_w);
        let lh = Arc::clone(&last_h);
        vb.add_observer(move |w, h| {
            lw.store(w, Ordering::SeqCst);
            lh.store(h, Ordering::SeqCst);
        });

        vb.set_size(640, 480);
        assert_eq!(vb.get_width(), 640);
        assert_eq!(vb.get_height(), 480);
        assert_eq!(last_w.load(Ordering::SeqCst), 640);
        assert_eq!(last_h.load(Ordering::SeqCst), 480);

        let a = Rect::new(0, 0, 10, 10);
        let b = Rect::new(5, 5, 10, 10);
        let c = Rect::new(20, 20, 5, 5);
        assert_eq!(Rect::intersect(&a, &b), Some(Rect::new(5, 5, 5, 5)));
        assert_eq!(Rect::intersect(&a, &c), None);
        assert_eq!(Rect::join(&a, &b), Some(Rect::new(0, 0, 15, 15)));
        assert!(Rect::is_included(&Rect::new(2, 2, 4, 4), &a));
        assert!(Rect::are_disjunct(&a, &c));
    }
}
