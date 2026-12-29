//! Pure-Rust port of `videolan/vlc` `modules/video_filter/vhs.c` (VHS effect video filter).
//!
//! Upstream provenance:
//! - File: `modules/video_filter/vhs.c`
//! - Copyright (C) 2013 Vianney Boyer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Module metadata matching `vlc_module_begin()` in `modules/video_filter/vhs.c`.
pub const MODULE_DESCRIPTION: &str = "VHS movie effect video filter";
pub const MODULE_SHORTNAME: &str = "VHS movie";

/// Maximum number of video planes supported (`VOUT_MAX_PLANES`).
pub const VOUT_MAX_PLANES: usize = 5;

/// Standard planar YUV plane indices (`Y_PLANE`, `U_PLANE`, `V_PLANE`).
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;

/// Maximum concurrent horizontal blue/red interference lines (`MAX_BLUE_RED_LINES`).
pub const MAX_BLUE_RED_LINES: usize = 100;

/// Average period between blue/red line triggers (`BR_LINES_GENERATOR_PERIOD`).
pub const BR_LINES_GENERATOR_PERIOD: VlcTick = vlc_tick_from_sec(50);

/// Base duration of each blue/red line (`BR_LINES_DURATION`).
pub const BR_LINES_DURATION: VlcTick = vlc_tick_from_ms(20);

/// Pixel-area divisor for blue/red noise dots (`BR_DOTS_RATIO`).
pub const BR_DOTS_RATIO: i32 = 10_000;

/// Average period between one-shot vertical offset jumps (`OFFSET_AVERAGE_PERIOD`).
pub const OFFSET_AVERAGE_PERIOD: VlcTick = vlc_tick_from_sec(10);

/// Average period between vertical sliding episodes (`SLIDING_AVERAGE_PERIOD`).
pub const SLIDING_AVERAGE_PERIOD: VlcTick = vlc_tick_from_sec(20);

/// Average duration of a vertical sliding episode (`SLIDING_AVERAGE_DURATION`).
pub const SLIDING_AVERAGE_DURATION: VlcTick = vlc_tick_from_sec(3);

/// Positive Euclidean modulo matching VLC's `MOD(a, b)`.
#[inline]
pub const fn vhs_mod(a: i64, b: i64) -> i64 {
    if b <= 0 {
        0
    } else {
        ((a % b) + b) % b
    }
}

/// Returns current monotonic-style microsecond tick (`vlc_tick_now`).
pub fn vlc_tick_now() -> VlcTick {
    let dur = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let us = dur.as_micros().min(i64::MAX as u128) as i64;
    us.max(VLC_TICK_0)
}

/// Deterministic 48-bit LCG matching POSIX `mrand48()` (`vlc_mrand48`).
#[derive(Debug, Clone)]
pub struct VlcMrand48 {
    state: u64,
}

impl Default for VlcMrand48 {
    fn default() -> Self {
        Self::new(0x1234_ABCD_330E)
    }
}

impl VlcMrand48 {
    const MULTIPLIER: u64 = 0x5DEE_CE66_D;
    const ADDEND: u64 = 0xB;
    const MASK_48: u64 = (1u64 << 48) - 1;

    pub const fn new(seed48: u64) -> Self {
        Self {
            state: seed48 & Self::MASK_48,
        }
    }

    /// Generates a signed 32-bit pseudo-random integer in `[-2^31, 2^31 - 1]`.
    pub fn next_i32(&mut self) -> i32 {
        self.state = (self.state.wrapping_mul(Self::MULTIPLIER).wrapping_add(Self::ADDEND))
            & Self::MASK_48;
        ((self.state >> 16) as u32) as i32
    }

    /// Generates an unsigned 32-bit value matching `(unsigned)vlc_mrand48()`.
    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        self.next_i32() as u32
    }

    /// Generates an unsigned 64-bit value matching `(uint64_t)vlc_mrand48()` (sign-extended `i32` to `i64`, then cast to `u64`).
    #[inline]
    pub fn next_u64_from_i32(&mut self) -> u64 {
        (self.next_i32() as i64) as u64
    }
}

/// Chroma descriptor (`vlc_chroma_description_t`) subset needed by `vhs.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub plane_count: u8,
    pub pixel_size: u8,
    pub is_yuv: bool,
}

/// Known 4-byte chroma helpers matching VLC FOURCC codes.
pub const FOURCC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const FOURCC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const FOURCC_J420: VlcFourcc = VlcFourcc::from_bytes(*b"J420");
pub const FOURCC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const FOURCC_J422: VlcFourcc = VlcFourcc::from_bytes(*b"J422");
pub const FOURCC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const FOURCC_J444: VlcFourcc = VlcFourcc::from_bytes(*b"J444");
pub const FOURCC_I440: VlcFourcc = VlcFourcc::from_bytes(*b"I440");
pub const FOURCC_J440: VlcFourcc = VlcFourcc::from_bytes(*b"J440");
pub const FOURCC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const FOURCC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const FOURCC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

/// Looks up chroma description for planar 8-bit YUV and common formats (`vlc_fourcc_GetChromaDescription`).
pub fn get_chroma_description(fourcc: VlcFourcc) -> Option<ChromaDescription> {
    let b = fourcc.to_bytes();
    match &b {
        b"I420" | b"YV12" | b"J420" | b"I422" | b"J422" | b"I444" | b"J444" | b"I440"
        | b"J440" | b"I411" | b"I410" | b"IYUV" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            is_yuv: true,
        }),
        b"YUVA" => Some(ChromaDescription {
            plane_count: 4,
            pixel_size: 1,
            is_yuv: true,
        }),
        b"NV12" | b"NV21" | b"NV16" | b"NV61" => Some(ChromaDescription {
            plane_count: 2,
            pixel_size: 1,
            is_yuv: true,
        }),
        b"YUY2" | b"UYVY" | b"YVYU" | b"VYUY" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 2,
            is_yuv: true,
        }),
        b"I40A" | b"I42A" => Some(ChromaDescription {
            plane_count: 4,
            pixel_size: 1,
            is_yuv: true,
        }),
        b"I0AL" | b"I0AB" | b"I2AL" | b"I2AB" | b"I4AL" | b"I4AB" | b"I09L" | b"I09B"
        | b"I0CL" | b"I0CB" | b"I0FL" | b"I0FB" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 2,
            is_yuv: true,
        }),
        b"RV24" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 3,
            is_yuv: false,
        }),
        b"RV32" | b"RGBA" | b"BGRA" | b"ARGB" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 4,
            is_yuv: false,
        }),
        _ => None,
    }
}

/// Video elementary stream format (`video_format_t` + `es_format_t` subset).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub category: EsCategory,
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            chroma: FOURCC_I420,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar: VlcRational::new(1, 1),
        }
    }
}

impl VideoFormat {
    pub fn new_yuv(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            category: EsCategory::Video,
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            sar: VlcRational::new(1, 1),
        }
    }

    /// Mirrors `es_format_IsSimilar` for video filter in/out matching.
    pub fn is_similar(&self, other: &Self) -> bool {
        self.category == other.category
            && self.chroma == other.chroma
            && self.width == other.width
            && self.height == other.height
            && self.visible_width == other.visible_width
            && self.visible_height == other.visible_height
    }
}

/// Single image plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
    pub pixel_pitch: usize,
}

impl Plane {
    pub fn new(lines: usize, pitch: usize, pixel_pitch: usize) -> Self {
        Self {
            pixels: vec![0u8; lines.saturating_mul(pitch)],
            lines,
            pitch,
            visible_lines: lines,
            visible_pitch: pitch,
            pixel_pitch: pixel_pitch.max(1),
        }
    }
}

/// Video picture buffer (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub planes: Vec<Plane>,
    pub date: VlcTick,
    pub force_progressive: bool,
    pub top_field_first: bool,
    pub nb_fields: u32,
}

impl Picture {
    /// Creates an 8-bit I420 (4:2:0) picture filled with neutral grey (`Y=128, U=128, V=128` or `0`).
    pub fn new_i420(width: usize, height: usize) -> Self {
        let uv_w = width.div_ceil(2);
        let uv_h = height.div_ceil(2);
        Self {
            planes: vec![
                Plane::new(height, width, 1),
                Plane::new(uv_h, uv_w, 1),
                Plane::new(uv_h, uv_w, 1),
            ],
            date: VLC_TICK_INVALID,
            force_progressive: false,
            top_field_first: false,
            nb_fields: 2,
        }
    }

    /// Mirrors `picture_CopyPixels`.
    pub fn copy_pixels_from(&mut self, src: &Picture) {
        let count = self.planes.len().min(src.planes.len());
        for i in 0..count {
            let dst_p = &mut self.planes[i];
            let src_p = &src.planes[i];
            let copy_len = dst_p.pixels.len().min(src_p.pixels.len());
            dst_p.pixels[..copy_len].copy_from_slice(&src_p.pixels[..copy_len]);
        }
    }

    /// Mirrors `CopyInfoAndRelease` metadata transfer (`picture_CopyProperties`).
    pub fn copy_info_from(&mut self, src: &Picture) {
        self.date = src.date;
        self.force_progressive = src.force_progressive;
        self.top_field_first = src.top_field_first;
        self.nb_fields = src.nb_fields;
    }
}

/// Active horizontal blue or red interference line (`blue_red_line_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct BlueRedLine {
    pub offset: u32,
    pub intensity: u16,
    pub blue_red: bool,
    pub stop_trigger: VlcTick,
}

/// Internal state of the VHS video filter (`filter_sys_t`).
#[derive(Debug, Clone)]
pub struct VhsFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,

    /* general data */
    pub b_init: bool,
    pub i_planes: usize,
    pub i_height: [i32; VOUT_MAX_PLANES],
    pub i_width: [i32; VOUT_MAX_PLANES],
    pub i_visible_pitch: [i32; VOUT_MAX_PLANES],
    pub i_start_time: VlcTick,
    pub i_last_time: VlcTick,
    pub i_cur_time: VlcTick,

    /* sliding & offset effect */
    pub i_phase_speed: i32,
    pub i_phase_ofs: i32,
    pub i_offset_ofs: i32,
    pub i_sliding_ofs: i32,
    pub i_sliding_speed: i32,
    pub i_offset_trigger: VlcTick,
    pub i_sliding_trigger: VlcTick,
    pub i_sliding_stop_trig: VlcTick,
    pub i_sliding_type_duplicate: bool,

    /* blue red lines effect */
    pub i_br_line_trigger: VlcTick,
    pub p_br_lines: [Option<BlueRedLine>; MAX_BLUE_RED_LINES],

    rng: VlcMrand48,
}

impl VhsFilter {
    /// Opens and validates the VHS video filter (`Open`).
    pub fn open(fmt_in: VideoFormat, fmt_out: VideoFormat) -> VlcResult<Self> {
        Self::open_with_time_and_seed(fmt_in, fmt_out, vlc_tick_now(), 0x1234_ABCD_330E)
    }

    /// Opens the filter with an explicit initial tick and PRNG seed (deterministic mode).
    pub fn open_with_time_and_seed(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        start_time: VlcTick,
        seed: u64,
    ) -> VlcResult<Self> {
        if !fmt_in.is_similar(&fmt_out) {
            return Err(VlcError::Generic(
                "Input and output format does not match".to_string(),
            ));
        }

        let fourcc = fmt_in.chroma;
        let chroma = get_chroma_description(fourcc).ok_or_else(|| {
            VlcError::Unsupported(format!("Unsupported chroma ({fourcc})"))
        })?;

        if chroma.pixel_size == 0
            || chroma.plane_count < 3
            || chroma.pixel_size > 1
            || !chroma.is_yuv
        {
            return Err(VlcError::Unsupported(format!(
                "Unsupported chroma ({fourcc})"
            )));
        }

        Ok(Self {
            fmt_in,
            fmt_out,
            b_init: false,
            i_planes: 0,
            i_height: [0; VOUT_MAX_PLANES],
            i_width: [0; VOUT_MAX_PLANES],
            i_visible_pitch: [0; VOUT_MAX_PLANES],
            i_start_time: start_time,
            i_last_time: start_time,
            i_cur_time: start_time,
            i_phase_speed: 0,
            i_phase_ofs: 0,
            i_offset_ofs: 0,
            i_sliding_ofs: 0,
            i_sliding_speed: 0,
            i_offset_trigger: 0,
            i_sliding_trigger: 0,
            i_sliding_stop_trig: 0,
            i_sliding_type_duplicate: false,
            i_br_line_trigger: 0,
            p_br_lines: [None; MAX_BLUE_RED_LINES],
            rng: VlcMrand48::new(seed),
        })
    }

    /// Closes the filter and releases allocated plane/line tracking state (`Close`).
    pub fn close(&mut self) {
        self.free_allocated_data();
        self.b_init = false;
    }

    /// Filters a picture using the current system clock (`Filter`).
    pub fn filter(&mut self, pic_in: &Picture) -> VlcResult<Picture> {
        self.filter_at(pic_in, vlc_tick_now())
    }

    /// Filters a picture at an explicit timestamp `cur_time` (`Filter` with deterministic time).
    pub fn filter_at(&mut self, pic_in: &Picture, cur_time: VlcTick) -> VlcResult<Picture> {
        let mut pic_out = Self::new_output_picture(pic_in);

        /* manage time */
        self.i_last_time = self.i_cur_time;
        self.i_cur_time = cur_time;

        /* allocate data */
        if !self.b_init {
            self.allocate_data(pic_in)?;
            self.b_init = true;
        }

        /* preset output pic: raw copy src to dst */
        pic_out.copy_pixels_from(pic_in);

        /* apply effects on picture */
        if self.blue_red_line_effect(&mut pic_out).is_err() {
            pic_out.copy_info_from(pic_in);
            return Ok(pic_out);
        }

        if self.sliding_effect(&mut pic_out).is_err() {
            pic_out.copy_info_from(pic_in);
            return Ok(pic_out);
        }

        self.blue_red_dots_effect(&mut pic_out);

        pic_out.copy_info_from(pic_in);
        Ok(pic_out)
    }

    fn new_output_picture(pic_in: &Picture) -> Picture {
        let planes = pic_in
            .planes
            .iter()
            .map(|p| Plane {
                pixels: vec![0u8; p.pixels.len()],
                lines: p.lines,
                pitch: p.pitch,
                visible_lines: p.visible_lines,
                visible_pitch: p.visible_pitch,
                pixel_pitch: p.pixel_pitch,
            })
            .collect();
        Picture {
            planes,
            date: pic_in.date,
            force_progressive: pic_in.force_progressive,
            top_field_first: pic_in.top_field_first,
            nb_fields: pic_in.nb_fields,
        }
    }

    /// Initializes per-plane dimension caches (`vhs_allocate_data`).
    fn allocate_data(&mut self, pic_in: &Picture) -> VlcResult<()> {
        self.free_allocated_data();

        if pic_in.planes.len() < 3 || pic_in.planes.len() > VOUT_MAX_PLANES {
            return Err(VlcError::InvalidArg(format!(
                "invalid plane count: {}",
                pic_in.planes.len()
            )));
        }

        self.i_planes = pic_in.planes.len();
        for (i_p, plane) in pic_in.planes.iter().enumerate() {
            self.i_visible_pitch[i_p] = plane.visible_pitch as i32;
            self.i_height[i_p] = plane.visible_lines as i32;
            let pixel_pitch = plane.pixel_pitch.max(1);
            self.i_width[i_p] = (plane.visible_pitch / pixel_pitch) as i32;
        }

        if self.i_height[Y_PLANE] <= 0 || self.i_width[Y_PLANE] <= 0 {
            return Err(VlcError::InvalidArg(
                "Y plane dimensions must be positive".to_string(),
            ));
        }

        Ok(())
    }

    /// Clears allocated line descriptors and resets plane count (`vhs_free_allocated_data`).
    fn free_allocated_data(&mut self) {
        self.p_br_lines.fill(None);
        self.i_planes = 0;
    }

    /// Computes a randomized future trigger time (`RandomEnd`).
    #[inline]
    fn random_end(&mut self, modulo: VlcTick) -> VlcTick {
        if modulo <= 0 {
            return self.i_cur_time;
        }
        let m = modulo as u64;
        let offset = (self.rng.next_u64_from_i32() % m) as i64;
        self.i_cur_time.saturating_add(offset).saturating_add(modulo / 2)
    }

    /// Horizontal blue or red lines random management and effect (`vhs_blue_red_line_effect`).
    fn blue_red_line_effect(&mut self, pic_out: &mut Picture) -> VlcResult<()> {
        let y_height = self.i_height[Y_PLANE].max(1);

        /* generate new blue or red lines */
        if self.i_br_line_trigger <= self.i_cur_time {
            if let Some(i_b) = self.p_br_lines.iter().position(Option::is_none) {
                let range = (y_height - 10).max(1) as u32;
                let offset = (self.rng.next_u32() % range) + 5;
                let blue_red = (self.rng.next_u32() & 0x01) != 0;
                let stop_trigger = self.random_end(BR_LINES_DURATION);
                self.p_br_lines[i_b] = Some(BlueRedLine {
                    offset,
                    intensity: 0,
                    blue_red,
                    stop_trigger,
                });
            }
            self.i_br_line_trigger = self.random_end(BR_LINES_GENERATOR_PERIOD);
        }

        /* manage and apply current blue/red lines */
        for i_b in 0..MAX_BLUE_RED_LINES {
            let Some(line) = self.p_br_lines[i_b] else {
                continue;
            };

            if line.stop_trigger <= self.i_cur_time {
                self.p_br_lines[i_b] = None;
                continue;
            }

            for i_p in 0..self.i_planes {
                let plane = &mut pic_out.planes[i_p];
                let row = (line.offset as usize)
                    .saturating_mul(plane.visible_lines)
                    / (y_height as usize);
                let pix_ofs = row.saturating_mul(plane.pitch);
                let fill_val = match i_p {
                    Y_PLANE => Some(127u8),
                    U_PLANE => Some(if line.blue_red { 255u8 } else { 0u8 }),
                    V_PLANE => Some(if line.blue_red { 0u8 } else { 255u8 }),
                    _ => None,
                };
                if let Some(val) = fill_val {
                    if pix_ofs < plane.pixels.len() {
                        let end = pix_ofs.saturating_add(plane.visible_pitch).min(plane.pixels.len());
                        plane.pixels[pix_ofs..end].fill(val);
                    }
                }
            }
        }

        Ok(())
    }

    /// Inserts random blue and red horizontal dot streaks (`vhs_blue_red_dots_effect`).
    fn blue_red_dots_effect(&mut self, pic_out: &mut Picture) {
        let y_width = self.i_width[Y_PLANE].max(1);
        let y_height = self.i_height[Y_PLANE].max(1);
        let y_visible_pitch = pic_out.planes[Y_PLANE].visible_pitch.max(1);
        let total_dots = y_width.saturating_mul(y_height) / BR_DOTS_RATIO;

        for _ in 0..total_dots {
            let len_mod = (y_width / 30).max(1) as u32;
            let i_length = (self.rng.next_u32() % len_mod) + 1;
            let x_mod = (y_width - i_length as i32).max(1) as u32;
            let i_x = self.rng.next_u32() % x_mod;
            let i_y = self.rng.next_u32() % (y_height as u32);
            let b_color = (self.rng.next_u32() % 2) == 0;

            for i_p in 0..self.i_planes {
                let plane = &mut pic_out.planes[i_p];
                let row = (i_y as usize).saturating_mul(plane.visible_lines) / (y_height as usize);
                let pix_ofs = row
                    .saturating_mul(plane.pitch)
                    .saturating_add((i_x as usize).saturating_mul(plane.pixel_pitch));
                let length_in_plane =
                    (i_length as usize).saturating_mul(plane.visible_pitch) / y_visible_pitch;

                let fill_val = match i_p {
                    Y_PLANE => Some(127u8),
                    U_PLANE => Some(if b_color { 255u8 } else { 0u8 }),
                    V_PLANE => Some(if b_color { 0u8 } else { 255u8 }),
                    _ => None,
                };
                if let Some(val) = fill_val {
                    if pix_ofs < plane.pixels.len() {
                        let end = pix_ofs.saturating_add(length_in_plane).min(plane.pixels.len());
                        plane.pixels[pix_ofs..end].fill(val);
                    }
                }
            }
        }
    }

    /// Updates sliding, phase jitter, and one-shot offset state, then applies it (`vhs_sliding_effect`).
    fn sliding_effect(&mut self, pic_out: &mut Picture) -> VlcResult<()> {
        let y_height = self.i_height[Y_PLANE].max(1);

        /* one shot offset section */
        if self.i_offset_trigger == 0 || self.i_sliding_speed != 0 {
            self.i_offset_trigger = self.random_end(OFFSET_AVERAGE_PERIOD);
            self.i_offset_ofs = 0;
        } else if self.i_offset_trigger <= self.i_cur_time {
            self.i_offset_trigger = 0;
            self.i_offset_ofs = (self.rng.next_u32() % (y_height as u32)) as i32;
        } else {
            self.i_offset_ofs = 0;
        }

        /* phase section */
        let max_phase_ofs = y_height * 100 / 15;
        self.i_phase_speed += (vhs_mod(self.rng.next_i32() as i64, 3) - 1) as i32;
        self.i_phase_ofs = (self.i_phase_ofs + self.i_phase_speed).clamp(-max_phase_ofs, max_phase_ofs);
        if self.i_phase_ofs.abs() >= max_phase_ofs {
            self.i_phase_speed = 0;
        }

        /* sliding section */
        if self.i_sliding_stop_trig == 0
            && self.i_sliding_trigger == 0
            && self.i_sliding_speed == 0
        {
            self.i_sliding_trigger = self.random_end(SLIDING_AVERAGE_PERIOD);
        } else if self.i_sliding_stop_trig == 0
            && self.i_sliding_trigger <= self.i_cur_time
            && self.i_sliding_speed == 0
        {
            self.i_sliding_trigger = 0;
            self.i_sliding_stop_trig = self.random_end(SLIDING_AVERAGE_DURATION);
            self.i_sliding_ofs = 0;
            self.i_sliding_speed = (vhs_mod(self.rng.next_i32() as i64, 1001) - 500) as i32;
            self.i_sliding_type_duplicate = (self.rng.next_u32() & 0x01) != 0;
        } else if self.i_sliding_stop_trig <= self.i_cur_time && self.i_sliding_trigger == 0 {
            if self.i_sliding_speed.abs() < 5 {
                self.i_sliding_speed += 1;
            }
            let dt_sec = sec_from_vlc_tick(self.i_cur_time - self.i_last_time);
            let threshold = (self.i_sliding_speed as i64) * (y_height as i64) * dt_sec;

            if (self.i_sliding_ofs as i64).abs() < threshold.abs()
                || self.i_sliding_ofs.abs() < y_height * 100 / 20
            {
                self.i_sliding_ofs = 0;
                self.i_sliding_speed = 0;
                self.i_sliding_trigger = 0;
                self.i_sliding_stop_trig = 0;
                self.i_sliding_type_duplicate = false;
            }
        }

        /* update offset */
        let dt_sec = sec_from_vlc_tick(self.i_cur_time - self.i_last_time);
        self.i_sliding_ofs = vhs_mod(
            self.i_sliding_ofs as i64 + (self.i_sliding_speed as i64) * (y_height as i64) * dt_sec,
            (y_height as i64) * 100,
        ) as i32;

        self.sliding_effect_apply(pic_out)
    }

    /// Applies combined vertical sliding, phase jitter, and one-shot offset (`vhs_sliding_effect_apply`).
    fn sliding_effect_apply(&self, pic_out: &mut Picture) -> VlcResult<()> {
        let y_height = self.i_height[Y_PLANE].max(1) as i64;

        for i_p in 0..self.i_planes {
            let plane = &mut pic_out.planes[i_p];
            let lines = plane.visible_lines;
            if lines == 0 || plane.visible_pitch == 0 {
                continue;
            }

            let mut i_ofs = (self.i_offset_ofs + self.i_sliding_ofs) as i64;
            if self.i_sliding_speed == 0 || !self.i_sliding_type_duplicate {
                i_ofs += self.i_phase_ofs as i64;
            }
            i_ofs = vhs_mod(i_ofs / 100, y_height);
            i_ofs = (i_ofs * lines as i64) / y_height;
            let row_shift = i_ofs as usize;

            if !self.i_sliding_type_duplicate {
                let temp_buf = plane.pixels.clone();
                for i_y in 0..lines {
                    let src_row = (i_y + row_shift) % lines;
                    let dst_start = i_y * plane.pitch;
                    let src_start = src_row * plane.pitch;
                    if dst_start >= plane.pixels.len() || src_start >= temp_buf.len() {
                        continue;
                    }
                    let copy_len = plane
                        .visible_pitch
                        .min(plane.pixels.len() - dst_start)
                        .min(temp_buf.len() - src_start);
                    plane.pixels[dst_start..dst_start + copy_len]
                        .copy_from_slice(&temp_buf[src_start..src_start + copy_len]);
                }
            } else {
                for i_y in 0..lines {
                    let src_row = (i_y + row_shift) % lines;
                    if src_row == i_y {
                        continue;
                    }
                    let dst_start = i_y * plane.pitch;
                    let src_start = src_row * plane.pitch;
                    if dst_start >= plane.pixels.len() || src_start >= plane.pixels.len() {
                        continue;
                    }
                    let copy_len = plane
                        .visible_pitch
                        .min(plane.pixels.len() - dst_start)
                        .min(plane.pixels.len() - src_start);
                    plane.pixels.copy_within(src_start..src_start + copy_len, dst_start);
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mod_and_constants() {
        assert_eq!(vhs_mod(-1, 3), 2);
        assert_eq!(vhs_mod(-100, 100), 0);
        assert_eq!(vhs_mod(7, 3), 1);
        assert_eq!(BR_LINES_GENERATOR_PERIOD, 50_000_000);
        assert_eq!(BR_LINES_DURATION, 20_000);
        assert_eq!(OFFSET_AVERAGE_PERIOD, 10_000_000);
        assert_eq!(SLIDING_AVERAGE_PERIOD, 20_000_000);
        assert_eq!(SLIDING_AVERAGE_DURATION, 3_000_000);
    }

    #[test]
    fn test_open_validates_format_and_chroma() {
        let i420 = VideoFormat::new_yuv(FOURCC_I420, 320, 240);
        let mismatched = VideoFormat::new_yuv(FOURCC_I420, 640, 480);
        assert!(VhsFilter::open_with_time_and_seed(i420.clone(), mismatched, 1_000, 42).is_err());

        let rgb = VideoFormat::new_yuv(VlcFourcc::from_bytes(*b"RV32"), 320, 240);
        assert!(VhsFilter::open_with_time_and_seed(rgb.clone(), rgb, 1_000, 42).is_err());

        let packed_yuy2 = VideoFormat::new_yuv(VlcFourcc::from_bytes(*b"YUY2"), 320, 240);
        assert!(
            VhsFilter::open_with_time_and_seed(packed_yuy2.clone(), packed_yuy2, 1_000, 42)
                .is_err()
        );

        assert!(VhsFilter::open_with_time_and_seed(i420.clone(), i420, 1_000, 42).is_ok());
    }

    #[test]
    fn test_filter_deterministic_pipeline_and_close() {
        let fmt = VideoFormat::new_yuv(FOURCC_I420, 160, 120);
        let mut filter =
            VhsFilter::open_with_time_and_seed(fmt.clone(), fmt, vlc_tick_from_sec(1), 0xDEAD_BEEF)
                .expect("I420 filter should open");

        let mut pic_in = Picture::new_i420(160, 120);
        pic_in.date = vlc_tick_from_sec(5);
        for (y, row) in pic_in.planes[Y_PLANE].pixels.chunks_mut(160).enumerate() {
            row.fill((y as u8).wrapping_mul(2));
        }

        let out1 = filter
            .filter_at(&pic_in, vlc_tick_from_sec(2))
            .expect("first frame should filter");
        assert!(filter.b_init);
        assert_eq!(filter.i_planes, 3);
        assert_eq!(out1.date, pic_in.date);
        assert_eq!(out1.planes[Y_PLANE].pixels.len(), 160 * 120);

        let out2 = filter
            .filter_at(&pic_in, vlc_tick_from_sec(15))
            .expect("later frame should filter");
        assert_eq!(out2.planes[U_PLANE].pixels.len(), 80 * 60);

        filter.close();
        assert!(!filter.b_init);
        assert_eq!(filter.i_planes, 0);
        assert!(filter.p_br_lines.iter().all(|l| l.is_none()));
    }

    #[test]
    fn test_sliding_duplicate_and_swap_preserve_dimensions() {
        let fmt = VideoFormat::new_yuv(FOURCC_I420, 64, 60);
        let mut filter =
            VhsFilter::open_with_time_and_seed(fmt.clone(), fmt, 1_000_000, 7).unwrap();
        let mut pic = Picture::new_i420(64, 60);
        for y in 0..60 {
            let start = y * 64;
            pic.planes[Y_PLANE].pixels[start..start + 64].fill(y as u8);
        }

        filter.allocate_data(&pic).unwrap();
        filter.b_init = true;
        filter.i_sliding_ofs = 1_000; // 10 lines shift
        filter.i_sliding_speed = 100;
        filter.i_sliding_type_duplicate = false;
        let mut swapped = pic.clone();
        filter.sliding_effect_apply(&mut swapped).unwrap();
        assert_eq!(swapped.planes[Y_PLANE].pixels[0], 10);

        filter.i_sliding_type_duplicate = true;
        let mut duplicated = pic;
        filter.sliding_effect_apply(&mut duplicated).unwrap();
        assert_eq!(duplicated.planes[Y_PLANE].pixels.len(), 64 * 60);
    }
}
