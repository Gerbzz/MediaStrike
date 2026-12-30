//! Pure-Rust port of `videolan/vlc` `modules/stream_out/hls/variant_maps.h`
//! (with accompanying parser semantics from `modules/stream_out/hls/variant_maps.c`).
//!
//! Upstream provenance:
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! Represents HLS variant stream mappings parsed from user configuration
//! strings (e.g. `"{video/0,audio/1},{video/2,audio/3}"`), associating each
//! group of elementary-stream (ES) string IDs with an HLS playlist handle.

use crate::prelude::*;

/// Opaque handle referencing an associated HLS playlist (`struct hls_playlist *`).
///
/// Used after playlist creation to link an [`HlsVariantStreamMap`] to its target
/// playlist without raw pointers or cross-module ownership coupling.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct HlsPlaylistRef(pub usize);

impl HlsPlaylistRef {
    /// Creates a new opaque playlist reference from an arbitrary identifier.
    #[inline]
    pub const fn new(id: usize) -> Self {
        Self(id)
    }

    /// Returns the underlying numeric identifier.
    #[inline]
    pub const fn id(self) -> usize {
        self.0
    }
}

/// Variant stream represented by a group of elementary-stream string IDs
/// (`struct hls_variant_stream_map`).
///
/// This structure represents a single parsed `{es_id1,es_id2,...}` entry and
/// is used to route incoming elementary streams to the corresponding HLS
/// playlist.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct HlsVariantStreamMap {
    /// List of ES string identifiers belonging to this variant stream
    /// (`VLC_VECTOR(char *) es_list`).
    pub es_list: Vec<String>,
    /// Optional reference to the playlist associated with this list of ES
    /// (`struct hls_playlist *playlist_ref`).
    pub playlist_ref: Option<HlsPlaylistRef>,
}

impl HlsVariantStreamMap {
    /// Creates an empty variant stream map with no ES IDs and no playlist reference.
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns `true` if `es_id` is present in `self.es_list`.
    #[inline]
    pub fn contains_es_id(&self, es_id: &str) -> bool {
        self.es_list.iter().any(|id| id == es_id)
    }
}

/// Collection of parsed HLS variant stream maps (`hls_variant_stream_maps_t`).
pub type HlsVariantStreamMaps = Vec<HlsVariantStreamMap>;

/// Internal parser state machine for [`hls_variant_maps_parse_into`]
/// (`enum hls_map_parser_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum HlsMapParserState {
    MapBegin,
    NewEsId,
    BuildEsId,
    MapEnd,
}

#[inline]
const fn is_valid_es_id_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '/'
}

/// Parses an HLS variant stream map specification string into `out`
/// (`hls_variant_maps_Parse`).
///
/// Expected syntax: comma-separated `{es_id1,es_id2,...}` groups, where spaces
/// and horizontal tabs are ignored and each ES ID consists of ASCII
/// alphanumeric characters or `'/'` (e.g. `"{video/0,audio/1},{video/2}"`).
///
/// On failure, `out` is cleared (matching upstream `hls_variant_maps_Destroy`
/// error cleanup) and [`VlcError::InvalidArg`] is returned.
pub fn hls_variant_maps_parse_into(
    input: &str,
    out: &mut HlsVariantStreamMaps,
) -> VlcResult<()> {
    let mut state = HlsMapParserState::MapBegin;
    let mut current_map: Option<HlsVariantStreamMap> = None;
    let mut current_esid = String::new();

    for c in input.chars() {
        if c == ' ' || c == '\t' {
            continue;
        }

        match state {
            HlsMapParserState::MapBegin => {
                if c != '{' {
                    hls_variant_maps_destroy(out);
                    return Err(VlcError::InvalidArg(format!(
                        "expected '{{' to start variant map, found '{c}'"
                    )));
                }
                current_map = Some(HlsVariantStreamMap::new());
                state = HlsMapParserState::NewEsId;
            }
            HlsMapParserState::NewEsId => {
                if !is_valid_es_id_char(c) {
                    hls_variant_maps_destroy(out);
                    return Err(VlcError::InvalidArg(format!(
                        "invalid character '{c}' at start of ES ID"
                    )));
                }
                current_esid.clear();
                current_esid.push(c);
                state = HlsMapParserState::BuildEsId;
            }
            HlsMapParserState::BuildEsId => {
                if c == ',' {
                    if let Some(map) = current_map.as_mut() {
                        map.es_list.push(std::mem::take(&mut current_esid));
                    }
                    state = HlsMapParserState::NewEsId;
                } else if c == '}' {
                    if let Some(mut map) = current_map.take() {
                        map.es_list.push(std::mem::take(&mut current_esid));
                        out.push(map);
                    }
                    state = HlsMapParserState::MapEnd;
                } else if is_valid_es_id_char(c) {
                    current_esid.push(c);
                } else {
                    hls_variant_maps_destroy(out);
                    return Err(VlcError::InvalidArg(format!(
                        "invalid character '{c}' inside ES ID"
                    )));
                }
            }
            HlsMapParserState::MapEnd => {
                if c == ',' {
                    state = HlsMapParserState::MapBegin;
                } else {
                    hls_variant_maps_destroy(out);
                    return Err(VlcError::InvalidArg(format!(
                        "expected ',' after '}}', found '{c}'"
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
            "unexpected end of HLS variant map specification".to_string(),
        ))
    }
}

/// Parses an HLS variant stream map specification string and returns a newly
/// allocated [`HlsVariantStreamMaps`] vector.
pub fn hls_variant_maps_parse(input: &str) -> VlcResult<HlsVariantStreamMaps> {
    let mut maps = HlsVariantStreamMaps::new();
    hls_variant_maps_parse_into(input, &mut maps)?;
    Ok(maps)
}

/// Releases all variant stream maps and clears `maps`
/// (`hls_variant_maps_Destroy`).
#[inline]
pub fn hls_variant_maps_destroy(maps: &mut HlsVariantStreamMaps) {
    maps.clear();
}

/// Finds the first variant stream map containing `es_id`
/// (`hls_variant_map_FromESID`).
pub fn hls_variant_map_from_es_id<'a>(
    maps: &'a [HlsVariantStreamMap],
    es_id: &str,
) -> Option<&'a HlsVariantStreamMap> {
    maps.iter().find(|map| map.contains_es_id(es_id))
}

/// Mutable counterpart to [`hls_variant_map_from_es_id`].
pub fn hls_variant_map_from_es_id_mut<'a>(
    maps: &'a mut [HlsVariantStreamMap],
    es_id: &str,
) -> Option<&'a mut HlsVariantStreamMap> {
    maps.iter_mut().find(|map| map.contains_es_id(es_id))
}

/// Finds the first variant stream map associated with `playlist`
/// (`hls_variant_map_FromPlaylist`).
pub fn hls_variant_map_from_playlist<'a>(
    maps: &'a [HlsVariantStreamMap],
    playlist: HlsPlaylistRef,
) -> Option<&'a HlsVariantStreamMap> {
    maps.iter()
        .find(|map| map.playlist_ref == Some(playlist))
}

/// Mutable counterpart to [`hls_variant_map_from_playlist`].
pub fn hls_variant_map_from_playlist_mut<'a>(
    maps: &'a mut [HlsVariantStreamMap],
    playlist: HlsPlaylistRef,
) -> Option<&'a mut HlsVariantStreamMap> {
    maps.iter_mut()
        .find(|map| map.playlist_ref == Some(playlist))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_valid_variant_maps_with_whitespace() {
        let maps = hls_variant_maps_parse(" { video/0 , audio/1 } , \t{video/2, sub/3} ")
            .expect("valid variant maps should parse");
        assert_eq!(maps.len(), 2);
        assert_eq!(maps[0].es_list, vec!["video/0", "audio/1"]);
        assert_eq!(maps[0].playlist_ref, None);
        assert_eq!(maps[1].es_list, vec!["video/2", "sub/3"]);
        assert_eq!(maps[1].playlist_ref, None);
    }

    #[test]
    fn parse_rejects_malformed_inputs_and_clears_output() {
        let invalid_cases = [
            "",
            "   \t ",
            "{}",
            "{video/0,}",
            "{,video/0}",
            "{video/0",
            "{video/0},",
            "{video/0}{audio/1}",
            "{video-0}",
            "video/0",
        ];

        for case in invalid_cases {
            let mut out = vec![HlsVariantStreamMap {
                es_list: vec!["stale/0".to_string()],
                playlist_ref: Some(HlsPlaylistRef::new(99)),
            }];
            let err = hls_variant_maps_parse_into(case, &mut out)
                .expect_err("malformed variant map should return InvalidArg");
            assert!(matches!(err, VlcError::InvalidArg(_)));
            assert!(out.is_empty(), "output must be cleared on parse error for {case:?}");
        }
    }

    #[test]
    fn lookup_by_es_id_and_playlist_ref() {
        let mut maps = hls_variant_maps_parse("{video/0,audio/0},{video/1,audio/1}")
            .expect("valid input");

        let p0 = HlsPlaylistRef::new(10);
        let p1 = HlsPlaylistRef::new(20);

        hls_variant_map_from_es_id_mut(&mut maps, "audio/0")
            .expect("audio/0 should match first map")
            .playlist_ref = Some(p0);
        hls_variant_map_from_es_id_mut(&mut maps, "video/1")
            .expect("video/1 should match second map")
            .playlist_ref = Some(p1);

        assert_eq!(
            hls_variant_map_from_es_id(&maps, "video/0").and_then(|m| m.playlist_ref),
            Some(p0)
        );
        assert_eq!(
            hls_variant_map_from_playlist(&maps, p1)
                .map(|m| m.es_list.as_slice()),
            Some(["video/1".to_string(), "audio/1".to_string()].as_slice())
        );
        assert!(hls_variant_map_from_es_id(&maps, "missing/9").is_none());
        assert!(hls_variant_map_from_playlist(&maps, HlsPlaylistRef::new(999)).is_none());

        hls_variant_maps_destroy(&mut maps);
        assert!(maps.is_empty());
    }
}
