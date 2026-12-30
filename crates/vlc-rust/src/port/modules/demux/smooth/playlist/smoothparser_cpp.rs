//! Pure-Rust port of `videolan/vlc` `modules/demux/smooth/playlist/SmoothParser.cpp`.
//!
//! Copyright © 2015 - VideoLAN and VLC Authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published
//! by the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::collections::HashMap;

use crate::prelude::*;

/// Default Smooth Streaming manifest timescale (10 MHz / 100 ns ticks).
pub const DEFAULT_SMOOTH_TIMESCALE: u64 = 10_000_000;

/// Smooth Streaming XML namespace (`NS_SMOOTH` in `Manifest.hpp`).
pub const NS_SMOOTH: &str = "";

/// Synthetic URL assigned to forged MP4 initialization segments.
pub const FORGED_INIT_SEGMENT_URL: &str = "forged://";

/// Scaled timestamp type (`adaptive::stime_t`).
pub type Stime = i64;

/// Adaptive streaming timescale converter (`adaptive::Timescale`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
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

    pub const fn is_valid(self) -> bool {
        self.scale != 0
    }

    /// Converts a scaled time `t` into microsecond `VlcTick` (`Timescale::ToTime`).
    pub fn to_time(self, t: Stime) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        let scale = self.scale as i128;
        let t128 = t as i128;
        let freq = CLOCK_FREQ as i128;
        let v = t128 / scale;
        let r = t128 % scale;
        (v * freq + (r * freq) / scale) as VlcTick
    }

    /// Converts a `VlcTick` into scaled time (`Timescale::ToScaled`).
    pub fn to_scaled(self, t: VlcTick) -> Stime {
        let scale = self.scale as i128;
        let t128 = t as i128;
        let freq = CLOCK_FREQ as i128;
        let v = t128 / freq;
        let r = t128 % freq;
        (v * scale + (r * scale) / freq) as Stime
    }
}

/// Minimal XML DOM node (`adaptive::xml::Node`) used by the Smooth manifest parser.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XmlNode {
    pub name: String,
    pub namespace: String,
    pub attributes: HashMap<String, String>,
    pub sub_nodes: Vec<XmlNode>,
    pub text: String,
}

impl XmlNode {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            namespace: String::new(),
            attributes: HashMap::new(),
            sub_nodes: Vec::new(),
            text: String::new(),
        }
    }

    pub fn with_attr(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.insert(key.into(), value.into());
        self
    }

    pub fn with_child(mut self, child: XmlNode) -> Self {
        self.sub_nodes.push(child);
        self
    }

    pub fn set_attribute(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.attributes.insert(key.into(), value.into());
    }

    pub fn has_attribute(&self, key: &str) -> bool {
        self.attributes.contains_key(key)
    }

    pub fn get_attribute_value(&self, key: &str) -> &str {
        self.attributes.get(key).map(String::as_str).unwrap_or("")
    }

    pub fn matches(&self, name: &str, ns: &str) -> bool {
        self.name == name && (ns.is_empty() || self.namespace == ns)
    }

    /// Collects descendant nodes matching `name` and `ns` (`DOMHelper::getElementByTagName`).
    pub fn get_elements_by_tag_name<'a>(
        &'a self,
        name: &str,
        ns: &str,
        self_contain: bool,
    ) -> Vec<&'a XmlNode> {
        let mut elements = Vec::new();
        for child in &self.sub_nodes {
            collect_elements_by_tag_name(child, name, ns, &mut elements, self_contain);
        }
        elements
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

/// Parses an unsigned decimal integer matching `Integer<uint64_t>` in `Conversions.hpp`
/// (returns `0` on invalid input).
pub fn parse_integer_u64(s: &str) -> u64 {
    let trimmed = s.trim_start();
    let end = trimmed
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(trimmed.len());
    if end == 0 {
        return 0;
    }
    trimmed[..end].parse::<u64>().unwrap_or(0)
}

/// Parses a signed 64-bit decimal integer matching `Integer<stime_t>` in `Conversions.hpp`
/// (returns `0` on invalid input).
pub fn parse_integer_i64(s: &str) -> i64 {
    let trimmed = s.trim_start();
    let mut chars = trimmed.char_indices();
    let mut end = 0;
    if let Some((_, first)) = chars.next() {
        let has_sign = first == '+' || first == '-';
        if has_sign {
            if let Some((_, second)) = chars.next() {
                if !second.is_ascii_digit() {
                    return 0;
                }
                end = 2;
            } else {
                return 0;
            }
        } else if first.is_ascii_digit() {
            end = 1;
        } else {
            return 0;
        }
        for (idx, ch) in chars {
            if ch.is_ascii_digit() {
                end = idx + ch.len_utf8();
            } else {
                break;
            }
        }
    }
    if end == 0 {
        return 0;
    }
    trimmed[..end].parse::<i64>().unwrap_or(0)
}

/// Extracts the parent directory portion of a URL or path (`Helper::getDirectoryPath`).
pub fn get_directory_path(path: &str) -> &str {
    match path.rfind('/') {
        Some(pos) => &path[..pos],
        None => path,
    }
}

/// Element within a `SegmentTimeline` (`adaptive::playlist::SegmentTimeline::Element`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TimelineElement {
    pub number: u64,
    pub duration: Stime,
    pub repeat: u64,
    pub time: Stime,
}

/// Timeline of media segment entries (`adaptive::playlist::SegmentTimeline`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SegmentTimeline {
    pub elements: Vec<TimelineElement>,
    pub total_length: Stime,
}

impl SegmentTimeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_element(&mut self, number: u64, duration: Stime, repeat: u64, time: Stime) {
        let span = duration.saturating_mul((repeat as i64).saturating_add(1));
        self.total_length = self.total_length.saturating_add(span);
        self.elements.push(TimelineElement {
            number,
            duration,
            repeat,
            time,
        });
    }
}

/// Segment template holder (`adaptive::playlist::SegmentTemplate`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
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

/// Codec parameters parsed from a `<QualityLevel>` element (`smooth::playlist::CodecParameters`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CodecParameters {
    pub fourcc_str: String,
    pub fourcc: VlcFourcc,
    pub packet_size: u16,
    pub channels: u16,
    pub sampling_rate: u32,
    pub bits_per_sample: u16,
    pub codec_private_data: String,
    pub audio_tag: u16,
    pub wave_format_ex: String,
}

impl CodecParameters {
    pub fn set_fourcc(&mut self, fourcc: &str) {
        self.fourcc_str = fourcc.to_string();
        let bytes = fourcc.as_bytes();
        if bytes.len() >= 4 {
            self.fourcc = VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        }
    }

    pub fn set_packet_size(&mut self, packet_size: u16) {
        self.packet_size = packet_size;
    }

    pub fn set_channels(&mut self, channels: u16) {
        self.channels = channels;
    }

    pub fn set_sampling_rate(&mut self, sampling_rate: u32) {
        self.sampling_rate = sampling_rate;
    }

    pub fn set_bits_per_sample(&mut self, bits_per_sample: u16) {
        self.bits_per_sample = bits_per_sample;
    }

    pub fn set_codec_private_data(&mut self, data: impl Into<String>) {
        self.codec_private_data = data.into();
    }

    pub fn set_audio_tag(&mut self, audio_tag: u16) {
        self.audio_tag = audio_tag;
    }

    pub fn set_wave_format_ex(&mut self, wfe: impl Into<String>) {
        self.wave_format_ex = wfe.into();
    }
}

/// Synthetic initialization segment for Smooth Streaming (`smooth::playlist::ForgedInitSegment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ForgedInitSegment {
    pub stream_type: String,
    pub timescale: Timescale,
    pub duration: VlcTick,
    pub track_id: u32,
    pub language: Option<String>,
    pub width: u64,
    pub height: u64,
    pub source_url: String,
}

impl ForgedInitSegment {
    pub fn new(stream_type: impl Into<String>, timescale: Timescale, duration: VlcTick) -> Self {
        Self {
            stream_type: stream_type.into(),
            timescale,
            duration,
            track_id: 0,
            language: None,
            width: 0,
            height: 0,
            source_url: String::new(),
        }
    }

    pub fn set_track_id(&mut self, track_id: u32) {
        self.track_id = track_id;
    }

    pub fn set_language(&mut self, lang: impl Into<String>) {
        self.language = Some(lang.into());
    }

    pub fn set_video_size(&mut self, width: u64, height: u64) {
        self.width = width;
        self.height = height;
    }

    pub fn set_source_url(&mut self, url: impl Into<String>) {
        self.source_url = url.into();
    }
}

/// Representation corresponding to a `<QualityLevel>` (`smooth::playlist::QualityLevel`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct QualityLevel {
    pub id: String,
    pub bandwidth: u64,
    pub width: u64,
    pub height: u64,
    pub codecs: Vec<String>,
    pub codec_parameters: CodecParameters,
    pub initialisation_segment: Option<ForgedInitSegment>,
}

impl QualityLevel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_id(&mut self, id: u32) {
        self.id = id.to_string();
    }

    pub fn set_bandwidth(&mut self, bandwidth: u64) {
        self.bandwidth = bandwidth;
    }

    pub fn set_width(&mut self, width: u64) {
        self.width = width;
    }

    pub fn set_height(&mut self, height: u64) {
        self.height = height;
    }

    pub fn add_codecs(&mut self, codec: impl Into<String>) {
        self.codecs.push(codec.into());
    }

    pub fn set_codec_parameters(&mut self, params: CodecParameters) {
        self.codec_parameters = params;
    }
}

/// Adaptation set corresponding to a `<StreamIndex>` (`adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AdaptationSet {
    pub id: u32,
    pub lang: String,
    pub description: String,
    pub timescale: Option<Timescale>,
    pub segment_template: Option<SegmentTemplate>,
    pub representations: Vec<QualityLevel>,
}

impl AdaptationSet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_id(&mut self, id: u32) {
        self.id = id;
    }

    pub fn set_lang(&mut self, lang: impl Into<String>) {
        self.lang = lang.into();
    }

    pub fn set_segment_template(&mut self, template: SegmentTemplate) {
        self.segment_template = Some(template);
    }

    pub fn add_representation(&mut self, rep: QualityLevel) {
        self.representations.push(rep);
    }
}

/// Default manifest period (`adaptive::playlist::BasePeriod`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Period {
    pub duration: VlcTick,
    pub adaptation_sets: Vec<AdaptationSet>,
}

impl Period {
    pub fn new(duration: VlcTick) -> Self {
        Self {
            duration,
            adaptation_sets: Vec::new(),
        }
    }

    pub fn add_adaptation_set(&mut self, adapt_set: AdaptationSet) {
        self.adaptation_sets.push(adapt_set);
    }
}

/// Parsed Smooth Streaming manifest (`smooth::playlist::Manifest`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Manifest {
    pub playlist_url: String,
    pub timescale: Option<Timescale>,
    pub duration: VlcTick,
    pub time_shift_buffer_depth: VlcTick,
    pub is_live: bool,
    pub periods: Vec<Period>,
}

impl Manifest {
    pub fn new() -> Self {
        Self {
            playlist_url: String::new(),
            timescale: None,
            duration: 0,
            time_shift_buffer_depth: 0,
            is_live: false,
            periods: Vec::new(),
        }
    }

    pub fn is_live(&self) -> bool {
        self.is_live
    }

    pub fn set_playlist_url(&mut self, url: impl Into<String>) {
        self.playlist_url = url.into();
    }

    pub fn add_period(&mut self, period: Period) {
        self.periods.push(period);
    }
}

#[derive(Debug, Copy, Clone, Default)]
struct ChunkState {
    number: u64,
    duration: u64,
    time: u64,
    repeat: u64,
}

/// Builds a `SegmentTimeline` from `<c>` chunk elements under a `<StreamIndex>` node
/// (`createTimeline` in `SmoothParser.cpp`).
pub fn create_timeline(stream_index_node: &XmlNode) -> SegmentTimeline {
    let mut timeline = SegmentTimeline::new();
    let chunks = stream_index_node.get_elements_by_tag_name("c", NS_SMOOTH, true);

    let mut cur = ChunkState::default();
    let mut prev = ChunkState::default();

    for (idx, chunk) in chunks.iter().enumerate() {
        // Detect repeats, as the `r` attribute was only added in later Smooth Streaming specs.
        let mut b_cur_is_repeat = true;

        if chunk.has_attribute("n") {
            cur.number = parse_integer_u64(chunk.get_attribute_value("n"));
            b_cur_is_repeat &= cur.number == prev.number.wrapping_add(1).wrapping_add(prev.repeat);
        } else {
            cur.number = prev.number.wrapping_add(prev.repeat).wrapping_add(1);
        }

        if chunk.has_attribute("d") {
            cur.duration = parse_integer_u64(chunk.get_attribute_value("d"));
            b_cur_is_repeat &= cur.duration == prev.duration;
        } else if let Some(next_chunk) = chunks.get(idx + 1) {
            if next_chunk.has_attribute("t") && chunk.has_attribute("t") {
                cur.duration = parse_integer_u64(next_chunk.get_attribute_value("t"))
                    .wrapping_sub(parse_integer_u64(chunk.get_attribute_value("t")));
                b_cur_is_repeat &= cur.duration == prev.duration;
            }
        }

        if chunk.has_attribute("t") {
            cur.time = parse_integer_u64(chunk.get_attribute_value("t"));
            let expected_time = prev
                .time
                .wrapping_add(prev.duration.wrapping_mul(prev.repeat.wrapping_add(1)));
            b_cur_is_repeat &= cur.time == expected_time;
        } else {
            cur.time = prev
                .time
                .wrapping_add(prev.duration.wrapping_mul(prev.repeat.wrapping_add(1)));
        }

        let mut explicit_repeat_count = 0u64;
        if chunk.has_attribute("r") {
            explicit_repeat_count = parse_integer_u64(chunk.get_attribute_value("r"));
            // In Smooth Streaming, `r` counts total segments rather than extra repetitions.
            if explicit_repeat_count > 0 {
                explicit_repeat_count -= 1;
            }
        }

        if idx == 0 {
            prev = cur;
            prev.repeat = explicit_repeat_count;
        } else if b_cur_is_repeat {
            prev.repeat = prev
                .repeat
                .wrapping_add(1)
                .wrapping_add(explicit_repeat_count);
        } else {
            timeline.add_element(
                prev.number,
                prev.duration as Stime,
                prev.repeat,
                prev.time as Stime,
            );
            cur.repeat = explicit_repeat_count;
            prev = cur;
            cur.repeat = 0;
            cur.number = 0;
        }
    }

    if !chunks.is_empty() {
        timeline.add_element(
            prev.number,
            prev.duration as Stime,
            prev.repeat,
            prev.time as Stime,
        );
    }

    timeline
}

/// Parses a `<QualityLevel>` node and appends it to `adapt_set`
/// (`ParseQualityLevel` in `SmoothParser.cpp`).
pub fn parse_quality_level(
    adapt_set: &mut AdaptationSet,
    qual_node: &XmlNode,
    stream_type: &str,
    id: u32,
    track_id: u32,
    timescale: Timescale,
    manifest_duration: VlcTick,
) {
    let mut rep = QualityLevel::new();
    rep.set_id(id);

    if qual_node.has_attribute("Bitrate") {
        rep.set_bandwidth(parse_integer_u64(qual_node.get_attribute_value("Bitrate")));
    }

    if qual_node.has_attribute("MaxWidth") {
        rep.set_width(parse_integer_u64(qual_node.get_attribute_value("MaxWidth")));
    } else if qual_node.has_attribute("Width") {
        rep.set_width(parse_integer_u64(qual_node.get_attribute_value("Width")));
    }

    if qual_node.has_attribute("MaxHeight") {
        rep.set_height(parse_integer_u64(qual_node.get_attribute_value("MaxHeight")));
    } else if qual_node.has_attribute("Height") {
        rep.set_height(parse_integer_u64(qual_node.get_attribute_value("Height")));
    }

    if qual_node.has_attribute("FourCC") {
        rep.add_codecs(qual_node.get_attribute_value("FourCC"));
    }

    let mut params = CodecParameters::default();

    if qual_node.has_attribute("FourCC") {
        params.set_fourcc(qual_node.get_attribute_value("FourCC"));
    }

    if qual_node.has_attribute("PacketSize") {
        params.set_packet_size(parse_integer_u64(qual_node.get_attribute_value("PacketSize")) as u16);
    }

    if qual_node.has_attribute("Channels") {
        params.set_channels(parse_integer_u64(qual_node.get_attribute_value("Channels")) as u16);
    }

    if qual_node.has_attribute("SamplingRate") {
        params.set_sampling_rate(
            parse_integer_u64(qual_node.get_attribute_value("SamplingRate")) as u32,
        );
    }

    if qual_node.has_attribute("BitsPerSample") {
        params.set_bits_per_sample(
            (parse_integer_u64(qual_node.get_attribute_value("BitsPerSample")) as u32) as u16,
        );
    }

    if qual_node.has_attribute("CodecPrivateData") {
        params.set_codec_private_data(qual_node.get_attribute_value("CodecPrivateData"));
    }

    if qual_node.has_attribute("AudioTag") {
        params.set_audio_tag(parse_integer_u64(qual_node.get_attribute_value("AudioTag")) as u16);
    }

    if qual_node.has_attribute("WaveFormatEx") {
        params.set_wave_format_ex(qual_node.get_attribute_value("WaveFormatEx"));
    }

    rep.set_codec_parameters(params);

    let mut init_segment = ForgedInitSegment::new(stream_type, timescale, manifest_duration);
    init_segment.set_track_id(track_id);

    if !adapt_set.lang.is_empty() {
        init_segment.set_language(adapt_set.lang.clone());
    }

    if rep.width > 0 && rep.height > 0 {
        init_segment.set_video_size(rep.width, rep.height);
    }

    init_segment.set_source_url(FORGED_INIT_SEGMENT_URL);
    rep.initialisation_segment = Some(init_segment);

    adapt_set.add_representation(rep);
}

/// Parses a `<StreamIndex>` node and appends a populated `AdaptationSet` to `period`
/// (`ParseStreamIndex` in `SmoothParser.cpp`).
pub fn parse_stream_index(
    period: &mut Period,
    stream_index_node: &XmlNode,
    id: u32,
    manifest_duration: VlcTick,
) {
    let mut adapt_set = AdaptationSet::new();
    adapt_set.set_id(id);

    if stream_index_node.has_attribute("Language") {
        adapt_set.set_lang(stream_index_node.get_attribute_value("Language"));
    }

    if stream_index_node.has_attribute("Name") {
        adapt_set.description = stream_index_node.get_attribute_value("Name").to_string();
    }

    let mut timescale = Timescale::new(DEFAULT_SMOOTH_TIMESCALE);
    if stream_index_node.has_attribute("TimeScale") {
        timescale = Timescale::new(parse_integer_u64(
            stream_index_node.get_attribute_value("TimeScale"),
        ));
        adapt_set.timescale = Some(timescale);
    }

    let url = stream_index_node.get_attribute_value("Url");
    if !url.is_empty() {
        let mut templ = SegmentTemplate::new(url);
        let timeline = create_timeline(stream_index_node);
        templ.timeline = Some(timeline);
        adapt_set.set_segment_template(templ);

        let mut next_id = 1u32;
        let stream_type = stream_index_node.get_attribute_value("Type");
        let qual_levels =
            stream_index_node.get_elements_by_tag_name("QualityLevel", NS_SMOOTH, true);
        for qual_node in qual_levels {
            parse_quality_level(
                &mut adapt_set,
                qual_node,
                stream_type,
                next_id,
                id,
                timescale,
                manifest_duration,
            );
            next_id += 1;
        }
    }

    if !adapt_set.representations.is_empty() {
        period.add_adaptation_set(adapt_set);
    }
}

/// Smooth Streaming manifest parser (`smooth::playlist::ManifestParser`).
#[derive(Debug, Clone)]
pub struct ManifestParser {
    root: XmlNode,
    playlist_url: String,
}

impl ManifestParser {
    pub fn new(root: XmlNode, stream_base_url: impl Into<String>) -> Self {
        Self {
            root,
            playlist_url: stream_base_url.into(),
        }
    }

    /// Parses the root `<SmoothStreamingMedia>` DOM tree into a `Manifest`
    /// (`ManifestParser::parse` in `SmoothParser.cpp`).
    pub fn parse(&self) -> VlcResult<Manifest> {
        let mut manifest = Manifest::new();
        manifest.set_playlist_url(format!("{}/", get_directory_path(&self.playlist_url)));

        let mut timescale = Timescale::new(DEFAULT_SMOOTH_TIMESCALE);
        if self.root.has_attribute("TimeScale") {
            timescale = Timescale::new(parse_integer_u64(self.root.get_attribute_value("TimeScale")));
            manifest.timescale = Some(timescale);
        }

        if self.root.has_attribute("Duration") {
            let time = parse_integer_i64(self.root.get_attribute_value("Duration"));
            manifest.duration = timescale.to_time(time);
        }

        if self.root.has_attribute("DVRWindowLength") {
            let time = parse_integer_i64(self.root.get_attribute_value("DVRWindowLength"));
            manifest.time_shift_buffer_depth = timescale.to_time(time);
        }

        if self.root.has_attribute("IsLive")
            && self.root.get_attribute_value("IsLive") == "TRUE"
        {
            manifest.is_live = true;
        }

        // Need a default Period
        let mut period = Period::new(manifest.duration);
        let mut next_id = 1u32;
        let stream_indexes = self
            .root
            .get_elements_by_tag_name("StreamIndex", NS_SMOOTH, true);
        for stream_index in stream_indexes {
            parse_stream_index(&mut period, stream_index, next_id, manifest.duration);
            next_id += 1;
        }
        manifest.add_period(period);

        Ok(manifest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeline_merges_implicit_and_explicit_repeats() {
        // Chunk 0: explicit t=0, d=20_000_000
        // Chunk 1: same d=20_000_000, implicit t & n -> merges into repeat=1
        // Chunk 2: d=20_000_000, r=3 (means 3 segments -> 2 extra repeats) -> merges into repeat=4
        // Chunk 3: d=10_000_000 -> flushes previous (n=1, d=20M, r=4, t=0) and starts new (n=6, d=10M, r=0, t=100M)
        let stream_index = XmlNode::new("StreamIndex")
            .with_child(
                XmlNode::new("c")
                    .with_attr("t", "0")
                    .with_attr("d", "20000000"),
            )
            .with_child(XmlNode::new("c").with_attr("d", "20000000"))
            .with_child(
                XmlNode::new("c")
                    .with_attr("d", "20000000")
                    .with_attr("r", "3"),
            )
            .with_child(XmlNode::new("c").with_attr("d", "10000000"));

        let timeline = create_timeline(&stream_index);
        assert_eq!(timeline.elements.len(), 2);
        assert_eq!(
            timeline.elements[0],
            TimelineElement {
                number: 1,
                duration: 20_000_000,
                repeat: 4,
                time: 0,
            }
        );
        assert_eq!(
            timeline.elements[1],
            TimelineElement {
                number: 6,
                duration: 10_000_000,
                repeat: 0,
                time: 100_000_000,
            }
        );
        assert_eq!(timeline.total_length, 110_000_000);
    }

    #[test]
    fn timeline_infers_duration_from_next_chunk_t() {
        let stream_index = XmlNode::new("StreamIndex")
            .with_child(XmlNode::new("c").with_attr("t", "1000"))
            .with_child(XmlNode::new("c").with_attr("t", "3500").with_attr("d", "2500"));

        let timeline = create_timeline(&stream_index);
        assert_eq!(timeline.elements.len(), 1);
        assert_eq!(
            timeline.elements[0],
            TimelineElement {
                number: 1,
                duration: 2500,
                repeat: 1,
                time: 1000,
            }
        );
    }

    #[test]
    fn parses_live_manifest_with_video_and_audio_stream_indexes() {
        let video_stream = XmlNode::new("StreamIndex")
            .with_attr("Type", "video")
            .with_attr("Name", "video")
            .with_attr("Url", "QualityLevels({bitrate})/Fragments(video={start time})")
            .with_child(
                XmlNode::new("QualityLevel")
                    .with_attr("Bitrate", "2500000")
                    .with_attr("FourCC", "H264")
                    .with_attr("MaxWidth", "1920")
                    .with_attr("MaxHeight", "1080")
                    .with_attr("Width", "1280")
                    .with_attr("Height", "720")
                    .with_attr("CodecPrivateData", "0000000167"),
            )
            .with_child(XmlNode::new("c").with_attr("t", "0").with_attr("d", "20000000"));

        let audio_stream = XmlNode::new("StreamIndex")
            .with_attr("Type", "audio")
            .with_attr("Language", "eng")
            .with_attr("TimeScale", "48000")
            .with_attr("Url", "QualityLevels({bitrate})/Fragments(audio={start time})")
            .with_child(
                XmlNode::new("QualityLevel")
                    .with_attr("Bitrate", "128000")
                    .with_attr("FourCC", "AACL")
                    .with_attr("Channels", "2")
                    .with_attr("SamplingRate", "48000")
                    .with_attr("BitsPerSample", "16")
                    .with_attr("PacketSize", "4")
                    .with_attr("AudioTag", "255"),
            )
            .with_child(XmlNode::new("c").with_attr("t", "0").with_attr("d", "96000"));

        let empty_stream = XmlNode::new("StreamIndex")
            .with_attr("Type", "text")
            .with_attr("Url", "");

        let root = XmlNode::new("SmoothStreamingMedia")
            .with_attr("Duration", "600000000")
            .with_attr("DVRWindowLength", "120000000")
            .with_attr("IsLive", "TRUE")
            .with_child(video_stream)
            .with_child(audio_stream)
            .with_child(empty_stream);

        let parser = ManifestParser::new(root, "https://cdn.example.com/live/Manifest");
        let manifest = parser.parse().expect("manifest should parse");

        assert_eq!(manifest.playlist_url, "https://cdn.example.com/live/");
        assert!(manifest.is_live());
        assert_eq!(manifest.duration, vlc_tick_from_sec(60));
        assert_eq!(manifest.time_shift_buffer_depth, vlc_tick_from_sec(12));
        assert_eq!(manifest.periods.len(), 1);

        let period = &manifest.periods[0];
        assert_eq!(period.duration, vlc_tick_from_sec(60));
        // Empty Url stream had no QualityLevels and must be omitted.
        assert_eq!(period.adaptation_sets.len(), 2);

        let vset = &period.adaptation_sets[0];
        assert_eq!(vset.id, 1);
        assert_eq!(vset.description, "video");
        assert_eq!(vset.representations.len(), 1);
        let vrep = &vset.representations[0];
        assert_eq!(vrep.id, "1");
        assert_eq!(vrep.bandwidth, 2_500_000);
        assert_eq!(vrep.width, 1920);
        assert_eq!(vrep.height, 1080);
        assert_eq!(vrep.codecs, vec!["H264".to_string()]);
        assert_eq!(
            vrep.codec_parameters.fourcc,
            VlcFourcc::from_bytes(*b"H264")
        );
        let vinit = vrep.initialisation_segment.as_ref().unwrap();
        assert_eq!(vinit.track_id, 1);
        assert_eq!(vinit.width, 1920);
        assert_eq!(vinit.height, 1080);
        assert_eq!(vinit.source_url, FORGED_INIT_SEGMENT_URL);
        assert_eq!(vinit.language, None);

        let aset = &period.adaptation_sets[1];
        assert_eq!(aset.id, 2);
        assert_eq!(aset.lang, "eng");
        assert_eq!(aset.timescale, Some(Timescale::new(48_000)));
        let arep = &aset.representations[0];
        assert_eq!(arep.codec_parameters.channels, 2);
        assert_eq!(arep.codec_parameters.sampling_rate, 48_000);
        assert_eq!(arep.codec_parameters.bits_per_sample, 16);
        assert_eq!(arep.codec_parameters.packet_size, 4);
        assert_eq!(arep.codec_parameters.audio_tag, 255);
        let ainit = arep.initialisation_segment.as_ref().unwrap();
        assert_eq!(ainit.track_id, 2);
        assert_eq!(ainit.language.as_deref(), Some("eng"));
    }

    #[test]
    fn directory_path_and_integer_parsing_match_vlc_helpers() {
        assert_eq!(get_directory_path("http://host/a/b/Manifest"), "http://host/a/b");
        assert_eq!(get_directory_path("Manifest"), "Manifest");
        assert_eq!(parse_integer_u64("  42abc"), 42);
        assert_eq!(parse_integer_u64("invalid"), 0);
        assert_eq!(parse_integer_i64(" -125"), -125);
        assert_eq!(parse_integer_i64("-"), 0);
        assert_eq!(Timescale::new(0).to_time(12345), 0);
        assert_eq!(Timescale::new(10_000_000).to_time(5_000_000), vlc_tick_from_ms(500));
    }
}
