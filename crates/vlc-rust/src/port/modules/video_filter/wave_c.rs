//! Pure-Rust port of `videolan/vlc` `modules/video_filter/wave.c`.
//!
//! Upstream provenance:
//! - Original file: `modules/video_filter/wave.c` (Wave video effect plugin for VLC)
//! - Copyright (C) 2000-2008 VLC authors and VideoLAN
//! - Authors: Samuel Hocevar <sam@zoy.org>, Antoine Cellerier <dionoea -at- videolan -dot- org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Applies a horizontal sinusoidal wave distortion across each visible scanline
//! of every video plane, advancing the wave phase over time and filling newly
//! exposed edge pixels with chroma-appropriate black (`0x00` for luma/RGB,
//! `0x80` for 8-bit chroma planes, `0x200` for 10-bit chroma planes).

use std::time::Instant;

use crate::prelude::*;

/// Upstream VLC module metadata constants (`vlc_module_begin` / `vlc_module_end`).
pub const MODULE_NAME: &str = "wave";
pub const MODULE_SHORTNAME: &str = "Wave";
pub const MODULE_DESCRIPTION: &str = "Wave video filter";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_VIDEO_VFILTER";

/// Wave phase angular velocity in radians per second (`5.0f` in `wave.c`).
pub const WAVE_ANGULAR_SPEED_RAD_PER_SEC: f64 = 5.0;
/// Spatial wave cycles across the frame height (`10.0` radians across `i_visible_lines`).
pub const WAVE_VERTICAL_FREQUENCY: f64 = 10.0;
/// Peak horizontal displacement denominator (1/20th of visible frame width).
pub const WAVE_AMPLITUDE_DIVISOR: f64 = 20.0;

/// Standard VLC picture plane indices (`vlc_picture.h`).
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;
pub const A_PLANE: usize = 3;

/// Planar YUV 10-bit chromas (`CASE_PLANAR_YUV10` in `filter_picture.h`).
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I0AB");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I4AB");

/// Packed YUV 4:2:2 chromas (`CASE_PACKED_YUV_422` in `filter_picture.h`).
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");

/// Planar YUV 8-bit chromas (`CASE_PLANAR_YUV` in `filter_picture.h`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");

/// Additional common packed RGB/YUV chromas for `vlc_chroma_description_t` lookup.
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");

/// Minimal chroma plane descriptor mirroring `vlc_chroma_description_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub plane_count: usize,
    pub pixel_size: usize,
}

/// Returns the plane count and pixel size for known VLC pixel chromas,
/// matching `vlc_fourcc_GetChromaDescription`.
pub fn get_chroma_description(chroma: VlcFourcc) -> Option<ChromaDescription> {
    match chroma {
        VLC_CODEC_I420
        | VLC_CODEC_YV12
        | VLC_CODEC_I411
        | VLC_CODEC_I410
        | VLC_CODEC_I444
        | VLC_CODEC_I422 => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 1,
        }),
        VLC_CODEC_YUVA => Some(ChromaDescription {
            plane_count: 4,
            pixel_size: 1,
        }),
        VLC_CODEC_I420_10L
        | VLC_CODEC_I420_10B
        | VLC_CODEC_I444_10L
        | VLC_CODEC_I444_10B => Some(ChromaDescription {
            plane_count: 3,
            pixel_size: 2,
        }),
        VLC_CODEC_NV12 | VLC_CODEC_NV21 => Some(ChromaDescription {
            plane_count: 2,
            pixel_size: 1,
        }),
        VLC_CODEC_UYVY | VLC_CODEC_YUYV | VLC_CODEC_YVYU => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 2,
        }),
        VLC_CODEC_RGB24 | VLC_CODEC_BGR24 => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 3,
        }),
        VLC_CODEC_XRGB
        | VLC_CODEC_RGBA
        | VLC_CODEC_BGRA
        | VLC_CODEC_ARGB
        | VLC_CODEC_ABGR
        | VLC_CODEC_RGBX
        | VLC_CODEC_BGRX
        | VLC_CODEC_XBGR => Some(ChromaDescription {
            plane_count: 1,
            pixel_size: 4,
        }),
        _ => None,
    }
}

/// Description and pixel storage of a single picture plane (`plane_t`).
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
    /// Allocates a zero-initialized plane buffer with the given dimensions.
    pub fn new(
        lines: usize,
        pitch: usize,
        pixel_pitch: usize,
        visible_lines: usize,
        visible_pitch: usize,
    ) -> VlcResult<Self> {
        if visible_lines > lines || visible_pitch > pitch || pixel_pitch == 0 {
            return Err(VlcError::InvalidArg(
                "invalid plane dimensions or zero pixel pitch".into(),
            ));
        }
        let len = lines
            .checked_mul(pitch)
            .ok_or_else(|| VlcError::InvalidArg("plane buffer size overflow".into()))?;
        Ok(Self {
            pixels: vec![0; len],
            lines,
            pitch,
            pixel_pitch,
            visible_lines,
            visible_pitch,
        })
    }

    /// Validates that the backing `pixels` slice covers all visible scanlines.
    pub fn validate(&self) -> VlcResult<()> {
        if self.pixel_pitch == 0 {
            return Err(VlcError::InvalidArg("pixel_pitch must be non-zero".into()));
        }
        if self.visible_lines > self.lines || self.visible_pitch > self.pitch {
            return Err(VlcError::InvalidArg(
                "visible region exceeds plane bounds".into(),
            ));
        }
        if self.visible_lines > 0 && self.visible_pitch > 0 {
            let last_row_start = (self.visible_lines - 1)
                .checked_mul(self.pitch)
                .ok_or_else(|| VlcError::InvalidArg("plane pitch overflow".into()))?;
            let required = last_row_start
                .checked_add(self.visible_pitch)
                .ok_or_else(|| VlcError::InvalidArg("plane byte size overflow".into()))?;
            if self.pixels.len() < required {
                return Err(VlcError::InvalidArg(format!(
                    "plane buffer too small: have {} bytes, need {}",
                    self.pixels.len(),
                    required
                )));
            }
        }
        Ok(())
    }
}

/// Video picture (`picture_t`) passed to the wave filter.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub chroma: VlcFourcc,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
}

impl Picture {
    /// Creates a new `Picture` from a chroma code and preallocated planes.
    pub fn new(chroma: VlcFourcc, planes: Vec<Plane>) -> Self {
        Self {
            chroma,
            planes,
            date: VLC_TICK_INVALID,
        }
    }
}

/// Internal filter state (`filter_sys_t` in `wave.c`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct FilterSys {
    pub f_angle: f64,
    pub last_date: VlcTick,
}

impl Default for FilterSys {
    fn default() -> Self {
        Self {
            f_angle: 0.0,
            last_date: 0,
        }
    }
}

/// Chroma-dependent per-plane parameters computed in `Filter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct PlaneWaveParams {
    effective_pixel_pitch: usize,
    black_pixel: u16,
}

/// Wave video filter instance (`filter_t` + `filter_sys_t`).
#[derive(Debug, Clone)]
pub struct WaveFilter {
    pub chroma: VlcFourcc,
    pub sys: FilterSys,
    epoch: Instant,
}

impl WaveFilter {
    /// Ports `Create(filter_t *)` using the built-in chroma table.
    ///
    /// Returns `VlcError::Generic` if the chroma has `plane_count == 0`
    /// (or is an opaque/unknown format without CPU-accessible planes).
    pub fn create(chroma: VlcFourcc) -> VlcResult<Self> {
        let plane_count = get_chroma_description(chroma)
            .map(|d| d.plane_count)
            .unwrap_or(0);
        Self::create_with_plane_count(chroma, plane_count)
    }

    /// Ports `Create(filter_t *)` with an explicit `plane_count` from `vlc_chroma_description_t`.
    pub fn create_with_plane_count(chroma: VlcFourcc, plane_count: usize) -> VlcResult<Self> {
        if plane_count == 0 {
            return Err(VlcError::Generic(
                "wave filter requires a chroma with plane_count > 0".into(),
            ));
        }
        Ok(Self {
            chroma,
            sys: FilterSys::default(),
            epoch: Instant::now(),
        })
    }

    /// Ports `Filter(filter_t *, picture_t *, picture_t *)` using the monotonic clock.
    pub fn filter(&mut self, pic: &Picture, out_pic: &mut Picture) -> VlcResult<()> {
        let elapsed = self.epoch.elapsed();
        let new_date = (elapsed.as_micros().min(i64::MAX as u128)) as VlcTick;
        self.filter_at(pic, out_pic, new_date)
    }

    /// Deterministic equivalent of `Filter(filter_t *, picture_t *, picture_t *)`
    /// taking an explicit `new_date` tick (`vlc_tick_now()` in C).
    pub fn filter_at(
        &mut self,
        pic: &Picture,
        out_pic: &mut Picture,
        new_date: VlcTick,
    ) -> VlcResult<()> {
        if pic.planes.len() != out_pic.planes.len() {
            return Err(VlcError::InvalidArg(
                "input and output plane counts do not match".into(),
            ));
        }

        let dt_ticks = new_date.saturating_sub(self.sys.last_date);
        let dt_sec = (dt_ticks as f64) / (CLOCK_FREQ as f64);
        self.sys.f_angle += WAVE_ANGULAR_SPEED_RAD_PER_SEC * dt_sec;
        self.sys.last_date = new_date;
        let f_angle = self.sys.f_angle;

        let num_planes = pic.planes.len();
        for i_index in 0..num_planes {
            let in_plane = &pic.planes[i_index];
            let out_plane = &mut out_pic.planes[i_index];

            in_plane.validate()?;
            out_plane.validate()?;

            if in_plane.visible_lines != out_plane.visible_lines
                || in_plane.visible_pitch != out_plane.visible_pitch
            {
                return Err(VlcError::InvalidArg(
                    "input and output visible plane geometry mismatch".into(),
                ));
            }

            let i_num_lines = in_plane.visible_lines;
            let i_visible_pitch = in_plane.visible_pitch;
            if i_num_lines == 0 || i_visible_pitch == 0 {
                continue;
            }

            let params = plane_wave_params(
                self.chroma,
                num_planes,
                i_index,
                in_plane.pixel_pitch,
            );
            let i_pixel_pitch = params.effective_pixel_pitch;
            let black_pixel = params.black_pixel;
            let i_visible_pixels = i_visible_pitch / i_pixel_pitch;

            for i_line in 0..i_num_lines {
                let in_start = i_line * in_plane.pitch;
                let out_start = i_line * out_plane.pitch;
                let in_row = &in_plane.pixels[in_start..in_start + i_visible_pitch];
                let out_row = &mut out_plane.pixels[out_start..out_start + i_visible_pitch];

                let i_offset = compute_line_offset(
                    f_angle,
                    i_line,
                    i_num_lines,
                    i_visible_pixels,
                    i_pixel_pitch,
                );

                apply_line_shift(in_row, out_row, i_offset, black_pixel);
            }
        }

        Ok(())
    }
}

/// Computes `i_pixel_pitch` adjustment and `black_pixel` fill value for a plane,
/// mirroring the `switch (p_filter->fmt_in.video.i_chroma)` in `wave.c`.
fn plane_wave_params(
    chroma: VlcFourcc,
    num_planes: usize,
    plane_index: usize,
    base_pixel_pitch: usize,
) -> PlaneWaveParams {
    match chroma {
        VLC_CODEC_I420_10L
        | VLC_CODEC_I420_10B
        | VLC_CODEC_I444_10L
        | VLC_CODEC_I444_10B => PlaneWaveParams {
            effective_pixel_pitch: base_pixel_pitch,
            black_pixel: if num_planes > 1 && plane_index == Y_PLANE {
                0x00
            } else {
                0x200
            },
        },
        VLC_CODEC_UYVY | VLC_CODEC_YUYV | VLC_CODEC_YVYU => PlaneWaveParams {
            // Quick hack to fix u/v inversion occurring with 2 byte pixel pitch.
            effective_pixel_pitch: base_pixel_pitch.saturating_mul(2),
            black_pixel: if num_planes > 1 && plane_index == Y_PLANE {
                0x00
            } else {
                0x80
            },
        },
        VLC_CODEC_I420
        | VLC_CODEC_YV12
        | VLC_CODEC_I411
        | VLC_CODEC_I410
        | VLC_CODEC_I444
        | VLC_CODEC_YUVA
        | VLC_CODEC_I422 => PlaneWaveParams {
            effective_pixel_pitch: base_pixel_pitch,
            black_pixel: if num_planes > 1 && plane_index == Y_PLANE {
                0x00
            } else {
                0x80
            },
        },
        _ => PlaneWaveParams {
            effective_pixel_pitch: base_pixel_pitch,
            black_pixel: 0x00,
        },
    }
}

/// Computes the signed byte offset for a single scanline (`i_offset` in `wave.c`).
#[inline]
pub fn compute_line_offset(
    f_angle: f64,
    i_line: usize,
    i_num_lines: usize,
    i_visible_pixels: usize,
    i_pixel_pitch: usize,
) -> isize {
    if i_num_lines == 0 || i_pixel_pitch == 0 {
        return 0;
    }
    let phase = f_angle + WAVE_VERTICAL_FREQUENCY * (i_line as f64) / (i_num_lines as f64);
    let pixel_shift = ((i_visible_pixels as f64) * phase.sin() / WAVE_AMPLITUDE_DIVISOR) as isize;
    pixel_shift * (i_pixel_pitch as isize)
}

/// Shifts a single visible scanline horizontally by `i_offset` bytes and fills the
/// vacated margin with `black_pixel`.
fn apply_line_shift(in_row: &[u8], out_row: &mut [u8], i_offset: isize, black_pixel: u16) {
    let visible_pitch = in_row.len();
    debug_assert_eq!(visible_pitch, out_row.len());

    if i_offset == 0 {
        out_row.copy_from_slice(in_row);
        return;
    }

    let shift = i_offset.unsigned_abs().min(visible_pitch);
    let copy_len = visible_pitch - shift;

    let black_out = if i_offset < 0 {
        out_row[..copy_len].copy_from_slice(&in_row[shift..visible_pitch]);
        &mut out_row[copy_len..visible_pitch]
    } else {
        out_row[shift..visible_pitch].copy_from_slice(&in_row[..copy_len]);
        &mut out_row[..shift]
    };

    if black_pixel > 0xFF {
        let bytes = black_pixel.to_ne_bytes();
        for chunk in black_out.chunks_exact_mut(2) {
            chunk.copy_from_slice(&bytes);
        }
    } else {
        black_out.fill(black_pixel as u8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_rejects_zero_plane_chroma_and_accepts_planar_yuv() {
        let opaque = VlcFourcc::from_bytes(*b"VAOP");
        assert!(matches!(WaveFilter::create(opaque), Err(VlcError::Generic(_))));
        assert!(matches!(
            WaveFilter::create_with_plane_count(VLC_CODEC_I420, 0),
            Err(VlcError::Generic(_))
        ));

        let filter = WaveFilter::create(VLC_CODEC_I420).expect("I420 must be accepted");
        assert_eq!(filter.sys.f_angle, 0.0);
        assert_eq!(filter.sys.last_date, 0);
    }

    #[test]
    fn packed_yuv422_doubles_pixel_pitch_and_uses_chroma_fill() {
        let params = plane_wave_params(VLC_CODEC_YUYV, 1, 0, 2);
        assert_eq!(params.effective_pixel_pitch, 4);
        assert_eq!(params.black_pixel, 0x80);

        let y10 = plane_wave_params(VLC_CODEC_I420_10L, 3, Y_PLANE, 2);
        assert_eq!(y10.black_pixel, 0x00);
        let u10 = plane_wave_params(VLC_CODEC_I420_10L, 3, U_PLANE, 2);
        assert_eq!(u10.black_pixel, 0x200);
    }

    #[test]
    fn filter_at_advances_angle_and_shifts_lines_with_black_fill() {
        let mut filter = WaveFilter::create(VLC_CODEC_I420).expect("create I420 filter");

        let width = 80usize;
        let height = 16usize;
        let mut y_in = Plane::new(height, width, 1, height, width).unwrap();
        let mut u_in = Plane::new(height / 2, width / 2, 1, height / 2, width / 2).unwrap();
        let mut v_in = Plane::new(height / 2, width / 2, 1, height / 2, width / 2).unwrap();

        for row in 0..height {
            for col in 0..width {
                y_in.pixels[row * width + col] = ((col + 10) & 0xFF) as u8;
            }
        }
        u_in.pixels.fill(0x42);
        v_in.pixels.fill(0x99);

        let pic_in = Picture::new(VLC_CODEC_I420, vec![y_in, u_in, v_in]);
        let mut pic_out = Picture::new(
            VLC_CODEC_I420,
            vec![
                Plane::new(height, width, 1, height, width).unwrap(),
                Plane::new(height / 2, width / 2, 1, height / 2, width / 2).unwrap(),
                Plane::new(height / 2, width / 2, 1, height / 2, width / 2).unwrap(),
            ],
        );

        let tick = vlc_tick_from_ms(200);
        filter
            .filter_at(&pic_in, &mut pic_out, tick)
            .expect("filter_at must succeed");

        assert!((filter.sys.f_angle - 1.0).abs() < 1e-12);
        assert_eq!(filter.sys.last_date, tick);

        // Verify line 0 (angle=1.0, sin(1.0) > 0 => positive right shift).
        let expected_offset = compute_line_offset(1.0, 0, height, width, 1);
        assert!(expected_offset > 0);
        let shift = expected_offset as usize;
        assert!(pic_out.planes[Y_PLANE].pixels[..shift].iter().all(|&b| b == 0x00));
        assert_eq!(
            &pic_out.planes[Y_PLANE].pixels[shift..width],
            &pic_in.planes[Y_PLANE].pixels[..width - shift]
        );

        // U/V planes fill vacated pixels with 0x80.
        let u_offset = compute_line_offset(1.0, 0, height / 2, width / 2, 1);
        assert!(u_offset > 0);
        let u_shift = u_offset as usize;
        assert!(pic_out.planes[U_PLANE].pixels[..u_shift].iter().all(|&b| b == 0x80));
        assert!(pic_out.planes[V_PLANE].pixels[..u_shift].iter().all(|&b| b == 0x80));
    }

    #[test]
    fn planar_10bit_chroma_fills_with_0x200_and_negative_shift_works() {
        let mut filter = WaveFilter::create(VLC_CODEC_I420_10L).expect("create 10-bit filter");

        let width_px = 40usize;
        let pitch = width_px * 2;
        let height = 8usize;

        let mut u_in = Plane::new(height, pitch, 2, height, pitch).unwrap();
        for chunk in u_in.pixels.chunks_exact_mut(2) {
            chunk.copy_from_slice(&0x0155u16.to_ne_bytes());
        }
        let y_in = Plane::new(height, pitch, 2, height, pitch).unwrap();
        let v_in = Plane::new(height, pitch, 2, height, pitch).unwrap();

        let pic_in = Picture::new(VLC_CODEC_I420_10L, vec![y_in, u_in, v_in]);
        let mut pic_out = Picture::new(
            VLC_CODEC_I420_10L,
            vec![
                Plane::new(height, pitch, 2, height, pitch).unwrap(),
                Plane::new(height, pitch, 2, height, pitch).unwrap(),
                Plane::new(height, pitch, 2, height, pitch).unwrap(),
            ],
        );

        // Advance angle to ~4.0 rad where sin(4.0) < 0 so line 0 shifts left (i_offset < 0).
        let tick = vlc_tick_from_ms(800);
        filter
            .filter_at(&pic_in, &mut pic_out, tick)
            .expect("10-bit filter_at must succeed");

        let offset = compute_line_offset(filter.sys.f_angle, 0, height, width_px, 2);
        assert!(offset < 0);
        let shift = (-offset) as usize;
        let tail = &pic_out.planes[U_PLANE].pixels[pitch - shift..pitch];
        assert!(tail
            .chunks_exact(2)
            .all(|c| u16::from_ne_bytes([c[0], c[1]]) == 0x200));
    }
}
