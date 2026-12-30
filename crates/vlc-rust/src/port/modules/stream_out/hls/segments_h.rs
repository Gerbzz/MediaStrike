//! Pure-Rust port of `videolan/vlc` `modules/stream_out/hls/segments.h` (and its
//! segment-queue contract from `modules/stream_out/hls/segments.c` / `hls.h`).
//!
//! Upstream provenance:
//! - Source: `modules/stream_out/hls/segments.h`
//! - Copyright (C) 2023 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides self-contained HLS segment queue types and management
//! operations (initialization, capacity-bounded segment insertion, iteration,
//! head lookup, and clearing) without external dependencies or `unsafe` code.

use std::collections::VecDeque;

use crate::prelude::{VlcError, VlcFrame, VlcResult, VlcTick};

/// HLS playlist container/format type (`enum hls_playlist_type` from `hls.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum HlsPlaylistType {
    /// MPEG-2 Transport Stream segments (`.ts`, `video/MP2T`).
    #[default]
    Ts = 0,
    /// Fragmented MP4 segments (`.m4s`, `video/mp4`).
    Mp4 = 1,
    /// WebVTT subtitle segments (`.vtt`, `text/vtt`).
    WebVtt = 2,
}

impl HlsPlaylistType {
    /// Canonical string representations (`HLS_PLAYLIST_TYPE_STRINGS`).
    pub const STRINGS: [&'static str; 3] = ["ts", "fmp4", "webvtt"];

    /// Parses a playlist type string (`"ts"`, `"fmp4"`, `"webvtt"`).
    pub fn from_str_name(s: &str) -> VlcResult<Self> {
        match s {
            "ts" => Ok(Self::Ts),
            "fmp4" => Ok(Self::Mp4),
            "webvtt" => Ok(Self::WebVtt),
            _ => Err(VlcError::NotFound(format!("unknown HLS playlist type: {s}"))),
        }
    }

    /// Returns the playlist type string identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ts => "ts",
            Self::Mp4 => "fmp4",
            Self::WebVtt => "webvtt",
        }
    }

    /// Returns the segment file extension for this playlist type.
    pub const fn file_extension(self) -> &'static str {
        match self {
            Self::Ts => "ts",
            Self::Mp4 => "m4s",
            Self::WebVtt => "vtt",
        }
    }

    /// Returns the HTTP MIME type for segments of this playlist type.
    pub const fn mime(self) -> &'static str {
        match self {
            Self::Ts => "video/MP2T",
            Self::Mp4 => "video/mp4",
            Self::WebVtt => "text/vtt",
        }
    }
}

/// Global HLS output configuration (`struct hls_config` from `hls.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HlsConfig {
    pub base_url: String,
    pub outdir: Option<String>,
    pub max_segments: u32,
    pub pace: bool,
    pub segment_length: VlcTick,
    pub max_segment_length: VlcTick,
    pub max_memory: usize,
    pub preferred_type: HlsPlaylistType,
    pub legacy_codecs: bool,
}

impl Default for HlsConfig {
    fn default() -> Self {
        Self {
            base_url: String::new(),
            outdir: None,
            max_segments: 0,
            pace: false,
            segment_length: 0,
            max_segment_length: 0,
            max_memory: 0,
            preferred_type: HlsPlaylistType::Ts,
            legacy_codecs: false,
        }
    }
}

impl HlsConfig {
    /// Returns `true` when in-memory segment storage is enabled (`outdir == NULL`).
    pub fn is_mem_storage_enabled(&self) -> bool {
        self.outdir.is_none()
    }
}

/// Storage configuration for an individual segment (`struct hls_storage_config`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HlsStorageConfig {
    pub name: String,
    pub mime: &'static str,
}

/// Self-contained segment storage backing (`struct hls_storage` / `hls_storage_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HlsStorage {
    pub name: String,
    pub mime: &'static str,
    data: Vec<u8>,
}

impl HlsStorage {
    /// Creates an `HlsStorage` by concatenating a chain of `VlcFrame` blocks.
    pub fn from_frames(
        content: &[VlcFrame],
        config: HlsStorageConfig,
        hls_config: &HlsConfig,
    ) -> VlcResult<Self> {
        let total_len: usize = content.iter().map(|f| f.data.len()).sum();
        if hls_config.max_memory != 0 && total_len > hls_config.max_memory {
            return Err(VlcError::NoMem);
        }
        let mut data = Vec::with_capacity(total_len);
        for frame in content {
            data.extend_from_slice(&frame.data);
        }
        Ok(Self {
            name: config.name,
            mime: config.mime,
            data,
        })
    }

    /// Creates an `HlsStorage` from raw bytes.
    pub fn from_bytes(
        bytes: Vec<u8>,
        config: HlsStorageConfig,
        hls_config: &HlsConfig,
    ) -> VlcResult<Self> {
        if hls_config.max_memory != 0 && bytes.len() > hls_config.max_memory {
            return Err(VlcError::NoMem);
        }
        Ok(Self {
            name: config.name,
            mime: config.mime,
            data: bytes,
        })
    }

    /// Returns a slice of the stored segment bytes (`get_content`).
    pub fn get_content(&self) -> &[u8] {
        &self.data
    }

    /// Returns the byte size of the stored segment (`hls_storage_GetSize`).
    pub fn size(&self) -> usize {
        self.data.len()
    }
}

/// Callback signature invoked by the HTTP server when serving a segment (`httpd_callback_t`).
pub type HttpdCallback = fn(&HlsStorage) -> VlcResult<Vec<u8>>;

/// Opaque reference to an HTTP daemon host (`httpd_host_t *`).
pub type HttpdHostRef = u64;

/// Registered HTTP URL endpoint for a segment (`httpd_url_t *`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HttpdUrl {
    pub host_ref: HttpdHostRef,
    pub path: String,
    pub callback: Option<HttpdCallback>,
}

/// A single HLS media segment (`struct hls_segment` / `hls_segment_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HlsSegment {
    pub url: String,
    pub id: u32,
    pub length: VlcTick,
    pub storage: Option<HlsStorage>,
    pub http_url: Option<HttpdUrl>,
}

/// Configuration for initializing an [`HlsSegmentQueue`] (`struct hls_segment_queue_config`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HlsSegmentQueueConfig {
    pub playlist_id: u32,
    pub playlist_type: HlsPlaylistType,
    pub httpd_ref: Option<HttpdHostRef>,
    pub httpd_callback: Option<HttpdCallback>,
}

/// Bounded/unbounded FIFO queue of HLS segments (`hls_segment_queue_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HlsSegmentQueue {
    pub playlist_id: u32,
    pub total_segments: u32,
    pub httpd_ref: Option<HttpdHostRef>,
    pub httpd_callback: Option<HttpdCallback>,
    pub file_extension: &'static str,
    pub mime: &'static str,
    pub hls_config: HlsConfig,
    pub segments: VecDeque<HlsSegment>,
}

impl HlsSegmentQueue {
    /// Initializes a segment queue (`hls_segment_queue_Init`).
    pub fn init(config: &HlsSegmentQueueConfig, hls_config: HlsConfig) -> Self {
        Self {
            playlist_id: config.playlist_id,
            total_segments: 0,
            httpd_ref: config.httpd_ref,
            httpd_callback: config.httpd_callback,
            file_extension: config.playlist_type.file_extension(),
            mime: config.playlist_type.mime(),
            hls_config,
            segments: VecDeque::new(),
        }
    }

    /// Removes and destroys all segments in the queue (`hls_segment_queue_Clear`).
    pub fn clear(&mut self) {
        self.segments.clear();
    }

    /// Returns `true` if the queue has reached its configured maximum segment window
    /// (`hls_segment_queue_IsAtMaxCapacity`).
    ///
    /// Note: Matches upstream `max_segments != 0 && max_segments <= total_segments`.
    pub fn is_at_max_capacity(&self) -> bool {
        self.hls_config.max_segments != 0 && self.hls_config.max_segments <= self.total_segments
    }

    /// Returns the oldest (first) segment in the queue (`hls_segment_GetFirst`).
    pub fn first(&self) -> Option<&HlsSegment> {
        self.segments.front()
    }

    /// Iterates over segments in insertion order (`hls_segment_queue_Foreach_const`).
    pub fn iter(&self) -> std::collections::vec_deque::Iter<'_, HlsSegment> {
        self.segments.iter()
    }

    /// Mutably iterates over segments in insertion order (`hls_segment_queue_Foreach`).
    pub fn iter_mut(&mut self) -> std::collections::vec_deque::IterMut<'_, HlsSegment> {
        self.segments.iter_mut()
    }

    /// Adds a new segment built from a chain of `VlcFrame` blocks to the queue
    /// (`hls_segment_queue_NewSegment`).
    ///
    /// If the queue is at max capacity (`is_at_max_capacity()`), the oldest
    /// segment is popped and dropped before appending the new segment.
    pub fn new_segment(&mut self, content: &[VlcFrame], length: VlcTick) -> VlcResult<()> {
        let id = self.total_segments;
        let next_total = self
            .total_segments
            .checked_add(1)
            .ok_or_else(|| VlcError::Generic("HLS segment counter overflow".to_string()))?;

        let relative_name = format!(
            "playlist-{}-{}.{}",
            self.playlist_id, id, self.file_extension
        );
        let url = format!("{}/{}", self.hls_config.base_url, relative_name);

        let storage_conf = HlsStorageConfig {
            name: relative_name,
            mime: self.mime,
        };
        let storage = HlsStorage::from_frames(content, storage_conf, &self.hls_config)?;

        let http_url = self.httpd_ref.map(|host_ref| HttpdUrl {
            host_ref,
            path: url.clone(),
            callback: self.httpd_callback,
        });

        if self.is_at_max_capacity() {
            let popped = self.segments.pop_front();
            debug_assert!(popped.is_some());
        }

        self.total_segments = next_total;
        self.segments.push_back(HlsSegment {
            url,
            id,
            length,
            storage: Some(storage),
            http_url,
        });

        Ok(())
    }
}

/// Functional wrapper matching `hls_segment_queue_Init`.
pub fn hls_segment_queue_init(
    config: &HlsSegmentQueueConfig,
    hls_config: HlsConfig,
) -> HlsSegmentQueue {
    HlsSegmentQueue::init(config, hls_config)
}

/// Functional wrapper matching `hls_segment_queue_Clear`.
pub fn hls_segment_queue_clear(queue: &mut HlsSegmentQueue) {
    queue.clear();
}

/// Functional wrapper matching `hls_segment_queue_NewSegment`.
pub fn hls_segment_queue_new_segment(
    queue: &mut HlsSegmentQueue,
    content: &[VlcFrame],
    length: VlcTick,
) -> VlcResult<()> {
    queue.new_segment(content, length)
}

/// Functional wrapper matching `hls_segment_queue_IsAtMaxCapacity`.
pub fn hls_segment_queue_is_at_max_capacity(queue: &HlsSegmentQueue) -> bool {
    queue.is_at_max_capacity()
}

/// Functional wrapper matching `hls_segment_GetFirst`.
pub fn hls_segment_get_first(queue: &HlsSegmentQueue) -> Option<&HlsSegment> {
    queue.first()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::vlc_tick_from_sec;

    fn sample_hls_config(max_segments: u32) -> HlsConfig {
        HlsConfig {
            base_url: "http://localhost:8080/hls".to_string(),
            outdir: None,
            max_segments,
            pace: false,
            segment_length: vlc_tick_from_sec(4),
            max_segment_length: vlc_tick_from_sec(6),
            max_memory: 0,
            preferred_type: HlsPlaylistType::Ts,
            legacy_codecs: false,
        }
    }

    #[test]
    fn init_sets_extension_and_mime_for_each_playlist_type() {
        let cfg_ts = HlsSegmentQueueConfig {
            playlist_id: 0,
            playlist_type: HlsPlaylistType::Ts,
            httpd_ref: None,
            httpd_callback: None,
        };
        let q_ts = hls_segment_queue_init(&cfg_ts, sample_hls_config(3));
        assert_eq!(q_ts.file_extension, "ts");
        assert_eq!(q_ts.mime, "video/MP2T");
        assert_eq!(q_ts.total_segments, 0);
        assert!(hls_segment_get_first(&q_ts).is_none());

        let cfg_mp4 = HlsSegmentQueueConfig {
            playlist_id: 1,
            playlist_type: HlsPlaylistType::Mp4,
            httpd_ref: Some(42),
            httpd_callback: None,
        };
        let q_mp4 = hls_segment_queue_init(&cfg_mp4, sample_hls_config(3));
        assert_eq!(q_mp4.file_extension, "m4s");
        assert_eq!(q_mp4.mime, "video/mp4");

        let cfg_vtt = HlsSegmentQueueConfig {
            playlist_id: 2,
            playlist_type: HlsPlaylistType::WebVtt,
            httpd_ref: None,
            httpd_callback: None,
        };
        let q_vtt = hls_segment_queue_init(&cfg_vtt, sample_hls_config(3));
        assert_eq!(q_vtt.file_extension, "vtt");
        assert_eq!(q_vtt.mime, "text/vtt");
    }

    #[test]
    fn new_segment_evicts_oldest_when_at_max_capacity() {
        let cfg = HlsSegmentQueueConfig {
            playlist_id: 7,
            playlist_type: HlsPlaylistType::Mp4,
            httpd_ref: Some(1),
            httpd_callback: None,
        };
        let mut queue = hls_segment_queue_init(&cfg, sample_hls_config(2));

        let seg_len = vlc_tick_from_sec(2);
        for i in 0..4u8 {
            let frames = vec![VlcFrame::new(vec![i, i + 10])];
            hls_segment_queue_new_segment(&mut queue, &frames, seg_len).unwrap();
        }

        assert!(hls_segment_queue_is_at_max_capacity(&queue));
        assert_eq!(queue.total_segments, 4);
        assert_eq!(queue.segments.len(), 2);

        let first = hls_segment_get_first(&queue).expect("first segment present");
        assert_eq!(first.id, 2);
        assert_eq!(first.url, "http://localhost:8080/hls/playlist-7-2.m4s");
        assert_eq!(first.length, seg_len);
        assert_eq!(
            first.storage.as_ref().unwrap().get_content(),
            &[2u8, 12u8]
        );
        assert_eq!(
            first.http_url.as_ref().unwrap().path,
            "http://localhost:8080/hls/playlist-7-2.m4s"
        );

        let ids: Vec<u32> = queue.iter().map(|s| s.id).collect();
        assert_eq!(ids, vec![2, 3]);

        hls_segment_queue_clear(&mut queue);
        assert!(queue.segments.is_empty());
    }

    #[test]
    fn unbounded_queue_never_evicts_and_respects_max_memory() {
        let cfg = HlsSegmentQueueConfig {
            playlist_id: 0,
            playlist_type: HlsPlaylistType::Ts,
            httpd_ref: None,
            httpd_callback: None,
        };
        let mut hls_cfg = sample_hls_config(0);
        hls_cfg.max_memory = 4;
        let mut queue = hls_segment_queue_init(&cfg, hls_cfg);

        assert!(!hls_segment_queue_is_at_max_capacity(&queue));

        let ok_frames = vec![VlcFrame::new(vec![1, 2]), VlcFrame::new(vec![3, 4])];
        hls_segment_queue_new_segment(&mut queue, &ok_frames, vlc_tick_from_sec(1)).unwrap();
        assert_eq!(queue.segments.len(), 1);
        assert!(!hls_segment_queue_is_at_max_capacity(&queue));

        let too_big = vec![VlcFrame::new(vec![1, 2, 3, 4, 5])];
        let err = hls_segment_queue_new_segment(&mut queue, &too_big, vlc_tick_from_sec(1));
        assert_eq!(err, Err(VlcError::NoMem));
        assert_eq!(queue.total_segments, 1);
    }

    #[test]
    fn playlist_type_roundtrip_parsing() {
        for (idx, name) in HlsPlaylistType::STRINGS.iter().enumerate() {
            let parsed = HlsPlaylistType::from_str_name(name).unwrap();
            assert_eq!(parsed as usize, idx);
            assert_eq!(parsed.as_str(), *name);
        }
        assert!(HlsPlaylistType::from_str_name("invalid").is_err());
    }
}
