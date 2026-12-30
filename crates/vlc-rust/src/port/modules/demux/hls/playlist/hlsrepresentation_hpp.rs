//! Pure-Rust port of `videolan/vlc` `modules/demux/hls/playlist/HLSRepresentation.hpp`.
//!
//! Upstream source: `modules/demux/hls/playlist/HLSRepresentation.hpp`
//! Copyright (C) 2015 VideoLAN and VLC Authors
//!
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later) /
//! GNU General Public License (GPL-2.0-or-later), preserving upstream provenance.

use crate::prelude::*;
use std::fmt;

/// Maximum consecutive playlist update failures allowed before halting updates.
pub const MAX_UPDATE_FAILED_UPDATE_COUNT: u32 = 3;

/// Media stream container / elementary format identified for a representation
/// (`adaptive::StreamFormat::Type`).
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

impl StreamFormatType {
    /// Returns the human-readable format name matching `StreamFormat::str()`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unsupported => "Unsupported",
            Self::Mpeg2Ts => "TS",
            Self::Mp4 => "MP4",
            Self::WebM => "WebM",
            Self::Ogg => "Ogg",
            Self::WebVtt => "WebVTT",
            Self::Ttml => "TTML",
            Self::PackedAac => "Packed AAC",
            Self::PackedMp3 => "Packed MP3",
            Self::PackedAc3 => "Packed AC-3",
            Self::Unknown => "Unknown",
        }
    }
}

/// Wrapper for stream format identification (`adaptive::StreamFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct StreamFormat {
    kind: StreamFormatType,
}

impl StreamFormat {
    /// Default probe size in bytes (`StreamFormat::PEEK_SIZE`).
    pub const PEEK_SIZE: usize = 4096;

    /// Creates a new `StreamFormat` from a `StreamFormatType`.
    pub const fn new(kind: StreamFormatType) -> Self {
        Self { kind }
    }

    /// Parses a MIME type string into a `StreamFormat`.
    pub fn from_mime(mime: &str) -> Self {
        let normalized = mime.trim().to_ascii_lowercase();
        let kind = if normalized.contains("mp2t") || normalized.contains("mpeg2ts") {
            StreamFormatType::Mpeg2Ts
        } else if normalized.contains("mp4") {
            StreamFormatType::Mp4
        } else if normalized.contains("webm") {
            StreamFormatType::WebM
        } else if normalized.contains("ogg") {
            StreamFormatType::Ogg
        } else if normalized.contains("vtt") {
            StreamFormatType::WebVtt
        } else if normalized.contains("ttml") {
            StreamFormatType::Ttml
        } else if normalized.contains("aac") {
            StreamFormatType::PackedAac
        } else if normalized.contains("mpeg") || normalized.contains("mp3") {
            StreamFormatType::PackedMp3
        } else if normalized.contains("ac3") || normalized.contains("ac-3") {
            StreamFormatType::PackedAc3
        } else if normalized.is_empty() {
            StreamFormatType::Unknown
        } else {
            StreamFormatType::Unsupported
        };
        Self { kind }
    }

    /// Returns the underlying `StreamFormatType`.
    pub const fn kind(self) -> StreamFormatType {
        self.kind
    }

    /// Returns the string representation matching `StreamFormat::str()`.
    pub const fn as_str(self) -> &'static str {
        self.kind.as_str()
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

/// Generic numerator/denominator ratio (`adaptive::Ratio<T>` from `Properties.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Ratio<T> {
    pub num: T,
    pub den: T,
}

impl<T: Copy + Default + PartialEq> Ratio<T> {
    /// Creates a new ratio `num / den`.
    pub const fn new(num: T, den: T) -> Self {
        Self { num, den }
    }

    /// Returns `true` when both numerator and denominator are non-zero.
    pub fn is_valid(&self) -> bool {
        let zero = T::default();
        self.num != zero && self.den != zero
    }
}

/// Display/pixel aspect ratio (`AspectRatio`).
pub type AspectRatio = Ratio<u32>;
/// Frame or sample rate ratio (`Rate`).
pub type Rate = Ratio<u32>;

/// Playlist / segment URL abstraction (`adaptive::playlist::Url`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct Url {
    raw: String,
}

impl Url {
    /// Creates an empty `Url`.
    pub fn new() -> Self {
        Self { raw: String::new() }
    }

    /// Creates a `Url` from a raw URI string.
    pub fn parse(uri: impl Into<String>) -> Self {
        Self { raw: uri.into() }
    }

    /// Returns `true` if the URL has an RFC 3986 scheme prefix (e.g. `https:`).
    pub fn has_scheme(&self) -> bool {
        let Some((scheme, _rest)) = self.raw.split_once(':') else {
            return false;
        };
        let mut chars = scheme.chars();
        let Some(first) = chars.next() else {
            return false;
        };
        first.is_ascii_alphabetic()
            && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    }

    /// Returns `true` if the URL string is empty.
    pub fn is_empty(&self) -> bool {
        self.raw.is_empty()
    }

    /// Returns the URL string slice.
    pub fn as_str(&self) -> &str {
        &self.raw
    }

    /// Appends another `Url` onto `self`, resolving relative paths when needed.
    pub fn append(&mut self, other: &Url) -> &mut Self {
        if other.is_empty() {
            return self;
        }
        if other.has_scheme() || self.is_empty() {
            self.raw = other.raw.clone();
            return self;
        }

        if other.raw.starts_with('/') {
            if let Some(scheme_end) = self.raw.find("://") {
                let after_scheme = &self.raw[scheme_end + 3..];
                if let Some(slash_offset) = after_scheme.find('/') {
                    let prefix_len = scheme_end + 3 + slash_offset;
                    self.raw.truncate(prefix_len);
                }
                self.raw.push_str(&other.raw);
            } else {
                self.raw = other.raw.clone();
            }
            return self;
        }

        if let Some(last_slash) = self.raw.rfind('/') {
            self.raw.truncate(last_slash + 1);
        } else {
            self.raw.clear();
        }
        self.raw.push_str(&other.raw);
        self
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.raw)
    }
}

/// Codec descriptor built for a representation (`adaptive::playlist::CodecDescription`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecDescription {
    pub codec: String,
    pub category: EsCategory,
    pub fourcc: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub description: String,
    pub language: String,
    pub aspect_ratio: AspectRatio,
    pub frame_rate: Rate,
    pub sample_rate: Rate,
    pub channels: u32,
}

impl CodecDescription {
    /// Creates a `CodecDescription` from an RFC 6381 codec string.
    pub fn new(codec: impl Into<String>) -> Self {
        let codec_str = codec.into();
        let lower = codec_str.to_ascii_lowercase();
        let (category, fourcc) = if lower.starts_with("avc") || lower.starts_with("hvc") || lower.starts_with("hev") {
            (
                EsCategory::Video,
                if lower.starts_with("avc") {
                    VlcFourcc::from_bytes(*b"h264")
                } else {
                    VlcFourcc::from_bytes(*b"hevc")
                },
            )
        } else if lower.starts_with("mp4a") || lower.starts_with("ac-3") || lower.starts_with("ec-3") {
            (
                EsCategory::Audio,
                if lower.starts_with("mp4a") {
                    VlcFourcc::from_bytes(*b"mp4a")
                } else {
                    VlcFourcc::from_bytes(*b"a52 ")
                },
            )
        } else if lower.starts_with("wvtt") || lower.starts_with("stpp") {
            (EsCategory::Spu, VlcFourcc::from_bytes(*b"wvtt"))
        } else {
            (EsCategory::Unknown, VlcFourcc::default())
        };

        Self {
            codec: codec_str,
            category,
            fourcc,
            width: 0,
            height: 0,
            description: String::new(),
            language: String::new(),
            aspect_ratio: AspectRatio::default(),
            frame_rate: Rate::default(),
            sample_rate: Rate::default(),
            channels: 0,
        }
    }

    /// Sets video pixel dimensions.
    pub fn set_dimensions(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
    }

    /// Sets the track description string.
    pub fn set_description(&mut self, description: impl Into<String>) {
        self.description = description.into();
    }

    /// Sets the ISO language code.
    pub fn set_language(&mut self, language: impl Into<String>) {
        self.language = language.into();
    }

    /// Sets the display aspect ratio.
    pub fn set_aspect_ratio(&mut self, ratio: AspectRatio) {
        self.aspect_ratio = ratio;
    }

    /// Sets the video frame rate.
    pub fn set_frame_rate(&mut self, rate: Rate) {
        self.frame_rate = rate;
    }

    /// Sets the audio sample rate.
    pub fn set_sample_rate(&mut self, rate: Rate) {
        self.sample_rate = rate;
    }

    /// Sets the audio channel count.
    pub fn set_channels_count(&mut self, channels: u32) {
        self.channels = channels;
    }
}

/// Segment metadata entry used for segment-number translation and buffer checks.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct HlsSegmentInfo {
    pub sequence_number: u64,
    pub discontinuity_sequence: u64,
    pub start_time: i64,
    pub duration: i64,
    pub timescale: u64,
}

impl HlsSegmentInfo {
    /// Converts `duration` in `timescale` units to `VlcTick`, defaulting to seconds when `timescale == 0`.
    pub fn duration_ticks(&self) -> VlcTick {
        if self.timescale == 0 {
            vlc_tick_from_sec(self.duration)
        } else {
            let scaled = (self.duration as i128) * (CLOCK_FREQ as i128) / (self.timescale as i128);
            scaled.clamp(i64::MIN as i128, i64::MAX as i128) as VlcTick
        }
    }
}

/// Ordered list of media segments in an HLS representation (`SegmentList`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct HlsSegmentList {
    segments: Vec<HlsSegmentInfo>,
    relative_media_times: bool,
    total_length: i64,
}

impl HlsSegmentList {
    /// Creates an empty segment list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends a segment and updates the accumulated `total_length`.
    pub fn push_segment(&mut self, segment: HlsSegmentInfo) {
        self.total_length = self.total_length.saturating_add(segment.duration);
        self.segments.push(segment);
    }

    /// Returns all segments in playlist order.
    pub fn segments(&self) -> &[HlsSegmentInfo] {
        &self.segments
    }

    /// Looks up a segment by its media sequence number.
    pub fn get_segment(&self, sequence_number: u64) -> Option<&HlsSegmentInfo> {
        self.segments
            .iter()
            .find(|seg| seg.sequence_number == sequence_number)
    }

    /// Returns whether segment media times are relative (`hasRelativeMediaTimes`).
    pub const fn has_relative_media_times(&self) -> bool {
        self.relative_media_times
    }

    /// Sets whether segment media times are relative.
    pub fn set_relative_media_times(&mut self, relative: bool) {
        self.relative_media_times = relative;
    }

    /// Returns total duration across all segments (`getTotalLength`).
    pub const fn total_length(&self) -> i64 {
        self.total_length
    }

    /// Computes total ahead duration in `VlcTick` starting after `sequence_number`.
    pub fn min_ahead_time(&self, sequence_number: u64) -> VlcTick {
        let mut total: VlcTick = 0;
        for seg in &self.segments {
            if seg.sequence_number >= sequence_number {
                total = total.saturating_add(seg.duration_ticks());
            }
        }
        total
    }
}

/// HLS variant playlist representation (`hls::playlist::HLSRepresentation`).
#[derive(Debug, Clone, PartialEq)]
pub struct HlsRepresentation {
    id: String,
    bandwidth: u64,
    codecs: Vec<String>,
    parent_url_segment: Url,
    segment_list: HlsSegmentList,

    /// `#EXT-X-TARGETDURATION` in seconds (`time_t targetDuration`).
    pub target_duration: i64,
    /// Variant playlist URI (`Url playlistUrl`).
    pub playlist_url: Url,

    stream_format: StreamFormat,
    b_live: bool,
    b_loaded: bool,
    update_failure_count: u32,
    last_update_time: VlcTick,
    channels: u32,
}

impl Default for HlsRepresentation {
    fn default() -> Self {
        Self::new("")
    }
}

impl HlsRepresentation {
    /// Maximum consecutive playlist update failures before halting updates.
    pub const MAX_UPDATE_FAILED_UPDATE_COUNT: u32 = MAX_UPDATE_FAILED_UPDATE_COUNT;

    /// Constructs a new `HlsRepresentation` matching upstream constructor defaults.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            bandwidth: 0,
            codecs: Vec::new(),
            parent_url_segment: Url::new(),
            segment_list: HlsSegmentList::new(),
            target_duration: 0,
            playlist_url: Url::new(),
            stream_format: StreamFormat::new(StreamFormatType::Unknown),
            b_live: true,
            b_loaded: false,
            update_failure_count: 0,
            last_update_time: VLC_TICK_INVALID,
            channels: 0,
        }
    }

    /// Returns the representation identifier (`getID`).
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Sets the representation identifier.
    pub fn set_id(&mut self, id: impl Into<String>) {
        self.id = id.into();
    }

    /// Returns the declared bandwidth in bits per second (`getBandwidth`).
    pub const fn bandwidth(&self) -> u64 {
        self.bandwidth
    }

    /// Sets the declared bandwidth in bits per second (`setBandwidth`).
    pub fn set_bandwidth(&mut self, bandwidth: u64) {
        self.bandwidth = bandwidth;
    }

    /// Returns the declared codec strings (`getCodecs`).
    pub fn codecs(&self) -> &[String] {
        &self.codecs
    }

    /// Adds a codec string (`addCodecs`).
    pub fn add_codec(&mut self, codec: impl Into<String>) {
        self.codecs.push(codec.into());
    }

    /// Sets the inherited parent segment base URL (`getParentUrlSegment`).
    pub fn set_parent_url_segment(&mut self, url: Url) {
        self.parent_url_segment = url;
    }

    /// Returns a reference to the representation's segment list.
    pub const fn segment_list(&self) -> &HlsSegmentList {
        &self.segment_list
    }

    /// Returns a mutable reference to the representation's segment list.
    pub fn segment_list_mut(&mut self) -> &mut HlsSegmentList {
        &mut self.segment_list
    }

    /// Returns the detected stream format (`getStreamFormat`).
    pub const fn stream_format(&self) -> StreamFormat {
        self.stream_format
    }

    /// Sets the stream format (used by `M3U8Parser`).
    pub fn set_stream_format(&mut self, format: StreamFormat) {
        self.stream_format = format;
    }

    /// Sets the variant playlist URI (`setPlaylistUrl`).
    pub fn set_playlist_url(&mut self, uri: &str) {
        self.playlist_url = Url::parse(uri);
    }

    /// Resolves and returns the effective variant playlist URL (`getPlaylistUrl`).
    pub fn playlist_url(&self) -> Url {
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

    /// Returns `true` if the playlist is live / sliding-window (`isLive`).
    pub const fn is_live(&self) -> bool {
        self.b_live
    }

    /// Marks the playlist as live or VOD (`#EXT-X-ENDLIST` clears live status).
    pub fn set_live(&mut self, live: bool) {
        self.b_live = live;
    }

    /// Returns `true` once the playlist has been loaded at least once (`initialized`).
    pub const fn initialized(&self) -> bool {
        self.b_loaded
    }

    /// Marks the playlist as loaded/initialized.
    pub fn set_initialized(&mut self, loaded: bool) {
        self.b_loaded = loaded;
    }

    /// Returns `#EXT-X-TARGETDURATION` in seconds.
    pub const fn target_duration(&self) -> i64 {
        self.target_duration
    }

    /// Sets `#EXT-X-TARGETDURATION` in seconds.
    pub fn set_target_duration(&mut self, target_duration_secs: i64) {
        self.target_duration = target_duration_secs;
    }

    /// Returns the consecutive update failure counter.
    pub const fn update_failure_count(&self) -> u32 {
        self.update_failure_count
    }

    /// Returns the `VlcTick` timestamp of the last update attempt.
    pub const fn last_update_time(&self) -> VlcTick {
        self.last_update_time
    }

    /// Schedules the next playlist update timestamp (`scheduleNextUpdate`).
    ///
    /// Returns an optional diagnostic message when an update completed.
    pub fn schedule_next_update(
        &mut self,
        _number: u64,
        b_updated: bool,
        now: VlcTick,
    ) -> Option<String> {
        if !self.is_live() || !b_updated {
            return None;
        }

        let delta_sec = if self.last_update_time != VLC_TICK_INVALID {
            sec_from_vlc_tick(now.saturating_sub(self.last_update_time))
        } else {
            0
        };
        self.last_update_time = now;

        Some(format!(
            "Updated playlist ID {}, after {}s",
            self.id, delta_sec
        ))
    }

    /// Checks whether the playlist should be refreshed (`needsUpdate`).
    pub fn needs_update(&self, number: u64, now: VlcTick) -> bool {
        if self.update_failure_count > Self::MAX_UPDATE_FAILED_UPDATE_COUNT {
            return false;
        }
        if !self.b_loaded {
            return true;
        }
        if self.is_live() {
            let elapsed = now.saturating_sub(self.last_update_time);
            let mut duration = if self.target_duration > 0 {
                vlc_tick_from_sec(self.target_duration)
            } else {
                vlc_tick_from_sec(2)
            };
            if self.update_failure_count > 0 {
                duration /= 2;
            }
            if elapsed < duration {
                return false;
            }
            if number == u64::MAX {
                return true;
            }
            let min_buffer = self.min_ahead_time(number);
            return min_buffer < duration;
        }
        false
    }

    /// Produces debug lines describing the representation (`debug`).
    pub fn debug_lines(&self, indent: usize) -> Vec<String> {
        let mut lines = vec![format!(
            "{}HLSRepresentation id={} bandwidth={} format={} live={}",
            " ".repeat(indent),
            self.id,
            self.bandwidth,
            self.stream_format.as_str(),
            self.b_live
        )];
        if !self.b_loaded {
            lines.push(format!(
                "{} (not loaded) {}",
                " ".repeat(indent + 1),
                self.stream_format.as_str()
            ));
        }
        lines
    }

    /// Executes a local playlist update using the supplied loader (`runLocalUpdates`).
    pub fn run_local_updates<F>(&mut self, now: VlcTick, loader: F) -> bool
    where
        F: FnOnce(&mut Self) -> bool,
    {
        if !loader(self) {
            self.update_failure_count = self.update_failure_count.saturating_add(1);
            self.last_update_time = now;
            false
        } else {
            self.update_failure_count = 0;
            self.b_loaded = true;
            true
        }
    }

    /// Returns `true` when update failures have exceeded `MAX_UPDATE_FAILED_UPDATE_COUNT`
    /// (`canNoLongerUpdate`).
    pub const fn can_no_longer_update(&self) -> bool {
        self.update_failure_count > Self::MAX_UPDATE_FAILED_UPDATE_COUNT
    }

    /// Returns the buffered media duration ahead of `sequence_number` (`getMinAheadTime`).
    pub fn min_ahead_time(&self, sequence_number: u64) -> VlcTick {
        self.segment_list.min_ahead_time(sequence_number)
    }

    /// Translates a media segment number from `from` into this representation's
    /// segment numbering (`translateSegmentNumber`), returning `u64::MAX` on miss.
    pub fn translate_segment_number(&self, num: u64, from: &Self) -> u64 {
        if self.target_duration == from.target_duration {
            return num;
        }

        let Some(from_seg) = from.segment_list.get_segment(num) else {
            return u64::MAX;
        };
        if self.segment_list.segments().is_empty() {
            return u64::MAX;
        }

        let discontinuity_sequence = from_seg.discontinuity_sequence;

        if !self.segment_list.has_relative_media_times() {
            let wanted_time_in = from_seg.start_time;
            let wanted_time_out = wanted_time_in.saturating_add(from_seg.duration);

            for seg in self.segment_list.segments() {
                if seg.discontinuity_sequence < discontinuity_sequence {
                    continue;
                }
                let seg_time_in = seg.start_time;
                let seg_time_out = seg_time_in.saturating_add(seg.duration);
                if wanted_time_in >= seg_time_in && wanted_time_in < seg_time_out {
                    return seg.sequence_number;
                }
                if wanted_time_out >= seg_time_in && wanted_time_out < seg_time_out {
                    return seg.sequence_number;
                }
            }
        } else if self.segment_list.total_length() > 0 {
            let from_list = if !from.segment_list.segments().is_empty()
                && from.segment_list.total_length() > 0
            {
                &from.segment_list
            } else {
                &self.segment_list
            };

            if let (Some(from_first), Some(to_first)) = (
                from_list.segments().first(),
                self.segment_list.segments().first(),
            ) {
                let length = from_list.total_length() as f64;
                if length > 0.0 {
                    let relpos = (from_seg.start_time.saturating_sub(from_first.start_time) as f64)
                        / length;
                    let lookup = (to_first.start_time as f64
                        + (self.segment_list.total_length() as f64) * relpos)
                        as i64;

                    for seg in self.segment_list.segments() {
                        if seg.discontinuity_sequence < discontinuity_sequence {
                            continue;
                        }
                        let seg_time_in = seg.start_time;
                        let seg_time_out = seg_time_in.saturating_add(seg.duration);
                        if lookup >= seg_time_in && lookup < seg_time_out {
                            return seg.sequence_number;
                        }
                    }
                }
            }
        }

        u64::MAX
    }

    /// Creates a `CodecDescription` for `codec`, applying `channels` (`makeCodecDescription`).
    pub fn make_codec_description(&self, codec: &str) -> Option<CodecDescription> {
        if codec.trim().is_empty() {
            return None;
        }
        let mut desc = CodecDescription::new(codec);
        desc.set_channels_count(self.channels);
        Some(desc)
    }

    /// Sets the audio channel count (`setChannelsCount`).
    pub fn set_channels_count(&mut self, channels: u32) {
        self.channels = channels;
    }

    /// Returns the configured audio channel count.
    pub const fn channels_count(&self) -> u32 {
        self.channels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_constants_match_upstream() {
        let rep = HlsRepresentation::new("rep-1");
        assert_eq!(HlsRepresentation::MAX_UPDATE_FAILED_UPDATE_COUNT, 3);
        assert!(rep.is_live());
        assert!(!rep.initialized());
        assert_eq!(rep.stream_format(), StreamFormat::new(StreamFormatType::Unknown));
        assert_eq!(rep.update_failure_count(), 0);
        assert_eq!(rep.last_update_time(), VLC_TICK_INVALID);
        assert_eq!(rep.target_duration(), 0);
        assert_eq!(rep.channels_count(), 0);
        assert!(!rep.can_no_longer_update());
    }

    #[test]
    fn playlist_url_resolves_relative_and_absolute_uris() {
        let mut rep = HlsRepresentation::new("rep-url");
        rep.set_parent_url_segment(Url::parse("https://cdn.example.com/live/master.m3u8"));
        rep.set_playlist_url("720p/stream.m3u8");
        assert_eq!(
            rep.playlist_url().as_str(),
            "https://cdn.example.com/live/720p/stream.m3u8"
        );

        rep.set_playlist_url("https://other.example.net/alt.m3u8");
        assert!(rep.playlist_url().has_scheme());
        assert_eq!(
            rep.playlist_url().as_str(),
            "https://other.example.net/alt.m3u8"
        );
    }

    #[test]
    fn update_lifecycle_and_failure_limit() {
        let mut rep = HlsRepresentation::new("rep-live");
        rep.set_target_duration(6);
        let t0 = vlc_tick_from_sec(100);

        // Unloaded representation always needs update.
        assert!(rep.needs_update(1, t0));

        // Successful update initializes and resets failures.
        assert!(rep.run_local_updates(t0, |r| {
            r.segment_list_mut().push_segment(HlsSegmentInfo {
                sequence_number: 1,
                discontinuity_sequence: 0,
                start_time: 0,
                duration: 6,
                timescale: 1,
            });
            true
        }));
        assert!(rep.initialized());
        let msg = rep.schedule_next_update(1, true, t0);
        assert!(msg.is_some());

        // Before target_duration elapses, no update is needed.
        assert!(!rep.needs_update(u64::MAX, t0 + vlc_tick_from_sec(4)));
        // After target_duration elapses with u64::MAX sentinel, update is needed.
        assert!(rep.needs_update(u64::MAX, t0 + vlc_tick_from_sec(6)));

        // Four consecutive failures exceed MAX_UPDATE_FAILED_UPDATE_COUNT (3).
        for i in 1..=4 {
            assert!(!rep.run_local_updates(t0 + vlc_tick_from_sec(10 + i), |_| false));
        }
        assert!(rep.can_no_longer_update());
        assert!(!rep.needs_update(u64::MAX, t0 + vlc_tick_from_sec(100)));
    }

    #[test]
    fn translate_segment_number_across_target_durations() {
        let mut from = HlsRepresentation::new("low");
        from.set_target_duration(4);
        from.segment_list_mut().push_segment(HlsSegmentInfo {
            sequence_number: 10,
            discontinuity_sequence: 1,
            start_time: 40,
            duration: 4,
            timescale: 1,
        });

        let mut to = HlsRepresentation::new("high");
        to.set_target_duration(6);
        to.segment_list_mut().push_segment(HlsSegmentInfo {
            sequence_number: 1,
            discontinuity_sequence: 0,
            start_time: 38,
            duration: 6,
            timescale: 1,
        });
        to.segment_list_mut().push_segment(HlsSegmentInfo {
            sequence_number: 7,
            discontinuity_sequence: 1,
            start_time: 38,
            duration: 6,
            timescale: 1,
        });

        // Segment 1 is skipped due to lower discontinuity_sequence; matches segment 7.
        assert_eq!(to.translate_segment_number(10, &from), 7);
        assert_eq!(to.translate_segment_number(999, &from), u64::MAX);

        // Matching target durations fast-path returns the original number.
        to.set_target_duration(4);
        assert_eq!(to.translate_segment_number(10, &from), 10);
    }

    #[test]
    fn codec_description_preserves_channels_count() {
        let mut rep = HlsRepresentation::new("audio");
        rep.set_channels_count(6);
        let desc = rep
            .make_codec_description("mp4a.40.2")
            .expect("valid codec should produce description");
        assert_eq!(desc.channels, 6);
        assert_eq!(desc.category, EsCategory::Audio);
        assert_eq!(desc.fourcc, VlcFourcc::from_bytes(*b"mp4a"));
        assert!(rep.make_codec_description("   ").is_none());
    }
}
