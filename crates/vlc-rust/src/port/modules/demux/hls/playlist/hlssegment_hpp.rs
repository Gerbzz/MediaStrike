//! Pure-Rust port of `videolan/vlc` `modules/demux/hls/playlist/HLSSegment.hpp`.
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2015 VideoLAN and VLC authors.
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later).
//!
//! Defines [`HlsSegment`], the HLS specialization of adaptive playlist
//! [`Segment`], along with the self-contained segment, chunk, canonical URL,
//! and common-encryption structures required by its interface and
//! [`HlsSegment::prepare_chunk`] contract.

use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// Required AES-128 initialization vector length in bytes (RFC 8216 / HLS).
pub const HLS_AES128_IV_LEN: usize = 16;

/// Sentinel value indicating an unset discontinuity sequence number.
pub const DISCONTINUITY_SEQUENCE_UNSET: u64 = u64::MAX;

/// Segment timeline timestamp / duration unit (`stime_t` in VLC adaptive).
pub type STime = i64;

/// Common encryption cipher mode (`adaptive::encryption::CommonEncryption::Method`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EncryptionMethod {
    #[default]
    None,
    Aes128,
    AesSample,
}

/// Segment encryption metadata (`adaptive::encryption::CommonEncryption`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CommonEncryption {
    pub method: EncryptionMethod,
    pub uri: String,
    pub iv: Vec<u8>,
}

impl CommonEncryption {
    /// Creates unencrypted metadata.
    pub fn new() -> Self {
        Self::default()
    }

    /// Merges missing encryption attributes from `inherited` into `self`
    /// (`CommonEncryption::mergeWith`).
    pub fn merge_with(&mut self, inherited: &CommonEncryption) {
        if self.method == EncryptionMethod::None && inherited.method != EncryptionMethod::None {
            self.method = inherited.method;
        }
        if self.uri.is_empty() && !inherited.uri.is_empty() {
            self.uri = inherited.uri.clone();
        }
        if self.iv.is_empty() && !inherited.iv.is_empty() {
            self.iv = inherited.iv.clone();
        }
    }
}

/// Shared adaptive demuxer resources placeholder (`adaptive::SharedResources`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SharedResources {
    pub user_agent: String,
    pub key_cache_enabled: bool,
}

impl SharedResources {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Adaptive media representation metadata (`adaptive::playlist::BaseRepresentation`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct BaseRepresentation {
    pub id: String,
    pub inherited_encryption: CommonEncryption,
}

impl BaseRepresentation {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            inherited_encryption: CommonEncryption::new(),
        }
    }

    /// Returns the encryption settings inherited from this representation.
    pub fn inherit_encryption(&self) -> &CommonEncryption {
        &self.inherited_encryption
    }
}

/// Downloadable segment chunk prepared by [`Segment`] / [`HlsSegment`].
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SegmentChunk {
    pub source_url: String,
    pub representation_id: String,
    pub sequence: u64,
    pub discontinuity: bool,
    pub discontinuity_sequence_number: u64,
    pub byte_range: Option<(usize, usize)>,
    pub encryption: Option<CommonEncryption>,
}

impl SegmentChunk {
    pub fn new(source_url: impl Into<String>, representation_id: impl Into<String>) -> Self {
        Self {
            source_url: source_url.into(),
            representation_id: representation_id.into(),
            sequence: 0,
            discontinuity: false,
            discontinuity_sequence_number: DISCONTINUITY_SEQUENCE_UNSET,
            byte_range: None,
            encryption: None,
        }
    }

    /// Attaches resolved encryption parameters to this chunk.
    pub fn set_encryption(&mut self, encryption: CommonEncryption) {
        self.encryption = Some(encryption);
    }
}

/// Base adaptive playlist segment (`adaptive::playlist::ISegment` / `Segment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Segment {
    pub parent_url: Option<String>,
    pub source_url: String,
    pub start_time: STime,
    pub duration: STime,
    pub discontinuity: bool,
    pub encryption: CommonEncryption,
    pub start_byte: usize,
    pub end_byte: usize,
    pub debug_name: String,
    pub templated: bool,
    pub sequence: u64,
    pub discontinuity_sequence_number: u64,
    pub display_time: VlcTick,
    pub subsegments: Vec<Segment>,
}

impl Default for Segment {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Segment {
    /// Constructs a base `Segment` with an optional parent canonical URL.
    pub fn new(parent_url: Option<String>) -> Self {
        Self {
            parent_url,
            source_url: String::new(),
            start_time: 0,
            duration: 0,
            discontinuity: false,
            encryption: CommonEncryption::new(),
            start_byte: 0,
            end_byte: 0,
            debug_name: String::from("Segment"),
            templated: false,
            sequence: 0,
            discontinuity_sequence_number: DISCONTINUITY_SEQUENCE_UNSET,
            display_time: VLC_TICK_INVALID,
            subsegments: Vec::new(),
        }
    }

    /// Sets the relative or absolute source URL for this segment.
    pub fn set_source_url(&mut self, url: impl Into<String>) {
        self.source_url = url.into();
    }

    /// Returns the raw source URL string.
    pub fn source_url(&self) -> &str {
        &self.source_url
    }

    /// Resolves `source_url` against `parent_url` when `source_url` is relative.
    pub fn resolved_url(&self) -> String {
        if self.source_url.contains("://") || self.source_url.starts_with('/') {
            return self.source_url.clone();
        }
        if let Some(scheme_end) = self.parent_url.as_deref().and_then(|p| p.find("://")) {
            let parent = self.parent_url.as_deref().unwrap();
            if self.source_url.is_empty() {
                return parent.to_string();
            }
            let after_scheme = scheme_end + 3;
            if let Some(rel_slash) = parent[after_scheme..].rfind('/') {
                let split_idx = after_scheme + rel_slash;
                return format!("{}{}", &parent[..=split_idx], self.source_url);
            }
            return format!("{parent}/{}", self.source_url);
        }
        match &self.parent_url {
            Some(parent) if !parent.is_empty() => {
                if self.source_url.is_empty() {
                    parent.clone()
                } else if let Some(idx) = parent.rfind('/') {
                    format!("{}{}", &parent[..=idx], self.source_url)
                } else {
                    format!("{parent}/{}", self.source_url)
                }
            }
            _ => self.source_url.clone(),
        }
    }

    /// Configures an inclusive byte sub-range (`start..=end`).
    pub fn set_byte_range(&mut self, start: usize, end: usize) {
        self.start_byte = start;
        self.end_byte = end;
    }

    /// Returns the start byte offset (`ISegment::getOffset`).
    pub fn offset(&self) -> usize {
        self.start_byte
    }

    /// Returns `true` if `byte` falls inside the configured byte range.
    pub fn contains(&self, byte: usize) -> bool {
        if self.start_byte == self.end_byte {
            return false;
        }
        byte >= self.start_byte && (self.end_byte == 0 || byte <= self.end_byte)
    }

    /// Sets the media sequence number (`ISegment::setSequenceNumber`).
    pub fn set_sequence_number(&mut self, seq: u64) {
        self.sequence = seq;
    }

    /// Returns the media sequence number (`ISegment::getSequenceNumber`).
    pub fn sequence_number(&self) -> u64 {
        self.sequence
    }

    /// Sets the discontinuity sequence number.
    pub fn set_discontinuity_sequence_number(&mut self, seq: u64) {
        self.discontinuity_sequence_number = seq;
    }

    /// Returns the discontinuity sequence number.
    pub fn discontinuity_sequence_number(&self) -> u64 {
        self.discontinuity_sequence_number
    }

    /// Returns whether this segment represents a URL template.
    pub fn is_template(&self) -> bool {
        self.templated
    }

    /// Assigns segment-level encryption parameters.
    pub fn set_encryption(&mut self, encryption: CommonEncryption) {
        self.encryption = encryption;
    }

    /// Returns a reference to the segment-level encryption parameters.
    pub fn encryption(&self) -> &CommonEncryption {
        &self.encryption
    }

    /// Sets the segment display time (`vlc_tick_t`).
    pub fn set_display_time(&mut self, tick: VlcTick) {
        self.display_time = tick;
    }

    /// Returns the segment display time (`vlc_tick_t`).
    pub fn display_time(&self) -> VlcTick {
        self.display_time
    }

    /// Appends a sub-segment (`Segment::addSubSegment`).
    pub fn add_subsegment(&mut self, mut subsegment: Segment) {
        if !self.subsegments.is_empty() {
            subsegment.set_sequence_number(self.subsegments.len() as u64);
        }
        self.subsegments.push(subsegment);
    }

    /// Returns all attached sub-segments.
    pub fn subsegments(&self) -> &[Segment] {
        &self.subsegments
    }

    /// Prepares a [`SegmentChunk`] by merging segment and representation encryption
    /// (`ISegment::prepareChunk`).
    pub fn prepare_chunk(
        &self,
        _res: &SharedResources,
        chunk: &mut SegmentChunk,
        rep: &BaseRepresentation,
    ) -> VlcResult<bool> {
        let mut enc = self.encryption.clone();
        enc.merge_with(rep.inherit_encryption());

        if enc.method != EncryptionMethod::None {
            if enc.uri.is_empty() {
                return Err(VlcError::InvalidArg(String::from(
                    "encrypted segment missing key URI",
                )));
            }
            if enc.method == EncryptionMethod::Aes128 && enc.iv.len() != HLS_AES128_IV_LEN {
                return Err(VlcError::InvalidArg(String::from(
                    "AES-128 encryption requires a 16-byte IV",
                )));
            }
            chunk.set_encryption(enc);
        }
        Ok(true)
    }

    /// Builds an unprepared [`SegmentChunk`] populated with segment metadata.
    pub(crate) fn build_chunk(&self, index: usize, rep: &BaseRepresentation) -> SegmentChunk {
        let mut chunk = SegmentChunk::new(self.resolved_url(), &rep.id);
        chunk.sequence = index as u64;
        chunk.discontinuity = self.discontinuity;
        chunk.discontinuity_sequence_number = self.discontinuity_sequence_number;
        if self.start_byte != self.end_byte {
            chunk.byte_range = Some((self.start_byte, self.end_byte));
        }
        chunk
    }

    /// Creates and prepares a [`SegmentChunk`] (`ISegment::toChunk`).
    pub fn to_chunk(
        &self,
        res: &SharedResources,
        index: usize,
        rep: &BaseRepresentation,
    ) -> VlcResult<SegmentChunk> {
        let mut chunk = self.build_chunk(index, rep);
        self.prepare_chunk(res, &mut chunk, rep)?;
        Ok(chunk)
    }
}

/// HLS playlist segment (`hls::playlist::HLSSegment`).
///
/// Extends [`Segment`] with HLS-specific sequence numbering initialization
/// and RFC 8216 default AES-128 IV derivation in [`HlsSegment::prepare_chunk`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HlsSegment {
    pub segment: Segment,
}

impl HlsSegment {
    /// Constructs a new [`HlsSegment`] bound to `parent_url` and media
    /// sequence number `sequence` (`HLSSegment::HLSSegment`).
    pub fn new(parent_url: Option<String>, sequence: u64) -> Self {
        let mut segment = Segment::new(parent_url);
        segment.debug_name = String::from("HLSSegment");
        segment.set_sequence_number(sequence);
        Self { segment }
    }

    /// Synthesizes the default 16-byte AES-128 IV from a media sequence number.
    ///
    /// Matches upstream `HLSSegment::prepareChunk` (`HLSSegment.cpp`):
    /// clears a 16-byte buffer and writes the lower 32 bits of `sequence` in
    /// big-endian order into bytes `12..16`.
    pub fn derive_aes128_sequence_iv(sequence: u64) -> [u8; HLS_AES128_IV_LEN] {
        let mut iv = [0u8; HLS_AES128_IV_LEN];
        iv[15] = ((sequence >> 0) & 0xff) as u8;
        iv[14] = ((sequence >> 8) & 0xff) as u8;
        iv[13] = ((sequence >> 16) & 0xff) as u8;
        iv[12] = ((sequence >> 24) & 0xff) as u8;
        iv
    }

    /// Prepares `chunk` for download/decryption (`HLSSegment::prepareChunk`).
    ///
    /// When `encryption.method` is [`EncryptionMethod::Aes128`] and an explicit
    /// 16-byte IV has not been supplied, generates the default IV from
    /// `self.sequence_number()` before delegating to [`Segment::prepare_chunk`].
    pub fn prepare_chunk(
        &mut self,
        res: &SharedResources,
        chunk: &mut SegmentChunk,
        rep: &BaseRepresentation,
    ) -> VlcResult<bool> {
        if self.segment.encryption.method == EncryptionMethod::Aes128
            && self.segment.encryption.iv.len() != HLS_AES128_IV_LEN
        {
            let seq = self.segment.sequence_number();
            self.segment.encryption.iv = Self::derive_aes128_sequence_iv(seq).to_vec();
        }

        self.segment.prepare_chunk(res, chunk, rep)
    }

    /// Creates and prepares a [`SegmentChunk`] using HLS chunk preparation.
    pub fn to_chunk(
        &mut self,
        res: &SharedResources,
        index: usize,
        rep: &BaseRepresentation,
    ) -> VlcResult<SegmentChunk> {
        let mut chunk = self.segment.build_chunk(index, rep);
        self.prepare_chunk(res, &mut chunk, rep)?;
        Ok(chunk)
    }
}

impl Deref for HlsSegment {
    type Target = Segment;

    fn deref(&self) -> &Self::Target {
        &self.segment
    }
}

impl DerefMut for HlsSegment {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.segment
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hls_segment_new_sets_sequence_and_defaults() {
        let mut seg = HlsSegment::new(
            Some(String::from("https://example.com/hls/playlist.m3u8")),
            42,
        );
        seg.set_source_url("seg00042.ts");
        seg.set_display_time(vlc_tick_from_sec(10));

        assert_eq!(seg.sequence_number(), 42);
        assert_eq!(seg.display_time(), vlc_tick_from_sec(10));
        assert_eq!(
            seg.resolved_url(),
            "https://example.com/hls/seg00042.ts"
        );
        assert_eq!(
            seg.discontinuity_sequence_number(),
            DISCONTINUITY_SEQUENCE_UNSET
        );
    }

    #[test]
    fn test_prepare_chunk_synthesizes_aes128_iv_from_sequence() {
        let res = SharedResources::new();
        let rep = BaseRepresentation::new("720p");
        let mut seg = HlsSegment::new(None, 0x0102_0304);
        seg.set_source_url("https://cdn.example.com/chunk.ts");
        seg.set_encryption(CommonEncryption {
            method: EncryptionMethod::Aes128,
            uri: String::from("https://cdn.example.com/key.bin"),
            iv: Vec::new(),
        });

        let mut chunk = SegmentChunk::new(seg.resolved_url(), &rep.id);
        let ok = seg.prepare_chunk(&res, &mut chunk, &rep).unwrap();
        assert!(ok);

        let expected_iv = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x01, 0x02, 0x03, 0x04];
        assert_eq!(seg.encryption().iv, expected_iv);
        assert_eq!(chunk.encryption.as_ref().unwrap().iv, expected_iv);
    }

    #[test]
    fn test_prepare_chunk_preserves_explicit_16_byte_iv() {
        let res = SharedResources::new();
        let rep = BaseRepresentation::new("1080p");
        let explicit_iv = vec![0xaa; HLS_AES128_IV_LEN];
        let mut seg = HlsSegment::new(None, 99);
        seg.set_encryption(CommonEncryption {
            method: EncryptionMethod::Aes128,
            uri: String::from("https://cdn.example.com/key.bin"),
            iv: explicit_iv.clone(),
        });

        let mut chunk = SegmentChunk::new("chunk.ts", &rep.id);
        assert!(seg.prepare_chunk(&res, &mut chunk, &rep).unwrap());
        assert_eq!(seg.encryption().iv, explicit_iv);
        assert_eq!(chunk.encryption.as_ref().unwrap().iv, explicit_iv);
    }

    #[test]
    fn test_byte_range_contains_and_inherited_encryption() {
        let res = SharedResources::new();
        let mut rep = BaseRepresentation::new("audio");
        rep.inherited_encryption = CommonEncryption {
            method: EncryptionMethod::AesSample,
            uri: String::from("skd://key-id"),
            iv: vec![1, 2, 3, 4],
        };

        let mut seg = HlsSegment::new(Some(String::from("https://example.com/index.m3u8")), 7);
        seg.set_source_url("media.mp4");
        seg.set_byte_range(100, 299);
        seg.discontinuity = true;
        seg.set_discontinuity_sequence_number(2);

        assert!(!seg.contains(99));
        assert!(seg.contains(100));
        assert!(seg.contains(299));
        assert!(!seg.contains(300));
        assert_eq!(seg.offset(), 100);

        let chunk = seg.to_chunk(&res, 7, &rep).unwrap();
        assert_eq!(chunk.byte_range, Some((100, 299)));
        assert!(chunk.discontinuity);
        assert_eq!(chunk.discontinuity_sequence_number, 2);
        assert_eq!(
            chunk.encryption.as_ref().unwrap().method,
            EncryptionMethod::AesSample
        );
    }
}
