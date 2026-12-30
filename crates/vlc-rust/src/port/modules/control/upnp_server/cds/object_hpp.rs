//! Pure-Rust port of `videolan/vlc` `modules/control/upnp_server/cds/Object.hpp`
//! (CDS Object interface implementation and lightweight XML DOM representation
//! matching `modules/control/upnp_server/xml_wrapper.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/control/upnp_server/cds/Object.hpp`
//! - Copyright © 2024 VLC authors and VideoLAN
//! - Authors: Alaric Senat <alaric@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//! - Spec reference: UPnP AV ContentDirectory:3 Service ("2.2.2 - Object")

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt::{self, Write as _};

/// CDS object discriminator (`cds::Object::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ObjectType {
    Item,
    Container,
}

impl ObjectType {
    /// Returns the XML element tag name corresponding to this CDS object type.
    pub const fn as_tag_name(self) -> &'static str {
        match self {
            Self::Item => "item",
            Self::Container => "container",
        }
    }
}

/// Optional dynamic medialib identifier context (`cds::Object::ExtraIdData`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct ExtraIdData {
    pub ml_id: i64,
    pub parent: String,
}

impl ExtraIdData {
    /// Creates a new `ExtraIdData` with a medialib ID and parent ID string.
    pub fn new(ml_id: i64, parent: impl Into<String>) -> Self {
        Self {
            ml_id,
            parent: parent.into(),
        }
    }
}

/// Optional extra ID attached when exposing medialib-backed dynamic objects (`cds::Object::ExtraId`).
pub type ExtraId = Option<ExtraIdData>;

/// XML DOM node matching `xml::Node` / `xml::Element`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum XmlNode {
    Element(XmlElement),
    Text(String),
}

/// XML DOM element matching `xml::Element`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XmlElement {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<XmlNode>,
}

impl XmlElement {
    /// Creates a new empty XML element with the given tag name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attributes: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Returns the element's tag name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Sets or updates an attribute value, preserving insertion order.
    pub fn set_attribute(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        let value = value.into();
        if let Some((_, existing)) = self.attributes.iter_mut().find(|(k, _)| *k == name) {
            *existing = value;
        } else {
            self.attributes.push((name, value));
        }
    }

    /// Returns an attribute value by name, if present.
    pub fn get_attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// Returns all attributes as `(name, value)` pairs.
    pub fn attributes(&self) -> &[(String, String)] {
        &self.attributes
    }

    /// Appends a child XML node (`XmlNode::Element` or `XmlNode::Text`).
    pub fn add_child(&mut self, child: XmlNode) {
        self.children.push(child);
    }

    /// Appends a child `XmlElement`.
    pub fn add_element(&mut self, child: XmlElement) {
        self.children.push(XmlNode::Element(child));
    }

    /// Appends a child text node.
    pub fn add_text(&mut self, text: impl Into<String>) {
        self.children.push(XmlNode::Text(text.into()));
    }

    /// Appends multiple child XML nodes in order.
    pub fn add_children(&mut self, children: impl IntoIterator<Item = XmlNode>) {
        self.children.extend(children);
    }

    /// Returns the child nodes of this element.
    pub fn children(&self) -> &[XmlNode] {
        &self.children
    }

    /// Serializes this element and its subtree to an XML string.
    pub fn to_xml_string(&self) -> String {
        let mut out = String::new();
        self.write_xml(&mut out);
        out
    }

    fn write_xml(&self, out: &mut String) {
        let _ = write!(out, "<{}", self.name);
        for (key, val) in &self.attributes {
            out.push(' ');
            out.push_str(key);
            out.push_str("=\"");
            write_escaped_attr(out, val);
            out.push('"');
        }
        if self.children.is_empty() {
            out.push_str("/>");
            return;
        }
        out.push('>');
        for child in &self.children {
            match child {
                XmlNode::Element(el) => el.write_xml(out),
                XmlNode::Text(text) => write_escaped_text(out, text),
            }
        }
        let _ = write!(out, "</{}>", self.name);
    }
}

impl fmt::Display for XmlElement {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_xml_string())
    }
}

/// XML DOM document matching `xml::Document`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct XmlDocument {
    entry: Option<XmlElement>,
}

impl XmlDocument {
    /// Creates an empty XML document.
    pub fn new() -> Self {
        Self { entry: None }
    }

    /// Creates a text node (`xml::Document::create_text_node`).
    pub fn create_text_node(&self, text: impl Into<String>) -> XmlNode {
        XmlNode::Text(text.into())
    }

    /// Creates an element node (`xml::Document::create_element`).
    pub fn create_element(&self, name: impl Into<String>) -> XmlElement {
        XmlElement::new(name)
    }

    /// Creates an element node populated with child nodes (`xml::Document::create_element(name, children...)`).
    pub fn create_element_with_children(
        &self,
        name: impl Into<String>,
        children: impl IntoIterator<Item = XmlNode>,
    ) -> XmlElement {
        let mut el = self.create_element(name);
        el.add_children(children);
        el
    }

    /// Sets the root entry element of the document (`xml::Document::set_entry`).
    pub fn set_entry(&mut self, entry: XmlElement) {
        self.entry = Some(entry);
    }

    /// Returns a reference to the document's root entry element, if set.
    pub fn entry(&self) -> Option<&XmlElement> {
        self.entry.as_ref()
    }

    /// Serializes the document entry to an XML string (`xml::Document::to_wrapped_cstr`).
    pub fn to_xml_string(&self) -> String {
        self.entry
            .as_ref()
            .map(XmlElement::to_xml_string)
            .unwrap_or_default()
    }
}

fn write_escaped_text(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(ch),
        }
    }
}

fn write_escaped_attr(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
}

/// Base CDS object metadata descriptor (`cds::Object`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Object {
    pub id: i64,
    pub parent_id: i64,
    pub name: Option<String>,
    pub object_type: ObjectType,
}

impl Object {
    /// Constructs a new `Object` (`cds::Object::Object`).
    pub fn new(
        id: i64,
        parent_id: i64,
        name: Option<impl Into<String>>,
        object_type: ObjectType,
    ) -> Self {
        Self {
            id,
            parent_id,
            name: name.map(Into::into),
            object_type,
        }
    }

    /// Builds the common XML representation of a CDS object (`cds::Object::create_object_element`).
    pub fn create_object_element(&self, doc: &XmlDocument, extra_id: &ExtraId) -> XmlElement {
        let mut ret = doc.create_element(self.object_type.as_tag_name());

        if let Some(extra) = extra_id {
            ret.set_attribute("id", self.get_dynamic_id(extra_id));
            ret.set_attribute("parentID", extra.parent.as_str());
        } else {
            ret.set_attribute("id", self.id.to_string());
            ret.set_attribute("parentID", self.parent_id.to_string());
        }

        if let Some(name) = &self.name {
            let title = doc.create_element_with_children(
                "dc:title",
                [doc.create_text_node(name.as_str())],
            );
            ret.add_element(title);
        }

        ret.set_attribute("restricted", "1");
        ret
    }

    /// Builds an object ID string based on the optional medialib `ExtraId` (`cds::Object::get_dynamic_id`).
    ///
    /// Some objects have a changing ID based on the medialib ID they expose; for example,
    /// `"1:3"` or `"1:43"` are both valid and expose different contents through the same
    /// object tied to base ID `"1"`.
    pub fn get_dynamic_id(&self, extra_id: &ExtraId) -> String {
        let Some(extra) = extra_id else {
            return self.id.to_string();
        };

        if !extra.parent.is_empty() {
            format!("{}:{}({})", self.id, extra.ml_id, extra.parent)
        } else {
            format!("{}:{}", self.id, extra.ml_id)
        }
    }

    /// Creates an XML element describing this object and invokes `dump_fn` to populate
    /// specialization-specific metadata (`cds::Object::browse_metadata`).
    pub fn browse_metadata_with<F>(
        &self,
        doc: &XmlDocument,
        extra_id: &ExtraId,
        dump_fn: F,
    ) -> XmlElement
    where
        F: FnOnce(&mut XmlElement, &ExtraId),
    {
        let mut ret = self.create_object_element(doc, extra_id);
        dump_fn(&mut ret, extra_id);
        ret
    }
}

/// Trait representing specialized CDS objects deriving from `cds::Object`.
pub trait CdsObject {
    /// Returns the base `Object` descriptor.
    fn base(&self) -> &Object;

    /// Dumps specialization-specific metadata into `dest` (`cds::Object::dump_metadata`).
    fn dump_metadata(&self, doc: &XmlDocument, dest: &mut XmlElement, extra_id: &ExtraId);

    /// Creates an XML element describing the object (`cds::Object::browse_metadata`).
    fn browse_metadata(&self, doc: &XmlDocument, extra_id: &ExtraId) -> XmlElement {
        let mut ret = self.create_object_element(doc, extra_id);
        self.dump_metadata(doc, &mut ret, extra_id);
        ret
    }

    /// Utility function to create the common XML representation (`cds::Object::create_object_element`).
    fn create_object_element(&self, doc: &XmlDocument, extra_id: &ExtraId) -> XmlElement {
        self.base().create_object_element(doc, extra_id)
    }

    /// Builds an object ID based on the optional extra ID (`cds::Object::get_dynamic_id`).
    fn get_dynamic_id(&self, extra_id: &ExtraId) -> String {
        self.base().get_dynamic_id(extra_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestItem {
        base: Object,
        upnp_class: &'static str,
    }

    impl CdsObject for TestItem {
        fn base(&self) -> &Object {
            &self.base
        }

        fn dump_metadata(&self, doc: &XmlDocument, dest: &mut XmlElement, _extra_id: &ExtraId) {
            let class_el = doc.create_element_with_children(
                "upnp:class",
                [doc.create_text_node(self.upnp_class)],
            );
            dest.add_element(class_el);
        }
    }

    #[test]
    fn create_item_element_without_extra_id() {
        let doc = XmlDocument::new();
        let obj = Object::new(42, 7, Some("Sample Track"), ObjectType::Item);
        let el = obj.create_object_element(&doc, &None);

        assert_eq!(el.name(), "item");
        assert_eq!(el.get_attribute("id"), Some("42"));
        assert_eq!(el.get_attribute("parentID"), Some("7"));
        assert_eq!(el.get_attribute("restricted"), Some("1"));
        assert_eq!(
            el.to_xml_string(),
            "<item id=\"42\" parentID=\"7\" restricted=\"1\"><dc:title>Sample Track</dc:title></item>"
        );
    }

    #[test]
    fn create_container_element_with_extra_id_and_none_name() {
        let doc = XmlDocument::new();
        let obj = Object::new(1, 0, None::<&str>, ObjectType::Container);
        let extra = Some(ExtraIdData::new(43, "0:1"));
        let el = obj.create_object_element(&doc, &extra);

        assert_eq!(el.name(), "container");
        assert_eq!(el.get_attribute("id"), Some("1:43(0:1)"));
        assert_eq!(el.get_attribute("parentID"), Some("0:1"));
        assert_eq!(el.get_attribute("restricted"), Some("1"));
        assert!(el.children().is_empty());
        assert_eq!(
            el.to_xml_string(),
            "<container id=\"1:43(0:1)\" parentID=\"0:1\" restricted=\"1\"/>"
        );
    }

    #[test]
    fn get_dynamic_id_handles_empty_and_non_empty_parent() {
        let obj = Object::new(1, 0, Some("Albums"), ObjectType::Container);

        assert_eq!(obj.get_dynamic_id(&None), "1");
        assert_eq!(
            obj.get_dynamic_id(&Some(ExtraIdData::new(3, ""))),
            "1:3"
        );
        assert_eq!(
            obj.get_dynamic_id(&Some(ExtraIdData::new(43, "root"))),
            "1:43(root)"
        );
    }

    #[test]
    fn browse_metadata_runs_dump_metadata_and_escapes_xml() {
        let mut doc = XmlDocument::new();
        let item = TestItem {
            base: Object::new(10, 2, Some("Rock & <Roll>"), ObjectType::Item),
            upnp_class: "object.item.audioItem.musicTrack",
        };

        let el = item.browse_metadata(&doc, &None);
        doc.set_entry(el);

        assert_eq!(
            doc.to_xml_string(),
            "<item id=\"10\" parentID=\"2\" restricted=\"1\"><dc:title>Rock &amp; &lt;Roll&gt;</dc:title><upnp:class>object.item.audioItem.musicTrack</upnp:class></item>"
        );
    }
}
