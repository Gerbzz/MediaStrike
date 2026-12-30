//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_streams_private.h`:
//! Private Transport Stream demuxer structures (`ts_pat_t`, `ts_pmt_t`,
//! `ts_es_t`, `ts_transport_type_t`, `ts_stream_t`, `ts_si_t`, `ts_psip_t`).
//!
//! Upstream provenance:
//! - Source: `modules/demux/mpeg/ts_streams_private.h`
//! - Copyright (C) 2004-2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! This file is 100% self-contained safe Rust using only `std` and
//! `crate::prelude::*`.

use std::collections::VecDeque;

use crate::prelude::*;

/// 90 kHz MPEG-TS timestamp type (`ts_90khz_t`).
pub type Ts90Khz = i64;

/// C-compatible alias for [`Ts90Khz`] (`ts_90khz_t`).
#[allow(non_camel_case_types)]
pub type ts_90khz_t = Ts90Khz;

/// Sentinel indicating an invalid 90 kHz timestamp (`TS_90KHZ_INVALID`).
pub const TS_90KHZ_INVALID: Ts90Khz = -1;

/// Logical PID identifier referencing a `ts_pid_t` slot in the demuxer table.
pub type TsPidId = u16;

/// Unassigned / null MPEG-TS PID value (`0x1FFF`).
pub const TS_PID_UNSET: i32 = 0x1FFF;

/// Maximum number of MPEG-4 ES descriptors carried in an IOD/OD (`ES_DESCRIPTOR_COUNT`).
pub const ES_DESCRIPTOR_COUNT: usize = 255;

/// Number of lookahead/saved header bytes in [`TsStreamGather`].
pub const TS_STREAM_GATHER_SAVED_LEN: usize = 5;

/// Opaque PSI parser context (`ts_psi_context_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsPsiContext {
    pub initialized: bool,
}

/// C-compatible alias for [`TsPsiContext`] (`ts_psi_context_t`).
#[allow(non_camel_case_types)]
pub type ts_psi_context_t = TsPsiContext;

/// Opaque DVB/MPEG Service Information context (`ts_si_context_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsSiContext {
    pub initialized: bool,
}

/// C-compatible alias for [`TsSiContext`] (`ts_si_context_t`).
#[allow(non_camel_case_types)]
pub type ts_si_context_t = TsSiContext;

/// Opaque ATSC PSIP context (`ts_psip_context_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsPsipContext {
    pub initialized: bool,
}

/// C-compatible alias for [`TsPsipContext`] (`ts_psip_context_t`).
#[allow(non_camel_case_types)]
pub type ts_psip_context_t = TsPsipContext;

/// Opaque TS section processor state (`ts_sections_processor_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsSectionsProcessor {
    pub table_id: u8,
    pub active: bool,
}

/// C-compatible alias for [`TsSectionsProcessor`] (`ts_sections_processor_t`).
#[allow(non_camel_case_types)]
pub type ts_sections_processor_t = TsSectionsProcessor;

/// Opaque TS stream processor state (`ts_stream_processor_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TsStreamProcessor {
    pub active: bool,
}

/// C-compatible alias for [`TsStreamProcessor`] (`ts_stream_processor_t`).
#[allow(non_camel_case_types)]
pub type ts_stream_processor_t = TsStreamProcessor;

/// Elementary stream output identifier (`es_out_id_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct EsOutId(pub u64);

/// C-compatible alias for [`EsOutId`] (`es_out_id_t`).
#[allow(non_camel_case_types)]
pub type es_out_id_t = EsOutId;

/// Self-contained elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub bitrate: u32,
    pub extra: Vec<u8>,
    pub language: Option<String>,
    pub description: Option<String>,
}

impl EsFormat {
    /// Initializes an [`EsFormat`] for the given category and codec (`es_format_Init`).
    pub fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            original_fourcc: codec,
            id: -1,
            group: 0,
            priority: 0,
            bitrate: 0,
            extra: Vec::new(),
            language: None,
            description: None,
        }
    }
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::new(EsCategory::Unknown, VlcFourcc::default())
    }
}

/// C-compatible alias for [`EsFormat`] (`es_format_t`).
#[allow(non_camel_case_types)]
pub type es_format_t = EsFormat;

/// MPEG-4 Sync Layer configuration descriptor (`sl_config_descriptor_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SlConfigDescriptor {
    pub i_timestamp_resolution: u32,
    pub i_ocr_resolution: u32,
    pub i_flags: u8,
    pub i_timestamp_length: u8,
    pub i_ocr_length: u8,
    pub i_au_length: u8,
    pub i_instant_bitrate_length: u8,
    pub i_degradation_priority_length: u8,
    pub i_au_seqnum_length: u8,
    pub i_packet_seqnum_length: u8,
    pub i_timescale: u32,
    pub i_accessunit_duration: u16,
    pub i_compositionunit_duration: u16,
    pub i_startdecoding_timestamp: u64,
    pub i_startcomposition_timestamp: u64,
}

/// MPEG-4 decoder configuration descriptor (`decoder_config_descriptor_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DecoderConfigDescriptor {
    pub i_object_type_indication: u8,
    pub i_stream_type: u8,
    pub extra: Vec<u8>,
}

/// MPEG-4 elementary stream descriptor (`es_mpeg4_descriptor_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsMpeg4Descriptor {
    pub b_ok: bool,
    pub i_es_id: u16,
    pub url: Option<String>,
    pub dec_descr: DecoderConfigDescriptor,
    pub sl_descr: SlConfigDescriptor,
}

/// MPEG-4 Object Descriptor (`od_descriptor_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OdDescriptor {
    pub i_id: u16,
    pub url: Option<String>,
    pub es_descr: Vec<EsMpeg4Descriptor>,
}

/// C-compatible alias for [`OdDescriptor`] (`od_descriptor_t`).
#[allow(non_camel_case_types)]
pub type od_descriptor_t = OdDescriptor;

/// Versioned collection of MPEG-4 Object Descriptors (`od_descriptors_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OdDescriptors {
    pub i_version: i32,
    pub objects: Vec<OdDescriptor>,
}

impl OdDescriptors {
    /// Creates an empty descriptor list with `i_version = -1`.
    pub fn new() -> Self {
        Self {
            i_version: -1,
            objects: Vec::new(),
        }
    }
}

impl Default for OdDescriptors {
    fn default() -> Self {
        Self::new()
    }
}

/// C-compatible alias for [`OdDescriptors`] (`od_descriptors_t`).
#[allow(non_camel_case_types)]
pub type od_descriptors_t = OdDescriptors;

/// Program Association Table state (`struct ts_pat_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsPat {
    pub p_ctx: Option<TsPsiContext>,
    pub i_version: i32,
    pub i_ts_id: i32,
    pub b_generated: bool,
    pub programs: Vec<TsPidId>,
}

impl TsPat {
    /// Allocates an initialized PAT structure matching `ts_pat_New`.
    pub fn new() -> Self {
        Self {
            p_ctx: Some(TsPsiContext { initialized: true }),
            i_version: -1,
            i_ts_id: -1,
            b_generated: false,
            programs: Vec::new(),
        }
    }

    /// Registers a PMT PID if not already tracked.
    pub fn add_program(&mut self, pid: TsPidId) {
        if !self.programs.contains(&pid) {
            self.programs.push(pid);
        }
    }

    /// Removes a PMT PID from `programs`, returning `true` if present.
    pub fn remove_program(&mut self, pid: TsPidId) -> bool {
        if let Some(pos) = self.programs.iter().position(|&p| p == pid) {
            self.programs.remove(pos);
            true
        } else {
            false
        }
    }

    /// Returns whether `pid` is tracked in `programs`.
    pub fn has_program(&self, pid: TsPidId) -> bool {
        self.programs.contains(&pid)
    }
}

impl Default for TsPat {
    fn default() -> Self {
        Self::new()
    }
}

/// C-compatible alias for [`TsPat`] (`ts_pat_t`).
#[allow(non_camel_case_types)]
pub type ts_pat_t = TsPat;

/// Non-owning handle identifying a parent [`TsPmt`] (`ts_pmt_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct TsPmtRef {
    pub program_number: i32,
}

impl Default for TsPmtRef {
    fn default() -> Self {
        Self { program_number: -1 }
    }
}

/// Program Clock Reference tracking state inside [`TsPmt`].
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct TsPmtPcr {
    pub i_current: VlcTick,
    /// First valid PCR observed (`!= VLC_TICK_INVALID`).
    pub i_first: VlcTick,
    /// First DTS observed for broken-PCR fallback handling.
    pub i_first_dts: VlcTick,
    pub i_pcroffset: VlcTick,
    /// Ignore PCR field and fall back to DTS.
    pub b_disable: bool,
    pub b_fix_done: bool,
}

impl TsPmtPcr {
    /// Creates an uninitialized PCR tracking state matching `ts_pmt_New`.
    pub const fn new() -> Self {
        Self {
            i_current: VLC_TICK_INVALID,
            i_first: VLC_TICK_INVALID,
            i_first_dts: VLC_TICK_INVALID,
            i_pcroffset: -1,
            b_disable: false,
            b_fix_done: false,
        }
    }

    /// Resets PCR tracking timestamps while keeping configuration flags intact.
    pub fn reset(&mut self) {
        self.i_current = VLC_TICK_INVALID;
        self.i_first = VLC_TICK_INVALID;
        self.i_first_dts = VLC_TICK_INVALID;
        self.i_pcroffset = -1;
        self.b_disable = false;
        self.b_fix_done = false;
    }

    /// Returns `true` if a valid current PCR has been recorded.
    pub const fn has_current(&self) -> bool {
        self.i_current != VLC_TICK_INVALID
    }
}

impl Default for TsPmtPcr {
    fn default() -> Self {
        Self::new()
    }
}

/// Current Event Information Table (EIT) timing window inside [`TsPmt`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct TsPmtEit {
    pub i_event_start: i64,
    pub i_event_length: i64,
}

/// ARIB-specific metadata inside [`TsPmt`].
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct TsPmtArib {
    pub i_logo_id: i32,
    pub i_download_id: i32,
}

impl TsPmtArib {
    /// Creates an unset ARIB metadata block (`i_logo_id = -1`, `i_download_id = -1`).
    pub const fn new() -> Self {
        Self {
            i_logo_id: -1,
            i_download_id: -1,
        }
    }
}

impl Default for TsPmtArib {
    fn default() -> Self {
        Self::new()
    }
}

/// Program Map Table state (`struct ts_pmt_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsPmt {
    pub p_ctx: Option<TsPsiContext>,
    pub i_version: i32,
    pub i_number: i32,
    pub i_pid_pcr: i32,
    pub b_selected: bool,
    /// MPEG-4 Initial Object Descriptor.
    pub iod: Option<OdDescriptor>,
    /// MPEG-4 Object Descriptors list.
    pub od: OdDescriptors,
    pub e_streams: Vec<TsPidId>,
    /// Reference-tracked ATSC PSIP base PID.
    pub p_atsc_si_basepid: Option<TsPidId>,
    /// Reference-tracked DVB SI PID chain starting with SDT.
    pub p_si_sdt_pid: Option<TsPidId>,
    pub pcr: TsPmtPcr,
    pub eit: TsPmtEit,
    pub i_last_dts: VlcTick,
    pub i_last_dts_byte: u64,
    pub b_last_dts_probed: bool,
    pub arib: TsPmtArib,
}

impl TsPmt {
    /// Allocates an initialized PMT structure matching `ts_pmt_New`.
    pub fn new() -> Self {
        Self {
            p_ctx: Some(TsPsiContext { initialized: true }),
            i_version: -1,
            i_number: -1,
            i_pid_pcr: TS_PID_UNSET,
            b_selected: false,
            iod: None,
            od: OdDescriptors::new(),
            e_streams: Vec::new(),
            p_atsc_si_basepid: None,
            p_si_sdt_pid: None,
            pcr: TsPmtPcr::new(),
            eit: TsPmtEit::default(),
            i_last_dts: VLC_TICK_INVALID,
            i_last_dts_byte: 0,
            b_last_dts_probed: false,
            arib: TsPmtArib::new(),
        }
    }

    /// Returns a lightweight non-owning handle for this PMT.
    pub const fn as_ref(&self) -> TsPmtRef {
        TsPmtRef {
            program_number: self.i_number,
        }
    }

    /// Adds an elementary stream PID if not already listed.
    pub fn add_es_pid(&mut self, pid: TsPidId) {
        if !self.e_streams.contains(&pid) {
            self.e_streams.push(pid);
        }
    }

    /// Removes an elementary stream PID, returning `true` if present.
    pub fn remove_es_pid(&mut self, pid: TsPidId) -> bool {
        if let Some(pos) = self.e_streams.iter().position(|&p| p == pid) {
            self.e_streams.remove(pos);
            true
        } else {
            false
        }
    }
}

impl Default for TsPmt {
    fn default() -> Self {
        Self::new()
    }
}

/// C-compatible alias for [`TsPmt`] (`ts_pmt_t`).
#[allow(non_camel_case_types)]
pub type ts_pmt_t = TsPmt;

/// Metadata identifiers carried by [`TsEs`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct TsEsMetadata {
    pub i_service_id: u8,
    pub i_application_format_identifier: u32,
    pub i_format_identifier: u32,
}

/// Elementary Stream state (`struct ts_es_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsEs {
    pub p_program: TsPmtRef,
    pub fmt: EsFormat,
    pub id: Option<EsOutId>,
    pub i_sl_es_id: u16,
    pub i_next_block_flags: i32,
    /// Encapsulated sub-streams (e.g. DVB subtitles inside private streams).
    pub p_extraes: Option<Box<TsEs>>,
    /// Next ES sharing the same PID from another PMT.
    pub p_next: Option<Box<TsEs>>,
    /// J2K interlaced flag (`uint8_t b_interlaced`).
    pub b_interlaced: u8,
    pub metadata: TsEsMetadata,
}

impl TsEs {
    /// Creates a new [`TsEs`] associated with `program` matching `ts_es_New`.
    pub fn new(program: TsPmtRef) -> Self {
        let mut fmt = EsFormat::new(EsCategory::Unknown, VlcFourcc::default());
        fmt.group = program.program_number;
        Self {
            p_program: program,
            fmt,
            id: None,
            i_sl_es_id: 0,
            i_next_block_flags: 0,
            p_extraes: None,
            p_next: None,
            b_interlaced: 0,
            metadata: TsEsMetadata::default(),
        }
    }

    /// Returns whether the J2K interlaced indicator is non-zero.
    pub const fn is_interlaced(&self) -> bool {
        self.b_interlaced != 0
    }

    /// Counts ES entries in this chain (and nested `p_extraes`) matching `ts_Count_es`.
    pub fn count(&self, active_only: bool, program: Option<TsPmtRef>) -> usize {
        let mut total = 0usize;
        let mut cur = Some(self);
        while let Some(es) = cur {
            if active_only {
                if es.id.is_some() {
                    total += 1;
                }
            } else if program.is_none() || program == Some(es.p_program) {
                total += 1;
            }
            if let Some(extra) = es.p_extraes.as_deref() {
                total += extra.count(active_only, program);
            }
            cur = es.p_next.as_deref();
        }
        total
    }
}

impl Default for TsEs {
    fn default() -> Self {
        Self::new(TsPmtRef::default())
    }
}

/// C-compatible alias for [`TsEs`] (`ts_es_t`).
#[allow(non_camel_case_types)]
pub type ts_es_t = TsEs;

/// Transport encapsulation mode for a TS PID stream (`ts_transport_type_t`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsTransportType {
    #[default]
    Pes = 0,
    Sections = 1,
    Ignore = 2,
}

impl TsTransportType {
    /// Converts a raw `u8` discriminant into a [`TsTransportType`], if valid.
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Pes),
            1 => Some(Self::Sections),
            2 => Some(Self::Ignore),
            _ => None,
        }
    }

    /// Returns the raw integer discriminant.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// C-compatible alias for [`TsTransportType`] (`ts_transport_type_t`).
#[allow(non_camel_case_types)]
pub type ts_transport_type_t = TsTransportType;

pub const TS_TRANSPORT_PES: TsTransportType = TsTransportType::Pes;
pub const TS_TRANSPORT_SECTIONS: TsTransportType = TsTransportType::Sections;
pub const TS_TRANSPORT_IGNORE: TsTransportType = TsTransportType::Ignore;

/// Packet/PES gathering buffer inside [`TsStream`].
#[derive(Debug, Clone, PartialEq)]
pub struct TsStreamGather {
    pub i_data_size: usize,
    pub i_gathered: usize,
    pub blocks: VecDeque<VlcFrame>,
    pub saved: [u8; TS_STREAM_GATHER_SAVED_LEN],
    pub i_saved: usize,
    pub i_append_pcr: Ts90Khz,
    pub i_block_flags: u32,
}

impl TsStreamGather {
    /// Creates an empty gathering buffer matching `ts_stream_New`.
    pub fn new() -> Self {
        Self {
            i_data_size: 0,
            i_gathered: 0,
            blocks: VecDeque::new(),
            saved: [0; TS_STREAM_GATHER_SAVED_LEN],
            i_saved: 0,
            i_append_pcr: TS_90KHZ_INVALID,
            i_block_flags: 0,
        }
    }

    /// Appends a frame/block to the gather chain and increments `i_gathered`.
    pub fn push_block(&mut self, block: VlcFrame) {
        self.i_gathered = self.i_gathered.saturating_add(block.data.len());
        self.blocks.push_back(block);
    }

    /// Pops the oldest gathered frame/block from the chain.
    pub fn pop_block(&mut self) -> Option<VlcFrame> {
        self.blocks.pop_front()
    }

    /// Drains all gathered blocks and resets byte counters and saved state.
    pub fn take_blocks(&mut self) -> Vec<VlcFrame> {
        let out: Vec<VlcFrame> = self.blocks.drain(..).collect();
        self.i_data_size = 0;
        self.i_gathered = 0;
        self.i_saved = 0;
        self.i_block_flags = 0;
        self.i_append_pcr = TS_90KHZ_INVALID;
        out
    }

    /// Clears all buffered blocks and resets state to defaults.
    pub fn clear(&mut self) {
        self.blocks.clear();
        self.i_data_size = 0;
        self.i_gathered = 0;
        self.saved = [0; TS_STREAM_GATHER_SAVED_LEN];
        self.i_saved = 0;
        self.i_append_pcr = TS_90KHZ_INVALID;
        self.i_block_flags = 0;
    }
}

impl Default for TsStreamGather {
    fn default() -> Self {
        Self::new()
    }
}

/// Pre-PCR packet holding queue inside [`TsStream`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TsStreamPrepcr {
    pub blocks: VecDeque<VlcFrame>,
}

impl TsStreamPrepcr {
    /// Creates an empty pre-PCR queue.
    pub fn new() -> Self {
        Self {
            blocks: VecDeque::new(),
        }
    }

    /// Appends a block to the tail of the pre-PCR queue.
    pub fn push_block(&mut self, block: VlcFrame) {
        self.blocks.push_back(block);
    }

    /// Pops the head block from the pre-PCR queue.
    pub fn pop_block(&mut self) -> Option<VlcFrame> {
        self.blocks.pop_front()
    }

    /// Drains all queued pre-PCR blocks in FIFO order.
    pub fn drain_blocks(&mut self) -> Vec<VlcFrame> {
        self.blocks.drain(..).collect()
    }

    /// Clears all queued pre-PCR blocks.
    pub fn clear(&mut self) {
        self.blocks.clear();
    }

    /// Returns `true` when no pre-PCR blocks are queued.
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }
}

/// Per-PID elementary/section stream state (`struct ts_stream_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TsStream {
    pub p_es: Option<Box<TsEs>>,
    pub i_stream_type: u8,
    pub transport: TsTransportType,
    pub gather: TsStreamGather,
    pub b_always_receive: bool,
    pub b_broken_pusi_conformance: bool,
    pub p_sections_proc: Option<TsSectionsProcessor>,
    pub p_proc: Option<TsStreamProcessor>,
    pub prepcr: TsStreamPrepcr,
    pub i_last_dts: VlcTick,
}

impl TsStream {
    /// Creates an initialized stream with one primary [`TsEs`] matching `ts_stream_New`.
    pub fn new(program: TsPmtRef) -> Self {
        Self {
            p_es: Some(Box::new(TsEs::new(program))),
            i_stream_type: 0,
            transport: TsTransportType::Pes,
            gather: TsStreamGather::new(),
            b_always_receive: false,
            b_broken_pusi_conformance: false,
            p_sections_proc: None,
            p_proc: None,
            prepcr: TsStreamPrepcr::new(),
            i_last_dts: VLC_TICK_INVALID,
        }
    }

    /// Adds an ES to the primary or encapsulated (`extra = true`) chain (`ts_stream_Add_es`).
    pub fn add_es(&mut self, mut es: Box<TsEs>, extra: bool) {
        let slot = if extra {
            if let Some(main_es) = self.p_es.as_mut() {
                &mut main_es.p_extraes
            } else {
                &mut self.p_es
            }
        } else {
            &mut self.p_es
        };

        if let Some(head) = slot.as_mut() {
            es.p_next = head.p_next.take();
            head.p_next = Some(es);
        } else {
            *slot = Some(es);
        }
    }

    /// Finds the first primary ES matching `program` (`ts_stream_Find_es`).
    pub fn find_es(&self, program: TsPmtRef) -> Option<&TsEs> {
        let mut cur = self.p_es.as_deref();
        while let Some(es) = cur {
            if es.p_program == program {
                return Some(es);
            }
            cur = es.p_next.as_deref();
        }
        None
    }

    /// Finds a mutable reference to the first primary ES matching `program`.
    pub fn find_es_mut(&mut self, program: TsPmtRef) -> Option<&mut TsEs> {
        let mut cur = self.p_es.as_deref_mut();
        while let Some(es) = cur {
            if es.p_program == program {
                return Some(es);
            }
            cur = es.p_next.as_deref_mut();
        }
        None
    }

    /// Unlinks and returns the first primary ES matching `program` (`ts_stream_Extract_es`).
    pub fn extract_es(&mut self, program: TsPmtRef) -> Option<Box<TsEs>> {
        let mut cur = &mut self.p_es;
        while cur.as_ref().is_some_and(|node| node.p_program != program) {
            cur = &mut cur.as_mut().expect("checked is_some").p_next;
        }
        let mut extracted = cur.take()?;
        *cur = extracted.p_next.take();
        Some(extracted)
    }

    /// Counts ES entries in this stream matching `ts_Count_es`.
    pub fn count_es(&self, active_only: bool, program: Option<TsPmtRef>) -> usize {
        self.p_es
            .as_deref()
            .map_or(0, |es| es.count(active_only, program))
    }
}

impl Default for TsStream {
    fn default() -> Self {
        Self::new(TsPmtRef::default())
    }
}

/// C-compatible alias for [`TsStream`] (`ts_stream_t`).
#[allow(non_camel_case_types)]
pub type ts_stream_t = TsStream;

/// DVB/MPEG Service Information stream state (`struct ts_si_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsSi {
    pub p_ctx: Option<TsSiContext>,
    /// Tracked EIT PID.
    pub eitpid: Option<TsPidId>,
    /// Tracked TDT PID.
    pub tdtpid: Option<TsPidId>,
    /// Tracked CDT PID.
    pub cdtpid: Option<TsPidId>,
}

impl TsSi {
    /// Creates an initialized SI state matching `ts_si_New`.
    pub fn new() -> Self {
        Self {
            p_ctx: Some(TsSiContext { initialized: true }),
            eitpid: None,
            tdtpid: None,
            cdtpid: None,
        }
    }

    /// Clears all tracked SI PIDs.
    pub fn clear_pids(&mut self) {
        self.eitpid = None;
        self.tdtpid = None;
        self.cdtpid = None;
    }
}

impl Default for TsSi {
    fn default() -> Self {
        Self::new()
    }
}

/// C-compatible alias for [`TsSi`] (`ts_si_t`).
#[allow(non_camel_case_types)]
pub type ts_si_t = TsSi;

/// ATSC PSIP stream state (`struct ts_psip_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsPsip {
    pub p_ctx: Option<TsPsipContext>,
    pub p_eas_es: Option<Box<TsEs>>,
    /// Active PIDs tracked for EIT/ETT so they can be released on teardown.
    pub eit: Vec<TsPidId>,
}

impl TsPsip {
    /// Creates an initialized PSIP state matching `ts_psip_New`.
    pub fn new() -> Self {
        Self {
            p_ctx: Some(TsPsipContext { initialized: true }),
            p_eas_es: None,
            eit: Vec::new(),
        }
    }

    /// Tracks an active EIT/ETT PID if not already recorded.
    pub fn add_eit_pid(&mut self, pid: TsPidId) {
        if !self.eit.contains(&pid) {
            self.eit.push(pid);
        }
    }

    /// Clears tracked EIT/ETT PIDs.
    pub fn clear_eit_pids(&mut self) {
        self.eit.clear();
    }
}

impl Default for TsPsip {
    fn default() -> Self {
        Self::new()
    }
}

/// C-compatible alias for [`TsPsip`] (`ts_psip_t`).
#[allow(non_camel_case_types)]
pub type ts_psip_t = TsPsip;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pat_pmt_si_psip_defaults_match_upstream() {
        let mut pat = TsPat::new();
        assert_eq!(pat.i_version, -1);
        assert_eq!(pat.i_ts_id, -1);
        assert!(!pat.b_generated);
        assert!(pat.p_ctx.is_some());
        pat.add_program(0x0100);
        pat.add_program(0x0100);
        assert_eq!(pat.programs, vec![0x0100]);
        assert!(pat.has_program(0x0100));
        assert!(pat.remove_program(0x0100));
        assert!(!pat.remove_program(0x0100));

        let mut pmt = TsPmt::new();
        assert_eq!(pmt.i_version, -1);
        assert_eq!(pmt.i_number, -1);
        assert_eq!(pmt.i_pid_pcr, TS_PID_UNSET);
        assert!(!pmt.b_selected);
        assert_eq!(pmt.od.i_version, -1);
        assert_eq!(pmt.pcr.i_current, VLC_TICK_INVALID);
        assert_eq!(pmt.pcr.i_first, VLC_TICK_INVALID);
        assert_eq!(pmt.pcr.i_first_dts, VLC_TICK_INVALID);
        assert_eq!(pmt.pcr.i_pcroffset, -1);
        assert!(!pmt.pcr.has_current());
        assert_eq!(pmt.i_last_dts, VLC_TICK_INVALID);
        assert_eq!(pmt.arib.i_logo_id, -1);
        assert_eq!(pmt.arib.i_download_id, -1);
        pmt.i_number = 1;
        pmt.add_es_pid(0x0101);
        assert_eq!(pmt.as_ref(), TsPmtRef { program_number: 1 });
        assert!(pmt.remove_es_pid(0x0101));

        let mut si = TsSi::new();
        si.eitpid = Some(0x0012);
        si.tdtpid = Some(0x0014);
        si.cdtpid = Some(0x0029);
        si.clear_pids();
        assert_eq!(si.eitpid, None);
        assert_eq!(si.tdtpid, None);
        assert_eq!(si.cdtpid, None);

        let mut psip = TsPsip::new();
        psip.add_eit_pid(0x1D00);
        psip.add_eit_pid(0x1D00);
        assert_eq!(psip.eit, vec![0x1D00]);
        psip.clear_eit_pids();
        assert!(psip.eit.is_empty());
    }

    #[test]
    fn transport_type_discriminants_and_constants() {
        assert_eq!(TS_TRANSPORT_PES.as_u8(), 0);
        assert_eq!(TS_TRANSPORT_SECTIONS.as_u8(), 1);
        assert_eq!(TS_TRANSPORT_IGNORE.as_u8(), 2);
        assert_eq!(TsTransportType::from_u8(0), Some(TsTransportType::Pes));
        assert_eq!(TsTransportType::from_u8(1), Some(TsTransportType::Sections));
        assert_eq!(TsTransportType::from_u8(2), Some(TsTransportType::Ignore));
        assert_eq!(TsTransportType::from_u8(3), None);
        assert_eq!(TS_90KHZ_INVALID, -1);
        assert_eq!(ES_DESCRIPTOR_COUNT, 255);
    }

    #[test]
    fn stream_es_chain_add_find_extract_and_count() {
        let pmt1 = TsPmtRef { program_number: 1 };
        let pmt2 = TsPmtRef { program_number: 2 };
        let mut stream = TsStream::new(pmt1);
        assert_eq!(stream.transport, TsTransportType::Pes);
        assert_eq!(stream.i_last_dts, VLC_TICK_INVALID);
        assert_eq!(stream.count_es(false, None), 1);
        assert_eq!(stream.count_es(true, None), 0);

        let mut es2 = Box::new(TsEs::new(pmt2));
        es2.id = Some(EsOutId(42));
        es2.b_interlaced = 1;
        assert!(es2.is_interlaced());
        stream.add_es(es2, false);

        let mut extra_es = Box::new(TsEs::new(pmt1));
        extra_es.id = Some(EsOutId(99));
        stream.add_es(extra_es, true);

        assert_eq!(stream.count_es(false, None), 3);
        assert_eq!(stream.count_es(true, None), 2);
        assert_eq!(stream.count_es(false, Some(pmt1)), 2);
        assert_eq!(stream.count_es(false, Some(pmt2)), 1);

        assert_eq!(
            stream.find_es(pmt2).and_then(|e| e.id),
            Some(EsOutId(42))
        );

        let extracted = stream.extract_es(pmt2).expect("pmt2 ES should exist");
        assert_eq!(extracted.p_program, pmt2);
        assert!(extracted.p_next.is_none());
        assert!(stream.find_es(pmt2).is_none());
        assert_eq!(stream.count_es(false, None), 2);
    }

    #[test]
    fn stream_gather_and_prepcr_queues() {
        let mut stream = TsStream::new(TsPmtRef { program_number: 10 });
        assert_eq!(stream.gather.i_append_pcr, TS_90KHZ_INVALID);
        assert!(stream.prepcr.is_empty());

        stream.gather.i_data_size = 64;
        stream.gather.saved = [0x00, 0x00, 0x01, 0xE0, 0x00];
        stream.gather.i_saved = 5;
        stream.gather.i_append_pcr = 90_000;
        stream.gather.push_block(VlcFrame::new(vec![1, 2, 3]));
        stream.gather.push_block(VlcFrame::new(vec![4, 5]));
        assert_eq!(stream.gather.i_gathered, 5);

        let taken = stream.gather.take_blocks();
        assert_eq!(taken.len(), 2);
        assert_eq!(taken[0].data, vec![1, 2, 3]);
        assert_eq!(taken[1].data, vec![4, 5]);
        assert_eq!(stream.gather.i_gathered, 0);
        assert_eq!(stream.gather.i_append_pcr, TS_90KHZ_INVALID);

        stream.prepcr.push_block(VlcFrame::new(vec![0x47, 0x40]));
        stream.prepcr.push_block(VlcFrame::new(vec![0x47, 0x00]));
        assert!(!stream.prepcr.is_empty());
        assert_eq!(
            stream.prepcr.pop_block().expect("head block").data,
            vec![0x47, 0x40]
        );
        let rest = stream.prepcr.drain_blocks();
        assert_eq!(rest.len(), 1);
        assert!(stream.prepcr.is_empty());
    }
}
