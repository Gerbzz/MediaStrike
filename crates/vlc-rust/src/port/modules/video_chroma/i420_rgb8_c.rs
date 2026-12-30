//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/i420_rgb8.c`
//! (along with its companion conversion constants and 8 bpp dithering macros
//! from `modules/video_chroma/i420_rgb.h` and `modules/video_chroma/i420_rgb_c.h`).
//!
//! Upstream provenance:
//! - File: `modules/video_chroma/i420_rgb8.c`
//! - Copyright (C) 2000 VLC authors and VideoLAN
//! - Authors: Samuel Hocevar <sam@zoy.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later.

use crate::prelude::*;

/// Number of entries in the 8 bpp RGB palette / colormap (`CMAP_RGB2_SIZE`).
pub const CMAP_RGB2_SIZE: usize = 256;

/// Size of the YUV -> 8 bpp palette lookup table (`PALETTE_TABLE_SIZE`).
pub const PALETTE_TABLE_SIZE: usize = 2176;

/// Fixed-point shift used by YUV-to-RGB conversion coefficients (`SHIFT`).
pub const YUV_SHIFT: i32 = 20;

/// Fixed-point YUV-to-RGB matrix coefficients from `i420_rgb_c.h`.
pub const U_GREEN_COEF: i32 = (-0.391_f64 * ((1 << YUV_SHIFT) as f64) / 1.164_f64) as i32;
pub const U_BLUE_COEF: i32 = (2.018_f64 * ((1 << YUV_SHIFT) as f64) / 1.164_f64) as i32;
pub const V_RED_COEF: i32 = (1.596_f64 * ((1 << YUV_SHIFT) as f64) / 1.164_f64) as i32;
pub const V_GREEN_COEF: i32 = (-0.813_f64 * ((1 << YUV_SHIFT) as f64) / 1.164_f64) as i32;

/// 4x4 ordered dithering matrix for luminance (Y), rows 0..4 (`dither10`..`dither13`).
pub const DITHER10: [i32; 4] = [0x0, 0x8, 0x2, 0xa];
pub const DITHER11: [i32; 4] = [0xc, 0x4, 0xe, 0x6];
pub const DITHER12: [i32; 4] = [0x3, 0xb, 0x1, 0x9];
pub const DITHER13: [i32; 4] = [0xf, 0x7, 0xd, 0x5];

/// 4x4 ordered dithering matrix for chrominance (U/V), rows 0..4 (`dither20`..`dither23`).
pub const DITHER20: [i32; 4] = [0x0, 0x10, 0x4, 0x14];
pub const DITHER21: [i32; 4] = [0x18, 0x8, 0x1c, 0xc];
pub const DITHER22: [i32; 4] = [0x6, 0x16, 0x2, 0x12];
pub const DITHER23: [i32; 4] = [0x1e, 0xe, 0x1a, 0xa];

/// Standard FourCCs handled by the I420 -> RGB8 chroma converter.
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_RGB233: VlcFourcc = VlcFourcc::from_bytes(*b"R233");
pub const VLC_CODEC_RGB332: VlcFourcc = VlcFourcc::from_bytes(*b"R332");
pub const VLC_CODEC_BGR233: VlcFourcc = VlcFourcc::from_bytes(*b"B233");

/// Vertical scaling direction computed by [`set_offset`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum VerticalScale {
    /// Target height is smaller than source height (`-1`).
    Downscale = -1,
    /// Target height equals source height (`0`).
    #[default]
    None = 0,
    /// Target height is larger than source height (`1`).
    Upscale = 1,
}

impl VerticalScale {
    /// Converts from the C integer indicator (`-1`, `0`, `1`).
    pub const fn from_i32(v: i32) -> Self {
        if v < 0 {
            Self::Downscale
        } else if v > 0 {
            Self::Upscale
        } else {
            Self::None
        }
    }

    /// Returns the C integer representation (`-1`, `0`, `1`).
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Video elementary format geometry (`video_format_t` subset used by `i420_rgb8.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

impl VideoFormat {
    /// Effective width covered by the filter (`i_x_offset + i_visible_width`).
    pub const fn effective_width(&self) -> usize {
        self.x_offset as usize + self.visible_width as usize
    }

    /// Effective height covered by the filter (`i_y_offset + i_visible_height`).
    pub const fn effective_height(&self) -> usize {
        self.y_offset as usize + self.visible_height as usize
    }
}

/// Single planar image buffer (`plane_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
}

impl PicturePlane {
    /// Creates a tightly packed plane of `pitch * lines` zeroed bytes.
    pub fn new(pitch: usize, visible_pitch: usize, lines: usize) -> Self {
        Self {
            pixels: vec![0; pitch.saturating_mul(lines)],
            pitch,
            visible_pitch,
        }
    }
}

/// Multi-plane picture (`picture_t`). For I420: plane 0 = Y, plane 1 = U, plane 2 = V.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Picture {
    pub planes: Vec<PicturePlane>,
}

/// Private state for the I420 -> 8 bpp RGB filter (`filter_sys_t`).
#[derive(Debug, Clone)]
pub struct I420Rgb8Sys {
    /// Pre-calculated YUV -> 8 bpp palette lookup table (`p_base` / `p_rgb8`).
    pub base_lookup: Vec<u8>,
    /// Interleaved Y and U/V horizontal scaling offsets (`p_offset`).
    pub offset: Vec<i32>,
    /// 16-bit red palette entries (`p_rgb_r`).
    pub rgb_r: [u16; CMAP_RGB2_SIZE],
    /// 16-bit green palette entries (`p_rgb_g`).
    pub rgb_g: [u16; CMAP_RGB2_SIZE],
    /// 16-bit blue palette entries (`p_rgb_b`).
    pub rgb_b: [u16; CMAP_RGB2_SIZE],
}

impl Default for I420Rgb8Sys {
    fn default() -> Self {
        let mut sys = Self {
            base_lookup: vec![0; PALETTE_TABLE_SIZE],
            offset: Vec::new(),
            rgb_r: [0; CMAP_RGB2_SIZE],
            rgb_g: [0; CMAP_RGB2_SIZE],
            rgb_b: [0; CMAP_RGB2_SIZE],
        };
        sys.init_default_palette();
        sys
    }
}

impl I420Rgb8Sys {
    /// Allocates filter state for an output width `out_width` and builds the 8 bpp palette.
    pub fn new(out_width: usize) -> Self {
        let mut sys = Self {
            base_lookup: vec![0; PALETTE_TABLE_SIZE],
            offset: Vec::with_capacity(out_width.saturating_mul(2)),
            rgb_r: [0; CMAP_RGB2_SIZE],
            rgb_g: [0; CMAP_RGB2_SIZE],
            rgb_b: [0; CMAP_RGB2_SIZE],
        };
        sys.init_default_palette();
        sys
    }

    /// Populates `base_lookup` and the 16-bit RGB colormap (`Set8bppPalette` from `i420_rgb.c`).
    pub fn init_default_palette(&mut self) {
        if self.base_lookup.len() < PALETTE_TABLE_SIZE {
            self.base_lookup.resize(PALETTE_TABLE_SIZE, 0);
        } else {
            self.base_lookup.fill(0);
        }

        let mut allocated = [false; PALETTE_TABLE_SIZE];
        let mut i = 0usize;
        let mut j = 0usize;

        // Calculate intersection of the YUV box and the RGB cube.
        let mut y = 0i32;
        while y <= 256 {
            let mut u = 0i32;
            while u <= 256 {
                let mut v = 0i32;
                while v <= 256 {
                    let r = y + ((V_RED_COEF * (v - 128)) >> YUV_SHIFT);
                    let g = y + ((U_GREEN_COEF * (u - 128) + V_GREEN_COEF * (v - 128)) >> YUV_SHIFT);
                    let b = y + ((U_BLUE_COEF * (u - 128)) >> YUV_SHIFT);

                    if (0..=0xff).contains(&r) && (0..=0xff).contains(&g) && (0..=0xff).contains(&b) {
                        if j < CMAP_RGB2_SIZE {
                            self.rgb_r[j] = ((r.clamp(0, 255)) << 8) as u16;
                            self.rgb_g[j] = ((g.clamp(0, 255)) << 8) as u16;
                            self.rgb_b[j] = ((b.clamp(0, 255)) << 8) as u16;
                            allocated[i] = true;
                            self.base_lookup[i] = j as u8;
                            j += 1;
                        } else {
                            allocated[i] = false;
                            self.base_lookup[i] = 0;
                        }
                    } else {
                        allocated[i] = false;
                        self.base_lookup[i] = 0;
                    }
                    i += 1;
                    v += 32;
                }
                u += 32;
            }
            y += 16;
            i += 128 - 81;
        }

        // Map out-of-gamut YUV points to the nearest allocated in-gamut color.
        let mut i = 0usize;
        let mut y = 0i32;
        while y <= 256 {
            let mut u = 0i32;
            while u <= 256 {
                let mut v = 0i32;
                while v <= 256 {
                    if !allocated[i] && y != 0 {
                        let mut mindist = 100_000_000i32;
                        let mut u2 = 0i32;
                        while u2 <= 256 {
                            let mut v2 = 0i32;
                            while v2 <= 256 {
                                let idx = (((y >> 4) << 7) + (u2 >> 5) * 9 + (v2 >> 5)) as usize;
                                let dist = (u - u2) * (u - u2) + (v - v2) * (v - v2);

                                if idx < PALETTE_TABLE_SIZE && allocated[idx] && dist < mindist {
                                    self.base_lookup[i] = self.base_lookup[idx];
                                    mindist = dist;
                                }

                                if idx >= 128 {
                                    let prev_idx = idx - 128;
                                    if allocated[prev_idx] && dist + 128 < mindist {
                                        self.base_lookup[i] = self.base_lookup[prev_idx];
                                        mindist = dist + 128;
                                    }
                                }

                                v2 += 32;
                            }
                            u2 += 32;
                        }
                    }
                    v += 32;
                    i += 1;
                }
                u += 32;
            }
            y += 16;
            i += 128 - 81;
        }
    }
}

/// Filter descriptor (`filter_t`) for [`i420_rgb8`].
#[derive(Debug, Clone, Default)]
pub struct I420Rgb8Filter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub sys: I420Rgb8Sys,
}

impl I420Rgb8Filter {
    /// Creates a new filter instance configured for `fmt_in` -> `fmt_out`.
    pub fn new(fmt_in: VideoFormat, fmt_out: VideoFormat) -> Self {
        let out_width = fmt_out.width.max(fmt_out.effective_width() as u32) as usize;
        Self {
            fmt_in,
            fmt_out,
            sys: I420Rgb8Sys::new(out_width),
        }
    }
}

/// Builds an interleaved Y and U/V horizontal offset array and determines
/// horizontal and vertical scaling flags (`SetOffset` in `modules/video_chroma/i420_rgb8.c`).
///
/// Returns `(b_hscale, vscale)`. When `b_hscale` is `true`, `offset` contains
/// `2 * pic_width` entries: `[y_step_0, uv_step_0, y_step_1, uv_step_1, ...]`.
pub fn set_offset(
    width: usize,
    height: usize,
    pic_width: usize,
    pic_height: usize,
    offset: &mut Vec<i32>,
) -> (bool, VerticalScale) {
    offset.clear();

    let i_width = width as i32;
    let i_pic_width = pic_width as i32;
    let b_hscale: bool;

    if i_pic_width - i_width == 0 {
        // No horizontal scaling: YUV conversion is done directly to picture.
        b_hscale = false;
    } else if i_pic_width - i_width > 0 {
        // Prepare scaling array for horizontal extension.
        b_hscale = true;
        let mut i_dummy = 0i32;
        let mut i_scale_count = i_pic_width;
        for _ in 0..width {
            loop {
                i_scale_count -= i_width;
                if i_scale_count <= 0 {
                    break;
                }
                offset.push(0);
                offset.push(0);
            }
            offset.push(1);
            offset.push(i_dummy);
            i_dummy = 1 - i_dummy;
            i_scale_count += i_pic_width;
        }
    } else {
        // Prepare scaling array for horizontal reduction.
        b_hscale = true;
        let mut i_remainder = 0i32;
        let mut i_scale_count = i_width;
        for _ in 0..pic_width {
            let mut i_jump = 1i32;
            loop {
                i_scale_count -= i_pic_width;
                if i_scale_count <= 0 {
                    break;
                }
                i_jump += 1;
            }
            offset.push(i_jump);
            i_jump += i_remainder;
            offset.push(i_jump >> 1);
            i_remainder = i_jump & 1;
            i_scale_count += i_width;
        }
    }

    let i_height = height as i32;
    let i_pic_height = pic_height as i32;
    let vscale = if i_pic_height - i_height == 0 {
        VerticalScale::None
    } else if i_pic_height - i_height > 0 {
        VerticalScale::Upscale
    } else {
        VerticalScale::Downscale
    };

    (b_hscale, vscale)
}

#[inline]
fn sample_plane(plane: &[u8], idx: isize) -> u8 {
    if idx < 0 {
        0
    } else {
        plane.get(idx as usize).copied().unwrap_or(0)
    }
}

#[inline]
fn write_pixel(plane: &mut [u8], idx: isize, val: u8) {
    if idx >= 0 {
        if let Some(slot) = plane.get_mut(idx as usize) {
            *slot = val;
        }
    }
}

#[inline]
fn lookup_dithered_pixel(lookup: &[u8], y: u8, u: u8, v: u8, d1: i32, d2: i32) -> u8 {
    let idx = (((y as i32 + d1) >> 4) << 7)
        + ((u as i32 + d2) >> 5) * 9
        + ((v as i32 + d2) >> 5);
    if idx < 0 {
        0
    } else {
        lookup.get(idx as usize).copied().unwrap_or(0)
    }
}

/// Converts 4 horizontal YUV 4:2:0 pixels to 8 bpp dithered RGB without horizontal scaling
/// (`CONVERT_4YUV_PIXEL(420)` in `i420_rgb.h`).
#[inline]
#[allow(clippy::too_many_arguments)]
fn convert_4yuv_pixel(
    lookup: &[u8],
    y_plane: &[u8],
    u_plane: &[u8],
    v_plane: &[u8],
    pic_plane: &mut [u8],
    y_idx: &mut isize,
    u_idx: &mut isize,
    v_idx: &mut isize,
    pic_idx: &mut isize,
    real_y: usize,
) {
    let p0 = lookup_dithered_pixel(
        lookup,
        sample_plane(y_plane, *y_idx),
        sample_plane(u_plane, *u_idx),
        sample_plane(v_plane, *v_idx),
        DITHER10[real_y],
        DITHER20[real_y],
    );
    *y_idx += 1;
    write_pixel(pic_plane, *pic_idx, p0);
    *pic_idx += 1;

    let p1 = lookup_dithered_pixel(
        lookup,
        sample_plane(y_plane, *y_idx),
        sample_plane(u_plane, *u_idx),
        sample_plane(v_plane, *v_idx),
        DITHER11[real_y],
        DITHER21[real_y],
    );
    *y_idx += 1;
    *u_idx += 1;
    *v_idx += 1;
    write_pixel(pic_plane, *pic_idx, p1);
    *pic_idx += 1;

    let p2 = lookup_dithered_pixel(
        lookup,
        sample_plane(y_plane, *y_idx),
        sample_plane(u_plane, *u_idx),
        sample_plane(v_plane, *v_idx),
        DITHER12[real_y],
        DITHER22[real_y],
    );
    *y_idx += 1;
    write_pixel(pic_plane, *pic_idx, p2);
    *pic_idx += 1;

    let p3 = lookup_dithered_pixel(
        lookup,
        sample_plane(y_plane, *y_idx),
        sample_plane(u_plane, *u_idx),
        sample_plane(v_plane, *v_idx),
        DITHER13[real_y],
        DITHER23[real_y],
    );
    *y_idx += 1;
    *u_idx += 1;
    *v_idx += 1;
    write_pixel(pic_plane, *pic_idx, p3);
    *pic_idx += 1;
}

/// Converts 4 horizontal YUV 4:2:0 pixels to 8 bpp dithered RGB with horizontal scaling
/// (`CONVERT_4YUV_PIXEL_SCALE(420)` in `i420_rgb.h`).
#[inline]
#[allow(clippy::too_many_arguments)]
fn convert_4yuv_pixel_scale(
    lookup: &[u8],
    offset: &[i32],
    offset_idx: &mut usize,
    y_plane: &[u8],
    u_plane: &[u8],
    v_plane: &[u8],
    pic_plane: &mut [u8],
    y_idx: &mut isize,
    u_idx: &mut isize,
    v_idx: &mut isize,
    pic_idx: &mut isize,
    real_y: usize,
) {
    let d1 = [DITHER10[real_y], DITHER11[real_y], DITHER12[real_y], DITHER13[real_y]];
    let d2 = [DITHER20[real_y], DITHER21[real_y], DITHER22[real_y], DITHER23[real_y]];

    for k in 0..4 {
        let px = lookup_dithered_pixel(
            lookup,
            sample_plane(y_plane, *y_idx),
            sample_plane(u_plane, *u_idx),
            sample_plane(v_plane, *v_idx),
            d1[k],
            d2[k],
        );
        write_pixel(pic_plane, *pic_idx, px);
        *pic_idx += 1;

        let y_step = offset.get(*offset_idx).copied().unwrap_or(0) as isize;
        *offset_idx += 1;
        let uv_step = offset.get(*offset_idx).copied().unwrap_or(0) as isize;
        *offset_idx += 1;

        *y_idx += y_step;
        *u_idx += uv_step;
        *v_idx += uv_step;
    }
}

/// Renders and horizontally scales a single scanline (`SCALE_WIDTH_DITHER(420)` in `i420_rgb.h`).
#[allow(clippy::too_many_arguments)]
fn scale_width_dither_420(
    b_hscale: bool,
    in_total_width: usize,
    out_total_width: usize,
    right_margin: isize,
    lookup: &[u8],
    offset: &[i32],
    y_plane: &[u8],
    u_plane: &[u8],
    v_plane: &[u8],
    pic_plane: &mut [u8],
    y_idx: &mut isize,
    u_idx: &mut isize,
    v_idx: &mut isize,
    pic_idx: &mut isize,
    real_y: &mut usize,
) {
    if b_hscale {
        let mut offset_idx = 0usize;
        for _ in 0..(out_total_width / 16) {
            for _ in 0..4 {
                convert_4yuv_pixel_scale(
                    lookup,
                    offset,
                    &mut offset_idx,
                    y_plane,
                    u_plane,
                    v_plane,
                    pic_plane,
                    y_idx,
                    u_idx,
                    v_idx,
                    pic_idx,
                    *real_y,
                );
            }
        }
    } else {
        for _ in 0..(in_total_width / 16) {
            for _ in 0..4 {
                convert_4yuv_pixel(
                    lookup,
                    y_plane,
                    u_plane,
                    v_plane,
                    pic_plane,
                    y_idx,
                    u_idx,
                    v_idx,
                    pic_idx,
                    *real_y,
                );
            }
        }
    }

    *pic_idx += right_margin;
    *real_y = (*real_y + 1) & 0x3;
}

/// Converts a YUV 4:2:0 picture (`p_src`) to an 8 bpp dithered RGB picture (`p_dest`)
/// (`I420_RGB8` in `modules/video_chroma/i420_rgb8.c`).
pub fn i420_rgb8(
    filter: &mut I420Rgb8Filter,
    src: &Picture,
    dest: &mut Picture,
) -> VlcResult<()> {
    if src.planes.len() < 3 {
        return Err(VlcError::InvalidArg(
            "source picture must contain Y, U, and V planes".to_owned(),
        ));
    }
    if dest.planes.is_empty() {
        return Err(VlcError::InvalidArg(
            "destination picture must contain at least one plane".to_owned(),
        ));
    }
    if filter.sys.base_lookup.len() < PALETTE_TABLE_SIZE {
        return Err(VlcError::InvalidArg(
            "lookup table must contain at least PALETTE_TABLE_SIZE bytes".to_owned(),
        ));
    }

    let in_total_width = filter.fmt_in.effective_width();
    let in_total_height = filter.fmt_in.effective_height();
    let out_total_width = filter.fmt_out.effective_width();
    let out_total_height = filter.fmt_out.effective_height();
    let chroma_width = (in_total_width / 2) as isize;

    let (b_hscale, vscale) = set_offset(
        in_total_width,
        in_total_height,
        out_total_width,
        out_total_height,
        &mut filter.sys.offset,
    );

    let y_plane = &src.planes[0].pixels;
    let u_plane = &src.planes[1].pixels;
    let v_plane = &src.planes[2].pixels;

    let source_margin: isize = src.planes[0].pitch as isize
        - src.planes[0].visible_pitch as isize
        - filter.fmt_in.x_offset as isize;
    let source_margin_c: isize = src.planes[1].pitch as isize
        - src.planes[1].visible_pitch as isize
        - (filter.fmt_in.x_offset as isize / 2);

    let right_margin: isize =
        dest.planes[0].pitch as isize - dest.planes[0].visible_pitch as isize;
    let pic_plane = &mut dest.planes[0].pixels;

    let mut y_idx: isize = 0;
    let mut u_idx: isize = 0;
    let mut v_idx: isize = 0;
    let mut pic_idx: isize = 0;
    let mut real_y: usize = 0;

    let mut i_scale_count: i32 = if vscale == VerticalScale::Upscale {
        out_total_height as i32
    } else {
        in_total_height as i32
    };

    let mut i_y: usize = 0;
    while i_y < in_total_height {
        // Horizontal scaling & 4x4 ordered dithering.
        scale_width_dither_420(
            b_hscale,
            in_total_width,
            out_total_width,
            right_margin,
            &filter.sys.base_lookup,
            &filter.sys.offset,
            y_plane,
            u_plane,
            v_plane,
            pic_plane,
            &mut y_idx,
            &mut u_idx,
            &mut v_idx,
            &mut pic_idx,
            &mut real_y,
        );

        // SCALE_HEIGHT_DITHER(420): rewind 4:2:0 U/V on even rows.
        if (i_y & 0x1) == 0 {
            u_idx -= chroma_width;
            v_idx -= chroma_width;
        }

        match vscale {
            VerticalScale::Downscale => {
                loop {
                    i_scale_count -= out_total_height as i32;
                    if i_scale_count <= 0 {
                        break;
                    }
                    y_idx += in_total_width as isize;
                    i_y += 1;
                    if (i_y & 0x1) != 0 {
                        u_idx += chroma_width;
                        v_idx += chroma_width;
                    }
                }
                i_scale_count += in_total_height as i32;
            }
            VerticalScale::Upscale => {
                loop {
                    i_scale_count -= in_total_height as i32;
                    if i_scale_count <= 0 {
                        break;
                    }
                    y_idx -= in_total_width as isize;
                    u_idx -= chroma_width;
                    v_idx -= chroma_width;
                    scale_width_dither_420(
                        b_hscale,
                        in_total_width,
                        out_total_width,
                        right_margin,
                        &filter.sys.base_lookup,
                        &filter.sys.offset,
                        y_plane,
                        u_plane,
                        v_plane,
                        pic_plane,
                        &mut y_idx,
                        &mut u_idx,
                        &mut v_idx,
                        &mut pic_idx,
                        &mut real_y,
                    );
                }
                i_scale_count += out_total_height as i32;
            }
            VerticalScale::None => {}
        }

        i_y += 1;
    }

    // Upstream trailing source margin advancement at the end of I420_RGB8.
    let _ = y_idx + source_margin;
    if (i_y % 2) != 0 {
        let _ = u_idx + source_margin_c;
        let _ = v_idx + source_margin_c;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_i420_picture(width: usize, height: usize, y_val: u8, u_val: u8, v_val: u8) -> Picture {
        let y_plane = PicturePlane {
            pixels: vec![y_val; width * height],
            pitch: width,
            visible_pitch: width,
        };
        let cw = width / 2;
        let ch = height / 2;
        let u_plane = PicturePlane {
            pixels: vec![u_val; cw * ch],
            pitch: cw,
            visible_pitch: cw,
        };
        let v_plane = PicturePlane {
            pixels: vec![v_val; cw * ch],
            pitch: cw,
            visible_pitch: cw,
        };
        Picture {
            planes: vec![y_plane, u_plane, v_plane],
        }
    }

    #[test]
    fn set_offset_handles_identity_and_vertical_modes() {
        let mut offset = vec![42, 99];

        let (hscale, vscale) = set_offset(32, 16, 32, 16, &mut offset);
        assert!(!hscale);
        assert_eq!(vscale, VerticalScale::None);
        assert!(offset.is_empty());

        let (hscale, vscale) = set_offset(32, 16, 32, 32, &mut offset);
        assert!(!hscale);
        assert_eq!(vscale, VerticalScale::Upscale);

        let (hscale, vscale) = set_offset(32, 32, 32, 16, &mut offset);
        assert!(!hscale);
        assert_eq!(vscale, VerticalScale::Downscale);
    }

    #[test]
    fn set_offset_computes_horizontal_upscale_and_downscale_steps() {
        let mut offset = Vec::new();

        // 2x horizontal upscale: 16 -> 32
        let (hscale, vscale) = set_offset(16, 8, 32, 8, &mut offset);
        assert!(hscale);
        assert_eq!(vscale, VerticalScale::None);
        assert_eq!(offset.len(), 32 * 2);
        let y_sum: i32 = offset.iter().step_by(2).sum();
        let uv_sum: i32 = offset.iter().skip(1).step_by(2).sum();
        assert_eq!(y_sum, 16);
        assert_eq!(uv_sum, 8);

        // 2x horizontal downscale: 32 -> 16
        let (hscale, vscale) = set_offset(32, 8, 16, 8, &mut offset);
        assert!(hscale);
        assert_eq!(vscale, VerticalScale::None);
        assert_eq!(offset.len(), 16 * 2);
        let y_sum: i32 = offset.iter().step_by(2).sum();
        let uv_sum: i32 = offset.iter().skip(1).step_by(2).sum();
        assert_eq!(y_sum, 32);
        assert_eq!(uv_sum, 16);
    }

    #[test]
    fn palette_and_dither_matrices_match_upstream_bounds() {
        for row in [DITHER10, DITHER11, DITHER12, DITHER13] {
            assert!(row.iter().all(|&d| (0..=0x0f).contains(&d)));
        }
        for row in [DITHER20, DITHER21, DITHER22, DITHER23] {
            assert!(row.iter().all(|&d| (0..=0x1e).contains(&d)));
        }

        let sys = I420Rgb8Sys::new(16);
        assert_eq!(sys.base_lookup.len(), PALETTE_TABLE_SIZE);
        let black_idx = lookup_dithered_pixel(&sys.base_lookup, 0, 128, 128, 0, 0);
        let white_idx = lookup_dithered_pixel(&sys.base_lookup, 255, 128, 128, 0, 0);
        assert_ne!(black_idx, white_idx);
        assert!(sys.rgb_r[white_idx as usize] > sys.rgb_r[black_idx as usize]);
    }

    #[test]
    fn i420_rgb8_converts_unscaled_frame_and_validates_inputs() {
        let fmt = VideoFormat {
            chroma: VLC_CODEC_I420,
            width: 16,
            height: 4,
            x_offset: 0,
            y_offset: 0,
            visible_width: 16,
            visible_height: 4,
        };
        let mut filter = I420Rgb8Filter::new(fmt, fmt);

        let src_dark = make_i420_picture(16, 4, 16, 128, 128);
        let src_bright = make_i420_picture(16, 4, 240, 128, 128);
        let mut dest_dark = Picture {
            planes: vec![PicturePlane::new(16, 16, 4)],
        };
        let mut dest_bright = Picture {
            planes: vec![PicturePlane::new(16, 16, 4)],
        };

        i420_rgb8(&mut filter, &src_dark, &mut dest_dark).unwrap();
        i420_rgb8(&mut filter, &src_bright, &mut dest_bright).unwrap();
        assert_ne!(dest_dark.planes[0].pixels, dest_bright.planes[0].pixels);

        let bad_src = Picture::default();
        let err = i420_rgb8(&mut filter, &bad_src, &mut dest_dark).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn i420_rgb8_handles_horizontal_and_vertical_scaling() {
        let fmt_small = VideoFormat {
            chroma: VLC_CODEC_I420,
            width: 16,
            height: 4,
            x_offset: 0,
            y_offset: 0,
            visible_width: 16,
            visible_height: 4,
        };
        let fmt_large = VideoFormat {
            chroma: VLC_CODEC_RGB332,
            width: 32,
            height: 8,
            x_offset: 0,
            y_offset: 0,
            visible_width: 32,
            visible_height: 8,
        };

        let mut up_filter = I420Rgb8Filter::new(fmt_small, fmt_large);
        let src_small = make_i420_picture(16, 4, 200, 128, 128);
        let mut dest_large = Picture {
            planes: vec![PicturePlane::new(32, 32, 8)],
        };
        i420_rgb8(&mut up_filter, &src_small, &mut dest_large).unwrap();
        assert!(dest_large.planes[0].pixels.iter().any(|&px| px != 0));

        let mut down_filter = I420Rgb8Filter::new(fmt_large, fmt_small);
        let src_large = make_i420_picture(32, 8, 200, 128, 128);
        let mut dest_small = Picture {
            planes: vec![PicturePlane::new(16, 16, 4)],
        };
        i420_rgb8(&mut down_filter, &src_large, &mut dest_small).unwrap();
        assert!(dest_small.planes[0].pixels.iter().any(|&px| px != 0));
    }
}
