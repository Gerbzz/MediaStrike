//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/SegmentInformation.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/playlist/SegmentInformation.hpp`
//!   (with behavior aligned to `SegmentInformation.cpp`, `ICanonicalUrl.hpp`,
//!   `Inheritables.hpp`, `Segment.h`, `Url.hpp`, `ID.hpp`, `Time.hpp`, and
//!   `CommonEncryption.hpp`)
//! - Copyright (C) 2014 - VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Common segment elements for Period / AdaptationSet / Representation
//! (ISO/IEC 23009-1 5.3.9.1) with hierarchical property inheritance.

use crate::prelude::*;
use std::fmt;
use std::sync::Arc;

/// Scaled media timestamp (`stime_t` in `adaptive::Time.hpp`).
pub type Stime = i64;

/// Rational timescale converting between scaled `Stime` units and `VlcTick`.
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

    /// Converts scaled time `t` to `VlcTick` (`CLOCK_FREQ` = 1_000_000).
    pub const fn to_time(self, t: Stime) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        let scale = self.scale as i128;
        let t128 = t as i128;
        let v = t128 / scale;
        let r = t128 % scale;
        (v * (CLOCK_FREQ as i128) + (r * (CLOCK_FREQ as i128)) / scale) as VlcTick
    }

    /// Converts `VlcTick` to scaled time units.
    pub const fn to_scaled(self, t: VlcTick) -> Stime {
        if self.scale == 0 {
            return 0;
        }
        let scale = self.scale as i128;
        let t128 = t as i128;
        let v = t128 / (CLOCK_FREQ as i128);
        let r = t128 % (CLOCK_FREQ as i128);
        (v * scale + (r * scale) / (CLOCK_FREQ as i128)) as Stime
    }
}

/// Element identifier (`adaptive::ID`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub struct Id(String);

impl Id {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn from_u64(id: u64) -> Self {
        Self(id.to_string())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_valid(&self) -> bool {
        !self.0.is_empty()
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Trait mirroring `adaptive::Unique`.
pub trait Unique {
    fn get_id(&self) -> &Id;
    fn set_id(&mut self, id: Id);
}

/// URL path component (`adaptive::playlist::Url::Component`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct UrlComponent {
    pub component: String,
    pub has_scheme: bool,
    pub is_dir: bool,
    pub is_absolute: bool,
}

impl UrlComponent {
    pub fn new(raw: impl Into<String>) -> Self {
        let component = raw.into();
        let has_scheme = Self::detect_scheme(&component);
        let is_dir = component.ends_with('/');
        let is_absolute = component.starts_with('/') || has_scheme;
        Self {
            component,
            has_scheme,
            is_dir,
            is_absolute,
        }
    }

    fn detect_scheme(s: &str) -> bool {
        if let Some(idx) = s.find("://") {
            idx > 0
                && s[..idx]
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
        } else {
            false
        }
    }
}

/// Composable segment URL (`adaptive::playlist::Url`).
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

    pub fn parse(raw: impl Into<String>) -> Self {
        let s = raw.into();
        if s.is_empty() {
            Self::new()
        } else {
            Self {
                components: vec![UrlComponent::new(s)],
            }
        }
    }

    pub fn has_scheme(&self) -> bool {
        self.components.first().is_some_and(|c| c.has_scheme)
    }

    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }

    pub fn components(&self) -> &[UrlComponent] {
        &self.components
    }

    pub fn prepend_component(&mut self, comp: UrlComponent) -> &mut Self {
        if !comp.component.is_empty() {
            self.components.insert(0, comp);
        }
        self
    }

    pub fn append_component(&mut self, comp: UrlComponent) -> &mut Self {
        if comp.component.is_empty() {
            return self;
        }
        if comp.has_scheme {
            self.components.clear();
        }
        self.components.push(comp);
        self
    }

    pub fn append(&mut self, other: &Url) -> &mut Self {
        for comp in &other.components {
            self.append_component(comp.clone());
        }
        self
    }

    pub fn prepend(&mut self, other: &Url) -> &mut Self {
        for comp in other.components.iter().rev() {
            self.prepend_component(comp.clone());
        }
        self
    }

    /// Resolves the stored components into a canonical URL string.
    pub fn to_url_string(&self) -> String {
        let mut out = String::new();
        for comp in &self.components {
            if comp.has_scheme {
                out.clear();
                out.push_str(&comp.component);
            } else if comp.is_absolute {
                if let Some(scheme_end) = out.find("://") {
                    let after_scheme = scheme_end + 3;
                    if let Some(host_end) = out[after_scheme..].find('/') {
                        out.truncate(after_scheme + host_end);
                    }
                    out.push_str(&comp.component);
                } else {
                    out = comp.component.clone();
                }
            } else {
                if !out.is_empty() && !out.ends_with('/') {
                    if let Some(last_slash) = out.rfind('/') {
                        let min_keep = out.find("://").map_or(0, |idx| idx + 3);
                        if last_slash >= min_keep {
                            out.truncate(last_slash + 1);
                        } else {
                            out.push('/');
                        }
                    } else {
                        out.clear();
                    }
                }
                out.push_str(&comp.component);
            }
        }
        out
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_url_string())
    }
}

/// Trait mirroring `adaptive::playlist::ICanonicalUrl`.
pub trait CanonicalUrl {
    fn get_url_segment(&self) -> Url;
    fn get_parent_url_segment(&self) -> Url;
}

/// Encryption method (`adaptive::encryption::CommonEncryption::Method`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EncryptionMethod {
    #[default]
    None,
    Aes128,
    AesSample,
}

/// Common encryption parameters (`adaptive::encryption::CommonEncryption`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CommonEncryption {
    pub method: EncryptionMethod,
    pub uri: String,
    pub iv: Vec<u8>,
}

impl CommonEncryption {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn merge_with(&mut self, other: &CommonEncryption) {
        if self.method == EncryptionMethod::None && other.method != EncryptionMethod::None {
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

/// Inheritable attribute discriminator (`AbstractAttr::Type` in `Inheritables.hpp`).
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

/// Byte-range and timestamp split point (`SegmentInformation::SplitPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SplitPoint {
    pub offset: usize,
    pub time: Stime,
    pub duration: Stime,
}

impl SplitPoint {
    pub const fn new(offset: usize, time: Stime, duration: Stime) -> Self {
        Self {
            offset,
            time,
            duration,
        }
    }
}

/// Sub-segment produced by `SegmentInformation::split_using_index` (`SubSegment`).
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

/// Media segment descriptor (`ISegment` / `Segment` in `Segment.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Segment {
    pub source_url: Url,
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_time: Stime,
    pub duration: Stime,
    pub discontinuity: bool,
    pub templated: bool,
    pub sequence: u64,
    pub discontinuity_sequence_number: u64,
    pub display_time: VlcTick,
    pub encryption: CommonEncryption,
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
            discontinuity: false,
            templated: false,
            sequence: 0,
            discontinuity_sequence_number: u64::MAX,
            display_time: VLC_TICK_INVALID,
            encryption: CommonEncryption::new(),
            subsegments: Vec::new(),
        }
    }
}

impl Segment {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_byte_range(&mut self, start: usize, end: usize) {
        self.start_byte = start;
        self.end_byte = end;
    }

    pub fn set_source_url(&mut self, url: impl Into<String>) {
        self.source_url = Url::parse(url);
    }

    /// Mirrors `ISegment::contains(size_t byte)`.
    pub fn contains(&self, byte: usize) -> bool {
        if self.start_byte == self.end_byte {
            return false;
        }
        byte >= self.start_byte && (self.end_byte == 0 || byte <= self.end_byte)
    }

    /// Mirrors `Segment::addSubSegment(SubSegment *)`.
    pub fn add_sub_segment(&mut self, mut subsegment: SubSegment) {
        if !self.subsegments.is_empty() {
            subsegment.sequence = self.subsegments.len() as u64;
        }
        self.subsegments.push(subsegment);
    }
}

/// Initialization segment (`InitSegment` in `Segment.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InitSegment {
    pub segment: Segment,
}

impl InitSegment {
    pub fn new(segment: Segment) -> Self {
        Self { segment }
    }
}

/// Index segment (`IndexSegment` in `Segment.h`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct IndexSegment {
    pub segment: Segment,
}

impl IndexSegment {
    pub fn new(segment: Segment) -> Self {
        Self { segment }
    }
}

/// Single-segment profile (`SegmentBase`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentBase {
    pub segment: Segment,
    pub init_segment: Option<InitSegment>,
    pub index_segment: Option<IndexSegment>,
}

impl SegmentBase {
    pub fn new(segment: Segment) -> Self {
        Self {
            segment,
            init_segment: None,
            index_segment: None,
        }
    }

    pub fn get_init_segment(&self) -> Option<&InitSegment> {
        self.init_segment.as_ref()
    }

    pub fn get_index_segment(&self) -> Option<&IndexSegment> {
        self.index_segment.as_ref()
    }

    pub fn get_media_segment(&self, pos: u64) -> Option<Segment> {
        if pos == 0 {
            Some(self.segment.clone())
        } else {
            None
        }
    }

    pub fn get_next_media_segment(&self, pos: u64) -> Option<(Segment, u64, bool)> {
        if pos == 0 {
            Some((self.segment.clone(), 0, false))
        } else {
            None
        }
    }
}

/// Explicit segment list profile (`SegmentList`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentList {
    pub segments: Vec<Segment>,
    pub init_segment: Option<InitSegment>,
    pub index_segment: Option<IndexSegment>,
    pub start_number: u64,
    pub duration: Stime,
    pub timescale: Timescale,
    pub total_length: Stime,
    pub relative_mediatimes: bool,
}

impl SegmentList {
    pub fn new(relative_mediatimes: bool) -> Self {
        Self {
            relative_mediatimes,
            ..Self::default()
        }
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
        self.segments
            .iter()
            .find(|seg| seg.sequence == pos)
            .cloned()
    }

    pub fn get_next_media_segment(&self, pos: u64) -> Option<(Segment, u64, bool)> {
        self.segments
            .iter()
            .find(|seg| seg.sequence >= pos)
            .map(|seg| (seg.clone(), seg.sequence, seg.sequence > pos))
    }

    pub fn update_with(&mut self, updated: &SegmentList, restamp: bool) {
        let mut next_seq = self
            .segments
            .last()
            .map_or(self.start_number, |s| s.sequence.saturating_add(1));

        for seg in &updated.segments {
            let already_present = self.segments.iter().any(|s| s.sequence == seg.sequence);
            if restamp || !already_present {
                let mut cloned = seg.clone();
                if restamp {
                    cloned.sequence = next_seq;
                    next_seq = next_seq.saturating_add(1);
                }
                self.add_segment(cloned);
            }
        }
        if updated.init_segment.is_some() {
            self.init_segment = updated.init_segment.clone();
        }
        if updated.index_segment.is_some() {
            self.index_segment = updated.index_segment.clone();
        }
    }

    pub fn prune_by_segment_number(&mut self, num: u64) {
        self.segments.retain(|seg| seg.sequence >= num);
        self.total_length = self
            .segments
            .iter()
            .fold(0_i64, |acc, seg| acc.saturating_add(seg.duration));
    }

    pub fn prune_by_playback_time(&mut self, time: VlcTick) {
        let timescale = if self.timescale.is_valid() {
            self.timescale
        } else {
            Timescale::new(CLOCK_FREQ as u64)
        };
        let scaled_cutoff = timescale.to_scaled(time);
        self.segments
            .retain(|seg| seg.start_time.saturating_add(seg.duration) > scaled_cutoff);
        self.total_length = self
            .segments
            .iter()
            .fold(0_i64, |acc, seg| acc.saturating_add(seg.duration));
    }
}

/// Entry in a `SegmentTimeline` (`SegmentTimeline::Element`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SegmentTimelineEntry {
    pub t: Stime,
    pub d: Stime,
    pub r: u64,
    pub seq: u64,
}

/// Templated segment profile (`SegmentTemplate`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentTemplate {
    pub source_url: String,
    pub init_segment: Option<InitSegment>,
    pub index_segment: Option<IndexSegment>,
    pub start_number: u64,
    pub duration: Stime,
    pub timescale: Timescale,
    pub timeline: Vec<SegmentTimelineEntry>,
    pub pruned_before_seq: u64,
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
            timeline: Vec::new(),
            pruned_before_seq: 0,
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

    pub fn get_init_segment(&self) -> Option<&InitSegment> {
        self.init_segment.as_ref()
    }

    pub fn get_index_segment(&self) -> Option<&IndexSegment> {
        self.index_segment.as_ref()
    }

    pub fn get_start_segment_number(&self) -> u64 {
        let base_start = self
            .timeline
            .first()
            .map_or(self.start_number, |e| e.seq);
        base_start.max(self.pruned_before_seq)
    }

    pub fn get_media_segment(&self, pos: u64) -> Option<Segment> {
        if pos < self.get_start_segment_number() {
            return None;
        }
        let mut seg = Segment::new();
        seg.templated = true;
        seg.sequence = pos;
        seg.source_url = Url::parse(&self.source_url);

        if !self.timeline.is_empty() {
            for entry in &self.timeline {
                let end_seq = entry.seq.saturating_add(entry.r);
                if pos >= entry.seq && pos <= end_seq {
                    let offset = (pos - entry.seq) as i64;
                    seg.start_time = entry.t.saturating_add(offset.saturating_mul(entry.d));
                    seg.duration = entry.d;
                    return Some(seg);
                }
            }
            return None;
        }

        if self.duration > 0 {
            let index = pos.saturating_sub(self.start_number) as i64;
            seg.start_time = index.saturating_mul(self.duration);
            seg.duration = self.duration;
        }
        Some(seg)
    }

    pub fn get_next_media_segment(&self, pos: u64) -> Option<(Segment, u64, bool)> {
        let start = self.get_start_segment_number();
        let target = pos.max(start);
        self.get_media_segment(target)
            .map(|seg| (seg, target, target > pos))
    }

    pub fn update_with(&mut self, updated: &SegmentTemplate) {
        if !updated.source_url.is_empty() {
            self.source_url = updated.source_url.clone();
        }
        if updated.duration > 0 {
            self.duration = updated.duration;
        }
        if updated.timescale.is_valid() {
            self.timescale = updated.timescale;
        }
        if !updated.timeline.is_empty() {
            self.timeline = updated.timeline.clone();
        }
        if updated.init_segment.is_some() {
            self.init_segment = updated.init_segment.clone();
        }
        if updated.index_segment.is_some() {
            self.index_segment = updated.index_segment.clone();
        }
    }

    pub fn prune_by_sequence_number(&mut self, num: u64) -> usize {
        let before = self.timeline.len();
        self.pruned_before_seq = self.pruned_before_seq.max(num);
        self.timeline
            .retain(|entry| entry.seq.saturating_add(entry.r) >= num);
        before.saturating_sub(self.timeline.len())
    }

    pub fn prune_by_playback_time(&mut self, time: VlcTick) {
        let timescale = if self.timescale.is_valid() {
            self.timescale
        } else {
            Timescale::new(CLOCK_FREQ as u64)
        };
        let cutoff = timescale.to_scaled(time);
        self.timeline.retain(|entry| {
            let span = (entry.r.saturating_add(1) as i64).saturating_mul(entry.d);
            entry.t.saturating_add(span) > cutoff
        });
    }
}

/// Unified borrowed view over the resolved `AbstractSegmentBaseType` profile.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SegmentProfile<'a> {
    Template(&'a SegmentTemplate),
    List(&'a SegmentList),
    Base(&'a SegmentBase),
}

impl<'a> SegmentProfile<'a> {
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

/// Playlist container metadata referenced by `SegmentInformation(BasePlaylist *)`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BasePlaylist {
    pub url: Url,
    pub duration: VlcTick,
    pub timescale: Timescale,
    pub is_live: bool,
}

impl BasePlaylist {
    pub fn new(url: Url) -> Self {
        Self {
            url,
            duration: 0,
            timescale: Timescale::new(1),
            is_live: false,
        }
    }
}

/// Common segment information node for Period / AdaptationSet / Representation
/// (`adaptive::playlist::SegmentInformation`).
#[derive(Debug, Clone, PartialEq)]
pub struct SegmentInformation {
    pub id: Id,
    pub base_url: Option<Url>,
    pub parent: Option<Arc<SegmentInformation>>,
    pub playlist: Option<Arc<BasePlaylist>>,
    pub period_start: VlcTick,
    pub period_duration: VlcTick,
    pub children: Vec<SegmentInformation>,
    pub segment_template: Option<SegmentTemplate>,
    pub segment_list: Option<SegmentList>,
    pub segment_base: Option<SegmentBase>,
    pub timescale: Option<Timescale>,
    pub duration: Option<Stime>,
    pub start_number: Option<u64>,
    pub availability_time_offset: Option<VlcTick>,
    pub availability_time_complete: Option<bool>,
    common_encryption: CommonEncryption,
}

impl Default for SegmentInformation {
    fn default() -> Self {
        Self::new()
    }
}

impl Unique for SegmentInformation {
    fn get_id(&self) -> &Id {
        &self.id
    }

    fn set_id(&mut self, id: Id) {
        self.id = id;
    }
}

impl CanonicalUrl for SegmentInformation {
    fn get_url_segment(&self) -> Url {
        if let Some(base) = &self.base_url {
            if base.has_scheme() {
                return base.clone();
            }
        }
        let mut ret = self.get_parent_url_segment();
        if let Some(base) = &self.base_url {
            ret.append(base);
        }
        ret
    }

    fn get_parent_url_segment(&self) -> Url {
        if let Some(parent) = &self.parent {
            parent.get_url_segment()
        } else if let Some(playlist) = &self.playlist {
            playlist.url.clone()
        } else {
            Url::new()
        }
    }
}

impl SegmentInformation {
    /// Mirrors `SegmentInformation(SegmentInformation * = 0)`.
    pub fn new() -> Self {
        Self {
            id: Id::default(),
            base_url: None,
            parent: None,
            playlist: None,
            period_start: 0,
            period_duration: 0,
            children: Vec::new(),
            segment_template: None,
            segment_list: None,
            segment_base: None,
            timescale: None,
            duration: None,
            start_number: None,
            availability_time_offset: None,
            availability_time_complete: None,
            common_encryption: CommonEncryption::new(),
        }
    }

    /// Mirrors `SegmentInformation(SegmentInformation *parent)`.
    pub fn with_parent(parent: Arc<SegmentInformation>) -> Self {
        Self {
            parent: Some(parent),
            ..Self::new()
        }
    }

    /// Mirrors `explicit SegmentInformation(BasePlaylist *playlist)`.
    pub fn with_playlist(playlist: Arc<BasePlaylist>) -> Self {
        Self {
            playlist: Some(playlist),
            ..Self::new()
        }
    }

    pub fn get_period_start(&self) -> VlcTick {
        if let Some(parent) = &self.parent {
            parent.get_period_start()
        } else {
            self.period_start
        }
    }

    pub fn get_period_duration(&self) -> VlcTick {
        if let Some(parent) = &self.parent {
            parent.get_period_duration()
        } else {
            self.period_duration
        }
    }

    pub fn get_playlist(&self) -> Option<&BasePlaylist> {
        if let Some(playlist) = &self.playlist {
            Some(playlist.as_ref())
        } else if let Some(parent) = &self.parent {
            parent.get_playlist()
        } else {
            None
        }
    }

    /// Mirrors `SegmentInformation::SplitUsingIndex(std::vector<SplitPoint> &)`.
    pub fn split_using_index(&mut self, split_list: &[SplitPoint]) {
        if self.segment_base.is_none() {
            if let Some(inherited) = self.inherit_segment_base().cloned() {
                self.segment_base = Some(inherited);
            } else {
                return;
            }
        }

        let Some(base) = self.segment_base.as_mut() else {
            return;
        };

        let mut prev_start: usize = 0;
        let mut prev_time: Stime = 0;
        let mut last_split = SplitPoint::default();

        for (idx, &split) in split_list.iter().enumerate() {
            last_split = split;
            if idx != 0 {
                let end = split.offset.saturating_sub(1);
                insert_into_segment(&mut base.segment, prev_start, end, prev_time, split.duration);
            }
            prev_start = split.offset;
            prev_time = split.time;
        }

        if split_list.len() == 1 {
            insert_into_segment(
                &mut base.segment,
                prev_start,
                0,
                prev_time,
                last_split.duration,
            );
        } else if split_list.len() > 1 {
            let end = last_split.offset.saturating_sub(1);
            insert_into_segment(
                &mut base.segment,
                prev_start,
                end,
                prev_time,
                last_split.duration,
            );
        }
    }

    pub fn get_init_segment(&self) -> Option<&InitSegment> {
        self.inherit_segment_profile()?.get_init_segment()
    }

    pub fn get_index_segment(&self) -> Option<&IndexSegment> {
        self.inherit_segment_profile()?.get_index_segment()
    }

    pub fn get_media_segment(&self, pos: u64) -> Option<Segment> {
        self.inherit_segment_profile()?.get_media_segment(pos)
    }

    /// Returns `(segment, next_pos, gap)` matching `getNextMediaSegment(uint64_t, uint64_t *, bool *)`.
    pub fn get_next_media_segment(&self, pos: u64) -> Option<(Segment, u64, bool)> {
        self.inherit_segment_profile()?.get_next_media_segment(pos)
    }

    pub fn update_with(&mut self, updated: &SegmentInformation) {
        if self.segment_list.is_some() {
            if let Some(updated_list) = updated.inherit_segment_list() {
                if let Some(local_list) = self.segment_list.as_mut() {
                    local_list.update_with(updated_list, false);
                }
            }
        }

        if self.segment_template.is_some() {
            if let Some(updated_templ) = updated.inherit_segment_template() {
                if let Some(local_templ) = self.segment_template.as_mut() {
                    local_templ.update_with(updated_templ);
                }
            }
        }

        for child in &mut self.children {
            if let Some(updated_child) = updated.get_child_by_id(child.get_id()) {
                child.update_with(updated_child);
            }
        }
    }

    pub fn prune_by_segment_number(&mut self, num: u64) {
        if let Some(list) = self.segment_list.as_mut() {
            list.prune_by_segment_number(num);
        }
        if let Some(templ) = self.segment_template.as_mut() {
            templ.prune_by_sequence_number(num);
        }
    }

    pub fn prune_by_playback_time(&mut self, time: VlcTick) {
        if let Some(list) = self.segment_list.as_mut() {
            list.prune_by_playback_time(time);
        }
        if let Some(templ) = self.segment_template.as_mut() {
            templ.prune_by_playback_time(time);
        }
        for child in &mut self.children {
            child.prune_by_playback_time(time);
        }
    }

    pub fn set_encryption(&mut self, enc: CommonEncryption) {
        self.common_encryption = enc;
    }

    /// Mirrors `SegmentInformation::intheritEncryption() const`.
    #[doc(alias = "intheritEncryption")]
    pub fn inherit_encryption(&self) -> &CommonEncryption {
        if self.common_encryption.method == EncryptionMethod::None {
            if let Some(parent) = &self.parent {
                return parent.inherit_encryption();
            }
        }
        &self.common_encryption
    }

    pub fn add_child(&mut self, child: SegmentInformation) {
        self.children.push(child);
    }

    pub fn get_child_by_id(&self, id: &Id) -> Option<&SegmentInformation> {
        self.children.iter().find(|c| c.get_id() == id)
    }

    pub fn get_child_by_id_mut(&mut self, id: &Id) -> Option<&mut SegmentInformation> {
        self.children.iter_mut().find(|c| c.get_id() == id)
    }

    /// Returns the local (non-inherited) profile in priority order:
    /// `SegmentTemplate` > `SegmentList` > `SegmentBase`.
    pub fn get_profile(&self) -> Option<SegmentProfile<'_>> {
        if let Some(templ) = &self.segment_template {
            Some(SegmentProfile::Template(templ))
        } else if let Some(list) = &self.segment_list {
            Some(SegmentProfile::List(list))
        } else {
            self.segment_base.as_ref().map(SegmentProfile::Base)
        }
    }

    pub fn update_segment_list(&mut self, list: SegmentList, restamp: bool) {
        if let Some(existing) = self.segment_list.as_mut().filter(|_| restamp) {
            existing.update_with(&list, restamp);
        } else {
            self.segment_list = Some(list);
        }
    }

    pub fn set_segment_template(&mut self, templ: SegmentTemplate) {
        if let Some(existing) = self.segment_template.as_mut() {
            existing.update_with(&templ);
        } else {
            self.segment_template = Some(templ);
        }
    }

    /// Returns the inherited profile in priority order:
    /// `SegmentTemplate` > `SegmentList` > `SegmentBase`.
    pub fn inherit_segment_profile(&self) -> Option<SegmentProfile<'_>> {
        if let Some(templ) = self.inherit_segment_template() {
            Some(SegmentProfile::Template(templ))
        } else if let Some(list) = self.inherit_segment_list() {
            Some(SegmentProfile::List(list))
        } else {
            self.inherit_segment_base().map(SegmentProfile::Base)
        }
    }

    pub fn inherit_segment_template(&self) -> Option<&SegmentTemplate> {
        self.segment_template
            .as_ref()
            .or_else(|| self.parent.as_deref().and_then(Self::inherit_segment_template))
    }

    pub fn inherit_segment_list(&self) -> Option<&SegmentList> {
        self.segment_list
            .as_ref()
            .or_else(|| self.parent.as_deref().and_then(Self::inherit_segment_list))
    }

    pub fn inherit_segment_base(&self) -> Option<&SegmentBase> {
        self.segment_base
            .as_ref()
            .or_else(|| self.parent.as_deref().and_then(Self::inherit_segment_base))
    }

    pub fn inherit_timescale(&self) -> Timescale {
        self.timescale
            .filter(|t| t.is_valid())
            .or_else(|| self.parent.as_deref().map(Self::inherit_timescale))
            .unwrap_or_else(|| Timescale::new(1))
    }

    pub fn inherit_duration(&self) -> Stime {
        self.duration
            .filter(|&d| d > 0)
            .or_else(|| self.parent.as_deref().map(Self::inherit_duration))
            .unwrap_or(0)
    }

    pub fn inherit_start_number(&self) -> u64 {
        self.start_number
            .or_else(|| self.parent.as_deref().map(Self::inherit_start_number))
            .unwrap_or(1)
    }

    pub fn inherit_availability_time_offset(&self) -> VlcTick {
        self.availability_time_offset
            .or_else(|| {
                self.parent
                    .as_deref()
                    .map(Self::inherit_availability_time_offset)
            })
            .unwrap_or(0)
    }

    pub fn inherit_availability_time_complete(&self) -> bool {
        self.availability_time_complete
            .or_else(|| {
                self.parent
                    .as_deref()
                    .map(Self::inherit_availability_time_complete)
            })
            .unwrap_or(true)
    }
}

fn insert_into_segment(
    container: &mut Segment,
    start: usize,
    end: usize,
    time: Stime,
    duration: Stime,
) {
    if end == 0 || container.contains(end) {
        let mut subsegment = SubSegment::new(start, end);
        subsegment.start_time = time;
        subsegment.duration = duration;
        container.add_sub_segment(subsegment);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_and_encryption_inheritance_chain() {
        let playlist = Arc::new(BasePlaylist::new(Url::parse("https://cdn.example.com/live/manifest.mpd")));
        let mut period = SegmentInformation::with_playlist(Arc::clone(&playlist));
        period.base_url = Some(Url::parse("video/"));
        period.set_encryption(CommonEncryption {
            method: EncryptionMethod::Aes128,
            uri: "https://cdn.example.com/key".to_string(),
            iv: vec![0x01, 0x02],
        });

        let period = Arc::new(period);
        let mut rep = SegmentInformation::with_parent(Arc::clone(&period));
        rep.base_url = Some(Url::parse("1080p/"));

        assert_eq!(
            rep.get_url_segment().to_url_string(),
            "https://cdn.example.com/live/video/1080p/"
        );
        assert_eq!(rep.inherit_encryption().method, EncryptionMethod::Aes128);
        assert!(rep.get_playlist().is_some());

        rep.base_url = Some(Url::parse("https://alt.example.net/stream/"));
        assert_eq!(
            rep.get_url_segment().to_url_string(),
            "https://alt.example.net/stream/"
        );
    }

    #[test]
    fn split_using_index_creates_subsegments_with_sequence_numbers() {
        let mut base_seg = Segment::new();
        base_seg.set_byte_range(100, 999);

        let mut info = SegmentInformation::new();
        info.segment_base = Some(SegmentBase::new(base_seg));

        let splits = vec![
            SplitPoint::new(100, 0, 1000),
            SplitPoint::new(300, 1000, 1000),
            SplitPoint::new(600, 2000, 1500),
        ];
        info.split_using_index(&splits);

        let subsegments = &info
            .segment_base
            .as_ref()
            .expect("segment_base present")
            .segment
            .subsegments;
        assert_eq!(subsegments.len(), 3);
        assert_eq!(subsegments[0].start_byte, 100);
        assert_eq!(subsegments[0].end_byte, 299);
        assert_eq!(subsegments[0].sequence, 0);
        assert_eq!(subsegments[1].start_byte, 300);
        assert_eq!(subsegments[1].end_byte, 599);
        assert_eq!(subsegments[1].sequence, 1);
        assert_eq!(subsegments[2].start_byte, 600);
        assert_eq!(subsegments[2].end_byte, 599);
        assert_eq!(subsegments[2].sequence, 2);
    }

    #[test]
    fn profile_priority_and_pruning_by_number_and_time() {
        let mut list = SegmentList::new(false);
        list.timescale = Timescale::new(1_000);
        for seq in 1..=4 {
            let mut seg = Segment::new();
            seg.sequence = seq;
            seg.start_time = (seq as Stime - 1) * 2_000;
            seg.duration = 2_000;
            list.add_segment(seg);
        }

        let mut info = SegmentInformation::new();
        info.update_segment_list(list, false);

        assert!(matches!(
            info.inherit_segment_profile(),
            Some(SegmentProfile::List(_))
        ));
        assert_eq!(info.get_media_segment(2).map(|s| s.sequence), Some(2));
        assert_eq!(
            info.get_next_media_segment(0).map(|(s, n, gap)| (s.sequence, n, gap)),
            Some((1, 1, true))
        );

        info.prune_by_segment_number(2);
        assert!(info.get_media_segment(1).is_none());
        assert!(info.get_media_segment(2).is_some());

        info.prune_by_playback_time(vlc_tick_from_sec(4));
        assert!(info.get_media_segment(2).is_none());
        assert!(info.get_media_segment(3).is_some());
    }

    #[test]
    fn recursive_update_with_children_and_template_priority() {
        let mut parent = SegmentInformation::new();
        let mut child = SegmentInformation::new();
        child.set_id(Id::new("audio-en"));
        child.set_segment_template(SegmentTemplate {
            source_url: "audio_$Number$.m4s".to_string(),
            start_number: 10,
            duration: 1_000,
            timescale: Timescale::new(1_000),
            ..SegmentTemplate::default()
        });
        parent.add_child(child);

        let mut updated_parent = SegmentInformation::new();
        let mut updated_child = SegmentInformation::new();
        updated_child.set_id(Id::new("audio-en"));
        updated_child.set_segment_template(SegmentTemplate {
            source_url: "audio_hq_$Number$.m4s".to_string(),
            duration: 2_000,
            timescale: Timescale::new(1_000),
            ..SegmentTemplate::default()
        });
        updated_parent.add_child(updated_child);

        parent.update_with(&updated_parent);
        let merged_child = parent.get_child_by_id(&Id::new("audio-en")).expect("child exists");
        let seg = merged_child.get_media_segment(11).expect("segment synthesized");
        assert_eq!(seg.source_url.to_url_string(), "audio_hq_$Number$.m4s");
        assert_eq!(seg.start_time, 2_000);
        assert_eq!(seg.duration, 2_000);
    }

    #[test]
    fn timescale_conversions_match_clock_freq() {
        let ts = Timescale::new(90_000);
        assert!(ts.is_valid());
        assert_eq!(ts.to_time(90_000), CLOCK_FREQ);
        assert_eq!(ts.to_scaled(vlc_tick_from_sec(2)), 180_000);
        assert_eq!(Timescale::new(0).to_time(12345), 0);
    }
}
