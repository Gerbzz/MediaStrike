//! Pure-Rust port of `videolan/vlc` `modules/demux/smooth/SmoothStream.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/smooth/SmoothStream.hpp`
//! - Copyright (C) 2015 - VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later), consistent with VLC.
//!
//! Declares the Smooth Streaming (`smooth`) adaptive stream specialization [`SmoothStream`]
//! and its factory [`SmoothStreamFactory`], corresponding to `smooth::SmoothStream` and
//! `smooth::SmoothStreamFactory` inheriting from `adaptive::AbstractStream` and
//! `adaptive::AbstractStreamFactory`.

use std::fmt;

use crate::prelude::*;

/// Adaptive stream container/codec format classification (`adaptive::StreamFormat::Type`).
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

/// Wrapper around [`StreamFormatType`] mirroring `adaptive::StreamFormat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct StreamFormat {
    kind: StreamFormatType,
}

impl StreamFormat {
    /// Default probe peek size in bytes (`StreamFormat::PEEK_SIZE`).
    pub const PEEK_SIZE: usize = 4096;

    /// Creates a [`StreamFormat`] from a [`StreamFormatType`].
    pub const fn new(kind: StreamFormatType) -> Self {
        Self { kind }
    }

    /// Parses a MIME type string into a [`StreamFormat`].
    pub fn from_mime(mime: &str) -> Self {
        let normalized = mime.trim().to_ascii_lowercase();
        let base = normalized.split(';').next().unwrap_or("").trim();
        let kind = match base {
            "video/mp4" | "audio/mp4" | "application/mp4" => StreamFormatType::Mp4,
            "video/mp2t" => StreamFormatType::Mpeg2Ts,
            "video/webm" | "audio/webm" => StreamFormatType::WebM,
            "application/ogg" | "audio/ogg" | "video/ogg" => StreamFormatType::Ogg,
            "text/vtt" => StreamFormatType::WebVtt,
            "application/ttml+xml" => StreamFormatType::Ttml,
            "audio/aac" | "audio/aacp" => StreamFormatType::PackedAac,
            "audio/mpeg" => StreamFormatType::PackedMp3,
            "audio/ac3" => StreamFormatType::PackedAc3,
            "" => StreamFormatType::Unsupported,
            _ => StreamFormatType::Unknown,
        };
        Self { kind }
    }

    /// Returns the underlying [`StreamFormatType`].
    pub const fn kind(self) -> StreamFormatType {
        self.kind
    }

    /// Returns the canonical human-readable format name (`StreamFormat::str()`).
    pub const fn as_str(self) -> &'static str {
        match self.kind {
            StreamFormatType::Unsupported => "Unsupported",
            StreamFormatType::Mpeg2Ts => "TS",
            StreamFormatType::Mp4 => "MP4",
            StreamFormatType::WebM => "WebM",
            StreamFormatType::Ogg => "Ogg",
            StreamFormatType::WebVtt => "WebVTT",
            StreamFormatType::Ttml => "TTML",
            StreamFormatType::PackedAac => "Packed AAC",
            StreamFormatType::PackedMp3 => "Packed MP3",
            StreamFormatType::PackedAc3 => "Packed AC3",
            StreamFormatType::Unknown => "Unknown",
        }
    }
}

impl From<StreamFormatType> for StreamFormat {
    fn from(kind: StreamFormatType) -> Self {
        Self::new(kind)
    }
}

impl PartialEq<StreamFormatType> for StreamFormat {
    fn eq(&self, other: &StreamFormatType) -> bool {
        self.kind == *other
    }
}

impl fmt::Display for StreamFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Safe descriptor representing a parent VLC demuxer context (`demux_t *`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DemuxContext {
    pub demux_id: u64,
    pub stream_name: String,
}

impl DemuxContext {
    /// Creates a new demuxer context descriptor.
    pub fn new(demux_id: u64, stream_name: impl Into<String>) -> Self {
        Self {
            demux_id,
            stream_name: stream_name.into(),
        }
    }
}

/// Safe descriptor representing a VLC object handle (`vlc_object_t *`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcObjectRef {
    pub object_id: u64,
    pub object_type: String,
}

impl VlcObjectRef {
    /// Creates a new VLC object reference descriptor.
    pub fn new(object_id: u64, object_type: impl Into<String>) -> Self {
        Self {
            object_id,
            object_type: object_type.into(),
        }
    }
}

/// Safe descriptor representing an elementary stream output sink (`es_out_t *`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsOutRef {
    pub out_id: u64,
}

/// Safe descriptor representing an adaptive source byte stream (`AbstractSourceStream *`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SourceStreamRef {
    pub source_id: u64,
    pub seekable: bool,
}

/// Safe descriptor representing a segment tracker (`adaptive::SegmentTracker *`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentTrackerRef {
    pub tracker_id: u64,
    pub adaptation_set_id: String,
    pub valid: bool,
}

impl SegmentTrackerRef {
    /// Creates an initialized segment tracker reference.
    pub fn new(tracker_id: u64, adaptation_set_id: impl Into<String>) -> Self {
        Self {
            tracker_id,
            adaptation_set_id: adaptation_set_id.into(),
            valid: true,
        }
    }
}

/// Safe representation of an instantiated stream demuxer (`adaptive::AbstractDemuxer *`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DemuxerHandle {
    pub module_name: &'static str,
    pub format: StreamFormat,
    pub parent_object_id: u64,
    pub es_out_id: u64,
    pub source_id: u64,
    pub started: bool,
}

/// Base adaptive stream interface (`adaptive::AbstractStream`).
pub trait AbstractStream {
    /// Initializes the stream with a container format and segment tracker.
    fn init(&mut self, format: StreamFormat, tracker: SegmentTrackerRef) -> VlcResult<()>;

    /// Creates a demuxer instance for the provided format and plumbing handles.
    fn new_demux(
        &self,
        obj: &VlcObjectRef,
        format: StreamFormat,
        out: &EsOutRef,
        source: &SourceStreamRef,
    ) -> VlcResult<DemuxerHandle>;

    /// Returns the configured stream format.
    fn format(&self) -> StreamFormat;

    /// Returns whether the stream is initialized and valid.
    fn is_valid(&self) -> bool;

    /// Returns whether the stream is currently disabled.
    fn is_disabled(&self) -> bool;

    /// Enables or disables this stream.
    fn set_disabled(&mut self, disabled: bool);

    /// Returns whether segment timestamps may restart from zero across switches.
    fn might_always_start_from_zero(&self) -> bool;

    /// Returns the stream language tag.
    fn language(&self) -> &str;

    /// Sets the stream language tag.
    fn set_language(&mut self, language: &str);

    /// Returns the stream description.
    fn description(&self) -> &str;

    /// Sets the stream description.
    fn set_description(&mut self, description: &str);
}

/// Factory trait corresponding to `adaptive::AbstractStreamFactory`.
pub trait AbstractStreamFactory {
    /// Creates and initializes a stream for the given demuxer, format, and segment tracker.
    fn create(
        &self,
        realdemux: &DemuxContext,
        format: StreamFormat,
        tracker: &SegmentTrackerRef,
    ) -> VlcResult<Box<dyn AbstractStream>>;
}

/// Smooth Streaming adaptive stream (`smooth::SmoothStream`).
///
/// Mirrors `SmoothStream : public adaptive::AbstractStream` from
/// `modules/demux/smooth/SmoothStream.hpp`. Smooth streams always allow
/// segment timelines that may start from zero (`mightalwaysstartfromzero = true`)
/// and restrict demuxer creation to MP4 (`StreamFormatType::Mp4`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SmoothStream {
    realdemux: DemuxContext,
    format: StreamFormat,
    segment_tracker: Option<SegmentTrackerRef>,
    might_always_start_from_zero: bool,
    valid: bool,
    disabled: bool,
    eof: bool,
    discontinuity: bool,
    contiguous: bool,
    need_restart: bool,
    language: String,
    description: String,
    current_duration: VlcTick,
    current_sequence: u64,
}

impl SmoothStream {
    /// Constructs a new [`SmoothStream`] bound to `demux` (`SmoothStream::SmoothStream(demux_t *)`).
    pub fn new(demux: DemuxContext) -> Self {
        Self {
            realdemux: demux,
            format: StreamFormat::new(StreamFormatType::Unsupported),
            segment_tracker: None,
            might_always_start_from_zero: true,
            valid: false,
            disabled: false,
            eof: false,
            discontinuity: false,
            contiguous: true,
            need_restart: false,
            language: String::new(),
            description: String::new(),
            current_duration: VLC_TICK_INVALID,
            current_sequence: 0,
        }
    }

    /// Returns the parent demuxer context.
    pub fn realdemux(&self) -> &DemuxContext {
        &self.realdemux
    }

    /// Returns the attached segment tracker if initialized.
    pub fn segment_tracker(&self) -> Option<&SegmentTrackerRef> {
        self.segment_tracker.as_ref()
    }

    /// Returns the current segment duration in VLC ticks.
    pub fn current_duration(&self) -> VlcTick {
        self.current_duration
    }

    /// Updates the current segment duration in VLC ticks.
    pub fn set_current_duration(&mut self, duration: VlcTick) {
        self.current_duration = duration;
    }

    /// Returns the current segment sequence number.
    pub fn current_sequence(&self) -> u64 {
        self.current_sequence
    }

    /// Updates the current segment sequence number.
    pub fn set_current_sequence(&mut self, sequence: u64) {
        self.current_sequence = sequence;
    }

    /// Returns whether EOF has been reached.
    pub fn is_eof(&self) -> bool {
        self.eof
    }

    /// Sets the EOF flag.
    pub fn set_eof(&mut self, eof: bool) {
        self.eof = eof;
    }

    /// Returns whether a timeline discontinuity is active.
    pub fn is_discontinuity(&self) -> bool {
        self.discontinuity
    }

    /// Sets the timeline discontinuity flag.
    pub fn set_discontinuity(&mut self, discontinuity: bool) {
        self.discontinuity = discontinuity;
    }

    /// Returns whether segments are currently contiguous.
    pub fn is_contiguous(&self) -> bool {
        self.contiguous
    }

    /// Sets the segment contiguity flag.
    pub fn set_contiguous(&mut self, contiguous: bool) {
        self.contiguous = contiguous;
    }

    /// Returns whether the demuxer requires a restart.
    pub fn needs_restart(&self) -> bool {
        self.need_restart
    }

    /// Sets the demuxer restart flag.
    pub fn set_need_restart(&mut self, need_restart: bool) {
        self.need_restart = need_restart;
    }

    /// Creates the underlying demuxer (`SmoothStream::newDemux`).
    ///
    /// Smooth Streaming only supports fragmented MP4 (`StreamFormatType::Mp4`).
    /// Any other format returns `Err(VlcError::Unsupported(..))`.
    pub fn new_demux_for_smooth(
        &self,
        obj: &VlcObjectRef,
        format: StreamFormat,
        out: &EsOutRef,
        source: &SourceStreamRef,
    ) -> VlcResult<DemuxerHandle> {
        if format != StreamFormatType::Mp4 {
            return Err(VlcError::Unsupported(format!(
                "SmoothStream only supports MP4 demuxing, got {}",
                format
            )));
        }

        Ok(DemuxerHandle {
            module_name: "mp4",
            format,
            parent_object_id: obj.object_id,
            es_out_id: out.out_id,
            source_id: source.source_id,
            started: false,
        })
    }
}

impl AbstractStream for SmoothStream {
    fn init(&mut self, format: StreamFormat, tracker: SegmentTrackerRef) -> VlcResult<()> {
        if format == StreamFormatType::Unsupported {
            self.valid = false;
            return Err(VlcError::Unsupported(
                "cannot initialize SmoothStream with Unsupported format".to_owned(),
            ));
        }
        if !tracker.valid {
            self.valid = false;
            return Err(VlcError::InvalidArg(
                "cannot initialize SmoothStream with invalid SegmentTracker".to_owned(),
            ));
        }

        self.format = format;
        self.segment_tracker = Some(tracker);
        self.valid = true;
        Ok(())
    }

    fn new_demux(
        &self,
        obj: &VlcObjectRef,
        format: StreamFormat,
        out: &EsOutRef,
        source: &SourceStreamRef,
    ) -> VlcResult<DemuxerHandle> {
        self.new_demux_for_smooth(obj, format, out, source)
    }

    fn format(&self) -> StreamFormat {
        self.format
    }

    fn is_valid(&self) -> bool {
        self.valid
    }

    fn is_disabled(&self) -> bool {
        self.disabled
    }

    fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }

    fn might_always_start_from_zero(&self) -> bool {
        self.might_always_start_from_zero
    }

    fn language(&self) -> &str {
        &self.language
    }

    fn set_language(&mut self, language: &str) {
        self.language = language.to_owned();
    }

    fn description(&self) -> &str {
        &self.description
    }

    fn set_description(&mut self, description: &str) {
        self.description = description.to_owned();
    }
}

/// Factory for [`SmoothStream`] (`smooth::SmoothStreamFactory`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SmoothStreamFactory;

impl SmoothStreamFactory {
    /// Creates a new [`SmoothStreamFactory`].
    pub const fn new() -> Self {
        Self
    }

    /// Creates and initializes a concrete [`SmoothStream`].
    pub fn create_smooth(
        &self,
        realdemux: &DemuxContext,
        format: StreamFormat,
        tracker: &SegmentTrackerRef,
    ) -> VlcResult<SmoothStream> {
        let mut stream = SmoothStream::new(realdemux.clone());
        stream.init(format, tracker.clone())?;
        Ok(stream)
    }
}

impl AbstractStreamFactory for SmoothStreamFactory {
    fn create(
        &self,
        realdemux: &DemuxContext,
        format: StreamFormat,
        tracker: &SegmentTrackerRef,
    ) -> VlcResult<Box<dyn AbstractStream>> {
        let stream = self.create_smooth(realdemux, format, tracker)?;
        Ok(Box::new(stream))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_smooth_stream_defaults_and_init() {
        let demux = DemuxContext::new(1, "smooth_manifest");
        let mut stream = SmoothStream::new(demux.clone());

        assert!(stream.might_always_start_from_zero());
        assert!(!stream.is_valid());
        assert_eq!(stream.format(), StreamFormatType::Unsupported);
        assert_eq!(stream.realdemux(), &demux);

        let invalid_tracker = SegmentTrackerRef::default();
        assert!(matches!(
            stream.init(StreamFormat::new(StreamFormatType::Mp4), invalid_tracker),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(!stream.is_valid());

        let tracker = SegmentTrackerRef::new(42, "video");
        stream
            .init(StreamFormat::new(StreamFormatType::Mp4), tracker)
            .expect("MP4 SmoothStream init should succeed");
        assert!(stream.is_valid());
        assert_eq!(stream.format(), StreamFormatType::Mp4);
    }

    #[test]
    fn test_smooth_stream_new_demux_requires_mp4() {
        let stream = SmoothStream::new(DemuxContext::new(7, "smooth"));
        let obj = VlcObjectRef::new(10, "demux");
        let out = EsOutRef { out_id: 20 };
        let src = SourceStreamRef {
            source_id: 30,
            seekable: true,
        };

        let mp4_demux = stream
            .new_demux(&obj, StreamFormat::from_mime("video/mp4"), &out, &src)
            .expect("MP4 format should produce demuxer handle");
        assert_eq!(mp4_demux.module_name, "mp4");
        assert_eq!(mp4_demux.format, StreamFormatType::Mp4);
        assert_eq!(mp4_demux.parent_object_id, 10);
        assert_eq!(mp4_demux.es_out_id, 20);
        assert_eq!(mp4_demux.source_id, 30);

        for rejected in [
            StreamFormatType::Mpeg2Ts,
            StreamFormatType::WebM,
            StreamFormatType::Ogg,
            StreamFormatType::Unsupported,
        ] {
            let err = stream
                .new_demux(&obj, StreamFormat::new(rejected), &out, &src)
                .expect_err("non-MP4 format must be rejected by SmoothStream::newDemux");
            assert!(matches!(err, VlcError::Unsupported(_)));
        }
    }

    #[test]
    fn test_smooth_stream_factory_create() {
        let factory = SmoothStreamFactory::new();
        let demux = DemuxContext::new(99, "smooth_live");
        let tracker = SegmentTrackerRef::new(101, "audio");

        let mut created = factory
            .create(&demux, StreamFormat::from_mime("audio/mp4"), &tracker)
            .expect("factory should create MP4 SmoothStream");
        assert!(created.is_valid());
        assert!(created.might_always_start_from_zero());
        assert_eq!(created.format(), StreamFormatType::Mp4);
        created.set_language("en");
        created.set_description("Main Audio");
        assert_eq!(created.language(), "en");
        assert_eq!(created.description(), "Main Audio");

        let err = factory
            .create(
                &demux,
                StreamFormat::new(StreamFormatType::Unsupported),
                &tracker,
            )
            .err()
            .expect("factory should reject Unsupported format");
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn test_stream_format_mime_and_display() {
        assert_eq!(StreamFormat::PEEK_SIZE, 4096);
        assert_eq!(
            StreamFormat::from_mime("video/mp4; codecs=\"avc1.640028\""),
            StreamFormatType::Mp4
        );
        assert_eq!(StreamFormat::from_mime("video/mp2t").as_str(), "TS");
        assert_eq!(
            StreamFormat::new(StreamFormatType::WebVtt).to_string(),
            "WebVTT"
        );
    }
}
