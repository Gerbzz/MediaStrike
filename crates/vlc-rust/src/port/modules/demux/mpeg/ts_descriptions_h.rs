//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_descriptions.h`
//! (elementary stream description strings for MPEG-TS audio and SPU tracks).
//!
//! Upstream provenance:
//! - Source: `modules/demux/mpeg/ts_descriptions.h`
//! - Copyright (C) 2004-2016 VLC authors and VideoLAN, 2018 VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/* Audio tracks descriptions */

/// Clean effects audio track description (`DESC_CLEAN_EFFECTS`).
pub const DESC_CLEAN_EFFECTS: &str = "clean effects";

/// Visual impaired commentary audio track description (`DESC_VISUAL_IMPAIRED_COMMENTS`).
pub const DESC_VISUAL_IMPAIRED_COMMENTS: &str = "visual impaired commentary";

/// Main audio track description (`DESC_MAIN_AUDIO`).
pub const DESC_MAIN_AUDIO: &str = "Main audio";

/// Audio description for the visually impaired (`DESC_AUDIO_DESC_VISUALLY_IMPAIRED`).
pub const DESC_AUDIO_DESC_VISUALLY_IMPAIRED: &str = "Audio description for the visually impaired";

/// Clean audio for the hearing impaired (`DESC_CLEAN_AUDIO_HEARING_IMPAIRED`).
pub const DESC_CLEAN_AUDIO_HEARING_IMPAIRED: &str = "Clean audio for the hearing impaired";

/// Spoken subtitles for the visually impaired (`DESC_SPOKEN_SUBTITLES_VISUAL_IMP`).
pub const DESC_SPOKEN_SUBTITLES_VISUAL_IMP: &str = "Spoken subtitles for the visually impaired";

/* SPU tracks descriptions */

/// Teletext SPU track description (`DESC_TELETEXT`).
pub const DESC_TELETEXT: &str = "Teletext";

/// Teletext subtitles SPU track description (`DESC_TELETEXT_SUBTITLES`).
pub const DESC_TELETEXT_SUBTITLES: &str = "Teletext subtitles";

/// Teletext additional information SPU track description (`DESC_TELETEXT_ADDTNL_INFO`).
pub const DESC_TELETEXT_ADDTNL_INFO: &str = "Teletext: additional information";

/// Teletext program schedule SPU track description (`DESC_TELETEXT_SCHEDULE`).
pub const DESC_TELETEXT_SCHEDULE: &str = "Teletext: program schedule";

/// Teletext subtitles for the hearing impaired (`DESC_TELETEXT_SUBS_HEARING_IMPAIRED`).
pub const DESC_TELETEXT_SUBS_HEARING_IMPAIRED: &str = "Teletext subtitles: hearing impaired";

/// Same language dialogues subtitle description (`DESC_SUBS_SAME_LANG`).
pub const DESC_SUBS_SAME_LANG: &str = "Same language dialogues";

/// Foreign language dialogues subtitle description (`DESC_SUBS_FOREIGN_LANG`).
pub const DESC_SUBS_FOREIGN_LANG: &str = "Foreign language dialogues";

/// All dialogues subtitle description (`DESC_SUBS_ALL_LANG`).
pub const DESC_SUBS_ALL_LANG: &str = "All dialogues";

/// Hearing-impaired subtitle description (`DESC_SUBS_HEARING_IMPAIRED`).
pub const DESC_SUBS_HEARING_IMPAIRED: &str = "Description for the hearing impaired";

/// Transcripted audio description subtitle (`DESC_SUBS_AUDIO_DESCRIPTION_TRANS`).
pub const DESC_SUBS_AUDIO_DESCRIPTION_TRANS: &str = "Transcripted audio description";

/// Commentary subtitle description (`DESC_SUBS_COMMENTARY`).
pub const DESC_SUBS_COMMENTARY: &str = "Commentary";

/// All audio track description strings defined in `ts_descriptions.h`.
pub const AUDIO_DESCRIPTIONS: [&str; 6] = [
    DESC_CLEAN_EFFECTS,
    DESC_VISUAL_IMPAIRED_COMMENTS,
    DESC_MAIN_AUDIO,
    DESC_AUDIO_DESC_VISUALLY_IMPAIRED,
    DESC_CLEAN_AUDIO_HEARING_IMPAIRED,
    DESC_SPOKEN_SUBTITLES_VISUAL_IMP,
];

/// All SPU (teletext / subtitle) track description strings defined in `ts_descriptions.h`.
pub const SPU_DESCRIPTIONS: [&str; 11] = [
    DESC_TELETEXT,
    DESC_TELETEXT_SUBTITLES,
    DESC_TELETEXT_ADDTNL_INFO,
    DESC_TELETEXT_SCHEDULE,
    DESC_TELETEXT_SUBS_HEARING_IMPAIRED,
    DESC_SUBS_SAME_LANG,
    DESC_SUBS_FOREIGN_LANG,
    DESC_SUBS_ALL_LANG,
    DESC_SUBS_HEARING_IMPAIRED,
    DESC_SUBS_AUDIO_DESCRIPTION_TRANS,
    DESC_SUBS_COMMENTARY,
];

/// Returns the elementary stream category (`EsCategory::Audio` or `EsCategory::Spu`)
/// for a known MPEG-TS description constant, or `None` if unrecognized.
pub fn ts_description_category(description: &str) -> Option<EsCategory> {
    if AUDIO_DESCRIPTIONS.contains(&description) {
        Some(EsCategory::Audio)
    } else if SPU_DESCRIPTIONS.contains(&description) {
        Some(EsCategory::Spu)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_description_constants_match_upstream() {
        assert_eq!(DESC_CLEAN_EFFECTS, "clean effects");
        assert_eq!(DESC_VISUAL_IMPAIRED_COMMENTS, "visual impaired commentary");
        assert_eq!(DESC_MAIN_AUDIO, "Main audio");
        assert_eq!(
            DESC_AUDIO_DESC_VISUALLY_IMPAIRED,
            "Audio description for the visually impaired"
        );
        assert_eq!(
            DESC_CLEAN_AUDIO_HEARING_IMPAIRED,
            "Clean audio for the hearing impaired"
        );
        assert_eq!(
            DESC_SPOKEN_SUBTITLES_VISUAL_IMP,
            "Spoken subtitles for the visually impaired"
        );
    }

    #[test]
    fn spu_description_constants_match_upstream() {
        assert_eq!(DESC_TELETEXT, "Teletext");
        assert_eq!(DESC_TELETEXT_SUBTITLES, "Teletext subtitles");
        assert_eq!(DESC_TELETEXT_ADDTNL_INFO, "Teletext: additional information");
        assert_eq!(DESC_TELETEXT_SCHEDULE, "Teletext: program schedule");
        assert_eq!(
            DESC_TELETEXT_SUBS_HEARING_IMPAIRED,
            "Teletext subtitles: hearing impaired"
        );
        assert_eq!(DESC_SUBS_SAME_LANG, "Same language dialogues");
        assert_eq!(DESC_SUBS_FOREIGN_LANG, "Foreign language dialogues");
        assert_eq!(DESC_SUBS_ALL_LANG, "All dialogues");
        assert_eq!(
            DESC_SUBS_HEARING_IMPAIRED,
            "Description for the hearing impaired"
        );
        assert_eq!(
            DESC_SUBS_AUDIO_DESCRIPTION_TRANS,
            "Transcripted audio description"
        );
        assert_eq!(DESC_SUBS_COMMENTARY, "Commentary");
    }

    #[test]
    fn descriptions_are_unique_and_categorized() {
        for desc in AUDIO_DESCRIPTIONS {
            assert_eq!(ts_description_category(desc), Some(EsCategory::Audio));
        }
        for desc in SPU_DESCRIPTIONS {
            assert_eq!(ts_description_category(desc), Some(EsCategory::Spu));
        }
        assert_eq!(ts_description_category("Unknown track"), None);

        let mut all: Vec<&str> = Vec::with_capacity(AUDIO_DESCRIPTIONS.len() + SPU_DESCRIPTIONS.len());
        all.extend_from_slice(&AUDIO_DESCRIPTIONS);
        all.extend_from_slice(&SPU_DESCRIPTIONS);
        let total = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), total);
    }
}
