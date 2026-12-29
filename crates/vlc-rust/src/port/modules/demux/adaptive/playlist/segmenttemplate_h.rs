//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/SegmentTemplate.h`
//! (with corresponding template and timeline logic from `SegmentTemplate.cpp`,
//! `SegmentTimeline.cpp`, `Inheritables.cpp`, and `Time.hpp`).
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/playlist/SegmentTemplate.h`
//! - Copyright (C) 1998-2007 VLC authors and VideoLAN
//! - Authors: Hugo Beauzée-Luyssen <hugo@beauzee.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::cell::{Ref, RefCell};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

static NEXT_TEMPLATE_ID: AtomicU64 = AtomicU64::new(1);

fn alloc_template_id() -> u64 {
    NEXT_TEMPLATE_ID.fetch_add(1, Ordering::Relaxed)
}

fn current_unix_seconds() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => i64::try_from(d.as_secs()).unwrap_or(i64::MAX),
        Err(e) => {
            let secs = e.duration().as_secs();
            -(i64::try_from(secs).unwrap_or(i64::MAX))
        }
    }
}

/// Scaled media time (`adaptive::stime_t`).
pub type Stime = i64;

/// Media timescale (`adaptive::Timescale`) converting between scaled ticks and `VlcTick`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timescale(pub u64);

impl Timescale {
    pub const fn new(scale: u64) -> Self {
        Self(scale)
    }

    pub const fn value(self) -> u64 {
        self.0
    }

    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }

    /// Converts scaled time `t` to `VlcTick` (`Timescale::ToTime`).
    pub const fn to_time(self, t: Stime) -> VlcTick {
        if self.0 == 0 {
            return 0;
        }
        let scale = self.0 as i128;
        let t128 = t as i128;
        let freq = CLOCK_FREQ as i128;
        let v = t128 / scale;
        let r = t128 % scale;
        let out = v.saturating_mul(freq).saturating_add(r.saturating_mul(freq) / scale);
        if out > i64::MAX as i128 {
            i64::MAX
        } else if out < i64::MIN as i128 {
            i64::MIN
        } else {
            out as VlcTick
        }
    }

    /// Converts `VlcTick` `t` to scaled time (`Timescale::ToScaled`).
    pub const fn to_scaled(self, t: VlcTick) -> Stime {
        let scale = self.0 as i128;
        let t128 = t as i128;
        let freq = CLOCK_FREQ as i128;
        let v = t128 / freq;
        let r = t128 % freq;
        let out = v.saturating_mul(scale).saturating_add(r.saturating_mul(scale) / freq);
        if out > i64::MAX as i128 {
            i64::MAX
        } else if out < i64::MIN as i128 {
            i64::MIN
        } else {
            out as Stime
        }
    }
}

/// URL path component optionally bound to a `SegmentTemplate` (`Url::Component`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct UrlComponent {
    pub component: String,
    pub templ_id: Option<u64>,
    pub has_scheme: bool,
    pub is_dir: bool,
    pub is_absolute: bool,
}

impl UrlComponent {
    pub fn new(url: impl Into<String>, templ_id: Option<u64>) -> Self {
        let component = url.into();
        let has_scheme = component.contains("://");
        let is_dir = component.ends_with('/');
        let is_absolute = has_scheme || component.starts_with('/');
        Self {
            component,
            templ_id,
            has_scheme,
            is_dir,
            is_absolute,
        }
    }
}

/// Segmented adaptive playlist URL (`adaptive::playlist::Url`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PlaylistUrl {
    pub components: Vec<UrlComponent>,
}

impl PlaylistUrl {
    pub fn new() -> Self {
        Self {
            components: Vec::new(),
        }
    }

    pub fn from_component(component: UrlComponent) -> Self {
        Self {
            components: vec![component],
        }
    }

    pub fn from_string(url: impl Into<String>) -> Self {
        Self::from_component(UrlComponent::new(url, None))
    }

    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }

    pub fn has_scheme(&self) -> bool {
        self.components.first().is_some_and(|c| c.has_scheme)
    }

    pub fn prepend(&mut self, component: UrlComponent) -> &mut Self {
        self.components.insert(0, component);
        self
    }

    pub fn append(&mut self, component: UrlComponent) -> &mut Self {
        self.components.push(component);
        self
    }

    pub fn to_string_raw(&self) -> String {
        let mut out = String::new();
        for comp in &self.components {
            if comp.is_absolute {
                out.clear();
            } else if !out.is_empty() && !out.ends_with('/') && !comp.component.starts_with('/') {
                out.push('/');
            }
            out.push_str(&comp.component);
        }
        out
    }
}

/// Trait representing canonical URL resolution (`adaptive::playlist::ICanonicalUrl`).
pub trait CanonicalUrl {
    fn canonical_url(&self) -> PlaylistUrl;
}

/// Single entry inside a `SegmentTimeline` (`SegmentTimeline::Element`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SegmentTimelineElement {
    pub t: Stime,
    pub d: Stime,
    pub r: u64,
    pub number: u64,
}

impl SegmentTimelineElement {
    pub const fn new(number: u64, d: Stime, r: u64, t: Stime) -> Self {
        Self { t, d, r, number }
    }

    pub fn contains(&self, time: Stime) -> bool {
        if self.d <= 0 {
            return false;
        }
        let span = (self.r as i128 + 1).saturating_mul(self.d as i128);
        let t128 = time as i128;
        let start = self.t as i128;
        t128 >= start && t128 < start.saturating_add(span)
    }

    pub fn debug(&self, indent: usize) -> Vec<String> {
        vec![format!(
            "{}Element #{} d={} r={} @t={}",
            " ".repeat(indent + 1),
            self.number,
            self.d,
            self.r,
            self.t
        )]
    }
}

/// DASH `SegmentTimeline` element list (`adaptive::playlist::SegmentTimeline`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentTimeline {
    pub elements: VecDeque<SegmentTimelineElement>,
    pub total_length: Stime,
    pub timescale: Option<Timescale>,
}

impl SegmentTimeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_timescale(timescale: Timescale) -> Self {
        Self {
            elements: VecDeque::new(),
            total_length: 0,
            timescale: if timescale.is_valid() {
                Some(timescale)
            } else {
                None
            },
        }
    }

    pub fn set_timescale(&mut self, timescale: Timescale) {
        self.timescale = if timescale.is_valid() {
            Some(timescale)
        } else {
            None
        };
    }

    pub fn inherit_timescale(&self, fallback: Timescale) -> Timescale {
        match self.timescale {
            Some(ts) if ts.is_valid() => ts,
            _ => {
                if fallback.is_valid() {
                    fallback
                } else {
                    Timescale::new(1)
                }
            }
        }
    }

    pub fn add_element(&mut self, number: u64, d: Stime, r: u64, mut t: Stime) {
        if !self.elements.is_empty() && t == 0 {
            if let Some(el) = self.elements.back() {
                let delta = (el.d as i128).saturating_mul(el.r as i128 + 1);
                t = ((el.t as i128).saturating_add(delta)).clamp(i64::MIN as i128, i64::MAX as i128) as Stime;
            }
        }
        self.elements.push_back(SegmentTimelineElement::new(number, d, r, t));
        let added = (d as i128).saturating_mul(r as i128 + 1);
        self.total_length = ((self.total_length as i128).saturating_add(added))
            .clamp(i64::MIN as i128, i64::MAX as i128) as Stime;
    }

    pub fn get_min_ahead_scaled_time(&self, number: u64) -> Stime {
        if self.elements.is_empty()
            || self.min_element_number() > number
            || self.max_element_number() < number
        {
            return 0;
        }

        let mut total_scaled_time: i128 = 0;
        for el in self.elements.iter().rev() {
            let end_num = el.number.saturating_add(el.r);
            if number > end_num {
                break;
            } else if number < el.number {
                total_scaled_time = total_scaled_time
                    .saturating_add((el.d as i128).saturating_mul(el.r as i128 + 1));
            } else {
                let remaining = end_num - number;
                total_scaled_time =
                    total_scaled_time.saturating_add((el.d as i128).saturating_mul(remaining as i128));
            }
        }
        total_scaled_time.clamp(i64::MIN as i128, i64::MAX as i128) as Stime
    }

    pub fn get_element_number_by_scaled_playback_time(&self, scaled: Stime) -> u64 {
        let Some(first) = self.elements.front() else {
            return 0;
        };
        let _ = first;
        let mut prev: Option<&SegmentTimelineElement> = None;

        for el in &self.elements {
            if scaled >= el.t {
                if el.d > 0 {
                    let span = (el.d as i128).saturating_mul(el.r as i128 + 1);
                    let end = (el.t as i128).saturating_add(span);
                    if (scaled as i128) < end {
                        let offset = ((scaled as i128 - el.t as i128) / el.d as i128) as u64;
                        return el.number.saturating_add(offset);
                    }
                }
            } else if let Some(prev_el) = prev {
                return prev_el.number.saturating_add(prev_el.r);
            } else {
                return el.number;
            }
            prev = Some(el);
        }

        prev.map_or(0, |el| el.number.saturating_add(el.r))
    }

    pub fn get_scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(Stime, Stime)> {
        for el in &self.elements {
            if number >= el.number && number <= el.number.saturating_add(el.r) {
                let delta = ((number - el.number) as i128).saturating_mul(el.d as i128);
                let time = ((el.t as i128).saturating_add(delta))
                    .clamp(i64::MIN as i128, i64::MAX as i128) as Stime;
                return Some((time, el.d));
            }
        }
        None
    }

    pub fn get_scaled_playback_time_by_element_number(&self, number: u64) -> Stime {
        self.get_scaled_playback_time_duration_by_segment_number(number)
            .map_or(0, |(t, _)| t)
    }

    pub const fn get_total_length(&self) -> Stime {
        self.total_length
    }

    pub fn max_element_number(&self) -> u64 {
        self.elements
            .back()
            .map_or(0, |e| e.number.saturating_add(e.r))
    }

    pub fn min_element_number(&self) -> u64 {
        self.elements.front().map_or(0, |e| e.number)
    }

    pub fn get_element_index_by_sequence(&self, number: u64) -> u64 {
        for (idx, el) in self.elements.iter().enumerate() {
            if number >= el.number && number <= el.number.saturating_add(el.r) {
                return idx as u64;
            }
        }
        u64::MAX
    }

    pub fn prune_by_playback_time(&mut self, time: VlcTick, fallback_timescale: Timescale) {
        let timescale = self.inherit_timescale(fallback_timescale);
        let num = self.get_element_number_by_scaled_playback_time(timescale.to_scaled(time));
        let _ = self.prune_by_sequence_number(num);
    }

    pub fn prune_by_sequence_number(&mut self, number: u64) -> usize {
        let mut pruned_now: usize = 0;
        while let Some(front) = self.elements.front_mut() {
            if front.number >= number {
                break;
            }
            let end_num = front.number.saturating_add(front.r);
            if end_num >= number {
                let count = number - front.number;
                front.number += count;
                let step = (count as i128).saturating_mul(front.d as i128);
                front.t = ((front.t as i128).saturating_add(step))
                    .clamp(i64::MIN as i128, i64::MAX as i128) as Stime;
                front.r -= count;
                pruned_now = pruned_now.saturating_add(count as usize);
                self.total_length = ((self.total_length as i128).saturating_sub(step))
                    .clamp(i64::MIN as i128, i64::MAX as i128) as Stime;
                break;
            } else {
                let count = front.r.saturating_add(1);
                let step = (front.d as i128).saturating_mul(count as i128);
                pruned_now = pruned_now.saturating_add(count as usize);
                self.total_length = ((self.total_length as i128).saturating_sub(step))
                    .clamp(i64::MIN as i128, i64::MAX as i128) as Stime;
                self.elements.pop_front();
            }
        }
        pruned_now
    }

    pub fn update_with(&mut self, mut other: SegmentTimeline) {
        if self.elements.is_empty() {
            while let Some(el) = other.elements.pop_front() {
                let added = (el.d as i128).saturating_mul(el.r as i128 + 1);
                self.total_length = ((self.total_length as i128).saturating_add(added))
                    .clamp(i64::MIN as i128, i64::MAX as i128) as Stime;
                self.elements.push_back(el);
            }
            return;
        }

        while let Some(mut el) = other.elements.pop_front() {
            let last_t;
            let last_d;
            let last_r;
            let last_num;
            let last_contains;
            {
                let last = self.elements.back().expect("elements non-empty");
                last_t = last.t;
                last_d = last.d;
                last_r = last.r;
                last_num = last.number;
                last_contains = last.contains(el.t);
            }

            if last_contains && last_d > 0 {
                let count = ((el.t as i128 - last_t as i128) / last_d as i128) as u64;
                let old_span = (last_d as i128).saturating_mul(last_r as i128 + 1);
                let new_r = last_r.max(el.r.saturating_add(count));
                let new_span = (last_d as i128).saturating_mul(new_r as i128 + 1);
                if let Some(last) = self.elements.back_mut() {
                    last.r = new_r;
                }
                self.total_length = ((self.total_length as i128)
                    .saturating_sub(old_span)
                    .saturating_add(new_span))
                .clamp(i64::MIN as i128, i64::MAX as i128) as Stime;
            } else if el.t < last_t {
                continue;
            } else {
                let added = (el.d as i128).saturating_mul(el.r as i128 + 1);
                self.total_length = ((self.total_length as i128).saturating_add(added))
                    .clamp(i64::MIN as i128, i64::MAX as i128) as Stime;
                el.number = last_num.saturating_add(last_r).saturating_add(1);
                self.elements.push_back(el);
            }
        }
    }

    pub fn debug(&self, indent: usize) -> Vec<String> {
        let mut lines = vec![format!("{}Timeline", " ".repeat(indent))];
        for el in &self.elements {
            lines.extend(el.debug(indent + 1));
        }
        lines
    }
}

/// Inheritable playlist attributes (`adaptive::playlist::AttrsNode` subset).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InheritedAttributes {
    pub duration: Option<Stime>,
    pub start_number: Option<u64>,
    pub timescale: Option<Timescale>,
    pub availability_time_offset: Option<VlcTick>,
    pub availability_time_complete: Option<bool>,
    pub timeline: Option<SegmentTimeline>,
}

/// Minimal playlist metadata referenced by `SegmentInformation` (`BasePlaylist`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PlaylistInfo {
    pub availability_start_time: VlcTick,
    pub duration: VlcTick,
    pub is_live: bool,
}

/// Parent context node (`adaptive::playlist::SegmentInformation`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentInformation {
    pub playlist: PlaylistInfo,
    pub period_start: VlcTick,
    pub period_duration: VlcTick,
    pub base_url: Option<String>,
    pub attrs: InheritedAttributes,
}

impl SegmentInformation {
    pub fn new(playlist: PlaylistInfo) -> Self {
        Self {
            playlist,
            period_start: 0,
            period_duration: 0,
            base_url: None,
            attrs: InheritedAttributes::default(),
        }
    }

    pub fn playlist(&self) -> &PlaylistInfo {
        &self.playlist
    }

    pub const fn period_start(&self) -> VlcTick {
        self.period_start
    }

    pub const fn period_duration(&self) -> VlcTick {
        self.period_duration
    }
}

/// Virtual or concrete segment bound to a `SegmentTemplate`
/// (`adaptive::playlist::SegmentTemplateSegment : public Segment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentTemplateSegment {
    pub start_time: Stime,
    pub duration: Stime,
    pub discontinuity: bool,
    pub start_byte: usize,
    pub end_byte: usize,
    pub debug_name: String,
    pub templated: bool,
    pub sequence: u64,
    pub discontinuity_sequence_number: u64,
    pub display_time: VlcTick,
    pub source_url: PlaylistUrl,
    pub parent_url: Option<String>,
    /// Parent template identifier (mirrors `protected: const SegmentTemplate *templ`).
    pub templ: Option<u64>,
}

impl Default for SegmentTemplateSegment {
    fn default() -> Self {
        Self::new(None)
    }
}

impl SegmentTemplateSegment {
    /// Constructs a `SegmentTemplateSegment` (`SegmentTemplateSegment(ICanonicalUrl * = nullptr)`).
    pub fn new(parent_url: Option<String>) -> Self {
        Self {
            start_time: 0,
            duration: 0,
            discontinuity: false,
            start_byte: 0,
            end_byte: 0,
            debug_name: String::from("SegmentTemplateSegment"),
            templated: true,
            sequence: 0,
            discontinuity_sequence_number: 0,
            display_time: VLC_TICK_INVALID,
            source_url: PlaylistUrl::new(),
            parent_url,
            templ: None,
        }
    }

    /// Sets the templated source URL (`void setSourceUrl(const std::string &url) override`).
    pub fn set_source_url(&mut self, url: &str) {
        self.source_url = PlaylistUrl::from_component(UrlComponent::new(url, self.templ));
    }

    /// Binds this segment to its owning `SegmentTemplate` (`void setParentTemplate(SegmentTemplate *)`).
    pub fn set_parent_template(&mut self, templ_id: Option<u64>) {
        self.templ = templ_id;
        for comp in &mut self.source_url.components {
            comp.templ_id = templ_id;
        }
    }

    pub const fn parent_template(&self) -> Option<u64> {
        self.templ
    }

    pub fn set_parent_url(&mut self, parent_url: Option<String>) {
        self.parent_url = parent_url;
    }

    pub fn url_segment(&self) -> &PlaylistUrl {
        &self.source_url
    }

    pub const fn is_template(&self) -> bool {
        self.templated
    }

    pub fn set_byte_range(&mut self, start: usize, end: usize) {
        self.start_byte = start;
        self.end_byte = end;
    }

    pub const fn offset(&self) -> usize {
        self.start_byte
    }

    pub const fn contains(&self, byte: usize) -> bool {
        if self.end_byte == 0 {
            return false;
        }
        byte >= self.start_byte && byte <= self.end_byte
    }

    pub const fn set_sequence_number(&mut self, seq: u64) {
        self.sequence = seq;
    }

    pub const fn sequence_number(&self) -> u64 {
        self.sequence
    }

    pub const fn set_discontinuity_sequence_number(&mut self, seq: u64) {
        self.discontinuity_sequence_number = seq;
    }

    pub const fn discontinuity_sequence_number(&self) -> u64 {
        self.discontinuity_sequence_number
    }

    pub const fn set_display_time(&mut self, time: VlcTick) {
        self.display_time = time;
    }

    pub const fn display_time(&self) -> VlcTick {
        self.display_time
    }

    pub fn debug(&self, indent: usize) -> Vec<String> {
        let mut line = format!(
            "{}{} url={}",
            " ".repeat(indent),
            self.debug_name,
            self.source_url.to_string_raw()
        );
        if self.start_byte != self.end_byte {
            line.push_str(&format!(" @{}+{}", self.start_byte, self.end_byte));
        }
        if self.start_time != 0 || self.duration != 0 {
            line.push_str(&format!(" stime={} dur={}", self.start_time, self.duration));
        }
        vec![line]
    }
}

impl CanonicalUrl for SegmentTemplateSegment {
    fn canonical_url(&self) -> PlaylistUrl {
        let mut url = PlaylistUrl::new();
        if let Some(parent) = &self.parent_url {
            url.append(UrlComponent::new(parent, None));
        }
        for comp in &self.source_url.components {
            url.append(comp.clone());
        }
        url
    }
}

/// Initialization segment bound to a `SegmentTemplate`
/// (`adaptive::playlist::SegmentTemplateInit : public InitSegment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentTemplateInit {
    pub debug_name: String,
    pub templated: bool,
    pub start_byte: usize,
    pub end_byte: usize,
    pub source_url: PlaylistUrl,
    pub parent_url: Option<String>,
    /// Owning template identifier (mirrors `protected: const SegmentTemplate *templ`).
    pub templ: Option<u64>,
}

impl SegmentTemplateInit {
    /// Constructs a `SegmentTemplateInit` (`SegmentTemplateInit(SegmentTemplate *, ICanonicalUrl * = nullptr)`).
    pub fn new(templ_id: Option<u64>, parent_url: Option<String>) -> Self {
        Self {
            debug_name: String::from("InitSegmentTemplate"),
            templated: true,
            start_byte: 0,
            end_byte: 0,
            source_url: PlaylistUrl::new(),
            parent_url,
            templ: templ_id,
        }
    }

    pub fn for_template(templ: &SegmentTemplate, parent_url: Option<String>) -> Self {
        Self::new(Some(templ.id()), parent_url)
    }

    /// Sets the templated initialization URL (`void setSourceUrl(const std::string &url) override`).
    pub fn set_source_url(&mut self, url: &str) {
        self.source_url = PlaylistUrl::from_component(UrlComponent::new(url, self.templ));
    }

    pub const fn parent_template(&self) -> Option<u64> {
        self.templ
    }

    pub fn url_segment(&self) -> &PlaylistUrl {
        &self.source_url
    }

    pub fn debug(&self, indent: usize) -> Vec<String> {
        vec![format!(
            "{}{} url={}",
            " ".repeat(indent),
            self.debug_name,
            self.source_url.to_string_raw()
        )]
    }
}

impl CanonicalUrl for SegmentTemplateInit {
    fn canonical_url(&self) -> PlaylistUrl {
        let mut url = PlaylistUrl::new();
        if let Some(parent) = &self.parent_url {
            url.append(UrlComponent::new(parent, None));
        }
        for comp in &self.source_url.components {
            url.append(comp.clone());
        }
        url
    }
}

/// Abstract segment base contract (`adaptive::playlist::AbstractSegmentBaseType`).
pub trait AbstractSegmentBase {
    fn get_min_ahead_time(&self, curnum: u64) -> VlcTick;
    fn get_media_segment(&self, number: u64) -> Option<SegmentTemplateSegment>;
    fn get_next_media_segment(
        &self,
        pos: u64,
        new_pos: &mut u64,
        gap: &mut bool,
    ) -> Option<SegmentTemplateSegment>;
    fn get_start_segment_number(&self) -> u64;
    fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64>;
    fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)>;
    fn debug(&self, indent: usize) -> Vec<String>;
}

/// DASH `SegmentTemplate` playlist node
/// (`adaptive::playlist::SegmentTemplate : public AbstractMultipleSegmentBaseType`).
#[derive(Debug, Clone)]
pub struct SegmentTemplate {
    id: u64,
    pub attrs: InheritedAttributes,
    /// Parent segment information (`protected: SegmentInformation *parentSegmentInformation`).
    pub parent_segment_information: Option<SegmentInformation>,
    /// Reusable virtual segment (`protected: SegmentTemplateSegment *virtualsegment`).
    virtual_segment: RefCell<SegmentTemplateSegment>,
    pub init_segment: Option<SegmentTemplateInit>,
}

impl SegmentTemplate {
    /// Constructs a `SegmentTemplate` (`SegmentTemplate(SegmentTemplateSegment *, SegmentInformation * = nullptr)`).
    pub fn new(
        mut virtual_segment: SegmentTemplateSegment,
        parent_segment_information: Option<SegmentInformation>,
    ) -> Self {
        let id = alloc_template_id();
        let parent_url = parent_segment_information
            .as_ref()
            .and_then(|info| info.base_url.clone());
        if virtual_segment.parent_url.is_none() {
            virtual_segment.set_parent_url(parent_url);
        }
        virtual_segment.set_parent_template(Some(id));
        Self {
            id,
            attrs: InheritedAttributes::default(),
            parent_segment_information,
            virtual_segment: RefCell::new(virtual_segment),
            init_segment: None,
        }
    }

    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Sets the media segment template URL (`void setSourceUrl(const std::string &url)`).
    pub fn set_source_url(&mut self, url: &str) {
        self.virtual_segment.borrow_mut().set_source_url(url);
    }

    pub fn set_init_segment(&mut self, mut init: SegmentTemplateInit) {
        init.templ = Some(self.id);
        for comp in &mut init.source_url.components {
            comp.templ_id = Some(self.id);
        }
        self.init_segment = Some(init);
    }

    pub fn get_init_segment(&self) -> Option<&SegmentTemplateInit> {
        self.init_segment.as_ref()
    }

    pub fn virtual_segment(&self) -> Ref<'_, SegmentTemplateSegment> {
        self.virtual_segment.borrow()
    }

    pub fn inherit_start_number(&self) -> u64 {
        self.attrs
            .start_number
            .or_else(|| {
                self.parent_segment_information
                    .as_ref()
                    .and_then(|p| p.attrs.start_number)
            })
            .unwrap_or(u64::MAX)
    }

    pub fn inherit_duration(&self) -> Stime {
        if let Some(d) = self.attrs.duration.filter(|&d| d > 0) {
            return d;
        }
        self.parent_segment_information
            .as_ref()
            .and_then(|p| p.attrs.duration.filter(|&d| d > 0))
            .unwrap_or(0)
    }

    pub fn inherit_timescale(&self) -> Timescale {
        if let Some(ts) = self.attrs.timescale.filter(|ts| ts.is_valid()) {
            return ts;
        }
        self.parent_segment_information
            .as_ref()
            .and_then(|p| p.attrs.timescale.filter(|ts| ts.is_valid()))
            .unwrap_or_else(|| Timescale::new(1))
    }

    pub fn inherit_segment_timeline(&self) -> Option<&SegmentTimeline> {
        self.attrs.timeline.as_ref().or_else(|| {
            self.parent_segment_information
                .as_ref()
                .and_then(|p| p.attrs.timeline.as_ref())
        })
    }

    /// Computes live template segment number (`uint64_t getLiveTemplateNumber(vlc_tick_t, bool = true) const`).
    pub fn get_live_template_number(&self, mut playback_time: VlcTick, abs: bool) -> u64 {
        let mut number = self.inherit_start_number();
        let dur = self.inherit_duration();
        if dur > 0 {
            let timescale = self.inherit_timescale();
            if abs {
                if let Some(info) = &self.parent_segment_information {
                    let stream_start = info
                        .playlist()
                        .availability_start_time
                        .saturating_add(info.period_start());
                    playback_time = playback_time.saturating_sub(stream_start);
                }
            }
            let elapsed = timescale.to_scaled(playback_time).saturating_sub(dur);
            if elapsed > 0 {
                number = number.saturating_add((elapsed / dur) as u64);
            }
        }
        number
    }

    /// Prunes timeline entries older than `time` (`void pruneByPlaybackTime(vlc_tick_t)`).
    pub fn prune_by_playback_time(&mut self, time: VlcTick) {
        let fallback_ts = self.inherit_timescale();
        if let Some(timeline) = self.attrs.timeline.as_mut() {
            timeline.prune_by_playback_time(time, fallback_ts);
        }
    }

    /// Prunes timeline entries prior to `number` (`size_t pruneBySequenceNumber(uint64_t)`).
    pub fn prune_by_sequence_number(&mut self, number: u64) -> usize {
        if let Some(timeline) = self.attrs.timeline.as_mut() {
            timeline.prune_by_sequence_number(number)
        } else {
            0
        }
    }

    /// Deterministic variant of `get_min_ahead_time` using an explicit Unix timestamp in seconds.
    pub fn get_min_ahead_time_at(&self, curnum: u64, now_sec: i64) -> VlcTick {
        if let Some(timeline) = self.inherit_segment_timeline() {
            let timescale = timeline.inherit_timescale(self.inherit_timescale());
            timescale.to_time(timeline.get_min_ahead_scaled_time(curnum))
        } else {
            let timescale = self.inherit_timescale();
            let current = self.get_live_template_number(vlc_tick_from_sec(now_sec), true);
            let dur = self.inherit_duration();
            let diff = current as i128 - curnum as i128;
            let len = diff
                .saturating_mul(dur as i128)
                .clamp(i64::MIN as i128, i64::MAX as i128) as Stime;
            timescale.to_time(len)
        }
    }

    /// Returns minimum buffered ahead time (`vlc_tick_t getMinAheadTime(uint64_t curnum) const override`).
    pub fn get_min_ahead_time(&self, curnum: u64) -> VlcTick {
        self.get_min_ahead_time_at(curnum, current_unix_seconds())
    }

    /// Updates `virtual_segment` timing for segment `pos`
    /// (`protected: void setVirtualSegmentTime(uint64_t pos, SegmentTemplateSegment *virtualsegment) const`).
    pub fn set_virtual_segment_time(
        &self,
        pos: u64,
        virtual_segment: &mut SegmentTemplateSegment,
    ) {
        if let Some((start_time, duration, _)) =
            self.get_scaled_playback_time_duration_by_segment_number(pos)
        {
            virtual_segment.start_time = start_time;
            virtual_segment.duration = duration;
        }
    }

    /// Returns media segment for `number` (`Segment *getMediaSegment(uint64_t number) const override`).
    pub fn get_media_segment(&self, number: u64) -> Option<SegmentTemplateSegment> {
        let valid = match self.inherit_segment_timeline() {
            None => true,
            Some(tl) => tl.max_element_number() >= number && tl.min_element_number() <= number,
        };
        if valid {
            let mut vseg = self.virtual_segment.borrow_mut();
            self.set_virtual_segment_time(number, &mut vseg);
            Some(vseg.clone())
        } else {
            None
        }
    }

    /// Advances to the next media segment at or after `pos`
    /// (`Segment *getNextMediaSegment(uint64_t, uint64_t *, bool *) const override`).
    pub fn get_next_media_segment(
        &self,
        pos: u64,
        new_pos: &mut u64,
        gap: &mut bool,
    ) -> Option<SegmentTemplateSegment> {
        *gap = false;
        *new_pos = pos;

        if let Some(timeline) = self.inherit_segment_timeline() {
            *new_pos = timeline.min_element_number().max(pos);
            if timeline.max_element_number() < pos {
                return None;
            }
        } else {
            if let Some(info) = &self.parent_segment_information {
                let playlist = info.playlist();
                if !playlist.is_live {
                    let timescale = self.inherit_timescale();
                    let segment_duration = self.inherit_duration();
                    let mut total_duration = info.period_duration();
                    if total_duration == 0 {
                        total_duration = playlist.duration;
                    }
                    if total_duration > 0 && segment_duration > 0 {
                        let scaled_total = timescale.to_scaled(total_duration) as i128;
                        let seg_dur = segment_duration as i128;
                        if scaled_total >= 0 {
                            let count = ((scaled_total + seg_dur - 1) / seg_dur) as u64;
                            let end_num = self.inherit_start_number().saturating_add(count);
                            if pos >= end_num {
                                *new_pos = pos;
                                return None;
                            }
                        }
                    }
                }
            }
            *new_pos = self.inherit_start_number().max(pos);
        }

        let mut vseg = self.virtual_segment.borrow_mut();
        self.set_virtual_segment_time(*new_pos, &mut vseg);
        Some(vseg.clone())
    }

    /// Returns the first available segment number (`uint64_t getStartSegmentNumber() const override`).
    pub fn get_start_segment_number(&self) -> u64 {
        if let Some(timeline) = self.inherit_segment_timeline() {
            timeline.min_element_number()
        } else {
            self.inherit_start_number()
        }
    }

    /// Deterministic variant of `get_segment_number_by_time` using an explicit Unix timestamp in seconds.
    pub fn get_segment_number_by_time_at(&self, time: VlcTick, now_sec: i64) -> Option<u64> {
        if let Some(timeline) = self.inherit_segment_timeline() {
            let timescale = timeline.inherit_timescale(self.inherit_timescale());
            let st = timescale.to_scaled(time);
            return Some(timeline.get_element_number_by_scaled_playback_time(st));
        }

        let duration = self.inherit_duration();
        if duration > 0 {
            if let Some(info) = &self.parent_segment_information {
                let playlist = info.playlist();
                if playlist.is_live {
                    let now = vlc_tick_from_sec(now_sec);
                    if time >= playlist.availability_start_time && time < now {
                        return Some(self.get_live_template_number(time, true));
                    } else if now.saturating_sub(playlist.availability_start_time) > time {
                        return Some(self.get_live_template_number(time, false));
                    } else {
                        return None;
                    }
                } else {
                    let timescale = self.inherit_timescale();
                    let start = self.inherit_start_number();
                    let offset = timescale.to_scaled(time) / duration;
                    let ret = if offset >= 0 {
                        start.saturating_add(offset as u64)
                    } else {
                        start.saturating_sub(offset.unsigned_abs())
                    };
                    return Some(ret);
                }
            }
        }

        None
    }

    /// Resolves segment number from playback time (`bool getSegmentNumberByTime(vlc_tick_t, uint64_t *) const override`).
    pub fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        self.get_segment_number_by_time_at(time, current_unix_seconds())
    }

    /// Resolves unscaled `(time, duration)` for `number`
    /// (`bool getPlaybackTimeDurationBySegmentNumber(uint64_t, vlc_tick_t *, vlc_tick_t *) const override`).
    pub fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        if number == u64::MAX {
            return None;
        }

        let (stime, sduration, timescale) =
            self.get_scaled_playback_time_duration_by_segment_number(number)?;
        Some((timescale.to_time(stime), timescale.to_time(sduration)))
    }

    /// Resolves scaled `(stime, sduration, timescale)` for `number`
    /// (`protected: bool getScaledPlaybackTimeDurationBySegmentNumber(...) const`).
    pub fn get_scaled_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(Stime, Stime, Timescale)> {
        if number == u64::MAX {
            return None;
        }

        if let Some(timeline) = self.inherit_segment_timeline() {
            let timescale = timeline.inherit_timescale(self.inherit_timescale());
            let (stime, sduration) =
                timeline.get_scaled_playback_time_duration_by_segment_number(number)?;
            Some((stime, sduration, timescale))
        } else {
            let timescale = self.inherit_timescale();
            let start_number = self.inherit_start_number();
            if number < start_number {
                return None;
            }
            let sduration = self.inherit_duration();
            let stime = ((number - start_number) as i128)
                .saturating_mul(sduration as i128)
                .clamp(i64::MIN as i128, i64::MAX as i128) as Stime;
            Some((stime, sduration, timescale))
        }
    }

    /// Formats debug diagnostics for this template (`void debug(vlc_object_t *, int = 0) const override`).
    pub fn debug(&self, indent: usize) -> Vec<String> {
        let mut lines = Vec::new();
        if let Some(init) = &self.init_segment {
            lines.extend(init.debug(indent));
        }
        lines.extend(self.virtual_segment.borrow().debug(indent));
        if let Some(tl) = &self.attrs.timeline {
            lines.extend(tl.debug(indent + 1));
        }
        lines
    }
}

impl AbstractSegmentBase for SegmentTemplate {
    fn get_min_ahead_time(&self, curnum: u64) -> VlcTick {
        SegmentTemplate::get_min_ahead_time(self, curnum)
    }

    fn get_media_segment(&self, number: u64) -> Option<SegmentTemplateSegment> {
        SegmentTemplate::get_media_segment(self, number)
    }

    fn get_next_media_segment(
        &self,
        pos: u64,
        new_pos: &mut u64,
        gap: &mut bool,
    ) -> Option<SegmentTemplateSegment> {
        SegmentTemplate::get_next_media_segment(self, pos, new_pos, gap)
    }

    fn get_start_segment_number(&self) -> u64 {
        SegmentTemplate::get_start_segment_number(self)
    }

    fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        SegmentTemplate::get_segment_number_by_time(self, time)
    }

    fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        SegmentTemplate::get_playback_time_duration_by_segment_number(self, number)
    }

    fn debug(&self, indent: usize) -> Vec<String> {
        SegmentTemplate::debug(self, indent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_vod_template(timescale: u64, duration: Stime, start_number: u64, total_sec: i64) -> SegmentTemplate {
        let mut info = SegmentInformation::new(PlaylistInfo {
            availability_start_time: 0,
            duration: vlc_tick_from_sec(total_sec),
            is_live: false,
        });
        info.base_url = Some(String::from("https://cdn.example.com/dash/"));
        let vseg = SegmentTemplateSegment::new(None);
        let mut tpl = SegmentTemplate::new(vseg, Some(info));
        tpl.attrs.timescale = Some(Timescale::new(timescale));
        tpl.attrs.duration = Some(duration);
        tpl.attrs.start_number = Some(start_number);
        tpl.set_source_url("seg-$Number$.m4s");
        tpl
    }

    #[test]
    fn vod_segment_timing_and_bounds() {
        let tpl = make_vod_template(1_000, 2_000, 1, 5);
        assert_eq!(tpl.get_start_segment_number(), 1);
        assert_eq!(tpl.get_playback_time_duration_by_segment_number(u64::MAX), None);
        assert_eq!(tpl.get_playback_time_duration_by_segment_number(0), None);
        assert_eq!(
            tpl.get_playback_time_duration_by_segment_number(2),
            Some((vlc_tick_from_sec(2), vlc_tick_from_sec(2)))
        );
        assert_eq!(tpl.get_segment_number_by_time(vlc_tick_from_sec(3)), Some(2));

        let mut next_pos = 0;
        let mut gap = true;
        let seg = tpl.get_next_media_segment(0, &mut next_pos, &mut gap).unwrap();
        assert!(!gap);
        assert_eq!(next_pos, 1);
        assert_eq!(seg.start_time, 0);
        assert_eq!(seg.duration, 2_000);
        assert_eq!(
            seg.canonical_url().to_string_raw(),
            "https://cdn.example.com/dash/seg-$Number$.m4s"
        );

        // 5 seconds / 2 seconds per segment => ceil = 3 segments (1, 2, 3); 4 is past end.
        assert!(tpl.get_next_media_segment(4, &mut next_pos, &mut gap).is_none());
    }

    #[test]
    fn timeline_lookup_ahead_time_and_pruning() {
        let vseg = SegmentTemplateSegment::new(None);
        let mut tpl = SegmentTemplate::new(vseg, None);
        tpl.attrs.timescale = Some(Timescale::new(90_000));

        let mut tl = SegmentTimeline::new();
        // Segments 10, 11, 12 (r=2) of 90_000 ticks (1s each), starting at t=0.
        tl.add_element(10, 90_000, 2, 0);
        // Segment 13 of 180_000 ticks (2s), starting continuously at t=270_000.
        tl.add_element(13, 180_000, 0, 0);
        tpl.attrs.timeline = Some(tl);

        assert_eq!(tpl.get_start_segment_number(), 10);
        assert_eq!(tpl.get_segment_number_by_time(vlc_tick_from_ms(1_500)), Some(11));
        assert_eq!(tpl.get_segment_number_by_time(vlc_tick_from_ms(4_000)), Some(13));
        assert!(tpl.get_media_segment(9).is_none());
        let seg13 = tpl.get_media_segment(13).unwrap();
        assert_eq!(seg13.start_time, 270_000);
        assert_eq!(seg13.duration, 180_000);

        // Min ahead from segment 11: seg 12 (1s) + seg 13 (2s) = 3s.
        assert_eq!(tpl.get_min_ahead_time(11), vlc_tick_from_sec(3));

        // Prune segments < 12 => removes 10 and 11 (2 segments).
        assert_eq!(tpl.prune_by_sequence_number(12), 2);
        assert_eq!(tpl.get_start_segment_number(), 12);
        assert!(tpl.get_media_segment(11).is_none());
        assert_eq!(
            tpl.get_playback_time_duration_by_segment_number(12),
            Some((vlc_tick_from_sec(2), vlc_tick_from_sec(1)))
        );
    }

    #[test]
    fn live_template_number_and_init_segment() {
        let mut info = SegmentInformation::new(PlaylistInfo {
            availability_start_time: vlc_tick_from_sec(1_000),
            duration: 0,
            is_live: true,
        });
        info.period_start = vlc_tick_from_sec(100);
        let vseg = SegmentTemplateSegment::new(None);
        let mut tpl = SegmentTemplate::new(vseg, Some(info));
        tpl.attrs.timescale = Some(Timescale::new(1_000));
        tpl.attrs.duration = Some(2_000);
        tpl.attrs.start_number = Some(100);

        let mut init = SegmentTemplateInit::for_template(&tpl, Some(String::from("https://cdn.example.com")));
        init.set_source_url("init-$RepresentationID$.mp4");
        assert_eq!(init.parent_template(), Some(tpl.id()));
        assert_eq!(
            init.canonical_url().to_string_raw(),
            "https://cdn.example.com/init-$RepresentationID$.mp4"
        );
        tpl.set_init_segment(init);

        // AST=1000s, PS=100s => streamstart=1100s. At t=1110s, elapsed = 10s - 2s = 8s => +4 segments.
        assert_eq!(
            tpl.get_live_template_number(vlc_tick_from_sec(1_110), true),
            104
        );
        assert_eq!(
            tpl.get_segment_number_by_time_at(vlc_tick_from_sec(1_110), 1_120),
            Some(104)
        );
        // At now=1120s, live edge is 1120s => current = 100 + (20 - 2)/2 = 109. Ahead of 104 = 5 * 2s = 10s.
        assert_eq!(
            tpl.get_min_ahead_time_at(104, 1_120),
            vlc_tick_from_sec(10)
        );
    }
}
