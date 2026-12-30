//! Pure-Rust port of `videolan/vlc` `modules/misc/webservices/acoustid.c`
//! (with companion definitions from `modules/misc/webservices/acoustid.h` and
//! `modules/misc/webservices/json_helper.h`).
//!
//! # Upstream Provenance
//!
//! - Upstream file: `modules/misc/webservices/acoustid.c`
//! - Copyright (C) 2012 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::fmt;

use crate::prelude::*;

/// Default anonymized VideoLAN AcoustID proxy server host (`ACOUSTID_ANON_SERVER`).
pub const ACOUSTID_ANON_SERVER: &str = "fingerprint.videolan.org";

/// Default anonymized VideoLAN AcoustID proxy request path (`ACOUSTID_ANON_SERVER_PATH`).
pub const ACOUSTID_ANON_SERVER_PATH: &str = "/acoustid.php";

/// Fixed byte length of a MusicBrainz UUID string (`MB_ID_SIZE`).
pub const MB_ID_SIZE: usize = 36;

/// Maximum JSON nesting depth allowed when parsing AcoustID responses.
const MAX_JSON_DEPTH: usize = 128;

/// MusicBrainz recording match extracted from an AcoustID lookup (`acoustid_mb_result_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcoustidMbResult {
    /// Primary artist name (`psz_artist`).
    pub artist: Option<String>,
    /// Recording title (`psz_title`).
    pub title: Option<String>,
    /// Raw MusicBrainz recording ID buffer, up to 36 ASCII bytes (`s_musicbrainz_id`).
    pub musicbrainz_id: [u8; MB_ID_SIZE],
}

impl Default for AcoustidMbResult {
    fn default() -> Self {
        Self {
            artist: None,
            title: None,
            musicbrainz_id: [0u8; MB_ID_SIZE],
        }
    }
}

impl AcoustidMbResult {
    /// Returns the populated MusicBrainz ID prefix as a UTF-8 string slice, if valid.
    pub fn musicbrainz_id_str(&self) -> Option<&str> {
        let len = self
            .musicbrainz_id
            .iter()
            .position(|&b| b == 0)
            .unwrap_or(MB_ID_SIZE);
        std::str::from_utf8(&self.musicbrainz_id[..len]).ok()
    }
}

/// Single AcoustID fingerprint match (`acoustid_result_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AcoustidResult {
    /// Confidence score in `[0.0, 1.0]` (`d_score`).
    pub score: f64,
    /// AcoustID result UUID (`psz_id`).
    pub id: Option<String>,
    /// Associated MusicBrainz recordings (`recordings`).
    pub recordings: Vec<AcoustidMbResult>,
}

/// Collection of AcoustID lookup results (`acoustid_results_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AcoustidResults {
    /// Parsed AcoustID results (`p_results` / `count`).
    pub results: Vec<AcoustidResult>,
}

impl AcoustidResults {
    /// Returns the number of parsed AcoustID results (`count`).
    pub fn count(&self) -> usize {
        self.results.len()
    }
}

/// Fingerprint query input and output container (`acoustid_fingerprint_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AcoustidFingerprint {
    /// Chromaprint fingerprint string (`psz_fingerprint`).
    pub fingerprint: Option<String>,
    /// Track duration in seconds (`i_duration`).
    pub duration: u32,
    /// Parsed AcoustID results (`results`).
    pub results: AcoustidResults,
}

/// Configuration for AcoustID webservice requests (`acoustid_config_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AcoustidConfig {
    /// Optional custom AcoustID API host (`psz_server`); uses VideoLAN proxy when `None`.
    pub server: Option<String>,
    /// Optional AcoustID client API key (`psz_apikey`) used with a custom server.
    pub apikey: Option<String>,
}

/// Diagnostic log level emitted during AcoustID query/parsing.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AcoustidLogLevel {
    Debug,
    Warn,
    Error,
}

/// Optional observer for diagnostic messages emitted by `msg_Dbg` / `msg_Warn` / `vlc_error`.
pub trait AcoustidLogger {
    fn log(&mut self, level: AcoustidLogLevel, message: &str);
}

/// No-op logger used by default when callers do not inspect diagnostics.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoopAcoustidLogger;

impl AcoustidLogger for NoopAcoustidLogger {
    fn log(&mut self, _level: AcoustidLogLevel, _message: &str) {}
}

/// Transport abstraction replacing `json_retrieve_document` / `vlc_stream_NewURL`.
pub trait AcoustidTransport {
    /// Fetches the raw response body (already decompressed if needed) for `url`.
    fn retrieve_document(&mut self, url: &str) -> VlcResult<Vec<u8>>;
}

/// Releases heap fields owned by an [`AcoustidResult`] (`acoustid_result_release`).
pub fn acoustid_result_release(result: &mut AcoustidResult) {
    result.id = None;
    for rec in &mut result.recordings {
        rec.artist = None;
        rec.title = None;
        rec.musicbrainz_id = [0u8; MB_ID_SIZE];
    }
    result.recordings.clear();
}

/// Builds the AcoustID lookup URL from `cfg` and `data`, returning `Ok(None)` when
/// `data.fingerprint` is `None`.
pub fn build_lookup_url(
    cfg: &AcoustidConfig,
    data: &AcoustidFingerprint,
) -> VlcResult<Option<String>> {
    let Some(fingerprint) = data.fingerprint.as_deref() else {
        return Ok(None);
    };

    let url = if let Some(server) = cfg.server.as_deref() {
        format!(
            "https://{}/v2/lookup?client={}&meta=recordings+tracks+usermeta+releases&duration={}&fingerprint={}",
            server,
            cfg.apikey.as_deref().unwrap_or(""),
            data.duration,
            fingerprint
        )
    } else {
        format!(
            "https://{}{}?meta=recordings+tracks+usermeta+releases&duration={}&fingerprint={}",
            ACOUSTID_ANON_SERVER,
            ACOUSTID_ANON_SERVER_PATH,
            data.duration,
            fingerprint
        )
    };

    Ok(Some(url))
}

/// Parses an AcoustID JSON response buffer into `results` (`ParseJson`).
///
/// Returns `true` on valid `"status": "ok"` responses with a `"results"` array,
/// or `false` if parsing fails or required fields are invalid/missing.
pub fn parse_json(buffer: &[u8], results: &mut AcoustidResults) -> bool {
    let mut logger = NoopAcoustidLogger;
    parse_json_with_logger(buffer, results, &mut logger)
}

/// Parses an AcoustID JSON response buffer into `results` while forwarding VLC-style
/// diagnostic messages to `logger`.
pub fn parse_json_with_logger<L: AcoustidLogger>(
    buffer: &[u8],
    results: &mut AcoustidResults,
    logger: &mut L,
) -> bool {
    let json = match JsonParser::parse_root_object(buffer) {
        Ok(obj) => obj,
        Err(err) => {
            logger.log(AcoustidLogLevel::Error, &err.to_string());
            logger.log(AcoustidLogLevel::Debug, "error: could not parse json!");
            return false;
        }
    };

    let Some(status) = json_get_str(&json, "status") else {
        logger.log(AcoustidLogLevel::Warn, "status node not found or invalid");
        return false;
    };

    if status != "ok" {
        logger.log(AcoustidLogLevel::Warn, "Bad request status");
        return false;
    }

    let Some(result_nodes) = json_get_array(&json, "results") else {
        logger.log(AcoustidLogLevel::Warn, "Bad results array or no results");
        return false;
    };

    let mut parsed_results = vec![AcoustidResult::default(); result_nodes.len()];
    for (i, result_node) in result_nodes.iter().enumerate() {
        if let JsonValue::Object(obj) = result_node {
            let entry = &mut parsed_results[i];
            let score = json_get_num(obj, "score");
            if !score.is_nan() {
                entry.score = score;
            }
            entry.id = json_dupstring(obj, "id");
            parse_recordings(obj, entry, logger);
        }
    }

    results.results = parsed_results;
    true
}

/// Queries the AcoustID webservice using `transport` and populates `data.results`
/// (`acoustid_lookup_fingerprint`).
///
/// Mirrors upstream VLC behavior:
/// - Returns `Ok(())` immediately if `data.fingerprint` is `None`.
/// - Returns `Err(VlcError::Generic(_))` if document retrieval fails.
/// - Returns `Ok(())` after attempting JSON parsing even if no valid results were parsed.
pub fn acoustid_lookup_fingerprint<T: AcoustidTransport>(
    cfg: &AcoustidConfig,
    data: &mut AcoustidFingerprint,
    transport: &mut T,
) -> VlcResult<()> {
    let mut logger = NoopAcoustidLogger;
    acoustid_lookup_fingerprint_with_logger(cfg, data, transport, &mut logger)
}

/// Variant of [`acoustid_lookup_fingerprint`] that forwards diagnostic messages to `logger`.
pub fn acoustid_lookup_fingerprint_with_logger<T: AcoustidTransport, L: AcoustidLogger>(
    cfg: &AcoustidConfig,
    data: &mut AcoustidFingerprint,
    transport: &mut T,
    logger: &mut L,
) -> VlcResult<()> {
    let Some(url) = build_lookup_url(cfg, data)? else {
        return Ok(());
    };

    logger.log(
        AcoustidLogLevel::Debug,
        &format!("Querying AcoustID from {url}"),
    );

    let buffer = transport
        .retrieve_document(&url)
        .map_err(|err| VlcError::Generic(format!("acoustid document retrieval failed: {err}")))?;

    if parse_json_with_logger(&buffer, &mut data.results, logger) {
        logger.log(
            AcoustidLogLevel::Debug,
            &format!("results count == {}", data.results.count()),
        );
    } else {
        logger.log(AcoustidLogLevel::Debug, "No results");
    }

    Ok(())
}

fn parse_artists(artists: &[JsonValue], record: &mut AcoustidMbResult) {
    // Take only the main (first) artist, matching upstream `parse_artists`.
    let Some(first) = artists.first() else {
        return;
    };
    if let JsonValue::Object(obj) = first {
        record.artist = json_dupstring(obj, "name");
    }
}

fn parse_recordings<L: AcoustidLogger>(
    object: &JsonObject,
    result: &mut AcoustidResult,
    logger: &mut L,
) {
    let Some(recordings) = json_get_array(object, "recordings") else {
        return;
    };

    let mut parsed = vec![AcoustidMbResult::default(); recordings.len()];
    for (i, record_node) in recordings.iter().enumerate() {
        let JsonValue::Object(obj) = record_node else {
            break;
        };
        let record = &mut parsed[i];
        record.title = json_dupstring(obj, "title");
        if let Some(id) = json_get_str(obj, "id") {
            let bytes = id.as_bytes();
            let copy_len = bytes.len().min(MB_ID_SIZE);
            record.musicbrainz_id[..copy_len].copy_from_slice(&bytes[..copy_len]);
        }
        if let Some(artists) = json_get_array(obj, "artists") {
            parse_artists(artists, record);
        }
        logger.log(
            AcoustidLogLevel::Debug,
            &format!(
                "recording {i} title {} {:36} {}",
                record.title.as_deref().unwrap_or("(null)"),
                record.musicbrainz_id_str().unwrap_or(""),
                record.artist.as_deref().unwrap_or("(null)"),
            ),
        );
    }

    result.recordings = parsed;
}

// ---------------------------------------------------------------------------
// Self-contained JSON AST & RFC 8259 parser mirroring `demux/json/json.h`
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum JsonValue {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(JsonObject),
}

#[derive(Debug, Clone, PartialEq, Default)]
struct JsonObject {
    members: Vec<(String, JsonValue)>,
}

fn json_get<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a JsonValue> {
    obj.members
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v)
}

fn json_get_array<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a [JsonValue]> {
    match json_get(obj, name)? {
        JsonValue::Array(arr) => Some(arr.as_slice()),
        _ => None,
    }
}

fn json_get_str<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a str> {
    match json_get(obj, name)? {
        JsonValue::String(s) => Some(s.as_str()),
        _ => None,
    }
}

fn json_dupstring(obj: &JsonObject, name: &str) -> Option<String> {
    json_get_str(obj, name).map(ToOwned::to_owned)
}

fn json_get_num(obj: &JsonObject, name: &str) -> f64 {
    match json_get(obj, name) {
        Some(JsonValue::Number(n)) => *n,
        _ => f64::NAN,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct JsonParseError {
    offset: usize,
    msg: &'static str,
}

impl fmt::Display for JsonParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "JSON parse error at byte {}: {}", self.offset, self.msg)
    }
}

struct JsonParser<'a> {
    src: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn parse_root_object(src: &'a [u8]) -> Result<JsonObject, JsonParseError> {
        let mut parser = Self { src, pos: 0 };
        parser.skip_ws();
        let obj = parser.parse_object(0)?;
        parser.skip_ws();
        if parser.pos != parser.src.len() {
            return Err(parser.err("trailing data after root JSON object"));
        }
        Ok(obj)
    }

    fn err(&self, msg: &'static str) -> JsonParseError {
        JsonParseError {
            offset: self.pos,
            msg,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.src.get(self.pos).copied()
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

    fn expect_byte(&mut self, expected: u8) -> Result<(), JsonParseError> {
        match self.peek() {
            Some(b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(self.err("unexpected character")),
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, JsonParseError> {
        if depth > MAX_JSON_DEPTH {
            return Err(self.err("maximum JSON nesting depth exceeded"));
        }
        self.skip_ws();
        match self.peek() {
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b'{') => self.parse_object(depth + 1).map(JsonValue::Object),
            Some(b'[') => self.parse_array(depth + 1).map(JsonValue::Array),
            Some(b't') => self.parse_literal(b"true", JsonValue::Bool(true)),
            Some(b'f') => self.parse_literal(b"false", JsonValue::Bool(false)),
            Some(b'n') => self.parse_literal(b"null", JsonValue::Null),
            Some(b'-' | b'0'..=b'9') => self.parse_number().map(JsonValue::Number),
            Some(_) => Err(self.err("unexpected token")),
            None => Err(self.err("unexpected end of JSON input")),
        }
    }

    fn parse_literal(
        &mut self,
        literal: &[u8],
        value: JsonValue,
    ) -> Result<JsonValue, JsonParseError> {
        let end = self.pos.saturating_add(literal.len());
        if self.src.get(self.pos..end) == Some(literal) {
            self.pos = end;
            Ok(value)
        } else {
            Err(self.err("invalid literal"))
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonObject, JsonParseError> {
        if depth > MAX_JSON_DEPTH {
            return Err(self.err("maximum JSON nesting depth exceeded"));
        }
        self.expect_byte(b'{')?;
        self.skip_ws();
        let mut members = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonObject { members });
        }

        loop {
            self.skip_ws();
            if self.peek() != Some(b'"') {
                return Err(self.err("expected object key string"));
            }
            let key = self.parse_string()?;
            self.skip_ws();
            self.expect_byte(b':')?;
            let val = self.parse_value(depth)?;
            members.push((key, val));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(self.err("expected ',' or '}' in object")),
            }
        }
        Ok(JsonObject { members })
    }

    fn parse_array(&mut self, depth: usize) -> Result<Vec<JsonValue>, JsonParseError> {
        if depth > MAX_JSON_DEPTH {
            return Err(self.err("maximum JSON nesting depth exceeded"));
        }
        self.expect_byte(b'[')?;
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(items);
        }

        loop {
            let val = self.parse_value(depth)?;
            items.push(val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                _ => return Err(self.err("expected ',' or ']' in array")),
            }
        }
        Ok(items)
    }

    fn parse_string(&mut self) -> Result<String, JsonParseError> {
        self.expect_byte(b'"')?;
        let mut out = String::new();
        loop {
            let start = self.pos;
            while let Some(&b) = self.src.get(self.pos) {
                if b == b'"' || b == b'\\' || b < 0x20 {
                    break;
                }
                self.pos += 1;
            }

            if self.pos > start {
                let chunk = std::str::from_utf8(&self.src[start..self.pos])
                    .map_err(|_| self.err("invalid UTF-8 in string"))?;
                out.push_str(chunk);
            }

            match self.peek() {
                Some(b'"') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.pos += 1;
                    let esc = self.peek().ok_or_else(|| self.err("unterminated escape"))?;
                    self.pos += 1;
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
                                if self.src.get(self.pos..self.pos + 2) != Some(b"\\u") {
                                    return Err(self.err("unpaired high UTF-16 surrogate"));
                                }
                                self.pos += 2;
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(self.err("invalid low UTF-16 surrogate"));
                                }
                                let cp = 0x10000
                                    + (((u32::from(code) - 0xD800) << 10)
                                        | (u32::from(low) - 0xDC00));
                                let ch = char::from_u32(cp)
                                    .ok_or_else(|| self.err("invalid Unicode scalar value"))?;
                                out.push(ch);
                            } else if (0xDC00..=0xDFFF).contains(&code) {
                                return Err(self.err("unexpected low UTF-16 surrogate"));
                            } else {
                                let ch = char::from_u32(u32::from(code))
                                    .ok_or_else(|| self.err("invalid Unicode scalar value"))?;
                                out.push(ch);
                            }
                        }
                        _ => return Err(self.err("invalid JSON escape sequence")),
                    }
                }
                Some(_) => return Err(self.err("unescaped control character in string")),
                None => return Err(self.err("unterminated string")),
            }
        }
    }

    fn parse_hex4(&mut self) -> Result<u16, JsonParseError> {
        let slice = self
            .src
            .get(self.pos..self.pos + 4)
            .ok_or_else(|| self.err("incomplete \\uXXXX escape"))?;
        let mut val: u16 = 0;
        for &b in slice {
            let nibble = match b {
                b'0'..=b'9' => b - b'0',
                b'a'..=b'f' => b - b'a' + 10,
                b'A'..=b'F' => b - b'A' + 10,
                _ => return Err(self.err("invalid hex digit in \\uXXXX escape")),
            };
            val = (val << 4) | u16::from(nibble);
        }
        self.pos += 4;
        Ok(val)
    }

    fn parse_number(&mut self) -> Result<f64, JsonParseError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
            }
            Some(b'1'..=b'9') => {
                self.pos += 1;
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => return Err(self.err("invalid number")),
        }

        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(self.err("expected digit after decimal point"));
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
                return Err(self.err("expected digit in exponent"));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }

        let num_str = std::str::from_utf8(&self.src[start..self.pos])
            .map_err(|_| self.err("invalid UTF-8 in number"))?;
        num_str
            .parse::<f64>()
            .map_err(|_| self.err("failed to parse number"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockTransport {
        seen_urls: Vec<String>,
        response: VlcResult<Vec<u8>>,
    }

    impl AcoustidTransport for MockTransport {
        fn retrieve_document(&mut self, url: &str) -> VlcResult<Vec<u8>> {
            self.seen_urls.push(url.to_owned());
            self.response.clone()
        }
    }

    #[test]
    fn test_build_lookup_url_custom_and_anon() {
        let mut data = AcoustidFingerprint {
            fingerprint: None,
            duration: 215,
            results: AcoustidResults::default(),
        };
        let cfg_anon = AcoustidConfig::default();
        assert_eq!(build_lookup_url(&cfg_anon, &data).unwrap(), None);

        data.fingerprint = Some("AQADtMQy".to_owned());
        let anon_url = build_lookup_url(&cfg_anon, &data).unwrap().unwrap();
        assert_eq!(
            anon_url,
            "https://fingerprint.videolan.org/acoustid.php?meta=recordings+tracks+usermeta+releases&duration=215&fingerprint=AQADtMQy"
        );

        let cfg_custom = AcoustidConfig {
            server: Some("api.acoustid.org".to_owned()),
            apikey: Some("secret_key".to_owned()),
        };
        let custom_url = build_lookup_url(&cfg_custom, &data).unwrap().unwrap();
        assert_eq!(
            custom_url,
            "https://api.acoustid.org/v2/lookup?client=secret_key&meta=recordings+tracks+usermeta+releases&duration=215&fingerprint=AQADtMQy"
        );
    }

    #[test]
    fn test_parse_json_valid_acoustid_response_and_release() {
        let payload = br#"{
            "status": "ok",
            "results": [
                {
                    "id": "11111111-2222-3333-4444-555555555555",
                    "score": 0.9875,
                    "recordings": [
                        {
                            "id": "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
                            "title": "Blue in Green \uD834\uDD1E",
                            "artists": [
                                { "name": "Miles Davis" },
                                { "name": "Bill Evans" }
                            ]
                        }
                    ]
                }
            ]
        }"#;

        let mut results = AcoustidResults::default();
        assert!(parse_json(payload, &mut results));
        assert_eq!(results.count(), 1);
        let r = &mut results.results[0];
        assert!((r.score - 0.9875).abs() < 1e-9);
        assert_eq!(
            r.id.as_deref(),
            Some("11111111-2222-3333-4444-555555555555")
        );
        assert_eq!(r.recordings.len(), 1);
        let rec = &r.recordings[0];
        assert_eq!(rec.title.as_deref(), Some("Blue in Green \u{1D11E}"));
        assert_eq!(rec.artist.as_deref(), Some("Miles Davis"));
        assert_eq!(
            rec.musicbrainz_id_str(),
            Some("aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee")
        );

        acoustid_result_release(r);
        assert!(r.id.is_none());
        assert!(r.recordings.is_empty());
    }

    #[test]
    fn test_parse_json_invalid_and_error_statuses() {
        let mut results = AcoustidResults::default();
        assert!(!parse_json(b"{not-json", &mut results));
        assert!(!parse_json(br#"{"results": []}"#, &mut results));
        assert!(!parse_json(
            br#"{"status": "error", "results": []}"#,
            &mut results
        ));
        assert!(!parse_json(br#"{"status": "ok"}"#, &mut results));
        assert_eq!(results.count(), 0);
    }

    #[test]
    fn test_parse_json_edge_cases_truncation_and_nesting() {
        let payload = br#"{
            "status": "ok",
            "results": [
                "not-an-object",
                {
                    "id": "res-2",
                    "recordings": [
                        {
                            "id": "123456789012345678901234567890123456-extra",
                            "title": "Track One",
                            "artists": []
                        },
                        42,
                        {
                            "id": "should-not-be-parsed-after-break",
                            "title": "Track Three"
                        }
                    ]
                }
            ]
        }"#;

        let mut results = AcoustidResults::default();
        assert!(parse_json(payload, &mut results));
        assert_eq!(results.count(), 2);
        assert!(results.results[0].id.is_none());
        assert_eq!(results.results[1].score, 0.0);
        assert_eq!(results.results[1].recordings.len(), 3);
        assert_eq!(
            results.results[1].recordings[0].musicbrainz_id_str(),
            Some("123456789012345678901234567890123456")
        );
        assert!(results.results[1].recordings[0].artist.is_none());
        assert!(results.results[1].recordings[1].title.is_none());
        assert!(results.results[1].recordings[2].title.is_none());

        // Deeply nested JSON exceeds MAX_JSON_DEPTH without stack overflow.
        let mut deep = Vec::new();
        deep.extend_from_slice(br#"{"status":"ok","results":"#);
        for _ in 0..140 {
            deep.push(b'[');
        }
        for _ in 0..140 {
            deep.push(b']');
        }
        deep.push(b'}');
        let mut deep_results = AcoustidResults::default();
        assert!(!parse_json(&deep, &mut deep_results));
    }

    #[test]
    fn test_acoustid_lookup_fingerprint_with_mock_transport() {
        let cfg = AcoustidConfig::default();

        // None fingerprint short-circuits without invoking transport.
        let mut empty = AcoustidFingerprint::default();
        let mut transport = MockTransport {
            seen_urls: Vec::new(),
            response: Ok(br#"{"status":"ok","results":[]}"#.to_vec()),
        };
        acoustid_lookup_fingerprint(&cfg, &mut empty, &mut transport).unwrap();
        assert!(transport.seen_urls.is_empty());

        // Valid fingerprint fetches and populates results.
        let mut fp = AcoustidFingerprint {
            fingerprint: Some("FP_DATA".to_owned()),
            duration: 180,
            results: AcoustidResults::default(),
        };
        let mut ok_transport = MockTransport {
            seen_urls: Vec::new(),
            response: Ok(
                br#"{"status":"ok","results":[{"id":"abc","score":0.9,"recordings":[]}]}"#
                    .to_vec(),
            ),
        };
        acoustid_lookup_fingerprint(&cfg, &mut fp, &mut ok_transport).unwrap();
        assert_eq!(ok_transport.seen_urls.len(), 1);
        assert_eq!(fp.results.count(), 1);
        assert_eq!(fp.results.results[0].id.as_deref(), Some("abc"));

        // Transport failure returns VlcError::Generic.
        let mut fail_transport = MockTransport {
            seen_urls: Vec::new(),
            response: Err(VlcError::Io("connection reset".to_owned())),
        };
        let err = acoustid_lookup_fingerprint(&cfg, &mut fp, &mut fail_transport).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }
}
