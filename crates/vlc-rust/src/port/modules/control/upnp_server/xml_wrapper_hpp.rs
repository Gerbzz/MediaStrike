//! Pure-Rust port of `videolan/vlc` `modules/control/upnp_server/xml_wrapper.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/control/upnp_server/xml_wrapper.hpp`
//! - Copyright (C) 2021 VLC authors and VideoLAN (Alaric Senat)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Safe pure-Rust XML DOM builder mirroring the C++ `xml::Node`, `xml::Element`,
//! and `xml::Document` RAII wrapper around `libixml`.

use std::fmt::{self, Write as _};

use crate::prelude::*;

/// An XML DOM node, corresponding to `xml::Node` in `xml_wrapper.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    /// Text node created via [`Document::create_text_node`].
    Text(String),
    /// Element node created via [`Document::create_element`].
    Element(Element),
}

impl Node {
    /// Creates a new text node.
    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }

    /// Wraps an [`Element`] as a [`Node`].
    pub fn element(element: Element) -> Self {
        Self::Element(element)
    }

    /// Returns `true` if this node is a text node.
    pub fn is_text(&self) -> bool {
        matches!(self, Self::Text(_))
    }

    /// Returns `true` if this node is an element node.
    pub fn is_element(&self) -> bool {
        matches!(self, Self::Element(_))
    }

    /// Returns the text content if this node is [`Node::Text`].
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(s) => Some(s.as_str()),
            Self::Element(_) => None,
        }
    }

    /// Returns a reference to the inner [`Element`] if this node is [`Node::Element`].
    pub fn as_element(&self) -> Option<&Element> {
        match self {
            Self::Element(el) => Some(el),
            Self::Text(_) => None,
        }
    }

    /// Returns a mutable reference to the inner [`Element`] if this node is [`Node::Element`].
    pub fn as_element_mut(&mut self) -> Option<&mut Element> {
        match self {
            Self::Element(el) => Some(el),
            Self::Text(_) => None,
        }
    }
}

impl From<Element> for Node {
    fn from(element: Element) -> Self {
        Self::Element(element)
    }
}

impl fmt::Display for Node {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => write_escaped_text(f, text),
            Self::Element(element) => element.fmt(f),
        }
    }
}

/// An XML element with ordered attributes and child nodes, corresponding to `xml::Element`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Node>,
}

impl Element {
    /// Creates a new element with the given tag name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attributes: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Creates a new element after validating that `name` is a non-empty XML tag name.
    pub fn try_new(name: impl Into<String>) -> VlcResult<Self> {
        let name = name.into();
        validate_xml_name(&name)?;
        Ok(Self::new(name))
    }

    /// Returns the element tag name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the element attributes in insertion order.
    pub fn attributes(&self) -> &[(String, String)] {
        &self.attributes
    }

    /// Looks up an attribute value by name.
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// Returns the element's child nodes in insertion order.
    pub fn children(&self) -> &[Node] {
        &self.children
    }

    /// Sets or replaces an attribute on this element (`ixmlElement_setAttribute`).
    pub fn set_attribute(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        let value = value.into();
        if let Some((_, existing)) = self.attributes.iter_mut().find(|(k, _)| k == &name) {
            *existing = value;
        } else {
            self.attributes.push((name, value));
        }
    }

    /// Removes an attribute by name, returning its previous value if present.
    pub fn remove_attribute(&mut self, name: &str) -> Option<String> {
        let idx = self.attributes.iter().position(|(k, _)| k == name)?;
        Some(self.attributes.remove(idx).1)
    }

    /// Appends a single child (`Node` or `Element`), matching `xml::Element::add_child`.
    pub fn add_child(&mut self, child: impl Into<Node>) {
        self.children.push(child.into());
    }

    /// Appends multiple children in order, matching `xml::Element::add_children`.
    pub fn add_children<I, C>(&mut self, children: I)
    where
        I: IntoIterator<Item = C>,
        C: Into<Node>,
    {
        for child in children {
            self.add_child(child);
        }
    }

    /// Builder-style helper that sets an attribute and returns `self`.
    pub fn with_attribute(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.set_attribute(name, value);
        self
    }

    /// Builder-style helper that appends one child and returns `self`.
    pub fn with_child(mut self, child: impl Into<Node>) -> Self {
        self.add_child(child);
        self
    }

    /// Builder-style helper that appends multiple children and returns `self`.
    pub fn with_children<I, C>(mut self, children: I) -> Self
    where
        I: IntoIterator<Item = C>,
        C: Into<Node>,
    {
        self.add_children(children);
        self
    }
}

impl fmt::Display for Element {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<{}", self.name)?;
        for (k, v) in &self.attributes {
            write!(f, " {k}=\"")?;
            write_escaped_attr(f, v)?;
            f.write_char('"')?;
        }
        if self.children.is_empty() {
            f.write_str("/>")
        } else {
            f.write_char('>')?;
            for child in &self.children {
                child.fmt(f)?;
            }
            write!(f, "</{}>", self.name)
        }
    }
}

/// An XML DOM document builder, corresponding to `xml::Document` in `xml_wrapper.hpp`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Document {
    entries: Vec<Element>,
}

impl Document {
    /// Creates an empty XML document (`ixmlDocument_createDocument`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a text node (`xml::Document::create_text_node`).
    pub fn create_text_node(&self, text: impl Into<String>) -> Node {
        Node::text(text)
    }

    /// Creates an empty element (`xml::Document::create_element(name)`).
    pub fn create_element(&self, name: impl Into<String>) -> Element {
        Element::new(name)
    }

    /// Creates an element and populates it with children
    /// (`xml::Document::create_element(name, children...)`).
    pub fn create_element_with<I, C>(&self, name: impl Into<String>, children: I) -> Element
    where
        I: IntoIterator<Item = C>,
        C: Into<Node>,
    {
        let mut ret = self.create_element(name);
        ret.add_children(children);
        ret
    }

    /// Appends a root/entry element to the document (`xml::Document::set_entry`).
    pub fn set_entry(&mut self, entry: Element) {
        self.entries.push(entry);
    }

    /// Returns all top-level entry elements attached to the document.
    pub fn entries(&self) -> &[Element] {
        &self.entries
    }

    /// Returns the first top-level entry element if one has been set.
    pub fn entry(&self) -> Option<&Element> {
        self.entries.first()
    }

    /// Serializes the document to an XML string, corresponding to
    /// `xml::Document::to_wrapped_cstr` (`ixmlDocumenttoString`).
    pub fn to_wrapped_cstr(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for Document {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for entry in &self.entries {
            entry.fmt(f)?;
        }
        Ok(())
    }
}

fn validate_xml_name(name: &str) -> VlcResult<()> {
    if name.is_empty() {
        return Err(VlcError::InvalidArg("XML name must not be empty".to_owned()));
    }
    if name
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '<' | '>' | '&' | '"' | '\''))
    {
        return Err(VlcError::InvalidArg(format!(
            "invalid XML name: {name:?}"
        )));
    }
    Ok(())
}

fn write_escaped_text(f: &mut fmt::Formatter<'_>, text: &str) -> fmt::Result {
    for ch in text.chars() {
        match ch {
            '&' => f.write_str("&amp;")?,
            '<' => f.write_str("&lt;")?,
            '>' => f.write_str("&gt;")?,
            _ => f.write_char(ch)?,
        }
    }
    Ok(())
}

fn write_escaped_attr(f: &mut fmt::Formatter<'_>, value: &str) -> fmt::Result {
    for ch in value.chars() {
        match ch {
            '&' => f.write_str("&amp;")?,
            '<' => f.write_str("&lt;")?,
            '>' => f.write_str("&gt;")?,
            '"' => f.write_str("&quot;")?,
            '\'' => f.write_str("&apos;")?,
            _ => f.write_char(ch)?,
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn document_builds_and_serializes_didl_tree() {
        let mut doc = Document::new();
        let mut root = doc.create_element("DIDL-Lite");
        root.set_attribute("xmlns", "urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/");

        let mut item = doc.create_element("item");
        item.set_attribute("id", "42");
        item.set_attribute("parentID", "0");
        item.set_attribute("restricted", "1");

        let title = doc.create_element_with("dc:title", [doc.create_text_node("Track <1> & 2")]);
        let res = doc
            .create_element("res")
            .with_attribute("protocolInfo", "http-get:*:audio/mpeg:*");
        item.add_children([title, res]);

        root.add_child(item);
        doc.set_entry(root);

        assert_eq!(
            doc.to_wrapped_cstr(),
            "<DIDL-Lite xmlns=\"urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/\">\
             <item id=\"42\" parentID=\"0\" restricted=\"1\">\
             <dc:title>Track &lt;1&gt; &amp; 2</dc:title>\
             <res protocolInfo=\"http-get:*:audio/mpeg:*\"/>\
             </item></DIDL-Lite>"
        );
    }

    #[test]
    fn attribute_overwrite_and_remove_preserve_order() {
        let doc = Document::new();
        let mut el = doc.create_element("container");
        el.set_attribute("id", "1");
        el.set_attribute("childCount", "0");
        el.set_attribute("id", "2");

        assert_eq!(el.attribute("id"), Some("2"));
        assert_eq!(
            el.attributes(),
            &[
                ("id".to_owned(), "2".to_owned()),
                ("childCount".to_owned(), "0".to_owned()),
            ]
        );
        assert_eq!(el.remove_attribute("id"), Some("2".to_owned()));
        assert_eq!(el.attribute("id"), None);
        assert_eq!(el.to_string(), "<container childCount=\"0\"/>");
    }

    #[test]
    fn attribute_escaping_and_name_validation() {
        let mut el = Element::try_new("upnp:class").expect("valid tag name");
        el.set_attribute("quote", "a\"b'c&<d>");
        assert_eq!(
            el.to_string(),
            "<upnp:class quote=\"a&quot;b&apos;c&amp;&lt;d&gt;\"/>"
        );

        assert!(matches!(Element::try_new(""), Err(VlcError::InvalidArg(_))));
        assert!(matches!(
            Element::try_new("bad tag"),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn node_accessors_and_empty_document() {
        let doc = Document::new();
        assert_eq!(doc.to_wrapped_cstr(), "");
        assert!(doc.entry().is_none());

        let text = doc.create_text_node("hello");
        assert!(text.is_text());
        assert!(!text.is_element());
        assert_eq!(text.as_text(), Some("hello"));
        assert!(text.as_element().is_none());

        let mut el_node: Node = doc.create_element("tag").into();
        assert!(el_node.is_element());
        assert_eq!(el_node.as_element().map(Element::name), Some("tag"));
        el_node
            .as_element_mut()
            .expect("element node")
            .add_child(text);
        assert_eq!(el_node.to_string(), "<tag>hello</tag>");
    }
}
