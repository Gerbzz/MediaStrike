//! Pure-Rust port of `videolan/vlc` `include/vlc_replay_gain.h` (common replay gain code).
//!
//! Upstream source: `include/vlc_replay_gain.h` (with specification logic from
//! `src/input/replay_gain.c`).
//! Copyright (C) 2002-2004 VLC authors and VideoLAN
//! Copyright (C) 2011-2012 Rémi Denis-Courmont
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// Upstream header guard mirror (`#define VLC_REPLAY_GAIN_H 1`).
pub const VLC_REPLAY_GAIN_H: i32 = 1;

/// Index for track values (`AUDIO_REPLAY_GAIN_TRACK`).
pub const AUDIO_REPLAY_GAIN_TRACK: usize = 0;

/// Index for album values (`AUDIO_REPLAY_GAIN_ALBUM`).
pub const AUDIO_REPLAY_GAIN_ALBUM: usize = 1;

/// Number of replay gain types (`AUDIO_REPLAY_GAIN_MAX`).
pub const AUDIO_REPLAY_GAIN_MAX: usize = 2;

/// Replay Gain 2.0 nominal reference loudness in LUFS.
pub const REPLAY_GAIN_REFERENCE_LUFS: f32 = -18.0;

/// Replay gain mode selection corresponding to `"audio-replay-gain-mode"`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ReplayGainMode {
    /// Replay gain disabled (`"none"` or unset).
    #[default]
    None,
    /// Track gain mode (`"track"`, index [`AUDIO_REPLAY_GAIN_TRACK`]).
    Track,
    /// Album gain mode (`"album"`, index [`AUDIO_REPLAY_GAIN_ALBUM`]).
    Album,
}

impl ReplayGainMode {
    /// Parses a VLC `"audio-replay-gain-mode"` string value.
    pub fn from_mode_str(mode: &str) -> Self {
        match mode {
            "track" => Self::Track,
            "album" => Self::Album,
            _ => Self::None,
        }
    }

    /// Returns the array index (`0` or `1`) for active replay gain modes.
    pub const fn index(self) -> Option<usize> {
        match self {
            Self::Track => Some(AUDIO_REPLAY_GAIN_TRACK),
            Self::Album => Some(AUDIO_REPLAY_GAIN_ALBUM),
            Self::None => None,
        }
    }
}

/// C compatibility type alias for `audio_replay_gain_t`.
pub type AudioReplayGainT = AudioReplayGain;

/// Audio replay gain metadata (`audio_replay_gain_t`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AudioReplayGain {
    /// True if we have the reference loudness.
    pub pb_reference_loudness: bool,
    /// Reference loudness in LUFS.
    pub pf_reference_loudness: f32,
    /// True if we have the gain value for `[track, album]`.
    pub pb_gain: [bool; AUDIO_REPLAY_GAIN_MAX],
    /// Gain value in dB for `[track, album]`.
    pub pf_gain: [f32; AUDIO_REPLAY_GAIN_MAX],
    /// True if we have the peak value for `[track, album]`.
    pub pb_peak: [bool; AUDIO_REPLAY_GAIN_MAX],
    /// Peak value where `1.0` means full sample value for `[track, album]`.
    pub pf_peak: [f32; AUDIO_REPLAY_GAIN_MAX],
}

impl AudioReplayGain {
    /// Creates a zeroed, unset [`AudioReplayGain`] structure.
    pub const fn new() -> Self {
        Self {
            pb_reference_loudness: false,
            pf_reference_loudness: 0.0,
            pb_gain: [false; AUDIO_REPLAY_GAIN_MAX],
            pf_gain: [0.0; AUDIO_REPLAY_GAIN_MAX],
            pb_peak: [false; AUDIO_REPLAY_GAIN_MAX],
            pf_peak: [0.0; AUDIO_REPLAY_GAIN_MAX],
        }
    }

    /// Resets all flags and values to their default unset state (`replay_gain_Reset`).
    pub fn reset(&mut self) {
        replay_gain_reset(self);
    }

    /// Merges values from `src` that are set in `src` and unset in `self` (`replay_gain_Merge`).
    pub fn merge(&mut self, src: &Self) {
        replay_gain_merge(self, src);
    }

    /// Returns `true` if any gain, peak, reference loudness value, or validity flag differs
    /// from `other` (`replay_gain_Compare`).
    pub fn differs_from(&self, other: &Self) -> bool {
        replay_gain_compare(self, other)
    }

    /// Extracts replay gain tags from `meta` (`vlc_replay_gain_CopyFromMeta`).
    pub fn copy_from_meta(&mut self, meta: &VlcMeta) -> VlcResult<()> {
        vlc_replay_gain_copy_from_meta(self, meta)
    }

    /// Calculates the Replay Gain 2.0 linear multiplier (`replay_gain_CalcMultiplier`).
    pub fn calc_multiplier(&self, config: &ReplayGainConfig) -> f32 {
        replay_gain_calc_multiplier(config, self)
    }
}

/// User configuration parameters read by `replay_gain_CalcMultiplier` from a `vlc_object_t`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReplayGainConfig {
    /// `"audio-replay-gain-mode"` (`"track"`, `"album"`, or disabled).
    pub mode: ReplayGainMode,
    /// `"gain"` linear configuration multiplier (defaults to `1.0`).
    pub config_gain: f32,
    /// `"audio-replay-gain-preamp"` pre-amplification in dB (defaults to `0.0`).
    pub preamp_gain: f32,
    /// `"audio-replay-gain-default"` fallback gain in dB when no tag is present (defaults to `-7.0`).
    pub default_gain: f32,
    /// `"audio-replay-gain-peak-protection"` anti-clipping limiter toggle (defaults to `true`).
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

impl ReplayGainConfig {
    /// Builds a [`ReplayGainConfig`] from a VLC variable map (`VlcValue`).
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();
        if let Some(VlcValue::String(mode)) = vars.get("audio-replay-gain-mode") {
            cfg.mode = ReplayGainMode::from_mode_str(mode);
        }
        if let Some(VlcValue::Float(g)) = vars.get("gain") {
            cfg.config_gain = *g;
        }
        if let Some(VlcValue::Float(p)) = vars.get("audio-replay-gain-preamp") {
            cfg.preamp_gain = *p;
        }
        if let Some(VlcValue::Float(d)) = vars.get("audio-replay-gain-default") {
            cfg.default_gain = *d;
        }
        if let Some(VlcValue::Bool(pp)) = vars.get("audio-replay-gain-peak-protection") {
            cfg.peak_protection = *pp;
        }
        cfg
    }
}

/// Parses a C-locale floating-point prefix (mirroring `vlc_strtof_c(s, NULL)`),
/// allowing trailing unit suffixes such as `" dB"` or `" LUFS"`.
fn parse_c_float_prefix(input: &str) -> f32 {
    let s = input.trim_start();
    let bytes = s.as_bytes();
    if bytes.is_empty() {
        return 0.0;
    }

    let mut i = 0;
    if bytes[i] == b'+' || bytes[i] == b'-' {
        i += 1;
    }

    let mut has_digits = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        has_digits = true;
        i += 1;
    }

    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            has_digits = true;
            i += 1;
        }
    }

    if !has_digits {
        return 0.0;
    }

    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let exp_start = i;
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let mut has_exp_digits = false;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            has_exp_digits = true;
            i += 1;
        }
        if !has_exp_digits {
            i = exp_start;
        }
    }

    s[..i].parse::<f32>().unwrap_or(0.0)
}

/// Extracts replay gain info from metadata and copies it into `dst`
/// (`vlc_replay_gain_CopyFromMeta`).
///
/// Supports both uppercase and lowercase metadata tags (`REPLAYGAIN_TRACK_GAIN` /
/// `replaygain_track_gain`, `REPLAYGAIN_TRACK_PEAK` / `replaygain_track_peak`,
/// `REPLAYGAIN_ALBUM_GAIN` / `replaygain_album_gain`, `REPLAYGAIN_ALBUM_PEAK` /
/// `replaygain_album_peak`, and `REPLAYGAIN_REFERENCE_LOUDNESS` /
/// `replaygain_reference_loudness`).
///
/// Returns `Ok(())` (`VLC_SUCCESS`) if either an album or track gain was found,
/// or `Err(VlcError::Generic(_))` (`VLC_EGENERIC`) if no gain tag was present.
pub fn vlc_replay_gain_copy_from_meta(
    dst: &mut AudioReplayGain,
    meta: &VlcMeta,
) -> VlcResult<()> {
    const TRACK_GAIN: u8 = 0x01;
    const TRACK_PEAK: u8 = 0x02;
    const ALBUM_GAIN: u8 = 0x04;
    const ALBUM_PEAK: u8 = 0x08;
    const FLAGS_MASK: u8 = 0x0F;
    const GAINS_MASK: u8 = TRACK_GAIN | ALBUM_GAIN;

    const RG_META: [(usize, u8, [&str; 2]); 4] = [
        (
            AUDIO_REPLAY_GAIN_TRACK,
            TRACK_GAIN,
            ["REPLAYGAIN_TRACK_GAIN", "replaygain_track_gain"],
        ),
        (
            AUDIO_REPLAY_GAIN_TRACK,
            TRACK_PEAK,
            ["REPLAYGAIN_TRACK_PEAK", "replaygain_track_peak"],
        ),
        (
            AUDIO_REPLAY_GAIN_ALBUM,
            ALBUM_GAIN,
            ["REPLAYGAIN_ALBUM_GAIN", "replaygain_album_gain"],
        ),
        (
            AUDIO_REPLAY_GAIN_ALBUM,
            ALBUM_PEAK,
            ["REPLAYGAIN_ALBUM_PEAK", "replaygain_album_peak"],
        ),
    ];

    let mut found: u8 = 0;

    for &(mode, flag, tags) in &RG_META {
        if found == FLAGS_MASK {
            break;
        }
        if (found & flag) != 0 {
            continue;
        }

        for &tag in &tags {
            if let Some(raw) = meta.get(tag) {
                let value = parse_c_float_prefix(raw);
                if (flag & GAINS_MASK) != 0 {
                    dst.pb_gain[mode] = true;
                    dst.pf_gain[mode] = value;
                } else {
                    dst.pb_peak[mode] = true;
                    dst.pf_peak[mode] = value;
                }
                found |= flag;
                break;
            }
        }
    }

    const RG_LOUDNESS: [&str; 2] = [
        "REPLAYGAIN_REFERENCE_LOUDNESS",
        "replaygain_reference_loudness",
    ];
    if (found & GAINS_MASK) != 0 {
        for &tag in &RG_LOUDNESS {
            if let Some(raw) = meta.get(tag) {
                dst.pb_reference_loudness = true;
                dst.pf_reference_loudness = parse_c_float_prefix(raw);
                break;
            }
        }
    }

    if (found & GAINS_MASK) != 0 {
        Ok(())
    } else {
        Err(VlcError::Generic(
            "no replay gain metadata found".to_string(),
        ))
    }
}

/// Calculates the replay gain linear multiplier according to the Replay Gain 2.0
/// specification (`replay_gain_CalcMultiplier`).
///
/// Honors `config.mode`, `config.preamp_gain`, `config.default_gain`,
/// `config.peak_protection`, `rg.pf_reference_loudness` (normalized against
/// `-18.0` LUFS), and `config.config_gain`.
pub fn replay_gain_calc_multiplier(config: &ReplayGainConfig, rg: &AudioReplayGain) -> f32 {
    let Some(mut mode) = config.mode.index() else {
        return config.config_gain;
    };

    // If the selected mode is not available, prefer the other one.
    let other = 1 - mode;
    if !rg.pb_gain[mode] && rg.pb_gain[other] {
        mode = other;
    }

    let gain = if rg.pb_gain[mode] {
        let ref_lufs_delta = if rg.pb_reference_loudness {
            REPLAY_GAIN_REFERENCE_LUFS - rg.pf_reference_loudness
        } else {
            0.0
        };
        rg.pf_gain[mode] + config.preamp_gain + ref_lufs_delta
    } else {
        config.default_gain
    };

    let mut multiplier = 10.0_f32.powf(gain / 20.0);

    // Skip peak protection for default gain case, as a default peak of 1.0 would
    // limit positive default gains.
    if rg.pb_gain[mode] && config.peak_protection {
        let peak = if rg.pb_peak[mode] && rg.pf_peak[mode] > 0.0 {
            rg.pf_peak[mode]
        } else {
            1.0
        };
        let peak_limit = 1.0 / peak;
        if multiplier > peak_limit {
            multiplier = peak_limit;
        }
    }

    multiplier * config.config_gain
}

/// Merges replay gain structures (`replay_gain_Merge`).
///
/// Only copies gain, peak, and reference loudness values that are set in `src`
/// and not yet set in `dst`.
pub fn replay_gain_merge(dst: &mut AudioReplayGain, src: &AudioReplayGain) {
    if !dst.pb_reference_loudness && src.pb_reference_loudness {
        dst.pb_reference_loudness = src.pb_reference_loudness;
        dst.pf_reference_loudness = src.pf_reference_loudness;
    }

    for i in 0..AUDIO_REPLAY_GAIN_MAX {
        if !dst.pb_gain[i] && src.pb_gain[i] {
            dst.pb_gain[i] = src.pb_gain[i];
            dst.pf_gain[i] = src.pf_gain[i];
        }
        if !dst.pb_peak[i] && src.pb_peak[i] {
            dst.pb_peak[i] = src.pb_peak[i];
            dst.pf_peak[i] = src.pf_peak[i];
        }
    }
}

/// Compares two replay gain structures (`replay_gain_Compare`).
///
/// Returns `true` if any gain, peak, reference loudness value, or validity flag differs.
pub fn replay_gain_compare(a: &AudioReplayGain, b: &AudioReplayGain) -> bool {
    if a.pb_reference_loudness != b.pb_reference_loudness
        || a.pf_reference_loudness != b.pf_reference_loudness
    {
        return true;
    }

    for i in 0..AUDIO_REPLAY_GAIN_MAX {
        if a.pb_gain[i] != b.pb_gain[i] || a.pb_peak[i] != b.pb_peak[i] {
            return true;
        }

        if (a.pb_gain[i] && a.pf_gain[i] != b.pf_gain[i])
            || (a.pb_peak[i] && a.pf_peak[i] != b.pf_peak[i])
        {
            return true;
        }
    }

    false
}

/// Resets all replay gain structure fields (`replay_gain_Reset`).
pub fn replay_gain_reset(rg: &mut AudioReplayGain) {
    rg.pb_reference_loudness = false;
    rg.pf_reference_loudness = 0.0;

    for i in 0..AUDIO_REPLAY_GAIN_MAX {
        rg.pb_gain[i] = false;
        rg.pf_gain[i] = 0.0;

        rg.pb_peak[i] = false;
        rg.pf_peak[i] = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_reset_merge_compare() {
        assert_eq!(VLC_REPLAY_GAIN_H, 1);
        assert_eq!(AUDIO_REPLAY_GAIN_TRACK, 0);
        assert_eq!(AUDIO_REPLAY_GAIN_ALBUM, 1);
        assert_eq!(AUDIO_REPLAY_GAIN_MAX, 2);

        let mut dst = AudioReplayGain::new();
        dst.pb_gain[AUDIO_REPLAY_GAIN_TRACK] = true;
        dst.pf_gain[AUDIO_REPLAY_GAIN_TRACK] = -4.5;

        let mut src = AudioReplayGain::new();
        src.pb_reference_loudness = true;
        src.pf_reference_loudness = -23.0;
        src.pb_gain[AUDIO_REPLAY_GAIN_TRACK] = true;
        src.pf_gain[AUDIO_REPLAY_GAIN_TRACK] = -9.0; // must not overwrite dst
        src.pb_gain[AUDIO_REPLAY_GAIN_ALBUM] = true;
        src.pf_gain[AUDIO_REPLAY_GAIN_ALBUM] = -6.0;
        src.pb_peak[AUDIO_REPLAY_GAIN_ALBUM] = true;
        src.pf_peak[AUDIO_REPLAY_GAIN_ALBUM] = 0.95;

        assert!(replay_gain_compare(&dst, &src));
        replay_gain_merge(&mut dst, &src);

        assert!(dst.pb_reference_loudness);
        assert_eq!(dst.pf_reference_loudness, -23.0);
        assert_eq!(dst.pf_gain[AUDIO_REPLAY_GAIN_TRACK], -4.5);
        assert_eq!(dst.pf_gain[AUDIO_REPLAY_GAIN_ALBUM], -6.0);
        assert_eq!(dst.pf_peak[AUDIO_REPLAY_GAIN_ALBUM], 0.95);

        let copy = dst;
        assert!(!replay_gain_compare(&dst, &copy));

        replay_gain_reset(&mut dst);
        assert!(!dst.pb_reference_loudness);
        assert_eq!(dst.pf_reference_loudness, 0.0);
        assert_eq!(dst.pb_gain, [false, false]);
        assert_eq!(dst.pf_gain, [0.0, 0.0]);
        assert_eq!(dst.pb_peak, [false, false]);
        assert_eq!(dst.pf_peak, [0.0, 0.0]);
    }

    #[test]
    fn copy_from_meta_parses_mixed_case_and_units() {
        let mut meta = VlcMeta::new();
        meta.set("REPLAYGAIN_TRACK_GAIN", "-6.02 dB");
        meta.set("replaygain_track_peak", "0.98765");
        meta.set("replaygain_album_gain", "+1.50 dB");
        meta.set("REPLAYGAIN_REFERENCE_LOUDNESS", "-23.0 LUFS");

        let mut rg = AudioReplayGain::new();
        rg.copy_from_meta(&meta).expect("gain tags should succeed");

        assert!(rg.pb_gain[AUDIO_REPLAY_GAIN_TRACK]);
        assert!((rg.pf_gain[AUDIO_REPLAY_GAIN_TRACK] - (-6.02)).abs() < 1e-4);
        assert!(rg.pb_peak[AUDIO_REPLAY_GAIN_TRACK]);
        assert!((rg.pf_peak[AUDIO_REPLAY_GAIN_TRACK] - 0.98765).abs() < 1e-5);
        assert!(rg.pb_gain[AUDIO_REPLAY_GAIN_ALBUM]);
        assert!((rg.pf_gain[AUDIO_REPLAY_GAIN_ALBUM] - 1.50).abs() < 1e-4);
        assert!(!rg.pb_peak[AUDIO_REPLAY_GAIN_ALBUM]);
        assert!(rg.pb_reference_loudness);
        assert!((rg.pf_reference_loudness - (-23.0)).abs() < 1e-4);
    }

    #[test]
    fn copy_from_meta_requires_at_least_one_gain() {
        let mut meta = VlcMeta::new();
        meta.set("REPLAYGAIN_TRACK_PEAK", "0.80");
        meta.set("REPLAYGAIN_REFERENCE_LOUDNESS", "-18.0 LUFS");

        let mut rg = AudioReplayGain::new();
        let err = vlc_replay_gain_copy_from_meta(&mut rg, &meta).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(!rg.pb_reference_loudness);
        assert!(rg.pb_peak[AUDIO_REPLAY_GAIN_TRACK]);
    }

    #[test]
    fn calc_multiplier_honors_lufs_fallback_and_peak_protection() {
        let mut rg = AudioReplayGain::new();
        rg.pb_gain[AUDIO_REPLAY_GAIN_TRACK] = true;
        rg.pf_gain[AUDIO_REPLAY_GAIN_TRACK] = 6.0;
        rg.pb_peak[AUDIO_REPLAY_GAIN_TRACK] = true;
        rg.pf_peak[AUDIO_REPLAY_GAIN_TRACK] = 0.5;
        rg.pb_reference_loudness = true;
        rg.pf_reference_loudness = -24.0; // delta = -18 - (-24) = +6 dB

        // Request album mode; falls back to track. Effective gain = 6 + 6 = 12 dB (~3.98),
        // clamped by peak protection (1.0 / 0.5 = 2.0), then multiplied by config_gain (0.5).
        let cfg = ReplayGainConfig {
            mode: ReplayGainMode::Album,
            config_gain: 0.5,
            preamp_gain: 0.0,
            default_gain: -7.0,
            peak_protection: true,
        };
        let mult = replay_gain_calc_multiplier(&cfg, &rg);
        assert!((mult - 1.0).abs() < 1e-5);

        // Disabled mode returns config_gain directly.
        let disabled = ReplayGainConfig {
            mode: ReplayGainMode::None,
            config_gain: 0.75,
            ..ReplayGainConfig::default()
        };
        assert_eq!(rg.calc_multiplier(&disabled), 0.75);
    }
}
