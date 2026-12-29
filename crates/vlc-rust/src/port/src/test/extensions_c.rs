//! Pure-Rust port of `videolan/vlc` `src/test/extensions.c` (and the extension
//! tables from `include/vlc_input_item.h` tested by it).
//!
//! Upstream provenance: `src/test/extensions.c` (Copyright (C) 2019 VLC authors and VideoLAN),
//! licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

use crate::prelude::*;

/// Master media container extensions (`MASTER_EXTENSIONS` in `include/vlc_input_item.h`).
///
/// Must remain in strictly ascending ASCII/lexicographical order for binary search.
pub const MASTER_EXTENSIONS: &[&str] = &[
    "asf", "avi", "divx",
    "f4v", "flv", "m1v",
    "m2v", "m4v", "mkv",
    "mov", "mp2", "mp2v",
    "mp4", "mp4v", "mpe",
    "mpeg", "mpeg1", "mpeg2",
    "mpeg4", "mpg", "mpv2",
    "mxf", "ogv", "ogx",
    "ps", "vro", "webm",
    "wmv", "wtv",
];

/// Subtitle slave extensions (`SLAVE_SPU_EXTENSIONS` in `include/vlc_input_item.h`).
///
/// Must remain in strictly ascending ASCII/lexicographical order for binary search.
pub const SLAVE_SPU_EXTENSIONS: &[&str] = &[
    "aqt", "ass", "cdg",
    "dks", "idx", "jss",
    "mpl2", "mpsub", "pjs",
    "psb", "rt", "sami", "sbv",
    "scc", "smi", "srt",
    "ssa", "stl", "sub",
    "tt", "ttml", "usf",
    "vtt", "webvtt",
];

/// Audio slave extensions (`SLAVE_AUDIO_EXTENSIONS` in `include/vlc_input_item.h`).
///
/// Must remain in strictly ascending ASCII/lexicographical order for binary search.
pub const SLAVE_AUDIO_EXTENSIONS: &[&str] = &[
    "aac", "ac3", "dts",
    "dtshd", "eac3", "flac",
    "m4a", "mp3", "pcm",
];

/// Verifies that every adjacent pair in `extensions` is strictly ascending in
/// byte-wise lexicographical order, matching `strcmp(extensions[i], extensions[i + 1]) < 0`
/// from `check_extensions` in `src/test/extensions.c`.
pub fn check_extensions(extensions: &[&str]) -> VlcResult<()> {
    for (idx, pair) in extensions.windows(2).enumerate() {
        let left = pair[0];
        let right = pair[1];
        if left.as_bytes() >= right.as_bytes() {
            return Err(VlcError::InvalidArg(format!(
                "extension ordering violation at index {idx}: {left:?} is not strictly less than {right:?}"
            )));
        }
    }
    Ok(())
}

/// Runs the upstream `main` check across `MASTER_EXTENSIONS`, `SLAVE_SPU_EXTENSIONS`,
/// and `SLAVE_AUDIO_EXTENSIONS`.
pub fn verify_all_extensions() -> VlcResult<()> {
    check_extensions(MASTER_EXTENSIONS)?;
    check_extensions(SLAVE_SPU_EXTENSIONS)?;
    check_extensions(SLAVE_AUDIO_EXTENSIONS)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_upstream_extension_lists_strictly_sorted() {
        assert_eq!(verify_all_extensions(), Ok(()));
    }

    #[test]
    fn test_check_extensions_empty_and_single() {
        assert_eq!(check_extensions(&[]), Ok(()));
        assert_eq!(check_extensions(&["srt"]), Ok(()));
    }

    #[test]
    fn test_check_extensions_rejects_unsorted_and_duplicate() {
        let unsorted = ["avi", "asf"];
        assert!(matches!(
            check_extensions(&unsorted),
            Err(VlcError::InvalidArg(_))
        ));

        let duplicate = ["aac", "aac"];
        assert!(matches!(
            check_extensions(&duplicate),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_extension_list_counts_and_binary_search() {
        assert_eq!(MASTER_EXTENSIONS.len(), 29);
        assert_eq!(SLAVE_SPU_EXTENSIONS.len(), 24);
        assert_eq!(SLAVE_AUDIO_EXTENSIONS.len(), 9);

        assert!(MASTER_EXTENSIONS.binary_search(&"mkv").is_ok());
        assert!(SLAVE_SPU_EXTENSIONS.binary_search(&"webvtt").is_ok());
        assert!(SLAVE_AUDIO_EXTENSIONS.binary_search(&"flac").is_ok());
        assert!(SLAVE_AUDIO_EXTENSIONS.binary_search(&"ogg").is_err());
    }
}
