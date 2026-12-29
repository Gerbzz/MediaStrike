//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/equalizer.c`
//! (including the 10-band frequency and preset tables from
//! `modules/audio_filter/equalizer_presets.h` so this module is self-contained).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2004-2012 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::f32::consts::PI;
use std::fmt::Write as _;
use std::sync::Mutex;

use crate::prelude::*;

/// Maximum number of equalizer bands supported by the 10-band filter.
pub const EQZ_BANDS_MAX: usize = 10;

/// Maximum number of band state slots reserved in `filter_sys_t` (`y[AOUT_CHAN_MAX][128][2]`).
pub const EQZ_MAX_BANDS_STATE: usize = 128;

/// Maximum number of mapped audio channels (`AOUT_CHAN_MAX` from `include/vlc_es.h`).
pub const AOUT_CHAN_MAX: usize = 15;

/// Input scaling factor applied to dry signal before summing the parallel IIR band outputs.
pub const EQZ_IN_FACTOR: f32 = 0.25;

/// Minimum allowed gain in dB.
pub const EQZ_DB_MIN: f32 = -20.0;

/// Maximum allowed gain in dB.
pub const EQZ_DB_MAX: f32 = 20.0;

/// Number of built-in 10-band presets.
pub const NB_PRESETS: usize = 18;

/// Native 32-bit float PCM codec fourcc (`VLC_CODEC_FL32`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");

pub const MODULE_DESCRIPTION: &str = "Equalizer with 10 bands";
pub const MODULE_SHORTNAME: &str = "Equalizer";
pub const MODULE_CAPABILITY: &str = "audio filter";
pub const MODULE_SHORTCUT: &str = "equalizer";

pub const OPT_EQUALIZER_PRESET: &str = "equalizer-preset";
pub const OPT_EQUALIZER_BANDS: &str = "equalizer-bands";
pub const OPT_EQUALIZER_2PASS: &str = "equalizer-2pass";
pub const OPT_EQUALIZER_VLCFREQS: &str = "equalizer-vlcfreqs";
pub const OPT_EQUALIZER_PREAMP: &str = "equalizer-preamp";

pub const PRESET_TEXT: &str = "Equalizer preset";
pub const PRESET_LONGTEXT: &str = "Preset to use for the equalizer.";

pub const BANDS_TEXT: &str = "Bands gain";
pub const BANDS_LONGTEXT: &str = "Don't use presets, but manually specified bands. You need to provide 10 values between -20dB and 20dB, separated by spaces, e.g. \"0 2 4 2 0 -2 -4 -2 0 2\".";

pub const VLC_BANDS_TEXT: &str = "Use VLC frequency bands";
pub const VLC_BANDS_LONGTEXT: &str =
    "Use the VLC frequency bands. Otherwise, use the ISO Standard frequency bands.";

pub const TWOPASS_TEXT: &str = "Two pass";
pub const TWOPASS_LONGTEXT: &str = "Filter the audio twice. This provides a more intense effect.";

pub const PREAMP_TEXT: &str = "Global gain";
pub const PREAMP_LONGTEXT: &str = "Set the global gain in dB (-20 ... 20).";

/// Default VLC 10-band center frequencies (Hz).
pub const VLC_FREQUENCY_TABLE_10B: [f32; EQZ_BANDS_MAX] = [
    60.0, 170.0, 310.0, 600.0, 1000.0, 3000.0, 6000.0, 12000.0, 14000.0, 16000.0,
];

/// ISO standard 10-band center frequencies (Hz).
pub const ISO_FREQUENCY_TABLE_10B: [f32; EQZ_BANDS_MAX] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// Machine-readable preset identifiers (`preset_list`).
pub const PRESET_LIST: [&str; NB_PRESETS] = [
    "flat",
    "classical",
    "club",
    "dance",
    "fullbass",
    "fullbasstreble",
    "fulltreble",
    "headphones",
    "largehall",
    "live",
    "party",
    "pop",
    "reggae",
    "rock",
    "ska",
    "soft",
    "softrock",
    "techno",
];

/// Human-readable preset names (`preset_list_text`).
pub const PRESET_LIST_TEXT: [&str; NB_PRESETS] = [
    "Flat",
    "Classical",
    "Club",
    "Dance",
    "Full bass",
    "Full bass and treble",
    "Full treble",
    "Headphones",
    "Large Hall",
    "Live",
    "Party",
    "Pop",
    "Reggae",
    "Rock",
    "Ska",
    "Soft",
    "Soft rock",
    "Techno",
];

/// Static equalizer preset entry (`eqz_preset_t`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqzPreset {
    pub name: &'static str,
    pub bands: usize,
    pub preamp: f32,
    pub amp: [f32; EQZ_BANDS_MAX],
}

/// Built-in 10-band equalizer presets (`eqz_preset_10b`).
pub const EQZ_PRESET_10B: [EqzPreset; NB_PRESETS] = [
    EqzPreset {
        name: "flat",
        bands: 10,
        preamp: 12.0,
        amp: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    },
    EqzPreset {
        name: "classical",
        bands: 10,
        preamp: 12.0,
        amp: [
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -7.2,
            -7.2,
            -7.2,
            -9.6,
        ],
    },
    EqzPreset {
        name: "club",
        bands: 10,
        preamp: 6.0,
        amp: [
            -1.11022e-15,
            -1.11022e-15,
            8.0,
            5.6,
            5.6,
            5.6,
            3.2,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
        ],
    },
    EqzPreset {
        name: "dance",
        bands: 10,
        preamp: 5.0,
        amp: [
            9.6,
            7.2,
            2.4,
            -1.11022e-15,
            -1.11022e-15,
            -5.6,
            -7.2,
            -7.2,
            -1.11022e-15,
            -1.11022e-15,
        ],
    },
    EqzPreset {
        name: "fullbass",
        bands: 10,
        preamp: 5.0,
        amp: [-8.0, 9.6, 9.6, 5.6, 1.6, -4.0, -8.0, -10.4, -11.2, -11.2],
    },
    EqzPreset {
        name: "fullbasstreble",
        bands: 10,
        preamp: 4.0,
        amp: [7.2, 5.6, -1.11022e-15, -7.2, -4.8, 1.6, 8.0, 11.2, 12.0, 12.0],
    },
    EqzPreset {
        name: "fulltreble",
        bands: 10,
        preamp: 3.0,
        amp: [-9.6, -9.6, -9.6, -4.0, 2.4, 11.2, 16.0, 16.0, 16.0, 16.8],
    },
    EqzPreset {
        name: "headphones",
        bands: 10,
        preamp: 4.0,
        amp: [4.8, 11.2, 5.6, -3.2, -2.4, 1.6, 4.8, 9.6, 12.8, 14.4],
    },
    EqzPreset {
        name: "largehall",
        bands: 10,
        preamp: 5.0,
        amp: [
            10.4,
            10.4,
            5.6,
            5.6,
            -1.11022e-15,
            -4.8,
            -4.8,
            -4.8,
            -1.11022e-15,
            -1.11022e-15,
        ],
    },
    EqzPreset {
        name: "live",
        bands: 10,
        preamp: 7.0,
        amp: [-4.8, -1.11022e-15, 4.0, 5.6, 5.6, 5.6, 4.0, 2.4, 2.4, 2.4],
    },
    EqzPreset {
        name: "party",
        bands: 10,
        preamp: 6.0,
        amp: [
            7.2,
            7.2,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            7.2,
            7.2,
        ],
    },
    EqzPreset {
        name: "pop",
        bands: 10,
        preamp: 6.0,
        amp: [-1.6, 4.8, 7.2, 8.0, 5.6, -1.11022e-15, -2.4, -2.4, -1.6, -1.6],
    },
    EqzPreset {
        name: "reggae",
        bands: 10,
        preamp: 8.0,
        amp: [
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
            -5.6,
            -1.11022e-15,
            6.4,
            6.4,
            -1.11022e-15,
            -1.11022e-15,
            -1.11022e-15,
        ],
    },
    EqzPreset {
        name: "rock",
        bands: 10,
        preamp: 5.0,
        amp: [8.0, 4.8, -5.6, -8.0, -3.2, 4.0, 8.8, 11.2, 11.2, 11.2],
    },
    EqzPreset {
        name: "ska",
        bands: 10,
        preamp: 6.0,
        amp: [-2.4, -4.8, -4.0, -1.11022e-15, 4.0, 5.6, 8.8, 9.6, 11.2, 9.6],
    },
    EqzPreset {
        name: "soft",
        bands: 10,
        preamp: 5.0,
        amp: [4.8, 1.6, -1.11022e-15, -2.4, -1.11022e-15, 4.0, 8.0, 9.6, 11.2, 12.0],
    },
    EqzPreset {
        name: "softrock",
        bands: 10,
        preamp: 7.0,
        amp: [4.0, 4.0, 2.4, -1.11022e-15, -4.0, -5.6, -3.2, -1.11022e-15, 2.4, 8.8],
    },
    EqzPreset {
        name: "techno",
        bands: 10,
        preamp: 5.0,
        amp: [8.0, 5.6, -1.11022e-15, -5.6, -4.8, -1.11022e-15, 8.0, 9.6, 9.6, 8.8],
    },
];

/// Per-band IIR coefficients (`eqz_config_t::band[i]`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct EqzBandConfig {
    pub frequency: f32,
    pub alpha: f32,
    pub beta: f32,
    pub gamma: f32,
}

/// Complete equalizer band configuration (`eqz_config_t`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqzConfig {
    pub band_count: usize,
    pub band: [EqzBandConfig; EQZ_BANDS_MAX],
}

impl Default for EqzConfig {
    fn default() -> Self {
        Self {
            band_count: EQZ_BANDS_MAX,
            band: [EqzBandConfig::default(); EQZ_BANDS_MAX],
        }
    }
}

/// Audio stream format descriptor matching fields read/written by `Open` and `DoWork`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFormat {
    pub category: EsCategory,
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u8,
    pub bitspersample: u32,
    pub blockalign: u32,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Audio,
            format: VLC_CODEC_FL32,
            rate: 44_100,
            channels: 2,
            bitspersample: 32,
            blockalign: 8,
        }
    }
}

impl AudioFormat {
    /// Creates an audio format descriptor for `rate` Hz and `channels` channels.
    pub fn new(rate: u32, channels: u8) -> Self {
        let mut fmt = Self {
            category: EsCategory::Audio,
            format: VLC_CODEC_FL32,
            rate,
            channels,
            bitspersample: 0,
            blockalign: 0,
        };
        fmt.prepare_fl32();
        fmt
    }

    /// Mirrors `aout_FormatPrepare` for `VLC_CODEC_FL32` (`32` bits/sample).
    pub fn prepare_fl32(&mut self) {
        self.format = VLC_CODEC_FL32;
        self.bitspersample = 32;
        self.blockalign = u32::from(self.channels) * 4;
    }

    /// Mirrors `aout_FormatNbChannels`.
    pub fn nb_channels(&self) -> usize {
        usize::from(self.channels)
    }
}

/// Module options corresponding to VLC's `add_*` equalizer configuration variables.
#[derive(Debug, Clone, PartialEq)]
pub struct EqualizerOptions {
    pub preset: Option<String>,
    pub bands: Option<String>,
    pub two_pass: bool,
    pub vlc_freqs: bool,
    pub preamp_db: f32,
}

impl Default for EqualizerOptions {
    fn default() -> Self {
        Self {
            preset: Some("flat".to_string()),
            bands: None,
            two_pass: false,
            vlc_freqs: true,
            preamp_db: 12.0,
        }
    }
}

/// Dynamic equalizer gains and IIR filter delay lines protected by `lock`.
#[derive(Debug, Clone)]
struct EqualizerDynState {
    f_amp: Vec<f32>,
    f_gamp: f32,
    b_2eqz: bool,
    x: [[f32; 2]; AOUT_CHAN_MAX],
    y: [[[f32; 2]; EQZ_MAX_BANDS_STATE]; AOUT_CHAN_MAX],
    x2: [[f32; 2]; AOUT_CHAN_MAX],
    y2: [[[f32; 2]; EQZ_MAX_BANDS_STATE]; AOUT_CHAN_MAX],
}

impl EqualizerDynState {
    fn new(band_count: usize, two_pass: bool) -> Self {
        Self {
            f_amp: vec![0.0; band_count],
            f_gamp: 1.0,
            b_2eqz: two_pass,
            x: [[0.0; 2]; AOUT_CHAN_MAX],
            y: [[[0.0; 2]; EQZ_MAX_BANDS_STATE]; AOUT_CHAN_MAX],
            x2: [[0.0; 2]; AOUT_CHAN_MAX],
            y2: [[[0.0; 2]; EQZ_MAX_BANDS_STATE]; AOUT_CHAN_MAX],
        }
    }

    fn reset_history(&mut self) {
        self.x = [[0.0; 2]; AOUT_CHAN_MAX];
        self.y = [[[0.0; 2]; EQZ_MAX_BANDS_STATE]; AOUT_CHAN_MAX];
        self.x2 = [[0.0; 2]; AOUT_CHAN_MAX];
        self.y2 = [[[0.0; 2]; EQZ_MAX_BANDS_STATE]; AOUT_CHAN_MAX];
    }
}

/// Pure-Rust 10-band graphic equalizer audio filter (`filter_t` + `filter_sys_t`).
#[derive(Debug)]
pub struct EqualizerFilter {
    pub fmt_in: AudioFormat,
    pub fmt_out: AudioFormat,
    i_band: usize,
    frequencies: Vec<f32>,
    f_alpha: Vec<f32>,
    f_beta: Vec<f32>,
    f_gamma: Vec<f32>,
    lock: Mutex<EqualizerDynState>,
}

/// Equalizer coefficient calculation function based on `equ-xmms` (`EqzCoeffs`).
pub fn eqz_coeffs(rate: u32, octave_percent: f32, use_vlc_freqs: bool) -> EqzConfig {
    let freq_table = if use_vlc_freqs {
        &VLC_FREQUENCY_TABLE_10B
    } else {
        &ISO_FREQUENCY_TABLE_10B
    };
    let f_rate = rate as f32;
    let f_nyquist_freq = 0.5 * f_rate;
    let f_octave_factor = 2.0_f32.powf(0.5 * octave_percent);
    let f_octave_factor_1 = 0.5 * (f_octave_factor + 1.0);
    let f_octave_factor_2 = 0.5 * (f_octave_factor - 1.0);

    let mut cfg = EqzConfig {
        band_count: EQZ_BANDS_MAX,
        band: [EqzBandConfig::default(); EQZ_BANDS_MAX],
    };

    for i in 0..EQZ_BANDS_MAX {
        let f_freq = freq_table[i];
        cfg.band[i].frequency = f_freq;

        if f_freq <= f_nyquist_freq {
            let f_theta_1 = (2.0 * PI * f_freq) / f_rate;
            let f_theta_2 = f_theta_1 / f_octave_factor;
            let f_sin = f_theta_2.sin();
            let f_sin_prd =
                (f_theta_2 * f_octave_factor_1).sin() * (f_theta_2 * f_octave_factor_2).sin();
            let f_sin_hlf = f_sin * 0.5;
            let f_den = f_sin_hlf + f_sin_prd;

            cfg.band[i].alpha = f_sin_prd / f_den;
            cfg.band[i].beta = (f_sin_hlf - f_sin_prd) / f_den;
            cfg.band[i].gamma = f_sin * f_theta_1.cos() / f_den;
        } else {
            // Any frequency beyond the Nyquist frequency is ignored.
            cfg.band[i].alpha = 0.0;
            cfg.band[i].beta = 0.0;
            cfg.band[i].gamma = 0.0;
        }
    }

    cfg
}

/// Converts a band gain in dB (`-20.0..=20.0`) into the internal IIR scale factor (`EqzConvertdB`).
#[inline]
pub fn eqz_convert_db(mut db: f32) -> f32 {
    if db < EQZ_DB_MIN {
        db = EQZ_DB_MIN;
    } else if db > EQZ_DB_MAX {
        db = EQZ_DB_MAX;
    }
    EQZ_IN_FACTOR * (10.0_f32.powf(db / 20.0) - 1.0)
}

/// Converts a global preamp value in dB (`-20.0..=20.0`) to a linear multiplier (`PreampCallback`).
#[inline]
pub fn preamp_db_to_gain(db: f32) -> f32 {
    if db < -20.0 {
        0.1
    } else if db < 20.0 {
        10.0_f32.powf(db / 20.0)
    } else {
        10.0
    }
}

/// Case-insensitive lookup of a built-in 10-band preset by name.
pub fn find_preset(name: &str) -> Option<&'static EqzPreset> {
    EQZ_PRESET_10B
        .iter()
        .find(|preset| preset.name.eq_ignore_ascii_case(name))
}

/// Formats a preset's per-band dB gains into a space-separated string (`PresetCallback`).
pub fn format_preset_bands(preset: &EqzPreset) -> String {
    let mut out = String::new();
    for (i, &amp) in preset.amp.iter().take(EQZ_BANDS_MAX).enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let scaled = (amp * 10_000_000.0_f32).round() as i64;
        let sign = if scaled < 0 { "-" } else { "" };
        let abs_scaled = scaled.unsigned_abs();
        let quot = abs_scaled / 10_000_000;
        let rem = abs_scaled % 10_000_000;
        let _ = write!(out, "{sign}{quot}.{rem:07}");
    }
    out
}

/// Parses a C-locale `strtof`-style floating-point prefix from `input`, matching `vlc_strtof_c`.
/// Returns `Some((value, remaining_slice))` when at least one digit (or signed/decimal digits) is parsed.
pub fn parse_strtof_c(input: &str) -> Option<(f32, &str)> {
    let trimmed = input.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let bytes = trimmed.as_bytes();
    if bytes.is_empty() {
        return None;
    }

    let mut idx = 0usize;
    if bytes[idx] == b'+' || bytes[idx] == b'-' {
        idx += 1;
    }

    let mut has_digits = false;
    while idx < bytes.len() && bytes[idx].is_ascii_digit() {
        has_digits = true;
        idx += 1;
    }

    if idx < bytes.len() && bytes[idx] == b'.' {
        idx += 1;
        while idx < bytes.len() && bytes[idx].is_ascii_digit() {
            has_digits = true;
            idx += 1;
        }
    }

    if !has_digits {
        return None;
    }

    // Optional scientific-notation exponent (`[eE][+-]?[0-9]+`).
    if idx < bytes.len() && (bytes[idx] == b'e' || bytes[idx] == b'E') {
        let exp_start = idx;
        idx += 1;
        if idx < bytes.len() && (bytes[idx] == b'+' || bytes[idx] == b'-') {
            idx += 1;
        }
        let mut exp_digits = false;
        while idx < bytes.len() && bytes[idx].is_ascii_digit() {
            exp_digits = true;
            idx += 1;
        }
        if !exp_digits {
            idx = exp_start;
        }
    }

    let num_str = &trimmed[..idx];
    let val = num_str.parse::<f32>().ok()?;
    Some((val, &trimmed[idx..]))
}

/// Parses up to `band_count` dB values from a string and converts them with `eqz_convert_db`,
/// padding any remaining bands with `eqz_convert_db(0.0)`.
pub fn parse_bands_gains(bands_str: &str, band_count: usize) -> Vec<f32> {
    let mut amps = Vec::with_capacity(band_count);
    let mut cursor = bands_str;

    while amps.len() < band_count {
        let Some((val, rest)) = parse_strtof_c(cursor) else {
            break;
        };
        if val.is_nan() {
            break;
        }
        amps.push(eqz_convert_db(val));

        if rest.is_empty() {
            break;
        }
        // Mirrors `p = &next[1]` in `BandsCallback`: advance past one separator character.
        let mut chars = rest.chars();
        chars.next();
        cursor = chars.as_str();
    }

    while amps.len() < band_count {
        amps.push(eqz_convert_db(0.0));
    }

    amps
}

#[inline]
fn run_iir_pass(
    x_in: f32,
    x_hist: &mut [f32; 2],
    y_hist: &mut [[f32; 2]],
    alpha: &[f32],
    beta: &[f32],
    gamma: &[f32],
    amp: &[f32],
) -> f32 {
    let x_prev2 = x_hist[1];
    let mut o = 0.0_f32;
    for j in 0..amp.len() {
        let y = alpha[j] * (x_in - x_prev2) + gamma[j] * y_hist[j][0] - beta[j] * y_hist[j][1];
        y_hist[j][1] = y_hist[j][0];
        y_hist[j][0] = y;
        o += y * amp[j];
    }
    x_hist[1] = x_hist[0];
    x_hist[0] = x_in;
    o
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn filter_single_sample(
    x: f32,
    ch: usize,
    band_count: usize,
    alpha: &[f32],
    beta: &[f32],
    gamma: &[f32],
    state: &mut EqualizerDynState,
) -> f32 {
    let o1 = run_iir_pass(
        x,
        &mut state.x[ch],
        &mut state.y[ch][..band_count],
        alpha,
        beta,
        gamma,
        &state.f_amp[..band_count],
    );

    if state.b_2eqz {
        let x2 = EQZ_IN_FACTOR * x + o1;
        let o2 = run_iir_pass(
            x2,
            &mut state.x2[ch],
            &mut state.y2[ch][..band_count],
            alpha,
            beta,
            gamma,
            &state.f_amp[..band_count],
        );
        state.f_gamp * state.f_gamp * (EQZ_IN_FACTOR * x2 + o2)
    } else {
        state.f_gamp * (EQZ_IN_FACTOR * x + o1)
    }
}

impl EqualizerFilter {
    /// Opens and initializes a 10-band equalizer (`Open` + `EqzInit`).
    pub fn open(mut fmt_in: AudioFormat, options: &EqualizerOptions) -> VlcResult<Self> {
        if usize::from(fmt_in.channels) > AOUT_CHAN_MAX {
            return Err(VlcError::InvalidArg(format!(
                "channel count {} exceeds AOUT_CHAN_MAX ({AOUT_CHAN_MAX})",
                fmt_in.channels
            )));
        }

        let cfg = eqz_coeffs(fmt_in.rate, 1.0, options.vlc_freqs);
        let band_count = cfg.band_count;
        if band_count > EQZ_MAX_BANDS_STATE {
            return Err(VlcError::Generic(format!(
                "band count {band_count} exceeds state limit {EQZ_MAX_BANDS_STATE}"
            )));
        }

        let mut frequencies = Vec::with_capacity(band_count);
        let mut f_alpha = Vec::with_capacity(band_count);
        let mut f_beta = Vec::with_capacity(band_count);
        let mut f_gamma = Vec::with_capacity(band_count);
        for b in &cfg.band[..band_count] {
            frequencies.push(b.frequency);
            f_alpha.push(b.alpha);
            f_beta.push(b.beta);
            f_gamma.push(b.gamma);
        }

        let dyn_state = EqualizerDynState::new(band_count, options.two_pass);

        fmt_in.category = EsCategory::Audio;
        fmt_in.prepare_fl32();
        let fmt_out = fmt_in;

        let filter = Self {
            fmt_in,
            fmt_out,
            i_band: band_count,
            frequencies,
            f_alpha,
            f_beta,
            f_gamma,
            lock: Mutex::new(dyn_state),
        };

        // Load the preset only if `equalizer-bands` is unset or empty.
        let explicit_bands = options
            .bands
            .as_deref()
            .filter(|s| !s.is_empty());

        if let Some(bands_str) = explicit_bands {
            filter.set_bands(bands_str)?;
            filter.set_preamp(options.preamp_db)?;
        } else if let Some(preset_name) = options.preset.as_deref().filter(|s| !s.is_empty()) {
            filter.set_preset(preset_name)?;
        } else {
            return Err(VlcError::Generic("No preset selected".to_string()));
        }

        Ok(filter)
    }

    fn lock_state(&self) -> VlcResult<std::sync::MutexGuard<'_, EqualizerDynState>> {
        self.lock
            .lock()
            .map_err(|_| VlcError::Generic("equalizer state lock poisoned".to_string()))
    }

    /// Number of configured equalizer bands.
    pub fn band_count(&self) -> usize {
        self.i_band
    }

    /// Center frequencies (Hz) for each configured band.
    pub fn frequencies(&self) -> &[f32] {
        &self.frequencies
    }

    /// Alpha IIR coefficients for each band.
    pub fn alpha(&self) -> &[f32] {
        &self.f_alpha
    }

    /// Beta IIR coefficients for each band.
    pub fn beta(&self) -> &[f32] {
        &self.f_beta
    }

    /// Gamma IIR coefficients for each band.
    pub fn gamma(&self) -> &[f32] {
        &self.f_gamma
    }

    /// Returns the current linear per-band amplitude multipliers.
    pub fn band_amps(&self) -> VlcResult<Vec<f32>> {
        let guard = self.lock_state()?;
        Ok(guard.f_amp.clone())
    }

    /// Returns the current linear global preamp multiplier.
    pub fn preamp_gain(&self) -> VlcResult<f32> {
        let guard = self.lock_state()?;
        Ok(guard.f_gamp)
    }

    /// Returns whether two-pass filtering is currently enabled.
    pub fn two_pass(&self) -> VlcResult<bool> {
        let guard = self.lock_state()?;
        Ok(guard.b_2eqz)
    }

    /// Resets all channel/band IIR delay-line states to zero.
    pub fn reset_state(&self) -> VlcResult<()> {
        let mut guard = self.lock_state()?;
        guard.reset_history();
        Ok(())
    }

    /// Applies a named built-in preset (`PresetCallback`).
    pub fn set_preset(&self, preset_name: &str) -> VlcResult<()> {
        let preset = find_preset(preset_name).ok_or_else(|| {
            VlcError::NotFound(format!("equalizer preset '{preset_name}' not found"))
        })?;

        let bands_str = format_preset_bands(preset);
        self.set_preamp(preset.preamp)?;
        self.set_bands(&bands_str)?;
        Ok(())
    }

    /// Updates global preamp gain from a dB value (`PreampCallback`).
    pub fn set_preamp(&self, db: f32) -> VlcResult<()> {
        let preamp = preamp_db_to_gain(db);
        let mut guard = self.lock_state()?;
        guard.f_gamp = preamp;
        Ok(())
    }

    /// Updates per-band gains from a whitespace/delimiter-separated dB string (`BandsCallback`).
    pub fn set_bands(&self, bands_str: &str) -> VlcResult<()> {
        let parsed = parse_bands_gains(bands_str, self.i_band);
        let mut guard = self.lock_state()?;
        guard.f_amp.copy_from_slice(&parsed);
        Ok(())
    }

    /// Updates the two-pass filtering flag (`TwoPassCallback`).
    pub fn set_two_pass(&self, enabled: bool) -> VlcResult<()> {
        let mut guard = self.lock_state()?;
        guard.b_2eqz = enabled;
        Ok(())
    }

    /// Dispatches a runtime variable callback (`PresetCallback`, `PreampCallback`,
    /// `BandsCallback`, or `TwoPassCallback`) by VLC variable name.
    pub fn set_var(&self, name: &str, value: VlcValue) -> VlcResult<()> {
        match name {
            OPT_EQUALIZER_PRESET => match value {
                VlcValue::String(s) => self.set_preset(&s),
                _ => Err(VlcError::BadVar),
            },
            OPT_EQUALIZER_PREAMP => match value {
                VlcValue::Float(db) => self.set_preamp(db),
                _ => Err(VlcError::BadVar),
            },
            OPT_EQUALIZER_BANDS => match value {
                VlcValue::String(s) => self.set_bands(&s),
                _ => Err(VlcError::BadVar),
            },
            OPT_EQUALIZER_2PASS => match value {
                VlcValue::Bool(b) => self.set_two_pass(b),
                _ => Err(VlcError::BadVar),
            },
            _ => Err(VlcError::NoVar),
        }
    }

    /// Validates sample buffer bounds and channel count for filtering.
    fn validate_io(nb_samples: usize, channels: usize, in_len: usize, out_len: usize) -> VlcResult<usize> {
        if nb_samples == 0 {
            return Ok(0);
        }
        if channels == 0 || channels > AOUT_CHAN_MAX {
            return Err(VlcError::InvalidArg(format!(
                "invalid channel count {channels} (expected 1..={AOUT_CHAN_MAX})"
            )));
        }
        let total = nb_samples.checked_mul(channels).ok_or_else(|| {
            VlcError::InvalidArg("sample count * channel count overflow".to_string())
        })?;
        if in_len < total || out_len < total {
            return Err(VlcError::InvalidArg(format!(
                "buffer too small: need {total} samples, got in={in_len}, out={out_len}"
            )));
        }
        Ok(total)
    }

    /// Processes interleaved `f32` audio samples from `input` into `output` (`EqzFilter`).
    pub fn filter(
        &self,
        input: &[f32],
        output: &mut [f32],
        nb_samples: usize,
        channels: usize,
    ) -> VlcResult<()> {
        let total = Self::validate_io(nb_samples, channels, input.len(), output.len())?;
        if total == 0 {
            return Ok(());
        }

        let mut guard = self.lock_state()?;
        let band_count = self.i_band;
        for frame_idx in 0..nb_samples {
            let base = frame_idx * channels;
            for ch in 0..channels {
                let x = input[base + ch];
                output[base + ch] = filter_single_sample(
                    x,
                    ch,
                    band_count,
                    &self.f_alpha,
                    &self.f_beta,
                    &self.f_gamma,
                    &mut guard,
                );
            }
        }
        Ok(())
    }

    /// Processes interleaved `f32` audio samples in place (`EqzFilter` with `in == out`).
    pub fn filter_in_place(
        &self,
        samples: &mut [f32],
        nb_samples: usize,
        channels: usize,
    ) -> VlcResult<()> {
        let total = Self::validate_io(nb_samples, channels, samples.len(), samples.len())?;
        if total == 0 {
            return Ok(());
        }

        let mut guard = self.lock_state()?;
        let band_count = self.i_band;
        for frame_idx in 0..nb_samples {
            let base = frame_idx * channels;
            for ch in 0..channels {
                let x = samples[base + ch];
                samples[base + ch] = filter_single_sample(
                    x,
                    ch,
                    band_count,
                    &self.f_alpha,
                    &self.f_beta,
                    &self.f_gamma,
                    &mut guard,
                );
            }
        }
        Ok(())
    }

    /// Processes a native-endian `f32` `VlcFrame` in place (`DoWork`).
    pub fn do_work(&self, frame: &mut VlcFrame) -> VlcResult<()> {
        let nb_samples = frame.nb_samples as usize;
        let channels = self.fmt_in.nb_channels();
        if nb_samples == 0 {
            return Ok(());
        }
        if channels == 0 || channels > AOUT_CHAN_MAX {
            return Err(VlcError::InvalidArg(format!(
                "invalid channel count {channels} (expected 1..={AOUT_CHAN_MAX})"
            )));
        }
        let expected_bytes = nb_samples
            .checked_mul(channels)
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| VlcError::InvalidArg("frame byte size overflow".to_string()))?;

        if frame.data.len() < expected_bytes {
            return Err(VlcError::InvalidArg(format!(
                "frame data too short: need {expected_bytes} bytes, got {}",
                frame.data.len()
            )));
        }

        let mut guard = self.lock_state()?;
        let band_count = self.i_band;
        for frame_idx in 0..nb_samples {
            let sample_base = frame_idx * channels;
            for ch in 0..channels {
                let byte_idx = (sample_base + ch) * 4;
                let bytes = [
                    frame.data[byte_idx],
                    frame.data[byte_idx + 1],
                    frame.data[byte_idx + 2],
                    frame.data[byte_idx + 3],
                ];
                let x = f32::from_ne_bytes(bytes);
                let y = filter_single_sample(
                    x,
                    ch,
                    band_count,
                    &self.f_alpha,
                    &self.f_beta,
                    &self.f_gamma,
                    &mut guard,
                );
                let out_bytes = y.to_ne_bytes();
                frame.data[byte_idx..byte_idx + 4].copy_from_slice(&out_bytes);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_eqz_convert_db_and_preamp_bounds() {
        assert!((eqz_convert_db(0.0) - 0.0).abs() < 1e-6);
        assert!((eqz_convert_db(20.0) - 2.25).abs() < 1e-5);
        assert!((eqz_convert_db(35.0) - 2.25).abs() < 1e-5);
        assert!((eqz_convert_db(-20.0) - (-0.225)).abs() < 1e-5);
        assert!((eqz_convert_db(-50.0) - (-0.225)).abs() < 1e-5);

        assert!((preamp_db_to_gain(0.0) - 1.0).abs() < 1e-6);
        assert!((preamp_db_to_gain(-25.0) - 0.1).abs() < 1e-6);
        assert!((preamp_db_to_gain(20.0) - 10.0).abs() < 1e-6);
        assert!((preamp_db_to_gain(25.0) - 10.0).abs() < 1e-6);
    }

    #[test]
    fn test_eqz_coeffs_tables_and_nyquist_cutoff() {
        let cfg_vlc = eqz_coeffs(44_100, 1.0, true);
        assert_eq!(cfg_vlc.band_count, EQZ_BANDS_MAX);
        assert_eq!(cfg_vlc.band[0].frequency, 60.0);
        assert!(cfg_vlc.band[0].alpha > 0.0);
        assert!(cfg_vlc.band[9].alpha > 0.0);

        // At 8000 Hz sample rate (Nyquist = 4000 Hz), ISO bands 8000 Hz and 16000 Hz are zeroed.
        let cfg_iso_8k = eqz_coeffs(8_000, 1.0, false);
        assert_eq!(cfg_iso_8k.band[7].frequency, 4000.0);
        assert!(cfg_iso_8k.band[7].alpha > 0.0);
        assert_eq!(cfg_iso_8k.band[8].frequency, 8000.0);
        assert_eq!(cfg_iso_8k.band[8].alpha, 0.0);
        assert_eq!(cfg_iso_8k.band[8].beta, 0.0);
        assert_eq!(cfg_iso_8k.band[8].gamma, 0.0);
        assert_eq!(cfg_iso_8k.band[9].alpha, 0.0);
    }

    #[test]
    fn test_bands_parsing_and_preset_lookup() {
        let amps = parse_bands_gains("0 20 -20 0", EQZ_BANDS_MAX);
        assert_eq!(amps.len(), EQZ_BANDS_MAX);
        assert!((amps[0] - 0.0).abs() < 1e-6);
        assert!((amps[1] - 2.25).abs() < 1e-5);
        assert!((amps[2] - (-0.225)).abs() < 1e-5);
        for &tail in &amps[3..] {
            assert!((tail - 0.0).abs() < 1e-6);
        }

        let rock = find_preset("RoCk").expect("rock preset should match case-insensitively");
        let rock_str = format_preset_bands(rock);
        let parsed_rock = parse_bands_gains(&rock_str, EQZ_BANDS_MAX);
        assert!((parsed_rock[0] - eqz_convert_db(8.0)).abs() < 1e-5);
        assert!((parsed_rock[3] - eqz_convert_db(-8.0)).abs() < 1e-5);
        assert!(find_preset("does-not-exist").is_none());
    }

    #[test]
    fn test_filter_flat_unity_twopass_and_frame_work() {
        let opts = EqualizerOptions {
            preset: None,
            bands: Some("0 0 0 0 0 0 0 0 0 0".to_string()),
            two_pass: false,
            vlc_freqs: true,
            preamp_db: 0.0,
        };
        let eq = EqualizerFilter::open(AudioFormat::new(48_000, 2), &opts)
            .expect("equalizer should open");
        assert_eq!(eq.fmt_out.format, VLC_CODEC_FL32);

        let input = [0.5_f32, -0.5, 1.0, -1.0];
        let mut out_1p = [0.0_f32; 4];
        eq.filter(&input, &mut out_1p, 2, 2).expect("1-pass filter");
        for (i, &v) in out_1p.iter().enumerate() {
            assert!((v - input[i] * EQZ_IN_FACTOR).abs() < 1e-6);
        }

        eq.reset_state().expect("reset state");
        eq.set_var(OPT_EQUALIZER_2PASS, VlcValue::Bool(true))
            .expect("enable 2pass");
        let mut raw_bytes = Vec::with_capacity(input.len() * 4);
        for &s in &input {
            raw_bytes.extend_from_slice(&s.to_ne_bytes());
        }
        let mut frame = VlcFrame::new(raw_bytes);
        frame.nb_samples = 2;
        eq.do_work(&mut frame).expect("2-pass frame filter");
        for (i, chunk) in frame.data.chunks_exact(4).enumerate() {
            let sample = f32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            assert!((sample - input[i] * EQZ_IN_FACTOR * EQZ_IN_FACTOR).abs() < 1e-6);
        }
    }

    #[test]
    fn test_band_boost_and_error_handling() {
        let eq = EqualizerFilter::open(AudioFormat::new(44_100, 1), &EqualizerOptions::default())
            .expect("default equalizer should open");
        eq.set_var(OPT_EQUALIZER_PREAMP, VlcValue::Float(0.0))
            .expect("set preamp");
        eq.set_var(
            OPT_EQUALIZER_BANDS,
            VlcValue::String("0 0 0 0 20 0 0 0 0 0".to_string()),
        )
        .expect("set boosted 1kHz band");

        let mut buf = [0.0_f32; 32];
        buf[0] = 1.0;
        eq.filter_in_place(&mut buf, 32, 1)
            .expect("impulse response");
        // Impulse at sample 0 is scaled by EQZ_IN_FACTOR; subsequent samples show IIR ringing.
        assert!(buf[1].abs() > 0.0);

        assert_eq!(
            eq.set_var(OPT_EQUALIZER_2PASS, VlcValue::Int(1)),
            Err(VlcError::BadVar)
        );
        assert_eq!(
            eq.set_var("nonexistent-var", VlcValue::Bool(true)),
            Err(VlcError::NoVar)
        );
        assert!(matches!(
            EqualizerFilter::open(
                AudioFormat::new(44_100, (AOUT_CHAN_MAX + 1) as u8),
                &EqualizerOptions::default()
            ),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
