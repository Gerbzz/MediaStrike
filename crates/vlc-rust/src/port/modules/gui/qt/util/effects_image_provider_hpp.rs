//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/effects_image_provider.hpp`
//! (with behavioral fidelity to its paired `effects_image_provider.cpp` implementation).
//!
//! Upstream copyright and license provenance:
//! Copyright (C) 2022 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later version,
//! compatible with this crate's LGPL-2.1-or-later / GPL-2.0-or-later provenance.

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::BTreeMap;
use std::fmt;

/// Provider identifier for [`EffectsImageProvider`] (`EffectsImageProvider::providerId`).
pub const EFFECTS_PROVIDER_ID: &str = "effects";

/// Image output mode declared by `QQuickImageProvider(ImageType::Image, ...)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ImageProviderType {
    #[default]
    Image,
}

/// Image provider loading flags declared by `QQmlImageProviderBase::ForceAsynchronousImageLoading`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ImageProviderFlags(pub u32);

impl ImageProviderFlags {
    /// Mirrors `QQmlImageProviderBase::ForceAsynchronousImageLoading`.
    pub const FORCE_ASYNCHRONOUS_IMAGE_LOADING: Self = Self(1 << 0);
}

impl Default for ImageProviderFlags {
    fn default() -> Self {
        Self::FORCE_ASYNCHRONOUS_IMAGE_LOADING
    }
}

/// 2D integer dimensions mirroring `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct EffectSize {
    pub width: i32,
    pub height: i32,
}

impl EffectSize {
    /// Creates a new size from integer width and height.
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    /// Returns `true` when both width and height are non-negative (`QSize::isValid`).
    pub const fn is_valid(self) -> bool {
        self.width >= 0 && self.height >= 0
    }

    /// Returns `true` when either width or height is `<= 0` (`QSize::isEmpty`).
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Scales `self` to fit inside `target` preserving aspect ratio (`Qt::KeepAspectRatio`).
    pub fn scaled_keep_aspect_ratio(self, target: EffectSize) -> Self {
        if self.is_empty() || target.is_empty() {
            return Self::new(0, 0);
        }
        let scale_w = target.width as f64 / self.width as f64;
        let scale_h = target.height as f64 / self.height as f64;
        let scale = scale_w.min(scale_h);
        Self {
            width: ((self.width as f64) * scale).round().max(1.0) as i32,
            height: ((self.height as f64) * scale).round().max(1.0) as i32,
        }
    }
}

/// Premultiplied-ready RGBA color mirroring `QColor` usage in `EffectsImageProvider`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EffectColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Default for EffectColor {
    /// Default drop-shadow color (`QColor{63, 63, 63, 180}`).
    fn default() -> Self {
        Self::from_rgba(63, 63, 63, 180)
    }
}

impl EffectColor {
    /// Creates an opaque RGB color (`a = 255`).
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Creates an RGBA color.
    pub const fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Parses `#RGB`, `#RRGGBB`, `#AARRGGBB` (Qt `QColor` hex syntax), or common color names.
    pub fn parse(spec: &str) -> VlcResult<Self> {
        let trimmed = spec.trim();
        if let Some(hex) = trimmed.strip_prefix('#') {
            if !hex.is_ascii() {
                return Err(VlcError::InvalidArg(format!(
                    "non-ASCII hex color '{trimmed}'"
                )));
            }
            return match hex.len() {
                3 => {
                    let r = parse_hex_nibble(hex.as_bytes()[0])?;
                    let g = parse_hex_nibble(hex.as_bytes()[1])?;
                    let b = parse_hex_nibble(hex.as_bytes()[2])?;
                    Ok(Self::from_rgb((r << 4) | r, (g << 4) | g, (b << 4) | b))
                }
                6 => {
                    let r = parse_hex_byte(&hex[0..2])?;
                    let g = parse_hex_byte(&hex[2..4])?;
                    let b = parse_hex_byte(&hex[4..6])?;
                    Ok(Self::from_rgb(r, g, b))
                }
                8 => {
                    // Qt `QColor::name(QColor::HexArgb)` emits `#AARRGGBB`.
                    let a = parse_hex_byte(&hex[0..2])?;
                    let r = parse_hex_byte(&hex[2..4])?;
                    let g = parse_hex_byte(&hex[4..6])?;
                    let b = parse_hex_byte(&hex[6..8])?;
                    Ok(Self::from_rgba(r, g, b, a))
                }
                _ => Err(VlcError::InvalidArg(format!(
                    "unsupported hex color length in '{trimmed}'"
                ))),
            };
        }

        match trimmed.to_ascii_lowercase().as_str() {
            "black" => Ok(Self::from_rgb(0, 0, 0)),
            "white" => Ok(Self::from_rgb(255, 255, 255)),
            "red" => Ok(Self::from_rgb(255, 0, 0)),
            "green" => Ok(Self::from_rgb(0, 128, 0)),
            "blue" => Ok(Self::from_rgb(0, 0, 255)),
            "yellow" => Ok(Self::from_rgb(255, 255, 0)),
            "cyan" => Ok(Self::from_rgb(0, 255, 255)),
            "magenta" => Ok(Self::from_rgb(255, 0, 255)),
            "gray" | "grey" => Ok(Self::from_rgb(128, 128, 128)),
            "transparent" => Ok(Self::from_rgba(0, 0, 0, 0)),
            _ => Err(VlcError::InvalidArg(format!(
                "unrecognized color specification '{trimmed}'"
            ))),
        }
    }

    /// Formats the color as `#rrggbb` or `#aarrggbb` (matching Qt `QColor::name`).
    pub fn to_qt_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.a, self.r, self.g, self.b)
        }
    }

    /// Returns a desaturated variant matching `c.setHsvF(c.hueF(), 0.2, 0.5, 1.0)`.
    pub fn desaturated_muted(self) -> Self {
        let r = self.r as f64 / 255.0;
        let g = self.g as f64 / 255.0;
        let b = self.b as f64 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;

        let hue = if delta <= 1e-9 {
            0.0
        } else if (max - r).abs() <= 1e-9 {
            ((g - b) / delta).rem_euclid(6.0) / 6.0
        } else if (max - g).abs() <= 1e-9 {
            (((b - r) / delta) + 2.0) / 6.0
        } else {
            (((r - g) / delta) + 4.0) / 6.0
        };

        hsv_to_rgb(hue, 0.2, 0.5)
    }
}

impl fmt::Display for EffectColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_qt_hex())
    }
}

/// In-memory RGBA8888 image buffer mirroring `QImage` (`Format_ARGB32_Premultiplied`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EffectImage {
    pub width: i32,
    pub height: i32,
    /// Row-major `[R, G, B, A]` pixels.
    pub pixels: Vec<[u8; 4]>,
}

impl EffectImage {
    /// Creates an empty (`0x0`) null image (`QImage{}`).
    pub const fn null() -> Self {
        Self {
            width: 0,
            height: 0,
            pixels: Vec::new(),
        }
    }

    /// Creates an image of `(width, height)` filled with `fill`.
    /// Non-positive dimensions produce a null `0x0` image.
    pub fn filled(width: i32, height: i32, fill: [u8; 4]) -> Self {
        if width <= 0 || height <= 0 {
            return Self::null();
        }
        let len = (width as usize).saturating_mul(height as usize);
        Self {
            width,
            height,
            pixels: vec![fill; len],
        }
    }

    /// Returns the image dimensions as an [`EffectSize`].
    pub const fn size(&self) -> EffectSize {
        EffectSize::new(self.width, self.height)
    }

    /// Returns `true` when the image has no pixels (`QImage::isNull`).
    pub const fn is_null(&self) -> bool {
        self.width <= 0 || self.height <= 0 || self.pixels.is_empty()
    }

    /// Reads the pixel at `(x, y)` or `None` if out of bounds.
    pub fn pixel(&self, x: i32, y: i32) -> Option<[u8; 4]> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        self.pixels.get(idx).copied()
    }

    /// Sets the pixel at `(x, y)` if inside bounds.
    pub fn set_pixel(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        if let Some(slot) = self.pixels.get_mut(idx) {
            *slot = rgba;
        }
    }

    /// Alpha-composites `overlay` onto `self` using `SourceOver` blending.
    pub fn composite_over(&mut self, overlay: &EffectImage) {
        if self.is_null() || overlay.is_null() {
            return;
        }
        let w = self.width.min(overlay.width);
        let h = self.height.min(overlay.height);
        for y in 0..h {
            for x in 0..w {
                let dst = self.pixel(x, y).unwrap_or([0, 0, 0, 0]);
                let src = overlay.pixel(x, y).unwrap_or([0, 0, 0, 0]);
                let sa = src[3] as f64 / 255.0;
                let da = dst[3] as f64 / 255.0;
                let out_a = sa + da * (1.0 - sa);
                if out_a <= 1e-9 {
                    self.set_pixel(x, y, [0, 0, 0, 0]);
                    continue;
                }
                let blend = |sc: u8, dc: u8| -> u8 {
                    let s = sc as f64 / 255.0;
                    let d = dc as f64 / 255.0;
                    let c = (s * sa + d * da * (1.0 - sa)) / out_a;
                    (c * 255.0).round().clamp(0.0, 255.0) as u8
                };
                self.set_pixel(
                    x,
                    y,
                    [
                        blend(src[0], dst[0]),
                        blend(src[1], dst[1]),
                        blend(src[2], dst[2]),
                        (out_a * 255.0).round().clamp(0.0, 255.0) as u8,
                    ],
                );
            }
        }
    }
}

/// Property value accepted in [`Effects::url`] (`QVariantMap` entries).
#[derive(Debug, Clone, PartialEq)]
pub enum EffectProperty {
    Null,
    Bool(bool),
    Int(i64),
    Real(f64),
    Color(EffectColor),
    String(String),
}

impl EffectProperty {
    /// Returns `true` if the value is valid and non-null (`value.isValid() && !value.isNull()`).
    pub const fn is_valid(&self) -> bool {
        !matches!(self, Self::Null)
    }

    /// Converts the property to its string representation for URL query serialization.
    pub fn to_query_string(&self) -> Option<String> {
        match self {
            Self::Null => None,
            Self::Bool(v) => Some(if *v { "true" } else { "false" }.to_string()),
            Self::Int(v) => Some(v.to_string()),
            Self::Real(v) => Some(format!("{v}")),
            Self::Color(c) => Some(c.to_qt_hex()),
            Self::String(s) => Some(s.clone()),
        }
    }
}

impl From<bool> for EffectProperty {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<i32> for EffectProperty {
    fn from(value: i32) -> Self {
        Self::Int(value as i64)
    }
}

impl From<i64> for EffectProperty {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<f64> for EffectProperty {
    fn from(value: f64) -> Self {
        Self::Real(value)
    }
}

impl From<EffectColor> for EffectProperty {
    fn from(value: EffectColor) -> Self {
        Self::Color(value)
    }
}

impl From<&str> for EffectProperty {
    fn from(value: &str) -> Self {
        Self::String(value.to_string())
    }
}

impl From<String> for EffectProperty {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

/// Property map mirroring `QVariantMap`.
pub type EffectProperties = BTreeMap<String, EffectProperty>;

/// QML-exposed effect types (`Effects::Effect`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Effect {
    RectDropShadow = 1,
    RoundedRectDropShadow = 2,
    DoubleRoundedRectDropShadow = 3,
    VolumeSliderGradient = 4,
}

impl Effect {
    /// Returns the canonical Qt meta-enum key string for this effect.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RectDropShadow => "RectDropShadow",
            Self::RoundedRectDropShadow => "RoundedRectDropShadow",
            Self::DoubleRoundedRectDropShadow => "DoubleRoundedRectDropShadow",
            Self::VolumeSliderGradient => "VolumeSliderGradient",
        }
    }

    /// Parses an [`Effect`] from its Qt meta-enum name (with optional leading `'/'`).
    pub fn from_name(name: &str) -> Option<Self> {
        let trimmed = name.trim().trim_start_matches('/');
        match trimmed {
            "RectDropShadow" => Some(Self::RectDropShadow),
            "RoundedRectDropShadow" => Some(Self::RoundedRectDropShadow),
            "DoubleRoundedRectDropShadow" => Some(Self::DoubleRoundedRectDropShadow),
            "VolumeSliderGradient" => Some(Self::VolumeSliderGradient),
            _ => None,
        }
    }

    /// Converts a raw discriminant integer into an [`Effect`].
    pub const fn from_id(id: i32) -> Option<Self> {
        match id {
            1 => Some(Self::RectDropShadow),
            2 => Some(Self::RoundedRectDropShadow),
            3 => Some(Self::DoubleRoundedRectDropShadow),
            4 => Some(Self::VolumeSliderGradient),
            _ => None,
        }
    }
}

impl fmt::Display for Effect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Helper to craft URLs for [`EffectsImageProvider`] from QML (`Effects` QML singleton).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct Effects;

impl Effects {
    /// Creates a new `Effects` singleton facade.
    pub const fn new() -> Self {
        Self
    }

    /// Crafts an `image://effects/{Effect}?{properties}` URL, ignoring `Null` properties
    /// and rejecting keys starting with `'_'` (`Effects::url`).
    pub fn try_url(effect: Effect, properties: &EffectProperties) -> VlcResult<String> {
        let mut pairs = Vec::new();
        for (key, value) in properties {
            if !value.is_valid() {
                continue;
            }
            if key.starts_with('_') {
                return Err(VlcError::InvalidArg(format!(
                    "effect property key '{key}' must not start with '_'"
                )));
            }
            if let Some(serialized) = value.to_query_string() {
                pairs.push(format!(
                    "{}={}",
                    percent_encode(key),
                    percent_encode(&serialized)
                ));
            }
        }

        let base = format!("image://{}/{}", EFFECTS_PROVIDER_ID, effect.as_str());
        if pairs.is_empty() {
            Ok(base)
        } else {
            Ok(format!("{base}?{}", pairs.join("&")))
        }
    }

    /// Crafts an `image://effects/{Effect}?{properties}` URL (`Effects::url`).
    ///
    /// Invalid keys starting with `'_'` are omitted if called via this infallible wrapper;
    /// use [`Effects::try_url`] to surface validation errors explicitly.
    pub fn url(effect: Effect, properties: &EffectProperties) -> String {
        match Self::try_url(effect, properties) {
            Ok(u) => u,
            Err(_) => {
                let filtered: EffectProperties = properties
                    .iter()
                    .filter(|(k, v)| v.is_valid() && !k.starts_with('_'))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                Self::try_url(effect, &filtered).unwrap_or_else(|_| {
                    format!("image://{}/{}", EFFECTS_PROVIDER_ID, effect.as_str())
                })
            }
        }
    }
}

/// Qt Quick image provider generating procedural UI effects (`EffectsImageProvider`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EffectsImageProvider {
    image_type: ImageProviderType,
    flags: ImageProviderFlags,
}

impl Default for EffectsImageProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl EffectsImageProvider {
    /// Upstream `EffectsImageProvider::providerId` (`"effects"`).
    pub const PROVIDER_ID: &'static str = EFFECTS_PROVIDER_ID;

    /// Constructs an `EffectsImageProvider` configured for `ImageType::Image` and
    /// `ForceAsynchronousImageLoading`.
    pub const fn new() -> Self {
        Self {
            image_type: ImageProviderType::Image,
            flags: ImageProviderFlags::FORCE_ASYNCHRONOUS_IMAGE_LOADING,
        }
    }

    /// Returns the provider image type (`QQuickImageProvider::imageType`).
    pub const fn image_type(&self) -> ImageProviderType {
        self.image_type
    }

    /// Returns the provider flags (`QQuickImageProvider::flags`).
    pub const fn flags(&self) -> ImageProviderFlags {
        self.flags
    }

    /// Generates the requested effect image, writing the resulting dimensions into `size`
    /// (`EffectsImageProvider::requestImage`).
    pub fn request_image(
        &self,
        id: &str,
        size: &mut EffectSize,
        requested_size: EffectSize,
    ) -> EffectImage {
        let image = self
            .try_request_image(id, requested_size)
            .unwrap_or_else(|_| EffectImage::null());
        *size = image.size();
        image
    }

    /// Fallible variant of [`EffectsImageProvider::request_image`] returning structured
    /// [`VlcError`] diagnostics on invalid inputs.
    pub fn try_request_image(
        &self,
        id: &str,
        requested_size: EffectSize,
    ) -> VlcResult<EffectImage> {
        if requested_size.is_empty() {
            return Err(VlcError::InvalidArg(
                "requestedSize must have positive width and height".to_string(),
            ));
        }

        let (effect_path, query_items) = parse_effect_id(id);
        let effect = Effect::from_name(effect_path).ok_or_else(|| {
            VlcError::NotFound(format!("unknown effect '{effect_path}'"))
        })?;

        let settings = query_to_map(&query_items);
        let image = match effect {
            Effect::RectDropShadow => {
                render_rect_drop_shadow(&settings, requested_size, None)
            }
            Effect::RoundedRectDropShadow => {
                let x_radius = parse_real(&settings, "xRadius", 0.0);
                let y_radius = parse_real(&settings, "yRadius", 0.0);
                render_rect_drop_shadow(&settings, requested_size, Some((x_radius, y_radius)))
            }
            Effect::DoubleRoundedRectDropShadow => {
                render_double_rounded_rect_drop_shadow(&settings, requested_size)
            }
            Effect::VolumeSliderGradient => {
                render_volume_slider_gradient(&settings, requested_size)
            }
        };

        Ok(image)
    }
}

fn render_double_rounded_rect_drop_shadow(
    settings: &BTreeMap<String, String>,
    requested_size: EffectSize,
) -> EffectImage {
    let primary = adapt_double_shadow_settings(settings, "primary");
    let secondary = adapt_double_shadow_settings(settings, "secondary");
    let x_radius = parse_real(settings, "xRadius", 0.0);
    let y_radius = parse_real(settings, "yRadius", 0.0);

    let mut first = render_rect_drop_shadow(&primary, requested_size, Some((x_radius, y_radius)));
    let second = render_rect_drop_shadow(&secondary, requested_size, Some((x_radius, y_radius)));
    first.composite_over(&second);
    first
}

fn adapt_double_shadow_settings(
    settings: &BTreeMap<String, String>,
    prefix: &str,
) -> BTreeMap<String, String> {
    let mut ret = BTreeMap::new();
    for key in [
        "viewportWidth",
        "viewportHeight",
        "rectWidth",
        "rectHeight",
        "xRadius",
        "yRadius",
    ] {
        if let Some(val) = settings.get(key) {
            ret.insert(key.to_string(), val.clone());
        }
    }
    let mapped = [
        (format!("{prefix}BlurRadius"), "blurRadius"),
        (format!("{prefix}Color"), "color"),
        (format!("{prefix}XOffset"), "xOffset"),
        (format!("{prefix}YOffset"), "yOffset"),
    ];
    for (src_key, dst_key) in mapped {
        if let Some(val) = settings.get(&src_key) {
            ret.insert(dst_key.to_string(), val.clone());
        }
    }
    ret
}

fn render_rect_drop_shadow(
    settings: &BTreeMap<String, String>,
    requested_size: EffectSize,
    corner_radii: Option<(f64, f64)>,
) -> EffectImage {
    let vp_w = parse_real(settings, "viewportWidth", requested_size.width as f64);
    let vp_h = parse_real(settings, "viewportHeight", requested_size.height as f64);
    let m_viewport = EffectSize::new(vp_w.round() as i32, vp_h.round() as i32);
    let viewport = m_viewport.scaled_keep_aspect_ratio(requested_size);
    if viewport.is_empty() || m_viewport.is_empty() {
        return EffectImage::null();
    }

    let xscale = viewport.width as f64 / m_viewport.width as f64;
    let yscale = viewport.height as f64 / m_viewport.height as f64;

    let color = settings
        .get("color")
        .and_then(|s| EffectColor::parse(s).ok())
        .unwrap_or_default();
    let blur_radius = parse_real(settings, "blurRadius", 1.0).max(0.0);
    let x_offset = parse_real(settings, "xOffset", 0.0);
    let y_offset = parse_real(settings, "yOffset", 0.0);
    let rect_width = parse_real(settings, "rectWidth", 0.0).max(0.0);
    let rect_height = parse_real(settings, "rectHeight", 0.0).max(0.0);

    let left = ((m_viewport.width as f64 / 2.0) - (rect_width / 2.0) + x_offset) * xscale;
    let top = ((m_viewport.height as f64 / 2.0) - (rect_height / 2.0) + y_offset) * yscale;
    let width = rect_width * xscale;
    let height = rect_height * yscale;
    let (rx, ry) = corner_radii.unwrap_or((0.0, 0.0));
    let rx_scaled = (rx * xscale).max(0.0).min(width / 2.0);
    let ry_scaled = (ry * yscale).max(0.0).min(height / 2.0);

    let mut img = EffectImage::filled(viewport.width, viewport.height, [0, 0, 0, 0]);
    for py in 0..viewport.height {
        for px in 0..viewport.width {
            let cx = px as f64 + 0.5;
            let cy = py as f64 + 0.5;
            if point_in_rounded_rect(cx, cy, left, top, width, height, rx_scaled, ry_scaled) {
                img.set_pixel(px, py, [color.r, color.g, color.b, color.a]);
            }
        }
    }

    let sigma = blur_radius * xscale / 2.0;
    if sigma > 0.0 {
        apply_3pass_gaussian_approx(&mut img, sigma);
    }

    img
}

fn point_in_rounded_rect(
    x: f64,
    y: f64,
    left: f64,
    top: f64,
    width: f64,
    height: f64,
    rx: f64,
    ry: f64,
) -> bool {
    let right = left + width;
    let bottom = top + height;
    if x < left || x > right || y < top || y > bottom {
        return false;
    }
    if rx <= 0.0 || ry <= 0.0 {
        return true;
    }
    let inner_left = left + rx;
    let inner_right = right - rx;
    let inner_top = top + ry;
    let inner_bottom = bottom - ry;

    let dx = if x < inner_left {
        inner_left - x
    } else if x > inner_right {
        x - inner_right
    } else {
        0.0
    };
    let dy = if y < inner_top {
        inner_top - y
    } else if y > inner_bottom {
        y - inner_bottom
    } else {
        0.0
    };

    if dx == 0.0 || dy == 0.0 {
        return true;
    }
    (dx / rx).powi(2) + (dy / ry).powi(2) <= 1.0
}

fn apply_3pass_gaussian_approx(img: &mut EffectImage, sigma: f64) {
    if img.is_null() || sigma <= 0.0 {
        return;
    }
    // Box width for 3-pass box blur approximating Gaussian with std dev `sigma`:
    // w_ideal = sqrt((12 * sigma^2) / 3 + 1) = sqrt(4 * sigma^2 + 1).
    let w_ideal = (4.0 * sigma * sigma + 1.0).sqrt();
    let radius = ((w_ideal - 1.0) / 2.0).round().max(1.0) as i32;
    let w = img.width;
    let h = img.height;
    let mut scratch = vec![[0u8; 4]; img.pixels.len()];
    let kernel_len = (radius * 2 + 1) as f64;

    for _pass in 0..3 {
        for y in 0..h {
            for x in 0..w {
                let mut sum = [0u32; 4];
                for dx in -radius..=radius {
                    let sx = mirror_index(x + dx, w) as usize;
                    let px = img.pixels[(y as usize) * (w as usize) + sx];
                    for ch in 0..4 {
                        sum[ch] += px[ch] as u32;
                    }
                }
                let idx = (y as usize) * (w as usize) + (x as usize);
                scratch[idx] = [
                    (sum[0] as f64 / kernel_len).round() as u8,
                    (sum[1] as f64 / kernel_len).round() as u8,
                    (sum[2] as f64 / kernel_len).round() as u8,
                    (sum[3] as f64 / kernel_len).round() as u8,
                ];
            }
        }
        for y in 0..h {
            for x in 0..w {
                let mut sum = [0u32; 4];
                for dy in -radius..=radius {
                    let sy = mirror_index(y + dy, h) as usize;
                    let px = scratch[sy * (w as usize) + (x as usize)];
                    for ch in 0..4 {
                        sum[ch] += px[ch] as u32;
                    }
                }
                let idx = (y as usize) * (w as usize) + (x as usize);
                img.pixels[idx] = [
                    (sum[0] as f64 / kernel_len).round() as u8,
                    (sum[1] as f64 / kernel_len).round() as u8,
                    (sum[2] as f64 / kernel_len).round() as u8,
                    (sum[3] as f64 / kernel_len).round() as u8,
                ];
            }
        }
    }
}

const fn mirror_index(idx: i32, limit: i32) -> i32 {
    if limit <= 1 {
        return 0;
    }
    let mut v = idx;
    while v < 0 || v >= limit {
        if v < 0 {
            v = -v - 1;
        } else {
            v = 2 * limit - v - 1;
        }
    }
    v
}

fn render_volume_slider_gradient(
    settings: &BTreeMap<String, String>,
    requested_size: EffectSize,
) -> EffectImage {
    let maximum = settings
        .get("maximum")
        .and_then(|s| s.trim().parse::<i32>().ok())
        .unwrap_or(100);
    let slider_colors = settings
        .get("sliderColors")
        .map(|s| s.as_str())
        .unwrap_or("");
    let muted = settings
        .get("muted")
        .map(|s| matches!(s.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
        .unwrap_or(false);

    let mut color_components: Vec<u8> = slider_colors
        .split(';')
        .filter(|s| !s.is_empty())
        .map(|s| s.trim().parse::<i32>().unwrap_or(255).clamp(0, 255) as u8)
        .collect();
    while color_components.len() < 12 {
        color_components.push(255);
    }

    let make_color = |i0: usize, i1: usize, i2: usize| -> EffectColor {
        let base = EffectColor::from_rgb(
            color_components[i0],
            color_components[i1],
            color_components[i2],
        );
        if muted {
            base.desaturated_muted()
        } else {
            base
        }
    };

    let mid = if maximum > 0 {
        100.0 / maximum as f64
    } else {
        1.0
    };
    let s0 = 0.0_f64;
    let s1 = (mid - 0.05).clamp(0.0, 1.0);
    let s2 = (mid + 0.05).clamp(s1, 1.0);
    let s3 = 1.0_f64;

    let stops = [
        (s0, make_color(0, 1, 2)),
        (s1, make_color(3, 4, 5)),
        (s2, make_color(6, 7, 8)),
        (s3, make_color(9, 10, 11)),
    ];

    let mut img = EffectImage::filled(requested_size.width, requested_size.height, [0, 0, 0, 255]);
    let w = requested_size.width;
    let denom = (w - 1).max(1) as f64;
    for x in 0..w {
        let t = (x as f64 / denom).clamp(0.0, 1.0);
        let c = sample_gradient(&stops, t);
        let rgba = [c.r, c.g, c.b, c.a];
        for y in 0..requested_size.height {
            img.set_pixel(x, y, rgba);
        }
    }
    img
}

fn sample_gradient(stops: &[(f64, EffectColor); 4], t: f64) -> EffectColor {
    if t <= stops[0].0 {
        return stops[0].1;
    }
    for pair in stops.windows(2) {
        let (t0, c0) = pair[0];
        let (t1, c1) = pair[1];
        if t <= t1 {
            let span = t1 - t0;
            if span <= 1e-9 {
                return c1;
            }
            let frac = ((t - t0) / span).clamp(0.0, 1.0);
            let lerp = |a: u8, b: u8| -> u8 {
                (a as f64 + (b as f64 - a as f64) * frac)
                    .round()
                    .clamp(0.0, 255.0) as u8
            };
            return EffectColor::from_rgba(
                lerp(c0.r, c1.r),
                lerp(c0.g, c1.g),
                lerp(c0.b, c1.b),
                lerp(c0.a, c1.a),
            );
        }
    }
    stops[3].1
}

fn hsv_to_rgb(h: f64, s: f64, v: f64) -> EffectColor {
    let h6 = h.rem_euclid(1.0) * 6.0;
    let sector = h6.floor() as i32;
    let f = h6 - sector as f64;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let (r, g, b) = match sector % 6 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    EffectColor::from_rgb(
        (r * 255.0).round().clamp(0.0, 255.0) as u8,
        (g * 255.0).round().clamp(0.0, 255.0) as u8,
        (b * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

fn parse_real(settings: &BTreeMap<String, String>, key: &str, default: f64) -> f64 {
    settings
        .get(key)
        .and_then(|s| s.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}

fn parse_effect_id(id: &str) -> (&str, Vec<(String, String)>) {
    let without_scheme = if let Some(rest) = id.strip_prefix("image://") {
        match rest.find('/') {
            Some(pos) => &rest[pos + 1..],
            None => "",
        }
    } else {
        id
    };

    let (path_part, query_part) = match without_scheme.split_once('?') {
        Some((p, q)) => (p, q),
        None => (without_scheme, ""),
    };
    let query_part = query_part.split('#').next().unwrap_or(query_part);

    let items = if query_part.is_empty() {
        Vec::new()
    } else {
        query_part
            .split('&')
            .filter(|pair| !pair.is_empty())
            .map(|pair| match pair.split_once('=') {
                Some((k, v)) => (percent_decode(k), percent_decode(v)),
                None => (percent_decode(pair), String::new()),
            })
            .collect()
    };

    (path_part.trim_start_matches('/'), items)
}

fn query_to_map(items: &[(String, String)]) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for (k, v) in items {
        map.insert(k.clone(), v.clone());
    }
    map
}

fn parse_hex_nibble(byte: u8) -> VlcResult<u8> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(VlcError::InvalidArg(format!(
            "invalid hex digit '{}'",
            byte as char
        ))),
    }
}

fn parse_hex_byte(pair: &str) -> VlcResult<u8> {
    let bytes = pair.as_bytes();
    if bytes.len() != 2 {
        return Err(VlcError::InvalidArg("expected 2 hex digits".to_string()));
    }
    let hi = parse_hex_nibble(bytes[0])?;
    let lo = parse_hex_nibble(bytes[1])?;
    Ok((hi << 4) | lo)
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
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
            if let (Ok(hi), Ok(lo)) = (parse_hex_nibble(bytes[i + 1]), parse_hex_nibble(bytes[i + 2]))
            {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_enum_discriminants_and_names_match_upstream() {
        assert_eq!(Effect::RectDropShadow as i32, 1);
        assert_eq!(Effect::RoundedRectDropShadow as i32, 2);
        assert_eq!(Effect::DoubleRoundedRectDropShadow as i32, 3);
        assert_eq!(Effect::VolumeSliderGradient as i32, 4);

        for (id, expected) in [
            (1, Effect::RectDropShadow),
            (2, Effect::RoundedRectDropShadow),
            (3, Effect::DoubleRoundedRectDropShadow),
            (4, Effect::VolumeSliderGradient),
        ] {
            assert_eq!(Effect::from_id(id), Some(expected));
            assert_eq!(Effect::from_name(expected.as_str()), Some(expected));
        }
        assert_eq!(Effect::from_id(0), None);
        assert_eq!(Effect::from_name("UnknownEffect"), None);
    }

    #[test]
    fn effects_url_filters_null_rejects_underscore_and_roundtrips() {
        let mut props = EffectProperties::new();
        props.insert("rectWidth".to_string(), EffectProperty::Int(12));
        props.insert("rectHeight".to_string(), EffectProperty::Int(12));
        props.insert("viewportWidth".to_string(), EffectProperty::Int(16));
        props.insert("viewportHeight".to_string(), EffectProperty::Int(16));
        props.insert("blurRadius".to_string(), EffectProperty::Real(2.0));
        props.insert(
            "color".to_string(),
            EffectProperty::Color(EffectColor::from_rgba(10, 20, 30, 200)),
        );
        props.insert("ignoredNull".to_string(), EffectProperty::Null);

        let url = Effects::try_url(Effect::RoundedRectDropShadow, &props)
            .expect("valid properties should produce URL");
        assert!(url.starts_with("image://effects/RoundedRectDropShadow?"));
        assert!(!url.contains("ignoredNull"));

        let provider = EffectsImageProvider::new();
        assert_eq!(provider.image_type(), ImageProviderType::Image);
        assert_eq!(
            provider.flags(),
            ImageProviderFlags::FORCE_ASYNCHRONOUS_IMAGE_LOADING
        );

        let mut out_size = EffectSize::default();
        let img = provider.request_image(&url, &mut out_size, EffectSize::new(16, 16));
        assert_eq!(out_size, EffectSize::new(16, 16));
        assert!(!img.is_null());
        // Center pixel must retain non-zero alpha after drop-shadow generation.
        let center = img.pixel(8, 8).unwrap();
        assert!(center[3] > 0);

        // Leading underscore keys must be rejected by try_url.
        props.insert("_internal".to_string(), EffectProperty::Int(1));
        assert!(matches!(
            Effects::try_url(Effect::RectDropShadow, &props),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn provider_handles_empty_size_and_volume_slider_gradient() {
        let provider = EffectsImageProvider::new();
        let mut out_size = EffectSize::new(10, 10);
        let empty = provider.request_image(
            "RectDropShadow?rectWidth=8&rectHeight=8",
            &mut out_size,
            EffectSize::new(0, 16),
        );
        assert!(empty.is_null());
        assert_eq!(out_size, EffectSize::new(0, 0));

        let mut props = EffectProperties::new();
        props.insert("maximum".to_string(), EffectProperty::Int(200));
        props.insert(
            "sliderColors".to_string(),
            EffectProperty::from("20;40;60;80;100;120;200;100;50;255;0;0"),
        );
        props.insert("muted".to_string(), EffectProperty::Bool(false));
        let url = Effects::url(Effect::VolumeSliderGradient, &props);

        let grad = provider
            .try_request_image(&url, EffectSize::new(16, 4))
            .expect("valid volume slider gradient");
        assert_eq!(grad.size(), EffectSize::new(16, 4));
        assert_eq!(grad.pixel(0, 0), Some([20, 40, 60, 255]));
        assert_eq!(grad.pixel(15, 3), Some([255, 0, 0, 255]));
    }
}
