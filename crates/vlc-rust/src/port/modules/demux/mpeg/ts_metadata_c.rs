//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_metadata.c`
//! (with companion declarations from `modules/demux/mpeg/ts_metadata.h` and
//! inline ID3v2 helpers from `modules/meta_engine/ID3Tag.h`, `ID3Meta.h`, and
//! `ID3Text.h`).
//!
//! Transport Stream metadata stream processor: handles PES private stream 1
//! (`0xbd`) carrying ID3v2 metadata (`"ID3 "`) and dispatches parsed group
//! metadata to `es_out`, as well as ISO/IEC 13818-1 Metadata Access Unit (MAU)
//! cell aggregation and sequencing.
//!
//! Upstream provenance:
//! - Source: `modules/demux/mpeg/ts_metadata.c` (~215 LOC), VideoLAN / VLC
//! - Copyright (C) 2016 - VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// FourCC identifying ID3v2 metadata streams (`METADATA_IDENTIFIER_ID3`).
pub const METADATA_IDENTIFIER_ID3: VlcFourcc = VlcFourcc::from_bytes(*b"ID3 ");

/// MPEG-2 PES `stream_id` for Private Stream 1 carrying synchronous/asynchronous
/// metadata in PES packets (ISO/IEC 13818-1 section 2.12.3).
pub const METADATA_PES_STREAM_ID: u8 = 0xbd;

/// Size in bytes of a Metadata Access Unit (MAU) cell header.
pub const MAU_HEADER_SIZE: usize = 5;

/// Fragmentation indicator extracted from bits `[7:6]` of byte 2 of a MAU cell header.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MauFragmentIndication {
    /// Middle fragment of a segmented MAU (`0x00`).
    Middle = 0x00,
    /// Last fragment of a segmented MAU (`0x01`).
    Last = 0x01,
    /// First fragment of a segmented MAU (`0x02`).
    First = 0x02,
    /// Complete unfragmented MAU (`0x03`).
    Full = 0x03,
}

impl MauFragmentIndication {
    /// Extracts the 2-bit fragment indication from byte 2 of a MAU cell header.
    pub const fn from_header_byte(byte: u8) -> Self {
        match (byte >> 6) & 0x03 {
            0x00 => Self::Middle,
            0x01 => Self::Last,
            0x02 => Self::First,
            _ => Self::Full,
        }
    }
}

/// Metadata descriptor fields attached to a TS elementary stream (`ts_es_t::metadata`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TsMetadataConfig {
    /// `metadata_service_id` (8-bit service selector inside MAU headers).
    pub i_service_id: u8,
    /// `metadata_application_format_identifier`.
    pub i_application_format_identifier: u32,
    /// `metadata_format_identifier` (e.g. [`METADATA_IDENTIFIER_ID3`]).
    pub i_format_identifier: VlcFourcc,
}

/// Elementary stream descriptors consumed by the TS metadata processor (`ts_es_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TsEsMetadataInfo {
    /// Program number (`p_es->p_program->i_number`) targeted by `ES_OUT_SET_GROUP_META`.
    pub program_number: i32,
    /// Metadata descriptor configuration (`p_es->metadata`).
    pub metadata: TsMetadataConfig,
}

/// TS stream wrapper passed to [`MetadataStreamProcessor::new`] (`ts_stream_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TsStreamMetadata {
    /// Active elementary stream metadata descriptor (`p_stream->p_es`).
    pub p_es: Option<TsEsMetadataInfo>,
}

impl TsStreamMetadata {
    /// Creates a stream descriptor bound to the given elementary stream info.
    pub const fn new(es: TsEsMetadataInfo) -> Self {
        Self { p_es: Some(es) }
    }
}

/// Output sink receiving `ES_OUT_SET_GROUP_META` controls from the metadata processor.
pub trait MetadataEsOut {
    /// Dispatches `ES_OUT_SET_GROUP_META` for `group` with the parsed metadata map.
    fn set_group_meta(&mut self, group: i32, meta: &VlcMeta) -> VlcResult<()>;
}

/// Default in-memory [`MetadataEsOut`] implementation recording per-program metadata.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GroupMetaOut {
    /// Most recent metadata received per program group number.
    pub groups: HashMap<i32, VlcMeta>,
    /// Total number of `ES_OUT_SET_GROUP_META` control calls dispatched.
    pub updates_count: u64,
}

impl GroupMetaOut {
    /// Creates an empty metadata output recorder.
    pub fn new() -> Self {
        Self::default()
    }
}

impl MetadataEsOut for GroupMetaOut {
    fn set_group_meta(&mut self, group: i32, meta: &VlcMeta) -> VlcResult<()> {
        self.groups.insert(group, meta.clone());
        self.updates_count = self.updates_count.saturating_add(1);
        Ok(())
    }
}

/// Generic TS stream processor interface (`ts_stream_processor_t`).
pub trait TsStreamProcessor {
    /// Resets buffered assembly state (`pf_reset`).
    fn reset(&mut self);

    /// Processes a PES payload block for `stream_id` and returns the block for downstream (`pf_push`).
    fn push(&mut self, stream_id: u8, block: VlcFrame) -> VlcFrame;
}

/// ID3v2 text encoding identifiers from `ID3Text.h`.
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Id3Encoding {
    Iso8859_1 = 0x00,
    Utf16 = 0x01,
    Utf16Be = 0x02,
    Utf8 = 0x03,
}

impl Id3Encoding {
    /// Parses a raw ID3v2 encoding byte.
    pub const fn from_u8(val: u8) -> Option<Self> {
        match val {
            0x00 => Some(Self::Iso8859_1),
            0x01 => Some(Self::Utf16),
            0x02 => Some(Self::Utf16Be),
            0x03 => Some(Self::Utf8),
            _ => None,
        }
    }

    /// Terminator byte width (`ID3TextTerminatorSize`): 2 for UTF-16, 1 otherwise.
    pub const fn terminator_size(self) -> usize {
        match self {
            Self::Utf16 | Self::Utf16Be => 2,
            Self::Iso8859_1 | Self::Utf8 => 1,
        }
    }
}

/// Reads a 32-bit big-endian or 28-bit syncsafe ID3v2 size (`ID3TAG_ReadSize`).
pub fn id3_tag_read_size(buf: &[u8; 4], syncsafe: bool) -> u32 {
    if !syncsafe {
        return u32::from_be_bytes(*buf);
    }
    (buf[3] as u32 & 0x7F)
        | ((buf[2] as u32 & 0x7F) << 7)
        | ((buf[1] as u32 & 0x7F) << 14)
        | ((buf[0] as u32 & 0x7F) << 21)
}

/// Validates an ID3v2 header (`"ID3"`) or footer (`"3DI"`) (`ID3TAG_IsTag`).
pub fn id3_tag_is_tag(buf: &[u8], footer: bool) -> bool {
    if buf.len() < 10 {
        return false;
    }
    let magic = if footer { b"3DI" } else { b"ID3" };
    if &buf[..3] != magic {
        return false;
    }
    if buf[3] >= 0xFF || buf[4] >= 0xFF {
        return false;
    }
    let raw_size = u32::from_be_bytes([buf[6], buf[7], buf[8], buf[9]]);
    (raw_size & 0x8080_8080) == 0
}

/// Parses an ID3v2 tag block and invokes `callback` for each non-empty frame (`ID3TAG_Parse`).
///
/// Returns the total consumed tag size in bytes (including header and optional footer),
/// or `0` if `peek` does not contain a complete valid ID3v2 tag.
pub fn id3_tag_parse<F>(peek: &[u8], mut callback: F) -> usize
where
    F: FnMut(VlcFourcc, &[u8]) -> VlcResult<()>,
{
    if !id3_tag_is_tag(peek, false) {
        return 0;
    }

    let size_bytes: [u8; 4] = [peek[6], peek[7], peek[8], peek[9]];
    let id3_size = id3_tag_read_size(&size_bytes, true) as usize;
    if id3_size > peek.len() - 10 {
        return 0;
    }

    let mut total_size = match id3_size.checked_add(10) {
        Some(n) => n,
        None => return 0,
    };

    if peek.len() > total_size && id3_tag_is_tag(&peek[total_size..], true) {
        total_size = total_size.saturating_add(10);
    }

    let major = peek[3];
    let flags = peek[5];
    let mut frames = &peek[10..10 + id3_size];

    if (major == 3 || major == 4) && (flags & 0x40) != 0 {
        if frames.len() < 6 {
            return 0;
        }
        let ext_bytes: [u8; 4] = [frames[0], frames[1], frames[2], frames[3]];
        let mut ext_hdr = id3_tag_read_size(&ext_bytes, true) as usize;
        if major == 3 {
            if ext_hdr != 6 && ext_hdr != 10 {
                return 0;
            }
            ext_hdr += 4;
        }
        if frames.len() < ext_hdr {
            return 0;
        }
        frames = &frames[ext_hdr..];
    }

    while frames.len() > 10 {
        let tag_name = VlcFourcc::from_bytes([frames[0], frames[1], frames[2], frames[3]]);
        let frame_size_bytes: [u8; 4] = [frames[4], frames[5], frames[6], frames[7]];
        let frame_size = id3_tag_read_size(&frame_size_bytes, major != 3) as usize;
        if frame_size > frames.len() - 10 {
            break;
        }

        let payload = &frames[10..10 + frame_size];
        if frame_size != 0 && callback(tag_name, payload).is_err() {
            break;
        }

        frames = &frames[10 + frame_size..];
    }

    total_size
}

fn trim_at_nul(s: String) -> String {
    match s.find('\0') {
        Some(idx) => s[..idx].to_string(),
        None => s,
    }
}

fn decode_utf16_units(bytes: &[u8], big_endian: bool) -> Option<String> {
    let mut units = Vec::with_capacity(bytes.len() / 2);
    for chunk in bytes.chunks_exact(2) {
        let code_unit = if big_endian {
            u16::from_be_bytes([chunk[0], chunk[1]])
        } else {
            u16::from_le_bytes([chunk[0], chunk[1]])
        };
        if code_unit == 0 {
            break;
        }
        units.push(code_unit);
    }
    String::from_utf16(&units).ok()
}

/// Converts an encoded ID3v2 text buffer (without leading encoding byte) (`ID3TextConv`).
pub fn id3_text_conv(buf: &[u8], charset: u8) -> Option<String> {
    if buf.is_empty() {
        return None;
    }
    let encoding = Id3Encoding::from_u8(charset)?;
    match encoding {
        Id3Encoding::Iso8859_1 => {
            let mut out = String::with_capacity(buf.len());
            for &b in buf {
                if b == 0 {
                    break;
                }
                out.push(b as char);
            }
            Some(out)
        }
        Id3Encoding::Utf16 => {
            if buf.len() >= 2 && buf[0] == 0xFE && buf[1] == 0xFF {
                decode_utf16_units(&buf[2..], true)
            } else if buf.len() >= 2 && buf[0] == 0xFF && buf[1] == 0xFE {
                decode_utf16_units(&buf[2..], false)
            } else {
                decode_utf16_units(buf, false)
            }
        }
        Id3Encoding::Utf16Be => decode_utf16_units(buf, true),
        Id3Encoding::Utf8 => {
            let slice = match buf.iter().position(|&b| b == 0) {
                Some(idx) => &buf[..idx],
                None => buf,
            };
            std::str::from_utf8(slice).ok().map(str::to_string)
        }
    }
}

/// Converts an ID3v2 text payload with a leading encoding byte (`ID3TextConvert`).
pub fn id3_text_convert(buf: &[u8]) -> Option<String> {
    if buf.is_empty() {
        return None;
    }
    id3_text_conv(&buf[1..], buf[0])
}

/// Returns byte length of the first NUL-terminated string excluding terminator (`ID3TextLength`).
pub fn id3_text_length(buf: &[u8], charset: u8) -> Option<usize> {
    let encoding = Id3Encoding::from_u8(charset)?;
    if encoding.terminator_size() == 2 {
        let mut i = 0;
        while i + 1 < buf.len() {
            if buf[i] == 0 && buf[i + 1] == 0 {
                return Some(i);
            }
            i += 2;
        }
        None
    } else {
        buf.iter().position(|&b| b == 0)
    }
}

const ID3_TAG_TO_META_KEY: &[(VlcFourcc, &str)] = &[
    (VlcFourcc::from_bytes(*b"TALB"), "Album"),
    (VlcFourcc::from_bytes(*b"TCMP"), "Compilation"),
    (VlcFourcc::from_bytes(*b"TDRC"), "Date"),
    (VlcFourcc::from_bytes(*b"TENC"), "Encoder"),
    (VlcFourcc::from_bytes(*b"TIT2"), "Title"),
    (VlcFourcc::from_bytes(*b"TOPE"), "Original Artist"),
    (VlcFourcc::from_bytes(*b"TORY"), "Original Release Year"),
    (VlcFourcc::from_bytes(*b"TPE1"), "Artist"),
    (VlcFourcc::from_bytes(*b"TPE2"), "AlbumArtist"),
    (VlcFourcc::from_bytes(*b"TRSN"), "Publisher"),
    (VlcFourcc::from_bytes(*b"TRSO"), "Radio Station Owner"),
];

fn id3_handle_text_tag(
    buf: &[u8],
    meta_key: &str,
    meta: &mut VlcMeta,
    updated: &mut Option<&mut bool>,
) -> bool {
    let Some(text) = id3_text_convert(buf) else {
        return false;
    };
    if !text.is_empty() {
        let changed = meta.get(meta_key) != Some(text.as_str());
        if changed {
            if let Some(flag) = updated.as_deref_mut() {
                *flag = true;
            }
            meta.set(meta_key, text);
        }
    }
    true
}

fn id3_handle_link_frame(
    buf: &[u8],
    meta: &mut VlcMeta,
    updated: &mut Option<&mut bool>,
) -> bool {
    if buf.len() <= 13 {
        return false;
    }
    let body = &buf[1..];
    let desc_len = body.iter().position(|&b| b == 0).unwrap_or(body.len());
    if desc_len < body.len().saturating_sub(1)
        && desc_len > 11
        && body.starts_with(b"artworkURL_")
    {
        let url_bytes = &body[desc_len + 1..];
        let url = trim_at_nul(String::from_utf8_lossy(url_bytes).into_owned());
        if meta.get("ArtworkURL") != Some(url.as_str()) {
            meta.set("ArtworkURL", url);
            if let Some(flag) = updated.as_deref_mut() {
                *flag = true;
            }
        }
    }
    true
}

/// Applies a single ID3v2 frame payload to `meta` (`ID3HandleTag`).
pub fn id3_handle_tag(
    buf: &[u8],
    tag: VlcFourcc,
    meta: &mut VlcMeta,
    mut updated: Option<&mut bool>,
) -> bool {
    if tag == VlcFourcc::from_bytes(*b"WXXX") {
        return id3_handle_link_frame(buf, meta, &mut updated);
    }

    if tag == VlcFourcc::from_bytes(*b"TXXX") {
        if let Some(key) = id3_text_convert(buf) {
            let term_size = Id3Encoding::from_u8(buf[0])
                .map(Id3Encoding::terminator_size)
                .unwrap_or(1);
            let value_offset = match id3_text_length(&buf[1..], buf[0]) {
                Some(key_len) => 1 + key_len + term_size,
                None => buf.len(),
            };
            if value_offset < buf.len()
                && key
                    .get(..11)
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case("REPLAYGAIN_"))
            {
                if let Some(val) = id3_text_conv(&buf[value_offset..], buf[0]) {
                    meta.set(key, val);
                    if let Some(flag) = updated.as_deref_mut() {
                        *flag = true;
                    }
                }
            }
            return !meta.fields.is_empty();
        }
        return false;
    }

    if tag.to_bytes()[0] == b'T' {
        for &(known_tag, meta_key) in ID3_TAG_TO_META_KEY {
            if known_tag == tag {
                return id3_handle_text_tag(buf, meta_key, meta, &mut updated);
            }
        }
    }

    false
}

/// Callback matching `ID3TAG_Parse_Handler` in `ts_metadata.c`.
pub fn id3_tag_parse_handler(tag: VlcFourcc, payload: &[u8], meta: &mut VlcMeta) -> VlcResult<()> {
    let _ = id3_handle_tag(payload, tag, meta, None);
    Ok(())
}

/// TS metadata stream processor (`Metadata_stream_processor_context_t` + `ts_stream_processor_t`).
#[derive(Debug, Clone)]
pub struct MetadataStreamProcessor<O: MetadataEsOut = GroupMetaOut> {
    out: O,
    stream: TsStreamMetadata,
    mau_chain: Vec<VlcFrame>,
    sequence_number: u8,
}

impl<O: MetadataEsOut> MetadataStreamProcessor<O> {
    /// Allocates and initializes a new metadata stream processor (`Metadata_stream_processor_New`).
    pub fn new(stream: TsStreamMetadata, out: O) -> Self {
        Self {
            out,
            stream,
            mau_chain: Vec::new(),
            sequence_number: 0,
        }
    }

    /// Returns a shared reference to the attached `es_out` sink.
    pub fn out(&self) -> &O {
        &self.out
    }

    /// Returns a mutable reference to the attached `es_out` sink.
    pub fn out_mut(&mut self) -> &mut O {
        &mut self.out
    }

    /// Returns the currently buffered MAU sequence number.
    pub const fn sequence_number(&self) -> u8 {
        self.sequence_number
    }

    /// Returns the number of pending MAU fragment cells currently queued.
    pub fn pending_fragments(&self) -> usize {
        self.mau_chain.len()
    }

    /// Returns the underlying stream descriptor.
    pub const fn stream(&self) -> &TsStreamMetadata {
        &self.stream
    }

    /// Releases any incomplete MAU fragment chain (`Metadata_stream_processor_Reset`).
    pub fn reset(&mut self) {
        self.mau_chain.clear();
    }

    /// Consumes and drops the processor (`Metadata_stream_processor_Delete`).
    pub fn delete(mut self) {
        self.reset();
    }

    /// Appends one MAU cell of `cell_size` bytes from `block` into the MAU chain
    /// (`Metadata_stream_processor_AggregateMAU`).
    ///
    /// Returns `Ok(Some(remainder))` if `block` contains trailing bytes beyond `cell_size`,
    /// or `Ok(None)` if `block` was consumed in full.
    pub fn aggregate_mau(
        &mut self,
        sequence: u8,
        block: VlcFrame,
        cell_size: usize,
    ) -> VlcResult<Option<VlcFrame>> {
        if block.data.len() < cell_size {
            return Err(VlcError::InvalidArg(format!(
                "MAU cell size ({cell_size}) exceeds block length ({})",
                block.data.len()
            )));
        }

        let corrupt =
            !self.mau_chain.is_empty() && sequence != self.sequence_number.wrapping_add(1);

        let remainder = if block.data.len() > cell_size {
            let mut cell = block.clone();
            cell.data.truncate(cell_size);
            self.mau_chain.push(cell);

            let mut rest = block;
            rest.data = rest.data.split_off(cell_size);
            Some(rest)
        } else {
            self.mau_chain.push(block);
            None
        };

        self.sequence_number = sequence;
        if corrupt {
            self.reset();
        }

        Ok(remainder)
    }

    /// Gathers and flushes the currently queued MAU fragments into a single frame
    /// (`Metadata_stream_processor_OutputMAU`).
    pub fn output_mau(&mut self) -> Option<VlcFrame> {
        if self.mau_chain.is_empty() {
            return None;
        }

        let total_len: usize = self.mau_chain.iter().map(|f| f.data.len()).sum();
        let first = &self.mau_chain[0];
        let mut gathered = VlcFrame {
            data: Vec::with_capacity(total_len),
            pts: first.pts,
            dts: first.dts,
            length: self
                .mau_chain
                .iter()
                .fold(0, |acc, f| acc.saturating_add(f.length)),
            flags: first.flags,
            nb_samples: first.nb_samples,
        };

        for frag in self.mau_chain.drain(..) {
            gathered.data.extend_from_slice(&frag.data);
        }

        Some(gathered)
    }

    /// Parses MAU cells from a PES payload block and returns completed reassembled MAUs
    /// (`Metadata_stream_processor_PushMAU`).
    pub fn push_mau(&mut self, es: &TsEsMetadataInfo, mut block: VlcFrame) -> Vec<VlcFrame> {
        let mut completed = Vec::new();

        while block.data.len() >= MAU_HEADER_SIZE {
            let service_id = block.data[0];
            let sequence = block.data[1];
            let fragment_indication = MauFragmentIndication::from_header_byte(block.data[2]);
            let length = u16::from_be_bytes([block.data[3], block.data[4]]) as usize;

            block.data.drain(..MAU_HEADER_SIZE);

            if block.data.len() < length {
                break;
            }

            if service_id == es.metadata.i_service_id {
                match fragment_indication {
                    MauFragmentIndication::Full => {
                        self.reset();
                        match self.aggregate_mau(sequence, block, length) {
                            Ok(Some(rest)) => block = rest,
                            Ok(None) | Err(_) => break,
                        }
                    }
                    MauFragmentIndication::First => {
                        self.reset();
                        match self.aggregate_mau(sequence, block, length) {
                            Ok(Some(rest)) => block = rest,
                            Ok(None) | Err(_) => break,
                        }
                    }
                    MauFragmentIndication::Middle => {
                        match self.aggregate_mau(sequence, block, length) {
                            Ok(Some(rest)) => block = rest,
                            Ok(None) | Err(_) => break,
                        }
                    }
                    MauFragmentIndication::Last => {
                        let next = self.aggregate_mau(sequence, block, length);
                        if let Some(out) = self.output_mau() {
                            completed.push(out);
                        }
                        match next {
                            Ok(Some(rest)) => block = rest,
                            Ok(None) | Err(_) => break,
                        }
                    }
                }
            } else {
                block.data.drain(..length);
            }
        }

        completed
    }

    /// Processes a TS PES payload block (`Metadata_stream_processor_Push`).
    ///
    /// When `stream_id == 0xbd` (Private Stream 1) and `es.metadata.i_format_identifier == "ID3 "`,
    /// parses the ID3v2 tag in `block.data` and dispatches `ES_OUT_SET_GROUP_META` for
    /// `es.program_number`. Always returns `block`.
    pub fn push(&mut self, stream_id: u8, block: VlcFrame) -> VlcFrame {
        if let Some(es) = self.stream.p_es {
            if stream_id == METADATA_PES_STREAM_ID
                && es.metadata.i_format_identifier == METADATA_IDENTIFIER_ID3
            {
                let mut meta = VlcMeta::new();
                let _ = id3_tag_parse(&block.data, |tag, payload| {
                    id3_tag_parse_handler(tag, payload, &mut meta)
                });
                let _ = self.out.set_group_meta(es.program_number, &meta);
            }
        }

        block
    }
}

impl<O: MetadataEsOut> TsStreamProcessor for MetadataStreamProcessor<O> {
    fn reset(&mut self) {
        MetadataStreamProcessor::reset(self);
    }

    fn push(&mut self, stream_id: u8, block: VlcFrame) -> VlcFrame {
        MetadataStreamProcessor::push(self, stream_id, block)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_syncsafe(size: u32) -> [u8; 4] {
        [
            ((size >> 21) & 0x7F) as u8,
            ((size >> 14) & 0x7F) as u8,
            ((size >> 7) & 0x7F) as u8,
            (size & 0x7F) as u8,
        ]
    }

    fn build_id3v24_tag(frames: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
        let mut body = Vec::new();
        for (tag, payload) in frames {
            body.extend_from_slice(*tag);
            body.extend_from_slice(&encode_syncsafe(payload.len() as u32));
            body.extend_from_slice(&[0x00, 0x00]); // flags
            body.extend_from_slice(payload);
        }
        let mut tag = Vec::with_capacity(10 + body.len());
        tag.extend_from_slice(b"ID3");
        tag.extend_from_slice(&[4, 0, 0]); // ID3v2.4.0, no flags
        tag.extend_from_slice(&encode_syncsafe(body.len() as u32));
        tag.extend_from_slice(&body);
        tag
    }

    #[test]
    fn push_parses_id3_and_dispatches_group_meta() {
        let es = TsEsMetadataInfo {
            program_number: 101,
            metadata: TsMetadataConfig {
                i_service_id: 1,
                i_application_format_identifier: 0,
                i_format_identifier: METADATA_IDENTIFIER_ID3,
            },
        };
        let mut proc = MetadataStreamProcessor::new(TsStreamMetadata::new(es), GroupMetaOut::new());

        let raw_id3 = build_id3v24_tag(&[
            (b"TIT2", b"\x03Live Broadcast"),
            (b"TPE1", b"\x00VideoLAN"),
            (b"TXXX", b"\x03REPLAYGAIN_TRACK_GAIN\x00-6.5 dB"),
        ]);
        let frame = VlcFrame::new(raw_id3.clone());
        let returned = proc.push(METADATA_PES_STREAM_ID, frame);

        assert_eq!(returned.data, raw_id3);
        assert_eq!(proc.out().updates_count, 1);
        let group_meta = proc.out().groups.get(&101).expect("group 101 metadata");
        assert_eq!(group_meta.get("Title"), Some("Live Broadcast"));
        assert_eq!(group_meta.get("Artist"), Some("VideoLAN"));
        assert_eq!(group_meta.get("REPLAYGAIN_TRACK_GAIN"), Some("-6.5 dB"));
    }

    #[test]
    fn push_ignores_non_private_stream_or_non_id3_format() {
        let es = TsEsMetadataInfo {
            program_number: 7,
            metadata: TsMetadataConfig {
                i_service_id: 0,
                i_application_format_identifier: 0,
                i_format_identifier: METADATA_IDENTIFIER_ID3,
            },
        };
        let mut proc = MetadataStreamProcessor::new(TsStreamMetadata::new(es), GroupMetaOut::new());
        let raw_id3 = build_id3v24_tag(&[(b"TIT2", b"\x03Ignored")]);

        let _ = proc.push(0xe0, VlcFrame::new(raw_id3.clone()));
        assert_eq!(proc.out().updates_count, 0);

        let non_id3_es = TsEsMetadataInfo {
            program_number: 7,
            metadata: TsMetadataConfig {
                i_service_id: 0,
                i_application_format_identifier: 0,
                i_format_identifier: VlcFourcc::from_bytes(*b"KLVA"),
            },
        };
        let mut proc2 =
            MetadataStreamProcessor::new(TsStreamMetadata::new(non_id3_es), GroupMetaOut::new());
        let _ = proc2.push(METADATA_PES_STREAM_ID, VlcFrame::new(raw_id3));
        assert_eq!(proc2.out().updates_count, 0);
    }

    #[test]
    fn push_mau_reassembles_fragments_and_filters_service_id() {
        let es = TsEsMetadataInfo {
            program_number: 1,
            metadata: TsMetadataConfig {
                i_service_id: 0x05,
                i_application_format_identifier: 0,
                i_format_identifier: METADATA_IDENTIFIER_ID3,
            },
        };
        let mut proc = MetadataStreamProcessor::new(TsStreamMetadata::new(es), GroupMetaOut::new());

        let mut payload = Vec::new();
        // Other service_id (0x09), skipped
        payload.extend_from_slice(&[0x09, 0x00, 0x80, 0x00, 0x02, 0xAA, 0xBB]);
        // First fragment (0x02 << 6 = 0x80), seq = 0xFE, len = 3 ("HEL")
        payload.extend_from_slice(&[0x05, 0xFE, 0x80, 0x00, 0x03]);
        payload.extend_from_slice(b"HEL");
        // Middle fragment (0x00), seq = 0xFF, len = 2 ("LO")
        payload.extend_from_slice(&[0x05, 0xFF, 0x00, 0x00, 0x02]);
        payload.extend_from_slice(b"LO");
        // Last fragment (0x01 << 6 = 0x40), seq = 0x00 (wraps 0xFF + 1), len = 1 ("!")
        payload.extend_from_slice(&[0x05, 0x00, 0x40, 0x00, 0x01]);
        payload.extend_from_slice(b"!");

        let mut frame = VlcFrame::new(payload);
        frame.pts = vlc_tick_from_ms(250);
        let completed = proc.push_mau(&es, frame);

        assert_eq!(completed.len(), 1);
        assert_eq!(completed[0].data, b"HELLO!");
        assert_eq!(completed[0].pts, vlc_tick_from_ms(250));
        assert_eq!(proc.pending_fragments(), 0);
    }

    #[test]
    fn aggregate_mau_resets_on_sequence_discontinuity() {
        let es = TsEsMetadataInfo {
            program_number: 2,
            metadata: TsMetadataConfig {
                i_service_id: 0x01,
                i_application_format_identifier: 0,
                i_format_identifier: METADATA_IDENTIFIER_ID3,
            },
        };
        let mut proc = MetadataStreamProcessor::new(TsStreamMetadata::new(es), GroupMetaOut::new());

        let mut payload = Vec::new();
        // First fragment, seq = 10
        payload.extend_from_slice(&[0x01, 10, 0x80, 0x00, 0x02, b'A', b'B']);
        // Last fragment with skipped sequence (12 instead of 11) -> triggers Reset
        payload.extend_from_slice(&[0x01, 12, 0x40, 0x00, 0x02, b'C', b'D']);

        let completed = proc.push_mau(&es, VlcFrame::new(payload));
        assert!(completed.is_empty());
        assert_eq!(proc.pending_fragments(), 0);
        assert_eq!(proc.sequence_number(), 12);
    }
}
