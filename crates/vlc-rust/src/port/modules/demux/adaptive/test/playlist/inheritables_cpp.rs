//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/test/playlist/Inheritables.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/demux/adaptive/test/playlist/Inheritables.cpp`
//! - Copyright (C) 2020 VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Tests hierarchical and sibling-path attribute inheritance across DASH/adaptive
//! playlist nodes (`BasePeriod`, `BaseAdaptationSet`, `BaseRepresentation`,
//! `SegmentTemplate`, `SegmentTimeline`, and `TimescaleAttr`).

use std::cell::RefCell;
use std::ops::Deref;
use std::rc::{Rc, Weak};

use crate::prelude::*;

/// Scaled media time (`adaptive::stime_t`).
pub type STime = i64;

/// Rational timescale divisor (`adaptive::Timescale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale {
    pub scale: u64,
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

    /// Converts scaled time `t` to VLC microsecond ticks (`Timescale::ToTime`).
    pub const fn to_time(self, t: STime) -> VlcTick {
        if self.scale == 0 {
            return VLC_TICK_INVALID;
        }
        let s = self.scale as i128;
        let t128 = t as i128;
        let v = t128 / s;
        let r = t128 % s;
        (v * CLOCK_FREQ as i128 + r * CLOCK_FREQ as i128 / s) as VlcTick
    }

    /// Converts VLC microsecond ticks `t` to scaled time (`Timescale::ToScaled`).
    pub const fn to_scaled(self, t: VlcTick) -> STime {
        if self.scale == 0 {
            return 0;
        }
        let s = self.scale as i128;
        let cf = CLOCK_FREQ as i128;
        let v = t as i128 / cf;
        let r = t as i128 % cf;
        (v * s + r * s / cf) as STime
    }
}

impl From<u64> for Timescale {
    fn from(scale: u64) -> Self {
        Self::new(scale)
    }
}

impl PartialEq<u64> for Timescale {
    fn eq(&self, other: &u64) -> bool {
        self.scale == *other
    }
}

/// Discriminator for inheritable playlist attributes (`AbstractAttr::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AttrType {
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

/// Value or nested node stored as an inheritable attribute (`AbstractAttr`).
#[derive(Clone, Debug)]
pub enum AttrItem {
    Marker(AttrType),
    Timescale(Timescale),
    Duration(STime),
    StartNumber(u64),
    AvailabilityTimeOffset(VlcTick),
    AvailabilityTimeComplete(bool),
    Node(AttrNode),
}

impl AttrItem {
    pub fn timescale(v: Timescale) -> Self {
        Self::Timescale(v)
    }

    pub fn duration(v: STime) -> Self {
        Self::Duration(v)
    }

    pub fn start_number(v: u64) -> Self {
        Self::StartNumber(v)
    }

    pub fn availability_time_offset(v: VlcTick) -> Self {
        Self::AvailabilityTimeOffset(v)
    }

    pub fn availability_time_complete(v: bool) -> Self {
        Self::AvailabilityTimeComplete(v)
    }

    pub fn attr_type(&self) -> AttrType {
        match self {
            Self::Marker(t) => *t,
            Self::Timescale(_) => AttrType::Timescale,
            Self::Duration(_) => AttrType::Duration,
            Self::StartNumber(_) => AttrType::StartNumber,
            Self::AvailabilityTimeOffset(_) => AttrType::AvailabilityTimeOffset,
            Self::AvailabilityTimeComplete(_) => AttrType::AvailabilityTimeComplete,
            Self::Node(n) => n.attr_type(),
        }
    }

    pub fn is_valid(&self) -> bool {
        match self {
            Self::Timescale(t) => t.is_valid(),
            Self::Duration(d) => *d > 0,
            Self::Marker(_)
            | Self::StartNumber(_)
            | Self::AvailabilityTimeOffset(_)
            | Self::AvailabilityTimeComplete(_)
            | Self::Node(_) => true,
        }
    }

    pub fn as_node(&self) -> Option<AttrNode> {
        match self {
            Self::Node(n) => Some(n.clone()),
            _ => None,
        }
    }
}

#[derive(Debug)]
struct AttrNodeData {
    attr_type: AttrType,
    parent: Option<Weak<RefCell<AttrNodeData>>>,
    props: Vec<AttrItem>,
    children: Vec<AttrNode>,
    is_canonical_root: bool,
}

/// Tree node capable of holding and inheriting attributes (`AttrsNode`).
#[derive(Clone, Debug)]
pub struct AttrNode(Rc<RefCell<AttrNodeData>>);

impl AttrNode {
    pub fn new(attr_type: AttrType, parent: Option<&AttrNode>) -> Self {
        Self(Rc::new(RefCell::new(AttrNodeData {
            attr_type,
            parent: parent.map(|p| Rc::downgrade(&p.0)),
            props: Vec::new(),
            children: Vec::new(),
            is_canonical_root: attr_type == AttrType::SegmentInformation,
        })))
    }

    pub fn attr_type(&self) -> AttrType {
        self.0.borrow().attr_type
    }

    pub fn is_canonical_root(&self) -> bool {
        self.0.borrow().is_canonical_root
    }

    pub fn parent(&self) -> Option<AttrNode> {
        self.0
            .borrow()
            .parent
            .as_ref()
            .and_then(|w| w.upgrade())
            .map(AttrNode)
    }

    pub fn set_parent(&self, parent: Option<&AttrNode>) {
        self.0.borrow_mut().parent = parent.map(|p| Rc::downgrade(&p.0));
    }

    pub fn add_child_node(&self, child: &AttrNode) {
        child.set_parent(Some(self));
        self.0.borrow_mut().children.push(child.clone());
    }

    /// Prepends an attribute to `props` and binds its parent node (`AttrsNode::addAttribute`).
    pub fn add_attribute(&self, item: AttrItem) {
        if let AttrItem::Node(ref child) = item {
            child.set_parent(Some(self));
        }
        self.0.borrow_mut().props.insert(0, item);
    }

    /// Replaces the first attribute matching `item.attr_type()` (`AttrsNode::replaceAttribute`).
    pub fn replace_attribute(&self, item: AttrItem) {
        if let AttrItem::Node(ref child) = item {
            child.set_parent(Some(self));
        }
        let target_type = item.attr_type();
        let mut data = self.0.borrow_mut();
        if let Some(pos) = data.props.iter().position(|p| p.attr_type() == target_type) {
            data.props.remove(pos);
        }
        data.props.insert(0, item);
    }

    pub fn get_attribute(&self, attr_type: AttrType) -> Option<AttrItem> {
        self.0
            .borrow()
            .props
            .iter()
            .find(|p| p.attr_type() == attr_type)
            .cloned()
    }

    pub fn match_path(&self, path: &[AttrType]) -> Option<AttrNode> {
        let mut pn = self.clone();
        for &seg_type in path {
            let p = pn.get_attribute(seg_type)?;
            if !p.is_valid() {
                return None;
            }
            pn = p.as_node()?;
        }
        Some(pn)
    }

    pub fn get_attribute_by_path(&self, attr_type: AttrType, path: &[AttrType]) -> Option<AttrItem> {
        let matched = self.match_path(path)?;
        matched.get_attribute(attr_type).filter(|p| p.is_valid())
    }

    /// Resolves an attribute across self, sibling subtrees sharing the relative path
    /// below a canonical `SegmentInformation` root, and ancestor nodes
    /// (`AttrsNode::inheritAttribute`).
    pub fn inherit_attribute(&self, attr_type: AttrType) -> Option<AttrItem> {
        if let Some(p) = self.get_attribute(attr_type).filter(|p| p.is_valid()) {
            return Some(p);
        }

        let mut matching_path: Vec<AttrType> = Vec::new();
        let mut current = Some(self.clone());
        let mut root_node: Option<AttrNode> = None;
        while let Some(node) = current {
            if node.is_canonical_root() {
                root_node = Some(node);
                break;
            }
            matching_path.insert(0, node.attr_type());
            current = node.parent();
        }

        if let Some(root) = root_node
            && !matching_path.is_empty()
        {
            loop {
                let mut anc = root.parent();
                while let Some(node) = anc {
                    if let Some(p) = node.get_attribute_by_path(attr_type, &matching_path)
                        && p.is_valid()
                    {
                        return Some(p);
                    }
                    anc = node.parent();
                }

                matching_path.pop();
                if matching_path.is_empty() {
                    break;
                }
            }
        }

        let mut anc = self.parent();
        while let Some(node) = anc {
            if let Some(p) = node.get_attribute(attr_type).filter(|p| p.is_valid()) {
                return Some(p);
            }
            anc = node.parent();
        }

        None
    }

    pub fn inherit_duration(&self) -> STime {
        match self.inherit_attribute(AttrType::Duration) {
            Some(AttrItem::Duration(d)) if d > 0 => d,
            _ => 0,
        }
    }

    pub fn inherit_start_number(&self) -> u64 {
        match self.inherit_attribute(AttrType::StartNumber) {
            Some(AttrItem::StartNumber(n)) => n,
            _ => u64::MAX,
        }
    }

    pub fn inherit_timescale(&self) -> Timescale {
        match self.inherit_attribute(AttrType::Timescale) {
            Some(AttrItem::Timescale(t)) if t.is_valid() => t,
            _ => Timescale::new(1),
        }
    }

    pub fn inherit_availability_time_offset(&self) -> VlcTick {
        match self.inherit_attribute(AttrType::AvailabilityTimeOffset) {
            Some(AttrItem::AvailabilityTimeOffset(v)) => v,
            _ => 0,
        }
    }

    pub fn inherit_availability_time_complete(&self) -> bool {
        match self.inherit_attribute(AttrType::AvailabilityTimeComplete) {
            Some(AttrItem::AvailabilityTimeComplete(b)) => b,
            _ => true,
        }
    }
}

/// Period playlist node (`BasePeriod` -> `SegmentInformation`).
#[derive(Clone, Debug)]
pub struct BasePeriod(AttrNode);

impl BasePeriod {
    pub fn new(parent: Option<&AttrNode>) -> Self {
        Self(AttrNode::new(AttrType::SegmentInformation, parent))
    }

    pub fn as_node(&self) -> &AttrNode {
        &self.0
    }

    pub fn add_adaptation_set(&self, set: &BaseAdaptationSet) {
        self.0.add_child_node(set.as_node());
    }
}

impl Deref for BasePeriod {
    type Target = AttrNode;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// AdaptationSet playlist node (`BaseAdaptationSet` -> `SegmentInformation`).
#[derive(Clone, Debug)]
pub struct BaseAdaptationSet(AttrNode);

impl BaseAdaptationSet {
    pub fn new(parent: Option<&AttrNode>) -> Self {
        Self(AttrNode::new(AttrType::SegmentInformation, parent))
    }

    pub fn as_node(&self) -> &AttrNode {
        &self.0
    }

    pub fn add_representation(&self, rep: &BaseRepresentation) {
        self.0.add_child_node(rep.as_node());
    }
}

impl Deref for BaseAdaptationSet {
    type Target = AttrNode;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// Representation playlist node (`BaseRepresentation` -> `SegmentInformation`).
#[derive(Clone, Debug)]
pub struct BaseRepresentation(AttrNode);

impl BaseRepresentation {
    pub fn new(parent: Option<&AttrNode>) -> Self {
        Self(AttrNode::new(AttrType::SegmentInformation, parent))
    }

    pub fn as_node(&self) -> &AttrNode {
        &self.0
    }
}

impl Deref for BaseRepresentation {
    type Target = AttrNode;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// Virtual templated segment placeholder (`SegmentTemplateSegment`).
#[derive(Clone, Debug, Default)]
pub struct SegmentTemplateSegment {
    pub source_url: String,
}

impl SegmentTemplateSegment {
    pub fn new() -> Self {
        Self::default()
    }
}

/// SegmentTemplate attribute node (`SegmentTemplate`).
#[derive(Clone, Debug)]
pub struct SegmentTemplate {
    node: AttrNode,
    pub virtual_segment: SegmentTemplateSegment,
}

impl SegmentTemplate {
    pub fn new(virtual_segment: SegmentTemplateSegment, parent: Option<&AttrNode>) -> Self {
        Self {
            node: AttrNode::new(AttrType::SegmentTemplate, parent),
            virtual_segment,
        }
    }

    pub fn as_node(&self) -> &AttrNode {
        &self.node
    }

    pub fn into_attr(self) -> AttrItem {
        AttrItem::Node(self.node)
    }
}

impl Deref for SegmentTemplate {
    type Target = AttrNode;

    fn deref(&self) -> &Self::Target {
        &self.node
    }
}

/// SegmentTimeline attribute node (`SegmentTimeline`).
#[derive(Clone, Debug)]
pub struct SegmentTimeline(AttrNode);

impl SegmentTimeline {
    pub fn new(parent: Option<&AttrNode>) -> Self {
        Self(AttrNode::new(AttrType::Timeline, parent))
    }

    pub fn as_node(&self) -> &AttrNode {
        &self.0
    }

    pub fn into_attr(self) -> AttrItem {
        AttrItem::Node(self.0)
    }
}

impl Deref for SegmentTimeline {
    type Target = AttrNode;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

fn expect_cond(cond: bool, context: &str) -> VlcResult<()> {
    if cond {
        Ok(())
    } else {
        Err(VlcError::Generic(format!("Inheritables_test failed: {context}")))
    }
}

/// Port of upstream `Inheritables_test()` from
/// `modules/demux/adaptive/test/playlist/Inheritables.cpp`.
pub fn inheritables_test() -> VlcResult<()> {
    // Part 1: Period -> AdaptationSet -> Representation inheritance and replacement.
    {
        let period = BasePeriod::new(None);
        let set = BaseAdaptationSet::new(Some(period.as_node()));
        let rep = BaseRepresentation::new(Some(set.as_node()));
        set.add_representation(&rep);
        period.add_adaptation_set(&set);

        expect_cond(
            rep.inherit_attribute(AttrType::SegmentBase).is_none(),
            "SegmentBase should not be present initially",
        )?;
        period.add_attribute(AttrItem::timescale(Timescale::new(123)));

        let attr = rep.inherit_attribute(AttrType::Timescale);
        expect_cond(attr.is_some(), "Timescale attr should be inherited from period")?;
        expect_cond(
            attr.as_ref().is_some_and(|a| a.is_valid()),
            "Inherited Timescale attr should be valid",
        )?;
        let timescale = rep.inherit_timescale();
        expect_cond(timescale == 123, "Representation should inherit timescale 123")?;

        set.add_attribute(AttrItem::timescale(Timescale::new(1230)));
        let timescale = rep.inherit_timescale();
        expect_cond(
            timescale == 1230,
            "Representation should inherit closer adaptation set timescale 1230",
        )?;

        set.replace_attribute(AttrItem::timescale(Timescale::default()));
        let timescale = rep.inherit_timescale();
        expect_cond(
            timescale == 123,
            "Invalidating set timescale should fall back to period timescale 123",
        )?;
    }

    // Part 2: Inheritance through SegmentTemplate / SegmentTimeline and sibling subtrees.
    {
        let period = BasePeriod::new(None);
        let set = BaseAdaptationSet::new(Some(period.as_node()));
        let rep = BaseRepresentation::new(Some(set.as_node()));
        set.add_representation(&rep);
        period.add_adaptation_set(&set);

        let rep_templ = SegmentTemplate::new(SegmentTemplateSegment::new(), Some(rep.as_node()));
        rep.add_attribute(AttrItem::Node(rep_templ.as_node().clone()));
        let rep_timeline = SegmentTimeline::new(Some(rep_templ.as_node()));
        rep_templ.add_attribute(AttrItem::Node(rep_timeline.as_node().clone()));

        let period_templ =
            SegmentTemplate::new(SegmentTemplateSegment::new(), Some(period.as_node()));
        period.add_attribute(AttrItem::Node(period_templ.as_node().clone()));
        period_templ.add_attribute(AttrItem::timescale(Timescale::new(123)));
        let period_timeline = SegmentTimeline::new(Some(period_templ.as_node()));
        period_timeline.add_attribute(AttrItem::timescale(Timescale::new(456)));
        period_templ.add_attribute(AttrItem::Node(period_timeline.as_node().clone()));

        let attr = rep.inherit_attribute(AttrType::Timescale);
        expect_cond(
            attr.is_none(),
            "Representation should not inherit timescale from period's SegmentTemplate",
        )?;

        let timescale = period_timeline.inherit_timescale();
        expect_cond(
            timescale == 456,
            "Timeline should use its own timescale 456",
        )?;

        period_timeline.replace_attribute(AttrItem::timescale(Timescale::default()));
        let timescale = period_timeline.inherit_timescale();
        expect_cond(
            timescale == 123,
            "Invalidated timeline timescale should fall back to parent template timescale 123",
        )?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_inheritables_test_passes() {
        assert_eq!(inheritables_test(), Ok(()));
    }

    #[test]
    fn sibling_path_matching_resolves_across_levels() {
        let period = BasePeriod::new(None);
        let set = BaseAdaptationSet::new(Some(period.as_node()));
        let rep = BaseRepresentation::new(Some(set.as_node()));
        set.add_representation(&rep);
        period.add_adaptation_set(&set);

        let rep_templ = SegmentTemplate::new(SegmentTemplateSegment::new(), Some(rep.as_node()));
        rep.add_attribute(AttrItem::Node(rep_templ.as_node().clone()));
        let rep_timeline = SegmentTimeline::new(Some(rep_templ.as_node()));
        rep_templ.add_attribute(AttrItem::Node(rep_timeline.as_node().clone()));

        let period_templ =
            SegmentTemplate::new(SegmentTemplateSegment::new(), Some(period.as_node()));
        period.add_attribute(AttrItem::Node(period_templ.as_node().clone()));
        period_templ.add_attribute(AttrItem::timescale(Timescale::new(123)));
        let period_timeline = SegmentTimeline::new(Some(period_templ.as_node()));
        period_timeline.add_attribute(AttrItem::timescale(Timescale::new(456)));
        period_templ.add_attribute(AttrItem::Node(period_timeline.as_node().clone()));

        // `rep_timeline` matches `period -> SegmentTemplate -> Timeline` first.
        assert_eq!(rep_timeline.inherit_timescale(), 456);

        // Once `period_timeline`'s timescale becomes invalid, `rep_timeline` pops
        // `Timeline` from `matching_path` and matches `period -> SegmentTemplate`.
        period_timeline.replace_attribute(AttrItem::timescale(Timescale::default()));
        assert_eq!(rep_timeline.inherit_timescale(), 123);
    }

    #[test]
    fn timescale_conversions_and_inherit_defaults() {
        let invalid = Timescale::default();
        assert!(!invalid.is_valid());
        assert_eq!(invalid.to_time(500), VLC_TICK_INVALID);
        assert_eq!(invalid.to_scaled(CLOCK_FREQ), 0);

        let ts = Timescale::new(90_000);
        assert!(ts.is_valid());
        assert_eq!(ts.to_time(90_000), CLOCK_FREQ);
        assert_eq!(ts.to_time(45_000), CLOCK_FREQ / 2);
        assert_eq!(ts.to_scaled(CLOCK_FREQ * 2), 180_000);

        let node = BaseRepresentation::new(None);
        assert_eq!(node.inherit_timescale(), 1);
        assert_eq!(node.inherit_duration(), 0);
        assert_eq!(node.inherit_start_number(), u64::MAX);
        assert_eq!(node.inherit_availability_time_offset(), 0);
        assert!(node.inherit_availability_time_complete());
    }

    #[test]
    fn duration_validation_and_attribute_replacement() {
        let period = BasePeriod::new(None);
        let rep = BaseRepresentation::new(Some(period.as_node()));
        period.add_adaptation_set(&BaseAdaptationSet::new(Some(period.as_node())));

        period.add_attribute(AttrItem::duration(5000));
        rep.add_attribute(AttrItem::duration(0)); // invalid duration (<= 0)
        assert_eq!(rep.inherit_duration(), 5000);

        rep.replace_attribute(AttrItem::duration(1200));
        assert_eq!(rep.inherit_duration(), 1200);
    }
}
