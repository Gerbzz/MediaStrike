//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/tools/Retrieve.cpp`
//! (and its paired declaration `modules/demux/adaptive/tools/Retrieve.hpp`).
//!
//! Provenance:
//! - Upstream file: `modules/demux/adaptive/tools/Retrieve.cpp`
//! - Upstream copyright: Copyright © 2015 - VideoLAN and VLC Authors
//! - Upstream license: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//!   (GPL-2.0-or-later).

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

/// Byte-range specification for HTTP chunk requests (`adaptive::http::BytesRange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct BytesRange {
    bytes_start: usize,
    bytes_end: usize,
}

impl BytesRange {
    /// Creates an invalid/unbounded byte range (`BytesRange()`).
    pub const fn empty() -> Self {
        Self {
            bytes_start: 0,
            bytes_end: 0,
        }
    }

    /// Creates a byte range `[start, end]` (`BytesRange(size_t start, size_t end)`).
    pub const fn new(start: usize, end: usize) -> Self {
        Self {
            bytes_start: start,
            bytes_end: end,
        }
    }

    /// Returns `true` if the byte range represents a valid non-empty span.
    pub const fn is_valid(&self) -> bool {
        self.bytes_start <= self.bytes_end && self.bytes_end > 0
    }

    /// Returns the inclusive start byte offset.
    pub const fn get_start_byte(&self) -> usize {
        self.bytes_start
    }

    /// Returns the inclusive end byte offset.
    pub const fn get_end_byte(&self) -> usize {
        self.bytes_end
    }
}

/// Adaptive source/chunk identifier (`adaptive::ID`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Id {
    id: String,
}

impl Default for Id {
    fn default() -> Self {
        Self::from_u64(0)
    }
}

impl Id {
    /// Constructs an `Id` from a string identifier.
    pub fn from_string(id: impl Into<String>) -> Self {
        Self { id: id.into() }
    }

    /// Constructs an `Id` from a numeric identifier (`ID(uint64_t = 0)`).
    pub fn from_u64(value: u64) -> Self {
        if value == 0 {
            Self { id: String::new() }
        } else {
            Self {
                id: value.to_string(),
            }
        }
    }

    /// Returns the string representation (`ID::str()`).
    pub fn as_str(&self) -> &str {
        &self.id
    }

    /// Returns `true` if the identifier is non-empty (`ID::isValid()`).
    pub fn is_valid(&self) -> bool {
        !self.id.is_empty()
    }
}

/// Chunk reading interface (`adaptive::http::ChunkInterface::readBlock`).
pub trait ChunkReader {
    /// Reads the next block from the chunk, or returns `None` on EOF/error.
    fn read_block(&mut self) -> Option<VlcFrame>;
}

/// Connection manager abstraction (`adaptive::http::AbstractConnectionManager`)
/// used to open an `HttpChunk` for a URI, ID, chunk type, and byte range.
pub trait ConnectionManager {
    /// Opens an HTTP chunk stream for the requested URI and range.
    fn open_chunk(
        &mut self,
        uri: &str,
        id: &Id,
        chunk_type: ChunkType,
        bytes_range: BytesRange,
    ) -> VlcResult<Box<dyn ChunkReader>>;
}

/// Shared adaptive demux resources (`adaptive::SharedResources`).
pub struct SharedResources {
    conn_manager: Option<Box<dyn ConnectionManager>>,
}

impl Default for SharedResources {
    fn default() -> Self {
        Self::new(None)
    }
}

impl SharedResources {
    /// Creates a new `SharedResources` container with an optional connection manager.
    pub fn new(conn_manager: Option<Box<dyn ConnectionManager>>) -> Self {
        Self { conn_manager }
    }

    /// Returns a mutable reference to the connection manager (`getConnManager()`).
    pub fn get_conn_manager(&mut self) -> Option<&mut (dyn ConnectionManager + 'static)> {
        self.conn_manager.as_deref_mut()
    }

    /// Replaces the active connection manager.
    pub fn set_conn_manager(&mut self, conn_manager: Option<Box<dyn ConnectionManager>>) {
        self.conn_manager = conn_manager;
    }
}

/// HTTP chunk handle (`adaptive::http::HTTPChunk`).
pub struct HttpChunk {
    reader: Box<dyn ChunkReader>,
}

impl HttpChunk {
    /// Constructs and opens an `HttpChunk` (`HTTPChunk::HTTPChunk(...)`).
    pub fn new(
        uri: &str,
        conn_manager: &mut dyn ConnectionManager,
        id: &Id,
        chunk_type: ChunkType,
        bytes_range: BytesRange,
    ) -> VlcResult<Self> {
        if uri.is_empty() {
            return Err(VlcError::InvalidArg("empty URI".to_string()));
        }
        let reader = conn_manager.open_chunk(uri, id, chunk_type, bytes_range)?;
        Ok(Self { reader })
    }

    /// Reads the next `VlcFrame` (`block_t *`) from the chunk (`readBlock()`).
    pub fn read_block(&mut self) -> Option<VlcFrame> {
        self.reader.read_block()
    }
}

/// Appends `block` to the end of `chain`, mirroring `block_ChainLastAppend(&pp_tail, p_block)`.
pub fn block_chain_last_append(chain: &mut Vec<VlcFrame>, block: VlcFrame) {
    chain.push(block);
}

/// Gathers a chain of `VlcFrame` blocks into a single contiguous `VlcFrame`,
/// mirroring `block_ChainGather(p_head)` from `<vlc_block.h>`.
///
/// Returns `None` if `chain` is empty.
pub fn block_chain_gather(mut chain: Vec<VlcFrame>) -> Option<VlcFrame> {
    if chain.is_empty() {
        return None;
    }
    if chain.len() == 1 {
        return chain.pop();
    }

    let total_bytes: usize = chain.iter().map(|b| b.data.len()).sum();
    let head = &chain[0];
    let mut gathered = VlcFrame {
        data: Vec::with_capacity(total_bytes),
        pts: head.pts,
        dts: head.dts,
        length: 0,
        flags: head.flags,
        nb_samples: 0,
    };

    for block in chain {
        gathered.length = gathered.length.saturating_add(block.length);
        gathered.nb_samples = gathered.nb_samples.saturating_add(block.nb_samples);
        gathered.data.extend_from_slice(&block.data);
    }

    Some(gathered)
}

/// Synchronous HTTP resource retrieval helper (`adaptive::Retrieve`).
pub struct Retrieve;

impl Retrieve {
    /// Retrieves the full payload at `uri` as a single gathered `VlcFrame`
    /// (`Retrieve::HTTP(SharedResources *, http::ChunkType, const std::string &uri)`).
    ///
    /// Returns `None` if no connection manager is available, `HttpChunk`
    /// construction fails, or zero blocks are read before EOF.
    pub fn http(resources: &mut SharedResources, chunk_type: ChunkType, uri: &str) -> Option<VlcFrame> {
        let conn_manager = resources.get_conn_manager()?;
        let mut datachunk =
            HttpChunk::new(uri, conn_manager, &Id::default(), chunk_type, BytesRange::empty())
                .ok()?;

        let mut chain: Vec<VlcFrame> = Vec::new();
        while let Some(block) = datachunk.read_block() {
            block_chain_last_append(&mut chain, block);
        }
        drop(datachunk);

        if chain.is_empty() {
            None
        } else {
            block_chain_gather(chain)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    struct VecChunkReader {
        blocks: VecDeque<VlcFrame>,
    }

    impl ChunkReader for VecChunkReader {
        fn read_block(&mut self) -> Option<VlcFrame> {
            self.blocks.pop_front()
        }
    }

    #[derive(Debug, PartialEq, Eq)]
    struct RecordedRequest {
        uri: String,
        id: Id,
        chunk_type: ChunkType,
        bytes_range: BytesRange,
    }

    struct MockConnManager {
        result: Result<Vec<VlcFrame>, VlcError>,
        requests: Rc<RefCell<Vec<RecordedRequest>>>,
    }

    impl MockConnManager {
        fn with_blocks(
            blocks: Vec<VlcFrame>,
            requests: Rc<RefCell<Vec<RecordedRequest>>>,
        ) -> Self {
            Self {
                result: Ok(blocks),
                requests,
            }
        }

        fn failing(err: VlcError, requests: Rc<RefCell<Vec<RecordedRequest>>>) -> Self {
            Self {
                result: Err(err),
                requests,
            }
        }
    }

    impl ConnectionManager for MockConnManager {
        fn open_chunk(
            &mut self,
            uri: &str,
            id: &Id,
            chunk_type: ChunkType,
            bytes_range: BytesRange,
        ) -> VlcResult<Box<dyn ChunkReader>> {
            self.requests.borrow_mut().push(RecordedRequest {
                uri: uri.to_string(),
                id: id.clone(),
                chunk_type,
                bytes_range,
            });
            match &self.result {
                Ok(blocks) => Ok(Box::new(VecChunkReader {
                    blocks: VecDeque::from(blocks.clone()),
                })),
                Err(err) => Err(err.clone()),
            }
        }
    }

    #[test]
    fn retrieve_http_gathers_multiple_blocks_and_preserves_head_metadata() {
        let mut b1 = VlcFrame::new(b"hello ".to_vec());
        b1.pts = vlc_tick_from_ms(100);
        b1.dts = vlc_tick_from_ms(90);
        b1.length = vlc_tick_from_ms(20);
        b1.flags = 0x01;
        b1.nb_samples = 480;

        let mut b2 = VlcFrame::new(b"adaptive ".to_vec());
        b2.pts = vlc_tick_from_ms(120);
        b2.length = vlc_tick_from_ms(20);
        b2.nb_samples = 480;

        let mut b3 = VlcFrame::new(b"vlc".to_vec());
        b3.length = vlc_tick_from_ms(10);
        b3.nb_samples = 240;

        let requests = Rc::new(RefCell::new(Vec::new()));
        let mut resources = SharedResources::new(Some(Box::new(MockConnManager::with_blocks(
            vec![b1, b2, b3],
            Rc::clone(&requests),
        ))));

        let out = Retrieve::http(
            &mut resources,
            ChunkType::Playlist,
            "https://example.test/manifest.mpd",
        )
        .expect("expected gathered frame");

        assert_eq!(out.data, b"hello adaptive vlc");
        assert_eq!(out.pts, vlc_tick_from_ms(100));
        assert_eq!(out.dts, vlc_tick_from_ms(90));
        assert_eq!(out.length, vlc_tick_from_ms(50));
        assert_eq!(out.flags, 0x01);
        assert_eq!(out.nb_samples, 1200);

        let recorded = requests.borrow();
        assert_eq!(
            recorded.as_slice(),
            &[RecordedRequest {
                uri: "https://example.test/manifest.mpd".to_string(),
                id: Id::default(),
                chunk_type: ChunkType::Playlist,
                bytes_range: BytesRange::empty(),
            }]
        );
    }

    #[test]
    fn retrieve_http_returns_none_on_empty_stream() {
        let requests = Rc::new(RefCell::new(Vec::new()));
        let mut resources = SharedResources::new(Some(Box::new(MockConnManager::with_blocks(
            Vec::new(),
            Rc::clone(&requests),
        ))));

        let out = Retrieve::http(&mut resources, ChunkType::Key, "https://example.test/key.bin");
        assert!(out.is_none());
        assert_eq!(requests.borrow().len(), 1);
    }

    #[test]
    fn retrieve_http_returns_none_on_open_error_or_missing_manager() {
        let mut empty_resources = SharedResources::default();
        assert!(Retrieve::http(
            &mut empty_resources,
            ChunkType::Init,
            "https://example.test/init.mp4"
        )
        .is_none());

        let failed_requests = Rc::new(RefCell::new(Vec::new()));
        let mut failing_resources = SharedResources::new(Some(Box::new(MockConnManager::failing(
            VlcError::Io("connection refused".to_string()),
            Rc::clone(&failed_requests),
        ))));
        assert!(Retrieve::http(
            &mut failing_resources,
            ChunkType::Segment,
            "https://example.test/seg.m4s"
        )
        .is_none());
        assert_eq!(failed_requests.borrow().len(), 1);

        let ok_requests = Rc::new(RefCell::new(Vec::new()));
        let mut ok_resources = SharedResources::new(Some(Box::new(MockConnManager::with_blocks(
            vec![VlcFrame::new(vec![1, 2])],
            Rc::clone(&ok_requests),
        ))));
        assert!(Retrieve::http(&mut ok_resources, ChunkType::Index, "").is_none());
        assert!(ok_requests.borrow().is_empty());
    }

    #[test]
    fn block_chain_gather_and_value_helpers_behave_accurately() {
        assert!(block_chain_gather(Vec::new()).is_none());

        let single = VlcFrame::new(vec![0xAA, 0xBB]);
        assert_eq!(block_chain_gather(vec![single.clone()]), Some(single));

        let empty_range = BytesRange::empty();
        assert!(!empty_range.is_valid());
        assert_eq!(empty_range.get_start_byte(), 0);
        assert_eq!(empty_range.get_end_byte(), 0);

        let range = BytesRange::new(10, 99);
        assert!(range.is_valid());
        assert_eq!(range.get_start_byte(), 10);
        assert_eq!(range.get_end_byte(), 99);

        let default_id = Id::default();
        assert!(!default_id.is_valid());
        assert_eq!(default_id.as_str(), "");

        let str_id = Id::from_string("rep-720p");
        assert!(str_id.is_valid());
        assert_eq!(str_id.as_str(), "rep-720p");
    }
}
