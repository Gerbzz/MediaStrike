//! Pure-Rust port of `videolan/vlc` `modules/demux/smooth/playlist/SmoothSegment.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/smooth/playlist/SmoothSegment.hpp`
//! - Copyright (C) 2015 - VideoLAN Authors
//! - License: GNU Lesser General Public License (LGPL-2.1-or-later)
//!
//! Declares `SmoothSegmentChunk` and `SmoothSegmentTemplateSegment`, which
//! extend adaptive playlist `SegmentChunk` and `SegmentTemplateSegment` for
//! Microsoft Smooth Streaming (PIFF/ISMV) index parsing and timeshift pruning.

use std::fmt;

use crate::prelude::*;

/// Frame/block flag indicating a header block (`VLC_FRAME_FLAG_HEADER` / `BLOCK_FLAG_HEADER`).
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;

/// Adaptive stream container format (`adaptive::StreamFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StreamFormat {
    #[default]
    Unknown,
    Mp4,
    Mpeg2Ts,
    WebVtt,
    Ttml,
    PackedAudio,
    Unsupported,
}

/// Canonical URL interface (`adaptive::playlist::ICanonicalUrl`).
pub trait CanonicalUrl {
    /// Returns the canonical URL string for this element, if any.
    fn canonical_url(&self) -> Option<String>;
}

/// Abstract chunk data source (`adaptive::http::AbstractChunkSource`).
pub trait AbstractChunkSource {
    /// Returns the URI or identifier of the chunk source.
    fn source_uri(&self) -> &str;

    /// Returns an optional content length in bytes.
    fn content_length(&self) -> Option<u64> {
        None
    }
}

/// Simple in-memory / URI-backed chunk source implementation.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BasicChunkSource {
    pub uri: String,
    pub length: Option<u64>,
}

impl BasicChunkSource {
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            length: None,
        }
    }

    pub fn with_length(uri: impl Into<String>, length: u64) -> Self {
        Self {
            uri: uri.into(),
            length: Some(length),
        }
    }
}

impl AbstractChunkSource for BasicChunkSource {
    fn source_uri(&self) -> &str {
        &self.uri
    }

    fn content_length(&self) -> Option<u64> {
        self.length
    }
}

/// Common encryption session hook (`adaptive::encryption::CommonEncryptionSession`).
pub trait CommonEncryptionSession {
    /// Decrypts a downloaded frame buffer in place, returning whether decryption succeeded.
    fn decrypt(&mut self, block: &mut VlcFrame) -> bool;
}

/// Playlist representation interface (`adaptive::playlist::BaseRepresentation`)
/// exposing the operations required by `SmoothSegmentChunk`.
pub trait SmoothRepresentation {
    /// Returns the playlist `timeShiftBufferDepth` in VLC ticks (`0` / `None` if unset).
    fn time_shift_buffer_depth(&self) -> Option<VlcTick>;

    /// Parses Smooth index metadata (`tfxd` / `tfrf` / `moof`) from a header block.
    fn parse_smooth_index(&mut self, block: &VlcFrame, sequence: u64) -> VlcResult<()>;

    /// Returns `(start, end, length)` media playback range in VLC ticks, if available.
    fn media_playback_range(&self) -> Option<(VlcTick, VlcTick, VlcTick)>;

    /// Prunes expired segments earlier than `playback_time`.
    fn prune_by_playback_time(&mut self, playback_time: VlcTick);
}

/// Base `adaptive::playlist::SegmentChunk` state and operations.
pub struct SegmentChunk {
    pub source: Box<dyn AbstractChunkSource>,
    pub rep: Option<Box<dyn SmoothRepresentation>>,
    pub format: StreamFormat,
    pub encryption_session: Option<Box<dyn CommonEncryptionSession>>,
    pub discontinuity: bool,
    pub discontinuity_sequence_number: u64,
    pub sequence: u64,
}

impl fmt::Debug for SegmentChunk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SegmentChunk")
            .field("source_uri", &self.source.source_uri())
            .field("has_rep", &self.rep.is_some())
            .field("format", &self.format)
            .field("has_encryption_session", &self.encryption_session.is_some())
            .field("discontinuity", &self.discontinuity)
            .field(
                "discontinuity_sequence_number",
                &self.discontinuity_sequence_number,
            )
            .field("sequence", &self.sequence)
            .finish()
    }
}

impl SegmentChunk {
    /// Constructs a base `SegmentChunk` bound to `source` and optional `rep`.
    pub fn new(
        source: Box<dyn AbstractChunkSource>,
        rep: Option<Box<dyn SmoothRepresentation>>,
    ) -> Self {
        Self {
            source,
            rep,
            format: StreamFormat::Unknown,
            encryption_session: None,
            discontinuity: false,
            discontinuity_sequence_number: 0,
            sequence: 0,
        }
    }

    pub fn set_encryption_session(&mut self, session: Option<Box<dyn CommonEncryptionSession>>) {
        self.encryption_session = session;
    }

    pub fn stream_format(&self) -> StreamFormat {
        self.format
    }

    pub fn set_stream_format(&mut self, format: StreamFormat) {
        self.format = format;
    }

    /// Runs the configured encryption session over `block` if present.
    pub fn decrypt(&mut self, block: &mut VlcFrame) -> bool {
        match self.encryption_session.as_mut() {
            Some(session) => session.decrypt(block),
            None => true,
        }
    }
}

/// Polymorphic `SegmentChunk` download callback (`SegmentChunk::onDownload`).
pub trait SegmentChunkOps {
    fn on_download(&mut self, block: &mut VlcFrame) -> VlcResult<()>;
}

/// Smooth Streaming segment chunk (`smooth::playlist::SmoothSegmentChunk`).
///
/// Mirrors `class SmoothSegmentChunk : public SegmentChunk` from
/// `modules/demux/smooth/playlist/SmoothSegment.hpp`.
#[derive(Debug)]
pub struct SmoothSegmentChunk {
    pub base: SegmentChunk,
}

impl SmoothSegmentChunk {
    /// `SmoothSegmentChunk(AbstractChunkSource *, BaseRepresentation *)`
    pub fn new(
        source: Box<dyn AbstractChunkSource>,
        rep: Option<Box<dyn SmoothRepresentation>>,
    ) -> Self {
        Self {
            base: SegmentChunk::new(source, rep),
        }
    }

    /// Returns a reference to the underlying `SegmentChunk`.
    pub fn as_segment_chunk(&self) -> &SegmentChunk {
        &self.base
    }

    /// Returns a mutable reference to the underlying `SegmentChunk`.
    pub fn as_segment_chunk_mut(&mut self) -> &mut SegmentChunk {
        &mut self.base
    }

    /// `void onDownload(block_t **) override`
    ///
    /// Decrypts the downloaded chunk; when `BLOCK_FLAG_HEADER` is set and a
    /// representation is attached, parses the Smooth index and prunes segments
    /// beyond `timeShiftBufferDepth`.
    pub fn on_download(&mut self, block: &mut VlcFrame) -> VlcResult<()> {
        let _decrypted = self.base.decrypt(block);

        if (block.flags & BLOCK_FLAG_HEADER) == 0 {
            return Ok(());
        }

        let sequence = self.base.sequence;
        let Some(rep) = self.base.rep.as_mut() else {
            return Ok(());
        };

        rep.parse_smooth_index(block, sequence)?;

        if let Some(depth) = rep.time_shift_buffer_depth() {
            if depth > 0 {
                if let Some((start, end, _length)) = rep.media_playback_range() {
                    let prune_start = start.max(end.saturating_sub(depth));
                    rep.prune_by_playback_time(prune_start);
                }
            }
        }

        Ok(())
    }
}

impl SegmentChunkOps for SmoothSegmentChunk {
    fn on_download(&mut self, block: &mut VlcFrame) -> VlcResult<()> {
        SmoothSegmentChunk::on_download(self, block)
    }
}

/// Base `adaptive::playlist::SegmentTemplateSegment` state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SegmentTemplateSegment {
    pub parent_url: Option<String>,
    pub source_url: String,
    pub sequence_number: u64,
    pub start_time: VlcTick,
    pub duration: VlcTick,
}

impl SegmentTemplateSegment {
    /// `SegmentTemplateSegment(ICanonicalUrl * = nullptr)`
    pub fn new(parent_url: Option<String>) -> Self {
        Self {
            parent_url,
            source_url: String::new(),
            sequence_number: 0,
            start_time: VLC_TICK_INVALID,
            duration: 0,
        }
    }

    /// Constructs from an optional `CanonicalUrl` provider.
    pub fn with_canonical_url(parent: Option<&dyn CanonicalUrl>) -> Self {
        Self::new(parent.and_then(|p| p.canonical_url()))
    }

    /// `void setSourceUrl(const std::string &url) override`
    pub fn set_source_url(&mut self, url: impl Into<String>) {
        self.source_url = url.into();
    }
}

/// Polymorphic chunk factory trait (`Segment::createChunk`).
pub trait SegmentChunkFactory {
    fn create_chunk(
        &self,
        source: Box<dyn AbstractChunkSource>,
        rep: Option<Box<dyn SmoothRepresentation>>,
    ) -> SmoothSegmentChunk;
}

/// Smooth Streaming template segment (`smooth::playlist::SmoothSegmentTemplateSegment`).
///
/// Mirrors `class SmoothSegmentTemplateSegment : public SegmentTemplateSegment` from
/// `modules/demux/smooth/playlist/SmoothSegment.hpp`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SmoothSegmentTemplateSegment {
    pub base: SegmentTemplateSegment,
}

impl SmoothSegmentTemplateSegment {
    /// `SmoothSegmentTemplateSegment(ICanonicalUrl * = nullptr)`
    pub fn new(parent: Option<&dyn CanonicalUrl>) -> Self {
        Self {
            base: SegmentTemplateSegment::with_canonical_url(parent),
        }
    }

    /// Constructs directly from an optional resolved parent URL string.
    pub fn with_parent_url(parent_url: Option<String>) -> Self {
        Self {
            base: SegmentTemplateSegment::new(parent_url),
        }
    }

    /// `SegmentChunk* createChunk(AbstractChunkSource *, BaseRepresentation *) override`
    ///
    /// Acts as factory producing a `SmoothSegmentChunk` initialized with this
    /// template segment's `sequence_number`.
    pub fn create_chunk(
        &self,
        source: Box<dyn AbstractChunkSource>,
        rep: Option<Box<dyn SmoothRepresentation>>,
    ) -> SmoothSegmentChunk {
        let mut chunk = SmoothSegmentChunk::new(source, rep);
        chunk.base.sequence = self.base.sequence_number;
        chunk
    }
}

impl SegmentChunkFactory for SmoothSegmentTemplateSegment {
    fn create_chunk(
        &self,
        source: Box<dyn AbstractChunkSource>,
        rep: Option<Box<dyn SmoothRepresentation>>,
    ) -> SmoothSegmentChunk {
        SmoothSegmentTemplateSegment::create_chunk(self, source, rep)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    struct MockCanonicalUrl(&'static str);

    impl CanonicalUrl for MockCanonicalUrl {
        fn canonical_url(&self) -> Option<String> {
            Some(self.0.to_string())
        }
    }

    struct MockEncryption {
        xor_key: u8,
        calls: Rc<RefCell<usize>>,
    }

    impl CommonEncryptionSession for MockEncryption {
        fn decrypt(&mut self, block: &mut VlcFrame) -> bool {
            *self.calls.borrow_mut() += 1;
            for b in &mut block.data {
                *b ^= self.xor_key;
            }
            true
        }
    }

    #[derive(Default)]
    struct MockRepState {
        parsed_sequences: Vec<u64>,
        pruned_at: Vec<VlcTick>,
    }

    struct MockRep {
        depth: Option<VlcTick>,
        range: Option<(VlcTick, VlcTick, VlcTick)>,
        state: Rc<RefCell<MockRepState>>,
    }

    impl SmoothRepresentation for MockRep {
        fn time_shift_buffer_depth(&self) -> Option<VlcTick> {
            self.depth
        }

        fn parse_smooth_index(&mut self, _block: &VlcFrame, sequence: u64) -> VlcResult<()> {
            self.state.borrow_mut().parsed_sequences.push(sequence);
            Ok(())
        }

        fn media_playback_range(&self) -> Option<(VlcTick, VlcTick, VlcTick)> {
            self.range
        }

        fn prune_by_playback_time(&mut self, playback_time: VlcTick) {
            self.state.borrow_mut().pruned_at.push(playback_time);
        }
    }

    #[test]
    fn template_segment_creates_smooth_chunk_with_sequence() {
        let parent = MockCanonicalUrl("https://cdn.example.com/live/Manifest");
        let mut template = SmoothSegmentTemplateSegment::new(Some(&parent));
        template.base.sequence_number = 42;
        template
            .base
            .set_source_url("QualityLevels(1200000)/Fragments(video=42)");

        assert_eq!(
            template.base.parent_url.as_deref(),
            Some("https://cdn.example.com/live/Manifest")
        );

        let src = Box::new(BasicChunkSource::with_length("chunk_42.ismv", 4096));
        let mut chunk = template.create_chunk(src, None);
        chunk.base.set_stream_format(StreamFormat::Mp4);

        assert_eq!(chunk.base.sequence, 42);
        assert_eq!(chunk.base.stream_format(), StreamFormat::Mp4);
        assert_eq!(chunk.base.source.source_uri(), "chunk_42.ismv");
        assert_eq!(chunk.base.source.content_length(), Some(4096));
    }

    #[test]
    fn on_download_decrypts_and_skips_index_without_header_flag() {
        let rep_state = Rc::new(RefCell::new(MockRepState::default()));
        let decrypt_calls = Rc::new(RefCell::new(0));

        let src = Box::new(BasicChunkSource::new("frag.ismv"));
        let rep = Box::new(MockRep {
            depth: Some(vlc_tick_from_sec(30)),
            range: Some((
                vlc_tick_from_sec(10),
                vlc_tick_from_sec(100),
                vlc_tick_from_sec(90),
            )),
            state: Rc::clone(&rep_state),
        });

        let mut chunk = SmoothSegmentChunk::new(src, Some(rep));
        chunk
            .base
            .set_encryption_session(Some(Box::new(MockEncryption {
                xor_key: 0xAA,
                calls: Rc::clone(&decrypt_calls),
            })));

        let mut frame = VlcFrame::new(vec![0xAA ^ 0x01, 0xAA ^ 0x02]);
        chunk.on_download(&mut frame).unwrap();

        assert_eq!(frame.data, vec![0x01, 0x02]);
        assert_eq!(*decrypt_calls.borrow(), 1);
        assert!(rep_state.borrow().parsed_sequences.is_empty());
        assert!(rep_state.borrow().pruned_at.is_empty());
    }

    #[test]
    fn on_download_with_header_flag_parses_index_and_prunes_timeshift() {
        let rep_state = Rc::new(RefCell::new(MockRepState::default()));
        let src = Box::new(BasicChunkSource::new("init_or_moof.ismv"));
        let rep = Box::new(MockRep {
            depth: Some(vlc_tick_from_sec(30)),
            range: Some((
                vlc_tick_from_sec(10),
                vlc_tick_from_sec(100),
                vlc_tick_from_sec(90),
            )),
            state: Rc::clone(&rep_state),
        });

        let mut chunk = SmoothSegmentChunk::new(src, Some(rep));
        chunk.base.sequence = 7;

        let mut frame = VlcFrame::new(vec![0x00, 0x00, 0x00, 0x08]);
        frame.flags |= BLOCK_FLAG_HEADER;

        chunk.on_download(&mut frame).unwrap();

        let state = rep_state.borrow();
        assert_eq!(state.parsed_sequences, vec![7]);
        assert_eq!(state.pruned_at, vec![vlc_tick_from_sec(70)]);
    }

    #[test]
    fn on_download_without_rep_is_safe() {
        let src = Box::new(BasicChunkSource::new("orphan.ismv"));
        let mut chunk = SmoothSegmentChunk::new(src, None);
        let mut frame = VlcFrame::new(vec![1, 2, 3, 4]);
        frame.flags = BLOCK_FLAG_HEADER;

        assert!(chunk.on_download(&mut frame).is_ok());
    }
}
