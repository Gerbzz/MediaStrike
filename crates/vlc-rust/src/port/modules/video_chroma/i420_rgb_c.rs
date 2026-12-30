//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/i420_rgb.c`
//! (and supporting constants/structures from `i420_rgb.h` / `i420_rgb_c.h`).
//!
//! Copyright (C) 2000, 2001, 2004, 2008 VLC authors and VideoLAN
//! Authors: Sam Hocevar <sam@zoy.org>, Damien Fouilleul <damienf@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License as published by the Free
//! Software Foundation; either version 2.1 of the License, or (at your option)
//! any later version.

use crate::prelude::*;

/// Number of entries in RGB palette/colormap (`CMAP_RGB2_SIZE`).
pub const CMAP_RGB2_SIZE: usize = 256;

/// Margins and offsets in YUV-to-RGB conversion lookup tables (`i420_rgb_c.h`).
pub const RED_MARGIN: usize = 178;
pub const GREEN_MARGIN: usize = 135;
pub const BLUE_MARGIN: usize = 224;
pub const RED_OFFSET: usize = 1501;
pub const GREEN_OFFSET: usize = 135;
pub const BLUE_OFFSET: usize = 818;
pub const RGB_TABLE_SIZE: usize = 1935;

pub const GRAY_MARGIN: usize = 384;
pub const GRAY_TABLE_SIZE: usize = 1024;

/// YUV -> 8bpp palette lookup table size (`PALETTE_TABLE_SIZE`).
pub const PALETTE_TABLE_SIZE: usize = 2176;

/// Fixed-point shift and coefficients for YUV-to-RGB conversions (`i420_rgb_c.h`).
pub const SHIFT: i32 = 20;
pub const U_GREEN_COEF: i32 = (-0.391_f64 * ((1 << 20) as f64) / 1.164_f64) as i32;
pub const U_BLUE_COEF: i32 = (2.018_f64 * ((1 << 20) as f64) / 1.164_f64) as i32;
pub const V_RED_COEF: i32 = (1.596_f64 * ((1 << 20) as f64) / 1.164_f64) as i32;
pub const V_GREEN_COEF: i32 = (-0.813_f64 * ((1 << 20) as f64) / 1.164_f64) as i32;

/// Input planar YUV 4:2:0 fourccs supported by `i420_rgb`.
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");

/// Output 8-bit RGB fourccs.
pub const VLC_CODEC_RGB233: VlcFourcc = VlcFourcc::from_bytes(*b"RGB8");
pub const VLC_CODEC_RGB332: VlcFourcc = VlcFourcc::from_bytes(*b"R332");
pub const VLC_CODEC_BGR233: VlcFourcc = VlcFourcc::from_bytes(*b"B233");

/// Output 16-bit / 15-bit RGB fourccs.
pub const VLC_CODEC_RGB565BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB16");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_BGR565BE: VlcFourcc = VlcFourcc::from_bytes(*b"BB16");
pub const VLC_CODEC_BGR565LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL16");
pub const VLC_CODEC_RGB555BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB15");
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_BGR555BE: VlcFourcc = VlcFourcc::from_bytes(*b"BB15");
pub const VLC_CODEC_BGR555LE: VlcFourcc = VlcFourcc::from_bytes(*b"BL15");

#[cfg(target_endian = "big")]
pub const VLC_CODEC_RGB565: VlcFourcc = VLC_CODEC_RGB565BE;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_RGB565: VlcFourcc = VLC_CODEC_RGB565LE;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_BGR565: VlcFourcc = VLC_CODEC_BGR565BE;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_BGR565: VlcFourcc = VLC_CODEC_BGR565LE;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_RGB555: VlcFourcc = VLC_CODEC_RGB555BE;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_RGB555: VlcFourcc = VLC_CODEC_RGB555LE;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_BGR555: VlcFourcc = VLC_CODEC_BGR555BE;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_BGR555: VlcFourcc = VLC_CODEC_BGR555LE;

/// Output 24-bit and 32-bit packed RGB/XRGB fourccs.
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");

/// Common output chromas supported by both Plain and SSE2 builds.
pub const OUT_CHROMAS_COMMON: [VlcFourcc; 6] = [
    VLC_CODEC_RGB565,
    VLC_CODEC_RGB555,
    VLC_CODEC_XRGB,
    VLC_CODEC_RGBX,
    VLC_CODEC_BGRX,
    VLC_CODEC_XBGR,
];

/// Full output chromas supported by the Plain C build.
pub const OUT_CHROMAS_PLAIN: [VlcFourcc; 11] = [
    VLC_CODEC_RGB565,
    VLC_CODEC_RGB555,
    VLC_CODEC_XRGB,
    VLC_CODEC_RGBX,
    VLC_CODEC_BGRX,
    VLC_CODEC_XBGR,
    VLC_CODEC_RGB233,
    VLC_CODEC_RGB332,
    VLC_CODEC_BGR233,
    VLC_CODEC_BGR565,
    VLC_CODEC_BGR555,
];

/// Module build variant matching `#ifdef PLUGIN_PLAIN` vs `#ifdef PLUGIN_SSE2`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum I420RgbBackend {
    Plain,
    Sse2,
}

impl I420RgbBackend {
    /// Module capability score (`set_callback_video_converter`).
    pub const fn priority(self) -> i32 {
        match self {
            Self::Plain => 80,
            Self::Sse2 => 120,
        }
    }

    /// Chroma probe conversion cost (`COST`).
    pub const fn cost(self) -> f32 {
        match self {
            Self::Plain => 1.0,
            Self::Sse2 => 0.75,
        }
    }

    /// Equivalent to `vlc_CPU_capable()`.
    pub fn is_cpu_capable(self) -> bool {
        match self {
            Self::Plain => true,
            #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
            Self::Sse2 => std::arch::is_x86_feature_detected!("sse2"),
            #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
            Self::Sse2 => false,
        }
    }
}

/// Entry emitted by `probe_chroma` (`vlc_chroma_conv_vec`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ChromaConvEntry {
    pub cost: f32,
    pub in_chroma: VlcFourcc,
    pub out_chroma: VlcFourcc,
}

/// Populates chroma conversion probe entries (`ProbeChroma`).
pub fn probe_chroma(backend: I420RgbBackend, vec: &mut Vec<ChromaConvEntry>) {
    let cost = backend.cost();
    let out_list: &[VlcFourcc] = match backend {
        I420RgbBackend::Plain => &OUT_CHROMAS_PLAIN,
        I420RgbBackend::Sse2 => &OUT_CHROMAS_COMMON,
    };

    for &in_chroma in &[VLC_CODEC_YV12, VLC_CODEC_I420] {
        for &out_chroma in out_list {
            vec.push(ChromaConvEntry {
                cost,
                in_chroma,
                out_chroma,
            });
        }
    }
}

/// Selected conversion callback (`p_filter->ops`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum I420RgbOp {
    // Plain C ops
    I420Rgb8,
    I420Rgb16,
    I420Rgb32,
    // SSE2 ops
    I420R5G5B5,
    I420R5G6B5,
    I420A8R8G8B8,
    I420R8G8B8A8,
    I420B8G8R8A8,
    I420A8B8G8R8,
}

/// Video picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftTop,
    RightTop,
    LeftBottom,
    RightBottom,
}

/// Minimal `video_format_t` subset inspected by `i420_rgb`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub orientation: VideoOrientation,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc(0),
            width: 0,
            height: 0,
            orientation: VideoOrientation::TopLeft,
        }
    }
}

/// Bit-shift parameters used by `RGB2PIXEL`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RgbShifts {
    pub lrshift: u32,
    pub lgshift: u32,
    pub lbshift: u32,
    pub rrshift: u32,
    pub rgshift: u32,
    pub rbshift: u32,
}

/// Assembles 8-bit RGB components into a packed pixel value (`RGB2PIXEL`).
#[inline]
pub const fn rgb2pixel(r: u32, g: u32, b: u32, shifts: RgbShifts) -> u32 {
    ((r >> shifts.rrshift) << shifts.lrshift)
        | ((g >> shifts.rgshift) << shifts.lgshift)
        | ((b >> shifts.rbshift) << shifts.lbshift)
}

/// Computes left/right bit shifts for a given output RGB chroma (`SetYUV` switch).
pub fn compute_rgb_shifts(chroma: VlcFourcc) -> VlcResult<RgbShifts> {
    let mut s = RgbShifts::default();
    if chroma == VLC_CODEC_XRGB || chroma == VLC_CODEC_RGB24 {
        s.lrshift = 16;
        s.lgshift = 8;
        s.lbshift = 0;
    } else if chroma == VLC_CODEC_XBGR || chroma == VLC_CODEC_BGR24 {
        s.lbshift = 16;
        s.lgshift = 8;
        s.lrshift = 0;
    } else if chroma == VLC_CODEC_RGBX {
        s.lrshift = 24;
        s.lgshift = 16;
        s.lbshift = 8;
    } else if chroma == VLC_CODEC_BGRX {
        s.lbshift = 24;
        s.lgshift = 16;
        s.lrshift = 8;
    } else if chroma == VLC_CODEC_RGB565BE || chroma == VLC_CODEC_RGB565LE {
        s.lrshift = 11;
        s.lgshift = 6;
        s.lbshift = 0;
        s.rrshift = 3;
        s.rgshift = 2;
        s.rbshift = 3;
    } else if chroma == VLC_CODEC_BGR565BE || chroma == VLC_CODEC_BGR565LE {
        s.lbshift = 11;
        s.lgshift = 6;
        s.lrshift = 0;
        s.rbshift = 3;
        s.rgshift = 2;
        s.rrshift = 3;
    } else if chroma == VLC_CODEC_RGB555BE || chroma == VLC_CODEC_RGB555LE {
        s.lrshift = 10;
        s.lgshift = 5;
        s.lbshift = 0;
        s.rrshift = 3;
        s.rgshift = 3;
        s.rbshift = 3;
    } else if chroma == VLC_CODEC_BGR555BE || chroma == VLC_CODEC_BGR555LE {
        s.lbshift = 10;
        s.lgshift = 5;
        s.lrshift = 0;
        s.rbshift = 3;
        s.rgshift = 3;
        s.rrshift = 3;
    } else if chroma == VLC_CODEC_RGB233 {
        s.lrshift = 6;
        s.lgshift = 3;
        s.lbshift = 0;
        s.rrshift = 6;
        s.rgshift = 5;
        s.rbshift = 5;
    } else if chroma == VLC_CODEC_BGR233 {
        s.lbshift = 6;
        s.lgshift = 3;
        s.lrshift = 0;
        s.rbshift = 6;
        s.rgshift = 5;
        s.rrshift = 5;
    } else if chroma == VLC_CODEC_RGB332 {
        s.lrshift = 5;
        s.lgshift = 2;
        s.lbshift = 0;
        s.rrshift = 5;
        s.rgshift = 5;
        s.rbshift = 6;
    } else {
        return Err(VlcError::Unsupported(format!(
            "unsupported RGB chroma for SetYUV: {chroma}"
        )));
    }
    Ok(s)
}

/// Typed lookup table replacing `p_base` / `p_rgb8` / `p_rgb16` / `p_rgb32`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum RgbTable {
    #[default]
    None,
    /// Sized to `PALETTE_TABLE_SIZE.max(RGB_TABLE_SIZE)` (2176) so 8bpp palette
    /// indexing (`y` up to 256 -> max index 2128) is strictly bounds-safe.
    Rgb8(Vec<u8>),
    Rgb16(Vec<u16>),
    Rgb32(Vec<u32>),
}

/// Filter private state (`filter_sys_t` from `i420_rgb.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterSys {
    pub buffer: Vec<u8>,
    pub bytespp: u8,
    pub offset: Vec<i32>,
    pub table: RgbTable,
    pub rgb_r: [u16; CMAP_RGB2_SIZE],
    pub rgb_g: [u16; CMAP_RGB2_SIZE],
    pub rgb_b: [u16; CMAP_RGB2_SIZE],
}

impl FilterSys {
    /// Grows the intermediate line conversion buffer (`AllocateOrGrow`).
    pub fn allocate_or_grow(&mut self, width: u32, bytespp: u8) -> VlcResult<()> {
        if bytespp == 0 {
            return Err(VlcError::InvalidArg("bytespp must be non-zero".into()));
        }
        let max_width = (u32::MAX / u32::from(bytespp)) as usize;
        if (width as usize) > max_width {
            return Err(VlcError::NoMem);
        }
        let required = (width as usize)
            .checked_mul(bytespp as usize)
            .ok_or(VlcError::NoMem)?;
        if self.buffer.len() < required {
            self.buffer.resize(required, 0);
        }
        Ok(())
    }
}

/// Rust representation of the VLC `filter_t` instance for `i420_rgb`.
#[derive(Debug, Clone)]
pub struct I420RgbFilter {
    pub backend: I420RgbBackend,
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub ops: Option<I420RgbOp>,
    pub sys: Option<FilterSys>,
    pub last_error: Option<String>,
}

impl I420RgbFilter {
    pub fn new(backend: I420RgbBackend, fmt_in: VideoFormat, fmt_out: VideoFormat) -> Self {
        Self {
            backend,
            fmt_in,
            fmt_out,
            ops: None,
            sys: None,
            last_error: None,
        }
    }

    /// Allocates and initializes the chroma conversion state (`Activate`).
    pub fn activate(&mut self) -> VlcResult<()> {
        if !self.backend.is_cpu_capable() {
            return Err(VlcError::Unsupported(
                "CPU does not support selected i420_rgb backend".into(),
            ));
        }
        if (self.fmt_out.width & 1) != 0 || (self.fmt_out.height & 1) != 0 {
            return Err(VlcError::InvalidArg(
                "output width and height must be even".into(),
            ));
        }
        if self.fmt_in.orientation != self.fmt_out.orientation {
            return Err(VlcError::InvalidArg(
                "input and output video orientations must match".into(),
            ));
        }

        if self.fmt_in.chroma != VLC_CODEC_YV12 && self.fmt_in.chroma != VLC_CODEC_I420 {
            return Err(VlcError::Unsupported(format!(
                "unsupported input chroma: {}",
                self.fmt_in.chroma
            )));
        }

        let out_chroma = self.fmt_out.chroma;
        let op = select_op(self.backend, out_chroma)?;
        let bytespp = bytes_per_pixel(self.backend, out_chroma)?;

        let offset_len = (self.fmt_out.width as usize)
            .checked_mul(if bytespp == 1 { 2 } else { 1 })
            .ok_or(VlcError::NoMem)?;

        let table = match self.backend {
            I420RgbBackend::Plain => match bytespp {
                1 => RgbTable::Rgb8(vec![0u8; PALETTE_TABLE_SIZE.max(RGB_TABLE_SIZE)]),
                2 => RgbTable::Rgb16(vec![0u16; RGB_TABLE_SIZE]),
                4 => RgbTable::Rgb32(vec![0u32; RGB_TABLE_SIZE]),
                _ => return Err(VlcError::Generic("unexpected bytespp".into())),
            },
            I420RgbBackend::Sse2 => RgbTable::None,
        };

        self.ops = Some(op);
        self.sys = Some(FilterSys {
            buffer: Vec::new(),
            bytespp,
            offset: vec![0i32; offset_len],
            table,
            rgb_r: [0u16; CMAP_RGB2_SIZE],
            rgb_g: [0u16; CMAP_RGB2_SIZE],
            rgb_b: [0u16; CMAP_RGB2_SIZE],
        });

        if self.backend == I420RgbBackend::Plain {
            self.set_yuv()?;
        }

        Ok(())
    }

    /// Frees the chroma conversion state (`Deactivate`).
    pub fn deactivate(&mut self) {
        self.sys = None;
        self.ops = None;
    }

    /// Computes RGB lookup tables (`SetYUV`).
    pub fn set_yuv(&mut self) -> VlcResult<()> {
        let out_chroma = self.fmt_out.chroma;
        let shifts = compute_rgb_shifts(out_chroma)?;

        if out_chroma == VLC_CODEC_RGB233
            || out_chroma == VLC_CODEC_RGB332
            || out_chroma == VLC_CODEC_BGR233
        {
            self.set_8bpp_palette();
            return Ok(());
        }

        let sys = self
            .sys
            .as_mut()
            .ok_or_else(|| VlcError::Generic("filter sys not initialized".into()))?;

        if is_packed_rgb1615(out_chroma) {
            let RgbTable::Rgb16(ref mut tbl) = sys.table else {
                return Err(VlcError::Generic("expected Rgb16 lookup table".into()));
            };
            let max_r = rgb2pixel(255, 0, 0, shifts) as u16;
            let max_g = rgb2pixel(0, 255, 0, shifts) as u16;
            let max_b = rgb2pixel(0, 0, 255, shifts) as u16;
            for i in 0..RED_MARGIN {
                tbl[RED_OFFSET - RED_MARGIN + i] = 0;
                tbl[RED_OFFSET + 256 + i] = max_r;
            }
            for i in 0..GREEN_MARGIN {
                tbl[GREEN_OFFSET - GREEN_MARGIN + i] = 0;
                tbl[GREEN_OFFSET + 256 + i] = max_g;
            }
            for i in 0..BLUE_MARGIN {
                tbl[BLUE_OFFSET - BLUE_MARGIN + i] = 0;
                tbl[BLUE_OFFSET + BLUE_MARGIN + i] = max_b;
            }
            for i in 0..256 {
                let c = i as u32;
                tbl[RED_OFFSET + i] = rgb2pixel(c, 0, 0, shifts) as u16;
                tbl[GREEN_OFFSET + i] = rgb2pixel(0, c, 0, shifts) as u16;
                tbl[BLUE_OFFSET + i] = rgb2pixel(0, 0, c, shifts) as u16;
            }
        } else if is_packed_rgbx(out_chroma)
            || out_chroma == VLC_CODEC_RGB24
            || out_chroma == VLC_CODEC_BGR24
        {
            let RgbTable::Rgb32(ref mut tbl) = sys.table else {
                return Err(VlcError::Generic("expected Rgb32 lookup table".into()));
            };
            let max_r = rgb2pixel(255, 0, 0, shifts);
            let max_g = rgb2pixel(0, 255, 0, shifts);
            let max_b = rgb2pixel(0, 0, 255, shifts);
            for i in 0..RED_MARGIN {
                tbl[RED_OFFSET - RED_MARGIN + i] = 0;
                tbl[RED_OFFSET + 256 + i] = max_r;
            }
            for i in 0..GREEN_MARGIN {
                tbl[GREEN_OFFSET - GREEN_MARGIN + i] = 0;
                tbl[GREEN_OFFSET + 256 + i] = max_g;
            }
            for i in 0..BLUE_MARGIN {
                tbl[BLUE_OFFSET - BLUE_MARGIN + i] = 0;
                tbl[BLUE_OFFSET + BLUE_MARGIN + i] = max_b;
            }
            for i in 0..256 {
                let c = i as u32;
                tbl[RED_OFFSET + i] = rgb2pixel(c, 0, 0, shifts);
                tbl[GREEN_OFFSET + i] = rgb2pixel(0, c, 0, shifts);
                tbl[BLUE_OFFSET + i] = rgb2pixel(0, 0, c, shifts);
            }
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported output chroma in SetYUV: {out_chroma}"
            )));
        }

        Ok(())
    }

    /// Computes the 8-bpp YUV->palette lookup table and RGB colormap (`Set8bppPalette`).
    pub fn set_8bpp_palette(&mut self) {
        #[inline]
        fn clip_shift(x: i32) -> u16 {
            (x.clamp(0, 255) as u16) << 8
        }

        let Some(sys) = self.sys.as_mut() else {
            return;
        };
        let RgbTable::Rgb8(ref mut p_rgb8) = sys.table else {
            return;
        };

        let mut p_lookup = [0u8; PALETTE_TABLE_SIZE];
        let mut i: usize = 0;
        let mut j: usize = 0;

        // Calculate intersection of the YUV box and the RGB cube.
        let mut y: i32 = 0;
        while y <= 256 {
            let mut u: i32 = 0;
            while u <= 256 {
                let mut v: i32 = 0;
                while v <= 256 {
                    let r = y + ((V_RED_COEF * (v - 128)) >> SHIFT);
                    let g = y + ((U_GREEN_COEF * (u - 128) + V_GREEN_COEF * (v - 128)) >> SHIFT);
                    let b = y + ((U_BLUE_COEF * (u - 128)) >> SHIFT);

                    if (0..=0xff).contains(&r)
                        && (0..=0xff).contains(&g)
                        && (0..=0xff).contains(&b)
                    {
                        if j == CMAP_RGB2_SIZE {
                            self.last_error = Some("no colors left in palette".into());
                            break;
                        }

                        sys.rgb_r[j] = clip_shift(r);
                        sys.rgb_g[j] = clip_shift(g);
                        sys.rgb_b[j] = clip_shift(b);

                        p_lookup[i] = 1;
                        p_rgb8[i] = j as u8;
                        i += 1;
                        j += 1;
                    } else {
                        p_lookup[i] = 0;
                        p_rgb8[i] = 0;
                        i += 1;
                    }

                    v += 32;
                }
                u += 32;
            }
            y += 16;
            i += 128 - 81;
        }

        // Map colors outside the RGB cube to the nearest allocated palette entry.
        i = 0;
        y = 0;
        while y <= 256 {
            let mut u: i32 = 0;
            while u <= 256 {
                let mut v: i32 = 0;
                while v <= 256 {
                    if p_lookup[i] == 0 && y != 0 {
                        let mut mindist: i32 = 100_000_000;
                        let mut u2: i32 = 0;
                        while u2 <= 256 {
                            let mut v2: i32 = 0;
                            while v2 <= 256 {
                                let idx = (((y as usize) >> 4) << 7)
                                    + ((u2 as usize) >> 5) * 9
                                    + ((v2 as usize) >> 5);
                                let dist = (u - u2) * (u - u2) + (v - v2) * (v - v2);

                                if p_lookup[idx] != 0 && dist < mindist {
                                    p_rgb8[i] = p_rgb8[idx];
                                    mindist = dist;
                                }

                                let idx_prev = idx - 128;
                                if p_lookup[idx_prev] != 0 && dist + 128 < mindist {
                                    p_rgb8[i] = p_rgb8[idx_prev];
                                    mindist = dist + 128;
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

#[inline]
fn is_packed_rgb16(chroma: VlcFourcc) -> bool {
    chroma == VLC_CODEC_RGB565BE
        || chroma == VLC_CODEC_RGB565LE
        || chroma == VLC_CODEC_BGR565BE
        || chroma == VLC_CODEC_BGR565LE
}

#[inline]
fn is_packed_rgb15(chroma: VlcFourcc) -> bool {
    chroma == VLC_CODEC_RGB555BE
        || chroma == VLC_CODEC_RGB555LE
        || chroma == VLC_CODEC_BGR555BE
        || chroma == VLC_CODEC_BGR555LE
}

#[inline]
fn is_packed_rgb1615(chroma: VlcFourcc) -> bool {
    is_packed_rgb16(chroma) || is_packed_rgb15(chroma)
}

#[inline]
fn is_packed_rgbx(chroma: VlcFourcc) -> bool {
    chroma == VLC_CODEC_RGBX
        || chroma == VLC_CODEC_XRGB
        || chroma == VLC_CODEC_BGRX
        || chroma == VLC_CODEC_XBGR
}

fn select_op(backend: I420RgbBackend, out_chroma: VlcFourcc) -> VlcResult<I420RgbOp> {
    match backend {
        I420RgbBackend::Sse2 => {
            if out_chroma == VLC_CODEC_RGB565 {
                Ok(I420RgbOp::I420R5G6B5)
            } else if out_chroma == VLC_CODEC_RGB555 {
                Ok(I420RgbOp::I420R5G5B5)
            } else if out_chroma == VLC_CODEC_XRGB {
                Ok(I420RgbOp::I420A8R8G8B8)
            } else if out_chroma == VLC_CODEC_RGBX {
                Ok(I420RgbOp::I420R8G8B8A8)
            } else if out_chroma == VLC_CODEC_BGRX {
                Ok(I420RgbOp::I420B8G8R8A8)
            } else if out_chroma == VLC_CODEC_XBGR {
                Ok(I420RgbOp::I420A8B8G8R8)
            } else {
                Err(VlcError::Unsupported(format!(
                    "unsupported SSE2 output chroma: {out_chroma}"
                )))
            }
        }
        I420RgbBackend::Plain => {
            if out_chroma == VLC_CODEC_RGB233
                || out_chroma == VLC_CODEC_RGB332
                || out_chroma == VLC_CODEC_BGR233
            {
                Ok(I420RgbOp::I420Rgb8)
            } else if out_chroma == VLC_CODEC_RGB565
                || out_chroma == VLC_CODEC_BGR565
                || out_chroma == VLC_CODEC_RGB555
                || out_chroma == VLC_CODEC_BGR555
            {
                Ok(I420RgbOp::I420Rgb16)
            } else if is_packed_rgbx(out_chroma) {
                Ok(I420RgbOp::I420Rgb32)
            } else {
                Err(VlcError::Unsupported(format!(
                    "unsupported plain output chroma: {out_chroma}"
                )))
            }
        }
    }
}

fn bytes_per_pixel(backend: I420RgbBackend, out_chroma: VlcFourcc) -> VlcResult<u8> {
    if backend == I420RgbBackend::Plain
        && (out_chroma == VLC_CODEC_RGB233
            || out_chroma == VLC_CODEC_RGB332
            || out_chroma == VLC_CODEC_BGR233)
    {
        return Ok(1);
    }
    if is_packed_rgb1615(out_chroma) {
        return Ok(2);
    }
    if is_packed_rgbx(out_chroma)
        || out_chroma == VLC_CODEC_RGB24
        || out_chroma == VLC_CODEC_BGR24
    {
        return Ok(4);
    }
    Err(VlcError::Unsupported(format!(
        "unsupported output chroma bytespp: {out_chroma}"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fmt(chroma: VlcFourcc, width: u32, height: u32) -> VideoFormat {
        VideoFormat {
            chroma,
            width,
            height,
            orientation: VideoOrientation::TopLeft,
        }
    }

    #[test]
    fn test_probe_chroma_plain_and_sse2() {
        let mut plain_vec = Vec::new();
        probe_chroma(I420RgbBackend::Plain, &mut plain_vec);
        assert_eq!(plain_vec.len(), 2 * OUT_CHROMAS_PLAIN.len());
        assert!(plain_vec.iter().all(|e| (e.cost - 1.0).abs() < f32::EPSILON));
        assert!(plain_vec.iter().any(|e| e.in_chroma == VLC_CODEC_I420 && e.out_chroma == VLC_CODEC_RGB332));
        assert!(plain_vec.iter().any(|e| e.in_chroma == VLC_CODEC_YV12 && e.out_chroma == VLC_CODEC_BGR565));

        let mut sse2_vec = Vec::new();
        probe_chroma(I420RgbBackend::Sse2, &mut sse2_vec);
        assert_eq!(sse2_vec.len(), 2 * OUT_CHROMAS_COMMON.len());
        assert!(sse2_vec.iter().all(|e| (e.cost - 0.75).abs() < f32::EPSILON));
    }

    #[test]
    fn test_activate_validation_and_deactivate() {
        // Odd dimensions rejected
        let mut odd = I420RgbFilter::new(
            I420RgbBackend::Plain,
            fmt(VLC_CODEC_I420, 640, 480),
            fmt(VLC_CODEC_XRGB, 641, 480),
        );
        assert!(odd.activate().is_err());

        // Orientation mismatch rejected
        let mut mismatch = I420RgbFilter::new(
            I420RgbBackend::Plain,
            fmt(VLC_CODEC_I420, 640, 480),
            VideoFormat {
                chroma: VLC_CODEC_XRGB,
                width: 640,
                height: 480,
                orientation: VideoOrientation::BottomLeft,
            },
        );
        assert!(mismatch.activate().is_err());

        // Valid 32bpp activation and deactivation
        let mut f = I420RgbFilter::new(
            I420RgbBackend::Plain,
            fmt(VLC_CODEC_YV12, 320, 240),
            fmt(VLC_CODEC_BGRX, 320, 240),
        );
        f.activate().expect("valid YV12 -> BGRX activation");
        assert_eq!(f.ops, Some(I420RgbOp::I420Rgb32));
        let sys = f.sys.as_ref().unwrap();
        assert_eq!(sys.bytespp, 4);
        assert_eq!(sys.offset.len(), 320);

        f.deactivate();
        assert!(f.sys.is_none());
        assert!(f.ops.is_none());
    }

    #[test]
    fn test_set_yuv_rgb16_and_rgb32_tables() {
        let mut f16 = I420RgbFilter::new(
            I420RgbBackend::Plain,
            fmt(VLC_CODEC_I420, 64, 64),
            fmt(VLC_CODEC_RGB565LE, 64, 64),
        );
        f16.activate().unwrap();
        assert_eq!(f16.ops, Some(I420RgbOp::I420Rgb16));
        let RgbTable::Rgb16(ref t16) = f16.sys.as_ref().unwrap().table else {
            panic!("expected Rgb16 table");
        };
        assert_eq!(t16.len(), RGB_TABLE_SIZE);
        assert_eq!(t16[RED_OFFSET], 0);
        assert_eq!(t16[RED_OFFSET + 255], 0xF800);
        assert_eq!(t16[RED_OFFSET + 256], 0xF800);
        assert_eq!(t16[GREEN_OFFSET + 255], 0x0FC0);
        assert_eq!(t16[BLUE_OFFSET + 255], 0x001F);

        let mut f32 = I420RgbFilter::new(
            I420RgbBackend::Plain,
            fmt(VLC_CODEC_I420, 64, 64),
            fmt(VLC_CODEC_RGBX, 64, 64),
        );
        f32.activate().unwrap();
        let RgbTable::Rgb32(ref t32) = f32.sys.as_ref().unwrap().table else {
            panic!("expected Rgb32 table");
        };
        assert_eq!(t32[RED_OFFSET + 255], 0xFF00_0000);
        assert_eq!(t32[GREEN_OFFSET + 255], 0x00FF_0000);
        assert_eq!(t32[BLUE_OFFSET + 255], 0x0000_FF00);
    }

    #[test]
    fn test_set_8bpp_palette_and_allocate_or_grow() {
        let mut f8 = I420RgbFilter::new(
            I420RgbBackend::Plain,
            fmt(VLC_CODEC_I420, 128, 96),
            fmt(VLC_CODEC_RGB332, 128, 96),
        );
        f8.activate().unwrap();
        assert_eq!(f8.ops, Some(I420RgbOp::I420Rgb8));
        assert!(f8.last_error.is_none());

        let sys = f8.sys.as_mut().unwrap();
        assert_eq!(sys.bytespp, 1);
        assert_eq!(sys.offset.len(), 256);
        assert!(sys.rgb_r.iter().any(|&v| v > 0));
        assert!(sys.rgb_g.iter().any(|&v| v > 0));
        assert!(sys.rgb_b.iter().any(|&v| v > 0));

        let RgbTable::Rgb8(ref t8) = sys.table else {
            panic!("expected Rgb8 table");
        };
        assert_eq!(t8.len(), PALETTE_TABLE_SIZE);

        sys.allocate_or_grow(128, 1).unwrap();
        assert_eq!(sys.buffer.len(), 128);
        sys.allocate_or_grow(64, 1).unwrap();
        assert_eq!(sys.buffer.len(), 128);
        sys.allocate_or_grow(256, 1).unwrap();
        assert_eq!(sys.buffer.len(), 256);
        assert!(sys.allocate_or_grow(u32::MAX, 4).is_err());
    }
}
