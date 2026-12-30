//! Pure-Rust port of `videolan/vlc` header `modules/demux/playlist/itml.h`
//! (iTunes Music Library import: prototypes, datatypes, defines).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/demux/playlist/itml.h` (and paired `itml.c`)
//! - Copyright (C) 2007 VLC authors and VideoLAN
//! - Authors: Yoann Peronneau <yoann@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::fmt;

use crate::prelude::*;

/// Unknown XML element content classification (`UNKNOWN_CONTENT`).
pub const UNKNOWN_CONTENT: i32 = 0;
/// Simple XML element content classification (`SIMPLE_CONTENT`).
pub const SIMPLE_CONTENT: i32 = 1;
/// Complex nested XML element content classification (`COMPLEX_CONTENT`).
pub const COMPLEX_CONTENT: i32 = 2;

/// Typed representation of the XML element content classification constants.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum ContentType {
    #[default]
    Unknown = UNKNOWN_CONTENT,
    Simple = SIMPLE_CONTENT,
    Complex = COMPLEX_CONTENT,
}

impl From<ContentType> for i32 {
    fn from(value: ContentType) -> Self {
        value as i32
    }
}

impl TryFrom<i32> for ContentType {
    type Error = VlcError;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        match value {
            UNKNOWN_CONTENT => Ok(Self::Unknown),
            SIMPLE_CONTENT => Ok(Self::Simple),
            COMPLEX_CONTENT => Ok(Self::Complex),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid iTML content type: {value}"
            ))),
        }
    }
}

/// Parsed track element metadata (`track_elem_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrackElem {
    pub name: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub track_num: Option<String>,
    pub location: Option<String>,
    pub duration: VlcTick,
}

#[allow(non_camel_case_types)]
pub type track_elem_t = TrackElem;

/// Playlist input item (`input_item_t`) populated from an iTML `<dict>` track.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputItem {
    pub uri: String,
    pub name: Option<String>,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

#[allow(non_camel_case_types)]
pub type input_item_t = InputItem;

impl InputItem {
    /// Creates a new input item matching `input_item_New(uri, name)`.
    pub fn new(uri: impl Into<String>, name: Option<&str>) -> Self {
        Self {
            uri: uri.into(),
            name: name.map(str::to_owned),
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }

    pub fn set_title(&mut self, title: &str) {
        self.meta.set("title", title);
    }

    pub fn set_artist(&mut self, artist: &str) {
        self.meta.set("artist", artist);
    }

    pub fn set_album(&mut self, album: &str) {
        self.meta.set("album", album);
    }

    pub fn set_genre(&mut self, genre: &str) {
        self.meta.set("genre", genre);
    }

    pub fn set_track_num(&mut self, track_num: &str) {
        self.meta.set("track_number", track_num);
    }

    pub fn set_duration(&mut self, duration: VlcTick) {
        self.duration = duration;
    }
}

/// Playlist item tree node (`input_item_node_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputItemNode {
    pub item: Option<InputItem>,
    pub children: Vec<InputItemNode>,
}

#[allow(non_camel_case_types)]
pub type input_item_node_t = InputItemNode;

impl InputItemNode {
    pub fn new(item: Option<InputItem>) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    /// Appends a child item node matching `input_item_node_AppendItem`.
    pub fn append_item(&mut self, item: InputItem) {
        self.children.push(InputItemNode::new(Some(item)));
    }
}

/// Demux stream state (`stream_t`) for iTML playlist import.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StreamState {
    pub tracks_added: usize,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

#[allow(non_camel_case_types)]
pub type stream_t = StreamState;

impl StreamState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn warn(&mut self, msg: impl Into<String>) {
        self.warnings.push(msg.into());
    }

    pub fn err(&mut self, msg: impl Into<String>) {
        self.errors.push(msg.into());
    }
}

/// XML token kind returned by [`XmlReader::next_node`].
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub enum XmlNodeType {
    #[default]
    None = 0,
    StartElem = 1,
    EndElem = 2,
    Text = 3,
}

/// Self-contained pull-style XML reader (`xml_reader_t`) for plist parsing.
#[derive(Debug, Clone, Default)]
pub struct XmlReader {
    src: String,
    pos: usize,
    current_attrs: Vec<(String, String)>,
    attr_cursor: usize,
    pending_end_tag: Option<String>,
}

#[allow(non_camel_case_types)]
pub type xml_reader_t = XmlReader;

impl XmlReader {
    /// Creates a new XML reader over an in-memory XML document.
    pub fn new(xml: impl Into<String>) -> Self {
        Self {
            src: xml.into(),
            pos: 0,
            current_attrs: Vec::new(),
            attr_cursor: 0,
            pending_end_tag: None,
        }
    }

    /// Advances to the next XML node (`xml_ReaderNextNode`).
    pub fn next_node(&mut self) -> (XmlNodeType, String) {
        if let Some(tag) = self.pending_end_tag.take() {
            self.current_attrs.clear();
            self.attr_cursor = 0;
            return (XmlNodeType::EndElem, tag);
        }

        self.current_attrs.clear();
        self.attr_cursor = 0;

        while self.pos < self.src.len() {
            let rest = &self.src[self.pos..];
            if rest.starts_with('<') {
                if rest.starts_with("<!--") {
                    if let Some(end) = rest[4..].find("-->") {
                        self.pos += 4 + end + 3;
                        continue;
                    }
                    self.pos = self.src.len();
                    return (XmlNodeType::None, String::new());
                }
                if rest.starts_with("<?") {
                    if let Some(end) = rest[2..].find("?>") {
                        self.pos += 2 + end + 2;
                        continue;
                    }
                    self.pos = self.src.len();
                    return (XmlNodeType::None, String::new());
                }
                if rest.starts_with("<!") {
                    if let Some(end) = find_tag_close(&rest[2..]) {
                        self.pos += 2 + end + 1;
                        continue;
                    }
                    self.pos = self.src.len();
                    return (XmlNodeType::None, String::new());
                }

                let Some(close_idx) = find_tag_close(&rest[1..]) else {
                    self.pos = self.src.len();
                    return (XmlNodeType::None, String::new());
                };
                let inner = &rest[1..1 + close_idx];
                self.pos += 1 + close_idx + 1;

                let trimmed = inner.trim();
                if let Some(end_name) = trimmed.strip_prefix('/') {
                    return (XmlNodeType::EndElem, end_name.trim().to_string());
                }

                let (body, self_closing) = if let Some(stripped) = trimmed.strip_suffix('/') {
                    (stripped.trim(), true)
                } else {
                    (trimmed, false)
                };

                let (name, attrs) = parse_start_tag(body);
                self.current_attrs = attrs;
                if self_closing && !name.is_empty() {
                    self.pending_end_tag = Some(name.clone());
                }
                return (XmlNodeType::StartElem, name);
            }

            let next_lt = rest.find('<').unwrap_or(rest.len());
            let text = &rest[..next_lt];
            self.pos += next_lt;
            if text.trim().is_empty() {
                continue;
            }
            return (XmlNodeType::Text, text.to_string());
        }

        (XmlNodeType::None, String::new())
    }

    /// Returns the next `(name, value)` attribute of the current start element (`xml_ReaderNextAttr`).
    pub fn next_attr(&mut self) -> Option<(String, String)> {
        if self.attr_cursor < self.current_attrs.len() {
            let attr = self.current_attrs[self.attr_cursor].clone();
            self.attr_cursor += 1;
            Some(attr)
        } else {
            None
        }
    }
}

fn find_tag_close(s: &str) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (idx, ch) in s.char_indices() {
        match quote {
            Some(q) if ch == q => quote = None,
            Some(_) => {}
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == '>' => return Some(idx),
            None => {}
        }
    }
    None
}

fn parse_start_tag(body: &str) -> (String, Vec<(String, String)>) {
    let mut name_end = body.len();
    for (idx, ch) in body.char_indices() {
        if ch.is_whitespace() {
            name_end = idx;
            break;
        }
    }
    let name = body[..name_end].to_string();
    let mut rest = body[name_end..].trim_start();
    let mut attrs = Vec::new();

    while !rest.is_empty() {
        let Some(eq_idx) = rest.find('=') else {
            break;
        };
        let attr_name = rest[..eq_idx].trim().to_string();
        rest = rest[eq_idx + 1..].trim_start();

        let (attr_val, remaining) = if let Some(after_quote) = rest.strip_prefix('"') {
            if let Some(end_q) = after_quote.find('"') {
                (&after_quote[..end_q], after_quote[end_q + 1..].trim_start())
            } else {
                (after_quote, "")
            }
        } else if let Some(after_quote) = rest.strip_prefix('\'') {
            if let Some(end_q) = after_quote.find('\'') {
                (&after_quote[..end_q], after_quote[end_q + 1..].trim_start())
            } else {
                (after_quote, "")
            }
        } else {
            let val_end = rest
                .char_indices()
                .find(|(_, c)| c.is_whitespace())
                .map(|(i, _)| i)
                .unwrap_or(rest.len());
            (&rest[..val_end], rest[val_end..].trim_start())
        };

        if !attr_name.is_empty() {
            attrs.push((attr_name, xml_decode(attr_val)));
        }
        rest = remaining;
    }

    (name, attrs)
}

/// Callback signature matching `SIMPLE_INTERFACE`.
pub type SimpleHandlerFn = fn(&mut TrackElem, Option<&str>, Option<&str>) -> bool;

/// Callback signature matching `COMPLEX_INTERFACE`.
pub type ComplexHandlerFn = fn(
    &mut StreamState,
    &mut InputItemNode,
    Option<&mut TrackElem>,
    &mut XmlReader,
    &str,
    &[XmlElemHnd],
) -> bool;

/// Handler union (`pf_handler`) inside [`XmlElemHnd`].
#[derive(Copy, Clone)]
pub enum XmlHandler {
    None,
    Simple(SimpleHandlerFn),
    Complex(ComplexHandlerFn),
}

impl fmt::Debug for XmlHandler {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("XmlHandler::None"),
            Self::Simple(_) => f.write_str("XmlHandler::Simple(<fn>)"),
            Self::Complex(_) => f.write_str("XmlHandler::Complex(<fn>)"),
        }
    }
}

/// XML element handler table entry (`struct xml_elem_hnd` / `xml_elem_hnd_t`).
#[derive(Clone, Debug)]
pub struct XmlElemHnd {
    pub name: Option<&'static str>,
    pub content_type: i32,
    pub pf_handler: XmlHandler,
}

#[allow(non_camel_case_types)]
pub type xml_elem_hnd_t = XmlElemHnd;

impl XmlElemHnd {
    pub const fn simple(name: &'static str, handler: Option<SimpleHandlerFn>) -> Self {
        Self {
            name: Some(name),
            content_type: SIMPLE_CONTENT,
            pf_handler: match handler {
                Some(f) => XmlHandler::Simple(f),
                None => XmlHandler::None,
            },
        }
    }

    pub const fn complex(name: &'static str, handler: ComplexHandlerFn) -> Self {
        Self {
            name: Some(name),
            content_type: COMPLEX_CONTENT,
            pf_handler: XmlHandler::Complex(handler),
        }
    }

    pub const fn sentinel() -> Self {
        Self {
            name: None,
            content_type: UNKNOWN_CONTENT,
            pf_handler: XmlHandler::None,
        }
    }
}

/// Decodes standard XML character references (`&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;`, `&#...;`, `&#x...;`).
pub fn xml_decode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];
        if let Some(semi_idx) = after_amp.find(';') {
            let entity = &after_amp[..semi_idx];
            let decoded = match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => entity[1..]
                    .parse::<u32>()
                    .ok()
                    .and_then(char::from_u32),
                _ => None,
            };

            if let Some(ch) = decoded {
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

/// Parses a C `atol`-style integer prefix, returning `0` on invalid input.
fn parse_atol(s: &str) -> i64 {
    let s = s.trim_start();
    let mut chars = s.chars().peekable();
    let mut sign: i64 = 1;
    if let Some(&ch) = chars.peek() {
        if ch == '-' {
            sign = -1;
            chars.next();
        } else if ch == '+' {
            chars.next();
        }
    }

    let mut acc: i64 = 0;
    for ch in chars {
        if let Some(d) = ch.to_digit(10) {
            acc = acc.saturating_mul(10).saturating_add(i64::from(d));
        } else {
            break;
        }
    }
    acc.saturating_mul(sign)
}

/// Allocates and initializes a new empty [`TrackElem`] (`new_track`).
pub fn new_track() -> TrackElem {
    TrackElem::default()
}

/// Releases a [`TrackElem`] (`free_track`).
pub fn free_track(track: TrackElem) {
    drop(track);
}

/// Stores a decoded XML key/value pair into [`TrackElem`] (`save_data`).
pub fn save_data(track: &mut TrackElem, name: Option<&str>, value: Option<&str>) -> bool {
    let (Some(name), Some(raw_value)) = (name, value) else {
        return false;
    };

    let decoded = xml_decode(raw_value);
    match name {
        "Name" => track.name = Some(decoded),
        "Artist" => track.artist = Some(decoded),
        "Album" => track.album = Some(decoded),
        "Genre" => track.genre = Some(decoded),
        "Track Number" => track.track_num = Some(decoded),
        "Location" => track.location = Some(decoded),
        "Total Time" => {
            let ms = parse_atol(&decoded);
            track.duration = vlc_tick_from_ms(ms);
        }
        _ => {}
    }

    true
}

/// Copies populated fields from [`TrackElem`] onto [`InputItem`] (`add_meta`).
pub fn add_meta(input_item: &mut InputItem, track: &TrackElem) -> bool {
    if let Some(ref name) = track.name {
        input_item.set_title(name);
    }
    if let Some(ref artist) = track.artist {
        input_item.set_artist(artist);
    }
    if let Some(ref album) = track.album {
        input_item.set_album(album);
    }
    if let Some(ref genre) = track.genre {
        input_item.set_genre(genre);
    }
    if let Some(ref track_num) = track.track_num {
        input_item.set_track_num(track_num);
    }
    input_item.set_duration(track.duration);
    true
}

/// Skips unsupported complex element content until its matching closing tag (`skip_element`).
pub fn skip_element(
    _demux: &mut StreamState,
    _input_node: &mut InputItemNode,
    _track: Option<&mut TrackElem>,
    xml_reader: &mut XmlReader,
    element: &str,
    _handlers: &[XmlElemHnd],
) -> bool {
    let mut depth: usize = 1;
    loop {
        let (node_type, node) = xml_reader.next_node();
        match node_type {
            XmlNodeType::None => return false,
            XmlNodeType::StartElem if node == element => {
                depth += 1;
            }
            XmlNodeType::EndElem if node == element => {
                depth -= 1;
                if depth == 0 {
                    return true;
                }
            }
            _ => {}
        }
    }
}

/// Parses a `<dict>` or `<plist>` container element using the supplied handler table (`parse_dict`).
pub fn parse_dict(
    demux: &mut StreamState,
    input_node: &mut InputItemNode,
    mut track: Option<&mut TrackElem>,
    xml_reader: &mut XmlReader,
    element: &str,
    handlers: &[XmlElemHnd],
) -> bool {
    let mut current_value: Option<String> = None;
    let mut current_key: Option<String> = None;
    let mut active_handler: Option<&XmlElemHnd> = None;

    loop {
        let (node_type, node) = xml_reader.next_node();
        match node_type {
            XmlNodeType::None => {
                demux.err("unexpected end of XML data");
                return false;
            }
            XmlNodeType::StartElem => {
                let Some(found) = handlers
                    .iter()
                    .take_while(|h| h.name.is_some())
                    .find(|h| h.name == Some(node.as_str()))
                else {
                    demux.err(format!("unexpected element <{node}>"));
                    return false;
                };

                if found.content_type == COMPLEX_CONTENT {
                    let elem_name = found.name.unwrap_or("");
                    let ok = match found.pf_handler {
                        XmlHandler::Complex(func) => {
                            func(demux, input_node, None, xml_reader, elem_name, &[])
                        }
                        _ => false,
                    };
                    if ok {
                        active_handler = None;
                        current_key = None;
                        current_value = None;
                    } else {
                        return false;
                    }
                } else {
                    active_handler = Some(found);
                }
            }
            XmlNodeType::Text => {
                current_value = Some(node);
            }
            XmlNodeType::EndElem => {
                if node == element {
                    return true;
                }

                let Some(handler) = active_handler else {
                    demux.err(format!("there's no open element left for <{node}>"));
                    return false;
                };
                if handler.name != Some(node.as_str()) {
                    demux.err(format!("there's no open element left for <{node}>"));
                    return false;
                }

                if handler.name == Some("key") {
                    current_key = current_value.clone();
                } else if let XmlHandler::Simple(func) = handler.pf_handler {
                    if let Some(ref mut t) = track {
                        func(t, current_key.as_deref(), current_value.as_deref());
                    }
                }

                current_value = None;
                active_handler = None;
            }
        }
    }
}

/// Parses the root `<plist>` node and checks its `version` attribute (`parse_plist_node`).
pub fn parse_plist_node(
    demux: &mut StreamState,
    input_node: &mut InputItemNode,
    _track: Option<&mut TrackElem>,
    xml_reader: &mut XmlReader,
    _element: &str,
    handlers: &[XmlElemHnd],
) -> bool {
    let mut version_found = false;

    while let Some((attr, value)) = xml_reader.next_attr() {
        if attr == "version" {
            version_found = true;
            if value != "1.0" {
                demux.warn("unsupported iTunes Media Library version");
            }
        } else {
            demux.warn(format!("invalid <plist> attribute:\"{attr}\""));
        }
    }

    if !version_found {
        demux.warn("<plist> requires \"version\" attribute");
    }

    parse_dict(demux, input_node, None, xml_reader, "plist", handlers)
}

/// Parses the top-level `<dict>` inside `<plist>` (`parse_plist_dict`).
pub fn parse_plist_dict(
    demux: &mut StreamState,
    input_node: &mut InputItemNode,
    _track: Option<&mut TrackElem>,
    xml_reader: &mut XmlReader,
    _element: &str,
    _handlers: &[XmlElemHnd],
) -> bool {
    let pl_elements = [
        XmlElemHnd::complex("dict", parse_tracks_dict),
        XmlElemHnd::simple("array", None),
        XmlElemHnd::simple("key", None),
        XmlElemHnd::simple("integer", None),
        XmlElemHnd::simple("string", None),
        XmlElemHnd::simple("date", None),
        XmlElemHnd::simple("true", None),
        XmlElemHnd::simple("false", None),
        XmlElemHnd::sentinel(),
    ];

    parse_dict(demux, input_node, None, xml_reader, "dict", &pl_elements)
}

/// Parses the `Tracks` `<dict>` mapping track IDs to track `<dict>` entries (`parse_tracks_dict`).
pub fn parse_tracks_dict(
    demux: &mut StreamState,
    input_node: &mut InputItemNode,
    _track: Option<&mut TrackElem>,
    xml_reader: &mut XmlReader,
    _element: &str,
    _handlers: &[XmlElemHnd],
) -> bool {
    let tracks_elements = [
        XmlElemHnd::complex("dict", parse_track_dict),
        XmlElemHnd::simple("key", None),
        XmlElemHnd::sentinel(),
    ];

    parse_dict(demux, input_node, None, xml_reader, "dict", &tracks_elements);
    true
}

/// Parses a single track `<dict>` entry and appends an [`InputItem`] when `Location` is present (`parse_track_dict`).
pub fn parse_track_dict(
    demux: &mut StreamState,
    input_node: &mut InputItemNode,
    _track: Option<&mut TrackElem>,
    xml_reader: &mut XmlReader,
    _element: &str,
    _handlers: &[XmlElemHnd],
) -> bool {
    let mut track = new_track();

    let track_elements = [
        XmlElemHnd::complex("array", skip_element),
        XmlElemHnd::simple("key", Some(save_data)),
        XmlElemHnd::simple("integer", Some(save_data)),
        XmlElemHnd::simple("string", Some(save_data)),
        XmlElemHnd::simple("date", Some(save_data)),
        XmlElemHnd::simple("true", None),
        XmlElemHnd::simple("false", None),
        XmlElemHnd::sentinel(),
    ];

    let ok = parse_dict(
        demux,
        input_node,
        Some(&mut track),
        xml_reader,
        "dict",
        &track_elements,
    );

    let Some(ref location) = track.location else {
        demux.warn("ignoring track without Location entry");
        free_track(track);
        return true;
    };

    let mut new_input = InputItem::new(location.clone(), None);
    add_meta(&mut new_input, &track);
    input_node.append_item(new_input);
    demux.tracks_added += 1;

    free_track(track);
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_track_lifecycle() {
        assert_eq!(UNKNOWN_CONTENT, 0);
        assert_eq!(SIMPLE_CONTENT, 1);
        assert_eq!(COMPLEX_CONTENT, 2);
        assert_eq!(ContentType::try_from(1), Ok(ContentType::Simple));
        assert!(ContentType::try_from(99).is_err());

        let track = new_track();
        assert_eq!(track.name, None);
        assert_eq!(track.location, None);
        assert_eq!(track.duration, VLC_TICK_INVALID);
        free_track(track);
    }

    #[test]
    fn save_data_and_xml_decode_fields() {
        let mut track = new_track();
        assert!(!save_data(&mut track, None, Some("val")));
        assert!(!save_data(&mut track, Some("Name"), None));

        assert!(save_data(&mut track, Some("Name"), Some("Rock &amp; Roll")));
        assert!(save_data(&mut track, Some("Artist"), Some("O&#39;Connor")));
        assert!(save_data(&mut track, Some("Album"), Some("A&#x26;B")));
        assert!(save_data(&mut track, Some("Genre"), Some("Alternative")));
        assert!(save_data(&mut track, Some("Track Number"), Some("3")));
        assert!(save_data(
            &mut track,
            Some("Location"),
            Some("file:///Music/track03.mp3")
        ));
        assert!(save_data(&mut track, Some("Total Time"), Some("245000")));

        assert_eq!(track.name.as_deref(), Some("Rock & Roll"));
        assert_eq!(track.artist.as_deref(), Some("O'Connor"));
        assert_eq!(track.album.as_deref(), Some("A&B"));
        assert_eq!(track.genre.as_deref(), Some("Alternative"));
        assert_eq!(track.track_num.as_deref(), Some("3"));
        assert_eq!(
            track.location.as_deref(),
            Some("file:///Music/track03.mp3")
        );
        assert_eq!(track.duration, vlc_tick_from_ms(245_000));
    }

    #[test]
    fn add_meta_populates_input_item() {
        let mut track = new_track();
        save_data(&mut track, Some("Name"), Some("Track 1"));
        save_data(&mut track, Some("Artist"), Some("Artist A"));
        save_data(&mut track, Some("Album"), Some("Album X"));
        save_data(&mut track, Some("Genre"), Some("Jazz"));
        save_data(&mut track, Some("Track Number"), Some("1"));
        save_data(&mut track, Some("Total Time"), Some("12000"));

        let mut item = InputItem::new("file:///track1.flac", None);
        assert!(add_meta(&mut item, &track));
        assert_eq!(item.meta.get("title"), Some("Track 1"));
        assert_eq!(item.meta.get("artist"), Some("Artist A"));
        assert_eq!(item.meta.get("album"), Some("Album X"));
        assert_eq!(item.meta.get("genre"), Some("Jazz"));
        assert_eq!(item.meta.get("track_number"), Some("1"));
        assert_eq!(item.duration, vlc_tick_from_sec(12));
    }

    #[test]
    fn parse_itml_plist_end_to_end() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple Computer//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Music Folder</key><string>file:///Music/</string>
    <key>Tracks</key>
    <dict>
        <key>101</key>
        <dict>
            <key>Name</key><string>Salt &amp; Pepper</string>
            <key>Artist</key><string>Sample Band</string>
            <key>Album</key><string>First LP</string>
            <key>Genre</key><string>Indie</string>
            <key>Track Number</key><integer>7</integer>
            <key>Total Time</key><integer>183500</integer>
            <key>Disabled</key><true/>
            <key>Extra</key><array><string>ignored</string></array>
            <key>Location</key><string>file:///Music/07.m4a</string>
        </dict>
        <key>102</key>
        <dict>
            <key>Name</key><string>Missing Location</string>
        </dict>
    </dict>
    <key>Playlists</key>
    <array/>
</dict>
</plist>"#;

        let mut demux = StreamState::new();
        let mut root = InputItemNode::default();
        let mut reader = XmlReader::new(xml);

        let (node_type, root_name) = reader.next_node();
        assert_eq!(node_type, XmlNodeType::StartElem);
        assert_eq!(root_name, "plist");

        let pl_elements = [
            XmlElemHnd::complex("dict", parse_plist_dict),
            XmlElemHnd::sentinel(),
        ];

        assert!(parse_plist_node(
            &mut demux,
            &mut root,
            None,
            &mut reader,
            "plist",
            &pl_elements
        ));
        assert!(demux.errors.is_empty(), "errors: {:?}", demux.errors);
        assert_eq!(demux.tracks_added, 1);
        assert_eq!(demux.warnings.len(), 1);
        assert_eq!(root.children.len(), 1);

        let item = root.children[0].item.as_ref().expect("child item");
        assert_eq!(item.uri, "file:///Music/07.m4a");
        assert_eq!(item.meta.get("title"), Some("Salt & Pepper"));
        assert_eq!(item.meta.get("artist"), Some("Sample Band"));
        assert_eq!(item.meta.get("track_number"), Some("7"));
        assert_eq!(item.duration, vlc_tick_from_ms(183_500));
    }
}
