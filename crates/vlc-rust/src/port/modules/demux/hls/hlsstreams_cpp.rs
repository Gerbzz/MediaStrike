//! Pure-Rust port of `videolan/vlc` `modules/demux/hls/HLSStreams.cpp`
//! (and its paired declaration `modules/demux/hls/HLSStreams.hpp`).
//!
//! Upstream copyright and license provenance:
//! Copyright (C) 2015 - VideoLAN and VLC authors
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later)
//! or GNU General Public License (GPL-2.0-or-later).

use crate::prelude::*;

/// 45-byte Apple HLS timed-metadata ID3 `PRIV` owner identifier
/// (`"com.apple.streaming.transportStreamTimestamp\0"`).
pub const APPLE_TIMESHIFT_PRIV_OWNER: &[u8; 45] =
    b"com.apple.streaming.transportStreamTimestamp\0";

/// Exact payload length of an Apple HLS transport stream timestamp `PRIV` frame:
/// 45-byte owner string (including NUL terminator) + 8-byte big-endian 90 kHz PTS.
pub const APPLE_PRIV_PAYLOAD_LEN: usize = 53;

/// Convert a 90 kHz MPEG-TS scale delta into VLC ticks (`FROM_SCALE_NZ`).
#[inline]
pub const fn from_scale_nz(x: i64) -> VlcTick {
    let scaled = (x as i128).saturating_mul(100) / 9;
    if scaled > i64::MAX as i128 {
        i64::MAX
    } else if scaled < i64::MIN as i128 {
        i64::MIN
    } else {
        scaled as VlcTick
    }
}

/// Convert a 90 kHz MPEG-TS timestamp into an absolute VLC tick (`FROM_SCALE`).
#[inline]
pub const fn from_scale(x: i64) -> VlcTick {
    VLC_TICK_0.saturating_add(from_scale_nz(x))
}

/// Adaptive stream media container/elementary format (`adaptive::StreamFormat::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamFormat {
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

/// Adaptive stream role (`adaptive::playlist::Role::Value`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Role {
    #[default]
    Main,
    Alternate,
    Supplementary,
    Commentary,
    Dub,
    Caption,
    Subtitle,
}

/// Segment tracker events (`adaptive::TrackerEvent::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TrackerEvent {
    Discontinuity(u64),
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

/// Minimal segment tracker view queried by `HLSStream::tracker_event`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SegmentTrackerState {
    pub stream_role: Role,
}

impl SegmentTrackerState {
    pub const fn new(stream_role: Role) -> Self {
        Self { stream_role }
    }

    pub const fn stream_role(&self) -> Role {
        self.stream_role
    }
}

/// Associated timestamp state set on `FakeESOut` by HLS metadata tags.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AssociatedTimestamp {
    /// Single metadata time offset (or `None` when cleared via negative offset).
    Offset(VlcTick),
    /// WebVTT `X-TIMESTAMP-MAP` mapping between MPEG-TS and muxed local time.
    Mapping { mpegts: VlcTick, muxed: VlcTick },
}

/// Commands scheduled on the fake ES output command queue.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum EsOutCommand {
    /// Scheduled when ID3 metadata updates (`createEsOutMetaCommand(..., -1, p_meta)`).
    Meta { group: i32, meta: VlcMeta },
}

/// Fake ES output state attached to an `HLSStream`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct FakeEsOutState {
    pub associated_timestamp: Option<AssociatedTimestamp>,
    pub commands: Vec<EsOutCommand>,
}

impl FakeEsOutState {
    pub fn set_associated_timestamp(&mut self, offset: VlcTick) {
        if offset >= 0 {
            self.associated_timestamp = Some(AssociatedTimestamp::Offset(offset));
        } else {
            self.associated_timestamp = None;
        }
    }

    pub fn set_associated_timestamp_mapping(&mut self, mpegts: VlcTick, muxed: VlcTick) {
        self.associated_timestamp = Some(AssociatedTimestamp::Mapping { mpegts, muxed });
    }

    pub fn schedule(&mut self, cmd: EsOutCommand) {
        self.commands.push(cmd);
    }
}

/// Demuxer configuration returned by `HLSStream::new_demux`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DemuxerDescriptor {
    pub name: &'static str,
    pub bitstream_switch_compatible: bool,
    pub restarts_on_each_segment: bool,
}

impl DemuxerDescriptor {
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            bitstream_switch_compatible: true,
            restarts_on_each_segment: false,
        }
    }

    pub const fn with_bitstream_switch_compatible(mut self, compatible: bool) -> Self {
        self.bitstream_switch_compatible = compatible;
        self
    }

    pub const fn with_restarts_on_each_segment(mut self, restarts: bool) -> Self {
        self.restarts_on_each_segment = restarts;
        self
    }
}

/// ID3v2 text encoding byte (`ID3Text.h`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum Id3Encoding {
    Iso8859_1 = 0x00,
    Utf16 = 0x01,
    Utf16Be = 0x02,
    Utf8 = 0x03,
}

impl Id3Encoding {
    fn from_byte(b: u8) -> Option<Self> {
        match b {
            0x00 => Some(Self::Iso8859_1),
            0x01 => Some(Self::Utf16),
            0x02 => Some(Self::Utf16Be),
            0x03 => Some(Self::Utf8),
            _ => None,
        }
    }

    const fn terminator_size(self) -> usize {
        match self {
            Self::Utf16 | Self::Utf16Be => 2,
            Self::Iso8859_1 | Self::Utf8 => 1,
        }
    }
}

/// Read a big-endian 32-bit ID3v2 size (syncsafe 28-bit or plain 32-bit).
pub fn id3tag_read_size(buf: &[u8], syncsafe: bool) -> Option<u32> {
    if buf.len() < 4 {
        return None;
    }
    if !syncsafe {
        Some(u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]))
    } else {
        Some(
            ((buf[3] as u32) & 0x7F)
                | (((buf[2] as u32) & 0x7F) << 7)
                | (((buf[1] as u32) & 0x7F) << 14)
                | (((buf[0] as u32) & 0x7F) << 21),
        )
    }
}

/// Check whether `buf` starts with a valid ID3v2 header (`"ID3"`) or footer (`"3DI"`).
pub fn id3tag_is_tag(buf: &[u8], footer: bool) -> bool {
    if buf.len() < 10 {
        return false;
    }
    let magic = if footer { b"3DI" } else { b"ID3" };
    if &buf[..3] != magic {
        return false;
    }
    if buf[3] == 0xFF || buf[4] == 0xFF {
        return false;
    }
    let raw_size = u32::from_be_bytes([buf[6], buf[7], buf[8], buf[9]]);
    (raw_size & 0x8080_8080) == 0
}

/// Parse one ID3v2 tag starting at `buf[0]`, invoking `callback` per non-empty frame.
/// Returns the total consumed byte count (including header, body, and optional 10-byte footer),
/// or `0` if `buf` does not contain a complete valid ID3v2 tag.
pub fn id3tag_parse<F>(buf: &[u8], mut callback: F) -> usize
where
    F: FnMut(VlcFourcc, &[u8]) -> VlcResult<()>,
{
    if !id3tag_is_tag(buf, false) {
        return 0;
    }
    let Some(id3_size) = id3tag_read_size(&buf[6..10], true).map(|s| s as usize) else {
        return 0;
    };
    if id3_size > buf.len() - 10 {
        return 0;
    }

    let mut total_size = match id3_size.checked_add(10) {
        Some(n) => n,
        None => return 0,
    };

    if buf.len() > total_size && id3tag_is_tag(&buf[total_size..], true) {
        total_size = match total_size.checked_add(10) {
            Some(n) => n,
            None => return 0,
        };
    }

    let major = buf[3];
    let flags = buf[5];
    let mut frames = &buf[10..10 + id3_size];

    if (major == 3 || major == 4) && (flags & 0x40) != 0 {
        if frames.len() < 6 {
            return 0;
        }
        let Some(mut ext_hdr) = id3tag_read_size(&frames[..4], true).map(|s| s as usize) else {
            return 0;
        };
        if major == 3 {
            if ext_hdr != 6 && ext_hdr != 10 {
                return 0;
            }
            ext_hdr += 4;
        }
        if frames.len() < ext_hdr {
            return 0;
        }
        frames = &frames[ext_hdr..];
    }

    while frames.len() > 10 {
        let tag_fourcc = VlcFourcc::from_bytes([frames[0], frames[1], frames[2], frames[3]]);
        let Some(frame_size) = id3tag_read_size(&frames[4..8], major != 3).map(|s| s as usize) else {
            break;
        };
        if frame_size > frames.len() - 10 {
            break;
        }
        if frame_size != 0 && callback(tag_fourcc, &frames[10..10 + frame_size]).is_err() {
            break;
        }
        frames = &frames[10 + frame_size..];
    }

    total_size
}

fn id3_text_length(buf: &[u8], encoding: Id3Encoding) -> Option<usize> {
    if encoding.terminator_size() == 2 {
        let mut i = 0;
        while i + 1 < buf.len() {
            if buf[i] == 0 && buf[i + 1] == 0 {
                return Some(i);
            }
            i += 2;
        }
        None
    } else {
        buf.iter().position(|&b| b == 0)
    }
}

fn decode_utf16_slice(bytes: &[u8], big_endian: bool) -> Option<String> {
    let pair_count = bytes.len() / 2;
    let mut units = Vec::with_capacity(pair_count);
    for chunk in bytes.chunks_exact(2) {
        let u = if big_endian {
            u16::from_be_bytes([chunk[0], chunk[1]])
        } else {
            u16::from_le_bytes([chunk[0], chunk[1]])
        };
        if u == 0 {
            break;
        }
        units.push(u);
    }
    String::from_utf16(&units).ok()
}

fn id3_text_conv(buf: &[u8], encoding: Id3Encoding) -> Option<String> {
    if buf.is_empty() {
        return None;
    }
    match encoding {
        Id3Encoding::Iso8859_1 => {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            Some(buf[..end].iter().map(|&b| b as char).collect())
        }
        Id3Encoding::Utf16 => {
            if buf.len() < 2 {
                return None;
            }
            if buf[0] == 0xFE && buf[1] == 0xFF {
                decode_utf16_slice(&buf[2..], true)
            } else if buf[0] == 0xFF && buf[1] == 0xFE {
                decode_utf16_slice(&buf[2..], false)
            } else {
                decode_utf16_slice(buf, false)
            }
        }
        Id3Encoding::Utf16Be => decode_utf16_slice(buf, true),
        Id3Encoding::Utf8 => {
            let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            String::from_utf8(buf[..end].to_vec()).ok()
        }
    }
}

fn id3_text_convert(buf: &[u8]) -> Option<String> {
    if buf.is_empty() {
        return None;
    }
    let encoding = Id3Encoding::from_byte(buf[0])?;
    id3_text_conv(&buf[1..], encoding)
}

const ID3_TAG_TO_METAKEY: [([u8; 4], &str); 11] = [
    (*b"TALB", "album"),
    (*b"TCMP", "compilation"),
    (*b"TDRC", "date"),
    (*b"TENC", "Encoder"),
    (*b"TIT2", "title"),
    (*b"TOPE", "Original Artist"),
    (*b"TORY", "Original Release Year"),
    (*b"TPE1", "artist"),
    (*b"TPE2", "album_artist"),
    (*b"TRSN", "publisher"),
    (*b"TRSO", "Radio Station Owner"),
];

fn id3_text_tag_handler(
    buf: &[u8],
    meta_key: &str,
    meta: &mut VlcMeta,
    updated: &mut bool,
) -> bool {
    let Some(text) = id3_text_convert(buf) else {
        return false;
    };
    if !text.is_empty() && meta.get(meta_key) != Some(text.as_str()) {
        meta.set(meta_key, text);
        *updated = true;
    }
    true
}

fn id3_link_frame_tag_handler(
    buf: &[u8],
    meta: &mut VlcMeta,
    updated: &mut bool,
) -> bool {
    if buf.len() <= 13 {
        return false;
    }
    let rest = &buf[1..];
    let desc_len = rest.iter().position(|&b| b == 0).unwrap_or(rest.len());
    if desc_len < rest.len().saturating_sub(1)
        && desc_len > 11
        && rest.starts_with(b"artworkURL_")
    {
        let url_bytes = &rest[desc_len + 1..];
        let url_end = url_bytes.iter().position(|&b| b == 0).unwrap_or(url_bytes.len());
        if let Ok(url) = std::str::from_utf8(&url_bytes[..url_end]) {
            if meta.get("artwork_url") != Some(url) {
                meta.set("artwork_url", url);
                *updated = true;
            }
        }
    }
    true
}

/// Handle a non-`PRIV` ID3v2 frame and update `meta` (`ID3HandleTag`).
pub fn id3_handle_tag(
    payload: &[u8],
    tag: VlcFourcc,
    meta: &mut VlcMeta,
    updated: &mut bool,
) -> bool {
    let bytes = tag.to_bytes();
    if bytes == *b"WXXX" {
        return id3_link_frame_tag_handler(payload, meta, updated);
    }
    if bytes == *b"TXXX" {
        if let Some(key) = id3_text_convert(payload) {
            if let Some(encoding) = payload.first().copied().and_then(Id3Encoding::from_byte) {
                if let Some(key_len) = id3_text_length(&payload[1..], encoding) {
                    let val_offset = 1 + key_len + encoding.terminator_size();
                    if val_offset < payload.len()
                        && key
                            .as_bytes()
                            .get(..11)
                            .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"REPLAYGAIN_"))
                    {
                        if let Some(val) = id3_text_conv(&payload[val_offset..], encoding) {
                            meta.set(key, val);
                        }
                    }
                }
            }
            return !meta.fields.is_empty();
        }
        return false;
    }
    if bytes[0] == b'T' {
        for (fourcc_bytes, meta_key) in ID3_TAG_TO_METAKEY {
            if bytes == fourcc_bytes {
                return id3_text_tag_handler(payload, meta_key, meta, updated);
            }
        }
    }
    false
}

/// Parse a WebVTT `X-TIMESTAMP-MAP` `LOCAL:HH:MM:SS.mmm` value into `VlcTick`.
fn parse_webvtt_local_time(s: &str) -> Option<VlcTick> {
    if !s.is_ascii() {
        return None;
    }
    let bytes = s.as_bytes();
    if bytes.len() < 12 || bytes[2] != b':' || bytes[5] != b':' || bytes[8] != b'.' {
        return None;
    }
    let hh: i64 = s[0..2].parse().ok()?;
    let mm: i64 = s[3..5].parse().ok()?;
    let ss: i64 = s[6..8].parse().ok()?;
    let frac_str = &s[9..];
    if frac_str.is_empty() || !frac_str.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let frac_val: i64 = frac_str.parse().ok()?;
    let mut frac_den: i64 = 1;
    for _ in 0..frac_str.len() {
        frac_den = frac_den.saturating_mul(10);
    }
    let base_ticks = vlc_tick_from_sec(hh * 3600 + mm * 60 + ss);
    let frac_ticks = (frac_val as i128 * CLOCK_FREQ as i128 / frac_den as i128) as VlcTick;
    Some(base_ticks.saturating_add(frac_ticks))
}

/// Parse an unsigned decimal integer prefix (matching VLC's `Integer<uint64_t>`).
fn parse_u64_prefix(s: &str) -> u64 {
    let digits_len = s
        .bytes()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if digits_len == 0 {
        0
    } else {
        s[..digits_len].parse::<u64>().unwrap_or(0)
    }
}

/// HLS adaptive stream (`hls::HLSStream`), extending `AbstractStream` behavior.
#[derive(Debug, Clone)]
pub struct HLSStream {
    pub format: StreamFormat,
    pub contiguous: bool,
    pub meta: VlcMeta,
    pub meta_updated: bool,
    pub fake_es_out: FakeEsOutState,
}

impl HLSStream {
    /// Construct a new `HLSStream` (`HLSStream::HLSStream`).
    pub fn new() -> Self {
        Self {
            format: StreamFormat::Unsupported,
            contiguous: true,
            meta: VlcMeta::new(),
            meta_updated: false,
            fake_es_out: FakeEsOutState::default(),
        }
    }

    /// Initialize stream format and contiguity for a segment tracker.
    pub fn init(&mut self, format: StreamFormat, tracker: &SegmentTrackerState) -> bool {
        self.format = format;
        self.tracker_event(TrackerEvent::FormatChange, tracker);
        true
    }

    /// Set or clear the associated metadata time offset (`HLSStream::setMetadataTimeOffset`).
    pub fn set_metadata_time_offset(&mut self, offset: VlcTick) {
        self.fake_es_out.set_associated_timestamp(offset);
    }

    /// Set the MPEG-TS <-> muxed local timestamp mapping (`HLSStream::setMetadataTimeMapping`).
    pub fn set_metadata_time_mapping(&mut self, mpegts: VlcTick, muxed: VlcTick) {
        self.fake_es_out
            .set_associated_timestamp_mapping(mpegts, muxed);
    }

    /// Handle segment tracker notifications (`HLSStream::trackerEvent`).
    pub fn tracker_event(&mut self, event: TrackerEvent, tracker: &SegmentTrackerState) {
        if event == TrackerEvent::FormatChange {
            if self.format == StreamFormat::WebVTT {
                self.contiguous = false;
            } else if self.format == StreamFormat::Unknown {
                let role = tracker.stream_role();
                self.contiguous = !(role == Role::Caption || role == Role::Subtitle);
            } else {
                self.contiguous = true;
            }
        }
    }

    /// Parse an ID3v2 `PRIV` frame payload (`HLSStream::ParseID3PrivTag`).
    pub fn parse_id3_priv_tag(&mut self, payload: &[u8]) -> VlcResult<()> {
        if payload.len() == APPLE_PRIV_PAYLOAD_LEN
            && &payload[..45] == APPLE_TIMESHIFT_PRIV_OWNER
        {
            let pts_90khz = u64::from_be_bytes([
                payload[45],
                payload[46],
                payload[47],
                payload[48],
                payload[49],
                payload[50],
                payload[51],
                payload[52],
            ]);
            self.set_metadata_time_offset(from_scale_nz(pts_90khz as i64));
        }
        Ok(())
    }

    /// Dispatch a single parsed ID3v2 frame (`HLSStream::ParseID3Tag`).
    pub fn parse_id3_tag(&mut self, tag: VlcFourcc, payload: &[u8]) -> VlcResult<()> {
        if tag == VlcFourcc::from_bytes(*b"PRIV") {
            let _ = self.parse_id3_priv_tag(payload);
        } else {
            let _ = id3_handle_tag(payload, tag, &mut self.meta, &mut self.meta_updated);
        }
        Ok(())
    }

    /// Inspect and strip leading ID3v2 tags or parse WebVTT `X-TIMESTAMP-MAP` headers
    /// on the first block of a segment (`HLSStream::checkBlock`).
    pub fn check_block(&mut self, block: Option<&mut VlcFrame>, is_first: bool) {
        if let Some(frame) = block {
            if is_first {
                while id3tag_is_tag(&frame.data, false) {
                    let parsed_size = id3tag_parse(&frame.data, |tag, payload| {
                        self.parse_id3_tag(tag, payload)
                    });
                    if parsed_size >= frame.data.len() || parsed_size == 0 {
                        break;
                    }
                    // Skip ID3 prefix before forwarding payload to the demuxer.
                    frame.data.drain(..parsed_size);
                }
            }

            if is_first && self.format == StreamFormat::WebVTT && frame.data.len() > 7 {
                // "WEBVTT\n"
                // "X-TIMESTAMP-MAP=LOCAL:00:00:00.000,MPEGTS:2147483647\n"
                let tail = &frame.data[7..];
                const NEEDLE: &[u8] = b"X-TIMESTAMP-MAP=";
                if let Some(start) = tail.windows(NEEDLE.len()).position(|w| w == NEEDLE) {
                    let map_start = &tail[start + NEEDLE.len()..];
                    if let Some(eol) = map_start.iter().position(|&b| b == b'\n') {
                        if let Ok(line) = std::str::from_utf8(&map_start[..eol]) {
                            let mut local: Option<VlcTick> = None;
                            let mut mpegts: Option<u64> = None;

                            if let Some(pos) = line.find("LOCAL:") {
                                if let Some(candidate) = line.get(pos + 6..pos + 18) {
                                    if let Some(parsed) = parse_webvtt_local_time(candidate) {
                                        local = Some(parsed);
                                    }
                                }
                            }

                            if let Some(pos) = line.find("MPEGTS:") {
                                if line.len() - pos > 7 {
                                    mpegts = Some(parse_u64_prefix(&line[pos + 7..]));
                                }
                            }

                            if let (Some(ts), Some(loc)) = (mpegts, local) {
                                self.set_metadata_time_mapping(
                                    VLC_TICK_0.saturating_add(from_scale_nz(ts as i64)),
                                    VLC_TICK_0.saturating_add(loc),
                                );
                            }
                        }
                    }
                }
            }
        }

        if self.meta_updated {
            self.meta_updated = false;
            self.fake_es_out.schedule(EsOutCommand::Meta {
                group: -1,
                meta: self.meta.clone(),
            });
        }
    }

    /// Create the demuxer descriptor matching `format` (`HLSStream::newDemux`).
    pub fn new_demux(&self, format: StreamFormat) -> Option<DemuxerDescriptor> {
        match format {
            StreamFormat::PackedAAC => Some(DemuxerDescriptor::new("aac")),
            StreamFormat::PackedMP3 | StreamFormat::PackedAC3 => {
                Some(DemuxerDescriptor::new("es"))
            }
            StreamFormat::MPEG2TS => {
                Some(DemuxerDescriptor::new("ts").with_bitstream_switch_compatible(false))
            }
            StreamFormat::MP4 => Some(DemuxerDescriptor::new("mp4")),
            StreamFormat::Ogg => Some(DemuxerDescriptor::new("ogg")),
            StreamFormat::WebVTT => {
                Some(DemuxerDescriptor::new("webvttstream").with_restarts_on_each_segment(true))
            }
            StreamFormat::Unknown
            | StreamFormat::Unsupported
            | StreamFormat::WebM
            | StreamFormat::TTML => None,
        }
    }
}

impl Default for HLSStream {
    fn default() -> Self {
        Self::new()
    }
}

/// Factory creating initialized `HLSStream` instances (`hls::HLSStreamFactory`).
#[derive(Debug, Copy, Clone, Default)]
pub struct HLSStreamFactory;

impl HLSStreamFactory {
    pub fn create(format: StreamFormat, tracker: &SegmentTrackerState) -> Option<HLSStream> {
        let mut stream = HLSStream::new();
        if !stream.init(format, tracker) {
            return None;
        }
        Some(stream)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_syncsafe(val: u32) -> [u8; 4] {
        [
            ((val >> 21) & 0x7F) as u8,
            ((val >> 14) & 0x7F) as u8,
            ((val >> 7) & 0x7F) as u8,
            (val & 0x7F) as u8,
        ]
    }

    #[test]
    fn tracker_event_updates_contiguity_by_format_and_role() {
        let mut stream = HLSStream::new();

        stream.format = StreamFormat::WebVTT;
        stream.tracker_event(TrackerEvent::FormatChange, &SegmentTrackerState::new(Role::Main));
        assert!(!stream.contiguous);

        stream.format = StreamFormat::Unknown;
        stream.tracker_event(
            TrackerEvent::FormatChange,
            &SegmentTrackerState::new(Role::Caption),
        );
        assert!(!stream.contiguous);

        stream.tracker_event(
            TrackerEvent::FormatChange,
            &SegmentTrackerState::new(Role::Subtitle),
        );
        assert!(!stream.contiguous);

        stream.tracker_event(TrackerEvent::FormatChange, &SegmentTrackerState::new(Role::Main));
        assert!(stream.contiguous);

        stream.format = StreamFormat::MPEG2TS;
        stream.tracker_event(
            TrackerEvent::FormatChange,
            &SegmentTrackerState::new(Role::Subtitle),
        );
        assert!(stream.contiguous);
    }

    #[test]
    fn check_block_parses_apple_id3_priv_and_title_and_strips_tag() {
        let mut stream = HLSStreamFactory::create(
            StreamFormat::PackedAAC,
            &SegmentTrackerState::new(Role::Main),
        )
        .expect("factory creates stream");

        // Frame 1: PRIV with Apple 90kHz timestamp = 900_000 (10 seconds)
        let mut priv_frame = Vec::new();
        priv_frame.extend_from_slice(b"PRIV");
        priv_frame.extend_from_slice(&encode_syncsafe(APPLE_PRIV_PAYLOAD_LEN as u32));
        priv_frame.extend_from_slice(&[0x00, 0x00]);
        priv_frame.extend_from_slice(APPLE_TIMESHIFT_PRIV_OWNER);
        priv_frame.extend_from_slice(&900_000u64.to_be_bytes());

        // Frame 2: TIT2 UTF-8 "Live Segment"
        let title_payload = b"\x03Live Segment";
        let mut tit2_frame = Vec::new();
        tit2_frame.extend_from_slice(b"TIT2");
        tit2_frame.extend_from_slice(&encode_syncsafe(title_payload.len() as u32));
        tit2_frame.extend_from_slice(&[0x00, 0x00]);
        tit2_frame.extend_from_slice(title_payload);

        let body_len = priv_frame.len() + tit2_frame.len();
        let mut payload = Vec::new();
        payload.extend_from_slice(b"ID3\x04\x00\x00");
        payload.extend_from_slice(&encode_syncsafe(body_len as u32));
        payload.extend_from_slice(&priv_frame);
        payload.extend_from_slice(&tit2_frame);
        payload.extend_from_slice(&[0xFF, 0xF1, 0x50, 0x80]); // ADTS audio stub

        let mut frame = VlcFrame::new(payload);
        stream.check_block(Some(&mut frame), true);

        assert_eq!(frame.data, vec![0xFF, 0xF1, 0x50, 0x80]);
        assert_eq!(
            stream.fake_es_out.associated_timestamp,
            Some(AssociatedTimestamp::Offset(10 * CLOCK_FREQ))
        );
        assert_eq!(stream.meta.get("title"), Some("Live Segment"));
        assert!(!stream.meta_updated);
        assert_eq!(stream.fake_es_out.commands.len(), 1);
    }

    #[test]
    fn check_block_parses_webvtt_timestamp_map() {
        let mut stream = HLSStreamFactory::create(
            StreamFormat::WebVTT,
            &SegmentTrackerState::new(Role::Subtitle),
        )
        .expect("factory creates stream");

        let vtt = b"WEBVTT\nX-TIMESTAMP-MAP=LOCAL:00:00:05.250,MPEGTS:900000\n\n00:00:05.250 --> 00:00:07.000\nHello\n";
        let mut frame = VlcFrame::new(vtt.to_vec());
        stream.check_block(Some(&mut frame), true);

        assert_eq!(
            stream.fake_es_out.associated_timestamp,
            Some(AssociatedTimestamp::Mapping {
                mpegts: VLC_TICK_0 + 10 * CLOCK_FREQ,
                muxed: VLC_TICK_0 + 5_250_000,
            })
        );
    }

    #[test]
    fn new_demux_maps_hls_formats_faithfully() {
        let stream = HLSStream::new();

        let aac = stream.new_demux(StreamFormat::PackedAAC).unwrap();
        assert_eq!(aac.name, "aac");
        assert!(aac.bitstream_switch_compatible);

        let mp3 = stream.new_demux(StreamFormat::PackedMP3).unwrap();
        let ac3 = stream.new_demux(StreamFormat::PackedAC3).unwrap();
        assert_eq!(mp3.name, "es");
        assert_eq!(ac3.name, "es");

        let ts = stream.new_demux(StreamFormat::MPEG2TS).unwrap();
        assert_eq!(ts.name, "ts");
        assert!(!ts.bitstream_switch_compatible);

        let vtt = stream.new_demux(StreamFormat::WebVTT).unwrap();
        assert_eq!(vtt.name, "webvttstream");
        assert!(vtt.restarts_on_each_segment);

        assert_eq!(stream.new_demux(StreamFormat::Ogg).unwrap().name, "ogg");
        assert_eq!(stream.new_demux(StreamFormat::MP4).unwrap().name, "mp4");
        assert!(stream.new_demux(StreamFormat::Unknown).is_none());
        assert!(stream.new_demux(StreamFormat::Unsupported).is_none());
    }
}
