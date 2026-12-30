//! Pure-Rust port of `videolan/vlc` `modules/demux/ytdl.c` (YT-DL extractor).
//!
//! Upstream provenance:
//! - Original file: `modules/demux/ytdl.c` (~750 LOC)
//! - Copyright (C) 2019-2020 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later as distributed with `videolan/vlc`.

use std::collections::HashMap;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::prelude::*;

/// Module subcategory (`SUBCAT_INPUT_STREAM_FILTER`).
pub const SUBCAT_INPUT_STREAM_FILTER: u32 = 301;

/// Module descriptor constants matching `vlc_module_begin() ... vlc_module_end()`.
pub const MODULE_SHORTNAME: &str = "YT-DL";
pub const MODULE_DESCRIPTION: &str = "YT-DL extractor";
pub const MODULE_CAPABILITY_DEMUX: &str = "demux";
pub const MODULE_PRIORITY_DEMUX: i32 = 7;
pub const MODULE_CAPABILITY_ACCESS: &str = "access";
pub const MODULE_PRIORITY_ACCESS: i32 = 0;
pub const MODULE_SHORTCUT: &str = "ytdl";

/// Option / variable names referenced by `ytdl.c`.
pub const VAR_YTDL: &str = "ytdl";
pub const VAR_YTDL_PATH: &str = "ytdl-path";
pub const VAR_PREFERRED_RESOLUTION: &str = "preferred-resolution";
pub const VAR_NETWORK_CACHING: &str = "network-caching";
pub const VAR_HTTP_USER_AGENT: &str = "http-user-agent";
pub const VAR_HTTP_REFERRER: &str = "http-referrer";

/// Option descriptions from `vlc_module_begin()`.
pub const YTDL_BOOL_TEXT: &str = "Enable YT-DL";
pub const YTDL_PATH_TEXT: &str = "Path to YT-DLP";
pub const YTDL_PATH_LONGTEXT: &str = "Path to YT-DLP";

/// Default executable path (`"yt-dlp" EXEEXT`).
pub const DEFAULT_YTDL_PATH: &str = if cfg!(windows) {
    "yt-dlp.exe"
} else {
    "yt-dlp"
};

/// Minimum selectable ES priority (`ES_PRIORITY_SELECTABLE_MIN`).
pub const ES_PRIORITY_SELECTABLE_MIN: i32 = 0;

/// Unset input duration sentinel (`INPUT_DURATION_UNSET = VLC_TICK_INVALID`).
pub const INPUT_DURATION_UNSET: VlcTick = VLC_TICK_INVALID;

/// Flag for `input_item_AddOption` (`VLC_INPUT_OPTION_UNIQUE`).
pub const VLC_INPUT_OPTION_UNIQUE: u32 = 0x1;

/// Standard VLC metadata keys used by `GetMeta`.
pub const VLC_META_TITLE: &str = "title";
pub const VLC_META_DESCRIPTION: &str = "description";
pub const VLC_META_ARTIST: &str = "artist";
pub const VLC_META_ARTWORK_URL: &str = "artwork_url";

/// Maximum JSON nesting depth to guard against pathological inputs.
const MAX_JSON_DEPTH: usize = 256;

/// Static module descriptor mirroring `vlc_module_begin()` metadata in `ytdl.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct YtdlModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: u32,
    pub demux_capability: &'static str,
    pub demux_priority: i32,
    pub access_capability: &'static str,
    pub access_priority: i32,
    pub access_shortcut: &'static str,
    pub default_ytdl_enabled: bool,
    pub default_ytdl_path: &'static str,
}

/// Canonical descriptor for the `ytdl` module and its `access` submodule.
pub const MODULE_DESCRIPTOR: YtdlModuleDescriptor = YtdlModuleDescriptor {
    shortname: MODULE_SHORTNAME,
    description: MODULE_DESCRIPTION,
    subcategory: SUBCAT_INPUT_STREAM_FILTER,
    demux_capability: MODULE_CAPABILITY_DEMUX,
    demux_priority: MODULE_PRIORITY_DEMUX,
    access_capability: MODULE_CAPABILITY_ACCESS,
    access_priority: MODULE_PRIORITY_ACCESS,
    access_shortcut: MODULE_SHORTCUT,
    default_ytdl_enabled: true,
    default_ytdl_path: DEFAULT_YTDL_PATH,
};

// ---------------------------------------------------------------------------
// Self-contained JSON representation and RFC 8259 parser (mirrors VLC json.h)
// ---------------------------------------------------------------------------

/// JSON value variants matching `enum json_type` / `struct json_value`.
#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    Null,
    Boolean(bool),
    Number(f64),
    String(String),
    Array(JsonArray),
    Object(JsonObject),
}

/// JSON array (`struct json_array`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct JsonArray {
    pub entries: Vec<JsonValue>,
}

impl JsonArray {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// JSON object (`struct json_object`), preserving member insertion order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct JsonObject {
    pub members: Vec<(String, JsonValue)>,
}

impl JsonObject {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, key: impl Into<String>, value: JsonValue) {
        self.members.push((key.into(), value));
    }

    /// Mirrors `json_get(const struct json_object *, const char *)`.
    pub fn get(&self, name: &str) -> Option<&JsonValue> {
        self.members
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v)
    }

    /// Mirrors `json_get_str(const struct json_object *, const char *)`.
    pub fn get_str(&self, name: &str) -> Option<&str> {
        match self.get(name)? {
            JsonValue::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Mirrors `json_get_num(const struct json_object *, const char *)`.
    /// Returns `f64::NAN` if the key is absent or not a JSON number.
    pub fn get_num(&self, name: &str) -> f64 {
        match self.get(name) {
            Some(JsonValue::Number(n)) => *n,
            _ => f64::NAN,
        }
    }

    /// Mirrors `json_get_object(const struct json_object *, const char *)`.
    pub fn get_object(&self, name: &str) -> Option<&JsonObject> {
        match self.get(name)? {
            JsonValue::Object(obj) => Some(obj),
            _ => None,
        }
    }
}

/// Convenience wrappers matching the free-function names in VLC's `json/json.h`.
pub fn json_get<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a JsonValue> {
    obj.get(name)
}

pub fn json_get_str<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a str> {
    obj.get_str(name)
}

pub fn json_get_num(obj: &JsonObject, name: &str) -> f64 {
    obj.get_num(name)
}

pub fn json_get_object<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a JsonObject> {
    obj.get_object(name)
}

pub fn json_free(obj: &mut JsonObject) {
    obj.members.clear();
}

/// Parse context mirroring `struct ytdl_json` and `json_read` / `json_parse_error`.
pub struct YtdlJsonReader<R: Read> {
    reader: R,
    killed: Option<Arc<AtomicBool>>,
    errors: Vec<String>,
}

impl<R: Read> YtdlJsonReader<R> {
    pub fn new(reader: R, killed: Option<Arc<AtomicBool>>) -> Self {
        Self {
            reader,
            killed,
            errors: Vec::new(),
        }
    }

    /// Mirrors `json_parse_error(void *data, const char *msg)`.
    pub fn parse_error(&mut self, msg: &str) {
        self.errors.push(msg.to_string());
    }

    pub fn errors(&self) -> &[String] {
        &self.errors
    }

    /// Mirrors `json_read(void *data, void *buf, size_t size)`.
    pub fn read_chunk(&mut self, buf: &mut [u8]) -> usize {
        loop {
            if self
                .killed
                .as_ref()
                .is_some_and(|flag| flag.load(Ordering::Relaxed))
            {
                return 0;
            }
            match self.reader.read(buf) {
                Ok(n) => return n,
                Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(err) => {
                    self.parse_error(&format!("I/O read error: {err}"));
                    return 0;
                }
            }
        }
    }

    /// Reads all available bytes and parses the top-level JSON object (`json_parse`).
    pub fn parse_object(&mut self) -> VlcResult<JsonObject> {
        let mut raw = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = self.read_chunk(&mut buf);
            if n == 0 {
                break;
            }
            raw.extend_from_slice(&buf[..n]);
        }
        let text = match std::str::from_utf8(&raw) {
            Ok(s) => s,
            Err(err) => {
                let msg = format!("invalid UTF-8 in JSON stream: {err}");
                self.parse_error(&msg);
                return Err(VlcError::Generic(msg));
            }
        };
        match json_parse_str(text) {
            Ok(obj) => Ok(obj),
            Err(err) => {
                self.parse_error(&err.to_string());
                Err(err)
            }
        }
    }
}

/// Parses a JSON document string whose root value must be a JSON object.
pub fn json_parse_str(input: &str) -> VlcResult<JsonObject> {
    let mut parser = JsonParser::new(input);
    parser.skip_ws();
    let val = parser.parse_value(0)?;
    parser.skip_ws();
    if !parser.is_eof() {
        return Err(VlcError::Generic(format!(
            "trailing characters after JSON at byte {}",
            parser.pos
        )));
    }
    match val {
        JsonValue::Object(obj) => Ok(obj),
        _ => Err(VlcError::Generic("expected top-level JSON object".into())),
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    src: &'a str,
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            bytes: src.as_bytes(),
            src,
            pos: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            match b {
                b' ' | b'\t' | b'\n' | b'\r' => self.pos += 1,
                _ => break,
            }
        }
    }

    fn expect_byte(&mut self, expected: u8) -> VlcResult<()> {
        match self.peek() {
            Some(b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            Some(b) => Err(VlcError::Generic(format!(
                "expected '{}' at byte {}, found '{}'",
                expected as char, self.pos, b as char
            ))),
            None => Err(VlcError::Generic(format!(
                "unexpected EOF expecting '{}' at byte {}",
                expected as char, self.pos
            ))),
        }
    }

    fn parse_value(&mut self, depth: usize) -> VlcResult<JsonValue> {
        if depth > MAX_JSON_DEPTH {
            return Err(VlcError::Generic("JSON nesting depth exceeded".into()));
        }
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(depth + 1).map(JsonValue::Object),
            Some(b'[') => self.parse_array(depth + 1).map(JsonValue::Array),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b't') => self.parse_literal(b"true", JsonValue::Boolean(true)),
            Some(b'f') => self.parse_literal(b"false", JsonValue::Boolean(false)),
            Some(b'n') => self.parse_literal(b"null", JsonValue::Null),
            Some(b'-' | b'0'..=b'9') => self.parse_number().map(JsonValue::Number),
            Some(b) => Err(VlcError::Generic(format!(
                "unexpected byte '{}' at byte {}",
                b as char, self.pos
            ))),
            None => Err(VlcError::Generic("unexpected EOF in JSON value".into())),
        }
    }

    fn parse_literal(&mut self, lit: &[u8], value: JsonValue) -> VlcResult<JsonValue> {
        if self.bytes[self.pos..].starts_with(lit) {
            self.pos += lit.len();
            Ok(value)
        } else {
            Err(VlcError::Generic(format!(
                "invalid JSON literal at byte {}",
                self.pos
            )))
        }
    }

    fn parse_object(&mut self, depth: usize) -> VlcResult<JsonObject> {
        self.expect_byte(b'{')?;
        let mut obj = JsonObject::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(obj);
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            self.expect_byte(b':')?;
            let val = self.parse_value(depth)?;
            obj.insert(key, val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(obj);
                }
                _ => {
                    return Err(VlcError::Generic(format!(
                        "expected ',' or '}}' in JSON object at byte {}",
                        self.pos
                    )));
                }
            }
        }
    }

    fn parse_array(&mut self, depth: usize) -> VlcResult<JsonArray> {
        self.expect_byte(b'[')?;
        let mut arr = JsonArray::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(arr);
        }
        loop {
            let val = self.parse_value(depth)?;
            arr.entries.push(val);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(arr);
                }
                _ => {
                    return Err(VlcError::Generic(format!(
                        "expected ',' or ']' in JSON array at byte {}",
                        self.pos
                    )));
                }
            }
        }
    }

    fn parse_hex4(&mut self) -> VlcResult<u16> {
        if self.pos + 4 > self.bytes.len() {
            return Err(VlcError::Generic("truncated \\uXXXX escape".into()));
        }
        let hex_bytes = &self.bytes[self.pos..self.pos + 4];
        let hex = std::str::from_utf8(hex_bytes)
            .map_err(|_| VlcError::Generic("invalid UTF-8 in \\uXXXX escape".into()))?;
        let val = u16::from_str_radix(hex, 16)
            .map_err(|_| VlcError::Generic(format!("invalid hex escape '\\u{hex}'")))?;
        self.pos += 4;
        Ok(val)
    }

    fn parse_string(&mut self) -> VlcResult<String> {
        self.expect_byte(b'"')?;
        let mut out = String::new();
        while let Some(b) = self.peek() {
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b < 0x20 {
                return Err(VlcError::Generic(format!(
                    "unescaped control character in JSON string at byte {}",
                    self.pos
                )));
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = self.peek().ok_or_else(|| {
                    VlcError::Generic("unexpected EOF in JSON string escape".into())
                })?;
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
                            if !self.bytes[self.pos..].starts_with(b"\\u") {
                                return Err(VlcError::Generic(
                                    "missing low surrogate in JSON string".into(),
                                ));
                            }
                            self.pos += 2;
                            let low = self.parse_hex4()?;
                            if !(0xDC00..=0xDFFF).contains(&low) {
                                return Err(VlcError::Generic(
                                    "invalid low surrogate in JSON string".into(),
                                ));
                            }
                            let cp = 0x10000
                                + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                            let ch = char::from_u32(cp).ok_or_else(|| {
                                VlcError::Generic("invalid surrogate code point".into())
                            })?;
                            out.push(ch);
                        } else if (0xDC00..=0xDFFF).contains(&code) {
                            return Err(VlcError::Generic(
                                "unexpected lone low surrogate in JSON string".into(),
                            ));
                        } else {
                            let ch = char::from_u32(code as u32).ok_or_else(|| {
                                VlcError::Generic("invalid Unicode scalar value".into())
                            })?;
                            out.push(ch);
                        }
                    }
                    other => {
                        return Err(VlcError::Generic(format!(
                            "invalid JSON escape '\\{}'",
                            other as char
                        )));
                    }
                }
            } else {
                // Advance one full UTF-8 character from `self.src`.
                let rest = &self.src[self.pos..];
                let ch = rest.chars().next().ok_or_else(|| {
                    VlcError::Generic("unexpected EOF in UTF-8 JSON string".into())
                })?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err(VlcError::Generic("unterminated JSON string".into()))
    }

    fn parse_number(&mut self) -> VlcResult<f64> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(VlcError::Generic(
                        "leading zero in JSON number".into(),
                    ));
                }
            }
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => {
                return Err(VlcError::Generic(format!(
                    "invalid JSON number at byte {start}"
                )));
            }
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(VlcError::Generic(format!(
                    "missing fractional digits in JSON number at byte {}",
                    self.pos
                )));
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
                return Err(VlcError::Generic(format!(
                    "missing exponent digits in JSON number at byte {}",
                    self.pos
                )));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }
        let slice = &self.src[start..self.pos];
        slice.parse::<f64>().map_err(|err| {
            VlcError::Generic(format!("failed to parse JSON number '{slice}': {err}"))
        })
    }
}

// ---------------------------------------------------------------------------
// Process invocation (`ytdl_popen` / `vlc_kill`)
// ---------------------------------------------------------------------------

/// Spawns `ytdl_path` (`--flat-playlist --dump-single-json -- <src_url>`) and
/// parses its stdout as JSON, terminating and reaping the child afterward.
///
/// Mirrors `ytdl_popen`, `json_parse`, `kill(pid, SIGTERM)`, and `vlc_waitpid`.
pub fn run_ytdl_command(
    ytdl_path: &str,
    src_url: &str,
    killed: Option<Arc<AtomicBool>>,
) -> VlcResult<JsonObject> {
    let mut child: Child = Command::new(ytdl_path)
        .args(["--flat-playlist", "--dump-single-json", "--", src_url])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|err| VlcError::Io(format!("cannot start {ytdl_path}: {err}")))?;

    let stdout = child.stdout.take().ok_or_else(|| {
        let _ = child.kill();
        let _ = child.wait();
        VlcError::Generic("failed to capture yt-dlp stdout".into())
    })?;

    let mut reader = YtdlJsonReader::new(stdout, killed);
    let parsed = reader.parse_object();

    // Match `kill(pid, SIGTERM); vlc_close(jsdata.fd); vlc_waitpid(pid);`
    let _ = child.kill();
    let _ = child.wait();

    parsed.map_err(|_| VlcError::Generic("cannot extract infos".into()))
}

// ---------------------------------------------------------------------------
// Format & track selection (lines 133-321 of ytdl.c)
// ---------------------------------------------------------------------------

/// Returns `true` if `fmt` describes a streaming manifest (HLS, DASH, or ISM).
///
/// Mirrors `FormatHasManifest`.
pub fn format_has_manifest(fmt: &JsonObject) -> bool {
    let Some(protocol) = json_get_str(fmt, "protocol") else {
        return false;
    };
    if json_get_str(fmt, "manifest_url").is_none() {
        return false;
    }

    protocol.starts_with("m3u8")
        || protocol == "http_dash_segments"
        || protocol == "ism"
}

/// Returns the playable URL for `fmt`, preferring `"manifest_url"` when
/// [`format_has_manifest`] holds and falling back to `"url"`.
///
/// Mirrors `FormatURL`.
pub fn format_url(fmt: &JsonObject) -> Option<&str> {
    if format_has_manifest(fmt) {
        json_get_str(fmt, "manifest_url")
    } else {
        json_get_str(fmt, "url")
    }
}

/// Returns `true` if `fmt` carries the given track (`"acodec"` or `"vcodec"`).
///
/// yt-dlp sets the codec string to `"none"` when a format has no such track;
/// unknown/absent values are treated as present. Mirrors `FormatHasTrack`.
pub fn format_has_track(fmt: &JsonObject, codec: &str) -> bool {
    match json_get_str(fmt, codec) {
        Some(s) => s != "none",
        None => true,
    }
}

/// Compares two video heights relative to `pref_height`.
///
/// Prefers the highest resolution not above `pref_height`, or else the lowest
/// resolution above it (or the highest overall when `pref_height` is `NaN`).
/// Mirrors `CompareHeight` with C IEEE-754 `isless`/`isgreater`/`islessequal`
/// semantics for `NaN` values.
pub fn compare_height(h_a: f64, h_b: f64, pref_height: f64) -> i32 {
    if pref_height.is_nan() {
        if h_a > h_b {
            return 1;
        }
        if h_a < h_b {
            return -1;
        }
    } else if h_a <= pref_height {
        if !(h_b <= pref_height) {
            return 1;
        }
        if h_a > h_b {
            return 1;
        }
        if h_a < h_b {
            return -1;
        }
    } else {
        if h_b <= pref_height {
            return -1;
        }
        if h_a < h_b {
            return 1;
        }
        if h_a > h_b {
            return -1;
        }
    }

    0
}

/// Summary of tracks provided if a format is selected (`struct ytdl_tracks`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct YtdlTracks {
    pub manifest: bool,
    pub audio: bool,
    pub video: bool,
    pub lang: f64,
    pub height: f64,
    pub abr: f64,
}

impl Default for YtdlTracks {
    fn default() -> Self {
        Self {
            manifest: false,
            audio: false,
            video: false,
            lang: f64::NAN,
            height: f64::NAN,
            abr: f64::NAN,
        }
    }
}

/// Merges the tracks of `fmt` into `tracks` (`AddFormatTracks`).
pub fn add_format_tracks(tracks: &mut YtdlTracks, fmt: &JsonObject, pref_height: f64) {
    let lang = json_get_num(fmt, "language_preference");
    let abr = json_get_num(fmt, "abr");

    if format_has_track(fmt, "acodec") {
        tracks.audio = true;
    }

    if format_has_track(fmt, "vcodec") {
        let height = json_get_num(fmt, "height");
        if tracks.height.is_nan() || compare_height(height, tracks.height, pref_height) > 0 {
            tracks.height = height;
        }
        tracks.video = true;
    }

    if tracks.lang.is_nan() || lang > tracks.lang {
        tracks.lang = lang;
    }
    if tracks.abr.is_nan() || abr > tracks.abr {
        tracks.abr = abr;
    }
}

/// Computes the effective tracks played if `fmt` is selected (`GetFormatTracks`).
///
/// When `fmt` references a manifest, aggregates all formats in `fmts` sharing
/// the same `"manifest_url"`.
pub fn get_format_tracks(
    fmts: &[JsonValue],
    fmt: &JsonObject,
    pref_height: f64,
) -> YtdlTracks {
    let mut tracks = YtdlTracks {
        manifest: format_has_manifest(fmt),
        ..YtdlTracks::default()
    };

    if !tracks.manifest {
        add_format_tracks(&mut tracks, fmt, pref_height);
        return tracks;
    }

    let Some(url) = json_get_str(fmt, "manifest_url") else {
        return tracks;
    };

    for v in fmts {
        if let JsonValue::Object(obj) = v {
            if format_has_manifest(obj) && json_get_str(obj, "manifest_url") == Some(url) {
                add_format_tracks(&mut tracks, obj, pref_height);
            }
        }
    }

    tracks
}

/// Ranks two track summaries (`CompareTracks`).
///
/// Priority order:
/// 1. Non-mute (has audio)
/// 2. Non-blind (has video)
/// 3. Original audio language (`language_preference`)
/// 4. Best resolution relative to `pref_height`
/// 5. Has manifest
/// 6. Higher audio bitrate (`abr`)
pub fn compare_tracks(a: &YtdlTracks, b: &YtdlTracks, pref_height: f64) -> i32 {
    if a.audio != b.audio {
        return if a.audio { 1 } else { -1 };
    }

    if a.video != b.video {
        return if a.video { 1 } else { -1 };
    }

    if a.lang > b.lang {
        return 1;
    }
    if b.lang > a.lang {
        return -1;
    }

    let val = compare_height(a.height, b.height, pref_height);
    if val != 0 {
        return val;
    }

    if a.manifest != b.manifest {
        return if a.manifest { 1 } else { -1 };
    }

    if a.abr > b.abr {
        return 1;
    }
    if b.abr > a.abr {
        return -1;
    }

    0
}

/// Selects the best format object from `entry` (`PickFormat`).
///
/// `preferred_resolution` matches `var_InheritInteger(s, "preferred-resolution")`
/// where negative values mean no height limit (`NaN`).
pub fn pick_format(preferred_resolution: i64, entry: &JsonObject) -> Option<&JsonObject> {
    let Some(fmts_val) = json_get(entry, "formats") else {
        return Some(entry);
    };
    let JsonValue::Array(fmts) = fmts_val else {
        return None;
    };

    let pref_height = if preferred_resolution < 0 {
        f64::NAN
    } else {
        preferred_resolution as f64
    };

    let mut best_fmt: Option<&JsonObject> = None;
    let mut best = YtdlTracks::default();

    for v in &fmts.entries {
        let JsonValue::Object(fmt) = v else {
            continue;
        };
        let tracks = get_format_tracks(&fmts.entries, fmt, pref_height);

        // On a tie, prefer the later format as yt-dlp sorts worst to best.
        if best_fmt.is_none() || compare_tracks(&tracks, &best, pref_height) >= 0 {
            best_fmt = Some(fmt);
            best = tracks;
        }
    }

    best_fmt
}

// ---------------------------------------------------------------------------
// HTTP header propagation & ES output language priority wrapper
// ---------------------------------------------------------------------------

/// Extracts VLC HTTP variables (`"http-user-agent"`, `"http-referrer"`) from
/// `fmt["http_headers"]` (`SetHTTPHeaders`).
pub fn extract_http_headers(fmt: &JsonObject) -> Vec<(&'static str, String)> {
    let Some(headers) = json_get_object(fmt, "http_headers") else {
        return Vec::new();
    };

    let mut out = Vec::with_capacity(2);
    if let Some(ua) = json_get_str(headers, "User-Agent") {
        out.push((VAR_HTTP_USER_AGENT, ua.to_string()));
    }
    if let Some(ref_val) = json_get_str(headers, "Referer") {
        out.push((VAR_HTTP_REFERRER, ref_val.to_string()));
    }
    out
}

/// Applies extracted HTTP headers onto a `VlcValue` variable map (`SetHTTPHeaders`).
pub fn set_http_headers(vars: &mut HashMap<String, VlcValue>, fmt: &JsonObject) {
    for (varname, value) in extract_http_headers(fmt) {
        vars.insert(varname.to_string(), VlcValue::String(value));
    }
}

/// Formats `http_headers` as `"varname=value"` input item options (`AddHTTPOptions`).
pub fn add_http_options(item: &mut YtdlInputItem, fmt: &JsonObject) {
    for (varname, value) in extract_http_headers(fmt) {
        item.add_option(format!("{varname}={value}"), VLC_INPUT_OPTION_UNIQUE);
    }
}

/// Compares two BCP-47 / POSIX language codes by primary subtag (`LanguageMatch`).
///
/// Matches prefixes up to `'-'` or `'_'` case-insensitively (ASCII), requiring
/// non-empty equal prefix lengths.
pub fn language_match(a: &str, b: &str) -> bool {
    let prefix_len = |s: &str| s.find(['-', '_']).unwrap_or(s.len());
    let len = prefix_len(a);
    len > 0 && prefix_len(b) == len && a[..len].eq_ignore_ascii_case(&b[..len])
}

/// Elementary stream descriptor passed through `es_out_t::add`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtdlEsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub priority: i32,
    pub language: Option<String>,
}

/// Opaque elementary stream track handle (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct YtdlEsOutId(pub usize);

/// Downstream `es_out_t` sink receiving forwarded ES operations.
pub trait YtdlEsOutTarget {
    fn add(&mut self, fmt: &YtdlEsFormat) -> Option<YtdlEsOutId>;
    fn send(&mut self, id: YtdlEsOutId, frame: VlcFrame) -> VlcResult<()>;
    fn del(&mut self, id: YtdlEsOutId);
    fn control(&mut self, query: i32, value: Option<VlcValue>) -> VlcResult<Option<VlcValue>>;
}

/// Wrapper `es_out_t` that boosts audio track priority when its language matches
/// the language selected by `yt-dlp` (`EsOutAdd`..`EsOutDestroy`).
pub struct YtdlEsOut<T: YtdlEsOutTarget> {
    pub target: T,
    pub lang: Option<String>,
}

impl<T: YtdlEsOutTarget> YtdlEsOut<T> {
    pub fn new(target: T, lang: Option<String>) -> Self {
        Self { target, lang }
    }

    /// Mirrors `EsOutAdd`.
    pub fn add(&mut self, fmt: &YtdlEsFormat) -> Option<YtdlEsOutId> {
        if let (Some(pref_lang), Some(fmt_lang)) = (self.lang.as_deref(), fmt.language.as_deref()) {
            if fmt.cat == EsCategory::Audio
                && fmt.priority == ES_PRIORITY_SELECTABLE_MIN
                && language_match(fmt_lang, pref_lang)
            {
                let mut copy = fmt.clone();
                // Prefer the tracks in the language selected by yt-dlp
                copy.priority = ES_PRIORITY_SELECTABLE_MIN + 1;
                return self.target.add(&copy);
            }
        }
        self.target.add(fmt)
    }

    /// Mirrors `EsOutSend`.
    pub fn send(&mut self, id: YtdlEsOutId, frame: VlcFrame) -> VlcResult<()> {
        self.target.send(id, frame)
    }

    /// Mirrors `EsOutDel`.
    pub fn del(&mut self, id: YtdlEsOutId) {
        self.target.del(id);
    }

    /// Mirrors `EsOutControl`.
    pub fn control(&mut self, query: i32, value: Option<VlcValue>) -> VlcResult<Option<VlcValue>> {
        self.target.control(query, value)
    }

    /// Mirrors `EsOutDestroy` (no-op on the wrapper).
    pub fn destroy(self) -> T {
        self.target
    }
}

// ---------------------------------------------------------------------------
// Metadata, playlist items, and stream/demux controls
// ---------------------------------------------------------------------------

/// Extracts the first thumbnail URL from `entry["thumbnails"][0]["url"]` (`PickArt`).
pub fn pick_art(entry: &JsonObject) -> Option<&str> {
    let v = json_get(entry, "thumbnails")?;
    let JsonValue::Array(arr) = v else {
        return None;
    };
    let first = arr.entries.first()?;
    let JsonValue::Object(obj) = first else {
        return None;
    };
    json_get_str(obj, "url")
}

/// Populates `meta` from yt-dlp JSON fields (`GetMeta`).
pub fn get_meta(meta: &mut VlcMeta, json: &JsonObject) {
    if let Some(title) = json_get_str(json, "title") {
        meta.set(VLC_META_TITLE, title);
    }
    if let Some(desc) = json_get_str(json, "description") {
        meta.set(VLC_META_DESCRIPTION, desc);
    }
    if let Some(author) = json_get_str(json, "uploader") {
        meta.set(VLC_META_ARTIST, author);
    }
    if let Some(arturl) = pick_art(json) {
        meta.set(VLC_META_ARTWORK_URL, arturl);
    }
}

/// Playlist entry representation (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtdlInputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
    pub options: Vec<(String, u32)>,
}

impl YtdlInputItem {
    /// Mirrors `input_item_NewStream(uri, name, duration)`.
    pub fn new_stream(uri: impl Into<String>, name: impl Into<String>, duration: VlcTick) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration,
            meta: VlcMeta::new(),
            options: Vec::new(),
        }
    }

    /// Mirrors `input_item_AddOption(item, option, flags)`.
    pub fn add_option(&mut self, option: impl Into<String>, flags: u32) {
        let opt = option.into();
        if (flags & VLC_INPUT_OPTION_UNIQUE) != 0
            && self.options.iter().any(|(existing, _)| existing == &opt)
        {
            return;
        }
        self.options.push((opt, flags));
    }
}

/// Playlist container (`input_item_node_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct YtdlInputItemNode {
    pub items: Vec<YtdlInputItem>,
}

impl YtdlInputItemNode {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn append_item(&mut self, item: YtdlInputItem) {
        self.items.push(item);
    }
}

/// Converts a JSON item entry into a playlist `YtdlInputItem` and appends it to `node` (`ReadItem`).
pub fn read_item(
    preferred_resolution: i64,
    node: &mut YtdlInputItemNode,
    json: &JsonObject,
) -> VlcResult<()> {
    let fmt = pick_format(preferred_resolution, json)
        .ok_or_else(|| VlcError::Generic("no playable format found".into()))?;
    let url = format_url(fmt)
        .ok_or_else(|| VlcError::Generic("selected format has no URL".into()))?;

    let title = json_get_str(json, "title").unwrap_or(url);
    let duration = json_get_num(json, "duration");
    let ticks = if duration.is_nan() {
        INPUT_DURATION_UNSET
    } else {
        (duration * CLOCK_FREQ as f64).round() as VlcTick
    };

    let wrapurl = format!("ytdl://{url}");
    let mut item = YtdlInputItem::new_stream(wrapurl, title, ticks);
    get_meta(&mut item.meta, json);
    add_http_options(&mut item, fmt);
    node.append_item(item);
    Ok(())
}

/// Reads either a single item or a `"entries"` playlist array into `node` (`ReadDir`).
pub fn read_dir(
    preferred_resolution: i64,
    json: &JsonObject,
    node: &mut YtdlInputItemNode,
) -> VlcResult<()> {
    let Some(v) = json_get(json, "entries") else {
        return read_item(preferred_resolution, node, json);
    };
    let JsonValue::Array(arr) = v else {
        return Err(VlcError::Generic("entries is not a JSON array".into()));
    };

    for e in &arr.entries {
        if let JsonValue::Object(obj) = e {
            let _ = read_item(preferred_resolution, node, obj);
        }
    }

    Ok(())
}

/// VLC input item type returned by `STREAM_GET_TYPE` (`ITEM_TYPE_PLAYLIST`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum YtdlItemType {
    Playlist,
}

/// Stream/demux control queries handled by `Control` and `ControlNested`.
#[derive(Debug, PartialEq)]
pub enum YtdlControlQuery<'a> {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetType,
    GetPtsDelay,
    GetMeta(&'a mut VlcMeta),
    Other(i32),
}

/// Response returned from [`YtdlPlaylist::control`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum YtdlControlResult {
    Bool(bool),
    ItemType(YtdlItemType),
    Tick(VlcTick),
    Unit,
}

/// Demuxer step status returned by `DemuxNested`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eof,
    Error,
}

/// Nested demuxer instance opened when redirecting a single URL (`sys->source`).
pub trait YtdlNestedDemuxer {
    fn demux(&mut self) -> DemuxStatus;
    fn control(&mut self, query: YtdlControlQuery<'_>) -> VlcResult<YtdlControlResult>;
}

/// Runtime environment / object variables used by `OpenFilter`, `OpenAccess`, and `OpenCommon`.
pub trait YtdlHost {
    fn open_nested_demux(
        &mut self,
        url: &str,
        preferred_audio_lang: Option<&str>,
        vars: &HashMap<String, VlcValue>,
    ) -> Option<Box<dyn YtdlNestedDemuxer>>;

    fn log_debug(&mut self, _msg: &str) {}
    fn log_error(&mut self, _msg: &str) {}
}

/// Configuration variables inherited from the VLC object tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YtdlConfig {
    pub ytdl_enabled: bool,
    pub ytdl_path: Option<String>,
    pub preferred_resolution: i64,
    pub network_caching_ms: i64,
}

impl Default for YtdlConfig {
    fn default() -> Self {
        Self {
            ytdl_enabled: true,
            ytdl_path: Some(DEFAULT_YTDL_PATH.to_string()),
            preferred_resolution: -1,
            network_caching_ms: 1000,
        }
    }
}

/// Active mode of a [`YtdlPlaylist`] instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum YtdlMode {
    Playlist,
    Redirect,
}

/// Module private state mirroring `struct ytdl_playlist`.
pub struct YtdlPlaylist {
    pub json: JsonObject,
    pub source: Option<Box<dyn YtdlNestedDemuxer>>,
    pub preferred_audio_lang: Option<String>,
    pub vars: HashMap<String, VlcValue>,
    pub preferred_resolution: i64,
    pub network_caching_ms: i64,
    pub mode: YtdlMode,
}

impl YtdlPlaylist {
    /// Checks `http:` / `https:` URL schemes case-insensitively (`OpenFilter`).
    pub fn is_supported_filter_url(url: &str) -> bool {
        url.get(..5)
            .is_some_and(|p| p.eq_ignore_ascii_case("http:"))
            || url
                .get(..6)
                .is_some_and(|p| p.eq_ignore_ascii_case("https:"))
    }

    /// Strips a leading case-insensitive `ytdl://` prefix (`OpenAccess`).
    pub fn strip_access_scheme(url: &str) -> &str {
        if url
            .get(..7)
            .is_some_and(|p| p.eq_ignore_ascii_case("ytdl://"))
        {
            &url[7..]
        } else {
            url
        }
    }

    /// Entry point matching `OpenFilter` (`demux` capability, priority 7).
    pub fn open_filter(
        url: Option<&str>,
        config: &YtdlConfig,
        host: &mut dyn YtdlHost,
    ) -> VlcResult<Self> {
        let Some(url) = url else {
            return Err(VlcError::Generic("missing stream URL".into()));
        };
        if !Self::is_supported_filter_url(url) {
            return Err(VlcError::Generic("URL is not http: or https:".into()));
        }
        if !config.ytdl_enabled {
            return Err(VlcError::Generic("ytdl is disabled".into()));
        }
        Self::open_common(url, config, host)
    }

    /// Entry point matching `OpenAccess` (`access` capability, shortcut `"ytdl"`).
    pub fn open_access(
        url: &str,
        config: &YtdlConfig,
        host: &mut dyn YtdlHost,
    ) -> VlcResult<Self> {
        let stripped = Self::strip_access_scheme(url);
        Self::open_common(stripped, config, host)
    }

    /// Spawns `ytdl-path` for `src_url` and initializes either playlist or redirect mode (`OpenCommon`).
    pub fn open_common(
        src_url: &str,
        config: &YtdlConfig,
        host: &mut dyn YtdlHost,
    ) -> VlcResult<Self> {
        let path = config
            .ytdl_path
            .as_deref()
            .ok_or_else(|| VlcError::InvalidArg("missing ytdl-path".into()))?;

        let json = match run_ytdl_command(path, src_url, None) {
            Ok(obj) => obj,
            Err(err) => {
                host.log_debug(&format!("cannot extract infos: {err}"));
                return Err(VlcError::Generic("cannot extract infos".into()));
            }
        };

        Self::open_with_json(json, config, host)
    }

    /// Initializes `YtdlPlaylist` from already-parsed yt-dlp JSON (`OpenCommon` post-parse).
    pub fn open_with_json(
        mut json: JsonObject,
        config: &YtdlConfig,
        host: &mut dyn YtdlHost,
    ) -> VlcResult<Self> {
        if json_get(&json, "entries").is_some() {
            return Ok(Self {
                json,
                source: None,
                preferred_audio_lang: None,
                vars: HashMap::new(),
                preferred_resolution: config.preferred_resolution,
                network_caching_ms: config.network_caching_ms,
                mode: YtdlMode::Playlist,
            });
        }

        let mut vars = HashMap::new();
        let mut preferred_audio_lang: Option<String> = None;
        let mut demux: Option<Box<dyn YtdlNestedDemuxer>> = None;

        if let Some(fmt) = pick_format(config.preferred_resolution, &json) {
            if let Some(url) = format_url(fmt).map(str::to_string) {
                preferred_audio_lang = json_get_str(&json, "language").map(str::to_string);
                if let Some(lang) = preferred_audio_lang.as_deref() {
                    host.log_debug(&format!("preferred audio language: {lang}"));
                }

                // Prevent recursive ytdl invocation on redirected URLs.
                vars.insert(VAR_YTDL.to_string(), VlcValue::Bool(false));
                set_http_headers(&mut vars, fmt);

                demux = host.open_nested_demux(&url, preferred_audio_lang.as_deref(), &vars);
                if demux.is_none() {
                    host.log_error(&format!("cannot open URL: {url}"));
                } else {
                    host.log_debug(&format!("redirecting to: {url}"));
                }
            }
        }

        let Some(source) = demux else {
            json_free(&mut json);
            return Err(VlcError::Generic("cannot open redirected stream".into()));
        };

        Ok(Self {
            json,
            source: Some(source),
            preferred_audio_lang,
            vars,
            preferred_resolution: config.preferred_resolution,
            network_caching_ms: config.network_caching_ms,
            mode: YtdlMode::Redirect,
        })
    }

    /// Reads playlist items (`ReadDir`). Only valid in [`YtdlMode::Playlist`].
    pub fn read_dir(&self, node: &mut YtdlInputItemNode) -> VlcResult<()> {
        if self.mode != YtdlMode::Playlist {
            return Err(VlcError::Unsupported(
                "read_dir is only valid in playlist mode".into(),
            ));
        }
        read_dir(self.preferred_resolution, &self.json, node)
    }

    /// Executes a single demux step on the nested demuxer (`DemuxNested`).
    pub fn demux(&mut self) -> DemuxStatus {
        match self.source.as_mut() {
            Some(src) => src.demux(),
            None => DemuxStatus::Error,
        }
    }

    /// Handles stream/demux control queries (`Control` in playlist mode, `ControlNested` in redirect mode).
    pub fn control(&mut self, query: YtdlControlQuery<'_>) -> VlcResult<YtdlControlResult> {
        match self.mode {
            YtdlMode::Playlist => match query {
                YtdlControlQuery::CanSeek
                | YtdlControlQuery::CanFastSeek
                | YtdlControlQuery::CanPause
                | YtdlControlQuery::CanControlPace => Ok(YtdlControlResult::Bool(false)),
                YtdlControlQuery::GetType => Ok(YtdlControlResult::ItemType(YtdlItemType::Playlist)),
                YtdlControlQuery::GetPtsDelay => Ok(YtdlControlResult::Tick(vlc_tick_from_ms(
                    self.network_caching_ms,
                ))),
                YtdlControlQuery::GetMeta(_) | YtdlControlQuery::Other(_) => {
                    Err(VlcError::Generic("unsupported playlist control query".into()))
                }
            },
            YtdlMode::Redirect => {
                let Some(src) = self.source.as_mut() else {
                    return Err(VlcError::Generic("missing nested demuxer".into()));
                };
                match query {
                    YtdlControlQuery::GetMeta(meta) => {
                        get_meta(meta, &self.json);
                        src.control(YtdlControlQuery::GetMeta(meta))
                    }
                    other => src.control(other),
                }
            }
        }
    }

    /// Releases nested demuxer and parsed JSON state (`Close`).
    pub fn close(mut self) {
        self.source = None;
        json_free(&mut self.json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    struct RecordingEsOutTarget {
        added: Vec<YtdlEsFormat>,
    }

    impl RecordingEsOutTarget {
        fn new() -> Self {
            Self { added: Vec::new() }
        }
    }

    impl YtdlEsOutTarget for RecordingEsOutTarget {
        fn add(&mut self, fmt: &YtdlEsFormat) -> Option<YtdlEsOutId> {
            let id = YtdlEsOutId(self.added.len());
            self.added.push(fmt.clone());
            Some(id)
        }

        fn send(&mut self, _id: YtdlEsOutId, _frame: VlcFrame) -> VlcResult<()> {
            Ok(())
        }

        fn del(&mut self, _id: YtdlEsOutId) {}

        fn control(&mut self, _query: i32, _value: Option<VlcValue>) -> VlcResult<Option<VlcValue>> {
            Ok(None)
        }
    }

    struct MockNestedDemuxer {
        demux_calls: usize,
        artist_override: Option<String>,
    }

    impl YtdlNestedDemuxer for MockNestedDemuxer {
        fn demux(&mut self) -> DemuxStatus {
            self.demux_calls += 1;
            if self.demux_calls == 1 {
                DemuxStatus::Success
            } else {
                DemuxStatus::Eof
            }
        }

        fn control(&mut self, query: YtdlControlQuery<'_>) -> VlcResult<YtdlControlResult> {
            match query {
                YtdlControlQuery::GetMeta(meta) => {
                    if let Some(a) = &self.artist_override {
                        meta.set("nested_tag", a.as_str());
                    }
                    Ok(YtdlControlResult::Unit)
                }
                YtdlControlQuery::CanSeek => Ok(YtdlControlResult::Bool(true)),
                _ => Err(VlcError::Generic("unhandled".into())),
            }
        }
    }

    struct MockHost {
        opened_urls: Vec<String>,
        captured_vars: HashMap<String, VlcValue>,
        captured_lang: Option<String>,
        allow_open: bool,
    }

    impl MockHost {
        fn new(allow_open: bool) -> Self {
            Self {
                opened_urls: Vec::new(),
                captured_vars: HashMap::new(),
                captured_lang: None,
                allow_open,
            }
        }
    }

    impl YtdlHost for MockHost {
        fn open_nested_demux(
            &mut self,
            url: &str,
            preferred_audio_lang: Option<&str>,
            vars: &HashMap<String, VlcValue>,
        ) -> Option<Box<dyn YtdlNestedDemuxer>> {
            self.opened_urls.push(url.to_string());
            self.captured_vars = vars.clone();
            self.captured_lang = preferred_audio_lang.map(str::to_string);
            if self.allow_open {
                Some(Box::new(MockNestedDemuxer {
                    demux_calls: 0,
                    artist_override: Some("muxed".into()),
                }))
            } else {
                None
            }
        }
    }

    #[test]
    fn json_parser_and_accessors() {
        let raw = r#"{
            "title": "Demo \uD83D\uDE00 \"Video\"",
            "duration": 12.5,
            "is_live": false,
            "tags": ["a", "b"],
            "http_headers": { "User-Agent": "TestUA/1.0" }
        }"#;
        let mut reader = YtdlJsonReader::new(Cursor::new(raw.as_bytes()), None);
        let obj = reader.parse_object().expect("valid json");

        assert_eq!(json_get_str(&obj, "title"), Some("Demo 😀 \"Video\""));
        assert_eq!(json_get_num(&obj, "duration"), 12.5);
        assert!(json_get_num(&obj, "missing").is_nan());
        assert!(json_get_num(&obj, "title").is_nan());
        assert_eq!(
            json_get_object(&obj, "http_headers")
                .and_then(|h| json_get_str(h, "User-Agent")),
            Some("TestUA/1.0")
        );

        let bad = json_parse_str("[1, 2, 3]");
        assert!(bad.is_err());
    }

    #[test]
    fn format_selection_and_manifest_aggregation() {
        let json = json_parse_str(
            r#"{
                "formats": [
                    {
                        "url": "https://cdn.example/video_only_1080.mp4",
                        "acodec": "none",
                        "vcodec": "avc1",
                        "height": 1080
                    },
                    {
                        "url": "https://cdn.example/av_720.mp4",
                        "acodec": "mp4a",
                        "vcodec": "avc1",
                        "height": 720,
                        "abr": 128
                    },
                    {
                        "protocol": "m3u8_native",
                        "manifest_url": "https://cdn.example/master.m3u8",
                        "acodec": "mp4a",
                        "vcodec": "none",
                        "language_preference": 10,
                        "abr": 192
                    },
                    {
                        "protocol": "m3u8_native",
                        "manifest_url": "https://cdn.example/master.m3u8",
                        "acodec": "none",
                        "vcodec": "avc1",
                        "height": 720
                    },
                    {
                        "url": "https://cdn.example/av_1080.mp4",
                        "acodec": "mp4a",
                        "vcodec": "avc1",
                        "height": 1080,
                        "abr": 256
                    }
                ]
            }"#,
        )
        .unwrap();

        // With preferred-resolution = 720, the manifest entry combining 720p video + audio + lang_pref=10 wins.
        let picked_720 = pick_format(720, &json).expect("format picked");
        assert!(format_has_manifest(picked_720));
        assert_eq!(
            format_url(picked_720),
            Some("https://cdn.example/master.m3u8")
        );

        // CompareHeight behavior with NaN preference vs capped preference.
        assert_eq!(compare_height(1080.0, 720.0, f64::NAN), 1);
        assert_eq!(compare_height(720.0, 1080.0, 720.0), 1);
        assert_eq!(compare_height(1080.0, 1440.0, 720.0), 1);
    }

    #[test]
    fn metadata_http_headers_and_playlist_readdir() {
        let playlist_json = json_parse_str(
            r#"{
                "entries": [
                    {
                        "title": "Episode 1",
                        "description": "Pilot",
                        "uploader": "ChannelA",
                        "duration": 42.25,
                        "thumbnails": [ { "url": "https://img.example/1.jpg" } ],
                        "url": "https://media.example/ep1.webm",
                        "http_headers": {
                            "User-Agent": "Mozilla/5.0",
                            "Referer": "https://site.example/"
                        }
                    },
                    {
                        "url": "https://media.example/ep2.webm"
                    }
                ]
            }"#,
        )
        .unwrap();

        let mut host = MockHost::new(true);
        let mut pl =
            YtdlPlaylist::open_with_json(playlist_json, &YtdlConfig::default(), &mut host)
                .expect("playlist mode");
        assert_eq!(pl.mode, YtdlMode::Playlist);

        let mut node = YtdlInputItemNode::new();
        pl.read_dir(&mut node).expect("readdir");
        assert_eq!(node.items.len(), 2);

        let first = &node.items[0];
        assert_eq!(first.uri, "ytdl://https://media.example/ep1.webm");
        assert_eq!(first.name, "Episode 1");
        assert_eq!(first.duration, 42_250_000);
        assert_eq!(first.meta.get(VLC_META_TITLE), Some("Episode 1"));
        assert_eq!(first.meta.get(VLC_META_DESCRIPTION), Some("Pilot"));
        assert_eq!(first.meta.get(VLC_META_ARTIST), Some("ChannelA"));
        assert_eq!(
            first.meta.get(VLC_META_ARTWORK_URL),
            Some("https://img.example/1.jpg")
        );
        assert_eq!(
            first.options,
            vec![
                ("http-user-agent=Mozilla/5.0".to_string(), VLC_INPUT_OPTION_UNIQUE),
                (
                    "http-referrer=https://site.example/".to_string(),
                    VLC_INPUT_OPTION_UNIQUE
                ),
            ]
        );
        assert_eq!(node.items[1].duration, INPUT_DURATION_UNSET);
        assert_eq!(node.items[1].name, "https://media.example/ep2.webm");

        assert_eq!(
            pl.control(YtdlControlQuery::CanSeek).unwrap(),
            YtdlControlResult::Bool(false)
        );
        assert_eq!(
            pl.control(YtdlControlQuery::GetType).unwrap(),
            YtdlControlResult::ItemType(YtdlItemType::Playlist)
        );
        assert_eq!(
            pl.control(YtdlControlQuery::GetPtsDelay).unwrap(),
            YtdlControlResult::Tick(vlc_tick_from_ms(1000))
        );
        pl.close();
    }

    #[test]
    fn esout_language_match_and_nested_demux() {
        assert!(language_match("en-US", "EN_gb"));
        assert!(language_match("fr", "fr-FR"));
        assert!(!language_match("", ""));
        assert!(!language_match("en", "es"));

        let mut esout = YtdlEsOut::new(RecordingEsOutTarget::new(), Some("en-US".into()));
        let audio_en = YtdlEsFormat {
            cat: EsCategory::Audio,
            codec: VlcFourcc::from_bytes(*b"mp4a"),
            priority: ES_PRIORITY_SELECTABLE_MIN,
            language: Some("EN".into()),
        };
        let audio_fr = YtdlEsFormat {
            cat: EsCategory::Audio,
            codec: VlcFourcc::from_bytes(*b"mp4a"),
            priority: ES_PRIORITY_SELECTABLE_MIN,
            language: Some("fr".into()),
        };
        let video_en = YtdlEsFormat {
            cat: EsCategory::Video,
            codec: VlcFourcc::from_bytes(*b"H264"),
            priority: ES_PRIORITY_SELECTABLE_MIN,
            language: Some("en".into()),
        };

        esout.add(&audio_en);
        esout.add(&audio_fr);
        esout.add(&video_en);
        let target = esout.destroy();
        assert_eq!(target.added[0].priority, ES_PRIORITY_SELECTABLE_MIN + 1);
        assert_eq!(target.added[1].priority, ES_PRIORITY_SELECTABLE_MIN);
        assert_eq!(target.added[2].priority, ES_PRIORITY_SELECTABLE_MIN);

        let single_json = json_parse_str(
            r#"{
                "title": "Single Stream",
                "uploader": "Creator",
                "language": "ja-JP",
                "url": "https://cdn.example/stream.mp4",
                "http_headers": { "User-Agent": "YTDLP" }
            }"#,
        )
        .unwrap();
        let mut host = MockHost::new(true);
        let mut pl =
            YtdlPlaylist::open_with_json(single_json, &YtdlConfig::default(), &mut host)
                .expect("redirect mode");
        assert_eq!(pl.mode, YtdlMode::Redirect);
        assert_eq!(host.opened_urls, vec!["https://cdn.example/stream.mp4"]);
        assert_eq!(host.captured_lang.as_deref(), Some("ja-JP"));
        assert_eq!(host.captured_vars.get(VAR_YTDL), Some(&VlcValue::Bool(false)));
        assert_eq!(
            host.captured_vars.get(VAR_HTTP_USER_AGENT),
            Some(&VlcValue::String("YTDLP".into()))
        );

        assert_eq!(pl.demux(), DemuxStatus::Success);
        assert_eq!(pl.demux(), DemuxStatus::Eof);

        let mut meta = VlcMeta::new();
        pl.control(YtdlControlQuery::GetMeta(&mut meta)).unwrap();
        assert_eq!(meta.get(VLC_META_TITLE), Some("Single Stream"));
        assert_eq!(meta.get(VLC_META_ARTIST), Some("Creator"));
        assert_eq!(meta.get("nested_tag"), Some("muxed"));
    }

    #[test]
    fn open_filter_and_open_access_url_gating() {
        let mut host = MockHost::new(true);
        let disabled = YtdlConfig {
            ytdl_enabled: false,
            ..YtdlConfig::default()
        };

        assert!(YtdlPlaylist::open_filter(None, &YtdlConfig::default(), &mut host).is_err());
        assert!(
            YtdlPlaylist::open_filter(Some("ftp://example.com/a"), &YtdlConfig::default(), &mut host)
                .is_err()
        );
        assert!(
            YtdlPlaylist::open_filter(Some("https://example.com/watch"), &disabled, &mut host)
                .is_err()
        );

        assert!(YtdlPlaylist::is_supported_filter_url("HTTP://example.com"));
        assert!(YtdlPlaylist::is_supported_filter_url("https://example.com"));
        assert!(!YtdlPlaylist::is_supported_filter_url("ytdl://https://example.com"));

        assert_eq!(
            YtdlPlaylist::strip_access_scheme("YTDL://https://example.com/v"),
            "https://example.com/v"
        );
        assert_eq!(
            YtdlPlaylist::strip_access_scheme("https://example.com/v"),
            "https://example.com/v"
        );
    }
}
