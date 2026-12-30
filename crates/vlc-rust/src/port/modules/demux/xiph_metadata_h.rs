//! Pure-Rust port of `videolan/vlc` `modules/demux/xiph_metadata.h`.
//!
//! Upstream file: `modules/demux/xiph_metadata.h` (Vorbis Comment parser header).
//! Upstream copyright: Copyright (C) 2008-2013 VLC authors and VideoLAN
//! (Authors: Laurent Aimar, Jean-Baptiste Kempf).
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

use crate::prelude::{
    EsCategory, VLC_TICK_INVALID, VlcFourcc, VlcMeta, VlcResult, VlcTick,
};

/// Single entry in the Kate i18n category lookup table (`Katei18nCategories`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct KateCategory {
    /// Raw Kate category tag (`psz_tag`).
    pub tag: &'static str,
    /// Human-readable i18n category label (`psz_i18n`).
    pub i18n_name: &'static str,
}

/// Kate stream category tag-to-description table (`Katei18nCategories[]`).
pub const KATE_I18N_CATEGORIES: [KateCategory; 18] = [
    // From Silvia's Mozilla list
    KateCategory {
        tag: "CC",
        i18n_name: "Closed captions",
    },
    KateCategory {
        tag: "SUB",
        i18n_name: "Subtitles",
    },
    KateCategory {
        tag: "TAD",
        i18n_name: "Textual audio descriptions",
    },
    KateCategory {
        tag: "KTV",
        i18n_name: "Karaoke",
    },
    KateCategory {
        tag: "TIK",
        i18n_name: "Ticker text",
    },
    KateCategory {
        tag: "AR",
        i18n_name: "Active regions",
    },
    KateCategory {
        tag: "NB",
        i18n_name: "Semantic annotations",
    },
    KateCategory {
        tag: "META",
        i18n_name: "Metadata",
    },
    KateCategory {
        tag: "TRX",
        i18n_name: "Transcript",
    },
    KateCategory {
        tag: "LRC",
        i18n_name: "Lyrics",
    },
    KateCategory {
        tag: "LIN",
        i18n_name: "Linguistic markup",
    },
    KateCategory {
        tag: "CUE",
        i18n_name: "Cue points",
    },
    // Grandfathered
    KateCategory {
        tag: "subtitles",
        i18n_name: "Subtitles",
    },
    KateCategory {
        tag: "spu-subtitles",
        i18n_name: "Subtitles (images)",
    },
    KateCategory {
        tag: "lyrics",
        i18n_name: "Lyrics",
    },
    // Kate specific
    KateCategory {
        tag: "K-SPU",
        i18n_name: "Subtitles (images)",
    },
    KateCategory {
        tag: "K-SLD-T",
        i18n_name: "Slides (text)",
    },
    KateCategory {
        tag: "K-SLD-I",
        i18n_name: "Slides (images)",
    },
];

/// Pure-Rust representation of `input_attachment_t` returned by `ParseFlacPicture`
/// and collected by `vorbis_ParseComment`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

impl InputAttachment {
    /// Creates a new attachment record.
    pub fn new(
        name: impl Into<String>,
        mime: impl Into<String>,
        description: impl Into<String>,
        data: Vec<u8>,
    ) -> Self {
        Self {
            name: name.into(),
            mime: mime.into(),
            description: description.into(),
            data,
        }
    }
}

/// Pure-Rust representation of `seekpoint_t` produced by `vorbis_ParseComment`
/// for chapter markers.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Seekpoint {
    pub time_offset: VlcTick,
    pub name: Option<String>,
}

impl Default for Seekpoint {
    fn default() -> Self {
        Self {
            time_offset: VLC_TICK_INVALID,
            name: None,
        }
    }
}

impl Seekpoint {
    /// Creates a seekpoint at the given microsecond tick offset.
    pub fn new(time_offset: VlcTick, name: Option<String>) -> Self {
        Self { time_offset, name }
    }
}

/// Pure-Rust representation of `es_format_t` fields updated during
/// `vorbis_ParseComment`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormatInfo {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub language: Option<String>,
    pub description: Option<String>,
}

impl Default for EsFormatInfo {
    fn default() -> Self {
        Self {
            cat: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            bitrate: 0,
            profile: -1,
            level: -1,
            language: None,
            description: None,
        }
    }
}

/// Looks up the human-readable category label for a Kate category tag
/// (`FindKateCategoryName`).
pub fn find_kate_category_name(tag: &str) -> Option<&'static str> {
    KATE_I18N_CATEGORIES
        .iter()
        .find(|entry| entry.tag == tag)
        .map(|entry| entry.i18n_name)
}

/// Safe Rust interface contract matching the declarations in `modules/demux/xiph_metadata.h`.
pub trait XiphMetadataApi {
    /// Parses a FLAC `METADATA_BLOCK_PICTURE` payload (`ParseFlacPicture`).
    fn parse_flac_picture(
        &self,
        data: &[u8],
        attachment_count: usize,
        cover_score: &mut i32,
        cover_idx: &mut Option<usize>,
    ) -> VlcResult<InputAttachment>;

    /// Parses a Vorbis comment metadata packet (`vorbis_ParseComment`).
    fn vorbis_parse_comment(
        &self,
        fmt: &mut EsFormatInfo,
        meta: &mut Option<VlcMeta>,
        data: &[u8],
        attachments: &mut Vec<InputAttachment>,
        cover_score: &mut i32,
        cover_idx: &mut Option<usize>,
        seekpoints: &mut Vec<Seekpoint>,
    ) -> VlcResult<()>;

    /// Resolves a Kate category tag to its human-readable name (`FindKateCategoryName`).
    fn find_kate_category_name(&self, tag: &str) -> Option<&'static str> {
        find_kate_category_name(tag)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kate_categories_table_completeness() {
        assert_eq!(KATE_I18N_CATEGORIES.len(), 18);
        for entry in &KATE_I18N_CATEGORIES {
            assert!(!entry.tag.is_empty());
            assert!(!entry.i18n_name.is_empty());
        }
        assert_eq!(KATE_I18N_CATEGORIES[0].tag, "CC");
        assert_eq!(KATE_I18N_CATEGORIES[0].i18n_name, "Closed captions");
        assert_eq!(KATE_I18N_CATEGORIES[17].tag, "K-SLD-I");
        assert_eq!(KATE_I18N_CATEGORIES[17].i18n_name, "Slides (images)");
    }

    #[test]
    fn find_kate_category_name_lookup() {
        assert_eq!(find_kate_category_name("SUB"), Some("Subtitles"));
        assert_eq!(find_kate_category_name("subtitles"), Some("Subtitles"));
        assert_eq!(
            find_kate_category_name("TAD"),
            Some("Textual audio descriptions")
        );
        assert_eq!(
            find_kate_category_name("spu-subtitles"),
            Some("Subtitles (images)")
        );
        assert_eq!(find_kate_category_name("K-SPU"), Some("Subtitles (images)"));
        assert_eq!(find_kate_category_name("K-SLD-T"), Some("Slides (text)"));
        assert_eq!(find_kate_category_name("LRC"), Some("Lyrics"));
        assert_eq!(find_kate_category_name("lyrics"), Some("Lyrics"));
        assert_eq!(find_kate_category_name("cc"), None);
        assert_eq!(find_kate_category_name(""), None);
        assert_eq!(find_kate_category_name("UNKNOWN"), None);
    }

    #[test]
    fn metadata_types_defaults_and_construction() {
        let sp = Seekpoint::default();
        assert_eq!(sp.time_offset, VLC_TICK_INVALID);
        assert_eq!(sp.name, None);

        let fmt = EsFormatInfo::default();
        assert_eq!(fmt.cat, EsCategory::Unknown);
        assert_eq!(fmt.profile, -1);
        assert_eq!(fmt.level, -1);

        let att = InputAttachment::new("cover.png", "image/png", "Front cover", vec![1, 2, 3]);
        assert_eq!(att.name, "cover.png");
        assert_eq!(att.mime, "image/png");
        assert_eq!(att.description, "Front cover");
        assert_eq!(att.data, vec![1, 2, 3]);
    }
}
