//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/SegmentChunk.cpp`
//! (and its header interface `modules/demux/adaptive/playlist/SegmentChunk.hpp`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2014 - 2015 VideoLAN Authors
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later)
//! as published by the Free Software Foundation.

use std::fmt;

use crate::prelude::*;

/// Frame/block header flag (`VLC_FRAME_FLAG_HEADER` / `BLOCK_FLAG_HEADER` in `vlc_frame.h`).
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;

/// Adaptive container / elementary stream format (`adaptive::StreamFormat::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamFormat {
    #[default]
    Unsupported,
    Mpeg2Ts,
    Mp4,
    WebM,
    Ogg,
    WebVtt,
    Ttml,
    PackedAac,
    PackedMp3,
    PackedAc3,
    Unknown,
}

impl StreamFormat {
    /// Upstream `StreamFormat::PEEK_SIZE`.
    pub const PEEK_SIZE: usize = 4096;

    /// Returns the human-readable format identifier matching `StreamFormat::str()`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unsupported => "Unsupported",
            Self::Mpeg2Ts => "TS",
            Self::Mp4 => "MP4",
            Self::WebM => "WebM",
            Self::Ogg => "Ogg",
            Self::WebVtt => "WebVTT",
            Self::Ttml => "TTML",
            Self::PackedAac => "AAC",
            Self::PackedMp3 => "MP3",
            Self::PackedAc3 => "AC3",
            Self::Unknown => "Unknown",
        }
    }
}

impl fmt::Display for StreamFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// HTTP/chunk request status (`adaptive::http::RequestStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RequestStatus {
    #[default]
    Success,
    Redirection,
    GenericError,
    NotFound,
    Unauthorized,
    Forbidden,
    Timeout,
    Unknown,
}

/// Abstract chunk data source (`adaptive::http::AbstractChunkSource` / `ChunkInterface`).
pub trait ChunkSource {
    fn content_type(&self) -> &str;
    fn request_status(&self) -> RequestStatus;
    fn read_block(&mut self) -> Option<VlcFrame>;
    fn read(&mut self, size: usize) -> Option<VlcFrame>;
    fn has_more_data(&self) -> bool;
    fn bytes_read(&self) -> usize;

    fn start_byte_in_file(&self) -> u64 {
        0
    }

    fn recycle(&mut self) {}
}

/// Minimal representation interface queried by `SegmentChunk::getStreamFormat()`.
pub trait RepresentationStreamFormat {
    fn stream_format(&self) -> StreamFormat;
}

/// Concrete representation stream-format descriptor (`BaseRepresentation` stub).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RepresentationInfo {
    pub format: StreamFormat,
}

impl RepresentationInfo {
    pub const fn new(format: StreamFormat) -> Self {
        Self { format }
    }
}

impl RepresentationStreamFormat for RepresentationInfo {
    fn stream_format(&self) -> StreamFormat {
        self.format
    }
}

/// Decryption session interface (`adaptive::encryption::CommonEncryptionSession`).
pub trait EncryptionSession {
    /// Decrypts `buf` in-place and returns the resulting valid byte count (`i_buffer`).
    fn decrypt(&mut self, buf: &mut [u8], last: bool) -> usize;

    /// Finalizes and closes the decryption session.
    fn close(&mut self);
}

/// Adaptive playlist media segment chunk (`adaptive::playlist::SegmentChunk`).
///
/// Extends `AbstractChunk` behavior with optional `BaseRepresentation` stream-format
/// fallback, discontinuity tracking, and per-download `CommonEncryptionSession` decryption.
pub struct SegmentChunk {
    pub discontinuity: bool,
    pub discontinuity_sequence_number: u64,
    pub sequence: u64,
    source: Option<Box<dyn ChunkSource>>,
    bytes_read: usize,
    rep: Option<Box<dyn RepresentationStreamFormat>>,
    format: StreamFormat,
    encryption_session: Option<Box<dyn EncryptionSession>>,
}

impl SegmentChunk {
    /// Constructs a new `SegmentChunk` (`SegmentChunk::SegmentChunk`).
    pub fn new(
        source: Option<Box<dyn ChunkSource>>,
        rep: Option<Box<dyn RepresentationStreamFormat>>,
    ) -> Self {
        Self {
            discontinuity: false,
            discontinuity_sequence_number: 0,
            sequence: 0,
            source,
            bytes_read: 0,
            rep,
            format: StreamFormat::default(),
            encryption_session: None,
        }
    }

    /// Decrypts a downloaded frame in-place when an encryption session is attached
    /// (`SegmentChunk::decrypt`).
    pub fn decrypt(&mut self, block: &mut VlcFrame) -> bool {
        if self.encryption_session.is_some() {
            let is_last = !self.has_more_data();
            if let Some(ref mut session) = self.encryption_session {
                let new_len = session.decrypt(&mut block.data, is_last);
                block.data.truncate(new_len.min(block.data.len()));
                if is_last {
                    session.close();
                }
            }
        }
        true
    }

    /// Download hook invoked by `AbstractChunk::doRead` (`SegmentChunk::onDownload`).
    pub fn on_download(&mut self, block: &mut VlcFrame) {
        let _ = self.decrypt(block);
    }

    /// Returns the chunk's `StreamFormat`, falling back to `rep` when `format` is
    /// `StreamFormat::Unsupported` (`SegmentChunk::getStreamFormat`).
    pub fn get_stream_format(&self) -> StreamFormat {
        if self.format == StreamFormat::default() {
            if let Some(ref rep) = self.rep {
                return rep.stream_format();
            }
        }
        self.format
    }

    /// Overrides the chunk's stream format (`SegmentChunk::setStreamFormat`).
    pub fn set_stream_format(&mut self, format: StreamFormat) {
        self.format = format;
    }

    /// Replaces any existing encryption session with `session`
    /// (`SegmentChunk::setEncryptionSession`).
    pub fn set_encryption_session(&mut self, session: Option<Box<dyn EncryptionSession>>) {
        self.encryption_session = session;
    }

    /// Returns the source MIME content type (`AbstractChunk::getContentType`).
    pub fn content_type(&self) -> &str {
        self.source.as_ref().map_or("", |s| s.content_type())
    }

    /// Returns the source request status (`AbstractChunk::getRequestStatus`).
    pub fn request_status(&self) -> RequestStatus {
        self.source
            .as_ref()
            .map_or(RequestStatus::GenericError, |s| s.request_status())
    }

    /// Returns total bytes read through this chunk (`AbstractChunk::getBytesRead`).
    pub const fn bytes_read(&self) -> usize {
        self.bytes_read
    }

    /// Returns whether the underlying source has remaining data (`AbstractChunk::hasMoreData`).
    pub fn has_more_data(&self) -> bool {
        self.source.as_ref().is_some_and(|s| s.has_more_data())
    }

    /// Returns the starting byte offset in the remote file (`AbstractChunk::getStartByteInFile`).
    pub fn start_byte_in_file(&self) -> u64 {
        self.source
            .as_ref()
            .map_or(0, |s| s.start_byte_in_file())
    }

    /// Reads the next full block from the underlying source (`AbstractChunk::readBlock`).
    pub fn read_block(&mut self) -> Option<VlcFrame> {
        self.do_read(0, true)
    }

    /// Reads up to `size` bytes from the underlying source (`AbstractChunk::read`).
    pub fn read(&mut self, size: usize) -> Option<VlcFrame> {
        self.do_read(size, false)
    }

    fn do_read(&mut self, size: usize, is_block: bool) -> Option<VlcFrame> {
        let mut block = {
            let source = self.source.as_mut()?;
            if is_block {
                source.read_block()
            } else {
                source.read(size)
            }
        }?;

        if self.bytes_read == 0 {
            block.flags |= BLOCK_FLAG_HEADER;
        }
        self.bytes_read += block.data.len();
        self.on_download(&mut block);
        block.flags &= !BLOCK_FLAG_HEADER;
        Some(block)
    }
}

impl Drop for SegmentChunk {
    fn drop(&mut self) {
        self.encryption_session.take();
        if let Some(ref mut source) = self.source {
            source.recycle();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct MockSource {
        blocks: VecDeque<VlcFrame>,
        bytes_read: usize,
        content_type: String,
        recycled: Arc<AtomicUsize>,
    }

    impl MockSource {
        fn new(blocks: Vec<Vec<u8>>, recycled: Arc<AtomicUsize>) -> Self {
            Self {
                blocks: blocks.into_iter().map(VlcFrame::new).collect(),
                bytes_read: 0,
                content_type: "video/mp4".to_string(),
                recycled,
            }
        }
    }

    impl ChunkSource for MockSource {
        fn content_type(&self) -> &str {
            &self.content_type
        }

        fn request_status(&self) -> RequestStatus {
            RequestStatus::Success
        }

        fn read_block(&mut self) -> Option<VlcFrame> {
            let frame = self.blocks.pop_front()?;
            self.bytes_read += frame.data.len();
            Some(frame)
        }

        fn read(&mut self, size: usize) -> Option<VlcFrame> {
            let mut frame = self.blocks.pop_front()?;
            if frame.data.len() > size {
                let rest = frame.data.split_off(size);
                self.blocks.push_front(VlcFrame::new(rest));
            }
            self.bytes_read += frame.data.len();
            Some(frame)
        }

        fn has_more_data(&self) -> bool {
            !self.blocks.is_empty()
        }

        fn bytes_read(&self) -> usize {
            self.bytes_read
        }

        fn recycle(&mut self) {
            self.recycled.fetch_add(1, Ordering::SeqCst);
        }
    }

    struct MockEncryption {
        xor_key: u8,
        trim_last: usize,
        closes: Arc<AtomicUsize>,
        drops: Arc<AtomicUsize>,
        saw_header_flag: bool,
    }

    impl MockEncryption {
        fn new(
            xor_key: u8,
            trim_last: usize,
            closes: Arc<AtomicUsize>,
            drops: Arc<AtomicUsize>,
        ) -> Self {
            Self {
                xor_key,
                trim_last,
                closes,
                drops,
                saw_header_flag: false,
            }
        }
    }

    impl EncryptionSession for MockEncryption {
        fn decrypt(&mut self, buf: &mut [u8], last: bool) -> usize {
            for b in buf.iter_mut() {
                *b ^= self.xor_key;
            }
            if last {
                self.saw_header_flag = true;
                buf.len().saturating_sub(self.trim_last)
            } else {
                buf.len()
            }
        }

        fn close(&mut self) {
            self.closes.fetch_add(1, Ordering::SeqCst);
        }
    }

    impl Drop for MockEncryption {
        fn drop(&mut self) {
            self.drops.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn constructor_defaults_and_stream_format_fallback() {
        let rep = Box::new(RepresentationInfo::new(StreamFormat::Mp4));
        let mut chunk = SegmentChunk::new(None, Some(rep));

        assert!(!chunk.discontinuity);
        assert_eq!(chunk.discontinuity_sequence_number, 0);
        assert_eq!(chunk.sequence, 0);
        assert_eq!(chunk.bytes_read(), 0);
        assert_eq!(chunk.get_stream_format(), StreamFormat::Mp4);

        chunk.set_stream_format(StreamFormat::Mpeg2Ts);
        assert_eq!(chunk.get_stream_format(), StreamFormat::Mpeg2Ts);

        let bare = SegmentChunk::new(None, None);
        assert_eq!(bare.get_stream_format(), StreamFormat::Unsupported);
    }

    #[test]
    fn decrypt_transforms_blocks_and_closes_on_last() {
        let recycled = Arc::new(AtomicUsize::new(0));
        let closes = Arc::new(AtomicUsize::new(0));
        let drops = Arc::new(AtomicUsize::new(0));

        let src = Box::new(MockSource::new(
            vec![vec![0x10 ^ 0xAA, 0x20 ^ 0xAA], vec![0x30 ^ 0xAA, 0x40 ^ 0xAA, 0xFF]],
            Arc::clone(&recycled),
        ));
        let mut chunk = SegmentChunk::new(Some(src), None);
        chunk.set_encryption_session(Some(Box::new(MockEncryption::new(
            0xAA,
            1,
            Arc::clone(&closes),
            Arc::clone(&drops),
        ))));

        let first = chunk.read_block().expect("first block");
        assert_eq!(first.data, vec![0x10, 0x20]);
        assert_eq!(first.flags & BLOCK_FLAG_HEADER, 0);
        assert_eq!(closes.load(Ordering::SeqCst), 0);
        assert_eq!(chunk.bytes_read(), 2);
        assert!(chunk.has_more_data());

        let second = chunk.read(3).expect("second block");
        assert_eq!(second.data, vec![0x30, 0x40]);
        assert_eq!(closes.load(Ordering::SeqCst), 1);
        assert_eq!(chunk.bytes_read(), 5);
        assert!(!chunk.has_more_data());
        assert_eq!(chunk.content_type(), "video/mp4");
        assert_eq!(chunk.request_status(), RequestStatus::Success);
    }

    #[test]
    fn set_encryption_session_replaces_old_and_drop_recycles_source() {
        let recycled = Arc::new(AtomicUsize::new(0));
        let closes = Arc::new(AtomicUsize::new(0));
        let drops = Arc::new(AtomicUsize::new(0));

        let src = Box::new(MockSource::new(vec![], Arc::clone(&recycled)));
        let mut chunk = SegmentChunk::new(Some(src), None);

        chunk.set_encryption_session(Some(Box::new(MockEncryption::new(
            0x11,
            0,
            Arc::clone(&closes),
            Arc::clone(&drops),
        ))));
        assert_eq!(drops.load(Ordering::SeqCst), 0);

        chunk.set_encryption_session(Some(Box::new(MockEncryption::new(
            0x22,
            0,
            Arc::clone(&closes),
            Arc::clone(&drops),
        ))));
        assert_eq!(drops.load(Ordering::SeqCst), 1);

        drop(chunk);
        assert_eq!(drops.load(Ordering::SeqCst), 2);
        assert_eq!(recycled.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn decrypt_without_session_is_noop() {
        let mut chunk = SegmentChunk::new(None, None);
        let mut frame = VlcFrame::new(vec![1, 2, 3, 4]);
        assert!(chunk.decrypt(&mut frame));
        chunk.on_download(&mut frame);
        assert_eq!(frame.data, vec![1, 2, 3, 4]);
    }
}
