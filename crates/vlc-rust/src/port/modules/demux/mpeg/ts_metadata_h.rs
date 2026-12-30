//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_metadata.h`
//! (TS demuxer metadata handling).
//!
//! Upstream provenance:
//! - Source: `modules/demux/mpeg/ts_metadata.h`
//! - Copyright (C) 2016 - VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! This module is 100% self-contained safe Rust using only `std` and
//! `crate::prelude::*`, preserving the `METADATA_IDENTIFIER_ID3` identifier
//! and `Metadata_stream_processor_New` processor interface from `ts_metadata.h`.

use crate::prelude::*;

/// FourCC format identifier for ID3 metadata carried in MPEG-TS (`METADATA_IDENTIFIER_ID3`).
///
/// Matches upstream `#define METADATA_IDENTIFIER_ID3 VLC_FOURCC('I','D','3',' ')`.
pub const METADATA_IDENTIFIER_ID3: VlcFourcc = VlcFourcc::from_bytes(*b"ID3 ");

/// PES `private_stream_1` stream ID used for synchronous ID3 metadata in MPEG-TS
/// (ISO/IEC 13818-1 section 2.12.3).
pub const METADATA_PES_STREAM_ID_PRIVATE_1: u8 = 0xBD;

/// Metadata descriptor parameters associated with a TS elementary stream.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct TsMetadataDescriptor {
    /// Metadata service identifier (`metadata.i_service_id`).
    pub service_id: u8,
    /// Metadata format identifier (`metadata.i_format_identifier`), e.g. [`METADATA_IDENTIFIER_ID3`].
    pub format_identifier: VlcFourcc,
}

/// Minimal TS stream descriptor passed to [`metadata_stream_processor_new`] (`ts_stream_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct TsMetadataStream {
    /// Program / group number for `ES_OUT_SET_GROUP_META` updates.
    pub program_number: i32,
    /// Metadata elementary stream descriptor.
    pub metadata: TsMetadataDescriptor,
}

/// Sink interface representing VLC's `es_out_t` for emitting group-level metadata.
pub trait TsEsOut {
    /// Delivers parsed group metadata (`ES_OUT_SET_GROUP_META`) for `program_number`.
    fn set_group_meta(&mut self, program_number: i32, meta: VlcMeta);
}

/// Recording [`TsEsOut`] implementation that captures emitted `(program_number, VlcMeta)` pairs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TsMetadataOut {
    pub updates: Vec<(i32, VlcMeta)>,
}

impl TsMetadataOut {
    /// Creates an empty metadata recorder.
    pub fn new() -> Self {
        Self::default()
    }
}

impl TsEsOut for TsMetadataOut {
    fn set_group_meta(&mut self, program_number: i32, meta: VlcMeta) {
        self.updates.push((program_number, meta));
    }
}

/// Stream processor interface mirroring `ts_stream_processor_t` (`pf_reset`, `pf_push`, and `Drop`).
pub trait TsStreamProcessor {
    /// Resets any buffered fragment or parser state (`pf_reset`).
    fn reset(&mut self);

    /// Processes a PES payload block for `stream_id` and returns the output block (`pf_push`).
    fn push(&mut self, stream_id: u8, block: VlcFrame) -> Option<VlcFrame>;
}

/// Parsed ID3v2 header summary extracted from a synchronous ID3 metadata payload.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Id3v2Header {
    pub version_major: u8,
    pub version_minor: u8,
    pub flags: u8,
    pub payload_size: u32,
}

/// Parses a 10-byte ID3v2 tag header (`"ID3"` + version + flags + 28-bit synchsafe size).
pub fn parse_id3v2_header(data: &[u8]) -> Option<Id3v2Header> {
    if data.len() < 10 || &data[..3] != b"ID3" {
        return None;
    }
    let version_major = data[3];
    let version_minor = data[4];
    if version_major == 0xFF || version_minor == 0xFF {
        return None;
    }
    let size_bytes = &data[6..10];
    if size_bytes.iter().any(|&b| (b & 0x80) != 0) {
        return None;
    }
    let payload_size = ((size_bytes[0] as u32) << 21)
        | ((size_bytes[1] as u32) << 14)
        | ((size_bytes[2] as u32) << 7)
        | (size_bytes[3] as u32);

    Some(Id3v2Header {
        version_major,
        version_minor,
        flags: data[5],
        payload_size,
    })
}

/// TS metadata stream processor created by [`metadata_stream_processor_new`].
#[derive(Debug, Clone)]
pub struct MetadataStreamProcessor<O: TsEsOut> {
    out: O,
    stream: TsMetadataStream,
    pending_fragments: Vec<VlcFrame>,
    sequence_number: u8,
}

impl<O: TsEsOut> MetadataStreamProcessor<O> {
    /// Creates a new [`MetadataStreamProcessor`] for `stream` targeting `out`.
    pub fn new(stream: TsMetadataStream, out: O) -> Self {
        Self {
            out,
            stream,
            pending_fragments: Vec::new(),
            sequence_number: 0,
        }
    }

    /// Returns the associated TS stream descriptor.
    pub fn stream(&self) -> &TsMetadataStream {
        &self.stream
    }

    /// Returns a shared reference to the underlying `es_out` sink.
    pub fn es_out(&self) -> &O {
        &self.out
    }

    /// Returns a mutable reference to the underlying `es_out` sink.
    pub fn es_out_mut(&mut self) -> &mut O {
        &mut self.out
    }

    /// Returns the number of currently buffered metadata fragments.
    pub fn pending_fragment_count(&self) -> usize {
        self.pending_fragments.len()
    }

    /// Returns the last observed metadata AU sequence number.
    pub fn sequence_number(&self) -> u8 {
        self.sequence_number
    }

    /// Consumes the processor and returns its stream descriptor and `es_out` sink.
    pub fn into_parts(self) -> (TsMetadataStream, O) {
        (self.stream, self.out)
    }
}

impl<O: TsEsOut> TsStreamProcessor for MetadataStreamProcessor<O> {
    fn reset(&mut self) {
        self.pending_fragments.clear();
        self.sequence_number = 0;
    }

    fn push(&mut self, stream_id: u8, block: VlcFrame) -> Option<VlcFrame> {
        if stream_id == METADATA_PES_STREAM_ID_PRIVATE_1
            && self.stream.metadata.format_identifier == METADATA_IDENTIFIER_ID3
        {
            let mut meta = VlcMeta::new();
            meta.set("format_identifier", METADATA_IDENTIFIER_ID3.to_string());
            if let Some(hdr) = parse_id3v2_header(&block.data) {
                meta.set(
                    "id3_version",
                    format!("2.{}.{}", hdr.version_major, hdr.version_minor),
                );
                meta.set("id3_payload_size", hdr.payload_size.to_string());
            }
            self.out.set_group_meta(self.stream.program_number, meta);
        }

        Some(block)
    }
}

/// Allocates and initializes a metadata stream processor (`Metadata_stream_processor_New`).
pub fn metadata_stream_processor_new<O: TsEsOut>(
    stream: TsMetadataStream,
    out: O,
) -> MetadataStreamProcessor<O> {
    MetadataStreamProcessor::new(stream, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_identifier_id3_matches_upstream_fourcc() {
        assert_eq!(METADATA_IDENTIFIER_ID3.to_bytes(), *b"ID3 ");
        assert_eq!(METADATA_IDENTIFIER_ID3.to_string(), "ID3 ");
        assert_eq!(
            METADATA_IDENTIFIER_ID3,
            VlcFourcc::from_bytes([b'I', b'D', b'3', b' '])
        );
    }

    #[test]
    fn parse_id3v2_header_decodes_synchsafe_size() {
        // ID3v2.4.0, flags=0, synchsafe size = (1 << 7) | 5 = 133
        let raw = [b'I', b'D', b'3', 4, 0, 0, 0, 0, 1, 5, 0x54, 0x49];
        let hdr = parse_id3v2_header(&raw).expect("valid ID3v2 header");
        assert_eq!(hdr.version_major, 4);
        assert_eq!(hdr.version_minor, 0);
        assert_eq!(hdr.flags, 0);
        assert_eq!(hdr.payload_size, 133);

        // Non-synchsafe byte (MSB set) must be rejected.
        let invalid_size = [b'I', b'D', b'3', 4, 0, 0, 0, 0, 0x80, 0];
        assert_eq!(parse_id3v2_header(&invalid_size), None);
        assert_eq!(parse_id3v2_header(b"NOT_ID3"), None);
    }

    #[test]
    fn processor_emits_group_meta_on_id3_private_stream_1() {
        let stream = TsMetadataStream {
            program_number: 42,
            metadata: TsMetadataDescriptor {
                service_id: 1,
                format_identifier: METADATA_IDENTIFIER_ID3,
            },
        };
        let mut proc = metadata_stream_processor_new(stream, TsMetadataOut::new());

        let payload = vec![b'I', b'D', b'3', 3, 0, 0, 0, 0, 0, 10];
        let frame = VlcFrame::new(payload.clone());
        let forwarded = proc.push(METADATA_PES_STREAM_ID_PRIVATE_1, frame);

        assert_eq!(forwarded.as_ref().map(|f| f.data.as_slice()), Some(payload.as_slice()));
        assert_eq!(proc.es_out().updates.len(), 1);
        let (prog, meta) = &proc.es_out().updates[0];
        assert_eq!(*prog, 42);
        assert_eq!(meta.get("format_identifier"), Some("ID3 "));
        assert_eq!(meta.get("id3_version"), Some("2.3.0"));
        assert_eq!(meta.get("id3_payload_size"), Some("10"));
    }

    #[test]
    fn processor_ignores_non_id3_or_other_stream_ids_and_resets() {
        let stream = TsMetadataStream {
            program_number: 7,
            metadata: TsMetadataDescriptor {
                service_id: 0,
                format_identifier: VlcFourcc::from_bytes(*b"KLVA"),
            },
        };
        let mut proc = metadata_stream_processor_new(stream, TsMetadataOut::new());
        let frame = VlcFrame::new(vec![0x01, 0x02, 0x03]);
        let out = proc.push(0xE0, frame);
        assert!(out.is_some());
        assert!(proc.es_out().updates.is_empty());

        proc.reset();
        assert_eq!(proc.pending_fragment_count(), 0);
        assert_eq!(proc.sequence_number(), 0);
    }
}
