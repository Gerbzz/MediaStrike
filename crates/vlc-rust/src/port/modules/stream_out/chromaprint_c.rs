//! Pure-Rust port of `videolan/vlc` `modules/stream_out/chromaprint.c`
//! and `modules/stream_out/chromaprint_data.h`.
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2012 VLC authors and VideoLAN
//! - Licensed under the GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`).
//!
//! Implements the Chromaprint stream-output (`sout output`) module state machine
//! (`Open`, `Add`, `Del`, `Send`, `Finish`, `Close`), input format validation
//! (`s16l`/`s16n`, 1 or 2 channels), sample counting and duration capping, plus
//! a self-contained pure-Rust acoustic Chromaprint context.

use std::f64::consts::PI;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Module identifier (`add_shortcut("chromaprint")`).
pub const MODULE_NAME: &str = "chromaprint";
/// Module description (`set_description("Chromaprint stream output")`).
pub const MODULE_DESCRIPTION: &str = "Chromaprint stream output";
/// Module capability (`set_capability("sout output", 0)`).
pub const MODULE_CAPABILITY: &str = "sout output";
/// Module capability priority score.
pub const MODULE_SCORE: i32 = 0;

/// Option text for `"duration"`.
pub const DURATION_TEXT: &str = "Duration of the fingerprinting";
/// Long option description for `"duration"`.
pub const DURATION_LONGTEXT: &str = "Default: 90sec";
/// Default fingerprinting duration in seconds (`add_integer("duration", 90, ...)`).
pub const DEFAULT_DURATION_SEC: u32 = 90;

/// Bytes per 16-bit PCM sample per channel (`#define BYTESPERSAMPLE 2`).
pub const BYTESPERSAMPLE: usize = 2;

/// Little-endian signed 16-bit PCM FourCC (`VLC_CODEC_S16L`).
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
/// Big-endian signed 16-bit PCM FourCC (`VLC_CODEC_S16B`).
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
/// Native-endian signed 16-bit PCM FourCC (`VLC_CODEC_S16N`).
pub const VLC_CODEC_S16N: VlcFourcc = if cfg!(target_endian = "big") {
    VLC_CODEC_S16B
} else {
    VLC_CODEC_S16L
};

/// Internal Chromaprint analysis sample rate in Hz.
const CHROMAPRINT_SAMPLE_RATE: u32 = 11_025;
/// Internal Chromaprint analysis frame length in samples.
const CHROMAPRINT_FRAME_SIZE: usize = 4_096;
/// Internal Chromaprint frame hop size in samples (1/3 of frame size).
const CHROMAPRINT_FRAME_HOP: usize = 1_365;
/// Number of chroma pitch classes (C through B).
const NUM_CHROMA_BINS: usize = 12;

/// Pure-Rust Chromaprint library version string (`chromaprint_get_version`).
pub const CHROMAPRINT_VERSION: &str = "1.5.1-pure-rust";

/// Returns the pure-Rust Chromaprint implementation version string.
pub const fn chromaprint_get_version() -> &'static str {
    CHROMAPRINT_VERSION
}

/// Chromaprint fingerprinting algorithm selector (`ChromaprintAlgorithm`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum ChromaprintAlgorithm {
    Test1 = 0,
    #[default]
    Test2 = 1,
    Test3 = 2,
    Test4 = 3,
    Test5 = 4,
}

/// Default Chromaprint algorithm (`CHROMAPRINT_ALGORITHM_DEFAULT`).
pub const CHROMAPRINT_ALGORITHM_DEFAULT: ChromaprintAlgorithm = ChromaprintAlgorithm::Test2;

/// Fingerprint result holder (`chromaprint_fingerprint_t` from `chromaprint_data.h`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChromaprintFingerprint {
    /// Encoded Chromaprint fingerprint string (`psz_fingerprint`).
    pub psz_fingerprint: Option<String>,
    /// Total observed audio duration in whole seconds (`i_duration`).
    pub i_duration: u32,
}

/// Elementary stream audio format subset inspected by `Add` (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioEsFormat {
    /// Stream category (`p_fmt->i_cat`).
    pub i_cat: EsCategory,
    /// Codec FourCC (`p_fmt->i_codec`).
    pub i_codec: VlcFourcc,
    /// Audio channel count (`p_fmt->audio.i_channels`).
    pub i_channels: u32,
    /// Audio sample rate in Hz (`p_fmt->audio.i_rate`).
    pub i_rate: u32,
}

impl AudioEsFormat {
    /// Constructs a native signed 16-bit PCM audio format.
    pub fn s16n(sample_rate: u32, channels: u32) -> Self {
        Self {
            i_cat: EsCategory::Audio,
            i_codec: VLC_CODEC_S16N,
            i_channels: channels,
            i_rate: sample_rate,
        }
    }
}

/// Opaque stream track handle returned by `Add` (`void *` / `sout_stream_id_sys_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SoutStreamId(pub u64);

/// Per-stream state (`struct sout_stream_id_sys_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoutStreamIdSys {
    /// Remaining samples per channel to feed (`i_samples`).
    pub i_samples: i64,
    /// Audio channel count (`i_channels`).
    pub i_channels: u32,
    /// Audio sample rate in Hz (`i_samplerate`).
    pub i_samplerate: u32,
}

/// Configuration parameters for opening the Chromaprint sout module.
#[derive(Debug, Clone)]
pub struct ChromaprintConfig {
    /// Duration limit in seconds (`"duration"`, default 90).
    pub duration: u32,
    /// Shared fingerprint output holder (`"fingerprint-data"`).
    pub fingerprint_data: Option<Arc<Mutex<ChromaprintFingerprint>>>,
}

impl Default for ChromaprintConfig {
    fn default() -> Self {
        Self {
            duration: DEFAULT_DURATION_SEC,
            fingerprint_data: None,
        }
    }
}

/// URL-safe Base64 alphabet used by Chromaprint encoded fingerprints.
const BASE64_URL_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// 24 musical reference frequencies spanning two octaves (C2..B3) folded into 12 chroma bins.
const CHROMA_FREQS_HZ: [f64; 24] = [
    65.40639, 69.29566, 73.41619, 77.78175, 82.40689, 87.30706, 92.49861, 97.99886, 103.82617,
    110.00000, 116.54094, 123.47083, 130.81278, 138.59132, 146.83238, 155.56349, 164.81378,
    174.61412, 184.99721, 195.99772, 207.65235, 220.00000, 233.08188, 246.94165,
];

/// Gray-coded 2-bit quantizer (`(0, 1, 3, 2)`).
#[inline]
const fn gray_code_2bit(level: u32) -> u32 {
    match level {
        0 => 0,
        1 => 1,
        2 => 3,
        _ => 2,
    }
}

/// Self-contained pure-Rust Chromaprint context (`ChromaprintContext`).
#[derive(Debug, Clone)]
pub struct ChromaprintContext {
    algorithm: ChromaprintAlgorithm,
    started: bool,
    finished: bool,
    input_sample_rate: u32,
    num_channels: u32,
    resample_step: f64,
    resample_phase: f64,
    prev_mono: f64,
    has_prev_mono: bool,
    total_resampled: u64,
    frame_ring: Vec<f64>,
    hann_window: Vec<f64>,
    goertzel_coeffs: [f64; 24],
    prev_chroma: [f64; NUM_CHROMA_BINS],
    has_prev_chroma: bool,
    raw_fingerprint: Vec<u32>,
    encoded_fingerprint: Option<String>,
}

impl ChromaprintContext {
    /// Creates a new Chromaprint context (`chromaprint_new`).
    pub fn new(algorithm: ChromaprintAlgorithm) -> Self {
        let mut hann_window = Vec::with_capacity(CHROMAPRINT_FRAME_SIZE);
        let denom = (CHROMAPRINT_FRAME_SIZE - 1) as f64;
        for i in 0..CHROMAPRINT_FRAME_SIZE {
            let w = 0.5 * (1.0 - (2.0 * PI * (i as f64) / denom).cos());
            hann_window.push(w);
        }

        let mut goertzel_coeffs = [0.0_f64; 24];
        for (idx, &freq) in CHROMA_FREQS_HZ.iter().enumerate() {
            let omega = 2.0 * PI * freq / (CHROMAPRINT_SAMPLE_RATE as f64);
            goertzel_coeffs[idx] = 2.0 * omega.cos();
        }

        Self {
            algorithm,
            started: false,
            finished: false,
            input_sample_rate: 0,
            num_channels: 0,
            resample_step: 1.0,
            resample_phase: 0.0,
            prev_mono: 0.0,
            has_prev_mono: false,
            total_resampled: 0,
            frame_ring: Vec::with_capacity(CHROMAPRINT_FRAME_SIZE * 2),
            hann_window,
            goertzel_coeffs,
            prev_chroma: [0.0; NUM_CHROMA_BINS],
            has_prev_chroma: false,
            raw_fingerprint: Vec::new(),
            encoded_fingerprint: None,
        }
    }

    /// Returns the configured algorithm.
    pub const fn algorithm(&self) -> ChromaprintAlgorithm {
        self.algorithm
    }

    /// Starts or restarts fingerprinting for the given sample rate and channels (`chromaprint_start`).
    pub fn start(&mut self, sample_rate: u32, num_channels: u32) -> bool {
        if sample_rate == 0 || num_channels == 0 || num_channels > 2 {
            return false;
        }
        self.started = true;
        self.finished = false;
        self.input_sample_rate = sample_rate;
        self.num_channels = num_channels;
        self.resample_step = (sample_rate as f64) / (CHROMAPRINT_SAMPLE_RATE as f64);
        self.resample_phase = 0.0;
        self.prev_mono = 0.0;
        self.has_prev_mono = false;
        self.total_resampled = 0;
        self.frame_ring.clear();
        self.prev_chroma = [0.0; NUM_CHROMA_BINS];
        self.has_prev_chroma = false;
        self.raw_fingerprint.clear();
        self.encoded_fingerprint = None;
        true
    }

    /// Feeds interleaved signed 16-bit PCM samples into the context (`chromaprint_feed`).
    pub fn feed(&mut self, data: &[i16]) -> bool {
        if !self.started || self.finished || self.num_channels == 0 {
            return false;
        }
        if data.is_empty() {
            return true;
        }

        let channels = self.num_channels as usize;
        for frame in data.chunks_exact(channels) {
            let mono = if channels == 1 {
                (frame[0] as f64) / 32_768.0
            } else {
                ((frame[0] as i32 + frame[1] as i32) as f64) / 65_536.0
            };
            self.push_mono_sample(mono);
        }

        self.process_ready_frames();
        true
    }

    /// Finalizes fingerprinting and encodes the compressed fingerprint string (`chromaprint_finish`).
    pub fn finish(&mut self) -> bool {
        if !self.started {
            return false;
        }
        if self.finished {
            return self.encoded_fingerprint.is_some();
        }

        self.process_ready_frames();

        // If at least some audio was fed but fewer than one full frame accumulated,
        // zero-pad the remainder to emit one deterministic summary subfingerprint.
        if self.raw_fingerprint.is_empty() && self.total_resampled > 0 {
            let mut padded = Vec::with_capacity(CHROMAPRINT_FRAME_SIZE);
            padded.extend_from_slice(&self.frame_ring);
            padded.resize(CHROMAPRINT_FRAME_SIZE, 0.0);
            let subfp = self.compute_subfingerprint(&padded);
            self.raw_fingerprint.push(subfp);
        }

        self.finished = true;
        if self.raw_fingerprint.is_empty() {
            self.encoded_fingerprint = None;
            return false;
        }

        self.encoded_fingerprint = Some(encode_chromaprint_base64(
            self.algorithm,
            &self.raw_fingerprint,
        ));
        true
    }

    /// Returns the encoded fingerprint string if `finish()` succeeded (`chromaprint_get_fingerprint`).
    pub fn get_fingerprint(&self) -> Option<&str> {
        self.encoded_fingerprint.as_deref()
    }

    /// Returns the raw 32-bit subfingerprint sequence (`chromaprint_get_raw_fingerprint`).
    pub fn get_raw_fingerprint(&self) -> Option<&[u32]> {
        if self.finished && !self.raw_fingerprint.is_empty() {
            Some(&self.raw_fingerprint)
        } else {
            None
        }
    }

    fn push_mono_sample(&mut self, mono: f64) {
        if !self.has_prev_mono {
            self.prev_mono = mono;
            self.has_prev_mono = true;
            self.frame_ring.push(mono);
            self.total_resampled += 1;
            return;
        }

        // Linear-interpolation resampling from `input_sample_rate` to `11025 Hz`.
        // `resample_phase` tracks position within `[prev_mono, mono]` where 0.0 is `prev_mono`
        // and 1.0 is `mono`.
        while self.resample_phase <= 1.0 {
            let interp = self.prev_mono + (mono - self.prev_mono) * self.resample_phase;
            self.frame_ring.push(interp);
            self.total_resampled += 1;
            self.resample_phase += self.resample_step;
        }
        self.resample_phase -= 1.0;
        self.prev_mono = mono;
    }

    fn process_ready_frames(&mut self) {
        while self.frame_ring.len() >= CHROMAPRINT_FRAME_SIZE {
            let subfp = Self::compute_subfingerprint_window(
                &self.goertzel_coeffs,
                &self.hann_window,
                &mut self.prev_chroma,
                &mut self.has_prev_chroma,
                &self.frame_ring[..CHROMAPRINT_FRAME_SIZE],
            );
            self.raw_fingerprint.push(subfp);
            self.frame_ring.drain(..CHROMAPRINT_FRAME_HOP);
        }
    }

    fn compute_subfingerprint(&mut self, window_samples: &[f64]) -> u32 {
        Self::compute_subfingerprint_window(
            &self.goertzel_coeffs,
            &self.hann_window,
            &mut self.prev_chroma,
            &mut self.has_prev_chroma,
            window_samples,
        )
    }

    fn compute_subfingerprint_window(
        goertzel_coeffs: &[f64; 24],
        hann_window: &[f64],
        prev_chroma: &mut [f64; NUM_CHROMA_BINS],
        has_prev_chroma: &mut bool,
        window_samples: &[f64],
    ) -> u32 {
        let mut chroma = [0.0_f64; NUM_CHROMA_BINS];

        for (osc_idx, &coeff) in goertzel_coeffs.iter().enumerate() {
            let mut s1 = 0.0_f64;
            let mut s2 = 0.0_f64;
            for i in 0..CHROMAPRINT_FRAME_SIZE {
                let x = window_samples[i] * hann_window[i];
                let s0 = x + coeff * s1 - s2;
                s2 = s1;
                s1 = s0;
            }
            let power = (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0);
            chroma[osc_idx % NUM_CHROMA_BINS] += (1.0 + power).ln();
        }

        // Normalize chroma vector energy to keep features gain-invariant.
        let sum: f64 = chroma.iter().sum();
        if sum > 1e-12 {
            for bin in &mut chroma {
                *bin /= sum;
            }
        }

        let prev = if *has_prev_chroma {
            *prev_chroma
        } else {
            chroma
        };

        // Derive 16 2-bit Gray-coded classifiers (32 bits total) from circular chroma contrasts
        // and temporal chroma deltas.
        let mut word: u32 = 0;
        for c in 0..16 {
            let b0 = c % NUM_CHROMA_BINS;
            let b1 = (c + 1) % NUM_CHROMA_BINS;
            let b2 = (c + 4) % NUM_CHROMA_BINS;
            let val = if c < 12 {
                (chroma[b0] - chroma[b1]) + 0.5 * (chroma[b0] - prev[b0])
            } else {
                (chroma[b0] + chroma[b1]) - (chroma[b2] + prev[b2])
            };

            let level = if val < -0.02 {
                0
            } else if val < 0.0 {
                1
            } else if val < 0.02 {
                2
            } else {
                3
            };
            word |= gray_code_2bit(level) << (c * 2);
        }

        *prev_chroma = chroma;
        *has_prev_chroma = true;
        word
    }
}

/// Encodes algorithm metadata and raw 32-bit subfingerprints into a URL-safe Base64 string.
fn encode_chromaprint_base64(algorithm: ChromaprintAlgorithm, raw: &[u32]) -> String {
    let mut bytes = Vec::with_capacity(4 + raw.len() * 4);
    let len = raw.len().min(0x00FF_FFFF) as u32;
    bytes.push(algorithm as u8);
    bytes.push(((len >> 16) & 0xFF) as u8);
    bytes.push(((len >> 8) & 0xFF) as u8);
    bytes.push((len & 0xFF) as u8);

    let mut prev = 0_u32;
    for &word in raw {
        let delta = word ^ prev;
        prev = word;
        bytes.extend_from_slice(&delta.to_le_bytes());
    }

    base64_url_encode(&bytes)
}

fn base64_url_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let mut idx = 0;
    while idx + 3 <= input.len() {
        let n = ((input[idx] as usize) << 16)
            | ((input[idx + 1] as usize) << 8)
            | (input[idx + 2] as usize);
        out.push(BASE64_URL_ALPHABET[(n >> 18) & 0x3F] as char);
        out.push(BASE64_URL_ALPHABET[(n >> 12) & 0x3F] as char);
        out.push(BASE64_URL_ALPHABET[(n >> 6) & 0x3F] as char);
        out.push(BASE64_URL_ALPHABET[n & 0x3F] as char);
        idx += 3;
    }

    let rem = input.len() - idx;
    if rem == 1 {
        let n = (input[idx] as usize) << 16;
        out.push(BASE64_URL_ALPHABET[(n >> 18) & 0x3F] as char);
        out.push(BASE64_URL_ALPHABET[(n >> 12) & 0x3F] as char);
    } else if rem == 2 {
        let n = ((input[idx] as usize) << 16) | ((input[idx + 1] as usize) << 8);
        out.push(BASE64_URL_ALPHABET[(n >> 18) & 0x3F] as char);
        out.push(BASE64_URL_ALPHABET[(n >> 12) & 0x3F] as char);
        out.push(BASE64_URL_ALPHABET[(n >> 6) & 0x3F] as char);
    }
    out
}

/// Chromaprint stream-output instance (`sout_stream_t` + `sout_stream_sys_t`).
#[derive(Debug)]
pub struct ChromaprintSoutStream {
    i_duration: u32,
    i_total_samples: u64,
    b_finished: bool,
    b_done: bool,
    p_chromaprint_ctx: ChromaprintContext,
    id: Option<(SoutStreamId, SoutStreamIdSys)>,
    next_id: u64,
    p_data: Arc<Mutex<ChromaprintFingerprint>>,
    logs: Vec<String>,
}

impl ChromaprintSoutStream {
    /// Opens the Chromaprint stream output (`Open`).
    ///
    /// Returns `VlcError::InvalidArg` (`VLC_EINVAL`) if `config.fingerprint_data`
    /// is not provided.
    pub fn open(config: ChromaprintConfig) -> VlcResult<Self> {
        let p_data = config.fingerprint_data.ok_or_else(|| {
            VlcError::InvalidArg("Fingerprint data holder not set".to_string())
        })?;

        let mut logs = Vec::new();
        logs.push(format!("chromaprint version {}", chromaprint_get_version()));

        let p_chromaprint_ctx = ChromaprintContext::new(CHROMAPRINT_ALGORITHM_DEFAULT);

        Ok(Self {
            i_duration: config.duration,
            i_total_samples: 0,
            b_finished: false,
            b_done: false,
            p_chromaprint_ctx,
            id: None,
            next_id: 1,
            p_data,
            logs,
        })
    }

    /// Registers an elementary stream (`Add`).
    ///
    /// Accepts only the first `EsCategory::Audio` stream using `VLC_CODEC_S16N`
    /// with 1 or 2 channels (`i_channels <= 2`) and a valid non-zero sample rate.
    pub fn add(&mut self, p_fmt: &AudioEsFormat, _es_id: Option<&str>) -> Option<SoutStreamId> {
        if p_fmt.i_cat == EsCategory::Audio && self.id.is_none() {
            if p_fmt.i_codec != VLC_CODEC_S16N || p_fmt.i_channels > 2 {
                self.logs
                    .push("bad input format: need s16l, 1 or 2 channels".to_string());
                return None;
            }

            let i_channels = p_fmt.i_channels;
            let i_samplerate = p_fmt.i_rate;
            let i_samples = (self.i_duration as i64).saturating_mul(i_samplerate as i64);

            if !self.p_chromaprint_ctx.start(i_samplerate, i_channels) {
                self.logs.push(format!(
                    "Failed starting chromaprint on {}Hz {}ch samples",
                    i_samplerate, i_channels
                ));
                return None;
            }

            let stream_id = SoutStreamId(self.next_id);
            self.next_id += 1;
            self.id = Some((
                stream_id,
                SoutStreamIdSys {
                    i_samples,
                    i_channels,
                    i_samplerate,
                },
            ));
            self.logs.push(format!(
                "Starting chromaprint on {}Hz {}ch samples",
                i_samplerate, i_channels
            ));
            return Some(stream_id);
        }

        None
    }

    /// Removes a previously added elementary stream (`Del`).
    pub fn del(&mut self, id: SoutStreamId) {
        self.finish();
        if self.id.as_ref().map(|(sid, _)| *sid) == Some(id) {
            self.id = None;
        }
    }

    /// Feeds a chain of `VlcFrame` buffers (`Send`).
    ///
    /// Frames belonging to an unrecognized or already-removed stream ID are
    /// silently dropped while returning `Ok(())`.
    pub fn send(&mut self, id: SoutStreamId, frames: Vec<VlcFrame>) -> VlcResult<()> {
        for frame in frames {
            self.send_frame(id, frame)?;
        }
        Ok(())
    }

    /// Feeds a single `VlcFrame` buffer (`Send` single-block step).
    pub fn send_frame(&mut self, id: SoutStreamId, frame: VlcFrame) -> VlcResult<()> {
        let Some((active_id, id_sys)) = self.id.as_mut() else {
            return Ok(());
        };
        if *active_id != id {
            return Ok(());
        }

        let channels = id_sys.i_channels as usize;
        if channels == 0 {
            return Ok(());
        }

        let i_samples = frame.data.len() / (BYTESPERSAMPLE * channels);
        self.i_total_samples = self.i_total_samples.saturating_add(i_samples as u64);

        if !self.b_finished && id_sys.i_samples > 0 && !frame.data.is_empty() {
            let pcm_samples = decode_s16n_samples(&frame.data);
            if !self.p_chromaprint_ctx.feed(&pcm_samples) {
                self.logs.push("feed error".to_string());
            }
            id_sys.i_samples = id_sys.i_samples.saturating_sub(i_samples as i64);
            if id_sys.i_samples < 1 && !self.b_finished {
                self.b_finished = true;
                self.logs
                    .push("Fingerprint collection finished".to_string());
            }
        }

        Ok(())
    }

    /// Finalizes fingerprint computation and populates the shared fingerprint holder (`Finish`).
    pub fn finish(&mut self) {
        if self.b_finished && self.p_chromaprint_ctx.finish() {
            if let Some(fp) = self.p_chromaprint_ctx.get_fingerprint() {
                let samplerate = self
                    .id
                    .as_ref()
                    .map(|(_, s)| s.i_samplerate)
                    .filter(|&r| r > 0)
                    .unwrap_or(self.p_chromaprint_ctx.input_sample_rate.max(1));
                let duration_sec = (self.i_total_samples / (samplerate as u64))
                    .min(u32::MAX as u64) as u32;
                let fp_owned = fp.to_string();

                let mut guard = self.p_data.lock().unwrap_or_else(|e| e.into_inner());
                guard.i_duration = duration_sec;
                guard.psz_fingerprint = Some(fp_owned.clone());

                self.logs.push(format!(
                    "DURATION={};FINGERPRINT={}",
                    guard.i_duration, fp_owned
                ));
            }
        } else {
            self.logs.push(format!(
                "Cannot create {}s fingerprint (not enough samples?)",
                self.i_duration
            ));
        }

        self.b_done = true;
        self.logs.push("Fingerprinting finished".to_string());
    }

    /// Closes the stream output, ensuring `Finish` runs if not already completed (`Close`).
    pub fn close(mut self) -> Arc<Mutex<ChromaprintFingerprint>> {
        if !self.b_done {
            self.finish();
        }
        self.p_data.clone()
    }

    /// Returns whether target fingerprint collection duration has been reached.
    pub const fn is_finished(&self) -> bool {
        self.b_finished
    }

    /// Returns whether `Finish` has been executed.
    pub const fn is_done(&self) -> bool {
        self.b_done
    }

    /// Returns total per-channel audio samples observed across `Send` calls.
    pub const fn total_samples(&self) -> u64 {
        self.i_total_samples
    }

    /// Returns configured target fingerprinting duration in seconds.
    pub const fn target_duration_sec(&self) -> u32 {
        self.i_duration
    }

    /// Returns recorded module diagnostic log lines.
    pub fn logs(&self) -> &[String] {
        &self.logs
    }
}

impl Drop for ChromaprintSoutStream {
    fn drop(&mut self) {
        if !self.b_done {
            self.finish();
        }
    }
}

/// Decodes raw native-endian `s16n` PCM bytes into `Vec<i16>` samples.
fn decode_s16n_samples(bytes: &[u8]) -> Vec<i16> {
    bytes
        .chunks_exact(BYTESPERSAMPLE)
        .map(|chunk| {
            let pair = [chunk[0], chunk[1]];
            if cfg!(target_endian = "big") {
                i16::from_be_bytes(pair)
            } else {
                i16::from_le_bytes(pair)
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_sine_s16n_frame(sample_rate: u32, channels: u32, freq_hz: f64, num_frames: usize) -> VlcFrame {
        let mut bytes = Vec::with_capacity(num_frames * (channels as usize) * BYTESPERSAMPLE);
        for i in 0..num_frames {
            let t = (i as f64) / (sample_rate as f64);
            let sample = ((2.0 * PI * freq_hz * t).sin() * 16_000.0) as i16;
            let raw = if cfg!(target_endian = "big") {
                sample.to_be_bytes()
            } else {
                sample.to_le_bytes()
            };
            for _ in 0..channels {
                bytes.extend_from_slice(&raw);
            }
        }
        VlcFrame::new(bytes)
    }

    #[test]
    fn open_requires_fingerprint_data_holder() {
        let err = ChromaprintSoutStream::open(ChromaprintConfig::default()).unwrap_err();
        assert_eq!(
            err,
            VlcError::InvalidArg("Fingerprint data holder not set".to_string())
        );
    }

    #[test]
    fn add_rejects_non_audio_bad_codec_and_too_many_channels() {
        let holder = Arc::new(Mutex::new(ChromaprintFingerprint::default()));
        let mut stream = ChromaprintSoutStream::open(ChromaprintConfig {
            duration: 1,
            fingerprint_data: Some(holder),
        })
        .unwrap();

        let video_fmt = AudioEsFormat {
            i_cat: EsCategory::Video,
            i_codec: VLC_CODEC_S16N,
            i_channels: 2,
            i_rate: 44_100,
        };
        assert!(stream.add(&video_fmt, None).is_none());

        let float_fmt = AudioEsFormat {
            i_cat: EsCategory::Audio,
            i_codec: VlcFourcc::from_bytes(*b"f32l"),
            i_channels: 2,
            i_rate: 44_100,
        };
        assert!(stream.add(&float_fmt, None).is_none());

        let surround_fmt = AudioEsFormat::s16n(44_100, 6);
        assert!(stream.add(&surround_fmt, None).is_none());

        let zero_rate_fmt = AudioEsFormat::s16n(0, 2);
        assert!(stream.add(&zero_rate_fmt, None).is_none());

        let valid_fmt = AudioEsFormat::s16n(11_025, 2);
        let first_id = stream.add(&valid_fmt, Some("audio-0"));
        assert!(first_id.is_some());
        // Second audio ES is ignored while first is active.
        assert!(stream.add(&valid_fmt, Some("audio-1")).is_none());
    }

    #[test]
    fn send_collects_fingerprint_and_computes_duration_on_finish() {
        let holder = Arc::new(Mutex::new(ChromaprintFingerprint::default()));
        let mut stream = ChromaprintSoutStream::open(ChromaprintConfig {
            duration: 1,
            fingerprint_data: Some(Arc::clone(&holder)),
        })
        .unwrap();

        let fmt = AudioEsFormat::s16n(11_025, 2);
        let id = stream.add(&fmt, Some("main")).unwrap();

        // Feed 1.5 seconds of stereo 440 Hz PCM in two buffers plus one frame for an unknown ID.
        let frame_a = make_sine_s16n_frame(11_025, 2, 440.0, 8_000);
        let frame_b = make_sine_s16n_frame(11_025, 2, 440.0, 8_537);
        let unknown_frame = make_sine_s16n_frame(11_025, 2, 880.0, 1_000);

        stream.send(SoutStreamId(999), vec![unknown_frame]).unwrap();
        assert_eq!(stream.total_samples(), 0);

        stream.send(id, vec![frame_a, frame_b]).unwrap();
        assert!(stream.is_finished());
        assert_eq!(stream.total_samples(), 16_537);

        stream.del(id);
        assert!(stream.is_done());

        let res = stream.close();
        let locked = res.lock().unwrap();
        assert_eq!(locked.i_duration, 1);
        let fp = locked.psz_fingerprint.as_deref().unwrap();
        assert!(!fp.is_empty());
        assert!(fp.bytes().all(|b| BASE64_URL_ALPHABET.contains(&b)));
    }

    #[test]
    fn insufficient_samples_yields_empty_fingerprint() {
        let holder = Arc::new(Mutex::new(ChromaprintFingerprint::default()));
        let mut stream = ChromaprintSoutStream::open(ChromaprintConfig {
            duration: 5,
            fingerprint_data: Some(Arc::clone(&holder)),
        })
        .unwrap();

        let fmt = AudioEsFormat::s16n(8_000, 1);
        let id = stream.add(&fmt, None).unwrap();

        let short_frame = make_sine_s16n_frame(8_000, 1, 220.0, 2_000);
        stream.send_frame(id, short_frame).unwrap();
        assert!(!stream.is_finished());

        let res = stream.close();
        let locked = res.lock().unwrap();
        assert_eq!(locked.psz_fingerprint, None);
        assert_eq!(locked.i_duration, 0);
    }
}
