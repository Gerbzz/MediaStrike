//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/SegmentChunk.hpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/demux/adaptive/playlist/SegmentChunk.hpp`
//!   (with associated semantics from `SegmentChunk.cpp`, `http/Chunk.h`,
//!   `StreamFormat.hpp`, and `encryption/CommonEncryption.hpp`).
//! - Copyright (C) 2014 - 2015 VideoLAN Authors
//! - License: LGPL-2.1-or-later OR GPL-2.0-or-later (per upstream VLC licensing).

#[allow(unused_imports)]
use crate::prelude::*;
use std::sync::Arc;

/// Frame header flag (`VLC_FRAME_FLAG_HEADER` / `BLOCK_FLAG_HEADER` in `vlc_frame.h`).
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;

/// Adaptive stream container/payload format (`adaptive::StreamFormat::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamFormatType {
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

/// Stream format wrapper (`adaptive::StreamFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct StreamFormat {
    kind: StreamFormatType,
}

impl StreamFormat {
    /// Number of bytes needed when probing stream format (`StreamFormat::PEEK_SIZE`).
    pub const PEEK_SIZE: usize = 4096;

    pub const fn new(kind: StreamFormatType) -> Self {
        Self { kind }
    }

    pub fn from_mime(mime: &str) -> Self {
        let lower = mime.to_ascii_lowercase();
        let kind = match lower.split(';').next().unwrap_or("").trim() {
            "video/mp2t" => StreamFormatType::Mpeg2Ts,
            "video/mp4" | "audio/mp4" | "application/mp4" => StreamFormatType::Mp4,
            "video/webm" | "audio/webm" => StreamFormatType::WebM,
            "application/ogg" | "audio/ogg" | "video/ogg" => StreamFormatType::Ogg,
            "text/vtt" => StreamFormatType::WebVtt,
            "application/ttml+xml" => StreamFormatType::Ttml,
            "audio/aac" | "audio/aacp" => StreamFormatType::PackedAac,
            "audio/mpeg" => StreamFormatType::PackedMp3,
            "audio/ac3" => StreamFormatType::PackedAc3,
            "" => StreamFormatType::Unsupported,
            _ => StreamFormatType::Unknown,
        };
        Self { kind }
    }

    pub const fn as_type(self) -> StreamFormatType {
        self.kind
    }

    pub const fn as_str(self) -> &'static str {
        match self.kind {
            StreamFormatType::Unsupported => "Unsupported",
            StreamFormatType::Mpeg2Ts => "TS",
            StreamFormatType::Mp4 => "MP4",
            StreamFormatType::WebM => "WebM",
            StreamFormatType::Ogg => "Ogg",
            StreamFormatType::WebVtt => "WebVTT",
            StreamFormatType::Ttml => "TTML",
            StreamFormatType::PackedAac => "Packed AAC",
            StreamFormatType::PackedMp3 => "Packed MP3",
            StreamFormatType::PackedAc3 => "Packed AC3",
            StreamFormatType::Unknown => "Unknown",
        }
    }
}

impl From<StreamFormatType> for StreamFormat {
    fn from(kind: StreamFormatType) -> Self {
        Self::new(kind)
    }
}

/// HTTP request status (`adaptive::http::RequestStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RequestStatus {
    #[default]
    Success,
    Redirection,
    Unauthorized,
    NotFound,
    GenericError,
}

/// Adaptive chunk kind (`adaptive::http::ChunkType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChunkType {
    Segment,
    Init,
    Index,
    Playlist,
    Key,
}

/// Inclusive-start / exclusive-or-open-end byte range (`adaptive::http::BytesRange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct BytesRange {
    bytes_start: usize,
    bytes_end: usize,
}

impl Default for BytesRange {
    /// Mirrors `BytesRange::BytesRange()`: `(2, 1)` so `is_valid()` is `false`.
    fn default() -> Self {
        Self {
            bytes_start: 2,
            bytes_end: 1,
        }
    }
}

impl BytesRange {
    pub const fn new(start: usize, end: usize) -> Self {
        Self {
            bytes_start: start,
            bytes_end: end,
        }
    }

    pub const fn is_valid(&self) -> bool {
        if self.bytes_end < self.bytes_start {
            self.bytes_end == 0
        } else {
            true
        }
    }

    pub const fn start_byte(&self) -> usize {
        self.bytes_start
    }

    pub const fn end_byte(&self) -> usize {
        self.bytes_end
    }
}

/// Chunk read interface (`adaptive::http::ChunkInterface`).
pub trait ChunkInterface {
    fn content_type(&self) -> &str;
    fn request_status(&self) -> RequestStatus;
    fn read_block(&mut self) -> Option<VlcFrame>;
    fn read(&mut self, size: usize) -> Option<VlcFrame>;
    fn has_more_data(&self) -> bool;
    fn bytes_read(&self) -> usize;
}

/// Chunk data source interface (`adaptive::http::AbstractChunkSource`).
pub trait AbstractChunkSource: ChunkInterface {
    fn bytes_range(&self) -> &BytesRange;
    fn chunk_type(&self) -> ChunkType;
    fn storage_id(&self) -> &str;
    fn recycle(&mut self);
}

/// Segment decryption session interface (`adaptive::encryption::CommonEncryptionSession`).
pub trait CommonEncryptionSession {
    /// Decrypts `data` in place, returning the valid decrypted byte count.
    fn decrypt(&mut self, data: &mut [u8], is_last: bool) -> usize;
    /// Finalizes and closes the encryption session.
    fn close(&mut self);
}

/// Representation metadata provider (`adaptive::playlist::BaseRepresentation`).
pub trait BaseRepresentation {
    fn stream_format(&self) -> StreamFormat;
}

/// Base chunk wrapper (`adaptive::http::AbstractChunk`).
pub struct AbstractChunk {
    source: Option<Box<dyn AbstractChunkSource>>,
    bytes_read: usize,
}

impl AbstractChunk {
    pub fn new(source: Box<dyn AbstractChunkSource>) -> Self {
        Self {
            source: Some(source),
            bytes_read: 0,
        }
    }

    pub fn content_type(&self) -> &str {
        self.source
            .as_deref()
            .map_or("", ChunkInterface::content_type)
    }

    pub fn request_status(&self) -> RequestStatus {
        self.source
            .as_deref()
            .map_or(RequestStatus::GenericError, ChunkInterface::request_status)
    }

    pub const fn bytes_read(&self) -> usize {
        self.bytes_read
    }

    pub fn has_more_data(&self) -> bool {
        self.source
            .as_deref()
            .is_some_and(ChunkInterface::has_more_data)
    }

    pub fn start_byte_in_file(&self) -> u64 {
        let Some(source) = self.source.as_deref() else {
            return 0;
        };
        let range = source.bytes_range();
        if !range.is_valid() {
            return 0;
        }
        range.start_byte() as u64
    }

    fn fetch_raw(&mut self, size: usize, is_block: bool) -> Option<VlcFrame> {
        let source = self.source.as_deref_mut()?;
        let mut frame = if is_block {
            source.read_block()?
        } else {
            source.read(size)?
        };
        if self.bytes_read == 0 {
            frame.flags |= BLOCK_FLAG_HEADER;
        }
        self.bytes_read = self.bytes_read.saturating_add(frame.data.len());
        Some(frame)
    }
}

impl Drop for AbstractChunk {
    fn drop(&mut self) {
        if let Some(mut source) = self.source.take() {
            source.recycle();
        }
    }
}

/// Media segment chunk (`adaptive::playlist::SegmentChunk`).
pub struct SegmentChunk {
    chunk: AbstractChunk,
    pub discontinuity: bool,
    pub discontinuity_sequence_number: u64,
    pub sequence: u64,
    rep: Option<Arc<dyn BaseRepresentation>>,
    format: StreamFormat,
    encryption_session: Option<Box<dyn CommonEncryptionSession>>,
}

impl SegmentChunk {
    /// Constructs a `SegmentChunk` from a chunk source and optional parent representation.
    pub fn new(
        source: Box<dyn AbstractChunkSource>,
        rep: Option<Arc<dyn BaseRepresentation>>,
    ) -> Self {
        Self {
            chunk: AbstractChunk::new(source),
            discontinuity: false,
            discontinuity_sequence_number: 0,
            sequence: 0,
            rep,
            format: StreamFormat::default(),
            encryption_session: None,
        }
    }

    /// Replaces the active encryption session (`SegmentChunk::setEncryptionSession`).
    pub fn set_encryption_session(&mut self, session: Option<Box<dyn CommonEncryptionSession>>) {
        self.encryption_session = session;
    }

    /// Returns the explicit format if set, otherwise falls back to the representation format.
    pub fn stream_format(&self) -> StreamFormat {
        if self.format == StreamFormat::default() {
            if let Some(rep) = &self.rep {
                return rep.stream_format();
            }
        }
        self.format
    }

    /// Overrides the chunk's stream format (`SegmentChunk::setStreamFormat`).
    pub fn set_stream_format(&mut self, format: StreamFormat) {
        self.format = format;
    }

    /// Returns the starting byte offset in the underlying file (`AbstractChunk::getStartByteInFile`).
    pub fn start_byte_in_file(&self) -> u64 {
        self.chunk.start_byte_in_file()
    }

    /// Returns whether an encryption session is currently attached.
    pub fn has_encryption_session(&self) -> bool {
        self.encryption_session.is_some()
    }

    /// Returns a reference to the parent representation, if present.
    pub fn representation(&self) -> Option<&dyn BaseRepresentation> {
        self.rep.as_deref()
    }

    /// Decrypts the downloaded frame payload if an encryption session is active.
    pub fn decrypt(&mut self, frame: &mut VlcFrame) -> bool {
        let is_last = !self.has_more_data();
        if let Some(session) = self.encryption_session.as_deref_mut() {
            let decrypted_len = session.decrypt(&mut frame.data, is_last);
            let clamped = decrypted_len.min(frame.data.len());
            frame.data.truncate(clamped);
            if is_last {
                session.close();
            }
        }
        true
    }

    /// Hook invoked after each chunk read (`SegmentChunk::onDownload`).
    pub fn on_download(&mut self, frame: &mut VlcFrame) {
        let _ = self.decrypt(frame);
    }

    fn do_read(&mut self, size: usize, is_block: bool) -> Option<VlcFrame> {
        let mut frame = self.chunk.fetch_raw(size, is_block)?;
        self.on_download(&mut frame);
        frame.flags &= !BLOCK_FLAG_HEADER;
        Some(frame)
    }
}

impl ChunkInterface for SegmentChunk {
    fn content_type(&self) -> &str {
        self.chunk.content_type()
    }

    fn request_status(&self) -> RequestStatus {
        self.chunk.request_status()
    }

    fn read_block(&mut self) -> Option<VlcFrame> {
        self.do_read(0, true)
    }

    fn read(&mut self, size: usize) -> Option<VlcFrame> {
        self.do_read(size, false)
    }

    fn has_more_data(&self) -> bool {
        self.chunk.has_more_data()
    }

    fn bytes_read(&self) -> usize {
        self.chunk.bytes_read()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    struct MockSource {
        chunks: Vec<Vec<u8>>,
        offset: usize,
        bytes_read: usize,
        range: BytesRange,
        content_type: String,
        storage_id: String,
        recycled: Rc<Cell<bool>>,
    }

    impl MockSource {
        fn new(chunks: Vec<Vec<u8>>, range: BytesRange, recycled: Rc<Cell<bool>>) -> Self {
            Self {
                chunks,
                offset: 0,
                bytes_read: 0,
                range,
                content_type: "video/mp4".to_string(),
                storage_id: "seg-1".to_string(),
                recycled,
            }
        }
    }

    impl ChunkInterface for MockSource {
        fn content_type(&self) -> &str {
            &self.content_type
        }

        fn request_status(&self) -> RequestStatus {
            RequestStatus::Success
        }

        fn read_block(&mut self) -> Option<VlcFrame> {
            if self.offset >= self.chunks.len() {
                return None;
            }
            let data = self.chunks[self.offset].clone();
            self.offset += 1;
            self.bytes_read += data.len();
            Some(VlcFrame::new(data))
        }

        fn read(&mut self, size: usize) -> Option<VlcFrame> {
            let mut frame = self.read_block()?;
            frame.data.truncate(size);
            Some(frame)
        }

        fn has_more_data(&self) -> bool {
            self.offset < self.chunks.len()
        }

        fn bytes_read(&self) -> usize {
            self.bytes_read
        }
    }

    impl AbstractChunkSource for MockSource {
        fn bytes_range(&self) -> &BytesRange {
            &self.range
        }

        fn chunk_type(&self) -> ChunkType {
            ChunkType::Segment
        }

        fn storage_id(&self) -> &str {
            &self.storage_id
        }

        fn recycle(&mut self) {
            self.recycled.set(true);
        }
    }

    struct MockRep(StreamFormat);

    impl BaseRepresentation for MockRep {
        fn stream_format(&self) -> StreamFormat {
            self.0
        }
    }

    struct XorSession {
        key: u8,
        trim_last: usize,
        closed: Rc<Cell<bool>>,
    }

    impl CommonEncryptionSession for XorSession {
        fn decrypt(&mut self, data: &mut [u8], is_last: bool) -> usize {
            for b in data.iter_mut() {
                *b ^= self.key;
            }
            if is_last {
                data.len().saturating_sub(self.trim_last)
            } else {
                data.len()
            }
        }

        fn close(&mut self) {
            self.closed.set(true);
        }
    }

    #[test]
    fn defaults_and_format_fallback() {
        let recycled = Rc::new(Cell::new(false));
        let source = Box::new(MockSource::new(
            vec![vec![1, 2, 3]],
            BytesRange::new(512, 1024),
            Rc::clone(&recycled),
        ));
        let rep = Arc::new(MockRep(StreamFormat::new(StreamFormatType::Mp4)));
        let mut chunk = SegmentChunk::new(source, Some(rep));

        assert!(!chunk.discontinuity);
        assert_eq!(chunk.discontinuity_sequence_number, 0);
        assert_eq!(chunk.sequence, 0);
        assert_eq!(chunk.start_byte_in_file(), 512);
        assert_eq!(chunk.stream_format().as_type(), StreamFormatType::Mp4);

        chunk.set_stream_format(StreamFormat::new(StreamFormatType::Mpeg2Ts));
        assert_eq!(chunk.stream_format().as_type(), StreamFormatType::Mpeg2Ts);

        drop(chunk);
        assert!(recycled.get());
    }

    #[test]
    fn decrypts_blocks_and_closes_session_on_last_block() {
        let recycled = Rc::new(Cell::new(false));
        let closed = Rc::new(Cell::new(false));

        let plain1 = b"ABCD".to_vec();
        let plain2 = b"EFGH".to_vec();
        let key = 0x5Au8;
        let enc1: Vec<u8> = plain1.iter().map(|b| b ^ key).collect();
        let enc2: Vec<u8> = plain2.iter().map(|b| b ^ key).collect();

        let source = Box::new(MockSource::new(
            vec![enc1, enc2],
            BytesRange::default(),
            Rc::clone(&recycled),
        ));
        let mut chunk = SegmentChunk::new(source, None);
        assert_eq!(chunk.start_byte_in_file(), 0);
        assert_eq!(chunk.content_type(), "video/mp4");
        assert_eq!(chunk.request_status(), RequestStatus::Success);

        chunk.set_encryption_session(Some(Box::new(XorSession {
            key,
            trim_last: 1,
            closed: Rc::clone(&closed),
        })));
        assert!(chunk.has_encryption_session());

        let f1 = chunk.read_block().expect("first block");
        assert_eq!(f1.data, b"ABCD");
        assert_eq!(f1.flags & BLOCK_FLAG_HEADER, 0);
        assert!(!closed.get());
        assert!(chunk.has_more_data());
        assert_eq!(chunk.bytes_read(), 4);

        let f2 = chunk.read_block().expect("second block");
        assert_eq!(f2.data, b"EFG");
        assert!(closed.get());
        assert!(!chunk.has_more_data());
        assert_eq!(chunk.bytes_read(), 8);
        assert!(chunk.read_block().is_none());
    }

    #[test]
    fn read_sized_and_clear_encryption_session() {
        let recycled = Rc::new(Cell::new(false));
        let closed = Rc::new(Cell::new(false));
        let source = Box::new(MockSource::new(
            vec![b"hello world".to_vec()],
            BytesRange::new(0, 11),
            Rc::clone(&recycled),
        ));
        let mut chunk = SegmentChunk::new(source, None);
        chunk.set_encryption_session(Some(Box::new(XorSession {
            key: 0x11,
            trim_last: 0,
            closed,
        })));
        assert!(chunk.has_encryption_session());
        chunk.set_encryption_session(None);
        assert!(!chunk.has_encryption_session());

        let frame = chunk.read(5).expect("sized read");
        assert_eq!(frame.data, b"hello");
        assert_eq!(chunk.bytes_read(), 5);
        assert!(!chunk.has_more_data());
    }

    #[test]
    fn bytes_range_and_mime_parsing() {
        assert!(!BytesRange::default().is_valid());
        assert!(BytesRange::new(100, 0).is_valid());
        assert!(BytesRange::new(100, 200).is_valid());
        assert!(!BytesRange::new(200, 100).is_valid());

        assert_eq!(
            StreamFormat::from_mime("video/mp2t; codecs=\"avc1\"").as_type(),
            StreamFormatType::Mpeg2Ts
        );
        assert_eq!(
            StreamFormat::from_mime("text/vtt").as_str(),
            "WebVTT"
        );
        assert_eq!(StreamFormat::PEEK_SIZE, 4096);
    }
}
