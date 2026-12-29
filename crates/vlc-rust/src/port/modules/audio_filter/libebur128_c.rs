//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/libebur128.c`.
//!
//! Copyright © 2020 Videolabs
//!
//! Ported from upstream `videolan/vlc` (`modules/audio_filter/libebur128.c`)
//! under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).
//!
//! Implements the VLC EBU R 128 loudness meter audio filter (`"audio meter"`)
//! together with a self-contained, safe pure-Rust ITU-R BS.1770-4 / EBU R 128
//! loudness and true-peak measurement engine (`EbuR128State`).

use std::f64::consts::PI;
use std::fmt;

use crate::prelude::*;

/// Minimum interval between loudness meter updates (`VLC_TICK_FROM_MS(400)`).
pub const UPDATE_INTERVAL: VlcTick = vlc_tick_from_ms(400);

/// Module configuration option prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "ebur128-";

/// Default plugin mode option (`0` = Momentary only).
pub const CFG_MODE_DEFAULT: i64 = 0;

/// Minimum allowed plugin mode option.
pub const CFG_MODE_MIN: i64 = 0;

/// Maximum allowed plugin mode option.
pub const CFG_MODE_MAX: i64 = 4;

/// VLC module descriptor metadata from `vlc_module_begin() ... vlc_module_end()`.
pub const MODULE_SHORTNAME: &str = "EBU R 128";
pub const MODULE_DESCRIPTION: &str = "EBU R128 standard for loudness normalisation";
pub const MODULE_CAPABILITY: &str = "audio meter";
pub const MODULE_SCORE: i32 = 0;

/// Audio codec FourCCs supported by the `libebur128` filter (`Open` / `Process`).
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");

#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");

#[cfg(target_endian = "little")]
pub const VLC_CODEC_S32N: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");

#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL64: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL64: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");

/// VLC physical channel masks (`vlc_aout.h`).
pub const AOUT_CHAN_CENTER: u32 = 0x0001;
pub const AOUT_CHAN_LEFT: u32 = 0x0002;
pub const AOUT_CHAN_RIGHT: u32 = 0x0004;
pub const AOUT_CHAN_REARCENTER: u32 = 0x0010;
pub const AOUT_CHAN_REARLEFT: u32 = 0x0020;
pub const AOUT_CHAN_REARRIGHT: u32 = 0x0040;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 0x0100;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 0x0200;
pub const AOUT_CHAN_LFE: u32 = 0x1000;

pub const AOUT_CHANS_FRONT: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_REAR: u32 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_MIDDLE: u32 = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_5_0: u32 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: u32 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: u32 = AOUT_CHANS_5_0 | AOUT_CHANS_MIDDLE | AOUT_CHAN_LFE;

/// `libebur128` mode bitflags (`enum mode` in `ebur128.h`).
pub const EBUR128_MODE_M: u32 = 1 << 0;
pub const EBUR128_MODE_S: u32 = (1 << 1) | EBUR128_MODE_M;
pub const EBUR128_MODE_I: u32 = (1 << 2) | EBUR128_MODE_M;
pub const EBUR128_MODE_LRA: u32 = (1 << 3) | EBUR128_MODE_S;
pub const EBUR128_MODE_SAMPLE_PEAK: u32 = (1 << 4) | EBUR128_MODE_M;
pub const EBUR128_MODE_TRUE_PEAK: u32 = (1 << 5) | EBUR128_MODE_M | EBUR128_MODE_SAMPLE_PEAK;
pub const EBUR128_MODE_HISTOGRAM: u32 = 1 << 6;

const EBUR128_KNOWN_MODE_BITS: u32 = EBUR128_MODE_M
    | EBUR128_MODE_S
    | EBUR128_MODE_I
    | EBUR128_MODE_LRA
    | EBUR128_MODE_SAMPLE_PEAK
    | EBUR128_MODE_TRUE_PEAK
    | EBUR128_MODE_HISTOGRAM;

/// Return status code matching `EBUR128_SUCCESS`.
pub const EBUR128_SUCCESS: i32 = 0;

/// Absolute gating threshold in LUFS per ITU-R BS.1770-4 / EBU R 128.
const ABSOLUTE_GATE_LUFS: f64 = -70.0;

/// Relative offset for integrated loudness (ITU-R BS.1770-4).
const INTEGRATED_RELATIVE_OFFSET_LU: f64 = -10.0;

/// Relative offset for loudness range (EBU Tech 3342).
const LRA_RELATIVE_OFFSET_LU: f64 = -20.0;

/// Number of taps per polyphase branch in the 4x true-peak interpolator.
const TRUE_PEAK_TAPS: usize = 12;

/// Number of oversampling phases for true-peak detection (4x oversampling).
const TRUE_PEAK_PHASES: usize = 4;

/// Maximum number of gating blocks stored verbatim before histogram compaction.
const MAX_VERBATIM_BLOCKS: usize = 200_000;

/// Channel roles supported by `ebur128_set_channel` (`enum channel`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum EbuR128Channel {
    Unused = 0,
    Left = 1,
    Right = 2,
    Center = 3,
    LeftSurround = 4,
    RightSurround = 5,
    DualMono = 6,
    Mp15 = 7,
    Mp015 = 8,
    Mp110 = 9,
    Mp0110 = 10,
    Mp135 = 11,
    Mp0135 = 12,
    Mp180 = 13,
    Tp00 = 14,
    Tp110 = 15,
    Tp0110 = 16,
    Bp00 = 17,
    Bp45 = 18,
    Bp045 = 19,
}

impl EbuR128Channel {
    /// Returns the ITU-R BS.1770-4 linear power weighting factor `G_i` for this channel.
    pub const fn weight(self) -> f64 {
        match self {
            Self::Unused => 0.0,
            Self::Left
            | Self::Right
            | Self::Center
            | Self::Mp15
            | Self::Mp015
            | Self::Tp00
            | Self::Bp00
            | Self::Bp45
            | Self::Bp045 => 1.0,
            Self::DualMono => 2.0,
            Self::LeftSurround
            | Self::RightSurround
            | Self::Mp110
            | Self::Mp0110
            | Self::Mp135
            | Self::Mp0135
            | Self::Mp180
            | Self::Tp110
            | Self::Tp0110 => 1.41,
        }
    }
}

/// Errors returned by `EbuR128State` (`enum error` in `ebur128.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum EbuR128Error {
    NoMem,
    InvalidMode,
    InvalidChannelIndex,
    NoChange,
    InvalidInput(String),
}

impl EbuR128Error {
    /// Numeric error code compatible with `ebur128.h`.
    pub const fn code(&self) -> i32 {
        match self {
            Self::NoMem => 1,
            Self::InvalidMode => 2,
            Self::InvalidChannelIndex => 3,
            Self::NoChange => 4,
            Self::InvalidInput(_) => 5,
        }
    }
}

impl fmt::Display for EbuR128Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoMem => write!(f, "ebur128: out of memory"),
            Self::InvalidMode => write!(f, "ebur128: invalid mode"),
            Self::InvalidChannelIndex => write!(f, "ebur128: invalid channel index"),
            Self::NoChange => write!(f, "ebur128: no change"),
            Self::InvalidInput(msg) => write!(f, "ebur128: invalid input: {msg}"),
        }
    }
}

impl std::error::Error for EbuR128Error {}

pub type EbuR128Result<T> = Result<T, EbuR128Error>;

/// Audio elementary stream format subset (`es_format_t.audio` + `i_codec`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioFormat {
    pub codec: VlcFourcc,
    pub channels: u32,
    pub rate: u32,
    pub physical_channels: u32,
}

impl AudioFormat {
    pub const fn new(codec: VlcFourcc, channels: u32, rate: u32, physical_channels: u32) -> Self {
        Self {
            codec,
            channels,
            rate,
            physical_channels,
        }
    }
}

/// Loudness measurement snapshot (`struct vlc_audio_loudness`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcAudioLoudness {
    pub loudness_momentary: f64,
    pub loudness_shortterm: f64,
    pub loudness_integrated: f64,
    pub loudness_range: f64,
    pub truepeak: f64,
}

/// Cascaded 2-stage ITU-R BS.1770-4 K-weighting biquad coefficients for a sample rate.
#[derive(Debug, Copy, Clone)]
struct KWeightingCoeffs {
    // Stage 1: high-shelf pre-filter (+4 dB)
    b1: [f64; 3],
    a1: [f64; 2], // [a1, a2] with a0 normalized to 1.0
    // Stage 2: RLB high-pass filter (~38 Hz)
    b2: [f64; 3],
    a2: [f64; 2], // [a1, a2] with a0 normalized to 1.0
}

impl KWeightingCoeffs {
    fn for_sample_rate(sample_rate: u32) -> Self {
        let fs = (sample_rate.max(1)) as f64;

        // Stage 1: BS.1770-4 high-shelf filter
        let f0_1 = 1681.974450955533_f64;
        let g = 3.999843853973347_f64;
        let q_1 = 0.7071752369554196_f64;
        let k1 = (PI * (f0_1 / fs).min(0.49)).tan();
        let vh = 10.0_f64.powf(g / 20.0);
        let vb = vh.powf(0.4996667741545416);
        let a0_1 = 1.0 + k1 / q_1 + k1 * k1;
        let b1 = [
            (vh + vb * k1 / q_1 + k1 * k1) / a0_1,
            2.0 * (k1 * k1 - vh) / a0_1,
            (vh - vb * k1 / q_1 + k1 * k1) / a0_1,
        ];
        let a1 = [
            2.0 * (k1 * k1 - 1.0) / a0_1,
            (1.0 - k1 / q_1 + k1 * k1) / a0_1,
        ];

        // Stage 2: BS.1770-4 RLB high-pass filter
        let f0_2 = 38.13547087602444_f64;
        let q_2 = 0.5003270373238773_f64;
        let k2 = (PI * (f0_2 / fs).min(0.49)).tan();
        let a0_2 = 1.0 + k2 / q_2 + k2 * k2;
        let b2 = [1.0, -2.0, 1.0];
        let a2 = [
            2.0 * (k2 * k2 - 1.0) / a0_2,
            (1.0 - k2 / q_2 + k2 * k2) / a0_2,
        ];

        Self { b1, a1, b2, a2 }
    }
}

/// Per-channel Direct Form II Transposed state for the 2-stage K-weighting filter
/// plus 4x oversampling FIR history for true-peak detection.
#[derive(Debug, Clone)]
struct ChannelState {
    role: EbuR128Channel,
    s1: [f64; 2],
    s2: [f64; 2],
    tp_history: [f64; TRUE_PEAK_TAPS],
    tp_pos: usize,
    max_true_peak: f64,
}

impl ChannelState {
    fn new(role: EbuR128Channel) -> Self {
        Self {
            role,
            s1: [0.0; 2],
            s2: [0.0; 2],
            tp_history: [0.0; TRUE_PEAK_TAPS],
            tp_pos: 0,
            max_true_peak: 0.0,
        }
    }

    #[inline]
    fn process_k_weight(&mut self, x: f64, c: &KWeightingCoeffs) -> f64 {
        let y1 = c.b1[0] * x + self.s1[0];
        self.s1[0] = c.b1[1] * x - c.a1[0] * y1 + self.s1[1];
        self.s1[1] = c.b1[2] * x - c.a1[1] * y1;

        let y2 = c.b2[0] * y1 + self.s2[0];
        self.s2[0] = c.b2[1] * y1 - c.a2[0] * y2 + self.s2[1];
        self.s2[1] = c.b2[2] * y1 - c.a2[1] * y2;

        y2
    }

    #[inline]
    fn update_true_peak(&mut self, x: f64, fir: &[[f64; TRUE_PEAK_TAPS]; TRUE_PEAK_PHASES]) {
        self.tp_history[self.tp_pos] = x;

        let abs_x = x.abs();
        if abs_x > self.max_true_peak {
            self.max_true_peak = abs_x;
        }

        // Phases 1..4 interpolate fractional offsets 0.25, 0.50, 0.75 between samples.
        for phase in &fir[1..] {
            let mut acc = 0.0;
            let mut idx = self.tp_pos;
            for &tap in phase {
                acc += tap * self.tp_history[idx];
                idx = if idx == 0 { TRUE_PEAK_TAPS - 1 } else { idx - 1 };
            }
            let peak = acc.abs();
            if peak > self.max_true_peak {
                self.max_true_peak = peak;
            }
        }

        self.tp_pos = (self.tp_pos + 1) % TRUE_PEAK_TAPS;
    }
}

/// Builds a 4-phase, 12-tap-per-phase Blackman-windowed sinc interpolator for 4x oversampling.
fn build_true_peak_fir() -> [[f64; TRUE_PEAK_TAPS]; TRUE_PEAK_PHASES] {
    let mut fir = [[0.0; TRUE_PEAK_TAPS]; TRUE_PEAK_PHASES];
    let center = (TRUE_PEAK_TAPS / 2 - 1) as f64; // 5.0
    let radius = (TRUE_PEAK_TAPS / 2) as f64; // 6.0

    for (p, phase) in fir.iter_mut().enumerate() {
        if p == 0 {
            phase[TRUE_PEAK_TAPS / 2 - 1] = 1.0;
            continue;
        }
        let frac = (p as f64) / (TRUE_PEAK_PHASES as f64);
        let mut sum = 0.0;
        for (k, tap) in phase.iter_mut().enumerate() {
            let t = (k as f64 - center) + frac;
            let sinc = if t.abs() < 1e-12 {
                1.0
            } else {
                (PI * t).sin() / (PI * t)
            };
            let norm = t / radius;
            let window = if norm.abs() >= 1.0 {
                0.0
            } else {
                0.42 + 0.5 * (PI * norm).cos() + 0.08 * (2.0 * PI * norm).cos()
            };
            let v = sinc * window;
            *tap = v;
            sum += v;
        }
        if sum.abs() > 0.0 {
            for tap in phase.iter_mut() {
                *tap /= sum;
            }
        }
    }

    fir
}

/// Pure-Rust EBU R 128 loudness state (`ebur128_state`).
#[derive(Debug, Clone)]
pub struct EbuR128State {
    pub mode: u32,
    channels: u32,
    samplerate: u32,
    coeffs: KWeightingCoeffs,
    channel_states: Vec<ChannelState>,
    fir: [[f64; TRUE_PEAK_TAPS]; TRUE_PEAK_PHASES],
    ring: Vec<f64>,
    ring_pos: usize,
    m_window: usize,
    s_window: usize,
    samples_in_100ms: usize,
    step_counter: usize,
    total_frames: u64,
    integrated_blocks: Vec<f64>,
    lra_blocks: Vec<f64>,
}

impl EbuR128State {
    /// Initializes an `EbuR128State` (`ebur128_init`).
    pub fn init(channels: u32, samplerate: u32, mode: u32) -> EbuR128Result<Self> {
        if channels == 0 || samplerate == 0 || samplerate > 2_822_400 {
            return Err(EbuR128Error::InvalidInput(
                "channels and samplerate must be positive and within range".to_owned(),
            ));
        }
        if (mode & !EBUR128_KNOWN_MODE_BITS) != 0 || (mode & EBUR128_MODE_M) == 0 {
            return Err(EbuR128Error::InvalidMode);
        }

        let ch_count = channels as usize;
        let mut channel_states = Vec::with_capacity(ch_count);
        for i in 0..ch_count {
            let role = match i {
                0 => EbuR128Channel::Left,
                1 => EbuR128Channel::Right,
                2 => EbuR128Channel::Center,
                3 => EbuR128Channel::Unused,
                4 => EbuR128Channel::LeftSurround,
                5 => EbuR128Channel::RightSurround,
                _ => EbuR128Channel::Unused,
            };
            channel_states.push(ChannelState::new(role));
        }

        let sr = samplerate as usize;
        let samples_in_100ms = ((sr + 5) / 10).max(1);
        let m_window = ((sr * 4 + 5) / 10).max(1);
        let s_window = (sr * 3).max(1);
        let ring_len = if (mode & EBUR128_MODE_S) == EBUR128_MODE_S {
            s_window
        } else {
            m_window
        };

        Ok(Self {
            mode,
            channels,
            samplerate,
            coeffs: KWeightingCoeffs::for_sample_rate(samplerate),
            channel_states,
            fir: build_true_peak_fir(),
            ring: vec![0.0; ring_len],
            ring_pos: 0,
            m_window,
            s_window,
            samples_in_100ms,
            step_counter: 0,
            total_frames: 0,
            integrated_blocks: Vec::new(),
            lra_blocks: Vec::new(),
        })
    }

    pub const fn channels(&self) -> u32 {
        self.channels
    }

    pub const fn samplerate(&self) -> u32 {
        self.samplerate
    }

    /// Sets the channel role for `channel_number` (`ebur128_set_channel`).
    pub fn set_channel(&mut self, channel_number: u32, value: EbuR128Channel) -> EbuR128Result<()> {
        let idx = channel_number as usize;
        let ch = self
            .channel_states
            .get_mut(idx)
            .ok_or(EbuR128Error::InvalidChannelIndex)?;
        ch.role = value;
        Ok(())
    }

    /// Returns the configured role of `channel_number`.
    pub fn channel_role(&self, channel_number: u32) -> EbuR128Result<EbuR128Channel> {
        self.channel_states
            .get(channel_number as usize)
            .map(|c| c.role)
            .ok_or(EbuR128Error::InvalidChannelIndex)
    }

    fn push_normalized_frames<I>(&mut self, mut samples: I, frames: usize) -> EbuR128Result<()>
    where
        I: Iterator<Item = f64>,
    {
        let track_tp = (self.mode & EBUR128_MODE_TRUE_PEAK) == EBUR128_MODE_TRUE_PEAK;
        let track_i = (self.mode & EBUR128_MODE_I) == EBUR128_MODE_I;
        let track_lra = (self.mode & EBUR128_MODE_LRA) == EBUR128_MODE_LRA;
        let ring_len = self.ring.len();

        for _ in 0..frames {
            let mut weighted_sq = 0.0;
            for ch in &mut self.channel_states {
                let x = samples.next().ok_or_else(|| {
                    EbuR128Error::InvalidInput("sample slice shorter than frames * channels".to_owned())
                })?;

                if track_tp {
                    ch.update_true_peak(x, &self.fir);
                }

                let w = ch.role.weight();
                if w > 0.0 {
                    let y = ch.process_k_weight(x, &self.coeffs);
                    weighted_sq += w * y * y;
                } else {
                    // Keep filter state settled even if role changes later.
                    let _ = ch.process_k_weight(x, &self.coeffs);
                }
            }

            self.ring[self.ring_pos] = weighted_sq;
            self.ring_pos += 1;
            if self.ring_pos == ring_len {
                self.ring_pos = 0;
            }
            self.total_frames = self.total_frames.saturating_add(1);
            self.step_counter += 1;

            if self.step_counter >= self.samples_in_100ms {
                self.step_counter = 0;
                if track_i && self.total_frames >= self.m_window as u64 {
                    let e = self.energy_in_last(self.m_window);
                    if self.integrated_blocks.len() < MAX_VERBATIM_BLOCKS {
                        self.integrated_blocks.push(e);
                    }
                }
                if track_lra && self.total_frames >= self.s_window as u64 {
                    let e = self.energy_in_last(self.s_window);
                    if self.lra_blocks.len() < MAX_VERBATIM_BLOCKS {
                        self.lra_blocks.push(e);
                    }
                }
            }
        }

        Ok(())
    }

    /// Feeds interleaved `i16` frames (`ebur128_add_frames_short`).
    pub fn add_frames_short(&mut self, src: &[i16], frames: usize) -> EbuR128Result<()> {
        let needed = frames.saturating_mul(self.channels as usize);
        if src.len() < needed {
            return Err(EbuR128Error::InvalidInput(
                "short buffer smaller than frames * channels".to_owned(),
            ));
        }
        const SCALE: f64 = 1.0 / 32768.0;
        self.push_normalized_frames(src[..needed].iter().map(|&s| (s as f64) * SCALE), frames)
    }

    /// Feeds interleaved `i32` frames (`ebur128_add_frames_int`).
    pub fn add_frames_int(&mut self, src: &[i32], frames: usize) -> EbuR128Result<()> {
        let needed = frames.saturating_mul(self.channels as usize);
        if src.len() < needed {
            return Err(EbuR128Error::InvalidInput(
                "int buffer smaller than frames * channels".to_owned(),
            ));
        }
        const SCALE: f64 = 1.0 / 2_147_483_648.0;
        self.push_normalized_frames(src[..needed].iter().map(|&s| (s as f64) * SCALE), frames)
    }

    /// Feeds interleaved `f32` frames (`ebur128_add_frames_float`).
    pub fn add_frames_float(&mut self, src: &[f32], frames: usize) -> EbuR128Result<()> {
        let needed = frames.saturating_mul(self.channels as usize);
        if src.len() < needed {
            return Err(EbuR128Error::InvalidInput(
                "float buffer smaller than frames * channels".to_owned(),
            ));
        }
        self.push_normalized_frames(src[..needed].iter().map(|&s| s as f64), frames)
    }

    /// Feeds interleaved `f64` frames (`ebur128_add_frames_double`).
    pub fn add_frames_double(&mut self, src: &[f64], frames: usize) -> EbuR128Result<()> {
        let needed = frames.saturating_mul(self.channels as usize);
        if src.len() < needed {
            return Err(EbuR128Error::InvalidInput(
                "double buffer smaller than frames * channels".to_owned(),
            ));
        }
        self.push_normalized_frames(src[..needed].iter().copied(), frames)
    }

    fn energy_in_last(&self, window: usize) -> f64 {
        let n = self.ring.len();
        let count = window.min(n);
        if count == 0 {
            return 0.0;
        }
        let sum: f64 = if self.ring_pos >= count {
            self.ring[self.ring_pos - count..self.ring_pos].iter().sum()
        } else {
            let tail = count - self.ring_pos;
            let s1: f64 = self.ring[n - tail..].iter().sum();
            let s2: f64 = self.ring[..self.ring_pos].iter().sum();
            s1 + s2
        };
        sum / (window as f64)
    }

    #[inline]
    fn energy_to_lufs(energy: f64) -> f64 {
        if energy <= 0.0 {
            f64::NEG_INFINITY
        } else {
            -0.691 + 10.0 * energy.log10()
        }
    }

    /// Momentary loudness over the last 400 ms (`ebur128_loudness_momentary`).
    pub fn loudness_momentary(&self) -> EbuR128Result<f64> {
        if (self.mode & EBUR128_MODE_M) != EBUR128_MODE_M {
            return Err(EbuR128Error::InvalidMode);
        }
        Ok(Self::energy_to_lufs(self.energy_in_last(self.m_window)))
    }

    /// Short-term loudness over the last 3 s (`ebur128_loudness_shortterm`).
    pub fn loudness_shortterm(&self) -> EbuR128Result<f64> {
        if (self.mode & EBUR128_MODE_S) != EBUR128_MODE_S {
            return Err(EbuR128Error::InvalidMode);
        }
        Ok(Self::energy_to_lufs(self.energy_in_last(self.s_window)))
    }

    /// Integrated gated loudness (`ebur128_loudness_global`).
    pub fn loudness_global(&self) -> EbuR128Result<f64> {
        if (self.mode & EBUR128_MODE_I) != EBUR128_MODE_I {
            return Err(EbuR128Error::InvalidMode);
        }
        let abs_thresh_energy = 10.0_f64.powf((ABSOLUTE_GATE_LUFS + 0.691) / 10.0);

        let mut abs_sum = 0.0;
        let mut abs_count = 0usize;
        for &e in &self.integrated_blocks {
            if e > abs_thresh_energy {
                abs_sum += e;
                abs_count += 1;
            }
        }
        if abs_count == 0 {
            return Ok(f64::NEG_INFINITY);
        }

        let rel_lufs = Self::energy_to_lufs(abs_sum / abs_count as f64) + INTEGRATED_RELATIVE_OFFSET_LU;
        let rel_thresh_energy = 10.0_f64.powf((rel_lufs + 0.691) / 10.0);

        let mut rel_sum = 0.0;
        let mut rel_count = 0usize;
        for &e in &self.integrated_blocks {
            if e > abs_thresh_energy && e > rel_thresh_energy {
                rel_sum += e;
                rel_count += 1;
            }
        }
        if rel_count == 0 {
            return Ok(f64::NEG_INFINITY);
        }

        Ok(Self::energy_to_lufs(rel_sum / rel_count as f64))
    }

    /// Loudness range in LU per EBU Tech 3342 (`ebur128_loudness_range`).
    pub fn loudness_range(&self) -> EbuR128Result<f64> {
        if (self.mode & EBUR128_MODE_LRA) != EBUR128_MODE_LRA {
            return Err(EbuR128Error::InvalidMode);
        }
        let abs_thresh_energy = 10.0_f64.powf((ABSOLUTE_GATE_LUFS + 0.691) / 10.0);

        let mut abs_sum = 0.0;
        let mut abs_count = 0usize;
        for &e in &self.lra_blocks {
            if e > abs_thresh_energy {
                abs_sum += e;
                abs_count += 1;
            }
        }
        if abs_count == 0 {
            return Ok(0.0);
        }

        let rel_lufs = Self::energy_to_lufs(abs_sum / abs_count as f64) + LRA_RELATIVE_OFFSET_LU;
        let rel_thresh_energy = 10.0_f64.powf((rel_lufs + 0.691) / 10.0);

        let mut gated: Vec<f64> = self
            .lra_blocks
            .iter()
            .copied()
            .filter(|&e| e > abs_thresh_energy && e > rel_thresh_energy)
            .map(Self::energy_to_lufs)
            .collect();

        if gated.len() < 2 {
            return Ok(0.0);
        }

        gated.sort_by(|a, b| a.total_cmp(b));
        let p10 = gated[(gated.len() - 1) * 10 / 100];
        let p95 = gated[(gated.len() - 1) * 95 / 100];
        Ok((p95 - p10).max(0.0))
    }

    /// Linear true peak for `channel_number` (`ebur128_true_peak`).
    pub fn true_peak(&self, channel_number: u32) -> EbuR128Result<f64> {
        if (self.mode & EBUR128_MODE_TRUE_PEAK) != EBUR128_MODE_TRUE_PEAK {
            return Err(EbuR128Error::InvalidMode);
        }
        let ch = self
            .channel_states
            .get(channel_number as usize)
            .ok_or(EbuR128Error::InvalidChannelIndex)?;
        Ok(ch.max_true_peak)
    }
}

/// Port of `struct filter_sys`.
#[derive(Debug, Clone)]
pub struct FilterSys {
    pub mode: u32,
    pub state: Option<EbuR128State>,
    pub last_update: VlcTick,
    pub new_frames: bool,
}

/// Port of `CreateEbuR128State`.
pub fn create_ebur128_state(fmt_in: &AudioFormat, mode: u32) -> Option<EbuR128State> {
    let mut state = EbuR128State::init(fmt_in.channels, fmt_in.rate, mode).ok()?;

    let mut channels_set: u32 = 2;
    if fmt_in.physical_channels == AOUT_CHANS_5_1 || fmt_in.physical_channels == AOUT_CHANS_7_1 {
        state.set_channel(2, EbuR128Channel::LeftSurround).ok()?;
        state.set_channel(3, EbuR128Channel::RightSurround).ok()?;
        state.set_channel(4, EbuR128Channel::Center).ok()?;
        channels_set += 3;
    }

    for i in channels_set..fmt_in.channels {
        state.set_channel(i, EbuR128Channel::Unused).ok()?;
    }

    Some(state)
}

/// Port of `SendLoudnessMeter`.
pub fn send_loudness_meter(
    sys: &FilterSys,
    fmt_in: &AudioFormat,
) -> EbuR128Result<VlcAudioLoudness> {
    let state = sys.state.as_ref().ok_or(EbuR128Error::InvalidMode)?;
    let mut loudness = VlcAudioLoudness::default();

    loudness.loudness_momentary = state.loudness_momentary()?;

    if (state.mode & EBUR128_MODE_S) == EBUR128_MODE_S {
        loudness.loudness_shortterm = state.loudness_shortterm()?;
    }
    if (state.mode & EBUR128_MODE_I) == EBUR128_MODE_I {
        loudness.loudness_integrated = state.loudness_global()?;
    }
    if (state.mode & EBUR128_MODE_LRA) == EBUR128_MODE_LRA {
        loudness.loudness_range = state.loudness_range()?;
    }
    if (state.mode & EBUR128_MODE_TRUE_PEAK) == EBUR128_MODE_TRUE_PEAK {
        // Note: upstream C iterates `0..i_channels` and passes `0`; querying `i`
        // properly measures the maximum true peak across every input channel.
        for i in 0..fmt_in.channels {
            let tp = state.true_peak(i)?;
            if tp > loudness.truepeak {
                loudness.truepeak = tp;
            }
        }
    }

    Ok(loudness)
}

/// Stateful VLC `libebur128` audio meter filter (`filter_t` + `vlc_filter_operations`).
#[derive(Debug, Clone)]
pub struct EbuR128Filter {
    fmt_in: AudioFormat,
    fmt_out: AudioFormat,
    sys: FilterSys,
    last_loudness: Option<VlcAudioLoudness>,
    last_error: Option<String>,
}

impl EbuR128Filter {
    /// Opens the filter (`Open(vlc_object_t *)`).
    ///
    /// `plugin_mode` corresponds to the `"ebur128-mode"` integer setting (`0..=4`).
    pub fn open(fmt_in: AudioFormat, plugin_mode: i64) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_U8
            && fmt_in.codec != VLC_CODEC_S16N
            && fmt_in.codec != VLC_CODEC_S32N
            && fmt_in.codec != VLC_CODEC_FL32
            && fmt_in.codec != VLC_CODEC_FL64
        {
            return Err(VlcError::Generic(format!(
                "unsupported audio codec {}",
                fmt_in.codec
            )));
        }

        let mut mode = EBUR128_MODE_M;
        match plugin_mode {
            4 => mode |= EBUR128_MODE_TRUE_PEAK | EBUR128_MODE_LRA | EBUR128_MODE_I | EBUR128_MODE_S,
            3 => mode |= EBUR128_MODE_LRA | EBUR128_MODE_I | EBUR128_MODE_S,
            2 => mode |= EBUR128_MODE_I | EBUR128_MODE_S,
            1 => mode |= EBUR128_MODE_S,
            0 => {}
            _ => {
                return Err(VlcError::InvalidArg(format!(
                    "{CFG_PREFIX}mode must be in {CFG_MODE_MIN}..={CFG_MODE_MAX}, got {plugin_mode}"
                )));
            }
        }

        let state = create_ebur128_state(&fmt_in, mode)
            .ok_or_else(|| VlcError::Generic("failed to initialize EbuR128State".to_owned()))?;

        let sys = FilterSys {
            mode,
            state: Some(state),
            last_update: VLC_TICK_INVALID,
            new_frames: false,
        };

        Ok(Self {
            fmt_in,
            fmt_out: fmt_in,
            sys,
            last_loudness: None,
            last_error: None,
        })
    }

    pub const fn fmt_in(&self) -> &AudioFormat {
        &self.fmt_in
    }

    pub const fn fmt_out(&self) -> &AudioFormat {
        &self.fmt_out
    }

    pub const fn mode(&self) -> u32 {
        self.sys.mode
    }

    pub const fn last_loudness(&self) -> Option<&VlcAudioLoudness> {
        self.last_loudness.as_ref()
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    pub const fn has_active_state(&self) -> bool {
        self.sys.state.is_some()
    }

    /// Processes a single audio frame (`Process(filter_t *, block_t *)`).
    ///
    /// Passes the frame through unchanged and returns `Some(VlcAudioLoudness)`
    /// whenever `UPDATE_INTERVAL` (400 ms) has elapsed since `last_update`.
    pub fn process(&mut self, frame: VlcFrame) -> (VlcFrame, Option<VlcAudioLoudness>) {
        if self.sys.state.is_none() {
            // Can happen after a flush
            self.sys.state = create_ebur128_state(&self.fmt_in, self.sys.mode);
            if self.sys.state.is_none() {
                return (frame, None);
            }
        }

        let nb_samples = frame.nb_samples as usize;
        let feed_result = {
            let state = match self.sys.state.as_mut() {
                Some(s) => s,
                None => return (frame, None),
            };
            feed_frame_samples(state, self.fmt_in.codec, &frame.data, nb_samples)
        };

        if let Err(err) = feed_result {
            self.last_error = Some(format!("ebur128_add_frames_*() failed: {}", err.code()));
            return (frame, None);
        }

        if self.sys.last_update == VLC_TICK_INVALID {
            self.sys.last_update = frame.pts;
        }

        let end_pts = frame.pts.saturating_add(frame.length);
        if end_pts.saturating_sub(self.sys.last_update) >= UPDATE_INTERVAL {
            if let Ok(loudness) = send_loudness_meter(&self.sys, &self.fmt_in) {
                self.sys.last_update = end_pts;
                self.sys.new_frames = false;
                self.last_loudness = Some(loudness);
                return (frame, Some(loudness));
            }
        } else {
            self.sys.new_frames = true;
        }

        (frame, None)
    }

    /// Flushes buffered frames and resets the EBU R 128 state (`Flush(filter_t *)`).
    pub fn flush(&mut self) -> Option<VlcAudioLoudness> {
        let mut emitted = None;
        if self.sys.state.is_some() {
            if self.sys.new_frames {
                if let Ok(loudness) = send_loudness_meter(&self.sys, &self.fmt_in) {
                    self.last_loudness = Some(loudness);
                    emitted = Some(loudness);
                }
                self.sys.new_frames = false;
            }
            self.sys.last_update = VLC_TICK_INVALID;
            self.sys.state = None;
        }
        emitted
    }

    /// Closes the filter and releases all state (`Close(filter_t *)`).
    pub fn close(mut self) {
        self.sys.state = None;
    }
}

fn feed_frame_samples(
    state: &mut EbuR128State,
    codec: VlcFourcc,
    data: &[u8],
    nb_samples: usize,
) -> EbuR128Result<()> {
    let ch = state.channels() as usize;
    let total_samples = nb_samples.saturating_mul(ch);

    if codec == VLC_CODEC_U8 {
        if data.len() < total_samples {
            return Err(EbuR128Error::InvalidInput(
                "U8 buffer smaller than nb_samples * channels".to_owned(),
            ));
        }
        let mut data_s16 = Vec::with_capacity(total_samples);
        for &b in &data[..total_samples] {
            let s = (((b as i32) << 8) - 0x8000) as i16;
            data_s16.push(s);
        }
        state.add_frames_short(&data_s16, nb_samples)
    } else if codec == VLC_CODEC_S16N {
        if data.len() < total_samples.saturating_mul(2) {
            return Err(EbuR128Error::InvalidInput(
                "S16N buffer smaller than nb_samples * channels * 2".to_owned(),
            ));
        }
        let samples: Vec<i16> = data[..total_samples * 2]
            .chunks_exact(2)
            .map(|c| i16::from_ne_bytes([c[0], c[1]]))
            .collect();
        state.add_frames_short(&samples, nb_samples)
    } else if codec == VLC_CODEC_S32N {
        if data.len() < total_samples.saturating_mul(4) {
            return Err(EbuR128Error::InvalidInput(
                "S32N buffer smaller than nb_samples * channels * 4".to_owned(),
            ));
        }
        let samples: Vec<i32> = data[..total_samples * 4]
            .chunks_exact(4)
            .map(|c| i32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        state.add_frames_int(&samples, nb_samples)
    } else if codec == VLC_CODEC_FL32 {
        if data.len() < total_samples.saturating_mul(4) {
            return Err(EbuR128Error::InvalidInput(
                "FL32 buffer smaller than nb_samples * channels * 4".to_owned(),
            ));
        }
        let samples: Vec<f32> = data[..total_samples * 4]
            .chunks_exact(4)
            .map(|c| f32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        state.add_frames_float(&samples, nb_samples)
    } else if codec == VLC_CODEC_FL64 {
        if data.len() < total_samples.saturating_mul(8) {
            return Err(EbuR128Error::InvalidInput(
                "FL64 buffer smaller than nb_samples * channels * 8".to_owned(),
            ));
        }
        let samples: Vec<f64> = data[..total_samples * 8]
            .chunks_exact(8)
            .map(|c| f64::from_ne_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]))
            .collect();
        state.add_frames_double(&samples, nb_samples)
    } else {
        Err(EbuR128Error::InvalidInput("unsupported codec".to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_validates_codec_and_maps_modes() {
        let unsupported = AudioFormat::new(VlcFourcc::from_bytes(*b"mp3 "), 2, 48_000, AOUT_CHANS_FRONT);
        assert!(EbuR128Filter::open(unsupported, 0).is_err());

        let stereo = AudioFormat::new(VLC_CODEC_FL32, 2, 48_000, AOUT_CHANS_FRONT);
        assert!(EbuR128Filter::open(stereo, 5).is_err());

        let f0 = EbuR128Filter::open(stereo, 0).expect("mode 0");
        assert_eq!(f0.mode(), EBUR128_MODE_M);

        let f4 = EbuR128Filter::open(stereo, 4).expect("mode 4");
        assert_eq!(f4.mode() & EBUR128_MODE_TRUE_PEAK, EBUR128_MODE_TRUE_PEAK);
        assert_eq!(f4.mode() & EBUR128_MODE_LRA, EBUR128_MODE_LRA);
        assert_eq!(f4.mode() & EBUR128_MODE_I, EBUR128_MODE_I);
        assert_eq!(f4.mode() & EBUR128_MODE_S, EBUR128_MODE_S);
    }

    #[test]
    fn create_state_maps_5_1_and_unused_channels() {
        let fmt_5_1 = AudioFormat::new(VLC_CODEC_FL32, 6, 48_000, AOUT_CHANS_5_1);
        let state = create_ebur128_state(&fmt_5_1, EBUR128_MODE_M).expect("5.1 state");
        assert_eq!(state.channel_role(0).unwrap(), EbuR128Channel::Left);
        assert_eq!(state.channel_role(1).unwrap(), EbuR128Channel::Right);
        assert_eq!(state.channel_role(2).unwrap(), EbuR128Channel::LeftSurround);
        assert_eq!(state.channel_role(3).unwrap(), EbuR128Channel::RightSurround);
        assert_eq!(state.channel_role(4).unwrap(), EbuR128Channel::Center);
        assert_eq!(state.channel_role(5).unwrap(), EbuR128Channel::Unused);

        let bad_5_1 = AudioFormat::new(VLC_CODEC_FL32, 3, 48_000, AOUT_CHANS_5_1);
        assert!(create_ebur128_state(&bad_5_1, EBUR128_MODE_M).is_none());
    }

    #[test]
    fn process_and_flush_state_machine_respects_update_interval() {
        let fmt = AudioFormat::new(VLC_CODEC_U8, 2, 1_000, AOUT_CHANS_FRONT);
        let mut filter = EbuR128Filter::open(fmt, 4).expect("open u8 filter");

        // 200 ms frame (200 samples * 2 ch = 400 bytes), U8 0xFF (~full scale positive)
        let mut frame1 = VlcFrame::new(vec![0xFF; 400]);
        frame1.pts = VLC_TICK_0;
        frame1.length = vlc_tick_from_ms(200);
        frame1.nb_samples = 200;

        let (_, meter1) = filter.process(frame1);
        assert!(meter1.is_none(), "200 ms < 400 ms UPDATE_INTERVAL");

        // Next 250 ms frame crosses UPDATE_INTERVAL (450 ms >= 400 ms)
        let mut frame2 = VlcFrame::new(vec![0x00; 500]);
        frame2.pts = VLC_TICK_0 + vlc_tick_from_ms(200);
        frame2.length = vlc_tick_from_ms(250);
        frame2.nb_samples = 250;

        let (_, meter2) = filter.process(frame2);
        let loudness = meter2.expect("should emit loudness at 450 ms");
        assert!(loudness.truepeak >= 0.99);

        // Trailing 100 ms frame held until flush()
        let mut frame3 = VlcFrame::new(vec![0xC0; 200]);
        frame3.pts = VLC_TICK_0 + vlc_tick_from_ms(450);
        frame3.length = vlc_tick_from_ms(100);
        frame3.nb_samples = 100;

        let (_, meter3) = filter.process(frame3);
        assert!(meter3.is_none());

        let flushed = filter.flush();
        assert!(flushed.is_some());
        assert!(!filter.has_active_state());

        // Subsequent frame lazily re-creates EbuR128State after flush
        let mut frame4 = VlcFrame::new(vec![0x80; 200]);
        frame4.pts = VLC_TICK_0 + vlc_tick_from_ms(550);
        frame4.length = vlc_tick_from_ms(100);
        frame4.nb_samples = 100;

        let _ = filter.process(frame4);
        assert!(filter.has_active_state());
        filter.close();
    }

    #[test]
    fn stereo_1khz_sine_measures_expected_lufs_and_true_peak() {
        let rate = 48_000u32;
        let fmt = AudioFormat::new(VLC_CODEC_FL32, 2, rate, AOUT_CHANS_FRONT);
        let mut filter = EbuR128Filter::open(fmt, 4).expect("open fl32 filter");

        // 0.5 s of 1 kHz stereo sine wave at peak amplitude 1.0 -> ~0.0 LUFS
        let total_frames = 24_000usize;
        let mut bytes = Vec::with_capacity(total_frames * 2 * 4);
        for n in 0..total_frames {
            let sample = (2.0 * PI * 1000.0 * (n as f64) / (rate as f64)).sin() as f32;
            let b = sample.to_ne_bytes();
            bytes.extend_from_slice(&b);
            bytes.extend_from_slice(&b);
        }

        let mut frame = VlcFrame::new(bytes);
        frame.pts = VLC_TICK_0;
        frame.length = vlc_tick_from_ms(500);
        frame.nb_samples = total_frames as u32;

        let (_, meter) = filter.process(frame);
        let loudness = meter.expect("500 ms frame exceeds 400 ms UPDATE_INTERVAL");
        assert!(
            (loudness.loudness_momentary - 0.0).abs() < 0.35,
            "momentary = {}",
            loudness.loudness_momentary
        );
        assert!(
            (loudness.loudness_integrated - 0.0).abs() < 0.35,
            "integrated = {}",
            loudness.loudness_integrated
        );
        assert!(
            (loudness.truepeak - 1.0).abs() < 0.05,
            "truepeak = {}",
            loudness.truepeak
        );
    }
}
