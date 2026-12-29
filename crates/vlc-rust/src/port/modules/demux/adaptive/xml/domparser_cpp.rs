//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/xml/DOMParser.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/demux/adaptive/xml/DOMParser.cpp` (~203 LOC)
//! - Companion headers: `DOMParser.h`, `Node.h`, `Namespaces.hpp`, `include/vlc_xml.h`
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: LGPL-2.1-or-later

#![allow(unused_imports)]

use crate::prelude::*;
use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::Arc;

/// Standard XML namespace URI for `xmlns` declarations.
pub const XMLNS_NAMESPACE: &str = "http://www.w3.org/2000/xmlns/";
/// Standard XML namespace URI for the reserved `xml` prefix.
pub const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";

/// Shared pointer to an interned namespace URI (`adaptive::xml::Namespaces::Ptr`).
pub type NamespacePtr = Arc<String>;

/// Registry of interned XML namespace URIs (`adaptive::xml::Namespaces`).
#[derive(Debug, Clone, Default)]
pub struct Namespaces {
    nss: Vec<NamespacePtr>,
}

impl Namespaces {
    /// Creates an empty namespace registry.
    pub fn new() -> Self {
        Self { nss: Vec::new() }
    }

    /// Registers `ns` (treating `None` as `""`) and returns a shared handle.
    pub fn register_namespace(&mut self, ns: Option<&str>) -> NamespacePtr {
        let uri = ns.unwrap_or("");
        if let Some(existing) = self.get_namespace(uri) {
            return existing;
        }
        let ptr = Arc::new(uri.to_string());
        self.nss.push(Arc::clone(&ptr));
        ptr
    }

    /// Looks up a previously registered namespace URI.
    pub fn get_namespace(&self, ns: &str) -> Option<NamespacePtr> {
        self.nss.iter().find(|e| e.as_str() == ns).cloned()
    }

    /// Returns the number of registered namespaces.
    pub fn len(&self) -> usize {
        self.nss.len()
    }

    /// Returns `true` if no namespaces are registered.
    pub fn is_empty(&self) -> bool {
        self.nss.is_empty()
    }
}

/// XML element attribute (`adaptive::xml::Node::Attribute`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    pub name: String,
    pub value: String,
    pub ns: NamespacePtr,
}

impl Attribute {
    /// Returns `true` if both attribute local name and namespace URI match.
    pub fn matches(&self, name: &str, ns: &str) -> bool {
        self.ns.as_str() == ns && self.name == name
    }
}

/// DOM tree node (`adaptive::xml::Node`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    sub_nodes: Vec<Node>,
    attributes: Vec<Attribute>,
    name: String,
    ns: NamespacePtr,
    text: String,
}

impl Node {
    /// Creates a new DOM node with the given unprefixed `name` and namespace `ns`.
    pub fn new(name: impl Into<String>, ns: NamespacePtr) -> Self {
        Self {
            sub_nodes: Vec::new(),
            attributes: Vec::new(),
            name: name.into(),
            ns,
            text: String::new(),
        }
    }

    /// Returns child nodes (`Node::getSubNodes`).
    pub fn sub_nodes(&self) -> &[Node] {
        &self.sub_nodes
    }

    /// Returns a mutable slice/vector of child nodes.
    pub fn sub_nodes_mut(&mut self) -> &mut Vec<Node> {
        &mut self.sub_nodes
    }

    /// Appends a child node (`Node::addSubNode`).
    pub fn add_sub_node(&mut self, node: Node) {
        self.sub_nodes.push(node);
    }

    /// Returns the element local name (`Node::getName`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the element namespace URI (`Node::getNamespace`).
    pub fn namespace(&self) -> &str {
        self.ns.as_str()
    }

    /// Returns `true` if an attribute with empty namespace exists (`Node::hasAttribute`).
    pub fn has_attribute(&self, key: &str) -> bool {
        self.has_attribute_ns(key, "")
    }

    /// Returns `true` if an attribute matching `(key, ns)` exists.
    pub fn has_attribute_ns(&self, key: &str, ns: &str) -> bool {
        self.attributes
            .iter()
            .any(|a| a.name == key && a.ns.as_str() == ns)
    }

    /// Adds an attribute (`Node::addAttribute`).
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

    /// Returns attribute value for empty namespace, or `""` (`Node::getAttributeValue`).
    pub fn attribute_value(&self, key: &str) -> &str {
        self.attribute_value_ns(key, "")
    }

    /// Returns attribute value for `(key, ns)`, or `""`.
    pub fn attribute_value_ns(&self, key: &str, ns: &str) -> &str {
        self.attributes
            .iter()
            .find(|a| a.name == key && a.ns.as_str() == ns)
            .map(|a| a.value.as_str())
            .unwrap_or("")
    }

    /// Returns the node's text content (`Node::getText`).
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Replaces the node's text content (`Node::setText`).
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    /// Returns all attributes (`Node::getAttributes`).
    pub fn attributes(&self) -> &[Attribute] {
        &self.attributes
    }

    /// Returns `true` if both node name and namespace URI match (`Node::matches`).
    pub fn matches(&self, name: &str, ns: &str) -> bool {
        self.ns.as_str() == ns && self.name == name
    }
}

/// Token/node kind returned by `xml_ReaderNextNodeNS` (`include/vlc_xml.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(i32)]
pub enum XmlNodeType {
    Error = -1,
    None = 0,
    StartElem = 1,
    EndElem = 2,
    Text = 3,
}

/// Streaming XML reader interface mirroring VLC's `xml_reader_t`.
pub trait XmlReader {
    /// Advances to the next XML node and returns `(type, name_or_text, namespace_uri)`.
    fn next_node_ns(&mut self) -> (XmlNodeType, String, Option<String>);

    /// Advances to the next attribute of the current start element,
    /// returning `Some((attr_name, attr_value, namespace_uri))`.
    fn next_attr_ns(&mut self) -> Option<(String, String, Option<String>)>;

    /// Returns `true` if the current start element is self-closing (`<tag/>`).
    fn is_empty_element(&self) -> bool;

    /// Enables or suppresses reader error logging (`vlc_reader->obj.logger`).
    fn set_logger_enabled(&mut self, _enabled: bool) {}

    /// Returns whether reader error logging is currently enabled.
    fn logger_enabled(&self) -> bool {
        true
    }
}

/// Pure-Rust pull XML reader over a byte buffer (`xml_ReaderCreate` equivalent).
#[derive(Debug, Clone)]
pub struct SliceXmlReader {
    input: String,
    pos: usize,
    empty_element: bool,
    pending_attrs: VecDeque<(String, String, Option<String>)>,
    ns_scopes: Vec<Vec<(Option<String>, String)>>,
    logger_enabled: bool,
}

impl SliceXmlReader {
    /// Creates a new streaming XML reader over raw UTF-8 XML bytes.
    pub fn from_bytes(bytes: &[u8]) -> VlcResult<Self> {
        let mut s = std::str::from_utf8(bytes)
            .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 XML input: {e}")))?
            .to_string();
        if let Some(stripped) = s.strip_prefix('\u{FEFF}') {
            s = stripped.to_string();
        }
        Ok(Self {
            input: s,
            pos: 0,
            empty_element: false,
            pending_attrs: VecDeque::new(),
            ns_scopes: Vec::new(),
            logger_enabled: true,
        })
    }

    fn rest(&self) -> &str {
        &self.input[self.pos..]
    }

    fn skip_ws(&mut self) {
        let rest = self.rest();
        let trimmed_len = rest
            .char_indices()
            .find(|&(_, c)| !c.is_ascii_whitespace())
            .map(|(idx, _)| idx)
            .unwrap_or(rest.len());
        self.pos += trimmed_len;
    }

    fn resolve_ns(&self, prefix: Option<&str>, is_attr: bool) -> Option<String> {
        match prefix {
            Some("xml") => Some(XML_NAMESPACE.to_string()),
            Some("xmlns") => Some(XMLNS_NAMESPACE.to_string()),
            Some(pfx) => {
                for scope in self.ns_scopes.iter().rev() {
                    for (bound_pfx, uri) in scope.iter().rev() {
                        if bound_pfx.as_deref() == Some(pfx) {
                            return (!uri.is_empty()).then(|| uri.clone());
                        }
                    }
                }
                None
            }
            None => {
                if is_attr {
                    return None;
                }
                for scope in self.ns_scopes.iter().rev() {
                    for (bound_pfx, uri) in scope.iter().rev() {
                        if bound_pfx.is_none() {
                            return (!uri.is_empty()).then(|| uri.clone());
                        }
                    }
                }
                None
            }
        }
    }

    fn decode_entities(raw: &str) -> String {
        if !raw.contains('&') {
            return raw.to_string();
        }
        let mut out = String::with_capacity(raw.len());
        let mut i = 0;
        let bytes = raw.as_bytes();
        while i < bytes.len() {
            if bytes[i] == b'&' {
                if let Some(semi_rel) = raw[i + 1..].find(';') {
                    let entity = &raw[i + 1..i + 1 + semi_rel];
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
                        i += semi_rel + 2;
                        continue;
                    }
                }
            }
            let ch = raw[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
        out
    }

    fn parse_start_or_end_tag(&mut self) -> (XmlNodeType, String, Option<String>) {
        self.pending_attrs.clear();
        self.empty_element = false;

        // Skip '<'
        self.pos += 1;

        // End tag: </name>
        if self.rest().starts_with('/') {
            self.pos += 1;
            self.skip_ws();
            let rest = self.rest();
            let end_idx = match rest.find('>') {
                Some(idx) => idx,
                None => return (XmlNodeType::Error, String::new(), None),
            };
            let raw_name = rest[..end_idx].trim().to_string();
            if raw_name.is_empty() {
                return (XmlNodeType::Error, String::new(), None);
            }
            self.pos += end_idx + 1;
            let prefix = raw_name.split_once(':').map(|(p, _)| p);
            let ns = self.resolve_ns(prefix, false);
            self.ns_scopes.pop();
            return (XmlNodeType::EndElem, raw_name, ns);
        }

        // Start tag: <name ...> or <name .../>
        let name_start = self.pos;
        let name_len = self
            .rest()
            .char_indices()
            .find(|&(_, c)| c.is_ascii_whitespace() || c == '>' || c == '/')
            .map(|(idx, _)| idx)
            .unwrap_or_else(|| self.rest().len());
        let elem_name = self.input[name_start..name_start + name_len].to_string();
        if elem_name.is_empty() {
            return (XmlNodeType::Error, String::new(), None);
        }
        self.pos += name_len;

        let mut raw_attrs: Vec<(String, String)> = Vec::new();
        let mut scope_bindings: Vec<(Option<String>, String)> = Vec::new();

        loop {
            self.skip_ws();
            let rest = self.rest();
            if rest.is_empty() {
                return (XmlNodeType::Error, String::new(), None);
            }
            if rest.starts_with("/>") {
                self.pos += 2;
                self.empty_element = true;
                break;
            }
            if rest.starts_with('>') {
                self.pos += 1;
                self.empty_element = false;
                break;
            }

            let attr_len = rest
                .char_indices()
                .find(|&(_, c)| c == '=' || c.is_ascii_whitespace() || c == '>' || c == '/')
                .map(|(idx, _)| idx)
                .unwrap_or(rest.len());
            if attr_len == 0 {
                return (XmlNodeType::Error, String::new(), None);
            }
            let attr_name = rest[..attr_len].to_string();
            self.pos += attr_len;

            self.skip_ws();
            if !self.rest().starts_with('=') {
                return (XmlNodeType::Error, String::new(), None);
            }
            self.pos += 1;
            self.skip_ws();

            let quote = match self.rest().chars().next() {
                Some(q @ ('"' | '\'')) => q,
                _ => return (XmlNodeType::Error, String::new(), None),
            };
            self.pos += 1;

            let val_rest = self.rest();
            let val_end = match val_rest.find(quote) {
                Some(idx) => idx,
                None => return (XmlNodeType::Error, String::new(), None),
            };
            let attr_val = Self::decode_entities(&val_rest[..val_end]);
            self.pos += val_end + 1;

            if attr_name == "xmlns" {
                scope_bindings.push((None, attr_val.clone()));
            } else if let Some(pfx) = attr_name.strip_prefix("xmlns:") {
                scope_bindings.push((Some(pfx.to_string()), attr_val.clone()));
            }
            raw_attrs.push((attr_name, attr_val));
        }

        self.ns_scopes.push(scope_bindings);

        let elem_prefix = elem_name.split_once(':').map(|(p, _)| p);
        let elem_ns = self.resolve_ns(elem_prefix, false);

        for (attr_name, attr_val) in raw_attrs {
            let attr_ns = if attr_name == "xmlns" || attr_name.starts_with("xmlns:") {
                Some(XMLNS_NAMESPACE.to_string())
            } else {
                let pfx = attr_name.split_once(':').map(|(p, _)| p);
                self.resolve_ns(pfx, true)
            };
            self.pending_attrs.push_back((attr_name, attr_val, attr_ns));
        }

        if self.empty_element {
            self.ns_scopes.pop();
        }

        (XmlNodeType::StartElem, elem_name, elem_ns)
    }
}

impl XmlReader for SliceXmlReader {
    fn next_node_ns(&mut self) -> (XmlNodeType, String, Option<String>) {
        self.pending_attrs.clear();
        loop {
            let rest = self.rest();
            if rest.is_empty() {
                return (XmlNodeType::None, String::new(), None);
            }

            if rest.starts_with("<!--") {
                match rest[4..].find("-->") {
                    Some(idx) => {
                        self.pos += 4 + idx + 3;
                        continue;
                    }
                    None => return (XmlNodeType::Error, String::new(), None),
                }
            }

            if rest.starts_with("<?") {
                match rest[2..].find("?>") {
                    Some(idx) => {
                        self.pos += 2 + idx + 2;
                        continue;
                    }
                    None => return (XmlNodeType::Error, String::new(), None),
                }
            }

            if rest.starts_with("<![CDATA[") {
                match rest[9..].find("]]>") {
                    Some(idx) => {
                        let text = rest[9..9 + idx].to_string();
                        self.pos += 9 + idx + 3;
                        self.empty_element = false;
                        return (XmlNodeType::Text, text, None);
                    }
                    None => return (XmlNodeType::Error, String::new(), None),
                }
            }

            if rest.starts_with("<!") {
                match rest[2..].find('>') {
                    Some(idx) => {
                        self.pos += 2 + idx + 1;
                        continue;
                    }
                    None => return (XmlNodeType::Error, String::new(), None),
                }
            }

            if rest.starts_with('<') {
                return self.parse_start_or_end_tag();
            }

            let next_tag = rest.find('<').unwrap_or(rest.len());
            let text = Self::decode_entities(&rest[..next_tag]);
            self.pos += next_tag;
            self.empty_element = false;
            return (XmlNodeType::Text, text, None);
        }
    }

    fn next_attr_ns(&mut self) -> Option<(String, String, Option<String>)> {
        self.pending_attrs.pop_front()
    }

    fn is_empty_element(&self) -> bool {
        self.empty_element
    }

    fn set_logger_enabled(&mut self, enabled: bool) {
        self.logger_enabled = enabled;
    }

    fn logger_enabled(&self) -> bool {
        self.logger_enabled
    }
}

/// Adaptive XML DOM parser (`adaptive::xml::DOMParser`).
pub struct DOMParser {
    nss: Namespaces,
    root: Option<Node>,
    stream: Option<Vec<u8>>,
    vlc_reader: Option<Box<dyn XmlReader>>,
}

impl Default for DOMParser {
    fn default() -> Self {
        Self::empty()
    }
}

impl DOMParser {
    /// Creates an unbound parser with no input stream (`DOMParser::DOMParser()`).
    pub fn empty() -> Self {
        Self {
            nss: Namespaces::new(),
            root: None,
            stream: None,
            vlc_reader: None,
        }
    }

    /// Creates a parser bound to an XML byte stream (`DOMParser::DOMParser(stream_t *)`).
    pub fn new(stream: impl Into<Vec<u8>>) -> Self {
        Self {
            nss: Namespaces::new(),
            root: None,
            stream: Some(stream.into()),
            vlc_reader: None,
        }
    }

    /// Creates a parser from a UTF-8 XML string slice.
    pub fn from_xml_str(xml: &str) -> Self {
        Self::new(xml.as_bytes().to_vec())
    }

    /// Creates a parser with a custom `XmlReader` implementation.
    pub fn with_reader(reader: Box<dyn XmlReader>) -> Self {
        Self {
            nss: Namespaces::new(),
            root: None,
            stream: Some(Vec::new()),
            vlc_reader: Some(reader),
        }
    }

    /// Returns a reference to the parsed root DOM node (`DOMParser::getRootNode`).
    pub fn get_root_node(&self) -> Option<&Node> {
        self.root.as_ref()
    }

    /// Consumes and returns the parsed root DOM node if present.
    pub fn take_root_node(&mut self) -> Option<Node> {
        self.root.take()
    }

    /// Parses the bound stream into a DOM tree (`DOMParser::parse(bool b)`).
    ///
    /// When `strict` is `false`, reader error logging is temporarily suppressed
    /// and an unclosed root element remaining at EOF is returned instead of rejected.
    pub fn parse(&mut self, strict: bool) -> bool {
        if self.stream.is_none() && self.vlc_reader.is_none() {
            return false;
        }

        if self.vlc_reader.is_none() {
            let Some(bytes) = self.stream.as_deref() else {
                return false;
            };
            let Ok(reader) = SliceXmlReader::from_bytes(bytes) else {
                return false;
            };
            self.vlc_reader = Some(Box::new(reader));
        }

        let prev_logger = self
            .vlc_reader
            .as_ref()
            .map(|r| r.logger_enabled())
            .unwrap_or(true);
        if !strict {
            if let Some(reader) = self.vlc_reader.as_mut() {
                reader.set_logger_enabled(false);
            }
        }

        self.root = self.process_node(strict);

        if let Some(reader) = self.vlc_reader.as_mut() {
            reader.set_logger_enabled(prev_logger);
        }

        self.root.is_some()
    }

    /// Idiomatic `VlcResult` wrapper around [`DOMParser::parse`].
    pub fn parse_result(&mut self, strict: bool) -> VlcResult<&Node> {
        if self.stream.is_none() && self.vlc_reader.is_none() {
            return Err(VlcError::NoObj);
        }
        if !self.parse(strict) {
            return Err(VlcError::Generic("failed to parse XML DOM".to_string()));
        }
        self.root
            .as_ref()
            .ok_or_else(|| VlcError::Generic("missing XML root node".to_string()))
    }

    /// Resets the parser to a new stream (`DOMParser::reset(stream_t *s)`).
    pub fn reset(&mut self, stream: Option<Vec<u8>>) -> bool {
        self.stream = stream;
        if self.vlc_reader.is_none() {
            return true;
        }
        self.root = None;
        self.vlc_reader = None;

        let Some(bytes) = self.stream.as_deref() else {
            return false;
        };
        match SliceXmlReader::from_bytes(bytes) {
            Ok(reader) => {
                self.vlc_reader = Some(Box::new(reader));
                true
            }
            Err(_) => false,
        }
    }

    /// Builds the DOM tree using the LIFO node stack (`DOMParser::processNode`).
    fn process_node(&mut self, b_strict: bool) -> Option<Node> {
        let mut lifo: Vec<Node> = Vec::new();

        loop {
            let (node_type, data, ns) = {
                let reader = self.vlc_reader.as_mut()?;
                reader.next_node_ns()
            };

            match node_type {
                XmlNodeType::StartElem => {
                    let ptr = self.nss.register_namespace(ns.as_deref());
                    let empty = self
                        .vlc_reader
                        .as_ref()
                        .is_some_and(|r| r.is_empty_element());
                    let local_name = match data.split_once(':') {
                        Some((_, unprefixed)) => unprefixed,
                        None => data.as_str(),
                    };
                    let mut node = Node::new(local_name, ptr);
                    self.add_attributes_to_node(&mut node);

                    // Matches: `if (!lifo.empty()) lifo.top()->addSubNode(node); lifo.push(node);`
                    // followed by `if (empty && lifo.size() > 1) lifo.pop();`.
                    if empty && !lifo.is_empty() {
                        if let Some(parent) = lifo.last_mut() {
                            parent.add_sub_node(node);
                        }
                    } else {
                        lifo.push(node);
                    }
                }
                XmlNodeType::Text => {
                    if let Some(top) = lifo.last_mut() {
                        top.set_text(data);
                    }
                }
                XmlNodeType::EndElem => {
                    let node = lifo.pop()?;
                    if let Some(parent) = lifo.last_mut() {
                        parent.add_sub_node(node);
                    } else {
                        return Some(node);
                    }
                }
                XmlNodeType::None | XmlNodeType::Error => break,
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

        if b_strict && node.is_some() {
            return None;
        }

        node
    }

    /// Reads all attributes on the current start element onto `node` (`DOMParser::addAttributesToNode`).
    fn add_attributes_to_node(&mut self, node: &mut Node) {
        loop {
            let next = {
                let Some(reader) = self.vlc_reader.as_mut() else {
                    break;
                };
                reader.next_attr_ns()
            };
            let Some((attr_name, attr_value, ns)) = next else {
                break;
            };
            let ptr = self.nss.register_namespace(Some(ns.as_deref().unwrap_or("")));
            node.add_attribute(attr_name, ptr, attr_value);
        }
    }

    /// Formats a DOM subtree into `out` (`DOMParser::print(Node *, int)`).
    pub fn print_node<W: std::fmt::Write>(
        &self,
        node: &Node,
        offset: usize,
        out: &mut W,
    ) -> std::fmt::Result {
        for _ in 0..offset {
            out.write_str(" ")?;
        }
        out.write_str(node.name())?;
        for attr in node.attributes() {
            write!(out, " {}={}", attr.name, attr.value)?;
        }
        out.write_char('\n')?;

        let next_offset = offset + 1;
        for child in node.sub_nodes() {
            self.print_node(child, next_offset, out)?;
        }
        Ok(())
    }

    /// Formats the parsed DOM tree starting at `root` (`DOMParser::print()`).
    pub fn format_tree(&self) -> String {
        let mut out = String::new();
        if let Some(root) = self.root.as_ref() {
            let _ = self.print_node(root, 0, &mut out);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mpd_hierarchy_namespaces_attributes_and_text() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<mpd:MPD xmlns:mpd="urn:mpeg:dash:schema:mpd:2011" type="static" minBufferTime="PT2S">
  <mpd:Period id="1">
    <mpd:AdaptationSet mimeType="video/mp4">
      <mpd:BaseURL>https://cdn.example.com/seg&amp;init.mp4</mpd:BaseURL>
      <mpd:SegmentList duration="4"/>
    </mpd:AdaptationSet>
  </mpd:Period>
</mpd:MPD>"#;

        let mut parser = DOMParser::from_xml_str(xml);
        assert!(parser.parse(true));

        let root = parser.get_root_node().expect("root node");
        assert!(root.matches("MPD", "urn:mpeg:dash:schema:mpd:2011"));
        assert_eq!(root.attribute_value("type"), "static");
        assert_eq!(root.attribute_value("minBufferTime"), "PT2S");
        assert!(root.has_attribute("type"));
        assert!(!root.has_attribute("missing"));

        let period = &root.sub_nodes()[0];
        assert_eq!(period.name(), "Period");
        assert_eq!(period.attribute_value("id"), "1");

        let adapt = &period.sub_nodes()[0];
        assert_eq!(adapt.name(), "AdaptationSet");
        assert_eq!(adapt.sub_nodes().len(), 2);

        let base_url = &adapt.sub_nodes()[0];
        assert_eq!(base_url.name(), "BaseURL");
        assert_eq!(base_url.text(), "https://cdn.example.com/seg&init.mp4");

        let seg_list = &adapt.sub_nodes()[1];
        assert_eq!(seg_list.name(), "SegmentList");
        assert_eq!(seg_list.attribute_value("duration"), "4");
    }

    #[test]
    fn strict_vs_non_strict_and_unmatched_close_behavior() {
        // Unclosed tags: rejected in strict mode, recovered in non-strict mode.
        let unclosed = "<MPD><Period id=\"0\"><BaseURL>a.mp4</BaseURL>";
        let mut strict_parser = DOMParser::from_xml_str(unclosed);
        assert!(!strict_parser.parse(true));
        assert!(strict_parser.get_root_node().is_none());

        let mut lenient_parser = DOMParser::from_xml_str(unclosed);
        assert!(lenient_parser.parse(false));
        let root = lenient_parser.get_root_node().expect("recovered root");
        assert_eq!(root.name(), "MPD");
        assert_eq!(root.sub_nodes().len(), 1);
        assert_eq!(root.sub_nodes()[0].name(), "Period");
        assert_eq!(root.sub_nodes()[0].sub_nodes()[0].text(), "a.mp4");

        // Self-closing root element: matches upstream `if (empty && lifo.size() > 1)` + `b_strict`.
        let mut self_closing_strict = DOMParser::from_xml_str("<MPD/>");
        assert!(!self_closing_strict.parse(true));
        let mut self_closing_lenient = DOMParser::from_xml_str("<MPD/>");
        assert!(self_closing_lenient.parse(false));
        assert_eq!(self_closing_lenient.get_root_node().unwrap().name(), "MPD");

        // Unexpected closing tag with empty stack returns false.
        let mut bad_close = DOMParser::from_xml_str("</MPD>");
        assert!(!bad_close.parse(false));
    }

    #[test]
    fn reset_empty_stream_and_print_tree_formatting() {
        let mut unbound = DOMParser::empty();
        assert!(!unbound.parse(true));
        assert_eq!(unbound.parse_result(true), Err(VlcError::NoObj));
        // `reset` before `vlc_reader` is created returns true per upstream.
        assert!(unbound.reset(Some(b"<Root a=\"1\"><Child b=\"2\"/></Root>".to_vec())));
        assert!(unbound.parse(true));

        let formatted = unbound.format_tree();
        assert_eq!(formatted, "Root a=1\n Child b=2\n");

        // Reset after parsing replaces the reader and drops old root.
        assert!(unbound.reset(Some(b"<Next/>".to_vec())));
        assert!(unbound.get_root_node().is_none());
        assert!(unbound.parse(false));
        assert_eq!(unbound.get_root_node().unwrap().name(), "Next");

        // Resetting to None after reader exists fails like null stream.
        assert!(!unbound.reset(None));
    }

    #[test]
    fn logger_suppression_toggled_only_in_non_strict_mode() {
        let observed = Arc::new(std::sync::Mutex::new(Vec::new()));

        struct MockReader {
            events: VecDeque<(XmlNodeType, &'static str, Option<&'static str>)>,
            logger: bool,
            observed_during_next: Arc<std::sync::Mutex<Vec<bool>>>,
        }

        impl XmlReader for MockReader {
            fn next_node_ns(&mut self) -> (XmlNodeType, String, Option<String>) {
                self.observed_during_next.lock().unwrap().push(self.logger);
                match self.events.pop_front() {
                    Some((t, d, ns)) => (t, d.to_string(), ns.map(str::to_string)),
                    None => (XmlNodeType::None, String::new(), None),
                }
            }

            fn next_attr_ns(&mut self) -> Option<(String, String, Option<String>)> {
                None
            }

            fn is_empty_element(&self) -> bool {
                false
            }

            fn set_logger_enabled(&mut self, enabled: bool) {
                self.logger = enabled;
            }

            fn logger_enabled(&self) -> bool {
                self.logger
            }
        }

        let reader = MockReader {
            events: VecDeque::from([
                (XmlNodeType::StartElem, "MPD", None),
                (XmlNodeType::EndElem, "MPD", None),
            ]),
            logger: true,
            observed_during_next: Arc::clone(&observed),
        };
        let mut parser = DOMParser::with_reader(Box::new(reader));
        assert!(parser.parse(false));
        // Reader logger was suppressed during `process_node(false)` and restored after.
        assert_eq!(*observed.lock().unwrap(), vec![false, false]);
        assert!(parser.vlc_reader.as_ref().unwrap().logger_enabled());
        assert_eq!(parser.get_root_node().unwrap().name(), "MPD");
    }
}
