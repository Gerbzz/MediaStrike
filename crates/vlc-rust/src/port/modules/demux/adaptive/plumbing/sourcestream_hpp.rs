//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/plumbing/SourceStream.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/plumbing/SourceStream.hpp` (with behavior
//!   contracts from `modules/demux/adaptive/plumbing/SourceStream.cpp` and
//!   `include/vlc_block_helper.h`)
//! - Copyright (C) 2015 VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::VecDeque;
use std::io::{self, Read as IoRead, Seek as IoSeek, SeekFrom};

use crate::prelude::{VlcError, VlcFrame, VlcResult, VlcTick, vlc_tick_from_ms};

/// Default PTS delay returned by `AbstractChunksSourceStream::control_Callback`
/// for `STREAM_GET_PTS_DELAY` (`DEFAULT_PTS_DELAY = VLC_TICK_FROM_MS(300)`).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Maximum retained backward seek buffer size in `BufferedChunksSourceStream` (5 MiB).
pub const MAX_BACKEND: usize = 5 * 1024 * 1024;

/// Minimum discarded byte threshold before trimming `BufferedChunksSourceStream` (50 KiB).
pub const MIN_BACKEND_CLEANUP: usize = 50 * 1024;

/// Abstract interface for sequentially reading media blocks (`block_t` / [`VlcFrame`])
/// from an adaptive streaming source (`adaptive::BlockStreamInterface`).
pub trait BlockStreamInterface {
    /// Reads and returns the next available media block, or `None` on EOF.
    fn read_next_block(&mut self) -> Option<VlcFrame>;
}

impl<T: BlockStreamInterface + ?Sized> BlockStreamInterface for &mut T {
    fn read_next_block(&mut self) -> Option<VlcFrame> {
        (**self).read_next_block()
    }
}

impl<T: BlockStreamInterface + ?Sized> BlockStreamInterface for Box<T> {
    fn read_next_block(&mut self) -> Option<VlcFrame> {
        (**self).read_next_block()
    }
}

/// Stream control queries handled by `AbstractChunksSourceStream::control_Callback`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamControlQuery {
    GetSize,
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
    Other(i32),
}

/// Typed response returned by [`StreamControlQuery`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamControlValue {
    Size(u64),
    Bool(bool),
    Tick(VlcTick),
}

/// Default `stream_t::pf_control` implementation matching
/// `AbstractChunksSourceStream::control_Callback`.
pub fn default_stream_control(query: StreamControlQuery) -> VlcResult<StreamControlValue> {
    match query {
        StreamControlQuery::GetSize => Ok(StreamControlValue::Size(0)),
        StreamControlQuery::CanSeek
        | StreamControlQuery::CanFastSeek
        | StreamControlQuery::CanPause
        | StreamControlQuery::CanControlPace => Ok(StreamControlValue::Bool(false)),
        StreamControlQuery::GetPtsDelay => Ok(StreamControlValue::Tick(DEFAULT_PTS_DELAY)),
        StreamControlQuery::Other(code) => Err(VlcError::Generic(format!(
            "unsupported stream control query: {code}"
        ))),
    }
}

/// Pure-Rust representation of VLC's `stream_t *` returned by
/// `AbstractSourceStream::makeStream()`.
pub struct SourceStreamHandle<'a> {
    inner: &'a mut dyn AbstractChunksSourceStream,
}

impl<'a> SourceStreamHandle<'a> {
    /// Creates a new handle wrapping an [`AbstractChunksSourceStream`] implementation.
    pub fn new(inner: &'a mut dyn AbstractChunksSourceStream) -> Self {
        Self { inner }
    }

    /// Reads up to `buf.len()` bytes via the underlying `read_callback`.
    pub fn read_bytes(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        self.inner.read_callback(buf)
    }

    /// Skips up to `len` bytes without copying into a caller buffer.
    pub fn skip_bytes(&mut self, len: usize) -> VlcResult<usize> {
        self.inner.skip(len)
    }

    /// Seeks to absolute byte offset `pos` via `seek_callback`.
    pub fn seek_pos(&mut self, pos: u64) -> VlcResult<()> {
        self.inner.seek_callback(pos)
    }

    /// Queries stream capabilities or properties via `control_callback`.
    pub fn control(&self, query: StreamControlQuery) -> VlcResult<StreamControlValue> {
        self.inner.control_callback(query)
    }

    /// Peeks up to `size` bytes without advancing the read cursor.
    pub fn peek(&mut self, size: usize) -> &[u8] {
        self.inner.peek(size)
    }

    /// Resets the underlying source stream state.
    pub fn reset(&mut self) {
        self.inner.reset();
    }

    /// Returns `true` if the underlying source stream has reached EOF.
    pub fn is_eof(&self) -> bool {
        self.inner.is_eof()
    }
}

impl IoRead for SourceStreamHandle<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.inner.read_callback(buf).map_err(vlc_error_to_io)
    }
}

impl IoSeek for SourceStreamHandle<'_> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        match pos {
            SeekFrom::Start(offset) => {
                self.inner
                    .seek_callback(offset)
                    .map_err(vlc_error_to_io)?;
                Ok(offset)
            }
            SeekFrom::Current(_) | SeekFrom::End(_) => Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "adaptive chunk source stream only supports SeekFrom::Start",
            )),
        }
    }
}

fn vlc_error_to_io(err: VlcError) -> io::Error {
    match err {
        VlcError::InvalidArg(msg) => io::Error::new(io::ErrorKind::InvalidInput, msg),
        VlcError::Unsupported(msg) => io::Error::new(io::ErrorKind::Unsupported, msg),
        VlcError::Timeout => io::Error::new(io::ErrorKind::TimedOut, err),
        VlcError::Eof => io::Error::new(io::ErrorKind::UnexpectedEof, err),
        other => io::Error::other(other),
    }
}

/// Abstract adaptive source stream interface (`adaptive::AbstractSourceStream`).
pub trait AbstractSourceStream {
    /// Creates a `stream_t`-compatible handle backed by this source stream.
    fn make_stream(&mut self) -> SourceStreamHandle<'_>;

    /// Resets buffered and EOF state back to initial conditions.
    fn reset(&mut self);

    /// Peeks up to `size` bytes at the current stream position without consuming them.
    ///
    /// Mirrors `AbstractSourceStream::Peek(const uint8_t **, size_t)`:
    /// returns the available slice (empty slice on EOF or zero request).
    fn peek(&mut self, size: usize) -> &[u8];
}

/// Base chunk-backed source stream contract (`adaptive::AbstractChunksSourceStream`).
pub trait AbstractChunksSourceStream: AbstractSourceStream {
    /// Reads up to `buf.len()` bytes into `buf` (`Read(uint8_t *, size_t)`).
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Skips up to `len` bytes (`Read(nullptr, size_t)` in C++).
    fn skip(&mut self, len: usize) -> VlcResult<usize>;

    /// Seeks to absolute byte offset `offset` (`Seek(uint64_t)`).
    fn seek(&mut self, offset: u64) -> VlcResult<()>;

    /// Returns whether the underlying [`BlockStreamInterface`] reported EOF.
    fn is_eof(&self) -> bool;

    /// `stream_t::pf_read` adapter (`read_Callback`).
    fn read_callback(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        self.read(buf)
    }

    /// `stream_t::pf_seek` adapter (`seek_Callback`).
    fn seek_callback(&mut self, pos: u64) -> VlcResult<()> {
        self.seek(pos)
    }

    /// `stream_t::pf_control` adapter (`control_Callback`).
    fn control_callback(&self, query: StreamControlQuery) -> VlcResult<StreamControlValue> {
        default_stream_control(query)
    }
}

/// Unbuffered block-by-block source stream (`adaptive::ChunksSourceStream`).
///
/// Reads directly from a [`BlockStreamInterface`], retaining at most the
/// currently active block (`p_block`). Seeking is not supported.
#[derive(Debug)]
pub struct ChunksSourceStream<S> {
    eof: bool,
    source: S,
    current_block: Option<VlcFrame>,
    block_offset: usize,
}

impl<S: BlockStreamInterface> ChunksSourceStream<S> {
    /// Constructs a new `ChunksSourceStream` wrapping `source`.
    pub fn new(source: S) -> Self {
        Self {
            eof: false,
            source,
            current_block: None,
            block_offset: 0,
        }
    }

    /// Returns a shared reference to the underlying block source.
    pub fn source(&self) -> &S {
        &self.source
    }

    /// Returns a mutable reference to the underlying block source.
    pub fn source_mut(&mut self) -> &mut S {
        &mut self.source
    }

    /// Consumes this stream and returns the underlying block source.
    pub fn into_source(self) -> S {
        self.source
    }

    fn read_internal(&mut self, mut buf: Option<&mut [u8]>, size: usize) -> usize {
        let mut copied = 0usize;
        let mut to_read = size;

        while to_read > 0 && !self.eof {
            if self.current_block.is_none() {
                match self.source.read_next_block() {
                    Some(block) => {
                        self.block_offset = 0;
                        self.current_block = Some(block);
                    }
                    None => {
                        self.eof = true;
                        break;
                    }
                }
            }

            let Some(block) = self.current_block.as_ref() else {
                break;
            };
            let remaining = block.data.len().saturating_sub(self.block_offset);

            if remaining > to_read {
                if let Some(out) = buf.as_deref_mut() {
                    out[copied..copied + to_read].copy_from_slice(
                        &block.data[self.block_offset..self.block_offset + to_read],
                    );
                }
                copied += to_read;
                self.block_offset += to_read;
                to_read = 0;
            } else {
                if let Some(out) = buf.as_deref_mut() {
                    out[copied..copied + remaining]
                        .copy_from_slice(&block.data[self.block_offset..]);
                }
                copied += remaining;
                to_read -= remaining;
                self.current_block = None;
                self.block_offset = 0;
            }
        }

        copied
    }
}

impl<S: BlockStreamInterface> AbstractSourceStream for ChunksSourceStream<S> {
    fn make_stream(&mut self) -> SourceStreamHandle<'_> {
        SourceStreamHandle::new(self)
    }

    fn reset(&mut self) {
        self.current_block = None;
        self.block_offset = 0;
        self.eof = false;
    }

    fn peek(&mut self, size: usize) -> &[u8] {
        if !self.eof && self.current_block.is_none() {
            match self.source.read_next_block() {
                Some(block) => {
                    self.block_offset = 0;
                    self.current_block = Some(block);
                }
                None => {
                    self.eof = true;
                }
            }
        }

        match self.current_block.as_ref() {
            Some(block) => {
                let avail = &block.data[self.block_offset..];
                let len = avail.len().min(size);
                &avail[..len]
            }
            None => &[],
        }
    }
}

impl<S: BlockStreamInterface> AbstractChunksSourceStream for ChunksSourceStream<S> {
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let len = buf.len();
        Ok(self.read_internal(Some(buf), len))
    }

    fn skip(&mut self, len: usize) -> VlcResult<usize> {
        Ok(self.read_internal(None, len))
    }

    fn seek(&mut self, _offset: u64) -> VlcResult<()> {
        Err(VlcError::Generic(
            "ChunksSourceStream does not support seeking".to_owned(),
        ))
    }

    fn is_eof(&self) -> bool {
        self.eof
    }
}

/// Pure-Rust equivalent of VLC's `block_bytestream_t` (`vlc_block_helper.h`),
/// backing [`BufferedChunksSourceStream`].
#[derive(Debug, Default, Clone)]
pub struct BlockBytestream {
    blocks: VecDeque<VlcFrame>,
    front_offset: usize,
    total_remaining: usize,
}

impl BlockBytestream {
    /// Initializes an empty bytestream (`block_BytestreamInit`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Empties all queued blocks (`block_BytestreamEmpty`).
    pub fn empty(&mut self) {
        self.blocks.clear();
        self.front_offset = 0;
        self.total_remaining = 0;
    }

    /// Appends a block to the tail of the bytestream (`block_BytestreamPush`).
    pub fn push(&mut self, block: VlcFrame) {
        if block.data.is_empty() {
            return;
        }
        self.total_remaining = self.total_remaining.saturating_add(block.data.len());
        self.blocks.push_back(block);
    }

    /// Returns total unread bytes remaining (`block_BytestreamRemaining`).
    pub fn remaining(&self) -> usize {
        self.total_remaining
    }

    /// Discards fully consumed front blocks (`block_BytestreamFlush`).
    pub fn flush(&mut self) {
        while let Some(front) = self.blocks.front() {
            if self.front_offset >= front.data.len() {
                self.blocks.pop_front();
                self.front_offset = 0;
            } else {
                break;
            }
        }
    }

    /// Skips `len` bytes from the head of the bytestream (`block_SkipBytes`).
    pub fn skip_bytes(&mut self, mut len: usize) -> VlcResult<()> {
        if self.remaining() < len {
            return Err(VlcError::Generic(
                "insufficient bytes in bytestream to skip".to_owned(),
            ));
        }

        self.total_remaining -= len;
        while len > 0 {
            let front_len = self.blocks.front().map_or(0, |b| b.data.len());
            let avail = front_len.saturating_sub(self.front_offset);
            if len >= avail {
                len -= avail;
                self.blocks.pop_front();
                self.front_offset = 0;
            } else {
                self.front_offset += len;
                len = 0;
            }
        }

        Ok(())
    }

    /// Copies `dst.len()` bytes starting at `peek_offset` from the head of the
    /// bytestream without consuming them (`block_PeekOffsetBytes`).
    pub fn peek_offset_bytes(&self, peek_offset: usize, dst: &mut [u8]) -> VlcResult<()> {
        let needed = peek_offset
            .checked_add(dst.len())
            .ok_or_else(|| VlcError::InvalidArg("bytestream peek offset overflow".to_owned()))?;
        if self.remaining() < needed {
            return Err(VlcError::Generic(
                "insufficient bytes in bytestream for peek".to_owned(),
            ));
        }
        if dst.is_empty() {
            return Ok(());
        }

        let mut skip = peek_offset;
        let mut written = 0usize;
        let mut first = true;

        for block in &self.blocks {
            let mut block_pos = if first {
                first = false;
                self.front_offset
            } else {
                0
            };

            let avail = block.data.len().saturating_sub(block_pos);
            if skip >= avail {
                skip -= avail;
                continue;
            }

            block_pos += skip;
            skip = 0;

            let copy_len = (dst.len() - written).min(block.data.len() - block_pos);
            dst[written..written + copy_len]
                .copy_from_slice(&block.data[block_pos..block_pos + copy_len]);
            written += copy_len;
            if written == dst.len() {
                break;
            }
        }

        Ok(())
    }
}

/// Seekable sliding-window buffered chunk source stream
/// (`adaptive::BufferedChunksSourceStream`).
///
/// Retains up to [`Self::MAX_BACKEND`] bytes behind the current read cursor to
/// support backward seeking, discarding consumed history in chunks of at least
/// [`Self::MIN_BACKEND_CLEANUP`] bytes.
#[derive(Debug)]
pub struct BufferedChunksSourceStream<S> {
    eof: bool,
    source: S,
    global_offset: u64,
    bytestream_offset: usize,
    bs: BlockBytestream,
    peek_data: Option<VlcFrame>,
}

impl<S: BlockStreamInterface> BufferedChunksSourceStream<S> {
    /// Maximum backward-seek cache window (5 MiB).
    pub const MAX_BACKEND: usize = MAX_BACKEND;

    /// Minimum discard batch size once `bytestream_offset` exceeds `MAX_BACKEND` (50 KiB).
    pub const MIN_BACKEND_CLEANUP: usize = MIN_BACKEND_CLEANUP;

    /// Constructs a new `BufferedChunksSourceStream` wrapping `source`.
    pub fn new(source: S) -> Self {
        Self {
            eof: false,
            source,
            global_offset: 0,
            bytestream_offset: 0,
            bs: BlockBytestream::new(),
            peek_data: None,
        }
    }

    /// Returns the global byte offset of the oldest byte still retained in the cache.
    pub fn global_offset(&self) -> u64 {
        self.global_offset
    }

    /// Returns the current cursor offset relative to `global_offset()`.
    pub fn bytestream_offset(&self) -> usize {
        self.bytestream_offset
    }

    /// Returns the current absolute stream position (`global_offset + bytestream_offset`).
    pub fn position(&self) -> u64 {
        self.global_offset.saturating_add(self.bytestream_offset as u64)
    }

    /// Returns a shared reference to the underlying block source.
    pub fn source(&self) -> &S {
        &self.source
    }

    /// Returns a mutable reference to the underlying block source.
    pub fn source_mut(&mut self) -> &mut S {
        &mut self.source
    }

    /// Consumes this stream and returns the underlying block source.
    pub fn into_source(self) -> S {
        self.source
    }

    fn invalidate_peek(&mut self) {
        self.peek_data = None;
    }

    fn fill_byte_stream(&mut self, level: usize) {
        while !self.eof && level > self.bs.remaining() {
            match self.source.read_next_block() {
                Some(block) => self.bs.push(block),
                None => self.eof = true,
            }
        }
    }

    fn do_read(&mut self, buf: Option<&mut [u8]>, mut to_read: usize) -> usize {
        let mut remain = self.bs.remaining().saturating_sub(self.bytestream_offset);
        if remain < to_read {
            self.fill_byte_stream(self.bytestream_offset.saturating_add(to_read));
            remain = self.bs.remaining().saturating_sub(self.bytestream_offset);
            if remain == 0 {
                return 0;
            }
        }

        if remain < to_read {
            to_read = remain;
        }

        if let Some(out) = buf {
            if self
                .bs
                .peek_offset_bytes(self.bytestream_offset, &mut out[..to_read])
                .is_err()
            {
                return 0;
            }
        }

        to_read
    }

    fn read_or_skip(&mut self, buf: Option<&mut [u8]>, to_read: usize) -> VlcResult<usize> {
        self.invalidate_peek();

        let read_len = self.do_read(buf, to_read);
        if read_len == 0 {
            return Ok(0);
        }

        self.bytestream_offset += read_len;

        if self.bytestream_offset > Self::MAX_BACKEND {
            let drop_len = self.bytestream_offset - Self::MAX_BACKEND;
            if drop_len >= Self::MIN_BACKEND_CLEANUP {
                self.bs.skip_bytes(drop_len)?;
                self.bs.flush();
                self.bytestream_offset -= drop_len;
                self.global_offset = self.global_offset.saturating_add(drop_len as u64);
            }
        }

        Ok(read_len)
    }
}

impl<S: BlockStreamInterface> AbstractSourceStream for BufferedChunksSourceStream<S> {
    fn make_stream(&mut self) -> SourceStreamHandle<'_> {
        SourceStreamHandle::new(self)
    }

    fn reset(&mut self) {
        self.bs.empty();
        self.bytestream_offset = 0;
        self.global_offset = 0;
        self.invalidate_peek();
        self.eof = false;
    }

    fn peek(&mut self, size: usize) -> &[u8] {
        let clamped = size.min(Self::MAX_BACKEND);
        self.invalidate_peek();
        if clamped == 0 {
            return &[];
        }

        if self.bs.remaining().saturating_sub(self.bytestream_offset) < clamped {
            self.fill_byte_stream(self.bytestream_offset.saturating_add(clamped));
        }
        let avail = self
            .bs
            .remaining()
            .saturating_sub(self.bytestream_offset)
            .min(clamped);
        if avail == 0 {
            return &[];
        }

        let mut buf = vec![0u8; avail];
        let read_len = self.do_read(Some(&mut buf), avail);
        if read_len == 0 {
            self.invalidate_peek();
            return &[];
        }

        buf.truncate(read_len);
        self.peek_data = Some(VlcFrame::new(buf));
        self.peek_data
            .as_ref()
            .map_or(&[], |frame| frame.data.as_slice())
    }
}

impl<S: BlockStreamInterface> AbstractChunksSourceStream for BufferedChunksSourceStream<S> {
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let len = buf.len();
        self.read_or_skip(Some(buf), len)
    }

    fn skip(&mut self, len: usize) -> VlcResult<usize> {
        self.read_or_skip(None, len)
    }

    fn seek(&mut self, seek_pos: u64) -> VlcResult<()> {
        if seek_pos < self.global_offset {
            return Err(VlcError::Generic(format!(
                "tried to seek back in cache: {seek_pos} < {}",
                self.global_offset
            )));
        }

        let bs_seek_offset = usize::try_from(seek_pos - self.global_offset).map_err(|_| {
            VlcError::Generic(format!(
                "seek offset exceeds addressable cache window: {seek_pos}"
            ))
        })?;

        self.fill_byte_stream(bs_seek_offset);
        if self.bs.remaining() < bs_seek_offset {
            return Err(VlcError::Generic(format!(
                "tried to seek too far in cache: {} < {seek_pos} < {}",
                self.global_offset,
                self.global_offset.saturating_add(self.bs.remaining() as u64)
            )));
        }

        self.invalidate_peek();
        self.bytestream_offset = bs_seek_offset;
        Ok(())
    }

    fn is_eof(&self) -> bool {
        self.eof
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct VecBlockSource {
        blocks: VecDeque<VlcFrame>,
    }

    impl VecBlockSource {
        fn from_slices(slices: &[&[u8]]) -> Self {
            Self {
                blocks: slices.iter().map(|s| VlcFrame::new(s.to_vec())).collect(),
            }
        }
    }

    impl BlockStreamInterface for VecBlockSource {
        fn read_next_block(&mut self) -> Option<VlcFrame> {
            self.blocks.pop_front()
        }
    }

    struct PatternBlockSource {
        block_size: usize,
        remaining_blocks: usize,
        next_byte: u8,
    }

    impl BlockStreamInterface for PatternBlockSource {
        fn read_next_block(&mut self) -> Option<VlcFrame> {
            if self.remaining_blocks == 0 {
                return None;
            }
            self.remaining_blocks -= 1;
            let fill = self.next_byte;
            self.next_byte = self.next_byte.wrapping_add(1);
            Some(VlcFrame::new(vec![fill; self.block_size]))
        }
    }

    #[test]
    fn chunks_source_stream_peek_read_skip_reset_and_eof() {
        let src = VecBlockSource::from_slices(&[b"hello", b" ", b"world"]);
        let mut stream = ChunksSourceStream::new(src);

        assert_eq!(stream.peek(3), b"hel");
        assert_eq!(stream.peek(10), b"hello");
        assert!(!stream.is_eof());

        let mut out = [0u8; 7];
        assert_eq!(stream.read(&mut out), Ok(7));
        assert_eq!(&out, b"hello w");

        assert_eq!(stream.skip(2), Ok(2));
        let mut tail = [0u8; 4];
        assert_eq!(stream.read(&mut tail), Ok(2));
        assert_eq!(&tail[..2], b"ld");
        assert!(stream.is_eof());
        assert_eq!(stream.peek(4), b"");
        assert!(stream.seek(0).is_err());

        stream.source_mut().blocks.push_back(VlcFrame::new(b"again".to_vec()));
        stream.reset();
        assert!(!stream.is_eof());
        assert_eq!(stream.peek(5), b"again");
    }

    #[test]
    fn buffered_chunks_source_stream_peek_read_and_seek_within_cache() {
        let src = VecBlockSource::from_slices(&[b"abcd", b"efgh", b"ijkl"]);
        let mut stream = BufferedChunksSourceStream::new(src);

        assert_eq!(stream.peek(6), b"abcdef");

        let mut first = [0u8; 5];
        assert_eq!(stream.read(&mut first), Ok(5));
        assert_eq!(&first, b"abcde");
        assert_eq!(stream.position(), 5);

        // Seek backward into cached first block and verify read matches.
        assert_eq!(stream.seek(2), Ok(()));
        let mut mid = [0u8; 6];
        assert_eq!(stream.read(&mut mid), Ok(6));
        assert_eq!(&mid, b"cdefgh");

        // Seek forward into unpulled block; fills from source automatically.
        assert_eq!(stream.seek(9), Ok(()));
        let mut end = [0u8; 4];
        assert_eq!(stream.read(&mut end), Ok(3));
        assert_eq!(&end[..3], b"jkl");

        // Seeking past EOF fails.
        assert!(stream.seek(13).is_err());
    }

    #[test]
    fn buffered_chunks_source_stream_trims_past_max_backend() {
        // 6 blocks * 1 MiB = 6 MiB, exceeding MAX_BACKEND (5 MiB) by 1 MiB >= MIN_BACKEND_CLEANUP.
        let src = PatternBlockSource {
            block_size: 1024 * 1024,
            remaining_blocks: 6,
            next_byte: 0x10,
        };
        let mut stream = BufferedChunksSourceStream::new(src);

        let mut buf = vec![0u8; 6 * 1024 * 1024];
        let mut total = 0;
        while total < buf.len() {
            let n = stream.read(&mut buf[total..]).expect("read succeeds");
            if n == 0 {
                break;
            }
            total += n;
        }
        assert_eq!(total, 6 * 1024 * 1024);
        assert_eq!(stream.global_offset(), 1024 * 1024);
        assert_eq!(stream.bytestream_offset(), BufferedChunksSourceStream::<PatternBlockSource>::MAX_BACKEND);

        // Seeking before global_offset fails, seeking to global_offset succeeds.
        assert!(stream.seek(0).is_err());
        assert_eq!(stream.seek(1024 * 1024), Ok(()));
        let mut byte = [0u8; 1];
        assert_eq!(stream.read(&mut byte), Ok(1));
        assert_eq!(byte[0], 0x11);

        stream.reset();
        assert_eq!(stream.global_offset(), 0);
        assert_eq!(stream.bytestream_offset(), 0);
    }

    #[test]
    fn make_stream_handle_supports_io_read_seek_and_control_queries() {
        let src = VecBlockSource::from_slices(&[b"stream-data"]);
        let mut buffered = BufferedChunksSourceStream::new(src);
        let mut handle = buffered.make_stream();

        assert_eq!(
            handle.control(StreamControlQuery::GetSize),
            Ok(StreamControlValue::Size(0))
        );
        assert_eq!(
            handle.control(StreamControlQuery::CanSeek),
            Ok(StreamControlValue::Bool(false))
        );
        assert_eq!(
            handle.control(StreamControlQuery::GetPtsDelay),
            Ok(StreamControlValue::Tick(DEFAULT_PTS_DELAY))
        );
        assert!(handle.control(StreamControlQuery::Other(999)).is_err());

        let mut out = Vec::new();
        assert_eq!(IoRead::read_to_end(&mut handle, &mut out).expect("io read"), 11);
        assert_eq!(out, b"stream-data");

        assert_eq!(IoSeek::seek(&mut handle, SeekFrom::Start(7)).expect("seek"), 7);
        let mut tail = [0u8; 4];
        assert_eq!(IoRead::read(&mut handle, &mut tail).expect("io read tail"), 4);
        assert_eq!(&tail, b"data");
        assert!(IoSeek::seek(&mut handle, SeekFrom::Current(0)).is_err());
    }
}
