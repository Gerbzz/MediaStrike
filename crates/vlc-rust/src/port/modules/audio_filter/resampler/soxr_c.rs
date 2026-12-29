//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/resampler/soxr.c`.
//!
//! Resampler and sample-rate/format converter modeled after The SoX Resampler
//! (`libsoxr`) module in VLC.
//!
//! # Upstream Provenance
//! - Source: `modules/audio_filter/resampler/soxr.c` (~449 LOC)
//! - Copyright (C) 2015 VLC authors, VideoLAN and VideoLabs
//! - Authors: Thomas Guillem <thomas@gllm.fr>
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later; compatible with GPL-2.0-or-later)

use crate::prelude::*;
use std::f64::consts::PI;

/// Option label for resampling quality (`SOXR_QUALITY_TEXT`).
pub const SOXR_QUALITY_TEXT: &str = "Resampling quality";

/// Option long description (`SOXR_QUALITY_LONGTEXT`).
pub const SOXR_QUALITY_LONGTEXT: &str = "Resampling quality, from worst to best";

/// Maximum quality index (`MAX_SOXR_QUALITY`).
pub const MAX_SOXR_QUALITY: usize = 4;

/// Default quality index passed to `add_integer("soxr-resampler-quality", 2, ...)`.
pub const DEFAULT_SOXR_QUALITY: usize = 2;

/// VLC integer option indices (`soxr_resampler_quality_vlclist`).
pub const SOXR_RESAMPLER_QUALITY_VLCLIST: [i64; 5] = [0, 1, 2, 3, 4];

/// VLC option labels (`soxr_resampler_quality_vlctext`).
pub const SOXR_RESAMPLER_QUALITY_VLCTEXT: [&str; 5] = [
    "Quick cubic interpolation",
    "Low 16-bit with larger roll-off",
    "Medium 16-bit with medium roll-off",
    "High quality",
    "Very high quality",
];

/// Quality presets mapped from `soxr_resampler_quality_list`.
pub const SOXR_RESAMPLER_QUALITY_LIST: [SoxrQuality; 5] = [
    SoxrQuality::Qq,
    SoxrQuality::Lq,
    SoxrQuality::Mq,
    SoxrQuality::Hq,
    SoxrQuality::Vhq,
];

/// Flag enabling variable-rate resampling (`SOXR_VR`).
pub const SOXR_VR: u32 = 0x20;

/// 64-bit IEEE float native-endian PCM (`VLC_CODEC_FL64`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL64: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");
/// 64-bit IEEE float native-endian PCM (`VLC_CODEC_FL64`).
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_FL64: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");

/// 32-bit IEEE float native-endian PCM (`VLC_CODEC_FL32`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
/// 32-bit IEEE float native-endian PCM (`VLC_CODEC_FL32`).
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");

/// Signed 32-bit native-endian PCM (`VLC_CODEC_S32N`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
/// Signed 32-bit native-endian PCM (`VLC_CODEC_S32N`).
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S32N: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");

/// Signed 16-bit native-endian PCM (`VLC_CODEC_S16N`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
/// Signed 16-bit native-endian PCM (`VLC_CODEC_S16N`).
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");

/// Resampling quality recipe (`SOXR_QQ` .. `SOXR_VHQ`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum SoxrQuality {
    /// Quick cubic interpolation (`SOXR_QQ`).
    Qq = 0,
    /// Low 16-bit quality with larger roll-off (`SOXR_LQ`).
    Lq = 1,
    /// Medium 16-bit quality with medium roll-off (`SOXR_MQ`).
    Mq = 2,
    /// High quality (`SOXR_HQ`).
    Hq = 3,
    /// Very high quality (`SOXR_VHQ`).
    Vhq = 4,
}

impl SoxrQuality {
    /// Clamps an arbitrary integer quality setting to `0..=MAX_SOXR_QUALITY`.
    pub fn from_vlc_index(idx: i64) -> (Self, usize) {
        let clamped = idx.clamp(0, MAX_SOXR_QUALITY as i64) as usize;
        (SOXR_RESAMPLER_QUALITY_LIST[clamped], clamped)
    }
}

/// Interleaved sample data type supported by the SoXR module (`soxr_datatype_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SoxrDatatype {
    /// Interleaved 64-bit float (`SOXR_FLOAT64_I`).
    Float64I,
    /// Interleaved 32-bit float (`SOXR_FLOAT32_I`).
    Float32I,
    /// Interleaved signed 32-bit integer (`SOXR_INT32_I`).
    Int32I,
    /// Interleaved signed 16-bit integer (`SOXR_INT16_I`).
    Int16I,
}

impl SoxrDatatype {
    /// Size in bytes of a single sample of this datatype.
    pub const fn bytes_per_sample(self) -> usize {
        match self {
            Self::Float64I => 8,
            Self::Float32I => 4,
            Self::Int32I => 4,
            Self::Int16I => 2,
        }
    }
}

/// I/O sample format specification (`soxr_io_spec_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SoxrIoSpec {
    pub itype: SoxrDatatype,
    pub otype: SoxrDatatype,
}

impl SoxrIoSpec {
    /// Creates an I/O specification matching `soxr_io_spec(itype, otype)`.
    pub const fn new(itype: SoxrDatatype, otype: SoxrDatatype) -> Self {
        Self { itype, otype }
    }
}

/// Quality specification (`soxr_quality_spec_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SoxrQualitySpec {
    pub recipe: SoxrQuality,
    pub flags: u32,
}

impl SoxrQualitySpec {
    /// Creates a quality specification matching `soxr_quality_spec(recipe, flags)`.
    pub const fn new(recipe: SoxrQuality, flags: u32) -> Self {
        Self { recipe, flags }
    }

    /// Returns `true` if variable-rate resampling (`SOXR_VR`) is enabled.
    pub const fn is_variable_rate(self) -> bool {
        (self.flags & SOXR_VR) != 0
    }
}

/// Audio stream format descriptor corresponding to VLC's `audio_format_t` subset
/// used by `soxr.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SoxrAudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u16,
    pub bytes_per_frame: usize,
}

impl SoxrAudioFormat {
    /// Builds an audio format descriptor, deriving `bytes_per_frame` from the
    /// codec sample width and channel count when the format is supported.
    pub fn new(format: VlcFourcc, rate: u32, channels: u16) -> VlcResult<Self> {
        let dtype = soxr_get_format(format).ok_or_else(|| {
            VlcError::Unsupported(format!("unsupported SoXR audio format {format}"))
        })?;
        Ok(Self {
            format,
            rate,
            channels,
            bytes_per_frame: dtype.bytes_per_sample() * (channels as usize),
        })
    }
}

/// Active filter operations table (`filter_ops` vs `fixed_filter_ops`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SoxrFilterOpsMode {
    /// Variable-ratio audio resampler (`Resample`).
    VariableRatio,
    /// Fixed-ratio audio converter (`FixedResample`).
    FixedRatio,
}

/// Identifies which internal `SoxrInstance` was used most recently (`last_soxr`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum ActiveEngine {
    Fixed,
    Variable,
}

/// Maps a VLC audio FourCC to a `SoxrDatatype` (`SoXR_GetFormat`).
pub fn soxr_get_format(format: VlcFourcc) -> Option<SoxrDatatype> {
    if format == VLC_CODEC_FL64 {
        Some(SoxrDatatype::Float64I)
    } else if format == VLC_CODEC_FL32 {
        Some(SoxrDatatype::Float32I)
    } else if format == VLC_CODEC_S32N {
        Some(SoxrDatatype::Int32I)
    } else if format == VLC_CODEC_S16N {
        Some(SoxrDatatype::Int16I)
    } else {
        None
    }
}

/// Estimates output frame capacity for a given input frame count and ratio
/// (`SoXR_GetOutLen`).
///
/// Mirrors `lrint((i_ilen + 2) * f_ratio * 11. / 10.)`.
pub fn soxr_get_out_len(ilen: usize, ratio: f64) -> usize {
    if !ratio.is_finite() || ratio <= 0.0 {
        return 0;
    }
    let val = ((ilen as f64) + 2.0) * ratio * 11.0 / 10.0;
    if !val.is_finite() || val <= 0.0 {
        0
    } else {
        val.round_ties_even() as usize
    }
}

/// Converts a sample count and sample rate to `VlcTick` (`vlc_tick_from_samples`).
pub fn vlc_tick_from_samples(samples: usize, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    let ticks = (samples as i128) * (CLOCK_FREQ as i128) / (rate as i128);
    ticks.clamp(i64::MIN as i128, i64::MAX as i128) as VlcTick
}

/// Pure-Rust resampling engine modeling `soxr_t`.
#[derive(Debug, Clone)]
pub struct SoxrInstance {
    io_spec: SoxrIoSpec,
    q_spec: SoxrQualitySpec,
    channels: usize,
    /// Input-to-output step ratio (`input_rate / output_rate = 1.0 / f_ratio`).
    io_ratio: f64,
    target_io_ratio: f64,
    slew_remaining: usize,
    half_taps: usize,
    /// Interleaved sample history with `half_taps` leading zero frames.
    history: Vec<f64>,
    /// Current fractional frame cursor inside `history`.
    phase: f64,
}

impl SoxrInstance {
    /// Creates a new `SoxrInstance` (`soxr_create`).
    ///
    /// `input_rate` and `output_rate` match `soxr_create(input_rate, output_rate, ...)`
    /// (in `soxr.c`: `input_rate = 1.0`, `output_rate = f_ratio`).
    pub fn create(
        input_rate: f64,
        output_rate: f64,
        channels: usize,
        io_spec: SoxrIoSpec,
        q_spec: SoxrQualitySpec,
    ) -> VlcResult<Self> {
        if channels == 0 {
            return Err(VlcError::InvalidArg("channel count must be > 0".into()));
        }
        if !input_rate.is_finite()
            || !output_rate.is_finite()
            || input_rate <= 0.0
            || output_rate <= 0.0
        {
            return Err(VlcError::InvalidArg(
                "input_rate and output_rate must be finite and > 0".into(),
            ));
        }

        let half_taps = match q_spec.recipe {
            SoxrQuality::Qq => 2,
            SoxrQuality::Lq => 4,
            SoxrQuality::Mq => 8,
            SoxrQuality::Hq => 12,
            SoxrQuality::Vhq => 16,
        };
        let io_ratio = input_rate / output_rate;
        let mut instance = Self {
            io_spec,
            q_spec,
            channels,
            io_ratio,
            target_io_ratio: io_ratio,
            slew_remaining: 0,
            half_taps,
            history: Vec::new(),
            phase: half_taps as f64,
        };
        instance.clear();
        Ok(instance)
    }

    /// Returns the engine identifier string (`soxr_engine`).
    pub const fn engine_name(&self) -> &'static str {
        if self.q_spec.is_variable_rate() {
            "vr-sinc"
        } else {
            match self.q_spec.recipe {
                SoxrQuality::Qq => "cubic",
                SoxrQuality::Lq => "sinc-lq",
                SoxrQuality::Mq => "sinc-mq",
                SoxrQuality::Hq => "sinc-hq",
                SoxrQuality::Vhq => "sinc-vhq",
            }
        }
    }

    /// Dynamically updates the input-to-output ratio (`soxr_set_io_ratio`).
    ///
    /// Note: `io_ratio` is `input_rate / output_rate` (`1.0 / f_ratio`), matching
    /// `libsoxr`'s `soxr_set_io_ratio(vr_soxr, 1 / f_ratio, slew_len)`.
    pub fn set_io_ratio(&mut self, io_ratio: f64, slew_len: usize) -> VlcResult<()> {
        if !io_ratio.is_finite() || io_ratio <= 0.0 {
            return Err(VlcError::InvalidArg("io_ratio must be finite and > 0".into()));
        }
        if slew_len == 0 {
            self.io_ratio = io_ratio;
            self.target_io_ratio = io_ratio;
            self.slew_remaining = 0;
        } else {
            self.target_io_ratio = io_ratio;
            self.slew_remaining = slew_len;
        }
        Ok(())
    }

    /// Resets the filter delay lines (`soxr_clear`) while preserving configuration.
    pub fn clear(&mut self) {
        self.history.clear();
        self.history.resize(self.half_taps * self.channels, 0.0);
        self.phase = self.half_taps as f64;
    }

    /// Processes interleaved input frames or drains buffered tail when `input` is `None`
    /// (`soxr_process`).
    ///
    /// Returns `(idone, odone)` — the number of input frames consumed and output
    /// frames written into `output`.
    pub fn process(
        &mut self,
        input: Option<&[u8]>,
        ilen: usize,
        output: &mut [u8],
        olen: usize,
    ) -> VlcResult<(usize, usize)> {
        let in_frame_bytes = self.io_spec.itype.bytes_per_sample() * self.channels;
        let out_frame_bytes = self.io_spec.otype.bytes_per_sample() * self.channels;

        let idone = match input {
            Some(buf) => {
                let avail_frames = buf.len() / in_frame_bytes;
                let frames = ilen.min(avail_frames);
                let sample_count = frames * self.channels;
                self.history.reserve(sample_count);
                for idx in 0..sample_count {
                    let offset = idx * self.io_spec.itype.bytes_per_sample();
                    let sample = decode_sample(self.io_spec.itype, &buf[offset..]);
                    self.history.push(sample);
                }
                frames
            }
            None => 0,
        };

        let draining = input.is_none();
        let max_out = olen.min(output.len() / out_frame_bytes);
        let orig_frames = self.history.len() / self.channels;

        if draining {
            // Pad zero tail so lookahead taps stay in bounds during drain.
            self.history
                .resize((orig_frames + self.half_taps) * self.channels, 0.0);
        }

        let total_frames = self.history.len() / self.channels;
        let mut odone = 0usize;

        while odone < max_out {
            let center = self.phase.floor() as isize;
            if draining {
                if center >= orig_frames as isize {
                    break;
                }
            } else if center + (self.half_taps as isize) >= total_frames as isize {
                break;
            }

            let frac = self.phase - (center as f64);
            let out_base = odone * self.channels;

            for ch in 0..self.channels {
                let val = if self.q_spec.recipe == SoxrQuality::Qq {
                    self.eval_cubic(center, frac, ch)
                } else {
                    self.eval_sinc(center, frac, ch)
                };
                let byte_offset = (out_base + ch) * self.io_spec.otype.bytes_per_sample();
                encode_sample(self.io_spec.otype, val, &mut output[byte_offset..]);
            }

            odone += 1;
            self.advance_phase();
        }

        if !draining {
            // Drop frames strictly older than (floor(phase) - half_taps) to bound memory.
            let drop_frames = (self.phase.floor() as usize).saturating_sub(self.half_taps);
            if drop_frames > 0 && drop_frames <= total_frames {
                self.history.drain(0..(drop_frames * self.channels));
                self.phase -= drop_frames as f64;
            }
        }

        Ok((idone, odone))
    }

    fn advance_phase(&mut self) {
        if self.slew_remaining > 0 {
            let step = (self.target_io_ratio - self.io_ratio) / (self.slew_remaining as f64);
            self.io_ratio += step;
            self.slew_remaining -= 1;
        }
        self.phase += self.io_ratio;
    }

    fn sample_at(&self, frame: isize, ch: usize) -> f64 {
        let total_frames = (self.history.len() / self.channels) as isize;
        if frame < 0 || frame >= total_frames {
            0.0
        } else {
            self.history[(frame as usize) * self.channels + ch]
        }
    }

    /// 4-point Catmull-Rom cubic interpolation (`SOXR_QQ`).
    fn eval_cubic(&self, center: isize, frac: f64, ch: usize) -> f64 {
        let y0 = self.sample_at(center - 1, ch);
        let y1 = self.sample_at(center, ch);
        let y2 = self.sample_at(center + 1, ch);
        let y3 = self.sample_at(center + 2, ch);

        let a0 = -0.5 * y0 + 1.5 * y1 - 1.5 * y2 + 0.5 * y3;
        let a1 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let a2 = -0.5 * y0 + 0.5 * y2;
        let a3 = y1;

        ((a0 * frac + a1) * frac + a2) * frac + a3
    }

    /// Blackman-Harris windowed-sinc interpolation with anti-aliasing cutoff.
    fn eval_sinc(&self, center: isize, frac: f64, ch: usize) -> f64 {
        let half = self.half_taps as isize;
        let fc = if self.io_ratio > 1.0 {
            (1.0 / self.io_ratio) * 0.90
        } else {
            0.95
        };

        let mut acc = 0.0;
        let mut weight_sum = 0.0;
        let n = (2 * self.half_taps) as f64;

        for k in (-half + 1)..=half {
            let x = (k as f64) - frac;
            let sinc_arg = fc * x;
            let sinc = if sinc_arg.abs() < 1e-12 {
                1.0
            } else {
                let px = PI * sinc_arg;
                px.sin() / px
            };

            let w_pos = (x + (self.half_taps as f64)) / n;
            let w = if (0.0..=1.0).contains(&w_pos) {
                let a = 2.0 * PI * w_pos;
                0.35875 - 0.48829 * a.cos() + 0.14128 * (2.0 * a).cos() - 0.01168 * (3.0 * a).cos()
            } else {
                0.0
            };

            let coeff = fc * sinc * w;
            acc += self.sample_at(center + k, ch) * coeff;
            weight_sum += coeff;
        }

        if weight_sum.abs() > 1e-12 {
            acc / weight_sum
        } else {
            self.sample_at(center, ch)
        }
    }
}

fn decode_sample(dtype: SoxrDatatype, bytes: &[u8]) -> f64 {
    match dtype {
        SoxrDatatype::Float64I => f64::from_ne_bytes(bytes[..8].try_into().unwrap_or([0; 8])),
        SoxrDatatype::Float32I => {
            f32::from_ne_bytes(bytes[..4].try_into().unwrap_or([0; 4])) as f64
        }
        SoxrDatatype::Int32I => {
            (i32::from_ne_bytes(bytes[..4].try_into().unwrap_or([0; 4])) as f64) / 2_147_483_648.0
        }
        SoxrDatatype::Int16I => {
            (i16::from_ne_bytes(bytes[..2].try_into().unwrap_or([0; 2])) as f64) / 32_768.0
        }
    }
}

fn encode_sample(dtype: SoxrDatatype, val: f64, out: &mut [u8]) {
    let clean = if val.is_finite() { val } else { 0.0 };
    match dtype {
        SoxrDatatype::Float64I => out[..8].copy_from_slice(&clean.to_ne_bytes()),
        SoxrDatatype::Float32I => out[..4].copy_from_slice(&(clean as f32).to_ne_bytes()),
        SoxrDatatype::Int32I => {
            let scaled = (clean * 2_147_483_648.0)
                .round_ties_even()
                .clamp(-2_147_483_648.0, 2_147_483_647.0) as i32;
            out[..4].copy_from_slice(&scaled.to_ne_bytes());
        }
        SoxrDatatype::Int16I => {
            let scaled = (clean * 32_768.0)
                .round_ties_even()
                .clamp(-32_768.0, 32_767.0) as i16;
            out[..2].copy_from_slice(&scaled.to_ne_bytes());
        }
    }
}

/// VLC SoXR filter instance combining `filter_t` and `filter_sys_t`.
#[derive(Debug, Clone)]
pub struct SoxrFilter {
    pub fmt_in: SoxrAudioFormat,
    pub fmt_out: SoxrAudioFormat,
    ops_mode: SoxrFilterOpsMode,
    soxr: SoxrInstance,
    vr_soxr: Option<SoxrInstance>,
    last_soxr: Option<ActiveEngine>,
    f_fixed_ratio: f64,
    i_last_olen: usize,
    i_next_pts: VlcTick,
    quality_index: usize,
}

impl SoxrFilter {
    /// Opens an audio converter (`OpenConverter` -> `Open(..., false)`).
    ///
    /// Rejects configurations where input and output sample rates are equal,
    /// mirroring VLC's preference for `converter/format.c` in that case.
    pub fn open_converter(
        fmt_in: SoxrAudioFormat,
        fmt_out: SoxrAudioFormat,
        quality: i64,
    ) -> VlcResult<Self> {
        if fmt_in.rate == fmt_out.rate {
            return Err(VlcError::Generic(
                "SoXR converter requires differing input and output sample rates".into(),
            ));
        }
        Self::open_internal(fmt_in, fmt_out, quality, false)
    }

    /// Opens a variable-ratio audio resampler (`OpenResampler` -> `Open(..., true)`).
    ///
    /// Rejects format conversions (`fmt_in.format != fmt_out.format`).
    pub fn open_resampler(
        fmt_in: SoxrAudioFormat,
        fmt_out: SoxrAudioFormat,
        quality: i64,
    ) -> VlcResult<Self> {
        if fmt_in.format != fmt_out.format {
            return Err(VlcError::Generic(
                "SoXR resampler does not convert sample formats".into(),
            ));
        }
        Self::open_internal(fmt_in, fmt_out, quality, true)
    }

    fn open_internal(
        fmt_in: SoxrAudioFormat,
        fmt_out: SoxrAudioFormat,
        quality: i64,
        change_ratio: bool,
    ) -> VlcResult<Self> {
        // Cannot remix
        if fmt_in.channels != fmt_out.channels || fmt_in.channels == 0 {
            return Err(VlcError::Generic(
                "SoXR cannot remix channel counts".into(),
            ));
        }
        if fmt_in.rate == 0 || fmt_out.rate == 0 {
            return Err(VlcError::InvalidArg("sample rates must be > 0".into()));
        }

        let itype = soxr_get_format(fmt_in.format)
            .ok_or_else(|| VlcError::Generic("unsupported SoXR input format".into()))?;
        let otype = soxr_get_format(fmt_out.format)
            .ok_or_else(|| VlcError::Generic("unsupported SoXR output format".into()))?;

        let (recipe, quality_index) = SoxrQuality::from_vlc_index(quality);
        let channels = fmt_in.channels as usize;
        let f_ratio = (fmt_out.rate as f64) / (fmt_in.rate as f64);

        let io_spec = SoxrIoSpec::new(itype, otype);
        let q_spec = SoxrQualitySpec::new(recipe, 0);
        let soxr = SoxrInstance::create(1.0, f_ratio, channels, io_spec, q_spec)?;

        // Create a 'variable-rate' SoXR if needed: slower than the fixed one,
        // used only when the input rate is changing (to catch up a delay).
        let vr_soxr = if change_ratio {
            let vr_spec = SoxrQualitySpec::new(SoxrQuality::Lq, SOXR_VR);
            let mut vr = SoxrInstance::create(1.0, f_ratio, channels, io_spec, vr_spec)?;
            vr.set_io_ratio(1.0 / f_ratio, 0)?;
            Some(vr)
        } else {
            None
        };

        Ok(Self {
            fmt_in,
            fmt_out,
            ops_mode: if change_ratio {
                SoxrFilterOpsMode::VariableRatio
            } else {
                SoxrFilterOpsMode::FixedRatio
            },
            soxr,
            vr_soxr,
            last_soxr: None,
            f_fixed_ratio: f_ratio,
            i_last_olen: 0,
            i_next_pts: VLC_TICK_INVALID,
            quality_index,
        })
    }

    /// Returns the active filter operations mode (`filter_ops` or `fixed_filter_ops`).
    pub const fn ops_mode(&self) -> SoxrFilterOpsMode {
        self.ops_mode
    }

    /// Returns the fixed ratio computed at `Open`.
    pub const fn fixed_ratio(&self) -> f64 {
        self.f_fixed_ratio
    }

    /// Returns the predicted next PTS tracked for `Drain`.
    pub const fn next_pts(&self) -> VlcTick {
        self.i_next_pts
    }

    /// Returns the clamped VLC quality index (`0..=4`).
    pub const fn quality_index(&self) -> usize {
        self.quality_index
    }

    /// Returns the fixed engine name (`soxr_engine`).
    pub const fn fixed_engine_name(&self) -> &'static str {
        self.soxr.engine_name()
    }

    /// Dispatches through the active `filter_ops` callback (`Resample` or `FixedResample`).
    pub fn filter_audio(&mut self, input: VlcFrame) -> Option<VlcFrame> {
        match self.ops_mode {
            SoxrFilterOpsMode::VariableRatio => self.resample(input),
            SoxrFilterOpsMode::FixedRatio => self.fixed_resample(input),
        }
    }

    /// Variable-ratio resampler (`Resample`).
    pub fn resample(&mut self, input: VlcFrame) -> Option<VlcFrame> {
        debug_assert!(self.vr_soxr.is_some());
        if self.vr_soxr.is_none() || self.fmt_in.rate == 0 {
            return None;
        }

        let i_pts = input.pts;
        let f_ratio = (self.fmt_out.rate as f64) / (self.fmt_in.rate as f64);
        let i_olen = soxr_get_out_len(
            input.nb_samples as usize,
            f_ratio.max(self.f_fixed_ratio),
        );

        let mut pending_in = Some(input);
        let mut p_out: Option<VlcFrame> = None;

        let target: Option<ActiveEngine> = if f_ratio != self.f_fixed_ratio {
            if let Some(vr) = self.vr_soxr.as_mut() {
                if vr.set_io_ratio(1.0 / f_ratio, 0).is_err() {
                    return None;
                }
            }
            Some(ActiveEngine::Variable)
        } else if f_ratio == (1.0_f32 as f64) {
            p_out = pending_in.take();
            None
        } else {
            Some(ActiveEngine::Fixed)
        };

        // If the new soxr is different than the last one, flush the previous engine.
        let mut p_flushed_out: Option<VlcFrame> = None;
        if let Some(last) = self.last_soxr {
            if target != Some(last) && self.i_last_olen > 0 {
                p_flushed_out = self.run_soxr(last, None, self.i_last_olen);
            }
        }

        if let Some(engine) = target {
            debug_assert!(p_out.is_none());
            p_out = self.run_soxr(engine, pending_in.take(), i_olen);
        }

        let mut result = match (p_flushed_out, p_out) {
            (Some(mut flushed), Some(out)) => {
                flushed.data.extend_from_slice(&out.data);
                flushed.nb_samples = flushed.nb_samples.saturating_add(out.nb_samples);
                flushed.length = flushed.length.saturating_add(out.length);
                Some(flushed)
            }
            (Some(flushed), None) => Some(flushed),
            (None, Some(out)) => Some(out),
            (None, None) => None,
        };

        if let Some(ref mut out) = result {
            out.pts = i_pts;
        }
        result
    }

    /// Fixed-ratio audio converter (`FixedResample`).
    pub fn fixed_resample(&mut self, input: VlcFrame) -> Option<VlcFrame> {
        debug_assert!(self.vr_soxr.is_none());
        if self.vr_soxr.is_some() {
            return None;
        }

        let i_pts = input.pts;
        let i_olen = soxr_get_out_len(input.nb_samples as usize, self.f_fixed_ratio);
        let mut out = self.run_soxr(ActiveEngine::Fixed, Some(input), i_olen)?;
        out.pts = i_pts;
        Some(out)
    }

    /// Drains buffered samples from the last active resampler (`Drain`).
    pub fn drain(&mut self) -> Option<VlcFrame> {
        if let Some(last) = self.last_soxr {
            if self.i_last_olen > 0 {
                let mut out = self.run_soxr(last, None, self.i_last_olen)?;
                out.pts = self.i_next_pts;
                return Some(out);
            }
        }
        None
    }

    /// Flushes internal delay lines and invalidates `i_next_pts` (`Flush`).
    pub fn flush(&mut self) {
        if let Some(last) = self.last_soxr.take() {
            match last {
                ActiveEngine::Fixed => self.soxr.clear(),
                ActiveEngine::Variable => {
                    if let Some(vr) = self.vr_soxr.as_mut() {
                        vr.clear();
                    }
                }
            }
            self.i_last_olen = 0;
        }
        self.i_next_pts = VLC_TICK_INVALID;
    }

    /// Releases filter resources (`Close`).
    pub fn close(self) {
        drop(self);
    }

    /// Core resampling / draining step (`SoXR_Resample`).
    fn run_soxr(
        &mut self,
        engine: ActiveEngine,
        p_in: Option<VlcFrame>,
        mut i_olen: usize,
    ) -> Option<VlcFrame> {
        let i_oframesize = self.fmt_out.bytes_per_frame;
        let i_iframesize = self.fmt_in.bytes_per_frame;
        if i_oframesize == 0 || i_iframesize == 0 {
            return None;
        }

        let i_ilen = match p_in.as_ref() {
            Some(frame) => (frame.nb_samples as usize).min(frame.data.len() / i_iframesize),
            None => 0,
        };

        if i_ilen >= i_olen {
            i_olen = i_ilen;
        }

        let out_bytes = i_olen.checked_mul(i_oframesize)?;
        let mut out_buf = vec![0u8; out_bytes];

        let process_result = {
            let soxr = match engine {
                ActiveEngine::Fixed => &mut self.soxr,
                ActiveEngine::Variable => self.vr_soxr.as_mut()?,
            };
            let in_slice = p_in.as_ref().map(|f| f.data.as_slice());
            soxr.process(in_slice, i_ilen, &mut out_buf, i_olen)
        };

        let (_i_idone, i_odone) = match process_result {
            Ok(counts) => counts,
            Err(_) => return None,
        };

        out_buf.truncate(i_odone * i_oframesize);
        let mut p_out = VlcFrame::new(out_buf);
        p_out.nb_samples = u32::try_from(i_odone).unwrap_or(u32::MAX);
        p_out.length = vlc_tick_from_samples(i_odone, self.fmt_out.rate);

        if let Some(ref in_frame) = p_in {
            self.i_next_pts = in_frame.pts.saturating_add(p_out.length);
            self.i_last_olen = i_olen;
            self.last_soxr = Some(engine);
        } else {
            match engine {
                ActiveEngine::Fixed => self.soxr.clear(),
                ActiveEngine::Variable => {
                    if let Some(vr) = self.vr_soxr.as_mut() {
                        vr.clear();
                    }
                }
            }
            self.i_last_olen = 0;
            self.last_soxr = None;
        }

        // SoXR can keep all input frames to fill its filter: never return an empty block.
        if i_odone == 0 {
            return None;
        }

        Some(p_out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_s16_dc_frame(channels: u16, frames: usize, value: i16, pts: VlcTick) -> VlcFrame {
        let mut data = Vec::with_capacity(frames * (channels as usize) * 2);
        let sample_bytes = value.to_ne_bytes();
        for _ in 0..(frames * (channels as usize)) {
            data.extend_from_slice(&sample_bytes);
        }
        let mut frame = VlcFrame::new(data);
        frame.nb_samples = frames as u32;
        frame.pts = pts;
        frame
    }

    fn make_f32_frame(channels: u16, frames: usize, value: f32, pts: VlcTick) -> VlcFrame {
        let mut data = Vec::with_capacity(frames * (channels as usize) * 4);
        let sample_bytes = value.to_ne_bytes();
        for _ in 0..(frames * (channels as usize)) {
            data.extend_from_slice(&sample_bytes);
        }
        let mut frame = VlcFrame::new(data);
        frame.nb_samples = frames as u32;
        frame.pts = pts;
        frame
    }

    #[test]
    fn format_mapping_quality_clamping_and_out_len() {
        assert_eq!(soxr_get_format(VLC_CODEC_FL64), Some(SoxrDatatype::Float64I));
        assert_eq!(soxr_get_format(VLC_CODEC_FL32), Some(SoxrDatatype::Float32I));
        assert_eq!(soxr_get_format(VLC_CODEC_S32N), Some(SoxrDatatype::Int32I));
        assert_eq!(soxr_get_format(VLC_CODEC_S16N), Some(SoxrDatatype::Int16I));
        assert_eq!(
            soxr_get_format(VlcFourcc::from_bytes(*b"mp4a")),
            None
        );

        assert_eq!(SoxrQuality::from_vlc_index(-5), (SoxrQuality::Qq, 0));
        assert_eq!(SoxrQuality::from_vlc_index(2), (SoxrQuality::Mq, 2));
        assert_eq!(SoxrQuality::from_vlc_index(99), (SoxrQuality::Vhq, 4));

        // (100 + 2) * 2.0 * 1.1 = 224.4 -> 224
        assert_eq!(soxr_get_out_len(100, 2.0), 224);
        assert_eq!(soxr_get_out_len(100, 0.0), 0);
    }

    #[test]
    fn open_validation_rules() {
        let fl32_48k = SoxrAudioFormat::new(VLC_CODEC_FL32, 48_000, 2).unwrap();
        let s16_48k = SoxrAudioFormat::new(VLC_CODEC_S16N, 48_000, 2).unwrap();
        let fl32_44k = SoxrAudioFormat::new(VLC_CODEC_FL32, 44_100, 2).unwrap();
        let fl32_mono = SoxrAudioFormat::new(VLC_CODEC_FL32, 44_100, 1).unwrap();

        // Converter rejects identical sample rates.
        assert!(SoxrFilter::open_converter(fl32_48k, s16_48k, 2).is_err());
        // Resampler rejects differing sample formats.
        assert!(SoxrFilter::open_resampler(fl32_48k, s16_48k, 2).is_err());
        // Both reject channel mismatches.
        assert!(SoxrFilter::open_converter(fl32_48k, fl32_mono, 2).is_err());
        assert!(SoxrFilter::open_resampler(fl32_48k, fl32_mono, 2).is_err());

        // Valid fixed converter & variable resampler open cleanly.
        let conv = SoxrFilter::open_converter(s16_48k, fl32_44k, 3).unwrap();
        assert_eq!(conv.ops_mode(), SoxrFilterOpsMode::FixedRatio);
        assert_eq!(conv.fixed_engine_name(), "sinc-hq");

        let res = SoxrFilter::open_resampler(fl32_48k, fl32_48k, 2).unwrap();
        assert_eq!(res.ops_mode(), SoxrFilterOpsMode::VariableRatio);
    }

    #[test]
    fn fixed_converter_resample_convert_and_drain() {
        let fmt_in = SoxrAudioFormat::new(VLC_CODEC_S16N, 48_000, 2).unwrap();
        let fmt_out = SoxrAudioFormat::new(VLC_CODEC_FL32, 96_000, 2).unwrap();
        let mut filter = SoxrFilter::open_converter(fmt_in, fmt_out, 0).unwrap();
        assert_eq!(filter.fixed_engine_name(), "cubic");

        let input_pts = vlc_tick_from_ms(100);
        let input = make_s16_dc_frame(2, 128, 16_384, input_pts);
        let out = filter.filter_audio(input).expect("expected resampled frame");
        assert_eq!(out.pts, input_pts);
        assert!(out.nb_samples > 200);
        assert_eq!(out.data.len(), (out.nb_samples as usize) * fmt_out.bytes_per_frame);

        // Verify steady-state DC level (~0.5) near the middle of the output frame.
        let mid_idx = (out.nb_samples as usize / 2) * 2;
        let sample_bytes: [u8; 4] = out.data[mid_idx * 4..(mid_idx + 1) * 4].try_into().unwrap();
        let val = f32::from_ne_bytes(sample_bytes);
        assert!((val - 0.5).abs() < 0.02, "expected ~0.5 DC, got {val}");

        let drained = filter.drain().expect("expected drained tail");
        assert_eq!(drained.pts, input_pts + out.length);
        assert!(drained.nb_samples > 0);
        assert!(filter.drain().is_none());
        filter.close();
    }

    #[test]
    fn variable_resampler_passthrough_switch_and_flush() {
        let fmt_in = SoxrAudioFormat::new(VLC_CODEC_FL32, 48_000, 1).unwrap();
        let fmt_out = SoxrAudioFormat::new(VLC_CODEC_FL32, 48_000, 1).unwrap();
        let mut filter = SoxrFilter::open_resampler(fmt_in, fmt_out, 2).unwrap();

        // Ratio == 1.0 -> passthrough with zero delay.
        let f1 = make_f32_frame(1, 64, 0.25, VLC_TICK_0);
        let out1 = filter.filter_audio(f1).unwrap();
        assert_eq!(out1.nb_samples, 64);
        assert!(filter.drain().is_none());

        // Simulate input clock drift -> switches to variable-rate engine.
        filter.fmt_in.rate = 44_100;
        let f2 = make_f32_frame(1, 128, 0.25, vlc_tick_from_ms(10));
        let out2 = filter.filter_audio(f2).unwrap();
        assert!(out2.nb_samples > 0);
        assert_ne!(filter.next_pts(), VLC_TICK_INVALID);

        // Switch back to 1.0 passthrough -> flushes vr_soxr and prepends to f3.
        filter.fmt_in.rate = 48_000;
        let f3 = make_f32_frame(1, 64, 0.25, vlc_tick_from_ms(20));
        let out3 = filter.filter_audio(f3).unwrap();
        assert!(out3.nb_samples > 64);
        assert_eq!(out3.pts, vlc_tick_from_ms(20));

        // Flush resets next_pts and clears pending drain state.
        filter.fmt_in.rate = 44_100;
        let f4 = make_f32_frame(1, 64, 0.25, vlc_tick_from_ms(30));
        let _ = filter.filter_audio(f4);
        filter.flush();
        assert_eq!(filter.next_pts(), VLC_TICK_INVALID);
        assert!(filter.drain().is_none());
    }
}
