//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/DASHStream.cpp`
//! (with declarations from `modules/demux/dash/DASHStream.hpp`).
//!
//! Copyright (C) 2015 - VideoLAN and VLC authors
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

use std::fmt;

use crate::prelude::*;

/// Priority baseline matching VLC `ES_PRIORITY_MIN`.
pub const ES_PRIORITY_MIN: i32 = 0;

/// Priority marker matching VLC `ES_PRIORITY_NOT_DEFAULTABLE`.
pub const ES_PRIORITY_NOT_DEFAULTABLE: i32 = -2;

/// Default slave demux advance step (`VLC_TICK_FROM_MS(250)`).
pub const SLAVE_DEMUX_STEP_TICKS: VlcTick = vlc_tick_from_ms(250);

/// Adaptive stream format discriminator (`adaptive::StreamFormat::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamFormatType {
    #[default]
    Unsupported,
    MPEG2TS,
    MP4,
    WebM,
    Ogg,
    WebVTT,
    TTML,
    PackedAAC,
    PackedMP3,
    PackedAC3,
    Unknown,
}

/// Adaptive stream container / elementary format wrapper (`adaptive::StreamFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct StreamFormat {
    kind: StreamFormatType,
}

impl StreamFormat {
    /// Default peek buffer size (`StreamFormat::PEEK_SIZE`).
    pub const PEEK_SIZE: usize = 4096;

    /// Constructs a `StreamFormat` from a `StreamFormatType`.
    pub const fn new(kind: StreamFormatType) -> Self {
        Self { kind }
    }

    /// Parses a MIME content-type string into a `StreamFormat`.
    pub fn from_mime(mime: &str) -> Self {
        let lower = mime.to_ascii_lowercase();
        let kind = match lower.split_once('/') {
            Some((_, "mp4")) => StreamFormatType::MP4,
            Some((_, "aac")) => StreamFormatType::PackedAAC,
            Some((_, "mpeg" | "mp3")) => StreamFormatType::PackedMP3,
            Some((_, "ac3")) => StreamFormatType::PackedAC3,
            Some((_, "mp2t")) => StreamFormatType::MPEG2TS,
            Some((_, "vtt")) => StreamFormatType::WebVTT,
            Some((_, "ttml+xml")) => StreamFormatType::TTML,
            Some((_, "webm")) => StreamFormatType::WebM,
            _ => StreamFormatType::Unknown,
        };
        Self { kind }
    }

    /// Returns the underlying `StreamFormatType`.
    pub const fn kind(&self) -> StreamFormatType {
        self.kind
    }

    /// Returns the human-readable format name matching `StreamFormat::str()`.
    pub const fn as_str(&self) -> &'static str {
        match self.kind {
            StreamFormatType::MPEG2TS => "TS",
            StreamFormatType::MP4 => "MP4",
            StreamFormatType::WebVTT => "WebVTT",
            StreamFormatType::TTML => "Timed Text",
            StreamFormatType::PackedAAC => "Packed AAC",
            StreamFormatType::PackedMP3 => "Packed MP3",
            StreamFormatType::PackedAC3 => "Packed AC-3",
            StreamFormatType::WebM => "WebM",
            StreamFormatType::Ogg => "Ogg",
            StreamFormatType::Unsupported => "Unsupported",
            StreamFormatType::Unknown => "Unknown",
        }
    }
}

impl From<StreamFormatType> for StreamFormat {
    fn from(kind: StreamFormatType) -> Self {
        Self::new(kind)
    }
}

impl fmt::Display for StreamFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Demuxer step status (`adaptive::AbstractDemuxer::Status`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DemuxerStatus {
    Success,
    Error,
    Eof,
}

/// Kind of underlying VLC demuxer instantiated by `DASHStream::newDemux`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DemuxerKind {
    /// Standard `adaptive::Demuxer`.
    Standard,
    /// Subtitle/timed-text `adaptive::SlaveDemuxer`.
    Slave,
}

/// Lightweight handle representing `vlc_object_t *` passed into demuxers.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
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

/// Lightweight handle representing `demux_t *` owning the adaptive stream.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DemuxContext {
    pub object: VlcObjectRef,
    pub has_es_out: bool,
}

impl DemuxContext {
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            object: VlcObjectRef::new(id, label),
            has_es_out: true,
        }
    }
}

/// Lightweight handle representing `es_out_t *`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct EsOutRef {
    pub id: u64,
}

/// Lightweight handle representing `adaptive::AbstractSourceStream *`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SourceStreamRef {
    pub id: u64,
    pub reset_count: u64,
}

impl SourceStreamRef {
    pub fn reset(&mut self) {
        self.reset_count = self.reset_count.saturating_add(1);
    }
}

/// Abstract demuxer contract (`adaptive::AbstractDemuxer`).
pub trait AbstractDemuxer: Send + Sync {
    /// Returns the demuxer module name (e.g., `"mp4"`, `"ts"`, `"mkv_trusted"`, `"webvtt"`, `"ttml"`).
    fn module_name(&self) -> &str;

    /// Returns whether this demuxer is a standard `Demuxer` or a `SlaveDemuxer`.
    fn kind(&self) -> DemuxerKind;

    /// Advances demuxing up to `deadline`.
    fn demux(&mut self, deadline: VlcTick) -> DemuxerStatus;

    /// Drains pending packets from the demuxer.
    fn drain(&mut self);

    /// Initializes the underlying VLC demuxer instance.
    fn create(&mut self) -> bool;

    /// Tears down the underlying VLC demuxer instance.
    fn destroy(&mut self);

    /// Returns `true` if timestamps always start from zero (`b_startsfromzero`).
    fn always_starts_from_zero(&self) -> bool;

    /// Returns `true` if seeking requires destroying and recreating the demuxer (`b_reinitsonseek`).
    fn needs_restart_on_seek(&self) -> bool;

    /// Returns `true` if the demuxer can detect bitstream switches (`b_candetectswitches`).
    fn bitstream_switch_compatible(&self) -> bool;

    /// Returns `true` if the demuxer must restart on every segment (`b_alwaysrestarts`).
    fn needs_restart_on_each_segment(&self) -> bool;
}

/// Standard adaptive demuxer wrapper (`adaptive::Demuxer`).
#[derive(Debug, Clone)]
pub struct Demuxer {
    pub obj: VlcObjectRef,
    pub name: String,
    pub es_out: EsOutRef,
    pub source: SourceStreamRef,
    pub created: bool,
    pub eof: bool,
    pub starts_from_zero: bool,
    pub reinits_on_seek: bool,
    pub always_restarts: bool,
    pub can_detect_switches: bool,
}

impl Demuxer {
    /// Constructs a `Demuxer` with module-specific defaults from `Demuxer.cpp`.
    pub fn new(
        obj: VlcObjectRef,
        name: impl Into<String>,
        es_out: EsOutRef,
        source: SourceStreamRef,
    ) -> Self {
        let name = name.into();
        let mut can_detect_switches = true;
        let mut starts_from_zero = false;

        if name == "mp4" {
            can_detect_switches = false;
            starts_from_zero = true;
        } else if name == "aac" {
            can_detect_switches = false;
        }

        Self {
            obj,
            name,
            es_out,
            source,
            created: false,
            eof: false,
            starts_from_zero,
            reinits_on_seek: true,
            always_restarts: false,
            can_detect_switches,
        }
    }
}

impl AbstractDemuxer for Demuxer {
    fn module_name(&self) -> &str {
        &self.name
    }

    fn kind(&self) -> DemuxerKind {
        DemuxerKind::Standard
    }

    fn demux(&mut self, _deadline: VlcTick) -> DemuxerStatus {
        if !self.created || self.eof {
            return DemuxerStatus::Eof;
        }
        DemuxerStatus::Success
    }

    fn drain(&mut self) {
        if self.created {
            self.eof = true;
        }
    }

    fn create(&mut self) -> bool {
        self.created = true;
        self.eof = false;
        true
    }

    fn destroy(&mut self) {
        self.created = false;
        self.source.reset();
    }

    fn always_starts_from_zero(&self) -> bool {
        self.starts_from_zero
    }

    fn needs_restart_on_seek(&self) -> bool {
        self.reinits_on_seek
    }

    fn bitstream_switch_compatible(&self) -> bool {
        self.can_detect_switches
    }

    fn needs_restart_on_each_segment(&self) -> bool {
        self.always_restarts
    }
}

/// Slave demuxer wrapper used for WebVTT and TTML subtitle streams (`adaptive::SlaveDemuxer`).
#[derive(Debug, Clone)]
pub struct SlaveDemuxer {
    pub inner: Demuxer,
    pub length: VlcTick,
    pub last_demux_time: VlcTick,
}

impl SlaveDemuxer {
    /// Constructs a `SlaveDemuxer` matching `Demuxer.cpp` defaults.
    pub fn new(
        obj: VlcObjectRef,
        name: impl Into<String>,
        es_out: EsOutRef,
        source: SourceStreamRef,
    ) -> Self {
        let mut inner = Demuxer::new(obj, name, es_out, source);
        inner.reinits_on_seek = false;
        inner.starts_from_zero = false;
        Self {
            inner,
            length: VLC_TICK_INVALID,
            last_demux_time: VLC_TICK_INVALID,
        }
    }
}

impl AbstractDemuxer for SlaveDemuxer {
    fn module_name(&self) -> &str {
        self.inner.module_name()
    }

    fn kind(&self) -> DemuxerKind {
        DemuxerKind::Slave
    }

    fn demux(&mut self, nz_deadline: VlcTick) -> DemuxerStatus {
        if !self.inner.created || self.inner.eof {
            return DemuxerStatus::Eof;
        }
        let next_demux_time = VLC_TICK_0
            .saturating_add(nz_deadline)
            .saturating_add(SLAVE_DEMUX_STEP_TICKS);
        self.last_demux_time = next_demux_time;
        self.inner.demux(next_demux_time)
    }

    fn drain(&mut self) {
        self.inner.drain();
    }

    fn create(&mut self) -> bool {
        if self.inner.create() {
            self.length = VLC_TICK_INVALID;
            true
        } else {
            false
        }
    }

    fn destroy(&mut self) {
        self.inner.destroy();
    }

    fn always_starts_from_zero(&self) -> bool {
        self.inner.always_starts_from_zero()
    }

    fn needs_restart_on_seek(&self) -> bool {
        self.inner.needs_restart_on_seek()
    }

    fn bitstream_switch_compatible(&self) -> bool {
        self.inner.bitstream_switch_compatible()
    }

    fn needs_restart_on_each_segment(&self) -> bool {
        self.inner.needs_restart_on_each_segment()
    }
}

/// Role flags for a stream (`adaptive::Role`) used during `AbstractStream::init`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct StreamRole {
    pub default: bool,
    pub auto_selectable: bool,
}

/// Minimal `adaptive::SegmentTracker` state needed by `AbstractStream::init`.
#[derive(Debug, Clone, Default)]
pub struct SegmentTracker {
    pub role: StreamRole,
    pub playback_time: VlcTick,
    pub buffering_active: bool,
    pub listener_registered: bool,
}

impl SegmentTracker {
    pub fn new(role: StreamRole, playback_time: VlcTick) -> Self {
        Self {
            role,
            playback_time,
            buffering_active: false,
            listener_registered: false,
        }
    }

    pub fn notify_buffering_state(&mut self, active: bool) {
        self.buffering_active = active;
    }

    pub fn register_listener(&mut self) {
        self.listener_registered = true;
    }
}

/// Factory interface for instantiating stream demuxers (`adaptive::DemuxerFactoryInterface`).
pub trait DemuxerFactoryInterface {
    fn new_demux(
        &self,
        obj: &VlcObjectRef,
        format: &StreamFormat,
        out: &EsOutRef,
        source: &SourceStreamRef,
    ) -> Option<Box<dyn AbstractDemuxer>>;
}

/// Base adaptive stream (`adaptive::AbstractStream`).
#[derive(Debug, Clone)]
pub struct AbstractStream {
    pub real_demux: DemuxContext,
    pub format: StreamFormat,
    pub segment_tracker: Option<SegmentTracker>,
    pub demuxer_source: Option<SourceStreamRef>,
    pub es_priority: i32,
    pub expected_timestamp: VlcTick,
    pub might_always_start_from_zero: bool,
    pub valid: bool,
    pub disabled: bool,
    pub eof: bool,
    pub language: String,
    pub description: String,
}

impl AbstractStream {
    /// Constructs an uninitialized `AbstractStream` wrapping `real_demux`.
    pub fn new(real_demux: DemuxContext) -> Self {
        Self {
            real_demux,
            format: StreamFormat::new(StreamFormatType::Unknown),
            segment_tracker: None,
            demuxer_source: None,
            es_priority: ES_PRIORITY_MIN,
            expected_timestamp: VLC_TICK_INVALID,
            might_always_start_from_zero: false,
            valid: true,
            disabled: false,
            eof: false,
            language: String::new(),
            description: String::new(),
        }
    }

    /// Initializes the stream with `format` and `tracker`, mirroring `AbstractStream::init`.
    ///
    /// Returns `false` if `format` is `StreamFormatType::Unsupported` or if the stream
    /// has already been initialized.
    pub fn init(&mut self, format: StreamFormat, mut tracker: SegmentTracker) -> bool {
        if format.kind() == StreamFormatType::Unsupported || self.demuxer_source.is_some() {
            return false;
        }

        let source = SourceStreamRef {
            id: self.real_demux.object.id,
            reset_count: 0,
        };

        if tracker.role.default && tracker.role.auto_selectable {
            self.es_priority = ES_PRIORITY_MIN + 10;
        } else if !tracker.role.auto_selectable {
            self.es_priority = ES_PRIORITY_NOT_DEFAULTABLE;
        }

        tracker.register_listener();
        tracker.notify_buffering_state(true);

        if self.might_always_start_from_zero {
            self.expected_timestamp = VLC_TICK_0.saturating_add(tracker.playback_time);
        }

        self.format = format;
        self.segment_tracker = Some(tracker);
        self.demuxer_source = Some(source);
        true
    }

    /// Base demuxer creation (`AbstractStream::newDemux`) handling MP4 and MPEG2-TS.
    pub fn new_demux(
        &self,
        obj: &VlcObjectRef,
        format: &StreamFormat,
        out: &EsOutRef,
        source: &SourceStreamRef,
    ) -> Option<Box<dyn AbstractDemuxer>> {
        match format.kind() {
            StreamFormatType::MP4 => Some(Box::new(Demuxer::new(
                obj.clone(),
                "mp4",
                out.clone(),
                source.clone(),
            ))),
            StreamFormatType::MPEG2TS => Some(Box::new(Demuxer::new(
                obj.clone(),
                "ts",
                out.clone(),
                source.clone(),
            ))),
            _ => None,
        }
    }
}

impl DemuxerFactoryInterface for AbstractStream {
    fn new_demux(
        &self,
        obj: &VlcObjectRef,
        format: &StreamFormat,
        out: &EsOutRef,
        source: &SourceStreamRef,
    ) -> Option<Box<dyn AbstractDemuxer>> {
        AbstractStream::new_demux(self, obj, format, out, source)
    }
}

/// DASH adaptive stream (`dash::DASHStream`).
#[derive(Debug, Clone)]
pub struct DASHStream {
    pub base: AbstractStream,
}

impl DASHStream {
    /// Constructs a new `DASHStream` (`DASHStream::DASHStream(demux_t *demux)`).
    pub fn new(demux: DemuxContext) -> Self {
        Self {
            base: AbstractStream::new(demux),
        }
    }

    /// Delegates stream initialization to the underlying `AbstractStream`.
    pub fn init(&mut self, format: StreamFormat, tracker: SegmentTracker) -> bool {
        self.base.init(format, tracker)
    }

    /// Returns the configured `StreamFormat`.
    pub const fn format(&self) -> StreamFormat {
        self.base.format
    }

    /// Returns `true` if `init` has completed successfully.
    pub const fn is_initialized(&self) -> bool {
        self.base.demuxer_source.is_some()
    }

    /// Creates the appropriate demuxer for a DASH stream format (`DASHStream::newDemux`).
    ///
    /// - `MP4` / `MPEG2TS`: delegates to `AbstractStream::new_demux` (`"mp4"` / `"ts"`).
    /// - `WebM`: creates `Demuxer` with `"mkv_trusted"`.
    /// - `WebVTT`: creates `SlaveDemuxer` with `"webvtt"`.
    /// - `TTML`: creates `SlaveDemuxer` with `"ttml"`.
    /// - `Unsupported` / other formats: returns `None`.
    pub fn new_demux(
        &self,
        obj: &VlcObjectRef,
        format: &StreamFormat,
        out: &EsOutRef,
        source: &SourceStreamRef,
    ) -> Option<Box<dyn AbstractDemuxer>> {
        match format.kind() {
            StreamFormatType::MP4 | StreamFormatType::MPEG2TS => {
                self.base.new_demux(obj, format, out, source)
            }
            StreamFormatType::WebM => Some(Box::new(Demuxer::new(
                obj.clone(),
                "mkv_trusted",
                out.clone(),
                source.clone(),
            ))),
            StreamFormatType::WebVTT => Some(Box::new(SlaveDemuxer::new(
                obj.clone(),
                "webvtt",
                out.clone(),
                source.clone(),
            ))),
            StreamFormatType::TTML => Some(Box::new(SlaveDemuxer::new(
                obj.clone(),
                "ttml",
                out.clone(),
                source.clone(),
            ))),
            StreamFormatType::Unsupported
            | StreamFormatType::Ogg
            | StreamFormatType::PackedAAC
            | StreamFormatType::PackedMP3
            | StreamFormatType::PackedAC3
            | StreamFormatType::Unknown => None,
        }
    }
}

impl DemuxerFactoryInterface for DASHStream {
    fn new_demux(
        &self,
        obj: &VlcObjectRef,
        format: &StreamFormat,
        out: &EsOutRef,
        source: &SourceStreamRef,
    ) -> Option<Box<dyn AbstractDemuxer>> {
        DASHStream::new_demux(self, obj, format, out, source)
    }
}

/// Abstract stream factory contract (`adaptive::AbstractStreamFactory`).
pub trait AbstractStreamFactory {
    type Stream;

    fn create(
        &self,
        real_demux: DemuxContext,
        format: StreamFormat,
        tracker: SegmentTracker,
    ) -> Option<Self::Stream>;
}

/// Factory for creating initialized `DASHStream` instances (`dash::DASHStreamFactory`).
#[derive(Debug, Copy, Clone, Default)]
pub struct DASHStreamFactory;

impl DASHStreamFactory {
    /// Constructs a new `DASHStreamFactory`.
    pub const fn new() -> Self {
        Self
    }

    /// Creates and initializes a `DASHStream` (`DASHStreamFactory::create`).
    ///
    /// Returns `None` when `stream.init(format, tracker)` fails (e.g., `Unsupported` format).
    pub fn create(
        &self,
        real_demux: DemuxContext,
        format: StreamFormat,
        tracker: SegmentTracker,
    ) -> Option<DASHStream> {
        let mut stream = DASHStream::new(real_demux);
        if !stream.init(format, tracker) {
            return None;
        }
        Some(stream)
    }

    /// Variant of `create` returning a `VlcResult<DASHStream>` for Rust callers.
    pub fn create_result(
        &self,
        real_demux: DemuxContext,
        format: StreamFormat,
        tracker: SegmentTracker,
    ) -> VlcResult<DASHStream> {
        self.create(real_demux, format, tracker).ok_or_else(|| {
            VlcError::Unsupported(format!("cannot initialize DASH stream for format {format}"))
        })
    }
}

impl AbstractStreamFactory for DASHStreamFactory {
    type Stream = DASHStream;

    fn create(
        &self,
        real_demux: DemuxContext,
        format: StreamFormat,
        tracker: SegmentTracker,
    ) -> Option<DASHStream> {
        DASHStreamFactory::create(self, real_demux, format, tracker)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dash_stream_new_demux_selects_expected_modules_and_kinds() {
        let stream = DASHStream::new(DemuxContext::new(1, "dash"));
        let obj = VlcObjectRef::new(1, "dash");
        let out = EsOutRef { id: 10 };
        let src = SourceStreamRef {
            id: 20,
            reset_count: 0,
        };

        let mp4 = stream
            .new_demux(&obj, &StreamFormat::new(StreamFormatType::MP4), &out, &src)
            .expect("MP4 demuxer");
        assert_eq!(mp4.module_name(), "mp4");
        assert_eq!(mp4.kind(), DemuxerKind::Standard);
        assert!(mp4.always_starts_from_zero());
        assert!(!mp4.bitstream_switch_compatible());

        let ts = stream
            .new_demux(
                &obj,
                &StreamFormat::new(StreamFormatType::MPEG2TS),
                &out,
                &src,
            )
            .expect("TS demuxer");
        assert_eq!(ts.module_name(), "ts");
        assert_eq!(ts.kind(), DemuxerKind::Standard);

        let webm = stream
            .new_demux(&obj, &StreamFormat::new(StreamFormatType::WebM), &out, &src)
            .expect("WebM demuxer");
        assert_eq!(webm.module_name(), "mkv_trusted");
        assert_eq!(webm.kind(), DemuxerKind::Standard);

        let vtt = stream
            .new_demux(
                &obj,
                &StreamFormat::new(StreamFormatType::WebVTT),
                &out,
                &src,
            )
            .expect("WebVTT demuxer");
        assert_eq!(vtt.module_name(), "webvtt");
        assert_eq!(vtt.kind(), DemuxerKind::Slave);
        assert!(!vtt.needs_restart_on_seek());

        let ttml = stream
            .new_demux(&obj, &StreamFormat::new(StreamFormatType::TTML), &out, &src)
            .expect("TTML demuxer");
        assert_eq!(ttml.module_name(), "ttml");
        assert_eq!(ttml.kind(), DemuxerKind::Slave);

        assert!(stream
            .new_demux(
                &obj,
                &StreamFormat::new(StreamFormatType::Unsupported),
                &out,
                &src,
            )
            .is_none());
        assert!(stream
            .new_demux(&obj, &StreamFormat::new(StreamFormatType::Ogg), &out, &src)
            .is_none());
    }

    #[test]
    fn dash_stream_factory_initializes_valid_formats_and_rejects_unsupported() {
        let factory = DASHStreamFactory::new();

        let unsupported = factory.create(
            DemuxContext::new(2, "dash"),
            StreamFormat::new(StreamFormatType::Unsupported),
            SegmentTracker::default(),
        );
        assert!(unsupported.is_none());

        let err = factory
            .create_result(
                DemuxContext::new(2, "dash"),
                StreamFormat::new(StreamFormatType::Unsupported),
                SegmentTracker::default(),
            )
            .unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        let tracker = SegmentTracker::new(
            StreamRole {
                default: true,
                auto_selectable: true,
            },
            vlc_tick_from_ms(500),
        );
        let stream = factory
            .create(
                DemuxContext::new(3, "dash"),
                StreamFormat::from_mime("video/webm"),
                tracker,
            )
            .expect("WebM stream should initialize");

        assert!(stream.is_initialized());
        assert_eq!(stream.format().kind(), StreamFormatType::WebM);
        assert_eq!(stream.base.es_priority, ES_PRIORITY_MIN + 10);
        let st = stream.base.segment_tracker.as_ref().unwrap();
        assert!(st.listener_registered);
        assert!(st.buffering_active);
    }

    #[test]
    fn double_init_fails_and_slave_demuxer_advances_deadline() {
        let mut stream = DASHStream::new(DemuxContext::new(4, "dash"));
        assert!(stream.init(
            StreamFormat::new(StreamFormatType::TTML),
            SegmentTracker::default(),
        ));
        assert!(!stream.init(
            StreamFormat::new(StreamFormatType::MP4),
            SegmentTracker::default(),
        ));

        let mut slave = SlaveDemuxer::new(
            VlcObjectRef::new(4, "dash"),
            "webvtt",
            EsOutRef { id: 1 },
            SourceStreamRef::default(),
        );
        assert_eq!(slave.demux(0), DemuxerStatus::Eof);
        assert!(slave.create());
        assert_eq!(slave.demux(vlc_tick_from_ms(100)), DemuxerStatus::Success);
        assert_eq!(
            slave.last_demux_time,
            VLC_TICK_0 + vlc_tick_from_ms(100) + SLAVE_DEMUX_STEP_TICKS
        );
        slave.destroy();
        assert_eq!(slave.inner.source.reset_count, 1);
    }
}
