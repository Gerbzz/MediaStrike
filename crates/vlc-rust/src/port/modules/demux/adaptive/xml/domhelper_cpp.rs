//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/xml/DOMHelper.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/xml/DOMHelper.cpp` (and `DOMHelper.h` / `Node.h` contracts)
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later.
//!
//! Provides DOM tree lookup helpers (`DOMHelper`) for adaptive streaming XML manifests
//! (e.g., DASH MPD) operating over XML element `Node` trees.

#[allow(unused_imports)]
use crate::prelude::*;

/// An XML attribute attached to a [`Node`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Attribute {
    pub name: String,
    pub value: String,
    pub ns: String,
}

impl Attribute {
    /// Creates a new [`Attribute`] with the given `name`, namespace `ns`, and `value`.
    pub fn new(name: impl Into<String>, ns: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            ns: ns.into(),
        }
    }

    /// Returns `true` if both attribute `name` and namespace `ns` match exactly.
    pub fn matches(&self, name: &str, ns: &str) -> bool {
        self.ns == ns && self.name == name
    }
}

/// An XML DOM element node used by `adaptive::xml::DOMHelper`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    sub_nodes: Vec<Node>,
    attributes: Vec<Attribute>,
    name: String,
    ns: String,
    text: String,
}

impl Node {
    /// Creates a new XML element [`Node`] with `name` and namespace `ns`.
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

    /// Appends a child [`Node`] to this node.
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

    /// Returns `true` if an attribute with `key` and empty namespace exists.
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

    /// Returns the node's text content.
    pub fn get_text(&self) -> &str {
        &self.text
    }

    /// Sets the node's text content.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }

    /// Returns all attributes on this node.
    pub fn get_attributes(&self) -> &[Attribute] {
        &self.attributes
    }

    /// Returns `true` if this node's tag `name` and namespace `ns` match exactly.
    pub fn matches(&self, name: &str, ns: &str) -> bool {
        self.ns == ns && self.name == name
    }
}

/// Static DOM query helpers matching `adaptive::xml::DOMHelper`.
#[derive(Debug, Copy, Clone, Default)]
pub struct DOMHelper;

impl DOMHelper {
    /// Recursively collects descendant elements of `root` matching `(name, ns)`.
    ///
    /// Note: `root` itself is not matched; traversal starts from `root.get_sub_nodes()`.
    /// When `self_contain` is `false`, traversal does not descend into the children of a
    /// matching node; when `self_contain` is `true`, nested matching descendants are also
    /// included.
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

    /// Returns all direct child elements of `root` matching `(name, ns)`.
    pub fn get_child_element_by_tag_name<'a>(
        root: &'a Node,
        name: &str,
        ns: &str,
    ) -> Vec<&'a Node> {
        let mut elements = Vec::new();
        for sub_node in root.get_sub_nodes() {
            if sub_node.matches(name, ns) {
                elements.push(sub_node);
            }
        }
        elements
    }

    /// Recursive helper mirroring `DOMHelper::getElementsByTagName`.
    fn get_elements_by_tag_name<'a>(
        root: &'a Node,
        name: &str,
        ns: &str,
        elements: &mut Vec<&'a Node>,
        self_contain: bool,
    ) {
        if !self_contain && root.matches(name, ns) {
            elements.push(root);
            return;
        }

        if root.matches(name, ns) {
            elements.push(root);
        }

        for sub_node in root.get_sub_nodes() {
            Self::get_elements_by_tag_name(sub_node, name, ns, elements, self_contain);
        }
    }

    /// Returns the first direct child element of `root` matching `(name, ns)`, or `None`.
    pub fn get_first_child_element_by_name<'a>(
        root: &'a Node,
        name: &str,
        ns: &str,
    ) -> Option<&'a Node> {
        for sub_node in root.get_sub_nodes() {
            if sub_node.matches(name, ns) {
                return Some(sub_node);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_sample_tree() -> Node {
        let ns = "urn:mpeg:dash:schema:mpd:2011";
        let mut mpd = Node::new("MPD", ns);
        mpd.add_attribute("type", "", "static");

        let mut period1 = Node::new("Period", ns);
        period1.add_attribute("id", "", "p1");

        let mut nested_period = Node::new("Period", ns);
        nested_period.add_attribute("id", "", "nested");

        let mut adaptation = Node::new("AdaptationSet", ns);
        adaptation.add_attribute("mimeType", "", "video/mp4");
        adaptation.add_sub_node(nested_period);

        period1.add_sub_node(adaptation);

        let mut period2 = Node::new("Period", ns);
        period2.add_attribute("id", "", "p2");

        let mut other_ns_period = Node::new("Period", "urn:example:other");
        other_ns_period.add_attribute("id", "", "other");

        mpd.add_sub_node(period1);
        mpd.add_sub_node(period2);
        mpd.add_sub_node(other_ns_period);
        mpd
    }

    #[test]
    fn test_get_element_by_tag_name_self_contain_toggle() {
        let ns = "urn:mpeg:dash:schema:mpd:2011";
        let mpd = build_sample_tree();

        // self_contain = false stops descending below matched Period "p1"
        let shallow = DOMHelper::get_element_by_tag_name(&mpd, "Period", ns, false);
        let shallow_ids: Vec<&str> = shallow
            .iter()
            .map(|n| n.get_attribute_value("id"))
            .collect();
        assert_eq!(shallow_ids, vec!["p1", "p2"]);

        // self_contain = true recurses inside matched Period "p1" and finds "nested"
        let deep = DOMHelper::get_element_by_tag_name(&mpd, "Period", ns, true);
        let deep_ids: Vec<&str> = deep.iter().map(|n| n.get_attribute_value("id")).collect();
        assert_eq!(deep_ids, vec!["p1", "nested", "p2"]);

        // Root itself is never returned even when querying its own tag name
        let root_query = DOMHelper::get_element_by_tag_name(&mpd, "MPD", ns, true);
        assert!(root_query.is_empty());
    }

    #[test]
    fn test_get_child_element_by_tag_name_only_direct_children() {
        let ns = "urn:mpeg:dash:schema:mpd:2011";
        let mpd = build_sample_tree();

        let children = DOMHelper::get_child_element_by_tag_name(&mpd, "Period", ns);
        let ids: Vec<&str> = children
            .iter()
            .map(|n| n.get_attribute_value("id"))
            .collect();
        assert_eq!(ids, vec!["p1", "p2"]);

        // AdaptationSet is a grandchild of MPD, not a direct child
        let grandchild = DOMHelper::get_child_element_by_tag_name(&mpd, "AdaptationSet", ns);
        assert!(grandchild.is_empty());
    }

    #[test]
    fn test_get_first_child_element_by_name_and_namespace() {
        let ns = "urn:mpeg:dash:schema:mpd:2011";
        let mpd = build_sample_tree();

        let first = DOMHelper::get_first_child_element_by_name(&mpd, "Period", ns)
            .expect("expected first Period child");
        assert_eq!(first.get_attribute_value("id"), "p1");

        let other = DOMHelper::get_first_child_element_by_name(&mpd, "Period", "urn:example:other")
            .expect("expected other-ns Period child");
        assert_eq!(other.get_attribute_value("id"), "other");

        assert!(DOMHelper::get_first_child_element_by_name(&mpd, "Missing", ns).is_none());
    }

    #[test]
    fn test_node_attributes_and_text() {
        let mut node = Node::new("BaseURL", "");
        node.set_text("https://example.invalid/segment.m4s");
        node.add_attribute("availabilityTimeOffset", "urn:ns", "1.5");

        assert_eq!(node.get_name(), "BaseURL");
        assert_eq!(node.get_namespace(), "");
        assert_eq!(node.get_text(), "https://example.invalid/segment.m4s");
        assert!(!node.has_attribute("availabilityTimeOffset"));
        assert!(node.has_attribute_ns("availabilityTimeOffset", "urn:ns"));
        assert_eq!(
            node.get_attribute_value_ns("availabilityTimeOffset", "urn:ns"),
            "1.5"
        );
        assert_eq!(node.get_attribute_value("missing"), "");
    }
}
