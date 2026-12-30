//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/qt/style/gtkthemeprovider/nav_button_provider_gtk.cpp`.
//!
//! Upstream provenance:
//! - VLC authors and VideoLAN (GPL-2.0-or-later)
//! - Original code from the Chromium project (Copyright 2017 The Chromium Authors, BSD-style license)
//!
//! This module provides GTK-styled client-side decoration (CSD) navigation button
//! sizing, margin/spacing computation, and ARGB bitmap generation for Qt theme
//! integration without requiring unsafe FFI calls.

use std::collections::BTreeMap;
use std::ops::Neg;

use crate::prelude::*;

/// `gtkheaderbar.c` uses `GTK_ICON_SIZE_MENU`, which is 16px.
pub const K_NAV_BUTTON_ICON_SIZE: i32 = 16;

/// Specified in `GtkHeaderBar` spec.
pub const K_HEADER_SPACING: i32 = 6;

/// FourCC chroma for `VLC_CODEC_ARGB`.
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");

/// Number of CSD button types (`VLC_QT_THEME_BUTTON_TYPE_COUNT`).
pub const VLC_QT_THEME_BUTTON_TYPE_COUNT: usize = 4;

/// Number of CSD button states (`VLC_QT_THEME_BUTTON_STATE_COUNT`).
pub const VLC_QT_THEME_BUTTON_STATE_COUNT: usize = 4;

/// CSD window control button type (`vlc_qt_theme_csd_button_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(u32)]
pub enum VlcQtThemeCsdButtonType {
    Maximize = 0,
    Minimize = 1,
    Restore = 2,
    Close = 3,
}

impl VlcQtThemeCsdButtonType {
    pub const ALL: [Self; VLC_QT_THEME_BUTTON_TYPE_COUNT] = [
        Self::Maximize,
        Self::Minimize,
        Self::Restore,
        Self::Close,
    ];
}

/// CSD window control button interaction state (`vlc_qt_theme_csd_button_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
#[repr(u32)]
pub enum VlcQtThemeCsdButtonState {
    Disabled = 0,
    Hovered = 1,
    Normal = 2,
    Pressed = 3,
}

impl VlcQtThemeCsdButtonState {
    pub const ALL: [Self; VLC_QT_THEME_BUTTON_STATE_COUNT] = [
        Self::Disabled,
        Self::Hovered,
        Self::Normal,
        Self::Pressed,
    ];
}

/// GTK widget/style state bitflags (`GtkStateFlags`).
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

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// GTK icon lookup flags (`GtkIconLookupFlags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct GtkIconLookupFlags(pub u32);

impl GtkIconLookupFlags {
    pub const USE_BUILTIN: Self = Self(1 << 2);
    pub const GENERIC_FALLBACK: Self = Self(1 << 3);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Cairo compositing operator subset used when clearing button surfaces.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CairoOperator {
    Source,
    Over,
}

/// Non-negative 2D size (`gtk::MySize`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MySize {
    width: i32,
    height: i32,
}

impl MySize {
    pub fn new(width: i32, height: i32) -> Self {
        Self {
            width: width.max(0),
            height: height.max(0),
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

/// 2D integer point (`gtk::MyPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MyPoint {
    pub x: i32,
    pub y: i32,
}

impl MyPoint {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

impl Default for MyPoint {
    fn default() -> Self {
        Self { x: -1, y: -1 }
    }
}

/// Edge insets (`gtk::MyInset`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MyInset {
    top: i32,
    left: i32,
    bottom: i32,
    right: i32,
}

impl MyInset {
    pub const fn new(top: i32, left: i32, bottom: i32, right: i32) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }

    pub const fn zero() -> Self {
        Self {
            top: 0,
            left: 0,
            bottom: 0,
            right: 0,
        }
    }

    pub const fn top(&self) -> i32 {
        self.top
    }

    pub const fn left(&self) -> i32 {
        self.left
    }

    pub const fn bottom(&self) -> i32 {
        self.bottom
    }

    pub const fn right(&self) -> i32 {
        self.right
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
            left: -self.left,
            bottom: -self.bottom,
            right: -self.right,
        }
    }
}

impl Neg for &MyInset {
    type Output = MyInset;

    fn neg(self) -> Self::Output {
        MyInset {
            top: -self.top,
            left: -self.left,
            bottom: -self.bottom,
            right: -self.right,
        }
    }
}

/// 2D rectangle (`gtk::MyRect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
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

    pub const fn from_point_size(origin: MyPoint, size: MySize) -> Self {
        Self {
            top: origin.y,
            left: origin.x,
            size,
        }
    }

    pub fn inset(&mut self, inset: &MyInset) {
        self.top += inset.top();
        self.left += inset.left();
        let next_w = self.size.width() - inset.width();
        let next_h = self.size.height() - inset.height();
        self.size.set_width(next_w);
        self.size.set_height(next_h);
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

/// Software RGBA/ARGB pixel buffer mirroring `VLCPicturePtr` (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPicture {
    pub chroma: VlcFourcc,
    pub width: i32,
    pub height: i32,
    pub stride: usize,
    pub pixels: Vec<u8>,
}

impl VlcPicture {
    /// Allocates a zero-initialized picture buffer when dimensions are positive.
    pub fn new(chroma: VlcFourcc, width: i32, height: i32) -> Option<Self> {
        if width <= 0 || height <= 0 {
            return None;
        }
        let w = width as usize;
        let h = height as usize;
        let stride = w.checked_mul(4)?;
        let len = stride.checked_mul(h)?;
        Some(Self {
            chroma,
            width,
            height,
            stride,
            pixels: vec![0u8; len],
        })
    }

    /// Sets a pixel at `(x, y)` in ARGB byte order `[A, R, G, B]`.
    pub fn set_pixel_argb(&mut self, x: i32, y: i32, argb: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let idx = (y as usize) * self.stride + (x as usize) * 4;
        if idx + 4 <= self.pixels.len() {
            self.pixels[idx..idx + 4].copy_from_slice(&argb);
        }
    }

    /// Reads a pixel at `(x, y)` in ARGB byte order `[A, R, G, B]`.
    pub fn pixel_argb(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        let idx = (y as usize) * self.stride + (x as usize) * 4;
        if idx + 4 <= self.pixels.len() {
            Some([
                self.pixels[idx],
                self.pixels[idx + 1],
                self.pixels[idx + 2],
                self.pixels[idx + 3],
            ])
        } else {
            None
        }
    }
}

/// Symbolic icon pixbuf loaded by GTK (`NavButtonIcon` / `GdkPixbuf`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavButtonPixbuf {
    pub width: i32,
    pub height: i32,
    /// Alpha mask values `[0..=255]` of length `width * height`.
    pub alpha_mask: Vec<u8>,
    pub fg_rgb: [u8; 3],
}

impl NavButtonPixbuf {
    pub fn empty() -> Self {
        Self {
            width: 0,
            height: 0,
            alpha_mask: Vec::new(),
            fg_rgb: [0x2e, 0x34, 0x36],
        }
    }
}

/// Wrapper for a loaded navigation button icon (`NavButtonIcon`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NavButtonIcon {
    pub pixbuf: Option<NavButtonPixbuf>,
}

/// CSS style context node representation (`gtk::GtkCssContext`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GtkCssContext {
    pub selector_path: Vec<String>,
    pub state: GtkStateFlags,
    pub applied_css: Vec<String>,
}

impl GtkCssContext {
    pub fn append_node(&self, css_node: &str) -> Self {
        let mut next = self.clone();
        next.selector_path.push(css_node.to_string());
        next
    }

    pub fn last_node(&self) -> &str {
        self.selector_path
            .last()
            .map(String::as_str)
            .unwrap_or("")
    }

    pub fn is_maximized(&self) -> bool {
        self.selector_path
            .iter()
            .any(|node| node.contains(".maximized"))
    }
}

/// Maps a CSD button type to its GTK titlebutton CSS class (`ButtonStyleClassFromButtonType`).
pub fn button_style_class_from_button_type(button_type: VlcQtThemeCsdButtonType) -> &'static str {
    match button_type {
        VlcQtThemeCsdButtonType::Minimize => "minimize",
        VlcQtThemeCsdButtonType::Maximize | VlcQtThemeCsdButtonType::Restore => "maximize",
        VlcQtThemeCsdButtonType::Close => "close",
    }
}

/// Maps a CSD button state to `GtkStateFlags` (`GtkStateFlagsFromButtonState`).
pub fn gtk_state_flags_from_button_state(state: VlcQtThemeCsdButtonState) -> GtkStateFlags {
    match state {
        VlcQtThemeCsdButtonState::Normal => GtkStateFlags::NORMAL,
        VlcQtThemeCsdButtonState::Hovered => GtkStateFlags::PRELIGHT,
        VlcQtThemeCsdButtonState::Pressed => {
            GtkStateFlags::PRELIGHT.union(GtkStateFlags::ACTIVE)
        }
        VlcQtThemeCsdButtonState::Disabled => GtkStateFlags::INSENSITIVE,
    }
}

/// Maps a CSD button type to its standard symbolic freedesktop icon name (`IconNameFromButtonType`).
pub fn icon_name_from_button_type(button_type: VlcQtThemeCsdButtonType) -> &'static str {
    match button_type {
        VlcQtThemeCsdButtonType::Minimize => "window-minimize-symbolic",
        VlcQtThemeCsdButtonType::Maximize => "window-maximize-symbolic",
        VlcQtThemeCsdButtonType::Restore => "window-restore-symbolic",
        VlcQtThemeCsdButtonType::Close => "window-close-symbolic",
    }
}

/// Abstraction over GTK3/Cairo theme querying and software rendering.
pub trait GtkThemeBackend {
    /// Checks whether the simulated/active GTK runtime is at least `major.minor.micro`.
    fn gtk_check_version(&self, major: u32, minor: u32, micro: u32) -> bool;

    /// Returns padding for `context` (`GtkStyleContextGetPadding`).
    fn style_context_get_padding(&self, context: &GtkCssContext) -> MyInset;

    /// Returns border widths for `context` (`GtkStyleContextGetBorder`).
    fn style_context_get_border(&self, context: &GtkCssContext) -> MyInset;

    /// Returns margin for `context` (`GtkStyleContextGetMargin`).
    fn style_context_get_margin(&self, context: &GtkCssContext) -> MyInset;

    /// Returns CSS `min-width` and `min-height` for `context` at its current state (GTK >= 3.20).
    fn style_context_get_min_size(&self, context: &GtkCssContext) -> (i32, i32);

    /// Returns the background image surface size `(width, height)` if a bitmap pattern is set.
    fn style_context_get_background_image_size(&self, context: &GtkCssContext) -> Option<(i32, i32)>;

    /// Applies an inline CSS override to `context` (`ApplyCssToContext`).
    fn apply_css_to_context(&self, context: &mut GtkCssContext, css: &str);

    /// Looks up and loads a symbolic icon at `base_size * scale` (`LoadNavButtonIcon`).
    fn load_symbolic_icon(
        &self,
        icon_name: &str,
        button_context: &GtkCssContext,
        base_size: i32,
        scale: i32,
        flags: GtkIconLookupFlags,
    ) -> NavButtonPixbuf;

    /// Clears the target picture surface with transparent source pixels.
    fn cairo_clear_transparent(&self, picture: &mut VlcPicture);

    /// Renders the GTK button background & frame onto `picture` scaled by `scale`.
    fn gtk_render_background_and_frame(
        &self,
        context: &GtkCssContext,
        picture: &mut VlcPicture,
        scale: f32,
        width: i32,
        height: i32,
    );

    /// Renders the symbolic icon `pixbuf` onto `picture` at `(x, y)` with `pixbuf_extra_scale`.
    fn gtk_render_icon(
        &self,
        context: &GtkCssContext,
        picture: &mut VlcPicture,
        pixbuf: &NavButtonPixbuf,
        pixbuf_extra_scale: f32,
        x: i32,
        y: i32,
    );
}

/// Pure-Rust default GTK3-compatible theme backend used when no external display server is bound.
#[derive(Debug, Clone)]
pub struct DefaultGtkThemeBackend {
    pub gtk_version: (u32, u32, u32),
    pub header_padding: MyInset,
    pub button_margin: MyInset,
    pub button_padding: MyInset,
    pub button_border: MyInset,
    pub button_min_size: (i32, i32),
    pub image_padding: MyInset,
    pub image_border: MyInset,
    pub image_margin: MyInset,
    pub background_image_size: Option<(i32, i32)>,
}

impl Default for DefaultGtkThemeBackend {
    fn default() -> Self {
        Self {
            gtk_version: (3, 24, 38),
            header_padding: MyInset::new(6, 6, 6, 6),
            button_margin: MyInset::new(0, 2, 0, 2),
            button_padding: MyInset::new(4, 4, 4, 4),
            button_border: MyInset::new(1, 1, 1, 1),
            button_min_size: (24, 24),
            image_padding: MyInset::zero(),
            image_border: MyInset::zero(),
            image_margin: MyInset::zero(),
            background_image_size: None,
        }
    }
}

impl GtkThemeBackend for DefaultGtkThemeBackend {
    fn gtk_check_version(&self, major: u32, minor: u32, micro: u32) -> bool {
        self.gtk_version >= (major, minor, micro)
    }

    fn style_context_get_padding(&self, context: &GtkCssContext) -> MyInset {
        let last = context.last_node();
        if last.starts_with("GtkHeaderBar") {
            self.header_padding
        } else if last.starts_with("GtkButton") {
            self.button_padding
        } else if last.starts_with("GtkImage") {
            self.image_padding
        } else {
            MyInset::zero()
        }
    }

    fn style_context_get_border(&self, context: &GtkCssContext) -> MyInset {
        let last = context.last_node();
        if last.starts_with("GtkButton") {
            self.button_border
        } else if last.starts_with("GtkImage") {
            self.image_border
        } else {
            MyInset::zero()
        }
    }

    fn style_context_get_margin(&self, context: &GtkCssContext) -> MyInset {
        let last = context.last_node();
        if last.starts_with("GtkButton") {
            self.button_margin
        } else if last.starts_with("GtkImage") {
            self.image_margin
        } else {
            MyInset::zero()
        }
    }

    fn style_context_get_min_size(&self, context: &GtkCssContext) -> (i32, i32) {
        if context.last_node().starts_with("GtkButton") {
            self.button_min_size
        } else {
            (0, 0)
        }
    }

    fn style_context_get_background_image_size(&self, _context: &GtkCssContext) -> Option<(i32, i32)> {
        self.background_image_size
    }

    fn apply_css_to_context(&self, context: &mut GtkCssContext, css: &str) {
        context.applied_css.push(css.to_string());
    }

    fn load_symbolic_icon(
        &self,
        icon_name: &str,
        button_context: &GtkCssContext,
        base_size: i32,
        scale: i32,
        _flags: GtkIconLookupFlags,
    ) -> NavButtonPixbuf {
        let eff_scale = scale.max(1);
        let size = (base_size.max(1)) * eff_scale;
        let len = (size as usize).saturating_mul(size as usize);
        let mut alpha_mask = vec![0u8; len];

        let s = size;
        let pad = (s / 4).max(1);
        let stroke = eff_scale.max(1);

        let mut set_alpha = |x: i32, y: i32, a: u8| {
            if x >= 0 && y >= 0 && x < s && y < s {
                alpha_mask[(y as usize) * (s as usize) + (x as usize)] = a;
            }
        };

        if icon_name.contains("minimize") {
            let y0 = s - pad - stroke;
            for y in y0..y0 + stroke {
                for x in pad..(s - pad) {
                    set_alpha(x, y, 255);
                }
            }
        } else if icon_name.contains("maximize") || icon_name.contains("restore") {
            for y in pad..(s - pad) {
                for x in pad..(s - pad) {
                    let on_edge = x < pad + stroke
                        || x >= s - pad - stroke
                        || y < pad + stroke
                        || y >= s - pad - stroke;
                    if on_edge {
                        set_alpha(x, y, 255);
                    }
                }
            }
        } else if icon_name.contains("close") {
            for y in pad..(s - pad) {
                for x in pad..(s - pad) {
                    let d1 = (x - y).abs();
                    let d2 = ((s - 1 - x) - y).abs();
                    if d1 < stroke || d2 < stroke {
                        set_alpha(x, y, 255);
                    }
                }
            }
        }

        let fg_rgb = if button_context.state.contains(GtkStateFlags::INSENSITIVE)
            || button_context.state.contains(GtkStateFlags::BACKDROP)
        {
            [0x88, 0x8a, 0x85]
        } else if button_context
            .selector_path
            .iter()
            .any(|n| n.ends_with(".close"))
            && button_context.state.contains(GtkStateFlags::PRELIGHT)
        {
            [0xff, 0xff, 0xff]
        } else {
            [0x2e, 0x34, 0x36]
        };

        NavButtonPixbuf {
            width: size,
            height: size,
            alpha_mask,
            fg_rgb,
        }
    }

    fn cairo_clear_transparent(&self, picture: &mut VlcPicture) {
        picture.pixels.fill(0);
    }

    fn gtk_render_background_and_frame(
        &self,
        context: &GtkCssContext,
        picture: &mut VlcPicture,
        scale: f32,
        width: i32,
        height: i32,
    ) {
        let w = ((width as f32) * scale).round() as i32;
        let h = ((height as f32) * scale).round() as i32;
        if w <= 0 || h <= 0 {
            return;
        }
        let is_close = context.selector_path.iter().any(|n| n.ends_with(".close"));
        let bg = if context.state.contains(GtkStateFlags::ACTIVE) {
            if is_close {
                [230, 180, 40, 40]
            } else {
                [220, 190, 190, 190]
            }
        } else if context.state.contains(GtkStateFlags::PRELIGHT) {
            if is_close {
                [230, 224, 27, 36]
            } else {
                [200, 215, 215, 215]
            }
        } else if context.state.contains(GtkStateFlags::INSENSITIVE) {
            [90, 210, 210, 210]
        } else {
            [160, 232, 232, 232]
        };

        let border = [200, 160, 160, 160];
        for y in 0..h.min(picture.height) {
            for x in 0..w.min(picture.width) {
                let is_border = x == 0 || y == 0 || x == w - 1 || y == h - 1;
                picture.set_pixel_argb(x, y, if is_border { border } else { bg });
            }
        }
    }

    fn gtk_render_icon(
        &self,
        _context: &GtkCssContext,
        picture: &mut VlcPicture,
        pixbuf: &NavButtonPixbuf,
        pixbuf_extra_scale: f32,
        x_pos: i32,
        y_pos: i32,
    ) {
        if pixbuf.width <= 0 || pixbuf.height <= 0 || pixbuf_extra_scale <= 0.0 {
            return;
        }
        let dst_w = ((pixbuf.width as f32) * pixbuf_extra_scale).round().max(1.0) as i32;
        let dst_h = ((pixbuf.height as f32) * pixbuf_extra_scale).round().max(1.0) as i32;
        let dst_x0 = ((x_pos as f32) * pixbuf_extra_scale).round() as i32;
        let dst_y0 = ((y_pos as f32) * pixbuf_extra_scale).round() as i32;

        for dy in 0..dst_h {
            let sy = ((dy as f32) / pixbuf_extra_scale).floor() as i32;
            if sy < 0 || sy >= pixbuf.height {
                continue;
            }
            for dx in 0..dst_w {
                let sx = ((dx as f32) / pixbuf_extra_scale).floor() as i32;
                if sx < 0 || sx >= pixbuf.width {
                    continue;
                }
                let idx = (sy as usize) * (pixbuf.width as usize) + (sx as usize);
                let alpha = pixbuf.alpha_mask.get(idx).copied().unwrap_or(0);
                if alpha == 0 {
                    continue;
                }
                let px = dst_x0 + dx;
                let py = dst_y0 + dy;
                if let Some(bg) = picture.pixel_argb(px, py) {
                    let a = alpha as u16;
                    let inv_a = 255 - a;
                    let out_a = ((a + (bg[0] as u16 * inv_a) / 255).min(255)) as u8;
                    let out_r = (((pixbuf.fg_rgb[0] as u16 * a + bg[1] as u16 * inv_a) / 255).min(255)) as u8;
                    let out_g = (((pixbuf.fg_rgb[1] as u16 * a + bg[2] as u16 * inv_a) / 255).min(255)) as u8;
                    let out_b = (((pixbuf.fg_rgb[2] as u16 * a + bg[3] as u16 * inv_a) / 255).min(255)) as u8;
                    picture.set_pixel_argb(px, py, [out_a, out_r, out_g, out_b]);
                }
            }
        }
    }
}

/// Loads a navigation button icon for `button_type` at integer `scale` (`LoadNavButtonIcon`).
pub fn load_nav_button_icon(
    backend: &dyn GtkThemeBackend,
    button_type: VlcQtThemeCsdButtonType,
    button_context: &GtkCssContext,
    scale: i32,
    icon: Option<&mut NavButtonIcon>,
) -> MySize {
    let icon_name = icon_name_from_button_type(button_type);
    let flags = GtkIconLookupFlags::USE_BUILTIN.union(GtkIconLookupFlags::GENERIC_FALLBACK);
    let icon_pixbuf = backend.load_symbolic_icon(
        icon_name,
        button_context,
        K_NAV_BUTTON_ICON_SIZE,
        scale,
        flags,
    );
    let size = MySize::new(icon_pixbuf.width, icon_pixbuf.height);
    if let Some(out) = icon {
        out.pixbuf = Some(icon_pixbuf);
    }
    size
}

/// Computes the minimum size of a GTK widget wrapping `content_size` (`GetMinimumWidgetSize`).
pub fn get_minimum_widget_size(
    backend: &dyn GtkThemeBackend,
    content_size: MySize,
    content_context: Option<&GtkCssContext>,
    widget_context: &GtkCssContext,
) -> MySize {
    let mut widget_rect = MyRect::from_point_size(MyPoint::new(0, 0), content_size);
    if let Some(ctx) = content_context {
        let margin = backend.style_context_get_margin(ctx);
        widget_rect.inset(&(-margin));
    }

    // On GTK3 (>= 3.20 and < 4), query min-width / min-height directly from CSS.
    if backend.gtk_check_version(3, 20, 0) && !backend.gtk_check_version(4, 0, 0) {
        let (min_width, min_height) = backend.style_context_get_min_size(widget_context);
        widget_rect.set_width(widget_rect.width().max(min_width));
        widget_rect.set_height(widget_rect.height().max(min_height));
    }

    let padding = backend.style_context_get_padding(widget_context);
    widget_rect.inset(&(-padding));
    let border = backend.style_context_get_border(widget_context);
    widget_rect.inset(&(-border));

    widget_rect.size()
}

/// Builds a CSS context for the CSD `GtkHeaderBar` (`CreateHeaderContext`).
pub fn create_header_context(maximized: bool) -> GtkCssContext {
    let mut window_selector = String::from("GtkWindow#window.background.csd");
    if maximized {
        window_selector.push_str(".maximized");
    }
    GtkCssContext::default()
        .append_node(&window_selector)
        .append_node("GtkHeaderBar#headerbar.header-bar.titlebar")
}

/// Builds a CSS context for `#windowcontrols` inside the header bar (`CreateWindowControlsContext`).
pub fn create_window_controls_context(maximized: bool) -> GtkCssContext {
    create_header_context(maximized).append_node("#windowcontrols")
}

/// Calculates the unscaled size and margin for a single CSD button (`CalculateUnscaledButtonSize`).
pub fn calculate_unscaled_button_size(
    backend: &dyn GtkThemeBackend,
    button_type: VlcQtThemeCsdButtonType,
    maximized: bool,
) -> (MySize, MyInset) {
    let button_context = create_window_controls_context(maximized).append_node(&format!(
        "GtkButton#button.titlebutton.{}",
        button_style_class_from_button_type(button_type)
    ));

    let icon_size = load_nav_button_icon(backend, button_type, &button_context, 1, None);

    let image_context = button_context.append_node("GtkImage#image");
    let image_size = get_minimum_widget_size(backend, icon_size, None, &image_context);
    let button_size =
        get_minimum_widget_size(backend, image_size, Some(&image_context), &button_context);
    let button_margin = backend.style_context_get_margin(&button_context);

    (button_size, button_margin)
}

/// Renders a single CSD navigation button image at an arbitrary fractional scale (`NavButtonImageSource`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct NavButtonImageSource {
    button_type: VlcQtThemeCsdButtonType,
    state: VlcQtThemeCsdButtonState,
    maximized: bool,
    active: bool,
    button_size: MySize,
}

impl NavButtonImageSource {
    pub const fn new(
        button_type: VlcQtThemeCsdButtonType,
        state: VlcQtThemeCsdButtonState,
        maximized: bool,
        active: bool,
        button_size: MySize,
    ) -> Self {
        Self {
            button_type,
            state,
            maximized,
            active,
            button_size,
        }
    }

    pub const fn has_representation_at_all_scales(&self) -> bool {
        true
    }

    /// Renders the button image at `scale` (`NavButtonImageSource::GetImageForScale`).
    pub fn get_image_for_scale(
        &self,
        backend: &dyn GtkThemeBackend,
        scale: f32,
    ) -> Option<VlcPicture> {
        let mut ctx = self.build_button_context(backend);
        self.render_with_context(backend, &mut ctx, scale)
    }

    fn build_button_context(&self, _backend: &dyn GtkThemeBackend) -> GtkCssContext {
        let mut button_context = create_window_controls_context(self.maximized).append_node(
            &format!(
                "GtkButton#button.titlebutton.{}",
                button_style_class_from_button_type(self.button_type)
            ),
        );

        let mut button_state = gtk_state_flags_from_button_state(self.state);
        if !self.active {
            button_state = button_state.union(GtkStateFlags::BACKDROP);
        }
        button_context.state = button_state;
        button_context
    }

    fn render_with_context(
        &self,
        backend: &dyn GtkThemeBackend,
        button_context: &mut GtkCssContext,
        scale: f32,
    ) -> Option<VlcPicture> {
        if self.button_size.is_empty() || scale <= 0.0 {
            return None;
        }

        if let Some((bg_width, bg_height)) = backend.style_context_get_background_image_size(button_context) {
            if bg_width > self.button_size.width() || bg_height > self.button_size.height() {
                backend.apply_css_to_context(
                    button_context,
                    ".titlebutton { background-size: contain; }",
                );
            }
        }

        let pixbuf_scale = if scale == (scale as i32) as f32 {
            (scale as i32).max(1)
        } else {
            ((scale as i32) + 1).max(1)
        };

        let icon_context = button_context.append_node("GtkImage#image");
        let mut icon = NavButtonIcon::default();
        let icon_size = load_nav_button_icon(
            backend,
            self.button_type,
            &icon_context,
            pixbuf_scale,
            Some(&mut icon),
        );

        let target_w = (scale * self.button_size.width() as f32) as i32;
        let target_h = (scale * self.button_size.height() as f32) as i32;
        let mut bitmap = VlcPicture::new(VLC_CODEC_ARGB, target_w, target_h)?;

        backend.cairo_clear_transparent(&mut bitmap);

        if backend.gtk_check_version(3, 11, 3)
            || button_context
                .state
                .intersects(GtkStateFlags::PRELIGHT.union(GtkStateFlags::ACTIVE))
        {
            backend.gtk_render_background_and_frame(
                button_context,
                &mut bitmap,
                scale,
                self.button_size.width(),
                self.button_size.height(),
            );
        }

        if let Some(ref pixbuf) = icon.pixbuf {
            let pixbuf_extra_scale = scale / (pixbuf_scale as f32);
            let icon_x = (pixbuf_scale * self.button_size.width() - icon_size.width()) / 2;
            let icon_y = (pixbuf_scale * self.button_size.height() - icon_size.height()) / 2;
            backend.gtk_render_icon(
                &icon_context,
                &mut bitmap,
                pixbuf,
                pixbuf_extra_scale,
                icon_x,
                icon_y,
            );
        }

        Some(bitmap)
    }
}

/// Provides GTK-themed CSD window button bitmaps and layout spacing (`gtk::NavButtonProviderGtk`).
#[derive(Debug, Clone, Default)]
pub struct NavButtonProviderGtk {
    button_images: BTreeMap<VlcQtThemeCsdButtonType, BTreeMap<VlcQtThemeCsdButtonState, Option<VlcPicture>>>,
    button_margins: BTreeMap<VlcQtThemeCsdButtonType, MyInset>,
    top_area_spacing: MyInset,
    inter_button_spacing: i32,
}

impl NavButtonProviderGtk {
    pub fn new() -> Self {
        Self::default()
    }

    /// Recomputes layout spacing and re-renders all CSD button images using the default GTK backend.
    pub fn redraw_images(&mut self, top_area_height: i32, maximized: bool, active: bool) {
        let backend = DefaultGtkThemeBackend::default();
        self.redraw_images_with_backend(&backend, top_area_height, maximized, active);
    }

    /// Recomputes layout spacing and re-renders all CSD button images using a custom `GtkThemeBackend`.
    pub fn redraw_images_with_backend(
        &mut self,
        backend: &dyn GtkThemeBackend,
        top_area_height: i32,
        maximized: bool,
        active: bool,
    ) {
        let header_context = create_header_context(maximized);
        let header_padding = backend.style_context_get_padding(&header_context);

        let mut scale: f64 = 1.0;
        let mut button_sizes: BTreeMap<VlcQtThemeCsdButtonType, MySize> = BTreeMap::new();
        let mut button_margins: BTreeMap<VlcQtThemeCsdButtonType, MyInset> = BTreeMap::new();

        let display_types = [
            VlcQtThemeCsdButtonType::Minimize,
            if maximized {
                VlcQtThemeCsdButtonType::Restore
            } else {
                VlcQtThemeCsdButtonType::Maximize
            },
            VlcQtThemeCsdButtonType::Close,
        ];

        for &button_type in &display_types {
            let (bsize, bmargin) = calculate_unscaled_button_size(backend, button_type, maximized);
            let button_unconstrained_height =
                bsize.height() + bmargin.top() + bmargin.bottom();
            let needed_height =
                header_padding.top() + button_unconstrained_height + header_padding.bottom();

            if needed_height > top_area_height && needed_height > 0 {
                scale = scale.min((top_area_height as f64) / (needed_height as f64));
            }

            button_sizes.insert(button_type, bsize);
            button_margins.insert(button_type, bmargin);
        }

        scale = scale.max(0.0);

        self.top_area_spacing = MyInset::new(
            (scale * header_padding.top() as f64).round() as i32,
            (scale * header_padding.left() as f64).round() as i32,
            (scale * header_padding.bottom() as f64).round() as i32,
            (scale * header_padding.right() as f64).round() as i32,
        );
        self.inter_button_spacing = (scale * (K_HEADER_SPACING as f64)).round() as i32;

        self.button_images.clear();
        self.button_margins.clear();

        for &button_type in &display_types {
            let unscaled_size = button_sizes[&button_type];
            let unscaled_margin = button_margins[&button_type];

            let button_height = scale
                * ((unscaled_size.height() + unscaled_margin.top() + unscaled_margin.bottom()) as f64);
            let available_height = (top_area_height as f64)
                - scale * ((header_padding.top() + header_padding.bottom()) as f64);
            let scaled_button_offset = (available_height - button_height) / 2.0;

            let scaled_size = MySize::new(
                (scale * unscaled_size.width() as f64).round() as i32,
                (scale * unscaled_size.height() as f64).round() as i32,
            );
            let scaled_margin = MyInset::new(
                (scale * (header_padding.top() + unscaled_margin.top()) as f64 + scaled_button_offset)
                    .round() as i32,
                (scale * unscaled_margin.left() as f64).round() as i32,
                0,
                (scale * unscaled_margin.right() as f64).round() as i32,
            );

            self.button_margins.insert(button_type, scaled_margin);

            let mut state_map = BTreeMap::new();
            for state in VlcQtThemeCsdButtonState::ALL {
                let source =
                    NavButtonImageSource::new(button_type, state, maximized, active, scaled_size);
                let picture = source.get_image_for_scale(backend, scale as f32);
                state_map.insert(state, picture);
            }
            self.button_images.insert(button_type, state_map);
        }
    }

    /// Returns the rendered image for `(button_type, state)` (`GetImage`).
    pub fn get_image(
        &self,
        button_type: VlcQtThemeCsdButtonType,
        state: VlcQtThemeCsdButtonState,
    ) -> VlcResult<Option<&VlcPicture>> {
        let states = self.button_images.get(&button_type).ok_or_else(|| {
            VlcError::NotFound(format!("button type {:?} not rendered", button_type))
        })?;
        let pic = states.get(&state).ok_or_else(|| {
            VlcError::NotFound(format!(
                "button state {:?} not rendered for {:?}",
                state, button_type
            ))
        })?;
        Ok(pic.as_ref())
    }

    /// Returns the computed margin for `button_type` (`GetNavButtonMargin`).
    pub fn get_nav_button_margin(&self, button_type: VlcQtThemeCsdButtonType) -> VlcResult<MyInset> {
        self.button_margins.get(&button_type).copied().ok_or_else(|| {
            VlcError::NotFound(format!("button margin {:?} not computed", button_type))
        })
    }

    /// Returns the top area header padding (`GetTopAreaSpacing`).
    pub const fn get_top_area_spacing(&self) -> MyInset {
        self.top_area_spacing
    }

    /// Returns the horizontal spacing between navigation buttons (`GetInterNavButtonSpacing`).
    pub const fn get_inter_nav_button_spacing(&self) -> i32 {
        self.inter_button_spacing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_mappings_and_state_flags() {
        assert_eq!(
            button_style_class_from_button_type(VlcQtThemeCsdButtonType::Minimize),
            "minimize"
        );
        assert_eq!(
            button_style_class_from_button_type(VlcQtThemeCsdButtonType::Maximize),
            "maximize"
        );
        assert_eq!(
            button_style_class_from_button_type(VlcQtThemeCsdButtonType::Restore),
            "maximize"
        );
        assert_eq!(
            button_style_class_from_button_type(VlcQtThemeCsdButtonType::Close),
            "close"
        );

        assert_eq!(
            icon_name_from_button_type(VlcQtThemeCsdButtonType::Minimize),
            "window-minimize-symbolic"
        );
        assert_eq!(
            icon_name_from_button_type(VlcQtThemeCsdButtonType::Restore),
            "window-restore-symbolic"
        );

        assert_eq!(
            gtk_state_flags_from_button_state(VlcQtThemeCsdButtonState::Normal),
            GtkStateFlags::NORMAL
        );
        assert_eq!(
            gtk_state_flags_from_button_state(VlcQtThemeCsdButtonState::Hovered),
            GtkStateFlags::PRELIGHT
        );
        assert_eq!(
            gtk_state_flags_from_button_state(VlcQtThemeCsdButtonState::Pressed),
            GtkStateFlags::PRELIGHT.union(GtkStateFlags::ACTIVE)
        );
        assert_eq!(
            gtk_state_flags_from_button_state(VlcQtThemeCsdButtonState::Disabled),
            GtkStateFlags::INSENSITIVE
        );
    }

    #[test]
    fn minimum_widget_size_accounts_for_insets_and_css_min_size() {
        let backend = DefaultGtkThemeBackend {
            button_min_size: (24, 22),
            button_padding: MyInset::new(4, 5, 4, 5),
            button_border: MyInset::new(1, 1, 1, 1),
            image_margin: MyInset::new(2, 3, 2, 3),
            ..DefaultGtkThemeBackend::default()
        };

        let button_ctx = create_window_controls_context(false)
            .append_node("GtkButton#button.titlebutton.close");
        let image_ctx = button_ctx.append_node("GtkImage#image");

        // Content 16x16 + image margin (6w, 4h) => 22x20; clamped to min_size (24, 22);
        // then + button padding (10w, 8h) + border (2w, 2h) => 36x32.
        let min_size = get_minimum_widget_size(
            &backend,
            MySize::new(16, 16),
            Some(&image_ctx),
            &button_ctx,
        );
        assert_eq!(min_size, MySize::new(36, 32));
    }

    #[test]
    fn redraw_images_unscaled_and_downscaled_metrics() {
        let mut provider = NavButtonProviderGtk::new();
        provider.redraw_images(60, false, true);

        assert_eq!(provider.get_top_area_spacing(), MyInset::new(6, 6, 6, 6));
        assert_eq!(provider.get_inter_nav_button_spacing(), K_HEADER_SPACING);
        assert!(provider.get_image(VlcQtThemeCsdButtonType::Maximize, VlcQtThemeCsdButtonState::Normal).unwrap().is_some());
        assert!(provider.get_image(VlcQtThemeCsdButtonType::Restore, VlcQtThemeCsdButtonState::Normal).is_err());

        let pic = provider
            .get_image(VlcQtThemeCsdButtonType::Close, VlcQtThemeCsdButtonState::Hovered)
            .unwrap()
            .expect("close hovered image should be rendered");
        assert_eq!(pic.chroma, VLC_CODEC_ARGB);
        assert_eq!(pic.width, 34);
        assert_eq!(pic.height, 34);

        // Constrain top_area_height to half of needed height (6+34+6 = 46 -> 23 => scale = 0.5).
        provider.redraw_images(23, true, false);
        assert_eq!(provider.get_top_area_spacing(), MyInset::new(3, 3, 3, 3));
        assert_eq!(provider.get_inter_nav_button_spacing(), 3);
        assert!(provider.get_image(VlcQtThemeCsdButtonType::Restore, VlcQtThemeCsdButtonState::Pressed).unwrap().is_some());
        let scaled_margin = provider
            .get_nav_button_margin(VlcQtThemeCsdButtonType::Restore)
            .unwrap();
        assert_eq!(scaled_margin, MyInset::new(3, 1, 0, 1));
    }

    #[test]
    fn background_contain_css_and_backdrop_state_applied() {
        let backend = DefaultGtkThemeBackend {
            background_image_size: Some((64, 64)),
            ..DefaultGtkThemeBackend::default()
        };

        let source = NavButtonImageSource::new(
            VlcQtThemeCsdButtonType::Minimize,
            VlcQtThemeCsdButtonState::Hovered,
            false,
            false,
            MySize::new(24, 24),
        );
        assert!(source.has_representation_at_all_scales());

        let mut ctx = source.build_button_context(&backend);
        assert!(ctx.state.contains(GtkStateFlags::PRELIGHT));
        assert!(ctx.state.contains(GtkStateFlags::BACKDROP));

        let pic = source
            .render_with_context(&backend, &mut ctx, 1.5)
            .expect("fractional scale render should succeed");
        assert_eq!(pic.width, 36);
        assert_eq!(pic.height, 36);
        assert_eq!(
            ctx.applied_css,
            vec![".titlebutton { background-size: contain; }".to_string()]
        );

        let empty_source = NavButtonImageSource::new(
            VlcQtThemeCsdButtonType::Close,
            VlcQtThemeCsdButtonState::Normal,
            false,
            true,
            MySize::new(0, 0),
        );
        assert!(empty_source.get_image_for_scale(&backend, 1.0).is_none());
    }
}
