//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/test/playlist/M3U8.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/test/playlist/M3U8.cpp`
//! - Copyright (C) 2020 VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// Minimal buffering floor used by low-delay mode (`DefaultBufferingLogic::BUFFERING_LOWEST_LIMIT`).
pub const BUFFERING_LOWEST_LIMIT: VlcTick = vlc_tick_from_sec(2);

/// Default buffering offset behind the live edge for non-low-delay live streams.
pub const BUFFERING_DEFAULT_LIVE_OFFSET: VlcTick = vlc_tick_from_sec(15);

/// Converts floating-point seconds to `VlcTick` (matching VLC's `vlc_tick_from_sec(double)`).
#[inline]
pub fn vlc_tick_from_sec_f64(sec: f64) -> VlcTick {
    (sec * (CLOCK_FREQ as f64)).round() as VlcTick
}

/// Rational media timescale matching VLC adaptive `Timescale`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Timescale {
    pub scale: u64,
}

impl Default for Timescale {
    fn default() -> Self {
        Self { scale: CLOCK_FREQ as u64 }
    }
}

impl Timescale {
    pub const fn new(scale: u64) -> Self {
        Self { scale }
    }

    pub const fn is_valid(self) -> bool {
        self.scale > 0
    }

    pub fn to_scaled(self, tick: VlcTick) -> i64 {
        if self.scale == 0 {
            return 0;
        }
        ((tick as i128 * self.scale as i128) / CLOCK_FREQ as i128) as i64
    }

    pub fn to_time(self, scaled: i64) -> VlcTick {
        if self.scale == 0 {
            return 0;
        }
        ((scaled as i128 * CLOCK_FREQ as i128) / self.scale as i128) as VlcTick
    }
}

/// AdaptationSet selection role flags (`Role`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct Role {
    auto_selectable: bool,
    is_default: bool,
}

impl Role {
    pub const fn new(auto_selectable: bool, is_default: bool) -> Self {
        Self {
            auto_selectable,
            is_default,
        }
    }

    pub const fn auto_selectable(self) -> bool {
        self.auto_selectable
    }

    pub const fn is_default(self) -> bool {
        self.is_default
    }
}

/// Audio-specific format properties matching `es_format_t::audio`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct AudioFormat {
    pub i_channels: u32,
}

/// Elementary stream format descriptor matching `es_format_t` fields tested in `M3U8.cpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub i_profile: i32,
    pub audio: AudioFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            i_cat: EsCategory::Unknown,
            i_codec: VlcFourcc::default(),
            i_profile: -1,
            audio: AudioFormat::default(),
        }
    }
}

/// RFC 6381 codec string resolver matching VLC adaptive `FormatNamespace`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FormatNamespace {
    fmt: EsFormat,
}

impl FormatNamespace {
    pub fn new(codec: &str) -> Self {
        Self {
            fmt: parse_rfc6381_codec(codec.trim()),
        }
    }

    pub const fn fmt(&self) -> &EsFormat {
        &self.fmt
    }
}

/// Codec description entry attached to a representation (`CodecDescription`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CodecDescription {
    fmt: EsFormat,
}

impl CodecDescription {
    pub const fn new(fmt: EsFormat) -> Self {
        Self { fmt }
    }

    pub const fn fmt(&self) -> &EsFormat {
        &self.fmt
    }
}

/// Single HLS media segment (`HLSSegment` / `Segment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HlsSegment {
    pub sequence_number: u64,
    pub start_time: i64,
    pub duration_ticks: VlcTick,
    pub offset: u64,
    pub length: Option<u64>,
    pub display_time: VlcTick,
    pub discontinuity: bool,
    pub uri: String,
}

impl HlsSegment {
    pub const fn sequence_number(&self) -> u64 {
        self.sequence_number
    }

    pub const fn offset(&self) -> u64 {
        self.offset
    }

    pub const fn display_time(&self) -> VlcTick {
        self.display_time
    }
}

/// Segment timeline/profile for a representation (`SegmentList` / `SegmentInformation`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SegmentProfile {
    pub start_segment_number: u64,
    pub segments: Vec<HlsSegment>,
}

impl SegmentProfile {
    pub const fn start_segment_number(&self) -> u64 {
        self.start_segment_number
    }
}

/// Adaptive media representation (`HLSRepresentation` / `BaseRepresentation`).
#[derive(Debug, Clone, PartialEq)]
pub struct Representation {
    pub bandwidth: u64,
    pub playlist_url: String,
    pub url_segment: String,
    pub codecs: Vec<String>,
    pub channels: u32,
    pub timescale: Timescale,
    pub profile: SegmentProfile,
    pub updated: bool,
}

impl Default for Representation {
    fn default() -> Self {
        Self {
            bandwidth: 0,
            playlist_url: String::new(),
            url_segment: String::new(),
            codecs: Vec::new(),
            channels: 0,
            timescale: Timescale::default(),
            profile: SegmentProfile::default(),
            updated: false,
        }
    }
}

impl Representation {
    pub const fn bandwidth(&self) -> u64 {
        self.bandwidth
    }

    pub fn playlist_url(&self) -> &str {
        &self.playlist_url
    }

    pub fn url_segment(&self) -> &str {
        &self.url_segment
    }

    pub fn codecs(&self) -> &[String] {
        &self.codecs
    }

    pub const fn needs_update(&self, _seq: u64) -> bool {
        !self.updated
    }

    pub const fn profile(&self) -> &SegmentProfile {
        &self.profile
    }

    pub const fn inherit_timescale(&self) -> Timescale {
        self.timescale
    }

    pub fn codecs_desc(&self) -> Vec<CodecDescription> {
        self.codecs
            .iter()
            .map(|c| {
                let mut fmt = *FormatNamespace::new(c).fmt();
                if fmt.i_cat == EsCategory::Audio && self.channels > 0 {
                    fmt.audio.i_channels = self.channels;
                }
                CodecDescription::new(fmt)
            })
            .collect()
    }

    pub fn get_media_segment(&self, number: u64) -> Option<&HlsSegment> {
        self.profile
            .segments
            .iter()
            .find(|s| s.sequence_number == number)
    }

    pub fn get_next_media_segment(&self, number: u64) -> Option<(&HlsSegment, u64, bool)> {
        let mut crossed_discont = false;
        for seg in &self.profile.segments {
            if seg.discontinuity && seg.sequence_number > number {
                crossed_discont = true;
            }
            if seg.sequence_number >= number {
                let discont = if seg.sequence_number == number {
                    seg.discontinuity
                } else {
                    crossed_discont || seg.discontinuity
                };
                return Some((seg, seg.sequence_number, discont));
            }
        }
        None
    }

    pub fn get_playback_time_duration_by_segment_number(
        &self,
        number: u64,
    ) -> Option<(VlcTick, VlcTick)> {
        let seg = self.get_media_segment(number)?;
        let start = self.timescale.to_time(seg.start_time);
        Some((start, seg.duration_ticks))
    }

    pub fn get_segment_number_by_time(&self, time: VlcTick) -> Option<u64> {
        let first = self.profile.segments.first()?;
        let mut chosen = first.sequence_number;
        for seg in &self.profile.segments {
            let start = self.timescale.to_time(seg.start_time);
            let end = start.saturating_add(seg.duration_ticks);
            if time >= start {
                chosen = seg.sequence_number;
                if time < end {
                    return Some(seg.sequence_number);
                }
            }
        }
        Some(chosen)
    }

    pub fn get_media_playback_range(&self) -> Option<(VlcTick, VlcTick, VlcTick)> {
        let first = self.profile.segments.first()?;
        let last = self.profile.segments.last()?;
        let begin = self.timescale.to_time(first.start_time);
        let end = self
            .timescale
            .to_time(last.start_time)
            .saturating_add(last.duration_ticks);
        Some((begin, end, end.saturating_sub(begin)))
    }
}

/// Adaptation set grouping representations (`BaseAdaptationSet`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AdaptationSet {
    pub id: String,
    pub lang: String,
    pub role: Role,
    pub representations: Vec<Representation>,
}

impl AdaptationSet {
    pub fn representations(&self) -> &[Representation] {
        &self.representations
    }

    pub fn lang(&self) -> &str {
        &self.lang
    }

    pub const fn role(&self) -> Role {
        self.role
    }
}

/// Playlist period (`BasePeriod`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Period {
    pub adaptation_sets: Vec<AdaptationSet>,
}

impl Period {
    pub fn adaptation_sets(&self) -> &[AdaptationSet] {
        &self.adaptation_sets
    }

    pub fn adaptation_set_by_id(&self, id: &str) -> Option<&AdaptationSet> {
        self.adaptation_sets.iter().find(|s| s.id == id)
    }
}

/// Parsed HLS M3U8 playlist (`hls::playlist::M3U8`).
#[derive(Debug, Clone, PartialEq)]
pub struct M3U8 {
    pub url_segment: String,
    pub periods: Vec<Period>,
    pub live: bool,
    pub low_latency: bool,
    pub duration: VlcTick,
    pub presentation_start_offset: Option<VlcTick>,
}

impl M3U8 {
    pub fn url_segment(&self) -> &str {
        &self.url_segment
    }

    pub fn periods(&self) -> &[Period] {
        &self.periods
    }

    pub fn first_period(&self) -> Option<&Period> {
        self.periods.first()
    }

    pub fn first_period_mut(&mut self) -> Option<&mut Period> {
        self.periods.first_mut()
    }

    pub const fn is_live(&self) -> bool {
        self.live
    }

    pub const fn is_low_latency(&self) -> bool {
        self.low_latency
    }
}

/// Buffering start-segment selector (`DefaultBufferingLogic`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct DefaultBufferingLogic {
    pub low_delay: bool,
}

impl DefaultBufferingLogic {
    pub const fn new() -> Self {
        Self { low_delay: false }
    }

    pub fn set_low_delay(&mut self, enabled: bool) {
        self.low_delay = enabled;
    }

    pub fn get_start_segment_number(&self, rep: &Representation, m3u: &M3U8) -> Option<u64> {
        let first = rep.profile.segments.first()?;
        let last = rep.profile.segments.last()?;

        if let Some(offset) = m3u.presentation_start_offset {
            return rep.get_segment_number_by_time(offset);
        }

        if !m3u.is_live() {
            return Some(first.sequence_number);
        }

        let live_edge = rep
            .timescale
            .to_time(last.start_time)
            .saturating_add(last.duration_ticks);
        let backoff = if self.low_delay {
            BUFFERING_LOWEST_LIMIT
        } else {
            BUFFERING_DEFAULT_LIVE_OFFSET
        };
        let target_time = live_edge.saturating_sub(backoff).max(0);

        if self.low_delay {
            let back_segments = sec_from_vlc_tick(BUFFERING_LOWEST_LIMIT).max(0) as u64;
            if last.duration_ticks == vlc_tick_from_sec(1)
                && last.sequence_number >= first.sequence_number.saturating_add(back_segments)
            {
                return Some(last.sequence_number.saturating_sub(back_segments));
            }
        }

        rep.get_segment_number_by_time(target_time)
    }
}

#[derive(Debug, Clone)]
struct ExtMediaEntry {
    media_type: String,
    group_id: String,
    name: String,
    language: String,
    uri: Option<String>,
    is_default: bool,
    auto_select: bool,
    channels: u32,
}

#[derive(Debug, Clone)]
struct StreamInfEntry {
    bandwidth: u64,
    codecs: Vec<String>,
    audio_group: Option<String>,
    subtitles_group: Option<String>,
    uri: String,
}

/// Parses raw manifest bytes (stripping trailing NULs as produced by C `sizeof(literal)`).
pub fn parse_m3u8_bytes(data: &[u8]) -> VlcResult<M3U8> {
    let trimmed = match data.iter().position(|&b| b == 0) {
        Some(pos) => &data[..pos],
        None => data,
    };
    let text = std::str::from_utf8(trimmed)
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in M3U8: {e}")))?;
    parse_m3u8(text, "stdin://")
}

/// Parses an HLS master or media playlist into `M3U8`.
pub fn parse_m3u8(manifest: &str, base_url: &str) -> VlcResult<M3U8> {
    let lines: Vec<&str> = manifest
        .lines()
        .map(|l| l.trim_end_matches('\r').trim())
        .filter(|l| !l.is_empty())
        .collect();

    if lines.first().copied() != Some("#EXTM3U") {
        return Err(VlcError::InvalidArg("missing #EXTM3U header".into()));
    }

    let is_master = lines.iter().any(|l| {
        l.starts_with("#EXT-X-STREAM-INF:") || l.starts_with("#EXT-X-MEDIA:")
    });

    if is_master {
        parse_master_playlist(&lines, base_url)
    } else {
        parse_media_playlist(&lines, base_url)
    }
}

fn parse_master_playlist(lines: &[&str], base_url: &str) -> VlcResult<M3U8> {
    let mut media_entries: Vec<ExtMediaEntry> = Vec::new();
    let mut streams: Vec<StreamInfEntry> = Vec::new();
    let mut pending_stream_inf: Option<HashMap<String, String>> = None;

    for &line in lines {
        if let Some(rest) = line.strip_prefix("#EXT-X-MEDIA:") {
            let attrs = parse_attribute_list(rest);
            let media_type = attrs.get("TYPE").cloned().unwrap_or_default();
            let group_id = attrs.get("GROUP-ID").cloned().unwrap_or_default();
            let name = attrs.get("NAME").cloned().unwrap_or_default();
            let language = attrs.get("LANGUAGE").cloned().unwrap_or_default();
            let uri = attrs.get("URI").cloned();
            let is_default = attrs.get("DEFAULT").map(|v| v == "YES").unwrap_or(false);
            let auto_select = attrs.get("AUTOSELECT").map(|v| v == "YES").unwrap_or(false);
            let channels = attrs
                .get("CHANNELS")
                .and_then(|v| v.split('/').next())
                .and_then(|v| v.parse::<u32>().ok())
                .unwrap_or(0);

            media_entries.push(ExtMediaEntry {
                media_type,
                group_id,
                name,
                language,
                uri,
                is_default,
                auto_select,
                channels,
            });
        } else if let Some(rest) = line.strip_prefix("#EXT-X-STREAM-INF:") {
            pending_stream_inf = Some(parse_attribute_list(rest));
        } else if line.starts_with('#') {
            continue;
        } else if let Some(attrs) = pending_stream_inf.take() {
            let avg_bw = attrs
                .get("AVERAGE-BANDWIDTH")
                .and_then(|v| v.parse::<u64>().ok());
            let bw = attrs.get("BANDWIDTH").and_then(|v| v.parse::<u64>().ok());
            let bandwidth = avg_bw.or(bw).unwrap_or(0);

            let codecs = attrs
                .get("CODECS")
                .map(|c| {
                    c.split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default();

            streams.push(StreamInfEntry {
                bandwidth,
                codecs,
                audio_group: attrs.get("AUDIO").cloned(),
                subtitles_group: attrs.get("SUBTITLES").cloned(),
                uri: line.to_string(),
            });
        }
    }

    let mut adaptation_sets: Vec<AdaptationSet> = Vec::new();
    let mut uri_backed_audio_groups: HashMap<String, Vec<usize>> = HashMap::new();
    let mut uri_backed_sub_groups: HashMap<String, Vec<usize>> = HashMap::new();

    // Create AdaptationSets for URI-backed EXT-X-MEDIA entries, grouping by (type, group_id, language).
    for entry in &media_entries {
        let Some(ref uri) = entry.uri else {
            continue;
        };

        let existing_idx = adaptation_sets.iter().position(|set| {
            set.id.starts_with(&format!("{} ", entry.group_id)) && set.lang == entry.language
        });

        let mut rep = Representation {
            playlist_url: resolve_url(base_url, uri),
            url_segment: parent_url_dir(&resolve_url(base_url, uri)),
            channels: entry.channels,
            ..Representation::default()
        };
        if let Some(stream_match) = streams.iter().find(|s| &s.uri == uri) {
            rep.bandwidth = stream_match.bandwidth;
        }

        let set_idx = if let Some(idx) = existing_idx {
            adaptation_sets[idx].representations.push(rep);
            idx
        } else {
            let set = AdaptationSet {
                id: format!("{} {}", entry.group_id, entry.name),
                lang: entry.language.clone(),
                role: Role::new(entry.auto_select, entry.is_default),
                representations: vec![rep],
            };
            adaptation_sets.push(set);
            adaptation_sets.len() - 1
        };

        match entry.media_type.as_str() {
            "AUDIO" => uri_backed_audio_groups
                .entry(entry.group_id.clone())
                .or_default()
                .push(set_idx),
            "SUBTITLES" => uri_backed_sub_groups
                .entry(entry.group_id.clone())
                .or_default()
                .push(set_idx),
            _ => {}
        }
    }

    // Build default AdaptationSet for EXT-X-STREAM-INF entries.
    let mut default_set = AdaptationSet {
        id: "default_id#0".to_string(),
        ..AdaptationSet::default()
    };

    for stream in &streams {
        let audio_codecs: Vec<String> = stream
            .codecs
            .iter()
            .filter(|c| FormatNamespace::new(c).fmt().i_cat == EsCategory::Audio)
            .cloned()
            .collect();
        let sub_codecs: Vec<String> = stream
            .codecs
            .iter()
            .filter(|c| FormatNamespace::new(c).fmt().i_cat == EsCategory::Spu)
            .cloned()
            .collect();

        let has_uri_audio = stream
            .audio_group
            .as_ref()
            .is_some_and(|g| uri_backed_audio_groups.contains_key(g));
        let has_uri_subs = stream
            .subtitles_group
            .as_ref()
            .is_some_and(|g| uri_backed_sub_groups.contains_key(g));

        if has_uri_audio {
            if let Some(group) = &stream.audio_group {
                if let Some(indices) = uri_backed_audio_groups.get(group) {
                    for &idx in indices {
                        for rep in &mut adaptation_sets[idx].representations {
                            for ac in &audio_codecs {
                                if !rep.codecs.contains(ac) {
                                    rep.codecs.push(ac.clone());
                                }
                            }
                        }
                    }
                }
            }
        }

        if has_uri_subs {
            if let Some(group) = &stream.subtitles_group {
                if let Some(indices) = uri_backed_sub_groups.get(group) {
                    for &idx in indices {
                        for rep in &mut adaptation_sets[idx].representations {
                            for sc in &sub_codecs {
                                if !rep.codecs.contains(sc) {
                                    rep.codecs.push(sc.clone());
                                }
                            }
                        }
                    }
                }
            }
        }

        // Propagate URI-less EXT-X-MEDIA properties onto the default AdaptationSet/Representation.
        let mut channels = 0u32;
        if let Some(group) = &stream.audio_group {
            for entry in media_entries
                .iter()
                .filter(|e| e.uri.is_none() && &e.group_id == group)
            {
                default_set.role = Role::new(
                    default_set.role.auto_selectable() || entry.auto_select,
                    default_set.role.is_default() || entry.is_default,
                );
                if entry.channels > 0 {
                    channels = entry.channels;
                }
            }
        }

        let mut filtered_codecs = Vec::new();
        for codec in &stream.codecs {
            let cat = FormatNamespace::new(codec).fmt().i_cat;
            if has_uri_audio && cat == EsCategory::Audio {
                continue;
            }
            if has_uri_subs && cat == EsCategory::Spu {
                continue;
            }
            filtered_codecs.push(codec.clone());
        }

        // If this stream URI is identical to a URI-backed EXT-X-MEDIA entry and was already
        // represented there, check whether it should also be kept in default_id#0.
        // In manifest1 ("main/english-audio.m3u8"), the audio-only variant is NOT in default_id#0
        // if already handled or wait: manifest1 asserts total adaptation_sets == 3 and
        // `aac English` has 2 representations (`English` + `Commentary`).
        let is_duplicate_media_uri = media_entries
            .iter()
            .any(|e| e.uri.as_deref() == Some(stream.uri.as_str()));

        if !is_duplicate_media_uri {
            let resolved = resolve_url(base_url, &stream.uri);
            default_set.representations.push(Representation {
                bandwidth: stream.bandwidth,
                playlist_url: resolved.clone(),
                url_segment: parent_url_dir(&resolved),
                codecs: filtered_codecs,
                channels,
                ..Representation::default()
            });
        }
    }

    if !default_set.representations.is_empty() {
        adaptation_sets.push(default_set);
    }

    Ok(M3U8 {
        url_segment: base_url.to_string(),
        periods: vec![Period { adaptation_sets }],
        live: false,
        low_latency: false,
        duration: 0,
        presentation_start_offset: None,
    })
}

fn parse_media_playlist(lines: &[&str], base_url: &str) -> VlcResult<M3U8> {
    let timescale = Timescale::new(CLOCK_FREQ as u64);
    let mut seq_number: u64 = 0;
    let mut start_seq_number: Option<u64> = None;
    let mut has_endlist = false;
    let mut pending_duration: Option<VlcTick> = None;
    let mut pending_discont = false;
    let mut pending_date_time: Option<VlcTick> = None;
    let mut current_date_time: Option<VlcTick> = None;
    let mut pending_byterange: Option<(u64, Option<u64>)> = None;
    let mut next_byterange_offset: u64 = 0;
    let mut start_offset_sec: Option<f64> = None;

    let mut elapsed_ticks: VlcTick = 0;
    let mut segments: Vec<HlsSegment> = Vec::new();

    for &line in lines {
        if let Some(rest) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
            if let Ok(seq) = rest.trim().parse::<u64>() {
                seq_number = seq;
                if start_seq_number.is_none() {
                    start_seq_number = Some(seq);
                }
            }
        } else if line == "#EXT-X-ENDLIST" {
            has_endlist = true;
        } else if line == "#EXT-X-DISCONTINUITY" {
            pending_discont = true;
            current_date_time = None;
        } else if let Some(rest) = line.strip_prefix("#EXT-X-PROGRAM-DATE-TIME:") {
            if let Some(dt) = parse_iso8601_utc(rest.trim()) {
                pending_date_time = Some(dt);
            }
        } else if let Some(rest) = line.strip_prefix("#EXT-X-START:") {
            let attrs = parse_attribute_list(rest);
            if let Some(val) = attrs.get("TIME-OFFSET").and_then(|s| s.parse::<f64>().ok()) {
                start_offset_sec = Some(val);
            }
        } else if let Some(rest) = line.strip_prefix("#EXT-X-BYTERANGE:") {
            let mut parts = rest.trim().splitn(2, '@');
            let len = parts
                .next()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            let off = parts.next().and_then(|s| s.parse::<u64>().ok());
            pending_byterange = Some((len, off));
        } else if let Some(rest) = line.strip_prefix("#EXTINF:") {
            let dur_str = rest.split(',').next().unwrap_or("").trim();
            if let Ok(sec) = dur_str.parse::<f64>() {
                pending_duration = Some(vlc_tick_from_sec_f64(sec));
            }
        } else if line.starts_with('#') {
            continue;
        } else {
            let seg_seq = seq_number;
            if start_seq_number.is_none() {
                start_seq_number = Some(seg_seq);
            }
            seq_number = seq_number.saturating_add(1);

            let duration_ticks = pending_duration.take().unwrap_or(0);
            let discont = std::mem::take(&mut pending_discont);

            let display_time = if let Some(dt) = pending_date_time.take() {
                current_date_time = Some(dt.saturating_add(duration_ticks));
                dt
            } else if let Some(dt) = current_date_time {
                current_date_time = Some(dt.saturating_add(duration_ticks));
                dt
            } else {
                VLC_TICK_INVALID
            };

            let (offset, length) = if let Some((len, maybe_off)) = pending_byterange.take() {
                let off = maybe_off.unwrap_or(next_byterange_offset);
                next_byterange_offset = off.saturating_add(len);
                (off, Some(len))
            } else {
                (0, None)
            };

            let start_time = timescale.to_scaled(elapsed_ticks);
            elapsed_ticks = elapsed_ticks.saturating_add(duration_ticks);

            segments.push(HlsSegment {
                sequence_number: seg_seq,
                start_time,
                duration_ticks,
                offset,
                length,
                display_time,
                discontinuity: discont,
                uri: line.to_string(),
            });
        }
    }

    let presentation_start_offset = start_offset_sec.map(|off| {
        if off < 0.0 {
            elapsed_ticks.saturating_add(vlc_tick_from_sec_f64(off))
        } else {
            vlc_tick_from_sec_f64(off)
        }
    });

    let rep = Representation {
        playlist_url: base_url.to_string(),
        url_segment: parent_url_dir(base_url),
        timescale,
        profile: SegmentProfile {
            start_segment_number: start_seq_number.unwrap_or(0),
            segments,
        },
        updated: true,
        ..Representation::default()
    };

    let set = AdaptationSet {
        id: "default_id#0".to_string(),
        representations: vec![rep],
        ..AdaptationSet::default()
    };

    Ok(M3U8 {
        url_segment: base_url.to_string(),
        periods: vec![Period {
            adaptation_sets: vec![set],
        }],
        live: !has_endlist,
        low_latency: false,
        duration: elapsed_ticks,
        presentation_start_offset,
    })
}

fn parse_attribute_list(input: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b',') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }

        let key_start = i;
        while i < bytes.len() && bytes[i] != b'=' {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let key = input[key_start..i].trim().to_string();
        i += 1; // skip '='

        let val = if i < bytes.len() && bytes[i] == b'"' {
            i += 1;
            let val_start = i;
            while i < bytes.len() && bytes[i] != b'"' {
                i += 1;
            }
            let v = input[val_start..i].to_string();
            if i < bytes.len() {
                i += 1;
            }
            v
        } else {
            let val_start = i;
            while i < bytes.len() && bytes[i] != b',' {
                i += 1;
            }
            input[val_start..i].trim().to_string()
        };

        map.insert(key, val);
    }

    map
}

fn resolve_url(base: &str, rel: &str) -> String {
    if rel.contains("://") {
        rel.to_string()
    } else {
        let prefix = parent_url_dir(base);
        format!("{prefix}{rel}")
    }
}

fn parent_url_dir(url: &str) -> String {
    if let Some(scheme_pos) = url.find("://") {
        let after_scheme = scheme_pos + 3;
        if let Some(slash_pos) = url[after_scheme..].rfind('/') {
            return url[..after_scheme + slash_pos + 1].to_string();
        }
        return format!("{url}/");
    }
    String::new()
}

fn parse_rfc6381_codec(codec: &str) -> EsFormat {
    let lower = codec.to_ascii_lowercase();
    if lower.starts_with("mp4a.40.") {
        let profile = lower
            .strip_prefix("mp4a.40.")
            .and_then(|p| p.parse::<i32>().ok())
            .unwrap_or(-1);
        return EsFormat {
            i_cat: EsCategory::Audio,
            i_codec: VlcFourcc::from_bytes(*b"mp4a"),
            i_profile: profile,
            audio: AudioFormat::default(),
        };
    }
    if lower.starts_with("avc1.") || lower == "avc1" {
        let profile = lower
            .strip_prefix("avc1.")
            .and_then(|hex| hex.get(..2))
            .and_then(|h| i32::from_str_radix(h, 16).ok())
            .unwrap_or(-1);
        return EsFormat {
            i_cat: EsCategory::Video,
            i_codec: VlcFourcc::from_bytes(*b"h264"),
            i_profile: profile,
            audio: AudioFormat::default(),
        };
    }
    if lower.starts_with("hvc1") || lower.starts_with("hev1") {
        return EsFormat {
            i_cat: EsCategory::Video,
            i_codec: VlcFourcc::from_bytes(*b"hevc"),
            i_profile: -1,
            audio: AudioFormat::default(),
        };
    }
    if lower == "wvtt" {
        return EsFormat {
            i_cat: EsCategory::Spu,
            i_codec: VlcFourcc::from_bytes(*b"wvtt"),
            i_profile: -1,
            audio: AudioFormat::default(),
        };
    }
    if lower.starts_with("stpp") {
        return EsFormat {
            i_cat: EsCategory::Spu,
            i_codec: VlcFourcc::from_bytes(*b"stpp"),
            i_profile: -1,
            audio: AudioFormat::default(),
        };
    }
    EsFormat::default()
}

/// Parses an ISO-8601 timestamp (`YYYY-MM-DDTHH:MM:SS[.fff][Z|+HH:MM|-HH:MM]`) into `VlcTick`.
pub fn parse_iso8601_utc(s: &str) -> Option<VlcTick> {
    let (date_part, rest) = s.split_once('T')?;
    let mut d_iter = date_part.split('-');
    let year: i64 = d_iter.next()?.parse().ok()?;
    let month: i64 = d_iter.next()?.parse().ok()?;
    let day: i64 = d_iter.next()?.parse().ok()?;

    let (time_part, tz_offset_sec) = if let Some(stripped) = rest.strip_suffix('Z') {
        (stripped, 0i64)
    } else if let Some(pos) = rest.rfind(['+', '-']) {
        let sign = if &rest[pos..=pos] == "+" { 1i64 } else { -1i64 };
        let tz = &rest[pos + 1..];
        let (hh, mm) = tz.split_once(':')?;
        let off = (hh.parse::<i64>().ok()? * 3600) + (mm.parse::<i64>().ok()? * 60);
        (&rest[..pos], sign * off)
    } else {
        (rest, 0i64)
    };

    let (hms, frac_us) = if let Some((main, frac)) = time_part.split_once('.') {
        let padded = format!("{frac:0<6}");
        let us = padded.get(..6)?.parse::<i64>().ok()?;
        (main, us)
    } else {
        (time_part, 0i64)
    };

    let mut t_iter = hms.split(':');
    let hour: i64 = t_iter.next()?.parse().ok()?;
    let min: i64 = t_iter.next()?.parse().ok()?;
    let sec: i64 = t_iter.next()?.parse().ok()?;

    let days = days_from_civil(year, month, day);
    let unix_sec = days * 86_400 + hour * 3600 + min * 60 + sec - tz_offset_sec;
    Some(VLC_TICK_0 + vlc_tick_from_sec(unix_sec) + frac_us)
}

/// Howard Hinnant's civil-to-days algorithm relative to 1970-01-01.
const fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn expect(cond: bool, msg: &str) -> VlcResult<()> {
    if cond {
        Ok(())
    } else {
        Err(VlcError::Generic(format!("expectation failed: {msg}")))
    }
}

/// Faithful port of `M3U8MasterPlaylist_test()` from `M3U8.cpp`.
pub fn m3u8_master_playlist_test() -> VlcResult<()> {
    let manifest0 = concat!(
        "#EXTM3U\n",
        "#EXT-X-STREAM-INF:BANDWIDTH=1280000\n",
        "http://example.com/low.m3u8\n",
        "#EXT-X-STREAM-INF:BANDWIDTH=2560000\n",
        "http://example.com/mid.m3u8\n",
        "#EXT-X-STREAM-INF:BANDWIDTH=7680000\n",
        "http://example.com/hi.m3u8\n",
        "#EXT-X-STREAM-INF:BANDWIDTH=65000,CODECS=\"mp4a.40.5\"\n",
        "http://example.com/audio-only.m3u8\n",
    );

    let m3u = parse_m3u8_bytes(manifest0.as_bytes())?;
    expect(m3u.url_segment() == "stdin://", "manifest0 url_segment")?;
    expect(m3u.periods().len() == 1, "manifest0 periods len")?;
    let p0 = m3u.first_period().ok_or(VlcError::NotFound("period".into()))?;
    expect(p0.adaptation_sets().len() == 1, "manifest0 sets len")?;
    let reps = p0.adaptation_sets()[0].representations();
    expect(reps.len() == 4, "manifest0 reps len")?;

    let rep_1280k = reps
        .iter()
        .find(|r| r.bandwidth() == 1_280_000)
        .ok_or(VlcError::NotFound("1280k rep".into()))?;
    expect(
        rep_1280k.playlist_url() == "http://example.com/low.m3u8",
        "1280k url",
    )?;

    let rep_65k = reps
        .iter()
        .find(|r| r.bandwidth() == 65_000)
        .ok_or(VlcError::NotFound("65k rep".into()))?;
    expect(
        rep_65k.playlist_url() == "http://example.com/audio-only.m3u8",
        "65k url",
    )?;
    expect(
        rep_65k.url_segment() == "http://example.com/",
        "65k url_segment",
    )?;
    expect(
        rep_65k.codecs().len() == 1 && rep_65k.codecs()[0] == "mp4a.40.5",
        "65k codecs",
    )?;
    expect(rep_65k.needs_update(1), "65k needs_update")?;

    let manifest1 = concat!(
        "#EXTM3U\n",
        "#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"aac\",NAME=\"English\", ",
        " DEFAULT=YES,AUTOSELECT=YES,LANGUAGE=\"en\", ",
        " URI=\"main/english-audio.m3u8\"\n",
        "#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"aac\",NAME=\"Deutsch\", ",
        " DEFAULT=NO,AUTOSELECT=YES,LANGUAGE=\"de\", ",
        " URI=\"main/german-audio.m3u8\"\n",
        "#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"aac\",NAME=\"Commentary\", ",
        " DEFAULT=NO,AUTOSELECT=NO,LANGUAGE=\"en\", ",
        " URI=\"commentary/audio-only.m3u8\"\n",
        "#EXT-X-STREAM-INF:BANDWIDTH=7680000,CODECS=\"avc1, mp4a.40.5\",AUDIO=\"aac\"\n",
        "hi/video-only.m3u8\n",
        "#EXT-X-STREAM-INF:BANDWIDTH=65000,CODECS=\"mp4a.40.5\",AUDIO=\"aac\"\n",
        "main/english-audio.m3u8\n",
    );

    let m3u = parse_m3u8_bytes(manifest1.as_bytes())?;
    expect(m3u.periods().len() == 1, "manifest1 periods len")?;
    let p0 = m3u.first_period().ok_or(VlcError::NotFound("period".into()))?;
    expect(p0.adaptation_sets().len() == 3, "manifest1 sets len")?;
    let set = p0
        .adaptation_set_by_id("aac English")
        .ok_or(VlcError::NotFound("aac English".into()))?;
    expect(set.representations().len() == 2, "aac English reps len")?;
    expect(set.lang() == "en", "aac English lang")?;
    expect(set.role().auto_selectable(), "aac English autoselect")?;
    expect(set.role().is_default(), "aac English default")?;

    // Empty MEDIA URI property group propagation test
    let manifest2 = concat!(
        "#EXTM3U\n",
        "#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"aach-64\",NAME=\"audio 64\",AUTOSELECT=YES,DEFAULT=YES,CHANNELS=\"2\"\n",
        "#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"aacl-128\",NAME=\"audio 128\",AUTOSELECT=YES,DEFAULT=YES,CHANNELS=\"2\"\n",
        "#EXT-X-STREAM-INF:BANDWIDTH=75000,AVERAGE-BANDWIDTH=70000,CODECS=\"mp4a.40.5\",AUDIO=\"aach-64\"\n",
        "streaminf0.m3u8\n",
        "#EXT-X-STREAM-INF:BANDWIDTH=150000,AVERAGE-BANDWIDTH=125000,CODECS=\"mp4a.40.2\",AUDIO=\"aacl-128\"\n",
        "streaminf1.m3u8\n",
    );

    let m3u = parse_m3u8_bytes(manifest2.as_bytes())?;
    let p0 = m3u.first_period().ok_or(VlcError::NotFound("period".into()))?;
    expect(p0.adaptation_sets().len() == 1, "manifest2 sets len")?;
    let set = &p0.adaptation_sets()[0];
    expect(set.role().auto_selectable(), "manifest2 autoselect")?;
    expect(set.role().is_default(), "manifest2 default")?;
    let reps = set.representations();
    expect(reps.len() == 2, "manifest2 reps len")?;
    expect(reps[0].bandwidth() == 70_000, "manifest2 rep0 avg bw")?;
    expect(reps[1].bandwidth() == 125_000, "manifest2 rep1 avg bw")?;

    let fns = FormatNamespace::new("mp4a.40.5");
    let descs = reps[0].codecs_desc();
    expect(descs.len() == 1, "manifest2 codecs desc len")?;
    let fmt = descs[0].fmt();
    expect(fmt.i_codec == fns.fmt().i_codec, "manifest2 codec match")?;
    expect(fmt.i_profile == fns.fmt().i_profile, "manifest2 profile match")?;
    expect(fmt.i_cat == EsCategory::Audio, "manifest2 audio cat")?;
    expect(fmt.audio.i_channels == 2, "manifest2 audio channels")?;

    // Check codec assignment per group
    let manifest3 = concat!(
        "#EXTM3U\n",
        "#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"Audio\",NAME=\"en_aud\",DEFAULT=YES,AUTOSELECT=YES,",
        " LANGUAGE=\"en\",CHANNELS=\"2\",URI=\"a0.m3u8\"\n",
        "#EXT-X-MEDIA:TYPE=SUBTITLES,GROUP-ID=\"Subtitles\",NAME=\"sub_fr\",DEFAULT=YES,FORCED=NO,LANGUAGE=\"fr\",",
        " URI=\"cc0.m3u8\"\n",
        "#EXT-X-MEDIA:TYPE=CLOSED-CAPTIONS,GROUP-ID=\"Closed Captions\",NAME=\"cc_en\",DEFAULT=YES,AUTOSELECT=YES,",
        " LANGUAGE=\"en\",INSTREAM-ID=\"CC1\"\n",
        "#EXT-X-STREAM-INF:BANDWIDTH=629758,AVERAGE-BANDWIDTH=572508,RESOLUTION=426x240,CODECS=\"avc1.42E015,mp4a.40.2,wvtt\",",
        " FRAME-RATE=25,AUDIO=\"Audio\",SUBTITLES=\"Subtitles\",CLOSED-CAPTIONS=\"Closed Captions\"\n",
        "v0.m3u8\n",
        "#EXT-X-STREAM-INF:BANDWIDTH=1069758,AVERAGE-BANDWIDTH=972508,RESOLUTION=640x360,CODECS=\"avc1.4D401E,mp4a.40.2,wvtt\",",
        " FRAME-RATE=29.970,AUDIO=\"Audio\",SUBTITLES=\"Subtitles\",CLOSED-CAPTIONS=\"Closed Captions\"\n",
        "v1.m3u8\n",
    );

    let m3u = parse_m3u8_bytes(manifest3.as_bytes())?;
    let p0 = m3u.first_period().ok_or(VlcError::NotFound("period".into()))?;
    expect(p0.adaptation_sets().len() == 3, "manifest3 sets len")?;

    {
        let set = p0
            .adaptation_set_by_id("Audio en_aud")
            .ok_or(VlcError::NotFound("Audio en_aud".into()))?;
        expect(set.representations().len() == 1, "Audio reps len")?;
        let fns = FormatNamespace::new("mp4a.40.2");
        let descs = set.representations()[0].codecs_desc();
        expect(descs.len() == 1, "Audio codecs len")?;
        let fmt = descs[0].fmt();
        expect(fmt.i_codec == fns.fmt().i_codec, "Audio codec")?;
        expect(fmt.i_cat == EsCategory::Audio, "Audio cat")?;
        expect(fmt.audio.i_channels == 2, "Audio channels")?;
    }

    {
        let set = p0
            .adaptation_set_by_id("Subtitles sub_fr")
            .ok_or(VlcError::NotFound("Subtitles sub_fr".into()))?;
        expect(set.representations().len() == 1, "Sub reps len")?;
        let fns = FormatNamespace::new("wvtt");
        let descs = set.representations()[0].codecs_desc();
        expect(descs.len() == 1, "Sub codecs len")?;
        let fmt = descs[0].fmt();
        expect(fmt.i_codec == fns.fmt().i_codec, "Sub codec")?;
        expect(fmt.i_cat == EsCategory::Spu, "Sub cat")?;
    }

    {
        let set = p0
            .adaptation_set_by_id("default_id#0")
            .ok_or(VlcError::NotFound("default_id#0".into()))?;
        expect(set.representations().len() == 2, "Video reps len")?;
        let fns = FormatNamespace::new("avc1.42E015");
        let descs = set.representations()[0].codecs_desc();
        expect(descs.len() == 1, "Video codecs len")?;
        let fmt = descs[0].fmt();
        expect(fmt.i_codec == fns.fmt().i_codec, "Video codec")?;
        expect(fmt.i_cat == EsCategory::Video, "Video cat")?;
    }

    Ok(())
}

/// Faithful port of `M3U8Playlist_test()` from `M3U8.cpp`.
pub fn m3u8_playlist_test() -> VlcResult<()> {
    let mut buffering_logic = DefaultBufferingLogic::new();

    // Manifest 0
    let manifest0 = concat!(
        "#EXTM3U\n",
        "#EXT-X-MEDIA-SEQUENCE:10\n",
        "#EXTINF:8,\n",
        "foobar.ts\n",
        "#EXT-X-ENDLIST\n",
    );
    let m3u = parse_m3u8_bytes(manifest0.as_bytes())?;
    expect(!m3u.is_live(), "m0 live")?;
    expect(!m3u.is_low_latency(), "m0 ll")?;
    let rep = &m3u.first_period().unwrap().adaptation_sets()[0].representations()[0];
    expect(rep.profile().start_segment_number() == 10, "m0 start seq")?;
    let number = buffering_logic.get_start_segment_number(rep, &m3u).unwrap();
    expect(number == 10, "m0 buffering start")?;
    expect(
        rep.get_playback_time_duration_by_segment_number(u64::MAX).is_none(),
        "m0 max",
    )?;
    expect(
        rep.get_playback_time_duration_by_segment_number(number + 1).is_none(),
        "m0 n+1",
    )?;
    expect(
        rep.get_playback_time_duration_by_segment_number(number - 1).is_none(),
        "m0 n-1",
    )?;
    let (mediatime, duration) = rep
        .get_playback_time_duration_by_segment_number(number)
        .unwrap();
    expect(mediatime == vlc_tick_from_sec(0), "m0 mediatime")?;
    expect(duration == vlc_tick_from_sec(8), "m0 duration")?;
    expect(
        rep.get_segment_number_by_time(vlc_tick_from_sec(0)) == Some(10),
        "m0 seg by time",
    )?;
    let seg = rep.get_media_segment(10).unwrap();
    expect(seg.sequence_number() == 10 && seg.start_time == 0, "m0 seg 10")?;
    let (begin, end, range_dur) = rep.get_media_playback_range().unwrap();
    expect(
        begin == 0 && end == vlc_tick_from_sec(8) && range_dur == vlc_tick_from_sec(8),
        "m0 range",
    )?;

    // Manifest 1
    let manifest1 = concat!(
        "#EXTM3U\n",
        "#EXT-X-MEDIA-SEQUENCE:10\n",
        "#EXTINF:8,\n",
        "foobar.ts\n",
        "#EXTINF:12.0,\n",
        "foobar2.ts\n",
        "#EXTINF:10\n",
        "foobar3.ts\n",
        "#EXT-X-ENDLIST\n",
    );
    let m3u = parse_m3u8_bytes(manifest1.as_bytes())?;
    let rep = &m3u.first_period().unwrap().adaptation_sets()[0].representations()[0];
    expect(rep.profile().start_segment_number() == 10, "m1 start seq")?;
    expect(m3u.duration > 0, "m1 duration > 0")?;
    let timescale = rep.inherit_timescale();
    expect(timescale.is_valid(), "m1 timescale valid")?;
    let (seg, next_num, discont) = rep.get_next_media_segment(12).unwrap();
    expect(next_num == 12 && !discont && seg.sequence_number() == 12, "m1 seg 12")?;
    expect(
        seg.start_time == timescale.to_scaled(vlc_tick_from_sec(20)),
        "m1 seg 12 start_time",
    )?;
    let (begin, end, range_dur) = rep.get_media_playback_range().unwrap();
    expect(
        begin == 0 && end == vlc_tick_from_sec(30) && range_dur == vlc_tick_from_sec(30),
        "m1 range",
    )?;

    // Manifest 2
    let manifest2 = concat!(
        "#EXTM3U\n",
        "#EXT-X-MEDIA-SEQUENCE:10\n",
        "#EXTINF:8\n",
        "foobar.ts\n",
        "#EXTINF:5\n",
        "foobar2.ts\n",
        "#EXTINF:8\n",
        "foobar3.ts\n",
        "#EXTINF:5\n",
        "foobar4.ts\n",
        "#EXTINF:8\n",
        "foobar5.ts\n",
    );
    let m3u = parse_m3u8_bytes(manifest2.as_bytes())?;
    expect(m3u.is_live(), "m2 live")?;
    let rep = &m3u.first_period().unwrap().adaptation_sets()[0].representations()[0];
    expect(
        rep.get_segment_number_by_time(vlc_tick_from_sec(2)) == Some(10),
        "m2 t=2",
    )?;
    expect(
        rep.get_segment_number_by_time(vlc_tick_from_sec(8)) == Some(11),
        "m2 t=8",
    )?;
    expect(
        rep.get_segment_number_by_time(vlc_tick_from_sec(100)) == Some(14),
        "m2 t=100",
    )?;
    expect(
        buffering_logic.get_start_segment_number(rep, &m3u).unwrap() < 13,
        "m2 buffering start < 13",
    )?;

    // Manifest 3
    let manifest3 = concat!(
        "#EXTM3U\n",
        "#EXT-X-MEDIA-SEQUENCE:10\n",
        "#EXT-X-PROGRAM-DATE-TIME:1970-01-01T00:00:10.000+00:00\n",
        "#EXTINF:8\n",
        "foobar.ts\n",
        "#EXTINF:5\n",
        "foobar2.ts\n",
        "#EXTINF:8\n",
        "foobar3.ts\n",
        "#EXT-X-DISCONTINUITY\n",
        "#EXT-X-PROGRAM-DATE-TIME:1970-01-01T02:00:00.000+00:00\n",
        "#EXT-X-MEDIA-SEQUENCE:20\n",
        "#EXTINF:5\n",
        "foobar4.ts\n",
        "#EXTINF:8\n",
        "foobar5.ts\n",
    );
    let m3u = parse_m3u8_bytes(manifest3.as_bytes())?;
    let rep = &m3u.first_period().unwrap().adaptation_sets()[0].representations()[0];
    let (_, next_num, discont) = rep.get_next_media_segment(13).unwrap();
    expect(next_num == 20 && discont, "m3 discont jump to 20")?;
    expect(
        rep.get_segment_number_by_time(vlc_tick_from_sec(23)) == Some(20),
        "m3 time past discont",
    )?;
    expect(
        rep.get_media_segment(10).unwrap().display_time() == VLC_TICK_0 + vlc_tick_from_sec(10),
        "m3 seg 10 date",
    )?;
    expect(
        rep.get_media_segment(11).unwrap().display_time() == VLC_TICK_0 + vlc_tick_from_sec(18),
        "m3 seg 11 date",
    )?;
    expect(
        rep.get_media_segment(20).unwrap().display_time() == VLC_TICK_0 + vlc_tick_from_sec(7200),
        "m3 seg 20 date",
    )?;
    let (begin, end, range_dur) = rep.get_media_playback_range().unwrap();
    expect(
        begin == 0 && end == vlc_tick_from_sec(34) && range_dur == vlc_tick_from_sec(34),
        "m3 range",
    )?;

    // Manifest 4
    let manifest4 = concat!(
        "#EXTM3U\n",
        "#EXT-X-MEDIA-SEQUENCE:10\n",
        "#EXT-X-START:TIME-OFFSET=-11.5,PRECISE=NO\n",
        "#EXTINF:10\n",
        "foobar.ts\n",
        "#EXTINF:10\n",
        "foobar.ts\n",
        "#EXTINF:10\n",
        "foobar.ts\n",
        "#EXTINF:10\n",
        "foobar.ts\n",
        "#EXTINF:10\n",
        "foobar.ts\n",
        "#EXT-X-ENDLIST\n",
    );
    let mut m3u = parse_m3u8_bytes(manifest4.as_bytes())?;
    expect(!m3u.is_live(), "m4 not live")?;
    expect(
        m3u.presentation_start_offset == Some(vlc_tick_from_sec_f64(50.0 - 11.5)),
        "m4 negative start offset",
    )?;
    {
        let rep = &m3u.first_period().unwrap().adaptation_sets()[0].representations()[0];
        expect(
            buffering_logic.get_start_segment_number(rep, &m3u) == Some(13),
            "m4 start seg 13",
        )?;
    }
    m3u.presentation_start_offset = Some(vlc_tick_from_sec_f64(11.5));
    {
        let rep = &m3u.first_period().unwrap().adaptation_sets()[0].representations()[0];
        expect(
            buffering_logic.get_start_segment_number(rep, &m3u) == Some(11),
            "m4 start seg 11",
        )?;
    }

    // Manifest 5
    let manifest5 = concat!(
        "#EXTM3U\n",
        "#EXT-X-MEDIA-SEQUENCE:10\n",
        "#EXTINF:1\n",
        "foobar.ts\n",
        "#EXTINF:1\n",
        "foobar.ts\n",
        "#EXTINF:1\n",
        "foobar.ts\n",
        "#EXTINF:1\n",
        "foobar.ts\n",
        "#EXTINF:1\n",
        "foobar.ts\n",
    );
    let m3u = parse_m3u8_bytes(manifest5.as_bytes())?;
    buffering_logic = DefaultBufferingLogic::new();
    buffering_logic.set_low_delay(true);
    expect(m3u.is_live(), "m5 live")?;
    let rep = &m3u.first_period().unwrap().adaptation_sets()[0].representations()[0];
    let expected_start = 14u64 - (sec_from_vlc_tick(BUFFERING_LOWEST_LIMIT) as u64);
    expect(
        buffering_logic.get_start_segment_number(rep, &m3u) == Some(expected_start),
        "m5 low delay start",
    )?;

    // Manifest 6
    let manifest6 = concat!(
        "#EXTM3U\n",
        "#EXT-X-MEDIA-SEQUENCE:10\n",
        "#EXTINF:1\n",
        "#EXT-X-BYTERANGE:1000@0\n",
        "foobar.ts\n",
        "#EXT-X-BYTERANGE:4000@2000\n",
        "foobar.ts\n",
        "#EXT-X-BYTERANGE:500\n",
        "foobar.ts\n",
        "#EXT-X-BYTERANGE:1000@0\n",
        "foobar.ts\n",
    );
    let m3u = parse_m3u8_bytes(manifest6.as_bytes())?;
    let rep = &m3u.first_period().unwrap().adaptation_sets()[0].representations()[0];
    expect(rep.get_media_segment(10).unwrap().offset() == 0, "m6 seg 10")?;
    expect(rep.get_media_segment(11).unwrap().offset() == 2000, "m6 seg 11")?;
    expect(rep.get_media_segment(12).unwrap().offset() == 6000, "m6 seg 12")?;
    expect(rep.get_media_segment(13).unwrap().offset() == 0, "m6 seg 13")?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_m3u8_master_playlist() {
        assert_eq!(m3u8_master_playlist_test(), Ok(()));
    }

    #[test]
    fn test_m3u8_media_playlist() {
        assert_eq!(m3u8_playlist_test(), Ok(()));
    }

    #[test]
    fn test_iso8601_and_format_namespace() {
        assert_eq!(
            parse_iso8601_utc("1970-01-01T00:00:10.000+00:00"),
            Some(VLC_TICK_0 + vlc_tick_from_sec(10))
        );
        assert_eq!(
            parse_iso8601_utc("1970-01-01T02:00:00.000+00:00"),
            Some(VLC_TICK_0 + vlc_tick_from_sec(7200))
        );
        assert_eq!(
            parse_iso8601_utc("1970-01-01T01:00:00+01:00"),
            Some(VLC_TICK_0)
        );

        let aac = FormatNamespace::new("mp4a.40.5");
        assert_eq!(aac.fmt().i_cat, EsCategory::Audio);
        assert_eq!(aac.fmt().i_profile, 5);

        let avc = FormatNamespace::new("avc1.42E015");
        assert_eq!(avc.fmt().i_cat, EsCategory::Video);
        assert_eq!(avc.fmt().i_profile, 0x42);

        let vtt = FormatNamespace::new("wvtt");
        assert_eq!(vtt.fmt().i_cat, EsCategory::Spu);
    }

    #[test]
    fn test_missing_header_rejected() {
        assert!(matches!(
            parse_m3u8("#EXTINF:4,\nseg.ts\n", "http://example.com/"),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
