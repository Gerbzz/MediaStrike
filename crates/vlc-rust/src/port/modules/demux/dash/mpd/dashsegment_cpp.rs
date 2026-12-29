//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/DASHSegment.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/demux/dash/mpd/DASHSegment.cpp` (and `DASHSegment.h`)
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! This module implements [`DashIndexChunk`] and [`DashIndexSegment`], which handle
//! DASH segment index (`sidx`) chunk downloads: decrypting incoming blocks, parsing
//! MP4 `sidx` boxes on header blocks via [`IndexReader`], and acting as the chunk
//! factory for index segments.

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Frame/block flag marking the first header block of a downloaded chunk
/// (`BLOCK_FLAG_HEADER` / `VLC_FRAME_FLAG_HEADER` from `include/vlc_frame.h`).
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;

/// Byte range requested for a chunk (`adaptive::http::BytesRange`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BytesRange {
    start_byte: u64,
    end_byte: Option<u64>,
    valid: bool,
}

impl BytesRange {
    /// Creates a valid byte range starting at `start_byte` and optionally ending at `end_byte`.
    pub const fn new(start_byte: u64, end_byte: Option<u64>) -> Self {
        Self {
            start_byte,
            end_byte,
            valid: true,
        }
    }

    /// Creates an invalid/unspecified byte range.
    pub const fn invalid() -> Self {
        Self {
            start_byte: 0,
            end_byte: None,
            valid: false,
        }
    }

    /// Returns `true` if this range carries valid byte bounds.
    pub const fn is_valid(&self) -> bool {
        self.valid
    }

    /// Returns the starting byte offset of the range.
    pub const fn start_byte(&self) -> u64 {
        self.start_byte
    }

    /// Returns the optional inclusive/exclusive ending byte offset of the range.
    pub const fn end_byte(&self) -> Option<u64> {
        self.end_byte
    }
}

/// Chunk classification (`adaptive::http::ChunkType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ChunkType {
    Segment,
    Init,
    #[default]
    Index,
    Playlist,
    Key,
}

/// HTTP/transport request status (`adaptive::http::RequestStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RequestStatus {
    #[default]
    Success,
    GenericError,
    NotFound,
    Unauthorized,
    Timeout,
}

/// Abstract chunk data source (`adaptive::http::AbstractChunkSource`).
pub trait ChunkSource {
    fn bytes_range(&self) -> &BytesRange;
    fn chunk_type(&self) -> ChunkType;
    fn content_type(&self) -> &str;
    fn request_status(&self) -> RequestStatus;
    fn read_block(&mut self) -> Option<VlcFrame>;
    fn read(&mut self, size: usize) -> Option<VlcFrame>;
    fn has_more_data(&self) -> bool;
    fn recycle(&mut self);
}

/// In-memory [`ChunkSource`] implementation useful for buffering and testing.
#[derive(Debug, Clone)]
pub struct MemoryChunkSource {
    data: Vec<u8>,
    cursor: usize,
    chunk_type: ChunkType,
    bytes_range: BytesRange,
    content_type: String,
    request_status: RequestStatus,
    recycled: bool,
}

impl MemoryChunkSource {
    /// Creates a new in-memory chunk source.
    pub fn new(
        data: Vec<u8>,
        chunk_type: ChunkType,
        bytes_range: BytesRange,
        content_type: impl Into<String>,
    ) -> Self {
        Self {
            data,
            cursor: 0,
            chunk_type,
            bytes_range,
            content_type: content_type.into(),
            request_status: RequestStatus::Success,
            recycled: false,
        }
    }

    /// Returns whether `recycle()` has been invoked on this source.
    pub fn is_recycled(&self) -> bool {
        self.recycled
    }
}

impl ChunkSource for MemoryChunkSource {
    fn bytes_range(&self) -> &BytesRange {
        &self.bytes_range
    }

    fn chunk_type(&self) -> ChunkType {
        self.chunk_type
    }

    fn content_type(&self) -> &str {
        &self.content_type
    }

    fn request_status(&self) -> RequestStatus {
        self.request_status
    }

    fn read_block(&mut self) -> Option<VlcFrame> {
        if self.cursor >= self.data.len() {
            return None;
        }
        let slice = self.data[self.cursor..].to_vec();
        self.cursor = self.data.len();
        Some(VlcFrame::new(slice))
    }

    fn read(&mut self, size: usize) -> Option<VlcFrame> {
        if self.cursor >= self.data.len() || size == 0 {
            return None;
        }
        let end = self.cursor.saturating_add(size).min(self.data.len());
        let slice = self.data[self.cursor..end].to_vec();
        self.cursor = end;
        Some(VlcFrame::new(slice))
    }

    fn has_more_data(&self) -> bool {
        self.cursor < self.data.len()
    }

    fn recycle(&mut self) {
        self.recycled = true;
    }
}

/// Chunk payload decryptor (`adaptive::encryption::CommonEncryptionSession`).
pub trait Decryptor {
    fn decrypt(&mut self, data: &mut Vec<u8>, is_last: bool) -> VlcResult<()>;
    fn close(&mut self);
}

/// Subsegment split point extracted from an MP4 `sidx` box
/// (`dash::mpd::Representation::SplitPoint`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SplitPoint {
    pub offset: u64,
    pub time: u64,
    pub duration: u64,
}

/// Representation target updated by [`IndexReader`] (`adaptive::playlist::BaseRepresentation`).
pub trait RepresentationTarget {
    fn set_timescale(&mut self, timescale: u64);
    fn split_using_index(&mut self, points: Vec<SplitPoint>);
}

/// Concrete DASH representation recording timescale and split points from index parsing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DashRepresentation {
    pub id: String,
    pub timescale: u64,
    pub split_points: Vec<SplitPoint>,
}

impl DashRepresentation {
    /// Creates a new [`DashRepresentation`] with the given identifier.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            timescale: 0,
            split_points: Vec::new(),
        }
    }
}

impl RepresentationTarget for DashRepresentation {
    fn set_timescale(&mut self, timescale: u64) {
        self.timescale = timescale;
    }

    fn split_using_index(&mut self, points: Vec<SplitPoint>) {
        self.split_points = points;
    }
}

/// MP4 Segment Index (`sidx`) parser (`dash::mp4::IndexReader`).
#[derive(Debug, Clone, Copy, Default)]
pub struct IndexReader;

impl IndexReader {
    /// Creates a new [`IndexReader`].
    pub const fn new() -> Self {
        Self
    }

    /// Parses an MP4 `sidx` box from `block` at `file_offset` and updates `rep`.
    ///
    /// Mirrors `dash::mp4::IndexReader::parseIndex(block_t *, BaseRepresentation *, uint64_t)`.
    pub fn parse_index(
        &self,
        block: &VlcFrame,
        rep: &mut dyn RepresentationTarget,
        file_offset: u64,
    ) -> bool {
        let data = &block.data;
        if data.len() < 8 {
            return false;
        }

        let mut pos: usize = 0;
        while pos + 8 <= data.len() {
            let size32 = u32::from_be_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
            let box_type = [data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]];

            let (box_size, header_len): (usize, usize) = if size32 == 0 {
                (data.len() - pos, 8)
            } else if size32 == 1 {
                if pos + 16 > data.len() {
                    return false;
                }
                let large = u64::from_be_bytes([
                    data[pos + 8],
                    data[pos + 9],
                    data[pos + 10],
                    data[pos + 11],
                    data[pos + 12],
                    data[pos + 13],
                    data[pos + 14],
                    data[pos + 15],
                ]);
                let Ok(sz) = usize::try_from(large) else {
                    return false;
                };
                if sz < 16 || pos.saturating_add(sz) > data.len() {
                    return false;
                }
                (sz, 16)
            } else {
                let sz = size32 as usize;
                if sz < 8 || pos.saturating_add(sz) > data.len() {
                    return false;
                }
                (sz, 8)
            };

            if box_type == *b"sidx" {
                let payload = &data[pos + header_len..pos + box_size];
                return Self::parse_sidx_payload(
                    payload,
                    rep,
                    file_offset,
                    pos as u64,
                    box_size as u64,
                );
            }

            pos = pos.saturating_add(box_size);
        }

        true
    }

    fn parse_sidx_payload(
        payload: &[u8],
        rep: &mut dyn RepresentationTarget,
        file_offset: u64,
        box_pos: u64,
        box_size: u64,
    ) -> bool {
        // FullBox header (version + 3-byte flags) + reference_ID (4) + timescale (4) = 12 bytes
        if payload.len() < 12 {
            return false;
        }
        let version = payload[0];
        let timescale = u32::from_be_bytes([payload[8], payload[9], payload[10], payload[11]]);
        if timescale == 0 {
            return false;
        }

        let mut cursor = 12usize;
        let first_offset: u64 = if version == 0 {
            if payload.len() < cursor + 8 {
                return false;
            }
            // earliest_presentation_time (4 bytes) skipped; first_offset (4 bytes)
            let fo = u32::from_be_bytes([
                payload[cursor + 4],
                payload[cursor + 5],
                payload[cursor + 6],
                payload[cursor + 7],
            ]);
            cursor += 8;
            u64::from(fo)
        } else {
            if payload.len() < cursor + 16 {
                return false;
            }
            // earliest_presentation_time (8 bytes) skipped; first_offset (8 bytes)
            let fo = u64::from_be_bytes([
                payload[cursor + 8],
                payload[cursor + 9],
                payload[cursor + 10],
                payload[cursor + 11],
                payload[cursor + 12],
                payload[cursor + 13],
                payload[cursor + 14],
                payload[cursor + 15],
            ]);
            cursor += 16;
            fo
        };

        // reserved (2 bytes) + reference_count (2 bytes)
        if payload.len() < cursor + 4 {
            return false;
        }
        let reference_count = u16::from_be_bytes([payload[cursor + 2], payload[cursor + 3]]) as usize;
        cursor += 4;

        let needed = reference_count.saturating_mul(12);
        if payload.len() < cursor.saturating_add(needed) {
            return false;
        }

        let mut offset = first_offset
            .saturating_add(file_offset)
            .saturating_add(box_pos)
            .saturating_add(box_size);
        let mut time: u64 = 0;
        let mut split_list = Vec::with_capacity(reference_count);

        for _ in 0..reference_count {
            let word0 = u32::from_be_bytes([
                payload[cursor],
                payload[cursor + 1],
                payload[cursor + 2],
                payload[cursor + 3],
            ]);
            let referenced_size = u64::from(word0 & 0x7FFF_FFFF);
            let subsegment_duration = u64::from(u32::from_be_bytes([
                payload[cursor + 4],
                payload[cursor + 5],
                payload[cursor + 6],
                payload[cursor + 7],
            ]));
            // bytes cursor+8..cursor+12 contain SAP metadata
            cursor += 12;

            split_list.push(SplitPoint {
                offset,
                time,
                duration: subsegment_duration,
            });
            offset = offset.saturating_add(referenced_size);
            time = time.saturating_add(subsegment_duration);
        }

        rep.set_timescale(u64::from(timescale));
        rep.split_using_index(split_list);
        true
    }
}

/// Polymorphic segment chunk operations (`adaptive::playlist::SegmentChunk`).
pub trait SegmentChunkApi {
    fn on_download(&mut self, block: &mut VlcFrame);
    fn read_block(&mut self) -> Option<VlcFrame>;
    fn read(&mut self, size: usize) -> Option<VlcFrame>;
    fn get_start_byte_in_file(&self) -> u64;
    fn get_bytes_read(&self) -> usize;
    fn has_more_data(&self) -> bool;
}

/// Base segment chunk state (`adaptive::playlist::SegmentChunk`).
pub struct SegmentChunk {
    source: Box<dyn ChunkSource>,
    rep: Option<Arc<Mutex<dyn RepresentationTarget>>>,
    decryptor: Option<Box<dyn Decryptor>>,
    bytes_read: usize,
    pub discontinuity: bool,
    pub discontinuity_sequence_number: u64,
    pub sequence: u64,
    pub format: String,
}

impl SegmentChunk {
    /// Creates a new [`SegmentChunk`] wrapping `source` and optional `rep`.
    pub fn new(
        source: Box<dyn ChunkSource>,
        rep: Option<Arc<Mutex<dyn RepresentationTarget>>>,
    ) -> Self {
        Self {
            source,
            rep,
            decryptor: None,
            bytes_read: 0,
            discontinuity: false,
            discontinuity_sequence_number: 0,
            sequence: 0,
            format: String::new(),
        }
    }

    /// Sets or replaces the active decryption session.
    pub fn set_encryption_session(&mut self, decryptor: Option<Box<dyn Decryptor>>) {
        self.decryptor = decryptor;
    }

    /// Decrypts `block` in place if an encryption session is attached.
    pub fn decrypt(&mut self, block: &mut VlcFrame) -> bool {
        let is_last = !self.has_more_data();
        if let Some(session) = self.decryptor.as_mut() {
            if session.decrypt(&mut block.data, is_last).is_err() {
                return false;
            }
            if is_last {
                session.close();
            }
        }
        true
    }

    /// Returns the starting byte offset of this chunk in the underlying file.
    pub fn get_start_byte_in_file(&self) -> u64 {
        let range = self.source.bytes_range();
        if range.is_valid() {
            range.start_byte()
        } else {
            0
        }
    }

    /// Returns the total bytes read so far from this chunk.
    pub fn get_bytes_read(&self) -> usize {
        self.bytes_read
    }

    /// Returns `true` if the underlying source has remaining unread bytes.
    pub fn has_more_data(&self) -> bool {
        self.source.has_more_data()
    }

    /// Returns the source MIME content type.
    pub fn content_type(&self) -> &str {
        self.source.content_type()
    }

    /// Returns the source request status.
    pub fn request_status(&self) -> RequestStatus {
        self.source.request_status()
    }

    /// Returns the associated representation handle, if any.
    pub fn representation(&self) -> Option<&Arc<Mutex<dyn RepresentationTarget>>> {
        self.rep.as_ref()
    }

    /// Reads the next block or `size` bytes from `source`, managing [`BLOCK_FLAG_HEADER`]
    /// and invoking `on_download`.
    fn pull_and_prepare(&mut self, size: usize, is_block: bool) -> Option<VlcFrame> {
        let mut block = if is_block {
            self.source.read_block()
        } else {
            self.source.read(size)
        }?;

        if self.bytes_read == 0 {
            block.flags |= BLOCK_FLAG_HEADER;
        }
        self.bytes_read = self.bytes_read.saturating_add(block.data.len());
        Some(block)
    }
}

impl Drop for SegmentChunk {
    fn drop(&mut self) {
        self.source.recycle();
    }
}

impl SegmentChunkApi for SegmentChunk {
    fn on_download(&mut self, block: &mut VlcFrame) {
        self.decrypt(block);
    }

    fn read_block(&mut self) -> Option<VlcFrame> {
        let mut block = self.pull_and_prepare(0, true)?;
        self.on_download(&mut block);
        block.flags &= !BLOCK_FLAG_HEADER;
        Some(block)
    }

    fn read(&mut self, size: usize) -> Option<VlcFrame> {
        let mut block = self.pull_and_prepare(size, false)?;
        self.on_download(&mut block);
        block.flags &= !BLOCK_FLAG_HEADER;
        Some(block)
    }

    fn get_start_byte_in_file(&self) -> u64 {
        SegmentChunk::get_start_byte_in_file(self)
    }

    fn get_bytes_read(&self) -> usize {
        SegmentChunk::get_bytes_read(self)
    }

    fn has_more_data(&self) -> bool {
        SegmentChunk::has_more_data(self)
    }
}

/// DASH index chunk (`dash::mpd::DashIndexChunk`).
///
/// Decrypts downloaded blocks and, on header blocks with an attached representation,
/// parses the MP4 `sidx` index via [`IndexReader`].
pub struct DashIndexChunk {
    pub chunk: SegmentChunk,
}

impl DashIndexChunk {
    /// Constructs a new [`DashIndexChunk`] (`DashIndexChunk::DashIndexChunk`).
    pub fn new(
        source: Box<dyn ChunkSource>,
        rep: Option<Arc<Mutex<dyn RepresentationTarget>>>,
    ) -> Self {
        Self {
            chunk: SegmentChunk::new(source, rep),
        }
    }

    /// Handles downloaded chunk data (`DashIndexChunk::onDownload`).
    ///
    /// Decrypts the block unconditionally, then if `rep` is present and
    /// `BLOCK_FLAG_HEADER` is set on `block`, parses the index box at
    /// `self.get_start_byte_in_file()`.
    pub fn on_download(&mut self, block: &mut VlcFrame) {
        self.chunk.decrypt(block);

        if (block.flags & BLOCK_FLAG_HEADER) == 0 {
            return;
        }
        let Some(rep_arc) = self.chunk.representation().cloned() else {
            return;
        };

        let start_byte = self.chunk.get_start_byte_in_file();
        if let Ok(mut rep_guard) = rep_arc.lock() {
            let reader = IndexReader::new();
            reader.parse_index(block, &mut *rep_guard, start_byte);
        }
    }

    /// Reads the next full block from the underlying source and runs `on_download`.
    pub fn read_block(&mut self) -> Option<VlcFrame> {
        let mut block = self.chunk.pull_and_prepare(0, true)?;
        self.on_download(&mut block);
        block.flags &= !BLOCK_FLAG_HEADER;
        Some(block)
    }

    /// Reads up to `size` bytes from the underlying source and runs `on_download`.
    pub fn read(&mut self, size: usize) -> Option<VlcFrame> {
        let mut block = self.chunk.pull_and_prepare(size, false)?;
        self.on_download(&mut block);
        block.flags &= !BLOCK_FLAG_HEADER;
        Some(block)
    }

    /// Returns the starting byte offset in the file.
    pub fn get_start_byte_in_file(&self) -> u64 {
        self.chunk.get_start_byte_in_file()
    }

    /// Returns the number of bytes read from this chunk.
    pub fn get_bytes_read(&self) -> usize {
        self.chunk.get_bytes_read()
    }

    /// Returns `true` if more bytes are available in the source.
    pub fn has_more_data(&self) -> bool {
        self.chunk.has_more_data()
    }
}

impl SegmentChunkApi for DashIndexChunk {
    fn on_download(&mut self, block: &mut VlcFrame) {
        DashIndexChunk::on_download(self, block);
    }

    fn read_block(&mut self) -> Option<VlcFrame> {
        DashIndexChunk::read_block(self)
    }

    fn read(&mut self, size: usize) -> Option<VlcFrame> {
        DashIndexChunk::read(self, size)
    }

    fn get_start_byte_in_file(&self) -> u64 {
        DashIndexChunk::get_start_byte_in_file(self)
    }

    fn get_bytes_read(&self) -> usize {
        DashIndexChunk::get_bytes_read(self)
    }

    fn has_more_data(&self) -> bool {
        DashIndexChunk::has_more_data(self)
    }
}

/// DASH index segment (`dash::mpd::DashIndexSegment`).
///
/// Extends `IndexSegment` and acts as a factory creating [`DashIndexChunk`] instances.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DashIndexSegment {
    parent_url: String,
    source_url: String,
    start_byte: usize,
    end_byte: usize,
    pub sequence: u64,
    pub discontinuity_sequence_number: u64,
    pub discontinuity: bool,
    pub start_time: u64,
    pub duration: u64,
    display_time: VlcTick,
}

impl DashIndexSegment {
    /// Constructs a new [`DashIndexSegment`] (`DashIndexSegment::DashIndexSegment`).
    pub fn new(parent_url: impl Into<String>) -> Self {
        Self {
            parent_url: parent_url.into(),
            source_url: String::new(),
            start_byte: 0,
            end_byte: 0,
            sequence: 0,
            discontinuity_sequence_number: 0,
            discontinuity: false,
            start_time: 0,
            duration: 0,
            display_time: VLC_TICK_INVALID,
        }
    }

    /// Returns the parent canonical URL.
    pub fn parent_url(&self) -> &str {
        &self.parent_url
    }

    /// Sets the source URL of this index segment.
    pub fn set_source_url(&mut self, url: impl Into<String>) {
        self.source_url = url.into();
    }

    /// Returns the source URL of this index segment.
    pub fn source_url(&self) -> &str {
        &self.source_url
    }

    /// Sets the byte range `[start, end]` for this index segment.
    pub fn set_byte_range(&mut self, start: usize, end: usize) {
        self.start_byte = start;
        self.end_byte = end;
    }

    /// Returns the configured byte range `(start, end)`.
    pub const fn byte_range(&self) -> (usize, usize) {
        (self.start_byte, self.end_byte)
    }

    /// Sets the segment display timestamp.
    pub fn set_display_time(&mut self, display_time: VlcTick) {
        self.display_time = display_time;
    }

    /// Returns the segment display timestamp.
    pub const fn display_time(&self) -> VlcTick {
        self.display_time
    }

    /// Factory method creating a polymorphic [`SegmentChunkApi`] backed by
    /// [`DashIndexChunk`] (`DashIndexSegment::createChunk`).
    pub fn create_chunk(
        &self,
        source: Box<dyn ChunkSource>,
        rep: Option<Arc<Mutex<dyn RepresentationTarget>>>,
    ) -> Box<dyn SegmentChunkApi> {
        Box::new(self.create_index_chunk(source, rep))
    }

    /// Typed factory helper returning a concrete [`DashIndexChunk`].
    pub fn create_index_chunk(
        &self,
        source: Box<dyn ChunkSource>,
        rep: Option<Arc<Mutex<dyn RepresentationTarget>>>,
    ) -> DashIndexChunk {
        DashIndexChunk::new(source, rep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct XorDecryptor {
        key: u8,
        closed: Arc<Mutex<bool>>,
    }

    impl Decryptor for XorDecryptor {
        fn decrypt(&mut self, data: &mut Vec<u8>, _is_last: bool) -> VlcResult<()> {
            for b in data.iter_mut() {
                *b ^= self.key;
            }
            Ok(())
        }

        fn close(&mut self) {
            if let Ok(mut guard) = self.closed.lock() {
                *guard = true;
            }
        }
    }

    fn build_sidx_v0_box(
        timescale: u32,
        first_offset: u32,
        entries: &[(u32, u32)],
    ) -> Vec<u8> {
        let total_size = 8 + 4 + 4 + 4 + 8 + 4 + entries.len() * 12;
        let mut buf = Vec::with_capacity(total_size);
        buf.extend_from_slice(&(total_size as u32).to_be_bytes());
        buf.extend_from_slice(b"sidx");
        buf.push(0); // version 0
        buf.extend_from_slice(&[0, 0, 0]); // flags
        buf.extend_from_slice(&1u32.to_be_bytes()); // reference_ID
        buf.extend_from_slice(&timescale.to_be_bytes());
        buf.extend_from_slice(&0u32.to_be_bytes()); // earliest_presentation_time
        buf.extend_from_slice(&first_offset.to_be_bytes());
        buf.extend_from_slice(&0u16.to_be_bytes()); // reserved
        buf.extend_from_slice(&(entries.len() as u16).to_be_bytes());
        for &(ref_size, dur) in entries {
            buf.extend_from_slice(&(ref_size & 0x7FFF_FFFF).to_be_bytes());
            buf.extend_from_slice(&dur.to_be_bytes());
            buf.extend_from_slice(&0x8000_0000u32.to_be_bytes());
        }
        buf
    }

    fn build_sidx_v1_box(
        timescale: u32,
        first_offset: u64,
        entries: &[(u32, u32)],
    ) -> Vec<u8> {
        let total_size = 8 + 4 + 4 + 4 + 16 + 4 + entries.len() * 12;
        let mut buf = Vec::with_capacity(total_size);
        buf.extend_from_slice(&(total_size as u32).to_be_bytes());
        buf.extend_from_slice(b"sidx");
        buf.push(1); // version 1
        buf.extend_from_slice(&[0, 0, 0]); // flags
        buf.extend_from_slice(&2u32.to_be_bytes()); // reference_ID
        buf.extend_from_slice(&timescale.to_be_bytes());
        buf.extend_from_slice(&0u64.to_be_bytes()); // earliest_presentation_time
        buf.extend_from_slice(&first_offset.to_be_bytes());
        buf.extend_from_slice(&0u16.to_be_bytes()); // reserved
        buf.extend_from_slice(&(entries.len() as u16).to_be_bytes());
        for &(ref_size, dur) in entries {
            buf.extend_from_slice(&(ref_size & 0x7FFF_FFFF).to_be_bytes());
            buf.extend_from_slice(&dur.to_be_bytes());
            buf.extend_from_slice(&0u32.to_be_bytes());
        }
        buf
    }

    #[test]
    fn test_dash_index_segment_factory_creates_chunk() {
        let mut segment = DashIndexSegment::new("https://cdn.example.invalid/live/");
        segment.set_source_url("init.mp4");
        segment.set_byte_range(100, 499);
        segment.set_display_time(vlc_tick_from_sec(2));

        assert_eq!(segment.parent_url(), "https://cdn.example.invalid/live/");
        assert_eq!(segment.source_url(), "init.mp4");
        assert_eq!(segment.byte_range(), (100, 499));
        assert_eq!(segment.display_time(), vlc_tick_from_sec(2));

        let source = Box::new(MemoryChunkSource::new(
            vec![1, 2, 3, 4],
            ChunkType::Index,
            BytesRange::new(100, Some(499)),
            "video/mp4",
        ));
        let chunk = segment.create_chunk(source, None);
        assert_eq!(chunk.get_start_byte_in_file(), 100);
        assert_eq!(chunk.get_bytes_read(), 0);
        assert!(chunk.has_more_data());
    }

    #[test]
    fn test_on_download_parses_sidx_on_header_block() {
        let mut payload = Vec::new();
        // Prepend a 16-byte dummy 'ftyp' box before 'sidx'
        payload.extend_from_slice(&16u32.to_be_bytes());
        payload.extend_from_slice(b"ftyp");
        payload.extend_from_slice(b"isom\x00\x00\x02\x00");

        let sidx = build_sidx_v0_box(90_000, 64, &[(1000, 90_000), (2000, 180_000)]);
        let sidx_len = sidx.len() as u64;
        payload.extend_from_slice(&sidx);

        let rep = Arc::new(Mutex::new(DashRepresentation::new("video-1080p")));
        let rep_trait: Arc<Mutex<dyn RepresentationTarget>> = rep.clone();
        let source = Box::new(MemoryChunkSource::new(
            payload,
            ChunkType::Index,
            BytesRange::new(128, Some(1023)),
            "video/mp4",
        ));

        let segment = DashIndexSegment::new("https://cdn.example.invalid/");
        let mut chunk = segment.create_chunk(source, Some(rep_trait));
        let frame = chunk.read_block().expect("expected header block");

        // BLOCK_FLAG_HEADER is cleared after on_download runs
        assert_eq!(frame.flags & BLOCK_FLAG_HEADER, 0);
        assert!(!chunk.has_more_data());

        let rep_guard = rep.lock().unwrap();
        assert_eq!(rep_guard.timescale, 90_000);
        assert_eq!(
            rep_guard.split_points,
            vec![
                SplitPoint {
                    offset: 64 + 128 + 16 + sidx_len,
                    time: 0,
                    duration: 90_000,
                },
                SplitPoint {
                    offset: 64 + 128 + 16 + sidx_len + 1000,
                    time: 90_000,
                    duration: 180_000,
                },
            ]
        );
    }

    #[test]
    fn test_on_download_skips_non_header_or_missing_rep() {
        let sidx = build_sidx_v0_box(48_000, 0, &[(512, 48_000)]);
        let rep = Arc::new(Mutex::new(DashRepresentation::new("audio-aac")));
        let rep_trait: Arc<Mutex<dyn RepresentationTarget>> = rep.clone();

        let source = Box::new(MemoryChunkSource::new(
            Vec::new(),
            ChunkType::Index,
            BytesRange::invalid(),
            "audio/mp4",
        ));
        let mut chunk = DashIndexChunk::new(source, Some(rep_trait));

        // Missing BLOCK_FLAG_HEADER should return without touching representation.
        let mut non_header = VlcFrame::new(sidx.clone());
        chunk.on_download(&mut non_header);
        {
            let rep_guard = rep.lock().unwrap();
            assert_eq!(rep_guard.timescale, 0);
            assert!(rep_guard.split_points.is_empty());
        }

        // Missing representation should also return cleanly without error.
        let source_no_rep = Box::new(MemoryChunkSource::new(
            Vec::new(),
            ChunkType::Index,
            BytesRange::invalid(),
            "audio/mp4",
        ));
        let mut chunk_no_rep = DashIndexChunk::new(source_no_rep, None);
        let mut header_frame = VlcFrame::new(sidx);
        header_frame.flags |= BLOCK_FLAG_HEADER;
        chunk_no_rep.on_download(&mut header_frame);
        assert_eq!(chunk_no_rep.get_start_byte_in_file(), 0);
    }

    #[test]
    fn test_on_download_decrypts_before_parsing_sidx_v1() {
        let mut sidx_v1 = build_sidx_v1_box(1_000, 4096, &[(750, 250)]);
        let sidx_len = sidx_v1.len() as u64;
        let xor_key = 0x5Au8;
        for byte in &mut sidx_v1 {
            *byte ^= xor_key;
        }

        let closed = Arc::new(Mutex::new(false));
        let decryptor = Box::new(XorDecryptor {
            key: xor_key,
            closed: closed.clone(),
        });

        let rep = Arc::new(Mutex::new(DashRepresentation::new("v1-stream")));
        let rep_trait: Arc<Mutex<dyn RepresentationTarget>> = rep.clone();
        let source = Box::new(MemoryChunkSource::new(
            sidx_v1,
            ChunkType::Index,
            BytesRange::new(200, None),
            "video/mp4",
        ));

        let mut chunk = DashIndexChunk::new(source, Some(rep_trait));
        chunk.chunk.set_encryption_session(Some(decryptor));

        let _frame = chunk.read_block().expect("expected decrypted block");
        assert!(*closed.lock().unwrap());

        let rep_guard = rep.lock().unwrap();
        assert_eq!(rep_guard.timescale, 1_000);
        assert_eq!(
            rep_guard.split_points,
            vec![SplitPoint {
                offset: 4096 + 200 + sidx_len,
                time: 0,
                duration: 250,
            }]
        );
    }
}
