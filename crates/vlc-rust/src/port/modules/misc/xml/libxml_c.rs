//! Pure-Rust port of `videolan/vlc` `modules/misc/xml/libxml.c` (XML parser & reader).
//!
//! Upstream provenance: `modules/misc/xml/libxml.c`
//! Copyright (C) 2004 VLC authors and VideoLAN (Gildas Bazin <gbazin@videolan.org>)
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//! / GPL-2.0-or-later, matching `videolan/vlc`.
//!
//! Provides a self-contained, 100% safe pure-Rust streaming XML pull-parser (`XmlReader`),
//! XML catalog resolver (`XmlCatalog`, `XmlContext`), namespace scoping, DTD internal-subset
//! entity/default-attribute handling, and structured error reporting matching `vlc_xml.h`
//! and `modules/misc/xml/libxml.c`.

use std::collections::{HashMap, HashSet};
use std::io::{Cursor, Read};
use std::sync::Mutex;

use crate::prelude::{VlcError, VlcResult};

/// Module description string matching `set_description( N_("XML Parser (using libxml2)") )`.
pub const MODULE_DESCRIPTION: &str = "XML Parser (using libxml2)";
/// Primary capability name (`set_capability( "xml", 10 )`).
pub const XML_CAPABILITY: &str = "xml";
/// Primary capability priority score.
pub const XML_CAPABILITY_SCORE: i32 = 10;
/// Reader submodule capability name (`set_capability( "xml reader", 10 )`).
pub const XML_READER_CAPABILITY: &str = "xml reader";
/// Reader submodule capability priority score.
pub const XML_READER_CAPABILITY_SCORE: i32 = 10;

/// Feature flag matching `XML_WITH_THREAD` checked by `xmlHasFeature`.
pub const XML_WITH_THREAD: u32 = 1;

/// Reserved namespace URI for the `xml:` prefix.
pub const XML_NAMESPACE_URI: &str = "http://www.w3.org/XML/1998/namespace";
/// Reserved namespace URI for `xmlns` / `xmlns:*` declarations.
pub const XMLNS_NAMESPACE_URI: &str = "http://www.w3.org/2000/xmlns/";

/// Numeric node type constants from `include/vlc_xml.h`.
pub const XML_READER_ERROR: i32 = -1;
pub const XML_READER_NONE: i32 = 0;
pub const XML_READER_STARTELEM: i32 = 1;
pub const XML_READER_ENDELEM: i32 = 2;
pub const XML_READER_TEXT: i32 = 3;

const MAX_NESTING_DEPTH: usize = 1024;
const MAX_ENTITY_EXPANSION_BYTES: usize = 1024 * 1024;
const MAX_STREAM_CHUNK: usize = 4096;

/// Global parser initialization lock mirroring `static vlc_mutex_t lock = VLC_STATIC_MUTEX;`.
static PARSER_INIT_LOCK: Mutex<bool> = Mutex::new(false);

/// Checks whether a libxml feature flag is supported (`xmlHasFeature`).
/// Pure-Rust implementation is inherently thread-safe (`XML_WITH_THREAD`).
pub fn xml_has_feature(feature: u32) -> bool {
    feature == XML_WITH_THREAD
}

/// Thread-safe one-time parser initialization mirroring `vlc_mutex_lock(&lock); xmlInitParser();`.
pub fn xml_init_parser() {
    let mut initialized = match PARSER_INIT_LOCK.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    if !*initialized {
        *initialized = true;
    }
}

/// Returns whether `xml_init_parser()` has been invoked.
pub fn is_parser_initialized() -> bool {
    match PARSER_INIT_LOCK.lock() {
        Ok(guard) => *guard,
        Err(poisoned) => *poisoned.into_inner(),
    }
}

/// Node types returned by `ReaderNextNode` (`vlc_xml.h` enum).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum XmlReaderNodeType {
    Error = XML_READER_ERROR,
    None = XML_READER_NONE,
    StartElem = XML_READER_STARTELEM,
    EndElem = XML_READER_ENDELEM,
    Text = XML_READER_TEXT,
}

impl XmlReaderNodeType {
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    pub const fn from_i32(v: i32) -> Option<Self> {
        match v {
            XML_READER_ERROR => Some(Self::Error),
            XML_READER_NONE => Some(Self::None),
            XML_READER_STARTELEM => Some(Self::StartElem),
            XML_READER_ENDELEM => Some(Self::EndElem),
            XML_READER_TEXT => Some(Self::Text),
            _ => None,
        }
    }
}

/// Parser error severities matching `xmlParserSeverities`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum XmlParserSeverity {
    ValidityWarning = 1,
    ValidityError = 2,
    Warning = 3,
    Error = 4,
}

/// Parser properties matching `xmlParserProperties` used in `ReaderUseDTD`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum XmlParserProp {
    LoadDtd = 1,
    DefaultAttrs = 2,
    Validate = 3,
    SubstEntities = 4,
}

/// Structured error emitted by `ReaderErrorHandler`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XmlParserError {
    pub line: usize,
    pub severity: XmlParserSeverity,
    pub message: String,
}

impl std::fmt::Display for XmlParserError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "XML parser error (line {}) : {}",
            self.line, self.message
        )
    }
}

/// Callback type mirroring `xmlTextReaderErrorFunc` (`ReaderErrorHandler`).
pub type ErrorHandler = Box<dyn FnMut(&XmlParserError) + Send>;

/// Kind of XML catalog mapping entry.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum CatalogEntryKind {
    Public,
    System,
    RewriteSystem,
    RewriteUri,
    Uri,
    Other(String),
}

impl CatalogEntryKind {
    fn parse(kind: &str) -> Self {
        match kind.trim().to_ascii_lowercase().as_str() {
            "public" => Self::Public,
            "system" => Self::System,
            "rewritesystem" => Self::RewriteSystem,
            "rewriteuri" => Self::RewriteUri,
            "uri" => Self::Uri,
            other => Self::Other(other.to_owned()),
        }
    }
}

/// Single mapping inside `XmlCatalog`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CatalogEntry {
    pub kind: CatalogEntryKind,
    pub orig: String,
    pub value: String,
}

/// Pure-Rust XML catalog store supporting `xmlInitializeCatalog`, `xmlLoadCatalog`,
/// and `xmlCatalogAdd`.
#[derive(Debug, Default, Clone)]
pub struct XmlCatalog {
    initialized: bool,
    entries: Vec<CatalogEntry>,
}

impl XmlCatalog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `xmlInitializeCatalog()`.
    pub fn initialize(&mut self) {
        self.initialized = true;
    }

    pub fn is_initialized(&self) -> bool {
        self.initialized
    }

    pub fn entries(&self) -> &[CatalogEntry] {
        &self.entries
    }

    /// Mirrors `xmlCatalogAdd(psz_arg1, psz_arg2, psz_filename)`.
    pub fn add(&mut self, arg1: &str, arg2: &str, filename: &str) -> VlcResult<()> {
        if arg1.is_empty() {
            return Err(VlcError::InvalidArg("empty catalog entry type".into()));
        }
        self.initialized = true;
        self.entries.push(CatalogEntry {
            kind: CatalogEntryKind::parse(arg1),
            orig: arg2.to_owned(),
            value: filename.to_owned(),
        });
        Ok(())
    }

    /// Mirrors `xmlLoadCatalog(psz_filename)` from an in-memory XML catalog document.
    pub fn load_from_str(&mut self, content: &str) -> VlcResult<usize> {
        self.initialized = true;
        let mut reader = XmlReader::from_str(content)?;
        let mut added = 0usize;
        while reader.next_node() != XmlReaderNodeType::None {
            if reader.current_node_type() == XmlReaderNodeType::Error {
                return Err(VlcError::Generic(
                    reader
                        .errors()
                        .last()
                        .map(|e| e.to_string())
                        .unwrap_or_else(|| "invalid XML catalog".into()),
                ));
            }
            if reader.current_node_type() == XmlReaderNodeType::StartElem {
                let tag = reader.current_node().unwrap_or("").to_owned();
                let mut attrs = HashMap::new();
                while let Some((k, v, _ns)) = reader.next_attr() {
                    attrs.insert(k.to_owned(), v.to_owned());
                }
                match tag.as_str() {
                    "public" => {
                        if let (Some(pid), Some(uri)) = (attrs.get("publicId"), attrs.get("uri")) {
                            self.add("public", pid, uri)?;
                            added += 1;
                        }
                    }
                    "system" => {
                        if let (Some(sid), Some(uri)) = (attrs.get("systemId"), attrs.get("uri")) {
                            self.add("system", sid, uri)?;
                            added += 1;
                        }
                    }
                    "rewriteSystem" => {
                        if let (Some(start), Some(prefix)) = (
                            attrs.get("systemIdStartString"),
                            attrs.get("rewritePrefix"),
                        ) {
                            self.add("rewriteSystem", start, prefix)?;
                            added += 1;
                        }
                    }
                    "rewriteURI" => {
                        if let (Some(start), Some(prefix)) =
                            (attrs.get("uriStartString"), attrs.get("rewritePrefix"))
                        {
                            self.add("rewriteURI", start, prefix)?;
                            added += 1;
                        }
                    }
                    "uri" => {
                        if let (Some(name), Some(uri)) = (attrs.get("name"), attrs.get("uri")) {
                            self.add("uri", name, uri)?;
                            added += 1;
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(added)
    }

    /// Mirrors `xmlLoadCatalog(psz_filename)` reading from filesystem.
    pub fn load_file(&mut self, filename: Option<&str>) -> VlcResult<()> {
        match filename {
            None => {
                self.initialize();
                Ok(())
            }
            Some(path) => {
                let content = std::fs::read_to_string(path)
                    .map_err(|e| VlcError::Io(format!("failed to read catalog {path}: {e}")))?;
                let _ = self.load_from_str(&content)?;
                Ok(())
            }
        }
    }

    /// Resolves a `PUBLIC` identifier from loaded catalog entries.
    pub fn resolve_public(&self, public_id: &str) -> Option<&str> {
        self.entries
            .iter()
            .find(|e| e.kind == CatalogEntryKind::Public && e.orig == public_id)
            .map(|e| e.value.as_str())
    }

    /// Resolves a `SYSTEM` identifier (exact match first, then longest `rewriteSystem` prefix).
    pub fn resolve_system(&self, system_id: &str) -> Option<String> {
        if let Some(exact) = self
            .entries
            .iter()
            .find(|e| e.kind == CatalogEntryKind::System && e.orig == system_id)
        {
            return Some(exact.value.clone());
        }
        self.entries
            .iter()
            .filter(|e| {
                e.kind == CatalogEntryKind::RewriteSystem && system_id.starts_with(&e.orig)
            })
            .max_by_key(|e| e.orig.len())
            .map(|e| format!("{}{}", e.value, &system_id[e.orig.len()..]))
    }

    /// Resolves a URI (exact `uri` match first, then longest `rewriteURI` prefix).
    pub fn resolve_uri(&self, uri: &str) -> Option<String> {
        if let Some(exact) = self
            .entries
            .iter()
            .find(|e| e.kind == CatalogEntryKind::Uri && e.orig == uri)
        {
            return Some(exact.value.clone());
        }
        self.entries
            .iter()
            .filter(|e| e.kind == CatalogEntryKind::RewriteUri && uri.starts_with(&e.orig))
            .max_by_key(|e| e.orig.len())
            .map(|e| format!("{}{}", e.value, &uri[e.orig.len()..]))
    }
}

/// Pure-Rust representation of `xml_t` from `modules/misc/xml/libxml.c`.
#[derive(Debug)]
pub struct XmlContext {
    catalog: XmlCatalog,
}

impl XmlContext {
    /// Mirrors `Open( vlc_object_t *p_this )`.
    pub fn open() -> VlcResult<Self> {
        if !xml_has_feature(XML_WITH_THREAD) {
            return Err(VlcError::Generic("XML thread support unavailable".into()));
        }
        xml_init_parser();
        Ok(Self {
            catalog: XmlCatalog::new(),
        })
    }

    /// Mirrors `CatalogLoad( xml_t *p_xml, const char *psz_filename )`.
    pub fn catalog_load(&mut self, filename: Option<&str>) -> VlcResult<()> {
        self.catalog.load_file(filename)
    }

    /// Mirrors `CatalogAdd( xml_t *p_xml, const char *psz_arg1, const char *psz_arg2, const char *psz_filename )`.
    pub fn catalog_add(&mut self, arg1: &str, arg2: &str, filename: &str) -> VlcResult<()> {
        self.catalog.add(arg1, arg2, filename)
    }

    pub fn catalog(&self) -> &XmlCatalog {
        &self.catalog
    }

    pub fn catalog_mut(&mut self) -> &mut XmlCatalog {
        &mut self.catalog
    }

    /// Mirrors `Close( vlc_object_t *p_this )`.
    /// Note: intentionally does not tear down global parser state for thread safety,
    /// matching the upstream libxml2 module comment.
    pub fn close(self) {
        drop(self);
    }
}

/// Single parsed XML attribute with optional resolved namespace URI.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XmlAttr {
    pub name: String,
    pub value: String,
    pub namespace_uri: Option<String>,
}

#[derive(Debug, Clone)]
struct ElementFrame {
    name: String,
    namespace_uri: Option<String>,
    ns_bindings_count: usize,
}

#[derive(Debug, Clone)]
struct DtdAttrSpec {
    name: String,
    default_value: Option<String>,
    required: bool,
}

/// Internal reader state mirroring `xml_reader_sys_t`.
struct XmlReaderSys {
    node: Option<String>,
    namespace: Option<String>,
    node_type: XmlReaderNodeType,
    attrs: Vec<XmlAttr>,
    attr_cursor: usize,
    is_empty: bool,
    pending_ns_pop: usize,
    default_attrs: bool,
    validate: bool,
    doctype_root: Option<String>,
    entities: HashMap<String, String>,
    dtd_attrs: HashMap<String, Vec<DtdAttrSpec>>,
    ns_stack: Vec<(Option<String>, String)>,
    element_stack: Vec<ElementFrame>,
    root_seen: bool,
    root_closed: bool,
    fatal_error: bool,
    errors: Vec<XmlParserError>,
    error_handler: Option<ErrorHandler>,
}

impl Default for XmlReaderSys {
    fn default() -> Self {
        Self {
            node: None,
            namespace: None,
            node_type: XmlReaderNodeType::None,
            attrs: Vec::new(),
            attr_cursor: 0,
            is_empty: false,
            pending_ns_pop: 0,
            default_attrs: false,
            validate: false,
            doctype_root: None,
            entities: HashMap::new(),
            dtd_attrs: HashMap::new(),
            ns_stack: Vec::new(),
            element_stack: Vec::new(),
            root_seen: false,
            root_closed: false,
            fatal_error: false,
            errors: Vec::new(),
            error_handler: None,
        }
    }
}

impl XmlReaderSys {
    fn record_error(&mut self, line: usize, severity: XmlParserSeverity, message: impl Into<String>) {
        let err = XmlParserError {
            line,
            severity,
            message: message.into(),
        };
        if let Some(handler) = self.error_handler.as_mut() {
            handler(&err);
        }
        self.errors.push(err);
    }

    fn resolve_ns_prefix(&self, prefix: Option<&str>) -> Option<String> {
        if prefix == Some("xml") {
            return Some(XML_NAMESPACE_URI.to_owned());
        }
        if prefix == Some("xmlns") {
            return Some(XMLNS_NAMESPACE_URI.to_owned());
        }
        for (bound_prefix, uri) in self.ns_stack.iter().rev() {
            if bound_prefix.as_deref() == prefix {
                if uri.is_empty() {
                    return None;
                }
                return Some(uri.clone());
            }
        }
        None
    }

    fn pop_ns(&mut self, count: usize) {
        for _ in 0..count {
            let _ = self.ns_stack.pop();
        }
    }

    fn resolve_entity(&self, name: &str) -> Option<&str> {
        match name {
            "lt" => Some("<"),
            "gt" => Some(">"),
            "amp" => Some("&"),
            "quot" => Some("\""),
            "apos" => Some("'"),
            other => self.entities.get(other).map(|s| s.as_str()),
        }
    }
}

/// Incremental UTF-8 / ISO-8859-1 buffered stream wrapper mirroring `StreamRead` over `stream_t`.
struct StreamBuffer<R: Read> {
    reader: R,
    buf: Vec<u8>,
    pos: usize,
    eof: bool,
    line: usize,
    checked_bom: bool,
    latin1_mode: bool,
}

impl<R: Read> StreamBuffer<R> {
    fn new(reader: R) -> Self {
        Self {
            reader,
            buf: Vec::new(),
            pos: 0,
            eof: false,
            line: 1,
            checked_bom: false,
            latin1_mode: false,
        }
    }

    fn fill(&mut self, min_bytes: usize) -> VlcResult<()> {
        if self.pos > 4096 && self.pos <= self.buf.len() {
            self.buf.drain(..self.pos);
            self.pos = 0;
        }
        while !self.eof && self.buf.len().saturating_sub(self.pos) < min_bytes {
            let mut chunk = [0u8; MAX_STREAM_CHUNK];
            match self.reader.read(&mut chunk) {
                Ok(0) => self.eof = true,
                Ok(n) => self.buf.extend_from_slice(&chunk[..n]),
                Err(e) => {
                    return Err(VlcError::Io(format!("XML stream read failed: {e}")));
                }
            }
        }
        if !self.checked_bom {
            self.checked_bom = true;
            if self.buf.len().saturating_sub(self.pos) >= 3
                && self.buf[self.pos..self.pos + 3] == [0xEF, 0xBB, 0xBF]
            {
                self.pos += 3;
            }
        }
        Ok(())
    }

    fn peek_char(&mut self) -> VlcResult<Option<char>> {
        self.fill(4)?;
        if self.pos >= self.buf.len() {
            return Ok(None);
        }
        let b0 = self.buf[self.pos];
        if self.latin1_mode && b0 >= 0x80 {
            return Ok(Some(b0 as char));
        }
        if b0 < 0x80 {
            if b0 == b'\r' {
                return Ok(Some('\n'));
            }
            return Ok(Some(b0 as char));
        }
        let width = utf8_width(b0)?;
        self.fill(width)?;
        if self.buf.len().saturating_sub(self.pos) < width {
            return Err(VlcError::InvalidArg("truncated UTF-8 sequence".into()));
        }
        let slice = &self.buf[self.pos..self.pos + width];
        let s = std::str::from_utf8(slice)
            .map_err(|_| VlcError::InvalidArg("invalid UTF-8 sequence".into()))?;
        Ok(s.chars().next())
    }

    fn next_char(&mut self) -> VlcResult<Option<char>> {
        self.fill(4)?;
        if self.pos >= self.buf.len() {
            return Ok(None);
        }
        let b0 = self.buf[self.pos];
        if self.latin1_mode && b0 >= 0x80 {
            self.pos += 1;
            return Ok(Some(b0 as char));
        }
        if b0 < 0x80 {
            self.pos += 1;
            if b0 == b'\r' {
                self.line += 1;
                self.fill(1)?;
                if self.pos < self.buf.len() && self.buf[self.pos] == b'\n' {
                    self.pos += 1;
                }
                return Ok(Some('\n'));
            }
            if b0 == b'\n' {
                self.line += 1;
                return Ok(Some('\n'));
            }
            return Ok(Some(b0 as char));
        }
        let width = utf8_width(b0)?;
        self.fill(width)?;
        if self.buf.len().saturating_sub(self.pos) < width {
            return Err(VlcError::InvalidArg("truncated UTF-8 sequence".into()));
        }
        let slice = &self.buf[self.pos..self.pos + width];
        let s = std::str::from_utf8(slice)
            .map_err(|_| VlcError::InvalidArg("invalid UTF-8 sequence".into()))?;
        let ch = s
            .chars()
            .next()
            .ok_or_else(|| VlcError::InvalidArg("empty UTF-8 character".into()))?;
        self.pos += width;
        Ok(Some(ch))
    }

    fn starts_with(&mut self, lit: &str) -> VlcResult<bool> {
        let bytes = lit.as_bytes();
        self.fill(bytes.len())?;
        if self.buf.len().saturating_sub(self.pos) < bytes.len() {
            return Ok(false);
        }
        Ok(&self.buf[self.pos..self.pos + bytes.len()] == bytes)
    }

    fn consume_lit(&mut self, lit: &str) -> VlcResult<()> {
        for _ in lit.chars() {
            let _ = self.next_char()?;
        }
        Ok(())
    }

    fn skip_ws(&mut self) -> VlcResult<bool> {
        let mut skipped = false;
        while let Some(c) = self.peek_char()? {
            if is_xml_whitespace(c) {
                let _ = self.next_char()?;
                skipped = true;
            } else {
                break;
            }
        }
        Ok(skipped)
    }
}

fn utf8_width(b0: u8) -> VlcResult<usize> {
    if b0 & 0b1110_0000 == 0b1100_0000 {
        Ok(2)
    } else if b0 & 0b1111_0000 == 0b1110_0000 {
        Ok(3)
    } else if b0 & 0b1111_1000 == 0b1111_0000 {
        Ok(4)
    } else {
        Err(VlcError::InvalidArg("invalid UTF-8 leading byte".into()))
    }
}

/// Pure-Rust streaming XML pull-reader mirroring `xml_reader_t` in `modules/misc/xml/libxml.c`.
pub struct XmlReader<R: Read> {
    stream: StreamBuffer<R>,
    sys: XmlReaderSys,
}

impl<'a> XmlReader<Cursor<&'a [u8]>> {
    /// Convenience constructor over an in-memory byte slice.
    pub fn from_bytes(bytes: &'a [u8]) -> VlcResult<Self> {
        Self::open(Cursor::new(bytes))
    }

    /// Convenience constructor over an in-memory UTF-8 XML string.
    pub fn from_str(xml: &'a str) -> VlcResult<Self> {
        Self::open(Cursor::new(xml.as_bytes()))
    }
}

impl<R: Read> XmlReader<R> {
    /// Mirrors `ReaderOpen( vlc_object_t *p_this )`.
    pub fn open(reader: R) -> VlcResult<Self> {
        if !xml_has_feature(XML_WITH_THREAD) {
            return Err(VlcError::Generic("XML thread support unavailable".into()));
        }
        xml_init_parser();
        Ok(Self {
            stream: StreamBuffer::new(reader),
            sys: XmlReaderSys::default(),
        })
    }

    /// Mirrors `xmlTextReaderSetErrorHandler( p_libxml_reader, ReaderErrorHandler, p_reader )`.
    pub fn set_error_handler(&mut self, handler: ErrorHandler) {
        self.sys.error_handler = Some(handler);
    }

    /// Mirrors `ReaderUseDTD( xml_reader_t *p_reader )`.
    pub fn use_dtd(&mut self) -> VlcResult<()> {
        self.sys.default_attrs = true;
        self.sys.validate = true;
        Ok(())
    }

    /// Mirrors `ReaderNextNode( xml_reader_t *p_reader, const char **pval, const char **pnamespace )`.
    /// Returns the node type; callers may inspect `current_node()` and `current_namespace()`.
    pub fn next_node(&mut self) -> XmlReaderNodeType {
        if self.sys.pending_ns_pop > 0 {
            let count = self.sys.pending_ns_pop;
            self.sys.pending_ns_pop = 0;
            self.sys.pop_ns(count);
        }
        self.sys.node = None;
        self.sys.namespace = None;
        self.sys.attrs.clear();
        self.sys.attr_cursor = 0;
        self.sys.is_empty = false;

        if self.sys.fatal_error {
            self.sys.node_type = XmlReaderNodeType::Error;
            return XmlReaderNodeType::Error;
        }

        loop {
            match self.step_next_node() {
                Ok(Some(kind)) => {
                    self.sys.node_type = kind;
                    return kind;
                }
                Ok(None) => continue,
                Err(msg) => {
                    self.sys.fatal_error = true;
                    let line = self.stream.line;
                    self.sys.record_error(line, XmlParserSeverity::Error, msg);
                    self.sys.node = None;
                    self.sys.namespace = None;
                    self.sys.node_type = XmlReaderNodeType::Error;
                    return XmlReaderNodeType::Error;
                }
            }
        }
    }

    /// Convenience helper returning `(node_type, pval, pnamespace)` directly.
    pub fn next_node_with(&mut self) -> (XmlReaderNodeType, Option<&str>, Option<&str>) {
        let kind = self.next_node();
        (kind, self.sys.node.as_deref(), self.sys.namespace.as_deref())
    }

    /// Mirrors `ReaderNextAttr( xml_reader_t *p_reader, const char **pval, const char **pnamespace )`.
    pub fn next_attr(&mut self) -> Option<(&str, &str, Option<&str>)> {
        let idx = self.sys.attr_cursor;
        if idx >= self.sys.attrs.len() {
            return None;
        }
        self.sys.attr_cursor += 1;
        let attr = &self.sys.attrs[idx];
        Some((
            attr.name.as_str(),
            attr.value.as_str(),
            attr.namespace_uri.as_deref(),
        ))
    }

    /// Mirrors `ReaderIsEmptyElement( xml_reader_t *p_reader )`.
    pub fn is_empty_element(&self) -> bool {
        self.sys.is_empty
    }

    pub fn current_node_type(&self) -> XmlReaderNodeType {
        self.sys.node_type
    }

    pub fn current_node(&self) -> Option<&str> {
        self.sys.node.as_deref()
    }

    pub fn current_namespace(&self) -> Option<&str> {
        self.sys.namespace.as_deref()
    }

    pub fn errors(&self) -> &[XmlParserError] {
        &self.sys.errors
    }

    pub fn line_number(&self) -> usize {
        self.stream.line
    }

    /// Mirrors `ReaderClose( vlc_object_t *p_this )`.
    pub fn close(self) {
        drop(self);
    }

    fn step_next_node(&mut self) -> Result<Option<XmlReaderNodeType>, String> {
        let next = self.stream.peek_char().map_err(|e| e.to_string())?;
        let Some(ch) = next else {
            if !self.sys.element_stack.is_empty() {
                let open = self
                    .sys
                    .element_stack
                    .last()
                    .map(|f| f.name.as_str())
                    .unwrap_or("?");
                return Err(format!("Premature end of data in tag {open}"));
            }
            if !self.sys.root_seen {
                return Err("Document is empty".into());
            }
            return Ok(Some(XmlReaderNodeType::None));
        };

        if ch != '<' {
            let text = self.read_text()?;
            if self.sys.element_stack.is_empty() {
                if text.chars().all(is_xml_whitespace) {
                    return Ok(None);
                }
                return Err("Start tag expected, '<' not found".into());
            }
            // Match libxml2: whitespace-only character data is classified as
            // SIGNIFICANT_WHITESPACE and skipped by `ReaderNextNode`.
            if text.chars().all(is_xml_whitespace) {
                return Ok(None);
            }
            self.sys.node = Some(text);
            self.sys.namespace = None;
            return Ok(Some(XmlReaderNodeType::Text));
        }

        // Begins with '<'
        if self.stream.starts_with("<!--").map_err(|e| e.to_string())? {
            self.skip_comment()?;
            return Ok(None);
        }
        if self.stream.starts_with("<![CDATA[").map_err(|e| e.to_string())? {
            if self.sys.element_stack.is_empty() {
                return Err("CDATA section outside root element".into());
            }
            let cdata = self.read_cdata()?;
            self.sys.node = Some(cdata);
            self.sys.namespace = None;
            return Ok(Some(XmlReaderNodeType::Text));
        }
        if self.stream.starts_with("<!DOCTYPE").map_err(|e| e.to_string())? {
            if self.sys.root_seen {
                return Err("DOCTYPE declaration after root element".into());
            }
            self.parse_doctype()?;
            return Ok(None);
        }
        if self.stream.starts_with("<?").map_err(|e| e.to_string())? {
            self.parse_pi()?;
            return Ok(None);
        }
        if self.stream.starts_with("</").map_err(|e| e.to_string())? {
            return self.parse_end_element().map(Some);
        }
        self.parse_start_element().map(Some)
    }

    fn read_name(&mut self) -> Result<String, String> {
        let first = self
            .stream
            .peek_char()
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Unexpected EOF reading XML name".to_owned())?;
        if !is_name_start_char(first) {
            return Err(format!("Invalid XML name start character '{first}'"));
        }
        let mut name = String::new();
        name.push(
            self.stream
                .next_char()
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "Unexpected EOF".to_owned())?,
        );
        while let Some(c) = self.stream.peek_char().map_err(|e| e.to_string())? {
            if is_name_char(c) {
                let _ = self.stream.next_char().map_err(|e| e.to_string())?;
                name.push(c);
            } else {
                break;
            }
        }
        Ok(name)
    }

    fn read_attr_value(&mut self) -> Result<String, String> {
        let quote = self
            .stream
            .next_char()
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "Unexpected EOF expecting attribute quote".to_owned())?;
        if quote != '"' && quote != '\'' {
            return Err(format!("Expected '\"' or '\\'' for attribute value, got '{quote}'"));
        }
        let mut val = String::new();
        loop {
            let c = self
                .stream
                .next_char()
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "Unclosed attribute value".to_owned())?;
            if c == quote {
                break;
            }
            if c == '<' {
                return Err("Unescaped '<' in attribute value".into());
            }
            if !is_xml_char(c) {
                return Err("Invalid XML character in attribute value".into());
            }
            if c == '&' {
                let expanded = self.read_entity_ref()?;
                val.push_str(&expanded);
            } else if is_xml_whitespace(c) {
                // XML 1.0 attribute-value normalization: literal whitespace normalizes to space.
                val.push(' ');
            } else {
                val.push(c);
            }
        }
        Ok(val)
    }

    fn read_entity_ref(&mut self) -> Result<String, String> {
        let mut raw = String::new();
        loop {
            let c = self
                .stream
                .next_char()
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "Unterminated entity reference".to_owned())?;
            if c == ';' {
                break;
            }
            if is_xml_whitespace(c) || c == '<' || c == '&' || raw.len() > 256 {
                return Err(format!("Malformed entity reference '&{raw}'"));
            }
            raw.push(c);
        }
        if let Some(hex_or_dec) = raw.strip_prefix('#') {
            let code = if let Some(hex) = hex_or_dec.strip_prefix('x') {
                if hex.is_empty() {
                    return Err("Empty hex character reference".into());
                }
                u32::from_str_radix(hex, 16)
                    .map_err(|_| format!("Invalid hex character reference '&#{hex_or_dec};'"))?
            } else {
                if hex_or_dec.is_empty() {
                    return Err("Empty decimal character reference".into());
                }
                hex_or_dec
                    .parse::<u32>()
                    .map_err(|_| format!("Invalid decimal character reference '&#{hex_or_dec};'"))?
            };
            let ch = char::from_u32(code)
                .filter(|&c| is_xml_char(c))
                .ok_or_else(|| format!("Invalid XML scalar value U+{code:04X}"))?;
            return Ok(ch.to_string());
        }
        let resolved = self
            .sys
            .resolve_entity(&raw)
            .ok_or_else(|| format!("Entity '{raw}' not defined"))?
            .to_owned();
        if resolved.len() > MAX_ENTITY_EXPANSION_BYTES {
            return Err("Entity expansion limit exceeded".into());
        }
        Ok(resolved)
    }

    fn read_text(&mut self) -> Result<String, String> {
        let mut out = String::new();
        let mut close_brackets = 0usize;
        while let Some(c) = self.stream.peek_char().map_err(|e| e.to_string())? {
            if c == '<' {
                break;
            }
            let _ = self.stream.next_char().map_err(|e| e.to_string())?;
            if !is_xml_char(c) {
                return Err("Invalid XML character in text node".into());
            }
            if c == ']' {
                close_brackets += 1;
            } else if c == '>' && close_brackets >= 2 {
                return Err("Sequence ']]>' not allowed in character data".into());
            } else {
                close_brackets = 0;
            }
            if c == '&' {
                let expanded = self.read_entity_ref()?;
                out.push_str(&expanded);
            } else {
                out.push(c);
            }
        }
        Ok(out)
    }

    fn skip_comment(&mut self) -> Result<(), String> {
        self.stream.consume_lit("<!--").map_err(|e| e.to_string())?;
        let mut dashes = 0usize;
        loop {
            let c = self
                .stream
                .next_char()
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "Comment not terminated".to_owned())?;
            if !is_xml_char(c) {
                return Err("Invalid XML character in comment".into());
            }
            if c == '-' {
                dashes += 1;
            } else if c == '>' && dashes >= 2 {
                if dashes > 2 {
                    return Err("'--' not allowed inside XML comment".into());
                }
                break;
            } else {
                if dashes >= 2 {
                    return Err("'--' not allowed inside XML comment".into());
                }
                dashes = 0;
            }
        }
        Ok(())
    }

    fn read_cdata(&mut self) -> Result<String, String> {
        self.stream
            .consume_lit("<![CDATA[")
            .map_err(|e| e.to_string())?;
        let mut out = String::new();
        let mut brackets = 0usize;
        loop {
            let c = self
                .stream
                .next_char()
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "CDATA section not terminated".to_owned())?;
            if !is_xml_char(c) {
                return Err("Invalid XML character in CDATA".into());
            }
            if c == ']' {
                brackets += 1;
            } else if c == '>' && brackets >= 2 {
                for _ in 0..(brackets - 2) {
                    out.push(']');
                }
                break;
            } else {
                for _ in 0..brackets {
                    out.push(']');
                }
                brackets = 0;
                out.push(c);
            }
        }
        Ok(out)
    }

    fn parse_pi(&mut self) -> Result<(), String> {
        self.stream.consume_lit("<?").map_err(|e| e.to_string())?;
        let target = self.read_name()?;
        let mut body = String::new();
        let mut saw_q = false;
        if let Some(c) = self.stream.peek_char().map_err(|e| e.to_string())? {
            if !is_xml_whitespace(c) && c != '?' {
                return Err("Expected whitespace or '?>' after PI target".into());
            }
        }
        loop {
            let c = self
                .stream
                .next_char()
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "Processing instruction not terminated".to_owned())?;
            if !is_xml_char(c) {
                return Err("Invalid XML character in processing instruction".into());
            }
            if saw_q && c == '>' {
                break;
            }
            if saw_q {
                body.push('?');
            }
            if c == '?' {
                saw_q = true;
            } else {
                saw_q = false;
                body.push(c);
            }
        }
        if target.eq_ignore_ascii_case("xml") {
            if target != "xml" {
                return Err("Reserved processing instruction target 'xml'".into());
            }
            let lower = body.to_ascii_lowercase();
            if lower.contains("iso-8859-1") || lower.contains("latin1") {
                self.stream.latin1_mode = true;
            }
        }
        Ok(())
    }

    fn parse_doctype(&mut self) -> Result<(), String> {
        self.stream
            .consume_lit("<!DOCTYPE")
            .map_err(|e| e.to_string())?;
        let _ = self.stream.skip_ws().map_err(|e| e.to_string())?;
        let root_name = self.read_name()?;
        self.sys.doctype_root = Some(root_name);

        let mut quote: Option<char> = None;
        let mut bracket_depth = 0usize;
        let mut subset = String::new();

        loop {
            let c = self
                .stream
                .next_char()
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "DOCTYPE declaration not terminated".to_owned())?;
            if let Some(q) = quote {
                if bracket_depth > 0 {
                    subset.push(c);
                }
                if c == q {
                    quote = None;
                }
                continue;
            }
            match c {
                '"' | '\'' => {
                    quote = Some(c);
                    if bracket_depth > 0 {
                        subset.push(c);
                    }
                }
                '[' => {
                    if bracket_depth > 0 {
                        subset.push(c);
                    }
                    bracket_depth += 1;
                }
                ']' => {
                    if bracket_depth == 0 {
                        return Err("Unexpected ']' in DOCTYPE".into());
                    }
                    bracket_depth -= 1;
                    if bracket_depth > 0 {
                        subset.push(c);
                    }
                }
                '>' if bracket_depth == 0 => break,
                other => {
                    if bracket_depth > 0 {
                        subset.push(other);
                    }
                }
            }
        }

        if !subset.is_empty() {
            self.parse_dtd_internal_subset(&subset);
        }
        Ok(())
    }

    fn parse_dtd_internal_subset(&mut self, subset: &str) {
        let mut rest = subset.trim();
        while let Some(idx) = rest.find("<!") {
            rest = &rest[idx + 2..];
            if let Some(after) = rest.strip_prefix("ENTITY") {
                if let Some((decl, tail)) = split_dtd_decl(after) {
                    self.parse_dtd_entity_decl(decl);
                    rest = tail;
                    continue;
                }
            } else if let Some(after) = rest.strip_prefix("ATTLIST") {
                if let Some((decl, tail)) = split_dtd_decl(after) {
                    self.parse_dtd_attlist_decl(decl);
                    rest = tail;
                    continue;
                }
            }
            if let Some(end) = rest.find('>') {
                rest = &rest[end + 1..];
            } else {
                break;
            }
        }
    }

    fn parse_dtd_entity_decl(&mut self, decl: &str) {
        let trimmed = decl.trim();
        // Skip parameter entities (% name ...)
        if trimmed.starts_with('%') {
            return;
        }
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        let Some(name) = parts.next().filter(|s| !s.is_empty()) else {
            return;
        };
        let val_part = parts.next().unwrap_or("").trim();
        if let Some(val) = extract_quoted(val_part) {
            self.sys.entities.insert(name.to_owned(), val.to_owned());
        }
    }

    fn parse_dtd_attlist_decl(&mut self, decl: &str) {
        let tokens = tokenize_dtd(decl);
        if tokens.len() < 4 {
            return;
        }
        let elem = &tokens[0];
        let mut idx = 1usize;
        while idx + 2 < tokens.len() {
            let attr_name = &tokens[idx];
            // Type token may be "(a|b)" or "CDATA" / "ID" etc.
            let _attr_type = &tokens[idx + 1];
            let default_decl = &tokens[idx + 2];
            if default_decl == "#REQUIRED" {
                self.sys
                    .dtd_attrs
                    .entry(elem.clone())
                    .or_default()
                    .push(DtdAttrSpec {
                        name: attr_name.clone(),
                        default_value: None,
                        required: true,
                    });
                idx += 3;
            } else if default_decl == "#IMPLIED" {
                idx += 3;
            } else if default_decl == "#FIXED" {
                if idx + 3 < tokens.len() {
                    if let Some(val) = unquote(&tokens[idx + 3]) {
                        self.sys
                            .dtd_attrs
                            .entry(elem.clone())
                            .or_default()
                            .push(DtdAttrSpec {
                                name: attr_name.clone(),
                                default_value: Some(val.to_owned()),
                                required: false,
                            });
                    }
                    idx += 4;
                } else {
                    break;
                }
            } else if let Some(val) = unquote(default_decl) {
                self.sys
                    .dtd_attrs
                    .entry(elem.clone())
                    .or_default()
                    .push(DtdAttrSpec {
                        name: attr_name.clone(),
                        default_value: Some(val.to_owned()),
                        required: false,
                    });
                idx += 3;
            } else {
                idx += 1;
            }
        }
    }

    fn parse_start_element(&mut self) -> Result<XmlReaderNodeType, String> {
        if self.sys.root_closed {
            return Err("Extra content at the end of the document".into());
        }
        if self.sys.element_stack.len() >= MAX_NESTING_DEPTH {
            return Err("Maximum XML nesting depth exceeded".into());
        }
        let open_line = self.stream.line;
        // Consume '<'
        let _ = self.stream.next_char().map_err(|e| e.to_string())?;
        let elem_name = self.read_name()?;

        let mut raw_attrs: Vec<(String, String)> = Vec::new();
        let mut seen_attr_names = HashSet::new();
        let mut is_empty = false;

        loop {
            let skipped = self.stream.skip_ws().map_err(|e| e.to_string())?;
            if self.stream.starts_with("/>").map_err(|e| e.to_string())? {
                self.stream.consume_lit("/>").map_err(|e| e.to_string())?;
                is_empty = true;
                break;
            }
            let next = self
                .stream
                .peek_char()
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("Unclosed start tag <{elem_name}>"))?;
            if next == '>' {
                let _ = self.stream.next_char().map_err(|e| e.to_string())?;
                break;
            }
            if !skipped {
                return Err(format!("Missing whitespace between attributes in <{elem_name}>"));
            }
            let attr_name = self.read_name()?;
            if !seen_attr_names.insert(attr_name.clone()) {
                return Err(format!("Duplicate attribute '{attr_name}' in <{elem_name}>"));
            }
            let _ = self.stream.skip_ws().map_err(|e| e.to_string())?;
            let eq = self
                .stream
                .next_char()
                .map_err(|e| e.to_string())?
                .ok_or_else(|| format!("Unexpected EOF in attribute '{attr_name}'"))?;
            if eq != '=' {
                return Err(format!("Expected '=' after attribute '{attr_name}'"));
            }
            let _ = self.stream.skip_ws().map_err(|e| e.to_string())?;
            let attr_val = self.read_attr_value()?;
            raw_attrs.push((attr_name, attr_val));
        }

        let is_root = !self.sys.root_seen;
        self.sys.root_seen = true;

        // Validate DOCTYPE root & DTD attributes if `ReaderUseDTD` is enabled.
        if self.sys.validate {
            if is_root {
                match self.sys.doctype_root.as_deref() {
                    Some(expected) if expected != elem_name => {
                        self.sys.record_error(
                            open_line,
                            XmlParserSeverity::ValidityError,
                            format!("Root element '{elem_name}' does not match DOCTYPE '{expected}'"),
                        );
                    }
                    None => {
                        self.sys.record_error(
                            open_line,
                            XmlParserSeverity::ValidityError,
                            "No DTD found!",
                        );
                    }
                    _ => {}
                }
            }
            if let Some(specs) = self.sys.dtd_attrs.get(&elem_name).cloned() {
                for spec in &specs {
                    if spec.required && !seen_attr_names.contains(&spec.name) {
                        self.sys.record_error(
                            open_line,
                            XmlParserSeverity::ValidityError,
                            format!(
                                "Element <{elem_name}> does not carry attribute '{}'",
                                spec.name
                            ),
                        );
                    }
                }
            }
        }

        if self.sys.default_attrs {
            if let Some(specs) = self.sys.dtd_attrs.get(&elem_name).cloned() {
                for spec in specs {
                    if !seen_attr_names.contains(&spec.name) {
                        if let Some(def) = spec.default_value {
                            seen_attr_names.insert(spec.name.clone());
                            raw_attrs.push((spec.name, def));
                        }
                    }
                }
            }
        }

        // Push namespace declarations onto `ns_stack` first so element & attributes resolve against them.
        let mut ns_bindings_count = 0usize;
        for (name, val) in &raw_attrs {
            if name == "xmlns" {
                self.sys.ns_stack.push((None, val.clone()));
                ns_bindings_count += 1;
            } else if let Some(prefix) = name.strip_prefix("xmlns:") {
                self.sys
                    .ns_stack
                    .push((Some(prefix.to_owned()), val.clone()));
                ns_bindings_count += 1;
            }
        }

        let elem_prefix = split_qname(&elem_name).0;
        let elem_ns = self.sys.resolve_ns_prefix(elem_prefix);

        let mut resolved_attrs = Vec::with_capacity(raw_attrs.len());
        for (name, value) in raw_attrs {
            let ns_uri = if name == "xmlns" || name.starts_with("xmlns:") {
                Some(XMLNS_NAMESPACE_URI.to_owned())
            } else if let Some(prefix) = split_qname(&name).0 {
                self.sys.resolve_ns_prefix(Some(prefix))
            } else {
                None
            };
            resolved_attrs.push(XmlAttr {
                name,
                value,
                namespace_uri: ns_uri,
            });
        }

        self.sys.attrs = resolved_attrs;
        self.sys.attr_cursor = 0;
        self.sys.is_empty = is_empty;
        self.sys.node = Some(elem_name.clone());
        self.sys.namespace = elem_ns.clone();

        if is_empty {
            self.sys.pending_ns_pop = ns_bindings_count;
            if is_root {
                self.sys.root_closed = true;
            }
        } else {
            self.sys.element_stack.push(ElementFrame {
                name: elem_name,
                namespace_uri: elem_ns,
                ns_bindings_count,
            });
        }

        Ok(XmlReaderNodeType::StartElem)
    }

    fn parse_end_element(&mut self) -> Result<XmlReaderNodeType, String> {
        self.stream.consume_lit("</").map_err(|e| e.to_string())?;
        let close_name = self.read_name()?;
        let _ = self.stream.skip_ws().map_err(|e| e.to_string())?;
        let gt = self
            .stream
            .next_char()
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("Unexpected EOF in closing tag </{close_name}>"))?;
        if gt != '>' {
            return Err(format!("Expected '>' in closing tag </{close_name}>"));
        }
        let frame = self
            .sys
            .element_stack
            .pop()
            .ok_or_else(|| format!("Unexpected closing tag </{close_name}>"))?;
        if frame.name != close_name {
            return Err(format!(
                "Opening and ending tag mismatch: {} line and {}",
                frame.name, close_name
            ));
        }
        self.sys.pop_ns(frame.ns_bindings_count);
        if self.sys.element_stack.is_empty() {
            self.sys.root_closed = true;
        }
        self.sys.node = Some(frame.name);
        self.sys.namespace = frame.namespace_uri;
        self.sys.is_empty = false;
        Ok(XmlReaderNodeType::EndElem)
    }
}

fn split_qname(qname: &str) -> (Option<&str>, &str) {
    match qname.split_once(':') {
        Some((prefix, local)) => (Some(prefix), local),
        None => (None, qname),
    }
}

fn split_dtd_decl(s: &str) -> Option<(&str, &str)> {
    let mut quote: Option<char> = None;
    for (idx, ch) in s.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
        } else if ch == '"' || ch == '\'' {
            quote = Some(ch);
        } else if ch == '>' {
            return Some((&s[..idx], &s[idx + 1..]));
        }
    }
    None
}

fn extract_quoted(s: &str) -> Option<&str> {
    let first = s.chars().next()?;
    if first != '"' && first != '\'' {
        return None;
    }
    let rest = &s[1..];
    let end = rest.find(first)?;
    Some(&rest[..end])
}

fn unquote(s: &str) -> Option<&str> {
    if s.len() >= 2 {
        let bytes = s.as_bytes();
        let first = bytes[0];
        let last = bytes[s.len() - 1];
        if (first == b'"' && last == b'"') || (first == b'\'' && last == b'\'') {
            return Some(&s[1..s.len() - 1]);
        }
    }
    None
}

fn tokenize_dtd(decl: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = decl.chars().peekable();
    while let Some(&c) = chars.peek() {
        if is_xml_whitespace(c) {
            chars.next();
            continue;
        }
        if c == '"' || c == '\'' {
            let quote = c;
            let mut tok = String::new();
            tok.push(chars.next().unwrap_or(quote));
            for ch in chars.by_ref() {
                tok.push(ch);
                if ch == quote {
                    break;
                }
            }
            tokens.push(tok);
        } else if c == '(' {
            let mut tok = String::new();
            for ch in chars.by_ref() {
                tok.push(ch);
                if ch == ')' {
                    break;
                }
            }
            tokens.push(tok);
        } else {
            let mut tok = String::new();
            while let Some(&ch) = chars.peek() {
                if is_xml_whitespace(ch) {
                    break;
                }
                tok.push(ch);
                chars.next();
            }
            tokens.push(tok);
        }
    }
    tokens
}

const fn is_xml_whitespace(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

const fn is_xml_char(c: char) -> bool {
    matches!(
        c as u32,
        0x9 | 0xA | 0xD | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF
    )
}

const fn is_name_start_char(c: char) -> bool {
    matches!(
        c as u32,
        0x3A // ':'
            | 0x41..=0x5A // 'A'..='Z'
            | 0x5F // '_'
            | 0x61..=0x7A // 'a'..='z'
            | 0xC0..=0xD6
            | 0xD8..=0xF6
            | 0xF8..=0x2FF
            | 0x370..=0x37D
            | 0x37F..=0x1FFF
            | 0x200C..=0x200D
            | 0x2070..=0x218F
            | 0x2C00..=0x2FEF
            | 0x3001..=0xD7FF
            | 0xF900..=0xFDCF
            | 0xFDF0..=0xFFFD
            | 0x10000..=0xEFFFF
    )
}

const fn is_name_char(c: char) -> bool {
    is_name_start_char(c)
        || matches!(
            c as u32,
            0x2D // '-'
                | 0x2E // '.'
                | 0x30..=0x39 // '0'..='9'
                | 0xB7
                | 0x0300..=0x036F
                | 0x203F..=0x2040
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct ChunkedReader<'a> {
        data: &'a [u8],
        pos: usize,
        chunk: usize,
    }

    impl<'a> Read for ChunkedReader<'a> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.pos >= self.data.len() {
                return Ok(0);
            }
            let n = self.chunk.min(buf.len()).min(self.data.len() - self.pos);
            buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }
    }

    #[test]
    fn context_init_and_catalog_resolution() {
        let mut ctx = XmlContext::open().expect("open xml context");
        assert!(xml_has_feature(XML_WITH_THREAD));
        assert!(is_parser_initialized());

        ctx.catalog_load(None).expect("init catalog");
        assert!(ctx.catalog().is_initialized());

        ctx.catalog_add("public", "-//VLC//DTD XSPF 1.0//EN", "file:///dtd/xspf.dtd")
            .expect("add public catalog");
        ctx.catalog_add(
            "rewriteSystem",
            "http://example.org/schema/",
            "file:///local/schema/",
        )
        .expect("add rewriteSystem");

        assert_eq!(
            ctx.catalog().resolve_public("-//VLC//DTD XSPF 1.0//EN"),
            Some("file:///dtd/xspf.dtd")
        );
        assert_eq!(
            ctx.catalog()
                .resolve_system("http://example.org/schema/playlist.xsd")
                .as_deref(),
            Some("file:///local/schema/playlist.xsd")
        );

        let catalog_xml = r#"<catalog xmlns="urn:oasis:names:tc:entity:xmlns:xml:catalog">
            <uri name="urn:vlc:test" uri="file:///vlc/test.xml"/>
        </catalog>"#;
        let count = ctx
            .catalog_mut()
            .load_from_str(catalog_xml)
            .expect("load catalog xml");
        assert_eq!(count, 1);
        assert_eq!(
            ctx.catalog().resolve_uri("urn:vlc:test").as_deref(),
            Some("file:///vlc/test.xml")
        );
        ctx.close();
    }

    #[test]
    fn pull_reader_namespaces_attrs_and_empty_elements() {
        let xml = concat!(
            "\u{FEFF}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            "<!-- header comment -->\n",
            "<playlist version=\"1\" xmlns=\"http://xspf.org/ns/0/\" xmlns:vlc=\"http://www.videolan.org/vlc/playlist/ns/0/\">\n",
            "  <title>Mix &amp; Match &#x266A;</title>\n",
            "  <trackList>\n",
            "    <vlc:item tid=\"0\"/>\n",
            "    <annotation><![CDATA[raw <tag> & text]]></annotation>\n",
            "  </trackList>\n",
            "</playlist>\n"
        );
        // Feed 3 bytes per read call to exercise incremental StreamRead buffering.
        let chunked = ChunkedReader {
            data: xml.as_bytes(),
            pos: 0,
            chunk: 3,
        };
        let mut reader = XmlReader::open(chunked).expect("open reader");

        assert_eq!(reader.next_node(), XmlReaderNodeType::StartElem);
        assert_eq!(reader.current_node(), Some("playlist"));
        assert_eq!(reader.current_namespace(), Some("http://xspf.org/ns/0/"));
        assert!(!reader.is_empty_element());

        let mut attrs = Vec::new();
        while let Some((k, v, ns)) = reader.next_attr() {
            attrs.push((k.to_owned(), v.to_owned(), ns.map(str::to_owned)));
        }
        assert_eq!(attrs[0], ("version".into(), "1".into(), None));
        assert_eq!(
            attrs[1],
            (
                "xmlns".into(),
                "http://xspf.org/ns/0/".into(),
                Some(XMLNS_NAMESPACE_URI.into())
            )
        );

        assert_eq!(reader.next_node(), XmlReaderNodeType::StartElem);
        assert_eq!(reader.current_node(), Some("title"));
        assert_eq!(reader.next_node(), XmlReaderNodeType::Text);
        assert_eq!(reader.current_node(), Some("Mix & Match ♪"));
        assert_eq!(reader.next_node(), XmlReaderNodeType::EndElem);
        assert_eq!(reader.current_node(), Some("title"));

        assert_eq!(reader.next_node(), XmlReaderNodeType::StartElem);
        assert_eq!(reader.current_node(), Some("trackList"));

        assert_eq!(reader.next_node(), XmlReaderNodeType::StartElem);
        assert_eq!(reader.current_node(), Some("vlc:item"));
        assert_eq!(
            reader.current_namespace(),
            Some("http://www.videolan.org/vlc/playlist/ns/0/")
        );
        assert!(reader.is_empty_element());
        assert_eq!(reader.next_attr(), Some(("tid", "0", None)));
        assert_eq!(reader.next_attr(), None);

        // Self-closing element does NOT emit EndElem; next node is <annotation>.
        assert_eq!(reader.next_node(), XmlReaderNodeType::StartElem);
        assert_eq!(reader.current_node(), Some("annotation"));
        assert_eq!(reader.next_node(), XmlReaderNodeType::Text);
        assert_eq!(reader.current_node(), Some("raw <tag> & text"));
        assert_eq!(reader.next_node(), XmlReaderNodeType::EndElem);
        assert_eq!(reader.current_node(), Some("annotation"));
        assert_eq!(reader.next_node(), XmlReaderNodeType::EndElem);
        assert_eq!(reader.current_node(), Some("trackList"));
        assert_eq!(reader.next_node(), XmlReaderNodeType::EndElem);
        assert_eq!(reader.current_node(), Some("playlist"));
        assert_eq!(reader.next_node(), XmlReaderNodeType::None);
        assert!(reader.errors().is_empty());
    }

    #[test]
    fn dtd_default_attrs_entities_and_validation() {
        let xml = r#"<!DOCTYPE root [
            <!ENTITY greeting "Hello VLC">
            <!ATTLIST item kind CDATA "audio" req CDATA #REQUIRED>
        ]>
        <root><item req="1">&greeting;</item><item/></root>"#;
        let mut reader = XmlReader::from_str(xml).expect("open reader");
        reader.use_dtd().expect("enable dtd");

        assert_eq!(reader.next_node(), XmlReaderNodeType::StartElem);
        assert_eq!(reader.current_node(), Some("root"));

        assert_eq!(reader.next_node(), XmlReaderNodeType::StartElem);
        assert_eq!(reader.current_node(), Some("item"));
        assert_eq!(reader.next_attr(), Some(("req", "1", None)));
        assert_eq!(reader.next_attr(), Some(("kind", "audio", None)));
        assert_eq!(reader.next_attr(), None);

        assert_eq!(reader.next_node(), XmlReaderNodeType::Text);
        assert_eq!(reader.current_node(), Some("Hello VLC"));
        assert_eq!(reader.next_node(), XmlReaderNodeType::EndElem);

        // Second <item/> misses #REQUIRED attribute `req`, recording a ValidityError.
        assert_eq!(reader.next_node(), XmlReaderNodeType::StartElem);
        assert!(reader.is_empty_element());
        assert_eq!(reader.next_node(), XmlReaderNodeType::EndElem);
        assert_eq!(reader.current_node(), Some("root"));
        assert_eq!(reader.next_node(), XmlReaderNodeType::None);
        assert_eq!(reader.errors().len(), 1);
        assert_eq!(reader.errors()[0].severity, XmlParserSeverity::ValidityError);
    }

    #[test]
    fn error_handler_reports_line_on_mismatched_tag() {
        let xml = "<root>\n  <open>\n</wrong></root>";
        let captured = Arc::new(Mutex::new(Vec::<XmlParserError>::new()));
        let captured_clone = Arc::clone(&captured);

        let mut reader = XmlReader::from_str(xml).expect("open reader");
        reader.set_error_handler(Box::new(move |err| {
            if let Ok(mut guard) = captured_clone.lock() {
                guard.push(err.clone());
            }
        }));

        assert_eq!(reader.next_node(), XmlReaderNodeType::StartElem);
        assert_eq!(reader.next_node(), XmlReaderNodeType::StartElem);
        assert_eq!(reader.next_node(), XmlReaderNodeType::Error);

        let errs = captured.lock().expect("lock errs");
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].line, 3);
        assert!(errs[0].to_string().contains("XML parser error (line 3)"));
    }
}
