//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/sections.h`
//! (Transport Stream PSI sections assembler and processor chain).
//!
//! Upstream provenance:
//! - File: `modules/demux/mpeg/sections.h` (paired with `modules/demux/mpeg/sections.c`)
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides a 100% self-contained, safe pure-Rust implementation of
//! the MPEG-TS PSI section processor chain and section reassembler declared in
//! `sections.h`, without relying on external `libdvbpsi` FFI bindings.

use std::fmt;
use std::ops::Range;

use crate::prelude::*;

/// Standard MPEG Transport Stream packet size in bytes.
pub const TS_PACKET_SIZE: usize = 188;

/// MPEG Transport Stream sync byte (`0x47`).
pub const TS_SYNC_BYTE: u8 = 0x47;

/// Maximum total size of an MPEG-2 / DVB PSI or private section (3-byte header + 4093-byte payload).
pub const TS_PSI_MAX_SECTION_SIZE: usize = 4096;

/// Stuffing byte value used between/after PSI sections inside a TS packet payload.
pub const TS_PSI_STUFFING_BYTE: u8 = 0xFF;

/// MPEG-2 PSI CRC-32 polynomial (`x^32 + x^26 + ... + x + 1`, MSB-first).
const MPEG2_CRC32_POLY: u32 = 0x04C1_1DB7;

/// Computes the standard MPEG-2 PSI CRC-32 over `data` (MSB-first, initial `0xFFFF_FFFF`,
/// no final XOR). For a valid long-syntax PSI section including its trailing 4-byte CRC,
/// `mpeg2_crc32(raw_section)` returns `0`.
pub fn mpeg2_crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc ^= (byte as u32) << 24;
        for _ in 0..8 {
            if (crc & 0x8000_0000) != 0 {
                crc = (crc << 1) ^ MPEG2_CRC32_POLY;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// Appends the 4-byte big-endian MPEG-2 PSI CRC-32 to `section_without_crc`.
pub fn append_mpeg2_crc32(section_without_crc: &mut Vec<u8>) {
    let crc = mpeg2_crc32(section_without_crc);
    section_without_crc.extend_from_slice(&crc.to_be_bytes());
}

/// Callback function pointer type mirroring C `ts_section_processor_callback_t`.
///
/// Arguments correspond to `(demux, raw_section, payload)`:
/// - `demux`: mutable reference to the demuxer state (`demux_t *`)
/// - `raw_section`: complete raw section bytes (header + payload + CRC32 if `syntax_indicator`)
/// - `payload`: section payload bytes (after the 3-byte or 8-byte header, excluding CRC32)
pub type TsSectionProcessorCallbackFn<D = ()> = fn(&mut D, &[u8], &[u8]);

/// Upstream C type alias for [`TsSectionProcessorCallbackFn`].
#[allow(non_camel_case_types)]
pub type ts_section_processor_callback_t<D = ()> = TsSectionProcessorCallbackFn<D>;

/// Upstream C type alias for [`TsSectionsProcessorChain`].
#[allow(non_camel_case_types)]
pub type ts_sections_processor_t<D = ()> = TsSectionsProcessorChain<D>;

/// A parsed, validated MPEG-2 / DVB PSI section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsPsiSection {
    /// Table identifier (`table_id`, byte 0).
    pub table_id: u8,
    /// Section syntax indicator (`section_syntax_indicator`, bit 7 of byte 1).
    pub syntax_indicator: bool,
    /// Private indicator (bit 6 of byte 1).
    pub private_indicator: bool,
    /// 12-bit `section_length` field (bytes following the 3-byte common header).
    pub section_length: u16,
    /// Table ID extension (`table_id_extension` when `syntax_indicator` is set, else `0`).
    pub extension_id: u16,
    /// 5-bit version number (when `syntax_indicator` is set, else `0`).
    pub version_number: u8,
    /// `current_next_indicator` (when `syntax_indicator` is set, else `false`).
    pub current_next: bool,
    /// `section_number` (when `syntax_indicator` is set, else `0`).
    pub section_number: u8,
    /// `last_section_number` (when `syntax_indicator` is set, else `0`).
    pub last_section_number: u8,
    /// Complete raw section bytes (`3 + section_length`).
    pub raw: Vec<u8>,
    payload_range: Range<usize>,
}

impl TsPsiSection {
    /// Parses and validates a complete raw PSI section buffer.
    ///
    /// Returns `None` if the length is inconsistent or if `syntax_indicator` is true
    /// and the MPEG-2 CRC-32 check fails.
    pub fn parse(raw: Vec<u8>) -> Option<Self> {
        if raw.len() < 3 || raw.len() > TS_PSI_MAX_SECTION_SIZE {
            return None;
        }
        let table_id = raw[0];
        let syntax_indicator = (raw[1] & 0x80) != 0;
        let private_indicator = (raw[1] & 0x40) != 0;
        let section_length = (((raw[1] & 0x0F) as u16) << 8) | (raw[2] as u16);
        let expected_len = 3usize + section_length as usize;
        if raw.len() != expected_len {
            return None;
        }

        if syntax_indicator {
            // 5 bytes extended header (bytes 3..8) + 4 bytes trailing CRC-32.
            if section_length < 9 {
                return None;
            }
            if mpeg2_crc32(&raw) != 0 {
                return None;
            }
            let extension_id = u16::from_be_bytes([raw[3], raw[4]]);
            let version_number = (raw[5] >> 1) & 0x1F;
            let current_next = (raw[5] & 0x01) != 0;
            let section_number = raw[6];
            let last_section_number = raw[7];
            let payload_range = 8..(raw.len() - 4);
            Some(Self {
                table_id,
                syntax_indicator,
                private_indicator,
                section_length,
                extension_id,
                version_number,
                current_next,
                section_number,
                last_section_number,
                raw,
                payload_range,
            })
        } else {
            let payload_range = 3..raw.len();
            Some(Self {
                table_id,
                syntax_indicator,
                private_indicator,
                section_length,
                extension_id: 0,
                version_number: 0,
                current_next: false,
                section_number: 0,
                last_section_number: 0,
                raw,
                payload_range,
            })
        }
    }

    /// Returns the complete raw section bytes (including header and CRC-32 if present).
    pub fn raw_bytes(&self) -> &[u8] {
        &self.raw
    }

    /// Returns the section payload slice (between header and optional CRC-32).
    pub fn payload(&self) -> &[u8] {
        &self.raw[self.payload_range.clone()]
    }
}

/// Stateful MPEG-TS PSI section reassembler operating on 188-byte TS packets.
#[derive(Debug, Clone, Default)]
pub struct PsiSectionAssembler {
    buffer: Vec<u8>,
    expected_len: Option<usize>,
    last_cc: Option<u8>,
}

impl PsiSectionAssembler {
    /// Creates a new empty PSI section assembler.
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets all section assembly state, including continuity tracking.
    pub fn reset(&mut self) {
        self.buffer.clear();
        self.expected_len = None;
        self.last_cc = None;
    }

    /// Discards any in-progress partial section while preserving continuity tracking.
    pub fn reset_partial(&mut self) {
        self.buffer.clear();
        self.expected_len = None;
    }

    /// Returns `true` if a partial section is currently being assembled across packets.
    pub fn has_partial(&self) -> bool {
        !self.buffer.is_empty()
    }

    /// Pushes a single 188-byte MPEG-TS packet and returns any completed, validated PSI sections.
    pub fn push_packet(&mut self, packet: &[u8]) -> VlcResult<Vec<TsPsiSection>> {
        if packet.len() != TS_PACKET_SIZE {
            return Err(VlcError::InvalidArg(format!(
                "expected {TS_PACKET_SIZE}-byte TS packet, got {} bytes",
                packet.len()
            )));
        }
        if packet[0] != TS_SYNC_BYTE {
            return Err(VlcError::InvalidArg(format!(
                "invalid TS sync byte 0x{:02x} (expected 0x{TS_SYNC_BYTE:02x})",
                packet[0]
            )));
        }

        let tei = (packet[1] & 0x80) != 0;
        let pusi = (packet[1] & 0x40) != 0;
        let scrambling = (packet[3] >> 6) & 0x03;
        let afc = (packet[3] >> 4) & 0x03;
        let cc = packet[3] & 0x0F;

        if tei || scrambling != 0 {
            self.reset_partial();
            return Ok(Vec::new());
        }

        // Adaptation field control: 0 = reserved, 2 = adaptation-only (no payload).
        if afc == 0 || afc == 2 {
            if afc == 2 && packet[4] >= 1 && (packet[5] & 0x80) != 0 {
                self.reset_partial();
            }
            return Ok(Vec::new());
        }

        let mut discontinuity_flag = false;
        let payload_offset = if afc == 1 {
            4usize
        } else {
            // afc == 3: adaptation field followed by payload.
            let af_len = packet[4] as usize;
            let offset = 5usize.saturating_add(af_len);
            if offset > TS_PACKET_SIZE {
                self.reset_partial();
                return Ok(Vec::new());
            }
            if af_len >= 1 && (packet[5] & 0x80) != 0 {
                discontinuity_flag = true;
            }
            offset
        };

        if payload_offset == TS_PACKET_SIZE {
            if discontinuity_flag {
                self.reset_partial();
            }
            return Ok(Vec::new());
        }

        if discontinuity_flag {
            self.reset_partial();
        } else if let Some(prev_cc) = self.last_cc {
            if cc == prev_cc {
                // Duplicate TS packet with same continuity counter: ignore.
                return Ok(Vec::new());
            }
            if cc != ((prev_cc + 1) & 0x0F) {
                self.reset_partial();
            }
        }
        self.last_cc = Some(cc);

        let payload = &packet[payload_offset..TS_PACKET_SIZE];
        let mut completed = Vec::new();

        if !pusi {
            if !self.buffer.is_empty() {
                let _ = self.feed_section_bytes(payload, &mut completed);
            }
            return Ok(completed);
        }

        // PUSI == 1: first byte of payload is pointer_field.
        let pointer_field = payload[0] as usize;
        let after_ptr = &payload[1..];
        if pointer_field > after_ptr.len() {
            self.reset_partial();
            return Ok(completed);
        }

        let (tail, mut rest) = after_ptr.split_at(pointer_field);
        if pointer_field > 0 {
            if !self.buffer.is_empty() {
                let _ = self.feed_section_bytes(tail, &mut completed);
                if !self.buffer.is_empty() {
                    // Tail was shorter than expected; discard truncated section.
                    self.reset_partial();
                }
            }
        } else {
            self.reset_partial();
        }

        while !rest.is_empty() {
            if self.buffer.is_empty() && rest[0] == TS_PSI_STUFFING_BYTE {
                break;
            }
            let consumed = self.feed_section_bytes(rest, &mut completed);
            if consumed == 0 {
                break;
            }
            rest = &rest[consumed..];
        }

        Ok(completed)
    }

    fn feed_section_bytes(&mut self, input: &[u8], out: &mut Vec<TsPsiSection>) -> usize {
        let mut consumed = 0usize;

        if self.expected_len.is_none() {
            let need_hdr = 3usize.saturating_sub(self.buffer.len());
            let take_hdr = input.len().min(need_hdr);
            self.buffer.extend_from_slice(&input[..take_hdr]);
            consumed += take_hdr;
            if self.buffer.len() < 3 {
                return consumed;
            }

            let syntax_indicator = (self.buffer[1] & 0x80) != 0;
            let section_length = (((self.buffer[1] & 0x0F) as usize) << 8) | (self.buffer[2] as usize);
            let total_len = 3usize + section_length;

            if total_len > TS_PSI_MAX_SECTION_SIZE || (syntax_indicator && section_length < 9) {
                self.reset_partial();
                return input.len();
            }
            self.expected_len = Some(total_len);
        }

        if let Some(total_len) = self.expected_len {
            let rem = &input[consumed..];
            let need_body = total_len.saturating_sub(self.buffer.len());
            let take_body = rem.len().min(need_body);
            self.buffer.extend_from_slice(&rem[..take_body]);
            consumed += take_body;

            if self.buffer.len() == total_len {
                let raw = std::mem::take(&mut self.buffer);
                self.expected_len = None;
                if let Some(section) = TsPsiSection::parse(raw) {
                    out.push(section);
                }
            }
        }

        consumed
    }
}

enum CallbackKind<D> {
    FnPtr(TsSectionProcessorCallbackFn<D>),
    Closure {
        id: Option<u64>,
        func: Box<dyn FnMut(&mut D, &[u8], &[u8])>,
    },
}

impl<D> CallbackKind<D> {
    fn matches_fn(&self, func: TsSectionProcessorCallbackFn<D>) -> bool {
        match self {
            Self::FnPtr(existing) => (*existing as usize) == (func as usize),
            Self::Closure { .. } => false,
        }
    }

    fn matches_id(&self, id: u64) -> bool {
        match self {
            Self::Closure { id: Some(existing), .. } => *existing == id,
            _ => false,
        }
    }

    fn invoke(&mut self, demux: &mut D, raw: &[u8], payload: &[u8]) {
        match self {
            Self::FnPtr(f) => f(demux, raw, payload),
            Self::Closure { func, .. } => func(demux, raw, payload),
        }
    }
}

/// A single registered PSI section processor entry in a [`TsSectionsProcessorChain`].
pub struct TsSectionProcessorNode<D = ()> {
    /// Optional MPEG stream type tag (`i_stream_type`).
    pub stream_type: u8,
    /// Target `table_id` filter (`0` matches any `table_id`).
    pub table_id: u8,
    /// Target `table_id_extension` filter (`0` matches any `extension_id`).
    pub extension_id: u16,
    assembler: PsiSectionAssembler,
    callback: CallbackKind<D>,
}

impl<D> fmt::Debug for TsSectionProcessorNode<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let cb_desc = match &self.callback {
            CallbackKind::FnPtr(ptr) => format!("FnPtr(0x{:x})", *ptr as usize),
            CallbackKind::Closure { id, .. } => format!("Closure(id={id:?})"),
        };
        f.debug_struct("TsSectionProcessorNode")
            .field("stream_type", &self.stream_type)
            .field("table_id", &self.table_id)
            .field("extension_id", &self.extension_id)
            .field("assembler", &self.assembler)
            .field("callback", &cb_desc)
            .finish()
    }
}

/// Chain of MPEG-TS PSI section processors (`ts_sections_processor_t`).
///
/// Mirrors the linked-list chain API from `modules/demux/mpeg/sections.h`:
/// - `add` / [`ts_sections_processor_add`]
/// - `clear` / [`ts_sections_processor_chain_delete`]
/// - `reset` / [`ts_sections_processor_reset`]
/// - `push` / [`ts_sections_processor_push`]
pub struct TsSectionsProcessorChain<D = ()> {
    nodes: Vec<TsSectionProcessorNode<D>>,
}

impl<D> Default for TsSectionsProcessorChain<D> {
    fn default() -> Self {
        Self { nodes: Vec::new() }
    }
}

impl<D> fmt::Debug for TsSectionsProcessorChain<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TsSectionsProcessorChain")
            .field("nodes", &self.nodes)
            .finish()
    }
}

impl<D> TsSectionsProcessorChain<D> {
    /// Creates an empty sections processor chain.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of registered processor entries in the chain.
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Returns `true` if the chain contains no processors.
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Returns a slice of the processor nodes in chain order.
    pub fn nodes(&self) -> &[TsSectionProcessorNode<D>] {
        &self.nodes
    }

    /// Adds a function-pointer section processor to the head of the chain, skipping duplicates
    /// with identical `(table_id, extension_id, callback)`.
    ///
    /// Returns `true` if a new processor was added, or `false` if a duplicate already existed.
    pub fn add(
        &mut self,
        table_id: u8,
        extension_id: u16,
        callback: TsSectionProcessorCallbackFn<D>,
    ) -> bool {
        let duplicate = self.nodes.iter().any(|node| {
            node.extension_id == extension_id
                && node.table_id == table_id
                && node.callback.matches_fn(callback)
        });
        if duplicate {
            return false;
        }
        self.nodes.insert(
            0,
            TsSectionProcessorNode {
                stream_type: 0,
                table_id,
                extension_id,
                assembler: PsiSectionAssembler::new(),
                callback: CallbackKind::FnPtr(callback),
            },
        );
        true
    }

    /// Adds a stateful closure-based section processor to the head of the chain.
    ///
    /// If `callback_id` is `Some(id)`, duplicate entries matching `(table_id, extension_id, id)`
    /// are ignored and `false` is returned.
    pub fn add_with<F>(
        &mut self,
        table_id: u8,
        extension_id: u16,
        callback_id: Option<u64>,
        callback: F,
    ) -> bool
    where
        F: FnMut(&mut D, &[u8], &[u8]) + 'static,
    {
        if let Some(id) = callback_id {
            let duplicate = self.nodes.iter().any(|node| {
                node.extension_id == extension_id
                    && node.table_id == table_id
                    && node.callback.matches_id(id)
            });
            if duplicate {
                return false;
            }
        }
        self.nodes.insert(
            0,
            TsSectionProcessorNode {
                stream_type: 0,
                table_id,
                extension_id,
                assembler: PsiSectionAssembler::new(),
                callback: CallbackKind::Closure {
                    id: callback_id,
                    func: Box::new(callback),
                },
            },
        );
        true
    }

    /// Deletes all processors from the chain (`ts_sections_processor_ChainDelete`).
    pub fn clear(&mut self) {
        self.nodes.clear();
    }

    /// Resets the PSI section assembler state of every processor in the chain
    /// (`ts_sections_processor_Reset`).
    pub fn reset(&mut self) {
        for node in &mut self.nodes {
            node.assembler.reset();
        }
    }

    /// Pushes a 188-byte TS packet through every processor in the chain and invokes matching
    /// callbacks for all assembled valid PSI sections (`ts_sections_processor_Push`).
    ///
    /// Returns the total number of callback invocations triggered by this packet.
    pub fn push(&mut self, demux: &mut D, packet: &[u8]) -> VlcResult<usize> {
        let mut dispatched = 0usize;
        for node in &mut self.nodes {
            let sections = node.assembler.push_packet(packet)?;
            for sec in &sections {
                if node.table_id != 0 && sec.table_id != node.table_id {
                    continue;
                }
                if node.extension_id != 0 && sec.extension_id != node.extension_id {
                    continue;
                }
                node.callback.invoke(demux, sec.raw_bytes(), sec.payload());
                dispatched += 1;
            }
        }
        Ok(dispatched)
    }
}

impl TsSectionsProcessorChain<()> {
    /// Convenience helper for pushing a TS packet when no demuxer context (`D = ()`) is needed.
    pub fn push_stateless(&mut self, packet: &[u8]) -> VlcResult<usize> {
        let mut unit = ();
        self.push(&mut unit, packet)
    }
}

/// Free-function mirror of C `ts_sections_processor_Add`.
pub fn ts_sections_processor_add<D>(
    chain: &mut TsSectionsProcessorChain<D>,
    table_id: u8,
    extension_id: u16,
    callback: TsSectionProcessorCallbackFn<D>,
) -> bool {
    chain.add(table_id, extension_id, callback)
}

/// Free-function mirror of C `ts_sections_processor_Add` supporting captured callback state.
pub fn ts_sections_processor_add_with<D, F>(
    chain: &mut TsSectionsProcessorChain<D>,
    table_id: u8,
    extension_id: u16,
    callback_id: Option<u64>,
    callback: F,
) -> bool
where
    F: FnMut(&mut D, &[u8], &[u8]) + 'static,
{
    chain.add_with(table_id, extension_id, callback_id, callback)
}

/// Free-function mirror of C `ts_sections_processor_ChainDelete`.
pub fn ts_sections_processor_chain_delete<D>(chain: &mut TsSectionsProcessorChain<D>) {
    chain.clear();
}

/// Free-function mirror of C `ts_sections_processor_Reset`.
pub fn ts_sections_processor_reset<D>(chain: &mut TsSectionsProcessorChain<D>) {
    chain.reset();
}

/// Free-function mirror of C `ts_sections_processor_Push`.
pub fn ts_sections_processor_push<D>(
    chain: &mut TsSectionsProcessorChain<D>,
    demux: &mut D,
    packet: &[u8],
) -> VlcResult<usize> {
    chain.push(demux, packet)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_long_psi_section(
        table_id: u8,
        extension_id: u16,
        version: u8,
        section_number: u8,
        last_section_number: u8,
        payload: &[u8],
    ) -> Vec<u8> {
        let section_length = (5 + payload.len() + 4) as u16;
        let mut sec = Vec::with_capacity(3 + section_length as usize);
        sec.push(table_id);
        sec.push(0xB0 | ((section_length >> 8) as u8 & 0x0F));
        sec.push((section_length & 0xFF) as u8);
        sec.extend_from_slice(&extension_id.to_be_bytes());
        sec.push(0xC1 | ((version & 0x1F) << 1));
        sec.push(section_number);
        sec.push(last_section_number);
        sec.extend_from_slice(payload);
        append_mpeg2_crc32(&mut sec);
        sec
    }

    fn make_ts_packet(pid: u16, pusi: bool, cc: u8, payload: &[u8]) -> [u8; TS_PACKET_SIZE] {
        let mut pkt = [TS_PSI_STUFFING_BYTE; TS_PACKET_SIZE];
        pkt[0] = TS_SYNC_BYTE;
        pkt[1] = (if pusi { 0x40 } else { 0x00 }) | ((pid >> 8) as u8 & 0x1F);
        pkt[2] = (pid & 0xFF) as u8;
        pkt[3] = 0x10 | (cc & 0x0F);
        let copy_len = payload.len().min(TS_PACKET_SIZE - 4);
        pkt[4..4 + copy_len].copy_from_slice(&payload[..copy_len]);
        pkt
    }

    #[derive(Default)]
    struct TestDemux {
        calls: Vec<(Vec<u8>, Vec<u8>)>,
    }

    fn on_section(demux: &mut TestDemux, raw: &[u8], payload: &[u8]) {
        demux.calls.push((raw.to_vec(), payload.to_vec()));
    }

    #[test]
    fn add_deduplicates_and_delete_clears() {
        let mut chain: ts_sections_processor_t<TestDemux> = TsSectionsProcessorChain::new();
        assert!(ts_sections_processor_add(&mut chain, 0x02, 0x0001, on_section));
        assert!(!ts_sections_processor_add(&mut chain, 0x02, 0x0001, on_section));
        assert!(ts_sections_processor_add(&mut chain, 0x02, 0x0002, on_section));
        assert_eq!(chain.len(), 2);

        ts_sections_processor_chain_delete(&mut chain);
        assert!(chain.is_empty());
    }

    #[test]
    fn single_packet_pat_filters_table_and_extension() {
        let mut chain = TsSectionsProcessorChain::new();
        assert!(ts_sections_processor_add(&mut chain, 0x00, 0x0001, on_section));
        assert!(ts_sections_processor_add(&mut chain, 0x42, 0x0001, on_section));

        let pat_payload = [0x00, 0x01, 0xE1, 0x00];
        let pat_section = build_long_psi_section(0x00, 0x0001, 1, 0, 0, &pat_payload);
        assert_eq!(mpeg2_crc32(&pat_section), 0);

        let mut ts_payload = vec![0x00]; // pointer_field = 0
        ts_payload.extend_from_slice(&pat_section);
        let pkt = make_ts_packet(0x0000, true, 0, &ts_payload);

        let mut demux = TestDemux::default();
        let dispatched = ts_sections_processor_push(&mut chain, &mut demux, &pkt).unwrap();
        assert_eq!(dispatched, 1);
        assert_eq!(demux.calls.len(), 1);
        assert_eq!(demux.calls[0].0, pat_section);
        assert_eq!(demux.calls[0].1, pat_payload);
    }

    #[test]
    fn multi_packet_section_reassembly_and_reset() {
        let mut chain = TsSectionsProcessorChain::new();
        // Wildcard table_id=0 and extension_id=0 accepts any valid section.
        assert!(ts_sections_processor_add(&mut chain, 0, 0, on_section));

        let payload: Vec<u8> = (0u8..220).collect();
        let section = build_long_psi_section(0x4E, 0x1234, 3, 0, 0, &payload);
        assert_eq!(section.len(), 3 + 5 + 220 + 4);

        let mut ts_payload1 = vec![0x00]; // pointer_field = 0
        ts_payload1.extend_from_slice(&section[..183]);
        let pkt1 = make_ts_packet(0x0012, true, 4, &ts_payload1);
        let pkt2 = make_ts_packet(0x0012, false, 5, &section[183..]);

        let mut demux = TestDemux::default();
        // Push first packet, then reset before second packet -> should drop partial section.
        assert_eq!(ts_sections_processor_push(&mut chain, &mut demux, &pkt1).unwrap(), 0);
        ts_sections_processor_reset(&mut chain);
        assert_eq!(ts_sections_processor_push(&mut chain, &mut demux, &pkt2).unwrap(), 0);
        assert!(demux.calls.is_empty());

        // Now push both packets consecutively without reset -> completes section.
        assert_eq!(ts_sections_processor_push(&mut chain, &mut demux, &pkt1).unwrap(), 0);
        assert_eq!(ts_sections_processor_push(&mut chain, &mut demux, &pkt2).unwrap(), 1);
        assert_eq!(demux.calls.len(), 1);
        assert_eq!(demux.calls[0].0, section);
        assert_eq!(demux.calls[0].1, payload);
    }

    #[test]
    fn rejects_corrupted_crc_and_bad_packet() {
        let mut chain = TsSectionsProcessorChain::new();
        assert!(ts_sections_processor_add(&mut chain, 0, 0, on_section));

        let mut section = build_long_psi_section(0x02, 0x0001, 0, 0, 0, &[1, 2, 3, 4]);
        let last = section.len() - 1;
        section[last] ^= 0x01; // Flip one bit in CRC-32

        let mut ts_payload = vec![0x00];
        ts_payload.extend_from_slice(&section);
        let pkt = make_ts_packet(0x0100, true, 0, &ts_payload);

        let mut demux = TestDemux::default();
        assert_eq!(ts_sections_processor_push(&mut chain, &mut demux, &pkt).unwrap(), 0);
        assert!(demux.calls.is_empty());

        let bad_pkt = [0u8; 10];
        assert!(ts_sections_processor_push(&mut chain, &mut demux, &bad_pkt).is_err());
    }
}
