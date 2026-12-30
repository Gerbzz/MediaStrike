//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ps.h` (Program Stream demuxer helper).
//!
//! Upstream provenance:
//! - File: `modules/demux/mpeg/ps.h` (with self-contained timestamp and PES header helpers
//!   from `modules/demux/mpeg/timestamps.h` and `modules/demux/mpeg/pes.h`)
//! - Copyright (C) 2004-2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#![allow(dead_code)]

use crate::prelude::*;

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

/// `0xBD20 + 0x00..=0x1f`
pub const PS_SPU_ID_OFFSET: u16 = PS_PACKET_ID_MASK_VOB | 0x20;

pub const PS_AOB_PACKET_ID_LPCM: u16 = PS_PACKET_ID_MASK_AOB | 0x00;
pub const PS_AOB_PACKET_ID_MLP: u16 = PS_PACKET_ID_MASK_AOB | 0x01;
pub const PS_VOB_PACKET_ID_MLP: u16 = PS_PACKET_ID_MASK_VOB | 0xA1;

/// 256 - 0xC0 for normal stream, 256 for VOB stream, 256 for EVOB stream, 8 for AOB stream.
pub const PS_TK_COUNT: usize = 256 + 256 + 256 + 8 - 0xC0;

/// `BLOCK_FLAG_SCRAMBLED` / `VLC_FRAME_FLAG_SCRAMBLED`.
pub const BLOCK_FLAG_SCRAMBLED: u32 = 0x0100;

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
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"mlpa");
pub const VLC_CODEC_DVD_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"lpcm");
pub const VLC_CODEC_DVDA_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"apcm");
pub const VLC_CODEC_SPU: VlcFourcc = VlcFourcc::from_bytes(*b"spu ");
pub const VLC_CODEC_TELETEXT: VlcFourcc = VlcFourcc::from_bytes(*b"telx");
pub const VLC_CODEC_OGT: VlcFourcc = VlcFourcc::from_bytes(*b"ogt ");
pub const VLC_CODEC_CVD: VlcFourcc = VlcFourcc::from_bytes(*b"cvd ");
pub const VLC_FOURCC_ADTS: VlcFourcc = VlcFourcc::from_bytes(*b"ADTS");
pub const VLC_FOURCC_LATM: VlcFourcc = VlcFourcc::from_bytes(*b"LATM");

/// 90 kHz MPEG timestamp (`ts_90khz_t`).
pub type Ts90Khz = i64;
pub const TS_90KHZ_INVALID: Ts90Khz = -1;

pub const fn from_scale_nz(x: Ts90Khz) -> VlcTick {
    x * 100 / 9
}

pub const fn to_scale_nz(x: VlcTick) -> Ts90Khz {
    x * 9 / 100
}

pub const fn from_scale(x: Ts90Khz) -> VlcTick {
    VLC_TICK_0 + from_scale_nz(x)
}

pub const fn to_scale(x: VlcTick) -> Ts90Khz {
    to_scale_nz(x - VLC_TICK_0)
}

/// MPEG-2 PTS/DTS 33-bit timestamp extraction (`GetPESTimestamp`).
pub fn get_pes_timestamp(data: &[u8]) -> Ts90Khz {
    ((Ts90Khz::from(data[0] & 0x0e)) << 29)
        | (Ts90Khz::from(data[1]) << 22)
        | ((Ts90Khz::from(data[2] & 0xfe)) << 14)
        | (Ts90Khz::from(data[3]) << 7)
        | (Ts90Khz::from(data[4]) >> 1)
}

/// Validates marker bits and prefix flags before extracting a PES timestamp (`ExtractPESTimestamp`).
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
    Some(get_pes_timestamp(data))
}

/// PS SCR timestamp as defined in ITU-T H.222.0 2.5.3.2 (`ExtractPackHeaderTimestamp`).
pub fn extract_pack_header_timestamp(data: &[u8]) -> Ts90Khz {
    ((Ts90Khz::from(data[0] & 0x38)) << 27)
        | ((Ts90Khz::from(data[0] & 0x03)) << 28)
        | (Ts90Khz::from(data[1]) << 20)
        | ((Ts90Khz::from(data[2] & 0xf8)) << 12)
        | ((Ts90Khz::from(data[2] & 0x03)) << 13)
        | (Ts90Khz::from(data[3]) << 5)
        | (Ts90Khz::from(data[4]) >> 3)
}

/// Parsed PES header metadata (`ts_pes_header_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TsPesHeader {
    pub dts: Ts90Khz,
    pub pts: Ts90Khz,
    pub stream_id: u8,
    pub scrambling: bool,
    pub size: usize,
}

impl Default for TsPesHeader {
    fn default() -> Self {
        Self::new()
    }
}

impl TsPesHeader {
    pub const fn new() -> Self {
        Self {
            dts: TS_90KHZ_INVALID,
            pts: TS_90KHZ_INVALID,
            stream_id: 0,
            scrambling: false,
            size: 0,
        }
    }
}

/// Parses an MPEG-1/MPEG-2 PES header (`ParsePESHeader`).
pub fn parse_pes_header(header: &[u8]) -> VlcResult<TsPesHeader> {
    if header.len() < 9 {
        return Err(VlcError::Generic("PES header shorter than 9 bytes".into()));
    }
    if header[0] != 0 || header[1] != 0 || header[2] != 1 {
        return Err(VlcError::Generic("invalid PES start code".into()));
    }

    let mut h = TsPesHeader::new();
    h.stream_id = header[3];

    let skip = match header[3] {
        STREAM_ID_PROGRAM_STREAM_MAP
        | STREAM_ID_PADDING
        | STREAM_ID_PRIVATE_STREAM_2
        | STREAM_ID_ECM
        | STREAM_ID_EMM
        | STREAM_ID_PROGRAM_STREAM_DIRECTORY
        | STREAM_ID_DSM_CC
        | STREAM_ID_H222_1_TYPE_E => {
            h.scrambling = false;
            6
        }
        _ => {
            if (header[6] & 0xC0) == 0x80 {
                // MPEG-2 PES
                let skip = header[8] as usize + 9;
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
                skip
            } else {
                // MPEG-1 PES
                let mut skip = 6usize;
                h.scrambling = false;

                while skip < 23 && header[skip] == 0xff {
                    skip += 1;
                    if header.len() < skip + 1 {
                        return Err(VlcError::Generic("truncated MPEG-1 PES stuffing".into()));
                    }
                }
                if skip == 23 {
                    return Err(VlcError::Generic("too much MPEG-1 stuffing".into()));
                }

                // Skip STD buffer size
                if (header[skip] & 0xC0) == 0x40 {
                    skip += 2;
                }

                if header.len() < skip + 1 {
                    return Err(VlcError::Generic("truncated MPEG-1 PES header".into()));
                }

                if (header[skip] & 0x20) != 0 {
                    if header.len() >= skip + 5 {
                        if let Some(pts) = extract_pes_timestamp(&header[skip..], header[skip] >> 4)
                        {
                            h.pts = pts;
                        }
                    }
                    if (header[skip] & 0x10) != 0 && header.len() >= skip + 10 {
                        if let Some(dts) = extract_pes_timestamp(&header[skip + 5..], 0x01) {
                            h.dts = dts;
                        }
                        skip + 10
                    } else {
                        skip + 5
                    }
                } else {
                    if header[skip] != 0x0F {
                        return Err(VlcError::Generic("invalid MPEG-1 PES marker byte".into()));
                    }
                    skip + 1
                }
            }
        }
    };

    h.size = skip;
    Ok(h)
}

/// Source container kind (`enum ps_source`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PsSource {
    /// Any PS/PES source.
    #[default]
    Unknown,
    /// Reading a DVD-Video (VOB).
    Vob,
    /// Reading a DVD-Audio (AOB).
    Aob,
}

/// Mapping override options (`enum ps_mapping_override_e`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PsMappingOverride {
    #[default]
    None,
    Mpeg2Only,
    Psmf,
}

/// Elementary stream format descriptor subset used by the PS demuxer (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsEsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub packetized: bool,
    pub priority: i32,
    pub language: Option<String>,
}

impl Default for PsEsFormat {
    fn default() -> Self {
        Self::init(EsCategory::Unknown, VlcFourcc(0))
    }
}

impl PsEsFormat {
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: VlcFourcc(0),
            id: -1,
            packetized: true,
            priority: 0,
            language: None,
        }
    }

    pub fn change(&mut self, cat: EsCategory, codec: VlcFourcc) {
        self.cat = cat;
        self.codec = codec;
        self.original_fourcc = VlcFourcc(0);
    }

    pub fn clean(&mut self) {
        *self = Self::default();
    }
}

/// Track state entry (`ps_track_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PsTrack {
    pub configured: bool,
    pub updated: bool,
    pub skip: i32,
    pub id: u16,
    pub next_block_flags: u32,
    pub es_id: Option<usize>,
    pub fmt: PsEsFormat,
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
            es_id: None,
            fmt: PsEsFormat::init(EsCategory::Unknown, VlcFourcc(0)),
            first_pts: VLC_TICK_INVALID,
            last_pts: VLC_TICK_INVALID,
        }
    }
}

/// Maps a PS stream/sub-stream ID to an index in the `PS_TK_COUNT` track table (`ps_id_to_tk`).
pub fn ps_id_to_tk(id: u16) -> usize {
    if id < 0xC0 {
        return 0;
    }
    if id <= 0xFF {
        return (id - 0xC0) as usize;
    }
    if (id & 0xFF00) == PS_PACKET_ID_MASK_VOB {
        return 256 - 0xC0 + (id & 0xFF) as usize;
    }
    if (id & 0xFF00) == PS_PACKET_ID_MASK_EXTENDED {
        return 512 - 0xC0 + (id & 0xFF) as usize;
    }
    if (id & 0xFF00) == PS_PACKET_ID_MASK_AOB {
        return 768 - 0xC0 + (id & 0x07) as usize;
    }
    0
}

/// Initializes a slice of PS tracks (`ps_track_init`).
pub fn ps_track_init(tk: &mut [PsTrack]) {
    for track in tk.iter_mut() {
        *track = PsTrack::default();
    }
}

/// Allocates and initializes a full `PS_TK_COUNT` track table.
pub fn ps_track_table_new() -> Vec<PsTrack> {
    vec![PsTrack::default(); PS_TK_COUNT]
}

/// Probes whether a buffer contains an H.264 Annex-B byte stream with SPS, PPS, and slice NALUs (`ps_is_H264`).
pub fn ps_is_h264(data: &[u8]) -> bool {
    const STARTCODE: [u8; 3] = [0, 0, 1];
    let mut flags = 0u8;

    if data.len() < 9 || (data[0..3] == STARTCODE && data[1..4] == STARTCODE) {
        return false;
    }

    let mut pos = 0usize;
    let mut remaining = data.len();
    while remaining > 5 {
        if data[pos..pos + 3] == STARTCODE {
            let nal = data[pos + 3];
            if nal == 0x67 {
                flags ^= 0x01;
            } else if nal == 0x68 {
                flags ^= 0x02;
            } else if (nal & 0x80) != 0 {
                return false;
            } else {
                let nal_type = nal & 0x1F;
                if nal_type > 23 || nal_type < 1 {
                    return false;
                } else if nal_type < 6 {
                    return flags == 0x03;
                }
            }
        }
        pos += 1;
        remaining -= 1;
    }

    false
}

/// Probes whether a buffer begins with an E-AC-3 syncframe (`ps_is_EAC3`).
pub fn ps_is_eac3(data: &[u8]) -> bool {
    if data.len() < 8 || data[0] != 0x0b || data[1] != 0x77 {
        return false;
    }
    let bsid = data[5] >> 3;
    bsid > 10 && bsid <= 16
}

/// Descriptors parsed from a Program Stream Map (`ps_descriptors_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PsDescriptors {
    /// Language is ISO 639-2T.
    pub lang: [u8; 3],
}

/// Elementary stream entry inside a Program Stream Map (`ps_es_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PsEs {
    pub stream_type: u8,
    pub id: u16,
    pub desc: PsDescriptors,
}

/// Program Stream Map (`ps_psm_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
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
    pub fn new() -> Self {
        Self::default()
    }
}

/// Looks up the stream type for an ID from a Program Stream Map (`ps_id_to_type`).
pub fn ps_id_to_type(psm: Option<&PsPsm>, id: u16) -> u8 {
    if let Some(psm) = psm {
        for es in &psm.es {
            if es.id == id {
                return es.stream_type;
            }
        }
    }
    0
}

/// Looks up the ISO 639-2T 3-byte language code for an ID from a Program Stream Map (`ps_id_to_lang`).
pub fn ps_id_to_lang(psm: Option<&PsPsm>, id: u16) -> Option<[u8; 3]> {
    let psm = psm?;
    for es in &psm.es {
        if es.id == id {
            return Some(es.desc.lang);
        }
    }
    None
}

/// Initializes/resets a Program Stream Map (`ps_psm_init`).
pub fn ps_psm_init(psm: &mut PsPsm) {
    psm.version = 0xFF;
    psm.es.clear();
    psm.unique_ext_desc = PsDescriptors::default();
}

/// Clears elementary streams in a Program Stream Map (`ps_psm_destroy`).
pub fn ps_psm_destroy(psm: &mut PsPsm) {
    psm.es.clear();
}

/// Parses MPEG descriptors, extracting ISO 639 language descriptor `0x0A` (`ps_parse_descriptors`).
pub fn ps_parse_descriptors(mut data: &[u8], desc: &mut PsDescriptors) {
    while data.len() > 3 && data.len() > 2 + data[1] as usize {
        if data[0] == 0x0A && data.len() >= 6 {
            desc.lang.copy_from_slice(&data[2..5]);
        }
        let desc_size = data[1] as usize;
        data = &data[2 + desc_size..];
    }
}

/// Populates a `PsTrack`'s `skip` and `fmt` from stream ID, PSM, and optional PES packet bytes (`ps_track_fill`).
pub fn ps_track_fill(
    tk: &mut PsTrack,
    psm: Option<&PsPsm>,
    id: u16,
    pkt: Option<&[u8]>,
    map_opt: PsMappingOverride,
) -> VlcResult<()> {
    let b_mpeg2only = map_opt == PsMappingOverride::Mpeg2Only;
    tk.skip = 0;
    tk.id = id;

    if map_opt == PsMappingOverride::Psmf {
        tk.fmt.change(EsCategory::Unknown, VlcFourcc(0));
        tk.fmt.id = i32::from(id);
        return Ok(());
    }

    if (id & 0xFF00) == PS_PACKET_ID_MASK_VOB {
        let low = (id & 0xFF) as u8;
        if (low & 0xF8) == 0x88 || (low & 0xF8) == 0x98 {
            tk.fmt.change(EsCategory::Audio, VLC_CODEC_DTS);
            tk.skip = 4;
        } else if (low & 0xF8) == 0x80 || (low & 0xF0) == 0xC0 {
            let mut b_eac3 = false;
            if (low & 0xF0) == 0xC0 {
                let pkt = pkt.filter(|p| p.len() >= 9).ok_or_else(|| {
                    VlcError::Generic("missing/short packet for AC3/EAC3 probe".into())
                })?;
                let start = 9usize + pkt[8] as usize;
                if start + 9 < pkt.len() {
                    b_eac3 = ps_is_eac3(&pkt[start + 4..]);
                }
            }
            tk.fmt.change(
                EsCategory::Audio,
                if b_eac3 { VLC_CODEC_EAC3 } else { VLC_CODEC_A52 },
            );
            tk.skip = 4;
        } else if (low & 0xFC) == 0x00 {
            tk.fmt.change(EsCategory::Spu, VLC_CODEC_CVD);
        } else if low == 0x0B {
            let b_eac3 = pkt.is_some_and(|p| p.len() > 8 && ps_is_eac3(&p[9..]));
            tk.fmt.change(
                EsCategory::Audio,
                if b_eac3 { VLC_CODEC_EAC3 } else { VLC_CODEC_A52 },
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
            return Err(VlcError::Generic(format!("unknown VOB sub-stream 0x{id:04x}")));
        }
    } else if (id & 0xFF00) == PS_PACKET_ID_MASK_EXTENDED {
        let sub_id = (id & 0xFF) as u8;
        if (0x55..=0x5F).contains(&sub_id) || (0x75..=0x7F).contains(&sub_id) {
            tk.fmt.change(EsCategory::Video, VLC_CODEC_VC1);
        } else {
            tk.fmt.change(EsCategory::Unknown, VlcFourcc(0));
            return Err(VlcError::Generic(format!(
                "unknown extended sub-stream 0x{id:04x}"
            )));
        }
    } else if (id & 0xFF00) == PS_PACKET_ID_MASK_AOB {
        let sub_id = (id & 0x07) as u8;
        if sub_id == 0 {
            tk.fmt.change(EsCategory::Audio, VLC_CODEC_DVDA_LPCM);
            tk.skip = 1;
        } else if sub_id == 1 {
            tk.fmt.change(EsCategory::Audio, VLC_CODEC_MLP);
            tk.skip = -1; // Variable skip value
        } else {
            tk.fmt.change(EsCategory::Unknown, VlcFourcc(0));
            return Err(VlcError::Generic(format!("unknown AOB sub-stream 0x{id:04x}")));
        }
    } else {
        let stream_type = ps_id_to_type(psm, id);
        tk.fmt.change(EsCategory::Unknown, VlcFourcc(0));

        if (id & 0xF0) == 0xE0 {
            if stream_type == 0x01 {
                tk.fmt.change(EsCategory::Video, VLC_CODEC_MPGV);
                tk.fmt.original_fourcc = VLC_CODEC_MP1V;
            } else if stream_type == 0x02 {
                tk.fmt.change(EsCategory::Video, VLC_CODEC_MPGV);
            } else if stream_type == 0x10 {
                tk.fmt.change(EsCategory::Video, VLC_CODEC_MP4V);
            } else if stream_type == 0x1B {
                tk.fmt.change(EsCategory::Video, VLC_CODEC_H264);
            } else if stream_type == 0x24 {
                tk.fmt.change(EsCategory::Video, VLC_CODEC_HEVC);
            } else if id == 0xE2 || id == 0xE3 {
                tk.fmt.change(EsCategory::Video, VLC_CODEC_H264);
            } else if let Some(p) = pkt.filter(|p| {
                stream_type == 0x00
                    && p.len() > 9 + 5
                    && p.len() > 9 + 5 + p[8] as usize
                    && ps_is_h264(&p[9 + p[8] as usize..])
            }) {
                let _ = p;
                tk.fmt.change(EsCategory::Video, VLC_CODEC_H264);
            } else if tk.fmt.cat == EsCategory::Unknown && (pkt.is_some() || b_mpeg2only) {
                tk.fmt.change(EsCategory::Video, VLC_CODEC_MPGV);
            }
        } else if (id & 0xE0) == 0xC0 {
            if stream_type == 0x03 || stream_type == 0x04 {
                tk.fmt.change(EsCategory::Audio, VLC_CODEC_MPGA);
            } else if stream_type == 0x0F {
                tk.fmt.change(EsCategory::Audio, VLC_CODEC_MP4A);
                tk.fmt.original_fourcc = VLC_FOURCC_ADTS;
            } else if stream_type == 0x11 {
                tk.fmt.change(EsCategory::Audio, VLC_CODEC_MP4A);
                tk.fmt.original_fourcc = VLC_FOURCC_LATM;
            } else if stream_type == 0x2D {
                tk.fmt.change(EsCategory::Audio, VLC_CODEC_MPEGH);
            } else if tk.fmt.cat == EsCategory::Unknown {
                tk.fmt.change(EsCategory::Audio, VLC_CODEC_MPGA);
            }
        } else if tk.fmt.cat == EsCategory::Unknown {
            return Err(VlcError::Generic(format!("unsupported PS stream 0x{id:04x}")));
        }
    }

    // PES packets usually contain truncated frames
    tk.fmt.packetized = false;
    tk.fmt.priority = i32::from(!id & 0x0F);

    if let Some(lang) = ps_id_to_lang(psm, id) {
        let len = lang.iter().position(|&b| b == 0).unwrap_or(lang.len());
        tk.fmt.language = Some(String::from_utf8_lossy(&lang[..len]).into_owned());
    }

    if tk.fmt.cat != EsCategory::Unknown || pkt.is_some() {
        Ok(())
    } else {
        Err(VlcError::Generic("unknown track category without packet".into()))
    }
}

/// Returns the stream/sub-stream ID of a PES packet (`ps_pkt_id`).
pub fn ps_pkt_id(pkt: &[u8], source: PsSource) -> u16 {
    if pkt.len() < 4 {
        return 0;
    }
    if pkt[3] == STREAM_ID_PRIVATE_STREAM_1 {
        let mut sub_id: u8 = 0;
        if pkt.len() >= 9 && pkt.len() > 9 + pkt[8] as usize {
            let start = 9 + pkt[8] as usize;
            sub_id = pkt[start];

            if sub_id == 0xA0 && pkt.len() >= start + 7 && pkt[start + 6] != 0x80 {
                // AOB LPCM extension
                return PS_PACKET_ID_MASK_AOB | u16::from(sub_id & 0x01);
            }

            if sub_id == 0xA1 && source == PsSource::Aob {
                // AOB MLP extension
                return PS_PACKET_ID_MASK_AOB | u16::from(sub_id & 0x01);
            }
        }

        // VOB extension
        return PS_PACKET_ID_MASK_VOB | u16::from(sub_id);
    }

    if pkt.len() >= 9
        && pkt[3] == STREAM_ID_EXTENDED_STREAM_ID
        && (pkt[6] & 0xC0) == 0x80
        && (pkt[7] & 0x01) == 0x01
    {
        // ISO 13818 amendment 2 and SMPTE RP 227
        let flags = pkt[7];
        let mut skip = 9usize;

        if (flags & 0x80) != 0 {
            skip += 5; // pts
            if (flags & 0x40) != 0 {
                skip += 5; // dts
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

            // Find PES extension 2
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
                let extension_field_length = pkt[skip] & 0x7F;
                if extension_field_length >= 1 {
                    let stream_id_extension_flag = (pkt[skip + 1] >> 7) & 0x01;
                    if stream_id_extension_flag == 0 {
                        return PS_PACKET_ID_MASK_EXTENDED | u16::from(pkt[skip + 1] & 0x7F);
                    }
                }
            }
        }
    }

    u16::from(pkt[3])
}

/// Returns the byte length of the next PS packet from its peeked prefix (`ps_pkt_size`).
pub fn ps_pkt_size(p: &[u8]) -> Option<usize> {
    if p.len() < 4 {
        return None;
    }

    match p[3] {
        PS_STREAM_ID_END_STREAM => Some(4),
        PS_STREAM_ID_PACK_HEADER => {
            if p.len() > 4 {
                if p.len() >= 14 && (p[4] >> 6) == 0x01 {
                    return Some(14 + usize::from(p[13] & 0x07));
                }
                if p.len() >= 12 && (p[4] >> 4) == 0x02 {
                    return Some(12);
                }
            }
            None
        }
        PS_STREAM_ID_SYSTEM_HEADER
        | STREAM_ID_PROGRAM_STREAM_MAP
        | STREAM_ID_PROGRAM_STREAM_DIRECTORY
        | _ => {
            if p.len() >= 6 {
                Some(6 + usize::from(u16::from_be_bytes([p[4], p[5]])))
            } else {
                None
            }
        }
    }
}

/// Parses an MPEG-1 or MPEG-2 Pack Header, returning `(scr, mux_rate)` (`ps_pkt_parse_pack`).
pub fn ps_pkt_parse_pack(pkt: &[u8]) -> VlcResult<(VlcTick, i32)> {
    let (scr, mux_rate) = if pkt.len() >= 14 && (pkt[4] >> 6) == 0x01 {
        // 0b01 H.222 MPEG-2 Pack Header
        let scr = extract_pack_header_timestamp(&pkt[4..]);
        let mux_rate =
            (i32::from(pkt[10]) << 14) | (i32::from(pkt[11]) << 6) | (i32::from(pkt[12]) >> 2);
        (scr, mux_rate)
    } else if pkt.len() >= 12 && (pkt[4] >> 4) == 0x02 {
        // 0b0010 ISO 11172-1 MPEG-1 Pack Header
        let scr = extract_pes_timestamp(&pkt[4..], 0x02)
            .ok_or_else(|| VlcError::Generic("invalid MPEG-1 pack SCR timestamp".into()))?;
        let mux_rate = ((i32::from(pkt[9]) & 0x7F) << 15)
            | (i32::from(pkt[10]) << 7)
            | (i32::from(pkt[11]) >> 1);
        (scr, mux_rate)
    } else {
        return Err(VlcError::Generic("invalid PS pack header".into()));
    };

    Ok((from_scale(scr), mux_rate))
}

/// Parses a System Header packet and pre-configures referenced tracks (`ps_pkt_parse_system`).
pub fn ps_pkt_parse_system(
    pkt: &[u8],
    psm: Option<&PsPsm>,
    tk: &mut [PsTrack],
) -> VlcResult<()> {
    let mut idx = 6 + 3 + 1 + 1 + 1;

    // System header is not usable if it references private streams (0xBD)
    // or 'all audio streams' (0xB8) or 'all video streams' (0xB9).
    while idx < pkt.len() && (pkt[idx] & 0x80) != 0 {
        let mut id = u16::from(pkt[idx]);
        match pkt[idx] {
            0xB7 => {
                if pkt.len() - idx < 6 {
                    return Err(VlcError::Generic("truncated extended system header entry".into()));
                }
                id = PS_PACKET_ID_MASK_EXTENDED | u16::from(pkt[idx + 2] & 0x7F);
                idx += 6;
            }
            _ => {
                if pkt.len() - idx < 3 {
                    return Err(VlcError::Generic("truncated system header entry".into()));
                }
                idx += 3;
            }
        }

        if id < 0xC0 {
            continue;
        }

        let tk_idx = ps_id_to_tk(id);
        if let Some(slot) = tk.get_mut(tk_idx) {
            if !slot.configured {
                let _ = ps_track_fill(slot, psm, id, None, PsMappingOverride::None);
            }
        }
    }

    Ok(())
}

/// Parses a PES frame, stripping header and `skip_extra` bytes and populating `pts`/`dts`/`flags` (`ps_pkt_parse_pes`).
pub fn ps_pkt_parse_pes(pes: &mut VlcFrame, skip_extra: i32) -> VlcResult<()> {
    let pesh = parse_pes_header(&pes.data)?;
    let mut skip = pesh.size;

    if pesh.scrambling {
        pes.flags |= BLOCK_FLAG_SCRAMBLED;
    }

    if skip_extra >= 0 {
        skip += skip_extra as usize;
    } else if pes.data.len() > skip + 3
        && (ps_pkt_id(&pes.data, PsSource::Aob) == PS_AOB_PACKET_ID_MLP
            || ps_pkt_id(&pes.data, PsSource::Vob) == PS_VOB_PACKET_ID_MLP)
    {
        skip += 4 + usize::from(pes.data[skip + 3]);
    }

    if pes.data.len() <= skip {
        return Err(VlcError::Generic("PES payload empty after header skip".into()));
    }

    pes.data.drain(..skip);

    if pesh.pts != TS_90KHZ_INVALID {
        pes.pts = from_scale(pesh.pts);
        if pesh.dts != TS_90KHZ_INVALID {
            pes.dts = from_scale(pesh.dts);
        } else {
            // ISO/IEC 13818-1 2.7.5: if pts and no dts, then dts == pts
            pes.dts = pes.pts;
        }
    }

    Ok(())
}

/// Parses a Program Stream Map packet and updates configured tracks when codecs change (`ps_psm_fill`).
pub fn ps_psm_fill(psm: &mut PsPsm, buffer: &[u8], tk: &mut [PsTrack]) -> VlcResult<()> {
    if buffer.len() < 10 || buffer[3] != STREAM_ID_PROGRAM_STREAM_MAP {
        return Err(VlcError::Generic("invalid Program Stream Map packet".into()));
    }

    let length = usize::from(u16::from_be_bytes([buffer[4], buffer[5]])) + 6;
    if length > buffer.len() {
        return Err(VlcError::Generic("PSM length exceeds packet buffer".into()));
    }

    if (buffer[6] & 0x80) == 0 {
        // current_next_indicator == 0
        return Err(VlcError::Generic("PSM current_next_indicator is 0".into()));
    }

    let single_extension = (buffer[6] & 0x40) != 0;
    let version = buffer[6] & 0xF8;

    if psm.version == version {
        return Err(VlcError::Generic("PSM version unchanged".into()));
    }

    ps_psm_destroy(psm);

    let info_length = usize::from(u16::from_be_bytes([buffer[8], buffer[9]]));
    if info_length + 10 > length {
        return Err(VlcError::Generic("PSM info_length exceeds packet length".into()));
    }

    // Elementary stream map
    let mut es_base = 12 + info_length;
    while es_base + 4 < length {
        let mut es = PsEs {
            stream_type: buffer[es_base],
            id: u16::from(buffer[es_base + 1]),
            desc: PsDescriptors::default(),
        };

        let es_info_length = usize::from(u16::from_be_bytes([
            buffer[es_base + 2],
            buffer[es_base + 3],
        ]));

        if es_base + 4 + es_info_length > length {
            psm.es.push(es);
            break;
        }

        if es.id == u16::from(STREAM_ID_EXTENDED_STREAM_ID) && !single_extension {
            if es_info_length < 3 {
                psm.es.push(es);
                break;
            }
            es.id = (es.id << 8) | u16::from(buffer[es_base + 6] & 0x7F);
            ps_parse_descriptors(
                &buffer[es_base + 7..es_base + 4 + es_info_length],
                &mut psm.unique_ext_desc,
            );
        } else {
            ps_parse_descriptors(
                &buffer[es_base + 4..es_base + 4 + es_info_length],
                &mut es.desc,
            );
        }

        psm.es.push(es);
        es_base += 4 + es_info_length;
    }

    psm.version = version;

    // Check/modify our existing tracks
    for slot in tk.iter_mut() {
        if !slot.configured {
            continue;
        }

        let mut tk_tmp = PsTrack::default();
        if ps_track_fill(
            &mut tk_tmp,
            Some(psm),
            slot.id,
            Some(buffer),
            PsMappingOverride::None,
        )
        .is_err()
        {
            continue;
        }

        if tk_tmp.fmt.codec == slot.fmt.codec {
            continue;
        }

        // Replace with new version
        tk_tmp.configured = true;
        tk_tmp.updated = true;
        tk_tmp.es_id = slot.es_id;
        *slot = tk_tmp;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ps_id_to_tk_mapping_and_sizes() {
        assert_eq!(ps_id_to_tk(0x00), 0);
        assert_eq!(ps_id_to_tk(0xC0), 0);
        assert_eq!(ps_id_to_tk(0xFF), 0x3F);
        assert_eq!(ps_id_to_tk(PS_PACKET_ID_MASK_VOB | 0x80), 256 - 0xC0 + 0x80);
        assert_eq!(
            ps_id_to_tk(PS_PACKET_ID_MASK_EXTENDED | 0x55),
            512 - 0xC0 + 0x55
        );
        assert_eq!(ps_id_to_tk(PS_AOB_PACKET_ID_LPCM), 768 - 0xC0);
        assert_eq!(ps_id_to_tk(PS_AOB_PACKET_ID_MLP), 768 - 0xC0 + 1);
        assert_eq!(PS_TK_COUNT, 584);

        assert_eq!(ps_pkt_size(&[0, 0, 1, PS_STREAM_ID_END_STREAM]), Some(4));
        assert_eq!(
            ps_pkt_size(&[0, 0, 1, PS_STREAM_ID_PACK_HEADER, 0x44, 0, 0, 0, 0, 0, 0, 0, 0, 0xFA]),
            Some(14 + 2)
        );
        assert_eq!(ps_pkt_size(&[0, 0, 1, 0xE0, 0x01, 0x00]), Some(6 + 0x0100));
        assert_eq!(ps_pkt_size(&[0, 0, 1]), None);
    }

    #[test]
    fn test_ps_pack_and_pes_parsing() {
        // MPEG-2 pack header with SCR = 90000 (1 second) and mux_rate = 25200
        let pack = [
            0x00, 0x00, 0x01, PS_STREAM_ID_PACK_HEADER,
            0x44, 0x00, 0x16, 0xFC, 0x84, 0x01,
            0x01, 0x89, 0xC3, 0xF8,
        ];
        let (scr, mux_rate) = ps_pkt_parse_pack(&pack).expect("valid MPEG-2 pack header");
        assert_eq!(scr, VLC_TICK_0 + CLOCK_FREQ);
        assert_eq!(mux_rate, 25200);

        // PES packet with PTS = 90000, scrambled flag set, 2-byte payload
        let pes_bytes = vec![
            0x00, 0x00, 0x01, 0xE0, 0x00, 0x0A,
            0x90, // MPEG-2 PES + scrambling bits 0b01
            0x80, // PTS present
            0x05, // header_data_length = 5
            0x21, 0x00, 0x05, 0xBF, 0x21, // PTS = 90000 (0x15F90)
            0xAA, 0xBB,
        ];
        let mut frame = VlcFrame::new(pes_bytes);
        ps_pkt_parse_pes(&mut frame, 0).expect("valid PES");
        assert_eq!(frame.data, vec![0xAA, 0xBB]);
        assert_eq!(frame.flags & BLOCK_FLAG_SCRAMBLED, BLOCK_FLAG_SCRAMBLED);
        assert_eq!(frame.pts, VLC_TICK_0 + CLOCK_FREQ);
        assert_eq!(frame.dts, frame.pts);
    }

    #[test]
    fn test_ps_probing_h264_and_eac3() {
        let h264_sample = [
            0, 0, 1, 0x67, 0x42, 0x00, 0x1E,
            0, 0, 1, 0x68, 0xCE, 0x3C, 0x80,
            0, 0, 1, 0x05, 0x88, 0x84, 0x21,
            0, 0, 0, 0, 0, 0,
        ];
        assert!(ps_is_h264(&h264_sample));
        assert!(!ps_is_h264(&[0, 0, 1, 0x05, 0, 0, 0, 0, 0, 0]));

        let mut eac3 = [0u8; 8];
        eac3[0] = 0x0B;
        eac3[1] = 0x77;
        eac3[5] = 16 << 3;
        assert!(ps_is_eac3(&eac3));
        eac3[5] = 8 << 3;
        assert!(!ps_is_eac3(&eac3));
    }

    #[test]
    fn test_ps_psm_and_track_fill() {
        let mut tk = ps_track_table_new();
        let mut psm = PsPsm::new();

        // Pre-configure video track 0xE0 as MPEGV before PSM arrives
        let mut pre_pkt = vec![0u8; 16];
        pre_pkt[0..4].copy_from_slice(&[0x00, 0x00, 0x01, 0xE0]);
        ps_track_fill(&mut tk[ps_id_to_tk(0xE0)], None, 0xE0, Some(&pre_pkt), PsMappingOverride::None)
            .expect("default video track fill");
        tk[ps_id_to_tk(0xE0)].configured = true;
        assert_eq!(tk[ps_id_to_tk(0xE0)].fmt.codec, VLC_CODEC_MPGV);

        // Build a PSM mapping 0xE0 -> 0x1B (H264) and 0xC0 -> 0x0F (ADTS AAC, lang "eng")
        let mut psm_pkt = vec![
            0x00, 0x00, 0x01, STREAM_ID_PROGRAM_STREAM_MAP,
            0x00, 0x00, // length filled below
            0x88, 0x00, // current_next=1, version=1 (0x88 & 0xf8 = 0x88)
            0x00, 0x00, // program_stream_info_length = 0
            0x00, 15,   // elementary_stream_map_length = 15
            // ES 1: H.264 on 0xE0
            0x1B, 0xE0, 0x00, 0x00,
            // ES 2: ADTS AAC on 0xC0 with ISO 639 descriptor ("eng")
            0x0F, 0xC0, 0x00, 0x07,
            0x0A, 0x04, b'e', b'n', b'g', 0x00, 0x00,
            // 4-byte CRC placeholder
            0x00, 0x00, 0x00, 0x00,
        ];
        let payload_len = (psm_pkt.len() - 6) as u16;
        psm_pkt[4..6].copy_from_slice(&payload_len.to_be_bytes());

        ps_psm_fill(&mut psm, &psm_pkt, &mut tk).expect("valid PSM");
        assert_eq!(ps_id_to_type(Some(&psm), 0xE0), 0x1B);
        assert_eq!(tk[ps_id_to_tk(0xE0)].fmt.codec, VLC_CODEC_H264);
        assert!(tk[ps_id_to_tk(0xE0)].updated);

        let audio_tk = &mut tk[ps_id_to_tk(0xC0)];
        ps_track_fill(audio_tk, Some(&psm), 0xC0, None, PsMappingOverride::None)
            .expect("audio track fill from PSM");
        assert_eq!(audio_tk.fmt.codec, VLC_CODEC_MP4A);
        assert_eq!(audio_tk.fmt.original_fourcc, VLC_FOURCC_ADTS);
        assert_eq!(audio_tk.fmt.language.as_deref(), Some("eng"));
    }

    #[test]
    fn test_ps_pkt_id_vob_aob_extended() {
        // VOB AC-3 sub-stream 0x80
        let vob_ac3 = [0x00, 0x00, 0x01, STREAM_ID_PRIVATE_STREAM_1, 0x00, 0x10, 0x80, 0x00, 0x00, 0x80];
        assert_eq!(ps_pkt_id(&vob_ac3, PsSource::Vob), PS_PACKET_ID_MASK_VOB | 0x80);

        // AOB LPCM sub-stream 0xA0 with p[start+6] != 0x80
        let mut aob_lpcm = [0u8; 16];
        aob_lpcm[0..4].copy_from_slice(&[0x00, 0x00, 0x01, STREAM_ID_PRIVATE_STREAM_1]);
        aob_lpcm[8] = 0;
        aob_lpcm[9] = 0xA0;
        aob_lpcm[15] = 0x01;
        assert_eq!(ps_pkt_id(&aob_lpcm, PsSource::Aob), PS_AOB_PACKET_ID_LPCM);

        // Extended stream ID (VC-1 primary 0x55)
        let ext_vc1 = [
            0x00, 0x00, 0x01, STREAM_ID_EXTENDED_STREAM_ID, 0x00, 0x08,
            0x80, // mpeg2
            0x01, // extension_flag = 1
            0x03, // header_data_length
            0x01, // flags2: extension_field_flag = 1
            0x01, // extension_field_length = 1
            0x55, // stream_id_extension_flag = 0, id = 0x55
        ];
        assert_eq!(
            ps_pkt_id(&ext_vc1, PsSource::Unknown),
            PS_PACKET_ID_MASK_EXTENDED | 0x55
        );
    }
}
