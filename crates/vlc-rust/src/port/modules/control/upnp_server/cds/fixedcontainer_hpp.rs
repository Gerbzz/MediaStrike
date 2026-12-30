//! Pure-Rust port of `videolan/vlc` `modules/control/upnp_server/cds/FixedContainer.hpp`
//! (with companion interface/contract types from `Container.hpp`, `Object.hpp`, and `FixedContainer.cpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/control/upnp_server/cds/FixedContainer.hpp`
//! - Copyright © 2024 VLC authors and VideoLAN
//! - Authors: Alaric Senat <alaric@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later when linked in MediaStrike.

use std::sync::{Arc, RwLock};

use crate::prelude::*;

/// XML node within a lightweight DIDL-Lite/UPnP element tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XmlNode {
    /// Child XML element.
    Element(XmlElement),
    /// Text content node.
    Text(String),
}

/// Lightweight XML element mirroring `xml::Element` for CDS metadata serialization.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlElement {
    /// Element tag name (e.g. `"container"`, `"item"`, `"upnp:class"`, `"dc:title"`).
    pub name: String,
    /// Ordered attribute `(name, value)` pairs.
    pub attributes: Vec<(String, String)>,
    /// Ordered child nodes.
    pub children: Vec<XmlNode>,
}

impl XmlElement {
    /// Creates an empty element with the given tag name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attributes: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Sets or updates an attribute on this element.
    pub fn set_attribute(&mut self, key: impl Into<String>, value: impl Into<String>) {
        let key = key.into();
        let value = value.into();
        if let Some((_, existing)) = self.attributes.iter_mut().find(|(k, _)| *k == key) {
            *existing = value;
        } else {
            self.attributes.push((key, value));
        }
    }

    /// Returns the attribute value for `key`, if present.
    pub fn attribute(&self, key: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// Appends a child node to this element.
    pub fn add_child(&mut self, child: XmlNode) {
        self.children.push(child);
    }

    /// Appends a child element to this element.
    pub fn add_child_element(&mut self, child: XmlElement) {
        self.children.push(XmlNode::Element(child));
    }

    /// Returns the first text child's contents if this element contains a text node.
    pub fn text_content(&self) -> Option<&str> {
        self.children.iter().find_map(|node| match node {
            XmlNode::Text(text) => Some(text.as_str()),
            XmlNode::Element(_) => None,
        })
    }

    /// Finds the first direct child element with the given tag name.
    pub fn child_element(&self, name: &str) -> Option<&XmlElement> {
        self.children.iter().find_map(|node| match node {
            XmlNode::Element(el) if el.name == name => Some(el),
            _ => None,
        })
    }
}

/// XML document factory mirroring `xml::Document` creation helpers.
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct XmlDocument;

impl XmlDocument {
    /// Creates an empty [`XmlElement`].
    pub fn create_element(&self, name: impl Into<String>) -> XmlElement {
        XmlElement::new(name)
    }

    /// Creates an [`XmlElement`] containing a single text node.
    pub fn create_element_with_text(
        &self,
        name: impl Into<String>,
        text: impl Into<String>,
    ) -> XmlElement {
        let mut el = XmlElement::new(name);
        el.add_child(self.create_text_node(text));
        el
    }

    /// Creates a text [`XmlNode`].
    pub fn create_text_node(&self, text: impl Into<String>) -> XmlNode {
        XmlNode::Text(text.into())
    }
}

/// CDS object discriminator (`cds::Object::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ObjectType {
    /// Leaf media item (`"item"`).
    Item,
    /// Container holding child objects (`"container"`).
    Container,
}

/// Dynamic medialibrary identifier payload (`cds::Object::ExtraIdData`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct ExtraIdData {
    /// Media library entity identifier.
    pub ml_id: i64,
    /// Serialized parent CDS object identifier.
    pub parent: String,
}

/// Optional dynamic ID context (`cds::Object::ExtraId`).
pub type ExtraId = Option<ExtraIdData>;

/// Pagination parameters for container browsing (`cds::Container::BrowseParams`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct BrowseParams {
    /// Zero-based starting index into the container's children.
    pub offset: u32,
    /// Maximum number of children requested.
    pub requested: u32,
}

/// Pagination result summary (`cds::Container::BrowseStats`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct BrowseStats {
    /// Number of children written into the destination XML element.
    pub result_count: usize,
    /// Total number of children available in the container.
    pub total_matches: usize,
}

/// Shared reference handle corresponding to `cds::FixedContainer::ObjRef`.
pub type ObjRef = Arc<RwLock<dyn CdsObject + Send + Sync>>;

/// Base Content Directory Service object interface (`cds::Object`).
pub trait CdsObject {
    /// Returns the static object identifier.
    fn id(&self) -> i64;

    /// Returns the parent container identifier.
    fn parent_id(&self) -> i64;

    /// Updates the parent container identifier.
    fn set_parent_id(&mut self, parent_id: i64);

    /// Returns the optional display title (`dc:title`).
    fn name(&self) -> Option<&str>;

    /// Returns whether this object is an [`ObjectType::Item`] or [`ObjectType::Container`].
    fn object_type(&self) -> ObjectType;

    /// Appends object-specialization metadata into `dest`.
    fn dump_metadata(&self, dest: &mut XmlElement, extra_id: &ExtraId);

    /// Builds a dynamic object identifier when `extra_id` is present, or `id` otherwise.
    fn get_dynamic_id(&self, extra_id: &ExtraId) -> String {
        match extra_id {
            None => self.id().to_string(),
            Some(extra) => {
                if extra.parent.is_empty() {
                    format!("{}:{}", self.id(), extra.ml_id)
                } else {
                    format!("{}:{}({})", self.id(), extra.ml_id, extra.parent)
                }
            }
        }
    }

    /// Creates the common XML element representation (`<item>` or `<container>`) for this object.
    fn create_object_element(&self, doc: &XmlDocument, extra_id: &ExtraId) -> XmlElement {
        let tag = match self.object_type() {
            ObjectType::Item => "item",
            ObjectType::Container => "container",
        };
        let mut ret = doc.create_element(tag);

        match extra_id {
            Some(extra) => {
                ret.set_attribute("id", self.get_dynamic_id(extra_id));
                ret.set_attribute("parentID", extra.parent.clone());
            }
            None => {
                ret.set_attribute("id", self.id().to_string());
                ret.set_attribute("parentID", self.parent_id().to_string());
            }
        }

        if let Some(title) = self.name() {
            ret.add_child_element(doc.create_element_with_text("dc:title", title));
        }
        ret.set_attribute("restricted", "1");
        ret
    }

    /// Builds the full metadata XML element describing this object.
    fn browse_metadata(&self, doc: &XmlDocument, extra_id: &ExtraId) -> XmlElement {
        let mut ret = self.create_object_element(doc, extra_id);
        self.dump_metadata(&mut ret, extra_id);
        ret
    }
}

/// CDS container interface (`cds::Container`).
pub trait Container: CdsObject {
    /// Iterates over direct children in `[offset, offset + requested)` and appends their
    /// metadata elements to `dest`.
    fn browse_direct_children(
        &self,
        dest: &mut XmlElement,
        params: BrowseParams,
        extra_id: &ExtraId,
    ) -> BrowseStats;
}

/// Simplest Container implementation, fixed in the object hierarchy and listing other objects
/// (`cds::FixedContainer`).
pub struct FixedContainer {
    id: i64,
    parent_id: i64,
    name: Option<String>,
    children: Vec<ObjRef>,
}

impl FixedContainer {
    /// Constructs an empty `FixedContainer`.
    pub fn new(id: i64, parent_id: i64, name: Option<&str>) -> Self {
        Self {
            id,
            parent_id,
            name: name.map(ToOwned::to_owned),
            children: Vec::new(),
        }
    }

    /// Constructs a `FixedContainer` initialized with the given child references.
    ///
    /// Matches upstream constructor semantics where `children` are stored directly without
    /// mutating their existing `parent_id`.
    pub fn with_children<I>(
        id: i64,
        parent_id: i64,
        name: Option<&str>,
        children: I,
    ) -> Self
    where
        I: IntoIterator<Item = ObjRef>,
    {
        Self {
            id,
            parent_id,
            name: name.map(ToOwned::to_owned),
            children: children.into_iter().collect(),
        }
    }

    /// Appends child references to this container and updates each child's `parent_id` to
    /// `self.id`.
    pub fn add_children<I>(&mut self, children: I)
    where
        I: IntoIterator<Item = ObjRef>,
    {
        for child in children {
            if let Ok(mut guard) = child.write() {
                guard.set_parent_id(self.id);
            }
            self.children.push(child);
        }
    }

    /// Fallible variant of [`Self::add_children`] returning [`VlcError::Generic`] if a child
    /// lock is poisoned.
    pub fn try_add_children<I>(&mut self, children: I) -> VlcResult<()>
    where
        I: IntoIterator<Item = ObjRef>,
    {
        for child in children {
            let mut guard = child
                .write()
                .map_err(|_| VlcError::Generic("child lock poisoned".to_owned()))?;
            guard.set_parent_id(self.id);
            drop(guard);
            self.children.push(child);
        }
        Ok(())
    }

    /// Fallible variant of [`Container::browse_direct_children`] that propagates lock errors via
    /// [`VlcResult`].
    pub fn try_browse_direct_children(
        &self,
        dest: &mut XmlElement,
        params: BrowseParams,
        extra_id: &ExtraId,
    ) -> VlcResult<BrowseStats> {
        let total = self.children.len();
        let start = (params.offset as usize).min(total);
        let end = (params.offset as usize)
            .saturating_add(params.requested as usize)
            .min(total);
        let doc = XmlDocument;

        let mut count = 0usize;
        for child_ref in &self.children[start..end] {
            let child = child_ref
                .read()
                .map_err(|_| VlcError::Generic("child lock poisoned".to_owned()))?;
            dest.add_child_element(child.browse_metadata(&doc, extra_id));
            count += 1;
        }

        Ok(BrowseStats {
            result_count: count,
            total_matches: total,
        })
    }

    /// Returns a slice of the child object references held by this container.
    pub fn children(&self) -> &[ObjRef] {
        &self.children
    }

    /// Returns the number of child objects in this container.
    pub fn child_count(&self) -> usize {
        self.children.len()
    }
}

impl CdsObject for FixedContainer {
    fn id(&self) -> i64 {
        self.id
    }

    fn parent_id(&self) -> i64 {
        self.parent_id
    }

    fn set_parent_id(&mut self, parent_id: i64) {
        self.parent_id = parent_id;
    }

    fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    fn object_type(&self) -> ObjectType {
        ObjectType::Container
    }

    fn dump_metadata(&self, dest: &mut XmlElement, _extra_id: &ExtraId) {
        dest.set_attribute("childCount", self.children.len().to_string());
        let doc = XmlDocument;
        dest.add_child_element(doc.create_element_with_text("upnp:class", "object.container"));
    }
}

impl Container for FixedContainer {
    fn browse_direct_children(
        &self,
        dest: &mut XmlElement,
        params: BrowseParams,
        extra_id: &ExtraId,
    ) -> BrowseStats {
        let total = self.children.len();
        let start = (params.offset as usize).min(total);
        let end = (params.offset as usize)
            .saturating_add(params.requested as usize)
            .min(total);
        let doc = XmlDocument;

        let mut count = 0usize;
        for child_ref in &self.children[start..end] {
            if let Ok(child) = child_ref.read() {
                dest.add_child_element(child.browse_metadata(&doc, extra_id));
                count += 1;
            }
        }

        BrowseStats {
            result_count: count,
            total_matches: total,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestItem {
        id: i64,
        parent_id: i64,
        name: Option<String>,
    }

    impl TestItem {
        fn new_ref(id: i64, parent_id: i64, name: Option<&str>) -> ObjRef {
            Arc::new(RwLock::new(Self {
                id,
                parent_id,
                name: name.map(ToOwned::to_owned),
            }))
        }
    }

    impl CdsObject for TestItem {
        fn id(&self) -> i64 {
            self.id
        }

        fn parent_id(&self) -> i64 {
            self.parent_id
        }

        fn set_parent_id(&mut self, parent_id: i64) {
            self.parent_id = parent_id;
        }

        fn name(&self) -> Option<&str> {
            self.name.as_deref()
        }

        fn object_type(&self) -> ObjectType {
            ObjectType::Item
        }

        fn dump_metadata(&self, dest: &mut XmlElement, _extra_id: &ExtraId) {
            let doc = XmlDocument;
            dest.add_child_element(
                doc.create_element_with_text("upnp:class", "object.item.videoItem"),
            );
        }
    }

    #[test]
    fn construct_and_add_children_updates_parent_id() {
        let initial_child = TestItem::new_ref(10, 99, Some("Initial"));
        let mut container = FixedContainer::with_children(1, 0, Some("Root"), [initial_child.clone()]);
        assert_eq!(container.child_count(), 1);
        assert_eq!(initial_child.read().unwrap().parent_id(), 99);

        let added_a = TestItem::new_ref(11, -1, Some("Clip A"));
        let added_b = TestItem::new_ref(12, -1, Some("Clip B"));
        container.add_children([added_a.clone(), added_b.clone()]);

        assert_eq!(container.child_count(), 3);
        assert_eq!(added_a.read().unwrap().parent_id(), 1);
        assert_eq!(added_b.read().unwrap().parent_id(), 1);
    }

    #[test]
    fn dump_metadata_and_dynamic_id_formatting() {
        let c1 = TestItem::new_ref(20, 5, Some("Track 1"));
        let c2 = TestItem::new_ref(21, 5, Some("Track 2"));
        let container = FixedContainer::with_children(5, 0, Some("Music"), [c1, c2]);
        let doc = XmlDocument;

        let static_el = container.browse_metadata(&doc, &None);
        assert_eq!(static_el.name, "container");
        assert_eq!(static_el.attribute("id"), Some("5"));
        assert_eq!(static_el.attribute("parentID"), Some("0"));
        assert_eq!(static_el.attribute("restricted"), Some("1"));
        assert_eq!(static_el.attribute("childCount"), Some("2"));
        assert_eq!(
            static_el.child_element("dc:title").and_then(|e| e.text_content()),
            Some("Music")
        );
        assert_eq!(
            static_el.child_element("upnp:class").and_then(|e| e.text_content()),
            Some("object.container")
        );

        let extra = Some(ExtraIdData {
            ml_id: 42,
            parent: "1:7".to_owned(),
        });
        let dyn_el = container.browse_metadata(&doc, &extra);
        assert_eq!(dyn_el.attribute("id"), Some("5:42(1:7)"));
        assert_eq!(dyn_el.attribute("parentID"), Some("1:7"));
    }

    #[test]
    fn browse_direct_children_pagination_and_bounds() {
        let items: Vec<ObjRef> = (1..=4)
            .map(|idx| TestItem::new_ref(100 + idx, 1, Some(&format!("Item {idx}"))))
            .collect();
        let mut container = FixedContainer::new(1, 0, Some("Library"));
        container.try_add_children(items).unwrap();

        let mut dest = XmlElement::new("DIDL-Lite");
        let stats = container.browse_direct_children(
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
                total_matches: 4,
            }
        );
        assert_eq!(dest.children.len(), 2);
        match &dest.children[0] {
            XmlNode::Element(el) => assert_eq!(el.attribute("id"), Some("102")),
            XmlNode::Text(_) => panic!("expected element node"),
        }
        match &dest.children[1] {
            XmlNode::Element(el) => assert_eq!(el.attribute("id"), Some("103")),
            XmlNode::Text(_) => panic!("expected element node"),
        }

        // Offset past the end and u32::MAX addition must safely return 0 results.
        let mut empty_dest = XmlElement::new("DIDL-Lite");
        let oob_stats = container
            .try_browse_direct_children(
                &mut empty_dest,
                BrowseParams {
                    offset: u32::MAX,
                    requested: 10,
                },
                &None,
            )
            .unwrap();
        assert_eq!(
            oob_stats,
            BrowseStats {
                result_count: 0,
                total_matches: 4,
            }
        );
        assert!(empty_dest.children.is_empty());
    }

    #[test]
    fn nested_fixed_containers_render_hierarchy() {
        let leaf = TestItem::new_ref(50, 2, Some("Movie"));
        let sub = Arc::new(RwLock::new(FixedContainer::new(2, 0, Some("Movies"))));
        sub.write().unwrap().add_children([leaf]);

        let mut root = FixedContainer::new(0, -1, None);
        root.add_children([sub as ObjRef]);

        let doc = XmlDocument;
        let root_meta = root.browse_metadata(&doc, &None);
        assert_eq!(root_meta.attribute("childCount"), Some("1"));
        assert!(root_meta.child_element("dc:title").is_none());

        let mut list_dest = XmlElement::new("DIDL-Lite");
        let stats = root.browse_direct_children(
            &mut list_dest,
            BrowseParams {
                offset: 0,
                requested: 10,
            },
            &None,
        );
        assert_eq!(
            stats,
            BrowseStats {
                result_count: 1,
                total_matches: 1,
            }
        );
        match &list_dest.children[0] {
            XmlNode::Element(el) => {
                assert_eq!(el.name, "container");
                assert_eq!(el.attribute("id"), Some("2"));
                assert_eq!(el.attribute("parentID"), Some("0"));
                assert_eq!(el.attribute("childCount"), Some("1"));
            }
            XmlNode::Text(_) => panic!("expected container element"),
        }
    }
}
