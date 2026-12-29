//! Pure-Rust port of `videolan/vlc` `modules/video_filter/opencv_example.cpp`.
//!
//! Example OpenCV internal video filter performing Haar-cascade face
//! detection on the greyscale luminance plane (`'I'`), drawing bounding
//! rectangles onto detected faces, and publishing `video-filter-event`
//! region notifications.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/video_filter/opencv_example.cpp`
//!   (and `modules/video_filter/filter_event_info.h`)
//! - Copyright (C) 2006-2012 VLC authors and VideoLAN
//! - Copyright (C) 2012 Edward Wang
//! - Authors: Dugal Harris, Edward Wang
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::fs;

use crate::prelude::*;

/// OpenCV Haar cascade Canny-pruning flag (`CV_HAAR_DO_CANNY_PRUNING`).
pub const CV_HAAR_DO_CANNY_PRUNING: i32 = 1;

/// VLC variable name used to publish detected region events (`VIDEO_FILTER_EVENT_VARIABLE`).
pub const VIDEO_FILTER_EVENT_VARIABLE: &str = "video-filter-event";

/// VLC variable type flag for address variables (`VLC_VAR_ADDRESS`).
pub const VLC_VAR_ADDRESS: u32 = 0x0070;

/// VLC variable creation flag to inherit parent configuration (`VLC_VAR_DOINHERIT`).
pub const VLC_VAR_DOINHERIT: u32 = 0x8000;

/// Video filter module subcategory (`SUBCAT_VIDEO_VFILTER`).
pub const SUBCAT_VIDEO_VFILTER: i32 = 204;

/// VLC module descriptor metadata matching `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_DESCRIPTION: &str = "OpenCV face detection example filter";
pub const MODULE_SHORTNAME: &str = "OpenCV example";
pub const MODULE_CAPABILITY: &str = "opencv internal filter";
pub const MODULE_SCORE: i32 = 1;
pub const MODULE_SHORTCUT: &str = "opencv_example";

/// Configuration option name and defaults from `add_string("opencv-haarcascade-file", ...)`.
pub const CFG_HAARCASCADE_FILE: &str = "opencv-haarcascade-file";
pub const DEFAULT_HAARCASCADE_FILE: &str = "c:\\haarcascade_frontalface_alt.xml";
pub const CFG_HAARCASCADE_FILE_TEXT: &str = "Haar cascade filename";
pub const CFG_HAARCASCADE_FILE_LONGTEXT: &str =
    "Name of XML file containing Haar cascade description";

/// Greyscale luminance plane chroma (`'G','R','E','Y'`).
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");

/// Default `detectMultiScale` parameters used in upstream `Filter()`.
pub const DEFAULT_SCALE_FACTOR: f64 = 1.15;
pub const DEFAULT_MIN_NEIGHBORS: i32 = 5;
pub const DEFAULT_MIN_SIZE: Size = Size {
    width: 20,
    height: 20,
};
pub const DEFAULT_RECT_THICKNESS: i32 = 3;
pub const DEFAULT_RECT_COLOR: u8 = 0;

/// 2D integer rectangle (`cv::Rect`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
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
}

/// 2D integer dimensions (`cv::Size`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

impl Size {
    pub const fn new(width: i32, height: i32) -> Self {
        Self { width, height }
    }
}

/// Region event payload (`video_filter_region_info_t` from `filter_event_info.h`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VideoFilterRegionInfo {
    pub i_x: i32,
    pub i_y: i32,
    pub i_width: i32,
    pub i_height: i32,
    pub i_id: i32,
    pub i_type: i32,
    pub description: Option<String>,
    pub params: Vec<f32>,
}

/// Video filter event payload (`video_filter_event_info_t` from `filter_event_info.h`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VideoFilterEventInfo {
    pub regions: Vec<VideoFilterRegionInfo>,
}

impl VideoFilterEventInfo {
    pub fn region_size(&self) -> usize {
        self.regions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.regions.is_empty()
    }
}

/// Single-plane 8-bit greyscale image buffer (`IplImage*` / `cv::Mat` wrapper).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrayImage {
    pub width: usize,
    pub height: usize,
    pub stride: usize,
    pub data: Vec<u8>,
}

impl GrayImage {
    /// Creates a zeroed greyscale image with tight row stride (`width`).
    pub fn new(width: usize, height: usize) -> VlcResult<Self> {
        let len = width
            .checked_mul(height)
            .ok_or_else(|| VlcError::InvalidArg("image dimensions overflow".into()))?;
        Ok(Self {
            width,
            height,
            stride: width,
            data: vec![0; len],
        })
    }

    /// Creates a greyscale image from an existing pixel buffer.
    pub fn from_raw(width: usize, height: usize, stride: usize, data: Vec<u8>) -> VlcResult<Self> {
        if stride < width {
            return Err(VlcError::InvalidArg(
                "stride must be greater than or equal to width".into(),
            ));
        }
        let required = if height == 0 {
            0
        } else {
            (height - 1)
                .checked_mul(stride)
                .and_then(|v| v.checked_add(width))
                .ok_or_else(|| VlcError::InvalidArg("image buffer size overflow".into()))?
        };
        if data.len() < required {
            return Err(VlcError::InvalidArg(
                "pixel buffer smaller than required image dimensions".into(),
            ));
        }
        Ok(Self {
            width,
            height,
            stride,
            data,
        })
    }

    #[inline]
    pub fn get_pixel(&self, x: usize, y: usize) -> Option<u8> {
        if x < self.width && y < self.height {
            self.data.get(y * self.stride + x).copied()
        } else {
            None
        }
    }

    #[inline]
    pub fn set_pixel(&mut self, x: usize, y: usize, value: u8) {
        if x < self.width && y < self.height {
            if let Some(px) = self.data.get_mut(y * self.stride + x) {
                *px = value;
            }
        }
    }

    /// Draws an outline rectangle (`cv::rectangle(gray, r, color, thickness)`).
    pub fn draw_rectangle(&mut self, rect: Rect, color: u8, thickness: i32) {
        if self.width == 0 || self.height == 0 || rect.width <= 0 || rect.height <= 0 {
            return;
        }
        let t = thickness.max(1);
        let half_low = (t - 1) / 2;
        let half_high = t / 2;

        let x0 = rect.x;
        let y0 = rect.y;
        let x1 = rect.x.saturating_add(rect.width).saturating_sub(1);
        let y1 = rect.y.saturating_add(rect.height).saturating_sub(1);

        let max_x = (self.width - 1) as i32;
        let max_y = (self.height - 1) as i32;

        let outer_x0 = x0.saturating_sub(half_low).clamp(0, max_x);
        let outer_x1 = x1.saturating_add(half_high).clamp(0, max_x);
        let outer_y0 = y0.saturating_sub(half_low).clamp(0, max_y);
        let outer_y1 = y1.saturating_add(half_high).clamp(0, max_y);

        // Top and bottom horizontal strokes.
        let top_start = y0.saturating_sub(half_low).clamp(0, max_y);
        let top_end = y0.saturating_add(half_high).clamp(0, max_y);
        let bot_start = y1.saturating_sub(half_low).clamp(0, max_y);
        let bot_end = y1.saturating_add(half_high).clamp(0, max_y);

        for y in top_start..=top_end {
            for x in outer_x0..=outer_x1 {
                self.set_pixel(x as usize, y as usize, color);
            }
        }
        for y in bot_start..=bot_end {
            for x in outer_x0..=outer_x1 {
                self.set_pixel(x as usize, y as usize, color);
            }
        }

        // Left and right vertical strokes.
        let left_start = x0.saturating_sub(half_low).clamp(0, max_x);
        let left_end = x0.saturating_add(half_high).clamp(0, max_x);
        let right_start = x1.saturating_sub(half_low).clamp(0, max_x);
        let right_end = x1.saturating_add(half_high).clamp(0, max_x);

        for y in outer_y0..=outer_y1 {
            for x in left_start..=left_end {
                self.set_pixel(x as usize, y as usize, color);
            }
            for x in right_start..=right_end {
                self.set_pixel(x as usize, y as usize, color);
            }
        }
    }
}

/// Picture container passed by `opencv_wrapper` (array of `IplImage*` planes).
/// Plane 0 is the `'I'` greyscale luminance image.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OpenCvPicture {
    pub chroma: VlcFourcc,
    pub planes: Vec<GrayImage>,
}

impl OpenCvPicture {
    pub fn from_gray(gray: GrayImage) -> Self {
        Self {
            chroma: VLC_CODEC_GREY,
            planes: vec![gray],
        }
    }

    pub fn empty_planes() -> Self {
        Self {
            chroma: VLC_CODEC_GREY,
            planes: Vec::new(),
        }
    }
}

/// Weighted Haar feature rectangle in base cascade window coordinates.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct HaarRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub weight: f64,
}

/// Single Haar decision stump (`feature` sum vs `threshold`).
#[derive(Debug, Clone, PartialEq)]
pub struct HaarWeakClassifier {
    pub rects: Vec<HaarRect>,
    pub threshold: f64,
    pub left_val: f64,
    pub right_val: f64,
}

/// One cascade stage containing weak classifiers and stage pass threshold.
#[derive(Debug, Clone, PartialEq)]
pub struct HaarStage {
    pub threshold: f64,
    pub classifiers: Vec<HaarWeakClassifier>,
}

/// Pure-Rust Haar cascade classifier (`cv::CascadeClassifier`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CascadeClassifier {
    pub source_path: Option<String>,
    pub window_size: Size,
    pub stages: Vec<HaarStage>,
}

impl CascadeClassifier {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a classifier directly from parsed stages and base window size.
    pub fn from_stages(window_size: Size, stages: Vec<HaarStage>) -> Self {
        Self {
            source_path: None,
            window_size,
            stages,
        }
    }

    /// Returns `true` when no cascade stages are loaded (`cascade.empty()`).
    pub fn empty(&self) -> bool {
        self.stages.is_empty() || self.window_size.width <= 0 || self.window_size.height <= 0
    }

    /// Loads an OpenCV Haar cascade XML file from disk (`cascade.load(filename)`).
    pub fn load(&mut self, filename: &str) -> bool {
        if filename.is_empty() {
            return false;
        }
        let Ok(xml) = fs::read_to_string(filename) else {
            return false;
        };
        if self.load_xml(&xml) {
            self.source_path = Some(filename.to_string());
            true
        } else {
            false
        }
    }

    /// Parses OpenCV XML Haar cascade data (`<size>w h</size>`, `<stages>...</stages>`).
    pub fn load_xml(&mut self, xml: &str) -> bool {
        let Some(size_str) = extract_xml_tag(xml, "size") else {
            return false;
        };
        let dims: Vec<i32> = size_str
            .split_whitespace()
            .filter_map(|s| s.parse::<i32>().ok())
            .collect();
        if dims.len() != 2 || dims[0] <= 0 || dims[1] <= 0 {
            return false;
        }
        let window_size = Size::new(dims[0], dims[1]);

        let Some(stages_block) = extract_xml_tag(xml, "stages") else {
            return false;
        };

        let mut stages = Vec::new();
        for stage_xml in split_xml_blocks(stages_block, "_") {
            let Some(stage_threshold) = extract_xml_tag(stage_xml, "stage_threshold")
                .and_then(|s| s.trim().parse::<f64>().ok())
            else {
                continue;
            };
            let mut classifiers = Vec::new();
            if let Some(trees_block) = extract_xml_tag(stage_xml, "trees") {
                for tree_xml in split_xml_blocks(trees_block, "_") {
                    if let Some(weak) = parse_weak_classifier(tree_xml) {
                        classifiers.push(weak);
                    }
                }
            }
            if !classifiers.is_empty() {
                stages.push(HaarStage {
                    threshold: stage_threshold,
                    classifiers,
                });
            }
        }

        if stages.is_empty() {
            return false;
        }

        self.window_size = window_size;
        self.stages = stages;
        true
    }

    /// Multi-scale sliding-window Haar detection (`cascade.detectMultiScale`).
    pub fn detect_multi_scale(
        &self,
        image: &GrayImage,
        scale_factor: f64,
        min_neighbors: i32,
        flags: i32,
        min_size: Size,
    ) -> Vec<Rect> {
        if self.empty()
            || !scale_factor.is_finite()
            || scale_factor <= 1.0
            || image.width == 0
            || image.height == 0
        {
            return Vec::new();
        }

        let min_w = min_size.width.max(1) as usize;
        let min_h = min_size.height.max(1) as usize;
        if image.width < min_w || image.height < min_h {
            return Vec::new();
        }

        let integral = IntegralImages::compute(image);
        let use_canny_pruning = (flags & CV_HAAR_DO_CANNY_PRUNING) != 0;

        let base_w = self.window_size.width as f64;
        let base_h = self.window_size.height as f64;
        let mut scale = (min_w as f64 / base_w).max(min_h as f64 / base_h).max(1.0);
        let mut candidates = Vec::new();

        while (base_w * scale).round() as usize <= image.width
            && (base_h * scale).round() as usize <= image.height
        {
            let win_w = (base_w * scale).round() as usize;
            let win_h = (base_h * scale).round() as usize;
            if win_w >= min_w && win_h >= min_h {
                let step = (scale * 2.0).floor().max(1.0) as usize;
                let inv_area = 1.0 / (win_w * win_h) as f64;

                let mut y = 0;
                while y + win_h <= image.height {
                    let mut x = 0;
                    while x + win_w <= image.width {
                        if use_canny_pruning {
                            let edge_avg = integral.edge_sum(x, y, win_w, win_h) as f64 * inv_area;
                            if edge_avg < 2.0 {
                                x += step;
                                continue;
                            }
                        }

                        if self.eval_window(&integral, x, y, win_w, win_h, scale, inv_area) {
                            candidates.push(Rect::new(
                                x as i32,
                                y as i32,
                                win_w as i32,
                                win_h as i32,
                            ));
                        }
                        x += step;
                    }
                    y += step;
                }
            }
            scale *= scale_factor;
        }

        group_rectangles(candidates, min_neighbors.max(0) as usize, 0.2)
    }

    fn eval_window(
        &self,
        integral: &IntegralImages,
        wx: usize,
        wy: usize,
        win_w: usize,
        win_h: usize,
        scale: f64,
        inv_area: f64,
    ) -> bool {
        let sum = integral.rect_sum(wx, wy, win_w, win_h) as f64;
        let sq_sum = integral.rect_sq_sum(wx, wy, win_w, win_h) as f64;
        let mean = sum * inv_area;
        let variance = (sq_sum * inv_area - mean * mean).max(0.0);
        let norm_factor = if variance > 1.0 {
            variance.sqrt()
        } else {
            1.0
        };

        for stage in &self.stages {
            let mut stage_sum = 0.0;
            for weak in &stage.classifiers {
                let mut feature_sum = 0.0;
                for r in &weak.rects {
                    let rx = (wx + ((r.x as f64) * scale).round().max(0.0) as usize).min(wx + win_w);
                    let ry = (wy + ((r.y as f64) * scale).round().max(0.0) as usize).min(wy + win_h);
                    let rw = ((r.width as f64) * scale).round().max(1.0) as usize;
                    let rh = ((r.height as f64) * scale).round().max(1.0) as usize;
                    let clamped_w = rw.min((wx + win_w) - rx);
                    let clamped_h = rh.min((wy + win_h) - ry);
                    let rect_sum = integral.rect_sum(rx, ry, clamped_w, clamped_h) as f64;
                    feature_sum += rect_sum * r.weight * inv_area;
                }
                if feature_sum < weak.threshold * norm_factor {
                    stage_sum += weak.left_val;
                } else {
                    stage_sum += weak.right_val;
                }
            }
            if stage_sum < stage.threshold {
                return false;
            }
        }
        true
    }
}

struct IntegralImages {
    stride: usize,
    sum: Vec<u64>,
    sq_sum: Vec<u64>,
    edge_sum: Vec<u64>,
}

impl IntegralImages {
    fn compute(img: &GrayImage) -> Self {
        let w = img.width;
        let h = img.height;
        let stride = w + 1;
        let len = (w + 1) * (h + 1);
        let mut sum = vec![0u64; len];
        let mut sq_sum = vec![0u64; len];
        let mut edge_sum = vec![0u64; len];

        for y in 0..h {
            let mut row_s = 0u64;
            let mut row_sq = 0u64;
            let mut row_e = 0u64;
            for x in 0..w {
                let p = img.get_pixel(x, y).unwrap_or(0) as i32;
                let left = if x > 0 {
                    img.get_pixel(x - 1, y).unwrap_or(0) as i32
                } else {
                    p
                };
                let up = if y > 0 {
                    img.get_pixel(x, y - 1).unwrap_or(0) as i32
                } else {
                    p
                };
                let grad = ((p - left).abs() + (p - up).abs()) as u64;

                row_s += p as u64;
                row_sq += (p as u64) * (p as u64);
                row_e += grad;

                let idx = (y + 1) * stride + (x + 1);
                let above = y * stride + (x + 1);
                sum[idx] = sum[above] + row_s;
                sq_sum[idx] = sq_sum[above] + row_sq;
                edge_sum[idx] = edge_sum[above] + row_e;
            }
        }

        Self {
            stride,
            sum,
            sq_sum,
            edge_sum,
        }
    }

    #[inline]
    fn lookup(table: &[u64], stride: usize, x: usize, y: usize, w: usize, h: usize) -> u64 {
        let a = y * stride + x;
        let b = y * stride + (x + w);
        let c = (y + h) * stride + x;
        let d = (y + h) * stride + (x + w);
        (table[d] + table[a]).saturating_sub(table[b] + table[c])
    }

    #[inline]
    fn rect_sum(&self, x: usize, y: usize, w: usize, h: usize) -> u64 {
        Self::lookup(&self.sum, self.stride, x, y, w, h)
    }

    #[inline]
    fn rect_sq_sum(&self, x: usize, y: usize, w: usize, h: usize) -> u64 {
        Self::lookup(&self.sq_sum, self.stride, x, y, w, h)
    }

    #[inline]
    fn edge_sum(&self, x: usize, y: usize, w: usize, h: usize) -> u64 {
        Self::lookup(&self.edge_sum, self.stride, x, y, w, h)
    }
}

/// Groups overlapping candidate rectangles (`cv::groupRectangles`).
pub fn group_rectangles(rects: Vec<Rect>, min_neighbors: usize, eps: f64) -> Vec<Rect> {
    if rects.is_empty() {
        return Vec::new();
    }
    if min_neighbors == 0 {
        return rects;
    }

    let n = rects.len();
    let mut parent: Vec<usize> = (0..n).collect();

    fn find(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }

    for i in 0..n {
        for j in (i + 1)..n {
            if rects_similar(rects[i], rects[j], eps) {
                let ri = find(&mut parent, i);
                let rj = find(&mut parent, j);
                if ri != rj {
                    parent[rj] = ri;
                }
            }
        }
    }

    let mut groups: HashMap<usize, Vec<Rect>> = HashMap::new();
    for (idx, r) in rects.into_iter().enumerate() {
        let root = find(&mut parent, idx);
        groups.entry(root).or_default().push(r);
    }

    let mut result = Vec::new();
    for (_root, cluster) in groups {
        if cluster.len() < min_neighbors {
            continue;
        }
        let count = cluster.len() as i64;
        let sum_x: i64 = cluster.iter().map(|r| r.x as i64).sum();
        let sum_y: i64 = cluster.iter().map(|r| r.y as i64).sum();
        let sum_w: i64 = cluster.iter().map(|r| r.width as i64).sum();
        let sum_h: i64 = cluster.iter().map(|r| r.height as i64).sum();
        result.push(Rect::new(
            (sum_x / count) as i32,
            (sum_y / count) as i32,
            (sum_w / count) as i32,
            (sum_h / count) as i32,
        ));
    }

    result.sort_by_key(|r| (r.y, r.x, r.width, r.height));
    result
}

fn rects_similar(a: Rect, b: Rect, eps: f64) -> bool {
    let delta = eps * ((a.width.min(b.width) + a.height.min(b.height)) as f64) * 0.5;
    (a.x - b.x).abs() as f64 <= delta
        && (a.y - b.y).abs() as f64 <= delta
        && (a.x + a.width - (b.x + b.width)).abs() as f64 <= delta
        && (a.y + a.height - (b.y + b.height)).abs() as f64 <= delta
}

fn find_next_xml_block<'a>(xml: &'a str, open: &str, close: &str) -> Option<(&'a str, &'a str)> {
    let start = xml.find(open)?;
    let content_start = start + open.len();
    let mut pos = content_start;
    let mut depth = 1usize;
    while depth > 0 {
        let rest = &xml[pos..];
        let rel_close = rest.find(close)?;
        if let Some(rel_open) = rest.find(open) {
            if rel_open < rel_close {
                depth += 1;
                pos += rel_open + open.len();
                continue;
            }
        }
        depth -= 1;
        if depth == 0 {
            let end = pos + rel_close;
            return Some((&xml[content_start..end], &xml[end + close.len()..]));
        }
        pos += rel_close + close.len();
    }
    None
}

fn extract_xml_tag<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    find_next_xml_block(xml, &open, &close).map(|(inner, _)| inner)
}

fn split_xml_blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut blocks = Vec::new();
    let mut cursor = xml;
    while let Some((inner, rest)) = find_next_xml_block(cursor, &open, &close) {
        blocks.push(inner);
        cursor = rest;
    }
    blocks
}

fn parse_weak_classifier(tree_xml: &str) -> Option<HaarWeakClassifier> {
    let threshold = extract_xml_tag(tree_xml, "threshold")?
        .trim()
        .parse::<f64>()
        .ok()?;
    let left_val = extract_xml_tag(tree_xml, "left_val")?
        .trim()
        .parse::<f64>()
        .ok()?;
    let right_val = extract_xml_tag(tree_xml, "right_val")?
        .trim()
        .parse::<f64>()
        .ok()?;

    let rects_block = extract_xml_tag(tree_xml, "rects")?;
    let mut rects = Vec::new();
    for rect_str in split_xml_blocks(rects_block, "_") {
        let parts: Vec<&str> = rect_str.split_whitespace().collect();
        if parts.len() == 5 {
            if let (Ok(x), Ok(y), Ok(w), Ok(h), Ok(weight)) = (
                parts[0].parse::<i32>(),
                parts[1].parse::<i32>(),
                parts[2].parse::<i32>(),
                parts[3].parse::<i32>(),
                parts[4].parse::<f64>(),
            ) {
                rects.push(HaarRect {
                    x,
                    y,
                    width: w,
                    height: h,
                    weight,
                });
            }
        }
    }
    if rects.is_empty() {
        return None;
    }
    Some(HaarWeakClassifier {
        rects,
        threshold,
        left_val,
        right_val,
    })
}

/// VLC log severity levels used by `msg_Err` / `msg_Dbg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Err,
    Dbg,
}

/// Host variable and logging context (`vlc_object_instance(p_filter)`).
#[derive(Debug, Clone, Default)]
pub struct VlcFilterHost {
    pub vars: HashMap<String, (u32, VlcValue)>,
    pub event_info: Option<VideoFilterEventInfo>,
    pub event_trigger_count: u64,
    pub logs: Vec<(LogLevel, String)>,
}

impl VlcFilterHost {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn msg_err(&mut self, msg: impl Into<String>) {
        self.logs.push((LogLevel::Err, msg.into()));
    }

    pub fn var_create(&mut self, name: &str, flags: u32) -> VlcResult<()> {
        self.vars
            .entry(name.to_string())
            .or_insert((flags, VlcValue::Void));
        Ok(())
    }

    pub fn var_set(&mut self, name: &str, val: VlcValue) -> VlcResult<()> {
        let entry = self.vars.get_mut(name).ok_or(VlcError::NoVar)?;
        entry.1 = val;
        Ok(())
    }

    pub fn var_inherit_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some((_, VlcValue::String(s))) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn var_destroy(&mut self, name: &str) -> VlcResult<()> {
        self.vars.remove(name).ok_or(VlcError::NoVar)?;
        if name == VIDEO_FILTER_EVENT_VARIABLE {
            self.event_info = None;
        }
        Ok(())
    }

    pub fn var_trigger_callback(&mut self, name: &str, event_info: &VideoFilterEventInfo) {
        if name == VIDEO_FILTER_EVENT_VARIABLE {
            self.event_info = Some(event_info.clone());
        }
        self.event_trigger_count += 1;
    }
}

/// Filter internal state (`filter_sys_t`).
#[derive(Debug, Clone, Default)]
pub struct FilterSys {
    pub cascade: CascadeClassifier,
    pub event_info_storage: Vec<VideoFilterRegionInfo>,
    pub event_info: VideoFilterEventInfo,
    pub i_id: i32,
}

/// Pure-Rust representation of the `opencv_example` VLC video filter instance.
#[derive(Debug, Clone)]
pub struct OpenCvExampleFilter {
    pub p_sys: Option<FilterSys>,
    pub host: VlcFilterHost,
    pub category: EsCategory,
}

impl OpenCvExampleFilter {
    /// Opens the filter (`OpenFilter`), initializes `filter_sys_t`, creates
    /// `VIDEO_FILTER_EVENT_VARIABLE`, and attempts to load `opencv-haarcascade-file`.
    pub fn open_filter(mut host: VlcFilterHost) -> VlcResult<Self> {
        let mut sys = FilterSys {
            cascade: CascadeClassifier::new(),
            event_info_storage: Vec::new(),
            event_info: VideoFilterEventInfo::default(),
            i_id: 0,
        };

        if host
            .var_create(
                VIDEO_FILTER_EVENT_VARIABLE,
                VLC_VAR_ADDRESS | VLC_VAR_DOINHERIT,
            )
            .is_err()
        {
            host.msg_err(format!("Could not create {VIDEO_FILTER_EVENT_VARIABLE}"));
        }

        if host
            .var_set(VIDEO_FILTER_EVENT_VARIABLE, VlcValue::Void)
            .is_err()
        {
            host.msg_err(format!("Could not set {VIDEO_FILTER_EVENT_VARIABLE}"));
        }

        let filename = host
            .var_inherit_string(CFG_HAARCASCADE_FILE)
            .unwrap_or(DEFAULT_HAARCASCADE_FILE)
            .to_string();

        if !sys.cascade.load(&filename) {
            host.msg_err(format!("Could not load {filename}"));
        }

        Ok(Self {
            p_sys: Some(sys),
            host,
            category: EsCategory::Video,
        })
    }

    /// Closes the filter (`CloseFilter`), releasing `filter_sys_t` and destroying
    /// `VIDEO_FILTER_EVENT_VARIABLE`.
    pub fn close_filter(&mut self) {
        self.p_sys = None;
        let _ = self.host.var_destroy(VIDEO_FILTER_EVENT_VARIABLE);
    }

    /// Processes a picture (`Filter`), detects faces on plane 0 (`'I'` greyscale),
    /// draws bounding rectangles, and triggers `VIDEO_FILTER_EVENT_VARIABLE`.
    pub fn filter<'a>(&mut self, p_pic: Option<&'a mut OpenCvPicture>) -> Option<&'a mut OpenCvPicture> {
        let Some(pic) = p_pic else {
            self.host.msg_err("no image array");
            return None;
        };

        let Some(gray) = pic.planes.get_mut(0) else {
            self.host.msg_err("no image");
            return None;
        };

        let Some(p_sys) = self.p_sys.as_mut() else {
            return None;
        };

        if p_sys.cascade.empty() {
            self.host
                .msg_err("No cascade - is opencv-haarcascade-file valid?");
        }

        let faces = p_sys.cascade.detect_multi_scale(
            gray,
            DEFAULT_SCALE_FACTOR,
            DEFAULT_MIN_NEIGHBORS,
            CV_HAAR_DO_CANNY_PRUNING,
            DEFAULT_MIN_SIZE,
        );

        if faces.is_empty() {
            return Some(pic);
        }

        p_sys.event_info_storage.clear();
        p_sys.event_info_storage.resize(
            faces.len(),
            VideoFilterRegionInfo {
                i_x: 0,
                i_y: 0,
                i_width: 0,
                i_height: 0,
                i_id: 0,
                i_type: 0,
                description: None,
                params: Vec::new(),
            },
        );

        for (i, r) in faces.iter().enumerate() {
            gray.draw_rectangle(*r, DEFAULT_RECT_COLOR, DEFAULT_RECT_THICKNESS);

            p_sys.event_info_storage[i].i_x = r.x;
            p_sys.event_info_storage[i].i_y = r.y;
            p_sys.event_info_storage[i].i_width = r.width;
            p_sys.event_info_storage[i].i_height = r.height;
        }

        p_sys.event_info.regions = p_sys.event_info_storage.clone();
        self.host
            .var_trigger_callback(VIDEO_FILTER_EVENT_VARIABLE, &p_sys.event_info);

        Some(pic)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_face_cascade() -> CascadeClassifier {
        // Simple 20x20 cascade matching a bright center (6..14, 6..14) against outer border.
        let xml = r#"
        <opencv_storage>
          <haarcascade_test>
            <size>20 20</size>
            <stages>
              <_>
                <trees>
                  <_>
                    <_>
                      <feature>
                        <rects>
                          <_>0 0 20 20 -1.</_>
                          <_>6 6 8 8 6.25</_>
                        </rects>
                      </feature>
                      <threshold>0.5</threshold>
                      <left_val>-1.0</left_val>
                      <right_val>1.0</right_val>
                    </_>
                  </_>
                </trees>
                <stage_threshold>0.5</stage_threshold>
              </_>
            </stages>
          </haarcascade_test>
        </opencv_storage>
        "#;
        let mut cascade = CascadeClassifier::new();
        assert!(cascade.load_xml(xml));
        cascade
    }

    #[test]
    fn open_and_close_filter_manage_event_variable_and_missing_cascade() {
        let mut host = VlcFilterHost::new();
        host.var_create(CFG_HAARCASCADE_FILE, 0).unwrap();
        host.var_set(
            CFG_HAARCASCADE_FILE,
            VlcValue::String("nonexistent_haarcascade.xml".into()),
        )
        .unwrap();

        let mut filter = OpenCvExampleFilter::open_filter(host).unwrap();
        assert!(filter.p_sys.as_ref().unwrap().cascade.empty());
        assert!(filter.host.vars.contains_key(VIDEO_FILTER_EVENT_VARIABLE));
        assert!(
            filter
                .host
                .logs
                .iter()
                .any(|(lvl, msg)| *lvl == LogLevel::Err
                    && msg.contains("Could not load nonexistent_haarcascade.xml"))
        );

        filter.close_filter();
        assert!(filter.p_sys.is_none());
        assert!(!filter.host.vars.contains_key(VIDEO_FILTER_EVENT_VARIABLE));
    }

    #[test]
    fn filter_rejects_missing_picture_or_empty_planes() {
        let mut filter = OpenCvExampleFilter::open_filter(VlcFilterHost::new()).unwrap();

        assert!(filter.filter(None).is_none());
        assert_eq!(
            filter.host.logs.last(),
            Some(&(LogLevel::Err, "no image array".to_string()))
        );

        let mut empty_pic = OpenCvPicture::empty_planes();
        assert!(filter.filter(Some(&mut empty_pic)).is_none());
        assert_eq!(
            filter.host.logs.last(),
            Some(&(LogLevel::Err, "no image".to_string()))
        );
    }

    #[test]
    fn filter_detects_faces_draws_black_rectangles_and_triggers_event() {
        let mut filter = OpenCvExampleFilter::open_filter(VlcFilterHost::new()).unwrap();
        filter.p_sys.as_mut().unwrap().cascade = synthetic_face_cascade();

        let mut gray = GrayImage::new(64, 64).unwrap();
        // Paint a high-contrast 24x24 face-like patch so multi-scale detections cluster.
        for y in 20..44 {
            for x in 20..44 {
                let inner = (26..38).contains(&x) && (26..38).contains(&y);
                gray.set_pixel(x, y, if inner { 240 } else { 30 });
            }
        }
        let mut pic = OpenCvPicture::from_gray(gray);

        let out = filter.filter(Some(&mut pic));
        assert!(out.is_some());
        assert_eq!(filter.host.event_trigger_count, 1);

        let event = filter.host.event_info.as_ref().expect("event published");
        assert!(!event.is_empty());
        let region = &event.regions[0];
        assert!(region.i_width >= DEFAULT_MIN_SIZE.width);
        assert!(region.i_height >= DEFAULT_MIN_SIZE.height);

        // Verify rectangle outline was drawn in black (0) on the greyscale plane.
        let plane = &pic.planes[0];
        assert_eq!(
            plane.get_pixel(region.i_x as usize, region.i_y as usize),
            Some(DEFAULT_RECT_COLOR)
        );
    }

    #[test]
    fn group_rectangles_clusters_similar_detections() {
        let rects = vec![
            Rect::new(10, 10, 30, 30),
            Rect::new(11, 10, 30, 30),
            Rect::new(10, 11, 31, 30),
            Rect::new(12, 11, 29, 31),
            Rect::new(11, 12, 30, 29),
            Rect::new(80, 80, 20, 20), // singleton below min_neighbors=5
        ];
        let grouped = group_rectangles(rects, DEFAULT_MIN_NEIGHBORS as usize, 0.2);
        assert_eq!(grouped.len(), 1);
        assert_eq!(grouped[0], Rect::new(10, 10, 30, 30));
    }
}
