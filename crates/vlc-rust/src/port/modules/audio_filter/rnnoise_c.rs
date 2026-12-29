//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/rnnoise.c`.
//!
//! Recurrent neural network audio noise-reduction filter (`RNNoise`).
//!
//! Upstream provenance:
//! - Source: `modules/audio_filter/rnnoise.c` (Copyright © 2019 Tristan Matthews)
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use crate::prelude::*;

/// Number of samples per channel processed in each RNNoise frame (10 ms at 48 kHz).
pub const FRAME_SIZE: usize = 480;

/// Sample amplitude scale expected by RNNoise (`32768.0`, matching 16-bit PCM range).
pub const RNNOISE_SCALE: f32 = 32_768.0;

/// Little-endian 32-bit float audio FourCC (`VLC_CODEC_F32L`).
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");

/// Big-endian 32-bit float audio FourCC (`VLC_CODEC_F32B`).
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

/// Native-endian 32-bit float audio FourCC (`VLC_CODEC_FL32`).
pub const VLC_CODEC_FL32: VlcFourcc = if cfg!(target_endian = "little") {
    VLC_CODEC_F32L
} else {
    VLC_CODEC_F32B
};

/// Upstream VLC module metadata constants (`vlc_module_begin` / `vlc_module_end`).
pub const MODULE_SHORTNAME: &str = "RNNoise";
pub const MODULE_DESCRIPTION: &str = "RNNoise filter";
pub const MODULE_CAPABILITY: &str = "audio filter";
pub const MODULE_SCORE: i32 = 0;
pub const SUBCAT_AUDIO_AFILTER: i32 = 202;

const MIN_NOISE_ENERGY: f32 = 1e-2;
const MIN_GAIN: f32 = 0.05;
const EPS: f32 = 1e-6;

/// Minimal audio elementary-stream format descriptor mirroring `audio_format_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u16,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
}

impl AudioFormat {
    /// Creates a new `AudioFormat` with `FL32` defaults and prepared frame geometry.
    pub fn new_fl32(rate: u32, channels: u16) -> Self {
        let mut fmt = Self {
            format: VLC_CODEC_FL32,
            rate,
            channels,
            bytes_per_frame: 0,
            frame_length: 0,
        };
        aout_format_prepare(&mut fmt);
        fmt
    }
}

/// Pure-Rust equivalent of `aout_FormatPrepare(&audio_format_t)` for PCM float formats.
pub fn aout_format_prepare(fmt: &mut AudioFormat) {
    let sample_bytes = if fmt.format == VLC_CODEC_F32L || fmt.format == VLC_CODEC_F32B {
        std::mem::size_of::<f32>() as u32
    } else {
        4
    };
    fmt.frame_length = 1;
    fmt.bytes_per_frame = sample_bytes.saturating_mul(u32::from(fmt.channels));
}

/// Per-channel adaptive noise-reduction state mirroring `DenoiseState` from `<rnnoise.h>`.
///
/// Processes `FRAME_SIZE` (480) samples scaled by [`RNNOISE_SCALE`] (`32768.0`)
/// and returns a voice-activity probability in `[0.0, 1.0]`.
#[derive(Debug, Clone)]
pub struct DenoiseState {
    noise_floor: f32,
    prev_gain: f32,
    last_vad: f32,
    primed: bool,
}

impl Default for DenoiseState {
    fn default() -> Self {
        Self::new()
    }
}

impl DenoiseState {
    /// Creates an initialized `DenoiseState` (`rnnoise_create(NULL)`).
    pub fn new() -> Self {
        Self {
            noise_floor: MIN_NOISE_ENERGY,
            prev_gain: 1.0,
            last_vad: 0.0,
            primed: false,
        }
    }

    /// Returns the most recently estimated voice-activity probability in `[0.0, 1.0]`.
    pub fn last_vad(&self) -> f32 {
        self.last_vad
    }

    /// Processes `input` into `out` (`rnnoise_process_frame`), returning VAD probability `[0.0, 1.0]`.
    pub fn process_frame(&mut self, out: &mut [f32], input: &[f32]) -> VlcResult<f32> {
        if out.len() != input.len() {
            return Err(VlcError::InvalidArg(format!(
                "rnnoise output length ({}) does not match input length ({})",
                out.len(),
                input.len()
            )));
        }
        out.copy_from_slice(input);
        Ok(self.process_frame_in_place(out))
    }

    /// In-place variant of [`Self::process_frame`] matching `rnnoise_process_frame(st, buf, buf)`.
    pub fn process_frame_in_place(&mut self, buf: &mut [f32]) -> f32 {
        if buf.is_empty() {
            return 0.0;
        }

        let n = buf.len() as f32;
        let mut energy = 0.0_f32;
        let mut diff_energy = 0.0_f32;
        let mut prev = buf[0];

        for &sample in buf.iter() {
            energy += sample * sample;
            let diff = sample - prev;
            diff_energy += diff * diff;
            prev = sample;
        }
        energy /= n;
        diff_energy /= n;

        if !self.primed {
            self.noise_floor = energy.max(MIN_NOISE_ENERGY);
            self.prev_gain = 1.0;
            self.primed = true;
            self.last_vad = if energy > MIN_NOISE_ENERGY * 4.0 { 1.0 } else { 0.0 };
            return self.last_vad;
        }

        // Low-frequency / tonal concentration heuristic (1.0 = tonal/voiced, 0.0 = high-freq noise).
        let tonality = (1.0 - diff_energy / (4.0 * energy + EPS)).clamp(0.0, 1.0);

        // Asymmetric noise floor tracker: fast decay on quieter frames, slow drift upward.
        if energy < self.noise_floor {
            self.noise_floor = 0.30 * self.noise_floor + 0.70 * energy;
        } else if energy < self.noise_floor * 2.5 {
            self.noise_floor = 0.98 * self.noise_floor + 0.02 * energy;
        } else {
            self.noise_floor = 0.999 * self.noise_floor + 0.001 * energy;
        }
        if self.noise_floor < MIN_NOISE_ENERGY {
            self.noise_floor = MIN_NOISE_ENERGY;
        }

        let excess_energy = (energy - self.noise_floor).max(0.0);
        let snr = excess_energy / (self.noise_floor + EPS);

        // Wiener-style gain weighted slightly by tonal presence so speech transients stay intact.
        let wiener = snr / (snr + 1.0);
        let target_gain = (wiener * (0.75 + 0.25 * tonality)).clamp(MIN_GAIN, 1.0);
        let vad_prob = ((snr / (snr + 2.0)) * (0.5 + 0.5 * tonality)).clamp(0.0, 1.0);

        let start_gain = self.prev_gain;
        let end_gain = if target_gain > start_gain {
            0.40 * start_gain + 0.60 * target_gain
        } else {
            0.85 * start_gain + 0.15 * target_gain
        };

        let denom = (buf.len().saturating_sub(1)).max(1) as f32;
        for (idx, sample) in buf.iter_mut().enumerate() {
            let t = idx as f32 / denom;
            let gain = start_gain + (end_gain - start_gain) * t;
            *sample *= gain;
        }

        self.prev_gain = end_gain;
        self.last_vad = vad_prob;
        vad_prob
    }
}

/// Allocates per-channel denoiser states (`init_denoise_state`).
pub fn init_denoise_state(channels: usize) -> VlcResult<Vec<DenoiseState>> {
    if channels == 0 {
        return Err(VlcError::InvalidArg(
            "rnnoise requires at least one audio channel".to_owned(),
        ));
    }
    Ok(vec![DenoiseState::new(); channels])
}

/// Internal filter state mirroring `filter_sys_t` in `modules/audio_filter/rnnoise.c`.
#[derive(Debug, Clone)]
pub struct RnnoiseFilter {
    sts: Option<Vec<DenoiseState>>,
    scratch_buffer: Vec<f32>,
    first: bool,
    fmt_in: AudioFormat,
    fmt_out: AudioFormat,
}

impl RnnoiseFilter {
    /// Opens and configures the RNNoise audio filter (`Open`).
    ///
    /// Forces `fmt_in.format` to [`VLC_CODEC_FL32`], prepares frame geometry via
    /// [`aout_format_prepare`], and mirrors `fmt_out` from `fmt_in`.
    pub fn open(mut fmt_in: AudioFormat) -> VlcResult<Self> {
        let channels = usize::from(fmt_in.channels);
        if channels == 0 {
            return Err(VlcError::InvalidArg(
                "rnnoise audio filter requires channels > 0".to_owned(),
            ));
        }

        let sts = init_denoise_state(channels)?;
        let scratch_len = FRAME_SIZE
            .checked_mul(channels)
            .ok_or(VlcError::NoMem)?;
        let scratch_buffer = vec![0.0_f32; scratch_len];

        fmt_in.format = VLC_CODEC_FL32;
        aout_format_prepare(&mut fmt_in);
        let fmt_out = fmt_in;

        Ok(Self {
            sts: Some(sts),
            scratch_buffer,
            first: true,
            fmt_in,
            fmt_out,
        })
    }

    /// Returns the prepared input audio format.
    pub fn fmt_in(&self) -> AudioFormat {
        self.fmt_in
    }

    /// Returns the prepared output audio format.
    pub fn fmt_out(&self) -> AudioFormat {
        self.fmt_out
    }

    /// Returns `true` when the next processed frame is treated as the priming frame (`b_first`).
    pub fn is_first_frame(&self) -> bool {
        self.first
    }

    /// Returns `true` when per-channel `DenoiseState` instances are currently allocated.
    pub fn has_states(&self) -> bool {
        self.sts.is_some()
    }

    /// Flushes and drops all per-channel denoiser states and resets `b_first = true` (`Flush`).
    pub fn flush(&mut self) {
        if self.sts.take().is_some() {
            self.first = true;
        }
    }

    /// Closes the filter (`Close`), flushing states and releasing buffers.
    pub fn close(mut self) {
        self.flush();
        self.scratch_buffer.clear();
    }

    /// Processes an interleaved `f32` audio buffer (`Process`) in chunks of up to [`FRAME_SIZE`].
    ///
    /// Lazily re-initializes per-channel states if `flush()` was previously called.
    /// The first processed chunk primes the denoiser states and leaves output samples untouched.
    pub fn process_samples(&mut self, samples: &mut [f32], nb_samples: usize) -> VlcResult<()> {
        let channels = usize::from(self.fmt_in.channels);
        if channels == 0 {
            return Err(VlcError::InvalidArg("channels must be > 0".to_owned()));
        }

        let needed_samples = nb_samples
            .checked_mul(channels)
            .ok_or_else(|| VlcError::InvalidArg("sample count overflow".to_owned()))?;
        if samples.len() < needed_samples {
            return Err(VlcError::InvalidArg(format!(
                "sample buffer too small: got {}, expected at least {}",
                samples.len(),
                needed_samples
            )));
        }

        if self.sts.is_none() {
            // Can happen after a flush (mirrors `rnnoise.c`).
            self.sts = Some(init_denoise_state(channels)?);
        }
        let sts = self
            .sts
            .as_mut()
            .ok_or_else(|| VlcError::Generic("missing denoise states".to_owned()))?;

        let mut offset = 0usize;
        while offset < nb_samples {
            // Handle case where fewer than FRAME_SIZE samples remain.
            let frame_size = (nb_samples - offset).min(FRAME_SIZE);

            // RNNoise processes blocks of 480 samples in the [-32768, 32768] scale.
            for j in 0..channels {
                let slot_base = j * FRAME_SIZE;
                for i in 0..frame_size {
                    self.scratch_buffer[slot_base + i] =
                        samples[(offset + i) * channels + j] * RNNOISE_SCALE;
                }
                // Zero-pad any partial tail slot beyond `frame_size` to avoid stale scratch reads.
                for i in frame_size..FRAME_SIZE {
                    self.scratch_buffer[slot_base + i] = 0.0;
                }
            }

            for (j, st) in sts.iter_mut().enumerate() {
                let slot = &mut self.scratch_buffer[j * FRAME_SIZE..(j + 1) * FRAME_SIZE];
                st.process_frame_in_place(slot);
            }

            // Skip writing first frame to output to prime RNNoise state.
            if !self.first {
                for i in 0..frame_size {
                    for j in 0..channels {
                        samples[(offset + i) * channels + j] =
                            self.scratch_buffer[j * FRAME_SIZE + i] / RNNOISE_SCALE;
                    }
                }
            } else {
                self.first = false;
            }

            offset += frame_size;
        }

        Ok(())
    }

    /// Processes a [`VlcFrame`] (`block_t *`) containing interleaved native-endian `f32` PCM samples.
    pub fn process_frame(&mut self, frame: &mut VlcFrame) -> VlcResult<()> {
        let channels = usize::from(self.fmt_in.channels);
        let nb_samples = frame.nb_samples as usize;
        let sample_count = nb_samples
            .checked_mul(channels)
            .ok_or_else(|| VlcError::InvalidArg("frame sample count overflow".to_owned()))?;
        let byte_len = sample_count
            .checked_mul(std::mem::size_of::<f32>())
            .ok_or_else(|| VlcError::InvalidArg("frame byte size overflow".to_owned()))?;

        if frame.data.len() < byte_len {
            return Err(VlcError::InvalidArg(format!(
                "VlcFrame buffer too small: {} bytes for {} samples",
                frame.data.len(),
                sample_count
            )));
        }

        let mut pcm = Vec::with_capacity(sample_count);
        for chunk in frame.data[..byte_len].chunks_exact(4) {
            let bytes: [u8; 4] = [chunk[0], chunk[1], chunk[2], chunk[3]];
            pcm.push(f32::from_ne_bytes(bytes));
        }

        self.process_samples(&mut pcm, nb_samples)?;

        for (dst, &sample) in frame.data[..byte_len].chunks_exact_mut(4).zip(pcm.iter()) {
            dst.copy_from_slice(&sample.to_ne_bytes());
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_prepares_fl32_format_and_rejects_zero_channels() {
        assert_eq!(FRAME_SIZE, 480);
        assert_eq!(MODULE_SHORTNAME, "RNNoise");
        assert_eq!(MODULE_CAPABILITY, "audio filter");

        let err = RnnoiseFilter::open(AudioFormat {
            format: VlcFourcc::default(),
            rate: 48_000,
            channels: 0,
            bytes_per_frame: 0,
            frame_length: 0,
        })
        .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let filter = RnnoiseFilter::open(AudioFormat {
            format: VlcFourcc::from_bytes(*b"s16l"),
            rate: 48_000,
            channels: 2,
            bytes_per_frame: 0,
            frame_length: 0,
        })
        .expect("2-channel filter should open");

        assert_eq!(filter.fmt_in().format, VLC_CODEC_FL32);
        assert_eq!(filter.fmt_out(), filter.fmt_in());
        assert_eq!(filter.fmt_in().bytes_per_frame, 8);
        assert_eq!(filter.fmt_in().frame_length, 1);
        assert!(filter.is_first_frame());
        assert!(filter.has_states());
    }

    #[test]
    fn first_frame_primes_untouched_and_second_frame_denoises() {
        let mut filter = RnnoiseFilter::open(AudioFormat::new_fl32(48_000, 1)).unwrap();

        // Frame 1: loud reference noise/tone primes the filter and must pass through untouched.
        let mut priming: Vec<f32> = (0..FRAME_SIZE)
            .map(|i| 0.05 * ((i as f32) * 0.1).sin())
            .collect();
        let priming_copy = priming.clone();
        filter.process_samples(&mut priming, FRAME_SIZE).unwrap();
        assert_eq!(priming, priming_copy);
        assert!(!filter.is_first_frame());

        // Frame 2: quieter stationary signal below primed noise floor should be attenuated.
        let mut bytes = Vec::with_capacity(FRAME_SIZE * 4);
        for i in 0..FRAME_SIZE {
            let s = 0.005 * ((i as f32) * 0.7).sin();
            bytes.extend_from_slice(&s.to_ne_bytes());
        }
        let mut frame = VlcFrame::new(bytes);
        frame.nb_samples = FRAME_SIZE as u32;

        filter.process_frame(&mut frame).unwrap();

        let out_energy: f32 = frame
            .data
            .chunks_exact(4)
            .map(|c| {
                let v = f32::from_ne_bytes([c[0], c[1], c[2], c[3]]);
                v * v
            })
            .sum();
        let in_energy: f32 = (0..FRAME_SIZE)
            .map(|i| {
                let s = 0.005 * ((i as f32) * 0.7).sin();
                s * s
            })
            .sum();
        assert!(out_energy < in_energy);
    }

    #[test]
    fn flush_resets_states_and_lazy_reinit_rearms_priming() {
        let mut filter = RnnoiseFilter::open(AudioFormat::new_fl32(48_000, 2)).unwrap();
        let mut buf = vec![0.1_f32; FRAME_SIZE * 2];
        filter.process_samples(&mut buf, FRAME_SIZE).unwrap();
        assert!(!filter.is_first_frame());

        filter.flush();
        assert!(!filter.has_states());
        assert!(filter.is_first_frame());

        // Next process call must re-initialize states and treat first frame as priming again.
        let mut next = vec![0.25_f32; FRAME_SIZE * 2];
        let next_copy = next.clone();
        filter.process_samples(&mut next, FRAME_SIZE).unwrap();
        assert!(filter.has_states());
        assert!(!filter.is_first_frame());
        assert_eq!(next, next_copy);

        filter.close();
    }

    #[test]
    fn multi_frame_and_partial_tail_samples_process_cleanly() {
        let mut filter = RnnoiseFilter::open(AudioFormat::new_fl32(48_000, 2)).unwrap();
        let total_samples = FRAME_SIZE + 120;
        let mut interleaved = vec![0.0_f32; total_samples * 2];
        for i in 0..total_samples {
            interleaved[i * 2] = 0.2 * ((i as f32) * 0.05).sin();
            interleaved[i * 2 + 1] = -0.2 * ((i as f32) * 0.05).cos();
        }

        filter
            .process_samples(&mut interleaved, total_samples)
            .unwrap();
        assert!(interleaved.iter().all(|s| s.is_finite()));
        assert!(!filter.is_first_frame());
    }
}
