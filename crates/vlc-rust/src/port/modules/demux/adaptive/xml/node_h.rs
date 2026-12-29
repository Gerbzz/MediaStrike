//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/xml/Node.h`.
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/xml/Node.h` (and companion `Node.cpp` semantics)
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller <christopher.mueller@itec.uni-klu.ac.at>
//!            Christian Timmerer <christian.timmerer@itec.uni-klu.ac.at>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!            GPL-2.0-or-later.

use std::sync::Arc;

use crate::prelude::*;

/// Shared namespace string entry matching `adaptive::xml::Namespaces::Entry`.
pub type NamespaceEntry = String;

/// Shared pointer to a namespace string matching `adaptive::xml::Namespaces::Ptr`
/// (`std::shared_ptr<std::string>`).
pub type NamespacePtr = Arc<NamespaceEntry>;

/// Empty string sentinel matching `Node::EmptyString`.
pub const EMPTY_STRING: &str = "";

#[inline]
fn ns_as_str(ns: &Option<NamespacePtr>) -> &str {
    ns.as_deref().map(String::as_str).unwrap_or(EMPTY_STRING)
}

/// XML element attribute (`adaptive::xml::Node::Attribute`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    pub name: String,
    pub value: String,
    pub ns: Option<NamespacePtr>,
}

impl Attribute {
    /// Constructs a new XML attribute with an optional shared namespace.
    pub fn new(
        name: impl Into<String>,
        ns: Option<NamespacePtr>,
        value: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            ns,
        }
    }

    /// Returns the namespace URI string, or `""` when no namespace is set.
    pub fn namespace(&self) -> &str {
        ns_as_str(&self.ns)
    }

    /// Returns `true` if both attribute name and namespace URI match `name` and `ns`.
    pub fn matches(&self, name: &str, ns: &str) -> bool {
        ns_as_str(&self.ns) == ns && self.name == name
    }
}

/// Collection of attributes belonging to a [`Node`] (`Node::Attributes`).
pub type Attributes = Vec<Attribute>;

/// DOM-like XML element node (`adaptive::xml::Node`).
///
/// Mirrors C++ `Node() = delete;` by omitting `Default`; nodes must be
/// constructed with an element name via [`Node::new`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    sub_nodes: Vec<Node>,
    attributes: Attributes,
    name: String,
    ns: Option<NamespacePtr>,
    text: String,
}

impl Node {
    /// Creates a new XML node with the given element `name` and optional namespace `ns`.
    pub fn new(name: impl Into<String>, ns: Option<NamespacePtr>) -> Self {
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

    /// Returns a mutable reference to the child node vector.
    pub fn get_sub_nodes_mut(&mut self) -> &mut Vec<Node> {
        &mut self.sub_nodes
    }

    /// Appends a child node (`Node::addSubNode`).
    pub fn add_sub_node(&mut self, node: Node) {
        self.sub_nodes.push(node);
    }

    /// Returns the element local name (`Node::getName`).
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// Returns the element namespace URI, or `""` if none (`Node::getNamespace`).
    pub fn get_namespace(&self) -> &str {
        ns_as_str(&self.ns)
    }

    /// Returns `true` if an attribute with `key` and empty namespace exists (`Node::hasAttribute(key)`).
    pub fn has_attribute(&self, key: &str) -> bool {
        self.has_attribute_ns(key, EMPTY_STRING)
    }

    /// Returns `true` if an attribute matching `key` and namespace `ns` exists (`Node::hasAttribute(key, ns)`).
    pub fn has_attribute_ns(&self, key: &str, ns: &str) -> bool {
        self.attributes.iter().any(|attr| attr.matches(key, ns))
    }

    /// Appends an attribute with `key`, optional namespace `ns`, and `value` (`Node::addAttribute`).
    pub fn add_attribute(
        &mut self,
        key: impl Into<String>,
        ns: Option<NamespacePtr>,
        value: impl Into<String>,
    ) {
        self.attributes.push(Attribute::new(key, ns, value));
    }

    /// Returns the value of attribute `key` in the empty namespace, or `""` if absent (`Node::getAttributeValue(key)`).
    pub fn get_attribute_value(&self, key: &str) -> &str {
        self.get_attribute_value_ns(key, EMPTY_STRING)
    }

    /// Returns the value of attribute `key` in namespace `ns`, or `""` if absent (`Node::getAttributeValue(key, ns)`).
    pub fn get_attribute_value_ns(&self, key: &str, ns: &str) -> &str {
        self.attributes
            .iter()
            .find(|attr| attr.matches(key, ns))
            .map(|attr| attr.value.as_str())
            .unwrap_or(EMPTY_STRING)
    }

    /// Returns the text content of this node (`Node::getText`).
    pub fn get_text(&self) -> &str {
        &self.text
    }

    /// Replaces the text content of this node (`Node::setText`).
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    /// Returns all attributes attached to this node (`Node::getAttributes`).
    pub fn get_attributes(&self) -> &Attributes {
        &self.attributes
    }

    /// Returns `true` if this node's local name and namespace URI match `name` and `ns` (`Node::matches`).
    pub fn matches(&self, name: &str, ns: &str) -> bool {
        ns_as_str(&self.ns) == ns && self.name == name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_construction_and_identity() {
        let dash_ns = Arc::new("urn:mpeg:dash:schema:mpd:2011".to_string());
        let node = Node::new("MPD", Some(Arc::clone(&dash_ns)));
        assert_eq!(node.get_name(), "MPD");
        assert_eq!(node.get_namespace(), "urn:mpeg:dash:schema:mpd:2011");
        assert!(node.matches("MPD", "urn:mpeg:dash:schema:mpd:2011"));
        assert!(!node.matches("MPD", ""));
        assert!(!node.matches("Period", "urn:mpeg:dash:schema:mpd:2011"));

        let unnamespaced = Node::new("BaseURL", None);
        assert_eq!(unnamespaced.get_namespace(), "");
        assert!(unnamespaced.matches("BaseURL", ""));
    }

    #[test]
    fn sub_nodes_tree_ownership() {
        let mut root = Node::new("MPD", None);
        let mut period = Node::new("Period", None);
        period.add_sub_node(Node::new("AdaptationSet", None));
        root.add_sub_node(period);

        assert_eq!(root.get_sub_nodes().len(), 1);
        assert_eq!(root.get_sub_nodes()[0].get_name(), "Period");
        assert_eq!(root.get_sub_nodes()[0].get_sub_nodes().len(), 1);
        assert_eq!(
            root.get_sub_nodes()[0].get_sub_nodes()[0].get_name(),
            "AdaptationSet"
        );
    }

    #[test]
    fn attributes_lookup_with_and_without_namespace() {
        let xlink_ns = Arc::new("http://www.w3.org/1999/xlink".to_string());
        let mut node = Node::new("SegmentList", None);
        node.add_attribute("timescale", None, "90000");
        node.add_attribute("href", Some(Arc::clone(&xlink_ns)), "seg.m4s");

        assert!(node.has_attribute("timescale"));
        assert!(!node.has_attribute("href"));
        assert!(node.has_attribute_ns("href", "http://www.w3.org/1999/xlink"));

        assert_eq!(node.get_attribute_value("timescale"), "90000");
        assert_eq!(node.get_attribute_value("missing"), "");
        assert_eq!(
            node.get_attribute_value_ns("href", "http://www.w3.org/1999/xlink"),
            "seg.m4s"
        );
        assert_eq!(node.get_attribute_value_ns("href", "other"), "");

        let attrs = node.get_attributes();
        assert_eq!(attrs.len(), 2);
        assert!(attrs[0].matches("timescale", ""));
        assert!(attrs[1].matches("href", "http://www.w3.org/1999/xlink"));
    }

    #[test]
    fn text_content_get_and_set() {
        let mut node = Node::new("BaseURL", None);
        assert_eq!(node.get_text(), "");
        node.set_text("https://cdn.example.com/media/");
        assert_eq!(node.get_text(), "https://cdn.example.com/media/");
    }
}
