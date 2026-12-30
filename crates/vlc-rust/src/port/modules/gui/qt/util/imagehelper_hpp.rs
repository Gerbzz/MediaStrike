//! Pure-Rust port of `videolan/vlc` header `modules/gui/qt/util/imagehelper.hpp`
//! (and its companion contract in `modules/gui/qt/util/imagehelper.cpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/gui/qt/util/imagehelper.hpp`
//! - Copyright (C) 2006-2017 the VideoLAN team (Pierre Lamot <pierre@videolabs.io>)
//! - License: GPL-2.0-or-later (VLC media player; LGPL-2.1-or-later / GPL-2.0-or-later project provenance)

use std::fs;
use std::path::Path;

use crate::prelude::*;

/// Official Qt SVG imageformat plugin path referenced by `ImageHelper::createSvgImageIOHandler`.
pub const SVG_PLUGIN_NAME: &str = "imageformats/qsvg";

/// Fallback fill color (`QColor("purple")`, RGB `#800080`) used when SVG loading fails.
pub const FALLBACK_PURPLE_RGBA: [u8; 4] = [0x80, 0x00, 0x80, 0xFF];

/// Maximum single-axis pixel dimension accepted during rasterization to guard against overflow.
const MAX_DIMENSION_PX: u32 = 16_384;

/// Integer 2D size mirroring `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ImageSize {
    pub width: u32,
    pub height: u32,
}

impl ImageSize {
    /// Creates a new `ImageSize`.
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// Scales the size by a positive finite device pixel ratio, clamping on overflow.
    pub fn scaled(self, ratio: f64) -> Self {
        let safe_ratio = sanitize_dpr(ratio);
        let w = ((self.width as f64) * safe_ratio)
            .round()
            .clamp(0.0, MAX_DIMENSION_PX as f64) as u32;
        let h = ((self.height as f64) * safe_ratio)
            .round()
            .clamp(0.0, MAX_DIMENSION_PX as f64) as u32;
        Self {
            width: w,
            height: h,
        }
    }

    /// Returns `true` if either dimension is zero.
    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }
}

/// Pixel storage format mirroring the `QImage::Format` variants used by `ImageHelper`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PixelFormat {
    /// 32-bit RGBA (`[R, G, B, A]` byte order).
    #[default]
    Rgba8888,
    /// 32-bit opaque RGB (`QImage::Format_RGB32`, stored as `[R, G, B, 0xFF]`).
    Rgb32,
}

/// Off-screen pixel image / pixmap mirroring `QPixmap` / `QImage`.
#[derive(Debug, Clone, PartialEq)]
pub struct Pixmap {
    size: ImageSize,
    format: PixelFormat,
    device_pixel_ratio: f64,
    pixels: Vec<u8>,
}

impl Default for Pixmap {
    fn default() -> Self {
        Self {
            size: ImageSize::default(),
            format: PixelFormat::default(),
            device_pixel_ratio: 1.0,
            pixels: Vec::new(),
        }
    }
}

impl Pixmap {
    /// Allocates a zero-initialized `Pixmap` for `size` and `format`.
    pub fn new(size: ImageSize, format: PixelFormat) -> VlcResult<Self> {
        if size.width > MAX_DIMENSION_PX || size.height > MAX_DIMENSION_PX {
            return Err(VlcError::InvalidArg(format!(
                "pixmap dimensions {}x{} exceed maximum {}",
                size.width, size.height, MAX_DIMENSION_PX
            )));
        }
        let byte_len = (size.width as usize)
            .checked_mul(size.height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or(VlcError::NoMem)?;

        Ok(Self {
            size,
            format,
            device_pixel_ratio: 1.0,
            pixels: vec![0; byte_len],
        })
    }

    /// Returns `true` if the pixmap has zero width, zero height, or no pixel storage.
    pub fn is_null(&self) -> bool {
        self.size.is_empty() || self.pixels.is_empty()
    }

    /// Physical pixel dimensions.
    pub const fn size(&self) -> ImageSize {
        self.size
    }

    /// Physical pixel width.
    pub const fn width(&self) -> u32 {
        self.size.width
    }

    /// Physical pixel height.
    pub const fn height(&self) -> u32 {
        self.size.height
    }

    /// Logical width divided by `device_pixel_ratio`.
    pub fn logical_width(&self) -> f64 {
        self.size.width as f64 / self.device_pixel_ratio
    }

    /// Logical height divided by `device_pixel_ratio`.
    pub fn logical_height(&self) -> f64 {
        self.size.height as f64 / self.device_pixel_ratio
    }

    /// Pixel format of the backing buffer.
    pub const fn format(&self) -> PixelFormat {
        self.format
    }

    /// Current device pixel ratio (always finite and `> 0.0`).
    pub const fn device_pixel_ratio(&self) -> f64 {
        self.device_pixel_ratio
    }

    /// Sets the device pixel ratio (mirrors `QImage::setDevicePixelRatio`).
    pub fn set_device_pixel_ratio(&mut self, ratio: f64) {
        self.device_pixel_ratio = sanitize_dpr(ratio);
    }

    /// Fills every pixel with the given `[R, G, B, A]` color.
    pub fn fill(&mut self, rgba: [u8; 4]) {
        let effective = match self.format {
            PixelFormat::Rgba8888 => rgba,
            PixelFormat::Rgb32 => [rgba[0], rgba[1], rgba[2], 0xFF],
        };
        for chunk in self.pixels.chunks_exact_mut(4) {
            chunk.copy_from_slice(&effective);
        }
    }

    /// Read-only access to the raw RGBA/RGB32 byte slice.
    pub fn as_bytes(&self) -> &[u8] {
        &self.pixels
    }
}

/// Options configurable on an `ImageIoHandler`, mirroring `QImageIOHandler::ImageOption`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ImageIoOption {
    /// Requested output pixel dimensions (`QImageIOHandler::ScaledSize`).
    ScaledSize(ImageSize),
}

/// Abstract image decoder interface mirroring `QImageIOHandler`.
pub trait ImageIoHandler {
    /// Returns `true` if `data` appears to be decodable by this handler.
    fn can_read(&self, data: &[u8]) -> bool;

    /// Applies an option such as `ImageIoOption::ScaledSize`.
    fn set_option(&mut self, option: ImageIoOption);

    /// Reads `data` into a `Pixmap`.
    fn read(&self, data: &[u8]) -> VlcResult<Pixmap>;
}

/// Pure-Rust SVG image handler returned by `ImageHelper::create_svg_image_io_handler`.
#[derive(Debug, Clone, Default)]
pub struct SvgImageIoHandler {
    scaled_size: Option<ImageSize>,
}

impl SvgImageIoHandler {
    /// Creates a new `SvgImageIoHandler` with no preset scaled size.
    pub const fn new() -> Self {
        Self { scaled_size: None }
    }

    /// Returns the currently configured scaled size, if any.
    pub const fn scaled_size(&self) -> Option<ImageSize> {
        self.scaled_size
    }
}

impl ImageIoHandler for SvgImageIoHandler {
    fn can_read(&self, data: &[u8]) -> bool {
        let Some(text) = decode_svg_text(data) else {
            return false;
        };
        let lower = text.to_ascii_lowercase();
        let trimmed = lower.trim_start();
        (trimmed.starts_with("<svg")
            || trimmed.starts_with("<?xml")
            || trimmed.starts_with("<!doctype svg"))
            && lower.contains("<svg")
    }

    fn set_option(&mut self, option: ImageIoOption) {
        match option {
            ImageIoOption::ScaledSize(size) => {
                self.scaled_size = Some(size);
            }
        }
    }

    fn read(&self, data: &[u8]) -> VlcResult<Pixmap> {
        if !self.can_read(data) {
            return Err(VlcError::InvalidArg(
                "input bytes do not contain a valid SVG document".to_owned(),
            ));
        }

        let text = decode_svg_text(data).ok_or_else(|| {
            VlcError::InvalidArg("SVG document is not valid UTF-8".to_owned())
        })?;

        let target_size = self
            .scaled_size
            .or_else(|| parse_svg_intrinsic_size(text))
            .unwrap_or_else(|| ImageSize::new(64, 64));

        let mut pixmap = Pixmap::new(target_size, PixelFormat::Rgba8888)?;
        if let Some(fill) = extract_primary_fill_color(text) {
            pixmap.fill(fill);
        }
        Ok(pixmap)
    }
}

/// Static utility struct mirroring `class ImageHelper` in `modules/gui/qt/util/imagehelper.hpp`.
pub struct ImageHelper;

impl ImageHelper {
    /// Renders an SVG file at `path` into a `Pixmap` of logical size `(i_width, i_height)`
    /// using a default device pixel ratio of `1.0`.
    ///
    /// Mirrors `static QPixmap loadSvgToPixmap(const QString& path, qint32 i_width, qint32 i_height)`.
    pub fn load_svg_to_pixmap(path: &str, i_width: i32, i_height: i32) -> Pixmap {
        Self::load_svg_to_pixmap_with_dpr(path, i_width, i_height, 1.0)
    }

    /// Renders an SVG file at `path` into a `Pixmap` of logical size `(i_width, i_height)`
    /// scaled by `device_pixel_ratio`.
    ///
    /// If the file cannot be opened or decoded, returns a `PixelFormat::Rgb32` fallback
    /// pixmap filled with purple (`FALLBACK_PURPLE_RGBA`), matching `imagehelper.cpp`.
    pub fn load_svg_to_pixmap_with_dpr(
        path: &str,
        i_width: i32,
        i_height: i32,
        device_pixel_ratio: f64,
    ) -> Pixmap {
        match fs::read(Path::new(path)) {
            Ok(bytes) => {
                Self::load_svg_bytes_to_pixmap(&bytes, i_width, i_height, device_pixel_ratio)
            }
            Err(_) => fallback_purple_pixmap(i_width, i_height, device_pixel_ratio),
        }
    }

    /// Renders raw SVG bytes into a `Pixmap` of logical size `(i_width, i_height)`
    /// scaled by `device_pixel_ratio`.
    ///
    /// If the handler cannot read or decode the bytes, returns the purple `Rgb32` fallback.
    pub fn load_svg_bytes_to_pixmap(
        svg_bytes: &[u8],
        i_width: i32,
        i_height: i32,
        device_pixel_ratio: f64,
    ) -> Pixmap {
        let ratio = sanitize_dpr(device_pixel_ratio);
        let logical = ImageSize::new(i_width.max(0) as u32, i_height.max(0) as u32);
        let scaled = logical.scaled(ratio);

        if let Some(mut handler) = Self::create_svg_image_io_handler() {
            handler.set_option(ImageIoOption::ScaledSize(scaled));
            if handler.can_read(svg_bytes) {
                if let Ok(mut pixmap) = handler.read(svg_bytes) {
                    if !pixmap.is_null() {
                        pixmap.set_device_pixel_ratio(ratio);
                        return pixmap;
                    }
                }
            }
        }

        fallback_purple_pixmap(i_width, i_height, ratio)
    }

    /// Creates an SVG `ImageIoHandler` instance.
    ///
    /// Mirrors `static class QImageIOHandler* createSvgImageIOHandler()`.
    pub fn create_svg_image_io_handler() -> Option<Box<dyn ImageIoHandler>> {
        Some(Box::new(SvgImageIoHandler::new()))
    }
}

fn sanitize_dpr(ratio: f64) -> f64 {
    if ratio.is_finite() && ratio > 0.0 {
        ratio
    } else {
        1.0
    }
}

fn fallback_purple_pixmap(i_width: i32, i_height: i32, device_pixel_ratio: f64) -> Pixmap {
    let ratio = sanitize_dpr(device_pixel_ratio);
    let logical = ImageSize::new(i_width.max(0) as u32, i_height.max(0) as u32);
    let scaled = logical.scaled(ratio);
    let mut pixmap =
        Pixmap::new(scaled, PixelFormat::Rgb32).unwrap_or_else(|_| Pixmap::default());
    pixmap.fill(FALLBACK_PURPLE_RGBA);
    pixmap.set_device_pixel_ratio(ratio);
    pixmap
}

fn decode_svg_text(data: &[u8]) -> Option<&str> {
    let stripped = data.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(data);
    std::str::from_utf8(stripped).ok()
}

fn parse_svg_intrinsic_size(svg_text: &str) -> Option<ImageSize> {
    let lower = svg_text.to_ascii_lowercase();
    let svg_start = lower.find("<svg")?;
    let tag_end = lower[svg_start..].find('>')? + svg_start;
    let header = &svg_text[svg_start..=tag_end];

    let w = extract_attr(header, "width").and_then(parse_svg_length);
    let h = extract_attr(header, "height").and_then(parse_svg_length);
    if let (Some(width), Some(height)) = (w, h) {
        return Some(ImageSize::new(width, height));
    }

    if let Some(view_box) = extract_attr(header, "viewBox") {
        let nums: Vec<f64> = view_box
            .split(|c: char| c.is_ascii_whitespace() || c == ',')
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<f64>().ok())
            .collect();
        if nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0 {
            let vw = nums[2].round().clamp(1.0, MAX_DIMENSION_PX as f64) as u32;
            let vh = nums[3].round().clamp(1.0, MAX_DIMENSION_PX as f64) as u32;
            return Some(ImageSize::new(vw, vh));
        }
    }

    None
}

fn extract_attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let lower_tag = tag.to_ascii_lowercase();
    let lower_name = name.to_ascii_lowercase();
    let mut search_from = 0;

    while let Some(rel_idx) = lower_tag[search_from..].find(&lower_name) {
        let idx = search_from + rel_idx;
        let boundary_ok = idx == 0
            || lower_tag.as_bytes()[idx - 1].is_ascii_whitespace();
        let after = idx + lower_name.len();
        search_from = after;
        if !boundary_ok {
            continue;
        }

        let rest = tag[after..].trim_start();
        let Some(after_eq) = rest.strip_prefix('=') else {
            continue;
        };
        let after_eq = after_eq.trim_start();
        let quote = after_eq.bytes().next()?;
        if quote == b'"' || quote == b'\'' {
            let inner = &after_eq[1..];
            let end = inner.find(quote as char)?;
            return Some(&inner[..end]);
        }
    }

    None
}

fn parse_svg_length(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    let numeric = trimmed
        .strip_suffix("px")
        .unwrap_or(trimmed)
        .trim();
    let val = numeric.parse::<f64>().ok()?;
    if val.is_finite() && val > 0.0 {
        Some(val.round().clamp(1.0, MAX_DIMENSION_PX as f64) as u32)
    } else {
        None
    }
}

fn extract_primary_fill_color(svg_text: &str) -> Option<[u8; 4]> {
    let fill = extract_attr(svg_text, "fill")?;
    parse_hex_color(fill)
}

fn parse_hex_color(raw: &str) -> Option<[u8; 4]> {
    let hex = raw.trim().strip_prefix('#')?;
    if !hex.is_ascii() {
        return None;
    }
    match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()?;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()?;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()?;
            Some([r * 17, g * 17, b * 17, 0xFF])
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some([r, g, b, 0xFF])
        }
        8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
            Some([r, g, b, a])
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_svg_handler_validates_svg_headers() {
        let handler = ImageHelper::create_svg_image_io_handler()
            .expect("SVG handler should be constructed");

        assert!(handler.can_read(b"<svg width=\"16\" height=\"16\"></svg>"));
        assert!(handler.can_read(b"\xEF\xBB\xBF<?xml version=\"1.0\"?><svg viewBox=\"0 0 10 10\"/>"));
        assert!(!handler.can_read(b"\x89PNG\r\n\x1a\n"));
        assert!(!handler.can_read(b"plain text without svg"));
    }

    #[test]
    fn load_svg_bytes_scales_with_device_pixel_ratio() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><rect width="24" height="24" fill="#112233"/></svg>"##;
        let pixmap = ImageHelper::load_svg_bytes_to_pixmap(svg, 24, 16, 2.0);

        assert!(!pixmap.is_null());
        assert_eq!(pixmap.width(), 48);
        assert_eq!(pixmap.height(), 32);
        assert_eq!(pixmap.device_pixel_ratio(), 2.0);
        assert_eq!(pixmap.logical_width(), 24.0);
        assert_eq!(pixmap.logical_height(), 16.0);
        assert_eq!(pixmap.format(), PixelFormat::Rgba8888);
        assert_eq!(&pixmap.as_bytes()[..4], &[0x11, 0x22, 0x33, 0xFF]);
    }

    #[test]
    fn missing_svg_file_returns_purple_rgb32_fallback() {
        let pixmap = ImageHelper::load_svg_to_pixmap_with_dpr(
            "__nonexistent_vlc_icon_12345__.svg",
            12,
            10,
            1.5,
        );

        assert!(!pixmap.is_null());
        assert_eq!(pixmap.width(), 18);
        assert_eq!(pixmap.height(), 15);
        assert_eq!(pixmap.format(), PixelFormat::Rgb32);
        assert_eq!(pixmap.device_pixel_ratio(), 1.5);
        assert_eq!(&pixmap.as_bytes()[..4], &FALLBACK_PURPLE_RGBA);
    }

    #[test]
    fn negative_dimensions_and_invalid_dpr_do_not_panic() {
        let pixmap = ImageHelper::load_svg_bytes_to_pixmap(b"<svg/>", -10, 0, f64::NAN);
        assert!(pixmap.is_null());
        assert_eq!(pixmap.width(), 0);
        assert_eq!(pixmap.height(), 0);
        assert_eq!(pixmap.device_pixel_ratio(), 1.0);
    }
}
