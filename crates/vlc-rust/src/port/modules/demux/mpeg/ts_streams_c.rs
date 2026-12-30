//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_streams.c`
//! (and corresponding internal declarations from `ts_streams.h` / `ts_streams_private.h`).
//!
//! Upstream copyright and license provenance:
//! Copyright (C) 2004-2016 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`) / GNU General Public License v2.0 or later (`GPL-2.0-or-later`).

use crate::prelude::*;

/// Invalid 90 kHz MPEG-TS timestamp sentinel (`TS_90KHZ_INVALID`).
pub const TS_90KHZ_INVALID: i64 = -1;

/// Null/invalid MPEG-TS PID value (`0x1FFF`).
pub const TS_INVALID_PID: i32 = 0x1FFF;

/// 90 kHz MPEG-TS clock value (`ts_90khz_t`).
pub type Ts90Khz = i64;

/// MPEG-TS packet identifier (`0..=0x1FFF`).
pub type TsPidId = u16;

/// Opaque program identity handle used to match `ts_pmt_t` pointers safely.
pub type TsProgramId = usize;

/// Opaque elementary-stream output identifier (`es_out_id_t *`).
pub type EsOutId = usize;

/// Opaque PSI section context handle (`ts_psi_context_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsPsiContext {
    pub id: usize,
}

/// Opaque DVB SI section context handle (`ts_si_context_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsSiContext {
    pub id: usize,
}

/// Opaque ATSC PSIP section context handle (`ts_psip_context_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsPsipContext {
    pub id: usize,
}

/// MPEG-4 Object Descriptor (`od_descriptor_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OdDescriptor {
    pub object_descriptor_id: u16,
    pub es_descriptors: Vec<u8>,
}

/// Releases an `OdDescriptor` (`ODFree`).
pub fn od_free(od: Option<OdDescriptor>) {
    drop(od);
}

/// Releases a chain of frames/blocks (`block_ChainRelease`).
pub fn block_chain_release(chain: &mut Vec<VlcFrame>) {
    chain.clear();
}

/// Elementary stream transport mode (`ts_transport_type_t`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Default)]
pub enum TsTransportType {
    #[default]
    Pes,
    Sections,
    Ignore,
}

/// Stream processor callbacks (`ts_stream_processor_t`).
pub trait TsStreamProcessor {
    fn reset(&mut self) {}
    fn push(&mut self, stream_id: u8, block: Option<VlcFrame>) -> Option<VlcFrame>;
    fn on_delete(&mut self) {}
}

/// Deletes a stream processor if present (`ts_stream_processor_Delete`).
pub fn ts_stream_processor_delete(proc_slot: &mut Option<Box<dyn TsStreamProcessor>>) {
    if let Some(mut p) = proc_slot.take() {
        p.on_delete();
    }
}

/// Resets a stream processor if present (`ts_stream_processor_Reset`).
pub fn ts_stream_processor_reset(proc_slot: Option<&mut dyn TsStreamProcessor>) {
    if let Some(p) = proc_slot {
        p.reset();
    }
}

/// Pushes a block through a stream processor if present (`ts_stream_processor_Push`).
pub fn ts_stream_processor_push(
    proc_slot: Option<&mut dyn TsStreamProcessor>,
    stream_id: u8,
    block: Option<VlcFrame>,
) -> Option<VlcFrame> {
    match proc_slot {
        Some(p) => p.push(stream_id, block),
        None => block,
    }
}

/// Chained section processor node (`ts_sections_processor_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsSectionsProcessor {
    pub pid: TsPidId,
    pub next: Option<Box<TsSectionsProcessor>>,
}

/// Deletes an entire chain of section processors (`ts_sections_processor_ChainDelete`).
pub fn ts_sections_processor_chain_delete(chain: &mut Option<Box<TsSectionsProcessor>>) {
    let mut cur = chain.take();
    while let Some(mut node) = cur {
        cur = node.next.take();
    }
}

/// Program entry held in `TsPat::programs` (corresponding to `ts_pid_t` with `u.p_pmt`).
#[derive(Debug, Clone, PartialEq)]
pub struct TsPatProgram {
    pub pid: TsPidId,
    pub pmt: Box<TsPmt>,
}

/// Program Association Table state (`ts_pat_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TsPat {
    pub ctx: TsPsiContext,
    pub version: i32,
    pub ts_id: i32,
    pub generated: bool,
    pub programs: Vec<TsPatProgram>,
}

/// PCR tracking state inside a PMT (`ts_pmt_t::pcr`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct TsPmtPcr {
    pub current: VlcTick,
    pub first: VlcTick,
    pub first_dts: VlcTick,
    pub pcr_offset: VlcTick,
    pub disable: bool,
    pub fix_done: bool,
}

impl Default for TsPmtPcr {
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

/// EIT event window inside a PMT (`ts_pmt_t::eit`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct TsPmtEit {
    pub event_start: i64,
    pub event_length: i64,
}

/// ARIB-specific metadata inside a PMT (`ts_pmt_t::arib`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct TsPmtArib {
    pub logo_id: i32,
    pub download_id: i32,
}

impl Default for TsPmtArib {
    fn default() -> Self {
        Self {
            logo_id: -1,
            download_id: -1,
        }
    }
}

/// MPEG-4 Object Descriptor container inside a PMT (`ts_pmt_t::od`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsPmtOd {
    pub version: i32,
    pub objects: Vec<OdDescriptor>,
}

impl Default for TsPmtOd {
    fn default() -> Self {
        Self {
            version: -1,
            objects: Vec::new(),
        }
    }
}

/// Program Map Table state (`ts_pmt_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TsPmt {
    pub program_id: TsProgramId,
    pub ctx: TsPsiContext,
    pub version: i32,
    pub number: i32,
    pub pid_pcr: i32,
    pub selected: bool,
    pub iod: Option<OdDescriptor>,
    pub od: TsPmtOd,
    pub e_streams: Vec<TsPidId>,
    pub atsc_si_basepid: Option<TsPidId>,
    pub si_sdt_pid: Option<TsPidId>,
    pub pcr: TsPmtPcr,
    pub eit: TsPmtEit,
    pub arib: TsPmtArib,
    pub last_dts: VlcTick,
    pub last_dts_byte: u64,
    pub last_dts_probed: bool,
}

/// Elementary stream format subset (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub group: i32,
    pub id: i32,
    pub extra: Vec<u8>,
    pub language: Option<String>,
    pub description: Option<String>,
}

impl Default for TsEsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Unknown,
            codec: VlcFourcc(0),
            group: 0,
            id: -1,
            extra: Vec::new(),
            language: None,
            description: None,
        }
    }
}

/// Initializes an elementary stream format (`es_format_Init`).
pub fn es_format_init(fmt: &mut TsEsFormat, category: EsCategory, codec: u32) {
    *fmt = TsEsFormat {
        category,
        codec: VlcFourcc(codec),
        ..TsEsFormat::default()
    };
}

/// Releases resources held by an elementary stream format (`es_format_Clean`).
pub fn es_format_clean(fmt: &mut TsEsFormat) {
    fmt.extra.clear();
    fmt.language = None;
    fmt.description = None;
    fmt.category = EsCategory::Unknown;
    fmt.codec = VlcFourcc(0);
    fmt.id = -1;
}

/// Elementary stream metadata identifiers (`ts_es_t::metadata`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct TsEsMetadata {
    pub service_id: u8,
    pub application_format_identifier: u32,
    pub format_identifier: u32,
}

/// MPEG-TS Elementary Stream descriptor (`ts_es_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsEs {
    pub program_id: TsProgramId,
    pub fmt: TsEsFormat,
    pub id: Option<EsOutId>,
    pub sl_es_id: u16,
    pub next_block_flags: i32,
    pub extraes: Option<Box<TsEs>>,
    pub next: Option<Box<TsEs>>,
    pub interlaced: bool,
    pub metadata: TsEsMetadata,
}

/// PES packet gathering state (`ts_stream_t::gather`).
#[derive(Debug, Clone, PartialEq)]
pub struct TsStreamGather {
    pub data_size: usize,
    pub gathered: usize,
    pub data: Vec<VlcFrame>,
    pub saved: [u8; 5],
    pub saved_len: usize,
    pub append_pcr: Ts90Khz,
    pub block_flags: u32,
}

impl Default for TsStreamGather {
    fn default() -> Self {
        Self {
            data_size: 0,
            gathered: 0,
            data: Vec::new(),
            saved: [0; 5],
            saved_len: 0,
            append_pcr: TS_90KHZ_INVALID,
            block_flags: 0,
        }
    }
}

/// Pre-PCR queued frames (`ts_stream_t::prepcr`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TsStreamPrepcr {
    pub blocks: Vec<VlcFrame>,
}

/// MPEG-TS elementary stream transport state (`ts_stream_t`).
pub struct TsStream {
    pub es: Option<Box<TsEs>>,
    pub stream_type: u8,
    pub transport: TsTransportType,
    pub gather: TsStreamGather,
    pub always_receive: bool,
    pub broken_pusi_conformance: bool,
    pub sections_proc: Option<Box<TsSectionsProcessor>>,
    pub proc: Option<Box<dyn TsStreamProcessor>>,
    pub prepcr: TsStreamPrepcr,
    pub last_dts: VlcTick,
}

/// DVB Service Information PID tracker (`ts_si_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsSi {
    pub ctx: TsSiContext,
    pub eitpid: Option<TsPidId>,
    pub tdtpid: Option<TsPidId>,
    pub cdtpid: Option<TsPidId>,
}

/// ATSC PSIP PID tracker (`ts_psip_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsPsip {
    pub ctx: TsPsipContext,
    pub eas_es: Option<Box<TsEs>>,
    pub eit: Vec<TsPidId>,
}

/// Host callbacks required by `ts_streams.c` to manage contexts, PIDs, and `es_out`.
pub trait TsDemuxHost {
    fn alloc_program_id(&mut self) -> TsProgramId;
    fn new_psi_context(&mut self) -> Option<TsPsiContext>;
    fn delete_psi_context(&mut self, ctx: TsPsiContext);
    fn new_si_context(&mut self) -> Option<TsSiContext>;
    fn delete_si_context(&mut self, ctx: TsSiContext);
    fn new_psip_context(&mut self) -> Option<TsPsipContext>;
    fn delete_psip_context(&mut self, ctx: TsPsipContext);
    fn pid_release(&mut self, pid: TsPidId);
    fn es_out_del_group(&mut self, group: i32);
    fn es_out_set_es_state(&mut self, id: EsOutId, enabled: bool);
    fn es_out_del(&mut self, id: EsOutId);
    fn dec_pmt_es_count(&mut self);
}

/// Default in-memory `TsDemuxHost` implementation recording lifecycle events.
#[derive(Debug, Default)]
pub struct DefaultTsDemuxHost {
    pub next_id: usize,
    pub pmt_es_count: usize,
    pub released_pids: Vec<TsPidId>,
    pub deleted_groups: Vec<i32>,
    pub es_state_changes: Vec<(EsOutId, bool)>,
    pub deleted_es: Vec<EsOutId>,
    pub deleted_psi_contexts: Vec<usize>,
    pub deleted_si_contexts: Vec<usize>,
    pub deleted_psip_contexts: Vec<usize>,
    pub fail_psi_alloc: bool,
    pub fail_si_alloc: bool,
    pub fail_psip_alloc: bool,
}

impl DefaultTsDemuxHost {
    pub fn new() -> Self {
        Self::default()
    }

    fn take_id(&mut self) -> usize {
        self.next_id += 1;
        self.next_id
    }
}

impl TsDemuxHost for DefaultTsDemuxHost {
    fn alloc_program_id(&mut self) -> TsProgramId {
        self.take_id()
    }

    fn new_psi_context(&mut self) -> Option<TsPsiContext> {
        if self.fail_psi_alloc {
            return None;
        }
        Some(TsPsiContext { id: self.take_id() })
    }

    fn delete_psi_context(&mut self, ctx: TsPsiContext) {
        self.deleted_psi_contexts.push(ctx.id);
    }

    fn new_si_context(&mut self) -> Option<TsSiContext> {
        if self.fail_si_alloc {
            return None;
        }
        Some(TsSiContext { id: self.take_id() })
    }

    fn delete_si_context(&mut self, ctx: TsSiContext) {
        self.deleted_si_contexts.push(ctx.id);
    }

    fn new_psip_context(&mut self) -> Option<TsPsipContext> {
        if self.fail_psip_alloc {
            return None;
        }
        Some(TsPsipContext { id: self.take_id() })
    }

    fn delete_psip_context(&mut self, ctx: TsPsipContext) {
        self.deleted_psip_contexts.push(ctx.id);
    }

    fn pid_release(&mut self, pid: TsPidId) {
        self.released_pids.push(pid);
    }

    fn es_out_del_group(&mut self, group: i32) {
        self.deleted_groups.push(group);
    }

    fn es_out_set_es_state(&mut self, id: EsOutId, enabled: bool) {
        self.es_state_changes.push((id, enabled));
    }

    fn es_out_del(&mut self, id: EsOutId) {
        self.deleted_es.push(id);
    }

    fn dec_pmt_es_count(&mut self) {
        self.pmt_es_count = self.pmt_es_count.saturating_sub(1);
    }
}

/// Allocates and initializes a new PAT descriptor (`ts_pat_New`).
pub fn ts_pat_new(demux: &mut dyn TsDemuxHost) -> Option<TsPat> {
    let ctx = demux.new_psi_context()?;
    Some(TsPat {
        ctx,
        version: -1,
        ts_id: -1,
        generated: false,
        programs: Vec::new(),
    })
}

/// Destroys a PAT descriptor and releases all referenced program PIDs (`ts_pat_Del`).
pub fn ts_pat_del(demux: &mut dyn TsDemuxHost, mut pat: TsPat) {
    demux.delete_psi_context(pat.ctx);
    for prog in pat.programs.drain(..) {
        demux.pid_release(prog.pid);
    }
}

/// Looks up a PMT by program number inside a PAT (`ts_pat_Get_pmt`).
///
/// Preserves upstream C loop semantics: if `programs` is non-empty and no entry
/// matches `number`, the last program's PMT is returned.
pub fn ts_pat_get_pmt(pat: &TsPat, number: u16) -> Option<&TsPmt> {
    let mut pmt: Option<&TsPmt> = None;
    for prog in &pat.programs {
        pmt = Some(&prog.pmt);
        if prog.pmt.number == number as i32 {
            break;
        }
    }
    pmt
}

/// Mutable counterpart of `ts_pat_get_pmt`.
pub fn ts_pat_get_pmt_mut(pat: &mut TsPat, number: u16) -> Option<&mut TsPmt> {
    let mut chosen: Option<usize> = None;
    for (idx, prog) in pat.programs.iter().enumerate() {
        chosen = Some(idx);
        if prog.pmt.number == number as i32 {
            break;
        }
    }
    chosen.map(|idx| &mut *pat.programs[idx].pmt)
}

/// Allocates and initializes a new PMT descriptor (`ts_pmt_New`).
pub fn ts_pmt_new(demux: &mut dyn TsDemuxHost) -> Option<TsPmt> {
    let ctx = demux.new_psi_context()?;
    let program_id = demux.alloc_program_id();
    Some(TsPmt {
        program_id,
        ctx,
        version: -1,
        number: -1,
        pid_pcr: TS_INVALID_PID,
        selected: false,
        iod: None,
        od: TsPmtOd::default(),
        e_streams: Vec::new(),
        atsc_si_basepid: None,
        si_sdt_pid: None,
        pcr: TsPmtPcr::default(),
        eit: TsPmtEit::default(),
        arib: TsPmtArib::default(),
        last_dts: VLC_TICK_INVALID,
        last_dts_byte: 0,
        last_dts_probed: false,
    })
}

/// Destroys a PMT descriptor, releasing elementary stream PIDs, SI PIDs,
/// OD descriptors, and notifying `es_out` (`ts_pmt_Del`).
pub fn ts_pmt_del(demux: &mut dyn TsDemuxHost, mut pmt: TsPmt) {
    demux.delete_psi_context(pmt.ctx);
    for pid in pmt.e_streams.drain(..) {
        demux.pid_release(pid);
    }
    if let Some(pid) = pmt.atsc_si_basepid.take() {
        demux.pid_release(pid);
    }
    if let Some(pid) = pmt.si_sdt_pid.take() {
        demux.pid_release(pid);
    }
    od_free(pmt.iod.take());
    for obj in pmt.od.objects.drain(..) {
        od_free(Some(obj));
    }
    if pmt.number > -1 {
        demux.es_out_del_group(pmt.number);
    }
}

/// Allocates and initializes a `TsEs` bound to `program` (`ts_es_New`).
pub fn ts_es_new(program: &TsPmt) -> Box<TsEs> {
    let mut fmt = TsEsFormat::default();
    es_format_init(&mut fmt, EsCategory::Unknown, 0);
    fmt.group = program.number;
    Box::new(TsEs {
        program_id: program.program_id,
        fmt,
        id: None,
        sl_es_id: 0,
        next_block_flags: 0,
        extraes: None,
        next: None,
        interlaced: false,
        metadata: TsEsMetadata::default(),
    })
}

fn ts_pes_es_clean(demux: &mut dyn TsDemuxHost, es: &mut TsEs) {
    if let Some(es_id) = es.id.take() {
        // Ensure we don't wait for overlap hacks #14257
        demux.es_out_set_es_state(es_id, false);
        demux.es_out_del(es_id);
        demux.dec_pmt_es_count();
    }
    es_format_clean(&mut es.fmt);
}

/// Adds an ES node to either the main ES chain or `extraes` (`ts_stream_Add_es`).
pub fn ts_stream_add_es(pes: &mut TsStream, mut es: Box<TsEs>, extra: bool) {
    let head = if extra && pes.es.is_some() {
        &mut pes.es.as_mut().expect("checked is_some").extraes
    } else {
        &mut pes.es
    };
    if let Some(first) = head.as_mut() {
        es.next = first.next.take();
        first.next = Some(es);
    } else {
        *head = Some(es);
    }
}

/// Finds the first ES belonging to `pmt` in `pes` (`ts_stream_Find_es`).
pub fn ts_stream_find_es<'a>(pes: &'a TsStream, pmt: &TsPmt) -> Option<&'a TsEs> {
    let mut cur = pes.es.as_deref();
    while let Some(es) = cur {
        if es.program_id == pmt.program_id {
            return Some(es);
        }
        cur = es.next.as_deref();
    }
    None
}

/// Unlinks and returns the first ES belonging to `pmt` from `pes` (`ts_stream_Extract_es`).
pub fn ts_stream_extract_es(pes: &mut TsStream, pmt: &TsPmt) -> Option<Box<TsEs>> {
    let target_id = pmt.program_id;
    let mut cur = &mut pes.es;
    loop {
        let matched = match cur.as_ref() {
            None => return None,
            Some(es) => es.program_id == target_id,
        };
        if matched {
            let mut extracted = cur.take()?;
            *cur = extracted.next.take();
            return Some(extracted);
        }
        cur = match cur.as_mut() {
            Some(es) => &mut es.next,
            None => return None,
        };
    }
}

/// Counts ES nodes (recursing into `extraes`) matching `active` or `pmt` (`ts_Count_es`).
pub fn ts_count_es(mut es: Option<&TsEs>, active: bool, pmt: Option<&TsPmt>) -> usize {
    let mut count = 0usize;
    while let Some(node) = es {
        if active {
            if node.id.is_some() {
                count += 1;
            }
        } else if pmt.map_or(true, |p| p.program_id == node.program_id) {
            count += 1;
        }
        count += ts_count_es(node.extraes.as_deref(), active, pmt);
        es = node.next.as_deref();
    }
    count
}

fn ts_pes_chain_delete_es(demux: &mut dyn TsDemuxHost, mut head: Option<Box<TsEs>>) {
    while let Some(mut es) = head {
        let next = es.next.take();
        ts_pes_chain_delete_es(demux, es.extraes.take());
        ts_pes_es_clean(demux, &mut es);
        head = next;
    }
}

/// Allocates and initializes a `TsStream` for `program` (`ts_stream_New`).
pub fn ts_stream_new(_demux: &mut dyn TsDemuxHost, program: &TsPmt) -> TsStream {
    let es = ts_es_new(program);
    TsStream {
        es: Some(es),
        stream_type: 0,
        transport: TsTransportType::Pes,
        gather: TsStreamGather::default(),
        always_receive: false,
        broken_pusi_conformance: false,
        sections_proc: None,
        proc: None,
        prepcr: TsStreamPrepcr::default(),
        last_dts: VLC_TICK_INVALID,
    }
}

/// Destroys a `TsStream` and all attached ES chains, buffers, and processors (`ts_stream_Del`).
pub fn ts_stream_del(demux: &mut dyn TsDemuxHost, mut pes: TsStream) {
    ts_pes_chain_delete_es(demux, pes.es.take());
    block_chain_release(&mut pes.gather.data);
    ts_sections_processor_chain_delete(&mut pes.sections_proc);
    ts_stream_processor_delete(&mut pes.proc);
    block_chain_release(&mut pes.prepcr.blocks);
}

/// Allocates and initializes a DVB SI tracker (`ts_si_New`).
pub fn ts_si_new(demux: &mut dyn TsDemuxHost) -> Option<TsSi> {
    let ctx = demux.new_si_context()?;
    Some(TsSi {
        ctx,
        eitpid: None,
        tdtpid: None,
        cdtpid: None,
    })
}

/// Destroys a DVB SI tracker and releases its PIDs (`ts_si_Del`).
pub fn ts_si_del(demux: &mut dyn TsDemuxHost, mut si: TsSi) {
    demux.delete_si_context(si.ctx);
    if let Some(pid) = si.eitpid.take() {
        demux.pid_release(pid);
    }
    if let Some(pid) = si.tdtpid.take() {
        demux.pid_release(pid);
    }
    if let Some(pid) = si.cdtpid.take() {
        demux.pid_release(pid);
    }
}

/// Allocates and initializes an ATSC PSIP tracker (`ts_psip_New`).
pub fn ts_psip_new(demux: &mut dyn TsDemuxHost) -> Option<TsPsip> {
    let ctx = demux.new_psip_context()?;
    Some(TsPsip {
        ctx,
        eas_es: None,
        eit: Vec::new(),
    })
}

/// Destroys an ATSC PSIP tracker, cleaning EAS ES and releasing EIT PIDs (`ts_psip_Del`).
pub fn ts_psip_del(demux: &mut dyn TsDemuxHost, mut psip: TsPsip) {
    demux.delete_psip_context(psip.ctx);
    ts_pes_chain_delete_es(demux, psip.eas_es.take());
    for pid in psip.eit.drain(..) {
        demux.pid_release(pid);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    struct DummyProcessor {
        deleted: Rc<Cell<bool>>,
    }

    impl TsStreamProcessor for DummyProcessor {
        fn push(&mut self, _stream_id: u8, block: Option<VlcFrame>) -> Option<VlcFrame> {
            block
        }

        fn on_delete(&mut self) {
            self.deleted.set(true);
        }
    }

    #[test]
    fn pat_and_pmt_lifecycle_and_lookup() {
        let mut host = DefaultTsDemuxHost::new();

        host.fail_psi_alloc = true;
        assert!(ts_pat_new(&mut host).is_none());
        assert!(ts_pmt_new(&mut host).is_none());
        host.fail_psi_alloc = false;

        let mut pat = ts_pat_new(&mut host).expect("pat");
        assert_eq!(pat.version, -1);
        assert_eq!(pat.ts_id, -1);
        assert!(!pat.generated);
        assert!(ts_pat_get_pmt(&pat, 1).is_none());

        let mut pmt1 = ts_pmt_new(&mut host).expect("pmt1");
        assert_eq!(pmt1.pid_pcr, TS_INVALID_PID);
        assert_eq!(pmt1.pcr.current, VLC_TICK_INVALID);
        assert_eq!(pmt1.pcr.pcr_offset, -1);
        assert_eq!(pmt1.arib.logo_id, -1);
        assert_eq!(pmt1.arib.download_id, -1);
        pmt1.number = 101;
        pmt1.e_streams.push(0x0100);
        pmt1.atsc_si_basepid = Some(0x1FFB);
        pmt1.si_sdt_pid = Some(0x0011);

        let mut pmt2 = ts_pmt_new(&mut host).expect("pmt2");
        pmt2.number = 202;

        pat.programs.push(TsPatProgram {
            pid: 0x0020,
            pmt: Box::new(pmt1.clone()),
        });
        pat.programs.push(TsPatProgram {
            pid: 0x0030,
            pmt: Box::new(pmt2),
        });

        assert_eq!(ts_pat_get_pmt(&pat, 101).unwrap().number, 101);
        assert_eq!(ts_pat_get_pmt(&pat, 202).unwrap().number, 202);
        // Unmatched lookup returns last program in upstream C loop
        assert_eq!(ts_pat_get_pmt(&pat, 999).unwrap().number, 202);

        ts_pmt_del(&mut host, pmt1);
        assert_eq!(host.released_pids, vec![0x0100, 0x1FFB, 0x0011]);
        assert_eq!(host.deleted_groups, vec![101]);

        ts_pat_del(&mut host, pat);
        assert_eq!(host.released_pids, vec![0x0100, 0x1FFB, 0x0011, 0x0020, 0x0030]);
        assert_eq!(host.deleted_psi_contexts.len(), 2);
    }

    #[test]
    fn es_list_add_find_extract_and_count() {
        let mut host = DefaultTsDemuxHost::new();
        let mut pmt_a = ts_pmt_new(&mut host).unwrap();
        pmt_a.number = 1;
        let mut pmt_b = ts_pmt_new(&mut host).unwrap();
        pmt_b.number = 2;

        let mut stream = ts_stream_new(&mut host, &pmt_a);
        assert_eq!(stream.transport, TsTransportType::Pes);
        assert_eq!(stream.gather.append_pcr, TS_90KHZ_INVALID);
        assert_eq!(stream.last_dts, VLC_TICK_INVALID);
        assert_eq!(stream.es.as_ref().unwrap().fmt.group, 1);

        let mut es_b = ts_es_new(&pmt_b);
        es_b.id = Some(42);
        ts_stream_add_es(&mut stream, es_b, false);

        let mut extra = ts_es_new(&pmt_a);
        extra.id = Some(7);
        ts_stream_add_es(&mut stream, extra, true);

        assert_eq!(ts_count_es(stream.es.as_deref(), false, None), 3);
        assert_eq!(ts_count_es(stream.es.as_deref(), false, Some(&pmt_a)), 2);
        assert_eq!(ts_count_es(stream.es.as_deref(), false, Some(&pmt_b)), 1);
        assert_eq!(ts_count_es(stream.es.as_deref(), true, None), 2);

        assert_eq!(ts_stream_find_es(&stream, &pmt_b).unwrap().id, Some(42));
        let extracted = ts_stream_extract_es(&mut stream, &pmt_b).expect("extracted es_b");
        assert_eq!(extracted.id, Some(42));
        assert!(extracted.next.is_none());
        assert!(ts_stream_find_es(&stream, &pmt_b).is_none());
        assert_eq!(ts_count_es(stream.es.as_deref(), false, None), 2);
    }

    #[test]
    fn stream_del_cleans_active_es_and_processors() {
        let mut host = DefaultTsDemuxHost::new();
        host.pmt_es_count = 3;
        let mut pmt = ts_pmt_new(&mut host).unwrap();
        pmt.number = 5;

        let mut stream = ts_stream_new(&mut host, &pmt);
        stream.es.as_mut().unwrap().id = Some(10);

        let mut extra = ts_es_new(&pmt);
        extra.id = Some(11);
        ts_stream_add_es(&mut stream, extra, true);

        stream.gather.data.push(VlcFrame::new(vec![1, 2, 3]));
        stream.prepcr.blocks.push(VlcFrame::new(vec![4, 5]));
        stream.sections_proc = Some(Box::new(TsSectionsProcessor {
            pid: 0x0012,
            next: Some(Box::new(TsSectionsProcessor {
                pid: 0x0014,
                next: None,
            })),
        }));

        let proc_deleted = Rc::new(Cell::new(false));
        stream.proc = Some(Box::new(DummyProcessor {
            deleted: Rc::clone(&proc_deleted),
        }));

        ts_stream_del(&mut host, stream);
        assert!(proc_deleted.get());
        assert_eq!(host.pmt_es_count, 1);
        assert_eq!(host.es_state_changes, vec![(11, false), (10, false)]);
        assert_eq!(host.deleted_es, vec![11, 10]);
    }

    #[test]
    fn si_and_psip_lifecycle() {
        let mut host = DefaultTsDemuxHost::new();

        host.fail_si_alloc = true;
        assert!(ts_si_new(&mut host).is_none());
        host.fail_si_alloc = false;

        let mut si = ts_si_new(&mut host).expect("si");
        si.eitpid = Some(0x0012);
        si.tdtpid = Some(0x0014);
        si.cdtpid = Some(0x0029);
        ts_si_del(&mut host, si);
        assert_eq!(host.deleted_si_contexts.len(), 1);
        assert_eq!(host.released_pids, vec![0x0012, 0x0014, 0x0029]);

        host.fail_psip_alloc = true;
        assert!(ts_psip_new(&mut host).is_none());
        host.fail_psip_alloc = false;

        let pmt = ts_pmt_new(&mut host).unwrap();
        let mut eas = ts_es_new(&pmt);
        eas.id = Some(99);
        host.pmt_es_count = 1;

        let mut psip = ts_psip_new(&mut host).expect("psip");
        psip.eas_es = Some(eas);
        psip.eit = vec![0x1D00, 0x1D01];
        ts_psip_del(&mut host, psip);

        assert_eq!(host.deleted_psip_contexts.len(), 1);
        assert_eq!(host.deleted_es, vec![99]);
        assert_eq!(host.pmt_es_count, 0);
        assert_eq!(
            host.released_pids,
            vec![0x0012, 0x0014, 0x0029, 0x1D00, 0x1D01]
        );
    }
}
