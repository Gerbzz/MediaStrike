//! Pure-Rust port of `videolan/vlc` `modules/control/upnp_server/cds/FixedContainer.cpp`
//! (and its companion headers `FixedContainer.hpp`, `Container.hpp`, `Object.hpp`, and
//! `xml_wrapper.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/control/upnp_server/cds/FixedContainer.cpp`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Alaric Senat <alaric@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

use std::fmt::Write as _;
use std::sync::{Arc, Mutex};

/// Shared handle to a CDS object (`cds::FixedContainer::ObjRef` / `std::reference_wrapper<Object>`).
pub type ObjRef = Arc<Mutex<dyn CdsObject + Send>>;

/// Node inside a lightweight pure-Rust XML element tree (replacing `xml::Node` / `libixml`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XmlNode {
    Element(XmlElement),
    Text(String),
}

/// Lightweight pure-Rust XML element (replacing `xml::Element`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlElement {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<XmlNode>,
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

    /// Sets or replaces an attribute on this element (`ixmlElement_setAttribute`).
    pub fn set_attribute(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        let value = value.into();
        if let Some((_, existing)) = self.attributes.iter_mut().find(|(k, _)| *k == name) {
            *existing = value;
        } else {
            self.attributes.push((name, value));
        }
    }

    /// Returns the value of an attribute by name, if present.
    pub fn get_attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// Appends a child XML node (`XmlElement` or `Text`).
    pub fn add_child(&mut self, child: XmlNode) {
        self.children.push(child);
    }

    /// Appends a child `XmlElement` directly (`xml::Element::add_child(Element&&)`).
    pub fn add_element(&mut self, child: XmlElement) {
        self.children.push(XmlNode::Element(child));
    }

    /// Appends multiple child XML nodes in order.
    pub fn add_children<I>(&mut self, children: I)
    where
        I: IntoIterator<Item = XmlNode>,
    {
        self.children.extend(children);
    }

    /// Iterates over direct child elements.
    pub fn child_elements(&self) -> impl Iterator<Item = &XmlElement> {
        self.children.iter().filter_map(|node| match node {
            XmlNode::Element(el) => Some(el),
            XmlNode::Text(_) => None,
        })
    }

    /// Concatenates direct text children of this element.
    pub fn text_content(&self) -> String {
        let mut out = String::new();
        for child in &self.children {
            if let XmlNode::Text(text) = child {
                out.push_str(text);
            }
        }
        out
    }

    /// Serializes this element and its subtree to an XML string.
    pub fn to_xml_string(&self) -> String {
        let mut out = String::new();
        self.write_xml(&mut out);
        out
    }

    fn write_xml(&self, out: &mut String) {
        let _ = write!(out, "<{}", self.name);
        for (k, v) in &self.attributes {
            let _ = write!(out, " {}=\"", k);
            push_xml_escaped(out, v, true);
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
                XmlNode::Text(text) => push_xml_escaped(out, text, false),
            }
        }
        let _ = write!(out, "</{}>", self.name);
    }
}

fn push_xml_escaped(out: &mut String, input: &str, is_attr: bool) {
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if is_attr => out.push_str("&quot;"),
            '\'' if is_attr => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
}

/// Lightweight XML document factory (mirroring `xml::Document`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct XmlDocument {
    pub entry: Option<XmlElement>,
}

impl XmlDocument {
    /// Creates an empty XML document.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a text node (`xml::Document::create_text_node`).
    pub fn create_text_node(&self, text: impl Into<String>) -> XmlNode {
        XmlNode::Text(text.into())
    }

    /// Creates an element (`xml::Document::create_element`).
    pub fn create_element(&self, name: impl Into<String>) -> XmlElement {
        XmlElement::new(name)
    }

    /// Creates an element populated with child nodes.
    pub fn create_element_with<I>(&self, name: impl Into<String>, children: I) -> XmlElement
    where
        I: IntoIterator<Item = XmlNode>,
    {
        let mut el = XmlElement::new(name);
        el.add_children(children);
        el
    }

    /// Sets the root entry element of the document (`xml::Document::set_entry`).
    pub fn set_entry(&mut self, entry: XmlElement) {
        self.entry = Some(entry);
    }

    /// Serializes the document entry to XML if present.
    pub fn to_xml_string(&self) -> Option<String> {
        self.entry.as_ref().map(XmlElement::to_xml_string)
    }
}

/// CDS object kind (`cds::Object::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ObjectType {
    Item,
    Container,
}

/// Optional dynamic MediaLibrary object identifier (`cds::Object::ExtraIdData`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct ExtraIdData {
    pub ml_id: i64,
    pub parent: String,
}

/// Optional extra ID passed during CDS browsing (`cds::Object::ExtraId`).
pub type ExtraId = Option<ExtraIdData>;

/// Common metadata fields shared by every CDS object (`cds::Object`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ObjectMeta {
    pub id: i64,
    pub parent_id: i64,
    pub name: Option<String>,
    pub kind: ObjectType,
}

impl ObjectMeta {
    /// Constructs common CDS object metadata.
    pub fn new(id: i64, parent_id: i64, name: Option<String>, kind: ObjectType) -> Self {
        Self {
            id,
            parent_id,
            name,
            kind,
        }
    }

    /// Builds a dynamic object ID string when an `ExtraId` is provided (`Object::get_dynamic_id`).
    pub fn get_dynamic_id(&self, extra_id: &ExtraId) -> String {
        match extra_id {
            None => self.id.to_string(),
            Some(extra) if !extra.parent.is_empty() => {
                format!("{}:{}({})", self.id, extra.ml_id, extra.parent)
            }
            Some(extra) => format!("{}:{}", self.id, extra.ml_id),
        }
    }

    /// Creates the base `<item>` or `<container>` XML element (`Object::create_object_element`).
    pub fn create_object_element(&self, extra_id: &ExtraId) -> XmlElement {
        let tag = match self.kind {
            ObjectType::Item => "item",
            ObjectType::Container => "container",
        };
        let mut ret = XmlElement::new(tag);

        if let Some(extra) = extra_id {
            ret.set_attribute("id", self.get_dynamic_id(extra_id));
            ret.set_attribute("parentID", extra.parent.clone());
        } else {
            ret.set_attribute("id", self.id.to_string());
            ret.set_attribute("parentID", self.parent_id.to_string());
        }

        if let Some(name) = &self.name {
            let mut title = XmlElement::new("dc:title");
            title.add_child(XmlNode::Text(name.clone()));
            ret.add_element(title);
        }

        ret.set_attribute("restricted", "1");
        ret
    }
}

/// Pagination parameters for container browsing (`cds::Container::BrowseParams`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct BrowseParams {
    pub offset: u32,
    pub requested: u32,
}

/// Browse result counts (`cds::Container::BrowseStats`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct BrowseStats {
    pub result_count: usize,
    pub total_matches: usize,
}

/// Trait implemented by all CDS objects (`cds::Object`).
pub trait CdsObject {
    /// Returns immutable access to this object's base metadata.
    fn meta(&self) -> &ObjectMeta;

    /// Returns mutable access to this object's base metadata.
    fn meta_mut(&mut self) -> &mut ObjectMeta;

    /// Updates `parent_id` (used by `FixedContainer::add_children`).
    fn set_parent_id(&mut self, parent_id: i64) {
        self.meta_mut().parent_id = parent_id;
    }

    /// Creates an XML element describing this object (`Object::browse_metadata`).
    fn browse_metadata(&self, extra_id: &ExtraId) -> XmlElement {
        let mut ret = self.meta().create_object_element(extra_id);
        self.dump_metadata(&mut ret, extra_id);
        ret
    }

    /// Populates specialization-specific metadata into `dest` (`Object::dump_metadata`).
    fn dump_metadata(&self, dest: &mut XmlElement, extra_id: &ExtraId);
}

/// Trait implemented by CDS container objects (`cds::Container`).
pub trait CdsContainer: CdsObject {
    /// Iterates over the container's children according to `params` and appends their
    /// metadata XML elements into `dest` (`Container::browse_direct_children`).
    fn browse_direct_children(
        &self,
        dest: &mut XmlElement,
        params: BrowseParams,
        extra: &ExtraId,
    ) -> BrowseStats;
}

/// Concrete CDS item object (`ObjectType::Item`) for constructing hierarchies and tests.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CdsItem {
    meta: ObjectMeta,
    pub upnp_class: String,
}

impl CdsItem {
    /// Creates a new CDS item with an optional `upnp:class` (defaults to `"object.item"`).
    pub fn new(id: i64, parent_id: i64, name: Option<impl Into<String>>) -> Self {
        Self {
            meta: ObjectMeta::new(id, parent_id, name.map(Into::into), ObjectType::Item),
            upnp_class: "object.item".to_owned(),
        }
    }

    /// Overrides the UPnP class string (e.g. `"object.item.videoItem"`).
    pub fn with_upnp_class(mut self, upnp_class: impl Into<String>) -> Self {
        self.upnp_class = upnp_class.into();
        self
    }

    /// Wraps this item into a shared `ObjRef`.
    pub fn into_shared(self) -> ObjRef {
        Arc::new(Mutex::new(self))
    }
}

impl CdsObject for CdsItem {
    fn meta(&self) -> &ObjectMeta {
        &self.meta
    }

    fn meta_mut(&mut self) -> &mut ObjectMeta {
        &mut self.meta
    }

    fn dump_metadata(&self, dest: &mut XmlElement, _extra_id: &ExtraId) {
        let mut class_el = XmlElement::new("upnp:class");
        class_el.add_child(XmlNode::Text(self.upnp_class.clone()));
        dest.add_element(class_el);
    }
}

/// Simplest CDS container implementation: fixed in the object hierarchy and holding an
/// ordered list of child objects (`cds::FixedContainer`).
#[derive(Clone)]
pub struct FixedContainer {
    meta: ObjectMeta,
    children: Vec<ObjRef>,
}

impl FixedContainer {
    /// Constructs an empty `FixedContainer` (`FixedContainer(id, parent_id, name)`).
    pub fn new(id: i64, parent_id: i64, name: Option<impl Into<String>>) -> Self {
        Self {
            meta: ObjectMeta::new(id, parent_id, name.map(Into::into), ObjectType::Container),
            children: Vec::new(),
        }
    }

    /// Constructs a `FixedContainer` pre-populated with `children`
    /// (`FixedContainer(id, parent_id, name, std::initializer_list<ObjRef>)`).
    pub fn with_children<I>(
        id: i64,
        parent_id: i64,
        name: Option<impl Into<String>>,
        children: I,
    ) -> Self
    where
        I: IntoIterator<Item = ObjRef>,
    {
        Self {
            meta: ObjectMeta::new(id, parent_id, name.map(Into::into), ObjectType::Container),
            children: children.into_iter().collect(),
        }
    }

    /// Appends `children` to this container and updates each child's `parent_id` to
    /// `self.meta.id` (`FixedContainer::add_children`).
    pub fn add_children<I>(&mut self, children: I)
    where
        I: IntoIterator<Item = ObjRef>,
    {
        let self_id = self.meta.id;
        for child in children {
            if let Ok(mut guard) = child.lock() {
                guard.set_parent_id(self_id);
            }
            self.children.push(child);
        }
    }

    /// Returns a slice of the container's child references.
    pub fn children(&self) -> &[ObjRef] {
        &self.children
    }

    /// Returns the number of direct children in this container.
    pub fn child_count(&self) -> usize {
        self.children.len()
    }

    /// Wraps this container into a shared `ObjRef`.
    pub fn into_shared(self) -> ObjRef {
        Arc::new(Mutex::new(self))
    }
}

impl CdsObject for FixedContainer {
    fn meta(&self) -> &ObjectMeta {
        &self.meta
    }

    fn meta_mut(&mut self) -> &mut ObjectMeta {
        &mut self.meta
    }

    /// Sets `childCount` and appends `<upnp:class>object.container</upnp:class>`
    /// (`FixedContainer::dump_metadata`).
    fn dump_metadata(&self, dest: &mut XmlElement, _extra: &ExtraId) {
        dest.set_attribute("childCount", self.children.len().to_string());

        let mut class_el = XmlElement::new("upnp:class");
        class_el.add_child(XmlNode::Text("object.container".to_owned()));
        dest.add_element(class_el);
    }
}

impl CdsContainer for FixedContainer {
    /// Browses direct children within `[offset, offset + requested)` and appends each
    /// child's metadata XML element to `dest` (`FixedContainer::browse_direct_children`).
    fn browse_direct_children(
        &self,
        dest: &mut XmlElement,
        params: BrowseParams,
        extra: &ExtraId,
    ) -> BrowseStats {
        let offset = params.offset as usize;
        let requested = params.requested as usize;
        let limit = offset.saturating_add(requested).min(self.children.len());

        let mut count = 0usize;
        if offset < limit {
            for child in &self.children[offset..limit] {
                let guard = child.lock().unwrap_or_else(|e| e.into_inner());
                dest.add_element(guard.browse_metadata(extra));
                count += 1;
            }
        }

        BrowseStats {
            result_count: count,
            total_matches: self.children.len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dump_metadata_sets_child_count_and_upnp_class() {
        let c1 = FixedContainer::new(10, 0, Some("Video")).into_shared();
        let c2 = FixedContainer::new(20, 0, Some("Audio")).into_shared();
        let root = FixedContainer::with_children(0, -1, Some("Root"), [c1, c2]);

        let el = root.browse_metadata(&None);
        assert_eq!(el.name, "container");
        assert_eq!(el.get_attribute("id"), Some("0"));
        assert_eq!(el.get_attribute("parentID"), Some("-1"));
        assert_eq!(el.get_attribute("restricted"), Some("1"));
        assert_eq!(el.get_attribute("childCount"), Some("2"));

        let titles: Vec<_> = el
            .child_elements()
            .filter(|c| c.name == "dc:title")
            .map(XmlElement::text_content)
            .collect();
        assert_eq!(titles, vec!["Root"]);

        let classes: Vec<_> = el
            .child_elements()
            .filter(|c| c.name == "upnp:class")
            .map(XmlElement::text_content)
            .collect();
        assert_eq!(classes, vec!["object.container"]);
    }

    #[test]
    fn add_children_updates_parent_id_and_appends() {
        let mut root = FixedContainer::new(42, 0, Some("Library"));
        let item_a = CdsItem::new(100, -1, Some("Movie")).into_shared();
        let sub = FixedContainer::new(101, 999, Some("Series")).into_shared();

        root.add_children([Arc::clone(&item_a), Arc::clone(&sub)]);

        assert_eq!(root.child_count(), 2);
        assert_eq!(item_a.lock().unwrap().meta().parent_id, 42);
        assert_eq!(sub.lock().unwrap().meta().parent_id, 42);
    }

    #[test]
    fn browse_direct_children_paginates_and_handles_bounds() {
        let mut root = FixedContainer::new(1, 0, Some("Root"));
        let items: Vec<ObjRef> = (0..5)
            .map(|i| CdsItem::new(10 + i, 0, Some(format!("Item {i}"))).into_shared())
            .collect();
        root.add_children(items);

        let mut dest = XmlElement::new("DIDL-Lite");
        let stats = root.browse_direct_children(
            &mut dest,
            BrowseParams {
                offset: 1,
                requested: 2,
            },
            &None,
        );
        assert_eq!(
            stats,
            BrowseStats {
                result_count: 2,
                total_matches: 5
            }
        );
        let ids: Vec<_> = dest
            .child_elements()
            .filter_map(|e| e.get_attribute("id"))
            .collect();
        assert_eq!(ids, vec!["11", "12"]);

        // Offset past the end and saturating requested must return 0 results without panicking.
        let mut empty_dest = XmlElement::new("DIDL-Lite");
        let oob = root.browse_direct_children(
            &mut empty_dest,
            BrowseParams {
                offset: 10,
                requested: u32::MAX,
            },
            &None,
        );
        assert_eq!(
            oob,
            BrowseStats {
                result_count: 0,
                total_matches: 5
            }
        );
        assert_eq!(empty_dest.children.len(), 0);
    }

    #[test]
    fn dynamic_extra_id_and_xml_serialization_match_upstream() {
        let mut root = FixedContainer::new(3, 0, Some("Music & Podcasts"));
        let track = CdsItem::new(7, 0, Some("Episode <1>"))
            .with_upnp_class("object.item.audioItem")
            .into_shared();
        root.add_children([track]);

        let extra = Some(ExtraIdData {
            ml_id: 55,
            parent: "1:9".to_owned(),
        });
        let mut dest = XmlElement::new("DIDL-Lite");
        let stats = root.browse_direct_children(
            &mut dest,
            BrowseParams {
                offset: 0,
                requested: 10,
            },
            &extra,
        );
        assert_eq!(stats.result_count, 1);

        let child = dest.child_elements().next().unwrap();
        assert_eq!(child.get_attribute("id"), Some("7:55(1:9)"));
        assert_eq!(child.get_attribute("parentID"), Some("1:9"));
        let xml = child.to_xml_string();
        assert!(xml.contains("<dc:title>Episode &lt;1&gt;</dc:title>"));
        assert!(xml.contains("<upnp:class>object.item.audioItem</upnp:class>"));
    }
}
