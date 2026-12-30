//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/imageluminanceextractor.cpp`
//! (paired with `modules/gui/qt/util/imageluminanceextractor.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/imageluminanceextractor.cpp`
//! - Copyright (C) 2021 the VideoLAN team
//! - License: GPL-2.0-or-later (compatible with VLC / MediaStrike LGPL-2.1-or-later & GPL-2.0-or-later provenance)

use std::fs;
use std::path::PathBuf;

use crate::prelude::{VlcError, VlcResult};

/// Sentinel status code returned by `LuminanceCalculator::execute` on failure
/// (`ImageLuminanceExtractor::Status::FAILED`).
pub const STATUS_FAILED: i32 = -1;

/// Maximum target width when scaling the image prior to sampling (`QImage::scaled(128, 128, Qt::KeepAspectRatio)`).
pub const SCALED_MAX_WIDTH: u32 = 128;

/// Maximum target height when scaling the image prior to sampling (`QImage::scaled(128, 128, Qt::KeepAspectRatio)`).
pub const SCALED_MAX_HEIGHT: u32 = 128;

/// Red luminance weight from upstream `imageluminanceextractor.cpp` line 116.
pub const LUMA_WEIGHT_R: f64 = 0.299;

/// Green luminance weight from upstream `imageluminanceextractor.cpp` line 116.
pub const LUMA_WEIGHT_G: f64 = 0.587;

/// Blue luminance weight from upstream `imageluminanceextractor.cpp` line 116.
///
/// Note: Upstream VLC literally uses `0.144` here rather than `0.114`; preserved verbatim.
pub const LUMA_WEIGHT_B: f64 = 0.144;

/// Status codes matching `ImageLuminanceExtractor::Status`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum Status {
    Failed = STATUS_FAILED,
}

impl Status {
    /// Returns the numeric `i32` status value (`-1` for `Failed`).
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Resolved source path derived from a QUrl-like string.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ResolvedSource {
    /// Local filesystem path (`QUrl::isLocalFile()` -> `QUrl::toLocalFile()`).
    LocalFile(String),
    /// Qt resource path (`"qrc:///..."` rewritten to `":/..."`).
    QrcResource(String),
}

impl ResolvedSource {
    /// Returns the resolved path string passed to the image loader.
    pub fn as_str(&self) -> &str {
        match self {
            Self::LocalFile(p) | Self::QrcResource(p) => p.as_str(),
        }
    }
}

/// RGBA color value mirroring the subset of `QColor` used by `LuminanceCalculator`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PixelColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
    pub valid: bool,
}

impl PixelColor {
    /// Creates a valid opaque RGB color.
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self {
            r,
            g,
            b,
            a: 255,
            valid: true,
        }
    }

    /// Creates a valid RGBA color.
    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self {
            r,
            g,
            b,
            a,
            valid: true,
        }
    }

    /// Creates an invalid color (`!QColor::isValid()`).
    pub const fn invalid() -> Self {
        Self {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
            valid: false,
        }
    }

    /// Mirrors `QColor::isValid()`.
    pub const fn is_valid(self) -> bool {
        self.valid
    }

    /// Mirrors `QColor::red()`.
    pub const fn red(self) -> u8 {
        self.r
    }

    /// Mirrors `QColor::green()`.
    pub const fn green(self) -> u8 {
        self.g
    }

    /// Mirrors `QColor::blue()`.
    pub const fn blue(self) -> u8 {
        self.b
    }

    /// Mirrors `QColor::alpha()`.
    pub const fn alpha(self) -> u8 {
        self.a
    }
}

/// In-memory raster image mirroring the `QImage` operations used in `imageluminanceextractor.cpp`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ImageBuffer {
    width: u32,
    height: u32,
    pixels: Vec<PixelColor>,
}

impl ImageBuffer {
    /// Creates a null image (`QImage()`).
    pub const fn null() -> Self {
        Self {
            width: 0,
            height: 0,
            pixels: Vec::new(),
        }
    }

    /// Creates an image from explicit row-major pixels (`y * width + x`).
    pub fn new(width: u32, height: u32, pixels: Vec<PixelColor>) -> VlcResult<Self> {
        if width == 0 || height == 0 {
            return Err(VlcError::InvalidArg(
                "image dimensions must be non-zero".to_owned(),
            ));
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| VlcError::InvalidArg("image dimensions overflow".to_owned()))?;
        if pixels.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "pixel buffer length {} does not match {}x{}",
                pixels.len(),
                width,
                height
            )));
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    /// Creates a solid-filled image of size `width x height`.
    pub fn filled(width: u32, height: u32, color: PixelColor) -> VlcResult<Self> {
        if width == 0 || height == 0 {
            return Err(VlcError::InvalidArg(
                "image dimensions must be non-zero".to_owned(),
            ));
        }
        let count = (width as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| VlcError::InvalidArg("image dimensions overflow".to_owned()))?;
        Ok(Self {
            width,
            height,
            pixels: vec![color; count],
        })
    }

    /// Creates an image from tightly packed 24-bit RGB bytes.
    pub fn from_rgb_bytes(width: u32, height: u32, data: &[u8]) -> VlcResult<Self> {
        let count = (width as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| VlcError::InvalidArg("image dimensions overflow".to_owned()))?;
        let expected_bytes = count
            .checked_mul(3)
            .ok_or_else(|| VlcError::InvalidArg("RGB byte size overflow".to_owned()))?;
        if data.len() != expected_bytes {
            return Err(VlcError::InvalidArg(format!(
                "expected {expected_bytes} RGB bytes, got {}",
                data.len()
            )));
        }
        let pixels = data
            .chunks_exact(3)
            .map(|c| PixelColor::rgb(c[0], c[1], c[2]))
            .collect();
        Self::new(width, height, pixels)
    }

    /// Creates an image from tightly packed 32-bit RGBA bytes.
    pub fn from_rgba_bytes(width: u32, height: u32, data: &[u8]) -> VlcResult<Self> {
        let count = (width as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| VlcError::InvalidArg("image dimensions overflow".to_owned()))?;
        let expected_bytes = count
            .checked_mul(4)
            .ok_or_else(|| VlcError::InvalidArg("RGBA byte size overflow".to_owned()))?;
        if data.len() != expected_bytes {
            return Err(VlcError::InvalidArg(format!(
                "expected {expected_bytes} RGBA bytes, got {}",
                data.len()
            )));
        }
        let pixels = data
            .chunks_exact(4)
            .map(|c| PixelColor::rgba(c[0], c[1], c[2], c[3]))
            .collect();
        Self::new(width, height, pixels)
    }

    /// Mirrors `QImage::isNull()`.
    pub fn is_null(&self) -> bool {
        self.width == 0
            || self.height == 0
            || self.pixels.len() != (self.width as usize).saturating_mul(self.height as usize)
    }

    /// Mirrors `QImage::width()`.
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Mirrors `QImage::height()`.
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Mirrors `QImage::pixelColor(i, j)`. Returns an invalid `PixelColor` if out of bounds.
    pub fn pixel_color(&self, x: u32, y: u32) -> PixelColor {
        if x >= self.width || y >= self.height {
            return PixelColor::invalid();
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        self.pixels.get(idx).copied().unwrap_or_else(PixelColor::invalid)
    }

    /// Mirrors `QImage::scaled(max_width, max_height, Qt::KeepAspectRatio)`.
    pub fn scaled_keep_aspect_ratio(&self, max_width: u32, max_height: u32) -> Self {
        if self.is_null() || max_width == 0 || max_height == 0 {
            return Self::null();
        }

        let (target_w, target_h) = compute_keep_aspect_size(
            self.width,
            self.height,
            max_width,
            max_height,
        );

        if target_w == self.width && target_h == self.height {
            return self.clone();
        }

        let mut out = Vec::with_capacity((target_w as usize) * (target_h as usize));
        for y in 0..target_h {
            let src_y = ((u64::from(y) * u64::from(self.height)) / u64::from(target_h))
                .min(u64::from(self.height - 1)) as u32;
            for x in 0..target_w {
                let src_x = ((u64::from(x) * u64::from(self.width)) / u64::from(target_w))
                    .min(u64::from(self.width - 1)) as u32;
                out.push(self.pixel_color(src_x, src_y));
            }
        }

        Self {
            width: target_w,
            height: target_h,
            pixels: out,
        }
    }
}

/// Computes target dimensions for `Qt::KeepAspectRatio` scaling into `(max_w, max_h)`.
pub fn compute_keep_aspect_size(src_w: u32, src_h: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    if src_w == 0 || src_h == 0 || max_w == 0 || max_h == 0 {
        return (0, 0);
    }

    let lhs = u64::from(src_w) * u64::from(max_h);
    let rhs = u64::from(max_w) * u64::from(src_h);

    if lhs > rhs {
        let scaled_h = ((f64::from(src_h) * f64::from(max_w)) / f64::from(src_w))
            .round()
            .max(1.0) as u32;
        (max_w, scaled_h.min(max_h))
    } else {
        let scaled_w = ((f64::from(src_w) * f64::from(max_h)) / f64::from(src_h))
            .round()
            .max(1.0) as u32;
        (scaled_w.min(max_w), max_h)
    }
}

/// Trait abstracting image loading from a resolved local or QRC path (`QImage(path)`).
pub trait ImageLoader {
    /// Loads an `ImageBuffer` from a resolved path, or returns `None` if unavailable/unreadable.
    fn load(&self, resolved_path: &str) -> Option<ImageBuffer>;
}

/// Default pure-Rust filesystem loader supporting uncompressed PPM (`P3`/`P6`), PGM (`P5`),
/// and 24-bit/32-bit uncompressed BMP images.
#[derive(Debug, Default, Clone)]
pub struct LocalFileImageLoader;

impl ImageLoader for LocalFileImageLoader {
    fn load(&self, resolved_path: &str) -> Option<ImageBuffer> {
        if resolved_path.starts_with(":/") {
            // Qt embedded resources are unavailable without a host QRC registry.
            return None;
        }
        let bytes = fs::read(PathBuf::from(resolved_path)).ok()?;
        decode_image_bytes(&bytes).ok()
    }
}

/// Decodes simple uncompressed raster formats (PPM P3/P6, PGM P5, BMP 24/32-bit) in pure Rust.
pub fn decode_image_bytes(bytes: &[u8]) -> VlcResult<ImageBuffer> {
    if bytes.starts_with(b"BM") {
        return decode_bmp(bytes);
    }
    if bytes.starts_with(b"P6") || bytes.starts_with(b"P5") || bytes.starts_with(b"P3") {
        return decode_netpbm(bytes);
    }
    Err(VlcError::Unsupported(
        "unsupported image format (expected PPM P3/P6, PGM P5, or uncompressed BMP)".to_owned(),
    ))
}

fn decode_bmp(bytes: &[u8]) -> VlcResult<ImageBuffer> {
    if bytes.len() < 54 || &bytes[0..2] != b"BM" {
        return Err(VlcError::InvalidArg("invalid BMP header".to_owned()));
    }
    let pixel_offset = u32::from_le_bytes([bytes[10], bytes[11], bytes[12], bytes[13]]) as usize;
    let dib_size = u32::from_le_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]);
    if dib_size < 40 {
        return Err(VlcError::Unsupported("unsupported BMP DIB header".to_owned()));
    }
    let raw_w = i32::from_le_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
    let raw_h = i32::from_le_bytes([bytes[22], bytes[23], bytes[24], bytes[25]]);
    let bpp = u16::from_le_bytes([bytes[28], bytes[29]]);
    let compression = u32::from_le_bytes([bytes[30], bytes[31], bytes[32], bytes[33]]);

    if raw_w <= 0 || raw_h == 0 {
        return Err(VlcError::InvalidArg("invalid BMP dimensions".to_owned()));
    }
    if compression != 0 || (bpp != 24 && bpp != 32) {
        return Err(VlcError::Unsupported(format!(
            "unsupported BMP bpp={bpp} compression={compression}"
        )));
    }

    let width = raw_w as u32;
    let top_down = raw_h < 0;
    let height = raw_h.unsigned_abs();
    let bytes_per_pixel = (bpp / 8) as usize;
    let row_stride = ((width as usize * bytes_per_pixel) + 3) & !3;
    let needed = pixel_offset
        .checked_add(row_stride.checked_mul(height as usize).ok_or(VlcError::NoMem)?)
        .ok_or(VlcError::NoMem)?;

    if bytes.len() < needed {
        return Err(VlcError::InvalidArg("truncated BMP pixel data".to_owned()));
    }

    let mut pixels = vec![PixelColor::invalid(); (width as usize) * (height as usize)];
    for row in 0..height as usize {
        let src_row = if top_down {
            row
        } else {
            (height as usize) - 1 - row
        };
        let row_start = pixel_offset + src_row * row_stride;
        for col in 0..width as usize {
            let p = row_start + col * bytes_per_pixel;
            let b = bytes[p];
            let g = bytes[p + 1];
            let r = bytes[p + 2];
            let a = if bytes_per_pixel == 4 { bytes[p + 3] } else { 255 };
            pixels[row * (width as usize) + col] = PixelColor::rgba(r, g, b, a);
        }
    }

    ImageBuffer::new(width, height, pixels)
}

fn decode_netpbm(bytes: &[u8]) -> VlcResult<ImageBuffer> {
    let mut pos = 0usize;
    let magic = next_pnm_token(bytes, &mut pos)?;
    let width: u32 = next_pnm_token_str(bytes, &mut pos)?
        .parse()
        .map_err(|_| VlcError::InvalidArg("invalid PNM width".to_owned()))?;
    let height: u32 = next_pnm_token_str(bytes, &mut pos)?
        .parse()
        .map_err(|_| VlcError::InvalidArg("invalid PNM height".to_owned()))?;
    let max_val: u32 = next_pnm_token_str(bytes, &mut pos)?
        .parse()
        .map_err(|_| VlcError::InvalidArg("invalid PNM maxval".to_owned()))?;

    if width == 0 || height == 0 || max_val == 0 || max_val > 255 {
        return Err(VlcError::Unsupported(
            "unsupported PNM dimensions or bit depth".to_owned(),
        ));
    }

    let count = (width as usize)
        .checked_mul(height as usize)
        .ok_or(VlcError::NoMem)?;

    match magic {
        b"P6" => {
            // Exactly one whitespace byte separates header from binary raster data.
            if pos >= bytes.len() || !bytes[pos].is_ascii_whitespace() {
                return Err(VlcError::InvalidArg("malformed P6 header".to_owned()));
            }
            pos += 1;
            let expected = count.checked_mul(3).ok_or(VlcError::NoMem)?;
            if bytes.len().saturating_sub(pos) < expected {
                return Err(VlcError::InvalidArg("truncated P6 pixel data".to_owned()));
            }
            let mut pixels = Vec::with_capacity(count);
            for chunk in bytes[pos..pos + expected].chunks_exact(3) {
                pixels.push(PixelColor::rgb(
                    scale_pnm_sample(chunk[0], max_val),
                    scale_pnm_sample(chunk[1], max_val),
                    scale_pnm_sample(chunk[2], max_val),
                ));
            }
            ImageBuffer::new(width, height, pixels)
        }
        b"P5" => {
            if pos >= bytes.len() || !bytes[pos].is_ascii_whitespace() {
                return Err(VlcError::InvalidArg("malformed P5 header".to_owned()));
            }
            pos += 1;
            if bytes.len().saturating_sub(pos) < count {
                return Err(VlcError::InvalidArg("truncated P5 pixel data".to_owned()));
            }
            let mut pixels = Vec::with_capacity(count);
            for &g in &bytes[pos..pos + count] {
                let s = scale_pnm_sample(g, max_val);
                pixels.push(PixelColor::rgb(s, s, s));
            }
            ImageBuffer::new(width, height, pixels)
        }
        b"P3" => {
            let mut pixels = Vec::with_capacity(count);
            for _ in 0..count {
                let r: u8 = next_pnm_token_str(bytes, &mut pos)?
                    .parse()
                    .map_err(|_| VlcError::InvalidArg("invalid P3 red sample".to_owned()))?;
                let g: u8 = next_pnm_token_str(bytes, &mut pos)?
                    .parse()
                    .map_err(|_| VlcError::InvalidArg("invalid P3 green sample".to_owned()))?;
                let b: u8 = next_pnm_token_str(bytes, &mut pos)?
                    .parse()
                    .map_err(|_| VlcError::InvalidArg("invalid P3 blue sample".to_owned()))?;
                pixels.push(PixelColor::rgb(
                    scale_pnm_sample(r, max_val),
                    scale_pnm_sample(g, max_val),
                    scale_pnm_sample(b, max_val),
                ));
            }
            ImageBuffer::new(width, height, pixels)
        }
        _ => Err(VlcError::Unsupported("unsupported PNM magic".to_owned())),
    }
}

fn scale_pnm_sample(sample: u8, max_val: u32) -> u8 {
    if max_val == 255 {
        sample
    } else {
        ((u32::from(sample) * 255) / max_val).min(255) as u8
    }
}

fn next_pnm_token<'a>(bytes: &'a [u8], pos: &mut usize) -> VlcResult<&'a [u8]> {
    while *pos < bytes.len() {
        let b = bytes[*pos];
        if b.is_ascii_whitespace() {
            *pos += 1;
        } else if b == b'#' {
            while *pos < bytes.len() && bytes[*pos] != b'\n' {
                *pos += 1;
            }
        } else {
            break;
        }
    }
    let start = *pos;
    while *pos < bytes.len() && !bytes[*pos].is_ascii_whitespace() && bytes[*pos] != b'#' {
        *pos += 1;
    }
    if start == *pos {
        return Err(VlcError::InvalidArg("unexpected EOF in PNM header".to_owned()));
    }
    Ok(&bytes[start..*pos])
}

fn next_pnm_token_str<'a>(bytes: &'a [u8], pos: &mut usize) -> VlcResult<&'a str> {
    let tok = next_pnm_token(bytes, pos)?;
    std::str::from_utf8(tok).map_err(|_| VlcError::InvalidArg("non-UTF8 PNM token".to_owned()))
}

/// Resolves a source URL/path according to `LuminanceCalculator::execute()` lines 96-100:
///
/// - `"qrc:///..."` -> `ResolvedSource::QrcResource(":/...")`
/// - `"file:///..."` / `"file://localhost/..."` / local path -> `ResolvedSource::LocalFile(...)`
/// - Any non-local URL scheme (`http://`, `https://`, `rtsp://`, etc.) -> `None` (`Status::Failed`)
pub fn resolve_source_path(source: &str) -> Option<ResolvedSource> {
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return None;
    }

    if let Some(rest) = trimmed.strip_prefix("qrc:///") {
        return Some(ResolvedSource::QrcResource(format!(":/{rest}")));
    }

    if let Some(after_scheme) = trimmed.strip_prefix("file://") {
        let path_part = if let Some(p) = after_scheme.strip_prefix("localhost/") {
            format!("/{p}")
        } else if after_scheme.starts_with('/') {
            after_scheme.to_owned()
        } else {
            // Non-empty non-localhost authority (e.g. UNC host) is not a standard local file URL.
            return None;
        };

        let decoded = percent_decode(&path_part);
        // Handle Windows drive URL paths such as `file:///C:/foo/bar.png` -> `C:/foo/bar.png`.
        let normalized = normalize_file_url_path(&decoded);
        if normalized.is_empty() {
            return None;
        }
        return Some(ResolvedSource::LocalFile(normalized));
    }

    if has_uri_scheme(trimmed) {
        return None;
    }

    Some(ResolvedSource::LocalFile(trimmed.to_owned()))
}

fn normalize_file_url_path(path: &str) -> String {
    let bytes = path.as_bytes();
    if bytes.len() >= 4
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':'
        && (bytes[3] == b'/' || bytes[3] == b'\\')
    {
        return path[1..].to_owned();
    }
    path.to_owned()
}

fn has_uri_scheme(s: &str) -> bool {
    if let Some(colon) = s.find(':') {
        // Ignore Windows drive letters like `C:\...` or `C:/...`.
        if colon == 1 && s.as_bytes()[0].is_ascii_alphabetic() {
            return false;
        }
        let scheme = &s[..colon];
        return !scheme.is_empty()
            && scheme.bytes().enumerate().all(|(idx, b)| {
                if idx == 0 {
                    b.is_ascii_alphabetic()
                } else {
                    b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.')
                }
            });
    }
    false
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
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

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Pure-Rust equivalent of `ImageLuminanceExtractor::LuminanceCalculator`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LuminanceCalculator {
    source: String,
}

impl LuminanceCalculator {
    /// Constructs a calculator for `source`.
    pub fn new(source: impl Into<String>) -> Self {
        Self {
            source: source.into(),
        }
    }

    /// Returns the configured source string.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Computes average luminance of `image` after scaling to `128x128` (`Qt::KeepAspectRatio`),
    /// matching `LuminanceCalculator::execute()` lines 102-122.
    pub fn compute_image_luminance(image: &ImageBuffer) -> VlcResult<i32> {
        let scaled = image.scaled_keep_aspect_ratio(SCALED_MAX_WIDTH, SCALED_MAX_HEIGHT);
        if scaled.is_null() {
            return Err(VlcError::InvalidArg("image is null".to_owned()));
        }

        let mut luminance: i32 = 0;
        let mut count: usize = 0;

        for x in 0..scaled.width() {
            for y in 0..scaled.height() {
                let pixel_color = scaled.pixel_color(x, y);
                if !pixel_color.is_valid() {
                    continue;
                }

                let weighted = LUMA_WEIGHT_R * f64::from(pixel_color.red())
                    + LUMA_WEIGHT_G * f64::from(pixel_color.green())
                    + LUMA_WEIGHT_B * f64::from(pixel_color.blue());

                // Upstream C++ accumulates into `int lumimance`:
                // `lumimance += 0.299*r + 0.587*g + 0.144*b;`
                luminance = (f64::from(luminance) + weighted) as i32;
                count += 1;
            }
        }

        if count == 0 {
            return Err(VlcError::Generic(
                "luminance extraction failed: zero valid pixels".to_owned(),
            ));
        }

        Ok((luminance as isize / count as isize) as i32)
    }

    /// Executes luminance extraction using the default local filesystem loader.
    /// Returns `STATUS_FAILED` (`-1`) on failure, matching `LuminanceCalculator::execute()`.
    pub fn execute(&self) -> i32 {
        self.execute_with_loader(&LocalFileImageLoader)
    }

    /// Executes luminance extraction using a caller-supplied [`ImageLoader`].
    /// Returns `STATUS_FAILED` (`-1`) on failure, matching `LuminanceCalculator::execute()`.
    pub fn execute_with_loader(&self, loader: &dyn ImageLoader) -> i32 {
        self.execute_result(loader).unwrap_or(STATUS_FAILED)
    }

    /// Fallible variant returning `VlcResult<i32>` with structured error information.
    pub fn execute_result(&self, loader: &dyn ImageLoader) -> VlcResult<i32> {
        let resolved = resolve_source_path(&self.source).ok_or_else(|| {
            VlcError::Unsupported(format!("non-local or unsupported source: {}", self.source))
        })?;

        let image = loader
            .load(resolved.as_str())
            .ok_or_else(|| VlcError::NotFound(format!("unable to load image: {}", resolved.as_str())))?;

        Self::compute_image_luminance(&image)
    }
}

/// Callback hooks corresponding to Qt signals `sourceChanged`, `luminanceChanged`, `enabledChanged`.
#[derive(Default)]
pub struct LuminanceExtractorSignals {
    source_changed: Vec<Box<dyn FnMut(&str)>>,
    luminance_changed: Vec<Box<dyn FnMut(i32)>>,
    enabled_changed: Vec<Box<dyn FnMut(bool)>>,
}

impl std::fmt::Debug for LuminanceExtractorSignals {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LuminanceExtractorSignals")
            .field("source_listeners", &self.source_changed.len())
            .field("luminance_listeners", &self.luminance_changed.len())
            .field("enabled_listeners", &self.enabled_changed.len())
            .finish()
    }
}

impl LuminanceExtractorSignals {
    /// Connects a listener to `sourceChanged(QUrl source)`.
    pub fn connect_source_changed(&mut self, cb: impl FnMut(&str) + 'static) {
        self.source_changed.push(Box::new(cb));
    }

    /// Connects a listener to `luminanceChanged(int luminance)`.
    pub fn connect_luminance_changed(&mut self, cb: impl FnMut(i32) + 'static) {
        self.luminance_changed.push(Box::new(cb));
    }

    /// Connects a listener to `enabledChanged(bool enabled)`.
    pub fn connect_enabled_changed(&mut self, cb: impl FnMut(bool) + 'static) {
        self.enabled_changed.push(Box::new(cb));
    }

    fn emit_source_changed(&mut self, source: &str) {
        for cb in &mut self.source_changed {
            cb(source);
        }
    }

    fn emit_luminance_changed(&mut self, luminance: i32) {
        for cb in &mut self.luminance_changed {
            cb(luminance);
        }
    }

    fn emit_enabled_changed(&mut self, enabled: bool) {
        for cb in &mut self.enabled_changed {
            cb(enabled);
        }
    }
}

/// Pure-Rust port of `ImageLuminanceExtractor` (`modules/gui/qt/util/imageluminanceextractor.cpp`).
pub struct ImageLuminanceExtractor {
    source: String,
    luminance: i32,
    enabled: bool,
    pending_update: bool,
    loader: Box<dyn ImageLoader>,
    signals: LuminanceExtractorSignals,
}

impl std::fmt::Debug for ImageLuminanceExtractor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImageLuminanceExtractor")
            .field("source", &self.source)
            .field("luminance", &self.luminance)
            .field("enabled", &self.enabled)
            .field("pending_update", &self.pending_update)
            .field("signals", &self.signals)
            .finish()
    }
}

impl Default for ImageLuminanceExtractor {
    fn default() -> Self {
        Self::new()
    }
}

impl ImageLuminanceExtractor {
    /// Creates an `ImageLuminanceExtractor` using [`LocalFileImageLoader`].
    pub fn new() -> Self {
        Self::with_loader(Box::new(LocalFileImageLoader))
    }

    /// Creates an `ImageLuminanceExtractor` with a custom [`ImageLoader`].
    pub fn with_loader(loader: Box<dyn ImageLoader>) -> Self {
        Self {
            source: String::new(),
            luminance: 0,
            enabled: false,
            pending_update: false,
            loader,
            signals: LuminanceExtractorSignals::default(),
        }
    }

    /// Mutable access to signal listeners (`sourceChanged`, `luminanceChanged`, `enabledChanged`).
    pub fn signals_mut(&mut self) -> &mut LuminanceExtractorSignals {
        &mut self.signals
    }

    /// Mirrors `ImageLuminanceExtractor::source() const`.
    pub fn source(&self) -> &str {
        &self.source
    }

    /// Mirrors `ImageLuminanceExtractor::luminance() const`.
    pub const fn luminance(&self) -> i32 {
        self.luminance
    }

    /// Mirrors `ImageLuminanceExtractor::isEnabled() const`.
    pub const fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Returns whether a source update is queued until `enabled` becomes `true`.
    pub const fn has_pending_update(&self) -> bool {
        self.pending_update
    }

    /// Mirrors `ImageLuminanceExtractor::setSource(const QUrl &source)`.
    pub fn set_source(&mut self, source: impl Into<String>) {
        let source = source.into();
        if self.source == source {
            return;
        }

        self.source = source;
        if self.enabled {
            self.start_task();
        } else {
            self.pending_update = true;
        }
        self.signals.emit_source_changed(&self.source);
    }

    /// Mirrors `ImageLuminanceExtractor::setIsEnabled(bool enabled)`.
    pub fn set_is_enabled(&mut self, enabled: bool) {
        if self.enabled == enabled {
            return;
        }

        self.enabled = enabled;
        if self.enabled && self.pending_update {
            self.start_task();
        }
        self.signals.emit_enabled_changed(self.enabled);
    }

    /// Mirrors `ImageLuminanceExtractor::setLuminance(int luminance)`.
    fn set_luminance(&mut self, luminance: i32) {
        self.luminance = luminance;
        self.signals.emit_luminance_changed(self.luminance);
    }

    /// Mirrors `ImageLuminanceExtractor::startTask()`.
    fn start_task(&mut self) {
        self.pending_update = false;
        let task = LuminanceCalculator::new(self.source.clone());
        let result = task.execute_with_loader(self.loader.as_ref());
        if result != Status::Failed.as_i32() {
            self.set_luminance(result);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    struct MemoryImageLoader {
        images: HashMap<String, ImageBuffer>,
    }

    impl MemoryImageLoader {
        fn new() -> Self {
            Self {
                images: HashMap::new(),
            }
        }

        fn insert(&mut self, path: impl Into<String>, img: ImageBuffer) {
            self.images.insert(path.into(), img);
        }
    }

    impl ImageLoader for MemoryImageLoader {
        fn load(&self, resolved_path: &str) -> Option<ImageBuffer> {
            self.images.get(resolved_path).cloned()
        }
    }

    #[test]
    fn resolves_qrc_file_and_rejects_remote_urls() {
        assert_eq!(
            resolve_source_path("qrc:///qt/qml/VLC/cover.png"),
            Some(ResolvedSource::QrcResource(":/qt/qml/VLC/cover.png".to_owned()))
        );
        assert_eq!(
            resolve_source_path("file:///tmp/my%20cover.png"),
            Some(ResolvedSource::LocalFile("/tmp/my cover.png".to_owned()))
        );
        assert_eq!(
            resolve_source_path("file:///C:/Users/vlc/art.png"),
            Some(ResolvedSource::LocalFile("C:/Users/vlc/art.png".to_owned()))
        );
        assert_eq!(resolve_source_path("https://example.com/art.png"), None);
        assert_eq!(resolve_source_path(""), None);
    }

    #[test]
    fn luminance_calculation_matches_upstream_weights_and_scaling() {
        // Pure green (0, 200, 0): 0.587 * 200 = 117.4 -> truncated per pixel to 117.
        let green = ImageBuffer::filled(256, 128, PixelColor::rgb(0, 200, 0)).unwrap();
        let scaled = green.scaled_keep_aspect_ratio(SCALED_MAX_WIDTH, SCALED_MAX_HEIGHT);
        assert_eq!((scaled.width(), scaled.height()), (128, 64));
        assert_eq!(LuminanceCalculator::compute_image_luminance(&green).unwrap(), 117);

        // Pure blue (0, 0, 100): upstream uses 0.144 -> 14.4 -> 14 per pixel.
        let blue = ImageBuffer::filled(4, 4, PixelColor::rgb(0, 0, 100)).unwrap();
        assert_eq!(LuminanceCalculator::compute_image_luminance(&blue).unwrap(), 14);
    }

    #[test]
    fn extractor_defers_when_disabled_and_runs_on_enable() {
        let mut loader = MemoryImageLoader::new();
        loader.insert(
            ":/artwork/sample.png",
            ImageBuffer::filled(8, 8, PixelColor::rgb(100, 100, 100)).unwrap(),
        );
        loader.insert(
            "/tmp/bright.png",
            ImageBuffer::filled(8, 8, PixelColor::rgb(200, 200, 200)).unwrap(),
        );

        let mut extractor = ImageLuminanceExtractor::with_loader(Box::new(loader));
        let events: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));

        let ev_src = Rc::clone(&events);
        extractor.signals_mut().connect_source_changed(move |s| {
            ev_src.borrow_mut().push(format!("source:{s}"));
        });
        let ev_lum = Rc::clone(&events);
        extractor.signals_mut().connect_luminance_changed(move |l| {
            ev_lum.borrow_mut().push(format!("luminance:{l}"));
        });
        let ev_en = Rc::clone(&events);
        extractor.signals_mut().connect_enabled_changed(move |e| {
            ev_en.borrow_mut().push(format!("enabled:{e}"));
        });

        // Disabled initially: setting source queues pending update without running calculator.
        extractor.set_source("qrc:///artwork/sample.png");
        assert!(extractor.has_pending_update());
        assert_eq!(extractor.luminance(), 0);

        // Enabling runs the deferred task and clears pending_update.
        extractor.set_is_enabled(true);
        assert!(!extractor.has_pending_update());
        assert!(extractor.is_enabled());
        // (0.299 + 0.587 + 0.144) * 100 = 103.0 -> 103
        assert_eq!(extractor.luminance(), 103);

        // Setting a new source while enabled updates luminance immediately.
        extractor.set_source("file:///tmp/bright.png");
        assert_eq!(extractor.luminance(), 206);

        // Failing source keeps previous luminance intact and does not emit luminanceChanged.
        extractor.set_source("https://example.invalid/missing.png");
        assert_eq!(extractor.luminance(), 206);

        assert_eq!(
            *events.borrow(),
            vec![
                "source:qrc:///artwork/sample.png",
                "luminance:103",
                "enabled:true",
                "luminance:206",
                "source:file:///tmp/bright.png",
                "source:https://example.invalid/missing.png",
            ]
        );
    }

    #[test]
    fn skips_invalid_pixels_and_decodes_p6_ppm() {
        let mixed = ImageBuffer::new(
            2,
            1,
            vec![PixelColor::invalid(), PixelColor::rgb(100, 0, 0)],
        )
        .unwrap();
        // Only the valid pixel contributes: 0.299 * 100 = 29.9 -> 29.
        assert_eq!(LuminanceCalculator::compute_image_luminance(&mixed).unwrap(), 29);

        let all_invalid = ImageBuffer::filled(2, 2, PixelColor::invalid()).unwrap();
        assert!(LuminanceCalculator::compute_image_luminance(&all_invalid).is_err());

        // Minimal binary P6 PPM (2x1: red + green).
        let mut ppm = b"P6\n2 1\n255\n".to_vec();
        ppm.extend_from_slice(&[200, 0, 0, 0, 200, 0]);
        let decoded = decode_image_bytes(&ppm).unwrap();
        assert_eq!(decoded.width(), 2);
        assert_eq!(decoded.height(), 1);
        assert_eq!(decoded.pixel_color(0, 0), PixelColor::rgb(200, 0, 0));
        assert_eq!(decoded.pixel_color(1, 0), PixelColor::rgb(0, 200, 0));
    }
}
