//! Pure-Rust port of `videolan/vlc` `modules/demux/playlist/asx.c` (ASX playlist format import).
//!
//! Upstream provenance:
//! - Source file: `modules/demux/playlist/asx.c`
//! - Copyright (C) 2005-2013 VLC authors and VideoLAN
//! - Author: Derk-Jan Hartman <hartman at videolan dot org>
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)

use crate::prelude::*;

/// Placeholder duration for items with no known duration (`INPUT_DURATION_UNSET`).
pub const INPUT_DURATION_UNSET: VlcTick = VLC_TICK_INVALID;

/// Maximum ASX stream size allowed during preparsing (1 MiB).
pub const MAX_ASX_STREAM_SIZE: usize = 1024 * 1024;

/// Supported ASX file extensions (case-insensitive).
pub const ASX_EXTENSIONS: [&str; 3] = [".asx", ".wax", ".wvx"];

/// Supported ASX MIME types when paired with `<asx version` peek header.
pub const ASX_MIME_TYPES: [&str; 2] = ["video/x-ms-asf", "audio/x-ms-wax"];

/// Magic prefix checked by [`peek_asx`].
pub const ASX_PEEK_MAGIC: &[u8; 12] = b"<asx version";

/// XML reader node types corresponding to `XML_READER_*` in VLC.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum XmlNodeType {
    None,
    StartElem,
    EndElem,
    Text,
    Error,
}

/// Parsed playlist item produced by the ASX importer (`input_item_t` projection).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsxInputItem {
    pub uri: String,
    pub name: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub copyright: Option<String>,
    pub url: Option<String>,
    pub description: Option<String>,
    pub duration: VlcTick,
    pub options: Vec<String>,
    pub meta: VlcMeta,
}

impl AsxInputItem {
    /// Creates a new item with the given URI, name, and duration.
    pub fn new(uri: impl Into<String>, name: Option<String>, duration: VlcTick) -> Self {
        Self {
            uri: uri.into(),
            name,
            duration,
            ..Self::default()
        }
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        let val = title.into();
        self.meta.set("title", val.clone());
        self.title = Some(val);
    }

    pub fn set_artist(&mut self, artist: impl Into<String>) {
        let val = artist.into();
        self.meta.set("artist", val.clone());
        self.artist = Some(val);
    }

    pub fn set_copyright(&mut self, copyright: impl Into<String>) {
        let val = copyright.into();
        self.meta.set("copyright", val.clone());
        self.copyright = Some(val);
    }

    pub fn set_url(&mut self, url: impl Into<String>) {
        let val = url.into();
        self.meta.set("url", val.clone());
        self.url = Some(val);
    }

    pub fn set_description(&mut self, description: impl Into<String>) {
        let val = description.into();
        self.meta.set("description", val.clone());
        self.description = Some(val);
    }
}

/// Result of importing an ASX playlist (`ReadDir`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AsxPlaylist {
    pub playlist_item: AsxInputItem,
    pub items: Vec<AsxInputItem>,
    pub base_url: String,
}

/// Self-contained pull-based XML reader mirroring `xml_reader_t` in VLC.
#[derive(Debug, Clone)]
pub struct AsxXmlReader {
    src: String,
    pos: usize,
    pending_attrs: Vec<(String, String)>,
    attr_idx: usize,
    pending_end_elem: Option<String>,
}

impl AsxXmlReader {
    /// Creates a new XML pull reader over `input`.
    pub fn new(input: &str) -> Self {
        Self {
            src: input.to_string(),
            pos: 0,
            pending_attrs: Vec::new(),
            attr_idx: 0,
            pending_end_elem: None,
        }
    }

    /// Advances to the next XML node (`xml_ReaderNextNode`).
    pub fn next_node(&mut self) -> (XmlNodeType, String) {
        self.pending_attrs.clear();
        self.attr_idx = 0;

        if let Some(end_tag) = self.pending_end_elem.take() {
            return (XmlNodeType::EndElem, end_tag);
        }

        loop {
            if self.pos >= self.src.len() {
                return (XmlNodeType::None, String::new());
            }

            let rest = &self.src[self.pos..];
            if let Some(after_lt) = rest.strip_prefix('<') {
                if rest.starts_with("<!--") {
                    if let Some(end) = rest.find("-->") {
                        self.pos += end + 3;
                        continue;
                    }
                    self.pos = self.src.len();
                    return (XmlNodeType::Error, String::new());
                }

                if let Some(after_cdata) = rest.strip_prefix("<![CDATA[") {
                    if let Some(end) = after_cdata.find("]]>") {
                        let text = after_cdata[..end].to_string();
                        self.pos += 9 + end + 3;
                        return (XmlNodeType::Text, text);
                    }
                    self.pos = self.src.len();
                    return (XmlNodeType::Error, String::new());
                }

                if rest.starts_with("<?") {
                    if let Some(end) = rest.find("?>") {
                        self.pos += end + 2;
                        continue;
                    }
                    self.pos = self.src.len();
                    return (XmlNodeType::Error, String::new());
                }

                if rest.starts_with("<!") {
                    if let Some(end) = rest.find('>') {
                        self.pos += end + 1;
                        continue;
                    }
                    self.pos = self.src.len();
                    return (XmlNodeType::Error, String::new());
                }

                if let Some(after_slash) = rest.strip_prefix("</") {
                    if let Some(end) = after_slash.find('>') {
                        let name = after_slash[..end].trim().to_string();
                        self.pos += 2 + end + 1;
                        return (XmlNodeType::EndElem, name);
                    }
                    self.pos = self.src.len();
                    return (XmlNodeType::Error, String::new());
                }

                let Some(close_rel) = find_unquoted_gt(after_lt) else {
                    self.pos = self.src.len();
                    return (XmlNodeType::Error, String::new());
                };

                let inner = &after_lt[..close_rel];
                self.pos += 1 + close_rel + 1;

                let (tag_name, attrs, self_closing) = parse_start_tag(inner);
                if tag_name.is_empty() {
                    return (XmlNodeType::Error, String::new());
                }
                if self_closing {
                    self.pending_end_elem = Some(tag_name.clone());
                }
                self.pending_attrs = attrs;
                return (XmlNodeType::StartElem, tag_name);
            } else {
                let end = rest.find('<').unwrap_or(rest.len());
                let text = rest[..end].to_string();
                self.pos += end;
                return (XmlNodeType::Text, text);
            }
        }
    }

    /// Returns the next attribute `(name, value)` on the current start element (`xml_ReaderNextAttr`).
    pub fn next_attr(&mut self) -> Option<(String, String)> {
        if self.attr_idx >= self.pending_attrs.len() {
            return None;
        }
        let attr = self.pending_attrs[self.attr_idx].clone();
        self.attr_idx += 1;
        Some(attr)
    }
}

fn find_unquoted_gt(s: &str) -> Option<usize> {
    let mut quote: Option<u8> = None;
    for (idx, b) in s.bytes().enumerate() {
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'"' || b == b'\'' => quote = Some(b),
            None if b == b'>' => return Some(idx),
            None => {}
        }
    }
    None
}

fn parse_start_tag(inner: &str) -> (String, Vec<(String, String)>, bool) {
    let trimmed = inner.trim_start();
    let name_end = trimmed
        .find(|c: char| c.is_ascii_whitespace() || c == '/')
        .unwrap_or(trimmed.len());
    let tag_name = trimmed[..name_end].to_string();

    let mut rest = &trimmed[name_end..];
    let mut attrs = Vec::new();
    let mut self_closing = false;

    loop {
        rest = rest.trim_start();
        if rest.is_empty() {
            break;
        }
        if rest.starts_with('/') {
            self_closing = true;
            break;
        }

        let attr_end = rest
            .find(|c: char| c.is_ascii_whitespace() || c == '=' || c == '/')
            .unwrap_or(rest.len());
        if attr_end == 0 {
            break;
        }
        let attr_name = rest[..attr_end].to_string();
        rest = rest[attr_end..].trim_start();

        if let Some(after_eq) = rest.strip_prefix('=') {
            let after_ws = after_eq.trim_start();
            let first = after_ws.as_bytes().first().copied();
            if first == Some(b'"') || first == Some(b'\'') {
                let delim = first.unwrap() as char;
                let val_src = &after_ws[1..];
                if let Some(close) = val_src.find(delim) {
                    attrs.push((attr_name, val_src[..close].to_string()));
                    rest = &val_src[close + 1..];
                } else {
                    attrs.push((attr_name, val_src.to_string()));
                    rest = "";
                }
            } else {
                let val_end = after_ws
                    .find(|c: char| c.is_ascii_whitespace() || c == '/')
                    .unwrap_or(after_ws.len());
                attrs.push((attr_name, after_ws[..val_end].to_string()));
                rest = &after_ws[val_end..];
            }
        } else {
            attrs.push((attr_name, String::new()));
        }
    }

    (tag_name, attrs, self_closing)
}

/// Checks if the stream header begins with `<asx version` (case-insensitive, `PeekASX`).
pub fn peek_asx(header_peek: &[u8]) -> bool {
    header_peek.len() >= ASX_PEEK_MAGIC.len()
        && header_peek[..ASX_PEEK_MAGIC.len()].eq_ignore_ascii_case(ASX_PEEK_MAGIC)
}

/// Checks whether a stream should be handled by the ASX importer (`Import_ASX`).
pub fn can_import_asx(url: Option<&str>, mime_type: Option<&str>, header_peek: &[u8]) -> bool {
    let has_asx_ext = url.is_some_and(|u| {
        let path = u.split(['?', '#']).next().unwrap_or(u);
        let lower = path.to_ascii_lowercase();
        ASX_EXTENSIONS.iter().any(|ext| lower.ends_with(ext))
    });

    if has_asx_ext {
        return true;
    }

    let valid_mime = mime_type.is_some_and(|m| {
        ASX_MIME_TYPES
            .iter()
            .any(|expected| m.eq_ignore_ascii_case(expected))
    });

    valid_mime && peek_asx(header_peek)
}

/// Parses an ASX time string (`hh:mm:ss.frac`) into `VlcTick` microseconds (`ParseTime`).
pub fn parse_time(value: &str) -> VlcTick {
    let mut subfractions: i32 = -1;
    let mut subresult: i64 = 0;
    let mut result: i64 = 0;

    for b in value.bytes() {
        if b.is_ascii_digit() {
            subresult = subresult.saturating_mul(10).saturating_add((b - b'0') as i64);
            if subfractions != -1 {
                subfractions += 1;
            }
        } else if b == b':' {
            result = result.saturating_add(subresult).saturating_mul(60);
            subresult = 0;
        } else if b == b'.' {
            subfractions = 0;
            result = result.saturating_add(subresult);
            subresult = 0;
        }
    }

    if subfractions == -1 {
        result = result.saturating_add(subresult);
        subresult = 0;
    } else {
        while subfractions < 6 {
            subresult = subresult.saturating_mul(10);
            subfractions += 1;
        }
        while subfractions > 6 {
            subresult /= 10;
            subfractions -= 1;
        }
    }

    let ticks = result.saturating_mul(CLOCK_FREQ);
    ticks.saturating_add(subresult)
}

/// Reads the `VALUE` attribute on the current `<DURATION>` or `<STARTTIME>` node (`ParseTime`).
pub fn parse_time_attr(reader: &mut AsxXmlReader) -> Option<VlcTick> {
    while let Some((name, val)) = reader.next_attr() {
        if name.len() >= 5 && name[..5].eq_ignore_ascii_case("VALUE") {
            return Some(parse_time(&val));
        }
    }
    None
}

/// Reads the text content of an element and consumes its closing tag (`ReadElement`).
pub fn read_element(reader: &mut AsxXmlReader) -> Option<String> {
    let (node_type, text) = reader.next_node();
    match node_type {
        XmlNodeType::Text => {
            let decoded = xml_decode(&text);
            let _ = reader.next_node();
            Some(decoded)
        }
        XmlNodeType::EndElem => Some(String::new()),
        _ => None,
    }
}

/// Returns `true` if `s` already contains valid XML character/entity escapes (`isXmlEncoded`).
///
/// Patterns recognized: `&name;`, `&#DEC;`, `&#xHEX;`. Any unescaped `<`, `>`, `'`, `"` returns `false`.
pub fn is_xml_encoded(s: &str) -> bool {
    if s.bytes().any(|b| matches!(b, b'<' | b'>' | b'\'' | b'"')) {
        return false;
    }

    let mut is_escaped = false;
    let mut rest = s;
    while let Some(amp_idx) = rest.find('&') {
        let after_amp = &rest[amp_idx + 1..];
        let Some(end_idx) = after_amp.find(';') else {
            return false;
        };
        let entity = &after_amp[..end_idx];
        if entity.is_empty() {
            return false;
        }

        if let Some(num) = entity.strip_prefix('#') {
            if let Some(hex) = num.strip_prefix('x') {
                if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return false;
                }
            } else if num.is_empty() || !num.bytes().all(|b| b.is_ascii_digit()) {
                return false;
            }
        } else if !entity.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return false;
        }

        is_escaped = true;
        rest = &after_amp[end_idx..];
    }

    is_escaped
}

/// Encodes `<`, `>`, `&`, `"`, `'` into XML entities (`vlc_xml_encode`).
pub fn xml_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Decodes standard XML named and numeric entities (`vlc_xml_decode`).
pub fn xml_decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];
        if let Some(semi_idx) = after_amp.find(';') {
            let entity = &after_amp[..semi_idx];
            let decoded_char = match entity {
                "lt" => Some('<'),
                "gt" => Some('>'),
                "amp" => Some('&'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .filter(|&cp| cp != 0)
                        .and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => entity[1..]
                    .parse::<u32>()
                    .ok()
                    .filter(|&cp| cp != 0)
                    .and_then(char::from_u32),
                _ => None,
            };

            if let Some(ch) = decoded_char {
                out.push(ch);
                rest = &after_amp[semi_idx + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after_amp;
    }
    out.push_str(rest);
    out
}

fn push_xml_encoded(out: &mut String, slice: &str) {
    if is_xml_encoded(slice) {
        out.push_str(slice);
    } else {
        out.push_str(&xml_encode(slice));
    }
}

/// Normalizes loose ASX markup into XML (`ASXToXML`):
/// - uppercases tag and attribute names
/// - strips `<!-- ... -->` comments
/// - XML-encodes unescaped text nodes and attribute values.
pub fn asx_to_xml(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut cur = source;

    while !cur.is_empty() {
        let Some(lt_idx) = cur.find('<') else {
            push_xml_encoded(&mut out, cur);
            break;
        };

        push_xml_encoded(&mut out, &cur[..lt_idx]);
        cur = &cur[lt_idx..];

        if let Some(after_comment) = cur.strip_prefix("<!--") {
            if let Some(end_idx) = after_comment.find("-->") {
                cur = &after_comment[end_idx + 3..];
                continue;
            }
            break;
        }

        out.push('<');
        cur = &cur[1..];

        let mut in_string = false;
        let mut string_delim = '"';

        while !cur.is_empty() {
            if !in_string {
                let ch = cur.chars().next().unwrap();
                cur = &cur[ch.len_utf8()..];
                if ch == '>' {
                    out.push('>');
                    break;
                } else if ch == '"' || ch == '\'' {
                    string_delim = ch;
                    in_string = true;
                    out.push(ch);
                } else {
                    out.push(ch.to_ascii_uppercase());
                }
            } else if let Some(end_quote) = cur.find(string_delim) {
                push_xml_encoded(&mut out, &cur[..end_quote]);
                out.push(string_delim);
                cur = &cur[end_quote + 1..];
                in_string = false;
            } else {
                cur = "";
                break;
            }
        }
    }

    out
}

/// Extracts the declared `encoding` attribute from an `<?xml ... ?>` prologue (`detectXmlEncoding`).
pub fn detect_xml_encoding(raw: &[u8]) -> Option<String> {
    let mut idx = skip_ascii_ws(raw, 0);
    if raw.len().saturating_sub(idx) < 5 || !raw[idx..idx + 5].eq_ignore_ascii_case(b"<?xml") {
        return None;
    }
    idx += 5;

    let end_rel = raw[idx..].windows(2).position(|w| w == b"?>")?;
    let prologue_end = idx + end_rel;

    while idx < prologue_end {
        idx = skip_ascii_ws(raw, idx);
        if idx >= prologue_end {
            return None;
        }
        let kw_begin = idx;
        while idx < prologue_end && !matches!(raw[idx], b' ' | b'\n' | b'\r' | b'\t' | b'=') {
            idx += 1;
        }
        let kw_end = idx;
        if idx >= raw.len() {
            return None;
        }

        idx = skip_ascii_ws(raw, idx);
        if idx >= prologue_end || raw[idx] != b'=' {
            return None;
        }
        idx += 1;

        idx = skip_ascii_ws(raw, idx);
        if idx >= prologue_end {
            return None;
        }
        let quote = raw[idx];
        if quote != b'"' && quote != b'\'' {
            return None;
        }
        idx += 1;

        let val_begin = idx;
        let val_rel_end = raw[idx..prologue_end].iter().position(|&b| b == quote)?;
        let val_end = idx + val_rel_end;
        idx = val_end + 1;

        if raw[kw_begin..kw_end].eq_ignore_ascii_case(b"encoding") && val_end > val_begin {
            return String::from_utf8(raw[val_begin..val_end].to_vec()).ok();
        }
    }

    None
}

fn skip_ascii_ws(bytes: &[u8], mut idx: usize) -> usize {
    while idx < bytes.len() && matches!(bytes[idx], b' ' | b'\n' | b'\r' | b'\t') {
        idx += 1;
    }
    idx
}

/// Decodes Windows-1252 (superset of ISO-8859-1) bytes into UTF-8.
fn decode_windows_1252(bytes: &[u8]) -> String {
    const CP1252_HIGH: [char; 32] = [
        '\u{20AC}', '\u{FFFD}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}',
        '\u{2021}', '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{FFFD}',
        '\u{017D}', '\u{FFFD}', '\u{FFFD}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}',
        '\u{2022}', '\u{2013}', '\u{2014}', '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}',
        '\u{0153}', '\u{FFFD}', '\u{017E}', '\u{0178}',
    ];

    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        if b < 0x80 {
            out.push(b as char);
        } else if (0x80..=0x9F).contains(&b) {
            out.push(CP1252_HIGH[(b - 0x80) as usize]);
        } else {
            out.push(b as char);
        }
    }
    out
}

fn decode_iso_8859_1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

fn decode_charset(encoding: &str, bytes: &[u8]) -> Option<String> {
    let norm = encoding.trim().to_ascii_uppercase();
    match norm.as_str() {
        "UTF-8" | "UTF8" => Some(String::from_utf8_lossy(bytes).into_owned()),
        "ISO-8859-1" | "ISO_8859-1" | "LATIN1" | "LATIN-1" | "US-ASCII" | "ASCII" => {
            Some(decode_iso_8859_1(bytes))
        }
        "WINDOWS-1252" | "CP1252" => Some(decode_windows_1252(bytes)),
        "UTF-16LE" => {
            let mut u16s = Vec::with_capacity(bytes.len() / 2);
            for chunk in bytes.chunks_exact(2) {
                u16s.push(u16::from_le_bytes([chunk[0], chunk[1]]));
            }
            Some(String::from_utf16_lossy(&u16s))
        }
        "UTF-16BE" => {
            let mut u16s = Vec::with_capacity(bytes.len() / 2);
            for chunk in bytes.chunks_exact(2) {
                u16s.push(u16::from_be_bytes([chunk[0], chunk[1]]));
            }
            Some(String::from_utf16_lossy(&u16s))
        }
        _ => None,
    }
}

/// Transcodes and normalizes a raw ASX byte stream into XML (`PreparseStream`).
pub fn preparse_stream(raw: &[u8]) -> VlcResult<String> {
    if raw.len() > MAX_ASX_STREAM_SIZE {
        return Err(VlcError::InvalidArg(format!(
            "ASX stream exceeds maximum size ({} > {})",
            raw.len(),
            MAX_ASX_STREAM_SIZE
        )));
    }

    let utf8_source = if let Some(encoding) = detect_xml_encoding(raw) {
        if encoding.eq_ignore_ascii_case("UTF-8") {
            String::from_utf8_lossy(raw).into_owned()
        } else {
            // Strip XML prologue to avoid double conversion after charset decoding.
            let body = if let Some(end_idx) = raw.windows(2).position(|w| w == b"?>") {
                &raw[end_idx + 2..]
            } else {
                raw
            };
            decode_charset(&encoding, body).ok_or_else(|| {
                VlcError::Unsupported(format!("unsupported ASX XML encoding: {encoding}"))
            })?
        }
    } else if let Ok(s) = std::str::from_utf8(raw) {
        s.to_string()
    } else {
        decode_windows_1252(raw)
    };

    Ok(asx_to_xml(&utf8_source))
}

/// Resolves an MRL relative to `base` (`ProcessMRL` from `modules/demux/playlist/playlist.c`).
pub fn process_mrl(mrl: &str, base: Option<&str>) -> String {
    let trimmed = mrl.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    // Windows UNC path (`\\server\share`) or drive letter (`C:\...`).
    if trimmed.starts_with("\\\\") {
        let rest = trimmed.trim_start_matches('\\').replace('\\', "/");
        return format!("file://{rest}");
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let norm = trimmed.replace('\\', "/");
        return format!("file:///{norm}");
    }

    // Already has a valid `scheme://`.
    if let Some(scheme_end) = trimmed.find("://") {
        let scheme = &trimmed[..scheme_end];
        if !scheme.is_empty()
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.' | b'/'))
        {
            return fixup_uri_spaces(trimmed);
        }
    }

    let Some(base_url) = base.filter(|b| !b.is_empty()) else {
        return fixup_uri_spaces(trimmed);
    };

    let Some(base_scheme_end) = base_url.find("://") else {
        return fixup_uri_spaces(trimmed);
    };
    let scheme = &base_url[..base_scheme_end];
    let after_scheme = &base_url[base_scheme_end + 3..];

    let (authority, base_path) = match after_scheme.find('/') {
        Some(slash) => (&after_scheme[..slash], &after_scheme[slash..]),
        None => (after_scheme, "/"),
    };

    let fixed = fixup_uri_spaces(trimmed);
    if fixed.starts_with("//") {
        return format!("{scheme}:{fixed}");
    }
    if fixed.starts_with('/') {
        return format!("{scheme}://{authority}{fixed}");
    }
    if fixed.starts_with('?') {
        let stripped = base_url.split(['?', '#']).next().unwrap_or(base_url);
        return format!("{stripped}{fixed}");
    }
    if fixed.starts_with('#') {
        let stripped = base_url.split('#').next().unwrap_or(base_url);
        return format!("{stripped}{fixed}");
    }

    let clean_base_path = base_path.split(['?', '#']).next().unwrap_or(base_path);
    let base_dir = match clean_base_path.rfind('/') {
        Some(pos) => &clean_base_path[..=pos],
        None => "/",
    };

    let (rel_path, suffix) = match fixed.find(['?', '#']) {
        Some(pos) => (&fixed[..pos], &fixed[pos..]),
        None => (fixed.as_str(), ""),
    };

    let combined = format!("{base_dir}{rel_path}");
    let normalized = normalize_uri_path(&combined);
    format!("{scheme}://{authority}{normalized}{suffix}")
}

fn fixup_uri_spaces(s: &str) -> String {
    if !s.contains(' ') {
        return s.to_string();
    }
    s.replace(' ', "%20")
}

fn normalize_uri_path(path: &str) -> String {
    let trailing_slash = path.ends_with('/');
    let mut stack: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            s => stack.push(s),
        }
    }
    let mut out = String::from("/");
    out.push_str(&stack.join("/"));
    if trailing_slash && !out.ends_with('/') {
        out.push('/');
    }
    out
}

fn process_entry(
    n_entry: &mut usize,
    reader: &mut AsxXmlReader,
    playlist: &mut AsxPlaylist,
) {
    let mut title: Option<String> = None;
    let mut artist: Option<String> = None;
    let mut copyright: Option<String> = None;
    let mut moreinfo: Option<String> = None;
    let mut description: Option<String> = None;

    let mut start: VlcTick = 0;
    let mut duration: VlcTick = INPUT_DURATION_UNSET;

    loop {
        let (node_type, node) = reader.next_node();
        if node_type == XmlNodeType::Error || node_type == XmlNodeType::None {
            break;
        }

        if node_type == XmlNodeType::StartElem {
            if node.eq_ignore_ascii_case("TITLE") {
                match read_element(reader) {
                    Some(v) => title = Some(v),
                    None => break,
                }
            } else if node.eq_ignore_ascii_case("AUTHOR") {
                match read_element(reader) {
                    Some(v) => artist = Some(v),
                    None => break,
                }
            } else if node.eq_ignore_ascii_case("COPYRIGHT") {
                match read_element(reader) {
                    Some(v) => copyright = Some(v),
                    None => break,
                }
            } else if node.eq_ignore_ascii_case("MOREINFO") {
                let mut href_val = None;
                while let Some((attr_name, attr_val)) = reader.next_attr() {
                    if attr_name.len() >= 4 && attr_name[..4].eq_ignore_ascii_case("HREF") {
                        href_val = Some(attr_val);
                        break;
                    }
                }
                let raw_info = match href_val {
                    Some(v) => v,
                    None => match read_element(reader) {
                        Some(v) => v,
                        None => break,
                    },
                };
                moreinfo = Some(xml_decode(&raw_info));
            } else if node.eq_ignore_ascii_case("ABSTRACT") {
                match read_element(reader) {
                    Some(v) => description = Some(v),
                    None => break,
                }
            } else if node.eq_ignore_ascii_case("DURATION") {
                match parse_time_attr(reader) {
                    Some(d) => duration = d,
                    None => break,
                }
            } else if node.eq_ignore_ascii_case("STARTTIME") {
                match parse_time_attr(reader) {
                    Some(s) => start = s,
                    None => break,
                }
            } else if node.eq_ignore_ascii_case("REF") {
                *n_entry += 1;

                if title.is_none() {
                    title = playlist.playlist_item.title.clone();
                }
                if artist.is_none() {
                    artist = playlist.playlist_item.artist.clone();
                }
                if copyright.is_none() {
                    copyright = playlist.playlist_item.copyright.clone();
                }
                if description.is_none() {
                    description = playlist.playlist_item.description.clone();
                }

                let mut href_val = None;
                while let Some((attr_name, attr_val)) = reader.next_attr() {
                    if attr_name.len() >= 4 && attr_name[..4].eq_ignore_ascii_case("HREF") {
                        href_val = Some(attr_val);
                        break;
                    }
                }
                let Some(raw_href) = href_val else {
                    break;
                };

                let decoded_href = xml_decode(&raw_href);
                let mrl = process_mrl(&decoded_href, Some(&playlist.base_url));
                let entry_name = match title.as_deref() {
                    Some(t) => format!("{}. {t}", *n_entry),
                    None => format!("{}.", *n_entry),
                };

                let mut options = Vec::new();
                if start != 0 {
                    options.push(format!(":start-time={}", sec_from_vlc_tick(start)));
                }
                if duration != 0 {
                    options.push(format!(
                        ":stop-time={}",
                        sec_from_vlc_tick(start.saturating_add(duration))
                    ));
                }

                let mut entry = AsxInputItem::new(mrl, Some(entry_name.clone()), duration);
                entry.options = options;
                entry.set_title(entry_name);
                if let Some(ref a) = artist {
                    entry.set_artist(a.clone());
                }
                if let Some(ref c) = copyright {
                    entry.set_copyright(c.clone());
                }
                if let Some(ref u) = moreinfo {
                    entry.set_url(u.clone());
                }
                if let Some(ref d) = description {
                    entry.set_description(d.clone());
                }
                if duration > 0 {
                    entry.duration = duration;
                }

                playlist.items.push(entry);
            }
        }

        if node_type == XmlNodeType::EndElem && node.eq_ignore_ascii_case("ENTRY") {
            break;
        }
    }
}

/// Parses an ASX playlist stream into an [`AsxPlaylist`] (`ReadDir`).
pub fn read_dir(
    raw: &[u8],
    playlist_url: &str,
    initial_meta: Option<&AsxInputItem>,
) -> VlcResult<AsxPlaylist> {
    if playlist_url.is_empty() {
        return Err(VlcError::Generic("missing playlist URL".into()));
    }

    let xml = preparse_stream(raw)?;
    let mut reader = AsxXmlReader::new(&xml);

    let mut playlist = AsxPlaylist {
        playlist_item: initial_meta.cloned().unwrap_or_default(),
        items: Vec::new(),
        base_url: playlist_url.to_string(),
    };

    let mut seen_root = false;
    let mut n_entry: usize = 0;

    loop {
        let (node_type, node) = reader.next_node();
        if node_type == XmlNodeType::Error || node_type == XmlNodeType::None {
            break;
        }

        if node_type == XmlNodeType::StartElem {
            if !seen_root {
                if node.eq_ignore_ascii_case("ASX") {
                    seen_root = true;
                } else {
                    return Err(VlcError::Generic(format!(
                        "invalid ASX root node: {node}"
                    )));
                }
            }

            if node.eq_ignore_ascii_case("TITLE") {
                let Some(val) = read_element(&mut reader) else {
                    break;
                };
                playlist.playlist_item.set_title(val);
            } else if node.eq_ignore_ascii_case("AUTHOR") {
                let Some(val) = read_element(&mut reader) else {
                    break;
                };
                playlist.playlist_item.set_artist(val);
            } else if node.eq_ignore_ascii_case("COPYRIGHT") {
                let Some(val) = read_element(&mut reader) else {
                    break;
                };
                playlist.playlist_item.set_copyright(val);
            } else if node.eq_ignore_ascii_case("MOREINFO") {
                let mut href_val = None;
                while let Some((attr_name, attr_val)) = reader.next_attr() {
                    if attr_name.len() >= 4 && attr_name[..4].eq_ignore_ascii_case("HREF") {
                        href_val = Some(attr_val);
                        break;
                    }
                }
                let raw_info = match href_val {
                    Some(v) => v,
                    None => match read_element(&mut reader) {
                        Some(v) => v,
                        None => break,
                    },
                };
                playlist.playlist_item.set_url(xml_decode(&raw_info));
            } else if node.eq_ignore_ascii_case("ABSTRACT") {
                let Some(val) = read_element(&mut reader) else {
                    break;
                };
                playlist.playlist_item.set_description(val);
            } else if node.eq_ignore_ascii_case("BASE") {
                let mut href_val = None;
                while let Some((attr_name, attr_val)) = reader.next_attr() {
                    if attr_name.len() >= 4 && attr_name[..4].eq_ignore_ascii_case("HREF") {
                        href_val = Some(attr_val);
                        break;
                    }
                }
                match href_val {
                    Some(v) => playlist.base_url = xml_decode(&v),
                    None => match read_element(&mut reader) {
                        Some(v) => playlist.base_url = v,
                        None => break,
                    },
                }
            } else if node.eq_ignore_ascii_case("ENTRYREF") {
                let mut href_val = None;
                while let Some((attr_name, attr_val)) = reader.next_attr() {
                    if attr_name.len() >= 4 && attr_name[..4].eq_ignore_ascii_case("HREF") {
                        href_val = Some(attr_val);
                        break;
                    }
                }
                let Some(raw_href) = href_val else {
                    break;
                };
                let decoded_href = xml_decode(&raw_href);
                let item = AsxInputItem::new(
                    decoded_href,
                    playlist.playlist_item.title.clone(),
                    INPUT_DURATION_UNSET,
                );
                playlist.items.push(item);
            } else if node.eq_ignore_ascii_case("ENTRY") {
                process_entry(&mut n_entry, &mut reader, &mut playlist);
            }
        }

        if node_type == XmlNodeType::EndElem && node.eq_ignore_ascii_case("ASX") {
            break;
        }
    }

    if !seen_root {
        return Err(VlcError::Generic("empty or invalid ASX document".into()));
    }

    Ok(playlist)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_import_detection_and_peek() {
        assert!(peek_asx(b"<ASX VERSION=\"3.0\">"));
        assert!(!peek_asx(b"<playlist>"));

        assert!(can_import_asx(Some("http://example.com/list.ASX?token=1"), None, b""));
        assert!(can_import_asx(Some("stream.wax"), None, b""));
        assert!(can_import_asx(Some("stream.wvx"), None, b""));
        assert!(can_import_asx(
            None,
            Some("video/x-ms-asf"),
            b"<asx version=\"3.0\">"
        ));
        assert!(!can_import_asx(
            None,
            Some("video/x-ms-asf"),
            b"not an asx file"
        ));
    }

    #[test]
    fn test_parse_time_formats() {
        assert_eq!(parse_time("00:01:30"), 90 * CLOCK_FREQ);
        assert_eq!(parse_time("01:02:03.5"), (3600 + 120 + 3) * CLOCK_FREQ + 500_000);
        assert_eq!(parse_time("00:00:05.25"), 5_250_000);
        assert_eq!(parse_time("45"), 45 * CLOCK_FREQ);
        assert_eq!(parse_time(".125"), 125_000);
    }

    #[test]
    fn test_asx_to_xml_and_entity_helpers() {
        assert!(is_xml_encoded("Tom &amp; Jerry &#x26; &#38;"));
        assert!(!is_xml_encoded("Tom & Jerry"));
        assert!(!is_xml_encoded("<tag>"));

        let raw = "<!-- skip me --><asx version=\"3.0\"><title>Rock & Roll</title><entry><ref href=\"http://a.test/?x=1&y=2\" /></entry></asx>";
        let xml = asx_to_xml(raw);
        assert!(!xml.contains("skip me"));
        assert!(xml.contains("<ASX VERSION=\"3.0\">"));
        assert!(xml.contains("<TITLE>Rock &amp; Roll</TITLE>"));
        assert!(xml.contains("HREF=\"http://a.test/?x=1&amp;y=2\""));
    }

    #[test]
    fn test_detect_encoding_and_read_dir_full_playlist() {
        let mut raw = Vec::new();
        raw.extend_from_slice(
            b"<?xml version='1.0' encoding='ISO-8859-1'?>\n\
            <asx version=\"3.0\">\n\
              <title>Caf\xe9 Hits</title>\n\
              <author>VLC Team</author>\n\
              <copyright>(c) 2025</copyright>\n\
              <moreinfo href=\"https://example.com/info?a=1&b=2\" />\n\
              <abstract>Demo playlist</abstract>\n\
              <base href=\"https://cdn.example.com/media/\" />\n\
              <entryref href=\"https://cdn.example.com/sub.asx\" />\n\
              <entry>\n\
                <title>First &amp; Best</title>\n\
                <starttime value=\"00:00:10\" />\n\
                <duration value=\"00:01:20.5\" />\n\
                <ref href=\"clips/intro 1.wmv\" />\n\
              </entry>\n\
              <entry>\n\
                <ref href=\"/fallback.asf\" />\n\
              </entry>\n\
            </asx>",
        );

        assert_eq!(detect_xml_encoding(&raw).as_deref(), Some("ISO-8859-1"));

        let playlist = read_dir(&raw, "https://example.com/list.asx", None).expect("valid ASX");
        assert_eq!(playlist.playlist_item.title.as_deref(), Some("Café Hits"));
        assert_eq!(playlist.playlist_item.artist.as_deref(), Some("VLC Team"));
        assert_eq!(
            playlist.playlist_item.url.as_deref(),
            Some("https://example.com/info?a=1&b=2")
        );
        assert_eq!(playlist.items.len(), 3);

        // ENTRYREF
        assert_eq!(playlist.items[0].uri, "https://cdn.example.com/sub.asx");
        assert_eq!(playlist.items[0].name.as_deref(), Some("Café Hits"));

        // First ENTRY
        let e1 = &playlist.items[1];
        assert_eq!(e1.uri, "https://cdn.example.com/media/clips/intro%201.wmv");
        assert_eq!(e1.title.as_deref(), Some("1. First & Best"));
        assert_eq!(e1.duration, 80_500_000);
        assert_eq!(e1.options, vec![":start-time=10", ":stop-time=90"]);

        // Second ENTRY inherits playlist metadata
        let e2 = &playlist.items[2];
        assert_eq!(e2.uri, "https://cdn.example.com/fallback.asf");
        assert_eq!(e2.title.as_deref(), Some("2. Café Hits"));
        assert_eq!(e2.artist.as_deref(), Some("VLC Team"));
        assert_eq!(e2.description.as_deref(), Some("Demo playlist"));
    }

    #[test]
    fn test_invalid_root_rejected() {
        let err = read_dir(b"<pls><title>Nope</title></pls>", "http://x/a.asx", None)
            .expect_err("non-ASX root must fail");
        assert!(matches!(err, VlcError::Generic(_)));
    }
}
