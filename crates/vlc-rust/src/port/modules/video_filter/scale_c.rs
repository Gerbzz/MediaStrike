//! Pure-Rust port of `videolan/vlc` `modules/video_filter/scale.c`.
//!
//! Video scaling module for YUVP/A, I420/YV12, and packed 32-bit RGB/RGBA
//! pictures using a 16.16 fixed-point nearest-neighbour algorithm.
//!
//! Upstream provenance:
//! - Source: `modules/video_filter/scale.c` (~188 LOC)
//! - Copyright (C) 2003-2007 VLC authors and VideoLAN
//! - Authors: Gildas Bazin <gbazin@videolan.org>,
//!            Antoine Cellerier <dionoea @t videolan dot org>
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later; compatible with GPL-2.0-or-later)

use crate::prelude::*;

/// Module description string (`set_description( N_("Video scaling filter") )`).
pub const MODULE_DESCRIPTION: &str = "Video scaling filter";

/// Module capability (`set_callback_video_converter`).
pub const MODULE_CAPABILITY: &str = "video converter";

/// Module priority score (`set_callback_video_converter( OpenFilter, 10 )`).
pub const MODULE_SCORE: i32 = 10;

/// Fixed-point fractional shift (`#define SHIFT_SIZE 16`).
pub const SHIFT_SIZE: usize = 16;

// Supported VLC chroma FOURCC codes from `include/vlc_fourcc.h`.
pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");

// Packed 32-bit RGBX chromas (`CASE_PACKED_RGBX` in `filter_picture.h`).
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");

// Packed 32-bit RGBA chromas (`CASE_PACKED_RGBA` in `filter_picture.h`).
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");

/// Picture orientation (`video_orientation_t` in `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

/// Video format description (`video_format_t` subset used by `scale.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub orientation: VideoOrientation,
}

impl VideoFormat {
    /// Initializes a `VideoFormat` with the given chroma and dimensions.
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            x_offset: 0,
            y_offset: 0,
            visible_width: width,
            visible_height: height,
            sar_num: 1,
            sar_den: 1,
            orientation: VideoOrientation::TopLeft,
        }
    }

    /// Checks whether two video formats have the same chroma (`video_format_IsSameChroma`).
    pub fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma == other.chroma
    }
}

/// Description of a planar graphic field (`plane_t` in `include/vlc_picture.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    /// Allocates a zeroed plane buffer with the given geometry.
    pub fn new(
        lines: usize,
        pitch: usize,
        pixel_pitch: usize,
        visible_lines: usize,
        visible_pitch: usize,
    ) -> Self {
        Self {
            pixels: vec![0u8; lines.saturating_mul(pitch)],
            lines,
            pitch,
            pixel_pitch,
            visible_lines,
            visible_pitch,
        }
    }
}

/// Video picture (`picture_t` in `include/vlc_picture.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
    pub force: bool,
    pub still: bool,
    pub progressive: bool,
    pub top_field_first: bool,
    pub multiview_left_eye: bool,
    pub nb_fields: u32,
}

impl Picture {
    /// Allocates a new picture matching `format` for chromas supported by `scale.c`.
    pub fn new_from_format(format: &VideoFormat) -> VlcResult<Self> {
        let w = format.width as usize;
        let h = format.height as usize;
        let vw = format.visible_width as usize;
        let vh = format.visible_height as usize;

        let planes = if is_packed_rgb32(format.chroma) {
            vec![Plane::new(h, w.saturating_mul(4), 4, vh, vw.saturating_mul(4))]
        } else if format.chroma == VLC_CODEC_YUVP {
            vec![Plane::new(h, w, 1, vh, vw)]
        } else if format.chroma == VLC_CODEC_YUVA {
            vec![
                Plane::new(h, w, 1, vh, vw),
                Plane::new(h, w, 1, vh, vw),
                Plane::new(h, w, 1, vh, vw),
                Plane::new(h, w, 1, vh, vw),
            ]
        } else if format.chroma == VLC_CODEC_I420 || format.chroma == VLC_CODEC_YV12 {
            let cw = w.div_ceil(2);
            let ch = h.div_ceil(2);
            let cvw = vw.div_ceil(2);
            let cvh = vh.div_ceil(2);
            vec![
                Plane::new(h, w, 1, vh, vw),
                Plane::new(ch, cw, 1, cvh, cvw),
                Plane::new(ch, cw, 1, cvh, cvw),
            ]
        } else {
            return Err(VlcError::InvalidArg(format!(
                "unsupported chroma for picture allocation: {}",
                format.chroma
            )));
        };

        Ok(Self {
            format: format.clone(),
            planes,
            date: VLC_TICK_INVALID,
            force: false,
            still: false,
            progressive: false,
            top_field_first: false,
            multiview_left_eye: false,
            nb_fields: 2,
        })
    }

    /// Copies dynamic and management picture properties (`picture_CopyProperties`).
    pub fn copy_properties(&mut self, src: &Self) {
        self.date = src.date;
        self.force = src.force;
        self.still = src.still;
        self.progressive = src.progressive;
        self.top_field_first = src.top_field_first;
        self.multiview_left_eye = src.multiview_left_eye;
        self.nb_fields = src.nb_fields;
    }
}

/// Returns `true` if `chroma` belongs to `CASE_PACKED_RGB32`.
pub const fn is_packed_rgb32(chroma: VlcFourcc) -> bool {
    matches!(
        chroma,
        VLC_CODEC_RGBX
            | VLC_CODEC_XRGB
            | VLC_CODEC_BGRX
            | VLC_CODEC_XBGR
            | VLC_CODEC_RGBA
            | VLC_CODEC_ARGB
            | VLC_CODEC_BGRA
            | VLC_CODEC_ABGR
    )
}

/// Returns `true` if `chroma` is supported by `scale.c`.
pub const fn is_supported_chroma(chroma: VlcFourcc) -> bool {
    matches!(
        chroma,
        VLC_CODEC_YUVP | VLC_CODEC_YUVA | VLC_CODEC_I420 | VLC_CODEC_YV12
    ) || is_packed_rgb32(chroma)
}

/// Reduces `nom / den` to lowest terms bounded by `max` (`vlc_ureduce`).
///
/// Returns `(reduced_num, reduced_den, exact)`.
pub fn vlc_ureduce(mut nom: u64, mut den: u64, mut max: u64) -> (u32, u32, bool) {
    let mut exact = true;

    if den == 0 {
        return (0, 1, true);
    }

    let mut gcd = nom;
    let mut b = den;
    while b != 0 {
        let r = gcd % b;
        gcd = b;
        b = r;
    }
    nom /= gcd;
    den /= gcd;

    if max == 0 || max > u32::MAX as u64 {
        max = u32::MAX as u64;
    }

    if nom > max || den > max {
        let mut a0_num = 0u64;
        let mut a0_den = 1u64;
        let mut a1_num = 1u64;
        let mut a1_den = 0u64;
        exact = false;

        loop {
            let x = nom / den;
            if x > max {
                break;
            }
            let a2n = x.saturating_mul(a1_num).saturating_add(a0_num);
            let a2d = x.saturating_mul(a1_den).saturating_add(a0_den);
            if a2n > max || a2d > max {
                break;
            }

            nom %= den;
            a0_num = a1_num;
            a0_den = a1_den;
            a1_num = a2n;
            a1_den = a2d;
            if nom == 0 {
                break;
            }
            core::mem::swap(&mut nom, &mut den);
        }

        nom = a1_num;
        den = a1_den;

        if den == 0 {
            nom = max;
            den = 1;
        }
    }

    (nom as u32, den as u32, exact)
}

/// Computes crop and SAR properties when scaling `src` into `dst` (`video_format_ScaleCropAr`).
pub fn video_format_scale_crop_ar(dst: &mut VideoFormat, src: &VideoFormat) {
    if src.width == 0 || src.height == 0 || dst.width == 0 || dst.height == 0 {
        return;
    }

    dst.x_offset = ((src.x_offset as u64 * dst.width as u64) / src.width as u64) as u32;
    dst.y_offset = ((src.y_offset as u64 * dst.height as u64) / src.height as u64) as u32;
    dst.visible_width = ((src.visible_width as u64 * dst.width as u64) / src.width as u64) as u32;
    dst.visible_height =
        ((src.visible_height as u64 * dst.height as u64) / src.height as u64) as u32;

    let (sar_num, sar_den, _) = vlc_ureduce(
        (dst.sar_num as u64).saturating_mul(src.width as u64),
        (dst.sar_den as u64).saturating_mul(dst.width as u64),
        65536,
    );
    let (sar_num, sar_den, _) = vlc_ureduce(
        (sar_num as u64).saturating_mul(dst.height as u64),
        (sar_den as u64).saturating_mul(src.height as u64),
        65536,
    );
    dst.sar_num = sar_num;
    dst.sar_den = sar_den;
}

/// Nearest-neighbour video scaling filter state (`filter_t` configured by `OpenFilter`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ScaleFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
}

impl ScaleFilter {
    /// Probes and opens the nearest-neighbour scaling filter (`OpenFilter`).
    pub fn open(fmt_in: &VideoFormat, fmt_out: &mut VideoFormat) -> VlcResult<Self> {
        if !is_supported_chroma(fmt_in.chroma) || !fmt_in.is_same_chroma(fmt_out) {
            return Err(VlcError::InvalidArg(format!(
                "unsupported or mismatched chroma: {} -> {}",
                fmt_in.chroma, fmt_out.chroma
            )));
        }

        if fmt_in.orientation != fmt_out.orientation {
            return Err(VlcError::Generic(
                "input and output orientations do not match".to_string(),
            ));
        }

        if fmt_in.width == 0 || fmt_in.height == 0 || fmt_out.width == 0 || fmt_out.height == 0 {
            return Err(VlcError::InvalidArg(
                "video dimensions must be non-zero".to_string(),
            ));
        }

        video_format_scale_crop_ar(fmt_out, fmt_in);

        Ok(Self {
            fmt_in: fmt_in.clone(),
            fmt_out: fmt_out.clone(),
        })
    }

    /// Scales `src` into an already allocated `dst` picture (`Filter`).
    pub fn filter_into(&mut self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        if self.fmt_in.width == 0
            || self.fmt_in.height == 0
            || self.fmt_out.width == 0
            || self.fmt_out.height == 0
        {
            return Err(VlcError::InvalidArg(
                "video dimensions must be non-zero".to_string(),
            ));
        }

        video_format_scale_crop_ar(&mut self.fmt_out, &self.fmt_in);

        let src_height = self.fmt_in.height as usize;
        let src_width = self.fmt_in.width as usize;
        let dst_height = self.fmt_out.height as usize;
        let dst_width = self.fmt_out.width as usize;

        let height_coef = (src_height << SHIFT_SIZE) / dst_height;
        let width_coef = (src_width << SHIFT_SIZE) / dst_width;
        let src_height_1 = src_height - 1;
        let src_width_1 = src_width - 1;

        let shift_height = dst_height / src_height;
        let shift_width = dst_width / src_width;
        let init_l = initial_fixed_offset(shift_height);
        let init_k = initial_fixed_offset(shift_width);

        if is_packed_rgb32(self.fmt_in.chroma) {
            let src_plane = src
                .planes
                .first()
                .ok_or_else(|| VlcError::InvalidArg("missing source RGB32 plane".to_string()))?;
            let dst_plane = dst.planes.first_mut().ok_or_else(|| {
                VlcError::InvalidArg("missing destination RGB32 plane".to_string())
            })?;

            scale_plane_rgb32(
                src_plane,
                dst_plane,
                src_width_1,
                src_height_1,
                width_coef,
                height_coef,
                init_k,
                init_l,
            )?;
        } else {
            if src.planes.len() < dst.planes.len() {
                return Err(VlcError::InvalidArg(format!(
                    "source has {} planes, destination expects {}",
                    src.planes.len(),
                    dst.planes.len()
                )));
            }

            for (src_plane, dst_plane) in src.planes.iter().zip(dst.planes.iter_mut()) {
                scale_plane_u8(
                    src_plane,
                    dst_plane,
                    src_width_1,
                    src_height_1,
                    width_coef,
                    height_coef,
                    init_k,
                    init_l,
                )?;
            }
        }

        Ok(())
    }

    /// Allocates an output picture from `self.fmt_out`, scales `src`, and copies properties
    /// (`VIDEO_FILTER_WRAPPER(Filter)`).
    pub fn filter(&mut self, src: &Picture) -> VlcResult<Picture> {
        let mut out = Picture::new_from_format(&self.fmt_out)?;
        self.filter_into(src, &mut out)?;
        out.copy_properties(src);
        Ok(out)
    }
}

#[inline]
const fn initial_fixed_offset(shift: usize) -> usize {
    if shift <= SHIFT_SIZE {
        1usize << (SHIFT_SIZE - shift)
    } else {
        0
    }
}

#[allow(clippy::too_many_arguments)]
fn scale_plane_u8(
    src: &Plane,
    dst: &mut Plane,
    src_width_1: usize,
    src_height_1: usize,
    width_coef: usize,
    height_coef: usize,
    init_k: usize,
    init_l: usize,
) -> VlcResult<()> {
    let dst_visible_lines = dst.visible_lines;
    let dst_visible_pitch = dst.visible_pitch;
    let dst_pitch = dst.pitch;
    let src_pitch = src.pitch;

    if dst_visible_pitch > dst_pitch {
        return Err(VlcError::InvalidArg(
            "destination visible pitch exceeds plane pitch".to_string(),
        ));
    }
    if dst_visible_lines == 0 || dst_visible_pitch == 0 {
        return Ok(());
    }
    if src_pitch == 0 || src.pixels.is_empty() {
        return Err(VlcError::InvalidArg(
            "source plane must have non-zero pitch and pixel buffer".to_string(),
        ));
    }

    let required_dst_len = (dst_visible_lines - 1)
        .checked_mul(dst_pitch)
        .and_then(|v| v.checked_add(dst_visible_pitch))
        .ok_or_else(|| VlcError::InvalidArg("destination plane size overflow".to_string()))?;
    if dst.pixels.len() < required_dst_len {
        return Err(VlcError::InvalidArg(
            "destination plane buffer smaller than visible dimensions".to_string(),
        ));
    }

    let available_src_lines = src.pixels.len() / src_pitch;
    if available_src_lines == 0 {
        return Err(VlcError::InvalidArg(
            "source plane buffer smaller than one line".to_string(),
        ));
    }
    let max_src_y = src_height_1.min(available_src_lines - 1);
    let max_src_x = src_width_1.min(src_pitch - 1);

    let mut l = init_l;
    for y in 0..dst_visible_lines {
        let src_y = (l >> SHIFT_SIZE).min(max_src_y);
        let src_row_start = src_y * src_pitch;
        let dst_row_start = y * dst_pitch;

        let src_row = &src.pixels[src_row_start..src_row_start + src_pitch];
        let dst_row = &mut dst.pixels[dst_row_start..dst_row_start + dst_visible_pitch];

        let mut k = init_k;
        for dst_px in dst_row.iter_mut() {
            let src_x = (k >> SHIFT_SIZE).min(max_src_x);
            *dst_px = src_row[src_x];
            k += width_coef;
        }

        l += height_coef;
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn scale_plane_rgb32(
    src: &Plane,
    dst: &mut Plane,
    src_width_1: usize,
    src_height_1: usize,
    width_coef: usize,
    height_coef: usize,
    init_k: usize,
    init_l: usize,
) -> VlcResult<()> {
    let dst_visible_lines = dst.visible_lines;
    let dst_visible_pixels = dst.visible_pitch >> 2;
    let dst_stride_pixels = dst.pitch >> 2;
    let src_stride_pixels = src.pitch >> 2;

    if dst_visible_pixels > dst_stride_pixels {
        return Err(VlcError::InvalidArg(
            "destination visible pitch exceeds plane pitch".to_string(),
        ));
    }
    if dst_visible_lines == 0 || dst_visible_pixels == 0 {
        return Ok(());
    }
    if src_stride_pixels == 0 || src.pixels.len() < 4 {
        return Err(VlcError::InvalidArg(
            "source RGB32 plane must have non-zero stride and pixel buffer".to_string(),
        ));
    }

    let dst_pitch_bytes = dst_stride_pixels << 2;
    let dst_visible_bytes = dst_visible_pixels << 2;
    let src_pitch_bytes = src_stride_pixels << 2;

    let required_dst_len = (dst_visible_lines - 1)
        .checked_mul(dst_pitch_bytes)
        .and_then(|v| v.checked_add(dst_visible_bytes))
        .ok_or_else(|| VlcError::InvalidArg("destination RGB32 plane size overflow".to_string()))?;
    if dst.pixels.len() < required_dst_len {
        return Err(VlcError::InvalidArg(
            "destination RGB32 plane buffer smaller than visible dimensions".to_string(),
        ));
    }

    let available_src_lines = src.pixels.len() / src_pitch_bytes;
    if available_src_lines == 0 {
        return Err(VlcError::InvalidArg(
            "source RGB32 plane buffer smaller than one line".to_string(),
        ));
    }
    let max_src_y = src_height_1.min(available_src_lines - 1);
    let max_src_x = src_width_1.min(src_stride_pixels - 1);

    let mut l = init_l;
    for y in 0..dst_visible_lines {
        let src_y = (l >> SHIFT_SIZE).min(max_src_y);
        let src_row_start = src_y * src_pitch_bytes;
        let dst_row_start = y * dst_pitch_bytes;

        let src_row = &src.pixels[src_row_start..src_row_start + src_pitch_bytes];
        let dst_row = &mut dst.pixels[dst_row_start..dst_row_start + dst_visible_bytes];

        let mut k = init_k;
        for dst_px in dst_row.chunks_exact_mut(4) {
            let src_x = (k >> SHIFT_SIZE).min(max_src_x);
            let src_off = src_x * 4;
            dst_px.copy_from_slice(&src_row[src_off..src_off + 4]);
            k += width_coef;
        }

        l += height_coef;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_filter_validates_chroma_and_orientation_and_updates_crop_ar() {
        let mut fmt_in = VideoFormat::new(VLC_CODEC_I420, 640, 480);
        fmt_in.x_offset = 16;
        fmt_in.y_offset = 8;
        fmt_in.visible_width = 608;
        fmt_in.visible_height = 464;
        fmt_in.sar_num = 1;
        fmt_in.sar_den = 1;

        let mut fmt_out = VideoFormat::new(VLC_CODEC_I420, 320, 240);
        let filter = ScaleFilter::open(&fmt_in, &mut fmt_out).expect("I420 scale should open");
        assert_eq!(filter.fmt_out.x_offset, 8);
        assert_eq!(filter.fmt_out.y_offset, 4);
        assert_eq!(filter.fmt_out.visible_width, 304);
        assert_eq!(filter.fmt_out.visible_height, 232);
        assert_eq!(filter.fmt_out.sar_num, 1);
        assert_eq!(filter.fmt_out.sar_den, 1);

        // Mismatched chroma -> InvalidArg
        let mut bad_chroma = VideoFormat::new(VLC_CODEC_YV12, 320, 240);
        assert!(matches!(
            ScaleFilter::open(&fmt_in, &mut bad_chroma),
            Err(VlcError::InvalidArg(_))
        ));

        // Mismatched orientation -> Generic
        let mut bad_orient = VideoFormat::new(VLC_CODEC_I420, 320, 240);
        bad_orient.orientation = VideoOrientation::BottomRight;
        assert!(matches!(
            ScaleFilter::open(&fmt_in, &mut bad_orient),
            Err(VlcError::Generic(_))
        ));

        // Unsupported chroma -> InvalidArg
        let unsupported_in = VideoFormat::new(VlcFourcc::from_bytes(*b"NV12"), 640, 480);
        let mut unsupported_out = VideoFormat::new(VlcFourcc::from_bytes(*b"NV12"), 320, 240);
        assert!(matches!(
            ScaleFilter::open(&unsupported_in, &mut unsupported_out),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn scale_yuvp_upscale_2x_and_copy_properties() {
        let fmt_in = VideoFormat::new(VLC_CODEC_YUVP, 2, 2);
        let mut fmt_out = VideoFormat::new(VLC_CODEC_YUVP, 4, 4);
        let mut filter = ScaleFilter::open(&fmt_in, &mut fmt_out).unwrap();

        let mut src = Picture::new_from_format(&fmt_in).unwrap();
        src.planes[0].pixels = vec![10, 20, 30, 40];
        src.date = 123_456;
        src.progressive = true;
        src.nb_fields = 1;

        let out = filter.filter(&src).unwrap();
        assert_eq!(out.date, 123_456);
        assert!(out.progressive);
        assert_eq!(out.nb_fields, 1);

        // With 2x2 -> 4x4: shift=2 => init=1<<14 (0.25), coef=0.5 => x/y indices: 0, 0, 1, 1
        assert_eq!(
            out.planes[0].pixels,
            vec![
                10, 10, 20, 20,
                10, 10, 20, 20,
                30, 30, 40, 40,
                30, 30, 40, 40,
            ]
        );
    }

    #[test]
    fn scale_packed_rgb32_downscale_preserves_4byte_pixels() {
        let fmt_in = VideoFormat::new(VLC_CODEC_RGBA, 4, 4);
        let mut fmt_out = VideoFormat::new(VLC_CODEC_RGBA, 2, 2);
        let mut filter = ScaleFilter::open(&fmt_in, &mut fmt_out).unwrap();

        let mut src = Picture::new_from_format(&fmt_in).unwrap();
        for y in 0..4u8 {
            for x in 0..4u8 {
                let idx = (y as usize * 4 + x as usize) * 4;
                src.planes[0].pixels[idx..idx + 4].copy_from_slice(&[x, y, x + y, 255]);
            }
        }

        let out = filter.filter(&src).unwrap();
        // 4x4 -> 2x2: shift=0 => init=1<<16 (1.0), coef=2<<16 (2.0) => indices 1 and 3
        assert_eq!(
            out.planes[0].pixels,
            vec![
                1, 1, 2, 255, 3, 1, 4, 255,
                1, 3, 4, 255, 3, 3, 6, 255,
            ]
        );
    }

    #[test]
    fn scale_large_upscale_does_not_underflow_shift() {
        let fmt_in = VideoFormat::new(VLC_CODEC_XRGB, 1, 1);
        let mut fmt_out = VideoFormat::new(VLC_CODEC_XRGB, 20, 20);
        let mut filter = ScaleFilter::open(&fmt_in, &mut fmt_out).unwrap();

        let mut src = Picture::new_from_format(&fmt_in).unwrap();
        src.planes[0].pixels = vec![0xAA, 0xBB, 0xCC, 0xFF];

        let out = filter.filter(&src).unwrap();
        assert_eq!(out.planes[0].pixels.len(), 20 * 20 * 4);
        for px in out.planes[0].pixels.chunks_exact(4) {
            assert_eq!(px, &[0xAA, 0xBB, 0xCC, 0xFF]);
        }
    }
}
