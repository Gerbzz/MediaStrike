//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ps.c` (and its tightly
//! coupled inline helpers from `modules/demux/mpeg/ps.h`, `pes.h`, and `timestamps.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/demux/mpeg/ps.c` (~933 LOC)
//! - Copyright (C) 2004-2009 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

pub const TIME_TEXT: &str = "Trust MPEG timestamps";
pub const TIME_LONGTEXT: &str = "Normally we use the timestamps of the MPEG files \
to calculate position and duration. However sometimes this might not \
be usable. Disable this option to calculate from the bitrate instead.";

pub const PS_PACKET_PROBE: usize = 3;
pub const CDXA_HEADER_SIZE: usize = 44;
pub const CDXA_SECTOR_SIZE: u64 = 2352;
pub const CDXA_SECTOR_HEADER_SIZE: u64 = 24;

pub const PS_STREAM_ID_END_STREAM: u8 = 0xB9;
pub const PS_STREAM_ID_PACK_HEADER: u8 = 0xBA;
pub const PS_STREAM_ID_SYSTEM_HEADER: u8 = 0xBB;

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

pub const PS_PACKET_ID_MASK_VOB: u16 = 0xBD00;
pub const PS_PACKET_ID_MASK_AOB: u16 = 0xA000;
pub const PS_PACKET_ID_MASK_EXTENDED: u16 = 0xFD00;

pub const PS_SPU_ID_OFFSET: u16 = PS_PACKET_ID_MASK_VOB | 0x20;
pub const PS_AOB_PACKET_ID_LPCM: u16 = PS_PACKET_ID_MASK_AOB | 0x00;
pub const PS_AOB_PACKET_ID_MLP: u16 = PS_PACKET_ID_MASK_AOB | 0x01;
pub const PS_VOB_PACKET_ID_MLP: u16 = PS_PACKET_ID_MASK_VOB | 0xA1;

/// 256-0xC0 for normal stream, 256 for VOB stream, 256 for EVOB stream, 8 for AOB stream.
pub const PS_TK_COUNT: usize = 256 + 256 + 256 + 8 - 0xC0;

pub const BLOCK_FLAG_DISCONTINUITY: u32 = 1 << 0;
pub const BLOCK_FLAG_SCRAMBLED: u32 = 1 << 8;

/// Codec FourCCs used by MPEG-PS tracks.
pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc::from_bytes(*b"undf");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MP1V: VlcFourcc = VlcFourcc::from_bytes(*b"mp1v");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_MPEGH: VlcFourcc = VlcFourcc::from_bytes(*b"MHAS");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_DVD_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"lpcm");
pub const VLC_CODEC_DVDA_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"apcm");
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"mlpa");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_SPU: VlcFourcc = VlcFourcc::from_bytes(*b"spu ");
pub const VLC_CODEC_OGT: VlcFourcc = VlcFourcc::from_bytes(*b"ogt ");
pub const VLC_CODEC_CVD: VlcFourcc = VlcFourcc::from_bytes(*b"cvd ");
pub const VLC_CODEC_TELETEXT: VlcFourcc = VlcFourcc::from_bytes(*b"telx");
pub const FOURCC_ADTS: VlcFourcc = VlcFourcc::from_bytes(*b"ADTS");
pub const FOURCC_LATM: VlcFourcc = VlcFourcc::from_bytes(*b"LATM");

/// 90 kHz MPEG timestamp (`ts_90khz_t`).
pub type Ts90kHz = i64;
pub const TS_90KHZ_INVALID: Ts90kHz = -1;

pub const fn from_scale_nz(ts: Ts90kHz) -> VlcTick {
    ts.saturating_mul(100) / 9
}

pub const fn from_scale(ts: Ts90kHz) -> VlcTick {
    VLC_TICK_0 + from_scale_nz(ts)
}

pub const fn vlc_tick_from_samples(samples: u64, rate: u64) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as u128 * samples as u128) / rate as u128) as VlcTick
}

#[inline]
fn get_wbe(b: &[u8]) -> u16 {
    u16::from_be_bytes([b[0], b[1]])
}

/// Demuxer step status matching `VLC_DEMUXER_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(i32)]
pub enum DemuxStatus {
    Error = -1,
    Eof = 0,
    Success = 1,
}

/// Program Stream container variant detected in `Open()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PsFormat {
    #[default]
    MpegPs = 0,
    CdxaPs = 1,
    PsmfPs = 2,
    ImkhPs = 3,
}

/// Media source hint (`enum ps_source`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum PsSource {
    #[default]
    Unknown,
    Vob,
    Aob,
}

/// Track codec mapping override (`enum ps_mapping_override_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PsMappingOverride {
    None,
    Mpeg2Only,
    Psmf,
}

/// Audio subset of `es_format_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioFormat {
    pub channels: u32,
    pub rate: u32,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub packetized: bool,
    pub priority: i32,
    pub language: Option<String>,
    pub audio: AudioFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::new(EsCategory::Unknown, VlcFourcc(0))
    }
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: VlcFourcc(0),
            id: -1,
            packetized: true,
            priority: 0,
            language: None,
            audio: AudioFormat::default(),
        }
    }

    pub fn change(&mut self, cat: EsCategory, codec: VlcFourcc) {
        self.cat = cat;
        self.codec = codec;
        self.original_fourcc = VlcFourcc(0);
        self.language = None;
        self.audio = AudioFormat::default();
    }
}

/// Elementary stream output handle (`es_out_id_t *`).
pub type EsOutId = u64;

/// Track state (`ps_track_t`).
#[derive(Debug, Clone)]
pub struct PsTrack {
    pub configured: bool,
    pub updated: bool,
    pub skip: i32,
    pub id: i32,
    pub next_block_flags: u32,
    pub es: Option<EsOutId>,
    pub fmt: EsFormat,
    pub first_pts: VlcTick,
    pub last_pts: VlcTick,
}

impl Default for PsTrack {
    fn default() -> Self {
        Self {
            configured: false,
            updated: false,
            skip: 0,
            id: 0,
            next_block_flags: 0,
            es: None,
            fmt: EsFormat::new(EsCategory::Unknown, VlcFourcc(0)),
            first_pts: VLC_TICK_INVALID,
            last_pts: VLC_TICK_INVALID,
        }
    }
}

/// Descriptors parsed from PSM (`ps_descriptors_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PsDescriptors {
    pub lang: Option<[u8; 3]>,
}

/// Program stream map entry (`ps_es_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsEs {
    pub stream_type: u8,
    pub id: u16,
    pub desc: PsDescriptors,
}

/// Program stream map (`ps_psm_t`).
#[derive(Debug, Clone)]
pub struct PsPsm {
    pub version: u8,
    pub es: Vec<PsEs>,
    pub unique_ext_desc: PsDescriptors,
}

impl Default for PsPsm {
    fn default() -> Self {
        Self {
            version: 0xFF,
            es: Vec::new(),
            unique_ext_desc: PsDescriptors::default(),
        }
    }
}

impl PsPsm {
    pub fn clear(&mut self) {
        self.es.clear();
    }
}

/// Parsed PES header (`ts_pes_header_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PesHeader {
    pub dts: Ts90kHz,
    pub pts: Ts90kHz,
    pub stream_id: u8,
    pub scrambling: bool,
    pub size: usize,
}

impl Default for PesHeader {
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

/// Stream abstraction mirroring `stream_t` operations used by `ps.c`.
pub trait PsStream {
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]>;
    fn skip(&mut self, len: usize) -> VlcResult<usize>;
    fn read_block(&mut self, len: usize) -> VlcResult<VlcFrame>;
    fn tell(&self) -> u64;
    fn size(&self) -> Option<u64>;
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
    fn can_seek(&self) -> bool;
    fn url(&self) -> Option<&str>;
}

/// In-memory byte-buffer `PsStream` implementation.
#[derive(Debug, Clone)]
pub struct MemoryPsStream {
    data: Vec<u8>,
    pos: usize,
    seekable: bool,
    url: Option<String>,
}

impl MemoryPsStream {
    pub fn new(data: Vec<u8>, seekable: bool, url: Option<String>) -> Self {
        Self {
            data,
            pos: 0,
            seekable,
            url,
        }
    }
}

impl PsStream for MemoryPsStream {
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        if self.pos >= self.data.len() {
            return Ok(&[]);
        }
        let end = self.pos.saturating_add(len).min(self.data.len());
        Ok(&self.data[self.pos..end])
    }

    fn skip(&mut self, len: usize) -> VlcResult<usize> {
        let avail = self.data.len().saturating_sub(self.pos);
        let skipped = len.min(avail);
        self.pos += skipped;
        Ok(skipped)
    }

    fn read_block(&mut self, len: usize) -> VlcResult<VlcFrame> {
        if self.pos >= self.data.len() || len == 0 {
            return Err(VlcError::Eof);
        }
        let avail = self.data.len() - self.pos;
        let take = len.min(avail);
        let end = self.pos + take;
        let slice = self.data[self.pos..end].to_vec();
        self.pos = end;
        Ok(VlcFrame::new(slice))
    }

    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".into()));
        }
        let p = pos as usize;
        if p > self.data.len() {
            return Err(VlcError::InvalidArg("seek past EOF".into()));
        }
        self.pos = p;
        Ok(())
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }
}

/// Elementary stream output sink mirroring `es_out_t`.
pub trait PsEsOut {
    fn add_es(&mut self, fmt: &EsFormat) -> EsOutId;
    fn del_es(&mut self, id: EsOutId);
    fn is_es_selected(&self, id: EsOutId) -> bool;
    fn set_pcr(&mut self, pcr: VlcTick);
    fn reset_pcr(&mut self);
    fn send(&mut self, id: EsOutId, frame: VlcFrame);
}

/// Recording `PsEsOut` implementation for testing and standalone demuxing.
#[derive(Debug, Default)]
pub struct RecordingEsOut {
    next_id: EsOutId,
    pub tracks: Vec<(EsOutId, EsFormat, bool)>,
    pub pcrs: Vec<VlcTick>,
    pub pcr_resets: usize,
    pub packets: Vec<(EsOutId, VlcFrame)>,
}

impl RecordingEsOut {
    pub fn new() -> Self {
        Self::default()
    }
}

impl PsEsOut for RecordingEsOut {
    fn add_es(&mut self, fmt: &EsFormat) -> EsOutId {
        self.next_id += 1;
        let id = self.next_id;
        self.tracks.push((id, fmt.clone(), true));
        id
    }

    fn del_es(&mut self, id: EsOutId) {
        for (tid, _, active) in &mut self.tracks {
            if *tid == id {
                *active = false;
            }
        }
    }

    fn is_es_selected(&self, id: EsOutId) -> bool {
        self.tracks
            .iter()
            .find(|(tid, _, _)| *tid == id)
            .map(|(_, _, active)| *active)
            .unwrap_or(false)
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn reset_pcr(&mut self) {
        self.pcr_resets += 1;
    }

    fn send(&mut self, id: EsOutId, frame: VlcFrame) {
        self.packets.push((id, frame));
    }
}

/// Options supplied when opening `PsDemuxer`.
#[derive(Debug, Clone)]
pub struct PsOpenOptions {
    pub demux_url: Option<String>,
    pub force: bool,
    pub preparsing: bool,
    pub trust_timestamps: bool,
}

impl Default for PsOpenOptions {
    fn default() -> Self {
        Self {
            demux_url: None,
            force: false,
            preparsing: false,
            trust_timestamps: true,
        }
    }
}

/// Control queries mirroring `DEMUX_*` in `Control()`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DemuxControl {
    CanSeek,
    GetTitle,
    GetSeekpoint,
    GetPosition,
    SetPosition(f64),
    GetTime,
    GetLength,
    SetTime(VlcTick),
    TestAndClearFlags(u32),
}

/// Control responses from `PsDemuxer::control()`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DemuxControlReply {
    Bool(bool),
    Int(i32),
    Float(f64),
    Tick(VlcTick),
    Flags(u32),
    Ack,
}

/// MPEG-2 PES PTS/DTS extraction (`GetPESTimestamp`).
pub fn get_pes_timestamp(data: &[u8]) -> Ts90kHz {
    ((data[0] as i64 & 0x0E) << 29)
        | ((data[1] as i64) << 22)
        | ((data[2] as i64 & 0xFE) << 14)
        | ((data[3] as i64) << 7)
        | ((data[4] as i64) >> 1)
}

/// Validated PES PTS/DTS extraction (`ExtractPESTimestamp`).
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

/// PS SCR timestamp as defined in H.222 2.5.3.2 (`ExtractPackHeaderTimestamp`).
pub fn extract_pack_header_timestamp(data: &[u8]) -> Ts90kHz {
    ((data[0] as i64 & 0x38) << 27)
        | ((data[0] as i64 & 0x03) << 28)
        | ((data[1] as i64) << 20)
        | ((data[2] as i64 & 0xF8) << 12)
        | ((data[2] as i64 & 0x03) << 13)
        | ((data[3] as i64) << 5)
        | ((data[4] as i64) >> 3)
}

/// Parse PES header (`ParsePESHeader`).
pub fn parse_pes_header(header: &[u8]) -> VlcResult<PesHeader> {
    if header.len() < 9 || header[0] != 0 || header[1] != 0 || header[2] != 1 {
        return Err(VlcError::Generic("invalid PES header".into()));
    }

    let mut h = PesHeader {
        stream_id: header[3],
        ..PesHeader::default()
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
                while cur < 23 && header[cur] == 0xFF {
                    cur += 1;
                    if header.len() < cur + 1 {
                        return Err(VlcError::Generic("truncated MPEG-1 PES".into()));
                    }
                }
                if cur == 23 {
                    return Err(VlcError::Generic("too much MPEG-1 stuffing".into()));
                }
                if (header[cur] & 0xC0) == 0x40 {
                    cur += 2;
                }
                if header.len() < cur + 1 {
                    return Err(VlcError::Generic("truncated MPEG-1 PES".into()));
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
                    if (header[cur] & 0xFF) != 0x0F {
                        return Err(VlcError::Generic("invalid MPEG-1 PES marker".into()));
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

/// Map PS stream ID to track table index (`ps_id_to_tk`).
pub fn ps_id_to_tk(id: u32) -> usize {
    if id < 0xC0 {
        return 0;
    }
    if id <= 0xFF {
        return (id - 0xC0) as usize;
    }
    if (id & 0xFF00) == PS_PACKET_ID_MASK_VOB as u32 {
        return (256 - 0xC0) + (id & 0xFF) as usize;
    }
    if (id & 0xFF00) == PS_PACKET_ID_MASK_EXTENDED as u32 {
        return (512 - 0xC0) + (id & 0xFF) as usize;
    }
    debug_assert_eq!(id & 0xFF00, PS_PACKET_ID_MASK_AOB as u32);
    (768 - 0xC0) + (id & 0x07) as usize
}

pub fn ps_id_to_type(psm: &PsPsm, id: u16) -> u8 {
    psm.es
        .iter()
        .find(|e| e.id == id)
        .map(|e| e.stream_type)
        .unwrap_or(0)
}

pub fn ps_id_to_lang(psm: &PsPsm, id: u16) -> Option<[u8; 3]> {
    psm.es
        .iter()
        .find(|e| e.id == id)
        .and_then(|e| e.desc.lang)
}

pub fn ps_is_h264(data: &[u8]) -> bool {
    let startcode = [0u8, 0, 1];
    if data.len() < 9 || (data[0..3] == startcode && data[1..4] == startcode) {
        return false;
    }
    let mut flags = 0u8;
    let mut pos = 0usize;
    while data.len() - pos > 5 {
        if data[pos..pos + 3] == startcode {
            let b3 = data[pos + 3];
            if b3 == 0x67 {
                flags ^= 0x01;
            } else if b3 == 0x68 {
                flags ^= 0x02;
            } else if (b3 & 0x80) != 0 {
                return false;
            } else if (b3 & 0x1F) > 23 || (b3 & 0x1F) < 1 {
                return false;
            } else if (b3 & 0x1F) < 6 {
                return flags == 0x03;
            }
        }
        pos += 1;
    }
    false
}

pub fn ps_is_eac3(data: &[u8]) -> bool {
    if data.len() < 8 || data[0] != 0x0B || data[1] != 0x77 {
        return false;
    }
    let bsid = data[5] >> 3;
    bsid > 10 && bsid <= 16
}

/// Fill `PsTrack` format and skip count from stream ID and optional PSM/packet (`ps_track_fill`).
pub fn ps_track_fill(
    tk: &mut PsTrack,
    psm: &PsPsm,
    id: i32,
    pkt: Option<&[u8]>,
    map_opt: PsMappingOverride,
) -> VlcResult<()> {
    let mpeg2_only = map_opt == PsMappingOverride::Mpeg2Only;
    tk.skip = 0;
    tk.id = id;

    if map_opt == PsMappingOverride::Psmf {
        tk.fmt.change(EsCategory::Unknown, VlcFourcc(0));
        tk.fmt.id = id;
        return Ok(());
    }

    let uid = id as u32;
    if (uid & 0xFF00) == PS_PACKET_ID_MASK_VOB as u32 {
        let low = (uid & 0xFF) as u8;
        if (low & 0xF8) == 0x88 || (low & 0xF8) == 0x98 {
            tk.fmt.change(EsCategory::Audio, VLC_CODEC_DTS);
            tk.skip = 4;
        } else if (low & 0xF8) == 0x80 || (low & 0xF0) == 0xC0 {
            let mut eac3 = false;
            if (low & 0xF0) == 0xC0 {
                let p = pkt.ok_or_else(|| VlcError::Generic("missing packet".into()))?;
                if p.len() < 9 {
                    return Err(VlcError::Generic("short packet".into()));
                }
                let start = 9 + p[8] as usize;
                if start + 9 < p.len() {
                    eac3 = ps_is_eac3(&p[start + 4..]);
                }
            }
            tk.fmt.change(
                EsCategory::Audio,
                if eac3 { VLC_CODEC_EAC3 } else { VLC_CODEC_A52 },
            );
            tk.skip = 4;
        } else if (low & 0xFC) == 0x00 {
            tk.fmt.change(EsCategory::Spu, VLC_CODEC_CVD);
        } else if low == 0x0B {
            let eac3 = pkt
                .map(|p| p.len() > 8 && p.get(9..).map(ps_is_eac3).unwrap_or(false))
                .unwrap_or(false);
            tk.fmt.change(
                EsCategory::Audio,
                if eac3 { VLC_CODEC_EAC3 } else { VLC_CODEC_A52 },
            );
        } else if low == 0x10 {
            tk.fmt.change(EsCategory::Spu, VLC_CODEC_TELETEXT);
        } else if (low & 0xE0) == 0x20 {
            tk.fmt.change(EsCategory::Spu, VLC_CODEC_SPU);
            tk.skip = 1;
        } else if low == 0x70 {
            tk.fmt.change(EsCategory::Spu, VLC_CODEC_OGT);
        } else if (low & 0xF0) == 0xA0 {
            tk.fmt.change(EsCategory::Audio, VLC_CODEC_DVD_LPCM);
            tk.skip = 1;
        } else if (low & 0xF0) == 0xB0 {
            tk.fmt.change(EsCategory::Audio, VLC_CODEC_TRUEHD);
            tk.skip = 5;
        } else {
            tk.fmt.change(EsCategory::Unknown, VlcFourcc(0));
            return Err(VlcError::Generic("unknown VOB sub-id".into()));
        }
    } else if (uid & 0xFF00) == PS_PACKET_ID_MASK_EXTENDED as u32 {
        let sub_id = (uid & 0xFF) as u8;
        if (0x55..=0x5F).contains(&sub_id) || (0x75..=0x7F).contains(&sub_id) {
            tk.fmt.change(EsCategory::Video, VLC_CODEC_VC1);
        } else {
            tk.fmt.change(EsCategory::Unknown, VlcFourcc(0));
            return Err(VlcError::Generic("unknown extended sub-id".into()));
        }
    } else if (uid & 0xFF00) == PS_PACKET_ID_MASK_AOB as u32 {
        let sub_id = (uid & 0x07) as u8;
        if sub_id == 0 {
            tk.fmt.change(EsCategory::Audio, VLC_CODEC_DVDA_LPCM);
            tk.skip = 1;
        } else if sub_id == 1 {
            tk.fmt.change(EsCategory::Audio, VLC_CODEC_MLP);
            tk.skip = -1;
        } else {
            tk.fmt.change(EsCategory::Unknown, VlcFourcc(0));
            return Err(VlcError::Generic("unknown AOB sub-id".into()));
        }
    } else {
        let stream_type = ps_id_to_type(psm, id as u16);
        tk.fmt.change(EsCategory::Unknown, VlcFourcc(0));

        if (uid & 0xF0) == 0xE0 {
            match stream_type {
                0x01 => {
                    tk.fmt.change(EsCategory::Video, VLC_CODEC_MPGV);
                    tk.fmt.original_fourcc = VLC_CODEC_MP1V;
                }
                0x02 => tk.fmt.change(EsCategory::Video, VLC_CODEC_MPGV),
                0x10 => tk.fmt.change(EsCategory::Video, VLC_CODEC_MP4V),
                0x1B => tk.fmt.change(EsCategory::Video, VLC_CODEC_H264),
                0x24 => tk.fmt.change(EsCategory::Video, VLC_CODEC_HEVC),
                _ if id == 0xE2 || id == 0xE3 => {
                    tk.fmt.change(EsCategory::Video, VLC_CODEC_H264);
                }
                _ => {
                    let is_h264 = if stream_type == 0x00 {
                        if let Some(p) = pkt {
                            p.len() > 14
                                && p.len() > 14 + p[8] as usize
                                && ps_is_h264(&p[9 + p[8] as usize..])
                        } else {
                            false
                        }
                    } else {
                        false
                    };
                    if is_h264 {
                        tk.fmt.change(EsCategory::Video, VLC_CODEC_H264);
                    } else if tk.fmt.cat == EsCategory::Unknown && (pkt.is_some() || mpeg2_only) {
                        tk.fmt.change(EsCategory::Video, VLC_CODEC_MPGV);
                    }
                }
            }
        } else if (uid & 0xE0) == 0xC0 {
            match stream_type {
                0x03 | 0x04 => tk.fmt.change(EsCategory::Audio, VLC_CODEC_MPGA),
                0x0F => {
                    tk.fmt.change(EsCategory::Audio, VLC_CODEC_MP4A);
                    tk.fmt.original_fourcc = FOURCC_ADTS;
                }
                0x11 => {
                    tk.fmt.change(EsCategory::Audio, VLC_CODEC_MP4A);
                    tk.fmt.original_fourcc = FOURCC_LATM;
                }
                0x2D => tk.fmt.change(EsCategory::Audio, VLC_CODEC_MPEGH),
                _ => {
                    if tk.fmt.cat == EsCategory::Unknown {
                        tk.fmt.change(EsCategory::Audio, VLC_CODEC_MPGA);
                    }
                }
            }
        } else if tk.fmt.cat == EsCategory::Unknown {
            return Err(VlcError::Generic("unknown stream id".into()));
        }
    }

    tk.fmt.packetized = false;
    tk.fmt.priority = (!id) & 0x0F;

    if let Some(lang) = ps_id_to_lang(psm, id as u16) {
        if let Ok(s) = std::str::from_utf8(&lang) {
            tk.fmt.language = Some(s.to_string());
        } else {
            tk.fmt.language = Some(lang.iter().map(|&b| b as char).collect());
        }
    }

    if tk.fmt.cat != EsCategory::Unknown || pkt.is_some() {
        Ok(())
    } else {
        Err(VlcError::Generic("unconfigured ES".into()))
    }
}

/// Return the ID of a PES packet (`ps_pkt_id`).
pub fn ps_pkt_id(pkt: &[u8], source: PsSource) -> i32 {
    if pkt.len() < 4 {
        return 0;
    }
    if pkt[3] == STREAM_ID_PRIVATE_STREAM_1 {
        let mut sub_id = 0u8;
        if pkt.len() >= 9 && pkt.len() > 9 + pkt[8] as usize {
            let start = 9 + pkt[8] as usize;
            sub_id = pkt[start];

            if sub_id == 0xA0 && pkt.len() >= start + 7 && pkt[start + 6] != 0x80 {
                return (PS_PACKET_ID_MASK_AOB | (sub_id as u16 & 0x01)) as i32;
            }
            if sub_id == 0xA1 && source == PsSource::Aob {
                return (PS_PACKET_ID_MASK_AOB | (sub_id as u16 & 0x01)) as i32;
            }
        }
        return (PS_PACKET_ID_MASK_VOB | sub_id as u16) as i32;
    }

    if pkt.len() >= 9
        && pkt[3] == STREAM_ID_EXTENDED_STREAM_ID
        && (pkt[6] & 0xC0) == 0x80
        && (pkt[7] & 0x01) == 0x01
    {
        let flags = pkt[7];
        let mut skip = 9usize;

        if (flags & 0x80) != 0 {
            skip += 5;
            if (flags & 0x40) != 0 {
                skip += 5;
            }
        }
        if (flags & 0x20) != 0 {
            skip += 6;
        }
        if (flags & 0x10) != 0 {
            skip += 3;
        }
        if (flags & 0x08) != 0 {
            skip += 1;
        }
        if (flags & 0x04) != 0 {
            skip += 1;
        }
        if (flags & 0x02) != 0 {
            skip += 2;
        }

        if skip < pkt.len() && (pkt[skip] & 0x01) != 0 {
            let flags2 = pkt[skip];
            skip += 1;
            if (flags2 & 0x80) != 0 {
                skip += 16;
            }
            if (flags2 & 0x40) != 0 && skip < pkt.len() {
                skip += 1 + pkt[skip] as usize;
            }
            if (flags2 & 0x20) != 0 {
                skip += 2;
            }
            if (flags2 & 0x10) != 0 {
                skip += 2;
            }
            if skip + 1 < pkt.len() {
                let ext_field_len = pkt[skip] & 0x7F;
                if ext_field_len >= 1 {
                    let ext_flag = (pkt[skip + 1] >> 7) & 0x01;
                    if ext_flag == 0 {
                        return (PS_PACKET_ID_MASK_EXTENDED | (pkt[skip + 1] & 0x7F) as u16) as i32;
                    }
                }
            }
        }
    }

    pkt[3] as i32
}

/// Return the size of the next PS packet (`ps_pkt_size`), or `-1` if indeterminate.
pub fn ps_pkt_size(p: &[u8]) -> isize {
    if p.len() < 4 {
        return -1;
    }
    match p[3] {
        PS_STREAM_ID_END_STREAM => 4,
        PS_STREAM_ID_PACK_HEADER => {
            if p.len() > 4 {
                if p.len() >= 14 && (p[4] >> 6) == 0x01 {
                    return (14 + (p[13] & 0x07)) as isize;
                }
                if p.len() >= 12 && (p[4] >> 4) == 0x02 {
                    return 12;
                }
            }
            -1
        }
        _ => {
            if p.len() >= 6 {
                (6 + get_wbe(&p[4..6])) as isize
            } else {
                -1
            }
        }
    }
}

/// Parse a PACK header (`ps_pkt_parse_pack`), returning `(scr, mux_rate)`.
pub fn ps_pkt_parse_pack(pkt: &[u8]) -> VlcResult<(VlcTick, i32)> {
    let (scr_90khz, mux_rate) = if pkt.len() >= 14 && (pkt[4] >> 6) == 0x01 {
        // H.222 MPEG-2 Pack Header
        let scr = extract_pack_header_timestamp(&pkt[4..]);
        let rate = ((pkt[10] as i32) << 14) | ((pkt[11] as i32) << 6) | ((pkt[12] as i32) >> 2);
        (scr, rate)
    } else if pkt.len() >= 12 && (pkt[4] >> 4) == 0x02 {
        // ISO 11172-1 MPEG-1 Pack Header
        let scr = extract_pes_timestamp(&pkt[4..], 0x02)
            .ok_or_else(|| VlcError::Generic("invalid MPEG-1 pack SCR".into()))?;
        let rate = (((pkt[9] & 0x7F) as i32) << 15)
            | ((pkt[10] as i32) << 7)
            | ((pkt[11] as i32) >> 1);
        (scr, rate)
    } else {
        return Err(VlcError::Generic("invalid pack header".into()));
    };

    Ok((from_scale(scr_90khz), mux_rate))
}

/// Parse a SYSTEM header (`ps_pkt_parse_system`).
pub fn ps_pkt_parse_system(pkt: &[u8], psm: &PsPsm, tk: &mut [PsTrack]) -> VlcResult<()> {
    if pkt.len() < 12 {
        return Err(VlcError::Generic("short system header".into()));
    }
    let mut pos = 12usize;
    while pos < pkt.len() && (pkt[pos] & 0x80) != 0 {
        let mut id = pkt[pos] as i32;
        if id == 0xB7 {
            if pkt.len() - pos < 6 {
                return Err(VlcError::Generic("truncated extended system entry".into()));
            }
            id = (PS_PACKET_ID_MASK_EXTENDED | (pkt[pos + 2] & 0x7F) as u16) as i32;
            pos += 6;
        } else {
            if pkt.len() - pos < 3 {
                return Err(VlcError::Generic("truncated system entry".into()));
            }
            pos += 3;
        }

        if id < 0xC0 {
            continue;
        }
        let tk_idx = ps_id_to_tk(id as u32);
        if tk_idx < tk.len() && !tk[tk_idx].configured {
            let _ = ps_track_fill(
                &mut tk[tk_idx],
                psm,
                id,
                None,
                PsMappingOverride::None,
            );
        }
    }
    Ok(())
}

/// Parse a PES packet and strip header/extra bytes (`ps_pkt_parse_pes`).
pub fn ps_pkt_parse_pes(pes: &mut VlcFrame, skip_extra: i32) -> VlcResult<()> {
    let pesh = parse_pes_header(&pes.data)?;
    let mut skip = pesh.size;

    if pesh.scrambling {
        pes.flags |= BLOCK_FLAG_SCRAMBLED;
    }

    if skip_extra >= 0 {
        skip += skip_extra as usize;
    } else if pes.data.len() > skip + 3
        && (ps_pkt_id(&pes.data, PsSource::Aob) == PS_AOB_PACKET_ID_MLP as i32
            || ps_pkt_id(&pes.data, PsSource::Vob) == PS_VOB_PACKET_ID_MLP as i32)
    {
        skip += 4 + pes.data[skip + 3] as usize;
    }

    if pes.data.len() <= skip {
        return Err(VlcError::Generic("empty PES payload after header".into()));
    }

    pes.data.drain(..skip);

    if pesh.pts != TS_90KHZ_INVALID {
        pes.pts = from_scale(pesh.pts);
        if pesh.dts != TS_90KHZ_INVALID {
            pes.dts = from_scale(pesh.dts);
        } else {
            pes.dts = pes.pts;
        }
    }

    Ok(())
}

fn ps_parse_descriptors(mut data: &[u8], desc: &mut PsDescriptors) {
    while data.len() > 3 && data.len() > 2 + data[1] as usize {
        if data[0] == 0x0A && data.len() >= 6 {
            desc.lang = Some([data[2], data[3], data[4]]);
        }
        let desc_size = data[1] as usize;
        data = &data[2 + desc_size..];
    }
}

/// Parse a Program Stream Map and update track formats (`ps_psm_fill`).
pub fn ps_psm_fill(psm: &mut PsPsm, buffer: &[u8], tk: &mut [PsTrack]) -> VlcResult<()> {
    if buffer.len() < 10 || buffer[3] != STREAM_ID_PROGRAM_STREAM_MAP {
        return Err(VlcError::Generic("invalid PSM packet".into()));
    }

    let length = get_wbe(&buffer[4..6]) as usize + 6;
    if length > buffer.len() {
        return Err(VlcError::Generic("PSM truncated".into()));
    }

    if (buffer[6] & 0x80) == 0 {
        return Err(VlcError::Generic("PSM not current".into()));
    }

    let single_extension = (buffer[6] & 0x40) != 0;
    let version = buffer[6] & 0xF8;
    if psm.version == version {
        return Err(VlcError::Generic("unchanged PSM version".into()));
    }

    psm.clear();

    let mut info_length = get_wbe(&buffer[8..10]) as usize;
    if info_length + 10 > length {
        return Err(VlcError::Generic("invalid PSM info_length".into()));
    }

    let mut es_base = 12 + info_length;
    while es_base + 4 < length {
        let stream_type = buffer[es_base];
        let mut id = buffer[es_base + 1] as u16;
        info_length = get_wbe(&buffer[es_base + 2..es_base + 4]) as usize;

        let mut es_entry = PsEs {
            stream_type,
            id,
            desc: PsDescriptors::default(),
        };

        if es_base + 4 + info_length > length {
            psm.es.push(es_entry);
            break;
        }

        if id == STREAM_ID_EXTENDED_STREAM_ID as u16 && !single_extension {
            if info_length < 3 {
                psm.es.push(es_entry);
                break;
            }
            id = (id << 8) | (buffer[es_base + 6] & 0x7F) as u16;
            es_entry.id = id;
            ps_parse_descriptors(
                &buffer[es_base + 7..es_base + 4 + info_length],
                &mut psm.unique_ext_desc,
            );
        } else {
            ps_parse_descriptors(
                &buffer[es_base + 4..es_base + 4 + info_length],
                &mut es_entry.desc,
            );
        }

        psm.es.push(es_entry);
        es_base += 4 + info_length;
    }

    psm.version = version;

    for track in tk.iter_mut() {
        if !track.configured {
            continue;
        }
        let mut tk_tmp = PsTrack::default();
        if ps_track_fill(
            &mut tk_tmp,
            psm,
            track.id,
            Some(buffer),
            PsMappingOverride::None,
        )
        .is_err()
        {
            continue;
        }
        if tk_tmp.fmt.codec == track.fmt.codec {
            continue;
        }
        tk_tmp.configured = true;
        tk_tmp.updated = true;
        tk_tmp.es = track.es;
        *track = tk_tmp;
    }

    Ok(())
}

/// Resynchronize stream onto the next PS system start code (`ps_pkt_resynch`).
///
/// Returns `-1` on EOF/error, `0` when garbage was skipped without finding a sync code
/// within 512 bytes, or `1` when aligned on a valid start code.
pub fn ps_pkt_resynch(stream: &mut dyn PsStream, format: PsFormat, have_pack: bool) -> i32 {
    let Ok(p4) = stream.peek(4) else {
        return -1;
    };
    if p4.len() < 4 {
        return -1;
    }
    if p4[0] == 0 && p4[1] == 0 && p4[2] == 1 && p4[3] >= PS_STREAM_ID_END_STREAM {
        return 1;
    }

    let buf = match stream.peek(512) {
        Ok(b) if b.len() >= 4 => b.to_vec(),
        _ => return -1,
    };

    const CDXA_SYNC_CODE: [u8; 12] = [
        0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00,
    ];

    let mut pos = 0usize;
    let mut skip = 0usize;

    loop {
        let rem = buf.len() - pos;
        if rem < 4 {
            break;
        }
        if format == PsFormat::CdxaPs
            && skip == 0
            && rem >= 48
            && buf[pos + 24..pos + 36] == CDXA_SYNC_CODE
        {
            pos += 48;
            skip += 48;
            continue;
        }
        if buf[pos] == 0
            && buf[pos + 1] == 0
            && buf[pos + 2] == 1
            && buf[pos + 3] >= PS_STREAM_ID_END_STREAM
            && (!have_pack || buf[pos + 3] == PS_STREAM_ID_PACK_HEADER)
        {
            return match stream.skip(skip) {
                Ok(n) if n == skip => 1,
                _ => -1,
            };
        }
        pos += 1;
        skip += 1;
    }

    match stream.skip(skip) {
        Ok(n) if n == skip => 0,
        _ => -1,
    }
}

/// Read the next complete PS packet from the stream (`ps_pkt_read`).
pub fn ps_pkt_read(stream: &mut dyn PsStream) -> Option<VlcFrame> {
    let peek14 = stream.peek(14).ok()?;
    if peek14.len() < 4 {
        return None;
    }
    let stream_id = peek14[3];
    let size = ps_pkt_size(peek14);

    if size <= 6 && stream_id > PS_STREAM_ID_PACK_HEADER {
        let mut scan_size = 6usize;
        loop {
            let peek = stream.peek(scan_size + 1024).ok()?;
            if peek.len() <= scan_size + 4 {
                return None;
            }
            while scan_size <= peek.len() - 4 {
                if peek[scan_size] == 0x00
                    && peek[scan_size + 1] == 0x00
                    && peek[scan_size + 2] == 0x01
                    && peek[scan_size + 3] >= PS_STREAM_ID_END_STREAM
                {
                    return stream.read_block(scan_size).ok();
                }
                scan_size += 1;
            }
        }
    } else if size > 0 {
        stream.read_block(size as usize).ok()
    } else {
        None
    }
}

/// MPEG Program Stream demuxer state (`demux_sys_t` + `Open`/`Close`/`Demux`/`Control`).
#[derive(Debug, Clone)]
pub struct PsDemuxer {
    pub psm: PsPsm,
    pub tk: Vec<PsTrack>,

    pub pack_scr: VlcTick,
    pub first_scr: VlcTick,
    pub scr: VlcTick,
    pub scr_track_id: i64,
    pub mux_rate: i32,
    pub length: VlcTick,
    pub time_track_index: i32,
    pub current_pts: VlcTick,
    pub start_byte: u64,
    pub lastpack_byte: u64,

    pub aob_mlp_count: i32,

    pub lost_sync: bool,
    pub have_pack: bool,
    pub bad_scr: bool,
    pub seekable: bool,
    pub format: PsFormat,
    pub source: PsSource,

    pub current_title: i32,
    pub current_seekpoint: i32,
    pub updates: u32,
    pub trust_timestamps: bool,
}

impl PsDemuxer {
    /// Open and probe an MPEG Program Stream (`Open`).
    pub fn open(stream: &mut dyn PsStream, opts: PsOpenOptions) -> VlcResult<Self> {
        let mut offset = 0usize;
        let mut skip = 0usize;
        let mut max_packets = PS_PACKET_PROBE;
        let mut format = PsFormat::MpegPs;

        {
            let peek = stream.peek(16)?;
            if peek.len() < 16 {
                return Err(VlcError::Generic("stream too short for PS probe".into()));
            }
            if opts.demux_url.as_deref() == Some("psmf://") {
                format = PsFormat::PsmfPs;
            } else if &peek[0..4] == b"IMKH" {
                skip = 40;
                format = PsFormat::ImkhPs;
                max_packets = 0;
            } else if &peek[0..4] == b"RIFF" && &peek[8..12] == b"CDXA" {
                format = PsFormat::CdxaPs;
                max_packets = 0;
                skip = CDXA_HEADER_SIZE;
            } else if opts.force {
                max_packets = 0;
            }
        }

        for _ in 0..max_packets {
            let peek = stream.peek(offset + 16)?;
            if peek.len() < offset + 16 {
                return Err(VlcError::Generic("truncated PS packet during probe".into()));
            }
            let header = &peek[offset..offset + 16];
            if header[0..3] != [0x00, 0x00, 0x01]
                || ((header[3] & 0xB0) != 0xB0
                    && !(0xC0..=0xEF).contains(&header[3])
                    && header[3] != STREAM_ID_EXTENDED_STREAM_ID
                    && header[3] != STREAM_ID_PROGRAM_STREAM_DIRECTORY)
            {
                return Err(VlcError::Generic("invalid PS start code".into()));
            }
            let pes_size = ps_pkt_size(header);
            if pes_size < 5 {
                return Err(VlcError::Generic("invalid PS packet size".into()));
            }
            offset += pes_size as usize;
        }

        if skip > 0 && !opts.preparsing {
            let skipped = stream.skip(skip)?;
            if skipped != skip {
                return Err(VlcError::Generic("failed to skip container header".into()));
            }
        }

        let mut source = PsSource::Unknown;
        if let Some(url) = stream.url() {
            if url.len() >= 4 {
                let tail = &url[url.len() - 4..];
                if tail.eq_ignore_ascii_case(".AOB") {
                    source = PsSource::Aob;
                } else if tail.eq_ignore_ascii_case(".VOB") {
                    source = PsSource::Vob;
                }
            }
        }

        let seekable = stream.can_seek();

        Ok(Self {
            psm: PsPsm::default(),
            tk: vec![PsTrack::default(); PS_TK_COUNT],
            pack_scr: VLC_TICK_INVALID,
            first_scr: VLC_TICK_INVALID,
            scr: VLC_TICK_INVALID,
            scr_track_id: 0,
            mux_rate: 0,
            length: VLC_TICK_INVALID,
            time_track_index: -1,
            current_pts: VLC_TICK_INVALID,
            start_byte: skip as u64,
            lastpack_byte: skip as u64,
            aob_mlp_count: 0,
            lost_sync: false,
            have_pack: false,
            bad_scr: false,
            seekable,
            format,
            source,
            current_title: 0,
            current_seekpoint: 0,
            updates: 0,
            trust_timestamps: opts.trust_timestamps,
        })
    }

    /// Close demuxer and delete all active ES tracks (`Close`).
    pub fn close(&mut self, out: &mut dyn PsEsOut) {
        for track in &mut self.tk {
            if track.configured {
                if let Some(es) = track.es.take() {
                    out.del_es(es);
                }
            }
            track.fmt = EsFormat::default();
        }
        self.psm.clear();
    }

    fn create_or_update_es(&mut self, out: &mut dyn PsEsOut) {
        for track in &mut self.tk {
            if !track.updated {
                continue;
            }
            if let Some(es) = track.es.take() {
                out.del_es(es);
            }
            if track.fmt.cat != EsCategory::Unknown || self.format == PsFormat::PsmfPs {
                track.es = Some(out.add_es(&track.fmt));
            }
            track.updated = false;
        }
    }

    fn notify_discontinuity(tk: &mut [PsTrack], out: &dyn PsEsOut) {
        for track in tk.iter_mut() {
            if let Some(es) = track.es {
                if out.is_es_selected(es) {
                    track.next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
                }
            }
        }
    }

    fn check_pcr(&mut self, out: &mut dyn PsEsOut, scr: VlcTick) {
        if self.scr != VLC_TICK_INVALID && (self.scr - scr).abs() > vlc_tick_from_sec(1) {
            out.reset_pcr();
            Self::notify_discontinuity(&mut self.tk, out);
        }
    }

    fn probe(&mut self, stream: &mut dyn PsStream, end: bool) -> DemuxStatus {
        let ret = ps_pkt_resynch(stream, self.format, self.have_pack);
        if ret < 0 {
            return DemuxStatus::Eof;
        } else if ret == 0 {
            self.lost_sync = true;
            return DemuxStatus::Success;
        }
        self.lost_sync = false;

        let Some(mut pkt) = ps_pkt_read(stream) else {
            return DemuxStatus::Eof;
        };

        let id = ps_pkt_id(&pkt.data, self.source);
        if id >= 0xC0 {
            let tk_idx = ps_id_to_tk(id as u32);
            if let Some(track) = self.tk.get_mut(tk_idx) {
                if ps_pkt_parse_pes(&mut pkt, track.skip).is_ok()
                    && pkt.pts != VLC_TICK_INVALID
                {
                    if end && (track.last_pts == VLC_TICK_INVALID || pkt.pts > track.last_pts) {
                        track.last_pts = pkt.pts;
                    } else if track.first_pts == VLC_TICK_INVALID {
                        track.first_pts = pkt.pts;
                    }
                }
            }
        } else if id == PS_STREAM_ID_PACK_HEADER as i32 {
            if !end {
                if let Ok((scr, _mux_rate)) = ps_pkt_parse_pack(&pkt.data) {
                    if self.first_scr == VLC_TICK_INVALID {
                        self.first_scr = scr;
                    }
                }
            }
            self.have_pack = true;
        }

        DemuxStatus::Success
    }

    fn find_length(&mut self, stream: &mut dyn PsStream) -> bool {
        if !self.trust_timestamps {
            return true;
        }

        if self.length == VLC_TICK_INVALID {
            self.length = VLC_TICK_0;
            let current_pos = stream.tell();
            let mut i = 0;
            while i < 40 && self.probe(stream, false) == DemuxStatus::Success {
                i += 1;
            }

            let Some(size) = stream.size() else {
                return false;
            };
            let end = size.min(200_000);
            if stream.seek(size - end).is_ok() {
                i = 0;
                while i < 400 && self.probe(stream, true) == DemuxStatus::Success {
                    i += 1;
                }
                if stream.seek(current_pos).is_err() {
                    return false;
                }
            } else {
                return false;
            }
        }

        for (idx, track) in self.tk.iter().enumerate() {
            if track.first_pts != VLC_TICK_INVALID && track.last_pts > track.first_pts {
                let len = track.last_pts - track.first_pts;
                if len > self.length {
                    self.length = len;
                    self.time_track_index = idx as i32;
                }
            }
        }

        true
    }

    /// Demux one PS packet (`Demux`).
    pub fn demux(&mut self, stream: &mut dyn PsStream, out: &mut dyn PsEsOut) -> DemuxStatus {
        let ret = ps_pkt_resynch(stream, self.format, self.have_pack);
        if ret < 0 {
            return DemuxStatus::Eof;
        } else if ret == 0 {
            if !self.lost_sync {
                Self::notify_discontinuity(&mut self.tk, out);
            }
            self.lost_sync = true;
            return DemuxStatus::Success;
        }
        self.lost_sync = false;

        if self.length == VLC_TICK_INVALID && self.seekable && !self.find_length(stream) {
            return DemuxStatus::Error;
        }

        let Some(mut pkt) = ps_pkt_read(stream) else {
            return DemuxStatus::Eof;
        };

        if pkt.data.len() < 4 {
            return DemuxStatus::Error;
        }

        let stream_id = pkt.data[3];
        match stream_id {
            PS_STREAM_ID_END_STREAM | STREAM_ID_PADDING => {}
            PS_STREAM_ID_PACK_HEADER => {
                if let Ok((scr, mux_rate)) = ps_pkt_parse_pack(&pkt.data) {
                    self.pack_scr = scr;
                    if self.first_scr == VLC_TICK_INVALID {
                        self.first_scr = self.pack_scr;
                    }
                    self.check_pcr(out, self.pack_scr);
                    self.scr = self.pack_scr;
                    self.lastpack_byte = stream.tell();
                    if !self.have_pack {
                        self.have_pack = true;
                    }
                    if mux_rate > 0 {
                        self.mux_rate = mux_rate;
                    }
                }
            }
            PS_STREAM_ID_SYSTEM_HEADER => {
                let _ = ps_pkt_parse_system(&pkt.data, &self.psm, &mut self.tk);
            }
            STREAM_ID_PROGRAM_STREAM_MAP => {
                let _ = ps_psm_fill(&mut self.psm, &pkt.data, &mut self.tk);
            }
            id if id == STREAM_ID_PRIVATE_STREAM_1
                || id == STREAM_ID_EXTENDED_STREAM_ID
                || (0xC0..=0xEF).contains(&id) =>
            {
                let mut pkt_id = ps_pkt_id(&pkt.data, self.source);
                if pkt_id == PS_AOB_PACKET_ID_MLP as i32 && self.aob_mlp_count < 500 {
                    self.aob_mlp_count += 1;
                } else if pkt_id == PS_VOB_PACKET_ID_MLP as i32 && self.aob_mlp_count > 0 {
                    self.aob_mlp_count -= 1;
                    pkt_id = PS_AOB_PACKET_ID_MLP as i32;
                }

                let mut is_new = false;
                let tk_idx = ps_id_to_tk(pkt_id as u32);
                if !self.tk[tk_idx].configured {
                    let opt = if self.format == PsFormat::PsmfPs {
                        PsMappingOverride::Psmf
                    } else {
                        PsMappingOverride::None
                    };
                    if ps_track_fill(&mut self.tk[tk_idx], &self.psm, pkt_id, Some(&pkt.data), opt)
                        .is_ok()
                    {
                        if self.format == PsFormat::ImkhPs
                            && ps_id_to_type(&self.psm, pkt_id as u16) == 0x91
                        {
                            self.tk[tk_idx].fmt.codec = VLC_CODEC_MULAW;
                            self.tk[tk_idx].fmt.audio.channels = 1;
                            self.tk[tk_idx].fmt.audio.rate = 8000;
                        }
                        is_new = true;
                        self.tk[tk_idx].configured = true;
                        self.tk[tk_idx].updated = true;
                    }
                }

                if self.tk[tk_idx].updated {
                    self.create_or_update_es(out);
                }

                if !self.bad_scr
                    && self.format == PsFormat::MpegPs
                    && (self.tk[tk_idx].fmt.codec == VLC_CODEC_OGT
                        || self.tk[tk_idx].fmt.codec == VLC_CODEC_CVD)
                {
                    self.bad_scr = true;
                    self.first_scr = VLC_TICK_INVALID;
                }

                if self.pack_scr != VLC_TICK_INVALID && !self.bad_scr {
                    let cat = self.tk[tk_idx].fmt.cat;
                    let first_pts = self.tk[tk_idx].first_pts;
                    if (cat == EsCategory::Audio || cat == EsCategory::Video)
                        && first_pts != VLC_TICK_INVALID
                        && first_pts.saturating_sub(self.pack_scr) > vlc_tick_from_sec(2)
                    {
                        self.bad_scr = true;
                        self.first_scr = VLC_TICK_INVALID;
                    } else {
                        out.set_pcr(self.pack_scr);
                    }
                }

                let configured = self.tk[tk_idx].configured;
                let es_opt = self.tk[tk_idx].es;
                let tk_skip = self.tk[tk_idx].skip;
                let tk_cat = self.tk[tk_idx].fmt.cat;
                let tk_codec = self.tk[tk_idx].fmt.codec;
                let tk_id = self.tk[tk_idx].id as i64;

                if configured {
                    if let Some(es) = es_opt {
                        if ps_pkt_parse_pes(&mut pkt, tk_skip).is_ok() {
                            if tk_cat == EsCategory::Audio || tk_cat == EsCategory::Video {
                                if !self.bad_scr
                                    && self.pack_scr != VLC_TICK_INVALID
                                    && pkt.pts != VLC_TICK_INVALID
                                    && self.pack_scr > pkt.pts.saturating_add(vlc_tick_from_ms(250))
                                {
                                    self.bad_scr = true;
                                    self.first_scr = VLC_TICK_INVALID;
                                }
                                if (self.bad_scr || !self.have_pack) && self.scr_track_id == 0 {
                                    self.scr_track_id = tk_id;
                                }
                            }

                            if ((!is_new && !self.have_pack) || self.bad_scr)
                                && self.scr_track_id == tk_id
                                && pkt.pts != VLC_TICK_INVALID
                            {
                                self.check_pcr(out, pkt.pts);
                                self.scr = pkt.pts;
                                if self.first_scr == VLC_TICK_INVALID {
                                    self.first_scr = self.scr;
                                }
                                out.set_pcr(pkt.pts);
                            }

                            if self.format == PsFormat::ImkhPs
                                && (pkt.dts - self.scr).abs() > vlc_tick_from_sec(2)
                            {
                                pkt.pts = pkt.pts - pkt.dts;
                                pkt.dts = self.scr;
                                pkt.pts += self.scr;
                            }

                            if tk_codec == VLC_CODEC_TELETEXT
                                && pkt.pts == VLC_TICK_INVALID
                                && self.scr != VLC_TICK_INVALID
                            {
                                pkt.pts = self.scr + vlc_tick_from_ms(40);
                            }

                            if pkt.pts > self.current_pts {
                                self.current_pts = pkt.pts;
                            }

                            if self.tk[tk_idx].next_block_flags != 0 {
                                pkt.flags = self.tk[tk_idx].next_block_flags;
                                self.tk[tk_idx].next_block_flags = 0;
                            }

                            out.send(es, pkt);
                        }
                    }
                }

                self.pack_scr = VLC_TICK_INVALID;
            }
            _ => {}
        }

        DemuxStatus::Success
    }

    /// Handle demux control queries (`Control`).
    pub fn control(
        &mut self,
        stream: &mut dyn PsStream,
        out: &dyn PsEsOut,
        query: DemuxControl,
    ) -> VlcResult<DemuxControlReply> {
        match query {
            DemuxControl::CanSeek => Ok(DemuxControlReply::Bool(self.seekable)),
            DemuxControl::GetTitle => Ok(DemuxControlReply::Int(self.current_title)),
            DemuxControl::GetSeekpoint => Ok(DemuxControlReply::Int(self.current_seekpoint)),
            DemuxControl::GetPosition => {
                let pos = if let Some(size) = stream.size() {
                    if size > self.start_byte {
                        let current = stream.tell().saturating_sub(self.start_byte) as f64;
                        current / (size - self.start_byte) as f64
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                Ok(DemuxControlReply::Float(pos))
            }
            DemuxControl::SetPosition(f) => {
                let size = stream
                    .size()
                    .ok_or_else(|| VlcError::Generic("unknown stream size".into()))?;
                let payload_size = size.saturating_sub(self.start_byte);
                self.current_pts = VLC_TICK_INVALID;
                self.scr = VLC_TICK_INVALID;

                let f_clamped = f.clamp(0.0, 1.0);
                let target = if self.format == PsFormat::CdxaPs {
                    let off = (payload_size as f64 * f_clamped) as u64;
                    self.start_byte + off - (off % CDXA_SECTOR_SIZE) + CDXA_SECTOR_HEADER_SIZE
                } else {
                    self.start_byte + (payload_size as f64 * f_clamped) as u64
                };

                stream.seek(target)?;
                Self::notify_discontinuity(&mut self.tk, out);
                Ok(DemuxControlReply::Ack)
            }
            DemuxControl::GetTime => {
                if self.time_track_index >= 0 && self.current_pts != VLC_TICK_INVALID {
                    let first_pts = self.tk[self.time_track_index as usize].first_pts;
                    return Ok(DemuxControlReply::Tick(self.current_pts - first_pts));
                }
                if self.first_scr != VLC_TICK_INVALID && self.scr != VLC_TICK_INVALID {
                    let mut time = self.scr - self.first_scr;
                    if self.mux_rate > 0 && self.have_pack {
                        let offset = stream.tell().saturating_sub(self.lastpack_byte);
                        time += vlc_tick_from_samples(offset, (self.mux_rate as u64) * 50);
                    }
                    return Ok(DemuxControlReply::Tick(time));
                }
                Ok(DemuxControlReply::Tick(0))
            }
            DemuxControl::GetLength => {
                if self.length > VLC_TICK_0 {
                    return Ok(DemuxControlReply::Tick(self.length));
                } else if self.mux_rate > 0 {
                    if let Some(size) = stream.size() {
                        let len = vlc_tick_from_samples(
                            size.saturating_sub(self.start_byte),
                            (self.mux_rate as u64) * 50,
                        );
                        return Ok(DemuxControlReply::Tick(len));
                    }
                }
                Ok(DemuxControlReply::Tick(0))
            }
            DemuxControl::SetTime(time) => {
                if self.time_track_index >= 0
                    && self.current_pts != VLC_TICK_INVALID
                    && self.length > VLC_TICK_0
                {
                    let rel = time - self.tk[self.time_track_index as usize].first_pts;
                    let pos = rel as f64 / self.length as f64;
                    return self.control(stream, out, DemuxControl::SetPosition(pos));
                }
                Err(VlcError::Generic("cannot seek by time".into()))
            }
            DemuxControl::TestAndClearFlags(mask) => {
                let cleared = mask & self.updates;
                self.updates &= !cleared;
                Ok(DemuxControlReply::Flags(cleared))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_pack_header_mpeg2(scr_90khz: u64, mux_rate: u32) -> Vec<u8> {
        // H.222 MPEG-2 pack header (14 bytes, 0 stuffing bytes)
        // SCR bits: [32..30] at b4[5..3], [29..28] at b4[1..0], [27..20] at b5,
        // [19..15] at b6[7..3], [14..13] at b6[1..0], [12..5] at b7, [4..0] at b8[7..3].
        let mut p = vec![0x00, 0x00, 0x01, PS_STREAM_ID_PACK_HEADER];
        let b4 = 0x44
            | (((scr_90khz >> 30) as u8 & 0x07) << 3)
            | ((scr_90khz >> 28) as u8 & 0x03);
        let b5 = (scr_90khz >> 20) as u8;
        let b6 = 0x04
            | (((scr_90khz >> 15) as u8 & 0x1F) << 3)
            | ((scr_90khz >> 13) as u8 & 0x03);
        let b7 = (scr_90khz >> 5) as u8;
        let b8 = 0x04 | (((scr_90khz & 0x1F) as u8) << 3);
        let b9 = 0x01;
        let b10 = ((mux_rate >> 14) & 0xFF) as u8;
        let b11 = ((mux_rate >> 6) & 0xFF) as u8;
        let b12 = (((mux_rate & 0x3F) as u8) << 2) | 0x03;
        let b13 = 0xF8; // 0 stuffing bytes
        p.extend_from_slice(&[b4, b5, b6, b7, b8, b9, b10, b11, b12, b13]);
        p
    }

    fn encode_pts_5(pts_90khz: u64, prefix_nibble: u8) -> [u8; 5] {
        [
            (prefix_nibble << 4) | (((pts_90khz >> 30) as u8 & 0x07) << 1) | 0x01,
            (pts_90khz >> 22) as u8,
            (((pts_90khz >> 15) as u8 & 0x7F) << 1) | 0x01,
            (pts_90khz >> 7) as u8,
            (((pts_90khz & 0x7F) as u8) << 1) | 0x01,
        ]
    }

    fn make_pes_video(stream_id: u8, pts_90khz: u64, payload: &[u8]) -> Vec<u8> {
        let mut p = vec![0x00, 0x00, 0x01, stream_id];
        let pes_len = (3 + 5 + payload.len()) as u16;
        p.extend_from_slice(&pes_len.to_be_bytes());
        p.push(0x80); // MPEG-2 PES
        p.push(0x80); // PTS flag
        p.push(0x05); // header data length
        p.extend_from_slice(&encode_pts_5(pts_90khz, 0x02));
        p.extend_from_slice(payload);
        p
    }

    #[test]
    fn pack_header_and_pes_timestamp_roundtrip() {
        let scr_ticks = 90_000u64 * 12; // 12 seconds
        let mux_rate = 25200u32;
        let pack = make_pack_header_mpeg2(scr_ticks, mux_rate);
        assert_eq!(ps_pkt_size(&pack), 14);
        let (scr, rate) = ps_pkt_parse_pack(&pack).unwrap();
        assert_eq!(rate, mux_rate as i32);
        assert_eq!(scr, VLC_TICK_0 + vlc_tick_from_sec(12));

        let pes = make_pes_video(0xE0, 90_000 * 5, &[0x00, 0x00, 0x01, 0xB3]);
        let pesh = parse_pes_header(&pes).unwrap();
        assert_eq!(pesh.stream_id, 0xE0);
        assert_eq!(pesh.pts, 90_000 * 5);
        assert_eq!(pesh.dts, TS_90KHZ_INVALID);
        assert_eq!(pesh.size, 14);
    }

    #[test]
    fn track_index_and_codec_mapping() {
        assert_eq!(ps_id_to_tk(0xC0), 0);
        assert_eq!(ps_id_to_tk(0xE0), 0xE0 - 0xC0);
        assert_eq!(ps_id_to_tk(PS_VOB_PACKET_ID_MLP as u32), 256 - 0xC0 + 0xA1);
        assert_eq!(ps_id_to_tk(PS_AOB_PACKET_ID_MLP as u32), 768 - 0xC0 + 1);
        assert!(ps_id_to_tk(PS_AOB_PACKET_ID_MLP as u32) < PS_TK_COUNT);

        let mut psm = PsPsm::default();
        psm.es.push(PsEs {
            stream_type: 0x1B, // H.264
            id: 0xE0,
            desc: PsDescriptors {
                lang: Some(*b"eng"),
            },
        });
        let mut tk = PsTrack::default();
        let pes = make_pes_video(0xE0, 90_000, &[0xAA, 0xBB]);
        ps_track_fill(&mut tk, &psm, 0xE0, Some(&pes), PsMappingOverride::None).unwrap();
        assert_eq!(tk.fmt.cat, EsCategory::Video);
        assert_eq!(tk.fmt.codec, VLC_CODEC_H264);
        assert_eq!(tk.fmt.language.as_deref(), Some("eng"));
    }

    #[test]
    fn demux_probe_and_emit_frames_and_controls() {
        let mut data = Vec::new();
        // Garbage prefix to exercise ps_pkt_resynch
        data.extend_from_slice(&[0xFF, 0x12, 0x34, 0x56]);
        let resync_start = data.len();
        data.extend_from_slice(&make_pack_header_mpeg2(90_000, 10_000));
        data.extend_from_slice(&make_pes_video(0xE0, 90_000, &[0x11, 0x22, 0x33, 0x44]));
        data.extend_from_slice(&make_pack_header_mpeg2(180_000, 10_000));
        data.extend_from_slice(&make_pes_video(0xE0, 180_000, &[0x55, 0x66, 0x77, 0x88]));

        // Open after resync offset so initial 3-packet probe succeeds cleanly
        let mut stream = MemoryPsStream::new(data[resync_start..].to_vec(), true, None);
        let mut demuxer = PsDemuxer::open(&mut stream, PsOpenOptions::default()).unwrap();
        let mut out = RecordingEsOut::new();

        while demuxer.demux(&mut stream, &mut out) == DemuxStatus::Success {}

        assert_eq!(out.tracks.len(), 1);
        assert_eq!(out.tracks[0].1.codec, VLC_CODEC_MPGV);
        assert_eq!(out.packets.len(), 2);
        assert_eq!(out.packets[0].1.data, vec![0x11, 0x22, 0x33, 0x44]);
        assert_eq!(out.packets[1].1.data, vec![0x55, 0x66, 0x77, 0x88]);
        assert_eq!(
            demuxer.control(&mut stream, &out, DemuxControl::GetLength).unwrap(),
            DemuxControlReply::Tick(vlc_tick_from_sec(1))
        );
        assert_eq!(
            demuxer.control(&mut stream, &out, DemuxControl::GetTime).unwrap(),
            DemuxControlReply::Tick(vlc_tick_from_sec(1))
        );

        demuxer.close(&mut out);
        assert!(!out.tracks[0].2);
    }

    #[test]
    fn resynch_and_cdxa_header_detection() {
        // Test resynch skips garbage before pack header
        let mut raw = vec![0xAA, 0xBB, 0xCC, 0xDD];
        raw.extend_from_slice(&make_pack_header_mpeg2(90_000, 1_000));
        let mut stream = MemoryPsStream::new(raw, true, Some("file:///movie.VOB".into()));
        assert_eq!(ps_pkt_resynch(&mut stream, PsFormat::MpegPs, false), 1);
        assert_eq!(stream.tell(), 4);

        // Test CDXA RIFF header detection
        let mut cdxa = vec![0u8; CDXA_HEADER_SIZE + 16];
        cdxa[0..4].copy_from_slice(b"RIFF");
        cdxa[8..12].copy_from_slice(b"CDXA");
        let mut cdxa_stream = MemoryPsStream::new(cdxa, true, None);
        let demuxer = PsDemuxer::open(&mut cdxa_stream, PsOpenOptions::default()).unwrap();
        assert_eq!(demuxer.format, PsFormat::CdxaPs);
        assert_eq!(demuxer.start_byte, CDXA_HEADER_SIZE as u64);
        assert_eq!(cdxa_stream.tell(), CDXA_HEADER_SIZE as u64);
    }
}
