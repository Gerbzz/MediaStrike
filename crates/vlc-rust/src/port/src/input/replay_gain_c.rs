//! Port of `videolan/vlc` `src/input/replay_gain.c` (with definitions from
//! `include/vlc_replay_gain.h`): common ReplayGain metadata parsing and
//! linear gain multiplier calculation.
//!
//! Upstream provenance:
//! - File: `src/input/replay_gain.c`
//! - Copyright © 2002-2004 VLC authors and VideoLAN
//! - Copyright © 2011-2012 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// Index for track ReplayGain values (`AUDIO_REPLAY_GAIN_TRACK`).
pub const AUDIO_REPLAY_GAIN_TRACK: usize = 0;
/// Index for album ReplayGain values (`AUDIO_REPLAY_GAIN_ALBUM`).
pub const AUDIO_REPLAY_GAIN_ALBUM: usize = 1;
/// Number of ReplayGain types (`AUDIO_REPLAY_GAIN_MAX`).
pub const AUDIO_REPLAY_GAIN_MAX: usize = 2;

/// ReplayGain 2.0 reference loudness in LUFS.
pub const REPLAY_GAIN_REFERENCE_LUFS: f32 = -18.0;

/// ReplayGain presence bitflags used while scanning metadata tags.
const TRACK_GAIN: u8 = 0x01;
const TRACK_PEAK: u8 = 0x02;
const ALBUM_GAIN: u8 = 0x04;
const ALBUM_PEAK: u8 = 0x08;
const FLAGS_MASK: u8 = 0x0F;
const GAINS_MASK: u8 = TRACK_GAIN | ALBUM_GAIN;

/// Audio ReplayGain data (`audio_replay_gain_t`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AudioReplayGain {
    /// `true` if `pf_reference_loudness` is populated.
    pub pb_reference_loudness: bool,
    /// Reference loudness in LUFS.
    pub pf_reference_loudness: f32,
    /// `true` if `pf_gain[mode]` is populated.
    pub pb_gain: [bool; AUDIO_REPLAY_GAIN_MAX],
    /// Gain value in dB for `[track, album]`.
    pub pf_gain: [f32; AUDIO_REPLAY_GAIN_MAX],
    /// `true` if `pf_peak[mode]` is populated.
    pub pb_peak: [bool; AUDIO_REPLAY_GAIN_MAX],
    /// Peak sample amplitude (`1.0` = full scale) for `[track, album]`.
    pub pf_peak: [f32; AUDIO_REPLAY_GAIN_MAX],
}

impl AudioReplayGain {
    /// Creates an empty `AudioReplayGain` with all flags cleared.
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets all ReplayGain fields and validity flags (`replay_gain_Reset`).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Merges values from `src` that are set in `src` and unset in `self` (`replay_gain_Merge`).
    pub fn merge(&mut self, src: &Self) {
        if !self.pb_reference_loudness && src.pb_reference_loudness {
            self.pb_reference_loudness = src.pb_reference_loudness;
            self.pf_reference_loudness = src.pf_reference_loudness;
        }

        for i in 0..AUDIO_REPLAY_GAIN_MAX {
            if !self.pb_gain[i] && src.pb_gain[i] {
                self.pb_gain[i] = src.pb_gain[i];
                self.pf_gain[i] = src.pf_gain[i];
            }
            if !self.pb_peak[i] && src.pb_peak[i] {
                self.pb_peak[i] = src.pb_peak[i];
                self.pf_peak[i] = src.pf_peak[i];
            }
        }
    }

    /// Returns `true` if any gain/peak/reference-loudness value or validity flag differs
    /// (`replay_gain_Compare`).
    pub fn differs_from(&self, other: &Self) -> bool {
        if self.pb_reference_loudness != other.pb_reference_loudness
            || (self.pb_reference_loudness
                && self.pf_reference_loudness != other.pf_reference_loudness)
        {
            return true;
        }

        for i in 0..AUDIO_REPLAY_GAIN_MAX {
            if self.pb_gain[i] != other.pb_gain[i] || self.pb_peak[i] != other.pb_peak[i] {
                return true;
            }
            if (self.pb_gain[i] && self.pf_gain[i] != other.pf_gain[i])
                || (self.pb_peak[i] && self.pf_peak[i] != other.pf_peak[i])
            {
                return true;
            }
        }
        false
    }
}

/// Configuration variables inherited by `replay_gain_CalcMultiplier`.
#[derive(Debug, Clone, PartialEq)]
pub struct ReplayGainConfig {
    /// `"audio-replay-gain-mode"` (`"track"`, `"album"`, or `None`/disabled).
    pub mode: Option<String>,
    /// `"gain"` linear configuration multiplier (defaults to `1.0`).
    pub gain: f32,
    /// `"audio-replay-gain-preamp"` in dB (defaults to `0.0`).
    pub preamp: f32,
    /// `"audio-replay-gain-default"` in dB (defaults to `0.0`).
    pub default_gain: f32,
    /// `"audio-replay-gain-peak-protection"` (defaults to `true`).
    pub peak_protection: bool,
}

impl Default for ReplayGainConfig {
    fn default() -> Self {
        Self {
            mode: None,
            gain: 1.0,
            preamp: 0.0,
            default_gain: 0.0,
            peak_protection: true,
        }
    }
}

impl ReplayGainConfig {
    /// Builds a `ReplayGainConfig` from a VLC variable map (`var_Inherit*` equivalent).
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();
        if let Some(VlcValue::String(mode)) = vars.get("audio-replay-gain-mode") {
            cfg.mode = Some(mode.clone());
        }
        if let Some(VlcValue::Float(gain)) = vars.get("gain") {
            cfg.gain = *gain;
        }
        if let Some(VlcValue::Float(preamp)) = vars.get("audio-replay-gain-preamp") {
            cfg.preamp = *preamp;
        }
        if let Some(VlcValue::Float(default_gain)) = vars.get("audio-replay-gain-default") {
            cfg.default_gain = *default_gain;
        }
        if let Some(VlcValue::Bool(peak_protection)) = vars.get("audio-replay-gain-peak-protection") {
            cfg.peak_protection = *peak_protection;
        }
        cfg
    }
}

/// Parses a single-precision floating point number using the C locale,
/// ignoring any trailing non-numeric suffix (such as `" dB"` or `" LUFS"`),
/// matching VLC's `vlc_strtof_c(str, NULL)`.
pub fn vlc_strtof_c(s: &str) -> f32 {
    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i < len && matches!(bytes[i], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
        i += 1;
    }

    let start = i;
    if i < len && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }

    let rest = &s[i..];
    if rest
        .get(..8)
        .is_some_and(|p| p.eq_ignore_ascii_case("infinity"))
    {
        i += 8;
        return s[start..i].parse::<f32>().unwrap_or(0.0);
    }
    if rest
        .get(..3)
        .is_some_and(|p| p.eq_ignore_ascii_case("inf") || p.eq_ignore_ascii_case("nan"))
    {
        i += 3;
        return s[start..i].parse::<f32>().unwrap_or(0.0);
    }

    let mut has_digits = false;
    while i < len && bytes[i].is_ascii_digit() {
        has_digits = true;
        i += 1;
    }

    if i < len && bytes[i] == b'.' {
        i += 1;
        while i < len && bytes[i].is_ascii_digit() {
            has_digits = true;
            i += 1;
        }
    }

    if !has_digits {
        return 0.0;
    }

    if i < len && (bytes[i] == b'e' || bytes[i] == b'E') {
        let mut exp_idx = i + 1;
        if exp_idx < len && (bytes[exp_idx] == b'+' || bytes[exp_idx] == b'-') {
            exp_idx += 1;
        }
        let exp_digits_start = exp_idx;
        while exp_idx < len && bytes[exp_idx].is_ascii_digit() {
            exp_idx += 1;
        }
        if exp_idx > exp_digits_start {
            i = exp_idx;
        }
    }

    s[start..i].parse::<f32>().unwrap_or(0.0)
}

/// Extracts ReplayGain info from metadata and copies it into `dst`
/// (`vlc_replay_gain_CopyFromMeta`).
///
/// Supports both capitalized and lowercase metadata tags.
/// Returns `Ok(())` (`VLC_SUCCESS`) if either a track or album gain was found,
/// or `Err(VlcError::Generic(_))` (`VLC_EGENERIC`) when no gain tag was present.
pub fn vlc_replay_gain_copy_from_meta(
    dst: &mut AudioReplayGain,
    meta: &VlcMeta,
) -> VlcResult<()> {
    struct RgMetaEntry {
        mode: usize,
        flag: u8,
        tags: [&'static str; 2],
    }

    const RG_META: [RgMetaEntry; 4] = [
        RgMetaEntry {
            mode: AUDIO_REPLAY_GAIN_TRACK,
            flag: TRACK_GAIN,
            tags: ["REPLAYGAIN_TRACK_GAIN", "replaygain_track_gain"],
        },
        RgMetaEntry {
            mode: AUDIO_REPLAY_GAIN_TRACK,
            flag: TRACK_PEAK,
            tags: ["REPLAYGAIN_TRACK_PEAK", "replaygain_track_peak"],
        },
        RgMetaEntry {
            mode: AUDIO_REPLAY_GAIN_ALBUM,
            flag: ALBUM_GAIN,
            tags: ["REPLAYGAIN_ALBUM_GAIN", "replaygain_album_gain"],
        },
        RgMetaEntry {
            mode: AUDIO_REPLAY_GAIN_ALBUM,
            flag: ALBUM_PEAK,
            tags: ["REPLAYGAIN_ALBUM_PEAK", "replaygain_album_peak"],
        },
    ];

    let mut found: u8 = 0;

    for entry in &RG_META {
        if found == FLAGS_MASK {
            break;
        }
        if (found & entry.flag) != 0 {
            continue;
        }

        for tag in &entry.tags {
            if let Some(psz_meta) = meta.get(tag) {
                let f_value = vlc_strtof_c(psz_meta);

                if (entry.flag & GAINS_MASK) != 0 {
                    dst.pb_gain[entry.mode] = true;
                    dst.pf_gain[entry.mode] = f_value;
                } else {
                    dst.pb_peak[entry.mode] = true;
                    dst.pf_peak[entry.mode] = f_value;
                }

                found |= entry.flag;
                break;
            }
        }
    }

    const RG_LOUDNESS: [&str; 2] = [
        "REPLAYGAIN_REFERENCE_LOUDNESS",
        "replaygain_reference_loudness",
    ];

    // Only look for reference loudness if a track or album gain was found.
    if (found & GAINS_MASK) != 0 {
        for tag in &RG_LOUDNESS {
            if let Some(psz_meta) = meta.get(tag) {
                dst.pb_reference_loudness = true;
                dst.pf_reference_loudness = vlc_strtof_c(psz_meta);
                break;
            }
        }
    }

    if (found & GAINS_MASK) != 0 {
        Ok(())
    } else {
        Err(VlcError::Generic(
            "no replay gain track or album gain tag found".to_string(),
        ))
    }
}

/// Calculates the linear ReplayGain multiplier according to the ReplayGain 2.0
/// specification (`replay_gain_CalcMultiplier`).
pub fn replay_gain_calc_multiplier(config: &ReplayGainConfig, rg: &AudioReplayGain) -> f32 {
    let mut mode = match config.mode.as_deref() {
        Some("track") => AUDIO_REPLAY_GAIN_TRACK,
        Some("album") => AUDIO_REPLAY_GAIN_ALBUM,
        _ => AUDIO_REPLAY_GAIN_MAX,
    };

    let config_gain = config.gain;

    if mode == AUDIO_REPLAY_GAIN_MAX {
        return config_gain;
    }

    // If the selected mode is not available, prefer the other one.
    let other_mode = 1 - mode;
    if !rg.pb_gain[mode] && rg.pb_gain[other_mode] {
        mode = other_mode;
    }

    let gain = if rg.pb_gain[mode] {
        let mut rg_ref_lufs_delta = 0.0_f32;
        if rg.pb_reference_loudness {
            rg_ref_lufs_delta = REPLAY_GAIN_REFERENCE_LUFS - rg.pf_reference_loudness;
        }
        rg.pf_gain[mode] + config.preamp + rg_ref_lufs_delta
    } else {
        config.default_gain
    };

    let mut multiplier = 10.0_f32.powf(gain / 20.0);

    // Skip peak protection for default gain case, as the default peak value of 1.0
    // would limit gains greater than 0 dB.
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

    multiplier * config_gain
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_eq(a: f32, b: f32, eps: f32) -> bool {
        (a - b).abs() <= eps
    }

    #[test]
    fn copy_from_meta_parses_uppercase_and_lowercase_tags() {
        let mut meta = VlcMeta::new();
        meta.set("REPLAYGAIN_TRACK_GAIN", "-6.54 dB");
        meta.set("replaygain_track_peak", "0.988512");
        meta.set("replaygain_album_gain", "+2.50 dB");
        meta.set("REPLAYGAIN_REFERENCE_LOUDNESS", "-23.0 LUFS");

        let mut rg = AudioReplayGain::new();
        assert!(vlc_replay_gain_copy_from_meta(&mut rg, &meta).is_ok());
        assert!(rg.pb_gain[AUDIO_REPLAY_GAIN_TRACK]);
        assert!(approx_eq(rg.pf_gain[AUDIO_REPLAY_GAIN_TRACK], -6.54, 1e-5));
        assert!(rg.pb_peak[AUDIO_REPLAY_GAIN_TRACK]);
        assert!(approx_eq(rg.pf_peak[AUDIO_REPLAY_GAIN_TRACK], 0.988512, 1e-6));
        assert!(rg.pb_gain[AUDIO_REPLAY_GAIN_ALBUM]);
        assert!(approx_eq(rg.pf_gain[AUDIO_REPLAY_GAIN_ALBUM], 2.50, 1e-5));
        assert!(!rg.pb_peak[AUDIO_REPLAY_GAIN_ALBUM]);
        assert!(rg.pb_reference_loudness);
        assert!(approx_eq(rg.pf_reference_loudness, -23.0, 1e-5));
    }

    #[test]
    fn copy_from_meta_ignores_reference_loudness_without_gains() {
        let mut meta = VlcMeta::new();
        meta.set("REPLAYGAIN_TRACK_PEAK", "0.75");
        meta.set("REPLAYGAIN_REFERENCE_LOUDNESS", "-18.0 LUFS");

        let mut rg = AudioReplayGain::new();
        assert!(vlc_replay_gain_copy_from_meta(&mut rg, &meta).is_err());
        assert!(rg.pb_peak[AUDIO_REPLAY_GAIN_TRACK]);
        assert!(approx_eq(rg.pf_peak[AUDIO_REPLAY_GAIN_TRACK], 0.75, 1e-6));
        assert!(!rg.pb_reference_loudness);
    }

    #[test]
    fn calc_multiplier_mode_fallback_and_reference_loudness() {
        let mut rg = AudioReplayGain::new();
        rg.pb_gain[AUDIO_REPLAY_GAIN_ALBUM] = true;
        rg.pf_gain[AUDIO_REPLAY_GAIN_ALBUM] = -6.0206;
        rg.pb_reference_loudness = true;
        rg.pf_reference_loudness = -24.0; // delta = -18 - (-24) = +6.0 dB => net ~0 dB

        let cfg = ReplayGainConfig {
            mode: Some("track".to_string()),
            gain: 2.0,
            preamp: 0.0,
            default_gain: -7.0,
            peak_protection: false,
        };

        let mult = replay_gain_calc_multiplier(&cfg, &rg);
        let expected = 2.0 * 10.0_f32.powf((-6.0206 + 6.0) / 20.0);
        assert!(approx_eq(mult, expected, 1e-5));

        let disabled_cfg = ReplayGainConfig {
            mode: None,
            gain: 1.5,
            ..ReplayGainConfig::default()
        };
        assert!(approx_eq(
            replay_gain_calc_multiplier(&disabled_cfg, &rg),
            1.5,
            1e-6
        ));
    }

    #[test]
    fn calc_multiplier_peak_protection_and_default_gain() {
        let mut rg = AudioReplayGain::new();
        rg.pb_gain[AUDIO_REPLAY_GAIN_TRACK] = true;
        rg.pf_gain[AUDIO_REPLAY_GAIN_TRACK] = 12.0; // ~4x
        rg.pb_peak[AUDIO_REPLAY_GAIN_TRACK] = true;
        rg.pf_peak[AUDIO_REPLAY_GAIN_TRACK] = 0.5; // peak limit = 2.0 (+6.02 dB)

        let cfg = ReplayGainConfig {
            mode: Some("track".to_string()),
            gain: 1.0,
            preamp: 0.0,
            default_gain: 6.0,
            peak_protection: true,
        };
        let mult = replay_gain_calc_multiplier(&cfg, &rg);
        assert!(approx_eq(mult, 2.0, 1e-6));

        // Missing gains fall back to default_gain without peak limiting.
        let empty_rg = AudioReplayGain::new();
        let default_mult = replay_gain_calc_multiplier(&cfg, &empty_rg);
        assert!(approx_eq(default_mult, 10.0_f32.powf(6.0 / 20.0), 1e-5));
    }

    #[test]
    fn strtof_c_and_merge_compare_helpers() {
        assert!(approx_eq(vlc_strtof_c("  +1.25e-1 dB"), 0.125, 1e-6));
        assert!(approx_eq(vlc_strtof_c("1.5eV"), 1.5, 1e-6));
        assert!(approx_eq(vlc_strtof_c("invalid"), 0.0, 1e-6));

        let mut dst = AudioReplayGain::new();
        dst.pb_gain[AUDIO_REPLAY_GAIN_TRACK] = true;
        dst.pf_gain[AUDIO_REPLAY_GAIN_TRACK] = -3.0;

        let mut src = AudioReplayGain::new();
        src.pb_gain[AUDIO_REPLAY_GAIN_TRACK] = true;
        src.pf_gain[AUDIO_REPLAY_GAIN_TRACK] = -9.0; // must NOT overwrite existing
        src.pb_gain[AUDIO_REPLAY_GAIN_ALBUM] = true;
        src.pf_gain[AUDIO_REPLAY_GAIN_ALBUM] = -4.0;

        assert!(dst.differs_from(&src));
        dst.merge(&src);
        assert!(approx_eq(dst.pf_gain[AUDIO_REPLAY_GAIN_TRACK], -3.0, 1e-6));
        assert!(dst.pb_gain[AUDIO_REPLAY_GAIN_ALBUM]);
        assert!(approx_eq(dst.pf_gain[AUDIO_REPLAY_GAIN_ALBUM], -4.0, 1e-6));
    }
}
