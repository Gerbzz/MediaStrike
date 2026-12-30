//! Pure-Rust port of `videolan/vlc` `modules/demux/json/json.c` (and data types from `json.h`).
//!
//! Original C source: `modules/demux/json/json.c`
//! Copyright © 2020 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later).

use crate::prelude::*;

/// JSON value discriminant (`enum json_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum JsonType {
    Null,
    Boolean,
    Number,
    String,
    Array,
    Object,
}

/// JSON array value (`struct json_array`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct JsonArray {
    pub entries: Vec<JsonValue>,
}

impl JsonArray {
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// JSON object member (`struct json_member`).
#[derive(Debug, Clone, PartialEq)]
pub struct JsonMember {
    pub name: String,
    pub value: JsonValue,
}

/// JSON object value (`struct json_object`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct JsonObject {
    pub members: Vec<JsonMember>,
}

impl JsonObject {
    pub fn len(&self) -> usize {
        self.members.len()
    }

    pub fn is_empty(&self) -> bool {
        self.members.is_empty()
    }

    pub fn get(&self, name: &str) -> Option<&JsonValue> {
        json_get(self, name)
    }

    pub fn get_object(&self, name: &str) -> Option<&JsonObject> {
        json_get_object(self, name)
    }

    pub fn get_array(&self, name: &str) -> Option<&JsonArray> {
        json_get_array(self, name)
    }

    pub fn get_str(&self, name: &str) -> Option<&str> {
        json_get_str(self, name)
    }

    pub fn get_num(&self, name: &str) -> f64 {
        json_get_num(self, name)
    }
}

/// JSON value (`struct json_value`).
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
    /// Returns the `JsonType` discriminant for this value.
    pub fn value_type(&self) -> JsonType {
        match self {
            Self::Null => JsonType::Null,
            Self::Boolean(_) => JsonType::Boolean,
            Self::Number(_) => JsonType::Number,
            Self::String(_) => JsonType::String,
            Self::Array(_) => JsonType::Array,
            Self::Object(_) => JsonType::Object,
        }
    }
}

#[inline]
fn parse_hex_u16(unit: u16) -> VlcResult<u16> {
    match unit {
        0x0030..=0x0039 => Ok(unit - 0x0030),
        0x0041..=0x0046 => Ok(unit - 0x0041 + 10),
        0x0061..=0x0066 => Ok(unit - 0x0061 + 10),
        _ => Err(VlcError::InvalidArg(
            "invalid hexadecimal digit in \\uXXXX escape".into(),
        )),
    }
}

/// Unescapes a JSON string payload (without surrounding quotes).
///
/// Mirrors `json_unescape(const char *in, size_t inlen)` in `modules/demux/json/json.c`:
/// 1. Validates UTF-8 input and converts it to UTF-16 code units.
/// 2. Unescapes JSON escape sequences (`\"`, `\\`, `\/`, `\b`, `\f`, `\n`, `\r`, `\t`, `\uXXXX`)
///    in UTF-16 space.
/// 3. Converts UTF-16 back to UTF-8, catching any unpaired/invalid UTF-16 surrogates.
pub fn json_unescape(input: &[u8]) -> VlcResult<String> {
    // 1) Convert UTF-8 to UTF-16 (catches any invalid UTF-8 byte sequence).
    let text = std::str::from_utf8(input)
        .map_err(|_| VlcError::InvalidArg("invalid UTF-8 byte sequence in JSON string".into()))?;
    let utf16: Vec<u16> = text.encode_utf16().collect();

    // 2) Unescape in UTF-16.
    let mut out: Vec<u16> = Vec::with_capacity(utf16.len());
    let mut idx = 0;

    while idx < utf16.len() {
        let mut c = utf16[idx];
        idx += 1;

        if c == u16::from(b'\\') {
            if idx >= utf16.len() {
                return Err(VlcError::InvalidArg(
                    "unterminated escape sequence in JSON string".into(),
                ));
            }
            let esc = utf16[idx];
            idx += 1;

            match esc {
                // '"', '\\', '/'
                0x0022 | 0x005C | 0x002F => c = esc,
                // 'b' -> '\b' (0x08)
                0x0062 => c = 0x0008,
                // 'f' -> '\f' (0x0C)
                0x0066 => c = 0x000C,
                // 'n' -> '\n' (0x0A)
                0x006E => c = 0x000A,
                // 'r' -> '\r' (0x0D)
                0x0072 => c = 0x000D,
                // 't' -> '\t' (0x09)
                0x0074 => c = 0x0009,
                // 'u' -> 4 hex digits
                0x0075 => {
                    if idx + 4 > utf16.len() {
                        return Err(VlcError::InvalidArg(
                            "truncated \\uXXXX escape sequence in JSON string".into(),
                        ));
                    }
                    let mut code: u16 = 0;
                    for &unit in &utf16[idx..idx + 4] {
                        let digit = parse_hex_u16(unit)?;
                        code = (code << 4) | digit;
                    }
                    idx += 4;
                    c = code;
                }
                _ => {
                    return Err(VlcError::InvalidArg(
                        "invalid escape sequence in JSON string".into(),
                    ));
                }
            }
        }

        out.push(c);
    }

    // 3) Convert back to UTF-8 (catches invalid sequences of escaped UTF-16 surrogates).
    String::from_utf16(&out).map_err(|_| {
        VlcError::InvalidArg("invalid UTF-16 surrogate sequence in JSON string".into())
    })
}

/// Looks up a member by exact `name` in `obj` (`json_get`).
pub fn json_get<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a JsonValue> {
    obj.members
        .iter()
        .find(|m| m.name == name)
        .map(|m| &m.value)
}

/// Looks up an object member by `name` (`json_get_object`).
pub fn json_get_object<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a JsonObject> {
    match json_get(obj, name) {
        Some(JsonValue::Object(inner)) => Some(inner),
        _ => None,
    }
}

/// Looks up an array member by `name` (`json_get_array`).
pub fn json_get_array<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a JsonArray> {
    match json_get(obj, name) {
        Some(JsonValue::Array(arr)) => Some(arr),
        _ => None,
    }
}

/// Looks up a string member by `name` (`json_get_str`).
pub fn json_get_str<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a str> {
    match json_get(obj, name) {
        Some(JsonValue::String(s)) => Some(s.as_str()),
        _ => None,
    }
}

/// Looks up a numeric member by `name`, returning `f64::NAN` if absent or non-numeric (`json_get_num`).
pub fn json_get_num(obj: &JsonObject, name: &str) -> f64 {
    match json_get(obj, name) {
        Some(JsonValue::Number(n)) => *n,
        _ => f64::NAN,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unescape_basic_and_control_escapes() {
        let raw = br#"hello \"world\" \\ \/ \b\f\n\r\t end"#;
        let out = json_unescape(raw).expect("valid escapes should succeed");
        assert_eq!(out, "hello \"world\" \\ / \x08\x0c\n\r\t end");
        assert_eq!(json_unescape(b"").unwrap(), "");
    }

    #[test]
    fn unescape_unicode_bmp_and_surrogate_pairs() {
        // BMP character ('é' = U+00E9) + UTF-16 surrogate pair ('😀' = U+1F600 = \uD83D\uDE00)
        // alongside direct UTF-8 multibyte text.
        let raw = "caf\\u00e9 \\uD83D\\uDE00 🎵".as_bytes();
        let out = json_unescape(raw).expect("valid unicode escapes should succeed");
        assert_eq!(out, "café 😀 🎵");
    }

    #[test]
    fn unescape_rejects_invalid_utf8_escapes_and_lone_surrogates() {
        // Invalid UTF-8
        assert!(json_unescape(&[0xFF, 0xFE]).is_err());
        // Invalid escape letter
        assert!(json_unescape(br"\x41").is_err());
        // Truncated \uXXXX
        assert!(json_unescape(br"\u123").is_err());
        // Non-hex in \uXXXX
        assert!(json_unescape(br"\u12ZG").is_err());
        // Trailing backslash
        assert!(json_unescape(br"abc\").is_err());
        // Unpaired high/low UTF-16 surrogates
        assert!(json_unescape(br"\uD800").is_err());
        assert!(json_unescape(br"\uDC00").is_err());
        assert!(json_unescape(br"\uD800abc").is_err());
    }

    #[test]
    fn object_lookup_helpers_match_vlc_semantics() {
        let child = JsonObject {
            members: vec![JsonMember {
                name: "nested".into(),
                value: JsonValue::Boolean(true),
            }],
        };
        let obj = JsonObject {
            members: vec![
                JsonMember {
                    name: "title".into(),
                    value: JsonValue::String("VLC".into()),
                },
                JsonMember {
                    name: "count".into(),
                    value: JsonValue::Number(42.5),
                },
                JsonMember {
                    name: "items".into(),
                    value: JsonValue::Array(JsonArray {
                        entries: vec![JsonValue::Null, JsonValue::Number(1.0)],
                    }),
                },
                JsonMember {
                    name: "meta".into(),
                    value: JsonValue::Object(child),
                },
                // Duplicate key: json_get returns first matching entry
                JsonMember {
                    name: "title".into(),
                    value: JsonValue::String("Shadowed".into()),
                },
            ],
        };

        assert_eq!(json_get_str(&obj, "title"), Some("VLC"));
        assert_eq!(json_get_str(&obj, "count"), None);
        assert_eq!(json_get_str(&obj, "missing"), None);

        assert_eq!(json_get_num(&obj, "count"), 42.5);
        assert!(json_get_num(&obj, "title").is_nan());
        assert!(json_get_num(&obj, "missing").is_nan());

        let arr = json_get_array(&obj, "items").expect("items array");
        assert_eq!(arr.len(), 2);
        assert_eq!(arr.entries[0].value_type(), JsonType::Null);

        let nested = json_get_object(&obj, "meta").expect("meta object");
        assert_eq!(json_get(nested, "nested"), Some(&JsonValue::Boolean(true)));
        assert_eq!(json_get_object(&obj, "items"), None);
    }
}
