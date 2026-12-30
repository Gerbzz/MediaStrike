//! Pure-Rust port of `videolan/vlc` `modules/demux/playlist/xspf.c`.
//!
//! Upstream source: `videolan/vlc` (`modules/demux/playlist/xspf.c`, ~745 LOC)
//!
//! Original provenance and license:
//! - Copyright (C) 2006-2017 VLC authors and VideoLAN
//! - Authors: Daniel Stränger, Yoann Peronneau
//! - Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later) /
//!   GNU General Public License (GPL-2.0-or-later).

use crate::prelude::*;
use std::collections::HashMap;

/// Dummy URI used for node/directory items or tracks without an explicit location
/// (`INPUT_ITEM_URI_NOP` in `include/vlc_input_item.h`).
pub const INPUT_ITEM_URI_NOP: &str = "vlc://nop";

/// XSPF file extension matched during `Import_xspf`.
pub const XSPF_EXTENSION: &str = ".xspf";

/// XSPF MIME type matched during `Import_xspf`.
pub const XSPF_MIME_TYPE: &str = "application/xspf+xml";

/// VLC XSPF `<extension application="...">` identifier.
pub const XSPF_VLC_EXTENSION_APPLICATION: &str = "http://www.videolan.org/vlc/playlist/0";

/// Network classification for created playlist/directory input items (`enum input_item_net_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ItemNetType {
    #[default]
    Unknown,
    Net,
    Local,
}

/// Kind of input item (`enum input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Representation of a VLC `input_item_t` populated by the XSPF demuxer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XspfInputItem {
    pub uri: Option<String>,
    pub name: Option<String>,
    pub duration: VlcTick,
    pub options: Vec<String>,
    pub meta: VlcMeta,
    pub item_type: InputItemType,
    pub net_type: ItemNetType,
}

impl Default for XspfInputItem {
    fn default() -> Self {
        Self::new(None, None)
    }
}

impl XspfInputItem {
    /// Mirrors `input_item_New(uri, name)`.
    pub fn new(uri: Option<&str>, name: Option<&str>) -> Self {
        Self {
            uri: uri.map(str::to_owned),
            name: name.map(str::to_owned),
            duration: VLC_TICK_INVALID,
            options: Vec::new(),
            meta: VlcMeta::new(),
            item_type: InputItemType::Unknown,
            net_type: ItemNetType::Unknown,
        }
    }

    /// Mirrors `input_item_NewDirectory(uri, name, net)`.
    pub fn new_directory(uri: &str, name: &str, net_type: ItemNetType) -> Self {
        Self {
            uri: Some(uri.to_owned()),
            name: Some(name.to_owned()),
            duration: VLC_TICK_INVALID,
            options: Vec::new(),
            meta: VlcMeta::new(),
            item_type: InputItemType::Directory,
            net_type,
        }
    }

    pub fn set_uri(&mut self, uri: &str) {
        self.uri = Some(uri.to_owned());
    }

    pub fn get_uri(&self) -> Option<&str> {
        self.uri.as_deref()
    }

    pub fn set_title(&mut self, title: &str) {
        self.meta.set("title", title);
        if self.name.is_none() {
            self.name = Some(title.to_owned());
        }
    }

    pub fn set_artist(&mut self, artist: &str) {
        self.meta.set("artist", artist);
    }

    pub fn set_album(&mut self, album: &str) {
        self.meta.set("album", album);
    }

    pub fn set_track_num(&mut self, track_num: &str) {
        self.meta.set("track_number", track_num);
    }

    pub fn set_description(&mut self, description: &str) {
        self.meta.set("description", description);
    }

    pub fn set_url(&mut self, url: &str) {
        self.meta.set("url", url);
    }

    pub fn set_art_url(&mut self, art_url: &str) {
        self.meta.set("artwork_url", art_url);
    }

    pub fn add_option(&mut self, option: &str) {
        self.options.push(option.to_owned());
    }

    pub fn title(&self) -> Option<&str> {
        self.meta.get("title")
    }

    pub fn artist(&self) -> Option<&str> {
        self.meta.get("artist")
    }

    pub fn album(&self) -> Option<&str> {
        self.meta.get("album")
    }

    pub fn track_num(&self) -> Option<&str> {
        self.meta.get("track_number")
    }

    pub fn description(&self) -> Option<&str> {
        self.meta.get("description")
    }

    pub fn url(&self) -> Option<&str> {
        self.meta.get("url")
    }

    pub fn art_url(&self) -> Option<&str> {
        self.meta.get("artwork_url")
    }
}

/// Tree node mirroring `input_item_node_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XspfInputItemNode {
    pub item: XspfInputItem,
    pub children: Vec<XspfInputItemNode>,
}

impl XspfInputItemNode {
    /// Mirrors `input_item_node_Create(item)`.
    pub fn new(item: XspfInputItem) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    /// Mirrors `input_item_node_AppendItem(parent, item)` and returns a mutable
    /// handle to the newly created child node.
    pub fn append_item(&mut self, item: XspfInputItem) -> &mut XspfInputItemNode {
        self.children.push(XspfInputItemNode::new(item));
        let idx = self.children.len() - 1;
        &mut self.children[idx]
    }

    /// Mirrors `input_item_node_AppendNode(parent, child)`.
    pub fn append_node(&mut self, node: XspfInputItemNode) {
        self.children.push(node);
    }
}

/// XML reader node event types (`XML_READER_*` in `include/vlc_xml.h`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XmlNodeEvent {
    None,
    StartElem(String),
    EndElem(String),
    Text(String),
    Error,
}

/// XML element attribute pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlAttr {
    pub name: String,
    pub value: String,
}

/// Abstract XML pull-reader interface mirroring `xml_reader_t`.
pub trait XmlReader {
    fn next_node(&mut self) -> XmlNodeEvent;
    fn is_empty_element(&self) -> bool;
    fn next_attr(&mut self) -> Option<(String, String)>;

    /// Mirrors `get_node_attribute(p_xml_reader, psz_name)`.
    fn get_node_attribute(&mut self, attr_name: &str) -> Option<String> {
        while let Some((name, value)) = self.next_attr() {
            if name == attr_name {
                return Some(value);
            }
        }
        None
    }
}

/// Pure-Rust pull XML reader supporting XML declarations, comments, CDATA,
/// start/end tags, self-closing empty tags, and single/double-quoted attributes.
#[derive(Debug, Clone)]
pub struct SliceXmlReader<'a> {
    src: &'a str,
    pos: usize,
    current_empty: bool,
    current_attrs: Vec<(String, String)>,
    attr_cursor: usize,
}

impl<'a> SliceXmlReader<'a> {
    pub fn new(src: &'a str) -> Self {
        // Strip UTF-8 BOM if present.
        let src = src.strip_prefix('\u{FEFF}').unwrap_or(src);
        Self {
            src,
            pos: 0,
            current_empty: false,
            current_attrs: Vec::new(),
            attr_cursor: 0,
        }
    }

    fn remaining(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.remaining().chars().next() {
            if ch.is_ascii_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn skip_until(&mut self, needle: &str) -> bool {
        if let Some(rel) = self.remaining().find(needle) {
            self.pos += rel + needle.len();
            true
        } else {
            self.pos = self.src.len();
            false
        }
    }

    fn parse_attrs(raw: &str) -> Option<Vec<(String, String)>> {
        let mut attrs = Vec::new();
        let bytes = raw.as_bytes();
        let mut i = 0;

        while i < bytes.len() {
            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= bytes.len() {
                break;
            }

            let name_start = i;
            while i < bytes.len()
                && !bytes[i].is_ascii_whitespace()
                && bytes[i] != b'='
                && bytes[i] != b'/'
                && bytes[i] != b'>'
            {
                i += 1;
            }
            if i == name_start {
                return None;
            }
            let name = raw[name_start..i].to_owned();

            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= bytes.len() || bytes[i] != b'=' {
                return None;
            }
            i += 1;

            while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= bytes.len() || (bytes[i] != b'"' && bytes[i] != b'\'') {
                return None;
            }
            let quote = bytes[i];
            i += 1;
            let val_start = i;
            while i < bytes.len() && bytes[i] != quote {
                i += 1;
            }
            if i >= bytes.len() {
                return None;
            }
            let value = raw[val_start..i].to_owned();
            i += 1;

            attrs.push((name, value));
        }

        Some(attrs)
    }

    fn find_tag_end(s: &str) -> Option<usize> {
        let bytes = s.as_bytes();
        let mut quote: Option<u8> = None;
        for (idx, &b) in bytes.iter().enumerate() {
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
}

impl XmlReader for SliceXmlReader<'_> {
    fn next_node(&mut self) -> XmlNodeEvent {
        self.current_empty = false;
        self.current_attrs.clear();
        self.attr_cursor = 0;

        loop {
            if self.pos >= self.src.len() {
                return XmlNodeEvent::None;
            }

            let rem = self.remaining();
            if rem.starts_with("<!--") {
                self.pos += 4;
                if !self.skip_until("-->") {
                    return XmlNodeEvent::Error;
                }
                continue;
            }
            if rem.starts_with("<?") {
                self.pos += 2;
                if !self.skip_until("?>") {
                    return XmlNodeEvent::Error;
                }
                continue;
            }
            if rem.starts_with("<![CDATA[") {
                self.pos += 9;
                let start = self.pos;
                if let Some(rel) = self.remaining().find("]]>") {
                    let text = self.src[start..start + rel].to_owned();
                    self.pos = start + rel + 3;
                    return XmlNodeEvent::Text(text);
                }
                return XmlNodeEvent::Error;
            }
            if rem.starts_with("<!") {
                self.pos += 2;
                if !self.skip_until(">") {
                    return XmlNodeEvent::Error;
                }
                continue;
            }
            if rem.starts_with("</") {
                self.pos += 2;
                let Some(end_rel) = self.remaining().find('>') else {
                    return XmlNodeEvent::Error;
                };
                let name = self.remaining()[..end_rel].trim().to_owned();
                self.pos += end_rel + 1;
                if name.is_empty() {
                    return XmlNodeEvent::Error;
                }
                return XmlNodeEvent::EndElem(name);
            }
            if rem.starts_with('<') {
                self.pos += 1;
                let Some(end_rel) = Self::find_tag_end(self.remaining()) else {
                    return XmlNodeEvent::Error;
                };
                let mut inside = self.remaining()[..end_rel].trim();
                self.pos += end_rel + 1;

                let is_empty = if let Some(stripped) = inside.strip_suffix('/') {
                    inside = stripped.trim_end();
                    true
                } else {
                    false
                };

                if inside.is_empty() {
                    return XmlNodeEvent::Error;
                }

                let split_idx = inside
                    .find(|c: char| c.is_ascii_whitespace())
                    .unwrap_or(inside.len());
                let name = inside[..split_idx].to_owned();
                let attr_str = &inside[split_idx..];

                let Some(attrs) = Self::parse_attrs(attr_str) else {
                    return XmlNodeEvent::Error;
                };

                self.current_empty = is_empty;
                self.current_attrs = attrs;
                return XmlNodeEvent::StartElem(name);
            }

            // Text content until next '<'
            let next_lt = rem.find('<').unwrap_or(rem.len());
            let text = &rem[..next_lt];
            self.pos += next_lt;
            if text.chars().all(|c| c.is_ascii_whitespace()) {
                // Skip pure-whitespace text nodes between tags, matching libxml's
                // element-only whitespace handling in playlist parsing.
                if self.pos >= self.src.len() {
                    return XmlNodeEvent::None;
                }
                self.skip_whitespace();
                continue;
            }
            return XmlNodeEvent::Text(text.to_owned());
        }
    }

    fn is_empty_element(&self) -> bool {
        self.current_empty
    }

    fn next_attr(&mut self) -> Option<(String, String)> {
        if self.attr_cursor < self.current_attrs.len() {
            let pair = self.current_attrs[self.attr_cursor].clone();
            self.attr_cursor += 1;
            Some(pair)
        } else {
            None
        }
    }
}

/// Internal XSPF parser state (`xspf_sys_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XspfSys {
    pub tracklist: Vec<Option<XspfInputItem>>,
    pub track_id: isize,
    pub base: String,
}

impl XspfSys {
    pub fn new(base: impl Into<String>) -> Self {
        Self {
            tracklist: Vec::new(),
            track_id: -1,
            base: base.into(),
        }
    }
}

/// Stream/demuxer state mirroring the parts of `stream_t` used by `xspf.c`.
#[derive(Debug, Clone, Default)]
pub struct XspfStream {
    pub url: String,
    pub mime_type: Option<String>,
    pub sys: Option<XspfSys>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
    pub debug_logs: Vec<String>,
}

impl XspfStream {
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            mime_type: None,
            sys: None,
            warnings: Vec::new(),
            errors: Vec::new(),
            debug_logs: Vec::new(),
        }
    }

    pub fn with_mime_type(mut self, mime_type: impl Into<String>) -> Self {
        self.mime_type = Some(mime_type.into());
        self
    }

    fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.debug_logs.push(msg.into());
    }

    fn msg_warn(&mut self, msg: impl Into<String>) {
        self.warnings.push(msg.into());
    }

    fn msg_err(&mut self, msg: impl Into<String>) {
        self.errors.push(msg.into());
    }
}

/// Handler signature for simple leaf XML elements (`SIMPLE_INTERFACE`).
type SimpleHandlerFn = fn(&mut XspfInputItem, &str, Option<&str>, &mut XspfSys) -> bool;

/// Handler signature for complex XML elements (`COMPLEX_INTERFACE`).
type ComplexHandlerFn =
    fn(&mut XspfStream, &mut XspfInputItemNode, &mut dyn XmlReader, &str, bool) -> bool;

#[derive(Copy, Clone)]
enum ElemHandlerKind {
    Simple(Option<SimpleHandlerFn>),
    Complex(ComplexHandlerFn),
}

/// Element handler table entry (`xml_elem_hnd_t`).
#[derive(Copy, Clone)]
struct XmlElemHandler {
    name: &'static str,
    kind: ElemHandlerKind,
}

impl XmlElemHandler {
    const fn simple(name: &'static str, func: SimpleHandlerFn) -> Self {
        Self {
            name,
            kind: ElemHandlerKind::Simple(Some(func)),
        }
    }

    const fn ignored(name: &'static str) -> Self {
        Self {
            name,
            kind: ElemHandlerKind::Simple(None),
        }
    }

    const fn complex(name: &'static str, func: ComplexHandlerFn) -> Self {
        Self {
            name,
            kind: ElemHandlerKind::Complex(func),
        }
    }
}

/// Mirrors `stream_HasExtension(stream, ext)`: checks the path component (before `?` or `#`).
pub fn stream_has_extension(url: &str, ext: &str) -> bool {
    let path_part = url.split(['?', '#']).next().unwrap_or(url);
    if path_part.len() < ext.len() {
        return false;
    }
    let tail = &path_part[path_part.len() - ext.len()..];
    tail.eq_ignore_ascii_case(ext)
}

/// Mirrors `Import_xspf(vlc_object_t *p_this)`.
pub fn import_xspf(stream: &mut XspfStream) -> VlcResult<()> {
    let has_ext = stream_has_extension(&stream.url, XSPF_EXTENSION);
    let is_mime = stream
        .mime_type
        .as_deref()
        .is_some_and(|m| m.eq_ignore_ascii_case(XSPF_MIME_TYPE));

    if !has_ext && !is_mime {
        return Err(VlcError::Generic(
            "stream is neither .xspf nor application/xspf+xml".to_owned(),
        ));
    }

    stream.msg_dbg("using XSPF playlist reader");
    stream.sys = Some(XspfSys::default());
    Ok(())
}

/// Mirrors `Close_xspf(vlc_object_t *p_this)`.
pub fn close_xspf(stream: &mut XspfStream) {
    stream.sys = None;
}

/// Mirrors `ReadDir(stream_t *p_stream, input_item_node_t *p_subitems)` using any `XmlReader`.
pub fn read_dir(
    stream: &mut XspfStream,
    subitems: &mut XspfInputItemNode,
    xml_reader: &mut dyn XmlReader,
) -> VlcResult<()> {
    if stream.sys.is_none() {
        stream.sys = Some(XspfSys::new(stream.url.clone()));
    } else if let Some(sys) = stream.sys.as_mut() {
        sys.tracklist.clear();
        sys.track_id = -1;
        sys.base = stream.url.clone();
    }

    let first = xml_reader.next_node();
    let root_name = match first {
        XmlNodeEvent::StartElem(name) => name,
        _ => {
            stream.msg_err("can't read xml stream");
            return Err(VlcError::Generic("can't read xml stream".to_owned()));
        }
    };

    if root_name != "playlist" {
        let msg = format!("invalid root node name <{root_name}>");
        stream.msg_err(&msg);
        return Err(VlcError::Generic(msg));
    }

    if xml_reader.is_empty_element() {
        return Err(VlcError::Generic("empty <playlist> root element".to_owned()));
    }

    let ok = parse_playlist_node(stream, subitems, xml_reader, "playlist", false);

    if let Some(sys) = stream.sys.as_mut() {
        for slot in sys.tracklist.iter_mut() {
            if let Some(new_input) = slot.take() {
                subitems.append_item(new_input);
            }
        }
    }

    if ok {
        Ok(())
    } else {
        Err(VlcError::Generic("XSPF parsing failed".to_owned()))
    }
}

/// Convenience helper: initializes `XspfStream`, checks `.xspf` / MIME type (or parses
/// directly when `mime_type` or `.xspf` matches), parses `xml_content`, and returns the
/// populated playlist tree.
pub fn parse_xspf_str(base_url: &str, xml_content: &str) -> VlcResult<XspfInputItemNode> {
    let mut stream = XspfStream::new(base_url).with_mime_type(XSPF_MIME_TYPE);
    import_xspf(&mut stream)?;
    let mut root = XspfInputItemNode::new(XspfInputItem::new(Some(base_url), None));
    let mut reader = SliceXmlReader::new(xml_content);
    let res = read_dir(&mut stream, &mut root, &mut reader);
    close_xspf(&mut stream);
    res?;
    Ok(root)
}

fn get_handler<'a>(tab: &'a [XmlElemHandler], name: &str) -> Option<&'a XmlElemHandler> {
    tab.iter().find(|h| h.name == name)
}

/// Generic XSPF node parser mirroring `parse_node`.
fn parse_node(
    stream: &mut XspfStream,
    input_node: &mut XspfInputItemNode,
    xml_reader: &mut dyn XmlReader,
    root_node: &str,
    pl_elements: &[XmlElemHandler],
) -> bool {
    let mut value: Option<String> = None;
    let mut active_handler: Option<&XmlElemHandler> = None;

    loop {
        let ev = xml_reader.next_node();
        let empty = xml_reader.is_empty_element();

        match ev {
            XmlNodeEvent::None | XmlNodeEvent::Error => return false,

            XmlNodeEvent::StartElem(name) => {
                value = None;
                if name.is_empty() {
                    stream.msg_err("invalid XML stream");
                    return false;
                }

                match get_handler(pl_elements, &name) {
                    None => {
                        stream.msg_warn(format!("skipping unexpected element <{name}>"));
                        if !skip_element_impl(xml_reader, Some(&name), empty) {
                            return false;
                        }
                        active_handler = None;
                    }
                    Some(handler) => match handler.kind {
                        ElemHandlerKind::Complex(cmplx) => {
                            if !cmplx(stream, input_node, xml_reader, handler.name, empty) {
                                return false;
                            }
                            active_handler = None;
                        }
                        ElemHandlerKind::Simple(_) => {
                            if empty {
                                // Self-closing simple element (e.g. <meta/> or <link/>) has no EndElem.
                                active_handler = None;
                            } else {
                                active_handler = Some(handler);
                            }
                        }
                    },
                }
            }

            XmlNodeEvent::Text(text) => {
                if active_handler.is_some() {
                    value = Some(text);
                } else {
                    value = None;
                }
            }

            XmlNodeEvent::EndElem(name) => {
                if name == root_node {
                    return true;
                }

                if let Some(handler) = active_handler.take() {
                    if handler.name != name {
                        stream.msg_err(format!("there's no open element left for <{name}>"));
                        return false;
                    }

                    if let ElemHandlerKind::Simple(Some(smpl)) = handler.kind {
                        if let Some(sys) = stream.sys.as_mut() {
                            smpl(&mut input_node.item, handler.name, value.as_deref(), sys);
                        }
                    }
                    value = None;
                }
            }
        }
    }
}

/// Parses `<playlist>` root node (`parse_playlist_node`).
fn parse_playlist_node(
    stream: &mut XspfStream,
    input_node: &mut XspfInputItemNode,
    xml_reader: &mut dyn XmlReader,
    element: &str,
    empty_node: bool,
) -> bool {
    if empty_node {
        return false;
    }

    let mut version_found = false;
    while let Some((attr_name, attr_val)) = xml_reader.next_attr() {
        if attr_name == "version" {
            version_found = true;
            if attr_val != "0" && attr_val != "1" {
                stream.msg_warn(format!("unsupported XSPF version {attr_val}"));
            }
        } else if attr_name == "xmlns" || attr_name == "xmlns:vlc" {
            // Allowed namespace declarations.
        } else if attr_name == "xml:base" {
            if let Some(sys) = stream.sys.as_mut() {
                sys.base = attr_val;
            }
        } else {
            stream.msg_warn(format!("invalid <playlist> attribute: \"{attr_name}\""));
        }
    }

    if !version_found {
        stream.msg_warn("<playlist> requires \"version\" attribute");
    }

    const PL_ELEMENTS: &[XmlElemHandler] = &[
        XmlElemHandler::simple("title", set_item_info),
        XmlElemHandler::simple("creator", set_item_info),
        XmlElemHandler::simple("annotation", set_item_info),
        XmlElemHandler::ignored("info"),
        XmlElemHandler::ignored("location"),
        XmlElemHandler::ignored("identifier"),
        XmlElemHandler::simple("image", set_item_info),
        XmlElemHandler::ignored("date"),
        XmlElemHandler::ignored("license"),
        XmlElemHandler::complex("attribution", skip_element),
        XmlElemHandler::ignored("link"),
        XmlElemHandler::ignored("meta"),
        XmlElemHandler::complex("extension", parse_extension_node),
        XmlElemHandler::complex("trackList", parse_tracklist_node),
    ];

    parse_node(stream, input_node, xml_reader, element, PL_ELEMENTS)
}

/// Parses `<trackList>` node (`parse_tracklist_node`).
fn parse_tracklist_node(
    stream: &mut XspfStream,
    input_node: &mut XspfInputItemNode,
    xml_reader: &mut dyn XmlReader,
    element: &str,
    empty_node: bool,
) -> bool {
    if empty_node {
        return true;
    }

    const TRACKLIST_ELEMENTS: &[XmlElemHandler] = &[XmlElemHandler::complex("track", parse_track_node)];

    parse_node(stream, input_node, xml_reader, element, TRACKLIST_ELEMENTS)
}

/// Handles `<location>` elements (`parse_location`).
fn parse_location(
    item: &mut XspfInputItem,
    _name: &str,
    value: Option<&str>,
    sys: &mut XspfSys,
) -> bool {
    let Some(val) = value else {
        return false;
    };
    if let Some(uri) = process_mrl(val, &sys.base) {
        item.set_uri(&uri);
        true
    } else {
        false
    }
}

/// Parses one `<track>` element (`parse_track_node`).
fn parse_track_node(
    stream: &mut XspfStream,
    input_node: &mut XspfInputItemNode,
    xml_reader: &mut dyn XmlReader,
    element: &str,
    empty_node: bool,
) -> bool {
    if empty_node {
        return true;
    }

    let mut new_node = XspfInputItemNode::new(XspfInputItem::new(None, None));

    if let Some(sys) = stream.sys.as_mut() {
        sys.track_id = -1;
    } else {
        return false;
    }

    const TRACK_ELEMENTS: &[XmlElemHandler] = &[
        XmlElemHandler::simple("location", parse_location),
        XmlElemHandler::ignored("identifier"),
        XmlElemHandler::simple("title", set_item_info),
        XmlElemHandler::simple("creator", set_item_info),
        XmlElemHandler::simple("annotation", set_item_info),
        XmlElemHandler::simple("info", set_item_info),
        XmlElemHandler::simple("image", set_item_info),
        XmlElemHandler::simple("album", set_item_info),
        XmlElemHandler::simple("trackNum", set_item_info),
        XmlElemHandler::simple("duration", set_item_info),
        XmlElemHandler::ignored("link"),
        XmlElemHandler::ignored("meta"),
        XmlElemHandler::complex("extension", parse_extension_node),
    ];

    let ok = parse_node(stream, &mut new_node, xml_reader, element, TRACK_ELEMENTS);

    if !ok {
        return false;
    }

    if new_node.item.get_uri().is_none() {
        new_node.item.set_uri(INPUT_ITEM_URI_NOP);
    }

    let track_id = stream.sys.as_ref().map_or(-1, |s| s.track_id);
    if track_id < 0 || track_id == isize::MAX {
        input_node.append_node(new_node);
        return true;
    }

    let tid = track_id as usize;
    let Some(sys) = stream.sys.as_mut() else {
        return false;
    };

    if tid >= sys.tracklist.len() {
        // Guard against absurdly large IDs causing OOM in malformed files.
        let new_len = tid.saturating_add(1);
        if new_len > 1_000_000 {
            input_node.append_node(new_node);
            return true;
        }
        sys.tracklist.resize(new_len, None);
    }

    if sys.tracklist[tid].is_some() {
        stream.msg_warn(format!("track ID {track_id} collision"));
        input_node.append_item(new_node.item);
    } else {
        sys.tracklist[tid] = Some(new_node.item);
    }

    true
}

/// Handles supported `<track>` / `<playlist>` sub-elements (`set_item_info`).
fn set_item_info(
    item: &mut XspfInputItem,
    name: &str,
    value: Option<&str>,
    sys: &mut XspfSys,
) -> bool {
    let Some(raw_val) = value else {
        return false;
    };

    let decoded = vlc_xml_decode(raw_val);

    match name {
        "title" => item.set_title(&decoded),
        "creator" => item.set_artist(&decoded),
        "album" => item.set_album(&decoded),
        "trackNum" => item.set_track_num(&decoded),
        "duration" => item.duration = vlc_tick_from_ms(c_atol(&decoded)),
        "annotation" => item.set_description(&decoded),
        "info" => {
            if let Some(mrl) = process_mrl(&decoded, &sys.base) {
                item.set_url(&mrl);
            }
        }
        "image" if !decoded.is_empty() => {
            if let Some(mrl) = process_mrl(&decoded, &sys.base) {
                item.set_art_url(&mrl);
            }
        }
        _ => {}
    }

    true
}

/// Handles `<vlc:option>` elements (`set_option`).
fn set_option(
    item: &mut XspfInputItem,
    _name: &str,
    value: Option<&str>,
    _sys: &mut XspfSys,
) -> bool {
    let Some(raw_val) = value else {
        return false;
    };
    let decoded = vlc_xml_decode(raw_val);
    item.add_option(&decoded);
    true
}

/// Handles `<vlc:id>` elements (`parse_vlcid`).
fn parse_vlcid(
    _item: &mut XspfInputItem,
    _name: &str,
    value: Option<&str>,
    sys: &mut XspfSys,
) -> bool {
    if let Some(val) = value {
        sys.track_id = c_atoi(val) as isize;
    }
    true
}

/// Parses `<vlc:node>` element (`parse_vlcnode_node`).
fn parse_vlcnode_node(
    stream: &mut XspfStream,
    input_node: &mut XspfInputItemNode,
    xml_reader: &mut dyn XmlReader,
    element: &str,
    empty_node: bool,
) -> bool {
    if empty_node {
        return true;
    }

    let title_attr = xml_reader.get_node_attribute("title");
    let Some(raw_title) = title_attr else {
        stream.msg_warn("<vlc:node> requires \"title\" attribute");
        return false;
    };
    let title = vlc_xml_decode(&raw_title);

    let new_input = XspfInputItem::new_directory(INPUT_ITEM_URI_NOP, &title, ItemNetType::Unknown);
    let child_node = input_node.append_item(new_input);

    const VLCNODE_ELEMENTS: &[XmlElemHandler] = &[
        XmlElemHandler::complex("vlc:node", parse_vlcnode_node),
        XmlElemHandler::complex("vlc:item", parse_extitem_node),
        XmlElemHandler::simple("vlc:id", parse_vlcid),
        XmlElemHandler::simple("vlc:option", set_option),
    ];

    parse_node(stream, child_node, xml_reader, element, VLCNODE_ELEMENTS)
}

/// Parses `<extension>` element (`parse_extension_node`).
fn parse_extension_node(
    stream: &mut XspfStream,
    input_node: &mut XspfInputItemNode,
    xml_reader: &mut dyn XmlReader,
    element: &str,
    empty_node: bool,
) -> bool {
    if empty_node {
        return false;
    }

    let Some(application) = xml_reader.get_node_attribute("application") else {
        stream.msg_warn("<extension> requires \"application\" attribute");
        return false;
    };

    if application != XSPF_VLC_EXTENSION_APPLICATION {
        stream.msg_dbg(format!("Skipping \"{application}\" extension tag"));
        return skip_element_impl(xml_reader, Some(element), empty_node);
    }

    const EXT_ELEMENTS: &[XmlElemHandler] = &[
        XmlElemHandler::complex("vlc:node", parse_vlcnode_node),
        XmlElemHandler::simple("vlc:id", parse_vlcid),
        XmlElemHandler::simple("vlc:option", set_option),
    ];

    parse_node(stream, input_node, xml_reader, element, EXT_ELEMENTS)
}

/// Parses `<vlc:item>` extension node (`parse_extitem_node`).
fn parse_extitem_node(
    stream: &mut XspfStream,
    input_node: &mut XspfInputItemNode,
    xml_reader: &mut dyn XmlReader,
    _element: &str,
    empty_node: bool,
) -> bool {
    if !empty_node {
        return false;
    }

    let tid_str = xml_reader.get_node_attribute("tid");
    let tid = tid_str.as_deref().map(c_atoi).unwrap_or(-1);

    if tid_str.is_none() || tid < 0 {
        stream.msg_warn("<vlc:item> requires valid \"tid\" attribute");
        return false;
    }

    let tid_usize = tid as usize;
    let Some(sys) = stream.sys.as_mut() else {
        return false;
    };

    if tid_usize >= sys.tracklist.len() {
        stream.msg_warn(format!("non existing \"tid\" {tid} referenced"));
        return true;
    }

    if let Some(new_input) = sys.tracklist[tid_usize].take() {
        input_node.append_item(new_input);
    } else {
        stream.msg_warn(format!("non existing \"tid\" {tid} referenced"));
    }

    true
}

/// Skips unknown/unsupported complex element content (`skip_element`).
fn skip_element(
    _stream: &mut XspfStream,
    _input_node: &mut XspfInputItemNode,
    xml_reader: &mut dyn XmlReader,
    element: &str,
    empty_node: bool,
) -> bool {
    skip_element_impl(xml_reader, Some(element), empty_node)
}

fn skip_element_impl(
    xml_reader: &mut dyn XmlReader,
    element: Option<&str>,
    empty_node: bool,
) -> bool {
    if empty_node {
        return true;
    }

    let mut lvl: usize = 1;
    let mut last_name: Option<String> = None;

    while lvl > 0 {
        match xml_reader.next_node() {
            XmlNodeEvent::StartElem(name) => {
                last_name = Some(name);
                if !xml_reader.is_empty_element() {
                    lvl += 1;
                }
            }
            XmlNodeEvent::EndElem(name) => {
                last_name = Some(name);
                lvl -= 1;
            }
            XmlNodeEvent::None | XmlNodeEvent::Error => {
                return false;
            }
            XmlNodeEvent::Text(_) => {}
        }
    }

    match (element, last_name.as_deref()) {
        (Some(expected), Some(actual)) => expected == actual,
        _ => true,
    }
}

/// C-compatible `atoi` prefix integer parser.
pub fn c_atoi(s: &str) -> i32 {
    c_atol(s).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// C-compatible `atol` prefix integer parser.
pub fn c_atol(s: &str) -> i64 {
    let trimmed = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let (neg, rest) = if let Some(r) = trimmed.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix('+') {
        (false, r)
    } else {
        (false, trimmed)
    };

    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return 0;
    }

    let mag: i64 = digits.parse().unwrap_or(i64::MAX);
    if neg {
        mag.saturating_neg()
    } else {
        mag
    }
}

/// Pure-Rust port of `vlc_xml_decode` from `src/text/strings.c`.
///
/// Decodes numeric character references (`&#DDD;`, `&#xHHHH;`) and the five
/// predefined XML entities (`&amp;`, `&apos;`, `&gt;`, `&lt;`, `&quot;`).
pub fn vlc_xml_decode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == b'&' {
            if i + 1 < bytes.len() && bytes[i + 1] == b'#' {
                let (radix, start) = if i + 2 < bytes.len() && bytes[i + 2] == b'x' {
                    (16, i + 3)
                } else {
                    (10, i + 2)
                };
                let mut end = start;
                while end < bytes.len()
                    && ((radix == 10 && bytes[end].is_ascii_digit())
                        || (radix == 16 && bytes[end].is_ascii_hexdigit()))
                {
                    end += 1;
                }
                if end > start && end < bytes.len() && bytes[end] == b';' {
                    if let Ok(cp) = u32::from_str_radix(&input[start..end], radix) {
                        if cp != 0 {
                            if let Some(ch) = char::from_u32(cp) {
                                out.push(ch);
                            }
                        }
                        i = end + 1;
                        continue;
                    }
                }
            } else {
                let rem = &input[i + 1..];
                let entity = [
                    ("amp;", '&'),
                    ("apos;", '\''),
                    ("gt;", '>'),
                    ("lt;", '<'),
                    ("quot;", '"'),
                ]
                .into_iter()
                .find(|(pat, _)| rem.starts_with(pat));

                if let Some((pat, ch)) = entity {
                    out.push(ch);
                    i += 1 + pat.len();
                    continue;
                }
            }
        }

        let ch = input[i..].chars().next().unwrap_or('\0');
        out.push(ch);
        i += ch.len_utf8();
    }

    out
}

/// Pure-Rust port of `ProcessMRL` from `modules/demux/playlist/playlist.c`.
///
/// Resolves a playlist resource location relative to `base`. Handles Windows UNC
/// and drive paths, scheme-qualified URIs, relative paths against `base`, and
/// percent-encoding fixups for whitespace/non-ASCII characters.
pub fn process_mrl(input: &str, base: &str) -> Option<String> {
    if input.is_empty() && base.is_empty() {
        return None;
    }

    // Windows UNC path (`\\server\share\...`) or drive letter (`C:\...` / `C:/...`).
    if input.starts_with("\\\\") {
        let converted = input.replace('\\', "/");
        return Some(format!("file:{converted}"));
    }
    let bytes = input.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let converted = input.replace('\\', "/");
        return Some(format!("file:///{}", encode_uri_spaces(&converted)));
    }

    let fixed = vlc_uri_fixup(input);
    if let Some(resolved) = resolve_uri(base, &fixed) {
        return Some(resolved);
    }

    // Fallback for VLC-extended schemes (`scheme://...` including `/`).
    if let Some(scheme_pos) = input.find("://") {
        let scheme = &input[..scheme_pos];
        if !scheme.is_empty()
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.' | b'/'))
        {
            return Some(input.to_owned());
        }
    }

    None
}

fn encode_uri_spaces(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b == b' ' {
            out.push_str("%20");
        } else {
            out.push(b as char);
        }
    }
    out
}

fn vlc_uri_fixup(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b <= 0x20 || b >= 0x7F || matches!(b, b'<' | b'>' | b'"' | b'{' | b'}' | b'|' | b'\\' | b'^' | b'`') {
            out.push('%');
            let hi = (b >> 4) & 0xF;
            let lo = b & 0xF;
            out.push(char::from_digit(hi as u32, 16).unwrap_or('0').to_ascii_uppercase());
            out.push(char::from_digit(lo as u32, 16).unwrap_or('0').to_ascii_uppercase());
        } else {
            out.push(b as char);
        }
    }
    out
}

fn is_valid_uri_scheme(s: &str) -> bool {
    let mut chars = s.bytes();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    chars.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

fn split_uri_scheme(uri: &str) -> Option<(&str, &str)> {
    let colon = uri.find(':')?;
    let scheme = &uri[..colon];
    if is_valid_uri_scheme(scheme) {
        Some((scheme, &uri[colon + 1..]))
    } else {
        None
    }
}

fn remove_dot_segments(path: &str) -> String {
    let leading_slash = path.starts_with('/');
    let trailing_slash = path.ends_with('/') && path.len() > 1;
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

fn resolve_uri(base: &str, rel: &str) -> Option<String> {
    if rel.is_empty() {
        return if base.is_empty() {
            None
        } else {
            Some(base.to_owned())
        };
    }

    // If `rel` already has a valid scheme, return it directly.
    if split_uri_scheme(rel).is_some() {
        return Some(rel.to_owned());
    }

    let (base_scheme, base_rest) = match split_uri_scheme(base) {
        Some(parts) => parts,
        None => {
            // Relative base fallback: resolve against directory of base if present.
            if base.is_empty() {
                return Some(rel.to_owned());
            }
            let dir = match base.rfind('/') {
                Some(idx) => &base[..=idx],
                None => "",
            };
            return Some(format!("{dir}{rel}"));
        }
    };

    if let Some(after_slashes) = rel.strip_prefix("//") {
        return Some(format!("{base_scheme}://{after_slashes}"));
    }

    // Strip fragment from base.
    let base_no_frag = base_rest.split('#').next().unwrap_or(base_rest);
    let (base_no_query, base_query) = match base_no_frag.find('?') {
        Some(q) => (&base_no_frag[..q], Some(&base_no_frag[q..])),
        None => (base_no_frag, None),
    };

    let (base_auth, base_path) = if let Some(rest) = base_no_query.strip_prefix("//") {
        match rest.find('/') {
            Some(slash) => (Some(&rest[..slash]), &rest[slash..]),
            None => (Some(rest), ""),
        }
    } else {
        (None, base_no_query)
    };

    if rel.starts_with('#') {
        return Some(format!("{base_scheme}:{base_no_frag}{rel}"));
    }

    if rel.starts_with('?') {
        return Some(format!("{base_scheme}:{base_no_query}{rel}"));
    }

    let (rel_path_and_query, rel_frag) = match rel.find('#') {
        Some(f) => (&rel[..f], Some(&rel[f..])),
        None => (rel, None),
    };
    let (rel_path, rel_query) = match rel_path_and_query.find('?') {
        Some(q) => (&rel_path_and_query[..q], Some(&rel_path_and_query[q..])),
        None => (rel_path_and_query, None),
    };

    let merged_path = if rel_path.starts_with('/') {
        remove_dot_segments(rel_path)
    } else if base_auth.is_some() && base_path.is_empty() {
        remove_dot_segments(&format!("/{rel_path}"))
    } else {
        let dir = match base_path.rfind('/') {
            Some(idx) => &base_path[..=idx],
            None => "",
        };
        remove_dot_segments(&format!("{dir}{rel_path}"))
    };

    let mut result = String::new();
    result.push_str(base_scheme);
    result.push(':');
    if let Some(auth) = base_auth {
        result.push_str("//");
        result.push_str(auth);
    }
    result.push_str(&merged_path);
    if let Some(q) = rel_query.or(if rel_path.is_empty() { base_query } else { None }) {
        result.push_str(q);
    }
    if let Some(f) = rel_frag {
        result.push_str(f);
    }

    Some(result)
}

/// Helper to build a simple XSPF XML summary map of track URIs for inspection.
pub fn flatten_track_uris(node: &XspfInputItemNode) -> Vec<String> {
    let mut out = Vec::new();
    collect_uris(node, &mut out);
    out
}

fn collect_uris(node: &XspfInputItemNode, out: &mut Vec<String>) {
    if node.item.item_type != InputItemType::Directory {
        if let Some(uri) = node.item.get_uri() {
            if uri != INPUT_ITEM_URI_NOP || !node.item.meta.fields.is_empty() {
                out.push(uri.to_owned());
            }
        }
    }
    for child in &node.children {
        collect_uris(child, out);
    }
}

/// Returns metadata summary for a parsed playlist node.
pub fn collect_metadata_map(node: &XspfInputItemNode) -> HashMap<String, String> {
    node.item.meta.fields.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_checks_extension_and_mime_type() {
        let mut bad = XspfStream::new("file:///music/list.m3u");
        assert!(import_xspf(&mut bad).is_err());

        let mut by_ext = XspfStream::new("file:///music/list.XSPF?token=1");
        assert!(import_xspf(&mut by_ext).is_ok());
        assert!(by_ext.sys.is_some());
        close_xspf(&mut by_ext);
        assert!(by_ext.sys.is_none());

        let mut by_mime = XspfStream::new("http://example.com/playlist").with_mime_type(XSPF_MIME_TYPE);
        assert!(import_xspf(&mut by_mime).is_ok());
    }

    #[test]
    fn parses_xspf_tracks_metadata_and_relative_locations() {
        let xspf = r#"<?xml version="1.0" encoding="UTF-8"?>
<playlist version="1" xmlns="http://xspf.org/ns/0/" xml:base="http://example.com/media/list.xspf">
  <title>Roadtrip &amp; Chill</title>
  <trackList>
    <track>
      <location>tracks/song%201.mp3</location>
      <title>Track &#x23;1 &lt;Intro&gt;</title>
      <creator>Artist A</creator>
      <album>Album X</album>
      <trackNum>3</trackNum>
      <duration>125000</duration>
      <annotation>Live version</annotation>
      <image>covers/art.jpg</image>
      <meta rel="custom"/>
    </track>
    <track>
      <title>Missing Location</title>
    </track>
  </trackList>
</playlist>"#;

        let root = parse_xspf_str("http://example.com/other.xspf", xspf).expect("valid XSPF");
        assert_eq!(root.item.title(), Some("Roadtrip & Chill"));
        assert_eq!(root.children.len(), 2);

        let t0 = &root.children[0].item;
        assert_eq!(t0.get_uri(), Some("http://example.com/media/tracks/song%201.mp3"));
        assert_eq!(t0.title(), Some("Track #1 <Intro>"));
        assert_eq!(t0.artist(), Some("Artist A"));
        assert_eq!(t0.album(), Some("Album X"));
        assert_eq!(t0.track_num(), Some("3"));
        assert_eq!(t0.duration, vlc_tick_from_ms(125_000));
        assert_eq!(t0.description(), Some("Live version"));
        assert_eq!(t0.art_url(), Some("http://example.com/media/covers/art.jpg"));

        let t1 = &root.children[1].item;
        assert_eq!(t1.get_uri(), Some(INPUT_ITEM_URI_NOP));
        assert_eq!(t1.title(), Some("Missing Location"));
    }

    #[test]
    fn parses_vlc_extension_nodes_ids_options_and_unreferenced_tracks() {
        let xspf = r#"<?xml version="1.0" encoding="UTF-8"?>
<playlist version="1" xmlns="http://xspf.org/ns/0/" xmlns:vlc="http://www.videolan.org/vlc/playlist/0">
  <trackList>
    <track>
      <location>file:///a.ogg</location>
      <extension application="http://www.videolan.org/vlc/playlist/0">
        <vlc:id>0</vlc:id>
        <vlc:option>no-video</vlc:option>
      </extension>
    </track>
    <track>
      <location>file:///b.ogg</location>
      <extension application="http://www.videolan.org/vlc/playlist/0">
        <vlc:id>1</vlc:id>
      </extension>
    </track>
    <track>
      <location>file:///c.ogg</location>
      <extension application="http://example.org/other-app">
        <customNested><inner/></customNested>
      </extension>
    </track>
  </trackList>
  <extension application="http://www.videolan.org/vlc/playlist/0">
    <vlc:node title="Folder &amp; Mix">
      <vlc:item tid="0"/>
      <vlc:item tid="99"/>
    </vlc:node>
  </extension>
</playlist>"#;

        let root = parse_xspf_str("file:///playlist.xspf", xspf).expect("valid XSPF with VLC ext");
        // Track 2 had no vlc:id (skipped other-app extension), appended directly during trackList.
        // Folder node has tid=0 (a.ogg) appended during playlist extension.
        // Track 1 (tid=1, b.ogg) was unreferenced by <vlc:item>, so ReadDir appends it at the end.
        assert_eq!(root.children.len(), 3);
        assert_eq!(root.children[0].item.get_uri(), Some("file:///c.ogg"));

        let folder = &root.children[1];
        assert_eq!(folder.item.item_type, InputItemType::Directory);
        assert_eq!(folder.item.name.as_deref(), Some("Folder & Mix"));
        assert_eq!(folder.children.len(), 1);
        assert_eq!(folder.children[0].item.get_uri(), Some("file:///a.ogg"));
        assert_eq!(folder.children[0].item.options, vec!["no-video".to_owned()]);

        assert_eq!(root.children[2].item.get_uri(), Some("file:///b.ogg"));
    }

    #[test]
    fn rejects_invalid_root_and_empty_playlist() {
        let wrong_root = parse_xspf_str("file:///a.xspf", "<asx version=\"3.0\"></asx>");
        assert!(wrong_root.is_err());

        let empty_root = parse_xspf_str("file:///a.xspf", "<playlist version=\"1\"/>");
        assert!(empty_root.is_err());
    }

    #[test]
    fn xml_decode_and_mrl_helpers_match_vlc_rules() {
        assert_eq!(
            vlc_xml_decode("A &amp; B &lt;3&gt; &quot;ok&quot; &#65; &#x42;&#0;"),
            "A & B <3> \"ok\" A B"
        );
        assert_eq!(
            process_mrl("sub dir/song.mp3", "https://cdn.example.com/pl/list.xspf").as_deref(),
            Some("https://cdn.example.com/pl/sub%20dir/song.mp3")
        );
        assert_eq!(
            process_mrl(r"C:\Music\my track.flac", "file:///list.xspf").as_deref(),
            Some("file:///C:/Music/my%20track.flac")
        );
        assert_eq!(c_atoi("  -42abc"), -42);
    }
}
