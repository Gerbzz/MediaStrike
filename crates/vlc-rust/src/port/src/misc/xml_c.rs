//! Pure-Rust port of `videolan/vlc` `src/misc/xml.c`
//! (with companion contract types from `include/vlc_xml.h`).
//!
//! XML parser and XML stream reader wrapper for VLC XML modules.
//!
//! Upstream provenance:
//! - Original file: `src/misc/xml.c` (`videolan/vlc`)
//! - Companion header: `include/vlc_xml.h`
//! - Copyright (C) 2004-2010 VLC authors and VideoLAN
//! - Authors: Gildas Bazin <gbazin@videolan.org>
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (`LGPL-2.1-or-later`) / GNU General Public License v2.0 or later
//!   (`GPL-2.0-or-later`).

use std::collections::{HashMap, VecDeque};
use std::fmt;

use crate::prelude::{VlcError, VlcResult};

/// VLC object name passed to `vlc_custom_create(..., "xml")` in `xml_Create`.
pub const XML_OBJECT_NAME: &str = "xml";

/// VLC module capability requested via `module_need(..., "xml", NULL, false)`.
pub const XML_CAPABILITY: &str = "xml";

/// Diagnostic message logged when no `"xml"` module is found in `xml_Create`.
pub const ERR_XML_PROVIDER_NOT_FOUND: &str = "XML provider not found";

/// VLC object name passed to `vlc_custom_create(..., "xml reader")` in `xml_ReaderCreate`.
pub const XML_READER_OBJECT_NAME: &str = "xml reader";

/// VLC module capability requested via `module_need(..., "xml reader", NULL, false)`.
pub const XML_READER_CAPABILITY: &str = "xml reader";

/// Diagnostic message logged when no `"xml reader"` module is found in `xml_ReaderCreate`.
pub const ERR_XML_READER_NOT_FOUND: &str = "XML reader not found";

/// Raw node status code returned on reader error (`XML_READER_ERROR`).
pub const XML_READER_ERROR: i32 = -1;
/// Raw node status code returned at end of stream (`XML_READER_NONE`).
pub const XML_READER_NONE: i32 = 0;
/// Raw node status code returned for an element start tag (`XML_READER_STARTELEM`).
pub const XML_READER_STARTELEM: i32 = 1;
/// Raw node status code returned for an element end tag (`XML_READER_ENDELEM`).
pub const XML_READER_ENDELEM: i32 = 2;
/// Raw node status code returned for text content (`XML_READER_TEXT`).
pub const XML_READER_TEXT: i32 = 3;

/// Return value of `xml_ReaderIsEmptyElement` when `pf_is_empty == NULL`.
pub const XML_READER_IS_EMPTY_UNSUPPORTED: i32 = -2;

/// Node event type yielded by [`XmlReader::next_node`] / [`xml_reader_next_node`].
///
/// Mirrors the anonymous enum in `include/vlc_xml.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum XmlReaderNodeType {
    /// Parsing or I/O error (`XML_READER_ERROR = -1`).
    Error = XML_READER_ERROR,
    /// End of XML document / no more nodes (`XML_READER_NONE = 0`).
    #[default]
    None = XML_READER_NONE,
    /// Opening element tag (`XML_READER_STARTELEM = 1`).
    StartElem = XML_READER_STARTELEM,
    /// Closing element tag (`XML_READER_ENDELEM = 2`).
    EndElem = XML_READER_ENDELEM,
    /// Character / text data (`XML_READER_TEXT = 3`).
    Text = XML_READER_TEXT,
}

impl XmlReaderNodeType {
    /// Converts a raw `int` status code from `pf_next_node` into [`XmlReaderNodeType`].
    pub const fn from_raw(code: i32) -> Self {
        match code {
            XML_READER_NONE => Self::None,
            XML_READER_STARTELEM => Self::StartElem,
            XML_READER_ENDELEM => Self::EndElem,
            XML_READER_TEXT => Self::Text,
            _ => Self::Error,
        }
    }

    /// Converts this [`XmlReaderNodeType`] back into its upstream `int` constant.
    pub const fn to_raw(self) -> i32 {
        self as i32
    }
}

/// Trait implemented by VLC `"xml"` provider modules (`xml_t` callbacks).
pub trait XmlProvider: Send {
    /// Returns the name of the bound XML module.
    fn module_name(&self) -> &str;

    /// Loads an XML catalog file (`pf_catalog_load`).
    fn catalog_load(&mut self, catalog: &str);

    /// Adds a catalog mapping entry (`pf_catalog_add`).
    fn catalog_add(&mut self, entry_type: &str, orig: &str, value: &str);

    /// Releases module resources on `module_unneed` (`xml_Delete`).
    fn close(&mut self) {}
}

/// Trait implemented by VLC `"xml reader"` modules (`xml_reader_t` callbacks).
pub trait XmlReaderBackend: Send {
    /// Returns the name of the bound XML reader module.
    fn module_name(&self) -> &str;

    /// Advances to the next XML node (`pf_next_node`).
    ///
    /// When `with_namespace` is `true`, `namespace` receives the active
    /// namespace URI (if any) and `value` receives the local name.
    fn next_node(
        &mut self,
        value: &mut Option<String>,
        namespace: Option<&mut Option<String>>,
    ) -> XmlReaderNodeType;

    /// Returns the next attribute on the current start element (`pf_next_attr`).
    ///
    /// Returns `Some(attr_name)` and populates `value` (and `namespace` if
    /// requested), or `None` when no attributes remain.
    fn next_attr(
        &mut self,
        value: &mut Option<String>,
        namespace: Option<&mut Option<String>>,
    ) -> Option<String>;

    /// Enables DTD usage/validation if supported by the reader (`pf_use_dtd`).
    ///
    /// Returns `0` (`VLC_SUCCESS`) on success or `-1` (`VLC_EGENERIC`) on failure.
    fn use_dtd(&mut self) -> i32;

    /// Reports whether the current start element is self-closing (`pf_is_empty`).
    ///
    /// Returns `None` when `pf_is_empty` is not implemented (which maps to `-2`
    /// in [`XmlReader::is_empty_element`]), or `Some(1)` / `Some(0)` / `Some(-1)`.
    fn is_empty(&mut self) -> Option<i32>;

    /// Releases module resources on `module_unneed` (`xml_ReaderDelete`).
    fn close(&mut self) {}
}

/// Factory function signature for instantiating an `"xml"` module.
pub type XmlProviderFactory = Box<dyn FnMut() -> VlcResult<Box<dyn XmlProvider>> + Send>;

/// Factory function signature for instantiating an `"xml reader"` module from a byte stream.
pub type XmlReaderFactory = Box<dyn FnMut(Vec<u8>) -> VlcResult<Box<dyn XmlReaderBackend>> + Send>;

/// Registry modelling VLC's `module_need` / `module_unneed` lookup for XML capabilities.
pub struct XmlModuleRegistry {
    xml_providers: Vec<(String, XmlProviderFactory)>,
    reader_providers: Vec<(String, XmlReaderFactory)>,
    error_log: Vec<String>,
}

impl Default for XmlModuleRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for XmlModuleRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let xml_names: Vec<&str> = self.xml_providers.iter().map(|(n, _)| n.as_str()).collect();
        let reader_names: Vec<&str> = self
            .reader_providers
            .iter()
            .map(|(n, _)| n.as_str())
            .collect();
        f.debug_struct("XmlModuleRegistry")
            .field("xml_providers", &xml_names)
            .field("reader_providers", &reader_names)
            .field("error_log", &self.error_log)
            .finish()
    }
}

impl XmlModuleRegistry {
    /// Creates an empty module registry with no XML modules registered.
    pub fn new() -> Self {
        Self {
            xml_providers: Vec::new(),
            reader_providers: Vec::new(),
            error_log: Vec::new(),
        }
    }

    /// Creates a registry pre-populated with the built-in pure-Rust `"xml"` and
    /// `"xml reader"` modules.
    pub fn with_defaults() -> Self {
        let mut reg = Self::new();
        reg.register_xml_provider("builtin-xml", Box::new(|| Ok(Box::new(XmlCatalogProvider::new()))));
        reg.register_xml_reader_provider(
            "builtin-xml-reader",
            Box::new(|stream| Ok(Box::new(BuiltinXmlReader::new(stream)))),
        );
        reg
    }

    /// Registers an `"xml"` capability provider module.
    pub fn register_xml_provider(&mut self, name: impl Into<String>, factory: XmlProviderFactory) {
        self.xml_providers.push((name.into(), factory));
    }

    /// Registers an `"xml reader"` capability provider module.
    pub fn register_xml_reader_provider(
        &mut self,
        name: impl Into<String>,
        factory: XmlReaderFactory,
    ) {
        self.reader_providers.push((name.into(), factory));
    }

    /// Returns diagnostic error messages recorded by `msg_Err` during module lookup.
    pub fn error_log(&self) -> &[String] {
        &self.error_log
    }

    /// Mirrors `module_need(p_xml, "xml", NULL, false)`.
    fn need_xml(&mut self) -> VlcResult<Box<dyn XmlProvider>> {
        for (_, factory) in &mut self.xml_providers {
            if let Ok(provider) = factory() {
                return Ok(provider);
            }
        }
        self.error_log.push(ERR_XML_PROVIDER_NOT_FOUND.to_string());
        Err(VlcError::NotFound(ERR_XML_PROVIDER_NOT_FOUND.to_string()))
    }

    /// Mirrors `module_need(reader, "xml reader", NULL, false)`.
    fn need_xml_reader(&mut self, stream: Vec<u8>) -> VlcResult<Box<dyn XmlReaderBackend>> {
        for (_, factory) in &mut self.reader_providers {
            if let Ok(backend) = factory(stream.clone()) {
                return Ok(backend);
            }
        }
        self.error_log.push(ERR_XML_READER_NOT_FOUND.to_string());
        Err(VlcError::NotFound(ERR_XML_READER_NOT_FOUND.to_string()))
    }
}

/// XML parser / catalog instance (`xml_t` in `include/vlc_xml.h`).
pub struct Xml {
    object_name: &'static str,
    provider: Option<Box<dyn XmlProvider>>,
}

impl fmt::Debug for Xml {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Xml")
            .field("object_name", &self.object_name)
            .field(
                "module",
                &self.provider.as_ref().map(|p| p.module_name()),
            )
            .finish()
    }
}

impl Xml {
    /// Creates an instance of an XML parser (`xml_Create`).
    ///
    /// Queries `registry` for capability `"xml"`. If no provider is available,
    /// records `"XML provider not found"` and returns [`VlcError::NotFound`].
    pub fn create(registry: &mut XmlModuleRegistry) -> VlcResult<Self> {
        let provider = registry.need_xml()?;
        Ok(Self {
            object_name: XML_OBJECT_NAME,
            provider: Some(provider),
        })
    }

    /// Wraps an already-instantiated [`XmlProvider`] directly.
    pub fn from_provider(provider: Box<dyn XmlProvider>) -> Self {
        Self {
            object_name: XML_OBJECT_NAME,
            provider: Some(provider),
        }
    }

    /// Returns the VLC object name (`"xml"`).
    pub fn object_name(&self) -> &'static str {
        self.object_name
    }

    /// Returns the active module name, or `None` if deleted.
    pub fn module_name(&self) -> Option<&str> {
        self.provider.as_ref().map(|p| p.module_name())
    }

    /// Loads an XML catalog (`xml_CatalogLoad`).
    pub fn catalog_load(&mut self, catalog: &str) {
        if let Some(provider) = &mut self.provider {
            provider.catalog_load(catalog);
        }
    }

    /// Adds a catalog rewrite rule (`xml_CatalogAdd`).
    pub fn catalog_add(&mut self, entry_type: &str, orig: &str, value: &str) {
        if let Some(provider) = &mut self.provider {
            provider.catalog_add(entry_type, orig, value);
        }
    }

    /// Deletes this XML parser instance (`xml_Delete`), invoking `module_unneed`.
    pub fn delete(mut self) {
        self.unneed();
    }

    fn unneed(&mut self) {
        if let Some(mut provider) = self.provider.take() {
            provider.close();
        }
    }
}

impl Drop for Xml {
    fn drop(&mut self) {
        self.unneed();
    }
}

/// XML stream reader instance (`xml_reader_t` in `include/vlc_xml.h`).
pub struct XmlReader {
    object_name: &'static str,
    backend: Option<Box<dyn XmlReaderBackend>>,
}

impl fmt::Debug for XmlReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("XmlReader")
            .field("object_name", &self.object_name)
            .field(
                "module",
                &self.backend.as_ref().map(|b| b.module_name()),
            )
            .finish()
    }
}

impl XmlReader {
    /// Creates an XML reader for `stream` (`xml_ReaderCreate`).
    ///
    /// Queries `registry` for capability `"xml reader"`. If no module is
    /// available, logs `"XML reader not found"` and returns [`VlcError::NotFound`].
    pub fn create(registry: &mut XmlModuleRegistry, stream: Vec<u8>) -> VlcResult<Self> {
        let backend = registry.need_xml_reader(stream)?;
        Ok(Self {
            object_name: XML_READER_OBJECT_NAME,
            backend: Some(backend),
        })
    }

    /// Wraps an already-instantiated [`XmlReaderBackend`] directly.
    pub fn from_backend(backend: Box<dyn XmlReaderBackend>) -> Self {
        Self {
            object_name: XML_READER_OBJECT_NAME,
            backend: Some(backend),
        }
    }

    /// Returns the VLC object name (`"xml reader"`).
    pub fn object_name(&self) -> &'static str {
        self.object_name
    }

    /// Returns the active module name, or `None` if deleted.
    pub fn module_name(&self) -> Option<&str> {
        self.backend.as_ref().map(|b| b.module_name())
    }

    /// Advances to the next XML node without namespace resolution (`xml_ReaderNextNode`).
    pub fn next_node(&mut self, val: &mut Option<String>) -> XmlReaderNodeType {
        match &mut self.backend {
            Some(backend) => backend.next_node(val, None),
            None => XmlReaderNodeType::Error,
        }
    }

    /// Advances to the next XML node with namespace resolution (`xml_ReaderNextNodeNS`).
    pub fn next_node_ns(
        &mut self,
        val: &mut Option<String>,
        namespace: &mut Option<String>,
    ) -> XmlReaderNodeType {
        match &mut self.backend {
            Some(backend) => backend.next_node(val, Some(namespace)),
            None => XmlReaderNodeType::Error,
        }
    }

    /// Reads the next attribute on the current start element (`xml_ReaderNextAttr`).
    pub fn next_attr(&mut self, val: &mut Option<String>) -> Option<String> {
        self.backend.as_mut()?.next_attr(val, None)
    }

    /// Reads the next attribute with namespace resolution (`xml_ReaderNextAttrNS`).
    pub fn next_attr_ns(
        &mut self,
        val: &mut Option<String>,
        namespace: &mut Option<String>,
    ) -> Option<String> {
        self.backend.as_mut()?.next_attr(val, Some(namespace))
    }

    /// Enables DTD usage/validation (`xml_ReaderUseDTD`).
    pub fn use_dtd(&mut self) -> i32 {
        match &mut self.backend {
            Some(backend) => backend.use_dtd(),
            None => -1,
        }
    }

    /// Checks whether the current start element is empty (`xml_ReaderIsEmptyElement`).
    ///
    /// Returns `-2` (`XML_READER_IS_EMPTY_UNSUPPORTED`) when the module does not
    /// implement `pf_is_empty`, `1` if empty, `0` if non-empty, or `-1` on error.
    pub fn is_empty_element(&mut self) -> i32 {
        match &mut self.backend {
            Some(backend) => backend.is_empty().unwrap_or(XML_READER_IS_EMPTY_UNSUPPORTED),
            None => -1,
        }
    }

    /// Deletes this XML reader (`xml_ReaderDelete`), invoking `module_unneed`.
    pub fn delete(mut self) {
        self.unneed();
    }

    fn unneed(&mut self) {
        if let Some(mut backend) = self.backend.take() {
            backend.close();
        }
    }
}

impl Drop for XmlReader {
    fn drop(&mut self) {
        self.unneed();
    }
}

// -----------------------------------------------------------------------------
// Upstream C-style wrapper functions (`src/misc/xml.c` & `include/vlc_xml.h`)
// -----------------------------------------------------------------------------

/// Creates an instance of an XML parser (`xml_Create`).
pub fn xml_create(registry: &mut XmlModuleRegistry) -> VlcResult<Xml> {
    Xml::create(registry)
}

/// Deletes an instance of [`Xml`] (`xml_Delete`).
pub fn xml_delete(xml: Xml) {
    xml.delete();
}

/// Loads an XML catalog (`xml_CatalogLoad`).
pub fn xml_catalog_load(xml: &mut Xml, catalog: &str) {
    xml.catalog_load(catalog);
}

/// Adds an entry to the XML catalog (`xml_CatalogAdd`).
pub fn xml_catalog_add(xml: &mut Xml, entry_type: &str, orig: &str, value: &str) {
    xml.catalog_add(entry_type, orig, value);
}

/// Creates an XML reader for `stream` (`xml_ReaderCreate`).
pub fn xml_reader_create(registry: &mut XmlModuleRegistry, stream: Vec<u8>) -> VlcResult<XmlReader> {
    XmlReader::create(registry, stream)
}

/// Deletes an XML reader (`xml_ReaderDelete`).
pub fn xml_reader_delete(reader: XmlReader) {
    reader.delete();
}

/// Advances to the next XML node (`xml_ReaderNextNode`).
pub fn xml_reader_next_node(reader: &mut XmlReader, val: &mut Option<String>) -> XmlReaderNodeType {
    reader.next_node(val)
}

/// Advances to the next XML node with namespace output (`xml_ReaderNextNodeNS`).
pub fn xml_reader_next_node_ns(
    reader: &mut XmlReader,
    val: &mut Option<String>,
    namespace: &mut Option<String>,
) -> XmlReaderNodeType {
    reader.next_node_ns(val, namespace)
}

/// Reads the next attribute on the current element (`xml_ReaderNextAttr`).
pub fn xml_reader_next_attr(reader: &mut XmlReader, val: &mut Option<String>) -> Option<String> {
    reader.next_attr(val)
}

/// Reads the next attribute with namespace output (`xml_ReaderNextAttrNS`).
pub fn xml_reader_next_attr_ns(
    reader: &mut XmlReader,
    val: &mut Option<String>,
    namespace: &mut Option<String>,
) -> Option<String> {
    reader.next_attr_ns(val, namespace)
}

/// Enables DTD processing (`xml_ReaderUseDTD`).
pub fn xml_reader_use_dtd(reader: &mut XmlReader) -> i32 {
    reader.use_dtd()
}

/// Queries whether the current element is empty (`xml_ReaderIsEmptyElement`).
pub fn xml_reader_is_empty_element(reader: &mut XmlReader) -> i32 {
    reader.is_empty_element()
}

// -----------------------------------------------------------------------------
// Built-in pure-Rust `"xml"` and `"xml reader"` module implementations
// -----------------------------------------------------------------------------

/// Catalog entry stored by [`XmlCatalogProvider`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlCatalogEntry {
    pub entry_type: String,
    pub orig: String,
    pub value: String,
}

/// Default in-memory `"xml"` module provider implementing catalog registration.
#[derive(Debug, Default, Clone)]
pub struct XmlCatalogProvider {
    pub loaded_catalogs: Vec<String>,
    pub entries: Vec<XmlCatalogEntry>,
    pub closed: bool,
}

impl XmlCatalogProvider {
    /// Creates a new [`XmlCatalogProvider`].
    pub fn new() -> Self {
        Self::default()
    }
}

impl XmlProvider for XmlCatalogProvider {
    fn module_name(&self) -> &str {
        "builtin-xml"
    }

    fn catalog_load(&mut self, catalog: &str) {
        self.loaded_catalogs.push(catalog.to_string());
    }

    fn catalog_add(&mut self, entry_type: &str, orig: &str, value: &str) {
        self.entries.push(XmlCatalogEntry {
            entry_type: entry_type.to_string(),
            orig: orig.to_string(),
            value: value.to_string(),
        });
    }

    fn close(&mut self) {
        self.closed = true;
    }
}

#[derive(Debug, Clone)]
struct ParsedAttr {
    qname: String,
    local_name: String,
    prefix: Option<String>,
    namespace: Option<String>,
    value: String,
}

#[derive(Debug, Clone)]
struct PendingNode {
    node_type: XmlReaderNodeType,
    qname: String,
    local_name: String,
    namespace: Option<String>,
    attrs: VecDeque<ParsedAttr>,
    is_empty: bool,
}

/// Built-in pure-Rust pull-based `"xml reader"` module backend.
#[derive(Debug)]
pub struct BuiltinXmlReader {
    input: String,
    pos: usize,
    current_attrs: VecDeque<ParsedAttr>,
    current_is_empty: bool,
    ns_stack: Vec<HashMap<String, String>>,
    use_dtd_enabled: bool,
    errored: bool,
    closed: bool,
}

impl BuiltinXmlReader {
    /// Creates a pull reader over raw UTF-8 XML bytes.
    pub fn new(stream: Vec<u8>) -> Self {
        match String::from_utf8(stream) {
            Ok(input) => Self {
                input,
                pos: 0,
                current_attrs: VecDeque::new(),
                current_is_empty: false,
                ns_stack: vec![HashMap::new()],
                use_dtd_enabled: false,
                errored: false,
                closed: false,
            },
            Err(_) => Self {
                input: String::new(),
                pos: 0,
                current_attrs: VecDeque::new(),
                current_is_empty: false,
                ns_stack: vec![HashMap::new()],
                use_dtd_enabled: false,
                errored: true,
                closed: false,
            },
        }
    }

    /// Returns whether `use_dtd` has been enabled on this reader.
    pub fn is_dtd_enabled(&self) -> bool {
        self.use_dtd_enabled
    }

    /// Returns whether `close` (`module_unneed`) has been invoked.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    fn resolve_ns(ns_stack: &[HashMap<String, String>], prefix: Option<&str>) -> Option<String> {
        let key = prefix.unwrap_or("");
        for scope in ns_stack.iter().rev() {
            if let Some(uri) = scope.get(key) {
                if uri.is_empty() {
                    return None;
                }
                return Some(uri.clone());
            }
        }
        None
    }

    fn read_next_token(&mut self) -> Option<PendingNode> {
        if self.errored {
            return Some(Self::error_node());
        }

        loop {
            if self.pos >= self.input.len() {
                return None;
            }

            let rest = &self.input[self.pos..];
            if rest.starts_with('<') {
                if rest.starts_with("<!--") {
                    if let Some(end) = rest.find("-->") {
                        self.pos += end + 3;
                        continue;
                    }
                    self.errored = true;
                    return Some(Self::error_node());
                }
                if rest.starts_with("<?") {
                    if let Some(end) = rest.find("?>") {
                        self.pos += end + 2;
                        continue;
                    }
                    self.errored = true;
                    return Some(Self::error_node());
                }
                if rest.starts_with("<![CDATA[") {
                    if let Some(end) = rest.find("]]>") {
                        let text = rest[9..end].to_string();
                        self.pos += end + 3;
                        return Some(PendingNode {
                            node_type: XmlReaderNodeType::Text,
                            qname: text.clone(),
                            local_name: text,
                            namespace: None,
                            attrs: VecDeque::new(),
                            is_empty: false,
                        });
                    }
                    self.errored = true;
                    return Some(Self::error_node());
                }
                if rest.starts_with("<!") {
                    if let Some(end) = rest.find('>') {
                        self.pos += end + 1;
                        continue;
                    }
                    self.errored = true;
                    return Some(Self::error_node());
                }

                let Some(tag_end) = Self::find_tag_close(rest) else {
                    self.errored = true;
                    return Some(Self::error_node());
                };
                let inner = &rest[1..tag_end];
                self.pos += tag_end + 1;
                return Some(Self::parse_tag(&mut self.ns_stack, &mut self.errored, inner));
            }

            let next_lt = rest.find('<').unwrap_or(rest.len());
            let raw_text = &rest[..next_lt];
            self.pos += next_lt;
            let decoded = Self::unescape_xml(raw_text);
            return Some(PendingNode {
                node_type: XmlReaderNodeType::Text,
                qname: decoded.clone(),
                local_name: decoded,
                namespace: None,
                attrs: VecDeque::new(),
                is_empty: false,
            });
        }
    }

    fn error_node() -> PendingNode {
        PendingNode {
            node_type: XmlReaderNodeType::Error,
            qname: String::new(),
            local_name: String::new(),
            namespace: None,
            attrs: VecDeque::new(),
            is_empty: false,
        }
    }

    fn find_tag_close(s: &str) -> Option<usize> {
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

    fn parse_tag(
        ns_stack: &mut Vec<HashMap<String, String>>,
        errored: &mut bool,
        raw: &str,
    ) -> PendingNode {
        let trimmed = raw.trim();
        if let Some(closing) = trimmed.strip_prefix('/') {
            let qname = closing.trim();
            if qname.is_empty() {
                *errored = true;
                return Self::error_node();
            }
            let (prefix, local_name) = Self::split_qname(qname);
            let namespace = Self::resolve_ns(ns_stack, prefix);
            if ns_stack.len() > 1 {
                ns_stack.pop();
            }
            return PendingNode {
                node_type: XmlReaderNodeType::EndElem,
                qname: qname.to_string(),
                local_name: local_name.to_string(),
                namespace,
                attrs: VecDeque::new(),
                is_empty: false,
            };
        }

        let (body, is_empty) = if let Some(stripped) = trimmed.strip_suffix('/') {
            (stripped.trim_end(), true)
        } else {
            (trimmed, false)
        };

        let mut idx = 0usize;
        let bytes = body.as_bytes();
        while idx < bytes.len() && !bytes[idx].is_ascii_whitespace() {
            idx += 1;
        }
        let qname = &body[..idx];
        if qname.is_empty() {
            *errored = true;
            return Self::error_node();
        }

        let Ok(raw_attrs) = Self::parse_attributes(&body[idx..]) else {
            *errored = true;
            return Self::error_node();
        };

        let mut scope = HashMap::new();
        for attr in &raw_attrs {
            if attr.qname == "xmlns" {
                scope.insert(String::new(), attr.value.clone());
            } else if let Some(prefix) = attr.qname.strip_prefix("xmlns:") {
                scope.insert(prefix.to_string(), attr.value.clone());
            }
        }
        ns_stack.push(scope);

        let (elem_prefix, elem_local) = Self::split_qname(qname);
        let elem_ns = Self::resolve_ns(ns_stack, elem_prefix);

        let mut attrs = VecDeque::new();
        for attr in raw_attrs {
            if attr.qname == "xmlns" || attr.qname.starts_with("xmlns:") {
                continue;
            }
            let attr_ns = attr
                .prefix
                .as_deref()
                .and_then(|p| Self::resolve_ns(ns_stack, Some(p)));
            attrs.push_back(ParsedAttr {
                qname: attr.qname,
                local_name: attr.local_name,
                prefix: attr.prefix,
                namespace: attr_ns,
                value: attr.value,
            });
        }

        if is_empty && ns_stack.len() > 1 {
            ns_stack.pop();
        }

        PendingNode {
            node_type: XmlReaderNodeType::StartElem,
            qname: qname.to_string(),
            local_name: elem_local.to_string(),
            namespace: elem_ns,
            attrs,
            is_empty,
        }
    }

    fn parse_attributes(mut rest: &str) -> Result<Vec<ParsedAttr>, ()> {
        let mut attrs = Vec::new();
        loop {
            rest = rest.trim_start();
            if rest.is_empty() {
                break;
            }
            let Some(eq_pos) = rest.find('=') else {
                return Err(());
            };
            let qname = rest[..eq_pos].trim();
            if qname.is_empty() || qname.contains(char::is_whitespace) {
                return Err(());
            }
            rest = rest[eq_pos + 1..].trim_start();
            let quote = rest.chars().next().ok_or(())?;
            if quote != '"' && quote != '\'' {
                return Err(());
            }
            rest = &rest[quote.len_utf8()..];
            let end_quote = rest.find(quote).ok_or(())?;
            let raw_val = &rest[..end_quote];
            rest = &rest[end_quote + quote.len_utf8()..];

            let (prefix, local_name) = Self::split_qname(qname);
            attrs.push(ParsedAttr {
                qname: qname.to_string(),
                local_name: local_name.to_string(),
                prefix: prefix.map(str::to_string),
                namespace: None,
                value: Self::unescape_xml(raw_val),
            });
        }
        Ok(attrs)
    }

    fn split_qname(qname: &str) -> (Option<&str>, &str) {
        match qname.split_once(':') {
            Some((prefix, local)) => (Some(prefix), local),
            None => (None, qname),
        }
    }

    fn unescape_xml(s: &str) -> String {
        if !s.contains('&') {
            return s.to_string();
        }
        let mut out = String::with_capacity(s.len());
        let mut rest = s;
        while let Some(amp) = rest.find('&') {
            out.push_str(&rest[..amp]);
            let after_amp = &rest[amp + 1..];
            if let Some(semi) = after_amp.find(';') {
                let entity = &after_amp[..semi];
                match entity {
                    "lt" => out.push('<'),
                    "gt" => out.push('>'),
                    "amp" => out.push('&'),
                    "quot" => out.push('"'),
                    "apos" => out.push('\''),
                    _ => {
                        out.push('&');
                        out.push_str(entity);
                        out.push(';');
                    }
                }
                rest = &after_amp[semi + 1..];
            } else {
                out.push('&');
                rest = after_amp;
            }
        }
        out.push_str(rest);
        out
    }
}

impl XmlReaderBackend for BuiltinXmlReader {
    fn module_name(&self) -> &str {
        "builtin-xml-reader"
    }

    fn next_node(
        &mut self,
        value: &mut Option<String>,
        namespace: Option<&mut Option<String>>,
    ) -> XmlReaderNodeType {
        self.current_attrs.clear();
        self.current_is_empty = false;

        match self.read_next_token() {
            None => {
                *value = None;
                if let Some(ns) = namespace {
                    *ns = None;
                }
                XmlReaderNodeType::None
            }
            Some(node) => {
                if node.node_type == XmlReaderNodeType::Error {
                    *value = None;
                    if let Some(ns) = namespace {
                        *ns = None;
                    }
                    return XmlReaderNodeType::Error;
                }

                if node.node_type == XmlReaderNodeType::StartElem {
                    self.current_attrs = node.attrs;
                    self.current_is_empty = node.is_empty;
                }

                if let Some(ns) = namespace {
                    *ns = node.namespace;
                    *value = Some(node.local_name);
                } else {
                    *value = Some(node.qname);
                }
                node.node_type
            }
        }
    }

    fn next_attr(
        &mut self,
        value: &mut Option<String>,
        namespace: Option<&mut Option<String>>,
    ) -> Option<String> {
        let attr = self.current_attrs.pop_front()?;
        *value = Some(attr.value);
        if let Some(ns) = namespace {
            *ns = attr.namespace;
            Some(attr.local_name)
        } else {
            Some(attr.qname)
        }
    }

    fn use_dtd(&mut self) -> i32 {
        self.use_dtd_enabled = true;
        0
    }

    fn is_empty(&mut self) -> Option<i32> {
        Some(if self.current_is_empty { 1 } else { 0 })
    }

    fn close(&mut self) {
        self.closed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct TrackingReaderNoEmpty {
        closed: Arc<Mutex<bool>>,
    }

    impl XmlReaderBackend for TrackingReaderNoEmpty {
        fn module_name(&self) -> &str {
            "no-empty-reader"
        }

        fn next_node(
            &mut self,
            value: &mut Option<String>,
            namespace: Option<&mut Option<String>>,
        ) -> XmlReaderNodeType {
            *value = None;
            if let Some(ns) = namespace {
                *ns = None;
            }
            XmlReaderNodeType::None
        }

        fn next_attr(
            &mut self,
            value: &mut Option<String>,
            _namespace: Option<&mut Option<String>>,
        ) -> Option<String> {
            *value = None;
            None
        }

        fn use_dtd(&mut self) -> i32 {
            -1
        }

        fn is_empty(&mut self) -> Option<i32> {
            None
        }

        fn close(&mut self) {
            if let Ok(mut guard) = self.closed.lock() {
                *guard = true;
            }
        }
    }

    #[test]
    fn create_fails_cleanly_when_no_module_registered() {
        let mut reg = XmlModuleRegistry::new();

        let xml_err = xml_create(&mut reg).unwrap_err();
        assert_eq!(xml_err, VlcError::NotFound(ERR_XML_PROVIDER_NOT_FOUND.to_string()));

        let reader_err = xml_reader_create(&mut reg, b"<root/>".to_vec()).unwrap_err();
        assert_eq!(reader_err, VlcError::NotFound(ERR_XML_READER_NOT_FOUND.to_string()));

        assert_eq!(
            reg.error_log(),
            &[
                ERR_XML_PROVIDER_NOT_FOUND.to_string(),
                ERR_XML_READER_NOT_FOUND.to_string(),
            ]
        );
    }

    #[test]
    fn xml_catalog_lifecycle_and_unneed() {
        let mut reg = XmlModuleRegistry::with_defaults();
        let mut xml = xml_create(&mut reg).expect("default xml provider");
        assert_eq!(xml.object_name(), XML_OBJECT_NAME);
        assert_eq!(xml.module_name(), Some("builtin-xml"));

        xml_catalog_load(&mut xml, "/etc/xml/catalog");
        xml_catalog_add(&mut xml, "rewriteURI", "http://example.com/", "file:///local/");
        xml_delete(xml);
    }

    #[test]
    fn reader_parses_nodes_attributes_namespaces_and_empty_element() {
        let xml_doc = br#"<?xml version="1.0"?><p:root xmlns:p="urn:vlc" id="42"><item flag='on'/>hello &amp; world</p:root>"#;
        let mut reg = XmlModuleRegistry::with_defaults();
        let mut reader = xml_reader_create(&mut reg, xml_doc.to_vec()).expect("reader");
        assert_eq!(reader.object_name(), XML_READER_OBJECT_NAME);
        assert_eq!(xml_reader_use_dtd(&mut reader), 0);

        let mut val = None;
        let mut ns = None;

        assert_eq!(
            xml_reader_next_node_ns(&mut reader, &mut val, &mut ns),
            XmlReaderNodeType::StartElem
        );
        assert_eq!(val.as_deref(), Some("root"));
        assert_eq!(ns.as_deref(), Some("urn:vlc"));
        assert_eq!(xml_reader_is_empty_element(&mut reader), 0);

        let mut attr_val = None;
        assert_eq!(xml_reader_next_attr(&mut reader, &mut attr_val).as_deref(), Some("id"));
        assert_eq!(attr_val.as_deref(), Some("42"));
        assert_eq!(xml_reader_next_attr(&mut reader, &mut attr_val), None);

        assert_eq!(
            xml_reader_next_node(&mut reader, &mut val),
            XmlReaderNodeType::StartElem
        );
        assert_eq!(val.as_deref(), Some("item"));
        assert_eq!(xml_reader_is_empty_element(&mut reader), 1);
        assert_eq!(xml_reader_next_attr(&mut reader, &mut attr_val).as_deref(), Some("flag"));
        assert_eq!(attr_val.as_deref(), Some("on"));

        assert_eq!(
            xml_reader_next_node(&mut reader, &mut val),
            XmlReaderNodeType::Text
        );
        assert_eq!(val.as_deref(), Some("hello & world"));

        assert_eq!(
            xml_reader_next_node_ns(&mut reader, &mut val, &mut ns),
            XmlReaderNodeType::EndElem
        );
        assert_eq!(val.as_deref(), Some("root"));
        assert_eq!(ns.as_deref(), Some("urn:vlc"));

        assert_eq!(
            xml_reader_next_node(&mut reader, &mut val),
            XmlReaderNodeType::None
        );
        xml_reader_delete(reader);
    }

    #[test]
    fn reader_is_empty_unsupported_returns_minus_two_and_delete_closes() {
        let closed = Arc::new(Mutex::new(false));
        let closed_clone = Arc::clone(&closed);

        let mut reg = XmlModuleRegistry::new();
        reg.register_xml_reader_provider(
            "no-empty-reader",
            Box::new(move |_| {
                Ok(Box::new(TrackingReaderNoEmpty {
                    closed: Arc::clone(&closed_clone),
                }))
            }),
        );

        let mut reader = xml_reader_create(&mut reg, Vec::new()).expect("custom reader");
        assert_eq!(
            xml_reader_is_empty_element(&mut reader),
            XML_READER_IS_EMPTY_UNSUPPORTED
        );
        assert_eq!(xml_reader_use_dtd(&mut reader), -1);
        assert_eq!(XmlReaderNodeType::from_raw(XML_READER_STARTELEM), XmlReaderNodeType::StartElem);
        assert_eq!(XmlReaderNodeType::Text.to_raw(), XML_READER_TEXT);

        xml_reader_delete(reader);
        assert!(*closed.lock().expect("lock"));
    }
}
