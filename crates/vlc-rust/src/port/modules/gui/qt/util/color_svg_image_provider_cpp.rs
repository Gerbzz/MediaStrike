//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/color_svg_image_provider.cpp`
//! (with declarations from `modules/gui/qt/util/color_svg_image_provider.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2022 VLC authors and VideoLAN.
//! Licensed under GPL-2.0-or-later (and compatible with upstream VLC LGPL-2.1-or-later /
//! GPL-2.0-or-later dual/module licensing).

use std::collections::BTreeMap;
use std::fmt;
use std::fs;

use crate::prelude::*;

/// Query parameter key carrying the source SVG file path/URL (`PATH_KEY`).
pub const PATH_KEY: &str = "_res_PATH";
/// Query parameter key carrying the background fill color (`BACKGROUND_KEY`).
pub const BACKGROUND_KEY: &str = "_res_BG";
/// Query parameter key replacing magenta `#FF00FF` (`COLOR1_KEY`).
pub const COLOR1_KEY: &str = "_res_C1";
/// Query parameter key replacing cyan `#00FFFF` (`COLOR2_KEY`).
pub const COLOR2_KEY: &str = "_res_C2";
/// Query parameter key replacing accent orange `#FF8800` (`COLOR_ACCENT_KEY`).
pub const COLOR_ACCENT_KEY: &str = "_res_ACCENT";

/// Image provider scheme identifier (`SVGColorImageImageProvider::providerId`).
pub const PROVIDER_ID: &str = "svgcolor";

/// Default fallback image size when an invalid `Size` is passed to `SvgColorImageReader`.
pub const DEFAULT_SVG_SIZE: Size = Size {
    width: 256,
    height: 256,
};

/// Predefined color substitution keys and their placeholder hex targets (`predefinedSubst`).
pub const PREDEFINED_SUBST: [(&str, &str); 3] = [
    (COLOR1_KEY, "#FF00FF"),
    (COLOR2_KEY, "#00FFFF"),
    (COLOR_ACCENT_KEY, "#FF8800"),
];

/// Looks up a predefined substitution target hex color for `key`.
pub fn predefined_subst_target(key: &str) -> Option<&'static str> {
    for &(k, target) in &PREDEFINED_SUBST {
        if k == key {
            return Some(target);
        }
    }
    None
}

/// 2D integer dimensions mirroring `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Default for Size {
    fn default() -> Self {
        Self::invalid()
    }
}

impl Size {
    /// Creates a `Size` with the given dimensions.
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    /// Creates an invalid `Size` (`width: -1, height: -1`), matching default `QSize()`.
    pub const fn invalid() -> Self {
        Self {
            width: -1,
            height: -1,
        }
    }

    /// Returns `true` if both `width >= 0` and `height >= 0` (`QSize::isValid`).
    pub const fn is_valid(self) -> bool {
        self.width >= 0 && self.height >= 0
    }

    /// Returns `true` if `width <= 0 || height <= 0` (`QSize::isEmpty`).
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }
}

/// RGBA color value mirroring `QColor` parsing and hex formatting.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// Constructs an opaque RGB color.
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// Constructs an RGBA color.
    pub const fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// Constructs an opaque color from normalized `[0.0, 1.0]` floating-point RGB components.
    pub fn from_rgb_f(r: f64, g: f64, b: f64) -> Self {
        let to_u8 = |v: f64| -> u8 {
            if v.is_nan() {
                0
            } else {
                (v.clamp(0.0, 1.0) * 255.0).round() as u8
            }
        };
        Self {
            r: to_u8(r),
            g: to_u8(g),
            b: to_u8(b),
            a: 255,
        }
    }

    /// Parses a color string (`#RGB`, `#RRGGBB`, `#AARRGGBB`, `#RRRGGGBBB`, `#RRRRGGGGBBBB`,
    /// or standard SVG/CSS color names such as `"purple"`, `"blue"`, `"transparent"`).
    pub fn parse(spec: &str) -> Option<Self> {
        let s = spec.trim();
        if s.is_empty() {
            return None;
        }
        if let Some(hex) = s.strip_prefix('#') {
            if !hex.is_ascii() {
                return None;
            }
            return match hex.len() {
                3 => {
                    let r = parse_hex_nibble(hex.as_bytes()[0])?;
                    let g = parse_hex_nibble(hex.as_bytes()[1])?;
                    let b = parse_hex_nibble(hex.as_bytes()[2])?;
                    Some(Self::from_rgb(r * 17, g * 17, b * 17))
                }
                6 => {
                    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    Some(Self::from_rgb(r, g, b))
                }
                8 => {
                    // Qt QColor interprets 8-digit hex strings as #AARRGGBB.
                    let a = u8::from_str_radix(&hex[0..2], 16).ok()?;
                    let r = u8::from_str_radix(&hex[2..4], 16).ok()?;
                    let g = u8::from_str_radix(&hex[4..6], 16).ok()?;
                    let b = u8::from_str_radix(&hex[6..8], 16).ok()?;
                    Some(Self::from_rgba(r, g, b, a))
                }
                9 => {
                    let r = (u16::from_str_radix(&hex[0..3], 16).ok()? >> 4) as u8;
                    let g = (u16::from_str_radix(&hex[3..6], 16).ok()? >> 4) as u8;
                    let b = (u16::from_str_radix(&hex[6..9], 16).ok()? >> 4) as u8;
                    Some(Self::from_rgb(r, g, b))
                }
                12 => {
                    let r = (u16::from_str_radix(&hex[0..4], 16).ok()? >> 8) as u8;
                    let g = (u16::from_str_radix(&hex[4..8], 16).ok()? >> 8) as u8;
                    let b = (u16::from_str_radix(&hex[8..12], 16).ok()? >> 8) as u8;
                    Some(Self::from_rgb(r, g, b))
                }
                _ => None,
            };
        }

        match s.to_ascii_lowercase().as_str() {
            "transparent" => Some(Self::from_rgba(0, 0, 0, 0)),
            "black" => Some(Self::from_rgb(0, 0, 0)),
            "white" => Some(Self::from_rgb(255, 255, 255)),
            "red" => Some(Self::from_rgb(255, 0, 0)),
            "green" => Some(Self::from_rgb(0, 128, 0)),
            "lime" => Some(Self::from_rgb(0, 255, 0)),
            "blue" => Some(Self::from_rgb(0, 0, 255)),
            "yellow" => Some(Self::from_rgb(255, 255, 0)),
            "cyan" | "aqua" => Some(Self::from_rgb(0, 255, 255)),
            "magenta" | "fuchsia" => Some(Self::from_rgb(255, 0, 255)),
            "orange" => Some(Self::from_rgb(255, 165, 0)),
            "purple" => Some(Self::from_rgb(128, 0, 128)),
            "gray" | "grey" => Some(Self::from_rgb(128, 128, 128)),
            "silver" => Some(Self::from_rgb(192, 192, 192)),
            "maroon" => Some(Self::from_rgb(128, 0, 0)),
            "olive" => Some(Self::from_rgb(128, 128, 0)),
            "navy" => Some(Self::from_rgb(0, 0, 128)),
            "teal" => Some(Self::from_rgb(0, 128, 128)),
            _ => None,
        }
    }

    /// Formats as `#rrggbb` (`QColor::HexRgb`).
    pub fn hex_rgb(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// Formats as `#aarrggbb` (`QColor::HexArgb`).
    pub fn hex_argb(self) -> String {
        format!("#{:02x}{:02x}{:02x}{:02x}", self.a, self.r, self.g, self.b)
    }

    /// Packs the color into 32-bit `0xAARRGGBB` pixel order.
    pub const fn to_argb_u32(self) -> u32 {
        ((self.a as u32) << 24) | ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }
}

fn parse_hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Pixel buffer format mirroring Qt's `QImage::Format`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ImageFormat {
    #[default]
    Invalid,
    Rgb32,
    Argb32,
}

/// Decoded/rasterized image buffer mirroring `QImage`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Image {
    pub width: i32,
    pub height: i32,
    pub format: ImageFormat,
    /// Packed `0xAARRGGBB` pixels of length `width * height` (empty when null).
    pub pixels: Vec<u32>,
    /// Colorized SVG payload associated with this rendered surface, when SVG-backed.
    pub svg_payload: Option<Vec<u8>>,
    /// Background color applied during SVG rendering, if any.
    pub background: Option<Color>,
}

impl Image {
    /// Creates an empty/null image (`QImage{}`).
    pub fn null() -> Self {
        Self::default()
    }

    /// Allocates an image with `size` and `format`. If `size` is empty or invalid,
    /// returns a null image (matching `QImage(QSize, Format)`).
    pub fn new(size: Size, format: ImageFormat) -> Self {
        if size.width <= 0 || size.height <= 0 || format == ImageFormat::Invalid {
            return Self::null();
        }
        let count = (size.width as usize).saturating_mul(size.height as usize);
        let default_pixel = match format {
            ImageFormat::Rgb32 => 0xFF00_0000,
            ImageFormat::Argb32 => 0x0000_0000,
            ImageFormat::Invalid => 0,
        };
        Self {
            width: size.width,
            height: size.height,
            format,
            pixels: vec![default_pixel; count],
            svg_payload: None,
            background: None,
        }
    }

    /// Returns `true` if this image has no valid pixel buffer (`QImage::isNull`).
    pub fn is_null(&self) -> bool {
        self.format == ImageFormat::Invalid || self.width <= 0 || self.height <= 0 || self.pixels.is_empty()
    }

    /// Returns the dimensions of the image.
    pub const fn size(&self) -> Size {
        Size::new(self.width, self.height)
    }

    /// Fills every pixel with `color` (`QImage::fill`).
    pub fn fill(&mut self, color: Color) {
        if self.is_null() {
            return;
        }
        let px = match self.format {
            ImageFormat::Rgb32 => Color::from_rgb(color.r, color.g, color.b).to_argb_u32(),
            ImageFormat::Argb32 => color.to_argb_u32(),
            ImageFormat::Invalid => return,
        };
        self.pixels.fill(px);
    }
}

/// Variant value accepted by `SvgColorImageBuilder::any` (`QVariantMap`).
#[derive(Debug, Clone, PartialEq)]
pub enum SvgVariant {
    Color(Color),
    String(String),
    Other(String),
}

impl From<Color> for SvgVariant {
    fn from(c: Color) -> Self {
        Self::Color(c)
    }
}

impl From<&str> for SvgVariant {
    fn from(s: &str) -> Self {
        Self::String(s.to_owned())
    }
}

impl From<String> for SvgVariant {
    fn from(s: String) -> Self {
        Self::String(s)
    }
}

/// Replaces all occurrences of `needle` in `haystack` with `replacement`, case-insensitively
/// (`Qt::CaseInsensitive`).
pub fn replace_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return haystack.to_owned();
    }

    if needle.is_ascii() {
        let hay = haystack.as_bytes();
        let ndl = needle.as_bytes();
        let n = ndl.len();
        if n > hay.len() {
            return haystack.to_owned();
        }
        let mut out = String::with_capacity(haystack.len());
        let mut last = 0usize;
        let mut i = 0usize;
        while i + n <= hay.len() {
            // Because `ndl` is pure ASCII (< 0x80), a byte-wise match guarantees both `i`
            // and `i + n` fall on valid UTF-8 codepoint boundaries.
            if hay[i..i + n].eq_ignore_ascii_case(ndl) {
                out.push_str(&haystack[last..i]);
                out.push_str(replacement);
                i += n;
                last = i;
            } else {
                i += 1;
            }
        }
        out.push_str(&haystack[last..]);
        return out;
    }

    let needle_chars: Vec<char> = needle.chars().flat_map(|c| c.to_lowercase()).collect();
    let hay_chars: Vec<(usize, char)> = haystack.char_indices().collect();
    let mut out = String::with_capacity(haystack.len());
    let mut last_byte = 0usize;
    let mut idx = 0usize;
    while idx < hay_chars.len() {
        let mut matched_end_idx = None;
        let mut hay_ci = idx;
        let mut ndl_ci = 0usize;
        while ndl_ci < needle_chars.len() && hay_ci < hay_chars.len() {
            let mut lower_it = hay_chars[hay_ci].1.to_lowercase();
            let mut ok = true;
            for lc in &mut lower_it {
                if ndl_ci >= needle_chars.len() || lc != needle_chars[ndl_ci] {
                    ok = false;
                    break;
                }
                ndl_ci += 1;
            }
            if !ok {
                break;
            }
            hay_ci += 1;
            if ndl_ci == needle_chars.len() {
                matched_end_idx = Some(hay_ci);
                break;
            }
        }

        if let Some(end_idx) = matched_end_idx {
            let match_start_byte = hay_chars[idx].0;
            let match_end_byte = if end_idx < hay_chars.len() {
                hay_chars[end_idx].0
            } else {
                haystack.len()
            };
            out.push_str(&haystack[last_byte..match_start_byte]);
            out.push_str(replacement);
            last_byte = match_end_byte;
            idx = end_idx;
        } else {
            idx += 1;
        }
    }
    out.push_str(&haystack[last_byte..]);
    out
}

/// Applies color and arbitrary string substitutions to an in-memory UTF-8 SVG document.
///
/// Mirrors the replacement loop of `colorizeSvg` in `color_svg_image_provider.cpp`.
pub fn colorize_svg_str(svg_data: &str, replacements: &[(String, String)]) -> (Vec<u8>, Option<Color>) {
    let mut data_str = svg_data.to_owned();
    let mut background_color = None;

    for (key, value) in replacements {
        if key == PATH_KEY {
            continue;
        } else if key == BACKGROUND_KEY {
            background_color = Color::parse(value);
        } else if let Some(target) = predefined_subst_target(key) {
            data_str = replace_case_insensitive(&data_str, target, value);
        } else {
            data_str = replace_case_insensitive(&data_str, key, value);
        }
    }

    (data_str.into_bytes(), background_color)
}

/// Reads an SVG file from `filename` and applies `replacements`, returning the
/// colorized UTF-8 SVG bytes and optional background color (`colorizeSvg`).
///
/// Returns `(Vec::new(), None)` if the file cannot be opened/read.
pub fn colorize_svg(filename: &str, replacements: &[(String, String)]) -> (Vec<u8>, Option<Color>) {
    let Ok(raw) = fs::read(filename) else {
        return (Vec::new(), None);
    };
    let data_str = String::from_utf8_lossy(&raw);
    colorize_svg_str(&data_str, replacements)
}

/// Fallible variant of [`colorize_svg`] returning a `VlcResult`.
pub fn try_colorize_svg(
    filename: &str,
    replacements: &[(String, String)],
) -> VlcResult<(Vec<u8>, Option<Color>)> {
    let raw = fs::read(filename).map_err(|e| VlcError::Io(format!("{filename}: {e}")))?;
    let data_str = String::from_utf8_lossy(&raw);
    Ok(colorize_svg_str(&data_str, replacements))
}

/// Converts a `file://` or `qrc:` URL into a local filesystem or `:/` resource path,
/// mirroring `QQmlFile::urlToLocalFileOrQrc`.
pub fn url_to_local_file_or_qrc(url: &str) -> String {
    if let Some(rest) = url.strip_prefix("qrc:///") {
        return format!(":/{rest}");
    }
    if let Some(rest) = url.strip_prefix("qrc:/") {
        return format!(":/{rest}");
    }
    if let Some(rest) = url.strip_prefix("file://localhost/") {
        return normalize_file_url_path(rest);
    }
    if let Some(rest) = url.strip_prefix("file:///") {
        return normalize_file_url_path(rest);
    }
    url.to_owned()
}

fn normalize_file_url_path(rest: &str) -> String {
    let bytes = rest.as_bytes();
    // Handle Windows drive paths such as `file:///C:/dir/icon.svg` -> `C:/dir/icon.svg`.
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        rest.to_owned()
    } else {
        format!("/{rest}")
    }
}

/// URL query string builder and parser mirroring `QUrlQuery`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct UrlQuery {
    items: Vec<(String, String)>,
}

impl UrlQuery {
    /// Creates an empty `UrlQuery`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses query parameters from a full URI or query string (`QUrl` -> `QUrlQuery`).
    pub fn from_uri(uri: &str) -> Self {
        let Some((_, after_q)) = uri.split_once('?') else {
            return Self::new();
        };
        let query_part = after_q.split('#').next().unwrap_or(after_q);
        let mut items = Vec::new();
        for pair in query_part.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (raw_k, raw_v) = match pair.split_once('=') {
                Some((k, v)) => (k, v),
                None => (pair, ""),
            };
            items.push((percent_decode(raw_k), percent_decode(raw_v)));
        }
        Self { items }
    }

    /// Appends a `(key, value)` query item (`QUrlQuery::addQueryItem`).
    pub fn add_query_item(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.items.push((key.into(), value.into()));
    }

    /// Returns `true` if any query item matches `key` (`QUrlQuery::hasQueryItem`).
    pub fn has_query_item(&self, key: &str) -> bool {
        self.items.iter().any(|(k, _)| k == key)
    }

    /// Returns the first value matching `key` (`QUrlQuery::queryItemValue`).
    pub fn query_item_value(&self, key: &str) -> Option<&str> {
        self.items
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Returns all `(key, value)` pairs in insertion order (`QUrlQuery::queryItems`).
    pub fn query_items(&self) -> &[(String, String)] {
        &self.items
    }

    /// Serializes query items with RFC 3986 percent-encoding (`QUrl::FullyEncoded`).
    pub fn to_encoded_string(&self) -> String {
        let mut out = String::new();
        for (idx, (k, v)) in self.items.iter().enumerate() {
            if idx > 0 {
                out.push('&');
            }
            out.push_str(&percent_encode(k));
            out.push('=');
            out.push_str(&percent_encode(v));
        }
        out
    }
}

impl fmt::Display for UrlQuery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_encoded_string())
    }
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(hex_upper(b >> 4));
            out.push(hex_upper(b & 0x0F));
        }
    }
    out
}

fn hex_upper(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => '0',
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (parse_hex_nibble(bytes[i + 1]), parse_hex_nibble(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Validates minimal SVG root structure and extracts natural `(width, height)`
/// from `<svg width="..." height="...">` or `viewBox="x y w h"`.
pub fn parse_svg_natural_size(svg_bytes: &[u8]) -> Option<Size> {
    let text = std::str::from_utf8(svg_bytes).ok()?;
    let lower = text.to_ascii_lowercase();
    let svg_pos = lower.find("<svg")?;
    let after_tag = &text[svg_pos..];
    let tag_end = after_tag.find('>')?;
    let open_tag = &after_tag[..tag_end];

    let width = extract_xml_attr(open_tag, "width").and_then(parse_svg_length);
    let height = extract_xml_attr(open_tag, "height").and_then(parse_svg_length);

    if let (Some(w), Some(h)) = (width, height) {
        if w > 0 && h > 0 {
            return Some(Size::new(w, h));
        }
    }

    if let Some(vb) = extract_xml_attr(open_tag, "viewBox").or_else(|| extract_xml_attr(open_tag, "viewbox")) {
        let nums: Vec<f64> = vb
            .split(|c: char| c.is_ascii_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<f64>().ok())
            .collect();
        if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
            return Some(Size::new(nums[2].round() as i32, nums[3].round() as i32));
        }
    }

    Some(DEFAULT_SVG_SIZE)
}

fn extract_xml_attr<'a>(tag: &'a str, attr_name: &str) -> Option<&'a str> {
    let bytes = tag.as_bytes();
    let target = attr_name.as_bytes();
    let mut i = 0usize;
    while i + target.len() < bytes.len() {
        let prev_ok = i == 0 || bytes[i - 1].is_ascii_whitespace();
        if prev_ok && bytes[i..i + target.len()].eq_ignore_ascii_case(target) {
            let mut j = i + target.len();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'=' {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < bytes.len() && (bytes[j] == b'"' || bytes[j] == b'\'') {
                    let quote = bytes[j];
                    let start = j + 1;
                    if let Some(rel_end) = tag[start..].find(quote as char) {
                        return Some(&tag[start..start + rel_end]);
                    }
                }
            }
        }
        i += 1;
    }
    None
}

fn parse_svg_length(raw: &str) -> Option<i32> {
    let trimmed = raw.trim();
    let num_end = trimmed
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+'))
        .unwrap_or(trimmed.len());
    let num_str = &trimmed[..num_end];
    let unit = trimmed[num_end..].trim();
    if unit == "%" {
        return None;
    }
    let val = num_str.parse::<f64>().ok()?;
    if val.is_finite() && val >= 0.0 {
        Some(val.round() as i32)
    } else {
        None
    }
}

/// Computes `scaledSize` from `requested_size` and `natural_size`, preserving aspect ratio
/// when either `width == 0` or `height == 0` (matching `QImageReader` logic in `SVGColorImageReader::execute`).
pub fn compute_scaled_size(requested_size: Size, natural_size: Size) -> Size {
    if requested_size.width == 0 || requested_size.height == 0 {
        if requested_size.width == 0 {
            let w = if natural_size.height > 0 {
                (requested_size.height as f64 * (natural_size.width as f64 / natural_size.height as f64)) as i32
            } else {
                0
            };
            Size::new(w, requested_size.height)
        } else {
            let h = if natural_size.width > 0 {
                (requested_size.width as f64 * (natural_size.height as f64 / natural_size.width as f64)) as i32
            } else {
                0
            };
            Size::new(requested_size.width, h)
        }
    } else {
        requested_size
    }
}

/// Synchronous/async-ready SVG colorizer and raster reader mirroring `SVGColorImageReader`.
#[derive(Debug, Clone)]
pub struct SvgColorImageReader {
    file_name: String,
    error: String,
    requested_size: Size,
    replacements: Vec<(String, String)>,
}

impl SvgColorImageReader {
    /// Creates a new `SvgColorImageReader`. Invalid `requested_size` defaults to `256x256`.
    pub fn new(
        filename: impl Into<String>,
        replacements: Vec<(String, String)>,
        requested_size: Size,
    ) -> Self {
        let size = if requested_size.is_valid() {
            requested_size
        } else {
            DEFAULT_SVG_SIZE
        };
        Self {
            file_name: filename.into(),
            error: String::new(),
            requested_size: size,
            replacements,
        }
    }

    /// Returns the effective requested size.
    pub const fn requested_size(&self) -> Size {
        self.requested_size
    }

    /// Returns the last error message (`SVGColorImageReader::errorString`).
    pub fn error_string(&self) -> &str {
        &self.error
    }

    /// Reads the SVG file from disk, colorizes it, and produces an `Image`
    /// (`SVGColorImageReader::execute`).
    pub fn execute(&mut self) -> Image {
        self.error.clear();
        if self.requested_size.width < 0 || self.requested_size.height < 0 {
            self.error = "invalid size requested".to_owned();
            return Image::null();
        }

        let (svg_bytes, background) = colorize_svg(&self.file_name, &self.replacements);
        if svg_bytes.is_empty() {
            self.error = "file can't be opened".to_owned();
            return Image::null();
        }

        self.render_colorized_svg(&svg_bytes, background)
    }

    /// Executes colorization and rendering directly on in-memory UTF-8 SVG content.
    pub fn execute_from_str(&mut self, svg_data: &str) -> Image {
        self.error.clear();
        if self.requested_size.width < 0 || self.requested_size.height < 0 {
            self.error = "invalid size requested".to_owned();
            return Image::null();
        }

        let (svg_bytes, background) = colorize_svg_str(svg_data, &self.replacements);
        if svg_bytes.is_empty() {
            self.error = "file can't be opened".to_owned();
            return Image::null();
        }

        self.render_colorized_svg(&svg_bytes, background)
    }

    fn render_colorized_svg(&mut self, colorized_svg: &[u8], background: Option<Color>) -> Image {
        let mut image = Image::null();

        if let Some(natural_size) = parse_svg_natural_size(colorized_svg) {
            let scaled_size = compute_scaled_size(self.requested_size, natural_size);
            let target_size = if scaled_size.is_empty() {
                natural_size
            } else {
                scaled_size
            };

            let mut rendered = Image::new(target_size, ImageFormat::Argb32);
            if !rendered.is_null() {
                if let Some(bg) = background {
                    rendered.fill(bg);
                }
                rendered.svg_payload = Some(colorized_svg.to_vec());
                rendered.background = background;
                image = rendered;
            }
        } else {
            self.error = "Svg Image Provider: svg image handler can not read the svg contents, is the file svg specification compliant?".to_owned();
        }

        if image.is_null() {
            if self.error.is_empty() {
                self.error = "Svg Image Provider: unspecified error.".to_owned();
            }
            let mut fallback = Image::new(self.requested_size, ImageFormat::Rgb32);
            if let Some(purple) = Color::parse("purple") {
                fallback.fill(purple);
            }
            return fallback;
        }

        image
    }
}

/// Image response handle mirroring `SVGColorImageResponse`.
#[derive(Debug, Clone)]
pub struct SvgColorImageResponse {
    reader: Option<SvgColorImageReader>,
    result: Image,
    error: String,
    finished: bool,
    cancelled: bool,
}

impl SvgColorImageResponse {
    /// Creates and executes a response for `file_name` with `arguments` and `requested_size`.
    pub fn new(file_name: &str, arguments: Vec<(String, String)>, requested_size: Size) -> Self {
        let mut reader = SvgColorImageReader::new(file_name, arguments, requested_size);
        let result = reader.execute();
        let error = reader.error_string().to_owned();
        Self {
            reader: None,
            result,
            error,
            finished: true,
            cancelled: false,
        }
    }

    /// Creates and executes a response from in-memory SVG source text.
    pub fn from_svg_str(
        svg_data: &str,
        arguments: Vec<(String, String)>,
        requested_size: Size,
    ) -> Self {
        let mut reader = SvgColorImageReader::new("", arguments, requested_size);
        let result = reader.execute_from_str(svg_data);
        let error = reader.error_string().to_owned();
        Self {
            reader: None,
            result,
            error,
            finished: true,
            cancelled: false,
        }
    }

    /// Returns the rendered image if non-null (`SVGColorImageResponse::textureFactory`).
    pub fn image(&self) -> Option<&Image> {
        if self.result.is_null() {
            None
        } else {
            Some(&self.result)
        }
    }

    /// Returns the error description (`SVGColorImageResponse::errorString`).
    pub fn error_string(&self) -> &str {
        if self.result.is_null() && self.error.is_empty() {
            "Unspecified error."
        } else {
            &self.error
        }
    }

    /// Cancels the response and releases any pending reader (`SVGColorImageResponse::cancel`).
    pub fn cancel(&mut self) {
        self.reader = None;
        self.cancelled = true;
        self.finished = true;
    }

    /// Returns `true` if the response has finished.
    pub const fn is_finished(&self) -> bool {
        self.finished
    }

    /// Returns `true` if `cancel()` was called.
    pub const fn is_cancelled(&self) -> bool {
        self.cancelled
    }
}

/// Async image provider mirroring `SVGColorImageImageProvider`.
#[derive(Debug, Default, Copy, Clone)]
pub struct SvgColorImageImageProvider;

impl SvgColorImageImageProvider {
    /// Provider ID (`"svgcolor"`).
    pub const PROVIDER_ID: &'static str = PROVIDER_ID;

    /// Parses `id` as a URL/query and constructs an `SvgColorImageResponse` if `PATH_KEY` is present
    /// (`SVGColorImageImageProvider::requestImageResponse`).
    pub fn request_image_response(&self, id: &str, requested_size: Size) -> Option<SvgColorImageResponse> {
        let query = UrlQuery::from_uri(id);
        let raw_path = query.query_item_value(PATH_KEY)?;
        let file_url = url_to_local_file_or_qrc(raw_path);
        let query_items = query.query_items().to_vec();
        Some(SvgColorImageResponse::new(&file_url, query_items, requested_size))
    }
}

/// Fluent builder for `image://svgcolor/?...` URIs mirroring `SVGColorImageBuilder`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SvgColorImageBuilder {
    query: UrlQuery,
}

impl SvgColorImageBuilder {
    /// Initializes a builder with `PATH_KEY` set to `path`.
    pub fn new(path: impl Into<String>) -> Self {
        let mut query = UrlQuery::new();
        query.add_query_item(PATH_KEY, path);
        Self { query }
    }

    /// Returns the encoded `image://svgcolor/?...` URI (`SVGColorImageBuilder::uri`).
    pub fn uri(&self) -> String {
        format!(
            "image://{}/?{}",
            SvgColorImageImageProvider::PROVIDER_ID,
            self.query.to_encoded_string()
        )
    }

    /// Sets replacement for `#FF00FF` (`SVGColorImageBuilder::color1`).
    pub fn color1(&mut self, c1: Color) -> &mut Self {
        self.query.add_query_item(COLOR1_KEY, c1.hex_rgb());
        self
    }

    /// Sets replacement for `#00FFFF` (`SVGColorImageBuilder::color2`).
    pub fn color2(&mut self, c2: Color) -> &mut Self {
        self.query.add_query_item(COLOR2_KEY, c2.hex_rgb());
        self
    }

    /// Sets replacement for `#FF8800` (`SVGColorImageBuilder::accent`).
    pub fn accent(&mut self, c2: Color) -> &mut Self {
        self.query.add_query_item(COLOR_ACCENT_KEY, c2.hex_rgb());
        self
    }

    /// Sets all entries from `map` (`SVGColorImageBuilder::any`).
    pub fn any(&mut self, map: &BTreeMap<String, SvgVariant>) -> &mut Self {
        for (k, val) in map {
            match val {
                SvgVariant::Color(c) => self.query.add_query_item(k, c.hex_rgb()),
                SvgVariant::String(s) => self.query.add_query_item(k, s),
                SvgVariant::Other(_) => {}
            }
        }
        self
    }

    /// Sets the background RGBA color (`SVGColorImageBuilder::background`).
    pub fn background(&mut self, bg: Color) -> &mut Self {
        self.query.add_query_item(BACKGROUND_KEY, bg.hex_argb());
        self
    }

    /// Exposes the underlying `UrlQuery` for inspection.
    pub fn query(&self) -> &UrlQuery {
        &self.query
    }
}

/// QML singleton factory mirroring `SVGColorImage`.
#[derive(Debug, Default, Copy, Clone)]
pub struct SvgColorImage;

impl SvgColorImage {
    /// Creates a new `SvgColorImage` singleton handle.
    pub const fn new() -> Self {
        Self
    }

    /// Starts building a colorized SVG image URI for `path` (`SVGColorImage::colorize`).
    pub fn colorize(&self, path: impl Into<String>) -> SvgColorImageBuilder {
        SvgColorImageBuilder::new(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_uri_roundtrip_and_query_parsing() {
        let mut extra = BTreeMap::new();
        extra.insert("#123456".to_owned(), SvgVariant::Color(Color::from_rgb(0xAA, 0xBB, 0xCC)));
        extra.insert("currentColor".to_owned(), SvgVariant::String("white".to_owned()));

        let uri = SvgColorImage::new()
            .colorize("qrc:///qt/qml/VLC/Style/play.svg")
            .color1(Color::parse("blue").unwrap())
            .color2(Color::from_rgb_f(0.2, 0.7, 0.0))
            .accent(Color::parse("#FF8800").unwrap())
            .background(Color::from_rgba(16, 32, 48, 128))
            .any(&extra)
            .uri();

        assert!(uri.starts_with("image://svgcolor/?"));

        let query = UrlQuery::from_uri(&uri);
        assert!(query.has_query_item(PATH_KEY));
        assert_eq!(
            url_to_local_file_or_qrc(query.query_item_value(PATH_KEY).unwrap()),
            ":/qt/qml/VLC/Style/play.svg"
        );
        assert_eq!(query.query_item_value(COLOR1_KEY), Some("#0000ff"));
        assert_eq!(query.query_item_value(COLOR2_KEY), Some("#33b300"));
        assert_eq!(query.query_item_value(COLOR_ACCENT_KEY), Some("#ff8800"));
        assert_eq!(query.query_item_value(BACKGROUND_KEY), Some("#80102030"));
        assert_eq!(query.query_item_value("#123456"), Some("#aabbcc"));
        assert_eq!(query.query_item_value("currentColor"), Some("white"));
    }

    #[test]
    fn colorize_svg_case_insensitive_and_background() {
        let svg = r##"<svg width="48" height="48"><path fill="#ff00ff"/><circle stroke="#00FfFf" fill="#ff8800"/><rect fill="CustomTag"/></svg>"##;
        let replacements = vec![
            (PATH_KEY.to_owned(), "/ignored/path.svg".to_owned()),
            (BACKGROUND_KEY.to_owned(), "#80112233".to_owned()),
            (COLOR1_KEY.to_owned(), "#111111".to_owned()),
            (COLOR2_KEY.to_owned(), "#222222".to_owned()),
            (COLOR_ACCENT_KEY.to_owned(), "#333333".to_owned()),
            ("customtag".to_owned(), "#444444".to_owned()),
        ];

        let (out_bytes, bg) = colorize_svg_str(svg, &replacements);
        let out_str = std::str::from_utf8(&out_bytes).unwrap();

        assert_eq!(bg, Some(Color::from_rgba(0x11, 0x22, 0x33, 0x80)));
        assert!(out_str.contains(r##"fill="#111111""##));
        assert!(out_str.contains(r##"stroke="#222222""##));
        assert!(out_str.contains(r##"fill="#333333""##));
        assert!(out_str.contains(r##"fill="#444444""##));
        assert!(!out_str.contains("/ignored/path.svg"));
    }

    #[test]
    fn reader_aspect_ratio_and_fallback_behavior() {
        let svg = r##"<svg viewBox="0 0 200 100"><rect width="200" height="100" fill="#FF00FF"/></svg>"##;
        let resp = SvgColorImageResponse::from_svg_str(
            svg,
            vec![
                (COLOR1_KEY.to_owned(), "#00AA00".to_owned()),
                (BACKGROUND_KEY.to_owned(), "#FF102030".to_owned()),
            ],
            Size::new(0, 50),
        );

        let img = resp.image().expect("valid SVG should render");
        assert_eq!(img.size(), Size::new(100, 50));
        assert_eq!(img.pixels[0], Color::from_rgba(0x10, 0x20, 0x30, 0xFF).to_argb_u32());
        let payload = std::str::from_utf8(img.svg_payload.as_deref().unwrap()).unwrap();
        assert!(payload.contains("#00AA00"));

        // Invalid SVG triggers purple fallback image with error string.
        let bad = SvgColorImageResponse::from_svg_str("not an svg document", vec![], Size::invalid());
        let fallback = bad.image().expect("invalid SVG produces purple fallback");
        assert_eq!(fallback.size(), DEFAULT_SVG_SIZE);
        assert_eq!(fallback.format, ImageFormat::Rgb32);
        assert_eq!(fallback.pixels[0], Color::from_rgb(128, 0, 128).to_argb_u32());
        assert!(bad.error_string().contains("svg specification compliant"));
    }

    #[test]
    fn provider_rejects_missing_path_and_handles_missing_file() {
        let provider = SvgColorImageImageProvider;
        assert!(provider.request_image_response("image://svgcolor/?_res_C1=%23ffffff", Size::new(32, 32)).is_none());

        let mut resp = provider
            .request_image_response(
                "image://svgcolor/?_res_PATH=%2Fnonexistent%2Fvlc_missing_icon_test.svg",
                Size::new(32, 32),
            )
            .expect("PATH_KEY present returns response");
        assert!(resp.image().is_none());
        assert_eq!(resp.error_string(), "file can't be opened");
        resp.cancel();
        assert!(resp.is_cancelled());
        assert!(resp.is_finished());
    }
}
