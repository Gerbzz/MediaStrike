//! Pure-Rust port of `videolan/vlc` `modules/demux/json/json.h`.
//!
//! Upstream provenance:
//! - File: `modules/demux/json/json.h` (and helper semantics from `modules/demux/json/json.c`)
//! - Copyright © 2020 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Defines the JSON DOM types (`JsonType`, `JsonValue`, `JsonArray`, `JsonObject`,
//! `JsonMember`), parser I/O callback contract (`JsonInput`), string unescaping
//! (`json_unescape`), object-level parser (`json_parse`, `json_free`), and typed
//! member accessors (`json_get`, `json_get_object`, `json_get_array`,
//! `json_get_str`, `json_get_num`).

use std::fmt;

use crate::prelude::*;

/// Upstream Bison token-type macro mapping (`#define YYSTYPE JSONSTYPE`).
pub const YYSTYPE_NAME: &str = "JSONSTYPE";

/// Maximum nesting depth permitted by [`json_parse`] to guard against stack overflow.
pub const JSON_MAX_DEPTH: usize = 512;

/// JSON value discriminant (`enum json_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum JsonType {
    /// `JSON_NULL`
    #[default]
    Null = 0,
    /// `JSON_BOOLEAN`
    Boolean = 1,
    /// `JSON_NUMBER`
    Number = 2,
    /// `JSON_STRING`
    String = 3,
    /// `JSON_ARRAY`
    Array = 4,
    /// `JSON_OBJECT`
    Object = 5,
}

/// Ordered JSON array (`struct json_array`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct JsonArray {
    pub entries: Vec<JsonValue>,
}

impl JsonArray {
    /// Creates an empty JSON array.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Creates a JSON array from an existing vector of values.
    pub fn with_entries(entries: Vec<JsonValue>) -> Self {
        Self { entries }
    }

    /// Returns the number of entries (`struct json_array::size`).
    pub fn size(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the array contains no elements.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns a slice of all array entries.
    pub fn as_slice(&self) -> &[JsonValue] {
        &self.entries
    }
}

/// Key-value pair inside a JSON object (`struct json_member`).
#[derive(Debug, Clone, PartialEq)]
pub struct JsonMember {
    pub name: String,
    pub value: JsonValue,
}

impl JsonMember {
    /// Constructs a new JSON object member.
    pub fn new(name: impl Into<String>, value: JsonValue) -> Self {
        Self {
            name: name.into(),
            value,
        }
    }
}

/// Ordered JSON object (`struct json_object`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct JsonObject {
    pub members: Vec<JsonMember>,
}

impl JsonObject {
    /// Creates an empty JSON object.
    pub fn new() -> Self {
        Self {
            members: Vec::new(),
        }
    }

    /// Creates a JSON object from an existing list of members.
    pub fn with_members(members: Vec<JsonMember>) -> Self {
        Self { members }
    }

    /// Returns the number of members (`struct json_object::count`).
    pub fn count(&self) -> usize {
        self.members.len()
    }

    /// Returns `true` if the object has no members.
    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    /// Releases all members (`json_free`).
    pub fn clear(&mut self) {
        self.members.clear();
    }

    /// Looks up a member value by exact key name (`json_get`).
    pub fn get(&self, name: &str) -> Option<&JsonValue> {
        json_get(self, name)
    }

    /// Looks up a nested object member by key name (`json_get_object`).
    pub fn get_object(&self, name: &str) -> Option<&JsonObject> {
        json_get_object(self, name)
    }

    /// Looks up a nested array member by key name (`json_get_array`).
    pub fn get_array(&self, name: &str) -> Option<&JsonArray> {
        json_get_array(self, name)
    }

    /// Looks up a string member by key name (`json_get_str`).
    pub fn get_str(&self, name: &str) -> Option<&str> {
        json_get_str(self, name)
    }

    /// Looks up a numeric member by key name (`json_get_num`), returning `f64::NAN` if absent or non-numeric.
    pub fn get_num(&self, name: &str) -> f64 {
        json_get_num(self, name)
    }
}

/// Tagged JSON value (`struct json_value`).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum JsonValue {
    #[default]
    Null,
    Boolean(bool),
    Number(f64),
    String(String),
    Array(JsonArray),
    Object(JsonObject),
}

impl JsonValue {
    /// Returns the [`JsonType`] tag corresponding to this value (`struct json_value::type`).
    pub const fn json_type(&self) -> JsonType {
        match self {
            Self::Null => JsonType::Null,
            Self::Boolean(_) => JsonType::Boolean,
            Self::Number(_) => JsonType::Number,
            Self::String(_) => JsonType::String,
            Self::Array(_) => JsonType::Array,
            Self::Object(_) => JsonType::Object,
        }
    }

    /// Returns `Some(bool)` if this value is [`JsonValue::Boolean`].
    pub const fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Boolean(b) => Some(*b),
            _ => None,
        }
    }

    /// Returns `Some(f64)` if this value is [`JsonValue::Number`].
    pub const fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// Returns `Some(&str)` if this value is [`JsonValue::String`].
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Returns `Some(&JsonArray)` if this value is [`JsonValue::Array`].
    pub const fn as_array(&self) -> Option<&JsonArray> {
        match self {
            Self::Array(arr) => Some(arr),
            _ => None,
        }
    }

    /// Returns `Some(&JsonObject)` if this value is [`JsonValue::Object`].
    pub const fn as_object(&self) -> Option<&JsonObject> {
        match self {
            Self::Object(obj) => Some(obj),
            _ => None,
        }
    }
}

impl fmt::Display for JsonType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::Null => "null",
            Self::Boolean => "boolean",
            Self::Number => "number",
            Self::String => "string",
            Self::Array => "array",
            Self::Object => "object",
        };
        f.write_str(name)
    }
}

/// Callback interface replacing the C `json_read` and `json_parse_error` extern hooks.
pub trait JsonInput {
    /// Reads up to `buf.len()` bytes into `buf`, returning the byte count read (`0` on EOF).
    fn read(&mut self, buf: &mut [u8]) -> usize;

    /// Receives parser error diagnostics (`json_parse_error`).
    fn parse_error(&mut self, msg: &str);
}

/// Calls [`JsonInput::read`] on the provided input source (`json_read`).
pub fn json_read<I: JsonInput + ?Sized>(opaque: &mut I, buf: &mut [u8]) -> usize {
    opaque.read(buf)
}

/// Calls [`JsonInput::parse_error`] on the provided input source (`json_parse_error`).
pub fn json_parse_error<I: JsonInput + ?Sized>(opaque: &mut I, msg: &str) {
    opaque.parse_error(msg);
}

/// In-memory byte-slice adapter implementing [`JsonInput`].
#[derive(Debug, Clone, Default)]
pub struct SliceJsonInput<'a> {
    data: &'a [u8],
    pos: usize,
    pub errors: Vec<String>,
}

impl<'a> SliceJsonInput<'a> {
    /// Wraps a UTF-8 byte slice for [`json_parse`].
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            errors: Vec::new(),
        }
    }
}

impl JsonInput for SliceJsonInput<'_> {
    fn read(&mut self, buf: &mut [u8]) -> usize {
        let remaining = self.data.len().saturating_sub(self.pos);
        let n = remaining.min(buf.len());
        if n > 0 {
            buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
        }
        n
    }

    fn parse_error(&mut self, msg: &str) {
        self.errors.push(msg.to_owned());
    }
}

fn hex_nibble(unit: u16) -> Option<u16> {
    match unit {
        0x30..=0x39 => Some(unit - 0x30),
        0x41..=0x46 => Some(unit - 0x41 + 10),
        0x61..=0x66 => Some(unit - 0x61 + 10),
        _ => None,
    }
}

/// Unescapes the raw contents of a JSON string token (`json_unescape`).
///
/// Mirrors the upstream `json.c` three-step validation:
/// 1. Validates UTF-8 input and transcodes to UTF-16 code units.
/// 2. Decodes standard JSON backslash escapes (`\"`, `\\`, `\/`, `\b`, `\f`,
///    `\n`, `\r`, `\t`, and `\uXXXX`).
/// 3. Transcodes UTF-16 back to UTF-8, rejecting unpaired UTF-16 surrogates.
pub fn json_unescape(input: &[u8]) -> VlcResult<String> {
    let text = std::str::from_utf8(input)
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in JSON string: {e}")))?;

    let utf16_in: Vec<u16> = text.encode_utf16().collect();
    let mut utf16_out: Vec<u16> = Vec::with_capacity(utf16_in.len());
    let mut idx = 0;

    while idx < utf16_in.len() {
        let ch = utf16_in[idx];
        idx += 1;

        if ch != b'\\' as u16 {
            utf16_out.push(ch);
            continue;
        }

        if idx >= utf16_in.len() {
            return Err(VlcError::InvalidArg(
                "unterminated escape sequence in JSON string".into(),
            ));
        }

        let esc = utf16_in[idx];
        idx += 1;

        let decoded = match esc {
            0x0022 | 0x005C | 0x002F => esc, // '"', '\\', '/'
            0x0062 => 0x0008,                // 'b' -> '\b'
            0x0066 => 0x000C,                // 'f' -> '\f'
            0x006E => 0x000A,                // 'n' -> '\n'
            0x0072 => 0x000D,                // 'r' -> '\r'
            0x0074 => 0x0009,                // 't' -> '\t'
            0x0075 => {
                // 'u' -> 4 hex digits
                if idx + 4 > utf16_in.len() {
                    return Err(VlcError::InvalidArg(
                        "truncated \\uXXXX escape in JSON string".into(),
                    ));
                }
                let mut val: u16 = 0;
                for &digit in &utf16_in[idx..idx + 4] {
                    let nibble = hex_nibble(digit).ok_or_else(|| {
                        VlcError::InvalidArg("invalid hex digit in \\uXXXX escape".into())
                    })?;
                    val = (val << 4) | nibble;
                }
                idx += 4;
                val
            }
            _ => {
                return Err(VlcError::InvalidArg(format!(
                    "invalid escape sequence '\\u{esc:04x}' in JSON string"
                )));
            }
        };

        utf16_out.push(decoded);
    }

    String::from_utf16(&utf16_out).map_err(|e| {
        VlcError::InvalidArg(format!("invalid UTF-16 surrogate pair in JSON string: {e}"))
    })
}

/// Parses a top-level JSON object from an input stream (`json_parse`).
///
/// Reads all bytes via `json_read`, parses an RFC 8259 JSON object, and reports
/// any syntax or UTF-8 failure through `json_parse_error`.
pub fn json_parse<I: JsonInput + ?Sized>(opaque: &mut I) -> VlcResult<JsonObject> {
    let mut raw = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let n = json_read(opaque, &mut chunk);
        if n == 0 {
            break;
        }
        raw.extend_from_slice(&chunk[..n]);
    }

    let mut parser = JsonParser::new(&raw);
    match parser.parse_root_object() {
        Ok(obj) => Ok(obj),
        Err(err) => {
            json_parse_error(opaque, &err.to_string());
            Err(err)
        }
    }
}

/// Convenience helper that parses a top-level JSON object directly from UTF-8 bytes.
pub fn json_parse_bytes(bytes: &[u8]) -> VlcResult<JsonObject> {
    let mut input = SliceJsonInput::new(bytes);
    json_parse(&mut input)
}

/// Frees / clears the contents of a [`JsonObject`] (`json_free`).
pub fn json_free(obj: &mut JsonObject) {
    obj.clear();
}

/// Looks up a member by exact key name in `obj` (`json_get`).
pub fn json_get<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a JsonValue> {
    obj.members
        .iter()
        .find(|m| m.name == name)
        .map(|m| &m.value)
}

/// Looks up an object member by key name in `obj` (`json_get_object`).
pub fn json_get_object<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a JsonObject> {
    match json_get(obj, name) {
        Some(JsonValue::Object(nested)) => Some(nested),
        _ => None,
    }
}

/// Looks up an array member by key name in `obj` (`json_get_array`).
pub fn json_get_array<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a JsonArray> {
    match json_get(obj, name) {
        Some(JsonValue::Array(arr)) => Some(arr),
        _ => None,
    }
}

/// Looks up a string member by key name in `obj` (`json_get_str`).
pub fn json_get_str<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a str> {
    match json_get(obj, name) {
        Some(JsonValue::String(s)) => Some(s.as_str()),
        _ => None,
    }
}

/// Looks up a numeric member by key name in `obj` (`json_get_num`).
///
/// Returns `f64::NAN` if the member is missing or is not a `JsonValue::Number`.
pub fn json_get_num(obj: &JsonObject, name: &str) -> f64 {
    match json_get(obj, name) {
        Some(JsonValue::Number(n)) => *n,
        _ => f64::NAN,
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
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
        match self.peek() {
            Some(b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            Some(b) => Err(VlcError::InvalidArg(format!(
                "expected '{}' at byte {}, found '{}'",
                expected as char, self.pos, b as char
            ))),
            None => Err(VlcError::InvalidArg(format!(
                "unexpected EOF: expected '{}' at byte {}",
                expected as char, self.pos
            ))),
        }
    }

    fn parse_root_object(&mut self) -> VlcResult<JsonObject> {
        self.skip_ws();
        let obj = self.parse_object(0)?;
        self.skip_ws();
        if self.pos != self.bytes.len() {
            return Err(VlcError::InvalidArg(format!(
                "unexpected trailing data at byte {}",
                self.pos
            )));
        }
        Ok(obj)
    }

    fn parse_value(&mut self, depth: usize) -> VlcResult<JsonValue> {
        if depth > JSON_MAX_DEPTH {
            return Err(VlcError::InvalidArg(
                "maximum JSON nesting depth exceeded".into(),
            ));
        }
        self.skip_ws();
        match self.peek() {
            Some(b'n') => self.parse_literal(b"null", JsonValue::Null),
            Some(b't') => self.parse_literal(b"true", JsonValue::Boolean(true)),
            Some(b'f') => self.parse_literal(b"false", JsonValue::Boolean(false)),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b'[') => self.parse_array(depth + 1).map(JsonValue::Array),
            Some(b'{') => self.parse_object(depth + 1).map(JsonValue::Object),
            Some(b'-' | b'0'..=b'9') => self.parse_number().map(JsonValue::Number),
            Some(b) => Err(VlcError::InvalidArg(format!(
                "unexpected byte 0x{b:02x} at byte {}",
                self.pos
            ))),
            None => Err(VlcError::InvalidArg("unexpected EOF in JSON value".into())),
        }
    }

    fn parse_literal(&mut self, lit: &[u8], value: JsonValue) -> VlcResult<JsonValue> {
        let end = self.pos + lit.len();
        if end <= self.bytes.len() && &self.bytes[self.pos..end] == lit {
            self.pos = end;
            Ok(value)
        } else {
            Err(VlcError::InvalidArg(format!(
                "invalid literal at byte {}",
                self.pos
            )))
        }
    }

    fn parse_string(&mut self) -> VlcResult<String> {
        self.expect_byte(b'"')?;
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b == b'"' {
                let slice = &self.bytes[start..self.pos];
                self.pos += 1;
                return json_unescape(slice);
            }
            if b < 0x20 {
                return Err(VlcError::InvalidArg(format!(
                    "unescaped control character 0x{b:02x} at byte {}",
                    self.pos
                )));
            }
            if b == b'\\' {
                self.pos += 1;
                if self.peek().is_none() {
                    return Err(VlcError::InvalidArg(
                        "unterminated escape in JSON string".into(),
                    ));
                }
            }
            self.pos += 1;
        }
        Err(VlcError::InvalidArg("unterminated JSON string".into()))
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
                    return Err(VlcError::InvalidArg(format!(
                        "leading zero in JSON number at byte {start}"
                    )));
                }
            }
            Some(b'1'..=b'9') => {
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            _ => {
                return Err(VlcError::InvalidArg(format!(
                    "invalid JSON number at byte {start}"
                )));
            }
        }

        if self.peek() == Some(b'.') {
            self.pos += 1;
            if !matches!(self.peek(), Some(b'0'..=b'9')) {
                return Err(VlcError::InvalidArg(format!(
                    "missing fractional digits in JSON number at byte {start}"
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
                return Err(VlcError::InvalidArg(format!(
                    "missing exponent digits in JSON number at byte {start}"
                )));
            }
            while matches!(self.peek(), Some(b'0'..=b'9')) {
                self.pos += 1;
            }
        }

        let num_str = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in JSON number: {e}")))?;
        num_str
            .parse::<f64>()
            .map_err(|e| VlcError::InvalidArg(format!("failed to parse JSON number '{num_str}': {e}")))
    }

    fn parse_array(&mut self, depth: usize) -> VlcResult<JsonArray> {
        self.expect_byte(b'[')?;
        self.skip_ws();

        let mut entries = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonArray::with_entries(entries));
        }

        loop {
            entries.push(self.parse_value(depth)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonArray::with_entries(entries));
                }
                Some(b) => {
                    return Err(VlcError::InvalidArg(format!(
                        "expected ',' or ']' in array at byte {}, found '{}'",
                        self.pos, b as char
                    )));
                }
                None => {
                    return Err(VlcError::InvalidArg("unterminated JSON array".into()));
                }
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> VlcResult<JsonObject> {
        if depth > JSON_MAX_DEPTH {
            return Err(VlcError::InvalidArg(
                "maximum JSON nesting depth exceeded".into(),
            ));
        }
        self.expect_byte(b'{')?;
        self.skip_ws();

        let mut members = Vec::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonObject::with_members(members));
        }

        loop {
            self.skip_ws();
            let name = self.parse_string()?;
            self.skip_ws();
            self.expect_byte(b':')?;
            let value = self.parse_value(depth)?;
            members.push(JsonMember::new(name, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => {
                    self.pos += 1;
                }
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonObject::with_members(members));
                }
                Some(b) => {
                    return Err(VlcError::InvalidArg(format!(
                        "expected ',' or '}}' in object at byte {}, found '{}'",
                        self.pos, b as char
                    )));
                }
                None => {
                    return Err(VlcError::InvalidArg("unterminated JSON object".into()));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_json_unescape_basic_and_surrogate_pairs() {
        let raw = br#"hello\n\t\"\\\/\b\f\r \u0041 \uD83D\uDE00"#;
        let out = json_unescape(raw).expect("valid escapes");
        assert_eq!(out, "hello\n\t\"\\/\x08\x0c\r A \u{1F600}");

        // Lone high surrogate must be rejected just like json.c's UTF-16 -> UTF-8 step.
        assert!(json_unescape(br"\uD83D").is_err());
        // Invalid UTF-8 must be rejected.
        assert!(json_unescape(&[0xff, 0xfe]).is_err());
        // Invalid escape must be rejected.
        assert!(json_unescape(br"\q").is_err());
    }

    #[test]
    fn test_json_parse_and_getters() {
        let src = br#"{
            "title": "Media\u0020Strike",
            "duration": 12.5,
            "enabled": true,
            "empty": null,
            "tags": ["vlc", 42],
            "meta": { "codec": "h264" }
        }"#;

        let mut input = SliceJsonInput::new(src);
        let mut obj = json_parse(&mut input).expect("parse ok");
        assert!(input.errors.is_empty());
        assert_eq!(obj.count(), 6);

        assert_eq!(json_get_str(&obj, "title"), Some("Media Strike"));
        assert_eq!(json_get_num(&obj, "duration"), 12.5);
        assert!(json_get_num(&obj, "title").is_nan());
        assert!(json_get_num(&obj, "missing").is_nan());

        assert_eq!(
            json_get(&obj, "enabled").and_then(JsonValue::as_bool),
            Some(true)
        );
        assert_eq!(
            json_get(&obj, "empty").map(JsonValue::json_type),
            Some(JsonType::Null)
        );

        let tags = json_get_array(&obj, "tags").expect("tags array");
        assert_eq!(tags.size(), 2);
        assert_eq!(tags.entries[0].as_str(), Some("vlc"));
        assert_eq!(tags.entries[1].as_f64(), Some(42.0));

        let meta = json_get_object(&obj, "meta").expect("meta object");
        assert_eq!(json_get_str(meta, "codec"), Some("h264"));

        json_free(&mut obj);
        assert!(obj.is_empty());
    }

    #[test]
    fn test_json_parse_rejects_invalid_inputs_and_records_error() {
        let mut bad_root = SliceJsonInput::new(b"[1, 2, 3]");
        assert!(json_parse(&mut bad_root).is_err());
        assert_eq!(bad_root.errors.len(), 1);

        let mut bad_num = SliceJsonInput::new(b"{\"n\": 01}");
        assert!(json_parse(&mut bad_num).is_err());
        assert_eq!(bad_num.errors.len(), 1);

        let mut trailing = SliceJsonInput::new(b"{} trailing");
        assert!(json_parse(&mut trailing).is_err());
        assert_eq!(trailing.errors.len(), 1);
    }

    #[test]
    fn test_json_type_display_and_value_discriminants() {
        assert_eq!(JsonType::Null.to_string(), "null");
        assert_eq!(JsonType::Boolean.to_string(), "boolean");
        assert_eq!(JsonType::Number.to_string(), "number");
        assert_eq!(JsonType::String.to_string(), "string");
        assert_eq!(JsonType::Array.to_string(), "array");
        assert_eq!(JsonType::Object.to_string(), "object");

        assert_eq!(JsonValue::default().json_type(), JsonType::Null);
        assert_eq!(JsonValue::Number(1.0).json_type(), JsonType::Number);
    }
}
