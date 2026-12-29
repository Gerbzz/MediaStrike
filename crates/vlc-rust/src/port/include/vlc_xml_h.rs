//! Pure-Rust port of `videolan/vlc` `include/vlc_xml.h` (XML abstraction layer).
//!
//! Upstream provenance:
//! - Source: `include/vlc_xml.h` from `videolan/vlc`
//! - Copyright (C) 2004-2010 VLC authors and VideoLAN (Gildas Bazin)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::{HashMap, VecDeque};

use crate::prelude::*;

/// XML reader node status: fatal parse or I/O error (`XML_READER_ERROR`).
pub const XML_READER_ERROR: i32 = -1;
/// XML reader node status: end of stream / no node (`XML_READER_NONE`).
pub const XML_READER_NONE: i32 = 0;
/// XML reader node status: opening element tag (`XML_READER_STARTELEM`).
pub const XML_READER_STARTELEM: i32 = 1;
/// XML reader node status: closing element tag (`XML_READER_ENDELEM`).
pub const XML_READER_ENDELEM: i32 = 2;
/// XML reader node status: character data / text node (`XML_READER_TEXT`).
pub const XML_READER_TEXT: i32 = 3;

/// Return code from `xml_ReaderIsEmptyElement` when the backend does not
/// implement empty-element inspection (`pf_is_empty == NULL`).
pub const XML_READER_EMPTY_UNSUPPORTED: i32 = -2;

/// Typed representation of the `XML_READER_*` node enum in `include/vlc_xml.h`.
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum XmlReaderNode {
    Error = XML_READER_ERROR,
    #[default]
    None = XML_READER_NONE,
    StartElem = XML_READER_STARTELEM,
    EndElem = XML_READER_ENDELEM,
    Text = XML_READER_TEXT,
}

impl XmlReaderNode {
    /// Converts a raw `XML_READER_*` integer code into `XmlReaderNode`.
    pub const fn from_code(code: i32) -> Self {
        match code {
            XML_READER_NONE => Self::None,
            XML_READER_STARTELEM => Self::StartElem,
            XML_READER_ENDELEM => Self::EndElem,
            XML_READER_TEXT => Self::Text,
            _ => Self::Error,
        }
    }

    /// Returns the raw `XML_READER_*` C integer value.
    pub const fn as_code(self) -> i32 {
        self as i32
    }
}

impl From<i32> for XmlReaderNode {
    fn from(code: i32) -> Self {
        Self::from_code(code)
    }
}

impl From<XmlReaderNode> for i32 {
    fn from(node: XmlReaderNode) -> Self {
        node.as_code()
    }
}

/// An XML node yielded by [`XmlReader::read_node`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XmlNode {
    pub kind: XmlReaderNode,
    pub value: Option<String>,
    pub namespace: Option<String>,
}

/// An XML attribute yielded by [`XmlReader::read_attr`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XmlAttribute {
    pub name: String,
    pub value: String,
    pub namespace: Option<String>,
}

/// An entry registered in an XML catalog via `xml_CatalogAdd`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XmlCatalogEntry {
    pub entry_type: String,
    pub orig: String,
    pub value: String,
}

/// Backend interface corresponding to `struct xml_t` function pointers
/// (`pf_catalog_load`, `pf_catalog_add`).
pub trait XmlBackend {
    fn catalog_load(&mut self, catalog: &str);
    fn catalog_add(&mut self, entry_type: &str, orig: &str, value: &str);
    fn loaded_catalogs(&self) -> &[String] {
        &[]
    }
    fn catalog_entries(&self) -> &[XmlCatalogEntry] {
        &[]
    }
    fn resolve_catalog(&self, _entry_type: &str, _orig: &str) -> Option<&str> {
        None
    }
}

/// Default in-memory catalog backend for [`Xml`].
#[derive(Debug, Clone, Default)]
pub struct MemoryXmlBackend {
    pub catalogs: Vec<String>,
    pub entries: Vec<XmlCatalogEntry>,
}

impl MemoryXmlBackend {
    pub fn new() -> Self {
        Self::default()
    }
}

impl XmlBackend for MemoryXmlBackend {
    fn catalog_load(&mut self, catalog: &str) {
        if !self.catalogs.iter().any(|c| c == catalog) {
            self.catalogs.push(catalog.to_owned());
        }
    }

    fn catalog_add(&mut self, entry_type: &str, orig: &str, value: &str) {
        if let Some(existing) = self
            .entries
            .iter_mut()
            .find(|e| e.entry_type == entry_type && e.orig == orig)
        {
            existing.value = value.to_owned();
        } else {
            self.entries.push(XmlCatalogEntry {
                entry_type: entry_type.to_owned(),
                orig: orig.to_owned(),
                value: value.to_owned(),
            });
        }
    }

    fn loaded_catalogs(&self) -> &[String] {
        &self.catalogs
    }

    fn catalog_entries(&self) -> &[XmlCatalogEntry] {
        &self.entries
    }

    fn resolve_catalog(&self, entry_type: &str, orig: &str) -> Option<&str> {
        self.entries
            .iter()
            .rev()
            .find(|e| e.entry_type == entry_type && e.orig == orig)
            .map(|e| e.value.as_str())
    }
}

/// XML context (`struct xml_t` in `include/vlc_xml.h`).
pub struct Xml {
    pub object_name: String,
    pub module_name: Option<String>,
    backend: Box<dyn XmlBackend>,
}

impl Xml {
    /// Creates an `Xml` instance backed by [`MemoryXmlBackend`] (`xml_Create`).
    pub fn create(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            module_name: Some("xml".to_owned()),
            backend: Box::new(MemoryXmlBackend::new()),
        }
    }

    /// Creates an `Xml` instance with a custom [`XmlBackend`].
    pub fn with_backend(object_name: impl Into<String>, backend: Box<dyn XmlBackend>) -> Self {
        Self {
            object_name: object_name.into(),
            module_name: None,
            backend,
        }
    }

    /// Loads an XML catalog (`xml_CatalogLoad`).
    pub fn catalog_load(&mut self, catalog: &str) {
        self.backend.catalog_load(catalog);
    }

    /// Adds a catalog mapping entry (`xml_CatalogAdd`).
    pub fn catalog_add(&mut self, entry_type: &str, orig: &str, value: &str) {
        self.backend.catalog_add(entry_type, orig, value);
    }

    /// Returns catalogs loaded via [`Xml::catalog_load`].
    pub fn loaded_catalogs(&self) -> &[String] {
        self.backend.loaded_catalogs()
    }

    /// Returns catalog entries registered via [`Xml::catalog_add`].
    pub fn catalog_entries(&self) -> &[XmlCatalogEntry] {
        self.backend.catalog_entries()
    }

    /// Resolves a catalog entry by type and original identifier.
    pub fn resolve_catalog(&self, entry_type: &str, orig: &str) -> Option<&str> {
        self.backend.resolve_catalog(entry_type, orig)
    }
}

/// Creates a new [`Xml`] context (`xml_Create`).
pub fn xml_create(object_name: impl Into<String>) -> Xml {
    Xml::create(object_name)
}

/// Releases an [`Xml`] context (`xml_Delete`).
pub fn xml_delete(_xml: Xml) {}

/// Loads an XML catalog (`xml_CatalogLoad`).
pub fn xml_catalog_load(xml: &mut Xml, catalog: &str) {
    xml.catalog_load(catalog);
}

/// Adds a catalog mapping (`xml_CatalogAdd`).
pub fn xml_catalog_add(xml: &mut Xml, entry_type: &str, orig: &str, value: &str) {
    xml.catalog_add(entry_type, orig, value);
}

/// Backend interface corresponding to `struct xml_reader_t` function pointers
/// (`pf_next_node`, `pf_next_attr`, `pf_use_dtd`, `pf_is_empty`).
pub trait XmlReaderBackend {
    /// Advances to the next XML node, returning the node kind, optional name/text,
    /// and optional namespace URI.
    fn next_node(&mut self) -> VlcResult<XmlNode>;

    /// Advances to the next attribute on the current start element.
    fn next_attr(&mut self) -> Option<XmlAttribute>;

    /// Enables DTD validation/handling for subsequent reads.
    /// Returns `0` (`VLC_SUCCESS`) on success or a negative error code.
    fn use_dtd(&mut self) -> i32;

    /// Reports whether the current start element is empty (`<elem/>`).
    /// Returning `None` mirrors `pf_is_empty == NULL` and causes
    /// [`XmlReader::is_empty_element`] to return `-2`.
    fn is_empty_element(&self) -> Option<i32> {
        None
    }
}

/// Streaming XML pull-reader (`struct xml_reader_t` in `include/vlc_xml.h`).
pub struct XmlReader {
    pub object_name: String,
    pub module_name: Option<String>,
    backend: Box<dyn XmlReaderBackend>,
}

impl XmlReader {
    /// Creates an [`XmlReader`] from XML text using the built-in pure-Rust pull parser
    /// (`xml_ReaderCreate`).
    pub fn create(object_name: impl Into<String>, input: impl Into<String>) -> VlcResult<Self> {
        Ok(Self {
            object_name: object_name.into(),
            module_name: Some("pure_xml_reader".to_owned()),
            backend: Box::new(PureXmlReader::new(input)),
        })
    }

    /// Creates an [`XmlReader`] with a custom [`XmlReaderBackend`].
    pub fn with_backend(
        object_name: impl Into<String>,
        backend: Box<dyn XmlReaderBackend>,
    ) -> Self {
        Self {
            object_name: object_name.into(),
            module_name: None,
            backend,
        }
    }

    /// Idiomatic Rust wrapper around `next_node_ns`.
    pub fn read_node(&mut self) -> VlcResult<XmlNode> {
        self.backend.next_node()
    }

    /// Idiomatic Rust wrapper around `next_attr_ns`.
    pub fn read_attr(&mut self) -> Option<XmlAttribute> {
        self.backend.next_attr()
    }

    /// Advances to the next XML node without namespace output (`xml_ReaderNextNode`).
    pub fn next_node(&mut self, value: &mut Option<String>) -> i32 {
        let mut ignored_ns = None;
        self.next_node_ns(value, &mut ignored_ns)
    }

    /// Advances to the next XML node with namespace output (`xml_ReaderNextNodeNS`).
    pub fn next_node_ns(
        &mut self,
        value: &mut Option<String>,
        namespace: &mut Option<String>,
    ) -> i32 {
        match self.backend.next_node() {
            Ok(node) => {
                *value = node.value;
                *namespace = node.namespace;
                node.kind.as_code()
            }
            Err(_) => {
                *value = None;
                *namespace = None;
                XML_READER_ERROR
            }
        }
    }

    /// Reads the next attribute on the current start element (`xml_ReaderNextAttr`).
    pub fn next_attr(&mut self, value: &mut Option<String>) -> Option<String> {
        let mut ignored_ns = None;
        self.next_attr_ns(value, &mut ignored_ns)
    }

    /// Reads the next attribute and its namespace URI (`xml_ReaderNextAttrNS`).
    pub fn next_attr_ns(
        &mut self,
        value: &mut Option<String>,
        namespace: &mut Option<String>,
    ) -> Option<String> {
        match self.backend.next_attr() {
            Some(attr) => {
                *value = Some(attr.value);
                *namespace = attr.namespace;
                Some(attr.name)
            }
            None => {
                *value = None;
                *namespace = None;
                None
            }
        }
    }

    /// Enables DTD support (`xml_ReaderUseDTD`).
    pub fn use_dtd(&mut self) -> i32 {
        self.backend.use_dtd()
    }

    /// Returns `1` if the current element is self-closing (`<tag/>`), `0` if not,
    /// `-1` on error, or `-2` when unsupported (`xml_ReaderIsEmptyElement`).
    pub fn is_empty_element(&self) -> i32 {
        self.backend
            .is_empty_element()
            .unwrap_or(XML_READER_EMPTY_UNSUPPORTED)
    }
}

/// Creates a new [`XmlReader`] (`xml_ReaderCreate`).
pub fn xml_reader_create(
    object_name: impl Into<String>,
    input: impl Into<String>,
) -> VlcResult<XmlReader> {
    XmlReader::create(object_name, input)
}

/// Deletes an [`XmlReader`] (`xml_ReaderDelete`).
pub fn xml_reader_delete(_reader: XmlReader) {}

/// Advances to the next XML node (`xml_ReaderNextNode`).
pub fn xml_reader_next_node(reader: &mut XmlReader, value: &mut Option<String>) -> i32 {
    reader.next_node(value)
}

/// Advances to the next XML node with namespace output (`xml_ReaderNextNodeNS`).
pub fn xml_reader_next_node_ns(
    reader: &mut XmlReader,
    value: &mut Option<String>,
    namespace: &mut Option<String>,
) -> i32 {
    reader.next_node_ns(value, namespace)
}

/// Reads the next attribute on the current start element (`xml_ReaderNextAttr`).
pub fn xml_reader_next_attr(reader: &mut XmlReader, value: &mut Option<String>) -> Option<String> {
    reader.next_attr(value)
}

/// Reads the next attribute and namespace on the current start element (`xml_ReaderNextAttrNS`).
pub fn xml_reader_next_attr_ns(
    reader: &mut XmlReader,
    value: &mut Option<String>,
    namespace: &mut Option<String>,
) -> Option<String> {
    reader.next_attr_ns(value, namespace)
}

/// Enables DTD support (`xml_ReaderUseDTD`).
pub fn xml_reader_use_dtd(reader: &mut XmlReader) -> i32 {
    reader.use_dtd()
}

/// Checks whether the current start element is empty (`xml_ReaderIsEmptyElement`).
pub fn xml_reader_is_empty_element(reader: &XmlReader) -> i32 {
    reader.is_empty_element()
}

/// Self-contained pure-Rust XML pull parser implementing [`XmlReaderBackend`].
#[derive(Debug, Clone)]
pub struct PureXmlReader {
    input: String,
    pos: usize,
    open_elements: Vec<String>,
    ns_stack: Vec<HashMap<String, String>>,
    pending_attrs: VecDeque<XmlAttribute>,
    current_is_empty: bool,
    pop_pending_ns: bool,
    dtd_enabled: bool,
    saw_dtd: bool,
    failed: bool,
}

impl PureXmlReader {
    /// Constructs a new pure-Rust XML reader over `input`.
    pub fn new(input: impl Into<String>) -> Self {
        Self {
            input: input.into(),
            pos: 0,
            open_elements: Vec::new(),
            ns_stack: Vec::new(),
            pending_attrs: VecDeque::new(),
            current_is_empty: false,
            pop_pending_ns: false,
            dtd_enabled: false,
            saw_dtd: false,
            failed: false,
        }
    }

    /// Returns whether a `<!DOCTYPE ...>` declaration was encountered.
    pub fn saw_dtd(&self) -> bool {
        self.saw_dtd
    }

    /// Returns whether DTD mode was enabled via `use_dtd`.
    pub fn is_dtd_enabled(&self) -> bool {
        self.dtd_enabled
    }

    fn resolve_ns(&self, prefix: Option<&str>) -> Option<String> {
        let key = prefix.unwrap_or("");
        for scope in self.ns_stack.iter().rev() {
            if let Some(uri) = scope.get(key) {
                return if uri.is_empty() {
                    None
                } else {
                    Some(uri.clone())
                };
            }
        }
        None
    }

    fn fail(&mut self, msg: impl Into<String>) -> VlcError {
        self.failed = true;
        self.pending_attrs.clear();
        self.current_is_empty = false;
        VlcError::InvalidArg(msg.into())
    }

    fn parse_start_tag(&mut self, tag_body: &str) -> VlcResult<XmlNode> {
        let trimmed = tag_body.trim_end();
        let (is_empty, body) = if let Some(stripped) = trimmed.strip_suffix('/') {
            (true, stripped.trim())
        } else {
            (false, trimmed.trim())
        };

        if body.is_empty() {
            return Err(self.fail("empty XML start tag"));
        }

        let name_end = body
            .bytes()
            .position(|b| b.is_ascii_whitespace())
            .unwrap_or(body.len());
        let raw_name = &body[..name_end];
        if !is_valid_xml_name(raw_name) {
            return Err(self.fail(format!("invalid XML element name: {raw_name}")));
        }

        let attrs_raw = &body[name_end..];
        let raw_attrs = parse_raw_attributes(attrs_raw).map_err(|e| self.fail(e))?;

        let mut scope = HashMap::new();
        for (name, val) in &raw_attrs {
            if name == "xmlns" {
                scope.insert(String::new(), val.clone());
            } else if let Some(prefix) = name.strip_prefix("xmlns:") {
                if prefix.is_empty() {
                    return Err(self.fail("empty xmlns prefix"));
                }
                scope.insert(prefix.to_owned(), val.clone());
            }
        }
        self.ns_stack.push(scope);

        let elem_prefix = split_qname(raw_name).0;
        let elem_ns = self.resolve_ns(elem_prefix);

        self.pending_attrs.clear();
        for (name, val) in raw_attrs {
            if name == "xmlns" || name.starts_with("xmlns:") {
                continue;
            }
            let attr_prefix = split_qname(&name).0;
            // Per XML Namespaces 1.0, unprefixed attributes are not in the default namespace.
            let attr_ns = attr_prefix.and_then(|p| self.resolve_ns(Some(p)));
            self.pending_attrs.push_back(XmlAttribute {
                name,
                value: val,
                namespace: attr_ns,
            });
        }

        self.current_is_empty = is_empty;
        if is_empty {
            self.pop_pending_ns = true;
        } else {
            self.open_elements.push(raw_name.to_owned());
            self.pop_pending_ns = false;
        }

        Ok(XmlNode {
            kind: XmlReaderNode::StartElem,
            value: Some(raw_name.to_owned()),
            namespace: elem_ns,
        })
    }

    fn parse_end_tag(&mut self, tag_body: &str) -> VlcResult<XmlNode> {
        let name = tag_body.trim();
        if name.is_empty() || !is_valid_xml_name(name) {
            return Err(self.fail(format!("invalid XML closing tag: {name}")));
        }
        let expected = self
            .open_elements
            .pop()
            .ok_or_else(|| self.fail(format!("unexpected closing tag </{name}>")))?;
        if expected != name {
            return Err(self.fail(format!(
                "mismatched closing tag: expected </{expected}>, found </{name}>"
            )));
        }

        let elem_prefix = split_qname(name).0;
        let elem_ns = self.resolve_ns(elem_prefix);
        self.ns_stack.pop();
        self.current_is_empty = false;
        self.pop_pending_ns = false;

        Ok(XmlNode {
            kind: XmlReaderNode::EndElem,
            value: Some(name.to_owned()),
            namespace: elem_ns,
        })
    }
}

impl XmlReaderBackend for PureXmlReader {
    fn next_node(&mut self) -> VlcResult<XmlNode> {
        if self.failed {
            return Err(VlcError::InvalidArg("XML reader is in error state".to_owned()));
        }

        if self.pop_pending_ns {
            self.ns_stack.pop();
            self.pop_pending_ns = false;
        }
        self.pending_attrs.clear();
        self.current_is_empty = false;

        loop {
            if self.pos >= self.input.len() {
                if let Some(unclosed) = self.open_elements.last().cloned() {
                    return Err(self.fail(format!("unclosed XML element <{unclosed}>")));
                }
                return Ok(XmlNode {
                    kind: XmlReaderNode::None,
                    value: None,
                    namespace: None,
                });
            }

            let rest = &self.input[self.pos..];
            if !rest.starts_with('<') {
                let next_lt = rest.find('<').unwrap_or(rest.len());
                let raw_text = &rest[..next_lt];
                self.pos += next_lt;
                if raw_text.is_empty() {
                    continue;
                }
                // Ignore prolog/epilog Misc whitespace outside the root element per XML 1.0.
                if self.open_elements.is_empty()
                    && raw_text
                        .bytes()
                        .all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
                {
                    continue;
                }
                let decoded = match decode_xml_entities(raw_text) {
                    Ok(s) => s,
                    Err(e) => return Err(self.fail(e)),
                };
                if decoded.is_empty() {
                    continue;
                }
                return Ok(XmlNode {
                    kind: XmlReaderNode::Text,
                    value: Some(decoded),
                    namespace: None,
                });
            }

            // Starts with '<'
            if rest.starts_with("<!--") {
                let Some(end_rel) = rest[4..].find("-->") else {
                    return Err(self.fail("unterminated XML comment"));
                };
                self.pos += 4 + end_rel + 3;
                continue;
            }

            if rest.starts_with("<![CDATA[") {
                let Some(end_rel) = rest[9..].find("]]>") else {
                    return Err(self.fail("unterminated XML CDATA section"));
                };
                let cdata = rest[9..9 + end_rel].to_owned();
                self.pos += 9 + end_rel + 3;
                if !cdata.is_empty() {
                    return Ok(XmlNode {
                        kind: XmlReaderNode::Text,
                        value: Some(cdata),
                        namespace: None,
                    });
                }
                continue;
            }

            if rest.starts_with("<?") {
                let Some(end_rel) = rest[2..].find("?>") else {
                    return Err(self.fail("unterminated XML processing instruction"));
                };
                self.pos += 2 + end_rel + 2;
                continue;
            }

            if rest.starts_with("<!") {
                let is_doctype = rest.starts_with("<!DOCTYPE");
                let consumed = match skip_bang_declaration(rest) {
                    Ok(n) => n,
                    Err(e) => return Err(self.fail(e)),
                };
                if is_doctype {
                    self.saw_dtd = true;
                }
                self.pos += consumed;
                continue;
            }

            if rest.starts_with("</") {
                let Some(end_rel) = rest[2..].find('>') else {
                    return Err(self.fail("unterminated XML closing tag"));
                };
                let body = rest[2..2 + end_rel].to_owned();
                self.pos += 2 + end_rel + 1;
                return self.parse_end_tag(&body);
            }

            // Opening or self-closing tag: find '>' outside attribute quotes.
            let tag_end_rel = match find_tag_end(rest) {
                Ok(n) => n,
                Err(e) => return Err(self.fail(e)),
            };
            let body = self.input[self.pos + 1..self.pos + tag_end_rel].to_owned();
            self.pos += tag_end_rel + 1;
            return self.parse_start_tag(&body);
        }
    }

    fn next_attr(&mut self) -> Option<XmlAttribute> {
        self.pending_attrs.pop_front()
    }

    fn use_dtd(&mut self) -> i32 {
        self.dtd_enabled = true;
        0
    }

    fn is_empty_element(&self) -> Option<i32> {
        if self.failed {
            Some(-1)
        } else {
            Some(if self.current_is_empty { 1 } else { 0 })
        }
    }
}

fn split_qname(qname: &str) -> (Option<&str>, &str) {
    match qname.split_once(':') {
        Some((prefix, local)) => (Some(prefix), local),
        None => (None, qname),
    }
}

fn is_valid_xml_name(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    !name
        .bytes()
        .any(|b| b.is_ascii_whitespace() || matches!(b, b'<' | b'>' | b'/' | b'=' | b'"' | b'\''))
}

fn find_tag_end(rest: &str) -> Result<usize, String> {
    let bytes = rest.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = 1;
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Some(q) => {
                if b == q {
                    quote = None;
                }
            }
            None => {
                if b == b'"' || b == b'\'' {
                    quote = Some(b);
                } else if b == b'>' {
                    return Ok(i);
                } else if b == b'<' {
                    return Err("unexpected '<' inside XML tag".to_owned());
                }
            }
        }
        i += 1;
    }
    Err("unterminated XML start tag".to_owned())
}

fn skip_bang_declaration(rest: &str) -> Result<usize, String> {
    let bytes = rest.as_bytes();
    let mut quote: Option<u8> = None;
    let mut bracket_depth: usize = 0;
    let mut i = 2;
    while i < bytes.len() {
        let b = bytes[i];
        match quote {
            Some(q) => {
                if b == q {
                    quote = None;
                }
            }
            None => {
                if b == b'"' || b == b'\'' {
                    quote = Some(b);
                } else if b == b'[' {
                    bracket_depth += 1;
                } else if b == b']' {
                    bracket_depth = bracket_depth.saturating_sub(1);
                } else if b == b'>' && bracket_depth == 0 {
                    return Ok(i + 1);
                }
            }
        }
        i += 1;
    }
    Err("unterminated XML <!...> declaration".to_owned())
}

fn parse_raw_attributes(attrs_raw: &str) -> Result<Vec<(String, String)>, String> {
    let mut result = Vec::new();
    let bytes = attrs_raw.as_bytes();
    let mut i = 0;

    loop {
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
            && bytes[i] != b'<'
            && bytes[i] != b'>'
        {
            i += 1;
        }
        let name = &attrs_raw[name_start..i];
        if !is_valid_xml_name(name) {
            return Err(format!("invalid XML attribute name: {name}"));
        }

        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            return Err(format!("expected '=' after attribute {name}"));
        }
        i += 1;

        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || (bytes[i] != b'"' && bytes[i] != b'\'') {
            return Err(format!("expected quoted value for attribute {name}"));
        }
        let quote = bytes[i];
        i += 1;
        let val_start = i;
        while i < bytes.len() && bytes[i] != quote {
            i += 1;
        }
        if i >= bytes.len() {
            return Err(format!("unterminated value for attribute {name}"));
        }
        let raw_val = &attrs_raw[val_start..i];
        i += 1;

        let decoded_val = decode_xml_entities(raw_val)?;
        result.push((name.to_owned(), decoded_val));
    }

    Ok(result)
}

fn decode_xml_entities(input: &str) -> Result<String, String> {
    if !input.contains('&') {
        return Ok(input.to_owned());
    }

    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];
        let Some(semi_idx) = after_amp.find(';') else {
            return Err("unterminated XML character entity".to_owned());
        };
        let entity = &after_amp[..semi_idx];
        match entity {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                let code = u32::from_str_radix(&entity[2..], 16)
                    .map_err(|_| format!("invalid hex XML entity: &{entity};"))?;
                let ch = char::from_u32(code)
                    .filter(|&c| c != '\0')
                    .ok_or_else(|| format!("out-of-range XML char ref: &{entity};"))?;
                out.push(ch);
            }
            _ if entity.starts_with('#') => {
                let code = entity[1..]
                    .parse::<u32>()
                    .map_err(|_| format!("invalid decimal XML entity: &{entity};"))?;
                let ch = char::from_u32(code)
                    .filter(|&c| c != '\0')
                    .ok_or_else(|| format!("out-of-range XML char ref: &{entity};"))?;
                out.push(ch);
            }
            _ => return Err(format!("unknown XML entity: &{entity};")),
        }
        rest = &after_amp[semi_idx + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoEmptyCheckBackend;

    impl XmlReaderBackend for NoEmptyCheckBackend {
        fn next_node(&mut self) -> VlcResult<XmlNode> {
            Ok(XmlNode {
                kind: XmlReaderNode::None,
                value: None,
                namespace: None,
            })
        }

        fn next_attr(&mut self) -> Option<XmlAttribute> {
            None
        }

        fn use_dtd(&mut self) -> i32 {
            -1
        }
    }

    #[test]
    fn node_enum_constants_match_upstream() {
        assert_eq!(XML_READER_ERROR, -1);
        assert_eq!(XML_READER_NONE, 0);
        assert_eq!(XML_READER_STARTELEM, 1);
        assert_eq!(XML_READER_ENDELEM, 2);
        assert_eq!(XML_READER_TEXT, 3);
        assert_eq!(XmlReaderNode::from_code(-1), XmlReaderNode::Error);
        assert_eq!(XmlReaderNode::from_code(0), XmlReaderNode::None);
        assert_eq!(XmlReaderNode::from_code(1), XmlReaderNode::StartElem);
        assert_eq!(XmlReaderNode::from_code(2), XmlReaderNode::EndElem);
        assert_eq!(XmlReaderNode::from_code(3), XmlReaderNode::Text);
        assert_eq!(XmlReaderNode::StartElem.as_code(), 1);
    }

    #[test]
    fn xml_catalog_load_and_add() {
        let mut xml = xml_create("libvlc");
        xml_catalog_load(&mut xml, "/etc/xml/catalog");
        xml_catalog_add(&mut xml, "public", "-//VLC//DTD//EN", "vlc.dtd");
        xml_catalog_add(&mut xml, "rewriteURI", "http://example.com/", "file:///local/");

        assert_eq!(xml.loaded_catalogs(), &["/etc/xml/catalog".to_owned()]);
        assert_eq!(
            xml.resolve_catalog("public", "-//VLC//DTD//EN"),
            Some("vlc.dtd")
        );
        assert_eq!(
            xml.resolve_catalog("rewriteURI", "http://example.com/"),
            Some("file:///local/")
        );
        xml_delete(xml);
    }

    #[test]
    fn reader_parses_namespaces_attrs_empty_and_entities() {
        let doc = r#"<?xml version="1.0" encoding="UTF-8"?>
<root xmlns="urn:default" xmlns:v="urn:vlc" id="1&amp;2"><!-- ignored comment -->
  <v:track v:codec="h264" flag='ok'/>
  <title>Hello &lt;VLC&gt; &#x21;</title>
</root>"#;

        let mut reader = xml_reader_create("stream", doc).expect("reader creation");
        assert_eq!(xml_reader_use_dtd(&mut reader), 0);

        let mut val = None;
        let mut ns = None;

        assert_eq!(
            xml_reader_next_node_ns(&mut reader, &mut val, &mut ns),
            XML_READER_STARTELEM
        );
        assert_eq!(val.as_deref(), Some("root"));
        assert_eq!(ns.as_deref(), Some("urn:default"));
        assert_eq!(xml_reader_is_empty_element(&reader), 0);

        let mut attr_val = None;
        let mut attr_ns = None;
        assert_eq!(
            xml_reader_next_attr_ns(&mut reader, &mut attr_val, &mut attr_ns).as_deref(),
            Some("id")
        );
        assert_eq!(attr_val.as_deref(), Some("1&2"));
        assert_eq!(attr_ns, None);
        assert_eq!(xml_reader_next_attr(&mut reader, &mut attr_val), None);

        // Whitespace text node after comment and before <v:track .../>
        assert_eq!(xml_reader_next_node(&mut reader, &mut val), XML_READER_TEXT);

        assert_eq!(
            xml_reader_next_node_ns(&mut reader, &mut val, &mut ns),
            XML_READER_STARTELEM
        );
        assert_eq!(val.as_deref(), Some("v:track"));
        assert_eq!(ns.as_deref(), Some("urn:vlc"));
        assert_eq!(xml_reader_is_empty_element(&reader), 1);

        assert_eq!(
            xml_reader_next_attr_ns(&mut reader, &mut attr_val, &mut attr_ns).as_deref(),
            Some("v:codec")
        );
        assert_eq!(attr_val.as_deref(), Some("h264"));
        assert_eq!(attr_ns.as_deref(), Some("urn:vlc"));
        assert_eq!(
            xml_reader_next_attr_ns(&mut reader, &mut attr_val, &mut attr_ns).as_deref(),
            Some("flag")
        );
        assert_eq!(attr_val.as_deref(), Some("ok"));
        assert_eq!(attr_ns, None);

        // Whitespace before <title>
        assert_eq!(xml_reader_next_node(&mut reader, &mut val), XML_READER_TEXT);
        // <title>
        assert_eq!(
            xml_reader_next_node_ns(&mut reader, &mut val, &mut ns),
            XML_READER_STARTELEM
        );
        assert_eq!(val.as_deref(), Some("title"));
        assert_eq!(ns.as_deref(), Some("urn:default"));
        assert_eq!(xml_reader_is_empty_element(&reader), 0);
        // Title text
        assert_eq!(xml_reader_next_node(&mut reader, &mut val), XML_READER_TEXT);
        assert_eq!(val.as_deref(), Some("Hello <VLC> !"));
        // </title>
        assert_eq!(
            xml_reader_next_node(&mut reader, &mut val),
            XML_READER_ENDELEM
        );
        assert_eq!(val.as_deref(), Some("title"));
        // Whitespace before </root>
        assert_eq!(xml_reader_next_node(&mut reader, &mut val), XML_READER_TEXT);
        // </root>
        assert_eq!(
            xml_reader_next_node(&mut reader, &mut val),
            XML_READER_ENDELEM
        );
        assert_eq!(val.as_deref(), Some("root"));
        // EOF
        assert_eq!(xml_reader_next_node(&mut reader, &mut val), XML_READER_NONE);
        assert_eq!(val, None);

        xml_reader_delete(reader);
    }

    #[test]
    fn reader_handles_cdata_doctype_and_errors() {
        let doc = "<!DOCTYPE playlist [<!ELEMENT playlist ANY>]><playlist><![CDATA[<raw>&text]]></playlist>";
        let mut reader = xml_reader_create("cdata", doc).expect("reader creation");
        let mut val = None;
        assert_eq!(xml_reader_next_node(&mut reader, &mut val), XML_READER_STARTELEM);
        assert_eq!(val.as_deref(), Some("playlist"));
        assert_eq!(xml_reader_next_node(&mut reader, &mut val), XML_READER_TEXT);
        assert_eq!(val.as_deref(), Some("<raw>&text"));
        assert_eq!(xml_reader_next_node(&mut reader, &mut val), XML_READER_ENDELEM);
        assert_eq!(xml_reader_next_node(&mut reader, &mut val), XML_READER_NONE);

        let unsupported = XmlReader::with_backend("custom", Box::new(NoEmptyCheckBackend));
        assert_eq!(xml_reader_is_empty_element(&unsupported), -2);

        let mut bad = xml_reader_create("bad", "<a><b></a>").expect("reader creation");
        assert_eq!(xml_reader_next_node(&mut bad, &mut val), XML_READER_STARTELEM);
        assert_eq!(xml_reader_next_node(&mut bad, &mut val), XML_READER_STARTELEM);
        assert_eq!(xml_reader_next_node(&mut bad, &mut val), XML_READER_ERROR);
        assert_eq!(xml_reader_is_empty_element(&bad), -1);
        assert_eq!(val, None);

        let mut unterminated_decl =
            xml_reader_create("bad_decl", "<!DOCTYPE playlist [").expect("reader creation");
        assert_eq!(
            xml_reader_next_node(&mut unterminated_decl, &mut val),
            XML_READER_ERROR
        );
        assert_eq!(xml_reader_is_empty_element(&unterminated_decl), -1);

        let mut unterminated_tag =
            xml_reader_create("bad_tag", "<playlist attr=\"1\"").expect("reader creation");
        assert_eq!(
            xml_reader_next_node(&mut unterminated_tag, &mut val),
            XML_READER_ERROR
        );
        assert_eq!(xml_reader_is_empty_element(&unterminated_tag), -1);
    }
}
