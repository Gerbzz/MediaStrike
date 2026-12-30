//! Pure-Rust port of `videolan/vlc` `modules/demux/hls/playlist/HLSRepresentation.cpp`
//! (and its header `modules/demux/hls/playlist/HLSRepresentation.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2015 VideoLAN and VLC Authors.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use std::fmt;

use crate::prelude::{VlcTick, sec_from_vlc_tick, vlc_tick_from_sec};

/// Scaled media timeline unit (`adaptive::stime_t` = `int64_t`).
pub type Stime = i64;

/// Maximum consecutive playlist update failures before updates are disabled
/// (`HLSRepresentation::MAX_UPDATE_FAILED_UPDATE_COUNT`).
pub const MAX_UPDATE_FAILED_UPDATE_COUNT: u32 = 3;

/// Default live playlist refresh interval in seconds when `targetDuration == 0`.
pub const DEFAULT_LIVE_UPDATE_INTERVAL_SEC: i64 = 2;

/// Sentinel segment number returned when segment translation cannot resolve a match
/// (`std::numeric_limits<uint64_t>::max()`).
pub const INVALID_SEGMENT_NUMBER: u64 = u64::MAX;

/// Adaptive container / elementary stream format (`adaptive::StreamFormat::Type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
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

/// Adaptive stream format wrapper (`adaptive::StreamFormat`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct StreamFormat(pub StreamFormatType);

impl StreamFormat {
    pub const fn new(kind: StreamFormatType) -> Self {
        Self(kind)
    }

    pub const fn kind(self) -> StreamFormatType {
        self.0
    }

    /// Returns the human-readable format name matching `StreamFormat::str()`.
    pub const fn as_str(self) -> &'static str {
        match self.0 {
            StreamFormatType::Mpeg2Ts => "TS",
            StreamFormatType::Mp4 => "MP4",
            StreamFormatType::WebVtt => "WebVTT",
            StreamFormatType::Ttml => "Timed Text",
            StreamFormatType::PackedAac => "Packed AAC",
            StreamFormatType::PackedMp3 => "Packed MP3",
            StreamFormatType::PackedAc3 => "Packed AC-3",
            StreamFormatType::WebM => "WebM",
            StreamFormatType::Ogg => "Ogg",
            StreamFormatType::Unsupported => "Unsupported",
            StreamFormatType::Unknown => "Unknown",
        }
    }
}

impl fmt::Display for StreamFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Lightweight URL wrapper matching `adaptive::Url` operations used by `HLSRepresentation`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HlsUrl(pub String);

impl HlsUrl {
    pub fn new(uri: impl Into<String>) -> Self {
        Self(uri.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Returns `true` if the URL contains an RFC 3986 scheme prefix (`scheme://` or `scheme:`).
    pub fn has_scheme(&self) -> bool {
        if let Some(colon_idx) = self.0.find(':') {
            let scheme = &self.0[..colon_idx];
            if scheme.is_empty() {
                return false;
            }
            let mut chars = scheme.chars();
            let first_ok = chars
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic());
            first_ok
                && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        } else {
            false
        }
    }

    /// Appends a relative URL component to this URL segment.
    pub fn append(&mut self, other: &HlsUrl) {
        if other.is_empty() {
            return;
        }
        if self.0.is_empty() {
            self.0.push_str(&other.0);
            return;
        }
        let self_slash = self.0.ends_with('/');
        let other_slash = other.0.starts_with('/');
        match (self_slash, other_slash) {
            (true, true) => {
                self.0.push_str(&other.0[1..]);
            }
            (false, false) => {
                self.0.push('/');
                self.0.push_str(&other.0);
            }
            _ => {
                self.0.push_str(&other.0);
            }
        }
    }
}

impl fmt::Display for HlsUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Codec descriptor produced by `BaseRepresentation::makeCodecDescription`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CodecDescription {
    pub codec: String,
    pub channels_count: u32,
}

impl CodecDescription {
    pub fn new(codec: impl Into<String>) -> Self {
        Self {
            codec: codec.into(),
            channels_count: 0,
        }
    }

    pub fn codec(&self) -> &str {
        &self.codec
    }

    pub fn channels_count(&self) -> u32 {
        self.channels_count
    }

    pub fn set_channels_count(&mut self, channels: u32) {
        self.channels_count = channels;
    }
}

/// Media timescale converter (`adaptive::Timescale`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timescale(pub u64);

impl Default for Timescale {
    fn default() -> Self {
        Self(1)
    }
}

impl Timescale {
    pub const fn is_valid(self) -> bool {
        self.0 != 0
    }

    /// Converts scaled `Stime` into microsecond `VlcTick`.
    pub fn to_time(self, t: Stime) -> VlcTick {
        if self.0 == 0 {
            return 0;
        }
        let scale = self.0 as i128;
        let val = (t as i128) * 1_000_000 / scale;
        val.clamp(i64::MIN as i128, i64::MAX as i128) as VlcTick
    }
}

/// Representation of a media segment (`adaptive::playlist::ISegment` / `HLSSegment`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsSegment {
    pub sequence_number: u64,
    pub discontinuity_sequence_number: u64,
    pub start_time: Stime,
    pub duration: Stime,
    pub discontinuity: bool,
}

impl HlsSegment {
    pub const fn new(sequence_number: u64, start_time: Stime, duration: Stime) -> Self {
        Self {
            sequence_number,
            discontinuity_sequence_number: 0,
            start_time,
            duration,
            discontinuity: false,
        }
    }

    pub const fn with_discontinuity_seq(mut self, seq: u64) -> Self {
        self.discontinuity_sequence_number = seq;
        self
    }

    pub const fn sequence_number(&self) -> u64 {
        self.sequence_number
    }

    pub const fn discontinuity_sequence_number(&self) -> u64 {
        self.discontinuity_sequence_number
    }
}

/// Ordered list of media segments (`adaptive::playlist::SegmentList`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HlsSegmentList {
    segments: Vec<HlsSegment>,
    total_length: Stime,
    relative_mediatimes: bool,
    timescale: Timescale,
}

impl HlsSegmentList {
    pub fn new(relative_mediatimes: bool, timescale: Timescale) -> Self {
        Self {
            segments: Vec::new(),
            total_length: 0,
            relative_mediatimes,
            timescale,
        }
    }

    pub fn add_segment(&mut self, seg: HlsSegment) {
        self.total_length = self.total_length.saturating_add(seg.duration);
        self.segments.push(seg);
    }

    pub fn segments(&self) -> &[HlsSegment] {
        &self.segments
    }

    pub const fn total_length(&self) -> Stime {
        self.total_length
    }

    pub const fn has_relative_media_times(&self) -> bool {
        self.relative_mediatimes
    }

    pub fn get_media_segment(&self, number: u64) -> Option<&HlsSegment> {
        self.segments
            .iter()
            .find(|seg| seg.sequence_number == number)
    }

    /// Computes buffered media duration strictly ahead of segment `number`.
    pub fn get_min_ahead_time(&self, number: u64) -> VlcTick {
        let mut ahead: Stime = 0;
        for seg in &self.segments {
            if seg.sequence_number > number {
                ahead = ahead.saturating_add(seg.duration);
            }
        }
        self.timescale.to_time(ahead)
    }
}

/// HLS variant stream representation (`hls::playlist::HLSRepresentation`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsRepresentation {
    id: String,
    parent_url_segment: HlsUrl,
    playlist_url: HlsUrl,
    target_duration: i64,
    stream_format: StreamFormat,
    b_live: bool,
    b_loaded: bool,
    update_failure_count: u32,
    last_update_time: VlcTick,
    channels: u32,
    segment_list: Option<HlsSegmentList>,
}

impl HlsRepresentation {
    /// Constructs a new `HlsRepresentation` matching `HLSRepresentation::HLSRepresentation`.
    pub fn new(id: impl Into<String>, parent_url_segment: HlsUrl) -> Self {
        Self {
            id: id.into(),
            parent_url_segment,
            playlist_url: HlsUrl::default(),
            target_duration: 0,
            stream_format: StreamFormat::new(StreamFormatType::Unknown),
            b_live: true,
            b_loaded: false,
            update_failure_count: 0,
            last_update_time: 0,
            channels: 0,
            segment_list: None,
        }
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub const fn stream_format(&self) -> StreamFormat {
        self.stream_format
    }

    pub fn set_stream_format(&mut self, format: StreamFormat) {
        self.stream_format = format;
    }

    pub const fn is_live(&self) -> bool {
        self.b_live
    }

    pub fn set_live(&mut self, live: bool) {
        self.b_live = live;
    }

    pub const fn initialized(&self) -> bool {
        self.b_loaded
    }

    pub const fn target_duration(&self) -> i64 {
        self.target_duration
    }

    pub fn set_target_duration(&mut self, target_duration: i64) {
        self.target_duration = target_duration;
    }

    pub const fn last_update_time(&self) -> VlcTick {
        self.last_update_time
    }

    pub const fn update_failure_count(&self) -> u32 {
        self.update_failure_count
    }

    pub fn set_playlist_url(&mut self, uri: impl Into<String>) {
        self.playlist_url = HlsUrl::new(uri);
    }

    /// Resolves the effective playlist URL (`HLSRepresentation::getPlaylistUrl`).
    pub fn playlist_url(&self) -> HlsUrl {
        if self.playlist_url.has_scheme() {
            self.playlist_url.clone()
        } else {
            let mut ret = self.parent_url_segment.clone();
            if !self.playlist_url.is_empty() {
                ret.append(&self.playlist_url);
            }
            ret
        }
    }

    /// Produces debug log lines matching `HLSRepresentation::debug`.
    pub fn debug(&self, indent: usize) -> Vec<String> {
        let mut lines = Vec::new();
        let prefix = " ".repeat(indent);
        lines.push(format!(
            "{}Representation {} ({})",
            prefix,
            self.id,
            self.playlist_url()
        ));
        if !self.b_loaded {
            let mut text = " ".repeat(indent + 1);
            text.push_str(" (not loaded) ");
            text.push_str(self.stream_format.as_str());
            lines.push(text);
        }
        lines
    }

    /// Schedules the next playlist update (`HLSRepresentation::scheduleNextUpdate`).
    ///
    /// Returns the debug log message emitted when an update succeeded on a live playlist.
    pub fn schedule_next_update(
        &mut self,
        _number: u64,
        updated: bool,
        now: VlcTick,
    ) -> Option<String> {
        if !self.is_live() {
            return None;
        }

        if !updated {
            // Ensure we don't update-loop if it failed.
            return None;
        }

        let delta_sec = if self.last_update_time != 0 {
            sec_from_vlc_tick(now - self.last_update_time)
        } else {
            0
        };
        let msg = format!("Updated playlist ID {}, after {}s", self.id, delta_sec);

        self.last_update_time = now;
        Some(msg)
    }

    /// Returns whether this representation should refresh its playlist (`HLSRepresentation::needsUpdate`).
    pub fn needs_update(&self, number: u64, now: VlcTick) -> bool {
        if self.update_failure_count > MAX_UPDATE_FAILED_UPDATE_COUNT {
            return false;
        }
        if !self.b_loaded {
            return true;
        }
        if self.is_live() {
            let elapsed = now - self.last_update_time;
            let mut duration = if self.target_duration != 0 {
                vlc_tick_from_sec(self.target_duration)
            } else {
                vlc_tick_from_sec(DEFAULT_LIVE_UPDATE_INTERVAL_SEC)
            };
            if self.update_failure_count != 0 {
                duration /= 2;
            }
            if elapsed < duration {
                return false;
            }

            if number == u64::MAX {
                return true;
            }

            let minbuffer = self.get_min_ahead_time(number);
            return minbuffer < duration;
        }
        false
    }

    /// Runs a local playlist update (`HLSRepresentation::runLocalUpdates`).
    ///
    /// The `append_segments` callback mirrors `M3U8Parser::appendSegmentsFromPlaylistURI`.
    pub fn run_local_updates<F>(&mut self, now: VlcTick, mut append_segments: F) -> bool
    where
        F: FnMut(&mut Self) -> bool,
    {
        if !append_segments(self) {
            self.update_failure_count = self.update_failure_count.saturating_add(1);
            self.last_update_time = now;
            false
        } else {
            self.update_failure_count = 0;
            self.b_loaded = true;
            true
        }
    }

    /// Returns `true` when update failures exceed `MAX_UPDATE_FAILED_UPDATE_COUNT`
    /// (`HLSRepresentation::canNoLongerUpdate`).
    pub const fn can_no_longer_update(&self) -> bool {
        self.update_failure_count > MAX_UPDATE_FAILED_UPDATE_COUNT
    }

    pub fn set_channels_count(&mut self, channels: u32) {
        self.channels = channels;
    }

    pub const fn channels_count(&self) -> u32 {
        self.channels
    }

    /// Creates a `CodecDescription` with this representation's channel count
    /// (`HLSRepresentation::makeCodecDescription`).
    pub fn make_codec_description(&self, codec: &str) -> Option<CodecDescription> {
        if codec.is_empty() {
            return None;
        }
        let mut desc = CodecDescription::new(codec);
        desc.set_channels_count(self.channels);
        Some(desc)
    }

    pub fn set_segment_list(&mut self, list: HlsSegmentList) {
        self.segment_list = Some(list);
    }

    pub fn inherit_segment_list(&self) -> Option<&HlsSegmentList> {
        self.segment_list.as_ref()
    }

    pub fn get_media_segment(&self, number: u64) -> Option<&HlsSegment> {
        self.segment_list
            .as_ref()
            .and_then(|list| list.get_media_segment(number))
    }

    pub fn get_min_ahead_time(&self, number: u64) -> VlcTick {
        self.segment_list
            .as_ref()
            .map_or(0, |list| list.get_min_ahead_time(number))
    }

    /// Translates segment number `num` from representation `from` into this representation's
    /// sequence space (`HLSRepresentation::translateSegmentNumber`).
    pub fn translate_segment_number(&self, num: u64, from: &Self) -> u64 {
        if self.target_duration == from.target_duration {
            return num;
        }

        let Some(from_seg) = from.get_media_segment(num) else {
            return INVALID_SEGMENT_NUMBER;
        };
        let Some(segment_list) = self.inherit_segment_list() else {
            return INVALID_SEGMENT_NUMBER;
        };

        let discontinuity_sequence = from_seg.discontinuity_sequence_number();

        if !segment_list.has_relative_media_times() {
            let wanted_time_in = from_seg.start_time;
            let wanted_time_out = wanted_time_in.saturating_add(from_seg.duration);

            for seg in segment_list.segments() {
                // Must be in the same sequence.
                if seg.discontinuity_sequence_number() < discontinuity_sequence {
                    continue;
                }
                let seg_time_in = seg.start_time;
                let seg_time_out = seg_time_in.saturating_add(seg.duration);
                if wanted_time_in >= seg_time_in && wanted_time_in < seg_time_out {
                    return seg.sequence_number();
                }
                // Approx / gap fallback.
                if wanted_time_out >= seg_time_in && wanted_time_out < seg_time_out {
                    return seg.sequence_number();
                }
            }
        } else if segment_list.total_length() != 0 {
            if let Some(from_list) = self.inherit_segment_list() {
                if let (Some(from_first), Some(to_first)) = (
                    from_list.segments().first(),
                    segment_list.segments().first(),
                ) {
                    let length = from_list.total_length();
                    if length != 0 {
                        let first = from_first.start_time;
                        let now = from_seg.start_time;
                        let relpos = ((now - first) as f64) / (length as f64);

                        let lookup = to_first.start_time
                            + ((segment_list.total_length() as f64) * relpos) as Stime;
                        for seg in segment_list.segments() {
                            // Must be in the same sequence.
                            if seg.discontinuity_sequence_number() < discontinuity_sequence {
                                continue;
                            }
                            let seg_time_in = seg.start_time;
                            let seg_time_out = seg_time_in.saturating_add(seg.duration);
                            if lookup >= seg_time_in && lookup < seg_time_out {
                                return seg.sequence_number();
                            }
                        }
                    }
                }
            }
        }

        INVALID_SEGMENT_NUMBER
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_defaults_and_playlist_url_resolution() {
        let mut rep = HlsRepresentation::new(
            "720p",
            HlsUrl::new("https://cdn.example.com/live/master/"),
        );
        assert!(rep.is_live());
        assert!(!rep.initialized());
        assert_eq!(rep.stream_format(), StreamFormat::new(StreamFormatType::Unknown));
        assert!(!rep.can_no_longer_update());
        assert_eq!(rep.playlist_url().as_str(), "https://cdn.example.com/live/master/");

        rep.set_playlist_url("stream_720p.m3u8");
        assert_eq!(
            rep.playlist_url().as_str(),
            "https://cdn.example.com/live/master/stream_720p.m3u8"
        );

        rep.set_playlist_url("https://other.example.com/alt.m3u8");
        assert_eq!(rep.playlist_url().as_str(), "https://other.example.com/alt.m3u8");

        let dbg = rep.debug(1);
        assert_eq!(dbg.len(), 2);
        assert!(dbg[1].contains("(not loaded) Unknown"));
    }

    #[test]
    fn test_update_lifecycle_and_failure_cap() {
        let mut rep = HlsRepresentation::new("audio", HlsUrl::new("https://example.com/"));
        rep.set_target_duration(6);

        // Unloaded representation always needs update.
        assert!(rep.needs_update(1, vlc_tick_from_sec(10)));

        // Load succeeds.
        assert!(rep.run_local_updates(vlc_tick_from_sec(10), |_| true));
        assert!(rep.initialized());
        assert_eq!(rep.update_failure_count(), 0);
        assert!(!rep.can_no_longer_update());

        // Simulate 3 failures: still able to retry, with halved update interval (6s / 2 = 3s).
        for i in 1..=MAX_UPDATE_FAILED_UPDATE_COUNT {
            let t = vlc_tick_from_sec(20 + i as i64);
            assert!(!rep.run_local_updates(t, |_| false));
            assert_eq!(rep.update_failure_count(), i);
            assert!(!rep.can_no_longer_update());
        }
        // At elapsed = 2s (< 3s), backoff prevents immediate retry; at 3s, retry allowed.
        let last_fail = rep.last_update_time();
        assert!(!rep.needs_update(u64::MAX, last_fail + vlc_tick_from_sec(2)));
        assert!(rep.needs_update(u64::MAX, last_fail + vlc_tick_from_sec(3)));

        // 4th failure exceeds MAX_UPDATE_FAILED_UPDATE_COUNT -> stops updating.
        assert!(!rep.run_local_updates(last_fail + vlc_tick_from_sec(3), |_| false));
        assert!(rep.can_no_longer_update());
        assert!(!rep.needs_update(u64::MAX, last_fail + vlc_tick_from_sec(100)));
    }

    #[test]
    fn test_schedule_next_update_and_min_ahead_time() {
        let mut rep = HlsRepresentation::new("1080p", HlsUrl::new("https://example.com/"));
        rep.set_target_duration(4);
        assert!(rep.run_local_updates(vlc_tick_from_sec(100), |_| true));

        let mut list = HlsSegmentList::new(false, Timescale(1));
        list.add_segment(HlsSegment::new(10, 0, 4));
        list.add_segment(HlsSegment::new(11, 4, 4));
        list.add_segment(HlsSegment::new(12, 8, 4));
        rep.set_segment_list(list);

        // Failed schedule does not update last_update_time.
        assert!(rep.schedule_next_update(10, false, vlc_tick_from_sec(100)).is_none());
        assert_eq!(rep.last_update_time(), 0);

        let log = rep
            .schedule_next_update(10, true, vlc_tick_from_sec(100))
            .expect("live update should emit debug line");
        assert!(log.contains("Updated playlist ID 1080p, after 0s"));
        assert_eq!(rep.last_update_time(), vlc_tick_from_sec(100));

        // After 5s (>= 4s targetDuration): segment 10 has 8s ahead (>= 4s) -> false;
        // segment 12 has 0s ahead (< 4s) -> true.
        assert!(!rep.needs_update(10, vlc_tick_from_sec(105)));
        assert!(rep.needs_update(12, vlc_tick_from_sec(105)));
    }

    #[test]
    fn test_translate_segment_number_and_codec_description() {
        let mut from = HlsRepresentation::new("low", HlsUrl::new("https://example.com/"));
        from.set_target_duration(4);
        let mut from_list = HlsSegmentList::new(false, Timescale(1));
        from_list.add_segment(HlsSegment::new(100, 0, 4).with_discontinuity_seq(1));
        from_list.add_segment(HlsSegment::new(101, 4, 4).with_discontinuity_seq(1));
        from_list.add_segment(HlsSegment::new(102, 8, 4).with_discontinuity_seq(2));
        from.set_segment_list(from_list);

        let mut to = HlsRepresentation::new("high", HlsUrl::new("https://example.com/"));
        to.set_channels_count(6);
        let desc = to.make_codec_description("ec-3").expect("non-empty codec");
        assert_eq!(desc.codec(), "ec-3");
        assert_eq!(desc.channels_count(), 6);
        assert!(to.make_codec_description("").is_none());

        // Matching target_duration returns the same segment number directly.
        to.set_target_duration(4);
        assert_eq!(to.translate_segment_number(101, &from), 101);

        // Differing target_duration translates by media time and discontinuity sequence.
        to.set_target_duration(6);
        let mut to_list = HlsSegmentList::new(false, Timescale(1));
        to_list.add_segment(HlsSegment::new(200, 0, 6).with_discontinuity_seq(0));
        to_list.add_segment(HlsSegment::new(201, 0, 6).with_discontinuity_seq(1));
        to_list.add_segment(HlsSegment::new(202, 6, 6).with_discontinuity_seq(2));
        to.set_segment_list(to_list);

        // Segment 101 (start=4, disc=1) maps to 201 (0..6, disc=1), skipping 200 (disc=0).
        assert_eq!(to.translate_segment_number(101, &from), 201);
        // Segment 102 (start=8, disc=2) maps to 202 (6..12, disc=2).
        assert_eq!(to.translate_segment_number(102, &from), 202);
        // Missing segment returns sentinel.
        assert_eq!(to.translate_segment_number(999, &from), INVALID_SEGMENT_NUMBER);
    }
}
