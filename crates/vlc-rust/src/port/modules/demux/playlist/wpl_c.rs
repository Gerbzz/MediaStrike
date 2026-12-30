//! Pure-Rust port of `videolan/vlc` `modules/demux/playlist/wpl.c`
//! (Windows Media Player WPL / Zune ZPL playlist demuxer).
//!
//! Probes `.wpl` / `.zpl` streams for a root `<smil>` element within the first
//! 2048 bytes and parses `<head>` metadata (`<title>`, `<meta>`) and `<body>/<seq>/<media>`
//! playlist items using a self-contained streaming XML pull reader.
//!
//! Upstream provenance:
//! - Source: `modules/demux/playlist/wpl.c`
//! - Copyright (C) 2015 VLC authors and VideoLAN
//! - Author: Hugo Beauzée-Luyssen <hugo@beauzee.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::BTreeMap;

use crate::prelude::*;

/// Primary file extension recognized by `Import_WPL` (case-insensitive).
pub const WPL_EXTENSION: &str = ".wpl";

/// Secondary Zune playlist extension recognized by `Import_WPL` (case-insensitive).
pub const ZPL_EXTENSION: &str = ".zpl";

/// Number of leading bytes peeked by `Import_WPL` when probing for `<smil>`.
pub const WPL_PEEK_MAX_BYTES: usize = 2048;

/// Info category used for `TotalDuration` (`_("Playlist")`).
pub const WPL_INFO_CATEGORY_PLAYLIST: &str = "Playlist";

/// Info field name used for `TotalDuration` (`_("Total duration")`).
pub const WPL_INFO_TOTAL_DURATION: &str = "Total duration";

/// XML node kind returned by [`XmlReader::next_node`], mirroring `vlc_xml.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum XmlNodeKind {
    None = 0,
    StartElem = 1,
    EndElem = 2,
    Text = 3,
}

/// Attribute pair on the current XML start element.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XmlAttr {
    pub name: String,
    pub value: String,
}

/// Minimal streaming XML pull reader mirroring `xml_reader_t` (`vlc_xml.h`).
#[derive(Debug, Clone)]
pub struct XmlReader<'a> {
    src: &'a str,
    pos: usize,
    attrs: Vec<XmlAttr>,
    attr_cursor: usize,
    empty_element: bool,
}

impl<'a> XmlReader<'a> {
    /// Creates a new streaming XML reader over UTF-8 text (stripping any leading BOM).
    pub fn new(input: &'a str) -> Self {
        let src = input.strip_prefix('\u{FEFF}').unwrap_or(input);
        Self {
            src,
            pos: 0,
            attrs: Vec::new(),
            attr_cursor: 0,
            empty_element: false,
        }
    }

    /// Mirrors `xml_ReaderIsEmptyElement(p_reader) == 1`.
    pub fn is_empty_element(&self) -> bool {
        self.empty_element
    }

    /// Mirrors `xml_ReaderNextAttr(p_reader, &psz_value)`.
    pub fn next_attr(&mut self) -> Option<(&str, &str)> {
        let attr = self.attrs.get(self.attr_cursor)?;
        self.attr_cursor += 1;
        Some((attr.name.as_str(), attr.value.as_str()))
    }

    /// Mirrors `xml_ReaderNextNode(p_reader, &psz_name)`.
    ///
    /// Returns `Ok(None)` at EOF (`XML_READER_NONE`), `Ok(Some((kind, value)))` for
    /// start elements, end elements, and non-whitespace text/CDATA nodes, or `Err`
    /// on malformed XML (`XML_READER_ERROR`).
    pub fn next_node(&mut self) -> VlcResult<Option<(XmlNodeKind, String)>> {
        self.attrs.clear();
        self.attr_cursor = 0;
        self.empty_element = false;

        loop {
            if self.pos >= self.src.len() {
                return Ok(None);
            }

            let rest = &self.src[self.pos..];
            if rest.starts_with('<') {
                if rest.starts_with("<!--") {
                    let Some(end) = rest[4..].find("-->") else {
                        return Err(VlcError::Generic("unterminated XML comment".to_string()));
                    };
                    self.pos += 4 + end + 3;
                    continue;
                }

                if rest.starts_with("<![CDATA[") {
                    let Some(end) = rest[9..].find("]]>") else {
                        return Err(VlcError::Generic("unterminated CDATA section".to_string()));
                    };
                    let text = &rest[9..9 + end];
                    self.pos += 9 + end + 3;
                    if !text.chars().all(char::is_whitespace) {
                        return Ok(Some((XmlNodeKind::Text, text.to_string())));
                    }
                    continue;
                }

                if rest.starts_with("<?") {
                    let Some(end) = rest[2..].find("?>") else {
                        return Err(VlcError::Generic(
                            "unterminated XML processing instruction".to_string(),
                        ));
                    };
                    self.pos += 2 + end + 2;
                    continue;
                }

                if rest.starts_with("<!") {
                    let advance = skip_xml_declaration(rest)?;
                    self.pos += advance;
                    continue;
                }

                if rest.starts_with("</") {
                    let (name, advance) = parse_end_element(rest)?;
                    self.pos += advance;
                    return Ok(Some((XmlNodeKind::EndElem, name)));
                }

                let (name, attrs, empty, advance) = parse_start_element(rest)?;
                self.pos += advance;
                self.attrs = attrs;
                self.attr_cursor = 0;
                self.empty_element = empty;
                return Ok(Some((XmlNodeKind::StartElem, name)));
            }

            let next_lt = rest.find('<').unwrap_or(rest.len());
            let raw_text = &rest[..next_lt];
            self.pos += next_lt;

            if raw_text.chars().all(char::is_whitespace) {
                continue;
            }
            return Ok(Some((XmlNodeKind::Text, xml_unescape(raw_text))));
        }
    }
}

fn is_xml_name_char(c: char) -> bool {
    !c.is_whitespace() && !matches!(c, '>' | '/' | '=' | '<' | '"' | '\'')
}

fn skip_xml_declaration(rest: &str) -> VlcResult<usize> {
    let bytes = rest.as_bytes();
    let mut i = 2;
    let mut quote: Option<u8> = None;
    let mut bracket_depth: usize = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = quote {
            if b == q {
                quote = None;
            }
        } else {
            match b {
                b'"' | b'\'' => quote = Some(b),
                b'[' => bracket_depth += 1,
                b']' => bracket_depth = bracket_depth.saturating_sub(1),
                b'>' if bracket_depth == 0 => return Ok(i + 1),
                _ => {}
            }
        }
        i += 1;
    }

    Err(VlcError::Generic("unterminated XML declaration".to_string()))
}

fn parse_end_element(rest: &str) -> VlcResult<(String, usize)> {
    let after_slash = &rest[2..];
    let name_len = after_slash
        .find(|c: char| !is_xml_name_char(c))
        .unwrap_or(after_slash.len());
    if name_len == 0 {
        return Err(VlcError::Generic("empty XML closing tag name".to_string()));
    }
    let name = after_slash[..name_len].to_string();
    let mut idx = 2 + name_len;
    let tail = &rest[idx..];
    let ws = tail
        .find(|c: char| !c.is_whitespace())
        .unwrap_or(tail.len());
    idx += ws;
    if !rest[idx..].starts_with('>') {
        return Err(VlcError::Generic(format!(
            "expected '>' after closing tag </{name}>"
        )));
    }
    Ok((name, idx + 1))
}

fn parse_start_element(rest: &str) -> VlcResult<(String, Vec<XmlAttr>, bool, usize)> {
    let after_lt = &rest[1..];
    let name_len = after_lt
        .find(|c: char| !is_xml_name_char(c))
        .unwrap_or(after_lt.len());
    if name_len == 0 {
        return Err(VlcError::Generic("empty XML start tag name".to_string()));
    }
    let name = after_lt[..name_len].to_string();
    let mut idx = 1 + name_len;
    let mut attrs = Vec::new();

    loop {
        let ws = rest[idx..]
            .find(|c: char| !c.is_whitespace())
            .unwrap_or(rest.len() - idx);
        idx += ws;
        if idx >= rest.len() {
            return Err(VlcError::Generic(format!(
                "unterminated XML start tag <{name}>"
            )));
        }

        if rest[idx..].starts_with("/>") {
            return Ok((name, attrs, true, idx + 2));
        }
        if rest[idx..].starts_with('>') {
            return Ok((name, attrs, false, idx + 1));
        }

        let attr_len = rest[idx..]
            .find(|c: char| !is_xml_name_char(c))
            .unwrap_or(rest.len() - idx);
        if attr_len == 0 {
            return Err(VlcError::Generic(format!(
                "invalid attribute name in <{name}>"
            )));
        }
        let attr_name = rest[idx..idx + attr_len].to_string();
        idx += attr_len;

        let ws_eq = rest[idx..]
            .find(|c: char| !c.is_whitespace())
            .unwrap_or(rest.len() - idx);
        idx += ws_eq;
        if !rest[idx..].starts_with('=') {
            return Err(VlcError::Generic(format!(
                "expected '=' after attribute {attr_name} in <{name}>"
            )));
        }
        idx += 1;

        let ws_val = rest[idx..]
            .find(|c: char| !c.is_whitespace())
            .unwrap_or(rest.len() - idx);
        idx += ws_val;

        let Some(quote) = rest[idx..].chars().next().filter(|&c| c == '"' || c == '\'') else {
            return Err(VlcError::Generic(format!(
                "expected quoted value for attribute {attr_name} in <{name}>"
            )));
        };
        idx += quote.len_utf8();

        let Some(rel_end) = rest[idx..].find(quote) else {
            return Err(VlcError::Generic(format!(
                "unterminated attribute value for {attr_name} in <{name}>"
            )));
        };
        let raw_val = &rest[idx..idx + rel_end];
        attrs.push(XmlAttr {
            name: attr_name,
            value: xml_unescape(raw_val),
        });
        idx += rel_end + quote.len_utf8();
    }
}

fn xml_unescape(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after_amp = &rest[amp + 1..];
        if let Some(semi) = after_amp.find(';') {
            let entity = &after_amp[..semi];
            if let Some(decoded) = decode_xml_entity(entity) {
                out.push(decoded);
                rest = &after_amp[semi + 1..];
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
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ if entity.starts_with("#x") || entity.starts_with("#X") => {
            let code = u32::from_str_radix(&entity[2..], 16).ok()?;
            char::from_u32(code)
        }
        _ if entity.starts_with('#') => {
            let code = entity[1..].parse::<u32>().ok()?;
            char::from_u32(code)
        }
        _ => None,
    }
}

/// Minimal representation of a VLC `input_item_t` manipulated by `wpl.c`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: Option<String>,
    pub meta: VlcMeta,
    pub info: BTreeMap<(String, String), String>,
}

impl InputItem {
    /// Mirrors `input_item_New(psz_uri, psz_name)`.
    pub fn new(uri: impl Into<String>, name: Option<&str>) -> Self {
        Self {
            uri: uri.into(),
            name: name.map(ToString::to_string),
            meta: VlcMeta::new(),
            info: BTreeMap::new(),
        }
    }

    /// Mirrors `input_item_SetTitle`.
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.meta.set("title", title);
    }

    /// Mirrors `input_item_SetPublisher`.
    pub fn set_publisher(&mut self, publisher: impl Into<String>) {
        self.meta.set("publisher", publisher);
    }

    /// Mirrors `input_item_SetRating`.
    pub fn set_rating(&mut self, rating: impl Into<String>) {
        self.meta.set("rating", rating);
    }

    /// Mirrors `input_item_SetGenre`.
    pub fn set_genre(&mut self, genre: impl Into<String>) {
        self.meta.set("genre", genre);
    }

    /// Mirrors `input_item_AddInfo`.
    pub fn add_info(
        &mut self,
        category: impl Into<String>,
        name: impl Into<String>,
        value: impl Into<String>,
    ) {
        self.info
            .insert((category.into(), name.into()), value.into());
    }

    /// Retrieves an info entry previously attached via [`InputItem::add_info`].
    pub fn get_info(&self, category: &str, name: &str) -> Option<&str> {
        self.info
            .get(&(category.to_string(), name.to_string()))
            .map(String::as_str)
    }
}

/// Minimal representation of `input_item_node_t` collecting parsed playlist items.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InputItemNode {
    pub items: Vec<InputItem>,
}

impl InputItemNode {
    /// Creates an empty playlist item node.
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Mirrors `input_item_node_AppendItem(p_node, p_item)`.
    pub fn append_item(&mut self, item: InputItem) {
        self.items.push(item);
    }
}

/// Stream descriptor passed into [`import_wpl`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct WplStream<'a> {
    pub filepath: Option<&'a str>,
    pub url: Option<&'a str>,
    pub data: &'a [u8],
}

/// Supported `PlaylistControl` queries for a WPL playlist demuxer.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PlaylistControlQuery {
    IsPlaylist,
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
}

/// Opened WPL playlist demuxer instance returned by [`import_wpl`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WplDemux {
    url: Option<String>,
    content: String,
    diagnostics: Vec<String>,
}

impl WplDemux {
    /// Probes and opens a WPL/ZPL stream (`Import_WPL`).
    pub fn open(stream: &WplStream<'_>) -> VlcResult<Self> {
        import_wpl(stream)
    }

    /// Returns the base URL of the playlist stream (`p_demux->psz_url`).
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// Returns diagnostic log messages recorded during probing and demuxing.
    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }

    /// Parses the WPL `<smil>` document (`Demux`), updating `current_item` metadata
    /// from `<head>` and appending `<media>` items from `<body>/<seq>` to `node`.
    pub fn demux(
        &mut self,
        current_item: &mut InputItem,
        node: &mut InputItemNode,
    ) -> VlcResult<()> {
        let mut reader = XmlReader::new(&self.content);
        demux_reader(
            &mut reader,
            self.url.as_deref(),
            current_item,
            node,
            &mut self.diagnostics,
        )
    }

    /// Handles playlist stream control queries (`PlaylistControl`).
    pub fn control(&self, query: PlaylistControlQuery) -> VlcResult<VlcValue> {
        playlist_control(query)
    }

    /// Mirrors `Close_WPL(vlc_object_t *)` by releasing the demuxer state.
    pub fn close(self) {}
}

/// Mirrors `StreamLocation(const stream_t *s)`: returns `filepath` if present,
/// otherwise falls back to `url`.
pub fn stream_location<'a>(stream: &WplStream<'a>) -> Option<&'a str> {
    stream.filepath.or(stream.url)
}

/// Mirrors `stream_HasExtension(p_demux, ext)` case-insensitively.
pub fn stream_has_extension(stream: &WplStream<'_>, ext: &str) -> bool {
    let Some(loc) = stream_location(stream) else {
        return false;
    };
    let loc_bytes = loc.as_bytes();
    let ext_bytes = ext.as_bytes();
    if loc_bytes.len() < ext_bytes.len() {
        return false;
    }
    loc_bytes[loc_bytes.len() - ext_bytes.len()..].eq_ignore_ascii_case(ext_bytes)
}

/// Mirrors `Import_WPL(vlc_object_t *p_this)`.
///
/// Validates:
/// 1. Stream location ends with `.wpl` or `.zpl` (case-insensitive).
/// 2. Stream contains at least 1 byte (up to [`WPL_PEEK_MAX_BYTES`] peeked).
/// 3. The first XML element in the peeked prefix is `<smil>` (case-insensitive).
pub fn import_wpl(stream: &WplStream<'_>) -> VlcResult<WplDemux> {
    if !stream_has_extension(stream, WPL_EXTENSION) && !stream_has_extension(stream, ZPL_EXTENSION)
    {
        return Err(VlcError::Generic(
            "stream does not have .wpl or .zpl extension".to_string(),
        ));
    }

    if stream.data.is_empty() {
        return Err(VlcError::Generic("empty WPL stream".to_string()));
    }

    let peek_len = stream.data.len().min(WPL_PEEK_MAX_BYTES);
    let peek_cow = String::from_utf8_lossy(&stream.data[..peek_len]);
    let mut probe_reader = XmlReader::new(&peek_cow);

    match probe_reader.next_node() {
        Ok(Some((XmlNodeKind::StartElem, name))) if name.eq_ignore_ascii_case("smil") => {}
        _ => {
            return Err(VlcError::Generic(
                "Invalid WPL playlist. Root element should have been <smil>".to_string(),
            ));
        }
    }

    let content = std::str::from_utf8(stream.data)
        .map_err(|e| VlcError::InvalidArg(format!("WPL stream is not valid UTF-8: {e}")))?
        .to_string();

    Ok(WplDemux {
        url: stream.url.or(stream.filepath).map(ToString::to_string),
        content,
        diagnostics: vec!["Found valid WPL playlist".to_string()],
    })
}

/// Mirrors `Close_WPL(vlc_object_t *p_this)`.
pub fn close_wpl(demux: WplDemux) {
    demux.close();
}

/// Mirrors `consume_tag(xml_reader_t *p_reader, char const *psz_tag)`.
pub fn consume_tag(reader: &mut XmlReader<'_>, tag: &str) -> VlcResult<()> {
    if reader.is_empty_element() {
        return Ok(());
    }

    let mut depth: isize = 0;
    while let Some((kind, name)) = reader.next_node()? {
        if kind == XmlNodeKind::EndElem && name.eq_ignore_ascii_case(tag) {
            depth -= 1;
            if depth < 0 {
                return Ok(());
            }
        } else if kind == XmlNodeKind::StartElem
            && name.eq_ignore_ascii_case(tag)
            && !reader.is_empty_element()
        {
            depth += 1;
        }
    }

    Err(VlcError::Generic(format!(
        "unexpected EOF while consuming <{tag}>"
    )))
}

fn c_atoll(s: &str) -> i64 {
    let trimmed = s.trim_start();
    let (neg, digits_start) = if let Some(rest) = trimmed.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = trimmed.strip_prefix('+') {
        (false, rest)
    } else {
        (false, trimmed)
    };

    let len = digits_start
        .bytes()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if len == 0 {
        return 0;
    }

    let mut acc: i64 = 0;
    for &b in &digits_start.as_bytes()[..len] {
        let digit = (b - b'0') as i64;
        acc = if neg {
            acc.saturating_mul(10).saturating_sub(digit)
        } else {
            acc.saturating_mul(10).saturating_add(digit)
        };
    }
    acc
}

/// Mirrors `parse_meta(stream_t *p_demux, input_item_t *p_input)`.
fn parse_meta(reader: &mut XmlReader<'_>, input: &mut InputItem, diagnostics: &mut Vec<String>) {
    let empty = reader.is_empty_element();
    let mut meta_name: Option<String> = None;
    let mut meta_content: Option<String> = None;

    while let Some((attr, value)) = reader.next_attr() {
        if attr.eq_ignore_ascii_case("name") && meta_name.is_none() {
            meta_name = Some(value.to_string());
        } else if attr.eq_ignore_ascii_case("content") && meta_content.is_none() {
            meta_content = Some(value.to_string());
        }

        if meta_name.is_some() && meta_content.is_some() {
            break;
        }
    }

    if !empty {
        let _ = consume_tag(reader, "meta");
    }

    let (Some(name), Some(content)) = (meta_name, meta_content) else {
        return;
    };

    if name.eq_ignore_ascii_case("TotalDuration") {
        let duration = c_atoll(&content);
        input.add_info(
            WPL_INFO_CATEGORY_PLAYLIST,
            WPL_INFO_TOTAL_DURATION,
            duration.to_string(),
        );
    } else if name.eq_ignore_ascii_case("Author") {
        input.set_publisher(content);
    } else if name.eq_ignore_ascii_case("Rating") {
        input.set_rating(content);
    } else if name.eq_ignore_ascii_case("Genre") {
        input.set_genre(content);
    } else {
        diagnostics.push(format!("ignoring unknown meta-attribute {name}"));
    }
}

/// Mirrors `parse_title_element(stream_t *p_demux, input_item_t *p_input)`.
fn parse_title_element(reader: &mut XmlReader<'_>, input: &mut InputItem) -> VlcResult<()> {
    if reader.is_empty_element() {
        return Ok(());
    }

    match reader.next_node() {
        Ok(Some((XmlNodeKind::Text, title))) => {
            input.set_title(title);
            let _ = consume_tag(reader, "title");
            Ok(())
        }
        _ => Err(VlcError::Generic(
            "expected text node inside <title>".to_string(),
        )),
    }
}

/// Mirrors `read_head(stream_t *p_demux, input_item_t *p_input)`.
fn read_head(reader: &mut XmlReader<'_>, input: &mut InputItem, diagnostics: &mut Vec<String>) {
    while let Ok(Some((kind, name))) = reader.next_node() {
        if kind == XmlNodeKind::EndElem && name.eq_ignore_ascii_case("head") {
            break;
        }

        if kind == XmlNodeKind::StartElem {
            if name.eq_ignore_ascii_case("meta") {
                parse_meta(reader, input, diagnostics);
                continue;
            }

            if name.eq_ignore_ascii_case("title") {
                if parse_title_element(reader, input).is_err() {
                    break;
                }
                continue;
            }

            diagnostics.push(format!("skipping unknown tag <{name}> in <head>"));
            let _ = consume_tag(reader, &name);
        }
    }
}

/// Mirrors `read_body(stream_t *p_demux, input_item_node_t *p_node)`.
fn read_body(
    reader: &mut XmlReader<'_>,
    base_url: Option<&str>,
    node: &mut InputItemNode,
    diagnostics: &mut Vec<String>,
) {
    match reader.next_node() {
        Ok(Some((XmlNodeKind::StartElem, name))) if name.eq_ignore_ascii_case("seq") => {}
        Ok(Some((kind, name))) => {
            diagnostics.push(format!(
                "Expected opening <seq> tag. Got <{name}> with type {}",
                kind as i32
            ));
            return;
        }
        Ok(None) | Err(_) => {
            diagnostics.push("Expected opening <seq> tag".to_string());
            return;
        }
    }

    if reader.is_empty_element() {
        return;
    }

    while let Ok(Some((kind, name))) = reader.next_node() {
        if kind == XmlNodeKind::EndElem && name.eq_ignore_ascii_case("seq") {
            break;
        }

        if kind == XmlNodeKind::StartElem {
            if name.eq_ignore_ascii_case("media") {
                let empty = reader.is_empty_element();
                let mut srcs = Vec::new();
                while let Some((attr, val)) = reader.next_attr() {
                    if val.is_empty() {
                        continue;
                    }
                    if attr.eq_ignore_ascii_case("src") {
                        srcs.push(val.to_string());
                    }
                }

                for src in srcs {
                    let Some(mrl) = process_mrl(&src, base_url) else {
                        return;
                    };
                    let item = InputItem::new(mrl, None);
                    node.append_item(item);
                }

                if !empty {
                    let _ = consume_tag(reader, "media");
                }
                continue;
            }

            diagnostics.push(format!("skipping unknown tag <{name}> in <seq>"));
            let _ = consume_tag(reader, &name);
        }
    }

    match reader.next_node() {
        Ok(Some((XmlNodeKind::EndElem, name))) if name.eq_ignore_ascii_case("body") => {}
        Ok(Some((kind, name))) => {
            diagnostics.push(format!(
                "Expected closing <body> tag. Got: <{name}> with type {}",
                kind as i32
            ));
        }
        Ok(None) | Err(_) => {
            diagnostics.push("Expected closing <body> tag".to_string());
        }
    }
}

/// Mirrors `Demux(stream_t *p_demux, input_item_node_t *p_node)`.
fn demux_reader(
    reader: &mut XmlReader<'_>,
    base_url: Option<&str>,
    current_item: &mut InputItem,
    node: &mut InputItemNode,
    diagnostics: &mut Vec<String>,
) -> VlcResult<()> {
    match reader.next_node() {
        Ok(Some((XmlNodeKind::StartElem, name)))
            if name.eq_ignore_ascii_case("smil") && !reader.is_empty_element() => {}
        _ => {
            return Err(VlcError::Generic(
                "expected non-empty root <smil> element".to_string(),
            ));
        }
    }

    while let Ok(Some((kind, name))) = reader.next_node() {
        if kind == XmlNodeKind::EndElem && name.eq_ignore_ascii_case("smil") {
            break;
        }

        if kind == XmlNodeKind::StartElem {
            if name.eq_ignore_ascii_case("head") {
                read_head(reader, current_item, diagnostics);
                continue;
            }

            if name.eq_ignore_ascii_case("body") {
                read_body(reader, base_url, node, diagnostics);
                continue;
            }

            diagnostics.push(format!("skipping unknown tag <{name}> in <smil>"));
            let _ = consume_tag(reader, &name);
        }
    }

    Ok(())
}

/// Mirrors `ProcessMRL(const char *str, const char *base)` from `playlist.c`,
/// resolving Windows UNC/drive paths, absolute URIs, and relative paths against `base`.
pub fn process_mrl(src: &str, base: Option<&str>) -> Option<String> {
    if src.is_empty() {
        return None;
    }

    if let Some(unc_rest) = src.strip_prefix("\\\\") {
        let normalized = unc_rest.replace('\\', "/");
        return Some(format!("file://{}", percent_encode_uri_path(&normalized)));
    }

    let bytes = src.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let normalized = src.replace('\\', "/");
        return Some(format!("file:///{}", percent_encode_uri_path(&normalized)));
    }

    if has_valid_uri_scheme(src) {
        return Some(fixup_uri(src));
    }

    let fixed_rel = if src.contains('\\') && !src.contains("://") {
        fixup_uri(&src.replace('\\', "/"))
    } else {
        fixup_uri(src)
    };

    match base {
        Some(base_url) if !base_url.is_empty() => Some(resolve_relative_uri(base_url, &fixed_rel)),
        _ => Some(fixed_rel),
    }
}

fn has_valid_uri_scheme(s: &str) -> bool {
    let Some(pos) = s.find("://") else {
        return false;
    };
    pos > 0
        && s[..pos]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.' | b'/'))
}

fn fixup_uri(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b <= 0x20 || b == 0x7F || matches!(b, b'<' | b'>' | b'"' | b'{' | b'}' | b'|' | b'^') {
            out.push_str(&format!("%{:02X}", b));
        } else {
            out.push(b as char);
        }
    }
    out
}

fn percent_encode_uri_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/' | b':') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

fn resolve_relative_uri(base: &str, rel: &str) -> String {
    if rel.starts_with('/') {
        if let Some(scheme_pos) = base.find("://") {
            let after_scheme = &base[scheme_pos + 3..];
            let auth_end = after_scheme
                .find(['/', '?', '#'])
                .map_or(base.len(), |i| scheme_pos + 3 + i);
            return format!("{}{}", &base[..auth_end], normalize_dot_segments(rel));
        }
        return normalize_dot_segments(rel);
    }

    let base_no_frag = base.split('#').next().unwrap_or(base);
    let base_no_query = base_no_frag.split('?').next().unwrap_or(base_no_frag);

    let (prefix, base_path) = if let Some(scheme_pos) = base_no_query.find("://") {
        let after_scheme = &base_no_query[scheme_pos + 3..];
        if let Some(slash) = after_scheme.find('/') {
            let split = scheme_pos + 3 + slash;
            (&base_no_query[..split], &base_no_query[split..])
        } else {
            (base_no_query, "/")
        }
    } else {
        ("", base_no_query)
    };

    let dir_end = base_path.rfind('/').map_or(0, |i| i + 1);
    let merged = format!("{}{}", &base_path[..dir_end], rel);
    format!("{prefix}{}", normalize_dot_segments(&merged))
}

fn normalize_dot_segments(path: &str) -> String {
    let leading_slash = path.starts_with('/');
    let trailing_slash = path.ends_with('/') && path.len() > 1;
    let mut stack: Vec<&str> = Vec::new();

    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if !stack.is_empty() && *stack.last().unwrap_or(&"") != ".." {
                    stack.pop();
                } else if !leading_slash {
                    stack.push("..");
                }
            }
            s => stack.push(s),
        }
    }

    let mut out = String::new();
    if leading_slash {
        out.push('/');
    }
    out.push_str(&stack.join("/"));
    if trailing_slash && !out.ends_with('/') {
        out.push('/');
    }
    out
}

/// Mirrors `PlaylistControl(stream_t *p_access, int i_query, va_list args)`
/// defaults for playlist stream demuxers.
pub fn playlist_control(query: PlaylistControlQuery) -> VlcResult<VlcValue> {
    match query {
        PlaylistControlQuery::IsPlaylist => Ok(VlcValue::Bool(true)),
        PlaylistControlQuery::CanSeek
        | PlaylistControlQuery::CanFastSeek
        | PlaylistControlQuery::CanPause
        | PlaylistControlQuery::CanControlPace => Ok(VlcValue::Bool(false)),
        PlaylistControlQuery::GetPtsDelay => Ok(VlcValue::Int(0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probes_wpl_and_zpl_extensions_and_rejects_invalid_streams() {
        let valid_wpl = br#"<?wpl version="1.0"?><smil><head/><body/></smil>"#;
        let stream = WplStream {
            filepath: Some("C:\\Playlists\\Favorites.WPL"),
            url: Some("file:///C:/Playlists/Favorites.WPL"),
            data: valid_wpl,
        };
        let demux = import_wpl(&stream).expect("valid .WPL should probe");
        assert_eq!(
            demux.control(PlaylistControlQuery::IsPlaylist),
            Ok(VlcValue::Bool(true))
        );

        let valid_zpl = WplStream {
            filepath: None,
            url: Some("http://example.com/list.zpl"),
            data: b"<SMIL><head/><body/></SMIL>",
        };
        assert!(import_wpl(&valid_zpl).is_ok());

        let bad_ext = WplStream {
            filepath: Some("/tmp/list.m3u"),
            url: None,
            data: valid_wpl,
        };
        assert!(import_wpl(&bad_ext).is_err());

        let bad_root = WplStream {
            filepath: Some("/tmp/list.wpl"),
            url: None,
            data: b"<playlist version=\"1\"/>",
        };
        assert!(import_wpl(&bad_root).is_err());

        let empty_data = WplStream {
            filepath: Some("/tmp/empty.wpl"),
            url: None,
            data: b"",
        };
        assert!(import_wpl(&empty_data).is_err());
    }

    #[test]
    fn demuxes_head_metadata_and_body_media_items() {
        let wpl = br#"<?wpl version="1.0"?>
<smil>
    <head>
        <meta name="Generator" content="Windows Media Player"/>
        <meta name="TotalDuration" content="245000"/>
        <meta name="Author" content="VideoLAN"/>
        <meta name="Rating" content="5"/>
        <meta name="Genre" content="Electronic"/>
        <author/>
        <unknown>nested <ignored/> text</unknown>
        <title>Synth &amp; Ambient Mix</title>
    </head>
    <body>
        <seq>
            <media src="tracks/intro.flac"/>
            <media src="..\shared\outro song.mp3" tid="{1234}">
                <extra/>
            </media>
            <media src=""/>
            <bookmark/>
        </seq>
    </body>
</smil>"#;

        let stream = WplStream {
            filepath: None,
            url: Some("file:///media/playlists/mix.wpl"),
            data: wpl,
        };
        let mut demux = WplDemux::open(&stream).expect("valid WPL should open");
        let mut current = InputItem::new("file:///media/playlists/mix.wpl", None);
        let mut node = InputItemNode::new();

        demux
            .demux(&mut current, &mut node)
            .expect("demux should succeed");

        assert_eq!(current.meta.get("title"), Some("Synth & Ambient Mix"));
        assert_eq!(current.meta.get("publisher"), Some("VideoLAN"));
        assert_eq!(current.meta.get("rating"), Some("5"));
        assert_eq!(current.meta.get("genre"), Some("Electronic"));
        assert_eq!(
            current.get_info(WPL_INFO_CATEGORY_PLAYLIST, WPL_INFO_TOTAL_DURATION),
            Some("245000")
        );

        assert_eq!(node.items.len(), 2);
        assert_eq!(node.items[0].uri, "file:///media/playlists/tracks/intro.flac");
        assert_eq!(node.items[1].uri, "file:///media/shared/outro%20song.mp3");
    }

    #[test]
    fn handles_empty_seq_and_windows_paths_and_nested_consume_tag() {
        let wpl = br#"<smil>
            <head>
                <meta name="TotalDuration" content="  -42abc">ignored</meta>
            </head>
            <body>
                <seq/>
            </body>
        </smil>"#;
        let stream = WplStream {
            filepath: Some("playlist.wpl"),
            url: None,
            data: wpl,
        };
        let mut demux = import_wpl(&stream).expect("valid WPL should open");
        let mut current = InputItem::new("playlist.wpl", None);
        let mut node = InputItemNode::new();
        demux
            .demux(&mut current, &mut node)
            .expect("empty <seq/> should demux cleanly");
        assert!(node.items.is_empty());
        assert_eq!(
            current.get_info(WPL_INFO_CATEGORY_PLAYLIST, WPL_INFO_TOTAL_DURATION),
            Some("-42")
        );

        assert_eq!(
            process_mrl(r"C:\Music\My Song.mp3", Some("file:///C:/list.wpl")).as_deref(),
            Some("file:///C:/Music/My%20Song.mp3")
        );
        assert_eq!(
            process_mrl(r"\\nas\audio\track.wav", None).as_deref(),
            Some("file://nas/audio/track.wav")
        );
        assert_eq!(
            process_mrl("https://cdn.example.com/a b.ogg", None).as_deref(),
            Some("https://cdn.example.com/a%20b.ogg")
        );
    }

    #[test]
    fn rejects_empty_smil_and_malformed_xml() {
        let empty_smil = WplStream {
            filepath: Some("empty.wpl"),
            url: None,
            data: b"<smil/>",
        };
        let mut demux = import_wpl(&empty_smil).expect("probe accepts <smil/>");
        let mut current = InputItem::new("empty.wpl", None);
        let mut node = InputItemNode::new();
        assert!(demux.demux(&mut current, &mut node).is_err());

        let mut bad_reader = XmlReader::new("<smil><head></smil");
        assert!(bad_reader.next_node().is_ok());
        assert!(bad_reader.next_node().is_ok());
        assert!(bad_reader.next_node().is_err());
    }
}
