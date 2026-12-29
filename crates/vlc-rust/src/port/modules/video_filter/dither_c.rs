//! Dithering video filters for VLC (`modules/video_filter/dither.c`).
//!
//! Pure-Rust port of upstream `videolan/vlc` `modules/video_filter/dither.c`
//! (Copyright (C) 2025 VideoLAN, Authors: Brandon Li <brandonli2006ma@gmail.com>),
//! licensed under LGPL-2.1-or-later.
//!
//! Supports palette-based color quantization with five dithering algorithms:
//! - Floyd-Steinberg (with serpentine scanning)
//! - Sierra Filter-Lite (with serpentine scanning)
//! - Jarvis, Judice & Ninke (with serpentine scanning)
//! - Euclidean Distance (nearest palette color)
//! - Randomization (noise-perturbed nearest palette color)

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Number of quantized bits per color channel used to index the lookup table.
pub const COLOR_BITS: usize = 5;

/// Half-range amplitude of random noise added per channel in `Randomization` mode.
pub const RANDOM_NOISE_AMPLITUDE: i32 = 16;

/// Number of entries in the 5-bit-per-channel RGB palette lookup table (`2^15 = 32768`).
pub const TABLE_SIZE: usize = 1 << (3 * COLOR_BITS);

/// Algorithm identifier for Floyd-Steinberg dithering.
pub const FLOYD_STEINBERG: usize = 0;
/// Algorithm identifier for Sierra Filter-Lite dithering.
pub const SIERRA_FILTER_LITE: usize = 1;
/// Algorithm identifier for Jarvis, Judice & Ninke dithering.
pub const JARVIS_JUDICE_NINKE: usize = 2;
/// Algorithm identifier for Euclidean-distance nearest-palette dithering.
pub const EUCLIDEAN_DISTANCE: usize = 3;
/// Algorithm identifier for randomized noise dithering.
pub const RANDOMIZATION: usize = 4;

/// Default dithering mode option value (`"dither-mode"`).
pub const DEFAULT_DITHER_MODE: &str = "floyd-steinberg";

/// Default comma-separated hexadecimal palette option value (`"palette"`).
pub const DEFAULT_PALETTE: &str = "#FFFFFF,#000000";

/// Supported `"dither-mode"` option strings matching `ppsz_dither_modes`.
pub const DITHER_MODES: [&str; 5] = [
    "floyd-steinberg",
    "sierra-filter-lite",
    "jarvis-judice-ninke",
    "euclidean-distance",
    "randomization",
];

/// Human-readable descriptions matching `ppsz_dither_descriptions`.
pub const DITHER_DESCRIPTIONS: [&str; 5] = [
    "Floyd-Steinberg",
    "Sierra Filter-Lite",
    "Jarvis, Judice & Ninke",
    "Euclidean Distance",
    "Randomization",
];

/// `VLC_CODEC_BGR24` (`BGR3`) FourCC.
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
/// `VLC_CODEC_RGB24` (`RV24`) FourCC.
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
/// `VLC_CODEC_RGBA` (`RGBA`) FourCC.
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
/// `VLC_CODEC_I420` (`I420`) FourCC.
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

static RNG_COUNTER: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);

/// Dithering algorithm selection matching `dither-mode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DitherAlgo {
    #[default]
    FloydSteinberg,
    SierraFilterLite,
    JarvisJudiceNinke,
    EuclideanDistance,
    Randomization,
}

impl DitherAlgo {
    /// Parses a VLC `"dither-mode"` option string into a [`DitherAlgo`].
    pub fn from_mode_str(mode: &str) -> VlcResult<Self> {
        match mode {
            "floyd-steinberg" => Ok(Self::FloydSteinberg),
            "sierra-filter-lite" => Ok(Self::SierraFilterLite),
            "jarvis-judice-ninke" => Ok(Self::JarvisJudiceNinke),
            "euclidean-distance" => Ok(Self::EuclideanDistance),
            "randomization" => Ok(Self::Randomization),
            _ => Err(VlcError::Generic("Invalid dithering mode".into())),
        }
    }

    /// Returns the numeric algorithm constant (`FLOYD_STEINBERG`, etc.).
    pub const fn id(self) -> usize {
        match self {
            Self::FloydSteinberg => FLOYD_STEINBERG,
            Self::SierraFilterLite => SIERRA_FILTER_LITE,
            Self::JarvisJudiceNinke => JARVIS_JUDICE_NINKE,
            Self::EuclideanDistance => EUCLIDEAN_DISTANCE,
            Self::Randomization => RANDOMIZATION,
        }
    }

    /// Returns the VLC `"dither-mode"` string identifier.
    pub const fn as_str(self) -> &'static str {
        DITHER_MODES[self.id()]
    }

    /// Returns the human-readable algorithm description.
    pub const fn description(self) -> &'static str {
        DITHER_DESCRIPTIONS[self.id()]
    }
}

/// Supported pixel formats for reading and writing image pixels.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PixelFormat {
    Bgr24,
    Rgb24,
    Rgba,
    YuvI420,
}

impl PixelFormat {
    /// Maps an input chroma [`VlcFourcc`] to a supported [`PixelFormat`].
    ///
    /// Mirrors `Open()` in `dither.c`, which enables `BGR24`, `RGB24`, and `RGBA`.
    pub fn from_fourcc(chroma: VlcFourcc) -> VlcResult<Self> {
        if chroma == VLC_CODEC_BGR24 {
            Ok(Self::Bgr24)
        } else if chroma == VLC_CODEC_RGB24 {
            Ok(Self::Rgb24)
        } else if chroma == VLC_CODEC_RGBA {
            Ok(Self::Rgba)
        } else {
            Err(VlcError::Generic("Unsupported chroma".into()))
        }
    }

    /// Reads an `(r, g, b)` pixel tuple at `(x, y)` from `pic`.
    #[inline]
    pub fn read_pixel(self, pic: &Picture, x: usize, y: usize) -> (i32, i32, i32) {
        match self {
            Self::Bgr24 => read_bgr24(pic, x, y),
            Self::Rgb24 => read_rgb24(pic, x, y),
            Self::Rgba => read_rgba(pic, x, y),
            Self::YuvI420 => read_yuv(pic, x, y),
        }
    }

    /// Writes an `(r, g, b)` pixel tuple at `(x, y)` into `pic`.
    #[inline]
    pub fn write_pixel(self, pic: &mut Picture, x: usize, y: usize, r: i32, g: i32, b: i32) {
        match self {
            Self::Bgr24 => write_bgr24(pic, x, y, r, g, b),
            Self::Rgb24 => write_rgb24(pic, x, y, r, g, b),
            Self::Rgba => write_rgba(pic, x, y, r, g, b),
            Self::YuvI420 => write_yuv(pic, x, y, r, g, b),
        }
    }
}

/// Single image plane buffer (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
}

impl Plane {
    /// Creates a zeroed plane with `pitch * lines` bytes.
    pub fn new(pitch: usize, lines: usize) -> Self {
        Self {
            pixels: vec![0u8; pitch.saturating_mul(lines)],
            pitch,
        }
    }
}

/// Video format descriptor (`video_format_t` subset used by `dither.c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
}

impl VideoFormat {
    /// Creates a [`VideoFormat`] whose visible region equals `width x height` at offset `(0, 0)`.
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            x_offset: 0,
            y_offset: 0,
        }
    }
}

/// Video picture buffer (`picture_t` subset used by `dither.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Allocates a zeroed packed RGB/RGBA or planar I420 picture for `format`.
    pub fn new(format: VideoFormat) -> VlcResult<Self> {
        let w = format.width as usize;
        let h = format.height as usize;
        let planes = if format.chroma == VLC_CODEC_BGR24 || format.chroma == VLC_CODEC_RGB24 {
            vec![Plane::new(w.saturating_mul(3), h)]
        } else if format.chroma == VLC_CODEC_RGBA {
            vec![Plane::new(w.saturating_mul(4), h)]
        } else if format.chroma == VLC_CODEC_I420 {
            let cw = w.div_ceil(2);
            let ch = h.div_ceil(2);
            vec![Plane::new(w, h), Plane::new(cw, ch), Plane::new(cw, ch)]
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported picture chroma: {}",
                format.chroma
            )));
        };
        Ok(Self { format, planes })
    }
}

/// Configuration options read by `Open()` in `dither.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DitherConfig {
    pub fmt_in: VideoFormat,
    pub dither_mode: String,
    pub palette: String,
}

impl DitherConfig {
    /// Creates a [`DitherConfig`] with VLC's default `"floyd-steinberg"` mode and `"#FFFFFF,#000000"` palette.
    pub fn new(fmt_in: VideoFormat) -> Self {
        Self {
            fmt_in,
            dither_mode: DEFAULT_DITHER_MODE.to_string(),
            palette: DEFAULT_PALETTE.to_string(),
        }
    }
}

/// State for the VLC dithering video filter (`filter_sys_t`).
#[derive(Debug, Clone)]
pub struct DitherFilter {
    dither_buffer: [Vec<i32>; 3],
    lookup_table: Vec<usize>,
    palette: Vec<i32>,
    dither_algo: DitherAlgo,
    pixel_format: PixelFormat,
}

impl DitherFilter {
    /// Opens and initializes the dithering filter (`Open()` in `dither.c`).
    pub fn open(config: &DitherConfig) -> VlcResult<Self> {
        let width = config.fmt_in.width as usize;
        if width > usize::MAX / 3 * 2 {
            return Err(VlcError::Generic("Image width exceeds buffer limit".into()));
        }

        let pixel_format = PixelFormat::from_fourcc(config.fmt_in.chroma)?;
        if config.dither_mode.is_empty() {
            return Err(VlcError::Generic("No dithering mode specified".into()));
        }
        let dither_algo = DitherAlgo::from_mode_str(&config.dither_mode)?;

        if config.palette.is_empty() {
            return Err(VlcError::Generic("No dithering palette specified".into()));
        }
        let palette = parse_palette(&config.palette)?;
        let lookup_table = build_lookup_table(&palette);

        let single_in_px = width
            .checked_mul(3)
            .and_then(|v| v.checked_mul(2))
            .ok_or(VlcError::NoMem)?;
        let dither_buffer = [
            vec![0i32; single_in_px],
            vec![0i32; single_in_px],
            vec![0i32; single_in_px],
        ];

        Ok(Self {
            dither_buffer,
            lookup_table,
            palette,
            dither_algo,
            pixel_format,
        })
    }

    /// Runs the configured dithering algorithm in-place on `pic` (`Filter()` in `dither.c`).
    pub fn filter(&mut self, pic: &mut Picture) -> VlcResult<()> {
        validate_picture_bounds(pic, self.pixel_format)?;
        match self.dither_algo {
            DitherAlgo::FloydSteinberg => self.filter_floyd_steinberg(pic),
            DitherAlgo::SierraFilterLite => self.filter_sierra_filter_lite(pic),
            DitherAlgo::JarvisJudiceNinke => self.filter_jarvis_judice_ninke(pic),
            DitherAlgo::EuclideanDistance => self.filter_euclidean(pic),
            DitherAlgo::Randomization => self.filter_random(pic),
        }
        Ok(())
    }

    /// Releases the filter state (`Close()` in `dither.c`).
    pub fn close(self) {
        drop(self);
    }

    /// Returns the active dithering algorithm.
    pub const fn algo(&self) -> DitherAlgo {
        self.dither_algo
    }

    /// Returns the active pixel format.
    pub const fn pixel_format(&self) -> PixelFormat {
        self.pixel_format
    }

    /// Returns the parsed 24-bit `0x00RRGGBB` color palette.
    pub fn palette(&self) -> &[i32] {
        &self.palette
    }

    /// Returns the precomputed `TABLE_SIZE`-entry palette lookup table.
    pub fn lookup_table(&self) -> &[usize] {
        &self.lookup_table
    }

    fn ensure_buffer_width(&mut self, visible_width: usize) {
        let required = visible_width.saturating_mul(3).saturating_mul(2);
        for buf in &mut self.dither_buffer {
            if buf.len() < required {
                buf.resize(required, 0);
            }
        }
    }

    #[inline]
    fn lookup_palette_rgb(&self, r: i32, g: i32, b: i32) -> (i32, i32, i32) {
        let r = r.clamp(0, 255);
        let g = g.clamp(0, 255);
        let b = b.clamp(0, 255);
        let lookup_r = (r as usize) >> (8 - COLOR_BITS);
        let lookup_g = (g as usize) >> (8 - COLOR_BITS);
        let lookup_b = (b as usize) >> (8 - COLOR_BITS);
        let lookup_idx = (lookup_r << (COLOR_BITS * 2)) | (lookup_g << COLOR_BITS) | lookup_b;
        let palette_idx = self.lookup_table[lookup_idx];
        let palette_color = self.palette[palette_idx];
        let pr = (palette_color >> 16) & 0xFF;
        let pg = (palette_color >> 8) & 0xFF;
        let pb = palette_color & 0xFF;
        (pr, pg, pb)
    }

    /// Applies random dithering (`FilterRandom` in `dither.c`).
    pub fn filter_random(&self, pic: &mut Picture) {
        let seed = next_random_seed();
        self.filter_random_with_seed(pic, seed);
    }

    /// Applies random dithering using an explicit initial `seed`.
    pub fn filter_random_with_seed(&self, pic: &mut Picture, seed: i32) {
        let width = pic.format.visible_width as usize;
        let height = pic.format.visible_height as usize;
        let x_offset = pic.format.x_offset as usize;
        let y_offset = pic.format.y_offset as usize;
        let noise_mod = 2 * RANDOM_NOISE_AMPLITUDE + 1;

        for y in 0..height {
            let mut row_seed = seed.wrapping_add(y as i32);
            let y_abs = y + y_offset;
            for x in 0..width {
                let x_abs = x + x_offset;
                let (mut r, mut g, mut b) = self.pixel_format.read_pixel(pic, x_abs, y_abs);
                r += (row_seed % noise_mod) - RANDOM_NOISE_AMPLITUDE;
                row_seed = row_seed.wrapping_mul(1103515245).wrapping_add(12345);
                g += (row_seed % noise_mod) - RANDOM_NOISE_AMPLITUDE;
                row_seed = row_seed.wrapping_mul(1103515245).wrapping_add(12345);
                b += (row_seed % noise_mod) - RANDOM_NOISE_AMPLITUDE;
                let (pr, pg, pb) = self.lookup_palette_rgb(r, g, b);
                self.pixel_format.write_pixel(pic, x_abs, y_abs, pr, pg, pb);
            }
        }
    }

    /// Applies nearest-color Euclidean distance quantization (`FilterEuclidean` in `dither.c`).
    pub fn filter_euclidean(&self, pic: &mut Picture) {
        let width = pic.format.visible_width as usize;
        let height = pic.format.visible_height as usize;
        let x_offset = pic.format.x_offset as usize;
        let y_offset = pic.format.y_offset as usize;

        for y in 0..height {
            let y_abs = y + y_offset;
            for x in 0..width {
                let x_abs = x + x_offset;
                let (r, g, b) = self.pixel_format.read_pixel(pic, x_abs, y_abs);
                let (pr, pg, pb) = self.lookup_palette_rgb(r, g, b);
                self.pixel_format.write_pixel(pic, x_abs, y_abs, pr, pg, pb);
            }
        }
    }

    /// Applies Floyd-Steinberg dithering with serpentine scanning (`FilterFloydSteinberg` in `dither.c`).
    pub fn filter_floyd_steinberg(&mut self, pic: &mut Picture) {
        let width = pic.format.visible_width as usize;
        let height = pic.format.visible_height as usize;
        if width == 0 || height == 0 {
            return;
        }
        self.ensure_buffer_width(width);

        let width_minus = width - 1;
        let height_minus = height - 1;
        let x_offset = pic.format.x_offset as usize;
        let y_offset = pic.format.y_offset as usize;
        let reset_len = width * 3 * 2;
        let fmt = self.pixel_format;

        for y in 0..height {
            let has_next_y = y < height_minus;
            let y_abs = y + y_offset;
            if (y & 0x1) == 0 {
                let mut buffer_index = 0usize;
                for x in 0..width {
                    let has_next_x = x < width_minus;
                    let x_abs = x + x_offset;
                    let (mut r, mut g, mut b) = fmt.read_pixel(pic, x_abs, y_abs);
                    {
                        let buf1 = &self.dither_buffer[0];
                        r += buf1[buffer_index];
                        g += buf1[buffer_index + 1];
                        b += buf1[buffer_index + 2];
                    }
                    buffer_index += 3;
                    let r_clamped = r.clamp(0, 255);
                    let g_clamped = g.clamp(0, 255);
                    let b_clamped = b.clamp(0, 255);
                    let (pr, pg, pb) = self.lookup_palette_rgb(r_clamped, g_clamped, b_clamped);
                    let delta_r = r_clamped - pr;
                    let delta_g = g_clamped - pg;
                    let delta_b = b_clamped - pb;

                    let (first, rest) = self.dither_buffer.split_at_mut(1);
                    let buf1 = &mut first[0];
                    let buf2 = &mut rest[0];
                    if has_next_x {
                        buf1[buffer_index] = (delta_r >> 4) * 7;
                        buf1[buffer_index + 1] = (delta_g >> 4) * 7;
                        buf1[buffer_index + 2] = (delta_b >> 4) * 7;
                    }
                    if has_next_y {
                        if x > 0 {
                            buf2[buffer_index - 6] = (delta_r >> 4) * 3;
                            buf2[buffer_index - 5] = (delta_g >> 4) * 3;
                            buf2[buffer_index - 4] = (delta_b >> 4) * 3;
                        }
                        buf2[buffer_index - 3] = (delta_r >> 4) * 5;
                        buf2[buffer_index - 2] = (delta_g >> 4) * 5;
                        buf2[buffer_index - 1] = (delta_b >> 4) * 5;
                        if has_next_x {
                            buf2[buffer_index] = delta_r >> 4;
                            buf2[buffer_index + 1] = delta_g >> 4;
                            buf2[buffer_index + 2] = delta_b >> 4;
                        }
                    }
                    fmt.write_pixel(pic, x_abs, y_abs, pr, pg, pb);
                }
            } else {
                let mut buffer_index = (width * 3) as isize - 1;
                for x in (0..width).rev() {
                    let has_next_x = x > 0;
                    let x_abs = x + x_offset;
                    let (mut r, mut g, mut b) = fmt.read_pixel(pic, x_abs, y_abs);
                    {
                        let buf1 = &self.dither_buffer[1];
                        b += buf1[buffer_index as usize];
                        g += buf1[(buffer_index - 1) as usize];
                        r += buf1[(buffer_index - 2) as usize];
                    }
                    buffer_index -= 3;
                    let r_clamped = r.clamp(0, 255);
                    let g_clamped = g.clamp(0, 255);
                    let b_clamped = b.clamp(0, 255);
                    let (pr, pg, pb) = self.lookup_palette_rgb(r_clamped, g_clamped, b_clamped);
                    let delta_r = r_clamped - pr;
                    let delta_g = g_clamped - pg;
                    let delta_b = b_clamped - pb;

                    let (first, rest) = self.dither_buffer.split_at_mut(1);
                    let buf2 = &mut first[0];
                    let buf1 = &mut rest[0];
                    if has_next_x {
                        buf1[buffer_index as usize] = (delta_b >> 4) * 7;
                        buf1[(buffer_index - 1) as usize] = (delta_g >> 4) * 7;
                        buf1[(buffer_index - 2) as usize] = (delta_r >> 4) * 7;
                    }
                    if has_next_y {
                        if x < width_minus {
                            buf2[(buffer_index + 6) as usize] = (delta_b >> 4) * 3;
                            buf2[(buffer_index + 5) as usize] = (delta_g >> 4) * 3;
                            buf2[(buffer_index + 4) as usize] = (delta_r >> 4) * 3;
                        }
                        buf2[(buffer_index + 3) as usize] = (delta_b >> 4) * 5;
                        buf2[(buffer_index + 2) as usize] = (delta_g >> 4) * 5;
                        buf2[(buffer_index + 1) as usize] = (delta_r >> 4) * 5;
                        if has_next_x {
                            buf2[buffer_index as usize] = delta_b >> 4;
                            buf2[(buffer_index - 1) as usize] = delta_g >> 4;
                            buf2[(buffer_index - 2) as usize] = delta_r >> 4;
                        }
                    }
                    fmt.write_pixel(pic, x_abs, y_abs, pr, pg, pb);
                }
            }
            self.dither_buffer[y & 0x1][..reset_len].fill(0);
        }
    }

    /// Applies Sierra Filter-Lite dithering with serpentine scanning (`FilterSierraFilterLite` in `dither.c`).
    pub fn filter_sierra_filter_lite(&mut self, pic: &mut Picture) {
        let width = pic.format.visible_width as usize;
        let height = pic.format.visible_height as usize;
        if width == 0 || height == 0 {
            return;
        }
        self.ensure_buffer_width(width);

        let width_minus = width - 1;
        let height_minus = height - 1;
        let x_offset = pic.format.x_offset as usize;
        let y_offset = pic.format.y_offset as usize;
        let reset_len = width * 3 * 2;
        let fmt = self.pixel_format;

        for y in 0..height {
            let has_next_y = y < height_minus;
            let y_abs = y + y_offset;
            if (y & 0x1) == 0 {
                let mut buffer_index = 0usize;
                for x in 0..width {
                    let has_next_x = x < width_minus;
                    let x_abs = x + x_offset;
                    let (mut r, mut g, mut b) = fmt.read_pixel(pic, x_abs, y_abs);
                    {
                        let buf1 = &self.dither_buffer[0];
                        r += buf1[buffer_index];
                        g += buf1[buffer_index + 1];
                        b += buf1[buffer_index + 2];
                    }
                    buffer_index += 3;
                    let r_clamped = r.clamp(0, 255);
                    let g_clamped = g.clamp(0, 255);
                    let b_clamped = b.clamp(0, 255);
                    let (pr, pg, pb) = self.lookup_palette_rgb(r_clamped, g_clamped, b_clamped);
                    let delta_r = r_clamped - pr;
                    let delta_g = g_clamped - pg;
                    let delta_b = b_clamped - pb;

                    let (first, rest) = self.dither_buffer.split_at_mut(1);
                    let buf1 = &mut first[0];
                    let buf2 = &mut rest[0];
                    if has_next_x {
                        buf1[buffer_index] = (delta_r >> 2) * 2;
                        buf1[buffer_index + 1] = (delta_g >> 2) * 2;
                        buf1[buffer_index + 2] = (delta_b >> 2) * 2;
                    }
                    if has_next_y {
                        if x > 0 {
                            buf2[buffer_index - 6] = delta_r >> 2;
                            buf2[buffer_index - 5] = delta_g >> 2;
                            buf2[buffer_index - 4] = delta_b >> 2;
                        }
                        buf2[buffer_index - 3] = delta_r >> 2;
                        buf2[buffer_index - 2] = delta_g >> 2;
                        buf2[buffer_index - 1] = delta_b >> 2;
                    }
                    fmt.write_pixel(pic, x_abs, y_abs, pr, pg, pb);
                }
            } else {
                let mut buffer_index = (width * 3) as isize - 1;
                for x in (0..width).rev() {
                    let has_next_x = x > 0;
                    let x_abs = x + x_offset;
                    let (mut r, mut g, mut b) = fmt.read_pixel(pic, x_abs, y_abs);
                    {
                        let buf1 = &self.dither_buffer[1];
                        b += buf1[buffer_index as usize];
                        g += buf1[(buffer_index - 1) as usize];
                        r += buf1[(buffer_index - 2) as usize];
                    }
                    buffer_index -= 3;
                    let r_clamped = r.clamp(0, 255);
                    let g_clamped = g.clamp(0, 255);
                    let b_clamped = b.clamp(0, 255);
                    let (pr, pg, pb) = self.lookup_palette_rgb(r_clamped, g_clamped, b_clamped);
                    let delta_r = r_clamped - pr;
                    let delta_g = g_clamped - pg;
                    let delta_b = b_clamped - pb;

                    let (first, rest) = self.dither_buffer.split_at_mut(1);
                    let buf2 = &mut first[0];
                    let buf1 = &mut rest[0];
                    if has_next_x {
                        buf1[buffer_index as usize] = (delta_b >> 2) * 2;
                        buf1[(buffer_index - 1) as usize] = (delta_g >> 2) * 2;
                        buf1[(buffer_index - 2) as usize] = (delta_r >> 2) * 2;
                    }
                    if has_next_y {
                        if x < width_minus {
                            buf2[(buffer_index + 6) as usize] = delta_b >> 2;
                            buf2[(buffer_index + 5) as usize] = delta_g >> 2;
                            buf2[(buffer_index + 4) as usize] = delta_r >> 2;
                        }
                        buf2[(buffer_index + 3) as usize] = delta_b >> 2;
                        buf2[(buffer_index + 2) as usize] = delta_g >> 2;
                        buf2[(buffer_index + 1) as usize] = delta_r >> 2;
                    }
                    fmt.write_pixel(pic, x_abs, y_abs, pr, pg, pb);
                }
            }
            self.dither_buffer[y & 0x1][..reset_len].fill(0);
        }
    }

    /// Applies Jarvis, Judice & Ninke dithering with serpentine scanning (`FilterJarvisJudiceNinke` in `dither.c`).
    pub fn filter_jarvis_judice_ninke(&mut self, pic: &mut Picture) {
        let width = pic.format.visible_width as usize;
        let height = pic.format.visible_height as usize;
        if width == 0 || height == 0 {
            return;
        }
        self.ensure_buffer_width(width);

        let width_minus = width - 1;
        let height_minus = height - 1;
        let x_offset = pic.format.x_offset as usize;
        let y_offset = pic.format.y_offset as usize;
        let reset_len = width * 3 * 2;
        let fmt = self.pixel_format;

        for y in 0..height {
            let has_next_y = y < height_minus;
            let has_next_next_y = y + 2 < height;
            let y_abs = y + y_offset;
            if (y & 0x1) == 0 {
                let mut buffer_index = 0usize;
                for x in 0..width {
                    let has_next_x = x < width_minus;
                    let has_next_next_x = x + 2 < width;
                    let x_abs = x + x_offset;
                    let (mut r, mut g, mut b) = fmt.read_pixel(pic, x_abs, y_abs);
                    {
                        let buf1 = &self.dither_buffer[0];
                        r += buf1[buffer_index];
                        g += buf1[buffer_index + 1];
                        b += buf1[buffer_index + 2];
                    }
                    buffer_index += 3;
                    let r_clamped = r.clamp(0, 255);
                    let g_clamped = g.clamp(0, 255);
                    let b_clamped = b.clamp(0, 255);
                    let (pr, pg, pb) = self.lookup_palette_rgb(r_clamped, g_clamped, b_clamped);
                    let delta_r = r_clamped - pr;
                    let delta_g = g_clamped - pg;
                    let delta_b = b_clamped - pb;

                    let [b0, b1, b2] = &mut self.dither_buffer;
                    let buf1 = b0.as_mut_slice();
                    let buf2 = b1.as_mut_slice();
                    let buf3 = b2.as_mut_slice();

                    if has_next_x {
                        buf1[buffer_index] = (delta_r * 7) / 48;
                        buf1[buffer_index + 1] = (delta_g * 7) / 48;
                        buf1[buffer_index + 2] = (delta_b * 7) / 48;
                        if has_next_next_x {
                            buf1[buffer_index + 3] = (delta_r * 5) / 48;
                            buf1[buffer_index + 4] = (delta_g * 5) / 48;
                            buf1[buffer_index + 5] = (delta_b * 5) / 48;
                        }
                    }
                    if has_next_y {
                        if x > 0 {
                            buf2[buffer_index - 6] = (delta_r * 5) / 48;
                            buf2[buffer_index - 5] = (delta_g * 5) / 48;
                            buf2[buffer_index - 4] = (delta_b * 5) / 48;
                            if x > 1 {
                                buf2[buffer_index - 9] = (delta_r * 3) / 48;
                                buf2[buffer_index - 8] = (delta_g * 3) / 48;
                                buf2[buffer_index - 7] = (delta_b * 3) / 48;
                            }
                        }
                        buf2[buffer_index - 3] = (delta_r * 7) / 48;
                        buf2[buffer_index - 2] = (delta_g * 7) / 48;
                        buf2[buffer_index - 1] = (delta_b * 7) / 48;
                        if has_next_x {
                            buf2[buffer_index] = (delta_r * 5) / 48;
                            buf2[buffer_index + 1] = (delta_g * 5) / 48;
                            buf2[buffer_index + 2] = (delta_b * 5) / 48;
                            if has_next_next_x {
                                buf2[buffer_index + 3] = (delta_r * 3) / 48;
                                buf2[buffer_index + 4] = (delta_g * 3) / 48;
                                buf2[buffer_index + 5] = (delta_b * 3) / 48;
                            }
                        }
                    }
                    if has_next_next_y {
                        if x > 0 {
                            buf3[buffer_index - 6] = (delta_r * 3) / 48;
                            buf3[buffer_index - 5] = (delta_g * 3) / 48;
                            buf3[buffer_index - 4] = (delta_b * 3) / 48;
                            if x > 1 {
                                buf3[buffer_index - 9] = delta_r / 48;
                                buf3[buffer_index - 8] = delta_g / 48;
                                buf3[buffer_index - 7] = delta_b / 48;
                            }
                        }
                        buf3[buffer_index - 3] = (delta_r * 5) / 48;
                        buf3[buffer_index - 2] = (delta_g * 5) / 48;
                        buf3[buffer_index - 1] = (delta_b * 5) / 48;
                        if has_next_x {
                            buf3[buffer_index] = (delta_r * 3) / 48;
                            buf3[buffer_index + 1] = (delta_g * 3) / 48;
                            buf3[buffer_index + 2] = (delta_b * 3) / 48;
                            if has_next_next_x {
                                buf3[buffer_index + 3] = delta_r / 48;
                                buf3[buffer_index + 4] = delta_g / 48;
                                buf3[buffer_index + 5] = delta_b / 48;
                            }
                        }
                    }
                    fmt.write_pixel(pic, x_abs, y_abs, pr, pg, pb);
                }
            } else {
                let mut buffer_index = (width * 3) as isize - 1;
                for x in (0..width).rev() {
                    let has_next_x = x > 0;
                    let x_abs = x + x_offset;
                    let (mut r, mut g, mut b) = fmt.read_pixel(pic, x_abs, y_abs);
                    {
                        let buf1 = &self.dither_buffer[1];
                        b += buf1[buffer_index as usize];
                        g += buf1[(buffer_index - 1) as usize];
                        r += buf1[(buffer_index - 2) as usize];
                    }
                    buffer_index -= 3;
                    let r_clamped = r.clamp(0, 255);
                    let g_clamped = g.clamp(0, 255);
                    let b_clamped = b.clamp(0, 255);
                    let (pr, pg, pb) = self.lookup_palette_rgb(r_clamped, g_clamped, b_clamped);
                    let delta_r = r_clamped - pr;
                    let delta_g = g_clamped - pg;
                    let delta_b = b_clamped - pb;

                    let [b0, b1, b2] = &mut self.dither_buffer;
                    let buf1 = b1.as_mut_slice();
                    let buf2 = b0.as_mut_slice();
                    let buf3 = b2.as_mut_slice();

                    if has_next_x {
                        buf1[buffer_index as usize] = (delta_b * 7) / 48;
                        buf1[(buffer_index - 1) as usize] = (delta_g * 7) / 48;
                        buf1[(buffer_index - 2) as usize] = (delta_r * 7) / 48;
                        if x > 1 {
                            buf1[(buffer_index - 3) as usize] = (delta_b * 5) / 48;
                            buf1[(buffer_index - 4) as usize] = (delta_g * 5) / 48;
                            buf1[(buffer_index - 5) as usize] = (delta_r * 5) / 48;
                        }
                    }
                    if has_next_y {
                        if x < width_minus {
                            buf2[(buffer_index + 6) as usize] = (delta_b * 5) / 48;
                            buf2[(buffer_index + 5) as usize] = (delta_g * 5) / 48;
                            buf2[(buffer_index + 4) as usize] = (delta_r * 5) / 48;
                            if x + 2 < width {
                                buf2[(buffer_index + 9) as usize] = (delta_b * 3) / 48;
                                buf2[(buffer_index + 8) as usize] = (delta_g * 3) / 48;
                                buf2[(buffer_index + 7) as usize] = (delta_r * 3) / 48;
                            }
                        }
                        buf2[(buffer_index + 3) as usize] = (delta_b * 7) / 48;
                        buf2[(buffer_index + 2) as usize] = (delta_g * 7) / 48;
                        buf2[(buffer_index + 1) as usize] = (delta_r * 7) / 48;
                        if has_next_x {
                            buf2[buffer_index as usize] = (delta_b * 5) / 48;
                            buf2[(buffer_index - 1) as usize] = (delta_g * 5) / 48;
                            buf2[(buffer_index - 2) as usize] = (delta_r * 5) / 48;
                            if x > 1 {
                                buf2[(buffer_index - 3) as usize] = (delta_b * 3) / 48;
                                buf2[(buffer_index - 4) as usize] = (delta_g * 3) / 48;
                                buf2[(buffer_index - 5) as usize] = (delta_r * 3) / 48;
                            }
                        }
                    }
                    if has_next_next_y {
                        if x < width_minus {
                            buf3[(buffer_index + 6) as usize] = (delta_b * 3) / 48;
                            buf3[(buffer_index + 5) as usize] = (delta_g * 3) / 48;
                            buf3[(buffer_index + 4) as usize] = (delta_r * 3) / 48;
                            if x + 2 < width {
                                buf3[(buffer_index + 9) as usize] = delta_b / 48;
                                buf3[(buffer_index + 8) as usize] = delta_g / 48;
                                buf3[(buffer_index + 7) as usize] = delta_r / 48;
                            }
                        }
                        buf3[(buffer_index + 3) as usize] = (delta_b * 5) / 48;
                        buf3[(buffer_index + 2) as usize] = (delta_g * 5) / 48;
                        buf3[(buffer_index + 1) as usize] = (delta_r * 5) / 48;
                        if has_next_x {
                            buf3[buffer_index as usize] = (delta_b * 3) / 48;
                            buf3[(buffer_index - 1) as usize] = (delta_g * 3) / 48;
                            buf3[(buffer_index - 2) as usize] = (delta_r * 3) / 48;
                            if x > 1 {
                                buf3[(buffer_index - 3) as usize] = delta_b / 48;
                                buf3[(buffer_index - 4) as usize] = delta_g / 48;
                                buf3[(buffer_index - 5) as usize] = delta_r / 48;
                            }
                        }
                    }
                    fmt.write_pixel(pic, x_abs, y_abs, pr, pg, pb);
                }
            }

            let [b0, b1, b2] = &mut self.dither_buffer;
            if (y & 0x1) == 0 {
                b0[..reset_len].copy_from_slice(&b1[..reset_len]);
                b1[..reset_len].copy_from_slice(&b2[..reset_len]);
            } else {
                b1[..reset_len].copy_from_slice(&b0[..reset_len]);
                b0[..reset_len].copy_from_slice(&b2[..reset_len]);
            }
            b2[..reset_len].fill(0);
        }
    }
}

/// Parses a comma-separated list of hexadecimal RGB colors (e.g. `"#FFFFFF,#000000"`).
pub fn parse_palette(palette_str: &str) -> VlcResult<Vec<i32>> {
    let mut colors = Vec::new();
    for raw_token in palette_str.split(',') {
        let mut token = raw_token.trim_start();
        if let Some(rest) = token.strip_prefix('#') {
            token = rest;
        } else if let Some(rest) = token
            .strip_prefix("0x")
            .or_else(|| token.strip_prefix("0X"))
        {
            token = rest;
        }
        let token = token.trim_end();
        if token.is_empty() {
            return Err(VlcError::Generic(format!(
                "Invalid hexadecimal color {raw_token}"
            )));
        }
        let rgb = u32::from_str_radix(token, 16)
            .map_err(|_| VlcError::Generic(format!("Invalid hexadecimal color {raw_token}")))?;
        if rgb > i32::MAX as u32 {
            return Err(VlcError::Generic(format!(
                "Invalid hexadecimal color {raw_token}"
            )));
        }
        colors.push(rgb as i32);
    }
    if colors.is_empty() {
        return Err(VlcError::Generic("No dithering palette specified".into()));
    }
    Ok(colors)
}

/// Precomputes the `TABLE_SIZE`-entry 5-bit-per-channel RGB nearest-palette lookup table.
pub fn build_lookup_table(palette: &[i32]) -> Vec<usize> {
    let mut lookup_table = vec![i32::MAX as usize; TABLE_SIZE];
    let color_mask: usize = (1 << COLOR_BITS) - 1;

    for (curr_color, entry) in lookup_table.iter_mut().enumerate() {
        let qr = ((curr_color >> (COLOR_BITS * 2)) & color_mask) as i32;
        let qg = ((curr_color >> COLOR_BITS) & color_mask) as i32;
        let qb = (curr_color & color_mask) as i32;
        let r = (qr << (8 - COLOR_BITS)) | (qr >> (2 * COLOR_BITS - 8));
        let g = (qg << (8 - COLOR_BITS)) | (qg >> (2 * COLOR_BITS - 8));
        let b = (qb << (8 - COLOR_BITS)) | (qb >> (2 * COLOR_BITS - 8));

        let mut best_dist = i32::MAX as u32;
        let mut best_idx = 0usize;
        for (palette_idx, &color) in palette.iter().enumerate() {
            let cr = (color >> 16) & 0xFF;
            let cg = (color >> 8) & 0xFF;
            let cb = color & 0xFF;
            let dr = r - cr;
            let dg = g - cg;
            let db = b - cb;
            let curr_dist = (dr * dr + dg * dg + db * db) as u32;
            if curr_dist < best_dist {
                best_dist = curr_dist;
                best_idx = palette_idx;
            }
        }
        *entry = best_idx;
    }

    lookup_table
}

/// Reads an `(r, g, b)` pixel from a `BGR24` plane (`read_bgr24` in `dither.c`).
#[inline]
pub fn read_bgr24(pic: &Picture, x: usize, y: usize) -> (i32, i32, i32) {
    let plane = &pic.planes[0];
    let index = y * plane.pitch + 3 * x;
    let b = plane.pixels[index] as i32;
    let g = plane.pixels[index + 1] as i32;
    let r = plane.pixels[index + 2] as i32;
    (r, g, b)
}

/// Writes an `(r, g, b)` pixel to a `BGR24` plane (`write_bgr24` in `dither.c`).
#[inline]
pub fn write_bgr24(pic: &mut Picture, x: usize, y: usize, r: i32, g: i32, b: i32) {
    let plane = &mut pic.planes[0];
    let index = y * plane.pitch + 3 * x;
    plane.pixels[index] = b as u8;
    plane.pixels[index + 1] = g as u8;
    plane.pixels[index + 2] = r as u8;
}

/// Reads an `(r, g, b)` pixel from an `RGB24` plane (`read_rgb24` in `dither.c`).
#[inline]
pub fn read_rgb24(pic: &Picture, x: usize, y: usize) -> (i32, i32, i32) {
    let plane = &pic.planes[0];
    let index = y * plane.pitch + 3 * x;
    let r = plane.pixels[index] as i32;
    let g = plane.pixels[index + 1] as i32;
    let b = plane.pixels[index + 2] as i32;
    (r, g, b)
}

/// Writes an `(r, g, b)` pixel to an `RGB24` plane (`write_rgb24` in `dither.c`).
#[inline]
pub fn write_rgb24(pic: &mut Picture, x: usize, y: usize, r: i32, g: i32, b: i32) {
    let plane = &mut pic.planes[0];
    let index = y * plane.pitch + 3 * x;
    plane.pixels[index] = r as u8;
    plane.pixels[index + 1] = g as u8;
    plane.pixels[index + 2] = b as u8;
}

/// Reads an `(r, g, b)` pixel from an `RGBA` plane, ignoring alpha (`read_rgba` in `dither.c`).
#[inline]
pub fn read_rgba(pic: &Picture, x: usize, y: usize) -> (i32, i32, i32) {
    let plane = &pic.planes[0];
    let index = y * plane.pitch + 4 * x;
    let r = plane.pixels[index] as i32;
    let g = plane.pixels[index + 1] as i32;
    let b = plane.pixels[index + 2] as i32;
    (r, g, b)
}

/// Writes an `(r, g, b)` pixel with `0xFF` alpha to an `RGBA` plane (`write_rgba` in `dither.c`).
#[inline]
pub fn write_rgba(pic: &mut Picture, x: usize, y: usize, r: i32, g: i32, b: i32) {
    let plane = &mut pic.planes[0];
    let index = y * plane.pitch + 4 * x;
    plane.pixels[index] = r as u8;
    plane.pixels[index + 1] = g as u8;
    plane.pixels[index + 2] = b as u8;
    plane.pixels[index + 3] = 0xFF;
}

/// Converts offset studio-swing `(y - 16, u - 128, v - 128)` to clamped 8-bit `(r, g, b)`.
#[inline]
pub fn rgb_from_yuv(y: i32, u: i32, v: i32) -> (i32, i32, i32) {
    let yf = y as f64;
    let uf = u as f64;
    let vf = v as f64;
    let r = (1.164 * yf + 1.596 * vf) as i32;
    let g = (1.164 * yf - 0.392 * uf - 0.813 * vf) as i32;
    let b = (1.164 * yf + 2.017 * uf) as i32;
    (r.clamp(0, 255), g.clamp(0, 255), b.clamp(0, 255))
}

/// Reads an `(r, g, b)` pixel from a planar `I420` YUV picture (`read_yuv` in `dither.c`).
#[inline]
pub fn read_yuv(pic: &Picture, x: usize, y: usize) -> (i32, i32, i32) {
    let y_val = pic.planes[0].pixels[y * pic.planes[0].pitch + x] as i32 - 16;
    let u_val = pic.planes[1].pixels[(y / 2) * pic.planes[1].pitch + (x / 2)] as i32 - 128;
    let v_val = pic.planes[2].pixels[(y / 2) * pic.planes[2].pitch + (x / 2)] as i32 - 128;
    rgb_from_yuv(y_val, u_val, v_val)
}

/// Converts 8-bit `(r, g, b)` to clamped studio-swing `(y, u, v)` (`yuv_from_rgb` in `dither.c`).
#[inline]
pub fn yuv_from_rgb(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let y = (0.257 * r + 0.504 * g + 0.098 * b + 16.0).clamp(16.0, 235.0);
    let u = (-0.148 * r - 0.291 * g + 0.439 * b + 128.0).clamp(16.0, 240.0);
    let v = (0.439 * r - 0.368 * g - 0.071 * b + 128.0).clamp(16.0, 240.0);
    (y, u, v)
}

/// Writes an `(r, g, b)` pixel to a planar `I420` YUV picture (`write_yuv` in `dither.c`).
#[inline]
pub fn write_yuv(pic: &mut Picture, x: usize, y: usize, r: i32, g: i32, b: i32) {
    let (y_val, u_val, v_val) = yuv_from_rgb(r as f64, g as f64, b as f64);
    let y_plane = &mut pic.planes[0];
    let y_idx = y * y_plane.pitch + x;
    y_plane.pixels[y_idx] = y_val as u8;
    if x % 2 == 0 && y % 2 == 0 {
        let u_plane = &mut pic.planes[1];
        let u_idx = (y / 2) * u_plane.pitch + (x / 2);
        u_plane.pixels[u_idx] = u_val as u8;
        let v_plane = &mut pic.planes[2];
        let v_idx = (y / 2) * v_plane.pitch + (x / 2);
        v_plane.pixels[v_idx] = v_val as u8;
    }
}

fn validate_picture_bounds(pic: &Picture, fmt: PixelFormat) -> VlcResult<()> {
    let vw = pic.format.visible_width as usize;
    let vh = pic.format.visible_height as usize;
    if vw == 0 || vh == 0 {
        return Ok(());
    }
    let x_end = (pic.format.x_offset as usize).saturating_add(vw);
    let y_end = (pic.format.y_offset as usize).saturating_add(vh);

    match fmt {
        PixelFormat::Bgr24 | PixelFormat::Rgb24 => {
            let plane = pic
                .planes
                .first()
                .ok_or_else(|| VlcError::InvalidArg("missing packed RGB plane".into()))?;
            let min_row_bytes = x_end.saturating_mul(3);
            if plane.pitch < min_row_bytes {
                return Err(VlcError::InvalidArg("plane pitch smaller than visible row".into()));
            }
            let needed = (y_end - 1)
                .saturating_mul(plane.pitch)
                .saturating_add(min_row_bytes);
            if plane.pixels.len() < needed {
                return Err(VlcError::InvalidArg("plane buffer too small".into()));
            }
        }
        PixelFormat::Rgba => {
            let plane = pic
                .planes
                .first()
                .ok_or_else(|| VlcError::InvalidArg("missing RGBA plane".into()))?;
            let min_row_bytes = x_end.saturating_mul(4);
            if plane.pitch < min_row_bytes {
                return Err(VlcError::InvalidArg("plane pitch smaller than visible row".into()));
            }
            let needed = (y_end - 1)
                .saturating_mul(plane.pitch)
                .saturating_add(min_row_bytes);
            if plane.pixels.len() < needed {
                return Err(VlcError::InvalidArg("plane buffer too small".into()));
            }
        }
        PixelFormat::YuvI420 => {
            if pic.planes.len() < 3 {
                return Err(VlcError::InvalidArg("missing I420 planes".into()));
            }
            let y_plane = &pic.planes[0];
            if y_plane.pitch < x_end {
                return Err(VlcError::InvalidArg("Y plane pitch too small".into()));
            }
            let y_needed = (y_end - 1).saturating_mul(y_plane.pitch).saturating_add(x_end);
            if y_plane.pixels.len() < y_needed {
                return Err(VlcError::InvalidArg("Y plane buffer too small".into()));
            }
            let cx_end = x_end.div_ceil(2);
            let cy_last = (y_end - 1) / 2;
            for plane in &pic.planes[1..3] {
                if plane.pitch < cx_end {
                    return Err(VlcError::InvalidArg("UV plane pitch too small".into()));
                }
                let uv_needed = cy_last.saturating_mul(plane.pitch).saturating_add(cx_end);
                if plane.pixels.len() < uv_needed {
                    return Err(VlcError::InvalidArg("UV plane buffer too small".into()));
                }
            }
        }
    }
    Ok(())
}

fn next_random_seed() -> i32 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x517C_C1B7_2722_0A95);
    let prev = RNG_COUNTER.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
    let mixed = (nanos ^ prev).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    ((mixed ^ (mixed >> 32)) & 0xFFFF_FFFF) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_palette_lookup_table() {
        assert_eq!(TABLE_SIZE, 32_768);
        assert_eq!(DITHER_MODES.len(), 5);
        assert_eq!(DITHER_DESCRIPTIONS.len(), 5);

        let palette = parse_palette(" #FFFFFF , #000000 ").expect("valid palette");
        assert_eq!(palette, vec![0x00FF_FFFF, 0x0000_0000]);
        assert!(parse_palette("#ZZZZZZ").is_err());

        let lut = build_lookup_table(&palette);
        assert_eq!(lut.len(), TABLE_SIZE);
        // (0, 0, 0) -> black (#000000, index 1); (31, 31, 31) -> white (#FFFFFF, index 0)
        assert_eq!(lut[0], 1);
        assert_eq!(lut[TABLE_SIZE - 1], 0);
    }

    #[test]
    fn open_rejects_invalid_chroma_and_mode() {
        let bad_chroma = DitherConfig::new(VideoFormat::new(VLC_CODEC_I420, 8, 8));
        assert!(DitherFilter::open(&bad_chroma).is_err());

        let mut bad_mode = DitherConfig::new(VideoFormat::new(VLC_CODEC_RGB24, 8, 8));
        bad_mode.dither_mode = "ordered-bayer".to_string();
        assert!(DitherFilter::open(&bad_mode).is_err());
    }

    #[test]
    fn euclidean_and_error_diffusion_quantize_to_palette() {
        let fmt = VideoFormat::new(VLC_CODEC_RGB24, 4, 3);
        let modes = [
            "euclidean-distance",
            "floyd-steinberg",
            "sierra-filter-lite",
            "jarvis-judice-ninke",
        ];

        for mode in modes {
            let mut cfg = DitherConfig::new(fmt);
            cfg.dither_mode = mode.to_string();
            cfg.palette = "#FFFFFF,#000000".to_string();
            let mut filter = DitherFilter::open(&cfg).expect("open filter");
            let mut pic = Picture::new(fmt).expect("alloc picture");

            // Fill with mid-gray gradient so error diffusion exercises both scan directions.
            for y in 0..3 {
                for x in 0..4 {
                    let v = 96 + (x as i32) * 20 + (y as i32) * 15;
                    write_rgb24(&mut pic, x, y, v, v, v);
                }
            }

            filter.filter(&mut pic).expect("filter picture");

            for y in 0..3 {
                for x in 0..4 {
                    let (r, g, b) = read_rgb24(&pic, x, y);
                    assert!(
                        (r == 0 && g == 0 && b == 0) || (r == 255 && g == 255 && b == 255),
                        "mode {mode} produced non-palette pixel ({r}, {g}, {b})"
                    );
                }
            }
        }
    }

    #[test]
    fn pixel_formats_bgr24_rgba_and_yuv_roundtrip() {
        let mut bgr_pic = Picture::new(VideoFormat::new(VLC_CODEC_BGR24, 2, 2)).unwrap();
        write_bgr24(&mut bgr_pic, 1, 1, 10, 20, 30);
        assert_eq!(read_bgr24(&bgr_pic, 1, 1), (10, 20, 30));
        assert_eq!(&bgr_pic.planes[0].pixels[9..12], &[30, 20, 10]);

        let mut rgba_pic = Picture::new(VideoFormat::new(VLC_CODEC_RGBA, 2, 1)).unwrap();
        write_rgba(&mut rgba_pic, 1, 0, 11, 22, 33);
        assert_eq!(read_rgba(&rgba_pic, 1, 0), (11, 22, 33));
        assert_eq!(rgba_pic.planes[0].pixels[7], 0xFF);

        let mut yuv_pic = Picture::new(VideoFormat::new(VLC_CODEC_I420, 2, 2)).unwrap();
        write_yuv(&mut yuv_pic, 0, 0, 200, 100, 50);
        let (r, g, b) = read_yuv(&yuv_pic, 0, 0);
        assert!((r - 200).abs() <= 4 && (g - 100).abs() <= 4 && (b - 50).abs() <= 4);
    }

    #[test]
    fn random_dither_with_seed_is_deterministic_and_within_palette() {
        let fmt = VideoFormat::new(VLC_CODEC_RGBA, 4, 2);
        let mut cfg = DitherConfig::new(fmt);
        cfg.dither_mode = "randomization".to_string();
        cfg.palette = "#FF0000,#00FF00,#0000FF".to_string();
        let filter = DitherFilter::open(&cfg).unwrap();

        let mut pic1 = Picture::new(fmt).unwrap();
        let mut pic2 = Picture::new(fmt).unwrap();
        for y in 0..2 {
            for x in 0..4 {
                write_rgba(&mut pic1, x, y, 120, 130, 90);
                write_rgba(&mut pic2, x, y, 120, 130, 90);
            }
        }

        filter.filter_random_with_seed(&mut pic1, 42);
        filter.filter_random_with_seed(&mut pic2, 42);
        assert_eq!(pic1, pic2);

        for y in 0..2 {
            for x in 0..4 {
                let rgb = read_rgba(&pic1, x, y);
                assert!(
                    rgb == (255, 0, 0) || rgb == (0, 255, 0) || rgb == (0, 0, 255),
                    "unexpected quantized color: {rgb:?}"
                );
            }
        }
    }
}
