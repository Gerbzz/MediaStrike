//! Pure-Rust port of `videolan/vlc` `src/audio_output/volume.c`
//! (with associated declarations from `include/vlc_aout_volume.h`,
//! `include/vlc_replay_gain.h`, and `src/audio_output/aout_internal.h`).
//!
//! Upstream provenance:
//! - Source file: `src/audio_output/volume.c`
//! - Copyright (C) 2002-2004 VLC authors and VideoLAN
//! - Copyright (C) 2011-2012 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later.
//!
//! Implements software audio output volume amplification (`aout_volume_t` /
//! [`AoutVolume`]) combining user output volume (`output_factor`) and
//! ReplayGain compensation (`gain_factor`) with atomic lock-free updates.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::prelude::*;

/// Index for track ReplayGain values (`AUDIO_REPLAY_GAIN_TRACK`).
pub const AUDIO_REPLAY_GAIN_TRACK: usize = 0;
/// Index for album ReplayGain values (`AUDIO_REPLAY_GAIN_ALBUM`).
pub const AUDIO_REPLAY_GAIN_ALBUM: usize = 1;
/// Number of ReplayGain types (`AUDIO_REPLAY_GAIN_MAX`).
pub const AUDIO_REPLAY_GAIN_MAX: usize = 2;

/// VLC variable name controlling ReplayGain mode (`"audio-replay-gain-mode"`).
pub const REPLAY_GAIN_MODE_VAR: &str = "audio-replay-gain-mode";

/// Reference loudness level in LUFS specified by ReplayGain 2.0 (`-18.0 LUFS`).
pub const REPLAY_GAIN_REFERENCE_LOUDNESS_LUFS: f32 = -18.0;

/// FourCC for 32-bit float native-endian PCM (`VLC_CODEC_FL32` / `"f32l"`).
pub const CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
/// FourCC for 64-bit float native-endian PCM (`VLC_CODEC_FL64` / `"f64l"`).
pub const CODEC_FL64: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
/// FourCC for signed 16-bit integer little-endian PCM (`VLC_CODEC_S16L` / `"s16l"`).
pub const CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
/// FourCC for signed 32-bit integer little-endian PCM (`VLC_CODEC_S32L` / `"s32l"`).
pub const CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
/// FourCC for unsigned 8-bit PCM (`VLC_CODEC_U8` / `"u8  "`).
pub const CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");

/// Lock-free atomic `f32` backing C11 `_Atomic float`.
#[derive(Debug)]
pub struct AtomicF32 {
    bits: AtomicU32,
}

impl AtomicF32 {
    /// Creates a new atomic float initialized to `value`.
    pub fn new(value: f32) -> Self {
        Self {
            bits: AtomicU32::new(value.to_bits()),
        }
    }

    /// Atomically loads the `f32` value with the specified memory ordering.
    pub fn load(&self, ordering: Ordering) -> f32 {
        f32::from_bits(self.bits.load(ordering))
    }

    /// Atomically stores `value` with the specified memory ordering.
    pub fn store(&self, value: f32, ordering: Ordering) {
        self.bits.store(value.to_bits(), ordering);
    }
}

impl Default for AtomicF32 {
    fn default() -> Self {
        Self::new(0.0)
    }
}

/// ReplayGain selection mode (`"none"`, `"track"`, `"album"`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ReplayGainMode {
    /// ReplayGain disabled (`AUDIO_REPLAY_GAIN_MAX`).
    #[default]
    None,
    /// Per-track ReplayGain (`AUDIO_REPLAY_GAIN_TRACK`).
    Track,
    /// Per-album ReplayGain (`AUDIO_REPLAY_GAIN_ALBUM`).
    Album,
}

impl ReplayGainMode {
    /// Parses a VLC `"audio-replay-gain-mode"` string value.
    pub fn from_vlc_str(s: &str) -> Self {
        if s == "track" {
            Self::Track
        } else if s == "album" {
            Self::Album
        } else {
            Self::None
        }
    }

    /// Returns the VLC configuration string representation.
    pub const fn as_vlc_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Track => "track",
            Self::Album => "album",
        }
    }

    /// Returns the index into [`AudioReplayGain`] arrays, or `None` when disabled.
    pub const fn index(self) -> Option<usize> {
        match self {
            Self::Track => Some(AUDIO_REPLAY_GAIN_TRACK),
            Self::Album => Some(AUDIO_REPLAY_GAIN_ALBUM),
            Self::None => None,
        }
    }
}

/// Audio ReplayGain metadata (`audio_replay_gain_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct AudioReplayGain {
    /// `true` if reference loudness is present (`pb_reference_loudness`).
    pub pb_reference_loudness: bool,
    /// Reference loudness in LUFS (`pf_reference_loudness`).
    pub pf_reference_loudness: f32,
    /// `true` if track/album gain value is present (`pb_gain`).
    pub pb_gain: [bool; AUDIO_REPLAY_GAIN_MAX],
    /// Track/album gain value in dB (`pf_gain`).
    pub pf_gain: [f32; AUDIO_REPLAY_GAIN_MAX],
    /// `true` if track/album peak value is present (`pb_peak`).
    pub pb_peak: [bool; AUDIO_REPLAY_GAIN_MAX],
    /// Track/album peak value where `1.0` means full sample scale (`pf_peak`).
    pub pf_peak: [f32; AUDIO_REPLAY_GAIN_MAX],
}

/// Upstream C type alias for [`AudioReplayGain`].
pub type audio_replay_gain_t = AudioReplayGain;

impl Default for AudioReplayGain {
    fn default() -> Self {
        Self {
            pb_reference_loudness: false,
            pf_reference_loudness: 0.0,
            pb_gain: [false; AUDIO_REPLAY_GAIN_MAX],
            pf_gain: [0.0; AUDIO_REPLAY_GAIN_MAX],
            pb_peak: [false; AUDIO_REPLAY_GAIN_MAX],
            pf_peak: [0.0; AUDIO_REPLAY_GAIN_MAX],
        }
    }
}

impl AudioReplayGain {
    /// Resets all ReplayGain fields to zero/unset (`replay_gain_Reset`).
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Inherited VLC object configuration variables queried by [`replay_gain_calc_multiplier`].
#[derive(Debug, Clone, PartialEq)]
pub struct ReplayGainConfig {
    /// `"audio-replay-gain-mode"`
    pub mode: ReplayGainMode,
    /// `"gain"` (linear configuration gain multiplier, default `1.0`)
    pub config_gain: f32,
    /// `"audio-replay-gain-preamp"` in dB (default `0.0`)
    pub preamp_gain: f32,
    /// `"audio-replay-gain-default"` in dB (default `-7.0`)
    pub default_gain: f32,
    /// `"audio-replay-gain-peak-protection"` (default `true`)
    pub peak_protection: bool,
}

impl Default for ReplayGainConfig {
    fn default() -> Self {
        Self {
            mode: ReplayGainMode::None,
            config_gain: 1.0,
            preamp_gain: 0.0,
            default_gain: -7.0,
            peak_protection: true,
        }
    }
}

/// Calculates the linear ReplayGain multiplier (`replay_gain_CalcMultiplier`).
///
/// Mirrors `src/input/replay_gain.c` according to ReplayGain 2.0:
/// - Returns `config.config_gain` directly when mode is `None`.
/// - Falls back to the alternate mode (track <-> album) if only the other gain is present.
/// - Adjusts for `pf_reference_loudness` relative to `-18.0` LUFS and `preamp_gain`.
/// - Uses `default_gain` when no track/album gain tag is present (skipping peak protection).
/// - Clamps to `1.0 / peak` when `peak_protection` is enabled and gain metadata was used.
pub fn replay_gain_calc_multiplier(config: &ReplayGainConfig, rg: &AudioReplayGain) -> f32 {
    let Some(mut mode_idx) = config.mode.index() else {
        return config.config_gain;
    };

    let alt_idx = 1 - mode_idx;
    if !rg.pb_gain[mode_idx] && rg.pb_gain[alt_idx] {
        mode_idx = alt_idx;
    }

    let gain_db = if rg.pb_gain[mode_idx] {
        let ref_lufs_delta = if rg.pb_reference_loudness {
            REPLAY_GAIN_REFERENCE_LOUDNESS_LUFS - rg.pf_reference_loudness
        } else {
            0.0
        };
        rg.pf_gain[mode_idx] + config.preamp_gain + ref_lufs_delta
    } else {
        config.default_gain
    };

    let mut multiplier = 10.0_f32.powf(gain_db / 20.0_f32);

    if rg.pb_gain[mode_idx] && config.peak_protection {
        let peak = if rg.pb_peak[mode_idx] && rg.pf_peak[mode_idx] > 0.0 {
            rg.pf_peak[mode_idx]
        } else {
            1.0
        };
        let peak_limit = 1.0_f32 / peak;
        if multiplier > peak_limit {
            multiplier = peak_limit;
        }
    }

    multiplier * config.config_gain
}

/// Function pointer signature for software audio volume amplification (`audio_volume_t::amplify`).
pub type AmplifyFn = fn(&mut AudioVolume, &mut VlcFrame, f32);

/// Audio volume module descriptor (`module_t *` handle for `"audio volume"` capability).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioVolumeModule {
    /// Module name (e.g. `"float_mixer"` or `"integer_mixer"`).
    pub name: &'static str,
    /// Amplifier callback bound to this module.
    pub amplify: AmplifyFn,
}

/// Public audio volume object embedded in `aout_volume` (`struct audio_volume` / `audio_volume_t`).
#[derive(Debug, Clone)]
pub struct AudioVolume {
    /// Audio samples format (`vlc_fourcc_t format`).
    pub format: VlcFourcc,
    /// Software amplifier callback (`void (*amplify)(audio_volume_t *, block_t *, float)`).
    pub amplify: Option<AmplifyFn>,
}

/// Upstream C type alias for [`AudioVolume`].
pub type audio_volume_t = AudioVolume;

impl Default for AudioVolume {
    fn default() -> Self {
        Self {
            format: VlcFourcc(0),
            amplify: None,
        }
    }
}

/// Resolves an `"audio volume"` capability module for a given sample format (`module_need`).
pub type VolumeModuleProbeFn = fn(VlcFourcc) -> Option<AudioVolumeModule>;

/// Software amplifier state (`struct aout_volume` / `aout_volume_t`).
#[derive(Debug)]
pub struct AoutVolume {
    /// Embedded `audio_volume_t` object (`object`).
    pub object: AudioVolume,
    /// ReplayGain tags copied at creation (`replay_gain`).
    pub replay_gain: AudioReplayGain,
    /// Atomic ReplayGain multiplier (`gain_factor`).
    gain_factor: AtomicF32,
    /// Atomic user output volume multiplier (`output_factor`).
    output_factor: AtomicF32,
    /// Active `"audio volume"` module, or `None` if no format/module is loaded (`module`).
    pub module: Option<AudioVolumeModule>,
    /// Tracks whether the `"audio-replay-gain-mode"` callback is currently registered.
    callback_registered: AtomicBool,
    /// Snapshot of parent ReplayGain configuration variables for callback updates.
    config: ReplayGainConfig,
    /// Module probe callback simulating `module_need(obj, "audio volume", NULL, false)`.
    module_probe: VolumeModuleProbeFn,
}

/// Upstream C type alias for [`AoutVolume`].
pub type aout_volume_t = AoutVolume;

impl Drop for AoutVolume {
    fn drop(&mut self) {
        self.cleanup_resources();
    }
}

impl AoutVolume {
    /// Creates a new software amplifier (`aout_volume_New`).
    ///
    /// Initializes `gain_factor` and `output_factor` to `1.0`, copies `gain` if provided
    /// (otherwise zero-initializes `replay_gain`), registers `"audio-replay-gain-mode"`
    /// callback tracking, and immediately triggers the ReplayGain callback using `config`.
    pub fn new(config: ReplayGainConfig, gain: Option<&AudioReplayGain>) -> Self {
        Self::with_probe(config, gain, default_volume_module_probe)
    }

    /// Creates a new software amplifier with a custom `"audio volume"` module resolver.
    pub fn with_probe(
        config: ReplayGainConfig,
        gain: Option<&AudioReplayGain>,
        module_probe: VolumeModuleProbeFn,
    ) -> Self {
        let replay_gain = gain.copied().unwrap_or_default();
        let mut vol = Self {
            object: AudioVolume::default(),
            replay_gain,
            gain_factor: AtomicF32::new(1.0),
            output_factor: AtomicF32::new(1.0),
            module: None,
            callback_registered: AtomicBool::new(true),
            config,
            module_probe,
        };
        let initial_val = VlcValue::String(vol.config.mode.as_vlc_str().to_owned());
        let _ = vol.on_replay_gain_callback(REPLAY_GAIN_MODE_VAR, &VlcValue::Void, &initial_val);
        vol
    }

    /// Selects the current sample format for software amplification (`aout_volume_SetFormat`).
    ///
    /// Retains the active module if `format` matches the current format; otherwise unloads
    /// the previous module and probes an `"audio volume"` module for `format`.
    pub fn set_format(&mut self, format: VlcFourcc) -> VlcResult<()> {
        if self.module.is_some() {
            if self.object.format == format {
                return Ok(());
            }
            self.unneed_module();
        }

        self.object.format = format;
        match (self.module_probe)(format) {
            Some(loaded) => {
                self.object.amplify = Some(loaded.amplify);
                self.module = Some(loaded);
                Ok(())
            }
            None => {
                self.object.amplify = None;
                self.module = None;
                Err(VlcError::Unsupported(format!(
                    "no audio volume module for format {format}"
                )))
            }
        }
    }

    /// Sets the linear software output volume factor (`aout_volume_SetVolume`).
    ///
    /// Uses `Ordering::Relaxed` matching `atomic_store_explicit(..., memory_order_relaxed)`.
    pub fn set_volume(&self, factor: f32) {
        self.output_factor.store(factor, Ordering::Relaxed);
    }

    /// Returns the current linear output volume factor.
    pub fn output_factor(&self) -> f32 {
        self.output_factor.load(Ordering::Relaxed)
    }

    /// Returns the current linear ReplayGain factor.
    pub fn gain_factor(&self) -> f32 {
        self.gain_factor.load(Ordering::Relaxed)
    }

    /// Applies ReplayGain and software volume to an audio buffer (`aout_volume_Amplify`).
    ///
    /// Returns `Err` if no `"audio volume"` module is currently loaded.
    pub fn amplify(&mut self, block: &mut VlcFrame) -> VlcResult<()> {
        if self.module.is_none() {
            return Err(VlcError::Generic(
                "cannot amplify audio buffer without a loaded audio volume module".to_owned(),
            ));
        }
        let Some(amplify_fn) = self.object.amplify else {
            return Err(VlcError::Generic(
                "audio volume module has no amplify callback".to_owned(),
            ));
        };

        let amp = self.output_factor.load(Ordering::Relaxed)
            * self.gain_factor.load(Ordering::Relaxed);

        amplify_fn(&mut self.object, block, amp);
        Ok(())
    }

    /// Handles `"audio-replay-gain-mode"` variable updates (`ReplayGainCallback`).
    pub fn on_replay_gain_callback(
        &mut self,
        var: &str,
        oldval: &VlcValue,
        val: &VlcValue,
    ) -> VlcResult<()> {
        let _ = (var, oldval);
        if let VlcValue::String(mode_str) = val {
            self.config.mode = ReplayGainMode::from_vlc_str(mode_str);
        }
        let multiplier = replay_gain_calc_multiplier(&self.config, &self.replay_gain);
        self.gain_factor.store(multiplier, Ordering::Relaxed);
        Ok(())
    }

    /// Updates ReplayGain configuration variables and recomputes `gain_factor`.
    pub fn update_replay_gain_config(&mut self, config: ReplayGainConfig) -> VlcResult<()> {
        self.config = config;
        let val = VlcValue::String(self.config.mode.as_vlc_str().to_owned());
        self.on_replay_gain_callback(REPLAY_GAIN_MODE_VAR, &VlcValue::Void, &val)
    }

    /// Returns whether the ReplayGain variable callback is currently registered.
    pub fn is_callback_registered(&self) -> bool {
        self.callback_registered.load(Ordering::Acquire)
    }

    fn unneed_module(&mut self) {
        self.module = None;
        self.object.amplify = None;
    }

    fn cleanup_resources(&mut self) {
        if self.module.is_some() {
            self.unneed_module();
        }
        self.callback_registered.store(false, Ordering::Release);
    }
}

/// Default `"audio volume"` module probe supporting VLC's native software volume PCM formats.
pub fn default_volume_module_probe(format: VlcFourcc) -> Option<AudioVolumeModule> {
    if format == CODEC_FL32 {
        Some(AudioVolumeModule {
            name: "float_mixer_fl32",
            amplify: amplify_fl32,
        })
    } else if format == CODEC_FL64 {
        Some(AudioVolumeModule {
            name: "float_mixer_fl64",
            amplify: amplify_fl64,
        })
    } else if format == CODEC_S16L {
        Some(AudioVolumeModule {
            name: "integer_mixer_s16l",
            amplify: amplify_s16l,
        })
    } else if format == CODEC_S32L {
        Some(AudioVolumeModule {
            name: "integer_mixer_s32l",
            amplify: amplify_s32l,
        })
    } else if format == CODEC_U8 {
        Some(AudioVolumeModule {
            name: "integer_mixer_u8",
            amplify: amplify_u8,
        })
    } else {
        None
    }
}

fn amplify_fl32(_obj: &mut AudioVolume, block: &mut VlcFrame, amp: f32) {
    if (amp - 1.0).abs() <= f32::EPSILON {
        return;
    }
    for chunk in block.data.chunks_exact_mut(4) {
        let sample = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) * amp;
        chunk.copy_from_slice(&sample.to_le_bytes());
    }
}

fn amplify_fl64(_obj: &mut AudioVolume, block: &mut VlcFrame, amp: f32) {
    if (amp - 1.0).abs() <= f32::EPSILON {
        return;
    }
    let amp64 = amp as f64;
    for chunk in block.data.chunks_exact_mut(8) {
        let sample = f64::from_le_bytes([
            chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
        ]) * amp64;
        chunk.copy_from_slice(&sample.to_le_bytes());
    }
}

fn amplify_s16l(_obj: &mut AudioVolume, block: &mut VlcFrame, amp: f32) {
    if (amp - 1.0).abs() <= f32::EPSILON {
        return;
    }
    for chunk in block.data.chunks_exact_mut(2) {
        let raw = i16::from_le_bytes([chunk[0], chunk[1]]) as f32;
        let scaled = (raw * amp).round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
        chunk.copy_from_slice(&scaled.to_le_bytes());
    }
}

fn amplify_s32l(_obj: &mut AudioVolume, block: &mut VlcFrame, amp: f32) {
    if (amp - 1.0).abs() <= f32::EPSILON {
        return;
    }
    let amp64 = amp as f64;
    for chunk in block.data.chunks_exact_mut(4) {
        let raw = i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as f64;
        let scaled = (raw * amp64).round().clamp(i32::MIN as f64, i32::MAX as f64) as i32;
        chunk.copy_from_slice(&scaled.to_le_bytes());
    }
}

fn amplify_u8(_obj: &mut AudioVolume, block: &mut VlcFrame, amp: f32) {
    if (amp - 1.0).abs() <= f32::EPSILON {
        return;
    }
    for byte in &mut block.data {
        let centered = (*byte as f32) - 128.0;
        let scaled = (centered * amp + 128.0).round().clamp(0.0, 255.0) as u8;
        *byte = scaled;
    }
}

/// C-compatible wrapper for `aout_volume_New`.
pub fn aout_volume_New(
    config: ReplayGainConfig,
    gain: Option<&AudioReplayGain>,
) -> Box<AoutVolume> {
    Box::new(AoutVolume::new(config, gain))
}

/// C-compatible wrapper for `aout_volume_SetFormat`.
pub fn aout_volume_SetFormat(vol: &mut AoutVolume, format: VlcFourcc) -> VlcResult<()> {
    vol.set_format(format)
}

/// C-compatible wrapper for `aout_volume_Delete`.
pub fn aout_volume_Delete(mut vol: Box<AoutVolume>) {
    vol.cleanup_resources();
    drop(vol);
}

/// C-compatible wrapper for `aout_volume_SetVolume`.
pub fn aout_volume_SetVolume(vol: &AoutVolume, factor: f32) {
    vol.set_volume(factor);
}

/// C-compatible wrapper for `aout_volume_Amplify`.
pub fn aout_volume_Amplify(vol: &mut AoutVolume, block: &mut VlcFrame) -> VlcResult<()> {
    vol.amplify(block)
}

/// C-compatible wrapper for `ReplayGainCallback`.
pub fn ReplayGainCallback(
    vol: &mut AoutVolume,
    var: &str,
    oldval: &VlcValue,
    val: &VlcValue,
) -> VlcResult<()> {
    vol.on_replay_gain_callback(var, oldval, val)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_f32_samples(samples: &[f32]) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(samples.len() * 4);
        for &s in samples {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        bytes
    }

    fn decode_f32_samples(bytes: &[u8]) -> Vec<f32> {
        bytes
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect()
    }

    #[test]
    fn volume_new_set_format_and_amplify_fl32() {
        let mut vol = aout_volume_New(ReplayGainConfig::default(), None);
        assert!(vol.is_callback_registered());
        assert!((vol.gain_factor() - 1.0).abs() < 1e-6);
        assert!((vol.output_factor() - 1.0).abs() < 1e-6);

        let mut frame = VlcFrame::new(encode_f32_samples(&[0.5, -0.25]));
        // Amplify before setting a format must fail.
        assert!(aout_volume_Amplify(&mut vol, &mut frame).is_err());

        // Setting supported FL32 format succeeds; repeating same format retains module.
        assert!(aout_volume_SetFormat(&mut vol, CODEC_FL32).is_ok());
        assert!(aout_volume_SetFormat(&mut vol, CODEC_FL32).is_ok());
        assert_eq!(vol.object.format, CODEC_FL32);

        aout_volume_SetVolume(&vol, 0.5);
        assert!(aout_volume_Amplify(&mut vol, &mut frame).is_ok());
        let out = decode_f32_samples(&frame.data);
        assert!((out[0] - 0.25).abs() < 1e-6);
        assert!((out[1] + 0.125).abs() < 1e-6);

        aout_volume_Delete(vol);
    }

    #[test]
    fn set_format_rejects_unsupported_and_unloads_previous() {
        let mut vol = aout_volume_New(ReplayGainConfig::default(), None);
        assert!(aout_volume_SetFormat(&mut vol, CODEC_S16L).is_ok());
        assert!(vol.module.is_some());

        let spdif = VlcFourcc::from_bytes(*b"spdi");
        let res = aout_volume_SetFormat(&mut vol, spdif);
        assert!(matches!(res, Err(VlcError::Unsupported(_))));
        assert!(vol.module.is_none());
        assert!(vol.object.amplify.is_none());
    }

    #[test]
    fn replay_gain_callback_and_peak_protection() {
        let mut rg = AudioReplayGain::default();
        rg.pb_gain[AUDIO_REPLAY_GAIN_TRACK] = true;
        rg.pf_gain[AUDIO_REPLAY_GAIN_TRACK] = 6.0; // ~2.0x linear
        rg.pb_peak[AUDIO_REPLAY_GAIN_TRACK] = true;
        rg.pf_peak[AUDIO_REPLAY_GAIN_TRACK] = 0.8; // max limit 1.25x

        let cfg = ReplayGainConfig {
            mode: ReplayGainMode::Track,
            config_gain: 1.0,
            preamp_gain: 0.0,
            default_gain: -7.0,
            peak_protection: true,
        };

        let mut vol = aout_volume_New(cfg, Some(&rg));
        // Peak protection clamps 10^(6/20) (~1.995) down to 1/0.8 = 1.25.
        assert!((vol.gain_factor() - 1.25).abs() < 1e-5);

        // Switching mode via ReplayGainCallback to "none" restores config_gain (1.0).
        let none_val = VlcValue::String("none".to_owned());
        assert!(ReplayGainCallback(&mut vol, REPLAY_GAIN_MODE_VAR, &VlcValue::Void, &none_val).is_ok());
        assert!((vol.gain_factor() - 1.0).abs() < 1e-6);

        // Switching mode via ReplayGainCallback to "album" falls back to track gain (1.25x).
        let album_val = VlcValue::String("album".to_owned());
        assert!(ReplayGainCallback(&mut vol, REPLAY_GAIN_MODE_VAR, &none_val, &album_val).is_ok());
        assert!((vol.gain_factor() - 1.25).abs() < 1e-5);
    }

    #[test]
    fn s16l_saturation_and_combined_gain_volume() {
        let mut rg = AudioReplayGain::default();
        rg.pb_gain[AUDIO_REPLAY_GAIN_TRACK] = true;
        rg.pf_gain[AUDIO_REPLAY_GAIN_TRACK] = 0.0;
        rg.pb_reference_loudness = true;
        rg.pf_reference_loudness = -24.0; // delta = -18 - (-24) = +6 dB (~1.99526x)

        let cfg = ReplayGainConfig {
            mode: ReplayGainMode::Track,
            config_gain: 1.0,
            preamp_gain: 0.0,
            default_gain: -7.0,
            peak_protection: false,
        };

        let mut vol = aout_volume_New(cfg, Some(&rg));
        assert!(aout_volume_SetFormat(&mut vol, CODEC_S16L).is_ok());
        aout_volume_SetVolume(&vol, 2.0);

        let samples: [i16; 2] = [10_000, -20_000];
        let mut bytes = Vec::with_capacity(4);
        for s in samples {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        let mut frame = VlcFrame::new(bytes);
        assert!(aout_volume_Amplify(&mut vol, &mut frame).is_ok());

        let out0 = i16::from_le_bytes([frame.data[0], frame.data[1]]);
        let out1 = i16::from_le_bytes([frame.data[2], frame.data[3]]);
        assert_eq!(out0, i16::MAX);
        assert_eq!(out1, i16::MIN);
    }
}
