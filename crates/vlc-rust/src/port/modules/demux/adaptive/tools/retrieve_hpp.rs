//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/tools/Retrieve.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/tools/Retrieve.hpp` (companion implementation in `Retrieve.cpp`)
//! - Copyright © 2015 - VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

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

impl ChunkType {
    /// Returns the canonical lowercase identifier for this chunk kind.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Segment => "segment",
            Self::Init => "init",
            Self::Index => "index",
            Self::Playlist => "playlist",
            Self::Key => "key",
        }
    }
}

/// Incremental block reader representing an open `adaptive::http::HTTPChunk`.
pub trait ChunkReader {
    /// Reads the next data block from the HTTP chunk, returning `Ok(None)` at EOF.
    fn read_block(&mut self) -> VlcResult<Option<VlcFrame>>;
}

/// Connection manager interface representing `adaptive::http::AbstractConnectionManager`.
pub trait ConnectionManager {
    /// Opens an HTTP chunk reader for the requested [`ChunkType`] and `uri`.
    fn open_chunk<'a>(
        &'a mut self,
        chunk_type: ChunkType,
        uri: &str,
    ) -> VlcResult<Box<dyn ChunkReader + 'a>>;
}

/// Shared adaptive streaming resources (`adaptive::SharedResources`).
pub struct SharedResources<'a> {
    conn_manager: Option<&'a mut dyn ConnectionManager>,
}

impl<'a> SharedResources<'a> {
    /// Creates a [`SharedResources`] container backed by an optional connection manager.
    pub fn new(conn_manager: Option<&'a mut dyn ConnectionManager>) -> Self {
        Self { conn_manager }
    }

    /// Creates a [`SharedResources`] container bound to a live [`ConnectionManager`].
    pub fn with_conn_manager(conn_manager: &'a mut dyn ConnectionManager) -> Self {
        Self {
            conn_manager: Some(conn_manager),
        }
    }

    /// Returns a mutable reference to the underlying connection manager, if configured.
    pub fn conn_manager_mut(&mut self) -> Option<&mut (dyn ConnectionManager + 'a)> {
        self.conn_manager.as_deref_mut()
    }
}

/// Gathers a sequence of [`VlcFrame`] blocks into a single contiguous frame,
/// mirroring VLC's `block_ChainLastAppend` + `block_ChainGather`.
pub fn gather_block_chain(blocks: Vec<VlcFrame>) -> Option<VlcFrame> {
    let mut iter = blocks.into_iter().peekable();
    let first = iter.next()?;
    if iter.peek().is_none() {
        return Some(first);
    }
    Some(merge_frames(first, iter))
}

fn merge_frames(mut head: VlcFrame, rest: impl Iterator<Item = VlcFrame>) -> VlcFrame {
    let mut extra = Vec::new();
    let mut total_extra_bytes = 0usize;
    for block in rest {
        total_extra_bytes = total_extra_bytes.saturating_add(block.data.len());
        head.length = head.length.saturating_add(block.length);
        head.nb_samples = head.nb_samples.saturating_add(block.nb_samples);
        extra.push(block.data);
    }
    head.data.reserve(total_extra_bytes);
    for chunk in extra {
        head.data.extend_from_slice(&chunk);
    }
    head
}

/// Synchronous HTTP chunk retrieval helper (`adaptive::Retrieve`).
pub struct Retrieve;

impl Retrieve {
    /// Retrieves an entire HTTP resource identified by `uri` as a single gathered [`VlcFrame`].
    ///
    /// Mirrors `adaptive::Retrieve::HTTP(SharedResources *, http::ChunkType, const std::string &uri)`,
    /// returning `None` if initialization fails, the connection manager is absent, reading errors,
    /// or no data blocks were received.
    pub fn http(
        resources: &mut SharedResources<'_>,
        chunk_type: ChunkType,
        uri: &str,
    ) -> Option<VlcFrame> {
        Self::http_result(resources, chunk_type, uri).ok()
    }

    /// Retrieves an entire HTTP resource identified by `uri`, preserving structured [`VlcError`] diagnostics.
    pub fn http_result(
        resources: &mut SharedResources<'_>,
        chunk_type: ChunkType,
        uri: &str,
    ) -> VlcResult<VlcFrame> {
        if uri.is_empty() {
            return Err(VlcError::InvalidArg("empty URI".to_owned()));
        }

        let conn_manager = resources.conn_manager_mut().ok_or(VlcError::NoObj)?;
        let mut reader = conn_manager.open_chunk(chunk_type, uri)?;

        let mut blocks = Vec::new();
        while let Some(block) = reader.read_block()? {
            blocks.push(block);
        }

        gather_block_chain(blocks).ok_or(VlcError::Eof)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct MockReader {
        blocks: VecDeque<VlcResult<VlcFrame>>,
    }

    impl ChunkReader for MockReader {
        fn read_block(&mut self) -> VlcResult<Option<VlcFrame>> {
            match self.blocks.pop_front() {
                Some(Ok(frame)) => Ok(Some(frame)),
                Some(Err(err)) => Err(err),
                None => Ok(None),
            }
        }
    }

    struct MockConnManager {
        expected_type: ChunkType,
        expected_uri: String,
        blocks: Vec<VlcResult<VlcFrame>>,
    }

    impl ConnectionManager for MockConnManager {
        fn open_chunk<'a>(
            &'a mut self,
            chunk_type: ChunkType,
            uri: &str,
        ) -> VlcResult<Box<dyn ChunkReader + 'a>> {
            if chunk_type != self.expected_type || uri != self.expected_uri {
                return Err(VlcError::NotFound(uri.to_owned()));
            }
            Ok(Box::new(MockReader {
                blocks: self.blocks.clone().into(),
            }))
        }
    }

    #[test]
    fn http_gathers_multiple_blocks_into_single_frame() {
        let mut f1 = VlcFrame::new(b"hello ".to_vec());
        f1.pts = 1_000;
        f1.length = 500;
        f1.nb_samples = 10;

        let mut f2 = VlcFrame::new(b"world!".to_vec());
        f2.length = 700;
        f2.nb_samples = 14;

        let mut mgr = MockConnManager {
            expected_type: ChunkType::Playlist,
            expected_uri: "https://example.com/master.m3u8".to_owned(),
            blocks: vec![Ok(f1), Ok(f2)],
        };
        let mut resources = SharedResources::with_conn_manager(&mut mgr);

        let frame = Retrieve::http(
            &mut resources,
            ChunkType::Playlist,
            "https://example.com/master.m3u8",
        )
        .expect("expected gathered frame");

        assert_eq!(frame.data, b"hello world!");
        assert_eq!(frame.pts, 1_000);
        assert_eq!(frame.length, 1_200);
        assert_eq!(frame.nb_samples, 24);
    }

    #[test]
    fn http_returns_none_on_empty_stream_or_missing_manager() {
        let mut empty_resources = SharedResources::new(None);
        assert_eq!(
            Retrieve::http(&mut empty_resources, ChunkType::Init, "https://example.com/init.mp4"),
            None
        );
        assert_eq!(
            Retrieve::http_result(
                &mut empty_resources,
                ChunkType::Init,
                "https://example.com/init.mp4"
            ),
            Err(VlcError::NoObj)
        );

        let mut mgr = MockConnManager {
            expected_type: ChunkType::Key,
            expected_uri: "https://example.com/key.bin".to_owned(),
            blocks: Vec::new(),
        };
        let mut resources = SharedResources::with_conn_manager(&mut mgr);
        assert_eq!(
            Retrieve::http(&mut resources, ChunkType::Key, "https://example.com/key.bin"),
            None
        );
        assert_eq!(
            Retrieve::http_result(&mut resources, ChunkType::Key, "https://example.com/key.bin"),
            Err(VlcError::Eof)
        );
    }

    #[test]
    fn http_rejects_empty_uri_and_propagates_read_errors() {
        let mut mgr = MockConnManager {
            expected_type: ChunkType::Segment,
            expected_uri: "https://example.com/seg1.ts".to_owned(),
            blocks: vec![Ok(VlcFrame::new(vec![1, 2])), Err(VlcError::Timeout)],
        };
        let mut resources = SharedResources::with_conn_manager(&mut mgr);

        assert_eq!(
            Retrieve::http_result(&mut resources, ChunkType::Segment, ""),
            Err(VlcError::InvalidArg("empty URI".to_owned()))
        );
        assert_eq!(
            Retrieve::http_result(&mut resources, ChunkType::Segment, "https://example.com/seg1.ts"),
            Err(VlcError::Timeout)
        );
        assert_eq!(
            Retrieve::http(&mut resources, ChunkType::Segment, "https://example.com/seg1.ts"),
            None
        );
    }

    #[test]
    fn chunk_type_as_str_and_gather_empty() {
        assert_eq!(ChunkType::Segment.as_str(), "segment");
        assert_eq!(ChunkType::Init.as_str(), "init");
        assert_eq!(ChunkType::Index.as_str(), "index");
        assert_eq!(ChunkType::Playlist.as_str(), "playlist");
        assert_eq!(ChunkType::Key.as_str(), "key");
        assert!(gather_block_chain(Vec::new()).is_none());
    }
}
