//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/Inheritables.cpp`
//! (with declarations from `Inheritables.hpp` and time primitives from `Time.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2016-2020 VideoLabs, VLC authors and VideoLAN
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ops::Deref;
use std::rc::{Rc, Weak};

use crate::prelude::*;

/// Scaled media time (`adaptive::stime_t` = `int64_t`).
pub type STime = i64;

/// Adaptive playlist timescale (`adaptive::Timescale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale(pub u64);

impl Timescale {
    pub const fn new(scale: u64) -> Self {
        Self(scale)
    }

    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }

    pub const fn as_u64(self) -> u64 {
        self.0
    }

    /// Converts scaled time `t` into microsecond `VlcTick`.
    pub fn to_time(self, t: STime) -> VlcTick {
        if self.0 == 0 {
            return 0;
        }
        let scale = self.0 as i128;
        let t = t as i128;
        let freq = CLOCK_FREQ as i128;
        let v = t / scale;
        let r = t % scale;
        (v * freq + r * freq / scale) as VlcTick
    }

    /// Converts microsecond `VlcTick` into scaled time `STime`.
    pub fn to_scaled(self, t: VlcTick) -> STime {
        let scale = self.0 as i128;
        let t = t as i128;
        let freq = CLOCK_FREQ as i128;
        let v = t / freq;
        let r = t % freq;
        (v * scale + r * scale / freq) as STime
    }
}

impl From<u64> for Timescale {
    fn from(value: u64) -> Self {
        Self(value)
    }
}

impl From<Timescale> for u64 {
    fn from(value: Timescale) -> Self {
        value.0
    }
}

/// Attribute discriminator mirroring `adaptive::playlist::AbstractAttr::Type`.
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

/// Common interface for inheritable playlist attributes (`AbstractAttr`).
pub trait AbstractAttr {
    fn attr_type(&self) -> AttrType;

    fn is_valid(&self) -> bool {
        true
    }
}

/// Generic typed attribute wrapper mirroring `AttrWrapper<e, T>`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AttrWrapper<T> {
    attr_type: AttrType,
    value: T,
}

impl<T> AttrWrapper<T> {
    pub const fn new(attr_type: AttrType, value: T) -> Self {
        Self { attr_type, value }
    }

    pub const fn value_ref(&self) -> &T {
        &self.value
    }

    pub fn into_inner(self) -> T {
        self.value
    }
}

impl<T> AbstractAttr for AttrWrapper<T> {
    fn attr_type(&self) -> AttrType {
        self.attr_type
    }
}

/// `AvailabilityTimeOffsetAttr` (`AttrWrapper<AvailabilityTimeOffset, vlc_tick_t>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AvailabilityTimeOffsetAttr {
    value: VlcTick,
}

impl AvailabilityTimeOffsetAttr {
    pub const fn new(value: VlcTick) -> Self {
        Self { value }
    }

    pub const fn value(self) -> VlcTick {
        self.value
    }
}

impl AbstractAttr for AvailabilityTimeOffsetAttr {
    fn attr_type(&self) -> AttrType {
        AttrType::AvailabilityTimeOffset
    }
}

/// `AvailabilityTimeCompleteAttr` (`AttrWrapper<AvailabilityTimeComplete, bool>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AvailabilityTimeCompleteAttr {
    value: bool,
}

impl AvailabilityTimeCompleteAttr {
    pub const fn new(value: bool) -> Self {
        Self { value }
    }

    pub const fn value(self) -> bool {
        self.value
    }
}

impl AbstractAttr for AvailabilityTimeCompleteAttr {
    fn attr_type(&self) -> AttrType {
        AttrType::AvailabilityTimeComplete
    }
}

/// `StartnumberAttr` (`AttrWrapper<StartNumber, uint64_t>`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct StartnumberAttr {
    value: u64,
}

impl StartnumberAttr {
    pub const fn new(value: u64) -> Self {
        Self { value }
    }

    pub const fn value(self) -> u64 {
        self.value
    }
}

impl AbstractAttr for StartnumberAttr {
    fn attr_type(&self) -> AttrType {
        AttrType::StartNumber
    }
}

/// `TimescaleAttr` (`AttrWrapper<Timescale, Timescale>`), valid iff `scale != 0`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TimescaleAttr {
    value: Timescale,
}

impl TimescaleAttr {
    pub const fn new(value: Timescale) -> Self {
        Self { value }
    }

    pub const fn value(self) -> Timescale {
        self.value
    }
}

impl AbstractAttr for TimescaleAttr {
    fn attr_type(&self) -> AttrType {
        AttrType::Timescale
    }

    fn is_valid(&self) -> bool {
        self.value.is_valid()
    }
}

/// `DurationAttr` (`AttrWrapper<Duration, stime_t>`), valid iff `value > 0`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DurationAttr {
    value: STime,
}

impl DurationAttr {
    pub const fn new(value: STime) -> Self {
        Self { value }
    }

    pub const fn value(self) -> STime {
        self.value
    }
}

impl AbstractAttr for DurationAttr {
    fn attr_type(&self) -> AttrType {
        AttrType::Duration
    }

    fn is_valid(&self) -> bool {
        self.value > 0
    }
}

/// Polymorphic attribute entry stored inside an `AttrsNode`.
#[derive(Debug, Clone)]
pub enum Attr {
    Node(AttrsNode),
    Timescale(TimescaleAttr),
    Duration(DurationAttr),
    StartNumber(StartnumberAttr),
    AvailabilityTimeOffset(AvailabilityTimeOffsetAttr),
    AvailabilityTimeComplete(AvailabilityTimeCompleteAttr),
    Custom { attr_type: AttrType, valid: bool },
}

impl Attr {
    pub fn as_node(&self) -> Option<&AttrsNode> {
        match self {
            Self::Node(node) => Some(node),
            _ => None,
        }
    }
}

impl AbstractAttr for Attr {
    fn attr_type(&self) -> AttrType {
        match self {
            Self::Node(n) => n.attr_type(),
            Self::Timescale(a) => a.attr_type(),
            Self::Duration(a) => a.attr_type(),
            Self::StartNumber(a) => a.attr_type(),
            Self::AvailabilityTimeOffset(a) => a.attr_type(),
            Self::AvailabilityTimeComplete(a) => a.attr_type(),
            Self::Custom { attr_type, .. } => *attr_type,
        }
    }

    fn is_valid(&self) -> bool {
        match self {
            Self::Node(n) => n.is_valid(),
            Self::Timescale(a) => a.is_valid(),
            Self::Duration(a) => a.is_valid(),
            Self::StartNumber(a) => a.is_valid(),
            Self::AvailabilityTimeOffset(a) => a.is_valid(),
            Self::AvailabilityTimeComplete(a) => a.is_valid(),
            Self::Custom { valid, .. } => *valid,
        }
    }
}

impl From<AttrsNode> for Attr {
    fn from(node: AttrsNode) -> Self {
        Self::Node(node)
    }
}

impl From<TimescaleAttr> for Attr {
    fn from(attr: TimescaleAttr) -> Self {
        Self::Timescale(attr)
    }
}

impl From<DurationAttr> for Attr {
    fn from(attr: DurationAttr) -> Self {
        Self::Duration(attr)
    }
}

impl From<StartnumberAttr> for Attr {
    fn from(attr: StartnumberAttr) -> Self {
        Self::StartNumber(attr)
    }
}

impl From<AvailabilityTimeOffsetAttr> for Attr {
    fn from(attr: AvailabilityTimeOffsetAttr) -> Self {
        Self::AvailabilityTimeOffset(attr)
    }
}

impl From<AvailabilityTimeCompleteAttr> for Attr {
    fn from(attr: AvailabilityTimeCompleteAttr) -> Self {
        Self::AvailabilityTimeComplete(attr)
    }
}

#[derive(Debug)]
struct AttrsNodeInner {
    attr_type: AttrType,
    parent: Option<Weak<RefCell<AttrsNodeInner>>>,
    props: VecDeque<Attr>,
    is_canonical_root: bool,
}

/// Tree node holding inheritable playlist attributes (`adaptive::playlist::AttrsNode`).
#[derive(Debug, Clone)]
pub struct AttrsNode(Rc<RefCell<AttrsNodeInner>>);

impl AttrsNode {
    /// Creates a new `AttrsNode` with optional parent pointer (`parent_`).
    ///
    /// Note: Mirrors C++ `AttrsNode::AttrsNode(Type t, AttrsNode *parent_)`, setting
    /// `is_canonical_root = (t == AttrType::SegmentInformation)`.
    pub fn new(attr_type: AttrType, parent: Option<&AttrsNode>) -> Self {
        Self(Rc::new(RefCell::new(AttrsNodeInner {
            attr_type,
            parent: parent.map(|p| Rc::downgrade(&p.0)),
            props: VecDeque::new(),
            is_canonical_root: attr_type == AttrType::SegmentInformation,
        })))
    }

    pub fn is_canonical_root(&self) -> bool {
        self.0.borrow().is_canonical_root
    }

    pub fn parent_node(&self) -> Option<AttrsNode> {
        self.0
            .borrow()
            .parent
            .as_ref()
            .and_then(Weak::upgrade)
            .map(AttrsNode)
    }

    pub fn set_parent_node(&self, parent: Option<&AttrsNode>) {
        self.0.borrow_mut().parent = parent.map(|p| Rc::downgrade(&p.0));
    }

    pub fn same_node(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    pub fn same_type(&self, other: &Self) -> bool {
        self.attr_type() == other.attr_type()
    }

    pub fn prop_count(&self) -> usize {
        self.0.borrow().props.len()
    }

    /// Prepends an attribute to `props` and sets its parent node to `self`.
    pub fn add_attribute(&self, attr: impl Into<Attr>) {
        let attr = attr.into();
        if let Attr::Node(ref child) = attr {
            child.set_parent_node(Some(self));
        }
        self.0.borrow_mut().props.push_front(attr);
    }

    /// Replaces the first existing attribute of the same `AttrType` (if any),
    /// then prepends the new attribute and sets its parent node to `self`.
    pub fn replace_attribute(&self, attr: impl Into<Attr>) {
        let attr = attr.into();
        let target_type = attr.attr_type();
        if let Attr::Node(ref child) = attr {
            child.set_parent_node(Some(self));
        }
        let removed = {
            let mut inner = self.0.borrow_mut();
            let old = inner
                .props
                .iter()
                .position(|a| a.attr_type() == target_type)
                .and_then(|pos| inner.props.remove(pos));
            inner.props.push_front(attr);
            old
        };
        if let Some(Attr::Node(old_node)) = removed {
            if !Rc::ptr_eq(&old_node.0, &self.0) {
                old_node.set_parent_node(None);
            }
        }
    }

    /// Looks up the first direct attribute matching `attr_type` (without checking `is_valid`).
    pub fn get_attribute(&self, attr_type: AttrType) -> Option<Attr> {
        self.0
            .borrow()
            .props
            .iter()
            .find(|a| a.attr_type() == attr_type)
            .cloned()
    }

    /// Traverses `path` from `self` and returns the direct attribute of `attr_type` if valid.
    pub fn get_attribute_at_path(&self, attr_type: AttrType, path: &[AttrType]) -> Option<Attr> {
        let matched = self.match_path(path)?;
        let attr = matched.get_attribute(attr_type)?;
        if attr.is_valid() {
            Some(attr)
        } else {
            None
        }
    }

    /// Walks child `AttrsNode`s along `path`, failing if any segment is missing,
    /// invalid, or not an `AttrsNode`.
    pub fn match_path(&self, path: &[AttrType]) -> Option<AttrsNode> {
        let mut pn = self.clone();
        for &t in path {
            let attr = pn.get_attribute(t)?;
            if !attr.is_valid() {
                return None;
            }
            pn = attr.as_node()?.clone();
        }
        Some(pn)
    }

    /// Resolves an attribute by checking `self`, then canonical-root sibling paths
    /// up the ancestor chain, then direct ancestors (`this->parentNode` upward).
    pub fn inherit_attribute(&self, attr_type: AttrType) -> Option<Attr> {
        if let Some(p) = self.get_attribute(attr_type) {
            if p.is_valid() {
                return Some(p);
            }
        }

        // List our path elements up to pseudo root node (`is_canonical_root`).
        let mut matching_path: Vec<AttrType> = Vec::new();
        let mut cur = Some(self.clone());
        let mut root_node: Option<AttrsNode> = None;
        let mut visited: Vec<AttrsNode> = Vec::new();

        while let Some(node) = cur {
            if visited.iter().any(|v| v.same_node(&node)) {
                break;
            }
            visited.push(node.clone());

            if node.is_canonical_root() {
                root_node = Some(node);
                break;
            }
            matching_path.insert(0, node.attr_type());
            cur = node.parent_node();
        }

        if let Some(root) = root_node {
            while !matching_path.is_empty() {
                // Try same path on each sibling-level ancestor first.
                let mut anc = root.parent_node();
                let mut anc_visited: Vec<AttrsNode> = Vec::new();
                while let Some(node) = anc {
                    if anc_visited.iter().any(|v| v.same_node(&node)) {
                        break;
                    }
                    anc_visited.push(node.clone());

                    if let Some(p) = node.get_attribute_at_path(attr_type, &matching_path) {
                        if p.is_valid() {
                            return Some(p);
                        }
                    }
                    anc = node.parent_node();
                }

                matching_path.pop();
            }
        }

        // Fallback: walk directly up `this->parentNode`.
        let mut anc = self.parent_node();
        let mut fallback_visited: Vec<AttrsNode> = vec![self.clone()];
        while let Some(node) = anc {
            if fallback_visited.iter().any(|v| v.same_node(&node)) {
                break;
            }
            fallback_visited.push(node.clone());

            if let Some(p) = node.get_attribute(attr_type) {
                if p.is_valid() {
                    return Some(p);
                }
            }
            anc = node.parent_node();
        }

        None
    }

    pub fn inherit_duration(&self) -> STime {
        match self.inherit_attribute(AttrType::Duration) {
            Some(Attr::Duration(d)) if d.is_valid() => d.value(),
            _ => 0,
        }
    }

    pub fn inherit_start_number(&self) -> u64 {
        match self.inherit_attribute(AttrType::StartNumber) {
            Some(Attr::StartNumber(s)) if s.is_valid() => s.value(),
            _ => u64::MAX,
        }
    }

    pub fn inherit_timescale(&self) -> Timescale {
        match self.inherit_attribute(AttrType::Timescale) {
            Some(Attr::Timescale(t)) if t.is_valid() => t.value(),
            _ => Timescale::new(1),
        }
    }

    pub fn inherit_availability_time_offset(&self) -> VlcTick {
        match self.inherit_attribute(AttrType::AvailabilityTimeOffset) {
            Some(Attr::AvailabilityTimeOffset(a)) if a.is_valid() => a.value(),
            _ => 0,
        }
    }

    pub fn inherit_availability_time_complete(&self) -> bool {
        match self.inherit_attribute(AttrType::AvailabilityTimeComplete) {
            Some(Attr::AvailabilityTimeComplete(a)) if a.is_valid() => a.value(),
            _ => true,
        }
    }

    pub fn inherit_segment_base(&self) -> Option<SegmentBase> {
        match self.inherit_attribute(AttrType::SegmentBase) {
            Some(Attr::Node(n)) if n.is_valid() => SegmentBase::from_node(n),
            _ => None,
        }
    }

    pub fn inherit_segment_list(&self) -> Option<SegmentList> {
        match self.inherit_attribute(AttrType::SegmentList) {
            Some(Attr::Node(n)) if n.is_valid() => SegmentList::from_node(n),
            _ => None,
        }
    }

    pub fn inherit_segment_template(&self) -> Option<SegmentTemplate> {
        match self.inherit_attribute(AttrType::SegmentTemplate) {
            Some(Attr::Node(n)) if n.is_valid() => SegmentTemplate::from_node(n),
            _ => None,
        }
    }

    pub fn inherit_segment_timeline(&self) -> Option<SegmentTimeline> {
        match self.inherit_attribute(AttrType::Timeline) {
            Some(Attr::Node(n)) if n.is_valid() => SegmentTimeline::from_node(n),
            _ => None,
        }
    }
}

impl AbstractAttr for AttrsNode {
    fn attr_type(&self) -> AttrType {
        self.0.borrow().attr_type
    }
}

macro_rules! define_segment_attr_node {
    ($name:ident, $variant:expr) => {
        #[derive(Debug, Clone)]
        pub struct $name(AttrsNode);

        impl $name {
            pub fn new(parent: Option<&AttrsNode>) -> Self {
                Self(AttrsNode::new($variant, parent))
            }

            pub fn from_node(node: AttrsNode) -> Option<Self> {
                if node.attr_type() == $variant {
                    Some(Self(node))
                } else {
                    None
                }
            }

            pub fn as_node(&self) -> &AttrsNode {
                &self.0
            }

            pub fn into_node(self) -> AttrsNode {
                self.0
            }
        }

        impl Deref for $name {
            type Target = AttrsNode;

            fn deref(&self) -> &Self::Target {
                &self.0
            }
        }

        impl AbstractAttr for $name {
            fn attr_type(&self) -> AttrType {
                $variant
            }
        }

        impl From<$name> for Attr {
            fn from(seg: $name) -> Self {
                Attr::Node(seg.0)
            }
        }
    };
}

define_segment_attr_node!(SegmentBase, AttrType::SegmentBase);
define_segment_attr_node!(SegmentList, AttrType::SegmentList);
define_segment_attr_node!(SegmentTemplate, AttrType::SegmentTemplate);
define_segment_attr_node!(SegmentTimeline, AttrType::Timeline);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_attr_validity_timescale_and_defaults() {
        let invalid_dur = DurationAttr::new(0);
        assert!(!invalid_dur.is_valid());
        assert!(!DurationAttr::new(-10).is_valid());
        assert!(DurationAttr::new(1).is_valid());

        let invalid_ts = TimescaleAttr::new(Timescale::new(0));
        assert!(!invalid_ts.is_valid());
        let valid_ts = TimescaleAttr::new(Timescale::new(90_000));
        assert!(valid_ts.is_valid());
        assert_eq!(valid_ts.value().to_time(90_000), CLOCK_FREQ);
        assert_eq!(valid_ts.value().to_scaled(CLOCK_FREQ / 2), 45_000);

        let empty = AttrsNode::new(AttrType::SegmentInformation, None);
        assert!(empty.is_canonical_root());
        assert_eq!(empty.inherit_duration(), 0);
        assert_eq!(empty.inherit_start_number(), u64::MAX);
        assert_eq!(empty.inherit_timescale(), Timescale::new(1));
        assert_eq!(empty.inherit_availability_time_offset(), 0);
        assert!(empty.inherit_availability_time_complete());
        assert!(empty.inherit_segment_base().is_none());
        assert!(empty.inherit_segment_list().is_none());
        assert!(empty.inherit_segment_template().is_none());
        assert!(empty.inherit_segment_timeline().is_none());
    }

    #[test]
    fn test_add_replace_and_invalid_override_fallback() {
        let parent = AttrsNode::new(AttrType::SegmentInformation, None);
        parent.add_attribute(DurationAttr::new(200));
        parent.add_attribute(TimescaleAttr::new(Timescale::new(1_000)));
        parent.add_attribute(AvailabilityTimeCompleteAttr::new(false));

        let child = AttrsNode::new(AttrType::SegmentInformation, Some(&parent));
        // Invalid child attributes must be ignored during inheritance.
        child.add_attribute(DurationAttr::new(0));
        child.add_attribute(TimescaleAttr::new(Timescale::new(0)));

        assert_eq!(child.inherit_duration(), 200);
        assert_eq!(child.inherit_timescale(), Timescale::new(1_000));
        assert!(!child.inherit_availability_time_complete());

        // Latest added takes precedence when valid; replace_attribute removes old entry.
        parent.add_attribute(DurationAttr::new(300));
        assert_eq!(parent.prop_count(), 4);
        assert_eq!(child.inherit_duration(), 300);

        parent.replace_attribute(DurationAttr::new(450));
        assert_eq!(parent.prop_count(), 4);
        assert_eq!(child.inherit_duration(), 450);
    }

    #[test]
    fn test_canonical_root_sibling_path_inheritance() {
        // Period (canonical root) -> SegmentTemplate -> SegmentTimeline
        let period = AttrsNode::new(AttrType::SegmentInformation, None);
        let period_tpl = SegmentTemplate::new(Some(&period));
        period_tpl.add_attribute(DurationAttr::new(1_000));
        period_tpl.add_attribute(TimescaleAttr::new(Timescale::new(1_000)));
        period_tpl.add_attribute(StartnumberAttr::new(7));
        let period_tl = SegmentTimeline::new(Some(&period_tpl));
        period_tl.add_attribute(AvailabilityTimeOffsetAttr::new(500_000));
        period_tpl.add_attribute(period_tl);
        period.add_attribute(period_tpl);

        // AdaptationSet (canonical root, child of Period) -> SegmentTemplate -> SegmentTimeline
        let adaptation = AttrsNode::new(AttrType::SegmentInformation, Some(&period));
        let adapt_tpl = SegmentTemplate::new(Some(&adaptation));
        adapt_tpl.add_attribute(TimescaleAttr::new(Timescale::new(90_000)));
        let adapt_tl = SegmentTimeline::new(Some(&adapt_tpl));
        adapt_tpl.add_attribute(adapt_tl.clone());
        adaptation.add_attribute(adapt_tpl.clone());

        // SegmentTemplate under AdaptationSet inherits Duration & StartNumber from Period's SegmentTemplate,
        // while keeping its own Timescale.
        assert_eq!(adapt_tpl.inherit_duration(), 1_000);
        assert_eq!(adapt_tpl.inherit_start_number(), 7);
        assert_eq!(adapt_tpl.inherit_timescale(), Timescale::new(90_000));

        // SegmentTimeline under AdaptationSet inherits AvailabilityTimeOffset from Period's SegmentTimeline
        // via matching_path [SegmentTemplate, Timeline].
        assert_eq!(adapt_tl.inherit_availability_time_offset(), 500_000);

        // Representation (canonical root, child of AdaptationSet) inherits SegmentTemplate from AdaptationSet.
        let representation = AttrsNode::new(AttrType::SegmentInformation, Some(&adaptation));
        let inherited_tpl = representation
            .inherit_segment_template()
            .expect("should inherit SegmentTemplate");
        assert!(inherited_tpl.same_node(&adapt_tpl));
    }

    #[test]
    fn test_match_path_and_segment_node_wrappers() {
        let root = AttrsNode::new(AttrType::SegmentInformation, None);
        let seg_base = SegmentBase::new(Some(&root));
        let seg_list = SegmentList::new(Some(&root));
        let seg_tl = SegmentTimeline::new(Some(&seg_list));
        seg_tl.add_attribute(StartnumberAttr::new(99));
        seg_list.add_attribute(seg_tl);
        root.add_attribute(seg_base);
        root.add_attribute(seg_list);
        root.add_attribute(DurationAttr::new(50));

        // Valid multi-hop path
        let found = root.get_attribute_at_path(
            AttrType::StartNumber,
            &[AttrType::SegmentList, AttrType::Timeline],
        );
        assert!(matches!(found, Some(Attr::StartNumber(s)) if s.value() == 99));

        // Leaf attribute cannot act as an intermediate AttrsNode in match_path
        assert!(root.match_path(&[AttrType::Duration]).is_none());

        assert!(root.inherit_segment_base().is_some());
        assert!(root.inherit_segment_list().is_some());
    }
}
