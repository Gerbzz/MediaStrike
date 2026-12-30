//! Pure-Rust port of `modules/demux/smooth/playlist/QualityLevel.hpp` from `videolan/vlc`.
//!
//! Copyright (C) 2015 - VideoLAN Authors (upstream C++ header & implementation).
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later, matching `videolan/vlc` provenance.

use std::fmt;

use crate::prelude::*;

/// FourCC constants used by Smooth Streaming codec parameters and ES format mapping.
pub const FOURCC_AVC1: VlcFourcc = VlcFourcc::from_bytes(*b"AVC1");
pub const FOURCC_AVCB: VlcFourcc = VlcFourcc::from_bytes(*b"AVCB");
pub const FOURCC_H264_UPPER: VlcFourcc = VlcFourcc::from_bytes(*b"H264");
pub const FOURCC_WVC1: VlcFourcc = VlcFourcc::from_bytes(*b"WVC1");
pub const FOURCC_TTML: VlcFourcc = VlcFourcc::from_bytes(*b"TTML");
pub const FOURCC_AACL: VlcFourcc = VlcFourcc::from_bytes(*b"AACL");
pub const FOURCC_WMAP: VlcFourcc = VlcFourcc::from_bytes(*b"WMAP");

pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
pub const VLC_CODEC_WMAP: VlcFourcc = VlcFourcc::from_bytes(*b"WMAP");
pub const VLC_CODEC_WMA2: VlcFourcc = VlcFourcc::from_bytes(*b"WMA2");
pub const VLC_CODEC_WMAL: VlcFourcc = VlcFourcc::from_bytes(*b"WMAL");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");

/// Packed size of `WAVEFORMATEX` header in bytes.
pub const WAVEFORMATEX_SIZE: usize = 18;

/// Adaptive `StreamFormat::Type` mirror (`modules/demux/adaptive/StreamFormat.hpp`).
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

/// Adaptive `StreamFormat` mirror (`modules/demux/adaptive/StreamFormat.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct StreamFormat {
    kind: StreamFormatType,
}

impl StreamFormat {
    /// Minimum peek buffer size required for stream format detection.
    pub const PEEK_SIZE: usize = 4096;

    pub const fn new(kind: StreamFormatType) -> Self {
        Self { kind }
    }

    pub const fn kind(self) -> StreamFormatType {
        self.kind
    }

    pub fn as_str(self) -> &'static str {
        match self.kind {
            StreamFormatType::Unsupported => "Unsupported",
            StreamFormatType::Mpeg2Ts => "TS",
            StreamFormatType::Mp4 => "MP4",
            StreamFormatType::WebM => "WebM",
            StreamFormatType::Ogg => "Ogg",
            StreamFormatType::WebVtt => "WebVTT",
            StreamFormatType::Ttml => "TTML",
            StreamFormatType::PackedAac => "PackedAAC",
            StreamFormatType::PackedMp3 => "PackedMP3",
            StreamFormatType::PackedAc3 => "PackedAC3",
            StreamFormatType::Unknown => "Unknown",
        }
    }
}

impl fmt::Display for StreamFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl From<StreamFormatType> for StreamFormat {
    fn from(kind: StreamFormatType) -> Self {
        Self::new(kind)
    }
}

/// Windows/RIFF `WAVEFORMATEX` header fields (`CodecParameters.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WaveFormatEx {
    pub w_format_tag: u16,
    pub n_channels: u16,
    pub n_samples_per_sec: u32,
    pub n_avg_bytes_per_sec: u32,
    pub n_block_align: u16,
    pub w_bits_per_sample: u16,
    pub cb_size: u16,
}

/// Audio subset of `es_format_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EsAudioFormat {
    pub i_channels: u16,
    pub i_rate: u32,
    pub i_bits_per_sample: u16,
    pub i_block_align: u16,
}

/// Video subset of `es_format_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct EsVideoFormat {
    pub i_width: u32,
    pub i_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
}

/// Safe pure-Rust representation of VLC's `es_format_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub i_original_fourcc: VlcFourcc,
    pub i_bitrate: u32,
    pub audio: EsAudioFormat,
    pub video: EsVideoFormat,
    pub extra: Vec<u8>,
    pub psz_description: Option<String>,
    pub psz_language: Option<String>,
}

impl EsFormat {
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            i_cat: cat,
            i_codec: codec,
            i_original_fourcc: VlcFourcc::default(),
            i_bitrate: 0,
            audio: EsAudioFormat::default(),
            video: EsVideoFormat::default(),
            extra: Vec::new(),
            psz_description: None,
            psz_language: None,
        }
    }
}

/// Maps a RIFF WAVE format tag (`wFormatTag`) to a VLC FourCC.
pub fn wf_tag_to_fourcc(tag: u16) -> VlcFourcc {
    match tag {
        0x0001 => VLC_CODEC_S16L,
        0x0050 | 0x0055 => VLC_CODEC_MPGA,
        0x00FF | 0x1600 | 0x1610 => VLC_CODEC_MP4A,
        0x0161 => VLC_CODEC_WMA2,
        0x0162 => VLC_CODEC_WMAP,
        0x0163 => VLC_CODEC_WMAL,
        0x2000 => VLC_CODEC_A52,
        _ => VlcFourcc::default(),
    }
}

fn hex_decode(hex: &str) -> Vec<u8> {
    let bytes = hex.as_bytes();
    let count = bytes.len() / 2;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let pair = &bytes[i * 2..i * 2 + 2];
        let val = std::str::from_utf8(pair)
            .ok()
            .and_then(|s| u8::from_str_radix(s, 16).ok())
            .unwrap_or(0);
        out.push(val);
    }
    out
}

/// Port of `smooth::playlist::CodecParameters` (`modules/demux/smooth/playlist/CodecParameters.hpp`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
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
        let b = fcc.as_bytes();
        if b.len() == 4 {
            let code = VlcFourcc::from_bytes([b[0], b[1], b[2], b[3]]);
            self.fourcc = code;
            self.es_type = if code == FOURCC_AVC1
                || code == FOURCC_AVCB
                || code == FOURCC_H264_UPPER
                || code == FOURCC_WVC1
            {
                EsCategory::Video
            } else if code == FOURCC_TTML {
                EsCategory::Spu
            } else {
                EsCategory::Audio
            };
        }
    }

    pub fn set_wave_format_ex(&mut self, waveformat: &str) {
        let decoded = hex_decode(waveformat);
        self.from_wave_format_ex(&decoded);
    }

    pub fn set_codec_private_data(&mut self, extra: &str) {
        self.extradata = hex_decode(extra);
    }

    pub fn set_channels(&mut self, channels: u16) {
        self.formatex.n_channels = channels;
    }

    pub fn set_packet_size(&mut self, packet_size: u16) {
        self.formatex.n_block_align = packet_size;
    }

    pub fn set_sampling_rate(&mut self, rate: u32) {
        self.formatex.n_samples_per_sec = rate;
    }

    pub fn set_bits_per_sample(&mut self, bits_per_sample: u16) {
        self.formatex.w_bits_per_sample = bits_per_sample;
    }

    pub fn set_audio_tag(&mut self, tag: u16) {
        self.formatex.w_format_tag = tag;
        self.fourcc = wf_tag_to_fourcc(tag);
    }

    pub fn init_and_fill_es_fmt(&self, fmt: &mut EsFormat) {
        *fmt = EsFormat::init(self.es_type, self.fourcc);
        fmt.i_original_fourcc = fmt.i_codec;

        match fmt.i_cat {
            EsCategory::Video => {
                if fmt.i_codec == FOURCC_AVC1
                    || fmt.i_codec == FOURCC_AVCB
                    || fmt.i_codec == FOURCC_H264_UPPER
                {
                    fmt.i_codec = VLC_CODEC_H264;
                } else if fmt.i_codec == FOURCC_WVC1 {
                    fmt.i_codec = VLC_CODEC_VC1;
                }
                if !self.extradata.is_empty() {
                    fmt.extra = self.extradata.clone();
                }
            }
            EsCategory::Audio => {
                fmt.audio.i_channels = self.formatex.n_channels;
                fmt.audio.i_rate = self.formatex.n_samples_per_sec;
                fmt.audio.i_bits_per_sample = self.formatex.w_bits_per_sample;
                fmt.audio.i_block_align = self.formatex.n_block_align;
                fmt.i_bitrate = self.formatex.n_avg_bytes_per_sec.saturating_mul(8);
                if !self.extradata.is_empty() {
                    fmt.extra = self.extradata.clone();
                }
            }
            EsCategory::Spu | EsCategory::Unknown | EsCategory::Data => {}
        }
    }

    fn from_wave_format_ex(&mut self, data: &[u8]) {
        if data.len() < WAVEFORMATEX_SIZE {
            return;
        }
        let w_format_tag = u16::from_le_bytes([data[0], data[1]]);
        self.formatex.w_format_tag = w_format_tag;
        self.fourcc = wf_tag_to_fourcc(w_format_tag);
        self.formatex.n_channels = u16::from_le_bytes([data[2], data[3]]);
        self.formatex.n_samples_per_sec = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
        self.formatex.n_avg_bytes_per_sec =
            u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
        self.formatex.n_block_align = u16::from_le_bytes([data[12], data[13]]);
        self.formatex.w_bits_per_sample = u16::from_le_bytes([data[14], data[15]]);
        let mut cb_size = u16::from_le_bytes([data[16], data[17]]);

        if data.len() > WAVEFORMATEX_SIZE {
            let avail = data.len() - WAVEFORMATEX_SIZE;
            let clamped = avail.min(cb_size as usize);
            cb_size = clamped as u16;
            if clamped > 0 {
                self.extradata = data[WAVEFORMATEX_SIZE..WAVEFORMATEX_SIZE + clamped].to_vec();
            }
        }
        self.formatex.cb_size = cb_size;
        self.es_type = EsCategory::Audio;
    }

    #[allow(dead_code)]
    fn from_video_info_header(&mut self, _data: &[u8]) {
        self.es_type = EsCategory::Video;
    }
}

/// Trait mirror of `adaptive::playlist::CodecDescription`.
pub trait CodecDescription {
    fn get_fmt(&self) -> &EsFormat;
    fn get_fmt_mut(&mut self) -> &mut EsFormat;

    fn set_dimensions(&mut self, width: u32, height: u32) {
        let fmt = self.get_fmt_mut();
        fmt.video.i_width = width;
        fmt.video.i_height = height;
    }

    fn set_description(&mut self, desc: &str) {
        self.get_fmt_mut().psz_description = Some(desc.to_owned());
    }

    fn set_language(&mut self, lang: &str) {
        self.get_fmt_mut().psz_language = Some(lang.to_owned());
    }

    fn set_aspect_ratio(&mut self, sar: VlcRational) {
        let fmt = self.get_fmt_mut();
        fmt.video.i_sar_num = sar.num;
        fmt.video.i_sar_den = sar.den;
    }

    fn set_frame_rate(&mut self, rate: VlcRational) {
        let fmt = self.get_fmt_mut();
        fmt.video.i_frame_rate = rate.num;
        fmt.video.i_frame_rate_base = rate.den;
    }

    fn set_sample_rate(&mut self, rate: u32) {
        self.get_fmt_mut().audio.i_rate = rate;
    }

    fn set_channels_count(&mut self, channels: u16) {
        self.get_fmt_mut().audio.i_channels = channels;
    }
}

/// Port of `smooth::playlist::SmoothCodecDescription` (`QualityLevel.hpp` lines 43–48).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SmoothCodecDescription {
    pub fmt: EsFormat,
}

impl SmoothCodecDescription {
    pub fn new(params: &CodecParameters) -> Self {
        let mut fmt = EsFormat::default();
        params.init_and_fill_es_fmt(&mut fmt);
        Self { fmt }
    }
}

impl CodecDescription for SmoothCodecDescription {
    fn get_fmt(&self) -> &EsFormat {
        &self.fmt
    }

    fn get_fmt_mut(&mut self) -> &mut EsFormat {
        &mut self.fmt
    }
}

/// Mirror of `adaptive::playlist::InitSegment` (`Initializable<InitSegment>`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InitSegment {
    pub source_url: String,
    pub byte_range: Option<(u64, u64)>,
}

impl InitSegment {
    pub fn new(source_url: impl Into<String>) -> Self {
        Self {
            source_url: source_url.into(),
            byte_range: None,
        }
    }

    pub fn with_range(mut self, start: u64, end: u64) -> Self {
        self.byte_range = Some((start, end));
        self
    }
}

/// Mirror of a single timeline element (`S`) inside `SegmentTimeline`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TimelineElement {
    pub start_time: u64,
    pub duration: u64,
    pub repeat_count: u64,
}

/// Mirror of `adaptive::playlist::SegmentTimeline` for template `{start_time}` resolution.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentTimeline {
    pub timescale: u64,
    pub elements: Vec<TimelineElement>,
}

impl SegmentTimeline {
    pub fn new(timescale: u64) -> Self {
        Self {
            timescale,
            elements: Vec::new(),
        }
    }

    pub fn add_element(&mut self, start_time: u64, duration: u64, repeat_count: u64) {
        self.elements.push(TimelineElement {
            start_time,
            duration,
            repeat_count,
        });
    }

    /// Mirrors `SegmentTimeline::getScaledPlaybackTimeByElementNumber(size_t number)`.
    pub fn get_scaled_playback_time_by_element_number(&self, number: usize) -> Option<u64> {
        let mut idx = number as u64;
        for el in &self.elements {
            let span = el.repeat_count.saturating_add(1);
            if idx < span {
                return Some(el.start_time.saturating_add(idx.saturating_mul(el.duration)));
            }
            idx -= span;
        }
        None
    }
}

/// Mirror of `adaptive::playlist::SegmentTemplate` passed to `QualityLevel::contextualize`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentTemplate {
    pub media_url: String,
    pub timeline: Option<SegmentTimeline>,
}

impl SegmentTemplate {
    pub fn new(media_url: impl Into<String>) -> Self {
        Self {
            media_url: media_url.into(),
            timeline: None,
        }
    }

    pub fn with_timeline(mut self, timeline: SegmentTimeline) -> Self {
        self.timeline = Some(timeline);
        self
    }

    pub fn inherit_segment_timeline(&self) -> Option<&SegmentTimeline> {
        self.timeline.as_ref()
    }
}

/// Mirror of `adaptive::playlist::BaseAdaptationSet` parent context.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseAdaptationSet {
    pub id: String,
    pub mime_type: String,
    pub language: String,
}

impl BaseAdaptationSet {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            mime_type: String::new(),
            language: String::new(),
        }
    }
}

/// Trait mirror of `adaptive::playlist::BaseRepresentation` overrides exposed by `QualityLevel`.
pub trait Representation {
    fn get_init_segment(&self) -> Option<&InitSegment>;
    fn get_stream_format(&self) -> StreamFormat;
    fn contextualize(
        &self,
        number: usize,
        component: &str,
        templ: Option<&SegmentTemplate>,
    ) -> String;
    fn make_codec_description(&self, codec: &str) -> SmoothCodecDescription;
}

/// Port of `smooth::playlist::QualityLevel` (`QualityLevel.hpp` lines 50–70).
///
/// Inherits `BaseRepresentation` and `Initializable<InitSegment>` semantics.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct QualityLevel {
    adaptation_set: Option<BaseAdaptationSet>,
    bandwidth: u64,
    codecs: Vec<String>,
    initialisation_segment: Option<InitSegment>,
    base_init_segment: Option<InitSegment>,
    codec_parameters: CodecParameters,
}

impl QualityLevel {
    /// Constructs a `QualityLevel` attached to an optional `BaseAdaptationSet`.
    pub fn new(adaptation_set: Option<BaseAdaptationSet>) -> Self {
        Self {
            adaptation_set,
            bandwidth: 0,
            codecs: Vec::new(),
            initialisation_segment: None,
            base_init_segment: None,
            codec_parameters: CodecParameters::new(),
        }
    }

    pub fn get_adaptation_set(&self) -> Option<&BaseAdaptationSet> {
        self.adaptation_set.as_ref()
    }

    pub fn get_bandwidth(&self) -> u64 {
        self.bandwidth
    }

    pub fn set_bandwidth(&mut self, bandwidth: u64) {
        self.bandwidth = bandwidth;
    }

    pub fn get_codecs(&self) -> &[String] {
        &self.codecs
    }

    pub fn add_codecs(&mut self, codec: impl Into<String>) {
        self.codecs.push(codec.into());
    }

    /// Sets the `Initializable<InitSegment>` segment on this `QualityLevel`.
    pub fn set_init_segment(&mut self, seg: Option<InitSegment>) {
        self.initialisation_segment = seg;
    }

    /// Sets the fallback `BaseRepresentation::getInitSegment()` value.
    pub fn set_base_init_segment(&mut self, seg: Option<InitSegment>) {
        self.base_init_segment = seg;
    }

    /// `InitSegment * getInitSegment() const override;`
    pub fn get_init_segment(&self) -> Option<&InitSegment> {
        self.initialisation_segment
            .as_ref()
            .or(self.base_init_segment.as_ref())
    }

    /// `StreamFormat getStreamFormat() const override;`
    pub fn get_stream_format(&self) -> StreamFormat {
        StreamFormat::new(StreamFormatType::Mp4)
    }

    /// `std::string contextualize(size_t, const std::string &, const SegmentTemplate *) const override;`
    pub fn contextualize(
        &self,
        number: usize,
        component: &str,
        templ: Option<&SegmentTemplate>,
    ) -> String {
        let mut ret = component.to_owned();
        let Some(templ) = templ else {
            return ret;
        };

        if let Some(pos) = ret.find("{start time}").or_else(|| ret.find("{start_time}")) {
            if let Some(tl) = templ.inherit_segment_timeline() {
                if let Some(pts) = tl.get_scaled_playback_time_by_element_number(number) {
                    ret.replace_range(pos..pos + "{start_time}".len(), &pts.to_string());
                }
            }
        }

        if let Some(pos) = ret.find("{bitrate}").or_else(|| ret.find("{Bitrate}")) {
            ret.replace_range(pos..pos + "{bitrate}".len(), &self.bandwidth.to_string());
        }

        ret
    }

    /// `void setCodecParameters( const CodecParameters & );`
    pub fn set_codec_parameters(&mut self, params: CodecParameters) {
        self.codec_parameters = params;
    }

    /// `const CodecParameters & getCodecParameters() const;`
    pub fn get_codec_parameters(&self) -> &CodecParameters {
        &self.codec_parameters
    }

    /// `CodecDescription * makeCodecDescription(const std::string &) const override;`
    pub fn make_codec_description(&self, _codec: &str) -> SmoothCodecDescription {
        SmoothCodecDescription::new(&self.codec_parameters)
    }

    /// Builds codec descriptions for all registered codec strings (or a single default entry).
    pub fn get_codecs_desc(&self) -> Vec<SmoothCodecDescription> {
        if self.codecs.is_empty() {
            vec![self.make_codec_description("")]
        } else {
            self.codecs
                .iter()
                .map(|c| self.make_codec_description(c))
                .collect()
        }
    }
}

impl Representation for QualityLevel {
    fn get_init_segment(&self) -> Option<&InitSegment> {
        QualityLevel::get_init_segment(self)
    }

    fn get_stream_format(&self) -> StreamFormat {
        QualityLevel::get_stream_format(self)
    }

    fn contextualize(
        &self,
        number: usize,
        component: &str,
        templ: Option<&SegmentTemplate>,
    ) -> String {
        QualityLevel::contextualize(self, number, component, templ)
    }

    fn make_codec_description(&self, codec: &str) -> SmoothCodecDescription {
        QualityLevel::make_codec_description(self, codec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_level_stream_format_and_init_segment_precedence() {
        let mut ql = QualityLevel::new(Some(BaseAdaptationSet::new("video")));
        assert_eq!(ql.get_stream_format(), StreamFormat::new(StreamFormatType::Mp4));
        assert_eq!(ql.get_stream_format().as_str(), "MP4");
        assert_eq!(StreamFormat::PEEK_SIZE, 4096);
        assert!(ql.get_init_segment().is_none());

        let base_seg = InitSegment::new("base_init.mp4");
        ql.set_base_init_segment(Some(base_seg.clone()));
        assert_eq!(ql.get_init_segment(), Some(&base_seg));

        let own_seg = InitSegment::new("own_init.mp4").with_range(0, 511);
        ql.set_init_segment(Some(own_seg.clone()));
        assert_eq!(ql.get_init_segment(), Some(&own_seg));
    }

    #[test]
    fn contextualize_substitutes_start_time_and_bitrate_variants() {
        let mut ql = QualityLevel::new(None);
        ql.set_bandwidth(2_500_000);

        let mut tl = SegmentTimeline::new(10_000_000);
        tl.add_element(1000, 20_000_000, 2); // indices 0, 1, 2
        tl.add_element(61_001_000, 15_000_000, 0); // index 3
        let templ = SegmentTemplate::new("QualityLevels({bitrate})/Fragments(video={start time})")
            .with_timeline(tl);

        assert_eq!(
            ql.contextualize(2, "QualityLevels({Bitrate})/Fragments(video={start time})", Some(&templ)),
            "QualityLevels(2500000)/Fragments(video=40001000)"
        );
        assert_eq!(
            ql.contextualize(3, "QualityLevels({bitrate})/Fragments(video={start_time})", Some(&templ)),
            "QualityLevels(2500000)/Fragments(video=61001000)"
        );
        assert_eq!(
            ql.contextualize(0, "QualityLevels({bitrate})/Fragments(video={start_time})", None),
            "QualityLevels({bitrate})/Fragments(video={start_time})"
        );
    }

    #[test]
    fn smooth_codec_description_populates_video_and_spu_formats() {
        let mut params = CodecParameters::new();
        params.set_fourcc("AVC1");
        params.set_codec_private_data("000000016742");

        let mut ql = QualityLevel::new(None);
        ql.set_codec_parameters(params);

        let mut desc = ql.make_codec_description("avc1");
        desc.set_dimensions(1920, 1080);
        desc.set_language("en");

        let fmt = desc.get_fmt();
        assert_eq!(fmt.i_cat, EsCategory::Video);
        assert_eq!(fmt.i_original_fourcc, FOURCC_AVC1);
        assert_eq!(fmt.i_codec, VLC_CODEC_H264);
        assert_eq!(fmt.extra, vec![0x00, 0x00, 0x00, 0x01, 0x67, 0x42]);
        assert_eq!(fmt.video.i_width, 1920);
        assert_eq!(fmt.video.i_height, 1080);
        assert_eq!(fmt.psz_language.as_deref(), Some("en"));

        let mut spu_params = CodecParameters::new();
        spu_params.set_fourcc("TTML");
        let spu_desc = SmoothCodecDescription::new(&spu_params);
        assert_eq!(spu_desc.get_fmt().i_cat, EsCategory::Spu);
        assert_eq!(spu_desc.get_fmt().i_codec, FOURCC_TTML);
    }

    #[test]
    fn wave_format_ex_parses_audio_parameters_and_extradata() {
        // wFormatTag=0x00FF (MP4A), nChannels=2, nSamplesPerSec=48000,
        // nAvgBytesPerSec=16000, nBlockAlign=4, wBitsPerSample=16, cbSize=2, extra=[0x11, 0x90]
        let hex = "ff00020080bb0000803e00000400100002001190";
        let mut params = CodecParameters::new();
        params.set_wave_format_ex(hex);

        let desc = SmoothCodecDescription::new(&params);
        let fmt = desc.get_fmt();
        assert_eq!(fmt.i_cat, EsCategory::Audio);
        assert_eq!(fmt.i_codec, VLC_CODEC_MP4A);
        assert_eq!(fmt.audio.i_channels, 2);
        assert_eq!(fmt.audio.i_rate, 48_000);
        assert_eq!(fmt.audio.i_block_align, 4);
        assert_eq!(fmt.audio.i_bits_per_sample, 16);
        assert_eq!(fmt.i_bitrate, 128_000);
        assert_eq!(fmt.extra, vec![0x11, 0x90]);
    }
}
