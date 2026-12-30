//! Pure-Rust port of `videolan/vlc` `modules/demux/hls/HLSStreams.hpp`.
//!
//! Copyright (C) 2015 - VideoLAN and VLC authors
//! SPDX-License-Identifier: LGPL-2.1-or-later
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published
//! by the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! Upstream provenance: `modules/demux/hls/HLSStreams.hpp` (LGPL-2.1-or-later).
//!
//! Declares [`HlsStream`] (`hls::HLSStream`) and [`HlsStreamFactory`]
//! (`hls::HLSStreamFactory`) along with the self-contained adaptive stream,
//! format, tracker-event, and demuxer-descriptor contracts referenced by the
//! upstream header.

use crate::prelude::*;

/// FourCC for the ID3v2 Private frame (`PRIV`).
pub const ID3_FOURCC_PRIV: VlcFourcc = VlcFourcc::from_bytes(*b"PRIV");

/// Apple HLS ID3 `PRIV` owner identifier for MPEG-2 Transport Stream timestamps
/// (`"com.apple.streaming.transportStreamTimestamp\0"`, 45 bytes).
pub const HLS_ID3_PRIV_TIMESTAMP_OWNER: &[u8] =
    b"com.apple.streaming.transportStreamTimestamp\0";

/// Exact byte length of an Apple HLS timestamp `PRIV` payload (45-byte owner + 8-byte BE u64).
pub const HLS_ID3_PRIV_TIMESTAMP_PAYLOAD_LEN: usize = 53;

/// MPEG-2 Transport Stream clock frequency (90 kHz).
pub const MPEGTS_CLOCK_HZ: i64 = 90_000;

/// Adaptive elementary stream container/payload format (`adaptive::StreamFormat::Type`).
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

/// Wrapper type matching `adaptive::StreamFormat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct StreamFormat {
    pub kind: StreamFormatType,
}

impl StreamFormat {
    /// Default peek size used for stream format detection (`StreamFormat::PEEK_SIZE`).
    pub const PEEK_SIZE: usize = 4096;

    pub const fn new(kind: StreamFormatType) -> Self {
        Self { kind }
    }
}

impl From<StreamFormatType> for StreamFormat {
    fn from(kind: StreamFormatType) -> Self {
        Self::new(kind)
    }
}

/// Adaptive playlist track role (`adaptive::playlist::Role::Value`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamRole {
    Caption,
    Subtitle,
    Main,
    Alternate,
    Supplementary,
    Commentary,
    Dub,
    Description,
    Sign,
    Metadata,
    ForcedSubtitle,
    Emergency,
    #[default]
    Unknown,
}

/// Segment tracker event discriminant (`adaptive::TrackerEvent::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TrackerEventType {
    Discontinuity,
    SegmentGap,
    RepresentationSwitch,
    RepresentationUpdated,
    RepresentationUpdateFailed,
    FormatChange,
    SegmentChange,
    BufferingStateUpdate,
    BufferingLevelChange,
    PositionChange,
}

/// Segment tracker notification (`adaptive::TrackerEvent`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TrackerEvent {
    event_type: TrackerEventType,
}

impl TrackerEvent {
    pub const fn new(event_type: TrackerEventType) -> Self {
        Self { event_type }
    }

    pub const fn get_type(&self) -> TrackerEventType {
        self.event_type
    }
}

/// Demuxer configuration descriptor returned by [`AbstractStream::new_demux`],
/// representing `adaptive::AbstractDemuxer *`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DemuxerSpec {
    pub demuxer_name: &'static str,
    pub bitstream_switch_compatible: bool,
    pub restarts_on_each_segment: bool,
}

impl DemuxerSpec {
    pub const fn new(demuxer_name: &'static str) -> Self {
        Self {
            demuxer_name,
            bitstream_switch_compatible: true,
            restarts_on_each_segment: false,
        }
    }
}

/// Virtual stream contract matching the overridden methods of `adaptive::AbstractStream`.
pub trait AbstractStream {
    fn check_block(&mut self, block: Option<VlcFrame>, is_first: bool) -> Option<VlcFrame>;
    fn new_demux(&self, format: StreamFormat) -> Option<DemuxerSpec>;
    fn tracker_event(&mut self, event: &TrackerEvent);
}

/// Factory contract matching `adaptive::AbstractStreamFactory`.
pub trait AbstractStreamFactory {
    type Stream: AbstractStream;

    fn create(&self, format: StreamFormat, role: StreamRole) -> Option<Self::Stream>;
}

/// HLS adaptive stream (`hls::HLSStream`), extending `adaptive::AbstractStream`.
///
/// Handles HLS-specific ID3v2 tag stripping and metadata extraction (including
/// `com.apple.streaming.transportStreamTimestamp` `PRIV` frames), WebVTT
/// `X-TIMESTAMP-MAP` synchronization, demuxer selection per [`StreamFormat`],
/// and segment-continuity updates on format changes.
#[derive(Debug, Clone, PartialEq)]
pub struct HlsStream {
    p_meta: VlcMeta,
    b_meta_updated: bool,
    format: StreamFormat,
    contiguous: bool,
    stream_role: StreamRole,
    associated_timestamp_offset: Option<VlcTick>,
    associated_timestamp_mapping: Option<(VlcTick, VlcTick)>,
    pending_meta_updates: Vec<VlcMeta>,
    initialized: bool,
}

impl Default for HlsStream {
    fn default() -> Self {
        Self::new()
    }
}

impl HlsStream {
    /// Constructs a new [`HlsStream`] (`HLSStream::HLSStream(demux_t *)`).
    pub fn new() -> Self {
        Self {
            p_meta: VlcMeta::new(),
            b_meta_updated: false,
            format: StreamFormat::default(),
            contiguous: true,
            stream_role: StreamRole::Unknown,
            associated_timestamp_offset: None,
            associated_timestamp_mapping: None,
            pending_meta_updates: Vec::new(),
            initialized: false,
        }
    }

    /// Initializes the stream with its [`StreamFormat`] and playlist [`StreamRole`],
    /// mirroring `AbstractStream::init(const StreamFormat &, SegmentTracker *)`.
    pub fn init(&mut self, format: StreamFormat, role: StreamRole) -> bool {
        if format.kind == StreamFormatType::Unsupported {
            return false;
        }
        self.format = format;
        self.stream_role = role;
        self.initialized = true;
        true
    }

    /// Returns a reference to the accumulated stream metadata (`p_meta`).
    pub fn meta(&self) -> &VlcMeta {
        &self.p_meta
    }

    /// Returns whether metadata was updated since the last [`Self::check_block`] flush.
    pub const fn is_meta_updated(&self) -> bool {
        self.b_meta_updated
    }

    /// Returns whether segments in this stream are considered contiguous.
    pub const fn is_contiguous(&self) -> bool {
        self.contiguous
    }

    /// Returns the active [`StreamFormat`].
    pub const fn format(&self) -> StreamFormat {
        self.format
    }

    /// Returns the active playlist [`StreamRole`].
    pub const fn stream_role(&self) -> StreamRole {
        self.stream_role
    }

    /// Returns whether [`Self::init`] succeeded.
    pub const fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Returns the latest ID3 `PRIV` timestamp offset applied to the ES output, if any.
    pub const fn associated_timestamp_offset(&self) -> Option<VlcTick> {
        self.associated_timestamp_offset
    }

    /// Returns the latest `(mpegts, muxed)` WebVTT timestamp mapping, if any.
    pub const fn associated_timestamp_mapping(&self) -> Option<(VlcTick, VlcTick)> {
        self.associated_timestamp_mapping
    }

    /// Drains metadata snapshots scheduled for ES-out dispatch during [`Self::check_block`].
    pub fn drain_pending_meta_updates(&mut self) -> Vec<VlcMeta> {
        std::mem::take(&mut self.pending_meta_updates)
    }

    /// Inspects and filters an incoming segment block (`HLSStream::checkBlock`).
    ///
    /// On the first block of a segment (`is_first == true`):
    /// - Strips leading ID3v2 tags and dispatches each frame to [`Self::id3tag_parse_handler`].
    /// - For [`StreamFormatType::WebVTT`], parses `X-TIMESTAMP-MAP=LOCAL:...,MPEGTS:...`
    ///   and updates the associated timestamp mapping.
    /// - Schedules a metadata update if any non-`PRIV` ID3 tag modified `p_meta`.
    pub fn check_block(&mut self, block: Option<VlcFrame>, is_first: bool) -> Option<VlcFrame> {
        let mut frame = block?;

        if is_first {
            while is_id3_tag(&frame.data, false) {
                let consumed = self.parse_id3_container(&frame.data);
                if consumed == 0 || consumed >= frame.data.len() {
                    break;
                }
                frame.data.drain(..consumed);
            }

            if self.format.kind == StreamFormatType::WebVTT && frame.data.len() > 7 {
                if let Some((mpegts_tick, local_tick)) = parse_webvtt_timestamp_map(&frame.data[7..])
                {
                    self.set_metadata_time_mapping(
                        VLC_TICK_0.saturating_add(mpegts_tick),
                        VLC_TICK_0.saturating_add(local_tick),
                    );
                }
            }
        }

        if self.b_meta_updated {
            self.b_meta_updated = false;
            self.pending_meta_updates.push(self.p_meta.clone());
        }

        Some(frame)
    }

    /// Selects the demuxer specification for a given [`StreamFormat`] (`HLSStream::newDemux`).
    pub fn new_demux(&self, format: StreamFormat) -> Option<DemuxerSpec> {
        match format.kind {
            StreamFormatType::PackedAAC => Some(DemuxerSpec::new("aac")),
            StreamFormatType::PackedMP3 | StreamFormatType::PackedAC3 => {
                Some(DemuxerSpec::new("es"))
            }
            StreamFormatType::MPEG2TS => {
                let mut spec = DemuxerSpec::new("ts");
                spec.bitstream_switch_compatible = false;
                Some(spec)
            }
            StreamFormatType::MP4 => Some(DemuxerSpec::new("mp4")),
            StreamFormatType::Ogg => Some(DemuxerSpec::new("ogg")),
            StreamFormatType::WebVTT => {
                let mut spec = DemuxerSpec::new("webvttstream");
                spec.restarts_on_each_segment = true;
                Some(spec)
            }
            StreamFormatType::WebM
            | StreamFormatType::TTML
            | StreamFormatType::Unknown
            | StreamFormatType::Unsupported => None,
        }
    }

    /// Handles segment tracker events (`HLSStream::trackerEvent`).
    pub fn tracker_event(&mut self, event: &TrackerEvent) {
        if event.get_type() == TrackerEventType::FormatChange {
            self.contiguous = match self.format.kind {
                StreamFormatType::WebVTT => false,
                StreamFormatType::Unknown => {
                    !matches!(self.stream_role, StreamRole::Caption | StreamRole::Subtitle)
                }
                _ => true,
            };
        }
    }

    /// Callback adapter mirroring `HLSStream::ID3TAG_Parse_Handler`.
    fn id3tag_parse_handler(&mut self, tag: VlcFourcc, payload: &[u8]) -> VlcResult<()> {
        self.parse_id3_tag(tag, payload)
    }

    /// Dispatches a parsed ID3v2 frame (`HLSStream::ParseID3Tag`).
    fn parse_id3_tag(&mut self, tag: VlcFourcc, payload: &[u8]) -> VlcResult<()> {
        if tag == ID3_FOURCC_PRIV {
            let _ = self.parse_id3_priv_tag(payload);
        } else {
            self.handle_id3_meta_tag(tag, payload);
        }
        Ok(())
    }

    /// Parses an Apple HLS `PRIV` timestamp tag (`HLSStream::ParseID3PrivTag`).
    fn parse_id3_priv_tag(&mut self, payload: &[u8]) -> VlcResult<()> {
        if payload.len() == HLS_ID3_PRIV_TIMESTAMP_PAYLOAD_LEN
            && payload.starts_with(HLS_ID3_PRIV_TIMESTAMP_OWNER)
        {
            let raw_pts = u64::from_be_bytes([
                payload[45],
                payload[46],
                payload[47],
                payload[48],
                payload[49],
                payload[50],
                payload[51],
                payload[52],
            ]);
            if let Some(tick) = mpegts_90khz_to_vlc_tick(raw_pts) {
                self.set_metadata_time_offset(tick);
            }
        }
        Ok(())
    }

    /// Updates the associated timestamp offset (`HLSStream::setMetadataTimeOffset`).
    fn set_metadata_time_offset(&mut self, offset: VlcTick) {
        if offset >= 0 {
            self.associated_timestamp_offset = Some(offset);
        } else {
            self.associated_timestamp_offset = None;
        }
    }

    /// Updates the associated MPEG-TS-to-local time mapping (`HLSStream::setMetadataTimeMapping`).
    fn set_metadata_time_mapping(&mut self, mpegts: VlcTick, muxed: VlcTick) {
        self.associated_timestamp_mapping = Some((mpegts, muxed));
    }

    fn parse_id3_container(&mut self, data: &[u8]) -> usize {
        if !is_id3_tag(data, false) {
            return 0;
        }
        let id3_size = read_id3_size(&data[6..10], true) as usize;
        if id3_size > data.len() - 10 {
            return 0;
        }
        let mut total_size = 10 + id3_size;
        if data.len() >= total_size + 10 && is_id3_tag(&data[total_size..], true) {
            total_size += 10;
        }

        let major = data[3];
        let flags = data[5];
        let mut pos = 10;
        let frame_end = 10 + id3_size;

        if (major == 3 || major == 4) && (flags & 0x40) != 0 {
            if frame_end - pos < 6 {
                return 0;
            }
            let mut ext_hdr = read_id3_size(&data[pos..pos + 4], true) as usize;
            if major == 3 {
                if ext_hdr != 6 && ext_hdr != 10 {
                    return 0;
                }
                ext_hdr += 4;
            }
            if frame_end - pos < ext_hdr {
                return 0;
            }
            pos += ext_hdr;
        }

        while frame_end.saturating_sub(pos) > 10 {
            let tag = VlcFourcc::from_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
            let frame_size = read_id3_size(&data[pos + 4..pos + 8], major != 3) as usize;
            if frame_size > frame_end - pos - 10 {
                break;
            }
            if frame_size != 0 {
                let payload = &data[pos + 10..pos + 10 + frame_size];
                if self.id3tag_parse_handler(tag, payload).is_err() {
                    break;
                }
            }
            pos += 10 + frame_size;
        }

        total_size
    }

    fn handle_id3_meta_tag(&mut self, tag: VlcFourcc, payload: &[u8]) {
        let key = match &tag.to_bytes() {
            b"TIT2" => "title",
            b"TPE1" => "artist",
            b"TALB" => "album",
            b"TRCK" => "track_number",
            b"TYER" | b"TDRC" => "date",
            b"TCON" => "genre",
            b"TCOP" => "copyright",
            b"TPUB" => "publisher",
            _ => return,
        };
        if let Some(text) = decode_id3_text_payload(payload) {
            self.p_meta.set(key, text);
            self.b_meta_updated = true;
        }
    }
}

impl AbstractStream for HlsStream {
    fn check_block(&mut self, block: Option<VlcFrame>, is_first: bool) -> Option<VlcFrame> {
        HlsStream::check_block(self, block, is_first)
    }

    fn new_demux(&self, format: StreamFormat) -> Option<DemuxerSpec> {
        HlsStream::new_demux(self, format)
    }

    fn tracker_event(&mut self, event: &TrackerEvent) {
        HlsStream::tracker_event(self, event)
    }
}

/// Factory creating [`HlsStream`] instances (`hls::HLSStreamFactory`).
#[derive(Debug, Copy, Clone, Default)]
pub struct HlsStreamFactory;

impl HlsStreamFactory {
    pub const fn new() -> Self {
        Self
    }

    /// Allocates and initializes an [`HlsStream`] (`HLSStreamFactory::create`).
    pub fn create(&self, format: StreamFormat, role: StreamRole) -> Option<HlsStream> {
        let mut stream = HlsStream::new();
        if !stream.init(format, role) {
            return None;
        }
        Some(stream)
    }
}

impl AbstractStreamFactory for HlsStreamFactory {
    type Stream = HlsStream;

    fn create(&self, format: StreamFormat, role: StreamRole) -> Option<Self::Stream> {
        HlsStreamFactory::create(self, format, role)
    }
}

fn is_id3_tag(buf: &[u8], footer: bool) -> bool {
    let magic = if footer { b"3DI" } else { b"ID3" };
    buf.len() >= 10
        && &buf[..3] == magic
        && buf[3] < 0xFF
        && buf[4] < 0xFF
        && (u32::from_be_bytes([buf[6], buf[7], buf[8], buf[9]]) & 0x8080_8080) == 0
}

fn read_id3_size(buf: &[u8], syncsafe: bool) -> u32 {
    if !syncsafe {
        return u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]);
    }
    (u32::from(buf[3]) & 0x7F)
        | ((u32::from(buf[2]) & 0x7F) << 7)
        | ((u32::from(buf[1]) & 0x7F) << 14)
        | ((u32::from(buf[0]) & 0x7F) << 21)
}

fn decode_id3_text_payload(payload: &[u8]) -> Option<String> {
    if payload.len() <= 1 {
        return None;
    }
    let encoding = payload[0];
    let body = &payload[1..];
    let decoded = match encoding {
        0 => body.iter().map(|&b| b as char).collect::<String>(),
        3 => String::from_utf8_lossy(body).into_owned(),
        1 | 2 => {
            // UTF-16 with optional BOM (1) or UTF-16BE (2)
            let (is_le, units_bytes) = if encoding == 1 && body.len() >= 2 {
                if body[0] == 0xFF && body[1] == 0xFE {
                    (true, &body[2..])
                } else if body[0] == 0xFE && body[1] == 0xFF {
                    (false, &body[2..])
                } else {
                    (false, body)
                }
            } else {
                (false, body)
            };
            let units: Vec<u16> = units_bytes
                .chunks_exact(2)
                .map(|c| {
                    if is_le {
                        u16::from_le_bytes([c[0], c[1]])
                    } else {
                        u16::from_be_bytes([c[0], c[1]])
                    }
                })
                .collect();
            String::from_utf16_lossy(&units)
        }
        _ => return None,
    };
    let trimmed = decoded.trim_end_matches('\0').to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

/// Converts a 90 kHz MPEG-TS timestamp to [`VlcTick`] (`FROM_SCALE_NZ`).
pub fn mpegts_90khz_to_vlc_tick(ts: u64) -> Option<VlcTick> {
    let scaled = (u128::from(ts) * (CLOCK_FREQ as u128)) / (MPEGTS_CLOCK_HZ as u128);
    VlcTick::try_from(scaled).ok()
}

fn parse_webvtt_timestamp_map(data: &[u8]) -> Option<(VlcTick, VlcTick)> {
    let text = String::from_utf8_lossy(data);
    let start = text.find("X-TIMESTAMP-MAP=")?;
    let rest = &text[start + "X-TIMESTAMP-MAP=".len()..];
    let line = rest.split('\n').next()?;

    let local_pos = line.find("LOCAL:")?;
    let local_str = line.get(local_pos + 6..local_pos + 18)?;
    let local_tick = parse_webvtt_local_time(local_str)?;

    let mpegts_pos = line.find("MPEGTS:")?;
    let mpegts_tail = &line[mpegts_pos + 7..];
    let digits_end = mpegts_tail
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(mpegts_tail.len());
    if digits_end == 0 {
        return None;
    }
    let mpegts_val: u64 = mpegts_tail[..digits_end].parse().ok()?;
    let mpegts_tick = mpegts_90khz_to_vlc_tick(mpegts_val)?;
    Some((mpegts_tick, local_tick))
}

fn parse_webvtt_local_time(s: &str) -> Option<VlcTick> {
    // Expected format: "HH:MM:SS.mmm" (12 ASCII bytes)
    let b = s.as_bytes();
    if !s.is_ascii() || b.len() != 12 || b[2] != b':' || b[5] != b':' || b[8] != b'.' {
        return None;
    }
    let hh: i64 = s[0..2].parse().ok()?;
    let mm: i64 = s[3..5].parse().ok()?;
    let ss: i64 = s[6..8].parse().ok()?;
    let ms: i64 = s[9..12].parse().ok()?;
    if mm >= 60 || ss >= 60 {
        return None;
    }
    let total_secs = hh.checked_mul(3600)?.checked_add(mm * 60)?.checked_add(ss)?;
    Some(vlc_tick_from_sec(total_secs).saturating_add(vlc_tick_from_ms(ms)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_id3v24_tag(frames: &[(VlcFourcc, &[u8])]) -> Vec<u8> {
        let mut body = Vec::new();
        for (tag, payload) in frames {
            body.extend_from_slice(&tag.to_bytes());
            let sz = payload.len() as u32;
            body.push(((sz >> 21) & 0x7F) as u8);
            body.push(((sz >> 14) & 0x7F) as u8);
            body.push(((sz >> 7) & 0x7F) as u8);
            body.push((sz & 0x7F) as u8);
            body.extend_from_slice(&[0, 0]);
            body.extend_from_slice(payload);
        }
        let total = body.len() as u32;
        let mut out = Vec::with_capacity(10 + body.len());
        out.extend_from_slice(b"ID3");
        out.push(4);
        out.push(0);
        out.push(0);
        out.push(((total >> 21) & 0x7F) as u8);
        out.push(((total >> 14) & 0x7F) as u8);
        out.push(((total >> 7) & 0x7F) as u8);
        out.push((total & 0x7F) as u8);
        out.extend_from_slice(&body);
        out
    }

    #[test]
    fn factory_initializes_stream_and_selects_hls_demuxers() {
        let factory = HlsStreamFactory::new();
        assert!(factory
            .create(StreamFormat::new(StreamFormatType::Unsupported), StreamRole::Main)
            .is_none());

        let stream = factory
            .create(StreamFormat::new(StreamFormatType::MPEG2TS), StreamRole::Main)
            .expect("MPEG2TS stream must initialize");
        assert!(stream.is_initialized());

        let ts_demux = stream
            .new_demux(StreamFormat::new(StreamFormatType::MPEG2TS))
            .expect("ts demux");
        assert_eq!(ts_demux.demuxer_name, "ts");
        assert!(!ts_demux.bitstream_switch_compatible);

        let aac_demux = stream
            .new_demux(StreamFormat::new(StreamFormatType::PackedAAC))
            .expect("aac demux");
        assert_eq!(aac_demux.demuxer_name, "aac");

        let vtt_demux = stream
            .new_demux(StreamFormat::new(StreamFormatType::WebVTT))
            .expect("webvtt demux");
        assert_eq!(vtt_demux.demuxer_name, "webvttstream");
        assert!(vtt_demux.restarts_on_each_segment);

        assert!(stream
            .new_demux(StreamFormat::new(StreamFormatType::Unknown))
            .is_none());
    }

    #[test]
    fn tracker_event_updates_continuity_for_webvtt_and_caption_unknown() {
        let factory = HlsStreamFactory::new();
        let format_change = TrackerEvent::new(TrackerEventType::FormatChange);

        let mut vtt = factory
            .create(StreamFormat::new(StreamFormatType::WebVTT), StreamRole::Subtitle)
            .unwrap();
        vtt.tracker_event(&format_change);
        assert!(!vtt.is_contiguous());

        let mut unknown_caption = factory
            .create(StreamFormat::new(StreamFormatType::Unknown), StreamRole::Caption)
            .unwrap();
        unknown_caption.tracker_event(&format_change);
        assert!(!unknown_caption.is_contiguous());

        let mut ts = factory
            .create(StreamFormat::new(StreamFormatType::MPEG2TS), StreamRole::Main)
            .unwrap();
        ts.tracker_event(&format_change);
        assert!(ts.is_contiguous());
    }

    #[test]
    fn check_block_strips_id3_priv_timestamp_and_extracts_title_meta() {
        let mut priv_payload = Vec::with_capacity(HLS_ID3_PRIV_TIMESTAMP_PAYLOAD_LEN);
        priv_payload.extend_from_slice(HLS_ID3_PRIV_TIMESTAMP_OWNER);
        priv_payload.extend_from_slice(&90_000u64.to_be_bytes()); // 1 second in 90 kHz

        let tit2_payload = b"\x03HLS Live Track";
        let mut block_bytes = build_id3v24_tag(&[
            (ID3_FOURCC_PRIV, &priv_payload),
            (VlcFourcc::from_bytes(*b"TIT2"), tit2_payload),
        ]);
        block_bytes.extend_from_slice(&[0x47, 0x40, 0x00, 0x10]);

        let mut stream = HlsStreamFactory::new()
            .create(StreamFormat::new(StreamFormatType::MPEG2TS), StreamRole::Main)
            .unwrap();

        let out = stream
            .check_block(Some(VlcFrame::new(block_bytes)), true)
            .expect("block returned");
        assert_eq!(out.data, vec![0x47, 0x40, 0x00, 0x10]);
        assert_eq!(stream.associated_timestamp_offset(), Some(CLOCK_FREQ));
        assert_eq!(stream.meta().get("title"), Some("HLS Live Track"));
        assert!(!stream.is_meta_updated());
        let updates = stream.drain_pending_meta_updates();
        assert_eq!(updates.len(), 1);
        assert_eq!(updates[0].get("title"), Some("HLS Live Track"));
    }

    #[test]
    fn check_block_parses_webvtt_timestamp_map() {
        let payload = b"WEBVTT\nX-TIMESTAMP-MAP=LOCAL:00:00:10.500,MPEGTS:900000\n\n00:00:00.000 --> 00:00:02.000\nHello\n";
        let mut stream = HlsStreamFactory::new()
            .create(StreamFormat::new(StreamFormatType::WebVTT), StreamRole::Subtitle)
            .unwrap();

        let out = stream
            .check_block(Some(VlcFrame::new(payload.to_vec())), true)
            .expect("webvtt block returned");
        assert_eq!(out.data.len(), payload.len());
        assert_eq!(
            stream.associated_timestamp_mapping(),
            Some((
                VLC_TICK_0 + vlc_tick_from_sec(10),
                VLC_TICK_0 + vlc_tick_from_sec(10) + vlc_tick_from_ms(500),
            ))
        );
    }
}
