//! Pure-Rust port of `videolan/vlc` `modules/video_filter/sharpen.c`.
//!
//! Upstream provenance:
//! - File: `modules/video_filter/sharpen.c`
//! - Copyright (C) 2003-2007 VLC authors and VideoLAN
//! - Authors: Jérémy DEMEULE, Jean-Baptiste Kempf
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements a 3x3 Laplacian-based sharpen video filter operating on the
//! luminance (`Y`) plane of 3-plane 8-bit YUV and 10-bit YUV 4:2:0 pictures
//! while copying chrominance (`U`, `V`) planes unchanged.

use std::sync::atomic::{AtomicI32, Ordering};

use crate::prelude::{VlcError, VlcFourcc, VlcResult, VlcValue};

/// Option label for sharpen strength.
pub const SIG_TEXT: &str = "Sharpen strength (0-2)";
/// Detailed help text for sharpen strength.
pub const SIG_LONGTEXT: &str = "Set the Sharpen strength, between 0 and 2. Defaults to 0.05.";
/// Module help string.
pub const SHARPEN_HELP: &str = "Augment contrast between contours.";
/// Module configuration prefix.
pub const FILTER_PREFIX: &str = "sharpen-";
/// Module description.
pub const FILTER_DESCRIPTION: &str = "Sharpen video filter";
/// Module short name.
pub const FILTER_SHORTNAME: &str = "Sharpen";
/// Module shortcut.
pub const FILTER_SHORTCUT: &str = "sharpen";
/// Option name (without prefix).
pub const SIGMA_OPTION: &str = "sigma";
/// Full variable name (`sharpen-sigma`).
pub const SIGMA_VAR: &str = "sharpen-sigma";
/// Filter option list (`ppsz_filter_options`).
pub const FILTER_OPTIONS: &[&str] = &[SIGMA_OPTION];

/// Default sharpen strength (`sigma`).
pub const DEFAULT_SIGMA: f32 = 0.05;
/// Minimum allowed sharpen strength (`sigma`).
pub const MIN_SIGMA: f32 = 0.0;
/// Maximum allowed sharpen strength (`sigma`).
pub const MAX_SIGMA: f32 = 2.0;
/// Fixed-point shift used for `sigma` (`1 << 20`).
pub const SIGMA_SCALE_SHIFT: u32 = 20;
/// Fixed-point scale factor (`1 << 20 = 1_048_576`).
pub const SIGMA_SCALE: i32 = 1 << SIGMA_SCALE_SHIFT;

/// Neighbor weight (`v1 = -1`) in the 3x3 sharpen kernel.
pub const KERNEL_V1: i32 = -1;
/// Center bit-shift (`v2 = 3`, i.e. `2^3 = 8`) in the 3x3 sharpen kernel.
pub const KERNEL_V2_SHIFT: u32 = 3;
/// 3x3 Laplacian sharpen convolution kernel.
pub const SHARPEN_KERNEL: [i32; 9] = [-1, -1, -1, -1, 8, -1, -1, -1, -1];

/// Plane index for Y (luma).
pub const Y_PLANE: usize = 0;
/// Plane index for U (Cb chroma).
pub const U_PLANE: usize = 1;
/// Plane index for V (Cr chroma).
pub const V_PLANE: usize = 2;

/// Maximum pixel sample value for 8-bit luma.
pub const MAXVAL_8BIT: i32 = 255;
/// Maximum pixel sample value for 10-bit luma.
pub const MAXVAL_10BIT: i32 = 1023;

/// `VLC_CODEC_I420`: Planar 4:2:0 YUV (`I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// `VLC_CODEC_YV12`: Planar 4:2:0 YVU (`YV12`).
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
/// `VLC_CODEC_J420`: Full-range planar 4:2:0 YUV (`J420`).
pub const VLC_CODEC_J420: VlcFourcc = VlcFourcc::from_bytes(*b"J420");
/// `VLC_CODEC_I420_10L`: Planar 10-bit little-endian 4:2:0 YUV (`I0AL`).
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
/// `VLC_CODEC_I420_10B`: Planar 10-bit big-endian 4:2:0 YUV (`I0AB`).
pub const VLC_CODEC_I420_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I0AB");
/// `VLC_CODEC_I422`: Planar 4:2:2 YUV (`I422`).
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
/// `VLC_CODEC_J422`: Full-range planar 4:2:2 YUV (`J422`).
pub const VLC_CODEC_J422: VlcFourcc = VlcFourcc::from_bytes(*b"J422");
/// `VLC_CODEC_I444`: Planar 4:4:4 YUV (`I444`).
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
/// `VLC_CODEC_J444`: Full-range planar 4:4:4 YUV (`J444`).
pub const VLC_CODEC_J444: VlcFourcc = VlcFourcc::from_bytes(*b"J444");
/// `VLC_CODEC_I411`: Planar 4:1:1 YUV (`I411`).
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
/// `VLC_CODEC_I410`: Planar 4:1:0 YUV (`I410`).
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
/// `VLC_CODEC_YVU9`: Planar 4:1:0 YVU (`YVU9`).
pub const VLC_CODEC_YVU9: VlcFourcc = VlcFourcc::from_bytes(*b"YVU9");

/// Minimal chroma descriptor matching `vlc_chroma_description_t` fields used by `sharpen.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    /// Number of planes (`plane_count`).
    pub plane_count: u8,
    /// Bytes per pixel sample (`pixel_size`).
    pub pixel_size: u8,
}

/// Returns the chroma descriptor for planar YUV formats recognized by the sharpen filter.
pub const fn vlc_fourcc_get_chroma_description(fourcc: VlcFourcc) -> Option<ChromaDescription> {
    match fourcc.0 {
        x if x == VLC_CODEC_I420.0
            || x == VLC_CODEC_YV12.0
            || x == VLC_CODEC_J420.0
            || x == VLC_CODEC_I422.0
            || x == VLC_CODEC_J422.0
            || x == VLC_CODEC_I444.0
            || x == VLC_CODEC_J444.0
            || x == VLC_CODEC_I411.0
            || x == VLC_CODEC_I410.0
            || x == VLC_CODEC_YVU9.0 =>
        {
            Some(ChromaDescription {
                plane_count: 3,
                pixel_size: 1,
            })
        }
        x if x == VLC_CODEC_I420_10L.0 || x == VLC_CODEC_I420_10B.0 => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 2,
        }),
        _ => None,
    }
}

/// Mirrors `IS_YUV_420_10BITS(fmt)` from `sharpen.c`.
pub const fn is_yuv_420_10bits(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_I420_10L.0 || chroma.0 == VLC_CODEC_I420_10B.0
}

/// Returns `true` if `chroma` is accepted by `Create()` in `sharpen.c`.
pub const fn is_supported_chroma(chroma: VlcFourcc) -> bool {
    match vlc_fourcc_get_chroma_description(chroma) {
        Some(desc) => {
            desc.plane_count == 3 && (desc.pixel_size == 1 || is_yuv_420_10bits(chroma))
        }
        None => false,
    }
}

/// Clips `sigma` to `[MIN_SIGMA, MAX_SIGMA]`, mapping `NaN` to `MIN_SIGMA`.
#[inline]
pub fn clip_sigma(sigma: f32) -> f32 {
    if sigma.is_nan() || sigma <= MIN_SIGMA {
        MIN_SIGMA
    } else if sigma >= MAX_SIGMA {
        MAX_SIGMA
    } else {
        sigma
    }
}

/// Converts a floating-point `sigma` in `[0.0, 2.0]` to Q12.20 fixed-point (`sigma * (1 << 20)`).
#[inline]
pub fn sigma_to_fixed(sigma: f32) -> i32 {
    (clip_sigma(sigma) * (SIGMA_SCALE as f32)) as i32
}

/// Converts a Q12.20 fixed-point `sigma` back to `f32`.
#[inline]
pub fn fixed_to_sigma(fixed: i32) -> f32 {
    (fixed as f32) / (SIGMA_SCALE as f32)
}

/// Video format subset required by the sharpen filter (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
}

impl VideoFormat {
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
        }
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    /// Allocates a zero-initialized plane buffer with matching `lines`/`pitch`.
    pub fn new(
        lines: usize,
        pitch: usize,
        visible_lines: usize,
        visible_pitch: usize,
    ) -> VlcResult<Self> {
        if visible_lines > lines || visible_pitch > pitch {
            return Err(VlcError::InvalidArg(
                "visible plane dimensions exceed allocated plane dimensions".into(),
            ));
        }
        let total = lines
            .checked_mul(pitch)
            .ok_or_else(|| VlcError::InvalidArg("plane byte size overflow".into()))?;
        Ok(Self {
            pixels: vec![0u8; total],
            lines,
            pitch,
            visible_lines,
            visible_pitch,
        })
    }

    /// Wraps an existing pixel buffer after validating plane geometry.
    pub fn from_pixels(
        pixels: Vec<u8>,
        lines: usize,
        pitch: usize,
        visible_lines: usize,
        visible_pitch: usize,
    ) -> VlcResult<Self> {
        let plane = Self {
            pixels,
            lines,
            pitch,
            visible_lines,
            visible_pitch,
        };
        plane.validate()?;
        Ok(plane)
    }

    /// Validates that `pixels` can hold all declared lines and pitches.
    pub fn validate(&self) -> VlcResult<()> {
        if self.visible_lines > self.lines || self.visible_pitch > self.pitch {
            return Err(VlcError::InvalidArg(
                "visible plane dimensions exceed plane storage dimensions".into(),
            ));
        }
        if self.visible_lines > 0 && self.visible_pitch > 0 {
            let last_row_off = (self.visible_lines - 1)
                .checked_mul(self.pitch)
                .ok_or_else(|| VlcError::InvalidArg("plane stride overflow".into()))?;
            let required = last_row_off
                .checked_add(self.visible_pitch)
                .ok_or_else(|| VlcError::InvalidArg("plane size overflow".into()))?;
            if self.pixels.len() < required {
                return Err(VlcError::InvalidArg(format!(
                    "plane buffer too small: need {required} bytes, got {}",
                    self.pixels.len()
                )));
            }
        }
        Ok(())
    }
}

/// Planar video frame (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Creates a `Picture` from explicit format and planes.
    pub fn from_planes(format: VideoFormat, planes: Vec<Plane>) -> VlcResult<Self> {
        for plane in &planes {
            plane.validate()?;
        }
        Ok(Self { format, planes })
    }

    /// Allocates a 3-plane picture for `I420`/`YV12`/`J420` or `I420_10L`/`I420_10B`
    /// (and other supported 3-plane YUV formats).
    pub fn new_planar(chroma: VlcFourcc, width: u32, height: u32) -> VlcResult<Self> {
        let desc = vlc_fourcc_get_chroma_description(chroma)
            .ok_or_else(|| VlcError::Unsupported(format!("unsupported chroma {chroma}")))?;
        let sample_bytes = desc.pixel_size as usize;
        let w = width as usize;
        let h = height as usize;

        let (cw, ch) = if chroma == VLC_CODEC_I422 || chroma == VLC_CODEC_J422 {
            (w.div_ceil(2), h)
        } else if chroma == VLC_CODEC_I444 || chroma == VLC_CODEC_J444 {
            (w, h)
        } else if chroma == VLC_CODEC_I411 {
            (w.div_ceil(4), h)
        } else if chroma == VLC_CODEC_I410 || chroma == VLC_CODEC_YVU9 {
            (w.div_ceil(4), h.div_ceil(4))
        } else {
            (w.div_ceil(2), h.div_ceil(2))
        };

        let y_pitch = w
            .checked_mul(sample_bytes)
            .ok_or_else(|| VlcError::InvalidArg("Y pitch overflow".into()))?;
        let c_pitch = cw
            .checked_mul(sample_bytes)
            .ok_or_else(|| VlcError::InvalidArg("chroma pitch overflow".into()))?;

        let y = Plane::new(h, y_pitch, h, y_pitch)?;
        let u = Plane::new(ch, c_pitch, ch, c_pitch)?;
        let v = Plane::new(ch, c_pitch, ch, c_pitch)?;

        Ok(Self {
            format: VideoFormat::new(chroma, width, height),
            planes: vec![y, u, v],
        })
    }
}

/// Copies visible pixels line-by-line from `src` to `dst`, matching `plane_CopyPixels`.
pub fn plane_copy_pixels(dst: &mut Plane, src: &Plane) -> VlcResult<()> {
    src.validate()?;
    dst.validate()?;
    let lines = src.visible_lines.min(dst.visible_lines);
    let pitch = src.visible_pitch.min(dst.visible_pitch);
    for i in 0..lines {
        let src_off = i * src.pitch;
        let dst_off = i * dst.pitch;
        dst.pixels[dst_off..dst_off + pitch].copy_from_slice(&src.pixels[src_off..src_off + pitch]);
    }
    Ok(())
}

/// Internal filter state (`filter_sys_t`).
#[derive(Debug)]
pub struct FilterSys {
    pub sigma: AtomicI32,
}

impl FilterSys {
    /// Creates `FilterSys` with fixed-point `sigma`.
    pub fn new(sigma: f32) -> Self {
        Self {
            sigma: AtomicI32::new(sigma_to_fixed(sigma)),
        }
    }
}

/// Pure-Rust representation of the VLC sharpen video filter (`filter_t` + `filter_sys_t`).
#[derive(Debug)]
pub struct SharpenFilter {
    pub fmt_in: VideoFormat,
    sys: FilterSys,
}

impl SharpenFilter {
    /// Allocates and initializes the sharpen filter (`Create` in `sharpen.c`).
    pub fn create(fmt_in: VideoFormat, initial_sigma: Option<f32>) -> VlcResult<Self> {
        if !is_supported_chroma(fmt_in.chroma) {
            return Err(VlcError::Unsupported(format!(
                "Unsupported chroma ({})",
                fmt_in.chroma
            )));
        }

        let sigma = initial_sigma.unwrap_or(DEFAULT_SIGMA);
        Ok(Self {
            fmt_in,
            sys: FilterSys::new(sigma),
        })
    }

    /// Initializes the sharpen filter from `config_ChainParse`-style `(option, value)` pairs.
    pub fn create_with_config(
        fmt_in: VideoFormat,
        options: &[(&str, VlcValue)],
    ) -> VlcResult<Self> {
        let mut sigma = DEFAULT_SIGMA;
        for (name, val) in options {
            let opt = name.strip_prefix(FILTER_PREFIX).unwrap_or(name);
            if opt == SIGMA_OPTION {
                match val {
                    VlcValue::Float(f) => sigma = *f,
                    VlcValue::Int(i) => sigma = *i as f32,
                    _ => return Err(VlcError::BadVar),
                }
            }
        }
        Self::create(fmt_in, Some(sigma))
    }

    /// Returns the current fixed-point `sigma` (`sigma * (1 << 20)`).
    #[inline]
    pub fn sigma_fixed(&self) -> i32 {
        self.sys.sigma.load(Ordering::Relaxed)
    }

    /// Returns the current floating-point `sigma`.
    #[inline]
    pub fn sigma(&self) -> f32 {
        fixed_to_sigma(self.sigma_fixed())
    }

    /// Variable update callback (`SharpenCallback` in `sharpen.c`).
    pub fn sharpen_callback(
        &self,
        _var_name: &str,
        _old_val: VlcValue,
        new_val: VlcValue,
    ) -> VlcResult<()> {
        let f_float = match new_val {
            VlcValue::Float(v) => v,
            _ => return Err(VlcError::BadVar),
        };
        self.sys
            .sigma
            .store(sigma_to_fixed(f_float), Ordering::Relaxed);
        Ok(())
    }

    /// Applies the sharpen filter to `pic`, writing into `outpic` (`Filter` in `sharpen.c`).
    pub fn filter(&self, pic: &Picture, outpic: &mut Picture) -> VlcResult<()> {
        if !is_supported_chroma(pic.format.chroma) {
            return Err(VlcError::Unsupported(format!(
                "Unsupported chroma ({})",
                pic.format.chroma
            )));
        }
        if pic.format.chroma != outpic.format.chroma {
            return Err(VlcError::InvalidArg(format!(
                "chroma mismatch: input {}, output {}",
                pic.format.chroma, outpic.format.chroma
            )));
        }
        if pic.planes.len() < 3 || outpic.planes.len() < 3 {
            return Err(VlcError::InvalidArg(
                "sharpen filter requires 3 YUV planes".into(),
            ));
        }

        let sigma = self.sys.sigma.load(Ordering::Relaxed);
        let src_y = &pic.planes[Y_PLANE];
        let out_y = &mut outpic.planes[Y_PLANE];

        src_y.validate()?;
        out_y.validate()?;
        if out_y.visible_lines < src_y.visible_lines || out_y.visible_pitch < src_y.visible_pitch {
            return Err(VlcError::InvalidArg(
                "output Y plane is smaller than input Y plane".into(),
            ));
        }

        if !is_yuv_420_10bits(pic.format.chroma) {
            sharpen_plane_with(src_y, out_y, sigma, MAXVAL_8BIT, 1, read_u8, write_u8)?;
        } else if pic.format.chroma == VLC_CODEC_I420_10B {
            sharpen_plane_with(
                src_y,
                out_y,
                sigma,
                MAXVAL_10BIT,
                2,
                read_u16_be,
                write_u16_be,
            )?;
        } else {
            sharpen_plane_with(
                src_y,
                out_y,
                sigma,
                MAXVAL_10BIT,
                2,
                read_u16_le,
                write_u16_le,
            )?;
        }

        plane_copy_pixels(&mut outpic.planes[U_PLANE], &pic.planes[U_PLANE])?;
        plane_copy_pixels(&mut outpic.planes[V_PLANE], &pic.planes[V_PLANE])?;

        Ok(())
    }

    /// Convenience wrapper that allocates a matching output `Picture` and filters `pic` into it.
    pub fn filter_picture(&self, pic: &Picture) -> VlcResult<Picture> {
        let mut outpic = Picture::new_planar(
            pic.format.chroma,
            pic.format.width,
            pic.format.height,
        )?;
        self.filter(pic, &mut outpic)?;
        Ok(outpic)
    }

    /// Tears down the filter (`Destroy` in `sharpen.c`).
    pub fn destroy(self) {}
}

#[inline]
fn read_u8(row: &[u8], idx: usize) -> i32 {
    row[idx] as i32
}

#[inline]
fn write_u8(row: &mut [u8], idx: usize, val: i32) {
    row[idx] = val as u8;
}

#[inline]
fn read_u16_le(row: &[u8], idx: usize) -> i32 {
    let off = idx * 2;
    u16::from_le_bytes([row[off], row[off + 1]]) as i32
}

#[inline]
fn write_u16_le(row: &mut [u8], idx: usize, val: i32) {
    let off = idx * 2;
    let bytes = (val as u16).to_le_bytes();
    row[off] = bytes[0];
    row[off + 1] = bytes[1];
}

#[inline]
fn read_u16_be(row: &[u8], idx: usize) -> i32 {
    let off = idx * 2;
    u16::from_be_bytes([row[off], row[off + 1]]) as i32
}

#[inline]
fn write_u16_be(row: &mut [u8], idx: usize, val: i32) {
    let off = idx * 2;
    let bytes = (val as u16).to_be_bytes();
    row[off] = bytes[0];
    row[off + 1] = bytes[1];
}

/// Shared `SHARPEN_FRAME(maxval, data_t)` kernel parameterized over element width and endianness.
fn sharpen_plane_with(
    src: &Plane,
    out: &mut Plane,
    sigma: i32,
    maxval: i32,
    data_sz: usize,
    read_sample: fn(&[u8], usize) -> i32,
    write_sample: fn(&mut [u8], usize, i32),
) -> VlcResult<()> {
    debug_assert!(maxval >= 0);
    if src.visible_pitch % data_sz != 0 || src.pitch % data_sz != 0 || out.pitch % data_sz != 0 {
        return Err(VlcError::InvalidArg(
            "plane pitch/visible_pitch must be aligned to sample byte size".into(),
        ));
    }

    let visible_lines = src.visible_lines;
    let visible_pixels = src.visible_pitch / data_sz;
    if visible_lines == 0 || visible_pixels == 0 {
        return Ok(());
    }

    let copy_bytes = visible_pixels * data_sz;
    out.pixels[..copy_bytes].copy_from_slice(&src.pixels[..copy_bytes]);

    if visible_lines == 1 {
        return Ok(());
    }

    for i in 1..(visible_lines - 1) {
        let src_prev = &src.pixels[(i - 1) * src.pitch..];
        let src_curr = &src.pixels[i * src.pitch..];
        let src_next = &src.pixels[(i + 1) * src.pitch..];
        let out_curr = &mut out.pixels[i * out.pitch..];

        // Copy left border pixel.
        out_curr[..data_sz].copy_from_slice(&src_curr[..data_sz]);

        for j in 1..(visible_pixels.saturating_sub(1)) {
            let pix = (read_sample(src_prev, j - 1) * KERNEL_V1)
                + (read_sample(src_prev, j) * KERNEL_V1)
                + (read_sample(src_prev, j + 1) * KERNEL_V1)
                + (read_sample(src_curr, j - 1) * KERNEL_V1)
                + (read_sample(src_curr, j) << KERNEL_V2_SHIFT)
                + (read_sample(src_curr, j + 1) * KERNEL_V1)
                + (read_sample(src_next, j - 1) * KERNEL_V1)
                + (read_sample(src_next, j) * KERNEL_V1)
                + (read_sample(src_next, j + 1) * KERNEL_V1);

            let delta = (((pix.clamp(-maxval, maxval) as i64) * (sigma as i64))
                >> SIGMA_SCALE_SHIFT) as i32;
            let sharpened = (read_sample(src_curr, j) + delta).clamp(0, maxval);
            write_sample(out_curr, j, sharpened);
        }

        // Copy right border pixel.
        if visible_pixels > 1 {
            let last_off = (visible_pixels - 1) * data_sz;
            out_curr[last_off..last_off + data_sz]
                .copy_from_slice(&src_curr[last_off..last_off + data_sz]);
        }
    }

    let last_src_off = (visible_lines - 1) * src.pitch;
    let last_out_off = (visible_lines - 1) * out.pitch;
    out.pixels[last_out_off..last_out_off + copy_bytes]
        .copy_from_slice(&src.pixels[last_src_off..last_src_off + copy_bytes]);

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chroma_support_and_create() {
        assert!(is_supported_chroma(VLC_CODEC_I420));
        assert!(is_supported_chroma(VLC_CODEC_I420_10L));
        assert!(is_supported_chroma(VLC_CODEC_I420_10B));
        assert!(!is_supported_chroma(VlcFourcc::from_bytes(*b"RGBA")));

        let filter = SharpenFilter::create(VideoFormat::new(VLC_CODEC_I420, 16, 16), None)
            .expect("I420 should be supported");
        assert_eq!(filter.sigma_fixed(), sigma_to_fixed(DEFAULT_SIGMA));

        let err = SharpenFilter::create(
            VideoFormat::new(VlcFourcc::from_bytes(*b"RGBA"), 16, 16),
            None,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn test_sigma_callback_clamping_and_validation() {
        let filter = SharpenFilter::create_with_config(
            VideoFormat::new(VLC_CODEC_I420, 8, 8),
            &[(SIGMA_VAR, VlcValue::Float(0.5))],
        )
        .unwrap();
        assert_eq!(filter.sigma_fixed(), SIGMA_SCALE / 2);

        filter
            .sharpen_callback(SIGMA_VAR, VlcValue::Void, VlcValue::Float(-1.5))
            .unwrap();
        assert_eq!(filter.sigma_fixed(), 0);

        filter
            .sharpen_callback(SIGMA_VAR, VlcValue::Void, VlcValue::Float(3.5))
            .unwrap();
        assert_eq!(filter.sigma_fixed(), 2 * SIGMA_SCALE);

        filter
            .sharpen_callback(SIGMA_VAR, VlcValue::Void, VlcValue::Float(f32::NAN))
            .unwrap();
        assert_eq!(filter.sigma_fixed(), 0);

        let err = filter
            .sharpen_callback(SIGMA_VAR, VlcValue::Void, VlcValue::String("bad".into()))
            .unwrap_err();
        assert_eq!(err, VlcError::BadVar);
    }

    #[test]
    fn test_sharpen_8bit_identity_and_contrast() {
        let mut src = Picture::new_planar(VLC_CODEC_I420, 4, 4).unwrap();
        #[rustfmt::skip]
        let y_data: Vec<u8> = vec![
            100, 100, 100, 100,
            100, 120, 100, 100,
            100, 100,  80, 100,
            100, 100, 100, 100,
        ];
        src.planes[Y_PLANE].pixels = y_data.clone();
        src.planes[U_PLANE].pixels = vec![42, 43, 44, 45];
        src.planes[V_PLANE].pixels = vec![84, 85, 86, 87];

        // Sigma = 0.0 -> identity output.
        let filter = SharpenFilter::create(src.format, Some(0.0)).unwrap();
        let out_id = filter.filter_picture(&src).unwrap();
        assert_eq!(out_id.planes[Y_PLANE].pixels, y_data);
        assert_eq!(out_id.planes[U_PLANE].pixels, src.planes[U_PLANE].pixels);
        assert_eq!(out_id.planes[V_PLANE].pixels, src.planes[V_PLANE].pixels);

        // Sigma = 1.0 -> sharpened interior pixels, untouched border pixels, verbatim chroma.
        filter
            .sharpen_callback(SIGMA_VAR, VlcValue::Void, VlcValue::Float(1.0))
            .unwrap();
        let out_sharp = filter.filter_picture(&src).unwrap();
        assert_eq!(&out_sharp.planes[Y_PLANE].pixels[0..4], &[100, 100, 100, 100]);
        assert_eq!(&out_sharp.planes[Y_PLANE].pixels[12..16], &[100, 100, 100, 100]);
        // At (1, 1): 8*120 - (7*100 + 80) = 960 - 780 = 180; 120 + 180 = 300 -> clamped to 255.
        assert_eq!(out_sharp.planes[Y_PLANE].pixels[5], 255);
        // At (2, 2): 8*80 - (7*100 + 120) = 640 - 820 = -180; 80 - 180 = -100 -> clamped to 0.
        assert_eq!(out_sharp.planes[Y_PLANE].pixels[10], 0);
        assert_eq!(out_sharp.planes[U_PLANE].pixels, src.planes[U_PLANE].pixels);
        assert_eq!(out_sharp.planes[V_PLANE].pixels, src.planes[V_PLANE].pixels);
    }

    #[test]
    fn test_sharpen_10bit_le_and_be() {
        for &(chroma, to_bytes, from_bytes) in &[
            (
                VLC_CODEC_I420_10L,
                u16::to_le_bytes as fn(u16) -> [u8; 2],
                u16::from_le_bytes as fn([u8; 2]) -> u16,
            ),
            (
                VLC_CODEC_I420_10B,
                u16::to_be_bytes as fn(u16) -> [u8; 2],
                u16::from_be_bytes as fn([u8; 2]) -> u16,
            ),
        ] {
            let mut src = Picture::new_planar(chroma, 4, 4).unwrap();
            let samples: [u16; 16] = [
                500, 500, 500, 500,
                500, 560, 500, 500,
                500, 500, 500, 500,
                500, 500, 500, 500,
            ];
            let mut bytes = Vec::with_capacity(32);
            for s in samples {
                bytes.extend_from_slice(&to_bytes(s));
            }
            src.planes[Y_PLANE].pixels = bytes;

            let filter = SharpenFilter::create(src.format, Some(0.5)).unwrap();
            let out = filter.filter_picture(&src).unwrap();

            // At (1, 1): pix = 8*560 - 8*500 = 480; delta = (480 * (1<<19)) >> 20 = 240; 560 + 240 = 800.
            let y_out = &out.planes[Y_PLANE].pixels;
            let center = from_bytes([y_out[5 * 2], y_out[5 * 2 + 1]]);
            assert_eq!(center, 800);
            // Border stays 500.
            let border = from_bytes([y_out[0], y_out[1]]);
            assert_eq!(border, 500);
        }
    }

    #[test]
    fn test_degenerate_dimensions_safe() {
        for (w, h) in [(0, 0), (1, 1), (2, 2), (4, 1), (1, 4)] {
            let src = Picture::new_planar(VLC_CODEC_I420, w, h).unwrap();
            let filter = SharpenFilter::create(src.format, Some(1.0)).unwrap();
            let out = filter.filter_picture(&src).unwrap();
            assert_eq!(out.planes[Y_PLANE].pixels, src.planes[Y_PLANE].pixels);
        }
    }
}
