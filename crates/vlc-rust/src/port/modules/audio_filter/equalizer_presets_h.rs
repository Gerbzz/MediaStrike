//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/equalizer_presets.h`.
//!
//! Copyright (C) 2004 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later).
//!
//! Equalizer presets and band center-frequency tables are separated here so
//! callers can inspect preset values even when the equalizer filter itself is
//! not active.

#[allow(unused_imports)]
use crate::prelude::*;

/// Maximum number of equalizer frequency bands (`EQZ_BANDS_MAX`).
pub const EQZ_BANDS_MAX: usize = 10;

/// Number of built-in 10-band equalizer presets (`NB_PRESETS`).
pub const NB_PRESETS: usize = 18;

/// VLC 10-band equalizer center frequencies in Hz (`f_vlc_frequency_table_10b`).
pub const F_VLC_FREQUENCY_TABLE_10B: [f32; EQZ_BANDS_MAX] = [
    60.0, 170.0, 310.0, 600.0, 1000.0, 3000.0, 6000.0, 12000.0, 14000.0, 16000.0,
];

/// ISO 10-band equalizer center frequencies in Hz (`f_iso_frequency_table_10b`).
pub const F_ISO_FREQUENCY_TABLE_10B: [f32; EQZ_BANDS_MAX] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

/// Canonical identifier list for the built-in equalizer presets (`preset_list`).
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

/// Human-readable display labels for the built-in equalizer presets (`preset_list_text`).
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

/// Equalizer preset definition (`eqz_preset_t`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqzPreset {
    /// Short identifier matching `PRESET_LIST` (fits within 16 bytes including NUL in C).
    pub psz_name: &'static str,
    /// Number of active frequency bands in `f_amp` (up to `EQZ_BANDS_MAX`).
    pub i_band: usize,
    /// Pre-amplification gain in dB.
    pub f_preamp: f32,
    /// Per-band gain values in dB.
    pub f_amp: [f32; EQZ_BANDS_MAX],
}

/// C-style type alias for `EqzPreset`.
#[allow(non_camel_case_types)]
pub type eqz_preset_t = EqzPreset;

impl EqzPreset {
    /// Returns the active band gain slice (`&f_amp[..i_band]`), clamped to `EQZ_BANDS_MAX`.
    pub fn bands(&self) -> &[f32] {
        let count = self.i_band.min(EQZ_BANDS_MAX);
        &self.f_amp[..count]
    }
}

/// Built-in 10-band equalizer preset definitions (`eqz_preset_10b`).
pub const EQZ_PRESET_10B: [EqzPreset; NB_PRESETS] = [
    EqzPreset {
        psz_name: "flat",
        i_band: 10,
        f_preamp: 12.0_f32,
        f_amp: [0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32, 0.0_f32],
    },
    EqzPreset {
        psz_name: "classical",
        i_band: 10,
        f_preamp: 12.0_f32,
        f_amp: [
            -1.11022e-15_f32,
            -1.11022e-15_f32,
            -1.11022e-15_f32,
            -1.11022e-15_f32,
            -1.11022e-15_f32,
            -1.11022e-15_f32,
            -7.2_f32,
            -7.2_f32,
            -7.2_f32,
            -9.6_f32,
        ],
    },
    EqzPreset {
        psz_name: "club",
        i_band: 10,
        f_preamp: 6.0_f32,
        f_amp: [
            -1.11022e-15_f32,
            -1.11022e-15_f32,
            8.0_f32,
            5.6_f32,
            5.6_f32,
            5.6_f32,
            3.2_f32,
            -1.11022e-15_f32,
            -1.11022e-15_f32,
            -1.11022e-15_f32,
        ],
    },
    EqzPreset {
        psz_name: "dance",
        i_band: 10,
        f_preamp: 5.0_f32,
        f_amp: [
            9.6_f32,
            7.2_f32,
            2.4_f32,
            -1.11022e-15_f32,
            -1.11022e-15_f32,
            -5.6_f32,
            -7.2_f32,
            -7.2_f32,
            -1.11022e-15_f32,
            -1.11022e-15_f32,
        ],
    },
    EqzPreset {
        psz_name: "fullbass",
        i_band: 10,
        f_preamp: 5.0_f32,
        f_amp: [
            -8.0_f32,
            9.6_f32,
            9.6_f32,
            5.6_f32,
            1.6_f32,
            -4.0_f32,
            -8.0_f32,
            -10.4_f32,
            -11.2_f32,
            -11.2_f32,
        ],
    },
    EqzPreset {
        psz_name: "fullbasstreble",
        i_band: 10,
        f_preamp: 4.0_f32,
        f_amp: [
            7.2_f32,
            5.6_f32,
            -1.11022e-15_f32,
            -7.2_f32,
            -4.8_f32,
            1.6_f32,
            8.0_f32,
            11.2_f32,
            12.0_f32,
            12.0_f32,
        ],
    },
    EqzPreset {
        psz_name: "fulltreble",
        i_band: 10,
        f_preamp: 3.0_f32,
        f_amp: [
            -9.6_f32,
            -9.6_f32,
            -9.6_f32,
            -4.0_f32,
            2.4_f32,
            11.2_f32,
            16.0_f32,
            16.0_f32,
            16.0_f32,
            16.8_f32,
        ],
    },
    EqzPreset {
        psz_name: "headphones",
        i_band: 10,
        f_preamp: 4.0_f32,
        f_amp: [
            4.8_f32,
            11.2_f32,
            5.6_f32,
            -3.2_f32,
            -2.4_f32,
            1.6_f32,
            4.8_f32,
            9.6_f32,
            12.8_f32,
            14.4_f32,
        ],
    },
    EqzPreset {
        psz_name: "largehall",
        i_band: 10,
        f_preamp: 5.0_f32,
        f_amp: [
            10.4_f32,
            10.4_f32,
            5.6_f32,
            5.6_f32,
            -1.11022e-15_f32,
            -4.8_f32,
            -4.8_f32,
            -4.8_f32,
            -1.11022e-15_f32,
            -1.11022e-15_f32,
        ],
    },
    EqzPreset {
        psz_name: "live",
        i_band: 10,
        f_preamp: 7.0_f32,
        f_amp: [
            -4.8_f32,
            -1.11022e-15_f32,
            4.0_f32,
            5.6_f32,
            5.6_f32,
            5.6_f32,
            4.0_f32,
            2.4_f32,
            2.4_f32,
            2.4_f32,
        ],
    },
    EqzPreset {
        psz_name: "party",
        i_band: 10,
        f_preamp: 6.0_f32,
        f_amp: [
            7.2_f32,
            7.2_f32,
            -1.11022e-15_f32,
            -1.11022e-15_f32,
            -1.11022e-15_f32,
            -1.11022e-15_f32,
            -1.11022e-15_f32,
            -1.11022e-15_f32,
            7.2_f32,
            7.2_f32,
        ],
    },
    EqzPreset {
        psz_name: "pop",
        i_band: 10,
        f_preamp: 6.0_f32,
        f_amp: [
            -1.6_f32,
            4.8_f32,
            7.2_f32,
            8.0_f32,
            5.6_f32,
            -1.11022e-15_f32,
            -2.4_f32,
            -2.4_f32,
            -1.6_f32,
            -1.6_f32,
        ],
    },
    EqzPreset {
        psz_name: "reggae",
        i_band: 10,
        f_preamp: 8.0_f32,
        f_amp: [
            -1.11022e-15_f32,
            -1.11022e-15_f32,
            -1.11022e-15_f32,
            -5.6_f32,
            -1.11022e-15_f32,
            6.4_f32,
            6.4_f32,
            -1.11022e-15_f32,
            -1.11022e-15_f32,
            -1.11022e-15_f32,
        ],
    },
    EqzPreset {
        psz_name: "rock",
        i_band: 10,
        f_preamp: 5.0_f32,
        f_amp: [
            8.0_f32,
            4.8_f32,
            -5.6_f32,
            -8.0_f32,
            -3.2_f32,
            4.0_f32,
            8.8_f32,
            11.2_f32,
            11.2_f32,
            11.2_f32,
        ],
    },
    EqzPreset {
        psz_name: "ska",
        i_band: 10,
        f_preamp: 6.0_f32,
        f_amp: [
            -2.4_f32,
            -4.8_f32,
            -4.0_f32,
            -1.11022e-15_f32,
            4.0_f32,
            5.6_f32,
            8.8_f32,
            9.6_f32,
            11.2_f32,
            9.6_f32,
        ],
    },
    EqzPreset {
        psz_name: "soft",
        i_band: 10,
        f_preamp: 5.0_f32,
        f_amp: [
            4.8_f32,
            1.6_f32,
            -1.11022e-15_f32,
            -2.4_f32,
            -1.11022e-15_f32,
            4.0_f32,
            8.0_f32,
            9.6_f32,
            11.2_f32,
            12.0_f32,
        ],
    },
    EqzPreset {
        psz_name: "softrock",
        i_band: 10,
        f_preamp: 7.0_f32,
        f_amp: [
            4.0_f32,
            4.0_f32,
            2.4_f32,
            -1.11022e-15_f32,
            -4.0_f32,
            -5.6_f32,
            -3.2_f32,
            -1.11022e-15_f32,
            2.4_f32,
            8.8_f32,
        ],
    },
    EqzPreset {
        psz_name: "techno",
        i_band: 10,
        f_preamp: 5.0_f32,
        f_amp: [
            8.0_f32,
            5.6_f32,
            -1.11022e-15_f32,
            -5.6_f32,
            -4.8_f32,
            -1.11022e-15_f32,
            8.0_f32,
            9.6_f32,
            9.6_f32,
            8.8_f32,
        ],
    },
];

/// Looks up a built-in 10-band preset by its canonical name (exact match).
pub fn find_preset_by_name(name: &str) -> VlcResult<&'static EqzPreset> {
    EQZ_PRESET_10B
        .iter()
        .find(|p| p.psz_name == name)
        .ok_or_else(|| VlcError::NotFound(format!("unknown equalizer preset: {name}")))
}

/// Returns the human-readable display label for a preset name, if present.
pub fn preset_display_name(name: &str) -> Option<&'static str> {
    PRESET_LIST
        .iter()
        .position(|&entry| entry == name)
        .map(|idx| PRESET_LIST_TEXT[idx])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_tables_are_consistent_and_aligned() {
        assert_eq!(PRESET_LIST.len(), NB_PRESETS);
        assert_eq!(PRESET_LIST_TEXT.len(), NB_PRESETS);
        assert_eq!(EQZ_PRESET_10B.len(), NB_PRESETS);

        for (i, preset) in EQZ_PRESET_10B.iter().enumerate() {
            assert_eq!(preset.psz_name, PRESET_LIST[i]);
            assert_eq!(preset.i_band, EQZ_BANDS_MAX);
            assert_eq!(preset.bands().len(), EQZ_BANDS_MAX);
            assert!(
                preset.psz_name.len() < 16,
                "preset name {} exceeds C char[16] buffer",
                preset.psz_name
            );
        }
    }

    #[test]
    fn frequency_tables_are_strictly_increasing() {
        assert_eq!(F_VLC_FREQUENCY_TABLE_10B.len(), EQZ_BANDS_MAX);
        assert_eq!(F_ISO_FREQUENCY_TABLE_10B.len(), EQZ_BANDS_MAX);
        assert_eq!(F_VLC_FREQUENCY_TABLE_10B[0], 60.0);
        assert_eq!(F_ISO_FREQUENCY_TABLE_10B[0], 31.25);
        assert_eq!(F_VLC_FREQUENCY_TABLE_10B[EQZ_BANDS_MAX - 1], 16000.0);
        assert_eq!(F_ISO_FREQUENCY_TABLE_10B[EQZ_BANDS_MAX - 1], 16000.0);

        for pair in F_VLC_FREQUENCY_TABLE_10B.windows(2) {
            assert!(pair[0] < pair[1]);
        }
        for pair in F_ISO_FREQUENCY_TABLE_10B.windows(2) {
            assert!(pair[0] < pair[1]);
        }
    }

    #[test]
    fn lookup_helpers_and_values_match_upstream() {
        let flat = find_preset_by_name("flat").expect("flat preset should exist");
        assert_eq!(flat.f_preamp, 12.0);
        assert_eq!(flat.bands(), &[0.0; EQZ_BANDS_MAX]);
        assert_eq!(preset_display_name("flat"), Some("Flat"));

        let rock = find_preset_by_name("rock").expect("rock preset should exist");
        assert_eq!(rock.f_preamp, 5.0);
        assert_eq!(rock.f_amp[0], 8.0);
        assert_eq!(rock.f_amp[3], -8.0);
        assert_eq!(rock.f_amp[9], 11.2);
        assert_eq!(preset_display_name("rock"), Some("Rock"));

        assert!(matches!(
            find_preset_by_name("nonexistent"),
            Err(VlcError::NotFound(_))
        ));
        assert_eq!(preset_display_name("nonexistent"), None);
    }
}
