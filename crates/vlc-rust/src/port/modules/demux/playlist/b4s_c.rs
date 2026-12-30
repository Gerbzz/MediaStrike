//! Pure-Rust port of `videolan/vlc` `modules/demux/playlist/b4s.c`.
//!
//! B4S (Winamp 3 XML) playlist format importer.
//!
//! Upstream provenance:
//! - Source: `modules/demux/playlist/b4s.c`
//! - Copyright (C) 2005-2009 VLC authors and VideoLAN
//! - Author: Sigmund Augdal Helberg <dnumgis@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Expected file extension for B4S playlists (`stream_HasExtension(demux, ".b4s")`).
pub const B4S_EXTENSION: &str = ".b4s";

/// Expected root XML element name in a B4S playlist.
pub const B4S_ROOT_NODE: &str = "WinampXML";

/// Expected child XML element name under `<WinampXML>`.
pub const B4S_PLAYLIST_NODE: &str = "playlist";

/// Expected item XML element name under `<playlist>`.
pub const B4S_ENTRY_NODE: &str = "entry";

/// Diagnostic severity mirroring VLC `msg_Dbg`, `msg_Warn`, and `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum B4sLogLevel {
    Debug,
    Warn,
    Error,
}

/// Diagnostic message emitted during B4S playlist parsing.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct B4sDiagnostic {
    pub level: B4sLogLevel,
    pub message: String,
}

impl B4sDiagnostic {
    fn debug(message: impl Into<String>) -> Self {
        Self {
            level: B4sLogLevel::Debug,
            message: message.into(),
        }
    }

    fn warn(message: impl Into<String>) -> Self {
        Self {
            level: B4sLogLevel::Warn,
            message: message.into(),
        }
    }

    fn error(message: impl Into<String>) -> Self {
        Self {
            level: B4sLogLevel::Error,
            message: message.into(),
        }
    }
}

/// A parsed playlist entry mirroring VLC's `input_item_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct B4sInputItem {
    /// Entry MRL / URI (`Playstring` attribute after `vlc_xml_decode`).
    pub mrl: Option<String>,
    /// Display name / title (`<Name>` element).
    pub name: Option<String>,
    /// Currently playing string (`<Nowplaying>` element).
    pub now_playing: Option<String>,
    /// Genre string (`<Genre>` element).
    pub genre: Option<String>,
    /// Populated VLC metadata map (`title`, `now_playing`, `genre`).
    pub meta: VlcMeta,
}

impl B4sInputItem {
    /// Constructs a new `B4sInputItem` mirroring `input_item_New` + meta setters.
    pub fn new(
        mrl: Option<String>,
        name: Option<String>,
        now_playing: Option<String>,
        genre: Option<String>,
    ) -> Self {
        let mut meta = VlcMeta::new();
        if let Some(ref title) = name {
            meta.set("title", title.clone());
        }
        if let Some(ref now) = now_playing {
            meta.set("now_playing", now.clone());
        }
        if let Some(ref g) = genre {
            meta.set("genre", g.clone());
        }
        Self {
            mrl,
            name,
            now_playing,
            genre,
            meta,
        }
    }
}

/// Parsed B4S playlist container (`p_current_input` metadata + `p_subitems`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct B4sPlaylist {
    /// Playlist label from `<playlist label="...">`.
    pub label: Option<String>,
    /// Declared entry count from `<playlist num_entries="...">`.
    pub declared_entries: Option<i32>,
    /// Appended playlist entries (`p_subitems`).
    pub items: Vec<B4sInputItem>,
    /// Diagnostics emitted while parsing.
    pub diagnostics: Vec<B4sDiagnostic>,
}

/// Demuxer instance returned by [`import_b4s`], mirroring `Import_B4S`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct B4sDemuxer {
    source_name: String,
}

impl B4sDemuxer {
    /// Returns the source URI or path this demuxer was opened with.
    pub fn source_name(&self) -> &str {
        &self.source_name
    }

    /// Reads and parses a B4S playlist from UTF-8 text (`ReadDir`).
    pub fn read_dir(&self, input: &str) -> VlcResult<B4sPlaylist> {
        parse_b4s(input)
    }

    /// Reads and parses a B4S playlist from raw stream bytes (`ReadDir`).
    pub fn read_dir_bytes(&self, bytes: &[u8]) -> VlcResult<B4sPlaylist> {
        parse_b4s_bytes(bytes)
    }
}

/// Checks whether `uri_or_path` ends with `ext` (case-insensitive), mirroring
/// VLC's `stream_HasExtension`. Query strings (`?`) and fragments (`#`) are
/// stripped before checking the extension.
pub fn stream_has_extension(uri_or_path: &str, ext: &str) -> bool {
    let base = uri_or_path
        .split(['?', '#'])
        .next()
        .unwrap_or(uri_or_path);
    if base.len() < ext.len() {
        return false;
    }
    let split_idx = base.len() - ext.len();
    if !base.is_char_boundary(split_idx) {
        return false;
    }
    base[split_idx..].eq_ignore_ascii_case(ext)
}

/// Main module probe/import entry point mirroring `Import_B4S`.
///
/// Succeeds only when `uri_or_path` has the `.b4s` extension; otherwise returns
/// `Err(VlcError::Generic(...))` corresponding to `VLC_EGENERIC`.
pub fn import_b4s(uri_or_path: &str) -> VlcResult<B4sDemuxer> {
    if !stream_has_extension(uri_or_path, B4S_EXTENSION) {
        return Err(VlcError::Generic(format!(
            "stream does not have {B4S_EXTENSION} extension"
        )));
    }
    Ok(B4sDemuxer {
        source_name: uri_or_path.to_owned(),
    })
}

/// Checks whether a string consists solely of XML whitespace (`" \t\r\n"`),
/// mirroring `IsWhitespace` in `b4s.c`.
pub fn is_whitespace(s: &str) -> bool {
    s.bytes()
        .all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
}

/// Decodes standard XML entities (`&lt;`, `&gt;`, `&amp;`, `&quot;`, `&apos;`)
/// and numeric character references (`&#...;`, `&#x...;`), mirroring
/// `vlc_xml_decode`.
pub fn vlc_xml_decode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];
        if let Some(semi_idx) = after_amp.find(';') {
            let entity = &after_amp[..semi_idx];
            if let Some(decoded) = decode_xml_entity(entity) {
                out.push(decoded);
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

fn decode_xml_entity(entity: &str) -> Option<char> {
    match entity {
        "lt" => Some('<'),
        "gt" => Some('>'),
        "amp" => Some('&'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ if entity.starts_with("#x") || entity.starts_with("#X") => {
            let hex = &entity[2..];
            if hex.is_empty() {
                return None;
            }
            u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
        }
        _ if entity.starts_with('#') => {
            let dec = &entity[1..];
            if dec.is_empty() {
                return None;
            }
            dec.parse::<u32>().ok().and_then(char::from_u32)
        }
        _ => None,
    }
}

/// XML node token type produced by [`XmlReader`], mirroring `XML_READER_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum XmlNodeType {
    StartElem,
    EndElem,
    Text,
}

/// Minimal streaming XML pull reader mirroring VLC's `xml_reader_t`.
struct XmlReader<'a> {
    src: &'a str,
    pos: usize,
    depth: usize,
    pending_end: Option<String>,
    attrs: Vec<(String, String)>,
    attr_cursor: usize,
}

impl<'a> XmlReader<'a> {
    fn new(src: &'a str) -> Self {
        let pos = if src.starts_with('\u{FEFF}') {
            '\u{FEFF}'.len_utf8()
        } else {
            0
        };
        Self {
            src,
            pos,
            depth: 0,
            pending_end: None,
            attrs: Vec::new(),
            attr_cursor: 0,
        }
    }

    fn next_attr(&mut self) -> Option<(&str, &str)> {
        if self.attr_cursor >= self.attrs.len() {
            return None;
        }
        let (k, v) = &self.attrs[self.attr_cursor];
        self.attr_cursor += 1;
        Some((k.as_str(), v.as_str()))
    }

    fn next_node(&mut self) -> Result<Option<(XmlNodeType, String)>, String> {
        self.attrs.clear();
        self.attr_cursor = 0;

        if let Some(end_name) = self.pending_end.take() {
            self.depth = self.depth.saturating_sub(1);
            return Ok(Some((XmlNodeType::EndElem, end_name)));
        }

        loop {
            if self.pos >= self.src.len() {
                return Ok(None);
            }

            let rem = &self.src[self.pos..];
            if !rem.starts_with('<') {
                let next_lt = rem.find('<').unwrap_or(rem.len());
                let raw_text = &rem[..next_lt];
                self.pos += next_lt;
                if self.depth == 0 && is_whitespace(raw_text) {
                    continue;
                }
                let decoded = vlc_xml_decode(raw_text);
                return Ok(Some((XmlNodeType::Text, decoded)));
            }

            if rem.starts_with("<!--") {
                let after = &rem[4..];
                let end = after
                    .find("-->")
                    .ok_or_else(|| "unterminated XML comment".to_owned())?;
                self.pos += 4 + end + 3;
                continue;
            }

            if rem.starts_with("<?") {
                let after = &rem[2..];
                let end = after
                    .find("?>")
                    .ok_or_else(|| "unterminated XML processing instruction".to_owned())?;
                self.pos += 2 + end + 2;
                continue;
            }

            if rem.starts_with("<![CDATA[") {
                let after = &rem[9..];
                let end = after
                    .find("]]>")
                    .ok_or_else(|| "unterminated CDATA section".to_owned())?;
                let text = after[..end].to_owned();
                self.pos += 9 + end + 3;
                return Ok(Some((XmlNodeType::Text, text)));
            }

            if rem.starts_with("<!") {
                let end = self.find_tag_end(self.pos + 2)?;
                self.pos = end + 1;
                continue;
            }

            if rem.starts_with("</") {
                let tag_end = rem
                    .find('>')
                    .ok_or_else(|| "unterminated end tag".to_owned())?;
                let name = rem[2..tag_end].trim();
                if name.is_empty() {
                    return Err("empty end tag".to_owned());
                }
                self.pos += tag_end + 1;
                self.depth = self.depth.saturating_sub(1);
                return Ok(Some((XmlNodeType::EndElem, name.to_owned())));
            }

            // Start tag: `<name ...>` or `<name .../>`
            let tag_end = self.find_tag_end(self.pos + 1)?;
            let inside = &self.src[self.pos + 1..tag_end];
            self.pos = tag_end + 1;

            let trimmed_end = inside.trim_end();
            let (self_closing, body) = if let Some(stripped) = trimmed_end.strip_suffix('/') {
                (true, stripped)
            } else {
                (false, inside)
            };

            let (name, attrs) = parse_start_tag_body(body)?;
            self.attrs = attrs;
            self.depth += 1;
            if self_closing {
                self.pending_end = Some(name.clone());
            }
            return Ok(Some((XmlNodeType::StartElem, name)));
        }
    }

    fn find_tag_end(&self, start: usize) -> Result<usize, String> {
        let bytes = self.src.as_bytes();
        let mut i = start;
        let mut quote: Option<u8> = None;

        while i < bytes.len() {
            let b = bytes[i];
            match quote {
                Some(q) => {
                    if b == q {
                        quote = None;
                    }
                }
                None => match b {
                    b'"' | b'\'' => quote = Some(b),
                    b'>' => return Ok(i),
                    _ => {}
                },
            }
            i += 1;
        }

        Err("unterminated XML tag".to_owned())
    }
}

fn parse_start_tag_body(body: &str) -> Result<(String, Vec<(String, String)>), String> {
    let body = body.trim();
    if body.is_empty() {
        return Err("empty start tag".to_owned());
    }

    let name_end = body
        .find(|c: char| c.is_ascii_whitespace())
        .unwrap_or(body.len());
    let name = body[..name_end].to_owned();
    let mut rest = body[name_end..].trim_start();
    let mut attrs = Vec::new();

    while !rest.is_empty() {
        let eq_idx = rest
            .find('=')
            .ok_or_else(|| format!("malformed attribute in <{name}>"))?;
        let attr_name = rest[..eq_idx].trim();
        if attr_name.is_empty() {
            return Err(format!("empty attribute name in <{name}>"));
        }
        rest = rest[eq_idx + 1..].trim_start();

        let quote_char = rest
            .chars()
            .next()
            .filter(|&c| c == '"' || c == '\'')
            .ok_or_else(|| format!("unquoted attribute value for {attr_name} in <{name}>"))?;
        let after_open = &rest[quote_char.len_utf8()..];
        let close_idx = after_open
            .find(quote_char)
            .ok_or_else(|| format!("unterminated attribute value for {attr_name} in <{name}>"))?;
        let attr_val = &after_open[..close_idx];
        attrs.push((attr_name.to_owned(), attr_val.to_owned()));
        rest = after_open[close_idx + quote_char.len_utf8()..].trim_start();
    }

    Ok((name, attrs))
}

/// Parses a B4S playlist from raw bytes (`ReadDir` stream entry point).
///
/// Uses UTF-8 directly when valid, and falls back to ISO-8859-1 byte-to-char
/// decoding for legacy non-UTF-8 Winamp playlists.
pub fn parse_b4s_bytes(bytes: &[u8]) -> VlcResult<B4sPlaylist> {
    match std::str::from_utf8(bytes) {
        Ok(text) => parse_b4s(text),
        Err(_) => {
            let latin1: String = bytes.iter().map(|&b| b as char).collect();
            parse_b4s(&latin1)
        }
    }
}

/// Parses a B4S XML playlist string, porting `ReadDir` from `b4s.c`.
pub fn parse_b4s(input: &str) -> VlcResult<B4sPlaylist> {
    let mut reader = XmlReader::new(input);
    let mut playlist = B4sPlaylist::default();

    // Check root node: first non-skipped node must be <WinampXML>.
    let root_name = match reader.next_node() {
        Ok(Some((XmlNodeType::StartElem, name))) => name,
        Ok(_) | Err(_) => {
            return Err(VlcError::Generic("invalid file (no root node)".to_owned()));
        }
    };

    if root_name != B4S_ROOT_NODE {
        return Err(VlcError::Generic(format!(
            "invalid root node: {root_name}"
        )));
    }

    // Skip until 1st child StartElem node (must be <playlist>).
    let child_name = loop {
        match reader.next_node() {
            Ok(Some((XmlNodeType::StartElem, name))) => break name,
            Ok(Some(_)) => continue,
            Ok(None) | Err(_) => {
                return Err(VlcError::Generic("invalid file (no child node)".to_owned()));
            }
        }
    };

    if child_name != B4S_PLAYLIST_NODE {
        return Err(VlcError::Generic(format!(
            "invalid child node {child_name}"
        )));
    }

    // Read <playlist> attributes.
    while let Some((attr, value)) = reader.next_attr() {
        if attr == "num_entries" {
            let count = parse_c_atoi(value);
            playlist.declared_entries = Some(count);
            playlist
                .diagnostics
                .push(B4sDiagnostic::debug(format!("playlist has {count} entries")));
        } else if attr == "label" {
            playlist.label = Some(vlc_xml_decode(value));
        } else {
            playlist.diagnostics.push(B4sDiagnostic::warn(format!(
                "stray attribute {attr} with value {value} in element <playlist>"
            )));
        }
    }

    // State for currently open element and active <entry> item.
    let mut elname: Option<String> = None;
    let mut mrl: Option<String> = None;
    let mut title: Option<String> = None;
    let mut genre: Option<String> = None;
    let mut now: Option<String> = None;
    let mut listeners: Option<String> = None;
    let mut bitrate: Option<String> = None;

    loop {
        let (node_type, node) = match reader.next_node() {
            Ok(Some(pair)) => pair,
            Ok(None) => break,
            Err(_) => {
                // Mirrors `b4s.c`: warn on mid-stream XML error and return items
                // parsed so far (`i_ret = 0; /* Needed for correct operation of go back */`).
                playlist
                    .diagnostics
                    .push(B4sDiagnostic::warn("error while parsing data"));
                break;
            }
        };

        match node_type {
            XmlNodeType::StartElem => {
                let current = node;
                while let Some((attr, value)) = reader.next_attr() {
                    if current == B4S_ENTRY_NODE && attr == "Playstring" {
                        mrl = Some(value.to_owned());
                    } else {
                        playlist.diagnostics.push(B4sDiagnostic::warn(format!(
                            "unexpected attribute {attr} in <{current}>"
                        )));
                    }
                }
                elname = Some(current);
            }
            XmlNodeType::Text => {
                let Some(ref current) = elname else {
                    continue;
                };
                if is_whitespace(&node) {
                    continue;
                }
                match current.as_str() {
                    "Name" => title = Some(node),
                    "Genre" => genre = Some(node),
                    "Nowplaying" => now = Some(node),
                    "Listeners" => listeners = Some(node),
                    "Bitrate" => bitrate = Some(node),
                    other => {
                        playlist.diagnostics.push(B4sDiagnostic::warn(format!(
                            "unexpected text in element <{other}>"
                        )));
                    }
                }
            }
            XmlNodeType::EndElem => {
                if node == B4S_ENTRY_NODE {
                    let decoded_mrl = mrl.take().map(|s| vlc_xml_decode(&s));
                    let item_title = title.take();
                    let item_now = now.take();
                    let item_genre = genre.take();

                    if listeners.take().is_some() {
                        playlist
                            .diagnostics
                            .push(B4sDiagnostic::error("Unsupported meta listeners"));
                    }
                    if bitrate.take().is_some() {
                        playlist
                            .diagnostics
                            .push(B4sDiagnostic::error("Unsupported meta bitrate"));
                    }

                    playlist.items.push(B4sInputItem::new(
                        decoded_mrl,
                        item_title,
                        item_now,
                        item_genre,
                    ));
                }
                elname = None;
            }
        }
    }

    Ok(playlist)
}

/// Parses an integer like C `atoi()` (leading whitespace, optional sign, digits).
fn parse_c_atoi(s: &str) -> i32 {
    let trimmed = s.trim_start();
    let mut chars = trimmed.chars().peekable();
    let mut sign: i32 = 1;
    if let Some(&c) = chars.peek() {
        if c == '-' {
            sign = -1;
            chars.next();
        } else if c == '+' {
            chars.next();
        }
    }
    let mut acc: i64 = 0;
    for c in chars {
        if let Some(d) = c.to_digit(10) {
            acc = acc.saturating_mul(10).saturating_add(d as i64);
        } else {
            break;
        }
    }
    (acc * sign as i64).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_b4s_checks_extension_case_insensitively() {
        assert!(import_b4s("file:///music/favorites.b4s").is_ok());
        assert!(import_b4s("https://example.com/list.B4S?token=123").is_ok());
        assert!(import_b4s("file:///music/favorites.m3u").is_err());
        assert!(import_b4s("file:///music/b4s").is_err());
    }

    #[test]
    fn parse_b4s_full_playlist_and_xml_decode() {
        let xml = r#"<?xml version="1.0" encoding='UTF-8' standalone="yes"?>
<WinampXML>
<!-- Generated by: Nullsoft Winamp3 -->
<playlist num_entries="2" label="Road Trip &amp; Chill">
  <entry Playstring="file:///C:/Music/Track%201.mp3?a=1&amp;b=2">
    <Name>Track One</Name>
    <Genre>Rock</Genre>
    <Nowplaying>Live Set</Nowplaying>
  </entry>
  <entry Playstring="http://stream.example.org:8000/radio">
    <Name>Example Radio</Name>
    <Listeners>42</Listeners>
    <Bitrate>128</Bitrate>
  </entry>
</playlist>
</WinampXML>
"#;

        let demuxer = import_b4s("playlist.b4s").expect("valid .b4s extension");
        let parsed = demuxer.read_dir(xml).expect("valid b4s playlist");

        assert_eq!(parsed.label.as_deref(), Some("Road Trip & Chill"));
        assert_eq!(parsed.declared_entries, Some(2));
        assert_eq!(parsed.items.len(), 2);

        assert_eq!(
            parsed.items[0].mrl.as_deref(),
            Some("file:///C:/Music/Track%201.mp3?a=1&b=2")
        );
        assert_eq!(parsed.items[0].name.as_deref(), Some("Track One"));
        assert_eq!(parsed.items[0].genre.as_deref(), Some("Rock"));
        assert_eq!(parsed.items[0].now_playing.as_deref(), Some("Live Set"));
        assert_eq!(parsed.items[0].meta.get("title"), Some("Track One"));
        assert_eq!(parsed.items[0].meta.get("genre"), Some("Rock"));
        assert_eq!(parsed.items[0].meta.get("now_playing"), Some("Live Set"));

        assert_eq!(
            parsed.items[1].mrl.as_deref(),
            Some("http://stream.example.org:8000/radio")
        );
        assert!(parsed.diagnostics.iter().any(|d| {
            d.level == B4sLogLevel::Error && d.message == "Unsupported meta listeners"
        }));
        assert!(parsed.diagnostics.iter().any(|d| {
            d.level == B4sLogLevel::Error && d.message == "Unsupported meta bitrate"
        }));
    }

    #[test]
    fn reject_invalid_root_and_child_nodes() {
        let bad_root = "<NotWinamp><playlist/></NotWinamp>";
        assert!(parse_b4s(bad_root).is_err());

        let no_child = "<WinampXML></WinampXML>";
        assert!(parse_b4s(no_child).is_err());

        let bad_child = "<WinampXML><other/></WinampXML>";
        assert!(parse_b4s(bad_child).is_err());
    }

    #[test]
    fn partial_parse_recovers_on_truncated_xml() {
        let truncated = r#"<?xml version="1.0"?>
<WinampXML>
<playlist num_entries="2">
  <entry Playstring="http://example.com/1.ogg">
    <Name>First</Name>
  </entry>
  <entry Playstring="http://example.com/2.ogg"#;

        let parsed = parse_b4s(truncated).expect("truncated stream yields partial items");
        assert_eq!(parsed.items.len(), 1);
        assert_eq!(
            parsed.items[0].mrl.as_deref(),
            Some("http://example.com/1.ogg")
        );
        assert!(parsed.diagnostics.iter().any(|d| {
            d.level == B4sLogLevel::Warn && d.message == "error while parsing data"
        }));
    }

    #[test]
    fn xml_decode_and_whitespace_helpers() {
        assert!(is_whitespace(""));
        assert!(is_whitespace(" \t\r\n "));
        assert!(!is_whitespace(" a "));

        assert_eq!(
            vlc_xml_decode("&lt;tag&gt; &amp; &quot;hi&quot; &apos;ok&apos; &#65;&#x42;"),
            "<tag> & \"hi\" 'ok' AB"
        );
        assert_eq!(vlc_xml_decode("&unknown; &; &#;"), "&unknown; &; &#;");
    }
}
