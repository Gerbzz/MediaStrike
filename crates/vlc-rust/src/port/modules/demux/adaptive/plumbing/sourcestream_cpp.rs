//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/plumbing/SourceStream.cpp`
//! (and its paired class declarations in `SourceStream.hpp`).
//!
//! Copyright © 2015 - VideoLAN and VLC Authors
//!
//! Upstream provenance: `videolan/vlc` `modules/demux/adaptive/plumbing/SourceStream.cpp`,
//! licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) / GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`).

use std::collections::VecDeque;
use std::io;

use crate::prelude::*;

/// Default PTS delay reported by `STREAM_GET_PTS_DELAY` (`DEFAULT_PTS_DELAY` in `vlc_config.h`).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Block source interface mirroring `adaptive::BlockStreamInterface`.
pub trait BlockStreamInterface {
    /// Reads and returns the next block from the upstream chunk stream, or `None` on EOF.
    fn read_next_block(&mut self) -> Option<VlcFrame>;
}

impl<T: BlockStreamInterface + ?Sized> BlockStreamInterface for Box<T> {
    fn read_next_block(&mut self) -> Option<VlcFrame> {
        (**self).read_next_block()
    }
}

/// Stream control query codes handled by `AbstractChunksSourceStream::control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum StreamQuery {
    /// `STREAM_GET_SIZE`
    GetSize,
    /// `STREAM_CAN_SEEK`
    CanSeek,
    /// `STREAM_CAN_FASTSEEK`
    CanFastSeek,
    /// `STREAM_CAN_PAUSE`
    CanPause,
    /// `STREAM_CAN_CONTROL_PACE`
    CanControlPace,
    /// `STREAM_GET_PTS_DELAY`
    GetPtsDelay,
    /// Any other unhandled `STREAM_*` query code.
    Other(i32),
}

/// Typed reply returned by `AbstractChunksSourceStream::control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlReply {
    Size(u64),
    Bool(bool),
    PtsDelay(VlcTick),
}

/// Abstract stream interface mirroring `adaptive::AbstractSourceStream`.
pub trait AbstractSourceStream {
    /// Resets stream position, buffered state, and EOF flag.
    fn reset(&mut self);

    /// Peeks up to `size` bytes at the current stream position without advancing it.
    fn peek(&mut self, size: usize) -> &[u8];

    /// Reads up to `size` bytes into `buf` (or skips `size` bytes when `buf` is `None`).
    fn read(&mut self, buf: Option<&mut [u8]>, size: usize) -> usize;

    /// Seeks to absolute byte offset `pos`.
    fn seek(&mut self, pos: u64) -> VlcResult<()>;

    /// Handles a VLC `stream_t` control query.
    fn control(&self, query: StreamQuery) -> VlcResult<StreamControlReply>;

    /// Returns `true` once upstream has reached EOF.
    fn is_eof(&self) -> bool;

    /// Creates a `stream_t`-like view bound to this source stream (`makeStream`).
    fn make_stream(&mut self) -> SourceStreamView<'_, Self> {
        SourceStreamView { inner: self }
    }
}

/// Stream adapter handle produced by `AbstractSourceStream::make_stream`,
/// mirroring the `stream_t *` callback dispatch in `AbstractChunksSourceStream::makeStream`.
pub struct SourceStreamView<'a, T: AbstractSourceStream + ?Sized> {
    inner: &'a mut T,
}

impl<'a, T: AbstractSourceStream + ?Sized> SourceStreamView<'a, T> {
    pub fn read_bytes(&mut self, buf: &mut [u8]) -> usize {
        let len = buf.len();
        self.inner.read(Some(buf), len)
    }

    pub fn skip_bytes(&mut self, size: usize) -> usize {
        self.inner.read(None, size)
    }

    pub fn peek(&mut self, size: usize) -> &[u8] {
        self.inner.peek(size)
    }

    pub fn seek(&mut self, pos: u64) -> VlcResult<()> {
        self.inner.seek(pos)
    }

    pub fn control(&self, query: StreamQuery) -> VlcResult<StreamControlReply> {
        self.inner.control(query)
    }

    pub fn reset(&mut self) {
        self.inner.reset();
    }

    pub fn is_eof(&self) -> bool {
        self.inner.is_eof()
    }
}

impl<T: AbstractSourceStream + ?Sized> io::Read for SourceStreamView<'_, T> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let len = buf.len();
        Ok(self.inner.read(Some(buf), len))
    }
}

/// Shared base state for chunk-backed streams (`adaptive::AbstractChunksSourceStream`).
#[derive(Debug)]
pub struct AbstractChunksSourceStream<S: BlockStreamInterface> {
    b_eof: bool,
    source: S,
}

impl<S: BlockStreamInterface> AbstractChunksSourceStream<S> {
    pub fn new(source: S) -> Self {
        Self {
            b_eof: false,
            source,
        }
    }

    pub fn reset(&mut self) {
        self.b_eof = false;
    }

    pub fn is_eof(&self) -> bool {
        self.b_eof
    }

    pub fn set_eof(&mut self, eof: bool) {
        self.b_eof = eof;
    }

    pub fn source(&self) -> &S {
        &self.source
    }

    pub fn source_mut(&mut self) -> &mut S {
        &mut self.source
    }

    pub fn into_source(self) -> S {
        self.source
    }

    /// Mirrors `AbstractChunksSourceStream::control_Callback`.
    pub fn control(&self, query: StreamQuery) -> VlcResult<StreamControlReply> {
        match query {
            StreamQuery::GetSize => Ok(StreamControlReply::Size(0)),
            StreamQuery::CanSeek
            | StreamQuery::CanFastSeek
            | StreamQuery::CanPause
            | StreamQuery::CanControlPace => Ok(StreamControlReply::Bool(false)),
            StreamQuery::GetPtsDelay => Ok(StreamControlReply::PtsDelay(DEFAULT_PTS_DELAY)),
            StreamQuery::Other(code) => Err(VlcError::Generic(format!(
                "unsupported stream control query: {code}"
            ))),
        }
    }
}

/// Safe pure-Rust equivalent of VLC's `block_bytestream_t` queue used by `BufferedChunksSourceStream`.
#[derive(Debug, Clone, Default)]
pub struct BlockBytestream {
    blocks: VecDeque<VlcFrame>,
    block_offset: usize,
    total_remaining: usize,
}

impl BlockBytestream {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `block_BytestreamEmpty`.
    pub fn empty(&mut self) {
        self.blocks.clear();
        self.block_offset = 0;
        self.total_remaining = 0;
    }

    /// Mirrors `block_BytestreamPush`.
    pub fn push(&mut self, block: VlcFrame) {
        if !block.data.is_empty() {
            self.total_remaining += block.data.len();
            self.blocks.push_back(block);
        }
    }

    /// Mirrors `block_BytestreamRemaining`.
    pub fn remaining(&self) -> usize {
        self.total_remaining
    }

    /// Mirrors `block_PeekOffsetBytes`.
    pub fn peek_offset_bytes(&self, peek_offset: usize, dst: &mut [u8]) -> VlcResult<()> {
        let required = peek_offset
            .checked_add(dst.len())
            .ok_or_else(|| VlcError::InvalidArg("bytestream peek offset overflow".to_string()))?;
        if self.total_remaining < required {
            return Err(VlcError::Generic(
                "insufficient bytes in bytestream".to_string(),
            ));
        }
        if dst.is_empty() {
            return Ok(());
        }

        let mut skip_left = peek_offset;
        let mut copied = 0;
        let mut first = true;

        for block in &self.blocks {
            let start = if first {
                first = false;
                self.block_offset
            } else {
                0
            };
            let avail = block.data.len().saturating_sub(start);
            if skip_left >= avail {
                skip_left -= avail;
                continue;
            }
            let slice_start = start + skip_left;
            skip_left = 0;
            let to_copy = (block.data.len() - slice_start).min(dst.len() - copied);
            dst[copied..copied + to_copy]
                .copy_from_slice(&block.data[slice_start..slice_start + to_copy]);
            copied += to_copy;
            if copied == dst.len() {
                break;
            }
        }

        Ok(())
    }

    /// Mirrors `block_SkipBytes`.
    pub fn skip_bytes(&mut self, count: usize) -> VlcResult<()> {
        if self.total_remaining < count {
            return Err(VlcError::Generic(
                "cannot skip past end of bytestream".to_string(),
            ));
        }
        let mut left = count;
        while left > 0 {
            let front_len = self
                .blocks
                .front()
                .map(|b| b.data.len())
                .ok_or_else(|| VlcError::Generic("bytestream unexpectedly empty".to_string()))?;
            let avail = front_len.saturating_sub(self.block_offset);
            if left < avail {
                self.block_offset += left;
                self.total_remaining -= left;
                left = 0;
            } else {
                self.blocks.pop_front();
                self.block_offset = 0;
                self.total_remaining -= avail;
                left -= avail;
            }
        }
        Ok(())
    }

    /// Mirrors `block_BytestreamFlush`.
    pub fn flush(&mut self) {
        while let Some(front) = self.blocks.front() {
            if self.block_offset >= front.data.len() {
                self.blocks.pop_front();
                self.block_offset = 0;
            } else {
                break;
            }
        }
    }
}

/// Unbuffered chunk-backed stream (`adaptive::ChunksSourceStream`).
///
/// Supports sequential reading and single-block peeking; seeking is unsupported.
#[derive(Debug)]
pub struct ChunksSourceStream<S: BlockStreamInterface> {
    base: AbstractChunksSourceStream<S>,
    current_block: Option<VlcFrame>,
    block_offset: usize,
}

impl<S: BlockStreamInterface> ChunksSourceStream<S> {
    pub fn new(source: S) -> Self {
        Self {
            base: AbstractChunksSourceStream::new(source),
            current_block: None,
            block_offset: 0,
        }
    }

    pub fn base(&self) -> &AbstractChunksSourceStream<S> {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut AbstractChunksSourceStream<S> {
        &mut self.base
    }

    pub fn into_source(self) -> S {
        self.base.into_source()
    }

    pub fn reset(&mut self) {
        self.current_block = None;
        self.block_offset = 0;
        self.base.reset();
    }

    pub fn peek(&mut self, sz: usize) -> &[u8] {
        if !self.base.is_eof() && self.current_block.is_none() {
            let next = self.base.source_mut().read_next_block();
            self.base.set_eof(next.is_none());
            self.current_block = next;
            self.block_offset = 0;
        }
        let Some(block) = self.current_block.as_ref() else {
            return &[];
        };
        let end = block
            .data
            .len()
            .min(self.block_offset.saturating_add(sz));
        &block.data[self.block_offset..end]
    }

    pub fn read(&mut self, mut buf: Option<&mut [u8]>, size: usize) -> usize {
        let mut copied = 0usize;
        let mut to_read = match buf.as_deref() {
            Some(b) => size.min(b.len()),
            None => size,
        };

        while to_read > 0 && !self.base.is_eof() {
            if self.current_block.is_none() {
                let next = self.base.source_mut().read_next_block();
                if next.is_none() {
                    self.base.set_eof(true);
                    break;
                }
                self.current_block = next;
                self.block_offset = 0;
            }

            let avail = match self.current_block.as_ref() {
                Some(block) => block.data.len().saturating_sub(self.block_offset),
                None => break,
            };

            if avail > to_read {
                if let Some(out) = buf.as_deref_mut() {
                    if let Some(block) = self.current_block.as_ref() {
                        out[copied..copied + to_read].copy_from_slice(
                            &block.data[self.block_offset..self.block_offset + to_read],
                        );
                    }
                }
                copied += to_read;
                self.block_offset += to_read;
                to_read = 0;
            } else {
                if let Some(out) = buf.as_deref_mut() {
                    if let Some(block) = self.current_block.as_ref() {
                        out[copied..copied + avail].copy_from_slice(
                            &block.data[self.block_offset..self.block_offset + avail],
                        );
                    }
                }
                copied += avail;
                to_read -= avail;
                self.current_block = None;
                self.block_offset = 0;
            }
        }

        copied
    }

    pub fn seek(&mut self, _pos: u64) -> VlcResult<()> {
        Err(VlcError::Generic(
            "seeking is not supported by ChunksSourceStream".to_string(),
        ))
    }

    pub fn control(&self, query: StreamQuery) -> VlcResult<StreamControlReply> {
        self.base.control(query)
    }

    pub fn is_eof(&self) -> bool {
        self.base.is_eof()
    }

    pub fn make_stream(&mut self) -> SourceStreamView<'_, Self> {
        SourceStreamView { inner: self }
    }
}

impl<S: BlockStreamInterface> AbstractSourceStream for ChunksSourceStream<S> {
    fn reset(&mut self) {
        ChunksSourceStream::reset(self);
    }

    fn peek(&mut self, size: usize) -> &[u8] {
        ChunksSourceStream::peek(self, size)
    }

    fn read(&mut self, buf: Option<&mut [u8]>, size: usize) -> usize {
        ChunksSourceStream::read(self, buf, size)
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        ChunksSourceStream::seek(self, pos)
    }

    fn control(&self, query: StreamQuery) -> VlcResult<StreamControlReply> {
        ChunksSourceStream::control(self, query)
    }

    fn is_eof(&self) -> bool {
        ChunksSourceStream::is_eof(self)
    }
}

/// Buffered chunk-backed stream with a sliding backward seek cache
/// (`adaptive::BufferedChunksSourceStream`).
#[derive(Debug)]
pub struct BufferedChunksSourceStream<S: BlockStreamInterface> {
    base: AbstractChunksSourceStream<S>,
    max_backend: usize,
    min_backend_cleanup: usize,
    global_offset: u64,
    bytestream_offset: usize,
    bytestream: BlockBytestream,
    peek_data: Option<Vec<u8>>,
}

impl<S: BlockStreamInterface> BufferedChunksSourceStream<S> {
    /// Maximum backward buffer size retained for seeking (5 MiB).
    pub const MAX_BACKEND: usize = 5 * 1024 * 1024;
    /// Minimum excess bytes before flushing old data from the backend cache (50 KiB).
    pub const MIN_BACKEND_CLEANUP: usize = 50 * 1024;

    pub fn new(source: S) -> Self {
        Self::with_backend_limits(source, Self::MAX_BACKEND, Self::MIN_BACKEND_CLEANUP)
    }

    /// Creates a `BufferedChunksSourceStream` with custom backend cache thresholds.
    pub fn with_backend_limits(
        source: S,
        max_backend: usize,
        min_backend_cleanup: usize,
    ) -> Self {
        Self {
            base: AbstractChunksSourceStream::new(source),
            max_backend,
            min_backend_cleanup,
            global_offset: 0,
            bytestream_offset: 0,
            bytestream: BlockBytestream::new(),
            peek_data: None,
        }
    }

    pub fn base(&self) -> &AbstractChunksSourceStream<S> {
        &self.base
    }

    pub fn base_mut(&mut self) -> &mut AbstractChunksSourceStream<S> {
        &mut self.base
    }

    pub fn into_source(self) -> S {
        self.base.into_source()
    }

    pub fn global_offset(&self) -> u64 {
        self.global_offset
    }

    pub fn bytestream_offset(&self) -> usize {
        self.bytestream_offset
    }

    pub fn current_position(&self) -> u64 {
        self.global_offset
            .saturating_add(self.bytestream_offset as u64)
    }

    pub fn reset(&mut self) {
        self.bytestream.empty();
        self.bytestream_offset = 0;
        self.global_offset = 0;
        self.invalidate_peek();
        self.base.reset();
    }

    fn fill_byte_stream(&mut self, level: usize) {
        while !self.base.is_eof() && level > self.bytestream.remaining() {
            let next = self.base.source_mut().read_next_block();
            self.base.set_eof(next.is_none());
            if let Some(block) = next {
                self.bytestream.push(block);
            }
        }
    }

    fn invalidate_peek(&mut self) {
        self.peek_data = None;
    }

    fn do_read(&mut self, buf: Option<&mut [u8]>, to_read: usize) -> usize {
        let mut remain = self
            .bytestream
            .remaining()
            .saturating_sub(self.bytestream_offset);
        if remain < to_read {
            self.fill_byte_stream(self.bytestream_offset.saturating_add(to_read));
            remain = self
                .bytestream
                .remaining()
                .saturating_sub(self.bytestream_offset);
            if remain == 0 {
                return 0;
            }
        }

        let actual = to_read.min(remain);
        if let Some(out) = buf {
            if actual > 0 {
                let copy_len = actual.min(out.len());
                let _ = self
                    .bytestream
                    .peek_offset_bytes(self.bytestream_offset, &mut out[..copy_len]);
                return copy_len;
            }
        }
        actual
    }

    pub fn read(&mut self, buf: Option<&mut [u8]>, size: usize) -> usize {
        self.invalidate_peek();

        let to_read = match buf.as_deref() {
            Some(b) => size.min(b.len()),
            None => size,
        };

        let read = self.do_read(buf, to_read);
        if read == 0 {
            return 0;
        }

        self.bytestream_offset += read;

        if self.bytestream_offset > self.max_backend {
            let drop = self.bytestream_offset - self.max_backend;
            if drop >= self.min_backend_cleanup {
                let _ = self.bytestream.skip_bytes(drop);
                self.bytestream.flush();
                self.bytestream_offset -= drop;
                self.global_offset = self.global_offset.saturating_add(drop as u64);
            }
        }

        read
    }

    pub fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if pos < self.global_offset {
            return Err(VlcError::Generic(format!(
                "tried to seek back in cache {pos} < {}",
                self.global_offset
            )));
        }
        let bs_seek_offset = usize::try_from(pos - self.global_offset).map_err(|_| {
            VlcError::Generic("seek offset exceeds addressable cache size".to_string())
        })?;
        self.fill_byte_stream(bs_seek_offset);
        if self.bytestream.remaining() < bs_seek_offset {
            return Err(VlcError::Generic(format!(
                "tried to seek too far in cache {} < {pos} < {}",
                self.global_offset,
                self.global_offset
                    .saturating_add(self.bytestream.remaining() as u64)
            )));
        }
        self.invalidate_peek();
        self.bytestream_offset = bs_seek_offset;
        Ok(())
    }

    pub fn peek(&mut self, size: usize) -> &[u8] {
        let sz = size.min(self.max_backend);
        self.invalidate_peek();
        if sz == 0 {
            return &[];
        }
        let mut buf = vec![0u8; sz];
        let read = self.do_read(Some(&mut buf), sz);
        if read == 0 {
            self.invalidate_peek();
            return &[];
        }
        buf.truncate(read);
        self.peek_data = Some(buf);
        self.peek_data.as_deref().unwrap_or(&[])
    }

    pub fn control(&self, query: StreamQuery) -> VlcResult<StreamControlReply> {
        self.base.control(query)
    }

    pub fn is_eof(&self) -> bool {
        self.base.is_eof()
    }

    pub fn make_stream(&mut self) -> SourceStreamView<'_, Self> {
        SourceStreamView { inner: self }
    }
}

impl<S: BlockStreamInterface> AbstractSourceStream for BufferedChunksSourceStream<S> {
    fn reset(&mut self) {
        BufferedChunksSourceStream::reset(self);
    }

    fn peek(&mut self, size: usize) -> &[u8] {
        BufferedChunksSourceStream::peek(self, size)
    }

    fn read(&mut self, buf: Option<&mut [u8]>, size: usize) -> usize {
        BufferedChunksSourceStream::read(self, buf, size)
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        BufferedChunksSourceStream::seek(self, pos)
    }

    fn control(&self, query: StreamQuery) -> VlcResult<StreamControlReply> {
        BufferedChunksSourceStream::control(self, query)
    }

    fn is_eof(&self) -> bool {
        BufferedChunksSourceStream::is_eof(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    struct VecBlockSource {
        chunks: VecDeque<VlcFrame>,
    }

    impl VecBlockSource {
        fn from_slices(slices: &[&[u8]]) -> Self {
            Self {
                chunks: slices
                    .iter()
                    .map(|s| VlcFrame::new(s.to_vec()))
                    .collect(),
            }
        }
    }

    impl BlockStreamInterface for VecBlockSource {
        fn read_next_block(&mut self) -> Option<VlcFrame> {
            self.chunks.pop_front()
        }
    }

    #[test]
    fn test_control_queries_and_constants() {
        assert_eq!(DEFAULT_PTS_DELAY, 300_000);
        assert_eq!(
            BufferedChunksSourceStream::<VecBlockSource>::MAX_BACKEND,
            5 * 1024 * 1024
        );
        assert_eq!(
            BufferedChunksSourceStream::<VecBlockSource>::MIN_BACKEND_CLEANUP,
            50 * 1024
        );

        let stream = ChunksSourceStream::new(VecBlockSource::from_slices(&[]));
        assert_eq!(
            stream.control(StreamQuery::GetSize),
            Ok(StreamControlReply::Size(0))
        );
        assert_eq!(
            stream.control(StreamQuery::CanSeek),
            Ok(StreamControlReply::Bool(false))
        );
        assert_eq!(
            stream.control(StreamQuery::CanFastSeek),
            Ok(StreamControlReply::Bool(false))
        );
        assert_eq!(
            stream.control(StreamQuery::CanPause),
            Ok(StreamControlReply::Bool(false))
        );
        assert_eq!(
            stream.control(StreamQuery::CanControlPace),
            Ok(StreamControlReply::Bool(false))
        );
        assert_eq!(
            stream.control(StreamQuery::GetPtsDelay),
            Ok(StreamControlReply::PtsDelay(DEFAULT_PTS_DELAY))
        );
        assert!(matches!(
            stream.control(StreamQuery::Other(999)),
            Err(VlcError::Generic(_))
        ));
    }

    #[test]
    fn test_chunks_source_stream_peek_read_skip_reset() {
        let src = VecBlockSource::from_slices(&[b"hello", b"", b" world!"]);
        let mut stream = ChunksSourceStream::new(src);

        assert_eq!(stream.peek(3), b"hel");
        assert_eq!(stream.peek(10), b"hello");

        let mut buf = [0u8; 7];
        let n = stream.read(Some(&mut buf), 7);
        assert_eq!(n, 7);
        assert_eq!(&buf, b"hello w");

        // Skip 4 bytes ("orld") without a buffer.
        assert_eq!(stream.read(None, 4), 4);
        assert_eq!(stream.peek(4), b"!");

        let mut tail = [0u8; 4];
        assert_eq!(stream.read(Some(&mut tail), 4), 1);
        assert_eq!(&tail[..1], b"!");
        assert!(stream.is_eof());
        assert_eq!(stream.peek(4), b"");
        assert!(matches!(stream.seek(0), Err(VlcError::Generic(_))));

        // Reset clears EOF and allows reading newly pushed chunks.
        stream.base_mut().source_mut().chunks.push_back(VlcFrame::new(b"again".to_vec()));
        stream.reset();
        assert!(!stream.is_eof());
        assert_eq!(stream.peek(5), b"again");
    }

    #[test]
    fn test_buffered_chunks_source_stream_peek_read_and_seek() {
        let src = VecBlockSource::from_slices(&[b"abc", b"defg", b"hijk"]);
        let mut stream = BufferedChunksSourceStream::new(src);

        // Peek across multiple blocks (3 + 4 + 4 = 11 bytes available).
        assert_eq!(stream.peek(6), b"abcdef");
        assert_eq!(stream.current_position(), 0);

        let mut view = stream.make_stream();
        let mut first = [0u8; 5];
        assert_eq!(view.read(&mut first).unwrap(), 5);
        assert_eq!(&first, b"abcde");

        // Seek backward into cached data, then forward beyond currently pulled blocks.
        view.seek(2).unwrap();
        assert_eq!(view.peek(4), b"cdef");
        view.seek(8).unwrap();
        let mut rest = [0u8; 4];
        assert_eq!(view.read_bytes(&mut rest), 3);
        assert_eq!(&rest[..3], b"ijk");

        // Seeking past EOF fails.
        assert!(matches!(view.seek(12), Err(VlcError::Generic(_))));
    }

    #[test]
    fn test_buffered_chunks_source_stream_backend_eviction() {
        // MAX_BACKEND = 16, MIN_BACKEND_CLEANUP = 4
        let src = VecBlockSource::from_slices(&[b"0123456789", b"abcdefghij", b"klmnop"]);
        let mut stream = BufferedChunksSourceStream::with_backend_limits(src, 16, 4);

        // Read 19 bytes: drop = 19 - 16 = 3 < 4, so nothing is flushed yet.
        assert_eq!(stream.read(None, 19), 19);
        assert_eq!(stream.global_offset(), 0);
        assert_eq!(stream.bytestream_offset(), 19);
        assert!(stream.seek(0).is_ok());

        // Advance to 20 bytes: drop = 20 - 16 = 4 >= 4, so 4 bytes are flushed.
        assert_eq!(stream.read(None, 20), 20);
        assert_eq!(stream.global_offset(), 4);
        assert_eq!(stream.bytestream_offset(), 16);
        assert_eq!(stream.current_position(), 20);

        // Seeking before global_offset (4) fails, while seeking at 4 succeeds.
        assert!(matches!(stream.seek(3), Err(VlcError::Generic(_))));
        assert!(stream.seek(4).is_ok());
        assert_eq!(stream.peek(4), b"4567");
    }

    #[test]
    fn test_buffered_chunks_source_stream_reset_clears_state() {
        let src = VecBlockSource::from_slices(&[b"1234567890"]);
        let mut stream = BufferedChunksSourceStream::with_backend_limits(src, 4, 2);

        assert_eq!(stream.read(None, 6), 6);
        assert_eq!(stream.global_offset(), 2);
        assert_eq!(stream.peek(2), b"78");

        // Exhaust stream so EOF is reached.
        assert_eq!(stream.read(None, 10), 4);
        assert_eq!(stream.read(None, 1), 0);
        assert!(stream.is_eof());

        stream
            .base_mut()
            .source_mut()
            .chunks
            .push_back(VlcFrame::new(b"fresh".to_vec()));
        stream.reset();

        assert!(!stream.is_eof());
        assert_eq!(stream.global_offset(), 0);
        assert_eq!(stream.bytestream_offset(), 0);
        assert_eq!(stream.peek(5), b"fres");
        let mut out = [0u8; 5];
        assert_eq!(stream.read(Some(&mut out), 5), 5);
        assert_eq!(&out, b"fresh");
    }
}
