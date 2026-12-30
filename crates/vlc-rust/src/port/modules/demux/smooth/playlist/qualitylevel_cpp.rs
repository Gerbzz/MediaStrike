//! Pure-Rust port of `videolan/vlc` `modules/demux/smooth/playlist/QualityLevel.cpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/smooth/playlist/QualityLevel.cpp` (and `QualityLevel.hpp` declarations)
//! - Copyright (C) 2015 - VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements Smooth Streaming [`QualityLevel`] playlist representation
//! metadata, [`SmoothCodecDescription`] construction from [`CodecParameters`], stream
//! format identification (`MP4`), initialization segment lookup, and `{start time}` /
//! `{start_time}` / `{bitrate}` / `{Bitrate}` segment template contextualization.

use std::fmt;

use crate::prelude::*;

/// FourCC constants used when mapping Smooth Streaming codec parameters to `EsFormat`.
const FOURCC_AVC1: VlcFourcc = VlcFourcc::from_bytes(*b"AVC1");
const FOURCC_AVCB: VlcFourcc = VlcFourcc::from_bytes(*b"AVCB");
const FOURCC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"H264");
const FOURCC_H264_LOWER: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
const FOURCC_WVC1: VlcFourcc = VlcFourcc::from_bytes(*b"WVC1");
const FOURCC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
const FOURCC_TTML: VlcFourcc = VlcFourcc::from_bytes(*b"TTML");
const FOURCC_AACL: VlcFourcc = VlcFourcc::from_bytes(*b"AACL");
const FOURCC_WMAP: VlcFourcc = VlcFourcc::from_bytes(*b"WMAP");
const FOURCC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
const FOURCC_WMA2: VlcFourcc = VlcFourcc::from_bytes(*b"WMA2");

/// Adaptive stream container format (`adaptive::StreamFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamFormatType {
    #[default]
    Unsupported,
    Mpeg2Ts,
    Mp4,
    WebM,
    Ogg,
    WebVtt,
    Ttml,
    PackedAac,
    PackedMp3,
    PackedAc3,
    Unknown,
}

/// Wrapper mirroring `adaptive::StreamFormat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct StreamFormat {
    format_type: StreamFormatType,
}

impl StreamFormat {
    pub const PEEK_SIZE: usize = 4096;

    pub const fn new(format_type: StreamFormatType) -> Self {
        Self { format_type }
    }

    pub const fn format_type(self) -> StreamFormatType {
        self.format_type
    }

    pub fn as_str(self) -> &'static str {
        match self.format_type {
            StreamFormatType::Unsupported => "unsupported",
            StreamFormatType::Mpeg2Ts => "mp2t",
            StreamFormatType::Mp4 => "mp4",
            StreamFormatType::WebM => "webm",
            StreamFormatType::Ogg => "ogg",
            StreamFormatType::WebVtt => "webvtt",
            StreamFormatType::Ttml => "ttml",
            StreamFormatType::PackedAac => "aac",
            StreamFormatType::PackedMp3 => "mp3",
            StreamFormatType::PackedAc3 => "ac3",
            StreamFormatType::Unknown => "unknown",
        }
    }
}

impl fmt::Display for StreamFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Audio stream fields within [`EsFormat`] (`audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub channels: u16,
    pub rate: u32,
    pub bits_per_sample: u16,
    pub block_align: u16,
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub bitrate: u32,
    pub audio: AudioFormat,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            original_fourcc: VlcFourcc::default(),
            bitrate: 0,
            audio: AudioFormat::default(),
            extra: Vec::new(),
        }
    }
}

impl EsFormat {
    pub fn init(&mut self, category: EsCategory, codec: VlcFourcc) {
        self.category = category;
        self.codec = codec;
        self.original_fourcc = VlcFourcc::default();
        self.bitrate = 0;
        self.audio = AudioFormat::default();
        self.extra.clear();
    }
}

/// Windows `WAVEFORMATEX` header fields used by Smooth Streaming audio tracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WaveFormatEx {
    pub format_tag: u16,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
    pub cb_size: u16,
}

/// Smooth Streaming codec metadata (`smooth::playlist::CodecParameters`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CodecParameters {
    pub extradata: Vec<u8>,
    pub formatex: WaveFormatEx,
    pub fourcc: VlcFourcc,
    pub es_type: EsCategory,
}

impl CodecParameters {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_fourcc(&mut self, fcc: &str) {
        let bytes = fcc.as_bytes();
        if bytes.len() == 4 {
            let fourcc = VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            self.fourcc = fourcc;
            self.es_type = match fourcc {
                FOURCC_AVC1 | FOURCC_AVCB | FOURCC_H264 | FOURCC_WVC1 => EsCategory::Video,
                FOURCC_TTML => EsCategory::Spu,
                FOURCC_AACL | FOURCC_WMAP | _ => EsCategory::Audio,
            };
        }
    }

    pub fn set_codec_private_data(&mut self, hex_extra: &str) -> VlcResult<()> {
        self.extradata = decode_hex_bytes(hex_extra)?;
        Ok(())
    }

    pub fn set_wave_format_ex(&mut self, hex_waveformat: &str) -> VlcResult<()> {
        let decoded = decode_hex_bytes(hex_waveformat)?;
        self.from_wave_format_ex(&decoded);
        Ok(())
    }

    pub fn set_channels(&mut self, channels: u16) {
        self.formatex.channels = channels;
    }

    pub fn set_packet_size(&mut self, packet_size: u16) {
        self.formatex.block_align = packet_size;
    }

    pub fn set_sampling_rate(&mut self, rate: u32) {
        self.formatex.samples_per_sec = rate;
    }

    pub fn set_bits_per_sample(&mut self, bits: u16) {
        self.formatex.bits_per_sample = bits;
    }

    pub fn set_audio_tag(&mut self, tag: u16) {
        self.formatex.format_tag = tag;
        self.fourcc = wf_tag_to_fourcc(tag);
    }

    pub fn from_wave_format_ex(&mut self, data: &[u8]) {
        const WAVEFORMATEX_SIZE: usize = 18;
        if data.len() < WAVEFORMATEX_SIZE {
            return;
        }
        let format_tag = u16::from_le_bytes([data[0], data[1]]);
        self.formatex.format_tag = format_tag;
        self.fourcc = wf_tag_to_fourcc(format_tag);
        self.formatex.channels = u16::from_le_bytes([data[2], data[3]]);
        self.formatex.samples_per_sec = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
        self.formatex.avg_bytes_per_sec =
            u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
        self.formatex.block_align = u16::from_le_bytes([data[12], data[13]]);
        self.formatex.bits_per_sample = u16::from_le_bytes([data[14], data[15]]);
        let raw_cb_size = u16::from_le_bytes([data[16], data[17]]);

        if data.len() > WAVEFORMATEX_SIZE {
            let remaining = data.len() - WAVEFORMATEX_SIZE;
            let copy_len = remaining.min(raw_cb_size as usize);
            self.formatex.cb_size = copy_len as u16;
            if copy_len > 0 {
                self.extradata = data[WAVEFORMATEX_SIZE..WAVEFORMATEX_SIZE + copy_len].to_vec();
            }
        } else {
            self.formatex.cb_size = raw_cb_size;
        }
        self.es_type = EsCategory::Audio;
    }

    /// Initializes and populates `fmt` according to `CodecParameters::initAndFillEsFmt`.
    pub fn init_and_fill_es_fmt(&self, fmt: &mut EsFormat) {
        fmt.init(self.es_type, self.fourcc);
        fmt.original_fourcc = fmt.codec;
        match fmt.category {
            EsCategory::Video => {
                if fmt.codec == FOURCC_AVC1 || fmt.codec == FOURCC_AVCB || fmt.codec == FOURCC_H264
                {
                    fmt.codec = FOURCC_H264_LOWER;
                } else if fmt.codec == FOURCC_WVC1 {
                    fmt.codec = FOURCC_VC1;
                }
                if !self.extradata.is_empty() {
                    fmt.extra = self.extradata.clone();
                }
            }
            EsCategory::Audio => {
                fmt.audio.channels = self.formatex.channels;
                fmt.audio.rate = self.formatex.samples_per_sec;
                fmt.audio.bits_per_sample = self.formatex.bits_per_sample;
                fmt.audio.block_align = self.formatex.block_align;
                fmt.bitrate = self.formatex.avg_bytes_per_sec.saturating_mul(8);
                if !self.extradata.is_empty() {
                    fmt.extra = self.extradata.clone();
                }
            }
            EsCategory::Spu | EsCategory::Unknown | EsCategory::Data => {}
        }
    }
}

fn decode_hex_bytes(hex: &str) -> VlcResult<Vec<u8>> {
    let bytes = hex.as_bytes();
    let count = bytes.len() / 2;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let pair = std::str::from_utf8(&bytes[i * 2..i * 2 + 2])
            .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in hex data: {e}")))?;
        let val = u8::from_str_radix(pair, 16)
            .map_err(|e| VlcError::InvalidArg(format!("invalid hex byte '{pair}': {e}")))?;
        out.push(val);
    }
    Ok(out)
}

fn wf_tag_to_fourcc(tag: u16) -> VlcFourcc {
    match tag {
        0x00FF | 0x1610 => FOURCC_MP4A,
        0x0161 | 0x0162 => FOURCC_WMA2,
        _ => VlcFourcc::default(),
    }
}

/// Base codec description wrapper (`adaptive::playlist::CodecDescription`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CodecDescription {
    pub fmt: EsFormat,
}

impl CodecDescription {
    pub fn fmt(&self) -> &EsFormat {
        &self.fmt
    }
}

/// Smooth Streaming codec description (`smooth::playlist::SmoothCodecDescription`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SmoothCodecDescription {
    pub base: CodecDescription,
}

impl SmoothCodecDescription {
    /// Port of `SmoothCodecDescription::SmoothCodecDescription(const CodecParameters &params)`.
    pub fn new(params: &CodecParameters) -> Self {
        let mut fmt = EsFormat::default();
        params.init_and_fill_es_fmt(&mut fmt);
        Self {
            base: CodecDescription { fmt },
        }
    }

    pub fn fmt(&self) -> &EsFormat {
        self.base.fmt()
    }
}

/// Initialization segment descriptor (`adaptive::playlist::InitSegment`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InitSegment {
    pub source_url: String,
}

impl InitSegment {
    pub fn new(source_url: impl Into<String>) -> Self {
        Self {
            source_url: source_url.into(),
        }
    }
}

/// Element inside a [`SegmentTimeline`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SegmentTimelineElement {
    pub t: u64,
    pub d: u64,
    pub r: u64,
    pub number: u64,
}

/// Scaled media timeline (`adaptive::playlist::SegmentTimeline`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SegmentTimeline {
    pub elements: Vec<SegmentTimelineElement>,
}

impl SegmentTimeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_element(&mut self, number: u64, d: u64, r: u64, t: u64) {
        self.elements.push(SegmentTimelineElement { t, d, r, number });
    }

    /// Returns the scaled playback timestamp for `number` (`getScaledPlaybackTimeByElementNumber`).
    pub fn get_scaled_playback_time_by_element_number(&self, number: usize) -> u64 {
        let target = number as u64;
        for el in &self.elements {
            let end_num = el.number.saturating_add(el.r);
            if target >= el.number && target <= end_num {
                let offset = target - el.number;
                return el.t.saturating_add(offset.saturating_mul(el.d));
            }
        }
        0
    }
}

/// Segment URL template (`adaptive::playlist::SegmentTemplate`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SegmentTemplate {
    pub timeline: Option<SegmentTimeline>,
}

impl SegmentTemplate {
    pub fn new(timeline: Option<SegmentTimeline>) -> Self {
        Self { timeline }
    }

    /// Port of `SegmentTemplate::inheritSegmentTimeline()`.
    pub fn inherit_segment_timeline(&self) -> Option<&SegmentTimeline> {
        self.timeline.as_ref()
    }
}

/// Adaptation set context passed to [`QualityLevel::new`] (`adaptive::playlist::BaseAdaptationSet`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BaseAdaptationSet {
    pub id: String,
    pub init_segment: Option<InitSegment>,
}

impl BaseAdaptationSet {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            init_segment: None,
        }
    }
}

/// Smooth Streaming quality level (`smooth::playlist::QualityLevel`),
/// inheriting `BaseRepresentation` and `Initializable<InitSegment>`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct QualityLevel {
    adaptation_set: Option<BaseAdaptationSet>,
    bandwidth: u64,
    codecs: Vec<String>,
    base_init_segment: Option<InitSegment>,
    initialisation_segment: Option<InitSegment>,
    codec_parameters: CodecParameters,
}

impl QualityLevel {
    /// Port of `QualityLevel::QualityLevel(BaseAdaptationSet *set)`.
    pub fn new(adaptation_set: Option<BaseAdaptationSet>) -> Self {
        let base_init_segment = adaptation_set
            .as_ref()
            .and_then(|set| set.init_segment.clone());
        Self {
            adaptation_set,
            bandwidth: 0,
            codecs: Vec::new(),
            base_init_segment,
            initialisation_segment: None,
            codec_parameters: CodecParameters::new(),
        }
    }

    pub fn adaptation_set(&self) -> Option<&BaseAdaptationSet> {
        self.adaptation_set.as_ref()
    }

    pub fn get_bandwidth(&self) -> u64 {
        self.bandwidth
    }

    pub fn set_bandwidth(&mut self, bandwidth: u64) {
        self.bandwidth = bandwidth;
    }

    pub fn codecs(&self) -> &[String] {
        &self.codecs
    }

    pub fn add_codec(&mut self, codec: impl Into<String>) {
        self.codecs.push(codec.into());
    }

    pub fn set_initialisation_segment(&mut self, init_segment: Option<InitSegment>) {
        self.initialisation_segment = init_segment;
    }

    pub fn set_base_init_segment(&mut self, init_segment: Option<InitSegment>) {
        self.base_init_segment = init_segment;
    }

    /// Port of `StreamFormat QualityLevel::getStreamFormat() const`.
    pub fn get_stream_format(&self) -> StreamFormat {
        StreamFormat::new(StreamFormatType::Mp4)
    }

    /// Port of `CodecDescription * QualityLevel::makeCodecDescription(const std::string &) const`.
    pub fn make_codec_description(&self, _codec: &str) -> SmoothCodecDescription {
        SmoothCodecDescription::new(&self.codec_parameters)
    }

    /// Port of `InitSegment * QualityLevel::getInitSegment() const`.
    pub fn get_init_segment(&self) -> Option<&InitSegment> {
        if let Some(ref init) = self.initialisation_segment {
            Some(init)
        } else {
            self.base_init_segment.as_ref()
        }
    }

    /// Port of `QualityLevel::contextualize(size_t number, const std::string &component, const SegmentTemplate *templ) const`.
    pub fn contextualize(
        &self,
        number: usize,
        component: &str,
        templ: Option<&SegmentTemplate>,
    ) -> String {
        let mut ret = component.to_string();

        let Some(templ) = templ else {
            return ret;
        };

        let start_pos = ret.find("{start time}").or_else(|| ret.find("{start_time}"));
        if let Some(pos) = start_pos {
            if let Some(tl) = templ.inherit_segment_timeline() {
                let ts = tl.get_scaled_playback_time_by_element_number(number);
                let replacement = ts.to_string();
                ret.replace_range(pos..pos + "{start_time}".len(), &replacement);
            }
        }

        let bitrate_pos = ret.find("{bitrate}").or_else(|| ret.find("{Bitrate}"));
        if let Some(pos) = bitrate_pos {
            let replacement = self.get_bandwidth().to_string();
            ret.replace_range(pos..pos + "{bitrate}".len(), &replacement);
        }

        ret
    }

    /// Port of `const CodecParameters & QualityLevel::getCodecParameters() const`.
    pub fn get_codec_parameters(&self) -> &CodecParameters {
        &self.codec_parameters
    }

    /// Port of `void QualityLevel::setCodecParameters(const CodecParameters &c)`.
    pub fn set_codec_parameters(&mut self, c: CodecParameters) {
        self.codec_parameters = c;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_format_and_init_segment_fallback() {
        let mut set = BaseAdaptationSet::new("video");
        set.init_segment = Some(InitSegment::new("base/init.mp4"));

        let mut ql = QualityLevel::new(Some(set));
        assert_eq!(ql.get_stream_format(), StreamFormat::new(StreamFormatType::Mp4));
        assert_eq!(
            ql.get_init_segment().map(|s| s.source_url.as_str()),
            Some("base/init.mp4")
        );

        ql.set_initialisation_segment(Some(InitSegment::new("ql/init.mp4")));
        assert_eq!(
            ql.get_init_segment().map(|s| s.source_url.as_str()),
            Some("ql/init.mp4")
        );
    }

    #[test]
    fn contextualize_replaces_placeholders_and_respects_missing_template() {
        let mut tl = SegmentTimeline::new();
        tl.add_element(0, 20_000_000, 3, 100_000_000);
        let templ = SegmentTemplate::new(Some(tl));

        let mut ql = QualityLevel::new(None);
        ql.set_bandwidth(2_962_000);

        let url = "QualityLevels({bitrate})/Fragments(video={start time})";
        assert_eq!(ql.contextualize(2, url, None), url);
        assert_eq!(
            ql.contextualize(2, url, Some(&templ)),
            "QualityLevels(2962000)/Fragments(video=140000000)"
        );

        let alt_url = "QualityLevels({Bitrate})/Fragments(audio={start_time})";
        assert_eq!(
            ql.contextualize(1, alt_url, Some(&templ)),
            "QualityLevels(2962000)/Fragments(audio=120000000)"
        );
    }

    #[test]
    fn codec_parameters_and_smooth_codec_description() {
        let mut params = CodecParameters::new();
        params.set_fourcc("AVC1");
        params.set_codec_private_data("000000016742").unwrap();

        let mut ql = QualityLevel::new(None);
        ql.set_codec_parameters(params);

        let desc = ql.make_codec_description("avc1");
        let fmt = desc.fmt();
        assert_eq!(fmt.category, EsCategory::Video);
        assert_eq!(fmt.original_fourcc, FOURCC_AVC1);
        assert_eq!(fmt.codec, FOURCC_H264_LOWER);
        assert_eq!(fmt.extra, vec![0x00, 0x00, 0x00, 0x01, 0x67, 0x42]);
        assert_eq!(ql.get_codec_parameters().fourcc, FOURCC_AVC1);
    }
}
