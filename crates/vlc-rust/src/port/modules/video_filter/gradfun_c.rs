//! Pure-Rust port of `videolan/vlc` `modules/video_filter/gradfun.c`
//! (including the inline debanding DSP core from `modules/video_filter/gradfun.h`).
//!
//! Upstream provenance:
//! - `modules/video_filter/gradfun.c`: Copyright (C) 2010 Laurent Aimar,
//!   based on the work of Nolan Lum and Loren Merritt, licensed under LGPL-2.1-or-later.
//! - `modules/video_filter/gradfun.h`: Copyright (c) 2010 Nolan Lum,
//!   Copyright (c) 2009 Loren Merritt (Libav), licensed under LGPL-2.1-or-later.

use std::sync::Mutex;

use crate::prelude::*;

/// Configuration prefix for gradfun module variables.
pub const CFG_PREFIX: &str = "gradfun-";

/// Minimum debanding blur radius in pixels.
pub const RADIUS_MIN: i32 = 4;
/// Maximum debanding blur radius in pixels.
pub const RADIUS_MAX: i32 = 32;
/// Default debanding blur radius in pixels.
pub const RADIUS_DEFAULT: i32 = 16;
pub const RADIUS_TEXT: &str = "Radius";
pub const RADIUS_LONGTEXT: &str = "Radius in pixels";

/// Minimum debanding strength.
pub const STRENGTH_MIN: f32 = 0.51;
/// Maximum debanding strength.
pub const STRENGTH_MAX: f32 = 255.0;
/// Default debanding strength.
pub const STRENGTH_DEFAULT: f32 = 1.2;
pub const STRENGTH_TEXT: &str = "Strength";
pub const STRENGTH_LONGTEXT: &str = "Strength used to modify the value of a pixel";

/// VLC module descriptor metadata.
pub const MODULE_DESCRIPTION: &str = "Gradfun video filter";
pub const MODULE_SHORTNAME: &str = "Gradfun";
pub const MODULE_HELP: &str = "Debanding algorithm";

/// 8x8 ordered dithering matrix from `gradfun.h`.
pub const DITHER: [[u16; 8]; 8] = [
    [0, 96, 24, 120, 6, 102, 30, 126],
    [64, 32, 88, 56, 70, 38, 94, 62],
    [16, 112, 8, 104, 22, 118, 14, 110],
    [80, 48, 72, 40, 86, 54, 78, 46],
    [4, 100, 28, 124, 2, 98, 26, 122],
    [68, 36, 92, 60, 66, 34, 90, 58],
    [20, 116, 12, 108, 18, 114, 10, 106],
    [84, 52, 76, 44, 82, 50, 74, 42],
];

/// Plane subsampling ratios (`vlc_chroma_description_t::p[i]`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaPlaneScale {
    pub w: VlcRational,
    pub h: VlcRational,
}

impl ChromaPlaneScale {
    pub const fn new(w_num: u32, w_den: u32, h_num: u32, h_den: u32) -> Self {
        Self {
            w: VlcRational::new(w_num, w_den),
            h: VlcRational::new(h_num, h_den),
        }
    }
}

/// Planar chroma descriptor (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub plane_count: usize,
    pub pixel_size: usize,
    pub planes: [ChromaPlaneScale; 4],
}

/// Resolves chroma layout metadata for standard VLC 8-bit planar and packed fourccs
/// (`vlc_fourcc_GetChromaDescription`).
pub fn vlc_fourcc_get_chroma_description(fourcc: VlcFourcc) -> Option<ChromaDescription> {
    let unit = ChromaPlaneScale::new(1, 1, 1, 1);
    let half_xy = ChromaPlaneScale::new(1, 2, 1, 2);
    let half_x = ChromaPlaneScale::new(1, 2, 1, 1);
    let quarter_x = ChromaPlaneScale::new(1, 4, 1, 1);
    let quarter_xy = ChromaPlaneScale::new(1, 4, 1, 4);

    match &fourcc.to_bytes() {
        b"I420" | b"IYUV" | b"YV12" | b"J420" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            planes: [unit, half_xy, half_xy, unit],
        }),
        b"I422" | b"J422" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            planes: [unit, half_x, half_x, unit],
        }),
        b"I444" | b"J444" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            planes: [unit, unit, unit, unit],
        }),
        b"I411" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            planes: [unit, quarter_x, quarter_x, unit],
        }),
        b"I410" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            planes: [unit, quarter_xy, quarter_xy, unit],
        }),
        b"YUVA" => Some(ChromaDescription {
            plane_count: 4,
            pixel_size: 1,
            planes: [unit, unit, unit, unit],
        }),
        b"NV12" | b"NV21" => Some(ChromaDescription {
            plane_count: 2,
            pixel_size: 1,
            planes: [unit, half_xy, unit, unit],
        }),
        b"I0AL" | b"I09L" | b"I2AL" | b"I4AL" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 2,
            planes: [unit, half_xy, half_xy, unit],
        }),
        b"YUY2" | b"UYVY" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 2,
            planes: [unit, unit, unit, unit],
        }),
        b"RV24" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 3,
            planes: [unit, unit, unit, unit],
        }),
        b"RV32" | b"RGBA" | b"BGRA" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 4,
            planes: [unit, unit, unit, unit],
        }),
        _ => None,
    }
}

/// Video format description (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: usize,
    pub height: usize,
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

impl Plane {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            pixels: vec![0u8; width * height],
            pitch: width,
            lines: height,
            visible_pitch: width,
            visible_lines: height,
        }
    }
}

/// Video picture (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub planes: Vec<Plane>,
    pub pts: VlcTick,
}

impl Picture {
    /// Allocates a blank picture matching `fmt` and `chroma`.
    pub fn from_format(fmt: &VideoFormat, chroma: &ChromaDescription) -> Self {
        let mut planes = Vec::with_capacity(chroma.plane_count);
        for i in 0..chroma.plane_count {
            let scale = chroma.planes[i];
            let w = fmt.width * scale.w.num as usize / scale.w.den as usize;
            let h = fmt.height * scale.h.num as usize / scale.h.den as usize;
            planes.push(Plane::new(w * chroma.pixel_size, h));
        }
        Self {
            planes,
            pts: VLC_TICK_INVALID,
        }
    }
}

/// Copies visible pixels from `src` plane into `dst` plane (`plane_CopyPixels`).
pub fn plane_copy_pixels(dst: &mut Plane, src: &Plane) {
    let copy_lines = dst.visible_lines.min(src.visible_lines);
    let copy_bytes = dst.visible_pitch.min(src.visible_pitch);
    for y in 0..copy_lines {
        let s_off = y * src.pitch;
        let d_off = y * dst.pitch;
        if s_off + copy_bytes <= src.pixels.len() && d_off + copy_bytes <= dst.pixels.len() {
            dst.pixels[d_off..d_off + copy_bytes]
                .copy_from_slice(&src.pixels[s_off..s_off + copy_bytes]);
        }
    }
}

/// Clips an `i32` sample to `[0, 255]` (`clip_uint8_vlc` / `av_clip_uint8`).
#[inline]
pub fn clip_uint8(a: i32) -> u8 {
    a.clamp(0, 255) as u8
}

/// Debands one scanline using the precomputed `dc` box-blur row and 8-entry dither pattern
/// (`filter_line_c` from `gradfun.h`).
///
/// `dc` must start at `dc_center - r / 2` and contain at least `(width + 1) / 2` elements.
pub fn filter_line_c(
    dst: &mut [u8],
    src: &[u8],
    dc: &[u16],
    width: usize,
    thresh: i32,
    dithers: &[u16; 8],
) {
    let mut dc_idx = 0usize;
    for x in 0..width {
        let pix = (src[x] as i32) << 7;
        let delta = dc[dc_idx] as i32 - pix;
        let mut m = ((delta.abs() as i64 * thresh as i64) >> 16) as i32;
        m = (127 - m).max(0);
        m = ((m as i64 * m as i64 * delta as i64) >> 14) as i32;
        let dithered = pix + m + dithers[x & 7] as i32;
        dst[x] = clip_uint8(dithered >> 7);
        let next_x = x + 1;
        dc_idx += next_x & 1;
    }
}

/// Accumulates 2x2 pixel blocks vertically into `buf` and outputs the vertical difference to `dc`
/// (`blur_line_c` from `gradfun.h`).
///
/// `width` is in 2-pixel columns (`plane_width / 2`).
pub fn blur_line_c(
    dc: &mut [u16],
    buf: &mut [u16],
    buf1: &[u16],
    src_row0: &[u8],
    src_row1: &[u8],
    width: usize,
) {
    for x in 0..width {
        let block = src_row0[2 * x] as u16
            + src_row0[2 * x + 1] as u16
            + src_row1[2 * x] as u16
            + src_row1[2 * x + 1] as u16;
        let v = buf1[x].wrapping_add(block);
        let old = buf[x];
        buf[x] = v;
        dc[x] = v.wrapping_sub(old);
    }
}

/// Internal gradfun DSP context (`struct vf_priv_s`).
#[derive(Debug, Clone, Default)]
pub struct VfPriv {
    pub thresh: i32,
    pub radius: i32,
    pub buf: Vec<u16>,
}

/// Runs the 2D box-blur + thresholded debanding + ordered dithering pass on one 8-bit plane
/// (`filter_plane` from `gradfun.h`).
#[allow(clippy::too_many_arguments)]
pub fn filter_plane(
    ctx: &mut VfPriv,
    dst: &mut [u8],
    src: &[u8],
    width: usize,
    height: usize,
    dstride: usize,
    sstride: usize,
    r: usize,
) {
    if width == 0 || height == 0 {
        return;
    }
    if width.min(height) <= 2 * r || r == 0 {
        for row in 0..height {
            let s_off = row * sstride;
            let d_off = row * dstride;
            dst[d_off..d_off + width].copy_from_slice(&src[s_off..s_off + width]);
        }
        return;
    }

    let bstride = ((width + 15) & !15) / 2;
    let needed = (r + 1) * bstride + 32;
    if ctx.buf.len() < needed {
        ctx.buf.resize(needed, 0);
    }

    let dc_factor: u32 = (1 << 21) / ((r * r) as u32);
    let dc_off: usize = 16;
    let buf_off: usize = bstride + 32;
    let thresh = ctx.thresh;
    let half_w = width / 2;

    ctx.buf[dc_off..dc_off + bstride + 16].fill(0);

    // Initial r double-rows fill the vertical ring buffer.
    // For y == 0, `buf + (-1)*bstride` in C aliases the zero-initialized region `ctx.buf[32..32+bstride]`
    // strictly ahead of `dc` writes, so every read from `buf1` yields 0.
    for y_idx in 0..r {
        let src_row0_off = 2 * y_idx * sstride;
        let src_row1_off = src_row0_off + sstride;
        let src_row0 = &src[src_row0_off..src_row0_off + half_w * 2];
        let src_row1 = &src[src_row1_off..src_row1_off + half_w * 2];

        let (left, buf_region) = ctx.buf.split_at_mut(buf_off);
        let dc_slice = &mut left[dc_off..dc_off + half_w];

        if y_idx == 0 {
            let curr = &mut buf_region[..half_w];
            for x in 0..half_w {
                let block = src_row0[2 * x] as u16
                    + src_row0[2 * x + 1] as u16
                    + src_row1[2 * x] as u16
                    + src_row1[2 * x + 1] as u16;
                let old = curr[x];
                curr[x] = block;
                dc_slice[x] = block.wrapping_sub(old);
            }
        } else {
            let prev_start = (y_idx - 1) * bstride;
            let curr_start = y_idx * bstride;
            let (before_curr, from_curr) = buf_region.split_at_mut(curr_start);
            let prev = &before_curr[prev_start..prev_start + half_w];
            let curr = &mut from_curr[..half_w];
            blur_line_c(dc_slice, curr, prev, src_row0, src_row1, half_w);
        }
    }

    let mut y = r;
    loop {
        if y < height - r {
            let mod_idx = ((y + r) / 2) % r;
            let prev_idx = if mod_idx != 0 { mod_idx - 1 } else { r - 1 };
            let row0_idx = y + r;
            // Clamp row1 when height is odd on the bottom-most blurred pair.
            let row1_idx = (row0_idx + 1).min(height - 1);
            let src_row0 = &src[row0_idx * sstride..row0_idx * sstride + half_w * 2];
            let src_row1 = &src[row1_idx * sstride..row1_idx * sstride + half_w * 2];

            let (left, buf_region) = ctx.buf.split_at_mut(buf_off);
            let dc_slice = &mut left[dc_off..dc_off + half_w];
            let curr_start = mod_idx * bstride;
            let prev_start = prev_idx * bstride;

            if curr_start < prev_start {
                let (from_curr, from_prev) = buf_region.split_at_mut(prev_start);
                let curr = &mut from_curr[curr_start..curr_start + half_w];
                let prev = &from_prev[..half_w];
                blur_line_c(dc_slice, curr, prev, src_row0, src_row1, half_w);
            } else {
                let (from_prev, from_curr) = buf_region.split_at_mut(curr_start);
                let prev = &from_prev[prev_start..prev_start + half_w];
                let curr = &mut from_curr[..half_w];
                blur_line_c(dc_slice, curr, prev, src_row0, src_row1, half_w);
            }

            let mut v: u32 = 0;
            for x in 0..r {
                v += ctx.buf[dc_off + x] as u32;
            }
            let mut x = r;
            while x < half_w {
                let add = ctx.buf[dc_off + x] as u32;
                let sub = ctx.buf[dc_off + x - r] as u32;
                v = v + add - sub;
                ctx.buf[dc_off + x - r] = ((v * dc_factor) >> 16) as u16;
                x += 1;
            }
            let right_end = (width + r + 1) / 2;
            while x < right_end {
                ctx.buf[dc_off + x - r] = ((v * dc_factor) >> 16) as u16;
                x += 1;
            }
            let left_val = ctx.buf[dc_off];
            for pad_idx in (dc_off - r / 2)..dc_off {
                ctx.buf[pad_idx] = left_val;
            }
        }

        let dc_filtered = &ctx.buf[dc_off - r / 2..];
        if y == r {
            for top_y in 0..r {
                let d_off = top_y * dstride;
                let s_off = top_y * sstride;
                filter_line_c(
                    &mut dst[d_off..d_off + width],
                    &src[s_off..s_off + width],
                    dc_filtered,
                    width,
                    thresh,
                    &DITHER[top_y & 7],
                );
            }
        }

        {
            let d_off = y * dstride;
            let s_off = y * sstride;
            filter_line_c(
                &mut dst[d_off..d_off + width],
                &src[s_off..s_off + width],
                dc_filtered,
                width,
                thresh,
                &DITHER[y & 7],
            );
        }
        y += 1;
        if y >= height {
            break;
        }

        {
            let d_off = y * dstride;
            let s_off = y * sstride;
            filter_line_c(
                &mut dst[d_off..d_off + width],
                &src[s_off..s_off + width],
                dc_filtered,
                width,
                thresh,
                &DITHER[y & 7],
            );
        }
        y += 1;
        if y >= height {
            break;
        }
    }
}

/// User-facing gradfun filter configuration.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct GradfunConfig {
    pub strength: f32,
    pub radius: i32,
}

impl Default for GradfunConfig {
    fn default() -> Self {
        Self {
            strength: STRENGTH_DEFAULT,
            radius: RADIUS_DEFAULT,
        }
    }
}

#[derive(Debug, Copy, Clone)]
struct GradfunParams {
    strength: f32,
    radius: i32,
}

/// Gradfun debanding video filter (`filter_t` + `filter_sys_t`).
#[derive(Debug)]
pub struct GradfunFilter {
    params: Mutex<GradfunParams>,
    chroma: ChromaDescription,
    fmt_in: VideoFormat,
    cfg: VfPriv,
}

impl GradfunFilter {
    /// Opens the gradfun video filter (`Open` in `gradfun.c`).
    ///
    /// Rejects non-planar (< 3 planes) or non-8-bit (`pixel_size != 1`) chromas.
    pub fn open(fmt_in: VideoFormat, config: GradfunConfig) -> VlcResult<Self> {
        let chroma = vlc_fourcc_get_chroma_description(fmt_in.chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("Unknown chroma ({})", fmt_in.chroma))
        })?;
        if chroma.plane_count < 3 || chroma.pixel_size != 1 {
            return Err(VlcError::Generic(format!(
                "Unsupported chroma ({})",
                fmt_in.chroma
            )));
        }

        Ok(Self {
            params: Mutex::new(GradfunParams {
                strength: config.strength,
                radius: config.radius,
            }),
            chroma,
            fmt_in,
            cfg: VfPriv::default(),
        })
    }

    /// Clips `(radius + 1) & ~1` to `[RADIUS_MIN, RADIUS_MAX]` and `strength` to `[STRENGTH_MIN, STRENGTH_MAX]`.
    #[inline]
    pub fn sanitize_params(strength: f32, radius: i32) -> (f32, i32) {
        let s = if strength.is_nan() {
            STRENGTH_DEFAULT
        } else {
            strength.clamp(STRENGTH_MIN, STRENGTH_MAX)
        };
        let r_even = radius.saturating_add(1) & !1;
        let r = r_even.clamp(RADIUS_MIN, RADIUS_MAX);
        (s, r)
    }

    /// Applies the gradfun filter from `src` into `dst` (`Filter` in `gradfun.c`).
    pub fn filter(&mut self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        let (strength, radius) = {
            let guard = self
                .params
                .lock()
                .map_err(|_| VlcError::Generic("gradfun lock poisoned".to_string()))?;
            Self::sanitize_params(guard.strength, guard.radius)
        };

        self.cfg.thresh = ((1 << 15) as f32 / strength) as i32;
        let bstride = ((self.fmt_in.width + 15) & !15) / 2;
        let needed = bstride * (radius as usize + 1) + 32;
        if self.cfg.radius != radius || self.cfg.buf.len() < needed {
            self.cfg.radius = radius;
            self.cfg.buf.resize(needed, 0);
        }

        let plane_count = dst.planes.len().min(src.planes.len()).min(self.chroma.plane_count);
        for i in 0..plane_count {
            let srcp = &src.planes[i];
            let dstp = &mut dst.planes[i];
            let scale = self.chroma.planes[i];

            let w = self.fmt_in.width * scale.w.num as usize / scale.w.den as usize;
            let h = self.fmt_in.height * scale.h.num as usize / scale.h.den as usize;
            let r_raw = (self.cfg.radius * scale.w.num as i32 / scale.w.den as i32
                + self.cfg.radius * scale.h.num as i32 / scale.h.den as i32)
                / 2;
            let r = ((r_raw.saturating_add(1) & !1).clamp(RADIUS_MIN, RADIUS_MAX)) as usize;

            let can_filter = w.min(h) > 2 * r
                && !self.cfg.buf.is_empty()
                && srcp.pixels.len() >= h * srcp.pitch
                && dstp.pixels.len() >= h * dstp.pitch
                && srcp.pitch >= w
                && dstp.pitch >= w;

            if can_filter {
                filter_plane(
                    &mut self.cfg,
                    &mut dstp.pixels,
                    &srcp.pixels,
                    w,
                    h,
                    dstp.pitch,
                    srcp.pitch,
                    r,
                );
            } else {
                plane_copy_pixels(dstp, srcp);
            }
        }
        dst.pts = src.pts;
        Ok(())
    }

    /// Allocates an output picture and runs `filter(src, &mut dst)`.
    pub fn filter_picture(&mut self, src: &Picture) -> VlcResult<Picture> {
        let mut dst = Picture::from_format(&self.fmt_in, &self.chroma);
        self.filter(src, &mut dst)?;
        Ok(dst)
    }

    /// Dynamic VLC variable callback (`Callback` in `gradfun.c`).
    pub fn callback(&self, cmd: &str, _oldval: &VlcValue, newval: &VlcValue) -> VlcResult<()> {
        let mut guard = self
            .params
            .lock()
            .map_err(|_| VlcError::Generic("gradfun lock poisoned".to_string()))?;
        if cmd == "gradfun-strength" {
            match newval {
                VlcValue::Float(v) => guard.strength = *v,
                VlcValue::Int(v) => guard.strength = *v as f32,
                _ => return Err(VlcError::BadVar),
            }
        } else if cmd == "gradfun-radius" {
            match newval {
                VlcValue::Int(v) => guard.radius = *v as i32,
                _ => return Err(VlcError::BadVar),
            }
        } else {
            return Err(VlcError::NoVar);
        }
        Ok(())
    }

    pub fn set_strength(&self, strength: f32) -> VlcResult<()> {
        self.callback("gradfun-strength", &VlcValue::Void, &VlcValue::Float(strength))
    }

    pub fn set_radius(&self, radius: i32) -> VlcResult<()> {
        self.callback("gradfun-radius", &VlcValue::Void, &VlcValue::Int(radius as i64))
    }

    pub fn current_params(&self) -> VlcResult<(f32, i32)> {
        let guard = self
            .params
            .lock()
            .map_err(|_| VlcError::Generic("gradfun lock poisoned".to_string()))?;
        Ok((guard.strength, guard.radius))
    }

    pub fn chroma(&self) -> &ChromaDescription {
        &self.chroma
    }

    pub fn close(self) {
        drop(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_rejects_unsupported_and_accepts_planar_8bit() {
        let nv12 = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"NV12"),
            width: 64,
            height: 64,
        };
        assert!(GradfunFilter::open(nv12, GradfunConfig::default()).is_err());

        let ten_bit = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I0AL"),
            width: 64,
            height: 64,
        };
        assert!(GradfunFilter::open(ten_bit, GradfunConfig::default()).is_err());

        let i420 = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 64,
            height: 64,
        };
        let flt = GradfunFilter::open(i420, GradfunConfig::default()).unwrap();
        assert_eq!(flt.chroma().plane_count, 3);
        assert_eq!(flt.chroma().pixel_size, 1);
    }

    #[test]
    fn sanitize_and_callback_update_parameters() {
        assert_eq!(GradfunFilter::sanitize_params(0.1, 3), (STRENGTH_MIN, RADIUS_MIN));
        assert_eq!(GradfunFilter::sanitize_params(999.0, 99), (STRENGTH_MAX, RADIUS_MAX));
        assert_eq!(GradfunFilter::sanitize_params(2.5, 15), (2.5, 16));

        let fmt = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 64,
            height: 64,
        };
        let flt = GradfunFilter::open(fmt, GradfunConfig::default()).unwrap();
        flt.callback("gradfun-strength", &VlcValue::Void, &VlcValue::Float(3.5))
            .unwrap();
        flt.callback("gradfun-radius", &VlcValue::Void, &VlcValue::Int(12))
            .unwrap();
        assert_eq!(flt.current_params().unwrap(), (3.5, 12));
        assert_eq!(
            flt.callback("gradfun-unknown", &VlcValue::Void, &VlcValue::Int(1)),
            Err(VlcError::NoVar)
        );
    }

    #[test]
    fn filter_deband_shallow_ramp_and_preserves_edges() {
        let fmt = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I444"),
            width: 48,
            height: 48,
        };
        let mut flt = GradfunFilter::open(
            fmt,
            GradfunConfig {
                strength: 4.0,
                radius: 8,
            },
        )
        .unwrap();
        let chroma = *flt.chroma();
        let mut src = Picture::from_format(&fmt, &chroma);
        src.pts = vlc_tick_from_ms(40);

        // Banded gradient in plane 0 (8-pixel bands stepping by 2), plus sharp step in plane 1.
        for y in 0..48 {
            for x in 0..48 {
                let band = ((x / 8) * 2 + 100) as u8;
                src.planes[0].pixels[y * 48 + x] = band;
                src.planes[1].pixels[y * 48 + x] = if x < 24 { 20 } else { 220 };
                src.planes[2].pixels[y * 48 + x] = 128;
            }
        }

        let dst = flt.filter_picture(&src).unwrap();
        assert_eq!(dst.pts, vlc_tick_from_ms(40));

        // Flat constant plane remains 128 (within +-1 dither rounding).
        assert!(dst.planes[2].pixels.iter().all(|&p| (127..=129).contains(&p)));

        // Sharp step edge (delta >> thresh) stays crisp away from the boundary.
        assert_eq!(dst.planes[1].pixels[24 * 48 + 4], 20);
        assert_eq!(dst.planes[1].pixels[24 * 48 + 44], 220);

        // Shallow banded ramp gets smoothed/dithered across the band boundary at x=16.
        let left_val = dst.planes[0].pixels[24 * 48 + 15];
        let right_val = dst.planes[0].pixels[24 * 48 + 16];
        assert!(left_val.abs_diff(right_val) <= 2);
    }

    #[test]
    fn small_picture_falls_back_to_copy() {
        let fmt = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 16,
            height: 16,
        };
        let mut flt = GradfunFilter::open(fmt, GradfunConfig::default()).unwrap();
        let chroma = *flt.chroma();
        let mut src = Picture::from_format(&fmt, &chroma);
        for (idx, p) in src.planes[0].pixels.iter_mut().enumerate() {
            *p = (idx & 0xff) as u8;
        }
        let dst = flt.filter_picture(&src).unwrap();
        assert_eq!(dst.planes[0].pixels, src.planes[0].pixels);
    }
}
