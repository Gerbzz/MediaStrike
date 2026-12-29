//! Pure-Rust port of `videolan/vlc` `modules/video_filter/oldmovie.c`
//! ("Old movie effect video filter").
//!
//! Upstream provenance:
//! - Source: `modules/video_filter/oldmovie.c`
//! - Copyright (C) 2013 Vianney Boyer <vlcvboyer -at- gmail -dot- com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later compatible with `videolan/vlc`.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Module metadata matching `vlc_module_begin()` in `oldmovie.c`.
pub const MODULE_DESCRIPTION: &str = "Old movie effect video filter";
pub const MODULE_SHORTNAME: &str = "Old movie";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VFILTER";

/// Plane indices matching `vlc_picture.h`.
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;
pub const A_PLANE: usize = 3;
pub const VOUT_MAX_PLANES: usize = 5;

/// Effect pool capacity constants.
pub const MAX_SCRATCH: usize = 20;
pub const MAX_HAIR: usize = 10;
pub const MAX_DUST: usize = 10;

/// Projector shutter effect constants.
pub const SHUTTER_FREQ: i64 = 2;
pub const SHUTTER_SPEED: i64 = 25;
pub const SHUTTER_HEIGHT: f64 = 1.5;
pub const SHUTTER_INTENSITY: i32 = 50;

/// Sliding & offset effect timing constants.
pub const OFFSET_AVERAGE_PERIOD: VlcTick = vlc_tick_from_sec(10);
pub const SLIDING_AVERAGE_PERIOD: VlcTick = vlc_tick_from_sec(20);
pub const SLIDING_AVERAGE_DURATION: VlcTick = vlc_tick_from_sec(3);

/// Dark border width in pixels.
pub const BORDER_DIST: i32 = 20;

/// Film scratch timing constants.
pub const SCRATCH_GENERATOR_PERIOD: VlcTick = vlc_tick_from_sec(2);
pub const SCRATCH_DURATION: VlcTick = vlc_tick_from_ms(500);

/// Film blotch timing constant.
pub const BLOTCH_GENERATOR_PERIOD: VlcTick = vlc_tick_from_sec(5);

/// One-shot film dust pixel density divisor.
pub const ONESHOT_DUST_RATIO: i32 = 1000;

/// Lens hair and lens dust timing constants.
pub const HAIR_GENERATOR_PERIOD: VlcTick = vlc_tick_from_sec(50);
pub const HAIR_DURATION: VlcTick = vlc_tick_from_sec(50);
pub const DUST_GENERATOR_PERIOD: VlcTick = vlc_tick_from_sec(100);
pub const DUST_DURATION: VlcTick = vlc_tick_from_sec(4);

/// Euclidean modulo matching `MOD(a, b)` in `oldmovie.c`.
#[inline]
pub const fn euclidean_mod(a: i64, b: i64) -> i64 {
    if b == 0 {
        0
    } else {
        ((a % b) + b) % b
    }
}

/// Minimal chroma descriptor matching `vlc_chroma_description_t` checks in `Open()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub plane_count: u8,
    pub pixel_size: u8,
    pub is_yuv: bool,
    pub subsampling_w: [(u8, u8); 4],
    pub subsampling_h: [(u8, u8); 4],
}

/// Look up chroma description for standard VLC FourCC codes used by video filters.
pub fn get_chroma_description(fourcc: VlcFourcc) -> Option<ChromaDescription> {
    let b = fourcc.to_bytes();
    match &b {
        b"I420" | b"IYUV" | b"YV12" | b"J420" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            is_yuv: true,
            subsampling_w: [(1, 1), (1, 2), (1, 2), (0, 1)],
            subsampling_h: [(1, 1), (1, 2), (1, 2), (0, 1)],
        }),
        b"I422" | b"J422" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            is_yuv: true,
            subsampling_w: [(1, 1), (1, 2), (1, 2), (0, 1)],
            subsampling_h: [(1, 1), (1, 1), (1, 1), (0, 1)],
        }),
        b"I444" | b"J444" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            is_yuv: true,
            subsampling_w: [(1, 1), (1, 1), (1, 1), (0, 1)],
            subsampling_h: [(1, 1), (1, 1), (1, 1), (0, 1)],
        }),
        b"I411" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            is_yuv: true,
            subsampling_w: [(1, 1), (1, 4), (1, 4), (0, 1)],
            subsampling_h: [(1, 1), (1, 1), (1, 1), (0, 1)],
        }),
        b"I410" => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
            is_yuv: true,
            subsampling_w: [(1, 1), (1, 4), (1, 4), (0, 1)],
            subsampling_h: [(1, 1), (1, 4), (1, 4), (0, 1)],
        }),
        b"YUVA" => Some(ChromaDescription {
            plane_count: 4,
            pixel_size: 1,
            is_yuv: true,
            subsampling_w: [(1, 1), (1, 1), (1, 1), (1, 1)],
            subsampling_h: [(1, 1), (1, 1), (1, 1), (1, 1)],
        }),
        b"I40A" => Some(ChromaDescription {
            plane_count: 4,
            pixel_size: 1,
            is_yuv: true,
            subsampling_w: [(1, 1), (1, 2), (1, 2), (1, 1)],
            subsampling_h: [(1, 1), (1, 2), (1, 2), (1, 1)],
        }),
        b"NV12" | b"NV21" => Some(ChromaDescription {
            plane_count: 2,
            pixel_size: 1,
            is_yuv: true,
            subsampling_w: [(1, 1), (1, 2), (0, 1), (0, 1)],
            subsampling_h: [(1, 1), (1, 2), (0, 1), (0, 1)],
        }),
        b"YUY2" | b"UYVY" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 2,
            is_yuv: true,
            subsampling_w: [(1, 1), (0, 1), (0, 1), (0, 1)],
            subsampling_h: [(1, 1), (0, 1), (0, 1), (0, 1)],
        }),
        b"RV24" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 3,
            is_yuv: false,
            subsampling_w: [(1, 1), (0, 1), (0, 1), (0, 1)],
            subsampling_h: [(1, 1), (0, 1), (0, 1), (0, 1)],
        }),
        b"RV32" | b"RGBA" | b"BGRA" => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 4,
            is_yuv: false,
            subsampling_w: [(1, 1), (0, 1), (0, 1), (0, 1)],
            subsampling_h: [(1, 1), (0, 1), (0, 1), (0, 1)],
        }),
        _ => None,
    }
}

/// Video stream format descriptor corresponding to `es_format_t` / `video_format_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub category: EsCategory,
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub frame_rate: VlcRational,
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            category: EsCategory::Video,
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            sar: VlcRational::new(1, 1),
            frame_rate: VlcRational::new(25, 1),
        }
    }

    /// Equivalent to `es_format_IsSimilar()` for video formats.
    pub fn is_similar(&self, other: &Self) -> bool {
        self.category == other.category
            && self.chroma == other.chroma
            && self.width == other.width
            && self.height == other.height
            && self.visible_width == other.visible_width
            && self.visible_height == other.visible_height
    }
}

/// Picture plane matching `plane_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: i32,
    pub pitch: i32,
    pub pixel_pitch: i32,
    pub visible_lines: i32,
    pub visible_pitch: i32,
}

impl Plane {
    /// Allocate a zero-initialized plane.
    pub fn new(
        lines: i32,
        pitch: i32,
        pixel_pitch: i32,
        visible_lines: i32,
        visible_pitch: i32,
    ) -> VlcResult<Self> {
        if lines < 0 || pitch < 0 || pixel_pitch <= 0 || visible_lines < 0 || visible_pitch < 0 {
            return Err(VlcError::InvalidArg("negative or invalid plane dimensions".into()));
        }
        let byte_len = (lines as usize)
            .checked_mul(pitch as usize)
            .ok_or(VlcError::NoMem)?;
        if (visible_lines as usize) > (lines as usize)
            || (visible_pitch as usize) > (pitch as usize)
        {
            return Err(VlcError::InvalidArg(
                "visible plane region exceeds allocated stride/lines".into(),
            ));
        }
        Ok(Self {
            pixels: vec![0u8; byte_len],
            lines,
            pitch,
            pixel_pitch,
            visible_lines,
            visible_pitch,
        })
    }

    /// Equivalent to `PIX_OFS(i_x, i_y, ps_plane)`.
    #[inline]
    pub const fn pixel_offset(&self, x: i32, y: i32) -> usize {
        (x as isize * self.pixel_pitch as isize + y as isize * self.pitch as isize) as usize
    }

    /// Equivalent to `CHECK_PIX_OFS(i_x, i_y, ps_plane)`.
    #[inline]
    pub const fn check_pixel_offset(&self, x: i32, y: i32) -> bool {
        x >= 0
            && y >= 0
            && (x as i64) * (self.pixel_pitch as i64) < (self.visible_pitch as i64)
            && y < self.visible_lines
    }

    /// Equivalent to `DARKEN_PIXEL(i_x, i_y, intensity, ps_plane)`.
    #[inline]
    pub fn darken_pixel(&mut self, x: i32, y: i32, intensity: i32) {
        let ofs = self.pixel_offset(x, y);
        if let Some(p) = self.pixels.get_mut(ofs) {
            *p = ((*p as i32) - intensity).clamp(0, 0xFF) as u8;
        }
    }

    /// Equivalent to `LIGHTEN_PIXEL(i_x, i_y, intensity, ps_plane)`.
    #[inline]
    pub fn lighten_pixel(&mut self, x: i32, y: i32, intensity: i32) {
        let ofs = self.pixel_offset(x, y);
        if let Some(p) = self.pixels.get_mut(ofs) {
            *p = ((*p as i32) + intensity).clamp(0, 0xFF) as u8;
        }
    }

    /// Equivalent to `CHECK_N_DARKEN_PIXEL`.
    #[inline]
    pub fn check_and_darken_pixel(&mut self, x: i32, y: i32, intensity: i32) {
        if self.check_pixel_offset(x, y) {
            self.darken_pixel(x, y, intensity);
        }
    }

    /// Equivalent to `CHECK_N_LIGHTEN_PIXEL`.
    #[inline]
    pub fn check_and_lighten_pixel(&mut self, x: i32, y: i32, intensity: i32) {
        if self.check_pixel_offset(x, y) {
            self.lighten_pixel(x, y, intensity);
        }
    }
}

/// Video picture matching `picture_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
    pub force: bool,
    pub progressive: bool,
    pub top_field_first: bool,
    pub nb_fields: u32,
}

impl Picture {
    /// Allocate a picture matching `format` from `get_chroma_description`.
    pub fn new_from_format(format: VideoFormat) -> VlcResult<Self> {
        let desc = get_chroma_description(format.chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("unsupported chroma {}", format.chroma))
        })?;
        let mut planes = Vec::with_capacity(desc.plane_count as usize);
        for p in 0..(desc.plane_count as usize) {
            let (wn, wd) = desc.subsampling_w[p];
            let (hn, hd) = desc.subsampling_h[p];
            let w = ((format.width as i64) * (wn as i64) + (wd as i64 - 1)) / (wd as i64);
            let h = ((format.height as i64) * (hn as i64) + (hd as i64 - 1)) / (hd as i64);
            let vw = ((format.visible_width as i64) * (wn as i64) + (wd as i64 - 1)) / (wd as i64);
            let vh =
                ((format.visible_height as i64) * (hn as i64) + (hd as i64 - 1)) / (hd as i64);
            let pixel_pitch = desc.pixel_size as i32;
            let pitch = (w as i32) * pixel_pitch;
            let visible_pitch = (vw as i32) * pixel_pitch;
            planes.push(Plane::new(h as i32, pitch, pixel_pitch, vh as i32, visible_pitch)?);
        }
        Ok(Self {
            format,
            planes,
            date: VLC_TICK_INVALID,
            force: false,
            progressive: true,
            top_field_first: false,
            nb_fields: 2,
        })
    }

    /// Equivalent to `picture_CopyPixels(p_dst, p_src)`.
    pub fn copy_pixels_from(&mut self, src: &Self) -> VlcResult<()> {
        if self.planes.len() != src.planes.len() {
            return Err(VlcError::InvalidArg("plane count mismatch".into()));
        }
        for (dst_p, src_p) in self.planes.iter_mut().zip(src.planes.iter()) {
            let copy_lines = dst_p.visible_lines.min(src_p.visible_lines) as usize;
            let copy_bytes = dst_p.visible_pitch.min(src_p.visible_pitch) as usize;
            let dst_pitch = dst_p.pitch as usize;
            let src_pitch = src_p.pitch as usize;
            for y in 0..copy_lines {
                let d_start = y * dst_pitch;
                let s_start = y * src_pitch;
                dst_p.pixels[d_start..d_start + copy_bytes]
                    .copy_from_slice(&src_p.pixels[s_start..s_start + copy_bytes]);
            }
        }
        Ok(())
    }

    /// Equivalent to `picture_CopyProperties(p_dst, p_src)` used by `CopyInfoAndRelease`.
    pub fn copy_properties_from(&mut self, src: &Self) {
        self.date = src.date;
        self.force = src.force;
        self.progressive = src.progressive;
        self.top_field_first = src.top_field_first;
        self.nb_fields = src.nb_fields;
    }
}

/// Vertical film scratch (`scratch_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Scratch {
    pub offset: i32,
    pub width: i32,
    pub intensity: u16,
    pub stop_trigger: VlcTick,
}

/// Hair on projector lens (`hair_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Hair {
    pub x: i32,
    pub y: i32,
    pub rotation: u8,
    pub width: i32,
    pub length: i32,
    pub curve: i32,
    pub intensity: u16,
    pub stop_trigger: VlcTick,
}

/// Dust particle on projector lens (`dust_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dust {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub intensity: u16,
    pub stop_trigger: VlcTick,
}

/// Pure-Rust POSIX `mrand48` 48-bit LCG replacing `vlc_mrand48()`.
#[derive(Debug, Clone, Eq, PartialEq)]
struct Mrand48 {
    state: u64,
}

impl Mrand48 {
    const MULTIPLIER: u64 = 0x5DEECE66D;
    const ADDEND: u64 = 0xB;
    const MASK_48: u64 = (1u64 << 48) - 1;

    fn from_system_time() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x1234_ABCD_5678);
        Self::with_seed(nanos)
    }

    const fn with_seed(seed: u64) -> Self {
        Self {
            state: (seed ^ Self::MULTIPLIER) & Self::MASK_48,
        }
    }

    /// Returns a signed 32-bit value matching `mrand48()` in `[-2^31, 2^31 - 1]`.
    #[inline]
    fn next_i32(&mut self) -> i32 {
        self.state = (self.state.wrapping_mul(Self::MULTIPLIER).wrapping_add(Self::ADDEND))
            & Self::MASK_48;
        ((self.state >> 16) as u32) as i32
    }

    /// Equivalent to `(unsigned)vlc_mrand48()`.
    #[inline]
    fn next_u32(&mut self) -> u32 {
        self.next_i32() as u32
    }

    /// Equivalent to `(uint64_t)vlc_mrand48()` (sign-extended `i32` cast to `u64`).
    #[inline]
    fn next_u64_sext(&mut self) -> u64 {
        (self.next_i32() as i64) as u64
    }
}

/// Old movie effect video filter (`filter_sys_t` + `filter_t` operations).
#[derive(Debug, Clone)]
pub struct OldMovieFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,

    // General data
    pub init: bool,
    pub planes: usize,
    pub height: [i32; VOUT_MAX_PLANES],
    pub width: [i32; VOUT_MAX_PLANES],
    pub visible_pitch: [i32; VOUT_MAX_PLANES],
    pub start_time: VlcTick,
    pub last_time: VlcTick,
    pub cur_time: VlcTick,

    // Sliding & offset effect
    pub offset_trigger: VlcTick,
    pub sliding_trigger: VlcTick,
    pub sliding_stop_trig: VlcTick,
    pub offset_ofs: i32,
    pub sliding_ofs: i32,
    pub sliding_speed: i32,

    // Scratch on film
    pub scratch_trigger: VlcTick,
    pub scratch: [Option<Scratch>; MAX_SCRATCH],

    // Hair on lens
    pub hair_trigger: VlcTick,
    pub hair: [Option<Hair>; MAX_HAIR],

    // Blotch on film
    pub blotch_trigger: VlcTick,

    // Dust on lens
    pub dust_trigger: VlcTick,
    pub dust: [Option<Dust>; MAX_DUST],

    rng: Mrand48,
}

impl OldMovieFilter {
    /// Open the filter (`Open()` in `oldmovie.c`).
    pub fn open(fmt_in: &VideoFormat, fmt_out: &VideoFormat) -> VlcResult<Self> {
        let now = Self::tick_now();
        Self::open_with_time_and_seed(fmt_in, fmt_out, now, None)
    }

    /// Open the filter with an explicit initial tick and PRNG seed (deterministic mode).
    pub fn open_with_time_and_seed(
        fmt_in: &VideoFormat,
        fmt_out: &VideoFormat,
        start_time: VlcTick,
        seed: Option<u64>,
    ) -> VlcResult<Self> {
        if !fmt_in.is_similar(fmt_out) {
            return Err(VlcError::Generic(
                "Input and output format does not match".into(),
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
            return Err(VlcError::Generic(format!(
                "Unsupported chroma ({fourcc})"
            )));
        }

        let rng = match seed {
            Some(s) => Mrand48::with_seed(s),
            None => Mrand48::from_system_time(),
        };

        Ok(Self {
            fmt_in: fmt_in.clone(),
            fmt_out: fmt_out.clone(),
            init: false,
            planes: 0,
            height: [0; VOUT_MAX_PLANES],
            width: [0; VOUT_MAX_PLANES],
            visible_pitch: [0; VOUT_MAX_PLANES],
            start_time,
            last_time: start_time,
            cur_time: start_time,
            offset_trigger: 0,
            sliding_trigger: 0,
            sliding_stop_trig: 0,
            offset_ofs: 0,
            sliding_ofs: 0,
            sliding_speed: 0,
            scratch_trigger: 0,
            scratch: [None; MAX_SCRATCH],
            hair_trigger: 0,
            hair: [None; MAX_HAIR],
            blotch_trigger: 0,
            dust_trigger: 0,
            dust: [None; MAX_DUST],
            rng,
        })
    }

    /// Close the filter and free effect state (`Close()` in `oldmovie.c`).
    pub fn close(&mut self) {
        self.free_allocated_data();
    }

    /// Filter a picture using current wall-clock tick (`Filter()` in `oldmovie.c`).
    pub fn filter(&mut self, pic_in: &Picture) -> VlcResult<Picture> {
        let now = Self::tick_now();
        self.filter_at(pic_in, now)
    }

    /// Filter a picture at an explicit `VlcTick` timestamp (`Filter()` in `oldmovie.c`).
    pub fn filter_at(&mut self, pic_in: &Picture, cur_time: VlcTick) -> VlcResult<Picture> {
        let mut pic_out = Picture::new_from_format(self.fmt_out.clone())?;

        // Manage time
        self.last_time = self.cur_time;
        self.cur_time = cur_time;

        // Allocate data on first frame
        if !self.init {
            self.allocate_data(pic_in)?;
            self.init = true;
        }

        // Preset output pic: raw copy src to dst
        pic_out.copy_pixels_from(pic_in)?;

        // Apply old movie effects sequentially
        Self::black_n_white_effect(&mut pic_out);
        self.shutter_effect(&mut pic_out);

        if self.sliding_offset_effect(&mut pic_out).is_err() {
            pic_out.copy_properties_from(pic_in);
            return Ok(pic_out);
        }

        self.dark_border_effect(&mut pic_out);

        if self.film_scratch_effect(&mut pic_out).is_err() {
            pic_out.copy_properties_from(pic_in);
            return Ok(pic_out);
        }

        self.film_blotch_effect(&mut pic_out);

        if self.lens_hair_effect(&mut pic_out).is_err() {
            pic_out.copy_properties_from(pic_in);
            return Ok(pic_out);
        }

        if self.lens_dust_effect(&mut pic_out).is_err() {
            pic_out.copy_properties_from(pic_in);
            return Ok(pic_out);
        }

        self.film_dust_effect(&mut pic_out);

        pic_out.copy_properties_from(pic_in);
        Ok(pic_out)
    }

    fn tick_now() -> VlcTick {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| (d.as_micros() as i64).max(VLC_TICK_0))
            .unwrap_or(VLC_TICK_0)
    }

    /// `oldmovie_allocate_data`
    fn allocate_data(&mut self, pic_in: &Picture) -> VlcResult<()> {
        self.free_allocated_data();

        if pic_in.planes.len() < 3 || pic_in.planes.len() > VOUT_MAX_PLANES {
            return Err(VlcError::InvalidArg(
                "picture plane count out of range for oldmovie filter".into(),
            ));
        }

        self.planes = pic_in.planes.len();
        for p in 0..self.planes {
            let plane = &pic_in.planes[p];
            if plane.pixel_pitch <= 0 || plane.visible_lines <= 0 || plane.visible_pitch <= 0 {
                return Err(VlcError::InvalidArg("invalid plane geometry".into()));
            }
            self.visible_pitch[p] = plane.visible_pitch;
            self.height[p] = plane.visible_lines;
            self.width[p] = plane.visible_pitch / plane.pixel_pitch;
        }
        Ok(())
    }

    /// `oldmovie_free_allocated_data`
    fn free_allocated_data(&mut self) {
        self.scratch = [None; MAX_SCRATCH];
        self.hair = [None; MAX_HAIR];
        self.dust = [None; MAX_DUST];
        self.planes = 0;
    }

    /// `RandomEnd`
    #[inline]
    fn random_end(&mut self, modulo: VlcTick) -> VlcTick {
        if modulo <= 0 {
            return self.cur_time;
        }
        let r = self.rng.next_u64_sext() % (modulo as u64);
        self.cur_time
            .saturating_add(r as i64)
            .saturating_add(modulo / 2)
    }

    /// `oldmovie_shutter_effect`: projector shutter blinking effect.
    pub fn shutter_effect(&self, pic_out: &mut Picture) {
        if pic_out.planes.is_empty() {
            return;
        }
        let y_plane = &mut pic_out.planes[Y_PLANE];
        let sub_frame = self.cur_time % (CLOCK_FREQ / SHUTTER_FREQ);
        let vis_lines = y_plane.visible_lines;

        let base = (sub_frame as i128) * (vis_lines as i128) * (SHUTTER_SPEED as i128)
            / (CLOCK_FREQ as i128);
        let shutter_sup = (base as i32).clamp(0, vis_lines);
        let shutter_inf =
            ((base as f64) - SHUTTER_HEIGHT * (vis_lines as f64)).trunc() as i32;
        let shutter_inf = shutter_inf.clamp(0, vis_lines);

        let width = y_plane.visible_pitch / y_plane.pixel_pitch;
        for y in shutter_inf..shutter_sup {
            for x in 0..width {
                y_plane.darken_pixel(x, y, SHUTTER_INTENSITY);
            }
        }
    }

    /// `oldmovie_sliding_offset_effect`: one-shot vertical jump + continuous film sliding.
    pub fn sliding_offset_effect(&mut self, pic_out: &mut Picture) -> VlcResult<()> {
        let y_height = self.height[Y_PLANE];
        if y_height <= 0 {
            return Err(VlcError::InvalidArg("non-positive luma height".into()));
        }

        // One-shot offset section
        if self.offset_trigger == 0 || self.sliding_speed != 0 {
            self.offset_trigger = self.random_end(OFFSET_AVERAGE_PERIOD);
            self.offset_ofs = 0;
        } else if self.offset_trigger <= self.cur_time {
            self.offset_trigger = 0;
            let r = self.rng.next_u32() as i64;
            self.offset_ofs = (euclidean_mod(r, y_height as i64) as i32) * 100;
        } else {
            self.offset_ofs = 0;
        }

        // Sliding section
        if self.sliding_stop_trig == 0
            && self.sliding_trigger == 0
            && self.sliding_speed == 0
        {
            self.sliding_trigger = self.random_end(SLIDING_AVERAGE_PERIOD);
        } else if self.sliding_stop_trig == 0
            && self.sliding_trigger <= self.cur_time
            && self.sliding_speed == 0
        {
            self.sliding_trigger = 0;
            self.sliding_stop_trig = self.random_end(SLIDING_AVERAGE_DURATION);
            self.sliding_ofs = 0;
            let r = self.rng.next_i32() as i64;
            self.sliding_speed = (euclidean_mod(r, 201) as i32) - 100;
        } else if self.sliding_stop_trig <= self.cur_time && self.sliding_trigger == 0 {
            if self.sliding_speed.abs() < 50 {
                self.sliding_speed += 5;
            }
            let dt_sec = sec_from_vlc_tick(self.cur_time - self.last_time);
            let position = (self.sliding_speed as i64) * (y_height as i64) * dt_sec;

            if (self.sliding_ofs.abs() as i64) < position.abs()
                || self.sliding_ofs.abs() < y_height * 100 / 20
            {
                self.sliding_ofs = 0;
                self.sliding_speed = 0;
                self.sliding_trigger = 0;
                self.sliding_stop_trig = 0;
            }
        }

        let dt_sec = sec_from_vlc_tick(self.cur_time - self.last_time);
        let new_ofs = (self.sliding_ofs as i64)
            + (self.sliding_speed as i64) * (y_height as i64) * dt_sec;
        self.sliding_ofs = euclidean_mod(new_ofs, (y_height as i64) * 100) as i32;

        self.sliding_offset_apply(pic_out)
    }

    /// `oldmovie_sliding_offset_apply`
    fn sliding_offset_apply(&self, pic_out: &mut Picture) -> VlcResult<()> {
        let y_height = self.height[Y_PLANE] as usize;
        if pic_out.planes.is_empty() || y_height == 0 {
            return Err(VlcError::InvalidArg("invalid picture planes".into()));
        }

        for plane in &mut pic_out.planes {
            let visible_lines = plane.visible_lines as usize;
            if visible_lines == 0 {
                continue;
            }
            let pitch = plane.pitch as usize;
            let visible_pitch = plane.visible_pitch as usize;
            let temp_buf = plane.pixels.clone();

            for y in 0..visible_lines {
                let raw_ofs = ((self.offset_ofs as i64) + (self.sliding_ofs as i64)) / 100;
                let mut ofs = euclidean_mod(raw_ofs, y_height as i64) as usize;
                ofs *= visible_lines;
                ofs /= y_height;

                let src_y = (y + ofs) % visible_lines;
                let dst_start = y * pitch;
                let src_start = src_y * pitch;
                plane.pixels[dst_start..dst_start + visible_pitch]
                    .copy_from_slice(&temp_buf[src_start..src_start + visible_pitch]);
            }
        }

        Ok(())
    }

    /// `oldmovie_black_n_white_effect`: black & white transform with a touch of sepia.
    pub fn black_n_white_effect(pic_out: &mut Picture) {
        if pic_out.planes.len() < 3 {
            return;
        }
        let y_plane = &mut pic_out.planes[Y_PLANE];
        let visible_lines = y_plane.visible_lines as usize;
        let visible_pitch = y_plane.visible_pitch as usize;
        let pixel_pitch = y_plane.pixel_pitch as usize;
        let pitch = y_plane.pitch as usize;

        for y in 0..visible_lines {
            let row = y * pitch;
            let mut x = 0;
            while x < visible_pitch {
                let ofs = row + x;
                let val = y_plane.pixels[ofs];
                let scaled = val - (val >> 2);
                y_plane.pixels[ofs] = scaled.saturating_add(30);
                x += pixel_pitch;
            }
        }

        pic_out.planes[U_PLANE].pixels.fill(122);
        pic_out.planes[V_PLANE].pixels.fill(132);
    }

    /// `oldmovie_dark_border_effect`: smooth darker vignette borders.
    pub fn dark_border_effect(&self, pic_out: &mut Picture) {
        if pic_out.planes.is_empty() {
            return;
        }
        let y_plane = &mut pic_out.planes[Y_PLANE];
        let h = self.height[Y_PLANE];
        let w = self.width[Y_PLANE];

        for y in 0..h {
            for x in 0..w {
                let x_border_dist = x.min(w - x);
                let y_border_dist = y.min(h - y);

                let border_dist = ((BORDER_DIST - x_border_dist).max(0)
                    + (BORDER_DIST - y_border_dist).max(0))
                .min(BORDER_DIST);

                if border_dist == 0 {
                    continue;
                }

                y_plane.darken_pixel(x, y, border_dist * 255 / BORDER_DIST);
            }
        }
    }

    /// `oldmovie_film_scratch_effect`: vertical scratch random management and rendering.
    pub fn film_scratch_effect(&mut self, pic_out: &mut Picture) -> VlcResult<()> {
        let w = self.width[Y_PLANE];
        if w <= 0 {
            return Err(VlcError::InvalidArg("non-positive luma width".into()));
        }

        // Generate new scratch
        if self.scratch_trigger <= self.cur_time {
            for idx in 0..MAX_SCRATCH {
                if self.scratch[idx].is_none() {
                    let offset_range = (w - 10).max(1) as u32;
                    let width_range = (w / 500).max(1) as u32;
                    let offset = (self.rng.next_u32() % offset_range) as i32 + 5;
                    let width = (self.rng.next_u32() % width_range) as i32 + 1;
                    let intensity = (self.rng.next_u32() % 50) as u16 + 10;
                    let stop_trigger = self.random_end(SCRATCH_DURATION);

                    self.scratch[idx] = Some(Scratch {
                        offset,
                        width,
                        intensity,
                        stop_trigger,
                    });
                    break;
                }
            }
            self.scratch_trigger = self.random_end(SCRATCH_GENERATOR_PERIOD);
        }

        // Manage and apply current scratches
        let vis_lines = pic_out.planes[Y_PLANE].visible_lines;
        let y_plane = &mut pic_out.planes[Y_PLANE];
        for slot in &mut self.scratch {
            let Some(scratch) = *slot else {
                continue;
            };
            if scratch.stop_trigger <= self.cur_time {
                *slot = None;
                continue;
            }
            let x_end = (scratch.offset + scratch.width).min(w);
            for y in 0..vis_lines {
                for x in scratch.offset..x_end {
                    y_plane.darken_pixel(x, y, scratch.intensity as i32);
                }
            }
        }

        Ok(())
    }

    /// `oldmovie_film_blotch_effect`: single-frame circular film damage blotch.
    pub fn film_blotch_effect(&mut self, pic_out: &mut Picture) {
        let w = self.width[Y_PLANE];
        let h = self.height[Y_PLANE];
        if w <= 0 || h <= 0 {
            return;
        }

        if self.blotch_trigger <= self.cur_time {
            let bx = (self.rng.next_u32() % (w as u32)) as i32;
            let by = (self.rng.next_u32() % (h as u32)) as i32;
            let bwidth = (self.rng.next_u32() % (w / 10).max(1) as u32) as i32 + 1;
            let intensity = (self.rng.next_u32() % 50) as i32 + 20;
            let dark = (self.rng.next_u32() & 0x01) != 0;

            let y_plane = &mut pic_out.planes[Y_PLANE];
            for dy in (-bwidth + 1)..bwidth {
                for dx in (-bwidth + 1)..bwidth {
                    if dx * dx + dy * dy <= bwidth * bwidth {
                        if dark {
                            y_plane.check_and_darken_pixel(dx + bx, dy + by, intensity);
                        } else {
                            y_plane.check_and_lighten_pixel(dx + bx, dy + by, intensity);
                        }
                    }
                }
            }

            self.blotch_trigger = self.random_end(BLOTCH_GENERATOR_PERIOD);
        }
    }

    /// `oldmovie_film_dust_effect`: single-frame film dust dots.
    pub fn film_dust_effect(&mut self, pic_out: &mut Picture) {
        let w = self.width[Y_PLANE];
        let h = self.height[Y_PLANE];
        if w <= 0 || h <= 0 {
            return;
        }

        let count = (w as i64 * h as i64 / ONESHOT_DUST_RATIO as i64) as i32;
        for _ in 0..count {
            let darken = (self.rng.next_u32() % 5) < 3;
            let x = (self.rng.next_u32() % (w as u32)) as i32;
            let y = (self.rng.next_u32() % (h as u32)) as i32;
            let y_plane = &mut pic_out.planes[Y_PLANE];
            if darken {
                y_plane.darken_pixel(x, y, 150);
            } else {
                y_plane.lighten_pixel(x, y, 50);
            }
        }
    }

    /// `oldmovie_define_hair_location`
    fn define_hair_location(&mut self, hair: &mut Hair) {
        let w = self.width[Y_PLANE].max(1) as u32;
        let h = self.height[Y_PLANE].max(1) as u32;
        hair.x = (self.rng.next_u32() % w) as i32;
        hair.y = (self.rng.next_u32() % h) as i32;
        hair.rotation = (self.rng.next_u32() % 200) as u8;
        hair.stop_trigger = self.random_end(HAIR_DURATION);
    }

    /// `oldmovie_lens_hair_effect`: persistent curved hair on projector lens.
    pub fn lens_hair_effect(&mut self, pic_out: &mut Picture) -> VlcResult<()> {
        let w = self.width[Y_PLANE];
        if w <= 0 {
            return Err(VlcError::InvalidArg("non-positive luma width".into()));
        }

        // Generate new hair
        if self.hair_trigger <= self.cur_time {
            for idx in 0..MAX_HAIR {
                if self.hair[idx].is_none() {
                    let len_range = (w / 3).max(1) as u32;
                    let width_range = (w / 1500).max(1) as u32;

                    let mut hair = Hair {
                        length: (self.rng.next_u32() % len_range) as i32 + 5,
                        curve: (euclidean_mod(self.rng.next_i32() as i64, 80) as i32) - 40,
                        width: (self.rng.next_u32() % width_range) as i32 + 1,
                        intensity: (self.rng.next_u32() % 50) as u16 + 20,
                        ..Hair::default()
                    };
                    self.define_hair_location(&mut hair);
                    self.hair[idx] = Some(hair);
                    break;
                }
            }
            self.hair_trigger = self.random_end(HAIR_GENERATOR_PERIOD);
        }

        // Manage and apply current hairs
        for idx in 0..MAX_HAIR {
            let Some(mut hair) = self.hair[idx] else {
                continue;
            };

            if hair.stop_trigger <= self.cur_time {
                if self.rng.next_u32() % 2 == 0 {
                    self.define_hair_location(&mut hair);
                    self.hair[idx] = Some(hair);
                } else {
                    self.hair[idx] = None;
                    continue;
                }
            }

            let mut base_x = hair.x as f64;
            let mut base_y = hair.y as f64;
            let y_plane = &mut pic_out.planes[Y_PLANE];

            for l in 0..hair.length {
                let current_rot =
                    ((hair.rotation as i32) + hair.curve * l / 100) as u32;
                let theta = (current_rot as f64) / 128.0 * std::f64::consts::PI;
                let cos_t = theta.cos();
                let sin_t = theta.sin();

                base_x += cos_t;
                base_y += sin_t;
                let mut cur_x = base_x;
                let mut cur_y = base_y;

                for _ in 0..hair.width {
                    cur_x += sin_t;
                    cur_y += cos_t;
                    y_plane.check_and_darken_pixel(
                        cur_x as i32,
                        cur_y as i32,
                        hair.intensity as i32,
                    );
                }
            }
        }

        Ok(())
    }

    /// `oldmovie_define_dust_location`
    fn define_dust_location(&mut self, dust: &mut Dust) {
        let w = self.width[Y_PLANE].max(1);
        let h = self.height[Y_PLANE].max(1);
        // Mirror upstream RNG consumption order
        let _ = self.rng.next_u32() % (w as u32);
        let _ = self.rng.next_u32() % (h as u32);
        let _ = self.random_end(HAIR_DURATION);

        dust.x = euclidean_mod(self.rng.next_i32() as i64, w as i64) as i32;
        dust.y = euclidean_mod(self.rng.next_i32() as i64, h as i64) as i32;
        dust.stop_trigger = self.random_end(DUST_DURATION);
    }

    /// `oldmovie_lens_dust_effect`: persistent circular dust particles on lens.
    pub fn lens_dust_effect(&mut self, pic_out: &mut Picture) -> VlcResult<()> {
        if self.width[Y_PLANE] <= 0 || self.height[Y_PLANE] <= 0 {
            return Err(VlcError::InvalidArg("non-positive luma dimensions".into()));
        }

        // Generate new dust
        if self.dust_trigger <= self.cur_time {
            for idx in 0..MAX_DUST {
                if self.dust[idx].is_none() {
                    let mut dust = Dust::default();
                    self.define_dust_location(&mut dust);
                    dust.width = (euclidean_mod(self.rng.next_i32() as i64, 5) as i32) + 1;
                    dust.intensity = (self.rng.next_u32() % 30) as u16 + 30;
                    self.dust[idx] = Some(dust);
                    break;
                }
            }
            self.dust_trigger = self.random_end(DUST_GENERATOR_PERIOD);
        }

        // Manage and apply current dust
        for idx in 0..MAX_DUST {
            let Some(mut dust) = self.dust[idx] else {
                continue;
            };

            if dust.stop_trigger <= self.cur_time {
                if self.rng.next_u32() % 2 == 0 {
                    self.define_dust_location(&mut dust);
                    self.dust[idx] = Some(dust);
                } else {
                    self.dust[idx] = None;
                    continue;
                }
            }

            let y_plane = &mut pic_out.planes[Y_PLANE];
            for dy in (-dust.width + 1)..dust.width {
                for dx in (-dust.width + 1)..dust.width {
                    if dx * dx + dy * dy <= dust.width * dust.width {
                        y_plane.check_and_darken_pixel(
                            dx + dust.x,
                            dy + dust.y,
                            dust.intensity as i32,
                        );
                    }
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn i420_format(width: u32, height: u32) -> VideoFormat {
        VideoFormat::new(VlcFourcc::from_bytes(*b"I420"), width, height)
    }

    #[test]
    fn open_validates_format_similarity_and_chroma() {
        let fmt_in = i420_format(160, 120);
        let fmt_out = i420_format(160, 120);
        assert!(OldMovieFilter::open_with_time_and_seed(&fmt_in, &fmt_out, 100, Some(1)).is_ok());

        let fmt_mismatch = i420_format(320, 240);
        assert!(OldMovieFilter::open(&fmt_in, &fmt_mismatch).is_err());

        let fmt_rgb = VideoFormat::new(VlcFourcc::from_bytes(*b"RV32"), 160, 120);
        assert!(OldMovieFilter::open(&fmt_rgb, &fmt_rgb).is_err());

        let fmt_nv12 = VideoFormat::new(VlcFourcc::from_bytes(*b"NV12"), 160, 120);
        assert!(OldMovieFilter::open(&fmt_nv12, &fmt_nv12).is_err());
    }

    #[test]
    fn black_and_white_sepia_and_dark_border() {
        let fmt = i420_format(64, 64);
        let mut filter =
            OldMovieFilter::open_with_time_and_seed(&fmt, &fmt, VLC_TICK_0, Some(42)).unwrap();
        let mut pic = Picture::new_from_format(fmt).unwrap();
        pic.planes[Y_PLANE].pixels.fill(100);
        pic.planes[U_PLANE].pixels.fill(200);
        pic.planes[V_PLANE].pixels.fill(50);

        OldMovieFilter::black_n_white_effect(&mut pic);
        // Y: 100 - (100 >> 2) + 30 = 75 + 30 = 105
        assert!(pic.planes[Y_PLANE].pixels.iter().all(|&p| p == 105));
        assert!(pic.planes[U_PLANE].pixels.iter().all(|&p| p == 122));
        assert!(pic.planes[V_PLANE].pixels.iter().all(|&p| p == 132));

        filter.allocate_data(&pic).unwrap();
        filter.dark_border_effect(&mut pic);
        // Corner pixel (0, 0) has border_dist = BORDER_DIST => darkened by 255 -> 0
        assert_eq!(pic.planes[Y_PLANE].pixels[0], 0);
        // Center pixel (32, 32) is > BORDER_DIST from all edges -> untouched (105)
        let center_ofs = pic.planes[Y_PLANE].pixel_offset(32, 32);
        assert_eq!(pic.planes[Y_PLANE].pixels[center_ofs], 105);
    }

    #[test]
    fn full_filter_pipeline_is_deterministic_and_preserves_properties() {
        let fmt = i420_format(128, 96);
        let mut f1 =
            OldMovieFilter::open_with_time_and_seed(&fmt, &fmt, vlc_tick_from_sec(1), Some(7))
                .unwrap();
        let mut f2 =
            OldMovieFilter::open_with_time_and_seed(&fmt, &fmt, vlc_tick_from_sec(1), Some(7))
                .unwrap();

        let mut pic_in = Picture::new_from_format(fmt).unwrap();
        pic_in.date = vlc_tick_from_ms(500);
        pic_in.force = true;
        pic_in.planes[Y_PLANE].pixels.fill(160);

        let out1 = f1.filter_at(&pic_in, vlc_tick_from_sec(2)).unwrap();
        let out2 = f2.filter_at(&pic_in, vlc_tick_from_sec(2)).unwrap();

        assert_eq!(out1.date, pic_in.date);
        assert_eq!(out1.force, pic_in.force);
        assert_eq!(out1.planes, out2.planes);
        assert!(out1.planes[U_PLANE].pixels.iter().all(|&p| p == 122));
        assert!(out1.planes[V_PLANE].pixels.iter().all(|&p| p == 132));
    }

    #[test]
    fn euclidean_mod_and_shutter_bounds() {
        assert_eq!(euclidean_mod(-1, 201), 200);
        assert_eq!(euclidean_mod(201, 201), 0);
        assert_eq!(euclidean_mod(-40, 80), 40);

        let fmt = i420_format(80, 60);
        let mut filter =
            OldMovieFilter::open_with_time_and_seed(&fmt, &fmt, 0, Some(99)).unwrap();
        let mut pic = Picture::new_from_format(fmt).unwrap();
        pic.planes[Y_PLANE].pixels.fill(200);
        // At t = 20_000 us (0.02s into 0.5s period), shutter top is ~ 60 * 25 * 0.02 = 30, inf = 0
        filter.cur_time = 20_000;
        filter.shutter_effect(&mut pic);
        let pitch = pic.planes[Y_PLANE].pitch as usize;
        assert_eq!(pic.planes[Y_PLANE].pixels[0], 200 - SHUTTER_INTENSITY as u8);
        assert_eq!(pic.planes[Y_PLANE].pixels[45 * pitch], 200);
    }
}
