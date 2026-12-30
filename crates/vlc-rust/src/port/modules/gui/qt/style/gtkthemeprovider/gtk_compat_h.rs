//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/qt/style/gtkthemeprovider/gtk_compat.h`
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//!
//! Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later).
//! This self-contained safe-Rust port reproduces the smart-pointer wrapper
//! (`VLCPicturePtr`) and GTK theme-provider geometry / color compatibility
//! helpers (`gtk::MySize`, `gtk::MyPoint`, `gtk::MyInset`, `gtk::MyRect`,
//! `GdkRBGALightness`, `GdkRBGABlend`, and `GtkStyleContextGet*`).

use std::ops::Neg;
use std::sync::Arc;

use crate::prelude::*;

/// Minimal pure-Rust representation of VLC's `picture_t` metadata allocated by
/// `picture_New(i_chroma, i_width, i_height, 1, 1)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPicture {
    pub chroma: VlcFourcc,
    pub width: i32,
    pub height: i32,
    pub sar: VlcRational,
}

impl VlcPicture {
    /// Mirrors `picture_New(i_chroma, i_width, i_height, 1, 1)`, returning `None`
    /// for invalid dimensions or an unset chroma fourcc.
    pub fn new(chroma: VlcFourcc, width: i32, height: i32) -> Option<Self> {
        if chroma.0 == 0 || width <= 0 || height <= 0 {
            return None;
        }
        Some(Self {
            chroma,
            width,
            height,
            sar: VlcRational::new(1, 1),
        })
    }
}

/// Safe reference-counted smart pointer mirroring C++ `VLCPicturePtr`
/// (`picture_Hold` on copy, `picture_Release` on drop, null transfer on move).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcPicturePtr {
    picture: Option<Arc<VlcPicture>>,
}

/// Upstream C++ identifier alias for `VlcPicturePtr`.
#[allow(non_camel_case_types)]
pub type VLCPicturePtr = VlcPicturePtr;

impl VlcPicturePtr {
    /// Constructs an empty (null) `VlcPicturePtr`.
    pub const fn empty() -> Self {
        Self { picture: None }
    }

    /// Allocates a new picture via `VlcPicture::new` (mirrors `VLCPicturePtr(chroma, w, h)`).
    pub fn new(chroma: VlcFourcc, width: i32, height: i32) -> Self {
        Self {
            picture: VlcPicture::new(chroma, width, height).map(Arc::new),
        }
    }

    /// Wraps an existing `VlcPicture` instance.
    pub fn from_picture(picture: VlcPicture) -> Self {
        Self {
            picture: Some(Arc::new(picture)),
        }
    }

    /// Returns a shared reference to the underlying picture, if present (`get()`).
    pub fn get(&self) -> Option<&VlcPicture> {
        self.picture.as_deref()
    }

    /// Returns `true` when no picture is held.
    pub fn is_null(&self) -> bool {
        self.picture.is_none()
    }

    /// Current strong reference count (`0` when null).
    pub fn ref_count(&self) -> usize {
        self.picture.as_ref().map_or(0, Arc::strong_count)
    }

    /// Moves the held picture out of `self`, leaving `self` empty (mirrors C++ move).
    pub fn take(&mut self) -> Self {
        Self {
            picture: self.picture.take(),
        }
    }
}

/// Equivalent of upstream `namespace gtk`.
pub mod gtk {
    use super::Neg;

    /// Pure-Rust representation of GTK's `GdkRGBA` color (`0.0..=1.0` channels).
    #[derive(Debug, Clone, Copy, PartialEq, Default)]
    pub struct GdkRgba {
        pub red: f64,
        pub green: f64,
        pub blue: f64,
        pub alpha: f64,
    }

    /// Upstream C identifier alias for `GdkRgba`.
    #[allow(non_camel_case_types)]
    pub type GdkRGBA = GdkRgba;

    impl GdkRgba {
        pub const fn new(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
            Self {
                red,
                green,
                blue,
                alpha,
            }
        }
    }

    /// Pure-Rust representation of GTK's `GtkBorder`.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
    pub struct GtkBorder {
        pub left: i16,
        pub right: i16,
        pub top: i16,
        pub bottom: i16,
    }

    impl GtkBorder {
        pub const fn new(left: i16, right: i16, top: i16, bottom: i16) -> Self {
            Self {
                left,
                right,
                top,
                bottom,
            }
        }
    }

    /// Pure-Rust model of `GtkStyleContext` box-model metrics (`padding`, `border`, `margin`).
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
    pub struct GtkStyleContext {
        pub padding: GtkBorder,
        pub border: GtkBorder,
        pub margin: GtkBorder,
    }

    impl GtkStyleContext {
        pub const fn new(padding: GtkBorder, border: GtkBorder, margin: GtkBorder) -> Self {
            Self {
                padding,
                border,
                margin,
            }
        }
    }

    /// Computes relative perceptual lightness (`0.2126*R + 0.7152*G + 0.0722*B`).
    ///
    /// Preserves the upstream `GdkRBGALightness` function contract.
    pub fn gdk_rbga_lightness(c1: &GdkRgba) -> f64 {
        0.2126 * c1.red + 0.7152 * c1.green + 0.0722 * c1.blue
    }

    /// Linearly blends `c2` toward `c1` by factor `blend` (`c2 + (c1 - c2) * blend`).
    ///
    /// Preserves the upstream `GdkRBGABlend` function contract.
    pub fn gdk_rbga_blend(c1: &GdkRgba, c2: &GdkRgba, blend: f64) -> GdkRgba {
        GdkRgba {
            red: c2.red + (c1.red - c2.red) * blend,
            green: c2.green + (c1.green - c2.green) * blend,
            blue: c2.blue + (c1.blue - c2.blue) * blend,
            alpha: c2.alpha + (c1.alpha - c2.alpha) * blend,
        }
    }

    /// Non-negative 2D size (`gtk::MySize`).
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
    pub struct MySize {
        width: i32,
        height: i32,
    }

    impl MySize {
        /// Creates a `MySize`, clamping negative inputs to `0`.
        pub fn new(w: i32, h: i32) -> Self {
            Self {
                width: w.max(0),
                height: h.max(0),
            }
        }

        pub const fn is_empty(&self) -> bool {
            self.width == 0 || self.height == 0
        }

        pub const fn width(&self) -> i32 {
            self.width
        }

        pub const fn height(&self) -> i32 {
            self.height
        }

        pub fn set_width(&mut self, width: i32) {
            self.width = width.max(0);
        }

        pub fn set_height(&mut self, height: i32) {
            self.height = height.max(0);
        }
    }

    /// 2D integer point (`gtk::MyPoint`), defaulting to `(-1, -1)` as in upstream.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct MyPoint {
        pub x: i32,
        pub y: i32,
    }

    impl Default for MyPoint {
        fn default() -> Self {
            Self { x: -1, y: -1 }
        }
    }

    impl MyPoint {
        pub const fn new(x: i32, y: i32) -> Self {
            Self { x, y }
        }
    }

    /// Edge insets (`gtk::MyInset`), defaulting to `-1` on all four sides as in upstream.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct MyInset {
        top: i32,
        bottom: i32,
        left: i32,
        right: i32,
    }

    impl Default for MyInset {
        fn default() -> Self {
            Self {
                top: -1,
                bottom: -1,
                left: -1,
                right: -1,
            }
        }
    }

    impl MyInset {
        /// Creates a `MyInset` matching upstream parameter order `(left, right, top, bottom)`.
        pub const fn new(left: i32, right: i32, top: i32, bottom: i32) -> Self {
            Self {
                top,
                bottom,
                left,
                right,
            }
        }

        /// Creates a `MyInset` from a `GtkBorder`.
        pub const fn from_border(border: &GtkBorder) -> Self {
            Self {
                top: border.top as i32,
                bottom: border.bottom as i32,
                left: border.left as i32,
                right: border.right as i32,
            }
        }

        pub const fn right(&self) -> i32 {
            self.right
        }

        pub const fn left(&self) -> i32 {
            self.left
        }

        pub const fn bottom(&self) -> i32 {
            self.bottom
        }

        pub const fn top(&self) -> i32 {
            self.top
        }

        pub const fn width(&self) -> i32 {
            self.left + self.right
        }

        pub const fn height(&self) -> i32 {
            self.top + self.bottom
        }
    }

    impl From<GtkBorder> for MyInset {
        fn from(border: GtkBorder) -> Self {
            Self::from_border(&border)
        }
    }

    impl From<&GtkBorder> for MyInset {
        fn from(border: &GtkBorder) -> Self {
            Self::from_border(border)
        }
    }

    impl Neg for MyInset {
        type Output = Self;

        fn neg(self) -> Self::Output {
            Self::new(-self.left, -self.right, -self.top, -self.bottom)
        }
    }

    impl Neg for &MyInset {
        type Output = MyInset;

        fn neg(self) -> Self::Output {
            MyInset::new(-self.left, -self.right, -self.top, -self.bottom)
        }
    }

    /// 2D rectangle (`gtk::MyRect`).
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
    pub struct MyRect {
        top: i32,
        left: i32,
        size: MySize,
    }

    impl MyRect {
        pub const fn from_size(size: MySize) -> Self {
            Self {
                top: 0,
                left: 0,
                size,
            }
        }

        pub const fn new(point: MyPoint, size: MySize) -> Self {
            Self {
                top: point.y,
                left: point.x,
                size,
            }
        }

        /// Shrinks (or expands for negative insets) this rectangle in place by `inset`.
        pub fn inset(&mut self, inset: &MyInset) {
            self.top += inset.top();
            self.left += inset.left();
            let w = self.size.width() - inset.width();
            let h = self.size.height() - inset.height();
            self.set_width(w);
            self.set_height(h);
        }

        pub const fn top(&self) -> i32 {
            self.top
        }

        pub const fn left(&self) -> i32 {
            self.left
        }

        pub const fn width(&self) -> i32 {
            self.size.width()
        }

        pub const fn height(&self) -> i32 {
            self.size.height()
        }

        pub fn set_width(&mut self, width: i32) {
            self.size.set_width(width);
        }

        pub fn set_height(&mut self, height: i32) {
            self.size.set_height(height);
        }

        pub const fn size(&self) -> MySize {
            self.size
        }
    }

    impl From<MySize> for MyRect {
        fn from(size: MySize) -> Self {
            Self::from_size(size)
        }
    }

    impl From<(MyPoint, MySize)> for MyRect {
        fn from((point, size): (MyPoint, MySize)) -> Self {
            Self::new(point, size)
        }
    }

    /// Mirrors `GtkStyleContextGetPadding(GtkStyleContext*)`.
    pub const fn gtk_style_context_get_padding(context: &GtkStyleContext) -> MyInset {
        MyInset::from_border(&context.padding)
    }

    /// Mirrors `GtkStyleContextGetBorder(GtkStyleContext*)`.
    pub const fn gtk_style_context_get_border(context: &GtkStyleContext) -> MyInset {
        MyInset::from_border(&context.border)
    }

    /// Mirrors `GtkStyleContextGetMargin(GtkStyleContext*)`.
    pub const fn gtk_style_context_get_margin(context: &GtkStyleContext) -> MyInset {
        MyInset::from_border(&context.margin)
    }
}

pub use gtk::{
    GdkRGBA, GdkRgba, GtkBorder, GtkStyleContext, MyInset, MyPoint, MyRect, MySize,
    gdk_rbga_blend, gdk_rbga_lightness, gtk_style_context_get_border,
    gtk_style_context_get_margin, gtk_style_context_get_padding,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vlc_picture_ptr_lifecycle() {
        let empty = VlcPicturePtr::empty();
        assert!(empty.is_null());
        assert!(empty.get().is_none());
        assert_eq!(empty.ref_count(), 0);

        let invalid = VlcPicturePtr::new(VlcFourcc::from_bytes(*b"RGBA"), 0, 16);
        assert!(invalid.is_null());

        let mut pic = VlcPicturePtr::new(VlcFourcc::from_bytes(*b"RGBA"), 128, 72);
        assert!(!pic.is_null());
        assert_eq!(pic.ref_count(), 1);
        let inner = pic.get().expect("valid picture");
        assert_eq!(inner.width, 128);
        assert_eq!(inner.height, 72);
        assert_eq!(inner.sar, VlcRational::new(1, 1));

        let held = pic.clone();
        assert_eq!(pic.ref_count(), 2);
        assert_eq!(held.ref_count(), 2);
        drop(held);
        assert_eq!(pic.ref_count(), 1);

        let moved = pic.take();
        assert!(pic.is_null());
        assert_eq!(pic.ref_count(), 0);
        assert_eq!(moved.ref_count(), 1);
    }

    #[test]
    fn test_gdk_rbga_lightness_and_blend() {
        let white = GdkRgba::new(1.0, 1.0, 1.0, 1.0);
        let black = GdkRgba::new(0.0, 0.0, 0.0, 1.0);
        let green = GdkRgba::new(0.0, 1.0, 0.0, 0.5);

        assert!((gdk_rbga_lightness(&white) - 1.0).abs() < 1e-12);
        assert!((gdk_rbga_lightness(&black) - 0.0).abs() < 1e-12);
        assert!((gdk_rbga_lightness(&green) - 0.7152).abs() < 1e-12);

        let at_zero = gdk_rbga_blend(&white, &black, 0.0);
        assert_eq!(at_zero, black);
        let at_one = gdk_rbga_blend(&white, &black, 1.0);
        assert_eq!(at_one, white);
        let quarter = gdk_rbga_blend(&green, &black, 0.25);
        assert!((quarter.red - 0.0).abs() < 1e-12);
        assert!((quarter.green - 0.25).abs() < 1e-12);
        assert!((quarter.blue - 0.0).abs() < 1e-12);
        assert!((quarter.alpha - 0.875).abs() < 1e-12);
    }

    #[test]
    fn test_my_size_and_point_clamping_and_defaults() {
        let mut s = MySize::new(-10, 24);
        assert_eq!(s.width(), 0);
        assert_eq!(s.height(), 24);
        assert!(s.is_empty());

        s.set_width(32);
        assert!(!s.is_empty());
        s.set_height(-5);
        assert_eq!(s.height(), 0);
        assert!(s.is_empty());

        let def_pt = MyPoint::default();
        assert_eq!(def_pt, MyPoint::new(-1, -1));
    }

    #[test]
    fn test_my_inset_rect_and_style_context() {
        assert_eq!(MyInset::default(), MyInset::new(-1, -1, -1, -1));

        let ctx = GtkStyleContext::new(
            GtkBorder::new(4, 6, 2, 8),
            GtkBorder::new(1, 1, 1, 1),
            GtkBorder::new(10, 12, 5, 7),
        );
        let padding = gtk_style_context_get_padding(&ctx);
        assert_eq!(padding.left(), 4);
        assert_eq!(padding.right(), 6);
        assert_eq!(padding.top(), 2);
        assert_eq!(padding.bottom(), 8);
        assert_eq!(padding.width(), 10);
        assert_eq!(padding.height(), 10);

        assert_eq!(gtk_style_context_get_border(&ctx), MyInset::new(1, 1, 1, 1));
        assert_eq!(gtk_style_context_get_margin(&ctx), MyInset::new(10, 12, 5, 7));

        let mut rect = MyRect::new(MyPoint::new(10, 20), MySize::new(50, 40));
        rect.inset(&padding);
        assert_eq!(rect.left(), 14);
        assert_eq!(rect.top(), 22);
        assert_eq!(rect.width(), 40);
        assert_eq!(rect.height(), 30);

        // Negative inset expands rect back to original bounds.
        rect.inset(&(-padding));
        assert_eq!(rect.left(), 10);
        assert_eq!(rect.top(), 20);
        assert_eq!(rect.width(), 50);
        assert_eq!(rect.height(), 40);

        // Over-insetting clamps size to 0 rather than becoming negative.
        let huge = MyInset::new(30, 30, 25, 25);
        rect.inset(&huge);
        assert!(rect.size().is_empty());
        assert_eq!(rect.width(), 0);
        assert_eq!(rect.height(), 0);
    }
}
