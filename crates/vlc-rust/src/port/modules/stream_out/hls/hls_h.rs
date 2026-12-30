//! Pure-Rust port of `videolan/vlc` `modules/stream_out/hls/hls.h`.
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (`LGPL-2.1-or-later`).

use std::fmt;
use std::str::FromStr;

use crate::prelude::*;

/// HLS playlist container/segment format (`enum hls_playlist_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum HlsPlaylistType {
    /// MPEG-2 Transport Stream segments (`HLS_PLAYLIST_TYPE_TS = 0`).
    #[default]
    Ts = 0,
    /// Fragmented MP4 segments (`HLS_PLAYLIST_TYPE_MP4`).
    Mp4 = 1,
    /// WebVTT subtitle segments (`HLS_PLAYLIST_TYPE_WEBVTT`).
    WebVtt = 2,
}

/// String representations indexed by [`HlsPlaylistType`] (`HLS_PLAYLIST_TYPE_STRINGS`).
pub const HLS_PLAYLIST_TYPE_STRINGS: [&str; 3] = ["ts", "fmp4", "webvtt"];

impl HlsPlaylistType {
    /// Returns the canonical HLS string identifier for this playlist type.
    pub const fn as_str(self) -> &'static str {
        HLS_PLAYLIST_TYPE_STRINGS[self as usize]
    }

    /// Parses an `HlsPlaylistType` from an optional string (`hls_playlist_type_FromString`).
    pub fn from_optional_str(value: Option<&str>) -> VlcResult<Self> {
        match value {
            Some(s) => hls_playlist_type_from_string(s),
            None => Err(VlcError::NotFound("playlist type string is null".to_owned())),
        }
    }
}

impl fmt::Display for HlsPlaylistType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for HlsPlaylistType {
    type Err = VlcError;

    fn from_str(s: &str) -> VlcResult<Self> {
        hls_playlist_type_from_string(s)
    }
}

/// Parses an HLS playlist type string (`hls_playlist_type_FromString`).
///
/// Matches `"ts"`, `"fmp4"`, or `"webvtt"` exactly; returns `VlcError::NotFound`
/// (analogous to `-ENOENT`) for any unrecognized value.
pub fn hls_playlist_type_from_string(s: &str) -> VlcResult<HlsPlaylistType> {
    for (idx, &candidate) in HLS_PLAYLIST_TYPE_STRINGS.iter().enumerate() {
        if s == candidate {
            return match idx {
                0 => Ok(HlsPlaylistType::Ts),
                1 => Ok(HlsPlaylistType::Mp4),
                2 => Ok(HlsPlaylistType::WebVtt),
                _ => Err(VlcError::NotFound(format!("unknown HLS playlist type: {s}"))),
            };
        }
    }
    Err(VlcError::NotFound(format!("unknown HLS playlist type: {s}")))
}

/// Converts kilobytes (decimal SI, 1000-byte units) to bytes (`BYTES_FROM_KB`).
pub const fn bytes_from_kb(kb: usize) -> usize {
    kb.saturating_mul(1000)
}

/// Converts bytes to kilobytes (decimal SI, 1000-byte units) (`BYTES_TO_KB`).
pub const fn bytes_to_kb(bytes: usize) -> usize {
    bytes / 1000
}

/// HLS stream output configuration (`struct hls_config`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct HlsConfig {
    /// Base URL prefixed to media/playlist URIs (`base_url`).
    pub base_url: Option<String>,
    /// Output directory path; `None` enables in-memory segment storage (`outdir`).
    pub outdir: Option<String>,
    /// Maximum number of segments retained in the sliding playlist (`max_segments`).
    pub max_segments: u32,
    /// Whether output pacing is enabled (`pace`).
    pub pace: bool,
    /// Target segment duration in VLC ticks (`segment_length`).
    pub segment_length: VlcTick,
    /// Maximum allowed segment duration in VLC ticks (`max_segment_length`).
    pub max_segment_length: VlcTick,
    /// Maximum memory budget in bytes for in-memory segment storage (`max_memory`).
    pub max_memory: usize,
    /// Preferred container/playlist type (`preferred_type`).
    pub preferred_type: HlsPlaylistType,
    /// Whether legacy codec strings should be emitted (`legacy_codecs`).
    pub legacy_codecs: bool,
}

impl HlsConfig {
    /// Releases owned path/URL strings (`hls_config_Clean`).
    pub fn clean(&mut self) {
        self.base_url = None;
        self.outdir = None;
    }

    /// Returns `true` when in-memory storage is enabled (`outdir` is `None`)
    /// (`hls_config_IsMemStorageEnabled`).
    pub fn is_mem_storage_enabled(&self) -> bool {
        self.outdir.is_none()
    }
}

/// Releases owned path/URL strings on an [`HlsConfig`] (`hls_config_Clean`).
pub fn hls_config_clean(config: &mut HlsConfig) {
    config.clean();
}

/// Returns `true` when in-memory storage is enabled on `config`
/// (`hls_config_IsMemStorageEnabled`).
pub fn hls_config_is_mem_storage_enabled(config: &HlsConfig) -> bool {
    config.is_mem_storage_enabled()
}

/// Trait representing the HLS subtitle segmenter mux contract declared in `hls.h`
/// (`struct hls_sub_segmenter`, `CreateSubtitleSegmenter`,
/// `hls_sub_segmenter_SignalStreamUpdate`).
pub trait SubtitleSegmenterMux {
    /// Signals a stream timing update to the subtitle segmenter
    /// (`hls_sub_segmenter_SignalStreamUpdate`).
    fn signal_stream_update(&mut self, tick: VlcTick);
}

/// Pure-Rust representation of the HLS subtitle segmenter state (`struct hls_sub_segmenter`)
/// configured from an [`HlsConfig`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HlsSubSegmenter {
    /// Snapshot of the HLS configuration associated with this segmenter.
    pub config: HlsConfig,
    /// Most recent stream update timestamp signaled to the segmenter.
    pub last_stream_update: VlcTick,
    /// Total number of stream update signals received.
    pub stream_update_count: u64,
}

impl HlsSubSegmenter {
    /// Creates a new subtitle segmenter configured from `config`
    /// (`CreateSubtitleSegmenter`).
    pub fn new(config: &HlsConfig) -> VlcResult<Self> {
        if config.segment_length < 0 || config.max_segment_length < 0 {
            return Err(VlcError::InvalidArg(
                "segment_length and max_segment_length must be non-negative".to_owned(),
            ));
        }
        Ok(Self {
            config: config.clone(),
            last_stream_update: VLC_TICK_INVALID,
            stream_update_count: 0,
        })
    }

    /// Returns whether the segmenter is operating in memory-backed mode.
    pub fn is_mem_storage_enabled(&self) -> bool {
        self.config.is_mem_storage_enabled()
    }
}

impl SubtitleSegmenterMux for HlsSubSegmenter {
    fn signal_stream_update(&mut self, tick: VlcTick) {
        self.last_stream_update = tick;
        self.stream_update_count = self.stream_update_count.saturating_add(1);
    }
}

/// Creates a subtitle segmenter instance from an [`HlsConfig`]
/// (`CreateSubtitleSegmenter`).
pub fn create_subtitle_segmenter(config: &HlsConfig) -> VlcResult<HlsSubSegmenter> {
    HlsSubSegmenter::new(config)
}

/// Signals a stream update tick to a subtitle segmenter
/// (`hls_sub_segmenter_SignalStreamUpdate`).
pub fn hls_sub_segmenter_signal_stream_update<M: SubtitleSegmenterMux + ?Sized>(
    mux: &mut M,
    tick: VlcTick,
) {
    mux.signal_stream_update(tick);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playlist_type_string_roundtrip_and_invalid() {
        assert_eq!(HLS_PLAYLIST_TYPE_STRINGS, ["ts", "fmp4", "webvtt"]);
        assert_eq!(hls_playlist_type_from_string("ts"), Ok(HlsPlaylistType::Ts));
        assert_eq!(
            hls_playlist_type_from_string("fmp4"),
            Ok(HlsPlaylistType::Mp4)
        );
        assert_eq!(
            hls_playlist_type_from_string("webvtt"),
            Ok(HlsPlaylistType::WebVtt)
        );
        assert_eq!(HlsPlaylistType::Mp4.as_str(), "fmp4");
        assert!("TS".parse::<HlsPlaylistType>().is_err());
        assert!(HlsPlaylistType::from_optional_str(None).is_err());
    }

    #[test]
    fn kb_byte_conversion_macros() {
        assert_eq!(bytes_from_kb(0), 0);
        assert_eq!(bytes_from_kb(64), 64_000);
        assert_eq!(bytes_to_kb(64_000), 64);
        assert_eq!(bytes_to_kb(1_999), 1);
    }

    #[test]
    fn config_mem_storage_and_clean() {
        let mut cfg = HlsConfig {
            base_url: Some("https://cdn.example.invalid/live".to_owned()),
            outdir: Some("/var/hls".to_owned()),
            max_segments: 6,
            pace: true,
            segment_length: vlc_tick_from_sec(4),
            max_segment_length: vlc_tick_from_sec(8),
            max_memory: bytes_from_kb(1024),
            preferred_type: HlsPlaylistType::Mp4,
            legacy_codecs: false,
        };
        assert!(!hls_config_is_mem_storage_enabled(&cfg));

        hls_config_clean(&mut cfg);
        assert!(cfg.base_url.is_none());
        assert!(cfg.outdir.is_none());
        assert!(hls_config_is_mem_storage_enabled(&cfg));
    }

    #[test]
    fn subtitle_segmenter_creation_and_signal_update() {
        let cfg = HlsConfig {
            segment_length: vlc_tick_from_sec(2),
            max_segment_length: vlc_tick_from_sec(6),
            preferred_type: HlsPlaylistType::WebVtt,
            ..HlsConfig::default()
        };
        let mut seg = create_subtitle_segmenter(&cfg).expect("valid config");
        assert_eq!(seg.last_stream_update, VLC_TICK_INVALID);
        assert_eq!(seg.stream_update_count, 0);
        assert!(seg.is_mem_storage_enabled());

        let t1 = VLC_TICK_0 + vlc_tick_from_sec(2);
        hls_sub_segmenter_signal_stream_update(&mut seg, t1);
        assert_eq!(seg.last_stream_update, t1);
        assert_eq!(seg.stream_update_count, 1);

        let bad_cfg = HlsConfig {
            segment_length: -1,
            ..HlsConfig::default()
        };
        assert!(matches!(
            create_subtitle_segmenter(&bad_cfg),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
