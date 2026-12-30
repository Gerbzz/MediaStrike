//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/style/gtkthemeprovider/gtk_compat.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/style/gtkthemeprovider/gtk_compat.cpp`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later (GNU General Public License v2 or later)
//!
//! Provides GTK3 style-context box-model queries (`padding`, `border`, `margin`
//! returned as [`MyInset`]) and GDK RGBA relative-luminance / linear-blend helpers.

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::HashMap;
use std::ops::Neg;

/// Relative-luminance coefficients (ITU-R BT.709 / sRGB) used by `GdkRBGALightness`.
pub const LUMINANCE_RED_WEIGHT: f64 = 0.2126;
pub const LUMINANCE_GREEN_WEIGHT: f64 = 0.7152;
pub const LUMINANCE_BLUE_WEIGHT: f64 = 0.0722;

/// GTK3 widget state flags (`GtkStateFlags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct GtkStateFlags(pub u32);

impl GtkStateFlags {
    pub const NORMAL: Self = Self(0);
    pub const ACTIVE: Self = Self(1 << 0);
    pub const PRELIGHT: Self = Self(1 << 1);
    pub const SELECTED: Self = Self(1 << 2);
    pub const INSENSITIVE: Self = Self(1 << 3);
    pub const INCONSISTENT: Self = Self(1 << 4);
    pub const FOCUSED: Self = Self(1 << 5);
    pub const BACKDROP: Self = Self(1 << 6);
    pub const DIR_LTR: Self = Self(1 << 7);
    pub const DIR_RTL: Self = Self(1 << 8);
    pub const LINK: Self = Self(1 << 9);
    pub const VISITED: Self = Self(1 << 10);
    pub const CHECKED: Self = Self(1 << 11);
    pub const DROP_ACTIVE: Self = Self(1 << 12);

    /// Returns the combined bitflags of `self` and `other`.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Returns `true` if all bits of `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// GTK3 border widths (`GtkBorder`, 16-bit signed per edge).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct GtkBorder {
    pub left: i16,
    pub right: i16,
    pub top: i16,
    pub bottom: i16,
}

impl GtkBorder {
    /// Creates a new `GtkBorder` with explicit edge sizes.
    pub const fn new(left: i16, right: i16, top: i16, bottom: i16) -> Self {
        Self {
            left,
            right,
            top,
            bottom,
        }
    }
}

/// Box-model inset metrics matching `gtk::MyInset`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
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
    /// Constructs a `MyInset` matching `MyInset(int l, int r, int t, int b)`.
    pub const fn new(left: i32, right: i32, top: i32, bottom: i32) -> Self {
        Self {
            top,
            bottom,
            left,
            right,
        }
    }

    /// Constructs a `MyInset` from a `GtkBorder`.
    pub const fn from_border(border: GtkBorder) -> Self {
        Self {
            top: border.top as i32,
            bottom: border.bottom as i32,
            left: border.left as i32,
            right: border.right as i32,
        }
    }

    pub const fn right(self) -> i32 {
        self.right
    }

    pub const fn left(self) -> i32 {
        self.left
    }

    pub const fn bottom(self) -> i32 {
        self.bottom
    }

    pub const fn top(self) -> i32 {
        self.top
    }

    /// Total horizontal inset (`left + right`).
    pub const fn width(self) -> i32 {
        self.left + self.right
    }

    /// Total vertical inset (`top + bottom`).
    pub const fn height(self) -> i32 {
        self.top + self.bottom
    }
}

impl From<GtkBorder> for MyInset {
    fn from(border: GtkBorder) -> Self {
        Self::from_border(border)
    }
}

impl Neg for MyInset {
    type Output = Self;

    fn neg(self) -> Self::Output {
        Self::new(-self.left, -self.right, -self.top, -self.bottom)
    }
}

/// Per-state box metrics stored on a [`GtkStyleContext`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct GtkBoxMetrics {
    pub padding: GtkBorder,
    pub border: GtkBorder,
    pub margin: GtkBorder,
}

/// Pure-Rust representation of `GtkStyleContext` box-model state.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GtkStyleContext {
    state: GtkStateFlags,
    default_metrics: GtkBoxMetrics,
    state_metrics: HashMap<GtkStateFlags, GtkBoxMetrics>,
}

impl GtkStyleContext {
    /// Creates an empty style context in `GtkStateFlags::NORMAL`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the active `GtkStateFlags` (`gtk_style_context_get_state`).
    pub const fn state(&self) -> GtkStateFlags {
        self.state
    }

    /// Sets the active `GtkStateFlags` (`gtk_style_context_set_state`).
    pub fn set_state(&mut self, state: GtkStateFlags) {
        self.state = state;
    }

    /// Sets fallback metrics used when a specific state has no override.
    pub fn set_default_metrics(&mut self, metrics: GtkBoxMetrics) {
        self.default_metrics = metrics;
    }

    /// Registers box metrics for a specific `GtkStateFlags` value.
    pub fn set_metrics_for_state(&mut self, state: GtkStateFlags, metrics: GtkBoxMetrics) {
        self.state_metrics.insert(state, metrics);
    }

    /// Resolves metrics for `state`, falling back to `default_metrics`.
    pub fn metrics_for_state(&self, state: GtkStateFlags) -> GtkBoxMetrics {
        self.state_metrics
            .get(&state)
            .copied()
            .unwrap_or(self.default_metrics)
    }
}

/// GDK RGBA color (`GdkRGBA`), with channel components nominally in `[0.0, 1.0]`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct GdkRGBA {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

impl GdkRGBA {
    /// Constructs a `GdkRGBA` color.
    pub const fn new(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }
}

/// Port of `gtk::GtkStyleContextGetPadding(GtkStyleContext* context)`.
///
/// Queries the style context's current state and returns its padding as a [`MyInset`].
pub fn gtk_style_context_get_padding(context: &GtkStyleContext) -> MyInset {
    let state = context.state();
    let padding = context.metrics_for_state(state).padding;
    MyInset::from_border(padding)
}

/// Port of `gtk::GtkStyleContextGetBorder(GtkStyleContext* context)`.
///
/// Queries the style context's current state and returns its border as a [`MyInset`].
pub fn gtk_style_context_get_border(context: &GtkStyleContext) -> MyInset {
    let state = context.state();
    let border = context.metrics_for_state(state).border;
    MyInset::from_border(border)
}

/// Port of `gtk::GtkStyleContextGetMargin(GtkStyleContext* context)`.
///
/// Queries the style context's current state and returns its margin as a [`MyInset`].
pub fn gtk_style_context_get_margin(context: &GtkStyleContext) -> MyInset {
    let state = context.state();
    let margin = context.metrics_for_state(state).margin;
    MyInset::from_border(margin)
}

/// Port of `gtk::GdkRBGALightness(GdkRGBA& c1)`.
///
/// Computes relative luminance `0.2126 * red + 0.7152 * green + 0.0722 * blue`.
/// Note: preserves the upstream `RBGA` spelling from `gtk_compat.cpp`.
pub fn gdk_rbga_lightness(c1: &GdkRGBA) -> f64 {
    LUMINANCE_RED_WEIGHT * c1.red
        + LUMINANCE_GREEN_WEIGHT * c1.green
        + LUMINANCE_BLUE_WEIGHT * c1.blue
}

/// Port of `gtk::GdkRBGABlend(GdkRGBA& c1, GdkRGBA& c2, gdouble blend)`.
///
/// Linearly interpolates between `c2` (`blend = 0.0`) and `c1` (`blend = 1.0`):
/// `c2 + (c1 - c2) * blend` across all four channels.
/// Note: preserves the upstream `RBGA` spelling from `gtk_compat.cpp`.
pub fn gdk_rbga_blend(c1: &GdkRGBA, c2: &GdkRGBA, blend: f64) -> GdkRGBA {
    GdkRGBA {
        red: c2.red + (c1.red - c2.red) * blend,
        green: c2.green + (c1.green - c2.green) * blend,
        blue: c2.blue + (c1.blue - c2.blue) * blend,
        alpha: c2.alpha + (c1.alpha - c2.alpha) * blend,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_eq(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    #[test]
    fn style_context_queries_active_state_insets() {
        let mut ctx = GtkStyleContext::new();
        ctx.set_default_metrics(GtkBoxMetrics {
            padding: GtkBorder::new(1, 2, 3, 4),
            border: GtkBorder::new(5, 6, 7, 8),
            margin: GtkBorder::new(9, 10, 11, 12),
        });
        ctx.set_metrics_for_state(
            GtkStateFlags::SELECTED,
            GtkBoxMetrics {
                padding: GtkBorder::new(4, 6, 2, 8),
                border: GtkBorder::new(1, 1, 2, 2),
                margin: GtkBorder::new(10, 12, 5, 7),
            },
        );

        assert_eq!(gtk_style_context_get_padding(&ctx), MyInset::new(1, 2, 3, 4));
        assert_eq!(gtk_style_context_get_border(&ctx), MyInset::new(5, 6, 7, 8));
        assert_eq!(
            gtk_style_context_get_margin(&ctx),
            MyInset::new(9, 10, 11, 12)
        );

        ctx.set_state(GtkStateFlags::SELECTED);
        let pad = gtk_style_context_get_padding(&ctx);
        assert_eq!(pad, MyInset::new(4, 6, 2, 8));
        assert_eq!(pad.width(), 10);
        assert_eq!(pad.height(), 10);
        assert_eq!(-pad, MyInset::new(-4, -6, -2, -8));
        assert_eq!(gtk_style_context_get_border(&ctx), MyInset::new(1, 1, 2, 2));
        assert_eq!(
            gtk_style_context_get_margin(&ctx),
            MyInset::new(10, 12, 5, 7)
        );
    }

    #[test]
    fn default_inset_and_unregistered_state_fallback() {
        let default_inset = MyInset::default();
        assert_eq!(default_inset.left(), -1);
        assert_eq!(default_inset.right(), -1);
        assert_eq!(default_inset.top(), -1);
        assert_eq!(default_inset.bottom(), -1);

        let mut ctx = GtkStyleContext::new();
        ctx.set_state(GtkStateFlags::PRELIGHT.union(GtkStateFlags::FOCUSED));
        assert!(ctx.state().contains(GtkStateFlags::PRELIGHT));
        assert!(ctx.state().contains(GtkStateFlags::FOCUSED));
        assert_eq!(gtk_style_context_get_padding(&ctx), MyInset::new(0, 0, 0, 0));
    }

    #[test]
    fn gdk_rbga_lightness_matches_rec709_weights() {
        let black = GdkRGBA::new(0.0, 0.0, 0.0, 1.0);
        let white = GdkRGBA::new(1.0, 1.0, 1.0, 1.0);
        let red = GdkRGBA::new(1.0, 0.0, 0.0, 0.5);
        let green = GdkRGBA::new(0.0, 1.0, 0.0, 0.5);
        let blue = GdkRGBA::new(0.0, 0.0, 1.0, 0.5);

        assert!(approx_eq(gdk_rbga_lightness(&black), 0.0));
        assert!(approx_eq(gdk_rbga_lightness(&white), 1.0));
        assert!(approx_eq(gdk_rbga_lightness(&red), 0.2126));
        assert!(approx_eq(gdk_rbga_lightness(&green), 0.7152));
        assert!(approx_eq(gdk_rbga_lightness(&blue), 0.0722));
    }

    #[test]
    fn gdk_rbga_blend_interpolates_c2_to_c1() {
        let c1 = GdkRGBA::new(0.8, 0.4, 0.2, 1.0);
        let c2 = GdkRGBA::new(0.2, 0.0, 0.6, 0.2);

        let at_zero = gdk_rbga_blend(&c1, &c2, 0.0);
        assert!(approx_eq(at_zero.red, c2.red));
        assert!(approx_eq(at_zero.green, c2.green));
        assert!(approx_eq(at_zero.blue, c2.blue));
        assert!(approx_eq(at_zero.alpha, c2.alpha));

        let at_one = gdk_rbga_blend(&c1, &c2, 1.0);
        assert!(approx_eq(at_one.red, c1.red));
        assert!(approx_eq(at_one.green, c1.green));
        assert!(approx_eq(at_one.blue, c1.blue));
        assert!(approx_eq(at_one.alpha, c1.alpha));

        let quarter = gdk_rbga_blend(&c1, &c2, 0.25);
        assert!(approx_eq(quarter.red, 0.35));
        assert!(approx_eq(quarter.green, 0.1));
        assert!(approx_eq(quarter.blue, 0.5));
        assert!(approx_eq(quarter.alpha, 0.4));
    }
}
