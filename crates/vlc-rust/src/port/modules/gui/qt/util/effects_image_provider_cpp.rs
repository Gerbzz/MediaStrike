//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/effects_image_provider.cpp`
//! (with its companion interface in `effects_image_provider.hpp` and blur kernel
//! in `fast_gaussian_blur_template.h`).
//!
//! Upstream provenance:
//! - `modules/gui/qt/util/effects_image_provider.cpp`: Copyright (C) 2022 VLC authors and VideoLAN,
//!   licensed under GPL-2.0-or-later (derived in part from Amarok's GPL-2.0-or-later volume slider
//!   gradient).
//! - `modules/gui/qt/util/fast_gaussian_blur_template.h`: Copyright (C) 2017-2022 Basile Fraboni,
//!   Copyright (C) 2014 Ivan Kutskir, MIT license.

use std::collections::BTreeMap;
use std::fmt;

use crate::prelude::{VlcError, VlcResult};

/// Default QML image provider identifier (`EffectsImageProvider::providerId`).
pub const PROVIDER_ID: &str = "effects";

/// Effect kind enumeration matching `Effects::Effect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum EffectKind {
    RectDropShadow = 1,
    RoundedRectDropShadow = 2,
    DoubleRoundedRectDropShadow = 3,
    VolumeSliderGradient = 4,
}

impl EffectKind {
    /// Converts the enum variant to its upstream QMetaEnum key name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RectDropShadow => "RectDropShadow",
            Self::RoundedRectDropShadow => "RoundedRectDropShadow",
            Self::DoubleRoundedRectDropShadow => "DoubleRoundedRectDropShadow",
            Self::VolumeSliderGradient => "VolumeSliderGradient",
        }
    }

    /// Parses an upstream QMetaEnum key name (accepting optional leading `'/'`).
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim_start_matches('/') {
            "RectDropShadow" => Some(Self::RectDropShadow),
            "RoundedRectDropShadow" => Some(Self::RoundedRectDropShadow),
            "DoubleRoundedRectDropShadow" => Some(Self::DoubleRoundedRectDropShadow),
            "VolumeSliderGradient" => Some(Self::VolumeSliderGradient),
            _ => None,
        }
    }
}

impl fmt::Display for EffectKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// 2D integer dimensions mirroring `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

impl Size {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    /// Scales `self` to fit within `target` while preserving aspect ratio
    /// (`Qt::KeepAspectRatio`).
    pub fn scaled_keep_aspect_ratio(self, target: Self) -> Self {
        if self.is_empty() || target.is_empty() {
            return Self::default();
        }
        let lhs = (self.width as u64) * (target.height as u64);
        let rhs = (target.width as u64) * (self.height as u64);
        if lhs > rhs {
            let scaled_h =
                ((target.width as f64) * (self.height as f64) / (self.width as f64)).round();
            Self::new(target.width, (scaled_h as u32).max(1))
        } else {
            let scaled_w =
                ((target.height as f64) * (self.width as f64) / (self.height as f64)).round();
            Self::new((scaled_w as u32).max(1), target.height)
        }
    }
}

/// RGBA8 color mirroring `QColor`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Default for Color {
    fn default() -> Self {
        Self::TRANSPARENT
    }
}

impl Color {
    pub const TRANSPARENT: Self = Self {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
    pub const CYAN: Self = Self {
        r: 0,
        g: 255,
        b: 255,
        a: 255,
    };
    /// Default shadow color in `RectDropShadowEffect`: `QColor(63, 63, 63, 180)`.
    pub const DEFAULT_SHADOW: Self = Self {
        r: 63,
        g: 63,
        b: 63,
        a: 180,
    };

    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Parses Qt-compatible color strings (`#RRGGBB`, `#AARRGGBB`, `#RGB`,
    /// `rgb(r,g,b)`, `rgba(r,g,b,a)`, or common SVG color names).
    pub fn parse(s: &str) -> Option<Self> {
        let trimmed = s.trim();
        if trimmed.is_empty() {
            return None;
        }
        if let Some(hex) = trimmed.strip_prefix('#') {
            return match hex.len() {
                3 => {
                    let r = u8::from_str_radix(&hex[0..1], 16).ok()?;
                    let g = u8::from_str_radix(&hex[1..2], 16).ok()?;
                    let b = u8::from_str_radix(&hex[2..3], 16).ok()?;
                    Some(Self::rgb(r * 17, g * 17, b * 17))
                }
                6 => {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    Some(Self::rgb(r, g, b))
                }
                8 => {
                    // Qt #AARRGGBB convention
                    let a = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let r = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let g = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    let b = u8::from_str_radix(&hex[6..8], 16).ok()?;
                    Some(Self::new(r, g, b, a))
                }
                _ => None,
            };
        }

        let lower = trimmed.to_ascii_lowercase();
        match lower.as_str() {
            "transparent" => return Some(Self::TRANSPARENT),
            "black" => return Some(Self::rgb(0, 0, 0)),
            "white" => return Some(Self::rgb(255, 255, 255)),
            "red" => return Some(Self::rgb(255, 0, 0)),
            "green" => return Some(Self::rgb(0, 128, 0)),
            "blue" => return Some(Self::rgb(0, 0, 255)),
            "cyan" => return Some(Self::CYAN),
            _ => {}
        }

        if let Some(inner) = lower.strip_prefix("rgb(").and_then(|v| v.strip_suffix(')')) {
            let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
            if parts.len() == 3 {
                let r = parts[0].parse::<u8>().ok()?;
                let g = parts[1].parse::<u8>().ok()?;
                let b = parts[2].parse::<u8>().ok()?;
                return Some(Self::rgb(r, g, b));
            }
        }

        if let Some(inner) = lower
            .strip_prefix("rgba(")
            .and_then(|v| v.strip_suffix(')'))
        {
            let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
            if parts.len() == 4 {
                let r = parts[0].parse::<u8>().ok()?;
                let g = parts[1].parse::<u8>().ok()?;
                let b = parts[2].parse::<u8>().ok()?;
                let a = if let Ok(byte_a) = parts[3].parse::<u8>() {
                    byte_a
                } else {
                    let f = parts[3].parse::<f64>().ok()?;
                    (f.clamp(0.0, 1.0) * 255.0).round() as u8
                };
                return Some(Self::new(r, g, b, a));
            }
        }

        None
    }

    /// Formats the color as Qt's `#AARRGGBB` (when translucent) or `#RRGGBB`.
    pub fn to_qt_string(self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.a, self.r, self.g, self.b)
        }
    }

    /// Computes normalized HSV hue in `[0.0, 1.0)` matching `QColor::hueF()`.
    pub fn hue_f(self) -> f64 {
        let r = self.r as f64 / 255.0;
        let g = self.g as f64 / 255.0;
        let b = self.b as f64 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        if delta <= 0.0 {
            return -1.0;
        }
        let mut h = if (max - r).abs() < f64::EPSILON {
            (g - b) / delta
        } else if (max - g).abs() < f64::EPSILON {
            2.0 + (b - r) / delta
        } else {
            4.0 + (r - g) / delta
        };
        h /= 6.0;
        if h < 0.0 {
            h += 1.0;
        }
        h
    }

    /// Constructs an RGBA color from normalized HSV components matching `QColor::fromHsvF()`.
    pub fn from_hsv_f(h: f64, s: f64, v: f64, a: f64) -> Self {
        let s = s.clamp(0.0, 1.0);
        let v = v.clamp(0.0, 1.0);
        let a_u8 = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
        if h < 0.0 || s <= 0.0 {
            let g = (v * 255.0).round() as u8;
            return Self::new(g, g, g, a_u8);
        }
        let h_wrapped = h.rem_euclid(1.0) * 6.0;
        let sector = h_wrapped.floor() as i32;
        let f = h_wrapped - sector as f64;
        let p = v * (1.0 - s);
        let q = v * (1.0 - s * f);
        let t = v * (1.0 - s * (1.0 - f));
        let (rf, gf, bf) = match sector {
            0 => (v, t, p),
            1 => (q, v, p),
            2 => (p, v, t),
            3 => (p, q, v),
            4 => (t, p, v),
            _ => (v, p, q),
        };
        Self::new(
            (rf * 255.0).round() as u8,
            (gf * 255.0).round() as u8,
            (bf * 255.0).round() as u8,
            a_u8,
        )
    }

    /// Applies the volume slider mute desaturation:
    /// `c.setHsvF(c.hueF(), 0.2, 0.5, 1.0)`.
    pub fn desaturated_muted(self) -> Self {
        Self::from_hsv_f(self.hue_f(), 0.2, 0.5, 1.0)
    }

    /// Converts to premultiplied `[r, g, b, a]` bytes.
    pub fn to_premultiplied_rgba(self) -> [u8; 4] {
        if self.a == 255 {
            return [self.r, self.g, self.b, 255];
        }
        if self.a == 0 {
            return [0, 0, 0, 0];
        }
        let alpha = self.a as u16;
        [
            ((self.r as u16 * alpha + 127) / 255) as u8,
            ((self.g as u16 * alpha + 127) / 255) as u8,
            ((self.b as u16 * alpha + 127) / 255) as u8,
            self.a,
        ]
    }
}

/// Premultiplied RGBA8 image buffer mirroring `QImage::Format_ARGB32_Premultiplied`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImageBuffer {
    pub width: u32,
    pub height: u32,
    /// Packed `width * height * 4` premultiplied `[r, g, b, a]` bytes.
    pub data: Vec<u8>,
}

impl ImageBuffer {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn filled(size: Size, color: Color) -> Self {
        if size.is_empty() {
            return Self::empty();
        }
        let pixel = color.to_premultiplied_rgba();
        let count = (size.width as usize) * (size.height as usize);
        let mut data = Vec::with_capacity(count * 4);
        for _ in 0..count {
            data.extend_from_slice(&pixel);
        }
        Self {
            width: size.width,
            height: size.height,
            data,
        }
    }

    pub const fn size(&self) -> Size {
        Size::new(self.width, self.height)
    }

    pub fn is_null(&self) -> bool {
        self.width == 0 || self.height == 0 || self.data.is_empty()
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 4;
        [
            self.data[idx],
            self.data[idx + 1],
            self.data[idx + 2],
            self.data[idx + 3],
        ]
    }

    /// Composites `src` over `self` using Porter-Duff `SourceOver` on premultiplied RGBA.
    pub fn composite_source_over(&mut self, src: &Self) {
        if self.is_null() || src.is_null() || self.size() != src.size() {
            return;
        }
        for (dst_px, src_px) in self.data.chunks_exact_mut(4).zip(src.data.chunks_exact(4)) {
            let sa = src_px[3] as u16;
            if sa == 0 {
                continue;
            }
            if sa == 255 {
                dst_px.copy_from_slice(src_px);
                continue;
            }
            let inv_sa = 255 - sa;
            for ch in 0..4 {
                let blended = src_px[ch] as u16 + ((dst_px[ch] as u16 * inv_sa + 127) / 255);
                dst_px[ch] = blended.min(255) as u8;
            }
        }
    }

    /// Applies a cyan color-key mask (`QColor(0, 255, 255)`, `Qt::MaskInColor`),
    /// clearing pixels whose mask pixel is not cyan.
    pub fn apply_cyan_mask(&mut self, mask: &Self) {
        if self.is_null() || mask.is_null() || self.size() != mask.size() {
            return;
        }
        for (dst_px, mask_px) in self.data.chunks_exact_mut(4).zip(mask.data.chunks_exact(4)) {
            let is_cyan =
                mask_px[0] == 0 && mask_px[1] == 255 && mask_px[2] == 255 && mask_px[3] == 255;
            if !is_cyan {
                dst_px.fill(0);
            }
        }
    }
}

/// Dynamic property value mirroring `QVariant` fields accepted by `Effects::url`.
#[derive(Debug, Clone, PartialEq)]
pub enum EffectValue {
    Null,
    Bool(bool),
    Int(i64),
    Real(f64),
    String(String),
    Color(Color),
}

impl EffectValue {
    pub fn is_valid(&self) -> bool {
        !matches!(self, Self::Null)
    }

    pub fn to_real(&self) -> f64 {
        match self {
            Self::Null => 0.0,
            Self::Bool(b) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Int(v) => *v as f64,
            Self::Real(v) => *v,
            Self::String(s) => s.trim().parse::<f64>().unwrap_or(0.0),
            Self::Color(_) => 0.0,
        }
    }

    pub fn to_int(&self) -> i32 {
        match self {
            Self::Null => 0,
            Self::Bool(b) => i32::from(*b),
            Self::Int(v) => *v as i32,
            Self::Real(v) => v.round() as i32,
            Self::String(s) => s
                .trim()
                .parse::<i32>()
                .or_else(|_| s.trim().parse::<f64>().map(|v| v.round() as i32))
                .unwrap_or(0),
            Self::Color(_) => 0,
        }
    }

    pub fn to_bool(&self) -> bool {
        match self {
            Self::Null => false,
            Self::Bool(b) => *b,
            Self::Int(v) => *v != 0,
            Self::Real(v) => *v != 0.0,
            Self::String(s) => matches!(
                s.trim().to_ascii_lowercase().as_str(),
                "true" | "1" | "yes" | "on"
            ),
            Self::Color(_) => false,
        }
    }

    pub fn to_color(&self) -> Option<Color> {
        match self {
            Self::Color(c) => Some(*c),
            Self::String(s) => Color::parse(s),
            _ => None,
        }
    }

    pub fn to_string_repr(&self) -> String {
        match self {
            Self::Null => String::new(),
            Self::Bool(b) => b.to_string(),
            Self::Int(v) => v.to_string(),
            Self::Real(v) => {
                if v.fract() == 0.0 {
                    format!("{v:.1}")
                } else {
                    v.to_string()
                }
            }
            Self::String(s) => s.clone(),
            Self::Color(c) => c.to_qt_string(),
        }
    }
}

/// Ordered property map mirroring `QVariantMap`.
pub type EffectSettings = BTreeMap<String, EffectValue>;

fn setting_real(settings: &EffectSettings, key: &str, default: f64) -> f64 {
    settings
        .get(key)
        .filter(|v| v.is_valid())
        .map(EffectValue::to_real)
        .unwrap_or(default)
}

fn setting_int(settings: &EffectSettings, key: &str, default: i32) -> i32 {
    settings
        .get(key)
        .filter(|v| v.is_valid())
        .map(EffectValue::to_int)
        .unwrap_or(default)
}

fn setting_bool(settings: &EffectSettings, key: &str, default: bool) -> bool {
    settings
        .get(key)
        .filter(|v| v.is_valid())
        .map(EffectValue::to_bool)
        .unwrap_or(default)
}

fn setting_string(settings: &EffectSettings, key: &str) -> String {
    settings
        .get(key)
        .filter(|v| v.is_valid())
        .map(EffectValue::to_string_repr)
        .unwrap_or_default()
}

fn setting_color(settings: &EffectSettings, key: &str, default: Color) -> Color {
    settings
        .get(key)
        .filter(|v| v.is_valid())
        .and_then(EffectValue::to_color)
        .unwrap_or(default)
}

/// Border handling policy from `fast_gaussian_blur_template.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BorderPolicy {
    Extend,
    KernelCrop,
    Mirror,
    Wrap,
}

fn wrap_index(len: usize, index: isize) -> usize {
    if len <= 1 {
        return 0;
    }
    index.rem_euclid(len as isize) as usize
}

fn mirror_index(len: usize, index: isize) -> usize {
    if len <= 1 {
        return 0;
    }
    let ilen = len as isize;
    if index >= 0 && index < ilen {
        return index as usize;
    }
    let last = ilen - 1;
    let slength = ilen - 1;
    let pindex = if index < 0 {
        last - index + slength
    } else {
        index
    };
    let repeat = pindex / slength;
    let m = pindex % slength;
    if repeat % 2 != 0 {
        (slength - m) as usize
    } else {
        m as usize
    }
}

/// Converts Gaussian standard deviation `sigma` into box-blur radii for `n` passes
/// (`sigma_to_box_radius` in `fast_gaussian_blur_template.h`).
pub fn sigma_to_box_radius(sigma: f32, n: usize) -> Vec<usize> {
    if n == 0 || sigma <= 0.0 || !sigma.is_finite() {
        return vec![0; n];
    }
    let nf = n as f32;
    let wi = ((12.0 * sigma * sigma / nf) + 1.0).sqrt();
    let mut wl = wi.floor() as i32;
    if wl % 2 == 0 {
        wl -= 1;
    }
    if wl < 1 {
        wl = 1;
    }
    let wu = wl + 2;

    let mi = (12.0 * sigma * sigma - nf * (wl * wl) as f32 - 4.0 * nf * (wl as f32) - 3.0 * nf)
        / (-4.0 * (wl as f32) - 4.0);
    let m = (mi + 0.5).floor() as i32;

    (0..n)
        .map(|i| {
            let box_w = if (i as i32) < m { wl } else { wu };
            ((box_w - 1) / 2).max(0) as usize
        })
        .collect()
}

/// Single separable horizontal box-blur pass for `C = 4` `u8` channels.
fn horizontal_blur_4ch(
    input: &[u8],
    output: &mut [u8],
    w: usize,
    h: usize,
    r: usize,
    policy: BorderPolicy,
) {
    if w == 0 || h == 0 {
        return;
    }
    if r == 0 {
        output[..w * h * 4].copy_from_slice(&input[..w * h * 4]);
        return;
    }

    let ri = r as isize;
    let iarr = 1.0f32 / ((r + r + 1) as f32);

    for row in 0..h {
        let row_base = row * w;
        match policy {
            BorderPolicy::KernelCrop => {
                for x in 0..w {
                    let left = (x as isize - ri).max(0) as usize;
                    let right = (x + r).min(w - 1);
                    let count = (right - left + 1) as f32;
                    let mut acc = [0i32; 4];
                    for k in left..=right {
                        let idx = (row_base + k) * 4;
                        for ch in 0..4 {
                            acc[ch] += input[idx + ch] as i32;
                        }
                    }
                    let out_idx = (row_base + x) * 4;
                    for ch in 0..4 {
                        let v = (acc[ch] as f32 / count + 0.5).clamp(0.0, 255.0);
                        output[out_idx + ch] = v as u8;
                    }
                }
            }
            BorderPolicy::Extend | BorderPolicy::Mirror | BorderPolicy::Wrap => {
                let sample_idx = |x: isize| -> usize {
                    match policy {
                        BorderPolicy::Extend => x.clamp(0, (w - 1) as isize) as usize,
                        BorderPolicy::Mirror => mirror_index(w, x),
                        BorderPolicy::Wrap => wrap_index(w, x),
                        BorderPolicy::KernelCrop => unreachable!(),
                    }
                };

                let mut acc = [0i32; 4];
                for j in -ri..=ri {
                    let idx = (row_base + sample_idx(j)) * 4;
                    for ch in 0..4 {
                        acc[ch] += input[idx + ch] as i32;
                    }
                }

                let first_out = row_base * 4;
                for ch in 0..4 {
                    let v = (acc[ch] as f32 * iarr + 0.5).clamp(0.0, 255.0);
                    output[first_out + ch] = v as u8;
                }

                for x in 1..w {
                    let xi = x as isize;
                    let add_idx = (row_base + sample_idx(xi + ri)) * 4;
                    let sub_idx = (row_base + sample_idx(xi - 1 - ri)) * 4;
                    let out_idx = (row_base + x) * 4;
                    for ch in 0..4 {
                        acc[ch] += input[add_idx + ch] as i32 - input[sub_idx + ch] as i32;
                        let v = (acc[ch] as f32 * iarr + 0.5).clamp(0.0, 255.0);
                        output[out_idx + ch] = v as u8;
                    }
                }
            }
        }
    }
}

/// Cache-blocked 2D transposition for 4-channel `u8` buffers (`flip_block`).
fn flip_block_4ch(input: &[u8], output: &mut [u8], w: usize, h: usize) {
    const BLOCK: usize = 64; // 256 / 4 channels
    for x in (0..w).step_by(BLOCK) {
        let block_w = (w - x).min(BLOCK);
        for y in (0..h).step_by(BLOCK) {
            let block_h = (h - y).min(BLOCK);
            for xx in 0..block_w {
                for yy in 0..block_h {
                    let src_idx = ((y + yy) * w + (x + xx)) * 4;
                    let dst_idx = ((x + xx) * h + (y + yy)) * 4;
                    output[dst_idx..dst_idx + 4].copy_from_slice(&input[src_idx..src_idx + 4]);
                }
            }
        }
    }
}

/// Linear-time multi-pass Gaussian blur (`fast_gaussian_blur`) on a 4-channel `u8` buffer.
///
/// Consumes `source` as a working scratch buffer and returns the blurred buffer.
pub fn fast_gaussian_blur(
    mut source: Vec<u8>,
    w: usize,
    h: usize,
    sigma: f32,
    passes: usize,
    policy: BorderPolicy,
) -> Vec<u8> {
    let expected = w.saturating_mul(h).saturating_mul(4);
    if w == 0 || h == 0 || source.len() < expected || passes == 0 || sigma <= 0.0 || !sigma.is_finite()
    {
        return source;
    }

    let boxes = sigma_to_box_radius(sigma, passes);
    let mut dest = vec![0u8; expected];

    for &radius in &boxes {
        horizontal_blur_4ch(&source, &mut dest, w, h, radius, policy);
        std::mem::swap(&mut source, &mut dest);
    }

    flip_block_4ch(&source, &mut dest, w, h);
    std::mem::swap(&mut source, &mut dest);

    for &radius in &boxes {
        horizontal_blur_4ch(&source, &mut dest, h, w, radius, policy);
        std::mem::swap(&mut source, &mut dest);
    }

    flip_block_4ch(&source, &mut dest, h, w);
    dest
}

/// Internal trait matching upstream `IEffect`.
pub trait Effect {
    fn generate(&self, size: Size) -> ImageBuffer;
}

/// Gradient color stop `(position_0_to_1, color)`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct GradientStop {
    pub position: f64,
    pub color: Color,
}

/// Volume slider gradient effect (`VolumeSliderGradientEffect`).
#[derive(Debug, Clone, PartialEq)]
pub struct VolumeSliderGradientEffect {
    pub maximum: i32,
    pub slider_colors: String,
    pub muted: bool,
}

impl VolumeSliderGradientEffect {
    pub const PADDING_L: i32 = 0;
    pub const PADDING_R: i32 = 0;
    pub const SOUND_MIN: i32 = 0;

    pub fn from_settings(settings: &EffectSettings) -> Self {
        Self {
            maximum: setting_int(settings, "maximum", 100),
            slider_colors: setting_string(settings, "sliderColors"),
            muted: setting_bool(settings, "muted", false),
        }
    }

    /// Computes the 4 gradient stops from `sliderColors`, `maximum`, and `muted`.
    pub fn gradient_stops(&self) -> [GradientStop; 4] {
        let mut color_list: Vec<&str> = self.slider_colors.split(';').collect();
        if self.slider_colors.is_empty() {
            color_list.clear();
        }
        while color_list.len() < 12 {
            color_list.push("255");
        }
        let c = |idx: usize| -> u8 {
            color_list[idx]
                .trim()
                .parse::<i32>()
                .unwrap_or(0)
                .clamp(0, 255) as u8
        };

        let make_color = |i0: usize, i1: usize, i2: usize| -> Color {
            let base = Color::rgb(c(i0), c(i1), c(i2));
            if self.muted {
                base.desaturated_muted()
            } else {
                base
            }
        };

        let f_mid_point = if self.maximum > 0 {
            (100.0 / (self.maximum as f64)).clamp(0.05, 0.95)
        } else {
            0.5
        };

        [
            GradientStop {
                position: 0.0,
                color: make_color(0, 1, 2),
            },
            GradientStop {
                position: (f_mid_point - 0.05).clamp(0.0, 1.0),
                color: make_color(3, 4, 5),
            },
            GradientStop {
                position: (f_mid_point + 0.05).clamp(0.0, 1.0),
                color: make_color(6, 7, 8),
            },
            GradientStop {
                position: 1.0,
                color: make_color(9, 10, 11),
            },
        ]
    }
}

fn sample_linear_gradient(stops: &[GradientStop; 4], t: f64) -> Color {
    let t = t.clamp(0.0, 1.0);
    for pair in stops.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if t <= b.position || (b.position - stops[3].position).abs() < f64::EPSILON {
            let span = b.position - a.position;
            let local_t = if span <= 1e-9 {
                0.0
            } else {
                ((t - a.position) / span).clamp(0.0, 1.0)
            };
            let lerp = |x: u8, y: u8| -> u8 {
                (x as f64 + (y as f64 - x as f64) * local_t)
                    .round()
                    .clamp(0.0, 255.0) as u8
            };
            return Color::new(
                lerp(a.color.r, b.color.r),
                lerp(a.color.g, b.color.g),
                lerp(a.color.b, b.color.b),
                lerp(a.color.a, b.color.a),
            );
        }
    }
    stops[3].color
}

impl Effect for VolumeSliderGradientEffect {
    fn generate(&self, size: Size) -> ImageBuffer {
        if size.is_empty() {
            return ImageBuffer::empty();
        }
        let stops = self.gradient_stops();
        let w = size.width as usize;
        let h = size.height as usize;
        let x0 = Self::PADDING_L as f64;
        let x1 = (size.width as i32 - Self::PADDING_R) as f64;
        let span = (x1 - x0).max(1.0);

        let mut row = Vec::with_capacity(w * 4);
        for x in 0..w {
            let t = ((x as f64) - x0) / span;
            let px = sample_linear_gradient(&stops, t).to_premultiplied_rgba();
            row.extend_from_slice(&px);
        }

        let mut data = Vec::with_capacity(w * h * 4);
        for _ in 0..h {
            data.extend_from_slice(&row);
        }

        ImageBuffer {
            width: size.width,
            height: size.height,
            data,
        }
    }
}

/// Rectangular drop shadow effect (`RectDropShadowEffect`).
#[derive(Debug, Clone, PartialEq)]
pub struct RectDropShadowEffect {
    pub viewport: Size,
    pub color: Color,
    pub blur_radius: f64,
    pub x_offset: f64,
    pub y_offset: f64,
    pub rect_width: f64,
    pub rect_height: f64,
}

impl RectDropShadowEffect {
    pub fn from_settings(settings: &EffectSettings) -> Self {
        let vw = setting_real(settings, "viewportWidth", 0.0)
            .max(0.0)
            .round() as u32;
        let vh = setting_real(settings, "viewportHeight", 0.0)
            .max(0.0)
            .round() as u32;
        Self {
            viewport: Size::new(vw, vh),
            color: setting_color(settings, "color", Color::DEFAULT_SHADOW),
            blur_radius: setting_real(settings, "blurRadius", 1.0),
            x_offset: setting_real(settings, "xOffset", 0.0),
            y_offset: setting_real(settings, "yOffset", 0.0),
            rect_width: setting_real(settings, "rectWidth", 0.0),
            rect_height: setting_real(settings, "rectHeight", 0.0),
        }
    }

    fn generate_with_radii(&self, size: Size, x_radius: f64, y_radius: f64) -> ImageBuffer {
        if size.is_empty() || self.viewport.is_empty() {
            return ImageBuffer::empty();
        }
        let viewport = self.viewport.scaled_keep_aspect_ratio(size);
        if viewport.is_empty() {
            return ImageBuffer::empty();
        }

        let xscale = viewport.width as f64 / self.viewport.width as f64;
        let yscale = viewport.height as f64 / self.viewport.height as f64;

        let rx_pos = ((self.viewport.width as f64 / 2.0) - (self.rect_width / 2.0) + self.x_offset)
            * xscale;
        let ry_pos = ((self.viewport.height as f64 / 2.0)
            - (self.rect_height / 2.0)
            + self.y_offset)
            * yscale;
        let rw = (self.rect_width * xscale).max(0.0);
        let rh = (self.rect_height * yscale).max(0.0);

        let w = viewport.width as usize;
        let h = viewport.height as usize;
        let mut raw_source = vec![0u8; w * h * 4];

        rasterize_rounded_rect(
            &mut raw_source,
            w,
            h,
            rx_pos,
            ry_pos,
            rw,
            rh,
            (x_radius * xscale).abs(),
            (y_radius * yscale).abs(),
            self.color,
        );

        let sigma = ((self.blur_radius * xscale) / 2.0) as f32;
        let blurred = fast_gaussian_blur(raw_source, w, h, sigma, 3, BorderPolicy::Mirror);

        ImageBuffer {
            width: viewport.width,
            height: viewport.height,
            data: blurred,
        }
    }
}

impl Effect for RectDropShadowEffect {
    fn generate(&self, size: Size) -> ImageBuffer {
        self.generate_with_radii(size, 0.0, 0.0)
    }
}

/// Rounded-rectangle drop shadow effect (`RoundedRectDropShadowEffect`).
#[derive(Debug, Clone, PartialEq)]
pub struct RoundedRectDropShadowEffect {
    pub base: RectDropShadowEffect,
    pub x_radius: f64,
    pub y_radius: f64,
}

impl RoundedRectDropShadowEffect {
    pub fn from_settings(settings: &EffectSettings) -> Self {
        Self {
            base: RectDropShadowEffect::from_settings(settings),
            x_radius: setting_real(settings, "xRadius", 0.0),
            y_radius: setting_real(settings, "yRadius", 0.0),
        }
    }
}

impl Effect for RoundedRectDropShadowEffect {
    fn generate(&self, size: Size) -> ImageBuffer {
        self.base
            .generate_with_radii(size, self.x_radius, self.y_radius)
    }
}

/// Dual-layered rounded-rectangle drop shadow effect (`DoubleShadowEffect`).
#[derive(Debug, Clone, PartialEq)]
pub struct DoubleShadowEffect {
    pub shadow1: RoundedRectDropShadowEffect,
    pub shadow2: RoundedRectDropShadowEffect,
}

impl DoubleShadowEffect {
    pub fn from_settings(settings: &EffectSettings) -> Self {
        Self {
            shadow1: RoundedRectDropShadowEffect::from_settings(&Self::adapt_settings(
                settings, "primary",
            )),
            shadow2: RoundedRectDropShadowEffect::from_settings(&Self::adapt_settings(
                settings,
                "secondary",
            )),
        }
    }

    /// Maps `primary*` / `secondary*` keys to single-shadow settings (`DoubleShadowEffect::adaptSettings`).
    pub fn adapt_settings(settings: &EffectSettings, prefix: &str) -> EffectSettings {
        let mut ret = EffectSettings::new();
        let copy_key = |dst: &mut EffectSettings, dst_key: &str, src_key: &str| {
            if let Some(val) = settings.get(src_key) {
                dst.insert(dst_key.to_string(), val.clone());
            }
        };
        copy_key(&mut ret, "viewportWidth", "viewportWidth");
        copy_key(&mut ret, "viewportHeight", "viewportHeight");
        copy_key(&mut ret, "blurRadius", &format!("{prefix}BlurRadius"));
        copy_key(&mut ret, "color", &format!("{prefix}Color"));
        copy_key(&mut ret, "xOffset", &format!("{prefix}XOffset"));
        copy_key(&mut ret, "yOffset", &format!("{prefix}YOffset"));
        copy_key(&mut ret, "rectWidth", "rectWidth");
        copy_key(&mut ret, "rectHeight", "rectHeight");
        copy_key(&mut ret, "xRadius", "xRadius");
        copy_key(&mut ret, "yRadius", "yRadius");
        ret
    }
}

impl Effect for DoubleShadowEffect {
    fn generate(&self, size: Size) -> ImageBuffer {
        let mut first_image = self.shadow1.generate(size);
        let second_image = self.shadow2.generate(size);
        first_image.composite_source_over(&second_image);
        first_image
    }
}

#[allow(clippy::too_many_arguments)]
fn rasterize_rounded_rect(
    buf: &mut [u8],
    w: usize,
    h: usize,
    x: f64,
    y: f64,
    rw: f64,
    rh: f64,
    x_radius: f64,
    y_radius: f64,
    color: Color,
) {
    if rw <= 0.0 || rh <= 0.0 || color.a == 0 {
        return;
    }

    let hx = rw * 0.5;
    let hy = rh * 0.5;
    let cx = x + hx;
    let cy = y + hy;
    let rx = x_radius.min(hx);
    let ry = y_radius.min(hy);
    let ix = (hx - rx).max(0.0);
    let iy = (hy - ry).max(0.0);

    let x_start = ((x - 1.0).floor().max(0.0) as usize).min(w);
    let x_end = ((x + rw + 1.0).ceil().max(0.0) as usize).min(w);
    let y_start = ((y - 1.0).floor().max(0.0) as usize).min(h);
    let y_end = ((y + rh + 1.0).ceil().max(0.0) as usize).min(h);

    let base_alpha = color.a as f64 / 255.0;

    for py in y_start..y_end {
        let dy = ((py as f64) + 0.5 - cy).abs();
        for px in x_start..x_end {
            let dx = ((px as f64) + 0.5 - cx).abs();
            let dist = if rx > 0.0 && ry > 0.0 && dx > ix && dy > iy {
                let ux = dx - ix;
                let uy = dy - iy;
                let ex = ux / rx;
                let ey = uy / ry;
                let norm = ex.hypot(ey);
                if norm > 0.0 {
                    let grad = (ex / rx).hypot(ey / ry) / norm;
                    if grad > 0.0 {
                        (norm - 1.0) / grad
                    } else {
                        0.0
                    }
                } else {
                    -rx.min(ry)
                }
            } else {
                let qx = dx - hx;
                let qy = dy - hy;
                qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0)
            };

            let coverage = (0.5 - dist).clamp(0.0, 1.0);
            if coverage <= 0.0 {
                continue;
            }
            let eff_a = base_alpha * coverage;
            let a_u8 = (eff_a * 255.0).round().clamp(0.0, 255.0) as u8;
            let r_u8 = ((color.r as f64) * eff_a).round().clamp(0.0, 255.0) as u8;
            let g_u8 = ((color.g as f64) * eff_a).round().clamp(0.0, 255.0) as u8;
            let b_u8 = ((color.b as f64) * eff_a).round().clamp(0.0, 255.0) as u8;

            let idx = (py * w + px) * 4;
            buf[idx] = r_u8;
            buf[idx + 1] = g_u8;
            buf[idx + 2] = b_u8;
            buf[idx + 3] = a_u8;
        }
    }
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(char::from_digit((b >> 4) as u32, 16).unwrap().to_ascii_uppercase());
            out.push(char::from_digit((b & 0x0F) as u32, 16).unwrap().to_ascii_uppercase());
        }
    }
    out
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            ) {
                out.push(((hi << 4) | lo) as u8);
                i += 3;
                continue;
            }
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn parse_effect_id_and_query(id: &str) -> (&str, EffectSettings) {
    let without_scheme = if let Some(rest) = id.strip_prefix("image://") {
        rest.split_once('/')
            .map(|(_, path_and_q)| path_and_q)
            .unwrap_or("")
    } else {
        id
    };

    let (path, query_str) = match without_scheme.split_once('?') {
        Some((p, q)) => (p, q),
        None => (without_scheme, ""),
    };

    let mut settings = EffectSettings::new();
    if !query_str.is_empty() {
        for pair in query_str.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (raw_k, raw_v) = match pair.split_once('=') {
                Some((k, v)) => (k, v),
                None => (pair, ""),
            };
            let key = percent_decode(raw_k);
            let val = percent_decode(raw_v);
            settings.insert(key, EffectValue::String(val));
        }
    }

    (path, settings)
}

/// QML `QQuickImageProvider` equivalent (`EffectsImageProvider`).
#[derive(Debug, Default, Copy, Clone)]
pub struct EffectsImageProvider;

impl EffectsImageProvider {
    pub const PROVIDER_ID: &'static str = PROVIDER_ID;

    pub const fn new() -> Self {
        Self
    }

    /// Generates the requested effect image (`EffectsImageProvider::requestImage`).
    ///
    /// Returns an empty `ImageBuffer` when `requested_size` is empty or the
    /// effect name is unrecognized, matching upstream Qt behavior.
    pub fn request_image(&self, id: &str, requested_size: Size) -> ImageBuffer {
        if requested_size.is_empty() {
            return ImageBuffer::empty();
        }

        let (effect_path, settings) = parse_effect_id_and_query(id);
        let Some(kind) = EffectKind::from_name(effect_path) else {
            return ImageBuffer::empty();
        };

        match kind {
            EffectKind::RectDropShadow => {
                RectDropShadowEffect::from_settings(&settings).generate(requested_size)
            }
            EffectKind::RoundedRectDropShadow => {
                RoundedRectDropShadowEffect::from_settings(&settings).generate(requested_size)
            }
            EffectKind::DoubleRoundedRectDropShadow => {
                DoubleShadowEffect::from_settings(&settings).generate(requested_size)
            }
            EffectKind::VolumeSliderGradient => {
                VolumeSliderGradientEffect::from_settings(&settings).generate(requested_size)
            }
        }
    }
}

/// QML helper singleton equivalent (`Effects`).
pub struct Effects;

impl Effects {
    /// Crafts an `image://effects/{effect}?...` URL (`Effects::url`).
    ///
    /// Skips invalid/`Null` property values and rejects property keys starting
    /// with `'_'` (matching upstream `assert(!i.key().startsWith('_'))`).
    pub fn url(effect: EffectKind, properties: &EffectSettings) -> VlcResult<String> {
        let mut query_parts = Vec::new();
        for (key, value) in properties {
            if !value.is_valid() {
                continue;
            }
            if key.starts_with('_') {
                return Err(VlcError::InvalidArg(format!(
                    "effect property key must not start with '_': {key}"
                )));
            }
            let encoded_key = percent_encode(key);
            let encoded_val = percent_encode(&value.to_string_repr());
            query_parts.push(format!("{encoded_key}={encoded_val}"));
        }

        let base = format!("image://{}/{}", PROVIDER_ID, effect.as_str());
        if query_parts.is_empty() {
            Ok(base)
        } else {
            Ok(format!("{base}?{}", query_parts.join("&")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_roundtrip_and_underscore_guard() {
        let mut props = EffectSettings::new();
        props.insert("viewportWidth".to_string(), EffectValue::Real(120.0));
        props.insert("viewportHeight".to_string(), EffectValue::Real(80.0));
        props.insert(
            "color".to_string(),
            EffectValue::Color(Color::new(63, 63, 63, 180)),
        );
        props.insert("ignoredNull".to_string(), EffectValue::Null);

        let url = Effects::url(EffectKind::RoundedRectDropShadow, &props).unwrap();
        assert!(url.starts_with("image://effects/RoundedRectDropShadow?"));
        assert!(!url.contains("ignoredNull"));
        assert!(url.contains("color=%23b43f3f3f"));

        let (path, parsed) = parse_effect_id_and_query(&url);
        assert_eq!(EffectKind::from_name(path), Some(EffectKind::RoundedRectDropShadow));
        assert_eq!(
            setting_color(&parsed, "color", Color::TRANSPARENT),
            Color::new(63, 63, 63, 180)
        );

        props.insert("_internal".to_string(), EffectValue::Int(1));
        assert!(matches!(
            Effects::url(EffectKind::RectDropShadow, &props),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn rect_and_double_shadow_generate_blurred_images() {
        let mut props = EffectSettings::new();
        props.insert("viewportWidth".to_string(), EffectValue::Real(64.0));
        props.insert("viewportHeight".to_string(), EffectValue::Real(64.0));
        props.insert("rectWidth".to_string(), EffectValue::Real(32.0));
        props.insert("rectHeight".to_string(), EffectValue::Real(32.0));
        props.insert("xRadius".to_string(), EffectValue::Real(6.0));
        props.insert("yRadius".to_string(), EffectValue::Real(6.0));
        props.insert("primaryBlurRadius".to_string(), EffectValue::Real(6.0));
        props.insert(
            "primaryColor".to_string(),
            EffectValue::Color(Color::new(20, 20, 20, 160)),
        );
        props.insert("secondaryBlurRadius".to_string(), EffectValue::Real(4.0));
        props.insert(
            "secondaryColor".to_string(),
            EffectValue::Color(Color::new(0, 0, 0, 120)),
        );
        props.insert("secondaryYOffset".to_string(), EffectValue::Real(2.0));

        let url = Effects::url(EffectKind::DoubleRoundedRectDropShadow, &props).unwrap();
        let provider = EffectsImageProvider::new();
        let img = provider.request_image(&url, Size::new(64, 64));
        assert_eq!(img.size(), Size::new(64, 64));
        assert!(!img.is_null());

        // Center pixel has non-zero alpha; blurred fringe outside the 32x32 core also has alpha > 0.
        assert!(img.pixel(32, 32)[3] > 0);
        assert!(img.pixel(14, 32)[3] > 0);
        assert!(img.pixel(0, 0)[3] < img.pixel(32, 32)[3]);

        // Empty requested size returns empty image.
        let empty = provider.request_image(&url, Size::new(0, 64));
        assert!(empty.is_null());
    }

    #[test]
    fn volume_slider_gradient_normal_and_muted() {
        let mut props = EffectSettings::new();
        props.insert("maximum".to_string(), EffectValue::Int(200));
        props.insert(
            "sliderColors".to_string(),
            EffectValue::String("0;255;0;255;255;0;255;128;0;255;0;0".to_string()),
        );
        props.insert("muted".to_string(), EffectValue::Bool(false));

        let url_normal = Effects::url(EffectKind::VolumeSliderGradient, &props).unwrap();
        let provider = EffectsImageProvider::new();
        let normal_img = provider.request_image(&url_normal, Size::new(100, 10));
        assert_eq!(normal_img.size(), Size::new(100, 10));
        assert_eq!(normal_img.pixel(0, 0), [0, 255, 0, 255]);
        let right_normal = normal_img.pixel(99, 9);
        assert_eq!(right_normal[0], 255);
        assert!(right_normal[1] <= 5);
        assert_eq!(right_normal[2], 0);
        assert_eq!(right_normal[3], 255);

        props.insert("muted".to_string(), EffectValue::Bool(true));
        let url_muted = Effects::url(EffectKind::VolumeSliderGradient, &props).unwrap();
        let muted_img = provider.request_image(&url_muted, Size::new(100, 10));
        let left_muted = muted_img.pixel(0, 0);
        // Desaturated muted color has S=0.2, V=0.5 -> max channel ~128, min channel ~102.
        assert_eq!(left_muted[3], 255);
        assert!(left_muted[1] > left_muted[0]);
        assert!(left_muted[1] <= 130);
    }

    #[test]
    fn fast_gaussian_blur_preserves_constant_image() {
        let w = 16;
        let h = 16;
        let src = vec![42u8; w * h * 4];
        let out = fast_gaussian_blur(src, w, h, 3.0, 3, BorderPolicy::Mirror);
        assert_eq!(out.len(), w * h * 4);
        assert!(out.iter().all(|&b| b == 42));
    }
}
