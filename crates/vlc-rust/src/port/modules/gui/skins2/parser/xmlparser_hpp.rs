//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/parser/xmlparser.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/parser/xmlparser.hpp`
//! - Copyright (C) 2004 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later
//!
//! Provides the skins2 XML parser base abstraction (`XmlParser`), DTD version
//! constant (`SKINS_DTD_VERSION`), lexicographically ordered attribute map
//! (`AttrList` / `LtStr`), catalog/DTD context (`XmlContext`), and a
//! self-contained pull-based XML reader (`XmlReader`).

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// Current skins2 DTD version (`#define SKINS_DTD_VERSION "2.0"`).
pub const SKINS_DTD_VERSION: &str = "2.0";

/// Public identifier prefix registered by `XMLParser::LoadCatalog` for `skin.dtd`.
pub const SKINS_DTD_PUBLIC_PREFIX: &str = "-//VideoLAN//DTD VLC Skins V";

/// Key comparison helper matching `XMLParser::ltstr` (`strcmp(s1, s2) < 0`).
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct LtStr;

impl LtStr {
    /// Returns `true` when `s1` sorts strictly before `s2` in byte order.
    pub fn lt(s1: &str, s2: &str) -> bool {
        s1.as_bytes() < s2.as_bytes()
    }

    /// Compares two strings lexicographically in byte order (`strcmp`).
    pub fn cmp(s1: &str, s2: &str) -> Ordering {
        s1.as_bytes().cmp(s2.as_bytes())
    }
}

/// Attribute list (`XMLParser::AttrList_t`), ordered lexicographically by name.
pub type AttrList = BTreeMap<String, String>;

/// Node event types matching `vlc_xml.h` (`XML_READER_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum XmlNodeType {
    Error = -1,
    None = 0,
    StartElem = 1,
    EndElem = 2,
    Text = 3,
}

/// Entry registered in an [`XmlContext`] catalog (`xml_CatalogAdd`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XmlCatalogEntry {
    pub entry_type: String,
    pub orig: String,
    pub value: String,
}

/// XML parser context mirroring `xml_t` in `vlc_xml.h`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct XmlContext {
    pub catalog_files: Vec<String>,
    pub catalog_entries: Vec<XmlCatalogEntry>,
    pub use_default_catalog: bool,
}

impl XmlContext {
    /// Creates a new XML context (`xml_Create`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Loads an XML catalog file, or marks the default catalog if `None` (`xml_CatalogLoad`).
    pub fn catalog_load(&mut self, catalog_path: Option<&str>) {
        match catalog_path {
            Some(path) => self.catalog_files.push(path.to_string()),
            None => self.use_default_catalog = true,
        }
    }

    /// Adds a catalog mapping entry (`xml_CatalogAdd`).
    pub fn catalog_add(
        &mut self,
        entry_type: impl Into<String>,
        orig: impl Into<String>,
        value: impl Into<String>,
    ) {
        self.catalog_entries.push(XmlCatalogEntry {
            entry_type: entry_type.into(),
            orig: orig.into(),
            value: value.into(),
        });
    }
}

/// Input byte/text stream mirroring `stream_t` for [`XmlReader`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XmlStream {
    pub uri: String,
    pub content: String,
}

impl XmlStream {
    /// Opens and reads a local file path into an [`XmlStream`].
    pub fn from_file(path: &Path) -> VlcResult<Self> {
        let content = fs::read_to_string(path).map_err(|err| VlcError::Io(err.to_string()))?;
        Ok(Self {
            uri: path.to_string_lossy().into_owned(),
            content,
        })
    }

    /// Creates an in-memory [`XmlStream`] from an XML string.
    pub fn from_str(uri: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            content: content.into(),
        }
    }
}

/// Pull-based XML reader mirroring `xml_reader_t` (`vlc_xml.h`).
#[derive(Debug, Clone)]
pub struct XmlReader {
    input: String,
    pos: usize,
    use_dtd: bool,
    open_elements: Vec<String>,
    pending_end: Option<String>,
    current_attrs: Vec<(String, String)>,
    attr_cursor: usize,
    finished: bool,
    errored: bool,
    last_error: Option<VlcError>,
}

impl XmlReader {
    /// Creates a pull-based XML reader over `stream` (`xml_ReaderCreate`).
    pub fn new(stream: &XmlStream) -> Self {
        let pos = if stream.content.starts_with('\u{FEFF}') {
            '\u{FEFF}'.len_utf8()
        } else {
            0
        };
        Self {
            input: stream.content.clone(),
            pos,
            use_dtd: false,
            open_elements: Vec::new(),
            pending_end: None,
            current_attrs: Vec::new(),
            attr_cursor: 0,
            finished: false,
            errored: false,
            last_error: None,
        }
    }

    /// Enables DTD validation mode (`xml_ReaderUseDTD`).
    pub fn use_dtd(&mut self) {
        self.use_dtd = true;
    }

    /// Returns whether DTD mode was enabled on this reader.
    pub fn dtd_enabled(&self) -> bool {
        self.use_dtd
    }

    /// Returns the last parser error encountered, if any.
    pub fn last_error(&self) -> Option<&VlcError> {
        self.last_error.as_ref()
    }

    /// Returns the next attribute `(name, value)` for the current `StartElem` (`xml_ReaderNextAttr`).
    pub fn next_attr(&mut self) -> Option<(&str, &str)> {
        if self.attr_cursor < self.current_attrs.len() {
            let idx = self.attr_cursor;
            self.attr_cursor += 1;
            let (ref k, ref v) = self.current_attrs[idx];
            Some((k.as_str(), v.as_str()))
        } else {
            None
        }
    }

    /// Advances to the next XML node (`xml_ReaderNextNode`).
    pub fn next_node(&mut self) -> (XmlNodeType, Option<String>) {
        if self.errored {
            return (XmlNodeType::Error, None);
        }
        if let Some(tag) = self.pending_end.take() {
            self.current_attrs.clear();
            self.attr_cursor = 0;
            return (XmlNodeType::EndElem, Some(tag));
        }
        if self.finished {
            return (XmlNodeType::None, None);
        }

        loop {
            self.current_attrs.clear();
            self.attr_cursor = 0;

            if self.pos >= self.input.len() {
                self.finished = true;
                if !self.open_elements.is_empty() {
                    return self.fail("unclosed XML element(s) at end of stream");
                }
                return (XmlNodeType::None, None);
            }

            let rest = &self.input[self.pos..];
            if rest.starts_with('<') {
                if rest.starts_with("<!--") {
                    match rest[4..].find("-->") {
                        Some(end_rel) => {
                            self.pos += 4 + end_rel + 3;
                            continue;
                        }
                        None => return self.fail("unterminated XML comment"),
                    }
                }

                if rest.starts_with("<![CDATA[") {
                    match rest[9..].find("]]>") {
                        Some(end_rel) => {
                            let text = rest[9..9 + end_rel].to_string();
                            self.pos += 9 + end_rel + 3;
                            return (XmlNodeType::Text, Some(text));
                        }
                        None => return self.fail("unterminated XML CDATA section"),
                    }
                }

                if rest.starts_with("<?") {
                    match rest[2..].find("?>") {
                        Some(end_rel) => {
                            self.pos += 2 + end_rel + 2;
                            continue;
                        }
                        None => return self.fail("unterminated XML processing instruction"),
                    }
                }

                if rest.starts_with("<!") {
                    if let Err(msg) = self.skip_declaration() {
                        return self.fail(msg);
                    }
                    continue;
                }

                if rest.starts_with("</") {
                    return match self.parse_end_element() {
                        Ok(name) => (XmlNodeType::EndElem, Some(name)),
                        Err(msg) => self.fail(msg),
                    };
                }

                return match self.parse_start_element() {
                    Ok(name) => (XmlNodeType::StartElem, Some(name)),
                    Err(msg) => self.fail(msg),
                };
            }

            let next_lt = rest.find('<').unwrap_or(rest.len());
            let raw_text = &rest[..next_lt];
            self.pos += next_lt;

            if raw_text.trim().is_empty() && self.open_elements.is_empty() {
                continue;
            }

            match decode_xml_entities(raw_text) {
                Ok(decoded) => return (XmlNodeType::Text, Some(decoded)),
                Err(msg) => return self.fail(msg),
            }
        }
    }

    fn fail(&mut self, msg: impl Into<String>) -> (XmlNodeType, Option<String>) {
        self.errored = true;
        self.finished = true;
        self.last_error = Some(VlcError::InvalidArg(msg.into()));
        (XmlNodeType::Error, None)
    }

    fn skip_whitespace(&mut self) {
        let rest = &self.input[self.pos..];
        let mut advance = rest.len();
        for (idx, ch) in rest.char_indices() {
            if !ch.is_ascii_whitespace() {
                advance = idx;
                break;
            }
        }
        self.pos += advance;
    }

    fn skip_declaration(&mut self) -> Result<(), String> {
        let rest = &self.input[self.pos + 2..];
        let mut quote: Option<char> = None;
        let mut bracket_depth: usize = 0;

        for (idx, ch) in rest.char_indices() {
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
                '>' if bracket_depth == 0 => {
                    self.pos += 2 + idx + ch.len_utf8();
                    return Ok(());
                }
                _ => {}
            }
        }
        Err("unterminated XML declaration".to_string())
    }

    fn parse_name(&mut self) -> Result<String, String> {
        let rest = &self.input[self.pos..];
        let mut end = rest.len();
        for (idx, ch) in rest.char_indices() {
            if ch.is_ascii_whitespace()
                || matches!(ch, '>' | '/' | '=' | '<' | '"' | '\'')
            {
                end = idx;
                break;
            }
        }
        if end == 0 {
            return Err("expected XML identifier".to_string());
        }
        let name = rest[..end].to_string();
        self.pos += end;
        Ok(name)
    }

    fn parse_end_element(&mut self) -> Result<String, String> {
        self.pos += 2; // skip "</"
        let name = self.parse_name()?;
        self.skip_whitespace();
        if !self.input[self.pos..].starts_with('>') {
            return Err(format!("expected '>' closing </{name}>"));
        }
        self.pos += 1;

        match self.open_elements.pop() {
            Some(expected) if expected == name => Ok(name),
            Some(expected) => Err(format!(
                "mismatched closing tag </{name}>, expected </{expected}>"
            )),
            None => Err(format!("unexpected closing tag </{name}>")),
        }
    }

    fn parse_start_element(&mut self) -> Result<String, String> {
        self.pos += 1; // skip "<"
        let name = self.parse_name()?;

        loop {
            self.skip_whitespace();
            let rest = &self.input[self.pos..];
            if rest.is_empty() {
                return Err(format!("unterminated start tag <{name}>"));
            }
            if rest.starts_with("/>") {
                self.pos += 2;
                self.pending_end = Some(name.clone());
                return Ok(name);
            }
            if rest.starts_with('>') {
                self.pos += 1;
                self.open_elements.push(name.clone());
                return Ok(name);
            }

            let attr_name = self.parse_name()?;
            self.skip_whitespace();
            if !self.input[self.pos..].starts_with('=') {
                return Err(format!("expected '=' after attribute '{attr_name}'"));
            }
            self.pos += 1;
            self.skip_whitespace();

            let quote = self.input[self.pos..]
                .chars()
                .next()
                .filter(|&c| c == '"' || c == '\'')
                .ok_or_else(|| format!("expected quoted value for attribute '{attr_name}'"))?;
            self.pos += 1;

            let val_rest = &self.input[self.pos..];
            let end_quote = val_rest
                .find(quote)
                .ok_or_else(|| format!("unterminated attribute value for '{attr_name}'"))?;
            let raw_val = &val_rest[..end_quote];
            let decoded_val = decode_xml_entities(raw_val)?;
            self.pos += end_quote + 1;

            self.current_attrs.push((attr_name, decoded_val));

            let after = &self.input[self.pos..];
            if let Some(next_ch) = after.chars().next() {
                if !next_ch.is_ascii_whitespace() && next_ch != '>' && next_ch != '/' {
                    return Err("expected whitespace or tag close after attribute".to_string());
                }
            }
        }
    }
}

/// Decodes standard XML predefined entities and numeric character references.
pub fn decode_xml_entities(input: &str) -> Result<String, String> {
    if !input.contains('&') {
        return Ok(input.to_string());
    }

    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];
        let semi_idx = after_amp
            .find(';')
            .ok_or_else(|| "unterminated XML entity reference".to_string())?;
        let entity = &after_amp[..semi_idx];

        match entity {
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "amp" => out.push('&'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                let code = u32::from_str_radix(&entity[2..], 16)
                    .map_err(|_| format!("invalid hex XML character reference '&{entity};'"))?;
                let ch = char::from_u32(code)
                    .ok_or_else(|| format!("invalid Unicode scalar value U+{code:X}"))?;
                out.push(ch);
            }
            _ if entity.starts_with('#') => {
                let code = entity[1..]
                    .parse::<u32>()
                    .map_err(|_| format!("invalid decimal XML character reference '&{entity};'"))?;
                let ch = char::from_u32(code)
                    .ok_or_else(|| format!("invalid Unicode scalar value U+{code:X}"))?;
                out.push(ch);
            }
            _ => return Err(format!("unknown XML entity '&{entity};'")),
        }

        rest = &after_amp[semi_idx + 1..];
    }

    out.push_str(rest);
    Ok(out)
}

/// Virtual callback interface mirroring `XMLParser::handleBeginElement`
/// and `XMLParser::handleEndElement`.
pub trait XmlParserHandler {
    /// Called when an opening XML element is encountered (`handleBeginElement`).
    fn handle_begin_element(&mut self, name: &str, attr: &mut AttrList) {
        let _ = (name, attr);
    }

    /// Called when a closing XML element is encountered (`handleEndElement`).
    fn handle_end_element(&mut self, name: &str) {
        let _ = name;
    }

    /// Optional error signal checked by [`XmlParser::parse`] (parallels setting `m_errors`).
    fn has_error(&self) -> bool {
        false
    }
}

/// Default no-op handler matching the base class virtual method defaults.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoopXmlHandler;

impl XmlParserHandler for NoopXmlHandler {}

/// Pure-Rust port of VLC's `XMLParser` (`modules/gui/skins2/parser/xmlparser.hpp`).
#[derive(Debug)]
pub struct XmlParser<H: XmlParserHandler = NoopXmlHandler> {
    file_name: String,
    resource_paths: Vec<String>,
    /// Validation/parse error flag (`m_errors`).
    pub errors: bool,
    xml: Option<XmlContext>,
    reader: Option<XmlReader>,
    stream: Option<XmlStream>,
    handler: H,
}

impl<H: XmlParserHandler> XmlParser<H> {
    /// Constructs a parser opening `file_name` from disk (`XMLParser::XMLParser`).
    pub fn new(file_name: impl Into<String>, handler: H) -> Self {
        Self::with_resource_paths(file_name, Vec::new(), handler)
    }

    /// Constructs a parser with explicit skin resource search paths for `LoadCatalog`.
    pub fn with_resource_paths(
        file_name: impl Into<String>,
        resource_paths: Vec<String>,
        handler: H,
    ) -> Self {
        let file_name = file_name.into();
        let mut parser = Self {
            file_name: file_name.clone(),
            resource_paths,
            errors: false,
            xml: Some(XmlContext::new()),
            reader: None,
            stream: None,
            handler,
        };

        parser.load_catalog();

        if let Ok(stream) = XmlStream::from_file(Path::new(&file_name)) {
            let mut reader = XmlReader::new(&stream);
            reader.use_dtd();
            parser.reader = Some(reader);
            parser.stream = Some(stream);
        }

        parser
    }

    /// Constructs a parser from an in-memory XML string while preserving catalog setup.
    pub fn from_xml_str(
        file_name: impl Into<String>,
        xml_content: impl Into<String>,
        handler: H,
    ) -> Self {
        let file_name = file_name.into();
        let mut parser = Self {
            file_name: file_name.clone(),
            resource_paths: Vec::new(),
            errors: false,
            xml: Some(XmlContext::new()),
            reader: None,
            stream: None,
            handler,
        };

        parser.load_catalog();

        let stream = XmlStream::from_str(file_name, xml_content);
        let mut reader = XmlReader::new(&stream);
        reader.use_dtd();
        parser.reader = Some(reader);
        parser.stream = Some(stream);

        parser
    }

    /// Returns the source file name/URI passed to the parser.
    pub fn file_name(&self) -> &str {
        &self.file_name
    }

    /// Returns an immutable reference to the XML catalog context (`m_pXML`).
    pub fn xml_context(&self) -> Option<&XmlContext> {
        self.xml.as_ref()
    }

    /// Returns an immutable reference to the underlying stream (`m_pStream`).
    pub fn stream(&self) -> Option<&XmlStream> {
        self.stream.as_ref()
    }

    /// Returns an immutable reference to the callback handler.
    pub fn handler(&self) -> &H {
        &self.handler
    }

    /// Returns a mutable reference to the callback handler.
    pub fn handler_mut(&mut self) -> &mut H {
        &mut self.handler
    }

    /// Loads `skin.catalog` and `skin.dtd` from configured resource paths (`XMLParser::LoadCatalog`).
    pub fn load_catalog(&mut self) {
        let Some(ref mut xml) = self.xml else {
            return;
        };

        let mut loaded_catalog = false;
        for dir in &self.resource_paths {
            let candidate: PathBuf = Path::new(dir).join("skin.catalog");
            if candidate.is_file() {
                xml.catalog_load(Some(&candidate.to_string_lossy()));
                loaded_catalog = true;
                break;
            }
        }
        if !loaded_catalog {
            xml.catalog_load(None);
        }

        let public_id = format!("{SKINS_DTD_PUBLIC_PREFIX}{SKINS_DTD_VERSION}//EN");
        for dir in &self.resource_paths {
            let candidate: PathBuf = Path::new(dir).join("skin.dtd");
            if candidate.is_file() {
                xml.catalog_add("public", public_id, candidate.to_string_lossy().into_owned());
                break;
            }
        }
    }

    /// Parses the XML document and invokes the owned handler (`XMLParser::parse`).
    /// Returns `true` on success.
    pub fn parse(&mut self) -> bool {
        let Some(ref mut reader) = self.reader else {
            return false;
        };
        run_parse_loop(reader, &mut self.errors, &mut self.handler)
    }

    /// Parses the XML document using an externally supplied handler.
    /// Returns `true` on success.
    pub fn parse_with(&mut self, handler: &mut dyn XmlParserHandler) -> bool {
        let Some(ref mut reader) = self.reader else {
            return false;
        };
        run_parse_loop(reader, &mut self.errors, handler)
    }
}

fn run_parse_loop(
    reader: &mut XmlReader,
    errors: &mut bool,
    handler: &mut dyn XmlParserHandler,
) -> bool {
    *errors = false;

    loop {
        let (node_type, node_name) = reader.next_node();
        if *errors || handler.has_error() {
            *errors = true;
            return false;
        }

        match node_type {
            XmlNodeType::None => return !*errors,
            XmlNodeType::Error => {
                *errors = true;
                return false;
            }
            XmlNodeType::StartElem => {
                if let Some(name) = node_name {
                    let mut attributes = AttrList::new();
                    while let Some((k, v)) = reader.next_attr() {
                        attributes.insert(k.to_string(), v.to_string());
                    }
                    handler.handle_begin_element(&name, &mut attributes);
                    if *errors || handler.has_error() {
                        *errors = true;
                        return false;
                    }
                }
            }
            XmlNodeType::EndElem => {
                if let Some(name) = node_name {
                    handler.handle_end_element(&name);
                    if *errors || handler.has_error() {
                        *errors = true;
                        return false;
                    }
                }
            }
            XmlNodeType::Text => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct RecordingHandler {
        events: Vec<String>,
        abort_on: Option<String>,
        aborted: bool,
    }

    impl XmlParserHandler for RecordingHandler {
        fn handle_begin_element(&mut self, name: &str, attr: &mut AttrList) {
            if self.abort_on.as_deref() == Some(name) {
                self.aborted = true;
                return;
            }
            let pairs: Vec<String> = attr.iter().map(|(k, v)| format!("{k}={v}")).collect();
            self.events.push(format!("+{name}[{}]", pairs.join(",")));
        }

        fn handle_end_element(&mut self, name: &str) {
            self.events.push(format!("-{name}"));
        }

        fn has_error(&self) -> bool {
            self.aborted
        }
    }

    #[test]
    fn constants_and_lexicographic_order() {
        assert_eq!(SKINS_DTD_VERSION, "2.0");
        assert!(LtStr::lt("alpha", "beta"));
        assert!(!LtStr::lt("beta", "alpha"));
        assert_eq!(LtStr::cmp("same", "same"), Ordering::Equal);

        let mut attrs = AttrList::new();
        attrs.insert("z_key".to_string(), "1".to_string());
        attrs.insert("a_key".to_string(), "2".to_string());
        let keys: Vec<&str> = attrs.keys().map(String::as_str).collect();
        assert_eq!(keys, vec!["a_key", "z_key"]);
    }

    #[test]
    fn parses_skin_xml_with_entities_and_empty_elements() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE Theme PUBLIC "-//VideoLAN//DTD VLC Skins V2.0//EN" "skin.dtd">
<!-- skin definition -->
<Theme version="2.0" name="A &amp; B">
  <Bitmap id="bg" file="bg.png"/>
  <Window id="main" x="10" y="20">
    <Text text="&lt;hello&#32;&#x21;&gt;"/>
  </Window>
</Theme>"#;

        let mut parser = XmlParser::from_xml_str("theme.xml", xml, RecordingHandler::default());
        assert!(parser.parse());
        assert!(!parser.errors);
        assert!(parser.xml_context().is_some_and(|ctx| ctx.use_default_catalog));

        assert_eq!(
            parser.handler().events,
            vec![
                "+Theme[name=A & B,version=2.0]",
                "+Bitmap[file=bg.png,id=bg]",
                "-Bitmap",
                "+Window[id=main,x=10,y=20]",
                "+Text[text=<hello !>]",
                "-Text",
                "-Window",
                "-Theme",
            ]
        );
    }

    #[test]
    fn detects_malformed_xml_and_handler_abort() {
        let malformed = "<Theme><Window></Theme></Window>";
        let mut bad_parser =
            XmlParser::from_xml_str("bad.xml", malformed, RecordingHandler::default());
        assert!(!bad_parser.parse());
        assert!(bad_parser.errors);

        let valid = "<Theme><BadNode/></Theme>";
        let handler = RecordingHandler {
            abort_on: Some("BadNode".to_string()),
            ..Default::default()
        };
        let mut abort_parser = XmlParser::from_xml_str("abort.xml", valid, handler);
        assert!(!abort_parser.parse());
        assert!(abort_parser.errors);
        assert_eq!(abort_parser.handler().events, vec!["+Theme[]"]);
    }

    #[test]
    fn missing_file_returns_false_gracefully() {
        let mut parser =
            XmlParser::new("/nonexistent/skins2/missing_theme.xml", NoopXmlHandler);
        assert!(parser.stream().is_none());
        assert!(!parser.parse());
    }
}
