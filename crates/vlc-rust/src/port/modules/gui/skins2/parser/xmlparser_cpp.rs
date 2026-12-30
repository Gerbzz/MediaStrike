//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/parser/xmlparser.cpp`
//! (and its header contract in `modules/gui/skins2/parser/xmlparser.hpp`).
//!
//! Original upstream provenance:
//! - File: `modules/gui/skins2/parser/xmlparser.cpp`
//! - Copyright (C) 2004 the VideoLAN team
//! - Author: Cyril Deguet <asmax@via.ecp.fr>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!   (compatible with MediaStrike's VLC port workspace licensing).
//!
//! This module provides:
//! - [`SKINS_DTD_VERSION`] and [`SKINS_DTD_PUBLIC_ID`]
//! - [`XmlCatalog`] / [`XmlCatalogEntry`] mirroring `xml_CatalogLoad` / `xml_CatalogAdd`
//! - [`OsFactoryConfig`] mirroring the `OSFactory` resource path & separator lookup
//! - [`XmlReader`] / [`XmlNode`] streaming pure-Rust XML reader (`xml_ReaderNextNode` /
//!   `xml_ReaderNextAttr` semantics, including self-closing tag `EndElem` synthesis)
//! - [`XmlParser`] and [`XmlParserHandler`] mirroring `XMLParser::LoadCatalog()` and
//!   `XMLParser::parse()`.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::prelude::*;

/// Current VLC Skins2 DTD version (`SKINS_DTD_VERSION`).
pub const SKINS_DTD_VERSION: &str = "2.0";

/// Public identifier registered for the Skins2 DTD in the XML catalog.
pub const SKINS_DTD_PUBLIC_ID: &str = "-//VideoLAN//DTD VLC Skins V2.0//EN";

/// Filename searched in resource paths for the XML catalog.
pub const SKIN_CATALOG_FILENAME: &str = "skin.catalog";

/// Filename searched in resource paths for the Skins2 DTD.
pub const SKIN_DTD_FILENAME: &str = "skin.dtd";

/// XML reader node types matching `vlc_xml.h` constants.
pub const XML_READER_ERROR: i32 = -1;
pub const XML_READER_NONE: i32 = 0;
pub const XML_READER_STARTELEM: i32 = 1;
pub const XML_READER_ENDELEM: i32 = 2;
pub const XML_READER_TEXT: i32 = 3;

/// Ordered attribute map matching C++ `XMLParser::AttrList_t`
/// (`std::map<const char*, const char*, ltstr>`).
pub type AttrList = BTreeMap<String, String>;

/// Severity of a diagnostic message emitted by [`XmlParser`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DiagnosticLevel {
    Debug,
    Error,
}

/// Diagnostic log entry replacing `msg_Dbg` / `msg_Err`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ParserDiagnostic {
    pub level: DiagnosticLevel,
    pub message: String,
}

/// Single entry registered via `xml_CatalogAdd`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XmlCatalogEntry {
    pub kind: String,
    pub orig: String,
    pub value: String,
}

/// Minimal XML catalog state mirroring `xml_CatalogLoad` and `xml_CatalogAdd`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct XmlCatalog {
    /// Paths passed to `xml_CatalogLoad` (`None` represents the default catalog).
    pub loaded_catalogs: Vec<Option<String>>,
    /// Entries added via `xml_CatalogAdd`.
    pub entries: Vec<XmlCatalogEntry>,
}

impl XmlCatalog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `xml_CatalogLoad(m_pXML, path)`.
    pub fn load(&mut self, path: Option<&str>) {
        self.loaded_catalogs.push(path.map(str::to_owned));
    }

    /// Mirrors `xml_CatalogAdd(m_pXML, psz_arg1, psz_arg2, psz_value)`.
    pub fn add(&mut self, kind: &str, orig: &str, value: &str) {
        self.entries.push(XmlCatalogEntry {
            kind: kind.to_owned(),
            orig: orig.to_owned(),
            value: value.to_owned(),
        });
    }

    /// Resolves a public or system identifier if present in the catalog.
    pub fn resolve(&self, kind: &str, orig: &str) -> Option<&str> {
        self.entries
            .iter()
            .rfind(|entry| entry.kind == kind && entry.orig == orig)
            .map(|entry| entry.value.as_str())
    }
}

/// Subset of `OSFactory` needed by `XMLParser::LoadCatalog()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OsFactoryConfig {
    pub resource_paths: Vec<String>,
    pub dir_separator: String,
}

impl Default for OsFactoryConfig {
    fn default() -> Self {
        Self {
            resource_paths: Vec::new(),
            dir_separator: std::path::MAIN_SEPARATOR_STR.to_owned(),
        }
    }
}

impl OsFactoryConfig {
    pub fn new(resource_paths: Vec<String>, dir_separator: impl Into<String>) -> Self {
        Self {
            resource_paths,
            dir_separator: dir_separator.into(),
        }
    }
}

/// Parsed node returned by [`XmlReader::next_node`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum XmlNode {
    Eof,
    StartElem { name: String, attrs: AttrList },
    EndElem { name: String },
    Text(String),
}

impl XmlNode {
    /// Returns the `vlc_xml.h` numeric node type constant.
    pub fn node_type(&self) -> i32 {
        match self {
            Self::Eof => XML_READER_NONE,
            Self::StartElem { .. } => XML_READER_STARTELEM,
            Self::EndElem { .. } => XML_READER_ENDELEM,
            Self::Text(_) => XML_READER_TEXT,
        }
    }
}

/// Streaming pure-Rust XML reader providing `xml_ReaderNextNode` /
/// `xml_ReaderNextAttr` semantics with strict tag-matching validation.
#[derive(Debug, Clone)]
pub struct XmlReader {
    input: String,
    pos: usize,
    use_dtd: bool,
    open_stack: Vec<String>,
    pending_end_elem: Option<String>,
}

impl XmlReader {
    /// Creates a new reader over UTF-8 XML text, stripping an optional UTF-8 BOM.
    pub fn new(input: impl Into<String>) -> Self {
        let raw = input.into();
        let pos = if raw.starts_with('\u{FEFF}') {
            '\u{FEFF}'.len_utf8()
        } else {
            0
        };
        Self {
            input: raw,
            pos,
            use_dtd: false,
            open_stack: Vec::new(),
            pending_end_elem: None,
        }
    }

    /// Mirrors `xml_ReaderUseDTD(m_pReader)`.
    pub fn use_dtd(&mut self, enable: bool) {
        self.use_dtd = enable;
    }

    pub fn is_dtd_enabled(&self) -> bool {
        self.use_dtd
    }

    /// Reads the next XML node from the stream.
    ///
    /// Self-closing tags (`<tag .../>`) emit [`XmlNode::StartElem`] first and
    /// [`XmlNode::EndElem`] on the subsequent call, matching VLC's libxml2
    /// reader wrapper.
    pub fn next_node(&mut self) -> VlcResult<XmlNode> {
        if let Some(name) = self.pending_end_elem.take() {
            return Ok(XmlNode::EndElem { name });
        }

        loop {
            if self.pos >= self.input.len() {
                if let Some(unclosed) = self.open_stack.last() {
                    return Err(VlcError::InvalidArg(format!(
                        "unclosed XML element <{unclosed}>"
                    )));
                }
                return Ok(XmlNode::Eof);
            }

            let rest = &self.input[self.pos..];
            if !rest.starts_with('<') {
                let len = rest.find('<').unwrap_or(rest.len());
                let raw_text = &rest[..len];
                self.pos += len;
                if self.open_stack.is_empty() {
                    if raw_text.trim().is_empty() {
                        continue;
                    }
                    return Err(VlcError::InvalidArg(
                        "unexpected character data outside root element".to_owned(),
                    ));
                }
                let text = unescape_xml(raw_text)?;
                return Ok(XmlNode::Text(text));
            }

            if rest.starts_with("<!--") {
                self.pos += 4;
                let after = &self.input[self.pos..];
                let end = after.find("-->").ok_or_else(|| {
                    VlcError::InvalidArg("unterminated XML comment".to_owned())
                })?;
                self.pos += end + 3;
                continue;
            }

            if rest.starts_with("<![CDATA[") {
                self.pos += 9;
                let after = &self.input[self.pos..];
                let end = after.find("]]>").ok_or_else(|| {
                    VlcError::InvalidArg("unterminated CDATA section".to_owned())
                })?;
                let cdata = after[..end].to_owned();
                self.pos += end + 3;
                if self.open_stack.is_empty() {
                    return Err(VlcError::InvalidArg(
                        "CDATA section outside root element".to_owned(),
                    ));
                }
                return Ok(XmlNode::Text(cdata));
            }

            if rest.starts_with("<?") {
                self.pos += 2;
                let after = &self.input[self.pos..];
                let end = after.find("?>").ok_or_else(|| {
                    VlcError::InvalidArg("unterminated processing instruction".to_owned())
                })?;
                self.pos += end + 2;
                continue;
            }

            if rest.starts_with("<!") {
                self.skip_declaration()?;
                continue;
            }

            if rest.starts_with("</") {
                self.pos += 2;
                let name = self.read_name()?;
                self.skip_ws();
                if !self.consume_char('>') {
                    return Err(VlcError::InvalidArg(format!(
                        "expected '>' closing </{name}>"
                    )));
                }
                match self.open_stack.pop() {
                    Some(expected) if expected == name => {
                        return Ok(XmlNode::EndElem { name });
                    }
                    Some(expected) => {
                        return Err(VlcError::InvalidArg(format!(
                            "mismatched closing tag </{name}>, expected </{expected}>"
                        )));
                    }
                    None => {
                        return Err(VlcError::InvalidArg(format!(
                            "unexpected closing tag </{name}>"
                        )));
                    }
                }
            }

            // Start element `<name ...>` or `<name .../>`.
            self.pos += 1;
            let name = self.read_name()?;
            let mut attrs = AttrList::new();
            let self_closing;

            loop {
                let before_ws = self.pos;
                self.skip_ws();
                let had_ws = self.pos > before_ws;

                let tail = &self.input[self.pos..];
                if tail.starts_with("/>") {
                    self.pos += 2;
                    self_closing = true;
                    break;
                }
                if tail.starts_with('>') {
                    self.pos += 1;
                    self_closing = false;
                    break;
                }
                if tail.is_empty() {
                    return Err(VlcError::InvalidArg(format!(
                        "unterminated start tag <{name}>"
                    )));
                }
                if !attrs.is_empty() && !had_ws {
                    return Err(VlcError::InvalidArg(format!(
                        "missing whitespace between attributes in <{name}>"
                    )));
                }

                let attr_name = self.read_name()?;
                self.skip_ws();
                if !self.consume_char('=') {
                    return Err(VlcError::InvalidArg(format!(
                        "expected '=' after attribute '{attr_name}' in <{name}>"
                    )));
                }
                self.skip_ws();
                let attr_val = self.read_quoted_attr(&attr_name)?;
                attrs.insert(attr_name, attr_val);
            }

            if self_closing {
                self.pending_end_elem = Some(name.clone());
            } else {
                self.open_stack.push(name.clone());
            }
            return Ok(XmlNode::StartElem { name, attrs });
        }
    }

    fn skip_ws(&mut self) {
        let rest = &self.input[self.pos..];
        let ws_len = rest
            .char_indices()
            .take_while(|&(_, ch)| is_xml_whitespace(ch))
            .map(|(idx, ch)| idx + ch.len_utf8())
            .last()
            .unwrap_or(0);
        self.pos += ws_len;
    }

    fn consume_char(&mut self, expected: char) -> bool {
        if self.input[self.pos..].starts_with(expected) {
            self.pos += expected.len_utf8();
            true
        } else {
            false
        }
    }

    fn read_name(&mut self) -> VlcResult<String> {
        let rest = &self.input[self.pos..];
        let mut end = 0;
        for (idx, ch) in rest.char_indices() {
            if idx == 0 {
                if !is_xml_name_start(ch) {
                    return Err(VlcError::InvalidArg(format!(
                        "invalid XML name start character '{ch}'"
                    )));
                }
            } else if !is_xml_name_char(ch) {
                break;
            }
            end = idx + ch.len_utf8();
        }
        if end == 0 {
            return Err(VlcError::InvalidArg("expected XML identifier".to_owned()));
        }
        let name = rest[..end].to_owned();
        self.pos += end;
        Ok(name)
    }

    fn read_quoted_attr(&mut self, attr_name: &str) -> VlcResult<String> {
        let quote = if self.consume_char('"') {
            '"'
        } else if self.consume_char('\'') {
            '\''
        } else {
            return Err(VlcError::InvalidArg(format!(
                "expected quote for attribute '{attr_name}'"
            )));
        };

        let rest = &self.input[self.pos..];
        let end = rest.find(quote).ok_or_else(|| {
            VlcError::InvalidArg(format!("unterminated attribute '{attr_name}'"))
        })?;
        let raw_val = &rest[..end];
        if raw_val.contains('<') {
            return Err(VlcError::InvalidArg(format!(
                "unexpected '<' in attribute '{attr_name}'"
            )));
        }
        self.pos += end + quote.len_utf8();
        unescape_xml(raw_val)
    }

    fn skip_declaration(&mut self) -> VlcResult<()> {
        // Advance past `<!` and skip until matching `>`, honoring quotes and `[ ... ]`.
        self.pos += 2;
        let mut bracket_depth: usize = 0;
        let mut quote: Option<char> = None;

        while self.pos < self.input.len() {
            let rest = &self.input[self.pos..];
            let ch = rest.chars().next().ok_or(VlcError::Eof)?;
            self.pos += ch.len_utf8();

            if let Some(q) = quote {
                if ch == q {
                    quote = None;
                }
                continue;
            }

            match ch {
                '"' | '\'' => quote = Some(ch),
                '[' => bracket_depth += 1,
                ']' => bracket_depth = bracket_depth.saturating_sub(1),
                '>' if bracket_depth == 0 => return Ok(()),
                _ => {}
            }
        }

        Err(VlcError::InvalidArg(
            "unterminated XML declaration".to_owned(),
        ))
    }
}

/// Callback interface mirroring `XMLParser::handleBeginElement` and
/// `XMLParser::handleEndElement` in `xmlparser.hpp`.
pub trait XmlParserHandler {
    /// Called on `XML_READER_STARTELEM`. Implementations may set `*errors = true`
    /// to abort parsing with a validation failure.
    fn handle_begin_element(&mut self, name: &str, attrs: &AttrList, errors: &mut bool) {
        let _ = (name, attrs, errors);
    }

    /// Called on `XML_READER_ENDELEM`. Implementations may set `*errors = true`
    /// to abort parsing with a validation failure.
    fn handle_end_element(&mut self, name: &str, errors: &mut bool) {
        let _ = (name, errors);
    }
}

/// Pure-Rust port of `XMLParser` (`modules/gui/skins2/parser/xmlparser.cpp`).
#[derive(Debug, Clone)]
pub struct XmlParser {
    /// Validation error flag (`m_errors`).
    pub errors: bool,
    catalog: XmlCatalog,
    reader: Option<XmlReader>,
    diagnostics: Vec<ParserDiagnostic>,
    resolved_uri: Option<String>,
}

impl XmlParser {
    /// Mirrors `XMLParser::XMLParser( intf_thread_t *pIntf, const std::string &rFileName )`,
    /// loading the XML catalog/DTD and opening `file_name` from disk.
    pub fn from_file(file_name: &str, os_factory: &OsFactoryConfig) -> Self {
        let mut parser = Self {
            errors: false,
            catalog: XmlCatalog::new(),
            reader: None,
            diagnostics: Vec::new(),
            resolved_uri: None,
        };

        parser.load_catalog(os_factory);

        let uri = vlc_path_to_uri(file_name);
        parser.resolved_uri = Some(uri);

        match fs::read_to_string(file_name) {
            Ok(contents) => {
                let mut reader = XmlReader::new(contents);
                reader.use_dtd(true);
                parser.reader = Some(reader);
            }
            Err(_) => {
                parser.log_err(format!("failed to open {file_name} for reading"));
            }
        }

        parser
    }

    /// Creates an [`XmlParser`] over an in-memory XML payload while still running
    /// catalog/DTD discovery via `load_catalog_with`.
    pub fn from_str_with_probe(
        xml_content: impl Into<String>,
        os_factory: &OsFactoryConfig,
        file_exists: impl Fn(&str) -> bool,
    ) -> Self {
        let mut parser = Self {
            errors: false,
            catalog: XmlCatalog::new(),
            reader: None,
            diagnostics: Vec::new(),
            resolved_uri: None,
        };

        parser.load_catalog_with(os_factory, file_exists);
        let mut reader = XmlReader::new(xml_content);
        reader.use_dtd(true);
        parser.reader = Some(reader);
        parser
    }

    /// Mirrors `XMLParser::LoadCatalog()` using `std::path::Path::exists`
    /// in place of `vlc_stat`.
    pub fn load_catalog(&mut self, os_factory: &OsFactoryConfig) {
        self.load_catalog_with(os_factory, |p| Path::new(p).exists());
    }

    /// Deterministic testable core of `XMLParser::LoadCatalog()`.
    pub fn load_catalog_with(
        &mut self,
        os_factory: &OsFactoryConfig,
        file_exists: impl Fn(&str) -> bool,
    ) {
        let mut found_catalog = false;
        for dir in &os_factory.resource_paths {
            let catalog_path = format!("{dir}{}{SKIN_CATALOG_FILENAME}", os_factory.dir_separator);
            if file_exists(&catalog_path) {
                self.log_dbg(format!("Using catalog {catalog_path}"));
                self.catalog.load(Some(&catalog_path));
                found_catalog = true;
                break;
            }
        }
        if !found_catalog {
            // Try the default catalog
            self.catalog.load(None);
        }

        let mut found_dtd = false;
        for dir in &os_factory.resource_paths {
            let path = format!("{dir}{}{SKIN_DTD_FILENAME}", os_factory.dir_separator);
            if file_exists(&path) {
                self.log_dbg(format!("using DTD {path}"));
                self.catalog.add("public", SKINS_DTD_PUBLIC_ID, &path);
                found_dtd = true;
                break;
            }
        }
        if !found_dtd {
            self.log_err("cannot find the skins DTD");
        }
    }

    /// Parses the XML stream, returning `true` on success (mirrors `XMLParser::parse()`).
    pub fn parse(&mut self, handler: &mut dyn XmlParserHandler) -> bool {
        if self.reader.is_none() {
            return false;
        }

        self.errors = false;

        loop {
            let next = match self.reader.as_mut() {
                Some(reader) => reader.next_node(),
                None => return false,
            };

            match next {
                Ok(XmlNode::Eof) => break,
                Ok(node) => {
                    if self.errors {
                        return false;
                    }
                    match node {
                        XmlNode::StartElem { name, attrs } => {
                            handler.handle_begin_element(&name, &attrs, &mut self.errors);
                        }
                        XmlNode::EndElem { name } => {
                            handler.handle_end_element(&name, &mut self.errors);
                        }
                        XmlNode::Text(_) | XmlNode::Eof => {}
                    }
                }
                Err(err) => {
                    self.log_err(format!("XML parse error: {err}"));
                    self.errors = true;
                    return false;
                }
            }
        }

        !self.errors
    }

    pub fn has_reader(&self) -> bool {
        self.reader.is_some()
    }

    pub fn catalog(&self) -> &XmlCatalog {
        &self.catalog
    }

    pub fn diagnostics(&self) -> &[ParserDiagnostic] {
        &self.diagnostics
    }

    pub fn resolved_uri(&self) -> Option<&str> {
        self.resolved_uri.as_deref()
    }

    fn log_dbg(&mut self, message: impl Into<String>) {
        self.diagnostics.push(ParserDiagnostic {
            level: DiagnosticLevel::Debug,
            message: message.into(),
        });
    }

    fn log_err(&mut self, message: impl Into<String>) {
        self.diagnostics.push(ParserDiagnostic {
            level: DiagnosticLevel::Error,
            message: message.into(),
        });
    }
}

/// Converts a local filesystem path into a `file://` URI, mirroring `vlc_path2uri(path, NULL)`.
pub fn vlc_path_to_uri(path: &str) -> String {
    if let Some(scheme_end) = path.find("://") {
        let scheme = &path[..scheme_end];
        if !scheme.is_empty()
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
        {
            return path.to_owned();
        }
    }

    let normalized = path.replace('\\', "/");
    let mut uri = String::from("file://");
    let bytes = normalized.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        uri.push('/');
    } else if !normalized.starts_with('/') {
        uri.push('/');
    }

    for &b in normalized.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~' | b':') {
            uri.push(b as char);
        } else {
            uri.push('%');
            uri.push(hex_upper(b >> 4));
            uri.push(hex_upper(b & 0x0f));
        }
    }
    uri
}

fn hex_upper(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => '0',
    }
}

fn is_xml_whitespace(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\r' | '\n')
}

fn is_xml_name_start(ch: char) -> bool {
    ch.is_ascii_alphabetic()
        || ch == '_'
        || ch == ':'
        || (!ch.is_ascii() && ch.is_alphabetic())
}

fn is_xml_name_char(ch: char) -> bool {
    is_xml_name_start(ch) || ch.is_ascii_digit() || matches!(ch, '-' | '.')
}

/// Decodes standard XML predefined entities (`&lt;`, `&gt;`, `&amp;`, `&apos;`, `&quot;`)
/// and numeric character references (`&#...;` / `&#x...;`).
pub fn unescape_xml(input: &str) -> VlcResult<String> {
    if !input.contains('&') {
        return Ok(input.to_owned());
    }

    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];
        let semi_idx = after_amp.find(';').ok_or_else(|| {
            VlcError::InvalidArg("unterminated XML entity reference".to_owned())
        })?;
        let entity = &after_amp[..semi_idx];
        match entity {
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "amp" => out.push('&'),
            "apos" => out.push('\''),
            "quot" => out.push('"'),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                let cp = u32::from_str_radix(&entity[2..], 16).map_err(|_| {
                    VlcError::InvalidArg(format!("invalid hex XML char ref '&{entity};'"))
                })?;
                if cp == 0 {
                    return Err(VlcError::InvalidArg("null XML char ref".to_owned()));
                }
                let ch = char::from_u32(cp).ok_or_else(|| {
                    VlcError::InvalidArg(format!("out-of-range XML char ref '&{entity};'"))
                })?;
                out.push(ch);
            }
            _ if entity.starts_with('#') => {
                let cp = entity[1..].parse::<u32>().map_err(|_| {
                    VlcError::InvalidArg(format!("invalid decimal XML char ref '&{entity};'"))
                })?;
                if cp == 0 {
                    return Err(VlcError::InvalidArg("null XML char ref".to_owned()));
                }
                let ch = char::from_u32(cp).ok_or_else(|| {
                    VlcError::InvalidArg(format!("out-of-range XML char ref '&{entity};'"))
                })?;
                out.push(ch);
            }
            _ => {
                return Err(VlcError::InvalidArg(format!(
                    "unknown XML entity '&{entity};'"
                )));
            }
        }
        rest = &after_amp[semi_idx + 1..];
    }

    out.push_str(rest);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct RecordingHandler {
        events: Vec<String>,
        abort_on_tag: Option<String>,
    }

    impl XmlParserHandler for RecordingHandler {
        fn handle_begin_element(&mut self, name: &str, attrs: &AttrList, errors: &mut bool) {
            let attr_str = attrs
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join(",");
            self.events.push(format!("+{name}[{attr_str}]"));
            if self.abort_on_tag.as_deref() == Some(name) {
                *errors = true;
            }
        }

        fn handle_end_element(&mut self, name: &str, _errors: &mut bool) {
            self.events.push(format!("-{name}"));
        }
    }

    #[test]
    fn test_load_catalog_finds_catalog_and_dtd_with_fallback() {
        let os_cfg = OsFactoryConfig::new(
            vec!["/usr/share/vlc/skins2".into(), "/opt/vlc/skins2".into()],
            "/",
        );
        let mut parser = XmlParser::from_str_with_probe("<Theme/>", &os_cfg, |p| {
            p == "/usr/share/vlc/skins2/skin.catalog" || p == "/opt/vlc/skins2/skin.dtd"
        });

        assert_eq!(
            parser.catalog().loaded_catalogs,
            vec![Some("/usr/share/vlc/skins2/skin.catalog".to_owned())]
        );
        assert_eq!(
            parser.catalog().resolve("public", SKINS_DTD_PUBLIC_ID),
            Some("/opt/vlc/skins2/skin.dtd")
        );
        assert!(parser.diagnostics().iter().all(|d| d.level == DiagnosticLevel::Debug));

        // Missing catalog & DTD should fall back to default catalog and emit DTD error.
        parser = XmlParser::from_str_with_probe("<Theme/>", &os_cfg, |_| false);
        assert_eq!(parser.catalog().loaded_catalogs, vec![None]);
        assert!(parser.catalog().entries.is_empty());
        assert!(parser.diagnostics().iter().any(|d| {
            d.level == DiagnosticLevel::Error && d.message == "cannot find the skins DTD"
        }));
    }

    #[test]
    fn test_parse_skins_xml_elements_attributes_and_entities() {
        let xml = r##"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE Theme PUBLIC "-//VideoLAN//DTD VLC Skins V2.0//EN" "skin.dtd">
<!-- Skins2 theme definition -->
<Theme version="2.0" tooltipdelay="500">
  <Bitmap id="main" file="main.png" alphacolor="#FF00FF"/>
  <Window id="win">
    <Layout width="320" height="240">
      <Button id="play" tooltiptext="Play &amp; Pause &#x2192;"/>
    </Layout>
  </Window>
</Theme>"##;

        let os_cfg = OsFactoryConfig::default();
        let mut parser = XmlParser::from_str_with_probe(xml, &os_cfg, |_| false);
        let mut handler = RecordingHandler::default();

        assert!(parser.parse(&mut handler));
        assert!(!parser.errors);
        assert_eq!(
            handler.events,
            vec![
                "+Theme[tooltipdelay=500,version=2.0]",
                "+Bitmap[alphacolor=#FF00FF,file=main.png,id=main]",
                "-Bitmap",
                "+Window[id=win]",
                "+Layout[height=240,width=320]",
                "+Button[id=play,tooltiptext=Play & Pause \u{2192}]",
                "-Button",
                "-Layout",
                "-Window",
                "-Theme",
            ]
        );
    }

    #[test]
    fn test_parse_aborts_on_handler_error_and_malformed_xml() {
        let xml = "<Theme><Bitmap id=\"bad\"/><Window/></Theme>";
        let os_cfg = OsFactoryConfig::default();
        let mut parser = XmlParser::from_str_with_probe(xml, &os_cfg, |_| false);
        let mut handler = RecordingHandler {
            abort_on_tag: Some("Bitmap".to_owned()),
            ..Default::default()
        };

        assert!(!parser.parse(&mut handler));
        assert!(parser.errors);
        assert_eq!(
            handler.events,
            vec!["+Theme[]", "+Bitmap[id=bad]"]
        );

        let mut bad_parser =
            XmlParser::from_str_with_probe("<Theme><Window></Theme>", &os_cfg, |_| false);
        let mut ok_handler = RecordingHandler::default();
        assert!(!bad_parser.parse(&mut ok_handler));
        assert!(bad_parser.errors);
    }

    #[test]
    fn test_path_to_uri_and_missing_file_behavior() {
        assert_eq!(
            vlc_path_to_uri("C:\\Program Files\\VLC\\skin.xml"),
            "file:///C:/Program%20Files/VLC/skin.xml"
        );
        assert_eq!(
            vlc_path_to_uri("/home/user/skin.xml"),
            "file:///home/user/skin.xml"
        );
        assert_eq!(
            vlc_path_to_uri("https://example.org/skin.xml"),
            "https://example.org/skin.xml"
        );

        let os_cfg = OsFactoryConfig::default();
        let mut parser =
            XmlParser::from_file("/definitely/nonexistent/skins2_test_theme.xml", &os_cfg);
        assert!(!parser.has_reader());
        let mut handler = RecordingHandler::default();
        assert!(!parser.parse(&mut handler));
    }
}
