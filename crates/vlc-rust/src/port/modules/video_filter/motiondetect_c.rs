//! Pure-Rust port of `videolan/vlc` `modules/video_filter/motiondetect.c`.
//!
//! Second version of a motion detection video filter plugin.
//!
//! # Provenance & License
//! - Upstream file: `modules/video_filter/motiondetect.c` (with helpers from
//!   `modules/video_filter/filter_picture.h`)
//! - Upstream copyright: Copyright (C) 2000-2008 VLC authors and VideoLAN
//! - Upstream author: Antoine Cellerier `<dionoea -at- videolan -dot- org>`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;
use std::cmp::{max, min};

/// Filter variable prefix (`FILTER_PREFIX`).
pub const FILTER_PREFIX: &str = "motiondetect-";

/// Module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Motion detect video filter";

/// Module short name (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "Motion Detect";

/// Module shortcut (`add_shortcut`).
pub const MODULE_SHORTCUT: &str = "motion";

/// Maximum number of tracked component labels (`NUM_COLORS`).
pub const NUM_COLORS: usize = 5000;

/// Smoothed difference threshold above which a pixel is considered moving.
pub const MOTION_THRESHOLD: u32 = 15;

/// Minimum bounding-box area `(y_max - y_min) * (x_max - x_min)` to draw a shape.
pub const MIN_SHAPE_AREA: i32 = 16;

/// Standard VLC plane indices.
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;

/// YUV planar and packed FourCC constants referenced by `motiondetect.c`.
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");

/// Minimal video format descriptor (`video_format_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
}

impl VideoFormat {
    /// Creates a new `VideoFormat` with the given chroma and dimensions.
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
        }
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    /// Allocates a zeroed plane with `lines` rows of `pitch` bytes.
    pub fn new(pitch: usize, lines: usize, visible_pitch: usize) -> Self {
        let total = pitch.saturating_mul(lines);
        Self {
            pixels: vec![0; total],
            pitch,
            lines,
            visible_pitch,
        }
    }
}

/// Video picture buffer (`picture_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
    pub meta: VlcMeta,
}

impl Picture {
    /// Allocates a zeroed picture matching `format` for planar or packed YUV chromas.
    pub fn new(format: VideoFormat) -> VlcResult<Self> {
        let w = format.width as usize;
        let h = format.height as usize;
        let c = format.chroma;

        let planes = if c == VLC_CODEC_I420 || c == VLC_CODEC_YV12 {
            let cw = w.div_ceil(2);
            let ch = h.div_ceil(2);
            vec![
                Plane::new(w, h, w),
                Plane::new(cw, ch, cw),
                Plane::new(cw, ch, cw),
            ]
        } else if c == VLC_CODEC_I422 {
            let cw = w.div_ceil(2);
            vec![
                Plane::new(w, h, w),
                Plane::new(cw, h, cw),
                Plane::new(cw, h, cw),
            ]
        } else if c == VLC_CODEC_I411 {
            let cw = w.div_ceil(4);
            vec![
                Plane::new(w, h, w),
                Plane::new(cw, h, cw),
                Plane::new(cw, h, cw),
            ]
        } else if c == VLC_CODEC_I410 {
            let cw = w.div_ceil(4);
            let ch = h.div_ceil(4);
            vec![
                Plane::new(w, h, w),
                Plane::new(cw, ch, cw),
                Plane::new(cw, ch, cw),
            ]
        } else if c == VLC_CODEC_I444 {
            vec![
                Plane::new(w, h, w),
                Plane::new(w, h, w),
                Plane::new(w, h, w),
            ]
        } else if c == VLC_CODEC_YUVA {
            vec![
                Plane::new(w, h, w),
                Plane::new(w, h, w),
                Plane::new(w, h, w),
                Plane::new(w, h, w),
            ]
        } else if is_packed_yuv_422(c) || c == VLC_CODEC_VYUY {
            let pitch = w.div_ceil(2).saturating_mul(4);
            vec![Plane::new(pitch, h, w.saturating_mul(2))]
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported picture chroma ({})",
                c
            )));
        };

        Ok(Self {
            format,
            planes,
            date: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        })
    }

    /// Copies metadata and timestamp properties from `src` (`picture_CopyProperties`).
    pub fn copy_properties(&mut self, src: &Picture) {
        self.date = src.date;
        self.meta = src.meta.clone();
    }
}

/// Byte offsets of Y, U, and V components within a 4-byte packed YUV 4:2:2 macropixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackedYuvOffsets {
    pub y_offset: usize,
    pub u_offset: usize,
    pub v_offset: usize,
}

/// Axis-aligned bounding rectangle of a detected moving shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MotionRect {
    pub x_min: i32,
    pub x_max: i32,
    pub y_min: i32,
    pub y_max: i32,
}

impl MotionRect {
    /// Bounding-box area computed as `(y_max - y_min) * (x_max - x_min)`.
    pub const fn area(&self) -> i32 {
        (self.y_max - self.y_min).saturating_mul(self.x_max - self.x_min)
    }
}

/// Returns `true` if `chroma` matches `CASE_PLANAR_YUV` in `filter_picture.h`.
pub fn is_planar_yuv(chroma: VlcFourcc) -> bool {
    chroma == VLC_CODEC_I420
        || chroma == VLC_CODEC_YV12
        || chroma == VLC_CODEC_I411
        || chroma == VLC_CODEC_I410
        || chroma == VLC_CODEC_I444
        || chroma == VLC_CODEC_YUVA
        || chroma == VLC_CODEC_I422
}

/// Returns `true` if `chroma` matches `CASE_PACKED_YUV_422` in `filter_picture.h`.
pub fn is_packed_yuv_422(chroma: VlcFourcc) -> bool {
    chroma == VLC_CODEC_UYVY || chroma == VLC_CODEC_YUYV || chroma == VLC_CODEC_YVYU
}

/// Mirrors `GetPackedYuvOffsets` from `filter_picture.h`.
pub fn get_packed_yuv_offsets(chroma: VlcFourcc) -> VlcResult<PackedYuvOffsets> {
    if chroma == VLC_CODEC_UYVY {
        Ok(PackedYuvOffsets {
            y_offset: 1,
            u_offset: 0,
            v_offset: 2,
        })
    } else if chroma == VLC_CODEC_VYUY {
        Ok(PackedYuvOffsets {
            y_offset: 1,
            u_offset: 2,
            v_offset: 0,
        })
    } else if chroma == VLC_CODEC_YUYV {
        Ok(PackedYuvOffsets {
            y_offset: 0,
            u_offset: 1,
            v_offset: 3,
        })
    } else if chroma == VLC_CODEC_YVYU {
        Ok(PackedYuvOffsets {
            y_offset: 0,
            u_offset: 3,
            v_offset: 1,
        })
    } else {
        Err(VlcError::Generic(format!(
            "Unsupported input chroma ({})",
            chroma
        )))
    }
}

/// Motion detection video filter state (`filter_sys_t` + `filter_t` lifecycle).
#[derive(Debug, Clone)]
pub struct MotionDetectFilter {
    fmt_in: VideoFormat,
    is_yuv_planar: bool,
    old_pic: Option<Picture>,
    buf: Vec<u32>,
    buf2: Vec<u32>,
    i_colors: usize,
    colors: Vec<i32>,
    color_x_min: Vec<i32>,
    color_x_max: Vec<i32>,
    color_y_min: Vec<i32>,
    color_y_max: Vec<i32>,
    last_shapes: Vec<MotionRect>,
}

impl MotionDetectFilter {
    /// Initializes the motion detection filter (`Create` in `motiondetect.c`).
    pub fn create(fmt_in: VideoFormat) -> VlcResult<Self> {
        let is_yuv_planar = if is_planar_yuv(fmt_in.chroma) {
            true
        } else if is_packed_yuv_422(fmt_in.chroma) {
            false
        } else {
            return Err(VlcError::Generic(format!(
                "Unsupported input chroma ({})",
                fmt_in.chroma
            )));
        };

        let pixel_count = (fmt_in.width as usize)
            .checked_mul(fmt_in.height as usize)
            .ok_or(VlcError::NoMem)?;

        Ok(Self {
            fmt_in,
            is_yuv_planar,
            old_pic: None,
            buf: vec![0; pixel_count],
            buf2: vec![0; pixel_count],
            i_colors: 0,
            colors: vec![0; NUM_COLORS],
            color_x_min: vec![0; NUM_COLORS],
            color_x_max: vec![0; NUM_COLORS],
            color_y_min: vec![0; NUM_COLORS],
            color_y_max: vec![0; NUM_COLORS],
            last_shapes: Vec::new(),
        })
    }

    /// Releases any buffered previous frame (`Flush` in `motiondetect.c`).
    pub fn flush(&mut self) {
        self.old_pic = None;
        self.i_colors = 0;
        self.last_shapes.clear();
    }

    /// Returns the configured input video format.
    pub const fn format(&self) -> VideoFormat {
        self.fmt_in
    }

    /// Returns `true` if the filter is configured for planar YUV input.
    pub const fn is_yuv_planar(&self) -> bool {
        self.is_yuv_planar
    }

    /// Returns `true` if a previous reference frame is currently held.
    pub const fn has_previous_frame(&self) -> bool {
        self.old_pic.is_some()
    }

    /// Returns the bounding rectangles detected and drawn on the most recent frame.
    pub fn last_shapes(&self) -> &[MotionRect] {
        &self.last_shapes
    }

    /// Returns the number of moving shapes counted on the most recent frame.
    pub fn last_shape_count(&self) -> usize {
        self.last_shapes.len()
    }

    /// Processes a single video frame and overlays white bounding boxes around
    /// regions where motion was detected (`Filter` in `motiondetect.c`).
    pub fn filter(&mut self, in_pic: Picture) -> VlcResult<Picture> {
        let mut out_pic = in_pic.clone();
        out_pic.copy_properties(&in_pic);

        if self.old_pic.is_none() {
            self.old_pic = Some(in_pic);
            self.last_shapes.clear();
            return Ok(out_pic);
        }

        let (pix_offset, pix_size) = if self.is_yuv_planar {
            self.prepare_planar(&in_pic);
            (0usize, 1usize)
        } else {
            match self.prepare_packed(&in_pic) {
                Ok(offset) => (offset, 2usize),
                Err(_) => {
                    self.last_shapes.clear();
                    return Ok(out_pic);
                }
            }
        };

        let width = self.fmt_in.width as usize;
        let height = self.fmt_in.height as usize;

        self.i_colors = find_shapes(
            &self.buf2,
            &mut self.buf,
            width,
            width,
            height,
            &mut self.colors,
            &mut self.color_x_min,
            &mut self.color_x_max,
            &mut self.color_y_min,
            &mut self.color_y_max,
        );

        self.draw(&mut out_pic, pix_offset, pix_size);

        self.old_pic = Some(in_pic);
        Ok(out_pic)
    }

    /// Computes planar YUV frame differences (`PreparePlanar` in `motiondetect.c`).
    fn prepare_planar(&mut self, in_pic: &Picture) {
        let Some(old_pic) = self.old_pic.as_ref() else {
            return;
        };
        if in_pic.planes.len() <= Y_PLANE || old_pic.planes.len() <= Y_PLANE {
            return;
        }

        let width = self.fmt_in.width as usize;
        let height = self.fmt_in.height as usize;

        let old_y = &old_pic.planes[Y_PLANE];
        let in_y = &in_pic.planes[Y_PLANE];

        for y in 0..height {
            let src_row = y.saturating_mul(in_y.pitch);
            let old_row = y.saturating_mul(old_y.pitch);
            let dst_row = y.saturating_mul(width);
            for x in 0..width {
                let in_val = in_y.pixels.get(src_row + x).copied().unwrap_or(0) as i32;
                let old_val = old_y.pixels.get(old_row + x).copied().unwrap_or(0) as i32;
                if let Some(slot) = self.buf2.get_mut(dst_row + x) {
                    *slot = in_val.abs_diff(old_val);
                }
            }
        }

        let (chroma_dx, chroma_dy) =
            if in_pic.format.chroma == VLC_CODEC_I420 || in_pic.format.chroma == VLC_CODEC_YV12 {
                (2usize, 2usize)
            } else if in_pic.format.chroma == VLC_CODEC_I422 {
                (2usize, 1usize)
            } else {
                // Not taking chroma into account for other planar YUV formats.
                return;
            };

        if in_pic.planes.len() <= V_PLANE || old_pic.planes.len() <= V_PLANE {
            return;
        }

        let in_u = &in_pic.planes[U_PLANE];
        let in_v = &in_pic.planes[V_PLANE];
        let old_u = &old_pic.planes[U_PLANE];
        let old_v = &old_pic.planes[V_PLANE];

        for y in 0..(height / chroma_dy) {
            for x in 0..(width / chroma_dx) {
                let iu = in_u
                    .pixels
                    .get(y * in_u.pitch + x)
                    .copied()
                    .unwrap_or(0) as i32;
                let ou = old_u
                    .pixels
                    .get(y * old_u.pitch + x)
                    .copied()
                    .unwrap_or(0) as i32;
                let iv = in_v
                    .pixels
                    .get(y * in_v.pitch + x)
                    .copied()
                    .unwrap_or(0) as i32;
                let ov = old_v
                    .pixels
                    .get(y * old_v.pitch + x)
                    .copied()
                    .unwrap_or(0) as i32;
                let d = iu.abs_diff(ou) + iv.abs_diff(ov);

                // Mirrors upstream `p_buf2[i_chroma_dy*i_width*j + i_chroma_dx*i] = d`.
                for j in 0..chroma_dy {
                    for i in 0..chroma_dx {
                        let idx = chroma_dy * width * j + chroma_dx * i;
                        if let Some(slot) = self.buf2.get_mut(idx) {
                            *slot = d;
                        }
                    }
                }
            }
        }
    }

    /// Computes packed YUV 4:2:2 frame differences (`PreparePacked` in `motiondetect.c`).
    fn prepare_packed(&mut self, in_pic: &Picture) -> VlcResult<usize> {
        let offsets = get_packed_yuv_offsets(self.fmt_in.chroma)?;
        let Some(old_pic) = self.old_pic.as_ref() else {
            return Err(VlcError::Generic("no previous frame".to_string()));
        };
        if in_pic.planes.len() <= Y_PLANE || old_pic.planes.len() <= Y_PLANE {
            return Err(VlcError::Generic("missing picture plane".to_string()));
        }

        let width = self.fmt_in.width as usize;
        let height = self.fmt_in.height as usize;
        let old_plane = &old_pic.planes[Y_PLANE];
        let in_plane = &in_pic.planes[Y_PLANE];

        for y in 0..height {
            let src_row = y.saturating_mul(in_plane.pitch);
            let old_row = y.saturating_mul(old_plane.pitch);
            let dst_row = y.saturating_mul(width);
            let mut x = 0usize;
            while x < width {
                let in_u = in_plane
                    .pixels
                    .get(src_row + 2 * x + offsets.u_offset)
                    .copied()
                    .unwrap_or(0) as i32;
                let old_u = old_plane
                    .pixels
                    .get(old_row + 2 * x + offsets.u_offset)
                    .copied()
                    .unwrap_or(0) as i32;
                let in_v = in_plane
                    .pixels
                    .get(src_row + 2 * x + offsets.v_offset)
                    .copied()
                    .unwrap_or(0) as i32;
                let old_v = old_plane
                    .pixels
                    .get(old_row + 2 * x + offsets.v_offset)
                    .copied()
                    .unwrap_or(0) as i32;
                let d = in_u.abs_diff(old_u) + in_v.abs_diff(old_v);

                for i in 0..2usize {
                    if x + i < width {
                        let in_y = in_plane
                            .pixels
                            .get(src_row + 2 * (x + i) + offsets.y_offset)
                            .copied()
                            .unwrap_or(0) as i32;
                        let old_y = old_plane
                            .pixels
                            .get(old_row + 2 * (x + i) + offsets.y_offset)
                            .copied()
                            .unwrap_or(0) as i32;
                        if let Some(slot) = self.buf2.get_mut(dst_row + x + i) {
                            *slot = in_y.abs_diff(old_y) + d;
                        }
                    }
                }
                x += 2;
            }
        }

        Ok(offsets.y_offset)
    }

    /// Draws detected bounding boxes into `out_pic` (`Draw` in `motiondetect.c`).
    fn draw(&mut self, out_pic: &mut Picture, pix_offset: usize, pix_size: usize) {
        self.last_shapes.clear();
        if out_pic.planes.len() <= Y_PLANE {
            return;
        }
        let plane = &mut out_pic.planes[Y_PLANE];
        self.last_shapes = draw_rectangles(
            &self.colors,
            &self.color_x_min,
            &self.color_x_max,
            &self.color_y_min,
            &self.color_y_max,
            self.i_colors,
            &mut plane.pixels,
            pix_offset,
            plane.pitch,
            pix_size,
        );
    }
}

/// Applies the 5x5 discrete Gaussian convolution (`sigma ~= 1.4`) to `inpix`,
/// writing the smoothed result into `smooth` (`GaussianConvolution` in `motiondetect.c`).
pub fn gaussian_convolution(
    inpix: &[u32],
    smooth: &mut [u32],
    src_pitch: usize,
    num_lines: usize,
    src_visible: usize,
) {
    let total = src_pitch.saturating_mul(num_lines);
    let clear_len = min(smooth.len(), total);
    smooth[..clear_len].fill(0);

    if num_lines < 5
        || src_visible < 5
        || src_visible > src_pitch
        || inpix.len() < total
        || smooth.len() < src_visible.saturating_mul(num_lines)
    {
        return;
    }

    for y in 2..(num_lines - 2) {
        for x in 2..(src_visible - 2) {
            let r_m2 = (y - 2) * src_pitch;
            let r_m1 = (y - 1) * src_pitch;
            let r_0 = y * src_pitch;
            let r_p1 = (y + 1) * src_pitch;
            let r_p2 = (y + 2) * src_pitch;

            let sum = inpix[r_m2 + x - 2]
                + ((inpix[r_m2 + x - 1] + inpix[r_m2 + x] + inpix[r_m2 + x + 1]) << 1)
                + inpix[r_m2 + x + 2]
                + ((inpix[r_m1 + x - 2]
                    + (inpix[r_m1 + x - 1] << 1)
                    + (inpix[r_m1 + x] * 3)
                    + (inpix[r_m1 + x + 1] << 1)
                    + inpix[r_m1 + x + 2]
                    + inpix[r_0 + x - 2]
                    + (inpix[r_0 + x - 1] * 3)
                    + (inpix[r_0 + x] << 2)
                    + (inpix[r_0 + x + 1] * 3)
                    + inpix[r_0 + x + 2]
                    + inpix[r_p1 + x - 2]
                    + (inpix[r_p1 + x - 1] << 1)
                    + (inpix[r_p1 + x] * 3)
                    + (inpix[r_p1 + x + 1] << 1)
                    + inpix[r_p1 + x + 2])
                    << 1)
                + inpix[r_p2 + x - 2]
                + ((inpix[r_p2 + x - 1] + inpix[r_p2 + x] + inpix[r_p2 + x + 1]) << 1)
                + inpix[r_p2 + x + 2];

            smooth[y * src_visible + x] = sum >> 6;
        }
    }
}

/// Smooths the difference buffer, extracts connected motion regions, computes
/// their bounding boxes, and merges overlapping rectangles (`FindShapes` in `motiondetect.c`).
#[allow(clippy::too_many_arguments)]
pub fn find_shapes(
    diff: &[u32],
    smooth: &mut [u32],
    pitch: usize,
    visible: usize,
    lines: usize,
    colors: &mut [i32],
    color_x_min: &mut [i32],
    color_x_max: &mut [i32],
    color_y_min: &mut [i32],
    color_y_max: &mut [i32],
) -> usize {
    let mut last: usize = 1;
    let max_colors = colors
        .len()
        .min(color_x_min.len())
        .min(color_x_max.len())
        .min(color_y_min.len())
        .min(color_y_max.len());

    // Apply smoothing to remove noise.
    gaussian_convolution(diff, smooth, pitch, lines, visible);

    if pitch == 0 || lines == 0 || smooth.len() < pitch.saturating_mul(lines) {
        return last;
    }

    // Clear top and bottom border rows.
    for j in 0..pitch {
        smooth[j] = 0;
        smooth[(lines - 1) * pitch + j] = 0;
    }

    // Label connected shapes and record label equivalences.
    if lines >= 3 && pitch >= 2 {
        for i in 1..(lines - 1) {
            smooth[i * pitch] = 0;
            for j in 1..(pitch - 1) {
                let cur = i * pitch + j;
                if smooth[cur] > MOTION_THRESHOLD {
                    let nw = (i - 1) * pitch + j - 1;
                    let n = (i - 1) * pitch + j;
                    let w = i * pitch + j - 1;
                    let ne = (i - 1) * pitch + j + 1;

                    if smooth[nw] != 0 {
                        smooth[cur] = smooth[nw];
                    } else if smooth[n] != 0 {
                        smooth[cur] = smooth[n];
                    } else if smooth[w] != 0 {
                        smooth[cur] = smooth[w];
                    } else if last < max_colors {
                        smooth[cur] = last as u32;
                        colors[last] = last as i32;
                        last += 1;
                    } else {
                        smooth[cur] = 0;
                        continue;
                    }

                    for neighbor in [w, nw, n, ne] {
                        let na = smooth[neighbor] as usize;
                        let nc = smooth[cur] as usize;
                        if na != 0 && na != nc && na < max_colors && nc < max_colors {
                            if na < nc {
                                colors[nc] = na as i32;
                            } else {
                                colors[na] = nc as i32;
                            }
                        }
                    }
                } else {
                    smooth[cur] = 0;
                }
            }
            smooth[i * pitch + (pitch - 1)] = 0;
        }
    }

    // Initialise empty rectangle list.
    for i in 1..last {
        color_x_min[i] = -1;
        color_x_max[i] = -1;
        color_y_min[i] = -1;
        color_y_max[i] = -1;
    }

    // Compute rectangle coordinates for each equivalence class.
    for idx in 0..(pitch * lines) {
        if smooth[idx] != 0 {
            let mut label = smooth[idx] as usize;
            if label >= max_colors {
                continue;
            }
            while colors[label] >= 0 && (colors[label] as usize) != label {
                let next = colors[label] as usize;
                if next >= max_colors || next == label {
                    break;
                }
                label = next;
            }
            smooth[idx] = label as u32;

            let x = (idx % pitch) as i32;
            let y = (idx / pitch) as i32;
            if color_x_min[label] == -1 {
                color_x_min[label] = x;
                color_x_max[label] = x;
                color_y_min[label] = y;
                color_y_max[label] = y;
            } else {
                if x < color_x_min[label] {
                    color_x_min[label] = x;
                }
                if x > color_x_max[label] {
                    color_x_max[label] = x;
                }
                if y < color_y_min[label] {
                    color_y_min[label] = y;
                }
                if y > color_y_max[label] {
                    color_y_max[label] = y;
                }
            }
        }
    }

    // Merge overlapping rectangles.
    for i in 1..last {
        if colors[i] != i as i32 || color_x_min[i] == -1 {
            continue;
        }
        let mut j = i + 1;
        while j < last {
            // Skip self-comparison when restarting `j` from 1 after a merge.
            if j == i || colors[j] != j as i32 || color_x_min[j] == -1 {
                j += 1;
                continue;
            }
            if max(color_x_min[i], color_x_min[j]) < min(color_x_max[i], color_x_max[j])
                && max(color_y_min[i], color_y_min[j]) < min(color_y_max[i], color_y_max[j])
            {
                color_x_min[i] = min(color_x_min[i], color_x_min[j]);
                color_x_max[i] = max(color_x_max[i], color_x_max[j]);
                color_y_min[i] = min(color_y_min[i], color_y_min[j]);
                color_y_max[i] = max(color_y_max[i], color_y_max[j]);
                color_x_min[j] = -1;
                j = 1;
            } else {
                j += 1;
            }
        }
    }

    last
}

/// Draws white (`0xff`) bounding rectangles onto `pix` for each valid shape whose
/// area is at least `MIN_SHAPE_AREA`, returning the list of drawn rectangles
/// (`Draw` in `motiondetect.c`).
#[allow(clippy::too_many_arguments)]
pub fn draw_rectangles(
    colors: &[i32],
    color_x_min: &[i32],
    color_x_max: &[i32],
    color_y_min: &[i32],
    color_y_max: &[i32],
    i_colors: usize,
    pix: &mut [u8],
    pix_offset: usize,
    pix_pitch: usize,
    pix_size: usize,
) -> Vec<MotionRect> {
    let mut drawn = Vec::new();
    let limit = i_colors
        .min(colors.len())
        .min(color_x_min.len())
        .min(color_x_max.len())
        .min(color_y_min.len())
        .min(color_y_max.len());

    for i in 1..limit {
        if colors[i] != i as i32 {
            continue;
        }
        let x_min = color_x_min[i];
        let x_max = color_x_max[i];
        let y_min = color_y_min[i];
        let y_max = color_y_max[i];

        if x_min == -1 || x_max < x_min || y_min < 0 || y_max < y_min {
            continue;
        }
        if (y_max - y_min) * (x_max - x_min) < MIN_SHAPE_AREA {
            continue;
        }

        let rect = MotionRect {
            x_min,
            x_max,
            y_min,
            y_max,
        };
        drawn.push(rect);

        let x0 = x_min as usize;
        let x1 = x_max as usize;
        let y0 = y_min as usize;
        let y1 = y_max as usize;

        for x in x0..=x1 {
            if let Some(p) = pix.get_mut(pix_offset + y0 * pix_pitch + x * pix_size) {
                *p = 0xff;
            }
            if let Some(p) = pix.get_mut(pix_offset + y1 * pix_pitch + x * pix_size) {
                *p = 0xff;
            }
        }
        for y in y0..=y1 {
            if let Some(p) = pix.get_mut(pix_offset + y * pix_pitch + x0 * pix_size) {
                *p = 0xff;
            }
            if let Some(p) = pix.get_mut(pix_offset + y * pix_pitch + x1 * pix_size) {
                *p = 0xff;
            }
        }
    }

    drawn
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chroma_support_and_packed_offsets() {
        let planar_fmt = VideoFormat::new(VLC_CODEC_I420, 32, 32);
        let planar_filter = MotionDetectFilter::create(planar_fmt).expect("I420 should succeed");
        assert!(planar_filter.is_yuv_planar());
        assert!(!planar_filter.has_previous_frame());

        let packed_fmt = VideoFormat::new(VLC_CODEC_YUYV, 32, 32);
        let packed_filter = MotionDetectFilter::create(packed_fmt).expect("YUY2 should succeed");
        assert!(!packed_filter.is_yuv_planar());

        let unsupported_fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"RGBA"), 32, 32);
        assert!(MotionDetectFilter::create(unsupported_fmt).is_err());

        let uyvy = get_packed_yuv_offsets(VLC_CODEC_UYVY).unwrap();
        assert_eq!((uyvy.y_offset, uyvy.u_offset, uyvy.v_offset), (1, 0, 2));

        let yuyv = get_packed_yuv_offsets(VLC_CODEC_YUYV).unwrap();
        assert_eq!((yuyv.y_offset, yuyv.u_offset, yuyv.v_offset), (0, 1, 3));

        let yvyu = get_packed_yuv_offsets(VLC_CODEC_YVYU).unwrap();
        assert_eq!((yvyu.y_offset, yvyu.u_offset, yvyu.v_offset), (0, 3, 1));
    }

    #[test]
    fn test_gaussian_convolution_impulse() {
        let w = 7;
        let h = 7;
        let mut inpix = vec![0u32; w * h];
        let mut smooth = vec![99u32; w * h];
        inpix[3 * w + 3] = 64;

        gaussian_convolution(&inpix, &mut smooth, w, h, w);

        // Border rows/cols outside [2..5) remain 0.
        assert_eq!(smooth[0], 0);
        assert_eq!(smooth[1 * w + 3], 0);
        assert_eq!(smooth[6 * w + 6], 0);

        // At (3,3), center weight is (4 << 1) = 8 => (64 * 8) >> 6 = 8.
        assert_eq!(smooth[3 * w + 3], 8);
        // Orthogonal neighbors at distance 1 have weight (3 << 1) = 6.
        assert_eq!(smooth[3 * w + 2], 6);
        assert_eq!(smooth[3 * w + 4], 6);
        assert_eq!(smooth[2 * w + 3], 6);
        assert_eq!(smooth[4 * w + 3], 6);
        // Diagonal neighbors at distance (1,1) have weight (2 << 1) = 4.
        assert_eq!(smooth[2 * w + 2], 4);
        assert_eq!(smooth[4 * w + 4], 4);
    }

    #[test]
    fn test_planar_motion_detection_and_flush() {
        let fmt = VideoFormat::new(VLC_CODEC_I420, 32, 32);
        let mut filter = MotionDetectFilter::create(fmt).unwrap();

        let mut frame1 = Picture::new(fmt).unwrap();
        frame1.date = vlc_tick_from_ms(100);
        frame1.planes[Y_PLANE].pixels.fill(16);

        let out1 = filter.filter(frame1).unwrap();
        assert_eq!(out1.date, vlc_tick_from_ms(100));
        assert!(filter.has_previous_frame());
        assert_eq!(filter.last_shape_count(), 0);

        let mut frame2 = Picture::new(fmt).unwrap();
        frame2.date = vlc_tick_from_ms(133);
        frame2.planes[Y_PLANE].pixels.fill(16);
        for y in 10..20 {
            for x in 10..20 {
                frame2.planes[Y_PLANE].pixels[y * 32 + x] = 200;
            }
        }

        let out2 = filter.filter(frame2).unwrap();
        assert_eq!(out2.date, vlc_tick_from_ms(133));
        assert_eq!(filter.last_shape_count(), 1);
        let rect = filter.last_shapes()[0];
        assert!(rect.area() >= MIN_SHAPE_AREA);
        assert!(rect.x_min <= 10 && rect.x_max >= 19);
        assert!(rect.y_min <= 10 && rect.y_max >= 19);

        // Verify white (0xff) border pixels were drawn on the output Y plane.
        assert_eq!(
            out2.planes[Y_PLANE].pixels[rect.y_min as usize * 32 + rect.x_min as usize],
            0xff
        );
        assert_eq!(
            out2.planes[Y_PLANE].pixels[rect.y_max as usize * 32 + rect.x_max as usize],
            0xff
        );

        filter.flush();
        assert!(!filter.has_previous_frame());
        assert_eq!(filter.last_shape_count(), 0);
    }

    #[test]
    fn test_packed_yuyv_motion_and_overlapping_merge() {
        let fmt = VideoFormat::new(VLC_CODEC_YUYV, 32, 32);
        let mut filter = MotionDetectFilter::create(fmt).unwrap();

        let mut base = Picture::new(fmt).unwrap();
        for p in base.planes[Y_PLANE].pixels.chunks_exact_mut(2) {
            p[0] = 20; // Y
            p[1] = 128; // U/V
        }
        filter.filter(base).unwrap();

        // Create two closely spaced moving blocks whose smoothed boxes overlap.
        let mut next = Picture::new(fmt).unwrap();
        for p in next.planes[Y_PLANE].pixels.chunks_exact_mut(2) {
            p[0] = 20;
            p[1] = 128;
        }
        let pitch = next.planes[Y_PLANE].pitch;
        for (y0, y1, x0, x1) in [(6, 14, 6, 14), (12, 20, 12, 20)] {
            for y in y0..y1 {
                for x in x0..x1 {
                    next.planes[Y_PLANE].pixels[y * pitch + x * 2] = 220;
                }
            }
        }

        let out = filter.filter(next).unwrap();
        assert_eq!(filter.last_shape_count(), 1);
        let rect = filter.last_shapes()[0];
        assert!(rect.x_min <= 6 && rect.x_max >= 19);
        assert!(rect.y_min <= 6 && rect.y_max >= 19);

        // Y byte at top-left corner is 0xff while adjacent chroma byte remains 128.
        let corner = rect.y_min as usize * pitch + rect.x_min as usize * 2;
        assert_eq!(out.planes[Y_PLANE].pixels[corner], 0xff);
        assert_eq!(out.planes[Y_PLANE].pixels[corner + 1], 128);
    }
}
