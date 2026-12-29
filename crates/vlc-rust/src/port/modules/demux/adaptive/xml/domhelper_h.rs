//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/xml/DOMHelper.h`
//! (with `DOMHelper.cpp` / `Node.h` traversal semantics).
//!
//! Upstream provenance:
//! - Original file: `modules/demux/adaptive/xml/DOMHelper.h`
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!   / compatible with `GPL-2.0-or-later`.

#[allow(unused_imports)]
use crate::prelude::*;

/// An XML attribute attached to a [`Node`] (mirrors `adaptive::xml::Node::Attribute`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Attribute {
    pub name: String,
    pub value: String,
    pub ns: String,
}

impl Attribute {
    /// Creates a new XML attribute with name, namespace URI, and value.
    pub fn new(
        name: impl Into<String>,
        ns: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            ns: ns.into(),
        }
    }

    /// Returns `true` if this attribute matches both `name` and namespace `ns`.
    pub fn matches(&self, name: &str, ns: &str) -> bool {
        self.ns == ns && self.name == name
    }
}

/// An XML DOM element node (self-contained mirror of `adaptive::xml::Node`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Node {
    sub_nodes: Vec<Node>,
    attributes: Vec<Attribute>,
    name: String,
    ns: String,
    text: String,
}

impl Node {
    /// Creates a new XML node with the given tag `name` and namespace `ns`.
    pub fn new(name: impl Into<String>, ns: impl Into<String>) -> Self {
        Self {
            sub_nodes: Vec::new(),
            attributes: Vec::new(),
            name: name.into(),
            ns: ns.into(),
            text: String::new(),
        }
    }

    /// Returns a slice of direct child nodes.
    pub fn get_sub_nodes(&self) -> &[Node] {
        &self.sub_nodes
    }

    /// Returns a mutable reference to the vector of direct child nodes.
    pub fn get_sub_nodes_mut(&mut self) -> &mut Vec<Node> {
        &mut self.sub_nodes
    }

    /// Appends a child node to this node.
    pub fn add_sub_node(&mut self, node: Node) {
        self.sub_nodes.push(node);
    }

    /// Returns the element tag name.
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// Returns the element namespace URI (empty string if none).
    pub fn get_namespace(&self) -> &str {
        &self.ns
    }

    /// Returns `true` if an attribute with `key` in the empty namespace exists.
    pub fn has_attribute(&self, key: &str) -> bool {
        self.has_attribute_ns(key, "")
    }

    /// Returns `true` if an attribute with `key` and namespace `ns` exists.
    pub fn has_attribute_ns(&self, key: &str, ns: &str) -> bool {
        self.attributes.iter().any(|a| a.matches(key, ns))
    }

    /// Adds an attribute to this node.
    pub fn add_attribute(
        &mut self,
        key: impl Into<String>,
        ns: impl Into<String>,
        value: impl Into<String>,
    ) {
        self.attributes.push(Attribute::new(key, ns, value));
    }

    /// Returns the value of attribute `key` in the empty namespace, or `""` if absent.
    pub fn get_attribute_value(&self, key: &str) -> &str {
        self.get_attribute_value_ns(key, "")
    }

    /// Returns the value of attribute `key` in namespace `ns`, or `""` if absent.
    pub fn get_attribute_value_ns(&self, key: &str, ns: &str) -> &str {
        self.attributes
            .iter()
            .find(|a| a.matches(key, ns))
            .map(|a| a.value.as_str())
            .unwrap_or("")
    }

    /// Returns the text content of this node.
    pub fn get_text(&self) -> &str {
        &self.text
    }

    /// Sets the text content of this node.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    /// Returns a slice of all attributes on this node.
    pub fn get_attributes(&self) -> &[Attribute] {
        &self.attributes
    }

    /// Returns `true` if this node matches both `name` and namespace `ns`.
    pub fn matches(&self, name: &str, ns: &str) -> bool {
        self.ns == ns && self.name == name
    }
}

/// Static XML DOM query helpers (`adaptive::xml::DOMHelper`).
#[derive(Debug, Copy, Clone, Default)]
pub struct DOMHelper;

/// Idiomatic PascalCase alias for [`DOMHelper`].
pub type DomHelper = DOMHelper;

impl DOMHelper {
    /// Recursively searches descendants of `root` for elements matching `name` and `ns`.
    ///
    /// `root` itself is not tested; traversal begins with `root`'s direct children.
    /// When `self_contain` is `false`, recursion stops at each matching element rather than
    /// descending into its children. When `self_contain` is `true`, matching elements'
    /// subtrees continue to be searched.
    pub fn get_element_by_tag_name<'a>(
        root: &'a Node,
        name: &str,
        ns: &str,
        self_contain: bool,
    ) -> Vec<&'a Node> {
        let mut elements = Vec::new();
        for sub_node in root.get_sub_nodes() {
            Self::get_elements_by_tag_name(sub_node, name, ns, &mut elements, self_contain);
        }
        elements
    }

    /// Returns all direct child elements of `root` matching `name` and `ns`.
    pub fn get_child_element_by_tag_name<'a>(
        root: &'a Node,
        name: &str,
        ns: &str,
    ) -> Vec<&'a Node> {
        root.get_sub_nodes()
            .iter()
            .filter(|sub_node| sub_node.matches(name, ns))
            .collect()
    }

    /// Returns the first direct child element of `root` matching `name` and `ns`, if any.
    pub fn get_first_child_element_by_name<'a>(
        root: &'a Node,
        name: &str,
        ns: &str,
    ) -> Option<&'a Node> {
        root.get_sub_nodes()
            .iter()
            .find(|sub_node| sub_node.matches(name, ns))
    }

    fn get_elements_by_tag_name<'a>(
        node: &'a Node,
        name: &str,
        ns: &str,
        elements: &mut Vec<&'a Node>,
        self_contain: bool,
    ) {
        if !self_contain && node.matches(name, ns) {
            elements.push(node);
            return;
        }

        if node.matches(name, ns) {
            elements.push(node);
        }

        for sub_node in node.get_sub_nodes() {
            Self::get_elements_by_tag_name(sub_node, name, ns, elements, self_contain);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DASH_NS: &str = "urn:mpeg:dash:schema:mpd:2011";

    fn build_sample_tree() -> Node {
        let mut root = Node::new("SegmentList", DASH_NS);

        let mut outer = Node::new("SegmentList", DASH_NS);
        outer.set_text("outer");

        let mut nested = Node::new("SegmentList", DASH_NS);
        nested.set_text("nested");
        outer.add_sub_node(nested);

        let mut other_ns = Node::new("SegmentURL", "urn:example:other");
        other_ns.set_text("other-ns");

        let mut seg1 = Node::new("SegmentURL", DASH_NS);
        seg1.set_text("seg1");
        seg1.add_attribute("media", "", "seg1.m4s");

        let mut seg2 = Node::new("SegmentURL", DASH_NS);
        seg2.set_text("seg2");

        let mut wrapper = Node::new("Wrapper", DASH_NS);
        let mut deep_seg = Node::new("SegmentURL", DASH_NS);
        deep_seg.set_text("deep-seg");
        wrapper.add_sub_node(deep_seg);

        root.add_sub_node(outer);
        root.add_sub_node(other_ns);
        root.add_sub_node(seg1);
        root.add_sub_node(seg2);
        root.add_sub_node(wrapper);
        root
    }

    #[test]
    fn test_get_element_by_tag_name_self_contain_false_stops_recursion() {
        let root = build_sample_tree();
        let found = DOMHelper::get_element_by_tag_name(&root, "SegmentList", DASH_NS, false);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].get_text(), "outer");
    }

    #[test]
    fn test_get_element_by_tag_name_self_contain_true_includes_nested() {
        let root = build_sample_tree();
        let found = DOMHelper::get_element_by_tag_name(&root, "SegmentList", DASH_NS, true);
        let texts: Vec<&str> = found.iter().map(|n| n.get_text()).collect();
        assert_eq!(texts, vec!["outer", "nested"]);

        let all_segs = DOMHelper::get_element_by_tag_name(&root, "SegmentURL", DASH_NS, true);
        let seg_texts: Vec<&str> = all_segs.iter().map(|n| n.get_text()).collect();
        assert_eq!(seg_texts, vec!["seg1", "seg2", "deep-seg"]);
    }

    #[test]
    fn test_get_child_element_by_tag_name_respects_namespace_and_depth() {
        let root = build_sample_tree();
        let direct = DOMHelper::get_child_element_by_tag_name(&root, "SegmentURL", DASH_NS);
        let texts: Vec<&str> = direct.iter().map(|n| n.get_text()).collect();
        assert_eq!(texts, vec!["seg1", "seg2"]);
    }

    #[test]
    fn test_get_first_child_element_by_name_returns_first_or_none() {
        let root = build_sample_tree();
        let first = DOMHelper::get_first_child_element_by_name(&root, "SegmentURL", DASH_NS)
            .expect("expected first matching SegmentURL child");
        assert_eq!(first.get_text(), "seg1");
        assert!(first.has_attribute("media"));
        assert_eq!(first.get_attribute_value("media"), "seg1.m4s");

        let missing = DOMHelper::get_first_child_element_by_name(&root, "NonExistent", DASH_NS);
        assert!(missing.is_none());
    }
}
