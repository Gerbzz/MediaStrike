//! Pure-Rust port of `videolan/vlc` `modules/video_filter/gradient.c`
//! (Gradient, edge detection, and Hough transform video filter).
//!
//! Upstream provenance:
//! - Source: `modules/video_filter/gradient.c`
//! - Copyright (C) 2000-2008 VLC authors and VideoLAN
//! - Authors: Samuel Hocevar <sam@zoy.org>, Antoine Cellerier <dionoea@videolan.org>
//! - License: LGPL-2.1-or-later

use std::collections::HashMap;
use std::f64::consts::PI;
use std::fmt;
use std::str::FromStr;
use std::sync::Mutex;

use crate::prelude::*;

/// Configuration option prefix (`FILTER_PREFIX`).
pub const FILTER_PREFIX: &str = "gradient-";

/// Module descriptor strings.
pub const FILTER_DESCRIPTION: &str = "Gradient video filter";
pub const FILTER_SHORTNAME: &str = "Gradient";
pub const GRADIENT_HELP: &str = "Apply color gradient or edge detection effects";

pub const MODE_TEXT: &str = "Distort mode";
pub const MODE_LONGTEXT: &str = "Distort mode, one of \"gradient\", \"edge\" and \"hough\".";

pub const COLOR_TEXT: &str = "Keep color";
pub const COLOR_LONGTEXT: &str =
    "This will keep the colors, otherwise the image will be turned white.";

pub const CARTOON_TEXT: &str = "Apply cartoon effect";
pub const CARTOON_LONGTEXT: &str =
    "Apply cartoon effect. It is only used by \"gradient\" and \"edge\".";

/// Supported mode names (`mode_list`).
pub const MODE_LIST: [&str; 3] = ["gradient", "edge", "hough"];
/// Human-readable mode labels (`mode_list_text`).
pub const MODE_LIST_TEXT: [&str; 3] = ["Gradient", "Edge", "Hough"];
/// Filter option suffixes (`ppsz_filter_options`).
pub const FILTER_OPTIONS: [&str; 3] = ["mode", "color", "cartoon"];

/// Standard VLC plane indices (`Y_PLANE`, `U_PLANE`, `V_PLANE`, `A_PLANE`).
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;
pub const A_PLANE: usize = 3;

/// Planar YUV FourCC codes accepted by `CASE_PLANAR_YUV` in `filter_picture.h`.
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");

/// Quantized edge direction constants (`THETA_*`).
pub const THETA_Y: u8 = 0; // |
pub const THETA_X: u8 = 1; // -
pub const THETA_P: u8 = 2; // /
pub const THETA_M: u8 = 3; // \

/// Number of angular steps in the Hough accumulator (`i_nb_steps`).
pub const HOUGH_NB_STEPS: usize = 90;

/// Gradient threshold used in `FilterEdge`.
pub const EDGE_GRADIENT_THRESHOLD: u32 = 40;

/// Gradient threshold used in cartoon mode of `FilterGradient`.
pub const CARTOON_GRADIENT_THRESHOLD: u32 = 60;

/// Distort / detection mode (`enum { GRADIENT, EDGE, HOUGH }`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum GradientMode {
    #[default]
    Gradient = 0,
    Edge = 1,
    Hough = 2,
}

impl GradientMode {
    /// Returns the canonical VLC option string for this mode.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Gradient => "gradient",
            Self::Edge => "edge",
            Self::Hough => "hough",
        }
    }
}

impl fmt::Display for GradientMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for GradientMode {
    type Err = VlcError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "gradient" => Ok(Self::Gradient),
            "edge" => Ok(Self::Edge),
            "hough" => Ok(Self::Hough),
            _ => Err(VlcError::InvalidArg(format!(
                "no valid gradient mode provided ({s})"
            ))),
        }
    }
}

/// Quantized gradient orientation for Canny-style non-maximum suppression.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum EdgeTheta {
    Vertical = THETA_Y,
    Horizontal = THETA_X,
    DiagonalPos = THETA_P,
    DiagonalNeg = THETA_M,
}

impl EdgeTheta {
    /// Quantizes `(gradx, grady)` using the exact upstream threshold logic.
    pub const fn from_gradient(gradx: i32, grady: i32) -> Self {
        let g2 = grady << 1;
        if g2 > gradx {
            Self::DiagonalPos
        } else if g2 < -gradx {
            Self::DiagonalNeg
        } else if gradx == 0 || grady.abs() > (gradx.abs() << 1) {
            Self::Vertical
        } else {
            Self::Horizontal
        }
    }

    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// Returns `true` if `chroma` matches `CASE_PLANAR_YUV`.
pub const fn is_supported_planar_yuv(chroma: VlcFourcc) -> bool {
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

/// Clamps a signed 32-bit integer into `0..=255` (`clip_uint8_vlc`).
#[inline]
pub const fn clip_uint8_vlc(a: i32) -> u8 {
    if (a & !255) != 0 {
        if a < 0 { 0 } else { 255 }
    } else {
        a as u8
    }
}

/// Single planar image buffer (`plane_t`).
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
    /// Creates a tightly-packed zeroed plane of `width x height` bytes.
    pub fn new(width: usize, height: usize) -> Self {
        Self::with_pitch(width, height, width, height)
    }

    /// Creates a plane with explicit visible dimensions and stride/line allocation.
    pub fn with_pitch(
        visible_pitch: usize,
        visible_lines: usize,
        pitch: usize,
        lines: usize,
    ) -> Self {
        let alloc_pitch = pitch.max(visible_pitch);
        let alloc_lines = lines.max(visible_lines);
        Self {
            pixels: vec![0u8; alloc_pitch.saturating_mul(alloc_lines)],
            lines: alloc_lines,
            pitch: alloc_pitch,
            pixel_pitch: 1,
            visible_lines,
            visible_pitch,
        }
    }

    /// Copies visible pixel rows from `src` (`plane_CopyPixels`).
    pub fn copy_pixels_from(&mut self, src: &Plane) {
        let copy_lines = self.visible_lines.min(src.visible_lines);
        let copy_bytes = self.visible_pitch.min(src.visible_pitch);
        for y in 0..copy_lines {
            let src_start = y * src.pitch;
            let dst_start = y * self.pitch;
            let Some(src_row) = src.pixels.get(src_start..src_start + copy_bytes) else {
                break;
            };
            let Some(dst_row) = self.pixels.get_mut(dst_start..dst_start + copy_bytes) else {
                break;
            };
            dst_row.copy_from_slice(src_row);
        }
    }

    /// Validates that `pixels` covers at least `visible_lines` rows of `visible_pitch`.
    fn validate_bounds(&self) -> VlcResult<()> {
        if self.visible_lines == 0 || self.visible_pitch == 0 {
            return Ok(());
        }
        let needed = (self.visible_lines - 1)
            .checked_mul(self.pitch)
            .and_then(|v| v.checked_add(self.visible_pitch))
            .ok_or_else(|| VlcError::InvalidArg("plane dimensions overflow".to_string()))?;
        if self.pixels.len() < needed || self.pitch < self.visible_pitch {
            return Err(VlcError::InvalidArg(
                "plane pixel buffer smaller than visible dimensions".to_string(),
            ));
        }
        Ok(())
    }
}

/// Planar video frame (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub chroma: VlcFourcc,
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Allocates a planar YUV picture for any supported `CASE_PLANAR_YUV` chroma.
    pub fn new_planar_yuv(chroma: VlcFourcc, width: usize, height: usize) -> VlcResult<Self> {
        if !is_supported_planar_yuv(chroma) {
            return Err(VlcError::Unsupported(format!(
                "Unsupported input chroma ({chroma})"
            )));
        }
        let (cw, ch) = match chroma {
            VLC_CODEC_I420 | VLC_CODEC_YV12 => (width.div_ceil(2), height.div_ceil(2)),
            VLC_CODEC_I422 => (width.div_ceil(2), height),
            VLC_CODEC_I411 => (width.div_ceil(4), height),
            VLC_CODEC_I410 => (width.div_ceil(4), height.div_ceil(4)),
            VLC_CODEC_I444 | VLC_CODEC_YUVA => (width, height),
            _ => unreachable!(),
        };
        let mut planes = vec![
            Plane::new(width, height),
            Plane::new(cw, ch),
            Plane::new(cw, ch),
        ];
        if chroma == VLC_CODEC_YUVA {
            planes.push(Plane::new(width, height));
        }
        Ok(Self { chroma, planes })
    }
}

/// Runtime configuration parameters for the gradient filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GradientConfig {
    pub mode: GradientMode,
    pub color: bool,
    pub cartoon: bool,
}

impl Default for GradientConfig {
    fn default() -> Self {
        Self {
            mode: GradientMode::Gradient,
            color: false,
            cartoon: true,
        }
    }
}

impl GradientConfig {
    /// Parses configuration from a VLC variable map (`config_ChainParse` + `var_CreateGet*`).
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();

        if let Some(VlcValue::String(s)) = vars.get("gradient-mode") {
            if !s.is_empty() {
                if let Ok(mode) = GradientMode::from_str(s) {
                    cfg.mode = mode;
                }
            }
        }
        if let Some(VlcValue::Bool(b)) = vars.get("gradient-color") {
            cfg.color = *b;
        }
        if let Some(VlcValue::Bool(b)) = vars.get("gradient-cartoon") {
            cfg.cartoon = *b;
        }
        cfg
    }
}

/// Mutable internal state and scratch buffers (`filter_sys_t`).
#[derive(Debug, Default)]
pub struct GradientState {
    pub config: GradientConfig,
    pub buf32: Vec<u32>,
    pub buf32_bis: Vec<u32>,
    pub buf8: Vec<u8>,
    pub pre_hough: Vec<i32>,
    pre_hough_dims: (usize, usize),
}

impl GradientState {
    pub fn new(config: GradientConfig) -> Self {
        Self {
            config,
            ..Self::default()
        }
    }

    /// Ensures `pre_hough` is populated for `(num_lines, src_visible)` (`FilterHough`).
    fn ensure_pre_hough(&mut self, num_lines: usize, src_visible: usize) -> VlcResult<()> {
        if !self.pre_hough.is_empty() && self.pre_hough_dims == (num_lines, src_visible) {
            return Ok(());
        }
        let total = num_lines
            .checked_mul(src_visible)
            .and_then(|v| v.checked_mul(HOUGH_NB_STEPS))
            .ok_or(VlcError::NoMem)?;

        self.pre_hough.clear();
        self.pre_hough.resize(total, 0);

        let d_step = PI / (HOUGH_NB_STEPS as f64);
        for i in 0..HOUGH_NB_STEPS {
            let angle = d_step * (i as f64);
            let d_sin = angle.sin();
            let d_cos = angle.cos();
            let step_base = i * num_lines;
            for y in 0..num_lines {
                let row_base = (step_base + y) * src_visible;
                let y_term = (y as f64) * d_cos;
                for x in 0..src_visible {
                    self.pre_hough[row_base + x] = ((x as f64) * d_sin + y_term).ceil() as i32;
                }
            }
        }
        self.pre_hough_dims = (num_lines, src_visible);
        Ok(())
    }

    /// Applies the configured filter pass (`Filter`).
    pub fn filter(&mut self, in_pic: &Picture, out_pic: &mut Picture) -> VlcResult<()> {
        validate_pictures(in_pic, out_pic)?;
        match self.config.mode {
            GradientMode::Edge => self.filter_edge(in_pic, out_pic),
            GradientMode::Gradient => self.filter_gradient(in_pic, out_pic),
            GradientMode::Hough => self.filter_hough(in_pic, out_pic),
        }
    }

    /// Sobel gradient / cartoon filter (`FilterGradient`).
    pub fn filter_gradient(&mut self, in_pic: &Picture, out_pic: &mut Picture) -> VlcResult<()> {
        validate_pictures(in_pic, out_pic)?;
        let src_visible = in_pic.planes[Y_PLANE].visible_pitch;
        let num_lines = in_pic.planes[Y_PLANE].visible_lines;
        let buf_len = num_lines.checked_mul(src_visible).ok_or(VlcError::NoMem)?;

        self.buf32.resize(buf_len, 0);
        prepare_chroma_planes(in_pic, out_pic, self.config.cartoon, false);
        gaussian_convolution(&in_pic.planes[Y_PLANE], &mut self.buf32);

        let src_pitch = in_pic.planes[Y_PLANE].pitch;
        let dst_pitch = out_pic.planes[Y_PLANE].pitch;
        let in_pix = &in_pic.planes[Y_PLANE].pixels;
        let out_pix = &mut out_pic.planes[Y_PLANE].pixels;
        let smooth = &self.buf32;

        for y in 1..num_lines.saturating_sub(1) {
            for x in 1..src_visible.saturating_sub(1) {
                let a = sobel_gradient_magnitude(smooth, src_visible, x, y);
                let out_idx = y * dst_pitch + x;
                if self.config.color {
                    if self.config.cartoon {
                        out_pix[out_idx] = if a > CARTOON_GRADIENT_THRESHOLD {
                            0x00
                        } else {
                            cartoon_quantize_luma(smooth[y * src_visible + x], in_pix[y * src_pitch + x])
                        };
                    } else {
                        out_pix[out_idx] = clip_uint8_vlc(a as i32);
                    }
                } else {
                    out_pix[out_idx] = if (a >> 8) != 0 { 0 } else { 0xff - (a as u8) };
                }
            }
        }
        Ok(())
    }

    /// Canny-inspired non-maximum suppression edge filter (`FilterEdge`).
    pub fn filter_edge(&mut self, in_pic: &Picture, out_pic: &mut Picture) -> VlcResult<()> {
        validate_pictures(in_pic, out_pic)?;
        let src_visible = in_pic.planes[Y_PLANE].visible_pitch;
        let num_lines = in_pic.planes[Y_PLANE].visible_lines;
        let buf_len = num_lines.checked_mul(src_visible).ok_or(VlcError::NoMem)?;

        self.buf32.resize(buf_len, 0);
        self.buf32_bis.resize(buf_len, 0);
        self.buf8.resize(buf_len, 0);

        prepare_chroma_planes(in_pic, out_pic, self.config.cartoon, true);
        gaussian_convolution(&in_pic.planes[Y_PLANE], &mut self.buf32);

        let smooth = &self.buf32;
        let grad = &mut self.buf32_bis;
        let theta = &mut self.buf8;

        for y in 1..num_lines.saturating_sub(1) {
            for x in 1..src_visible.saturating_sub(1) {
                let (gradx, grady) = sobel_gradient_xy(smooth, src_visible, x, y);
                let idx = y * src_visible + x;
                grad[idx] = (gradx.abs() + grady.abs()) as u32;
                theta[idx] = EdgeTheta::from_gradient(gradx, grady).as_u8();
            }
        }

        let src_pitch = in_pic.planes[Y_PLANE].pitch;
        let dst_pitch = out_pic.planes[Y_PLANE].pitch;
        let in_pix = &in_pic.planes[Y_PLANE].pixels;
        let out_pix = &mut out_pic.planes[Y_PLANE].pixels;

        for y in 1..num_lines.saturating_sub(1) {
            for x in 1..src_visible.saturating_sub(1) {
                let idx = y * src_visible + x;
                let g = grad[idx];
                let is_local_max = if g > EDGE_GRADIENT_THRESHOLD {
                    match theta[idx] {
                        THETA_Y => g > grad[(y - 1) * src_visible + x] && g > grad[(y + 1) * src_visible + x],
                        THETA_P => {
                            g > grad[(y - 1) * src_visible + x - 1]
                                && g > grad[(y + 1) * src_visible + x + 1]
                        }
                        THETA_M => {
                            g > grad[(y - 1) * src_visible + x + 1]
                                && g > grad[(y + 1) * src_visible + x - 1]
                        }
                        THETA_X => g > grad[y * src_visible + x - 1] && g > grad[y * src_visible + x + 1],
                        _ => false,
                    }
                } else {
                    false
                };

                let out_idx = y * dst_pitch + x;
                if is_local_max {
                    out_pix[out_idx] = 0;
                } else if self.config.cartoon {
                    out_pix[out_idx] = cartoon_quantize_luma(smooth[idx], in_pix[y * src_pitch + x]);
                }
            }
        }
        Ok(())
    }

    /// Hough line transform overlay filter (`FilterHough`).
    pub fn filter_hough(&mut self, in_pic: &Picture, out_pic: &mut Picture) -> VlcResult<()> {
        validate_pictures(in_pic, out_pic)?;
        let src_visible = in_pic.planes[Y_PLANE].visible_pitch;
        let num_lines = in_pic.planes[Y_PLANE].visible_lines;
        if num_lines == 0 || src_visible == 0 {
            return Ok(());
        }

        let diag = ((num_lines * num_lines + src_visible * src_visible) as f64).sqrt() as usize;
        if diag == 0 {
            return Ok(());
        }

        let buf_len = num_lines.checked_mul(src_visible).ok_or(VlcError::NoMem)?;
        self.buf32.resize(buf_len, 0);
        self.ensure_pre_hough(num_lines, src_visible)?;

        let mut hough = vec![0i32; diag * HOUGH_NB_STEPS];
        for plane_idx in 0..3 {
            out_pic.planes[plane_idx].copy_pixels_from(&in_pic.planes[plane_idx]);
        }

        gaussian_convolution(&in_pic.planes[Y_PLANE], &mut self.buf32);

        let mut i_max = 0i32;
        let mut i_rho_max = 0i32;
        let mut i_phi_max = 0usize;

        let half_diag = (diag as isize) / 2;
        let diag_isize = diag as isize;

        for y in 4..num_lines.saturating_sub(4) {
            for x in 4..src_visible.saturating_sub(4) {
                let a = sobel_gradient_magnitude(&self.buf32, src_visible, x, y);
                if (a >> 8) != 0 {
                    for i in 0..HOUGH_NB_STEPS {
                        let i_rho = self.pre_hough[(i * num_lines + y) * src_visible + x];
                        let idx = (i_rho as isize) + half_diag + (i as isize) * diag_isize;
                        if idx >= 0 {
                            if let Some(cell) = hough.get_mut(idx as usize) {
                                let prev = *cell;
                                *cell += 1;
                                if prev > i_max {
                                    i_max = *cell;
                                    i_rho_max = i_rho;
                                    i_phi_max = i;
                                }
                            }
                        }
                    }
                }
            }
        }

        let d_step = PI / (HOUGH_NB_STEPS as f64);
        let d_sin = (i_phi_max as f64 * d_step).sin();
        let d_cos = (i_phi_max as f64 * d_step).cos();

        if d_cos != 0.0 {
            let dst_pitch = out_pic.planes[Y_PLANE].pitch;
            let out_pix = &mut out_pic.planes[Y_PLANE].pixels;
            for x in 0..src_visible {
                let y = (((i_rho_max as f64) - (x as f64) * d_sin) / d_cos) as isize;
                if y >= 0 && (y as usize) < num_lines {
                    out_pix[(y as usize) * dst_pitch + x] = 255;
                }
            }
        }
        Ok(())
    }

    /// Updates a configuration variable (`GradientCallback`).
    pub fn apply_callback(&mut self, var_name: &str, new_val: &VlcValue) -> VlcResult<()> {
        match var_name {
            "gradient-mode" => {
                if let VlcValue::String(s) = new_val {
                    self.config.mode = GradientMode::from_str(s).unwrap_or(GradientMode::Gradient);
                    Ok(())
                } else {
                    Err(VlcError::BadVar)
                }
            }
            "gradient-color" => {
                if let VlcValue::Bool(b) = new_val {
                    self.config.color = *b;
                    Ok(())
                } else {
                    Err(VlcError::BadVar)
                }
            }
            "gradient-cartoon" => {
                if let VlcValue::Bool(b) = new_val {
                    self.config.cartoon = *b;
                    Ok(())
                } else {
                    Err(VlcError::BadVar)
                }
            }
            _ => Ok(()),
        }
    }
}

/// Thread-safe VLC gradient video filter instance (`Create` / `Filter` / `Destroy`).
#[derive(Debug)]
pub struct GradientFilter {
    chroma: VlcFourcc,
    state: Mutex<GradientState>,
}

impl GradientFilter {
    /// Creates and validates a gradient filter for `chroma` (`Create`).
    pub fn create(chroma: VlcFourcc, config: GradientConfig) -> VlcResult<Self> {
        if !is_supported_planar_yuv(chroma) {
            return Err(VlcError::Unsupported(format!(
                "Unsupported input chroma ({chroma})"
            )));
        }
        Ok(Self {
            chroma,
            state: Mutex::new(GradientState::new(config)),
        })
    }

    /// Creates a gradient filter from a variable map (`Create` + `config_ChainParse`).
    pub fn from_vars(chroma: VlcFourcc, vars: &HashMap<String, VlcValue>) -> VlcResult<Self> {
        Self::create(chroma, GradientConfig::from_vars(vars))
    }

    /// Returns the configured input/output chroma.
    pub const fn chroma(&self) -> VlcFourcc {
        self.chroma
    }

    /// Returns a snapshot of the current filter configuration.
    pub fn config(&self) -> VlcResult<GradientConfig> {
        let guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("gradient mutex poisoned".to_string()))?;
        Ok(guard.config)
    }

    /// Processes `in_pic` into `out_pic` (`Filter`).
    pub fn filter(&self, in_pic: &Picture, out_pic: &mut Picture) -> VlcResult<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("gradient mutex poisoned".to_string()))?;
        guard.filter(in_pic, out_pic)
    }

    /// Handles a dynamic variable update (`GradientCallback`).
    pub fn callback(
        &self,
        var_name: &str,
        _old_val: &VlcValue,
        new_val: &VlcValue,
    ) -> VlcResult<()> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| VlcError::Generic("gradient mutex poisoned".to_string()))?;
        guard.apply_callback(var_name, new_val)
    }

    /// Releases internal scratch buffers (`Destroy`).
    pub fn destroy(self) {
        drop(self);
    }
}

/// 5x5 Gaussian convolution (`GaussianConvolution`, sigma ~= 1.4).
///
/// Computes the integer approximation:
/// ```text
/// | 1  2  2  2  1 |
/// | 2  4  6  4  2 |
/// | 2  6  8  6  2 | / 64
/// | 2  4  6  4  2 |
/// | 1  2  2  2  1 |
/// ```
pub fn gaussian_convolution(in_plane: &Plane, smooth: &mut [u32]) {
    let src_pitch = in_plane.pitch;
    let src_visible = in_plane.visible_pitch;
    let num_lines = in_plane.visible_lines;
    let p = &in_plane.pixels;

    if num_lines < 5 || src_visible < 5 {
        return;
    }

    for y in 2..(num_lines - 2) {
        for x in 2..(src_visible - 2) {
            let r_m2 = (y - 2) * src_pitch;
            let r_m1 = (y - 1) * src_pitch;
            let r_0 = y * src_pitch;
            let r_p1 = (y + 1) * src_pitch;
            let r_p2 = (y + 2) * src_pitch;

            let top2 = (p[r_m2 + x - 2] as u32)
                + (((p[r_m2 + x - 1] as u32) + (p[r_m2 + x] as u32) + (p[r_m2 + x + 1] as u32))
                    << 1)
                + (p[r_m2 + x + 2] as u32);

            let mid_m1 = (p[r_m1 + x - 2] as u32)
                + ((p[r_m1 + x - 1] as u32) << 1)
                + (p[r_m1 + x] as u32) * 3
                + ((p[r_m1 + x + 1] as u32) << 1)
                + (p[r_m1 + x + 2] as u32);

            let mid_0 = (p[r_0 + x - 2] as u32)
                + (p[r_0 + x - 1] as u32) * 3
                + ((p[r_0 + x] as u32) << 2)
                + (p[r_0 + x + 1] as u32) * 3
                + (p[r_0 + x + 2] as u32);

            let mid_p1 = (p[r_p1 + x - 2] as u32)
                + ((p[r_p1 + x - 1] as u32) << 1)
                + (p[r_p1 + x] as u32) * 3
                + ((p[r_p1 + x + 1] as u32) << 1)
                + (p[r_p1 + x + 2] as u32);

            let bot2 = (p[r_p2 + x - 2] as u32)
                + (((p[r_p2 + x - 1] as u32) + (p[r_p2 + x] as u32) + (p[r_p2 + x + 1] as u32))
                    << 1)
                + (p[r_p2 + x + 2] as u32);

            smooth[y * src_visible + x] = (top2 + ((mid_m1 + mid_0 + mid_p1) << 1) + bot2) >> 6;
        }
    }
}

/// Computes signed Sobel `(gradx, grady)` at `(x, y)` on `smooth`.
#[inline]
pub fn sobel_gradient_xy(smooth: &[u32], stride: usize, x: usize, y: usize) -> (i32, i32) {
    let ym1 = (y - 1) * stride;
    let y0 = y * stride;
    let yp1 = (y + 1) * stride;

    let gradx = ((smooth[ym1 + x - 1] as i32) - (smooth[yp1 + x - 1] as i32))
        + (((smooth[ym1 + x] as i32) - (smooth[yp1 + x] as i32)) << 1)
        + ((smooth[ym1 + x + 1] as i32) - (smooth[yp1 + x + 1] as i32));

    let grady = ((smooth[ym1 + x - 1] as i32) - (smooth[ym1 + x + 1] as i32))
        + (((smooth[y0 + x - 1] as i32) - (smooth[y0 + x + 1] as i32)) << 1)
        + ((smooth[yp1 + x - 1] as i32) - (smooth[yp1 + x + 1] as i32));

    (gradx, grady)
}

/// Computes the L1 Sobel gradient magnitude `|gradx| + |grady|`.
#[inline]
pub fn sobel_gradient_magnitude(smooth: &[u32], stride: usize, x: usize, y: usize) -> u32 {
    let (gradx, grady) = sobel_gradient_xy(smooth, stride, x, y);
    (gradx.abs() + grady.abs()) as u32
}

/// 4-band cartoon luma quantization shared by `FilterGradient` and `FilterEdge`.
#[inline]
pub fn cartoon_quantize_luma(smooth_val: u32, in_luma: u8) -> u8 {
    let level = if smooth_val > 0xa0 {
        0xff_i32
    } else if smooth_val > 0x70 {
        0xa0_i32
    } else if smooth_val > 0x28 {
        0x70_i32
    } else {
        0x28_i32
    };
    let val = level - ((level - (in_luma as i32)) >> 2);
    clip_uint8_vlc(val)
}

fn prepare_chroma_planes(in_pic: &Picture, out_pic: &mut Picture, cartoon: bool, clear_y: bool) {
    if cartoon {
        out_pic.planes[U_PLANE].copy_pixels_from(&in_pic.planes[U_PLANE]);
        out_pic.planes[V_PLANE].copy_pixels_from(&in_pic.planes[V_PLANE]);
    } else {
        if clear_y {
            out_pic.planes[Y_PLANE].pixels.fill(0xff);
        }
        out_pic.planes[U_PLANE].pixels.fill(0x80);
        out_pic.planes[V_PLANE].pixels.fill(0x80);
    }
}

fn validate_pictures(in_pic: &Picture, out_pic: &Picture) -> VlcResult<()> {
    if in_pic.planes.len() < 3 || out_pic.planes.len() < 3 {
        return Err(VlcError::InvalidArg(
            "planar YUV picture requires at least 3 planes".to_string(),
        ));
    }
    for idx in 0..3 {
        in_pic.planes[idx].validate_bounds()?;
        out_pic.planes[idx].validate_bounds()?;
    }
    let in_y = &in_pic.planes[Y_PLANE];
    let out_y = &out_pic.planes[Y_PLANE];
    if out_y.visible_pitch < in_y.visible_pitch || out_y.visible_lines < in_y.visible_lines {
        return Err(VlcError::InvalidArg(
            "output Y plane smaller than input Y plane".to_string(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_parsing_and_chroma_support() {
        assert_eq!(GradientMode::from_str("gradient"), Ok(GradientMode::Gradient));
        assert_eq!(GradientMode::from_str("edge"), Ok(GradientMode::Edge));
        assert_eq!(GradientMode::from_str("hough"), Ok(GradientMode::Hough));
        assert!(GradientMode::from_str("unknown").is_err());

        assert!(is_supported_planar_yuv(VLC_CODEC_I420));
        assert!(is_supported_planar_yuv(VLC_CODEC_I422));
        assert!(is_supported_planar_yuv(VLC_CODEC_YUVA));
        assert!(!is_supported_planar_yuv(VlcFourcc::from_bytes(*b"RV32")));

        let unsupported = GradientFilter::create(
            VlcFourcc::from_bytes(*b"RV32"),
            GradientConfig::default(),
        );
        assert!(matches!(unsupported, Err(VlcError::Unsupported(_))));
    }

    #[test]
    fn clip_and_theta_quantization() {
        assert_eq!(clip_uint8_vlc(-50), 0);
        assert_eq!(clip_uint8_vlc(0), 0);
        assert_eq!(clip_uint8_vlc(128), 128);
        assert_eq!(clip_uint8_vlc(300), 255);

        assert_eq!(EdgeTheta::from_gradient(10, 10), EdgeTheta::DiagonalPos);
        assert_eq!(EdgeTheta::from_gradient(10, -10), EdgeTheta::DiagonalNeg);
        assert_eq!(EdgeTheta::from_gradient(0, 5), EdgeTheta::DiagonalPos);
        assert_eq!(EdgeTheta::from_gradient(0, 0), EdgeTheta::Vertical);
        assert_eq!(EdgeTheta::from_gradient(10, 1), EdgeTheta::Horizontal);
    }

    #[test]
    fn gradient_and_edge_detect_step_edge() {
        let w = 16;
        let h = 16;
        let mut in_pic = Picture::new_planar_yuv(VLC_CODEC_I420, w, h).unwrap();
        let mut out_pic = Picture::new_planar_yuv(VLC_CODEC_I420, w, h).unwrap();

        // Sharp vertical step from 0 to 255 at x = 8.
        for y in 0..h {
            for x in 0..w {
                in_pic.planes[Y_PLANE].pixels[y * w + x] = if x >= 8 { 255 } else { 0 };
            }
        }
        in_pic.planes[U_PLANE].pixels.fill(100);
        in_pic.planes[V_PLANE].pixels.fill(150);

        let filter = GradientFilter::create(
            VLC_CODEC_I420,
            GradientConfig {
                mode: GradientMode::Gradient,
                color: false,
                cartoon: false,
            },
        )
        .unwrap();
        filter.filter(&in_pic, &mut out_pic).unwrap();

        // Flat regions stay bright (255), step region turns dark (0), chroma neutralized.
        assert_eq!(out_pic.planes[Y_PLANE].pixels[8 * w + 3], 255);
        assert_eq!(out_pic.planes[Y_PLANE].pixels[8 * w + 8], 0);
        assert!(out_pic.planes[U_PLANE].pixels.iter().all(|&b| b == 0x80));
        assert!(out_pic.planes[V_PLANE].pixels.iter().all(|&b| b == 0x80));

        // Switch dynamically via callback to Edge mode + cartoon.
        filter
            .callback(
                "gradient-mode",
                &VlcValue::String("gradient".into()),
                &VlcValue::String("edge".into()),
            )
            .unwrap();
        filter
            .callback(
                "gradient-cartoon",
                &VlcValue::Bool(false),
                &VlcValue::Bool(true),
            )
            .unwrap();
        filter.filter(&in_pic, &mut out_pic).unwrap();

        assert!(out_pic.planes[U_PLANE].pixels.iter().all(|&b| b == 100));
        assert!(out_pic.planes[V_PLANE].pixels.iter().all(|&b| b == 150));
        assert_eq!(out_pic.planes[Y_PLANE].pixels[8 * w + 7], 0);
    }

    #[test]
    fn hough_mode_draws_strongest_line_without_panic() {
        let w = 20;
        let h = 20;
        let mut in_pic = Picture::new_planar_yuv(VLC_CODEC_I420, w, h).unwrap();
        let mut out_pic = Picture::new_planar_yuv(VLC_CODEC_I420, w, h).unwrap();

        for y in 0..h {
            for x in 0..w {
                in_pic.planes[Y_PLANE].pixels[y * w + x] = if y >= 10 { 255 } else { 0 };
            }
        }

        let filter = GradientFilter::create(
            VLC_CODEC_I420,
            GradientConfig {
                mode: GradientMode::Hough,
                color: false,
                cartoon: false,
            },
        )
        .unwrap();
        filter.filter(&in_pic, &mut out_pic).unwrap();

        let drew_line_in_upper_half = out_pic.planes[Y_PLANE].pixels[..10 * w]
            .iter()
            .any(|&p| p == 255);
        assert!(drew_line_in_upper_half);
    }
}
