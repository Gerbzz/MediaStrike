//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/xml/Node.cpp`
//! (with class declarations from `modules/demux/adaptive/xml/Node.h`).
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/xml/Node.cpp`
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller <christopher.mueller@itec.uni-klu.ac.at>
//!            Christian Timmerer  <christian.timmerer@itec.uni-klu.ac.at>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;
use std::sync::Arc;

/// Shared pointer to an XML namespace string (`Namespaces::Ptr` in `Namespaces.hpp`).
///
/// `None` represents an unset/null namespace pointer, which resolves to
/// `Node::EMPTY_STRING` (`""`) when queried.
pub type NamespacePtr = Option<Arc<String>>;

/// Helper returning the borrowed namespace string slice, defaulting to `""` when `None`.
#[inline]
fn ns_as_str(ns: &NamespacePtr) -> &str {
    ns.as_deref().map_or(Node::EMPTY_STRING, String::as_str)
}

/// An XML attribute attached to a [`Node`] (`adaptive::xml::Node::Attribute`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    pub name: String,
    pub value: String,
    pub ns: NamespacePtr,
}

impl Attribute {
    /// Creates a new [`Attribute`].
    pub fn new(name: impl Into<String>, ns: NamespacePtr, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            ns,
        }
    }

    /// Returns `true` if this attribute has the given `name` and namespace `ns`
    /// (`Node::Attribute::matches`).
    pub fn matches(&self, name: &str, ns: &str) -> bool {
        ns_as_str(&self.ns) == ns && self.name == name
    }
}

/// Collection of XML attributes (`Node::Attributes`).
pub type Attributes = Vec<Attribute>;

/// An XML DOM node used by the adaptive streaming parser (`adaptive::xml::Node`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    sub_nodes: Vec<Node>,
    attributes: Attributes,
    name: String,
    ns: NamespacePtr,
    text: String,
}

impl Node {
    /// Canonical empty string returned when a namespace or attribute is absent
    /// (`Node::EmptyString`).
    pub const EMPTY_STRING: &'static str = "";

    /// Constructs a new [`Node`] with the given element `name` and namespace `ns`
    /// (`Node::Node`).
    pub fn new(name: impl Into<String>, ns: NamespacePtr) -> Self {
        Self {
            sub_nodes: Vec::new(),
            attributes: Vec::new(),
            name: name.into(),
            ns,
            text: String::new(),
        }
    }

    /// Returns a slice of child nodes (`Node::getSubNodes`).
    pub fn get_sub_nodes(&self) -> &[Node] {
        &self.sub_nodes
    }

    /// Appends a child node, taking ownership (`Node::addSubNode`).
    pub fn add_sub_node(&mut self, node: Node) {
        self.sub_nodes.push(node);
    }

    /// Returns the element's local name (`Node::getName`).
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// Returns the element's namespace URI, or [`Node::EMPTY_STRING`] if unset
    /// (`Node::getNamespace`).
    pub fn get_namespace(&self) -> &str {
        ns_as_str(&self.ns)
    }

    /// Returns `true` if an attribute with `name` and the empty namespace exists
    /// (`Node::hasAttribute(const std::string&)`).
    pub fn has_attribute(&self, name: &str) -> bool {
        self.has_attribute_ns(name, Self::EMPTY_STRING)
    }

    /// Returns `true` if an attribute matching both `name` and `ns` exists
    /// (`Node::hasAttribute(const std::string&, const std::string&)`).
    pub fn has_attribute_ns(&self, name: &str, ns: &str) -> bool {
        self.attributes.iter().any(|a| a.matches(name, ns))
    }

    /// Returns the value of the attribute with `key` and the empty namespace,
    /// or [`Node::EMPTY_STRING`] if not found (`Node::getAttributeValue(const std::string&)`).
    pub fn get_attribute_value(&self, key: &str) -> &str {
        self.get_attribute_value_ns(key, Self::EMPTY_STRING)
    }

    /// Returns the value of the first attribute matching `key` and `ns`,
    /// or [`Node::EMPTY_STRING`] if not found
    /// (`Node::getAttributeValue(const std::string&, const std::string&)`).
    pub fn get_attribute_value_ns(&self, key: &str, ns: &str) -> &str {
        self.attributes
            .iter()
            .find(|a| a.matches(key, ns))
            .map_or(Self::EMPTY_STRING, |a| a.value.as_str())
    }

    /// Adds an attribute to this node (`Node::addAttribute`).
    pub fn add_attribute(
        &mut self,
        key: impl Into<String>,
        ns: NamespacePtr,
        value: impl Into<String>,
    ) {
        self.attributes.push(Attribute::new(key, ns, value));
    }

    /// Returns the text content of this node (`Node::getText`).
    pub fn get_text(&self) -> &str {
        &self.text
    }

    /// Sets the text content of this node (`Node::setText`).
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    /// Returns all attributes on this node (`Node::getAttributes`).
    pub fn get_attributes(&self) -> &[Attribute] {
        &self.attributes
    }

    /// Returns `true` if this node's name equals `name` and its namespace equals `ns`
    /// (`Node::matches`).
    pub fn matches(&self, name: &str, ns: &str) -> bool {
        ns_as_str(&self.ns) == ns && self.name == name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_name_namespace_text_and_matches() {
        let mpd_ns = Arc::new("urn:mpeg:dash:schema:mpd:2011".to_string());
        let mut node = Node::new("MPD", Some(Arc::clone(&mpd_ns)));

        assert_eq!(node.get_name(), "MPD");
        assert_eq!(node.get_namespace(), "urn:mpeg:dash:schema:mpd:2011");
        assert!(node.matches("MPD", "urn:mpeg:dash:schema:mpd:2011"));
        assert!(!node.matches("Period", "urn:mpeg:dash:schema:mpd:2011"));
        assert!(!node.matches("MPD", ""));

        assert_eq!(node.get_text(), "");
        node.set_text("hello dash");
        assert_eq!(node.get_text(), "hello dash");

        let bare = Node::new("BaseURL", None);
        assert_eq!(bare.get_namespace(), Node::EMPTY_STRING);
        assert!(bare.matches("BaseURL", ""));
    }

    #[test]
    fn attribute_lookup_and_namespace_matching() {
        let empty_ns = Arc::new(String::new());
        let xlink_ns = Arc::new("http://www.w3.org/1999/xlink".to_string());

        let mut node = Node::new("Period", None);
        node.add_attribute("id", Some(Arc::clone(&empty_ns)), "p0");
        node.add_attribute("href", Some(Arc::clone(&xlink_ns)), "period0.xml");
        node.add_attribute("lang", None, "en");

        assert_eq!(node.get_attributes().len(), 3);
        assert!(node.has_attribute("id"));
        assert!(node.has_attribute("lang"));
        assert!(!node.has_attribute("href"));
        assert!(node.has_attribute_ns("href", "http://www.w3.org/1999/xlink"));

        assert_eq!(node.get_attribute_value("id"), "p0");
        assert_eq!(node.get_attribute_value("lang"), "en");
        assert_eq!(node.get_attribute_value("missing"), Node::EMPTY_STRING);
        assert_eq!(
            node.get_attribute_value_ns("href", "http://www.w3.org/1999/xlink"),
            "period0.xml"
        );
        assert_eq!(node.get_attribute_value("href"), Node::EMPTY_STRING);
        assert!(node.get_attributes()[1].matches("href", "http://www.w3.org/1999/xlink"));
    }

    #[test]
    fn sub_node_hierarchy() {
        let mut root = Node::new("MPD", None);
        let mut period = Node::new("Period", None);
        period.add_attribute("duration", None, "PT10S");

        let mut base_url = Node::new("BaseURL", None);
        base_url.set_text("https://example.com/media/");

        period.add_sub_node(base_url);
        root.add_sub_node(period);

        assert_eq!(root.get_sub_nodes().len(), 1);
        let child = &root.get_sub_nodes()[0];
        assert_eq!(child.get_name(), "Period");
        assert_eq!(child.get_attribute_value("duration"), "PT10S");
        assert_eq!(child.get_sub_nodes().len(), 1);
        assert_eq!(
            child.get_sub_nodes()[0].get_text(),
            "https://example.com/media/"
        );
    }
}
