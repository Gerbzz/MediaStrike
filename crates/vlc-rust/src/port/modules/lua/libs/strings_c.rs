//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/strings.c` (`vlc.strings` Lua module).
//!
//! Upstream provenance:
//! - Source file: `modules/lua/libs/strings.c`
//! - Copyright (C) 2007-2008 the VideoLAN team
//! - Authors: Antoine Cellerier, Pierre d'Herbemont
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream VLC `modules/lua/libs/strings.c`
//!   and underlying `src/text/url.c`, `src/text/strings.c` helpers).
//!
//! Provides string, URI, URL, XML entity, and character-set conversion helpers exposed under the
//! `vlc.strings` namespace, along with a safe-Rust Lua-compatible stack/table interface (`LuaState`,
//! `LuaValue`, `VLCLUA_STRINGS_REG`, `luaopen_strings`).

use std::collections::BTreeMap;

use crate::prelude::*;

const URI_HEX: &[u8; 16] = b"0123456789ABCDEF";

/// Well-known HTML/XML character entities sorted lexicographically by entity name (with trailing
/// `;`) to match upstream `src/text/strings.c` `xml_entities[]` binary search behavior.
const XML_ENTITIES: &[(&str, &str)] = &[
    ("AElig;", "Æ"),
    ("Aacute;", "Á"),
    ("Acirc;", "Â"),
    ("Agrave;", "À"),
    ("Aring;", "Å"),
    ("Atilde;", "Ã"),
    ("Auml;", "Ä"),
    ("Ccedil;", "Ç"),
    ("Dagger;", "‡"),
    ("ETH;", "Ð"),
    ("Eacute;", "É"),
    ("Ecirc;", "Ê"),
    ("Egrave;", "È"),
    ("Euml;", "Ë"),
    ("Iacute;", "Í"),
    ("Icirc;", "Î"),
    ("Igrave;", "Ì"),
    ("Iuml;", "Ï"),
    ("Ntilde;", "Ñ"),
    ("OElig;", "Œ"),
    ("Oacute;", "Ó"),
    ("Ocirc;", "Ô"),
    ("Ograve;", "Ò"),
    ("Oslash;", "Ø"),
    ("Otilde;", "Õ"),
    ("Ouml;", "Ö"),
    ("Scaron;", "Š"),
    ("THORN;", "Þ"),
    ("Uacute;", "Ú"),
    ("Ucirc;", "Û"),
    ("Ugrave;", "Ù"),
    ("Uuml;", "Ü"),
    ("Yacute;", "Ý"),
    ("Yuml;", "Ÿ"),
    ("aacute;", "á"),
    ("acirc;", "â"),
    ("acute;", "´"),
    ("aelig;", "æ"),
    ("agrave;", "à"),
    ("amp;", "&"),
    ("apos;", "'"),
    ("aring;", "å"),
    ("atilde;", "ã"),
    ("auml;", "ä"),
    ("bdquo;", "„"),
    ("brvbar;", "¦"),
    ("ccedil;", "ç"),
    ("cedil;", "¸"),
    ("cent;", "¢"),
    ("circ;", "ˆ"),
    ("copy;", "©"),
    ("curren;", "¤"),
    ("dagger;", "†"),
    ("deg;", "°"),
    ("divide;", "÷"),
    ("eacute;", "é"),
    ("ecirc;", "ê"),
    ("egrave;", "è"),
    ("eth;", "ð"),
    ("euml;", "ë"),
    ("euro;", "€"),
    ("frac12;", "½"),
    ("frac14;", "¼"),
    ("frac34;", "¾"),
    ("gt;", ">"),
    ("hellip;", "…"),
    ("iacute;", "í"),
    ("icirc;", "î"),
    ("iexcl;", "¡"),
    ("igrave;", "ì"),
    ("iquest;", "¿"),
    ("iuml;", "ï"),
    ("laquo;", "«"),
    ("ldquo;", "“"),
    ("lsaquo;", "‹"),
    ("lsquo;", "‘"),
    ("lt;", "<"),
    ("macr;", "¯"),
    ("mdash;", "—"),
    ("micro;", "µ"),
    ("middot;", "·"),
    ("nbsp;", "\u{00A0}"),
    ("ndash;", "–"),
    ("not;", "¬"),
    ("ntilde;", "ñ"),
    ("oacute;", "ó"),
    ("ocirc;", "ô"),
    ("oelig;", "œ"),
    ("ograve;", "ò"),
    ("ordf;", "ª"),
    ("ordm;", "º"),
    ("oslash;", "ø"),
    ("otilde;", "õ"),
    ("ouml;", "ö"),
    ("para;", "¶"),
    ("permil;", "‰"),
    ("plusmn;", "±"),
    ("pound;", "£"),
    ("quot;", "\""),
    ("raquo;", "»"),
    ("rdquo;", "”"),
    ("reg;", "®"),
    ("rsaquo;", "›"),
    ("rsquo;", "’"),
    ("sbquo;", "‚"),
    ("scaron;", "š"),
    ("sect;", "§"),
    ("shy;", "\u{00AD}"),
    ("sup1;", "¹"),
    ("sup2;", "²"),
    ("sup3;", "³"),
    ("szlig;", "ß"),
    ("thorn;", "þ"),
    ("tilde;", "˜"),
    ("times;", "×"),
    ("trade;", "™"),
    ("uacute;", "ú"),
    ("ucirc;", "û"),
    ("ugrave;", "ù"),
    ("uml;", "¨"),
    ("uuml;", "ü"),
    ("yacute;", "ý"),
    ("yen;", "¥"),
    ("yuml;", "ÿ"),
];

/// Windows-1252 mapping for bytes `0x80..=0x9F` (`U+FFFD` indicates undefined slots).
const CP1252_80_9F: [char; 32] = [
    '€', '\u{0081}', '‚', 'ƒ', '„', '…', '†', '‡',
    'ˆ', '‰', 'Š', '‹', 'Œ', '\u{008D}', 'Ž', '\u{008F}',
    '\u{0090}', '‘', '’', '“', '”', '•', '–', '—',
    '˜', '™', 'š', '›', 'œ', '\u{009D}', 'ž', 'Ÿ',
];

/// Windows-1251 mapping for bytes `0x80..=0xFF`.
const CP1251_80_FF: [char; 128] = [
    'Ђ', 'Ѓ', '‚', 'ѓ', '„', '…', '†', '‡', '€', '‰', 'Љ', '‹', 'Њ', 'Ќ', 'Ћ', 'Џ',
    'ђ', '‘', '’', '“', '”', '•', '–', '—', '\u{FFFD}', '™', 'љ', '›', 'њ', 'ќ', 'ћ', 'џ',
    '\u{00A0}', 'Ў', 'ў', 'Ј', '¤', 'Ґ', '¦', '§', 'Ё', '©', 'Є', '«', '¬', '\u{00AD}', '®', 'Ї',
    '°', '±', 'І', 'і', 'ґ', 'µ', '¶', '·', 'ё', '№', 'є', '»', 'ј', 'Ѕ', 'ѕ', 'ї',
    'А', 'Б', 'В', 'Г', 'Д', 'Е', 'Ж', 'З', 'И', 'Й', 'К', 'Л', 'М', 'Н', 'О', 'П',
    'Р', 'С', 'Т', 'У', 'Ф', 'Х', 'Ц', 'Ч', 'Ш', 'Щ', 'Ъ', 'Ы', 'Ь', 'Э', 'Ю', 'Я',
    'а', 'б', 'в', 'г', 'д', 'е', 'ж', 'з', 'и', 'й', 'к', 'л', 'м', 'н', 'о', 'п',
    'р', 'с', 'т', 'у', 'ф', 'х', 'ц', 'ч', 'ш', 'щ', 'ъ', 'ы', 'ь', 'э', 'ю', 'я',
];

/// Parsed URL components matching the `url_components` table returned by `vlc.strings.url_parse`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct UrlComponents {
    pub protocol: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: u32,
    pub path: Option<String>,
    pub option: Option<String>,
}

/// Lightweight safe-Rust representation of a Lua stack value for `vlc.strings`.
#[derive(Debug, Clone)]
pub enum LuaValue {
    Nil,
    Integer(i64),
    String(String),
    Bytes(Vec<u8>),
    Table(BTreeMap<String, LuaValue>),
    Function(&'static str, LuaStringFn),
}

impl PartialEq for LuaValue {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Nil, Self::Nil) => true,
            (Self::Integer(a), Self::Integer(b)) => a == b,
            (Self::String(a), Self::String(b)) => a == b,
            (Self::Bytes(a), Self::Bytes(b)) => a == b,
            (Self::Table(a), Self::Table(b)) => a == b,
            (Self::Function(na, _), Self::Function(nb, _)) => na == nb,
            _ => false,
        }
    }
}

/// Signature of a registered `vlc.strings` Lua module function.
pub type LuaStringFn = fn(&mut LuaState) -> VlcResult<usize>;

/// Entry in `VLCLUA_STRINGS_REG` mirroring `luaL_Reg vlclua_strings_reg[]`.
#[derive(Debug, Copy, Clone)]
pub struct LuaRegEntry {
    pub name: &'static str,
    pub func: LuaStringFn,
}

/// Minimal safe-Rust Lua execution state carrying call arguments/results and module globals.
#[derive(Debug, Default)]
pub struct LuaState {
    stack: Vec<LuaValue>,
    globals: BTreeMap<String, LuaValue>,
}

impl LuaState {
    /// Creates an empty `LuaState`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of elements currently on the stack (`lua_gettop`).
    pub fn get_top(&self) -> usize {
        self.stack.len()
    }

    /// Pushes a value onto the top of the stack.
    pub fn push(&mut self, value: LuaValue) {
        self.stack.push(value);
    }

    /// Pushes an optional string (`lua_pushstring`), pushing `LuaValue::Nil` when `None`.
    pub fn push_opt_string(&mut self, value: Option<String>) {
        match value {
            Some(s) => self.stack.push(LuaValue::String(s)),
            None => self.stack.push(LuaValue::Nil),
        }
    }

    /// Pops and returns the top stack value.
    pub fn pop(&mut self) -> Option<LuaValue> {
        self.stack.pop()
    }

    /// Returns a slice of the current stack contents from bottom (index 0) to top.
    pub fn stack(&self) -> &[LuaValue] {
        &self.stack
    }

    /// Reads the 1-based stack slot as a UTF-8 string (`luaL_checkstring`).
    pub fn check_string(&self, index: usize) -> VlcResult<&str> {
        let idx = index
            .checked_sub(1)
            .ok_or_else(|| VlcError::InvalidArg("Lua stack index is 1-based".into()))?;
        match self.stack.get(idx) {
            Some(LuaValue::String(s)) => Ok(s.as_str()),
            Some(LuaValue::Bytes(b)) => std::str::from_utf8(b)
                .map_err(|_| VlcError::InvalidArg(format!("argument #{index} is not valid UTF-8"))),
            Some(LuaValue::Integer(n)) => {
                let _ = n;
                Err(VlcError::InvalidArg(format!("argument #{index}: expected string, got integer")))
            }
            _ => Err(VlcError::InvalidArg(format!("argument #{index}: string expected"))),
        }
    }

    /// Reads the 1-based stack slot as raw bytes (`luaL_checklstring`).
    pub fn check_lstring(&self, index: usize) -> VlcResult<&[u8]> {
        let idx = index
            .checked_sub(1)
            .ok_or_else(|| VlcError::InvalidArg("Lua stack index is 1-based".into()))?;
        match self.stack.get(idx) {
            Some(LuaValue::String(s)) => Ok(s.as_bytes()),
            Some(LuaValue::Bytes(b)) => Ok(b.as_slice()),
            _ => Err(VlcError::InvalidArg(format!("argument #{index}: string/bytes expected"))),
        }
    }

    /// Reads an optional string at the 1-based stack slot (`luaL_optstring`).
    pub fn opt_string(&self, index: usize) -> VlcResult<Option<&str>> {
        let idx = index
            .checked_sub(1)
            .ok_or_else(|| VlcError::InvalidArg("Lua stack index is 1-based".into()))?;
        match self.stack.get(idx) {
            None | Some(LuaValue::Nil) => Ok(None),
            Some(LuaValue::String(s)) => Ok(Some(s.as_str())),
            _ => Err(VlcError::InvalidArg(format!("argument #{index}: optional string expected"))),
        }
    }

    /// Removes the element at the 1-based stack slot (`lua_remove`).
    pub fn remove(&mut self, index: usize) -> VlcResult<LuaValue> {
        let idx = index
            .checked_sub(1)
            .ok_or_else(|| VlcError::InvalidArg("Lua stack index is 1-based".into()))?;
        if idx >= self.stack.len() {
            return Err(VlcError::InvalidArg(format!("stack index {index} out of bounds")));
        }
        Ok(self.stack.remove(idx))
    }

    /// Registers or overwrites a top-level table entry (used by `luaopen_strings` for `vlc.strings`).
    pub fn set_global(&mut self, name: impl Into<String>, value: LuaValue) {
        self.globals.insert(name.into(), value);
    }

    /// Looks up a registered table or value by name.
    pub fn global(&self, name: &str) -> Option<&LuaValue> {
        self.globals.get(name)
    }
}

#[inline]
fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[inline]
fn is_uri_alnum(b: u8) -> bool {
    b.is_ascii_alphanumeric()
}

#[inline]
fn is_uri_safe(b: u8) -> bool {
    is_uri_alnum(b) || matches!(b, b'-' | b'.' | b'_' | b'~')
}

#[inline]
fn is_uri_subdelim(b: u8) -> bool {
    matches!(
        b,
        b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'='
    )
}

#[inline]
fn is_uri_hex(b: u8) -> bool {
    b.is_ascii_hexdigit()
}

fn encode_uri_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 3);
    for &c in bytes {
        if is_uri_safe(c) {
            out.push(c as char);
        } else {
            out.push('%');
            out.push(URI_HEX[(c >> 4) as usize] as char);
            out.push(URI_HEX[(c & 0x0F) as usize] as char);
        }
    }
    out
}

/// Decodes a single percent-encoded URI component into raw bytes (mirrors `vlc_uri_decode`).
pub fn decode_uri_bytes(input: &str) -> VlcResult<Vec<u8>> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(VlcError::InvalidArg("incomplete percent-encoding in URI".into()));
            }
            let hi = hex_nibble(bytes[i + 1]).ok_or_else(|| {
                VlcError::InvalidArg("invalid hex digit in URI percent-encoding".into())
            })?;
            let lo = hex_nibble(bytes[i + 2]).ok_or_else(|| {
                VlcError::InvalidArg("invalid hex digit in URI percent-encoding".into())
            })?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    Ok(out)
}

/// Decodes a single percent-encoded UTF-8 URI component (mirrors `vlc_uri_decode_duplicate`).
pub fn decode_uri(input: &str) -> VlcResult<String> {
    let raw = decode_uri_bytes(input)?;
    String::from_utf8(raw)
        .map_err(|_| VlcError::InvalidArg("decoded URI component is not valid UTF-8".into()))
}

/// Encodes a URI component per RFC 3986 §2.3 (mirrors `vlc_uri_encode`).
///
/// Leaves `A-Z a-z 0-9 - . _ ~` unencoded and percent-encodes all other bytes (including space as
/// `%20`, never `+`).
pub fn encode_uri_component(input: &str) -> String {
    encode_uri_bytes(input.as_bytes())
}

fn push_encoded_segments(uri: &mut String, rest: &str) {
    let mut rem = rest;
    loop {
        let idx = rem.find(['/', '\\']).unwrap_or(rem.len());
        let segment = &rem[..idx];
        uri.push('/');
        uri.push_str(&encode_uri_bytes(segment.as_bytes()));
        if idx == rem.len() {
            break;
        }
        rem = &rem[idx + 1..];
        if rem.is_empty() {
            break;
        }
    }
}

/// Converts a local file path to a URI, or passes existing `scheme://...` URIs through unchanged.
///
/// Mirrors `vlclua_make_uri` + `vlc_path2uri(path, scheme)`.
pub fn make_uri(input: &str, scheme: Option<&str>) -> VlcResult<String> {
    if input.contains("://") {
        return Ok(input.to_string());
    }
    if input.is_empty() {
        return Err(VlcError::InvalidArg("empty path cannot be converted to URI".into()));
    }
    if scheme.is_none() && input == "-" {
        return Ok("fd://0".to_string());
    }

    let scheme_name = scheme.unwrap_or("file");
    let bytes = input.as_bytes();

    // Windows drive-letter path (`C:\foo` or `C:/foo`)
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        if bytes.len() < 3 || (bytes[2] != b'\\' && bytes[2] != b'/') {
            return Err(VlcError::Unsupported(
                "drive-letter relative paths are not supported".into(),
            ));
        }
        let drive = bytes[0] as char;
        let mut uri = format!("{scheme_name}:///{drive}:");
        let rest = &input[3..];
        if !rest.is_empty() {
            push_encoded_segments(&mut uri, rest);
        } else {
            uri.push('/');
        }
        return Ok(uri);
    }

    // Windows UNC path (`\\host\share\path`)
    if let Some(after_slashes) = input.strip_prefix("\\\\") {
        let host_end = after_slashes.find(['\\', '/']).unwrap_or(after_slashes.len());
        let host = &after_slashes[..host_end];
        let mut uri = format!("file://{host}");
        if host_end < after_slashes.len() {
            let rest = &after_slashes[host_end + 1..];
            if !rest.is_empty() {
                push_encoded_segments(&mut uri, rest);
            } else {
                uri.push('/');
            }
        }
        return Ok(uri);
    }

    // POSIX absolute path (`/abs/path`)
    if let Some(rest) = input.strip_prefix('/') {
        let mut uri = format!("{scheme_name}://");
        if rest.is_empty() {
            uri.push('/');
        } else {
            push_encoded_segments(&mut uri, rest);
        }
        return Ok(uri);
    }

    // Relative path: resolve against current working directory, matching `vlc_getcwd()`.
    let cwd = std::env::current_dir()
        .map_err(|e| VlcError::Io(format!("failed to determine current directory: {e}")))?;
    let joined = cwd.join(input);
    let joined_str = joined
        .to_str()
        .ok_or_else(|| VlcError::InvalidArg("joined path is not valid UTF-8".into()))?;
    make_uri(joined_str, scheme)
}

/// Converts a `file://` or `fd://` URI to a local path (mirrors `vlc_uri2path`).
///
/// Returns `Ok(None)` for unsupported schemes or invalid syntax, matching VLC's `NULL` return.
pub fn make_path(uri: &str) -> VlcResult<Option<String>> {
    let Some(scheme_sep) = uri.find("://") else {
        return Ok(None);
    };

    let prefix = &uri[..scheme_sep];
    let scheme_end = prefix.find('/').unwrap_or(scheme_sep);
    let scheme = &prefix[..scheme_end];

    let after_sep = &uri[scheme_sep + 3..];
    let path_end = after_sep.find(['?', '#']).unwrap_or(after_sep.len());
    let encoded_path = &after_sep[..path_end];

    let Ok(decoded_bytes) = decode_uri_bytes(encoded_path) else {
        return Ok(None);
    };
    let Ok(decoded) = String::from_utf8(decoded_bytes) else {
        return Ok(None);
    };

    if scheme.eq_ignore_ascii_case("file") {
        if cfg!(windows) {
            if decoded.starts_with(' ') {
                return Ok(None);
            }
            let win_path = decoded.replace('/', "\\");
            if let Some(stripped) = win_path.strip_prefix('\\') {
                return Ok(Some(stripped.to_string()));
            }
            if win_path.len() >= 10 && win_path[..10].eq_ignore_ascii_case("localhost\\") {
                return Ok(Some(win_path[10..].to_string()));
            }
            if !win_path.is_empty() {
                return Ok(Some(format!("\\\\{win_path}")));
            }
            return Ok(None);
        } else {
            if decoded.starts_with('/') {
                return Ok(Some(decoded));
            }
            if decoded.len() >= 10 && decoded[..10].eq_ignore_ascii_case("localhost/") {
                return Ok(Some(decoded[9..].to_string()));
            }
            return Ok(None);
        }
    }

    if scheme.eq_ignore_ascii_case("fd") {
        let Ok(fd) = decoded.parse::<u32>() else {
            return Ok(None);
        };
        if cfg!(windows) {
            if fd < 2 {
                return Ok(Some("CON".to_string()));
            }
            return Ok(None);
        } else {
            let path = match fd {
                0 => "/dev/stdin".to_string(),
                1 => "/dev/stdout".to_string(),
                2 => "/dev/stderr".to_string(),
                n => format!("/dev/fd/{n}"),
            };
            return Ok(Some(path));
        }
    }

    Ok(None)
}

fn iri_to_uri(iri: &str) -> String {
    let mut out = String::with_capacity(iri.len());
    for &b in iri.as_bytes() {
        if b < 128 {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(URI_HEX[(b >> 4) as usize] as char);
            out.push(URI_HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

fn uri_component_validate(s: &str, extras: &[u8]) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if is_uri_safe(c) || is_uri_subdelim(c) || extras.contains(&c) {
            i += 1;
            continue;
        }
        if c == b'%'
            && i + 2 < bytes.len()
            && is_uri_hex(bytes[i + 1])
            && is_uri_hex(bytes[i + 2])
        {
            i += 3;
            continue;
        }
        return false;
    }
    true
}

/// Parses a URL string into its structural components (mirrors `vlc_UrlParse` and
/// `vlclua_url_parse`).
pub fn url_parse(raw_url: &str) -> UrlComponents {
    let mut out = UrlComponents::default();
    let buf = iri_to_uri(raw_url);
    let mut cur: &str = &buf;

    // 1. URI scheme: [A-Za-z0-9+-.]* ':'
    let bytes = cur.as_bytes();
    let mut scheme_len = 0;
    while scheme_len < bytes.len()
        && (is_uri_alnum(bytes[scheme_len])
            || matches!(bytes[scheme_len], b'+' | b'-' | b'.'))
    {
        scheme_len += 1;
    }
    if scheme_len < bytes.len() && bytes[scheme_len] == b':' {
        out.protocol = Some(cur[..scheme_len].to_string());
        cur = &cur[scheme_len + 1..];
    }

    // 2. Fragment (#...)
    if let Some(hash_idx) = cur.find('#') {
        cur = &cur[..hash_idx];
    }

    // 3. Query parameters (?...)
    if let Some(q_idx) = cur.find('?') {
        let option = &cur[q_idx + 1..];
        cur = &cur[..q_idx];
        if uri_component_validate(option, b":@/?") {
            out.option = Some(option.to_string());
        }
    }

    // 4. Authority (//...) or opaque/path-only
    if let Some(after_slashes) = cur.strip_prefix("//") {
        let (mut authority, path_slice) = match after_slashes.find('/') {
            Some(slash_idx) => (&after_slashes[..slash_idx], Some(&after_slashes[slash_idx..])),
            None => (after_slashes, None),
        };
        if let Some(p) = path_slice {
            if uri_component_validate(p, b"/@:[]") {
                out.path = Some(p.to_string());
            }
        }

        // Userinfo before the last '@'
        if let Some(at_idx) = authority.rfind('@') {
            let userinfo = &authority[..at_idx];
            authority = &authority[at_idx + 1..];
            if let Some(colon_idx) = userinfo.find(':') {
                let raw_user = &userinfo[..colon_idx];
                let raw_pass = &userinfo[colon_idx + 1..];
                out.username = decode_uri(raw_user).ok();
                out.password = decode_uri(raw_pass).ok();
            } else {
                out.username = decode_uri(userinfo).ok();
            }
        }

        // Host and optional port
        let (host_opt, port_str_opt) = if authority.starts_with('[') {
            if let Some(close_idx) = authority.rfind(']') {
                let host = authority[1..close_idx].to_string();
                let tail = &authority[close_idx + 1..];
                let port_tail = tail.strip_prefix(':');
                (Some(host), port_tail)
            } else {
                (None, None)
            }
        } else if let Some(colon_idx) = authority.find(':') {
            let raw_host = &authority[..colon_idx];
            let port_tail = &authority[colon_idx + 1..];
            (decode_uri(raw_host).ok(), Some(port_tail))
        } else {
            (decode_uri(authority).ok(), None)
        };

        if let Some(host) = host_opt {
            if uri_component_validate(&host, b":") {
                out.host = Some(host);
            }
        }

        if let Some(port_str) = port_str_opt {
            if !port_str.is_empty() && port_str.bytes().all(|b| b.is_ascii_digit()) {
                if let Ok(port) = port_str.parse::<u32>() {
                    out.port = port;
                }
            }
        }
    } else if uri_component_validate(cur, b"/@:[]") {
        out.path = Some(cur.to_string());
    }

    out
}

/// Decodes XML/HTML named and numeric character references in `input` (mirrors `vlc_xml_decode`).
pub fn resolve_xml_special_chars(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];

        if let Some(after_hash) = after_amp.strip_prefix('#') {
            // Numeric entity: &#DDD; or &#xHHHH; (strict lowercase 'x' per VLC)
            let (radix, digits_start) = if let Some(hex) = after_hash.strip_prefix('x') {
                (16u32, hex)
            } else {
                (10u32, after_hash)
            };

            let digit_len = digits_start
                .bytes()
                .take_while(|&b| match radix {
                    16 => b.is_ascii_hexdigit(),
                    _ => b.is_ascii_digit(),
                })
                .count();

            if digit_len > 0 && digits_start.as_bytes().get(digit_len) == Some(&b';') {
                let num_str = &digits_start[..digit_len];
                if let Ok(cp) = u32::from_str_radix(num_str, radix) {
                    if cp != 0 {
                        if let Some(ch) = char::from_u32(cp) {
                            out.push(ch);
                        }
                    }
                    rest = &digits_start[digit_len + 1..];
                    continue;
                }
            }

            out.push('&');
            rest = after_amp;
        } else {
            let after_bytes = after_amp.as_bytes();
            let found = XML_ENTITIES.binary_search_by(|&(ent, _)| {
                let eb = ent.as_bytes();
                let prefix = &after_bytes[..after_bytes.len().min(eb.len())];
                eb.cmp(prefix)
            });

            if let Ok(idx) = found {
                let (ent, decoded) = XML_ENTITIES[idx];
                out.push_str(decoded);
                rest = &after_amp[ent.len()..];
            } else {
                out.push('&');
                rest = after_amp;
            }
        }
    }

    out.push_str(rest);
    out
}

/// Encodes XML special characters and filters invalid XML 1.0 control codes (mirrors
/// `vlc_xml_encode`).
pub fn convert_xml_special_chars(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("&quot;"),
            '&' => out.push_str("&amp;"),
            '\'' => out.push_str("&#39;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\t' | '\n' | '\r' | '\u{0085}' => out.push(ch),
            c if (c as u32) < 32 => {
                // C0 control characters outside {9, 10, 13} are not allowed in XML 1.0
            }
            c if (128..160).contains(&(c as u32)) => {
                out.push_str(&format!("&#{};", c as u32));
            }
            c => out.push(c),
        }
    }
    out
}

fn decode_utf16_units(units: impl Iterator<Item = u16>) -> Option<String> {
    let mut out = String::new();
    for res in char::decode_utf16(units) {
        match res {
            Ok(ch) => out.push(ch),
            Err(_) => return None,
        }
    }
    Some(out)
}

/// Converts raw bytes in `charset` into UTF-8 (mirrors `FromCharset`).
///
/// Returns `None` if the charset is unsupported or the byte sequence is invalid for that charset.
pub fn from_charset_bytes(charset: &str, input: &[u8]) -> Option<String> {
    let norm: String = charset
        .trim()
        .chars()
        .filter(|c| !matches!(c, '-' | '_' | ' '))
        .map(|c| c.to_ascii_uppercase())
        .collect();

    match norm.as_str() {
        "UTF8" => std::str::from_utf8(input).ok().map(str::to_string),
        "ASCII" | "USASCII" => {
            if input.iter().all(|&b| b < 0x80) {
                std::str::from_utf8(input).ok().map(str::to_string)
            } else {
                None
            }
        }
        "ISO88591" | "LATIN1" | "CP819" => {
            Some(input.iter().map(|&b| b as char).collect())
        }
        "ISO885915" | "LATIN9" => {
            let s: String = input
                .iter()
                .map(|&b| match b {
                    0xA4 => '€',
                    0xA6 => 'Š',
                    0xA8 => 'š',
                    0xB4 => 'Ž',
                    0xB8 => 'ž',
                    0xBC => 'Œ',
                    0xBD => 'œ',
                    0xBE => 'Ÿ',
                    _ => b as char,
                })
                .collect();
            Some(s)
        }
        "WINDOWS1252" | "CP1252" | "WIN1252" => {
            let s: String = input
                .iter()
                .map(|&b| {
                    if (0x80..=0x9F).contains(&b) {
                        CP1252_80_9F[(b - 0x80) as usize]
                    } else {
                        b as char
                    }
                })
                .collect();
            Some(s)
        }
        "WINDOWS1251" | "CP1251" | "WIN1251" => {
            let mut out = String::with_capacity(input.len() * 2);
            for &b in input {
                if b < 0x80 {
                    out.push(b as char);
                } else {
                    let ch = CP1251_80_FF[(b - 0x80) as usize];
                    if ch == '\u{FFFD}' {
                        return None;
                    }
                    out.push(ch);
                }
            }
            Some(out)
        }
        "UTF16LE" => {
            if input.len() % 2 != 0 {
                return None;
            }
            let units = input.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]));
            decode_utf16_units(units)
        }
        "UTF16BE" => {
            if input.len() % 2 != 0 {
                return None;
            }
            let units = input.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]]));
            decode_utf16_units(units)
        }
        "UTF16" => {
            if input.len() % 2 != 0 || input.len() < 2 {
                return None;
            }
            match (input[0], input[1]) {
                (0xFF, 0xFE) => {
                    let units = input[2..]
                        .chunks_exact(2)
                        .map(|c| u16::from_le_bytes([c[0], c[1]]));
                    decode_utf16_units(units)
                }
                (0xFE, 0xFF) => {
                    let units = input[2..]
                        .chunks_exact(2)
                        .map(|c| u16::from_be_bytes([c[0], c[1]]));
                    decode_utf16_units(units)
                }
                _ => {
                    let units = input.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]]));
                    decode_utf16_units(units)
                }
            }
        }
        _ => None,
    }
}

/// Converts `input` bytes from `charset` to UTF-8, matching `vlclua_from_charset`.
///
/// Returns `Err` when `input` is empty (matching `if (i_in_bytes == 0) return vlclua_error(L)`),
/// and `Ok(String::new())` when conversion fails (matching `psz_output ? psz_output : ""`).
pub fn from_charset(charset: &str, input: &[u8]) -> VlcResult<String> {
    if input.is_empty() {
        return Err(VlcError::InvalidArg("from_charset requires non-empty input bytes".into()));
    }
    Ok(from_charset_bytes(charset, input).unwrap_or_default())
}

// -----------------------------------------------------------------------------
// Lua module entry points (`vlclua_*`, `VLCLUA_STRINGS_REG`, `luaopen_strings`)
// -----------------------------------------------------------------------------

/// `vlc.strings.decode_uri(...)` — decodes as many URIs as passed on the stack.
pub fn vlclua_decode_uri(state: &mut LuaState) -> VlcResult<usize> {
    let top = state.get_top();
    for _ in 0..top {
        let s = state.check_string(1)?.to_owned();
        let decoded = decode_uri(&s).ok();
        state.remove(1)?;
        state.push_opt_string(decoded);
    }
    Ok(top)
}

/// `vlc.strings.encode_uri_component(...)` — encodes as many URI components as passed on the stack.
pub fn vlclua_encode_uri_component(state: &mut LuaState) -> VlcResult<usize> {
    let top = state.get_top();
    for _ in 0..top {
        let s = state.check_string(1)?.to_owned();
        let encoded = encode_uri_component(&s);
        state.remove(1)?;
        state.push(LuaValue::String(encoded));
    }
    Ok(top)
}

/// `vlc.strings.make_uri(path [, scheme])` — converts a path to a URI.
pub fn vlclua_make_uri(state: &mut LuaState) -> VlcResult<usize> {
    let input = state.check_string(1)?.to_owned();
    let scheme = state.opt_string(2)?.map(str::to_owned);
    let uri = make_uri(&input, scheme.as_deref()).ok();
    state.push_opt_string(uri);
    Ok(1)
}

/// `vlc.strings.make_path(uri)` — converts a URI to a local path.
pub fn vlclua_make_path(state: &mut LuaState) -> VlcResult<usize> {
    let input = state.check_string(1)?.to_owned();
    let path = make_path(&input)?;
    state.push_opt_string(path);
    Ok(1)
}

/// `vlc.strings.url_parse(url)` — parses a URL and pushes a `url_components` table.
pub fn vlclua_url_parse(state: &mut LuaState) -> VlcResult<usize> {
    let raw = state.check_string(1)?.to_owned();
    let url = url_parse(&raw);

    let mut table = BTreeMap::new();
    if let Some(p) = url.protocol {
        table.insert("protocol".to_string(), LuaValue::String(p));
    }
    if let Some(u) = url.username {
        table.insert("username".to_string(), LuaValue::String(u));
    }
    if let Some(pw) = url.password {
        table.insert("password".to_string(), LuaValue::String(pw));
    }
    if let Some(h) = url.host {
        table.insert("host".to_string(), LuaValue::String(h));
    }
    table.insert("port".to_string(), LuaValue::Integer(url.port as i64));
    if let Some(path) = url.path {
        table.insert("path".to_string(), LuaValue::String(path));
    }
    if let Some(opt) = url.option {
        table.insert("option".to_string(), LuaValue::String(opt));
    }

    state.push(LuaValue::Table(table));
    Ok(1)
}

/// `vlc.strings.resolve_xml_special_chars(...)` — decodes XML entities across all arguments.
pub fn vlclua_resolve_xml_special_chars(state: &mut LuaState) -> VlcResult<usize> {
    let top = state.get_top();
    for _ in 0..top {
        let s = state.check_string(1)?.to_owned();
        let decoded = resolve_xml_special_chars(&s);
        state.remove(1)?;
        state.push(LuaValue::String(decoded));
    }
    Ok(top)
}

/// `vlc.strings.convert_xml_special_chars(...)` — encodes XML special characters across all arguments.
pub fn vlclua_convert_xml_special_chars(state: &mut LuaState) -> VlcResult<usize> {
    let top = state.get_top();
    for _ in 0..top {
        let s = state.check_string(1)?.to_owned();
        let encoded = convert_xml_special_chars(&s);
        state.remove(1)?;
        state.push(LuaValue::String(encoded));
    }
    Ok(top)
}

/// `vlc.strings.from_charset(charset, input)` — converts `input` from `charset` to UTF-8.
pub fn vlclua_from_charset(state: &mut LuaState) -> VlcResult<usize> {
    if state.get_top() < 2 {
        return Err(VlcError::InvalidArg("from_charset requires 2 arguments".into()));
    }
    let input = state.check_lstring(2)?.to_vec();
    if input.is_empty() {
        return Err(VlcError::InvalidArg("from_charset input must not be empty".into()));
    }
    let charset = state.check_string(1)?;
    let converted = from_charset(charset, &input)?;
    state.push(LuaValue::String(converted));
    Ok(1)
}

/// Function registry table mirroring `vlclua_strings_reg[]`.
pub const VLCLUA_STRINGS_REG: &[LuaRegEntry] = &[
    LuaRegEntry { name: "decode_uri", func: vlclua_decode_uri },
    LuaRegEntry { name: "encode_uri_component", func: vlclua_encode_uri_component },
    LuaRegEntry { name: "make_uri", func: vlclua_make_uri },
    LuaRegEntry { name: "make_path", func: vlclua_make_path },
    LuaRegEntry { name: "url_parse", func: vlclua_url_parse },
    LuaRegEntry { name: "resolve_xml_special_chars", func: vlclua_resolve_xml_special_chars },
    LuaRegEntry { name: "convert_xml_special_chars", func: vlclua_convert_xml_special_chars },
    LuaRegEntry { name: "from_charset", func: vlclua_from_charset },
];

/// Registers the `strings` module table into `state` (mirrors `luaopen_strings`).
pub fn luaopen_strings(state: &mut LuaState) {
    let mut table = BTreeMap::new();
    for entry in VLCLUA_STRINGS_REG {
        table.insert(entry.name.to_string(), LuaValue::Function(entry.name, entry.func));
    }
    state.set_global("strings", LuaValue::Table(table));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uri_encode_decode_roundtrip_and_errors() {
        let raw = "hello world/a+b~1_2.3-4!";
        let encoded = encode_uri_component(raw);
        assert_eq!(encoded, "hello%20world%2Fa%2Bb~1_2.3-4%21");
        assert_eq!(decode_uri(&encoded).unwrap(), raw);
        assert!(decode_uri("bad%2").is_err());
        assert!(decode_uri("bad%ZZ").is_err());
    }

    #[test]
    fn make_uri_and_make_path_behavior() {
        assert_eq!(make_uri("https://example.org/a b", None).unwrap(), "https://example.org/a b");
        assert_eq!(make_uri("-", None).unwrap(), "fd://0");
        assert_eq!(
            make_uri("C:\\Media\\clip 1.mp4", None).unwrap(),
            "file:///C:/Media/clip%201.mp4"
        );
        assert_eq!(
            make_uri("\\\\server\\share\\file.mkv", None).unwrap(),
            "file://server/share/file.mkv"
        );
        assert!(make_uri("C:relative.mp4", None).is_err());

        let parsed_fd = make_path("fd://0").unwrap();
        if cfg!(windows) {
            assert_eq!(parsed_fd.as_deref(), Some("CON"));
            assert_eq!(
                make_path("file:///C:/Media/clip%201.mp4").unwrap().as_deref(),
                Some("C:\\Media\\clip 1.mp4")
            );
        } else {
            assert_eq!(parsed_fd.as_deref(), Some("/dev/stdin"));
            assert_eq!(
                make_path("file:///home/user/clip%201.mp4").unwrap().as_deref(),
                Some("/home/user/clip 1.mp4")
            );
        }
        assert_eq!(make_path("http://example.com/a").unwrap(), None);
    }

    #[test]
    fn url_parse_handles_ipv6_userinfo_query_and_file() {
        let u1 = url_parse("http://[::1]:8080/live/stream?token=ab#frag");
        assert_eq!(u1.protocol.as_deref(), Some("http"));
        assert_eq!(u1.host.as_deref(), Some("::1"));
        assert_eq!(u1.port, 8080);
        assert_eq!(u1.path.as_deref(), Some("/live/stream"));
        assert_eq!(u1.option.as_deref(), Some("token=ab"));

        let u2 = url_parse("rtsp://alice:p%40ss@10.0.0.2:554/ch1");
        assert_eq!(u2.protocol.as_deref(), Some("rtsp"));
        assert_eq!(u2.username.as_deref(), Some("alice"));
        assert_eq!(u2.password.as_deref(), Some("p@ss"));
        assert_eq!(u2.host.as_deref(), Some("10.0.0.2"));
        assert_eq!(u2.port, 554);
        assert_eq!(u2.path.as_deref(), Some("/ch1"));

        let u3 = url_parse("file:///var/media/video.mp4");
        assert_eq!(u3.protocol.as_deref(), Some("file"));
        assert_eq!(u3.host.as_deref(), Some(""));
        assert_eq!(u3.path.as_deref(), Some("/var/media/video.mp4"));
    }

    #[test]
    fn xml_encode_and_decode_entities() {
        let src = "A & B <tag attr=\"x\" single='y'>\x01\t\u{0080}\u{0085}";
        let enc = convert_xml_special_chars(src);
        assert_eq!(enc, "A &amp; B &lt;tag attr=&quot;x&quot; single=&#39;y&#39;&gt;\t&#128;\u{0085}");

        let dec = resolve_xml_special_chars(
            "AT&amp;T &lt;hello&gt; &#65; &#x20AC; &copy; &unknown; &#0; &amp",
        );
        assert_eq!(dec, "AT&T <hello> A € © &unknown;  &amp");
    }

    #[test]
    fn charset_conversion_and_lua_registry() {
        // Windows-1252 euro sign (0x80) and accented Latin-1
        let cp1252 = [0x80u8, b' ', 0xE9];
        assert_eq!(from_charset("CP1252", &cp1252).unwrap(), "€ é");
        assert_eq!(from_charset("ISO-8859-1", &[0xE9]).unwrap(), "é");
        assert_eq!(from_charset("UNKNOWN-CS", b"abc").unwrap(), "");
        assert!(from_charset("UTF-8", b"").is_err());

        let mut lua = LuaState::new();
        luaopen_strings(&mut lua);
        let Some(LuaValue::Table(tbl)) = lua.global("strings") else {
            panic!("strings table not registered");
        };
        assert_eq!(tbl.len(), 8);

        lua.push(LuaValue::String("a%20b".into()));
        lua.push(LuaValue::String("c%2Fd".into()));
        let nret = vlclua_decode_uri(&mut lua).unwrap();
        assert_eq!(nret, 2);
        assert_eq!(
            lua.stack(),
            &[
                LuaValue::String("a b".into()),
                LuaValue::String("c/d".into()),
            ]
        );
    }
}
