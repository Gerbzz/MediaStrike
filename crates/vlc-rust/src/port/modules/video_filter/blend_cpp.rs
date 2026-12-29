//! Pure-Rust port of VLC's `modules/video_filter/blend.cpp` (picture alpha-blending filter).
//!
//! Upstream source: `videolan/vlc` — `modules/video_filter/blend.cpp`
//! Copyright (C) 2012 Laurent Aimar
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use crate::prelude::*;

/// Module description string matching `set_description(N_("Video pictures blending"))`.
pub const MODULE_DESCRIPTION: &str = "Video pictures blending";
/// Module capability matching `set_callback_video_blending(Open, 100)`.
pub const MODULE_CAPABILITY: &str = "video blending";
/// Module priority score matching `set_callback_video_blending(Open, 100)`.
pub const MODULE_SCORE: i32 = 100;

/// Maximum number of entries in a VLC video palette (`VIDEO_PALETTE_COLORS_MAX`).
pub const VIDEO_PALETTE_COLORS_MAX: usize = 256;

// Chroma FourCC constants from `include/vlc_fourcc.h`.
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I420_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I09L");
pub const VLC_CODEC_I420_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I09B");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I0AB");

pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I422_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I29L");
pub const VLC_CODEC_I422_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I29B");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_I422_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I2AB");
pub const VLC_CODEC_I422_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I2FL");
pub const VLC_CODEC_I422_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I2FB");

pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I444_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I49L");
pub const VLC_CODEC_I444_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I49B");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I4AB");
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");
pub const VLC_CODEC_I444_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I4FB");

pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");

pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");

pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");

pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");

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
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_RGB565: VlcFourcc = VLC_CODEC_RGB565LE;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_BGR565: VlcFourcc = VLC_CODEC_BGR565BE;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_BGR565: VlcFourcc = VLC_CODEC_BGR565LE;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_RGB555: VlcFourcc = VLC_CODEC_RGB555BE;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_RGB555: VlcFourcc = VLC_CODEC_RGB555LE;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_BGR555: VlcFourcc = VLC_CODEC_BGR555BE;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_BGR555: VlcFourcc = VLC_CODEC_BGR555LE;

pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");

/// Color palette for palettized YUV (`video_palette_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoPalette {
    pub entries: Vec<[u8; 4]>,
}

impl VideoPalette {
    pub fn new(entries: Vec<[u8; 4]>) -> Self {
        Self { entries }
    }
}

/// Video format descriptor (`video_format_t` subset needed for blending).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub palette: Option<VideoPalette>,
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            x_offset: 0,
            y_offset: 0,
            visible_width: width,
            visible_height: height,
            palette: None,
        }
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
}

impl Plane {
    pub fn new(pitch: usize, lines: usize) -> Self {
        Self {
            pixels: vec![0u8; pitch.saturating_mul(lines)],
            pitch,
            lines,
        }
    }
}

/// Video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

impl Picture {
    pub fn new(format: VideoFormat, planes: Vec<Plane>) -> Self {
        Self { format, planes }
    }
}

/// Fast approximate division by 255 (`div255`).
///
/// Exact for 8-bit products, and has a max error of 1 for 9- and 10-bit
/// values while preserving full opacity and full transparency.
#[inline]
pub const fn div255(v: u32) -> u32 {
    ((v >> 8) + v + 1) >> 8
}

/// Linearly blends `src` into `*dst` with opacity factor `f` in `0..=255`.
#[inline]
fn merge_u8(dst: &mut u8, src: u32, f: u32) {
    *dst = div255((255 - f) * (*dst as u32) + src * f) as u8;
}

/// Linearly blends `src` into `*dst` (16-bit sample) with opacity factor `f` in `0..=255`.
#[inline]
fn merge_u16(dst: &mut u16, src: u32, f: u32) {
    *dst = div255((255 - f) * (*dst as u32) + src * f) as u16;
}

/// Linearly blends `src` into `*dst` (`u32` intermediate) with opacity factor `f` in `0..=255`.
#[inline]
fn merge_u32(dst: &mut u32, src: u32, f: u32) {
    *dst = div255((255 - f) * (*dst) + src * f);
}

/// Clamps an `i32` sample to `[0, 255]` (`vlc_uint8` from `filter_picture.h`).
#[inline]
pub const fn vlc_uint8(v: i32) -> u8 {
    if v > 255 {
        255
    } else if v < 0 {
        0
    } else {
        v as u8
    }
}

/// Converts ITU-R BT.601 studio-range YUV to 8-bit RGB (`yuv_to_rgb` from `filter_picture.h`).
#[inline]
pub fn yuv_to_rgb(y1: u8, u1: u8, v1: u8) -> (i32, i32, i32) {
    const SCALEBITS: i32 = 10;
    const ONE_HALF: i32 = 1 << (SCALEBITS - 1);
    let fix = |x: f64| -> i32 { (x * ((1 << SCALEBITS) as f64) + 0.5) as i32 };

    let cb = (u1 as i32) - 128;
    let cr = (v1 as i32) - 128;
    let r_add = fix(1.40200 * 255.0 / 224.0) * cr + ONE_HALF;
    let g_add = -fix(0.34414 * 255.0 / 224.0) * cb
        - fix(0.71414 * 255.0 / 224.0) * cr
        + ONE_HALF;
    let b_add = fix(1.77200 * 255.0 / 224.0) * cb + ONE_HALF;
    let y = ((y1 as i32) - 16) * fix(255.0 / 219.0);

    let r = vlc_uint8((y + r_add) >> SCALEBITS) as i32;
    let g = vlc_uint8((y + g_add) >> SCALEBITS) as i32;
    let b = vlc_uint8((y + b_add) >> SCALEBITS) as i32;
    (r, g, b)
}

/// Converts 8-bit RGB to ITU-R BT.601 studio-range YUV (`rgb_to_yuv` from `filter_picture.h`).
#[inline]
pub fn rgb_to_yuv(r: i32, g: i32, b: i32) -> (u8, u8, u8) {
    let y = (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16) as u8;
    let u = (((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128) as u8;
    let v = (((112 * r - 94 * g - 18 * b + 128) >> 8) + 128) as u8;
    (y, u, v)
}

/// Returns `(r_index, g_index, b_index, a_index)` for packed RGB(A/X) chromas.
///
/// Mirrors `GetPackedRgbIndexes` from `filter_picture.h`.
pub fn get_packed_rgb_indexes(fcc: VlcFourcc) -> VlcResult<(usize, usize, usize, Option<usize>)> {
    if fcc == VLC_CODEC_RGBA {
        Ok((0, 1, 2, Some(3)))
    } else if fcc == VLC_CODEC_ARGB {
        Ok((1, 2, 3, Some(0)))
    } else if fcc == VLC_CODEC_BGRA {
        Ok((2, 1, 0, Some(3)))
    } else if fcc == VLC_CODEC_ABGR {
        Ok((3, 2, 1, Some(0)))
    } else if fcc == VLC_CODEC_RGBX {
        Ok((0, 1, 2, None))
    } else if fcc == VLC_CODEC_XRGB {
        Ok((1, 2, 3, None))
    } else if fcc == VLC_CODEC_BGRX {
        Ok((2, 1, 0, None))
    } else if fcc == VLC_CODEC_XBGR {
        Ok((3, 2, 1, None))
    } else if fcc == VLC_CODEC_RGB24 {
        Ok((0, 1, 2, None))
    } else if fcc == VLC_CODEC_BGR24 {
        Ok((2, 1, 0, None))
    } else {
        Err(VlcError::Unsupported(format!(
            "unsupported packed RGB chroma: {fcc}"
        )))
    }
}

/// Generic 4-component pixel (`CPixel`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
struct CPixel {
    i: u32,
    j: u32,
    k: u32,
    a: u32,
}

#[inline]
fn rgb16_masks(chroma: VlcFourcc) -> VlcResult<(u32, u32, u32)> {
    if chroma == VLC_CODEC_RGB565 {
        Ok((0xf800, 0x07e0, 0x001f))
    } else if chroma == VLC_CODEC_BGR565 {
        Ok((0x001f, 0x07e0, 0xf800))
    } else if chroma == VLC_CODEC_RGB555 {
        Ok((0x7c00, 0x03e0, 0x001f))
    } else if chroma == VLC_CODEC_BGR555 {
        Ok((0x001f, 0x03e0, 0x7c00))
    } else {
        Err(VlcError::Unsupported(format!(
            "unsupported 16-bit RGB chroma: {chroma}"
        )))
    }
}

trait YuvSample: Copy {
    const SIZE: usize;
    fn read_from_plane(plane: &[u8], byte_offset: usize) -> VlcResult<u32>;
    fn merge_into_plane(plane: &mut [u8], byte_offset: usize, src: u32, f: u32) -> VlcResult<()>;
}

impl YuvSample for u8 {
    const SIZE: usize = 1;

    #[inline]
    fn read_from_plane(plane: &[u8], byte_offset: usize) -> VlcResult<u32> {
        plane
            .get(byte_offset)
            .map(|&v| v as u32)
            .ok_or_else(|| VlcError::InvalidArg("plane read out of bounds".into()))
    }

    #[inline]
    fn merge_into_plane(plane: &mut [u8], byte_offset: usize, src: u32, f: u32) -> VlcResult<()> {
        let dst = plane
            .get_mut(byte_offset)
            .ok_or_else(|| VlcError::InvalidArg("plane write out of bounds".into()))?;
        merge_u8(dst, src, f);
        Ok(())
    }
}

impl YuvSample for u16 {
    const SIZE: usize = 2;

    #[inline]
    fn read_from_plane(plane: &[u8], byte_offset: usize) -> VlcResult<u32> {
        let bytes = plane
            .get(byte_offset..byte_offset + 2)
            .ok_or_else(|| VlcError::InvalidArg("16-bit plane read out of bounds".into()))?;
        Ok(u16::from_ne_bytes([bytes[0], bytes[1]]) as u32)
    }

    #[inline]
    fn merge_into_plane(plane: &mut [u8], byte_offset: usize, src: u32, f: u32) -> VlcResult<()> {
        let bytes = plane
            .get_mut(byte_offset..byte_offset + 2)
            .ok_or_else(|| VlcError::InvalidArg("16-bit plane write out of bounds".into()))?;
        let mut val = u16::from_ne_bytes([bytes[0], bytes[1]]);
        merge_u16(&mut val, src, f);
        let out = val.to_ne_bytes();
        bytes[0] = out[0];
        bytes[1] = out[1];
        Ok(())
    }
}

trait SrcPicture: Sized {
    fn new(pic: &Picture, x: usize, y: usize) -> VlcResult<Self>;
    fn get(&self, pic: &Picture, px: &mut CPixel, dx: usize) -> VlcResult<()>;
    fn next_line(&mut self, pic: &Picture);
}

trait DstPicture: Sized {
    fn new(pic: &Picture, x: usize, y: usize) -> VlcResult<Self>;
    fn is_full(&self, dx: usize) -> bool;
    fn merge(
        &self,
        pic: &mut Picture,
        dx: usize,
        spx: &CPixel,
        a: u32,
        full: bool,
    ) -> VlcResult<()>;
    fn next_line(&mut self, pic: &Picture);
}

/// Planar YUV picture accessor (`CPictureYUVPlanar`).
struct PictureYuvPlanar<
    P: YuvSample,
    const RX: usize,
    const RY: usize,
    const HAS_ALPHA: bool,
    const SWAP_UV: bool,
> {
    x: usize,
    y: usize,
    line_offset: [usize; 4],
    _marker: std::marker::PhantomData<P>,
}

impl<P: YuvSample, const RX: usize, const RY: usize, const HAS_ALPHA: bool, const SWAP_UV: bool>
    PictureYuvPlanar<P, RX, RY, HAS_ALPHA, SWAP_UV>
{
    fn init(pic: &Picture, x: usize, y: usize) -> VlcResult<Self> {
        let needed = if HAS_ALPHA { 4 } else { 3 };
        if pic.planes.len() < needed {
            return Err(VlcError::InvalidArg("insufficient YUV planar planes".into()));
        }
        let u_idx = if SWAP_UV { 2 } else { 1 };
        let v_idx = if SWAP_UV { 1 } else { 2 };
        let line_offset = [
            y * pic.planes[0].pitch,
            (y / RY) * pic.planes[u_idx].pitch,
            (y / RY) * pic.planes[v_idx].pitch,
            if HAS_ALPHA { y * pic.planes[3].pitch } else { 0 },
        ];
        Ok(Self {
            x,
            y,
            line_offset,
            _marker: std::marker::PhantomData,
        })
    }

    fn advance(&mut self, pic: &Picture) {
        let u_idx = if SWAP_UV { 2 } else { 1 };
        let v_idx = if SWAP_UV { 1 } else { 2 };
        self.y += 1;
        self.line_offset[0] += pic.planes[0].pitch;
        if (self.y % RY) == 0 {
            self.line_offset[1] += pic.planes[u_idx].pitch;
            self.line_offset[2] += pic.planes[v_idx].pitch;
        }
        if HAS_ALPHA {
            self.line_offset[3] += pic.planes[3].pitch;
        }
    }
}

impl<P: YuvSample, const RX: usize, const RY: usize, const HAS_ALPHA: bool, const SWAP_UV: bool>
    SrcPicture for PictureYuvPlanar<P, RX, RY, HAS_ALPHA, SWAP_UV>
{
    fn new(pic: &Picture, x: usize, y: usize) -> VlcResult<Self> {
        Self::init(pic, x, y)
    }

    fn get(&self, pic: &Picture, px: &mut CPixel, dx: usize) -> VlcResult<()> {
        let u_idx = if SWAP_UV { 2 } else { 1 };
        let v_idx = if SWAP_UV { 1 } else { 2 };
        px.i = P::read_from_plane(
            &pic.planes[0].pixels,
            self.line_offset[0] + (self.x + dx) * P::SIZE,
        )?;
        px.j = P::read_from_plane(
            &pic.planes[u_idx].pixels,
            self.line_offset[1] + ((self.x + dx) / RX) * P::SIZE,
        )?;
        px.k = P::read_from_plane(
            &pic.planes[v_idx].pixels,
            self.line_offset[2] + ((self.x + dx) / RX) * P::SIZE,
        )?;
        if HAS_ALPHA {
            px.a = P::read_from_plane(
                &pic.planes[3].pixels,
                self.line_offset[3] + (self.x + dx) * P::SIZE,
            )?;
        }
        Ok(())
    }

    fn next_line(&mut self, pic: &Picture) {
        self.advance(pic);
    }
}

impl<P: YuvSample, const RX: usize, const RY: usize, const HAS_ALPHA: bool, const SWAP_UV: bool>
    DstPicture for PictureYuvPlanar<P, RX, RY, HAS_ALPHA, SWAP_UV>
{
    fn new(pic: &Picture, x: usize, y: usize) -> VlcResult<Self> {
        Self::init(pic, x, y)
    }

    #[inline]
    fn is_full(&self, dx: usize) -> bool {
        (self.y % RY) == 0 && ((self.x + dx) % RX) == 0
    }

    fn merge(
        &self,
        pic: &mut Picture,
        dx: usize,
        spx: &CPixel,
        a: u32,
        full: bool,
    ) -> VlcResult<()> {
        let u_idx = if SWAP_UV { 2 } else { 1 };
        let v_idx = if SWAP_UV { 1 } else { 2 };
        P::merge_into_plane(
            &mut pic.planes[0].pixels,
            self.line_offset[0] + (self.x + dx) * P::SIZE,
            spx.i,
            a,
        )?;
        if full {
            P::merge_into_plane(
                &mut pic.planes[u_idx].pixels,
                self.line_offset[1] + ((self.x + dx) / RX) * P::SIZE,
                spx.j,
                a,
            )?;
            P::merge_into_plane(
                &mut pic.planes[v_idx].pixels,
                self.line_offset[2] + ((self.x + dx) / RX) * P::SIZE,
                spx.k,
                a,
            )?;
        }
        Ok(())
    }

    fn next_line(&mut self, pic: &Picture) {
        self.advance(pic);
    }
}

/// Semi-planar YUV 4:2:0 destination (`CPictureYUVSemiPlanar`, NV12/NV21).
struct PictureYuvSemiPlanar<const SWAP_UV: bool> {
    x: usize,
    y: usize,
    line_offset: [usize; 2],
}

impl<const SWAP_UV: bool> DstPicture for PictureYuvSemiPlanar<SWAP_UV> {
    fn new(pic: &Picture, x: usize, y: usize) -> VlcResult<Self> {
        if pic.planes.len() < 2 {
            return Err(VlcError::InvalidArg("insufficient semi-planar YUV planes".into()));
        }
        let line_offset = [
            y * pic.planes[0].pitch,
            (y / 2) * pic.planes[1].pitch,
        ];
        Ok(Self { x, y, line_offset })
    }

    #[inline]
    fn is_full(&self, dx: usize) -> bool {
        (self.y % 2) == 0 && ((self.x + dx) % 2) == 0
    }

    fn merge(
        &self,
        pic: &mut Picture,
        dx: usize,
        spx: &CPixel,
        a: u32,
        full: bool,
    ) -> VlcResult<()> {
        let y_off = self.line_offset[0] + self.x + dx;
        u8::merge_into_plane(&mut pic.planes[0].pixels, y_off, spx.i, a)?;
        if full {
            let uv_off = self.line_offset[1] + ((self.x + dx) / 2) * 2;
            let u_sub = if SWAP_UV { 1 } else { 0 };
            let v_sub = if SWAP_UV { 0 } else { 1 };
            u8::merge_into_plane(&mut pic.planes[1].pixels, uv_off + u_sub, spx.j, a)?;
            u8::merge_into_plane(&mut pic.planes[1].pixels, uv_off + v_sub, spx.k, a)?;
        }
        Ok(())
    }

    fn next_line(&mut self, pic: &Picture) {
        self.y += 1;
        self.line_offset[0] += pic.planes[0].pitch;
        if (self.y % 2) == 0 {
            self.line_offset[1] += pic.planes[1].pitch;
        }
    }
}

/// Packed YUV 4:2:2 destination (`CPictureYUVPacked`, YUYV/UYVY/YVYU/VYUY).
struct PictureYuvPacked<const OFFSET_Y: usize, const OFFSET_U: usize, const OFFSET_V: usize> {
    x: usize,
    line_offset: usize,
}

impl<const OFFSET_Y: usize, const OFFSET_U: usize, const OFFSET_V: usize> DstPicture
    for PictureYuvPacked<OFFSET_Y, OFFSET_U, OFFSET_V>
{
    fn new(pic: &Picture, x: usize, y: usize) -> VlcResult<Self> {
        let plane = pic
            .planes
            .get(0)
            .ok_or_else(|| VlcError::InvalidArg("missing packed YUV plane".into()))?;
        Ok(Self {
            x,
            line_offset: y * plane.pitch,
        })
    }

    #[inline]
    fn is_full(&self, dx: usize) -> bool {
        ((self.x + dx) % 2) == 0
    }

    fn merge(
        &self,
        pic: &mut Picture,
        dx: usize,
        spx: &CPixel,
        a: u32,
        full: bool,
    ) -> VlcResult<()> {
        let pixels = &mut pic.planes[0].pixels;
        let base = self.line_offset + (self.x + dx) * 2;
        u8::merge_into_plane(pixels, base + OFFSET_Y, spx.i, a)?;
        if full {
            u8::merge_into_plane(pixels, base + OFFSET_U, spx.j, a)?;
            u8::merge_into_plane(pixels, base + OFFSET_V, spx.k, a)?;
        }
        Ok(())
    }

    fn next_line(&mut self, pic: &Picture) {
        self.line_offset += pic.planes[0].pitch;
    }
}

/// Palettized YUV source (`CPictureYUVP`).
struct PictureYuvp {
    x: usize,
    line_offset: usize,
}

impl SrcPicture for PictureYuvp {
    fn new(pic: &Picture, x: usize, y: usize) -> VlcResult<Self> {
        let plane = pic
            .planes
            .get(0)
            .ok_or_else(|| VlcError::InvalidArg("missing YUVP plane".into()))?;
        Ok(Self {
            x,
            line_offset: y * plane.pitch,
        })
    }

    fn get(&self, pic: &Picture, px: &mut CPixel, dx: usize) -> VlcResult<()> {
        px.i = u8::read_from_plane(&pic.planes[0].pixels, self.line_offset + self.x + dx)?;
        Ok(())
    }

    fn next_line(&mut self, pic: &Picture) {
        self.line_offset += pic.planes[0].pitch;
    }
}

/// Packed RGB/RGBA/RGBX picture accessor (`CPictureRGBX`).
struct PictureRgbX<const BYTES: usize> {
    x: usize,
    line_offset: usize,
    offset_r: usize,
    offset_g: usize,
    offset_b: usize,
    offset_a: Option<usize>,
}

impl<const BYTES: usize> PictureRgbX<BYTES> {
    fn init(pic: &Picture, x: usize, y: usize) -> VlcResult<Self> {
        let plane = pic
            .planes
            .get(0)
            .ok_or_else(|| VlcError::InvalidArg("missing packed RGB plane".into()))?;
        let (offset_r, offset_g, offset_b, offset_a) =
            get_packed_rgb_indexes(pic.format.chroma).unwrap_or((0, 1, 2, None));
        Ok(Self {
            x,
            line_offset: y * plane.pitch,
            offset_r,
            offset_g,
            offset_b,
            offset_a,
        })
    }
}

impl<const BYTES: usize> SrcPicture for PictureRgbX<BYTES> {
    fn new(pic: &Picture, x: usize, y: usize) -> VlcResult<Self> {
        Self::init(pic, x, y)
    }

    fn get(&self, pic: &Picture, px: &mut CPixel, dx: usize) -> VlcResult<()> {
        let pixels = &pic.planes[0].pixels;
        let base = self.line_offset + (self.x + dx) * BYTES;
        px.i = u8::read_from_plane(pixels, base + self.offset_r)?;
        px.j = u8::read_from_plane(pixels, base + self.offset_g)?;
        px.k = u8::read_from_plane(pixels, base + self.offset_b)?;
        if let Some(oa) = self.offset_a {
            px.a = u8::read_from_plane(pixels, base + oa)?;
        }
        Ok(())
    }

    fn next_line(&mut self, pic: &Picture) {
        self.line_offset += pic.planes[0].pitch;
    }
}

impl<const BYTES: usize> DstPicture for PictureRgbX<BYTES> {
    fn new(pic: &Picture, x: usize, y: usize) -> VlcResult<Self> {
        Self::init(pic, x, y)
    }

    #[inline]
    fn is_full(&self, _dx: usize) -> bool {
        true
    }

    fn merge(
        &self,
        pic: &mut Picture,
        dx: usize,
        spx: &CPixel,
        a: u32,
        _full: bool,
    ) -> VlcResult<()> {
        let pixels = &mut pic.planes[0].pixels;
        let base = self.line_offset + (self.x + dx) * BYTES;
        if let Some(oa) = self.offset_a {
            let dst_a = u8::read_from_plane(pixels, base + oa)?;
            let inv_dst_a = 255 - dst_a;
            // First blend the existing color based on its alpha with the incoming color.
            u8::merge_into_plane(pixels, base + self.offset_r, spx.i, inv_dst_a)?;
            u8::merge_into_plane(pixels, base + self.offset_g, spx.j, inv_dst_a)?;
            u8::merge_into_plane(pixels, base + self.offset_b, spx.k, inv_dst_a)?;
            // Now blend in the new color on top with the normal formulas.
            u8::merge_into_plane(pixels, base + self.offset_r, spx.i, a)?;
            u8::merge_into_plane(pixels, base + self.offset_g, spx.j, a)?;
            u8::merge_into_plane(pixels, base + self.offset_b, spx.k, a)?;
            // Finally set dst_a = (255 * src_a + prev_a * (255 - src_a)) / 255.
            u8::merge_into_plane(pixels, base + oa, 255, a)?;
        } else {
            u8::merge_into_plane(pixels, base + self.offset_r, spx.i, a)?;
            u8::merge_into_plane(pixels, base + self.offset_g, spx.j, a)?;
            u8::merge_into_plane(pixels, base + self.offset_b, spx.k, a)?;
        }
        Ok(())
    }

    fn next_line(&mut self, pic: &Picture) {
        self.line_offset += pic.planes[0].pitch;
    }
}

/// 16-bit packed RGB555/RGB565/BGR555/BGR565 destination (`CPictureRGB16`).
struct PictureRgb16 {
    x: usize,
    line_offset: usize,
    rmask: u32,
    gmask: u32,
    bmask: u32,
    rshift: u32,
    gshift: u32,
    bshift: u32,
}

impl DstPicture for PictureRgb16 {
    fn new(pic: &Picture, x: usize, y: usize) -> VlcResult<Self> {
        let (rmask, gmask, bmask) = rgb16_masks(pic.format.chroma)?;
        let plane = pic
            .planes
            .get(0)
            .ok_or_else(|| VlcError::InvalidArg("missing RGB16 plane".into()))?;
        Ok(Self {
            x,
            line_offset: y * plane.pitch,
            rmask,
            gmask,
            bmask,
            rshift: rmask.trailing_zeros(),
            gshift: gmask.trailing_zeros(),
            bshift: bmask.trailing_zeros(),
        })
    }

    #[inline]
    fn is_full(&self, _dx: usize) -> bool {
        true
    }

    fn merge(
        &self,
        pic: &mut Picture,
        dx: usize,
        spx: &CPixel,
        a: u32,
        _full: bool,
    ) -> VlcResult<()> {
        let byte_off = self.line_offset + (self.x + dx) * 2;
        let bytes = pic.planes[0]
            .pixels
            .get_mut(byte_off..byte_off + 2)
            .ok_or_else(|| VlcError::InvalidArg("RGB16 pixel out of bounds".into()))?;
        let data = u16::from_ne_bytes([bytes[0], bytes[1]]) as u32;

        let mut dpx_i = (data & self.rmask) >> self.rshift;
        let mut dpx_j = (data & self.gmask) >> self.gshift;
        let mut dpx_k = (data & self.bmask) >> self.bshift;

        merge_u32(&mut dpx_i, spx.i, a);
        merge_u32(&mut dpx_j, spx.j, a);
        merge_u32(&mut dpx_k, spx.k, a);

        let packed =
            ((dpx_i << self.rshift) | (dpx_j << self.gshift) | (dpx_k << self.bshift)) as u16;
        let out = packed.to_ne_bytes();
        bytes[0] = out[0];
        bytes[1] = out[1];
        Ok(())
    }

    fn next_line(&mut self, pic: &Picture) {
        self.line_offset += pic.planes[0].pitch;
    }
}

// Type aliases matching `blend.cpp`.
type PictureYuva = PictureYuvPlanar<u8, 1, 1, true, false>;
type PictureI410_8 = PictureYuvPlanar<u8, 4, 4, false, false>;
type PictureI411_8 = PictureYuvPlanar<u8, 4, 1, false, false>;
type PictureNv12 = PictureYuvSemiPlanar<false>;
type PictureNv21 = PictureYuvSemiPlanar<true>;
type PictureYv12 = PictureYuvPlanar<u8, 2, 2, false, true>;
type PictureI420_8 = PictureYuvPlanar<u8, 2, 2, false, false>;
type PictureI420_16 = PictureYuvPlanar<u16, 2, 2, false, false>;
type PictureI422_8 = PictureYuvPlanar<u8, 2, 1, false, false>;
type PictureI422_16 = PictureYuvPlanar<u16, 2, 1, false, false>;
type PictureI444_8 = PictureYuvPlanar<u8, 1, 1, false, false>;
type PictureI444_16 = PictureYuvPlanar<u16, 1, 1, false, false>;

type PictureYuyv = PictureYuvPacked<0, 1, 3>;
type PictureUyvy = PictureYuvPacked<1, 0, 2>;
type PictureYvyu = PictureYuvPacked<0, 3, 1>;
type PictureVyuy = PictureYuvPacked<1, 2, 0>;

type PictureRgba = PictureRgbX<4>;
type PictureBgra = PictureRgbX<4>;
type PictureRgb32 = PictureRgbX<4>;
type PictureRgb24 = PictureRgbX<3>;

trait PixelConverter: Sized {
    fn new(dst: &VideoFormat, src: &VideoFormat) -> VlcResult<Self>;
    fn convert(&self, px: &mut CPixel);
}

struct ConvertNone;
impl PixelConverter for ConvertNone {
    #[inline]
    fn new(_dst: &VideoFormat, _src: &VideoFormat) -> VlcResult<Self> {
        Ok(Self)
    }
    #[inline]
    fn convert(&self, _px: &mut CPixel) {}
}

struct ConvertBits<const DST: u32, const SRC: u32>;
impl<const DST: u32, const SRC: u32> PixelConverter for ConvertBits<DST, SRC> {
    #[inline]
    fn new(_dst: &VideoFormat, _src: &VideoFormat) -> VlcResult<Self> {
        Ok(Self)
    }
    #[inline]
    fn convert(&self, p: &mut CPixel) {
        let dst_max = (1u32 << DST) - 1;
        let src_max = (1u32 << SRC) - 1;
        p.i = p.i * dst_max / src_max;
        p.j = p.j * dst_max / src_max;
        p.k = p.k * dst_max / src_max;
    }
}

type Convert8To9Bits = ConvertBits<9, 8>;
type Convert8To10Bits = ConvertBits<10, 8>;
type Convert8To16Bits = ConvertBits<16, 8>;

struct ConvertRgbToYuv8;
impl PixelConverter for ConvertRgbToYuv8 {
    #[inline]
    fn new(_dst: &VideoFormat, _src: &VideoFormat) -> VlcResult<Self> {
        Ok(Self)
    }
    #[inline]
    fn convert(&self, p: &mut CPixel) {
        let (y, u, v) = rgb_to_yuv(p.i as i32, p.j as i32, p.k as i32);
        p.i = y as u32;
        p.j = u as u32;
        p.k = v as u32;
    }
}

struct ConvertYuv8ToRgb;
impl PixelConverter for ConvertYuv8ToRgb {
    #[inline]
    fn new(_dst: &VideoFormat, _src: &VideoFormat) -> VlcResult<Self> {
        Ok(Self)
    }
    #[inline]
    fn convert(&self, p: &mut CPixel) {
        let (r, g, b) = yuv_to_rgb(p.i as u8, p.j as u8, p.k as u8);
        p.i = r as u32;
        p.j = g as u32;
        p.k = b as u32;
    }
}

struct ConvertRgbToRgbSmall {
    rshift: u32,
    gshift: u32,
    bshift: u32,
}

impl PixelConverter for ConvertRgbToRgbSmall {
    fn new(dst: &VideoFormat, _src: &VideoFormat) -> VlcResult<Self> {
        let (rmask, gmask, bmask) = rgb16_masks(dst.chroma)?;
        Ok(Self {
            rshift: 8 - rmask.count_ones(),
            gshift: 8 - gmask.count_ones(),
            bshift: 8 - bmask.count_ones(),
        })
    }

    #[inline]
    fn convert(&self, p: &mut CPixel) {
        p.i >>= self.rshift;
        p.j >>= self.gshift;
        p.k >>= self.bshift;
    }
}

struct ConvertYuvpToYuva8 {
    palette: [[u8; 4]; VIDEO_PALETTE_COLORS_MAX],
}

impl PixelConverter for ConvertYuvpToYuva8 {
    fn new(_dst: &VideoFormat, src: &VideoFormat) -> VlcResult<Self> {
        let p = src
            .palette
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("YUVP source missing palette".into()))?;
        let mut palette = [[0u8; 4]; VIDEO_PALETTE_COLORS_MAX];
        let count = p.entries.len().min(VIDEO_PALETTE_COLORS_MAX);
        palette[..count].copy_from_slice(&p.entries[..count]);
        Ok(Self { palette })
    }

    #[inline]
    fn convert(&self, p: &mut CPixel) {
        let idx = (p.i as usize) & 0xff;
        p.i = self.palette[idx][0] as u32;
        p.j = self.palette[idx][1] as u32;
        p.k = self.palette[idx][2] as u32;
        p.a = self.palette[idx][3] as u32;
    }
}

struct ConvertYuvpToRgba {
    palette: [[u8; 4]; VIDEO_PALETTE_COLORS_MAX],
}

impl PixelConverter for ConvertYuvpToRgba {
    fn new(_dst: &VideoFormat, src: &VideoFormat) -> VlcResult<Self> {
        let p = src
            .palette
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("YUVP source missing palette".into()))?;
        let mut palette = [[0u8; 4]; VIDEO_PALETTE_COLORS_MAX];
        let count = p.entries.len().min(VIDEO_PALETTE_COLORS_MAX);
        for (dst_entry, src_entry) in palette[..count].iter_mut().zip(&p.entries[..count]) {
            let (r, g, b) = yuv_to_rgb(src_entry[0], src_entry[1], src_entry[2]);
            dst_entry[0] = r as u8;
            dst_entry[1] = g as u8;
            dst_entry[2] = b as u8;
            dst_entry[3] = src_entry[3];
        }
        Ok(Self { palette })
    }

    #[inline]
    fn convert(&self, p: &mut CPixel) {
        let idx = (p.i as usize) & 0xff;
        p.i = self.palette[idx][0] as u32;
        p.j = self.palette[idx][1] as u32;
        p.k = self.palette[idx][2] as u32;
        p.a = self.palette[idx][3] as u32;
    }
}

struct Compose<G: PixelConverter, F: PixelConverter> {
    f: F,
    g: G,
}

impl<G: PixelConverter, F: PixelConverter> PixelConverter for Compose<G, F> {
    fn new(dst: &VideoFormat, src: &VideoFormat) -> VlcResult<Self> {
        Ok(Self {
            f: F::new(dst, src)?,
            g: G::new(dst, src)?,
        })
    }

    #[inline]
    fn convert(&self, p: &mut CPixel) {
        self.f.convert(p);
        self.g.convert(p);
    }
}

fn blend_impl<TDst, TSrc, TConvert>(
    dst_pic: &mut Picture,
    dst_x: usize,
    dst_y: usize,
    src_pic: &Picture,
    src_x: usize,
    src_y: usize,
    width: usize,
    height: usize,
    alpha: i32,
) -> VlcResult<()>
where
    TDst: DstPicture,
    TSrc: SrcPicture,
    TConvert: PixelConverter,
{
    let convert = TConvert::new(&dst_pic.format, &src_pic.format)?;
    let mut src = TSrc::new(src_pic, src_x, src_y)?;
    let mut dst = TDst::new(dst_pic, dst_x, dst_y)?;

    let alpha_u = alpha as u32;
    for _y in 0..height {
        for x in 0..width {
            let mut spx = CPixel::default();
            src.get(src_pic, &mut spx, x)?;
            convert.convert(&mut spx);

            let a = div255(alpha_u * spx.a);
            if a == 0 {
                continue;
            }

            let full = dst.is_full(x);
            dst.merge(dst_pic, x, &spx, a, full)?;
        }
        src.next_line(src_pic);
        dst.next_line(dst_pic);
    }
    Ok(())
}

type BlendFn = fn(
    &mut Picture,
    usize,
    usize,
    &Picture,
    usize,
    usize,
    usize,
    usize,
    i32,
) -> VlcResult<()>;

struct BlendEntry {
    dst: VlcFourcc,
    src: VlcFourcc,
    blend: BlendFn,
}

macro_rules! rgb_blends {
    ($csp:expr, $dst:ty, $cvt:ty) => {
        [
            BlendEntry {
                dst: $csp,
                src: VLC_CODEC_YUVA,
                blend: blend_impl::<$dst, PictureYuva, Compose<$cvt, ConvertYuv8ToRgb>>,
            },
            BlendEntry {
                dst: $csp,
                src: VLC_CODEC_RGBA,
                blend: blend_impl::<$dst, PictureRgba, Compose<$cvt, ConvertNone>>,
            },
            BlendEntry {
                dst: $csp,
                src: VLC_CODEC_YUVP,
                blend: blend_impl::<$dst, PictureYuvp, Compose<$cvt, ConvertYuvpToRgba>>,
            },
        ]
    };
}

macro_rules! yuv_blends {
    ($csp:expr, $dst:ty, $cvt:ty) => {
        [
            BlendEntry {
                dst: $csp,
                src: VLC_CODEC_YUVA,
                blend: blend_impl::<$dst, PictureYuva, Compose<$cvt, ConvertNone>>,
            },
            BlendEntry {
                dst: $csp,
                src: VLC_CODEC_RGBA,
                blend: blend_impl::<$dst, PictureRgba, Compose<$cvt, ConvertRgbToYuv8>>,
            },
            BlendEntry {
                dst: $csp,
                src: VLC_CODEC_YUVP,
                blend: blend_impl::<$dst, PictureYuvp, Compose<$cvt, ConvertYuvpToYuva8>>,
            },
        ]
    };
}

static BLENDS: &[[BlendEntry; 3]] = &[
    rgb_blends!(VLC_CODEC_RGB555, PictureRgb16, ConvertRgbToRgbSmall),
    rgb_blends!(VLC_CODEC_BGR555, PictureRgb16, ConvertRgbToRgbSmall),
    rgb_blends!(VLC_CODEC_RGB565, PictureRgb16, ConvertRgbToRgbSmall),
    rgb_blends!(VLC_CODEC_BGR565, PictureRgb16, ConvertRgbToRgbSmall),
    rgb_blends!(VLC_CODEC_RGB24, PictureRgb24, ConvertNone),
    rgb_blends!(VLC_CODEC_BGR24, PictureRgb24, ConvertNone),
    rgb_blends!(VLC_CODEC_RGBA, PictureRgba, ConvertNone),
    rgb_blends!(VLC_CODEC_ARGB, PictureRgba, ConvertNone),
    rgb_blends!(VLC_CODEC_BGRA, PictureBgra, ConvertNone),
    rgb_blends!(VLC_CODEC_ABGR, PictureBgra, ConvertNone),
    rgb_blends!(VLC_CODEC_RGBX, PictureRgb32, ConvertNone),
    rgb_blends!(VLC_CODEC_XRGB, PictureRgb32, ConvertNone),
    rgb_blends!(VLC_CODEC_BGRX, PictureRgb32, ConvertNone),
    rgb_blends!(VLC_CODEC_XBGR, PictureRgb32, ConvertNone),

    yuv_blends!(VLC_CODEC_I410, PictureI410_8, ConvertNone),
    yuv_blends!(VLC_CODEC_I411, PictureI411_8, ConvertNone),
    yuv_blends!(VLC_CODEC_YV12, PictureYv12, ConvertNone),
    yuv_blends!(VLC_CODEC_NV12, PictureNv12, ConvertNone),
    yuv_blends!(VLC_CODEC_NV21, PictureNv21, ConvertNone),
    yuv_blends!(VLC_CODEC_I420, PictureI420_8, ConvertNone),

    #[cfg(target_endian = "big")]
    yuv_blends!(VLC_CODEC_I420_9B, PictureI420_16, Convert8To9Bits),
    #[cfg(target_endian = "big")]
    yuv_blends!(VLC_CODEC_I420_10B, PictureI420_16, Convert8To10Bits),
    #[cfg(not(target_endian = "big"))]
    yuv_blends!(VLC_CODEC_I420_9L, PictureI420_16, Convert8To9Bits),
    #[cfg(not(target_endian = "big"))]
    yuv_blends!(VLC_CODEC_I420_10L, PictureI420_16, Convert8To10Bits),

    yuv_blends!(VLC_CODEC_I422, PictureI422_8, ConvertNone),

    #[cfg(target_endian = "big")]
    yuv_blends!(VLC_CODEC_I422_9B, PictureI422_16, Convert8To9Bits),
    #[cfg(target_endian = "big")]
    yuv_blends!(VLC_CODEC_I422_10B, PictureI422_16, Convert8To10Bits),
    #[cfg(target_endian = "big")]
    yuv_blends!(VLC_CODEC_I422_16B, PictureI422_16, Convert8To16Bits),
    #[cfg(not(target_endian = "big"))]
    yuv_blends!(VLC_CODEC_I422_9L, PictureI422_16, Convert8To9Bits),
    #[cfg(not(target_endian = "big"))]
    yuv_blends!(VLC_CODEC_I422_10L, PictureI422_16, Convert8To10Bits),
    #[cfg(not(target_endian = "big"))]
    yuv_blends!(VLC_CODEC_I422_16L, PictureI422_16, Convert8To16Bits),

    yuv_blends!(VLC_CODEC_I444, PictureI444_8, ConvertNone),

    #[cfg(target_endian = "big")]
    yuv_blends!(VLC_CODEC_I444_9B, PictureI444_16, Convert8To9Bits),
    #[cfg(target_endian = "big")]
    yuv_blends!(VLC_CODEC_I444_10B, PictureI444_16, Convert8To10Bits),
    #[cfg(target_endian = "big")]
    yuv_blends!(VLC_CODEC_I444_16B, PictureI444_16, Convert8To16Bits),
    #[cfg(not(target_endian = "big"))]
    yuv_blends!(VLC_CODEC_I444_9L, PictureI444_16, Convert8To9Bits),
    #[cfg(not(target_endian = "big"))]
    yuv_blends!(VLC_CODEC_I444_10L, PictureI444_16, Convert8To10Bits),
    #[cfg(not(target_endian = "big"))]
    yuv_blends!(VLC_CODEC_I444_16L, PictureI444_16, Convert8To16Bits),

    yuv_blends!(VLC_CODEC_YUYV, PictureYuyv, ConvertNone),
    yuv_blends!(VLC_CODEC_UYVY, PictureUyvy, ConvertNone),
    yuv_blends!(VLC_CODEC_YVYU, PictureYvyu, ConvertNone),
    yuv_blends!(VLC_CODEC_VYUY, PictureVyuy, ConvertNone),
];

/// Alpha-blending video filter instance (`filter_t` + `filter_sys_t`).
pub struct BlendFilter {
    fmt_in: VideoFormat,
    fmt_out: VideoFormat,
    blend_fn: BlendFn,
}

impl BlendFilter {
    /// Opens the blending filter for the given input and output video formats (`Open`).
    pub fn open(fmt_in: &VideoFormat, fmt_out: &VideoFormat) -> VlcResult<Self> {
        let src = fmt_in.chroma;
        let dst = fmt_out.chroma;

        let blend_fn = BLENDS
            .iter()
            .flatten()
            .rfind(|entry| entry.src == src && entry.dst == dst)
            .map(|entry| entry.blend)
            .ok_or_else(|| {
                VlcError::Generic(format!(
                    "no matching alpha blending routine (chroma: {src} -> {dst})"
                ))
            })?;

        Ok(Self {
            fmt_in: fmt_in.clone(),
            fmt_out: fmt_out.clone(),
            blend_fn,
        })
    }

    /// Blends `src` onto `dst` at `(x_offset, y_offset)` with global `alpha` (`DoBlend`).
    pub fn blend(
        &self,
        dst: &mut Picture,
        src: &Picture,
        x_offset: i32,
        y_offset: i32,
        alpha: i32,
    ) -> VlcResult<()> {
        if x_offset < 0 || y_offset < 0 {
            return Err(VlcError::InvalidArg(
                "Blend cannot process negative offsets".into(),
            ));
        }

        let width = (self.fmt_out.visible_width as i64 - x_offset as i64)
            .min(self.fmt_in.visible_width as i64);
        let height = (self.fmt_out.visible_height as i64 - y_offset as i64)
            .min(self.fmt_in.visible_height as i64);
        if width <= 0 || height <= 0 || alpha <= 0 {
            return Ok(());
        }

        (self.blend_fn)(
            dst,
            self.fmt_out.x_offset as usize + x_offset as usize,
            self.fmt_out.y_offset as usize + y_offset as usize,
            src,
            self.fmt_in.x_offset as usize,
            self.fmt_in.y_offset as usize,
            width as usize,
            height as usize,
            alpha,
        )
    }

    /// Closes the blending filter (`Close`).
    pub fn close(self) {
        drop(self);
    }

    /// Returns the configured input format.
    pub fn fmt_in(&self) -> &VideoFormat {
        &self.fmt_in
    }

    /// Returns the configured output format.
    pub fn fmt_out(&self) -> &VideoFormat {
        &self.fmt_out
    }

    /// Returns the number of registered `(dst, src)` blending routines.
    pub fn supported_pair_count() -> usize {
        BLENDS.len() * 3
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_div255_and_color_math() {
        assert_eq!(div255(0), 0);
        assert_eq!(div255(255 * 255), 255);
        for a in 0..=255u32 {
            assert_eq!(div255(a * 255), a);
        }

        let (y, u, v) = rgb_to_yuv(255, 0, 0);
        let (r, g, b) = yuv_to_rgb(y, u, v);
        assert!((r - 255).abs() <= 2);
        assert!(g <= 2);
        assert!(b <= 2);
    }

    #[test]
    fn test_open_rejects_unsupported_and_negative_offset() {
        let unsupported_in = VideoFormat::new(VLC_CODEC_I420, 4, 4);
        let fmt_out = VideoFormat::new(VLC_CODEC_RGBA, 4, 4);
        assert!(BlendFilter::open(&unsupported_in, &fmt_out).is_err());

        let fmt_in = VideoFormat::new(VLC_CODEC_RGBA, 2, 2);
        let filter = BlendFilter::open(&fmt_in, &fmt_out).expect("RGBA->RGBA must open");
        let mut dst = Picture::new(fmt_out, vec![Plane::new(4 * 4, 4)]);
        let src = Picture::new(fmt_in, vec![Plane::new(2 * 4, 2)]);
        assert!(filter.blend(&mut dst, &src, -1, 0, 255).is_err());
        filter.close();
    }

    #[test]
    fn test_blend_rgba_onto_rgba_with_offset() {
        let fmt_in = VideoFormat::new(VLC_CODEC_RGBA, 2, 1);
        let fmt_out = VideoFormat::new(VLC_CODEC_RGBA, 4, 2);
        let filter = BlendFilter::open(&fmt_in, &fmt_out).unwrap();

        let mut dst_plane = Plane::new(4 * 4, 2);
        // Set destination pixel (1, 1) to opaque blue (0, 0, 200, 255).
        let idx = 1 * dst_plane.pitch + 1 * 4;
        dst_plane.pixels[idx..idx + 4].copy_from_slice(&[0, 0, 200, 255]);
        let mut dst = Picture::new(fmt_out, vec![dst_plane]);

        let mut src_plane = Plane::new(2 * 4, 1);
        // Source pixel (0, 0): full-alpha red; pixel (1, 0): transparent green.
        src_plane.pixels[0..4].copy_from_slice(&[200, 0, 0, 255]);
        src_plane.pixels[4..8].copy_from_slice(&[0, 200, 0, 0]);
        let src = Picture::new(fmt_in, vec![src_plane]);

        filter.blend(&mut dst, &src, 1, 1, 255).unwrap();
        assert_eq!(&dst.planes[0].pixels[idx..idx + 4], &[200, 0, 0, 255]);
        // Adjacent pixel (2, 1) had alpha=0 in source so remains unchanged.
        assert_eq!(&dst.planes[0].pixels[idx + 4..idx + 8], &[0, 0, 0, 0]);
    }

    #[test]
    fn test_blend_yuvp_onto_i420_and_rgb565() {
        let mut palette_entries = vec![[0u8; 4]; 2];
        palette_entries[1] = [200, 128, 128, 255];
        let mut fmt_in = VideoFormat::new(VLC_CODEC_YUVP, 2, 2);
        fmt_in.palette = Some(VideoPalette::new(palette_entries));

        let fmt_i420 = VideoFormat::new(VLC_CODEC_I420, 4, 4);
        let filter_yuv = BlendFilter::open(&fmt_in, &fmt_i420).unwrap();

        let mut dst_yuv = Picture::new(
            fmt_i420,
            vec![Plane::new(4, 4), Plane::new(2, 2), Plane::new(2, 2)],
        );
        let mut src_yuvp = Plane::new(2, 2);
        src_yuvp.pixels.fill(1);
        let src = Picture::new(fmt_in.clone(), vec![src_yuvp]);

        filter_yuv.blend(&mut dst_yuv, &src, 0, 0, 255).unwrap();
        assert_eq!(dst_yuv.planes[0].pixels[0], 200);
        assert_eq!(dst_yuv.planes[1].pixels[0], 128);
        assert_eq!(dst_yuv.planes[2].pixels[0], 128);

        let fmt_565 = VideoFormat::new(VLC_CODEC_RGB565, 2, 2);
        let filter_565 = BlendFilter::open(&fmt_in, &fmt_565).unwrap();
        let mut dst_565 = Picture::new(fmt_565, vec![Plane::new(4, 2)]);
        filter_565.blend(&mut dst_565, &src, 0, 0, 255).unwrap();
        let px = u16::from_ne_bytes([dst_565.planes[0].pixels[0], dst_565.planes[0].pixels[1]]);
        assert_ne!(px, 0);
    }

    #[test]
    fn test_blend_table_all_three_sources_and_count() {
        assert_eq!(BlendFilter::supported_pair_count(), 102);

        for dst_chroma in [VLC_CODEC_RGBA, VLC_CODEC_I420, VLC_CODEC_NV12, VLC_CODEC_YUYV] {
            let fmt_out = VideoFormat::new(dst_chroma, 4, 4);
            for src_chroma in [VLC_CODEC_YUVA, VLC_CODEC_RGBA, VLC_CODEC_YUVP] {
                let fmt_in = VideoFormat::new(src_chroma, 2, 2);
                assert!(
                    BlendFilter::open(&fmt_in, &fmt_out).is_ok(),
                    "expected {src_chroma} -> {dst_chroma} to be registered"
                );
            }
        }
    }
}
