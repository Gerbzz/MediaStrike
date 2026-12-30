//! Pure-Rust port of `videolan/vlc` `modules/visualization/visual/effects.c`.
//!
//! Copyright (C) 2002-2009 VLC authors and VideoLAN
//! Upstream authors: Clément Stenac <zorglub@via.ecp.fr>,
//!                   Adrien Maglo <magsoft@videolan.org>
//! FFT/Window routines derived from `fft.c` / `window.c` in the same module.
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (with FFT components under GPL-2.0-or-later, matching upstream VLC).

use std::collections::HashMap;
use std::f64::consts::PI;

use crate::prelude::*;

/// Peak fall speed in pixels per frame (`PEAK_SPEED`).
pub const PEAK_SPEED: i32 = 1;
/// Bar fall speed in pixels per frame (`BAR_DECREASE_SPEED`).
pub const BAR_DECREASE_SPEED: i32 = 5;

/// Minimum gradient angle in radians for the VU meter scale (`GRAD_ANGLE_MIN`).
pub const GRAD_ANGLE_MIN: f64 = 0.2;
/// Maximum gradient angle in radians for the VU meter scale (`GRAD_ANGLE_MAX`).
pub const GRAD_ANGLE_MAX: f64 = 0.5;
/// Gradient angle step in radians (`GRAD_INCR`).
pub const GRAD_INCR: f64 = 0.01;

/// Logarithmic offset for spectrum display (`LOG_OFFSET`).
pub const LOG_OFFSET: f64 = 0.1;

/// Log2 of the FFT buffer length (`FFT_BUFFER_SIZE_LOG`).
pub const FFT_BUFFER_SIZE_LOG: usize = 9;
/// FFT buffer length in samples (`FFT_BUFFER_SIZE = 512`).
pub const FFT_BUFFER_SIZE: usize = 1 << FFT_BUFFER_SIZE_LOG;

/// Maximum unscaled FFT amplitude (`FFT_MAX_VALUE_OUTPUT`).
pub const FFT_MAX_VALUE_OUTPUT: u64 = (FFT_BUFFER_SIZE as u64 / 2) * (i16::MAX as u64);
/// Power-spectrum normalization divisor (`FFT_SCALING_VALUE`).
pub const FFT_SCALING_VALUE: f64 = (FFT_MAX_VALUE_OUTPUT * FFT_MAX_VALUE_OUTPUT * 2) as f64;

/// Horizontal frequency-bin boundaries for the 20-band equalizer (`xscale1`).
pub const XSCALE_20: [usize; 21] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 11, 15, 20, 27, 36, 47, 62, 82, 107, 141, 184, 255,
];

/// Horizontal frequency-bin boundaries for the 80-band equalizer (`xscale2`).
pub const XSCALE_80: [usize; 81] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
    26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49,
    50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 61, 63, 67, 72, 77, 82, 87, 93, 99, 105, 110, 115, 121,
    130, 141, 152, 163, 174, 185, 200, 255,
];

/// Spectrometer logarithmic scale factor (`y_scale`).
const SPECTROMETER_Y_SCALE: f64 = 3.606_737_602_22;

/// Flat-top window coefficients from `window.c`.
const FT_A0: f32 = 1.000;
const FT_A1: f32 = 1.930;
const FT_A2: f32 = 1.290;
const FT_A3: f32 = 0.388;
const FT_A4: f32 = 0.028;

/// Blackman-Harris window coefficients from `window.c`.
const BH_A0: f32 = 0.35875;
const BH_A1: f32 = 0.48829;
const BH_A2: f32 = 0.14128;
const BH_A3: f32 = 0.01168;

/// FFT window type (`enum _enum_window_type` / `window_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowType {
    #[default]
    None,
    Hann,
    Flattop,
    BlackmanHarris,
    Kaiser,
}

impl WindowType {
    /// Parses a VLC preset string (`"none"`, `"hann"`, `"flattop"`, `"blackmanharris"`, `"kaiser"`).
    pub fn from_preset(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "none" => Some(Self::None),
            "hann" => Some(Self::Hann),
            "flattop" => Some(Self::Flattop),
            "blackmanharris" => Some(Self::BlackmanHarris),
            "kaiser" => Some(Self::Kaiser),
            _ => None,
        }
    }
}

/// Parameters controlling the FFT window function (`window_param`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct WindowParam {
    pub wind_type: WindowType,
    pub f_kaiser_alpha: f32,
}

impl Default for WindowParam {
    fn default() -> Self {
        Self {
            wind_type: WindowType::None,
            f_kaiser_alpha: 3.0,
        }
    }
}

/// Precomputed FFT window lookup table (`window_context`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WindowContext {
    pub window_table: Vec<f32>,
}

impl WindowContext {
    /// Initializes window coefficients for `buffer_size` samples (`window_init`).
    pub fn init(buffer_size: usize, param: &WindowParam) -> VlcResult<Self> {
        if param.wind_type == WindowType::None || buffer_size == 0 {
            return Ok(Self {
                window_table: Vec::new(),
            });
        }
        if buffer_size == 1 {
            return Ok(Self {
                window_table: vec![1.0],
            });
        }

        let mut table = Vec::with_capacity(buffer_size);
        let denom = (buffer_size - 1) as f32;
        let two_pi = 2.0 * std::f32::consts::PI;

        match param.wind_type {
            WindowType::None => unreachable!(),
            WindowType::Hann => {
                for i in 0..buffer_size {
                    let f_val = i as f32 / denom;
                    table.push(0.5 - 0.5 * (two_pi * f_val).cos());
                }
            }
            WindowType::Flattop => {
                for i in 0..buffer_size {
                    let f_val = i as f32 / denom;
                    table.push(
                        FT_A0
                            - FT_A1 * (two_pi * f_val).cos()
                            + FT_A2 * (4.0 * std::f32::consts::PI * f_val).cos()
                            - FT_A3 * (6.0 * std::f32::consts::PI * f_val).cos()
                            + FT_A4 * (8.0 * std::f32::consts::PI * f_val).cos(),
                    );
                }
            }
            WindowType::BlackmanHarris => {
                for i in 0..buffer_size {
                    let f_val = i as f32 / denom;
                    table.push(
                        BH_A0
                            - BH_A1 * (two_pi * f_val).cos()
                            + BH_A2 * (4.0 * std::f32::consts::PI * f_val).cos()
                            - BH_A3 * (6.0 * std::f32::consts::PI * f_val).cos(),
                    );
                }
            }
            WindowType::Kaiser => {
                let f_pialph = std::f32::consts::PI * param.f_kaiser_alpha;
                let f_bessi0_pialph = bessi0(f_pialph);
                if f_bessi0_pialph == 0.0 || !f_bessi0_pialph.is_finite() {
                    return Err(VlcError::InvalidArg("invalid kaiser alpha".into()));
                }
                for i in 0..buffer_size {
                    let f_val = i as f32 / denom;
                    let term = 2.0 * f_val - 1.0;
                    let sqd = term * term;
                    let sqr = (1.0 - sqd).max(0.0).sqrt();
                    table.push(bessi0(f_pialph * sqr) / f_bessi0_pialph);
                }
            }
        }

        Ok(Self {
            window_table: table,
        })
    }

    /// Applies the window lookup table in-place (`window_scale_in_place`).
    pub fn scale_in_place(&self, buffer: &mut [i16]) {
        for (sample, &w) in buffer.iter_mut().zip(self.window_table.iter()) {
            *sample = ((*sample as f32) * w) as i16;
        }
    }

    /// Clears internal window storage (`window_close`).
    pub fn close(&mut self) {
        self.window_table.clear();
    }
}

/// Modified Bessel function I0(x) matching `window.c`.
fn bessi0(x: f32) -> f32 {
    let ax = x.abs();
    if ax < 3.75 {
        let mut y = (x as f64) / 3.75;
        y *= y;
        (1.0 + y
            * (3.515_622_9
                + y * (3.089_942_4
                    + y * (1.206_749_2
                        + y * (0.265_973_2 + y * (0.360_768e-1 + y * 0.458_13e-2)))))) as f32
    } else {
        let ax64 = ax as f64;
        let y = 3.75 / ax64;
        ((ax64.exp() / ax64.sqrt())
            * (0.398_942_28
                + y * (0.132_859_2e-1
                    + y * (0.225_319e-2
                        + y * (-0.157_565e-2
                            + y * (0.916_281e-2
                                + y * (-0.205_770_6e-1
                                    + y * (0.263_553_7e-1
                                        + y * (-0.164_763_3e-1 + y * 0.392_377e-2)))))))))
            as f32
    }
}

/// Iterative radix-2 FFT state (`fft_state` / `_struct_fft_state`).
#[derive(Debug, Clone)]
pub struct FftState {
    real: [f32; FFT_BUFFER_SIZE],
    imag: [f32; FFT_BUFFER_SIZE],
    bit_reverse: [usize; FFT_BUFFER_SIZE],
    sintable: [f32; FFT_BUFFER_SIZE / 2],
    costable: [f32; FFT_BUFFER_SIZE / 2],
}

impl FftState {
    /// Initializes bit-reversal and twiddle tables (`visual_fft_init`).
    pub fn new() -> Self {
        let mut bit_reverse = [0usize; FFT_BUFFER_SIZE];
        for (i, slot) in bit_reverse.iter_mut().enumerate() {
            *slot = reverse_bits(i);
        }

        let mut costable = [0.0f32; FFT_BUFFER_SIZE / 2];
        let mut sintable = [0.0f32; FFT_BUFFER_SIZE / 2];
        for i in 0..(FFT_BUFFER_SIZE / 2) {
            let angle = (2.0 * PI * (i as f64) / (FFT_BUFFER_SIZE as f64)) as f32;
            costable[i] = angle.cos();
            sintable[i] = angle.sin();
        }

        Self {
            real: [0.0; FFT_BUFFER_SIZE],
            imag: [0.0; FFT_BUFFER_SIZE],
            bit_reverse,
            sintable,
            costable,
        }
    }

    /// Computes power spectrum intensities into `output` (`fft_perform`).
    pub fn perform(&mut self, input: &[i16; FFT_BUFFER_SIZE], output: &mut [f32; FFT_BUFFER_SIZE]) {
        for i in 0..FFT_BUFFER_SIZE {
            self.real[i] = input[self.bit_reverse[i]] as f32;
            self.imag[i] = 0.0;
        }

        let mut exchanges: usize = 1;
        let mut factfact: usize = FFT_BUFFER_SIZE / 2;

        for _ in 0..FFT_BUFFER_SIZE_LOG {
            for j in 0..exchanges {
                let fact_real = self.costable[j * factfact];
                let fact_imag = self.sintable[j * factfact];

                let mut k = j;
                while k < FFT_BUFFER_SIZE {
                    let k1 = k + exchanges;
                    let tmp_real = fact_real * self.real[k1] - fact_imag * self.imag[k1];
                    let tmp_imag = fact_real * self.imag[k1] + fact_imag * self.real[k1];
                    self.real[k1] = self.real[k] - tmp_real;
                    self.imag[k1] = self.imag[k] - tmp_imag;
                    self.real[k] += tmp_real;
                    self.imag[k] += tmp_imag;
                    k += exchanges << 1;
                }
            }
            exchanges <<= 1;
            factfact >>= 1;
        }

        let half = FFT_BUFFER_SIZE / 2;
        for i in 0..=half {
            output[i] = self.real[i] * self.real[i] + self.imag[i] * self.imag[i];
        }
        output[0] /= 4.0;
        output[half] /= 4.0;
    }
}

impl Default for FftState {
    fn default() -> Self {
        Self::new()
    }
}

fn reverse_bits(mut initial: usize) -> usize {
    let mut reversed = 0usize;
    for _ in 0..FFT_BUFFER_SIZE_LOG {
        reversed <<= 1;
        reversed += initial & 1;
        initial >>= 1;
    }
    reversed
}

/// Converts a normalized `f32` audio sample to `i16` using VLC's `float32tos16` bit trick.
#[inline]
pub fn float32_to_s16(sample: f32) -> i16 {
    let biased = sample + 384.0_f32;
    let bits = biased.to_bits() as i32;
    if bits > 0x43c0_7fff {
        i16::MAX
    } else if bits < 0x43bf_8000 {
        i16::MIN
    } else {
        (bits - 0x43c0_0000) as i16
    }
}

/// Converts RGB components to YUV luma (`Y(R,G,B)`).
#[inline]
pub fn rgb_to_y(r: f64, g: f64, b: f64) -> u8 {
    (r * 0.299 + g * 0.587 + b * 0.114).clamp(0.0, 255.0) as u8
}

/// Converts RGB components to YUV Cb (`U(R,G,B)`).
#[inline]
pub fn rgb_to_u(r: f64, g: f64, b: f64) -> u8 {
    (r * -0.169 + g * -0.332 + b * 0.500 + 128.0).clamp(0.0, 255.0) as u8
}

/// Converts RGB components to YUV Cr (`V(R,G,B)`).
#[inline]
pub fn rgb_to_v(r: f64, g: f64, b: f64) -> u8 {
    (r * 0.500 + g * -0.419 + b * -0.0813 + 128.0).clamp(0.0, 255.0) as u8
}

/// A single image plane (`plane_t` inside `picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
}

impl PicturePlane {
    /// Creates a zeroed plane with `lines` rows and `pitch` bytes per row.
    pub fn new(pitch: usize, lines: usize) -> Self {
        Self {
            pixels: vec![0; pitch.saturating_mul(lines)],
            pitch,
            lines,
        }
    }

    /// Writes a pixel at `(x, y)` if coordinates fall within `[0, pitch) x [0, lines)`.
    #[inline]
    pub fn set_pixel(&mut self, x: isize, y: isize, val: u8) {
        if x < 0 || y < 0 {
            return;
        }
        let ux = x as usize;
        let uy = y as usize;
        if uy < self.lines && ux < self.pitch {
            if let Some(slot) = self.pixels.get_mut(uy * self.pitch + ux) {
                *slot = val;
            }
        }
    }

    /// Reads a pixel at `(x, y)` if in bounds.
    #[inline]
    pub fn get_pixel(&self, x: usize, y: usize) -> Option<u8> {
        if y < self.lines && x < self.pitch {
            self.pixels.get(y * self.pitch + x).copied()
        } else {
            None
        }
    }
}

/// Planar YUV420 (`I420`) picture buffer (`picture_t`) used by visualization effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualPicture {
    pub planes: [PicturePlane; 3],
}

impl VisualPicture {
    /// Allocates an `I420` picture of `width x height` cleared to black (`Y=0, U=128, V=128`).
    pub fn new_i420(width: usize, height: usize) -> Self {
        let chroma_w = width.div_ceil(2);
        let chroma_h = height.div_ceil(2);
        let y_plane = PicturePlane::new(width, height);
        let mut u_plane = PicturePlane::new(chroma_w, chroma_h);
        let mut v_plane = PicturePlane::new(chroma_w, chroma_h);
        u_plane.pixels.fill(0x80);
        v_plane.pixels.fill(0x80);
        Self {
            planes: [y_plane, u_plane, v_plane],
        }
    }

    /// Writes a byte into `planes[plane_idx]` at linear byte offset `offset` if in bounds.
    #[inline]
    fn write_linear(&mut self, plane_idx: usize, offset: isize, val: u8) {
        if offset < 0 {
            return;
        }
        if let Some(slot) = self.planes[plane_idx].pixels.get_mut(offset as usize) {
            *slot = val;
        }
    }
}

/// Interleaved `f32` audio sample block (`block_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct AudioBlock {
    pub samples: Vec<f32>,
    pub nb_samples: usize,
}

impl AudioBlock {
    /// Creates an audio block from interleaved `f32` samples and sample-frame count.
    pub fn new(samples: Vec<f32>, nb_samples: usize) -> Self {
        Self {
            samples,
            nb_samples,
        }
    }

    /// Decodes little-endian `f32` samples from a `VlcFrame`.
    pub fn from_vlc_frame(frame: &VlcFrame) -> Self {
        let mut samples = Vec::with_capacity(frame.data.len() / 4);
        for chunk in frame.data.chunks_exact(4) {
            samples.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }
        let nb_samples = if frame.nb_samples > 0 {
            frame.nb_samples as usize
        } else {
            samples.len()
        };
        Self {
            samples,
            nb_samples,
        }
    }
}

/// Configuration options inherited from VLC object variables (`var_Inherit*`).
#[derive(Debug, Clone, PartialEq)]
pub struct VisualConfig {
    pub visual_80_bands: bool,
    pub visual_peaks: bool,
    pub spect_show_original: bool,
    pub spect_80_bands: bool,
    pub spect_separ: i32,
    pub spect_amp: i32,
    pub spect_show_peaks: bool,
    pub spect_show_base: bool,
    pub spect_show_bands: bool,
    pub spect_radius: i32,
    pub spect_sections: i32,
    pub spect_peak_width: i32,
    pub spect_peak_height: i32,
    pub spect_color: i32,
    pub window_param: WindowParam,
}

impl Default for VisualConfig {
    fn default() -> Self {
        Self {
            visual_80_bands: true,
            visual_peaks: true,
            spect_show_original: false,
            spect_80_bands: true,
            spect_separ: 1,
            spect_amp: 8,
            spect_show_peaks: true,
            spect_show_base: true,
            spect_show_bands: true,
            spect_radius: 64,
            spect_sections: 3,
            spect_peak_width: 1,
            spect_peak_height: 1,
            spect_color: 80,
            window_param: WindowParam::default(),
        }
    }
}

impl VisualConfig {
    /// Builds a `VisualConfig` from a VLC variable map (`HashMap<String, VlcValue>`).
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();
        let get_int = |k: &str, default: i32| -> i32 {
            match vars.get(k) {
                Some(VlcValue::Int(v)) => *v as i32,
                Some(VlcValue::Bool(b)) => i32::from(*b),
                _ => default,
            }
        };
        let get_bool = |k: &str, default: bool| -> bool {
            match vars.get(k) {
                Some(VlcValue::Bool(b)) => *b,
                Some(VlcValue::Int(v)) => *v != 0,
                _ => default,
            }
        };

        cfg.visual_80_bands = get_bool("visual-80-bands", cfg.visual_80_bands);
        cfg.visual_peaks = get_bool("visual-peaks", cfg.visual_peaks);
        cfg.spect_show_original = get_bool("spect-show-original", cfg.spect_show_original);
        cfg.spect_80_bands = get_bool("spect-80-bands", cfg.spect_80_bands);
        cfg.spect_separ = get_int("spect-separ", cfg.spect_separ);
        cfg.spect_amp = get_int("spect-amp", cfg.spect_amp);
        cfg.spect_show_peaks = get_bool("spect-show-peaks", cfg.spect_show_peaks);
        cfg.spect_show_base = get_bool("spect-show-base", cfg.spect_show_base);
        cfg.spect_show_bands = get_bool("spect-show-bands", cfg.spect_show_bands);
        cfg.spect_radius = get_int("spect-radius", cfg.spect_radius);
        cfg.spect_sections = get_int("spect-sections", cfg.spect_sections);
        cfg.spect_peak_width = get_int("spect-peak-width", cfg.spect_peak_width);
        cfg.spect_peak_height = get_int("spect-peak-height", cfg.spect_peak_height);
        cfg.spect_color = get_int("spect-color", cfg.spect_color);

        if let Some(VlcValue::Float(alpha)) = vars.get("effect-kaiser-param") {
            cfg.window_param.f_kaiser_alpha = *alpha;
        }
        if let Some(VlcValue::String(preset)) = vars.get("effect-fft-window") {
            if let Some(wt) = WindowType::from_preset(preset) {
                cfg.window_param.wind_type = wt;
            }
        }
        cfg
    }
}

/// Persistent state for the `spectrum` effect (`spectrum_data`).
#[derive(Debug, Clone)]
pub struct SpectrumData {
    pub peaks: [i32; 80],
    pub prev_heights: [i32; 80],
    pub prev_nb_samples: usize,
    pub prev_s16_buff: Vec<i16>,
    pub wind_param: WindowParam,
}

impl SpectrumData {
    pub fn new(wind_param: WindowParam) -> Self {
        Self {
            peaks: [0; 80],
            prev_heights: [0; 80],
            prev_nb_samples: 0,
            prev_s16_buff: Vec::new(),
            wind_param,
        }
    }
}

/// Persistent state for the `spectrometer` effect (`spectrometer_data`).
#[derive(Debug, Clone)]
pub struct SpectrometerData {
    pub peaks: [i32; 80],
    pub prev_nb_samples: usize,
    pub prev_s16_buff: Vec<i16>,
    pub wind_param: WindowParam,
}

impl SpectrometerData {
    pub fn new(wind_param: WindowParam) -> Self {
        Self {
            peaks: [0; 80],
            prev_nb_samples: 0,
            prev_s16_buff: Vec::new(),
            wind_param,
        }
    }
}

/// Persistent state for the `vuMeter` effect (`float i_value[2]`).
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct VuMeterData {
    pub values: [f32; 2],
}

/// Typed effect-specific state stored inside `VisualEffect` (`p_data`).
#[derive(Debug, Clone, Default)]
pub enum EffectState {
    #[default]
    None,
    Spectrum(SpectrumData),
    Spectrometer(SpectrometerData),
    VuMeter(VuMeterData),
}

/// Built-in visualization effect identifier.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VisualEffectKind {
    Scope,
    VuMeter,
    Spectrum,
    Spectrometer,
    Dummy,
}

impl VisualEffectKind {
    /// Returns the VLC effect name string matching `effectv`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Scope => "scope",
            Self::VuMeter => "vuMeter",
            Self::Spectrum => "spectrum",
            Self::Spectrometer => "spectrometer",
            Self::Dummy => "dummy",
        }
    }

    /// Looks up an effect kind by its VLC name.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "scope" => Some(Self::Scope),
            "vuMeter" => Some(Self::VuMeter),
            "spectrum" => Some(Self::Spectrum),
            "spectrometer" => Some(Self::Spectrometer),
            "dummy" => Some(Self::Dummy),
            _ => None,
        }
    }
}

/// Function-pointer callback descriptor mirroring `struct visual_cb_t`.
#[derive(Copy, Clone)]
pub struct VisualCb {
    pub name: &'static str,
    pub kind: VisualEffectKind,
    pub run_cb: fn(&mut VisualEffect, &VisualConfig, &AudioBlock, &mut VisualPicture) -> VlcResult<()>,
    pub free_cb: fn(&mut EffectState),
}

/// Table of effects (`effectv[]`).
pub const EFFECTV: [VisualCb; 5] = [
    VisualCb {
        name: "scope",
        kind: VisualEffectKind::Scope,
        run_cb: scope_run,
        free_cb: dummy_free,
    },
    VisualCb {
        name: "vuMeter",
        kind: VisualEffectKind::VuMeter,
        run_cb: vu_meter_run,
        free_cb: dummy_free,
    },
    VisualCb {
        name: "spectrum",
        kind: VisualEffectKind::Spectrum,
        run_cb: spectrum_run,
        free_cb: spectrum_free,
    },
    VisualCb {
        name: "spectrometer",
        kind: VisualEffectKind::Spectrometer,
        run_cb: spectrometer_run,
        free_cb: spectrometer_free,
    },
    VisualCb {
        name: "dummy",
        kind: VisualEffectKind::Dummy,
        run_cb: dummy_run,
        free_cb: dummy_free,
    },
];

/// Number of built-in effects (`effectc`).
pub const EFFECTC: usize = EFFECTV.len();

/// Looks up an effect entry in `EFFECTV` by name.
pub fn find_effect(name: &str) -> Option<&'static VisualCb> {
    EFFECTV.iter().find(|cb| cb.name == name)
}

/// Visualization effect instance (`struct visual_effect_t`).
#[derive(Debug, Clone)]
pub struct VisualEffect {
    pub kind: VisualEffectKind,
    pub state: EffectState,
    pub width: i32,
    pub height: i32,
    pub nb_chans: i32,
    pub idx_left: usize,
    pub idx_right: usize,
}

impl VisualEffect {
    /// Creates a new `VisualEffect` instance for the given dimensions and channel layout.
    pub fn new(
        kind: VisualEffectKind,
        width: i32,
        height: i32,
        nb_chans: i32,
        idx_left: usize,
        idx_right: usize,
    ) -> Self {
        Self {
            kind,
            state: EffectState::None,
            width,
            height,
            nb_chans,
            idx_left,
            idx_right,
        }
    }

    /// Executes one frame of the configured visualization effect (`pf_run`).
    pub fn run(
        &mut self,
        config: &VisualConfig,
        buffer: &AudioBlock,
        picture: &mut VisualPicture,
    ) -> VlcResult<()> {
        let cb = EFFECTV
            .iter()
            .find(|entry| entry.kind == self.kind)
            .ok_or_else(|| VlcError::NotFound("unknown visual effect".into()))?;
        (cb.run_cb)(self, config, buffer, picture)
    }

    /// Releases effect-specific internal state (`pf_free`).
    pub fn free(&mut self) {
        if let Some(cb) = EFFECTV.iter().find(|entry| entry.kind == self.kind) {
            (cb.free_cb)(&mut self.state);
        } else {
            self.state = EffectState::None;
        }
    }
}

/// No-op effect (`dummy_Run`).
pub fn dummy_run(
    _effect: &mut VisualEffect,
    _config: &VisualConfig,
    _buffer: &AudioBlock,
    _picture: &mut VisualPicture,
) -> VlcResult<()> {
    Ok(())
}

/// No-op cleanup (`dummy_Free`).
pub fn dummy_free(state: &mut EffectState) {
    if matches!(state, EffectState::VuMeter(_)) {
        *state = EffectState::None;
    }
}

/// Releases `spectrum` state (`spectrum_Free`).
pub fn spectrum_free(state: &mut EffectState) {
    if matches!(state, EffectState::Spectrum(_)) {
        *state = EffectState::None;
    }
}

/// Releases `spectrometer` state (`spectrometer_Free`).
pub fn spectrometer_free(state: &mut EffectState) {
    if matches!(state, EffectState::Spectrometer(_)) {
        *state = EffectState::None;
    }
}

/// Converts interleaved `f32` audio samples to `i16` and fills the first-channel FFT input buffer.
fn prepare_fft_input(
    buffer: &AudioBlock,
    nb_chans: usize,
    prev_nb_samples: &mut usize,
    prev_s16_buff: &mut Vec<i16>,
    wind_ctx: &WindowContext,
) -> VlcResult<[i16; FFT_BUFFER_SIZE]> {
    let total_samples = buffer.nb_samples.saturating_mul(nb_chans);
    if total_samples == 0 || buffer.samples.len() < total_samples {
        return Err(VlcError::InvalidArg("insufficient audio samples".into()));
    }

    if buffer.nb_samples != *prev_nb_samples || prev_s16_buff.len() != total_samples {
        prev_s16_buff.resize(total_samples, 0);
        *prev_nb_samples = buffer.nb_samples;
    }

    for (dst, &src) in prev_s16_buff.iter_mut().zip(buffer.samples[..total_samples].iter()) {
        *dst = float32_to_s16(src);
    }

    let mut fft_in = [0i16; FFT_BUFFER_SIZE];
    let mut idx = 0usize;
    for slot in fft_in.iter_mut() {
        *slot = prev_s16_buff[idx];
        idx += nb_chans;
        if idx >= total_samples {
            idx = 0;
        }
    }

    wind_ctx.scale_in_place(&mut fft_in);
    Ok(fft_in)
}

/// Spectrum analyzer effect (`spectrum_Run`).
pub fn spectrum_run(
    effect: &mut VisualEffect,
    config: &VisualConfig,
    buffer: &AudioBlock,
    picture: &mut VisualPicture,
) -> VlcResult<()> {
    if buffer.nb_samples == 0 {
        return Err(VlcError::InvalidArg("no samples yet".into()));
    }
    if effect.nb_chans <= 0 || effect.width <= 0 || effect.height <= 0 {
        return Err(VlcError::InvalidArg("invalid effect geometry or channels".into()));
    }

    let nb_chans = effect.nb_chans as usize;
    if !matches!(effect.state, EffectState::Spectrum(_)) {
        effect.state = EffectState::Spectrum(SpectrumData::new(config.window_param));
    }

    let wind_param = match &effect.state {
        EffectState::Spectrum(data) => data.wind_param,
        _ => config.window_param,
    };

    let mut wind_ctx = WindowContext::init(FFT_BUFFER_SIZE, &wind_param)?;
    let mut fft_state = FftState::new();
    let mut raw_output = [0.0f32; FFT_BUFFER_SIZE];

    let fft_in = match &mut effect.state {
        EffectState::Spectrum(data) => prepare_fft_input(
            buffer,
            nb_chans,
            &mut data.prev_nb_samples,
            &mut data.prev_s16_buff,
            &wind_ctx,
        )?,
        _ => unreachable!(),
    };

    fft_state.perform(&fft_in, &mut raw_output);
    wind_ctx.close();

    let mut p_dest = [0u16; FFT_BUFFER_SIZE];
    for i in 0..FFT_BUFFER_SIZE {
        let scaled = (raw_output[i] as f64) * (u16::MAX as f64) / FFT_SCALING_VALUE;
        p_dest[i] = scaled.clamp(0.0, u16::MAX as f64) as u16;
    }

    let (xscale, nb_bands): (&[usize], usize) = if config.visual_80_bands {
        (&XSCALE_80, 80)
    } else {
        (&XSCALE_20, 20)
    };

    let band_width = effect.width / (nb_bands as i32);
    let i_start = (effect.width - band_width * (nb_bands as i32)) / 2;
    let i_peak = config.visual_peaks;

    let data = match &mut effect.state {
        EffectState::Spectrum(d) => d,
        _ => unreachable!(),
    };

    let mut height = vec![0i32; nb_bands];

    for i in 0..nb_bands {
        let mut y_max: u16 = 0;
        for j in xscale[i]..xscale[i + 1] {
            if p_dest[j] > y_max {
                y_max = p_dest[j];
            }
        }

        if y_max != 0 {
            let mut h = ((y_max as f64 + LOG_OFFSET).ln() * 30.0) as i32;
            if h > 380 {
                h = 380;
            }
            height[i] = h.max(0);
        } else {
            height[i] = 0;
        }

        if height[i] > data.peaks[i] {
            data.peaks[i] = height[i];
        } else if data.peaks[i] > 0 {
            data.peaks[i] -= PEAK_SPEED;
            if data.peaks[i] < height[i] {
                data.peaks[i] = height[i];
            }
            if data.peaks[i] < 0 {
                data.peaks[i] = 0;
            }
        }

        if height[i] <= data.prev_heights[i] - BAR_DECREASE_SPEED {
            height[i] = data.prev_heights[i] - BAR_DECREASE_SPEED;
        }
        data.prev_heights[i] = height[i];

        if data.peaks[i] > 0 && i_peak {
            if data.peaks[i] >= effect.height {
                data.peaks[i] = (effect.height - 2).max(0);
            }
            let i_line = data.peaks[i];

            for j in 0..(band_width - 1) {
                for k in 0..3 {
                    let px = i_start + band_width * (i as i32) + j;
                    let py = effect.height - i_line - 1 - k;
                    picture.planes[0].set_pixel(px as isize, py as isize, 0xff);

                    let cx = px / 2;
                    let cy = (effect.height - i_line) / 2 - 1 - k / 2;
                    picture.planes[1].set_pixel(cx as isize, cy as isize, 0x00);

                    let v_val = i_line + k - 0x0f;
                    let v_byte = if v_val > 0 {
                        if v_val < 0xff { v_val as u8 } else { 0xff }
                    } else {
                        0x10
                    };
                    picture.planes[2].set_pixel(cx as isize, cy as isize, v_byte);
                }
            }
        }

        if height[i] > effect.height {
            height[i] = effect.height;
        }

        for i_line in 0..height[i] {
            for j in 0..(band_width - 1) {
                let px = i_start + band_width * (i as i32) + j;
                let py = effect.height - i_line - 1;
                picture.planes[0].set_pixel(px as isize, py as isize, 0xff);

                let cx = px / 2;
                let cy = (effect.height - i_line) / 2 - 1;
                picture.planes[1].set_pixel(cx as isize, cy as isize, 0x00);

                let v_val = i_line - 0x0f;
                let v_byte = if v_val > 0 {
                    if v_val < 0xff { v_val as u8 } else { 0xff }
                } else {
                    0x10
                };
                picture.planes[2].set_pixel(cx as isize, cy as isize, v_byte);
            }
        }
    }

    Ok(())
}

/// Derivative circular/bar spectrum analysis effect (`spectrometer_Run`).
pub fn spectrometer_run(
    effect: &mut VisualEffect,
    config: &VisualConfig,
    buffer: &AudioBlock,
    picture: &mut VisualPicture,
) -> VlcResult<()> {
    if buffer.nb_samples == 0 {
        return Err(VlcError::InvalidArg("no samples yet".into()));
    }
    if effect.nb_chans <= 0 || effect.width <= 0 || effect.height <= 0 {
        return Err(VlcError::InvalidArg("invalid effect geometry or channels".into()));
    }
    if config.spect_sections <= 0 {
        return Err(VlcError::InvalidArg("spect-sections must be positive".into()));
    }
    if config.spect_amp <= 0 {
        return Err(VlcError::InvalidArg("spect-amp must be positive".into()));
    }

    let nb_chans = effect.nb_chans as usize;
    if !matches!(effect.state, EffectState::Spectrometer(_)) {
        effect.state = EffectState::Spectrometer(SpectrometerData::new(config.window_param));
    }

    let wind_param = match &effect.state {
        EffectState::Spectrometer(data) => data.wind_param,
        _ => config.window_param,
    };

    let mut wind_ctx = WindowContext::init(FFT_BUFFER_SIZE, &wind_param)?;
    let mut fft_state = FftState::new();
    let mut raw_output = [0.0f32; FFT_BUFFER_SIZE];

    let fft_in = match &mut effect.state {
        EffectState::Spectrometer(data) => prepare_fft_input(
            buffer,
            nb_chans,
            &mut data.prev_nb_samples,
            &mut data.prev_s16_buff,
            &wind_ctx,
        )?,
        _ => unreachable!(),
    };

    fft_state.perform(&fft_in, &mut raw_output);
    wind_ctx.close();

    let mut p_dest = [0u16; FFT_BUFFER_SIZE];
    for i in 0..FFT_BUFFER_SIZE {
        let sqrti = (raw_output[i].max(0.0) as f64).sqrt() as i32;
        p_dest[i] = (sqrti >> 8).max(0) as u16;
    }

    let (xscale, base_bands): (&[usize], usize) = if config.spect_80_bands {
        (&XSCALE_80, 80)
    } else {
        (&XSCALE_20, 20)
    };

    let i_sections = config.spect_sections;
    let i_nb_bands = (base_bands as i32) * i_sections;
    let i_amp = config.spect_amp;
    let i_separ = config.spect_separ;
    let i_peak = config.spect_show_peaks;
    let i_original = config.spect_show_original;
    let i_show_base = config.spect_show_base;
    let i_show_bands = config.spect_show_bands;
    let i_rad = config.spect_radius;
    let i_extra_width = config.spect_peak_width;
    let i_peak_height = config.spect_peak_height.max(1);
    let color1 = config.spect_color;
    let color1_u8 = color1.clamp(0, 255) as u8;

    let data = match &mut effect.state {
        EffectState::Spectrometer(d) => d,
        _ => unreachable!(),
    };

    let mut height = vec![0i32; base_bands];
    let mut i_line: i32 = 0;

    for i in 0..base_bands {
        let mut y_val: i32 = 0;
        for j in xscale[i]..xscale[i + 1] {
            if (p_dest[j] as i32) > y_val {
                y_val = p_dest[j] as i32;
            }
        }

        y_val >>= 7;
        if y_val > 0 {
            let logy = (y_val as f64).ln();
            let mut h = (logy * SPECTROMETER_Y_SCALE) as i32;
            if h > 150 {
                h = 150;
            }
            height[i] = h.max(0);
        } else {
            height[i] = 0;
        }

        let i_band_width = effect.width / (base_bands as i32);

        if i_amp * height[i] > data.peaks[i] {
            data.peaks[i] = i_amp * height[i];
        } else if data.peaks[i] > 0 {
            data.peaks[i] -= PEAK_SPEED;
            if data.peaks[i] < i_amp * height[i] {
                data.peaks[i] = i_amp * height[i];
            }
            if data.peaks[i] < 0 {
                data.peaks[i] = 0;
            }
        }

        if i_original {
            if data.peaks[i] > 0 && i_peak {
                if data.peaks[i] >= effect.height {
                    data.peaks[i] = (effect.height - 2).max(0);
                }
                i_line = data.peaks[i];

                for j in 0..(i_band_width - i_separ) {
                    for k in 0..3 {
                        let px = i_band_width * (i as i32) + j;
                        let py = effect.height - i_line - 1 - k;
                        picture.planes[0].set_pixel(px as isize, py as isize, 0xff);

                        let cx = px / 2;
                        let cy = (effect.height - i_line) / 2 - 1 - k / 2;
                        picture.planes[1].set_pixel(cx as isize, cy as isize, 0x00);

                        let v_expr = 0x04 * (i_line + k) - 0x0f;
                        let v_byte = if v_expr > 0 {
                            if v_expr < 0xff { v_expr as u8 } else { 0xff }
                        } else {
                            0x10
                        };
                        picture.planes[2].set_pixel(cx as isize, cy as isize, v_byte);
                    }
                }
            }

            if height[i] * i_amp > effect.height {
                height[i] = effect.height / i_amp;
            }

            for line in 0..(i_amp * height[i]) {
                i_line = line;
                for j in 0..(i_band_width - i_separ) {
                    let px = i_band_width * (i as i32) + j;
                    let py = effect.height - line - 1;
                    picture.planes[0].set_pixel(px as isize, py as isize, 0xff);

                    let cx = px / 2;
                    let cy = (effect.height - line) / 2 - 1;
                    picture.planes[1].set_pixel(cx as isize, cy as isize, 0x00);

                    let v_expr = 0x04 * line - 0x0f;
                    let v_byte = if v_expr > 0 {
                        if v_expr < 0xff { v_expr as u8 } else { 0xff }
                    } else {
                        0x10
                    };
                    picture.planes[2].set_pixel(cx as isize, cy as isize, v_byte);
                }
            }
        }
    }

    let band_sep_angle = 360.0 / (i_nb_bands as f64);
    let section_sep_angle = 360.0 / (i_sections as f64);
    let max_band_length = effect.height / 2 - (i_rad + i_peak_height + 1);
    let radial_band_width = ((360 / i_nb_bands) - i_separ).max(1);

    for c in 0..i_sections {
        for i in 0..base_bands {
            if data.peaks[i] > 0 && i_peak {
                if data.peaks[i] >= effect.height {
                    data.peaks[i] = (effect.height - 2).max(0);
                }
                i_line = data.peaks[i];

                for j in 0..i_peak_height {
                    let xx = effect.width / 2;
                    let yy = effect.height / 2;
                    for k in 0..(radial_band_width + i_extra_width) {
                        let a = ((i as f64 + 1.0) * band_sep_angle
                            + section_sep_angle * (c as f64 + 1.0)
                            + k as f64)
                            * 3.141_592
                            / 180.0;
                        let r = (i_line + j + i_rad) as f64;
                        let x = xx + (a.cos() * r) as i32;
                        let y = yy + (-a.sin() * r) as i32;

                        picture.planes[0].set_pixel(x as isize, y as isize, 255);
                        picture.planes[1].set_pixel((x / 2) as isize, (y / 2) as isize, 0);

                        let v_expr = 0x04 * (i_line + k) - 0x0f;
                        let v_byte = if v_expr > 0 {
                            if v_expr < 0xff {
                                (0x04 * (i_line + k) - (color1 - 1)).clamp(0, 255) as u8
                            } else {
                                255
                            }
                        } else {
                            color1_u8
                        };
                        picture.planes[2].set_pixel((x / 2) as isize, (y / 2) as isize, v_byte);
                    }
                }
            }

            if (height[i] * i_amp) > effect.height {
                height[i] = effect.height / i_amp;
            }

            if i_show_base {
                let a = ((i as f64 + 1.0) * band_sep_angle + section_sep_angle * (c as f64 + 1.0))
                    * 3.141_592
                    / 180.0;
                let x = effect.width / 2 + (a.cos() * (i_rad as f64)) as i32;
                let y = effect.height / 2 + (-a.sin() * (i_rad as f64)) as i32;

                picture.planes[0].set_pixel(x as isize, y as isize, 255);
                picture.planes[1].set_pixel((x / 2) as isize, (y / 2) as isize, 0);

                let v_expr = 0x04 * i_line - 0x0f;
                let v_byte = if v_expr > 0 {
                    if v_expr < 0xff {
                        (0x04 * i_line - (color1 - 1)).clamp(0, 255) as u8
                    } else {
                        255
                    }
                } else {
                    color1_u8
                };
                picture.planes[2].set_pixel((x / 2) as isize, (y / 2) as isize, v_byte);
            }

            if i_show_bands {
                for j in 0..radial_band_width {
                    let xx = effect.width / 2;
                    let yy = effect.height / 2;
                    let a = ((i as f64 + 1.0) * band_sep_angle
                        + section_sep_angle * (c as f64 + 1.0)
                        + j as f64)
                        * 3.141_592
                        / 180.0;

                    for k in (i_rad + 1)..max_band_length {
                        if (k - i_rad) > height[i] {
                            break;
                        }
                        let x = xx + (a.cos() * (k as f64)) as i32;
                        let y = yy + (-a.sin() * (k as f64)) as i32;

                        picture.planes[0].set_pixel(x as isize, y as isize, 255);
                        picture.planes[1].set_pixel((x / 2) as isize, (y / 2) as isize, 0);

                        let v_expr = 0x04 * i_line - 0x0f;
                        let v_byte = if v_expr > 0 {
                            if v_expr < 0xff {
                                (0x04 * i_line - (color1 - 1)).clamp(0, 255) as u8
                            } else {
                                255
                            }
                        } else {
                            color1_u8
                        };
                        picture.planes[2].set_pixel((x / 2) as isize, (y / 2) as isize, v_byte);
                    }
                }
            }
        }
    }

    Ok(())
}

/// Oscilloscope effect (`scope_Run`).
pub fn scope_run(
    effect: &mut VisualEffect,
    _config: &VisualConfig,
    buffer: &AudioBlock,
    picture: &mut VisualPicture,
) -> VlcResult<()> {
    if effect.width <= 0 || effect.nb_chans <= 0 {
        return Err(VlcError::InvalidArg("invalid effect width or channel count".into()));
    }

    let width = effect.width as isize;
    let nb_chans = effect.nb_chans as usize;

    let mut base_offsets = [[0isize; 3]; 2];
    for i_index in 0..2isize {
        for j in 0..3usize {
            let lines = picture.planes[j].lines as isize;
            let pitch = picture.planes[j].pitch as isize;
            base_offsets[i_index as usize][j] = (i_index * 2 + 1) * lines / 4 * pitch;
        }
    }

    let limit = (effect.width as usize).min(buffer.nb_samples);
    for i_index in 0..limit {
        let frame_base = i_index * nb_chans;
        let idx_i = i_index as isize;

        if let Some(&sample_l) = buffer.samples.get(frame_base + effect.idx_left) {
            let i_value = (sample_l * 127.0).clamp(-128.0, 127.0) as i8 as isize;

            let p0 = &picture.planes[0];
            let off0 = base_offsets[0][0]
                + (p0.pitch as isize) * idx_i / width
                + (p0.lines as isize) * i_value / 512 * (p0.pitch as isize);
            picture.write_linear(0, off0, 0xbf);

            let p1 = &picture.planes[1];
            let off1 = base_offsets[0][1]
                + (p1.pitch as isize) * idx_i / width
                + (p1.lines as isize) * i_value / 512 * (p1.pitch as isize);
            picture.write_linear(1, off1, 0xff);
        }

        if let Some(&sample_r) = buffer.samples.get(frame_base + effect.idx_right) {
            let i_value = (sample_r * 127.0).clamp(-128.0, 127.0) as i8 as isize;

            let p0 = &picture.planes[0];
            let off0 = base_offsets[1][0]
                + (p0.pitch as isize) * idx_i / width
                + (p0.lines as isize) * i_value / 512 * (p0.pitch as isize);
            picture.write_linear(0, off0, 0x9f);

            let p2 = &picture.planes[2];
            let off2 = base_offsets[1][2]
                + (p2.pitch as isize) * idx_i / width
                + (p2.lines as isize) * i_value / 512 * (p2.pitch as isize);
            picture.write_linear(2, off2, 0xdd);
        }
    }

    Ok(())
}

/// Analog stereo VU meter effect (`vuMeter_Run`).
pub fn vu_meter_run(
    effect: &mut VisualEffect,
    _config: &VisualConfig,
    buffer: &AudioBlock,
    picture: &mut VisualPicture,
) -> VlcResult<()> {
    if effect.nb_chans <= 0 {
        return Err(VlcError::InvalidArg("invalid channel count".into()));
    }

    let nb_chans = effect.nb_chans as usize;
    let mut value_l: f32 = 0.0;
    let mut value_r: f32 = 0.0;

    for i in 0..buffer.nb_samples {
        let base = i * nb_chans;
        if let Some(&s_l) = buffer.samples.get(base + effect.idx_left) {
            let ch = s_l * 256.0;
            if ch > value_l {
                value_l = ch;
            }
        }
        if let Some(&s_r) = buffer.samples.get(base + effect.idx_right) {
            let ch = s_r * 256.0;
            if ch > value_r {
                value_r = ch;
            }
        }
    }

    value_l = value_l.abs().min(200.0 * std::f32::consts::FRAC_PI_2);
    value_r = value_r.abs().min(200.0 * std::f32::consts::FRAC_PI_2);

    let values = match &mut effect.state {
        EffectState::VuMeter(data) => {
            if value_l > data.values[0] - 6.0 {
                data.values[0] = value_l;
            } else {
                data.values[0] -= 6.0;
            }
            if value_r > data.values[1] - 6.0 {
                data.values[1] = value_r;
            } else {
                data.values[1] -= 6.0;
            }
            data.values
        }
        _ => {
            let data = VuMeterData {
                values: [value_l, value_r],
            };
            effect.state = EffectState::VuMeter(data);
            data.values
        }
    };

    let start_x = effect.width / 2 - 120;
    let lines0 = picture.planes[0].lines as isize;
    let lines1 = picture.planes[1].lines as isize;
    let lines2 = picture.planes[2].lines as isize;

    for (j, &needle_val) in values.iter().enumerate() {
        let meter_x = start_x + 240 * (j as i32);

        // Draw scale arc
        let mut k: i32 = 0;
        let mut teta_grad: f64 = GRAD_ANGLE_MIN;
        let mut teta: f64 = -std::f64::consts::FRAC_PI_4;
        while teta <= std::f64::consts::FRAC_PI_4 {
            for i in 140..=150 {
                let r = i as f64;
                let y = (r * teta.cos() + 20.0) as isize;
                let x = (r * teta.sin()) as isize + meter_x as isize;

                if teta >= teta_grad + GRAD_INCR && teta_grad <= GRAD_ANGLE_MAX {
                    teta_grad += GRAD_INCR;
                    k += 5;
                }

                picture.planes[0].set_pixel(x, lines0 - y - 1, 0x45);
                picture.planes[1].set_pixel(x / 2, lines1 - y / 2 - 1, 0x00);
                picture.planes[2].set_pixel(x / 2, lines2 - y / 2 - 1, (0x4D + k).clamp(0, 255) as u8);
            }
            teta += 0.003;
        }

        // Draw meter needle
        let needle_teta = (needle_val / 200.0 - std::f32::consts::FRAC_PI_4) as f64;
        for i in 0..=150 {
            let r = i as f64;
            let y = (r * needle_teta.cos() + 20.0) as isize;
            let x = (r * needle_teta.sin()) as isize + meter_x as isize;

            picture.planes[0].set_pixel(x, lines0 - y - 1, 0xAD);
            picture.planes[1].set_pixel(x / 2, lines1 - y / 2 - 1, 0xFC);
            picture.planes[2].set_pixel(x / 2, lines2 - y / 2 - 1, 0xAC);
        }

        // Draw needle pivot base
        let mut base_teta: f64 = -std::f64::consts::FRAC_PI_2;
        while base_teta <= std::f64::consts::FRAC_PI_2 + 0.01 {
            for i in 0..10 {
                let r = i as f64;
                let y = (r * base_teta.cos() + 20.0) as isize;
                let x = (r * base_teta.sin()) as isize + meter_x as isize;

                picture.planes[0].set_pixel(x, lines0 - y - 1, 0xFF);
                picture.planes[1].set_pixel(x / 2, lines1 - y / 2 - 1, 0x80);
                picture.planes[2].set_pixel(x / 2, lines2 - y / 2 - 1, 0x80);
            }
            base_teta += 0.003;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effect_table_and_constants_match_upstream() {
        assert_eq!(EFFECTC, 5);
        assert_eq!(XSCALE_20.len(), 21);
        assert_eq!(XSCALE_80.len(), 81);
        assert_eq!(FFT_BUFFER_SIZE, 512);
        assert!(find_effect("scope").is_some());
        assert!(find_effect("vuMeter").is_some());
        assert!(find_effect("spectrum").is_some());
        assert!(find_effect("spectrometer").is_some());
        assert!(find_effect("dummy").is_some());
        assert!(find_effect("nonexistent").is_none());
    }

    #[test]
    fn float32_to_s16_and_fft_tone_bin() {
        assert_eq!(float32_to_s16(0.0), 0);
        assert_eq!(float32_to_s16(2.0), i16::MAX);
        assert_eq!(float32_to_s16(-2.0), i16::MIN);

        let mut fft = FftState::new();
        let mut input = [0i16; FFT_BUFFER_SIZE];
        let bin = 8usize;
        for (n, slot) in input.iter_mut().enumerate() {
            let phase = 2.0 * PI * (bin as f64) * (n as f64) / (FFT_BUFFER_SIZE as f64);
            *slot = (phase.sin() * 10_000.0) as i16;
        }
        let mut out = [0.0f32; FFT_BUFFER_SIZE];
        fft.perform(&input, &mut out);

        let peak_bin = out[..=FFT_BUFFER_SIZE / 2]
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(idx, _)| idx)
            .unwrap();
        assert_eq!(peak_bin, bin);
    }

    #[test]
    fn spectrum_and_spectrometer_render_and_decay() {
        let mut cfg = VisualConfig::default();
        cfg.visual_80_bands = false;
        cfg.window_param = WindowParam {
            wind_type: WindowType::Hann,
            f_kaiser_alpha: 3.0,
        };

        let mut samples = Vec::with_capacity(FFT_BUFFER_SIZE * 2);
        for i in 0..FFT_BUFFER_SIZE {
            let s = ((2.0 * PI * 12.0 * i as f64) / FFT_BUFFER_SIZE as f64).sin() as f32 * 0.8;
            samples.push(s);
            samples.push(s);
        }
        let block = AudioBlock::new(samples, FFT_BUFFER_SIZE);
        let mut pic = VisualPicture::new_i420(640, 400);

        let mut spec = VisualEffect::new(VisualEffectKind::Spectrum, 640, 400, 2, 0, 1);
        spec.run(&cfg, &block, &mut pic).unwrap();
        assert!(pic.planes[0].pixels.iter().any(|&p| p == 0xff));

        let silence = AudioBlock::new(vec![0.0; FFT_BUFFER_SIZE * 2], FFT_BUFFER_SIZE);
        spec.run(&cfg, &silence, &mut pic).unwrap();
        if let EffectState::Spectrum(ref data) = spec.state {
            assert!(data.peaks.iter().any(|&p| p > 0));
        } else {
            panic!("expected Spectrum state");
        }
        spec.free();
        assert!(matches!(spec.state, EffectState::None));

        let mut spectro = VisualEffect::new(VisualEffectKind::Spectrometer, 640, 400, 2, 0, 1);
        let mut pic2 = VisualPicture::new_i420(640, 400);
        spectro.run(&cfg, &block, &mut pic2).unwrap();
        assert!(pic2.planes[0].pixels.iter().any(|&p| p == 255));
        spectro.free();
        assert!(matches!(spectro.state, EffectState::None));
    }

    #[test]
    fn scope_and_vumeter_render_without_panics() {
        let cfg = VisualConfig::default();
        let mut samples = Vec::with_capacity(512 * 2);
        for i in 0..512 {
            samples.push(((i as f32) / 512.0 * 2.0 - 1.0) * 0.5);
            samples.push(0.25);
        }
        let block = AudioBlock::new(samples, 512);

        let mut scope = VisualEffect::new(VisualEffectKind::Scope, 532, 320, 2, 0, 1);
        let mut pic = VisualPicture::new_i420(532, 320);
        scope.run(&cfg, &block, &mut pic).unwrap();
        assert!(pic.planes[0].pixels.iter().any(|&p| p == 0xbf || p == 0x9f));

        let mut vu = VisualEffect::new(VisualEffectKind::VuMeter, 532, 320, 2, 0, 1);
        let mut pic_vu = VisualPicture::new_i420(532, 320);
        vu.run(&cfg, &block, &mut pic_vu).unwrap();
        assert!(pic_vu.planes[0].pixels.iter().any(|&p| p == 0xAD));
        assert!(matches!(vu.state, EffectState::VuMeter(_)));
        vu.free();
        assert!(matches!(vu.state, EffectState::None));
    }
}
