//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/covergenerator.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/util/covergenerator.cpp` (and companion declarations in
//!   `modules/gui/qt/util/covergenerator.hpp`)
//! - Copyright (C) 2021 VLC authors and VideoLAN
//! - Author: Benjamin Arnaud <bunjee@omega.gg>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later),
//!   consistent with VLC's LGPL-2.1-or-later / GPL-2.0-or-later licensing.
//!
//! This module provides a self-contained pure-Rust implementation of VLC Qt's
//! multi-thumbnail collage cover generator (`CoverGenerator`), including:
//! - Grid layout planning (`Divide` vs `Duplicate` split modes, partial last-row
//!   spanning, empty-slot fallback to the default thumbnail).
//! - Aspect-fill (`KeepAspectRatioByExpanding`) scaling, smooth bilinear
//!   resampling, and center cropping.
//! - QRC/file URL normalization (`url_to_local_file_or_qrc`).
//! - Multi-pass separable box blur approximating `qt_blurImage`.
//! - Media library parent type prefix mapping (`get_prefix`).

#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::HashMap;

/// Relative storage subdirectory used by VLC Qt for generated cover art.
pub const COVERGENERATOR_STORAGE: &str = "/art/qt-covers";

/// Default grid count per axis (`2x2` = 4 thumbnails).
pub const COVERGENERATOR_COUNT: i32 = 2;

/// Default placeholder artwork resource path.
pub const COVERGENERATOR_DEFAULT: &str = ":/placeholder/noart_albumCover.svg";

/// Opaque white RGB32 pixel (`0xFF_FF_FF_FF`), matching `Qt::white` on `QImage::Format_RGB32`.
pub const COLOR_WHITE_RGB32: u32 = 0xFFFF_FFFF;

/// Strategy used when the number of available thumbnails differs from `count_x * count_y`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Split {
    /// Divide the grid vertically according to the available thumbnail count.
    #[default]
    Divide,
    /// Repeat available thumbnails (or the default placeholder) to fill the full grid.
    Duplicate,
}

/// Media library parent container type (`vlc_ml_parent_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcMlParentType {
    #[default]
    Unknown,
    Genre,
    Group,
    Folder,
    Playlist,
}

/// Two-dimensional integer dimensions mirroring `QSize`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    pub const fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    /// Scales `self` to the smallest size preserving aspect ratio that completely covers
    /// `(target_width, target_height)`, matching `QSize::scaled(..., Qt::KeepAspectRatioByExpanding)`.
    pub fn scaled_by_expanding(&self, target_width: i32, target_height: i32) -> Self {
        if self.is_empty() || target_width <= 0 || target_height <= 0 {
            return Self::new(0, 0);
        }

        let sw = i64::from(self.width);
        let sh = i64::from(self.height);
        let tw = i64::from(target_width);
        let th = i64::from(target_height);

        let scaled_h = (sh * tw + sw / 2) / sw;
        if scaled_h >= th {
            Self::new(target_width, scaled_h.clamp(1, i64::from(i32::MAX)) as i32)
        } else {
            let scaled_w = (sw * th + sh / 2) / sh;
            Self::new(scaled_w.clamp(1, i64::from(i32::MAX)) as i32, target_height)
        }
    }
}

/// Axis-aligned integer rectangle mirroring `QRect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub const fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }
}

/// Pure-Rust 32-bit RGB32 (`0xFF_RR_GG_BB`) image buffer mirroring `QImage(Format_RGB32)`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CoverImage {
    width: i32,
    height: i32,
    pixels: Vec<u32>,
}

impl CoverImage {
    /// Creates a new image initialized to `COLOR_WHITE_RGB32`.
    pub fn try_new(width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "negative image dimensions: {width}x{height}"
            )));
        }
        let len = (width as usize)
            .checked_mul(height as usize)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            width,
            height,
            pixels: vec![COLOR_WHITE_RGB32; len],
        })
    }

    /// Creates an image of `size` filled with `color` (empty if `size.is_empty()`).
    pub fn filled(size: Size, color: u32) -> Self {
        if size.is_empty() {
            return Self {
                width: 0,
                height: 0,
                pixels: Vec::new(),
            };
        }
        let len = (size.width as usize).saturating_mul(size.height as usize);
        Self {
            width: size.width,
            height: size.height,
            pixels: vec![color; len],
        }
    }

    /// Constructs an image from a packed RGB32 pixel buffer.
    pub fn from_pixels(width: i32, height: i32, pixels: Vec<u32>) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "negative image dimensions: {width}x{height}"
            )));
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .ok_or(VlcError::NoMem)?;
        if pixels.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "pixel buffer length {} does not match {width}x{height} ({expected})",
                pixels.len()
            )));
        }
        Ok(Self {
            width,
            height,
            pixels,
        })
    }

    pub const fn width(&self) -> i32 {
        self.width
    }

    pub const fn height(&self) -> i32 {
        self.height
    }

    pub const fn size(&self) -> Size {
        Size::new(self.width, self.height)
    }

    pub const fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0
    }

    pub fn pixels(&self) -> &[u32] {
        &self.pixels
    }

    pub fn pixels_mut(&mut self) -> &mut [u32] {
        &mut self.pixels
    }

    pub fn pixel(&self, x: i32, y: i32) -> Option<u32> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        self.pixels.get(idx).copied()
    }

    pub fn set_pixel(&mut self, x: i32, y: i32, argb: u32) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        if let Some(slot) = self.pixels.get_mut(idx) {
            *slot = argb;
        }
    }

    pub fn fill(&mut self, color: u32) {
        self.pixels.fill(color);
    }

    /// Bilinear resampling to `target`, mirroring `QImage::scaled(..., Qt::IgnoreAspectRatio, Qt::SmoothTransformation)`.
    pub fn scaled_smooth(&self, target: Size) -> Self {
        if self.is_empty() || target.is_empty() {
            return Self::filled(Size::new(0, 0), COLOR_WHITE_RGB32);
        }
        if self.width == target.width && self.height == target.height {
            return self.clone();
        }

        let mut out = Self::filled(target, COLOR_WHITE_RGB32);
        let sw = self.width as f64;
        let sh = self.height as f64;
        let dw = target.width as f64;
        let dh = target.height as f64;

        for dy in 0..target.height {
            let sy = (((dy as f64) + 0.5) * sh / dh) - 0.5;
            let y0 = (sy.floor() as i32).clamp(0, self.height - 1);
            let y1 = (y0 + 1).min(self.height - 1);
            let fy = (sy - (y0 as f64)).clamp(0.0, 1.0);

            for dx in 0..target.width {
                let sx = (((dx as f64) + 0.5) * sw / dw) - 0.5;
                let x0 = (sx.floor() as i32).clamp(0, self.width - 1);
                let x1 = (x0 + 1).min(self.width - 1);
                let fx = (sx - (x0 as f64)).clamp(0.0, 1.0);

                let c00 = self.pixel(x0, y0).unwrap_or(COLOR_WHITE_RGB32);
                let c10 = self.pixel(x1, y0).unwrap_or(COLOR_WHITE_RGB32);
                let c01 = self.pixel(x0, y1).unwrap_or(COLOR_WHITE_RGB32);
                let c11 = self.pixel(x1, y1).unwrap_or(COLOR_WHITE_RGB32);

                let blended = bilerp_rgb32(c00, c10, c01, c11, fx, fy);
                out.set_pixel(dx, dy, blended);
            }
        }

        out
    }

    /// Copies pixels from `src_rect` in `src` onto `target` in `self`, clipping to both image bounds.
    pub fn blit(&mut self, target: Rect, src: &CoverImage, src_rect: Rect) {
        if self.is_empty() || src.is_empty() || target.is_empty() || src_rect.is_empty() {
            return;
        }

        let copy_w = target.width.min(src_rect.width);
        let copy_h = target.height.min(src_rect.height);
        if copy_w <= 0 || copy_h <= 0 {
            return;
        }

        for row in 0..copy_h {
            let dst_y = target.y + row;
            let src_y = src_rect.y + row;
            if dst_y < 0 || dst_y >= self.height || src_y < 0 || src_y >= src.height {
                continue;
            }
            for col in 0..copy_w {
                let dst_x = target.x + col;
                let src_x = src_rect.x + col;
                if dst_x < 0 || dst_x >= self.width || src_x < 0 || src_x >= src.width {
                    continue;
                }
                if let Some(px) = src.pixel(src_x, src_y) {
                    self.set_pixel(dst_x, dst_y, px);
                }
            }
        }
    }

    /// Applies a 3-pass separable box blur (Gaussian approximation) with the given pixel radius.
    ///
    /// Upstream `CoverGenerator::blur` invokes `qt_blurImage(image, 2.5 * (m_blur + 1), true)`.
    pub fn blur_gaussian_approx(&mut self, radius: f64) {
        if self.is_empty() || !radius.is_finite() || radius <= 0.0 {
            return;
        }

        let box_r = ((radius * 0.5).round() as i32).max(1);
        let mut scratch = vec![0u32; self.pixels.len()];

        for _pass in 0..3 {
            // Horizontal pass: self.pixels -> scratch
            box_blur_horizontal(
                &self.pixels,
                &mut scratch,
                self.width as usize,
                self.height as usize,
                box_r,
            );
            // Vertical pass: scratch -> self.pixels
            box_blur_vertical(
                &scratch,
                &mut self.pixels,
                self.width as usize,
                self.height as usize,
                box_r,
            );
        }
    }
}

/// Abstract thumbnail image loader used during collage composition.
pub trait ThumbnailLoader {
    /// Loads the image identified by `adapted_path`.
    ///
    /// When `svg_scaled_size` is `Some(size)`, the asset is an SVG and should ideally be
    /// rasterized directly at `size` (matching `QImageReader::setScaledSize` for `.svg`).
    fn load(&self, adapted_path: &str, svg_scaled_size: Option<Size>) -> Option<CoverImage>;
}

/// No-op loader used when no external image assets are provided.
#[derive(Debug, Copy, Clone, Default)]
pub struct NullThumbnailLoader;

impl ThumbnailLoader for NullThumbnailLoader {
    fn load(&self, _adapted_path: &str, _svg_scaled_size: Option<Size>) -> Option<CoverImage> {
        None
    }
}

/// In-memory thumbnail registry backed by a `HashMap<String, CoverImage>`.
#[derive(Debug, Clone, Default)]
pub struct MapThumbnailLoader {
    pub images: HashMap<String, CoverImage>,
}

impl MapThumbnailLoader {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, path: impl Into<String>, image: CoverImage) {
        self.images.insert(path.into(), image);
    }
}

impl ThumbnailLoader for MapThumbnailLoader {
    fn load(&self, adapted_path: &str, svg_scaled_size: Option<Size>) -> Option<CoverImage> {
        let img = self.images.get(adapted_path)?;
        match svg_scaled_size {
            Some(sz) if !sz.is_empty() => Some(img.scaled_smooth(sz)),
            _ => Some(img.clone()),
        }
    }
}

/// Planned grid layout entry produced by `CoverGenerator::plan_grid`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GridCell {
    pub file_name: String,
    pub target: Rect,
}

/// Planned collage layout returned by `CoverGenerator::plan_grid`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GridPlan {
    pub count_x: i32,
    pub count_y: i32,
    pub cells: Vec<GridCell>,
}

/// Multi-thumbnail cover art generator mirroring `CoverGenerator` from `covergenerator.cpp`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CoverGenerator {
    size: Size,
    count_x: i32,
    count_y: i32,
    split: Split,
    blur: i32,
    default_thumbnail: String,
}

impl Default for CoverGenerator {
    fn default() -> Self {
        Self::new()
    }
}

impl CoverGenerator {
    /// Constructs a `CoverGenerator` with VLC Qt defaults (`2x2`, `Split::Divide`, `blur = 0`).
    pub fn new() -> Self {
        Self {
            size: Size::default(),
            count_x: COVERGENERATOR_COUNT,
            count_y: COVERGENERATOR_COUNT,
            split: Split::Divide,
            blur: 0,
            default_thumbnail: COVERGENERATOR_DEFAULT.to_owned(),
        }
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn set_size(&mut self, size: Size) {
        self.size = size;
    }

    pub fn count_x(&self) -> i32 {
        self.count_x
    }

    pub fn set_count_x(&mut self, x: i32) {
        self.count_x = x;
    }

    pub fn count_y(&self) -> i32 {
        self.count_y
    }

    pub fn set_count_y(&mut self, y: i32) {
        self.count_y = y;
    }

    pub fn split(&self) -> Split {
        self.split
    }

    pub fn set_split(&mut self, split: Split) {
        self.split = split;
    }

    pub fn blur_radius(&self) -> i32 {
        self.blur
    }

    pub fn set_blur(&mut self, radius: i32) {
        self.blur = radius;
    }

    pub fn default_thumbnail(&self) -> &str {
        &self.default_thumbnail
    }

    pub fn set_default_thumbnail(&mut self, file_name: impl Into<String>) {
        self.default_thumbnail = file_name.into();
    }

    /// Returns `m_countX * m_countY`.
    pub fn required_no_of_thumbnails(&self) -> i32 {
        self.count_x.saturating_mul(self.count_y)
    }

    /// Validates configuration before rendering.
    pub fn validate(&self) -> VlcResult<()> {
        if self.size.is_empty() {
            return Err(VlcError::InvalidArg(format!(
                "cover size must be positive, got {}x{}",
                self.size.width, self.size.height
            )));
        }
        if self.count_x <= 0 || self.count_y <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "grid counts must be positive, got {}x{}",
                self.count_x, self.count_y
            )));
        }
        Ok(())
    }

    /// Computes the normalized thumbnail list, grid dimensions, and per-cell target rectangles
    /// matching `CoverGenerator::execute` and `CoverGenerator::draw`.
    pub fn plan_grid(&self, mut thumbnails: Vec<String>) -> GridPlan {
        let count = self.count_x.max(0).saturating_mul(self.count_y.max(0));
        let count_x: i32;
        let count_y: i32;

        if thumbnails.is_empty() {
            if self.split == Split::Duplicate {
                let target_len = count.max(0) as usize;
                while thumbnails.len() < target_len {
                    thumbnails.push(self.default_thumbnail.clone());
                }
                count_x = self.count_x.max(1);
                count_y = self.count_y.max(1);
            } else {
                thumbnails.push(self.default_thumbnail.clone());
                count_x = 1;
                count_y = 1;
            }
        } else if self.split == Split::Duplicate {
            let target_len = count.max(0) as usize;
            let mut index = 0usize;
            while thumbnails.len() < target_len {
                let next = thumbnails[index].clone();
                thumbnails.push(next);
                index += 1;
            }
            count_x = self.count_x.max(1);
            count_y = self.count_y.max(1);
        } else {
            count_x = self.count_x.max(1);
            // NOTE: Divide thumbnails across rows based on total count.
            count_y = ((thumbnails.len() as f64) / f64::from(count_x)).ceil() as i32;
        }

        let total = thumbnails.len();
        let width = (f64::from(self.size.width) / f64::from(count_x)).ceil() as i32;
        let height = (f64::from(self.size.height) / f64::from(count_y.max(1))).ceil() as i32;

        let mut cells = Vec::with_capacity(total);
        'outer: for y in 0..count_y {
            for x in 0..count_x {
                let index = (count_x * y + x) as usize;
                if index >= total {
                    break 'outer;
                }

                // NOTE: Handles the wider thumbnail case (e.g. for a 2x1 trailing row).
                let rect = if index == total - 1 && x != count_x - 1 {
                    Rect::new(width * x, height * y, width * count_x - x, height)
                } else {
                    Rect::new(width * x, height * y, width, height)
                };

                let entry = &thumbnails[index];
                let file_name = if entry.is_empty() {
                    self.default_thumbnail.clone()
                } else {
                    entry.clone()
                };

                cells.push(GridCell {
                    file_name,
                    target: rect,
                });
            }
        }

        GridPlan {
            count_x,
            count_y,
            cells,
        }
    }

    /// Executes cover generation using `NullThumbnailLoader` (produces white background + blur).
    pub fn execute(&self, thumbnails: Vec<String>) -> CoverImage {
        self.execute_with_loader(thumbnails, &NullThumbnailLoader)
    }

    /// Executes cover generation using the supplied `ThumbnailLoader`, matching
    /// `CoverGenerator::execute`.
    pub fn execute_with_loader<L: ThumbnailLoader + ?Sized>(
        &self,
        thumbnails: Vec<String>,
        loader: &L,
    ) -> CoverImage {
        let plan = self.plan_grid(thumbnails);
        let mut image = CoverImage::filled(self.size, COLOR_WHITE_RGB32);

        if !image.is_empty() {
            for cell in &plan.cells {
                self.draw_image(&mut image, &cell.file_name, cell.target, loader);
            }

            if self.blur > 0 {
                // Upstream: qt_blurImage(image, 2.5 * (m_blur + 1), true);
                image.blur_gaussian_approx(2.5 * f64::from(self.blur + 1));
            }
        }

        image
    }

    fn draw_image<L: ThumbnailLoader + ?Sized>(
        &self,
        canvas: &mut CoverImage,
        file_name: &str,
        target: Rect,
        loader: &L,
    ) {
        let adapted = url_to_local_file_or_qrc(file_name);
        let lookup_path = if adapted.is_empty() {
            file_name
        } else {
            adapted.as_str()
        };

        let is_svg = ends_with_ignore_ascii_case(file_name, ".svg");
        let loaded = if is_svg {
            // Probe natural size first if available, else request target size directly.
            let probe_size = loader
                .load(lookup_path, None)
                .map(|img| img.size().scaled_by_expanding(target.width, target.height))
                .filter(|sz| !sz.is_empty())
                .unwrap_or_else(|| Size::new(target.width, target.height));
            loader.load(lookup_path, Some(probe_size))
        } else {
            loader.load(lookup_path, None).map(|img| {
                let scaled_size = img.size().scaled_by_expanding(target.width, target.height);
                if !scaled_size.is_empty() {
                    img.scaled_smooth(scaled_size)
                } else {
                    img
                }
            })
        };

        let Some(image) = loaded else {
            if file_name != self.default_thumbnail {
                self.draw_image(canvas, &self.default_thumbnail, target, loader);
            }
            return;
        };

        let src_x = (f64::from(image.width() - target.width) / 2.0).ceil() as i32;
        let src_y = (f64::from(image.height() - target.height) / 2.0).ceil() as i32;
        let source = Rect::new(src_x, src_y, target.width, target.height);

        canvas.blit(target, &image, source);
    }

    /// Maps a media library parent type to its filename prefix (`CoverGenerator::getPrefix`).
    pub const fn get_prefix(parent_type: VlcMlParentType) -> &'static str {
        match parent_type {
            VlcMlParentType::Genre => "genre",
            VlcMlParentType::Group => "group",
            VlcMlParentType::Folder => "folder",
            VlcMlParentType::Playlist => "playlist",
            VlcMlParentType::Unknown => "unknown",
        }
    }
}

/// Converts `qrc://...` or `file://...` URLs into QRC (`:/...`) or local file paths,
/// matching `QQmlFile::urlToLocalFileOrQrc`.
pub fn url_to_local_file_or_qrc(url: &str) -> String {
    if let Some(rest) = url.strip_prefix("qrc://") {
        let trimmed = rest.trim_start_matches('/');
        return format!(":/{trimmed}");
    }
    if let Some(rest) = url.strip_prefix("qrc:/") {
        let trimmed = rest.trim_start_matches('/');
        return format!(":/{trimmed}");
    }
    if let Some(rest) = url.strip_prefix("file:///") {
        // Windows drive letter path (e.g. file:///C:/path -> C:/path) vs POSIX (/path)
        let bytes = rest.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return rest.to_owned();
        }
        return format!("/{rest}");
    }
    if let Some(rest) = url.strip_prefix("file://") {
        return rest.to_owned();
    }
    url.to_owned()
}

fn ends_with_ignore_ascii_case(haystack: &str, suffix: &str) -> bool {
    if haystack.len() < suffix.len() {
        return false;
    }
    let start = haystack.len() - suffix.len();
    haystack
        .get(start..)
        .is_some_and(|tail| tail.eq_ignore_ascii_case(suffix))
}

fn bilerp_rgb32(c00: u32, c10: u32, c01: u32, c11: u32, fx: f64, fy: f64) -> u32 {
    let w00 = (1.0 - fx) * (1.0 - fy);
    let w10 = fx * (1.0 - fy);
    let w01 = (1.0 - fx) * fy;
    let w11 = fx * fy;

    let r = bilerp_chan(c00 >> 16, c10 >> 16, c01 >> 16, c11 >> 16, w00, w10, w01, w11);
    let g = bilerp_chan(c00 >> 8, c10 >> 8, c01 >> 8, c11 >> 8, w00, w10, w01, w11);
    let b = bilerp_chan(c00, c10, c01, c11, w00, w10, w01, w11);

    0xFF00_0000 | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

#[allow(clippy::too_many_arguments)]
fn bilerp_chan(
    c00: u32,
    c10: u32,
    c01: u32,
    c11: u32,
    w00: f64,
    w10: f64,
    w01: f64,
    w11: f64,
) -> u8 {
    let val = f64::from(c00 & 0xFF) * w00
        + f64::from(c10 & 0xFF) * w10
        + f64::from(c01 & 0xFF) * w01
        + f64::from(c11 & 0xFF) * w11;
    val.round().clamp(0.0, 255.0) as u8
}

fn box_blur_horizontal(src: &[u32], dst: &mut [u32], width: usize, height: usize, radius: i32) {
    let win = (2 * radius + 1) as u32;
    let max_x = (width as i32) - 1;

    for y in 0..height {
        let row = y * width;
        let mut sum_r: u32 = 0;
        let mut sum_g: u32 = 0;
        let mut sum_b: u32 = 0;

        for k in -radius..=radius {
            let sx = k.clamp(0, max_x) as usize;
            let px = src[row + sx];
            sum_r += (px >> 16) & 0xFF;
            sum_g += (px >> 8) & 0xFF;
            sum_b += px & 0xFF;
        }

        for x in 0..width {
            let r = (sum_r + win / 2) / win;
            let g = (sum_g + win / 2) / win;
            let b = (sum_b + win / 2) / win;
            dst[row + x] = 0xFF00_0000 | (r << 16) | (g << 8) | b;

            let out_x = ((x as i32) - radius).clamp(0, max_x) as usize;
            let in_x = ((x as i32) + radius + 1).clamp(0, max_x) as usize;
            let p_out = src[row + out_x];
            let p_in = src[row + in_x];

            sum_r = sum_r + ((p_in >> 16) & 0xFF) - ((p_out >> 16) & 0xFF);
            sum_g = sum_g + ((p_in >> 8) & 0xFF) - ((p_out >> 8) & 0xFF);
            sum_b = sum_b + (p_in & 0xFF) - (p_out & 0xFF);
        }
    }
}

fn box_blur_vertical(src: &[u32], dst: &mut [u32], width: usize, height: usize, radius: i32) {
    let win = (2 * radius + 1) as u32;
    let max_y = (height as i32) - 1;

    for x in 0..width {
        let mut sum_r: u32 = 0;
        let mut sum_g: u32 = 0;
        let mut sum_b: u32 = 0;

        for k in -radius..=radius {
            let sy = k.clamp(0, max_y) as usize;
            let px = src[sy * width + x];
            sum_r += (px >> 16) & 0xFF;
            sum_g += (px >> 8) & 0xFF;
            sum_b += px & 0xFF;
        }

        for y in 0..height {
            let r = (sum_r + win / 2) / win;
            let g = (sum_g + win / 2) / win;
            let b = (sum_b + win / 2) / win;
            dst[y * width + x] = 0xFF00_0000 | (r << 16) | (g << 8) | b;

            let out_y = ((y as i32) - radius).clamp(0, max_y) as usize;
            let in_y = ((y as i32) + radius + 1).clamp(0, max_y) as usize;
            let p_out = src[out_y * width + x];
            let p_in = src[in_y * width + x];

            sum_r = sum_r + ((p_in >> 16) & 0xFF) - ((p_out >> 16) & 0xFF);
            sum_g = sum_g + ((p_in >> 8) & 0xFF) - ((p_out >> 8) & 0xFF);
            sum_b = sum_b + (p_in & 0xFF) - (p_out & 0xFF);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_prefixes_match_upstream() {
        let generator = CoverGenerator::new();
        assert_eq!(generator.count_x(), 2);
        assert_eq!(generator.count_y(), 2);
        assert_eq!(generator.required_no_of_thumbnails(), 4);
        assert_eq!(generator.split(), Split::Divide);
        assert_eq!(generator.blur_radius(), 0);
        assert_eq!(generator.default_thumbnail(), COVERGENERATOR_DEFAULT);
        assert_eq!(COVERGENERATOR_STORAGE, "/art/qt-covers");

        assert_eq!(CoverGenerator::get_prefix(VlcMlParentType::Genre), "genre");
        assert_eq!(CoverGenerator::get_prefix(VlcMlParentType::Group), "group");
        assert_eq!(
            CoverGenerator::get_prefix(VlcMlParentType::Folder),
            "folder"
        );
        assert_eq!(
            CoverGenerator::get_prefix(VlcMlParentType::Playlist),
            "playlist"
        );
        assert_eq!(
            CoverGenerator::get_prefix(VlcMlParentType::Unknown),
            "unknown"
        );
    }

    #[test]
    fn grid_planning_divide_and_duplicate_modes() {
        let mut generator = CoverGenerator::new();
        generator.set_size(Size::new(100, 100));

        // Empty list in Divide mode collapses to 1x1 default thumbnail.
        let empty_divide = generator.plan_grid(Vec::new());
        assert_eq!(empty_divide.count_x, 1);
        assert_eq!(empty_divide.count_y, 1);
        assert_eq!(empty_divide.cells.len(), 1);
        assert_eq!(empty_divide.cells[0].file_name, COVERGENERATOR_DEFAULT);
        assert_eq!(empty_divide.cells[0].target, Rect::new(0, 0, 100, 100));

        // 3 thumbnails in 2x2 Divide mode -> last cell spans full second row width.
        let three_divide = generator.plan_grid(vec!["a.png".into(), "".into(), "c.png".into()]);
        assert_eq!(three_divide.count_x, 2);
        assert_eq!(three_divide.count_y, 2);
        assert_eq!(three_divide.cells.len(), 3);
        assert_eq!(three_divide.cells[1].file_name, COVERGENERATOR_DEFAULT);
        assert_eq!(three_divide.cells[2].target, Rect::new(0, 50, 100, 50));

        // Duplicate mode repeats available thumbnails up to count_x * count_y.
        generator.set_split(Split::Duplicate);
        let two_dup = generator.plan_grid(vec!["a.png".into(), "b.png".into()]);
        assert_eq!(two_dup.count_x, 2);
        assert_eq!(two_dup.count_y, 2);
        assert_eq!(
            two_dup
                .cells
                .iter()
                .map(|c| c.file_name.as_str())
                .collect::<Vec<_>>(),
            vec!["a.png", "b.png", "a.png", "b.png"]
        );
    }

    #[test]
    fn url_normalization_and_expanding_scale() {
        assert_eq!(
            url_to_local_file_or_qrc("qrc:///placeholder/noart.svg"),
            ":/placeholder/noart.svg"
        );
        assert_eq!(
            url_to_local_file_or_qrc("qrc:/icons/cover.png"),
            ":/icons/cover.png"
        );
        assert_eq!(
            url_to_local_file_or_qrc("file:///C:/covers/a.jpg"),
            "C:/covers/a.jpg"
        );
        assert_eq!(
            url_to_local_file_or_qrc("file:///tmp/cover.png"),
            "/tmp/cover.png"
        );

        let wide = Size::new(200, 100).scaled_by_expanding(100, 100);
        assert_eq!(wide, Size::new(200, 100));
        let tall = Size::new(100, 200).scaled_by_expanding(100, 100);
        assert_eq!(tall, Size::new(100, 200));
    }

    #[test]
    fn composite_quadrant_rendering_with_fallback_and_blur() {
        let mut loader = MapThumbnailLoader::new();
        let red = 0xFFFF_0000;
        let blue = 0xFF00_00FF;
        let green = 0xFF00_FF00;

        loader.insert("red.png", CoverImage::filled(Size::new(16, 16), red));
        loader.insert("blue.png", CoverImage::filled(Size::new(16, 16), blue));
        loader.insert(
            ":/placeholder/noart_albumCover.svg",
            CoverImage::filled(Size::new(16, 16), green),
        );

        let mut generator = CoverGenerator::new();
        generator.set_size(Size::new(16, 16));
        generator.set_split(Split::Duplicate);

        // Missing "missing.png" falls back to default (green).
        let img =
            generator.execute_with_loader(vec!["red.png".into(), "missing.png".into()], &loader);
        assert_eq!(img.width(), 16);
        assert_eq!(img.height(), 16);
        assert_eq!(img.pixel(2, 2), Some(red));
        assert_eq!(img.pixel(12, 2), Some(green));
        assert_eq!(img.pixel(2, 12), Some(red));
        assert_eq!(img.pixel(12, 12), Some(green));

        // Blur blends boundary pixels between red and green quadrants.
        generator.set_blur(2);
        let blurred =
            generator.execute_with_loader(vec!["red.png".into(), "blue.png".into()], &loader);
        let edge_px = blurred.pixel(8, 2).expect("valid center-edge pixel");
        assert_ne!(edge_px, red);
        assert_ne!(edge_px, blue);
    }
}
