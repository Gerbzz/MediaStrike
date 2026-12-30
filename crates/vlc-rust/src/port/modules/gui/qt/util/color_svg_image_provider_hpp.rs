//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/color_svg_image_provider.hpp`
//! (with behavioral fidelity to its paired `color_svg_image_provider.cpp` implementation).
//!
//! Upstream copyright and license provenance:
//! Copyright (C) 2022 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::BTreeMap;
use std::fmt;
use std::fs;

/// Query key specifying the source SVG path (`PATH_KEY`).
pub const PATH_KEY: &str = "_res_PATH";
/// Query key specifying the background fill color (`BACKGROUND_KEY`).
pub const BACKGROUND_KEY: &str = "_res_BG";
/// Query key specifying replacement for primary placeholder color `#FF00FF` (`COLOR1_KEY`).
pub const COLOR1_KEY: &str = "_res_C1";
/// Query key specifying replacement for secondary placeholder color `#00FFFF` (`COLOR2_KEY`).
pub const COLOR2_KEY: &str = "_res_C2";
/// Query key specifying replacement for accent placeholder color `#FF8800` (`COLOR_ACCENT_KEY`).
pub const COLOR_ACCENT_KEY: &str = "_res_ACCENT";

/// Default magenta placeholder color token replaced by [`COLOR1_KEY`].
pub const COLOR1_PLACEHOLDER: &str = "#FF00FF";
/// Default cyan placeholder color token replaced by [`COLOR2_KEY`].
pub const COLOR2_PLACEHOLDER: &str = "#00FFFF";
/// Default orange placeholder color token replaced by [`COLOR_ACCENT_KEY`].
pub const COLOR_ACCENT_PLACEHOLDER: &str = "#FF8800";

/// Default fallback SVG rasterization dimensions when an invalid size is requested.
pub const DEFAULT_SVG_SIZE: SvgSize = SvgSize {
    width: 256,
    height: 256,
};

/// ARGB color representation mirroring `QColor` usage in the SVG color provider.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SvgColor {
    pub a: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl SvgColor {
    /// Creates an opaque RGB color (`a = 255`).
    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { a: 255, r, g, b }
    }

    /// Creates an RGBA color.
    pub const fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { a, r, g, b }
    }

    /// Parses `#RGB`, `#RGBA`/`#ARGB` (Qt `#AARRGGBB` and `#RRGGBB` conventions),
    /// or basic CSS/Qt color names into an [`SvgColor`].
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
                    // Qt `QColor::name(QColor::HexArgb)` uses `#AARRGGBB`.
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
            "orange" => Ok(Self::from_rgb(255, 165, 0)),
            "purple" => Ok(Self::from_rgb(128, 0, 128)),
            "gray" | "grey" => Ok(Self::from_rgb(128, 128, 128)),
            "transparent" => Ok(Self::from_rgba(0, 0, 0, 0)),
            _ => Err(VlcError::InvalidArg(format!(
                "unrecognized color specification '{trimmed}'"
            ))),
        }
    }

    /// Formats the color as `#rrggbb` (`QColor::HexRgb`).
    pub fn to_hex_rgb(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }

    /// Formats the color as `#aarrggbb` (`QColor::HexArgb`).
    pub fn to_hex_argb(self) -> String {
        format!("#{:02x}{:02x}{:02x}{:02x}", self.a, self.r, self.g, self.b)
    }
}

impl fmt::Display for SvgColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.a == 255 {
            write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            write!(f, "#{:02x}{:02x}{:02x}{:02x}", self.a, self.r, self.g, self.b)
        }
    }
}

/// 2D integer image dimensions mirroring `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SvgSize {
    pub width: i32,
    pub height: i32,
}

impl SvgSize {
    /// Creates a new size.
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    /// Returns `true` when both `width` and `height` are non-negative (`QSize::isValid`).
    pub const fn is_valid(self) -> bool {
        self.width >= 0 && self.height >= 0
    }

    /// Returns `true` when either dimension is `<= 0` (`QSize::isEmpty`).
    pub const fn is_empty(self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Computes scaled dimensions preserving aspect ratio if one axis is `0`,
    /// matching Qt's `QImageReader` scaling behavior in `SVGColorImageReader::execute`.
    pub fn resolve_scaled(self, natural: SvgSize) -> VlcResult<SvgSize> {
        if !self.is_valid() {
            return Err(VlcError::InvalidArg("invalid size requested".to_string()));
        }
        if self.width == 0 && self.height == 0 {
            return Ok(natural);
        }
        if self.width == 0 {
            if natural.height <= 0 || natural.width <= 0 {
                return Err(VlcError::InvalidArg(
                    "cannot preserve aspect ratio with non-positive natural size".to_string(),
                ));
            }
            let w = ((self.height as f64) * (natural.width as f64 / natural.height as f64)) as i32;
            return Ok(SvgSize::new(w, self.height));
        }
        if self.height == 0 {
            if natural.height <= 0 || natural.width <= 0 {
                return Err(VlcError::InvalidArg(
                    "cannot preserve aspect ratio with non-positive natural size".to_string(),
                ));
            }
            let h = ((self.width as f64) * (natural.height as f64 / natural.width as f64)) as i32;
            return Ok(SvgSize::new(self.width, h));
        }
        Ok(self)
    }
}

/// Typed substitution values accepted by [`SvgColorImageBuilder::any`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum SvgAnyValue {
    Color(SvgColor),
    String(String),
}

/// Result of colorizing an SVG document: substituted UTF-8 bytes and optional background color.
pub type ColorizedSvg = (Vec<u8>, Option<SvgColor>);

/// Reads an SVG file at `filename` and applies `replacements`, mirroring
/// `colorizeSvg(const QString& filename, const QList<QPair<QString, QString>>& replacements)`.
pub fn colorize_svg(filename: &str, replacements: &[(String, String)]) -> VlcResult<ColorizedSvg> {
    let raw = fs::read_to_string(filename)
        .map_err(|err| VlcError::Io(format!("SVGColorizer: cannot open '{filename}': {err}")))?;
    Ok(colorize_svg_content(&raw, replacements))
}

/// Performs case-insensitive SVG token substitution and background extraction on in-memory
/// SVG text without filesystem I/O.
pub fn colorize_svg_content(svg_content: &str, replacements: &[(String, String)]) -> ColorizedSvg {
    let mut data_str = svg_content.to_string();
    let mut background_color: Option<SvgColor> = None;

    for (key, value) in replacements {
        if key == PATH_KEY {
            continue;
        } else if key == BACKGROUND_KEY {
            if let Ok(color) = SvgColor::parse(value) {
                background_color = Some(color);
            }
        } else if let Some(placeholder) = predefined_placeholder(key) {
            data_str = replace_case_insensitive(&data_str, placeholder, value);
        } else {
            data_str = replace_case_insensitive(&data_str, key, value);
        }
    }

    (data_str.into_bytes(), background_color)
}

/// Returns the predefined placeholder color hex token for a known substitution key.
pub const fn predefined_placeholder(key: &str) -> Option<&'static str> {
    if str_eq(key, COLOR1_KEY) {
        Some(COLOR1_PLACEHOLDER)
    } else if str_eq(key, COLOR2_KEY) {
        Some(COLOR2_PLACEHOLDER)
    } else if str_eq(key, COLOR_ACCENT_KEY) {
        Some(COLOR_ACCENT_PLACEHOLDER)
    } else {
        None
    }
}

/// Asynchronous image request descriptor mirroring `QQuickImageResponse` returned by
/// [`SvgColorImageImageProvider::request_image_response`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SvgImageResponse {
    pub file_path: String,
    pub requested_size: SvgSize,
    pub replacements: Vec<(String, String)>,
    pub cancelled: bool,
    pub error: Option<String>,
}

impl SvgImageResponse {
    /// Creates a new pending response, normalizing invalid sizes to [`DEFAULT_SVG_SIZE`].
    pub fn new(
        file_path: impl Into<String>,
        replacements: Vec<(String, String)>,
        requested_size: SvgSize,
    ) -> Self {
        let normalized_size = if requested_size.is_valid() {
            requested_size
        } else {
            DEFAULT_SVG_SIZE
        };
        Self {
            file_path: file_path.into(),
            requested_size: normalized_size,
            replacements,
            cancelled: false,
            error: None,
        }
    }

    /// Cancels this image response request.
    pub fn cancel(&mut self) {
        self.cancelled = true;
    }

    /// Executes the SVG colorization step synchronously for the configured `file_path`.
    pub fn execute_colorize(&mut self) -> VlcResult<ColorizedSvg> {
        if self.cancelled {
            let msg = "request cancelled".to_string();
            self.error = Some(msg.clone());
            return Err(VlcError::Generic(msg));
        }
        if !self.requested_size.is_valid() {
            let msg = "invalid size requested".to_string();
            self.error = Some(msg.clone());
            return Err(VlcError::InvalidArg(msg));
        }
        match colorize_svg(&self.file_path, &self.replacements) {
            Ok((bytes, bg)) if !bytes.is_empty() => Ok((bytes, bg)),
            Ok(_) => {
                let msg = "file can't be opened or is empty".to_string();
                self.error = Some(msg.clone());
                Err(VlcError::Io(msg))
            }
            Err(err) => {
                self.error = Some(err.to_string());
                Err(err)
            }
        }
    }

    /// Returns the last error string, if any.
    pub fn error_string(&self) -> Option<&str> {
        self.error.as_deref()
    }
}

/// Image provider resolving `image://svgcolor/?...` URIs, mirroring
/// `SVGColorImageImageProvider`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct SvgColorImageImageProvider;

impl SvgColorImageImageProvider {
    /// QML image provider identifier (`"svgcolor"`).
    pub const PROVIDER_ID: &'static str = "svgcolor";

    /// Parses `id` and `requested_size` into an [`SvgImageResponse`], returning `None`
    /// if the query does not contain [`PATH_KEY`].
    pub fn request_image_response(
        &self,
        id: &str,
        requested_size: SvgSize,
    ) -> Option<SvgImageResponse> {
        let query_items = parse_url_query(id);
        let path_val = query_items
            .iter()
            .find(|(k, _)| k == PATH_KEY)
            .map(|(_, v)| v.as_str())?;

        let local_path = url_to_local_file_or_qrc(path_val);
        Some(SvgImageResponse::new(local_path, query_items, requested_size))
    }
}

/// Fluent URI builder for colorized SVGs, mirroring `SVGColorImageBuilder`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SvgColorImageBuilder {
    query: Vec<(String, String)>,
}

impl SvgColorImageBuilder {
    /// Creates a new builder initialized with `path` under [`PATH_KEY`].
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            query: vec![(PATH_KEY.to_string(), path.into())],
        }
    }

    /// Generates an `image://svgcolor/?...` URI usable by image elements.
    pub fn uri(&self) -> String {
        let encoded = encode_query(&self.query);
        format!("image://{}/?{}", SvgColorImageImageProvider::PROVIDER_ID, encoded)
    }

    /// Replaces `#FF00FF` (magenta) with `c1` (RGB hex).
    pub fn color1(&mut self, c1: SvgColor) -> &mut Self {
        self.query
            .push((COLOR1_KEY.to_string(), c1.to_hex_rgb()));
        self
    }

    /// Replaces `#00FFFF` (cyan) with `c2` (RGB hex).
    pub fn color2(&mut self, c2: SvgColor) -> &mut Self {
        self.query
            .push((COLOR2_KEY.to_string(), c2.to_hex_rgb()));
        self
    }

    /// Replaces `#FF8800` (orange) with `c2` (RGB hex).
    pub fn accent(&mut self, c2: SvgColor) -> &mut Self {
        self.query
            .push((COLOR_ACCENT_KEY.to_string(), c2.to_hex_rgb()));
        self
    }

    /// Fills the image background with `bg` (RGBA/ARGB hex, transparent by default).
    pub fn background(&mut self, bg: SvgColor) -> &mut Self {
        self.query
            .push((BACKGROUND_KEY.to_string(), bg.to_hex_argb()));
        self
    }

    /// Replaces any arbitrary key/value pairs supplied in `map`.
    pub fn any(&mut self, map: &BTreeMap<String, SvgAnyValue>) -> &mut Self {
        for (key, val) in map {
            match val {
                SvgAnyValue::Color(c) => {
                    self.query.push((key.clone(), c.to_hex_rgb()));
                }
                SvgAnyValue::String(s) => {
                    self.query.push((key.clone(), s.clone()));
                }
            }
        }
        self
    }

    /// Returns the accumulated raw query pairs.
    pub fn query_items(&self) -> &[(String, String)] {
        &self.query
    }
}

/// QML singleton facade for creating [`SvgColorImageBuilder`] instances, mirroring
/// `SVGColorImage`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct SvgColorImage;

impl SvgColorImage {
    /// Creates a new `SvgColorImage` singleton handle.
    pub const fn new() -> Self {
        Self
    }

    /// Creates an [`SvgColorImageBuilder`] for the SVG artwork at `path`.
    pub fn colorize(path: impl Into<String>) -> SvgColorImageBuilder {
        SvgColorImageBuilder::new(path)
    }
}

const fn str_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut i = 0;
    while i < ab.len() {
        if ab[i] != bb[i] {
            return false;
        }
        i += 1;
    }
    true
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

fn replace_case_insensitive(haystack: &str, needle: &str, replacement: &str) -> String {
    if needle.is_empty() {
        return haystack.to_string();
    }

    // Fast path for pure-ASCII patterns (all hex colors and typical SVG tokens).
    if needle.is_ascii() && haystack.is_ascii() {
        let h_bytes = haystack.as_bytes();
        let n_bytes = needle.as_bytes();
        let mut out = String::with_capacity(haystack.len());
        let mut i = 0;
        while i + n_bytes.len() <= h_bytes.len() {
            if h_bytes[i..i + n_bytes.len()].eq_ignore_ascii_case(n_bytes) {
                out.push_str(replacement);
                i += n_bytes.len();
            } else {
                out.push(h_bytes[i] as char);
                i += 1;
            }
        }
        out.push_str(&haystack[i..]);
        return out;
    }

    // General UTF-8 path using character-boundary slicing and lowercase comparison.
    let needle_lower = needle.to_lowercase();
    let mut out = String::with_capacity(haystack.len());
    let mut pos = 0;
    while pos < haystack.len() {
        let rest = &haystack[pos..];
        let mut matched_len = None;
        let mut probe_len = 0;
        for ch in rest.chars() {
            probe_len += ch.len_utf8();
            if rest[..probe_len].to_lowercase() == needle_lower {
                matched_len = Some(probe_len);
                break;
            }
            if probe_len > needle_lower.len() * 4 {
                break;
            }
        }
        if let Some(len) = matched_len {
            out.push_str(replacement);
            pos += len;
        } else if let Some(ch) = rest.chars().next() {
            out.push(ch);
            pos += ch.len_utf8();
        } else {
            break;
        }
    }
    out
}

fn url_to_local_file_or_qrc(url: &str) -> String {
    if let Some(rest) = url.strip_prefix("qrc://") {
        if rest.starts_with('/') {
            format!(":{rest}")
        } else {
            format!(":/{rest}")
        }
    } else if let Some(rest) = url.strip_prefix("file://") {
        rest.to_string()
    } else {
        url.to_string()
    }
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

fn encode_query(items: &[(String, String)]) -> String {
    items
        .iter()
        .map(|(k, v)| format!("{}={}", percent_encode(k), percent_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

fn parse_url_query(id: &str) -> Vec<(String, String)> {
    let query_part = match id.split_once('?') {
        Some((_, q)) => q,
        None => id,
    };
    let query_part = query_part.split('#').next().unwrap_or(query_part);
    if query_part.is_empty() {
        return Vec::new();
    }
    query_part
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((k, v)) => (percent_decode(k), percent_decode(v)),
            None => (percent_decode(pair), String::new()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_generates_encoded_uri_and_roundtrips_via_provider() {
        let mut custom = BTreeMap::new();
        custom.insert(
            "currentColor".to_string(),
            SvgAnyValue::Color(SvgColor::from_rgb(16, 32, 48)),
        );
        custom.insert(
            "stroke-width".to_string(),
            SvgAnyValue::String("2px".to_string()),
        );

        let mut builder = SvgColorImage::colorize("qrc:///icons/play.svg");
        let uri = builder
            .color1(SvgColor::from_rgb(0x11, 0x22, 0x33))
            .color2(SvgColor::from_rgb(0x44, 0x55, 0x66))
            .accent(SvgColor::from_rgb(0xaa, 0xbb, 0xcc))
            .background(SvgColor::from_rgba(0x10, 0x20, 0x30, 0x80))
            .any(&custom)
            .uri();

        assert!(uri.starts_with("image://svgcolor/?"));
        let provider = SvgColorImageImageProvider;
        let resp = provider
            .request_image_response(&uri, SvgSize::new(64, 64))
            .expect("provider should parse builder URI");
        assert_eq!(resp.file_path, ":/icons/play.svg");
        assert_eq!(resp.requested_size, SvgSize::new(64, 64));
        assert!(resp
            .replacements
            .contains(&(COLOR1_KEY.to_string(), "#112233".to_string())));
        assert!(resp
            .replacements
            .contains(&(BACKGROUND_KEY.to_string(), "#80102030".to_string())));
    }

    #[test]
    fn provider_returns_none_when_path_key_missing() {
        let provider = SvgColorImageImageProvider;
        assert!(provider
            .request_image_response("?_res_C1=%23ffffff", SvgSize::new(32, 32))
            .is_none());
    }

    #[test]
    fn colorize_svg_content_performs_case_insensitive_substitutions_and_bg() {
        let svg = r##"<svg><rect fill="#ff00ff"/><circle stroke="#00FfFf"/><path fill="#ff8800" opacity="1"/></svg>"##;
        let replacements = vec![
            (PATH_KEY.to_string(), "/ignored/path.svg".to_string()),
            (COLOR1_KEY.to_string(), "#123456".to_string()),
            (COLOR2_KEY.to_string(), "#abcdef".to_string()),
            (COLOR_ACCENT_KEY.to_string(), "#fedcba".to_string()),
            (BACKGROUND_KEY.to_string(), "#80ff0000".to_string()),
            ("OPACITY=\"1\"".to_string(), "opacity=\"0.5\"".to_string()),
        ];

        let (bytes, bg) = colorize_svg_content(svg, &replacements);
        let text = String::from_utf8(bytes).expect("valid utf-8");
        assert_eq!(
            text,
            r##"<svg><rect fill="#123456"/><circle stroke="#abcdef"/><path fill="#fedcba" opacity="0.5"/></svg>"##
        );
        assert_eq!(bg, Some(SvgColor::from_rgba(255, 0, 0, 128)));
    }

    #[test]
    fn size_aspect_scaling_and_invalid_size_fallback() {
        let natural = SvgSize::new(200, 100);
        assert_eq!(
            SvgSize::new(0, 50).resolve_scaled(natural).unwrap(),
            SvgSize::new(100, 50)
        );
        assert_eq!(
            SvgSize::new(100, 0).resolve_scaled(natural).unwrap(),
            SvgSize::new(100, 50)
        );
        assert!(SvgSize::new(-1, 50).resolve_scaled(natural).is_err());

        let resp = SvgImageResponse::new("icon.svg", Vec::new(), SvgSize::new(-5, -5));
        assert_eq!(resp.requested_size, DEFAULT_SVG_SIZE);
    }
}
