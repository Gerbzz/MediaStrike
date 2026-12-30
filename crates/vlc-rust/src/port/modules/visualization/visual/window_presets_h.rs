//! Pure-Rust port of `videolan/vlc` `modules/visualization/visual/window_presets.h`.
//!
//! Upstream header: `modules/visualization/visual/window_presets.h`
//! Copyright (C) 2014 Ronald Wright <logiconcepts819@gmail.com>
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).
//!
//! Variable names and display strings of FFT window presets supported by VLC's
//! spectrum analyzer visualization module.

#[allow(unused_imports)]
use crate::prelude::*;

/// Number of FFT window presets supported by VLC (`NB_WINDOWS`).
pub const NB_WINDOWS: usize = 5;

/// Variable option names of supported FFT window functions (`window_list`).
///
/// Order corresponds directly to the indices expected by `window_type`
/// (`NONE`, `HANN`, `FLATTOP`, `BLACKMANHARRIS`, `KAISER`) and [`WINDOW_LIST_TEXT`].
pub const WINDOW_LIST: [&str; NB_WINDOWS] = [
    "none",
    "hann",
    "flattop",
    "blackmanharris",
    "kaiser",
];

/// Human-readable display strings for supported FFT window functions (`window_list_text`).
///
/// In upstream VLC these literals are wrapped with `N_(...)` for gettext extraction.
pub const WINDOW_LIST_TEXT: [&str; NB_WINDOWS] = [
    "None",
    "Hann",
    "Flat Top",
    "Blackman-Harris",
    "Kaiser",
];

/// Paired FFT window preset identifier and display label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowPreset {
    /// Configuration option string from [`WINDOW_LIST`].
    pub name: &'static str,
    /// Human-readable display string from [`WINDOW_LIST_TEXT`].
    pub text: &'static str,
}

/// Combined table of all [`NB_WINDOWS`] FFT window presets in canonical order.
pub const WINDOW_PRESETS: [WindowPreset; NB_WINDOWS] = [
    WindowPreset {
        name: WINDOW_LIST[0],
        text: WINDOW_LIST_TEXT[0],
    },
    WindowPreset {
        name: WINDOW_LIST[1],
        text: WINDOW_LIST_TEXT[1],
    },
    WindowPreset {
        name: WINDOW_LIST[2],
        text: WINDOW_LIST_TEXT[2],
    },
    WindowPreset {
        name: WINDOW_LIST[3],
        text: WINDOW_LIST_TEXT[3],
    },
    WindowPreset {
        name: WINDOW_LIST[4],
        text: WINDOW_LIST_TEXT[4],
    },
];

/// Looks up the preset index in [`WINDOW_LIST`] using ASCII case-insensitive matching
/// (mirroring VLC's `strcasecmp(psz_preset, window_list[i])`).
pub fn find_window_preset_index(name: &str) -> VlcResult<usize> {
    WINDOW_LIST
        .iter()
        .position(|&entry| entry.eq_ignore_ascii_case(name))
        .ok_or_else(|| VlcError::NotFound(format!("unknown FFT window preset: {name}")))
}

/// Looks up the [`WindowPreset`] entry by option name (ASCII case-insensitive).
pub fn find_window_preset(name: &str) -> VlcResult<WindowPreset> {
    let idx = find_window_preset_index(name)?;
    Ok(WINDOW_PRESETS[idx])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_arrays_match_upstream_order_and_count() {
        assert_eq!(NB_WINDOWS, 5);
        assert_eq!(WINDOW_LIST.len(), NB_WINDOWS);
        assert_eq!(WINDOW_LIST_TEXT.len(), NB_WINDOWS);
        assert_eq!(WINDOW_PRESETS.len(), NB_WINDOWS);
        assert_eq!(
            WINDOW_LIST,
            ["none", "hann", "flattop", "blackmanharris", "kaiser"]
        );
        assert_eq!(
            WINDOW_LIST_TEXT,
            ["None", "Hann", "Flat Top", "Blackman-Harris", "Kaiser"]
        );
    }

    #[test]
    fn case_insensitive_lookup_resolves_all_presets() {
        for (expected_idx, (&name, &text)) in WINDOW_LIST
            .iter()
            .zip(WINDOW_LIST_TEXT.iter())
            .enumerate()
        {
            assert_eq!(find_window_preset_index(name), Ok(expected_idx));
            let upper = name.to_ascii_uppercase();
            let preset = find_window_preset(&upper).expect("preset should match case-insensitively");
            assert_eq!(preset.name, name);
            assert_eq!(preset.text, text);
        }
    }

    #[test]
    fn unknown_preset_returns_not_found_error() {
        assert_eq!(
            find_window_preset_index("hamming"),
            Err(VlcError::NotFound(
                "unknown FFT window preset: hamming".to_string()
            ))
        );
        assert!(find_window_preset("").is_err());
    }
}
