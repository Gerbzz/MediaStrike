//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/SegmentInformation.cpp`
//! (with companion declarations from `SegmentInformation.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/playlist/SegmentInformation.cpp`
//! - Copyright (C) 2014 - VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`) /
//!   GNU General Public License v2.0 or later (`GPL-2.0-or-later`).

use std::fmt;

use crate::prelude::*;

/// Scaled media timestamp (`adaptive::stime_t`).
pub type Stime = i64;

/// Adaptive timescale converter (`adaptive::Timescale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale {
    scale: u64,
}

impl Timescale {
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    pub const fn value(self) -> u64 {
        self.scale
    }

    pub const fn is_valid(self) -> bool {
        self.scale != 0
    }

    pub fn to_time(self, t: Stime) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        let scale = self.scale as i128;
        let t128 = t as i128;
        let v = t128 / scale;
        let r = t128 % scale;
        let cf = CLOCK_FREQ as i128;
        (v * cf + r * cf / scale).clamp(i64::MIN as i128, i64::MAX as i128) as VlcTick
    }

    pub fn to_scaled(self, t: VlcTick) -> Stime {
        let cf = CLOCK_FREQ as i128;
        let scale = self.scale as i128;
        let t128 = t as i128;
        let v = t128 / cf;
        let r = t128 % cf;
        (v * scale + r * scale / cf).clamp(i64::MIN as i128, i64::MAX as i128) as Stime
    }
}

/// Unique identifier for playlist elements (`adaptive::ID`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct AdaptiveId(String);

impl AdaptiveId {
    pub fn from_str_id(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn from_u64(id: u64) -> Self {
        if id == 0 {
            Self(String::new())
        } else {
            Self(id.to_string())
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_valid(&self) -> bool {
        !self.0.is_empty()
    }
}

impl fmt::Display for AdaptiveId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Attribute type identifiers (`adaptive::playlist::AbstractAttr::Type`).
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

/// Common encryption method (`adaptive::encryption::CommonEncryption::Method`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CommonEncryptionMethod {
    #[default]
    None,
    Aes128,
    AesSample,
}

/// Common encryption parameters (`adaptive::encryption::CommonEncryption`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CommonEncryption {
    pub method: CommonEncryptionMethod,
    pub uri: String,
    pub iv: Vec<u8>,
}

impl CommonEncryption {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn merge_with(&mut self, other: &CommonEncryption) {
        if self.method == CommonEncryptionMethod::None && other.method != CommonEncryptionMethod::None {
            self.method = other.method;
        }
        if self.uri.is_empty() && !other.uri.is_empty() {
            self.uri = other.uri.clone();
        }
        if self.iv.is_empty() && !other.iv.is_empty() {
            self.iv = other.iv.clone();
        }
    }
}

/// URL path component (`adaptive::playlist::Url::Component`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UrlComponent {
    pub component: String,
    b_scheme: bool,
    b_dir: bool,
    b_absolute: bool,
}

impl UrlComponent {
    pub fn new(raw: impl Into<String>) -> Self {
        let component = raw.into();
        let mut b_scheme = false;
        let mut b_dir = false;
        let mut b_absolute = false;

        if !component.is_empty() {
            b_dir = component.ends_with('/');
            b_absolute = component.starts_with('/');
            if let Some(scheme_pos) = component.find("://") {
                if let Some(slash_pos) = component.find('/') {
                    b_scheme = scheme_pos + 1 == slash_pos;
                }
            }
        }

        Self {
            component,
            b_scheme,
            b_dir,
            b_absolute,
        }
    }

    pub fn has_scheme(&self) -> bool {
        self.b_scheme
    }

    pub fn is_dir(&self) -> bool {
        self.b_dir
    }

    pub fn is_absolute(&self) -> bool {
        self.b_absolute
    }
}

/// Hierarchical URL builder (`adaptive::playlist::Url`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Url {
    components: Vec<UrlComponent>,
}

impl Url {
    pub fn new() -> Self {
        Self {
            components: Vec::new(),
        }
    }

    pub fn from_component(comp: UrlComponent) -> Self {
        Self {
            components: vec![comp],
        }
    }

    pub fn from_str_url(raw: impl Into<String>) -> Self {
        let s = raw.into();
        if s.is_empty() {
            Self::new()
        } else {
            Self::from_component(UrlComponent::new(s))
        }
    }

    pub fn has_scheme(&self) -> bool {
        self.components.first().is_some_and(|c| c.b_scheme)
    }

    pub fn empty(&self) -> bool {
        self.components.is_empty()
    }

    pub fn prepend_component(&mut self, comp: UrlComponent) -> &mut Self {
        self.components.insert(0, comp);
        self
    }

    pub fn append_component(&mut self, comp: UrlComponent) -> &mut Self {
        if self.components.last().is_some_and(|c| !c.b_dir) {
            self.components.pop();
        }
        self.components.push(comp);
        self
    }

    pub fn prepend(&mut self, other: &Url) -> &mut Self {
        let mut combined = other.components.clone();
        combined.append(&mut self.components);
        self.components = combined;
        self
    }

    pub fn append(&mut self, other: &Url) -> &mut Self {
        if other.components.is_empty() {
            return self;
        }

        if !self.components.is_empty() && other.components[0].b_absolute {
            if self.components[0].b_scheme {
                self.components.truncate(1);
                let truncated = self.components[0].component.find("://").and_then(|scheme_pos| {
                    self.components[0].component[scheme_pos + 3..]
                        .find('/')
                        .map(|rel_path_pos| {
                            self.components[0].component[..scheme_pos + 3 + rel_path_pos].to_string()
                        })
                });
                if let Some(base_origin) = truncated {
                    self.components[0].component = base_origin;
                    self.components[0].b_dir = false;
                }
            }
        }

        if self.components.last().is_some_and(|c| !c.b_dir) {
            self.components.pop();
        }
        self.components.extend(other.components.iter().cloned());
        self
    }

    pub fn to_string_url(&self) -> String {
        let mut ret = String::new();
        for comp in &self.components {
            if ret.is_empty() {
                ret = comp.component.clone();
            } else {
                ret = resolve_relative_uri(&ret, &comp.component);
            }
        }
        ret
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string_url())
    }
}

fn resolve_relative_uri(base: &str, part: &str) -> String {
    if part.contains("://") {
        return part.to_string();
    }
    if part.starts_with('/') {
        if let Some(scheme_pos) = base.find("://") {
            if let Some(rel_path_pos) = base[scheme_pos + 3..].find('/') {
                return format!("{}{}", &base[..scheme_pos + 3 + rel_path_pos], part);
            }
            return format!("{}{}", base, part);
        }
        return part.to_string();
    }
    if base.ends_with('/') {
        format!("{}{}", base, part)
    } else if let Some(last_slash) = base.rfind('/') {
        if let Some(scheme_pos) = base.find("://") {
            if last_slash >= scheme_pos + 3 {
                return format!("{}{}", &base[..=last_slash], part);
            }
            return format!("{}/{}", base, part);
        }
        format!("{}{}", &base[..=last_slash], part)
    } else {
        part.to_string()
    }
}

/// Lightweight playlist metadata referenced by `SegmentInformation::getPlaylist`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BasePlaylistRef {
    pub url: Url,
    pub is_live: bool,
    pub duration: VlcTick,
    pub availability_start_time: VlcTick,
}

/// Index split point (`SegmentInformation::SplitPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SplitPoint {
    pub offset: usize,
    pub time: Stime,
    pub duration: Stime,
}

/// Byte-range sub-segment (`adaptive::playlist::SubSegment`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubSegment {
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_time: Stime,
    pub duration: Stime,
    pub sequence: u64,
}

impl SubSegment {
    pub fn new(start_byte: usize, end_byte: usize) -> Self {
        Self {
            start_byte,
            end_byte,
            start_time: 0,
            duration: 0,
            sequence: 0,
        }
    }
}

/// Media segment (`adaptive::playlist::Segment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Segment {
    pub source_url: Url,
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_time: Stime,
    pub duration: Stime,
    pub sequence: u64,
    pub discontinuity: bool,
    pub discontinuity_sequence_number: u64,
    pub display_time: VlcTick,
    pub encryption: CommonEncryption,
    pub templated: bool,
    pub subsegments: Vec<SubSegment>,
}

impl Default for Segment {
    fn default() -> Self {
        Self {
            source_url: Url::new(),
            start_byte: 0,
            end_byte: 0,
            start_time: 0,
            duration: 0,
            sequence: 0,
            discontinuity: false,
            discontinuity_sequence_number: u64::MAX,
            display_time: VLC_TICK_INVALID,
            encryption: CommonEncryption::default(),
            templated: false,
            subsegments: Vec::new(),
        }
    }
}

impl Segment {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_source_url(&mut self, url: &str) {
        if !url.is_empty() {
            self.source_url = Url::from_str_url(url);
        }
    }

    pub fn set_byte_range(&mut self, start: usize, end: usize) {
        self.start_byte = start;
        self.end_byte = end;
    }

    pub fn contains(&self, byte: usize) -> bool {
        if self.start_byte == self.end_byte {
            return false;
        }
        byte >= self.start_byte && (self.end_byte == 0 || byte <= self.end_byte)
    }

    pub fn add_sub_segment(&mut self, mut subsegment: SubSegment) {
        if !self.subsegments.is_empty() {
            subsegment.sequence = self.subsegments.len() as u64;
        }
        self.subsegments.push(subsegment);
    }

    pub fn to_segment_from_subsegment(&self, sub: &SubSegment) -> Segment {
        let mut out = self.clone();
        out.start_byte = sub.start_byte;
        out.end_byte = sub.end_byte;
        out.start_time = sub.start_time;
        out.duration = sub.duration;
        out.sequence = sub.sequence;
        out.subsegments.clear();
        out
    }
}

/// Initialization segment (`adaptive::playlist::InitSegment`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InitSegment {
    pub segment: Segment,
}

/// Index segment (`adaptive::playlist::IndexSegment`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct IndexSegment {
    pub segment: Segment,
}

/// Single entry in a `SegmentTimeline`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TimelineElement {
    pub number: u64,
    pub start_time: Stime,
    pub duration: Stime,
    pub repeat: u64,
}

/// Segment timeline (`adaptive::playlist::SegmentTimeline`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentTimeline {
    pub elements: Vec<TimelineElement>,
    pub timescale: Timescale,
}

impl SegmentTimeline {
    pub fn new(timescale: Timescale) -> Self {
        Self {
            elements: Vec::new(),
            timescale,
        }
    }

    pub fn min_element_number(&self) -> u64 {
        self.elements.first().map_or(0, |e| e.number)
    }

    pub fn max_element_number(&self) -> u64 {
        self.elements
            .last()
            .map_or(0, |e| e.number.saturating_add(e.repeat))
    }

    pub fn prune_by_playback_time(&mut self, time: VlcTick) -> usize {
        let scaled = self.timescale.to_scaled(time);
        let Some(num) = self.get_element_number_by_scaled_playback_time(scaled) else {
            return 0;
        };
        self.prune_by_sequence_number(num)
    }

    pub fn prune_by_sequence_number(&mut self, number: u64) -> usize {
        let mut pruned = 0usize;
        self.elements.retain_mut(|el| {
            let last_in_run = el.number.saturating_add(el.repeat);
            if last_in_run < number {
                pruned = pruned.saturating_add(el.repeat as usize + 1);
                false
            } else if el.number < number {
                let drop_count = number - el.number;
                pruned = pruned.saturating_add(drop_count as usize);
                el.start_time = el
                    .start_time
                    .saturating_add(el.duration.saturating_mul(drop_count as Stime));
                el.number = number;
                el.repeat = el.repeat.saturating_sub(drop_count);
                true
            } else {
                true
            }
        });
        pruned
    }

    pub fn get_element_number_by_scaled_playback_time(&self, scaled: Stime) -> Option<u64> {
        for el in &self.elements {
            let total_dur = el
                .duration
                .saturating_mul((el.repeat as Stime).saturating_add(1));
            let end = el.start_time.saturating_add(total_dur);
            if scaled < end {
                if scaled <= el.start_time || el.duration <= 0 {
                    return Some(el.number);
                }
                let offset = ((scaled - el.start_time) / el.duration) as u64;
                return Some(el.number.saturating_add(offset.min(el.repeat)));
            }
        }
        None
    }

    pub fn get_scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(Stime, Stime)> {
        for el in &self.elements {
            let end_num = el.number.saturating_add(el.repeat);
            if number >= el.number && number <= end_num {
                let offset = (number - el.number) as Stime;
                let t = el
                    .start_time
                    .saturating_add(el.duration.saturating_mul(offset));
                return Some((t, el.duration));
            }
        }
        None
    }

    pub fn update_with(&mut self, updated: &SegmentTimeline) {
        if updated.elements.is_empty() {
            return;
        }
        let max_existing = self.max_element_number();
        if self.elements.is_empty() {
            self.elements = updated.elements.clone();
            return;
        }
        for el in &updated.elements {
            if el.number > max_existing {
                self.elements.push(*el);
            } else if el.number.saturating_add(el.repeat) > max_existing {
                let delta = max_existing + 1 - el.number;
                let mut tail = *el;
                tail.number = max_existing + 1;
                tail.start_time = el
                    .start_time
                    .saturating_add(el.duration.saturating_mul(delta as Stime));
                tail.repeat = el.repeat.saturating_sub(delta);
                self.elements.push(tail);
            }
        }
    }
}

/// Base single-segment profile (`adaptive::playlist::SegmentBase`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentBase {
    pub segment: Segment,
    pub init_segment: Option<InitSegment>,
    pub index_segment: Option<IndexSegment>,
    pub valid: bool,
}

impl Default for SegmentBase {
    fn default() -> Self {
        Self {
            segment: Segment::default(),
            init_segment: None,
            index_segment: None,
            valid: true,
        }
    }
}

impl SegmentBase {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_valid(&self) -> bool {
        self.valid
    }

    pub fn get_init_segment(&self) -> Option<&InitSegment> {
        self.init_segment.as_ref()
    }

    pub fn get_index_segment(&self) -> Option<&IndexSegment> {
        self.index_segment.as_ref()
    }

    pub fn get_media_segment(&self, pos: u64) -> Option<Segment> {
        if self.segment.subsegments.is_empty() {
            if pos == 0 {
                return Some(self.segment.clone());
            }
            return None;
        }
        let idx = usize::try_from(pos).ok()?;
        self.segment
            .subsegments
            .get(idx)
            .map(|sub| self.segment.to_segment_from_subsegment(sub))
    }

    pub fn get_next_media_segment(&self, pos: u64) -> Option<(Segment, u64, bool)> {
        self.get_media_segment(pos).map(|seg| (seg, pos, false))
    }
}

/// Explicit list of media segments (`adaptive::playlist::SegmentList`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentList {
    pub segments: Vec<Segment>,
    pub init_segment: Option<InitSegment>,
    pub index_segment: Option<IndexSegment>,
    pub total_length: Stime,
    pub relative_mediatimes: bool,
    pub duration: Stime,
    pub timescale: Timescale,
    pub timeline: Option<SegmentTimeline>,
    pub valid: bool,
}

impl Default for SegmentList {
    fn default() -> Self {
        Self {
            segments: Vec::new(),
            init_segment: None,
            index_segment: None,
            total_length: 0,
            relative_mediatimes: false,
            duration: 0,
            timescale: Timescale::new(1),
            timeline: None,
            valid: true,
        }
    }
}

impl SegmentList {
    pub fn new(relative_mediatimes: bool) -> Self {
        Self {
            relative_mediatimes,
            ..Self::default()
        }
    }

    pub fn is_valid(&self) -> bool {
        self.valid
    }

    pub fn add_segment(&mut self, seg: Segment) {
        self.total_length = self.total_length.saturating_add(seg.duration);
        self.segments.push(seg);
    }

    pub fn get_init_segment(&self) -> Option<&InitSegment> {
        self.init_segment.as_ref()
    }

    pub fn get_index_segment(&self) -> Option<&IndexSegment> {
        self.index_segment.as_ref()
    }

    pub fn get_media_segment(&self, pos: u64) -> Option<Segment> {
        for seg in &self.segments {
            if seg.sequence == pos {
                return Some(seg.clone());
            } else if seg.sequence > pos {
                break;
            }
        }
        None
    }

    pub fn get_next_media_segment(&self, pos: u64) -> Option<(Segment, u64, bool)> {
        for seg in &self.segments {
            if seg.sequence >= pos {
                let new_pos = seg.sequence;
                let gap = new_pos != pos;
                return Some((seg.clone(), new_pos, gap));
            }
        }
        None
    }

    pub fn prune_by_segment_number(&mut self, to_below_num: u64) {
        let mut removed_len: Stime = 0;
        self.segments.retain(|seg| {
            if seg.sequence < to_below_num {
                removed_len = removed_len.saturating_add(seg.duration);
                false
            } else {
                true
            }
        });
        self.total_length = self.total_length.saturating_sub(removed_len);
    }

    pub fn prune_by_playback_time(&mut self, time: VlcTick) {
        let scaled = self.timescale.to_scaled(time);
        let mut found_num = None;
        for seg in &self.segments {
            let end = seg.start_time.saturating_add(seg.duration);
            if end > scaled {
                found_num = Some(seg.sequence);
                break;
            }
        }
        if let Some(num) = found_num {
            self.prune_by_segment_number(num);
        } else if !self.segments.is_empty() && scaled > 0 {
            if let Some(last) = self.segments.last() {
                let end = last.start_time.saturating_add(last.duration);
                if scaled >= end {
                    self.prune_by_segment_number(u64::MAX);
                }
            }
        }
    }

    pub fn update_with(&mut self, updated: &SegmentList, mut restamp: bool) {
        if let Some(ref updated_tl) = updated.timeline {
            if let Some(ref mut tl) = self.timeline {
                tl.update_with(updated_tl);
            } else {
                self.timeline = Some(updated_tl.clone());
            }
        }

        if updated.segments.is_empty() {
            return;
        }

        restamp = restamp || self.relative_mediatimes;

        if !restamp || self.segments.is_empty() {
            if !self.segments.is_empty() {
                self.prune_by_segment_number(u64::MAX);
            }
            for seg in &updated.segments {
                self.add_segment(seg.clone());
            }
        } else {
            let mut prev_seq = self.segments.last().map_or(0, |s| s.sequence);
            let mut prev_end_time = self
                .segments
                .last()
                .map_or(0, |s| s.start_time.saturating_add(s.duration));
            let oldest = updated.segments[0].sequence;

            let mut added = false;
            for seg in &updated.segments {
                if seg.sequence <= prev_seq {
                    continue;
                }
                let mut cur = seg.clone();
                let mut start_time = prev_end_time;
                if cur.sequence != prev_seq + 1 && self.duration > 0 {
                    let gap = cur.sequence - prev_seq - 1;
                    start_time =
                        start_time.saturating_add(self.duration.saturating_mul(gap as Stime));
                }
                cur.start_time = start_time;
                prev_seq = cur.sequence;
                prev_end_time = cur.start_time.saturating_add(cur.duration);
                self.add_segment(cur);
                added = true;
            }

            if added {
                self.prune_by_segment_number(oldest);
            }
        }
    }
}

/// Template-driven segment generator (`adaptive::playlist::SegmentTemplate`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentTemplate {
    pub source_url: String,
    pub init_segment: Option<InitSegment>,
    pub index_segment: Option<IndexSegment>,
    pub start_number: u64,
    pub duration: Stime,
    pub timescale: Timescale,
    pub timeline: Option<SegmentTimeline>,
    pub valid: bool,
}

impl Default for SegmentTemplate {
    fn default() -> Self {
        Self {
            source_url: String::new(),
            init_segment: None,
            index_segment: None,
            start_number: 1,
            duration: 0,
            timescale: Timescale::new(1),
            timeline: None,
            valid: true,
        }
    }
}

impl SegmentTemplate {
    pub fn new(source_url: impl Into<String>) -> Self {
        Self {
            source_url: source_url.into(),
            ..Self::default()
        }
    }

    pub fn is_valid(&self) -> bool {
        self.valid
    }

    pub fn get_init_segment(&self) -> Option<&InitSegment> {
        self.init_segment.as_ref()
    }

    pub fn get_index_segment(&self) -> Option<&IndexSegment> {
        self.index_segment.as_ref()
    }

    fn build_virtual_segment(&self, number: u64) -> Segment {
        let mut seg = Segment::new();
        seg.templated = true;
        seg.sequence = number;
        seg.set_source_url(&self.source_url);
        if let Some(ref tl) = self.timeline {
            if let Some((start_time, duration)) =
                tl.get_scaled_playback_time_duration_by_segment_number(number)
            {
                seg.start_time = start_time;
                seg.duration = duration;
            }
        } else if self.duration > 0 {
            let index = number.saturating_sub(self.start_number) as Stime;
            seg.start_time = index.saturating_mul(self.duration);
            seg.duration = self.duration;
        }
        seg
    }

    pub fn get_media_segment(&self, number: u64) -> Option<Segment> {
        if let Some(ref tl) = self.timeline {
            if number < tl.min_element_number() || number > tl.max_element_number() {
                return None;
            }
        } else if number < self.start_number {
            return None;
        }
        Some(self.build_virtual_segment(number))
    }

    pub fn get_next_media_segment(&self, pos: u64) -> Option<(Segment, u64, bool)> {
        let new_pos = if let Some(ref tl) = self.timeline {
            if pos > tl.max_element_number() {
                return None;
            }
            pos.max(tl.min_element_number())
        } else {
            pos.max(self.start_number)
        };
        Some((self.build_virtual_segment(new_pos), new_pos, false))
    }

    pub fn prune_by_playback_time(&mut self, time: VlcTick) {
        if let Some(ref mut tl) = self.timeline {
            tl.prune_by_playback_time(time);
        }
    }

    pub fn prune_by_sequence_number(&mut self, num: u64) -> usize {
        if let Some(ref mut tl) = self.timeline {
            tl.prune_by_sequence_number(num)
        } else {
            0
        }
    }

    pub fn update_with(&mut self, updated: &SegmentTemplate) {
        if let Some(ref updated_tl) = updated.timeline {
            if let Some(ref mut tl) = self.timeline {
                tl.update_with(updated_tl);
            } else {
                self.timeline = Some(updated_tl.clone());
            }
        }
    }
}

/// Borrowed view over the active segment profile (`AbstractSegmentBaseType *`).
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum SegmentProfileRef<'a> {
    Template(&'a SegmentTemplate),
    List(&'a SegmentList),
    Base(&'a SegmentBase),
}

impl<'a> SegmentProfileRef<'a> {
    pub fn get_init_segment(self) -> Option<&'a InitSegment> {
        match self {
            Self::Template(t) => t.get_init_segment(),
            Self::List(l) => l.get_init_segment(),
            Self::Base(b) => b.get_init_segment(),
        }
    }

    pub fn get_index_segment(self) -> Option<&'a IndexSegment> {
        match self {
            Self::Template(t) => t.get_index_segment(),
            Self::List(l) => l.get_index_segment(),
            Self::Base(b) => b.get_index_segment(),
        }
    }

    pub fn get_media_segment(self, pos: u64) -> Option<Segment> {
        match self {
            Self::Template(t) => t.get_media_segment(pos),
            Self::List(l) => l.get_media_segment(pos),
            Self::Base(b) => b.get_media_segment(pos),
        }
    }

    pub fn get_next_media_segment(self, pos: u64) -> Option<(Segment, u64, bool)> {
        match self {
            Self::Template(t) => t.get_next_media_segment(pos),
            Self::List(l) => l.get_next_media_segment(pos),
            Self::Base(b) => b.get_next_media_segment(pos),
        }
    }
}

/// Common segment elements for Period / AdaptationSet / Representation (DASH 5.3.9.1)
/// with hierarchical property inheritance (`adaptive::playlist::SegmentInformation`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentInformation {
    pub id: AdaptiveId,
    pub base_url: Option<Url>,
    pub parent_url: Option<Url>,
    pub playlist: Option<BasePlaylistRef>,
    pub period_start: Option<VlcTick>,
    pub period_duration: Option<VlcTick>,
    pub is_representation: bool,
    pub children: Vec<SegmentInformation>,
    common_encryption: CommonEncryption,
    segment_template: Option<SegmentTemplate>,
    segment_list: Option<SegmentList>,
    segment_base: Option<SegmentBase>,
}

impl SegmentInformation {
    /// Construct a `SegmentInformation` node (`SegmentInformation::SegmentInformation(SegmentInformation *)`).
    pub fn new() -> Self {
        let mut info = Self::default();
        info.init();
        info
    }

    /// Construct a root `SegmentInformation` bound to a playlist (`SegmentInformation::SegmentInformation(BasePlaylist *)`).
    pub fn from_playlist(playlist: BasePlaylistRef) -> Self {
        let mut info = Self::default();
        info.parent_url = if playlist.url.empty() {
            None
        } else {
            Some(playlist.url.clone())
        };
        info.playlist = Some(playlist);
        info.init();
        info
    }

    /// Internal initializer (`SegmentInformation::init`).
    pub fn init(&mut self) {
        self.base_url = None;
    }

    pub fn get_id(&self) -> &AdaptiveId {
        &self.id
    }

    pub fn set_id(&mut self, id: AdaptiveId) {
        self.id = id;
    }

    /// Return the owning playlist by walking ancestors (`SegmentInformation::getPlaylist`).
    ///
    /// `ancestors` is ordered from immediate parent (`ancestors[0]`) up to the root node.
    pub fn get_playlist<'a>(
        &'a self,
        ancestors: &[&'a SegmentInformation],
    ) -> Option<&'a BasePlaylistRef> {
        if let Some(ref playlist) = self.playlist {
            return Some(playlist);
        }
        if let Some((parent, rest)) = ancestors.split_first() {
            return parent.get_playlist(rest);
        }
        None
    }

    /// Inherit `SegmentTemplate` from `self` or nearest ancestor (`AttrsNode::inheritSegmentTemplate`).
    pub fn inherit_segment_template<'a>(
        &'a self,
        ancestors: &[&'a SegmentInformation],
    ) -> Option<&'a SegmentTemplate> {
        if let Some(ref templ) = self.segment_template {
            if templ.is_valid() {
                return Some(templ);
            }
        }
        if let Some((parent, rest)) = ancestors.split_first() {
            return parent.inherit_segment_template(rest);
        }
        None
    }

    /// Inherit `SegmentList` from `self` or nearest ancestor (`AttrsNode::inheritSegmentList`).
    pub fn inherit_segment_list<'a>(
        &'a self,
        ancestors: &[&'a SegmentInformation],
    ) -> Option<&'a SegmentList> {
        if let Some(ref list) = self.segment_list {
            if list.is_valid() {
                return Some(list);
            }
        }
        if let Some((parent, rest)) = ancestors.split_first() {
            return parent.inherit_segment_list(rest);
        }
        None
    }

    /// Inherit `SegmentBase` from `self` or nearest ancestor (`AttrsNode::inheritSegmentBase`).
    pub fn inherit_segment_base<'a>(
        &'a self,
        ancestors: &[&'a SegmentInformation],
    ) -> Option<&'a SegmentBase> {
        if let Some(ref base) = self.segment_base {
            if base.is_valid() {
                return Some(base);
            }
        }
        if let Some((parent, rest)) = ancestors.split_first() {
            return parent.inherit_segment_base(rest);
        }
        None
    }

    /// Inherit effective segment profile in precedence order:
    /// `SegmentTemplate` -> `SegmentList` -> `SegmentBase`
    /// (`SegmentInformation::inheritSegmentProfile`).
    pub fn inherit_segment_profile<'a>(
        &'a self,
        ancestors: &[&'a SegmentInformation],
    ) -> Option<SegmentProfileRef<'a>> {
        if let Some(t) = self.inherit_segment_template(ancestors) {
            return Some(SegmentProfileRef::Template(t));
        }
        if let Some(l) = self.inherit_segment_list(ancestors) {
            return Some(SegmentProfileRef::List(l));
        }
        if let Some(b) = self.inherit_segment_base(ancestors) {
            return Some(SegmentProfileRef::Base(b));
        }
        None
    }

    /// Returns wanted segment, or next in sequence if not found, together with `(new_pos, gap)`
    /// (`SegmentInformation::getNextMediaSegment`).
    pub fn get_next_media_segment(
        &self,
        ancestors: &[&SegmentInformation],
        pos: u64,
    ) -> Option<(Segment, u64, bool)> {
        let profile = self.inherit_segment_profile(ancestors)?;
        profile.get_next_media_segment(pos)
    }

    /// Return initialization segment from inherited profile (`SegmentInformation::getInitSegment`).
    pub fn get_init_segment<'a>(
        &'a self,
        ancestors: &[&'a SegmentInformation],
    ) -> Option<&'a InitSegment> {
        let profile = self.inherit_segment_profile(ancestors)?;
        profile.get_init_segment()
    }

    /// Return index segment from inherited profile (`SegmentInformation::getIndexSegment`).
    pub fn get_index_segment<'a>(
        &'a self,
        ancestors: &[&'a SegmentInformation],
    ) -> Option<&'a IndexSegment> {
        let profile = self.inherit_segment_profile(ancestors)?;
        profile.get_index_segment()
    }

    /// Return media segment at sequence `pos` (`SegmentInformation::getMediaSegment`).
    pub fn get_media_segment(
        &self,
        ancestors: &[&SegmentInformation],
        pos: u64,
    ) -> Option<Segment> {
        let profile = self.inherit_segment_profile(ancestors)?;
        profile.get_media_segment(pos)
    }

    /// Find direct child matching `id` (`SegmentInformation::getChildByID`).
    pub fn get_child_by_id(&self, id: &AdaptiveId) -> Option<&SegmentInformation> {
        self.children.iter().find(|child| child.get_id() == id)
    }

    /// Mutable variant of `get_child_by_id`.
    pub fn get_child_by_id_mut(&mut self, id: &AdaptiveId) -> Option<&mut SegmentInformation> {
        self.children.iter_mut().find(|child| child.get_id() == id)
    }

    /// Merge incremental playlist updates recursively (`SegmentInformation::updateWith`).
    pub fn update_with(&mut self, updated: &SegmentInformation) {
        if let (Some(local_list), Some(updated_list)) =
            (self.segment_list.as_mut(), updated.segment_list.as_ref())
        {
            if local_list.is_valid() {
                local_list.update_with(updated_list, false);
            }
        }

        if let (Some(local_templ), Some(updated_templ)) = (
            self.segment_template.as_mut(),
            updated.segment_template.as_ref(),
        ) {
            if local_templ.is_valid() {
                local_templ.update_with(updated_templ);
            }
        }

        for child in &mut self.children {
            if let Some(updated_child) = updated.get_child_by_id(child.get_id()) {
                child.update_with(updated_child);
            }
        }
    }

    /// Prune segments earlier than `time` recursively (`SegmentInformation::pruneByPlaybackTime`).
    pub fn prune_by_playback_time(&mut self, time: VlcTick) {
        if let Some(ref mut segment_list) = self.segment_list {
            segment_list.prune_by_playback_time(time);
        }

        if let Some(ref mut templ) = self.segment_template {
            templ.prune_by_playback_time(time);
        }

        for child in &mut self.children {
            child.prune_by_playback_time(time);
        }
    }

    /// Prune segments with sequence number below `num` (`SegmentInformation::pruneBySegmentNumber`).
    ///
    /// Upstream asserts `dynamic_cast<BaseRepresentation *>(this)`; in pure Rust this returns
    /// `Err(VlcError::InvalidArg(...))` when called on a non-representation node.
    pub fn prune_by_segment_number(&mut self, num: u64) -> VlcResult<()> {
        if !self.is_representation {
            return Err(VlcError::InvalidArg(
                "prune_by_segment_number requires a BaseRepresentation node".to_string(),
            ));
        }

        if let Some(ref mut segment_list) = self.segment_list {
            segment_list.prune_by_segment_number(num);
        }

        if let Some(ref mut templ) = self.segment_template {
            templ.prune_by_sequence_number(num);
        }

        Ok(())
    }

    /// Resolve common encryption from `self` or ancestors (`SegmentInformation::intheritEncryption`).
    pub fn inherit_encryption<'a>(
        &'a self,
        ancestors: &[&'a SegmentInformation],
    ) -> &'a CommonEncryption {
        if self.common_encryption.method == CommonEncryptionMethod::None {
            if let Some((parent, rest)) = ancestors.split_first() {
                return parent.inherit_encryption(rest);
            }
        }
        &self.common_encryption
    }

    /// Set encryption parameters (`SegmentInformation::setEncryption`).
    pub fn set_encryption(&mut self, enc: CommonEncryption) {
        self.common_encryption = enc;
    }

    /// Return period start timestamp (`SegmentInformation::getPeriodStart`).
    pub fn get_period_start(&self, ancestors: &[&SegmentInformation]) -> VlcTick {
        if let Some(start) = self.period_start {
            return start;
        }
        if let Some((parent, rest)) = ancestors.split_first() {
            return parent.get_period_start(rest);
        }
        0
    }

    /// Return period duration (`SegmentInformation::getPeriodDuration`).
    pub fn get_period_duration(&self, ancestors: &[&SegmentInformation]) -> VlcTick {
        if let Some(duration) = self.period_duration {
            return duration;
        }
        if let Some((parent, rest)) = ancestors.split_first() {
            return parent.get_period_duration(rest);
        }
        0
    }

    /// Return the local (non-inherited) segment profile (`SegmentInformation::getProfile`).
    pub fn get_profile(&self) -> Option<SegmentProfileRef<'_>> {
        if let Some(ref t) = self.segment_template {
            return Some(SegmentProfileRef::Template(t));
        }
        if let Some(ref l) = self.segment_list {
            return Some(SegmentProfileRef::List(l));
        }
        if let Some(ref b) = self.segment_base {
            return Some(SegmentProfileRef::Base(b));
        }
        None
    }

    /// Replace or restamp-merge the local `SegmentList` (`SegmentInformation::updateSegmentList`).
    pub fn update_segment_list(&mut self, list: SegmentList, restamp: bool) {
        if let Some(ref mut segment_list) = self.segment_list {
            if restamp {
                segment_list.update_with(&list, restamp);
                return;
            }
        }
        self.segment_list = Some(list);
    }

    /// Set or merge the local `SegmentTemplate` (`SegmentInformation::setSegmentTemplate`).
    pub fn set_segment_template(&mut self, templ: SegmentTemplate) {
        if let Some(ref mut local) = self.segment_template {
            local.update_with(&templ);
        } else {
            self.segment_template = Some(templ);
        }
    }

    /// Set the local `SegmentBase`.
    pub fn set_segment_base(&mut self, base: SegmentBase) {
        self.segment_base = Some(base);
    }

    /// Helper matching `static void insertIntoSegment(...)` in `SegmentInformation.cpp`.
    pub fn insert_into_segment(
        container: &mut Segment,
        start: usize,
        end: usize,
        time: Stime,
        duration: Stime,
    ) {
        if end == 0 || container.contains(end) {
            let mut subsegment = SubSegment::new(start, if end != 0 { end } else { 0 });
            subsegment.start_time = time;
            subsegment.duration = duration;
            container.add_sub_segment(subsegment);
        }
    }

    fn apply_split_using_index(segment_base: &mut Segment, split_list: &[SplitPoint]) {
        if split_list.is_empty() {
            return;
        }

        let mut prev_start: usize = 0;
        let mut prev_time: Stime = 0;
        let mut last_split = SplitPoint::default();

        for (idx, &split) in split_list.iter().enumerate() {
            last_split = split;
            if idx != 0 {
                Self::insert_into_segment(
                    segment_base,
                    prev_start,
                    split.offset.saturating_sub(1),
                    prev_time,
                    split.duration,
                );
            }
            prev_start = split.offset;
            prev_time = split.time;
        }

        if split_list.len() == 1 {
            Self::insert_into_segment(segment_base, prev_start, 0, prev_time, last_split.duration);
        } else if split_list.len() > 1 {
            Self::insert_into_segment(
                segment_base,
                prev_start,
                last_split.offset.saturating_sub(1),
                prev_time,
                last_split.duration,
            );
        }
    }

    /// Populate sub-segments on the local `SegmentBase` from index split points
    /// (`SegmentInformation::SplitUsingIndex`).
    pub fn split_using_index(&mut self, split_list: &[SplitPoint]) {
        if let Some(ref mut base) = self.segment_base {
            if base.is_valid() {
                Self::apply_split_using_index(&mut base.segment, split_list);
            }
        }
    }

    /// Variant of `split_using_index` that searches `self` then `ancestors` for an inherited
    /// `SegmentBase` and mutates it in place.
    pub fn split_using_index_with_ancestors(
        &mut self,
        ancestors: &mut [&mut SegmentInformation],
        split_list: &[SplitPoint],
    ) {
        if let Some(ref mut base) = self.segment_base {
            if base.is_valid() {
                Self::apply_split_using_index(&mut base.segment, split_list);
                return;
            }
        }
        for ancestor in ancestors.iter_mut() {
            if let Some(ref mut base) = ancestor.segment_base {
                if base.is_valid() {
                    Self::apply_split_using_index(&mut base.segment, split_list);
                    return;
                }
            }
        }
    }

    /// Resolve effective base URL segment across `self` and ancestors
    /// (`SegmentInformation::getUrlSegment`).
    pub fn get_url_segment(&self, ancestors: &[&SegmentInformation]) -> Url {
        if let Some(ref base_url) = self.base_url {
            if base_url.has_scheme() {
                return base_url.clone();
            }
        }

        let mut ret = if let Some((parent, rest)) = ancestors.split_first() {
            parent.get_url_segment(rest)
        } else {
            self.parent_url.clone().unwrap_or_default()
        };

        if let Some(ref base_url) = self.base_url {
            ret.append(base_url);
        }
        ret
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_profile_inheritance_and_precedence() {
        let mut period = SegmentInformation::from_playlist(BasePlaylistRef {
            url: Url::from_str_url("https://cdn.example.com/live/manifest.mpd"),
            is_live: false,
            duration: vlc_tick_from_sec(60),
            availability_start_time: 0,
        });
        period.period_start = Some(vlc_tick_from_sec(10));
        period.period_duration = Some(vlc_tick_from_sec(60));
        period.set_segment_base(SegmentBase {
            segment: Segment {
                source_url: Url::from_str_url("base.mp4"),
                ..Segment::default()
            },
            init_segment: Some(InitSegment::default()),
            index_segment: None,
            valid: true,
        });

        let mut adapt_set = SegmentInformation::new();
        let mut list = SegmentList::new(false);
        let mut seg0 = Segment::new();
        seg0.sequence = 0;
        seg0.duration = 2_000;
        list.add_segment(seg0);
        adapt_set.update_segment_list(list, false);

        let mut rep = SegmentInformation::new();
        rep.is_representation = true;
        rep.set_segment_template(SegmentTemplate::new("seg-$Number$.m4s"));

        // Local profile on period is Base, on adapt_set is List, on rep is Template.
        assert!(matches!(period.get_profile(), Some(SegmentProfileRef::Base(_))));
        assert!(matches!(adapt_set.get_profile(), Some(SegmentProfileRef::List(_))));
        assert!(matches!(rep.get_profile(), Some(SegmentProfileRef::Template(_))));

        // Child without local profile inherits List from adapt_set over Base from period.
        let mut rep_no_local = SegmentInformation::new();
        rep_no_local.is_representation = true;
        let ancestors = [&adapt_set, &period];
        assert!(matches!(
            rep_no_local.inherit_segment_profile(&ancestors),
            Some(SegmentProfileRef::List(_))
        ));
        assert_eq!(rep_no_local.get_period_start(&ancestors), vlc_tick_from_sec(10));
        assert_eq!(rep_no_local.get_period_duration(&ancestors), vlc_tick_from_sec(60));
        assert_eq!(
            rep_no_local.get_playlist(&ancestors).unwrap().duration,
            vlc_tick_from_sec(60)
        );
    }

    #[test]
    fn test_url_segment_and_encryption_inheritance() {
        let mut period = SegmentInformation::from_playlist(BasePlaylistRef {
            url: Url::from_str_url("https://cdn.example.com/dash/"),
            ..BasePlaylistRef::default()
        });
        period.base_url = Some(Url::from_str_url("period1/"));
        period.set_encryption(CommonEncryption {
            method: CommonEncryptionMethod::Aes128,
            uri: "https://keys.example.com/k1".to_string(),
            iv: vec![1, 2, 3, 4],
        });

        let mut adapt_set = SegmentInformation::new();
        adapt_set.base_url = Some(Url::from_str_url("video/"));

        let mut rep = SegmentInformation::new();
        rep.base_url = Some(Url::from_str_url("1080p.mp4"));

        let ancestors = [&adapt_set, &period];
        assert_eq!(
            rep.get_url_segment(&ancestors).to_string_url(),
            "https://cdn.example.com/dash/period1/video/1080p.mp4"
        );
        assert_eq!(
            rep.inherit_encryption(&ancestors).method,
            CommonEncryptionMethod::Aes128
        );

        // Absolute scheme on child overrides ancestor URL hierarchy.
        rep.base_url = Some(Url::from_str_url("https://alt.example.org/stream.mp4"));
        assert_eq!(
            rep.get_url_segment(&ancestors).to_string_url(),
            "https://alt.example.org/stream.mp4"
        );
    }

    #[test]
    fn test_split_using_index_and_pruning() {
        let mut rep = SegmentInformation::new();
        rep.is_representation = true;

        let mut base = SegmentBase::new();
        base.segment.set_byte_range(0, 10_000);
        rep.set_segment_base(base);

        let splits = vec![
            SplitPoint {
                offset: 100,
                time: 0,
                duration: 500,
            },
            SplitPoint {
                offset: 1100,
                time: 500,
                duration: 500,
            },
            SplitPoint {
                offset: 2100,
                time: 1000,
                duration: 500,
            },
        ];
        rep.split_using_index(&splits);

        let inherited = rep.inherit_segment_base(&[]).unwrap();
        assert_eq!(inherited.segment.subsegments.len(), 3);
        assert_eq!(inherited.segment.subsegments[0].start_byte, 100);
        assert_eq!(inherited.segment.subsegments[0].end_byte, 1099);
        assert_eq!(inherited.segment.subsegments[1].start_byte, 1100);
        assert_eq!(inherited.segment.subsegments[1].end_byte, 2099);
        assert_eq!(inherited.segment.subsegments[2].sequence, 2);

        // Non-representation node rejects prune_by_segment_number.
        let mut period = SegmentInformation::new();
        assert!(period.prune_by_segment_number(1).is_err());

        // Representation node prunes SegmentList by number and playback time.
        let mut list = SegmentList::new(false);
        list.timescale = Timescale::new(1_000);
        for seq in 1..=4 {
            let mut seg = Segment::new();
            seg.sequence = seq;
            seg.start_time = (seq as Stime - 1) * 1_000;
            seg.duration = 1_000;
            list.add_segment(seg);
        }
        rep.update_segment_list(list, false);
        assert!(rep.prune_by_segment_number(2).is_ok());
        assert_eq!(rep.inherit_segment_list(&[]).unwrap().segments.len(), 3);

        rep.prune_by_playback_time(vlc_tick_from_sec(2));
        let remaining = &rep.inherit_segment_list(&[]).unwrap().segments;
        assert_eq!(remaining.len(), 2);
        assert_eq!(remaining[0].sequence, 3);
    }

    #[test]
    fn test_update_with_children_and_restamp() {
        let mut parent = SegmentInformation::new();
        let mut child = SegmentInformation::new();
        child.set_id(AdaptiveId::from_str_id("rep-1"));

        let mut initial_list = SegmentList::new(true);
        initial_list.duration = 1_000;
        let mut s1 = Segment::new();
        s1.sequence = 1;
        s1.start_time = 0;
        s1.duration = 1_000;
        initial_list.add_segment(s1);
        child.update_segment_list(initial_list, false);
        parent.children.push(child);

        let mut updated_parent = SegmentInformation::new();
        let mut updated_child = SegmentInformation::new();
        updated_child.set_id(AdaptiveId::from_str_id("rep-1"));
        let mut delta_list = SegmentList::new(true);
        let mut s2 = Segment::new();
        s2.sequence = 2;
        s2.duration = 1_000;
        delta_list.add_segment(s2);
        updated_child.update_segment_list(delta_list, false);
        updated_parent.children.push(updated_child);

        parent.update_with(&updated_parent);
        let merged = parent
            .get_child_by_id(&AdaptiveId::from_str_id("rep-1"))
            .unwrap()
            .inherit_segment_list(&[])
            .unwrap();
        assert_eq!(merged.segments.len(), 1);
        assert_eq!(merged.segments[0].sequence, 2);
        assert_eq!(merged.segments[0].start_time, 1_000);
    }
}
