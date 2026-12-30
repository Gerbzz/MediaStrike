//! Pure-Rust port of `videolan/vlc` `modules/misc/webservices/musicbrainz.c`
//! (and its companion header declarations from `modules/misc/webservices/musicbrainz.h`).
//!
//! Upstream provenance:
//! - Source: `modules/misc/webservices/musicbrainz.c`
//! - Copyright (C) 2019 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// Default MusicBrainz webservice host (`MUSICBRAINZ_DEFAULT_SERVER`).
pub const MUSICBRAINZ_DEFAULT_SERVER: &str = "musicbrainz.org";

/// Default Cover Art Archive host (`COVERARTARCHIVE_DEFAULT_SERVER`).
pub const COVERARTARCHIVE_DEFAULT_SERVER: &str = "coverartarchive.org";

/// A single track parsed from a MusicBrainz release medium (`musicbrainz_track_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MusicbrainzTrack {
    pub index: u32,
    pub title: Option<String>,
    pub artist: Option<String>,
}

/// A MusicBrainz release entry (`musicbrainz_release_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MusicbrainzRelease {
    pub id: Option<String>,
    pub group_id: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    /// Incomplete date matching MusicBrainz MMD 2.0 `def_incomplete-date`:
    /// `[0-9]{4}(-[0-9]{2})?(-[0-9]{2})?`
    pub date: Option<String>,
    pub coverart_url: Option<String>,
    pub tracks: Vec<MusicbrainzTrack>,
}

/// Collection of releases returned by a MusicBrainz recording/discid lookup (`musicbrainz_recording_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MusicbrainzRecording {
    pub releases: Vec<MusicbrainzRelease>,
}

/// Lookup configuration (`musicbrainz_config_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MusicbrainzConfig {
    pub mb_server: Option<String>,
    pub coverart_server: Option<String>,
}

/// Cover Art Archive lookup result (`coverartarchive_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CoverArtArchive {
    pub url: Option<String>,
}

/// Parsed JSON lookup handle (`musicbrainz_lookup_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MusicbrainzLookup {
    pub json: JsonObject,
}

/// Transport abstraction replacing `json_retrieve_document(p_obj, psz_url, &i_buffer)`.
pub trait MusicbrainzFetcher {
    fn fetch_document(&mut self, url: &str) -> VlcResult<Vec<u8>>;
}

/// Simple in-memory URL-to-payload fetcher for deterministic callers and tests.
#[derive(Debug, Clone, Default)]
pub struct MemoryFetcher {
    responses: HashMap<String, Vec<u8>>,
}

impl MemoryFetcher {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, url: impl Into<String>, body: impl Into<Vec<u8>>) {
        self.responses.insert(url.into(), body.into());
    }
}

impl MusicbrainzFetcher for MemoryFetcher {
    fn fetch_document(&mut self, url: &str) -> VlcResult<Vec<u8>> {
        self.responses
            .get(url)
            .cloned()
            .ok_or_else(|| VlcError::NotFound(format!("no document for {url}")))
    }
}

/// JSON value node mirroring VLC's `struct json_value` (`modules/demux/json/json.h`).
#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(JsonObject),
}

/// JSON object mirroring VLC's `struct json_object` (`modules/demux/json/json.h`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct JsonObject {
    pub members: Vec<(String, JsonValue)>,
}

impl JsonObject {
    /// Mirrors `json_get`.
    pub fn get(&self, name: &str) -> Option<&JsonValue> {
        self.members
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v)
    }

    /// Mirrors `json_get_object`.
    pub fn get_object(&self, name: &str) -> Option<&JsonObject> {
        match self.get(name) {
            Some(JsonValue::Object(obj)) => Some(obj),
            _ => None,
        }
    }

    /// Mirrors `json_get_array`.
    pub fn get_array(&self, name: &str) -> Option<&[JsonValue]> {
        match self.get(name) {
            Some(JsonValue::Array(arr)) => Some(arr.as_slice()),
            _ => None,
        }
    }

    /// Mirrors `json_get_str`.
    pub fn get_str(&self, name: &str) -> Option<&str> {
        match self.get(name) {
            Some(JsonValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Mirrors `json_dupstring`.
    pub fn dup_string(&self, name: &str) -> Option<String> {
        self.get_str(name).map(str::to_owned)
    }

    /// Mirrors `json_get_num` (returns `f64::NAN` when absent or non-numeric).
    pub fn get_num(&self, name: &str) -> f64 {
        match self.get(name) {
            Some(JsonValue::Number(n)) => *n,
            _ => f64::NAN,
        }
    }
}

/// Minimal RFC 8259 JSON parser replacing `json_parse` from `modules/demux/json`.
pub fn parse_json_object(input: &str) -> VlcResult<JsonObject> {
    let mut parser = JsonParser::new(input);
    parser.skip_ws();
    let obj = parser.parse_object()?;
    parser.skip_ws();
    if !parser.is_eof() {
        return Err(VlcError::InvalidArg(
            "unexpected trailing characters after JSON object".to_owned(),
        ));
    }
    Ok(obj)
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next_byte(&mut self) -> VlcResult<u8> {
        let b = self
            .peek()
            .ok_or_else(|| VlcError::InvalidArg("unexpected end of JSON input".to_owned()))?;
        self.pos += 1;
        Ok(b)
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn expect_byte(&mut self, expected: u8) -> VlcResult<()> {
        let b = self.next_byte()?;
        if b != expected {
            return Err(VlcError::InvalidArg(format!(
                "expected '{}' at byte {}, got '{}'",
                expected as char,
                self.pos - 1,
                b as char
            )));
        }
        Ok(())
    }

    fn parse_value(&mut self) -> VlcResult<JsonValue> {
        self.skip_ws();
        let b = self
            .peek()
            .ok_or_else(|| VlcError::InvalidArg("unexpected EOF expecting JSON value".to_owned()))?;
        match b {
            b'{' => Ok(JsonValue::Object(self.parse_object()?)),
            b'[' => Ok(JsonValue::Array(self.parse_array()?)),
            b'"' => Ok(JsonValue::String(self.parse_string()?)),
            b't' => {
                self.consume_literal(b"true")?;
                Ok(JsonValue::Bool(true))
            }
            b'f' => {
                self.consume_literal(b"false")?;
                Ok(JsonValue::Bool(false))
            }
            b'n' => {
                self.consume_literal(b"null")?;
                Ok(JsonValue::Null)
            }
            b'-' | b'0'..=b'9' => Ok(JsonValue::Number(self.parse_number()?)),
            other => Err(VlcError::InvalidArg(format!(
                "unexpected byte '{}' at offset {}",
                other as char, self.pos
            ))),
        }
    }

    fn consume_literal(&mut self, lit: &[u8]) -> VlcResult<()> {
        if self.bytes.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err(VlcError::InvalidArg(format!(
                "invalid JSON literal at offset {}",
                self.pos
            )))
        }
    }

    fn parse_object(&mut self) -> VlcResult<JsonObject> {
        self.expect_byte(b'{')?;
        self.skip_ws();
        let mut members = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonObject { members });
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            self.expect_byte(b':')?;
            let val = self.parse_value()?;
            members.push((key, val));
            self.skip_ws();
            match self.next_byte()? {
                b',' => continue,
                b'}' => break,
                other => {
                    return Err(VlcError::InvalidArg(format!(
                        "expected ',' or '}}' in JSON object, got '{}'",
                        other as char
                    )));
                }
            }
        }
        Ok(JsonObject { members })
    }

    fn parse_array(&mut self) -> VlcResult<Vec<JsonValue>> {
        self.expect_byte(b'[')?;
        self.skip_ws();
        let mut entries = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(entries);
        }
        loop {
            let val = self.parse_value()?;
            entries.push(val);
            self.skip_ws();
            match self.next_byte()? {
                b',' => continue,
                b']' => break,
                other => {
                    return Err(VlcError::InvalidArg(format!(
                        "expected ',' or ']' in JSON array, got '{}'",
                        other as char
                    )));
                }
            }
        }
        Ok(entries)
    }

    fn parse_string(&mut self) -> VlcResult<String> {
        self.expect_byte(b'"')?;
        let mut out = String::new();
        loop {
            let b = self.next_byte()?;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = self.next_byte()?;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                // High surrogate: require trailing \uXXXX low surrogate.
                                if self.next_byte()? != b'\\' || self.next_byte()? != b'u' {
                                    return Err(VlcError::InvalidArg(
                                        "unpaired high surrogate in JSON string".to_owned(),
                                    ));
                                }
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(VlcError::InvalidArg(
                                        "invalid low surrogate in JSON string".to_owned(),
                                    ));
                                }
                                let combined = 0x10000
                                    + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                                let ch = char::from_u32(combined).ok_or_else(|| {
                                    VlcError::InvalidArg("invalid Unicode scalar".to_owned())
                                })?;
                                out.push(ch);
                            } else {
                                let ch = char::from_u32(code as u32).ok_or_else(|| {
                                    VlcError::InvalidArg("invalid Unicode escape".to_owned())
                                })?;
                                out.push(ch);
                            }
                        }
                        other => {
                            return Err(VlcError::InvalidArg(format!(
                                "invalid JSON escape '\\{}'",
                                other as char
                            )));
                        }
                    }
                }
                c if c < 0x20 => {
                    return Err(VlcError::InvalidArg(
                        "unescaped control character in JSON string".to_owned(),
                    ));
                }
                _ => {
                    // Decode UTF-8 sequence starting from byte `b` at `self.pos - 1`.
                    let start = self.pos - 1;
                    let width = if b < 0x80 {
                        1
                    } else if b & 0xE0 == 0xC0 {
                        2
                    } else if b & 0xF0 == 0xE0 {
                        3
                    } else if b & 0xF8 == 0xF0 {
                        4
                    } else {
                        return Err(VlcError::InvalidArg("invalid UTF-8 in JSON string".to_owned()));
                    };
                    let end = start + width;
                    let slice = self.bytes.get(start..end).ok_or_else(|| {
                        VlcError::InvalidArg("truncated UTF-8 sequence in JSON string".to_owned())
                    })?;
                    let s = std::str::from_utf8(slice).map_err(|_| {
                        VlcError::InvalidArg("invalid UTF-8 sequence in JSON string".to_owned())
                    })?;
                    out.push_str(s);
                    self.pos = end;
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> VlcResult<u16> {
        let mut val: u16 = 0;
        for _ in 0..4 {
            let b = self.next_byte()?;
            let digit = match b {
                b'0'..=b'9' => (b - b'0') as u16,
                b'a'..=b'f' => (b - b'a' + 10) as u16,
                b'A'..=b'F' => (b - b'A' + 10) as u16,
                _ => {
                    return Err(VlcError::InvalidArg(
                        "invalid hex digit in JSON \\u escape".to_owned(),
                    ));
                }
            };
            val = (val << 4) | digit;
        }
        Ok(val)
    }

    fn parse_number(&mut self) -> VlcResult<f64> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
            }
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => {
                return Err(VlcError::InvalidArg("invalid JSON number".to_owned()));
            }
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(VlcError::InvalidArg(
                    "expected digit after decimal point in JSON number".to_owned(),
                ));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(VlcError::InvalidArg(
                    "expected exponent digits in JSON number".to_owned(),
                ));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let num_str = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| VlcError::InvalidArg("invalid UTF-8 in JSON number".to_owned()))?;
        num_str
            .parse::<f64>()
            .map_err(|_| VlcError::InvalidArg(format!("invalid JSON number: {num_str}")))
    }
}

/// Fetches and parses a JSON document from `url` (`musicbrainz_lookup`).
pub fn musicbrainz_lookup(
    fetcher: &mut dyn MusicbrainzFetcher,
    url: &str,
) -> VlcResult<MusicbrainzLookup> {
    let buffer = fetcher.fetch_document(url)?;
    let text = std::str::from_utf8(&buffer)
        .map_err(|_| VlcError::InvalidArg("MusicBrainz JSON response is not valid UTF-8".to_owned()))?;
    let json = parse_json_object(text)?;
    Ok(MusicbrainzLookup { json })
}

/// Releases a lookup handle (`musicbrainz_lookup_release`).
pub fn musicbrainz_lookup_release(_lookup: MusicbrainzLookup) {}

/// Populates a single track from a MusicBrainz track JSON object (`musicbrainz_fill_track`).
fn musicbrainz_fill_track(track_obj: &JsonObject) -> MusicbrainzTrack {
    let mut track = MusicbrainzTrack {
        title: track_obj.dup_string("title"),
        ..MusicbrainzTrack::default()
    };

    if let Some(array) = track_obj.get_array("artist-credit")
        && let Some(JsonValue::Object(artist_obj)) = array.first()
    {
        track.artist = artist_obj.dup_string("name");
    }

    // Upstream checked `pos != NAN`; guard NaN/negative/overflow cleanly in safe Rust.
    let pos = track_obj.get_num("position");
    if !pos.is_nan() && pos >= 0.0 && pos <= u32::MAX as f64 {
        track.index = pos as u32;
    }

    track
}

/// Checks if any release sharing `group_id` advertises front cover art
/// (`musicbrainz_has_cover_in_releasegroup`).
fn musicbrainz_has_cover_in_releasegroup(nodes: &[JsonValue], group_id: &str) -> bool {
    for node in nodes {
        let JsonValue::Object(obj) = node else {
            continue;
        };
        let Some(rg_obj) = obj.get_object("release-group") else {
            continue;
        };
        let Some(id) = rg_obj.get_str("id") else {
            continue;
        };
        if id != group_id {
            continue;
        }
        let Some(cover) = obj.get_object("cover-art-archive") else {
            continue;
        };
        if matches!(cover.get("front"), Some(JsonValue::Bool(true))) {
            return true;
        }
    }
    false
}

/// Joins artist credit names with `", "` (`musicbrainz_fill_artists`).
fn musicbrainz_fill_artists(array: &[JsonValue]) -> Option<String> {
    let mut joined: Option<String> = None;
    for entry in array {
        let JsonValue::Object(obj) = entry else {
            continue;
        };
        let Some(name) = obj.get_str("name") else {
            continue;
        };
        match &mut joined {
            None => joined = Some(name.to_owned()),
            Some(existing) => {
                existing.push_str(", ");
                existing.push_str(name);
            }
        }
    }
    joined
}

/// Populates a `MusicbrainzRelease` from a release JSON object (`musicbrainz_fill_release`).
fn musicbrainz_fill_release(release: &JsonObject) -> Option<MusicbrainzRelease> {
    let media_array = release.get_array("media")?;
    let JsonValue::Object(first_media) = media_array.first()? else {
        return None;
    };

    let tracks_array = first_media.get_array("tracks")?;
    if tracks_array.is_empty() {
        return None;
    }

    let mut out = MusicbrainzRelease::default();
    out.tracks.reserve(tracks_array.len());
    for entry in tracks_array {
        let JsonValue::Object(track_obj) = entry else {
            continue;
        };
        out.tracks.push(musicbrainz_fill_track(track_obj));
    }

    out.title = release.dup_string("title");
    out.id = release.dup_string("id");

    if let Some(rg) = release.get_object("release-group") {
        out.date = rg.dup_string("first-release-date");
        out.group_id = rg.dup_string("id");
        if let Some(artists) = rg.get_array("artist-credit") {
            out.artist = musicbrainz_fill_artists(artists);
        }
    }

    if let Some(events) = release.get_array("release-events")
        && let Some(JsonValue::Object(first_event)) = events.first()
        && let Some(event_date) = first_event.dup_string("date")
    {
        out.date = Some(event_date);
    }

    Some(out)
}

/// Releases a recording struct (`musicbrainz_recording_release`).
pub fn musicbrainz_recording_release(_recording: MusicbrainzRecording) {}

/// Parses a `MusicbrainzRecording` directly from a parsed JSON root object.
pub fn musicbrainz_parse_recording_object(root: &JsonObject) -> MusicbrainzRecording {
    let mut recording = MusicbrainzRecording::default();

    if let Some(releases) = root.get_array("releases")
        && !releases.is_empty()
    {
        recording.releases.reserve(releases.len());
        for node in releases {
            let JsonValue::Object(rel_obj) = node else {
                continue;
            };
            let Some(mut release) = musicbrainz_fill_release(rel_obj) else {
                continue;
            };

            // Try to find cover from other releases from the same group.
            if let Some(group_id) = release.group_id.as_deref()
                && release.coverart_url.is_none()
                && musicbrainz_has_cover_in_releasegroup(releases, group_id)
            {
                release.coverart_url = Some(coverartarchive_make_releasegroup_arturl(
                    Some(COVERARTARCHIVE_DEFAULT_SERVER),
                    group_id,
                ));
            }

            recording.releases.push(release);
        }
    }

    recording
}

/// Queries and parses a MusicBrainz API URL (`musicbrainz_lookup_recording_by_apiurl`).
pub fn musicbrainz_lookup_recording_by_apiurl(
    fetcher: &mut dyn MusicbrainzFetcher,
    url: &str,
) -> VlcResult<MusicbrainzRecording> {
    let lookup = musicbrainz_lookup(fetcher, url)?;
    let recording = musicbrainz_parse_recording_object(&lookup.json);
    musicbrainz_lookup_release(lookup);
    Ok(recording)
}

/// Builds a MusicBrainz DiscID JSON query URL (`musicbrainz_build_discid_json_url`).
pub fn musicbrainz_build_discid_json_url(
    server: Option<&str>,
    disc_id: &str,
    tail: Option<&str>,
) -> String {
    let host = server.unwrap_or(MUSICBRAINZ_DEFAULT_SERVER);
    match tail {
        Some(extra) => format!(
            "https://{host}/ws/2/discid/{disc_id}?fmt=json&inc=artist-credits+recordings+release-groups&cdstubs=no&{extra}"
        ),
        None => format!(
            "https://{host}/ws/2/discid/{disc_id}?fmt=json&inc=artist-credits+recordings+release-groups&cdstubs=no"
        ),
    }
}

/// Looks up a recording by CD TOC query string (`musicbrainz_lookup_recording_by_toc`).
pub fn musicbrainz_lookup_recording_by_toc(
    cfg: &MusicbrainzConfig,
    fetcher: &mut dyn MusicbrainzFetcher,
    toc: &str,
) -> VlcResult<MusicbrainzRecording> {
    let url = musicbrainz_build_discid_json_url(cfg.mb_server.as_deref(), "-", Some(toc));
    musicbrainz_lookup_recording_by_apiurl(fetcher, &url)
}

/// Looks up a recording by MusicBrainz DiscID (`musicbrainz_lookup_recording_by_discid`).
pub fn musicbrainz_lookup_recording_by_discid(
    cfg: &MusicbrainzConfig,
    fetcher: &mut dyn MusicbrainzFetcher,
    disc_id: &str,
) -> VlcResult<MusicbrainzRecording> {
    let url = musicbrainz_build_discid_json_url(cfg.mb_server.as_deref(), disc_id, None);
    musicbrainz_lookup_recording_by_apiurl(fetcher, &url)
}

/// Constructs a Cover Art Archive front-cover URL for a release-group
/// (`coverartarchive_make_releasegroup_arturl`).
pub fn coverartarchive_make_releasegroup_arturl(server: Option<&str>, group_id: &str) -> String {
    let host = server.unwrap_or(COVERARTARCHIVE_DEFAULT_SERVER);
    format!("https://{host}/release-group/{group_id}/front")
}

/// Releases a `CoverArtArchive` handle (`musicbrainz_release_covert_art` — spelling matches upstream).
pub fn musicbrainz_release_covert_art(_cover: CoverArtArchive) {}

/// Looks up a release-group on Cover Art Archive (`coverartarchive_lookup_releasegroup`).
pub fn coverartarchive_lookup_releasegroup(
    cfg: &MusicbrainzConfig,
    fetcher: &mut dyn MusicbrainzFetcher,
    id: &str,
) -> VlcResult<CoverArtArchive> {
    let host = cfg
        .coverart_server
        .as_deref()
        .unwrap_or(COVERARTARCHIVE_DEFAULT_SERVER);
    let url = format!("https://{host}/release-group/{id}");
    let lookup = musicbrainz_lookup(fetcher, &url)?;
    musicbrainz_lookup_release(lookup);
    Ok(CoverArtArchive { url: Some(url) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_discid_and_coverart_urls_with_defaults_and_overrides() {
        assert_eq!(
            musicbrainz_build_discid_json_url(None, "IeldkptAz1bQbKWGV83", None),
            "https://musicbrainz.org/ws/2/discid/IeldkptAz1bQbKWGV83?fmt=json&inc=artist-credits+recordings+release-groups&cdstubs=no"
        );
        assert_eq!(
            musicbrainz_build_discid_json_url(
                Some("mb.example.org"),
                "-",
                Some("toc=1+3+150+1000+2000+3000"),
            ),
            "https://mb.example.org/ws/2/discid/-?fmt=json&inc=artist-credits+recordings+release-groups&cdstubs=no&toc=1+3+150+1000+2000+3000"
        );
        assert_eq!(
            coverartarchive_make_releasegroup_arturl(None, "rg-123"),
            "https://coverartarchive.org/release-group/rg-123/front"
        );
        assert_eq!(
            coverartarchive_make_releasegroup_arturl(Some("caa.local"), "rg-123"),
            "https://caa.local/release-group/rg-123/front"
        );
    }

    #[test]
    fn lookup_by_toc_and_discid_parses_tracks_artists_dates_and_group_coverart() {
        let payload = br#"{
            "releases": [
                {
                    "id": "rel-1",
                    "title": "Demo Album",
                    "release-group": {
                        "id": "rg-42",
                        "first-release-date": "2001-05-01",
                        "artist-credit": [
                            { "name": "Alice" },
                            { "name": "Bob" }
                        ]
                    },
                    "release-events": [
                        { "date": "2002-07-14" }
                    ],
                    "cover-art-archive": { "front": false },
                    "media": [
                        {
                            "tracks": [
                                {
                                    "position": 1,
                                    "title": "Opening \"Theme\"\u0021",
                                    "artist-credit": [ { "name": "Alice" } ]
                                },
                                {
                                    "position": 2,
                                    "title": "Second Track"
                                }
                            ]
                        }
                    ]
                },
                {
                    "id": "rel-2",
                    "title": "Reissue",
                    "release-group": { "id": "rg-42" },
                    "cover-art-archive": { "front": true },
                    "media": [ { "tracks": [] } ]
                }
            ]
        }"#;

        let toc_url = "https://musicbrainz.org/ws/2/discid/-?fmt=json&inc=artist-credits+recordings+release-groups&cdstubs=no&toc=1+2+150+1000+2000";
        let disc_url = "https://mb.local/ws/2/discid/DISC123?fmt=json&inc=artist-credits+recordings+release-groups&cdstubs=no";

        let mut fetcher = MemoryFetcher::new();
        fetcher.insert(toc_url, payload.to_vec());
        fetcher.insert(disc_url, payload.to_vec());

        let cfg_default = MusicbrainzConfig::default();
        let rec = musicbrainz_lookup_recording_by_toc(
            &cfg_default,
            &mut fetcher,
            "toc=1+2+150+1000+2000",
        )
        .expect("TOC lookup should succeed");

        // Second release has empty tracks so musicbrainz_fill_release skips it,
        // while its cover-art-archive.front=true still supplies art for rg-42.
        assert_eq!(rec.releases.len(), 1);
        let rel = &rec.releases[0];
        assert_eq!(rel.id.as_deref(), Some("rel-1"));
        assert_eq!(rel.group_id.as_deref(), Some("rg-42"));
        assert_eq!(rel.title.as_deref(), Some("Demo Album"));
        assert_eq!(rel.artist.as_deref(), Some("Alice, Bob"));
        assert_eq!(rel.date.as_deref(), Some("2002-07-14"));
        assert_eq!(
            rel.coverart_url.as_deref(),
            Some("https://coverartarchive.org/release-group/rg-42/front")
        );
        assert_eq!(rel.tracks.len(), 2);
        assert_eq!(rel.tracks[0].index, 1);
        assert_eq!(rel.tracks[0].title.as_deref(), Some("Opening \"Theme\"!"));
        assert_eq!(rel.tracks[0].artist.as_deref(), Some("Alice"));
        assert_eq!(rel.tracks[1].index, 2);
        assert_eq!(rel.tracks[1].artist, None);
        musicbrainz_recording_release(rec);

        let cfg_custom = MusicbrainzConfig {
            mb_server: Some("mb.local".to_owned()),
            coverart_server: None,
        };
        let rec2 = musicbrainz_lookup_recording_by_discid(&cfg_custom, &mut fetcher, "DISC123")
            .expect("DiscID lookup should succeed");
        assert_eq!(rec2.releases.len(), 1);
    }

    #[test]
    fn coverartarchive_lookup_and_error_paths() {
        let mut fetcher = MemoryFetcher::new();
        fetcher.insert(
            "https://caa.test/release-group/rg-9",
            br#"{"images":[{"front":true}]}"#.to_vec(),
        );
        fetcher.insert(
            "https://caa.test/release-group/bad-json",
            b"{broken".to_vec(),
        );

        let cfg = MusicbrainzConfig {
            mb_server: None,
            coverart_server: Some("caa.test".to_owned()),
        };

        let art = coverartarchive_lookup_releasegroup(&cfg, &mut fetcher, "rg-9")
            .expect("valid CAA response should succeed");
        assert_eq!(
            art.url.as_deref(),
            Some("https://caa.test/release-group/rg-9")
        );
        musicbrainz_release_covert_art(art);

        assert!(matches!(
            coverartarchive_lookup_releasegroup(&cfg, &mut fetcher, "missing"),
            Err(VlcError::NotFound(_))
        ));
        assert!(matches!(
            coverartarchive_lookup_releasegroup(&cfg, &mut fetcher, "bad-json"),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn json_parser_handles_surrogate_pairs_and_numbers() {
        let obj = parse_json_object(r#"{"emoji":"\uD83C\uDFB5","pos":3.5e0,"ok":true}"#)
            .expect("valid JSON with surrogate pair should parse");
        assert_eq!(obj.get_str("emoji"), Some("\u{1F3B5}"));
        assert_eq!(obj.get_num("pos"), 3.5);
        assert!(obj.get_num("missing").is_nan());
    }
}
