//! Pure-Rust port of `videolan/vlc` `modules/demux/ty.c` (`TY Stream audio/video demux`).
//!
//! Original C module:
//! - Upstream path: `modules/demux/ty.c`
//! - Copyright (C) 2005 VLC authors and VideoLAN
//! - Copyright (C) 2005 by Neal Symms (tivo@freakinzoo.com) - February 2005
//!   based on code by Christopher Wingert for tivo-mplayer
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin ()` in `modules/demux/ty.c`.
pub const MODULE_SHORTNAME: &str = "TY";
pub const MODULE_DESCRIPTION: &str = "TY Stream audio/video demux";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_SCORE: i32 = 8;
pub const MODULE_SHORTCUTS: &[&str] = &["ty", "tivo"];
pub const MODULE_FILE_EXTENSIONS: &[&str] = &["ty", "ty+"];

/// FourCC codec constants matching `vlc_fourcc.h` and `modules/demux/ty.c`.
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_CEA608: VlcFourcc = VlcFourcc::from_bytes(*b"cc60");

/// Block flag indicating an intra/keyframe or standalone caption block (`BLOCK_FLAG_TYPE_I`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;

/// PES header lengths and PTS offsets for Series 1/2 and SA/DTiVo streams.
pub const SERIES1_PES_LENGTH: usize = 11;
pub const SERIES2_PES_LENGTH: usize = 16;
pub const AC3_PES_LENGTH: usize = 14;
pub const VIDEO_PES_LENGTH: usize = 16;
pub const DTIVO_PTS_OFFSET: usize = 6;
pub const SA_PTS_OFFSET: usize = 9;
pub const AC3_PTS_OFFSET: usize = 9;
pub const VIDEO_PTS_OFFSET: usize = 9;
pub const AC3_PKT_LENGTH: usize = 1536;

/// Elementary stream PES start code prefixes.
pub const TY_VIDEO_PACKET: [u8; 4] = [0x00, 0x00, 0x01, 0xe0];
pub const TY_MPEG_AUDIO_PACKET: [u8; 4] = [0x00, 0x00, 0x01, 0xc0];
pub const TY_AC3_AUDIO_PACKET: [u8; 4] = [0x00, 0x00, 0x01, 0xbd];

/// Number of chunks to probe during stream detection.
pub const CHUNK_PEEK_COUNT: usize = 3;

/// TiVo stream magic and structural constants.
pub const TIVO_PES_FILEID: u32 = 0xf546_7abd;
pub const TIVO_PART_LENGTH: u64 = 0x2000_0000; // 536,870,912 bytes
pub const CHUNK_SIZE: usize = 128 * 1024;
pub const REC_SIZE: usize = 16;
pub const CHUNK_HEADER_SIZE: usize = 4;
pub const MAX_NUM_RECS: usize = (CHUNK_SIZE - CHUNK_HEADER_SIZE) / REC_SIZE;

/// ES group identifier used for all TiVo elementary streams.
pub const TY_ES_GROUP: i32 = 1;

/// Maximum XDS payload size in bytes.
pub const XDS_MAX_DATA_SIZE: usize = 32;

/// Number of XDS classes (`XDS_MAX_CLASS_COUNT`).
pub const XDS_MAX_CLASS_COUNT: usize = 8;

/// Maximum buffered CEA-608 closed-caption payload size (`CC_MAX_DATA_SIZE` from `cc.h`).
pub const CC_MAX_DATA_SIZE: usize = 2 * 3 * 600;

/// TiVo record type constants.
pub const REC_TYPE_CC_FIELD1: u8 = 0x01;
pub const REC_TYPE_CC_FIELD2: u8 = 0x02;
pub const REC_TYPE_TIVO_DATA: u8 = 0x03;
pub const REC_TYPE_UNKNOWN_05: u8 = 0x05;
pub const REC_TYPE_AUDIO: u8 = 0xc0;
pub const REC_TYPE_VIDEO: u8 = 0xe0;

/// Subrecord type constants.
pub const SUBREC_CONTINUATION: u8 = 0x02;
pub const SUBREC_AUDIO_MPEG_PES: u8 = 0x03;
pub const SUBREC_AUDIO_SA_NO_PES: u8 = 0x04;
pub const SUBREC_VIDEO_PES_ONLY: u8 = 0x06;
pub const SUBREC_VIDEO_SEQ_HDR: u8 = 0x07;
pub const SUBREC_VIDEO_IFRAME: u8 = 0x08;
pub const SUBREC_AUDIO_AC3_PES: u8 = 0x09;
pub const SUBREC_VIDEO_PFRAME: u8 = 0x0a;
pub const SUBREC_VIDEO_BFRAME: u8 = 0x0b;
pub const SUBREC_VIDEO_GOP: u8 = 0x0c;

/// Record header parsed from a 16-byte TiVo chunk record entry (`ty_rec_hdr_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TyRecHdr {
    pub l_rec_size: i64,
    pub ex: [u8; 2],
    pub rec_type: u8,
    pub subrec_type: u8,
    pub b_ext: bool,
    /// TY PTS in nanoseconds from the record header.
    pub l_ty_pts: u64,
}

/// Sequence table entry parsed from a TiVo master chunk (`ty_seq_table_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TySeqTable {
    pub l_timestamp: u64,
    pub chunk_bitmask: [u8; 8],
}

/// TiVo receiver hardware variant (`tivo_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TivoType {
    #[default]
    Unknown,
    Sa,
    DTivo,
}

/// TiVo hardware generation (`tivo_series_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TivoSeries {
    #[default]
    Unknown,
    Series1,
    Series2,
}

/// TiVo audio stream encoding (`tivo_audio_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TivoAudio {
    #[default]
    Unknown,
    Ac3,
    Mpeg,
}

/// EIA-608 Extended Data Services (XDS) packet class (`xds_class_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum XdsClass {
    #[default]
    Current = 0,
    Future = 1,
    Channel = 2,
    Miscellaneous = 3,
    PublicService = 4,
    Reserved = 5,
    Undefined = 6,
    Other = 7,
}

impl XdsClass {
    pub const fn from_u8(val: u8) -> Option<Self> {
        match val {
            0 => Some(Self::Current),
            1 => Some(Self::Future),
            2 => Some(Self::Channel),
            3 => Some(Self::Miscellaneous),
            4 => Some(Self::PublicService),
            5 => Some(Self::Reserved),
            6 => Some(Self::Undefined),
            7 => Some(Self::Other),
            _ => None,
        }
    }
}

/// Buffered XDS packet accumulator (`xds_packet_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct XdsPacket {
    pub b_started: bool,
    pub i_data: usize,
    pub p_data: [u8; XDS_MAX_DATA_SIZE],
    pub i_sum: i32,
}

impl Default for XdsPacket {
    fn default() -> Self {
        Self {
            b_started: false,
            i_data: 0,
            p_data: [0; XDS_MAX_DATA_SIZE],
            i_sum: 0,
        }
    }
}

/// XDS program rating system (`xds_meta_program_rating_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum XdsMetaProgramRating {
    #[default]
    None,
    Mpaa,
    Tpg,
}

/// XDS program metadata (`xds_meta_program_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XdsMetaProgram {
    pub name: Option<String>,
    pub rating: XdsMetaProgramRating,
    pub rating_text: Option<String>,
}

/// Aggregated XDS channel & program metadata (`xds_meta_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XdsMeta {
    pub channel_name: Option<String>,
    pub channel_call_letter: Option<String>,
    pub channel_number: Option<String>,
    pub current: XdsMetaProgram,
    pub future: XdsMetaProgram,
}

/// XDS decoder state machine (`xds_t`).
#[derive(Debug, Clone)]
pub struct XdsState {
    pub b_xds: bool,
    pub i_class: XdsClass,
    pub i_type: u8,
    pub b_future: bool,
    pkt: Vec<[XdsPacket; 128]>,
    pub b_meta_changed: bool,
    pub meta: XdsMeta,
}

impl Default for XdsState {
    fn default() -> Self {
        Self::new()
    }
}

impl XdsState {
    /// Initializes a new XDS decoder state (`XdsInit`).
    pub fn new() -> Self {
        Self {
            b_xds: false,
            i_class: XdsClass::Other,
            i_type: 0,
            b_future: false,
            pkt: vec![[XdsPacket::default(); 128]; XDS_MAX_CLASS_COUNT],
            b_meta_changed: false,
            meta: XdsMeta::default(),
        }
    }

    /// Resets XDS state (`XdsInit` / `XdsExit`).
    pub fn reset(&mut self) {
        self.b_xds = false;
        self.i_class = XdsClass::Other;
        self.i_type = 0;
        self.b_future = false;
        for row in &mut self.pkt {
            for p in row.iter_mut() {
                p.b_started = false;
                p.i_data = 0;
                p.i_sum = 0;
            }
        }
        self.b_meta_changed = false;
        self.meta = XdsMeta::default();
    }

    /// Parses one XDS byte pair `(d1, d2)` (`XdsParse`).
    pub fn parse(&mut self, d1_raw: u8, d2_raw: u8) {
        let d1 = d1_raw & 0x7f;
        let d2 = d2_raw & 0x7f;

        if (0x01..=0x0e).contains(&d1) {
            let class_idx = ((d1 - 1) >> 1) as usize;
            let Some(i_class) = XdsClass::from_u8(class_idx as u8) else {
                self.b_xds = false;
                return;
            };
            let i_type = d2;
            let b_start = (d1 & 0x01) != 0;
            let pk = &mut self.pkt[i_class as usize][i_type as usize];

            if !b_start && !pk.b_started {
                self.b_xds = false;
                return;
            }

            self.b_xds = true;
            self.i_class = i_class;
            self.i_type = i_type;
            self.b_future = !b_start;
            pk.b_started = true;
            if b_start {
                pk.i_data = 0;
                pk.i_sum = i32::from(d1) + i32::from(d2);
            }
        } else if d1 == 0x0f && self.b_xds {
            let class_idx = self.i_class as usize;
            let type_idx = self.i_type as usize;
            let mut pk_copy = self.pkt[class_idx][type_idx];
            self.pkt[class_idx][type_idx].b_started = false;

            pk_copy.i_sum += i32::from(d1) + i32::from(d2);
            if (pk_copy.i_sum & 0x7f) != 0 {
                return;
            }
            if pk_copy.i_data == 0 {
                return;
            }

            self.decode_packet(&pk_copy);
        } else if d1 >= 0x20 && self.b_xds {
            let pk = &mut self.pkt[self.i_class as usize][self.i_type as usize];
            if pk.i_data + 2 > XDS_MAX_DATA_SIZE {
                self.b_xds = false;
                pk.b_started = false;
                return;
            }
            pk.p_data[pk.i_data] = d1 & 0x7f;
            pk.i_data += 1;
            pk.p_data[pk.i_data] = d2 & 0x7f;
            pk.i_data += 1;
            pk.i_sum += i32::from(d1) + i32::from(d2);
        } else {
            self.b_xds = false;
        }
    }

    fn change_string(&mut self, dst: &mut Option<String>, new_val: Option<&str>) -> bool {
        match (dst.as_deref(), new_val) {
            (Some(a), Some(b)) if a == b => false,
            (None, None) => false,
            _ => {
                *dst = new_val.map(str::to_owned);
                self.b_meta_changed = true;
                true
            }
        }
    }

    fn decode_packet(&mut self, pk: &XdsPacket) {
        match self.i_class {
            XdsClass::Current | XdsClass::Future => self.decode_current_future(pk),
            XdsClass::Channel => self.decode_channel(pk),
            XdsClass::Miscellaneous
            | XdsClass::PublicService
            | XdsClass::Reserved
            | XdsClass::Undefined
            | XdsClass::Other => {}
        }
    }

    fn decode_current_future(&mut self, pk: &XdsPacket) {
        let mut prg = if self.b_future {
            self.meta.future.clone()
        } else {
            self.meta.current.clone()
        };

        match self.i_type {
            0x03 => {
                let name = xds_string_utf8(&pk.p_data[..pk.i_data]);
                self.change_string(&mut prg.name, Some(&name));
            }
            0x05 => {
                let d0 = pk.p_data[0];
                let d1 = if pk.i_data > 1 { pk.p_data[1] } else { 0 };
                let i_rating = d0 & 0x18;
                if i_rating == 0x08 {
                    const TPG_RATINGS: [&str; 8] = [
                        "None", "TV-Y", "TV-Y7", "TV-G", "TV-PG", "TV-14", "TV-MA", "None",
                    ];
                    prg.rating = XdsMetaProgramRating::Tpg;
                    let idx = usize::from(d1 & 0x07);
                    self.change_string(&mut prg.rating_text, Some(TPG_RATINGS[idx]));
                } else if i_rating == 0x00 || i_rating == 0x10 {
                    const MPAA_RATINGS: [&str; 8] =
                        ["N/A", "G", "PG", "PG-13", "R", "NC-17", "X", "NR"];
                    prg.rating = XdsMetaProgramRating::Mpaa;
                    let idx = usize::from(d0 & 0x07);
                    self.change_string(&mut prg.rating_text, Some(MPAA_RATINGS[idx]));
                } else {
                    prg.rating = XdsMetaProgramRating::None;
                    self.change_string(&mut prg.rating_text, None);
                }
            }
            _ => {}
        }

        if self.b_future {
            self.meta.future = prg;
        } else {
            self.meta.current = prg;
        }
    }

    fn decode_channel(&mut self, pk: &XdsPacket) {
        match self.i_type {
            0x01 => {
                if pk.i_data < 2 {
                    return;
                }
                let name = xds_string_utf8(&pk.p_data[..pk.i_data]);
                let mut dst = self.meta.channel_name.take();
                self.change_string(&mut dst, Some(&name));
                self.meta.channel_name = dst;
            }
            0x02 => {
                if pk.i_data < 4 {
                    return;
                }
                let call = xds_string_utf8(&pk.p_data[..4]);
                let mut dst_call = self.meta.channel_call_letter.take();
                self.change_string(&mut dst_call, Some(&call));
                self.meta.channel_call_letter = dst_call;

                let mut dst_num = self.meta.channel_number.take();
                if pk.i_data >= 6 {
                    let chan = xds_string_utf8(&pk.p_data[4..6]);
                    self.change_string(&mut dst_num, Some(&chan));
                } else {
                    self.change_string(&mut dst_num, None);
                }
                self.meta.channel_number = dst_num;
            }
            0x03 | 0x04 => {}
            _ => {}
        }
    }
}

/// Converts EIA-608/XDS 7-bit character bytes to UTF-8 (`XdsStringUtf8`).
pub fn xds_string_utf8(src: &[u8]) -> String {
    let mut out = Vec::with_capacity(src.len() * 2);
    for &b in src {
        match b {
            0x2a => out.extend_from_slice(&[0xc3, 0xa1]), // á
            0x5c => out.extend_from_slice(&[0xc3, 0xa9]), // é
            0x5e => out.extend_from_slice(&[0xc3, 0xad]), // í
            0x5f => out.extend_from_slice(&[0xc3, 0xb3]), // ó
            0x60 => out.extend_from_slice(&[0xc3, 0xba]), // ú
            0x7b => out.extend_from_slice(&[0xc3, 0xa7]), // ç
            0x7c => out.extend_from_slice(&[0xc3, 0xb7]), // ÷
            0x7d => out.extend_from_slice(&[0xc3, 0x91]), // Ñ
            0x7e => out.extend_from_slice(&[0xc3, 0xb1]), // ñ
            other => out.push(other),
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// CEA-708 packet state machine embedded inside `CcData` (`modules/codec/cc.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum Cea708PktState {
    #[default]
    End,
    WaitBlockHeader,
    WaitExtBlockHeader,
    InBlock,
}

/// Closed-caption accumulator matching `cc_data_t` from `modules/codec/cc.h`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CcData {
    pub i_708channels: u64,
    pub i_608channels: u8,
    pub b_reorder: bool,
    pub cea708_pktsize: u8,
    pub cea708_seq: u8,
    pub cea708_sid_bs: u8,
    pub cea708_state: Cea708PktState,
    pub data: Vec<u8>,
}

impl CcData {
    /// Initializes a clean closed-caption accumulator (`cc_Init`).
    pub fn new() -> Self {
        Self {
            i_708channels: 0,
            i_608channels: 0,
            b_reorder: false,
            cea708_pktsize: 0,
            cea708_seq: 0,
            cea708_sid_bs: 0,
            cea708_state: Cea708PktState::End,
            data: Vec::new(),
        }
    }

    /// Flushes accumulated caption bytes (`cc_Flush`).
    pub fn flush(&mut self) {
        self.data.clear();
        self.cea708_state = Cea708PktState::End;
    }

    /// Builds the CC preamble byte for a field index (`CC_PKT_BYTE0`).
    pub const fn pkt_byte0(field: u8) -> u8 {
        0xfc | (0x03 & field)
    }

    fn probe_cea708_one_byte(&mut self, b_start: bool, cc: u8) {
        if b_start {
            let i_pkt_sequence = cc >> 6;
            if i_pkt_sequence > 0 && ((self.cea708_seq + 1) % 4) != i_pkt_sequence {
                self.cea708_pktsize = 0;
                self.cea708_seq = i_pkt_sequence;
                self.cea708_state = Cea708PktState::End;
            } else {
                self.cea708_seq = i_pkt_sequence;
                let pkt = cc & 63;
                self.cea708_pktsize = if pkt == 0 { 127 } else { pkt * 2 - 1 };
                self.cea708_state = Cea708PktState::WaitBlockHeader;
            }
        } else if self.cea708_pktsize == 0 {
            self.cea708_state = Cea708PktState::End;
        } else if self.cea708_state != Cea708PktState::End {
            match self.cea708_state {
                Cea708PktState::WaitBlockHeader => {
                    let mut i_sid = cc >> 5;
                    self.cea708_sid_bs = cc & 0x1f;
                    if i_sid != 0x00 && self.cea708_sid_bs != 0 {
                        if i_sid != 0x07 {
                            i_sid -= 1;
                            let mask = 1u64 << i_sid;
                            self.i_708channels |= mask + (mask - 1);
                            self.cea708_state = Cea708PktState::InBlock;
                        } else if self.cea708_sid_bs < 2 {
                            self.cea708_state = Cea708PktState::End;
                        } else {
                            self.cea708_state = Cea708PktState::WaitExtBlockHeader;
                        }
                    } else {
                        self.cea708_state = Cea708PktState::End;
                    }
                }
                Cea708PktState::WaitExtBlockHeader => {
                    let mut i_extsid = cc & 0x3f;
                    if i_extsid >= 0x07 {
                        i_extsid -= 1;
                        let mask = 1u64 << i_extsid;
                        self.i_708channels |= mask + (mask - 1);
                    }
                    if self.cea708_sid_bs == 0 {
                        self.cea708_state = Cea708PktState::WaitBlockHeader;
                    } else {
                        self.cea708_state = Cea708PktState::InBlock;
                    }
                }
                Cea708PktState::InBlock => {
                    self.cea708_sid_bs = self.cea708_sid_bs.saturating_sub(1);
                    if self.cea708_sid_bs == 0 {
                        self.cea708_state = Cea708PktState::WaitBlockHeader;
                    }
                }
                Cea708PktState::End => {}
            }
            self.cea708_pktsize -= 1;
            if self.cea708_pktsize == 0 {
                self.cea708_state = Cea708PktState::End;
            }
        }
    }

    fn probe_cea708(&mut self, i_field: u8, cc: [u8; 2]) {
        self.probe_cea708_one_byte(i_field == 3, cc[0]);
        self.probe_cea708_one_byte(false, cc[1]);
    }

    /// Appends one closed-caption field packet (`cc_AppendData`).
    pub fn append_data(&mut self, cc_preamble: u8, cc: [u8; 2]) -> bool {
        if self.data.len() + 3 > CC_MAX_DATA_SIZE {
            return false;
        }
        let i_field = cc_preamble & 0x03;
        if i_field == 0 || i_field == 1 {
            self.i_608channels |= 3 << (2 * i_field);
        } else {
            self.probe_cea708(i_field, cc);
            self.i_708channels |= 1;
        }
        self.data.push(cc_preamble);
        self.data.push(cc[0]);
        self.data.push(cc[1]);
        true
    }
}

/// Elementary stream descriptor passed when registering a stream (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TyEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub group: i32,
    pub packetized: bool,
    pub cc_channel: Option<usize>,
    pub description: Option<String>,
}

/// Opaque track handle returned by `TyEsOut::add_es`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct TyEsId(pub usize);

/// Output sink interface mirroring VLC's `es_out_t` calls made by `ty.c`.
pub trait TyEsOut {
    fn add_es(&mut self, fmt: TyEsFormat) -> TyEsId;
    fn send(&mut self, id: TyEsId, frame: VlcFrame);
    fn set_pcr(&mut self, pcr: VlcTick);
    fn set_group_meta(&mut self, group: i32, meta: VlcMeta);
    fn set_group_epg(&mut self, group: i32, current_event_name: &str);
}

/// Default in-memory `TyEsOut` implementation collecting tracks, frames, PCRs, and metadata.
#[derive(Debug, Default)]
pub struct TyBufferedEsOut {
    pub tracks: Vec<TyEsFormat>,
    pub packets: Vec<(TyEsId, VlcFrame)>,
    pub pcrs: Vec<VlcTick>,
    pub group_metas: Vec<(i32, VlcMeta)>,
    pub group_epg_events: Vec<(i32, String)>,
}

impl TyEsOut for TyBufferedEsOut {
    fn add_es(&mut self, fmt: TyEsFormat) -> TyEsId {
        let id = TyEsId(self.tracks.len());
        self.tracks.push(fmt);
        id
    }

    fn send(&mut self, id: TyEsId, frame: VlcFrame) {
        self.packets.push((id, frame));
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn set_group_meta(&mut self, group: i32, meta: VlcMeta) {
        self.group_metas.push((group, meta));
    }

    fn set_group_epg(&mut self, group: i32, current_event_name: &str) {
        self.group_epg_events
            .push((group, current_event_name.to_owned()));
    }
}

/// Result status returned by `TyDemuxer::demux` (`VLC_DEMUXER_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eof,
}

/// Control queries supported by `TyDemuxer::control` (`DEMUX_*`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlQuery {
    CanSeek,
    GetPosition,
    SetPosition(f64),
    GetTime,
    GetLength,
    SetTime(VlcTick),
}

/// Control query response values.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlReply {
    Bool(bool),
    Position(f64),
    Tick(VlcTick),
    Ack,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum PesSyncResult {
    Complete,
    PartialWithData,
    PartialNoData,
}

/// Reads a big-endian `u32` from the first 4 bytes (`U32_AT`).
#[inline]
pub fn u32_at(buf: &[u8]) -> u32 {
    u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]])
}

/// Reads a big-endian `u64` from the first 8 bytes (`U64_AT`).
#[inline]
pub fn u64_at(buf: &[u8]) -> u64 {
    u64::from_be_bytes([
        buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7],
    ])
}

/// Extracts a 33-bit 90 kHz MPEG-2 PES PTS/DTS timestamp (`GetPESTimestamp` in `mpeg/pes.h`).
#[inline]
pub fn get_pes_timestamp(data: &[u8]) -> i64 {
    let b0 = i64::from(data[0] & 0x0e) << 29;
    let b1 = i64::from(data[1]) << 22;
    let b2 = i64::from(data[2] & 0xfe) << 14;
    let b3 = i64::from(data[3]) << 7;
    let b4 = i64::from(data[4] >> 1);
    b0 | b1 | b2 | b3 | b4
}

/// Converts a 90 kHz timestamp to microsecond `VlcTick` (`FROM_SCALE_NZ` in `mpeg/timestamps.h`).
#[inline]
pub const fn from_scale_nz(ts_90khz: i64) -> VlcTick {
    ts_90khz * 100 / 9
}

/// Computes a VLC PTS from a 5-byte PES timestamp field (`get_pts`).
#[inline]
pub fn get_pts(buf: &[u8]) -> VlcTick {
    from_scale_nz(get_pes_timestamp(buf))
}

/// Converts TiVo nanosecond timestamps to `VlcTick` (`VLC_TICK_FROM_NS`).
#[inline]
pub const fn vlc_tick_from_ns(ns: u64) -> VlcTick {
    (ns / 1_000) as VlcTick
}

/// Converts a `VlcTick` (microseconds) to nanoseconds (`NS_FROM_VLC_TICK`).
#[inline]
pub const fn ns_from_vlc_tick(tick: VlcTick) -> u64 {
    if tick <= 0 {
        0
    } else {
        (tick as u64).saturating_mul(1_000)
    }
}

/// Searches `buffer` up to `search_len` bytes for a 4-byte ES start code (`find_es_header`).
pub fn find_es_header(header: &[u8; 4], buffer: &[u8], search_len: usize) -> Option<usize> {
    let mut count = 0usize;
    while count < search_len && count + 4 < buffer.len() {
        if &buffer[count..count + 4] == header {
            return Some(count);
        }
        count += 1;
    }
    None
}

/// Parses `num_recs` 16-byte chunk record headers (`parse_chunk_headers`).
///
/// Returns `(headers, total_payload_size)` or `None` if the headers are truncated
/// or the cumulative record payload size exceeds `CHUNK_SIZE - CHUNK_HEADER_SIZE`.
pub fn parse_chunk_headers(buf: &[u8], num_recs: usize) -> Option<(Vec<TyRecHdr>, usize)> {
    let needed = num_recs.checked_mul(REC_SIZE)?;
    if buf.len() < needed {
        return None;
    }

    let mut hdrs = Vec::with_capacity(num_recs);
    let mut total_l_rec_size: i64 = 0;

    for i in 0..num_recs {
        let r = &buf[i * REC_SIZE..(i + 1) * REC_SIZE];
        let rec_type = r[3];
        let subrec_type = r[2] & 0x0f;

        if (r[0] & 0x80) == 0x80 {
            let b1 = ((r[0] & 0x0f) << 4) | ((r[1] & 0xf0) >> 4);
            let b2 = ((r[1] & 0x0f) << 4) | ((r[2] & 0xf0) >> 4);
            hdrs.push(TyRecHdr {
                l_rec_size: 0,
                ex: [b1, b2],
                rec_type,
                subrec_type,
                b_ext: true,
                l_ty_pts: 0,
            });
        } else {
            let l_rec_size =
                (((i64::from(r[0]) << 8) | i64::from(r[1])) << 4) | i64::from(r[2] >> 4);
            total_l_rec_size += l_rec_size;
            if total_l_rec_size > (CHUNK_SIZE - CHUNK_HEADER_SIZE) as i64 {
                return None;
            }
            hdrs.push(TyRecHdr {
                l_rec_size,
                ex: [0, 0],
                rec_type,
                subrec_type,
                b_ext: false,
                l_ty_pts: u64_at(&r[8..16]),
            });
        }
    }

    Some((hdrs, total_l_rec_size as usize))
}

/// Pure-Rust TiVo `.ty` / `.ty+` stream demuxer (`demux_sys_t` + `Open`/`Demux`/`Control`).
pub struct TyDemuxer<R> {
    stream: R,
    pub p_video: Option<TyEsId>,
    pub p_audio: Option<TyEsId>,
    pub cc: CcData,
    pub p_cc: [Option<TyEsId>; 4],
    pub xds: XdsState,

    pub i_cur_chunk: u64,
    pub i_stuff_cnt: i64,
    pub i_stream_size: u64,
    pub b_seekable: bool,
    pub b_have_master: bool,
    pub tivo_type: TivoType,
    pub tivo_series: TivoSeries,
    pub audio_type: TivoAudio,
    pub i_pes_length: usize,
    pub i_pts_offset: usize,
    pub pes_buffer: [u8; 20],
    pub i_pes_buf_cnt: usize,
    pub l_ac3_pkt_size: usize,
    pub l_last_ty_pts: u64,
    pub l_first_ty_pts: u64,
    pub l_final_ty_pts: u64,
    pub i_seq_table_size: usize,
    pub i_bits_per_seq_entry: usize,

    pub last_audio_pts: VlcTick,
    pub last_video_pts: VlcTick,

    pub rec_hdrs: Vec<TyRecHdr>,
    pub i_cur_rec: usize,
    pub i_num_recs: usize,
    pub i_seq_rec: usize,
    pub seq_table: Vec<TySeqTable>,
    pub eof: bool,
    pub b_first_chunk: bool,
}

fn io_err(err: std::io::Error) -> VlcError {
    VlcError::Io(err.to_string())
}

impl<R: Read + Seek> TyDemuxer<R> {
    /// Opens and probes a TiVo TY stream (`Open`), registering audio and video ES tracks.
    pub fn open(
        stream: R,
        out: &mut dyn TyEsOut,
        force: bool,
        seekable: bool,
    ) -> VlcResult<Self> {
        let mut s = stream;
        let stream_size = s.seek(SeekFrom::End(0)).map_err(io_err)?;
        s.seek(SeekFrom::Start(0)).map_err(io_err)?;

        let mut peek = [0u8; 12];
        let peeked = Self::read_up_to(&mut s, &mut peek)?;
        s.seek(SeekFrom::Start(0)).map_err(io_err)?;
        if peeked < 12 {
            return Err(VlcError::Generic("stream shorter than 12 bytes".into()));
        }

        let is_master = u32_at(&peek[0..4]) == TIVO_PES_FILEID;
        if (!is_master
            || u32_at(&peek[4..8]) != 0x02
            || u32_at(&peek[8..12]) != CHUNK_SIZE as u32)
            && !force
        {
            return Err(VlcError::Generic("not a valid TY stream".into()));
        }

        let mut demux = Self {
            stream: s,
            p_video: None,
            p_audio: None,
            cc: CcData::new(),
            p_cc: [None; 4],
            xds: XdsState::new(),
            i_cur_chunk: 0,
            i_stuff_cnt: 0,
            i_stream_size: stream_size,
            b_seekable: seekable,
            b_have_master: is_master,
            tivo_type: TivoType::Unknown,
            tivo_series: TivoSeries::Unknown,
            audio_type: TivoAudio::Unknown,
            i_pes_length: 0,
            i_pts_offset: 0,
            pes_buffer: [0; 20],
            i_pes_buf_cnt: 0,
            l_ac3_pkt_size: 0,
            l_last_ty_pts: 0,
            l_first_ty_pts: 0,
            l_final_ty_pts: 0,
            i_seq_table_size: 0,
            i_bits_per_seq_entry: 0,
            last_audio_pts: VLC_TICK_INVALID,
            last_video_pts: VLC_TICK_INVALID,
            rec_hdrs: Vec::new(),
            i_cur_rec: 0,
            i_num_recs: 0,
            i_seq_rec: 0,
            seq_table: Vec::new(),
            eof: false,
            b_first_chunk: true,
        };

        demux.probe_stream()?;

        let audio_codec = if demux.audio_type == TivoAudio::Mpeg {
            VLC_CODEC_MPGA
        } else {
            VLC_CODEC_A52
        };
        demux.p_audio = Some(out.add_es(TyEsFormat {
            category: EsCategory::Audio,
            codec: audio_codec,
            group: TY_ES_GROUP,
            packetized: false,
            cc_channel: None,
            description: None,
        }));
        demux.p_video = Some(out.add_es(TyEsFormat {
            category: EsCategory::Video,
            codec: VLC_CODEC_MPGV,
            group: TY_ES_GROUP,
            packetized: false,
            cc_channel: None,
            description: None,
        }));

        Ok(demux)
    }

    fn read_up_to(stream: &mut R, buf: &mut [u8]) -> VlcResult<usize> {
        let mut total = 0;
        while total < buf.len() {
            match stream.read(&mut buf[total..]) {
                Ok(0) => break,
                Ok(n) => total += n,
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(io_err(e)),
            }
        }
        Ok(total)
    }

    fn skip_bytes(&mut self, mut count: usize) -> VlcResult<usize> {
        let mut scratch = [0u8; 4096];
        let mut skipped = 0usize;
        while count > 0 {
            let to_read = count.min(scratch.len());
            let n = Self::read_up_to(&mut self.stream, &mut scratch[..to_read])?;
            skipped += n;
            count -= n;
            if n < to_read {
                break;
            }
        }
        Ok(skipped)
    }

    fn peek_bytes(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let pos = self.stream.stream_position().map_err(io_err)?;
        let mut buf = vec![0u8; len];
        let n = Self::read_up_to(&mut self.stream, &mut buf)?;
        buf.truncate(n);
        self.stream.seek(SeekFrom::Start(pos)).map_err(io_err)?;
        Ok(buf)
    }

    /// Probes the first `CHUNK_PEEK_COUNT` chunks to detect TiVo series, type, and audio codec.
    pub fn probe_stream(&mut self) -> VlcResult<()> {
        let needed = CHUNK_PEEK_COUNT * CHUNK_SIZE;
        let buf = self.peek_bytes(needed)?;
        if buf.len() < needed {
            return Err(VlcError::Generic(format!(
                "Can't peek {CHUNK_PEEK_COUNT} chunks"
            )));
        }

        for i in 0..CHUNK_PEEK_COUNT {
            let chunk = &buf[i * CHUNK_SIZE..(i + 1) * CHUNK_SIZE];
            self.analyze_chunk(chunk)?;
            if self.tivo_series != TivoSeries::Unknown
                && self.audio_type != TivoAudio::Unknown
                && self.tivo_type != TivoType::Unknown
            {
                break;
            }
        }

        if self.tivo_series == TivoSeries::Unknown
            || self.audio_type == TivoAudio::Unknown
            || self.tivo_type == TivoType::Unknown
        {
            return Err(VlcError::Generic(
                "Can't determine TiVo series/audio/type".into(),
            ));
        }

        Ok(())
    }

    /// Analyzes a single 128 KiB chunk to classify Series 1/2, SA/DTiVo, and AC3/MPEG (`analyze_chunk`).
    pub fn analyze_chunk(&mut self, chunk: &[u8]) -> VlcResult<()> {
        if chunk.len() < CHUNK_HEADER_SIZE {
            return Err(VlcError::InvalidArg("chunk smaller than header".into()));
        }
        if u32_at(&chunk[0..4]) == TIVO_PES_FILEID {
            return Ok(());
        }

        let i_num_recs = usize::from(chunk[0]);
        if i_num_recs < 5 || i_num_recs >= MAX_NUM_RECS {
            return Ok(());
        }

        let body = &chunk[CHUNK_HEADER_SIZE..];
        let Some((hdrs, _payload_size)) = parse_chunk_headers(body, i_num_recs) else {
            return Err(VlcError::Generic("invalid chunk record headers".into()));
        };

        let mut i_num_6e0 = 0usize;
        let mut i_num_be0 = 0usize;
        let mut i_num_9c0 = 0usize;
        let mut i_num_3c0 = 0usize;

        for h in &hdrs {
            let code = (u16::from(h.subrec_type) << 8) | u16::from(h.rec_type);
            match code {
                0x6e0 => i_num_6e0 += 1,
                0xbe0 => i_num_be0 += 1,
                0x3c0 => i_num_3c0 += 1,
                0x9c0 => i_num_9c0 += 1,
                _ => {}
            }
        }

        if i_num_6e0 > 0 {
            self.tivo_series = TivoSeries::Series1;
            self.i_pes_length = SERIES1_PES_LENGTH;
        } else if i_num_be0 > 0 {
            self.tivo_series = TivoSeries::Series2;
            self.i_pes_length = SERIES2_PES_LENGTH;
        }

        if i_num_9c0 > 0 {
            self.audio_type = TivoAudio::Ac3;
            self.tivo_type = TivoType::DTivo;
            self.i_pts_offset = AC3_PTS_OFFSET;
            self.i_pes_length = AC3_PES_LENGTH;
        } else if i_num_3c0 > 0 {
            self.audio_type = TivoAudio::Mpeg;
        }

        if self.tivo_type == TivoType::Unknown {
            let mut i_data_offset = REC_SIZE * i_num_recs;
            for h in &hdrs {
                let code = (u16::from(h.subrec_type) << 8) | u16::from(h.rec_type);
                if code == 0x3c0 && h.l_rec_size > 15 && i_data_offset <= body.len() {
                    if let Some(i_pes_offset) =
                        find_es_header(&TY_MPEG_AUDIO_PACKET, &body[i_data_offset..], 5)
                    {
                        if i_data_offset + 6 + i_pes_offset < body.len()
                            && (body[i_data_offset + 6 + i_pes_offset] & 0x80) == 0x80
                        {
                            self.tivo_type = TivoType::Sa;
                            self.i_pts_offset = SA_PTS_OFFSET;
                        } else {
                            self.tivo_type = TivoType::DTivo;
                            self.i_pts_offset = DTIVO_PTS_OFFSET;
                        }
                        break;
                    }
                }
                i_data_offset = i_data_offset.saturating_add(h.l_rec_size.max(0) as usize);
                if i_data_offset > body.len() {
                    break;
                }
            }
        }

        Ok(())
    }

    /// Parses a master chunk at the current stream position (`parse_master`).
    pub fn parse_master(&mut self) -> VlcResult<()> {
        let i_save_pos = self.stream.stream_position().map_err(io_err)?;
        self.seq_table.clear();

        let mut mst_buf = [0u8; 32];
        if Self::read_up_to(&mut self.stream, &mut mst_buf)? != 32 {
            return Err(VlcError::Generic("short master chunk header".into()));
        }

        let i_map_size = u32_at(&mst_buf[20..24]);
        let table_bytes = u32_at(&mst_buf[28..32]);

        if i_save_pos + 32 + u64::from(table_bytes) > self.i_stream_size {
            return Err(VlcError::Generic("master SEQ table exceeds stream size".into()));
        }
        if i_map_size > u32::MAX / 8 {
            return Err(VlcError::Generic("SEQ map size overflow".into()));
        }

        self.i_bits_per_seq_entry = (i_map_size as usize) * 8;
        let entry_size = 8usize + (i_map_size as usize);
        self.i_seq_table_size = (table_bytes as usize) / entry_size;

        if self.i_seq_table_size == 0 {
            return Ok(());
        }

        let mut table = Vec::with_capacity(self.i_seq_table_size);
        for _ in 0..self.i_seq_table_size {
            let mut ts_buf = [0u8; 8];
            if Self::read_up_to(&mut self.stream, &mut ts_buf)? != 8 {
                return Err(VlcError::Generic("truncated SEQ entry timestamp".into()));
            }
            let l_timestamp = u64_at(&ts_buf);
            let mut entry = TySeqTable {
                l_timestamp,
                chunk_bitmask: [0u8; 8],
            };
            if i_map_size > 8 {
                if self.skip_bytes(i_map_size as usize)? != i_map_size as usize {
                    return Err(VlcError::Generic("truncated SEQ bitmask".into()));
                }
            } else {
                let map_len = i_map_size as usize;
                if Self::read_up_to(&mut self.stream, &mut entry.chunk_bitmask[..map_len])?
                    < map_len
                {
                    return Err(VlcError::Generic("truncated SEQ bitmask".into()));
                }
            }
            table.push(entry);
        }

        self.l_first_ty_pts = table[0].l_timestamp;
        self.l_final_ty_pts = table[self.i_seq_table_size - 1].l_timestamp;
        self.seq_table = table;
        self.b_have_master = true;

        self.stream
            .seek(SeekFrom::Start(i_save_pos + CHUNK_SIZE as u64))
            .map_err(io_err)?;
        Ok(())
    }

    /// Reads the next chunk header and its record headers (`get_chunk_header`).
    ///
    /// Returns `Ok(true)` if a chunk was loaded, or `Ok(false)` on EOF / invalid chunk count.
    pub fn get_chunk_header(&mut self) -> VlcResult<bool> {
        loop {
            if self.i_stuff_cnt > 0 {
                let stuff = self.i_stuff_cnt as usize;
                if self.skip_bytes(stuff)? != stuff {
                    return Ok(false);
                }
                self.i_stuff_cnt = 0;
            }

            let peek = self.peek_bytes(4)?;
            self.i_cur_chunk += 1;

            if peek.len() < 4 || u32_at(&peek[0..4]) == 0 {
                self.eof = true;
                return Ok(false);
            }

            if u32_at(&peek[0..4]) == TIVO_PES_FILEID {
                if self.parse_master().is_err() {
                    return Ok(false);
                }
                continue;
            }

            let i_num_recs: usize;
            if (peek[3] & 0x80) != 0 {
                i_num_recs = (usize::from(peek[1]) << 8) + usize::from(peek[0]);
                let mut seq_rec = (usize::from(peek[3]) << 8) + usize::from(peek[2]);
                if seq_rec != 0xffff {
                    seq_rec &= !0x8000;
                }
                self.i_seq_rec = seq_rec;
            } else {
                i_num_recs = usize::from(peek[0]);
                self.i_seq_rec = usize::from(peek[1]);
            }
            self.i_num_recs = i_num_recs;

            if i_num_recs >= MAX_NUM_RECS {
                return Ok(false);
            }

            self.i_cur_rec = 0;
            self.b_first_chunk = false;
            self.rec_hdrs.clear();

            if self.skip_bytes(4)? != 4 {
                return Ok(false);
            }

            let hdr_bytes_len = i_num_recs * REC_SIZE;
            let mut hdr_buf = vec![0u8; hdr_bytes_len];
            if Self::read_up_to(&mut self.stream, &mut hdr_buf)? < hdr_bytes_len {
                self.eof = true;
                return Ok(false);
            }

            let Some((hdrs, payload_size)) = parse_chunk_headers(&hdr_buf, i_num_recs) else {
                self.i_num_recs = 0;
                return Err(VlcError::Generic("invalid chunk record headers".into()));
            };
            self.rec_hdrs = hdrs;
            self.i_stuff_cnt =
                (CHUNK_SIZE - 4 - i_num_recs * REC_SIZE) as i64 - (payload_size as i64);
            return Ok(true);
        }
    }

    /// Reads and demuxes one record from the current chunk (`Demux`).
    pub fn demux(&mut self, out: &mut dyn TyEsOut) -> VlcResult<DemuxStatus> {
        if self.eof {
            return Ok(DemuxStatus::Eof);
        }

        if self.b_first_chunk || self.i_cur_rec >= self.i_num_recs {
            if !self.get_chunk_header()? || self.i_num_recs == 0 {
                return Ok(DemuxStatus::Eof);
            }
        }

        let rec = self.rec_hdrs[self.i_cur_rec];
        let mut frame = if !rec.b_ext {
            let rec_size = rec.l_rec_size;
            if rec_size <= 0 {
                self.i_cur_rec += 1;
                return Ok(DemuxStatus::Success);
            }
            let len = rec_size as usize;
            let mut data = vec![0u8; len];
            let read_len = Self::read_up_to(&mut self.stream, &mut data)?;
            if read_len != len {
                return Ok(DemuxStatus::Eof);
            }
            Some(VlcFrame::new(data))
        } else {
            None
        };

        match rec.rec_type {
            REC_TYPE_VIDEO => {
                let f = frame.take().ok_or_else(|| {
                    VlcError::Generic("video record missing payload block".into())
                })?;
                self.demux_rec_video(&rec, f, out)?;
            }
            REC_TYPE_AUDIO => {
                let f = frame.take().ok_or_else(|| {
                    VlcError::Generic("audio record missing payload block".into())
                })?;
                self.demux_rec_audio(&rec, f, out);
            }
            REC_TYPE_CC_FIELD1 | REC_TYPE_CC_FIELD2 => {
                if !self.demux_rec_cc(&rec, out) {
                    return Err(VlcError::Generic("failed to append closed-caption data".into()));
                }
            }
            REC_TYPE_TIVO_DATA | REC_TYPE_UNKNOWN_05 => {}
            _ => {}
        }

        self.i_cur_rec += 1;
        Ok(DemuxStatus::Success)
    }

    /// Handles demuxer control queries (`Control`).
    pub fn control(&mut self, query: DemuxControlQuery) -> VlcResult<DemuxControlReply> {
        match query {
            DemuxControlQuery::CanSeek => Ok(DemuxControlReply::Bool(self.b_seekable)),
            DemuxControlQuery::GetPosition => {
                if self.i_stream_size != 0 {
                    let pos = self.stream.stream_position().map_err(io_err)?;
                    Ok(DemuxControlReply::Position(
                        (pos as f64) / (self.i_stream_size as f64),
                    ))
                } else {
                    Err(VlcError::Generic("unknown stream size".into()))
                }
            }
            DemuxControlQuery::SetPosition(pct) => {
                if self.i_stream_size != 0 {
                    self.stream_seek_pct(pct)?;
                    Ok(DemuxControlReply::Ack)
                } else {
                    Err(VlcError::Generic("unknown stream size".into()))
                }
            }
            DemuxControlQuery::GetTime => {
                Ok(DemuxControlReply::Tick(vlc_tick_from_ns(self.l_last_ty_pts)))
            }
            DemuxControlQuery::GetLength => Ok(DemuxControlReply::Tick(0)),
            DemuxControlQuery::SetTime(tick) => {
                self.stream_seek_time(ns_from_vlc_tick(tick))?;
                Ok(DemuxControlReply::Ack)
            }
        }
    }

    fn check_sync_pes(&mut self, frame: &mut VlcFrame, offset: Option<usize>) -> PesSyncResult {
        let Some(off) = offset else {
            self.pes_buffer[..4].copy_from_slice(&[0; 4]);
            self.i_pes_buf_cnt = 4;
            return PesSyncResult::PartialNoData;
        };

        if off + self.i_pes_length > frame.data.len() {
            let rem = frame.data.len() - off;
            let copy_len = rem.min(self.pes_buffer.len());
            self.pes_buffer[..copy_len].copy_from_slice(&frame.data[off..off + copy_len]);
            self.i_pes_buf_cnt = copy_len;

            if off > 0 {
                frame.data.truncate(off);
                return PesSyncResult::PartialWithData;
            }
            return PesSyncResult::PartialNoData;
        }

        if frame.data.len() < off + self.i_pts_offset + 5 {
            return PesSyncResult::PartialNoData;
        }

        self.last_audio_pts = VLC_TICK_0 + get_pts(&frame.data[off + self.i_pts_offset..]);
        frame.pts = self.last_audio_pts;

        frame.data.drain(off..off + self.i_pes_length);
        PesSyncResult::Complete
    }

    fn demux_rec_video(
        &mut self,
        rec_hdr: &TyRecHdr,
        mut frame: VlcFrame,
        out: &mut dyn TyEsOut,
    ) -> VlcResult<()> {
        let subrec_type = rec_hdr.subrec_type;

        if subrec_type != SUBREC_CONTINUATION
            && subrec_type != SUBREC_VIDEO_GOP
            && subrec_type != SUBREC_VIDEO_IFRAME
            && frame.data.len() > 4
        {
            let search_len = (frame.data.len() - TY_VIDEO_PACKET.len()).min(5);
            if let Some(es_offset) = find_es_header(&TY_VIDEO_PACKET, &frame.data, search_len) {
                if es_offset + VIDEO_PTS_OFFSET + 5 <= frame.data.len() {
                    self.last_video_pts =
                        VLC_TICK_0 + get_pts(&frame.data[es_offset + VIDEO_PTS_OFFSET..]);
                    if subrec_type != SUBREC_VIDEO_PES_ONLY {
                        if frame.data.len() >= VIDEO_PES_LENGTH + es_offset {
                            frame.data.drain(..VIDEO_PES_LENGTH + es_offset);
                        } else {
                            frame.data.clear();
                        }
                    }
                }
            }
        }

        if subrec_type == SUBREC_VIDEO_PES_ONLY {
            return Ok(());
        }

        if subrec_type != SUBREC_CONTINUATION {
            if subrec_type == SUBREC_VIDEO_GOP && frame.data.len() >= 6 {
                frame.data[5] |= 0x08;
            }
            if subrec_type == SUBREC_VIDEO_SEQ_HDR {
                self.l_last_ty_pts = rec_hdr.l_ty_pts;
            } else {
                self.l_last_ty_pts = self.l_last_ty_pts.saturating_add(35_000_000);
            }
            if self.last_video_pts != VLC_TICK_INVALID {
                frame.pts = self.last_video_pts;
                self.last_video_pts = VLC_TICK_INVALID;
            }
        }

        const CC_DESCRIPTIONS: [&str; 4] = [
            "Closed captions 1",
            "Closed captions 2",
            "Closed captions 3",
            "Closed captions 4",
        ];
        let mut chans = self.cc.i_608channels;
        for (i, desc) in CC_DESCRIPTIONS.iter().enumerate() {
            if chans == 0 {
                break;
            }
            if (chans & 1) != 0 && self.p_cc[i].is_none() {
                self.p_cc[i] = Some(out.add_es(TyEsFormat {
                    category: EsCategory::Spu,
                    codec: VLC_CODEC_CEA608,
                    group: TY_ES_GROUP,
                    packetized: false,
                    cc_channel: Some(i),
                    description: Some((*desc).to_owned()),
                }));
            }
            chans >>= 1;
        }

        if frame.pts != VLC_TICK_INVALID && !self.cc.data.is_empty() {
            for cc_id in self.p_cc.iter().flatten() {
                let mut cc_frame = VlcFrame::new(self.cc.data.clone());
                cc_frame.flags |= BLOCK_FLAG_TYPE_I;
                cc_frame.pts = frame.pts;
                out.send(*cc_id, cc_frame);
            }
            self.cc.flush();
        }

        if let Some(video_id) = self.p_video {
            out.send(video_id, frame);
        }
        Ok(())
    }

    fn demux_rec_audio(
        &mut self,
        rec_hdr: &TyRecHdr,
        mut frame: VlcFrame,
        out: &mut dyn TyEsOut,
    ) {
        let subrec_type = rec_hdr.subrec_type;

        if subrec_type == SUBREC_CONTINUATION {
            if self.i_pes_buf_cnt > 0 && self.i_pes_length >= self.i_pes_buf_cnt {
                let i_need = self.i_pes_length - self.i_pes_buf_cnt;
                if i_need >= frame.data.len() {
                    let take = frame
                        .data
                        .len()
                        .min(self.pes_buffer.len() - self.i_pes_buf_cnt);
                    self.pes_buffer[self.i_pes_buf_cnt..self.i_pes_buf_cnt + take]
                        .copy_from_slice(&frame.data[..take]);
                    self.i_pes_buf_cnt += take;
                    return;
                }

                self.pes_buffer[self.i_pes_buf_cnt..self.i_pes_buf_cnt + i_need]
                    .copy_from_slice(&frame.data[..i_need]);
                frame.data.drain(..i_need);

                let sig = if self.audio_type == TivoAudio::Mpeg {
                    &TY_MPEG_AUDIO_PACKET
                } else {
                    &TY_AC3_AUDIO_PACKET
                };
                if let Some(es_offset) = find_es_header(sig, &self.pes_buffer, 5) {
                    if es_offset + self.i_pts_offset + 5 <= self.pes_buffer.len() {
                        self.last_audio_pts = VLC_TICK_0
                            + get_pts(&self.pes_buffer[es_offset + self.i_pts_offset..]);
                        frame.pts = self.last_audio_pts;
                    }
                }
                self.i_pes_buf_cnt = 0;
            }

            if self.audio_type == TivoAudio::Ac3 && self.tivo_series == TivoSeries::Series2 {
                if self.l_ac3_pkt_size + frame.data.len() > AC3_PKT_LENGTH {
                    let new_len = frame.data.len().saturating_sub(2);
                    frame.data.truncate(new_len);
                    self.l_ac3_pkt_size = 0;
                } else {
                    self.l_ac3_pkt_size += frame.data.len();
                }
            }
        } else if subrec_type == SUBREC_AUDIO_MPEG_PES {
            let es_offset = find_es_header(&TY_MPEG_AUDIO_PACKET, &frame.data, 5);
            if es_offset == Some(0) && frame.data.len() == REC_SIZE {
                self.last_audio_pts = VLC_TICK_0 + get_pts(&frame.data[SA_PTS_OFFSET..]);
                return;
            }
            if self.check_sync_pes(&mut frame, es_offset) == PesSyncResult::PartialNoData {
                return;
            }
        } else if subrec_type == SUBREC_AUDIO_SA_NO_PES {
            if self.last_audio_pts != VLC_TICK_INVALID {
                frame.pts = self.last_audio_pts;
            }
        } else if subrec_type == SUBREC_AUDIO_AC3_PES {
            let es_offset = find_es_header(&TY_AC3_AUDIO_PACKET, &frame.data, 5);
            if self.check_sync_pes(&mut frame, es_offset) == PesSyncResult::PartialNoData {
                return;
            }
            if self.tivo_series == TivoSeries::Series2 {
                if frame.data.len() > AC3_PKT_LENGTH {
                    let new_len = frame.data.len().saturating_sub(2);
                    frame.data.truncate(new_len);
                    self.l_ac3_pkt_size = 0;
                } else {
                    self.l_ac3_pkt_size = frame.data.len();
                }
            }
        } else {
            return;
        }

        if frame.pts != VLC_TICK_INVALID {
            out.set_pcr(frame.pts);
        }
        if let Some(audio_id) = self.p_audio {
            out.send(audio_id, frame);
        }
    }

    fn demux_rec_cc(&mut self, rec_hdr: &TyRecHdr, out: &mut dyn TyEsOut) -> bool {
        let i_field = if rec_hdr.rec_type == REC_TYPE_CC_FIELD1 {
            0u8
        } else if rec_hdr.rec_type == REC_TYPE_CC_FIELD2 {
            1u8
        } else {
            return false;
        };

        if i_field == 1 {
            self.demux_decode_xds(rec_hdr.ex[0], rec_hdr.ex[1], out);
        }

        self.cc.append_data(CcData::pkt_byte0(i_field), rec_hdr.ex)
    }

    fn demux_decode_xds(&mut self, d1: u8, d2: u8, out: &mut dyn TyEsOut) {
        self.xds.parse(d1, d2);
        if self.xds.b_meta_changed {
            let mut meta = VlcMeta::new();
            if let Some(name) = &self.xds.meta.channel_name {
                meta.set("publisher", name.as_str());
            }
            if let Some(call) = &self.xds.meta.channel_call_letter {
                meta.set("title", call.as_str());
            }
            if let Some(num) = &self.xds.meta.channel_number {
                meta.set("Channel number", num.as_str());
            }
            out.set_group_meta(TY_ES_GROUP, meta);

            if let Some(event_name) = &self.xds.meta.current.name {
                out.set_group_epg(TY_ES_GROUP, event_name);
            }
        }
        self.xds.b_meta_changed = false;
    }

    /// Seeks to a fractional position `[0.0, 1.0]` within the stream (`ty_stream_seek_pct`).
    pub fn stream_seek_pct(&mut self, seek_pct: f64) -> VlcResult<()> {
        if !self.b_seekable {
            return Err(VlcError::Unsupported("stream is not seekable".into()));
        }

        let clamped = seek_pct.clamp(0.0, 1.0);
        let seek_pos = ((self.i_stream_size as f64) * clamped) as u64;
        self.i_cur_chunk = seek_pos / (CHUNK_SIZE as u64);

        let part_offset = (seek_pos / TIVO_PART_LENGTH) * TIVO_PART_LENGTH;
        self.stream
            .seek(SeekFrom::Start(part_offset))
            .map_err(io_err)?;
        self.parse_master()?;

        self.stream
            .seek(SeekFrom::Start(self.i_cur_chunk * (CHUNK_SIZE as u64)))
            .map_err(io_err)?;

        self.i_stuff_cnt = 0;
        self.get_chunk_header()?;

        let chunk_frac = ((seek_pos % (CHUNK_SIZE as u64)) as f64) / (CHUNK_SIZE as f64);
        self.i_cur_rec = (chunk_frac * (self.i_num_recs as f64)) as usize;
        if self.i_cur_rec > self.rec_hdrs.len() {
            self.i_cur_rec = self.rec_hdrs.len();
        }

        let mut skip_amt: u64 = 0;
        for i in 0..self.i_cur_rec {
            skip_amt += self.rec_hdrs[i].l_rec_size.max(0) as u64;
        }
        let chunk_base = if self.i_cur_chunk > 0 {
            (self.i_cur_chunk - 1) * (CHUNK_SIZE as u64)
        } else {
            0
        };
        let target = chunk_base + ((self.i_num_recs * REC_SIZE) as u64) + skip_amt + 4;
        self.stream.seek(SeekFrom::Start(target)).map_err(io_err)?;
        Ok(())
    }

    /// Seeks to an exact TiVo nanosecond timestamp (`ty_stream_seek_time`).
    pub fn stream_seek_time(&mut self, mut l_seek_time: u64) -> VlcResult<()> {
        if !self.b_seekable || !self.b_have_master {
            return Err(VlcError::Unsupported(
                "stream is not seekable or lacks master chunk".into(),
            ));
        }

        let l_cur_pos = self.stream.stream_position().map_err(io_err)?;
        let mut i_cur_part = l_cur_pos / TIVO_PART_LENGTH;

        // Bound iterations to prevent infinite loops on malformed SEQ tables.
        for _ in 0..64 {
            while l_seek_time < self.l_first_ty_pts {
                if i_cur_part == 0 {
                    self.eof = self.stream.seek(SeekFrom::Start(l_cur_pos)).is_err();
                    return Err(VlcError::Generic("Attempt to seek past BOF".into()));
                }
                self.stream
                    .seek(SeekFrom::Start((i_cur_part - 1) * TIVO_PART_LENGTH))
                    .map_err(io_err)?;
                i_cur_part -= 1;
                self.parse_master()?;
            }

            while l_seek_time > self.l_final_ty_pts {
                if (i_cur_part + 1) * TIVO_PART_LENGTH > self.i_stream_size {
                    self.eof = self.stream.seek(SeekFrom::Start(l_cur_pos)).is_err();
                    return Err(VlcError::Generic("seek error past EOF".into()));
                }
                self.stream
                    .seek(SeekFrom::Start((i_cur_part + 1) * TIVO_PART_LENGTH))
                    .map_err(io_err)?;
                i_cur_part += 1;
                self.parse_master()?;
            }

            let mut i_seq_entry = 0usize;
            let mut l_fwd_stamp = 1u64;
            let mut found_i = self.i_seq_table_size;

            for i in 1..self.i_seq_table_size {
                if self.seq_table[i].l_timestamp > l_seek_time {
                    l_fwd_stamp = self.seq_table[i].l_timestamp;
                    i_seq_entry = i - 1;
                    found_i = i;
                    break;
                }
            }

            if found_i == self.i_seq_table_size {
                if (i_cur_part + 1) * TIVO_PART_LENGTH > self.i_stream_size {
                    self.eof = self.stream.seek(SeekFrom::Start(l_cur_pos)).is_err();
                    return Err(VlcError::Generic("seek error past EOF".into()));
                }
                self.stream
                    .seek(SeekFrom::Start((i_cur_part + 1) * TIVO_PART_LENGTH))
                    .map_err(io_err)?;
                i_cur_part += 1;
                self.parse_master()?;
                i_seq_entry = 0;
            }

            let mut chunk_idx = self.i_bits_per_seq_entry;
            if self.i_bits_per_seq_entry <= 8 * 8 {
                for i in 0..self.i_bits_per_seq_entry {
                    let bitmask_byte = self.seq_table[i_seq_entry].chunk_bitmask[i / 8];
                    if (bitmask_byte & (1 << (i % 8))) != 0 {
                        let l_chunk_nr = (i_seq_entry * self.i_bits_per_seq_entry + i) as u64;
                        let l_chunk_offset = (l_chunk_nr + 1) * (CHUNK_SIZE as u64);
                        self.stream
                            .seek(SeekFrom::Start(
                                i_cur_part * TIVO_PART_LENGTH + l_chunk_offset,
                            ))
                            .map_err(io_err)?;
                        self.i_stuff_cnt = 0;
                        self.get_chunk_header()?;
                        if self.i_seq_rec >= self.i_num_recs {
                            let orig_chunk = (l_cur_pos / (CHUNK_SIZE as u64)) * (CHUNK_SIZE as u64);
                            if self.stream.seek(SeekFrom::Start(orig_chunk)).is_err() {
                                self.eof = true;
                            }
                            self.i_stuff_cnt = 0;
                            let _ = self.get_chunk_header();
                            return Err(VlcError::Generic(
                                "no SEQ hdr in chunk; table had one".into(),
                            ));
                        }
                        if self.rec_hdrs[self.i_seq_rec].l_ty_pts >= l_seek_time {
                            chunk_idx = i;
                            break;
                        }
                    }
                }
            }

            if chunk_idx == self.i_bits_per_seq_entry {
                l_seek_time = l_fwd_stamp;
                continue;
            }

            let mut skip_cnt = 0usize;
            for j in 0..self.i_seq_rec {
                skip_cnt += self.rec_hdrs[j].l_rec_size.max(0) as usize;
            }
            if self.skip_bytes(skip_cnt)? != skip_cnt {
                return Err(VlcError::Generic("failed skipping to SEQ record".into()));
            }
            self.i_cur_rec = self.i_seq_rec;
            return Ok(());
        }

        Err(VlcError::Generic("time seek exceeded iteration limit".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn write_rec_hdr(
        buf: &mut [u8],
        rec_type: u8,
        subrec_type: u8,
        size: usize,
        ty_pts: u64,
    ) {
        buf[0] = ((size >> 12) & 0x7f) as u8;
        buf[1] = ((size >> 4) & 0xff) as u8;
        buf[2] = (((size & 0x0f) << 4) as u8) | (subrec_type & 0x0f);
        buf[3] = rec_type;
        buf[8..16].copy_from_slice(&ty_pts.to_be_bytes());
    }

    fn write_ext_rec_hdr(buf: &mut [u8], rec_type: u8, subrec_type: u8, b1: u8, b2: u8) {
        buf[0] = 0x80 | (b1 >> 4);
        buf[1] = ((b1 & 0x0f) << 4) | (b2 >> 4);
        buf[2] = ((b2 & 0x0f) << 4) | (subrec_type & 0x0f);
        buf[3] = rec_type;
    }

    #[test]
    fn test_pts_and_es_header_helpers() {
        // Construct a 90 kHz PTS = 90_000 (1.0 second -> 1_000_000 us)
        // 90_000 = 0x0001_5F90 -> bits [32:30]=0, [29:22]=0, [21:15]=2, [14:7]=0xBF, [6:0]=0x10
        let pts_val: i64 = 90_000;
        let pts_bytes = [
            0x21 | (((pts_val >> 29) & 0x0e) as u8),
            ((pts_val >> 22) & 0xff) as u8,
            0x01 | (((pts_val >> 14) & 0xfe) as u8),
            ((pts_val >> 7) & 0xff) as u8,
            0x01 | (((pts_val << 1) & 0xfe) as u8),
        ];
        assert_eq!(get_pes_timestamp(&pts_bytes), 90_000);
        assert_eq!(get_pts(&pts_bytes), 1_000_000);
        assert_eq!(vlc_tick_from_ns(2_500_000_000), 2_500_000);
        assert_eq!(ns_from_vlc_tick(2_500_000), 2_500_000_000);

        let buf = [0xff, 0x00, 0x00, 0x01, 0xe0, 0xaa, 0xbb];
        assert_eq!(find_es_header(&TY_VIDEO_PACKET, &buf, 5), Some(1));
        assert_eq!(find_es_header(&TY_AC3_AUDIO_PACKET, &buf, 5), None);
    }

    #[test]
    fn test_parse_chunk_headers_normal_and_extended() {
        let mut raw = vec![0u8; REC_SIZE * 2];
        write_rec_hdr(&mut raw[0..16], REC_TYPE_VIDEO, SUBREC_VIDEO_SEQ_HDR, 512, 123_456);
        write_ext_rec_hdr(&mut raw[16..32], REC_TYPE_CC_FIELD2, 0x00, 0x41, 0x42);

        let (hdrs, payload) = parse_chunk_headers(&raw, 2).expect("valid chunk headers");
        assert_eq!(payload, 512);
        assert_eq!(hdrs.len(), 2);
        assert!(!hdrs[0].b_ext);
        assert_eq!(hdrs[0].rec_type, REC_TYPE_VIDEO);
        assert_eq!(hdrs[0].subrec_type, SUBREC_VIDEO_SEQ_HDR);
        assert_eq!(hdrs[0].l_rec_size, 512);
        assert_eq!(hdrs[0].l_ty_pts, 123_456);

        assert!(hdrs[1].b_ext);
        assert_eq!(hdrs[1].rec_type, REC_TYPE_CC_FIELD2);
        assert_eq!(hdrs[1].ex, [0x41, 0x42]);
        assert_eq!(hdrs[1].l_rec_size, 0);
    }

    #[test]
    fn test_xds_parser_program_and_channel_meta() {
        let mut xds = XdsState::new();
        // Start Current Program Name (class=0 -> d1=0x01, type=0x03)
        // Checksum: 0x01 + 0x03 + 'N' + 'E' + 'W' + 'S' + 0x0f + chk == 0 (mod 128)
        let bytes = [
            (0x01u8, 0x03u8),
            (b'N', b'E'),
            (b'W', b'S'),
        ];
        let sum: i32 = bytes.iter().map(|&(a, b)| i32::from(a) + i32::from(b)).sum();
        let chk = ((128 - ((sum + 0x0f) & 0x7f)) & 0x7f) as u8;
        for &(a, b) in &bytes {
            xds.parse(a, b);
        }
        xds.parse(0x0f, chk);
        assert!(xds.b_meta_changed);
        assert_eq!(xds.meta.current.name.as_deref(), Some("NEWS"));

        // Spanish UTF-8 mapping
        assert_eq!(xds_string_utf8(&[0x2a, 0x7d, 0x7e]), "áÑñ");
    }

    #[test]
    fn test_demux_probe_and_read_series1_sa_chunk() {
        // Build 3 chunks (master + 2 data chunks) so probe_stream succeeds.
        let mut stream_data = vec![0u8; CHUNK_PEEK_COUNT * CHUNK_SIZE];

        // Chunk 0: master chunk header
        stream_data[0..4].copy_from_slice(&TIVO_PES_FILEID.to_be_bytes());
        stream_data[4..8].copy_from_slice(&2u32.to_be_bytes());
        stream_data[8..12].copy_from_slice(&(CHUNK_SIZE as u32).to_be_bytes());
        // bitmask size = 4 bytes, 1 SEQ entry = 12 bytes
        stream_data[20..24].copy_from_slice(&4u32.to_be_bytes());
        stream_data[28..32].copy_from_slice(&12u32.to_be_bytes());
        stream_data[32..40].copy_from_slice(&1_000_000_000u64.to_be_bytes());
        stream_data[40] = 0x01; // chunk 0 has SEQ

        // Chunk 1: 5 records (minimum for analyze_chunk): S1 (0x6e0), SEQ (0x7e0), CC field2, SA MPEG audio PES (0x3c0), SA MPEG audio data (0x4c0)
        let c1 = CHUNK_SIZE;
        stream_data[c1] = 5; // 8-bit num_recs
        stream_data[c1 + 1] = 1; // seq_rec = 1
        let mut hdr_off = c1 + CHUNK_HEADER_SIZE;
        let mut data_off = c1 + CHUNK_HEADER_SIZE + 5 * REC_SIZE;

        // Rec 0: 0x6e0 (Series 1 video PES only, 16 bytes)
        write_rec_hdr(&mut stream_data[hdr_off..hdr_off + 16], REC_TYPE_VIDEO, SUBREC_VIDEO_PES_ONLY, 16, 0);
        stream_data[data_off..data_off + 4].copy_from_slice(&TY_VIDEO_PACKET);
        stream_data[data_off + 9..data_off + 14].copy_from_slice(&[0x21, 0x00, 0x03, 0x00, 0x01]);
        hdr_off += 16;
        data_off += 16;

        // Rec 1: 0x7e0 (SEQ header video frame, 16 bytes)
        write_rec_hdr(&mut stream_data[hdr_off..hdr_off + 16], REC_TYPE_VIDEO, SUBREC_VIDEO_SEQ_HDR, 16, 1_000_000_000);
        stream_data[data_off..data_off + 4].copy_from_slice(&[0x00, 0x00, 0x01, 0xb3]);
        hdr_off += 16;
        data_off += 16;

        // Rec 2: extended CC field 2 (0x02)
        write_ext_rec_hdr(&mut stream_data[hdr_off..hdr_off + 16], REC_TYPE_CC_FIELD2, 0, 0x20, 0x20);
        hdr_off += 16;

        // Rec 3: 0x3c0 (SA MPEG audio PES header, 16 bytes, bit 0x80 set at byte 6)
        write_rec_hdr(&mut stream_data[hdr_off..hdr_off + 16], REC_TYPE_AUDIO, SUBREC_AUDIO_MPEG_PES, 16, 0);
        stream_data[data_off..data_off + 4].copy_from_slice(&TY_MPEG_AUDIO_PACKET);
        stream_data[data_off + 6] = 0x80;
        stream_data[data_off + 9..data_off + 14].copy_from_slice(&[0x21, 0x00, 0x03, 0x00, 0x01]);
        hdr_off += 16;
        data_off += 16;

        // Rec 4: 0x4c0 (SA MPEG audio payload, 32 bytes)
        write_rec_hdr(&mut stream_data[hdr_off..hdr_off + 16], REC_TYPE_AUDIO, SUBREC_AUDIO_SA_NO_PES, 32, 0);
        stream_data[data_off..data_off + 4].copy_from_slice(&[0xff, 0xfd, 0x80, 0x00]);

        let mut out = TyBufferedEsOut::default();
        let mut demux = TyDemuxer::open(Cursor::new(stream_data), &mut out, false, true)
            .expect("probe should detect S1 SA MPEG stream");

        assert_eq!(demux.tivo_series, TivoSeries::Series1);
        assert_eq!(demux.tivo_type, TivoType::Sa);
        assert_eq!(demux.audio_type, TivoAudio::Mpeg);
        assert_eq!(out.tracks.len(), 2);

        // Demux all 5 records from chunk 1
        for _ in 0..5 {
            assert_eq!(demux.demux(&mut out).unwrap(), DemuxStatus::Success);
        }
        assert_eq!(demux.l_last_ty_pts, 1_000_000_000);
        assert_eq!(
            demux.control(DemuxControlQuery::GetTime).unwrap(),
            DemuxControlReply::Tick(1_000_000)
        );
        // Video SEQ frame + Audio payload frame emitted
        assert_eq!(out.packets.len(), 2);
        assert!(!out.pcrs.is_empty());
    }
}
