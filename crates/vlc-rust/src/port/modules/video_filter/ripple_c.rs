//! Pure-Rust port of `videolan/vlc` `modules/video_filter/ripple.c`.
//!
//! Ripple video effect filter: copies the upper 4/5 of each plane unchanged and
//! renders a horizontally rippled, vertically reflected water-surface effect in
//! the bottom 1/5 of the frame, filling shifted edges with plane-appropriate
//! black/neutral pixel values.
//!
//! # Upstream Provenance
//! - Source file: `modules/video_filter/ripple.c` (and chroma macros from
//!   `modules/video_filter/filter_picture.h` / `include/vlc_fourcc.h`)
//! - Copyright (C) 2000-2006 VLC authors and VideoLAN
//! - Authors: Samuel Hocevar, Antoine Cellerier
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::time::Instant;

use crate::prelude::*;

/// Module description string from `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "Ripple video filter";
/// Module short name from `set_shortname()`.
pub const MODULE_SHORTNAME: &str = "Ripple";
/// Module shortcut from `add_shortcut()`.
pub const MODULE_SHORTCUT: &str = "ripple";
/// Module subcategory identifier from `set_subcategory()`.
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VFILTER";

/// Luma plane index (`Y_PLANE` in `vlc_picture.h`).
pub const Y_PLANE: usize = 0;

// Planar 8-bit YUV FourCCs (`CASE_PLANAR_YUV` in `filter_picture.h`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");

// Planar 10-bit YUV FourCCs (`CASE_PLANAR_YUV10` in `filter_picture.h`).
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I0AB");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I4AB");

// Packed 4:2:2 YUV FourCCs (`CASE_PACKED_YUV_422` in `filter_picture.h`).
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");

// Additional common VLC video FourCCs for chroma plane-count lookup.
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_RGB32: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_RGB16: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_RGB15: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");

/// Returns the number of planes for known VLC pixel formats (`vlc_fourcc_GetChromaDescription`).
///
/// Returns `0` for null/zero or non-pixel/opaque chromas, matching the
/// `p_chroma->plane_count == 0` guard in `Create()`.
pub const fn chroma_plane_count(chroma: VlcFourcc) -> usize {
    match chroma {
        VLC_CODEC_YUVA => 4,
        VLC_CODEC_I420
        | VLC_CODEC_YV12
        | VLC_CODEC_I411
        | VLC_CODEC_I410
        | VLC_CODEC_I444
        | VLC_CODEC_I422
        | VLC_CODEC_I420_10L
        | VLC_CODEC_I420_10B
        | VLC_CODEC_I444_10L
        | VLC_CODEC_I444_10B => 3,
        VLC_CODEC_NV12 | VLC_CODEC_NV21 => 2,
        VLC_CODEC_UYVY
        | VLC_CODEC_YUYV
        | VLC_CODEC_YVYU
        | VLC_CODEC_GREY
        | VLC_CODEC_RGB24
        | VLC_CODEC_RGB32
        | VLC_CODEC_RGBA
        | VLC_CODEC_ARGB
        | VLC_CODEC_BGRA
        | VLC_CODEC_ABGR
        | VLC_CODEC_RGB16
        | VLC_CODEC_RGB15 => 1,
        _ => 0,
    }
}

/// Returns `true` if `chroma` belongs to `CASE_PLANAR_YUV10`.
pub const fn is_planar_yuv10(chroma: VlcFourcc) -> bool {
    matches!(
        chroma,
        VLC_CODEC_I420_10L | VLC_CODEC_I420_10B | VLC_CODEC_I444_10L | VLC_CODEC_I444_10B
    )
}

/// Returns `true` if `chroma` belongs to `CASE_PACKED_YUV_422`.
pub const fn is_packed_yuv_422(chroma: VlcFourcc) -> bool {
    matches!(chroma, VLC_CODEC_UYVY | VLC_CODEC_YUYV | VLC_CODEC_YVYU)
}

/// Returns `true` if `chroma` belongs to `CASE_PLANAR_YUV`.
pub const fn is_planar_yuv(chroma: VlcFourcc) -> bool {
    matches!(
        chroma,
        VLC_CODEC_I420
            | VLC_CODEC_YV12
            | VLC_CODEC_I411
            | VLC_CODEC_I410
            | VLC_CODEC_I444
            | VLC_CODEC_YUVA
            | VLC_CODEC_I422
    )
}

/// Geometry metadata for a single video plane (`plane_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaneLayout {
    /// Byte stride between consecutive lines (`i_pitch`).
    pub pitch: usize,
    /// Number of visible scanlines (`i_visible_lines`).
    pub visible_lines: usize,
    /// Number of visible bytes per scanline (`i_visible_pitch`).
    pub visible_pitch: usize,
    /// Bytes per pixel (`i_pixel_pitch`).
    pub pixel_pitch: usize,
}

impl PlaneLayout {
    /// Validates basic invariants required by the ripple line copier.
    pub fn validate(&self) -> VlcResult<()> {
        if self.pixel_pitch == 0 {
            return Err(VlcError::InvalidArg("plane pixel_pitch must be > 0".into()));
        }
        if self.visible_pitch > self.pitch {
            return Err(VlcError::InvalidArg(
                "plane visible_pitch exceeds pitch".into(),
            ));
        }
        Ok(())
    }

    /// Minimum byte slice length needed to cover `visible_lines` scanlines.
    pub fn required_bytes(&self) -> Option<usize> {
        if self.visible_lines == 0 {
            Some(0)
        } else {
            self.visible_lines
                .checked_sub(1)?
                .checked_mul(self.pitch)?
                .checked_add(self.visible_pitch)
        }
    }
}

/// Read-only view of one video plane (`plane_t` input).
#[derive(Debug)]
pub struct PicturePlane<'a> {
    pub pixels: &'a [u8],
    pub layout: PlaneLayout,
}

/// Mutable view of one video plane (`plane_t` output).
#[derive(Debug)]
pub struct PicturePlaneMut<'a> {
    pub pixels: &'a mut [u8],
    pub layout: PlaneLayout,
}

/// Owned video plane buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedPlane {
    pub pixels: Vec<u8>,
    pub layout: PlaneLayout,
}

impl OwnedPlane {
    /// Allocates a zeroed plane buffer matching `layout`.
    pub fn new(layout: PlaneLayout) -> VlcResult<Self> {
        layout.validate()?;
        let len = layout
            .visible_lines
            .checked_mul(layout.pitch)
            .ok_or_else(|| VlcError::InvalidArg("plane dimensions overflow".into()))?;
        Ok(Self {
            pixels: vec![0u8; len],
            layout,
        })
    }

    /// Borrows this plane as an immutable `PicturePlane`.
    pub fn as_plane(&self) -> PicturePlane<'_> {
        PicturePlane {
            pixels: &self.pixels,
            layout: self.layout,
        }
    }

    /// Borrows this plane as a mutable `PicturePlaneMut`.
    pub fn as_plane_mut(&mut self) -> PicturePlaneMut<'_> {
        PicturePlaneMut {
            pixels: &mut self.pixels,
            layout: self.layout,
        }
    }
}

/// Owned multi-plane picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub chroma: VlcFourcc,
    pub planes: Vec<OwnedPlane>,
}

/// Internal filter state (`filter_sys_t` in `ripple.c`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilterSys {
    pub f_angle: f64,
    pub last_date: VlcTick,
}

impl Default for FilterSys {
    fn default() -> Self {
        Self {
            f_angle: 0.0,
            last_date: VLC_TICK_INVALID,
        }
    }
}

/// Ripple video filter instance corresponding to `filter_t` + `filter_sys_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct RippleFilter {
    pub chroma: VlcFourcc,
    pub sys: FilterSys,
    start_instant: Instant,
}

impl RippleFilter {
    /// Allocates and initializes a ripple filter (`Create(filter_t *)` in `ripple.c`).
    pub fn create(chroma: VlcFourcc) -> VlcResult<Self> {
        if chroma_plane_count(chroma) == 0 {
            return Err(VlcError::Generic(format!(
                "unsupported chroma with 0 planes: {chroma}"
            )));
        }

        Ok(Self {
            chroma,
            sys: FilterSys::default(),
            start_instant: Instant::now(),
        })
    }

    /// Computes `(black_pixel, effective_pixel_pitch)` for a plane, matching the
    /// chroma switch in `Filter()` (`ripple.c` lines 123–146).
    pub const fn plane_pixel_config(
        chroma: VlcFourcc,
        plane_index: usize,
        plane_count: usize,
        pixel_pitch: usize,
    ) -> (u16, usize) {
        let is_planar_y = plane_count > 1 && plane_index == Y_PLANE;
        if is_planar_yuv10(chroma) {
            let black = if is_planar_y { 0x00 } else { 0x200 };
            (black, pixel_pitch)
        } else if is_packed_yuv_422(chroma) {
            // Quick hack to fix u/v inversion occurring with 2 byte pixel pitch.
            let effective_pitch = pixel_pitch.saturating_mul(2);
            let black = if is_planar_y { 0x00 } else { 0x80 };
            (black, effective_pitch)
        } else if is_planar_yuv(chroma) {
            let black = if is_planar_y { 0x00 } else { 0x80 };
            (black, pixel_pitch)
        } else {
            (0x00, pixel_pitch)
        }
    }

    /// Computes the horizontal byte offset for `line` in the bottom 1/5 ripple region.
    pub fn compute_line_offset(
        visible_pixels: usize,
        pixel_pitch: usize,
        angle: f64,
        line: usize,
        first_line: usize,
        num_lines: usize,
    ) -> isize {
        if num_lines == 0 || line < first_line {
            return 0;
        }
        let denom = (1 + line - first_line) as f64;
        let phase = angle + 2.0 * (line as f64) / denom;
        let amplitude = (line - first_line) as f64 / (num_lines as f64) / 8.0;
        let offset_pixels = (visible_pixels as f64) * phase.sin() * amplitude;
        (offset_pixels as i32 as isize).saturating_mul(pixel_pitch as isize)
    }

    /// Applies the ripple filter using an explicit monotonic timestamp (`now`).
    pub fn filter_at(
        &mut self,
        in_planes: &[PicturePlane<'_>],
        out_planes: &mut [PicturePlaneMut<'_>],
        now: VlcTick,
    ) -> VlcResult<()> {
        if in_planes.len() != out_planes.len() {
            return Err(VlcError::InvalidArg(format!(
                "plane count mismatch: in={}, out={}",
                in_planes.len(),
                out_planes.len()
            )));
        }

        // Matches: p_sys->f_angle -= 10.0f * secf_from_vlc_tick(p_sys->last_date - new_date);
        let delta_sec = (self.sys.last_date.saturating_sub(now)) as f64 / CLOCK_FREQ as f64;
        self.sys.f_angle -= 10.0_f64 * delta_sec;
        self.sys.last_date = now;
        let f_angle = self.sys.f_angle;

        let num_planes = in_planes.len();
        for (plane_idx, (src, dst)) in in_planes.iter().zip(out_planes.iter_mut()).enumerate() {
            process_plane(self.chroma, plane_idx, num_planes, f_angle, src, dst)?;
        }

        Ok(())
    }

    /// Applies the ripple filter using the filter's internal monotonic clock.
    pub fn filter(
        &mut self,
        in_planes: &[PicturePlane<'_>],
        out_planes: &mut [PicturePlaneMut<'_>],
    ) -> VlcResult<()> {
        let elapsed_us = self.start_instant.elapsed().as_micros();
        let now = VLC_TICK_0.saturating_add(i64::try_from(elapsed_us).unwrap_or(i64::MAX));
        self.filter_at(in_planes, out_planes, now)
    }

    /// Applies the ripple filter between owned `Picture` buffers at timestamp `now`.
    pub fn filter_pictures_at(
        &mut self,
        src: &Picture,
        dst: &mut Picture,
        now: VlcTick,
    ) -> VlcResult<()> {
        let in_planes: Vec<PicturePlane<'_>> =
            src.planes.iter().map(OwnedPlane::as_plane).collect();
        let mut out_planes: Vec<PicturePlaneMut<'_>> =
            dst.planes.iter_mut().map(OwnedPlane::as_plane_mut).collect();
        self.filter_at(&in_planes, &mut out_planes, now)
    }

    /// Applies the ripple filter between owned `Picture` buffers using the internal clock.
    pub fn filter_pictures(&mut self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        let in_planes: Vec<PicturePlane<'_>> =
            src.planes.iter().map(OwnedPlane::as_plane).collect();
        let mut out_planes: Vec<PicturePlaneMut<'_>> =
            dst.planes.iter_mut().map(OwnedPlane::as_plane_mut).collect();
        self.filter(&in_planes, &mut out_planes)
    }
}

fn process_plane(
    chroma: VlcFourcc,
    plane_index: usize,
    plane_count: usize,
    f_angle: f64,
    src: &PicturePlane<'_>,
    dst: &mut PicturePlaneMut<'_>,
) -> VlcResult<()> {
    src.layout.validate()?;
    dst.layout.validate()?;

    let num_lines = src.layout.visible_lines;
    let visible_pitch = src.layout.visible_pitch;
    if dst.layout.visible_lines < num_lines || dst.layout.visible_pitch < visible_pitch {
        return Err(VlcError::InvalidArg(
            "destination plane smaller than source visible area".into(),
        ));
    }

    let req_in = src
        .layout
        .required_bytes()
        .ok_or_else(|| VlcError::InvalidArg("source plane size overflow".into()))?;
    let req_out = dst
        .layout
        .required_bytes()
        .ok_or_else(|| VlcError::InvalidArg("destination plane size overflow".into()))?;
    if src.pixels.len() < req_in || dst.pixels.len() < req_out {
        return Err(VlcError::InvalidArg(
            "plane buffer shorter than required layout bytes".into(),
        ));
    }

    let (black_pixel, effective_pixel_pitch) =
        RippleFilter::plane_pixel_config(chroma, plane_index, plane_count, src.layout.pixel_pitch);
    if effective_pixel_pitch == 0 {
        return Err(VlcError::InvalidArg("effective pixel_pitch must be > 0".into()));
    }
    let visible_pixels = visible_pitch / effective_pixel_pitch;
    let first_line = num_lines * 4 / 5;

    let in_pitch = src.layout.pitch;
    let out_pitch = dst.layout.pitch;

    // Upper 4/5: direct scanline copy.
    for line in 0..first_line {
        let in_start = line * in_pitch;
        let out_start = line * out_pitch;
        dst.pixels[out_start..out_start + visible_pitch]
            .copy_from_slice(&src.pixels[in_start..in_start + visible_pitch]);
    }

    // Bottom 1/5: vertical reflection from `first_line` upwards with sinusoidal horizontal shift.
    for (step, line) in (first_line..num_lines).enumerate() {
        let in_line = first_line.saturating_sub(step);
        let in_start = in_line * in_pitch;
        let out_start = line * out_pitch;

        let in_row = &src.pixels[in_start..in_start + visible_pitch];
        let out_row = &mut dst.pixels[out_start..out_start + visible_pitch];

        let offset = RippleFilter::compute_line_offset(
            visible_pixels,
            effective_pixel_pitch,
            f_angle,
            line,
            first_line,
            num_lines,
        );

        if offset < 0 {
            let shift = (-offset) as usize;
            if shift >= visible_pitch {
                fill_black_pixel(out_row, black_pixel);
            } else {
                let copy_len = visible_pitch - shift;
                out_row[..copy_len].copy_from_slice(&in_row[shift..visible_pitch]);
                fill_black_pixel(&mut out_row[copy_len..visible_pitch], black_pixel);
            }
        } else if offset > 0 {
            let shift = offset as usize;
            if shift >= visible_pitch {
                fill_black_pixel(out_row, black_pixel);
            } else {
                let copy_len = visible_pitch - shift;
                out_row[shift..visible_pitch].copy_from_slice(&in_row[..copy_len]);
                fill_black_pixel(&mut out_row[..shift], black_pixel);
            }
        } else {
            out_row.copy_from_slice(in_row);
        }
    }

    Ok(())
}

fn fill_black_pixel(dst: &mut [u8], black_pixel: u16) {
    if black_pixel > 0xFF {
        let bytes = black_pixel.to_ne_bytes();
        for chunk in dst.chunks_exact_mut(2) {
            chunk[0] = bytes[0];
            chunk[1] = bytes[1];
        }
    } else {
        dst.fill(black_pixel as u8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_rejects_zero_plane_chroma_and_initializes_state() {
        let err = RippleFilter::create(VlcFourcc(0)).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        let filter = RippleFilter::create(VLC_CODEC_I420).expect("I420 should succeed");
        assert_eq!(filter.chroma, VLC_CODEC_I420);
        assert_eq!(filter.sys.f_angle, 0.0);
        assert_eq!(filter.sys.last_date, VLC_TICK_INVALID);
    }

    #[test]
    fn plane_pixel_config_matches_vlc_chroma_cases() {
        assert_eq!(
            RippleFilter::plane_pixel_config(VLC_CODEC_I420, 0, 3, 1),
            (0x00, 1)
        );
        assert_eq!(
            RippleFilter::plane_pixel_config(VLC_CODEC_I420, 1, 3, 1),
            (0x80, 1)
        );
        assert_eq!(
            RippleFilter::plane_pixel_config(VLC_CODEC_I420_10L, 0, 3, 2),
            (0x00, 2)
        );
        assert_eq!(
            RippleFilter::plane_pixel_config(VLC_CODEC_I420_10L, 2, 3, 2),
            (0x200, 2)
        );
        assert_eq!(
            RippleFilter::plane_pixel_config(VLC_CODEC_UYVY, 0, 1, 2),
            (0x80, 4)
        );
        assert_eq!(
            RippleFilter::plane_pixel_config(VLC_CODEC_RGB24, 0, 1, 3),
            (0x00, 3)
        );
    }

    #[test]
    fn filter_copies_top_four_fifths_and_reflects_rippled_bottom_fifth() {
        let y_layout = PlaneLayout {
            pitch: 160,
            visible_lines: 20,
            visible_pitch: 160,
            pixel_pitch: 1,
        };
        let uv_layout = PlaneLayout {
            pitch: 80,
            visible_lines: 10,
            visible_pitch: 80,
            pixel_pitch: 1,
        };

        let mut y_plane = OwnedPlane::new(y_layout).unwrap();
        for line in 0..y_layout.visible_lines {
            let row = &mut y_plane.pixels[line * y_layout.pitch..(line + 1) * y_layout.pitch];
            for (x, px) in row.iter_mut().enumerate() {
                *px = ((line * 10 + (x & 7) + 1) & 0xFF) as u8;
            }
        }
        let mut u_plane = OwnedPlane::new(uv_layout).unwrap();
        u_plane.pixels.fill(0x42);
        let mut v_plane = OwnedPlane::new(uv_layout).unwrap();
        v_plane.pixels.fill(0x99);

        let src = Picture {
            chroma: VLC_CODEC_I420,
            planes: vec![y_plane, u_plane, v_plane],
        };
        let mut dst = Picture {
            chroma: VLC_CODEC_I420,
            planes: vec![
                OwnedPlane::new(y_layout).unwrap(),
                OwnedPlane::new(uv_layout).unwrap(),
                OwnedPlane::new(uv_layout).unwrap(),
            ],
        };

        let mut filter = RippleFilter::create(VLC_CODEC_I420).unwrap();
        filter
            .filter_pictures_at(&src, &mut dst, vlc_tick_from_ms(100))
            .unwrap();
        assert!((filter.sys.f_angle - 1.0).abs() < 1e-12);

        // Top 4/5 (lines 0..16) are copied verbatim.
        for line in 0..16 {
            let s = line * y_layout.pitch;
            assert_eq!(
                &dst.planes[0].pixels[s..s + y_layout.visible_pitch],
                &src.planes[0].pixels[s..s + y_layout.visible_pitch]
            );
        }

        // Line 16 has (line - first_line) == 0 => offset == 0, verbatim copy of line 16.
        let s16 = 16 * y_layout.pitch;
        assert_eq!(
            &dst.planes[0].pixels[s16..s16 + y_layout.visible_pitch],
            &src.planes[0].pixels[s16..s16 + y_layout.visible_pitch]
        );

        // Line 19 reflects line 13 (16 - 3) with non-zero shift and black (0x00) edge fill.
        let offset19 = RippleFilter::compute_line_offset(160, 1, filter.sys.f_angle, 19, 16, 20);
        assert_ne!(offset19, 0);
        let in13 = 13 * y_layout.pitch;
        let out19 = 19 * y_layout.pitch;
        let in_row = &src.planes[0].pixels[in13..in13 + 160];
        let out_row = &dst.planes[0].pixels[out19..out19 + 160];
        if offset19 > 0 {
            let sh = offset19 as usize;
            assert!(out_row[..sh].iter().all(|&b| b == 0x00));
            assert_eq!(&out_row[sh..], &in_row[..160 - sh]);
        } else {
            let sh = (-offset19) as usize;
            assert!(out_row[160 - sh..].iter().all(|&b| b == 0x00));
            assert_eq!(&out_row[..160 - sh], &in_row[sh..]);
        }
    }

    #[test]
    fn filter_yuv10_fills_16bit_neutral_chroma_and_packed_422_doubles_pixel_pitch() {
        let uv10_layout = PlaneLayout {
            pitch: 320,
            visible_lines: 10,
            visible_pitch: 320,
            pixel_pitch: 2,
        };
        let mut y10 = OwnedPlane::new(uv10_layout).unwrap();
        y10.pixels.fill(0x11);
        let mut u10 = OwnedPlane::new(uv10_layout).unwrap();
        u10.pixels.fill(0x33);
        let mut v10 = OwnedPlane::new(uv10_layout).unwrap();
        v10.pixels.fill(0x44);

        let src10 = Picture {
            chroma: VLC_CODEC_I420_10L,
            planes: vec![y10, u10, v10],
        };
        let mut dst10 = Picture {
            chroma: VLC_CODEC_I420_10L,
            planes: vec![
                OwnedPlane::new(uv10_layout).unwrap(),
                OwnedPlane::new(uv10_layout).unwrap(),
                OwnedPlane::new(uv10_layout).unwrap(),
            ],
        };

        let mut f10 = RippleFilter::create(VLC_CODEC_I420_10L).unwrap();
        // Pick timestamp so angle = 1.5 rad and line 9 has non-zero shift.
        f10.filter_pictures_at(&src10, &mut dst10, vlc_tick_from_ms(150))
            .unwrap();
        let off = RippleFilter::compute_line_offset(160, 2, f10.sys.f_angle, 9, 8, 10);
        assert_ne!(off, 0);
        let row_u9 = &dst10.planes[1].pixels[9 * 320..9 * 320 + 320];
        let expected_neutral = 0x0200u16.to_ne_bytes();
        let border = if off > 0 {
            &row_u9[..off as usize]
        } else {
            &row_u9[320 - (-off) as usize..]
        };
        assert!(border.chunks_exact(2).all(|c| c == expected_neutral));

        // Packed 4:2:2 must align shifts to 4-byte macropixel boundaries (`pixel_pitch * 2`).
        let packed_off = RippleFilter::compute_line_offset(80, 4, 1.5, 9, 8, 10);
        assert_eq!(packed_off % 4, 0);
    }
}
