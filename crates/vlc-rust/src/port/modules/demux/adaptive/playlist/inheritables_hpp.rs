//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/Inheritables.hpp`.
//!
//! Preserves upstream LGPL-2.1-or-later / GPL-2.0-or-later provenance:
//! Copyright (C) 2016-2020 VideoLabs, VLC authors and VideoLAN.
//!
//! Models inheritable adaptive-streaming playlist attributes (`AbstractAttr`,
//! `AttrsNode`, `AttrWrapper`, `TimescaleAttr`, `DurationAttr`, and segment
//! container nodes) along with the canonical-root path-matching inheritance
//! algorithm from `Inheritables.cpp` and `Timescale` conversions from `Time.hpp`.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::marker::PhantomData;
use std::ops::Deref;
use std::rc::{Rc, Weak};

use crate::prelude::*;

/// Scaled media timestamp (`adaptive::stime_t`).
pub type STime = i64;
pub type stime_t = STime;

/// Media timescale (`adaptive::Timescale` from `modules/demux/adaptive/Time.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale {
    scale: u64,
}

impl Timescale {
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    pub const fn is_valid(self) -> bool {
        self.scale != 0
    }

    pub const fn as_u64(self) -> u64 {
        self.scale
    }

    /// Converts scaled time `t` to `VlcTick` microseconds.
    pub const fn to_time(self, t: STime) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        let s = self.scale as i128;
        let t128 = t as i128;
        let v = t128 / s;
        let r = t128 % s;
        (v * (CLOCK_FREQ as i128) + r * (CLOCK_FREQ as i128) / s) as VlcTick
    }

    /// Converts `VlcTick` microseconds to scaled time.
    pub const fn to_scaled(self, t: VlcTick) -> STime {
        let s = self.scale as i128;
        let t128 = t as i128;
        let freq = CLOCK_FREQ as i128;
        let v = t128 / freq;
        let r = t128 % freq;
        (v * s + r * s / freq) as STime
    }
}

impl From<u64> for Timescale {
    fn from(scale: u64) -> Self {
        Self::new(scale)
    }
}

impl From<Timescale> for u64 {
    fn from(ts: Timescale) -> Self {
        ts.scale
    }
}

/// Discriminator for inheritable playlist attributes (`AbstractAttr::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AttrType {
    #[default]
    None,
    Playlist,
    SegmentInformation,
    SegmentList,
    SegmentBase,
    SegmentTemplate,
    Timescale,
    Timeline,
    Duration,
    StartNumber,
    AvailabilityTimeOffset,
    AvailabilityTimeComplete,
}

pub type AbstractAttrType = AttrType;

/// Common interface implemented by all inheritable playlist attributes (`AbstractAttr`).
pub trait AbstractAttr {
    fn get_type(&self) -> AttrType;

    fn is_valid(&self) -> bool {
        true
    }

    fn set_parent_node(&mut self, parent: Option<&AttrsNode>);

    fn parent_node(&self) -> Option<AttrsNode>;

    fn same_type(&self, other: &dyn AbstractAttr) -> bool {
        self.get_type() == other.get_type()
    }
}

/// Compile-time type tag associating an `AttrWrapper` specialization with an `AttrType`.
pub trait AttrTypeTag {
    const ATTR_TYPE: AttrType;
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct AvailabilityTimeOffsetTag;
impl AttrTypeTag for AvailabilityTimeOffsetTag {
    const ATTR_TYPE: AttrType = AttrType::AvailabilityTimeOffset;
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct AvailabilityTimeCompleteTag;
impl AttrTypeTag for AvailabilityTimeCompleteTag {
    const ATTR_TYPE: AttrType = AttrType::AvailabilityTimeComplete;
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct StartNumberTag;
impl AttrTypeTag for StartNumberTag {
    const ATTR_TYPE: AttrType = AttrType::StartNumber;
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct TimescaleTag;
impl AttrTypeTag for TimescaleTag {
    const ATTR_TYPE: AttrType = AttrType::Timescale;
}

#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct DurationTag;
impl AttrTypeTag for DurationTag {
    const ATTR_TYPE: AttrType = AttrType::Duration;
}

/// Generic typed attribute wrapper (`AttrWrapper<e, T>`).
#[derive(Debug, Clone)]
pub struct AttrWrapper<Tag: AttrTypeTag, T> {
    value: T,
    parent_node: Option<Weak<RefCell<AttrsNodeInner>>>,
    _tag: PhantomData<Tag>,
}

impl<Tag: AttrTypeTag, T> AttrWrapper<Tag, T> {
    pub fn new(value: T) -> Self {
        Self {
            value,
            parent_node: None,
            _tag: PhantomData,
        }
    }

    pub fn value(&self) -> &T {
        &self.value
    }

    pub fn into_value(self) -> T {
        self.value
    }
}

impl<Tag: AttrTypeTag, T: PartialEq> PartialEq for AttrWrapper<Tag, T> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<Tag: AttrTypeTag, T: Eq> Eq for AttrWrapper<Tag, T> {}

impl<Tag: AttrTypeTag, T> Deref for AttrWrapper<Tag, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.value
    }
}

impl<Tag: AttrTypeTag, T> AbstractAttr for AttrWrapper<Tag, T> {
    fn get_type(&self) -> AttrType {
        Tag::ATTR_TYPE
    }

    fn set_parent_node(&mut self, parent: Option<&AttrsNode>) {
        self.parent_node = parent.map(AttrsNode::downgrade);
    }

    fn parent_node(&self) -> Option<AttrsNode> {
        self.parent_node
            .as_ref()
            .and_then(Weak::upgrade)
            .map(AttrsNode)
    }
}

pub type AvailabilityTimeOffsetAttr = AttrWrapper<AvailabilityTimeOffsetTag, VlcTick>;
pub type AvailabilityTimeCompleteAttr = AttrWrapper<AvailabilityTimeCompleteTag, bool>;
pub type StartnumberAttr = AttrWrapper<StartNumberTag, u64>;

/// Timescale attribute (`TimescaleAttr`), valid only when `scale != 0`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimescaleAttr {
    inner: AttrWrapper<TimescaleTag, Timescale>,
}

impl TimescaleAttr {
    pub fn new(value: Timescale) -> Self {
        Self {
            inner: AttrWrapper::new(value),
        }
    }

    pub fn value(&self) -> &Timescale {
        self.inner.value()
    }
}

impl Deref for TimescaleAttr {
    type Target = Timescale;

    fn deref(&self) -> &Self::Target {
        self.inner.value()
    }
}

impl AbstractAttr for TimescaleAttr {
    fn get_type(&self) -> AttrType {
        AttrType::Timescale
    }

    fn is_valid(&self) -> bool {
        self.inner.value().is_valid()
    }

    fn set_parent_node(&mut self, parent: Option<&AttrsNode>) {
        self.inner.set_parent_node(parent);
    }

    fn parent_node(&self) -> Option<AttrsNode> {
        self.inner.parent_node()
    }
}

/// Duration attribute (`DurationAttr`), valid only when `value > 0`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DurationAttr {
    inner: AttrWrapper<DurationTag, STime>,
}

impl DurationAttr {
    pub fn new(value: STime) -> Self {
        Self {
            inner: AttrWrapper::new(value),
        }
    }

    pub fn value(&self) -> &STime {
        self.inner.value()
    }
}

impl Deref for DurationAttr {
    type Target = STime;

    fn deref(&self) -> &Self::Target {
        self.inner.value()
    }
}

impl AbstractAttr for DurationAttr {
    fn get_type(&self) -> AttrType {
        AttrType::Duration
    }

    fn is_valid(&self) -> bool {
        *self.inner.value() > 0
    }

    fn set_parent_node(&mut self, parent: Option<&AttrsNode>) {
        self.inner.set_parent_node(parent);
    }

    fn parent_node(&self) -> Option<AttrsNode> {
        self.inner.parent_node()
    }
}

/// Forward-declared segment container node types from `Inheritables.hpp`.
macro_rules! define_segment_node_wrapper {
    ($name:ident, $variant:ident, $attr_type:expr, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone)]
        pub struct $name {
            node: AttrsNode,
        }

        impl $name {
            pub fn new(parent: Option<&AttrsNode>) -> Self {
                Self {
                    node: AttrsNode::new($attr_type, parent),
                }
            }

            pub fn from_node(node: AttrsNode) -> Option<Self> {
                if node.get_type() == $attr_type {
                    Some(Self { node })
                } else {
                    None
                }
            }

            pub fn node(&self) -> &AttrsNode {
                &self.node
            }
        }

        impl Deref for $name {
            type Target = AttrsNode;

            fn deref(&self) -> &Self::Target {
                &self.node
            }
        }

        impl AbstractAttr for $name {
            fn get_type(&self) -> AttrType {
                self.node.get_type()
            }

            fn is_valid(&self) -> bool {
                self.node.is_valid()
            }

            fn set_parent_node(&mut self, parent: Option<&AttrsNode>) {
                self.node.set_parent_node(parent);
            }

            fn parent_node(&self) -> Option<AttrsNode> {
                self.node.parent_node()
            }
        }

        impl From<$name> for Attr {
            fn from(value: $name) -> Self {
                Attr::$variant(value)
            }
        }
    };
}

define_segment_node_wrapper!(
    SegmentTimeline,
    SegmentTimeline,
    AttrType::Timeline,
    "Forward-declared `SegmentTimeline` playlist attribute node."
);
define_segment_node_wrapper!(
    SegmentTemplate,
    SegmentTemplate,
    AttrType::SegmentTemplate,
    "Forward-declared `SegmentTemplate` playlist attribute node."
);
define_segment_node_wrapper!(
    SegmentList,
    SegmentList,
    AttrType::SegmentList,
    "Forward-declared `SegmentList` playlist attribute node."
);
define_segment_node_wrapper!(
    SegmentBase,
    SegmentBase,
    AttrType::SegmentBase,
    "Forward-declared `SegmentBase` playlist attribute node."
);

/// Tagged attribute stored inside an `AttrsNode`'s property list.
#[derive(Debug, Clone)]
pub enum Attr {
    Node(AttrsNode),
    Timescale(TimescaleAttr),
    Duration(DurationAttr),
    StartNumber(StartnumberAttr),
    AvailabilityTimeOffset(AvailabilityTimeOffsetAttr),
    AvailabilityTimeComplete(AvailabilityTimeCompleteAttr),
    SegmentTimeline(SegmentTimeline),
    SegmentTemplate(SegmentTemplate),
    SegmentList(SegmentList),
    SegmentBase(SegmentBase),
}

impl Attr {
    pub fn as_attrs_node(&self) -> Option<&AttrsNode> {
        match self {
            Self::Node(n) => Some(n),
            Self::SegmentTimeline(s) => Some(&s.node),
            Self::SegmentTemplate(s) => Some(&s.node),
            Self::SegmentList(s) => Some(&s.node),
            Self::SegmentBase(s) => Some(&s.node),
            Self::Timescale(_)
            | Self::Duration(_)
            | Self::StartNumber(_)
            | Self::AvailabilityTimeOffset(_)
            | Self::AvailabilityTimeComplete(_) => None,
        }
    }
}

impl AbstractAttr for Attr {
    fn get_type(&self) -> AttrType {
        match self {
            Self::Node(a) => a.get_type(),
            Self::Timescale(a) => a.get_type(),
            Self::Duration(a) => a.get_type(),
            Self::StartNumber(a) => a.get_type(),
            Self::AvailabilityTimeOffset(a) => a.get_type(),
            Self::AvailabilityTimeComplete(a) => a.get_type(),
            Self::SegmentTimeline(a) => a.get_type(),
            Self::SegmentTemplate(a) => a.get_type(),
            Self::SegmentList(a) => a.get_type(),
            Self::SegmentBase(a) => a.get_type(),
        }
    }

    fn is_valid(&self) -> bool {
        match self {
            Self::Node(a) => a.is_valid(),
            Self::Timescale(a) => a.is_valid(),
            Self::Duration(a) => a.is_valid(),
            Self::StartNumber(a) => a.is_valid(),
            Self::AvailabilityTimeOffset(a) => a.is_valid(),
            Self::AvailabilityTimeComplete(a) => a.is_valid(),
            Self::SegmentTimeline(a) => a.is_valid(),
            Self::SegmentTemplate(a) => a.is_valid(),
            Self::SegmentList(a) => a.is_valid(),
            Self::SegmentBase(a) => a.is_valid(),
        }
    }

    fn set_parent_node(&mut self, parent: Option<&AttrsNode>) {
        match self {
            Self::Node(a) => a.set_parent_node(parent),
            Self::Timescale(a) => a.set_parent_node(parent),
            Self::Duration(a) => a.set_parent_node(parent),
            Self::StartNumber(a) => a.set_parent_node(parent),
            Self::AvailabilityTimeOffset(a) => a.set_parent_node(parent),
            Self::AvailabilityTimeComplete(a) => a.set_parent_node(parent),
            Self::SegmentTimeline(a) => a.set_parent_node(parent),
            Self::SegmentTemplate(a) => a.set_parent_node(parent),
            Self::SegmentList(a) => a.set_parent_node(parent),
            Self::SegmentBase(a) => a.set_parent_node(parent),
        }
    }

    fn parent_node(&self) -> Option<AttrsNode> {
        match self {
            Self::Node(a) => a.parent_node(),
            Self::Timescale(a) => a.parent_node(),
            Self::Duration(a) => a.parent_node(),
            Self::StartNumber(a) => a.parent_node(),
            Self::AvailabilityTimeOffset(a) => a.parent_node(),
            Self::AvailabilityTimeComplete(a) => a.parent_node(),
            Self::SegmentTimeline(a) => a.parent_node(),
            Self::SegmentTemplate(a) => a.parent_node(),
            Self::SegmentList(a) => a.parent_node(),
            Self::SegmentBase(a) => a.parent_node(),
        }
    }
}

impl From<AttrsNode> for Attr {
    fn from(value: AttrsNode) -> Self {
        Self::Node(value)
    }
}

impl From<TimescaleAttr> for Attr {
    fn from(value: TimescaleAttr) -> Self {
        Self::Timescale(value)
    }
}

impl From<DurationAttr> for Attr {
    fn from(value: DurationAttr) -> Self {
        Self::Duration(value)
    }
}

impl From<StartnumberAttr> for Attr {
    fn from(value: StartnumberAttr) -> Self {
        Self::StartNumber(value)
    }
}

impl From<AvailabilityTimeOffsetAttr> for Attr {
    fn from(value: AvailabilityTimeOffsetAttr) -> Self {
        Self::AvailabilityTimeOffset(value)
    }
}

impl From<AvailabilityTimeCompleteAttr> for Attr {
    fn from(value: AvailabilityTimeCompleteAttr) -> Self {
        Self::AvailabilityTimeComplete(value)
    }
}

#[derive(Debug)]
struct AttrsNodeInner {
    attr_type: AttrType,
    parent_node: Option<Weak<RefCell<AttrsNodeInner>>>,
    props: VecDeque<Attr>,
    is_canonical_root: bool,
}

/// Tree node holding inheritable playlist attributes (`AttrsNode`).
#[derive(Debug, Clone)]
pub struct AttrsNode(Rc<RefCell<AttrsNodeInner>>);

impl AttrsNode {
    pub fn new(attr_type: AttrType, parent: Option<&AttrsNode>) -> Self {
        Self(Rc::new(RefCell::new(AttrsNodeInner {
            attr_type,
            parent_node: parent.map(Self::downgrade),
            props: VecDeque::new(),
            is_canonical_root: attr_type == AttrType::SegmentInformation,
        })))
    }

    pub fn is_canonical_root(&self) -> bool {
        self.0.borrow().is_canonical_root
    }

    pub fn ptr_eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    fn downgrade(&self) -> Weak<RefCell<AttrsNodeInner>> {
        Rc::downgrade(&self.0)
    }

    /// Prepends an attribute to this node's property list and binds its parent pointer.
    pub fn add_attribute(&self, attr: impl Into<Attr>) {
        let mut attr = attr.into();
        if let Some(child_node) = attr.as_attrs_node() {
            if Rc::ptr_eq(&self.0, &child_node.0) {
                return;
            }
        }
        attr.set_parent_node(Some(self));
        self.0.borrow_mut().props.push_front(attr);
    }

    /// Replaces the first attribute matching `attr.get_type()` (if any) and prepends `attr`.
    pub fn replace_attribute(&self, attr: impl Into<Attr>) {
        let mut attr = attr.into();
        if let Some(child_node) = attr.as_attrs_node() {
            if Rc::ptr_eq(&self.0, &child_node.0) {
                return;
            }
        }
        let target_type = attr.get_type();
        attr.set_parent_node(Some(self));
        let mut inner = self.0.borrow_mut();
        if let Some(idx) = inner.props.iter().position(|p| p.get_type() == target_type) {
            inner.props.remove(idx);
        }
        inner.props.push_front(attr);
    }

    /// Looks up the first direct attribute of `attr_type` on this node (without validity check).
    pub fn get_attribute(&self, attr_type: AttrType) -> Option<Attr> {
        self.0
            .borrow()
            .props
            .iter()
            .find(|p| p.get_type() == attr_type)
            .cloned()
    }

    /// Walks a sequence of nested `AttrsNode` attribute types starting from `self`.
    pub fn match_path(&self, path: &[AttrType]) -> Option<AttrsNode> {
        let mut pn = self.clone();
        for &step in path {
            let p = pn.get_attribute(step)?;
            if !p.is_valid() {
                return None;
            }
            pn = p.as_attrs_node()?.clone();
        }
        Some(pn)
    }

    /// Looks up a valid attribute of `attr_type` at the node reached by `path`.
    pub fn get_attribute_at_path(&self, attr_type: AttrType, path: &[AttrType]) -> Option<Attr> {
        let matched = self.match_path(path)?;
        let p = matched.get_attribute(attr_type)?;
        if p.is_valid() { Some(p) } else { None }
    }

    /// Resolves an inheritable attribute using canonical-root sibling-path matching,
    /// falling back to direct ancestor lookup.
    pub fn inherit_attribute(&self, attr_type: AttrType) -> Option<Attr> {
        let mut p = self.get_attribute(attr_type);
        if let Some(ref attr) = p {
            if attr.is_valid() {
                return p;
            }
        }

        // List our path elements up to pseudo root node (`is_canonical_root`).
        let mut root_node = Some(self.clone());
        let mut matching_path = VecDeque::new();
        while let Some(curr) = root_node {
            if curr.is_canonical_root() {
                root_node = Some(curr);
                break;
            }
            matching_path.push_front(curr.get_type());
            root_node = curr.parent_node();
        }

        if let Some(ref root) = root_node {
            if !matching_path.is_empty() {
                // Try matching at each sibling level.
                loop {
                    let path_slice: Vec<AttrType> = matching_path.iter().copied().collect();
                    let mut node_opt = root.parent_node();
                    while let Some(node) = node_opt {
                        let found = node.get_attribute_at_path(attr_type, &path_slice);
                        if let Some(ref attr) = found {
                            if attr.is_valid() {
                                return found;
                            }
                        }
                        node_opt = node.parent_node();
                    }

                    matching_path.pop_back();
                    if matching_path.is_empty() {
                        break;
                    }
                }
            }
        }

        // Just try anything below (direct ancestor fallback).
        let mut node_opt = self.parent_node();
        while let Some(node) = node_opt {
            p = node.get_attribute(attr_type);
            if let Some(ref attr) = p {
                if attr.is_valid() {
                    return p;
                }
            }
            node_opt = node.parent_node();
        }

        p
    }

    pub fn inherit_start_number(&self) -> u64 {
        match self.inherit_attribute(AttrType::StartNumber) {
            Some(Attr::StartNumber(a)) if a.is_valid() => *a.value(),
            _ => u64::MAX,
        }
    }

    pub fn inherit_duration(&self) -> STime {
        match self.inherit_attribute(AttrType::Duration) {
            Some(Attr::Duration(a)) if a.is_valid() => *a.value(),
            _ => 0,
        }
    }

    pub fn inherit_timescale(&self) -> Timescale {
        match self.inherit_attribute(AttrType::Timescale) {
            Some(Attr::Timescale(a)) if a.is_valid() => *a.value(),
            _ => Timescale::new(1),
        }
    }

    pub fn inherit_availability_time_offset(&self) -> VlcTick {
        match self.inherit_attribute(AttrType::AvailabilityTimeOffset) {
            Some(Attr::AvailabilityTimeOffset(a)) if a.is_valid() => *a.value(),
            _ => 0,
        }
    }

    pub fn inherit_availability_time_complete(&self) -> bool {
        match self.inherit_attribute(AttrType::AvailabilityTimeComplete) {
            Some(Attr::AvailabilityTimeComplete(a)) if a.is_valid() => *a.value(),
            _ => true,
        }
    }

    pub fn inherit_segment_timeline(&self) -> Option<SegmentTimeline> {
        match self.inherit_attribute(AttrType::Timeline) {
            Some(Attr::SegmentTimeline(s)) if s.is_valid() => Some(s),
            Some(Attr::Node(n)) if n.is_valid() => SegmentTimeline::from_node(n),
            _ => None,
        }
    }

    pub fn inherit_segment_template(&self) -> Option<SegmentTemplate> {
        match self.inherit_attribute(AttrType::SegmentTemplate) {
            Some(Attr::SegmentTemplate(s)) if s.is_valid() => Some(s),
            Some(Attr::Node(n)) if n.is_valid() => SegmentTemplate::from_node(n),
            _ => None,
        }
    }

    pub fn inherit_segment_list(&self) -> Option<SegmentList> {
        match self.inherit_attribute(AttrType::SegmentList) {
            Some(Attr::SegmentList(s)) if s.is_valid() => Some(s),
            Some(Attr::Node(n)) if n.is_valid() => SegmentList::from_node(n),
            _ => None,
        }
    }

    pub fn inherit_segment_base(&self) -> Option<SegmentBase> {
        match self.inherit_attribute(AttrType::SegmentBase) {
            Some(Attr::SegmentBase(s)) if s.is_valid() => Some(s),
            Some(Attr::Node(n)) if n.is_valid() => SegmentBase::from_node(n),
            _ => None,
        }
    }
}

impl AbstractAttr for AttrsNode {
    fn get_type(&self) -> AttrType {
        self.0.borrow().attr_type
    }

    fn set_parent_node(&mut self, parent: Option<&AttrsNode>) {
        if let Some(p) = parent {
            if Rc::ptr_eq(&self.0, &p.0) {
                return;
            }
        }
        self.0.borrow_mut().parent_node = parent.map(Self::downgrade);
    }

    fn parent_node(&self) -> Option<AttrsNode> {
        self.0
            .borrow()
            .parent_node
            .as_ref()
            .and_then(Weak::upgrade)
            .map(AttrsNode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timescale_and_attr_validity() {
        let invalid_ts = Timescale::new(0);
        assert!(!invalid_ts.is_valid());
        assert_eq!(invalid_ts.to_time(1_000), 0);
        assert!(!TimescaleAttr::new(invalid_ts).is_valid());

        let ts = Timescale::new(90_000);
        assert!(ts.is_valid());
        assert!(TimescaleAttr::new(ts).is_valid());
        assert_eq!(ts.to_time(90_000), CLOCK_FREQ);
        assert_eq!(ts.to_scaled(CLOCK_FREQ), 90_000);
        assert_eq!(ts.to_time(45_000), CLOCK_FREQ / 2);

        assert!(!DurationAttr::new(0).is_valid());
        assert!(!DurationAttr::new(-5).is_valid());
        assert!(DurationAttr::new(180_000).is_valid());
    }

    #[test]
    fn inherit_defaults_when_missing() {
        let node = AttrsNode::new(AttrType::SegmentInformation, None);
        assert!(node.is_canonical_root());
        assert_eq!(node.inherit_start_number(), u64::MAX);
        assert_eq!(node.inherit_duration(), 0);
        assert_eq!(node.inherit_timescale(), Timescale::new(1));
        assert_eq!(node.inherit_availability_time_offset(), 0);
        assert!(node.inherit_availability_time_complete());
        assert!(node.inherit_segment_timeline().is_none());
        assert!(node.inherit_segment_template().is_none());
        assert!(node.inherit_segment_list().is_none());
        assert!(node.inherit_segment_base().is_none());
    }

    #[test]
    fn add_replace_and_invalid_attribute_fallback() {
        let parent = AttrsNode::new(AttrType::SegmentInformation, None);
        parent.add_attribute(DurationAttr::new(100));
        parent.add_attribute(TimescaleAttr::new(Timescale::new(1_000)));
        parent.replace_attribute(DurationAttr::new(250));
        assert_eq!(parent.inherit_duration(), 250);

        let child = AttrsNode::new(AttrType::SegmentInformation, Some(&parent));
        // Invalid local attributes are returned by get_attribute but skipped by inherit_*
        child.add_attribute(DurationAttr::new(0));
        child.add_attribute(TimescaleAttr::new(Timescale::new(0)));
        assert!(child.get_attribute(AttrType::Duration).is_some());
        assert_eq!(child.inherit_duration(), 250);
        assert_eq!(child.inherit_timescale(), Timescale::new(1_000));
    }

    #[test]
    fn canonical_root_matching_path_inheritance() {
        let playlist = AttrsNode::new(AttrType::Playlist, None);
        playlist.add_attribute(TimescaleAttr::new(Timescale::new(48_000)));
        playlist.add_attribute(AvailabilityTimeOffsetAttr::new(vlc_tick_from_ms(500)));
        playlist.add_attribute(AvailabilityTimeCompleteAttr::new(false));

        let period = AttrsNode::new(AttrType::SegmentInformation, Some(&playlist));
        let period_tpl = SegmentTemplate::new(None);
        period_tpl.add_attribute(DurationAttr::new(96_000));
        period.add_attribute(period_tpl);

        let adap_set = AttrsNode::new(AttrType::SegmentInformation, Some(&period));
        let adap_tpl = SegmentTemplate::new(None);
        adap_tpl.add_attribute(StartnumberAttr::new(42));
        adap_set.add_attribute(adap_tpl);

        let rep = AttrsNode::new(AttrType::SegmentInformation, Some(&adap_set));
        let rep_tpl = SegmentTemplate::new(None);
        rep.add_attribute(rep_tpl.clone());

        // Sibling-path inheritance through SegmentInformation canonical roots
        assert_eq!(rep_tpl.inherit_duration(), 96_000);
        assert_eq!(rep_tpl.inherit_start_number(), 42);
        // Direct ancestor fallback up to Playlist
        assert_eq!(rep_tpl.inherit_timescale(), Timescale::new(48_000));
        assert_eq!(
            rep_tpl.inherit_availability_time_offset(),
            vlc_tick_from_ms(500)
        );
        assert!(!rep_tpl.inherit_availability_time_complete());
    }

    #[test]
    fn segment_nodes_inheritance() {
        let period = AttrsNode::new(AttrType::SegmentInformation, None);
        let base = SegmentBase::new(None);
        let list = SegmentList::new(None);
        let tpl = SegmentTemplate::new(None);
        let timeline = SegmentTimeline::new(None);
        tpl.add_attribute(timeline);
        period.add_attribute(base);
        period.add_attribute(list);
        period.add_attribute(tpl);

        let rep = AttrsNode::new(AttrType::SegmentInformation, Some(&period));
        assert!(rep.inherit_segment_base().is_some());
        assert!(rep.inherit_segment_list().is_some());
        let inherited_tpl = rep.inherit_segment_template().expect("template inherited");
        assert!(inherited_tpl.inherit_segment_timeline().is_some());
    }
}
