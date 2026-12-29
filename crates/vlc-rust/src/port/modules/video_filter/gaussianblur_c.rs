//! Pure-Rust port of `videolan/vlc` `modules/video_filter/gaussianblur.c`.
//!
//! Upstream provenance:
//! - Source: `modules/video_filter/gaussianblur.c`
//! - Copyright (C) 2000-2007 VLC authors and VideoLAN
//! - Authors: Antoine Cellerier <dionoea -at- videolan -dot- org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Separable 2-pass Gaussian blur video filter for planar YUV 4:2:0 (`I420`, `YV12`)
//! and 4:2:2 (`I422`) pictures using fixed-point integer kernel weights (`1 << 8`).

use std::collections::HashMap;

use crate::prelude::*;

/// Minimum allowed Gaussian standard deviation (`SIGMA_MIN`).
pub const SIGMA_MIN: f64 = 0.01;
/// Maximum allowed Gaussian standard deviation (`SIGMA_MAX`).
pub const SIGMA_MAX: f64 = 4096.0;
/// Default Gaussian standard deviation.
pub const SIGMA_DEFAULT: f64 = 2.0;

/// Option label (`SIGMA_TEXT`).
pub const SIGMA_TEXT: &str = "Gaussian's std deviation";
/// Option description (`SIGMA_LONGTEXT`).
pub const SIGMA_LONGTEXT: &str = "Gaussian's standard deviation. The blurring will take into account pixels up to 3*sigma away in any direction.";
/// Module help string (`GAUSSIAN_HELP`).
pub const GAUSSIAN_HELP: &str = "Add a blurring effect";
/// Configuration prefix (`FILTER_PREFIX`).
pub const FILTER_PREFIX: &str = "gaussianblur-";
/// Supported filter option names (`ppsz_filter_options`).
pub const FILTER_OPTIONS: &[&str] = &["sigma"];

/// Planar YUV 4:2:0 (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// Planar YVU 4:2:0 (`VLC_CODEC_YV12`).
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
/// Planar YUV 4:2:2 (`VLC_CODEC_I422`).
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");

/// Luma plane index (`Y_PLANE`).
pub const Y_PLANE: usize = 0;
/// First chroma plane index (`U_PLANE`).
pub const U_PLANE: usize = 1;
/// Second chroma plane index (`V_PLANE`).
pub const V_PLANE: usize = 2;

/// Fixed-point scaling shift matching `DONT_USE_FLOATS` (`1 << 8`).
pub const FIXED_POINT_SHIFT: u32 = 8;

/// Returns `true` if `chroma` is supported by the Gaussian blur filter.
pub const fn is_supported_chroma(chroma: VlcFourcc) -> bool {
    chroma.0 == VLC_CODEC_I420.0 || chroma.0 == VLC_CODEC_YV12.0 || chroma.0 == VLC_CODEC_I422.0
}

/// Mirrors `video_format_IsSameChroma` for two `VlcFourcc` chromas.
pub const fn video_format_is_same_chroma(fmt_in: VlcFourcc, fmt_out: VlcFourcc) -> bool {
    fmt_in.0 == fmt_out.0
}

/// Planar video plane buffer mirroring VLC's `plane_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub visible_lines: usize,
    pub visible_pitch: usize,
    pub pitch: usize,
}

impl Plane {
    /// Creates a zero-initialized plane with the given visible dimensions and stride.
    pub fn new(visible_lines: usize, visible_pitch: usize, pitch: usize) -> VlcResult<Self> {
        if visible_pitch > pitch {
            return Err(VlcError::InvalidArg(format!(
                "visible_pitch ({visible_pitch}) exceeds pitch ({pitch})"
            )));
        }
        let byte_len = visible_lines
            .checked_mul(pitch)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            pixels: vec![0; byte_len],
            visible_lines,
            visible_pitch,
            pitch,
        })
    }

    /// Wraps an existing pixel buffer, validating layout bounds.
    pub fn from_pixels(
        pixels: Vec<u8>,
        visible_lines: usize,
        visible_pitch: usize,
        pitch: usize,
    ) -> VlcResult<Self> {
        if visible_pitch > pitch {
            return Err(VlcError::InvalidArg(format!(
                "visible_pitch ({visible_pitch}) exceeds pitch ({pitch})"
            )));
        }
        let required = visible_lines
            .checked_mul(pitch)
            .ok_or(VlcError::NoMem)?;
        if pixels.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "plane buffer length {} is smaller than required {required}",
                pixels.len()
            )));
        }
        Ok(Self {
            pixels,
            visible_lines,
            visible_pitch,
            pitch,
        })
    }
}

/// Planar video picture mirroring VLC's `picture_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub chroma: VlcFourcc,
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Allocates a planar picture for `I420`, `YV12`, or `I422` with optional row stride padding.
    pub fn new_planar(
        chroma: VlcFourcc,
        width: usize,
        height: usize,
        y_pitch: usize,
    ) -> VlcResult<Self> {
        if !is_supported_chroma(chroma) {
            return Err(VlcError::Unsupported(format!(
                "Unsupported input chroma ({chroma})"
            )));
        }
        if width > y_pitch {
            return Err(VlcError::InvalidArg(format!(
                "width ({width}) exceeds y_pitch ({y_pitch})"
            )));
        }

        let (chroma_w, chroma_h, chroma_pitch) = if chroma == VLC_CODEC_I422 {
            (width.div_ceil(2), height, y_pitch.div_ceil(2))
        } else {
            (width.div_ceil(2), height.div_ceil(2), y_pitch.div_ceil(2))
        };

        let y_plane = Plane::new(height, width, y_pitch)?;
        let u_plane = Plane::new(chroma_h, chroma_w, chroma_pitch)?;
        let v_plane = Plane::new(chroma_h, chroma_w, chroma_pitch)?;

        Ok(Self {
            chroma,
            planes: vec![y_plane, u_plane, v_plane],
        })
    }
}

/// Internal filter state mirroring `filter_sys_t`.
#[derive(Debug, Clone)]
pub struct GaussianBlurSys {
    sigma: f64,
    dim: usize,
    distribution: Vec<i32>,
    buffer: Vec<i64>,
    scale: Vec<i64>,
    cached_y_dims: Option<(usize, usize, usize)>,
}

/// Computes the 1D Gaussian kernel radius (`i_dim = (int)(3.0 * sigma)`) and fixed-point
/// distribution table (`pt_distribution`), mirroring `gaussianblur_InitDistribution`.
pub fn init_distribution(sigma: f64) -> VlcResult<(usize, Vec<i32>)> {
    if !sigma.is_finite() || sigma <= 0.0 {
        return Err(VlcError::InvalidArg(
            "sigma must be greater than zero".to_string(),
        ));
    }

    let raw_dim = 3.0 * sigma;
    if raw_dim >= (isize::MAX as f64) / 4.0 {
        return Err(VlcError::NoMem);
    }

    let dim = raw_dim as usize;
    let len = dim
        .checked_mul(2)
        .and_then(|v| v.checked_add(1))
        .ok_or(VlcError::NoMem)?;

    let mut distribution = Vec::with_capacity(len);
    let f_factor = (1_u32 << FIXED_POINT_SHIFT) as f32;
    let denom = 2.0 * std::f64::consts::PI * sigma * sigma;

    let dim_i = dim as isize;
    for x in -dim_i..=dim_i {
        let xf = x as f64;
        let f_distribution = ((-(xf * xf) / (sigma * sigma)).exp() / denom).sqrt() as f32;
        distribution.push((f_distribution * f_factor) as i32);
    }

    Ok((dim, distribution))
}

/// Gaussian blur video filter instance (`filter_t` + `filter_sys_t`).
#[derive(Debug, Clone)]
pub struct GaussianBlurFilter {
    chroma_in: VlcFourcc,
    chroma_out: VlcFourcc,
    sys: GaussianBlurSys,
}

impl GaussianBlurFilter {
    /// Creates and initializes a Gaussian blur filter, mirroring `Create(filter_t *)`.
    pub fn create(chroma_in: VlcFourcc, chroma_out: VlcFourcc, sigma: f64) -> VlcResult<Self> {
        if !is_supported_chroma(chroma_in) {
            return Err(VlcError::Unsupported(format!(
                "Unsupported input chroma ({chroma_in})"
            )));
        }
        if !video_format_is_same_chroma(chroma_in, chroma_out) {
            return Err(VlcError::Generic(
                "Input and output chromas don't match".to_string(),
            ));
        }
        if !sigma.is_finite() || sigma <= 0.0 {
            return Err(VlcError::Generic(
                "sigma must be greater than zero".to_string(),
            ));
        }

        let (dim, distribution) = init_distribution(sigma)?;
        Ok(Self {
            chroma_in,
            chroma_out,
            sys: GaussianBlurSys {
                sigma,
                dim,
                distribution,
                buffer: Vec::new(),
                scale: Vec::new(),
                cached_y_dims: None,
            },
        })
    }

    /// Creates a filter from a `VlcValue` option map (checking `"gaussianblur-sigma"` then `"sigma"`).
    pub fn from_config_map(
        chroma_in: VlcFourcc,
        chroma_out: VlcFourcc,
        options: &HashMap<String, VlcValue>,
    ) -> VlcResult<Self> {
        let val = options
            .get("gaussianblur-sigma")
            .or_else(|| options.get("sigma"));
        let sigma = match val {
            None => SIGMA_DEFAULT,
            Some(VlcValue::Float(f)) => f64::from(*f),
            Some(VlcValue::Int(i)) => *i as f64,
            Some(VlcValue::String(s)) => s
                .trim()
                .parse::<f64>()
                .map_err(|_| VlcError::BadVar)?,
            Some(_) => return Err(VlcError::BadVar),
        };
        Self::create(chroma_in, chroma_out, sigma)
    }

    /// Returns the configured standard deviation (`sigma`).
    pub const fn sigma(&self) -> f64 {
        self.sys.sigma
    }

    /// Returns the kernel half-width (`i_dim`).
    pub const fn dim(&self) -> usize {
        self.sys.dim
    }

    /// Returns the total 1D kernel width (`2 * i_dim + 1`).
    pub const fn kernel_width(&self) -> usize {
        self.sys.dim * 2 + 1
    }

    /// Returns the fixed-point 1D distribution table (`pt_distribution`).
    pub fn distribution(&self) -> &[i32] {
        &self.sys.distribution
    }

    /// Applies the 2-pass separable Gaussian blur from `pic` into `out_pic`, mirroring `Filter`.
    pub fn filter(&mut self, pic: &Picture, out_pic: &mut Picture) -> VlcResult<()> {
        if pic.chroma != self.chroma_in || out_pic.chroma != self.chroma_out {
            return Err(VlcError::Generic(
                "Picture chroma does not match filter format".to_string(),
            ));
        }
        if pic.planes.is_empty() || pic.planes.len() != out_pic.planes.len() {
            return Err(VlcError::InvalidArg(
                "Input and output plane counts must match and be non-empty".to_string(),
            ));
        }

        let y_plane = &pic.planes[Y_PLANE];
        let y_vis_lines = y_plane.visible_lines;
        let y_vis_pitch = y_plane.visible_pitch;
        let y_pitch = y_plane.pitch;

        let y_plane_elems = y_vis_lines.checked_mul(y_pitch).ok_or(VlcError::NoMem)?;
        if y_plane_elems == 0 || y_vis_pitch == 0 {
            return Ok(());
        }
        if y_vis_pitch > y_pitch || y_plane.pixels.len() < y_plane_elems {
            return Err(VlcError::InvalidArg(
                "Invalid luma plane dimensions or buffer length".to_string(),
            ));
        }

        let dim = self.sys.dim;
        let dim_i = dim as isize;

        if self.sys.buffer.len() < y_plane_elems {
            self.sys.buffer.resize(y_plane_elems, 0);
        }

        if self.sys.cached_y_dims != Some((y_vis_lines, y_vis_pitch, y_pitch)) {
            self.sys.scale.resize(y_plane_elems, 0);

            // Exact factorization of the nested C loop over (y, x):
            // sum_{y, x} d[y+dim]*d[x+dim] == (sum_y d[y+dim]) * (sum_x d[x+dim]).
            let row_sums: Vec<i64> = (0..y_vis_lines)
                .map(|i_line| {
                    let y_min = (-dim_i).max(-(i_line as isize));
                    let y_max = dim_i.min((y_vis_lines - i_line - 1) as isize);
                    (y_min..=y_max)
                        .map(|y| i64::from(self.sys.distribution[(y + dim_i) as usize]))
                        .sum()
                })
                .collect();

            let col_sums: Vec<i64> = (0..y_vis_pitch)
                .map(|i_col| {
                    let x_min = (-dim_i).max(-(i_col as isize));
                    let x_max = dim_i.min((y_vis_pitch - i_col - 1) as isize);
                    (x_min..=x_max)
                        .map(|x| i64::from(self.sys.distribution[(x + dim_i) as usize]))
                        .sum()
                })
                .collect();

            for (i_line, &r_sum) in row_sums.iter().enumerate() {
                let row_off = i_line * y_pitch;
                for (i_col, &c_sum) in col_sums.iter().enumerate() {
                    self.sys.scale[row_off + i_col] = r_sum * c_sum;
                }
            }

            self.sys.cached_y_dims = Some((y_vis_lines, y_vis_pitch, y_pitch));
        }

        let distribution = &self.sys.distribution;
        let scale = &self.sys.scale;
        let buffer = &mut self.sys.buffer;

        for (in_plane, out_plane) in pic.planes.iter().zip(out_pic.planes.iter_mut()) {
            let vis_lines = in_plane.visible_lines;
            let vis_pitch = in_plane.visible_pitch;
            let in_pitch = in_plane.pitch;
            let out_pitch = out_plane.pitch;

            if vis_lines == 0 || vis_pitch == 0 {
                continue;
            }
            if vis_pitch > in_pitch
                || vis_pitch > out_pitch
                || out_plane.visible_lines < vis_lines
                || out_plane.visible_pitch < vis_pitch
            {
                return Err(VlcError::InvalidArg(
                    "Plane dimensions do not match between input and output".to_string(),
                ));
            }

            let in_elems = vis_lines.checked_mul(in_pitch).ok_or(VlcError::NoMem)?;
            let out_elems = vis_lines.checked_mul(out_pitch).ok_or(VlcError::NoMem)?;
            if in_plane.pixels.len() < in_elems || out_plane.pixels.len() < out_elems {
                return Err(VlcError::InvalidArg(
                    "Plane pixel buffer shorter than required stride * lines".to_string(),
                ));
            }
            if buffer.len() < in_elems {
                buffer.resize(in_elems, 0);
            }

            if vis_lines > y_vis_lines || vis_pitch > y_vis_pitch {
                return Err(VlcError::InvalidArg(
                    "Plane dimensions exceed luma plane dimensions".to_string(),
                ));
            }
            let x_factor = (y_vis_pitch / vis_pitch).saturating_sub(1);
            let y_factor = (y_vis_lines / vis_lines).saturating_sub(1);
            if x_factor > 1 || y_factor > 1 {
                return Err(VlcError::InvalidArg(
                    "Unsupported subsampling factor for plane".to_string(),
                ));
            }
            let x_step = (x_factor + 1) as isize;
            let y_step = (y_factor + 1) as isize;

            let p_in = &in_plane.pixels;
            let p_out = &mut out_plane.pixels;

            // Horizontal pass
            for i_line in 0..vis_lines {
                let row_off = i_line * in_pitch;
                for i_col in 0..vis_pitch {
                    let c = row_off + i_col;
                    let x_min = (-dim_i).max(-((i_col as isize) * x_step));
                    let x_max = dim_i.min(((vis_pitch - i_col) as isize) * x_step - 1);

                    let mut t_value: i64 = 0;
                    for x in x_min..=x_max {
                        let sample_idx = (c as isize + (x >> x_factor)) as usize;
                        t_value +=
                            i64::from(distribution[(x + dim_i) as usize]) * i64::from(p_in[sample_idx]);
                    }
                    buffer[c] = t_value;
                }
            }

            // Vertical pass
            for i_line in 0..vis_lines {
                let in_row_off = i_line * in_pitch;
                let out_row_off = i_line * out_pitch;
                let scale_row_off = (i_line << y_factor) * y_pitch;

                for i_col in 0..vis_pitch {
                    let c = in_row_off + i_col;
                    let y_min = (-dim_i).max(-((i_line as isize) * y_step));
                    let y_max = dim_i.min(((vis_lines - i_line) as isize) * y_step - 1);

                    let mut t_value: i64 = 0;
                    for y in y_min..=y_max {
                        let buf_idx = (c as isize + (y >> y_factor) * (in_pitch as isize)) as usize;
                        t_value += i64::from(distribution[(y + dim_i) as usize]) * buffer[buf_idx];
                    }

                    let t_scale = scale[scale_row_off + (i_col << x_factor)];
                    p_out[out_row_off + i_col] = if t_scale == 0 {
                        0
                    } else {
                        (t_value / t_scale).clamp(0, 255) as u8
                    };
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_validation() {
        let rgba = VlcFourcc::from_bytes(*b"RGBA");
        assert!(GaussianBlurFilter::create(rgba, rgba, SIGMA_DEFAULT).is_err());
        assert!(GaussianBlurFilter::create(VLC_CODEC_I420, VLC_CODEC_YV12, SIGMA_DEFAULT).is_err());
        assert!(GaussianBlurFilter::create(VLC_CODEC_I420, VLC_CODEC_I420, 0.0).is_err());
        assert!(GaussianBlurFilter::create(VLC_CODEC_I420, VLC_CODEC_I420, -1.0).is_err());
        assert!(GaussianBlurFilter::create(VLC_CODEC_I420, VLC_CODEC_I420, f64::NAN).is_err());

        for &chroma in &[VLC_CODEC_I420, VLC_CODEC_YV12, VLC_CODEC_I422] {
            let f = GaussianBlurFilter::create(chroma, chroma, SIGMA_DEFAULT).unwrap();
            assert_eq!(f.sigma(), SIGMA_DEFAULT);
        }

        let mut opts = HashMap::new();
        opts.insert("gaussianblur-sigma".to_string(), VlcValue::Float(1.5));
        let f = GaussianBlurFilter::from_config_map(VLC_CODEC_I420, VLC_CODEC_I420, &opts).unwrap();
        assert_eq!(f.sigma(), 1.5);
    }

    #[test]
    fn test_distribution_symmetry_and_width() {
        let (dim, dist) = init_distribution(2.0).unwrap();
        assert_eq!(dim, 6);
        assert_eq!(dist.len(), 13);
        assert_eq!(dist[dim], 51);
        for k in 1..=dim {
            assert_eq!(dist[dim - k], dist[dim + k]);
            assert!(dist[dim - k + 1] >= dist[dim - k]);
        }
    }

    #[test]
    fn test_constant_image_preserves_intensity() {
        let mut filter =
            GaussianBlurFilter::create(VLC_CODEC_I420, VLC_CODEC_I420, 2.0).unwrap();
        let mut pic = Picture::new_planar(VLC_CODEC_I420, 16, 16, 16).unwrap();
        pic.planes[Y_PLANE].pixels.fill(128);
        pic.planes[U_PLANE].pixels.fill(90);
        pic.planes[V_PLANE].pixels.fill(200);

        let mut out = Picture::new_planar(VLC_CODEC_I420, 16, 16, 16).unwrap();
        filter.filter(&pic, &mut out).unwrap();

        assert!(out.planes[Y_PLANE].pixels.iter().all(|&p| p == 128));
        assert!(out.planes[U_PLANE].pixels.iter().all(|&p| p == 90));
        assert!(out.planes[V_PLANE].pixels.iter().all(|&p| p == 200));
    }

    #[test]
    fn test_impulse_blur_symmetry_and_stride_safety() {
        let mut filter =
            GaussianBlurFilter::create(VLC_CODEC_I422, VLC_CODEC_I422, 1.5).unwrap();
        // Use padded stride (pitch=20 > visible_pitch=16) to verify stride handling.
        let mut pic = Picture::new_planar(VLC_CODEC_I422, 16, 16, 20).unwrap();
        pic.planes[Y_PLANE].pixels[8 * 20 + 8] = 255;
        pic.planes[U_PLANE].pixels.fill(128);
        pic.planes[V_PLANE].pixels.fill(128);

        let mut out = Picture::new_planar(VLC_CODEC_I422, 16, 16, 20).unwrap();
        out.planes[Y_PLANE].pixels.fill(77);
        filter.filter(&pic, &mut out).unwrap();

        let y_out = &out.planes[Y_PLANE].pixels;
        let center = y_out[8 * 20 + 8];
        assert!(center > 0 && center < 255);
        assert_eq!(y_out[8 * 20 + 7], y_out[8 * 20 + 9]);
        assert_eq!(y_out[7 * 20 + 8], y_out[9 * 20 + 8]);
        assert!(y_out[8 * 20 + 7] > 0 && y_out[8 * 20 + 7] < center);
        // Padding bytes beyond visible_pitch remain untouched.
        assert_eq!(y_out[8 * 20 + 18], 77);
    }
}
