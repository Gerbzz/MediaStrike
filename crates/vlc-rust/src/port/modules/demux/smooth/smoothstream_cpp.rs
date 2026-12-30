//! Pure-Rust port of `videolan/vlc` `modules/demux/smooth/SmoothStream.cpp`.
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

use crate::prelude::*;

/// Adaptive stream format classification mirroring `adaptive::StreamFormat::Type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamFormatType {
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
    #[default]
    Unknown,
}

/// Adaptive stream container format wrapper mirroring `adaptive::StreamFormat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct StreamFormat {
    kind: StreamFormatType,
}

impl StreamFormat {
    /// Number of bytes peeked to probe adaptive stream format (`StreamFormat::PEEK_SIZE`).
    pub const PEEK_SIZE: usize = 4096;

    /// Constructs a `StreamFormat` from a format kind.
    pub const fn new(kind: StreamFormatType) -> Self {
        Self { kind }
    }

    /// Returns the underlying `StreamFormatType`.
    pub const fn kind(self) -> StreamFormatType {
        self.kind
    }

    /// Returns the canonical format name matching `StreamFormat::str()`.
    pub const fn as_str(self) -> &'static str {
        match self.kind {
            StreamFormatType::Unsupported => "unsupported",
            StreamFormatType::Mpeg2Ts => "ts",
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

/// Stream role priority metadata used during `AbstractStream::init`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct StreamRole {
    pub is_default: bool,
    pub auto_selectable: bool,
}

impl Default for StreamRole {
    fn default() -> Self {
        Self {
            is_default: false,
            auto_selectable: true,
        }
    }
}

/// ES priority constants from `vlc_es_out.h` used by `AbstractStream::init`.
pub const ES_PRIORITY_NOT_DEFAULTABLE: i32 = -1;
pub const ES_PRIORITY_MIN: i32 = 0;

/// Minimal self-contained segment tracker state required by `SmoothStream::init`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SegmentTracker {
    playback_time: VlcTick,
    role: StreamRole,
    buffering_active: bool,
    listener_registered: bool,
}

impl SegmentTracker {
    /// Creates a new `SegmentTracker` starting at `playback_time`.
    pub const fn new(playback_time: VlcTick, role: StreamRole) -> Self {
        Self {
            playback_time,
            role,
            buffering_active: false,
            listener_registered: false,
        }
    }

    /// Returns the tracker's current playback time.
    pub const fn playback_time(&self) -> VlcTick {
        self.playback_time
    }

    /// Returns the tracker's stream role.
    pub const fn stream_role(&self) -> StreamRole {
        self.role
    }

    /// Registers an abstract stream listener (`SegmentTracker::registerListener`).
    pub fn register_listener(&mut self) {
        self.listener_registered = true;
    }

    /// Updates buffering state notification (`SegmentTracker::notifyBufferingState`).
    pub fn notify_buffering_state(&mut self, active: bool) {
        self.buffering_active = active;
    }

    /// Reports whether a stream listener has been registered.
    pub const fn is_listener_registered(&self) -> bool {
        self.listener_registered
    }

    /// Reports whether buffering is currently active.
    pub const fn is_buffering_active(&self) -> bool {
        self.buffering_active
    }
}

/// Constructed inner demuxer instance returned by `SmoothStream::new_demux`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SmoothDemuxer {
    pub object_name: String,
    pub module_name: &'static str,
    pub format: StreamFormat,
    pub source_id: u64,
    pub es_priority: i32,
}

/// Pure-Rust port of `smooth::SmoothStream`.
///
/// Extends adaptive `AbstractStream` behavior for Microsoft Smooth Streaming:
/// - Forces `might_always_start_from_zero = true` on construction so fragment
///   timestamps originating at zero are anchored to `VLC_TICK_0 + playback_time`.
/// - Restricts `new_demux` strictly to `StreamFormatType::Mp4`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SmoothStream {
    pub real_demux_name: String,
    pub format: StreamFormat,
    pub might_always_start_from_zero: bool,
    pub initialized: bool,
    pub expected_timestamp: VlcTick,
    pub es_priority: i32,
    pub eof: bool,
    pub valid: bool,
    pub disabled: bool,
    pub contiguous: bool,
}

impl SmoothStream {
    /// Constructs a `SmoothStream` (`SmoothStream::SmoothStream(demux_t *demux)`).
    ///
    /// Matches upstream initialization of `AbstractStream(demux)` followed by
    /// `mightalwaysstartfromzero = true;`.
    pub fn new(real_demux_name: impl Into<String>) -> Self {
        Self {
            real_demux_name: real_demux_name.into(),
            format: StreamFormat::new(StreamFormatType::Unknown),
            might_always_start_from_zero: true,
            initialized: false,
            expected_timestamp: VLC_TICK_INVALID,
            es_priority: ES_PRIORITY_MIN,
            eof: false,
            valid: true,
            disabled: false,
            contiguous: true,
        }
    }

    /// Initializes the stream with `format` and `tracker` (`AbstractStream::init`).
    pub fn init(&mut self, format: StreamFormat, tracker: &mut SegmentTracker) -> VlcResult<()> {
        if format == StreamFormatType::Unsupported {
            return Err(VlcError::Unsupported(
                "unsupported SmoothStream format".to_string(),
            ));
        }
        if self.initialized {
            return Err(VlcError::Generic(
                "SmoothStream already initialized".to_string(),
            ));
        }

        let role = tracker.stream_role();
        if role.is_default && role.auto_selectable {
            self.es_priority = ES_PRIORITY_MIN + 10;
        } else if !role.auto_selectable {
            self.es_priority = ES_PRIORITY_NOT_DEFAULTABLE;
        }

        self.format = format;
        tracker.register_listener();
        tracker.notify_buffering_state(true);

        if self.might_always_start_from_zero {
            self.expected_timestamp = VLC_TICK_0.saturating_add(tracker.playback_time());
        }

        self.initialized = true;
        Ok(())
    }

    /// Base `AbstractStream::newDemux` dispatch for adaptive formats.
    fn abstract_new_demux(
        &self,
        object_name: &str,
        format: StreamFormat,
        source_id: u64,
    ) -> Option<SmoothDemuxer> {
        let module_name = match format.kind() {
            StreamFormatType::Mp4 => "mp4",
            StreamFormatType::Mpeg2Ts => "ts",
            _ => return None,
        };

        Some(SmoothDemuxer {
            object_name: object_name.to_string(),
            module_name,
            format,
            source_id,
            es_priority: self.es_priority,
        })
    }

    /// Creates a demuxer for `format` (`SmoothStream::newDemux`).
    ///
    /// Upstream `SmoothStream.cpp` permits only `StreamFormat::Type::MP4`,
    /// returning `nullptr` for all other formats before delegating to
    /// `AbstractStream::newDemux`.
    pub fn new_demux(
        &self,
        object_name: &str,
        format: StreamFormat,
        source_id: u64,
    ) -> Option<SmoothDemuxer> {
        if format != StreamFormatType::Mp4 {
            return None;
        }
        self.abstract_new_demux(object_name, format, source_id)
    }
}

/// Pure-Rust port of `smooth::SmoothStreamFactory`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct SmoothStreamFactory;

impl SmoothStreamFactory {
    /// Creates and initializes a `SmoothStream` (`SmoothStreamFactory::create`).
    ///
    /// Returns `Err` if `SmoothStream::init` fails, mirroring upstream `delete stream; return nullptr;`.
    pub fn create(
        &self,
        real_demux_name: impl Into<String>,
        format: StreamFormat,
        tracker: &mut SegmentTracker,
    ) -> VlcResult<SmoothStream> {
        let mut stream = SmoothStream::new(real_demux_name);
        stream.init(format, tracker)?;
        Ok(stream)
    }

    /// Convenience wrapper returning `Option<SmoothStream>` matching C++ nullable pointer semantics.
    pub fn try_create(
        &self,
        real_demux_name: impl Into<String>,
        format: StreamFormat,
        tracker: &mut SegmentTracker,
    ) -> Option<SmoothStream> {
        self.create(real_demux_name, format, tracker).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_sets_might_always_start_from_zero() {
        let stream = SmoothStream::new("smooth");
        assert!(stream.might_always_start_from_zero);
        assert_eq!(stream.format, StreamFormatType::Unknown);
        assert!(!stream.initialized);
        assert_eq!(stream.expected_timestamp, VLC_TICK_INVALID);
    }

    #[test]
    fn new_demux_accepts_only_mp4() {
        let stream = SmoothStream::new("smooth");

        let mp4 = stream.new_demux("demux0", StreamFormat::new(StreamFormatType::Mp4), 42);
        assert_eq!(
            mp4,
            Some(SmoothDemuxer {
                object_name: "demux0".to_string(),
                module_name: "mp4",
                format: StreamFormat::new(StreamFormatType::Mp4),
                source_id: 42,
                es_priority: ES_PRIORITY_MIN,
            })
        );

        for rejected in [
            StreamFormatType::Mpeg2Ts,
            StreamFormatType::WebM,
            StreamFormatType::Ogg,
            StreamFormatType::Unsupported,
            StreamFormatType::Unknown,
        ] {
            assert!(
                stream
                    .new_demux("demux0", StreamFormat::new(rejected), 42)
                    .is_none()
            );
        }
    }

    #[test]
    fn factory_create_initializes_stream_and_expected_timestamp() {
        let factory = SmoothStreamFactory;
        let mut tracker = SegmentTracker::new(
            vlc_tick_from_sec(12),
            StreamRole {
                is_default: true,
                auto_selectable: true,
            },
        );

        let stream = factory
            .create(
                "smooth-demux",
                StreamFormat::new(StreamFormatType::Mp4),
                &mut tracker,
            )
            .expect("MP4 SmoothStream initialization should succeed");

        assert!(stream.initialized);
        assert!(stream.might_always_start_from_zero);
        assert_eq!(stream.es_priority, ES_PRIORITY_MIN + 10);
        assert_eq!(
            stream.expected_timestamp,
            VLC_TICK_0 + vlc_tick_from_sec(12)
        );
        assert!(tracker.is_listener_registered());
        assert!(tracker.is_buffering_active());
    }

    #[test]
    fn factory_create_fails_on_unsupported_or_double_init() {
        let factory = SmoothStreamFactory;
        let mut tracker = SegmentTracker::new(0, StreamRole::default());

        assert!(
            factory
                .try_create(
                    "smooth-demux",
                    StreamFormat::new(StreamFormatType::Unsupported),
                    &mut tracker
                )
                .is_none()
        );
        assert!(!tracker.is_listener_registered());
        assert!(!tracker.is_buffering_active());

        let mut stream = factory
            .create(
                "smooth-demux",
                StreamFormat::new(StreamFormatType::Mp4),
                &mut tracker,
            )
            .expect("first init should succeed");
        let second = stream.init(StreamFormat::new(StreamFormatType::Mp4), &mut tracker);
        assert!(second.is_err());
    }
}
