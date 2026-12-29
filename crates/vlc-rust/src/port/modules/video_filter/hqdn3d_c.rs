//! Pure-Rust port of `videolan/vlc` module `modules/video_filter/hqdn3d.c`
//! (and its inline DSP helper `modules/video_filter/hqdn3d.h`).
//!
//! Original C module:
//! - `hqdn3d.c`: High Quality 3D Denoiser filter (ported from MPlayer)
//! - Copyright (C) 2011 VLC authors and VideoLAN (Cheng Sun)
//! - Copyright (C) 2003 Daniel Moreno (MPlayer `hqdn3d.h`)
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//!   (GPL-2.0-or-later).

use std::sync::Mutex;

use crate::prelude::*;

/// Variable prefix used for all `hqdn3d` configuration options (`FILTER_PREFIX`).
pub const FILTER_PREFIX: &str = "hqdn3d-";

/// Module short name (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "HQ Denoiser 3D";
/// Module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "High Quality 3D Denoiser filter";
/// Module shortcut (`add_shortcut`).
pub const MODULE_SHORTCUT: &str = "hqdn3d";

/// Option descriptions matching `hqdn3d.c`.
pub const LUMA_SPAT_TEXT: &str = "Spatial luma strength (0-254)";
pub const CHROMA_SPAT_TEXT: &str = "Spatial chroma strength (0-254)";
pub const LUMA_TEMP_TEXT: &str = "Temporal luma strength (0-254)";
pub const CHROMA_TEMP_TEXT: &str = "Temporal chroma strength (0-254)";

/// Default parameter values (`add_float_with_range`).
pub const DEFAULT_LUMA_SPAT: f32 = 4.0;
pub const DEFAULT_CHROMA_SPAT: f32 = 3.0;
pub const DEFAULT_LUMA_TEMP: f32 = 6.0;
pub const DEFAULT_CHROMA_TEMP: f32 = 4.5;

/// Valid parameter range (`0.0..=254.0`).
pub const STRENGTH_MIN: f32 = 0.0;
pub const STRENGTH_MAX: f32 = 254.0;

/// Option names parsed by `config_ChainParse` (`filter_options`).
pub const FILTER_OPTIONS: [&str; 4] = [
    "luma-spat",
    "chroma-spat",
    "luma-temp",
    "chroma-temp",
];

/// Full option variable names (`FILTER_PREFIX + option`).
pub const VAR_LUMA_SPAT: &str = "hqdn3d-luma-spat";
pub const VAR_CHROMA_SPAT: &str = "hqdn3d-chroma-spat";
pub const VAR_LUMA_TEMP: &str = "hqdn3d-luma-temp";
pub const VAR_CHROMA_TEMP: &str = "hqdn3d-chroma-temp";

/// Lookup table length per coefficient set (`512 * 16` from `hqdn3d.h`).
pub const COEF_LUT_SIZE: usize = 512 * 16;
/// Zero-difference center index (`16 * 256` from `hqdn3d.h`).
pub const COEF_CENTER: usize = 16 * 256;

/// Subsampling scale for a single video plane (`vlc_chroma_description_t::p[i]`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlaneScale {
    pub w: VlcRational,
    pub h: VlcRational,
}

/// Chroma layout description (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub fourcc: VlcFourcc,
    pub plane_count: usize,
    pub pixel_size: usize,
    pub planes: [PlaneScale; 3],
}

/// Look up a standard VLC chroma description (`vlc_fourcc_GetChromaDescription`).
pub const fn get_chroma_description(fourcc: VlcFourcc) -> Option<ChromaDescription> {
    let unit = PlaneScale {
        w: VlcRational::new(1, 1),
        h: VlcRational::new(1, 1),
    };
    let half_wh = PlaneScale {
        w: VlcRational::new(1, 2),
        h: VlcRational::new(1, 2),
    };
    let half_w = PlaneScale {
        w: VlcRational::new(1, 2),
        h: VlcRational::new(1, 1),
    };
    let quarter_w = PlaneScale {
        w: VlcRational::new(1, 4),
        h: VlcRational::new(1, 1),
    };
    let quarter_wh = PlaneScale {
        w: VlcRational::new(1, 4),
        h: VlcRational::new(1, 4),
    };

    match &fourcc.to_bytes() {
        b"I420" | b"YV12" | b"J420" | b"IYUV" => Some(ChromaDescription {
            fourcc,
            plane_count: 3,
            pixel_size: 1,
            planes: [unit, half_wh, half_wh],
        }),
        b"I422" | b"J422" => Some(ChromaDescription {
            fourcc,
            plane_count: 3,
            pixel_size: 1,
            planes: [unit, half_w, half_w],
        }),
        b"I444" | b"J444" => Some(ChromaDescription {
            fourcc,
            plane_count: 3,
            pixel_size: 1,
            planes: [unit, unit, unit],
        }),
        b"I411" => Some(ChromaDescription {
            fourcc,
            plane_count: 3,
            pixel_size: 1,
            planes: [unit, quarter_w, quarter_w],
        }),
        b"I410" => Some(ChromaDescription {
            fourcc,
            plane_count: 3,
            pixel_size: 1,
            planes: [unit, quarter_wh, quarter_wh],
        }),
        b"NV12" | b"NV21" => Some(ChromaDescription {
            fourcc,
            plane_count: 2,
            pixel_size: 1,
            planes: [unit, half_wh, unit],
        }),
        b"RGBA" | b"BGRA" | b"ARGB" => Some(ChromaDescription {
            fourcc,
            plane_count: 1,
            pixel_size: 4,
            planes: [unit, unit, unit],
        }),
        b"I0AL" | b"I09L" => Some(ChromaDescription {
            fourcc,
            plane_count: 3,
            pixel_size: 2,
            planes: [unit, half_wh, half_wh],
        }),
        _ => None,
    }
}

/// Video format subset used by `hqdn3d` (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: usize,
    pub height: usize,
}

impl VideoFormat {
    pub const fn new(chroma: VlcFourcc, width: usize, height: usize) -> Self {
        Self {
            chroma,
            width,
            height,
        }
    }

    /// Equivalent to `video_format_IsSameChroma`.
    pub const fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma.0 == other.chroma.0
    }
}

/// Single planar image buffer (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
}

impl PicturePlane {
    pub fn new_zeroed(width: usize, height: usize, pitch: usize) -> VlcResult<Self> {
        let effective_pitch = pitch.max(width);
        let len = effective_pitch
            .checked_mul(height)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            pixels: vec![0u8; len],
            pitch: effective_pitch,
        })
    }
}

/// Planar video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
    pub pts: VlcTick,
    pub dts: VlcTick,
    pub length: VlcTick,
    pub flags: u32,
    pub meta: VlcMeta,
}

impl Picture {
    /// Allocate a zero-initialized picture matching `format` and `chroma`.
    pub fn new_from_chroma(format: VideoFormat, chroma: &ChromaDescription) -> VlcResult<Self> {
        let mut planes = Vec::with_capacity(chroma.plane_count);
        for i in 0..chroma.plane_count.min(3) {
            let pw = plane_dim(format.width, chroma.planes[i].w)?;
            let ph = plane_dim(format.height, chroma.planes[i].h)?;
            planes.push(PicturePlane::new_zeroed(pw, ph, pw)?);
        }
        Ok(Self {
            format,
            planes,
            pts: VLC_TICK_INVALID,
            dts: VLC_TICK_INVALID,
            length: 0,
            flags: 0,
            meta: VlcMeta::new(),
        })
    }

    /// Copy timing and metadata fields from `src` (`CopyInfoAndRelease`).
    pub fn copy_info_from(&mut self, src: &Picture) {
        self.pts = src.pts;
        self.dts = src.dts;
        self.length = src.length;
        self.flags = src.flags;
        self.meta = src.meta.clone();
    }
}

fn plane_dim(dim: usize, ratio: VlcRational) -> VlcResult<usize> {
    if ratio.den == 0 {
        return Err(VlcError::InvalidArg("chroma scale denominator is zero".into()));
    }
    let scaled = dim
        .checked_mul(ratio.num as usize)
        .ok_or(VlcError::InvalidArg("plane dimension overflow".into()))?;
    Ok(scaled / (ratio.den as usize))
}

/// Configuration parameters for `hqdn3d`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Hqdn3dParams {
    pub luma_spat: f32,
    pub chroma_spat: f32,
    pub luma_temp: f32,
    pub chroma_temp: f32,
}

impl Default for Hqdn3dParams {
    fn default() -> Self {
        Self {
            luma_spat: DEFAULT_LUMA_SPAT,
            chroma_spat: DEFAULT_CHROMA_SPAT,
            luma_temp: DEFAULT_LUMA_TEMP,
            chroma_temp: DEFAULT_CHROMA_TEMP,
        }
    }
}

impl Hqdn3dParams {
    /// Clamp a strength value to `[STRENGTH_MIN, STRENGTH_MAX]`, mapping non-finite to `0.0`.
    pub fn clamp_strength(val: f32) -> f32 {
        if !val.is_finite() {
            STRENGTH_MIN
        } else {
            val.clamp(STRENGTH_MIN, STRENGTH_MAX)
        }
    }

    /// Return a copy with all four parameters clamped to `[0.0, 254.0]`.
    pub fn clamped(self) -> Self {
        Self {
            luma_spat: Self::clamp_strength(self.luma_spat),
            chroma_spat: Self::clamp_strength(self.chroma_spat),
            luma_temp: Self::clamp_strength(self.luma_temp),
            chroma_temp: Self::clamp_strength(self.chroma_temp),
        }
    }
}

/// Internal MPlayer-derived denoiser working buffers (`struct vf_priv_s`).
#[derive(Debug, Clone)]
pub struct VfPriv {
    pub coefs: Box<[[i32; COEF_LUT_SIZE]; 4]>,
    pub line: Vec<u32>,
    pub frame: [Option<Vec<u16>>; 3],
}

impl VfPriv {
    pub fn new(wmax: usize) -> Self {
        Self {
            coefs: Box::new([[0i32; COEF_LUT_SIZE]; 4]),
            line: vec![0u32; wmax],
            frame: [None, None, None],
        }
    }
}

#[derive(Debug, Copy, Clone)]
struct CoefsState {
    b_recalc_coefs: bool,
    params: Hqdn3dParams,
}

/// High Quality 3D Denoiser video filter (`filter_sys_t` + `filter_t` state).
#[derive(Debug)]
pub struct Hqdn3dFilter {
    chroma: ChromaDescription,
    fmt_out: VideoFormat,
    w: [usize; 3],
    h: [usize; 3],
    cfg: VfPriv,
    coefs_state: Mutex<CoefsState>,
}

impl Hqdn3dFilter {
    /// Open and validate the `hqdn3d` filter (`Open` in `hqdn3d.c`).
    ///
    /// Looks up the chroma description via [`get_chroma_description`].
    pub fn open(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        params: Hqdn3dParams,
    ) -> VlcResult<Self> {
        let chroma = get_chroma_description(fmt_in.chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("Unsupported chroma ({})", fmt_in.chroma))
        })?;
        Self::open_with_chroma(fmt_in, fmt_out, chroma, params)
    }

    /// Open and validate the `hqdn3d` filter using an explicit [`ChromaDescription`].
    pub fn open_with_chroma(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        chroma: ChromaDescription,
        params: Hqdn3dParams,
    ) -> VlcResult<Self> {
        if !fmt_in.is_same_chroma(&fmt_out) {
            return Err(VlcError::Generic(
                "Input and output chromas don't match".into(),
            ));
        }

        if chroma.plane_count != 3 || chroma.pixel_size != 1 {
            return Err(VlcError::Unsupported(format!(
                "Unsupported chroma ({})",
                fmt_in.chroma
            )));
        }

        let mut w = [0usize; 3];
        let mut h = [0usize; 3];
        let mut wmax = 0usize;

        for i in 0..3 {
            w[i] = plane_dim(fmt_in.width, chroma.planes[i].w)?;
            if w[i] > wmax {
                wmax = w[i];
            }
            h[i] = plane_dim(fmt_out.height, chroma.planes[i].h)?;
        }

        Ok(Self {
            chroma,
            fmt_out,
            w,
            h,
            cfg: VfPriv::new(wmax),
            coefs_state: Mutex::new(CoefsState {
                b_recalc_coefs: true,
                params: params.clamped(),
            }),
        })
    }

    /// Plane widths `[Y, U, V]`.
    pub const fn plane_widths(&self) -> [usize; 3] {
        self.w
    }

    /// Plane heights `[Y, U, V]`.
    pub const fn plane_heights(&self) -> [usize; 3] {
        self.h
    }

    /// Read the current parameter snapshot.
    pub fn params(&self) -> VlcResult<Hqdn3dParams> {
        let guard = self
            .coefs_state
            .lock()
            .map_err(|_| VlcError::Generic("coefs mutex poisoned".into()))?;
        Ok(guard.params)
    }

    /// Returns whether coefficient recalculation is currently pending.
    pub fn needs_recalc(&self) -> VlcResult<bool> {
        let guard = self
            .coefs_state
            .lock()
            .map_err(|_| VlcError::Generic("coefs mutex poisoned".into()))?;
        Ok(guard.b_recalc_coefs)
    }

    /// Runtime parameter update callback (`DenoiseCallback` in `hqdn3d.c`).
    ///
    /// Note: upstream `hqdn3d.c` lines 268-271 accidentally swapped `chroma-temp`
    /// and `chroma-spat`; this port maps each variable name to its intended field,
    /// matching `Open` and `Filter`.
    pub fn denoise_callback(
        &self,
        var_name: &str,
        _old_val: &VlcValue,
        new_val: &VlcValue,
    ) -> VlcResult<()> {
        let f_val = match new_val {
            VlcValue::Float(v) => Hqdn3dParams::clamp_strength(*v),
            _ => return Err(VlcError::BadVar),
        };

        let mut guard = self
            .coefs_state
            .lock()
            .map_err(|_| VlcError::Generic("coefs mutex poisoned".into()))?;

        match var_name {
            VAR_LUMA_SPAT => guard.params.luma_spat = f_val,
            VAR_LUMA_TEMP => guard.params.luma_temp = f_val,
            VAR_CHROMA_SPAT => guard.params.chroma_spat = f_val,
            VAR_CHROMA_TEMP => guard.params.chroma_temp = f_val,
            _ => return Err(VlcError::NoVar),
        }
        guard.b_recalc_coefs = true;
        Ok(())
    }

    /// Filter a single video picture (`Filter` in `hqdn3d.c`).
    pub fn filter(&mut self, src: &Picture) -> VlcResult<Picture> {
        if src.planes.len() < 3 {
            return Err(VlcError::InvalidArg(
                "source picture must contain 3 planes".into(),
            ));
        }

        let (recalc, params) = {
            let mut guard = self
                .coefs_state
                .lock()
                .map_err(|_| VlcError::Generic("coefs mutex poisoned".into()))?;
            let r = guard.b_recalc_coefs;
            guard.b_recalc_coefs = false;
            (r, guard.params)
        };

        if recalc {
            precalc_coefs(&mut self.cfg.coefs[0], params.luma_spat as f64);
            precalc_coefs(&mut self.cfg.coefs[1], params.luma_temp as f64);
            precalc_coefs(&mut self.cfg.coefs[2], params.chroma_spat as f64);
            precalc_coefs(&mut self.cfg.coefs[3], params.chroma_temp as f64);
        }

        let mut dst = Picture::new_from_chroma(self.fmt_out, &self.chroma)?;

        let [ref c0, ref c1, ref c2, ref c3] = *self.cfg.coefs;
        let [ref mut f0, ref mut f1, ref mut f2] = self.cfg.frame;
        let line = &mut self.cfg.line;

        let dst_pitch0 = dst.planes[0].pitch;
        de_noise(
            &src.planes[0].pixels,
            &mut dst.planes[0].pixels,
            line,
            f0,
            self.w[0],
            self.h[0],
            src.planes[0].pitch,
            dst_pitch0,
            c0,
            c0,
            c1,
        )?;

        let dst_pitch1 = dst.planes[1].pitch;
        de_noise(
            &src.planes[1].pixels,
            &mut dst.planes[1].pixels,
            line,
            f1,
            self.w[1],
            self.h[1],
            src.planes[1].pitch,
            dst_pitch1,
            c2,
            c2,
            c3,
        )?;

        let dst_pitch2 = dst.planes[2].pitch;
        de_noise(
            &src.planes[2].pixels,
            &mut dst.planes[2].pixels,
            line,
            f2,
            self.w[2],
            self.h[2],
            src.planes[2].pitch,
            dst_pitch2,
            c2,
            c2,
            c3,
        )?;

        if self.w[0] > 0 && self.h[0] > 0 && self.cfg.frame[0].is_none()
            || self.w[1] > 0 && self.h[1] > 0 && self.cfg.frame[1].is_none()
            || self.w[2] > 0 && self.h[2] > 0 && self.cfg.frame[2].is_none()
        {
            return Err(VlcError::NoMem);
        }

        dst.copy_info_from(src);
        Ok(dst)
    }

    /// Release temporal frame history and line buffers (`Close` in `hqdn3d.c`).
    pub fn close(mut self) {
        self.cfg.frame = [None, None, None];
        self.cfg.line.clear();
    }
}

/// Precompute a 1D low-pass filter coefficient table (`PrecalcCoefs` in `hqdn3d.h`).
pub fn precalc_coefs(ct: &mut [i32; COEF_LUT_SIZE], dist25: f64) {
    let d25 = if dist25.is_finite() {
        dist25.clamp(STRENGTH_MIN as f64, STRENGTH_MAX as f64)
    } else {
        0.0
    };

    let denom = (1.0 - d25 / 255.0 - 0.00001).ln();
    let gamma = (0.25_f64).ln() / denom;

    for i in (-255_i32 * 16)..=(255_i32 * 16) {
        let simil: f64 = 1.0_f64 - (i.abs() as f64) / (16.0_f64 * 255.0_f64);
        let c = simil.powf(gamma) * 65536.0_f64 * (i as f64) / 16.0_f64;
        let idx = (COEF_CENTER as isize + i as isize) as usize;
        ct[idx] = if c < 0.0 {
            (c - 0.5) as i32
        } else {
            (c + 0.5) as i32
        };
    }

    ct[0] = i32::from(d25 != 0.0);
}

/// Fixed-point weighted low-pass step (`LowPassMul` in `hqdn3d.h`).
#[inline]
pub fn low_pass_mul(prev_mul: u32, curr_mul: u32, coef: &[i32; COEF_LUT_SIZE]) -> u32 {
    let d_mul = (prev_mul as i32).wrapping_sub(curr_mul as i32);
    let d = ((d_mul.wrapping_add(0x1000_7FF)) >> 12).clamp(0, (COEF_LUT_SIZE - 1) as i32) as usize;
    curr_mul.wrapping_add(coef[d] as u32)
}

fn validate_plane_slices(
    src: &[u8],
    dst: &[u8],
    w: usize,
    h: usize,
    s_stride: usize,
    d_stride: usize,
) -> VlcResult<()> {
    if s_stride < w || d_stride < w {
        return Err(VlcError::InvalidArg(
            "plane stride smaller than plane width".into(),
        ));
    }
    let min_src = (h - 1)
        .checked_mul(s_stride)
        .and_then(|v| v.checked_add(w))
        .ok_or(VlcError::InvalidArg("source stride overflow".into()))?;
    let min_dst = (h - 1)
        .checked_mul(d_stride)
        .and_then(|v| v.checked_add(w))
        .ok_or(VlcError::InvalidArg("destination stride overflow".into()))?;
    if src.len() < min_src || dst.len() < min_dst {
        return Err(VlcError::InvalidArg(
            "plane buffer smaller than required dimensions".into(),
        ));
    }
    Ok(())
}

/// Temporal-only 1D denoising pass (`deNoiseTemporal` in `hqdn3d.h`).
pub fn de_noise_temporal(
    src: &[u8],
    dst: &mut [u8],
    frame_ant: &mut [u16],
    w: usize,
    h: usize,
    s_stride: usize,
    d_stride: usize,
    temporal: &[i32; COEF_LUT_SIZE],
) -> VlcResult<()> {
    if w == 0 || h == 0 {
        return Ok(());
    }
    validate_plane_slices(src, dst, w, h, s_stride, d_stride)?;
    let frame_len = w
        .checked_mul(h)
        .ok_or(VlcError::InvalidArg("frame buffer size overflow".into()))?;
    if frame_ant.len() < frame_len {
        return Err(VlcError::InvalidArg(
            "temporal history buffer smaller than plane".into(),
        ));
    }

    for y in 0..h {
        let s_off = y * s_stride;
        let d_off = y * d_stride;
        let f_off = y * w;
        for x in 0..w {
            let pixel_dst = low_pass_mul(
                (frame_ant[f_off + x] as u32) << 8,
                (src[s_off + x] as u32) << 16,
                temporal,
            );
            frame_ant[f_off + x] = (pixel_dst.wrapping_add(0x1000_007F) >> 8) as u16;
            dst[d_off + x] = (pixel_dst.wrapping_add(0x1000_7FFF) >> 16) as u8;
        }
    }
    Ok(())
}

/// Spatial-only 2D denoising pass (`deNoiseSpacial` in `hqdn3d.h`).
#[allow(clippy::too_many_arguments)]
pub fn de_noise_spacial(
    src: &[u8],
    dst: &mut [u8],
    line_ant: &mut [u32],
    w: usize,
    h: usize,
    s_stride: usize,
    d_stride: usize,
    horizontal: &[i32; COEF_LUT_SIZE],
    vertical: &[i32; COEF_LUT_SIZE],
) -> VlcResult<()> {
    if w == 0 || h == 0 {
        return Ok(());
    }
    validate_plane_slices(src, dst, w, h, s_stride, d_stride)?;
    if line_ant.len() < w {
        return Err(VlcError::InvalidArg(
            "line buffer smaller than plane width".into(),
        ));
    }

    // First pixel has neither left nor top neighbor.
    let mut pixel_ant = (src[0] as u32) << 16;
    line_ant[0] = pixel_ant;
    dst[0] = (pixel_ant.wrapping_add(0x1000_7FFF) >> 16) as u8;

    // First line has no top neighbor; matches upstream hqdn3d.h behavior.
    for x in 1..w {
        let pixel_dst = low_pass_mul(pixel_ant, (src[x] as u32) << 16, horizontal);
        line_ant[x] = pixel_dst;
        dst[x] = (pixel_dst.wrapping_add(0x1000_7FFF) >> 16) as u8;
    }

    for y in 1..h {
        let s_off = y * s_stride;
        let d_off = y * d_stride;

        // First pixel on each line has no left neighbor.
        pixel_ant = (src[s_off] as u32) << 16;
        let first_dst = low_pass_mul(line_ant[0], pixel_ant, vertical);
        line_ant[0] = first_dst;
        dst[d_off] = (first_dst.wrapping_add(0x1000_7FFF) >> 16) as u8;

        for x in 1..w {
            pixel_ant = low_pass_mul(pixel_ant, (src[s_off + x] as u32) << 16, horizontal);
            let pixel_dst = low_pass_mul(line_ant[x], pixel_ant, vertical);
            line_ant[x] = pixel_dst;
            dst[d_off + x] = (pixel_dst.wrapping_add(0x1000_7FFF) >> 16) as u8;
        }
    }

    Ok(())
}

/// Full 3D spatial + temporal denoising pass (`deNoise` in `hqdn3d.h`).
#[allow(clippy::too_many_arguments)]
pub fn de_noise(
    src: &[u8],
    dst: &mut [u8],
    line_ant: &mut [u32],
    frame_ant_opt: &mut Option<Vec<u16>>,
    w: usize,
    h: usize,
    s_stride: usize,
    d_stride: usize,
    horizontal: &[i32; COEF_LUT_SIZE],
    vertical: &[i32; COEF_LUT_SIZE],
    temporal: &[i32; COEF_LUT_SIZE],
) -> VlcResult<()> {
    if w == 0 || h == 0 {
        return Ok(());
    }
    validate_plane_slices(src, dst, w, h, s_stride, d_stride)?;
    if line_ant.len() < w {
        return Err(VlcError::InvalidArg(
            "line buffer smaller than plane width".into(),
        ));
    }

    let frame_len = w
        .checked_mul(h)
        .ok_or(VlcError::InvalidArg("frame buffer size overflow".into()))?;

    let frame_ant = match frame_ant_opt {
        Some(existing) if existing.len() >= frame_len => existing,
        slot => {
            let mut buf = vec![0u16; frame_len];
            for y in 0..h {
                let s_off = y * s_stride;
                let f_off = y * w;
                for x in 0..w {
                    buf[f_off + x] = (src[s_off + x] as u16) << 8;
                }
            }
            slot.insert(buf)
        }
    };

    if horizontal[0] == 0 && vertical[0] == 0 {
        return de_noise_temporal(src, dst, frame_ant, w, h, s_stride, d_stride, temporal);
    }
    if temporal[0] == 0 {
        return de_noise_spacial(
            src,
            dst,
            line_ant,
            w,
            h,
            s_stride,
            d_stride,
            horizontal,
            vertical,
        );
    }

    // First pixel: no left or top neighbor, only previous frame.
    let mut pixel_ant = (src[0] as u32) << 16;
    line_ant[0] = pixel_ant;
    let first_dst = low_pass_mul((frame_ant[0] as u32) << 8, pixel_ant, temporal);
    frame_ant[0] = (first_dst.wrapping_add(0x1000_007F) >> 8) as u16;
    dst[0] = (first_dst.wrapping_add(0x1000_7FFF) >> 16) as u8;

    // First line: no top neighbor, only left and previous frame.
    for x in 1..w {
        pixel_ant = low_pass_mul(pixel_ant, (src[x] as u32) << 16, horizontal);
        line_ant[x] = pixel_ant;
        let pixel_dst = low_pass_mul((frame_ant[x] as u32) << 8, pixel_ant, temporal);
        frame_ant[x] = (pixel_dst.wrapping_add(0x1000_007F) >> 8) as u16;
        dst[x] = (pixel_dst.wrapping_add(0x1000_7FFF) >> 16) as u8;
    }

    for y in 1..h {
        let s_off = y * s_stride;
        let d_off = y * d_stride;
        let line_prev = &mut frame_ant[y * w..(y + 1) * w];

        // First pixel on line has no left neighbor.
        pixel_ant = (src[s_off] as u32) << 16;
        line_ant[0] = low_pass_mul(line_ant[0], pixel_ant, vertical);
        let row0_dst = low_pass_mul((line_prev[0] as u32) << 8, line_ant[0], temporal);
        line_prev[0] = (row0_dst.wrapping_add(0x1000_007F) >> 8) as u16;
        dst[d_off] = (row0_dst.wrapping_add(0x1000_7FFF) >> 16) as u8;

        for x in 1..w {
            pixel_ant = low_pass_mul(pixel_ant, (src[s_off + x] as u32) << 16, horizontal);
            line_ant[x] = low_pass_mul(line_ant[x], pixel_ant, vertical);
            let pixel_dst = low_pass_mul((line_prev[x] as u32) << 8, line_ant[x], temporal);
            line_prev[x] = (pixel_dst.wrapping_add(0x1000_007F) >> 8) as u16;
            dst[d_off + x] = (pixel_dst.wrapping_add(0x1000_7FFF) >> 16) as u8;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_open_chroma_validation_and_plane_dims() {
        let i420 = VlcFourcc::from_bytes(*b"I420");
        let i422 = VlcFourcc::from_bytes(*b"I422");
        let nv12 = VlcFourcc::from_bytes(*b"NV12");
        let rgba = VlcFourcc::from_bytes(*b"RGBA");

        let err_mismatch = Hqdn3dFilter::open(
            VideoFormat::new(i420, 16, 16),
            VideoFormat::new(i422, 16, 16),
            Hqdn3dParams::default(),
        );
        assert!(matches!(err_mismatch, Err(VlcError::Generic(_))));

        let err_nv12 = Hqdn3dFilter::open(
            VideoFormat::new(nv12, 16, 16),
            VideoFormat::new(nv12, 16, 16),
            Hqdn3dParams::default(),
        );
        assert!(matches!(err_nv12, Err(VlcError::Unsupported(_))));

        let err_rgba = Hqdn3dFilter::open(
            VideoFormat::new(rgba, 16, 16),
            VideoFormat::new(rgba, 16, 16),
            Hqdn3dParams::default(),
        );
        assert!(matches!(err_rgba, Err(VlcError::Unsupported(_))));

        let filter = Hqdn3dFilter::open(
            VideoFormat::new(i420, 16, 12),
            VideoFormat::new(i420, 16, 12),
            Hqdn3dParams::default(),
        )
        .expect("I420 should open");
        assert_eq!(filter.plane_widths(), [16, 8, 8]);
        assert_eq!(filter.plane_heights(), [12, 6, 6]);
        assert!(filter.needs_recalc().unwrap());
    }

    #[test]
    fn test_precalc_coefs_properties() {
        let mut coefs = Box::new([0i32; COEF_LUT_SIZE]);

        precalc_coefs(&mut coefs, 0.0);
        assert_eq!(coefs[0], 0);
        assert_eq!(coefs[COEF_CENTER], 0);

        precalc_coefs(&mut coefs, 12.0);
        assert_eq!(coefs[0], 1);
        assert_eq!(coefs[COEF_CENTER], 0);
        for offset in 1..=200 {
            assert_eq!(
                coefs[COEF_CENTER - offset],
                -coefs[COEF_CENTER + offset],
                "LUT must be odd-symmetric around COEF_CENTER at offset {offset}"
            );
        }
    }

    #[test]
    fn test_filter_attenuates_spatial_and_temporal_noise() {
        let i420 = VlcFourcc::from_bytes(*b"I420");
        let fmt = VideoFormat::new(i420, 8, 8);
        let chroma = get_chroma_description(i420).unwrap();
        let params = Hqdn3dParams {
            luma_spat: 20.0,
            chroma_spat: 15.0,
            luma_temp: 30.0,
            chroma_temp: 20.0,
        };
        let mut filter = Hqdn3dFilter::open(fmt, fmt, params).unwrap();

        let mut frame1 = Picture::new_from_chroma(fmt, &chroma).unwrap();
        frame1.pts = vlc_tick_from_ms(33);
        frame1.meta.set("source", "cam0");
        frame1.planes[0].pixels.fill(100);
        frame1.planes[1].pixels.fill(128);
        frame1.planes[2].pixels.fill(128);
        // Inject an isolated spatial impulse in Y plane at (4, 4).
        frame1.planes[0].pixels[4 * 8 + 4] = 125;

        let out1 = filter.filter(&frame1).unwrap();
        assert_eq!(out1.pts, frame1.pts);
        assert_eq!(out1.meta.get("source"), Some("cam0"));
        assert!(!filter.needs_recalc().unwrap());
        // Constant chroma planes remain 128.
        assert!(out1.planes[1].pixels.iter().all(|&p| p == 128));
        assert!(out1.planes[2].pixels.iter().all(|&p| p == 128));
        // Spatial impulse should be damped toward 100.
        let impulse1 = out1.planes[0].pixels[4 * 8 + 4];
        assert!(impulse1 > 100 && impulse1 < 125, "impulse1={impulse1}");

        // Second frame returns (4, 4) to 100, while another pixel jumps temporally.
        let mut frame2 = Picture::new_from_chroma(fmt, &chroma).unwrap();
        frame2.pts = vlc_tick_from_ms(66);
        frame2.planes[0].pixels.fill(100);
        frame2.planes[1].pixels.fill(128);
        frame2.planes[2].pixels.fill(128);
        frame2.planes[0].pixels[2 * 8 + 2] = 125;

        let out2 = filter.filter(&frame2).unwrap();
        let temp_damped = out2.planes[0].pixels[2 * 8 + 2];
        assert!(temp_damped > 100 && temp_damped < 125, "temp_damped={temp_damped}");

        filter.close();
    }

    #[test]
    fn test_denoise_callback_updates_and_validates() {
        let i420 = VlcFourcc::from_bytes(*b"I420");
        let fmt = VideoFormat::new(i420, 4, 4);
        let filter = Hqdn3dFilter::open(fmt, fmt, Hqdn3dParams::default()).unwrap();

        filter
            .denoise_callback(VAR_CHROMA_SPAT, &VlcValue::Float(3.0), &VlcValue::Float(18.5))
            .unwrap();
        filter
            .denoise_callback(VAR_CHROMA_TEMP, &VlcValue::Float(4.5), &VlcValue::Float(300.0))
            .unwrap();

        let p = filter.params().unwrap();
        assert_eq!(p.chroma_spat, 18.5);
        assert_eq!(p.chroma_temp, 254.0);
        assert!(filter.needs_recalc().unwrap());

        assert_eq!(
            filter.denoise_callback(VAR_LUMA_SPAT, &VlcValue::Void, &VlcValue::Int(5)),
            Err(VlcError::BadVar)
        );
        assert_eq!(
            filter.denoise_callback("hqdn3d-unknown", &VlcValue::Void, &VlcValue::Float(1.0)),
            Err(VlcError::NoVar)
        );
    }
}
