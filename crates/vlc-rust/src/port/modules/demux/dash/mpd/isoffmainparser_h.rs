//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/IsoffMainParser.h`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/dash/mpd/IsoffMainParser.h` (with companion parsing
//!   semantics from `modules/demux/dash/mpd/IsoffMainParser.cpp` and `Profile.cpp`)
//! - Copyright (C) 2010 - 2012 Klagenfurt University
//! - Authors: Christopher Mueller <christopher.mueller@itec.uni-klu.ac.at>,
//!   Christian Timmerer <christian.timmerer@itec.uni-klu.ac.at>
//! - License: LGPL-2.1-or-later (GNU Lesser General Public License v2.1 or later)

use crate::prelude::*;

/// Canonical MPEG-DASH 2011 MPD XML namespace (`dash::mpd::NS_DASH`).
pub const NS_DASH: &str = "urn:mpeg:dash:schema:mpd:2011";

/// MPEG-DASH 2011 Role scheme URN.
pub const NS_DASH_ROLE_2011: &str = "urn:mpeg:dash:role:2011";

/// Opaque VLC object descriptor mirroring `vlc_object_t *`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcObjectHandle {
    pub name: String,
}

/// Opaque VLC stream descriptor mirroring `stream_t *`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StreamHandle {
    pub url: String,
}

/// MPEG-DASH profile classification (`dash::mpd::Profile::Name`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProfileName {
    #[default]
    Unknown,
    Full,
    IsoOnDemand,
    IsoMain,
    IsoLive,
    Mpeg2TsMain,
    Mpeg2TsSimple,
}

/// MPEG-DASH MPD profile URN wrapper (`dash::mpd::Profile`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Profile {
    pub kind: ProfileName,
}

impl Profile {
    const URN_MAP: [(ProfileName, &'static str); 8] = [
        (ProfileName::Full, "urn:mpeg:dash:profile:full:2011"),
        (
            ProfileName::IsoOnDemand,
            "urn:mpeg:dash:profile:isoff-on-demand:2011",
        ),
        (
            ProfileName::IsoOnDemand,
            "urn:mpeg:mpegB:profile:dash:isoff-basic-on-demand:cm",
        ),
        (
            ProfileName::IsoOnDemand,
            "urn:mpeg:dash:profile:isoff-ondemand:2011",
        ),
        (ProfileName::IsoMain, "urn:mpeg:dash:profile:isoff-main:2011"),
        (ProfileName::IsoLive, "urn:mpeg:dash:profile:isoff-live:2011"),
        (
            ProfileName::Mpeg2TsMain,
            "urn:mpeg:dash:profile:mp2t-main:2011",
        ),
        (
            ProfileName::Mpeg2TsSimple,
            "urn:mpeg:dash:profile:mp2t-simple:2011",
        ),
    ];

    pub const fn new(kind: ProfileName) -> Self {
        Self { kind }
    }

    pub fn from_urn(urn: &str) -> Self {
        let kind = Self::URN_MAP
            .iter()
            .find_map(|&(name, candidate)| if candidate == urn { Some(name) } else { None })
            .unwrap_or(ProfileName::Unknown);
        Self { kind }
    }

    pub fn as_urn(self) -> &'static str {
        Self::URN_MAP
            .iter()
            .find_map(|&(name, urn)| if name == self.kind { Some(urn) } else { None })
            .unwrap_or("")
    }
}

/// Minimal XML DOM attribute (`adaptive::xml::Node` attribute pair).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XmlAttribute {
    pub name: String,
    pub value: String,
}

/// Minimal XML DOM node (`adaptive::xml::Node`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XmlNode {
    pub name: String,
    pub namespace: String,
    pub text: String,
    pub attributes: Vec<XmlAttribute>,
    pub children: Vec<XmlNode>,
}

impl XmlNode {
    pub fn new(name: impl Into<String>, namespace: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            namespace: namespace.into(),
            text: String::new(),
            attributes: Vec::new(),
            children: Vec::new(),
        }
    }

    pub fn with_attr(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.push(XmlAttribute {
            name: name.into(),
            value: value.into(),
        });
        self
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    pub fn with_child(mut self, child: XmlNode) -> Self {
        self.children.push(child);
        self
    }

    pub fn has_attribute(&self, name: &str) -> bool {
        self.attributes.iter().any(|a| a.name == name)
    }

    pub fn get_attribute_value(&self, name: &str) -> &str {
        self.attributes
            .iter()
            .find(|a| a.name == name)
            .map(|a| a.value.as_str())
            .unwrap_or("")
    }

    pub fn matches(&self, name: &str, namespace: &str) -> bool {
        self.name == name && self.namespace == namespace
    }

    pub fn first_child_by_name(&self, name: &str, namespace: &str) -> Option<&XmlNode> {
        self.children.iter().find(|c| c.matches(name, namespace))
    }

    pub fn child_elements_by_tag_name(&self, name: &str, namespace: &str) -> Vec<&XmlNode> {
        self.children
            .iter()
            .filter(|c| c.matches(name, namespace))
            .collect()
    }
}

/// Byte range (`start..=end`) for DASH segments.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct ByteRange {
    pub start: usize,
    pub end: usize,
}

/// DASH initialization or index segment descriptor (`InitSegment` / `IndexSegment`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SegmentRef {
    pub source_url: String,
    pub byte_range: Option<ByteRange>,
}

/// Media segment entry inside a `SegmentList` (`adaptive::playlist::Segment`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MediaSegment {
    pub source_url: String,
    pub byte_range: Option<ByteRange>,
    pub start_time: i64,
    pub duration: i64,
    pub sequence_number: u64,
}

/// SegmentTimeline `<S>` entry (`SegmentTimeline::Element`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct TimelineElement {
    pub number: u64,
    pub duration: i64,
    pub repeat: i64,
    pub time: Option<i64>,
}

/// Container for `<SegmentTimeline>` elements.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SegmentTimeline {
    pub elements: Vec<TimelineElement>,
}

/// Common fields shared by `SegmentBase`, `SegmentList`, and `SegmentTemplate`
/// (`AbstractSegmentBaseType`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SegmentBaseType {
    pub initialization_segment: Option<SegmentRef>,
    pub index_segment: Option<SegmentRef>,
    pub timescale: Option<u64>,
    pub byte_range: Option<ByteRange>,
}

/// Common fields shared by `SegmentList` and `SegmentTemplate`
/// (`AbstractMultipleSegmentBaseType`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MultipleSegmentBaseType {
    pub base: SegmentBaseType,
    pub duration: Option<i64>,
    pub start_number: Option<u64>,
    pub timeline: Option<SegmentTimeline>,
}

/// Parsed `<SegmentBase>` element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SegmentBase {
    pub base: SegmentBaseType,
    pub source_url: String,
}

/// Parsed `<SegmentList>` element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SegmentList {
    pub multi: MultipleSegmentBaseType,
    pub segments: Vec<MediaSegment>,
}

/// Parsed `<SegmentTemplate>` element.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SegmentTemplate {
    pub multi: MultipleSegmentBaseType,
    pub media_url: String,
    pub initialization_url: Option<String>,
}

/// Segment metadata attached to `BasePeriod`, `AdaptationSet`, and `Representation`
/// (`adaptive::playlist::SegmentInformation`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SegmentInformation {
    pub id: String,
    pub timescale: Option<u64>,
    pub availability_time_offset: Option<VlcTick>,
    pub availability_time_complete: Option<bool>,
    pub segment_base: Option<SegmentBase>,
    pub segment_list: Option<SegmentList>,
    pub segment_template: Option<SegmentTemplate>,
}

impl SegmentInformation {
    pub fn inherit_start_number(&self) -> u64 {
        self.segment_list
            .as_ref()
            .and_then(|l| l.multi.start_number)
            .or_else(|| {
                self.segment_template
                    .as_ref()
                    .and_then(|t| t.multi.start_number)
            })
            .unwrap_or(1)
    }
}

/// Common media attributes (`adaptive::playlist::CommonAttributesElements`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommonAttributesElements {
    pub width: i32,
    pub height: i32,
    pub mime_type: String,
}

/// Standardized DASH role values (`adaptive::playlist::Role::Value`).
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

/// Parsed `<Representation>` element (`dash::mpd::Representation`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Representation {
    pub id: String,
    pub base_url: Option<String>,
    pub bandwidth: i32,
    pub codecs: Vec<String>,
    pub common: CommonAttributesElements,
    pub segment_info: SegmentInformation,
}

/// Parsed `<AdaptationSet>` element (`dash::mpd::AdaptationSet`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdaptationSet {
    pub lang: String,
    pub description: String,
    pub role: Option<RoleValue>,
    pub bitstream_switching: bool,
    pub segment_aligned: bool,
    pub base_url: Option<String>,
    pub common: CommonAttributesElements,
    pub segment_info: SegmentInformation,
    pub representations: Vec<Representation>,
}

/// Parsed `<Period>` element (`adaptive::playlist::BasePeriod`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasePeriod {
    pub start_time: VlcTick,
    pub duration: VlcTick,
    pub base_url: Option<String>,
    pub segment_info: SegmentInformation,
    pub adaptation_sets: Vec<AdaptationSet>,
}

impl Default for BasePeriod {
    fn default() -> Self {
        Self {
            start_time: VLC_TICK_INVALID,
            duration: VLC_TICK_INVALID,
            base_url: None,
            segment_info: SegmentInformation::default(),
            adaptation_sets: Vec::new(),
        }
    }
}

/// Parsed `<ProgramInformation>` element (`dash::mpd::ProgramInformation`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProgramInformation {
    pub title: String,
    pub source: String,
    pub copyright: String,
    pub more_information_url: String,
}

/// Parsed root `<MPD>` playlist (`dash::mpd::MPD`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mpd {
    pub profile: Profile,
    pub mpd_type: String,
    pub playlist_url: String,
    pub base_urls: Vec<String>,
    pub duration: VlcTick,
    pub min_buffering: VlcTick,
    pub min_update_period: VlcTick,
    pub max_segment_duration: VlcTick,
    pub availability_start_time: VlcTick,
    pub availability_end_time: VlcTick,
    pub time_shift_buffer_depth: VlcTick,
    pub suggested_presentation_delay: VlcTick,
    pub needs_updates: bool,
    pub low_latency: bool,
    pub default_start_number: u64,
    pub program_info: Option<ProgramInformation>,
    pub periods: Vec<BasePeriod>,
}

impl Default for Mpd {
    fn default() -> Self {
        Self {
            profile: Profile::default(),
            mpd_type: String::new(),
            playlist_url: String::new(),
            base_urls: Vec::new(),
            duration: VLC_TICK_INVALID,
            min_buffering: VLC_TICK_INVALID,
            min_update_period: VLC_TICK_INVALID,
            max_segment_duration: VLC_TICK_INVALID,
            availability_start_time: VLC_TICK_INVALID,
            availability_end_time: VLC_TICK_INVALID,
            time_shift_buffer_depth: VLC_TICK_INVALID,
            suggested_presentation_delay: VLC_TICK_INVALID,
            needs_updates: false,
            low_latency: false,
            default_start_number: 1,
            program_info: None,
            periods: Vec::new(),
        }
    }
}

/// Pure-Rust port of `dash::mpd::IsoffMainParser`.
///
/// Parses an MPEG-DASH ISO Base Media File Format (ISOBMFF) MPD DOM tree into
/// an [`Mpd`] playlist model with periods, adaptation sets, representations,
/// segment bases/lists/templates, timelines, and program metadata.
#[derive(Debug, Clone, Default)]
pub struct IsoffMainParser {
    root: Option<XmlNode>,
    p_object: Option<VlcObjectHandle>,
    p_stream: Option<StreamHandle>,
    playlist_url: String,
}

impl IsoffMainParser {
    /// Constructs a new `IsoffMainParser` (`IsoffMainParser::IsoffMainParser`).
    pub fn new(
        root: Option<XmlNode>,
        p_object: Option<VlcObjectHandle>,
        p_stream: Option<StreamHandle>,
        playlist_url: impl Into<String>,
    ) -> Self {
        Self {
            root,
            p_object,
            p_stream,
            playlist_url: playlist_url.into(),
        }
    }

    /// Returns the attached VLC object handle metadata.
    pub fn object_handle(&self) -> Option<&VlcObjectHandle> {
        self.p_object.as_ref()
    }

    /// Returns the attached VLC stream handle metadata.
    pub fn stream_handle(&self) -> Option<&StreamHandle> {
        self.p_stream.as_ref()
    }

    /// Parses the root MPD DOM tree into an [`Mpd`] (`IsoffMainParser::parse`).
    pub fn parse(&self) -> Option<Mpd> {
        let root = self.root.as_ref()?;
        let mut mpd = Mpd {
            profile: self.get_profile(),
            ..Mpd::default()
        };

        self.parse_mpd_attributes(&mut mpd, root);
        if let Some(prog_node) = root.first_child_by_name("ProgramInformation", self.get_dash_namespace()) {
            self.parse_program_information(prog_node, &mut mpd);
        }
        self.parse_mpd_base_url(&mut mpd, root);
        self.parse_periods(&mut mpd, root);
        mpd.default_start_number = 1;
        Some(mpd)
    }

    /// Validating wrapper around [`Self::parse`] returning a [`VlcResult`].
    pub fn parse_checked(&self) -> VlcResult<Mpd> {
        self.parse()
            .ok_or_else(|| VlcError::InvalidArg("missing MPD root XML node".to_string()))
    }

    /// Resolves the MPD profile from `profiles` / `profile` attributes (`getProfile`).
    pub fn get_profile(&self) -> Profile {
        let Some(root) = self.root.as_ref() else {
            return Profile::new(ProfileName::Unknown);
        };

        let mut urn = root.get_attribute_value("profiles");
        if urn.is_empty() {
            urn = root.get_attribute_value("profile");
        }

        for part in urn.split(',') {
            let candidate = Profile::from_urn(part.trim());
            if candidate.kind != ProfileName::Unknown {
                return candidate;
            }
        }
        Profile::new(ProfileName::Unknown)
    }

    /// Returns the XML namespace of the MPD root node, or [`NS_DASH`] if absent
    /// (`getDASHNamespace`).
    pub fn get_dash_namespace(&self) -> &str {
        self.root
            .as_ref()
            .map(|r| r.namespace.as_str())
            .filter(|ns| !ns.is_empty())
            .unwrap_or(NS_DASH)
    }

    fn parse_mpd_base_url(&self, mpd: &mut Mpd, root: &XmlNode) {
        for base_url in root.child_elements_by_tag_name("BaseURL", self.get_dash_namespace()) {
            if !base_url.text.is_empty() {
                mpd.base_urls.push(base_url.text.clone());
            }
        }
        let mut dir = directory_path(&self.playlist_url);
        dir.push('/');
        mpd.playlist_url = dir;
    }

    fn parse_mpd_attributes(&self, mpd: &mut Mpd, node: &XmlNode) {
        mpd.needs_updates = false;
        for attr in &node.attributes {
            match attr.name.as_str() {
                "mediaPresentationDuration" => mpd.duration = parse_iso_duration(&attr.value),
                "minBufferTime" => mpd.min_buffering = parse_iso_duration(&attr.value),
                "minimumUpdatePeriod" => {
                    mpd.needs_updates = true;
                    let min_update = parse_iso_duration(&attr.value);
                    if min_update > 0 {
                        mpd.min_update_period = min_update;
                    }
                }
                "maxSegmentDuration" => {
                    mpd.max_segment_duration = parse_iso_duration(&attr.value)
                }
                "type" => mpd.mpd_type = attr.value.clone(),
                "availabilityStartTime" => {
                    mpd.availability_start_time = parse_utc_time(&attr.value)
                }
                "availabilityEndTime" => mpd.availability_end_time = parse_utc_time(&attr.value),
                "timeShiftBufferDepth" => {
                    mpd.time_shift_buffer_depth = parse_iso_duration(&attr.value)
                }
                "suggestedPresentationDelay" => {
                    mpd.suggested_presentation_delay = parse_iso_duration(&attr.value)
                }
                _ => {}
            }
        }
    }

    fn parse_periods(&self, mpd: &mut Mpd, root: &XmlNode) {
        let mut next_id = 0_u64;
        for period_node in root.child_elements_by_tag_name("Period", self.get_dash_namespace()) {
            let mut period = BasePeriod::default();
            self.parse_segment_information(mpd, period_node, &mut period.segment_info, &mut next_id);

            if period_node.has_attribute("start") {
                period.start_time = parse_iso_duration(period_node.get_attribute_value("start"));
            }
            if period_node.has_attribute("duration") {
                period.duration = parse_iso_duration(period_node.get_attribute_value("duration"));
            }

            let base_urls =
                period_node.child_elements_by_tag_name("BaseURL", self.get_dash_namespace());
            if let Some(first) = base_urls.first() {
                period.base_url = Some(first.text.clone());
                parse_availability(mpd, first, &mut period.segment_info);
            }

            self.parse_adaptation_sets(mpd, period_node, &mut period);
            mpd.periods.push(period);
        }
    }

    fn parse_adaptation_sets(&self, mpd: &mut Mpd, period_node: &XmlNode, period: &mut BasePeriod) {
        let ns = self.get_dash_namespace();
        let mut next_id = 0_u64;

        for set_node in period_node.child_elements_by_tag_name("AdaptationSet", ns) {
            let mut adaptation_set = AdaptationSet::default();
            self.parse_common_attributes_elements(set_node, &mut adaptation_set.common);

            if set_node.has_attribute("lang") {
                adaptation_set.lang = set_node.get_attribute_value("lang").to_string();
            }
            if set_node.has_attribute("bitstreamSwitching") {
                adaptation_set.bitstream_switching =
                    set_node.get_attribute_value("bitstreamSwitching") == "true";
            }
            if set_node.has_attribute("segmentAlignment") {
                adaptation_set.segment_aligned =
                    set_node.get_attribute_value("segmentAlignment") == "true";
            }

            if let Some(base_url) = set_node.first_child_by_name("BaseURL", ns) {
                parse_availability(mpd, base_url, &mut adaptation_set.segment_info);
                adaptation_set.base_url = Some(base_url.text.clone());
            }

            if let Some(role) = set_node.first_child_by_name("Role", ns) {
                if role.has_attribute("schemeIdUri")
                    && role.has_attribute("value")
                    && role.get_attribute_value("schemeIdUri") == NS_DASH_ROLE_2011
                {
                    let role_value = role.get_attribute_value("value");
                    adaptation_set.description = role_value.to_string();
                    adaptation_set.role = match role_value {
                        "main" => Some(RoleValue::Main),
                        "alternate" => Some(RoleValue::Alternate),
                        "supplementary" => Some(RoleValue::Supplementary),
                        "commentary" => Some(RoleValue::Commentary),
                        "dub" => Some(RoleValue::Dub),
                        "caption" => Some(RoleValue::Caption),
                        "subtitle" => Some(RoleValue::Subtitle),
                        _ => None,
                    };
                }
            }

            self.parse_segment_information(mpd, set_node, &mut adaptation_set.segment_info, &mut next_id);
            self.parse_representations(mpd, set_node, &mut adaptation_set);

            if !adaptation_set.representations.is_empty() {
                period.adaptation_sets.push(adaptation_set);
            }
        }
    }

    fn parse_representations(
        &self,
        mpd: &mut Mpd,
        adaptation_set_node: &XmlNode,
        adaptation_set: &mut AdaptationSet,
    ) {
        let ns = self.get_dash_namespace();
        let mut next_id = 0_u64;

        for rep_node in adaptation_set_node.child_elements_by_tag_name("Representation", ns) {
            let mut rep = Representation::default();

            let base_urls = rep_node.child_elements_by_tag_name("BaseURL", ns);
            if let Some(first) = base_urls.first() {
                rep.base_url = Some(first.text.clone());
                parse_availability(mpd, first, &mut rep.segment_info);
            }

            if rep_node.has_attribute("id") {
                rep.id = rep_node.get_attribute_value("id").to_string();
            }

            self.parse_common_attributes_elements(rep_node, &mut rep.common);

            if rep_node.has_attribute("bandwidth") {
                rep.bandwidth = rep_node
                    .get_attribute_value("bandwidth")
                    .trim()
                    .parse::<i32>()
                    .unwrap_or(0);
            }
            if rep_node.has_attribute("codecs") {
                rep.codecs.push(rep_node.get_attribute_value("codecs").to_string());
            }

            let total = self.parse_segment_information(mpd, rep_node, &mut rep.segment_info, &mut next_id);
            if total == 0
                && rep.base_url.as_ref().is_some_and(|u| !u.is_empty())
                && adaptation_set
                    .segment_info
                    .segment_list
                    .as_ref()
                    .is_none_or(|l| l.segments.is_empty())
            {
                rep.segment_info.segment_base = Some(SegmentBase::default());
            }

            adaptation_set.representations.push(rep);
        }
    }

    fn parse_common_attributes_elements(
        &self,
        node: &XmlNode,
        common: &mut CommonAttributesElements,
    ) {
        if node.has_attribute("width") {
            common.width = node
                .get_attribute_value("width")
                .trim()
                .parse::<i32>()
                .unwrap_or(0);
        }
        if node.has_attribute("height") {
            common.height = node
                .get_attribute_value("height")
                .trim()
                .parse::<i32>()
                .unwrap_or(0);
        }
        if node.has_attribute("mimeType") {
            common.mime_type = node.get_attribute_value("mimeType").to_string();
        }
    }

    fn parse_segment_information(
        &self,
        mpd: &mut Mpd,
        node: &XmlNode,
        info: &mut SegmentInformation,
        next_id: &mut u64,
    ) -> usize {
        let ns = self.get_dash_namespace();
        let mut total = 0_usize;

        if let Some(seg_base) = node.first_child_by_name("SegmentBase", ns) {
            total += self.parse_segment_base(mpd, seg_base, info);
        }
        if let Some(seg_list) = node.first_child_by_name("SegmentList", ns) {
            total += self.parse_segment_list(mpd, seg_list, info);
        }
        if let Some(seg_tmpl) = node.first_child_by_name("SegmentTemplate", ns) {
            total += self.parse_segment_template(mpd, seg_tmpl, info);
        }
        if node.has_attribute("timescale") {
            info.timescale = node
                .get_attribute_value("timescale")
                .trim()
                .parse::<u64>()
                .ok();
        }

        parse_availability(mpd, node, info);

        if node.has_attribute("id") {
            info.id = node.get_attribute_value("id").to_string();
        } else {
            info.id = next_id.to_string();
            *next_id = next_id.saturating_add(1);
        }

        total
    }

    fn parse_segment_base_type(
        &self,
        _mpd: &Mpd,
        node: &XmlNode,
        base: &mut SegmentBaseType,
        _parent: &SegmentInformation,
    ) {
        if let Some(init_node) = node.first_child_by_name("Initialization", self.get_dash_namespace()) {
            base.initialization_segment = self.parse_init_segment(init_node);
        }

        if node.has_attribute("indexRange") {
            if let Some(range) = parse_byte_range(node.get_attribute_value("indexRange")) {
                base.index_segment = Some(SegmentRef {
                    source_url: String::new(),
                    byte_range: Some(range),
                });
                base.byte_range = Some(ByteRange {
                    start: range.end.saturating_add(1),
                    end: 0,
                });
            }
        }

        if node.has_attribute("timescale") {
            base.timescale = node
                .get_attribute_value("timescale")
                .trim()
                .parse::<u64>()
                .ok();
        }
    }

    fn parse_multiple_segment_base_type(
        &self,
        mpd: &Mpd,
        node: &XmlNode,
        multi: &mut MultipleSegmentBaseType,
        parent: &SegmentInformation,
    ) {
        self.parse_segment_base_type(mpd, node, &mut multi.base, parent);

        if node.has_attribute("duration") {
            multi.duration = node
                .get_attribute_value("duration")
                .trim()
                .parse::<i64>()
                .ok();
        }
        if node.has_attribute("startNumber") {
            multi.start_number = node
                .get_attribute_value("startNumber")
                .trim()
                .parse::<u64>()
                .ok();
        }
        if let Some(tl_node) =
            node.first_child_by_name("SegmentTimeline", self.get_dash_namespace())
        {
            self.parse_timeline(tl_node, multi);
        }
    }

    fn parse_segment_base(
        &self,
        mpd: &mut Mpd,
        segment_base_node: &XmlNode,
        info: &mut SegmentInformation,
    ) -> usize {
        let mut base = SegmentBase::default();
        self.parse_segment_base_type(mpd, segment_base_node, &mut base.base, info);
        parse_availability(mpd, segment_base_node, info);

        if base.base.initialization_segment.is_none() {
            if let Some(index) = &base.base.index_segment {
                if let Some(index_range) = index.byte_range {
                    if index_range.start > 0 {
                        base.base.initialization_segment = Some(SegmentRef {
                            source_url: base.source_url.clone(),
                            byte_range: Some(ByteRange {
                                start: 0,
                                end: index_range.start - 1,
                            }),
                        });
                    }
                }
            }
        }

        info.segment_base = Some(base);
        1
    }

    fn parse_segment_list(
        &self,
        mpd: &mut Mpd,
        seg_list_node: &XmlNode,
        info: &mut SegmentInformation,
    ) -> usize {
        let mut list = SegmentList::default();
        self.parse_multiple_segment_base_type(mpd, seg_list_node, &mut list.multi, info);
        parse_availability(mpd, seg_list_node, info);

        let mut sequence_number = list
            .multi
            .start_number
            .unwrap_or_else(|| info.inherit_start_number());
        let duration = list.multi.duration.unwrap_or(0);
        let mut nz_start_time = (sequence_number as i64).saturating_mul(duration);

        for seg_node in
            seg_list_node.child_elements_by_tag_name("SegmentURL", self.get_dash_namespace())
        {
            let media_url = seg_node.get_attribute_value("media").to_string();
            let byte_range = if seg_node.has_attribute("mediaRange") {
                parse_byte_range(seg_node.get_attribute_value("mediaRange"))
            } else {
                None
            };

            list.segments.push(MediaSegment {
                source_url: media_url,
                byte_range,
                start_time: nz_start_time,
                duration,
                sequence_number,
            });

            nz_start_time = nz_start_time.saturating_add(duration);
            sequence_number = sequence_number.saturating_add(1);
        }

        let total = list.segments.len();
        info.segment_list = Some(list);
        total
    }

    fn parse_segment_template(
        &self,
        mpd: &mut Mpd,
        template_node: &XmlNode,
        info: &mut SegmentInformation,
    ) -> usize {
        let media_url = template_node.get_attribute_value("media").to_string();
        let mut template = SegmentTemplate {
            multi: MultipleSegmentBaseType::default(),
            media_url: media_url.clone(),
            initialization_url: None,
        };

        self.parse_multiple_segment_base_type(mpd, template_node, &mut template.multi, info);
        parse_availability(mpd, template_node, info);

        if template_node.has_attribute("initialization") {
            let init_url = template_node.get_attribute_value("initialization");
            if !init_url.is_empty() {
                template.initialization_url = Some(init_url.to_string());
                template.multi.base.initialization_segment = Some(SegmentRef {
                    source_url: init_url.to_string(),
                    byte_range: None,
                });
            }
        }

        info.segment_template = Some(template);
        usize::from(media_url.is_empty())
    }

    fn parse_init_segment(&self, init_node: &XmlNode) -> Option<SegmentRef> {
        let byte_range = if init_node.has_attribute("range") {
            parse_byte_range(init_node.get_attribute_value("range"))
        } else {
            None
        };

        Some(SegmentRef {
            source_url: init_node.get_attribute_value("sourceURL").to_string(),
            byte_range,
        })
    }

    fn parse_timeline(&self, node: &XmlNode, multi: &mut MultipleSegmentBaseType) {
        let mut number = if node.has_attribute("startNumber") {
            node.get_attribute_value("startNumber")
                .trim()
                .parse::<u64>()
                .unwrap_or(1)
        } else {
            multi.start_number.unwrap_or(1)
        };

        let mut timeline = SegmentTimeline::default();
        for s in node.child_elements_by_tag_name("S", self.get_dash_namespace()) {
            if !s.has_attribute("d") {
                continue;
            }
            let Ok(d) = s.get_attribute_value("d").trim().parse::<i64>() else {
                continue;
            };
            let mut r = 0_i64;
            if s.has_attribute("r") {
                r = s.get_attribute_value("r")
                    .trim()
                    .parse::<i64>()
                    .unwrap_or(0);
                if r < 0 {
                    r = u32::MAX as i64;
                }
            }
            let t = if s.has_attribute("t") {
                s.get_attribute_value("t").trim().parse::<i64>().ok()
            } else {
                None
            };

            timeline.elements.push(TimelineElement {
                number,
                duration: d,
                repeat: r,
                time: t,
            });

            number = number.saturating_add(1_u64.saturating_add(r.max(0) as u64));
        }

        multi.timeline = Some(timeline);
    }

    fn parse_program_information(&self, node: &XmlNode, mpd: &mut Mpd) {
        let ns = self.get_dash_namespace();
        let mut info = ProgramInformation::default();

        if let Some(child) = node.first_child_by_name("Title", ns) {
            info.title = child.text.clone();
        }
        if let Some(child) = node.first_child_by_name("Source", ns) {
            info.source = child.text.clone();
        }
        if let Some(child) = node.first_child_by_name("Copyright", ns) {
            info.copyright = child.text.clone();
        }
        if node.has_attribute("moreInformationURL") {
            info.more_information_url = node.get_attribute_value("moreInformationURL").to_string();
        }

        mpd.program_info = Some(info);
    }
}

fn parse_availability(mpd: &mut Mpd, node: &XmlNode, info: &mut SegmentInformation) {
    if node.has_attribute("availabilityTimeOffset") {
        if let Ok(val) = node
            .get_attribute_value("availabilityTimeOffset")
            .trim()
            .parse::<f64>()
        {
            info.availability_time_offset = Some((val * CLOCK_FREQ as f64) as VlcTick);
        }
    }
    if node.has_attribute("availabilityTimeComplete") {
        let incomplete = node.get_attribute_value("availabilityTimeComplete") == "false";
        info.availability_time_complete = Some(!incomplete);
        if incomplete {
            mpd.low_latency = true;
        }
    }
}

fn parse_byte_range(spec: &str) -> Option<ByteRange> {
    let (start_str, end_str) = spec.trim().split_once('-')?;
    let start = start_str.trim().parse::<usize>().ok()?;
    let end = end_str.trim().parse::<usize>().ok()?;
    Some(ByteRange { start, end })
}

fn directory_path(url: &str) -> String {
    match url.rfind('/') {
        Some(idx) => url[..idx].to_string(),
        None => String::new(),
    }
}

/// Parses an ISO-8601 duration string (e.g. `"PT1H2M3.5S"`, `"PT10S"`) into [`VlcTick`].
pub fn parse_iso_duration(input: &str) -> VlcTick {
    let s = input.trim();
    let Some(rest) = s.strip_prefix('P') else {
        return VLC_TICK_INVALID;
    };

    let (date_part, time_part) = match rest.split_once('T') {
        Some((d, t)) => (d, t),
        None => (rest, ""),
    };

    let mut total_sec = 0.0_f64;
    for (num, unit) in split_iso_components(date_part) {
        total_sec += match unit {
            'Y' => num * 365.0 * 86_400.0,
            'M' => num * 30.0 * 86_400.0,
            'W' => num * 7.0 * 86_400.0,
            'D' => num * 86_400.0,
            _ => 0.0,
        };
    }
    for (num, unit) in split_iso_components(time_part) {
        total_sec += match unit {
            'H' => num * 3_600.0,
            'M' => num * 60.0,
            'S' => num,
            _ => 0.0,
        };
    }

    if total_sec <= 0.0 {
        return VLC_TICK_INVALID;
    }
    let whole = total_sec.trunc() as i64;
    let frac = ((total_sec.fract()) * CLOCK_FREQ as f64).round() as i64;
    vlc_tick_from_sec(whole).saturating_add(frac)
}

fn split_iso_components(part: &str) -> Vec<(f64, char)> {
    let mut out = Vec::new();
    let mut start = 0;
    for (idx, ch) in part.char_indices() {
        if ch.is_ascii_alphabetic() {
            if let Ok(val) = part[start..idx].parse::<f64>() {
                out.push((val, ch));
            }
            start = idx + ch.len_utf8();
        }
    }
    out
}

/// Parses an ISO-8601 UTC timestamp (e.g. `"2024-01-02T03:04:05Z"`) into [`VlcTick`].
pub fn parse_utc_time(input: &str) -> VlcTick {
    let s = input.trim().trim_end_matches('Z');
    let Some((date_s, time_s)) = s.split_once('T') else {
        return VLC_TICK_INVALID;
    };
    let mut d_parts = date_s.split('-');
    let (Some(y_s), Some(m_s), Some(day_s)) = (d_parts.next(), d_parts.next(), d_parts.next())
    else {
        return VLC_TICK_INVALID;
    };
    let Ok(year) = y_s.parse::<i64>() else {
        return VLC_TICK_INVALID;
    };
    let Ok(month) = m_s.parse::<i64>() else {
        return VLC_TICK_INVALID;
    };
    let Ok(day) = day_s.parse::<i64>() else {
        return VLC_TICK_INVALID;
    };

    let time_core = time_s.split('.').next().unwrap_or(time_s);
    let mut t_parts = time_core.split(':');
    let (Some(h_s), Some(min_s), Some(sec_s)) = (t_parts.next(), t_parts.next(), t_parts.next())
    else {
        return VLC_TICK_INVALID;
    };
    let (Ok(hour), Ok(min), Ok(sec)) = (
        h_s.parse::<i64>(),
        min_s.parse::<i64>(),
        sec_s.parse::<i64>(),
    ) else {
        return VLC_TICK_INVALID;
    };

    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return VLC_TICK_INVALID;
    }

    let days = days_from_civil(year, month, day);
    let secs = days
        .saturating_mul(86_400)
        .saturating_add(hour * 3_600 + min * 60 + sec);
    vlc_tick_from_sec(secs)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_and_namespace_resolution() {
        let root = XmlNode::new("MPD", NS_DASH)
            .with_attr("profiles", "urn:example:custom,urn:mpeg:dash:profile:isoff-live:2011");
        let parser = IsoffMainParser::new(
            Some(root),
            Some(VlcObjectHandle {
                name: "dash".to_string(),
            }),
            Some(StreamHandle {
                url: "https://example.invalid/live/manifest.mpd".to_string(),
            }),
            "https://example.invalid/live/manifest.mpd",
        );

        assert_eq!(parser.get_dash_namespace(), NS_DASH);
        assert_eq!(parser.get_profile().kind, ProfileName::IsoLive);
        assert_eq!(
            parser.get_profile().as_urn(),
            "urn:mpeg:dash:profile:isoff-live:2011"
        );
    }

    #[test]
    fn parse_empty_root_returns_none_and_checked_errors() {
        let parser = IsoffMainParser::new(None, None, None, "https://example.invalid/a.mpd");
        assert!(parser.parse().is_none());
        assert!(matches!(parser.parse_checked(), Err(VlcError::InvalidArg(_))));
        assert_eq!(parser.get_profile().kind, ProfileName::Unknown);
        assert_eq!(parser.get_dash_namespace(), NS_DASH);
    }

    #[test]
    fn parse_mpd_periods_adaptation_sets_and_segment_template_timeline() {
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
            .with_attr("startNumber", "10")
            .with_attr("initialization", "init-$RepresentationID$.mp4")
            .with_attr("media", "seg-$Number$.m4s")
            .with_attr("availabilityTimeOffset", "1.5")
            .with_attr("availabilityTimeComplete", "false")
            .with_child(timeline);

        let rep = XmlNode::new("Representation", NS_DASH)
            .with_attr("id", "v720")
            .with_attr("bandwidth", "2500000")
            .with_attr("width", "1280")
            .with_attr("height", "720")
            .with_attr("mimeType", "video/mp4")
            .with_attr("codecs", "avc1.64001f");

        let adaptation_set = XmlNode::new("AdaptationSet", NS_DASH)
            .with_attr("lang", "en")
            .with_attr("bitstreamSwitching", "true")
            .with_attr("segmentAlignment", "true")
            .with_child(
                XmlNode::new("Role", NS_DASH)
                    .with_attr("schemeIdUri", NS_DASH_ROLE_2011)
                    .with_attr("value", "main"),
            )
            .with_child(seg_template)
            .with_child(rep);

        let period = XmlNode::new("Period", NS_DASH)
            .with_attr("start", "PT0S")
            .with_attr("duration", "PT30S")
            .with_child(adaptation_set);

        let prog_info = XmlNode::new("ProgramInformation", NS_DASH)
            .with_attr("moreInformationURL", "https://example.invalid/info")
            .with_child(XmlNode::new("Title", NS_DASH).with_text("Test Stream"));

        let root = XmlNode::new("MPD", NS_DASH)
            .with_attr("profile", "urn:mpeg:dash:profile:isoff-main:2011")
            .with_attr("type", "dynamic")
            .with_attr("mediaPresentationDuration", "PT1M30.5S")
            .with_attr("minBufferTime", "PT4S")
            .with_attr("minimumUpdatePeriod", "PT5S")
            .with_attr("availabilityStartTime", "1970-01-01T00:00:10Z")
            .with_child(prog_info)
            .with_child(XmlNode::new("BaseURL", NS_DASH).with_text("https://cdn.example.invalid/"))
            .with_child(period);

        let parser = IsoffMainParser::new(
            Some(root),
            None,
            None,
            "https://origin.example.invalid/dash/stream.mpd",
        );

        let mpd = parser.parse().expect("valid MPD root should parse");
        assert_eq!(mpd.profile.kind, ProfileName::IsoMain);
        assert_eq!(mpd.mpd_type, "dynamic");
        assert_eq!(mpd.playlist_url, "https://origin.example.invalid/dash/");
        assert_eq!(mpd.base_urls, vec!["https://cdn.example.invalid/".to_string()]);
        assert_eq!(mpd.duration, vlc_tick_from_sec(90) + 500_000);
        assert_eq!(mpd.min_buffering, vlc_tick_from_sec(4));
        assert_eq!(mpd.min_update_period, vlc_tick_from_sec(5));
        assert_eq!(mpd.availability_start_time, vlc_tick_from_sec(10));
        assert!(mpd.needs_updates);
        assert!(mpd.low_latency);
        assert_eq!(
            mpd.program_info.as_ref().map(|p| p.title.as_str()),
            Some("Test Stream")
        );

        assert_eq!(mpd.periods.len(), 1);
        let p0 = &mpd.periods[0];
        assert_eq!(p0.duration, vlc_tick_from_sec(30));
        assert_eq!(p0.adaptation_sets.len(), 1);

        let aset = &p0.adaptation_sets[0];
        assert_eq!(aset.role, Some(RoleValue::Main));
        assert!(aset.bitstream_switching);
        assert!(aset.segment_aligned);
        assert_eq!(
            aset.segment_info.availability_time_offset,
            Some(1_500_000)
        );
        assert_eq!(aset.segment_info.availability_time_complete, Some(false));

        let tmpl = aset
            .segment_info
            .segment_template
            .as_ref()
            .expect("SegmentTemplate should be parsed");
        assert_eq!(tmpl.media_url, "seg-$Number$.m4s");
        assert_eq!(
            tmpl.initialization_url.as_deref(),
            Some("init-$RepresentationID$.mp4")
        );
        let tl = tmpl
            .multi
            .timeline
            .as_ref()
            .expect("SegmentTimeline should be parsed");
        assert_eq!(tl.elements.len(), 2);
        assert_eq!(tl.elements[0].number, 10);
        assert_eq!(tl.elements[1].number, 13);

        assert_eq!(aset.representations.len(), 1);
        assert_eq!(aset.representations[0].id, "v720");
        assert_eq!(aset.representations[0].bandwidth, 2_500_000);
        assert_eq!(aset.representations[0].common.width, 1280);
        assert_eq!(aset.representations[0].common.height, 720);
    }

    #[test]
    fn parse_segment_base_and_segment_list_byte_ranges() {
        let seg_base = XmlNode::new("SegmentBase", NS_DASH)
            .with_attr("indexRange", "100-299")
            .with_attr("timescale", "90000");
        let seg_list = XmlNode::new("SegmentList", NS_DASH)
            .with_attr("duration", "180000")
            .with_attr("startNumber", "5")
            .with_child(
                XmlNode::new("SegmentURL", NS_DASH)
                    .with_attr("media", "chunk5.m4s")
                    .with_attr("mediaRange", "300-999"),
            );

        let rep = XmlNode::new("Representation", NS_DASH)
            .with_attr("id", "r0")
            .with_child(seg_base)
            .with_child(seg_list);
        let aset = XmlNode::new("AdaptationSet", NS_DASH).with_child(rep);
        let period = XmlNode::new("Period", NS_DASH).with_child(aset);
        let root = XmlNode::new("MPD", NS_DASH).with_child(period);

        let mpd = IsoffMainParser::new(Some(root), None, None, "manifest.mpd")
            .parse()
            .expect("MPD should parse");
        let rep = &mpd.periods[0].adaptation_sets[0].representations[0];

        let sb = rep
            .segment_info
            .segment_base
            .as_ref()
            .expect("SegmentBase should exist");
        assert_eq!(
            sb.base.index_segment.as_ref().and_then(|s| s.byte_range),
            Some(ByteRange { start: 100, end: 299 })
        );
        assert_eq!(
            sb.base
                .initialization_segment
                .as_ref()
                .and_then(|s| s.byte_range),
            Some(ByteRange { start: 0, end: 99 })
        );
        assert_eq!(sb.base.byte_range, Some(ByteRange { start: 300, end: 0 }));

        let sl = rep
            .segment_info
            .segment_list
            .as_ref()
            .expect("SegmentList should exist");
        assert_eq!(sl.segments.len(), 1);
        assert_eq!(sl.segments[0].sequence_number, 5);
        assert_eq!(sl.segments[0].start_time, 900_000);
        assert_eq!(
            sl.segments[0].byte_range,
            Some(ByteRange { start: 300, end: 999 })
        );
    }
}
