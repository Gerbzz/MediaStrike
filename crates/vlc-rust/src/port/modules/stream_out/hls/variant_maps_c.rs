//! Pure-Rust port of `videolan/vlc` `modules/stream_out/hls/variant_maps.c`
//! (and its companion declarations in `modules/stream_out/hls/variant_maps.h`).
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use crate::prelude::*;

/// Opaque handle/identifier referencing an `hls_playlist` instance.
///
/// Replaces the C `struct hls_playlist *` pointer stored on
/// `hls_variant_stream_map` without requiring `unsafe` raw pointers or sibling
/// module coupling.
pub type HlsPlaylistRef = usize;

/// Variant stream represented by a group of ES string IDs (`struct hls_variant_stream_map`).
///
/// Represents parsed user input mapping elementary stream IDs to a shared HLS
/// variant playlist.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HlsVariantStreamMap {
    /// List of elementary stream string IDs belonging to this variant (`es_list`).
    pub es_list: Vec<String>,
    /// Optional reference to the playlist associated with this ES list (`playlist_ref`).
    pub playlist_ref: Option<HlsPlaylistRef>,
}

impl HlsVariantStreamMap {
    /// Creates an empty `HlsVariantStreamMap` with no ES IDs and `playlist_ref = None`.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Collection of parsed HLS variant stream maps (`hls_variant_stream_maps_t`).
pub type HlsVariantStreamMaps = Vec<HlsVariantStreamMap>;

/// State machine states for [`hls_variant_maps_parse_into`] (`enum hls_map_parser_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum HlsMapParserState {
    MapBegin,
    NewEsId,
    BuildEsId,
    MapEnd,
}

#[inline]
fn is_valid_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '/'
}

fn parser_new_esid(esid: &mut String, map: &mut HlsVariantStreamMap) {
    map.es_list.push(std::mem::take(esid));
}

/// Parses an HLS variant stream map specification string into a newly allocated
/// [`HlsVariantStreamMaps`] vector.
///
/// Grammar: `{es_id_1, es_id_2, ...}, {es_id_3, ...}` where whitespace (`' '`
/// and `'\t'`) is ignored and each ES ID consists of ASCII alphanumeric
/// characters or `'/'`.
pub fn hls_variant_maps_parse(input: &str) -> VlcResult<HlsVariantStreamMaps> {
    let mut out = HlsVariantStreamMaps::new();
    hls_variant_maps_parse_into(input, &mut out)?;
    Ok(out)
}

/// Parses an HLS variant stream map specification string into `out`
/// (`hls_variant_maps_Parse`).
///
/// Mirrors the C error semantics: if parsing fails at any point, `out` is
/// cleared via [`hls_variant_maps_destroy`] and `Err(VlcError::InvalidArg(..))`
/// is returned.
pub fn hls_variant_maps_parse_into(
    input: &str,
    out: &mut HlsVariantStreamMaps,
) -> VlcResult<()> {
    let mut current_esid = String::new();
    let mut current_map: Option<HlsVariantStreamMap> = None;
    let mut state = HlsMapParserState::MapBegin;

    for c in input.chars() {
        if c == ' ' || c == '\t' {
            continue;
        }

        match state {
            HlsMapParserState::MapBegin => {
                if c != '{' {
                    hls_variant_maps_destroy(out);
                    return Err(VlcError::InvalidArg(format!(
                        "expected '{{' at start of variant map, found {c:?}"
                    )));
                }
                current_map = Some(HlsVariantStreamMap::new());
                state = HlsMapParserState::NewEsId;
            }
            HlsMapParserState::NewEsId => {
                if !is_valid_char(c) {
                    hls_variant_maps_destroy(out);
                    return Err(VlcError::InvalidArg(format!(
                        "expected valid ES ID character, found {c:?}"
                    )));
                }
                current_esid.clear();
                current_esid.push(c);
                state = HlsMapParserState::BuildEsId;
            }
            HlsMapParserState::BuildEsId => {
                if c == ',' {
                    if let Some(map) = current_map.as_mut() {
                        parser_new_esid(&mut current_esid, map);
                    }
                    state = HlsMapParserState::NewEsId;
                } else if c == '}' {
                    if let Some(mut map) = current_map.take() {
                        parser_new_esid(&mut current_esid, &mut map);
                        out.push(map);
                    }
                    state = HlsMapParserState::MapEnd;
                } else if is_valid_char(c) {
                    current_esid.push(c);
                } else {
                    hls_variant_maps_destroy(out);
                    return Err(VlcError::InvalidArg(format!(
                        "invalid character {c:?} inside ES ID"
                    )));
                }
            }
            HlsMapParserState::MapEnd => {
                if c == ',' {
                    state = HlsMapParserState::MapBegin;
                } else {
                    hls_variant_maps_destroy(out);
                    return Err(VlcError::InvalidArg(format!(
                        "expected ',' after variant map, found {c:?}"
                    )));
                }
            }
        }
    }

    if state == HlsMapParserState::MapEnd {
        Ok(())
    } else {
        hls_variant_maps_destroy(out);
        Err(VlcError::InvalidArg(
            "unexpected end of variant map specification".to_string(),
        ))
    }
}

/// Clears and frees all variant maps in `maps` (`hls_variant_maps_Destroy`).
pub fn hls_variant_maps_destroy(maps: &mut HlsVariantStreamMaps) {
    maps.clear();
}

/// Finds the first variant stream map containing `es_id` (`hls_variant_map_FromESID`).
pub fn hls_variant_map_from_es_id<'a>(
    maps: &'a [HlsVariantStreamMap],
    es_id: &str,
) -> Option<&'a HlsVariantStreamMap> {
    maps.iter()
        .find(|map| map.es_list.iter().any(|id| id == es_id))
}

/// Mutable variant of [`hls_variant_map_from_es_id`].
pub fn hls_variant_map_from_es_id_mut<'a>(
    maps: &'a mut [HlsVariantStreamMap],
    es_id: &str,
) -> Option<&'a mut HlsVariantStreamMap> {
    maps.iter_mut()
        .find(|map| map.es_list.iter().any(|id| id == es_id))
}

/// Finds the first variant stream map associated with `playlist`
/// (`hls_variant_map_FromPlaylist`).
pub fn hls_variant_map_from_playlist<'a>(
    maps: &'a [HlsVariantStreamMap],
    playlist: Option<HlsPlaylistRef>,
) -> Option<&'a HlsVariantStreamMap> {
    maps.iter().find(|map| map.playlist_ref == playlist)
}

/// Mutable variant of [`hls_variant_map_from_playlist`].
pub fn hls_variant_map_from_playlist_mut<'a>(
    maps: &'a mut [HlsVariantStreamMap],
    playlist: Option<HlsPlaylistRef>,
) -> Option<&'a mut HlsVariantStreamMap> {
    maps.iter_mut().find(|map| map.playlist_ref == playlist)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_valid_single_and_multiple_maps() {
        let single = hls_variant_maps_parse("{video/0}").expect("valid single map");
        assert_eq!(single.len(), 1);
        assert_eq!(single[0].es_list, vec!["video/0"]);
        assert_eq!(single[0].playlist_ref, None);

        let multi = hls_variant_maps_parse(" { video/0 ,\taudio/1 } , { video/2, audio/3, sub/4 } ")
            .expect("valid multiple maps");
        assert_eq!(multi.len(), 2);
        assert_eq!(multi[0].es_list, vec!["video/0", "audio/1"]);
        assert_eq!(multi[1].es_list, vec!["video/2", "audio/3", "sub/4"]);
        assert_eq!(multi[0].playlist_ref, None);
        assert_eq!(multi[1].playlist_ref, None);
    }

    #[test]
    fn parse_invalid_inputs_and_cleanup_on_error() {
        let invalid_cases = [
            "",
            "   \t ",
            "{}",
            "{video/0,}",
            "{video/0},",
            "{video/0",
            "video/0",
            "{video-0}",
            "{video/0}{audio/1}",
            "{,audio/1}",
        ];

        for case in invalid_cases {
            let err = hls_variant_maps_parse(case).unwrap_err();
            assert!(
                matches!(err, VlcError::InvalidArg(_)),
                "expected InvalidArg for {case:?}, got {err:?}"
            );
        }

        // Verify `hls_variant_maps_parse_into` clears pre-existing/partial entries on failure.
        let mut out = hls_variant_maps_parse("{video/0}").unwrap();
        assert_eq!(out.len(), 1);
        let err = hls_variant_maps_parse_into("{audio/1}, {bad_char}", &mut out).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert!(out.is_empty());
    }

    #[test]
    fn lookup_from_es_id_and_playlist() {
        let mut maps = hls_variant_maps_parse("{video/0, audio/1}, {video/2, audio/3}").unwrap();

        let second = hls_variant_map_from_es_id_mut(&mut maps, "video/2").expect("video/2 exists");
        second.playlist_ref = Some(42);

        assert_eq!(
            hls_variant_map_from_es_id(&maps, "audio/1").map(|m| m.es_list.as_slice()),
            Some(&["video/0".to_string(), "audio/1".to_string()][..])
        );
        assert!(hls_variant_map_from_es_id(&maps, "unknown/9").is_none());

        assert_eq!(
            hls_variant_map_from_playlist(&maps, Some(42)).map(|m| m.es_list.as_slice()),
            Some(&["video/2".to_string(), "audio/3".to_string()][..])
        );
        assert_eq!(
            hls_variant_map_from_playlist(&maps, None).map(|m| m.es_list.as_slice()),
            Some(&["video/0".to_string(), "audio/1".to_string()][..])
        );
        assert!(hls_variant_map_from_playlist(&maps, Some(999)).is_none());
    }

    #[test]
    fn destroy_clears_maps() {
        let mut maps = hls_variant_maps_parse("{video/0, audio/1}").unwrap();
        assert_eq!(maps.len(), 1);
        hls_variant_maps_destroy(&mut maps);
        assert!(maps.is_empty());
    }
}
