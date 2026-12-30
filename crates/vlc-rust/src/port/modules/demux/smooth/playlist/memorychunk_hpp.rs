//! Pure-Rust port of `videolan/vlc` `modules/demux/smooth/playlist/MemoryChunk.hpp`.
//!
//! Copyright (C) 2015 - VideoLAN Authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published
//! by the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use crate::prelude::*;

/// Adaptive HTTP chunk classification (`adaptive::http::ChunkType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChunkType {
    Segment,
    Init,
    Index,
    Playlist,
    Key,
}

/// HTTP request outcome status (`adaptive::http::RequestStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RequestStatus {
    #[default]
    Success,
    Redirection,
    Unauthorized,
    NotFound,
    GenericError,
}

/// Byte-range window for an adaptive chunk (`adaptive::http::BytesRange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct BytesRange {
    bytes_start: usize,
    bytes_end: usize,
}

impl BytesRange {
    /// Creates an empty, invalid byte range (`[0, 0)`).
    pub const fn empty() -> Self {
        Self {
            bytes_start: 0,
            bytes_end: 0,
        }
    }

    /// Creates a byte range `[start, end)`.
    pub const fn new(start: usize, end: usize) -> Self {
        Self {
            bytes_start: start,
            bytes_end: end,
        }
    }

    /// Returns `true` when the byte range spans a non-empty or non-zero boundary.
    pub const fn is_valid(&self) -> bool {
        self.bytes_start != self.bytes_end
    }

    /// Returns the inclusive start byte offset.
    pub const fn get_start_byte(&self) -> usize {
        self.bytes_start
    }

    /// Returns the exclusive end byte offset (or `0` if unbounded).
    pub const fn get_end_byte(&self) -> usize {
        self.bytes_end
    }
}

/// Storage identifier for cached adaptive chunks (`adaptive::http::StorageID`).
pub type StorageId = String;

/// Interface implemented by readable adaptive chunk sources (`adaptive::http::ChunkInterface`).
pub trait ChunkInterface {
    fn get_content_type(&self) -> &str;
    fn get_request_status(&self) -> RequestStatus;
    fn read_block(&mut self) -> Option<VlcFrame>;
    fn read(&mut self, to_read: usize) -> Option<VlcFrame>;
    fn has_more_data(&self) -> bool;
    fn get_bytes_read(&self) -> usize;
}

/// Abstract base interface for chunk sources (`adaptive::http::AbstractChunkSource`).
pub trait AbstractChunkSource: ChunkInterface {
    fn get_bytes_range(&self) -> &BytesRange;
    fn get_chunk_type(&self) -> ChunkType;
    fn get_storage_id(&self) -> &str;
    fn recycle(&mut self);
}

/// In-memory adaptive chunk source (`smooth::http::MemoryChunkSource`).
///
/// Wraps a single `VlcFrame` (`block_t`) in memory and exposes incremental
/// (`read`) as well as whole-block (`read_block`) consumption.
#[derive(Debug, Clone)]
pub struct MemoryChunkSource {
    store_id: StorageId,
    chunk_type: ChunkType,
    request_status: RequestStatus,
    content_length: usize,
    bytes_range: BytesRange,
    content_type: String,
    data: Option<VlcFrame>,
    i_read: usize,
}

impl MemoryChunkSource {
    /// Constructs a new `MemoryChunkSource` from a `ChunkType` and optional backing `VlcFrame`.
    pub fn new(chunk_type: ChunkType, block: Option<VlcFrame>) -> Self {
        let content_length = block.as_ref().map_or(0, |b| b.data.len());
        Self {
            store_id: String::new(),
            chunk_type,
            request_status: RequestStatus::Success,
            content_length,
            bytes_range: BytesRange::empty(),
            content_type: String::new(),
            data: block,
            i_read: 0,
        }
    }

    /// Constructs a new `MemoryChunkSource` owning the given `VlcFrame`.
    pub fn from_frame(chunk_type: ChunkType, block: VlcFrame) -> Self {
        Self::new(chunk_type, Some(block))
    }

    /// Returns the total initial byte length of the underlying memory block.
    pub const fn content_length(&self) -> usize {
        self.content_length
    }

    /// Returns the chunk's MIME content type (empty for memory chunks unless set).
    pub fn get_content_type(&self) -> &str {
        &self.content_type
    }

    /// Returns the request status associated with this chunk source.
    pub const fn get_request_status(&self) -> RequestStatus {
        self.request_status
    }

    /// Returns the byte range associated with this chunk source.
    pub const fn get_bytes_range(&self) -> &BytesRange {
        &self.bytes_range
    }

    /// Returns the `ChunkType` passed at construction.
    pub const fn get_chunk_type(&self) -> ChunkType {
        self.chunk_type
    }

    /// Returns the storage identifier of this chunk source.
    pub fn get_storage_id(&self) -> &str {
        &self.store_id
    }

    /// Consumes and returns the remaining unread data as a single `VlcFrame`,
    /// transferring ownership without copying when no partial reads have occurred.
    pub fn read_block(&mut self) -> Option<VlcFrame> {
        let block = self.data.take()?;
        let total = block.data.len();
        if self.i_read == 0 {
            self.i_read = total;
            return Some(block);
        }
        if self.i_read >= total {
            return None;
        }
        let mut remainder = VlcFrame::new(block.data[self.i_read..].to_vec());
        remainder.pts = block.pts;
        remainder.dts = block.dts;
        remainder.length = block.length;
        remainder.flags = block.flags;
        remainder.nb_samples = block.nb_samples;
        self.i_read = total;
        Some(remainder)
    }

    /// Reads up to `to_read` bytes into a newly allocated `VlcFrame`.
    pub fn read(&mut self, to_read: usize) -> Option<VlcFrame> {
        let data = self.data.as_ref()?;
        let remaining = data.data.len().saturating_sub(self.i_read);
        let n = remaining.min(to_read);
        if n == 0 {
            return None;
        }
        let slice = data.data[self.i_read..self.i_read + n].to_vec();
        self.i_read += n;
        Some(VlcFrame::new(slice))
    }

    /// Returns `true` if unread bytes remain in the backing memory block.
    pub fn has_more_data(&self) -> bool {
        self.data
            .as_ref()
            .is_some_and(|b| self.i_read < b.data.len())
    }

    /// Returns the number of bytes read from this source so far.
    pub const fn get_bytes_read(&self) -> usize {
        self.i_read
    }

    /// Releases the backing memory block immediately.
    pub fn recycle(&mut self) {
        self.data = None;
    }
}

impl ChunkInterface for MemoryChunkSource {
    fn get_content_type(&self) -> &str {
        MemoryChunkSource::get_content_type(self)
    }

    fn get_request_status(&self) -> RequestStatus {
        MemoryChunkSource::get_request_status(self)
    }

    fn read_block(&mut self) -> Option<VlcFrame> {
        MemoryChunkSource::read_block(self)
    }

    fn read(&mut self, to_read: usize) -> Option<VlcFrame> {
        MemoryChunkSource::read(self, to_read)
    }

    fn has_more_data(&self) -> bool {
        MemoryChunkSource::has_more_data(self)
    }

    fn get_bytes_read(&self) -> usize {
        MemoryChunkSource::get_bytes_read(self)
    }
}

impl AbstractChunkSource for MemoryChunkSource {
    fn get_bytes_range(&self) -> &BytesRange {
        MemoryChunkSource::get_bytes_range(self)
    }

    fn get_chunk_type(&self) -> ChunkType {
        MemoryChunkSource::get_chunk_type(self)
    }

    fn get_storage_id(&self) -> &str {
        MemoryChunkSource::get_storage_id(self)
    }

    fn recycle(&mut self) {
        MemoryChunkSource::recycle(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_block_transfers_ownership_and_marks_eof() {
        let mut frame = VlcFrame::new(vec![10, 20, 30, 40]);
        frame.pts = vlc_tick_from_ms(500);
        let mut src = MemoryChunkSource::from_frame(ChunkType::Init, frame);

        assert_eq!(src.get_chunk_type(), ChunkType::Init);
        assert_eq!(src.content_length(), 4);
        assert!(src.has_more_data());
        assert_eq!(src.get_bytes_read(), 0);

        let out = src.read_block().expect("expected full block");
        assert_eq!(out.data, vec![10, 20, 30, 40]);
        assert_eq!(out.pts, vlc_tick_from_ms(500));
        assert!(!src.has_more_data());
        assert_eq!(src.get_bytes_read(), 4);
        assert!(src.read_block().is_none());
        assert!(src.read(2).is_none());
    }

    #[test]
    fn incremental_reads_advance_offset_and_clamp_at_end() {
        let frame = VlcFrame::new(b"smooth-init".to_vec());
        let mut src = MemoryChunkSource::from_frame(ChunkType::Segment, frame);

        let first = src.read(6).expect("first slice");
        assert_eq!(first.data, b"smooth");
        assert_eq!(src.get_bytes_read(), 6);
        assert!(src.has_more_data());

        // Zero-byte read returns None without advancing.
        assert!(src.read(0).is_none());
        assert_eq!(src.get_bytes_read(), 6);

        // Requesting more than remaining bytes returns only the tail.
        let tail = src.read(64).expect("tail slice");
        assert_eq!(tail.data, b"-init");
        assert_eq!(src.get_bytes_read(), 11);
        assert!(!src.has_more_data());
        assert!(src.read(1).is_none());
    }

    #[test]
    fn partial_read_then_read_block_returns_remainder() {
        let frame = VlcFrame::new(vec![1, 2, 3, 4, 5]);
        let mut src = MemoryChunkSource::from_frame(ChunkType::Index, frame);

        let head = src.read(2).expect("head");
        assert_eq!(head.data, vec![1, 2]);
        assert_eq!(src.get_bytes_read(), 2);

        let rest = src.read_block().expect("remainder");
        assert_eq!(rest.data, vec![3, 4, 5]);
        assert_eq!(src.get_bytes_read(), 5);
        assert!(!src.has_more_data());
    }

    #[test]
    fn empty_and_recycled_sources_report_no_data() {
        let empty = MemoryChunkSource::new(ChunkType::Playlist, None);
        assert!(!empty.has_more_data());
        assert_eq!(empty.content_length(), 0);
        assert_eq!(empty.get_bytes_read(), 0);

        let mut recycled = MemoryChunkSource::from_frame(ChunkType::Key, VlcFrame::new(vec![9, 8]));
        assert!(recycled.has_more_data());
        AbstractChunkSource::recycle(&mut recycled);
        assert!(!recycled.has_more_data());
        assert!(ChunkInterface::read_block(&mut recycled).is_none());
        assert!(ChunkInterface::read(&mut recycled, 1).is_none());
        assert_eq!(
            ChunkInterface::get_request_status(&recycled),
            RequestStatus::Success
        );
    }
}
