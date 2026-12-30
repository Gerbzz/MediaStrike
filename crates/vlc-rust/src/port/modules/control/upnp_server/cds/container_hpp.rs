//! Pure-Rust port of `videolan/vlc` `modules/control/upnp_server/cds/Container.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/control/upnp_server/cds/Container.hpp` (CDS Container interface)
//! - Copyright © 2024 VLC authors and VideoLAN
//! - Authors: Alaric Senat <alaric@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//! - Spec reference: UPnP AV ContentDirectory v3 Service (`2.2.8 - Container`)

use std::collections::BTreeMap;

use crate::prelude::*;

/// Sorting criteria for medialibrary queries (`vlc_ml_sorting_criteria_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VlcMlSortingCriteria {
    #[default]
    Default = 0,
    Alpha = 1,
    Duration = 2,
    InsertionDate = 3,
    LastModificationDate = 4,
    ReleaseDate = 5,
    FileSize = 6,
    Artist = 7,
    PlayCount = 8,
    Album = 9,
    Filename = 10,
    TrackNumber = 11,
    Rating = 12,
    TrackNumberAlbumReleaseYear = 13,
}

/// Generic parameter set for medialibrary queries (`vlc_ml_query_params_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlQueryParams {
    pub psz_pattern: Option<String>,
    pub i_nb_results: u32,
    pub i_offset: u32,
    pub i_sort: VlcMlSortingCriteria,
    pub b_desc: bool,
    pub b_favorite_only: bool,
    pub b_public_only: bool,
}

/// Default-constructs [`VlcMlQueryParams`] matching `vlc_ml_query_params_create()`.
pub fn vlc_ml_query_params_create() -> VlcMlQueryParams {
    VlcMlQueryParams {
        psz_pattern: None,
        i_nb_results: 0,
        i_offset: 0,
        i_sort: VlcMlSortingCriteria::Default,
        b_desc: false,
        b_favorite_only: false,
        b_public_only: false,
    }
}

/// CDS object kind (`cds::Object::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ObjectType {
    Item,
    Container,
}

/// Dynamic medialibrary identifier metadata (`cds::Object::ExtraIdData`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct ExtraIdData {
    pub ml_id: i64,
    pub parent: String,
}

/// Optional dynamic object ID context (`cds::Object::ExtraId`).
pub type ExtraId = Option<ExtraIdData>;

/// Self-contained XML element node mirroring `xml::Element` operations used by CDS objects.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XmlElement {
    pub tag_name: String,
    pub attributes: BTreeMap<String, String>,
    pub text: Option<String>,
    pub children: Vec<XmlElement>,
}

impl XmlElement {
    /// Creates an empty XML element with the given tag name.
    pub fn new(tag_name: impl Into<String>) -> Self {
        Self {
            tag_name: tag_name.into(),
            attributes: BTreeMap::new(),
            text: None,
            children: Vec::new(),
        }
    }

    /// Creates an XML element containing a text node.
    pub fn with_text(tag_name: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            tag_name: tag_name.into(),
            attributes: BTreeMap::new(),
            text: Some(text.into()),
            children: Vec::new(),
        }
    }

    /// Sets or replaces an attribute on this element (`xml::Element::set_attribute`).
    pub fn set_attribute(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.attributes.insert(name.into(), value.into());
    }

    /// Returns an attribute value by name, if present.
    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).map(String::as_str)
    }

    /// Appends a child element (`xml::Element::add_child`).
    pub fn add_child(&mut self, child: XmlElement) {
        self.children.push(child);
    }

    /// Appends multiple child elements (`xml::Element::add_children`).
    pub fn add_children<I>(&mut self, children: I)
    where
        I: IntoIterator<Item = XmlElement>,
    {
        self.children.extend(children);
    }
}

/// Pagination parameters for CDS `BrowseDirectChildren` (`cds::Container::BrowseParams`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct BrowseParams {
    pub offset: u32,
    pub requested: u32,
}

impl BrowseParams {
    /// Creates a new `BrowseParams` with the given offset and requested count.
    pub const fn new(offset: u32, requested: u32) -> Self {
        Self { offset, requested }
    }

    /// Converts browse pagination parameters into medialibrary query parameters
    /// (`cds::Container::BrowseParams::to_query_params`).
    pub fn to_query_params(&self) -> VlcMlQueryParams {
        let mut query_params = vlc_ml_query_params_create();
        query_params.i_nb_results = self.requested;
        query_params.i_offset = self.offset;
        query_params
    }
}

/// Counts returned from browsing a CDS container's direct children (`cds::Container::BrowseStats`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct BrowseStats {
    pub result_count: usize,
    pub total_matches: usize,
}

impl BrowseStats {
    /// Creates a new `BrowseStats` record.
    pub const fn new(result_count: usize, total_matches: usize) -> Self {
        Self {
            result_count,
            total_matches,
        }
    }
}

/// Base fields and helpers inherited from `cds::Object` by `cds::Container`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ContainerBase {
    pub id: i64,
    pub parent_id: i64,
    pub name: Option<String>,
    pub object_type: ObjectType,
}

impl ContainerBase {
    /// Constructs a container base (`Container(id, parent_id, name)` -> `Object(..., Object::Type::Container)`).
    pub fn new(id: i64, parent_id: i64, name: Option<&str>) -> Self {
        Self {
            id,
            parent_id,
            name: name.map(str::to_owned),
            object_type: ObjectType::Container,
        }
    }

    /// Formats the dynamic CDS object ID (`cds::Object::get_dynamic_id`).
    pub fn get_dynamic_id(&self, extra_id: &ExtraId) -> String {
        match extra_id {
            None => self.id.to_string(),
            Some(extra) => {
                if extra.parent.is_empty() {
                    format!("{}:{}", self.id, extra.ml_id)
                } else {
                    format!("{}:{}({})", self.id, extra.ml_id, extra.parent)
                }
            }
        }
    }

    /// Creates the common XML element representation for this container (`cds::Object::create_object_element`).
    pub fn create_object_element(&self, extra_id: &ExtraId) -> XmlElement {
        let tag = match self.object_type {
            ObjectType::Item => "item",
            ObjectType::Container => "container",
        };
        let mut ret = XmlElement::new(tag);

        match extra_id {
            Some(extra) => {
                ret.set_attribute("id", self.get_dynamic_id(extra_id));
                ret.set_attribute("parentID", extra.parent.clone());
            }
            None => {
                ret.set_attribute("id", self.id.to_string());
                ret.set_attribute("parentID", self.parent_id.to_string());
            }
        }

        if let Some(name) = &self.name {
            ret.add_child(XmlElement::with_text("dc:title", name.clone()));
        }
        ret.set_attribute("restricted", "1");
        ret
    }
}

/// Opaque CDS container interface (`cds::Container`).
///
/// Specs: `http://www.upnp.org/specs/av/UPnP-av-ContentDirectory-v3-Service-20080930.pdf`
/// ("2.2.8 - Container").
pub trait Container {
    /// Returns the inherited `ContainerBase` metadata (`Object` fields with `ObjectType::Container`).
    fn base(&self) -> &ContainerBase;

    /// Returns the container's static CDS ID.
    fn id(&self) -> i64 {
        self.base().id
    }

    /// Returns the container's static parent CDS ID.
    fn parent_id(&self) -> i64 {
        self.base().parent_id
    }

    /// Returns the container's display title, if set.
    fn name(&self) -> Option<&str> {
        self.base().name.as_deref()
    }

    /// Returns the CDS object type (always `ObjectType::Container` for standard containers).
    fn object_type(&self) -> ObjectType {
        self.base().object_type
    }

    /// Goes through all the container children and dumps them into the given XML element.
    fn browse_direct_children(
        &self,
        dest: &mut XmlElement,
        params: BrowseParams,
        extra_id: &ExtraId,
    ) -> BrowseStats;
}

/// Helper converting an optional [`VlcTick`] duration into seconds for CDS metadata consumers.
pub fn container_tick_to_sec(tick: VlcTick) -> Option<i64> {
    if tick == VLC_TICK_INVALID {
        None
    } else {
        Some(sec_from_vlc_tick(tick))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestStaticContainer {
        base: ContainerBase,
        children: Vec<ContainerBase>,
    }

    impl Container for TestStaticContainer {
        fn base(&self) -> &ContainerBase {
            &self.base
        }

        fn browse_direct_children(
            &self,
            dest: &mut XmlElement,
            params: BrowseParams,
            extra_id: &ExtraId,
        ) -> BrowseStats {
            let total_matches = self.children.len();
            let start = (params.offset as usize).min(total_matches);
            let limit = if params.requested == 0 {
                total_matches.saturating_sub(start)
            } else {
                params.requested as usize
            };
            let end = start.saturating_add(limit).min(total_matches);

            for child in &self.children[start..end] {
                dest.add_child(child.create_object_element(extra_id));
            }

            BrowseStats::new(end - start, total_matches)
        }
    }

    #[test]
    fn browse_params_to_query_params_maps_pagination() {
        let params = BrowseParams::new(15, 42);
        let qp = params.to_query_params();

        assert_eq!(qp.i_offset, 15);
        assert_eq!(qp.i_nb_results, 42);
        assert_eq!(qp.i_sort, VlcMlSortingCriteria::Default);
        assert_eq!(qp.psz_pattern, None);
        assert!(!qp.b_desc);
        assert!(!qp.b_favorite_only);
        assert!(!qp.b_public_only);
    }

    #[test]
    fn container_base_dynamic_id_formatting() {
        let base = ContainerBase::new(1, 0, Some("Albums"));
        assert_eq!(base.object_type, ObjectType::Container);
        assert_eq!(base.get_dynamic_id(&None), "1");
        assert_eq!(
            base.get_dynamic_id(&Some(ExtraIdData {
                ml_id: 43,
                parent: String::new(),
            })),
            "1:43"
        );
        assert_eq!(
            base.get_dynamic_id(&Some(ExtraIdData {
                ml_id: 43,
                parent: "0:7".to_string(),
            })),
            "1:43(0:7)"
        );
    }

    #[test]
    fn container_base_creates_xml_element_with_and_without_name() {
        let named = ContainerBase::new(10, 0, Some("Music"));
        let el = named.create_object_element(&None);
        assert_eq!(el.tag_name, "container");
        assert_eq!(el.attribute("id"), Some("10"));
        assert_eq!(el.attribute("parentID"), Some("0"));
        assert_eq!(el.attribute("restricted"), Some("1"));
        assert_eq!(el.children.len(), 1);
        assert_eq!(el.children[0].tag_name, "dc:title");
        assert_eq!(el.children[0].text.as_deref(), Some("Music"));

        let unnamed = ContainerBase::new(11, 10, None);
        let extra = Some(ExtraIdData {
            ml_id: 99,
            parent: "10".to_string(),
        });
        let el_extra = unnamed.create_object_element(&extra);
        assert_eq!(el_extra.attribute("id"), Some("11:99(10)"));
        assert_eq!(el_extra.attribute("parentID"), Some("10"));
        assert!(el_extra.children.is_empty());
    }

    #[test]
    fn container_trait_browse_direct_children_paginates() {
        let container = TestStaticContainer {
            base: ContainerBase::new(1, 0, Some("Root")),
            children: vec![
                ContainerBase::new(2, 1, Some("Video")),
                ContainerBase::new(3, 1, Some("Audio")),
                ContainerBase::new(4, 1, Some("Playlists")),
            ],
        };

        assert_eq!(container.id(), 1);
        assert_eq!(container.parent_id(), 0);
        assert_eq!(container.name(), Some("Root"));
        assert_eq!(container.object_type(), ObjectType::Container);

        let mut didl = XmlElement::new("DIDL-Lite");
        let stats = container.browse_direct_children(&mut didl, BrowseParams::new(1, 2), &None);
        assert_eq!(stats, BrowseStats::new(2, 3));
        assert_eq!(didl.children.len(), 2);
        assert_eq!(didl.children[0].attribute("id"), Some("3"));
        assert_eq!(didl.children[1].attribute("id"), Some("4"));
        assert_eq!(container_tick_to_sec(VLC_TICK_INVALID), None);
        assert_eq!(container_tick_to_sec(vlc_tick_from_sec(5)), Some(5));
    }
}
