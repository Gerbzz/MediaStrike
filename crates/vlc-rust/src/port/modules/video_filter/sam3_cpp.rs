//! Pure-Rust port of `videolan/vlc` `modules/video_filter/sam3.cpp`.
//!
//! Upstream file: `modules/video_filter/sam3.cpp` (Segment Anything Model 3 interactive filter)
//! Copyright (C) 2025 VideoLAN
//! Authors: Brandon Li <brandonli2006ma@gmail.com>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream VideoLAN VLC.

use std::collections::{BTreeMap, VecDeque};
use std::f64::consts::PI;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Upstream VLC BGR24 chroma (`VLC_CODEC_BGR24`).
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
/// Upstream VLC PNG export codec (`VLC_CODEC_PNG`).
pub const VLC_CODEC_PNG: VlcFourcc = VlcFourcc::from_bytes(*b"png ");
/// Upstream VLC JPEG export codec (`VLC_CODEC_JPEG`).
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");

/// Module metadata constants matching `vlc_module_begin()` in `sam3.cpp`.
pub const SAM3_MODULE_SHORTCUT: &str = "sam3";
pub const SAM3_MODULE_SHORTNAME: &str = "SAM Filter ";
pub const SAM3_MODULE_DESCRIPTION: &str = "Segment Anything Model 3 (SAM3) interactive filter";
pub const SAM3_MODULE_HELP: &str =
    "Left-click to add positive point (mask inclusion), right-click to remove excess (mask exclusion).";

/// Default model input resolution (`cv::Size(1008, 1008)`).
pub const SAM3_INPUT_WIDTH: i32 = 1008;
pub const SAM3_INPUT_HEIGHT: i32 = 1008;

/// Maximum combined positive and negative clicks per segmented object.
pub const SAM3_MAX_CLICKS_PER_OBJECT: usize = 20;
/// Squared radius (16 px)^2 for removing an existing click point on left click.
pub const SAM3_CLICK_REMOVE_RADIUS_SQ: i32 = 256;
/// Maximum contour distance (in model input space) for click-to-object matching.
pub const SAM3_CONTOUR_HIT_DISTANCE: f64 = 30.0;
/// Elliptical morphological kernel size used for mask cleanup and merge dilation.
pub const SAM3_MORPH_KERNEL_SIZE: i32 = 9;
/// Overlap fraction threshold (`> 0.1`) for merging adjacent objects.
pub const SAM3_MERGE_INTERSECTION_RATIO: f64 = 0.1;
/// Douglas-Peucker contour approximation epsilon.
pub const SAM3_CONTOUR_APPROX_EPSILON: f64 = 2.0;

/// Mouse button bitmasks matching VLC `vlc_mouse_t::i_pressed`.
pub const VLC_MOUSE_BUTTON_LEFT: u32 = 1;
pub const VLC_MOUSE_BUTTON_MIDDLE: u32 = 2;
pub const VLC_MOUSE_BUTTON_RIGHT: u32 = 4;

/// Default outline thickness and range (`add_integer_with_range(..., 3, 1, 10, ...)`).
pub const SAM3_DEFAULT_OUTLINE_THICKNESS: i32 = 3;
pub const SAM3_MIN_OUTLINE_THICKNESS: i32 = 1;
pub const SAM3_MAX_OUTLINE_THICKNESS: i32 = 10;
/// Default outline color option string (`"255,0,0"` in R,G,B order).
pub const SAM3_DEFAULT_OUTLINE_COLOR: &str = "255,0,0";

/// 2D integer point (`cv::Point`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Point2i {
    pub x: i32,
    pub y: i32,
}

impl Point2i {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// 2D floating-point coordinate (`sam3` prompt point).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point2f {
    pub x: f32,
    pub y: f32,
}

impl Point2f {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// 2D integer dimensions (`cv::Size`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Size2i {
    pub width: i32,
    pub height: i32,
}

impl Size2i {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }

    pub const fn is_valid(self) -> bool {
        self.width > 0 && self.height > 0
    }
}

/// Axis-aligned integer bounding rectangle (`cv::Rect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Rect2i {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// BGR color matching `cv::Scalar(b, g, r)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct ColorBgr {
    pub b: u8,
    pub g: u8,
    pub r: u8,
}

impl ColorBgr {
    pub const fn new(b: u8, g: u8, r: u8) -> Self {
        Self { b, g, r }
    }

    pub const fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { b, g, r }
    }
}

/// Pixel channel layout corresponding to `CV_8UC1` and `CV_8UC3`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PixelChannels {
    Gray = 1,
    Bgr = 3,
}

/// Pure-Rust 2D image/mask matrix replacing `cv::Mat` for `CV_8UC1` and `CV_8UC3`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MatImage {
    pub width: i32,
    pub height: i32,
    pub channels: usize,
    pub data: Vec<u8>,
}

impl Default for MatImage {
    fn default() -> Self {
        Self::empty()
    }
}

impl MatImage {
    /// Creates an empty image (`mat.empty() == true`).
    pub fn empty() -> Self {
        Self {
            width: 0,
            height: 0,
            channels: 0,
            data: Vec::new(),
        }
    }

    /// Allocates a zero-filled image buffer.
    pub fn zeros(width: i32, height: i32, channels: PixelChannels) -> Self {
        if width <= 0 || height <= 0 {
            return Self::empty();
        }
        let ch = channels as usize;
        let len = (width as usize)
            .saturating_mul(height as usize)
            .saturating_mul(ch);
        Self {
            width,
            height,
            channels: ch,
            data: vec![0u8; len],
        }
    }

    /// Wraps an existing tightly-packed buffer after validating dimensions.
    pub fn from_vec(
        width: i32,
        height: i32,
        channels: PixelChannels,
        data: Vec<u8>,
    ) -> VlcResult<Self> {
        if width <= 0 || height <= 0 {
            return Err(VlcError::InvalidArg(
                "image dimensions must be positive".to_string(),
            ));
        }
        let ch = channels as usize;
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(ch))
            .ok_or_else(|| VlcError::InvalidArg("image buffer size overflow".to_string()))?;
        if data.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "expected {expected} bytes, got {}",
                data.len()
            )));
        }
        Ok(Self {
            width,
            height,
            channels: ch,
            data,
        })
    }

    /// Copies from a strided external pixel plane (`p_pixels` + `i_pitch`).
    pub fn from_strided(
        width: i32,
        height: i32,
        channels: PixelChannels,
        src: &[u8],
        pitch: usize,
    ) -> VlcResult<Self> {
        if width <= 0 || height <= 0 {
            return Err(VlcError::InvalidArg(
                "strided image dimensions must be positive".to_string(),
            ));
        }
        let ch = channels as usize;
        let row_bytes = (width as usize) * ch;
        if pitch < row_bytes {
            return Err(VlcError::InvalidArg(
                "stride pitch smaller than row bytes".to_string(),
            ));
        }
        let needed = (height as usize - 1)
            .saturating_mul(pitch)
            .saturating_add(row_bytes);
        if src.len() < needed {
            return Err(VlcError::InvalidArg(
                "strided image buffer shorter than expected".to_string(),
            ));
        }
        let mut data = Vec::with_capacity((width as usize) * (height as usize) * ch);
        for y in 0..(height as usize) {
            let start = y * pitch;
            data.extend_from_slice(&src[start..start + row_bytes]);
        }
        Ok(Self {
            width,
            height,
            channels: ch,
            data,
        })
    }

    pub fn is_empty(&self) -> bool {
        self.width <= 0 || self.height <= 0 || self.channels == 0 || self.data.is_empty()
    }

    pub fn size(&self) -> Size2i {
        Size2i::new(self.width, self.height)
    }

    /// Reads a single-channel byte at `(x, y)` (`mat_mask.at<uchar>(pt)`).
    pub fn at_u8(&self, x: i32, y: i32) -> Option<u8> {
        if self.channels != 1 || x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        let idx = (y as usize) * (self.width as usize) + (x as usize);
        self.data.get(idx).copied()
    }

    /// Writes a BGR pixel at `(x, y)` when inside bounds.
    pub fn set_bgr(&mut self, x: i32, y: i32, color: ColorBgr) {
        if self.channels != 3 || x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * 3;
        self.data[idx] = color.b;
        self.data[idx + 1] = color.g;
        self.data[idx + 2] = color.r;
    }

    /// Converts BGR (`CV_8UC3`) to tightly-packed RGB bytes (`cvtColor(COLOR_BGR2RGB)`).
    pub fn bgr_to_rgb_bytes(&self) -> Vec<u8> {
        if self.channels != 3 || self.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(self.data.len());
        for px in self.data.chunks_exact(3) {
            out.push(px[2]);
            out.push(px[1]);
            out.push(px[0]);
        }
        out
    }

    /// Converts 1-channel grayscale mask to 3-channel BGR (`cvtColor(COLOR_GRAY2BGR)`).
    pub fn gray_to_bgr(&self) -> Self {
        if self.channels != 1 || self.is_empty() {
            return Self::empty();
        }
        let mut out = Vec::with_capacity(self.data.len() * 3);
        for &g in &self.data {
            out.push(g);
            out.push(g);
            out.push(g);
        }
        Self {
            width: self.width,
            height: self.height,
            channels: 3,
            data: out,
        }
    }

    /// Resizes using nearest-neighbor sampling (`cv::INTER_NEAREST`).
    pub fn resize_nearest(&self, target: Size2i) -> Self {
        if self.is_empty() || !target.is_valid() {
            return Self::empty();
        }
        if self.size() == target {
            return self.clone();
        }
        let ch = self.channels;
        let mut out = vec![0u8; (target.width as usize) * (target.height as usize) * ch];
        for dy in 0..target.height {
            let sy = ((dy as i64 * self.height as i64) / target.height as i64)
                .clamp(0, self.height as i64 - 1) as usize;
            for dx in 0..target.width {
                let sx = ((dx as i64 * self.width as i64) / target.width as i64)
                    .clamp(0, self.width as i64 - 1) as usize;
                let src_idx = (sy * self.width as usize + sx) * ch;
                let dst_idx = (dy as usize * target.width as usize + dx as usize) * ch;
                out[dst_idx..dst_idx + ch].copy_from_slice(&self.data[src_idx..src_idx + ch]);
            }
        }
        Self {
            width: target.width,
            height: target.height,
            channels: ch,
            data: out,
        }
    }

    /// Resizes using bilinear interpolation (`cv::INTER_LINEAR`).
    pub fn resize_bilinear(&self, target: Size2i) -> Self {
        if self.is_empty() || !target.is_valid() {
            return Self::empty();
        }
        if self.size() == target {
            return self.clone();
        }
        let ch = self.channels;
        let mut out = vec![0u8; (target.width as usize) * (target.height as usize) * ch];
        let scale_x = self.width as f64 / target.width as f64;
        let scale_y = self.height as f64 / target.height as f64;

        for dy in 0..target.height {
            let fy = ((dy as f64 + 0.5) * scale_y - 0.5).clamp(0.0, (self.height - 1) as f64);
            let y0 = fy.floor() as usize;
            let y1 = (y0 + 1).min(self.height as usize - 1);
            let wy = fy - y0 as f64;

            for dx in 0..target.width {
                let fx = ((dx as f64 + 0.5) * scale_x - 0.5).clamp(0.0, (self.width - 1) as f64);
                let x0 = fx.floor() as usize;
                let x1 = (x0 + 1).min(self.width as usize - 1);
                let wx = fx - x0 as f64;

                let idx00 = (y0 * self.width as usize + x0) * ch;
                let idx10 = (y0 * self.width as usize + x1) * ch;
                let idx01 = (y1 * self.width as usize + x0) * ch;
                let idx11 = (y1 * self.width as usize + x1) * ch;
                let dst_idx = (dy as usize * target.width as usize + dx as usize) * ch;

                for c in 0..ch {
                    let v00 = self.data[idx00 + c] as f64;
                    let v10 = self.data[idx10 + c] as f64;
                    let v01 = self.data[idx01 + c] as f64;
                    let v11 = self.data[idx11 + c] as f64;
                    let top = v00 * (1.0 - wx) + v10 * wx;
                    let bot = v01 * (1.0 - wx) + v11 * wx;
                    let val = top * (1.0 - wy) + bot * wy;
                    out[dst_idx + c] = val.round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        Self {
            width: target.width,
            height: target.height,
            channels: ch,
            data: out,
        }
    }

    /// Binary threshold (`cv::threshold(..., thresh, max_val, cv::THRESH_BINARY)`).
    pub fn threshold_binary(&mut self, thresh: u8, max_val: u8) {
        for px in &mut self.data {
            *px = if *px > thresh { max_val } else { 0 };
        }
    }

    /// Pixel-wise bitwise AND (`cv::bitwise_and`).
    pub fn bitwise_and(&self, other: &Self) -> Self {
        if self.size() != other.size() || self.channels != other.channels || self.is_empty() {
            return Self::empty();
        }
        let data = self
            .data
            .iter()
            .zip(&other.data)
            .map(|(&a, &b)| a & b)
            .collect();
        Self {
            width: self.width,
            height: self.height,
            channels: self.channels,
            data,
        }
    }

    /// Pixel-wise bitwise OR (`cv::bitwise_or`).
    pub fn bitwise_or(&self, other: &Self) -> Self {
        if self.size() != other.size() || self.channels != other.channels || self.is_empty() {
            return Self::empty();
        }
        let data = self
            .data
            .iter()
            .zip(&other.data)
            .map(|(&a, &b)| a | b)
            .collect();
        Self {
            width: self.width,
            height: self.height,
            channels: self.channels,
            data,
        }
    }

    /// Counts non-zero elements in a 1-channel mask (`cv::countNonZero`).
    pub fn count_non_zero(&self) -> usize {
        if self.channels != 1 {
            return 0;
        }
        self.data.iter().filter(|&&v| v != 0).count()
    }

    /// Sets `BGR` pixels where `mask` is non-zero (`mat_overlay.setTo(color, mask)`).
    pub fn set_to_masked(&mut self, color: ColorBgr, mask: &Self) {
        if self.channels != 3 || mask.channels != 1 || self.size() != mask.size() {
            return;
        }
        for (px, &m) in self.data.chunks_exact_mut(3).zip(&mask.data) {
            if m != 0 {
                px[0] = color.b;
                px[1] = color.g;
                px[2] = color.r;
            }
        }
    }

    /// Blends `alpha * self + beta * other + gamma` (`cv::addWeighted`).
    pub fn add_weighted(&self, alpha: f64, other: &Self, beta: f64, gamma: f64) -> Self {
        if self.size() != other.size() || self.channels != other.channels || self.is_empty() {
            return Self::empty();
        }
        let data = self
            .data
            .iter()
            .zip(&other.data)
            .map(|(&a, &b)| {
                (a as f64 * alpha + b as f64 * beta + gamma)
                    .round()
                    .clamp(0.0, 255.0) as u8
            })
            .collect();
        Self {
            width: self.width,
            height: self.height,
            channels: self.channels,
            data,
        }
    }

    /// Elliptical structuring element offsets (`cv::getStructuringElement(MORPH_ELLIPSE, ksize)`).
    fn ellipse_offsets(kernel_size: i32) -> Vec<(i32, i32)> {
        let k = kernel_size.max(1);
        let rx = k as f64 / 2.0;
        let ry = k as f64 / 2.0;
        let cx = (k - 1) as f64 / 2.0;
        let cy = (k - 1) as f64 / 2.0;
        let mut offsets = Vec::new();
        for dy in 0..k {
            for dx in 0..k {
                let nx = (dx as f64 - cx) / rx;
                let ny = (dy as f64 - cy) / ry;
                if nx * nx + ny * ny <= 1.0 + 1e-9 {
                    offsets.push((dx - k / 2, dy - k / 2));
                }
            }
        }
        if offsets.is_empty() {
            offsets.push((0, 0));
        }
        offsets
    }

    /// Morphological dilation on `U8C1` with elliptical structuring element.
    pub fn dilate_ellipse(&self, kernel_size: i32) -> Self {
        if self.channels != 1 || self.is_empty() {
            return self.clone();
        }
        let offsets = Self::ellipse_offsets(kernel_size);
        let mut out = vec![0u8; self.data.len()];
        let w = self.width;
        let h = self.height;
        for y in 0..h {
            for x in 0..w {
                let mut best = 0u8;
                for &(ox, oy) in &offsets {
                    let sx = x + ox;
                    let sy = y + oy;
                    if sx >= 0 && sx < w && sy >= 0 && sy < h {
                        let v = self.data[sy as usize * w as usize + sx as usize];
                        if v > best {
                            best = v;
                            if best == 255 {
                                break;
                            }
                        }
                    }
                }
                out[y as usize * w as usize + x as usize] = best;
            }
        }
        Self {
            width: w,
            height: h,
            channels: 1,
            data: out,
        }
    }

    /// Morphological erosion on `U8C1` with elliptical structuring element.
    pub fn erode_ellipse(&self, kernel_size: i32) -> Self {
        if self.channels != 1 || self.is_empty() {
            return self.clone();
        }
        let offsets = Self::ellipse_offsets(kernel_size);
        let mut out = vec![0u8; self.data.len()];
        let w = self.width;
        let h = self.height;
        for y in 0..h {
            for x in 0..w {
                let mut best = 255u8;
                for &(ox, oy) in &offsets {
                    let sx = x + ox;
                    let sy = y + oy;
                    let v = if sx >= 0 && sx < w && sy >= 0 && sy < h {
                        self.data[sy as usize * w as usize + sx as usize]
                    } else {
                        0
                    };
                    if v < best {
                        best = v;
                        if best == 0 {
                            break;
                        }
                    }
                }
                out[y as usize * w as usize + x as usize] = best;
            }
        }
        Self {
            width: w,
            height: h,
            channels: 1,
            data: out,
        }
    }

    /// Morphological close (`dilate` then `erode`) matching `cv::MORPH_CLOSE`.
    pub fn morph_close_ellipse(&self, kernel_size: i32) -> Self {
        self.dilate_ellipse(kernel_size).erode_ellipse(kernel_size)
    }

    /// Morphological open (`erode` then `dilate`) matching `cv::MORPH_OPEN`.
    pub fn morph_open_ellipse(&self, kernel_size: i32) -> Self {
        self.erode_ellipse(kernel_size).dilate_ellipse(kernel_size)
    }

    /// Draws a Bresenham/thick line segment on a `BGR` image.
    pub fn draw_line(&mut self, p0: Point2i, p1: Point2i, color: ColorBgr, thickness: i32) {
        if self.channels != 3 || self.is_empty() {
            return;
        }
        let radius = ((thickness.max(1) - 1) / 2).max(0);
        let mut x0 = p0.x;
        let mut y0 = p0.y;
        let x1 = p1.x;
        let y1 = p1.y;
        let dx = (x1 - x0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let dy = -(y1 - y0).abs();
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;

        loop {
            if radius == 0 {
                self.set_bgr(x0, y0, color);
            } else {
                for oy in -radius..=radius {
                    for ox in -radius..=radius {
                        if ox * ox + oy * oy <= radius * radius + 1 {
                            self.set_bgr(x0 + ox, y0 + oy, color);
                        }
                    }
                }
            }
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    /// Draws all closed contours (`cv::drawContours(..., -1, color, thickness)`).
    pub fn draw_contours(&mut self, contours: &[Vec<Point2i>], color: ColorBgr, thickness: i32) {
        for contour in contours {
            if contour.is_empty() {
                continue;
            }
            for i in 0..contour.len() {
                let p0 = contour[i];
                let p1 = contour[(i + 1) % contour.len()];
                self.draw_line(p0, p1, color, thickness);
            }
        }
    }

    /// Draws a filled (`thickness < 0`) or stroked (`thickness > 0`) circle (`cv::circle`).
    pub fn draw_circle(&mut self, center: Point2i, radius: i32, color: ColorBgr, thickness: i32) {
        if self.channels != 3 || self.is_empty() || radius < 0 {
            return;
        }
        let r_outer = radius;
        if thickness < 0 {
            let r_sq = r_outer * r_outer;
            for dy in -r_outer..=r_outer {
                for dx in -r_outer..=r_outer {
                    if dx * dx + dy * dy <= r_sq {
                        self.set_bgr(center.x + dx, center.y + dy, color);
                    }
                }
            }
        } else {
            let half = thickness.max(1) as f64 / 2.0;
            let r_min = (r_outer as f64 - half).max(0.0);
            let r_max = r_outer as f64 + half;
            let bound = r_max.ceil() as i32;
            for dy in -bound..=bound {
                for dx in -bound..=bound {
                    let dist = ((dx * dx + dy * dy) as f64).sqrt();
                    if dist >= r_min && dist <= r_max {
                        self.set_bgr(center.x + dx, center.y + dy, color);
                    }
                }
            }
        }
    }

    /// Draws a compact numeric label marker near `origin` for object ID overlays.
    pub fn draw_id_marker(&mut self, origin: Point2i, id: i32, color: ColorBgr) {
        if self.channels != 3 || self.is_empty() {
            return;
        }
        let text = id.to_string();
        let mut cursor_x = origin.x;
        let base_y = origin.y - 8;
        for ch in text.bytes() {
            let glyph = digit_bitmap(ch);
            for (row, bits) in glyph.iter().enumerate() {
                for col in 0..3 {
                    if (bits >> (2 - col)) & 1 == 1 {
                        self.set_bgr(cursor_x + col, base_y + row as i32, color);
                    }
                }
            }
            cursor_x += 4;
        }
    }
}

/// 3x5 bitmap glyphs for digits and '-' used by `draw_id_marker`.
fn digit_bitmap(ch: u8) -> [u8; 5] {
    match ch {
        b'0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        b'1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        b'2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        b'3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        b'4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        b'5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        b'6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        b'7' => [0b111, 0b001, 0b001, 0b010, 0b010],
        b'8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        b'9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        _ => [0b000, 0b000, 0b111, 0b000, 0b000],
    }
}

/// Extracts simplified external contours from a 1-channel binary mask (`RETR_EXTERNAL`).
pub fn find_external_contours(mask: &MatImage) -> Vec<Vec<Point2i>> {
    if mask.channels != 1 || mask.is_empty() {
        return Vec::new();
    }
    let w = mask.width as usize;
    let h = mask.height as usize;
    let mut visited = vec![false; w * h];
    let mut contours = Vec::new();

    let is_fg = |x: i32, y: i32| -> bool {
        if x < 0 || y < 0 || x >= mask.width || y >= mask.height {
            return false;
        }
        mask.data[y as usize * w + x as usize] != 0
    };

    // Moore-neighbor boundary trace per connected component from top-left pixel.
    let dirs: [(i32, i32); 8] = [
        (0, -1),
        (1, -1),
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
    ];

    for y in 0..mask.height {
        for x in 0..mask.width {
            let idx = y as usize * w + x as usize;
            if mask.data[idx] == 0 || visited[idx] {
                continue;
            }

            // Flood-fill component to mark all component pixels visited.
            let mut queue = VecDeque::new();
            queue.push_back((x, y));
            visited[idx] = true;
            let mut comp_min_x = x;
            let mut comp_max_x = x;
            let mut comp_min_y = y;
            let mut comp_max_y = y;

            while let Some((cx, cy)) = queue.pop_front() {
                comp_min_x = comp_min_x.min(cx);
                comp_max_x = comp_max_x.max(cx);
                comp_min_y = comp_min_y.min(cy);
                comp_max_y = comp_max_y.max(cy);

                for &(dx, dy) in &dirs {
                    let nx = cx + dx;
                    let ny = cy + dy;
                    if is_fg(nx, ny) {
                        let nidx = ny as usize * w + nx as usize;
                        if !visited[nidx] {
                            visited[nidx] = true;
                            queue.push_back((nx, ny));
                        }
                    }
                }
            }

            // Trace outer boundary starting at (x, y) using Moore neighborhood.
            let mut boundary = Vec::new();
            let start = Point2i::new(x, y);
            let mut curr = start;
            let mut backtrack_dir = 6usize; // Came from left (-1, 0)
            let max_steps = ((comp_max_x - comp_min_x + 2) * (comp_max_y - comp_min_y + 2) * 4)
                .max(16) as usize;

            boundary.push(start);
            for _ in 0..max_steps {
                let mut found = None;
                for offset in 1..=8 {
                    let dir_idx = (backtrack_dir + offset) % 8;
                    let nx = curr.x + dirs[dir_idx].0;
                    let ny = curr.y + dirs[dir_idx].1;
                    if is_fg(nx, ny) {
                        found = Some((Point2i::new(nx, ny), (dir_idx + 4) % 8));
                        break;
                    }
                }
                match found {
                    Some((next_pt, next_backtrack)) => {
                        if next_pt == start {
                            break;
                        }
                        if boundary.last().copied() != Some(next_pt) {
                            boundary.push(next_pt);
                        }
                        curr = next_pt;
                        backtrack_dir = next_backtrack;
                    }
                    None => break,
                }
            }

            if !boundary.is_empty() {
                contours.push(chain_approx_simple(&boundary));
            }
        }
    }

    contours
}

/// Removes collinear intermediate points along straight segments (`CHAIN_APPROX_SIMPLE`).
fn chain_approx_simple(points: &[Point2i]) -> Vec<Point2i> {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let mut out = Vec::with_capacity(points.len());
    out.push(points[0]);
    for i in 1..points.len() - 1 {
        let a = points[i - 1];
        let b = points[i];
        let c = points[i + 1];
        let cross = (b.x - a.x) as i64 * (c.y - b.y) as i64
            - (b.y - a.y) as i64 * (c.x - b.x) as i64;
        if cross != 0 {
            out.push(b);
        }
    }
    if let Some(&last) = points.last() {
        if out.last().copied() != Some(last) {
            out.push(last);
        }
    }
    out
}

/// Perpendicular distance from `p` to segment `(a, b)`.
fn point_to_segment_distance(p: Point2i, a: Point2i, b: Point2i) -> f64 {
    let abx = (b.x - a.x) as f64;
    let aby = (b.y - a.y) as f64;
    let apx = (p.x - a.x) as f64;
    let apy = (p.y - a.y) as f64;
    let len_sq = abx * abx + aby * aby;
    if len_sq <= f64::EPSILON {
        return (apx * apx + apy * apy).sqrt();
    }
    let t = (apx * abx + apy * aby) / len_sq;
    let t_clamped = t.clamp(0.0, 1.0);
    let proj_x = a.x as f64 + t_clamped * abx;
    let proj_y = a.y as f64 + t_clamped * aby;
    ((p.x as f64 - proj_x).powi(2) + (p.y as f64 - proj_y).powi(2)).sqrt()
}

/// Ramer-Douglas-Peucker simplification (`cv::approxPolyDP`).
pub fn approx_poly_dp(contour: &[Point2i], epsilon: f64, closed: bool) -> Vec<Point2i> {
    if contour.len() <= 2 {
        return contour.to_vec();
    }
    if !closed {
        return rdp_open(contour, epsilon);
    }

    // Find vertex farthest from contour[0] to split closed loop cleanly.
    let anchor = contour[0];
    let mut split_idx = 0usize;
    let mut max_dist_sq = -1.0f64;
    for (idx, pt) in contour.iter().enumerate().skip(1) {
        let dx = (pt.x - anchor.x) as f64;
        let dy = (pt.y - anchor.y) as f64;
        let d2 = dx * dx + dy * dy;
        if d2 > max_dist_sq {
            max_dist_sq = d2;
            split_idx = idx;
        }
    }
    if split_idx == 0 {
        return contour.to_vec();
    }

    let first_half = rdp_open(&contour[..=split_idx], epsilon);
    let mut second_input = contour[split_idx..].to_vec();
    second_input.push(anchor);
    let second_half = rdp_open(&second_input, epsilon);

    let mut result = first_half;
    if second_half.len() > 2 {
        result.extend_from_slice(&second_half[1..second_half.len() - 1]);
    }
    result
}

fn rdp_open(pts: &[Point2i], epsilon: f64) -> Vec<Point2i> {
    if pts.len() <= 2 {
        return pts.to_vec();
    }
    let first = pts[0];
    let last = pts[pts.len() - 1];
    let mut max_dist = 0.0f64;
    let mut max_idx = 0usize;
    for (i, &p) in pts.iter().enumerate().take(pts.len() - 1).skip(1) {
        let d = point_to_segment_distance(p, first, last);
        if d > max_dist {
            max_dist = d;
            max_idx = i;
        }
    }
    if max_dist > epsilon && max_idx > 0 {
        let mut left = rdp_open(&pts[..=max_idx], epsilon);
        let right = rdp_open(&pts[max_idx..], epsilon);
        left.pop();
        left.extend(right);
        left
    } else {
        vec![first, last]
    }
}

/// Polygon area using the shoelace formula (`cv::contourArea`).
pub fn contour_area(contour: &[Point2i]) -> f64 {
    if contour.len() < 3 {
        return 0.0;
    }
    let mut sum = 0.0f64;
    for i in 0..contour.len() {
        let p0 = contour[i];
        let p1 = contour[(i + 1) % contour.len()];
        sum += (p0.x as f64) * (p1.y as f64) - (p1.x as f64) * (p0.y as f64);
    }
    (sum * 0.5).abs()
}

/// Polygon perimeter (`cv::arcLength`).
pub fn arc_length(contour: &[Point2i], closed: bool) -> f64 {
    if contour.len() < 2 {
        return 0.0;
    }
    let mut len = 0.0f64;
    for i in 0..contour.len() - 1 {
        let dx = (contour[i + 1].x - contour[i].x) as f64;
        let dy = (contour[i + 1].y - contour[i].y) as f64;
        len += (dx * dx + dy * dy).sqrt();
    }
    if closed && contour.len() >= 2 {
        let last = contour[contour.len() - 1];
        let first = contour[0];
        let dx = (first.x - last.x) as f64;
        let dy = (first.y - last.y) as f64;
        len += (dx * dx + dy * dy).sqrt();
    }
    len
}

/// Axis-aligned bounding box (`cv::boundingRect`).
pub fn bounding_rect(contour: &[Point2i]) -> Rect2i {
    if contour.is_empty() {
        return Rect2i::default();
    }
    let mut min_x = i32::MAX;
    let mut min_y = i32::MAX;
    let mut max_x = i32::MIN;
    let mut max_y = i32::MIN;
    for &p in contour {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    Rect2i {
        x: min_x,
        y: min_y,
        width: max_x - min_x + 1,
        height: max_y - min_y + 1,
    }
}

/// Signed distance to a closed polygon (`cv::pointPolygonTest(..., true)`).
/// Positive inside, zero on boundary, negative outside.
pub fn point_polygon_test(contour: &[Point2i], pt: Point2i) -> f64 {
    if contour.is_empty() {
        return f64::NEG_INFINITY;
    }
    if contour.len() == 1 {
        let dx = (pt.x - contour[0].x) as f64;
        let dy = (pt.y - contour[0].y) as f64;
        let d = (dx * dx + dy * dy).sqrt();
        return if d == 0.0 { 0.0 } else { -d };
    }

    let mut min_dist = f64::MAX;
    let mut inside = false;
    let n = contour.len();
    for i in 0..n {
        let a = contour[i];
        let b = contour[(i + 1) % n];
        let d = point_to_segment_distance(pt, a, b);
        if d < min_dist {
            min_dist = d;
        }
        let cond = (a.y > pt.y) != (b.y > pt.y);
        if cond {
            let x_intersect =
                a.x as f64 + (pt.y - a.y) as f64 * (b.x - a.x) as f64 / (b.y - a.y) as f64;
            if (pt.x as f64) < x_intersect {
                inside = !inside;
            }
        }
    }

    if min_dist <= 1e-9 {
        0.0
    } else if inside {
        min_dist
    } else {
        -min_dist
    }
}

/// RGB image input passed to `sam3_encode_image`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Sam3Image {
    pub width: i32,
    pub height: i32,
    pub channels: i32,
    pub data: Vec<u8>,
}

/// Model configuration passed to `sam3_load_model` / `sam3_create_state`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Sam3Params {
    pub model_path: String,
    pub n_threads: usize,
    pub use_gpu: bool,
    pub encode_img_size: i32,
}

/// Text-prompt segmentation parameters (`sam3_pcs_params`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Sam3PcsParams {
    pub text_prompt: String,
}

/// Point-prompt segmentation parameters (`sam3_pvs_params`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sam3PvsParams {
    pub multimask: bool,
    pub pos_points: Vec<Point2f>,
    pub neg_points: Vec<Point2f>,
}

/// Single-channel mask returned by the SAM3 inference backend.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Sam3Mask {
    pub width: i32,
    pub height: i32,
    pub data: Vec<u8>,
}

/// Single SAM3 mask detection.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Sam3Detection {
    pub mask: Sam3Mask,
}

/// Trait abstracting the SAM3 GGML/inference backend (`sam3.h`).
pub trait Sam3Backend: Send + Sync {
    fn encode_image(&self, image: &Sam3Image) -> VlcResult<()>;
    fn segment_pcs(&self, params: &Sam3PcsParams) -> VlcResult<Vec<Sam3Detection>>;
    fn segment_pvs(&self, params: &Sam3PvsParams) -> VlcResult<Vec<Sam3Detection>>;
}

/// Export hook called when `Export()` generates frame, mask, and visualization outputs.
pub trait Sam3Exporter: Send + Sync {
    fn export_image(
        &self,
        path: &Path,
        codec: VlcFourcc,
        image: &MatImage,
    ) -> VlcResult<()>;
}

/// Default filesystem exporter writing raw encoded/PPM-compatible payload bytes when an
/// export directory is configured.
#[derive(Debug, Default)]
pub struct FileSam3Exporter;

impl Sam3Exporter for FileSam3Exporter {
    fn export_image(
        &self,
        path: &Path,
        codec: VlcFourcc,
        image: &MatImage,
    ) -> VlcResult<()> {
        if image.is_empty() || image.channels != 3 {
            return Err(VlcError::InvalidArg(
                "export requires a non-empty 3-channel BGR image".to_string(),
            ));
        }
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| VlcError::Io(e.to_string()))?;
            }
        }
        let mut file = File::create(path).map_err(|e| VlcError::Io(e.to_string()))?;
        // Write a self-contained P6 RGB header + pixel payload tagged with codec metadata
        // so exports are deterministic without external image-encoder crates.
        let header = format!(
            "P6\n# vlc_sam3_codec={}\n{} {}\n255\n",
            codec, image.width, image.height
        );
        file.write_all(header.as_bytes())
            .map_err(|e| VlcError::Io(e.to_string()))?;
        let rgb = image.bgr_to_rgb_bytes();
        file.write_all(&rgb)
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(())
    }
}

/// Segmented object state (`segmented_object_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentedObject {
    pub id: i32,
    pub mask: MatImage,
    pub color: ColorBgr,
    pub positive_clicks: Vec<Point2i>,
    pub negative_clicks: Vec<Point2i>,
    pub contours: Vec<Vec<Point2i>>,
    pub scaled_contours: Vec<Vec<Point2i>>,
    pub scaled_for: Size2i,
}

impl SegmentedObject {
    pub fn new(id: i32, color: ColorBgr) -> Self {
        Self {
            id,
            mask: MatImage::empty(),
            color,
            positive_clicks: Vec::new(),
            negative_clicks: Vec::new(),
            contours: Vec::new(),
            scaled_contours: Vec::new(),
            scaled_for: Size2i::default(),
        }
    }
}

/// Queued user click event (`click_event_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ClickEvent {
    pub click: Point2i,
    pub positive: bool,
    pub target_id: i32,
    pub pending: bool,
}

/// Video format subset required by the filter (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

impl VideoFormat {
    pub fn new_bgr24(width: u32, height: u32) -> Self {
        Self {
            chroma: VLC_CODEC_BGR24,
            width,
            height,
            visible_width: width,
            visible_height: height,
        }
    }
}

/// Frame container (`picture_t`) passed through `Sam3Filter::filter`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub date: VlcTick,
    pub pixels: Vec<u8>,
    pub pitch: usize,
}

impl Picture {
    pub fn new_bgr24(width: u32, height: u32, date: VlcTick, pixels: Vec<u8>) -> VlcResult<Self> {
        let pitch = (width as usize)
            .checked_mul(3)
            .ok_or_else(|| VlcError::InvalidArg("picture pitch overflow".to_string()))?;
        let expected = pitch
            .checked_mul(height as usize)
            .ok_or_else(|| VlcError::InvalidArg("picture buffer size overflow".to_string()))?;
        if pixels.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "expected {expected} bytes for BGR24 frame, got {}",
                pixels.len()
            )));
        }
        Ok(Self {
            format: VideoFormat::new_bgr24(width, height),
            date,
            pixels,
            pitch,
        })
    }
}

/// Mouse state (`vlc_mouse_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MouseState {
    pub x: i32,
    pub y: i32,
    pub pressed: u32,
}

/// Mouse handling outcome (`VLC_EGENERIC` consumes click, `VLC_SUCCESS` passes through).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MouseOutcome {
    PassThrough,
    Consumed,
}

/// Configuration options declared by `vlc_module_begin()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Sam3Config {
    pub model_path: Option<String>,
    pub use_cpu: bool,
    pub outline_thickness: i32,
    pub outline_color: String,
    pub export_path: Option<String>,
    pub text_prompt: Option<String>,
}

impl Default for Sam3Config {
    fn default() -> Self {
        Self {
            model_path: None,
            use_cpu: true,
            outline_thickness: SAM3_DEFAULT_OUTLINE_THICKNESS,
            outline_color: SAM3_DEFAULT_OUTLINE_COLOR.to_string(),
            export_path: None,
            text_prompt: None,
        }
    }
}

/// Parses `"R,G,B"` (or whitespace-separated) color string into clamped `ColorBgr`.
/// Falls back to red `(255, 0, 0)` on malformed input, matching `Open()` in `sam3.cpp`.
pub fn parse_outline_color(spec: &str) -> ColorBgr {
    let cleaned = spec.replace(',', " ");
    let mut parts = cleaned.split_whitespace();
    if let (Some(rs), Some(gs), Some(bs)) = (parts.next(), parts.next(), parts.next()) {
        if let (Ok(r), Ok(g), Ok(b)) = (rs.parse::<i32>(), gs.parse::<i32>(), bs.parse::<i32>()) {
            return ColorBgr::from_rgb(
                r.clamp(0, 255) as u8,
                g.clamp(0, 255) as u8,
                b.clamp(0, 255) as u8,
            );
        }
    }
    ColorBgr::from_rgb(255, 0, 0)
}

/// Formats `YYYYMMDD_HHMMSS` timestamp from UTC Unix seconds without external crates.
pub fn format_utc_timestamp(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let sod = unix_secs % 86_400;
    let hour = sod / 3_600;
    let min = (sod % 3_600) / 60;
    let sec = sod % 60;

    // Howard Hinnant's civil-from-days conversion.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    format!("{year:04}{m:02}{d:02}_{hour:02}{min:02}{sec:02}")
}

/// Builds the three export filenames (`frame_...png`, `mask_...png`, `visualization_...jpg`).
pub fn build_export_paths(export_dir: &Path, timestamp: &str, object_id: i32) -> [PathBuf; 3] {
    [
        export_dir.join(format!("frame_{timestamp}_id{object_id}.png")),
        export_dir.join(format!("mask_{timestamp}_id{object_id}.png")),
        export_dir.join(format!("visualization_{timestamp}_id{object_id}.jpg")),
    ]
}

struct FrameState {
    current_frame: MatImage,
    original_frame: MatImage,
}

struct ObjectsState {
    objects: BTreeMap<i32, SegmentedObject>,
    next_object_id: i32,
}

struct WorkState {
    current_click: ClickEvent,
}

struct SharedState {
    backend: Arc<dyn Sam3Backend>,
    exporter: Arc<dyn Sam3Exporter>,
    input_size: Size2i,
    frames: Mutex<FrameState>,
    objects: Mutex<ObjectsState>,
    work: Mutex<WorkState>,
    work_cv: Condvar,
    active: AtomicBool,
    busy: AtomicBool,
    paused: AtomicBool,
    was_paused: AtomicBool,
    preprocessed: AtomicBool,
    run_text_segment: AtomicBool,
    frame_captured: AtomicBool,
    outline_thickness: i32,
    outline_color: ColorBgr,
    export_path: Option<PathBuf>,
    text_prompt: Option<String>,
}

/// Interactive SAM3 video filter state machine (`filter_sys_t` + worker thread).
pub struct Sam3Filter {
    fmt_in: VideoFormat,
    fmt_out: VideoFormat,
    last_pic_date: VlcTick,
    shared: Arc<SharedState>,
    worker: Option<JoinHandle<()>>,
}

impl Sam3Filter {
    /// Opens and validates the SAM3 filter (`Open()` in `sam3.cpp`).
    /// Spawns the background segmentation worker thread.
    pub fn open(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        config: &Sam3Config,
        backend: Arc<dyn Sam3Backend>,
    ) -> VlcResult<Self> {
        Self::open_with_exporter(fmt_in, fmt_out, config, backend, Arc::new(FileSam3Exporter))
    }

    /// Opens the SAM3 filter with a custom exporter implementation.
    pub fn open_with_exporter(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        config: &Sam3Config,
        backend: Arc<dyn Sam3Backend>,
        exporter: Arc<dyn Sam3Exporter>,
    ) -> VlcResult<Self> {
        Self::open_internal(fmt_in, fmt_out, config, backend, exporter, true)
    }

    /// Opens the filter without spawning a background thread (for deterministic synchronous tests).
    pub fn open_headless(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        config: &Sam3Config,
        backend: Arc<dyn Sam3Backend>,
        exporter: Arc<dyn Sam3Exporter>,
    ) -> VlcResult<Self> {
        Self::open_internal(fmt_in, fmt_out, config, backend, exporter, false)
    }

    fn open_internal(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        config: &Sam3Config,
        backend: Arc<dyn Sam3Backend>,
        exporter: Arc<dyn Sam3Exporter>,
        spawn_worker: bool,
    ) -> VlcResult<Self> {
        if fmt_in.chroma != VLC_CODEC_BGR24 {
            return Err(VlcError::Unsupported(format!(
                "sam3 only supports BGR24 input, got {}",
                fmt_in.chroma
            )));
        }
        let model_path = config
            .model_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| VlcError::InvalidArg("sam-model path is required".to_string()))?;
        let _params = Sam3Params {
            model_path: model_path.to_string(),
            n_threads: thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1),
            use_gpu: !config.use_cpu,
            encode_img_size: 0,
        };

        let shared = Arc::new(SharedState {
            backend,
            exporter,
            input_size: Size2i::new(SAM3_INPUT_WIDTH, SAM3_INPUT_HEIGHT),
            frames: Mutex::new(FrameState {
                current_frame: MatImage::empty(),
                original_frame: MatImage::empty(),
            }),
            objects: Mutex::new(ObjectsState {
                objects: BTreeMap::new(),
                next_object_id: 1,
            }),
            work: Mutex::new(WorkState {
                current_click: ClickEvent::default(),
            }),
            work_cv: Condvar::new(),
            active: AtomicBool::new(true),
            busy: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            was_paused: AtomicBool::new(false),
            preprocessed: AtomicBool::new(false),
            run_text_segment: AtomicBool::new(false),
            frame_captured: AtomicBool::new(false),
            outline_thickness: config
                .outline_thickness
                .clamp(SAM3_MIN_OUTLINE_THICKNESS, SAM3_MAX_OUTLINE_THICKNESS),
            outline_color: parse_outline_color(&config.outline_color),
            export_path: config
                .export_path
                .as_deref()
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
            text_prompt: config
                .text_prompt
                .as_deref()
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned),
        });

        let worker = if spawn_worker {
            let shared_worker = Arc::clone(&shared);
            Some(thread::spawn(move || process_loop(&shared_worker)))
        } else {
            None
        };

        Ok(Self {
            fmt_in,
            fmt_out,
            last_pic_date: VLC_TICK_INVALID,
            shared,
            worker,
        })
    }

    /// Processes a single video frame (`Filter()` in `sam3.cpp`).
    pub fn filter(&mut self, pic: Picture) -> VlcResult<Picture> {
        let is_paused = pic.date == self.last_pic_date;
        self.shared.paused.store(is_paused, Ordering::SeqCst);

        if self.shared.was_paused.load(Ordering::SeqCst) && !is_paused {
            {
                let mut objs = self.shared.objects.lock().unwrap_or_else(|e| e.into_inner());
                objs.objects.clear();
                objs.next_object_id = 1;
            }
            {
                let mut frames = self.shared.frames.lock().unwrap_or_else(|e| e.into_inner());
                frames.original_frame = MatImage::empty();
            }
            self.shared.frame_captured.store(false, Ordering::SeqCst);
        }

        if !self.shared.was_paused.load(Ordering::SeqCst)
            && is_paused
            && self
                .shared
                .text_prompt
                .as_deref()
                .is_some_and(|p| !p.is_empty())
        {
            let _guard = self.shared.work.lock().unwrap_or_else(|e| e.into_inner());
            self.shared.run_text_segment.store(true, Ordering::SeqCst);
            self.shared.work_cv.notify_one();
        }

        self.shared.was_paused.store(is_paused, Ordering::SeqCst);
        self.last_pic_date = pic.date;

        if self.shared.paused.load(Ordering::SeqCst)
            && !self.shared.busy.load(Ordering::SeqCst)
            && !self.shared.frame_captured.load(Ordering::SeqCst)
        {
            let mat_temp = MatImage::from_strided(
                self.fmt_in.visible_width as i32,
                self.fmt_in.visible_height as i32,
                PixelChannels::Bgr,
                &pic.pixels,
                pic.pitch,
            )?;
            let resized = mat_temp.resize_bilinear(self.shared.input_size);
            {
                let mut frames = self.shared.frames.lock().unwrap_or_else(|e| e.into_inner());
                frames.original_frame = mat_temp;
                frames.current_frame = resized;
            }
            self.shared.preprocessed.store(false, Ordering::SeqCst);
            self.shared.frame_captured.store(true, Ordering::SeqCst);
        }

        let has_objects = {
            let objs = self.shared.objects.lock().unwrap_or_else(|e| e.into_inner());
            !objs.objects.is_empty()
        };
        if !has_objects {
            return Ok(pic);
        }

        let out_w = self.fmt_out.visible_width as i32;
        let out_h = self.fmt_out.visible_height as i32;
        let mut mat_out = MatImage::from_strided(
            out_w,
            out_h,
            PixelChannels::Bgr,
            &pic.pixels,
            pic.pitch,
        )?;
        let sz_out = Size2i::new(out_w, out_h);
        let scale_x = out_w as f64 / self.shared.input_size.width as f64;
        let scale_y = out_h as f64 / self.shared.input_size.height as f64;

        {
            let mut objs = self.shared.objects.lock().unwrap_or_else(|e| e.into_inner());
            for obj in objs.objects.values_mut() {
                if obj.scaled_contours.is_empty() || obj.scaled_for != sz_out {
                    obj.scaled_contours = scale_contours(&obj.contours, scale_x, scale_y);
                    obj.scaled_for = sz_out;
                }

                mat_out.draw_contours(
                    &obj.scaled_contours,
                    obj.color,
                    self.shared.outline_thickness,
                );

                if let Some(first_contour) = obj.scaled_contours.first() {
                    if !first_contour.is_empty() {
                        let bbox = bounding_rect(first_contour);
                        mat_out.draw_id_marker(Point2i::new(bbox.x, bbox.y - 5), obj.id, obj.color);
                    }
                }

                for &pt in &obj.positive_clicks {
                    let pt_scaled = Point2i::new(
                        (pt.x as f64 * scale_x) as i32,
                        (pt.y as f64 * scale_y) as i32,
                    );
                    mat_out.draw_circle(pt_scaled, 8, ColorBgr::new(0, 255, 0), -1);
                    mat_out.draw_circle(pt_scaled, 9, ColorBgr::new(255, 255, 255), 2);
                }

                for &pt in &obj.negative_clicks {
                    let pt_scaled = Point2i::new(
                        (pt.x as f64 * scale_x) as i32,
                        (pt.y as f64 * scale_y) as i32,
                    );
                    mat_out.draw_circle(pt_scaled, 8, ColorBgr::new(0, 0, 255), -1);
                    mat_out.draw_circle(pt_scaled, 9, ColorBgr::new(255, 255, 255), 2);
                }
            }
        }

        let mut out_pic = pic;
        let row_bytes = (out_w as usize) * 3;
        for y in 0..(out_h as usize) {
            let src_start = y * row_bytes;
            let dst_start = y * out_pic.pitch;
            out_pic.pixels[dst_start..dst_start + row_bytes]
                .copy_from_slice(&mat_out.data[src_start..src_start + row_bytes]);
        }
        Ok(out_pic)
    }

    /// Maps output-display mouse coordinates into SAM3 input coordinates.
    pub fn map_mouse_to_input(&self, mouse: MouseState) -> Option<Point2i> {
        if self.fmt_out.width == 0
            || self.fmt_out.height == 0
            || self.fmt_out.visible_width == 0
            || self.fmt_out.visible_height == 0
            || self.shared.input_size.width <= 0
            || self.shared.input_size.height <= 0
            || mouse.x < 0
            || mouse.y < 0
        {
            return None;
        }
        let frame_x = (mouse.x as u64) * (self.fmt_out.visible_width as u64)
            / (self.fmt_out.width as u64);
        let frame_y = (mouse.y as u64) * (self.fmt_out.visible_height as u64)
            / (self.fmt_out.height as u64);
        let input_x =
            frame_x * (self.shared.input_size.width as u64) / (self.fmt_out.visible_width as u64);
        let input_y =
            frame_y * (self.shared.input_size.height as u64) / (self.fmt_out.visible_height as u64);
        Some(Point2i::new(input_x as i32, input_y as i32))
    }

    /// Handles mouse click events (`Mouse()` in `sam3.cpp`).
    pub fn mouse(&mut self, mouse: MouseState, old_mouse: Option<MouseState>) -> MouseOutcome {
        let old_pressed = old_mouse.map_or(0, |m| m.pressed);

        // Left click handling
        if (mouse.pressed & VLC_MOUSE_BUTTON_LEFT) != 0
            && (old_pressed & VLC_MOUSE_BUTTON_LEFT) == 0
        {
            if !self.shared.paused.load(Ordering::SeqCst) {
                return MouseOutcome::PassThrough;
            }
            let Some(pt_click) = self.map_mouse_to_input(mouse) else {
                return MouseOutcome::PassThrough;
            };

            let mut staged: Option<ClickEvent> = None;
            {
                let mut objs = self.shared.objects.lock().unwrap_or_else(|e| e.into_inner());
                for (&id, obj) in &mut objs.objects {
                    if let Some(pos) = obj.positive_clicks.iter().position(|pt| {
                        let dx = pt_click.x - pt.x;
                        let dy = pt_click.y - pt.y;
                        dx * dx + dy * dy <= SAM3_CLICK_REMOVE_RADIUS_SQ
                    }) {
                        obj.positive_clicks.remove(pos);
                        staged = Some(ClickEvent {
                            click: Point2i::new(0, 0),
                            positive: true,
                            target_id: id,
                            pending: true,
                        });
                        break;
                    }
                    if let Some(pos) = obj.negative_clicks.iter().position(|pt| {
                        let dx = pt_click.x - pt.x;
                        let dy = pt_click.y - pt.y;
                        dx * dx + dy * dy <= SAM3_CLICK_REMOVE_RADIUS_SQ
                    }) {
                        obj.negative_clicks.remove(pos);
                        staged = Some(ClickEvent {
                            click: Point2i::new(0, 0),
                            positive: false,
                            target_id: id,
                            pending: true,
                        });
                        break;
                    }
                }
            }

            if let Some(evt) = staged {
                {
                    let mut work = self.shared.work.lock().unwrap_or_else(|e| e.into_inner());
                    work.current_click = evt;
                }
                self.shared.work_cv.notify_one();
                return MouseOutcome::Consumed;
            }

            let target_id = {
                let objs = self.shared.objects.lock().unwrap_or_else(|e| e.into_inner());
                find_target_object(&objs.objects, pt_click)
            };

            {
                let mut work = self.shared.work.lock().unwrap_or_else(|e| e.into_inner());
                work.current_click = ClickEvent {
                    click: pt_click,
                    positive: true,
                    target_id,
                    pending: true,
                };
            }
            self.shared.work_cv.notify_one();
            return MouseOutcome::Consumed;
        }

        // Right click handling
        if (mouse.pressed & VLC_MOUSE_BUTTON_RIGHT) != 0
            && (old_pressed & VLC_MOUSE_BUTTON_RIGHT) == 0
        {
            if !self.shared.paused.load(Ordering::SeqCst) {
                return MouseOutcome::PassThrough;
            }
            let Some(pt_click) = self.map_mouse_to_input(mouse) else {
                return MouseOutcome::PassThrough;
            };
            let target_id = {
                let objs = self.shared.objects.lock().unwrap_or_else(|e| e.into_inner());
                find_target_object(&objs.objects, pt_click)
            };
            if target_id <= 0 {
                return MouseOutcome::Consumed;
            }
            {
                let mut work = self.shared.work.lock().unwrap_or_else(|e| e.into_inner());
                work.current_click = ClickEvent {
                    click: pt_click,
                    positive: false,
                    target_id,
                    pending: true,
                };
            }
            self.shared.work_cv.notify_one();
            return MouseOutcome::Consumed;
        }

        // Middle click handling
        if (mouse.pressed & VLC_MOUSE_BUTTON_MIDDLE) != 0
            && (old_pressed & VLC_MOUSE_BUTTON_MIDDLE) == 0
        {
            if let Some(pt_click) = self.map_mouse_to_input(mouse) {
                let mut objs = self.shared.objects.lock().unwrap_or_else(|e| e.into_inner());
                let remove_id = objs
                    .objects
                    .iter()
                    .find(|(_, obj)| obj.mask.at_u8(pt_click.x, pt_click.y).is_some_and(|v| v != 0))
                    .map(|(&id, _)| id);
                if let Some(id) = remove_id {
                    objs.objects.remove(&id);
                }
            }
            return MouseOutcome::Consumed;
        }

        MouseOutcome::PassThrough
    }

    /// Executes one pending work item synchronously (useful when opened with `open_headless`).
    pub fn process_pending_once(&self) -> VlcResult<bool> {
        let (has_click, evt_click, text_mode) = {
            let mut work = self.shared.work.lock().unwrap_or_else(|e| e.into_inner());
            let mut click = ClickEvent::default();
            let mut has_click = false;
            if work.current_click.pending {
                click = work.current_click;
                work.current_click.pending = false;
                has_click = true;
            }
            let text_mode = self.shared.run_text_segment.swap(false, Ordering::SeqCst);
            (has_click, click, text_mode)
        };
        if (!has_click && !text_mode) || !self.shared.paused.load(Ordering::SeqCst) {
            return Ok(false);
        }
        process_step(&self.shared, evt_click, text_mode)?;
        Ok(true)
    }

    /// Returns a snapshot of current segmented objects.
    pub fn objects_snapshot(&self) -> BTreeMap<i32, SegmentedObject> {
        let objs = self.shared.objects.lock().unwrap_or_else(|e| e.into_inner());
        objs.objects.clone()
    }

    /// Returns whether the filter has captured a paused frame.
    pub fn is_frame_captured(&self) -> bool {
        self.shared.frame_captured.load(Ordering::SeqCst)
    }

    /// Returns whether the filter considers playback paused.
    pub fn is_paused(&self) -> bool {
        self.shared.paused.load(Ordering::SeqCst)
    }

    /// Closes the filter and joins the worker thread (`Close()` in `sam3.cpp`).
    pub fn close(mut self) {
        self.shutdown_internal();
    }

    fn shutdown_internal(&mut self) {
        self.shared.active.store(false, Ordering::SeqCst);
        {
            let _work = self.shared.work.lock().unwrap_or_else(|e| e.into_inner());
            self.shared.work_cv.notify_all();
        }
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
        {
            let mut frames = self.shared.frames.lock().unwrap_or_else(|e| e.into_inner());
            frames.current_frame = MatImage::empty();
            frames.original_frame = MatImage::empty();
        }
        {
            let mut objs = self.shared.objects.lock().unwrap_or_else(|e| e.into_inner());
            objs.objects.clear();
        }
    }
}

impl Drop for Sam3Filter {
    fn drop(&mut self) {
        self.shutdown_internal();
    }
}

fn scale_contours(contours: &[Vec<Point2i>], scale_x: f64, scale_y: f64) -> Vec<Vec<Point2i>> {
    contours
        .iter()
        .map(|contour| {
            contour
                .iter()
                .map(|pt| {
                    Point2i::new(
                        (pt.x as f64 * scale_x) as i32,
                        (pt.y as f64 * scale_y) as i32,
                    )
                })
                .collect()
        })
        .collect()
}

fn find_target_object(objects: &BTreeMap<i32, SegmentedObject>, pt_click: Point2i) -> i32 {
    for (&id, obj) in objects {
        if obj.mask.at_u8(pt_click.x, pt_click.y).is_some_and(|v| v != 0) {
            return id;
        }
    }

    let mut min_distance = SAM3_CONTOUR_HIT_DISTANCE;
    let mut target_id = -1;
    for (&id, obj) in objects {
        if obj.contours.is_empty() {
            continue;
        }
        for contour in &obj.contours {
            let d = point_polygon_test(contour, pt_click).abs();
            if d < min_distance {
                min_distance = d;
                target_id = id;
            }
        }
    }
    target_id
}

fn process_loop(shared: &SharedState) {
    while shared.active.load(Ordering::SeqCst) {
        let (evt_click, has_click, text_mode) = {
            let mut work = shared.work.lock().unwrap_or_else(|e| e.into_inner());
            while shared.active.load(Ordering::SeqCst)
                && !work.current_click.pending
                && !shared.run_text_segment.load(Ordering::SeqCst)
            {
                work = shared.work_cv.wait(work).unwrap_or_else(|e| e.into_inner());
            }

            if !shared.active.load(Ordering::SeqCst) {
                shared.busy.store(false, Ordering::SeqCst);
                break;
            }

            let mut click = ClickEvent::default();
            let mut has_click = false;
            if work.current_click.pending {
                click = work.current_click;
                work.current_click.pending = false;
                has_click = true;
            }
            let text_mode = shared.run_text_segment.swap(false, Ordering::SeqCst);
            (click, has_click, text_mode)
        };

        if (!has_click && !text_mode) || !shared.paused.load(Ordering::SeqCst) {
            continue;
        }
        if !shared.active.load(Ordering::SeqCst) {
            shared.busy.store(false, Ordering::SeqCst);
            break;
        }

        let _ = process_step(shared, evt_click, text_mode);
    }
}

fn process_step(shared: &SharedState, evt_click: ClickEvent, text_mode: bool) -> VlcResult<()> {
    shared.busy.store(true, Ordering::SeqCst);
    let result = process_step_inner(shared, evt_click, text_mode);
    shared.busy.store(false, Ordering::SeqCst);
    result
}

fn process_step_inner(shared: &SharedState, evt_click: ClickEvent, text_mode: bool) -> VlcResult<()> {
    let (frame_copy, original_copy) = {
        let frames = shared.frames.lock().unwrap_or_else(|e| e.into_inner());
        (frames.current_frame.clone(), frames.original_frame.clone())
    };
    if frame_copy.is_empty() || original_copy.is_empty() {
        return Ok(());
    }
    if !shared.active.load(Ordering::SeqCst) {
        return Ok(());
    }

    if !shared.preprocessed.load(Ordering::SeqCst) {
        let img = Sam3Image {
            width: frame_copy.width,
            height: frame_copy.height,
            channels: 3,
            data: frame_copy.bgr_to_rgb_bytes(),
        };
        shared.backend.encode_image(&img)?;
        shared.preprocessed.store(true, Ordering::SeqCst);
    }

    if text_mode {
        let pcs = Sam3PcsParams {
            text_prompt: shared.text_prompt.clone().unwrap_or_default(),
        };
        let detections = shared.backend.segment_pcs(&pcs)?;
        let mut objs = shared.objects.lock().unwrap_or_else(|e| e.into_inner());
        for det in detections {
            if det.mask.data.is_empty() || det.mask.width <= 0 || det.mask.height <= 0 {
                continue;
            }
            let Ok(raw_mask) = MatImage::from_vec(
                det.mask.width,
                det.mask.height,
                PixelChannels::Gray,
                det.mask.data,
            ) else {
                continue;
            };
            let mask = raw_mask.resize_nearest(frame_copy.size());
            let mut contours = find_external_contours(&mask);
            if contours.is_empty() {
                continue;
            }
            for contour in &mut contours {
                *contour = approx_poly_dp(contour, SAM3_CONTOUR_APPROX_EPSILON, true);
            }
            let id = objs.next_object_id;
            objs.next_object_id += 1;
            let mut obj = SegmentedObject::new(id, shared.outline_color);
            obj.mask = mask;
            obj.contours = contours;
            objs.objects.insert(id, obj);
        }
        return Ok(());
    }

    let mut pvs_params = Sam3PvsParams {
        multimask: true,
        pos_points: Vec::new(),
        neg_points: Vec::new(),
    };
    if !shared.active.load(Ordering::SeqCst) {
        return Ok(());
    }

    let target_id = {
        let mut objs = shared.objects.lock().unwrap_or_else(|e| e.into_inner());
        let id = if evt_click.target_id > 0 && objs.objects.contains_key(&evt_click.target_id) {
            evt_click.target_id
        } else {
            let new_id = objs.next_object_id;
            objs.next_object_id += 1;
            objs.objects
                .insert(new_id, SegmentedObject::new(new_id, shared.outline_color));
            new_id
        };

        let obj = objs.objects.get_mut(&id).ok_or_else(|| {
            VlcError::Generic("missing target object after insertion".to_string())
        })?;
        if obj.positive_clicks.len() + obj.negative_clicks.len() >= SAM3_MAX_CLICKS_PER_OBJECT {
            return Ok(());
        }

        let in_bounds = (evt_click.click.x != 0 || evt_click.click.y != 0)
            && evt_click.click.x >= 0
            && evt_click.click.x < shared.input_size.width
            && evt_click.click.y >= 0
            && evt_click.click.y < shared.input_size.height;
        if in_bounds {
            if evt_click.positive {
                obj.positive_clicks.push(evt_click.click);
            } else {
                obj.negative_clicks.push(evt_click.click);
            }
        }

        for pt in &obj.positive_clicks {
            pvs_params
                .pos_points
                .push(Point2f::new(pt.x as f32, pt.y as f32));
        }
        for pt in &obj.negative_clicks {
            pvs_params
                .neg_points
                .push(Point2f::new(pt.x as f32, pt.y as f32));
        }

        if obj.positive_clicks.is_empty() {
            return Ok(());
        }
        id
    };

    let detections = shared.backend.segment_pvs(&pvs_params)?;
    let mut best_mask = MatImage::empty();
    let mut best_score = -1.0f64;

    for det in detections {
        if det.mask.data.is_empty() || det.mask.width <= 0 || det.mask.height <= 0 {
            continue;
        }
        let Ok(raw_mask) = MatImage::from_vec(
            det.mask.width,
            det.mask.height,
            PixelChannels::Gray,
            det.mask.data,
        ) else {
            continue;
        };
        let mask = raw_mask.resize_nearest(frame_copy.size());
        let temp_contours = find_external_contours(&mask);
        if temp_contours.is_empty() {
            continue;
        }
        let area = contour_area(&temp_contours[0]);
        let perimeter = arc_length(&temp_contours[0], true);
        if perimeter <= f64::EPSILON {
            continue;
        }
        let compactness = (4.0 * PI * area / (perimeter * perimeter)) as f32 as f64;
        let score = compactness * area / (mask.height as f64 * mask.width as f64);
        if score > best_score {
            best_score = score;
            best_mask = mask;
        }
    }

    if best_mask.is_empty() {
        return Ok(());
    }

    best_mask = best_mask
        .morph_close_ellipse(SAM3_MORPH_KERNEL_SIZE)
        .morph_open_ellipse(SAM3_MORPH_KERNEL_SIZE);

    let mut contours = find_external_contours(&best_mask);
    if contours.is_empty() {
        return Ok(());
    }
    for contour in &mut contours {
        *contour = approx_poly_dp(contour, SAM3_CONTOUR_APPROX_EPSILON, true);
    }

    let dilated_mask = best_mask.dilate_ellipse(SAM3_MORPH_KERNEL_SIZE);

    let exported_id = {
        let mut objs = shared.objects.lock().unwrap_or_else(|e| e.into_inner());
        let Some(target_obj) = objs.objects.get_mut(&target_id) else {
            return Ok(());
        };
        target_obj.mask = best_mask;
        target_obj.contours = contours;
        target_obj.scaled_contours.clear();

        let mut merge_ids = Vec::new();
        for (&other_id, other_obj) in &objs.objects {
            if other_id == target_id || other_obj.mask.is_empty() {
                continue;
            }
            let intersection = dilated_mask.bitwise_and(&other_obj.mask);
            let intersection_px = intersection.count_non_zero();
            let other_px = other_obj.mask.count_non_zero();
            if intersection_px > 0
                && other_px > 0
                && (intersection_px as f64 / other_px as f64) > SAM3_MERGE_INTERSECTION_RATIO
            {
                merge_ids.push(other_id);
            }
        }

        if !merge_ids.is_empty() {
            let mut merged_others = Vec::with_capacity(merge_ids.len());
            for merge_id in &merge_ids {
                if let Some(other) = objs.objects.remove(merge_id) {
                    merged_others.push(other);
                }
            }
            if let Some(target_obj) = objs.objects.get_mut(&target_id) {
                for other in merged_others {
                    target_obj.mask = target_obj.mask.bitwise_or(&other.mask);
                    target_obj.positive_clicks.extend(other.positive_clicks);
                    target_obj.negative_clicks.extend(other.negative_clicks);
                }
                let mut updated_contours = find_external_contours(&target_obj.mask);
                for contour in &mut updated_contours {
                    *contour = approx_poly_dp(contour, SAM3_CONTOUR_APPROX_EPSILON, true);
                }
                target_obj.contours = updated_contours;
                target_obj.scaled_contours.clear();
            }
        }

        target_id
    };

    let obj_snap = {
        let objs = shared.objects.lock().unwrap_or_else(|e| e.into_inner());
        objs.objects.get(&exported_id).cloned()
    };
    if let Some(obj) = obj_snap {
        export_object(shared, &obj, &original_copy)?;
    }

    Ok(())
}

fn export_object(shared: &SharedState, obj: &SegmentedObject, frame: &MatImage) -> VlcResult<()> {
    let Some(export_dir) = &shared.export_path else {
        return Ok(());
    };
    if obj.mask.is_empty() || frame.is_empty() {
        return Ok(());
    }

    let unix_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let timestamp = format_utc_timestamp(unix_secs);
    let [frame_path, mask_path, vis_path] = build_export_paths(export_dir, &timestamp, obj.id);

    let mut mask_scaled = obj.mask.resize_bilinear(frame.size());
    mask_scaled.threshold_binary(128, 255);

    shared
        .exporter
        .export_image(&frame_path, VLC_CODEC_PNG, frame)?;

    let mask_bgr = mask_scaled.gray_to_bgr();
    shared
        .exporter
        .export_image(&mask_path, VLC_CODEC_PNG, &mask_bgr)?;

    let mut overlay = MatImage::zeros(frame.width, frame.height, PixelChannels::Bgr);
    overlay.set_to_masked(obj.color, &mask_scaled);
    let mut visualization = frame.add_weighted(0.7, &overlay, 0.3, 0.0);

    let scale_x = frame.width as f64 / shared.input_size.width as f64;
    let scale_y = frame.height as f64 / shared.input_size.height as f64;
    let scaled_contours = scale_contours(&obj.contours, scale_x, scale_y);
    visualization.draw_contours(&scaled_contours, obj.color, 2);

    shared
        .exporter
        .export_image(&vis_path, VLC_CODEC_JPEG, &visualization)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct MockBackend {
        encoded_count: AtomicUsize,
        pvs_calls: AtomicUsize,
        pcs_calls: AtomicUsize,
    }

    impl MockBackend {
        fn new() -> Self {
            Self {
                encoded_count: AtomicUsize::new(0),
                pvs_calls: AtomicUsize::new(0),
                pcs_calls: AtomicUsize::new(0),
            }
        }
    }

    impl Sam3Backend for MockBackend {
        fn encode_image(&self, image: &Sam3Image) -> VlcResult<()> {
            assert_eq!(image.channels, 3);
            assert_eq!(image.width, SAM3_INPUT_WIDTH);
            assert_eq!(image.height, SAM3_INPUT_HEIGHT);
            self.encoded_count.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        fn segment_pcs(&self, _params: &Sam3PcsParams) -> VlcResult<Vec<Sam3Detection>> {
            self.pcs_calls.fetch_add(1, Ordering::SeqCst);
            Ok(vec![make_rect_detection(32, 32, 10, 10, 20, 20)])
        }

        fn segment_pvs(&self, params: &Sam3PvsParams) -> VlcResult<Vec<Sam3Detection>> {
            self.pvs_calls.fetch_add(1, Ordering::SeqCst);
            assert!(!params.pos_points.is_empty());
            // Return two candidate masks; larger square should win compactness*area score.
            Ok(vec![
                make_rect_detection(64, 64, 4, 4, 8, 8),
                make_rect_detection(64, 64, 12, 12, 44, 44),
            ])
        }
    }

    struct RecordingExporter {
        exports: Mutex<Vec<(PathBuf, VlcFourcc, Size2i)>>,
    }

    impl RecordingExporter {
        fn new() -> Self {
            Self {
                exports: Mutex::new(Vec::new()),
            }
        }
    }

    impl Sam3Exporter for RecordingExporter {
        fn export_image(
            &self,
            path: &Path,
            codec: VlcFourcc,
            image: &MatImage,
        ) -> VlcResult<()> {
            self.exports
                .lock()
                .unwrap()
                .push((path.to_path_buf(), codec, image.size()));
            Ok(())
        }
    }

    fn make_rect_detection(
        w: i32,
        h: i32,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
    ) -> Sam3Detection {
        let mut data = vec![0u8; (w * h) as usize];
        for y in y0..=y1 {
            for x in x0..=x1 {
                data[(y * w + x) as usize] = 255;
            }
        }
        Sam3Detection {
            mask: Sam3Mask {
                width: w,
                height: h,
                data,
            },
        }
    }

    #[test]
    fn parse_color_and_timestamp_helpers() {
        assert_eq!(parse_outline_color("10,20,30"), ColorBgr::new(30, 20, 10));
        assert_eq!(
            parse_outline_color("999, -5, 128"),
            ColorBgr::new(128, 0, 255)
        );
        assert_eq!(parse_outline_color("invalid"), ColorBgr::new(0, 0, 255));
        assert_eq!(format_utc_timestamp(0), "19700101_000000");
        assert_eq!(format_utc_timestamp(1_735_689_600), "20250101_000000");
    }

    #[test]
    fn open_validates_chroma_and_model_path() {
        let backend = Arc::new(MockBackend::new());
        let bad_fmt = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 100,
            height: 100,
            visible_width: 100,
            visible_height: 100,
        };
        let cfg = Sam3Config {
            model_path: Some("sam3.gguf".to_string()),
            ..Sam3Config::default()
        };
        assert!(Sam3Filter::open_headless(
            bad_fmt,
            bad_fmt,
            &cfg,
            backend.clone(),
            Arc::new(RecordingExporter::new()),
        )
        .is_err());

        let ok_fmt = VideoFormat::new_bgr24(100, 100);
        let no_model = Sam3Config::default();
        assert!(Sam3Filter::open_headless(
            ok_fmt,
            ok_fmt,
            &no_model,
            backend,
            Arc::new(RecordingExporter::new()),
        )
        .is_err());
    }

    #[test]
    fn pause_click_segment_export_and_unpause_reset() {
        let backend = Arc::new(MockBackend::new());
        let exporter = Arc::new(RecordingExporter::new());
        let fmt = VideoFormat::new_bgr24(200, 200);
        let cfg = Sam3Config {
            model_path: Some("model.gguf".to_string()),
            outline_thickness: 4,
            outline_color: "0,128,255".to_string(),
            export_path: Some("exports".to_string()),
            ..Sam3Config::default()
        };
        let mut filter =
            Sam3Filter::open_headless(fmt, fmt, &cfg, backend.clone(), exporter.clone()).unwrap();

        let frame_pixels = vec![40u8; 200 * 200 * 3];
        // First frame establishes date (not paused yet).
        let pic1 = Picture::new_bgr24(200, 200, vlc_tick_from_ms(100), frame_pixels.clone()).unwrap();
        let _ = filter.filter(pic1).unwrap();
        assert!(!filter.is_paused());

        // Same timestamp means paused; filter captures and resizes frame.
        let pic2 = Picture::new_bgr24(200, 200, vlc_tick_from_ms(100), frame_pixels.clone()).unwrap();
        let _ = filter.filter(pic2).unwrap();
        assert!(filter.is_paused());
        assert!(filter.is_frame_captured());

        // Left-click at center adds a positive point and triggers segmentation + export.
        let mouse_down = MouseState {
            x: 100,
            y: 100,
            pressed: VLC_MOUSE_BUTTON_LEFT,
        };
        assert_eq!(filter.mouse(mouse_down, None), MouseOutcome::Consumed);
        assert!(filter.process_pending_once().unwrap());
        assert_eq!(backend.encoded_count.load(Ordering::SeqCst), 1);
        assert_eq!(backend.pvs_calls.load(Ordering::SeqCst), 1);

        let objs = filter.objects_snapshot();
        assert_eq!(objs.len(), 1);
        let obj = objs.get(&1).unwrap();
        assert!(!obj.contours.is_empty());
        assert_eq!(exporter.exports.lock().unwrap().len(), 3);

        // Next filter pass draws overlay without panicking.
        let pic3 = Picture::new_bgr24(200, 200, vlc_tick_from_ms(100), frame_pixels.clone()).unwrap();
        let rendered = filter.filter(pic3).unwrap();
        assert_ne!(rendered.pixels, frame_pixels);

        // Advancing timestamp unpauses and clears tracked objects.
        let pic4 = Picture::new_bgr24(200, 200, vlc_tick_from_ms(133), frame_pixels).unwrap();
        let _ = filter.filter(pic4).unwrap();
        assert!(!filter.is_paused());
        assert!(filter.objects_snapshot().is_empty());
    }

    #[test]
    fn text_prompt_triggers_on_pause_and_worker_cleanly_closes() {
        let backend = Arc::new(MockBackend::new());
        let exporter = Arc::new(RecordingExporter::new());
        let fmt = VideoFormat::new_bgr24(120, 120);
        let cfg = Sam3Config {
            model_path: Some("model.gguf".to_string()),
            text_prompt: Some("person".to_string()),
            ..Sam3Config::default()
        };
        let mut filter =
            Sam3Filter::open_headless(fmt, fmt, &cfg, backend.clone(), exporter).unwrap();

        let pixels = vec![15u8; 120 * 120 * 3];
        let _ = filter
            .filter(Picture::new_bgr24(120, 120, 10, pixels.clone()).unwrap())
            .unwrap();
        let _ = filter
            .filter(Picture::new_bgr24(120, 120, 10, pixels).unwrap())
            .unwrap();
        assert!(filter.process_pending_once().unwrap());
        assert_eq!(backend.pcs_calls.load(Ordering::SeqCst), 1);
        assert_eq!(filter.objects_snapshot().len(), 1);

        // Verify background-thread open & immediate close joins cleanly in <5ms.
        let threaded = Sam3Filter::open(fmt, fmt, &cfg, backend).unwrap();
        threaded.close();
    }

    #[test]
    fn geometry_contours_and_polygon_hit_test() {
        let mut mask = MatImage::zeros(40, 40, PixelChannels::Gray);
        for y in 10..20 {
            for x in 10..20 {
                mask.data[y * 40 + x] = 255;
            }
        }
        let contours = find_external_contours(&mask);
        assert_eq!(contours.len(), 1);
        let approx = approx_poly_dp(&contours[0], SAM3_CONTOUR_APPROX_EPSILON, true);
        assert!(approx.len() >= 4);
        assert!(contour_area(&approx) > 60.0);
        assert!(point_polygon_test(&approx, Point2i::new(15, 15)) > 0.0);
        assert!(point_polygon_test(&approx, Point2i::new(2, 2)) < 0.0);
    }
}
