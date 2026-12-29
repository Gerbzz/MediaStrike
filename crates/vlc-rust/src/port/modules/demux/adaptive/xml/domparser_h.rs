//! Pure-Rust port of `videolan/vlc` header `modules/demux/adaptive/xml/DOMParser.h`
//! (and its associated DOM parsing logic from `DOMParser.cpp`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/demux/adaptive/xml/DOMParser.h`
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller <christopher.mueller@itec.uni-klu.ac.at>
//!            Christian Timmerer  <christian.timmerer@itec.uni-klu.ac.at>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use std::collections::HashMap;
use std::fmt;
use std::io::Read;
use std::sync::Arc;

use crate::prelude::*;

/// Shared interned XML namespace string (`adaptive::xml::Namespaces::Entry` / `Ptr`).
pub type NamespaceEntry = String;
pub type NamespacePtr = Arc<NamespaceEntry>;

/// XML namespace table (`adaptive::xml::Namespaces`).
///
/// Interns namespace URI strings so nodes and attributes sharing a namespace
/// reference the same allocation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Namespaces {
    nss: Vec<NamespacePtr>,
}

impl Namespaces {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers `ns` (treating `None` as `""`) and returns a shared handle.
    pub fn register_namespace(&mut self, ns: Option<&str>) -> NamespacePtr {
        let target = ns.unwrap_or("");
        if let Some(existing) = self.get_namespace(target) {
            return existing;
        }
        let ptr = Arc::new(target.to_owned());
        self.nss.push(Arc::clone(&ptr));
        ptr
    }

    /// Looks up a previously registered namespace URI.
    pub fn get_namespace(&self, ns: &str) -> Option<NamespacePtr> {
        self.nss.iter().find(|entry| entry.as_str() == ns).cloned()
    }
}

/// XML attribute belonging to a [`Node`] (`adaptive::xml::Node::Attribute`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    pub name: String,
    pub value: String,
    pub ns: NamespacePtr,
}

impl Attribute {
    pub fn matches(&self, name: &str, ns: &str) -> bool {
        self.ns.as_str() == ns && self.name == name
    }
}

/// DOM element node (`adaptive::xml::Node`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    sub_nodes: Vec<Node>,
    attributes: Vec<Attribute>,
    name: String,
    ns: NamespacePtr,
    text: String,
}

impl Node {
    pub fn new(name: impl Into<String>, ns: NamespacePtr) -> Self {
        Self {
            sub_nodes: Vec::new(),
            attributes: Vec::new(),
            name: name.into(),
            ns,
            text: String::new(),
        }
    }

    pub fn get_sub_nodes(&self) -> &[Node] {
        &self.sub_nodes
    }

    pub fn get_sub_nodes_mut(&mut self) -> &mut Vec<Node> {
        &mut self.sub_nodes
    }

    pub fn add_sub_node(&mut self, node: Node) {
        self.sub_nodes.push(node);
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn get_namespace(&self) -> &str {
        self.ns.as_str()
    }

    pub fn has_attribute(&self, key: &str) -> bool {
        self.has_attribute_ns(key, "")
    }

    pub fn has_attribute_ns(&self, key: &str, ns: &str) -> bool {
        self.attributes
            .iter()
            .any(|attr| attr.name == key && attr.ns.as_str() == ns)
    }

    pub fn add_attribute(
        &mut self,
        key: impl Into<String>,
        ns: NamespacePtr,
        value: impl Into<String>,
    ) {
        self.attributes.push(Attribute {
            name: key.into(),
            value: value.into(),
            ns,
        });
    }

    pub fn get_attribute_value(&self, key: &str) -> &str {
        self.get_attribute_value_ns(key, "")
    }

    pub fn get_attribute_value_ns(&self, key: &str, ns: &str) -> &str {
        self.attributes
            .iter()
            .find(|attr| attr.name == key && attr.ns.as_str() == ns)
            .map(|attr| attr.value.as_str())
            .unwrap_or("")
    }

    pub fn get_text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    pub fn get_attributes(&self) -> &[Attribute] {
        &self.attributes
    }

    pub fn matches(&self, name: &str, ns: &str) -> bool {
        self.ns.as_str() == ns && self.name == name
    }
}

/// Byte stream abstraction mirroring VLC's `stream_t *` input to `DOMParser`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XmlStream {
    data: Vec<u8>,
}

impl XmlStream {
    pub fn from_bytes(bytes: impl Into<Vec<u8>>) -> Self {
        Self { data: bytes.into() }
    }

    pub fn from_xml_str(xml: &str) -> Self {
        Self {
            data: xml.as_bytes().to_vec(),
        }
    }

    pub fn from_reader<R: Read>(mut reader: R) -> VlcResult<Self> {
        let mut data = Vec::new();
        reader
            .read_to_end(&mut data)
            .map_err(|err| VlcError::Io(err.to_string()))?;
        Ok(Self { data })
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }
}

/// Token types emitted by [`XmlReader`], matching `include/vlc_xml.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(i32)]
pub enum XmlReaderNodeType {
    Error = -1,
    None = 0,
    StartElem = 1,
    EndElem = 2,
    Text = 3,
}

pub const XML_READER_ERROR: i32 = XmlReaderNodeType::Error as i32;
pub const XML_READER_NONE: i32 = XmlReaderNodeType::None as i32;
pub const XML_READER_STARTELEM: i32 = XmlReaderNodeType::StartElem as i32;
pub const XML_READER_ENDELEM: i32 = XmlReaderNodeType::EndElem as i32;
pub const XML_READER_TEXT: i32 = XmlReaderNodeType::Text as i32;

const XMLNS_NAMESPACE: &str = "http://www.w3.org/2000/xmlns/";
const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";

#[derive(Debug, Clone, Default)]
struct NamespaceScope {
    default_ns: Option<String>,
    prefixes: HashMap<String, String>,
}

#[derive(Debug, Clone)]
struct ParsedAttr {
    name: String,
    value: String,
    ns: Option<String>,
}

/// Pull-based namespace-aware XML reader mirroring VLC's `xml_reader_t`.
#[derive(Debug, Clone)]
pub struct XmlReader {
    input: String,
    pos: usize,
    errored: bool,
    ns_stack: Vec<NamespaceScope>,
    open_tags: Vec<String>,
    pending_pop: bool,
    current_is_empty: bool,
    current_attrs: Vec<ParsedAttr>,
    attr_cursor: usize,
}

impl XmlReader {
    /// Creates a new XML pull reader from a [`XmlStream`] (`xml_ReaderCreate`).
    pub fn from_stream(stream: &XmlStream) -> Option<Self> {
        let Ok(raw) = std::str::from_utf8(stream.as_bytes()) else {
            return None;
        };
        let stripped = raw.strip_prefix('\u{FEFF}').unwrap_or(raw);
        Some(Self {
            input: stripped.to_owned(),
            pos: 0,
            errored: false,
            ns_stack: Vec::new(),
            open_tags: Vec::new(),
            pending_pop: false,
            current_is_empty: false,
            current_attrs: Vec::new(),
            attr_cursor: 0,
        })
    }

    /// Advances to the next XML node (`xml_ReaderNextNodeNS`).
    pub fn next_node_ns(&mut self) -> (XmlReaderNodeType, String, Option<String>) {
        if self.pending_pop {
            self.ns_stack.pop();
            self.pending_pop = false;
        }
        self.current_attrs.clear();
        self.attr_cursor = 0;
        self.current_is_empty = false;

        loop {
            if self.errored {
                return (XmlReaderNodeType::Error, String::new(), None);
            }

            let bytes = self.input.as_bytes();
            if self.pos >= bytes.len() {
                return (XmlReaderNodeType::None, String::new(), None);
            }

            if bytes[self.pos] != b'<' {
                let start = self.pos;
                let end = bytes[start..]
                    .iter()
                    .position(|&b| b == b'<')
                    .map(|off| start + off)
                    .unwrap_or(bytes.len());
                self.pos = end;
                let text = unescape_xml(&self.input[start..end]);
                return (XmlReaderNodeType::Text, text, None);
            }

            let rest = &self.input[self.pos..];
            if rest.starts_with("<!--") {
                let Some(end_rel) = rest[4..].find("-->") else {
                    self.errored = true;
                    return (XmlReaderNodeType::Error, String::new(), None);
                };
                self.pos += 4 + end_rel + 3;
                continue;
            }

            if rest.starts_with("<![CDATA[") {
                let Some(end_rel) = rest[9..].find("]]>") else {
                    self.errored = true;
                    return (XmlReaderNodeType::Error, String::new(), None);
                };
                let text = rest[9..9 + end_rel].to_owned();
                self.pos += 9 + end_rel + 3;
                return (XmlReaderNodeType::Text, text, None);
            }

            if rest.starts_with("<?") {
                let Some(end_rel) = rest[2..].find("?>") else {
                    self.errored = true;
                    return (XmlReaderNodeType::Error, String::new(), None);
                };
                self.pos += 2 + end_rel + 2;
                continue;
            }

            if rest.starts_with("<!") {
                if !self.skip_declaration() {
                    self.errored = true;
                    return (XmlReaderNodeType::Error, String::new(), None);
                }
                continue;
            }

            if rest.starts_with("</") {
                return self.parse_end_element();
            }

            return self.parse_start_element();
        }
    }

    /// Returns the next attribute of the current start element (`xml_ReaderNextAttrNS`).
    pub fn next_attr_ns(&mut self) -> Option<(String, String, Option<String>)> {
        let attr = self.current_attrs.get(self.attr_cursor)?;
        self.attr_cursor += 1;
        Some((attr.name.clone(), attr.value.clone(), attr.ns.clone()))
    }

    /// Returns `true` when the current element is self-closing (`xml_ReaderIsEmptyElement`).
    pub fn is_empty_element(&self) -> bool {
        self.current_is_empty
    }

    fn skip_declaration(&mut self) -> bool {
        let bytes = self.input.as_bytes();
        let mut i = self.pos + 2;
        let mut bracket_depth: usize = 0;
        let mut quote: Option<u8> = None;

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
                    b'>' if bracket_depth == 0 => {
                        self.pos = i + 1;
                        return true;
                    }
                    _ => {}
                }
            }
            i += 1;
        }
        false
    }

    fn parse_end_element(&mut self) -> (XmlReaderNodeType, String, Option<String>) {
        self.pos += 2; // skip "</"
        let Some(qname) = self.read_name() else {
            self.errored = true;
            return (XmlReaderNodeType::Error, String::new(), None);
        };
        self.skip_ws();
        let bytes = self.input.as_bytes();
        if self.pos >= bytes.len() || bytes[self.pos] != b'>' {
            self.errored = true;
            return (XmlReaderNodeType::Error, String::new(), None);
        }
        self.pos += 1;

        if self.open_tags.pop().as_deref() != Some(qname.as_str()) {
            self.errored = true;
            return (XmlReaderNodeType::Error, String::new(), None);
        }

        let ns = self.resolve_element_ns(&qname);
        self.pending_pop = true;
        (XmlReaderNodeType::EndElem, qname, ns)
    }

    fn parse_start_element(&mut self) -> (XmlReaderNodeType, String, Option<String>) {
        self.pos += 1; // skip '<'
        let Some(qname) = self.read_name() else {
            self.errored = true;
            return (XmlReaderNodeType::Error, String::new(), None);
        };

        let mut raw_attrs: Vec<(String, String)> = Vec::new();
        let mut scope = NamespaceScope::default();
        let bytes_len = self.input.len();

        let is_empty = loop {
            self.skip_ws();
            let bytes = self.input.as_bytes();
            if self.pos >= bytes_len {
                self.errored = true;
                return (XmlReaderNodeType::Error, String::new(), None);
            }
            if bytes[self.pos] == b'>' {
                self.pos += 1;
                break false;
            }
            if self.input[self.pos..].starts_with("/>") {
                self.pos += 2;
                break true;
            }

            let Some(attr_name) = self.read_name() else {
                self.errored = true;
                return (XmlReaderNodeType::Error, String::new(), None);
            };
            self.skip_ws();
            let bytes = self.input.as_bytes();
            if self.pos >= bytes.len() || bytes[self.pos] != b'=' {
                self.errored = true;
                return (XmlReaderNodeType::Error, String::new(), None);
            }
            self.pos += 1;
            self.skip_ws();

            let Some(attr_val) = self.read_quoted_value() else {
                self.errored = true;
                return (XmlReaderNodeType::Error, String::new(), None);
            };

            if attr_name == "xmlns" {
                scope.default_ns = Some(attr_val.clone());
            } else if let Some(prefix) = attr_name.strip_prefix("xmlns:") {
                scope.prefixes.insert(prefix.to_owned(), attr_val.clone());
            }
            raw_attrs.push((attr_name, attr_val));
        };

        self.ns_stack.push(scope);

        let elem_ns = self.resolve_element_ns(&qname);
        self.current_attrs = raw_attrs
            .into_iter()
            .map(|(name, value)| {
                let ns = self.resolve_attr_ns(&name);
                ParsedAttr { name, value, ns }
            })
            .collect();

        self.current_is_empty = is_empty;
        if is_empty {
            self.pending_pop = true;
        } else {
            self.open_tags.push(qname.clone());
        }

        (XmlReaderNodeType::StartElem, qname, elem_ns)
    }

    fn resolve_element_ns(&self, qname: &str) -> Option<String> {
        if let Some((prefix, _)) = qname.split_once(':') {
            if prefix == "xml" {
                return Some(XML_NAMESPACE.to_owned());
            }
            for scope in self.ns_stack.iter().rev() {
                if let Some(uri) = scope.prefixes.get(prefix) {
                    return if uri.is_empty() { None } else { Some(uri.clone()) };
                }
            }
            None
        } else {
            for scope in self.ns_stack.iter().rev() {
                if let Some(uri) = &scope.default_ns {
                    return if uri.is_empty() { None } else { Some(uri.clone()) };
                }
            }
            None
        }
    }

    fn resolve_attr_ns(&self, qname: &str) -> Option<String> {
        if qname == "xmlns" || qname.starts_with("xmlns:") {
            return Some(XMLNS_NAMESPACE.to_owned());
        }
        let (prefix, _) = qname.split_once(':')?;
        if prefix == "xml" {
            return Some(XML_NAMESPACE.to_owned());
        }
        for scope in self.ns_stack.iter().rev() {
            if let Some(uri) = scope.prefixes.get(prefix) {
                return if uri.is_empty() { None } else { Some(uri.clone()) };
            }
        }
        None
    }

    fn skip_ws(&mut self) {
        let bytes = self.input.as_bytes();
        while self.pos < bytes.len() && bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn read_name(&mut self) -> Option<String> {
        let start = self.pos;
        let bytes = self.input.as_bytes();
        while self.pos < bytes.len() {
            let b = bytes[self.pos];
            if b.is_ascii_whitespace()
                || matches!(b, b'>' | b'/' | b'=' | b'<' | b'"' | b'\'')
            {
                break;
            }
            self.pos += 1;
        }
        if self.pos == start {
            None
        } else {
            Some(self.input[start..self.pos].to_owned())
        }
    }

    fn read_quoted_value(&mut self) -> Option<String> {
        let bytes = self.input.as_bytes();
        if self.pos >= bytes.len() {
            return None;
        }
        let quote = bytes[self.pos];
        if quote != b'"' && quote != b'\'' {
            return None;
        }
        self.pos += 1;
        let start = self.pos;
        while self.pos < bytes.len() && bytes[self.pos] != quote {
            self.pos += 1;
        }
        if self.pos >= bytes.len() {
            return None;
        }
        let raw = &self.input[start..self.pos];
        self.pos += 1;
        Some(unescape_xml(raw))
    }
}

fn unescape_xml(input: &str) -> String {
    if !input.contains('&') {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];
        if let Some(semi_idx) = after_amp.find(';') {
            let entity = &after_amp[..semi_idx];
            if let Some(decoded) = decode_xml_entity(entity) {
                out.push_str(&decoded);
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

fn decode_xml_entity(entity: &str) -> Option<String> {
    match entity {
        "amp" => Some("&".to_owned()),
        "lt" => Some("<".to_owned()),
        "gt" => Some(">".to_owned()),
        "quot" => Some("\"".to_owned()),
        "apos" => Some("'".to_owned()),
        _ => {
            if let Some(hex) = entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
            {
                let code = u32::from_str_radix(hex, 16).ok()?;
                char::from_u32(code).map(|c| c.to_string())
            } else if let Some(digits) = entity.strip_prefix('#') {
                let code = digits.parse::<u32>().ok()?;
                char::from_u32(code).map(|c| c.to_string())
            } else {
                None
            }
        }
    }
}

/// Adaptive XML DOM parser (`adaptive::xml::DOMParser`).
///
/// Builds an owned tree of [`Node`] values from an [`XmlStream`] using a
/// pull-based [`XmlReader`] and a [`Namespaces`] interning table.
#[derive(Debug, Clone, Default)]
pub struct DOMParser {
    nss: Namespaces,
    root: Option<Node>,
    stream: Option<XmlStream>,
    vlc_reader: Option<XmlReader>,
}

impl DOMParser {
    /// Constructs an unbound `DOMParser` (`DOMParser::DOMParser()`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Constructs a `DOMParser` bound to `stream` (`DOMParser::DOMParser(stream_t *stream)`).
    pub fn with_stream(stream: XmlStream) -> Self {
        Self {
            nss: Namespaces::new(),
            root: None,
            stream: Some(stream),
            vlc_reader: None,
        }
    }

    /// Parses the bound stream into a DOM tree (`DOMParser::parse(bool)`).
    ///
    /// When `strict` is `true`, unclosed elements or parser errors discard the
    /// partial tree and return `false`. When `strict` is `false`, a partially
    /// built root node may still be recovered on premature EOF.
    pub fn parse(&mut self, strict: bool) -> bool {
        let Some(stream) = self.stream.as_ref() else {
            return false;
        };

        if self.vlc_reader.is_none() {
            self.vlc_reader = XmlReader::from_stream(stream);
            if self.vlc_reader.is_none() {
                return false;
            }
        }

        self.root = self.process_node(strict);
        self.root.is_some()
    }

    /// Resets parser state for a new stream (`DOMParser::reset(stream_t *)`).
    pub fn reset(&mut self, stream: Option<XmlStream>) -> bool {
        self.stream = stream;
        if self.vlc_reader.is_none() {
            return true;
        }
        self.root = None;
        self.vlc_reader = self.stream.as_ref().and_then(XmlReader::from_stream);
        self.vlc_reader.is_some()
    }

    /// Returns a reference to the parsed root [`Node`] (`DOMParser::getRootNode()`).
    pub fn get_root_node(&self) -> Option<&Node> {
        self.root.as_ref()
    }

    /// Returns a mutable reference to the parsed root [`Node`].
    pub fn get_root_node_mut(&mut self) -> Option<&mut Node> {
        self.root.as_mut()
    }

    /// Takes ownership of the parsed root [`Node`], leaving `None` behind.
    pub fn take_root_node(&mut self) -> Option<Node> {
        self.root.take()
    }

    /// Prints the DOM tree to standard error (`DOMParser::print()`).
    pub fn print(&self) {
        let formatted = self.format_tree();
        if !formatted.is_empty() {
            eprint!("{formatted}");
        }
    }

    /// Formats the DOM tree recursively into a `String` using `DOMParser::print(Node*, int)`.
    pub fn format_tree(&self) -> String {
        let mut out = String::new();
        if let Some(root) = &self.root {
            let _ = Self::print_node(root, 0, &mut out);
        }
        out
    }

    /// Writes the DOM tree recursively to `out`.
    pub fn print_to(&self, out: &mut dyn fmt::Write) -> fmt::Result {
        if let Some(root) = &self.root {
            Self::print_node(root, 0, out)?;
        }
        Ok(())
    }

    fn process_node(&mut self, strict: bool) -> Option<Node> {
        let mut lifo: Vec<Node> = Vec::new();

        loop {
            let (node_type, data, ns) = {
                let reader = self.vlc_reader.as_mut()?;
                reader.next_node_ns()
            };

            match node_type {
                XmlReaderNodeType::StartElem => {
                    let ns_ptr = self.nss.register_namespace(ns.as_deref());
                    let empty = self
                        .vlc_reader
                        .as_ref()
                        .map(|r| r.is_empty_element())
                        .unwrap_or(false);
                    let unprefixed = match data.find(':') {
                        Some(pos) => &data[pos + 1..],
                        None => data.as_str(),
                    };
                    let mut node = Node::new(unprefixed, ns_ptr);
                    self.add_attributes_to_node(&mut node);

                    if empty && !lifo.is_empty() {
                        if let Some(parent) = lifo.last_mut() {
                            parent.add_sub_node(node);
                        }
                    } else {
                        lifo.push(node);
                    }
                }
                XmlReaderNodeType::Text => {
                    if let Some(top) = lifo.last_mut() {
                        top.set_text(data);
                    }
                }
                XmlReaderNodeType::EndElem => {
                    let node = lifo.pop()?;
                    if let Some(parent) = lifo.last_mut() {
                        parent.add_sub_node(node);
                    } else {
                        return Some(node);
                    }
                }
                XmlReaderNodeType::None | XmlReaderNodeType::Error => break,
            }
        }

        while lifo.len() > 1 {
            if let Some(child) = lifo.pop() {
                if let Some(parent) = lifo.last_mut() {
                    parent.add_sub_node(child);
                }
            }
        }

        let node = lifo.pop();
        if strict && node.is_some() {
            return None;
        }
        node
    }

    fn add_attributes_to_node(&mut self, node: &mut Node) {
        while let Some((attr_name, attr_value, ns)) = self
            .vlc_reader
            .as_mut()
            .and_then(XmlReader::next_attr_ns)
        {
            let ptr = self.nss.register_namespace(Some(ns.as_deref().unwrap_or("")));
            node.add_attribute(attr_name, ptr, attr_value);
        }
    }

    fn print_node(node: &Node, offset: usize, out: &mut dyn fmt::Write) -> fmt::Result {
        for _ in 0..offset {
            out.write_str(" ")?;
        }
        out.write_str(node.get_name())?;
        for attr in node.get_attributes() {
            write!(out, " {}={}", attr.name, attr.value)?;
        }
        out.write_str("\n")?;

        let next_offset = offset + 1;
        for child in node.get_sub_nodes() {
            Self::print_node(child, next_offset, out)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mpd_with_namespaces_prefixes_empty_elements_and_attributes() {
        let xml = concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
            "<MPD xmlns=\"urn:mpeg:dash:schema:mpd:2011\" ",
            "xmlns:cenc=\"urn:mpeg:cenc:2013\" type=\"static\">",
            "<Period id=\"p0\">",
            "<AdaptationSet mimeType=\"video/mp4\">",
            "<cenc:pssh>AAAA</cenc:pssh>",
            "<SegmentTemplate timescale=\"90000\"/>",
            "<BaseURL>https://cdn.example.test/seg/</BaseURL>",
            "</AdaptationSet>",
            "</Period>",
            "</MPD>"
        );

        let mut parser = DOMParser::with_stream(XmlStream::from_xml_str(xml));
        assert!(parser.parse(true));

        let root = parser.get_root_node().expect("root MPD node");
        assert_eq!(root.get_name(), "MPD");
        assert_eq!(root.get_namespace(), "urn:mpeg:dash:schema:mpd:2011");
        assert_eq!(root.get_attribute_value("type"), "static");
        assert!(root.has_attribute("type"));
        assert!(!root.has_attribute("missing"));

        let period = &root.get_sub_nodes()[0];
        assert_eq!(period.get_name(), "Period");
        assert_eq!(period.get_attribute_value("id"), "p0");

        let aset = &period.get_sub_nodes()[0];
        let children = aset.get_sub_nodes();
        assert_eq!(children.len(), 3);
        assert_eq!(children[0].get_name(), "pssh");
        assert_eq!(children[0].get_namespace(), "urn:mpeg:cenc:2013");
        assert_eq!(children[0].get_text(), "AAAA");
        assert_eq!(children[1].get_name(), "SegmentTemplate");
        assert_eq!(children[1].get_attribute_value("timescale"), "90000");
        assert_eq!(children[2].get_name(), "BaseURL");
        assert_eq!(children[2].get_text(), "https://cdn.example.test/seg/");

        let tree = parser.format_tree();
        assert!(tree.contains("MPD "));
        assert!(tree.contains(" Period id=p0\n"));
        assert!(tree.contains("   SegmentTemplate timescale=90000\n"));
    }

    #[test]
    fn strict_vs_lenient_handling_on_truncated_stream_and_reset() {
        let truncated = "<MPD type=\"dynamic\"><Period id=\"p1\"><BaseURL>http://host/init.mp4";
        let mut parser = DOMParser::with_stream(XmlStream::from_xml_str(truncated));

        assert!(!parser.parse(true));
        assert!(parser.get_root_node().is_none());

        assert!(parser.reset(Some(XmlStream::from_xml_str(truncated))));
        assert!(parser.parse(false));

        let root = parser.get_root_node().expect("partial root in lenient mode");
        assert_eq!(root.get_name(), "MPD");
        assert_eq!(root.get_attribute_value("type"), "dynamic");
        let period = &root.get_sub_nodes()[0];
        assert_eq!(period.get_name(), "Period");
        assert_eq!(period.get_sub_nodes()[0].get_text(), "http://host/init.mp4");

        // Resetting to None clears root and reports no stream reader.
        assert!(!parser.reset(None));
        assert!(parser.get_root_node().is_none());
        assert!(!parser.parse(false));
    }

    #[test]
    fn handles_entities_cdata_comments_and_mismatched_tags() {
        let xml = concat!(
            "<!-- leading comment -->",
            "<Root title=\"A &amp; B &#65;&#x42;\">",
            "<Text>1 &lt; 2 &amp;&amp; 3 &gt; 2 &quot;ok&quot; &apos;yes&apos;</Text>",
            "<Raw><![CDATA[x < y & z]]></Raw>",
            "</Root>"
        );
        let mut parser = DOMParser::with_stream(XmlStream::from_xml_str(xml));
        assert!(parser.parse(true));
        let root = parser.get_root_node().unwrap();
        assert_eq!(root.get_attribute_value("title"), "A & B AB");
        assert_eq!(root.get_sub_nodes()[0].get_text(), "1 < 2 && 3 > 2 \"ok\" 'yes'");
        assert_eq!(root.get_sub_nodes()[1].get_text(), "x < y & z");

        let bad_xml = "<MPD><Period></MPD>";
        let mut bad_parser = DOMParser::with_stream(XmlStream::from_xml_str(bad_xml));
        assert!(!bad_parser.parse(true));
        assert!(bad_parser.get_root_node().is_none());
    }

    #[test]
    fn unbound_parser_and_reader_io_construction() {
        let mut unbound = DOMParser::new();
        assert!(!unbound.parse(true));
        assert!(unbound.reset(None));

        let cursor = std::io::Cursor::new(b"<Ping ok='1'><Pong/></Ping>".to_vec());
        let stream = XmlStream::from_reader(cursor).expect("read from cursor");
        assert!(unbound.reset(Some(stream)));
        assert!(unbound.parse(true));
        let root = unbound.take_root_node().expect("root node");
        assert_eq!(root.get_name(), "Ping");
        assert_eq!(root.get_attribute_value("ok"), "1");
        assert_eq!(root.get_sub_nodes()[0].get_name(), "Pong");
        assert!(unbound.get_root_node().is_none());
    }
}
