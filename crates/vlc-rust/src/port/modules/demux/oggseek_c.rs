//! Pure-Rust port of `videolan/vlc` `modules/demux/oggseek.c` (and its
//! companion declarations from `modules/demux/oggseek.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/demux/oggseek.c` (~1016 LOC)
//! - Copyright (C) 2008 - 2010 Gabriel Finch <salsaman@gmail.com>
//! - License: GNU Lesser General Public License (LGPL-2.1-or-later)
//!
//! This module implements Ogg keyframe/time index management, page framing &
//! stream synchronization, end-of-stream duration probing, binary-search
//! bisection by timestamp, and forward/backward keyframe seeking.

use std::collections::VecDeque;

use crate::prelude::*;

/// Sentinel indicating a seek segment / frame was not found (`SEGMENT_NOT_FOUND`).
pub const SEGMENT_NOT_FOUND: i64 = -1;

/// Maximum possible Ogg page size in bytes (`27 + 255 + 255 * 255`).
pub const MAX_PAGE_SIZE: usize = 65_307;

/// Minimum possible Ogg page size in bytes (empty 0-segment header).
pub const MIN_PAGE_SIZE: usize = 27;

/// Fixed Ogg page header size before segment lacing table (`PAGE_HEADER_BYTES`).
pub const PAGE_HEADER_BYTES: usize = 27;

/// Default read chunk size while scanning for Ogg pages (`OGGSEEK_BYTES_TO_READ`).
pub const OGGSEEK_BYTES_TO_READ: usize = 8_500;

/// Maximum scan window when searching for a specific serial number (`OGGSEEK_SERIALNO_MAX_LOOKUP_BYTES`).
pub const OGGSEEK_SERIALNO_MAX_LOOKUP_BYTES: usize = OGGSEEK_BYTES_TO_READ * 25;

/// Ogg CRC-32 lookup table (unbounded polynomial `0x04c11db7`, MSB-first, no final XOR).
const OGG_CRC_TABLE: [u32; 256] = build_ogg_crc_table();

const fn build_ogg_crc_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut r = (i as u32) << 24;
        let mut j = 0usize;
        while j < 8 {
            if (r & 0x8000_0000) != 0 {
                r = (r << 1) ^ 0x04c1_1db7;
            } else {
                r <<= 1;
            }
            j += 1;
        }
        table[i] = r;
        i += 1;
    }
    table
}

/// Computes the Ogg CRC-32 checksum over a raw page slice, treating the 4-byte
/// checksum field at offsets `22..26` as zero.
pub fn ogg_page_compute_crc(raw: &[u8]) -> u32 {
    let mut crc: u32 = 0;
    for (idx, &byte) in raw.iter().enumerate() {
        let b = if (22..26).contains(&idx) { 0 } else { byte };
        let table_idx = ((crc >> 24) as u8 ^ b) as usize;
        crc = (crc << 8) ^ OGG_CRC_TABLE[table_idx];
    }
    crc
}

/// Coordinates locating the first page and packet index of a target frame
/// (`packetStartCoordinates`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketStartCoordinates {
    pub pos: i64,
    pub pageno: i64,
    pub skip: i64,
}

impl Default for PacketStartCoordinates {
    fn default() -> Self {
        Self {
            pos: -1,
            pageno: -1,
            skip: -1,
        }
    }
}

/// Keyframe / timestamp index entry (`struct oggseek_index_entry` / `demux_index_entry_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OggSeekIndexEntry {
    /// Timestamp value (highest granulepos for Theora, sync frame for Dirac, etc.).
    pub value: VlcTick,
    /// Byte offset of the Ogg page in the stream.
    pub pagepos: i64,
}

/// Page classification tracked per logical stream (`logical_stream_s::page_type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OggPageType {
    #[default]
    Header,
    First,
    Other,
}

/// Self-contained Ogg packet representation (`ogg_packet`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OggPacket {
    pub data: Vec<u8>,
    pub b_o_s: bool,
    pub e_o_s: bool,
    pub granulepos: i64,
    pub packetno: i64,
}

/// Self-contained Ogg page representation (`ogg_page`), storing the raw header
/// (including segment table) and raw body bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OggPage {
    pub header: Vec<u8>,
    pub body: Vec<u8>,
}

impl OggPage {
    /// Constructs a valid checksummed raw Ogg page from fields and payload body.
    pub fn build(
        header_type: u8,
        granulepos: i64,
        serialno: i32,
        pageno: u32,
        segments: &[u8],
        body: Vec<u8>,
    ) -> Option<Self> {
        if segments.len() > 255 {
            return None;
        }
        let expected_body: usize = segments.iter().map(|&s| s as usize).sum();
        if expected_body != body.len() {
            return None;
        }

        let mut header = Vec::with_capacity(PAGE_HEADER_BYTES + segments.len());
        header.extend_from_slice(b"OggS");
        header.push(0); // stream_structure_version
        header.push(header_type);
        header.extend_from_slice(&granulepos.to_le_bytes());
        header.extend_from_slice(&serialno.to_le_bytes());
        header.extend_from_slice(&pageno.to_le_bytes());
        header.extend_from_slice(&0u32.to_le_bytes()); // placeholder CRC
        header.push(segments.len() as u8);
        header.extend_from_slice(segments);

        // Compute CRC across header + body with checksum bytes zeroed.
        let mut crc: u32 = 0;
        for (idx, &byte) in header.iter().enumerate() {
            let b = if (22..26).contains(&idx) { 0 } else { byte };
            let table_idx = ((crc >> 24) as u8 ^ b) as usize;
            crc = (crc << 8) ^ OGG_CRC_TABLE[table_idx];
        }
        for &byte in &body {
            let table_idx = ((crc >> 24) as u8 ^ byte) as usize;
            crc = (crc << 8) ^ OGG_CRC_TABLE[table_idx];
        }
        header[22..26].copy_from_slice(&crc.to_le_bytes());

        Some(Self { header, body })
    }

    /// Parses an `OggPage` from an exact slice containing one complete page.
    pub fn from_bytes(raw: &[u8]) -> Option<Self> {
        if raw.len() < PAGE_HEADER_BYTES || &raw[0..4] != b"OggS" || raw[4] != 0 {
            return None;
        }
        let nsegs = raw[26] as usize;
        let header_len = PAGE_HEADER_BYTES + nsegs;
        if raw.len() < header_len {
            return None;
        }
        let body_len: usize = raw[PAGE_HEADER_BYTES..header_len]
            .iter()
            .map(|&b| b as usize)
            .sum();
        if raw.len() != header_len + body_len {
            return None;
        }
        let expected_crc = u32::from_le_bytes([raw[22], raw[23], raw[24], raw[25]]);
        if ogg_page_compute_crc(raw) != expected_crc {
            return None;
        }
        Some(Self {
            header: raw[..header_len].to_vec(),
            body: raw[header_len..].to_vec(),
        })
    }

    /// Returns `true` if this page continues a packet from the previous page (`ogg_page_continued`).
    pub fn continued(&self) -> bool {
        self.header.get(5).is_some_and(|&f| (f & 0x01) != 0)
    }

    /// Returns `true` if this is the beginning-of-stream page (`ogg_page_bos`).
    pub fn bos(&self) -> bool {
        self.header.get(5).is_some_and(|&f| (f & 0x02) != 0)
    }

    /// Returns `true` if this is the end-of-stream page (`ogg_page_eos`).
    pub fn eos(&self) -> bool {
        self.header.get(5).is_some_and(|&f| (f & 0x04) != 0)
    }

    /// Returns the 64-bit granule position (`ogg_page_granulepos`).
    pub fn granulepos(&self) -> i64 {
        if self.header.len() < 14 {
            return -1;
        }
        i64::from_le_bytes([
            self.header[6],
            self.header[7],
            self.header[8],
            self.header[9],
            self.header[10],
            self.header[11],
            self.header[12],
            self.header[13],
        ])
    }

    /// Returns the logical stream serial number (`ogg_page_serialno`).
    pub fn serialno(&self) -> i32 {
        if self.header.len() < 18 {
            return -1;
        }
        i32::from_le_bytes([
            self.header[14],
            self.header[15],
            self.header[16],
            self.header[17],
        ])
    }

    /// Returns the page sequence number (`ogg_page_pageno`).
    pub fn pageno(&self) -> i64 {
        if self.header.len() < 22 {
            return -1;
        }
        u32::from_le_bytes([
            self.header[18],
            self.header[19],
            self.header[20],
            self.header[21],
        ]) as i64
    }

    /// Returns the number of complete packets ended on this page (`ogg_page_packets`).
    pub fn packets(&self) -> usize {
        if self.header.len() < PAGE_HEADER_BYTES {
            return 0;
        }
        let nsegs = self.header[26] as usize;
        self.header[PAGE_HEADER_BYTES..self.header.len().min(PAGE_HEADER_BYTES + nsegs)]
            .iter()
            .filter(|&&l| l < 255)
            .count()
    }

    /// Returns the segment lacing table slice.
    pub fn lacing(&self) -> &[u8] {
        if self.header.len() <= PAGE_HEADER_BYTES {
            &[]
        } else {
            &self.header[PAGE_HEADER_BYTES..]
        }
    }
}

/// Result of `OggSyncState::pageseek`, mirroring `ogg_sync_pageseek` return semantics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageSeekResult {
    /// Positive byte count: a valid checksummed page was synced and returned.
    Found { page: OggPage, bytes: usize },
    /// Negative byte count in C (`-bytes`): `bytes` unsynced bytes were skipped.
    Skipped(usize),
    /// Zero in C: more input bytes are required to inspect or complete a page.
    NeedMoreData,
}

/// Ogg physical bitstream synchronization state (`ogg_sync_state`).
#[derive(Debug, Clone, Default)]
pub struct OggSyncState {
    pub data: Vec<u8>,
    pub fill: usize,
    pub returned: usize,
    pub unsynced: bool,
    pub headerbytes: usize,
    pub bodybytes: usize,
}

impl OggSyncState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets buffer pointers (`ogg_sync_reset`).
    pub fn reset(&mut self) {
        self.fill = 0;
        self.returned = 0;
        self.unsynced = false;
        self.headerbytes = 0;
        self.bodybytes = 0;
    }

    /// Clears buffer storage (`ogg_sync_clear`).
    pub fn clear(&mut self) {
        self.data.clear();
        self.reset();
    }

    /// Compacts unread bytes to the front and exposes a writable slice of length `size`
    /// (`ogg_sync_buffer`).
    pub fn buffer(&mut self, size: usize) -> &mut [u8] {
        if self.returned > 0 {
            if self.returned < self.fill {
                self.data.copy_within(self.returned..self.fill, 0);
                self.fill -= self.returned;
            } else {
                self.fill = 0;
            }
            self.returned = 0;
        }
        let needed = self.fill.saturating_add(size);
        if self.data.len() < needed {
            self.data.resize(needed, 0);
        }
        &mut self.data[self.fill..self.fill + size]
    }

    /// Advances `fill` after bytes were written into the slice returned by `buffer`
    /// (`ogg_sync_wrote`).
    pub fn wrote(&mut self, bytes: usize) -> bool {
        if self.fill.saturating_add(bytes) > self.data.len() {
            return false;
        }
        self.fill += bytes;
        true
    }

    /// Checks whether the unread window begins with `"OggS"` and has > 3 bytes.
    pub fn starts_with_oggs(&self) -> bool {
        let avail = self.fill.saturating_sub(self.returned);
        avail > 3 && &self.data[self.returned..self.returned + 4] == b"OggS"
    }

    /// Attempts to synchronize to and extract the next Ogg page (`ogg_sync_pageseek`).
    pub fn pageseek(&mut self) -> PageSeekResult {
        let avail = self.fill.saturating_sub(self.returned);
        if avail == 0 {
            return PageSeekResult::NeedMoreData;
        }

        let window = &self.data[self.returned..self.fill];

        // Check for capture pattern "OggS" (or partial prefix when < 4 bytes).
        if avail < 4 {
            if b"OggS".starts_with(window) {
                return PageSeekResult::NeedMoreData;
            }
            let skipped = find_next_capture(window, 1);
            self.returned += skipped;
            self.unsynced = true;
            return PageSeekResult::Skipped(skipped);
        }

        if &window[0..4] != b"OggS" {
            let skipped = find_next_capture(window, 1);
            self.returned += skipped;
            self.unsynced = true;
            self.headerbytes = 0;
            self.bodybytes = 0;
            return PageSeekResult::Skipped(skipped);
        }

        // Now window starts with "OggS".
        if avail < PAGE_HEADER_BYTES {
            return PageSeekResult::NeedMoreData;
        }

        if window[4] != 0 {
            let skipped = find_next_capture(window, 1);
            self.returned += skipped;
            self.unsynced = true;
            self.headerbytes = 0;
            self.bodybytes = 0;
            return PageSeekResult::Skipped(skipped);
        }

        let nsegs = window[26] as usize;
        let header_len = PAGE_HEADER_BYTES + nsegs;
        if avail < header_len {
            return PageSeekResult::NeedMoreData;
        }

        let body_len: usize = window[PAGE_HEADER_BYTES..header_len]
            .iter()
            .map(|&b| b as usize)
            .sum();
        let page_len = header_len + body_len;

        if avail < page_len {
            return PageSeekResult::NeedMoreData;
        }

        let raw_page = &window[..page_len];
        let expected_crc =
            u32::from_le_bytes([raw_page[22], raw_page[23], raw_page[24], raw_page[25]]);
        if ogg_page_compute_crc(raw_page) != expected_crc {
            let skipped = find_next_capture(window, 1);
            self.returned += skipped;
            self.unsynced = true;
            self.headerbytes = 0;
            self.bodybytes = 0;
            return PageSeekResult::Skipped(skipped);
        }

        let page = OggPage {
            header: raw_page[..header_len].to_vec(),
            body: raw_page[header_len..].to_vec(),
        };
        self.returned += page_len;
        self.unsynced = false;
        self.headerbytes = header_len;
        self.bodybytes = body_len;
        PageSeekResult::Found {
            page,
            bytes: page_len,
        }
    }

    /// Scans forward until a valid page is emitted or more data is needed
    /// (`ogg_sync_pageout`).
    pub fn pageout(&mut self) -> Option<OggPage> {
        loop {
            match self.pageseek() {
                PageSeekResult::Found { page, .. } => return Some(page),
                PageSeekResult::Skipped(_) => continue,
                PageSeekResult::NeedMoreData => return None,
            }
        }
    }
}

fn find_next_capture(buf: &[u8], start: usize) -> usize {
    for i in start..buf.len() {
        if buf[i] == b'O' {
            return i;
        }
    }
    buf.len()
}

/// Logical Ogg stream packet assembly state (`ogg_stream_state`).
#[derive(Debug, Clone)]
pub struct OggStreamState {
    pub serialno: i32,
    pub pageno: i64,
    pub packetno: i64,
    pub b_o_s: bool,
    pub e_o_s: bool,
    partial_packet: Vec<u8>,
    partial_bos: bool,
    packets: VecDeque<OggPacket>,
}

impl Default for OggStreamState {
    fn default() -> Self {
        Self::new(-1)
    }
}

impl OggStreamState {
    /// Initializes a stream state for `serialno` (`ogg_stream_init`).
    pub fn new(serialno: i32) -> Self {
        Self {
            serialno,
            pageno: -1,
            packetno: 0,
            b_o_s: false,
            e_o_s: false,
            partial_packet: Vec::new(),
            partial_bos: false,
            packets: VecDeque::new(),
        }
    }

    /// Resets queued packets and framing state while keeping `serialno` (`ogg_stream_reset`).
    pub fn reset(&mut self) {
        self.pageno = -1;
        self.packetno = 0;
        self.b_o_s = false;
        self.e_o_s = false;
        self.partial_packet.clear();
        self.partial_bos = false;
        self.packets.clear();
    }

    /// Clears state (`ogg_stream_clear`).
    pub fn clear(&mut self) {
        self.reset();
        self.serialno = -1;
    }

    /// Feeds a page into the logical stream (`ogg_stream_pagein`).
    /// Returns `Err(())` if the page serial number does not match or the page is malformed.
    pub fn pagein(&mut self, page: &OggPage) -> Result<(), ()> {
        if page.serialno() != self.serialno || page.header.len() < PAGE_HEADER_BYTES {
            return Err(());
        }

        let continued = page.continued();
        let bos = page.bos();
        let eos = page.eos();
        let granulepos = page.granulepos();
        let lacing = page.lacing();

        let mut skipping_continued = false;
        if continued {
            if self.partial_packet.is_empty() {
                // We landed mid-packet (e.g., right after a seek); discard segments until
                // the first lacing value < 255 terminates the truncated packet.
                skipping_continued = true;
            }
        } else if !self.partial_packet.is_empty() {
            self.partial_packet.clear();
            self.partial_bos = false;
        }

        let mut body_offset = 0usize;
        let mut page_packets_indices: Vec<usize> = Vec::new();

        for &seg_len in lacing {
            let len = seg_len as usize;
            if body_offset + len > page.body.len() {
                return Err(());
            }
            let slice = &page.body[body_offset..body_offset + len];
            body_offset += len;

            if skipping_continued {
                if len < 255 {
                    skipping_continued = false;
                }
                continue;
            }

            if self.partial_packet.is_empty() {
                self.partial_bos = bos && self.packetno == 0 && page_packets_indices.is_empty();
            }
            self.partial_packet.extend_from_slice(slice);

            if len < 255 {
                let pkt = OggPacket {
                    data: std::mem::take(&mut self.partial_packet),
                    b_o_s: self.partial_bos,
                    e_o_s: false,
                    granulepos: -1,
                    packetno: self.packetno,
                };
                self.partial_bos = false;
                self.packetno += 1;
                page_packets_indices.push(self.packets.len());
                self.packets.push_back(pkt);
            }
        }

        if let Some(&last_idx) = page_packets_indices.last() {
            if let Some(last_pkt) = self.packets.get_mut(last_idx) {
                last_pkt.granulepos = granulepos;
                if eos && self.partial_packet.is_empty() {
                    last_pkt.e_o_s = true;
                }
            }
        }

        self.pageno = page.pageno();
        if bos {
            self.b_o_s = true;
        }
        if eos {
            self.e_o_s = true;
        }
        Ok(())
    }

    /// Peeks at the next assembled packet without removing it (`ogg_stream_packetpeek`).
    pub fn packetpeek(&self) -> Option<&OggPacket> {
        self.packets.front()
    }

    /// Consumes and returns the next assembled packet (`ogg_stream_packetout`).
    pub fn packetout(&mut self) -> Option<OggPacket> {
        self.packets.pop_front()
    }
}

/// Logical stream state subset used by `oggseek.c` (`logical_stream_t`).
#[derive(Debug, Clone)]
pub struct LogicalStream {
    pub os: OggStreamState,
    pub serial_no: i32,
    pub contiguous: bool,
    pub oggds: bool,
    pub granule_shift: i32,
    pub page_type: OggPageType,
    pub idx: Vec<OggSeekIndexEntry>,
    pub skip_frames: u32,
    pub data_start: i64,
    pub granulepos_offset: i64,
    pub pre_skip: usize,
    pub first_frame_index: i8,
}

impl LogicalStream {
    pub fn new(serial_no: i32) -> Self {
        Self {
            os: OggStreamState::new(serial_no),
            serial_no,
            contiguous: true,
            oggds: false,
            granule_shift: 0,
            page_type: OggPageType::Header,
            idx: Vec::new(),
            skip_frames: 0,
            data_start: 0,
            granulepos_offset: 0,
            pre_skip: 0,
            first_frame_index: 0,
        }
    }
}

/// Shared demuxer seek/framing state (`demux_sys_t` without the stream list so
/// a logical stream and demux state can be borrowed independently).
#[derive(Debug, Clone, Default)]
pub struct OggDemuxState {
    pub oy: OggSyncState,
    pub page_waiting: bool,
    pub total_bytes: i64,
    pub input_position: i64,
    pub current_page: Option<OggPage>,
    pub length: VlcTick,
}

impl OggDemuxState {
    pub fn new(total_bytes: i64) -> Self {
        Self {
            oy: OggSyncState::new(),
            page_waiting: false,
            total_bytes,
            input_position: 0,
            current_page: None,
            length: VLC_TICK_INVALID,
        }
    }
}

/// Combined demuxer state + logical streams (`demux_sys_t`).
#[derive(Debug, Clone, Default)]
pub struct OggDemuxSys {
    pub state: OggDemuxState,
    pub streams: Vec<LogicalStream>,
}

impl OggDemuxSys {
    pub fn new(total_bytes: i64) -> Self {
        Self {
            state: OggDemuxState::new(total_bytes),
            streams: Vec::new(),
        }
    }

    /// Splits borrows between `state` and `streams[index]`.
    pub fn split_stream_mut(
        &mut self,
        index: usize,
    ) -> Option<(&mut OggDemuxState, &mut LogicalStream)> {
        let stream = self.streams.get_mut(index)?;
        Some((&mut self.state, stream))
    }
}

/// Abstract seekable byte stream replacing `vlc_stream_*` calls on `demux_t->s`.
pub trait OggSeekStream {
    fn tell(&self) -> u64;
    fn size(&self) -> i64;
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
    fn read(&mut self, buf: &mut [u8]) -> usize;
}

/// In-memory `OggSeekStream` backed by a byte slice.
#[derive(Debug, Clone)]
pub struct MemoryOggStream<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> MemoryOggStream<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
}

impl OggSeekStream for MemoryOggStream<'_> {
    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn size(&self) -> i64 {
        self.data.len() as i64
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        let target = usize::try_from(pos).map_err(|_| VlcError::InvalidArg("seek overflow".into()))?;
        if target > self.data.len() {
            return Err(VlcError::Io("seek past end of stream".into()));
        }
        self.pos = target;
        Ok(())
    }

    fn read(&mut self, buf: &mut [u8]) -> usize {
        if self.pos >= self.data.len() || buf.is_empty() {
            return 0;
        }
        let avail = self.data.len() - self.pos;
        let n = avail.min(buf.len());
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        n
    }
}

/// Codec-specific granule, keyframe, and skeleton-index callbacks from `ogg_granule.h` / `ogg.h`.
pub trait OggCodecOps {
    /// Converts a granule position into a `VlcTick` (`Ogg_GranuleToTime`).
    fn granule_to_time(
        &self,
        stream: &LogicalStream,
        granule: i64,
        packet_start: bool,
        pts: bool,
    ) -> VlcTick;

    /// Returns the keyframe granule corresponding to `granule` (`Ogg_GetKeyframeGranule`).
    fn get_keyframe_granule(&self, stream: &LogicalStream, granule: i64) -> i64;

    /// Returns `true` if `packet` represents a keyframe (`Ogg_IsKeyFrame`).
    fn is_key_frame(&self, stream: &LogicalStream, packet: &OggPacket) -> bool;

    /// Queries the Ogg Skeleton keyframe index (`Ogg_GetBoundsUsingSkeletonIndex`).
    /// Returns `true` if an exact match was found; `lower` and `upper` may still be
    /// narrowed even when returning `false`.
    fn get_bounds_using_skeleton_index(
        &self,
        stream: &LogicalStream,
        time: VlcTick,
        lower: &mut i64,
        upper: &mut i64,
    ) -> bool;
}

/// Default `OggCodecOps` implementation for linear sample/tick granule streams
/// (e.g., Vorbis/Opus-style contiguous audio or fixed-rate frame streams).
#[derive(Debug, Clone, Copy)]
pub struct LinearGranuleCodecOps {
    /// Granule units per second (e.g. `48_000` for 48 kHz audio, `30` for 30 fps).
    pub rate: u64,
}

impl Default for LinearGranuleCodecOps {
    fn default() -> Self {
        Self { rate: 48_000 }
    }
}

impl OggCodecOps for LinearGranuleCodecOps {
    fn granule_to_time(
        &self,
        stream: &LogicalStream,
        granule: i64,
        _packet_start: bool,
        _pts: bool,
    ) -> VlcTick {
        if granule < 0 || self.rate == 0 {
            return VLC_TICK_INVALID;
        }
        let effective = if stream.granule_shift > 0 && stream.granule_shift < 63 {
            let key = granule >> stream.granule_shift;
            let inter = granule & ((1i64 << stream.granule_shift) - 1);
            key + inter
        } else {
            granule
        };
        let adjusted = effective.saturating_sub(stream.granulepos_offset);
        let ticks = (adjusted as i128)
            .saturating_mul(CLOCK_FREQ as i128)
            / (self.rate as i128);
        VLC_TICK_0.saturating_add(ticks as i64)
    }

    fn get_keyframe_granule(&self, stream: &LogicalStream, granule: i64) -> i64 {
        if granule < 0 {
            return -1;
        }
        if stream.granule_shift > 0 && stream.granule_shift < 63 {
            let mask = !((1i64 << stream.granule_shift) - 1);
            granule & mask
        } else {
            granule
        }
    }

    fn is_key_frame(&self, _stream: &LogicalStream, packet: &OggPacket) -> bool {
        !packet.data.is_empty()
    }

    fn get_bounds_using_skeleton_index(
        &self,
        _stream: &LogicalStream,
        _time: VlcTick,
        _lower: &mut i64,
        _upper: &mut i64,
    ) -> bool {
        false
    }
}

// ============================================================================
// Index entries (`oggseek_index_entries_free`, `OggSeek_IndexAdd`, `OggSeekIndexFind`)
// ============================================================================

/// Clears all entries in a stream's seek index (`oggseek_index_entries_free`).
pub fn oggseek_index_entries_free(stream: &mut LogicalStream) {
    stream.idx.clear();
}

fn index_entry_new(timestamp: VlcTick, pagepos: i64) -> Option<OggSeekIndexEntry> {
    if timestamp == VLC_TICK_INVALID || pagepos < 1 {
        return None;
    }
    Some(OggSeekIndexEntry {
        value: timestamp,
        pagepos,
    })
}

/// Inserts an entry into the stream's index sorted ascending by `pagepos`
/// (`OggSeek_IndexAdd`). Returns `None` if `pagepos` is already present or invalid.
pub fn oggseek_index_add(
    stream: &mut LogicalStream,
    timestamp: VlcTick,
    pagepos: i64,
) -> Option<&OggSeekIndexEntry> {
    let mut insert_pos = stream.idx.len();
    for (idx, entry) in stream.idx.iter().enumerate() {
        if entry.pagepos >= pagepos {
            if entry.pagepos == pagepos {
                return None;
            }
            insert_pos = idx;
            break;
        }
    }

    let entry = index_entry_new(timestamp, pagepos)?;
    stream.idx.insert(insert_pos, entry);
    stream.idx.get(insert_pos)
}

/// Finds bounding page offsets around `timestamp` in the stream's index (`OggSeekIndexFind`).
///
/// Mirrors C semantics: when matched on the last entry, `pos_upper` is left untouched;
/// when matched before the final entry, `pos_upper` is set to the next entry's `pagepos`.
pub fn oggseek_index_find(
    stream: &LogicalStream,
    timestamp: VlcTick,
    pos_lower: &mut i64,
    pos_upper: &mut i64,
    lower_timestamp: &mut VlcTick,
) -> bool {
    let len = stream.idx.len();
    for (i, entry) in stream.idx.iter().enumerate() {
        if entry.value <= timestamp {
            if i + 1 == len {
                *pos_lower = entry.pagepos;
                *lower_timestamp = entry.value;
                return true;
            }
            if stream.idx[i + 1].value > timestamp {
                *pos_lower = entry.pagepos;
                *lower_timestamp = entry.value;
                *pos_upper = stream.idx[i + 1].pagepos;
                return true;
            }
        }
    }
    false
}

// ============================================================================
// Private helpers (`seek_byte`, `get_data`, `update_page_type`, ...)
// ============================================================================

fn seek_byte(state: &mut OggDemuxState, io: &mut dyn OggSeekStream, pos: i64) {
    if pos >= 0 && io.seek(pos as u64).is_ok() {
        state.oy.reset();
        state.input_position = pos;
        state.page_waiting = false;
    }
}

fn get_data(
    state: &mut OggDemuxState,
    io: &mut dyn OggSeekStream,
    mut bytes_to_read: i64,
) -> i64 {
    if state.total_bytes > 0 && state.input_position + bytes_to_read > state.total_bytes {
        bytes_to_read = state.total_bytes - state.input_position;
        if bytes_to_read <= 0 {
            return 0;
        }
    }

    if bytes_to_read <= 0 {
        return 0;
    }

    bytes_to_read = bytes_to_read.min(i32::MAX as i64);

    seek_byte(state, io, state.input_position);

    let buf = state.oy.buffer(bytes_to_read as usize);
    let read_bytes = io.read(buf);
    state.oy.wrote(read_bytes);
    read_bytes as i64
}

fn update_page_type(stream: &mut LogicalStream, granule: i64) {
    if granule == 0 {
        stream.page_type = OggPageType::Header;
    } else if stream.page_type == OggPageType::Header {
        stream.page_type = OggPageType::First;
    } else {
        stream.page_type = OggPageType::Other;
    }
}

fn find_first_page_granule(
    state: &mut OggDemuxState,
    stream: &mut LogicalStream,
    io: &mut dyn OggSeekStream,
    pos1: i64,
    mut pos2: i64,
    granulepos: &mut i64,
) -> i64 {
    *granulepos = -1;
    let mut bytes_to_read = pos2 - pos1 + 1;

    seek_byte(state, io, pos1);

    if bytes_to_read > OGGSEEK_BYTES_TO_READ as i64 {
        bytes_to_read = OGGSEEK_BYTES_TO_READ as i64;
    }

    loop {
        if state.input_position >= pos2 {
            return -1;
        }

        let bytes_read = get_data(state, io, bytes_to_read);
        if bytes_read == 0 {
            return -1;
        }

        bytes_to_read = OGGSEEK_BYTES_TO_READ as i64;

        match state.oy.pageseek() {
            PageSeekResult::Skipped(skipped) => {
                // Found a page or skipped non-Ogg bytes; advance to sync point.
                state.input_position += skipped as i64;
                continue;
            }
            PageSeekResult::Found { page, .. } => {
                state.current_page = Some(page);
                break;
            }
            PageSeekResult::NeedMoreData => {
                if state.oy.starts_with_oggs() {
                    break;
                }
                state.input_position += bytes_read;
            }
        }
    }

    seek_byte(state, io, state.input_position);
    stream.os.reset();

    // Prevent reading the whole file if stream is gone.
    if pos2 > state.input_position + OGGSEEK_SERIALNO_MAX_LOOKUP_BYTES as i64 {
        pos2 = state.input_position + OGGSEEK_SERIALNO_MAX_LOOKUP_BYTES as i64;
    }

    loop {
        if state.input_position >= pos2 {
            return state.input_position;
        }

        state.page_waiting = false;

        let page_bytes = oggseek_read_page(state, io);
        if page_bytes == 0 {
            return state.input_position;
        }

        let Some(page) = state.current_page.as_ref() else {
            return state.input_position;
        };

        if stream.os.pagein(page).is_err() {
            state.input_position += page_bytes;
            continue;
        }

        let gp = page.granulepos();
        if gp <= 0 {
            update_page_type(stream, gp);
            state.input_position += page_bytes;
            continue;
        }

        let mut packets_checked = 0i64;
        while stream.os.packetout().is_some() {
            packets_checked += 1;
        }

        if packets_checked > 0 {
            *granulepos = gp;
            return state.input_position;
        }

        state.input_position += page_bytes;
    }
}

fn ogg_seek_to_packet(
    state: &mut OggDemuxState,
    stream: &mut LogicalStream,
    codec_ops: &dyn OggCodecOps,
    granulepos: i64,
    lastpacketcoords: &mut PacketStartCoordinates,
    exact: bool,
) -> bool {
    let Some(page) = state.current_page.as_ref() else {
        return false;
    };
    if stream.os.pagein(page).is_err() {
        return false;
    }

    state.page_waiting = true;

    let page_gp = page.granulepos();
    let page_pageno = page.pageno();
    let page_continued = page.continued();

    update_page_type(stream, page_gp);

    let target_frame = codec_ops.get_keyframe_granule(stream, granulepos);
    let frame = codec_ops.get_keyframe_granule(stream, page_gp);

    if !page_continued {
        lastpacketcoords.pageno = page_pageno;
        lastpacketcoords.pos = state.input_position;
        lastpacketcoords.skip = 0;
    }

    if exact && frame > target_frame {
        while stream.os.packetout().is_some() {}
        state.page_waiting = false;
        return false;
    }

    let mut i: i64 = 0;
    while let Some(op) = stream.os.packetpeek().cloned() {
        if (!exact || target_frame == frame) && codec_ops.is_key_frame(stream, &op) {
            if i != 0 {
                lastpacketcoords.pageno = page_pageno;
                lastpacketcoords.pos = state.input_position;
                lastpacketcoords.skip = i;
            }
            return true;
        }

        lastpacketcoords.pageno = page_pageno;
        lastpacketcoords.pos = state.input_position;
        lastpacketcoords.skip = i + 1;
        i += 1;
        let _ = stream.os.packetout();
    }

    false
}

fn ogg_forward_seek_to_frame(
    state: &mut OggDemuxState,
    stream: &mut LogicalStream,
    io: &mut dyn OggSeekStream,
    codec_ops: &dyn OggCodecOps,
    pos1: i64,
    pos2: i64,
    granulepos: i64,
    fastseek: bool,
) -> i64 {
    let mut bytes_to_read = pos2 - pos1 + 1;
    seek_byte(state, io, pos1);
    if bytes_to_read > OGGSEEK_BYTES_TO_READ as i64 {
        bytes_to_read = OGGSEEK_BYTES_TO_READ as i64;
    }

    loop {
        if state.input_position >= pos2 {
            return SEGMENT_NOT_FOUND;
        }

        let bytes_read = get_data(state, io, bytes_to_read);
        if bytes_read == 0 {
            return SEGMENT_NOT_FOUND;
        }

        bytes_to_read = OGGSEEK_BYTES_TO_READ as i64;

        match state.oy.pageseek() {
            PageSeekResult::Skipped(skipped) => {
                state.input_position += skipped as i64;
                continue;
            }
            PageSeekResult::Found { page, .. } => {
                state.current_page = Some(page);
                break;
            }
            PageSeekResult::NeedMoreData => {
                if state.oy.starts_with_oggs() {
                    break;
                }
                state.input_position += bytes_read;
            }
        }
    }

    seek_byte(state, io, state.input_position);
    stream.os.reset();
    while stream.os.packetout().is_some() {}

    let mut lastpacket = PacketStartCoordinates::default();

    loop {
        if state.input_position >= pos2 {
            break;
        }

        state.page_waiting = false;

        let result = oggseek_read_page(state, io);
        if result == 0 {
            break;
        }

        let serial_matches = state
            .current_page
            .as_ref()
            .is_some_and(|p| p.serialno() == stream.os.serialno);

        if !serial_matches {
            state.input_position += result;
            continue;
        }

        if ogg_seek_to_packet(
            state,
            stream,
            codec_ops,
            granulepos,
            &mut lastpacket,
            fastseek,
        ) {
            state.input_position = lastpacket.pos;
            stream.skip_frames = 0;
            return state.input_position;
        }

        state.input_position += result;
    }

    SEGMENT_NOT_FOUND
}

fn ogg_backward_seek_to_frame(
    state: &mut OggDemuxState,
    stream: &mut LogicalStream,
    io: &mut dyn OggSeekStream,
    codec_ops: &dyn OggCodecOps,
    mut pos1: i64,
    pos2: i64,
    granulepos: i64,
) -> i64 {
    let offset = (1 + ((pos2 - pos1) >> 1)).max(OGGSEEK_BYTES_TO_READ as i64);

    loop {
        let result = ogg_forward_seek_to_frame(
            state, stream, io, codec_ops, pos1, pos2, granulepos, true,
        );

        if result == SEGMENT_NOT_FOUND && pos1 > stream.data_start {
            pos1 = stream.data_start.max(pos1 - offset);
            continue;
        }

        return result;
    }
}

#[derive(Debug, Clone, Copy)]
struct BisectPoint {
    pos: i64,
    timestamp: VlcTick,
    granule: i64,
}

fn ogg_bisect_search_by_time(
    state: &mut OggDemuxState,
    stream: &mut LogicalStream,
    io: &mut dyn OggSeekStream,
    codec_ops: &dyn OggCodecOps,
    targettime: VlcTick,
    pos_lower: i64,
    pos_upper: i64,
    seek_time: &mut i64,
) -> i64 {
    let mut bestlower = BisectPoint {
        pos: stream.data_start,
        timestamp: VLC_TICK_INVALID,
        granule: -1,
    };
    let mut current = BisectPoint {
        pos: -1,
        timestamp: VLC_TICK_INVALID,
        granule: -1,
    };
    let mut lowestupper = BisectPoint {
        pos: -1,
        timestamp: VLC_TICK_INVALID,
        granule: -1,
    };

    let pos_lower = pos_lower.max(stream.data_start);
    let mut pos_upper = pos_upper.min(state.total_bytes);
    if pos_upper < 0 {
        pos_upper = state.total_bytes;
    }

    let mut start_pos = pos_lower;
    let mut end_pos = pos_upper;

    let mut segsize = (end_pos - start_pos + 1) >> 1;
    start_pos += segsize;

    // Check lowest possible bound that will never be checked in bisection.
    current.pos = find_first_page_granule(
        state,
        stream,
        io,
        pos_lower,
        (start_pos + PAGE_HEADER_BYTES as i64).min(end_pos),
        &mut current.granule,
    );
    if current.granule != -1 {
        current.timestamp =
            codec_ops.granule_to_time(stream, current.granule, !stream.contiguous, false);
        if current.timestamp <= targettime {
            bestlower = current;
        } else {
            lowestupper = current;
        }
    }

    loop {
        start_pos = start_pos.max(pos_lower);
        end_pos = end_pos.min(pos_upper);

        if start_pos >= end_pos {
            if start_pos == pos_lower {
                return start_pos;
            }
            return -1;
        }

        current.pos = find_first_page_granule(
            state,
            stream,
            io,
            start_pos,
            end_pos,
            &mut current.granule,
        );
        current.timestamp =
            codec_ops.granule_to_time(stream, current.granule, !stream.contiguous, false);

        if current.timestamp == VLC_TICK_INVALID && current.granule > 0 {
            return -1;
        } else if current.timestamp < 0 {
            // Due to preskip with some codecs.
            current.timestamp = 0;
        }

        if current.pos != -1 && current.granule != -1 {
            if current.timestamp <= targettime {
                if current.timestamp > bestlower.timestamp {
                    bestlower = current;
                }
                start_pos = current.pos;
            } else {
                if lowestupper.timestamp == VLC_TICK_INVALID
                    || current.timestamp < lowestupper.timestamp
                {
                    lowestupper = current;
                }
                start_pos -= segsize;
                end_pos -= segsize;
            }
        } else {
            end_pos -= segsize;
            start_pos -= segsize;
        }

        segsize = (end_pos - start_pos + 1) >> 1;
        start_pos += segsize;

        if segsize <= PAGE_HEADER_BYTES as i64 {
            break;
        }
    }

    if bestlower.granule == -1 {
        if lowestupper.granule == -1 {
            return -1;
        }
        bestlower = lowestupper;
    }

    if stream.oggds {
        let a = ogg_backward_seek_to_frame(
            state,
            stream,
            io,
            codec_ops,
            (bestlower.pos - OGGSEEK_BYTES_TO_READ as i64).max(stream.data_start),
            bestlower.pos,
            bestlower.granule,
        );
        *seek_time = bestlower.timestamp;
        return a;
    } else if codec_ops.get_keyframe_granule(stream, bestlower.granule) != bestlower.granule {
        let keyframe_granule = codec_ops.get_keyframe_granule(stream, bestlower.granule);
        let io_size = io.size();
        let a = ogg_backward_seek_to_frame(
            state,
            stream,
            io,
            codec_ops,
            (bestlower.pos - OGGSEEK_BYTES_TO_READ as i64).max(stream.data_start),
            io_size,
            keyframe_granule,
        );
        *seek_time =
            codec_ops.granule_to_time(stream, keyframe_granule, !stream.contiguous, false);
        return a;
    }

    *seek_time = bestlower.timestamp;
    bestlower.pos
}

// ============================================================================
// Public functions (`Oggseek_ProbeEnd`, `Oggseek_BlindSeektoAbsoluteTime`, ...)
// ============================================================================

/// Probes the end of the stream to determine total playback duration from the
/// last valid granule position across logical streams (`Oggseek_ProbeEnd`).
pub fn oggseek_probe_end(
    sys: &mut OggDemuxSys,
    io: &mut dyn OggSeekStream,
    codec_ops: &dyn OggCodecOps,
) {
    let mut oy = OggSyncState::new();
    let backup_pos = io.tell();
    let mut upperbound = io.size();
    let mut backoffset: i64 = OGGSEEK_BYTES_TO_READ as i64;

    let lowerbound = (upperbound - (sys.streams.len() as i64) * (MAX_PAGE_SIZE as i64) * 2).max(0);
    let mut startpos = lowerbound.max(upperbound - backoffset);
    let mut pos = startpos;

    if pos < 0 || io.seek(pos as u64).is_err() {
        return;
    }

    while pos >= lowerbound {
        while pos < upperbound {
            if oy.unsynced {
                let _ = oy.pageseek();
            }

            let buf = oy.buffer(OGGSEEK_BYTES_TO_READ);
            let read_len = io.read(buf) as i64;
            if read_len < 1 {
                let _ = io.seek(backup_pos);
                return;
            }
            pos += read_len;
            oy.wrote(read_len as usize);

            while let Some(page) = oy.pageout() {
                let granule = page.granulepos();
                if granule == -1 {
                    continue;
                }
                let serial = page.serialno();
                for stream in &sys.streams {
                    if stream.serial_no != serial {
                        continue;
                    }
                    let length = codec_ops.granule_to_time(
                        stream,
                        granule,
                        !stream.contiguous,
                        false,
                    );
                    if length != VLC_TICK_INVALID {
                        sys.state.length = sys.state.length.max(length - VLC_TICK_0);
                    }
                    break;
                }
            }
        }

        if startpos == lowerbound || sys.state.length != VLC_TICK_INVALID {
            break;
        }

        let next_upperbound = (startpos + MIN_PAGE_SIZE as i64).min(upperbound);

        if backoffset <= MAX_PAGE_SIZE as i64 {
            backoffset <<= 1;
            startpos = upperbound - backoffset;
        } else {
            startpos = upperbound - MAX_PAGE_SIZE as i64;
        }

        upperbound = next_upperbound;
        startpos = startpos.max(lowerbound);
        pos = startpos;

        if pos < 0 || io.seek(pos as u64).is_err() {
            break;
        }
    }

    let _ = io.seek(backup_pos);
}

/// Seeks blindly to an approximate or indexed absolute time (`Oggseek_BlindSeektoAbsoluteTime`).
/// Returns the resolved byte offset or `-1` on failure.
pub fn oggseek_blind_seek_to_absolute_time(
    state: &mut OggDemuxState,
    stream: &mut LogicalStream,
    io: &mut dyn OggSeekStream,
    codec_ops: &dyn OggCodecOps,
    time: VlcTick,
    fastseek: bool,
) -> i64 {
    let mut lowerpos: i64 = -1;
    let mut upperpos: i64 = -1;
    let mut found = false;

    // Search in skeleton.
    let _ = codec_ops.get_bounds_using_skeleton_index(stream, time, &mut lowerpos, &mut upperpos);
    if lowerpos != -1 {
        found = true;
    }

    // Search in our own index.
    let mut foo: VlcTick = VLC_TICK_INVALID;
    if !found && oggseek_index_find(stream, time, &mut lowerpos, &mut upperpos, &mut foo) {
        found = true;
    }

    // Or bisect search.
    if !found && fastseek {
        let mut sync_time: i64 = 0;
        lowerpos = ogg_bisect_search_by_time(
            state,
            stream,
            io,
            codec_ops,
            time,
            stream.data_start,
            state.total_bytes,
            &mut sync_time,
        );
        found = lowerpos != -1;
    }

    if !found {
        return -1;
    }

    if lowerpos < stream.data_start || upperpos > state.total_bytes {
        return -1;
    }

    state.input_position = lowerpos;
    seek_byte(state, io, state.input_position);
    stream.os.reset();

    lowerpos
}

/// Seeks blindly to a normalized file fraction `f` in `[0.0, 1.0]` (`Oggseek_BlindSeektoPosition`).
pub fn oggseek_blind_seek_to_position(
    state: &mut OggDemuxState,
    stream: &mut LogicalStream,
    io: &mut dyn OggSeekStream,
    codec_ops: &dyn OggCodecOps,
    f: f64,
    can_fastseek: bool,
) -> VlcResult<()> {
    let total_size = io.size();
    let startpos = io.tell();
    let mut granule: i64 = -1;

    let pos = find_first_page_granule(
        state,
        stream,
        io,
        ((total_size as f64) * f) as i64,
        total_size,
        &mut granule,
    );

    if granule == -1 {
        let _ = io.seek(startpos);
        return Err(VlcError::Generic(
            "no granule found at target seek position".into(),
        ));
    }

    granule = codec_ops.get_keyframe_granule(stream, granule);

    let _pagepos = if can_fastseek {
        ogg_backward_seek_to_frame(
            state,
            stream,
            io,
            codec_ops,
            (pos - MAX_PAGE_SIZE as i64).max(stream.data_start),
            (pos + MAX_PAGE_SIZE as i64).min(state.total_bytes),
            granule,
        )
    } else {
        let io_size = io.size();
        ogg_forward_seek_to_frame(
            state,
            stream,
            io,
            codec_ops,
            (pos - MIN_PAGE_SIZE as i64).max(stream.data_start),
            io_size,
            granule,
            false,
        )
    };

    Ok(())
}

/// Seeks to `time` using skeleton bounds, keyframe index, and bisection
/// (`Oggseek_SeektoAbsolutetime`), updating the index when appropriate.
pub fn oggseek_seek_to_absolute_time(
    state: &mut OggDemuxState,
    stream: &mut LogicalStream,
    io: &mut dyn OggSeekStream,
    codec_ops: &dyn OggCodecOps,
    time: VlcTick,
) -> i64 {
    let mut offset_lower: i64 = -1;
    let mut offset_upper: i64 = -1;

    if codec_ops.get_bounds_using_skeleton_index(
        stream,
        time,
        &mut offset_lower,
        &mut offset_upper,
    ) {
        if offset_lower == -1 {
            offset_lower = stream.data_start;
        }
        state.input_position = offset_lower;
        seek_byte(state, io, state.input_position);
        stream.os.reset();
        return offset_lower;
    }

    let mut lower_index: VlcTick = 0;
    if !oggseek_index_find(
        stream,
        time,
        &mut offset_lower,
        &mut offset_upper,
        &mut lower_index,
    ) {
        lower_index = 0;
    }

    offset_lower = offset_lower.max(stream.data_start);
    offset_upper = offset_upper.min(state.total_bytes);

    let mut sync_time: i64 = 0;
    let pagepos = ogg_bisect_search_by_time(
        state,
        stream,
        io,
        codec_ops,
        time,
        offset_lower,
        offset_upper,
        &mut sync_time,
    );

    if pagepos >= 0 {
        stream.os.reset();
        state.input_position = pagepos;
        seek_byte(state, io, state.input_position);
    }

    let index_interval: VlcTick = if state.length != VLC_TICK_INVALID {
        let secs = sec_from_vlc_tick(state.length).max(0) as f64;
        vlc_tick_from_sec((secs.sqrt() / 2.0).ceil() as i64)
    } else {
        vlc_tick_from_sec(5)
    };

    if pagepos >= stream.data_start && (sync_time - lower_index >= index_interval) {
        let _ = oggseek_index_add(stream, sync_time, pagepos);
    }

    pagepos
}

/// Reads a single full Ogg page from the physical bitstream (`oggseek_read_page`).
///
/// Returns the number of bytes read (`> 0`), or `0` on EOF, already-waiting page,
/// or invalid page framing.
pub fn oggseek_read_page(state: &mut OggDemuxState, io: &mut dyn OggSeekStream) -> i64 {
    let mut header = [0u8; PAGE_HEADER_BYTES + 255];

    let in_pos = io.tell() as i64;
    state.input_position = in_pos;

    if state.page_waiting {
        return 0;
    }

    if io.read(&mut header[..PAGE_HEADER_BYTES]) < PAGE_HEADER_BYTES {
        if in_pos >= 0 {
            let _ = io.seek(in_pos as u64);
        }
        return 0;
    }

    let nsegs = header[PAGE_HEADER_BYTES - 1] as usize;
    let seg_end = PAGE_HEADER_BYTES + nsegs;
    if io.read(&mut header[PAGE_HEADER_BYTES..seg_end]) < nsegs {
        if in_pos >= 0 {
            let _ = io.seek(in_pos as u64);
        }
        return 0;
    }

    let mut page_size = seg_end;
    for &seg_len in &header[PAGE_HEADER_BYTES..seg_end] {
        page_size += seg_len as usize;
    }

    state.oy.reset();

    let body_needed = page_size - seg_end;
    let buf = state.oy.buffer(page_size);
    buf[..seg_end].copy_from_slice(&header[..seg_end]);
    let body_read = io.read(&mut buf[seg_end..page_size]);
    let total_read = body_read + seg_end;
    state.oy.wrote(total_read);

    if body_read < body_needed {
        return 0;
    }

    match state.oy.pageout() {
        Some(page) => {
            state.current_page = Some(page);
            total_read as i64
        }
        None => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_synthetic_ogg_stream(serialno: i32, num_pages: usize, samples_per_page: i64) -> Vec<u8> {
        let mut out = Vec::new();
        for idx in 0..num_pages {
            let header_type = if idx == 0 {
                0x02 // BOS
            } else if idx + 1 == num_pages {
                0x04 // EOS
            } else {
                0x00
            };
            let granule = if idx == 0 {
                0
            } else {
                (idx as i64) * samples_per_page
            };
            let payload = vec![0xA0u8.wrapping_add(idx as u8); 16];
            let page = OggPage::build(
                header_type,
                granule,
                serialno,
                idx as u32,
                &[payload.len() as u8],
                payload,
            )
            .expect("valid synthetic page");
            out.extend_from_slice(&page.header);
            out.extend_from_slice(&page.body);
        }
        out
    }

    #[test]
    fn test_index_add_find_and_free() {
        let mut stream = LogicalStream::new(42);
        assert!(oggseek_index_add(&mut stream, VLC_TICK_INVALID, 100).is_none());
        assert!(oggseek_index_add(&mut stream, vlc_tick_from_sec(1), 0).is_none());

        assert!(oggseek_index_add(&mut stream, vlc_tick_from_sec(5), 5000).is_some());
        assert!(oggseek_index_add(&mut stream, vlc_tick_from_sec(2), 2000).is_some());
        assert!(oggseek_index_add(&mut stream, vlc_tick_from_sec(9), 9000).is_some());
        // Duplicate pagepos must be rejected.
        assert!(oggseek_index_add(&mut stream, vlc_tick_from_sec(3), 2000).is_none());

        let pagepos_order: Vec<i64> = stream.idx.iter().map(|e| e.pagepos).collect();
        assert_eq!(pagepos_order, vec![2000, 5000, 9000]);

        let mut lower = -1;
        let mut upper = -1;
        let mut lower_ts = VLC_TICK_INVALID;
        assert!(oggseek_index_find(
            &stream,
            vlc_tick_from_sec(4),
            &mut lower,
            &mut upper,
            &mut lower_ts,
        ));
        assert_eq!(lower, 2000);
        assert_eq!(upper, 5000);
        assert_eq!(lower_ts, vlc_tick_from_sec(2));

        // Searching past the final entry matches the last entry and preserves `upper`.
        upper = 12345;
        assert!(oggseek_index_find(
            &stream,
            vlc_tick_from_sec(20),
            &mut lower,
            &mut upper,
            &mut lower_ts,
        ));
        assert_eq!(lower, 9000);
        assert_eq!(upper, 12345);
        assert_eq!(lower_ts, vlc_tick_from_sec(9));

        oggseek_index_entries_free(&mut stream);
        assert!(stream.idx.is_empty());
    }

    #[test]
    fn test_read_page_and_stream_packet_assembly() {
        let raw = build_synthetic_ogg_stream(0x1234, 4, 48_000);
        let mut io = MemoryOggStream::new(&raw);
        let mut state = OggDemuxState::new(raw.len() as i64);
        let mut stream = LogicalStream::new(0x1234);

        let mut pages_read = 0usize;
        let mut packets_out = 0usize;
        loop {
            let n = oggseek_read_page(&mut state, &mut io);
            if n == 0 {
                break;
            }
            pages_read += 1;
            let page = state.current_page.as_ref().expect("current_page populated");
            assert_eq!(page.serialno(), 0x1234);
            stream.os.pagein(page).expect("serial matches");
            while stream.os.packetout().is_some() {
                packets_out += 1;
            }
        }
        assert_eq!(pages_read, 4);
        assert_eq!(packets_out, 4);
    }

    #[test]
    fn test_probe_end_and_bisect_seek() {
        // 10 pages @ 48_000 samples/page (48 kHz) => 9 seconds of media after BOS page 0.
        let raw = build_synthetic_ogg_stream(7, 10, 48_000);
        let mut io = MemoryOggStream::new(&raw);
        let mut sys = OggDemuxSys::new(raw.len() as i64);
        sys.streams.push(LogicalStream::new(7));
        let ops = LinearGranuleCodecOps { rate: 48_000 };

        oggseek_probe_end(&mut sys, &mut io, &ops);
        assert_eq!(sys.state.length, vlc_tick_from_sec(9));

        let (state, stream) = sys.split_stream_mut(0).expect("stream 0 exists");
        let target = VLC_TICK_0 + vlc_tick_from_sec(4);
        let seek_pos = oggseek_seek_to_absolute_time(state, stream, &mut io, &ops, target);
        assert!(seek_pos >= 0);

        // Verify the page at `seek_pos` has a granule timestamp <= target.
        let n = oggseek_read_page(state, &mut io);
        assert!(n > 0);
        let page = state.current_page.as_ref().expect("page at seek offset");
        let page_time = ops.granule_to_time(stream, page.granulepos(), false, false);
        assert!(page_time <= target);
    }

    #[test]
    fn test_blind_seek_to_position_and_absolute_time() {
        let raw = build_synthetic_ogg_stream(99, 8, 48_000);
        let mut io = MemoryOggStream::new(&raw);
        let mut state = OggDemuxState::new(raw.len() as i64);
        let mut stream = LogicalStream::new(99);
        let ops = LinearGranuleCodecOps { rate: 48_000 };

        oggseek_blind_seek_to_position(&mut state, &mut stream, &mut io, &ops, 0.5, true)
            .expect("blind seek by position succeeds");

        let pos = oggseek_blind_seek_to_absolute_time(
            &mut state,
            &mut stream,
            &mut io,
            &ops,
            VLC_TICK_0 + vlc_tick_from_sec(3),
            true,
        );
        assert!(pos >= 0);
    }
}
