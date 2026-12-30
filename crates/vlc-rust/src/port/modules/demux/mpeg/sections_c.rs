//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/sections.c`
//! (and its companion header `modules/demux/mpeg/sections.h`).
//!
//! Transport Stream PSI sections assembler and processor chain.
//!
//! Upstream provenance:
//! - Source: `modules/demux/mpeg/sections.c` (~149 LOC), VideoLAN / VLC
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Standard MPEG-2 Transport Stream packet size in bytes.
pub const TS_PACKET_SIZE: usize = 188;

/// MPEG-2 Transport Stream sync byte (`0x47`).
pub const TS_SYNC_BYTE: u8 = 0x47;

/// Maximum PSI section buffer size allocated by VLC's raw decoder (`4096` bytes).
pub const TS_PSI_MAX_SECTION_SIZE: usize = 4096;

/// Minimal PSI section header length (`table_id` + 2-byte flags/length).
pub const TS_PSI_HEADER_SIZE: usize = 3;

/// Extended PSI section header length (`section_syntax_indicator == 1`: 5 bytes after length).
pub const TS_PSI_EXT_HEADER_SIZE: usize = 5;

/// MPEG-2 CRC-32 trailer length in bytes.
pub const TS_PSI_CRC32_SIZE: usize = 4;

/// Callback type invoked when a complete PSI section passes table/extension filtering.
///
/// Arguments mirror `ts_section_processor_callback_t`:
/// - `demux`: mutable reference to the demuxer context
/// - `raw_section`: full raw section bytes (including 4-byte CRC-32 when `syntax_indicator` is set)
/// - `payload`: section payload slice (between header and CRC-32/end)
pub type TsSectionCallback = Box<dyn FnMut(&mut TsDemuxContext, &[u8], &[u8]) + Send>;

/// Lightweight safe demuxer context passed to section processor callbacks
/// (stand-in for `demux_t *`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TsDemuxContext {
    /// Optional stream or input identifier.
    pub name: String,
    /// Associated stream metadata.
    pub meta: VlcMeta,
    /// Total sections dispatched through callbacks on this demux context.
    pub sections_dispatched: u64,
}

impl TsDemuxContext {
    /// Creates a new demux context with the given stream name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            meta: VlcMeta::new(),
            sections_dispatched: 0,
        }
    }
}

/// Parsed MPEG-2 PSI section (mirrors `dvbpsi_psi_section_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsiSection {
    /// Raw section bytes (`[0..raw_len]`).
    pub raw: Vec<u8>,
    /// Table identifier (`table_id`).
    pub table_id: u8,
    /// Whether extended syntax + CRC-32 is present (`section_syntax_indicator`).
    pub syntax_indicator: bool,
    /// Private bit (`private_indicator`).
    pub private_indicator: bool,
    /// `section_length` field from the 3-byte PSI header.
    pub section_length: u16,
    /// Table ID extension (`table_id_extension`, 0 when `!syntax_indicator`).
    pub extension: u16,
    /// Version number (5 bits, 0 when `!syntax_indicator`).
    pub version: u8,
    /// Current/next indicator (`true` = current).
    pub current_next: bool,
    /// Section number (`0..=last_number`).
    pub number: u8,
    /// Last section number in the table.
    pub last_number: u8,
    /// Byte offset of payload start within `raw`.
    pub payload_start: usize,
    /// Byte offset of payload end within `raw` (excludes 4-byte CRC-32 if `syntax_indicator`).
    pub payload_end: usize,
}

impl PsiSection {
    /// Returns the raw section length matching VLC's calculation:
    /// `(p_payload_end - p_data) + (b_syntax_indicator ? 4 : 0)`.
    pub fn raw_length(&self) -> usize {
        let base = self.payload_end;
        if self.syntax_indicator {
            base + TS_PSI_CRC32_SIZE
        } else {
            base
        }
    }

    /// Returns the raw section bytes slice.
    pub fn raw_bytes(&self) -> &[u8] {
        let len = self.raw_length().min(self.raw.len());
        &self.raw[..len]
    }

    /// Returns the payload slice (`p_payload_start .. p_payload_end`).
    pub fn payload(&self) -> &[u8] {
        &self.raw[self.payload_start..self.payload_end]
    }

    /// Parses and validates a complete raw PSI section buffer.
    pub fn parse(raw: Vec<u8>) -> VlcResult<Self> {
        if raw.len() < TS_PSI_HEADER_SIZE || raw.len() > TS_PSI_MAX_SECTION_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "invalid PSI section length: {}",
                raw.len()
            )));
        }

        let table_id = raw[0];
        let syntax_indicator = (raw[1] & 0x80) != 0;
        let private_indicator = (raw[1] & 0x40) != 0;
        let section_length = (((raw[1] & 0x0F) as u16) << 8) | (raw[2] as u16);
        let expected_total = TS_PSI_HEADER_SIZE + section_length as usize;

        if expected_total != raw.len() {
            return Err(VlcError::InvalidArg(format!(
                "PSI section length mismatch: expected {expected_total}, got {}",
                raw.len()
            )));
        }

        if syntax_indicator {
            if (section_length as usize) < TS_PSI_EXT_HEADER_SIZE + TS_PSI_CRC32_SIZE {
                return Err(VlcError::InvalidArg(
                    "extended PSI section shorter than minimum header + CRC32".into(),
                ));
            }
            if mpeg2_crc32(&raw) != 0 {
                return Err(VlcError::Generic("PSI section CRC-32 mismatch".into()));
            }

            let extension = u16::from_be_bytes([raw[3], raw[4]]);
            let version = (raw[5] >> 1) & 0x1F;
            let current_next = (raw[5] & 0x01) != 0;
            let number = raw[6];
            let last_number = raw[7];
            let payload_start = TS_PSI_HEADER_SIZE + TS_PSI_EXT_HEADER_SIZE;
            let payload_end = expected_total - TS_PSI_CRC32_SIZE;

            if number > last_number {
                return Err(VlcError::InvalidArg(format!(
                    "PSI section_number ({number}) > last_section_number ({last_number})"
                )));
            }

            Ok(Self {
                raw,
                table_id,
                syntax_indicator,
                private_indicator,
                section_length,
                extension,
                version,
                current_next,
                number,
                last_number,
                payload_start,
                payload_end,
            })
        } else {
            Ok(Self {
                raw,
                table_id,
                syntax_indicator,
                private_indicator,
                section_length,
                extension: 0,
                version: 0,
                current_next: true,
                number: 0,
                last_number: 0,
                payload_start: TS_PSI_HEADER_SIZE,
                payload_end: expected_total,
            })
        }
    }
}

/// Computes MPEG-2 CRC-32 (polynomial `0x04C11DB7`, MSB-first, init `0xFFFFFFFF`, no final XOR).
pub fn mpeg2_crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= (byte as u32) << 24;
        for _ in 0..8 {
            if (crc & 0x8000_0000) != 0 {
                crc = (crc << 1) ^ 0x04C1_1DB7;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// Pure-Rust MPEG-TS raw PSI section reassembler & multi-section gatherer
/// (replaces `dvbpsi_t` + `ts_dvbpsi_AttachRawDecoder` / `ts_dvbpsi_DetachRawDecoder`).
#[derive(Debug, Clone)]
pub struct TsRawPsiDecoder {
    attached: bool,
    last_cc: Option<u8>,
    discontinuity: bool,
    current_buf: Vec<u8>,
    expected_len: Option<usize>,
    last_section_number: Option<u8>,
    gathered_sections: Vec<Option<PsiSection>>,
}

impl Default for TsRawPsiDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl TsRawPsiDecoder {
    /// Creates a new detached decoder.
    pub fn new() -> Self {
        Self {
            attached: false,
            last_cc: None,
            discontinuity: false,
            current_buf: Vec::with_capacity(256),
            expected_len: None,
            last_section_number: None,
            gathered_sections: Vec::new(),
        }
    }

    /// Attaches the raw PSI decoder (mirrors `ts_dvbpsi_AttachRawDecoder`).
    pub fn attach(&mut self) -> bool {
        if self.attached {
            return false;
        }
        self.attached = true;
        true
    }

    /// Detaches the raw PSI decoder and drops buffered sections (mirrors `ts_dvbpsi_DetachRawDecoder`).
    pub fn detach(&mut self) {
        self.reset(true);
        self.attached = false;
    }

    /// Returns whether the raw decoder is currently attached.
    pub fn is_attached(&self) -> bool {
        self.attached
    }

    /// Resets in-flight PSI reassembly and optionally clears gathered sections
    /// (mirrors `dvbpsi_decoder_reset(p_decoder, b_force)`).
    pub fn reset(&mut self, force: bool) {
        self.current_buf.clear();
        self.expected_len = None;
        if force {
            self.last_cc = None;
            self.discontinuity = false;
            self.last_section_number = None;
            self.gathered_sections.clear();
        }
    }

    /// Pushes a 188-byte MPEG-TS packet into the PSI assembler
    /// (mirrors `dvbpsi_packet_push`) and returns any newly completed table of sections.
    pub fn push_packet(&mut self, pkt: &[u8]) -> VlcResult<Vec<Vec<PsiSection>>> {
        if !self.attached {
            return Err(VlcError::NoObj);
        }
        if pkt.len() != TS_PACKET_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "TS packet must be {TS_PACKET_SIZE} bytes, got {}",
                pkt.len()
            )));
        }
        if pkt[0] != TS_SYNC_BYTE {
            return Err(VlcError::InvalidArg(format!(
                "invalid TS sync byte: 0x{:02x}",
                pkt[0]
            )));
        }

        // Transport Error Indicator
        if (pkt[1] & 0x80) != 0 {
            self.reset(true);
            return Err(VlcError::Io("TS packet transport error indicator set".into()));
        }

        let pusi = (pkt[1] & 0x40) != 0;
        let afc = (pkt[3] >> 4) & 0x03;
        let cc = pkt[3] & 0x0F;

        // Adaptation field control: 0 = reserved, 2 = adaptation field only (no payload)
        if afc == 0 || afc == 2 {
            return Ok(Vec::new());
        }

        if let Some(prev_cc) = self.last_cc {
            if cc == prev_cc {
                // Duplicate TS packet
                return Ok(Vec::new());
            }
            if cc != ((prev_cc + 1) & 0x0F) {
                self.current_buf.clear();
                self.expected_len = None;
                self.discontinuity = true;
            }
        }
        self.last_cc = Some(cc);

        let mut payload_offset = 4usize;
        if afc == 3 {
            let af_len = pkt[4] as usize;
            payload_offset = 5 + af_len;
            if payload_offset >= TS_PACKET_SIZE {
                return Ok(Vec::new());
            }
        }

        let mut completed_tables = Vec::new();

        if pusi {
            let pointer_field = pkt[payload_offset] as usize;
            let after_pointer = payload_offset + 1;
            let new_sec_start = after_pointer + pointer_field;
            if new_sec_start > TS_PACKET_SIZE {
                self.current_buf.clear();
                self.expected_len = None;
                return Err(VlcError::InvalidArg(
                    "PSI pointer_field extends past TS packet end".into(),
                ));
            }

            // Finish any pre-pointer continuation bytes if no discontinuity wiped the active section
            if pointer_field > 0 && !self.current_buf.is_empty() {
                let tail = &pkt[after_pointer..new_sec_start];
                self.feed_bytes(tail, &mut completed_tables);
                // Any leftover partial state before a PUSI start is invalid once pointer_field ends
                self.current_buf.clear();
                self.expected_len = None;
            } else if !self.current_buf.is_empty() {
                self.current_buf.clear();
                self.expected_len = None;
            }

            // Parse one or more sections starting at `new_sec_start`
            let mut pos = new_sec_start;
            while pos < TS_PACKET_SIZE {
                if pkt[pos] == 0xFF && self.current_buf.is_empty() {
                    break;
                }
                let consumed = self.feed_bytes(&pkt[pos..], &mut completed_tables);
                pos += consumed;
                if consumed == 0 {
                    break;
                }
            }
        } else if !self.current_buf.is_empty() {
            self.feed_bytes(&pkt[payload_offset..], &mut completed_tables);
        }

        Ok(completed_tables)
    }

    fn feed_bytes(&mut self, data: &[u8], completed_tables: &mut Vec<Vec<PsiSection>>) -> usize {
        let mut idx = 0usize;
        while idx < data.len() {
            if self.current_buf.is_empty() && data[idx] == 0xFF {
                return data.len();
            }

            if self.expected_len.is_none() {
                let need = TS_PSI_HEADER_SIZE - self.current_buf.len();
                let take = need.min(data.len() - idx);
                self.current_buf.extend_from_slice(&data[idx..idx + take]);
                idx += take;

                if self.current_buf.len() < TS_PSI_HEADER_SIZE {
                    break;
                }

                let section_length =
                    (((self.current_buf[1] & 0x0F) as usize) << 8) | (self.current_buf[2] as usize);
                let total = TS_PSI_HEADER_SIZE + section_length;
                if total > TS_PSI_MAX_SECTION_SIZE {
                    self.current_buf.clear();
                    self.expected_len = None;
                    return data.len();
                }
                self.expected_len = Some(total);
            }

            if let Some(total) = self.expected_len {
                let remaining = total.saturating_sub(self.current_buf.len());
                let take = remaining.min(data.len() - idx);
                self.current_buf.extend_from_slice(&data[idx..idx + take]);
                idx += take;

                if self.current_buf.len() == total {
                    let raw = std::mem::take(&mut self.current_buf);
                    self.expected_len = None;
                    if let Ok(section) = PsiSection::parse(raw)
                        && let Some(table) = self.gather_section(section)
                    {
                        completed_tables.push(table);
                    }
                    // If `feed_bytes` was called from PUSI loop, return after completing one section
                    // so caller can inspect next byte for 0xFF stuffing.
                    return idx;
                }
            }
        }
        idx
    }

    fn gather_section(&mut self, section: PsiSection) -> Option<Vec<PsiSection>> {
        if self.discontinuity {
            self.gathered_sections.clear();
            self.last_section_number = None;
            self.discontinuity = false;
        } else if let Some(prev_last) = self.last_section_number
            && prev_last != section.last_number
        {
            self.gathered_sections.clear();
            self.last_section_number = None;
        }

        let target_count = section.last_number as usize + 1;
        if self.gathered_sections.len() != target_count {
            self.gathered_sections.resize_with(target_count, || None);
        }
        self.last_section_number = Some(section.last_number);

        let slot = section.number as usize;
        if slot < self.gathered_sections.len() {
            self.gathered_sections[slot] = Some(section);
        }

        if self.gathered_sections.iter().all(Option::is_some) {
            let completed: Vec<PsiSection> = self
                .gathered_sections
                .iter_mut()
                .filter_map(Option::take)
                .collect();
            self.gathered_sections.clear();
            self.last_section_number = None;
            Some(completed)
        } else {
            None
        }
    }
}

/// Transport Stream PSI sections processor node (mirrors `struct ts_sections_processor_t`).
pub struct TsSectionsProcessor {
    /// Optional elementary stream type (`i_stream_type`).
    pub stream_type: u8,
    /// Table ID filter (`0` matches any table ID).
    pub table_id: u8,
    /// Extension ID filter (`0` matches any extension ID).
    pub extension_id: u16,
    /// Raw PSI section decoder (`p_dvbpsi`).
    pub decoder: TsRawPsiDecoder,
    /// Optional deduplication key for `pf_callback` matching C's pointer equality check.
    callback_key: Option<u64>,
    /// Callback invoked for matching completed sections.
    callback: TsSectionCallback,
    /// Next processor in the singly-linked chain (`p_next`).
    pub next: Option<Box<TsSectionsProcessor>>,
}

impl TsSectionsProcessor {
    /// Internal callback equivalent to `ts_subdecoder_rawsection_Callback`.
    fn dispatch_sections(&mut self, demux: &mut TsDemuxContext, sections: &[PsiSection]) {
        for sec in sections {
            let raw_length = sec.raw_length();

            if self.table_id != 0 && sec.table_id != self.table_id {
                continue;
            }
            if self.extension_id != 0 && sec.extension != self.extension_id {
                continue;
            }

            let raw = &sec.raw[..raw_length.min(sec.raw.len())];
            let payload = sec.payload();
            demux.sections_dispatched = demux.sections_dispatched.saturating_add(1);
            (self.callback)(demux, raw, payload);
        }
    }
}

/// Adds a new sections processor to the head of `chain`, avoiding duplicates
/// when `callback_key` is provided and matches an existing processor's
/// `(extension_id, table_id, callback_key)` tuple.
///
/// Mirrors `ts_sections_processor_Add` in `modules/demux/mpeg/sections.c`.
pub fn ts_sections_processor_add(
    chain: &mut Option<Box<TsSectionsProcessor>>,
    table_id: u8,
    extension_id: u16,
    callback_key: Option<u64>,
    callback: TsSectionCallback,
) -> bool {
    if let Some(key) = callback_key {
        let mut cursor = chain.as_deref();
        while let Some(proc_node) = cursor {
            if proc_node.extension_id == extension_id
                && proc_node.table_id == table_id
                && proc_node.callback_key == Some(key)
            {
                return false;
            }
            cursor = proc_node.next.as_deref();
        }
    }

    let mut decoder = TsRawPsiDecoder::new();
    if !decoder.attach() {
        return false;
    }

    let old_head = chain.take();
    *chain = Some(Box::new(TsSectionsProcessor {
        stream_type: 0,
        table_id,
        extension_id,
        decoder,
        callback_key,
        callback,
        next: old_head,
    }));
    true
}

/// Detaches decoders and frees every processor in the chain.
///
/// Mirrors `ts_sections_processor_ChainDelete` in `modules/demux/mpeg/sections.c`.
pub fn ts_sections_processor_chain_delete(chain: &mut Option<Box<TsSectionsProcessor>>) {
    let mut current = chain.take();
    while let Some(mut node) = current {
        node.decoder.detach();
        current = node.next.take();
    }
}

/// Resets the PSI decoder state on every processor in the chain.
///
/// Mirrors `ts_sections_processor_Reset` in `modules/demux/mpeg/sections.c`.
pub fn ts_sections_processor_reset(chain: &mut Option<Box<TsSectionsProcessor>>) {
    let mut cursor = chain.as_deref_mut();
    while let Some(node) = cursor {
        node.decoder.reset(true);
        cursor = node.next.as_deref_mut();
    }
}

/// Pushes a 188-byte TS packet through every processor in the chain, dispatching
/// any completed PSI sections matching each processor's `table_id`/`extension_id`.
///
/// Mirrors `ts_sections_processor_Push` in `modules/demux/mpeg/sections.c`
/// (feeding each processor node's decoder in the chain).
pub fn ts_sections_processor_push(
    chain: &mut Option<Box<TsSectionsProcessor>>,
    demux: &mut TsDemuxContext,
    ts_packet: &[u8],
) -> VlcResult<()> {
    let mut cursor = chain.as_deref_mut();
    while let Some(node) = cursor {
        let tables = node.decoder.push_packet(ts_packet)?;
        for sections in tables {
            node.dispatch_sections(demux, &sections);
        }
        cursor = node.next.as_deref_mut();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn build_psi_section(
        table_id: u8,
        syntax_indicator: bool,
        extension: u16,
        number: u8,
        last_number: u8,
        payload: &[u8],
    ) -> Vec<u8> {
        let mut raw = Vec::new();
        raw.push(table_id);
        let section_length = if syntax_indicator {
            TS_PSI_EXT_HEADER_SIZE + payload.len() + TS_PSI_CRC32_SIZE
        } else {
            payload.len()
        };
        let b1 = (if syntax_indicator { 0x80 } else { 0x00 })
            | (((section_length >> 8) as u8) & 0x0F);
        let b2 = (section_length & 0xFF) as u8;
        raw.push(b1);
        raw.push(b2);
        if syntax_indicator {
            raw.extend_from_slice(&extension.to_be_bytes());
            raw.push(0xC1); // version 0, current_next = 1
            raw.push(number);
            raw.push(last_number);
            raw.extend_from_slice(payload);
            let crc = mpeg2_crc32(&raw);
            raw.extend_from_slice(&crc.to_be_bytes());
        } else {
            raw.extend_from_slice(payload);
        }
        raw
    }

    fn packetize_section(pid: u16, cc_start: u8, section: &[u8]) -> Vec<[u8; TS_PACKET_SIZE]> {
        let mut packets = Vec::new();
        let mut offset = 0usize;
        let mut cc = cc_start;
        let mut first = true;

        while offset < section.len() {
            let mut pkt = [0xFFu8; TS_PACKET_SIZE];
            pkt[0] = TS_SYNC_BYTE;
            pkt[1] = (if first { 0x40 } else { 0x00 }) | (((pid >> 8) as u8) & 0x1F);
            pkt[2] = (pid & 0xFF) as u8;
            pkt[3] = 0x10 | (cc & 0x0F);

            let start = if first {
                pkt[4] = 0x00; // pointer_field = 0
                5
            } else {
                4
            };

            let avail = TS_PACKET_SIZE - start;
            let take = avail.min(section.len() - offset);
            pkt[start..start + take].copy_from_slice(&section[offset..offset + take]);

            packets.push(pkt);
            offset += take;
            cc = (cc + 1) & 0x0F;
            first = false;
        }
        packets
    }

    #[test]
    fn single_packet_extended_section_and_filtering() {
        let mut chain = None;
        let mut demux = TsDemuxContext::new("ts-test");
        let captured = Arc::new(Mutex::new(Vec::<(Vec<u8>, Vec<u8>)>::new()));

        let cap_clone = Arc::clone(&captured);
        assert!(ts_sections_processor_add(
            &mut chain,
            0x42,
            0x1234,
            Some(1),
            Box::new(move |_demux, raw, payload| {
                cap_clone
                    .lock()
                    .unwrap()
                    .push((raw.to_vec(), payload.to_vec()));
            }),
        ));

        // Duplicate key + table_id + extension_id must be ignored
        assert!(!ts_sections_processor_add(
            &mut chain,
            0x42,
            0x1234,
            Some(1),
            Box::new(|_, _, _| {}),
        ));

        let payload = b"SDT_PAYLOAD";
        let sec_match = build_psi_section(0x42, true, 0x1234, 0, 0, payload);
        let sec_wrong_ext = build_psi_section(0x42, true, 0x9999, 0, 0, payload);

        for pkt in packetize_section(0x0011, 0, &sec_wrong_ext) {
            ts_sections_processor_push(&mut chain, &mut demux, &pkt).unwrap();
        }
        assert!(captured.lock().unwrap().is_empty());

        for pkt in packetize_section(0x0011, 1, &sec_match) {
            ts_sections_processor_push(&mut chain, &mut demux, &pkt).unwrap();
        }

        let guard = captured.lock().unwrap();
        assert_eq!(guard.len(), 1);
        assert_eq!(guard[0].0, sec_match);
        assert_eq!(guard[0].1, payload);
        assert_eq!(demux.sections_dispatched, 1);

        ts_sections_processor_chain_delete(&mut chain);
        assert!(chain.is_none());
    }

    #[test]
    fn multi_packet_and_multi_section_reassembly() {
        let mut chain = None;
        let mut demux = TsDemuxContext::new("multi-sec");
        let captured = Arc::new(Mutex::new(Vec::<Vec<u8>>::new()));

        let cap_clone = Arc::clone(&captured);
        assert!(ts_sections_processor_add(
            &mut chain,
            0x4E,
            0x0001,
            Some(10),
            Box::new(move |_demux, _raw, payload| {
                cap_clone.lock().unwrap().push(payload.to_vec());
            }),
        ));

        // Large payload spanning two TS packets for section 0 of 2
        let p0 = vec![0xABu8; 220];
        let p1 = vec![0xCDu8; 16];
        let sec0 = build_psi_section(0x4E, true, 0x0001, 0, 1, &p0);
        let sec1 = build_psi_section(0x4E, true, 0x0001, 1, 1, &p1);

        let pkts0 = packetize_section(0x0012, 0, &sec0);
        assert_eq!(pkts0.len(), 2);
        let pkts1 = packetize_section(0x0012, 2, &sec1);

        for pkt in pkts0.iter().chain(pkts1.iter()) {
            ts_sections_processor_push(&mut chain, &mut demux, pkt).unwrap();
        }

        let guard = captured.lock().unwrap();
        assert_eq!(guard.len(), 2);
        assert_eq!(guard[0], p0);
        assert_eq!(guard[1], p1);
    }

    #[test]
    fn short_section_crc_rejection_and_reset() {
        let mut chain = None;
        let mut demux = TsDemuxContext::new("edge");
        let count = Arc::new(Mutex::new(0usize));

        let cnt_clone = Arc::clone(&count);
        assert!(ts_sections_processor_add(
            &mut chain,
            0,
            0,
            None,
            Box::new(move |_demux, raw, payload| {
                assert_eq!(raw.len(), payload.len() + TS_PSI_HEADER_SIZE);
                *cnt_clone.lock().unwrap() += 1;
            }),
        ));

        // Corrupt CRC on extended section -> should not trigger callback
        let mut bad_sec = build_psi_section(0x70, true, 0x0005, 0, 0, b"TEST");
        let last = bad_sec.len() - 1;
        bad_sec[last] ^= 0xFF;
        for pkt in packetize_section(0x0014, 0, &bad_sec) {
            ts_sections_processor_push(&mut chain, &mut demux, &pkt).unwrap();
        }
        assert_eq!(*count.lock().unwrap(), 0);

        // Reset chain and feed a valid short section (syntax_indicator = false)
        ts_sections_processor_reset(&mut chain);
        let short_sec = build_psi_section(0x70, false, 0, 0, 0, b"TDT_UTC");
        for pkt in packetize_section(0x0014, 0, &short_sec) {
            ts_sections_processor_push(&mut chain, &mut demux, &pkt).unwrap();
        }
        assert_eq!(*count.lock().unwrap(), 1);
    }
}
