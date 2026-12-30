//! Pure-Rust port of `videolan/vlc` `modules/access/dvd_description.h`.
//!
//! DVD audio/subtitle `code_extension` description tables, karaoke cell/layout
//! tables, and karaoke audio track description builder.
//!
//! Upstream provenance:
//! - Source: `modules/access/dvd_description.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt::Write;

/// DVD audio track `code_extension` values as defined in the DVD-Video specification.
///
/// Maps `audio_attr_t.code_extension` to human-readable description strings.
pub const DVD_AUDIO_CODE_EXT: [Option<&'static str>; 5] = [
    // 0: unspecified
    None,
    // 1: normal
    None,
    // 2
    Some("Audio for visually impaired"),
    // 3
    Some("Director's comments"),
    // 4
    Some("Alternate director's comments"),
];

/// Forced caption `code_extension` value (`DVD_SUBP_CODE_EXT_FORCED`).
///
/// Older `libdvdread` versions (< 7.1.0) did not define this constant.
pub const DVD_SUBP_CODE_EXT_FORCED: u8 = 9;

/// DVD subtitle track `code_extension` values as defined in the DVD-Video specification.
///
/// Maps `subp_attr_t.code_extension` to human-readable description strings.
pub const DVD_SPU_CODE_EXT: [Option<&'static str>; 16] = [
    // 0: unspecified
    None,
    // 1: normal
    None,
    // 2
    Some("Large"),
    // 3
    Some("For children"),
    // 4
    None,
    // 5
    Some("Closed caption"),
    // 6
    Some("Closed caption (large)"),
    // 7
    Some("Closed caption (children)"),
    // 8
    None,
    // 9
    Some("Forced caption"),
    // 10
    None,
    // 11
    None,
    // 12
    None,
    // 13
    Some("Director's comments"),
    // 14
    Some("Director's comments (large)"),
    // 15
    Some("Director's comments (children)"),
];

/// Application type of a title set, kept in the low 4 bits of `vtsi_mat_t.vts_category`.
///
/// A value of `1` means every title of the set is one karaoke song.
pub const DVD_VTS_APP_KARAOKE: u8 = 1;

/// Song sections of a karaoke title, indexed by `cell_playback_t.cell_type`.
///
/// The player names chapters after them. Index `0` (`None`) means the disc did
/// not type its cells. Only meaningful inside a karaoke title set.
pub const DVD_KARAOKE_CELL_TYPE: [Option<&'static str>; 14] = [
    // 0: untyped
    None,
    // 1
    Some("Title picture"),
    // 2
    Some("Intro"),
    // 3
    Some("Song"),
    // 4
    Some("First climax"),
    // 5
    Some("Second climax"),
    // 6
    Some("Male vocal"),
    // 7
    Some("Female vocal"),
    // 8
    Some("Mixed vocals"),
    // 9
    Some("Interlude"),
    // 10
    Some("Interlude fade-in"),
    // 11
    Some("Interlude fade-out"),
    // 12
    Some("First ending"),
    // 13
    Some("Second ending"),
];

/// Raw value for [`DvdAudioAppMode::Unspecified`].
pub const DVD_AUDIO_APP_MODE_UNSPECIFIED: u8 = 0;
/// Raw value for [`DvdAudioAppMode::Karaoke`].
pub const DVD_AUDIO_APP_MODE_KARAOKE: u8 = 1;
/// Raw value for [`DvdAudioAppMode::Surround`].
pub const DVD_AUDIO_APP_MODE_SURROUND: u8 = 2;

/// DVD `audio_attr_t.application_mode` values (`3` is reserved).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DvdAudioAppMode {
    #[default]
    Unspecified = DVD_AUDIO_APP_MODE_UNSPECIFIED,
    Karaoke = DVD_AUDIO_APP_MODE_KARAOKE,
    Surround = DVD_AUDIO_APP_MODE_SURROUND,
}

impl DvdAudioAppMode {
    /// Converts a raw 2-bit `application_mode` field to [`DvdAudioAppMode`].
    ///
    /// Returns `None` for reserved or out-of-range values (e.g., `3`).
    pub const fn from_raw(raw: u8) -> Option<Self> {
        match raw {
            DVD_AUDIO_APP_MODE_UNSPECIFIED => Some(Self::Unspecified),
            DVD_AUDIO_APP_MODE_KARAOKE => Some(Self::Karaoke),
            DVD_AUDIO_APP_MODE_SURROUND => Some(Self::Surround),
            _ => None,
        }
    }
}

impl TryFrom<u8> for DvdAudioAppMode {
    type Error = VlcError;

    fn try_from(value: u8) -> VlcResult<Self> {
        Self::from_raw(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("reserved or invalid DVD audio application_mode: {value}"))
        })
    }
}

/// Channel layouts of a karaoke stream, indexed by `audio_attr_t.app_info.karaoke.channel_assignment`.
///
/// The codes match the AC-3 `acmod` of the stream (channels in bitstream order from
/// ATSC A/52 Annex C Table C3.1: `L`/`R` hold backing music, `M` holds guide melody,
/// `V1`/`V2` hold guide vocals).
pub const DVD_KARAOKE_LAYOUT: [Option<&'static str>; 8] = [
    None,
    None,
    // 2: L R
    Some("Karaoke without guide vocal"),
    // 3: L M R
    Some("Karaoke with separate guide melody"),
    // 4: L R V1
    Some("Karaoke with separate guide vocal"),
    // 5: L M R V1
    Some("Karaoke with separate guide melody and vocal"),
    // 6: L R V1 V2
    Some("Karaoke with separate guide vocals"),
    // 7: L M R V1 V2
    Some("Karaoke with separate guide melody and vocals"),
];

/// Karaoke application info fields mirroring `audio_attr_t.app_info.karaoke`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DvdKaraokeAppInfo {
    /// AC-3 `acmod` channel assignment code (`0..=7`).
    pub channel_assignment: u8,
    /// Karaoke mode (`0` = solo, non-zero = duet).
    pub mode: u8,
    /// Non-zero if an MC intro is present.
    pub mc_intro: u8,
    /// Karaoke version index (`0` = default, non-zero appends `performance {version + 1}`).
    pub version: u8,
}

/// Subset of DVD `audio_attr_t` fields required by [`dvd_karaoke_description`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DvdAudioAttr {
    /// `application_mode` (`0` = unspecified, `1` = karaoke, `2` = surround, `3` = reserved).
    pub application_mode: u8,
    /// Encoded channel count (`channels - 1` in IFO; `1` indicates stereo).
    pub channels: u8,
    /// Audio `code_extension` value.
    pub code_extension: u8,
    /// Karaoke application info (`app_info.karaoke`).
    pub karaoke: DvdKaraokeAppInfo,
}

/// Looks up the description for a DVD audio `code_extension` value.
pub fn dvd_audio_code_ext_description(code_extension: usize) -> Option<&'static str> {
    DVD_AUDIO_CODE_EXT.get(code_extension).copied().flatten()
}

/// Looks up the description for a DVD subtitle `code_extension` value.
pub fn dvd_spu_code_ext_description(code_extension: usize) -> Option<&'static str> {
    DVD_SPU_CODE_EXT.get(code_extension).copied().flatten()
}

/// Looks up the chapter/section name for a karaoke `cell_type` value.
pub fn dvd_karaoke_cell_type_description(cell_type: usize) -> Option<&'static str> {
    DVD_KARAOKE_CELL_TYPE.get(cell_type).copied().flatten()
}

/// Builds a track label for a karaoke audio stream, or returns `None` for any other stream.
///
/// A karaoke title either keeps the guide vocal on dedicated channels or offers two
/// stereo streams (with and without the guide vocal mixed in). Only the stream without
/// the guide vocal sets `application_mode = DVD_AUDIO_APP_MODE_KARAOKE`; the stream with
/// the guide vocal is detected by being plain stereo (`channels == 1`) inside a karaoke
/// title set (`karaoke_vts == true`) without an overriding `code_extension` label.
pub fn dvd_karaoke_description(attr: &DvdAudioAttr, karaoke_vts: bool) -> Option<String> {
    let layout = attr.karaoke.channel_assignment as usize;

    let base = if attr.application_mode == DVD_AUDIO_APP_MODE_KARAOKE {
        if attr.channels == 1 {
            // stereo
            "Karaoke without guide vocal"
        } else if attr.channels > 1 {
            DVD_KARAOKE_LAYOUT
                .get(layout)
                .copied()
                .flatten()
                .unwrap_or("Karaoke")
        } else {
            "Karaoke"
        }
    } else if karaoke_vts
        && attr.application_mode == DVD_AUDIO_APP_MODE_UNSPECIFIED
        && attr.channels == 1
        && dvd_audio_code_ext_description(attr.code_extension as usize).is_none()
    {
        "Karaoke with guide vocal"
    } else {
        return None;
    };

    let mut desc = String::from(base);
    if attr.karaoke.mode != 0 {
        desc.push_str(", duet");
    }
    if attr.karaoke.mc_intro != 0 {
        desc.push_str(", MC intro");
    }
    if attr.karaoke.version != 0 {
        let _ = write!(desc, ", performance {}", u32::from(attr.karaoke.version) + 1);
    }
    Some(desc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_extension_and_cell_type_tables() {
        assert_eq!(dvd_audio_code_ext_description(0), None);
        assert_eq!(dvd_audio_code_ext_description(1), None);
        assert_eq!(
            dvd_audio_code_ext_description(2),
            Some("Audio for visually impaired")
        );
        assert_eq!(dvd_audio_code_ext_description(99), None);

        assert_eq!(
            dvd_spu_code_ext_description(DVD_SUBP_CODE_EXT_FORCED as usize),
            Some("Forced caption")
        );
        assert_eq!(
            dvd_spu_code_ext_description(15),
            Some("Director's comments (children)")
        );
        assert_eq!(dvd_spu_code_ext_description(16), None);

        assert_eq!(dvd_karaoke_cell_type_description(0), None);
        assert_eq!(dvd_karaoke_cell_type_description(3), Some("Song"));
        assert_eq!(dvd_karaoke_cell_type_description(13), Some("Second ending"));
        assert_eq!(dvd_karaoke_cell_type_description(14), None);
    }

    #[test]
    fn karaoke_mode_multichannel_and_stereo_descriptions() {
        let stereo_no_guide = DvdAudioAttr {
            application_mode: DVD_AUDIO_APP_MODE_KARAOKE,
            channels: 1,
            code_extension: 0,
            karaoke: DvdKaraokeAppInfo {
                channel_assignment: 5,
                mode: 1,
                mc_intro: 1,
                version: 2,
            },
        };
        assert_eq!(
            dvd_karaoke_description(&stereo_no_guide, true).as_deref(),
            Some("Karaoke without guide vocal, duet, MC intro, performance 3")
        );

        let multichannel = DvdAudioAttr {
            application_mode: DVD_AUDIO_APP_MODE_KARAOKE,
            channels: 4,
            code_extension: 0,
            karaoke: DvdKaraokeAppInfo {
                channel_assignment: 5,
                mode: 0,
                mc_intro: 0,
                version: 0,
            },
        };
        assert_eq!(
            dvd_karaoke_description(&multichannel, false).as_deref(),
            Some("Karaoke with separate guide melody and vocal")
        );

        let invalid_layout = DvdAudioAttr {
            application_mode: DVD_AUDIO_APP_MODE_KARAOKE,
            channels: 2,
            code_extension: 0,
            karaoke: DvdKaraokeAppInfo {
                channel_assignment: 1,
                ..Default::default()
            },
        };
        assert_eq!(
            dvd_karaoke_description(&invalid_layout, false).as_deref(),
            Some("Karaoke")
        );
    }

    #[test]
    fn karaoke_vts_guide_vocal_fallback_and_non_karaoke() {
        let plain_stereo_in_karaoke_vts = DvdAudioAttr {
            application_mode: DVD_AUDIO_APP_MODE_UNSPECIFIED,
            channels: 1,
            code_extension: 1, // "normal" -> None in DVD_AUDIO_CODE_EXT
            karaoke: DvdKaraokeAppInfo::default(),
        };
        assert_eq!(
            dvd_karaoke_description(&plain_stereo_in_karaoke_vts, true).as_deref(),
            Some("Karaoke with guide vocal")
        );
        assert_eq!(
            dvd_karaoke_description(&plain_stereo_in_karaoke_vts, false),
            None
        );

        let commentary_in_karaoke_vts = DvdAudioAttr {
            code_extension: 3, // "Director's comments" rules out karaoke guess
            ..plain_stereo_in_karaoke_vts
        };
        assert_eq!(
            dvd_karaoke_description(&commentary_in_karaoke_vts, true),
            None
        );
    }

    #[test]
    fn audio_app_mode_enum_conversion() {
        assert_eq!(DVD_VTS_APP_KARAOKE, 1);
        assert_eq!(DvdAudioAppMode::from_raw(0), Some(DvdAudioAppMode::Unspecified));
        assert_eq!(DvdAudioAppMode::from_raw(1), Some(DvdAudioAppMode::Karaoke));
        assert_eq!(DvdAudioAppMode::from_raw(2), Some(DvdAudioAppMode::Surround));
        assert_eq!(DvdAudioAppMode::from_raw(3), None);
        assert!(DvdAudioAppMode::try_from(3).is_err());
    }
}
