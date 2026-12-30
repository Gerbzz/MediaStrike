//! Pure-Rust port of VLC's MPEG Transport Stream demuxer (`modules/demux/mpeg/ts.c`).
//!
//! Upstream provenance: `videolan/vlc` — `modules/demux/mpeg/ts.c`
//! Copyright (C) 2004-2016 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>, Jean-Paul Saman <jpsaman@m2x.nl>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

/// Standard MPEG-TS packet sizes (bytes).
pub const TS_PACKET_SIZE_188: usize = 188;
pub const TS_PACKET_SIZE_192: usize = 192;
pub const TS_PACKET_SIZE_204: usize = 204;
pub const TS_PACKET_SIZE_MAX: usize = 204;
pub const TS_HEADER_SIZE: usize = 4;

/// Topfield PVR header size (bytes).
pub const TOPFIELD_HEADER_SIZE: usize = 3712;

/// Probe chunk and limit constants.
pub const PROBE_CHUNK_COUNT: usize = 500;
pub const PROBE_MAX: usize = PROBE_CHUNK_COUNT * 10;

/// Special PID and PMT constants.
pub const TS_USER_PMT_NUMBER: u16 = 0;
pub const TS_PSI_PAT_PID: u16 = 0x00;
pub const TS_NULL_PID: u16 = 0x1FFF;
pub const MIN_ES_PID: u16 = 4;
pub const MAX_ES_PID: u16 = 8190;
pub const PREVPKTKEEPBYTES: usize = 16;

/// 90 kHz MPEG timestamp constants.
pub type Ts90kHz = i64;
pub const TS_90KHZ_INVALID: Ts90kHz = -1;

/// MPEG-2 PES stream ID constants (`modules/demux/mpeg/pes.h`).
pub const STREAM_ID_PROGRAM_STREAM_MAP: u8 = 0xBC;
pub const STREAM_ID_PRIVATE_STREAM_1: u8 = 0xBD;
pub const STREAM_ID_PADDING: u8 = 0xBE;
pub const STREAM_ID_PRIVATE_STREAM_2: u8 = 0xBF;
pub const STREAM_ID_AUDIO_STREAM_0: u8 = 0xC0;
pub const STREAM_ID_VIDEO_STREAM_0: u8 = 0xE0;
pub const STREAM_ID_ECM: u8 = 0xF0;
pub const STREAM_ID_EMM: u8 = 0xF1;
pub const STREAM_ID_DSM_CC: u8 = 0xF2;
pub const STREAM_ID_H222_1_TYPE_E: u8 = 0xF8;
pub const STREAM_ID_METADATA_STREAM: u8 = 0xFC;
pub const STREAM_ID_EXTENDED_STREAM_ID: u8 = 0xFD;
pub const STREAM_ID_PROGRAM_STREAM_DIRECTORY: u8 = 0xFF;

/// Block/frame flags mirrored from VLC `vlc_block.h`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 1 << 0;
pub const BLOCK_FLAG_CORRUPTED: u32 = 1 << 2;
pub const BLOCK_FLAG_PREROLL: u32 = 1 << 4;
pub const BLOCK_FLAG_AU_END: u32 = 1 << 10;
pub const BLOCK_FLAG_SCRAMBLED: u32 = 1 << 11;
pub const BLOCK_FLAG_PRIVATE_SHIFT: u32 = 24;
pub const BLOCK_FLAG_PRIVATE_MASK: u32 = 0xFF << BLOCK_FLAG_PRIVATE_SHIFT;
pub const BLOCK_FLAG_PRIVATE_SOURCE_RANDOM_ACCESS: u32 = 1 << (BLOCK_FLAG_PRIVATE_SHIFT + 0);
pub const BLOCK_FLAG_PRIVATE_PACKET_LOSS: u32 = 1 << (BLOCK_FLAG_PRIVATE_SHIFT + 1);

/// PID status flags (`ts_pid_t::i_flags`).
pub const FLAG_NONE: u8 = 0;
pub const FLAG_SEEN: u8 = 1;
pub const FLAG_SCRAMBLED: u8 = 2;
pub const FLAG_FILTERED: u8 = 4;

/// Supported digital TV standard names matching `ts_standards_list`.
pub const TS_STANDARDS_LIST: &[&str] = &["auto", "mpeg", "dvb", "arib", "atsc", "tdmb"];
pub const TS_STANDARDS_LIST_TEXT: &[&str] = &["Auto", "MPEG", "DVB", "ARIB", "ATSC", "T-DMB"];

/// Codec FourCCs used by `ts.c`.
pub const VLC_CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
pub const VLC_CODEC_TELETEXT: VlcFourcc = VlcFourcc::from_bytes(*b"telx");
pub const VLC_CODEC_ARIB_A: VlcFourcc = VlcFourcc::from_bytes(*b"arba");
pub const VLC_CODEC_ARIB_C: VlcFourcc = VlcFourcc::from_bytes(*b"arbc");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_JPEG2000: VlcFourcc = VlcFourcc::from_bytes(*b"JP2K");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"vc-1");
pub const VLC_FOURCC_A52B: VlcFourcc = VlcFourcc::from_bytes(*b"a52b");
pub const VLC_FOURCC_DTSB: VlcFourcc = VlcFourcc::from_bytes(*b"dtsb");
pub const VLC_FOURCC_LPCB: VlcFourcc = VlcFourcc::from_bytes(*b"lpcb");
pub const VLC_FOURCC_SPUB: VlcFourcc = VlcFourcc::from_bytes(*b"spub");
pub const VLC_FOURCC_SDDB: VlcFourcc = VlcFourcc::from_bytes(*b"sddb");

/// Convert a 90 kHz timestamp delta to VLC ticks (`FROM_SCALE_NZ`).
#[inline]
pub const fn from_scale_nz(x: Ts90kHz) -> VlcTick {
    (x * 100) / 9
}

/// Convert a VLC tick delta to 90 kHz (`TO_SCALE_NZ`).
#[inline]
pub const fn to_scale_nz(x: VlcTick) -> Ts90kHz {
    (x * 9) / 100
}

/// Convert an absolute 90 kHz timestamp to `VlcTick` (`FROM_SCALE`).
#[inline]
pub const fn from_scale(x: Ts90kHz) -> VlcTick {
    VLC_TICK_0 + from_scale_nz(x)
}

/// Convert an absolute `VlcTick` to 90 kHz (`TO_SCALE`).
#[inline]
pub const fn to_scale(x: VlcTick) -> Ts90kHz {
    to_scale_nz(x - VLC_TICK_0)
}

pub const TS_33BITS_ROLL_NZ: VlcTick = from_scale_nz(0x1_FFFF_FFFF);
pub const TS_33BITS_HALF_ROLL_NZ: VlcTick = from_scale_nz(0x0_FFFF_FFFF);

/// Handle 33-bit PCR/PTS/DTS wrap-around (`TimeStampWrapAround`).
#[inline]
pub fn timestamp_wrap_around(past_pcr: VlcTick, mut time: VlcTick) -> VlcTick {
    if past_pcr == VLC_TICK_INVALID || time >= past_pcr {
        return time;
    }
    let delta = past_pcr - time;
    if delta >= TS_33BITS_HALF_ROLL_NZ {
        let rolls = (delta + TS_33BITS_ROLL_NZ - 1) / TS_33BITS_ROLL_NZ;
        time += rolls * TS_33BITS_ROLL_NZ;
    }
    time
}

/// Convert a sample count at sample rate `rate` to `VlcTick` (`vlc_tick_from_samples`).
#[inline]
pub fn vlc_tick_from_samples(samples: i64, rate: i64) -> VlcTick {
    if rate <= 0 {
        return 0;
    }
    (samples.saturating_mul(CLOCK_FREQ)) / rate
}

/// Read big-endian `u16` from slice (`GetWBE`).
#[inline]
pub fn get_wbe(buf: &[u8]) -> u16 {
    u16::from_be_bytes([buf[0], buf[1]])
}

/// Digital TV standard (`ts_standards_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsStandard {
    #[default]
    Auto = 0,
    Mpeg,
    Dvb,
    Arib,
    Atsc,
    Tdmb,
}

impl TsStandard {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "auto" => Some(Self::Auto),
            "mpeg" => Some(Self::Mpeg),
            "dvb" => Some(Self::Dvb),
            "arib" => Some(Self::Arib),
            "atsc" => Some(Self::Atsc),
            "tdmb" => Some(Self::Tdmb),
            _ => None,
        }
    }
}

/// PID classification (`ts_pid_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsPidType {
    #[default]
    Free = 0,
    Cat,
    Pat,
    Pmt,
    Stream,
    Si,
    Psip,
}

/// Transport payload encoding (`ts_transport_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsTransportType {
    #[default]
    Pes,
    Sections,
    Ignore,
}

/// Delayed ES creation state.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EsCreationMode {
    DelayEs,
    #[default]
    CreateEs,
}

/// Program selection mode.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProgramSelType {
    #[default]
    AutoDefault,
    List,
    All,
}

/// Missing PAT recovery state.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PatFixStatus {
    #[default]
    Waiting = 0,
    Missing,
    FixTried,
}

/// PVR / Topfield info (`vdr_info_t`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VdrInfo {
    pub service: i32,
}

/// ES format descriptor subset used by `ts.c`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TsEsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub extra: Vec<u8>,
}

/// Parsed PES header (`ts_pes_header_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TsPesHeader {
    pub dts: Ts90kHz,
    pub pts: Ts90kHz,
    pub stream_id: u8,
    pub scrambling: bool,
    pub size: usize,
}

impl Default for TsPesHeader {
    fn default() -> Self {
        Self {
            dts: TS_90KHZ_INVALID,
            pts: TS_90KHZ_INVALID,
            stream_id: 0,
            scrambling: false,
            size: 0,
        }
    }
}

/// Decode 33-bit MPEG-2 PTS/DTS (`GetPESTimestamp`).
#[inline]
pub fn get_pes_timestamp(data: &[u8]) -> Ts90kHz {
    (((data[0] & 0x0e) as Ts90kHz) << 29)
        | ((data[1] as Ts90kHz) << 22)
        | (((data[2] & 0xfe) as Ts90kHz) << 14)
        | ((data[3] as Ts90kHz) << 7)
        | ((data[4] as Ts90kHz) >> 1)
}

/// Validate marker bits and extract PES timestamp (`ExtractPESTimestamp`).
#[inline]
pub fn extract_pes_timestamp(data: &[u8], flags: u8) -> Option<Ts90kHz> {
    if data.len() < 5 {
        return None;
    }
    if (data[0] & 0xC1) != 0x01
        || (data[2] & 0x01) != 0x01
        || (data[4] & 0x01) != 0x01
        || (data[0] & 0x30) == 0
        || (data[0] >> 5) > flags
    {
        return None;
    }
    Some(get_pes_timestamp(data))
}

/// Parse a PES header (`ParsePESHeader`).
pub fn parse_pes_header(header: &[u8]) -> VlcResult<TsPesHeader> {
    if header.len() < 9 {
        return Err(VlcError::Generic("PES header too short".to_string()));
    }
    if header[0] != 0 || header[1] != 0 || header[2] != 1 {
        return Err(VlcError::Generic("invalid PES start code".to_string()));
    }

    let mut h = TsPesHeader {
        stream_id: header[3],
        ..TsPesHeader::default()
    };

    let skip: usize;
    match header[3] {
        STREAM_ID_PROGRAM_STREAM_MAP
        | STREAM_ID_PADDING
        | STREAM_ID_PRIVATE_STREAM_2
        | STREAM_ID_ECM
        | STREAM_ID_EMM
        | STREAM_ID_PROGRAM_STREAM_DIRECTORY
        | STREAM_ID_DSM_CC
        | STREAM_ID_H222_1_TYPE_E => {
            skip = 6;
            h.scrambling = false;
        }
        _ => {
            if (header[6] & 0xC0) == 0x80 {
                // MPEG-2 PES
                skip = header[8] as usize + 9;
                h.scrambling = (header[6] & 0x30) != 0;
                if (header[7] & 0x80) != 0 {
                    if header.len() >= 9 + 5 {
                        if let Some(pts) = extract_pes_timestamp(&header[9..], header[7] >> 6) {
                            h.pts = pts;
                        }
                    }
                    if (header[7] & 0x40) != 0 && header.len() >= 14 + 5 {
                        if let Some(dts) = extract_pes_timestamp(&header[14..], 0x01) {
                            h.dts = dts;
                        }
                    }
                }
            } else {
                // MPEG-1 PES fallback
                let mut cur = 6usize;
                h.scrambling = false;
                while cur < 23 && header[cur] == 0xff {
                    cur += 1;
                    if header.len() < cur + 1 {
                        return Err(VlcError::Generic("truncated MPEG-1 PES stuffing".to_string()));
                    }
                }
                if cur == 23 {
                    return Err(VlcError::Generic("too much MPEG-1 stuffing".to_string()));
                }
                if (header[cur] & 0xC0) == 0x40 {
                    cur += 2;
                }
                if header.len() < cur + 1 {
                    return Err(VlcError::Generic("truncated MPEG-1 PES header".to_string()));
                }
                if (header[cur] & 0x20) != 0 {
                    if header.len() >= cur + 5 {
                        if let Some(pts) = extract_pes_timestamp(&header[cur..], header[cur] >> 4) {
                            h.pts = pts;
                        }
                    }
                    if (header[cur] & 0x10) != 0 && header.len() >= cur + 10 {
                        if let Some(dts) = extract_pes_timestamp(&header[cur + 5..], 0x01) {
                            h.dts = dts;
                        }
                        cur += 10;
                    } else {
                        cur += 5;
                    }
                } else {
                    if header[cur] != 0x0F {
                        return Err(VlcError::Generic("invalid MPEG-1 PES marker".to_string()));
                    }
                    cur += 1;
                }
                skip = cur;
            }
        }
    }

    h.size = skip;
    Ok(h)
}

/// Extract PID from a TS packet buffer (`PIDGet`).
#[inline]
pub fn pid_get(pkt: &[u8]) -> u16 {
    (((pkt[1] & 0x1f) as u16) << 8) | (pkt[2] as u16)
}

/// Compute TS header + adaptation field byte count (`PKTHeaderAndAFSize`).
#[inline]
pub fn pkt_header_and_af_size(pkt: &[u8]) -> usize {
    let mut size = 4usize;
    if (pkt[3] & 0x20) != 0 && pkt.len() > 4 {
        size += 1 + (pkt[4] as usize).min(182);
    }
    size
}

/// Extract 33-bit PCR from TS packet adaptation field (`GetPCR`).
pub fn get_pcr(pkt: &[u8]) -> Ts90kHz {
    if pkt.len() < 12 {
        return TS_90KHZ_INVALID;
    }
    let adaptation = pkt[3] & 0x30;
    if ((adaptation == 0x30 && pkt[4] <= 182) || (adaptation == 0x20 && pkt[4] == 183))
        && pkt[4] >= 7
        && (pkt[5] & 0x10) != 0
    {
        ((pkt[6] as Ts90kHz) << 25)
            | ((pkt[7] as Ts90kHz) << 17)
            | ((pkt[8] as Ts90kHz) << 9)
            | ((pkt[9] as Ts90kHz) << 1)
            | ((pkt[10] as Ts90kHz) >> 7)
    } else {
        TS_90KHZ_INVALID
    }
}

/// MPEG-4 SL descriptor subset for `SUBT` streams.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mpeg4Descriptor {
    pub es_id: u16,
    pub dec_config_extra: Vec<u8>,
}

/// PCR state for a PMT (`ts_pmt_t::pcr`).
#[derive(Debug, Clone, PartialEq, Eq)]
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

/// EIT current event timing (`ts_pmt_t::eit`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct TsEitInfo {
    pub event_start: i64,
    pub event_length: i64,
}

/// ARIB metadata (`ts_pmt_t::arib`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct TsAribInfo {
    pub logo_id: i32,
    pub download_id: i32,
}

impl Default for TsAribInfo {
    fn default() -> Self {
        Self {
            logo_id: -1,
            download_id: -1,
        }
    }
}

/// Program Map Table (`ts_pmt_t`).
#[derive(Debug, Clone)]
pub struct TsPmt {
    pub version: i32,
    pub number: u16,
    pub pid_pcr: u16,
    pub selected: bool,
    pub e_streams: Vec<u16>,
    pub mpeg4_descs: Vec<Mpeg4Descriptor>,
    pub pcr: TsPcrState,
    pub eit: TsEitInfo,
    pub last_dts: VlcTick,
    pub last_dts_byte: u64,
    pub last_dts_probed: bool,
    pub arib: TsAribInfo,
}

impl TsPmt {
    pub fn new(number: u16) -> Self {
        Self {
            version: -1,
            number,
            pid_pcr: TS_NULL_PID,
            selected: false,
            e_streams: Vec::new(),
            mpeg4_descs: Vec::new(),
            pcr: TsPcrState::default(),
            eit: TsEitInfo::default(),
            last_dts: VLC_TICK_INVALID,
            last_dts_byte: 0,
            last_dts_probed: false,
            arib: TsAribInfo::default(),
        }
    }

    pub fn find_mpeg4_desc(&self, es_id: u16) -> Option<&Mpeg4Descriptor> {
        self.mpeg4_descs.iter().find(|d| d.es_id == es_id)
    }
}

/// Program Association Table (`ts_pat_t`).
#[derive(Debug, Clone, Default)]
pub struct TsPat {
    pub version: i32,
    pub ts_id: i32,
    pub generated: bool,
    /// PIDs of PMT programs.
    pub programs: Vec<u16>,
}

/// Elementary stream node (`ts_es_t`).
#[derive(Debug, Clone)]
pub struct TsEs {
    pub program_pid: u16,
    pub program_number: u16,
    pub fmt: TsEsFormat,
    /// Handle registered in `TsEsOut` when created.
    pub id: Option<usize>,
    pub sl_es_id: u16,
    pub next_block_flags: u32,
    pub extra_es: Vec<TsEs>,
    pub interlaced: bool,
}

impl TsEs {
    pub fn new(program_pid: u16, program_number: u16, fmt: TsEsFormat) -> Self {
        Self {
            program_pid,
            program_number,
            fmt,
            id: None,
            sl_es_id: 0,
            next_block_flags: 0,
            extra_es: Vec::new(),
            interlaced: false,
        }
    }
}

/// PES gathering buffer (`ts_stream_t::gather`).
#[derive(Debug, Clone, Default)]
pub struct TsStreamGather {
    pub data_size: usize,
    pub gathered: usize,
    pub chunks: Vec<VlcFrame>,
    pub saved: Vec<u8>,
    pub append_pcr: Ts90kHz,
    pub block_flags: u32,
}

/// Optional stream processor hook (`ts_stream_processor_t`).
pub trait TsStreamProcessor {
    fn reset(&mut self);
    fn push(&mut self, stream_id: u8, frame: VlcFrame) -> Vec<VlcFrame>;
}

/// Optional section processor hook (`ts_sections_processor_t`).
pub trait TsSectionsProcessor {
    fn reset(&mut self);
    fn push(&mut self, pkt: &[u8]);
}

/// Elementary stream PID state (`ts_stream_t`).
pub struct TsStream {
    pub es_list: Vec<TsEs>,
    pub stream_type: u8,
    pub transport: TsTransportType,
    pub gather: TsStreamGather,
    pub always_receive: bool,
    pub broken_pusi_conformance: bool,
    pub sections_proc: Option<Box<dyn TsSectionsProcessor>>,
    pub proc_hook: Option<Box<dyn TsStreamProcessor>>,
    pub prepcr: Vec<VlcFrame>,
    pub last_dts: VlcTick,
}

impl Default for TsStream {
    fn default() -> Self {
        Self {
            es_list: Vec::new(),
            stream_type: 0,
            transport: TsTransportType::Pes,
            gather: TsStreamGather::default(),
            always_receive: false,
            broken_pusi_conformance: false,
            sections_proc: None,
            proc_hook: None,
            prepcr: Vec::new(),
            last_dts: VLC_TICK_INVALID,
        }
    }
}

/// Probing stats per PID (`ts_pid_t::probed`).
#[derive(Debug, Clone, Default)]
pub struct TsPidProbed {
    pub fourcc: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub cat: EsCategory,
    pub dts_count: i32,
    pub pcr_count: i32,
    pub stream_id: u8,
}

/// Payload variant for `TsPid` (replacing the C `union u`).
pub enum TsPidPayload {
    None,
    Pat(TsPat),
    Pmt(TsPmt),
    Stream(TsStream),
    Si,
    Psip,
}

/// Transport Stream PID state (`ts_pid_t`).
pub struct TsPid {
    pub pid: u16,
    pub flags: u8,
    pub cc: u8,
    pub dup: u8,
    pub pid_type: TsPidType,
    pub prev_pkt_bytes: [u8; PREVPKTKEEPBYTES],
    pub scramble_counter: u8,
    pub refcount: u16,
    pub payload: TsPidPayload,
    pub probed: TsPidProbed,
}

impl TsPid {
    pub fn new(pid: u16) -> Self {
        Self {
            pid,
            flags: FLAG_NONE,
            cc: 0xff,
            dup: 0,
            pid_type: if pid == TS_PSI_PAT_PID {
                TsPidType::Pat
            } else {
                TsPidType::Free
            },
            prev_pkt_bytes: [0u8; PREVPKTKEEPBYTES],
            scramble_counter: 0,
            refcount: 0,
            payload: if pid == TS_PSI_PAT_PID {
                TsPidPayload::Pat(TsPat::default())
            } else {
                TsPidPayload::None
            },
            probed: TsPidProbed::default(),
        }
    }

    #[inline]
    pub fn is_seen(&self) -> bool {
        (self.flags & FLAG_SEEN) != 0
    }

    #[inline]
    pub fn is_scrambled(&self) -> bool {
        (self.flags & FLAG_SCRAMBLED) != 0
    }

    #[inline]
    pub fn is_filtered(&self) -> bool {
        (self.flags & FLAG_FILTERED) != 0
    }
}

/// PID table (`ts_pid_list_t`).
pub struct TsPidList {
    pids: HashMap<u16, TsPid>,
}

impl Default for TsPidList {
    fn default() -> Self {
        Self::new()
    }
}

impl TsPidList {
    pub fn new() -> Self {
        let mut pids = HashMap::new();
        pids.insert(TS_PSI_PAT_PID, TsPid::new(TS_PSI_PAT_PID));
        Self { pids }
    }

    pub fn get(&self, pid: u16) -> Option<&TsPid> {
        self.pids.get(&pid)
    }

    pub fn get_or_insert(&mut self, pid: u16) -> &mut TsPid {
        self.pids.entry(pid).or_insert_with(|| TsPid::new(pid))
    }
}

/// Configuration parameters matching `ts.c` VLC module options.
#[derive(Debug, Clone)]
pub struct TsDemuxConfig {
    pub standard: TsStandard,
    pub extra_pmt: Option<String>,
    pub trust_pcr: bool,
    pub es_id_pid: bool,
    pub csa_ck: Option<String>,
    pub csa2_ck: Option<String>,
    pub csa_pkt_size: usize,
    pub split_es: bool,
    pub seek_percent: bool,
    pub cc_check: bool,
    pub pmtfix_waitdata: bool,
    pub patfix: bool,
    pub pcr_offsetfix: bool,
    pub generated_pcr_offset_ms: i64,
    pub low_delay: bool,
    pub force: bool,
    pub preparsing: bool,
    pub url: String,
    pub access_control: bool,
}

impl Default for TsDemuxConfig {
    fn default() -> Self {
        Self {
            standard: TsStandard::Auto,
            extra_pmt: None,
            trust_pcr: true,
            es_id_pid: true,
            csa_ck: None,
            csa2_ck: None,
            csa_pkt_size: TS_PACKET_SIZE_188,
            split_es: true,
            seek_percent: false,
            cc_check: true,
            pmtfix_waitdata: true,
            patfix: true,
            pcr_offsetfix: true,
            generated_pcr_offset_ms: 120,
            low_delay: false,
            force: false,
            preparsing: false,
            url: String::new(),
            access_control: false,
        }
    }
}

/// Stream abstraction for peeking, reading, seeking, and recording.
pub trait TsStreamReader {
    fn peek(&mut self, len: usize) -> &[u8];
    fn read(&mut self, len: usize) -> Option<Vec<u8>>;
    fn skip(&mut self, len: usize) -> bool;
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
    fn tell(&self) -> u64;
    fn size(&self) -> Option<u64>;
    fn can_seek(&self) -> bool;
    fn can_fast_seek(&self) -> bool;
    fn set_record_state(&mut self, _enable: bool, _dir_path: Option<&str>) {}
}

/// In-memory `TsStreamReader` implementation over a byte buffer.
#[derive(Debug, Clone)]
pub struct MemoryTsStream {
    data: Vec<u8>,
    pos: usize,
    seekable: bool,
    fast_seekable: bool,
    pub recording: bool,
    pub record_dir: Option<String>,
}

impl MemoryTsStream {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            seekable: true,
            fast_seekable: true,
            recording: false,
            record_dir: None,
        }
    }

    pub fn with_seek_caps(mut self, seekable: bool, fast_seekable: bool) -> Self {
        self.seekable = seekable;
        self.fast_seekable = fast_seekable;
        self
    }
}

impl TsStreamReader for MemoryTsStream {
    fn peek(&mut self, len: usize) -> &[u8] {
        let avail = self.data.len().saturating_sub(self.pos);
        let n = avail.min(len);
        &self.data[self.pos..self.pos + n]
    }

    fn read(&mut self, len: usize) -> Option<Vec<u8>> {
        let avail = self.data.len().saturating_sub(self.pos);
        if avail < len {
            return None;
        }
        let slice = self.data[self.pos..self.pos + len].to_vec();
        self.pos += len;
        Some(slice)
    }

    fn skip(&mut self, len: usize) -> bool {
        let avail = self.data.len().saturating_sub(self.pos);
        if avail < len {
            return false;
        }
        self.pos += len;
        true
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".to_string()));
        }
        let p = usize::try_from(pos).map_err(|_| VlcError::InvalidArg("seek overflow".to_string()))?;
        if p > self.data.len() {
            return Err(VlcError::Io("seek past EOF".to_string()));
        }
        self.pos = p;
        Ok(())
    }

    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn can_fast_seek(&self) -> bool {
        self.fast_seekable
    }

    fn set_record_state(&mut self, enable: bool, dir_path: Option<&str>) {
        self.recording = enable;
        self.record_dir = dir_path.map(|s| s.to_string());
    }
}

/// Elementary Stream output sink (`es_out_t`).
pub trait TsEsOut {
    fn add_es(&mut self, fmt: &TsEsFormat) -> usize;
    fn send(&mut self, es_id: usize, frame: VlcFrame);
    fn is_es_selected(&self, es_id: usize) -> bool;
    fn set_group_pcr(&mut self, group: u16, pcr: VlcTick);
    fn set_next_display_time(&mut self, time: VlcTick);
    fn set_es_scrambled_state(&mut self, es_id: usize, scrambled: bool);
}

/// Recording ES output sink useful for deterministic testing and inspection.
#[derive(Debug, Default)]
pub struct RecordingEsOut {
    pub formats: Vec<TsEsFormat>,
    pub selected: HashMap<usize, bool>,
    pub sent_frames: Vec<(usize, VlcFrame)>,
    pub group_pcrs: Vec<(u16, VlcTick)>,
    pub next_display_time: Option<VlcTick>,
    pub scrambled_states: HashMap<usize, bool>,
}

impl TsEsOut for RecordingEsOut {
    fn add_es(&mut self, fmt: &TsEsFormat) -> usize {
        let id = self.formats.len() + 1;
        self.formats.push(fmt.clone());
        self.selected.insert(id, true);
        id
    }

    fn send(&mut self, es_id: usize, frame: VlcFrame) {
        self.sent_frames.push((es_id, frame));
    }

    fn is_es_selected(&self, es_id: usize) -> bool {
        *self.selected.get(&es_id).unwrap_or(&false)
    }

    fn set_group_pcr(&mut self, group: u16, pcr: VlcTick) {
        self.group_pcrs.push((group, pcr));
    }

    fn set_next_display_time(&mut self, time: VlcTick) {
        self.next_display_time = Some(time);
    }

    fn set_es_scrambled_state(&mut self, es_id: usize, scrambled: bool) {
        self.scrambled_states.insert(es_id, scrambled);
    }
}

/// CSA key holder (mirrors `csa_t` key state in safe Rust).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CsaKeys {
    pub odd_cw: Option<[u8; 8]>,
    pub even_cw: Option<[u8; 8]>,
}

impl CsaKeys {
    pub fn parse_hex_cw(ck: &str) -> VlcResult<[u8; 8]> {
        let trimmed = ck.trim();
        if trimmed.len() != 16 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(VlcError::InvalidArg(
                "CSA key must be 16 hexadecimal chars (8 bytes)".to_string(),
            ));
        }
        let mut out = [0u8; 8];
        for (i, byte) in out.iter_mut().enumerate() {
            let s = &trimmed[i * 2..i * 2 + 2];
            *byte = u8::from_str_radix(s, 16)
                .map_err(|_| VlcError::InvalidArg("invalid hex in CSA key".to_string()))?;
        }
        Ok(out)
    }

    pub fn set_cw(&mut self, ck: &str, odd: bool) -> VlcResult<()> {
        let parsed = Self::parse_hex_cw(ck)?;
        if odd {
            self.odd_cw = Some(parsed);
        } else {
            self.even_cw = Some(parsed);
        }
        Ok(())
    }
}

/// Attachment entry (`input_attachment_t` subset).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TsAttachment {
    pub name: String,
    pub mime: String,
    pub data: Vec<u8>,
}

/// Demux step result.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eof,
}

/// Control queries corresponding to VLC `DEMUX_*` controls handled in `ts.c`.
#[derive(Debug, Clone)]
pub enum DemuxControlQuery {
    CanSeek,
    GetTitle,
    GetSeekpoint,
    GetPosition,
    SetPosition { pos: f64, precise: bool },
    SetTime(VlcTick),
    GetTime,
    GetNormalTime,
    GetLength,
    SetGroupDefault,
    SetGroupAll,
    SetGroupList(Vec<u16>),
    SetEs(i32),
    SetEsList,
    TestAndClearFlags(u32),
    CanRecord,
    SetRecordState { enable: bool, dir_path: Option<String> },
    GetAttachments,
}

/// Control query responses.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlReply {
    Ack,
    Bool(bool),
    Int(i32),
    Position(f64),
    Tick(VlcTick),
    Flags(u32),
    Attachments(Vec<TsAttachment>),
}

/// PAT fixup tracking state (`demux_sys_t::patfix`).
#[derive(Debug, Clone)]
pub struct PatFixState {
    pub first_dts: VlcTick,
    pub time_source_pid: u16,
    pub pcr_has_no_pcr_field: bool,
    pub status: PatFixStatus,
}

impl Default for PatFixState {
    fn default() -> Self {
        Self {
            first_dts: VLC_TICK_INVALID,
            time_source_pid: 0,
            pcr_has_no_pcr_field: false,
            status: PatFixStatus::Waiting,
        }
    }
}

/// Result of `detect_pvr_headers_and_header_size`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PvrDetection {
    pub packet_size: usize,
    pub header_size: usize,
    pub vdr: VdrInfo,
}

/// Detect TS packet size (188, 192, or 204 bytes) starting at `offset` (`DetectPacketSize`).
pub fn detect_packet_size<S: TsStreamReader>(
    stream: &mut S,
    header_size: &mut usize,
    offset: usize,
    force: bool,
) -> VlcResult<usize> {
    let needed = offset + TS_PACKET_SIZE_MAX;
    if stream.peek(needed).len() < needed {
        return Err(VlcError::Eof);
    }

    for sync in 0..TS_PACKET_SIZE_MAX {
        let peek_len = offset + TS_PACKET_SIZE_MAX * 3 + sync + 1;
        let peek = stream.peek(peek_len);
        if peek.len() <= offset + sync {
            return Err(VlcError::Eof);
        }
        if peek[offset + sync] != 0x47 {
            continue;
        }
        if peek.len() < peek_len {
            return Err(VlcError::Eof);
        }

        if peek[offset + sync + TS_PACKET_SIZE_188] == 0x47
            && peek[offset + sync + 2 * TS_PACKET_SIZE_188] == 0x47
            && peek[offset + sync + 3 * TS_PACKET_SIZE_188] == 0x47
        {
            return Ok(TS_PACKET_SIZE_188);
        } else if peek[offset + sync + TS_PACKET_SIZE_192] == 0x47
            && peek[offset + sync + 2 * TS_PACKET_SIZE_192] == 0x47
            && peek[offset + sync + 3 * TS_PACKET_SIZE_192] == 0x47
        {
            if sync == 4 {
                *header_size = 4; // BluRay TS packets have 4-byte header
            }
            return Ok(TS_PACKET_SIZE_192);
        } else if peek[offset + sync + TS_PACKET_SIZE_204] == 0x47
            && peek[offset + sync + 2 * TS_PACKET_SIZE_204] == 0x47
            && peek[offset + sync + 3 * TS_PACKET_SIZE_204] == 0x47
        {
            return Ok(TS_PACKET_SIZE_204);
        }
    }

    if force {
        Ok(TS_PACKET_SIZE_188)
    } else {
        Err(VlcError::Generic("TS module discarded (lost sync)".to_string()))
    }
}

/// Detect Topfield / Denver PVR headers and BluRay packet header size (`DetectPVRHeadersAndHeaderSize`).
pub fn detect_pvr_headers_and_header_size<S: TsStreamReader>(
    stream: &mut S,
    force: bool,
) -> VlcResult<PvrDetection> {
    let mut header_size = 0usize;
    let mut vdr = VdrInfo::default();
    let mut offset = 0usize;

    let peek = stream.peek(TS_PACKET_SIZE_MAX);
    if peek.len() < TS_PACKET_SIZE_MAX {
        return Err(VlcError::Eof);
    }

    if &peek[0..4] == b"TFrc" && peek[6] == 0 {
        let tf_need = TOPFIELD_HEADER_SIZE + TS_PACKET_SIZE_MAX;
        let tf_peek = stream.peek(tf_need);
        if tf_peek.len() == tf_need {
            let service = i32::from(get_wbe(&tf_peek[18..20]));
            if let Ok(packet_size) =
                detect_packet_size(stream, &mut header_size, TOPFIELD_HEADER_SIZE, force)
            {
                vdr.service = service;
                return Ok(PvrDetection {
                    packet_size,
                    header_size,
                    vdr,
                });
            }
        }
    } else if peek.len() >= 7 && &peek[0..7] == b"\x47\xff\xffPRIV" {
        // Denver bogus TS packets with private payload interleaved in stream
        offset = TS_PACKET_SIZE_188 * 11;
    }

    let packet_size = detect_packet_size(stream, &mut header_size, offset, force)?;
    Ok(PvrDetection {
        packet_size,
        header_size,
        vdr,
    })
}

/// Returns Opus frame duration in samples at 48 kHz (`opus_frame_duration` from `opus.h`).
pub fn opus_frame_duration(data: &[u8]) -> u32 {
    const SILK_FS_DIV: [u32; 4] = [6000, 3000, 1500, 1000];
    if data.is_empty() {
        return 0;
    }
    let toc = data[0];
    let nframes: u32 = match toc & 3 {
        0 => 1,
        1 | 2 => 2,
        _ => {
            if data.len() < 2 {
                return 0;
            }
            (data[1] & 0x3F) as u32
        }
    };
    let rate = 48_000u32;
    let frame_size = if (toc & 0x80) != 0 {
        (rate << ((toc >> 3) & 3)) / 400
    } else if (toc & 0x60) == 0x60 {
        rate / (100 >> ((toc >> 3) & 1))
    } else {
        (rate * 60) / SILK_FS_DIV[((toc >> 3) & 3) as usize]
    };
    let nsamples = nframes.saturating_mul(frame_size);
    if nsamples.saturating_mul(25) > rate * 3 {
        return 0;
    }
    nsamples
}

/// Read 2-byte big-endian Opus trimming flag (`read_opus_flag`).
fn read_opus_flag(slice: &mut &[u8]) -> Option<i16> {
    if slice.len() < 2 {
        return None;
    }
    let raw = ((slice[0] as u16) << 8) | (slice[1] as u16);
    *slice = &slice[2..];
    if (raw & (3 << 13)) != 0 {
        return None;
    }
    Some(raw as i16)
}

/// Split an Opus-in-MPEG-TS PES payload into individual AU frames (`Opus_Parse`).
pub fn opus_parse(block: &VlcFrame) -> Vec<VlcFrame> {
    let mut chain = Vec::new();
    let mut buf: &[u8] = &block.data;

    while buf.len() > 3 && (((buf[0] as u16) << 3) | ((buf[1] as u16) >> 5)) == 0x3ff {
        let mut start_trim: i16 = 0;
        let mut end_trim: i16 = 0;
        let start_trim_flag = ((buf[1] >> 4) & 1) != 0;
        let end_trim_flag = ((buf[1] >> 3) & 1) != 0;
        let control_extension_flag = ((buf[1] >> 2) & 1) != 0;

        buf = &buf[2..];

        let mut au_size: usize = 0;
        while !buf.is_empty() {
            let c = buf[0] as usize;
            buf = &buf[1..];
            au_size = au_size.saturating_add(c);
            if c != 0xff {
                break;
            }
            if au_size > (u32::MAX as usize) / 2 {
                buf = &[];
                break;
            }
        }

        if start_trim_flag {
            start_trim = read_opus_flag(&mut buf).unwrap_or(-1);
        }
        if end_trim_flag {
            end_trim = read_opus_flag(&mut buf).unwrap_or(-1);
        }
        if control_extension_flag && !buf.is_empty() {
            let l = buf[0] as usize;
            buf = &buf[1..];
            if l > buf.len() {
                break;
            }
            buf = &buf[l..];
        }

        if au_size == 0 || au_size > buf.len() {
            break;
        }

        let mut au = VlcFrame {
            data: buf[..au_size].to_vec(),
            pts: block.pts,
            dts: block.dts,
            length: 0,
            flags: block.flags,
            nb_samples: 0,
        };

        au.nb_samples = opus_frame_duration(&au.data);
        if end_trim > 0 && (end_trim as u32) <= au.nb_samples {
            // Upstream stores end_trim sample count in i_length.
            au.length = end_trim as VlcTick;
        }

        if start_trim > 0 && (start_trim as i64) < (au.nb_samples as i64 - au.length) {
            au.nb_samples -= start_trim as u32;
            if au.nb_samples == 0 {
                au.flags |= BLOCK_FLAG_PREROLL;
            }
        }

        chain.push(au);
        buf = &buf[au_size..];
    }

    chain
}

/// Strip JPEG 2000 `elsmfrat` header and compute frame duration (`J2K_Parse`).
pub fn j2k_parse(mut block: VlcFrame, interlaced: bool) -> Option<VlcFrame> {
    let hdr_len = if interlaced { 48 } else { 38 };
    if block.data.len() < hdr_len {
        return None;
    }
    if &block.data[0..8] != b"elsmfrat" {
        return None;
    }
    let den = get_wbe(&block.data[8..10]) as i64;
    let num = get_wbe(&block.data[10..12]) as i64;
    if den == 0 || num == 0 {
        return None;
    }
    block.length = vlc_tick_from_samples(den, num);
    block.data.drain(0..hdr_len);
    Some(block)
}

/// Return current wall-clock Unix epoch seconds (`time(NULL)`).
fn unix_now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Main MPEG-TS demuxer state (`demux_sys_t`).
pub struct TsDemuxer {
    pub config: TsDemuxConfig,
    pub can_seek: bool,
    pub can_fast_seek: bool,
    pub low_delay: bool,
    pub current_title: i32,
    pub current_seekpoint: i32,
    pub updates: u32,
    pub packet_size: usize,
    pub packet_header_size: usize,
    pub ts_read: usize,
    pub cc_check: bool,
    pub ignore_time_for_positions: bool,
    pub standard: TsStandard,
    pub pids: TsPidList,
    pub user_pmt: bool,
    pub pmt_es_count: usize,
    pub es_creation: EsCreationMode,
    pub es_id_pid: bool,
    pub next_extra_id: u16,
    pub csa: Option<CsaKeys>,
    pub csa_pkt_size: usize,
    pub split_es: bool,
    pub valid_scrambling: bool,
    pub trust_pcr: bool,
    pub check_pcr_offset: bool,
    pub generated_pcr_dpb_offset: VlcTick,
    pub access_control: bool,
    pub end_preparse: bool,
    pub network_time: i64,
    pub network_time_update: i64,
    pub broken_charset: bool,
    pub seltype: ProgramSelType,
    pub programs: Vec<u16>,
    pub default_selection: bool,
    pub patfix: PatFixState,
    pub vdr: VdrInfo,
    pub attachments: HashMap<String, TsAttachment>,
    pub start_record: bool,
    pub record_dir_path: Option<String>,
}

impl TsDemuxer {
    /// Open and initialize a `TsDemuxer` from a stream reader (`Open`).
    pub fn open<S: TsStreamReader>(stream: &mut S, config: TsDemuxConfig) -> VlcResult<Self> {
        let pvr = detect_pvr_headers_and_header_size(stream, config.force)?;

        let mut pids = TsPidList::new();
        {
            let pat_pid = pids.get_or_insert(TS_PSI_PAT_PID);
            pat_pid.pid_type = TsPidType::Pat;
            pat_pid.payload = TsPidPayload::Pat(TsPat::default());
        }

        let mut csa: Option<CsaKeys> = None;
        let mut csa_pkt_size = TS_PACKET_SIZE_188;
        if let Some(ck) = &config.csa_ck {
            if !ck.is_empty() {
                let mut keys = CsaKeys::default();
                if keys.set_cw(ck, true).is_ok() {
                    if let Some(ck2) = &config.csa2_ck {
                        if !ck2.is_empty() {
                            if keys.set_cw(ck2, false).is_err() {
                                let _ = keys.set_cw(ck, false);
                            }
                        } else {
                            let _ = keys.set_cw(ck, false);
                        }
                    } else {
                        let _ = keys.set_cw(ck, false);
                    }
                    csa_pkt_size = if config.csa_pkt_size < 4 || config.csa_pkt_size > 188 {
                        TS_PACKET_SIZE_188
                    } else {
                        config.csa_pkt_size
                    };
                    csa = Some(keys);
                }
            }
        }

        let mut standard = config.standard;
        if standard == TsStandard::Auto && config.url.len() >= 4 && config.url[..4].eq_ignore_ascii_case("atsc") {
            standard = TsStandard::Atsc;
        }

        let can_seek = stream.can_seek();
        let can_fast_seek = stream.can_fast_seek();
        let es_creation = if !config.access_control && config.pmtfix_waitdata {
            EsCreationMode::DelayEs
        } else {
            EsCreationMode::CreateEs
        };

        let check_pcr_offset = config.trust_pcr && config.pcr_offsetfix;
        let generated_pcr_dpb_offset = vlc_tick_from_ms(config.generated_pcr_offset_ms);
        let patfix = PatFixState {
            status: if config.patfix {
                PatFixStatus::Waiting
            } else {
                PatFixStatus::FixTried
            },
            ..PatFixState::default()
        };

        Ok(Self {
            can_seek,
            can_fast_seek,
            low_delay: config.low_delay,
            current_title: 0,
            current_seekpoint: 0,
            updates: 0,
            packet_size: pvr.packet_size,
            packet_header_size: pvr.header_size,
            ts_read: 50,
            cc_check: config.cc_check,
            ignore_time_for_positions: config.seek_percent,
            standard,
            pids,
            user_pmt: false,
            pmt_es_count: 0,
            es_creation,
            es_id_pid: config.es_id_pid,
            next_extra_id: 1,
            csa,
            csa_pkt_size,
            split_es: config.split_es,
            valid_scrambling: false,
            trust_pcr: config.trust_pcr,
            check_pcr_offset,
            generated_pcr_dpb_offset,
            access_control: config.access_control,
            end_preparse: false,
            network_time: 0,
            network_time_update: 0,
            broken_charset: false,
            seltype: ProgramSelType::AutoDefault,
            programs: Vec::new(),
            default_selection: false,
            patfix,
            vdr: pvr.vdr,
            attachments: HashMap::new(),
            start_record: false,
            record_dir_path: None,
            config,
        })
    }

    /// Update CSA odd or even key dynamically (`ChangeKeyCallback`).
    pub fn change_key(&mut self, ck: &str, odd: bool) -> VlcResult<()> {
        let keys = self
            .csa
            .get_or_insert_with(CsaKeys::default);
        keys.set_cw(ck, odd)
    }

    /// Change TS standard if currently `Auto` (`TsChangeStandard`).
    pub fn ts_change_standard(&mut self, standard: TsStandard) {
        if self.standard != TsStandard::Auto && self.standard != standard {
            return;
        }
        self.standard = standard;
    }

    /// Check if `program_number` is currently selected (`ProgramIsSelected`).
    pub fn program_is_selected(&self, program_number: u16) -> bool {
        if self.seltype == ProgramSelType::All {
            return true;
        }
        self.programs.contains(&program_number)
    }

    /// Check whether a PMT references `pid` (`PIDReferencedByProgram`).
    pub fn pid_referenced_by_program(pmt: &TsPmt, pid: u16) -> bool {
        pmt.e_streams.contains(&pid)
    }

    /// Register a PMT program and its elementary stream PIDs in the PID table.
    pub fn register_program(&mut self, pmt_pid_num: u16, pmt: TsPmt) {
        {
            let pmt_pid = self.pids.get_or_insert(pmt_pid_num);
            pmt_pid.pid_type = TsPidType::Pmt;
            pmt_pid.payload = TsPidPayload::Pmt(pmt);
        }
        if let Some(pat) = self.pids.get_or_insert(TS_PSI_PAT_PID).payload.into_pat_mut() {
            if !pat.programs.contains(&pmt_pid_num) {
                pat.programs.push(pmt_pid_num);
            }
        }
    }

    /// Register an elementary stream under a stream PID and link it to a program.
    pub fn register_stream(&mut self, es_pid_num: u16, stream: TsStream) {
        let pid = self.pids.get_or_insert(es_pid_num);
        pid.pid_type = TsPidType::Stream;
        pid.payload = TsPidPayload::Stream(stream);
    }

    /// Recompute `FLAG_FILTERED` across all PAT programs, ES streams, and PCR PIDs (`UpdatePESFilters`).
    pub fn update_pes_filters(&mut self, es_out: &dyn TsEsOut, all: bool) {
        let prog_pids: Vec<u16> = match self.pids.get(TS_PSI_PAT_PID) {
            Some(p) => match &p.payload {
                TsPidPayload::Pat(pat) => pat.programs.clone(),
                _ => return,
            },
            None => return,
        };

        // Pass 1: clear FLAG_FILTERED on every referenced PID
        for &pmt_pid_num in &prog_pids {
            let (e_streams, pid_pcr) = match self.pids.get(pmt_pid_num) {
                Some(p) => match &p.payload {
                    TsPidPayload::Pmt(pmt) => (pmt.e_streams.clone(), pmt.pid_pcr),
                    _ => continue,
                },
                None => continue,
            };
            if let Some(pmt_pid) = self.pids.pids.get_mut(&pmt_pid_num) {
                pmt_pid.flags &= !FLAG_FILTERED;
            }
            for es_pid_num in e_streams {
                if let Some(es_pid) = self.pids.pids.get_mut(&es_pid_num) {
                    es_pid.flags &= !FLAG_FILTERED;
                }
            }
            if let Some(pcr_pid) = self.pids.pids.get_mut(&pid_pcr) {
                pcr_pid.flags &= !FLAG_FILTERED;
            }
        }

        // Pass 2: set FLAG_FILTERED on selected PMTs and active ES PIDs
        for &pmt_pid_num in &prog_pids {
            let pmt_number = match self.pids.get(pmt_pid_num) {
                Some(p) => match &p.payload {
                    TsPidPayload::Pmt(pmt) => pmt.number,
                    _ => continue,
                },
                None => continue,
            };

            let selected = if (self.default_selection && !self.access_control) || all {
                true
            } else {
                self.program_is_selected(pmt_number)
            };

            let (e_streams, pid_pcr) = match self.pids.pids.get_mut(&pmt_pid_num) {
                Some(p) => match &mut p.payload {
                    TsPidPayload::Pmt(pmt) => {
                        pmt.selected = selected;
                        (pmt.e_streams.clone(), pmt.pid_pcr)
                    }
                    _ => continue,
                },
                None => continue,
            };

            if selected {
                if let Some(pmt_pid) = self.pids.pids.get_mut(&pmt_pid_num) {
                    pmt_pid.flags |= FLAG_FILTERED;
                }
                for &es_pid_num in &e_streams {
                    let stream_selected = match self.pids.get(es_pid_num) {
                        Some(es_pid) => match &es_pid.payload {
                            TsPidPayload::Stream(s) => {
                                if s.always_receive || all {
                                    true
                                } else {
                                    has_selected_es(es_out, &s.es_list)
                                }
                            }
                            _ => false,
                        },
                        None => false,
                    };
                    if stream_selected {
                        if let Some(es_pid) = self.pids.pids.get_mut(&es_pid_num) {
                            es_pid.flags |= FLAG_FILTERED;
                        }
                    }
                }
                if pid_pcr > 0 {
                    let pcr_pid = self.pids.get_or_insert(pid_pcr);
                    pcr_pid.flags |= FLAG_FILTERED;
                }
            }
        }

        // Pass 3: flush unselected ES buffers
        for &pmt_pid_num in &prog_pids {
            let e_streams = match self.pids.get(pmt_pid_num) {
                Some(p) => match &p.payload {
                    TsPidPayload::Pmt(pmt) => pmt.e_streams.clone(),
                    _ => continue,
                },
                None => continue,
            };
            for es_pid_num in e_streams {
                if let Some(es_pid) = self.pids.pids.get_mut(&es_pid_num) {
                    if !es_pid.is_filtered() {
                        if let TsPidPayload::Stream(stream) = &mut es_pid.payload {
                            flush_es_buffer(stream);
                        }
                    }
                }
            }
        }
    }

    /// Create ES entries on `es_out` (`AddAndCreateES` / `DoCreateES`).
    pub fn add_and_create_es(
        &mut self,
        es_out: &mut dyn TsEsOut,
        target_pid: Option<u16>,
        create_delayed: bool,
    ) {
        if create_delayed {
            self.es_creation = EsCreationMode::CreateEs;
        }

        if let Some(pid_num) = target_pid {
            if self.es_creation == EsCreationMode::CreateEs {
                let mut first_prog_num = None;
                let es_id_pid = self.es_id_pid;
                if let Some(pid) = self.pids.pids.get_mut(&pid_num) {
                    if let TsPidPayload::Stream(stream) = &mut pid.payload {
                        do_create_es(
                            es_out,
                            &mut stream.es_list,
                            None,
                            es_id_pid,
                            &mut self.next_extra_id,
                            &mut self.pmt_es_count,
                        );
                        if let Some(first) = stream.es_list.first() {
                            first_prog_num = Some(first.program_number);
                        }
                    }
                }

                if self.default_selection && !self.programs.is_empty() {
                    self.default_selection = false;
                    if let Some(prog_num) = first_prog_num {
                        if self.programs[0] != prog_num {
                            self.programs[0] = prog_num;
                        }
                    }
                }
            }
        }

        if create_delayed {
            let prog_pids: Vec<u16> = match self.pids.get(TS_PSI_PAT_PID) {
                Some(p) => match &p.payload {
                    TsPidPayload::Pat(pat) => pat.programs.clone(),
                    _ => return,
                },
                None => return,
            };
            let mut stream_pids = Vec::new();
            for pmt_pid_num in prog_pids {
                if let Some(pmt_pid) = self.pids.get(pmt_pid_num) {
                    if let TsPidPayload::Pmt(pmt) = &pmt_pid.payload {
                        stream_pids.extend_from_slice(&pmt.e_streams);
                    }
                }
            }
            let es_id_pid = self.es_id_pid;
            for spid in stream_pids {
                if let Some(pid) = self.pids.pids.get_mut(&spid) {
                    if let TsPidPayload::Stream(stream) = &mut pid.payload {
                        do_create_es(
                            es_out,
                            &mut stream.es_list,
                            None,
                            es_id_pid,
                            &mut self.next_extra_id,
                            &mut self.pmt_es_count,
                        );
                    }
                }
            }
        }
    }

    /// Check and resynchronize stream at `0x47` sync byte (`CheckAndResync`).
    pub fn check_and_resync<S: TsStreamReader>(&self, stream: &mut S) -> bool {
        let need = 1 + self.packet_header_size;
        let peek = stream.peek(need);
        if peek.len() != need {
            return true;
        }
        if peek[self.packet_header_size] == 0x47 {
            return true;
        }

        loop {
            let chunk = stream.peek(self.packet_size * 10);
            if chunk.len() < self.packet_size + 1 {
                return false;
            }
            let limit = chunk.len() - self.packet_size;
            let mut skip = 0usize;
            while skip < limit {
                if chunk[skip + self.packet_header_size] == 0x47
                    && chunk[skip + self.packet_header_size + self.packet_size] == 0x47
                {
                    break;
                }
                skip += 1;
            }
            if !stream.skip(skip) {
                return false;
            }
            if skip < limit {
                break;
            }
        }
        true
    }

    /// Read the next TS packet, stripping any BluRay 4-byte prefix (`ReadTSPacket`).
    pub fn read_ts_packet<S: TsStreamReader>(&self, stream: &mut S) -> Option<VlcFrame> {
        if !self.check_and_resync(stream) {
            return None;
        }
        let mut raw = stream.read(self.packet_size)?;
        if raw.len() < TS_HEADER_SIZE + self.packet_header_size {
            return None;
        }
        if self.packet_header_size > 0 {
            raw.drain(0..self.packet_header_size);
        }
        Some(VlcFrame::new(raw))
    }

    /// Process TS packet header, scrambling, adaptation field, and continuity counter (`ProcessTSPacket`).
    pub fn process_ts_packet(
        &mut self,
        pid_num: u16,
        mut pkt: VlcFrame,
    ) -> Option<(VlcFrame, usize)> {
        if pid_num == TS_NULL_PID {
            return None;
        }

        if pkt.data.len() > TS_PACKET_SIZE_188 {
            pkt.data.truncate(TS_PACKET_SIZE_188);
        }
        if pkt.data.len() < TS_HEADER_SIZE {
            return None;
        }

        let adaptation = (pkt.data[3] & 0x20) != 0;
        let payload = (pkt.data[3] & 0x10) != 0;
        let scrambled = (pkt.data[3] & 0xc0) != 0;
        let cc = pkt.data[3] & 0x0f;
        let mut skip = 4usize;
        let mut discontinuity = false;

        if scrambled {
            if self.csa.is_none() {
                pkt.flags |= BLOCK_FLAG_SCRAMBLED;
            }
            // Note: CSA block cipher decryption requires the CSA key schedule module;
            // packets without a CSA key are tagged BLOCK_FLAG_SCRAMBLED.
        }

        if adaptation {
            if pkt.data.len() < 5 {
                return None;
            }
            let af_len = pkt.data[4] as usize;
            skip += 1 + af_len;
            if af_len + 5 > TS_PACKET_SIZE_188 {
                return None;
            }
            if af_len > 0 && pkt.data.len() > 5 {
                discontinuity = (pkt.data[5] & 0x80) != 0;
                if discontinuity
                    && pkt.data[5] == 0x82
                    && pkt.data.len() >= 21
                    && &pkt.data[7..21] == b"VLC_DISCONTINU"
                {
                    pkt.flags |= BLOCK_FLAG_PRIVATE_SOURCE_RANDOM_ACCESS;
                }
            }
        }

        let cc_check = self.cc_check;
        let pid = self.pids.get_or_insert(pid_num);

        if payload && cc_check {
            let diff = cc.wrapping_sub(pid.cc) & 0x0f;
            if diff == 1 {
                pid.cc = (pid.cc.wrapping_add(1)) & 0x0f;
                pid.dup = 0;
            } else if pid.cc == 0xff {
                pid.cc = cc;
            } else if diff == 0
                && pid.dup == 0
                && pkt.data.len() >= 1 + PREVPKTKEEPBYTES
                && pid.prev_pkt_bytes == pkt.data[1..1 + PREVPKTKEEPBYTES]
            {
                pid.dup += 1;
                return None;
            } else if diff != 0 && !discontinuity {
                pid.cc = cc;
                pid.dup = 0;
                pkt.flags |= BLOCK_FLAG_PRIVATE_PACKET_LOSS;
            } else {
                pid.cc = cc;
            }

            if pkt.data.len() >= 1 + PREVPKTKEEPBYTES {
                pid.prev_pkt_bytes
                    .copy_from_slice(&pkt.data[1..1 + PREVPKTKEEPBYTES]);
            }
        } else if discontinuity {
            pid.cc = cc;
        }

        if !(payload || adaptation) {
            return None;
        }

        Some((pkt, skip))
    }

    /// Hysteresis update for PID scrambling state (`UpdatePIDScrambledState`).
    pub fn update_pid_scrambled_state(
        &mut self,
        es_out: &mut dyn TsEsOut,
        pid_num: u16,
        scrambled: bool,
    ) {
        let pid = self.pids.get_or_insert(pid_num);
        if pid.is_scrambled() == scrambled {
            return;
        }
        if scrambled {
            pid.scramble_counter = 4;
        } else if pid.scramble_counter != 0 {
            pid.scramble_counter -= 1;
            return;
        }

        if scrambled {
            pid.flags |= FLAG_SCRAMBLED;
        } else {
            pid.flags &= !FLAG_SCRAMBLED;
        }

        if pid.pid_type == TsPidType::Stream {
            if let TsPidPayload::Stream(stream) = &pid.payload {
                update_es_scrambled_state(es_out, &stream.es_list, scrambled);
            }
        }
    }

    /// Set program PCR, draining prepcr fixup timestamps if needed (`ProgramSetPCR`).
    pub fn program_set_pcr<S: TsStreamReader>(
        &mut self,
        stream: &S,
        es_out: &mut dyn TsEsOut,
        pmt_pid_num: u16,
        mut pcr: VlcTick,
    ) {
        let (pcr_current, pcr_first, pcr_fix_done) = match self.pids.get(pmt_pid_num) {
            Some(p) => match &p.payload {
                TsPidPayload::Pmt(pmt) => (pmt.pcr.current, pmt.pcr.first, pmt.pcr.fix_done),
                _ => return,
            },
            None => return,
        };

        if pcr_current == VLC_TICK_INVALID && pcr_fix_done {
            let mut min_dts = VLC_TICK_INVALID;
            let prog_pids: Vec<u16> = match self.pids.get(TS_PSI_PAT_PID) {
                Some(p) => match &p.payload {
                    TsPidPayload::Pat(pat) => pat.programs.clone(),
                    _ => Vec::new(),
                },
                None => Vec::new(),
            };
            for opmt_pid in prog_pids {
                let opmt_streams = match self.pids.get(opmt_pid) {
                    Some(p) => match &p.payload {
                        TsPidPayload::Pmt(pmt) => pmt.e_streams.clone(),
                        _ => Vec::new(),
                    },
                    None => Vec::new(),
                };
                for spid in opmt_streams {
                    if let Some(p) = self.pids.get(spid) {
                        if let TsPidPayload::Stream(ts_stream) = &p.payload {
                            for blk in &ts_stream.prepcr {
                                if blk.dts != VLC_TICK_INVALID {
                                    if min_dts == VLC_TICK_INVALID || blk.dts < min_dts {
                                        min_dts = blk.dts;
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            if min_dts != VLC_TICK_INVALID {
                if pcr > pcr_first {
                    pcr = min_dts;
                } else {
                    pcr = pcr_first;
                }
            }
        }

        let pmt_number: u16;
        let last_dts_byte: u64;
        if let Some(p) = self.pids.pids.get_mut(&pmt_pid_num) {
            if let TsPidPayload::Pmt(pmt) = &mut p.payload {
                pmt.pcr.current = pcr;
                if pmt.pcr.first == VLC_TICK_INVALID {
                    pmt.pcr.first = pcr;
                }
                pmt_number = pmt.number;
                last_dts_byte = pmt.last_dts_byte;
            } else {
                return;
            }
        } else {
            return;
        }

        if self.pmt_es_count > 0 {
            es_out.set_group_pcr(pmt_number, pcr);
            let cur_pos = stream.tell();
            if !self.access_control && cur_pos > last_dts_byte {
                if let Some(p) = self.pids.pids.get_mut(&pmt_pid_num) {
                    if let TsPidPayload::Pmt(pmt) = &mut p.payload {
                        if pmt.last_dts_byte == 0 {
                            if let Some(sz) = stream.size() {
                                pmt.last_dts_byte = sz;
                            }
                        } else {
                            pmt.last_dts = pcr;
                            pmt.last_dts_byte = cur_pos;
                        }
                    }
                }
            }
        }
    }

    /// Find best fallback PCR candidate PID in a PMT (`FindPCRCandidate`).
    pub fn find_pcr_candidate(&self, pmt: &TsPmt) -> u16 {
        let mut best_pid: Option<u16> = None;
        let mut best_pcr_count = 0i32;
        let mut best_cat = EsCategory::Unknown;
        let previous = pmt.pid_pcr;

        for &spid in &pmt.e_streams {
            if spid == previous {
                continue;
            }
            let pid = match self.pids.get(spid) {
                Some(p) if p.is_seen() => p,
                _ => continue,
            };
            if pid.probed.pcr_count > 0 {
                if best_pid.is_none() || pid.probed.pcr_count > best_pcr_count {
                    best_pid = Some(pid.pid);
                    best_pcr_count = pid.probed.pcr_count;
                    if let TsPidPayload::Stream(s) = &pid.payload {
                        if let Some(es) = s.es_list.first() {
                            best_cat = es.fmt.cat;
                        }
                    }
                    continue;
                }
            }
            if let TsPidPayload::Stream(s) = &pid.payload {
                if let Some(es) = s.es_list.first() {
                    if es.fmt.cat == EsCategory::Audio && best_pid.is_none() {
                        best_pid = Some(pid.pid);
                        best_cat = EsCategory::Audio;
                    } else if es.fmt.cat == EsCategory::Video
                        && (best_pid.is_none() || best_cat == EsCategory::Audio)
                    {
                        best_pid = Some(pid.pid);
                        best_cat = EsCategory::Video;
                    }
                }
            }
        }

        best_pid.unwrap_or(TS_NULL_PID)
    }

    /// Reselect PCR PID if no PCR is received within 500 ms (`PCRFixHandle`).
    pub fn pcr_fix_handle(&mut self, es_out: &dyn TsEsOut, pmt_pid_num: u16, block: &VlcFrame) {
        let (check_pcr_offset, sel_all) =
            (self.check_pcr_offset, self.seltype == ProgramSelType::All);

        let need_reselect = {
            let pmt = match self.pids.pids.get_mut(&pmt_pid_num) {
                Some(p) => match &mut p.payload {
                    TsPidPayload::Pmt(pmt) => pmt,
                    _ => return,
                },
                None => return,
            };

            if !check_pcr_offset && pmt.pcr.pcr_offset == -1 {
                pmt.pcr.pcr_offset = 0;
            }
            if pmt.pcr.disable || pmt.pcr.fix_done {
                return;
            }
            if pmt.pcr.first_dts == VLC_TICK_INVALID {
                pmt.pcr.first_dts = block.dts;
                false
            } else if block.dts != VLC_TICK_INVALID
                && block.dts - pmt.pcr.first_dts > vlc_tick_from_ms(500)
            {
                true
            } else {
                false
            }
        };

        if !need_reselect {
            return;
        }

        let (pcr_current, pid_pcr) = match self.pids.get(pmt_pid_num) {
            Some(p) => match &p.payload {
                TsPidPayload::Pmt(pmt) => (pmt.pcr.current, pmt.pid_pcr),
                _ => return,
            },
            None => return,
        };

        let pcr_pid_count = self
            .pids
            .get(pid_pcr)
            .map(|p| p.probed.pcr_count)
            .unwrap_or(0);

        if pcr_current == VLC_TICK_INVALID && pcr_pid_count == 0 {
            let cand = match self.pids.get(pmt_pid_num) {
                Some(p) => match &p.payload {
                    TsPidPayload::Pmt(pmt) => self.find_pcr_candidate(pmt),
                    _ => TS_NULL_PID,
                },
                None => TS_NULL_PID,
            };
            let cand_pcr_count = self.pids.get(cand).map(|p| p.probed.pcr_count).unwrap_or(0);
            if let Some(p) = self.pids.pids.get_mut(&pmt_pid_num) {
                if let TsPidPayload::Pmt(pmt) = &mut p.payload {
                    pmt.pid_pcr = cand;
                    if cand_pcr_count == 0 {
                        pmt.pcr.disable = true;
                    }
                    pmt.pcr.fix_done = true;
                }
            }
            self.update_pes_filters(es_out, sel_all);
        } else if let Some(p) = self.pids.pids.get_mut(&pmt_pid_num) {
            if let TsPidPayload::Pmt(pmt) = &mut p.payload {
                pmt.pcr.fix_done = true;
            }
        }
    }

    /// Handle incoming PCR value for all programs (`PCRHandle`).
    pub fn pcr_handle<S: TsStreamReader>(
        &mut self,
        stream: &S,
        es_out: &mut dyn TsEsOut,
        pid_num: u16,
        raw_pcr: Ts90kHz,
    ) {
        self.pids.get_or_insert(pid_num).probed.pcr_count += 1;

        if self.pmt_es_count == 0 {
            return;
        }

        let prog_pids: Vec<u16> = match self.pids.get(TS_PSI_PAT_PID) {
            Some(p) if p.pid_type == TsPidType::Pat => match &p.payload {
                TsPidPayload::Pat(pat) => pat.programs.clone(),
                _ => return,
            },
            _ => return,
        };

        for pmt_pid_num in prog_pids {
            let (disabled, past_pcr, pid_pcr, referenced) = match self.pids.get(pmt_pid_num) {
                Some(p) => match &p.payload {
                    TsPidPayload::Pmt(pmt) => {
                        let past = if pmt.pcr.current != VLC_TICK_INVALID {
                            pmt.pcr.current
                        } else {
                            pmt.pcr.first
                        };
                        (
                            pmt.pcr.disable,
                            past,
                            pmt.pid_pcr,
                            Self::pid_referenced_by_program(pmt, pid_num),
                        )
                    }
                    _ => continue,
                },
                None => continue,
            };

            if disabled {
                continue;
            }

            let program_pcr = timestamp_wrap_around(past_pcr, from_scale(raw_pcr));
            if pid_pcr == TS_NULL_PID {
                if referenced {
                    self.program_set_pcr(stream, es_out, pmt_pid_num, program_pcr);
                }
            } else if pid_pcr == pid_num {
                self.program_set_pcr(stream, es_out, pmt_pid_num, program_pcr);
            }
        }
    }

    /// Parse and dispatch a completed PES payload (`ParsePESDataChain`).
    pub fn parse_pes_data_chain<S: TsStreamReader>(
        &mut self,
        stream_reader: &S,
        es_out: &mut dyn TsEsOut,
        pid_num: u16,
        pes_chunks: Vec<VlcFrame>,
        initial_flags: u32,
        append_pcr: Ts90kHz,
    ) {
        let header = extract_chain_bytes(&pes_chunks, 34);
        if header.len() < 4 {
            return;
        }

        if header[0] != 0 || header[1] != 0 || header[2] != 1 {
            return;
        }

        let pesh = match parse_pes_header(&header) {
            Ok(h) => h,
            Err(_) => return,
        };

        let (es_codec, es_sl_id, prog_pid_num) = match self.pids.get(pid_num) {
            Some(p) if p.pid_type == TsPidType::Stream => match &p.payload {
                TsPidPayload::Stream(s) => match s.es_list.first() {
                    Some(es) => (es.fmt.codec, es.sl_es_id, es.program_pid),
                    None => return,
                },
                _ => return,
            },
            _ => return,
        };

        let pcr_first = match self.pids.get(prog_pid_num) {
            Some(p) => match &p.payload {
                TsPidPayload::Pmt(pmt) => pmt.pcr.first,
                _ => return,
            },
            None => return,
        };

        let pts = if pesh.pts != TS_90KHZ_INVALID {
            timestamp_wrap_around(pcr_first, from_scale(pesh.pts))
        } else {
            VLC_TICK_INVALID
        };
        let mut dts = if pesh.dts != TS_90KHZ_INVALID {
            timestamp_wrap_around(pcr_first, from_scale(pesh.dts))
        } else {
            VLC_TICK_INVALID
        };

        let mut skip = pesh.size;
        let mut pes_len_ticks: Ts90kHz = 0;
        let mut pes_size: usize = 0;

        if es_codec == VLC_FOURCC_A52B || es_codec == VLC_FOURCC_DTSB {
            skip += 4;
        } else if es_codec == VLC_FOURCC_LPCB
            || es_codec == VLC_FOURCC_SPUB
            || es_codec == VLC_FOURCC_SDDB
        {
            skip += 1;
        } else if es_codec == VLC_CODEC_SUBT && es_sl_id != 0 {
            if let Some(p) = self.pids.get(prog_pid_num) {
                if let TsPidPayload::Pmt(pmt) = &p.payload {
                    if let Some(desc) = pmt.find_mpeg4_desc(es_sl_id) {
                        let extra = &desc.dec_config_extra;
                        let combined = gather_chain_bytes(pes_chunks.clone());
                        if extra.len() > 2 && extra[0] == 0x10 && (extra[1] & 0x10) != 0 {
                            if combined.len() >= skip + 2 {
                                pes_len_ticks = get_wbe(&combined[skip..skip + 2]) as Ts90kHz;
                            }
                            skip += 2;
                        }
                        if combined.len() >= skip + 2 {
                            pes_size = get_wbe(&combined[skip..skip + 2]) as usize;
                        }
                        skip += 2;
                    }
                }
            }
        }

        // Gather chain bytes and skip PES header
        let mut gathered = gather_chain_bytes(pes_chunks);
        if skip >= gathered.len() {
            return;
        }
        gathered.drain(0..skip);

        // ISO/IEC 13818-1 2.7.5: if PTS is present without DTS, DTS == PTS
        if pts != VLC_TICK_INVALID && dts == VLC_TICK_INVALID {
            dts = pts;
        }

        if dts != VLC_TICK_INVALID {
            if let Some(p) = self.pids.pids.get_mut(&pid_num) {
                if let TsPidPayload::Stream(s) = &mut p.payload {
                    s.last_dts = dts;
                }
            }
        }

        let mut base_flags = initial_flags;
        if pesh.scrambling {
            base_flags |= BLOCK_FLAG_SCRAMBLED;
        } else {
            base_flags &= !BLOCK_FLAG_SCRAMBLED;
        }

        let frame = VlcFrame {
            data: gathered,
            pts,
            dts,
            length: from_scale_nz(pes_len_ticks),
            flags: base_flags,
            nb_samples: 0,
        };

        self.pcr_fix_handle(es_out, prog_pid_num, &frame);

        let (es_has_id, pcr_current, pcr_disabled, pmt_pid_pcr, es_cat, es_codec, es_interlaced) = {
            let pmt = match self.pids.get(prog_pid_num) {
                Some(p) => match &p.payload {
                    TsPidPayload::Pmt(pmt) => pmt,
                    _ => return,
                },
                None => return,
            };
            let es = match self.pids.get(pid_num) {
                Some(p) => match &p.payload {
                    TsPidPayload::Stream(s) => match s.es_list.first() {
                        Some(es) => es,
                        None => return,
                    },
                    _ => return,
                },
                None => return,
            };
            (
                es.id.is_some(),
                pmt.pcr.current,
                pmt.pcr.disable,
                pmt.pid_pcr,
                es.fmt.cat,
                es.fmt.codec,
                es.interlaced,
            )
        };

        if es_has_id && (pcr_current != VLC_TICK_INVALID || pcr_disabled) {
            let mut work_queue = Vec::new();
            if let Some(p) = self.pids.pids.get_mut(&pid_num) {
                if let TsPidPayload::Stream(s) = &mut p.payload {
                    if !s.prepcr.is_empty() {
                        work_queue.append(&mut s.prepcr);
                    }
                }
            }
            work_queue.push(frame);

            for mut blk in work_queue {
                if pcr_disabled
                    && blk.dts != VLC_TICK_INVALID
                    && (pmt_pid_pcr == pid_num || pmt_pid_pcr == TS_NULL_PID)
                {
                    let mut pcr = blk.dts;
                    if pcr > VLC_TICK_0 + self.generated_pcr_dpb_offset {
                        pcr -= self.generated_pcr_dpb_offset;
                    }
                    self.program_set_pcr(stream_reader, es_out, prog_pid_num, pcr);
                }

                let pcr_ref = if append_pcr != TS_90KHZ_INVALID {
                    from_scale(append_pcr)
                } else {
                    self.pids
                        .get(prog_pid_num)
                        .and_then(|p| match &p.payload {
                            TsPidPayload::Pmt(pmt) => Some(pmt.pcr.first),
                            _ => None,
                        })
                        .unwrap_or(VLC_TICK_INVALID)
                };

                if let Some(p) = self.pids.pids.get_mut(&prog_pid_num) {
                    if let TsPidPayload::Pmt(pmt) = &mut p.payload {
                        if pmt.pcr.pcr_offset == -1
                            && blk.dts != VLC_TICK_INVALID
                            && pcr_ref != VLC_TICK_INVALID
                            && (es_cat == EsCategory::Video || es_cat == EsCategory::Audio)
                        {
                            if blk.dts + from_scale_nz(1) < pcr_ref {
                                pmt.pcr.pcr_offset =
                                    pcr_ref - blk.dts + vlc_tick_from_ms(80);
                            } else {
                                pmt.pcr.pcr_offset = 0;
                            }
                        }
                        if pmt.pcr.pcr_offset != -1 {
                            if blk.dts != VLC_TICK_INVALID {
                                blk.dts += pmt.pcr.pcr_offset;
                            }
                            if blk.pts != VLC_TICK_INVALID {
                                blk.pts += pmt.pcr.pcr_offset;
                            }
                        }
                    }
                }

                let untimed = self
                    .pids
                    .get(prog_pid_num)
                    .and_then(|pp| match &pp.payload {
                        TsPidPayload::Pmt(pmt) => Some(self.get_time_for_untimed(pmt)),
                        _ => None,
                    })
                    .unwrap_or(VLC_TICK_INVALID);
                let pcr_cur_now = self
                    .pids
                    .get(prog_pid_num)
                    .and_then(|pp| match &pp.payload {
                        TsPidPayload::Pmt(pmt) => Some(pmt.pcr.current),
                        _ => None,
                    })
                    .unwrap_or(VLC_TICK_INVALID);

                let out_frames = if let Some(p) = self.pids.pids.get_mut(&pid_num) {
                    if let TsPidPayload::Stream(s) = &mut p.payload {
                        if let Some(proc_hook) = &mut s.proc_hook {
                            if (blk.flags & BLOCK_FLAG_DISCONTINUITY) != 0 {
                                proc_hook.reset();
                            }
                            proc_hook.push(pesh.stream_id, blk)
                        } else {
                            convert_pes_block(
                                es_codec,
                                es_interlaced,
                                pcr_cur_now,
                                untimed,
                                pes_size,
                                pesh.stream_id,
                                blk,
                            )
                        }
                    } else {
                        Vec::new()
                    }
                } else {
                    Vec::new()
                };

                self.send_data_chain(es_out, pid_num, out_frames);
            }
        } else {
            // Queue into prepcr until PCR is seen
            let processed = if let Some(p) = self.pids.pids.get_mut(&pid_num) {
                if let TsPidPayload::Stream(s) = &mut p.payload {
                    if let Some(proc_hook) = &mut s.proc_hook {
                        if (frame.flags & BLOCK_FLAG_DISCONTINUITY) != 0 {
                            proc_hook.reset();
                        }
                        proc_hook.push(pesh.stream_id, frame)
                    } else {
                        vec![frame]
                    }
                } else {
                    Vec::new()
                }
            } else {
                Vec::new()
            };

            if let Some(p) = self.pids.pids.get_mut(&pid_num) {
                if let TsPidPayload::Stream(s) = &mut p.payload {
                    s.prepcr.extend(processed);
                    if pcr_current != VLC_TICK_INVALID {
                        s.prepcr.clear();
                    }
                }
            }
        }
    }

    /// Fallback timestamp for untimed teletext (`GetTimeForUntimed`).
    pub fn get_time_for_untimed(&self, pmt: &TsPmt) -> VlcTick {
        let mut ts = pmt.pcr.current;
        let mut cand_cat = EsCategory::Unknown;
        let mut has_cand = false;

        for &spid in &pmt.e_streams {
            let pid = match self.pids.get(spid) {
                Some(p) if p.is_filtered() && p.is_seen() && p.pid_type == TsPidType::Stream => p,
                _ => continue,
            };
            if let TsPidPayload::Stream(s) = &pid.payload {
                if s.last_dts != VLC_TICK_INVALID {
                    if let Some(es) = s.es_list.first() {
                        if es.fmt.cat == EsCategory::Video || es.fmt.cat == EsCategory::Audio {
                            if !has_cand
                                || (es.fmt.cat == EsCategory::Video
                                    && cand_cat != EsCategory::Video)
                            {
                                has_cand = true;
                                cand_cat = es.fmt.cat;
                                ts = s.last_dts;
                            }
                        }
                    }
                }
            }
        }
        ts
    }

    /// Fanout completed frames to all ES and extra ES on a PID (`SendDataChain`).
    pub fn send_data_chain(
        &mut self,
        es_out: &mut dyn TsEsOut,
        pid_num: u16,
        frames: Vec<VlcFrame>,
    ) {
        let low_delay = self.low_delay;
        let prog_selected: HashMap<u16, bool> = self
            .pids
            .pids
            .iter()
            .filter_map(|(&k, p)| match &p.payload {
                TsPidPayload::Pmt(pmt) => Some((k, pmt.selected)),
                _ => None,
            })
            .collect();

        let es_list = match self.pids.pids.get_mut(&pid_num) {
            Some(p) => match &mut p.payload {
                TsPidPayload::Stream(s) => &mut s.es_list,
                _ => return,
            },
            None => return,
        };

        for mut frame in frames {
            frame.flags &= !BLOCK_FLAG_PRIVATE_MASK;
            if low_delay {
                frame.flags |= BLOCK_FLAG_AU_END;
            }
            if let Some(first_es) = es_list.first_mut() {
                if first_es.next_block_flags != 0 {
                    frame.flags |= first_es.next_block_flags;
                    first_es.next_block_flags = 0;
                }
            }

            let count = es_list.len();
            for (idx, es) in es_list.iter().enumerate() {
                let selected = prog_selected
                    .get(&es.program_pid)
                    .copied()
                    .unwrap_or(true);
                if !selected {
                    continue;
                }
                for extra in &es.extra_es {
                    if let Some(eid) = extra.id {
                        es_out.send(eid, frame.clone());
                    }
                }
                if let Some(eid) = es.id {
                    if idx + 1 < count {
                        es_out.send(eid, frame.clone());
                    } else {
                        es_out.send(eid, frame);
                        break;
                    }
                }
            }
        }
    }

    /// Gather PES data from a single TS packet (`GatherPESData`).
    pub fn gather_pes_data<S: TsStreamReader>(
        &mut self,
        stream_reader: &S,
        es_out: &mut dyn TsEsOut,
        pid_num: u16,
        mut pkt: VlcFrame,
        skip: usize,
    ) -> bool {
        if pkt.data.len() < 4 || skip > pkt.data.len() {
            return false;
        }
        let unit_start = (pkt.data[1] & 0x40) != 0;
        pkt.data.drain(0..skip);

        let prog_pid = match self.pids.get(pid_num) {
            Some(p) => match &p.payload {
                TsPidPayload::Stream(s) => s.es_list.first().map(|e| e.program_pid),
                _ => None,
            },
            None => None,
        };
        let append_pcr = prog_pid
            .and_then(|pp| self.pids.get(pp))
            .and_then(|p| match &p.payload {
                TsPidPayload::Pmt(pmt) if pmt.pcr.current != VLC_TICK_INVALID => {
                    Some(to_scale(pmt.pcr.current))
                }
                _ => None,
            })
            .unwrap_or(TS_90KHZ_INVALID);

        let mut completed: Option<(Vec<VlcFrame>, u32, Ts90kHz)> = None;
        if let Some(p) = self.pids.pids.get_mut(&pid_num) {
            if let TsPidPayload::Stream(s) = &mut p.payload {
                if unit_start {
                    if !s.gather.chunks.is_empty() {
                        let prev_chunks = std::mem::take(&mut s.gather.chunks);
                        let prev_flags = s.gather.block_flags;
                        let prev_pcr = s.gather.append_pcr;
                        s.gather.gathered = 0;
                        s.gather.data_size = 0;
                        s.gather.block_flags = 0;
                        completed = Some((prev_chunks, prev_flags, prev_pcr));
                    }
                    s.gather.append_pcr = append_pcr;
                    s.gather.block_flags |= pkt.flags;
                    s.gather.gathered += pkt.data.len();
                    s.gather.chunks.push(pkt);
                } else if !s.gather.chunks.is_empty() {
                    s.gather.block_flags |= pkt.flags;
                    s.gather.gathered += pkt.data.len();
                    s.gather.chunks.push(pkt);
                }
            }
        }

        if let Some((chunks, flags, pcr)) = completed {
            self.parse_pes_data_chain(stream_reader, es_out, pid_num, chunks, flags, pcr);
            return true;
        }
        false
    }

    /// Gather sections data (`GatherSectionsData`).
    pub fn gather_sections_data(&mut self, pid_num: u16, pkt: VlcFrame) -> bool {
        let mut ret = false;
        if let Some(p) = self.pids.pids.get_mut(&pid_num) {
            if let TsPidPayload::Stream(s) = &mut p.payload {
                if let Some(proc_sec) = &mut s.sections_proc {
                    if (pkt.flags & BLOCK_FLAG_DISCONTINUITY) != 0 {
                        proc_sec.reset();
                    }
                    if (pkt.flags & BLOCK_FLAG_SCRAMBLED) == 0 {
                        proc_sec.push(&pkt.data);
                        ret = true;
                    }
                }
            }
        }
        ret
    }

    /// Reset PID continuity counters and buffers after a seek (`ReadyQueuesPostSeek`).
    pub fn ready_queues_post_seek(&mut self) {
        let prog_pids: Vec<u16> = match self.pids.get(TS_PSI_PAT_PID) {
            Some(p) => match &p.payload {
                TsPidPayload::Pat(pat) => pat.programs.clone(),
                _ => return,
            },
            None => return,
        };

        for pmt_pid_num in prog_pids {
            let e_streams = match self.pids.pids.get_mut(&pmt_pid_num) {
                Some(p) => match &mut p.payload {
                    TsPidPayload::Pmt(pmt) => {
                        pmt.pcr.current = VLC_TICK_INVALID;
                        pmt.e_streams.clone()
                    }
                    _ => continue,
                },
                None => continue,
            };

            for spid in e_streams {
                if let Some(pid) = self.pids.pids.get_mut(&spid) {
                    pid.cc = 0xff;
                    pid.dup = 0;
                    pid.prev_pkt_bytes[0] = 0;
                    if pid.pid_type != TsPidType::Stream {
                        continue;
                    }
                    if let TsPidPayload::Stream(s) = &mut pid.payload {
                        for es in &mut s.es_list {
                            es.next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
                        }
                        s.last_dts = VLC_TICK_INVALID;
                        s.prepcr.clear();
                        if let Some(sec) = &mut s.sections_proc {
                            sec.reset();
                        }
                        if let Some(proc_hook) = &mut s.proc_hook {
                            proc_hook.reset();
                        }
                        flush_es_buffer(s);
                    }
                }
            }
        }
    }

    /// Binary search seek to `seek_time` using PCR and PES DTS (`SeekToTime`).
    pub fn seek_to_time<S: TsStreamReader>(
        &mut self,
        stream: &mut S,
        pmt_pid_num: u16,
        seek_time: VlcTick,
    ) -> VlcResult<()> {
        let (pcr_first, pid_pcr) = match self.pids.get(pmt_pid_num) {
            Some(p) => match &p.payload {
                TsPidPayload::Pmt(pmt) => (pmt.pcr.first, pmt.pid_pcr),
                _ => return Err(VlcError::InvalidArg("not a PMT".to_string())),
            },
            None => return Err(VlcError::NotFound("PMT not found".to_string())),
        };

        if pcr_first == seek_time && self.can_seek {
            return stream.seek(0);
        }

        let stream_size = stream
            .size()
            .ok_or_else(|| VlcError::Unsupported("stream size unknown".to_string()))?;

        if !self.can_fast_seek || stream_size < self.packet_size as u64 {
            return Err(VlcError::Unsupported("cannot fast seek".to_string()));
        }

        let initial_pos = stream.tell();
        let mut head_pos: u64 = 0;
        let mut tail_pos: u64 = stream_size - self.packet_size as u64;
        if head_pos >= tail_pos {
            return Err(VlcError::Generic("empty stream range".to_string()));
        }

        let mut found = false;
        let pkt_sz = self.packet_size as u64;
        while head_pos + pkt_sz <= tail_pos && !found {
            let mut split_pos = head_pos + (tail_pos - head_pos) / 2;
            split_pos -= split_pos % pkt_sz;

            if stream.seek(split_pos).is_err() {
                break;
            }

            let mut pos = split_pos;
            while pos < tail_pos {
                let mut pkt_pcr = TS_90KHZ_INVALID;
                let pkt = match self.read_ts_packet(stream) {
                    Some(p) => p,
                    None => {
                        head_pos = tail_pos;
                        break;
                    }
                };
                pos = stream.tell();

                if pkt.data.len() >= TS_HEADER_SIZE {
                    let pid_num = pid_get(&pkt.data);
                    if pid_num != TS_NULL_PID {
                        if pid_pcr == pid_num {
                            pkt_pcr = get_pcr(&pkt.data);
                        }
                        let skip = pkt_header_and_af_size(&pkt.data);
                        let is_pmt_stream = self
                            .pids
                            .get(pid_num)
                            .and_then(|p| match &p.payload {
                                TsPidPayload::Stream(s) => Some(
                                    s.es_list.iter().any(|e| e.program_pid == pmt_pid_num),
                                ),
                                _ => None,
                            })
                            .unwrap_or(false);
                        if pkt.data.len() > 4
                            && pkt.data.len() > skip
                            && pkt_pcr == TS_90KHZ_INVALID
                            && is_pmt_stream
                            && (pkt.data[1] & 0xC0) == 0x40
                            && (pkt.data[3] & 0xD0) == 0x10
                        {
                            if let Ok(pesh) = parse_pes_header(&pkt.data[skip..]) {
                                if pesh.dts != TS_90KHZ_INVALID {
                                    pkt_pcr = pesh.dts;
                                }
                            }
                        }
                    }
                }

                if pkt_pcr != TS_90KHZ_INVALID {
                    let diff = seek_time - timestamp_wrap_around(pcr_first, from_scale(pkt_pcr));
                    if diff < 0 {
                        tail_pos = split_pos.saturating_sub(pkt_sz);
                    } else if diff < vlc_tick_from_ms(500) {
                        found = true;
                    } else {
                        head_pos = pos;
                    }
                    break;
                }
            }

            if !found && pos + pkt_sz > tail_pos {
                tail_pos = split_pos.saturating_sub(pkt_sz);
            }
        }

        if !found {
            let _ = stream.seek(initial_pos);
            return Err(VlcError::NotFound("cannot find target seek time".to_string()));
        }
        Ok(())
    }

    /// Probe a chunk of `PROBE_CHUNK_COUNT` packets (`ProbeChunk`).
    pub fn probe_chunk<S: TsStreamReader>(
        &mut self,
        stream: &mut S,
        program: u16,
        end: bool,
        found: &mut bool,
    ) -> usize {
        let mut count = 0usize;

        while count <= PROBE_CHUNK_COUNT {
            count += 1;
            let pkt = match self.read_ts_packet(stream) {
                Some(p) => p,
                None => break,
            };

            if pkt.data.len() < TS_PACKET_SIZE_188 && (pkt.data[1] & 0x80) != 0 {
                continue;
            }

            let pid_num = pid_get(&pkt.data);
            self.pids.get_or_insert(pid_num).flags |= FLAG_SEEN;

            if pid_num != TS_NULL_PID && (pkt.data[1] & 0x80) == 0 {
                let mut pcr_result = true;
                let mut pcr = get_pcr(&pkt.data);
                if pcr != TS_90KHZ_INVALID {
                    let pid = self.pids.get_or_insert(pid_num);
                    if pid.probed.pcr_count == 0 {
                        pid.probed.pcr_count += 1;
                    }
                }

                let is_typed_stream = self
                    .pids
                    .get(pid_num)
                    .and_then(|p| match &p.payload {
                        TsPidPayload::Stream(s) => s
                            .es_list
                            .first()
                            .map(|es| es.fmt.cat != EsCategory::Unknown),
                        _ => None,
                    })
                    .unwrap_or(false);

                if pcr == TS_90KHZ_INVALID
                    && (pkt.data[1] & 0xC0) == 0x40
                    && (pkt.data[3] & 0xD0) == 0x10
                    && is_typed_stream
                {
                    pcr_result = false;
                    let skip = pkt_header_and_af_size(&pkt.data);
                    if pkt.data.len() > skip {
                        if let Ok(pesh) = parse_pes_header(&pkt.data[skip..]) {
                            if pesh.dts != TS_90KHZ_INVALID {
                                pcr = pesh.dts;
                            } else if pesh.pts != TS_90KHZ_INVALID {
                                pcr = pesh.pts;
                            }
                        }
                    }
                }

                if pcr != TS_90KHZ_INVALID {
                    let cur_pos = stream.tell();
                    let prog_pids: Vec<u16> = match self.pids.get(TS_PSI_PAT_PID) {
                        Some(p) => match &p.payload {
                            TsPidPayload::Pat(pat) => pat.programs.clone(),
                            _ => Vec::new(),
                        },
                        None => Vec::new(),
                    };
                    for pmt_pid_num in prog_pids {
                        if let Some(p) = self.pids.pids.get_mut(&pmt_pid_num) {
                            if let TsPidPayload::Pmt(pmt) = &mut p.payload {
                                if pmt.pid_pcr == pid_num
                                    || (pmt.pid_pcr == TS_NULL_PID
                                        && Self::pid_referenced_by_program(pmt, pid_num))
                                {
                                    if end {
                                        pmt.last_dts = from_scale(pcr);
                                        pmt.last_dts_byte = cur_pos;
                                    } else if pcr_result && pmt.pcr.first == VLC_TICK_INVALID {
                                        pmt.pcr.first = from_scale(pcr);
                                    } else if pmt.pcr.first_dts == VLC_TICK_INVALID {
                                        pmt.pcr.first_dts = from_scale(pcr);
                                    }

                                    if program == 0 || program == pmt.number {
                                        *found = true;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        count.saturating_sub(1)
    }

    /// Probe start of stream for initial PCR/DTS (`ProbeStart`).
    pub fn probe_start<S: TsStreamReader>(&mut self, stream: &mut S, program: u16) -> VlcResult<()> {
        let initial_pos = stream.tell();
        let stream_size = stream
            .size()
            .ok_or_else(|| VlcError::Generic("unknown stream size".to_string()))?;
        if stream_size < self.packet_size as u64 {
            return Err(VlcError::Generic("stream smaller than 1 TS packet".to_string()));
        }

        let mut probe_count = 0usize;
        let mut found = false;
        loop {
            let pos = (self.packet_size * probe_count) as u64;
            if pos > stream_size - self.packet_size as u64 {
                break;
            }
            stream.seek(pos)?;
            let count = self.probe_chunk(stream, program, false, &mut found);
            if count < PROBE_CHUNK_COUNT {
                break;
            }
            probe_count += count;
            if pos >= stream_size || found || probe_count >= PROBE_MAX {
                break;
            }
        }

        stream.seek(initial_pos)?;
        if found {
            Ok(())
        } else {
            Err(VlcError::NotFound("no PCR/DTS found at start".to_string()))
        }
    }

    /// Probe end of stream for final DTS/PCR (`ProbeEnd`).
    pub fn probe_end<S: TsStreamReader>(&mut self, stream: &mut S, program: u16) -> VlcResult<()> {
        let initial_pos = stream.tell();
        let stream_size = stream
            .size()
            .ok_or_else(|| VlcError::Generic("unknown stream size".to_string()))?;

        let mut probe_count = PROBE_CHUNK_COUNT;
        let mut found = false;
        let sync_align = initial_pos % self.packet_size as u64;

        loop {
            let delta = (self.packet_size * probe_count) as u64;
            let mut pos = if stream_size > delta {
                stream_size - delta
            } else {
                0
            };
            let pkt_sz = self.packet_size as u64;
            if pos % pkt_sz != sync_align {
                pos = pos - (pos % pkt_sz) + sync_align;
            }
            stream.seek(pos)?;
            let count = self.probe_chunk(stream, program, true, &mut found);
            if count < PROBE_CHUNK_COUNT {
                break;
            }
            probe_count += count;
            if pos == 0 || found || probe_count >= PROBE_MAX {
                break;
            }
        }

        stream.seek(initial_pos)?;
        if found {
            Ok(())
        } else {
            Err(VlcError::NotFound("no PCR/DTS found at end".to_string()))
        }
    }

    /// Demux up to `self.ts_read` packets or until a frame/ES completes (`Demux`).
    pub fn demux<S: TsStreamReader>(
        &mut self,
        stream: &mut S,
        es_out: &mut dyn TsEsOut,
    ) -> DemuxStatus {
        let wait_es = self.pmt_es_count == 0;

        for _ in 0..self.ts_read {
            let pkt = match self.read_ts_packet(stream) {
                Some(p) => p,
                None => return DemuxStatus::Eof,
            };

            if self.start_record {
                stream.set_record_state(true, self.record_dir_path.as_deref());
                self.start_record = false;
            }

            if pkt.data.len() < TS_PACKET_SIZE_188 {
                continue;
            }
            if (pkt.data[1] & 0x80) != 0 {
                continue;
            }

            let pid_num = pid_get(&pkt.data);
            {
                let pid = self.pids.get_or_insert(pid_num);
                if !pid.is_seen() {
                    pid.flags |= FLAG_SEEN;
                    if pid_num == 0x01 {
                        self.valid_scrambling = true;
                    }
                }
            }

            let (pkt, header_skip) = match self.process_ts_packet(pid_num, pkt) {
                Some(res) => res,
                None => continue,
            };

            let pkt_scrambled = (pkt.flags & BLOCK_FLAG_SCRAMBLED) != 0;
            let pid_scrambled = self.pids.get(pid_num).map(|p| p.is_scrambled()).unwrap_or(false);
            if pid_scrambled != pkt_scrambled && (pkt.data[1] & 0x40) != 0 {
                self.update_pid_scrambled_state(es_out, pid_num, pkt_scrambled);
            }

            let pcr = get_pcr(&pkt.data);
            if pcr != TS_90KHZ_INVALID {
                self.pcr_handle(stream, es_out, pid_num, pcr);
            }

            let pid_type = self
                .pids
                .get(pid_num)
                .map(|p| p.pid_type)
                .unwrap_or(TsPidType::Free);

            let mut frame_done = false;
            match pid_type {
                TsPidType::Stream => {
                    self.end_preparse = true;
                    if self.es_creation == EsCreationMode::DelayEs {
                        self.add_and_create_es(es_out, Some(pid_num), true);
                        let all = self.seltype == ProgramSelType::All;
                        self.update_pes_filters(es_out, all);
                    }
                    let filtered = self
                        .pids
                        .get(pid_num)
                        .map(|p| p.is_filtered())
                        .unwrap_or(false);
                    if !self.access_control && !filtered {
                        continue;
                    }
                    let transport = self
                        .pids
                        .get(pid_num)
                        .and_then(|p| match &p.payload {
                            TsPidPayload::Stream(s) => Some(s.transport),
                            _ => None,
                        })
                        .unwrap_or(TsTransportType::Ignore);

                    match transport {
                        TsTransportType::Pes => {
                            frame_done =
                                self.gather_pes_data(stream, es_out, pid_num, pkt, header_skip);
                        }
                        TsTransportType::Sections => {
                            frame_done = self.gather_sections_data(pid_num, pkt);
                        }
                        TsTransportType::Ignore => {}
                    }
                }
                TsPidType::Pat | TsPidType::Pmt | TsPidType::Si | TsPidType::Psip | TsPidType::Cat | TsPidType::Free => {}
            }

            if frame_done || (wait_es && self.pmt_es_count > 0) {
                break;
            }
        }

        DemuxStatus::Success
    }

    /// Compute current EIT event offset and length (`EITCurrentEventTime`).
    pub fn eit_current_event_time(&self, pmt: Option<&TsPmt>) -> Option<(i64, i64)> {
        let pmt = pmt?;
        if self.network_time == 0 || pmt.eit.event_length == 0 {
            return None;
        }
        if pmt.eit.event_start <= self.network_time
            && self.network_time < pmt.eit.event_start + pmt.eit.event_length
        {
            let elapsed = (self.network_time - pmt.eit.event_start)
                + (unix_now_secs() - self.network_time_update);
            Some((elapsed, pmt.eit.event_length))
        } else {
            None
        }
    }

    /// Find the first selected PMT PID and struct.
    fn selected_pmt(&self) -> Option<(u16, &TsPmt)> {
        let pat = match &self.pids.get(TS_PSI_PAT_PID)?.payload {
            TsPidPayload::Pat(pat) => pat,
            _ => return None,
        };
        for &pmt_pid_num in &pat.programs {
            if let Some(p) = self.pids.get(pmt_pid_num) {
                if let TsPidPayload::Pmt(pmt) = &p.payload {
                    if pmt.selected {
                        return Some((pmt_pid_num, pmt));
                    }
                }
            }
        }
        None
    }

    /// Handle demuxer control queries (`Control`).
    pub fn control<S: TsStreamReader>(
        &mut self,
        stream: &mut S,
        es_out: &mut dyn TsEsOut,
        query: DemuxControlQuery,
    ) -> VlcResult<DemuxControlReply> {
        match query {
            DemuxControlQuery::CanSeek => Ok(DemuxControlReply::Bool(self.can_seek)),
            DemuxControlQuery::GetTitle => Ok(DemuxControlReply::Int(self.current_title)),
            DemuxControlQuery::GetSeekpoint => Ok(DemuxControlReply::Int(self.current_seekpoint)),
            DemuxControlQuery::GetPosition => {
                let pmt = self.selected_pmt().map(|(_, p)| p);
                if self.access_control {
                    if let Some((t, len)) = self.eit_current_event_time(pmt) {
                        if len > 0 {
                            return Ok(DemuxControlReply::Position(t as f64 / len as f64));
                        }
                    }
                }
                if !self.ignore_time_for_positions {
                    if let Some(pmt) = pmt {
                        if pmt.pcr.first != VLC_TICK_INVALID
                            && pmt.last_dts != VLC_TICK_INVALID
                            && pmt.pcr.current != VLC_TICK_INVALID
                        {
                            let len =
                                (pmt.last_dts - pmt.pcr.first + pmt.pcr.pcr_offset) as f64;
                            let pos = (pmt.pcr.current - pmt.pcr.first) as f64;
                            if len > 0.0 {
                                return Ok(DemuxControlReply::Position(pos / len));
                            }
                        }
                    }
                }
                if let Some(sz) = stream.size() {
                    if sz > 0 {
                        return Ok(DemuxControlReply::Position(
                            stream.tell() as f64 / sz as f64,
                        ));
                    }
                }
                Err(VlcError::Generic("position unavailable".to_string()))
            }
            DemuxControlQuery::SetPosition { pos, precise } => {
                if !self.can_seek {
                    return Err(VlcError::Unsupported("not seekable".to_string()));
                }
                let pmt_pid = self.selected_pmt().map(|(pid, _)| pid);
                if self.access_control && !self.ignore_time_for_positions && precise {
                    if let Some(pid_num) = pmt_pid {
                        let eit = self
                            .pids
                            .get(pid_num)
                            .and_then(|p| match &p.payload {
                                TsPidPayload::Pmt(pmt) => self.eit_current_event_time(Some(pmt)),
                                _ => None,
                            });
                        if let Some((_, len)) = eit {
                            if len > 0 {
                                let seek_time =
                                    VLC_TICK_0 + vlc_tick_from_sec((len as f64 * pos) as i64);
                                if self.seek_to_time(stream, pid_num, seek_time).is_ok() {
                                    self.ready_queues_post_seek();
                                    es_out.set_next_display_time(seek_time);
                                    return Ok(DemuxControlReply::Ack);
                                }
                            }
                        }
                    }
                }
                if !self.ignore_time_for_positions && precise {
                    if let Some(pid_num) = pmt_pid {
                        let bounds = self.pids.get(pid_num).and_then(|p| match &p.payload {
                            TsPidPayload::Pmt(pmt)
                                if pmt.pcr.first != VLC_TICK_INVALID
                                    && pmt.last_dts != VLC_TICK_INVALID
                                    && pmt.pcr.current != VLC_TICK_INVALID =>
                            {
                                Some((pmt.pcr.first, pmt.last_dts))
                            }
                            _ => None,
                        });
                        if let Some((first, last)) = bounds {
                            let len = last - first;
                            let target = first + ((len as f64) * pos) as VlcTick;
                            if target <= last && self.seek_to_time(stream, pid_num, target).is_ok()
                            {
                                self.ready_queues_post_seek();
                                es_out.set_next_display_time(target);
                                return Ok(DemuxControlReply::Ack);
                            }
                        }
                    }
                }
                if let Some(sz) = stream.size() {
                    let byte_pos = ((sz as f64) * pos) as u64;
                    stream.seek(byte_pos)?;
                    self.ready_queues_post_seek();
                    return Ok(DemuxControlReply::Ack);
                }
                Err(VlcError::Generic("set position failed".to_string()))
            }
            DemuxControlQuery::SetTime(time) => {
                if !self.can_seek {
                    return Err(VlcError::Unsupported("not seekable".to_string()));
                }
                let pmt_info = self.selected_pmt().map(|(pid_num, pmt)| (pid_num, pmt.pcr.first));
                if let Some((pid_num, pcr_first)) = pmt_info {
                    if pcr_first != VLC_TICK_INVALID {
                        let target = pcr_first + time;
                        self.seek_to_time(stream, pid_num, target)?;
                        self.ready_queues_post_seek();
                        es_out.set_next_display_time(target - VLC_TICK_0);
                        return Ok(DemuxControlReply::Ack);
                    }
                }
                Err(VlcError::Generic("set time failed".to_string()))
            }
            DemuxControlQuery::GetTime => {
                let pmt = self.selected_pmt().map(|(_, p)| p);
                if self.access_control {
                    if let Some((start, _)) = self.eit_current_event_time(pmt) {
                        return Ok(DemuxControlReply::Tick(vlc_tick_from_sec(start)));
                    }
                }
                if let Some(pmt) = pmt {
                    if pmt.pcr.current != VLC_TICK_INVALID && pmt.pcr.first != VLC_TICK_INVALID {
                        return Ok(DemuxControlReply::Tick(pmt.pcr.current - pmt.pcr.first));
                    }
                }
                Err(VlcError::Generic("time unavailable".to_string()))
            }
            DemuxControlQuery::GetNormalTime => {
                let pmt = self.selected_pmt().map(|(_, p)| p);
                if (self.access_control && self.eit_current_event_time(pmt).is_some())
                    || pmt.is_none()
                {
                    return Err(VlcError::Generic("use VLC_TICK_0".to_string()));
                }
                let pmt = pmt.expect("checked above");
                if pmt.pcr.current == VLC_TICK_INVALID || pmt.pcr.first == VLC_TICK_INVALID {
                    return Err(VlcError::Generic("use VLC_TICK_0".to_string()));
                }
                Ok(DemuxControlReply::Tick(pmt.pcr.first))
            }
            DemuxControlQuery::GetLength => {
                let pmt = self.selected_pmt().map(|(_, p)| p);
                if self.access_control {
                    if let Some((_, dur)) = self.eit_current_event_time(pmt) {
                        return Ok(DemuxControlReply::Tick(vlc_tick_from_sec(dur)));
                    }
                }
                if !self.ignore_time_for_positions {
                    if let Some(pmt) = pmt {
                        if (pmt.pcr.first != VLC_TICK_INVALID
                            || pmt.pcr.first_dts != VLC_TICK_INVALID)
                            && pmt.last_dts != VLC_TICK_INVALID
                        {
                            let start = if pmt.pcr.first != VLC_TICK_INVALID {
                                pmt.pcr.first
                            } else {
                                pmt.pcr.first_dts
                            };
                            let last = pmt.last_dts + pmt.pcr.pcr_offset;
                            if start > last {
                                return Err(VlcError::Generic("invalid stream duration".to_string()));
                            }
                            return Ok(DemuxControlReply::Tick(last - start));
                        }
                    }
                }
                Err(VlcError::Generic("length unavailable".to_string()))
            }
            DemuxControlQuery::SetGroupDefault => {
                if !self.default_selection {
                    self.programs.clear();
                    self.seltype = ProgramSelType::AutoDefault;
                }
                Ok(DemuxControlReply::Ack)
            }
            DemuxControlQuery::SetGroupAll => {
                self.programs.clear();
                if let Some(p) = self.pids.get(TS_PSI_PAT_PID) {
                    if let TsPidPayload::Pat(pat) = &p.payload {
                        self.programs.extend_from_slice(&pat.programs);
                    }
                }
                self.seltype = ProgramSelType::All;
                self.update_pes_filters(es_out, true);
                self.default_selection = false;
                Ok(DemuxControlReply::Ack)
            }
            DemuxControlQuery::SetGroupList(list) => {
                self.programs = list;
                self.seltype = ProgramSelType::List;
                self.update_pes_filters(es_out, false);
                self.default_selection = false;
                Ok(DemuxControlReply::Ack)
            }
            DemuxControlQuery::SetEs(_) | DemuxControlQuery::SetEsList => {
                if self.seltype != ProgramSelType::All {
                    self.update_pes_filters(es_out, false);
                }
                Ok(DemuxControlReply::Ack)
            }
            DemuxControlQuery::TestAndClearFlags(mask) => {
                let active = self.updates & mask;
                self.updates &= !mask;
                Ok(DemuxControlReply::Flags(active))
            }
            DemuxControlQuery::CanRecord => Ok(DemuxControlReply::Bool(true)),
            DemuxControlQuery::SetRecordState { enable, dir_path } => {
                self.record_dir_path = None;
                if !enable {
                    stream.set_record_state(false, None);
                } else {
                    self.record_dir_path = dir_path;
                }
                self.start_record = enable;
                Ok(DemuxControlReply::Ack)
            }
            DemuxControlQuery::GetAttachments => {
                if self.attachments.is_empty() {
                    return Err(VlcError::NotFound("no attachments".to_string()));
                }
                Ok(DemuxControlReply::Attachments(
                    self.attachments.values().cloned().collect(),
                ))
            }
        }
    }
}

impl TsPidPayload {
    fn into_pat_mut(&mut self) -> Option<&mut TsPat> {
        match self {
            Self::Pat(pat) => Some(pat),
            _ => None,
        }
    }
}

/// Recursive helper matching `HasSelectedES`.
fn has_selected_es(es_out: &dyn TsEsOut, es_list: &[TsEs]) -> bool {
    for es in es_list {
        if let Some(id) = es.id {
            if es_out.is_es_selected(id) {
                return true;
            }
        }
        if has_selected_es(es_out, &es.extra_es) {
            return true;
        }
    }
    false
}

/// Recursive helper matching `UpdateESScrambledState`.
fn update_es_scrambled_state(es_out: &mut dyn TsEsOut, es_list: &[TsEs], scrambled: bool) {
    for es in es_list {
        if let Some(id) = es.id {
            es_out.set_es_scrambled_state(id, scrambled);
        }
        update_es_scrambled_state(es_out, &es.extra_es, scrambled);
    }
}

/// Recursive helper matching `DoCreateES`.
fn do_create_es(
    es_out: &mut dyn TsEsOut,
    es_list: &mut [TsEs],
    parent_fmt: Option<&TsEsFormat>,
    es_id_pid: bool,
    next_extra_id: &mut u16,
    pmt_es_count: &mut usize,
) {
    for es in es_list.iter_mut() {
        if es.id.is_none() {
            if es.fmt.group == 0 {
                es.fmt.group = es.program_number as i32;
            }
            es.id = Some(es_out.add_es(&es.fmt));
            if let Some(parent) = parent_fmt {
                if es_id_pid {
                    es.fmt.id = ((*next_extra_id as i32) << 13) | parent.id;
                    *next_extra_id = next_extra_id.wrapping_add(1);
                }
                es.fmt.group = parent.group;
            }
            *pmt_es_count += 1;
        }
        let cloned_fmt = es.fmt.clone();
        do_create_es(
            es_out,
            &mut es.extra_es,
            Some(&cloned_fmt),
            es_id_pid,
            next_extra_id,
            pmt_es_count,
        );
    }
}

/// Flush PES gather buffer (`FlushESBuffer`).
pub fn flush_es_buffer(stream: &mut TsStream) {
    if !stream.gather.chunks.is_empty() {
        stream.gather.gathered = 0;
        stream.gather.data_size = 0;
        stream.gather.chunks.clear();
        stream.gather.saved.clear();
        stream.gather.block_flags = 0;
    }
    if let Some(proc_hook) = &mut stream.proc_hook {
        proc_hook.reset();
    }
}

/// Convert a PES block depending on codec (`ConvertPESBlock`).
pub fn convert_pes_block(
    codec: VlcFourcc,
    interlaced: bool,
    pcr_current: VlcTick,
    untimed_ts: VlcTick,
    pes_size: usize,
    stream_id: u8,
    mut block: VlcFrame,
) -> Vec<VlcFrame> {
    if codec == VLC_CODEC_SUBT {
        if pes_size > 0 && block.data.len() > pes_size {
            block.data.truncate(pes_size);
        }
        block.data.push(0);
        vec![block]
    } else if codec == VLC_CODEC_TELETEXT {
        if block.pts != VLC_TICK_INVALID && pcr_current != VLC_TICK_INVALID {
            if pcr_current < block.pts || pcr_current - block.pts > CLOCK_FREQ {
                block.dts = VLC_TICK_INVALID;
                block.pts = VLC_TICK_INVALID;
            }
        }
        if block.pts == VLC_TICK_INVALID && untimed_ts != VLC_TICK_INVALID {
            let ts = untimed_ts + vlc_tick_from_ms(40);
            block.dts = ts;
            block.pts = ts;
        }
        vec![block]
    } else if codec == VLC_CODEC_ARIB_A || codec == VLC_CODEC_ARIB_C {
        if block.pts == VLC_TICK_INVALID {
            if pes_size > 0 && block.data.len() > pes_size {
                block.data.truncate(pes_size);
            }
            block.data.push(0);
        }
        vec![block]
    } else if codec == VLC_CODEC_OPUS {
        opus_parse(&block)
    } else if codec == VLC_CODEC_JPEG2000 {
        if stream_id != STREAM_ID_PRIVATE_STREAM_1 {
            Vec::new()
        } else {
            j2k_parse(block, interlaced).into_iter().collect()
        }
    } else {
        vec![block]
    }
}

/// Check MPEG-2/H.264/VC-1 sequence end start code (`IsVideoEnd`).
pub fn is_video_end(chunks: &[VlcFrame]) -> bool {
    if chunks.len() < 2 {
        return false;
    }
    let last_two = if chunks[chunks.len() - 1].data.len() > 4 {
        &chunks[chunks.len() - 1..]
    } else {
        &chunks[chunks.len() - 2..]
    };
    let tail = extract_chain_bytes(last_two, TS_PACKET_SIZE_188);
    if tail.len() < 4 {
        return false;
    }
    let n = tail.len();
    tail[n - 4] == 0
        && tail[n - 3] == 0
        && tail[n - 2] == 1
        && (tail[n - 1] == 0xb7 || tail[n - 1] == 0x0a)
}

fn extract_chain_bytes(chunks: &[VlcFrame], max_bytes: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(max_bytes);
    for c in chunks {
        let rem = max_bytes.saturating_sub(out.len());
        if rem == 0 {
            break;
        }
        let take = rem.min(c.data.len());
        out.extend_from_slice(&c.data[..take]);
    }
    out
}

fn gather_chain_bytes(chunks: Vec<VlcFrame>) -> Vec<u8> {
    let total: usize = chunks.iter().map(|c| c.data.len()).sum();
    let mut out = Vec::with_capacity(total);
    for c in chunks {
        out.extend_from_slice(&c.data);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ts_packet(pid: u16, cc: u8, payload_start: bool, payload: &[u8]) -> [u8; TS_PACKET_SIZE_188] {
        let mut pkt = [0xFFu8; TS_PACKET_SIZE_188];
        pkt[0] = 0x47;
        pkt[1] = ((if payload_start { 0x40 } else { 0x00 }) | ((pid >> 8) & 0x1F) as u16) as u8;
        pkt[2] = (pid & 0xFF) as u8;
        pkt[3] = 0x10 | (cc & 0x0F);
        let copy_len = payload.len().min(TS_PACKET_SIZE_188 - 4);
        pkt[4..4 + copy_len].copy_from_slice(&payload[..copy_len]);
        pkt
    }

    #[test]
    fn test_packet_size_and_bluray_header_detection() {
        // 192-byte BluRay M2TS packets with 4-byte prefix before 0x47
        let mut data = Vec::new();
        for cc in 0..5u8 {
            data.extend_from_slice(&[0x00, 0x00, 0x00, cc]);
            data.extend_from_slice(&make_ts_packet(0x100, cc, cc == 0, b"HELLO"));
        }
        let mut stream = MemoryTsStream::new(data);
        let pvr = detect_pvr_headers_and_header_size(&mut stream, false).unwrap();
        assert_eq!(pvr.packet_size, TS_PACKET_SIZE_192);
        assert_eq!(pvr.header_size, 4);
        assert_eq!(pvr.vdr.service, 0);

        // Topfield 3712-byte TFrc header followed by 188-byte TS packets
        let mut tf_data = vec![0u8; TOPFIELD_HEADER_SIZE];
        tf_data[0..4].copy_from_slice(b"TFrc");
        tf_data[6] = 0;
        tf_data[18] = 0x01;
        tf_data[19] = 0x2C; // service = 300
        for cc in 0..5u8 {
            tf_data.extend_from_slice(&make_ts_packet(0x101, cc, cc == 0, b"TOP"));
        }
        let mut tf_stream = MemoryTsStream::new(tf_data);
        let tf_pvr = detect_pvr_headers_and_header_size(&mut tf_stream, false).unwrap();
        assert_eq!(tf_pvr.packet_size, TS_PACKET_SIZE_188);
        assert_eq!(tf_pvr.header_size, 0);
        assert_eq!(tf_pvr.vdr.service, 300);
    }

    #[test]
    fn test_timestamp_wraparound_and_pes_header_parsing() {
        let past_pcr = from_scale(0x1_FFFF_FF00);
        let wrapped = from_scale(100);
        let unwrapped = timestamp_wrap_around(past_pcr, wrapped);
        assert!(unwrapped > past_pcr);

        // Valid MPEG-2 PES header with PTS = 90000 (0x15F90)
        // 33-bit encoding for 90000:
        // bits[32..30]=0, bits[29..15]=2 (0x0002), bits[14..0]=0x5F90
        let pts: u64 = 90_000;
        let b0 = 0x21 | ((((pts >> 30) & 0x07) as u8) << 1);
        let b1 = ((pts >> 22) & 0xFF) as u8;
        let b2 = ((((pts >> 15) & 0x7F) as u8) << 1) | 0x01;
        let b3 = ((pts >> 7) & 0xFF) as u8;
        let b4 = (((pts & 0x7F) as u8) << 1) | 0x01;
        let pes_hdr = [0x00, 0x00, 0x01, 0xE0, 0x00, 0x00, 0x80, 0x80, 0x05, b0, b1, b2, b3, b4];
        let parsed = parse_pes_header(&pes_hdr).unwrap();
        assert_eq!(parsed.stream_id, 0xE0);
        assert_eq!(parsed.size, 14);
        assert_eq!(parsed.pts, 90_000);
        assert_eq!(parsed.dts, TS_90KHZ_INVALID);
    }

    #[test]
    fn test_continuity_counter_dup_and_discontinuity() {
        let mut ts_data = Vec::new();
        let pkt0 = make_ts_packet(0x100, 0, true, b"PAYLOAD_DATA_0123456");
        let pkt0_dup = pkt0;
        let pkt2_loss = make_ts_packet(0x100, 2, false, b"AFTER_LOSS_PAYLOAD");
        let pkt_null = make_ts_packet(TS_NULL_PID, 0, false, b"NULL");
        ts_data.extend_from_slice(&pkt0);
        ts_data.extend_from_slice(&pkt0_dup);
        ts_data.extend_from_slice(&pkt2_loss);
        ts_data.extend_from_slice(&pkt_null);

        let mut stream = MemoryTsStream::new(ts_data);
        let mut demuxer = TsDemuxer::open(&mut stream, TsDemuxConfig::default()).unwrap();

        let f0 = demuxer.read_ts_packet(&mut stream).unwrap();
        assert!(demuxer.process_ts_packet(0x100, f0).is_some());

        // Duplicate packet with identical prevpktbytes must be dropped
        let f_dup = demuxer.read_ts_packet(&mut stream).unwrap();
        assert!(demuxer.process_ts_packet(0x100, f_dup).is_none());

        // Continuity counter jump (0 -> 2) flags packet loss
        let f_loss = demuxer.read_ts_packet(&mut stream).unwrap();
        let (out_loss, skip) = demuxer.process_ts_packet(0x100, f_loss).unwrap();
        assert_eq!(skip, 4);
        assert_ne!(out_loss.flags & BLOCK_FLAG_PRIVATE_PACKET_LOSS, 0);

        // Null PID 0x1FFF must be dropped
        let f_null = demuxer.read_ts_packet(&mut stream).unwrap();
        assert!(demuxer.process_ts_packet(TS_NULL_PID, f_null).is_none());
    }

    #[test]
    fn test_opus_and_j2k_pes_converters() {
        // Opus AU in TS: 11-bit sync 0x3FF -> 0x7F, 0xE0, au_size=4, 4-byte Opus frame (20ms SILK)
        let mut opus_block = VlcFrame::new(vec![0x7F, 0xE0, 0x04, 0x08, 0x11, 0x22, 0x33]);
        opus_block.pts = VLC_TICK_0 + 1000;
        let frames = opus_parse(&opus_block);
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].data, vec![0x08, 0x11, 0x22, 0x33]);
        assert_eq!(frames[0].nb_samples, 960);

        // J2K progressive header (38 bytes) starting with "elsmfrat", 24000/1001 fps
        let mut j2k_data = vec![0u8; 42];
        j2k_data[0..8].copy_from_slice(b"elsmfrat");
        j2k_data[8..10].copy_from_slice(&1001u16.to_be_bytes());
        j2k_data[10..12].copy_from_slice(&24000u16.to_be_bytes());
        j2k_data[38..42].copy_from_slice(&[0xFF, 0x4F, 0xFF, 0x51]);
        let j2k_out = j2k_parse(VlcFrame::new(j2k_data), false).unwrap();
        assert_eq!(j2k_out.data, vec![0xFF, 0x4F, 0xFF, 0x51]);
        assert_eq!(j2k_out.length, vlc_tick_from_samples(1001, 24000));
    }

    #[test]
    fn test_demux_pes_and_control_queries() {
        // Build 5 TS packets: packet 0..3 for detection + PES packet 1 & packet 2 (flushes packet 1)
        let mut pes1 = vec![0x00, 0x00, 0x01, 0xE0, 0x00, 0x00, 0x80, 0x80, 0x05];
        let pts: u64 = 90_000;
        pes1.push(0x21 | ((((pts >> 30) & 0x07) as u8) << 1));
        pes1.push(((pts >> 22) & 0xFF) as u8);
        pes1.push(((((pts >> 15) & 0x7F) as u8) << 1) | 0x01);
        pes1.push(((pts >> 7) & 0xFF) as u8);
        pes1.push((((pts & 0x7F) as u8) << 1) | 0x01);
        pes1.extend_from_slice(b"VIDEO_FRAME_1");

        let pes2 = [0x00, 0x00, 0x01, 0xE0, 0x00, 0x00, 0x80, 0x00, 0x00, 0xAA, 0xBB];

        let mut ts_data = Vec::new();
        ts_data.extend_from_slice(&make_ts_packet(0x100, 0, true, &pes1));
        ts_data.extend_from_slice(&make_ts_packet(0x100, 1, true, &pes2));
        ts_data.extend_from_slice(&make_ts_packet(0x100, 2, false, b"PAD"));
        ts_data.extend_from_slice(&make_ts_packet(0x100, 3, false, b"PAD"));

        let mut stream = MemoryTsStream::new(ts_data);
        let cfg = TsDemuxConfig {
            es_id_pid: true,
            pmtfix_waitdata: false,
            ..TsDemuxConfig::default()
        };
        let mut demuxer = TsDemuxer::open(&mut stream, cfg).unwrap();
        let mut es_out = RecordingEsOut::default();

        let mut pmt = TsPmt::new(1);
        pmt.pid_pcr = 0x100;
        pmt.pcr.current = VLC_TICK_0 + from_scale_nz(90_000);
        pmt.pcr.first = VLC_TICK_0 + from_scale_nz(90_000);
        pmt.e_streams.push(0x100);
        pmt.selected = true;
        demuxer.register_program(0x20, pmt);

        let mut ts_stream = TsStream::default();
        ts_stream.es_list.push(TsEs::new(
            0x20,
            1,
            TsEsFormat {
                cat: EsCategory::Video,
                codec: VLC_CODEC_H264,
                id: 0x100,
                group: 1,
                extra: Vec::new(),
            },
        ));
        demuxer.register_stream(0x100, ts_stream);
        demuxer.add_and_create_es(&mut es_out, Some(0x100), false);
        demuxer.control(&mut stream, &mut es_out, DemuxControlQuery::SetGroupAll).unwrap();

        assert_eq!(demuxer.demux(&mut stream, &mut es_out), DemuxStatus::Success);
        assert_eq!(es_out.sent_frames.len(), 1);
        assert!(es_out.sent_frames[0].1.data.starts_with(b"VIDEO_FRAME_1"));
        assert_eq!(
            demuxer.control(&mut stream, &mut es_out, DemuxControlQuery::CanSeek).unwrap(),
            DemuxControlReply::Bool(true)
        );
        assert_eq!(
            demuxer.control(&mut stream, &mut es_out, DemuxControlQuery::GetTime).unwrap(),
            DemuxControlReply::Tick(0)
        );
    }
}
