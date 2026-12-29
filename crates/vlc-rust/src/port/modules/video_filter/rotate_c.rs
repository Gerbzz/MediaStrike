//! Video rotation filter ported from `videolan/vlc` (`modules/video_filter/rotate.c`).
//!
//! Copyright (C) 2000-2008 VLC authors and VideoLAN
//! Authors: Antoine Cellerier <dionoea -at- videolan -dot- org>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::prelude::*;

/// Option prefix used in VLC module configuration (`FILTER_PREFIX`).
pub const FILTER_PREFIX: &str = "rotate-";

/// Module short name (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "Rotate";

/// Module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Rotate video filter";

/// Module shortcut (`add_shortcut`).
pub const MODULE_SHORTCUT: &str = "rotate";

/// Option description for `"rotate-angle"` (`ANGLE_TEXT`).
pub const ANGLE_TEXT: &str = "Angle in degrees";

/// Option long description for `"rotate-angle"` (`ANGLE_LONGTEXT`).
pub const ANGLE_LONGTEXT: &str = "Angle in degrees (0 to 359)";

/// Default rotation angle in degrees from `add_float(FILTER_PREFIX "angle", 30., ...)`.
pub const DEFAULT_ANGLE_DEG: f32 = 30.0;

/// Option description for `"rotate-use-motion"` (`MOTION_TEXT`).
pub const MOTION_TEXT: &str = "Use motion sensors";

/// Option long description for `"rotate-use-motion"` (`MOTION_LONGTEXT`).
pub const MOTION_LONGTEXT: &str =
    "Use HDAPS, AMS, APPLESMC or UNIMOTION motion sensors to rotate the video";

/// Filter option names (`ppsz_filter_options`).
pub const FILTER_OPTIONS: &[&str] = &["angle", "use-motion"];

/// Fixed-point shift used for Q4.12 trigonometric coefficients (`ldexpf(..., 12)`).
pub const FIXED_SHIFT: u32 = 12;

/// Fixed-point rounding bias (`1 << 11`).
pub const FIXED_HALF: i32 = 1 << 11;

/// Plane indices from `vlc_picture.h`.
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;
pub const A_PLANE: usize = 3;

/// Supported planar YUV chromas (`CASE_PLANAR_YUV` in `filter_picture.h`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");

/// Supported packed YUV 4:2:2 chromas (`CASE_PACKED_YUV_422` & `GetPackedYuvOffsets`).
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");

/// Q4.12 fixed-point sine and cosine pair (`sincos_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SinCos {
    pub sin: i16,
    pub cos: i16,
}

impl SinCos {
    /// Computes fixed-point Q4.12 sine and cosine from an angle in degrees.
    pub fn from_degrees(angle_deg: f32) -> Self {
        let rad = angle_deg * (std::f32::consts::PI / 180.0);
        let sin_scaled = (rad.sin() * 4096.0).round();
        let cos_scaled = (rad.cos() * 4096.0).round();
        Self {
            sin: sin_scaled.clamp(i16::MIN as f32, i16::MAX as f32) as i16,
            cos: cos_scaled.clamp(i16::MIN as f32, i16::MAX as f32) as i16,
        }
    }

    #[inline]
    const fn pack(self) -> u32 {
        (self.sin as u16 as u32) | ((self.cos as u16 as u32) << 16)
    }

    #[inline]
    const fn unpack(bits: u32) -> Self {
        Self {
            sin: (bits & 0xffff) as u16 as i16,
            cos: ((bits >> 16) & 0xffff) as u16 as i16,
        }
    }
}

/// Byte offsets of Y, U, and V samples within a packed 4:2:2 macropixel.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PackedYuvOffsets {
    pub y: usize,
    pub u: usize,
    pub v: usize,
}

/// Returns byte offsets for packed YUV 4:2:2 chromas (`GetPackedYuvOffsets`).
pub fn get_packed_yuv_offsets(chroma: VlcFourcc) -> VlcResult<PackedYuvOffsets> {
    match chroma {
        c if c == VLC_CODEC_UYVY => Ok(PackedYuvOffsets { y: 1, u: 0, v: 2 }),
        c if c == VLC_CODEC_VYUY => Ok(PackedYuvOffsets { y: 1, u: 2, v: 0 }),
        c if c == VLC_CODEC_YUYV => Ok(PackedYuvOffsets { y: 0, u: 1, v: 3 }),
        c if c == VLC_CODEC_YVYU => Ok(PackedYuvOffsets { y: 0, u: 3, v: 1 }),
        _ => Err(VlcError::Unsupported(format!(
            "Unsupported packed YUV chroma ({chroma})"
        ))),
    }
}

/// Processing path selected by `Create` based on input chroma.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FilterMode {
    PlanarYuv,
    PackedYuv422,
}

/// Validates input/output chromas match and selects the rotation path (`Create`).
pub fn select_filter_mode(in_chroma: VlcFourcc, out_chroma: VlcFourcc) -> VlcResult<FilterMode> {
    if in_chroma != out_chroma {
        return Err(VlcError::Generic(
            "Input and output chromas don't match".to_string(),
        ));
    }

    if matches!(
        in_chroma,
        c if c == VLC_CODEC_I420
            || c == VLC_CODEC_YV12
            || c == VLC_CODEC_I411
            || c == VLC_CODEC_I410
            || c == VLC_CODEC_I444
            || c == VLC_CODEC_YUVA
            || c == VLC_CODEC_I422
    ) {
        Ok(FilterMode::PlanarYuv)
    } else if matches!(
        in_chroma,
        c if c == VLC_CODEC_UYVY || c == VLC_CODEC_YUYV || c == VLC_CODEC_YVYU
    ) {
        Ok(FilterMode::PackedYuv422)
    } else {
        Err(VlcError::Unsupported(format!(
            "Unsupported input chroma ({in_chroma})"
        )))
    }
}

/// Motion sensor backend abstraction (`motion_sensors_t` in `motionlib.h`).
pub trait MotionSensor: Send + Sync {
    /// Returns raw sensor angle in 1/20th of a degree (`motion_get_angle`).
    fn get_angle(&mut self) -> i32;
}

/// Configuration parameters for `RotateFilter` (`rotate-angle`, `rotate-use-motion`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RotateConfig {
    pub angle_deg: f32,
    pub use_motion: bool,
}

impl Default for RotateConfig {
    fn default() -> Self {
        Self {
            angle_deg: DEFAULT_ANGLE_DEG,
            use_motion: false,
        }
    }
}

/// Video format subset used by the rotate filter (`video_format_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub visible_width: i32,
    pub visible_height: i32,
}

impl VideoFormat {
    pub const fn new(chroma: VlcFourcc, visible_width: i32, visible_height: i32) -> Self {
        Self {
            chroma,
            visible_width,
            visible_height,
        }
    }
}

/// Single image plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    /// Creates a zero-filled plane with `pitch >= visible_pitch` and `lines >= visible_lines`.
    pub fn new(visible_lines: usize, visible_pitch: usize, pitch: usize) -> VlcResult<Self> {
        if pitch < visible_pitch {
            return Err(VlcError::InvalidArg(format!(
                "plane pitch ({pitch}) smaller than visible_pitch ({visible_pitch})"
            )));
        }
        let size = visible_lines
            .checked_mul(pitch)
            .ok_or_else(|| VlcError::InvalidArg("plane byte size overflow".to_string()))?;
        Ok(Self {
            pixels: vec![0; size],
            lines: visible_lines,
            pitch,
            pixel_pitch: 1,
            visible_lines,
            visible_pitch,
        })
    }

    fn validate_bounds(&self) -> VlcResult<()> {
        if self.pitch < self.visible_pitch {
            return Err(VlcError::InvalidArg(format!(
                "plane pitch ({}) smaller than visible_pitch ({})",
                self.pitch, self.visible_pitch
            )));
        }
        if self.visible_lines == 0 || self.visible_pitch == 0 {
            return Ok(());
        }
        let min_len = (self.visible_lines - 1)
            .checked_mul(self.pitch)
            .and_then(|row| row.checked_add(self.visible_pitch))
            .ok_or_else(|| VlcError::InvalidArg("plane bounds overflow".to_string()))?;
        if self.pixels.len() < min_len {
            return Err(VlcError::InvalidArg(format!(
                "plane buffer too small: {} < {min_len}",
                self.pixels.len()
            )));
        }
        Ok(())
    }
}

/// Video frame container (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub pts: VlcTick,
    pub dts: VlcTick,
    pub length: VlcTick,
    pub flags: u32,
}

impl Picture {
    pub fn new(format: VideoFormat, planes: Vec<Plane>) -> Self {
        Self {
            format,
            planes,
            pts: VLC_TICK_INVALID,
            dts: VLC_TICK_INVALID,
            length: 0,
            flags: 0,
        }
    }

    /// Copies timing/flag properties (`picture_CopyProperties` / `CopyInfoAndRelease`).
    pub fn copy_properties_from(&mut self, src: &Picture) {
        self.pts = src.pts;
        self.dts = src.dts;
        self.length = src.length;
        self.flags = src.flags;
    }

    /// Allocates an empty destination picture matching `src` geometry and format.
    pub fn allocate_like(src: &Picture) -> VlcResult<Self> {
        let mut planes = Vec::with_capacity(src.planes.len());
        for p in &src.planes {
            let mut dst_p = Plane::new(p.visible_lines, p.visible_pitch, p.pitch)?;
            dst_p.pixel_pitch = p.pixel_pitch;
            planes.push(dst_p);
        }
        let mut pic = Self::new(src.format, planes);
        pic.copy_properties_from(src);
        Ok(pic)
    }
}

/// Mouse coordinates (`vlc_mouse_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MouseState {
    pub x: i32,
    pub y: i32,
    pub pressed: i32,
}

/// Video rotation filter instance (`filter_sys_t` + format/mode metadata).
pub struct RotateFilter {
    mode: FilterMode,
    fmt_out: VideoFormat,
    sincos: AtomicU32,
    motion: Option<Box<dyn MotionSensor>>,
}

impl RotateFilter {
    /// Creates a new rotation filter without a motion sensor (`Create`).
    pub fn create(
        fmt_in: &VideoFormat,
        fmt_out: &VideoFormat,
        config: RotateConfig,
    ) -> VlcResult<Self> {
        Self::create_with_motion(fmt_in, fmt_out, config, None)
    }

    /// Creates a new rotation filter with an optional motion sensor backend (`Create`).
    pub fn create_with_motion(
        fmt_in: &VideoFormat,
        fmt_out: &VideoFormat,
        config: RotateConfig,
        motion: Option<Box<dyn MotionSensor>>,
    ) -> VlcResult<Self> {
        let mode = select_filter_mode(fmt_in.chroma, fmt_out.chroma)?;
        if config.use_motion && motion.is_none() {
            return Err(VlcError::Generic(
                "motion sensors requested but unavailable".to_string(),
            ));
        }

        let sc = SinCos::from_degrees(config.angle_deg);
        Ok(Self {
            mode,
            fmt_out: *fmt_out,
            sincos: AtomicU32::new(sc.pack()),
            motion: if config.use_motion { motion } else { None },
        })
    }

    /// Returns the active processing mode (`PlanarYuv` or `PackedYuv422`).
    pub const fn mode(&self) -> FilterMode {
        self.mode
    }

    /// Updates the stored Q4.12 trigonometric state (`store_trigo`).
    pub fn store_trigo(&self, angle_deg: f32) {
        let sc = SinCos::from_degrees(angle_deg);
        self.sincos.store(sc.pack(), Ordering::Relaxed);
    }

    /// Loads the current Q4.12 sine/cosine pair atomically.
    pub fn sincos(&self) -> SinCos {
        SinCos::unpack(self.sincos.load(Ordering::Relaxed))
    }

    /// Handles dynamic `"rotate-angle"` variable callback (`RotateCallback`).
    pub fn rotate_callback(&self, newval: &VlcValue) -> VlcResult<()> {
        match *newval {
            VlcValue::Float(angle_deg) => {
                self.store_trigo(angle_deg);
                Ok(())
            }
            _ => Err(VlcError::BadVar),
        }
    }

    fn refresh_from_motion(&mut self) -> SinCos {
        if let Some(motion) = self.motion.as_mut() {
            let i_angle = motion.get_angle();
            self.store_trigo(i_angle as f32 / 20.0);
        }
        self.sincos()
    }

    /// Transforms mouse coordinates inversely to match rotated video (`Mouse`).
    pub fn mouse(&mut self, mouse: &mut MouseState, _old: Option<&MouseState>) -> VlcResult<()> {
        let orig_x = mouse.x;
        let orig_y = mouse.y;

        let sc = self.refresh_from_motion();

        let center_x = self.fmt_out.visible_width >> 1;
        let center_y = self.fmt_out.visible_height >> 1;

        let rx = (orig_x - center_x) as i64;
        let ry = (orig_y - center_y) as i64;
        let cos_v = sc.cos as i64;
        let sin_v = sc.sin as i64;

        mouse.x = center_x + (((rx * cos_v - ry * sin_v) >> FIXED_SHIFT) as i32);
        mouse.y = center_y + (((rx * sin_v + ry * cos_v) >> FIXED_SHIFT) as i32);

        Ok(())
    }

    /// Filters a picture and returns a newly allocated rotated picture.
    pub fn filter(&mut self, src: &Picture) -> VlcResult<Picture> {
        let mut dst = Picture::allocate_like(src)?;
        match self.mode {
            FilterMode::PlanarYuv => self.filter_planar(src, &mut dst)?,
            FilterMode::PackedYuv422 => self.filter_packed_into(src, &mut dst)?,
        }
        dst.copy_properties_from(src);
        Ok(dst)
    }

    /// Rotates planar YUV frames with bilinear interpolation (`Filter`).
    pub fn filter_planar(&mut self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        if src.planes.is_empty() || dst.planes.len() < src.planes.len() {
            return Err(VlcError::InvalidArg(
                "destination picture has fewer planes than source".to_string(),
            ));
        }
        for (srcp, dstp) in src.planes.iter().zip(dst.planes.iter()) {
            srcp.validate_bounds()?;
            dstp.validate_bounds()?;
            if srcp.visible_lines != dstp.visible_lines || srcp.visible_pitch != dstp.visible_pitch
            {
                return Err(VlcError::InvalidArg(
                    "source and destination plane visible dimensions differ".to_string(),
                ));
            }
        }

        let sc = self.refresh_from_motion();
        let sin_v = sc.sin as i32;
        let cos_v = sc.cos as i32;

        let y_visible_lines = src.planes[Y_PLANE].visible_lines as i32;
        let y_visible_pitch = src.planes[Y_PLANE].visible_pitch as i32;

        for (i_plane, (srcp, dstp)) in src.planes.iter().zip(dst.planes.iter_mut()).enumerate() {
            let i_visible_lines = srcp.visible_lines as i32;
            let i_visible_pitch = srcp.visible_pitch as i32;
            if i_visible_lines == 0 || i_visible_pitch == 0 {
                continue;
            }

            let denom = y_visible_lines.saturating_mul(i_visible_pitch);
            let i_aspect = if denom > 0 {
                1.max((i_visible_lines.saturating_mul(y_visible_pitch)) / denom)
            } else {
                1
            };

            let i_line_center = i_visible_lines >> 1;
            let i_col_center = i_visible_pitch >> 1;
            let black_pixel: u8 = if i_plane == Y_PLANE { 0x00 } else { 0x80 };

            let i_line_next = cos_v / i_aspect - sin_v * i_visible_pitch;
            let i_col_next = -sin_v / i_aspect - cos_v * i_visible_pitch;
            let mut i_line_orig0 = -cos_v * i_line_center / i_aspect - sin_v * i_col_center + FIXED_HALF;
            let mut i_col_orig0 = sin_v * i_line_center / i_aspect - cos_v * i_col_center + FIXED_HALF;

            let src_pitch = srcp.pitch;
            let dst_pitch = dstp.pitch;

            for y in 0..(i_visible_lines as usize) {
                let out_row = &mut dstp.pixels[y * dst_pitch..y * dst_pitch + (i_visible_pitch as usize)];

                for out_px in out_row.iter_mut() {
                    let i_line_orig = (i_line_orig0 >> FIXED_SHIFT) * i_aspect + i_line_center;
                    let i_col_orig = (i_col_orig0 >> FIXED_SHIFT) + i_col_center;
                    let i_line_percent = ((i_line_orig0 >> 4) & 255) as u32;
                    let i_col_percent = ((i_col_orig0 >> 4) & 255) as u32;

                    if -1 <= i_line_orig
                        && i_line_orig < i_visible_lines
                        && -1 <= i_col_orig
                        && i_col_orig < i_visible_pitch
                    {
                        let mut i_curpix = black_pixel;
                        let mut i_colpix = black_pixel;
                        let mut i_linpix = black_pixel;
                        let mut i_nexpix = black_pixel;

                        if 0 <= i_line_orig && 0 <= i_col_orig {
                            let idx = (i_line_orig as usize) * src_pitch + (i_col_orig as usize);
                            i_curpix = srcp.pixels[idx];
                        }
                        if i_col_orig < i_visible_pitch - 1 && i_line_orig >= 0 {
                            let idx = (i_line_orig as usize) * src_pitch + ((i_col_orig + 1) as usize);
                            i_colpix = srcp.pixels[idx];
                        }
                        if i_line_orig < i_visible_lines - 1 && i_col_orig < i_visible_pitch - 1 {
                            let idx =
                                ((i_line_orig + 1) as usize) * src_pitch + ((i_col_orig + 1) as usize);
                            i_nexpix = srcp.pixels[idx];
                        }
                        if i_line_orig < i_visible_lines - 1 && i_col_orig >= 0 {
                            let idx = ((i_line_orig + 1) as usize) * src_pitch + (i_col_orig as usize);
                            i_linpix = srcp.pixels[idx];
                        }

                        let inv_line = 256 - i_line_percent;
                        let inv_col = 256 - i_col_percent;
                        let temp = (i_curpix as u32) * inv_line * inv_col
                            + (i_linpix as u32) * i_line_percent * inv_col
                            + (i_nexpix as u32) * i_col_percent * i_line_percent
                            + (i_colpix as u32) * i_col_percent * inv_line;
                        *out_px = (temp >> 16) as u8;
                    } else {
                        *out_px = black_pixel;
                    }

                    i_line_orig0 += sin_v;
                    i_col_orig0 += cos_v;
                }

                i_line_orig0 += i_line_next;
                i_col_orig0 += i_col_next;
            }
        }

        Ok(())
    }

    /// Rotates packed YUV 4:2:2 frames into an existing destination picture (`FilterPacked`).
    pub fn filter_packed_into(&mut self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        let offsets = get_packed_yuv_offsets(src.format.chroma)?;
        let srcp = src
            .planes
            .first()
            .ok_or_else(|| VlcError::InvalidArg("missing source plane".to_string()))?;
        let dstp = dst
            .planes
            .first_mut()
            .ok_or_else(|| VlcError::InvalidArg("missing destination plane".to_string()))?;

        srcp.validate_bounds()?;
        dstp.validate_bounds()?;
        if srcp.visible_lines != dstp.visible_lines || srcp.visible_pitch != dstp.visible_pitch {
            return Err(VlcError::InvalidArg(
                "source and destination packed plane dimensions differ".to_string(),
            ));
        }

        let i_visible_pitch = (srcp.visible_pitch >> 1) as i32;
        let i_visible_lines = srcp.visible_lines as i32;
        if i_visible_pitch == 0 || i_visible_lines == 0 {
            return Ok(());
        }

        // Ensure macropixel offsets stay within visible bytes (2 bytes per pixel).
        let max_off = offsets.y.max(offsets.u).max(offsets.v);
        if (i_visible_pitch as usize) * 2 <= max_off {
            let min_src = (i_visible_lines as usize - 1) * srcp.pitch + max_off + 1;
            let min_dst = (i_visible_lines as usize - 1) * dstp.pitch + max_off + 1;
            if srcp.pixels.len() < min_src || dstp.pixels.len() < min_dst {
                return Err(VlcError::InvalidArg(
                    "packed buffer too small for macropixel offsets".to_string(),
                ));
            }
        }

        let i_line_center = i_visible_lines >> 1;
        let i_col_center = i_visible_pitch >> 1;

        let sc = self.refresh_from_motion();
        let sin_v = sc.sin as i32;
        let cos_v = sc.cos as i32;

        let in_pitch = srcp.pitch;
        let out_pitch = dstp.pitch;

        for i_line in 0..i_visible_lines {
            let mut i_col = 0;
            while i_col < i_visible_pitch {
                let d_line = i_line - i_line_center;
                let d_col = i_col - i_col_center;

                // Handle "1st Y", U and V
                let i_line_orig =
                    i_line_center + ((sin_v * d_col + cos_v * d_line) >> FIXED_SHIFT);
                let mut i_col_orig =
                    i_col_center + ((cos_v * d_col - sin_v * d_line) >> FIXED_SHIFT);

                let out_base = (i_line as usize) * out_pitch + 2 * (i_col as usize);
                if 0 <= i_col_orig
                    && i_col_orig < i_visible_pitch
                    && 0 <= i_line_orig
                    && i_line_orig < i_visible_lines
                {
                    let in_y_idx =
                        offsets.y + (i_line_orig as usize) * in_pitch + 2 * (i_col_orig as usize);
                    dstp.pixels[offsets.y + out_base] = srcp.pixels[in_y_idx];

                    i_col_orig /= 2;
                    let in_uv_base = (i_line_orig as usize) * in_pitch + 4 * (i_col_orig as usize);
                    dstp.pixels[offsets.u + out_base] = srcp.pixels[offsets.u + in_uv_base];
                    dstp.pixels[offsets.v + out_base] = srcp.pixels[offsets.v + in_uv_base];
                } else {
                    dstp.pixels[offsets.y + out_base] = 0x00;
                    dstp.pixels[offsets.u + out_base] = 0x80;
                    dstp.pixels[offsets.v + out_base] = 0x80;
                }

                // Handle "2nd Y"
                i_col += 1;
                if i_col >= i_visible_pitch {
                    break;
                }

                let d_col2 = i_col - i_col_center;
                let i_line_orig2 =
                    i_line_center + ((sin_v * d_col2 + cos_v * d_line) >> FIXED_SHIFT);
                let i_col_orig2 =
                    i_col_center + ((cos_v * d_col2 - sin_v * d_line) >> FIXED_SHIFT);

                let out_y2 = offsets.y + (i_line as usize) * out_pitch + 2 * (i_col as usize);
                if 0 <= i_col_orig2
                    && i_col_orig2 < i_visible_pitch
                    && 0 <= i_line_orig2
                    && i_line_orig2 < i_visible_lines
                {
                    let in_y2 =
                        offsets.y + (i_line_orig2 as usize) * in_pitch + 2 * (i_col_orig2 as usize);
                    dstp.pixels[out_y2] = srcp.pixels[in_y2];
                } else {
                    dstp.pixels[out_y2] = 0x00;
                }

                i_col += 1;
            }
        }

        Ok(())
    }

    /// Allocates output picture and rotates a packed YUV 4:2:2 picture (`FilterPacked`).
    pub fn filter_packed(&mut self, src: &Picture) -> VlcResult<Picture> {
        let mut dst = Picture::allocate_like(src)?;
        self.filter_packed_into(src, &mut dst)?;
        dst.copy_properties_from(src);
        Ok(dst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FixedMotion(i32);

    impl MotionSensor for FixedMotion {
        fn get_angle(&mut self) -> i32 {
            self.0
        }
    }

    #[test]
    fn sincos_and_chroma_selection() {
        let sc0 = SinCos::from_degrees(0.0);
        assert_eq!(sc0, SinCos { sin: 0, cos: 4096 });

        let sc90 = SinCos::from_degrees(90.0);
        assert_eq!(sc90, SinCos { sin: 4096, cos: 0 });

        assert_eq!(
            select_filter_mode(VLC_CODEC_I420, VLC_CODEC_I420),
            Ok(FilterMode::PlanarYuv)
        );
        assert_eq!(
            select_filter_mode(VLC_CODEC_YUYV, VLC_CODEC_YUYV),
            Ok(FilterMode::PackedYuv422)
        );
        assert!(select_filter_mode(VLC_CODEC_I420, VLC_CODEC_I422).is_err());
        assert_eq!(
            get_packed_yuv_offsets(VLC_CODEC_UYVY),
            Ok(PackedYuvOffsets { y: 1, u: 0, v: 2 })
        );
    }

    #[test]
    fn planar_rotation_zero_and_90_degrees() {
        let fmt = VideoFormat::new(VLC_CODEC_I444, 4, 4);
        let mut filter = RotateFilter::create(
            &fmt,
            &fmt,
            RotateConfig {
                angle_deg: 0.0,
                use_motion: false,
            },
        )
        .unwrap();

        let mut y_plane = Plane::new(4, 4, 4).unwrap();
        for row in 0..4 {
            for col in 0..4 {
                y_plane.pixels[row * 4 + col] = (row * 16 + col * 4) as u8;
            }
        }
        let u_plane = Plane {
            pixels: vec![0x40; 16],
            ..Plane::new(4, 4, 4).unwrap()
        };
        let v_plane = Plane {
            pixels: vec![0xc0; 16],
            ..Plane::new(4, 4, 4).unwrap()
        };
        let mut src = Picture::new(fmt, vec![y_plane, u_plane, v_plane]);
        src.pts = vlc_tick_from_ms(42);

        let out_identity = filter.filter(&src).unwrap();
        assert_eq!(out_identity.pts, src.pts);
        // rotate.c applies a +0.5 (1<<11) bias before bilinear interpolation:
        // at (y=0, x=0): avg(0, 4, 16, 20) = 10; at (y=1, x=1): avg(20, 24, 36, 40) = 30.
        assert_eq!(out_identity.planes[Y_PLANE].pixels[0], 10);
        assert_eq!(out_identity.planes[Y_PLANE].pixels[4 + 1], 30);
        assert_eq!(out_identity.planes[Y_PLANE].pixels[4 + 2], 34);
        assert_eq!(out_identity.planes[U_PLANE].pixels[4 + 1], 0x40);

        filter.rotate_callback(&VlcValue::Float(90.0)).unwrap();
        let out_90 = filter.filter(&src).unwrap();
        // Rotation center (y=2, x=2) maps to avg(40, 44, 56, 60) = 50 at both 0 and 90 deg,
        // while (y=1, x=2) shifts to (line=2, col=3) -> avg(44, 60, 0, 0) = 26.
        assert_eq!(out_90.planes[Y_PLANE].pixels[2 * 4 + 2], 50);
        assert_eq!(out_90.planes[Y_PLANE].pixels[4 + 2], 26);
    }

    #[test]
    fn mouse_transform_and_motion_sensor() {
        let fmt = VideoFormat::new(VLC_CODEC_I420, 100, 100);
        // Motion angle = 90 deg * 20 = 1800
        let mut filter = RotateFilter::create_with_motion(
            &fmt,
            &fmt,
            RotateConfig {
                angle_deg: 0.0,
                use_motion: true,
            },
            Some(Box::new(FixedMotion(1800))),
        )
        .unwrap();

        let mut mouse = MouseState {
            x: 60,
            y: 50,
            pressed: 1,
        };
        filter.mouse(&mut mouse, None).unwrap();
        // Center is (50, 50), rx=10, ry=0, sin=4096, cos=0 -> (50, 60)
        assert_eq!(mouse.x, 50);
        assert_eq!(mouse.y, 60);
        assert_eq!(filter.sincos(), SinCos { sin: 4096, cos: 0 });
    }

    #[test]
    fn packed_yuv422_rotation_preserves_luma_and_chroma() {
        let fmt = VideoFormat::new(VLC_CODEC_YUYV, 4, 4);
        let mut filter = RotateFilter::create(
            &fmt,
            &fmt,
            RotateConfig {
                angle_deg: 0.0,
                use_motion: false,
            },
        )
        .unwrap();

        // 4 pixels wide in YUY2 => 8 bytes per row
        let mut plane = Plane::new(4, 8, 8).unwrap();
        for row in 0..4 {
            for pair in 0..2 {
                let base = row * 8 + pair * 4;
                plane.pixels[base] = (row * 4 + pair * 2 + 1) as u8; // Y0
                plane.pixels[base + 1] = 0x55; // U
                plane.pixels[base + 2] = (row * 4 + pair * 2 + 2) as u8; // Y1
                plane.pixels[base + 3] = 0xaa; // V
            }
        }
        let src = Picture::new(fmt, vec![plane]);
        let dst = filter.filter(&src).unwrap();
        assert_eq!(dst.planes[0].pixels, src.planes[0].pixels);
    }
}
