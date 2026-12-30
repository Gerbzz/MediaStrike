//! Pure-Rust port of `videolan/vlc` `modules/demux/smooth/playlist/SmoothParser.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/demux/smooth/playlist/SmoothParser.hpp` (`Parser.hpp` / `MANIFESTPARSER_HPP`)
//! - Copyright © 2015 - VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Declares `smooth::playlist::ManifestParser` and its self-contained adaptive/smooth
//! playlist and XML DOM types for Microsoft Smooth Streaming (ISM/ISML) manifests.

use std::collections::HashMap;

use crate::prelude::*;

/// Default Smooth Streaming timescale (10 MHz / 100-nanosecond ticks).
pub const DEFAULT_SMOOTH_TIMESCALE: u64 = 10_000_000;

/// Empty XML namespace used by Smooth Streaming manifests (`NS_SMOOTH`).
pub const NS_SMOOTH: &str = "";

/// Safe opaque descriptor corresponding to a `vlc_object_t *` handle.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcObjectRef {
    pub id: u64,
    pub label: String,
}

impl VlcObjectRef {
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// Safe opaque descriptor corresponding to a `stream_t *` handle.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StreamRef {
    pub id: u64,
    pub url: String,
}

impl StreamRef {
    pub fn new(id: u64, url: impl Into<String>) -> Self {
        Self {
            id,
            url: url.into(),
        }
    }
}

/// Minimal XML DOM node corresponding to `adaptive::xml::Node`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XmlNode {
    pub name: String,
    pub namespace: String,
    pub attributes: HashMap<String, String>,
    pub children: Vec<XmlNode>,
    pub text: String,
}

impl XmlNode {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            namespace: String::new(),
            attributes: HashMap::new(),
            children: Vec::new(),
            text: String::new(),
        }
    }

    pub fn with_attr(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.insert(key.into(), value.into());
        self
    }

    pub fn with_child(mut self, child: XmlNode) -> Self {
        self.children.push(child);
        self
    }

    pub fn has_attribute(&self, key: &str) -> bool {
        self.attributes.contains_key(key)
    }

    pub fn attribute_value(&self, key: &str) -> Option<&str> {
        self.attributes.get(key).map(String::as_str)
    }

    /// Collects child elements matching `tag` and `ns` (recursively if `recursive` is false,
    /// matching `DOMHelper::getElementByTagName` semantics when `direct_only == true` skips recursion).
    pub fn elements_by_tag_name(&self, tag: &str, ns: &str, direct_only: bool) -> Vec<&XmlNode> {
        let mut out = Vec::new();
        for child in &self.children {
            if child.name == tag && (ns.is_empty() || child.namespace == ns) {
                out.push(child);
            }
            if !direct_only {
                out.extend(child.elements_by_tag_name(tag, ns, false));
            }
        }
        out
    }
}

/// Timescale unit converter corresponding to `adaptive::playlist::Timescale`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Timescale {
    pub scale: u64,
}

impl Default for Timescale {
    fn default() -> Self {
        Self {
            scale: DEFAULT_SMOOTH_TIMESCALE,
        }
    }
}

impl Timescale {
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    /// Converts ticks in this timescale to `VlcTick` (`CLOCK_FREQ` microseconds).
    pub const fn to_time(self, ticks: i64) -> VlcTick {
        if self.scale == 0 {
            return VLC_TICK_INVALID;
        }
        let scaled = (ticks as i128).saturating_mul(CLOCK_FREQ as i128) / (self.scale as i128);
        if scaled > i64::MAX as i128 {
            i64::MAX
        } else if scaled < i64::MIN as i128 {
            i64::MIN
        } else {
            scaled as i64
        }
    }
}

/// Common segment metadata corresponding to forward-declared `adaptive::playlist::SegmentInformation`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SegmentInformation {
    pub source_url: String,
    pub timescale: Timescale,
}

/// Single entry inside a `SegmentTimeline`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct SegmentTimelineElement {
    pub number: u64,
    pub duration: u64,
    pub repeat: u64,
    pub start_time: u64,
}

/// Segment timeline corresponding to `adaptive::playlist::SegmentTimeline`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SegmentTimeline {
    pub elements: Vec<SegmentTimelineElement>,
}

impl SegmentTimeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_element(&mut self, number: u64, duration: u64, repeat: u64, start_time: u64) {
        self.elements.push(SegmentTimelineElement {
            number,
            duration,
            repeat,
            start_time,
        });
    }
}

/// Segment template corresponding to forward-declared `adaptive::playlist::SegmentTemplate`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SegmentTemplate {
    pub source_url: String,
    pub timeline: Option<SegmentTimeline>,
}

impl SegmentTemplate {
    pub fn new(source_url: impl Into<String>) -> Self {
        Self {
            source_url: source_url.into(),
            timeline: None,
        }
    }
}

/// Codec parameters extracted from Smooth `QualityLevel` attributes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CodecParameters {
    pub fourcc: Option<String>,
    pub packet_size: Option<u16>,
    pub channels: Option<u16>,
    pub sampling_rate: Option<u32>,
    pub bits_per_sample: Option<u32>,
    pub codec_private_data: Option<String>,
    pub audio_tag: Option<u16>,
    pub wave_format_ex: Option<String>,
}

/// Forged initialization segment parameters associated with a `QualityLevel`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ForgedInitInfo {
    pub stream_type: String,
    pub timescale: Timescale,
    pub duration: VlcTick,
    pub track_id: u32,
    pub language: Option<String>,
    pub width: u64,
    pub height: u64,
    pub source_url: String,
}

/// Representation / `QualityLevel` inside an adaptation set.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QualityLevel {
    pub id: u32,
    pub bandwidth: u64,
    pub width: u64,
    pub height: u64,
    pub codecs: Vec<String>,
    pub codec_parameters: CodecParameters,
    pub init_segment: Option<ForgedInitInfo>,
}

/// Adaptation set corresponding to forward-declared `adaptive::playlist::BaseAdaptationSet`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BaseAdaptationSet {
    pub id: u32,
    pub lang: String,
    pub description: String,
    pub timescale: Timescale,
    pub segment_template: Option<SegmentTemplate>,
    pub representations: Vec<QualityLevel>,
}

/// Period corresponding to `adaptive::playlist::BasePeriod`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BasePeriod {
    pub duration: VlcTick,
    pub adaptation_sets: Vec<BaseAdaptationSet>,
}

/// Parsed Smooth Streaming manifest (`smooth::playlist::Manifest`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Manifest {
    pub playlist_url: String,
    pub timescale: Timescale,
    pub duration: VlcTick,
    pub time_shift_buffer_depth: VlcTick,
    pub is_live: bool,
    pub periods: Vec<BasePeriod>,
}

impl Manifest {
    pub fn is_live(&self) -> bool {
        self.is_live
    }
}

/// Pure-Rust port of `smooth::playlist::ManifestParser` from `SmoothParser.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestParser {
    root: XmlNode,
    p_object: Option<VlcObjectRef>,
    p_stream: Option<StreamRef>,
    playlisturl: String,
}

impl ManifestParser {
    /// Constructs a `ManifestParser` matching
    /// `ManifestParser(xml::Node *, vlc_object_t *, stream_t *, const std::string &)`.
    pub fn new(
        root: XmlNode,
        p_object: Option<VlcObjectRef>,
        p_stream: Option<StreamRef>,
        playlisturl: impl Into<String>,
    ) -> Self {
        Self {
            root,
            p_object,
            p_stream,
            playlisturl: playlisturl.into(),
        }
    }

    pub fn root(&self) -> &XmlNode {
        &self.root
    }

    pub fn object(&self) -> Option<&VlcObjectRef> {
        self.p_object.as_ref()
    }

    pub fn stream(&self) -> Option<&StreamRef> {
        self.p_stream.as_ref()
    }

    pub fn playlist_url(&self) -> &str {
        &self.playlisturl
    }

    /// Parses the Smooth Streaming XML root node into a [`Manifest`].
    pub fn parse(&self) -> VlcResult<Manifest> {
        if self.root.name.is_empty() {
            return Err(VlcError::InvalidArg("manifest root node has empty tag name".into()));
        }

        let mut manifest = Manifest {
            playlist_url: format!("{}/", directory_path(&self.playlisturl)),
            timescale: Timescale::default(),
            duration: VLC_TICK_INVALID,
            time_shift_buffer_depth: VLC_TICK_INVALID,
            is_live: false,
            periods: Vec::new(),
        };

        if let Some(raw_scale) = self.root.attribute_value("TimeScale") {
            let parsed = parse_u64(raw_scale, "TimeScale")?;
            manifest.timescale = Timescale::new(parsed);
        }

        if let Some(raw_dur) = self.root.attribute_value("Duration") {
            let ticks = parse_i64(raw_dur, "Duration")?;
            manifest.duration = manifest.timescale.to_time(ticks);
        }

        if let Some(raw_dvr) = self.root.attribute_value("DVRWindowLength") {
            let ticks = parse_i64(raw_dvr, "DVRWindowLength")?;
            manifest.time_shift_buffer_depth = manifest.timescale.to_time(ticks);
        }

        if self.root.attribute_value("IsLive") == Some("TRUE") {
            manifest.is_live = true;
        }

        let mut period = BasePeriod {
            duration: manifest.duration,
            adaptation_sets: Vec::new(),
        };

        let stream_indexes = self
            .root
            .elements_by_tag_name("StreamIndex", NS_SMOOTH, true);
        for (idx, stream_node) in stream_indexes.into_iter().enumerate() {
            let id = (idx as u32).saturating_add(1);
            if let Some(adapt_set) = parse_stream_index(stream_node, id, manifest.duration)? {
                period.adaptation_sets.push(adapt_set);
            }
        }

        manifest.periods.push(period);
        Ok(manifest)
    }
}

fn directory_path(url: &str) -> &str {
    match url.rfind('/') {
        Some(idx) => &url[..idx],
        None => "",
    }
}

fn parse_u64(raw: &str, attr: &str) -> VlcResult<u64> {
    raw.trim()
        .parse::<u64>()
        .map_err(|_| VlcError::InvalidArg(format!("invalid u64 for {attr}: {raw}")))
}

fn parse_i64(raw: &str, attr: &str) -> VlcResult<i64> {
    raw.trim()
        .parse::<i64>()
        .map_err(|_| VlcError::InvalidArg(format!("invalid i64 for {attr}: {raw}")))
}

fn parse_u32(raw: &str, attr: &str) -> VlcResult<u32> {
    raw.trim()
        .parse::<u32>()
        .map_err(|_| VlcError::InvalidArg(format!("invalid u32 for {attr}: {raw}")))
}

fn parse_u16(raw: &str, attr: &str) -> VlcResult<u16> {
    raw.trim()
        .parse::<u16>()
        .map_err(|_| VlcError::InvalidArg(format!("invalid u16 for {attr}: {raw}")))
}

fn create_timeline(stream_index_node: &XmlNode) -> VlcResult<SegmentTimeline> {
    let mut timeline = SegmentTimeline::new();
    let chunks = stream_index_node.elements_by_tag_name("c", NS_SMOOTH, true);
    if chunks.is_empty() {
        return Ok(timeline);
    }

    #[derive(Copy, Clone, Default)]
    struct ChunkState {
        number: u64,
        duration: u64,
        time: u64,
        repeat: u64,
    }

    let mut cur = ChunkState::default();
    let mut prev = ChunkState::default();

    for (idx, chunk) in chunks.iter().enumerate() {
        let mut is_repeat = true;

        if let Some(n_str) = chunk.attribute_value("n") {
            cur.number = parse_u64(n_str, "c/@n")?;
            is_repeat &= cur.number == prev.number.saturating_add(1).saturating_add(prev.repeat);
        } else {
            cur.number = prev.number.saturating_add(prev.repeat).saturating_add(1);
        }

        if let Some(d_str) = chunk.attribute_value("d") {
            cur.duration = parse_u64(d_str, "c/@d")?;
            is_repeat &= cur.duration == prev.duration;
        } else if let Some(next_chunk) = chunks.get(idx + 1) {
            if let (Some(next_t), Some(cur_t)) =
                (next_chunk.attribute_value("t"), chunk.attribute_value("t"))
            {
                let next_val = parse_u64(next_t, "c/@t")?;
                let cur_val = parse_u64(cur_t, "c/@t")?;
                cur.duration = next_val.saturating_sub(cur_val);
                is_repeat &= cur.duration == prev.duration;
            }
        }

        if let Some(t_str) = chunk.attribute_value("t") {
            cur.time = parse_u64(t_str, "c/@t")?;
            let expected = prev
                .time
                .saturating_add(prev.duration.saturating_mul(prev.repeat.saturating_add(1)));
            is_repeat &= cur.time == expected;
        } else {
            cur.time = prev
                .time
                .saturating_add(prev.duration.saturating_mul(prev.repeat.saturating_add(1)));
        }

        let mut explicit_repeat_count = 0u64;
        if let Some(r_str) = chunk.attribute_value("r") {
            explicit_repeat_count = parse_u64(r_str, "c/@r")?;
            if explicit_repeat_count > 0 {
                explicit_repeat_count -= 1;
            }
        }

        if idx == 0 {
            prev = cur;
            prev.repeat = explicit_repeat_count;
        } else if is_repeat {
            prev.repeat = prev
                .repeat
                .saturating_add(1)
                .saturating_add(explicit_repeat_count);
        } else {
            timeline.add_element(prev.number, prev.duration, prev.repeat, prev.time);
            cur.repeat = explicit_repeat_count;
            prev = cur;
            cur.repeat = 0;
            cur.number = 0;
        }
    }

    timeline.add_element(prev.number, prev.duration, prev.repeat, prev.time);
    Ok(timeline)
}

fn parse_quality_level(
    qual_node: &XmlNode,
    stream_type: &str,
    id: u32,
    track_id: u32,
    timescale: Timescale,
    lang: &str,
    manifest_duration: VlcTick,
) -> VlcResult<QualityLevel> {
    let mut rep = QualityLevel {
        id,
        ..QualityLevel::default()
    };

    if let Some(v) = qual_node.attribute_value("Bitrate") {
        rep.bandwidth = parse_u64(v, "Bitrate")?;
    }

    if let Some(v) = qual_node.attribute_value("MaxWidth") {
        rep.width = parse_u64(v, "MaxWidth")?;
    } else if let Some(v) = qual_node.attribute_value("Width") {
        rep.width = parse_u64(v, "Width")?;
    }

    if let Some(v) = qual_node.attribute_value("MaxHeight") {
        rep.height = parse_u64(v, "MaxHeight")?;
    } else if let Some(v) = qual_node.attribute_value("Height") {
        rep.height = parse_u64(v, "Height")?;
    }

    let mut params = CodecParameters::default();
    if let Some(fourcc) = qual_node.attribute_value("FourCC") {
        rep.codecs.push(fourcc.to_string());
        params.fourcc = Some(fourcc.to_string());
    }
    if let Some(v) = qual_node.attribute_value("PacketSize") {
        params.packet_size = Some(parse_u16(v, "PacketSize")?);
    }
    if let Some(v) = qual_node.attribute_value("Channels") {
        params.channels = Some(parse_u16(v, "Channels")?);
    }
    if let Some(v) = qual_node.attribute_value("SamplingRate") {
        params.sampling_rate = Some(parse_u32(v, "SamplingRate")?);
    }
    if let Some(v) = qual_node.attribute_value("BitsPerSample") {
        params.bits_per_sample = Some(parse_u32(v, "BitsPerSample")?);
    }
    if let Some(v) = qual_node.attribute_value("CodecPrivateData") {
        params.codec_private_data = Some(v.to_string());
    }
    if let Some(v) = qual_node.attribute_value("AudioTag") {
        params.audio_tag = Some(parse_u16(v, "AudioTag")?);
    }
    if let Some(v) = qual_node.attribute_value("WaveFormatEx") {
        params.wave_format_ex = Some(v.to_string());
    }
    rep.codec_parameters = params;

    rep.init_segment = Some(ForgedInitInfo {
        stream_type: stream_type.to_string(),
        timescale,
        duration: manifest_duration,
        track_id,
        language: if lang.is_empty() {
            None
        } else {
            Some(lang.to_string())
        },
        width: rep.width,
        height: rep.height,
        source_url: "forged://".to_string(),
    });

    Ok(rep)
}

fn parse_stream_index(
    stream_index_node: &XmlNode,
    id: u32,
    manifest_duration: VlcTick,
) -> VlcResult<Option<BaseAdaptationSet>> {
    let mut adapt_set = BaseAdaptationSet {
        id,
        lang: stream_index_node
            .attribute_value("Language")
            .unwrap_or_default()
            .to_string(),
        description: stream_index_node
            .attribute_value("Name")
            .unwrap_or_default()
            .to_string(),
        timescale: Timescale::default(),
        segment_template: None,
        representations: Vec::new(),
    };

    if let Some(raw_scale) = stream_index_node.attribute_value("TimeScale") {
        adapt_set.timescale = Timescale::new(parse_u64(raw_scale, "StreamIndex/@TimeScale")?);
    }

    if let Some(url) = stream_index_node.attribute_value("Url") {
        if !url.is_empty() {
            let timeline = create_timeline(stream_index_node)?;
            adapt_set.segment_template = Some(SegmentTemplate {
                source_url: url.to_string(),
                timeline: Some(timeline),
            });

            let stream_type = stream_index_node
                .attribute_value("Type")
                .unwrap_or_default();
            let qual_levels =
                stream_index_node.elements_by_tag_name("QualityLevel", NS_SMOOTH, true);
            for (q_idx, qual_node) in qual_levels.into_iter().enumerate() {
                let q_id = (q_idx as u32).saturating_add(1);
                let rep = parse_quality_level(
                    qual_node,
                    stream_type,
                    q_id,
                    id,
                    adapt_set.timescale,
                    &adapt_set.lang,
                    manifest_duration,
                )?;
                adapt_set.representations.push(rep);
            }
        }
    }

    if adapt_set.representations.is_empty() {
        Ok(None)
    } else {
        Ok(Some(adapt_set))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_manifest_root() -> XmlNode {
        let video_stream = XmlNode::new("StreamIndex")
            .with_attr("Type", "video")
            .with_attr("Name", "video")
            .with_attr("Language", "eng")
            .with_attr("TimeScale", "10000000")
            .with_attr("Url", "QualityLevels({bitrate})/Fragments(video={start time})")
            .with_child(
                XmlNode::new("QualityLevel")
                    .with_attr("Bitrate", "1500000")
                    .with_attr("MaxWidth", "1280")
                    .with_attr("MaxHeight", "720")
                    .with_attr("FourCC", "H264")
                    .with_attr("CodecPrivateData", "000000016742"),
            )
            .with_child(
                XmlNode::new("c")
                    .with_attr("t", "0")
                    .with_attr("d", "20000000"),
            )
            .with_child(XmlNode::new("c").with_attr("d", "20000000"))
            .with_child(
                XmlNode::new("c")
                    .with_attr("d", "15000000")
                    .with_attr("r", "2"),
            );

        XmlNode::new("SmoothStreamingMedia")
            .with_attr("MajorVersion", "2")
            .with_attr("MinorVersion", "1")
            .with_attr("TimeScale", "10000000")
            .with_attr("Duration", "55000000")
            .with_attr("DVRWindowLength", "30000000")
            .with_attr("IsLive", "TRUE")
            .with_child(video_stream)
    }

    #[test]
    fn parses_manifest_header_and_metadata() {
        let parser = ManifestParser::new(
            sample_manifest_root(),
            Some(VlcObjectRef::new(1, "demux")),
            Some(StreamRef::new(2, "https://cdn.example.com/live/Manifest")),
            "https://cdn.example.com/live/Manifest",
        );

        assert_eq!(parser.playlist_url(), "https://cdn.example.com/live/Manifest");
        let manifest = parser.parse().expect("valid manifest");
        assert_eq!(manifest.playlist_url, "https://cdn.example.com/live/");
        assert_eq!(manifest.timescale, Timescale::new(DEFAULT_SMOOTH_TIMESCALE));
        assert_eq!(manifest.duration, vlc_tick_from_ms(5_500));
        assert_eq!(manifest.time_shift_buffer_depth, vlc_tick_from_sec(3));
        assert!(manifest.is_live());
        assert_eq!(manifest.periods.len(), 1);
    }

    #[test]
    fn parses_stream_index_timeline_and_quality_level() {
        let parser = ManifestParser::new(
            sample_manifest_root(),
            None,
            None,
            "http://example.org/Manifest",
        );
        let manifest = parser.parse().expect("valid manifest");
        let period = &manifest.periods[0];
        assert_eq!(period.adaptation_sets.len(), 1);

        let adapt = &period.adaptation_sets[0];
        assert_eq!(adapt.id, 1);
        assert_eq!(adapt.lang, "eng");
        assert_eq!(adapt.description, "video");
        assert_eq!(adapt.representations.len(), 1);

        let rep = &adapt.representations[0];
        assert_eq!(rep.bandwidth, 1_500_000);
        assert_eq!(rep.width, 1280);
        assert_eq!(rep.height, 720);
        assert_eq!(rep.codec_parameters.fourcc.as_deref(), Some("H264"));
        assert_eq!(
            rep.init_segment.as_ref().map(|i| i.source_url.as_str()),
            Some("forged://")
        );

        let timeline = adapt
            .segment_template
            .as_ref()
            .and_then(|t| t.timeline.as_ref())
            .expect("timeline");
        assert_eq!(timeline.elements.len(), 2);
        assert_eq!(timeline.elements[0].duration, 20_000_000);
        assert_eq!(timeline.elements[0].repeat, 1);
        assert_eq!(timeline.elements[1].duration, 15_000_000);
        assert_eq!(timeline.elements[1].repeat, 1);
    }

    #[test]
    fn rejects_empty_root_and_skips_empty_stream_indexes() {
        let empty_parser = ManifestParser::new(XmlNode::default(), None, None, "Manifest");
        assert!(matches!(empty_parser.parse(), Err(VlcError::InvalidArg(_))));

        let root = XmlNode::new("SmoothStreamingMedia").with_child(
            XmlNode::new("StreamIndex")
                .with_attr("Type", "audio")
                .with_attr("Url", ""),
        );
        let parser = ManifestParser::new(root, None, None, "https://example.org/Manifest");
        let manifest = parser.parse().expect("valid empty-stream manifest");
        assert!(!manifest.is_live());
        assert!(manifest.periods[0].adaptation_sets.is_empty());
    }

    #[test]
    fn timescale_zero_returns_invalid_tick() {
        assert_eq!(Timescale::new(0).to_time(12345), VLC_TICK_INVALID);
        assert_eq!(Timescale::new(10_000_000).to_time(10_000_000), CLOCK_FREQ);
    }
}
