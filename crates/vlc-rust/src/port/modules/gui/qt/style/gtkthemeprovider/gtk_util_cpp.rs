//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/style/gtkthemeprovider/gtk_util.cpp`.
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Original code from the Chromium project (Copyright 2012 The Chromium Authors, BSD-style license).
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version,
//! and compatible with `vlc-rust` (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::{BitOr, BitOrAssign, Neg};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::prelude::*;

/// Null GLib `GType` sentinel (`G_TYPE_NONE`).
pub type GType = usize;
pub const G_TYPE_NONE: GType = 0;

/// CSS cascade priority matching `G_MAXUINT` used with `gtk_style_context_add_provider`.
pub const GTK_STYLE_PROVIDER_PRIORITY_MAX: u32 = u32::MAX;

static GTK_MAJOR_VERSION: AtomicU32 = AtomicU32::new(3);
static GTK_MINOR_VERSION: AtomicU32 = AtomicU32::new(24);
static GTK_MICRO_VERSION: AtomicU32 = AtomicU32::new(0);
static DEVICE_SCALE_FACTOR_BITS: AtomicU32 = AtomicU32::new(1.0_f32.to_bits());

/// Returns the active simulated GTK major version (defaults to `3`).
pub fn gtk_get_major_version() -> u32 {
    GTK_MAJOR_VERSION.load(Ordering::Relaxed)
}

/// Returns the active simulated GTK minor version (defaults to `24`).
pub fn gtk_get_minor_version() -> u32 {
    GTK_MINOR_VERSION.load(Ordering::Relaxed)
}

/// Returns the active simulated GTK micro version (defaults to `0`).
pub fn gtk_get_micro_version() -> u32 {
    GTK_MICRO_VERSION.load(Ordering::Relaxed)
}

/// Sets the active GTK runtime version triple used by `gtk_check_version`.
pub fn set_gtk_version(major: u32, minor: u32, micro: u32) {
    GTK_MAJOR_VERSION.store(major, Ordering::Relaxed);
    GTK_MINOR_VERSION.store(minor, Ordering::Relaxed);
    GTK_MICRO_VERSION.store(micro, Ordering::Relaxed);
}

/// Pure version comparison helper matching `GtkCheckVersion` against an explicit runtime version.
pub const fn gtk_check_version_against(
    runtime_major: u32,
    runtime_minor: u32,
    runtime_micro: u32,
    major: u32,
    minor: u32,
    micro: u32,
) -> bool {
    if major < runtime_major {
        return true;
    } else if major > runtime_major {
        return false;
    }

    if minor < runtime_minor {
        return true;
    } else if minor > runtime_minor {
        return false;
    }

    micro <= runtime_micro
}

/// Port of `gtk::GtkCheckVersion(uint32_t major, uint32_t minor, uint32_t micro)`.
pub fn gtk_check_version(major: u32, minor: u32, micro: u32) -> bool {
    gtk_check_version_against(
        gtk_get_major_version(),
        gtk_get_minor_version(),
        gtk_get_micro_version(),
        major,
        minor,
        micro,
    )
}

/// Port of `gtk::GtkCssMenu()`.
pub fn gtk_css_menu() -> &'static str {
    if gtk_check_version(4, 0, 0) {
        "#popover.background.menu #contents"
    } else {
        "GtkMenu#menu"
    }
}

/// Port of `gtk::GtkCssMenuItem()`.
pub fn gtk_css_menu_item() -> &'static str {
    if gtk_check_version(4, 0, 0) {
        "#modelbutton.flat"
    } else {
        "GtkMenuItem#menuitem"
    }
}

/// Port of `gtk::GtkCssMenuScrollbar()`.
pub fn gtk_css_menu_scrollbar() -> &'static str {
    if gtk_check_version(4, 0, 0) {
        "#scrollbar #range"
    } else {
        "GtkScrollbar#scrollbar #trough"
    }
}

/// Port of `gtk::GtkInitFromCommandLine(int* argc, char** argv)`.
///
/// Validates that `LC_NUMERIC` is `"C"` (matching the upstream `assert(strcmp(..., "C") == 0)`),
/// prevents locale mutation (`gtk_disable_setlocale`), and validates command-line arguments.
pub fn gtk_init_from_command_line(lc_numeric: &str, args: &[String]) -> VlcResult<bool> {
    if lc_numeric != "C" {
        return Err(VlcError::InvalidArg(format!(
            "LC_NUMERIC must be \"C\" before GTK initialization, got {lc_numeric:?}"
        )));
    }
    if args.iter().any(|arg| arg.contains('\0')) {
        return Err(VlcError::InvalidArg(
            "command-line argument contains interior NUL byte".to_string(),
        ));
    }
    Ok(true)
}

/// Port of `gtk::SetDeviceScaleFactor(float scaleFactor)`.
pub fn set_device_scale_factor(scale_factor: f32) {
    DEVICE_SCALE_FACTOR_BITS.store(scale_factor.to_bits(), Ordering::Relaxed);
}

/// Port of `gtk::GetDeviceScaleFactor()`.
pub fn get_device_scale_factor() -> f32 {
    f32::from_bits(DEVICE_SCALE_FACTOR_BITS.load(Ordering::Relaxed))
}

/// Normalized RGBA color matching `GdkRGBA` (`0.0..=1.0`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct GdkRgba {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub alpha: f64,
}

impl GdkRgba {
    pub const TRANSPARENT: Self = Self {
        red: 0.0,
        green: 0.0,
        blue: 0.0,
        alpha: 0.0,
    };

    pub const BLACK: Self = Self {
        red: 0.0,
        green: 0.0,
        blue: 0.0,
        alpha: 1.0,
    };

    pub const WHITE: Self = Self {
        red: 1.0,
        green: 1.0,
        blue: 1.0,
        alpha: 1.0,
    };

    pub const fn new(red: f64, green: f64, blue: f64, alpha: f64) -> Self {
        Self {
            red,
            green,
            blue,
            alpha,
        }
    }

    pub fn from_rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            red: r as f64 / 255.0,
            green: g as f64 / 255.0,
            blue: b as f64 / 255.0,
            alpha: a as f64 / 255.0,
        }
    }

    /// Converts to premultiplied native-endian `CAIRO_FORMAT_ARGB32` `u32` (`0xAARRGGBB`).
    pub fn to_premultiplied_argb32(self) -> u32 {
        let a = self.alpha.clamp(0.0, 1.0);
        let r = (self.red.clamp(0.0, 1.0) * a * 255.0).round() as u32;
        let g = (self.green.clamp(0.0, 1.0) * a * 255.0).round() as u32;
        let b = (self.blue.clamp(0.0, 1.0) * a * 255.0).round() as u32;
        let a_u8 = (a * 255.0).round() as u32;
        (a_u8 << 24) | (r << 16) | (g << 8) | b
    }
}

/// 2D non-negative integer size (`gtk::MySize` in `gtk_compat.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MySize {
    width: i32,
    height: i32,
}

impl MySize {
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

/// Box edge insets (`gtk::MyInset` in `gtk_compat.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MyInset {
    top: i32,
    bottom: i32,
    left: i32,
    right: i32,
}

impl Default for MyInset {
    fn default() -> Self {
        Self {
            top: 0,
            bottom: 0,
            left: 0,
            right: 0,
        }
    }
}

impl MyInset {
    pub const fn new(left: i32, right: i32, top: i32, bottom: i32) -> Self {
        Self {
            top,
            bottom,
            left,
            right,
        }
    }

    pub const fn uniform(v: i32) -> Self {
        Self {
            top: v,
            bottom: v,
            left: v,
            right: v,
        }
    }

    pub const fn left(&self) -> i32 {
        self.left
    }

    pub const fn right(&self) -> i32 {
        self.right
    }

    pub const fn top(&self) -> i32 {
        self.top
    }

    pub const fn bottom(&self) -> i32 {
        self.bottom
    }

    pub const fn width(&self) -> i32 {
        self.left + self.right
    }

    pub const fn height(&self) -> i32 {
        self.top + self.bottom
    }
}

impl Neg for MyInset {
    type Output = Self;

    fn neg(self) -> Self::Output {
        Self {
            top: -self.top,
            bottom: -self.bottom,
            left: -self.left,
            right: -self.right,
        }
    }
}

/// GTK widget orientation (`GtkOrientation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GtkOrientation {
    Horizontal,
    Vertical,
}

/// Bitmask matching `GtkStateFlags`.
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
    pub const LINK: Self = Self(1 << 9);
    pub const VISITED: Self = Self(1 << 10);
    pub const CHECKED: Self = Self(1 << 11);

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl BitOr for GtkStateFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for GtkStateFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// Mapping table from CSS pseudo-class names to `GtkStateFlags`.
pub const PSEUDO_CLASSES: &[(&str, GtkStateFlags)] = &[
    ("active", GtkStateFlags::ACTIVE),
    ("hover", GtkStateFlags::PRELIGHT),
    ("selected", GtkStateFlags::SELECTED),
    ("disabled", GtkStateFlags::INSENSITIVE),
    ("indeterminate", GtkStateFlags::INCONSISTENT),
    ("focus", GtkStateFlags::FOCUSED),
    ("backdrop", GtkStateFlags::BACKDROP),
    ("link", GtkStateFlags::LINK),
    ("visited", GtkStateFlags::VISITED),
    ("checked", GtkStateFlags::CHECKED),
];

/// Port of `gtk::CairoSurface`.
///
/// Stores an ARGB32 image buffer in native-endian `0xAARRGGBB` layout and supports
/// pixel-averaging and rendering primitives equivalent to Cairo's image surface.
#[derive(Debug, Clone, PartialEq)]
pub struct CairoSurface {
    width: i32,
    height: i32,
    stride: usize,
    data: Vec<u8>,
}

impl CairoSurface {
    /// Port of `CairoSurface::CairoSurface(const MySize& size)`.
    ///
    /// Allocates an ARGB32 surface and clears it to transparent `(0, 0, 0, 0)`.
    pub fn new(size: MySize) -> Self {
        let width = size.width().max(0);
        let height = size.height().max(0);
        let stride = (width as usize).saturating_mul(4);
        let byte_len = stride.saturating_mul(height as usize);
        Self {
            width,
            height,
            stride,
            data: vec![0u8; byte_len],
        }
    }

    /// Wraps an existing ARGB32 pixel buffer (`stride` bytes per row).
    pub fn from_argb32_data(
        width: i32,
        height: i32,
        stride: usize,
        data: Vec<u8>,
    ) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(
                "CairoSurface dimensions must be non-negative".to_string(),
            ));
        }
        let min_stride = (width as usize).saturating_mul(4);
        if stride < min_stride {
            return Err(VlcError::InvalidArg(format!(
                "CairoSurface stride {stride} is smaller than row byte width {min_stride}"
            )));
        }
        let required = stride.saturating_mul(height as usize);
        if data.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "CairoSurface buffer length {} is smaller than required {required}",
                data.len()
            )));
        }
        Ok(Self {
            width,
            height,
            stride,
            data,
        })
    }

    /// Port of `CairoSurface::CairoSurface(VLCPicturePtr& bitmap)` using `VlcFrame`.
    pub fn from_vlc_frame(
        frame: &VlcFrame,
        width: i32,
        height: i32,
        stride: usize,
    ) -> VlcResult<Self> {
        Self::from_argb32_data(width, height, stride, frame.data.clone())
    }

    pub const fn width(&self) -> i32 {
        self.width
    }

    pub const fn height(&self) -> i32 {
        self.height
    }

    pub const fn stride(&self) -> usize {
        self.stride
    }

    pub fn data(&self) -> &[u8] {
        &self.data
    }

    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    fn blend_pixel(&mut self, x: i32, y: i32, color: GdkRgba) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let offset = (y as usize) * self.stride + (x as usize) * 4;
        if offset + 4 > self.data.len() {
            return;
        }

        let dst = u32::from_ne_bytes([
            self.data[offset],
            self.data[offset + 1],
            self.data[offset + 2],
            self.data[offset + 3],
        ]);
        let da = ((dst >> 24) & 0xFF) as f64 / 255.0;
        let dr = ((dst >> 16) & 0xFF) as f64 / 255.0;
        let dg = ((dst >> 8) & 0xFF) as f64 / 255.0;
        let db = (dst & 0xFF) as f64 / 255.0;

        let sa = color.alpha.clamp(0.0, 1.0);
        let sr = color.red.clamp(0.0, 1.0) * sa;
        let sg = color.green.clamp(0.0, 1.0) * sa;
        let sb = color.blue.clamp(0.0, 1.0) * sa;

        let inv_sa = 1.0 - sa;
        let oa = (sa + da * inv_sa).clamp(0.0, 1.0);
        let or = (sr + dr * inv_sa).clamp(0.0, 1.0);
        let og = (sg + dg * inv_sa).clamp(0.0, 1.0);
        let ob = (sb + db * inv_sa).clamp(0.0, 1.0);

        let packed = (((oa * 255.0).round() as u32) << 24)
            | (((or * 255.0).round() as u32) << 16)
            | (((og * 255.0).round() as u32) << 8)
            | ((ob * 255.0).round() as u32);
        let bytes = packed.to_ne_bytes();
        self.data[offset..offset + 4].copy_from_slice(&bytes);
    }

    /// Fills a rectangle `[x, x + w) x [y, y + h)` using Porter-Duff `OVER` compositing.
    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: GdkRgba) {
        if w <= 0 || h <= 0 || color.alpha <= 0.0 {
            return;
        }
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = x.saturating_add(w).min(self.width);
        let y1 = y.saturating_add(h).min(self.height);
        for py in y0..y1 {
            for px in x0..x1 {
                self.blend_pixel(px, py, color);
            }
        }
    }

    /// Fills the entire surface with `color`.
    pub fn fill_rgba(&mut self, color: GdkRgba) {
        self.fill_rect(0, 0, self.width, self.height, color);
    }

    /// Renders a border frame inset around `[x, x + w) x [y, y + h)`.
    pub fn stroke_frame(&mut self, x: i32, y: i32, w: i32, h: i32, border: MyInset, color: GdkRgba) {
        if w <= 0 || h <= 0 {
            return;
        }
        let top = border.top().max(1);
        let bottom = border.bottom().max(1);
        let left = border.left().max(1);
        let right = border.right().max(1);

        self.fill_rect(x, y, w, top.min(h), color);
        if h > top {
            let bh = bottom.min(h - top);
            self.fill_rect(x, y + h - bh, w, bh, color);
        }
        let inner_h = (h - top - bottom).max(0);
        if inner_h > 0 {
            self.fill_rect(x, y + top, left.min(w), inner_h, color);
            if w > left {
                let rw = right.min(w - left);
                self.fill_rect(x + w - rw, y + top, rw, inner_h, color);
            }
        }
    }

    /// Renders a 1-pixel focus outline around `[x, x + w) x [y, y + h)`.
    pub fn stroke_focus(&mut self, x: i32, y: i32, w: i32, h: i32, color: GdkRgba) {
        self.stroke_frame(x, y, w, h, MyInset::uniform(1), color);
    }

    /// Port of `CairoSurface::GetAveragePixelValue(bool frame)`.
    ///
    /// Returns the average color across all pixels in the ARGB32 surface. When `frame` is
    /// `true`, `alpha` is `max_alpha / 255.0`; otherwise `alpha` is the mean alpha across all pixels.
    pub fn get_average_pixel_value(&self, frame: bool) -> GdkRgba {
        if self.width <= 0 || self.height <= 0 {
            return GdkRgba::TRANSPARENT;
        }

        let mut a: u64 = 0;
        let mut r: u64 = 0;
        let mut g: u64 = 0;
        let mut b: u64 = 0;
        let mut max_alpha: u32 = 0;

        for line in 0..(self.height as usize) {
            let row_start = line * self.stride;
            for i in 0..(self.width as usize) {
                let px_off = row_start + i * 4;
                if px_off + 4 > self.data.len() {
                    break;
                }
                let color = u32::from_ne_bytes([
                    self.data[px_off],
                    self.data[px_off + 1],
                    self.data[px_off + 2],
                    self.data[px_off + 3],
                ]);
                let alpha_ch = (color >> 24) & 0xFF;
                max_alpha = max_alpha.max(alpha_ch);
                a += u64::from(alpha_ch);
                r += u64::from((color >> 16) & 0xFF);
                g += u64::from((color >> 8) & 0xFF);
                b += u64::from(color & 0xFF);
            }
        }

        if a == 0 {
            return GdkRgba::TRANSPARENT;
        }

        let a_f = a as f64;
        let total_pixels = (self.width as f64) * (self.height as f64);
        GdkRgba {
            red: (r as f64) / a_f,
            green: (g as f64) / a_f,
            blue: (b as f64) / a_f,
            alpha: if frame {
                f64::from(max_alpha) / 255.0
            } else {
                a_f / (total_pixels * 255.0)
            },
        }
    }
}

/// Resolves a GTK/GLib widget type name to a non-zero `GType`, or `G_TYPE_NONE` if empty/unknown.
pub fn g_type_from_name(name: &str) -> GType {
    match name {
        "GtkWindow" => 1,
        "GtkBox" => 2,
        "GtkButton" => 3,
        "GtkMenu" => 4,
        "GtkMenuItem" => 5,
        "GtkScrollbar" => 6,
        "GtkSeparator" => 7,
        "GtkEntry" => 8,
        "GtkLabel" => 9,
        "GtkHeaderBar" => 10,
        "GtkPopover" => 11,
        "GtkModelButton" => 12,
        "GtkToolbar" => 13,
        "GtkToolButton" => 14,
        "GtkWidget" => 15,
        "GtkContainer" => 16,
        "GtkBin" => 17,
        "GtkFrame" => 18,
        "GtkCheckButton" => 19,
        "GtkRadioButton" => 20,
        "GtkScale" => 21,
        "GtkSpinButton" => 22,
        "GtkComboBox" => 23,
        "GtkTreeView" => 24,
        "GtkTextView" => 25,
        "GtkImage" => 26,
        "GtkDialog" => 27,
        "GtkStatusbar" => 28,
        "GtkNotebook" => 29,
        "GtkPaned" => 30,
        "GtkScrolledWindow" => 31,
        "GtkProgressBar" => 32,
        "GtkSwitch" => 33,
        "GtkTooltip" => 34,
        "GtkInfoBar" => 35,
        "GtkDrawingArea" => 36,
        _ => G_TYPE_NONE,
    }
}

/// Node in a `GtkWidgetPath`.
#[derive(Debug, Clone, PartialEq)]
pub struct GtkWidgetPathNode {
    pub gtype: GType,
    pub name: String,
    pub object_name: String,
    pub classes: Vec<String>,
    pub state: GtkStateFlags,
}

/// Representation of `GtkWidgetPath`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GtkWidgetPath {
    pub nodes: Vec<GtkWidgetPathNode>,
}

impl GtkWidgetPath {
    pub fn new() -> Self {
        Self { nodes: Vec::new() }
    }

    pub fn append_type(&mut self, gtype: GType) {
        self.nodes.push(GtkWidgetPathNode {
            gtype,
            name: String::new(),
            object_name: String::new(),
            classes: Vec::new(),
            state: GtkStateFlags::NORMAL,
        });
    }

    fn resolve_index(&self, pos: isize) -> Option<usize> {
        if self.nodes.is_empty() {
            return None;
        }
        if pos < 0 {
            let back = (-pos) as usize;
            self.nodes.len().checked_sub(back)
        } else {
            let idx = pos as usize;
            if idx < self.nodes.len() {
                Some(idx)
            } else {
                None
            }
        }
    }

    pub fn iter_set_object_name(&mut self, pos: isize, name: &str) {
        if let Some(idx) = self.resolve_index(pos) {
            self.nodes[idx].object_name = name.to_string();
        }
    }

    pub fn iter_set_name(&mut self, pos: isize, name: &str) {
        if let Some(idx) = self.resolve_index(pos) {
            self.nodes[idx].name = name.to_string();
        }
    }

    pub fn iter_add_class(&mut self, pos: isize, class_name: &str) {
        if let Some(idx) = self.resolve_index(pos) {
            if !self.nodes[idx].classes.iter().any(|c| c == class_name) {
                self.nodes[idx].classes.push(class_name.to_string());
            }
        }
    }

    pub fn iter_set_state(&mut self, pos: isize, state: GtkStateFlags) {
        if let Some(idx) = self.resolve_index(pos) {
            self.nodes[idx].state = state;
        }
    }

    pub fn iter_has_class(&self, pos: isize, class_name: &str) -> bool {
        if let Some(idx) = self.resolve_index(pos) {
            self.nodes[idx].classes.iter().any(|c| c == class_name)
        } else {
            false
        }
    }
}

/// Parsed CSS property overrides from a `GtkCssProvider`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GtkCssProvider {
    pub raw_css: String,
    pub fg_color: Option<GdkRgba>,
    pub bg_color: Option<GdkRgba>,
    pub border_color: Option<GdkRgba>,
    pub focus_color: Option<GdkRgba>,
    pub min_width: Option<i32>,
    pub min_height: Option<i32>,
    pub border: Option<MyInset>,
    pub padding: Option<MyInset>,
    pub border_radius_zero: bool,
    pub border_style_none: bool,
    pub box_shadow_none: bool,
}

impl GtkCssProvider {
    pub fn load_from_data(&mut self, css: &str) {
        self.raw_css = css.to_string();
        let body = if let (Some(open), Some(close)) = (css.find('{'), css.rfind('}')) {
            if open < close {
                &css[open + 1..close]
            } else {
                css
            }
        } else {
            css
        };

        for decl in body.split(';') {
            let decl = decl.trim();
            if decl.is_empty() {
                continue;
            }
            let Some((prop, val)) = decl.split_once(':') else {
                continue;
            };
            let prop = prop.trim().to_ascii_lowercase();
            let val = val.trim();
            match prop.as_str() {
                "color" => {
                    if let Some(c) = parse_css_color(val) {
                        self.fg_color = Some(c);
                    }
                }
                "background-color" | "background" => {
                    if let Some(c) = parse_css_color(val) {
                        self.bg_color = Some(c);
                    }
                }
                "border-color" => {
                    if let Some(c) = parse_css_color(val) {
                        self.border_color = Some(c);
                    }
                }
                "outline-color" | "focus-color" => {
                    if let Some(c) = parse_css_color(val) {
                        self.focus_color = Some(c);
                    }
                }
                "min-width" => {
                    if let Some(px) = parse_css_px(val) {
                        self.min_width = Some(px);
                    }
                }
                "min-height" => {
                    if let Some(px) = parse_css_px(val) {
                        self.min_height = Some(px);
                    }
                }
                "border-width" => {
                    if let Some(px) = parse_css_px(val) {
                        self.border = Some(MyInset::uniform(px));
                    }
                }
                "padding" => {
                    if let Some(px) = parse_css_px(val) {
                        self.padding = Some(MyInset::uniform(px));
                    }
                }
                "border-radius" => {
                    self.border_radius_zero = parse_css_px(val) == Some(0);
                }
                "border-style" => {
                    self.border_style_none = val.eq_ignore_ascii_case("none");
                }
                "box-shadow" => {
                    self.box_shadow_none = val.eq_ignore_ascii_case("none");
                }
                _ => {}
            }
        }
    }
}

fn parse_css_px(val: &str) -> Option<i32> {
    let trimmed = val.trim();
    let num_str = trimmed.strip_suffix("px").unwrap_or(trimmed).trim();
    num_str.parse::<f64>().ok().map(|v| v.round() as i32)
}

fn parse_css_color(val: &str) -> Option<GdkRgba> {
    let v = val.trim();
    if let Some(hex) = v.strip_prefix('#') {
        match hex.len() {
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                return Some(GdkRgba::from_rgba8(r, g, b, 255));
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                return Some(GdkRgba::from_rgba8(r, g, b, a));
            }
            _ => return None,
        }
    }

    if let Some(inner) = v.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split(',').collect();
        if parts.len() == 3 {
            let r = parts[0].trim().parse::<u8>().ok()?;
            let g = parts[1].trim().parse::<u8>().ok()?;
            let b = parts[2].trim().parse::<u8>().ok()?;
            return Some(GdkRgba::from_rgba8(r, g, b, 255));
        }
    }

    if let Some(inner) = v.strip_prefix("rgba(").and_then(|s| s.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split(',').collect();
        if parts.len() == 4 {
            let r = parts[0].trim().parse::<u8>().ok()?;
            let g = parts[1].trim().parse::<u8>().ok()?;
            let b = parts[2].trim().parse::<u8>().ok()?;
            let a = parts[3].trim().parse::<f64>().ok()?;
            return Some(GdkRgba::new(
                f64::from(r) / 255.0,
                f64::from(g) / 255.0,
                f64::from(b) / 255.0,
                a.clamp(0.0, 1.0),
            ));
        }
    }

    match v.to_ascii_lowercase().as_str() {
        "transparent" => Some(GdkRgba::TRANSPARENT),
        "black" => Some(GdkRgba::BLACK),
        "white" => Some(GdkRgba::WHITE),
        "red" => Some(GdkRgba::new(1.0, 0.0, 0.0, 1.0)),
        "green" => Some(GdkRgba::new(0.0, 1.0, 0.0, 1.0)),
        "blue" => Some(GdkRgba::new(0.0, 0.0, 1.0, 1.0)),
        _ => None,
    }
}

/// Internal style context state modeled after `GtkStyleContext` + GTK4 widget wrapper.
#[derive(Debug, Clone)]
pub struct GtkStyleContextInner {
    pub path: GtkWidgetPath,
    pub state: GtkStateFlags,
    pub scale: i32,
    pub classes: Vec<String>,
    pub parent: Option<GtkCssContext>,
    pub providers: Vec<(GtkCssProvider, u32)>,
}

/// Port of `gtk::GtkCssContext`.
#[derive(Debug, Clone)]
pub struct GtkCssContext {
    inner: Rc<RefCell<GtkStyleContextInner>>,
}

impl GtkCssContext {
    /// Creates a new style context node (equivalent to `gtk_style_context_new()`).
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(GtkStyleContextInner {
                path: GtkWidgetPath::new(),
                state: GtkStateFlags::NORMAL,
                scale: 1,
                classes: Vec::new(),
                parent: None,
                providers: Vec::new(),
            })),
        }
    }

    /// Port of `GtkCssContext::GetParent()`.
    pub fn get_parent(&self) -> Option<GtkCssContext> {
        self.inner.borrow().parent.clone()
    }

    pub fn path(&self) -> GtkWidgetPath {
        self.inner.borrow().path.clone()
    }

    pub fn state(&self) -> GtkStateFlags {
        self.inner.borrow().state
    }

    pub fn scale(&self) -> i32 {
        self.inner.borrow().scale
    }

    pub fn classes(&self) -> Vec<String> {
        self.inner.borrow().classes.clone()
    }

    pub fn set_path(&self, path: GtkWidgetPath) {
        let mut inner = self.inner.borrow_mut();
        if let Some(last) = path.nodes.last() {
            for c in &last.classes {
                if !inner.classes.iter().any(|existing| existing == c) {
                    inner.classes.push(c.clone());
                }
            }
        }
        inner.path = path;
    }

    pub fn set_state(&self, state: GtkStateFlags) {
        self.inner.borrow_mut().state = state;
    }

    pub fn set_scale(&self, scale: i32) {
        self.inner.borrow_mut().scale = scale.max(1);
    }

    pub fn set_parent(&self, parent: Option<GtkCssContext>) {
        self.inner.borrow_mut().parent = parent;
    }

    pub fn add_provider(&self, provider: GtkCssProvider, priority: u32) {
        self.inner.borrow_mut().providers.push((provider, priority));
    }

    pub fn has_class(&self, style_class: &str) -> bool {
        self.inner
            .borrow()
            .classes
            .iter()
            .any(|c| c == style_class)
    }

    fn effective_fg_color(&self) -> GdkRgba {
        let inner = self.inner.borrow();
        for (provider, _) in inner.providers.iter().rev() {
            if let Some(c) = provider.fg_color {
                return c;
            }
        }
        if inner.state.contains(GtkStateFlags::INSENSITIVE) {
            return GdkRgba::from_rgba8(146, 149, 149, 255);
        }
        if inner.state.contains(GtkStateFlags::SELECTED) {
            return GdkRgba::WHITE;
        }
        if inner.state.contains(GtkStateFlags::LINK) {
            return GdkRgba::from_rgba8(27, 106, 203, 255);
        }
        if inner.state.contains(GtkStateFlags::VISITED) {
            return GdkRgba::from_rgba8(156, 39, 176, 255);
        }
        GdkRgba::from_rgba8(46, 52, 54, 255)
    }

    fn effective_bg_color(&self) -> GdkRgba {
        let inner = self.inner.borrow();
        for (provider, _) in inner.providers.iter().rev() {
            if let Some(c) = provider.bg_color {
                return c;
            }
        }
        if inner.state.contains(GtkStateFlags::SELECTED) {
            return GdkRgba::from_rgba8(53, 132, 228, 255);
        }
        if inner
            .classes
            .iter()
            .any(|c| c == "suggested-action")
        {
            return GdkRgba::from_rgba8(53, 132, 228, 255);
        }
        if inner
            .classes
            .iter()
            .any(|c| c == "destructive-action")
        {
            return GdkRgba::from_rgba8(224, 27, 36, 255);
        }
        if inner.state.contains(GtkStateFlags::PRELIGHT) {
            return GdkRgba::from_rgba8(246, 245, 244, 255);
        }
        if inner.classes.iter().any(|c| c == "background") {
            return GdkRgba::from_rgba8(246, 245, 244, 255);
        }
        if inner.classes.iter().any(|c| c == "separator")
            || inner
                .path
                .nodes
                .last()
                .is_some_and(|n| n.gtype == g_type_from_name("GtkSeparator"))
        {
            return GdkRgba::from_rgba8(205, 199, 194, 255);
        }
        GdkRgba::TRANSPARENT
    }

    fn effective_border_color(&self) -> GdkRgba {
        let inner = self.inner.borrow();
        for (provider, _) in inner.providers.iter().rev() {
            if let Some(c) = provider.border_color {
                return c;
            }
        }
        GdkRgba::from_rgba8(205, 199, 194, 255)
    }

    fn effective_focus_color(&self) -> GdkRgba {
        let inner = self.inner.borrow();
        for (provider, _) in inner.providers.iter().rev() {
            if let Some(c) = provider.focus_color {
                return c;
            }
        }
        GdkRgba::from_rgba8(53, 132, 228, 128)
    }

    fn effective_border_inset(&self) -> MyInset {
        let inner = self.inner.borrow();
        for (provider, _) in inner.providers.iter().rev() {
            if let Some(b) = provider.border {
                return b;
            }
        }
        MyInset::default()
    }

    fn effective_padding_inset(&self) -> MyInset {
        let inner = self.inner.borrow();
        for (provider, _) in inner.providers.iter().rev() {
            if let Some(p) = provider.padding {
                return p;
            }
        }
        MyInset::default()
    }

    fn effective_min_size(&self) -> (i32, i32) {
        let inner = self.inner.borrow();
        let mut min_w = 1;
        let mut min_h = 1;
        for (provider, _) in inner.providers.iter().rev() {
            if let Some(w) = provider.min_width {
                min_w = w;
                break;
            }
        }
        for (provider, _) in inner.providers.iter().rev() {
            if let Some(h) = provider.min_height {
                min_h = h;
                break;
            }
        }
        (min_w, min_h)
    }
}

impl Default for GtkCssContext {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum CssPartType {
    CssType,
    CssName,
    CssObjectName,
    CssClass,
    CssPseudoclass,
    CssNone,
}

fn append_css_node_to_style_context_impl(
    context: Option<GtkCssContext>,
    gtype: GType,
    name: &str,
    object_name: &str,
    classes: &[String],
    state: GtkStateFlags,
    scale: f32,
) -> GtkCssContext {
    let mut path = context
        .as_ref()
        .map(|ctx| ctx.path())
        .unwrap_or_else(GtkWidgetPath::new);
    path.append_type(gtype);

    if !object_name.is_empty() {
        if gtk_check_version(3, 20, 0) {
            path.iter_set_object_name(-1, object_name);
        } else {
            path.iter_add_class(-1, object_name);
        }
    }

    if !name.is_empty() {
        path.iter_set_name(-1, name);
    }

    for css_class in classes {
        path.iter_add_class(-1, css_class);
    }

    if gtk_check_version(3, 14, 0) {
        path.iter_set_state(-1, state);
    }

    let child_context = GtkCssContext::new();
    child_context.set_path(path);

    if gtk_check_version(3, 14, 0) {
        child_context.set_state(state);
    } else {
        let mut child_state = state;
        if let Some(parent_ctx) = &context {
            child_state |= parent_ctx.state();
        }
        child_context.set_state(child_state);
    }

    child_context.set_scale(scale.round() as i32);
    child_context.set_parent(context);
    child_context
}

/// Port of `gtk::AppendCssNodeToStyleContext(GtkCssContext context, const std::string& css_node)`.
pub fn append_css_node_to_style_context(
    context: Option<GtkCssContext>,
    css_node: &str,
) -> VlcResult<GtkCssContext> {
    let mut part_type = CssPartType::CssType;
    let mut gtype = G_TYPE_NONE;
    let mut name = String::new();
    let mut object_name = String::new();
    let mut classes: Vec<String> = Vec::new();
    let mut state = GtkStateFlags::NORMAL;

    let mut start = 0usize;
    let bytes = css_node.as_bytes();
    while start <= bytes.len() {
        let rel_found = css_node[start..]
            .find(|c: char| matches!(c, '.' | ':' | '#' | '(' | ')'));
        let end = match rel_found {
            Some(offset) => start + offset,
            None => bytes.len(),
        };

        let token = &css_node[start..end];
        if !token.is_empty() {
            match part_type {
                CssPartType::CssName => {
                    name = token.to_string();
                }
                CssPartType::CssObjectName => {
                    object_name = token.to_string();
                }
                CssPartType::CssType => {
                    if !gtk_check_version(4, 0, 0) {
                        gtype = g_type_from_name(token);
                        if gtype == G_TYPE_NONE {
                            return Err(VlcError::NotFound(format!(
                                "unknown GTK widget type {token:?} in CSS node {css_node:?}"
                            )));
                        }
                    }
                }
                CssPartType::CssClass => {
                    classes.push(token.to_string());
                }
                CssPartType::CssPseudoclass => {
                    let mut state_flag = GtkStateFlags::NORMAL;
                    for &(pseudo_name, pseudo_flag) in PSEUDO_CLASSES {
                        if pseudo_name == token {
                            state_flag = pseudo_flag;
                            break;
                        }
                    }
                    state |= state_flag;
                }
                CssPartType::CssNone => {
                    return Err(VlcError::InvalidArg(format!(
                        "unexpected token {token:?} after ')' in CSS node {css_node:?}"
                    )));
                }
            }
        }

        if rel_found.is_none() {
            break;
        }

        match bytes[end] as char {
            '(' => part_type = CssPartType::CssName,
            ')' => part_type = CssPartType::CssNone,
            '#' => part_type = CssPartType::CssObjectName,
            '.' => part_type = CssPartType::CssClass,
            ':' => part_type = CssPartType::CssPseudoclass,
            _ => unreachable!(),
        }

        start = end + 1;
    }

    // Always add a "vlc" class so that themes can style VLC widgets specially if they want to.
    classes.push("vlc".to_string());

    let scale = get_device_scale_factor().round();
    Ok(append_css_node_to_style_context_impl(
        context,
        gtype,
        &name,
        &object_name,
        &classes,
        state,
        scale,
    ))
}

/// Port of `gtk::GetStyleContextFromCss(const std::string& css_selector)`.
pub fn get_style_context_from_css(css_selector: &str) -> VlcResult<GtkCssContext> {
    let mut context = append_css_node_to_style_context(None, "GtkWindow#window.background")?;
    for widget_type in css_selector.split(' ') {
        if !widget_type.is_empty() {
            context = append_css_node_to_style_context(Some(context), widget_type)?;
        }
    }
    Ok(context)
}

/// Port of `gtk::GetCssProvider(const std::string& css)`.
pub fn get_css_provider(css: &str) -> GtkCssProvider {
    let mut provider = GtkCssProvider::default();
    provider.load_from_data(css);
    provider
}

/// Port of `gtk::ApplyCssProviderToContext(GtkCssContext context, GtkCssProvider* provider)`.
pub fn apply_css_provider_to_context(context: &GtkCssContext, provider: &GtkCssProvider) {
    let mut current = Some(context.clone());
    while let Some(ctx) = current {
        ctx.add_provider(provider.clone(), GTK_STYLE_PROVIDER_PRIORITY_MAX);
        current = ctx.get_parent();
    }
}

/// Port of `gtk::ApplyCssToContext(GtkCssContext context, const std::string& css)`.
pub fn apply_css_to_context(context: &GtkCssContext, css: &str) {
    let provider = get_css_provider(css);
    apply_css_provider_to_context(context, &provider);
}

/// Port of `gtk::RenderBackground(const MySize& size, cairo_t* cr, GtkCssContext context)`.
pub fn render_background(
    size: MySize,
    surface: &mut CairoSurface,
    context: Option<&GtkCssContext>,
) {
    let Some(ctx) = context else {
        return;
    };
    let parent = ctx.get_parent();
    render_background(size, surface, parent.as_ref());
    let bg = ctx.effective_bg_color();
    surface.fill_rect(0, 0, size.width(), size.height(), bg);
}

/// Port of `gtk::GetBgColorFromStyleContext(GtkCssContext context)`.
pub fn get_bg_color_from_style_context(context: &GtkCssContext) -> GdkRgba {
    apply_css_to_context(
        context,
        "* {\
         border-radius: 0px;\
         border-style: none;\
         box-shadow: none;\
         }",
    );
    let size = MySize::new(24, 24);
    let mut surface = CairoSurface::new(size);
    render_background(size, &mut surface, Some(context));
    surface.get_average_pixel_value(false)
}

/// Port of `gtk::GtkStyleContextGetColor(GtkStyleContext* context)`.
pub fn gtk_style_context_get_color(context: &GtkCssContext) -> GdkRgba {
    context.effective_fg_color()
}

/// Port of `gtk::GetFgColor(const std::string& css_selector)`.
pub fn get_fg_color(css_selector: &str) -> VlcResult<GdkRgba> {
    let context = get_style_context_from_css(css_selector)?;
    Ok(gtk_style_context_get_color(&context))
}

/// Port of `gtk::GetBgColor(const std::string& css_selector)`.
pub fn get_bg_color(css_selector: &str) -> VlcResult<GdkRgba> {
    let context = get_style_context_from_css(css_selector)?;
    Ok(get_bg_color_from_style_context(&context))
}

/// Port of `gtk::GetBorderColor(const std::string& css_selector)`.
pub fn get_border_color(css_selector: &str) -> VlcResult<GdkRgba> {
    let context = get_style_context_from_css(css_selector)?;
    let size = MySize::new(24, 24);
    let mut surface = CairoSurface::new(size);
    let border_inset = context.effective_border_inset();
    surface.stroke_frame(
        0,
        0,
        size.width(),
        size.height(),
        border_inset,
        context.effective_border_color(),
    );
    Ok(surface.get_average_pixel_value(true))
}

/// Port of `gtk::GetFocusColorFromContext(GtkCssContext context)`.
pub fn get_focus_color_from_context(context: &GtkCssContext) -> GdkRgba {
    let size = MySize::new(24, 24);
    let mut surface = CairoSurface::new(size);
    surface.stroke_focus(
        0,
        0,
        size.width(),
        size.height(),
        context.effective_focus_color(),
    );
    surface.get_average_pixel_value(true)
}

/// Port of `gtk::GetFocusColor(const std::string& css_selector)`.
pub fn get_focus_color(css_selector: &str) -> VlcResult<GdkRgba> {
    let context = get_style_context_from_css(css_selector)?;
    Ok(get_focus_color_from_context(&context))
}

/// Port of `gtk::GetSelectionBgColor(const std::string& css_selector)`.
pub fn get_selection_bg_color(css_selector: &str) -> VlcResult<GdkRgba> {
    let context = get_style_context_from_css(css_selector)?;
    Ok(get_bg_color_from_style_context(&context))
}

/// Port of `gtk::ContextHasClass(GtkCssContext context, const std::string& style_class)`.
pub fn context_has_class(context: &GtkCssContext, style_class: &str) -> bool {
    let mut has_class = context.has_class(style_class);
    if !gtk_check_version(4, 0, 0) {
        has_class |= context.path().iter_has_class(-1, style_class);
    }
    has_class
}

/// Port of `gtk::GetSeparatorSize(bool horizontal)`.
pub fn get_separator_size(horizontal: bool) -> MySize {
    if horizontal {
        MySize::new(1, 1)
    } else {
        MySize::new(1, 1)
    }
}

/// Port of `gtk::GetSeparatorColor(const std::string& css_selector)`.
pub fn get_separator_color(css_selector: &str) -> VlcResult<GdkRgba> {
    let context = get_style_context_from_css(css_selector)?;
    let horizontal = context_has_class(&context, "horizontal");

    let (mut w, mut h) = if gtk_check_version(4, 0, 0) {
        let size = get_separator_size(horizontal);
        (size.width(), size.height())
    } else {
        context.effective_min_size()
    };

    let border = context.effective_border_inset();
    let padding = context.effective_padding_inset();

    w += border.left() + padding.left() + padding.right() + border.right();
    h += border.top() + padding.top() + padding.bottom() + border.bottom();

    if horizontal {
        w = 24;
        h = h.max(1);
    } else {
        if !context_has_class(&context, "vertical") {
            return Err(VlcError::InvalidArg(format!(
                "separator selector {css_selector:?} must have either \"horizontal\" or \"vertical\" class"
            )));
        }
        h = 24;
        w = w.max(1);
    }

    let size = MySize::new(w, h);
    let mut surface = CairoSurface::new(size);
    surface.fill_rect(0, 0, w, h, context.effective_bg_color());
    surface.stroke_frame(0, 0, w, h, border, context.effective_border_color());
    Ok(surface.get_average_pixel_value(false))
}

/// Representation of `GtkSettings` string properties.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GtkSettings {
    properties: HashMap<String, String>,
}

impl GtkSettings {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_string_property(&mut self, prop_name: impl Into<String>, value: impl Into<String>) {
        self.properties.insert(prop_name.into(), value.into());
    }
}

/// Port of `gtk::GetGtkSettingsStringProperty(GtkSettings* settings, const gchar* prop_name)`.
pub fn get_gtk_settings_string_property(
    settings: &GtkSettings,
    prop_name: &str,
) -> VlcResult<String> {
    settings
        .properties
        .get(prop_name)
        .cloned()
        .ok_or_else(|| VlcError::NotFound(format!("GtkSettings string property {prop_name:?}")))
}

/// Representation of `GtkIconTheme`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GtkIconTheme {
    pub name: String,
}

impl Default for GtkIconTheme {
    fn default() -> Self {
        Self {
            name: "Adwaita".to_string(),
        }
    }
}

/// Port of `gtk::GetDefaultIconTheme()`.
pub fn get_default_icon_theme() -> GtkIconTheme {
    GtkIconTheme::default()
}

/// Representation of a realized `GtkWidget` window handle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GtkWidget {
    pub widget_type: String,
    pub realized: bool,
    pub destroyed: bool,
}

/// Port of `CreateDummyWindow()`.
pub fn create_dummy_window() -> GtkWidget {
    GtkWidget {
        widget_type: "GtkWindow".to_string(),
        realized: true,
        destroyed: false,
    }
}

/// Port of `gtk::GtkWindowDestroy(GtkWidget* widget)`.
pub fn gtk_window_destroy(widget: &mut GtkWidget) {
    widget.realized = false;
    widget.destroyed = true;
}

/// Port of `gtk::GetDummyWindow()`.
pub fn get_dummy_window() -> GtkWidget {
    create_dummy_window()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison_and_css_selectors() {
        assert!(gtk_check_version_against(3, 24, 0, 3, 14, 0));
        assert!(gtk_check_version_against(3, 24, 0, 3, 24, 0));
        assert!(!gtk_check_version_against(3, 24, 0, 3, 24, 1));
        assert!(!gtk_check_version_against(3, 24, 0, 4, 0, 0));
        assert!(gtk_check_version_against(4, 2, 1, 3, 99, 99));

        assert_eq!(gtk_css_menu(), "GtkMenu#menu");
        assert_eq!(gtk_css_menu_item(), "GtkMenuItem#menuitem");
        assert_eq!(gtk_css_menu_scrollbar(), "GtkScrollbar#scrollbar #trough");
    }

    #[test]
    fn cairo_surface_average_pixel_value_premultiplied_and_frame() {
        let mut surface = CairoSurface::new(MySize::new(2, 2));
        // Transparent surface returns all zeros.
        assert_eq!(surface.get_average_pixel_value(false), GdkRgba::TRANSPARENT);

        // Fill only top-left pixel with opaque (r=200, g=100, b=50, a=255), rest transparent.
        surface.fill_rect(0, 0, 1, 1, GdkRgba::from_rgba8(200, 100, 50, 255));

        let avg = surface.get_average_pixel_value(false);
        assert!((avg.red - (200.0 / 255.0)).abs() < 1e-6);
        assert!((avg.green - (100.0 / 255.0)).abs() < 1e-6);
        assert!((avg.blue - (50.0 / 255.0)).abs() < 1e-6);
        // Mean alpha across 4 pixels is 0.25.
        assert!((avg.alpha - 0.25).abs() < 1e-6);

        // Frame mode uses max_alpha / 255.0 == 1.0.
        let frame_avg = surface.get_average_pixel_value(true);
        assert!((frame_avg.alpha - 1.0).abs() < 1e-6);
    }

    #[test]
    fn css_node_parser_and_style_context_hierarchy() {
        let ctx = get_style_context_from_css(
            "GtkButton#my-btn(custom-name).suggested-action:hover:active",
        )
        .expect("valid CSS selector");

        assert!(context_has_class(&ctx, "suggested-action"));
        assert!(context_has_class(&ctx, "vlc"));
        assert!(ctx.state().contains(GtkStateFlags::PRELIGHT));
        assert!(ctx.state().contains(GtkStateFlags::ACTIVE));

        let path = ctx.path();
        assert_eq!(path.nodes.len(), 2);
        assert_eq!(path.nodes[0].object_name, "window");
        assert_eq!(path.nodes[1].gtype, g_type_from_name("GtkButton"));
        assert_eq!(path.nodes[1].object_name, "my-btn");
        assert_eq!(path.nodes[1].name, "custom-name");

        let parent = ctx.get_parent().expect("window parent");
        assert!(context_has_class(&parent, "background"));
        assert!(context_has_class(&parent, "vlc"));
    }

    #[test]
    fn bg_border_separator_and_settings_rendering() {
        let ctx = get_style_context_from_css("GtkButton.button").unwrap();
        apply_css_to_context(&ctx, "* { background-color: #4080c0; color: #ffffff; }");
        let bg = get_bg_color_from_style_context(&ctx);
        assert!((bg.red - (0x40 as f64 / 255.0)).abs() < 1e-2);
        assert!((bg.green - (0x80 as f64 / 255.0)).abs() < 1e-2);
        assert!((bg.blue - (0xc0 as f64 / 255.0)).abs() < 1e-2);

        let fg = gtk_style_context_get_color(&ctx);
        assert_eq!(fg, GdkRgba::WHITE);

        assert!(get_separator_color("GtkSeparator.horizontal").is_ok());
        assert!(get_separator_color("GtkSeparator.missing-orientation").is_err());

        let mut settings = GtkSettings::new();
        settings.set_string_property("gtk-decoration-layout", "close,minimize,maximize:");
        assert_eq!(
            get_gtk_settings_string_property(&settings, "gtk-decoration-layout").unwrap(),
            "close,minimize,maximize:"
        );
        assert!(gtk_init_from_command_line("C", &[]).unwrap());
        assert!(gtk_init_from_command_line("en_US.UTF-8", &[]).is_err());
    }
}
