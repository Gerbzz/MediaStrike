//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/IsoffMainParser.cpp`.
//!
//! Copyright (C) 2010 - 2012 Klagenfurt University
//! Authors: Christopher Mueller, Christian Timmerer
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use crate::prelude::*;

/// Default MPEG-DASH MPD XML namespace (`dash::mpd::NS_DASH`).
pub const NS_DASH: &str = "urn:mpeg:dash:schema:mpd:2011";

/// MPEG-DASH role scheme URN (`urn:mpeg:dash:role:2011`).
pub const DASH_ROLE_SCHEME_URI: &str = "urn:mpeg:dash:role:2011";

/// DASH profile enumeration (`dash::mpd::Profile::Name`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProfileName {
    #[default]
    Unknown,
    Full,
    ISOOnDemand,
    ISOMain,
    ISOLive,
    MPEG2TSMain,
    MPEG2TSSimple,
}

const PROFILE_URN_MAP: &[(ProfileName, &str)] = &[
    (ProfileName::Full, "urn:mpeg:dash:profile:full:2011"),
    (
        ProfileName::ISOOnDemand,
        "urn:mpeg:dash:profile:isoff-on-demand:2011",
    ),
    (
        ProfileName::ISOOnDemand,
        "urn:mpeg:mpegB:profile:dash:isoff-basic-on-demand:cm",
    ),
    (
        ProfileName::ISOOnDemand,
        "urn:mpeg:dash:profile:isoff-ondemand:2011",
    ),
    (ProfileName::ISOMain, "urn:mpeg:dash:profile:isoff-main:2011"),
    (ProfileName::ISOLive, "urn:mpeg:dash:profile:isoff-live:2011"),
    (
        ProfileName::MPEG2TSMain,
        "urn:mpeg:dash:profile:mp2t-main:2011",
    ),
    (
        ProfileName::MPEG2TSSimple,
        "urn:mpeg:dash:profile:mp2t-simple:2011",
    ),
];

/// DASH MPD profile wrapper (`dash::mpd::Profile`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Profile {
    pub kind: ProfileName,
}

impl Profile {
    pub const fn new(kind: ProfileName) -> Self {
        Self { kind }
    }

    pub fn from_urn(urn: &str) -> Self {
        let trimmed = urn.trim();
        for &(kind, candidate) in PROFILE_URN_MAP {
            if trimmed == candidate {
                return Self { kind };
            }
        }
        Self {
            kind: ProfileName::Unknown,
        }
    }

    pub fn as_urn(&self) -> &'static str {
        for &(kind, candidate) in PROFILE_URN_MAP {
            if kind == self.kind {
                return candidate;
            }
        }
        ""
    }
}

/// Adaptive playlist role value (`adaptive::playlist::Role::Value`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RoleValue {
    #[default]
    Main,
    Alternate,
    Supplementary,
    Commentary,
    Dub,
    Caption,
    Subtitle,
}

impl RoleValue {
    pub fn from_dash_str(value: &str) -> Option<Self> {
        match value {
            "main" => Some(Self::Main),
            "alternate" => Some(Self::Alternate),
            "supplementary" => Some(Self::Supplementary),
            "commentary" => Some(Self::Commentary),
            "dub" => Some(Self::Dub),
            "caption" => Some(Self::Caption),
            "subtitle" => Some(Self::Subtitle),
            _ => None,
        }
    }
}

/// XML attribute (`adaptive::xml::Node::Attribute`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XmlAttribute {
    pub name: String,
    pub namespace: String,
    pub value: String,
}

impl XmlAttribute {
    pub fn new(
        name: impl Into<String>,
        namespace: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            namespace: namespace.into(),
            value: value.into(),
        }
    }

    pub fn matches(&self, name: &str, ns: &str) -> bool {
        self.namespace == ns && self.name == name
    }
}

/// XML DOM node (`adaptive::xml::Node`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XmlNode {
    pub name: String,
    pub namespace: String,
    pub text: String,
    pub attributes: Vec<XmlAttribute>,
    pub sub_nodes: Vec<XmlNode>,
}

impl XmlNode {
    pub fn new(name: impl Into<String>, namespace: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            namespace: namespace.into(),
            text: String::new(),
            attributes: Vec::new(),
            sub_nodes: Vec::new(),
        }
    }

    pub fn with_attr(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes
            .push(XmlAttribute::new(name, String::new(), value));
        self
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    pub fn with_child(mut self, child: XmlNode) -> Self {
        self.sub_nodes.push(child);
        self
    }

    pub fn matches(&self, name: &str, ns: &str) -> bool {
        self.namespace == ns && self.name == name
    }

    pub fn has_attribute(&self, key: &str) -> bool {
        self.has_attribute_ns(key, "")
    }

    pub fn has_attribute_ns(&self, key: &str, ns: &str) -> bool {
        self.attributes
            .iter()
            .any(|attr| attr.name == key && attr.namespace == ns)
    }

    pub fn get_attribute_value(&self, key: &str) -> &str {
        self.get_attribute_value_ns(key, "")
    }

    pub fn get_attribute_value_ns(&self, key: &str, ns: &str) -> &str {
        self.attributes
            .iter()
            .find(|attr| attr.name == key && attr.namespace == ns)
            .map(|attr| attr.value.as_str())
            .unwrap_or("")
    }

    /// Direct child elements matching `(name, ns)` (`DOMHelper::getChildElementByTagName`).
    pub fn get_child_elements_by_tag_name<'a>(
        &'a self,
        name: &str,
        ns: &str,
    ) -> Vec<&'a XmlNode> {
        self.sub_nodes
            .iter()
            .filter(|child| child.matches(name, ns))
            .collect()
    }

    /// First direct child element matching `(name, ns)` (`DOMHelper::getFirstChildElementByName`).
    pub fn get_first_child_element_by_name<'a>(
        &'a self,
        name: &str,
        ns: &str,
    ) -> Option<&'a XmlNode> {
        self.sub_nodes.iter().find(|child| child.matches(name, ns))
    }

    /// Descendant elements matching `(name, ns)` (`DOMHelper::getElementByTagName`).
    pub fn get_elements_by_tag_name<'a>(
        &'a self,
        name: &str,
        ns: &str,
        self_contain: bool,
    ) -> Vec<&'a XmlNode> {
        let mut out = Vec::new();
        for child in &self.sub_nodes {
            collect_elements_by_tag_name(child, name, ns, &mut out, self_contain);
        }
        out
    }
}

fn collect_elements_by_tag_name<'a>(
    node: &'a XmlNode,
    name: &str,
    ns: &str,
    out: &mut Vec<&'a XmlNode>,
    self_contain: bool,
) {
    if !self_contain && node.matches(name, ns) {
        out.push(node);
        return;
    }

    if node.matches(name, ns) {
        out.push(node);
    }

    for child in &node.sub_nodes {
        collect_elements_by_tag_name(child, name, ns, out, self_contain);
    }
}

/// Identifier value (`adaptive::playlist::ID`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum SegmentId {
    Str(String),
    Num(u64),
}

impl SegmentId {
    pub fn as_string(&self) -> String {
        match self {
            Self::Str(s) => s.clone(),
            Self::Num(n) => n.to_string(),
        }
    }
}

/// Availability attributes attached to periods, base URLs, or segment info.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct AvailabilityAttrs {
    pub availability_time_offset: Option<VlcTick>,
    pub availability_time_complete: Option<bool>,
}

/// Initialization segment descriptor (`adaptive::playlist::InitSegment`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InitSegment {
    pub source_url: String,
    pub byte_range: Option<(u64, u64)>,
}

/// Index segment descriptor (`dash::mpd::DashIndexSegment`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct IndexSegment {
    pub byte_range: Option<(u64, u64)>,
}

impl IndexSegment {
    pub fn offset(&self) -> u64 {
        self.byte_range.map(|(start, _)| start).unwrap_or(0)
    }
}

/// Single `<S>` entry in a `SegmentTimeline`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct TimelineElement {
    pub number: u64,
    pub duration: i64,
    pub repeat: u64,
    pub start_time: Option<i64>,
}

/// Segment timeline (`adaptive::playlist::SegmentTimeline`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentTimeline {
    pub start_number: Option<u64>,
    pub elements: Vec<TimelineElement>,
}

impl SegmentTimeline {
    pub fn add_element(
        &mut self,
        number: u64,
        duration: i64,
        repeat: u64,
        start_time: Option<i64>,
    ) {
        self.elements.push(TimelineElement {
            number,
            duration,
            repeat,
            start_time,
        });
    }
}

/// Single `<SegmentBase>` element.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentBase {
    pub initialization_segment: Option<InitSegment>,
    pub index_segment: Option<IndexSegment>,
    pub byte_range: Option<(u64, u64)>,
    pub timescale: Option<u64>,
}

/// Single media segment inside `<SegmentList>`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Segment {
    pub source_url: String,
    pub byte_range: Option<(u64, u64)>,
    pub start_time: i64,
    pub duration: i64,
    pub sequence_number: u64,
}

/// `<SegmentList>` element.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentList {
    pub initialization_segment: Option<InitSegment>,
    pub index_segment: Option<IndexSegment>,
    pub timescale: Option<u64>,
    pub duration: Option<i64>,
    pub start_number: Option<u64>,
    pub timeline: Option<SegmentTimeline>,
    pub segments: Vec<Segment>,
}

/// `<SegmentTemplate>` element.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentTemplate {
    pub media_url: String,
    pub initialization_segment: Option<InitSegment>,
    pub index_segment: Option<IndexSegment>,
    pub timescale: Option<u64>,
    pub duration: Option<i64>,
    pub start_number: Option<u64>,
    pub timeline: Option<SegmentTimeline>,
}

/// Common segment information (`adaptive::playlist::SegmentInformation`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentInformation {
    pub id: Option<SegmentId>,
    pub timescale: Option<u64>,
    pub availability: AvailabilityAttrs,
    pub segment_base: Option<SegmentBase>,
    pub segment_list: Option<SegmentList>,
    pub segment_template: Option<SegmentTemplate>,
}

impl SegmentInformation {
    pub fn has_media_segment(&self) -> bool {
        if let Some(list) = &self.segment_list {
            if !list.segments.is_empty() {
                return true;
            }
        }
        if let Some(template) = &self.segment_template {
            if !template.media_url.is_empty() {
                return true;
            }
        }
        self.segment_base.is_some()
    }
}

/// Common attributes shared by `AdaptationSet` and `Representation`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CommonAttributesElements {
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub mime_type: Option<String>,
}

/// DASH `<Representation>` model (`dash::mpd::Representation`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Representation {
    pub id: Option<SegmentId>,
    pub base_url: Option<String>,
    pub base_url_availability: AvailabilityAttrs,
    pub common: CommonAttributesElements,
    pub bandwidth: Option<i32>,
    pub codecs: Vec<String>,
    pub segment_info: SegmentInformation,
}

/// DASH `<AdaptationSet>` model (`dash::mpd::AdaptationSet`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AdaptationSet {
    pub common: CommonAttributesElements,
    pub lang: Option<String>,
    pub bitstream_switching: bool,
    pub segment_aligned: bool,
    pub base_url: Option<String>,
    pub base_url_availability: AvailabilityAttrs,
    pub role: Option<RoleValue>,
    pub description: String,
    pub segment_info: SegmentInformation,
    pub representations: Vec<Representation>,
}

/// DASH `<Period>` model (`adaptive::playlist::BasePeriod`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BasePeriod {
    pub start_time: VlcTick,
    pub duration: VlcTick,
    pub base_url: Option<String>,
    pub base_url_availability: AvailabilityAttrs,
    pub segment_info: SegmentInformation,
    pub adaptation_sets: Vec<AdaptationSet>,
}

/// DASH `<ProgramInformation>` model (`dash::mpd::ProgramInformation`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ProgramInformation {
    pub title: String,
    pub source: String,
    pub copyright: String,
    pub more_information_url: String,
}

/// Top-level DASH MPD playlist (`dash::mpd::MPD`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Mpd {
    pub profile: Profile,
    pub needs_updates: bool,
    pub low_latency: bool,
    pub duration: VlcTick,
    pub min_buffer_time: VlcTick,
    pub min_update_period: VlcTick,
    pub max_segment_duration: VlcTick,
    pub mpd_type: String,
    pub availability_start_time: VlcTick,
    pub availability_end_time: VlcTick,
    pub time_shift_buffer_depth: VlcTick,
    pub suggested_presentation_delay: VlcTick,
    pub base_urls: Vec<String>,
    pub playlist_url: String,
    pub program_info: Option<ProgramInformation>,
    pub periods: Vec<BasePeriod>,
    pub start_number: u64,
}

impl Mpd {
    pub fn new(profile: Profile) -> Self {
        Self {
            profile,
            needs_updates: false,
            low_latency: false,
            duration: 0,
            min_buffer_time: 0,
            min_update_period: 0,
            max_segment_duration: 0,
            mpd_type: String::new(),
            availability_start_time: 0,
            availability_end_time: 0,
            time_shift_buffer_depth: 0,
            suggested_presentation_delay: 0,
            base_urls: Vec::new(),
            playlist_url: String::new(),
            program_info: None,
            periods: Vec::new(),
            start_number: 1,
        }
    }
}

/// Helper matching `adaptive::Helper::getDirectoryPath`.
pub fn get_directory_path(path: &str) -> String {
    match path.rfind('/') {
        Some(pos) => path[..pos].to_string(),
        None => path.to_string(),
    }
}

/// Parses an ISO 8601 duration string (`IsoTime` / `str_duration`) into `VlcTick`.
/// Returns `-1` when the input does not start with `'P'`.
pub fn parse_iso_time(input: &str) -> VlcTick {
    let bytes = input.as_bytes();
    if bytes.first() != Some(&b'P') {
        return -1;
    }

    let mut idx = 1usize;
    let mut time_designator_reached = false;
    let mut total_ticks: VlcTick = 0;

    while idx < bytes.len() {
        let (number, consumed) = parse_leading_f64(&input[idx..]);
        idx += consumed;
        if idx >= bytes.len() {
            break;
        }

        let designator = bytes[idx] as char;
        let mul = match designator {
            'M' => {
                if time_designator_reached {
                    60.0
                } else {
                    0.0
                }
            }
            'Y' | 'W' => 0.0,
            'D' => 86_400.0,
            'T' => {
                time_designator_reached = true;
                0.0
            }
            'H' => 3_600.0,
            'S' => 1.0,
            _ => 0.0,
        };

        if mul != 0.0 {
            let ticks = (mul * number * CLOCK_FREQ as f64).round() as VlcTick;
            total_ticks = total_ticks.saturating_add(ticks);
        }
        idx += 1;
    }

    total_ticks
}

/// Parses an ISO 8601 UTC date-time string (`UTCTime`) into `VlcTick`.
/// Returns `0` on parse failure.
pub fn parse_utc_time(input: &str) -> VlcTick {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return 0;
    }

    let (date_part, rest) = match trimmed.find('T') {
        Some(pos) => (&trimmed[..pos], Some(&trimmed[pos + 1..])),
        None => (trimmed, None),
    };

    let mut date_fields = date_part.split('-');
    let Some(year) = date_fields.next().and_then(|s| s.parse::<i64>().ok()) else {
        return 0;
    };
    let Some(month) = date_fields.next().and_then(|s| s.parse::<i64>().ok()) else {
        return 0;
    };
    let Some(day) = date_fields.next().and_then(|s| s.parse::<i64>().ok()) else {
        return 0;
    };

    let mut hour: i64 = 0;
    let mut minute: i64 = 0;
    let mut second: i64 = 0;
    let mut frac_num: i64 = 0;
    let mut frac_den: i64 = 1;
    let mut tz_minutes: i64 = 0;

    if let Some(mut time_str) = rest {
        if let Some(stripped) = time_str.strip_suffix('Z') {
            time_str = stripped;
        } else if let Some(tz_pos) = time_str.find(['+', '-']) {
            let sign = if &time_str[tz_pos..=tz_pos] == "+" {
                1i64
            } else {
                -1i64
            };
            let tz_spec = &time_str[tz_pos + 1..];
            time_str = &time_str[..tz_pos];
            tz_minutes = parse_tz_offset_minutes(sign, tz_spec);
        }

        if let Some(dot_pos) = time_str.find('.') {
            let frac_str = &time_str[dot_pos + 1..];
            time_str = &time_str[..dot_pos];
            for ch in frac_str.bytes() {
                if !ch.is_ascii_digit() {
                    break;
                }
                if frac_den <= 1_000_000_000 {
                    frac_num = frac_num * 10 + (ch - b'0') as i64;
                    frac_den *= 10;
                }
            }
        }

        let mut hms = time_str.split(':');
        if let Some(h) = hms.next() {
            if !h.is_empty() {
                let Ok(parsed) = h.parse::<i64>() else {
                    return 0;
                };
                hour = parsed;
            }
        }
        if let Some(m) = hms.next() {
            if !m.is_empty() {
                let Ok(parsed) = m.parse::<i64>() else {
                    return 0;
                };
                minute = parsed;
            }
        }
        if let Some(s) = hms.next() {
            if !s.is_empty() {
                let Ok(parsed) = s.parse::<i64>() else {
                    return 0;
                };
                second = parsed;
            }
        }
    }

    let days = days_from_civil(year, month, day);
    let secs = days * 86_400 + hour * 3_600 + minute * 60 + second - tz_minutes * 60;
    let mut ticks = secs.saturating_mul(CLOCK_FREQ);
    if frac_den > 1 {
        ticks = ticks.saturating_add(frac_num.saturating_mul(CLOCK_FREQ) / frac_den);
    }
    ticks
}

fn parse_tz_offset_minutes(sign: i64, tz_spec: &str) -> i64 {
    if tz_spec.len() >= 4 {
        let hours = tz_spec[..2].parse::<i64>().unwrap_or(0);
        let mins = if tz_spec.len() == 5 && tz_spec.as_bytes()[2] == b':' {
            tz_spec[3..5].parse::<i64>().unwrap_or(0)
        } else {
            tz_spec[2..4].parse::<i64>().unwrap_or(0)
        };
        sign * (hours * 60 + mins)
    } else {
        let hours = tz_spec.parse::<i64>().unwrap_or(0);
        sign * hours * 60
    }
}

/// Converts a Gregorian proleptic civil date to days since 1970-01-01.
const fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m_adj = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * m_adj + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn parse_leading_f64(s: &str) -> (f64, usize) {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    let start = i;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let mut saw_digit = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        saw_digit = true;
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            saw_digit = true;
            i += 1;
        }
    }
    if !saw_digit {
        return (0.0, 0);
    }
    let val = s[start..i].parse::<f64>().unwrap_or(0.0);
    (val, i)
}

fn parse_u64_or_zero(s: &str) -> u64 {
    s.trim().parse::<u64>().unwrap_or(0)
}

fn parse_i64_or_zero(s: &str) -> i64 {
    s.trim().parse::<i64>().unwrap_or(0)
}

fn parse_i32_or_zero(s: &str) -> i32 {
    s.trim().parse::<i32>().unwrap_or(0)
}

fn parse_f64_or_zero(s: &str) -> f64 {
    s.trim().parse::<f64>().unwrap_or(0.0)
}

fn parse_index_range(range: &str) -> Option<(u64, u64)> {
    let (lhs, rhs) = range.split_once('-')?;
    let start = lhs.trim().parse::<u64>().ok()?;
    let end = rhs.trim().parse::<u64>().ok()?;
    Some((start, end))
}

fn parse_byte_range_atoi(range: &str) -> (u64, u64) {
    match range.find('-') {
        Some(pos) => {
            let start = parse_u64_or_zero(&range[..pos]);
            let end = parse_u64_or_zero(&range[pos + 1..]);
            (start, end)
        }
        None => {
            let start = parse_u64_or_zero(range);
            (start, 0)
        }
    }
}

struct SegmentBaseFields {
    initialization_segment: Option<InitSegment>,
    index_segment: Option<IndexSegment>,
    byte_range: Option<(u64, u64)>,
    timescale: Option<u64>,
}

struct MultipleSegmentBaseFields {
    base: SegmentBaseFields,
    duration: Option<i64>,
    start_number: Option<u64>,
    timeline: Option<SegmentTimeline>,
}

/// MPEG-DASH ISO BMFF Main MPD parser (`dash::mpd::IsoffMainParser`).
#[derive(Debug, Clone, Default)]
pub struct IsoffMainParser {
    pub root: Option<XmlNode>,
    pub playlist_url: String,
}

impl IsoffMainParser {
    pub fn new(root: Option<XmlNode>, playlist_url: impl Into<String>) -> Self {
        Self {
            root,
            playlist_url: playlist_url.into(),
        }
    }

    pub fn parse(&self) -> VlcResult<Mpd> {
        let root = self
            .root
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("missing MPD root XML node".to_string()))?;

        let mut mpd = Mpd::new(self.get_profile());
        self.parse_mpd_attributes(&mut mpd, root);
        let prog_node = root.get_first_child_element_by_name(
            "ProgramInformation",
            self.get_dash_namespace(),
        );
        self.parse_program_information(prog_node, &mut mpd);
        self.parse_mpd_base_url(&mut mpd, root);
        self.parse_periods(&mut mpd, root);
        mpd.start_number = 1;
        Ok(mpd)
    }

    pub fn get_profile(&self) -> Profile {
        let Some(root) = &self.root else {
            return Profile::new(ProfileName::Unknown);
        };

        let mut urn = root.get_attribute_value("profiles");
        if urn.is_empty() {
            // The standard spells it both ways.
            urn = root.get_attribute_value("profile");
        }
        if urn.is_empty() {
            return Profile::new(ProfileName::Unknown);
        }

        for candidate in urn.split(',') {
            let prof = Profile::from_urn(candidate);
            if prof.kind != ProfileName::Unknown {
                return prof;
            }
        }
        Profile::new(ProfileName::Unknown)
    }

    pub fn get_dash_namespace(&self) -> &str {
        self.root
            .as_ref()
            .map(|node| node.namespace.as_str())
            .unwrap_or("")
    }

    fn parse_availability(mpd: &mut Mpd, node: &XmlNode, avail: &mut AvailabilityAttrs) {
        if node.has_attribute("availabilityTimeOffset") {
            let val = parse_f64_or_zero(node.get_attribute_value("availabilityTimeOffset"));
            avail.availability_time_offset = Some((val * CLOCK_FREQ as f64).round() as VlcTick);
        }
        if node.has_attribute("availabilityTimeComplete") {
            let is_incomplete = node.get_attribute_value("availabilityTimeComplete") == "false";
            avail.availability_time_complete = Some(!is_incomplete);
            if is_incomplete {
                mpd.low_latency = true;
            }
        }
    }

    pub fn parse_mpd_base_url(&self, mpd: &mut Mpd, root: &XmlNode) {
        let base_urls = root.get_child_elements_by_tag_name("BaseURL", self.get_dash_namespace());
        for node in base_urls {
            mpd.base_urls.push(node.text.clone());
        }

        let mut dir = get_directory_path(&self.playlist_url);
        dir.push('/');
        mpd.playlist_url = dir;
    }

    pub fn parse_mpd_attributes(&self, mpd: &mut Mpd, node: &XmlNode) {
        mpd.needs_updates = false;

        for attr in &node.attributes {
            match attr.name.as_str() {
                "mediaPresentationDuration" => {
                    mpd.duration = parse_iso_time(&attr.value);
                }
                "minBufferTime" => {
                    mpd.min_buffer_time = parse_iso_time(&attr.value);
                }
                "minimumUpdatePeriod" => {
                    mpd.needs_updates = true;
                    let min_update = parse_iso_time(&attr.value);
                    if min_update > 0 {
                        mpd.min_update_period = min_update;
                    }
                }
                "maxSegmentDuration" => {
                    mpd.max_segment_duration = parse_iso_time(&attr.value);
                }
                "type" => {
                    mpd.mpd_type = attr.value.clone();
                }
                "availabilityStartTime" => {
                    mpd.availability_start_time = parse_utc_time(&attr.value);
                }
                "availabilityEndTime" => {
                    mpd.availability_end_time = parse_utc_time(&attr.value);
                }
                "timeShiftBufferDepth" => {
                    mpd.time_shift_buffer_depth = parse_iso_time(&attr.value);
                }
                "suggestedPresentationDelay" => {
                    mpd.suggested_presentation_delay = parse_iso_time(&attr.value);
                }
                _ => {}
            }
        }
    }

    pub fn parse_periods(&self, mpd: &mut Mpd, root: &XmlNode) {
        let periods = root.get_elements_by_tag_name("Period", self.get_dash_namespace(), false);
        let mut next_id: u64 = 0;

        for period_node in periods {
            let mut period = BasePeriod::default();
            self.parse_segment_information(mpd, period_node, &mut period.segment_info, &mut next_id);

            if period_node.has_attribute("start") {
                period.start_time = parse_iso_time(period_node.get_attribute_value("start"));
            }
            if period_node.has_attribute("duration") {
                period.duration = parse_iso_time(period_node.get_attribute_value("duration"));
            }

            let base_urls =
                period_node.get_child_elements_by_tag_name("BaseURL", self.get_dash_namespace());
            if let Some(first_base_url) = base_urls.first() {
                period.base_url = Some(first_base_url.text.clone());
                Self::parse_availability(mpd, first_base_url, &mut period.base_url_availability);
            }

            self.parse_adaptation_sets(mpd, period_node, &mut period);
            mpd.periods.push(period);
        }
    }

    fn parse_segment_base_type(
        &self,
        node: &XmlNode,
        is_segment_base: bool,
        base: &mut SegmentBaseFields,
    ) {
        let init_node =
            node.get_first_child_element_by_name("Initialization", self.get_dash_namespace());
        base.initialization_segment = Self::parse_init_segment(init_node);

        if node.has_attribute("indexRange") {
            if let Some((start, end)) = parse_index_range(node.get_attribute_value("indexRange")) {
                base.index_segment = Some(IndexSegment {
                    byte_range: Some((start, end)),
                });
                // Index must be before data, so data starts at index end.
                if is_segment_base {
                    base.byte_range = Some((end + 1, 0));
                }
            }
        }

        if node.has_attribute("timescale") {
            base.timescale = Some(parse_u64_or_zero(node.get_attribute_value("timescale")));
        }
    }

    fn parse_multiple_segment_base_type(
        &self,
        node: &XmlNode,
        inherited_start_number: Option<u64>,
        fields: &mut MultipleSegmentBaseFields,
    ) {
        self.parse_segment_base_type(node, false, &mut fields.base);

        if node.has_attribute("duration") {
            fields.duration = Some(parse_i64_or_zero(node.get_attribute_value("duration")));
        }
        if node.has_attribute("startNumber") {
            fields.start_number = Some(parse_u64_or_zero(node.get_attribute_value("startNumber")));
        }

        let timeline_node =
            node.get_first_child_element_by_name("SegmentTimeline", self.get_dash_namespace());
        let effective_start = fields.start_number.or(inherited_start_number);
        fields.timeline = self.parse_timeline(timeline_node, effective_start);
    }

    fn parse_segment_template(
        &self,
        mpd: &mut Mpd,
        template_node: Option<&XmlNode>,
        info: &mut SegmentInformation,
        inherited_start_number: Option<u64>,
    ) -> usize {
        let Some(template_node) = template_node else {
            return 0;
        };

        let media_url = if template_node.has_attribute("media") {
            template_node.get_attribute_value("media").to_string()
        } else {
            String::new()
        };

        let mut mult = MultipleSegmentBaseFields {
            base: SegmentBaseFields {
                initialization_segment: None,
                index_segment: None,
                byte_range: None,
                timescale: None,
            },
            duration: None,
            start_number: None,
            timeline: None,
        };
        self.parse_multiple_segment_base_type(template_node, inherited_start_number, &mut mult);
        Self::parse_availability(mpd, template_node, &mut info.availability);

        let mut init_seg = mult.base.initialization_segment;
        if template_node.has_attribute("initialization") {
            let init_url = template_node.get_attribute_value("initialization");
            if !init_url.is_empty() {
                init_seg = Some(InitSegment {
                    source_url: init_url.to_string(),
                    byte_range: None,
                });
            }
        }

        let is_empty_media = media_url.is_empty();
        info.segment_template = Some(SegmentTemplate {
            media_url,
            initialization_segment: init_seg,
            index_segment: mult.base.index_segment,
            timescale: mult.base.timescale,
            duration: mult.duration,
            start_number: mult.start_number,
            timeline: mult.timeline,
        });

        usize::from(is_empty_media)
    }

    fn parse_segment_information(
        &self,
        mpd: &mut Mpd,
        node: &XmlNode,
        info: &mut SegmentInformation,
        next_id: &mut u64,
    ) -> usize {
        let inherited_start = Some(mpd.start_number);
        let ns = self.get_dash_namespace();

        let mut total = 0usize;
        total += self.parse_segment_base(
            mpd,
            node.get_first_child_element_by_name("SegmentBase", ns),
            info,
        );
        total += self.parse_segment_list(
            mpd,
            node.get_first_child_element_by_name("SegmentList", ns),
            info,
            inherited_start,
        );
        total += self.parse_segment_template(
            mpd,
            node.get_first_child_element_by_name("SegmentTemplate", ns),
            info,
            inherited_start,
        );

        if node.has_attribute("timescale") {
            info.timescale = Some(parse_u64_or_zero(node.get_attribute_value("timescale")));
        }

        Self::parse_availability(mpd, node, &mut info.availability);

        if node.has_attribute("id") {
            info.id = Some(SegmentId::Str(node.get_attribute_value("id").to_string()));
        } else {
            info.id = Some(SegmentId::Num(*next_id));
            *next_id += 1;
        }

        total
    }

    pub fn parse_adaptation_sets(
        &self,
        mpd: &mut Mpd,
        period_node: &XmlNode,
        period: &mut BasePeriod,
    ) {
        let adaptation_sets = period_node.get_elements_by_tag_name(
            "AdaptationSet",
            self.get_dash_namespace(),
            false,
        );
        let mut next_id: u64 = 0;

        for as_node in adaptation_sets {
            let mut adaptation_set = AdaptationSet::default();

            Self::parse_common_attributes_elements(as_node, &mut adaptation_set.common);

            if as_node.has_attribute("lang") {
                adaptation_set.lang = Some(as_node.get_attribute_value("lang").to_string());
            }
            if as_node.has_attribute("bitstreamSwitching") {
                adaptation_set.bitstream_switching =
                    as_node.get_attribute_value("bitstreamSwitching") == "true";
            }
            if as_node.has_attribute("segmentAlignment") {
                adaptation_set.segment_aligned =
                    as_node.get_attribute_value("segmentAlignment") == "true";
            }

            if let Some(base_url_node) =
                as_node.get_first_child_element_by_name("BaseURL", self.get_dash_namespace())
            {
                Self::parse_availability(
                    mpd,
                    base_url_node,
                    &mut adaptation_set.base_url_availability,
                );
                adaptation_set.base_url = Some(base_url_node.text.clone());
            }

            if let Some(role_node) =
                as_node.get_first_child_element_by_name("Role", self.get_dash_namespace())
            {
                if role_node.has_attribute("schemeIdUri") && role_node.has_attribute("value") {
                    let uri = role_node.get_attribute_value("schemeIdUri");
                    if uri == DASH_ROLE_SCHEME_URI {
                        let role_value = role_node.get_attribute_value("value");
                        adaptation_set.description = role_value.to_string();
                        if let Some(parsed_role) = RoleValue::from_dash_str(role_value) {
                            adaptation_set.role = Some(parsed_role);
                        }
                    }
                }
            }

            self.parse_segment_information(
                mpd,
                as_node,
                &mut adaptation_set.segment_info,
                &mut next_id,
            );

            self.parse_representations(mpd, as_node, &mut adaptation_set);

            if !adaptation_set.representations.is_empty() {
                period.adaptation_sets.push(adaptation_set);
            }
        }
    }

    pub fn parse_common_attributes_elements(
        node: &XmlNode,
        common: &mut CommonAttributesElements,
    ) {
        if node.has_attribute("width") {
            common.width = Some(parse_i32_or_zero(node.get_attribute_value("width")));
        }
        if node.has_attribute("height") {
            common.height = Some(parse_i32_or_zero(node.get_attribute_value("height")));
        }
        if node.has_attribute("mimeType") {
            common.mime_type = Some(node.get_attribute_value("mimeType").to_string());
        }
    }

    pub fn parse_representations(
        &self,
        mpd: &mut Mpd,
        adaptation_set_node: &XmlNode,
        adaptation_set: &mut AdaptationSet,
    ) {
        let representations = adaptation_set_node.get_elements_by_tag_name(
            "Representation",
            self.get_dash_namespace(),
            false,
        );
        let mut next_id: u64 = 0;
        let as_has_media_segment = adaptation_set.segment_info.has_media_segment();

        for rep_node in representations {
            let mut rep = Representation::default();

            let base_urls =
                rep_node.get_child_elements_by_tag_name("BaseURL", self.get_dash_namespace());
            if let Some(first_base_url) = base_urls.first() {
                rep.base_url = Some(first_base_url.text.clone());
                Self::parse_availability(mpd, first_base_url, &mut rep.base_url_availability);
            }

            if rep_node.has_attribute("id") {
                rep.id = Some(SegmentId::Str(
                    rep_node.get_attribute_value("id").to_string(),
                ));
            }

            Self::parse_common_attributes_elements(rep_node, &mut rep.common);

            if rep_node.has_attribute("bandwidth") {
                rep.bandwidth = Some(parse_i32_or_zero(rep_node.get_attribute_value("bandwidth")));
            }
            if rep_node.has_attribute("codecs") {
                rep.codecs
                    .push(rep_node.get_attribute_value("codecs").to_string());
            }

            let total =
                self.parse_segment_information(mpd, rep_node, &mut rep.segment_info, &mut next_id);

            // Empty Representation with just BaseURL (e.g. subtitles).
            if total == 0
                && rep
                    .base_url
                    .as_ref()
                    .is_some_and(|url| !url.is_empty())
                && !as_has_media_segment
            {
                rep.segment_info.segment_base = Some(SegmentBase::default());
            }

            adaptation_set.representations.push(rep);
        }
    }

    fn parse_segment_base(
        &self,
        mpd: &mut Mpd,
        segment_base_node: Option<&XmlNode>,
        info: &mut SegmentInformation,
    ) -> usize {
        let Some(segment_base_node) = segment_base_node else {
            return 0;
        };

        let mut base = SegmentBaseFields {
            initialization_segment: None,
            index_segment: None,
            byte_range: None,
            timescale: None,
        };
        self.parse_segment_base_type(segment_base_node, true, &mut base);
        Self::parse_availability(mpd, segment_base_node, &mut info.availability);

        if base.initialization_segment.is_none() {
            if let Some(index) = base.index_segment {
                if index.offset() > 0 {
                    base.initialization_segment = Some(InitSegment {
                        source_url: String::new(),
                        byte_range: Some((0, index.offset() - 1)),
                    });
                }
            }
        }

        info.segment_base = Some(SegmentBase {
            initialization_segment: base.initialization_segment,
            index_segment: base.index_segment,
            byte_range: base.byte_range,
            timescale: base.timescale,
        });

        1
    }

    fn parse_segment_list(
        &self,
        mpd: &mut Mpd,
        seg_list_node: Option<&XmlNode>,
        info: &mut SegmentInformation,
        inherited_start_number: Option<u64>,
    ) -> usize {
        let Some(seg_list_node) = seg_list_node else {
            return 0;
        };

        let segment_nodes = seg_list_node.get_elements_by_tag_name(
            "SegmentURL",
            self.get_dash_namespace(),
            false,
        );

        let mut mult = MultipleSegmentBaseFields {
            base: SegmentBaseFields {
                initialization_segment: None,
                index_segment: None,
                byte_range: None,
                timescale: None,
            },
            duration: None,
            start_number: None,
            timeline: None,
        };
        self.parse_multiple_segment_base_type(seg_list_node, inherited_start_number, &mut mult);
        Self::parse_availability(mpd, seg_list_node, &mut info.availability);

        let mut sequence_number = mult
            .start_number
            .or(inherited_start_number)
            .unwrap_or(u64::MAX);
        if sequence_number == u64::MAX {
            sequence_number = 0;
        }

        let duration = mult.duration.unwrap_or(0);
        let mut nz_start_time = (sequence_number as i64).saturating_mul(duration);
        let mut segments = Vec::with_capacity(segment_nodes.len());

        for segment_url in segment_nodes {
            let media_url = segment_url.get_attribute_value("media").to_string();
            let byte_range = if segment_url.has_attribute("mediaRange") {
                Some(parse_byte_range_atoi(
                    segment_url.get_attribute_value("mediaRange"),
                ))
            } else {
                None
            };

            segments.push(Segment {
                source_url: media_url,
                byte_range,
                start_time: nz_start_time,
                duration,
                sequence_number,
            });
            nz_start_time = nz_start_time.saturating_add(duration);
            sequence_number += 1;
        }

        let total = segments.len();
        info.segment_list = Some(SegmentList {
            initialization_segment: mult.base.initialization_segment,
            index_segment: mult.base.index_segment,
            timescale: mult.base.timescale,
            duration: mult.duration,
            start_number: mult.start_number,
            timeline: mult.timeline,
            segments,
        });

        total
    }

    fn parse_init_segment(init_node: Option<&XmlNode>) -> Option<InitSegment> {
        let init_node = init_node?;
        let source_url = init_node.get_attribute_value("sourceURL").to_string();
        let byte_range = if init_node.has_attribute("range") {
            Some(parse_byte_range_atoi(init_node.get_attribute_value("range")))
        } else {
            None
        };
        Some(InitSegment {
            source_url,
            byte_range,
        })
    }

    fn parse_timeline(
        &self,
        node: Option<&XmlNode>,
        inherited_start_number: Option<u64>,
    ) -> Option<SegmentTimeline> {
        let node = node?;

        let mut number = if node.has_attribute("startNumber") {
            parse_u64_or_zero(node.get_attribute_value("startNumber"))
        } else {
            inherited_start_number.filter(|&n| n != 0).unwrap_or(0)
        };
        if number == u64::MAX {
            number = 1;
        }

        let mut timeline = SegmentTimeline {
            start_number: Some(number),
            elements: Vec::new(),
        };

        let elements = node.get_elements_by_tag_name("S", self.get_dash_namespace(), false);
        for s in elements {
            if !s.has_attribute("d") {
                continue;
            }
            let d = parse_i64_or_zero(s.get_attribute_value("d"));
            let mut r: i64 = 0;
            if s.has_attribute("r") {
                r = parse_i64_or_zero(s.get_attribute_value("r"));
                if r < 0 {
                    r = u32::MAX as i64;
                }
            }
            let t = if s.has_attribute("t") {
                Some(parse_i64_or_zero(s.get_attribute_value("t")))
            } else {
                None
            };

            let r_u64 = r as u64;
            timeline.add_element(number, d, r_u64, t);
            number = number.saturating_add(1 + r_u64);
        }

        Some(timeline)
    }

    pub fn parse_program_information(&self, node: Option<&XmlNode>, mpd: &mut Mpd) {
        let Some(node) = node else {
            return;
        };

        let ns = self.get_dash_namespace();
        let mut info = ProgramInformation::default();

        if let Some(child) = node.get_first_child_element_by_name("Title", ns) {
            info.title = child.text.clone();
        }
        if let Some(child) = node.get_first_child_element_by_name("Source", ns) {
            info.source = child.text.clone();
        }
        if let Some(child) = node.get_first_child_element_by_name("Copyright", ns) {
            info.copyright = child.text.clone();
        }
        if node.has_attribute("moreInformationURL") {
            info.more_information_url = node.get_attribute_value("moreInformationURL").to_string();
        }

        mpd.program_info = Some(info);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_iso_and_utc_time_conversions() {
        assert_eq!(parse_iso_time("PT0H9M56.46S"), 596_460_000);
        assert_eq!(parse_iso_time("P1DT2H"), (86_400 + 7_200) * CLOCK_FREQ);
        assert_eq!(parse_iso_time("invalid"), -1);

        assert_eq!(parse_utc_time("1970-01-01T00:00:10Z"), vlc_tick_from_sec(10));
        assert_eq!(
            parse_utc_time("1970-01-01T01:00:00.500+01:00"),
            500_000
        );
    }

    #[test]
    fn test_profile_resolution_and_directory_path() {
        assert_eq!(
            get_directory_path("https://cdn.example.com/live/stream/manifest.mpd"),
            "https://cdn.example.com/live/stream"
        );

        let root = XmlNode::new("MPD", NS_DASH).with_attr(
            "profiles",
            "urn:unknown:profile, urn:mpeg:dash:profile:isoff-live:2011",
        );
        let parser = IsoffMainParser::new(Some(root), "https://cdn.example.com/a/b.mpd");
        assert_eq!(parser.get_profile().kind, ProfileName::ISOLive);
        assert_eq!(parser.get_dash_namespace(), NS_DASH);
    }

    #[test]
    fn test_parse_full_mpd_with_timeline_role_and_segments() {
        let timeline = XmlNode::new("SegmentTimeline", NS_DASH)
            .with_child(
                XmlNode::new("S", NS_DASH)
                    .with_attr("t", "1000")
                    .with_attr("d", "2000")
                    .with_attr("r", "2"),
            )
            .with_child(XmlNode::new("S", NS_DASH).with_attr("d", "1500"));

        let seg_template = XmlNode::new("SegmentTemplate", NS_DASH)
            .with_attr("timescale", "1000")
            .with_attr("media", "seg_$Number$.m4s")
            .with_attr("initialization", "init.mp4")
            .with_attr("startNumber", "5")
            .with_attr("availabilityTimeComplete", "false")
            .with_child(timeline);

        let rep = XmlNode::new("Representation", NS_DASH)
            .with_attr("id", "v720")
            .with_attr("bandwidth", "2500000")
            .with_attr("codecs", "avc1.4d401f")
            .with_attr("width", "1280")
            .with_attr("height", "720")
            .with_child(seg_template);

        let role = XmlNode::new("Role", NS_DASH)
            .with_attr("schemeIdUri", DASH_ROLE_SCHEME_URI)
            .with_attr("value", "main");

        let adaptation_set = XmlNode::new("AdaptationSet", NS_DASH)
            .with_attr("lang", "en")
            .with_attr("mimeType", "video/mp4")
            .with_attr("segmentAlignment", "true")
            .with_child(role)
            .with_child(rep);

        let period = XmlNode::new("Period", NS_DASH)
            .with_attr("start", "PT0S")
            .with_attr("duration", "PT30S")
            .with_child(adaptation_set);

        let prog_info = XmlNode::new("ProgramInformation", NS_DASH)
            .with_attr("moreInformationURL", "https://example.org/info")
            .with_child(XmlNode::new("Title", NS_DASH).with_text("Test Stream"));

        let root = XmlNode::new("MPD", NS_DASH)
            .with_attr("profiles", "urn:mpeg:dash:profile:isoff-live:2011")
            .with_attr("type", "dynamic")
            .with_attr("mediaPresentationDuration", "PT30S")
            .with_attr("minimumUpdatePeriod", "PT2S")
            .with_child(XmlNode::new("BaseURL", NS_DASH).with_text("https://cdn.example.com/"))
            .with_child(prog_info)
            .with_child(period);

        let parser = IsoffMainParser::new(Some(root), "https://origin.example.com/dash/main.mpd");
        let mpd = parser.parse().expect("valid MPD should parse");

        assert_eq!(mpd.profile.kind, ProfileName::ISOLive);
        assert!(mpd.needs_updates);
        assert!(mpd.low_latency);
        assert_eq!(mpd.duration, vlc_tick_from_sec(30));
        assert_eq!(mpd.min_update_period, vlc_tick_from_sec(2));
        assert_eq!(mpd.playlist_url, "https://origin.example.com/dash/");
        assert_eq!(
            mpd.program_info.as_ref().map(|p| p.title.as_str()),
            Some("Test Stream")
        );
        assert_eq!(mpd.periods.len(), 1);

        let as0 = &mpd.periods[0].adaptation_sets[0];
        assert_eq!(as0.role, Some(RoleValue::Main));
        assert!(as0.segment_aligned);
        let rep0 = &as0.representations[0];
        assert_eq!(rep0.bandwidth, Some(2_500_000));
        let tmpl = rep0.segment_info.segment_template.as_ref().unwrap();
        assert_eq!(tmpl.media_url, "seg_$Number$.m4s");
        assert_eq!(
            tmpl.initialization_segment
                .as_ref()
                .map(|i| i.source_url.as_str()),
            Some("init.mp4")
        );
        let tl = tmpl.timeline.as_ref().unwrap();
        assert_eq!(tl.elements.len(), 2);
        assert_eq!(tl.elements[0].number, 5);
        assert_eq!(tl.elements[1].number, 8);
    }

    #[test]
    fn test_segment_base_index_synthesizes_init_and_subtitle_fallback() {
        let seg_base = XmlNode::new("SegmentBase", NS_DASH)
            .with_attr("indexRange", "100-299")
            .with_attr("timescale", "90000");
        let rep_indexed = XmlNode::new("Representation", NS_DASH)
            .with_attr("id", "v1")
            .with_child(seg_base);

        let rep_sub = XmlNode::new("Representation", NS_DASH)
            .with_attr("id", "sub1")
            .with_child(XmlNode::new("BaseURL", NS_DASH).with_text("subs.vtt"));

        let empty_as = XmlNode::new("AdaptationSet", NS_DASH);
        let valid_as = XmlNode::new("AdaptationSet", NS_DASH)
            .with_child(rep_indexed)
            .with_child(rep_sub);

        let period = XmlNode::new("Period", NS_DASH)
            .with_child(empty_as)
            .with_child(valid_as);

        let root = XmlNode::new("MPD", NS_DASH).with_child(period);
        let parser = IsoffMainParser::new(Some(root), "https://example.com/mpd");
        let mpd = parser.parse().expect("MPD should parse");

        // Empty AdaptationSet without representations is dropped.
        assert_eq!(mpd.periods[0].adaptation_sets.len(), 1);
        let reps = &mpd.periods[0].adaptation_sets[0].representations;
        assert_eq!(reps.len(), 2);

        let base0 = reps[0].segment_info.segment_base.as_ref().unwrap();
        assert_eq!(base0.byte_range, Some((300, 0)));
        assert_eq!(
            base0
                .initialization_segment
                .as_ref()
                .and_then(|i| i.byte_range),
            Some((0, 99))
        );

        // Subtitle representation with BaseURL only receives a default SegmentBase.
        assert!(reps[1].segment_info.segment_base.is_some());
    }
}
