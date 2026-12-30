//! Pure-Rust port of `videolan/vlc` `modules/demux/playlist/itml.c` (and `itml.h` declarations).
//!
//! iTunes Music Library (iTML) XML playlist demuxer / importer.
//!
//! Upstream provenance:
//! - Source file: `modules/demux/playlist/itml.c` (and `modules/demux/playlist/itml.h`)
//! - Copyright (C) 2007 VLC authors and VideoLAN
//! - Author: Yoann Peronneau <yoann@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Element content classification constants from `modules/demux/playlist/itml.h`.
pub const UNKNOWN_CONTENT: i32 = 0;
pub const SIMPLE_CONTENT: i32 = 1;
pub const COMPLEX_CONTENT: i32 = 2;

/// Stream probing constants from `Import_iTML` in `modules/demux/playlist/itml.c`.
pub const ITML_DOCTYPE_PEEK_LEN: usize = 128;
pub const ITML_MIN_DOCTYPE_PEEK: usize = 32;
pub const ITML_MAGIC_PEEK_LEN: usize = 1024;
pub const ITML_MIN_MAGIC_PEEK: usize = 23;
pub const ITML_DOCTYPE_MARKER: &[u8] = b"<!DOCTYPE plist ";
pub const ITML_MAGIC_MARKER: &[u8] = b"<key>Music Folder</key>";
pub const ITML_EXTENSION: &str = ".xml";
pub const ITML_SUPPORTED_VERSION: &str = "1.0";

/// Standard metadata keys populated on [`ItmlInputItem::meta`].
pub const META_TITLE: &str = "title";
pub const META_ARTIST: &str = "artist";
pub const META_ALBUM: &str = "album";
pub const META_GENRE: &str = "genre";
pub const META_TRACK_NUMBER: &str = "track_number";

/// Content handling category (`UNKNOWN_CONTENT`, `SIMPLE_CONTENT`, `COMPLEX_CONTENT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum XmlContentKind {
    Unknown = 0,
    Simple = 1,
    Complex = 2,
}

impl From<XmlContentKind> for i32 {
    fn from(kind: XmlContentKind) -> Self {
        kind as i32
    }
}

/// Parsed track element (`track_elem_t` in `modules/demux/playlist/itml.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct TrackElem {
    pub name: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub track_num: Option<String>,
    pub location: Option<String>,
    pub duration: VlcTick,
}

/// Allocate a zeroed/empty [`TrackElem`] (mirrors `new_track` in `itml.c`).
pub fn new_track() -> TrackElem {
    TrackElem::default()
}

/// Output playlist entry representing a VLC `input_item_t` populated by `parse_track_dict` and `add_meta`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ItmlInputItem {
    pub location: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl ItmlInputItem {
    /// Creates a new item with the given `location` (mirrors `input_item_New(location, NULL)`).
    pub fn new(location: impl Into<String>) -> Self {
        Self {
            location: location.into(),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Result of parsing an iTunes Music Library XML playlist via [`read_dir`].
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ItmlPlaylist {
    pub items: Vec<ItmlInputItem>,
    pub added_count: usize,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

/// XML pull-parser node emitted by [`XmlReader::next_node`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum XmlNode {
    StartElem {
        name: String,
        attrs: Vec<(String, String)>,
    },
    EndElem(String),
    Text(String),
}

/// Self-contained streaming XML pull-parser mirroring `xml_reader_t` usage in `itml.c`.
#[derive(Debug, Clone)]
pub struct XmlReader<'a> {
    src: &'a str,
    pos: usize,
    pending_end: Option<String>,
    current_attrs: Vec<(String, String)>,
    attr_cursor: usize,
}

impl<'a> XmlReader<'a> {
    /// Creates an [`XmlReader`] from a UTF-8 string, stripping an optional leading UTF-8 BOM.
    pub fn new(input: &'a str) -> Self {
        let src = input.strip_prefix('\u{feff}').unwrap_or(input);
        Self {
            src,
            pos: 0,
            pending_end: None,
            current_attrs: Vec::new(),
            attr_cursor: 0,
        }
    }

    /// Creates an [`XmlReader`] from raw XML bytes (validating UTF-8 and stripping an optional BOM).
    pub fn from_bytes(bytes: &'a [u8]) -> VlcResult<Self> {
        let trimmed = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
        let text = std::str::from_utf8(trimmed)
            .map_err(|e| VlcError::Generic(format!("invalid UTF-8 in XML stream: {e}")))?;
        Ok(Self::new(text))
    }

    /// Returns the next attribute `(name, value)` of the most recently read start element
    /// (mirrors `xml_ReaderNextAttr`).
    pub fn next_attr(&mut self) -> Option<(&str, &str)> {
        if self.attr_cursor >= self.current_attrs.len() {
            return None;
        }
        let (k, v) = &self.current_attrs[self.attr_cursor];
        self.attr_cursor += 1;
        Some((k.as_str(), v.as_str()))
    }

    /// Advances to the next XML node (mirrors `xml_ReaderNextNode`).
    /// Returns `Ok(None)` at EOF or `Err(...)` on malformed XML.
    pub fn next_node(&mut self) -> VlcResult<Option<XmlNode>> {
        if let Some(end_name) = self.pending_end.take() {
            self.current_attrs.clear();
            self.attr_cursor = 0;
            return Ok(Some(XmlNode::EndElem(end_name)));
        }

        while self.pos < self.src.len() {
            let rest = &self.src[self.pos..];
            if rest.starts_with('<') {
                if rest.starts_with("<!--") {
                    let Some(end_rel) = rest[4..].find("-->") else {
                        return Err(VlcError::Generic("unterminated XML comment".into()));
                    };
                    self.pos += 4 + end_rel + 3;
                    continue;
                }

                if rest.starts_with("<![CDATA[") {
                    let Some(end_rel) = rest[9..].find("]]>") else {
                        return Err(VlcError::Generic("unterminated CDATA section".into()));
                    };
                    let text = rest[9..9 + end_rel].to_string();
                    self.pos += 9 + end_rel + 3;
                    return Ok(Some(XmlNode::Text(text)));
                }

                if rest.starts_with("<?") {
                    let Some(end_rel) = rest[2..].find("?>") else {
                        return Err(VlcError::Generic(
                            "unterminated XML processing instruction".into(),
                        ));
                    };
                    self.pos += 2 + end_rel + 2;
                    continue;
                }

                if rest.starts_with("<!") {
                    let end_idx = scan_doctype_end(rest)?;
                    self.pos += end_idx + 1;
                    continue;
                }

                if rest.starts_with("</") {
                    let Some(gt_rel) = rest[2..].find('>') else {
                        return Err(VlcError::Generic("unterminated XML end tag".into()));
                    };
                    let name = rest[2..2 + gt_rel].trim();
                    if name.is_empty() {
                        return Err(VlcError::Generic("empty XML end tag".into()));
                    }
                    self.pos += 2 + gt_rel + 1;
                    self.current_attrs.clear();
                    self.attr_cursor = 0;
                    return Ok(Some(XmlNode::EndElem(name.to_string())));
                }

                // Start tag (`<name ...>` or `<name .../>`).
                let gt_idx = scan_tag_end(rest)?;
                let raw_tag = &rest[1..gt_idx];
                self.pos += gt_idx + 1;

                let (raw_inner, self_closing) = match raw_tag.strip_suffix('/') {
                    Some(stripped) => (stripped, true),
                    None => (raw_tag, false),
                };

                let (name, attrs) = parse_start_tag_inner(raw_inner)?;
                self.current_attrs = attrs.clone();
                self.attr_cursor = 0;
                if self_closing {
                    self.pending_end = Some(name.clone());
                }
                return Ok(Some(XmlNode::StartElem { name, attrs }));
            } else {
                let next_lt = rest.find('<').unwrap_or(rest.len());
                let text = rest[..next_lt].to_string();
                self.pos += next_lt;
                return Ok(Some(XmlNode::Text(text)));
            }
        }

        Ok(None)
    }
}

fn scan_doctype_end(rest: &str) -> VlcResult<usize> {
    let bytes = rest.as_bytes();
    let mut in_quote: Option<u8> = None;
    let mut bracket_depth: usize = 0;
    let mut i = 2;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_quote {
            if b == q {
                in_quote = None;
            }
        } else {
            match b {
                b'"' | b'\'' => in_quote = Some(b),
                b'[' => bracket_depth += 1,
                b']' => bracket_depth = bracket_depth.saturating_sub(1),
                b'>' if bracket_depth == 0 => return Ok(i),
                _ => {}
            }
        }
        i += 1;
    }
    Err(VlcError::Generic("unterminated DOCTYPE declaration".into()))
}

fn scan_tag_end(rest: &str) -> VlcResult<usize> {
    let bytes = rest.as_bytes();
    let mut in_quote: Option<u8> = None;
    let mut i = 1;
    while i < bytes.len() {
        let b = bytes[i];
        if let Some(q) = in_quote {
            if b == q {
                in_quote = None;
            }
        } else {
            match b {
                b'"' | b'\'' => in_quote = Some(b),
                b'>' => return Ok(i),
                b'<' => return Err(VlcError::Generic("unexpected '<' inside XML tag".into())),
                _ => {}
            }
        }
        i += 1;
    }
    Err(VlcError::Generic("unterminated XML start tag".into()))
}

fn parse_start_tag_inner(raw: &str) -> VlcResult<(String, Vec<(String, String)>)> {
    let trimmed = raw.trim_start();
    if trimmed.is_empty() {
        return Err(VlcError::Generic("empty XML start tag".into()));
    }
    let name_end = trimmed
        .find(|c: char| c.is_ascii_whitespace())
        .unwrap_or(trimmed.len());
    let name = trimmed[..name_end].to_string();
    let mut rest = trimmed[name_end..].trim_start();
    let mut attrs = Vec::new();

    while !rest.is_empty() {
        let Some(eq_idx) = rest.find('=') else {
            return Err(VlcError::Generic(format!(
                "malformed XML attribute in <{name}>"
            )));
        };
        let attr_name = rest[..eq_idx].trim();
        if attr_name.is_empty() {
            return Err(VlcError::Generic(format!(
                "empty XML attribute name in <{name}>"
            )));
        }
        let after_eq = rest[eq_idx + 1..].trim_start();
        let quote = after_eq
            .chars()
            .next()
            .filter(|&c| c == '"' || c == '\'')
            .ok_or_else(|| {
                VlcError::Generic(format!("unquoted XML attribute '{attr_name}' in <{name}>"))
            })?;
        let val_start = &after_eq[1..];
        let Some(close_idx) = val_start.find(quote) else {
            return Err(VlcError::Generic(format!(
                "unterminated attribute '{attr_name}' in <{name}>"
            )));
        };
        let attr_val = vlc_xml_decode(&val_start[..close_idx]);
        attrs.push((attr_name.to_string(), attr_val));
        rest = val_start[close_idx + 1..].trim_start();
    }

    Ok((name, attrs))
}

/// Checks if a URI or filename has the `.xml` extension (mirrors `stream_HasExtension(p_demux, ".xml")`).
pub fn has_xml_extension(path_or_uri: &str) -> bool {
    let base = path_or_uri
        .split(['?', '#'])
        .next()
        .unwrap_or(path_or_uri);
    base.len() >= ITML_EXTENSION.len()
        && base[base.len() - ITML_EXTENSION.len()..].eq_ignore_ascii_case(ITML_EXTENSION)
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// Probes stream header bytes and location to verify an iTunes Music Library XML playlist
/// (mirrors `Import_iTML` in `modules/demux/playlist/itml.c`).
pub fn import_itml(peek: &[u8], location: Option<&str>, force: bool) -> VlcResult<()> {
    if !force && !location.is_some_and(has_xml_extension) {
        return Err(VlcError::Generic("missing .xml extension for iTML".into()));
    }

    let peek_128 = &peek[..peek.len().min(ITML_DOCTYPE_PEEK_LEN)];
    if peek_128.len() < ITML_MIN_DOCTYPE_PEEK || !find_bytes(peek_128, ITML_DOCTYPE_MARKER) {
        return Err(VlcError::Generic(
            "missing <!DOCTYPE plist > header in iTML stream".into(),
        ));
    }

    let peek_1024 = &peek[..peek.len().min(ITML_MAGIC_PEEK_LEN)];
    if peek_1024.len() < ITML_MIN_MAGIC_PEEK || !find_bytes(peek_1024, ITML_MAGIC_MARKER) {
        return Err(VlcError::Generic(
            "missing <key>Music Folder</key> marker in iTML stream".into(),
        ));
    }

    Ok(())
}

/// Decodes XML character entities (`&lt;`, `&gt;`, `&amp;`, `&quot;`, `&apos;`, `&#...;`, `&#x...;`)
/// in a string (mirrors `vlc_xml_decode` used by `save_data` in `modules/demux/playlist/itml.c`).
pub fn vlc_xml_decode(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }

    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    let bytes = input.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'&' {
            if let Some(semi_rel) = input[i + 1..].find(';') {
                if semi_rel <= 12 {
                    let entity = &input[i + 1..i + 1 + semi_rel];
                    let decoded = match entity {
                        "lt" => Some('<'),
                        "gt" => Some('>'),
                        "amp" => Some('&'),
                        "quot" => Some('"'),
                        "apos" => Some('\''),
                        _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                            u32::from_str_radix(&entity[2..], 16)
                                .ok()
                                .and_then(char::from_u32)
                        }
                        _ if entity.starts_with('#') => {
                            entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                        }
                        _ => None,
                    };
                    if let Some(ch) = decoded {
                        out.push(ch);
                        i += 1 + semi_rel + 1;
                        continue;
                    }
                }
            }
        }
        let ch = input[i..].chars().next().unwrap_or('\0');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Parses an integer like C `atol` (optional whitespace, optional sign, base-10 digits, 0 on failure).
fn parse_c_atol(s: &str) -> i64 {
    let s = s.trim_start();
    let (neg, digits) = if let Some(rest) = s.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = s.strip_prefix('+') {
        (false, rest)
    } else {
        (false, s)
    };

    let mut acc: i64 = 0;
    for b in digits.bytes() {
        if !b.is_ascii_digit() {
            break;
        }
        let d = (b - b'0') as i64;
        acc = acc.saturating_mul(10).saturating_add(d);
    }
    if neg { acc.saturating_neg() } else { acc }
}

/// Saves a parsed key/value pair into [`TrackElem`] (mirrors `save_data` in `itml.c`).
pub fn save_data(track: &mut TrackElem, name: Option<&str>, value: Option<&str>) -> bool {
    let (Some(name), Some(value)) = (name, value) else {
        return false;
    };

    let decoded = vlc_xml_decode(value);
    match name {
        "Name" => track.name = Some(decoded),
        "Artist" => track.artist = Some(decoded),
        "Album" => track.album = Some(decoded),
        "Genre" => track.genre = Some(decoded),
        "Track Number" => track.track_num = Some(decoded),
        "Location" => track.location = Some(decoded),
        "Total Time" => {
            let ms = parse_c_atol(&decoded);
            track.duration = vlc_tick_from_ms(ms);
        }
        _ => {}
    }
    true
}

/// Populates [`ItmlInputItem`] metadata from [`TrackElem`] (mirrors `add_meta` in `itml.c`).
pub fn add_meta(item: &mut ItmlInputItem, track: &TrackElem) -> bool {
    if let Some(ref title) = track.name {
        item.meta.set(META_TITLE, title.clone());
    }
    if let Some(ref artist) = track.artist {
        item.meta.set(META_ARTIST, artist.clone());
    }
    if let Some(ref album) = track.album {
        item.meta.set(META_ALBUM, album.clone());
    }
    if let Some(ref genre) = track.genre {
        item.meta.set(META_GENRE, genre.clone());
    }
    if let Some(ref track_num) = track.track_num {
        item.meta.set(META_TRACK_NUMBER, track_num.clone());
    }
    if track.duration != VLC_TICK_INVALID {
        item.duration = track.duration;
    }
    true
}

type ComplexHandlerFn =
    fn(&mut ItmlPlaylist, Option<&mut TrackElem>, &mut XmlReader<'_>, &str) -> bool;
type SimpleHandlerFn = fn(&mut TrackElem, Option<&str>, Option<&str>) -> bool;

#[derive(Copy, Clone)]
enum ElementHandler {
    Simple(Option<SimpleHandlerFn>),
    Complex(ComplexHandlerFn),
}

struct XmlElemHnd {
    name: &'static str,
    kind: XmlContentKind,
    handler: ElementHandler,
}

impl XmlElemHnd {
    const fn simple(name: &'static str, func: Option<SimpleHandlerFn>) -> Self {
        Self {
            name,
            kind: XmlContentKind::Simple,
            handler: ElementHandler::Simple(func),
        }
    }

    const fn complex(name: &'static str, func: ComplexHandlerFn) -> Self {
        Self {
            name,
            kind: XmlContentKind::Complex,
            handler: ElementHandler::Complex(func),
        }
    }
}

/// Parses an iTunes Music Library XML buffer into an [`ItmlPlaylist`]
/// (mirrors `ReadDir` in `modules/demux/playlist/itml.c`).
pub fn read_dir(data: &[u8]) -> VlcResult<ItmlPlaylist> {
    let mut reader = XmlReader::from_bytes(data)?;
    let mut playlist = ItmlPlaylist::default();

    let root_name = loop {
        match reader.next_node() {
            Ok(Some(XmlNode::StartElem { name, .. })) => break name,
            Ok(Some(_)) => continue,
            Ok(None) | Err(_) => {
                let msg = "can't read xml stream".to_string();
                playlist.errors.push(msg.clone());
                return Err(VlcError::Generic(msg));
            }
        }
    };

    if root_name != "plist" {
        let msg = format!("invalid root node <{root_name}>");
        playlist.errors.push(msg.clone());
        return Err(VlcError::Generic(msg));
    }

    let pl_elements = [XmlElemHnd::complex("dict", parse_plist_dict)];
    let _ = parse_plist_node(&mut playlist, &mut reader, "plist", &pl_elements);

    Ok(playlist)
}

fn parse_plist_node(
    playlist: &mut ItmlPlaylist,
    reader: &mut XmlReader<'_>,
    _element: &str,
    handlers: &[XmlElemHnd],
) -> bool {
    let mut version_found = false;
    while let Some((attr, value)) = reader.next_attr() {
        if attr == "version" {
            version_found = true;
            if value != ITML_SUPPORTED_VERSION {
                playlist
                    .warnings
                    .push("unsupported iTunes Media Library version".to_string());
            }
        } else {
            playlist
                .warnings
                .push(format!("invalid <plist> attribute:\"{attr}\""));
        }
    }

    if !version_found {
        playlist
            .warnings
            .push("<plist> requires \"version\" attribute".to_string());
    }

    parse_dict(playlist, None, reader, "plist", handlers)
}

fn parse_dict(
    playlist: &mut ItmlPlaylist,
    mut track: Option<&mut TrackElem>,
    reader: &mut XmlReader<'_>,
    element: &str,
    handlers: &[XmlElemHnd],
) -> bool {
    let mut value_buf: Option<String> = None;
    let mut key_buf: Option<String> = None;
    let mut active_handler: Option<&XmlElemHnd> = None;

    loop {
        let node = match reader.next_node() {
            Ok(Some(n)) => n,
            Ok(None) => {
                playlist
                    .errors
                    .push("unexpected end of XML data".to_string());
                return false;
            }
            Err(e) => {
                playlist.errors.push(format!("XML parse error: {e}"));
                return false;
            }
        };

        match node {
            XmlNode::StartElem { name, .. } => {
                let Some(hnd) = handlers.iter().find(|h| h.name == name) else {
                    playlist
                        .errors
                        .push(format!("unexpected element <{name}>"));
                    return false;
                };
                active_handler = Some(hnd);

                if hnd.kind == XmlContentKind::Complex {
                    if let ElementHandler::Complex(cmplx_fn) = hnd.handler {
                        if cmplx_fn(playlist, track.as_deref_mut(), reader, hnd.name) {
                            active_handler = None;
                            key_buf = None;
                            value_buf = None;
                        } else {
                            return false;
                        }
                    }
                } else {
                    // Clear stale inter-element indentation before reading simple element text.
                    value_buf = None;
                }
            }
            XmlNode::Text(text) => {
                value_buf = Some(text);
            }
            XmlNode::EndElem(name) => {
                if name == element {
                    return true;
                }
                let Some(hnd) = active_handler else {
                    playlist
                        .errors
                        .push(format!("there's no open element left for <{name}>"));
                    return false;
                };
                if hnd.name != name {
                    playlist
                        .errors
                        .push(format!("there's no open element left for <{name}>"));
                    return false;
                }
                if hnd.name == "key" {
                    key_buf = value_buf.take();
                } else if let ElementHandler::Simple(Some(smpl_fn)) = hnd.handler {
                    if let Some(t) = track.as_deref_mut() {
                        let _ = smpl_fn(t, key_buf.as_deref(), value_buf.as_deref());
                    }
                }
                value_buf = None;
                active_handler = None;
            }
        }
    }
}

fn parse_plist_dict(
    playlist: &mut ItmlPlaylist,
    _track: Option<&mut TrackElem>,
    reader: &mut XmlReader<'_>,
    _element: &str,
) -> bool {
    const PL_ELEMENTS: [XmlElemHnd; 8] = [
        XmlElemHnd::complex("dict", parse_tracks_dict),
        XmlElemHnd::simple("array", None),
        XmlElemHnd::simple("key", None),
        XmlElemHnd::simple("integer", None),
        XmlElemHnd::simple("string", None),
        XmlElemHnd::simple("date", None),
        XmlElemHnd::simple("true", None),
        XmlElemHnd::simple("false", None),
    ];

    parse_dict(playlist, None, reader, "dict", &PL_ELEMENTS)
}

fn parse_tracks_dict(
    playlist: &mut ItmlPlaylist,
    _track: Option<&mut TrackElem>,
    reader: &mut XmlReader<'_>,
    _element: &str,
) -> bool {
    const TRACKS_ELEMENTS: [XmlElemHnd; 2] = [
        XmlElemHnd::complex("dict", parse_track_dict),
        XmlElemHnd::simple("key", None),
    ];

    let _ = parse_dict(playlist, None, reader, "dict", &TRACKS_ELEMENTS);
    true
}

fn parse_track_dict(
    playlist: &mut ItmlPlaylist,
    _track: Option<&mut TrackElem>,
    reader: &mut XmlReader<'_>,
    _element: &str,
) -> bool {
    const TRACK_ELEMENTS: [XmlElemHnd; 7] = [
        XmlElemHnd::complex("array", skip_element),
        XmlElemHnd::simple("key", Some(save_data)),
        XmlElemHnd::simple("integer", Some(save_data)),
        XmlElemHnd::simple("string", Some(save_data)),
        XmlElemHnd::simple("date", Some(save_data)),
        XmlElemHnd::simple("true", None),
        XmlElemHnd::simple("false", None),
    ];

    let mut track = new_track();
    let ret = parse_dict(playlist, Some(&mut track), reader, "dict", &TRACK_ELEMENTS);

    let Some(ref location) = track.location else {
        playlist
            .warnings
            .push("ignoring track without Location entry".to_string());
        return true;
    };

    let mut item = ItmlInputItem::new(location.clone());
    add_meta(&mut item, &track);
    playlist.items.push(item);
    playlist.added_count += 1;

    ret
}

fn skip_element(
    playlist: &mut ItmlPlaylist,
    _track: Option<&mut TrackElem>,
    reader: &mut XmlReader<'_>,
    element: &str,
) -> bool {
    let mut depth: usize = 1;
    loop {
        match reader.next_node() {
            Ok(Some(XmlNode::StartElem { name, .. })) if name.as_str() == element => {
                depth += 1;
            }
            Ok(Some(XmlNode::EndElem(name))) if name.as_str() == element => {
                depth -= 1;
                if depth == 0 {
                    return true;
                }
            }
            Ok(Some(_)) => {}
            Ok(None) => return false,
            Err(e) => {
                playlist.errors.push(format!("XML skip error: {e}"));
                return false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_import_itml_probing() {
        let valid = concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            "<!DOCTYPE plist PUBLIC \"-//Apple Computer//DTD PLIST 1.0//EN\" ",
            "\"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n",
            "<plist version=\"1.0\"><dict><key>Music Folder</key>",
            "<string>file:///Music/</string></dict></plist>"
        );
        assert!(import_itml(valid.as_bytes(), Some("iTunes Music Library.xml"), false).is_ok());
        assert!(import_itml(valid.as_bytes(), Some("library.XML?foo=1"), false).is_ok());
        assert!(import_itml(valid.as_bytes(), Some("library.txt"), false).is_err());
        assert!(import_itml(valid.as_bytes(), Some("library.txt"), true).is_ok());

        let missing_magic = "<!DOCTYPE plist PUBLIC \"-//Apple//EN\" \"\">\n<plist version=\"1.0\"><dict></dict></plist>";
        assert!(import_itml(missing_magic.as_bytes(), Some("lib.xml"), false).is_err());
    }

    #[test]
    fn test_read_dir_parses_tracks_and_metadata() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple Computer//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Major Version</key><integer>1</integer>
    <key>Music Folder</key><string>file://localhost/Music/</string>
    <key>Tracks</key>
    <dict>
        <key>101</key>
        <dict>
            <key>Track ID</key><integer>101</integer>
            <key>Name</key><string>Rock &amp; Roll &#x2605;</string>
            <key>Artist</key><string>The Testers</string>
            <key>Album</key><string>Debut</string>
            <key>Genre</key><string>Indie</string>
            <key>Track Number</key><integer>4</integer>
            <key>Total Time</key><integer>215400</integer>
            <key>Disabled</key><true/>
            <key>Tags</key><array><string>live</string></array>
            <key>Location</key><string>file://localhost/Music/track04.mp3</string>
        </dict>
        <key>102</key>
        <dict>
            <key>Track ID</key><integer>102</integer>
            <key>Name</key><string>No Location Track</string>
        </dict>
    </dict>
</dict>
</plist>"#;

        let playlist = read_dir(xml.as_bytes()).expect("valid iTML plist should parse");
        assert_eq!(playlist.added_count, 1);
        assert_eq!(playlist.items.len(), 1);
        assert!(playlist.warnings.iter().any(|w| w.contains("Location")));

        let item = &playlist.items[0];
        assert_eq!(item.location, "file://localhost/Music/track04.mp3");
        assert_eq!(item.duration, vlc_tick_from_ms(215_400));
        assert_eq!(item.meta.get(META_TITLE), Some("Rock & Roll \u{2605}"));
        assert_eq!(item.meta.get(META_ARTIST), Some("The Testers"));
        assert_eq!(item.meta.get(META_ALBUM), Some("Debut"));
        assert_eq!(item.meta.get(META_GENRE), Some("Indie"));
        assert_eq!(item.meta.get(META_TRACK_NUMBER), Some("4"));
    }

    #[test]
    fn test_plist_version_warning_and_invalid_root() {
        let bad_version = r#"<?xml version="1.0"?>
<plist version="2.0" extra="1"><dict></dict></plist>"#;
        let pl = read_dir(bad_version.as_bytes()).expect("plist 2.0 still parses with warnings");
        assert_eq!(pl.added_count, 0);
        assert!(pl.warnings.iter().any(|w| w.contains("version")));
        assert!(pl.warnings.iter().any(|w| w.contains("extra")));

        let not_plist = b"<rss><channel></channel></rss>";
        assert!(read_dir(not_plist).is_err());
    }

    #[test]
    fn test_xml_decode_and_save_data_edge_cases() {
        assert_eq!(
            vlc_xml_decode("&lt;a&gt; &amp; &quot;b&quot; &apos;c&apos; &#65; &#x42; &unknown;"),
            "<a> & \"b\" 'c' A B &unknown;"
        );

        let mut track = new_track();
        assert!(!save_data(&mut track, None, Some("val")));
        assert!(!save_data(&mut track, Some("Name"), None));
        assert!(save_data(&mut track, Some("Total Time"), Some("  1234ms")));
        assert_eq!(track.duration, vlc_tick_from_ms(1234));
    }
}
