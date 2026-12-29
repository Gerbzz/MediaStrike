//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/stereo_widen.c`.
//!
//! Simple stereo widening audio filter that enhances the stereo image by
//! suppressing mono content (cross-channel inverted-phase cancellation) and
//! feeding delayed cross-channel samples into the opposite channel via a
//! stereo circular buffer.
//!
//! Upstream provenance:
//! - Source file: `modules/audio_filter/stereo_widen.c`
//! - Copyright (C) 2012 VLC authors and VideoLAN
//! - Author: Sukrit Sangwan
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Configuration option prefix (`CONFIG_PREFIX`).
pub const CONFIG_PREFIX: &str = "stereowiden-";

/// Parameter variable names registered on the parent audio output object.
pub const PARAM_DELAY: &str = "stereowiden-delay";
pub const PARAM_FEEDBACK: &str = "stereowiden-feedback";
pub const PARAM_CROSSFEED: &str = "stereowiden-crossfeed";
pub const PARAM_DRY_MIX: &str = "stereowiden-dry-mix";

/// Module descriptor metadata constants.
pub const MODULE_SHORTNAME: &str = "Stereo Enhancer";
pub const MODULE_DESCRIPTION: &str = "Simple stereo widening effect";
pub const MODULE_HELP: &str = "This filter enhances the stereo effect by \
suppressing mono (signal common to both channels) \
and by delaying the signal of left into right and vice versa, \
thereby widening the stereo effect.";

pub const DELAY_TEXT: &str = "Delay time";
pub const DELAY_LONGTEXT: &str =
    "Time in ms of the delay of left signal into right and vice versa.";
pub const FEEDBACK_TEXT: &str = "Feedback gain";
pub const FEEDBACK_LONGTEXT: &str = "Amount of gain in delayed left signal into \
right and vice versa. Gives a delay effect of left signal in \
right output and vice versa which gives widening effect.";
pub const CROSSFEED_TEXT: &str = "Crossfeed";
pub const CROSSFEED_LONGTEXT: &str = "Cross feed of left into right with inverted \
phase. This helps in suppressing the mono. If the value is 1 it \
will cancel all the signal common to both channels.";
pub const DRYMIX_TEXT: &str = "Dry mix";
pub const DRYMIX_LONGTEXT: &str = "Level of input signal of original channel.";

/// Default and range bounds for `stereowiden-delay` (milliseconds).
pub const DEFAULT_DELAY_MS: f32 = 20.0;
pub const MIN_DELAY_MS: f32 = 1.0;
pub const MAX_DELAY_MS: f32 = 100.0;

/// Default and range bounds for `stereowiden-feedback`.
pub const DEFAULT_FEEDBACK: f32 = 0.3;
pub const MIN_FEEDBACK: f32 = 0.0;
pub const MAX_FEEDBACK: f32 = 0.9;

/// Default and range bounds for `stereowiden-crossfeed`.
pub const DEFAULT_CROSSFEED: f32 = 0.3;
pub const MIN_CROSSFEED: f32 = 0.0;
pub const MAX_CROSSFEED: f32 = 0.8;

/// Default and range bounds for `stereowiden-dry-mix`.
pub const DEFAULT_DRY_MIX: f32 = 0.8;
pub const MIN_DRY_MIX: f32 = 0.0;
pub const MAX_DRY_MIX: f32 = 1.0;

/// 32-bit little-endian IEEE floating-point PCM fourcc (`VLC_CODEC_FL32`).
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");

/// Minimal audio stream format descriptor mirroring `audio_format_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u16,
}

impl AudioFormat {
    /// Creates a stereo 32-bit float (`VLC_CODEC_FL32`) format at `rate` Hz.
    pub const fn stereo_fl32(rate: u32) -> Self {
        Self {
            format: VLC_CODEC_FL32,
            rate,
            channels: 2,
        }
    }
}

/// Configuration parameters for [`StereoWidenFilter`].
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct StereoWidenParams {
    /// Delay of cross-channel feedback in milliseconds (`stereowiden-delay`).
    pub delay_ms: f32,
    /// Gain of the delayed opposite-channel signal (`stereowiden-feedback`).
    pub feedback: f32,
    /// Inverted-phase crossfeed gain for mono suppression (`stereowiden-crossfeed`).
    pub crossfeed: f32,
    /// Direct dry signal gain (`stereowiden-dry-mix`).
    pub dry_mix: f32,
}

impl Default for StereoWidenParams {
    fn default() -> Self {
        Self {
            delay_ms: DEFAULT_DELAY_MS,
            feedback: DEFAULT_FEEDBACK,
            crossfeed: DEFAULT_CROSSFEED,
            dry_mix: DEFAULT_DRY_MIX,
        }
    }
}

/// State of the stereo widening audio filter (`filter_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct StereoWidenFilter {
    ringbuf: Vec<f32>,
    write_idx: usize,
    sample_rate: u32,
    delay_ms: f32,
    feedback: f32,
    crossfeed: f32,
    dry_mix: f32,
}

impl StereoWidenFilter {
    /// Opens the filter using input and output audio formats (`Open`).
    ///
    /// Requires `VLC_CODEC_FL32`, identical input/output formats, exactly 2
    /// channels, and a non-zero sample rate.
    pub fn open(
        fmt_in: &AudioFormat,
        fmt_out: &AudioFormat,
        params: StereoWidenParams,
    ) -> VlcResult<Self> {
        if fmt_in.format != VLC_CODEC_FL32 || fmt_in != fmt_out {
            return Err(VlcError::Unsupported(
                "stereo_widen requires identical FL32 input and output formats".to_string(),
            ));
        }

        if fmt_in.channels != 2 {
            return Err(VlcError::Generic(
                "stereo enhance requires stereo".to_string(),
            ));
        }

        let len = compute_ring_buffer_len(params.delay_ms, fmt_in.rate)?;
        Ok(Self {
            ringbuf: vec![0.0_f32; len],
            write_idx: 0,
            sample_rate: fmt_in.rate,
            delay_ms: params.delay_ms,
            feedback: params.feedback,
            crossfeed: params.crossfeed,
            dry_mix: params.dry_mix,
        })
    }

    /// Convenience constructor for stereo `VLC_CODEC_FL32` audio at `sample_rate` Hz.
    pub fn new(sample_rate: u32, params: StereoWidenParams) -> VlcResult<Self> {
        let fmt = AudioFormat::stereo_fl32(sample_rate);
        Self::open(&fmt, &fmt, params)
    }

    /// Reallocates and zeroes the circular delay buffer for `delay_ms` (`MakeRingBuffer`).
    ///
    /// If allocation or validation fails, the previous buffer and delay are preserved.
    pub fn make_ring_buffer(&mut self, delay_ms: f32) -> VlcResult<()> {
        let len = compute_ring_buffer_len(delay_ms, self.sample_rate)?;
        self.ringbuf = vec![0.0_f32; len];
        self.write_idx = 0;
        self.delay_ms = delay_ms;
        Ok(())
    }

    /// Zeros the delay ring buffer and resets the write cursor to index 0.
    pub fn flush(&mut self) {
        self.ringbuf.fill(0.0);
        self.write_idx = 0;
    }

    /// Processes interleaved stereo `f32` samples `[L0, R0, L1, R1, ...]` in place (`Filter`).
    pub fn filter_samples(&mut self, samples: &mut [f32]) -> VlcResult<()> {
        if samples.len() % 2 != 0 {
            return Err(VlcError::InvalidArg(
                "interleaved stereo buffer must have an even number of f32 samples".to_string(),
            ));
        }

        let len = self.ringbuf.len();
        if len < 2 || len % 2 != 0 {
            return Err(VlcError::Generic(
                "invalid stereo ring buffer state".to_string(),
            ));
        }

        for pair in samples.chunks_exact_mut(2) {
            let (out_left, out_right) = self.process_stereo_pair(pair[0], pair[1]);
            pair[0] = out_left;
            pair[1] = out_right;
        }

        Ok(())
    }

    /// Processes a [`VlcFrame`] containing little-endian `f32` stereo PCM samples in place.
    pub fn filter_frame(&mut self, frame: &mut VlcFrame) -> VlcResult<()> {
        let nb_samples = frame.nb_samples as usize;
        let required_bytes = nb_samples
            .checked_mul(8)
            .ok_or_else(|| VlcError::InvalidArg("frame sample count overflow".to_string()))?;

        if frame.data.len() < required_bytes {
            return Err(VlcError::InvalidArg(
                "frame buffer smaller than nb_samples stereo FL32 frames".to_string(),
            ));
        }

        let len = self.ringbuf.len();
        if len < 2 || len % 2 != 0 {
            return Err(VlcError::Generic(
                "invalid stereo ring buffer state".to_string(),
            ));
        }

        for chunk in frame.data[..required_bytes].chunks_exact_mut(8) {
            let left = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            let right = f32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
            let (out_left, out_right) = self.process_stereo_pair(left, right);
            chunk[0..4].copy_from_slice(&out_left.to_le_bytes());
            chunk[4..8].copy_from_slice(&out_right.to_le_bytes());
        }

        Ok(())
    }

    #[inline]
    fn process_stereo_pair(&mut self, left: f32, right: f32) -> (f32, f32) {
        let len = self.ringbuf.len();
        let mut read_idx = self.write_idx + 2;
        if read_idx >= len {
            read_idx = 0;
        }

        let delayed_left = self.ringbuf[read_idx];
        let delayed_right = self.ringbuf[read_idx + 1];

        let out_left =
            self.dry_mix * left - self.crossfeed * right - self.feedback * delayed_right;
        let out_right =
            self.dry_mix * right - self.crossfeed * left - self.feedback * delayed_left;

        self.ringbuf[self.write_idx] = left;
        self.ringbuf[self.write_idx + 1] = right;

        self.write_idx += 2;
        if self.write_idx >= len {
            self.write_idx = 0;
        }

        (out_left, out_right)
    }

    /// Runtime parameter update callback (`paramCallback`).
    ///
    /// Note: upstream C had a typo assigning `f_feedback` on `stereowiden-crossfeed`;
    /// this port updates `crossfeed` as intended by the module configuration.
    pub fn param_callback(
        &mut self,
        var_name: &str,
        _old_val: &VlcValue,
        new_val: &VlcValue,
    ) -> VlcResult<()> {
        let extract_float = |val: &VlcValue| -> VlcResult<f32> {
            match *val {
                VlcValue::Float(v) => Ok(v),
                _ => Err(VlcError::BadVar),
            }
        };

        match var_name {
            PARAM_DELAY => {
                let v = extract_float(new_val)?;
                self.make_ring_buffer(v)?;
            }
            PARAM_FEEDBACK => {
                self.feedback = extract_float(new_val)?;
            }
            PARAM_CROSSFEED => {
                self.crossfeed = extract_float(new_val)?;
            }
            PARAM_DRY_MIX => {
                self.dry_mix = extract_float(new_val)?;
            }
            _ => {}
        }

        Ok(())
    }

    /// Returns the total length of the interleaved stereo ring buffer in `f32` samples.
    pub fn ringbuf_len(&self) -> usize {
        self.ringbuf.len()
    }

    /// Returns the current write index into the interleaved stereo ring buffer.
    pub fn write_index(&self) -> usize {
        self.write_idx
    }

    /// Returns the configured sample rate in Hz.
    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Returns the configured delay in milliseconds.
    pub const fn delay_ms(&self) -> f32 {
        self.delay_ms
    }

    /// Returns the configured feedback gain.
    pub const fn feedback(&self) -> f32 {
        self.feedback
    }

    /// Returns the configured crossfeed gain.
    pub const fn crossfeed(&self) -> f32 {
        self.crossfeed
    }

    /// Returns the configured dry mix gain.
    pub const fn dry_mix(&self) -> f32 {
        self.dry_mix
    }

    /// Returns a snapshot of the current filter parameters.
    pub const fn params(&self) -> StereoWidenParams {
        StereoWidenParams {
            delay_ms: self.delay_ms,
            feedback: self.feedback,
            crossfeed: self.crossfeed,
            dry_mix: self.dry_mix,
        }
    }
}

fn compute_ring_buffer_len(delay_ms: f32, sample_rate: u32) -> VlcResult<usize> {
    if sample_rate == 0 {
        return Err(VlcError::InvalidArg(
            "sample rate must be greater than zero".to_string(),
        ));
    }
    if !delay_ms.is_finite() || delay_ms < 0.0 {
        return Err(VlcError::InvalidArg(
            "delay_ms must be finite and non-negative".to_string(),
        ));
    }

    // Matches upstream: `2 * (size_t)(1 + f_delay * i_rate / 1000)`
    let frames_f = 1.0_f32 + delay_ms * (sample_rate as f32) / 1000.0_f32;
    if !frames_f.is_finite() || frames_f < 1.0 || frames_f >= (usize::MAX / 2) as f32 {
        return Err(VlcError::Generic(
            "ring buffer size exceeds addressable memory".to_string(),
        ));
    }

    let frames = frames_f as usize;
    let len = frames
        .checked_mul(2)
        .ok_or_else(|| VlcError::Generic("ring buffer sample count overflow".to_string()))?;

    if len.checked_mul(std::mem::size_of::<f32>()).is_none() {
        return Err(VlcError::Generic(
            "ring buffer byte size overflow".to_string(),
        ));
    }

    Ok(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_validates_format_and_allocates_ring_buffer() {
        let fl32_stereo = AudioFormat::stereo_fl32(48_000);
        let filter =
            StereoWidenFilter::open(&fl32_stereo, &fl32_stereo, StereoWidenParams::default())
                .expect("stereo FL32 should open");
        // 2 * (1 + 20 * 48000 / 1000) = 2 * 961 = 1922
        assert_eq!(filter.ringbuf_len(), 1922);
        assert_eq!(filter.write_index(), 0);

        let mono = AudioFormat {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            channels: 1,
        };
        assert!(StereoWidenFilter::open(&mono, &mono, StereoWidenParams::default()).is_err());

        let s16 = AudioFormat {
            format: VlcFourcc::from_bytes(*b"s16l"),
            rate: 48_000,
            channels: 2,
        };
        assert!(StereoWidenFilter::open(&s16, &s16, StereoWidenParams::default()).is_err());
        assert!(
            StereoWidenFilter::open(&fl32_stereo, &s16, StereoWidenParams::default()).is_err()
        );
    }

    #[test]
    fn filter_samples_applies_dry_crossfeed_and_delayed_feedback() {
        // At 1000 Hz with 1 ms delay: len = 2 * (1 + 1 * 1000 / 1000) = 4 floats (2 stereo frames).
        let params = StereoWidenParams {
            delay_ms: 1.0,
            feedback: 0.5,
            crossfeed: 0.25,
            dry_mix: 1.0,
        };
        let mut filter = StereoWidenFilter::new(1_000, params).expect("valid filter");
        assert_eq!(filter.ringbuf_len(), 4);

        // Frame 0: L=1.0, R=0.4 (delayed buffer starts zeroed)
        // Frame 1: L=0.0, R=0.0 (write_idx=2 wraps read_idx to 0, reading Frame 0)
        let mut samples = [1.0_f32, 0.4_f32, 0.0_f32, 0.0_f32];
        filter.filter_samples(&mut samples).unwrap();

        // Frame 0: out_L = 1.0*1.0 - 0.25*0.4 - 0.5*0 = 0.9
        //          out_R = 1.0*0.4 - 0.25*1.0 - 0.5*0 = 0.15
        assert!((samples[0] - 0.9).abs() < 1e-6);
        assert!((samples[1] - 0.15).abs() < 1e-6);

        // Frame 1: read_idx wraps to 0 (Frame 0: L=1.0, R=0.4)
        //          out_L = 0 - 0 - 0.5*0.4 = -0.2
        //          out_R = 0 - 0 - 0.5*1.0 = -0.5
        assert!((samples[2] - (-0.2)).abs() < 1e-6);
        assert!((samples[3] - (-0.5)).abs() < 1e-6);
        assert_eq!(filter.write_index(), 0);
    }

    #[test]
    fn filter_frame_matches_filter_samples_and_rejects_short_buffer() {
        let params = StereoWidenParams::default();
        let mut f_slice = StereoWidenFilter::new(44_100, params).unwrap();
        let mut f_frame = StereoWidenFilter::new(44_100, params).unwrap();

        let mut raw_samples = [0.6_f32, -0.2_f32, 0.3_f32, 0.8_f32];
        let mut bytes = Vec::with_capacity(16);
        for s in raw_samples {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        let mut frame = VlcFrame::new(bytes);
        frame.nb_samples = 2;

        f_slice.filter_samples(&mut raw_samples).unwrap();
        f_frame.filter_frame(&mut frame).unwrap();

        for (i, expected) in raw_samples.iter().enumerate() {
            let b = &frame.data[i * 4..(i + 1) * 4];
            let got = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
            assert!((got - expected).abs() < 1e-6);
        }

        frame.nb_samples = 3; // requires 24 bytes, only 16 present
        assert!(f_frame.filter_frame(&mut frame).is_err());
    }

    #[test]
    fn param_callback_updates_parameters_and_reallocates_delay_buffer() {
        let mut filter =
            StereoWidenFilter::new(48_000, StereoWidenParams::default()).expect("valid filter");

        filter
            .param_callback(PARAM_DELAY, &VlcValue::Void, &VlcValue::Float(10.0))
            .unwrap();
        assert_eq!(filter.delay_ms(), 10.0);
        // 2 * (1 + 10 * 48000 / 1000) = 2 * 481 = 962
        assert_eq!(filter.ringbuf_len(), 962);

        filter
            .param_callback(PARAM_FEEDBACK, &VlcValue::Void, &VlcValue::Float(0.6))
            .unwrap();
        filter
            .param_callback(PARAM_CROSSFEED, &VlcValue::Void, &VlcValue::Float(0.45))
            .unwrap();
        filter
            .param_callback(PARAM_DRY_MIX, &VlcValue::Void, &VlcValue::Float(0.75))
            .unwrap();

        assert_eq!(filter.feedback(), 0.6);
        assert_eq!(filter.crossfeed(), 0.45);
        assert_eq!(filter.dry_mix(), 0.75);

        // Invalid delay preserves previous ring buffer and delay_ms.
        assert!(filter
            .param_callback(PARAM_DELAY, &VlcValue::Void, &VlcValue::Float(-5.0))
            .is_err());
        assert_eq!(filter.delay_ms(), 10.0);
        assert_eq!(filter.ringbuf_len(), 962);

        // Wrong VlcValue variant returns BadVar.
        assert_eq!(
            filter.param_callback(PARAM_FEEDBACK, &VlcValue::Void, &VlcValue::Int(1)),
            Err(VlcError::BadVar)
        );
    }
}
