//! Pure-Rust port of `videolan/vlc` `modules/lua/libs/xml.c`.
//!
//! Upstream provenance:
//! - File: `modules/lua/libs/xml.c`
//! - Copyright (C) 2010 Antoine Cellerier
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (upstream VLC)
//!
//! Provides the `xml` and `xml_reader` Lua library bindings and a safe pure-Rust
//! pull-based XML reader backing `xml.create_reader`, `reader:next_node`,
//! `reader:next_attr`, and `reader:node_empty`.

use std::collections::VecDeque;

use crate::prelude::*;

/// Metatable name for the Lua XML factory object (`"xml"`).
pub const XML_METATABLE_NAME: &str = "xml";

/// Metatable name for the Lua XML reader userdata (`"xml_reader"`).
pub const XML_READER_METATABLE_NAME: &str = "xml_reader";

/// Method registry for the `xml` object (`vlclua_xml_reg`).
pub const VLCLUA_XML_REG: &[(&str, &str)] = &[("create_reader", "vlclua_xml_create_reader")];

/// Method registry for the `xml_reader` object (`vlclua_xml_reader_reg`).
pub const VLCLUA_XML_READER_REG: &[(&str, &str)] = &[
    ("next_node", "vlclua_xml_reader_next_node"),
    ("next_attr", "vlclua_xml_reader_next_attr"),
    ("node_empty", "vlclua_xml_reader_node_empty"),
];

/// Upstream `XML_READER_*` constants from `include/vlc_xml.h`.
pub const XML_READER_ERROR: i32 = -1;
pub const XML_READER_NONE: i32 = 0;
pub const XML_READER_STARTELEM: i32 = 1;
pub const XML_READER_ENDELEM: i32 = 2;
pub const XML_READER_TEXT: i32 = 3;

/// Typed representation of `XML_READER_*` node events.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum XmlNodeType {
    Error = XML_READER_ERROR,
    None = XML_READER_NONE,
    StartElem = XML_READER_STARTELEM,
    EndElem = XML_READER_ENDELEM,
    Text = XML_READER_TEXT,
}

impl XmlNodeType {
    /// Converts a raw integer code into `XmlNodeType`.
    pub const fn from_i32(code: i32) -> Self {
        match code {
            XML_READER_STARTELEM => Self::StartElem,
            XML_READER_ENDELEM => Self::EndElem,
            XML_READER_TEXT => Self::Text,
            XML_READER_NONE => Self::None,
            _ => Self::Error,
        }
    }

    /// Returns the raw C integer constant.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }
}

/// Backend trait abstracting `xml_reader_t` (`pf_next_node`, `pf_next_attr`, `pf_is_empty`).
pub trait XmlReaderBackend {
    /// Advances to the next XML node, returning `(node_type, node_name_or_text)`.
    fn next_node(&mut self) -> (i32, Option<String>);

    /// Returns the next `(name, value)` attribute of the current element, if any.
    fn next_attr(&mut self) -> Option<(String, String)>;

    /// Returns `1` if the current element is self-closing/empty, `0` otherwise,
    /// or `-2` if the backend does not support emptiness inspection.
    fn is_empty_element(&self) -> i32;
}

/// Pure-Rust pull-parser implementation of `XmlReaderBackend`.
#[derive(Debug, Clone)]
pub struct SimpleXmlReader {
    src: Vec<u8>,
    pos: usize,
    attrs: VecDeque<(String, String)>,
    current_empty: bool,
    on_start_elem: bool,
    last_error: Option<String>,
}

impl SimpleXmlReader {
    /// Creates a new `SimpleXmlReader` over raw XML bytes.
    ///
    /// Returns `Err` if the input contains invalid UTF-8.
    pub fn from_bytes(bytes: &[u8]) -> VlcResult<Self> {
        let _ = std::str::from_utf8(bytes)
            .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in XML stream: {e}")))?;
        Ok(Self {
            src: bytes.to_vec(),
            pos: 0,
            attrs: VecDeque::new(),
            current_empty: false,
            on_start_elem: false,
            last_error: None,
        })
    }

    /// Creates a new `SimpleXmlReader` from an XML string.
    pub fn new(input: &str) -> Self {
        Self {
            src: input.as_bytes().to_vec(),
            pos: 0,
            attrs: VecDeque::new(),
            current_empty: false,
            on_start_elem: false,
            last_error: None,
        }
    }

    /// Returns the last parser error message, if any.
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    fn as_str(&self) -> &str {
        // Safe because constructors validate UTF-8 and we only slice on valid boundaries
        // or ASCII delimiters.
        std::str::from_utf8(&self.src).unwrap_or("")
    }

    fn rest(&self) -> &str {
        &self.as_str()[self.pos..]
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.src.get(self.pos) {
            if b.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn set_error(&mut self, msg: impl Into<String>) -> (i32, Option<String>) {
        self.last_error = Some(msg.into());
        self.attrs.clear();
        self.current_empty = false;
        self.on_start_elem = false;
        (XML_READER_ERROR, None)
    }

    fn skip_until(&mut self, marker: &str) -> bool {
        if let Some(idx) = self.rest().find(marker) {
            self.pos += idx + marker.len();
            true
        } else {
            false
        }
    }

    fn parse_doctype(&mut self) -> bool {
        // Handles `<!DOCTYPE ...>` including optional internal subset `[...]`.
        let mut in_quote: Option<u8> = None;
        let mut bracket_depth: usize = 0;
        while let Some(&b) = self.src.get(self.pos) {
            self.pos += 1;
            if let Some(q) = in_quote {
                if b == q {
                    in_quote = None;
                }
                continue;
            }
            match b {
                b'"' | b'\'' => in_quote = Some(b),
                b'[' => bracket_depth += 1,
                b']' => bracket_depth = bracket_depth.saturating_sub(1),
                b'>' if bracket_depth == 0 => return true,
                _ => {}
            }
        }
        false
    }

    fn parse_start_tag(&mut self) -> (i32, Option<String>) {
        // `self.pos` is right after `<`.
        let name_start = self.pos;
        while let Some(&b) = self.src.get(self.pos) {
            if b.is_ascii_whitespace() || b == b'>' || b == b'/' {
                break;
            }
            self.pos += 1;
        }
        if self.pos == name_start {
            return self.set_error("empty XML start tag name");
        }
        let tag_name = self.as_str()[name_start..self.pos].to_owned();

        let mut attrs = VecDeque::new();
        loop {
            self.skip_ws();
            let Some(&b) = self.src.get(self.pos) else {
                return self.set_error("unterminated XML start tag");
            };
            if b == b'>' {
                self.pos += 1;
                self.attrs = attrs;
                self.current_empty = false;
                self.on_start_elem = true;
                return (XML_READER_STARTELEM, Some(tag_name));
            }
            if b == b'/' {
                self.pos += 1;
                if self.src.get(self.pos) != Some(&b'>') {
                    return self.set_error("expected '>' after '/' in empty XML element");
                }
                self.pos += 1;
                self.attrs = attrs;
                self.current_empty = true;
                self.on_start_elem = true;
                return (XML_READER_STARTELEM, Some(tag_name));
            }

            let attr_start = self.pos;
            while let Some(&ab) = self.src.get(self.pos) {
                if ab.is_ascii_whitespace() || ab == b'=' || ab == b'>' || ab == b'/' {
                    break;
                }
                self.pos += 1;
            }
            if self.pos == attr_start {
                return self.set_error("malformed XML attribute name");
            }
            let attr_name = self.as_str()[attr_start..self.pos].to_owned();
            self.skip_ws();
            if self.src.get(self.pos) != Some(&b'=') {
                return self.set_error("expected '=' after XML attribute name");
            }
            self.pos += 1;
            self.skip_ws();

            let Some(&quote) = self.src.get(self.pos) else {
                return self.set_error("unexpected EOF reading XML attribute value");
            };
            if quote != b'"' && quote != b'\'' {
                return self.set_error("expected quoted XML attribute value");
            }
            self.pos += 1;
            let val_start = self.pos;
            while let Some(&vb) = self.src.get(self.pos) {
                if vb == quote {
                    break;
                }
                self.pos += 1;
            }
            if self.src.get(self.pos) != Some(&quote) {
                return self.set_error("unterminated XML attribute value");
            }
            let decoded_val = decode_xml_entities(&self.as_str()[val_start..self.pos]);
            self.pos += 1;
            attrs.push_back((attr_name, decoded_val));
        }
    }
}

impl XmlReaderBackend for SimpleXmlReader {
    fn next_node(&mut self) -> (i32, Option<String>) {
        self.attrs.clear();
        self.current_empty = false;
        self.on_start_elem = false;

        if self.last_error.is_some() {
            return (XML_READER_ERROR, None);
        }

        loop {
            if self.pos >= self.src.len() {
                return (XML_READER_NONE, None);
            }

            if self.src[self.pos] == b'<' {
                if self.rest().starts_with("<!--") {
                    self.pos += 4;
                    if !self.skip_until("-->") {
                        return self.set_error("unterminated XML comment");
                    }
                    continue;
                }
                if self.rest().starts_with("<![CDATA[") {
                    self.pos += 9;
                    let start = self.pos;
                    if let Some(idx) = self.rest().find("]]>") {
                        let text = self.as_str()[start..start + idx].to_owned();
                        self.pos += idx + 3;
                        return (XML_READER_TEXT, Some(text));
                    } else {
                        return self.set_error("unterminated XML CDATA section");
                    }
                }
                if self.rest().starts_with("<?") {
                    self.pos += 2;
                    if !self.skip_until("?>") {
                        return self.set_error("unterminated XML processing instruction");
                    }
                    continue;
                }
                if self.rest().starts_with("<!DOCTYPE") || self.rest().starts_with("<!doctype") {
                    self.pos += 9;
                    if !self.parse_doctype() {
                        return self.set_error("unterminated XML DOCTYPE declaration");
                    }
                    continue;
                }
                if self.rest().starts_with("</") {
                    self.pos += 2;
                    self.skip_ws();
                    let name_start = self.pos;
                    while let Some(&b) = self.src.get(self.pos) {
                        if b.is_ascii_whitespace() || b == b'>' {
                            break;
                        }
                        self.pos += 1;
                    }
                    if self.pos == name_start {
                        return self.set_error("empty XML end tag name");
                    }
                    let end_name = self.as_str()[name_start..self.pos].to_owned();
                    self.skip_ws();
                    if self.src.get(self.pos) != Some(&b'>') {
                        return self.set_error("unterminated XML end tag");
                    }
                    self.pos += 1;
                    return (XML_READER_ENDELEM, Some(end_name));
                }

                // Start element `<name ...>` or `<name .../>`.
                self.pos += 1;
                return self.parse_start_tag();
            }

            // Text content until the next `<` or EOF.
            let text_start = self.pos;
            while let Some(&b) = self.src.get(self.pos) {
                if b == b'<' {
                    break;
                }
                self.pos += 1;
            }
            let raw_text = &self.as_str()[text_start..self.pos];
            if raw_text
                .bytes()
                .all(|b| matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
            {
                continue;
            }
            let decoded = decode_xml_entities(raw_text);
            return (XML_READER_TEXT, Some(decoded));
        }
    }

    fn next_attr(&mut self) -> Option<(String, String)> {
        self.attrs.pop_front()
    }

    fn is_empty_element(&self) -> i32 {
        if !self.on_start_elem {
            0
        } else if self.current_empty {
            1
        } else {
            0
        }
    }
}

/// Decodes standard XML predefined entities (`&lt;`, `&gt;`, `&amp;`, `&apos;`, `&quot;`)
/// and numeric character references (`&#...;` and `&#x...;`).
pub fn decode_xml_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after_amp = &rest[amp + 1..];
        if let Some(semi) = after_amp.find(';') {
            let entity = &after_amp[..semi];
            let replaced = match entity {
                "lt" => Some('<'),
                "gt" => Some('>'),
                "amp" => Some('&'),
                "apos" => Some('\''),
                "quot" => Some('"'),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16).ok().and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => {
                    entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
                _ => None,
            };
            if let Some(ch) = replaced {
                out.push(ch);
                rest = &after_amp[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after_amp;
    }
    out.push_str(rest);
    out
}

/// Lua `"xml"` userdata factory (`vlclua_xml_create`).
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct LuaXml;

impl LuaXml {
    /// Creates a new `LuaXml` factory (`vlclua_xml_create`).
    pub const fn new() -> Self {
        Self
    }

    /// Creates an XML reader from an XML string (`vlclua_xml_create_reader`).
    pub fn create_reader(&self, xml: &str) -> VlcResult<LuaXmlReader> {
        Ok(LuaXmlReader::new(Box::new(SimpleXmlReader::new(xml))))
    }

    /// Creates an XML reader from raw UTF-8 stream bytes (`vlclua_xml_create_reader`).
    pub fn create_reader_from_bytes(&self, bytes: &[u8]) -> VlcResult<LuaXmlReader> {
        let backend = SimpleXmlReader::from_bytes(bytes)
            .map_err(|_| VlcError::Generic("XML reader creation failed.".to_owned()))?;
        Ok(LuaXmlReader::new(Box::new(backend)))
    }

    /// Creates an XML reader from a custom `XmlReaderBackend`.
    pub fn create_reader_with_backend(&self, backend: Box<dyn XmlReaderBackend>) -> LuaXmlReader {
        LuaXmlReader::new(backend)
    }
}

/// Lua `"xml_reader"` userdata wrapper (`xml_reader_t *`).
pub struct LuaXmlReader {
    backend: Option<Box<dyn XmlReaderBackend>>,
}

impl LuaXmlReader {
    /// Wraps an `XmlReaderBackend`.
    pub fn new(backend: Box<dyn XmlReaderBackend>) -> Self {
        Self {
            backend: Some(backend),
        }
    }

    /// Mirrors `vlclua_xml_reader_next_node`.
    ///
    /// Returns `(0, None)` whenever `xml_ReaderNextNode` returns `<= 0`
    /// (`XML_READER_NONE` or `XML_READER_ERROR`), otherwise `(node_type, Some(name))`.
    pub fn next_node(&mut self) -> (i32, Option<String>) {
        let Some(backend) = self.backend.as_mut() else {
            return (XML_READER_NONE, None);
        };
        let (node_type, name) = backend.next_node();
        if node_type <= 0 {
            (XML_READER_NONE, None)
        } else {
            (node_type, name)
        }
    }

    /// Typed alternative to [`Self::next_node`] preserving `XmlNodeType::Error`.
    pub fn next_node_typed(&mut self) -> Option<(XmlNodeType, Option<String>)> {
        let backend = self.backend.as_mut()?;
        let (code, name) = backend.next_node();
        let kind = XmlNodeType::from_i32(code);
        if kind == XmlNodeType::None {
            None
        } else {
            Some((kind, name))
        }
    }

    /// Mirrors `vlclua_xml_reader_next_attr`.
    ///
    /// Returns `Some((name, value))` for each attribute on the current element,
    /// or `None` once attributes are exhausted.
    pub fn next_attr(&mut self) -> Option<(String, String)> {
        self.backend.as_mut()?.next_attr()
    }

    /// Mirrors `vlclua_xml_reader_node_empty`.
    ///
    /// Returns `1` for empty/self-closing elements, `0` otherwise, or `-2` if unsupported/deleted.
    pub fn node_empty(&self) -> i32 {
        match &self.backend {
            Some(backend) => backend.is_empty_element(),
            None => -2,
        }
    }

    /// Mirrors `vlclua_xml_reader_delete` (`__gc`).
    pub fn delete(mut self) {
        self.backend = None;
    }
}

/// Top-level Lua module entry registered by `luaopen_xml`.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct LuaXmlModule {
    pub field_name: &'static str,
}

/// Port of `vlclua_xml_create`: instantiates the `xml` factory object.
pub const fn vlclua_xml_create() -> LuaXml {
    LuaXml::new()
}

/// Port of `vlclua_xml_create_reader`: creates a `LuaXmlReader` from XML stream bytes.
pub fn vlclua_xml_create_reader(xml_stream: &[u8]) -> VlcResult<LuaXmlReader> {
    LuaXml::new().create_reader_from_bytes(xml_stream)
}

/// Port of `vlclua_xml_reader_next_node`.
pub fn vlclua_xml_reader_next_node(reader: &mut LuaXmlReader) -> (i32, Option<String>) {
    reader.next_node()
}

/// Port of `vlclua_xml_reader_next_attr`.
pub fn vlclua_xml_reader_next_attr(reader: &mut LuaXmlReader) -> Option<(String, String)> {
    reader.next_attr()
}

/// Port of `vlclua_xml_reader_node_empty`.
pub fn vlclua_xml_reader_node_empty(reader: &LuaXmlReader) -> i32 {
    reader.node_empty()
}

/// Port of `vlclua_xml_reader_delete`.
pub fn vlclua_xml_reader_delete(reader: LuaXmlReader) {
    reader.delete();
}

/// Port of `luaopen_xml`: registers the `"xml"` module descriptor.
pub const fn luaopen_xml() -> LuaXmlModule {
    LuaXmlModule { field_name: "xml" }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_registration_and_constants() {
        let module = luaopen_xml();
        assert_eq!(module.field_name, "xml");
        assert_eq!(XML_METATABLE_NAME, "xml");
        assert_eq!(XML_READER_METATABLE_NAME, "xml_reader");
        assert_eq!(VLCLUA_XML_REG, &[("create_reader", "vlclua_xml_create_reader")]);
        assert_eq!(VLCLUA_XML_READER_REG.len(), 3);
        assert_eq!(XmlNodeType::from_i32(XML_READER_STARTELEM), XmlNodeType::StartElem);
        assert_eq!(XmlNodeType::from_i32(XML_READER_ENDELEM), XmlNodeType::EndElem);
        assert_eq!(XmlNodeType::from_i32(XML_READER_TEXT), XmlNodeType::Text);
        assert_eq!(XmlNodeType::from_i32(XML_READER_NONE), XmlNodeType::None);
        assert_eq!(XmlNodeType::from_i32(XML_READER_ERROR), XmlNodeType::Error);
    }

    #[test]
    fn parses_elements_attributes_empty_and_text() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<!-- comment -->
<playlist version="1" xmlns="http://xspf.org/ns/0/">
  <trackList>
    <track>
      <title>Rock &amp; Roll &#65;&#x42;</title>
      <empty-tag flag='true' />
    </track>
  </trackList>
</playlist>"#;

        let factory = vlclua_xml_create();
        let mut reader = factory.create_reader(xml).expect("reader creation succeeds");

        assert_eq!(
            vlclua_xml_reader_next_node(&mut reader),
            (XML_READER_STARTELEM, Some("playlist".to_owned()))
        );
        assert_eq!(vlclua_xml_reader_node_empty(&reader), 0);
        assert_eq!(
            vlclua_xml_reader_next_attr(&mut reader),
            Some(("version".to_owned(), "1".to_owned()))
        );
        assert_eq!(
            vlclua_xml_reader_next_attr(&mut reader),
            Some(("xmlns".to_owned(), "http://xspf.org/ns/0/".to_owned()))
        );
        assert_eq!(vlclua_xml_reader_next_attr(&mut reader), None);

        // Advance until `<title>`
        let mut found_title = false;
        let mut title_text = None;
        let mut empty_flag = None;
        loop {
            let (ty, val) = vlclua_xml_reader_next_node(&mut reader);
            if ty == XML_READER_NONE {
                break;
            }
            if ty == XML_READER_STARTELEM && val.as_deref() == Some("title") {
                found_title = true;
                let (tty, tval) = vlclua_xml_reader_next_node(&mut reader);
                assert_eq!(tty, XML_READER_TEXT);
                title_text = tval;
            }
            if ty == XML_READER_STARTELEM && val.as_deref() == Some("empty-tag") {
                assert_eq!(vlclua_xml_reader_node_empty(&reader), 1);
                empty_flag = vlclua_xml_reader_next_attr(&mut reader);
            }
        }

        assert!(found_title);
        assert_eq!(title_text.as_deref(), Some("Rock & Roll AB"));
        assert_eq!(empty_flag, Some(("flag".to_owned(), "true".to_owned())));
        vlclua_xml_reader_delete(reader);
    }

    #[test]
    fn handles_cdata_and_malformed_xml_gracefully() {
        let cdata_xml = "<root><![CDATA[<not-a-tag>&amp;]]></root>";
        let mut reader = vlclua_xml_create_reader(cdata_xml.as_bytes()).unwrap();
        assert_eq!(
            reader.next_node(),
            (XML_READER_STARTELEM, Some("root".to_owned()))
        );
        assert_eq!(
            reader.next_node(),
            (XML_READER_TEXT, Some("<not-a-tag>&amp;".to_owned()))
        );
        assert_eq!(
            reader.next_node(),
            (XML_READER_ENDELEM, Some("root".to_owned()))
        );
        assert_eq!(reader.next_node(), (XML_READER_NONE, None));

        // Malformed XML returns (0, None) via Lua-compatible next_node(), while next_node_typed reports Error.
        let mut bad_reader = vlclua_xml_create().create_reader("<broken attr=\"unclosed>").unwrap();
        assert_eq!(bad_reader.next_node(), (XML_READER_NONE, None));

        let mut bad_backend = SimpleXmlReader::new("<broken attr=\"unclosed>");
        assert_eq!(bad_backend.next_node(), (XML_READER_ERROR, None));
        assert!(bad_backend.last_error().is_some());

        let mut bad_typed = vlclua_xml_create().create_reader("<broken attr=\"unclosed>").unwrap();
        assert_eq!(bad_typed.next_node_typed(), Some((XmlNodeType::Error, None)));
    }

    #[test]
    fn rejects_invalid_utf8_stream() {
        let raw_err = SimpleXmlReader::from_bytes(&[0xff, 0xfe, 0xfd]).unwrap_err();
        assert!(matches!(raw_err, VlcError::InvalidArg(_)));

        let lua_err = match vlclua_xml_create_reader(&[0xff, 0xfe, 0xfd]) {
            Ok(_) => panic!("expected invalid UTF-8 to fail"),
            Err(e) => e,
        };
        assert_eq!(
            lua_err,
            VlcError::Generic("XML reader creation failed.".to_owned())
        );
    }
}
