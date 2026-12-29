//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/stereo_pan.c`
//! (Stereo panning audio filter).
//!
//! Upstream provenance:
//! - File: `modules/audio_filter/stereo_pan.c`
//! - Copyright © 2021 VLC authors and VideoLAN
//! - Author: Vedanta Nayak
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GPL-2.0-or-later compatible.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::prelude::*;

/// VLC variable name controlling the stereo pan balance.
pub const PAN_CONTROL_VAR: &str = "pan-control";

/// Short UI label for the pan control option (`PAN_CONTROL_TEXT`).
pub const PAN_CONTROL_TEXT: &str = "Pan control";

/// Detailed UI description for the pan control option (`PAN_CONTROL_LONGTEXT`).
pub const PAN_CONTROL_LONGTEXT: &str =
    "Set pan control between 0 (left) and 1 (right). Default: 0.5";

/// Default pan position (center balance).
pub const PAN_DEFAULT: f32 = 0.5;

/// Minimum pan position (full left).
pub const PAN_MIN: f32 = 0.0;

/// Maximum pan position (full right).
pub const PAN_MAX: f32 = 1.0;

/// Minimum number of audio channels required by the stereo panning filter.
pub const STEREO_PAN_MIN_CHANNELS: u16 = 2;

/// Native 32-bit floating-point PCM fourcc (`VLC_CODEC_FL32`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");

/// Native 32-bit floating-point PCM fourcc (`VLC_CODEC_FL32`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

/// Module metadata mirroring the `vlc_module_begin()` / `vlc_module_end()` descriptor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoPanModuleInfo {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub pan_var: &'static str,
    pub pan_default: f32,
    pub pan_min: f32,
    pub pan_max: f32,
}

/// Static module descriptor for `stereo_pan`.
pub const STEREO_PAN_MODULE: StereoPanModuleInfo = StereoPanModuleInfo {
    shortname: "Stereo Pan",
    description: "Perform Stereo Panning",
    capability: "audio filter",
    score: 0,
    pan_var: PAN_CONTROL_VAR,
    pan_default: PAN_DEFAULT,
    pan_min: PAN_MIN,
    pan_max: PAN_MAX,
};

/// Audio sample format descriptor mirroring `audio_sample_format_t` fields used by `stereo_pan`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u16,
    pub physical_channels: u16,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            channels: 2,
            physical_channels: 0,
            bytes_per_frame: 8,
            frame_length: 1,
        }
    }
}

impl AudioFormat {
    /// Creates an audio format with the given fourcc, sample rate, and channel count,
    /// preparing derived frame-size fields via [`aout_format_prepare`].
    pub fn new(format: VlcFourcc, rate: u32, channels: u16) -> Self {
        let mut fmt = Self {
            format,
            rate,
            channels,
            physical_channels: 0,
            bytes_per_frame: 0,
            frame_length: 1,
        };
        aout_format_prepare(&mut fmt);
        fmt
    }

    /// Returns the number of channels (`aout_FormatNbChannels`).
    pub const fn nb_channels(&self) -> usize {
        self.channels as usize
    }
}

/// Mirrors `aout_FormatPrepare` for `VLC_CODEC_FL32` and common PCM formats.
pub fn aout_format_prepare(fmt: &mut AudioFormat) {
    let bytes_per_sample: u32 = if fmt.format == VLC_CODEC_FL32 { 4 } else { 0 };
    fmt.bytes_per_frame = (fmt.channels as u32).saturating_mul(bytes_per_sample);
    if fmt.frame_length == 0 {
        fmt.frame_length = 1;
    }
}

/// Lock-free internal state mirroring `filter_sys_t` (`_Atomic float f_pan`).
#[derive(Debug)]
pub struct FilterSys {
    pan_bits: AtomicU32,
}

impl FilterSys {
    /// Initializes `FilterSys` with an initial pan value (`atomic_init`).
    pub fn new(initial_pan: f32) -> Self {
        Self {
            pan_bits: AtomicU32::new(initial_pan.to_bits()),
        }
    }

    /// Atomically loads the current pan factor (`atomic_load`).
    pub fn load_pan(&self) -> f32 {
        f32::from_bits(self.pan_bits.load(Ordering::SeqCst))
    }

    /// Atomically stores a new pan factor (`atomic_store`).
    pub fn store_pan(&self, pan: f32) {
        self.pan_bits.store(pan.to_bits(), Ordering::SeqCst);
    }
}

impl Default for FilterSys {
    fn default() -> Self {
        Self::new(PAN_DEFAULT)
    }
}

/// Pure-Rust representation of the VLC `stereo_pan` audio filter (`filter_t` + `filter_sys_t`).
#[derive(Debug)]
pub struct StereoPanFilter {
    pub fmt_in: AudioFormat,
    pub fmt_out: AudioFormat,
    sys: FilterSys,
    callback_registered: bool,
}

impl StereoPanFilter {
    /// Opens and configures the stereo panning filter (`Open`).
    ///
    /// Returns [`VlcError::Generic`] if `fmt_out.channels < 2`.
    /// Forces both `fmt_in` and `fmt_out` to `VLC_CODEC_FL32` and prepares them.
    pub fn open(
        mut fmt_in: AudioFormat,
        mut fmt_out: AudioFormat,
        initial_pan: Option<f32>,
    ) -> VlcResult<Self> {
        if fmt_out.channels < STEREO_PAN_MIN_CHANNELS {
            return Err(VlcError::Generic(
                "At least 2 audio channels are required".to_string(),
            ));
        }
        if fmt_in.channels < STEREO_PAN_MIN_CHANNELS {
            return Err(VlcError::Generic(
                "At least 2 input audio channels are required".to_string(),
            ));
        }

        let pan = initial_pan.unwrap_or(PAN_DEFAULT);
        let sys = FilterSys::new(pan);

        fmt_out.format = VLC_CODEC_FL32;
        fmt_in.format = VLC_CODEC_FL32;
        aout_format_prepare(&mut fmt_in);
        aout_format_prepare(&mut fmt_out);

        Ok(Self {
            fmt_in,
            fmt_out,
            sys,
            callback_registered: true,
        })
    }

    /// Returns the current pan control value.
    pub fn pan(&self) -> f32 {
        self.sys.load_pan()
    }

    /// Updates the pan control value via the variable callback (`paramCallback`).
    ///
    /// Mirrors `var_AddCallback(..., "pan-control", paramCallback, p_sys)` where
    /// `newval.f_float` is atomically stored into `p_sys->f_pan`.
    pub fn param_callback(
        &self,
        var_name: &str,
        _old_val: VlcValue,
        new_val: VlcValue,
    ) -> VlcResult<()> {
        if !self.callback_registered {
            return Err(VlcError::NoObj);
        }
        if var_name != PAN_CONTROL_VAR {
            return Err(VlcError::NoVar);
        }
        match new_val {
            VlcValue::Float(v) => {
                self.sys.store_pan(v);
                Ok(())
            }
            _ => Err(VlcError::BadVar),
        }
    }

    /// Applies stereo panning in-place on an interleaved `f32` sample slice (`Process`).
    ///
    /// For each sample frame `i`, channel 0 (left) is scaled by `1.0 - f_pan`
    /// and channel 1 (right) is scaled by `f_pan`. Additional channels (`>= 2`)
    /// are preserved unmodified.
    pub fn process_samples(&self, samples: &mut [f32], nb_samples: usize) -> VlcResult<()> {
        let nb_channels = self.fmt_in.nb_channels();
        if nb_channels < STEREO_PAN_MIN_CHANNELS as usize {
            return Err(VlcError::Generic(
                "At least 2 audio channels are required".to_string(),
            ));
        }

        let required = nb_samples
            .checked_mul(nb_channels)
            .ok_or_else(|| VlcError::InvalidArg("sample count overflow".to_string()))?;
        if samples.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "buffer too small: got {} floats, expected at least {required}",
                samples.len()
            )));
        }

        let pan = self.sys.load_pan();
        let left_gain = 1.0_f32 - pan;
        let right_gain = pan;

        for frame in samples[..required].chunks_exact_mut(nb_channels) {
            let left = frame[0];
            let right = frame[1];
            frame[0] = left * left_gain;
            frame[1] = right * right_gain;
        }

        Ok(())
    }

    /// Applies stereo panning in-place on a [`VlcFrame`] containing native `f32` PCM (`Process`).
    pub fn process_frame(&self, frame: &mut VlcFrame) -> VlcResult<()> {
        let nb_samples = frame.nb_samples as usize;
        if nb_samples == 0 {
            return Ok(());
        }
        let nb_channels = self.fmt_in.nb_channels();
        if nb_channels < STEREO_PAN_MIN_CHANNELS as usize {
            return Err(VlcError::Generic(
                "At least 2 audio channels are required".to_string(),
            ));
        }

        let sample_size = std::mem::size_of::<f32>();
        let frame_bytes = nb_channels
            .checked_mul(sample_size)
            .ok_or_else(|| VlcError::InvalidArg("channel byte size overflow".to_string()))?;
        let required_bytes = nb_samples
            .checked_mul(frame_bytes)
            .ok_or_else(|| VlcError::InvalidArg("frame byte size overflow".to_string()))?;

        if frame.data.len() < required_bytes {
            return Err(VlcError::InvalidArg(format!(
                "frame data too small: got {} bytes, expected at least {required_bytes}",
                frame.data.len()
            )));
        }

        let pan = self.sys.load_pan();
        let left_gain = 1.0_f32 - pan;
        let right_gain = pan;

        for audio_frame in frame.data[..required_bytes].chunks_exact_mut(frame_bytes) {
            let left_bytes: [u8; 4] = [
                audio_frame[0],
                audio_frame[1],
                audio_frame[2],
                audio_frame[3],
            ];
            let right_bytes: [u8; 4] = [
                audio_frame[4],
                audio_frame[5],
                audio_frame[6],
                audio_frame[7],
            ];

            let left = f32::from_ne_bytes(left_bytes) * left_gain;
            let right = f32::from_ne_bytes(right_bytes) * right_gain;

            audio_frame[0..4].copy_from_slice(&left.to_ne_bytes());
            audio_frame[4..8].copy_from_slice(&right.to_ne_bytes());
        }

        Ok(())
    }

    /// Closes the filter and unregisters the `"pan-control"` callback (`Close`).
    pub fn close(mut self) {
        self.callback_registered = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_rejects_mono_and_forces_fl32() {
        let mono = AudioFormat::new(VLC_CODEC_FL32, 48_000, 1);
        let stereo = AudioFormat::new(VlcFourcc::from_bytes(*b"s16l"), 44_100, 2);

        let err = StereoPanFilter::open(stereo, mono, None).unwrap_err();
        assert_eq!(
            err,
            VlcError::Generic("At least 2 audio channels are required".to_string())
        );

        let filter = StereoPanFilter::open(stereo, stereo, None).expect("stereo open succeeds");
        assert_eq!(filter.fmt_in.format, VLC_CODEC_FL32);
        assert_eq!(filter.fmt_out.format, VLC_CODEC_FL32);
        assert_eq!(filter.fmt_in.bytes_per_frame, 8);
        assert_eq!(filter.pan(), PAN_DEFAULT);
    }

    #[test]
    fn process_samples_applies_pan_and_preserves_extra_channels() {
        let fmt = AudioFormat::new(VLC_CODEC_FL32, 48_000, 3);
        let filter = StereoPanFilter::open(fmt, fmt, Some(0.25)).expect("3ch open succeeds");

        // 2 frames x 3 channels: [L, R, Center]
        let mut buf = vec![1.0_f32, 0.8_f32, 0.5_f32, -0.4_f32, 0.4_f32, -0.9_f32];
        filter.process_samples(&mut buf, 2).expect("process succeeds");

        assert!((buf[0] - 0.75).abs() < 1e-6);
        assert!((buf[1] - 0.20).abs() < 1e-6);
        assert!((buf[2] - 0.50).abs() < 1e-6);
        assert!((buf[3] - (-0.30)).abs() < 1e-6);
        assert!((buf[4] - 0.10).abs() < 1e-6);
        assert!((buf[5] - (-0.90)).abs() < 1e-6);
    }

    #[test]
    fn param_callback_updates_pan_atomically_for_frames() {
        let fmt = AudioFormat::new(VLC_CODEC_FL32, 48_000, 2);
        let filter = StereoPanFilter::open(fmt, fmt, None).expect("open succeeds");

        filter
            .param_callback(
                PAN_CONTROL_VAR,
                VlcValue::Float(PAN_DEFAULT),
                VlcValue::Float(1.0),
            )
            .expect("callback succeeds");
        assert_eq!(filter.pan(), 1.0);

        let bad_type = filter.param_callback(
            PAN_CONTROL_VAR,
            VlcValue::Float(1.0),
            VlcValue::Int(1),
        );
        assert_eq!(bad_type, Err(VlcError::BadVar));

        let mut raw = Vec::with_capacity(16);
        for sample in [0.6_f32, 0.4_f32, -0.5_f32, 0.9_f32] {
            raw.extend_from_slice(&sample.to_ne_bytes());
        }
        let mut frame = VlcFrame::new(raw);
        frame.nb_samples = 2;

        filter.process_frame(&mut frame).expect("process_frame succeeds");

        let out: Vec<f32> = frame
            .data
            .chunks_exact(4)
            .map(|b| f32::from_ne_bytes([b[0], b[1], b[2], b[3]]))
            .collect();
        assert!((out[0] - 0.0).abs() < 1e-6);
        assert!((out[1] - 0.4).abs() < 1e-6);
        assert!((out[2] - 0.0).abs() < 1e-6);
        assert!((out[3] - 0.9).abs() < 1e-6);

        filter.close();
    }

    #[test]
    fn process_rejects_undersized_buffer() {
        let fmt = AudioFormat::new(VLC_CODEC_FL32, 48_000, 2);
        let filter = StereoPanFilter::open(fmt, fmt, Some(0.5)).expect("open succeeds");

        let mut short = vec![1.0_f32, 2.0_f32];
        let err = filter.process_samples(&mut short, 2).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
