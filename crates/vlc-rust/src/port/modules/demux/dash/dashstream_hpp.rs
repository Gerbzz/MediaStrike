//! Pure-Rust port of `videolan/vlc` header `modules/demux/dash/DASHStream.hpp`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2015 - VideoLAN and VLC authors
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later as distributed in `videolan/vlc`.
//!
//! Declares `DashStream` (C++ `dash::DASHStream`, extending `adaptive::AbstractStream`)
//! and `DashStreamFactory` (C++ `dash::DASHStreamFactory`, extending
//! `adaptive::AbstractStreamFactory`) for MPEG-DASH adaptive stream instantiation
//! and container/subtitle demuxer selection.

use std::fmt;

use crate::prelude::*;

/// Adaptive container / subtitle stream format (`adaptive::StreamFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamFormat {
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

impl StreamFormat {
    /// Minimum probe buffer size (`StreamFormat::PEEK_SIZE`) in bytes.
    pub const PEEK_SIZE: usize = 4096;

    /// Parses a MIME content-type string into the corresponding `StreamFormat`.
    pub fn from_mime(mime: &str) -> Self {
        let normalized = mime
            .split(';')
            .next()
            .unwrap_or("")
            .trim()
            .to_ascii_lowercase();
        match normalized.as_str() {
            "video/mp4" | "audio/mp4" | "application/mp4" => Self::Mp4,
            "video/mp2t" => Self::Mpeg2Ts,
            "video/webm" | "audio/webm" => Self::WebM,
            "application/ogg" | "audio/ogg" | "video/ogg" => Self::Ogg,
            "text/vtt" => Self::WebVtt,
            "application/ttml+xml" => Self::Ttml,
            "audio/aac" | "audio/aacp" => Self::PackedAac,
            "audio/mpeg" => Self::PackedMp3,
            "audio/ac3" | "audio/eac3" => Self::PackedAc3,
            "" => Self::Unknown,
            _ => Self::Unsupported,
        }
    }

    /// Returns the canonical human-readable format name (`StreamFormat::str()`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unsupported => "unsupported",
            Self::Mpeg2Ts => "ts",
            Self::Mp4 => "mp4",
            Self::WebM => "webm",
            Self::Ogg => "ogg",
            Self::WebVtt => "webvtt",
            Self::Ttml => "ttml",
            Self::PackedAac => "aac",
            Self::PackedMp3 => "mp3",
            Self::PackedAc3 => "ac3",
            Self::Unknown => "unknown",
        }
    }
}

impl fmt::Display for StreamFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Lightweight handle describing the parent VLC object (`vlc_object_t *`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcObjectRef {
    pub name: String,
    pub object_id: u64,
}

impl VlcObjectRef {
    pub fn new(name: impl Into<String>, object_id: u64) -> Self {
        Self {
            name: name.into(),
            object_id,
        }
    }
}

/// Lightweight handle describing the parent demuxer (`demux_t *`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DemuxContext {
    pub module_name: String,
    pub object: VlcObjectRef,
    pub source_url: String,
}

impl DemuxContext {
    pub fn new(
        module_name: impl Into<String>,
        object: VlcObjectRef,
        source_url: impl Into<String>,
    ) -> Self {
        Self {
            module_name: module_name.into(),
            object,
            source_url: source_url.into(),
        }
    }
}

/// Elementary stream output sink descriptor (`es_out_t *`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsOutRef {
    pub channel_id: u64,
    pub active_es_count: usize,
}

impl EsOutRef {
    pub const fn new(channel_id: u64) -> Self {
        Self {
            channel_id,
            active_es_count: 0,
        }
    }
}

/// Source stream descriptor (`adaptive::AbstractSourceStream *`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SourceStreamRef {
    pub stream_id: u64,
    pub is_seekable: bool,
    pub eof: bool,
}

impl SourceStreamRef {
    pub const fn new(stream_id: u64, is_seekable: bool) -> Self {
        Self {
            stream_id,
            is_seekable,
            eof: false,
        }
    }
}

/// Segment tracker state passed during stream initialization (`adaptive::SegmentTracker *`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentTracker {
    pub adaptation_set_id: String,
    pub representation_id: String,
    pub live: bool,
    pub start_time: VlcTick,
}

impl Default for SegmentTracker {
    fn default() -> Self {
        Self {
            adaptation_set_id: String::new(),
            representation_id: String::new(),
            live: false,
            start_time: VLC_TICK_INVALID,
        }
    }
}

impl SegmentTracker {
    pub fn new(
        adaptation_set_id: impl Into<String>,
        representation_id: impl Into<String>,
        live: bool,
    ) -> Self {
        Self {
            adaptation_set_id: adaptation_set_id.into(),
            representation_id: representation_id.into(),
            live,
            start_time: VLC_TICK_0,
        }
    }
}

/// Stream playback status (`adaptive::AbstractStream::Status`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum StreamStatus {
    Eof = 0,
    Discontinuity = 1,
    Demuxed = 2,
    Buffering = 3,
}

/// Stream buffering status (`adaptive::AbstractStream::BufferingStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum BufferingStatus {
    End = 0,
    Suspended = 1,
    Full = 2,
    Ongoing = 3,
    LessThanMin = 4,
}

/// Demuxer role distinguishing primary container demuxers (`Demuxer`) from
/// subtitle/timed-text slave demuxers (`SlaveDemuxer`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DemuxerKind {
    Primary,
    Slave,
}

/// Abstract demuxer contract (`adaptive::AbstractDemuxer`).
pub trait AbstractDemuxer {
    /// Demuxer module name (e.g. `"mp4"`, `"ts"`, `"mkv_trusted"`, `"webvtt"`, `"ttml"`).
    fn module_name(&self) -> &str;

    /// Whether this demuxer is a primary container demuxer or a slave demuxer.
    fn kind(&self) -> DemuxerKind;

    /// Associated stream format.
    fn format(&self) -> StreamFormat;

    /// Resets demuxer state for discontinuity or seek.
    fn reset(&mut self) -> VlcResult<()>;

    /// Advances demuxing up to `deadline`, returning the number of frames/blocks emitted.
    fn demux(&mut self, deadline: VlcTick) -> VlcResult<usize>;
}

/// Concrete demuxer descriptor created by `AbstractStream::newDemux` / `DashStream::newDemux`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DashDemuxer {
    module: &'static str,
    kind: DemuxerKind,
    format: StreamFormat,
    parent_object: VlcObjectRef,
    es_out: EsOutRef,
    source: SourceStreamRef,
    reset_count: u64,
}

impl DashDemuxer {
    /// Constructs a primary container demuxer (`new Demuxer(p_obj, module, out, source)`).
    pub fn primary(
        module: &'static str,
        format: StreamFormat,
        parent_object: VlcObjectRef,
        es_out: EsOutRef,
        source: SourceStreamRef,
    ) -> Self {
        Self {
            module,
            kind: DemuxerKind::Primary,
            format,
            parent_object,
            es_out,
            source,
            reset_count: 0,
        }
    }

    /// Constructs a slave demuxer (`new SlaveDemuxer(p_obj, module, out, source)`).
    pub fn slave(
        module: &'static str,
        format: StreamFormat,
        parent_object: VlcObjectRef,
        es_out: EsOutRef,
        source: SourceStreamRef,
    ) -> Self {
        Self {
            module,
            kind: DemuxerKind::Slave,
            format,
            parent_object,
            es_out,
            source,
            reset_count: 0,
        }
    }

    pub fn parent_object(&self) -> &VlcObjectRef {
        &self.parent_object
    }

    pub fn es_out(&self) -> &EsOutRef {
        &self.es_out
    }

    pub fn source(&self) -> &SourceStreamRef {
        &self.source
    }

    pub const fn reset_count(&self) -> u64 {
        self.reset_count
    }
}

impl AbstractDemuxer for DashDemuxer {
    fn module_name(&self) -> &str {
        self.module
    }

    fn kind(&self) -> DemuxerKind {
        self.kind
    }

    fn format(&self) -> StreamFormat {
        self.format
    }

    fn reset(&mut self) -> VlcResult<()> {
        self.reset_count = self.reset_count.saturating_add(1);
        Ok(())
    }

    fn demux(&mut self, _deadline: VlcTick) -> VlcResult<usize> {
        if self.source.eof {
            return Err(VlcError::Eof);
        }
        Ok(0)
    }
}

/// Demuxer factory interface (`adaptive::DemuxerFactoryInterface`).
pub trait DemuxerFactory {
    /// Creates an `AbstractDemuxer` instance for `format`.
    fn new_demux(
        &self,
        obj: &VlcObjectRef,
        format: StreamFormat,
        out: &EsOutRef,
        source: &SourceStreamRef,
    ) -> VlcResult<Box<dyn AbstractDemuxer>>;
}

/// Abstract adaptive stream interface (`adaptive::AbstractStream`).
pub trait AbstractStream: DemuxerFactory {
    /// Initializes the stream with a detected `StreamFormat` and `SegmentTracker`.
    fn init(&mut self, format: StreamFormat, tracker: SegmentTracker) -> VlcResult<()>;

    /// Returns whether the stream has been initialized and is valid.
    fn is_valid(&self) -> bool;

    /// Returns whether the stream is currently disabled.
    fn is_disabled(&self) -> bool;

    /// Sets stream language metadata.
    fn set_language(&mut self, language: &str);

    /// Sets stream description metadata.
    fn set_description(&mut self, description: &str);

    /// Returns the active stream format.
    fn format(&self) -> StreamFormat;

    /// Returns the attached segment tracker, if initialized.
    fn tracker(&self) -> Option<&SegmentTracker>;
}

/// Abstract factory interface (`adaptive::AbstractStreamFactory`).
pub trait AbstractStreamFactory {
    /// Creates and initializes a stream for `realdemux`, `format`, and `tracker`.
    fn create(
        &self,
        realdemux: &DemuxContext,
        format: StreamFormat,
        tracker: SegmentTracker,
    ) -> VlcResult<Box<dyn AbstractStream>>;
}

/// Default `AbstractStream::newDemux` behavior inherited by `DASHStream` for
/// base adaptive formats (`MP4` and `MPEG2TS`).
pub fn base_new_demux(
    obj: &VlcObjectRef,
    format: StreamFormat,
    out: &EsOutRef,
    source: &SourceStreamRef,
) -> VlcResult<DashDemuxer> {
    let module = match format {
        StreamFormat::Mp4 => "mp4",
        StreamFormat::Mpeg2Ts => "ts",
        _ => {
            return Err(VlcError::Unsupported(format!(
                "base AbstractStream::newDemux does not handle format {format}"
            )));
        }
    };
    Ok(DashDemuxer::primary(
        module,
        format,
        obj.clone(),
        out.clone(),
        source.clone(),
    ))
}

/// MPEG-DASH adaptive stream (`dash::DASHStream`).
///
/// Mirrors `class DASHStream : public AbstractStream` from
/// `modules/demux/dash/DASHStream.hpp`, specializing `newDemux` for DASH
/// container and subtitle formats (`MP4`, `MPEG2TS`, `WebM`, `WebVTT`, `TTML`).
#[derive(Debug, Clone)]
pub struct DashStream {
    realdemux: DemuxContext,
    format: StreamFormat,
    tracker: Option<SegmentTracker>,
    language: String,
    description: String,
    valid: bool,
    disabled: bool,
    discontinuity: bool,
    eof: bool,
}

impl DashStream {
    /// Constructs an uninitialized `DashStream` (`DASHStream(demux_t *)`).
    pub fn new(realdemux: DemuxContext) -> Self {
        Self {
            realdemux,
            format: StreamFormat::Unsupported,
            tracker: None,
            language: String::new(),
            description: String::new(),
            valid: false,
            disabled: false,
            discontinuity: false,
            eof: false,
        }
    }

    /// Returns the parent `DemuxContext` passed at construction.
    pub fn real_demux(&self) -> &DemuxContext {
        &self.realdemux
    }

    /// Returns whether `format` is supported by `DashStream::new_demux`.
    pub const fn supports_format(format: StreamFormat) -> bool {
        matches!(
            format,
            StreamFormat::Mp4
                | StreamFormat::Mpeg2Ts
                | StreamFormat::WebM
                | StreamFormat::WebVtt
                | StreamFormat::Ttml
        )
    }

    /// Typed `DASHStream::newDemux` implementation returning a concrete `DashDemuxer`.
    ///
    /// Format routing matches `modules/demux/dash/DASHStream.cpp`:
    /// - `Mp4` / `Mpeg2Ts` -> delegates to `AbstractStream::newDemux` (`"mp4"` / `"ts"`)
    /// - `WebM` -> primary `Demuxer` with `"mkv_trusted"`
    /// - `WebVtt` -> `SlaveDemuxer` with `"webvtt"`
    /// - `Ttml` -> `SlaveDemuxer` with `"ttml"`
    /// - `Unsupported` / others -> `Err(VlcError::Unsupported(..))`
    pub fn create_dash_demux(
        &self,
        obj: &VlcObjectRef,
        format: StreamFormat,
        out: &EsOutRef,
        source: &SourceStreamRef,
    ) -> VlcResult<DashDemuxer> {
        match format {
            StreamFormat::Mp4 | StreamFormat::Mpeg2Ts => base_new_demux(obj, format, out, source),
            StreamFormat::WebM => Ok(DashDemuxer::primary(
                "mkv_trusted",
                format,
                obj.clone(),
                out.clone(),
                source.clone(),
            )),
            StreamFormat::WebVtt => Ok(DashDemuxer::slave(
                "webvtt",
                format,
                obj.clone(),
                out.clone(),
                source.clone(),
            )),
            StreamFormat::Ttml => Ok(DashDemuxer::slave(
                "ttml",
                format,
                obj.clone(),
                out.clone(),
                source.clone(),
            )),
            _ => Err(VlcError::Unsupported(format!(
                "DASHStream does not support format {format}"
            ))),
        }
    }

    /// Enables or disables the stream (`AbstractStream::setDisabled`).
    pub fn set_disabled(&mut self, disabled: bool) {
        self.disabled = disabled;
    }

    /// Marks end-of-stream state.
    pub fn set_eof(&mut self, eof: bool) {
        self.eof = eof;
    }

    /// Reports current `StreamStatus` based on EOF / discontinuity flags.
    pub const fn status(&self) -> StreamStatus {
        if self.eof {
            StreamStatus::Eof
        } else if self.discontinuity {
            StreamStatus::Discontinuity
        } else if self.valid {
            StreamStatus::Demuxed
        } else {
            StreamStatus::Buffering
        }
    }
}

impl DemuxerFactory for DashStream {
    fn new_demux(
        &self,
        obj: &VlcObjectRef,
        format: StreamFormat,
        out: &EsOutRef,
        source: &SourceStreamRef,
    ) -> VlcResult<Box<dyn AbstractDemuxer>> {
        let demuxer = self.create_dash_demux(obj, format, out, source)?;
        Ok(Box::new(demuxer))
    }
}

impl AbstractStream for DashStream {
    fn init(&mut self, format: StreamFormat, tracker: SegmentTracker) -> VlcResult<()> {
        if !Self::supports_format(format) {
            self.valid = false;
            return Err(VlcError::Unsupported(format!(
                "cannot initialize DASHStream with unsupported format {format}"
            )));
        }
        self.format = format;
        self.tracker = Some(tracker);
        self.valid = true;
        Ok(())
    }

    fn is_valid(&self) -> bool {
        self.valid
    }

    fn is_disabled(&self) -> bool {
        self.disabled
    }

    fn set_language(&mut self, language: &str) {
        self.language = language.to_owned();
    }

    fn set_description(&mut self, description: &str) {
        self.description = description.to_owned();
    }

    fn format(&self) -> StreamFormat {
        self.format
    }

    fn tracker(&self) -> Option<&SegmentTracker> {
        self.tracker.as_ref()
    }
}

/// Factory for creating initialized `DashStream` instances (`dash::DASHStreamFactory`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct DashStreamFactory;

impl DashStreamFactory {
    /// Creates a new `DashStreamFactory`.
    pub const fn new() -> Self {
        Self
    }

    /// Creates and initializes a concrete `DashStream` (`DASHStreamFactory::create`).
    pub fn create_dash_stream(
        &self,
        realdemux: &DemuxContext,
        format: StreamFormat,
        tracker: SegmentTracker,
    ) -> VlcResult<DashStream> {
        let mut stream = DashStream::new(realdemux.clone());
        stream.init(format, tracker)?;
        Ok(stream)
    }
}

impl AbstractStreamFactory for DashStreamFactory {
    fn create(
        &self,
        realdemux: &DemuxContext,
        format: StreamFormat,
        tracker: SegmentTracker,
    ) -> VlcResult<Box<dyn AbstractStream>> {
        let stream = self.create_dash_stream(realdemux, format, tracker)?;
        Ok(Box::new(stream))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_context() -> (DemuxContext, VlcObjectRef, EsOutRef, SourceStreamRef, SegmentTracker) {
        let obj = VlcObjectRef::new("dash", 1);
        let ctx = DemuxContext::new("dash", obj.clone(), "https://example.invalid/manifest.mpd");
        let out = EsOutRef::new(42);
        let src = SourceStreamRef::new(7, true);
        let tracker = SegmentTracker::new("aset-0", "rep-1080p", false);
        (ctx, obj, out, src, tracker)
    }

    #[test]
    fn factory_creates_and_initializes_valid_dash_stream() {
        let (ctx, _, _, _, tracker) = test_context();
        let factory = DashStreamFactory::new();

        let stream = factory
            .create(&ctx, StreamFormat::Mp4, tracker.clone())
            .expect("MP4 stream creation should succeed");

        assert!(stream.is_valid());
        assert!(!stream.is_disabled());
        assert_eq!(stream.format(), StreamFormat::Mp4);
        assert_eq!(stream.tracker(), Some(&tracker));
    }

    #[test]
    fn factory_rejects_unsupported_format_on_init() {
        let (ctx, _, _, _, tracker) = test_context();
        let factory = DashStreamFactory::new();

        let err = match factory.create(&ctx, StreamFormat::Unsupported, tracker) {
            Ok(_) => panic!("unsupported format must fail init"),
            Err(err) => err,
        };
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn new_demux_maps_dash_container_and_subtitle_formats() {
        let (ctx, obj, out, src, tracker) = test_context();
        let stream = DashStreamFactory::new()
            .create_dash_stream(&ctx, StreamFormat::WebM, tracker)
            .unwrap();

        let cases = [
            (StreamFormat::Mp4, "mp4", DemuxerKind::Primary),
            (StreamFormat::Mpeg2Ts, "ts", DemuxerKind::Primary),
            (StreamFormat::WebM, "mkv_trusted", DemuxerKind::Primary),
            (StreamFormat::WebVtt, "webvtt", DemuxerKind::Slave),
            (StreamFormat::Ttml, "ttml", DemuxerKind::Slave),
        ];

        for (fmt_kind, expected_module, expected_kind) in cases {
            let demux = stream
                .new_demux(&obj, fmt_kind, &out, &src)
                .expect("supported DASH format must create demuxer");
            assert_eq!(demux.module_name(), expected_module);
            assert_eq!(demux.kind(), expected_kind);
            assert_eq!(demux.format(), fmt_kind);
        }

        let unsupported = stream.new_demux(&obj, StreamFormat::Ogg, &out, &src);
        assert!(matches!(unsupported, Err(VlcError::Unsupported(_))));
    }

    #[test]
    fn mime_parsing_and_demuxer_reset_eof_state() {
        assert_eq!(StreamFormat::PEEK_SIZE, 4096);
        assert_eq!(
            StreamFormat::from_mime("video/mp4; codecs=\"avc1.640028\""),
            StreamFormat::Mp4
        );
        assert_eq!(StreamFormat::from_mime("text/vtt"), StreamFormat::WebVtt);
        assert_eq!(
            StreamFormat::from_mime("application/ttml+xml"),
            StreamFormat::Ttml
        );

        let (ctx, obj, out, mut src, tracker) = test_context();
        src.eof = true;
        let stream = DashStreamFactory::new()
            .create_dash_stream(&ctx, StreamFormat::WebVtt, tracker)
            .unwrap();
        let mut demux = stream
            .create_dash_demux(&obj, StreamFormat::WebVtt, &out, &src)
            .unwrap();

        demux.reset().unwrap();
        assert_eq!(demux.reset_count(), 1);
        assert_eq!(demux.demux(VLC_TICK_0), Err(VlcError::Eof));
    }
}
