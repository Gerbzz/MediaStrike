//! Pure-Rust port of `modules/demux/smooth/playlist/MemoryChunk.cpp`
//! (with paired declaration from `modules/demux/smooth/playlist/MemoryChunk.hpp`)
//! from `videolan/vlc`.
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2015 - VideoLAN Authors
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Chunk classification mirroring `adaptive::http::ChunkType` from
/// `modules/demux/adaptive/http/Chunk.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChunkType {
    Segment,
    Init,
    Index,
    Playlist,
    Key,
}

/// Common interface mirroring `adaptive::http::ChunkInterface` and
/// `AbstractChunkSource::recycle`.
pub trait ChunkSource {
    fn read_block(&mut self) -> Option<VlcFrame>;
    fn read(&mut self, to_read: usize) -> Option<VlcFrame>;
    fn has_more_data(&self) -> bool;
    fn get_bytes_read(&self) -> usize;
    fn recycle(self)
    where
        Self: Sized;
}

/// In-memory chunk source mirroring `smooth::http::MemoryChunkSource`.
///
/// Wraps an optional [`VlcFrame`] (`block_t`) and supports either transferring
/// ownership of the whole frame via [`MemoryChunkSource::read_block`] or
/// reading slices incrementally via [`MemoryChunkSource::read`].
#[derive(Debug, Clone, PartialEq)]
pub struct MemoryChunkSource {
    chunk_type: ChunkType,
    content_length: usize,
    data: Option<VlcFrame>,
    i_read: usize,
}

impl MemoryChunkSource {
    /// Creates a new `MemoryChunkSource` from a `ChunkType` and optional
    /// [`VlcFrame`] (`block_t *`).
    ///
    /// Mirrors `MemoryChunkSource::MemoryChunkSource(ChunkType t, block_t *block)`.
    pub fn new(chunk_type: ChunkType, block: Option<VlcFrame>) -> Self {
        let content_length = block.as_ref().map_or(0, |b| b.data.len());
        Self {
            chunk_type,
            content_length,
            data: block,
            i_read: 0,
        }
    }

    /// Creates a new `MemoryChunkSource` wrapping a non-null [`VlcFrame`].
    pub fn from_frame(chunk_type: ChunkType, block: VlcFrame) -> Self {
        Self::new(chunk_type, Some(block))
    }

    /// Returns the chunk type passed at construction.
    pub fn chunk_type(&self) -> ChunkType {
        self.chunk_type
    }

    /// Returns the initial buffer byte length captured at construction.
    pub fn content_length(&self) -> usize {
        self.content_length
    }

    /// Mirrors `MemoryChunkSource::hasMoreData() const` (`return i_read > contentLength;`).
    pub fn has_more_data(&self) -> bool {
        self.i_read > self.content_length
    }

    /// Mirrors `MemoryChunkSource::getBytesRead() const`.
    pub fn get_bytes_read(&self) -> usize {
        self.i_read
    }

    /// Mirrors `MemoryChunkSource::recycle()` (`delete this;`), dropping `self`
    /// and releasing any remaining buffered [`VlcFrame`].
    pub fn recycle(self) {
        drop(self);
    }

    /// Mirrors `MemoryChunkSource::readBlock()`.
    ///
    /// Moves ownership of the buffered [`VlcFrame`] to the caller and clears
    /// the internal buffer slot, returning `None` if already consumed or empty.
    pub fn read_block(&mut self) -> Option<VlcFrame> {
        self.data.take()
    }

    /// Mirrors `MemoryChunkSource::read(size_t toread)`.
    ///
    /// Copies up to `to_read` unread bytes into a newly allocated [`VlcFrame`]
    /// and advances `i_read`. Returns `None` when no data remains or `to_read == 0`.
    pub fn read(&mut self, to_read: usize) -> Option<VlcFrame> {
        let data = self.data.as_ref()?;
        let available = data.data.len().saturating_sub(self.i_read);
        let n = available.min(to_read);
        if n > 0 {
            let slice = data.data[self.i_read..self.i_read + n].to_vec();
            self.i_read += n;
            Some(VlcFrame::new(slice))
        } else {
            None
        }
    }
}

impl ChunkSource for MemoryChunkSource {
    fn read_block(&mut self) -> Option<VlcFrame> {
        self.read_block()
    }

    fn read(&mut self, to_read: usize) -> Option<VlcFrame> {
        self.read(to_read)
    }

    fn has_more_data(&self) -> bool {
        self.has_more_data()
    }

    fn get_bytes_read(&self) -> usize {
        self.get_bytes_read()
    }

    fn recycle(self) {
        self.recycle();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_incremental_chunks_and_eof() {
        let frame = VlcFrame::new(vec![10, 20, 30, 40, 50]);
        let mut src = MemoryChunkSource::from_frame(ChunkType::Segment, frame);

        assert_eq!(src.chunk_type(), ChunkType::Segment);
        assert_eq!(src.content_length(), 5);
        assert_eq!(src.get_bytes_read(), 0);
        assert!(!src.has_more_data());

        let first = src.read(2).expect("first read should return 2 bytes");
        assert_eq!(first.data, vec![10, 20]);
        assert_eq!(src.get_bytes_read(), 2);

        assert!(src.read(0).is_none());
        assert_eq!(src.get_bytes_read(), 2);

        let rest = src.read(16).expect("second read should clamp to remaining 3 bytes");
        assert_eq!(rest.data, vec![30, 40, 50]);
        assert_eq!(src.get_bytes_read(), 5);
        assert!(!src.has_more_data());

        assert!(src.read(1).is_none());
        assert_eq!(src.get_bytes_read(), 5);
    }

    #[test]
    fn read_block_transfers_ownership_once() {
        let frame = VlcFrame::new(b"moov".to_vec());
        let mut src = MemoryChunkSource::from_frame(ChunkType::Init, frame);

        let taken = src.read_block().expect("initial read_block should succeed");
        assert_eq!(taken.data, b"moov");
        assert!(src.read_block().is_none());
        assert!(src.read(4).is_none());
        assert_eq!(src.get_bytes_read(), 0);
    }

    #[test]
    fn none_and_empty_frame_edge_cases() {
        let mut empty_opt = MemoryChunkSource::new(ChunkType::Playlist, None);
        assert_eq!(empty_opt.content_length(), 0);
        assert!(!empty_opt.has_more_data());
        assert!(empty_opt.read(8).is_none());
        assert!(empty_opt.read_block().is_none());

        let mut empty_vec = MemoryChunkSource::from_frame(ChunkType::Key, VlcFrame::new(Vec::new()));
        assert_eq!(empty_vec.content_length(), 0);
        assert!(empty_vec.read(4).is_none());
        let taken = empty_vec.read_block().expect("empty frame still owned until taken");
        assert!(taken.data.is_empty());
    }

    #[test]
    fn chunk_source_trait_and_recycle() {
        let mut src = MemoryChunkSource::from_frame(ChunkType::Index, VlcFrame::new(vec![1, 2, 3]));
        let chunk = ChunkSource::read(&mut src, 2).expect("trait read should succeed");
        assert_eq!(chunk.data, vec![1, 2]);
        assert_eq!(ChunkSource::get_bytes_read(&src), 2);
        assert!(!ChunkSource::has_more_data(&src));
        ChunkSource::recycle(src);
    }
}
