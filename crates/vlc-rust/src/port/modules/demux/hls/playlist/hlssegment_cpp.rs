//! Pure-Rust port of `videolan/vlc` `modules/demux/hls/playlist/HLSSegment.cpp`
//! (and its paired declaration `modules/demux/hls/playlist/HLSSegment.hpp`).
//!
//! Copyright (C) 2015 VideoLAN and VLC authors
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (`LGPL-2.1-or-later`).

use std::collections::HashMap;
use std::ops::{Deref, DerefMut};

use crate::prelude::*;

/// Expected AES-128 key and initialization vector length in bytes.
pub const HLS_AES128_KEY_LEN: usize = 16;

/// Expected AES-128 IV length in bytes.
pub const HLS_AES128_IV_LEN: usize = 16;

/// Stream encryption method (`adaptive::encryption::CommonEncryption::Method`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EncryptionMethod {
    #[default]
    None,
    Aes128,
    AesSample,
}

/// Segment/representation encryption parameters (`adaptive::encryption::CommonEncryption`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CommonEncryption {
    pub method: EncryptionMethod,
    pub uri: String,
    pub iv: Vec<u8>,
}

impl CommonEncryption {
    /// Creates an unencrypted `CommonEncryption` descriptor.
    pub fn new() -> Self {
        Self::default()
    }

    /// Fills any unset fields from `other` (`CommonEncryption::mergeWith`).
    pub fn merge_with(&mut self, other: &Self) {
        if self.method == EncryptionMethod::None && other.method != EncryptionMethod::None {
            self.method = other.method;
        }
        if self.uri.is_empty() && !other.uri.is_empty() {
            self.uri = other.uri.clone();
        }
        if self.iv.is_empty() && !other.iv.is_empty() {
            self.iv = other.iv.clone();
        }
    }
}

/// Shared playlist/keyring resources (`adaptive::SharedResources`).
#[derive(Debug, Clone, Default)]
pub struct SharedResources {
    keys: HashMap<String, Vec<u8>>,
}

impl SharedResources {
    /// Creates an empty `SharedResources` key registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a decryption key for a key URI.
    pub fn register_key(&mut self, uri: impl Into<String>, key: Vec<u8>) {
        self.keys.insert(uri.into(), key);
    }

    /// Looks up a decryption key by URI.
    pub fn get_key(&self, uri: &str) -> Option<&[u8]> {
        self.keys.get(uri).map(Vec::as_slice)
    }
}

/// Active decryption session attached to a chunk (`adaptive::encryption::CommonEncryptionSession`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CommonEncryptionSession {
    key: Vec<u8>,
    encryption: CommonEncryption,
    active: bool,
}

impl CommonEncryptionSession {
    /// Creates an inactive encryption session.
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts the session against `res` and `enc` (`CommonEncryptionSession::start`).
    pub fn start(&mut self, res: &SharedResources, enc: &CommonEncryption) -> bool {
        if self.active {
            self.close();
        }
        self.encryption = enc.clone();

        if self.encryption.method == EncryptionMethod::Aes128 {
            if self.encryption.iv.len() != HLS_AES128_IV_LEN {
                return false;
            }
            if self.key.is_empty() {
                if !self.encryption.uri.is_empty() {
                    if let Some(found) = res.get_key(&self.encryption.uri) {
                        self.key = found.to_vec();
                    }
                }
                if self.key.len() != HLS_AES128_KEY_LEN {
                    return false;
                }
            }
        }

        self.active = true;
        true
    }

    /// Closes and clears session state (`CommonEncryptionSession::close`).
    pub fn close(&mut self) {
        self.key.clear();
        self.active = false;
    }

    /// Returns whether the encryption session is active.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Returns the resolved encryption descriptor.
    pub fn encryption(&self) -> &CommonEncryption {
        &self.encryption
    }

    /// Returns the resolved key bytes.
    pub fn key(&self) -> &[u8] {
        &self.key
    }
}

/// Representation context providing inherited encryption (`adaptive::playlist::BaseRepresentation`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BaseRepresentation {
    inherited_encryption: CommonEncryption,
}

impl BaseRepresentation {
    /// Creates a representation with no inherited encryption.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the inherited encryption parameters.
    pub fn set_inherited_encryption(&mut self, encryption: CommonEncryption) {
        self.inherited_encryption = encryption;
    }

    /// Returns the inherited encryption parameters (`BaseRepresentation::intheritEncryption`).
    pub fn inherit_encryption(&self) -> &CommonEncryption {
        &self.inherited_encryption
    }
}

/// Downloadable segment chunk (`adaptive::playlist::SegmentChunk`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SegmentChunk {
    pub sequence: u64,
    pub discontinuity: bool,
    pub discontinuity_sequence_number: u64,
    encryption_session: Option<CommonEncryptionSession>,
}

impl SegmentChunk {
    /// Creates a new `SegmentChunk`.
    pub fn new() -> Self {
        Self {
            sequence: 0,
            discontinuity: false,
            discontinuity_sequence_number: u64::MAX,
            encryption_session: None,
        }
    }

    /// Attaches an active encryption session (`SegmentChunk::setEncryptionSession`).
    pub fn set_encryption_session(&mut self, session: CommonEncryptionSession) {
        self.encryption_session = Some(session);
    }

    /// Returns the attached encryption session, if any.
    pub fn encryption_session(&self) -> Option<&CommonEncryptionSession> {
        self.encryption_session.as_ref()
    }
}

/// Base adaptive playlist segment (`adaptive::playlist::ISegment` / `Segment`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Segment {
    pub parent_url: String,
    pub source_url: String,
    pub start_time: i64,
    pub duration: i64,
    pub discontinuity: bool,
    pub encryption: CommonEncryption,
    pub start_byte: usize,
    pub end_byte: usize,
    pub debug_name: String,
    pub templated: bool,
    sequence: u64,
    discontinuity_sequence_number: u64,
    display_time: VlcTick,
}

impl Segment {
    /// Creates a new base `Segment` with `parent_url` (`Segment::Segment`).
    pub fn new(parent_url: impl Into<String>) -> Self {
        Self {
            parent_url: parent_url.into(),
            source_url: String::new(),
            start_time: 0,
            duration: 0,
            discontinuity: false,
            encryption: CommonEncryption::new(),
            start_byte: 0,
            end_byte: 0,
            debug_name: "Segment".to_string(),
            templated: false,
            sequence: 0,
            discontinuity_sequence_number: u64::MAX,
            display_time: VLC_TICK_INVALID,
        }
    }

    /// Sets the media sequence number (`ISegment::setSequenceNumber`).
    pub fn set_sequence_number(&mut self, seq: u64) {
        self.sequence = seq;
    }

    /// Returns the media sequence number (`ISegment::getSequenceNumber`).
    pub fn get_sequence_number(&self) -> u64 {
        self.sequence
    }

    /// Sets the discontinuity sequence number (`ISegment::setDiscontinuitySequenceNumber`).
    pub fn set_discontinuity_sequence_number(&mut self, seq: u64) {
        self.discontinuity_sequence_number = seq;
    }

    /// Returns the discontinuity sequence number (`ISegment::getDiscontinuitySequenceNumber`).
    pub fn get_discontinuity_sequence_number(&self) -> u64 {
        self.discontinuity_sequence_number
    }

    /// Sets the inclusive/exclusive byte range (`ISegment::setByteRange`).
    pub fn set_byte_range(&mut self, start: usize, end: usize) {
        self.start_byte = start;
        self.end_byte = end;
    }

    /// Returns the starting byte offset (`ISegment::getOffset`).
    pub fn get_offset(&self) -> usize {
        self.start_byte
    }

    /// Returns whether `byte` lies within the configured byte range (`ISegment::contains`).
    pub fn contains(&self, byte: usize) -> bool {
        if self.start_byte == self.end_byte {
            return false;
        }
        byte >= self.start_byte && byte <= self.end_byte
    }

    /// Sets segment encryption (`ISegment::setEncryption`).
    pub fn set_encryption(&mut self, encryption: CommonEncryption) {
        self.encryption = encryption;
    }

    /// Sets the display timestamp (`ISegment::setDisplayTime`).
    pub fn set_display_time(&mut self, time: VlcTick) {
        self.display_time = time;
    }

    /// Returns the display timestamp (`ISegment::getDisplayTime`).
    pub fn get_display_time(&self) -> VlcTick {
        self.display_time
    }

    /// Sets the segment source URL (`Segment::setSourceUrl`).
    pub fn set_source_url(&mut self, url: impl Into<String>) {
        self.source_url = url.into();
    }

    /// Prepares `chunk` for download/decryption (`ISegment::prepareChunk`).
    pub fn prepare_chunk(
        &self,
        res: &SharedResources,
        chunk: &mut SegmentChunk,
        rep: &BaseRepresentation,
    ) -> bool {
        let mut enc = self.encryption.clone();
        enc.merge_with(rep.inherit_encryption());

        if enc.method != EncryptionMethod::None {
            let mut session = CommonEncryptionSession::new();
            if !session.start(res, &enc) {
                return false;
            }
            chunk.set_encryption_session(session);
        }
        true
    }
}

/// HLS playlist media segment (`hls::playlist::HLSSegment`).
///
/// Extends `Segment` with sequence-number initialization and RFC 8216 AES-128
/// implicit initialization vector synthesis during `prepare_chunk`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HlsSegment {
    pub segment: Segment,
}

impl HlsSegment {
    /// Constructs a new `HlsSegment` for `parent_url` and media sequence `seq`
    /// (`HLSSegment::HLSSegment`).
    pub fn new(parent_url: impl Into<String>, seq: u64) -> Self {
        let mut segment = Segment::new(parent_url);
        segment.set_sequence_number(seq);
        Self { segment }
    }

    /// Prepares `chunk` for fetching and decryption (`HLSSegment::prepareChunk`).
    ///
    /// When `encryption.method` is `EncryptionMethod::Aes128` and no 16-byte IV
    /// has been provided, derives the 16-byte IV from the media sequence number
    /// (writing the lower 32 bits in big-endian order into bytes `12..16`, matching
    /// upstream VLC), then delegates to `Segment::prepare_chunk`.
    pub fn prepare_chunk(
        &mut self,
        res: &SharedResources,
        chunk: &mut SegmentChunk,
        rep: &BaseRepresentation,
    ) -> bool {
        if self.segment.encryption.method == EncryptionMethod::Aes128
            && self.segment.encryption.iv.len() != HLS_AES128_IV_LEN
        {
            let sequence = self.segment.get_sequence_number();
            self.segment.encryption.iv.clear();
            self.segment.encryption.iv.resize(HLS_AES128_IV_LEN, 0);
            self.segment.encryption.iv[15] = ((sequence >> 0) & 0xff) as u8;
            self.segment.encryption.iv[14] = ((sequence >> 8) & 0xff) as u8;
            self.segment.encryption.iv[13] = ((sequence >> 16) & 0xff) as u8;
            self.segment.encryption.iv[12] = ((sequence >> 24) & 0xff) as u8;
        }

        self.segment.prepare_chunk(res, chunk, rep)
    }

    /// Checked variant of [`HlsSegment::prepare_chunk`] returning a [`VlcResult`].
    pub fn prepare_chunk_checked(
        &mut self,
        res: &SharedResources,
        chunk: &mut SegmentChunk,
        rep: &BaseRepresentation,
    ) -> VlcResult<()> {
        if self.prepare_chunk(res, chunk, rep) {
            Ok(())
        } else {
            Err(VlcError::InvalidArg(
                "failed to prepare HLS segment encryption session".to_string(),
            ))
        }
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
    fn constructor_sets_sequence_number_and_defaults() {
        let seg = HlsSegment::new("https://example.com/stream.m3u8", 42);
        assert_eq!(seg.parent_url, "https://example.com/stream.m3u8");
        assert_eq!(seg.get_sequence_number(), 42);
        assert_eq!(seg.get_display_time(), VLC_TICK_INVALID);
        assert_eq!(seg.get_discontinuity_sequence_number(), u64::MAX);
        assert_eq!(seg.encryption.method, EncryptionMethod::None);
    }

    #[test]
    fn prepare_chunk_aes128_generates_iv_from_sequence() {
        let mut seg = HlsSegment::new("https://example.com/stream.m3u8", 0x1234_5678);
        seg.set_encryption(CommonEncryption {
            method: EncryptionMethod::Aes128,
            uri: "https://example.com/key.bin".to_string(),
            iv: Vec::new(),
        });

        let mut res = SharedResources::new();
        res.register_key("https://example.com/key.bin", vec![0xAB; HLS_AES128_KEY_LEN]);
        let rep = BaseRepresentation::new();
        let mut chunk = SegmentChunk::new();

        assert!(seg.prepare_chunk(&res, &mut chunk, &rep));
        assert_eq!(
            seg.encryption.iv,
            vec![0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x12, 0x34, 0x56, 0x78]
        );
        let session = chunk
            .encryption_session()
            .expect("AES-128 chunk should have an active encryption session");
        assert!(session.is_active());
        assert_eq!(session.key(), &[0xAB; HLS_AES128_KEY_LEN]);
        assert_eq!(session.encryption().iv, seg.encryption.iv);
    }

    #[test]
    fn prepare_chunk_preserves_explicit_16_byte_iv() {
        let explicit_iv = vec![
            0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88, 0x99, 0xaa, 0xbb, 0xcc, 0xdd,
            0xee, 0xff,
        ];
        let mut seg = HlsSegment::new("https://example.com/stream.m3u8", 99);
        seg.set_encryption(CommonEncryption {
            method: EncryptionMethod::Aes128,
            uri: "https://example.com/key.bin".to_string(),
            iv: explicit_iv.clone(),
        });

        let mut res = SharedResources::new();
        res.register_key("https://example.com/key.bin", vec![0xCD; HLS_AES128_KEY_LEN]);
        let rep = BaseRepresentation::new();
        let mut chunk = SegmentChunk::new();

        assert!(seg.prepare_chunk(&res, &mut chunk, &rep));
        assert_eq!(seg.encryption.iv, explicit_iv);
        let session = chunk.encryption_session().unwrap();
        assert_eq!(session.encryption().iv, explicit_iv);
    }

    #[test]
    fn prepare_chunk_unencrypted_and_missing_key_behavior() {
        let res = SharedResources::new();
        let rep = BaseRepresentation::new();

        let mut plain = HlsSegment::new("https://example.com/stream.m3u8", 1);
        let mut plain_chunk = SegmentChunk::new();
        assert!(plain.prepare_chunk_checked(&res, &mut plain_chunk, &rep).is_ok());
        assert!(plain_chunk.encryption_session().is_none());

        let mut encrypted = HlsSegment::new("https://example.com/stream.m3u8", 2);
        encrypted.set_encryption(CommonEncryption {
            method: EncryptionMethod::Aes128,
            uri: "https://example.com/missing.key".to_string(),
            iv: Vec::new(),
        });
        let mut encrypted_chunk = SegmentChunk::new();
        assert!(!encrypted.prepare_chunk(&res, &mut encrypted_chunk, &rep));
        assert_eq!(encrypted.encryption.iv.len(), HLS_AES128_IV_LEN);
        assert_eq!(encrypted.encryption.iv[15], 2);
        assert!(encrypted_chunk.encryption_session().is_none());
        assert!(matches!(
            encrypted.prepare_chunk_checked(&res, &mut encrypted_chunk, &rep),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
