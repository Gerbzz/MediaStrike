//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/test/playlist/SegmentTemplate.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/test/playlist/SegmentTemplate.cpp`
//! - Copyright (C) 2020 VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Faithfully ports the adaptive `SegmentTemplate`, `SegmentTimeline`, `Timescale`,
//! inheritable attributes, DASH URI templating (`contextualize`), and the
//! `SegmentTemplate_test` verification suite into safe, self-contained Rust.

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::{CLOCK_FREQ, VlcError, VlcResult, VlcTick, vlc_tick_from_sec};

/// Scaled media time (`adaptive::stime_t`).
pub type Stime = i64;

/// Time scale conversion utility (`adaptive::Timescale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Timescale {
    scale: u64,
}

impl Timescale {
    /// Creates a new `Timescale` with the given ticks-per-second value.
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    /// Returns the raw scale value.
    pub const fn scale(self) -> u64 {
        self.scale
    }

    /// Returns `true` if the timescale is non-zero.
    pub const fn is_valid(self) -> bool {
        self.scale != 0
    }

    /// Converts scaled media time (`stime_t`) to `VlcTick`.
    pub const fn to_time(self, t: Stime) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        let s = self.scale as i128;
        let t128 = t as i128;
        let cf = CLOCK_FREQ as i128;
        let v = t128 / s;
        let r = t128 % s;
        (v * cf + (r * cf) / s) as VlcTick
    }

    /// Converts `VlcTick` to scaled media time (`stime_t`).
    pub const fn to_scaled(self, t: VlcTick) -> Stime {
        let s = self.scale as i128;
        let t128 = t as i128;
        let cf = CLOCK_FREQ as i128;
        let v = t128 / cf;
        let r = t128 % cf;
        (v * s + (r * s) / cf) as Stime
    }
}

/// Attribute type identifiers (`adaptive::playlist::AbstractAttr::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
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

/// Inheritable attribute payload (`adaptive::playlist::AbstractAttr` variants).
#[derive(Clone)]
pub enum AttrValue {
    Timescale(Timescale),
    Duration(Stime),
    StartNumber(u64),
    AvailabilityTimeOffset(VlcTick),
    AvailabilityTimeComplete(bool),
    Timeline(Rc<RefCell<SegmentTimeline>>),
    SegmentTemplate(Rc<RefCell<SegmentTemplate>>),
}

impl AttrValue {
    pub fn attr_type(&self) -> AttrType {
        match self {
            Self::Timescale(_) => AttrType::Timescale,
            Self::Duration(_) => AttrType::Duration,
            Self::StartNumber(_) => AttrType::StartNumber,
            Self::AvailabilityTimeOffset(_) => AttrType::AvailabilityTimeOffset,
            Self::AvailabilityTimeComplete(_) => AttrType::AvailabilityTimeComplete,
            Self::Timeline(_) => AttrType::Timeline,
            Self::SegmentTemplate(_) => AttrType::SegmentTemplate,
        }
    }

    pub fn is_valid(&self) -> bool {
        match self {
            Self::Timescale(ts) => ts.is_valid(),
            Self::Duration(d) => *d > 0,
            _ => true,
        }
    }
}

/// Node in the playlist inheritance hierarchy (`adaptive::playlist::AttrsNode`).
pub struct AttrsNode {
    pub node_type: AttrType,
    pub parent: Option<Weak<RefCell<AttrsNode>>>,
    pub props: Vec<AttrValue>,
    pub is_canonical_root: bool,
}

impl AttrsNode {
    pub fn new(node_type: AttrType, parent: Option<Weak<RefCell<AttrsNode>>>) -> Rc<RefCell<Self>> {
        Rc::new(RefCell::new(Self {
            node_type,
            parent,
            props: Vec::new(),
            is_canonical_root: node_type == AttrType::SegmentInformation,
        }))
    }

    pub fn set_parent(&mut self, parent: Option<Weak<RefCell<AttrsNode>>>) {
        self.parent = parent;
    }

    /// Prepends an attribute, matching `AttrsNode::addAttribute` (`push_front`).
    pub fn add_attribute(&mut self, attr: AttrValue) {
        self.props.insert(0, attr);
    }

    /// Replaces the first attribute of the same type, or inserts at front.
    pub fn replace_attribute(&mut self, attr: AttrValue) {
        let ty = attr.attr_type();
        if let Some(pos) = self.props.iter().position(|p| p.attr_type() == ty) {
            self.props.remove(pos);
        }
        self.props.insert(0, attr);
    }

    pub fn get_attribute(&self, ty: AttrType) -> Option<AttrValue> {
        self.props.iter().find(|p| p.attr_type() == ty).cloned()
    }

    /// Walks up the node hierarchy to resolve an inherited valid attribute.
    pub fn inherit_attribute(&self, ty: AttrType) -> Option<AttrValue> {
        if let Some(local) = self.get_attribute(ty) {
            if local.is_valid() {
                return Some(local);
            }
        }

        let mut cursor = self.parent.as_ref().and_then(Weak::upgrade);
        while let Some(node_rc) = cursor {
            let node = node_rc.borrow();
            if let Some(attr) = node.get_attribute(ty) {
                if attr.is_valid() {
                    return Some(attr);
                }
            }
            cursor = node.parent.as_ref().and_then(Weak::upgrade);
        }
        None
    }

    pub fn inherit_duration(&self) -> Stime {
        match self.inherit_attribute(AttrType::Duration) {
            Some(AttrValue::Duration(d)) => d,
            _ => 0,
        }
    }

    pub fn inherit_start_number(&self) -> u64 {
        match self.inherit_attribute(AttrType::StartNumber) {
            Some(AttrValue::StartNumber(n)) => n,
            _ => u64::MAX,
        }
    }

    pub fn inherit_timescale(&self) -> Timescale {
        match self.inherit_attribute(AttrType::Timescale) {
            Some(AttrValue::Timescale(ts)) => ts,
            _ => Timescale::new(1),
        }
    }

    pub fn inherit_segment_timeline(&self) -> Option<Rc<RefCell<SegmentTimeline>>> {
        match self.inherit_attribute(AttrType::Timeline) {
            Some(AttrValue::Timeline(tl)) => Some(tl),
            _ => None,
        }
    }
}

/// Element in a `SegmentTimeline` (`SegmentTimeline::Element`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TimelineElement {
    pub number: u64,
    pub d: Stime,
    pub r: u64,
    pub t: Stime,
}

impl TimelineElement {
    pub const fn new(number: u64, d: Stime, r: u64, t: Stime) -> Self {
        Self { number, d, r, t }
    }

    pub const fn contains(&self, time: Stime) -> bool {
        let span = (self.r as i128 + 1).saturating_mul(self.d as i128);
        let end = (self.t as i128).saturating_add(span);
        (time as i128) >= (self.t as i128) && (time as i128) < end
    }
}

/// `adaptive::playlist::SegmentTimeline`.
pub struct SegmentTimeline {
    pub attrs: Rc<RefCell<AttrsNode>>,
    elements: Vec<TimelineElement>,
    total_length: Stime,
}

impl SegmentTimeline {
    pub fn new(parent: Option<Weak<RefCell<AttrsNode>>>) -> Rc<RefCell<Self>> {
        let attrs = AttrsNode::new(AttrType::Timeline, parent);
        Rc::new(RefCell::new(Self {
            attrs,
            elements: Vec::new(),
            total_length: 0,
        }))
    }

    pub fn add_element(&mut self, number: u64, d: Stime, r: u64, mut t: Stime) {
        if !self.elements.is_empty() && t == 0 {
            if let Some(prev) = self.elements.last() {
                t = prev.t.saturating_add(prev.d.saturating_mul(prev.r as Stime + 1));
            }
        }
        self.elements.push(TimelineElement::new(number, d, r, t));
        self.total_length = self
            .total_length
            .saturating_add(d.saturating_mul(r as Stime + 1));
    }

    pub fn inherit_timescale(&self) -> Timescale {
        self.attrs.borrow().inherit_timescale()
    }

    pub fn min_element_number(&self) -> u64 {
        self.elements.first().map_or(0, |e| e.number)
    }

    pub fn max_element_number(&self) -> u64 {
        self.elements.last().map_or(0, |e| e.number.saturating_add(e.r))
    }

    pub fn get_total_length(&self) -> Stime {
        self.total_length
    }

    pub fn get_min_ahead_scaled_time(&self, number: u64) -> Stime {
        if self.elements.is_empty()
            || self.min_element_number() > number
            || self.max_element_number() < number
        {
            return 0;
        }
        let mut total_scaled_time: Stime = 0;
        for el in self.elements.iter().rev() {
            if number > el.number.saturating_add(el.r) {
                break;
            } else if number < el.number {
                total_scaled_time = total_scaled_time
                    .saturating_add(el.d.saturating_mul(el.r as Stime + 1));
            } else {
                let remaining = el.number.saturating_add(el.r) - number;
                total_scaled_time =
                    total_scaled_time.saturating_add(el.d.saturating_mul(remaining as Stime));
            }
        }
        total_scaled_time
    }

    pub fn get_element_number_by_scaled_playback_time(&self, scaled: Stime) -> u64 {
        if self.elements.is_empty() {
            return 0;
        }
        let mut prev_el: Option<&TimelineElement> = None;
        for el in &self.elements {
            if scaled >= el.t {
                let end = (el.t as i128) + (el.d as i128) * (el.r as i128 + 1);
                if (scaled as i128) < end && el.d > 0 {
                    return el.number + ((scaled - el.t) / el.d) as u64;
                }
            } else {
                return match prev_el {
                    Some(prev) => prev.number.saturating_add(prev.r),
                    None => el.number,
                };
            }
            prev_el = Some(el);
        }
        prev_el.map_or(0, |p| p.number.saturating_add(p.r))
    }

    pub fn get_scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(Stime, Stime)> {
        for el in &self.elements {
            if number >= el.number && number <= el.number.saturating_add(el.r) {
                let offset = (number - el.number) as Stime;
                let time = el.t.saturating_add(el.d.saturating_mul(offset));
                return Some((time, el.d));
            }
        }
        None
    }

    pub fn get_scaled_playback_time_by_element_number(&self, number: u64) -> Stime {
        self.get_scaled_playback_time_duration_by_segment_number(number)
            .map_or(0, |(t, _)| t)
    }

    pub fn prune_by_sequence_number(&mut self, number: u64) -> usize {
        let mut pruned_now = 0usize;
        while let Some(el) = self.elements.first_mut() {
            if el.number >= number {
                break;
            } else if el.number.saturating_add(el.r) >= number {
                let count = number - el.number;
                el.number += count;
                el.t = el.t.saturating_add(el.d.saturating_mul(count as Stime));
                el.r -= count;
                pruned_now += count as usize;
                self.total_length = self
                    .total_length
                    .saturating_sub(el.d.saturating_mul(count as Stime));
                break;
            } else {
                let count = el.r as usize + 1;
                let span = el.d.saturating_mul(el.r as Stime + 1);
                pruned_now += count;
                self.total_length = self.total_length.saturating_sub(span);
                self.elements.remove(0);
            }
        }
        pruned_now
    }
}

/// Virtual templated segment (`adaptive::playlist::SegmentTemplateSegment`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentTemplateSegment {
    pub source_url: String,
    pub start_time: Stime,
    pub duration: Stime,
    pub templated: bool,
}

impl SegmentTemplateSegment {
    pub fn new() -> Self {
        Self {
            source_url: String::new(),
            start_time: 0,
            duration: 0,
            templated: true,
        }
    }

    pub fn set_source_url(&mut self, url: &str) {
        self.source_url = url.to_owned();
    }
}

/// Playlist metadata (`adaptive::playlist::BasePlaylist`).
pub struct BasePlaylist {
    pub attrs: Rc<RefCell<AttrsNode>>,
    pub duration: VlcTick,
    pub availability_start_time: VlcTick,
    pub availability_end_time: VlcTick,
    pub live: bool,
    pub periods: Vec<Rc<RefCell<BasePeriod>>>,
}

impl BasePlaylist {
    pub fn new() -> Rc<RefCell<Self>> {
        Rc::new(RefCell::new(Self {
            attrs: AttrsNode::new(AttrType::Playlist, None),
            duration: 0,
            availability_start_time: 0,
            availability_end_time: 0,
            live: false,
            periods: Vec::new(),
        }))
    }

    pub fn is_live(&self) -> bool {
        self.live
    }

    pub fn add_period(playlist: &Rc<RefCell<Self>>, period: Rc<RefCell<BasePeriod>>) {
        let parent_attrs = Rc::downgrade(&playlist.borrow().attrs);
        period.borrow().attrs.borrow_mut().set_parent(Some(parent_attrs));
        period.borrow_mut().playlist = Some(Rc::downgrade(playlist));
        playlist.borrow_mut().periods.push(period);
    }
}

/// Period container (`adaptive::playlist::BasePeriod`).
pub struct BasePeriod {
    pub attrs: Rc<RefCell<AttrsNode>>,
    pub playlist: Option<Weak<RefCell<BasePlaylist>>>,
    pub start_time: VlcTick,
    pub duration: VlcTick,
    pub adaptation_sets: Vec<Rc<RefCell<AdaptationSet>>>,
}

impl BasePeriod {
    pub fn new(playlist: Option<&Rc<RefCell<BasePlaylist>>>) -> Rc<RefCell<Self>> {
        let parent_attrs = playlist.map(|p| Rc::downgrade(&p.borrow().attrs));
        Rc::new(RefCell::new(Self {
            attrs: AttrsNode::new(AttrType::SegmentInformation, parent_attrs),
            playlist: playlist.map(Rc::downgrade),
            start_time: 0,
            duration: 0,
            adaptation_sets: Vec::new(),
        }))
    }

    pub fn add_adaptation_set(period: &Rc<RefCell<Self>>, set: Rc<RefCell<AdaptationSet>>) {
        let parent_attrs = Rc::downgrade(&period.borrow().attrs);
        set.borrow().attrs.borrow_mut().set_parent(Some(parent_attrs));
        set.borrow_mut().period = Some(Rc::downgrade(period));
        period.borrow_mut().adaptation_sets.push(set);
    }
}

/// AdaptationSet container (`dash::mpd::AdaptationSet`).
pub struct AdaptationSet {
    pub attrs: Rc<RefCell<AttrsNode>>,
    pub period: Option<Weak<RefCell<BasePeriod>>>,
    pub representations: Vec<Rc<RefCell<Representation>>>,
}

impl AdaptationSet {
    pub fn new(period: Option<&Rc<RefCell<BasePeriod>>>) -> Rc<RefCell<Self>> {
        let parent_attrs = period.map(|p| Rc::downgrade(&p.borrow().attrs));
        Rc::new(RefCell::new(Self {
            attrs: AttrsNode::new(AttrType::SegmentInformation, parent_attrs),
            period: period.map(Rc::downgrade),
            representations: Vec::new(),
        }))
    }

    pub fn add_representation(set: &Rc<RefCell<Self>>, rep: Rc<RefCell<Representation>>) {
        let parent_attrs = Rc::downgrade(&set.borrow().attrs);
        rep.borrow().attrs.borrow_mut().set_parent(Some(parent_attrs));
        rep.borrow_mut().adaptation_set = Some(Rc::downgrade(set));
        set.borrow_mut().representations.push(rep);
    }
}

/// DASH representation (`dash::mpd::Representation`).
pub struct Representation {
    pub attrs: Rc<RefCell<AttrsNode>>,
    pub adaptation_set: Option<Weak<RefCell<AdaptationSet>>>,
    pub id: String,
    pub bandwidth: u64,
}

impl Representation {
    pub fn new(adaptation_set: Option<&Rc<RefCell<AdaptationSet>>>) -> Rc<RefCell<Self>> {
        let parent_attrs = adaptation_set.map(|s| Rc::downgrade(&s.borrow().attrs));
        Rc::new(RefCell::new(Self {
            attrs: AttrsNode::new(AttrType::SegmentInformation, parent_attrs),
            adaptation_set: adaptation_set.map(Rc::downgrade),
            id: String::new(),
            bandwidth: 0,
        }))
    }

    pub fn add_attribute(&self, attr: AttrValue) {
        self.attrs.borrow_mut().add_attribute(attr);
    }

    pub fn get_playlist(&self) -> Option<Rc<RefCell<BasePlaylist>>> {
        let set = self.adaptation_set.as_ref()?.upgrade()?;
        let period = set.borrow().period.as_ref()?.upgrade()?;
        let playlist = period.borrow().playlist.as_ref()?.upgrade()?;
        Some(playlist)
    }

    pub fn get_period_start(&self) -> VlcTick {
        self.adaptation_set
            .as_ref()
            .and_then(Weak::upgrade)
            .and_then(|s| s.borrow().period.as_ref().and_then(Weak::upgrade))
            .map_or(0, |p| p.borrow().start_time)
    }

    pub fn get_period_duration(&self) -> VlcTick {
        self.adaptation_set
            .as_ref()
            .and_then(Weak::upgrade)
            .and_then(|s| s.borrow().period.as_ref().and_then(Weak::upgrade))
            .map_or(0, |p| p.borrow().duration)
    }

    /// Computes scaled presentation time for a segment number (`Representation::getScaledTimeBySegmentNumber`).
    pub fn get_scaled_time_by_segment_number(&self, index: u64, templ: &SegmentTemplate) -> Stime {
        if let Some(tl) = templ.inherit_segment_timeline() {
            return tl
                .borrow()
                .get_scaled_playback_time_by_element_number(index);
        }
        let dur = templ.inherit_duration();
        if dur != 0 {
            return dur.saturating_mul(index as Stime);
        }
        0
    }

    /// Resolves DASH template variables (`$Number$`, `$Time$`, `$Bandwidth$`, `$RepresentationID$`, `$$`).
    pub fn contextualize(
        &self,
        number: usize,
        component: &str,
        templ: Option<&SegmentTemplate>,
    ) -> String {
        let Some(templ) = templ else {
            return component.to_owned();
        };
        let bytes = component.as_bytes();
        let mut out = String::with_capacity(component.len());
        let mut pos = 0usize;

        while pos < bytes.len() {
            if bytes[pos] == b'$' {
                if let Some(token) = parse_dash_token(component, pos) {
                    match token.kind {
                        DashTokenKind::Escape => out.push('$'),
                        DashTokenKind::Representation => out.push_str(&self.id),
                        DashTokenKind::Number => {
                            out.push_str(&format_dash_uint(number as u64, token.width));
                        }
                        DashTokenKind::Bandwidth => {
                            out.push_str(&format_dash_uint(self.bandwidth, token.width));
                        }
                        DashTokenKind::Time => {
                            let t = self.get_scaled_time_by_segment_number(number as u64, templ);
                            out.push_str(&format_dash_uint(t as u64, token.width));
                        }
                    }
                    pos += token.full_len;
                    continue;
                }
            }
            let ch = component[pos..].chars().next().unwrap_or('\0');
            out.push(ch);
            pos += ch.len_utf8();
        }
        out
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum DashTokenKind {
    Escape,
    Time,
    Bandwidth,
    Representation,
    Number,
}

#[derive(Debug, Copy, Clone)]
struct DashToken {
    kind: DashTokenKind,
    full_len: usize,
    width: Option<usize>,
}

fn parse_dash_token(s: &str, pos: usize) -> Option<DashToken> {
    let rest = s.get(pos..)?;
    if rest.len() < 2 || !rest.starts_with('$') {
        return None;
    }
    if rest.as_bytes()[1] == b'$' {
        return Some(DashToken {
            kind: DashTokenKind::Escape,
            full_len: 2,
            width: None,
        });
    }
    if let Some((full_len, width)) = match_token(rest, "RepresentationID", false) {
        return Some(DashToken {
            kind: DashTokenKind::Representation,
            full_len,
            width,
        });
    }
    if let Some((full_len, width)) = match_token(rest, "Time", true) {
        return Some(DashToken {
            kind: DashTokenKind::Time,
            full_len,
            width,
        });
    }
    if let Some((full_len, width)) = match_token(rest, "Number", true) {
        return Some(DashToken {
            kind: DashTokenKind::Number,
            full_len,
            width,
        });
    }
    if let Some((full_len, width)) = match_token(rest, "Bandwidth", true) {
        return Some(DashToken {
            kind: DashTokenKind::Bandwidth,
            full_len,
            width,
        });
    }
    None
}

fn match_token(rest: &str, name: &str, allow_fmt: bool) -> Option<(usize, Option<usize>)> {
    let after_dollar = rest.get(1..)?;
    if !after_dollar.starts_with(name) {
        return None;
    }
    let tail = after_dollar.get(name.len()..)?;
    if tail.starts_with('$') {
        return Some((1 + name.len() + 1, None));
    }
    if allow_fmt {
        if let Some(fmt_body) = tail.strip_prefix('%') {
            let end_idx = fmt_body.find('$')?;
            let spec = fmt_body.get(..end_idx)?;
            let digits = spec.strip_suffix('d')?;
            let width = if digits.is_empty() {
                1
            } else if digits.bytes().all(|b| b.is_ascii_digit()) {
                digits.parse::<usize>().ok()?
            } else {
                return None;
            };
            return Some((1 + name.len() + 1 + end_idx + 1, Some(width)));
        }
    }
    None
}

fn format_dash_uint(val: u64, width: Option<usize>) -> String {
    match width {
        Some(w) if w > 0 => format!("{val:0w$}"),
        _ => val.to_string(),
    }
}

/// `adaptive::playlist::SegmentTemplate`.
pub struct SegmentTemplate {
    pub attrs: Rc<RefCell<AttrsNode>>,
    pub parent_representation: Option<Weak<RefCell<Representation>>>,
    pub virtual_segment: RefCell<SegmentTemplateSegment>,
}

impl SegmentTemplate {
    pub fn new(
        virtual_segment: SegmentTemplateSegment,
        parent: Option<&Rc<RefCell<Representation>>>,
    ) -> Rc<RefCell<Self>> {
        let parent_attrs = parent.map(|p| Rc::downgrade(&p.borrow().attrs));
        Rc::new(RefCell::new(Self {
            attrs: AttrsNode::new(AttrType::SegmentTemplate, parent_attrs),
            parent_representation: parent.map(Rc::downgrade),
            virtual_segment: RefCell::new(virtual_segment),
        }))
    }

    pub fn attach_to_representation(
        templ: &Rc<RefCell<Self>>,
        rep: &Rc<RefCell<Representation>>,
    ) {
        let parent_attrs = Rc::downgrade(&rep.borrow().attrs);
        templ.borrow().attrs.borrow_mut().set_parent(Some(parent_attrs));
        templ.borrow_mut().parent_representation = Some(Rc::downgrade(rep));
        rep.borrow().add_attribute(AttrValue::SegmentTemplate(Rc::clone(templ)));
    }

    pub fn add_attribute(&self, attr: AttrValue) {
        if let AttrValue::Timeline(ref tl) = attr {
            tl.borrow()
                .attrs
                .borrow_mut()
                .set_parent(Some(Rc::downgrade(&self.attrs)));
        }
        self.attrs.borrow_mut().add_attribute(attr);
    }

    pub fn set_source_url(&self, url: &str) {
        self.virtual_segment.borrow_mut().set_source_url(url);
    }

    pub fn inherit_start_number(&self) -> u64 {
        self.attrs.borrow().inherit_start_number()
    }

    pub fn inherit_duration(&self) -> Stime {
        self.attrs.borrow().inherit_duration()
    }

    pub fn inherit_timescale(&self) -> Timescale {
        self.attrs.borrow().inherit_timescale()
    }

    pub fn inherit_segment_timeline(&self) -> Option<Rc<RefCell<SegmentTimeline>>> {
        self.attrs.borrow().inherit_segment_timeline()
    }

    /// Returns the starting segment sequence number (`getStartSegmentNumber`).
    pub fn get_start_segment_number(&self) -> u64 {
        if let Some(tl) = self.inherit_segment_timeline() {
            tl.borrow().min_element_number()
        } else {
            self.inherit_start_number()
        }
    }

    /// Computes live template segment number (`getLiveTemplateNumber`).
    pub fn get_live_template_number(&self, mut playback_time: VlcTick, abs: bool) -> u64 {
        let mut number = self.inherit_start_number();
        let dur = self.inherit_duration();
        if dur != 0 {
            let timescale = self.inherit_timescale();
            if abs {
                if let Some(rep_rc) = self
                    .parent_representation
                    .as_ref()
                    .and_then(Weak::upgrade)
                {
                    let rep = rep_rc.borrow();
                    let mut stream_start = rep
                        .get_playlist()
                        .map_or(0, |pl| pl.borrow().availability_start_time);
                    stream_start += rep.get_period_start();
                    playback_time -= stream_start;
                }
            }
            let elapsed = timescale.to_scaled(playback_time) - dur;
            if elapsed > 0 {
                number = number.saturating_add((elapsed / dur) as u64);
            }
        }
        number
    }

    /// Computes minimum buffered time ahead of `number` (`getMinAheadTime`).
    pub fn get_min_ahead_time(&self, number: u64) -> VlcTick {
        let now_sec = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        self.get_min_ahead_time_at(number, vlc_tick_from_sec(now_sec))
    }

    /// Deterministic variant of `get_min_ahead_time` with explicit wall-clock `now`.
    pub fn get_min_ahead_time_at(&self, number: u64, now: VlcTick) -> VlcTick {
        if let Some(tl) = self.inherit_segment_timeline() {
            let tl_ref = tl.borrow();
            let timescale = tl_ref.inherit_timescale();
            timescale.to_time(tl_ref.get_min_ahead_scaled_time(number))
        } else {
            let timescale = self.inherit_timescale();
            let dur = self.inherit_duration();
            if dur == 0 {
                return 0;
            }
            let current = self.get_live_template_number(now, true);
            let diff = current as i128 - number as i128;
            let len = (diff * dur as i128) as Stime;
            timescale.to_time(len)
        }
    }

    pub fn get_scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(Stime, Stime, Timescale)> {
        if number == u64::MAX {
            return None;
        }
        if let Some(tl) = self.inherit_segment_timeline() {
            let tl_ref = tl.borrow();
            let timescale = tl_ref.inherit_timescale();
            let (stime, sdur) =
                tl_ref.get_scaled_playback_time_duration_by_segment_number(number)?;
            Some((stime, sdur, timescale))
        } else {
            let timescale = self.inherit_timescale();
            let start_number = self.inherit_start_number();
            if number < start_number {
                return None;
            }
            let sduration = self.inherit_duration();
            let stime = ((number - start_number) as Stime).saturating_mul(sduration);
            Some((stime, sduration, timescale))
        }
    }

    /// Resolves playback `(time, duration)` for segment `number`.
    pub fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        if number == u64::MAX {
            return None;
        }
        let (stime, sdur, timescale) =
            self.get_scaled_playback_time_duration_by_segment_number(number)?;
        Some((timescale.to_time(stime), timescale.to_time(sdur)))
    }

    /// Resolves segment number for playback `time` (`getSegmentNumberByTime`).
    pub fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        if let Some(tl) = self.inherit_segment_timeline() {
            let tl_ref = tl.borrow();
            let timescale = tl_ref.inherit_timescale();
            let st = timescale.to_scaled(time);
            return Some(tl_ref.get_element_number_by_scaled_playback_time(st));
        }

        let duration = self.inherit_duration();
        let rep_rc = self
            .parent_representation
            .as_ref()
            .and_then(Weak::upgrade)?;
        if duration != 0 {
            let rep = rep_rc.borrow();
            let playlist_rc = rep.get_playlist()?;
            let playlist = playlist_rc.borrow();
            if playlist.is_live() {
                let now_sec = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs() as i64);
                let now = vlc_tick_from_sec(now_sec);
                if time >= playlist.availability_start_time && time < now {
                    return Some(self.get_live_template_number(time, true));
                } else if now - playlist.availability_start_time > time {
                    return Some(self.get_live_template_number(time, false));
                } else {
                    return None;
                }
            } else {
                let timescale = self.inherit_timescale();
                let mut num = self.inherit_start_number();
                num = num.saturating_add((timescale.to_scaled(time) / duration) as u64);
                return Some(num);
            }
        }
        None
    }

    /// Populates and returns the virtual segment for `number` (`getMediaSegment`).
    pub fn get_media_segment(&self, number: u64) -> Option<SegmentTemplateSegment> {
        if let Some(tl) = self.inherit_segment_timeline() {
            let tl_ref = tl.borrow();
            if tl_ref.max_element_number() < number || tl_ref.min_element_number() > number {
                return None;
            }
        }
        if let Some((start_time, duration, _)) =
            self.get_scaled_playback_time_duration_by_segment_number(number)
        {
            let mut seg = self.virtual_segment.borrow_mut();
            seg.start_time = start_time;
            seg.duration = duration;
        }
        Some(self.virtual_segment.borrow().clone())
    }

    /// Returns the next available segment at or after `pos` (`getNextMediaSegment`).
    pub fn get_next_media_segment(
        &self,
        pos: u64,
    ) -> (Option<SegmentTemplateSegment>, u64, bool) {
        let mut new_pos = pos;
        if let Some(tl) = self.inherit_segment_timeline() {
            let tl_ref = tl.borrow();
            new_pos = tl_ref.min_element_number().max(pos);
            if tl_ref.max_element_number() < pos {
                return (None, new_pos, false);
            }
        } else if let Some(rep_rc) = self
            .parent_representation
            .as_ref()
            .and_then(Weak::upgrade)
        {
            let rep = rep_rc.borrow();
            if let Some(pl_rc) = rep.get_playlist() {
                let pl = pl_rc.borrow();
                if !pl.is_live() {
                    let timescale = self.inherit_timescale();
                    let segment_duration = self.inherit_duration();
                    let mut total_duration = rep.get_period_duration();
                    if total_duration == 0 {
                        total_duration = pl.duration;
                    }
                    if total_duration != 0 && segment_duration != 0 {
                        let scaled_total = timescale.to_scaled(total_duration);
                        let end_num = self.inherit_start_number().saturating_add(
                            ((scaled_total + segment_duration - 1) / segment_duration) as u64,
                        );
                        if pos >= end_num {
                            return (None, pos, false);
                        }
                    }
                }
            }
            new_pos = self.inherit_start_number().max(pos);
        }

        if let Some((start_time, duration, _)) =
            self.get_scaled_playback_time_duration_by_segment_number(new_pos)
        {
            let mut seg = self.virtual_segment.borrow_mut();
            seg.start_time = start_time;
            seg.duration = duration;
        }
        (Some(self.virtual_segment.borrow().clone()), new_pos, false)
    }

    pub fn prune_by_playback_time(&self, time: VlcTick) {
        if let Some(tl) = self.inherit_segment_timeline() {
            let mut tl_ref = tl.borrow_mut();
            let timescale = tl_ref.inherit_timescale();
            let num = tl_ref.get_element_number_by_scaled_playback_time(timescale.to_scaled(time));
            tl_ref.prune_by_sequence_number(num);
        }
    }

    pub fn prune_by_sequence_number(&self, number: u64) -> usize {
        if let Some(tl) = self.inherit_segment_timeline() {
            tl.borrow_mut().prune_by_sequence_number(number)
        } else {
            0
        }
    }
}

fn expect(cond: bool, msg: &'static str) -> VlcResult<()> {
    if cond {
        Ok(())
    } else {
        Err(VlcError::Generic(msg.to_owned()))
    }
}

/// Faithful port of `int SegmentTemplate_test()` from
/// `modules/demux/adaptive/test/playlist/SegmentTemplate.cpp`.
pub fn segment_template_test() -> VlcResult<()> {
    let pl = BasePlaylist::new();
    let period = BasePeriod::new(Some(&pl));
    let set = AdaptationSet::new(Some(&period));
    let rep = Representation::new(Some(&set));

    AdaptationSet::add_representation(&set, Rc::clone(&rep));
    BasePeriod::add_adaptation_set(&period, Rc::clone(&set));
    BasePlaylist::add_period(&pl, Rc::clone(&period));

    let timescale = Timescale::new(100);
    rep.borrow().add_attribute(AttrValue::Timescale(timescale));

    let templ = SegmentTemplate::new(SegmentTemplateSegment::new(), Some(&rep));
    SegmentTemplate::attach_to_representation(&templ, &rep);
    templ.borrow().add_attribute(AttrValue::StartNumber(11));

    let res = rep
        .borrow()
        .contextualize(0, "$Number$.m4v", Some(&templ.borrow()));
    expect(res == "0.m4v", "contextualize(0, \"$Number$.m4v\") == \"0.m4v\"")?;

    // No timeline, no start/end, no segment duration known
    expect(
        templ.borrow().get_start_segment_number() == 11,
        "getStartSegmentNumber() == 11",
    )?;
    expect(
        templ
            .borrow()
            .get_segment_number_by_time(timescale.to_time(0))
            .is_none(),
        "getSegmentNumberByTime(0) == false",
    )?;
    expect(
        templ.borrow().get_min_ahead_time(11) == 0,
        "getMinAheadTime(11) == 0",
    )?;

    // No timeline, no start/end, duration known
    rep.borrow().add_attribute(AttrValue::Duration(100));
    let number = templ
        .borrow()
        .get_segment_number_by_time(timescale.to_time(500));
    expect(number == Some(11 + 5), "getSegmentNumberByTime(500) == 11 + 5")?;

    let time_dur = templ
        .borrow()
        .get_playback_time_duration_by_segment_number(11 + 2);
    expect(
        time_dur == Some((timescale.to_time(2 * 100), timescale.to_time(100))),
        "getPlaybackTimeDurationBySegmentNumber(11 + 2)",
    )?;
    expect(
        templ.borrow().get_media_segment(11 + 2).is_some(),
        "getMediaSegment(11 + 2) != nullptr",
    )?;

    // start/end, duration known
    let now = timescale.to_time(1_000_000);
    pl.borrow_mut().availability_start_time = now;
    pl.borrow_mut().availability_end_time = now + timescale.to_time(100 * 20);
    expect(
        templ.borrow().get_live_template_number(now, true)
            == templ.borrow().get_start_segment_number(),
        "getLiveTemplateNumber(now, true) == startSegmentNumber",
    )?;
    expect(
        templ
            .borrow()
            .get_live_template_number(now + timescale.to_time(100) * 2 + 1, true)
            == templ.borrow().get_start_segment_number() + 1,
        "getLiveTemplateNumber(now + 2*dur + 1, true) == startSegmentNumber + 1",
    )?;

    // reset
    pl.borrow_mut().availability_start_time = 0;
    pl.borrow_mut().availability_end_time = 0;

    // timeline
    const START: Stime = 1337;
    let timeline = SegmentTimeline::new(None);
    templ
        .borrow()
        .add_attribute(AttrValue::Timeline(Rc::clone(&timeline)));
    timeline.borrow_mut().add_element(44, 100, 4, START);
    timeline
        .borrow_mut()
        .add_element(44 + 5, 33, 4, START + 5 * 100);

    expect(
        templ.borrow().get_media_segment(44 - 1).is_none(),
        "getMediaSegment(44 - 1) == nullptr",
    )?;
    expect(
        templ.borrow().get_media_segment(44 + 5 + 4).is_some(),
        "getMediaSegment(44 + 5 + 4) != nullptr",
    )?;
    expect(
        templ.borrow().get_media_segment(44 + 5 + 5).is_none(),
        "getMediaSegment(44 + 5 + 5) == nullptr",
    )?;
    expect(
        templ.borrow().get_start_segment_number() == 44,
        "getStartSegmentNumber() == 44",
    )?;
    expect(
        templ
            .borrow()
            .get_segment_number_by_time(timescale.to_time(START + 5 * 100 + 2))
            == Some(44 + 5),
        "getSegmentNumberByTime(START + 5 * 100 + 2) == 44 + 5",
    )?;
    expect(
        templ
            .borrow()
            .get_playback_time_duration_by_segment_number(44 + 6)
            == Some((
                timescale.to_time(START + 5 * 100 + 33),
                timescale.to_time(33),
            )),
        "getPlaybackTimeDurationBySegmentNumber(44 + 6)",
    )?;
    expect(
        templ.borrow().get_min_ahead_time(44 + 6) == timescale.to_time(3 * 33),
        "getMinAheadTime(44 + 6) == ToTime(3 * 33)",
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upstream_segment_template_test_passes() {
        assert_eq!(segment_template_test(), Ok(()));
    }

    #[test]
    fn timescale_roundtrip_and_zero_scale() {
        let zero = Timescale::new(0);
        assert!(!zero.is_valid());
        assert_eq!(zero.to_time(500), 0);

        let ts = Timescale::new(100);
        assert!(ts.is_valid());
        assert_eq!(ts.to_time(250), 2_500_000);
        assert_eq!(ts.to_scaled(2_500_000), 250);
        assert_eq!(ts.to_scaled(2_000_001), 200);
    }

    #[test]
    fn dash_contextualize_formats_and_escapes() {
        let rep = Representation::new(None);
        {
            let mut r = rep.borrow_mut();
            r.id = "video_1080p".to_owned();
            r.bandwidth = 4_500_000;
        }
        rep.borrow().add_attribute(AttrValue::Duration(200));
        let templ = SegmentTemplate::new(SegmentTemplateSegment::new(), Some(&rep));
        SegmentTemplate::attach_to_representation(&templ, &rep);

        let r = rep.borrow();
        let t = templ.borrow();
        let url = r.contextualize(
            7,
            "$$/$RepresentationID$/seg-$Number%04d$-$Time$-$Bandwidth$.m4s",
            Some(&t),
        );
        assert_eq!(url, "$/video_1080p/seg-0007-1400-4500000.m4s");
    }

    #[test]
    fn vod_next_segment_respects_bounds_and_pruning() {
        let pl = BasePlaylist::new();
        pl.borrow_mut().duration = vlc_tick_from_sec(5);
        let period = BasePeriod::new(Some(&pl));
        let set = AdaptationSet::new(Some(&period));
        let rep = Representation::new(Some(&set));
        AdaptationSet::add_representation(&set, Rc::clone(&rep));
        BasePeriod::add_adaptation_set(&period, Rc::clone(&set));
        BasePlaylist::add_period(&pl, Rc::clone(&period));

        rep.borrow()
            .add_attribute(AttrValue::Timescale(Timescale::new(100)));
        rep.borrow().add_attribute(AttrValue::Duration(100));
        let templ = SegmentTemplate::new(SegmentTemplateSegment::new(), Some(&rep));
        SegmentTemplate::attach_to_representation(&templ, &rep);
        templ.borrow().add_attribute(AttrValue::StartNumber(1));

        let (seg, pos, gap) = templ.borrow().get_next_media_segment(0);
        assert!(seg.is_some());
        assert_eq!(pos, 1);
        assert!(!gap);

        let (end_seg, _, _) = templ.borrow().get_next_media_segment(6);
        assert!(end_seg.is_none());

        let timeline = SegmentTimeline::new(None);
        templ
            .borrow()
            .add_attribute(AttrValue::Timeline(Rc::clone(&timeline)));
        timeline.borrow_mut().add_element(10, 100, 3, 1000);
        assert_eq!(templ.borrow().prune_by_sequence_number(12), 2);
        assert_eq!(templ.borrow().get_start_segment_number(), 12);
    }
}
