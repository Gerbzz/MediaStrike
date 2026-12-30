//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_streams.h`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/mpeg/ts_streams.h` (and associated stream definitions in `ts_streams_private.h` / `ts_streams.c`)
//! - Copyright (C) 2004-2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later

use crate::prelude::*;

/// Invalid / unset PCR PID in an MPEG-TS PMT (`0x1FFF` null PID sentinel).
pub const TS_INVALID_PCR_PID: u16 = 0x1FFF;

/// Invalid 90 kHz timestamp sentinel (`TS_90KHZ_INVALID`).
pub const TS_90KHZ_INVALID: i64 = -1;

/// Transport encapsulation mode for a TS elementary stream (`ts_transport_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsTransportType {
    /// Packetized Elementary Stream (`TS_TRANSPORT_PES`).
    #[default]
    Pes,
    /// PSI/SI sections (`TS_TRANSPORT_SECTIONS`).
    Sections,
    /// Ignored PID payload (`TS_TRANSPORT_IGNORE`).
    Ignore,
}

/// Lightweight demuxer lifecycle context used by `ts_*_new` and `ts_*_del` functions
/// in place of raw `demux_t *` pointers.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct TsDemuxContext {
    /// Number of active ES outputs currently registered for PMTs.
    pub pmt_es_count: usize,
    /// Program group IDs deleted via `ts_pmt_del`.
    pub deleted_groups: Vec<i32>,
    /// PIDs released during PAT/PMT/SI/PSIP teardown.
    pub released_pids: Vec<u16>,
}

impl TsDemuxContext {
    /// Creates an empty TS demuxer context.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a released PID during teardown.
    pub fn release_pid(&mut self, pid: u16) {
        self.released_pids.push(pid);
    }
}

/// Callback interface for `ts_stream_processor_t`.
pub trait TsStreamProcessorHandler: Send {
    /// Resets internal processor state (`pf_reset`).
    fn reset(&mut self) {}

    /// Processes or transforms an incoming packet for `stream_id` (`pf_push`).
    fn push(&mut self, stream_id: u8, block: VlcFrame) -> Option<VlcFrame>;

    /// Optional teardown hook invoked when the processor is deleted (`pf_delete`).
    fn on_delete(&mut self) {}
}

/// Stream processor wrapper mirroring `ts_stream_processor_t`.
pub struct TsStreamProcessor {
    handler: Box<dyn TsStreamProcessorHandler>,
}

impl TsStreamProcessor {
    /// Wraps a boxed stream processor handler.
    pub fn new(handler: Box<dyn TsStreamProcessorHandler>) -> Self {
        Self { handler }
    }

    /// Invokes the processor's reset hook.
    pub fn reset(&mut self) {
        self.handler.reset();
    }

    /// Pushes a frame through the processor for the given stream ID.
    pub fn push(&mut self, stream_id: u8, block: VlcFrame) -> Option<VlcFrame> {
        self.handler.push(stream_id, block)
    }
}

impl Drop for TsStreamProcessor {
    fn drop(&mut self) {
        self.handler.on_delete();
    }
}

impl std::fmt::Debug for TsStreamProcessor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TsStreamProcessor").finish_non_exhaustive()
    }
}

/// Deletes a stream processor if present (`ts_stream_processor_Delete`).
pub fn ts_stream_processor_delete(sp: Option<TsStreamProcessor>) {
    drop(sp);
}

/// Resets a stream processor if present (`ts_stream_processor_Reset`).
pub fn ts_stream_processor_reset(sp: Option<&mut TsStreamProcessor>) {
    if let Some(processor) = sp {
        processor.reset();
    }
}

/// Pushes a block through a stream processor if present, or returns the block
/// unchanged when `sp` is `None` (`ts_stream_processor_Push`).
pub fn ts_stream_processor_push(
    sp: Option<&mut TsStreamProcessor>,
    stream_id: u8,
    block: Option<VlcFrame>,
) -> Option<VlcFrame> {
    match sp {
        Some(processor) => block.and_then(|frame| processor.push(stream_id, frame)),
        None => block,
    }
}

/// PCR clock tracking state for a TS program (`ts_pmt_t::pcr`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TsPcrState {
    pub current: VlcTick,
    pub first: VlcTick,
    pub first_dts: VlcTick,
    pub pcr_offset: VlcTick,
    pub disable: bool,
    pub fix_done: bool,
}

impl Default for TsPcrState {
    fn default() -> Self {
        Self {
            current: VLC_TICK_INVALID,
            first: VLC_TICK_INVALID,
            first_dts: VLC_TICK_INVALID,
            pcr_offset: -1,
            disable: false,
            fix_done: false,
        }
    }
}

/// EIT schedule event timing associated with a PMT (`ts_pmt_t::eit`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TsEitState {
    pub event_start: i64,
    pub event_length: i64,
}

/// ARIB-specific identifiers associated with a PMT (`ts_pmt_t::arib`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TsAribState {
    pub logo_id: i32,
    pub download_id: i32,
}

impl Default for TsAribState {
    fn default() -> Self {
        Self {
            logo_id: -1,
            download_id: -1,
        }
    }
}

/// Program Map Table state (`ts_pmt_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TsPmt {
    pub version: i32,
    pub number: i32,
    pub pid_pcr: u16,
    pub selected: bool,
    pub elementary_pids: Vec<u16>,
    pub atsc_si_base_pid: Option<u16>,
    pub si_sdt_pid: Option<u16>,
    pub pcr: TsPcrState,
    pub eit: TsEitState,
    pub last_dts: VlcTick,
    pub last_dts_byte: u64,
    pub last_dts_probed: bool,
    pub arib: TsAribState,
}

impl Default for TsPmt {
    fn default() -> Self {
        Self {
            version: -1,
            number: -1,
            pid_pcr: TS_INVALID_PCR_PID,
            selected: false,
            elementary_pids: Vec::new(),
            atsc_si_base_pid: None,
            si_sdt_pid: None,
            pcr: TsPcrState::default(),
            eit: TsEitState::default(),
            last_dts: VLC_TICK_INVALID,
            last_dts_byte: 0,
            last_dts_probed: false,
            arib: TsAribState::default(),
        }
    }
}

impl TsPmt {
    /// Creates a new PMT initialized with upstream defaults.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Program Association Table state (`ts_pat_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TsPat {
    pub version: i32,
    pub ts_id: i32,
    pub generated: bool,
    pub programs: Vec<TsPmt>,
}

impl Default for TsPat {
    fn default() -> Self {
        Self {
            version: -1,
            ts_id: -1,
            generated: false,
            programs: Vec::new(),
        }
    }
}

impl TsPat {
    /// Creates a new PAT initialized with upstream defaults.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Minimal elementary stream format descriptor (`es_format_t` subset used by `ts_es_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TsEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub group: i32,
    pub id: i32,
}

impl Default for TsEsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            group: -1,
            id: -1,
        }
    }
}

/// Metadata identifiers carried on an elementary stream (`ts_es_t::metadata`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TsEsMetadata {
    pub service_id: u8,
    pub application_format_identifier: u32,
    pub format_identifier: u32,
}

/// Elementary stream descriptor (`ts_es_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TsEs {
    pub program_number: i32,
    pub fmt: TsEsFormat,
    pub active_id: Option<u64>,
    pub sl_es_id: u16,
    pub next_block_flags: i32,
    pub extra_es: Vec<TsEs>,
    pub interlaced: bool,
    pub metadata: TsEsMetadata,
}

impl TsEs {
    /// Creates a new elementary stream bound to `program` (`ts_es_New`).
    pub fn new(program: &TsPmt) -> Self {
        Self {
            program_number: program.number,
            fmt: TsEsFormat {
                category: EsCategory::Unknown,
                codec: VlcFourcc::default(),
                group: program.number,
                id: -1,
            },
            active_id: None,
            sl_es_id: 0,
            next_block_flags: 0,
            extra_es: Vec::new(),
            interlaced: false,
            metadata: TsEsMetadata::default(),
        }
    }
}

/// Packet gathering state for a TS stream (`ts_stream_t::gather`).
#[derive(Debug, Clone, PartialEq)]
pub struct TsStreamGather {
    pub data_size: usize,
    pub gathered: usize,
    pub blocks: Vec<VlcFrame>,
    pub saved: [u8; 5],
    pub saved_len: usize,
    pub append_pcr: i64,
    pub block_flags: u32,
}

impl Default for TsStreamGather {
    fn default() -> Self {
        Self {
            data_size: 0,
            gathered: 0,
            blocks: Vec::new(),
            saved: [0; 5],
            saved_len: 0,
            append_pcr: TS_90KHZ_INVALID,
            block_flags: 0,
        }
    }
}

/// Transport Stream PES/section stream state (`ts_stream_t`).
#[derive(Debug)]
pub struct TsStream {
    pub es: Vec<TsEs>,
    pub stream_type: u8,
    pub transport: TsTransportType,
    pub gather: TsStreamGather,
    pub always_receive: bool,
    pub broken_pusi_conformance: bool,
    pub proc: Option<TsStreamProcessor>,
    pub prepcr: Vec<VlcFrame>,
    pub last_dts: VlcTick,
}

impl TsStream {
    /// Creates a new TS stream with an initial ES belonging to `program`.
    pub fn new(program: &TsPmt) -> Self {
        Self {
            es: vec![TsEs::new(program)],
            stream_type: 0,
            transport: TsTransportType::Pes,
            gather: TsStreamGather::default(),
            always_receive: false,
            broken_pusi_conformance: false,
            proc: None,
            prepcr: Vec::new(),
            last_dts: VLC_TICK_INVALID,
        }
    }
}

/// DVB Service Information PID tracker (`ts_si_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TsSi {
    pub eit_pid: Option<u16>,
    pub tdt_pid: Option<u16>,
    pub cdt_pid: Option<u16>,
}

impl TsSi {
    /// Creates a new SI tracker.
    pub fn new() -> Self {
        Self::default()
    }
}

/// ATSC Program and System Information Protocol tracker (`ts_psip_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TsPsip {
    pub eas_es: Option<TsEs>,
    pub eit_pids: Vec<u16>,
}

impl TsPsip {
    /// Creates a new PSIP tracker.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Allocates and initializes a new `TsPat` (`ts_pat_New`).
pub fn ts_pat_new(_demux: &mut TsDemuxContext) -> TsPat {
    TsPat::new()
}

/// Tears down a `TsPat`, releasing its program PIDs into `demux` (`ts_pat_Del`).
pub fn ts_pat_del(demux: &mut TsDemuxContext, mut pat: TsPat) {
    for pmt in pat.programs.drain(..) {
        ts_pmt_del(demux, pmt);
    }
}

/// Looks up a PMT by program number inside `pat` (`ts_pat_Get_pmt`).
pub fn ts_pat_get_pmt(pat: &TsPat, number: u16) -> Option<&TsPmt> {
    let target = i32::from(number);
    pat.programs.iter().find(|pmt| pmt.number == target)
}

/// Mutably looks up a PMT by program number inside `pat`.
pub fn ts_pat_get_pmt_mut(pat: &mut TsPat, number: u16) -> Option<&mut TsPmt> {
    let target = i32::from(number);
    pat.programs.iter_mut().find(|pmt| pmt.number == target)
}

/// Allocates and initializes a new `TsPmt` (`ts_pmt_New`).
pub fn ts_pmt_new(_demux: &mut TsDemuxContext) -> TsPmt {
    TsPmt::new()
}

/// Tears down a `TsPmt`, releasing elementary/SI PIDs and deleting its group (`ts_pmt_Del`).
pub fn ts_pmt_del(demux: &mut TsDemuxContext, pmt: TsPmt) {
    for pid in pmt.elementary_pids {
        demux.release_pid(pid);
    }
    if let Some(pid) = pmt.atsc_si_base_pid {
        demux.release_pid(pid);
    }
    if let Some(pid) = pmt.si_sdt_pid {
        demux.release_pid(pid);
    }
    if pmt.number > -1 {
        demux.deleted_groups.push(pmt.number);
    }
}

/// Allocates and initializes a new `TsEs` for `program` (`ts_es_New`).
pub fn ts_es_new(program: &TsPmt) -> TsEs {
    TsEs::new(program)
}

/// Adds an elementary stream to `stream` (`ts_stream_Add_es`).
///
/// When `extra` is `true` and a main ES already exists, the ES is attached to
/// the main ES's `extra_es` list (inserted right after the first element if
/// non-empty, matching upstream pointer insertion).
pub fn ts_stream_add_es(stream: &mut TsStream, es: TsEs, extra: bool) {
    if extra && !stream.es.is_empty() {
        let target = &mut stream.es[0].extra_es;
        if target.is_empty() {
            target.push(es);
        } else {
            target.insert(1, es);
        }
    } else if stream.es.is_empty() {
        stream.es.push(es);
    } else {
        stream.es.insert(1, es);
    }
}

/// Extracts and removes the ES associated with `pmt` from `stream` (`ts_stream_Extract_es`).
pub fn ts_stream_extract_es(stream: &mut TsStream, pmt: &TsPmt) -> Option<TsEs> {
    let idx = stream.es.iter().position(|es| es.program_number == pmt.number)?;
    Some(stream.es.remove(idx))
}

/// Finds the ES associated with `pmt` in `stream` (`ts_stream_Find_es`).
pub fn ts_stream_find_es<'a>(stream: &'a TsStream, pmt: &TsPmt) -> Option<&'a TsEs> {
    stream.es.iter().find(|es| es.program_number == pmt.number)
}

/// Mutably finds the ES associated with `pmt` in `stream`.
pub fn ts_stream_find_es_mut<'a>(stream: &'a mut TsStream, pmt: &TsPmt) -> Option<&'a mut TsEs> {
    stream.es.iter_mut().find(|es| es.program_number == pmt.number)
}

fn count_single_es(es: &TsEs, active: bool, pmt: Option<&TsPmt>) -> usize {
    let self_count = if active {
        usize::from(es.active_id.is_some())
    } else if pmt.is_none_or(|p| p.number == es.program_number) {
        1
    } else {
        0
    };
    self_count + ts_count_es(&es.extra_es, active, pmt)
}

/// Counts elementary streams (including nested `extra_es`) matching `active` or `pmt` (`ts_Count_es`).
pub fn ts_count_es(es_list: &[TsEs], active: bool, pmt: Option<&TsPmt>) -> usize {
    es_list
        .iter()
        .map(|es| count_single_es(es, active, pmt))
        .sum()
}

/// Allocates and initializes a new `TsStream` bound to `program` (`ts_stream_New`).
pub fn ts_stream_new(_demux: &mut TsDemuxContext, program: &TsPmt) -> TsStream {
    TsStream::new(program)
}

fn clean_es_chain(demux: &mut TsDemuxContext, es_list: Vec<TsEs>) {
    for es in es_list {
        clean_es_chain(demux, es.extra_es);
        if es.active_id.is_some() {
            demux.pmt_es_count = demux.pmt_es_count.saturating_sub(1);
        }
    }
}

/// Tears down a `TsStream`, cleaning up its ES chain, queued frames, and processor (`ts_stream_Del`).
pub fn ts_stream_del(demux: &mut TsDemuxContext, mut stream: TsStream) {
    clean_es_chain(demux, stream.es);
    stream.gather.blocks.clear();
    ts_stream_processor_delete(stream.proc.take());
    stream.prepcr.clear();
}

/// Allocates and initializes a new `TsSi` tracker (`ts_si_New`).
pub fn ts_si_new(_demux: &mut TsDemuxContext) -> TsSi {
    TsSi::new()
}

/// Tears down a `TsSi` tracker, releasing its active SI PIDs (`ts_si_Del`).
pub fn ts_si_del(demux: &mut TsDemuxContext, si: TsSi) {
    if let Some(pid) = si.eit_pid {
        demux.release_pid(pid);
    }
    if let Some(pid) = si.tdt_pid {
        demux.release_pid(pid);
    }
    if let Some(pid) = si.cdt_pid {
        demux.release_pid(pid);
    }
}

/// Allocates and initializes a new `TsPsip` tracker (`ts_psip_New`).
pub fn ts_psip_new(_demux: &mut TsDemuxContext) -> TsPsip {
    TsPsip::new()
}

/// Tears down a `TsPsip` tracker, releasing its EIT PIDs and EAS ES (`ts_psip_Del`).
pub fn ts_psip_del(demux: &mut TsDemuxContext, psip: TsPsip) {
    for pid in psip.eit_pids {
        demux.release_pid(pid);
    }
    if let Some(eas) = psip.eas_es {
        clean_es_chain(demux, vec![eas]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;

    struct TestProcessor {
        reset_count: Arc<AtomicUsize>,
        deleted: Arc<AtomicBool>,
        tag: u8,
    }

    impl TsStreamProcessorHandler for TestProcessor {
        fn reset(&mut self) {
            self.reset_count.fetch_add(1, Ordering::SeqCst);
        }

        fn push(&mut self, stream_id: u8, mut block: VlcFrame) -> Option<VlcFrame> {
            block.data.push(stream_id);
            block.data.push(self.tag);
            Some(block)
        }

        fn on_delete(&mut self) {
            self.deleted.store(true, Ordering::SeqCst);
        }
    }

    #[test]
    fn stream_processor_lifecycle_and_passthrough() {
        let mut raw = VlcFrame::new(vec![0xAA]);
        raw.pts = VLC_TICK_0 + vlc_tick_from_ms(20);
        let passthrough = ts_stream_processor_push(None, 0xE0, Some(raw.clone()));
        assert_eq!(passthrough.as_ref().map(|f| f.data.as_slice()), Some(&[0xAA][..]));

        let reset_count = Arc::new(AtomicUsize::new(0));
        let deleted = Arc::new(AtomicBool::new(false));
        let mut sp = TsStreamProcessor::new(Box::new(TestProcessor {
            reset_count: Arc::clone(&reset_count),
            deleted: Arc::clone(&deleted),
            tag: 0x55,
        }));

        ts_stream_processor_reset(Some(&mut sp));
        assert_eq!(reset_count.load(Ordering::SeqCst), 1);

        let out = ts_stream_processor_push(Some(&mut sp), 0xE0, Some(raw)).unwrap();
        assert_eq!(out.data, vec![0xAA, 0xE0, 0x55]);

        ts_stream_processor_delete(Some(sp));
        assert!(deleted.load(Ordering::SeqCst));
    }

    #[test]
    fn pat_and_pmt_lookup_and_teardown() {
        let mut demux = TsDemuxContext::new();
        let mut pat = ts_pat_new(&mut demux);
        assert_eq!(pat.version, -1);
        assert_eq!(pat.ts_id, -1);

        let mut pmt1 = ts_pmt_new(&mut demux);
        pmt1.number = 101;
        pmt1.elementary_pids = vec![0x100, 0x101];
        pmt1.si_sdt_pid = Some(0x0011);

        let mut pmt2 = ts_pmt_new(&mut demux);
        pmt2.number = 202;
        pmt2.pid_pcr = 0x0200;

        pat.programs.push(pmt1);
        pat.programs.push(pmt2);

        assert_eq!(ts_pat_get_pmt(&pat, 202).map(|p| p.pid_pcr), Some(0x0200));
        assert!(ts_pat_get_pmt(&pat, 999).is_none());

        ts_pat_del(&mut demux, pat);
        assert_eq!(demux.released_pids, vec![0x100, 0x101, 0x0011]);
        assert_eq!(demux.deleted_groups, vec![101, 202]);
    }

    #[test]
    fn stream_es_add_find_extract_and_count() {
        let mut demux = TsDemuxContext::new();
        let mut pmt_a = ts_pmt_new(&mut demux);
        pmt_a.number = 1;
        let mut pmt_b = ts_pmt_new(&mut demux);
        pmt_b.number = 2;

        let mut stream = ts_stream_new(&mut demux, &pmt_a);
        stream.es[0].active_id = Some(1);

        let mut es_b = ts_es_new(&pmt_b);
        es_b.fmt.category = EsCategory::Audio;
        es_b.fmt.codec = VlcFourcc::from_bytes(*b"mp4a");
        ts_stream_add_es(&mut stream, es_b, false);

        let mut extra = ts_es_new(&pmt_a);
        extra.active_id = Some(2);
        ts_stream_add_es(&mut stream, extra, true);

        assert_eq!(ts_count_es(&stream.es, false, None), 3);
        assert_eq!(ts_count_es(&stream.es, false, Some(&pmt_a)), 2);
        assert_eq!(ts_count_es(&stream.es, false, Some(&pmt_b)), 1);
        assert_eq!(ts_count_es(&stream.es, true, None), 2);

        assert_eq!(
            ts_stream_find_es(&stream, &pmt_b).map(|e| e.fmt.category),
            Some(EsCategory::Audio)
        );

        let extracted = ts_stream_extract_es(&mut stream, &pmt_b).unwrap();
        assert_eq!(extracted.program_number, 2);
        assert!(ts_stream_find_es(&stream, &pmt_b).is_none());

        demux.pmt_es_count = 2;
        ts_stream_del(&mut demux, stream);
        assert_eq!(demux.pmt_es_count, 0);
    }

    #[test]
    fn si_and_psip_lifecycle() {
        let mut demux = TsDemuxContext::new();
        let mut si = ts_si_new(&mut demux);
        si.eit_pid = Some(0x12);
        si.tdt_pid = Some(0x14);
        si.cdt_pid = Some(0x29);
        ts_si_del(&mut demux, si);

        let mut pmt = ts_pmt_new(&mut demux);
        pmt.number = 5;
        let mut psip = ts_psip_new(&mut demux);
        let mut eas = ts_es_new(&pmt);
        eas.active_id = Some(99);
        psip.eas_es = Some(eas);
        psip.eit_pids = vec![0x1D00, 0x1D01];

        demux.pmt_es_count = 1;
        ts_psip_del(&mut demux, psip);

        assert_eq!(demux.released_pids, vec![0x12, 0x14, 0x29, 0x1D00, 0x1D01]);
        assert_eq!(demux.pmt_es_count, 0);
    }
}
