//! Pure-Rust port of `videolan/vlc` `modules/video_filter/antiflicker.c`.
//!
//! Upstream provenance:
//! - Source: `modules/video_filter/antiflicker.c`
//! - Copyright (C) 2000-2011 VLC authors and VideoLAN
//! - Author: Dharani Prabhu <dharani.prabhu.s@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible GPL-2.0-or-later distribution under VLC licensing.
//!
//! Antiflicker video filter: stabilizes frame-to-frame luminance fluctuations using a
//! sliding-window moving average with scene-change reset and an optional temporal
//! softening pass on the Y plane while passing U/V planes through unmodified.

use std::sync::atomic::{AtomicI32, Ordering};

use crate::prelude::*;

/// Module human-readable description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Antiflicker video filter";
/// Module short name / shortcut (`set_shortname` / `add_shortcut`).
pub const MODULE_SHORTNAME: &str = "antiflicker";

/// Configuration option label for window size (`WINDOW_TEXT`).
pub const WINDOW_TEXT: &str = "Window size";
/// Configuration option long description for window size (`WINDOW_LONGTEXT`).
pub const WINDOW_LONGTEXT: &str = "Number of frames (0 to 100)";

/// Configuration option label for softening value (`SFTN_TEXT`).
pub const SFTN_TEXT: &str = "Softening value";
/// Configuration option long description for softening value (`SFTN_LONGTEXT`).
pub const SFTN_LONGTEXT: &str = "Number of frames consider for smoothening (0 to 30)";

/// Variable prefix (`FILTER_PREFIX`).
pub const FILTER_PREFIX: &str = "antiflicker-";
/// Full VLC variable name for the sliding window length.
pub const VAR_WINDOW_SIZE: &str = "antiflicker-window-size";
/// Full VLC variable name for the temporal softening threshold.
pub const VAR_SOFTENING_SIZE: &str = "antiflicker-softening-size";

/// Maximum supported moving-average window length (`MAX_WINDOW_SZ`).
pub const MAX_WINDOW_SZ: usize = 100;
/// Maximum supported softening threshold (`MAX_SOFTENING_SZ`).
pub const MAX_SOFTENING_SZ: usize = 31;
/// Default window size (`add_integer_with_range(..., 10, ...)`).
pub const DEFAULT_WINDOW_SIZE: i32 = 10;
/// Default softening size (`add_integer_with_range(..., 10, ...)`).
pub const DEFAULT_SOFTENING_SIZE: i32 = 10;
/// Luminance delta threshold above which a scene change is detected (`SCENE_CHANGE_THRESHOLD`).
pub const SCENE_CHANGE_THRESHOLD: i32 = 100;

/// Sentinel stored in the initial window slot before the first frame is processed.
const INITIAL_LUMINANCE_SENTINEL: i32 = 256;

/// Planar YUV plane index for luma (`Y_PLANE`).
pub const Y_PLANE: usize = 0;
/// Planar YUV plane index for Cb chroma (`U_PLANE`).
pub const U_PLANE: usize = 1;
/// Planar YUV plane index for Cr chroma (`V_PLANE`).
pub const V_PLANE: usize = 2;

/// `VLC_CODEC_I420` (`'I','4','2','0'`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// `VLC_CODEC_YV12` (`'Y','V','1','2'`).
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
/// `VLC_CODEC_I411` (`'I','4','1','1'`).
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
/// `VLC_CODEC_I410` (`'I','4','1','0'`).
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
/// `VLC_CODEC_I444` (`'I','4','4','4'`).
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
/// `VLC_CODEC_YUVA` (`'Y','U','V','A'`).
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
/// `VLC_CODEC_I422` (`'I','4','2','2'`).
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");

/// Returns `true` if `chroma` matches `CASE_PLANAR_YUV` from `filter_picture.h`.
pub const fn is_supported_planar_yuv(chroma: VlcFourcc) -> bool {
    let c = chroma.0;
    c == VLC_CODEC_I420.0
        || c == VLC_CODEC_YV12.0
        || c == VLC_CODEC_I411.0
        || c == VLC_CODEC_I410.0
        || c == VLC_CODEC_I444.0
        || c == VLC_CODEC_YUVA.0
        || c == VLC_CODEC_I422.0
}

/// Static module option metadata mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleOptionDesc {
    pub name: &'static str,
    pub default_value: i32,
    pub min_value: i32,
    pub max_value: i32,
    pub text: &'static str,
    pub longtext: &'static str,
}

/// Returns the two integer-range option descriptors registered by `antiflicker.c`.
pub const fn module_options() -> [ModuleOptionDesc; 2] {
    [
        ModuleOptionDesc {
            name: VAR_WINDOW_SIZE,
            default_value: DEFAULT_WINDOW_SIZE,
            min_value: 0,
            max_value: MAX_WINDOW_SZ as i32,
            text: WINDOW_TEXT,
            longtext: WINDOW_LONGTEXT,
        },
        ModuleOptionDesc {
            name: VAR_SOFTENING_SIZE,
            default_value: DEFAULT_SOFTENING_SIZE,
            min_value: 0,
            max_value: MAX_SOFTENING_SZ as i32,
            text: SFTN_TEXT,
            longtext: SFTN_LONGTEXT,
        },
    ]
}

/// Minimal video format descriptor (`video_format_t` fields used by `antiflicker.c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: usize,
    pub height: usize,
}

impl VideoFormat {
    pub const fn new(chroma: VlcFourcc, width: usize, height: usize) -> Self {
        Self { chroma, width, height }
    }
}

/// A single picture plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    /// Allocates a zeroed plane with explicit stride (`pitch`) and total `lines`.
    pub fn new(visible_pitch: usize, visible_lines: usize, pitch: usize, lines: usize) -> Self {
        let effective_pitch = pitch.max(visible_pitch);
        let effective_lines = lines.max(visible_lines);
        Self {
            pixels: vec![0; effective_pitch.saturating_mul(effective_lines)],
            lines: effective_lines,
            pitch: effective_pitch,
            visible_lines,
            visible_pitch,
        }
    }

    /// Allocates a tightly packed plane filled with `fill`.
    pub fn from_packed(width: usize, height: usize, fill: u8) -> Self {
        Self {
            pixels: vec![fill; width.saturating_mul(height)],
            lines: height,
            pitch: width,
            visible_lines: height,
            visible_pitch: width,
        }
    }
}

/// A planar video frame (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub planes: Vec<Plane>,
    pub pts: VlcTick,
}

impl Picture {
    /// Creates a zero-initialized planar YUV picture for the supported `chroma` formats.
    pub fn new_planar_yuv(chroma: VlcFourcc, width: usize, height: usize) -> VlcResult<Self> {
        if !is_supported_planar_yuv(chroma) {
            return Err(VlcError::Unsupported(format!(
                "Unsupported input chroma ({chroma})"
            )));
        }

        let (cw, ch) = match chroma.0 {
            x if x == VLC_CODEC_I420.0 || x == VLC_CODEC_YV12.0 => {
                (width.div_ceil(2), height.div_ceil(2))
            }
            x if x == VLC_CODEC_I422.0 => (width.div_ceil(2), height),
            x if x == VLC_CODEC_I411.0 => (width.div_ceil(4), height),
            x if x == VLC_CODEC_I410.0 => (width.div_ceil(4), height.div_ceil(4)),
            _ => (width, height),
        };

        let mut planes = vec![
            Plane::from_packed(width, height, 0),
            Plane::from_packed(cw, ch, 128),
            Plane::from_packed(cw, ch, 128),
        ];
        if chroma == VLC_CODEC_YUVA {
            planes.push(Plane::from_packed(width, height, 255));
        }

        Ok(Self {
            planes,
            pts: VLC_TICK_INVALID,
        })
    }
}

/// Runtime filter configuration corresponding to `antiflicker-*` variables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AntiflickerConfig {
    pub window_size: i32,
    pub softening_size: i32,
}

impl Default for AntiflickerConfig {
    fn default() -> Self {
        Self {
            window_size: DEFAULT_WINDOW_SIZE,
            softening_size: DEFAULT_SOFTENING_SIZE,
        }
    }
}

/// Copies visible pixels line-by-line between two planes (`plane_CopyPixels`).
pub fn plane_copy_pixels(dst: &mut Plane, src: &Plane) {
    let lines = dst.visible_lines.min(src.visible_lines);
    let cols = dst.visible_pitch.min(src.visible_pitch);
    if lines == 0 || cols == 0 {
        return;
    }

    for line in 0..lines {
        let src_start = line.saturating_mul(src.pitch);
        let dst_start = line.saturating_mul(dst.pitch);
        let Some(src_end) = src_start.checked_add(cols) else {
            break;
        };
        let Some(dst_end) = dst_start.checked_add(cols) else {
            break;
        };
        if src_end > src.pixels.len() || dst_end > dst.pixels.len() {
            break;
        }
        dst.pixels[dst_start..dst_end].copy_from_slice(&src.pixels[src_start..src_end]);
    }
}

/// Computes the rounded integer luminance average of `pic`'s `Y_PLANE` (`GetLuminanceAvg`).
pub fn get_luminance_avg(pic: &Picture) -> VlcResult<i32> {
    let y_plane = pic
        .planes
        .get(Y_PLANE)
        .ok_or_else(|| VlcError::InvalidArg("picture missing Y plane".into()))?;

    let num_lines = y_plane.visible_lines;
    let num_cols = y_plane.visible_pitch;
    let in_pitch = y_plane.pitch;

    if num_lines == 0 || num_cols == 0 {
        return Ok(0);
    }
    if in_pitch < num_cols {
        return Err(VlcError::InvalidArg(
            "Y plane pitch is smaller than visible_pitch".into(),
        ));
    }
    let required_len = (num_lines - 1)
        .checked_mul(in_pitch)
        .and_then(|off| off.checked_add(num_cols))
        .ok_or_else(|| VlcError::InvalidArg("Y plane dimensions overflow".into()))?;
    if y_plane.pixels.len() < required_len {
        return Err(VlcError::InvalidArg(
            "Y plane buffer smaller than declared visible dimensions".into(),
        ));
    }

    let mut lum_sum: u64 = 0;
    for line in 0..num_lines {
        let row_start = line * in_pitch;
        for &px in &y_plane.pixels[row_start..row_start + num_cols] {
            lum_sum += px as u64;
        }
    }

    let div = (num_lines as u64) * (num_cols as u64);
    Ok(((lum_sum + (div >> 1)) / div) as i32)
}

/// Pure-Rust state machine porting `filter_sys_t` and `Create`/`Filter`/`AntiFlickerCallback`.
#[derive(Debug)]
pub struct AntiflickerFilter {
    i_window_size: AtomicI32,
    i_softening: AtomicI32,
    ia_luminance_data: [i32; MAX_WINDOW_SZ],
    old_data: Vec<u8>,
    fmt_in: VideoFormat,
}

impl AntiflickerFilter {
    /// Allocates and initializes the antiflicker filter (`Create`).
    ///
    /// Mirrors `Create(filter_t *p_filter)` including planar YUV chroma validation,
    /// `old_data` allocation of `width * (height + 1)` bytes, and sentinel setup.
    pub fn create(fmt_in: VideoFormat, config: AntiflickerConfig) -> VlcResult<Self> {
        if !is_supported_planar_yuv(fmt_in.chroma) {
            return Err(VlcError::Unsupported(format!(
                "Unsupported input chroma ({})",
                fmt_in.chroma
            )));
        }

        let window_size = config.window_size.clamp(0, MAX_WINDOW_SZ as i32);
        let softening = config.softening_size.clamp(0, MAX_SOFTENING_SZ as i32);

        let old_len = fmt_in
            .height
            .checked_add(1)
            .and_then(|h| fmt_in.width.checked_mul(h))
            .ok_or(VlcError::NoMem)?;

        let mut old_data = Vec::new();
        old_data.try_reserve_exact(old_len).map_err(|_| VlcError::NoMem)?;
        old_data.resize(old_len, 0);

        let mut ia_luminance_data = [0_i32; MAX_WINDOW_SZ];
        if window_size > 0 {
            ia_luminance_data[(window_size as usize) - 1] = INITIAL_LUMINANCE_SENTINEL;
        }

        Ok(Self {
            i_window_size: AtomicI32::new(window_size),
            i_softening: AtomicI32::new(softening),
            ia_luminance_data,
            old_data,
            fmt_in,
        })
    }

    /// Returns the currently configured moving-average window size.
    pub fn window_size(&self) -> i32 {
        self.i_window_size.load(Ordering::SeqCst)
    }

    /// Returns the currently configured temporal softening threshold.
    pub fn softening_size(&self) -> i32 {
        self.i_softening.load(Ordering::SeqCst)
    }

    /// Returns the input video format used to initialize this filter.
    pub const fn input_format(&self) -> VideoFormat {
        self.fmt_in
    }

    /// Read-only view of the internal luminance history buffer (`ia_luminance_data`).
    pub const fn luminance_history(&self) -> &[i32; MAX_WINDOW_SZ] {
        &self.ia_luminance_data
    }

    /// Handles dynamic variable updates (`AntiFlickerCallback`).
    pub fn callback(
        &self,
        var_name: &str,
        _old_val: &VlcValue,
        new_val: &VlcValue,
    ) -> VlcResult<()> {
        let VlcValue::Int(raw) = *new_val else {
            return Err(VlcError::BadVar);
        };

        if var_name == VAR_WINDOW_SIZE {
            let clamped = raw.clamp(0, MAX_WINDOW_SZ as i64) as i32;
            self.i_window_size.store(clamped, Ordering::SeqCst);
            Ok(())
        } else if var_name == VAR_SOFTENING_SIZE {
            let clamped = raw.clamp(0, MAX_SOFTENING_SZ as i64) as i32;
            self.i_softening.store(clamped, Ordering::SeqCst);
            Ok(())
        } else {
            Err(VlcError::NoVar)
        }
    }

    /// Applies the antiflicker luminance stabilization and temporal softening (`Filter`).
    pub fn filter(&mut self, in_pic: &Picture, out_pic: &mut Picture) -> VlcResult<()> {
        if in_pic.planes.len() < 3 || out_pic.planes.len() < 3 {
            return Err(VlcError::InvalidArg(
                "antiflicker requires at least Y, U, and V planes".into(),
            ));
        }

        let window_size = self.i_window_size.load(Ordering::SeqCst).clamp(0, MAX_WINDOW_SZ as i32) as usize;
        let softening = self.i_softening.load(Ordering::SeqCst).clamp(0, MAX_SOFTENING_SZ as i32);

        if window_size == 0 {
            plane_copy_pixels(&mut out_pic.planes[Y_PLANE], &in_pic.planes[Y_PLANE]);
            plane_copy_pixels(&mut out_pic.planes[U_PLANE], &in_pic.planes[U_PLANE]);
            plane_copy_pixels(&mut out_pic.planes[V_PLANE], &in_pic.planes[V_PLANE]);
            return Ok(());
        }

        let lum_avg = get_luminance_avg(in_pic)?;

        let num_lines = in_pic.planes[Y_PLANE]
            .visible_lines
            .min(out_pic.planes[Y_PLANE].visible_lines);
        let num_cols = in_pic.planes[Y_PLANE]
            .visible_pitch
            .min(out_pic.planes[Y_PLANE].visible_pitch);
        let in_pitch = in_pic.planes[Y_PLANE].pitch;
        let out_pitch = out_pic.planes[Y_PLANE].pitch;

        if num_lines > 0 && num_cols > 0 {
            let out_req = (num_lines - 1)
                .checked_mul(out_pitch)
                .and_then(|off| off.checked_add(num_cols))
                .ok_or_else(|| VlcError::InvalidArg("output Y plane dimensions overflow".into()))?;
            if out_pic.planes[Y_PLANE].pixels.len() < out_req || out_pitch < num_cols {
                return Err(VlcError::InvalidArg(
                    "output Y plane buffer smaller than visible dimensions".into(),
                ));
            }
        }

        let last_idx = window_size - 1;
        let scene_changed = (lum_avg - self.ia_luminance_data[last_idx]).abs()
            > SCENE_CHANGE_THRESHOLD
            || self.ia_luminance_data[last_idx] == INITIAL_LUMINANCE_SENTINEL;

        if scene_changed {
            self.ia_luminance_data[..window_size].fill(lum_avg);
            plane_copy_pixels(&mut out_pic.planes[Y_PLANE], &in_pic.planes[Y_PLANE]);
        } else {
            self.ia_luminance_data.copy_within(1..window_size, 0);
            self.ia_luminance_data[last_idx] = lum_avg;

            let mut scale = 1.0_f32;
            if lum_avg > 0 {
                let filt: f32 = self.ia_luminance_data[..window_size]
                    .iter()
                    .map(|&v| v as f32)
                    .sum();
                scale = filt / ((window_size as f32) * (lum_avg as f32));
            }

            let shift: u32 = 8;
            let clamped_scale = if scale < 255.0_f32 { scale } else { 255.0_f32 };
            let scale_num = (clamped_scale * ((1_i32 << shift) as f32)) as i32;
            let round_bias = 1_i32 << (shift - 1);

            let in_pixels = &in_pic.planes[Y_PLANE].pixels;
            let out_pixels = &mut out_pic.planes[Y_PLANE].pixels;

            for line in 0..num_lines {
                let in_row = line * in_pitch;
                let out_row = line * out_pitch;
                for col in 0..num_cols {
                    let pixel_data = in_pixels[in_row + col] as i32;
                    let pixel_val = (scale_num * pixel_data + round_bias) >> shift;
                    out_pixels[out_row + col] = pixel_val.clamp(0, 255) as u8;
                }
            }
        }

        plane_copy_pixels(&mut out_pic.planes[U_PLANE], &in_pic.planes[U_PLANE]);
        plane_copy_pixels(&mut out_pic.planes[V_PLANE], &in_pic.planes[V_PLANE]);

        if scene_changed || softening == 0 {
            return Ok(());
        }

        let video_width = self.fmt_in.width;
        if num_cols > video_width {
            return Err(VlcError::InvalidArg(
                "frame width exceeds filter input format width".into(),
            ));
        }
        if num_lines > 0 && num_cols > 0 {
            let old_req = (num_lines - 1)
                .checked_mul(video_width)
                .and_then(|off| off.checked_add(num_cols))
                .ok_or_else(|| VlcError::InvalidArg("temporal buffer dimensions overflow".into()))?;
            if self.old_data.len() < old_req {
                return Err(VlcError::InvalidArg(
                    "frame height exceeds filter input format height".into(),
                ));
            }
        }

        let out_pixels = &mut out_pic.planes[Y_PLANE].pixels;
        let half_softening = softening >> 1;

        for line in 0..num_lines {
            let out_row = line * out_pitch;
            let old_row = line * video_width;
            for col in 0..num_cols {
                let pixel_data = out_pixels[out_row + col] as i32;
                let old_idx = old_row + col;
                let pixel_old = self.old_data[old_idx] as i32;
                let diff = (pixel_data - pixel_old).abs();

                if diff < softening {
                    if diff > half_softening {
                        self.old_data[old_idx] = ((pixel_data * 2 + pixel_old) / 3) as u8;
                    }
                } else {
                    self.old_data[old_idx] = pixel_data as u8;
                }
                out_pixels[out_row + col] = self.old_data[old_idx];
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_solid_i420(width: usize, height: usize, y_val: u8, u_val: u8, v_val: u8) -> Picture {
        let mut pic = Picture::new_planar_yuv(VLC_CODEC_I420, width, height).unwrap();
        pic.planes[Y_PLANE].pixels.fill(y_val);
        pic.planes[U_PLANE].pixels.fill(u_val);
        pic.planes[V_PLANE].pixels.fill(v_val);
        pic
    }

    #[test]
    fn rejects_non_planar_yuv_chroma() {
        let fmt = VideoFormat::new(VlcFourcc::from_bytes(*b"RGBA"), 16, 16);
        let err = AntiflickerFilter::create(fmt, AntiflickerConfig::default()).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
        assert!(is_supported_planar_yuv(VLC_CODEC_I420));
        assert!(is_supported_planar_yuv(VLC_CODEC_I422));
        assert!(!is_supported_planar_yuv(VlcFourcc::from_bytes(*b"RV24")));
    }

    #[test]
    fn luminance_avg_handles_strided_planes_and_rounding() {
        let mut pic = Picture {
            planes: vec![
                Plane {
                    pixels: vec![
                        10, 11, 250, 250, // row 0: visible 10, 11; padding 250
                        11, 11, 250, 250, // row 1: visible 11, 11; padding 250
                    ],
                    lines: 2,
                    pitch: 4,
                    visible_lines: 2,
                    visible_pitch: 2,
                },
                Plane::from_packed(1, 1, 128),
                Plane::from_packed(1, 1, 128),
            ],
            pts: VLC_TICK_0,
        };
        // Sum = 43, div = 4 -> (43 + 2) / 4 = 11
        assert_eq!(get_luminance_avg(&pic).unwrap(), 11);

        pic.planes[Y_PLANE].visible_lines = 0;
        assert_eq!(get_luminance_avg(&pic).unwrap(), 0);
    }

    #[test]
    fn scene_change_resets_window_and_moving_avg_stabilizes_flicker() {
        let fmt = VideoFormat::new(VLC_CODEC_I420, 4, 4);
        let cfg = AntiflickerConfig {
            window_size: 4,
            softening_size: 0,
        };
        let mut filter = AntiflickerFilter::create(fmt, cfg).unwrap();
        assert_eq!(filter.luminance_history()[3], INITIAL_LUMINANCE_SENTINEL);

        let mut out = Picture::new_planar_yuv(VLC_CODEC_I420, 4, 4).unwrap();

        // First frame triggers scene_changed (sentinel == 256) and fills window with 100.
        let f1 = make_solid_i420(4, 4, 100, 64, 192);
        filter.filter(&f1, &mut out).unwrap();
        assert_eq!(&filter.luminance_history()[..4], &[100, 100, 100, 100]);
        assert!(out.planes[Y_PLANE].pixels.iter().all(|&p| p == 100));
        assert!(out.planes[U_PLANE].pixels.iter().all(|&p| p == 64));
        assert!(out.planes[V_PLANE].pixels.iter().all(|&p| p == 192));

        // Second frame flickers up to 120 (within SCENE_CHANGE_THRESHOLD = 100).
        // Window becomes [100, 100, 100, 120], mean = 105, scale = 105 / 120 = 0.875.
        // 120 * 0.875 = 105.
        let f2 = make_solid_i420(4, 4, 120, 70, 200);
        filter.filter(&f2, &mut out).unwrap();
        assert_eq!(&filter.luminance_history()[..4], &[100, 100, 100, 120]);
        assert!(out.planes[Y_PLANE].pixels.iter().all(|&p| p == 105));
    }

    #[test]
    fn callback_updates_parameters_and_temporal_softening_blends() {
        let fmt = VideoFormat::new(VLC_CODEC_I420, 4, 4);
        let cfg = AntiflickerConfig {
            window_size: 2,
            softening_size: 10,
        };
        let mut filter = AntiflickerFilter::create(fmt, cfg).unwrap();

        filter
            .callback(VAR_SOFTENING_SIZE, &VlcValue::Int(10), &VlcValue::Int(20))
            .unwrap();
        assert_eq!(filter.softening_size(), 20);
        assert!(matches!(
            filter.callback(VAR_WINDOW_SIZE, &VlcValue::Void, &VlcValue::Bool(true)),
            Err(VlcError::BadVar)
        ));

        let mut out = Picture::new_planar_yuv(VLC_CODEC_I420, 4, 4).unwrap();
        // Frame 1: scene change -> passes through 100, old_data remains 0.
        let f1 = make_solid_i420(4, 4, 100, 128, 128);
        filter.filter(&f1, &mut out).unwrap();

        // Frame 2: same lum 100 -> diff |100 - 0| >= 20 -> old_data updated to 100.
        filter.filter(&f1, &mut out).unwrap();
        assert!(out.planes[Y_PLANE].pixels.iter().all(|&p| p == 100));

        // Frame 3: lum 115 -> window [100, 115], avg 107.5, scale ~0.9348 -> ~107.
        // diff = |107 - 100| = 7 <= softening/2 (10) -> output holds old_data (100).
        let f3 = make_solid_i420(4, 4, 115, 128, 128);
        filter.filter(&f3, &mut out).unwrap();
        assert!(out.planes[Y_PLANE].pixels.iter().all(|&p| p == 100));
    }
}
