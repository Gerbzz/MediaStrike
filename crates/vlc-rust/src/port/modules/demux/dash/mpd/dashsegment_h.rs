//! Pure-Rust port of `videolan/vlc` `modules/demux/dash/mpd/DASHSegment.h`.
//!
//! Upstream provenance:
//! - Original file: `modules/demux/dash/mpd/DASHSegment.h`
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: LGPL-2.1-or-later (GNU Lesser General Public License v2.1 or later)

use crate::prelude::*;

/// Frame/block header flag matching VLC's `VLC_FRAME_FLAG_HEADER` (`0x0020`),
/// used by `DashIndexChunk::on_download` to detect index initialization headers.
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;

/// Mirror of `adaptive::playlist::ICanonicalUrl` providing a parent base URL.
pub trait CanonicalUrl {
    /// Returns the canonical URL string for this node.
    fn canonical_url(&self) -> &str;
}

/// Concrete canonical URL node used as a parent reference for `DashIndexSegment`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ParentUrl {
    url: String,
}

impl ParentUrl {
    /// Creates a new `ParentUrl` from a URL string.
    pub fn new(url: impl Into<String>) -> Self {
        Self { url: url.into() }
    }
}

impl CanonicalUrl for ParentUrl {
    fn canonical_url(&self) -> &str {
        &self.url
    }
}

/// Mirror of `adaptive::http::AbstractChunkSource` describing where a chunk is fetched from.
pub trait ChunkSource {
    /// Returns the source URI for the chunk.
    fn uri(&self) -> &str;

    /// Returns the inclusive byte offset of the chunk inside the source file.
    fn start_byte(&self) -> usize;

    /// Returns the optional inclusive end byte offset of the chunk.
    fn end_byte(&self) -> Option<usize>;
}

/// Concrete chunk source descriptor for DASH index chunks.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DashChunkSource {
    uri: String,
    start_byte: usize,
    end_byte: Option<usize>,
}

impl DashChunkSource {
    /// Creates a full-resource chunk source starting at byte offset `0`.
    pub fn new(uri: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            start_byte: 0,
            end_byte: None,
        }
    }

    /// Creates a byte-ranged chunk source (`[start_byte, end_byte]`).
    pub fn with_byte_range(
        uri: impl Into<String>,
        start_byte: usize,
        end_byte: usize,
    ) -> VlcResult<Self> {
        if start_byte > end_byte {
            return Err(VlcError::InvalidArg(format!(
                "invalid byte range: start ({start_byte}) > end ({end_byte})"
            )));
        }
        Ok(Self {
            uri: uri.into(),
            start_byte,
            end_byte: Some(end_byte),
        })
    }
}

impl ChunkSource for DashChunkSource {
    fn uri(&self) -> &str {
        &self.uri
    }

    fn start_byte(&self) -> usize {
        self.start_byte
    }

    fn end_byte(&self) -> Option<usize> {
        self.end_byte
    }
}

/// Optional decryption hook mirroring `adaptive::encryption::CommonEncryptionSession`.
pub trait EncryptionSession: Send + Sync {
    /// Decrypts `frame` payload in place prior to header inspection.
    fn decrypt(&mut self, frame: &mut VlcFrame) -> VlcResult<()>;
}

/// Recorded index slice delivered to a representation during `on_download`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedIndexSlice {
    pub start_byte_in_file: usize,
    pub payload: Vec<u8>,
}

/// Mirror of `adaptive::playlist::BaseRepresentation` holding representation metadata
/// and parsed index payloads received from `DashIndexChunk`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BaseRepresentation {
    pub id: String,
    pub base_url: String,
    pub parsed_indices: Vec<ParsedIndexSlice>,
}

impl BaseRepresentation {
    /// Creates a representation descriptor with an ID and base URL.
    pub fn new(id: impl Into<String>, base_url: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            base_url: base_url.into(),
            parsed_indices: Vec::new(),
        }
    }

    /// Records an index header payload starting at `start_byte_in_file`.
    pub fn record_index(&mut self, data: &[u8], start_byte_in_file: usize) -> VlcResult<()> {
        if data.is_empty() {
            return Err(VlcError::InvalidArg(
                "cannot parse empty DASH index payload".to_string(),
            ));
        }
        self.parsed_indices.push(ParsedIndexSlice {
            start_byte_in_file,
            payload: data.to_vec(),
        });
        Ok(())
    }
}

/// Mirror of `adaptive::playlist::SegmentChunk` interface.
pub trait SegmentChunk {
    /// Processes a downloaded frame/block for this chunk (`onDownload(block_t **)`).
    fn on_download(&mut self, frame: &mut VlcFrame) -> VlcResult<()>;

    /// Returns the chunk sequence number.
    fn sequence(&self) -> u64;

    /// Returns whether this chunk marks a stream discontinuity.
    fn discontinuity(&self) -> bool;

    /// Returns the discontinuity sequence number associated with this chunk.
    fn discontinuity_sequence_number(&self) -> u64;
}

/// Mirror of `dash::mpd::DashIndexChunk : public SegmentChunk`
/// from `modules/demux/dash/mpd/DASHSegment.h`.
pub struct DashIndexChunk {
    source: DashChunkSource,
    rep: Option<BaseRepresentation>,
    encryption_session: Option<Box<dyn EncryptionSession>>,
    pub discontinuity: bool,
    pub discontinuity_sequence_number: u64,
    pub sequence: u64,
    downloaded_bytes: usize,
    header_processed: bool,
}

impl std::fmt::Debug for DashIndexChunk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DashIndexChunk")
            .field("source", &self.source)
            .field("rep", &self.rep)
            .field("has_encryption_session", &self.encryption_session.is_some())
            .field("discontinuity", &self.discontinuity)
            .field(
                "discontinuity_sequence_number",
                &self.discontinuity_sequence_number,
            )
            .field("sequence", &self.sequence)
            .field("downloaded_bytes", &self.downloaded_bytes)
            .field("header_processed", &self.header_processed)
            .finish()
    }
}

impl DashIndexChunk {
    /// Constructs a `DashIndexChunk` mirroring `DashIndexChunk(AbstractChunkSource *, BaseRepresentation *)`.
    pub fn new(source: DashChunkSource, rep: Option<BaseRepresentation>) -> Self {
        Self {
            source,
            rep,
            encryption_session: None,
            discontinuity: false,
            discontinuity_sequence_number: 0,
            sequence: 0,
            downloaded_bytes: 0,
            header_processed: false,
        }
    }

    /// Attaches an encryption session used by `on_download` before header parsing.
    pub fn set_encryption_session(&mut self, session: Box<dyn EncryptionSession>) {
        self.encryption_session = Some(session);
    }

    /// Returns the chunk source descriptor.
    pub fn source(&self) -> &DashChunkSource {
        &self.source
    }

    /// Returns a reference to the target representation, if attached.
    pub fn representation(&self) -> Option<&BaseRepresentation> {
        self.rep.as_ref()
    }

    /// Returns a mutable reference to the target representation, if attached.
    pub fn representation_mut(&mut self) -> Option<&mut BaseRepresentation> {
        self.rep.as_mut()
    }

    /// Returns the byte offset of this chunk within the source file.
    pub fn start_byte_in_file(&self) -> usize {
        self.source.start_byte()
    }

    /// Returns the total number of bytes observed across `on_download` calls.
    pub fn downloaded_bytes(&self) -> usize {
        self.downloaded_bytes
    }

    /// Returns `true` if a frame with `BLOCK_FLAG_HEADER` was parsed for a representation.
    pub fn is_header_processed(&self) -> bool {
        self.header_processed
    }

    /// Mirror of `void DashIndexChunk::onDownload(block_t **pp_block)`.
    ///
    /// Decrypts the incoming frame if an encryption session is set, tracks downloaded
    /// bytes, and parses index data into the attached representation when
    /// `BLOCK_FLAG_HEADER` is present.
    pub fn on_download(&mut self, frame: &mut VlcFrame) -> VlcResult<()> {
        if let Some(session) = self.encryption_session.as_mut() {
            session.decrypt(frame)?;
        }

        self.downloaded_bytes = self.downloaded_bytes.saturating_add(frame.data.len());

        if (frame.flags & BLOCK_FLAG_HEADER) == 0 {
            return Ok(());
        }

        let start_byte = self.start_byte_in_file();
        if let Some(rep) = self.rep.as_mut() {
            rep.record_index(&frame.data, start_byte)?;
            self.header_processed = true;
        }
        Ok(())
    }
}

impl SegmentChunk for DashIndexChunk {
    fn on_download(&mut self, frame: &mut VlcFrame) -> VlcResult<()> {
        DashIndexChunk::on_download(self, frame)
    }

    fn sequence(&self) -> u64 {
        self.sequence
    }

    fn discontinuity(&self) -> bool {
        self.discontinuity
    }

    fn discontinuity_sequence_number(&self) -> u64 {
        self.discontinuity_sequence_number
    }
}

/// Mirror of `adaptive::playlist::IndexSegment` interface.
pub trait IndexSegment {
    /// Returns the parent canonical URL, if any.
    fn parent_url(&self) -> Option<&str>;

    /// Factory method mirroring `SegmentChunk* createChunk(AbstractChunkSource *, BaseRepresentation *)`.
    fn create_chunk(
        &self,
        source: DashChunkSource,
        rep: Option<BaseRepresentation>,
    ) -> VlcResult<DashIndexChunk>;
}

/// Mirror of `dash::mpd::DashIndexSegment : public IndexSegment`
/// from `modules/demux/dash/mpd/DASHSegment.h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DashIndexSegment {
    parent_url: Option<String>,
    source_url: String,
    start_byte: usize,
    end_byte: Option<usize>,
    sequence: u64,
    discontinuity_sequence_number: u64,
    pub discontinuity: bool,
    display_time: VlcTick,
}

impl Default for DashIndexSegment {
    fn default() -> Self {
        Self::new(None)
    }
}

impl DashIndexSegment {
    /// Constructs a `DashIndexSegment` mirroring `DashIndexSegment(ICanonicalUrl *parent)`.
    pub fn new(parent: Option<&dyn CanonicalUrl>) -> Self {
        Self {
            parent_url: parent.map(|p| p.canonical_url().to_string()),
            source_url: String::new(),
            start_byte: 0,
            end_byte: None,
            sequence: 0,
            discontinuity_sequence_number: 0,
            discontinuity: false,
            display_time: VLC_TICK_INVALID,
        }
    }

    /// Convenience constructor accepting an owned or borrowed parent URL string.
    pub fn from_parent_url(parent_url: impl Into<String>) -> Self {
        Self {
            parent_url: Some(parent_url.into()),
            ..Self::default()
        }
    }

    /// Sets the source URL for this index segment.
    pub fn set_source_url(&mut self, url: impl Into<String>) {
        self.source_url = url.into();
    }

    /// Returns the source URL configured on this segment.
    pub fn source_url(&self) -> &str {
        &self.source_url
    }

    /// Sets the inclusive byte range (`[start, end]`) for this segment.
    pub fn set_byte_range(&mut self, start: usize, end: usize) -> VlcResult<()> {
        if start > end {
            return Err(VlcError::InvalidArg(format!(
                "invalid segment byte range: {start}..={end}"
            )));
        }
        self.start_byte = start;
        self.end_byte = Some(end);
        Ok(())
    }

    /// Returns the start byte offset of this segment.
    pub fn start_byte(&self) -> usize {
        self.start_byte
    }

    /// Returns the optional inclusive end byte offset of this segment.
    pub fn end_byte(&self) -> Option<usize> {
        self.end_byte
    }

    /// Returns `true` if `byte` falls within the configured byte range.
    pub fn contains(&self, byte: usize) -> bool {
        match self.end_byte {
            Some(end) => byte >= self.start_byte && byte <= end,
            None => byte >= self.start_byte,
        }
    }

    /// Sets the segment sequence number.
    pub fn set_sequence_number(&mut self, sequence: u64) {
        self.sequence = sequence;
    }

    /// Returns the segment sequence number.
    pub fn get_sequence_number(&self) -> u64 {
        self.sequence
    }

    /// Sets the discontinuity sequence number.
    pub fn set_discontinuity_sequence_number(&mut self, seq: u64) {
        self.discontinuity_sequence_number = seq;
    }

    /// Returns the discontinuity sequence number.
    pub fn get_discontinuity_sequence_number(&self) -> u64 {
        self.discontinuity_sequence_number
    }

    /// Sets the segment display timestamp (`vlc_tick_t`).
    pub fn set_display_time(&mut self, display_time: VlcTick) {
        self.display_time = display_time;
    }

    /// Returns the segment display timestamp (`vlc_tick_t`).
    pub fn get_display_time(&self) -> VlcTick {
        self.display_time
    }

    /// Factory method mirroring `SegmentChunk* DashIndexSegment::createChunk(AbstractChunkSource *, BaseRepresentation *)`.
    pub fn create_chunk(
        &self,
        source: DashChunkSource,
        rep: Option<BaseRepresentation>,
    ) -> VlcResult<DashIndexChunk> {
        let mut chunk = DashIndexChunk::new(source, rep);
        chunk.sequence = self.sequence;
        chunk.discontinuity = self.discontinuity;
        chunk.discontinuity_sequence_number = self.discontinuity_sequence_number;
        Ok(chunk)
    }
}

impl IndexSegment for DashIndexSegment {
    fn parent_url(&self) -> Option<&str> {
        self.parent_url.as_deref()
    }

    fn create_chunk(
        &self,
        source: DashChunkSource,
        rep: Option<BaseRepresentation>,
    ) -> VlcResult<DashIndexChunk> {
        DashIndexSegment::create_chunk(self, source, rep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct XorDecryptSession {
        key: u8,
    }

    impl EncryptionSession for XorDecryptSession {
        fn decrypt(&mut self, frame: &mut VlcFrame) -> VlcResult<()> {
            for b in &mut frame.data {
                *b ^= self.key;
            }
            Ok(())
        }
    }

    #[test]
    fn test_dash_index_segment_create_chunk_propagates_metadata() {
        let parent = ParentUrl::new("https://cdn.example.com/dash/");
        let mut segment = DashIndexSegment::new(Some(&parent));
        segment.set_source_url("init-sidx.mp4");
        segment.set_byte_range(128, 1023).expect("valid byte range");
        segment.set_sequence_number(42);
        segment.set_discontinuity_sequence_number(3);
        segment.discontinuity = true;
        segment.set_display_time(vlc_tick_from_ms(1500));

        assert_eq!(segment.parent_url(), Some("https://cdn.example.com/dash/"));
        assert_eq!(segment.get_display_time(), vlc_tick_from_ms(1500));

        let source = DashChunkSource::with_byte_range(
            "https://cdn.example.com/dash/init-sidx.mp4",
            128,
            1023,
        )
        .expect("valid source range");
        let rep = BaseRepresentation::new("video-1080p", "https://cdn.example.com/dash/");
        let chunk = segment
            .create_chunk(source, Some(rep))
            .expect("create_chunk should succeed");

        assert_eq!(chunk.sequence(), 42);
        assert_eq!(chunk.discontinuity_sequence_number(), 3);
        assert!(chunk.discontinuity());
        assert_eq!(chunk.start_byte_in_file(), 128);
        assert_eq!(
            chunk.representation().map(|r| r.id.as_str()),
            Some("video-1080p")
        );
    }

    #[test]
    fn test_dash_index_chunk_on_download_header_and_non_header() {
        let source = DashChunkSource::with_byte_range("sidx.m4s", 64, 511).unwrap();
        let rep = BaseRepresentation::new("audio-128k", "https://cdn.example.com/");
        let mut chunk = DashIndexChunk::new(source, Some(rep));

        let mut non_header = VlcFrame::new(vec![0x01, 0x02, 0x03]);
        chunk.on_download(&mut non_header).unwrap();
        assert!(!chunk.is_header_processed());
        assert_eq!(chunk.downloaded_bytes(), 3);
        assert!(chunk.representation().unwrap().parsed_indices.is_empty());

        let mut header = VlcFrame::new(vec![b's', b'i', b'd', b'x']);
        header.flags |= BLOCK_FLAG_HEADER;
        chunk.on_download(&mut header).unwrap();
        assert!(chunk.is_header_processed());
        assert_eq!(chunk.downloaded_bytes(), 7);

        let parsed = &chunk.representation().unwrap().parsed_indices;
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].start_byte_in_file, 64);
        assert_eq!(parsed[0].payload, b"sidx");
    }

    #[test]
    fn test_dash_index_chunk_on_download_decrypts_before_header_check() {
        let source = DashChunkSource::new("encrypted-sidx.m4s");
        let rep = BaseRepresentation::new("rep-1", "https://cdn.example.com/");
        let mut chunk = DashIndexChunk::new(source, Some(rep));
        chunk.set_encryption_session(Box::new(XorDecryptSession { key: 0x5A }));

        let encrypted: Vec<u8> = b"sidx".iter().map(|b| b ^ 0x5A).collect();
        let mut frame = VlcFrame::new(encrypted);
        frame.flags |= BLOCK_FLAG_HEADER;

        chunk.on_download(&mut frame).unwrap();
        assert!(chunk.is_header_processed());
        assert_eq!(frame.data, b"sidx");
        assert_eq!(
            chunk.representation().unwrap().parsed_indices[0].payload,
            b"sidx"
        );
    }

    #[test]
    fn test_dash_index_segment_byte_range_validation_and_contains() {
        let mut segment = DashIndexSegment::from_parent_url("https://cdn.example.com/");
        assert!(segment.set_byte_range(500, 100).is_err());

        segment.set_byte_range(100, 200).unwrap();
        assert!(!segment.contains(99));
        assert!(segment.contains(100));
        assert!(segment.contains(150));
        assert!(segment.contains(200));
        assert!(!segment.contains(201));
    }
}
