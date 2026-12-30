//! Pure-Rust port of `videolan/vlc` `modules/demux/g64rtp.c` — Genetec G64 raw RTP demuxer.
//!
//! Upstream provenance: `modules/demux/g64rtp.c` (Copyright (C) 2023 VideoLabs, VLC authors and VideoLAN).
//! Licensed under LGPL-2.1-or-later, matching upstream VLC module licensing.

use std::io::{Cursor, Read, Seek, SeekFrom};

use crate::prelude::*;

/// Genetec G64 magic prefix in the file header.
pub const G64_MAGIC: &[u8; 7] = b"Genetec";

/// Minimum bytes needed when peeking the G64 file header (signature + version byte at index 26).
pub const G64_FILE_HEADER_PEEK_BYTES: usize = 27;

/// Offset in bytes where the file header's metadata entries begin (`30 + 60`).
pub const G64_HEADER_META_OFFSET: u64 = 90;

/// Size in bytes of each G64 dump unit wrapper header.
pub const G64_WRAP_HEADER_BYTES: usize = 25;

/// Wrapper unit flag: frame is marked hidden.
pub const G64_FLAG_HIDDEN: u8 = 0x01;

/// Wrapper unit flag: frame is a random-access / keyframe point.
pub const G64_FLAG_RANDOM_ACCESS: u8 = 0x04;

/// Sentinel timestamp value (`0xFFFF_FFFF_FFFF_FFFF`) indicating an invalid / metadata timestamp.
pub const G64_TIMESTAMP_INVALID: u64 = u64::MAX;

/// G64-to-Unix epoch offset in whole seconds (`0x2B61082F0` = `11_644_470_000`, matching upstream `g64rtp.c`).
pub const G64_EPOCH_OFFSET_SECS: u64 = 0x2B61082F0;

/// Number of 100-nanosecond intervals per second in G64 timestamps.
pub const G64_TICKS_PER_SEC: u64 = 10_000_000;

/// Standard VLC FourCC for H.264 / AVC (`VLC_CODEC_H264`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");

/// Standard VLC FourCC for HEVC / H.265 (`VLC_CODEC_HEVC`).
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");

/// Standard VLC FourCC for G.711 mu-law audio (`VLC_CODEC_MULAW`).
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");

/// VLC metadata key corresponding to `vlc_meta_Title`.
pub const VLC_META_TITLE_KEY: &str = "Title";

/// Default RTP clock rate used by G64 RTP payload instantiation.
pub const G64_RTP_CLOCK_RATE: u32 = 90_000;

/// Default RTP payload type number used by G64 RTP payload instantiation.
pub const G64_RTP_PAYLOAD_NUMBER: u8 = 96;

/// Index entry mapping a presentation timestamp to a byte offset in the G64 stream.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct IndexEntry {
    pub time: VlcTick,
    pub offset: u64,
}

/// Kind of unit inside a G64 dump stream.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum UnitType {
    Rtp,
    FrameMeta,
}

/// Parsed 25-byte G64 dump unit wrapper header (`dump_unit_wrapper_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DumpUnitWrapper {
    pub unit_type: UnitType,
    pub pts: VlcTick,
    pub flags: u8,
    pub size: u32,
}

/// Per-packet RTP metadata passed to the payload decoder (`struct vlc_rtp_pktinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RtpPktInfo {
    pub m: bool,
}

/// Elementary stream format descriptor produced by `Open` (`es_format_t` subset).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct G64EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub packetized: bool,
    pub audio_channels: u32,
    pub audio_rate: u32,
}

impl G64EsFormat {
    /// Initializes an elementary stream format descriptor (`es_format_Init` equivalent).
    pub const fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            packetized: false,
            audio_channels: 0,
            audio_rate: 0,
        }
    }
}

/// Synthetic SDP payload description constructed during RTP payload initialization (`vlc_sdp_pt`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct G64SdpPt {
    pub name: String,
    pub clock_rate: u32,
    pub channel_count: u32,
    pub parameters: Option<String>,
}

/// Static RTP payload configuration matching `payloads[]` in `g64_rtp_pt_init`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct G64RtpPayloadDesc {
    pub fcc: VlcFourcc,
    pub mime: &'static str,
    pub parameters: Option<&'static str>,
}

/// Supported G64 RTP payload descriptors.
pub const G64_RTP_PAYLOADS: [G64RtpPayloadDesc; 3] = [
    G64RtpPayloadDesc {
        fcc: VLC_CODEC_H264,
        mime: "video/H264",
        parameters: Some("packetization-mode=1;"),
    },
    G64RtpPayloadDesc {
        fcc: VLC_CODEC_HEVC,
        mime: "video/H265",
        parameters: None,
    },
    G64RtpPayloadDesc {
        fcc: VLC_CODEC_MULAW,
        mime: "audio/PCMU",
        parameters: None,
    },
];

/// Instantiated RTP payload type configuration (`struct vlc_rtp_pt` metadata).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct G64RtpPtConfig {
    pub fcc: VlcFourcc,
    pub mime: &'static str,
    pub sdp: G64SdpPt,
    pub frequency: u32,
    pub channel_count: u32,
    pub number: u8,
}

/// Demuxer step status matching `VLC_DEMUXER_SUCCESS` / `VLC_DEMUXER_EOF`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eof,
}

/// Control query dispatched to `G64Demuxer::control` (`enum demux_query_e` subset).
#[derive(Debug, PartialEq)]
pub enum DemuxControlQuery<'a> {
    GetLength,
    GetNormalTime,
    GetTime,
    SetTime { ts: VlcTick, precise: bool },
    GetPosition,
    SetPosition { pos: f64, precise: bool },
    GetMeta(&'a mut VlcMeta),
    CanSeek,
    CanFastSeek,
}

/// Control reply returned by `G64Demuxer::control`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlReply {
    Length(VlcTick),
    NormalTime(VlcTick),
    Time(VlcTick),
    Position(f64),
    Bool(bool),
    Ok,
}

/// Stream abstraction mirroring the `stream_t` operations used by `g64rtp.c`.
pub trait G64Stream {
    /// Reads exactly `buf.len()` bytes, returning `Err` on EOF or I/O failure.
    fn read_exact(&mut self, buf: &mut [u8]) -> VlcResult<()>;

    /// Skips `len` bytes forward, returning `Err` on EOF or I/O failure.
    fn skip(&mut self, len: usize) -> VlcResult<()>;

    /// Peeks `len` bytes without advancing the stream position.
    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>>;

    /// Returns the current byte offset in the stream (`vlc_stream_Tell`).
    fn tell(&mut self) -> VlcResult<u64>;

    /// Seeks to an absolute byte offset (`vlc_stream_Seek`).
    fn seek(&mut self, offset: u64) -> VlcResult<()>;

    /// Returns the total stream size in bytes (`vlc_stream_GetSize`).
    fn size(&mut self) -> VlcResult<u64>;

    /// Returns whether the stream supports seeking (`vlc_stream_CanSeek`).
    fn can_seek(&self) -> bool;

    /// Returns whether the stream supports fast seeking (`vlc_stream_CanFastSeek`).
    fn can_fast_seek(&self) -> bool;
}

/// Adapter wrapping any `Read + Seek` into a `G64Stream`.
#[derive(Debug)]
pub struct SeekableStream<R> {
    inner: R,
    seekable: bool,
    fast_seekable: bool,
}

impl<R: Read + Seek> SeekableStream<R> {
    /// Creates a fast-seekable `G64Stream` from a `Read + Seek` source.
    pub fn new(inner: R) -> Self {
        Self {
            inner,
            seekable: true,
            fast_seekable: true,
        }
    }

    /// Creates a `G64Stream` with explicit seek capability flags.
    pub fn with_capabilities(inner: R, seekable: bool, fast_seekable: bool) -> Self {
        Self {
            inner,
            seekable,
            fast_seekable,
        }
    }

    /// Consumes the adapter and returns the underlying reader.
    pub fn into_inner(self) -> R {
        self.inner
    }
}

impl<T: AsRef<[u8]>> SeekableStream<Cursor<T>> {
    /// Creates a fast-seekable in-memory `G64Stream` from a byte slice or `Vec<u8>`.
    pub fn from_bytes(bytes: T) -> Self {
        Self::new(Cursor::new(bytes))
    }
}

impl<R: Read + Seek> G64Stream for SeekableStream<R> {
    fn read_exact(&mut self, buf: &mut [u8]) -> VlcResult<()> {
        self.inner
            .read_exact(buf)
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn skip(&mut self, len: usize) -> VlcResult<()> {
        let mut remaining = len;
        let mut scratch = [0u8; 256];
        while remaining > 0 {
            let chunk = remaining.min(scratch.len());
            self.read_exact(&mut scratch[..chunk])?;
            remaining -= chunk;
        }
        Ok(())
    }

    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let pos = self.tell()?;
        let mut buf = vec![0u8; len];
        let res = self.read_exact(&mut buf);
        let _ = self.seek(pos);
        res?;
        Ok(buf)
    }

    fn tell(&mut self) -> VlcResult<u64> {
        self.inner
            .stream_position()
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        self.inner
            .seek(SeekFrom::Start(offset))
            .map(|_| ())
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn size(&mut self) -> VlcResult<u64> {
        let pos = self.tell()?;
        let end = self
            .inner
            .seek(SeekFrom::End(0))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        self.seek(pos)?;
        Ok(end)
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn can_fast_seek(&self) -> bool {
        self.fast_seekable
    }
}

/// Output sink receiving elementary stream declarations, PCR updates, and stripped RTP payloads.
pub trait G64Output {
    /// Registers the active elementary stream (`es_out_Add`).
    fn add_es(&mut self, fmt: &G64EsFormat) -> VlcResult<()>;

    /// Removes the registered elementary stream (`es_out_Del`).
    fn del_es(&mut self);

    /// Reports PCR progress (`es_out_SetPCR`).
    fn set_pcr(&mut self, pcr: VlcTick);

    /// Hints the next display time after a precise seek (`es_out_SetNextDisplayTime`).
    fn set_next_display_time(&mut self, ts: VlcTick) -> bool;

    /// Receives a decoded RTP payload slice (`vlc_rtp_pt_decode` -> `es_out_Send`).
    fn send_rtp_payload(&mut self, payload: &[u8], pkt_info: &RtpPktInfo, pts: VlcTick);

    /// Resets/reinitializes payload parser state across seeks (`g64_rtp_pt_clear` + `begin`).
    fn reset_rtp_parser(&mut self, _pt: &G64RtpPtConfig) -> VlcResult<()> {
        Ok(())
    }
}

/// A demuxed RTP payload packet captured by [`CollectingOutput`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DemuxedRtpPacket {
    pub payload: Vec<u8>,
    pub pkt_info: RtpPktInfo,
    pub pts: VlcTick,
}

/// Convenience [`G64Output`] implementation that records emitted formats, PCRs, and RTP payloads.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct CollectingOutput {
    pub es_format: Option<G64EsFormat>,
    pub pcrs: Vec<VlcTick>,
    pub next_display_times: Vec<VlcTick>,
    pub packets: Vec<DemuxedRtpPacket>,
    pub parser_resets: usize,
    pub deleted: bool,
}

impl G64Output for CollectingOutput {
    fn add_es(&mut self, fmt: &G64EsFormat) -> VlcResult<()> {
        self.es_format = Some(*fmt);
        self.deleted = false;
        Ok(())
    }

    fn del_es(&mut self) {
        self.deleted = true;
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn set_next_display_time(&mut self, ts: VlcTick) -> bool {
        self.next_display_times.push(ts);
        true
    }

    fn send_rtp_payload(&mut self, payload: &[u8], pkt_info: &RtpPktInfo, pts: VlcTick) {
        self.packets.push(DemuxedRtpPacket {
            payload: payload.to_vec(),
            pkt_info: *pkt_info,
            pts,
        });
    }

    fn reset_rtp_parser(&mut self, _pt: &G64RtpPtConfig) -> VlcResult<()> {
        self.parser_resets += 1;
        Ok(())
    }
}

/// Converts a raw 64-bit G64 timestamp (100-ns ticks since Windows FILETIME epoch) to `VlcTick`.
///
/// Mirrors `make_vlc_timestamp` in `modules/demux/g64rtp.c`.
pub const fn make_vlc_timestamp(ts: u64) -> VlcTick {
    if ts == G64_TIMESTAMP_INVALID {
        return VLC_TICK_INVALID;
    }
    let subsec = ts % G64_TICKS_PER_SEC;
    let secs = (ts / G64_TICKS_PER_SEC).wrapping_sub(G64_EPOCH_OFFSET_SECS);
    let unix_100ns = subsec.wrapping_add(secs.wrapping_mul(G64_TICKS_PER_SEC));
    VLC_TICK_0.wrapping_add((unix_100ns / 10) as VlcTick)
}

/// Parses a 25-byte G64 dump unit wrapper header (`parse_wrapper_header`).
pub fn parse_wrapper_header(p: &[u8; G64_WRAP_HEADER_BYTES]) -> VlcResult<DumpUnitWrapper> {
    if p[G64_WRAP_HEADER_BYTES - 1] == 0x30 && p[13] == 0x80 {
        let raw_ts = u64::from_le_bytes([p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7]]);
        let flags = p[8];
        let size = u32::from_le_bytes([p[9], p[10], p[11], p[12]]);
        Ok(DumpUnitWrapper {
            unit_type: UnitType::Rtp,
            pts: make_vlc_timestamp(raw_ts),
            flags,
            size,
        })
    } else {
        Err(VlcError::Generic("invalid G64 wrapper header".into()))
    }
}

/// Parses an IFrame index payload block (`parse_iframeindex_payload`).
pub fn parse_iframeindex_payload<S: G64Stream + ?Sized>(
    stream: &mut S,
    mut payload_size: u32,
    index: Option<&mut Vec<IndexEntry>>,
) -> VlcResult<()> {
    let mut index = index;
    if let Some(ref mut vec) = index {
        vec.reserve((payload_size / 18) as usize);
    }

    while payload_size > 18 {
        let mut unit_header = [0u8; 18];
        stream.read_exact(&mut unit_header)?;

        let raw_ts = u64::from_le_bytes([
            unit_header[0],
            unit_header[1],
            unit_header[2],
            unit_header[3],
            unit_header[4],
            unit_header[5],
            unit_header[6],
            unit_header[7],
        ]);
        let offset = u64::from_le_bytes([
            unit_header[8],
            unit_header[9],
            unit_header[10],
            unit_header[11],
            unit_header[12],
            unit_header[13],
            unit_header[14],
            unit_header[15],
        ]);

        if let Some(ref mut vec) = index {
            vec.push(IndexEntry {
                time: make_vlc_timestamp(raw_ts),
                offset,
            });
        }

        payload_size -= 18;
    }

    if payload_size == 2 {
        stream.skip(2)?;
        Ok(())
    } else {
        Err(VlcError::Generic(format!(
            "unexpected G64 iframe index remainder: {payload_size}"
        )))
    }
}

/// Parses a single metadata entry (16-byte UUID + 4-byte UTF-16LE character count + UTF-16LE text).
pub fn parse_metadata<S: G64Stream + ?Sized>(
    stream: &mut S,
    read_text: bool,
) -> VlcResult<Option<String>> {
    let mut header = [0u8; 20];
    stream.read_exact(&mut header)?;

    let char_count = u32::from_le_bytes([header[16], header[17], header[18], header[19]]);
    let byte_len = char_count
        .checked_mul(2)
        .ok_or_else(|| VlcError::Generic("G64 metadata length overflow".into()))?
        as usize;

    if read_text {
        let mut buf = vec![0u8; byte_len];
        stream.read_exact(&mut buf)?;
        let code_units: Vec<u16> = buf
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let text = String::from_utf16(&code_units)
            .map_err(|_| VlcError::Generic("invalid UTF-16LE metadata in G64 header".into()))?;
        Ok(Some(text))
    } else {
        stream.skip(byte_len)?;
        Ok(None)
    }
}

/// Parses the G64 file header, returning the optional stream title (`parse_file_header`).
pub fn parse_file_header<S: G64Stream + ?Sized>(stream: &mut S) -> VlcResult<Option<String>> {
    let peek = stream.peek(G64_FILE_HEADER_PEEK_BYTES)?;
    if peek.len() != G64_FILE_HEADER_PEEK_BYTES || &peek[..7] != G64_MAGIC {
        return Err(VlcError::Generic("missing Genetec G64 signature".into()));
    }

    let version = peek[26].wrapping_sub(b'0');
    let uuid_text_count = if version < 5 { 1 } else { 2 };
    let uuid_count = if version < 5 { 0 } else { 3 };

    stream.seek(G64_HEADER_META_OFFSET)?;

    let mut title = None;
    for i in 0..uuid_text_count {
        let text = parse_metadata(stream, i == 0)?;
        if i == 0 {
            title = text;
        }
    }

    for _ in 0..uuid_count {
        stream.skip(16)?;
    }

    let to_read = if version < 5 { 10 } else { 12 };
    stream.skip(to_read)?;

    let mut prev_offset = [0u8; 4];
    stream.read_exact(&mut prev_offset)?;
    if u32::from_le_bytes(prev_offset) != 0xFFFF_FFFF {
        return Err(VlcError::Generic(
            "invalid G64 header end marker (expected 0xFFFFFFFF)".into(),
        ));
    }

    Ok(title)
}

/// Resolves the [`G64EsFormat`] from the first dump unit's RTP wrapper type byte (`Open` switch).
pub fn es_format_from_unit_type(unit_type_byte: u8) -> VlcResult<G64EsFormat> {
    match unit_type_byte {
        0x1F | 0x1D | 0x21 | 0x31 | 0x34 => Ok(G64EsFormat::new(EsCategory::Video, VLC_CODEC_H264)),
        0x3D | 0x41 | 0x43 => Ok(G64EsFormat::new(EsCategory::Video, VLC_CODEC_HEVC)),
        0xD2 => {
            let mut fmt = G64EsFormat::new(EsCategory::Audio, VLC_CODEC_MULAW);
            fmt.audio_channels = 1;
            fmt.audio_rate = 8000;
            Ok(fmt)
        }
        other => Err(VlcError::Unsupported(format!(
            "unknown G64 unit payload type 0x{other:02x}"
        ))),
    }
}

/// Builds a [`G64RtpPtConfig`] for a supported codec FourCC (`g64_rtp_pt_init`).
pub fn init_rtp_pt_config(fcc: VlcFourcc) -> VlcResult<G64RtpPtConfig> {
    for desc in &G64_RTP_PAYLOADS {
        if desc.fcc != fcc {
            continue;
        }
        let subtype = desc
            .mime
            .split_once('/')
            .map(|(_, s)| s)
            .unwrap_or(desc.mime);
        let sdp = G64SdpPt {
            name: subtype.to_string(),
            clock_rate: G64_RTP_CLOCK_RATE,
            channel_count: 2,
            parameters: desc.parameters.map(str::to_string),
        };
        return Ok(G64RtpPtConfig {
            fcc,
            mime: desc.mime,
            sdp,
            frequency: G64_RTP_CLOCK_RATE,
            channel_count: 2,
            number: G64_RTP_PAYLOAD_NUMBER,
        });
    }

    Err(VlcError::Unsupported(format!(
        "unsupported G64 RTP codec: {fcc}"
    )))
}

/// Loads the native I-frame seek index stored at the end of a G64 file (`LoadIndex`).
pub fn load_index<S: G64Stream + ?Sized>(stream: &mut S) -> VlcResult<Vec<IndexEntry>> {
    let size = stream.size()?;
    if size < 8 {
        return Err(VlcError::Generic("G64 stream too small for index".into()));
    }

    stream.seek(size - 4)?;
    let peek = stream.peek(4)?;
    let offset = u32::from_le_bytes([peek[0], peek[1], peek[2], peek[3]]);

    if offset < 14 + 18 || (offset as u64) > size - 8 {
        return Err(VlcError::Generic("invalid G64 index offset".into()));
    }

    stream.seek(size - (offset as u64) - 8)?;

    let mut header = [0u8; 12];
    stream.read_exact(&mut header)?;
    let magic_ts = u64::from_le_bytes([
        header[4], header[5], header[6], header[7], header[8], header[9], header[10], header[11],
    ]);
    if magic_ts != G64_TIMESTAMP_INVALID {
        return Err(VlcError::Generic("invalid G64 index block header".into()));
    }

    let mut index = Vec::new();
    parse_iframeindex_payload(stream, offset - 8, Some(&mut index))?;
    Ok(index)
}

/// Scans a truncated or unindexed G64 stream to build a random-access seek index (`BuildIndex`).
pub fn build_index<S: G64Stream + ?Sized>(stream: &mut S) -> VlcResult<Vec<IndexEntry>> {
    let mut index = Vec::new();

    loop {
        let offset = stream.tell()?;
        let mut unit_header = [0u8; G64_WRAP_HEADER_BYTES];
        if stream.read_exact(&mut unit_header).is_err() {
            break;
        }

        let Ok(unit) = parse_wrapper_header(&unit_header) else {
            break;
        };
        if unit.size < 12 || unit.unit_type != UnitType::Rtp {
            break;
        }

        if (unit.flags & G64_FLAG_RANDOM_ACCESS) != 0 {
            index.push(IndexEntry {
                time: unit.pts,
                offset,
            });
        }

        let next_pos = stream
            .tell()?
            .checked_add((unit.size - 8) as u64)
            .ok_or_else(|| VlcError::Generic("G64 index offset overflow".into()))?;
        stream.seek(next_pos)?;
    }

    if index.is_empty() {
        Err(VlcError::Generic("no random-access units found".into()))
    } else {
        Ok(index)
    }
}

/// Parses an RTP packet header and returns `(RtpPktInfo, payload_slice)` (`parse_rtp`).
pub fn parse_rtp_packet(packet: &[u8]) -> VlcResult<(RtpPktInfo, &[u8])> {
    if packet.len() < 12 {
        return Err(VlcError::Generic("RTP packet shorter than 12 bytes".into()));
    }

    let version = packet[0] >> 6;
    let pad = (packet[0] & 0x20) != 0;
    let ext = (packet[0] & 0x10) != 0;
    let cc = (packet[0] & 0x0f) as usize;
    let mbit = (packet[1] & 0x80) != 0;

    if version != 0x02 {
        return Err(VlcError::Generic(format!("invalid RTP version: {version}")));
    }

    let mut buf = &packet[12..];

    if pad {
        if buf.len() < 2 {
            return Err(VlcError::Generic("truncated padded RTP packet".into()));
        }
        let trunc = buf[buf.len() - 1] as usize;
        if trunc > 0 && trunc < buf.len() {
            buf = &buf[..buf.len() - trunc];
        } else {
            return Err(VlcError::Generic("invalid RTP padding length".into()));
        }
    }

    if cc > 0 {
        let csrc_bytes = cc * 4;
        if csrc_bytes > buf.len() {
            return Err(VlcError::Generic("RTP CSRC list exceeds packet size".into()));
        }
        buf = &buf[csrc_bytes..];
    }

    if ext {
        if buf.len() < 4 {
            return Err(VlcError::Generic("truncated RTP extension header".into()));
        }
        let ext_words = u16::from_be_bytes([buf[2], buf[3]]) as usize;
        let ext_bytes = ext_words * 4;
        if ext_bytes > buf.len() - 4 {
            return Err(VlcError::Generic(
                "RTP header extension exceeds packet size".into(),
            ));
        }
        buf = &buf[4 + ext_bytes..];
    }

    Ok((RtpPktInfo { m: mbit }, buf))
}

/// Stateful G64 raw RTP demuxer (`demux_sys_t` + `Open`/`Demux`/`Control`/`Close`).
#[derive(Debug, Clone)]
pub struct G64Demuxer {
    pub fcc: VlcFourcc,
    pub es_format: G64EsFormat,
    pub unit_type_byte: u8,
    pub rtp_pt: G64RtpPtConfig,
    pub pcr: VlcTick,
    pub index: Vec<IndexEntry>,
    pub start_offset: u64,
    pub first_pts: VlcTick,
    pub duration: VlcTick,
    pub title: Option<String>,
}

impl G64Demuxer {
    /// Opens a G64 stream, registers the ES with `out`, and loads or rebuilds the seek index.
    pub fn open<S: G64Stream + ?Sized, O: G64Output + ?Sized>(
        stream: &mut S,
        out: &mut O,
        preparsing: bool,
    ) -> VlcResult<Self> {
        let title = parse_file_header(stream)?;
        let peek = stream.peek(G64_WRAP_HEADER_BYTES + 6)?;
        if peek.len() != G64_WRAP_HEADER_BYTES + 6 {
            return Err(VlcError::Generic("truncated first G64 dump wrapper".into()));
        }

        let unit_type_byte = peek[G64_WRAP_HEADER_BYTES + 1];
        let mut es_format = es_format_from_unit_type(unit_type_byte)?;
        es_format.packetized = true;

        let rtp_pt = init_rtp_pt_config(es_format.codec)?;
        let start_offset = stream.tell()?;

        out.add_es(&es_format)?;

        let mut index = Vec::new();
        if !preparsing && stream.can_seek() {
            let load_res = load_index(stream);
            stream.seek(start_offset)?;

            if let Ok(loaded) = load_res {
                index = loaded;
            } else if stream.can_fast_seek() {
                if let Ok(built) = build_index(stream) {
                    index = built;
                }
                stream.seek(start_offset)?;
            }
        }

        let (first_pts, duration) = if let (Some(first), Some(last)) = (index.first(), index.last())
        {
            (first.time, last.time - first.time)
        } else {
            (VLC_TICK_INVALID, 0)
        };

        Ok(Self {
            fcc: es_format.codec,
            es_format,
            unit_type_byte,
            rtp_pt,
            pcr: VLC_TICK_INVALID,
            index,
            start_offset,
            first_pts,
            duration,
            title,
        })
    }

    /// Reads and demuxes one G64 dump wrapper unit (`Demux`).
    pub fn demux<S: G64Stream + ?Sized, O: G64Output + ?Sized>(
        &mut self,
        stream: &mut S,
        out: &mut O,
    ) -> VlcResult<DemuxStatus> {
        let mut unit_header = [0u8; G64_WRAP_HEADER_BYTES];
        if stream.read_exact(&mut unit_header).is_err() {
            return Ok(DemuxStatus::Eof);
        }

        let Ok(unit) = parse_wrapper_header(&unit_header) else {
            return Ok(DemuxStatus::Eof);
        };
        if unit.size < 12 || unit.unit_type != UnitType::Rtp {
            return Ok(DemuxStatus::Eof);
        }

        if self.pcr == VLC_TICK_INVALID && unit.pts != VLC_TICK_INVALID {
            out.set_pcr(unit.pts);
        }
        self.pcr = unit.pts;

        let mut ret = self.parse_rtp_dumps(stream, out, unit.size - 12);
        if ret == DemuxStatus::Success {
            let mut wrapper_size = [0u8; 4];
            if stream.read_exact(&mut wrapper_size).is_err()
                || Some(u32::from_le_bytes(wrapper_size)) != unit.size.checked_add(13)
            {
                ret = DemuxStatus::Eof;
            }
        }

        if self.pcr != VLC_TICK_INVALID {
            out.set_pcr(self.pcr);
        }

        Ok(ret)
    }

    fn parse_rtp_dumps<S: G64Stream + ?Sized, O: G64Output + ?Sized>(
        &self,
        stream: &mut S,
        out: &mut O,
        mut size: u32,
    ) -> DemuxStatus {
        while size >= 6 {
            let mut header = [0u8; 6];
            if stream.read_exact(&mut header).is_err() {
                break;
            }
            if header[0] != 0x00 || header[1] != self.unit_type_byte {
                break;
            }

            let sz = u16::from_be_bytes([header[2], header[3]]) as u32;
            if sz > size - 6 {
                break;
            }

            let mut packet = vec![0u8; sz as usize];
            if stream.read_exact(&mut packet).is_err() {
                break;
            }

            if let Ok((pkt_info, payload)) = parse_rtp_packet(&packet) {
                out.send_rtp_payload(payload, &pkt_info, self.pcr);
            }

            size -= 6 + sz;
        }

        if size != 0 {
            DemuxStatus::Eof
        } else {
            DemuxStatus::Success
        }
    }

    /// Seeks to the nearest random-access index entry at or before `ts` (`SeekTo`).
    pub fn seek_to<S: G64Stream + ?Sized, O: G64Output + ?Sized>(
        &mut self,
        stream: &mut S,
        out: &mut O,
        ts: VlcTick,
        precise: bool,
    ) -> VlcResult<()> {
        if self.index.is_empty() {
            return Err(VlcError::Generic("G64 stream has no seek index".into()));
        }

        out.reset_rtp_parser(&self.rtp_pt)?;

        let mut offset = self.start_offset;
        for entry in &self.index {
            if entry.time > ts {
                break;
            }
            offset = entry.offset;
        }

        self.pcr = VLC_TICK_INVALID;
        stream.seek(offset)?;
        if precise {
            let _ = out.set_next_display_time(ts);
        }
        Ok(())
    }

    /// Handles demuxer control queries (`Control`).
    pub fn control<S: G64Stream + ?Sized, O: G64Output + ?Sized>(
        &mut self,
        stream: &mut S,
        out: &mut O,
        query: DemuxControlQuery<'_>,
    ) -> VlcResult<DemuxControlReply> {
        match query {
            DemuxControlQuery::GetLength => Ok(DemuxControlReply::Length(self.duration)),
            DemuxControlQuery::GetNormalTime => {
                if self.first_pts != VLC_TICK_INVALID {
                    Ok(DemuxControlReply::NormalTime(self.first_pts))
                } else {
                    Err(VlcError::Generic("first PTS unavailable".into()))
                }
            }
            DemuxControlQuery::GetTime => {
                if self.pcr == VLC_TICK_INVALID {
                    Err(VlcError::Generic("current PCR unavailable".into()))
                } else {
                    Ok(DemuxControlReply::Time(self.pcr))
                }
            }
            DemuxControlQuery::SetTime { ts, precise } => {
                self.seek_to(stream, out, self.first_pts + ts, precise)?;
                Ok(DemuxControlReply::Ok)
            }
            DemuxControlQuery::GetPosition => {
                if self.duration == 0 || self.pcr == VLC_TICK_INVALID {
                    Err(VlcError::Generic("position unavailable".into()))
                } else {
                    let pos = (self.pcr - self.first_pts) as f64 / self.duration as f64;
                    Ok(DemuxControlReply::Position(pos))
                }
            }
            DemuxControlQuery::SetPosition { pos, precise } => {
                if self.duration == 0 {
                    return Err(VlcError::Generic("duration is zero".into()));
                }
                let target = self.first_pts + (self.duration as f64 * pos) as VlcTick;
                self.seek_to(stream, out, target, precise)?;
                Ok(DemuxControlReply::Ok)
            }
            DemuxControlQuery::GetMeta(meta) => {
                if let Some(ref title) = self.title {
                    meta.set(VLC_META_TITLE_KEY, title.as_str());
                    Ok(DemuxControlReply::Ok)
                } else {
                    Err(VlcError::Generic("title metadata unavailable".into()))
                }
            }
            DemuxControlQuery::CanSeek => Ok(DemuxControlReply::Bool(stream.can_seek())),
            DemuxControlQuery::CanFastSeek => Ok(DemuxControlReply::Bool(stream.can_fast_seek())),
        }
    }

    /// Closes the demuxer and deletes its elementary stream from `out` (`Close`).
    pub fn close<O: G64Output + ?Sized>(self, out: &mut O) {
        out.del_es();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_utf16_le(s: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity(s.len() * 2);
        for unit in s.encode_utf16() {
            out.extend_from_slice(&unit.to_le_bytes());
        }
        out
    }

    fn build_rtp_packet(marker: bool, payload: &[u8]) -> Vec<u8> {
        let mut pkt = vec![0x80, if marker { 0xE0 } else { 0x60 }, 0x00, 0x01];
        pkt.extend_from_slice(&90_000u32.to_be_bytes());
        pkt.extend_from_slice(&0x1234_5678u32.to_be_bytes());
        pkt.extend_from_slice(payload);
        pkt
    }

    fn push_dump_wrapper(
        buf: &mut Vec<u8>,
        raw_ts: u64,
        flags: u8,
        unit_type_byte: u8,
        rtp_pkt: &[u8],
    ) -> u64 {
        let offset = buf.len() as u64;
        let dump_len = 6 + rtp_pkt.len();
        let unit_size = (12 + dump_len) as u32;

        buf.extend_from_slice(&raw_ts.to_le_bytes());
        buf.push(flags);
        buf.extend_from_slice(&unit_size.to_le_bytes());
        buf.push(0x80);
        buf.extend_from_slice(&[0u8; 10]);
        buf.push(0x30);

        buf.push(0x00);
        buf.push(unit_type_byte);
        buf.extend_from_slice(&(rtp_pkt.len() as u16).to_be_bytes());
        buf.extend_from_slice(&[0x00, 0x00]);
        buf.extend_from_slice(rtp_pkt);

        buf.extend_from_slice(&(unit_size + 13).to_le_bytes());
        offset
    }

    fn build_synthetic_g64(title: &str, ts1: u64, ts2: u64, with_index: bool) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(b"GenetecG64RecordingFileVer5");
        data.resize(G64_HEADER_META_OFFSET as usize, 0);

        // Metadata 1: UUID + UTF-16LE title
        data.extend_from_slice(&[0xAA; 16]);
        let title_bytes = encode_utf16_le(title);
        data.extend_from_slice(&((title_bytes.len() / 2) as u32).to_le_bytes());
        data.extend_from_slice(&title_bytes);

        // Metadata 2 (version >= 5)
        data.extend_from_slice(&[0xBB; 16]);
        data.extend_from_slice(&0u32.to_le_bytes());

        // 3 UUIDs + 12 unknown bytes + 0xFFFFFFFF marker
        data.extend_from_slice(&[0xCC; 48]);
        data.extend_from_slice(&[0u8; 12]);
        data.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());

        let pkt1 = build_rtp_packet(false, &[0x65, 0x88, 0x84]);
        let pkt2 = build_rtp_packet(true, &[0x41, 0x9A, 0x01, 0x02]);
        let off1 = push_dump_wrapper(&mut data, ts1, G64_FLAG_RANDOM_ACCESS, 0x1F, &pkt1);
        let off2 = push_dump_wrapper(&mut data, ts2, G64_FLAG_RANDOM_ACCESS, 0x1F, &pkt2);

        if with_index {
            data.extend_from_slice(&0u32.to_le_bytes());
            data.extend_from_slice(&G64_TIMESTAMP_INVALID.to_le_bytes());
            for (ts, off) in [(ts1, off1), (ts2, off2)] {
                data.extend_from_slice(&ts.to_le_bytes());
                data.extend_from_slice(&off.to_le_bytes());
                data.extend_from_slice(&0u16.to_le_bytes());
            }
            data.extend_from_slice(&0u16.to_le_bytes());
            let index_offset: u32 = 46;
            data.extend_from_slice(&index_offset.to_le_bytes());
        }

        data
    }

    #[test]
    fn test_make_vlc_timestamp() {
        assert_eq!(make_vlc_timestamp(G64_TIMESTAMP_INVALID), VLC_TICK_INVALID);

        let ts = 133_163_143_007_970_000u64;
        let expected = VLC_TICK_0 + 1_671_844_300_797_000;
        assert_eq!(make_vlc_timestamp(ts), expected);
    }

    #[test]
    fn test_parse_wrapper_header_and_rtp() {
        let mut hdr = [0u8; G64_WRAP_HEADER_BYTES];
        let ts = (G64_EPOCH_OFFSET_SECS + 100) * G64_TICKS_PER_SEC;
        hdr[0..8].copy_from_slice(&ts.to_le_bytes());
        hdr[8] = G64_FLAG_RANDOM_ACCESS;
        hdr[9..13].copy_from_slice(&32u32.to_le_bytes());
        hdr[13] = 0x80;
        hdr[24] = 0x30;

        let unit = parse_wrapper_header(&hdr).expect("valid wrapper header");
        assert_eq!(unit.unit_type, UnitType::Rtp);
        assert_eq!(unit.pts, VLC_TICK_0 + vlc_tick_from_sec(100));
        assert_eq!(unit.flags, G64_FLAG_RANDOM_ACCESS);
        assert_eq!(unit.size, 32);

        hdr[24] = 0x31;
        assert!(parse_wrapper_header(&hdr).is_err());

        // RTP with CSRC (cc=1), extension (1 word), and 2 bytes of padding
        let mut rtp = vec![0x80 | 0x20 | 0x10 | 0x01, 0x80 | 96, 0, 1];
        rtp.extend_from_slice(&0u32.to_be_bytes());
        rtp.extend_from_slice(&0u32.to_be_bytes());
        rtp.extend_from_slice(&0x1122_3344u32.to_be_bytes()); // 1 CSRC
        rtp.extend_from_slice(&[0xBE, 0xDE, 0x00, 0x01, 0xAA, 0xBB, 0xCC, 0xDD]); // ext
        rtp.extend_from_slice(&[0x65, 0x01, 0x02]); // payload
        rtp.extend_from_slice(&[0x00, 0x02]); // padding (2 bytes)

        let (info, payload) = parse_rtp_packet(&rtp).expect("valid extended RTP");
        assert!(info.m);
        assert_eq!(payload, &[0x65, 0x01, 0x02]);
    }

    #[test]
    fn test_demux_and_seek_with_native_index() {
        let ts1 = (G64_EPOCH_OFFSET_SECS + 1_000) * G64_TICKS_PER_SEC;
        let ts2 = ts1 + G64_TICKS_PER_SEC;
        let bytes = build_synthetic_g64("Cam01", ts1, ts2, true);

        let mut stream = SeekableStream::from_bytes(bytes);
        let mut out = CollectingOutput::default();

        let mut demux = G64Demuxer::open(&mut stream, &mut out, false).expect("open G64");
        assert_eq!(demux.fcc, VLC_CODEC_H264);
        assert_eq!(demux.title.as_deref(), Some("Cam01"));
        assert_eq!(demux.duration, CLOCK_FREQ);
        assert_eq!(demux.index.len(), 2);

        let mut meta = VlcMeta::new();
        demux
            .control(&mut stream, &mut out, DemuxControlQuery::GetMeta(&mut meta))
            .expect("get meta");
        assert_eq!(meta.get(VLC_META_TITLE_KEY), Some("Cam01"));

        assert_eq!(
            demux
                .demux(&mut stream, &mut out)
                .expect("demux unit 1"),
            DemuxStatus::Success
        );
        assert_eq!(
            demux
                .demux(&mut stream, &mut out)
                .expect("demux unit 2"),
            DemuxStatus::Success
        );
        assert_eq!(out.packets.len(), 2);
        assert_eq!(out.packets[0].payload, vec![0x65, 0x88, 0x84]);
        assert!(!out.packets[0].pkt_info.m);
        assert_eq!(out.packets[1].payload, vec![0x41, 0x9A, 0x01, 0x02]);
        assert!(out.packets[1].pkt_info.m);

        let pos = demux
            .control(&mut stream, &mut out, DemuxControlQuery::GetPosition)
            .expect("get pos");
        assert_eq!(pos, DemuxControlReply::Position(1.0));

        demux
            .control(
                &mut stream,
                &mut out,
                DemuxControlQuery::SetTime {
                    ts: 0,
                    precise: true,
                },
            )
            .expect("seek to start");
        assert_eq!(out.parser_resets, 1);
        assert_eq!(demux.pcr, VLC_TICK_INVALID);
        assert_eq!(
            demux
                .demux(&mut stream, &mut out)
                .expect("re-demux unit 1"),
            DemuxStatus::Success
        );
        assert_eq!(out.packets.len(), 3);

        demux.close(&mut out);
        assert!(out.deleted);
    }

    #[test]
    fn test_open_rebuilds_index_when_eof_index_missing() {
        let ts1 = (G64_EPOCH_OFFSET_SECS + 2_000) * G64_TICKS_PER_SEC;
        let ts2 = ts1 + 2 * G64_TICKS_PER_SEC;
        let bytes = build_synthetic_g64("TruncatedCam", ts1, ts2, false);

        let mut stream = SeekableStream::from_bytes(bytes);
        let mut out = CollectingOutput::default();

        let demux = G64Demuxer::open(&mut stream, &mut out, false).expect("open truncated G64");
        assert_eq!(demux.index.len(), 2);
        assert_eq!(demux.duration, 2 * CLOCK_FREQ);
    }
}
