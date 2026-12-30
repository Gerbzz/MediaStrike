//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_hotfixes.c`
//! (and accompanying declarations from `modules/demux/mpeg/ts_hotfixes.h`):
//! MPEG-TS PMT/PAT-less stream probing and synthetic PAT/PMT generation fixups.
//!
//! Upstream provenance: `modules/demux/mpeg/ts_hotfixes.c`
//! Copyright (C) 2014-2016 - VideoLAN Authors
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later (per upstream VLC headers).

use std::collections::BTreeMap;

use crate::prelude::*;

/// Minimum elapsed DTS interval before flagging a missing PAT (`MIN_PAT_INTERVAL`, 1 second; DVB is 500ms).
pub const MIN_PAT_INTERVAL: VlcTick = vlc_tick_from_sec(1);

/// 90 kHz MPEG-TS/PS timestamp type (`ts_90khz_t`).
pub type Ts90Khz = i64;

/// Sentinel indicating an invalid 90 kHz timestamp (`TS_90KHZ_INVALID`).
pub const TS_90KHZ_INVALID: Ts90Khz = -1;

/// Minimum elementary-stream PID scanned when searching for a free PMT PID (`MIN_ES_PID`).
pub const MIN_ES_PID: u16 = 4;

/// Maximum elementary-stream PID scanned when searching for a free PMT PID (`MAX_ES_PID`).
pub const MAX_ES_PID: u16 = 8190;

/// Null/invalid TS packet PID (`0x1FFF`).
pub const TS_NULL_PID: u16 = 0x1FFF;

/// PAT PID (`0x0000`).
pub const TS_PSI_PAT_PID: u16 = 0x0000;

/// ATSC base PSIP PID (`0x1FFB`).
pub const TS_SI_BASE_PID: u16 = 0x1FFB;

/// Default synthetic program number used by `MissingPATPMTFixup`.
pub const DEFAULT_PATFIX_PROGRAM_NUMBER: i32 = 1234;

/// Default synthetic PMT PID used by `MissingPATPMTFixup`.
pub const DEFAULT_PATFIX_PROGRAM_PID: u16 = 1337;

/// Standard MPEG-TS packet size in bytes.
pub const TS_PACKET_SIZE_188: usize = 188;

/// PID seen/scrambling/filtering flags (`ts_pid_t::i_flags`).
pub const FLAG_NONE: u8 = 0;
pub const FLAG_SEEN: u8 = 1;
pub const FLAG_SCRAMBLED: u8 = 2;
pub const FLAG_FILTERED: u8 = 4;

/// MPEG PES stream IDs (`modules/demux/mpeg/pes.h`).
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
pub const STREAM_ID_EXTENDED_STREAM_ID: u8 = 0xFD;
pub const STREAM_ID_PROGRAM_STREAM_DIRECTORY: u8 = 0xFF;

/// Codec FourCCs probed and mapped in `ts_hotfixes.c` and `FillPMTESParams`.
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
pub const VLC_CODEC_MP1V: VlcFourcc = VlcFourcc::from_bytes(*b"mp1v");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_DVD_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"lpcm");
pub const VLC_CODEC_SPU: VlcFourcc = VlcFourcc::from_bytes(*b"spu ");
pub const VLC_CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
pub const VLC_CODEC_DVBS: VlcFourcc = VlcFourcc::from_bytes(*b"dvbs");
pub const VLC_CODEC_TELETEXT: VlcFourcc = VlcFourcc::from_bytes(*b"telx");
pub const VLC_FOURCC_ADTS: VlcFourcc = VlcFourcc::from_bytes(*b"ADTS");

/// Converts a 90 kHz MPEG-TS timestamp to `VlcTick` anchored at `VLC_TICK_0` (`FROM_SCALE`).
#[inline]
pub const fn from_scale(x: Ts90Khz) -> VlcTick {
    VLC_TICK_0.saturating_add(((x as i128 * 100) / 9) as VlcTick)
}

/// Transport stream broadcast standard (`ts_standards_e`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsStandard {
    #[default]
    Auto = 0,
    Mpeg = 1,
    Dvb = 2,
    Arib = 3,
    Atsc = 4,
    Tdmb = 5,
}

/// TS muxer PSI table standard (`enum ts_mux_standard`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsMuxStandard {
    #[default]
    Dvb = 0,
    Atsc = 1,
}

/// PID classification (`ts_pid_type_t`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsPidType {
    #[default]
    Free = 0,
    Cat = 1,
    Pat = 2,
    Pmt = 3,
    Stream = 4,
    Si = 5,
    Psip = 6,
}

/// PAT-recovery state machine status (`patfix.status`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PatFixStatus {
    #[default]
    PatWaiting = 0,
    PatMissing = 1,
    PatFixTried = 2,
}

/// PAT recovery tracking state (`demux_sys_t::patfix`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PatFix {
    /// First DTS encountered for the stream.
    pub i_first_dts: VlcTick,
    /// PID from which `i_first_dts` was captured (`0` when unset).
    pub i_timesourcepid: u16,
    /// True if the selected PCR PID carries no adaptation-field PCR.
    pub b_pcrhasnopcrfield: bool,
    /// PAT recovery state.
    pub status: PatFixStatus,
}

impl Default for PatFix {
    fn default() -> Self {
        Self {
            i_first_dts: VLC_TICK_INVALID,
            i_timesourcepid: 0,
            b_pcrhasnopcrfield: false,
            status: PatFixStatus::PatWaiting,
        }
    }
}

/// Elementary-stream probe state accumulated per PID (`ts_pid_t::probed`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TsProbedInfo {
    pub i_fourcc: VlcFourcc,
    pub i_original_fourcc: VlcFourcc,
    pub i_cat: EsCategory,
    pub i_dts_count: i32,
    pub i_pcr_count: i32,
    pub i_stream_id: u8,
}

/// Per-PID descriptor (`ts_pid_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TsPid {
    pub i_pid: u16,
    pub i_flags: u8,
    pub i_cc: u8,
    pub pid_type: TsPidType,
    pub probed: TsProbedInfo,
    /// Synthetic or received 188-byte PSI TS packets pushed to this PID.
    pub psi_packets: Vec<[u8; TS_PACKET_SIZE_188]>,
}

impl TsPid {
    /// Creates a fresh PID descriptor for `i_pid`.
    pub fn new(i_pid: u16) -> Self {
        Self {
            i_pid: i_pid & TS_NULL_PID,
            i_flags: FLAG_NONE,
            i_cc: 0xFF,
            pid_type: TsPidType::Free,
            probed: TsProbedInfo::default(),
            psi_packets: Vec::new(),
        }
    }

    /// Returns `true` when `FLAG_SEEN` is set (`SEEN(pid)`).
    #[inline]
    pub const fn is_seen(&self) -> bool {
        (self.i_flags & FLAG_SEEN) != 0
    }
}

/// Tracked PID list (`ts_pid_list_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TsPidList {
    pub pat: TsPid,
    pub dummy: TsPid,
    pub base_si: TsPid,
    pub all: BTreeMap<u16, TsPid>,
}

impl Default for TsPidList {
    fn default() -> Self {
        let mut pat = TsPid::new(TS_PSI_PAT_PID);
        pat.pid_type = TsPidType::Pat;
        let mut dummy = TsPid::new(TS_NULL_PID);
        dummy.i_flags = FLAG_SEEN;
        let base_si = TsPid::new(TS_SI_BASE_PID);
        Self {
            pat,
            dummy,
            base_si,
            all: BTreeMap::new(),
        }
    }
}

impl TsPidList {
    /// Creates a new initialized `TsPidList` (`ts_pid_list_Init`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Looks up or inserts a PID descriptor (`ts_pid_Get` / `GetPID`).
    pub fn get_pid_mut(&mut self, i_pid: u16) -> &mut TsPid {
        match i_pid {
            TS_PSI_PAT_PID => &mut self.pat,
            TS_SI_BASE_PID => &mut self.base_si,
            TS_NULL_PID => &mut self.dummy,
            other => self.all.entry(other).or_insert_with(|| TsPid::new(other)),
        }
    }

    /// Looks up an existing PID descriptor immutably without creating it.
    pub fn get_pid(&self, i_pid: u16) -> Option<&TsPid> {
        match i_pid {
            TS_PSI_PAT_PID => Some(&self.pat),
            TS_SI_BASE_PID => Some(&self.base_si),
            TS_NULL_PID => Some(&self.dummy),
            other => self.all.get(&other),
        }
    }
}

/// MPEG-TS demuxer system state (`demux_sys_t` fields used by `ts_hotfixes.c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DemuxSys {
    pub standard: TsStandard,
    pub pids: TsPidList,
    pub patfix: PatFix,
}

/// Top-level demuxer context (`demux_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TsDemux {
    pub sys: DemuxSys,
}

/// Parsed PES header fields (`ts_pes_header_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TsPesHeader {
    pub i_dts: Ts90Khz,
    pub i_pts: Ts90Khz,
    pub i_stream_id: u8,
    pub b_scrambling: bool,
    pub i_size: usize,
}

impl Default for TsPesHeader {
    fn default() -> Self {
        Self {
            i_dts: TS_90KHZ_INVALID,
            i_pts: TS_90KHZ_INVALID,
            i_stream_id: 0,
            b_scrambling: false,
            i_size: 0,
        }
    }
}

/// Returns the combined TS packet header + adaptation field byte size (`PKTHeaderAndAFSize`).
#[inline]
pub fn pkt_header_and_af_size(pkt: &[u8]) -> usize {
    if pkt.len() < 4 {
        return 4;
    }
    let mut size = 4usize;
    if (pkt[3] & 0x20) != 0 {
        if pkt.len() < 5 {
            return usize::MAX;
        }
        size += 1 + (pkt[4] as usize).min(182);
    }
    size
}

/// Extracts the 33-bit 90 kHz PCR field from a TS packet if present (`GetPCR`).
#[inline]
pub fn get_pcr(pkt: &[u8]) -> Ts90Khz {
    if pkt.len() < 12 {
        return TS_90KHZ_INVALID;
    }
    let adaptation = pkt[3] & 0x30;
    if ((adaptation == 0x30 && pkt[4] <= 182) || (adaptation == 0x20 && pkt[4] == 183))
        && pkt[4] >= 7
        && (pkt[5] & 0x10) != 0
    {
        ((pkt[6] as Ts90Khz) << 25)
            | ((pkt[7] as Ts90Khz) << 17)
            | ((pkt[8] as Ts90Khz) << 9)
            | ((pkt[9] as Ts90Khz) << 1)
            | ((pkt[10] as Ts90Khz) >> 7)
    } else {
        TS_90KHZ_INVALID
    }
}

/// Decodes a 33-bit MPEG-2 PES PTS/DTS timestamp (`GetPESTimestamp`).
#[inline]
pub fn get_pes_timestamp(data: &[u8]) -> Option<Ts90Khz> {
    if data.len() < 5 {
        return None;
    }
    Some(
        ((data[0] as Ts90Khz & 0x0e) << 29)
            | ((data[1] as Ts90Khz) << 22)
            | ((data[2] as Ts90Khz & 0xfe) << 14)
            | ((data[3] as Ts90Khz) << 7)
            | ((data[4] as Ts90Khz) >> 1),
    )
}

/// Validates marker bits and extracts a 33-bit PES timestamp (`ExtractPESTimestamp`).
#[inline]
pub fn extract_pes_timestamp(data: &[u8], flags: u8) -> Option<Ts90Khz> {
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
    get_pes_timestamp(data)
}

/// Parses an MPEG-1 or MPEG-2 PES header (`ParsePESHeader`).
pub fn parse_pes_header(header: &[u8]) -> VlcResult<TsPesHeader> {
    if header.len() < 9 {
        return Err(VlcError::Generic("PES header shorter than 9 bytes".into()));
    }
    if header[0] != 0 || header[1] != 0 || header[2] != 1 {
        return Err(VlcError::Generic("invalid PES start code prefix".into()));
    }

    let mut h = TsPesHeader {
        i_stream_id: header[3],
        ..TsPesHeader::default()
    };

    let skip: usize = match header[3] {
        STREAM_ID_PROGRAM_STREAM_MAP
        | STREAM_ID_PADDING
        | STREAM_ID_PRIVATE_STREAM_2
        | STREAM_ID_ECM
        | STREAM_ID_EMM
        | STREAM_ID_PROGRAM_STREAM_DIRECTORY
        | STREAM_ID_DSM_CC
        | STREAM_ID_H222_1_TYPE_E => {
            h.b_scrambling = false;
            6
        }
        _ if (header[6] & 0xC0) == 0x80 => {
            h.b_scrambling = (header[6] & 0x30) != 0;
            if (header[7] & 0x80) != 0 {
                if header.len() >= 14 {
                    if let Some(pts) = extract_pes_timestamp(&header[9..], header[7] >> 6) {
                        h.i_pts = pts;
                    }
                }
                if (header[7] & 0x40) != 0 && header.len() >= 19 {
                    if let Some(dts) = extract_pes_timestamp(&header[14..], 0x01) {
                        h.i_dts = dts;
                    }
                }
            }
            (header[8] as usize) + 9
        }
        _ => {
            let mut s = 6usize;
            h.b_scrambling = false;
            while s < 23 && header[s] == 0xFF {
                s += 1;
                if header.len() < s + 1 {
                    return Err(VlcError::Generic("truncated MPEG-1 PES stuffing".into()));
                }
            }
            if s == 23 {
                return Err(VlcError::Generic("too much MPEG-1 stuffing".into()));
            }
            if (header[s] & 0xC0) == 0x40 {
                s += 2;
            }
            if header.len() < s + 1 {
                return Err(VlcError::Generic("truncated MPEG-1 PES header".into()));
            }
            if (header[s] & 0x20) != 0 {
                if header.len() >= s + 5 {
                    if let Some(pts) = extract_pes_timestamp(&header[s..], header[s] >> 4) {
                        h.i_pts = pts;
                    }
                }
                if (header[s] & 0x10) != 0 && header.len() >= s + 10 {
                    if let Some(dts) = extract_pes_timestamp(&header[s + 5..], 0x01) {
                        h.i_dts = dts;
                    }
                    s += 10;
                } else {
                    s += 5;
                }
            } else {
                if header[s] != 0x0F {
                    return Err(VlcError::Generic("invalid MPEG-1 PES marker byte".into()));
                }
                s += 1;
            }
            s
        }
    };

    h.i_size = skip;
    Ok(h)
}

/// Probes a TS packet on a given `TsPid` and `PatFix` state (`ProbePES` core).
pub fn probe_pes_with_pid(patfix: &mut PatFix, pid: &mut TsPid, pkt: &[u8]) {
    let skip = pkt_header_and_af_size(pkt);
    if pkt.len() < skip {
        return;
    }

    let pktpcr = get_pcr(pkt);
    if pktpcr != TS_90KHZ_INVALID {
        pid.probed.i_pcr_count += 1;
    }

    let pes = &pkt[skip..];
    let Ok(pesh) = parse_pes_header(pes) else {
        return;
    };

    if pesh.i_dts != TS_90KHZ_INVALID {
        pid.probed.i_dts_count += 1;
    }

    if pid.probed.i_fourcc == VlcFourcc::default() {
        if pesh.i_size.checked_add(4).is_none_or(|n| pes.len() < n) {
            return;
        }
        let data = &pes[pesh.i_size..];
        let stream_id = pes[3];
        pid.probed.i_stream_id = stream_id;

        if stream_id == STREAM_ID_PRIVATE_STREAM_1 {
            if data.starts_with(b"\x7F\xFE\x80\x01") {
                pid.probed.i_fourcc = VLC_CODEC_DTS;
                pid.probed.i_cat = EsCategory::Audio;
            } else if data.starts_with(b"\x0B\x77") {
                pid.probed.i_fourcc = VLC_CODEC_EAC3;
                pid.probed.i_cat = EsCategory::Audio;
            }
        } else if (0xC0..=0xDF).contains(&stream_id) {
            pid.probed.i_cat = EsCategory::Audio;
            if data[0] == 0xFF
                && (data[1] & 0xE0) == 0xE0
                && (data[1] & 0x18) != 0x08
                && (data[1] & 0x06) != 0x00
            {
                pid.probed.i_fourcc = VLC_CODEC_MPGA;
            } else if data[0] == 0xFF && (data[1] & 0xF6) == 0xF0 {
                pid.probed.i_fourcc = VLC_CODEC_MP4A;
                pid.probed.i_original_fourcc = VLC_FOURCC_ADTS;
            }
        } else if (0xE0..=0xEF).contains(&stream_id) {
            pid.probed.i_cat = EsCategory::Video;
            if data.starts_with(b"\x00\x00\x00\x01") {
                pid.probed.i_fourcc = VLC_CODEC_H264;
            } else if data.starts_with(b"\x00\x00\x01") {
                pid.probed.i_fourcc = VLC_CODEC_MPGV;
            }
        }
    }

    // Track timestamps and flag missing PAT
    if patfix.i_timesourcepid == 0 && pesh.i_dts != TS_90KHZ_INVALID {
        patfix.i_first_dts = from_scale(pesh.i_dts);
        patfix.i_timesourcepid = pid.i_pid;
    } else if patfix.i_timesourcepid == pid.i_pid
        && pesh.i_dts != TS_90KHZ_INVALID
        && patfix.status == PatFixStatus::PatWaiting
    {
        if from_scale(pesh.i_dts).saturating_sub(patfix.i_first_dts) > MIN_PAT_INTERVAL {
            patfix.status = PatFixStatus::PatMissing;
        }
    }
}

/// Probes a TS packet on `demux` for `pid_num` (`ProbePES`).
pub fn probe_pes(demux: &mut TsDemux, pid_num: u16, pkt: &[u8]) {
    let patfix = &mut demux.sys.patfix;
    let pid = match pid_num {
        TS_PSI_PAT_PID => &mut demux.sys.pids.pat,
        TS_SI_BASE_PID => &mut demux.sys.pids.base_si,
        TS_NULL_PID => &mut demux.sys.pids.dummy,
        other => demux.sys.pids.all.entry(other).or_insert_with(|| TsPid::new(other)),
    };
    probe_pes_with_pid(patfix, pid, pkt);
}

/// C-compatible alias for [`probe_pes`] (`ProbePES`).
#[allow(non_snake_case)]
#[inline]
pub fn ProbePES(demux: &mut TsDemux, pid_num: u16, pkt: &[u8]) {
    probe_pes(demux, pid_num, pkt);
}

/// Muxer TS stream state (`tsmux_stream_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TsMuxStream {
    pub i_pid: u16,
    pub i_stream_type: u8,
    pub i_continuity_counter: u8,
    pub b_discontinuity: bool,
    pub b_scramble: bool,
}

/// Muxer PES stream state (`pesmux_stream_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PesMuxStream {
    pub i_stream_id: i32,
    pub i_es_id: i32,
    pub langs: Vec<u8>,
}

/// Elementary stream format subset needed by `FillPMTESParams` (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub i_original_fourcc: VlcFourcc,
    pub audio_rate: u32,
    pub audio_channels: u8,
    pub subs_dvb_id: i32,
}

impl EsFormat {
    /// Initializes an `EsFormat` (`es_format_Init`).
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            i_cat: cat,
            i_codec: codec,
            ..Self::default()
        }
    }
}

/// Mapped elementary stream descriptor passed to `BuildPMT` (`pes_mapped_stream_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PesMappedStream {
    pub pes: PesMuxStream,
    pub ts: TsMuxStream,
    pub fmt: EsFormat,
    pub i_mapped_prog: usize,
}

/// Populates `ts.i_stream_type` and `pes.i_stream_id` from `fmt` (`FillPMTESParams`).
pub fn fill_pmt_es_params(
    standard: TsMuxStandard,
    fmt: &EsFormat,
    ts: &mut TsMuxStream,
    pes: &mut PesMuxStream,
) -> VlcResult<()> {
    match fmt.i_codec {
        VLC_CODEC_MPGV | VLC_CODEC_MP2V | VLC_CODEC_MP1V => {
            ts.i_stream_type = 0x02;
            pes.i_stream_id = 0xe0;
        }
        VLC_CODEC_MP4V => {
            ts.i_stream_type = 0x10;
            pes.i_stream_id = 0xe0;
            pes.i_es_id = ts.i_pid as i32;
        }
        VLC_CODEC_HEVC => {
            ts.i_stream_type = 0x24;
            pes.i_stream_id = 0xe0;
        }
        VLC_CODEC_H264 => {
            ts.i_stream_type = 0x1b;
            pes.i_stream_id = 0xe0;
        }
        VLC_CODEC_MPGA | VLC_CODEC_MP2 | VLC_CODEC_MP3 => {
            ts.i_stream_type = if fmt.audio_rate >= 32_000 { 0x03 } else { 0x04 };
            pes.i_stream_id = 0xc0;
        }
        VLC_CODEC_A52 => {
            pes.i_stream_id = 0xbd;
            ts.i_stream_type = if standard == TsMuxStandard::Atsc { 0x81 } else { 0x06 };
        }
        VLC_CODEC_DVD_LPCM => {
            ts.i_stream_type = 0x83;
            pes.i_stream_id = 0xbd;
        }
        VLC_CODEC_OPUS => {
            if fmt.audio_channels > 8 {
                return Err(VlcError::InvalidArg("opus channel count exceeds 8".into()));
            }
            ts.i_stream_type = 0x06;
            pes.i_stream_id = 0xbd;
        }
        VLC_CODEC_EAC3 => {
            pes.i_stream_id = 0xbd;
            ts.i_stream_type = if standard == TsMuxStandard::Atsc { 0x87 } else { 0x06 };
        }
        VLC_CODEC_DTS => {
            if standard == TsMuxStandard::Atsc {
                return Err(VlcError::Unsupported("DTS is not supported in ATSC PMT".into()));
            }
            ts.i_stream_type = 0x06;
            pes.i_stream_id = 0xbd;
        }
        VLC_CODEC_MP4A => {
            ts.i_stream_type = 0x0f; // ADTS
            pes.i_stream_id = 0xc0;
            pes.i_es_id = ts.i_pid as i32;
        }
        VLC_CODEC_SPU => {
            ts.i_stream_type = 0x82;
            pes.i_stream_id = 0xbd;
        }
        VLC_CODEC_SUBT => {
            ts.i_stream_type = 0x12;
            pes.i_stream_id = 0xfa;
            pes.i_es_id = ts.i_pid as i32;
        }
        VLC_CODEC_DVBS => {
            ts.i_stream_type = 0x06;
            pes.i_es_id = fmt.subs_dvb_id;
            pes.i_stream_id = 0xbd;
        }
        VLC_CODEC_TELETEXT => {
            ts.i_stream_type = 0x06;
            pes.i_stream_id = 0xbd;
        }
        other => {
            return Err(VlcError::Unsupported(format!("unsupported PMT ES codec {other}")));
        }
    }
    Ok(())
}

/// Computes ISO/IEC 13818-1 MPEG-2 PSI CRC-32 (polynomial `0x04C11DB7`, initial `0xFFFF_FFFF`).
pub fn mpeg_crc32(data: &[u8]) -> u32 {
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

/// Prepends the PSI pointer field (`0x00`) to a raw PSI section (`WritePSISection`).
pub fn write_psi_section(section: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(section.len() + 1);
    out.push(0x00);
    out.extend_from_slice(section);
    out
}

/// Packetizes a PSI payload into 188-byte MPEG-TS packets (`PEStoTS`).
pub fn pes_to_ts(
    payload: &[u8],
    pid: u16,
    discontinuity: &mut bool,
    continuity_counter: &mut u8,
) -> Vec<[u8; TS_PACKET_SIZE_188]> {
    let mut packets = Vec::new();
    let mut offset = 0usize;
    let mut new_pes = true;

    loop {
        let remaining = payload.len().saturating_sub(offset);
        let copy_len = remaining.min(184);
        let has_adaptation = copy_len < 184;

        let mut pkt = [0xFFu8; TS_PACKET_SIZE_188];
        pkt[0] = 0x47;
        pkt[1] = (if new_pes { 0x40 } else { 0x00 }) | (((pid >> 8) as u8) & 0x1F);
        pkt[2] = (pid & 0xFF) as u8;
        pkt[3] = (if has_adaptation { 0x30 } else { 0x10 }) | (*continuity_counter & 0x0F);

        new_pes = false;
        *continuity_counter = (*continuity_counter + 1) % 16;

        if has_adaptation {
            let stuffing = 184 - copy_len;
            pkt[4] = (stuffing - 1) as u8;
            if stuffing > 1 {
                pkt[5] = if *discontinuity {
                    *discontinuity = false;
                    0x80
                } else {
                    0x00
                };
            }
        }

        if copy_len > 0 {
            pkt[TS_PACKET_SIZE_188 - copy_len..].copy_from_slice(&payload[offset..offset + copy_len]);
        }
        packets.push(pkt);

        offset += copy_len;
        if offset >= payload.len() {
            break;
        }
    }

    packets
}

/// Builds an ISO/IEC 13818-1 PAT section and packetizes it into TS packets (`BuildPAT`).
pub fn build_pat(
    tsid: u16,
    pat_version_number: u8,
    pat_stream: &mut TsMuxStream,
    programs: &[(u16, u16)],
) -> Vec<[u8; TS_PACKET_SIZE_188]> {
    // section_length covers: tsid(2) + ver/cni(1) + sec_num(1) + last_sec_num(1) + 4*N + crc(4)
    let section_length: u16 = 5 + (programs.len() as u16) * 4 + 4;
    let mut section = Vec::with_capacity(3 + section_length as usize);
    section.push(0x00); // table_id = PAT
    section.push(0xB0 | ((section_length >> 8) as u8 & 0x0F));
    section.push((section_length & 0xFF) as u8);
    section.push((tsid >> 8) as u8);
    section.push((tsid & 0xFF) as u8);
    section.push(0xC0 | ((pat_version_number & 0x1F) << 1) | 0x01); // current_next_indicator = 1
    section.push(0x00); // section_number
    section.push(0x00); // last_section_number

    for &(program_number, pmt_pid) in programs {
        section.push((program_number >> 8) as u8);
        section.push((program_number & 0xFF) as u8);
        section.push(0xE0 | ((pmt_pid >> 8) as u8 & 0x1F));
        section.push((pmt_pid & 0xFF) as u8);
    }

    let crc = mpeg_crc32(&section);
    section.extend_from_slice(&crc.to_be_bytes());

    let psi = write_psi_section(&section);
    pes_to_ts(
        &psi,
        pat_stream.i_pid,
        &mut pat_stream.b_discontinuity,
        &mut pat_stream.i_continuity_counter,
    )
}

/// Builds an ISO/IEC 13818-1 PMT section and packetizes it into TS packets (`BuildPMT`).
pub fn build_pmt(
    standard: TsMuxStandard,
    pmt_version_number: u8,
    pcr_pid: u16,
    program_number: u16,
    pmt_stream: &mut TsMuxStream,
    mapped_streams: &[PesMappedStream],
) -> Vec<[u8; TS_PACKET_SIZE_188]> {
    let mut es_loop = Vec::new();

    for stream in mapped_streams {
        let mut es_desc = Vec::new();
        match stream.fmt.i_codec {
            VLC_CODEC_DTS => {
                // DTS registration descriptor ("DTS0" fallback when frame length is unspecified)
                es_desc.extend_from_slice(&[0x05, 4, b'D', b'T', b'S', b'0']);
            }
            VLC_CODEC_A52 => {
                es_desc.extend_from_slice(&[0x05, 4, b'A', b'C', b'-', b'3']);
                if standard == TsMuxStandard::Atsc {
                    es_desc.extend_from_slice(&[0x81, 1, 0x00]);
                } else {
                    es_desc.extend_from_slice(&[0x6A, 1, 0x00]);
                }
            }
            VLC_CODEC_EAC3 => {
                es_desc.extend_from_slice(&[0x05, 4, b'E', b'A', b'C', b'3']);
                if standard == TsMuxStandard::Atsc {
                    es_desc.extend_from_slice(&[0xCC, 1, 0x00]);
                } else {
                    es_desc.extend_from_slice(&[0x7A, 1, 0x00]);
                }
            }
            VLC_CODEC_OPUS => {
                es_desc.extend_from_slice(&[0x7F, 2, 0x80, stream.fmt.audio_channels]);
                es_desc.extend_from_slice(&[0x05, 4, b'O', b'p', b'u', b's']);
            }
            _ => {}
        }

        let es_info_len = es_desc.len() as u16;
        es_loop.push(stream.ts.i_stream_type);
        es_loop.push(0xE0 | ((stream.ts.i_pid >> 8) as u8 & 0x1F));
        es_loop.push((stream.ts.i_pid & 0xFF) as u8);
        es_loop.push(0xF0 | ((es_info_len >> 8) as u8 & 0x0F));
        es_loop.push((es_info_len & 0xFF) as u8);
        es_loop.extend_from_slice(&es_desc);
    }

    // section_length covers: prog_num(2)+ver(1)+sec(1)+last(1)+pcr(2)+prog_info_len(2)+es_loop+crc(4)
    let section_length: u16 = 9 + (es_loop.len() as u16) + 4;
    let mut section = Vec::with_capacity(3 + section_length as usize);
    section.push(0x02); // table_id = PMT
    section.push(0xB0 | ((section_length >> 8) as u8 & 0x0F));
    section.push((section_length & 0xFF) as u8);
    section.push((program_number >> 8) as u8);
    section.push((program_number & 0xFF) as u8);
    section.push(0xC0 | ((pmt_version_number & 0x1F) << 1) | 0x01); // current_next_indicator = 1
    section.push(0x00); // section_number
    section.push(0x00); // last_section_number
    section.push(0xE0 | ((pcr_pid >> 8) as u8 & 0x1F));
    section.push((pcr_pid & 0xFF) as u8);
    section.push(0xF0); // program_info_length = 0
    section.push(0x00);
    section.extend_from_slice(&es_loop);

    let crc = mpeg_crc32(&section);
    section.extend_from_slice(&crc.to_be_bytes());

    let psi = write_psi_section(&section);
    pes_to_ts(
        &psi,
        pmt_stream.i_pid,
        &mut pmt_stream.b_discontinuity,
        &mut pmt_stream.i_continuity_counter,
    )
}

/// Processes a PAT TS packet (`BuildPATCallback` + `ts_psi_Packet_Push`), activating PMT PIDs.
fn build_pat_callback(pids: &mut TsPidList, pkt: &[u8; TS_PACKET_SIZE_188]) {
    pids.pat.psi_packets.push(*pkt);

    // Parse single-section PAT payload emitted by `build_pat`
    let skip = pkt_header_and_af_size(pkt);
    if skip >= pkt.len() {
        return;
    }
    let payload = &pkt[skip..];
    let pointer = payload[0] as usize;
    let sec_start = 1 + pointer;
    if sec_start + 8 > payload.len() || payload[sec_start] != 0x00 {
        return;
    }
    let sec_len = (((payload[sec_start + 1] & 0x0F) as usize) << 8) | (payload[sec_start + 2] as usize);
    let sec_end = sec_start + 3 + sec_len;
    if sec_end > payload.len() || sec_len < 9 {
        return;
    }
    if mpeg_crc32(&payload[sec_start..sec_end]) != 0 {
        return;
    }

    let mut pos = sec_start + 8;
    let entries_end = sec_end - 4;
    while pos + 4 <= entries_end {
        let prog_num = u16::from_be_bytes([payload[pos], payload[pos + 1]]);
        let pmt_pid = (((payload[pos + 2] & 0x1F) as u16) << 8) | (payload[pos + 3] as u16);
        if prog_num != 0 && pmt_pid != TS_NULL_PID {
            let pid_entry = pids.get_pid_mut(pmt_pid);
            if pid_entry.pid_type == TsPidType::Free {
                pid_entry.pid_type = TsPidType::Pmt;
            }
        }
        pos += 4;
    }
}

/// Processes generated PMT TS packets (`BuildPMTCallback`), verifying `TYPE_PMT` and pushing PSI packets.
fn build_pmt_callback(program_pid: &mut TsPid, packets: &[[u8; TS_PACKET_SIZE_188]]) {
    assert_eq!(program_pid.pid_type, TsPidType::Pmt);
    for pkt in packets {
        program_pid.psi_packets.push(*pkt);
    }
}

/// Synthesizes a PAT and PMT from probed PES streams when none were present (`MissingPATPMTFixup`).
pub fn missing_pat_pmt_fixup(demux: &mut TsDemux) -> VlcResult<()> {
    let i_program_number: i32 = DEFAULT_PATFIX_PROGRAM_NUMBER;
    let mut i_program_pid: u16 = DEFAULT_PATFIX_PROGRAM_PID;
    let mut i_pcr_pid: u16 = TS_NULL_PID;
    let mut i_num_pes: usize = 0;

    if demux.sys.pids.get_pid_mut(i_program_pid).is_seen() {
        for candidate in MIN_ES_PID..=MAX_ES_PID {
            if !demux.sys.pids.get_pid_mut(candidate).is_seen() {
                i_program_pid = candidate;
                break;
            }
        }
    }

    let cand0: Option<(u16, i32)> = None;
    let mut cand1: Option<(u16, i32, i32)> = None;
    let mut cand2: Option<(u16, i32)> = None;
    let mut cand3: Option<(u16, i32)> = None;

    for p_pid in demux.sys.pids.all.values() {
        if !p_pid.is_seen() || p_pid.probed.i_fourcc == VlcFourcc::default() {
            continue;
        }

        // Upstream keeps candidates[0] (PCR-carrying PID) disabled (`&& false`)
        let _ = cand0;

        if p_pid.probed.i_cat == EsCategory::Audio
            && cand1.is_none_or(|(_, dts_count, _)| dts_count > p_pid.probed.i_dts_count)
        {
            cand1 = Some((p_pid.i_pid, p_pid.probed.i_dts_count, p_pid.probed.i_pcr_count));
        }

        if cand2.is_none()
            && cand1.is_none_or(|(c1_pid, _, _)| c1_pid != p_pid.i_pid)
            && p_pid.probed.i_dts_count > 0
        {
            cand2 = Some((p_pid.i_pid, p_pid.probed.i_pcr_count));
        }

        if cand3.is_none() {
            cand3 = Some((p_pid.i_pid, p_pid.probed.i_pcr_count));
        }

        i_num_pes += 1;
    }

    let candidates: [Option<(u16, i32)>; 4] = [
        cand0,
        cand1.map(|(pid, _, pcr)| (pid, pcr)),
        cand2,
        cand3,
    ];
    for candidate in candidates.into_iter().flatten() {
        i_pcr_pid = candidate.0;
        demux.sys.patfix.b_pcrhasnopcrfield = candidate.1 < 1;
        break;
    }

    if i_num_pes == 0 {
        return Ok(());
    }

    let mut patstream = TsMuxStream {
        i_pid: 0,
        i_stream_type: 0,
        i_continuity_counter: 0x10,
        b_discontinuity: false,
        b_scramble: false,
    };

    let mut pmtprogramstream = TsMuxStream {
        i_pid: i_program_pid,
        i_stream_type: 0,
        i_continuity_counter: 0x00,
        b_discontinuity: false,
        b_scramble: false,
    };

    let pat_packets = build_pat(
        0,
        1,
        &mut patstream,
        &[(i_program_number as u16, pmtprogramstream.i_pid)],
    );
    for pkt in &pat_packets {
        build_pat_callback(&mut demux.sys.pids, pkt);
    }

    if demux.sys.pids.get_pid_mut(i_program_pid).pid_type != TsPidType::Pmt {
        return Err(VlcError::Generic("PAT creation failed".into()));
    }

    let mux_standard = if demux.sys.standard == TsStandard::Atsc {
        TsMuxStandard::Atsc
    } else {
        TsMuxStandard::Dvb
    };

    let mut mapped = Vec::with_capacity(i_num_pes);
    for p_pid in demux.sys.pids.all.values() {
        if !p_pid.is_seen() || p_pid.probed.i_fourcc == VlcFourcc::default() {
            continue;
        }

        let mut fmt = EsFormat::new(p_pid.probed.i_cat, p_pid.probed.i_fourcc);
        fmt.i_original_fourcc = p_pid.probed.i_original_fourcc;

        let mut ts = TsMuxStream {
            i_pid: p_pid.i_pid,
            ..TsMuxStream::default()
        };
        let mut pes = PesMuxStream::default();

        if fill_pmt_es_params(mux_standard, &fmt, &mut ts, &mut pes).is_err() {
            continue;
        }

        // Enforce probed PES stream ID for correct remapping
        pes.i_stream_id = p_pid.probed.i_stream_id as i32;
        ts.i_pid = p_pid.i_pid;

        mapped.push(PesMappedStream {
            pes,
            ts,
            fmt,
            i_mapped_prog: 0,
        });
    }

    let pmt_packets = build_pmt(
        mux_standard,
        1,
        i_pcr_pid,
        i_program_number as u16,
        &mut pmtprogramstream,
        &mapped,
    );
    let program_pid = demux.sys.pids.get_pid_mut(i_program_pid);
    build_pmt_callback(program_pid, &pmt_packets);

    Ok(())
}

/// C-compatible alias for [`missing_pat_pmt_fixup`] (`MissingPATPMTFixup`).
#[allow(non_snake_case)]
#[inline]
pub fn MissingPATPMTFixup(demux: &mut TsDemux) -> VlcResult<()> {
    missing_pat_pmt_fixup(demux)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ts_pes_packet(
        stream_id: u8,
        dts_90khz: Option<Ts90Khz>,
        pcr_90khz: Option<Ts90Khz>,
        es_payload: &[u8],
    ) -> [u8; TS_PACKET_SIZE_188] {
        let mut pkt = [0xFFu8; TS_PACKET_SIZE_188];
        pkt[0] = 0x47;
        pkt[1] = 0x41; // PUSI + PID high
        pkt[2] = 0x00;

        let mut offset = 4usize;
        if let Some(pcr) = pcr_90khz {
            pkt[3] = 0x30; // adaptation + payload
            pkt[4] = 7;
            pkt[5] = 0x10; // PCR flag
            pkt[6] = ((pcr >> 25) & 0xFF) as u8;
            pkt[7] = ((pcr >> 17) & 0xFF) as u8;
            pkt[8] = ((pcr >> 9) & 0xFF) as u8;
            pkt[9] = ((pcr >> 1) & 0xFF) as u8;
            pkt[10] = ((pcr & 0x01) << 7) as u8;
            pkt[11] = 0;
            offset = 12;
        } else {
            pkt[3] = 0x10; // payload only
        }

        // MPEG-2 PES header
        pkt[offset] = 0x00;
        pkt[offset + 1] = 0x00;
        pkt[offset + 2] = 0x01;
        pkt[offset + 3] = stream_id;
        pkt[offset + 4] = 0x00;
        pkt[offset + 5] = 0x00;
        pkt[offset + 6] = 0x80;

        let pes_hdr_len = if let Some(dts) = dts_90khz {
            pkt[offset + 7] = 0xC0; // PTS + DTS flags
            pkt[offset + 8] = 10;
            // Encode PTS and DTS with valid marker bits
            let encode_ts = |dst: &mut [u8], prefix: u8, ts: Ts90Khz| {
                dst[0] = (prefix << 4) | (((ts >> 29) & 0x0E) as u8) | 0x01;
                dst[1] = ((ts >> 22) & 0xFF) as u8;
                dst[2] = (((ts >> 14) & 0xFE) as u8) | 0x01;
                dst[3] = ((ts >> 7) & 0xFF) as u8;
                dst[4] = (((ts << 1) & 0xFE) as u8) | 0x01;
            };
            encode_ts(&mut pkt[offset + 9..offset + 14], 0x03, dts);
            encode_ts(&mut pkt[offset + 14..offset + 19], 0x01, dts);
            19usize
        } else {
            pkt[offset + 7] = 0x00;
            pkt[offset + 8] = 0;
            9usize
        };

        let data_start = offset + pes_hdr_len;
        pkt[data_start..data_start + es_payload.len()].copy_from_slice(es_payload);
        pkt
    }

    #[test]
    fn probe_pes_detects_codecs_and_pat_missing() {
        let mut demux = TsDemux::default();

        // Video PID 0x100 with H.264 start code, PCR, and DTS at 0 and > 1s later
        demux.sys.pids.get_pid_mut(0x100).i_flags = FLAG_SEEN;
        let h264_pkt_1 = make_ts_pes_packet(0xE0, Some(90_000), Some(90_000), &[0x00, 0x00, 0x00, 0x01, 0x67]);
        probe_pes(&mut demux, 0x100, &h264_pkt_1);

        let pid_v = demux.sys.pids.get_pid(0x100).unwrap();
        assert_eq!(pid_v.probed.i_fourcc, VLC_CODEC_H264);
        assert_eq!(pid_v.probed.i_cat, EsCategory::Video);
        assert_eq!(pid_v.probed.i_pcr_count, 1);
        assert_eq!(pid_v.probed.i_dts_count, 1);
        assert_eq!(demux.sys.patfix.status, PatFixStatus::PatWaiting);
        assert_eq!(demux.sys.patfix.i_timesourcepid, 0x100);

        // Second packet > MIN_PAT_INTERVAL (1s = 90_000 ticks) later triggers PAT_MISSING
        let h264_pkt_2 = make_ts_pes_packet(0xE0, Some(180_001), None, &[0x00, 0x00, 0x00, 0x01, 0x65]);
        probe_pes(&mut demux, 0x100, &h264_pkt_2);
        assert_eq!(demux.sys.patfix.status, PatFixStatus::PatMissing);

        // Audio PID 0x101 with ADTS AAC header
        demux.sys.pids.get_pid_mut(0x101).i_flags = FLAG_SEEN;
        let adts_pkt = make_ts_pes_packet(0xC0, Some(95_000), None, &[0xFF, 0xF1, 0x50, 0x80]);
        probe_pes(&mut demux, 0x101, &adts_pkt);
        let pid_a = demux.sys.pids.get_pid(0x101).unwrap();
        assert_eq!(pid_a.probed.i_fourcc, VLC_CODEC_MP4A);
        assert_eq!(pid_a.probed.i_original_fourcc, VLC_FOURCC_ADTS);
        assert_eq!(pid_a.probed.i_cat, EsCategory::Audio);
    }

    #[test]
    fn probe_pes_private_stream_1_dts_and_eac3() {
        let mut demux = TsDemux::default();
        demux.sys.pids.get_pid_mut(0x200).i_flags = FLAG_SEEN;
        demux.sys.pids.get_pid_mut(0x201).i_flags = FLAG_SEEN;

        let dts_pkt = make_ts_pes_packet(0xBD, None, None, &[0x7F, 0xFE, 0x80, 0x01]);
        probe_pes(&mut demux, 0x200, &dts_pkt);
        let p_dts = demux.sys.pids.get_pid(0x200).unwrap();
        assert_eq!(p_dts.probed.i_fourcc, VLC_CODEC_DTS);
        assert_eq!(p_dts.probed.i_cat, EsCategory::Audio);

        let eac3_pkt = make_ts_pes_packet(0xBD, None, None, &[0x0B, 0x77, 0x00, 0x00]);
        probe_pes(&mut demux, 0x201, &eac3_pkt);
        let p_eac3 = demux.sys.pids.get_pid(0x201).unwrap();
        assert_eq!(p_eac3.probed.i_fourcc, VLC_CODEC_EAC3);
        assert_eq!(p_eac3.probed.i_cat, EsCategory::Audio);
    }

    #[test]
    fn missing_pat_pmt_fixup_builds_valid_pat_and_pmt() {
        let mut demux = TsDemux::default();
        // Occupy default PMT PID 1337 to test fallback search in MIN_ES_PID..=MAX_ES_PID
        demux.sys.pids.get_pid_mut(DEFAULT_PATFIX_PROGRAM_PID).i_flags = FLAG_SEEN;

        demux.sys.pids.get_pid_mut(0x100).i_flags = FLAG_SEEN;
        let video_pkt = make_ts_pes_packet(0xE0, Some(90_000), None, &[0x00, 0x00, 0x01, 0xB3]);
        probe_pes(&mut demux, 0x100, &video_pkt);

        demux.sys.pids.get_pid_mut(0x101).i_flags = FLAG_SEEN;
        let audio_pkt = make_ts_pes_packet(0xC0, Some(90_000), None, &[0xFF, 0xFB, 0x90, 0x00]);
        probe_pes(&mut demux, 0x101, &audio_pkt);

        missing_pat_pmt_fixup(&mut demux).expect("PAT/PMT fixup must succeed");

        assert!(demux.sys.patfix.b_pcrhasnopcrfield);
        assert_eq!(demux.sys.pids.pat.psi_packets.len(), 1);
        let pmt_pid = demux.sys.pids.get_pid(MIN_ES_PID).unwrap();
        assert_eq!(pmt_pid.pid_type, TsPidType::Pmt);
        assert_eq!(pmt_pid.psi_packets.len(), 1);

        // Verify PMT table_id (0x02) and valid MPEG-2 CRC32 (section CRC == 0)
        let pmt_pkt = &pmt_pid.psi_packets[0];
        let af_skip = pkt_header_and_af_size(pmt_pkt);
        let payload = &pmt_pkt[af_skip..];
        let sec_start = 1 + payload[0] as usize;
        assert_eq!(payload[sec_start], 0x02);
        let sec_len = (((payload[sec_start + 1] & 0x0F) as usize) << 8) | (payload[sec_start + 2] as usize);
        assert_eq!(mpeg_crc32(&payload[sec_start..sec_start + 3 + sec_len]), 0);
    }

    #[test]
    fn missing_pat_pmt_fixup_noop_when_no_probed_streams() {
        let mut demux = TsDemux::default();
        assert!(missing_pat_pmt_fixup(&mut demux).is_ok());
        assert!(demux.sys.pids.pat.psi_packets.is_empty());
    }
}
