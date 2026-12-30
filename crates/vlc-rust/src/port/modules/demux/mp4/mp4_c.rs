//! Pure-Rust port of `videolan/vlc` `modules/demux/mp4/mp4.c` (and companion
//! definitions from `modules/demux/mp4/mp4.h`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/demux/mp4/mp4.c`
//! - Copyright (C) 2001-2004, 2010 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::cmp::{max, min};

use crate::prelude::*;

/// Configuration key prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "mp4-";

/// Default HEIF still-image duration in seconds (`HEIF_DEFAULT_DURATION`).
pub const HEIF_DEFAULT_DURATION: f64 = 10.0;

/// How far the PCR advances per demux round (`DEMUX_INCREMENT`).
pub const DEMUX_INCREMENT: VlcTick = vlc_tick_from_ms(250);

/// Maximum preloading to handle track interleaving (`DEMUX_TRACK_MAX_PRELOAD`).
pub const DEMUX_TRACK_MAX_PRELOAD: VlcTick = vlc_tick_from_sec(15);

/// Sentinel indicating unlimited preload (`INVALID_PRELOAD`).
pub const INVALID_PRELOAD: VlcTick = u32::MAX as VlcTick;

/// Sentinel indicating unknown CTS delta (`UNKNOWN_DELTA`).
pub const UNKNOWN_DELTA: u32 = u32::MAX;

/// Maximum valid tick (`VLC_TICK_MAX`).
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// Minimum valid tick (`VLC_TICK_MIN`).
pub const VLC_TICK_MIN: VlcTick = i64::MIN;

/// Sentinel indicating an invalid/absent PTS (`INVALID_PTS`).
pub const INVALID_PTS: VlcTick = VLC_TICK_MIN;

/// Sentinel indicating an invalid segment time (`INVALID_SEGMENT_TIME`).
pub const INVALID_SEGMENT_TIME: VlcTick = VLC_TICK_MAX;

/// Small-buffer inline entry count per chunk (`MP4_CHUNK_SMALLBUF_ENTRIES`).
pub const MP4_CHUNK_SMALLBUF_ENTRIES: usize = 2;

/// `mfro` box fixed byte size (`MP4_MFRO_BOXSIZE`).
pub const MP4_MFRO_BOXSIZE: usize = 16;

/// Fixed-point 16.16 divisor (`BLOCK16x16`).
pub const BLOCK16x16: i32 = 0x1_0000;

/// Maximum audio channels for reordering (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 9;

/// RTP reception hint sample header size (`SAMPLEHEADERSIZE`).
pub const SAMPLEHEADERSIZE: usize = 4;

/// RTP packet header size inside hint sample (`RTPPACKETSIZE`).
pub const RTPPACKETSIZE: usize = 12;

/// RTP sample constructor struct size (`CONSTRUCTORSIZE`).
pub const CONSTRUCTORSIZE: usize = 16;

/// Frame flag: P-frame (`BLOCK_FLAG_TYPE_P`).
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0002;

/// Frame flag: discontinuity (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;

/// Track enabled flag in `tkhd` (`MP4_TRACK_ENABLED`).
pub const MP4_TRACK_ENABLED: u32 = 0x0001;

/// ES priority constants (`ES_PRIORITY_NOT_DEFAULTABLE`, `ES_PRIORITY_SELECTABLE_MIN`).
pub const ES_PRIORITY_NOT_DEFAULTABLE: i32 = -1;
pub const ES_PRIORITY_SELECTABLE_MIN: i32 = 0;

/// `trun` box flags.
pub const MP4_TRUN_DATA_OFFSET: u32 = 0x0001;
pub const MP4_TRUN_SAMPLE_DURATION: u32 = 0x0100;
pub const MP4_TRUN_SAMPLE_SIZE: u32 = 0x0200;
pub const MP4_TRUN_SAMPLE_TIME_OFFSET: u32 = 0x0800;

/// `tfhd` box flags.
pub const MP4_TFHD_BASE_DATA_OFFSET: u32 = 0x0001;
pub const MP4_TFHD_DFLT_SAMPLE_DURATION: u32 = 0x0008;
pub const MP4_TFHD_DFLT_SAMPLE_SIZE: u32 = 0x0010;
pub const MP4_TFHD_DEFAULT_BASE_IS_MOOF: u32 = 0x020000;

/// Track usage flags (`USEAS_*`).
pub const USEAS_NONE: u32 = 0;
pub const USEAS_CHAPTERS: u32 = 1 << 0;
pub const USEAS_TIMECODE: u32 = 1 << 1;

/// Box / atom FourCC constants.
pub const ATOM_ROOT: VlcFourcc = VlcFourcc::from_bytes(*b"root");
pub const ATOM_MOOV: VlcFourcc = VlcFourcc::from_bytes(*b"moov");
pub const ATOM_FOOV: VlcFourcc = VlcFourcc::from_bytes(*b"foov");
pub const ATOM_MOOF: VlcFourcc = VlcFourcc::from_bytes(*b"moof");
pub const ATOM_MDAT: VlcFourcc = VlcFourcc::from_bytes(*b"mdat");
pub const ATOM_UDTA: VlcFourcc = VlcFourcc::from_bytes(*b"udta");
pub const ATOM_FREE: VlcFourcc = VlcFourcc::from_bytes(*b"free");
pub const ATOM_SKIP: VlcFourcc = VlcFourcc::from_bytes(*b"skip");
pub const ATOM_WIDE: VlcFourcc = VlcFourcc::from_bytes(*b"wide");
pub const ATOM_UUID: VlcFourcc = VlcFourcc::from_bytes(*b"uuid");
pub const ATOM_PNOT: VlcFourcc = VlcFourcc::from_bytes(*b"pnot");
pub const ATOM_FTYP: VlcFourcc = VlcFourcc::from_bytes(*b"ftyp");
pub const ATOM_MVHD: VlcFourcc = VlcFourcc::from_bytes(*b"mvhd");
pub const ATOM_MVEX: VlcFourcc = VlcFourcc::from_bytes(*b"mvex");
pub const ATOM_TREX: VlcFourcc = VlcFourcc::from_bytes(*b"trex");
pub const ATOM_MEHD: VlcFourcc = VlcFourcc::from_bytes(*b"mehd");
pub const ATOM_TRAK: VlcFourcc = VlcFourcc::from_bytes(*b"trak");
pub const ATOM_TKHD: VlcFourcc = VlcFourcc::from_bytes(*b"tkhd");
pub const ATOM_TREF: VlcFourcc = VlcFourcc::from_bytes(*b"tref");
pub const ATOM_MDIA: VlcFourcc = VlcFourcc::from_bytes(*b"mdia");
pub const ATOM_MDHD: VlcFourcc = VlcFourcc::from_bytes(*b"mdhd");
pub const ATOM_HDLR: VlcFourcc = VlcFourcc::from_bytes(*b"hdlr");
pub const ATOM_MINF: VlcFourcc = VlcFourcc::from_bytes(*b"minf");
pub const ATOM_SMHD: VlcFourcc = VlcFourcc::from_bytes(*b"smhd");
pub const ATOM_VMHD: VlcFourcc = VlcFourcc::from_bytes(*b"vmhd");
pub const ATOM_HMHD: VlcFourcc = VlcFourcc::from_bytes(*b"hmhd");
pub const ATOM_STBL: VlcFourcc = VlcFourcc::from_bytes(*b"stbl");
pub const ATOM_STSD: VlcFourcc = VlcFourcc::from_bytes(*b"stsd");
pub const ATOM_STCO: VlcFourcc = VlcFourcc::from_bytes(*b"stco");
pub const ATOM_CO64: VlcFourcc = VlcFourcc::from_bytes(*b"co64");
pub const ATOM_STSC: VlcFourcc = VlcFourcc::from_bytes(*b"stsc");
pub const ATOM_STSZ: VlcFourcc = VlcFourcc::from_bytes(*b"stsz");
pub const ATOM_STZ2: VlcFourcc = VlcFourcc::from_bytes(*b"stz2");
pub const ATOM_STTS: VlcFourcc = VlcFourcc::from_bytes(*b"stts");
pub const ATOM_CTTS: VlcFourcc = VlcFourcc::from_bytes(*b"ctts");
pub const ATOM_CSLG: VlcFourcc = VlcFourcc::from_bytes(*b"cslg");
pub const ATOM_STSS: VlcFourcc = VlcFourcc::from_bytes(*b"stss");
pub const ATOM_SBGP: VlcFourcc = VlcFourcc::from_bytes(*b"sbgp");
pub const ATOM_SGPD: VlcFourcc = VlcFourcc::from_bytes(*b"sgpd");
pub const ATOM_EDTS: VlcFourcc = VlcFourcc::from_bytes(*b"edts");
pub const ATOM_ELST: VlcFourcc = VlcFourcc::from_bytes(*b"elst");
pub const ATOM_TSEL: VlcFourcc = VlcFourcc::from_bytes(*b"tsel");
pub const ATOM_LOAD: VlcFourcc = VlcFourcc::from_bytes(*b"load");
pub const ATOM_RMRA: VlcFourcc = VlcFourcc::from_bytes(*b"rmra");
pub const ATOM_RMDA: VlcFourcc = VlcFourcc::from_bytes(*b"rmda");
pub const ATOM_RDRF: VlcFourcc = VlcFourcc::from_bytes(*b"rdrf");
pub const ATOM_CHPL: VlcFourcc = VlcFourcc::from_bytes(*b"chpl");
pub const ATOM_HMMT: VlcFourcc = VlcFourcc::from_bytes(*b"HMMT");
pub const ATOM_TRAF: VlcFourcc = VlcFourcc::from_bytes(*b"traf");
pub const ATOM_TFHD: VlcFourcc = VlcFourcc::from_bytes(*b"tfhd");
pub const ATOM_TFDT: VlcFourcc = VlcFourcc::from_bytes(*b"tfdt");
pub const ATOM_TRUN: VlcFourcc = VlcFourcc::from_bytes(*b"trun");
pub const ATOM_SIDX: VlcFourcc = VlcFourcc::from_bytes(*b"sidx");
pub const ATOM_MFRA: VlcFourcc = VlcFourcc::from_bytes(*b"mfra");
pub const ATOM_MFRO: VlcFourcc = VlcFourcc::from_bytes(*b"mfro");
pub const ATOM_TFRA: VlcFourcc = VlcFourcc::from_bytes(*b"tfra");
pub const ATOM_MFHD: VlcFourcc = VlcFourcc::from_bytes(*b"mfhd");
pub const ATOM_CHAP: VlcFourcc = VlcFourcc::from_bytes(*b"chap");
pub const ATOM_TMCD: VlcFourcc = VlcFourcc::from_bytes(*b"tmcd");
pub const ATOM_RRTP: VlcFourcc = VlcFourcc::from_bytes(*b"rrtp");
pub const ATOM_SOUN: VlcFourcc = VlcFourcc::from_bytes(*b"soun");
pub const ATOM_PICT: VlcFourcc = VlcFourcc::from_bytes(*b"pict");
pub const ATOM_VIDE: VlcFourcc = VlcFourcc::from_bytes(*b"vide");
pub const ATOM_HINT: VlcFourcc = VlcFourcc::from_bytes(*b"hint");
pub const ATOM_TX3G: VlcFourcc = VlcFourcc::from_bytes(*b"tx3g");
pub const ATOM_TEXT: VlcFourcc = VlcFourcc::from_bytes(*b"text");
pub const ATOM_SUBP: VlcFourcc = VlcFourcc::from_bytes(*b"subp");
pub const ATOM_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
pub const ATOM_SBTL: VlcFourcc = VlcFourcc::from_bytes(*b"sbtl");
pub const ATOM_CLCP: VlcFourcc = VlcFourcc::from_bytes(*b"clcp");
pub const ATOM_TWOS: VlcFourcc = VlcFourcc::from_bytes(*b"twos");
pub const ATOM_SOWT: VlcFourcc = VlcFourcc::from_bytes(*b"sowt");
pub const ATOM_RAW: VlcFourcc = VlcFourcc::from_bytes(*b"raw ");
pub const ATOM_NONE: VlcFourcc = VlcFourcc::from_bytes(*b"NONE");
pub const ATOM_NAME: VlcFourcc = VlcFourcc::from_bytes(*b"name");
pub const ATOM_0XA9NAM: VlcFourcc = VlcFourcc::from_bytes([0xa9, b'n', b'a', b'm']);

/// Major / compatible brand FourCCs.
pub const BRAND_ISOM: VlcFourcc = VlcFourcc::from_bytes(*b"isom");
pub const BRAND_3GP4: VlcFourcc = VlcFourcc::from_bytes(*b"3gp4");
pub const BRAND_3GP5: VlcFourcc = VlcFourcc::from_bytes(*b"3gp5");
pub const BRAND_3GP6: VlcFourcc = VlcFourcc::from_bytes(*b"3gp6");
pub const BRAND_3GP7: VlcFourcc = VlcFourcc::from_bytes(*b"3gp7");
pub const BRAND_QT: VlcFourcc = VlcFourcc::from_bytes(*b"qt  ");
pub const BRAND_ISML: VlcFourcc = VlcFourcc::from_bytes(*b"isml");
pub const BRAND_DASH: VlcFourcc = VlcFourcc::from_bytes(*b"dash");
pub const BRAND_M4A: VlcFourcc = VlcFourcc::from_bytes(*b"M4A ");
pub const BRAND_SMOO: VlcFourcc = VlcFourcc::from_bytes(*b"smoo");
pub const BRAND_HEIC: VlcFourcc = VlcFourcc::from_bytes(*b"heic");
pub const BRAND_HEIX: VlcFourcc = VlcFourcc::from_bytes(*b"heix");
pub const BRAND_MIF1: VlcFourcc = VlcFourcc::from_bytes(*b"mif1");
pub const BRAND_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");
pub const BRAND_AVCI: VlcFourcc = VlcFourcc::from_bytes(*b"avci");
pub const BRAND_AVIF: VlcFourcc = VlcFourcc::from_bytes(*b"avif");
pub const BRAND_F4V: VlcFourcc = VlcFourcc::from_bytes(*b"f4v ");

/// Embedded MPEG handler FourCCs rejected by MP4 demuxer.
pub const HANDLER_M1V: VlcFourcc = VlcFourcc::from_bytes(*b"m1v ");
pub const HANDLER_M1S: VlcFourcc = VlcFourcc::from_bytes(*b"m1s ");
pub const HANDLER_MPEG: VlcFourcc = VlcFourcc::from_bytes(*b"mpeg");

/// Codec FourCC constants referenced by `mp4.c`.
pub const VLC_CODEC_WEBVTT: VlcFourcc = VlcFourcc::from_bytes(*b"wvtt");
pub const VLC_CODEC_TTML: VlcFourcc = VlcFourcc::from_bytes(*b"ttml");
pub const VLC_CODEC_QTXT: VlcFourcc = VlcFourcc::from_bytes(*b"qtxt");
pub const VLC_CODEC_TX3G: VlcFourcc = VlcFourcc::from_bytes(*b"tx3g");
pub const VLC_CODEC_SPU: VlcFourcc = VlcFourcc::from_bytes(*b"spu ");
pub const VLC_CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
pub const VLC_CODEC_CEA608: VlcFourcc = VlcFourcc::from_bytes(*b"c608");
pub const VLC_CODEC_CEA708: VlcFourcc = VlcFourcc::from_bytes(*b"c708");
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
pub const VLC_CODEC_APV: VlcFourcc = VlcFourcc::from_bytes(*b"apv1");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_AMR_NB: VlcFourcc = VlcFourcc::from_bytes(*b"samr");
pub const VLC_CODEC_AMR_WB: VlcFourcc = VlcFourcc::from_bytes(*b"sawb");
pub const VLC_CODEC_GSM: VlcFourcc = VlcFourcc::from_bytes(*b"gsm ");
pub const VLC_CODEC_ADPCM_IMA_QT: VlcFourcc = VlcFourcc::from_bytes(*b"ima4");
pub const VLC_CODEC_MACE3: VlcFourcc = VlcFourcc::from_bytes(*b"MAC3");
pub const VLC_CODEC_MACE6: VlcFourcc = VlcFourcc::from_bytes(*b"MAC6");
pub const VLC_CODEC_ULAW: VlcFourcc = VlcFourcc::from_bytes(*b"ulaw");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");
pub const VLC_CODEC_DVD_LPCM: VlcFourcc = VlcFourcc::from_bytes(*b"lpcm");

/// Sample group types.
pub const SAMPLEGROUP_RAP: u32 = u32::from_be_bytes(*b"rap ");
pub const SAMPLEGROUP_ROLL: u32 = u32::from_be_bytes(*b"roll");

/// Microsoft Smooth Streaming `Tfxd` UUID.
pub const TFXD_BOX_UUID: [u8; 16] = [
    0x6d, 0x1d, 0x9b, 0x05, 0x42, 0xd5, 0x44, 0xe6, 0x80, 0xe2, 0x14, 0x1d, 0xaf, 0xf7, 0x57, 0xb2,
];

/// Sample time unit (`stime_t`).
pub type STime = i64;

/// Demuxer step status (`VLC_DEMUXER_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eos,
    Eof,
    Error,
    Fatal,
}

/// Matching mode for `MP4_SampleToGroupInfo`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SampleGroupMatch {
    Exact,
    LastValid,
}

/// RTP timestamp synchronization mode (`RTP_timstamp_synchronization_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RtpTimestampSync {
    UnknownSync = 0,
    Unsynchronized = 1,
    Synchronized = 2,
    Reserved = 3,
}

/// Demux control query (`DEMUX_*`).
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlQuery {
    CanSeek,
    GetPosition,
    SetPosition { pos: f64, accurate: bool },
    GetSeekpoint,
    SetSeekpoint(usize),
    GetTime,
    SetTime { time: VlcTick, accurate: bool },
    GetLength,
    GetFps,
    GetTitleCount,
    SetTitle(i32),
    TestAndClearUpdateSeekpoint,
    GetPtsDelay,
    CanPause,
    SetPauseState(bool),
    CanControlPace,
    Unsupported,
}

/// Response to `DemuxControlQuery`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlResult {
    Bool(bool),
    F64(f64),
    I32(i32),
    Tick(VlcTick),
    Unit,
}

/// Seekpoint / chapter entry (`seekpoint_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeekPoint {
    pub name: String,
    pub time_offset: VlcTick,
}

/// Title / chapter container (`input_title_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputTitle {
    pub length: VlcTick,
    pub seekpoints: Vec<SeekPoint>,
}

/// Replay gain info (`audio_replay_gain_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioReplayGain {
    pub track_gain: Option<f32>,
    pub track_peak: Option<f32>,
    pub reference_loudness: Option<f32>,
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub id: u32,
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub language: Option<String>,
    pub description: Option<String>,
    pub priority: i32,
    pub bitrate: u32,
    pub extra: Vec<u8>,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub audio_rate: u32,
    pub audio_channels: u16,
    pub audio_blockalign: u32,
    pub subs_forced: bool,
    pub replay_gain: AudioReplayGain,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            id: 0,
            cat: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            original_fourcc: VlcFourcc::default(),
            language: None,
            description: None,
            priority: ES_PRIORITY_SELECTABLE_MIN,
            bitrate: 0,
            extra: Vec::new(),
            frame_rate: 0,
            frame_rate_base: 0,
            audio_rate: 0,
            audio_channels: 0,
            audio_blockalign: 0,
            subs_forced: false,
            replay_gain: AudioReplayGain::default(),
        }
    }
}

/// Format compatibility check (`FormatIsCompatible`).
pub fn format_is_compatible(fmt1: &EsFormat, fmt2: &EsFormat) -> bool {
    if fmt1.original_fourcc != fmt2.original_fourcc {
        return false;
    }
    if fmt1.extra.is_empty() != fmt2.extra.is_empty() {
        return false;
    }
    if fmt1.codec == fmt2.codec && !fmt1.extra.is_empty() && fmt1.extra.len() == fmt2.extra.len() {
        // Matches upstream `!!memcmp(p_fmt1->p_extra, p_fmt2->p_extra, p_fmt1->i_extra)`.
        return fmt1.extra != fmt2.extra;
    }
    if fmt1.cat == EsCategory::Audio && (fmt1.audio_rate != fmt2.audio_rate || fmt1.audio_rate == 0)
    {
        return false;
    }
    fmt1.cat == fmt2.cat && fmt1.codec == fmt2.codec
}

/// Per-sample-description track configuration (`track_config_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrackConfig {
    pub timescale_override: u32,
    pub sample_size_override: u32,
    pub has_asf: bool,
    pub asf_stream_number: u8,
    pub asf_packet_size: u32,
    pub chans_reordering: [u8; AOUT_CHAN_MAX],
    pub chans_to_reorder: u8,
    pub ignore_implicit_pts: bool,
    pub block_flags: u32,
}

/// Edit list entry (`MP4_Box_data_elst_entry_t`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct ElstEntry {
    pub segment_duration: i64,
    pub media_time: i64,
    pub media_rate_integer: i16,
    pub media_rate_fraction: i16,
}

/// `stsc` entry (`MP4_Box_data_stsc_t`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct StscEntry {
    pub first_chunk: u32,
    pub samples_per_chunk: u32,
    pub sample_description_index: u32,
}

/// `stts` entry.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct SttsEntry {
    pub sample_count: u32,
    pub sample_delta: u32,
}

/// `ctts` entry.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct CttsEntry {
    pub sample_count: u32,
    pub sample_offset: i32,
}

/// `sbgp` entry (`MP4_Box_data_sbgp_entry_t`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct SbgpEntry {
    pub sample_count: u32,
    pub group_description_index: u32,
}

/// `sgpd` entry (`MP4_Box_data_sgpd_entry_t`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct SgpdEntry {
    pub roll_distance: i16,
}

/// `chpl` chapter entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChplEntry {
    pub name: String,
    pub start_msftime: u64,
}

/// `trun` sample entry.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct TrunSample {
    pub duration: u32,
    pub size: u32,
    pub composition_time_offset: u32,
}

/// `sidx` item.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct SidxItem {
    pub reference_type: u8,
    pub referenced_size: u32,
    pub subsegment_duration: u32,
}

/// `tfra` entry.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct TfraEntry {
    pub time: i64,
    pub moof_offset: u64,
}

/// Sound sample description (`MP4_Box_data_sample_soun_t`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct SounSampleData {
    pub qt_version: u16,
    pub compression_id: u16,
    pub channel_count: u16,
    pub sample_size: u16,
    pub sample_per_packet: u32,
    pub bytes_per_frame: u32,
    pub const_lpcm_frames_per_audio_packet: u32,
    pub const_bytes_per_audio_packet: u32,
    pub rate: u32,
}

/// `tfhd` box data.
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct TfhdData {
    pub flags: u32,
    pub track_id: u32,
    pub base_data_offset: u64,
    pub default_sample_duration: u32,
    pub default_sample_size: u32,
}

/// `trun` box data.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrunData {
    pub version: u8,
    pub flags: u32,
    pub data_offset: i32,
    pub samples: Vec<TrunSample>,
}

/// Parsed MP4 box payload variants.
#[derive(Debug, Clone, PartialEq)]
pub enum Mp4BoxData {
    None,
    Ftyp {
        major_brand: VlcFourcc,
        minor_version: u32,
        compatible_brands: Vec<VlcFourcc>,
    },
    Mvhd {
        timescale: u32,
        duration: u64,
    },
    Mehd {
        fragment_duration: u64,
    },
    Trex {
        track_id: u32,
        default_sample_duration: u32,
        default_sample_size: u32,
    },
    Tkhd {
        track_id: u32,
        flags: u32,
        width: i32,
        height: i32,
        rotation: f32,
        flip: i32,
        duration: u64,
    },
    Mdhd {
        timescale: u32,
        duration: u64,
        language: [u8; 3],
        mac_encoding: bool,
    },
    Hdlr {
        handler_type: VlcFourcc,
    },
    Elst {
        entries: Vec<ElstEntry>,
    },
    Stco {
        chunk_offsets: Vec<u64>,
    },
    Stsc {
        entries: Vec<StscEntry>,
    },
    Stsz {
        sample_size: u32,
        sample_count: u32,
        entry_sizes: Vec<u32>,
    },
    Stts {
        entries: Vec<SttsEntry>,
    },
    Ctts {
        entries: Vec<CttsEntry>,
    },
    Cslg {
        ct_to_dts_shift: i64,
    },
    Stss {
        sample_numbers: Vec<u32>,
    },
    Sbgp {
        grouping_type: u32,
        grouping_type_parameter: u32,
        entries: Vec<SbgpEntry>,
    },
    Sgpd {
        version: u8,
        grouping_type: u32,
        default_sample_description_index: u32,
        entries: Vec<SgpdEntry>,
    },
    Tref {
        track_ids: Vec<u32>,
    },
    Tsel {
        switch_group: u32,
    },
    Load {
        duration: u32,
    },
    Chpl {
        chapters: Vec<ChplEntry>,
    },
    Hmmt {
        chapter_starts_ms: Vec<u32>,
    },
    Rdrf {
        ref_type: VlcFourcc,
        ref_url: String,
    },
    Sdp {
        text: String,
    },
    Binary {
        blob: Vec<u8>,
    },
    SampleSoun {
        codec: VlcFourcc,
        soun: SounSampleData,
    },
    SampleVide {
        codec: VlcFourcc,
        width: u16,
        height: u16,
        extra: Vec<u8>,
    },
    SampleSpu {
        codec: VlcFourcc,
        extra: Vec<u8>,
        forced: bool,
    },
    Tfhd(TfhdData),
    Tfdt {
        base_media_decode_time: u64,
    },
    Tfxd {
        fragment_abs_time: u64,
    },
    Trun(TrunData),
    Mfhd {
        sequence_number: u32,
    },
    Sidx {
        timescale: u32,
        earliest_presentation_time: u64,
        first_offset: u64,
        items: Vec<SidxItem>,
    },
    Tfra {
        version: u8,
        track_id: u32,
        entries: Vec<TfraEntry>,
    },
    Asf {
        stream_number: u8,
        packet_size: u32,
    },
}

/// Tree node representing an ISO-BMFF box (`MP4_Box_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Mp4Box {
    pub box_type: VlcFourcc,
    pub uuid: [u8; 16],
    pub pos: u64,
    pub size: u64,
    pub handler: VlcFourcc,
    pub index: u32,
    pub data: Mp4BoxData,
    pub children: Vec<Mp4Box>,
}

impl Mp4Box {
    pub fn new(box_type: VlcFourcc) -> Self {
        Self {
            box_type,
            uuid: [0; 16],
            pos: 0,
            size: 0,
            handler: VlcFourcc::default(),
            index: 0,
            data: Mp4BoxData::None,
            children: Vec::new(),
        }
    }

    pub fn with_data(mut self, data: Mp4BoxData) -> Self {
        self.data = data;
        self
    }

    pub fn with_pos_size(mut self, pos: u64, size: u64) -> Self {
        self.pos = pos;
        self.size = size;
        self
    }

    pub fn add_child(&mut self, child: Mp4Box) {
        self.children.push(child);
    }

    /// Look up the first matching child along a `/`-separated path (supporting `[idx]`).
    pub fn get(&self, path: &str) -> Option<&Mp4Box> {
        let trimmed = path.trim_start_matches('/');
        if trimmed.is_empty() {
            return Some(self);
        }
        let mut current = self;
        for seg in trimmed.split('/') {
            let (name, idx) = parse_path_segment(seg);
            let mut matched = 0usize;
            let mut found = None;
            for child in &current.children {
                let name_matches = name.is_empty() || child.box_type.to_bytes() == name.as_bytes();
                if name_matches {
                    if matched == idx {
                        found = Some(child);
                        break;
                    }
                    matched += 1;
                }
            }
            current = found?;
        }
        Some(current)
    }

    /// Return all direct children matching `box_type`.
    pub fn children_of_type(&self, box_type: VlcFourcc) -> Vec<&Mp4Box> {
        self.children
            .iter()
            .filter(|c| c.box_type == box_type)
            .collect()
    }

    /// Count children matching a path.
    pub fn count(&self, path: &str) -> usize {
        let trimmed = path.trim_start_matches('/');
        let parts: Vec<&str> = trimmed.split('/').collect();
        if parts.is_empty() {
            return 0;
        }
        let (parent_parts, last) = parts.split_at(parts.len() - 1);
        let parent = if parent_parts.is_empty() {
            Some(self)
        } else {
            self.get(&parent_parts.join("/"))
        };
        let Some(p) = parent else {
            return 0;
        };
        let (name, _) = parse_path_segment(last[0]);
        p.children
            .iter()
            .filter(|c| name.is_empty() || c.box_type.to_bytes() == name.as_bytes())
            .count()
    }
}

fn parse_path_segment(seg: &str) -> (&str, usize) {
    if let Some(open) = seg.find('[') {
        if let Some(close) = seg[open + 1..].find(']') {
            let name = &seg[..open];
            let idx = seg[open + 1..open + 1 + close].parse::<usize>().unwrap_or(0);
            return (name, idx);
        }
    }
    (seg, 0)
}

/// Chunk metadata (`mp4_chunk_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4Chunk {
    pub offset: u64,
    pub sample_description_index: u32,
    pub sample_count: u32,
    pub sample_first: u32,
    pub virtual_run_number: u32,
    pub first_dts: u64,
    pub duration: u64,
    pub sample_count_dts: Vec<u32>,
    pub sample_delta_dts: Vec<u32>,
    pub sample_count_pts: Vec<u32>,
    pub sample_offset_pts: Vec<u32>,
}

/// Fragment run metadata (`mp4_run_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4Run {
    pub offset: u64,
    pub first_dts: STime,
    pub trun: TrunData,
}

/// Fragmented track runtime context.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrackFragContext {
    pub resync_time_offset: bool,
    pub default_sample_size: u32,
    pub default_sample_duration: u32,
    pub runs: Vec<Mp4Run>,
    pub current_run: usize,
    pub trun_sample: u64,
    pub trun_sample_pos: u64,
    pub temp_status: Option<DemuxStatus>,
}

/// Track state (`mp4_track_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Mp4Track {
    pub track_id: u32,
    pub ok: bool,
    pub enable: bool,
    pub selected: bool,
    pub use_flags: u32,
    pub switch_group: u32,
    pub mac_encoding: bool,
    pub ignore_implicit_pts: bool,
    pub fmt: EsFormat,
    pub block_flags: u32,
    pub next_block_flags: u32,
    pub chans_reordering: [u8; AOUT_CHAN_MAX],
    pub chans_to_reorder: u8,
    pub es_id: Option<u32>,

    pub width: i32,
    pub height: i32,
    pub rotation: f32,
    pub flip: i32,

    pub timescale: u32,

    pub elst_idx: usize,
    pub elst_time: i64,
    pub elst: Vec<ElstEntry>,

    pub start_delta: u32,
    pub next_delta: u32,
    pub start_dts: STime,
    pub next_dts: STime,
    pub cts_shift: i64,
    pub pts_offset: VlcTick,
    pub decoder_delay: STime,

    pub sample: u32,
    pub chunk_idx: usize,
    pub sample_count: u32,
    pub chunks: Vec<Mp4Chunk>,

    pub sample_size: u32,
    pub sample_sizes: Vec<u32>,

    pub track_box: Option<Mp4Box>,
    pub stbl_box: Option<Mp4Box>,
    pub stsd_box: Option<Mp4Box>,
    pub current_sample_box: Option<Mp4Box>,
    pub soun_sample: Option<SounSampleData>,

    pub time: STime,
    pub context: TrackFragContext,

    pub has_asf: bool,
    pub asf_stream_number: u8,
    pub asf_packet_size: u32,
    pub dts_backup: VlcTick,
    pub pts_backup: VlcTick,
}

impl Default for Mp4Track {
    fn default() -> Self {
        Self {
            track_id: 0,
            ok: false,
            enable: false,
            selected: false,
            use_flags: USEAS_NONE,
            switch_group: 0,
            mac_encoding: false,
            ignore_implicit_pts: false,
            fmt: EsFormat::default(),
            block_flags: 0,
            next_block_flags: 0,
            chans_reordering: [0; AOUT_CHAN_MAX],
            chans_to_reorder: 0,
            es_id: None,
            width: 0,
            height: 0,
            rotation: 0.0,
            flip: 0,
            timescale: 1,
            elst_idx: 0,
            elst_time: 0,
            elst: Vec::new(),
            start_delta: UNKNOWN_DELTA,
            next_delta: UNKNOWN_DELTA,
            start_dts: 0,
            next_dts: 0,
            cts_shift: 0,
            pts_offset: 0,
            decoder_delay: 0,
            sample: 0,
            chunk_idx: 0,
            sample_count: 0,
            chunks: Vec::new(),
            sample_size: 0,
            sample_sizes: Vec::new(),
            track_box: None,
            stbl_box: None,
            stsd_box: None,
            current_sample_box: None,
            soun_sample: None,
            time: 0,
            context: TrackFragContext::default(),
            has_asf: false,
            asf_stream_number: 0,
            asf_packet_size: 0,
            dts_backup: VLC_TICK_INVALID,
            pts_backup: VLC_TICK_INVALID,
        }
    }
}

/// RTP reception hint sample constructor (`mp4_rtpsampleconstructor_t`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct Mp4RtpSampleConstructor {
    pub ctor_type: u8,
    pub track_ref_index: i8,
    pub length: u16,
    pub sample_number: u32,
    pub sample_offset: u32,
    pub bytes_per_block: u16,
    pub samples_per_block: u16,
}

/// Fragment index table (`mp4_fragments_index_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mp4FragmentsIndex {
    pub tracks: usize,
    pub count: usize,
    pub times: Vec<STime>,
    pub positions: Vec<u64>,
    pub last_time: STime,
}

impl Mp4FragmentsIndex {
    pub fn new(tracks: usize, count: usize) -> Self {
        Self {
            tracks,
            count,
            times: vec![0; tracks.saturating_mul(count)],
            positions: vec![0; count],
            last_time: 0,
        }
    }

    pub fn get_tracks_duration(&self) -> STime {
        self.last_time
    }

    pub fn get_track_start_time(&self, track_index: usize, moof_pos: u64) -> STime {
        for (i, &pos) in self.positions.iter().enumerate() {
            if pos == moof_pos {
                return self.times[i * self.tracks + track_index];
            }
        }
        0
    }

    pub fn lookup(&self, basetime: &mut STime, pos: &mut u64, track_index: usize) -> bool {
        if self.count == 0 || track_index >= self.tracks {
            return false;
        }
        let target = *basetime;
        let mut best_idx = 0usize;
        for i in 0..self.count {
            let t = self.times[i * self.tracks + track_index];
            if t <= target {
                best_idx = i;
            } else {
                break;
            }
        }
        *basetime = self.times[best_idx * self.tracks + track_index];
        *pos = self.positions[best_idx];
        true
    }
}

/// Fragment demuxing context.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FragContext {
    pub current_box_type: Option<VlcFourcc>,
    pub fragment_atom: Option<Mp4Box>,
    pub post_mdat_offset: u64,
    pub last_seq_number: u32,
}

/// QuickTime / iTunes metadata extras.
#[derive(Debug, Clone, PartialEq)]
pub struct QtMeta {
    pub delay_samples: u32,
    pub replay_gain_norm: f32,
    pub replay_gain_peak: f32,
    pub target_bitrate: u32,
}

impl Default for QtMeta {
    fn default() -> Self {
        Self {
            delay_samples: 0,
            replay_gain_norm: f32::NAN,
            replay_gain_peak: f32::NAN,
            target_bitrate: 0,
        }
    }
}

/// Stream abstraction replacing VLC `stream_t` for pure-Rust I/O.
pub trait Mp4Stream {
    fn tell(&self) -> u64;
    fn size(&self) -> Option<u64>;
    fn can_seek(&self) -> bool;
    fn can_fast_seek(&self) -> bool;
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
    fn peek(&self, len: usize) -> VlcResult<&[u8]>;
    fn read(&mut self, len: usize) -> VlcResult<Vec<u8>>;
}

/// In-memory seekable `Mp4Stream` implementation.
#[derive(Debug, Clone)]
pub struct MemoryMp4Stream {
    data: Vec<u8>,
    pos: usize,
    seekable: bool,
    fast_seekable: bool,
}

impl MemoryMp4Stream {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            seekable: true,
            fast_seekable: true,
        }
    }

    pub fn set_seekable(&mut self, seekable: bool, fast_seekable: bool) {
        self.seekable = seekable;
        self.fast_seekable = fast_seekable;
    }
}

impl Mp4Stream for MemoryMp4Stream {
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

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable && pos < self.pos as u64 {
            return Err(VlcError::Io("stream is not seekable backwards".to_string()));
        }
        let target = usize::try_from(pos).map_err(|_| VlcError::InvalidArg("seek overflow".into()))?;
        if target > self.data.len() {
            return Err(VlcError::Eof);
        }
        self.pos = target;
        Ok(())
    }

    fn peek(&self, len: usize) -> VlcResult<&[u8]> {
        let avail = self.data.len().saturating_sub(self.pos);
        let take = min(avail, len);
        Ok(&self.data[self.pos..self.pos + take])
    }

    fn read(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let avail = self.data.len().saturating_sub(self.pos);
        let take = min(avail, len);
        let out = self.data[self.pos..self.pos + take].to_vec();
        self.pos += take;
        Ok(out)
    }
}

/// Elementary-stream sink replacing VLC `es_out_t`.
pub trait EsOutput {
    fn add_es(&mut self, fmt: &EsFormat) -> Option<u32>;
    fn del_es(&mut self, es_id: u32);
    fn set_es_default(&mut self, es_id: u32);
    fn set_es_state(&mut self, es_id: u32, selected: bool);
    fn get_es_state(&self, es_id: u32) -> bool;
    fn set_pcr(&mut self, pcr: VlcTick);
    fn set_next_display_time(&mut self, time: VlcTick);
    fn send(&mut self, es_id: u32, frame: VlcFrame);
}

/// Recording `EsOutput` implementation for deterministic demuxing and tests.
#[derive(Debug, Default, Clone)]
pub struct RecordingEsOutput {
    pub next_id: u32,
    pub selected: std::collections::HashMap<u32, bool>,
    pub formats: std::collections::HashMap<u32, EsFormat>,
    pub pcrs: Vec<VlcTick>,
    pub sent: Vec<(u32, VlcFrame)>,
    pub next_display_time: Option<VlcTick>,
}

impl EsOutput for RecordingEsOutput {
    fn add_es(&mut self, fmt: &EsFormat) -> Option<u32> {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        self.selected.insert(id, true);
        self.formats.insert(id, fmt.clone());
        Some(id)
    }

    fn del_es(&mut self, es_id: u32) {
        self.selected.remove(&es_id);
        self.formats.remove(&es_id);
    }

    fn set_es_default(&mut self, es_id: u32) {
        self.selected.insert(es_id, true);
    }

    fn set_es_state(&mut self, es_id: u32, selected: bool) {
        self.selected.insert(es_id, selected);
    }

    fn get_es_state(&self, es_id: u32) -> bool {
        *self.selected.get(&es_id).unwrap_or(&false)
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn set_next_display_time(&mut self, time: VlcTick) {
        self.next_display_time = Some(time);
    }

    fn send(&mut self, es_id: u32, frame: VlcFrame) {
        self.sent.push((es_id, frame));
    }
}

/* ============================================================================
 * Timescale & Rational Helpers
 * ============================================================================ */

/// Rescales `value` from `timescale` to `newscale` (`MP4_rescale`).
pub fn mp4_rescale(value: i64, timescale: u32, newscale: u32) -> i64 {
    if timescale == newscale {
        return value;
    }
    if timescale == 0 {
        return 0;
    }
    let scaled = (value as i128) * (newscale as i128) / (timescale as i128);
    scaled.clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

/// Rescales a track/movie time value into `CLOCK_FREQ` (`MP4_rescale_mtime`).
pub fn mp4_rescale_mtime(value: i64, timescale: u32) -> VlcTick {
    mp4_rescale(value, timescale, CLOCK_FREQ as u32)
}

/// Rescales a `CLOCK_FREQ` tick into `timescale` (`MP4_rescale_qtime`).
pub fn mp4_rescale_qtime(value: VlcTick, timescale: u32) -> i64 {
    mp4_rescale(value, CLOCK_FREQ as u32, timescale)
}

/// Reduces a fraction `num / den` so neither exceeds `max_val` (`vlc_ureduce`).
pub fn vlc_ureduce(num: u64, den: u64, max_val: u64) -> (u32, u32) {
    if den == 0 {
        return (if num > 0 { 1 } else { 0 }, 0);
    }
    if num == 0 {
        return (0, 1);
    }
    let g = gcd_u64(num, den);
    let mut a = num / g;
    let mut b = den / g;
    if max_val > 0 && (a > max_val || b > max_val) {
        let mut p0 = 0u64;
        let mut p1 = 1u64;
        let mut q0 = 1u64;
        let mut q1 = 0u64;
        let mut n = a;
        let mut d = b;
        while d != 0 {
            let k = n / d;
            let p2 = k.saturating_mul(p1).saturating_add(p0);
            let q2 = k.saturating_mul(q1).saturating_add(q0);
            if p2 > max_val || q2 > max_val {
                break;
            }
            p0 = p1;
            p1 = p2;
            q0 = q1;
            q1 = q2;
            let rem = n % d;
            n = d;
            d = rem;
        }
        a = p1;
        b = q1;
    }
    (min(a, u32::MAX as u64) as u32, min(b, u32::MAX as u64) as u32)
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

/// Returns bits per sample for uncompressed PCM / law codecs (`aout_BitsPerSample`).
pub fn aout_bits_per_sample(codec: VlcFourcc) -> u32 {
    if codec == VLC_CODEC_U8 || codec == VLC_CODEC_S8 || codec == VLC_CODEC_ALAW || codec == VLC_CODEC_ULAW {
        8
    } else if codec == VLC_CODEC_S16L || codec == VLC_CODEC_S16B {
        16
    } else if codec == VLC_CODEC_S24L || codec == VLC_CODEC_S24B {
        24
    } else if codec == VLC_CODEC_S32L || codec == VLC_CODEC_S32B || codec == VLC_CODEC_F32L || codec == VLC_CODEC_F32B {
        32
    } else if codec == VLC_CODEC_F64L || codec == VLC_CODEC_F64B {
        64
    } else {
        0
    }
}

/// Maps `tref` sub-box type to `USEAS_*` flag (`MP4_reftypeToFlag`).
pub fn mp4_reftype_to_flag(reftype: VlcFourcc) -> u32 {
    if reftype == ATOM_CHAP {
        USEAS_CHAPTERS
    } else if reftype == ATOM_TMCD {
        USEAS_TIMECODE
    } else {
        USEAS_NONE
    }
}

/// Returns `true` if the track is metadata-only (chapters or timecode) (`MP4_isMetadata`).
pub fn mp4_is_metadata(tk: &Mp4Track) -> bool {
    (tk.use_flags & (USEAS_CHAPTERS | USEAS_TIMECODE)) != 0
}

/* ============================================================================
 * Header Probing (`Open` probe check)
 * ============================================================================ */

/// Probes the first 12 bytes of a stream to determine whether it is an MP4/MOV stream.
pub fn mp4_probe_header(peek: &[u8]) -> bool {
    if peek.len() < 12 {
        return false;
    }
    let box_type = VlcFourcc::from_bytes([peek[4], peek[5], peek[6], peek[7]]);
    if box_type == ATOM_MOOV
        || box_type == ATOM_FOOV
        || box_type == ATOM_MOOF
        || box_type == ATOM_MDAT
        || box_type == ATOM_UDTA
        || box_type == ATOM_FREE
        || box_type == ATOM_SKIP
        || box_type == ATOM_WIDE
        || box_type == ATOM_UUID
        || box_type == ATOM_PNOT
    {
        return true;
    }
    if box_type == ATOM_FTYP {
        let brand = VlcFourcc::from_bytes([peek[8], peek[9], peek[10], peek[11]]);
        return brand != BRAND_HEIC
            && brand != BRAND_HEIX
            && brand != BRAND_MIF1
            && brand != BRAND_JPEG
            && brand != BRAND_AVCI
            && brand != BRAND_AVIF
            && brand != BRAND_F4V;
    }
    false
}

/* ============================================================================
 * Closed Caption / RTP Hint / Block Payload Conversions
 * ============================================================================ */

const fn cc_pkt_byte0(field: u8) -> u8 {
    0xFC | (field & 0x03)
}

/// Unpacks FinalCut ST334-2 `ccdp` payload (`MP4_CDP_Convert`).
pub fn mp4_cdp_convert(mut block: VlcFrame) -> VlcFrame {
    if block.data.len() < 8 + 7 {
        return block;
    }
    if &block.data[4..8] != b"ccdp" {
        return block;
    }
    let ccdp_size =
        u32::from_be_bytes([block.data[0], block.data[1], block.data[2], block.data[3]]) as usize;
    if ccdp_size > block.data.len() || ccdp_size < 8 {
        return block;
    }
    let payload = &block.data[8..ccdp_size];
    if payload.len() >= 9 && payload[0] == 0x96 && payload[1] == 0x69 {
        let mut idx = 7;
        while idx < payload.len() {
            let section_id = payload[idx];
            idx += 1;
            if section_id == 0x72 && idx < payload.len() {
                let cc_count = (payload[idx] & 0x1F) as usize;
                idx += 1;
                let byte_len = cc_count * 3;
                if idx + byte_len <= payload.len() {
                    block.data = payload[idx..idx + byte_len].to_vec();
                    return block;
                }
                break;
            } else if section_id == 0x71 && idx + 4 <= payload.len() {
                idx += 4;
            } else {
                break;
            }
        }
    }
    block.data = payload.to_vec();
    block
}

/// Converts QuickTime/MP4 `cdat`/`cdt2` or `ccdp` EIA-608/708 packet (`MP4_EIA608_Convert`).
pub fn mp4_eia608_convert(block: VlcFrame) -> Option<VlcFrame> {
    if block.data.len() < 8 {
        return None;
    }
    if &block.data[4..8] == b"ccdp" {
        return Some(mp4_cdp_convert(block));
    }

    let atom_size =
        u32::from_be_bytes([block.data[0], block.data[1], block.data[2], block.data[3]]) as usize;
    if atom_size < 8 || atom_size > block.data.len() || &block.data[4..8] != b"cdat" {
        return None;
    }

    let cdat = &block.data[8..atom_size];
    let cdat_size = (atom_size - 8) & !1;
    let rest = &block.data[atom_size..];

    let mut cdt2: &[u8] = &[];
    let mut cdt2_size = 0usize;
    if rest.len() >= 8 {
        let size2 = u32::from_be_bytes([rest[0], rest[1], rest[2], rest[3]]) as usize;
        if size2 > 8 && size2 <= rest.len() && &rest[4..8] == b"cdt2" {
            cdt2 = &rest[8..size2];
            cdt2_size = (size2 - 8) & !1;
        }
    }

    let mut out = Vec::with_capacity(((cdat_size + cdt2_size) / 2) * 3);
    for pair in cdat[..cdat_size].chunks_exact(2) {
        out.push(cc_pkt_byte0(0));
        out.push(pair[0]);
        out.push(pair[1]);
    }
    for pair in cdt2[..cdt2_size].chunks_exact(2) {
        out.push(cc_pkt_byte0(1));
        out.push(pair[0]);
        out.push(pair[1]);
    }

    let mut new_block = VlcFrame::new(out);
    new_block.pts = block.dts;
    new_block.dts = block.dts;
    new_block.length = block.length;
    new_block.flags = BLOCK_FLAG_TYPE_P;
    Some(new_block)
}

/// Converts an RTP reception hint track sample to an Annex-B H.264 frame (`MP4_RTPHintToFrame`).
pub fn mp4_rtp_hint_to_frame(block: VlcFrame, packet_count: u32) -> Option<VlcFrame> {
    if block.data.len() < SAMPLEHEADERSIZE + RTPPACKETSIZE + CONSTRUCTORSIZE {
        return None;
    }

    let mut offset = SAMPLEHEADERSIZE;
    let mut out = Vec::new();

    for _ in 0..packet_count {
        if offset + RTPPACKETSIZE + CONSTRUCTORSIZE > block.data.len() {
            return None;
        }
        offset += RTPPACKETSIZE;
        let s = &block.data[offset..offset + CONSTRUCTORSIZE];
        let ctor = Mp4RtpSampleConstructor {
            ctor_type: s[0],
            track_ref_index: s[1] as i8,
            length: u16::from_be_bytes([s[2], s[3]]),
            sample_number: u32::from_be_bytes([s[4], s[5], s[6], s[7]]),
            sample_offset: u32::from_be_bytes([s[8], s[9], s[10], s[11]]),
            bytes_per_block: u16::from_be_bytes([s[12], s[13]]),
            samples_per_block: u16::from_be_bytes([s[14], s[15]]),
        };
        offset += CONSTRUCTORSIZE;

        if ctor.length == 0 {
            continue;
        }
        if ctor.ctor_type != 2
            || ctor.track_ref_index != -1
            || ctor.samples_per_block != 1
            || ctor.bytes_per_block != 1
        {
            return None;
        }

        let start = ctor.sample_offset as usize;
        let end = start.checked_add(ctor.length as usize)?;
        if end > block.data.len() {
            return None;
        }

        let src = &block.data[start..end];
        let nal_type = src[0] & 0x1F;
        if src.len() < 4 || src[..4] != [0, 0, 0, 1] {
            if nal_type == 7 || nal_type == 8 {
                out.push(0);
            }
            out.extend_from_slice(&[0, 0, 1]);
        }
        out.extend_from_slice(src);
    }

    if out.is_empty() {
        return None;
    }

    let mut new_block = VlcFrame::new(out);
    new_block.pts = block.pts;
    new_block.dts = block.dts;
    new_block.length = block.length;
    new_block.flags = block.flags;
    Some(new_block)
}

/// Converts an RTP reception hint track sample (`MP4_RTPHint_Convert`).
pub fn mp4_rtp_hint_convert(mut block: VlcFrame, codec: VlcFourcc) -> Option<VlcFrame> {
    if block.data.len() < 2 {
        return None;
    }
    let packets = u16::from_be_bytes([block.data[0], block.data[1]]) as usize;
    if packets <= 1 || codec != VLC_CODEC_H264 {
        let skip = SAMPLEHEADERSIZE + packets * (RTPPACKETSIZE + CONSTRUCTORSIZE);
        if packets == 1 && skip < block.data.len() {
            block.data.drain(..skip);
            Some(block)
        } else {
            None
        }
    } else {
        mp4_rtp_hint_to_frame(block, packets as u32)
    }
}

/// Converts encapsulated track sample payloads (`MP4_Block_Convert`).
pub fn mp4_block_convert(track: &Mp4Track, mut block: VlcFrame) -> Option<VlcFrame> {
    if track.fmt.cat == EsCategory::Spu {
        let c = track.fmt.codec;
        if c == VLC_CODEC_WEBVTT
            || c == VLC_CODEC_TTML
            || c == VLC_CODEC_QTXT
            || c == VLC_CODEC_TX3G
            || c == VLC_CODEC_SPU
            || c == VLC_CODEC_SUBT
        {
            return Some(block);
        } else if c == VLC_CODEC_CEA608 || c == VLC_CODEC_CEA708 {
            return mp4_eia608_convert(block);
        } else {
            block.data.clear();
            return Some(block);
        }
    } else if track.fmt.original_fourcc == ATOM_RRTP {
        return mp4_rtp_hint_convert(block, track.fmt.codec);
    } else if track.fmt.codec == VLC_CODEC_APV {
        if block.data.len() < 4 {
            return None;
        }
        block.data.drain(..4);
    }
    Some(block)
}

/* ============================================================================
 * Sample Groups & Chunk Timing Helpers
 * ============================================================================ */

/// Looks up sample-to-group info (`MP4_SampleToGroupInfo`).
pub fn mp4_sample_to_group_info<'a>(
    node: &'a Mp4Box,
    sample: u32,
    grouping_type: u32,
    grouping_type_parameter: u32,
    match_mode: SampleGroupMatch,
) -> Option<(u32, SbgpEntry, Option<&'a SgpdEntry>)> {
    let mut target_sbgp = None;
    for child in &node.children {
        if child.box_type == ATOM_SBGP {
            if let Mp4BoxData::Sbgp {
                grouping_type: gt,
                grouping_type_parameter: gtp,
                entries,
            } = &child.data
            {
                if *gt == grouping_type
                    && (grouping_type_parameter == 0 || *gtp == grouping_type_parameter)
                {
                    target_sbgp = Some(entries);
                    break;
                }
            }
        }
    }
    let entries = target_sbgp?;

    let mut sample_entry: Option<SbgpEntry> = None;
    let mut group_start_sample = 0u32;
    let mut entry_start_sample = 0u32;

    for &entry in entries {
        let next_start = entry_start_sample.saturating_add(entry.sample_count);
        if sample >= next_start {
            if match_mode == SampleGroupMatch::LastValid && entry.group_description_index != 0 {
                sample_entry = Some(entry);
                group_start_sample = entry_start_sample;
            }
            entry_start_sample = next_start;
            continue;
        }
        if entry.group_description_index != 0 {
            sample_entry = Some(entry);
            group_start_sample = entry_start_sample;
        }
        break;
    }

    let entry = sample_entry?;
    let sgpd = node.children.iter().find_map(|c| {
        if c.box_type == ATOM_SGPD {
            if let Mp4BoxData::Sgpd {
                grouping_type: gt,
                entries: sgpd_entries,
                ..
            } = &c.data
            {
                if *gt == grouping_type {
                    return Some(sgpd_entries);
                }
            }
        }
        None
    });

    let desc = sgpd.and_then(|list| {
        if entry.group_description_index > 0
            && (entry.group_description_index as usize) <= list.len()
        {
            Some(&list[entry.group_description_index as usize - 1])
        } else {
            None
        }
    });

    Some((group_start_sample, entry, desc))
}

/// Maps track sample time into the movie timeline using active edit list (`MP4_MapTrackTimeIntoTimeline`).
pub fn mp4_map_track_time_into_timeline(
    track: &Mp4Track,
    movie_timescale: u32,
    mut time: STime,
) -> STime {
    if track.elst.is_empty() {
        return time;
    }
    let edit = &track.elst[track.elst_idx];
    if edit.media_time > 0 && track.start_dts >= edit.media_time {
        time -= edit.media_time;
    }
    let media_elst_start = mp4_rescale(track.elst_time, movie_timescale, track.timescale);
    time + media_elst_start
}

/// Maps media timeline time back to track sample time (`MP4_MapMediaTimelineToTrackTime`).
pub fn mp4_map_media_timeline_to_track_time(
    track: &Mp4Track,
    movie_timescale: u32,
    mut time: STime,
) -> STime {
    if track.elst.is_empty() {
        return time;
    }
    let media_elst_start = mp4_rescale(track.elst_time, movie_timescale, track.timescale);
    time -= media_elst_start;
    let edit = &track.elst[track.elst_idx];
    if edit.media_time > 0 {
        time += edit.media_time;
    }
    time
}

/// Computes the DTS of sample `sample_in_chunk` inside `chunk` (`MP4_ChunkGetSampleDTS`).
pub fn mp4_chunk_get_sample_dts(chunk: &Mp4Chunk, mut sample: u32) -> STime {
    let mut sdts = chunk.first_dts as STime;
    let mut index = 0usize;
    while sample > 0 && index < chunk.sample_count_dts.len() {
        let count = chunk.sample_count_dts[index];
        let delta = chunk.sample_delta_dts[index] as STime;
        if sample > count {
            sdts += (count as STime) * delta;
            sample -= count;
            index += 1;
        } else {
            sdts += (sample as STime) * delta;
            break;
        }
    }
    sdts
}

/// Looks up CTS-DTS delta for `sample_in_chunk` (`MP4_ChunkGetSampleCTSDelta`).
pub fn mp4_chunk_get_sample_cts_delta(chunk: &Mp4Chunk, mut sample: u32) -> Option<STime> {
    for (&count, &offset) in chunk
        .sample_count_pts
        .iter()
        .zip(chunk.sample_offset_pts.iter())
    {
        if sample < count {
            return Some(offset as STime);
        }
        sample -= count;
    }
    None
}

/// Computes total duration of `nb_samples` starting at `start_sample` in `chunk` (`MP4_GetChunkSamplesDuration`).
pub fn mp4_get_chunk_samples_duration(
    chunk: &Mp4Chunk,
    start_sample: u32,
    mut nb_samples: u32,
) -> STime {
    let mut duration: STime = 0;
    let mut index = 0usize;
    let mut remain = 0u32;
    let mut i = chunk.sample_first;
    while i < start_sample && index < chunk.sample_count_dts.len() {
        let count = chunk.sample_count_dts[index];
        if start_sample - i >= count {
            i += count;
            index += 1;
        } else {
            remain = start_sample - i;
            break;
        }
    }

    while nb_samples > 0 && index < chunk.sample_count_dts.len() {
        let avail = chunk.sample_count_dts[index].saturating_sub(remain);
        let delta = chunk.sample_delta_dts[index] as STime;
        if nb_samples >= avail {
            duration += (avail as STime) * delta;
            nb_samples -= avail;
            index += 1;
            remain = 0;
        } else {
            duration += (nb_samples as STime) * delta;
            break;
        }
    }
    duration
}

/// Computes scaled duration of `nb_samples` at the current position of `track` (`MP4_GetSamplesDuration`).
pub fn mp4_get_samples_duration(track: &Mp4Track, nb_samples: u32) -> VlcTick {
    let Some(chunk) = track.chunks.get(track.chunk_idx) else {
        return 0;
    };
    let d = mp4_get_chunk_samples_duration(chunk, track.sample, nb_samples);
    mp4_rescale_mtime(d, track.timescale)
}

/// Computes current `(nz_dts, nz_pts)` for `track` (`MP4_TrackGetDTSPTS`).
pub fn mp4_track_get_dts_pts(track: &Mp4Track, movie_timescale: u32) -> (VlcTick, VlcTick) {
    let sdts = mp4_map_track_time_into_timeline(track, movie_timescale, track.next_dts);
    let mut dts = mp4_rescale_mtime(sdts, track.timescale);
    let mut pts = if track.next_delta != UNKNOWN_DELTA {
        dts + mp4_rescale_mtime(track.next_delta as i64, track.timescale)
    } else if track.ignore_implicit_pts {
        INVALID_PTS
    } else {
        dts
    };

    if track.pts_offset != 0 {
        if pts != INVALID_PTS {
            pts += track.pts_offset;
        }
        dts += track.pts_offset;
    }

    (dts, pts)
}

/* ============================================================================
 * Chunk & Sample Table Indexing (`TrackCreateChunksIndex` / `TrackCreateSamplesIndex`)
 * ============================================================================ */

/// Counts how many `stts`/`ctts` entries are needed for a chunk (`xTTS_CountEntries`).
pub fn xtts_count_entries(
    index: usize,
    mut index_samples_left: u32,
    mut sample_count: u32,
    index_sample_counts: &[u32],
) -> VlcResult<usize> {
    let mut entries = 0usize;
    while sample_count > 0 {
        let offset = index
            .checked_add(entries)
            .ok_or_else(|| VlcError::Generic("entry index overflow".into()))?;
        if offset >= index_sample_counts.len() {
            return Err(VlcError::InvalidArg("invalid index counting total samples".into()));
        }
        if index_samples_left > 0 {
            if index_samples_left > sample_count {
                entries += 1;
                break;
            } else {
                sample_count -= index_samples_left;
                index_samples_left = 0;
                entries += 1;
            }
        } else {
            sample_count -= min(sample_count, index_sample_counts[offset]);
            entries += 1;
        }
    }
    Ok(entries)
}

/// Builds `track.chunks` from `stco`/`co64` and `stsc` (`TrackCreateChunksIndex`).
pub fn track_create_chunks_index(track: &mut Mp4Track) -> VlcResult<()> {
    let stbl = track
        .stbl_box
        .as_ref()
        .ok_or_else(|| VlcError::NotFound("missing stbl".into()))?;
    let co64 = stbl
        .get("stco")
        .or_else(|| stbl.get("co64"))
        .ok_or_else(|| VlcError::NotFound("missing stco/co64".into()))?;
    let stsc = stbl
        .get("stsc")
        .ok_or_else(|| VlcError::NotFound("missing stsc".into()))?;

    let offsets = match &co64.data {
        Mp4BoxData::Stco { chunk_offsets } => chunk_offsets,
        _ => return Err(VlcError::Generic("invalid stco/co64 box".into())),
    };
    let stsc_entries = match &stsc.data {
        Mp4BoxData::Stsc { entries } => entries,
        _ => return Err(VlcError::Generic("invalid stsc box".into())),
    };

    track.chunks = offsets
        .iter()
        .map(|&offset| Mp4Chunk {
            offset,
            ..Mp4Chunk::default()
        })
        .collect();

    let mut last = track.chunks.len();
    for entry in stsc_entries.iter().rev() {
        if entry.first_chunk == 0 {
            return Err(VlcError::Generic("corrupted stsc first_chunk == 0".into()));
        }
        let start = (entry.first_chunk - 1) as usize;
        if start >= track.chunks.len() && start < last {
            return Err(VlcError::Generic("corrupted chunk table".into()));
        }
        for i_chunk in start..last {
            if i_chunk >= track.chunks.len() {
                return Err(VlcError::Generic("corrupted chunk table".into()));
            }
            track.chunks[i_chunk].sample_description_index = entry.sample_description_index;
            track.chunks[i_chunk].sample_count = entry.samples_per_chunk;
        }
        last = min(last, start);
    }

    track.sample_count = 0;
    if !track.chunks.is_empty() {
        track.chunks[0].sample_first = 0;
        track.sample_count = track.chunks[0].sample_count;
        for i in 1..track.chunks.len() {
            let prev_first = track.chunks[i - 1].sample_first;
            let prev_count = track.chunks[i - 1].sample_count;
            let cur_count = track.chunks[i].sample_count;
            if u32::MAX - cur_count < track.sample_count {
                return Err(VlcError::Generic("overflow in chunks total samples count".into()));
            }
            track.sample_count += cur_count;
            track.chunks[i].sample_first = prev_first + prev_count;
        }
    }

    Ok(())
}

/// Populates per-chunk DTS/CTS tables and sample sizes (`TrackCreateSamplesIndex`).
pub fn track_create_samples_index(track: &mut Mp4Track) -> VlcResult<()> {
    let stbl = track
        .stbl_box
        .as_ref()
        .ok_or_else(|| VlcError::NotFound("missing stbl".into()))?
        .clone();

    let stsz_box = stbl
        .get("stsz")
        .or_else(|| stbl.get("stz2"))
        .ok_or_else(|| VlcError::NotFound("cannot find stsz or stz2".into()))?;
    let (stsz_sample_size, stsz_sample_count, stsz_entry_sizes) = match &stsz_box.data {
        Mp4BoxData::Stsz {
            sample_size,
            sample_count,
            entry_sizes,
        } => (*sample_size, *sample_count, entry_sizes),
        _ => return Err(VlcError::Generic("invalid stsz box".into())),
    };

    if track.sample_count != stsz_sample_count {
        track.sample_count = min(track.sample_count, stsz_sample_count);
    }

    if stsz_sample_size > 0 {
        track.sample_size = stsz_sample_size;
        track.sample_sizes.clear();
    } else {
        track.sample_size = 0;
        let count = min(track.sample_count as usize, stsz_entry_sizes.len());
        track.sample_sizes = stsz_entry_sizes[..count].to_vec();
        track.sample_count = count as u32;
    }

    if !track.chunks.is_empty() && track.sample_size == 0 {
        let last_chunk = &track.chunks[track.chunks.len() - 1];
        if (last_chunk.sample_count as u64) + (track.chunks.len() as u64) - 1
            > stsz_sample_count as u64
        {
            return Err(VlcError::Generic("invalid samples table: stsz table too small".into()));
        }
    }

    // STTS -> per-chunk DTS
    let stts_box = stbl
        .get("stts")
        .ok_or_else(|| VlcError::NotFound("cannot find stts box".into()))?;
    let stts_entries = match &stts_box.data {
        Mp4BoxData::Stts { entries } => entries,
        _ => return Err(VlcError::Generic("invalid stts box".into())),
    };
    let stts_counts: Vec<u32> = stts_entries.iter().map(|e| e.sample_count).collect();

    let mut next_dts: i64 = 0;
    let mut index = 0usize;
    let mut index_samples_left = 0u32;

    for ck in &mut track.chunks {
        ck.first_dts = next_dts as u64;
        let needed = match xtts_count_entries(index, index_samples_left, ck.sample_count, &stts_counts) {
            Ok(n) => n,
            Err(VlcError::InvalidArg(_)) => 0,
            Err(e) => return Err(e),
        };
        ck.sample_count_dts = Vec::with_capacity(needed);
        ck.sample_delta_dts = Vec::with_capacity(needed);

        let mut sample_count = ck.sample_count;
        for _ in 0..needed {
            let delta = stts_entries[index].sample_delta;
            if index_samples_left > 0 {
                if index_samples_left > sample_count {
                    ck.sample_count_dts.push(sample_count);
                    ck.sample_delta_dts.push(delta);
                    next_dts += (sample_count as i64) * (delta as i64);
                    if sample_count > 0 {
                        ck.duration = (next_dts - ck.first_dts as i64) as u64;
                    }
                    index_samples_left -= sample_count;
                    break;
                } else {
                    ck.sample_count_dts.push(index_samples_left);
                    ck.sample_delta_dts.push(delta);
                    next_dts += (index_samples_left as i64) * (delta as i64);
                    if index_samples_left > 0 {
                        ck.duration = (next_dts - ck.first_dts as i64) as u64;
                    }
                    sample_count -= index_samples_left;
                    index_samples_left = 0;
                    index += 1;
                }
            } else if stts_entries[index].sample_count > sample_count {
                ck.sample_count_dts.push(sample_count);
                ck.sample_delta_dts.push(delta);
                next_dts += (sample_count as i64) * (delta as i64);
                if sample_count > 0 {
                    ck.duration = (next_dts - ck.first_dts as i64) as u64;
                }
                index_samples_left = stts_entries[index].sample_count - sample_count;
                sample_count = 0;
            } else {
                let c = stts_entries[index].sample_count;
                ck.sample_count_dts.push(c);
                ck.sample_delta_dts.push(delta);
                next_dts += (c as i64) * (delta as i64);
                if c > 0 {
                    ck.duration = (next_dts - ck.first_dts as i64) as u64;
                }
                sample_count -= c;
                index += 1;
            }
        }
    }

    // CTTS -> per-chunk CTS-DTS offsets
    if let Some(ctts_box) = stbl.get("ctts") {
        if let Mp4BoxData::Ctts { entries: ctts_entries } = &ctts_box.data {
            let mut cts_shift = 0i64;
            if let Some(cslg) = stbl.get("cslg") {
                if let Mp4BoxData::Cslg { ct_to_dts_shift } = &cslg.data {
                    cts_shift = *ct_to_dts_shift;
                }
            } else if !ctts_entries.is_empty() {
                for e in ctts_entries {
                    let off = e.sample_offset as i64;
                    if off < 0 && off < -cts_shift {
                        cts_shift = -off;
                    }
                }
            }
            track.cts_shift = cts_shift;

            let ctts_counts: Vec<u32> = ctts_entries.iter().map(|e| e.sample_count).collect();
            let mut c_index = 0usize;
            let mut c_left = 0u32;

            for ck in &mut track.chunks {
                let needed = match xtts_count_entries(c_index, c_left, ck.sample_count, &ctts_counts) {
                    Ok(n) => n,
                    Err(VlcError::InvalidArg(_)) => 0,
                    Err(e) => return Err(e),
                };
                ck.sample_count_pts = Vec::with_capacity(needed);
                ck.sample_offset_pts = Vec::with_capacity(needed);

                let mut sample_count = ck.sample_count;
                for _ in 0..needed {
                    let cts_delta =
                        max(0, ctts_entries[c_index].sample_offset as i64 + cts_shift) as u32;
                    ck.sample_offset_pts.push(cts_delta);
                    if c_left > 0 {
                        if c_left > sample_count {
                            ck.sample_count_pts.push(sample_count);
                            c_left -= sample_count;
                            break;
                        } else {
                            ck.sample_count_pts.push(c_left);
                            sample_count -= c_left;
                            c_left = 0;
                            c_index += 1;
                        }
                    } else if ctts_entries[c_index].sample_count > sample_count {
                        ck.sample_count_pts.push(sample_count);
                        c_left = ctts_entries[c_index].sample_count - sample_count;
                        sample_count = 0;
                    } else {
                        let c = ctts_entries[c_index].sample_count;
                        ck.sample_count_pts.push(c);
                        sample_count -= c;
                        c_index += 1;
                    }
                }
            }
        }
    }

    Ok(())
}

/* ============================================================================
 * Seeking & Sync Point Resolution
 * ============================================================================ */

/// Finds chunk and sample containing `dts` (`STTSToSampleChunk`).
pub fn stts_to_sample_chunk(track: &Mp4Track, dts: u64) -> VlcResult<(usize, u32)> {
    if track.chunks.is_empty() {
        return Err(VlcError::Generic("no chunks".into()));
    }

    let chunk_idx = if track.chunks.len() > 1 && dts < track.chunks[1].first_dts {
        0
    } else {
        let pos = track.chunks.partition_point(|ck| ck.first_dts <= dts);
        if pos == 0 {
            track.chunks.len() - 1
        } else {
            pos - 1
        }
    };

    let ck = &track.chunks[chunk_idx];
    let mut sample = ck.sample_first;
    let mut entry_dts = ck.first_dts;

    for (&count, &delta) in ck.sample_count_dts.iter().zip(ck.sample_delta_dts.iter()) {
        if sample >= ck.sample_first + ck.sample_count {
            break;
        }
        let entry_dur = (count as u64) * (delta as u64);
        if entry_dts + entry_dur < dts {
            entry_dts += entry_dur;
            sample += count;
        } else {
            if delta > 0 {
                sample += ((dts - entry_dts) / (delta as u64)) as u32;
            }
            break;
        }
    }

    if sample >= track.sample_count {
        return Err(VlcError::Generic("sample beyond track sample_count".into()));
    }
    Ok((chunk_idx, sample))
}

/// Resolves nearest sync sample at or before `sample` (`TrackGetNearestSeekPoint`).
pub fn track_get_nearest_seek_point(track: &Mp4Track, sample: u32) -> Option<u32> {
    let stbl = track.stbl_box.as_ref()?;
    let stss = stbl.get("stss")?;
    let stss_numbers = match &stss.data {
        Mp4BoxData::Stss { sample_numbers } => sample_numbers,
        _ => return None,
    };

    let stts_sample = sample.saturating_add(1);
    let mut sync_sample: Option<u32> = None;

    for i in 0..stss_numbers.len() {
        let is_last = i + 1 == stss_numbers.len();
        if (is_last || stts_sample < stss_numbers[i + 1]) && stss_numbers[i] != 0 {
            sync_sample = Some(stss_numbers[i] - 1);
            break;
        }
    }

    if sync_sample == Some(sample) {
        return sync_sample;
    }

    if let Some((alt_sync, _, _)) = mp4_sample_to_group_info(
        stbl,
        sample,
        SAMPLEGROUP_RAP,
        0,
        SampleGroupMatch::LastValid,
    ) {
        if sync_sample.is_none() || Some(alt_sync) > sync_sample {
            return Some(alt_sync);
        }
    }

    sync_sample
}

/// Updates track edit list index for `time` (`MP4_TrackSetELST`).
pub fn mp4_track_set_elst(track: &mut Mp4Track, movie_timescale: u32, time: VlcTick) {
    let elst_last = track.elst_idx;
    track.elst_idx = 0;
    track.elst_time = 0;
    if track.elst.is_empty() {
        return;
    }

    let mvt = mp4_rescale_qtime(time, movie_timescale);
    for (idx, edit) in track.elst.iter().enumerate() {
        let dur = edit.segment_duration;
        if edit.media_time >= 0 && track.elst_time <= mvt && mvt < track.elst_time + dur {
            track.elst_idx = idx;
            break;
        }
        track.elst_time += dur;
        track.elst_idx = idx + 1;
    }

    if track.elst_idx >= track.elst.len() {
        track.elst_idx = track.elst.len() - 1;
        track.elst_time -= track.elst[track.elst_idx].segment_duration;
    }

    if elst_last != track.elst_idx
        && elst_last < track.elst.len()
        && track.elst[elst_last].media_time >= 0
    {
        track.next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
    }
}

/// Advances to the next edit list entry (`MP4_TrackSetNextELST`).
pub fn mp4_track_set_next_elst(track: &mut Mp4Track) -> VlcResult<()> {
    if track.elst.is_empty() || track.elst_idx + 1 >= track.elst.len() {
        return Err(VlcError::Generic("no next elst".into()));
    }
    track.elst_time += track.elst[track.elst_idx].segment_duration;
    track.elst_idx += 1;
    Ok(())
}

/// Updates active edit list entry based on current track sample/time (`MP4_TrackUpdateELST`).
pub fn mp4_track_update_elst(
    track: &mut Mp4Track,
    movie_timescale: u32,
    track_time: STime,
    track_sample: u32,
) -> VlcResult<()> {
    if track.elst.is_empty() {
        return Ok(());
    }
    if track_sample >= track.sample_count {
        return mp4_track_set_next_elst(track);
    }
    let time = mp4_rescale_mtime(track_time, track.timescale);
    loop {
        let edit = track.elst[track.elst_idx];
        let end = mp4_rescale_mtime(edit.media_time, track.timescale)
            + mp4_rescale_mtime(edit.segment_duration, movie_timescale);
        if time < end || mp4_track_set_next_elst(track).is_err() {
            break;
        }
    }
    Ok(())
}

/// Updates `next_dts` and `next_delta` for current `(chunk_idx, sample)` (`TrackUpdateSampleAndTimes`).
pub fn track_update_sample_and_times(track: &mut Mp4Track) {
    let Some(chunk) = track.chunks.get(track.chunk_idx) else {
        return;
    };
    let mut chunk_sample = track.sample.saturating_sub(chunk.sample_first);
    if chunk_sample > chunk.sample_count && chunk.sample_count > 0 {
        chunk_sample = chunk.sample_count - 1;
    }
    track.next_dts = mp4_chunk_get_sample_dts(chunk, chunk_sample);
    track.next_delta = mp4_chunk_get_sample_cts_delta(chunk, chunk_sample)
        .map(|d| d as u32)
        .unwrap_or(UNKNOWN_DELTA);
}

/// Probes the first 16 B-frames to set `start_dts` / `start_delta` (`TrackUpdateStarttimes`).
pub fn track_update_starttimes(track: &mut Mp4Track) {
    if track.chunk_idx >= track.chunks.len() {
        return;
    }
    track.start_dts = track.next_dts;
    track.start_delta = track.next_delta;

    let mut chunk_idx = track.chunk_idx;
    if track.chunks[chunk_idx].sample_count_pts.is_empty() {
        return;
    }

    let mut lowest = track.start_dts;
    if track.start_delta != UNKNOWN_DELTA {
        lowest += track.start_delta as STime;
    }

    for i in 1..16u32 {
        let next_sample = track.sample.saturating_add(i);
        if next_sample >= track.sample_count {
            break;
        }
        while chunk_idx < track.chunks.len() {
            let ck = &track.chunks[chunk_idx];
            if next_sample < ck.sample_first + ck.sample_count {
                break;
            }
            chunk_idx += 1;
        }
        let Some(ck) = track.chunks.get(chunk_idx) else {
            break;
        };
        let dts = mp4_chunk_get_sample_dts(ck, next_sample - ck.sample_first);
        let delta = mp4_chunk_get_sample_cts_delta(ck, next_sample - ck.sample_first);
        let pts = dts + delta.unwrap_or(0);
        if pts < lowest {
            lowest = pts;
            track.start_dts = dts;
            track.start_delta = delta.map(|d| d as u32).unwrap_or(UNKNOWN_DELTA);
        }
    }
}

/// Converts a movie presentation timestamp to `(chunk_idx, sample)` (`TrackTimeToSampleChunk`).
pub fn track_time_to_sample_chunk(
    track: &mut Mp4Track,
    movie_timescale: u32,
    start: VlcTick,
) -> VlcResult<(usize, u32)> {
    if track.chunks.is_empty() {
        return Err(VlcError::Generic("no chunks".into()));
    }

    mp4_track_set_elst(track, movie_timescale, start);
    let i_start: STime = if !track.elst.is_empty() {
        if start < mp4_rescale_mtime(track.elst_time, movie_timescale) {
            return Ok((0, 0));
        }
        let scaled = mp4_rescale_qtime(start, track.timescale);
        mp4_map_media_timeline_to_track_time(track, movie_timescale, scaled)
    } else {
        mp4_rescale_qtime(start, track.timescale)
    };

    let (mut chunk_idx, sample) = stts_to_sample_chunk(track, max(0, i_start) as u64)?;
    let mut sync_sample = sample;

    if let Some(found) = track_get_nearest_seek_point(track, sample) {
        sync_sample = found;
    } else if let Some(stbl) = &track.stbl_box {
        if let Some((_, _, Some(desc))) =
            mp4_sample_to_group_info(stbl, sample, SAMPLEGROUP_ROLL, 0, SampleGroupMatch::Exact)
        {
            if desc.roll_distance < 0 {
                let back = (-desc.roll_distance) as u32;
                sync_sample = sync_sample.saturating_sub(back);
            }
        } else if track.decoder_delay > 0 && track.decoder_delay <= i_start {
            if let Ok((delay_chunk, delay_sample)) =
                stts_to_sample_chunk(track, (i_start - track.decoder_delay) as u64)
            {
                return Ok((delay_chunk, delay_sample));
            }
        }
    }

    if sync_sample <= sample {
        while chunk_idx > 0 && sync_sample < track.chunks[chunk_idx].sample_first {
            chunk_idx -= 1;
        }
    } else {
        while chunk_idx + 1 < track.chunks.len()
            && sync_sample
                >= track.chunks[chunk_idx].sample_first + track.chunks[chunk_idx].sample_count
        {
            chunk_idx += 1;
        }
    }

    Ok((chunk_idx, sync_sample))
}

/* ============================================================================
 * Audio Frame Sizing & Track Read Position
 * ============================================================================ */

/// Computes `(samples_per_frame, bytes_per_frame)` (`MP4_GetAudioFrameInfo`).
pub fn mp4_get_audio_frame_info(track: &Mp4Track, soun: &SounSampleData) -> (u32, u32) {
    let mut samples_per_frame = soun.sample_per_packet;
    let mut bytes_per_frame = soun.bytes_per_frame;
    let codec = track.fmt.codec;

    if codec == VLC_CODEC_GSM {
        samples_per_frame = 160;
        bytes_per_frame = 33;
    } else if codec == VLC_CODEC_ADPCM_IMA_QT {
        samples_per_frame = 64;
        bytes_per_frame = 34 * soun.channel_count as u32;
    } else if codec == VLC_CODEC_MACE3 {
        samples_per_frame = 6;
        bytes_per_frame = 2 * soun.channel_count as u32;
    } else if codec == VLC_CODEC_MACE6 {
        samples_per_frame = 6;
        bytes_per_frame = soun.channel_count as u32;
    } else if codec == VLC_CODEC_ULAW {
        samples_per_frame = 1;
        bytes_per_frame = soun.channel_count as u32;
    } else if aout_bits_per_sample(codec) != 0 {
        samples_per_frame = 1;
        bytes_per_frame = (aout_bits_per_sample(codec) * soun.channel_count as u32) >> 3;
    } else if codec == ATOM_NONE || codec == ATOM_TWOS || codec == ATOM_SOWT || codec == ATOM_RAW {
        if soun.sample_per_packet != 0 && soun.bytes_per_frame != 0 {
            samples_per_frame = soun.sample_per_packet;
            bytes_per_frame = soun.bytes_per_frame;
        } else {
            samples_per_frame = 1;
            bytes_per_frame = ((soun.sample_size as u32 + 7) >> 3) * soun.channel_count as u32;
        }
    }

    if track.fmt.original_fourcc == VLC_CODEC_DVD_LPCM
        && soun.const_lpcm_frames_per_audio_packet != 0
        && soun.const_bytes_per_audio_packet != 0
    {
        samples_per_frame = soun.const_lpcm_frames_per_audio_packet;
        bytes_per_frame = soun.const_bytes_per_audio_packet;
    }

    if soun.compression_id == 0
        && soun.qt_version <= 1
        && track.sample_size > 0
        && (codec == VLC_CODEC_MP3 || codec == VLC_CODEC_MP2 || codec == VLC_CODEC_MPGA)
    {
        bytes_per_frame = 0;
    }

    (samples_per_frame, bytes_per_frame)
}

/// Computes `(byte_size, nb_samples)` to read next for `track` (`MP4_TrackGetReadSize`).
pub fn mp4_track_get_read_size(track: &Mp4Track) -> (u32, u32) {
    if track.sample == track.sample_count {
        return (0, 0);
    }

    if track.fmt.cat != EsCategory::Audio {
        let sz = if track.sample_size == 0 {
            track.sample_sizes.get(track.sample as usize).copied().unwrap_or(0)
        } else {
            track.sample_size
        };
        return (sz, 1);
    }

    if track.fmt.original_fourcc == ATOM_RRTP {
        return (track.sample_size, 1);
    }

    if track.sample_size == 0 {
        let sz = track.sample_sizes.get(track.sample as usize).copied().unwrap_or(0);
        return (sz, 1);
    }

    let soun = track.soun_sample.unwrap_or_default();
    if soun.compression_id == 0xFFFE && soun.qt_version < 2 {
        let sz = if track.sample_size != 0 {
            track.sample_size
        } else {
            track.sample_sizes.get(track.sample as usize).copied().unwrap_or(0)
        };
        return (sz, 1);
    }

    let mut max_v0_samples = match track.fmt.codec {
        c if c == VLC_CODEC_AMR_NB || c == VLC_CODEC_AMR_WB => 16,
        c if aout_bits_per_sample(c) != 0 => {
            max(1, (track.fmt.audio_rate / 40) * track.fmt.audio_channels as u32)
        }
        _ => 1,
    };

    let Some(chunk) = track.chunks.get(track.chunk_idx) else {
        return (0, 0);
    };

    if track.sample_size > 0 {
        let (samples_per_frame, bytes_per_frame) = mp4_get_audio_frame_info(track, &soun);
        let chunk_remaining = chunk
            .sample_count
            .saturating_sub(track.sample.saturating_sub(chunk.sample_first));
        if max_v0_samples > chunk_remaining {
            max_v0_samples = chunk_remaining;
        }
        if samples_per_frame > 0 && bytes_per_frame > 0 {
            if samples_per_frame > 64 && samples_per_frame > bytes_per_frame {
                (bytes_per_frame, samples_per_frame)
            } else {
                let frames = max(max_v0_samples / samples_per_frame, 1);
                (frames * bytes_per_frame, frames * samples_per_frame)
            }
        } else {
            (track.sample_size, 1)
        }
    } else {
        let mut size = 0u32;
        let mut nb_samples = 0u32;
        let limit = min(chunk.sample_first + chunk.sample_count, track.sample_count);
        for i in track.sample..limit {
            size += track.sample_sizes.get(i as usize).copied().unwrap_or(0);
            nb_samples += 1;
            if soun.compression_id != 0 || nb_samples == max_v0_samples {
                break;
            }
        }
        (size, nb_samples)
    }
}

/// Computes current stream byte offset for `track` (`MP4_TrackGetPos`).
pub fn mp4_track_get_pos(track: &Mp4Track) -> u64 {
    let Some(chunk) = track.chunks.get(track.chunk_idx) else {
        return 0;
    };
    let mut pos = chunk.offset;
    if track.sample_size > 0 {
        let samples = track.sample.saturating_sub(chunk.sample_first);
        if track.fmt.cat == EsCategory::Audio {
            if let Some(soun) = &track.soun_sample {
                if soun.compression_id != 0xFFFE {
                    let (samples_per_frame, bytes_per_frame) =
                        mp4_get_audio_frame_info(track, soun);
                    if bytes_per_frame > 0 && samples_per_frame > 0 {
                        return pos
                            + (samples / samples_per_frame) as u64 * bytes_per_frame as u64;
                    }
                }
            }
        }
        pos += samples as u64 * track.sample_size as u64;
    } else {
        for i in chunk.sample_first..track.sample {
            pos += track.sample_sizes.get(i as usize).copied().unwrap_or(0) as u64;
        }
    }
    pos
}

/// Returns the current virtual run sequence number (`MP4_TrackGetRunSeq`).
pub fn mp4_track_get_run_seq(track: &Mp4Track) -> u32 {
    track
        .chunks
        .get(track.chunk_idx)
        .map(|c| c.virtual_run_number)
        .unwrap_or(0)
}

/// Computes max contiguous chunk run duration and whether file is flat (`MP4_GetInterleaving`).
pub fn mp4_get_interleaving(tracks: &mut [Mp4Track]) -> (VlcTick, bool) {
    let mut max_contiguous: VlcTick = 0;
    let mut flat = true;

    let mut cur_idx: Option<usize> = None;
    for (i, cur) in tracks.iter().enumerate() {
        if cur.chunks.is_empty() {
            continue;
        }
        if cur_idx.is_none_or(|best| cur.chunks[0].offset < tracks[best].chunks[0].offset) {
            cur_idx = Some(i);
        }
    }

    let mut duration: u64 = 0;
    while let Some(tk_idx) = cur_idx {
        let c_idx = tracks[tk_idx].chunk_idx;
        duration += tracks[tk_idx].chunks[c_idx].duration;
        tracks[tk_idx].chunk_idx += 1;

        let mut next_idx: Option<usize> = None;
        for (i, cur) in tracks.iter().enumerate() {
            if cur.chunk_idx >= cur.chunks.len() {
                continue;
            }
            if next_idx.is_none_or(|best| {
                cur.chunks[cur.chunk_idx].offset < tracks[best].chunks[tracks[best].chunk_idx].offset
            }) {
                next_idx = Some(i);
            }
        }

        if let Some(n_idx) = next_idx {
            let nc = tracks[n_idx].chunk_idx;
            if nc > 0 {
                tracks[n_idx].chunks[nc].virtual_run_number =
                    tracks[n_idx].chunks[nc - 1].virtual_run_number;
            }
        }

        if next_idx != Some(tk_idx) {
            let dur = mp4_rescale_mtime(duration as i64, tracks[tk_idx].timescale);
            if dur > max_contiguous {
                max_contiguous = dur;
            }
            duration = 0;

            if tracks[tk_idx].chunk_idx != tracks[tk_idx].chunks.len() {
                flat = false;
            }

            if let Some(n_idx) = next_idx {
                let nc = tracks[n_idx].chunk_idx;
                if nc > 0 {
                    tracks[n_idx].chunks[nc].virtual_run_number += 1;
                }
            }
        }

        cur_idx = next_idx;
    }

    for tk in tracks.iter_mut() {
        tk.chunk_idx = 0;
    }

    (max_contiguous, flat)
}

/* ============================================================================
 * Fragmented MP4 Helpers
 * ============================================================================ */

/// Looks up `trex` box in `moov/mvex` by `track_id` (`MP4_GetTrexByTrackID`).
pub fn mp4_get_trex_by_track_id<'a>(moov: &'a Mp4Box, track_id: u32) -> Option<&'a Mp4Box> {
    let mvex = moov.get("mvex")?;
    mvex.children.iter().find(|b| {
        b.box_type == ATOM_TREX
            && matches!(b.data, Mp4BoxData::Trex { track_id: id, .. } if id == track_id)
    })
}

/// Looks up `trak` box in `moov` by `track_id` (`MP4_GetTrakByTrackID`).
pub fn mp4_get_trak_by_track_id<'a>(moov: &'a Mp4Box, track_id: u32) -> Option<&'a Mp4Box> {
    moov.children.iter().find(|trak| {
        trak.box_type == ATOM_TRAK
            && trak.get("tkhd").is_some_and(|tkhd| {
                matches!(tkhd.data, Mp4BoxData::Tkhd { track_id: id, .. } if id == track_id)
            })
    })
}

/// Looks up `traf` box in `moof` by `track_id` (`MP4_GetTrafByTrackID`).
pub fn mp4_get_traf_by_track_id<'a>(moof: &'a Mp4Box, track_id: u32) -> Option<&'a Mp4Box> {
    moof.children.iter().find(|traf| {
        traf.box_type == ATOM_TRAF
            && traf.get("tfhd").is_some_and(|tfhd| {
                matches!(tfhd.data, Mp4BoxData::Tfhd(d) if d.track_id == track_id)
            })
    })
}

/// Computes default sample size and duration from `tfhd` and `trex` (`MP4_GetDefaultSizeAndDuration`).
pub fn mp4_get_default_size_and_duration(moov: Option<&Mp4Box>, tfhd: &TfhdData) -> (u32, u32) {
    let mut default_size = if (tfhd.flags & MP4_TFHD_DFLT_SAMPLE_SIZE) != 0 {
        tfhd.default_sample_size
    } else {
        0
    };
    let mut default_duration = if (tfhd.flags & MP4_TFHD_DFLT_SAMPLE_DURATION) != 0 {
        tfhd.default_sample_duration
    } else {
        0
    };

    if default_duration == 0 || default_size == 0 {
        if let Some(m) = moov {
            if let Some(trex) = mp4_get_trex_by_track_id(m, tfhd.track_id) {
                if let Mp4BoxData::Trex {
                    default_sample_duration: td,
                    default_sample_size: ts,
                    ..
                } = trex.data
                {
                    if default_duration == 0 {
                        default_duration = td;
                    }
                    if default_size == 0 {
                        default_size = ts;
                    }
                }
            }
        }
    }

    (default_size, default_duration)
}

/// Reads `mfhd` sequence number (`FragGetMoofSequenceNumber`).
pub fn frag_get_moof_sequence_number(moof: &Mp4Box) -> u32 {
    if let Some(mfhd) = moof.get("mfhd") {
        if let Mp4BoxData::Mfhd { sequence_number } = mfhd.data {
            return sequence_number;
        }
    }
    0
}

/// Computes duration of a track inside a `moof` (`GetMoofTrackDuration`).
pub fn get_moof_track_duration(moov: &Mp4Box, moof: &Mp4Box, track_id: u32) -> Option<STime> {
    for traf in moof.children_of_type(ATOM_TRAF) {
        let Some(tfhd_box) = traf.get("tfhd") else {
            continue;
        };
        let Mp4BoxData::Tfhd(tfhd) = tfhd_box.data else {
            continue;
        };
        if tfhd.track_id != track_id {
            continue;
        }
        let truns = traf.children_of_type(ATOM_TRUN);
        if truns.is_empty() {
            continue;
        }

        let default_duration = mp4_get_trex_by_track_id(moov, track_id)
            .and_then(|trex| match trex.data {
                Mp4BoxData::Trex {
                    default_sample_duration,
                    ..
                } => Some(default_sample_duration),
                _ => None,
            })
            .unwrap_or(0);

        let track_timescale = mp4_get_trak_by_track_id(moov, track_id)
            .and_then(|trak| trak.get("mdia/mdhd"))
            .and_then(|mdhd| match mdhd.data {
                Mp4BoxData::Mdhd { timescale, .. } => Some(timescale),
                _ => None,
            })
            .unwrap_or(0);

        if track_timescale == 0 {
            continue;
        }

        let mut traf_duration = 0u64;
        for trun_box in truns {
            let Mp4BoxData::Trun(trun) = &trun_box.data else {
                continue;
            };
            if (trun.flags & MP4_TRUN_SAMPLE_DURATION) != 0 {
                for s in &trun.samples {
                    traf_duration += s.duration as u64;
                }
            } else if (tfhd.flags & MP4_TFHD_DFLT_SAMPLE_DURATION) != 0 {
                traf_duration += trun.samples.len() as u64 * tfhd.default_sample_duration as u64;
            } else {
                traf_duration += trun.samples.len() as u64 * default_duration as u64;
            }
        }
        return Some(traf_duration as STime);
    }
    None
}

/// Seeks inside a track's fragmented `trun` runs (`FragTrunSeekToTime`).
pub fn frag_trun_seek_to_time(track: &mut Mp4Track, target_time: STime) {
    if !track.ok || track.context.runs.is_empty() {
        return;
    }

    let mut run_idx = 0usize;
    let mut sample_idx = 0u64;
    let mut pos = track.context.runs[0].offset;
    let mut time = track.context.runs[0].first_dts;

    for (r, run) in track.context.runs.iter().enumerate() {
        if time > target_time {
            break;
        }
        run_idx = r;
        time = run.first_dts;
        pos = run.offset;
        sample_idx = 0;

        let mut dur = track.context.default_sample_duration;
        let mut len = track.context.default_sample_size;
        for s in &run.trun.samples {
            if (run.trun.flags & MP4_TRUN_SAMPLE_DURATION) != 0 {
                dur = s.duration;
            }
            if time + dur as STime > target_time {
                break;
            }
            if (run.trun.flags & MP4_TRUN_SAMPLE_SIZE) != 0 {
                len = s.size;
            }
            time += dur as STime;
            pos += len as u64;
            sample_idx += 1;
        }
    }

    track.context.trun_sample = sample_idx;
    track.context.trun_sample_pos = pos;
    track.context.current_run = run_idx;
    track.time = time;
}

/// Looks up a fragment position and sample time in `sidx` boxes (`FragGetMoofBySidxIndex`).
pub fn frag_get_moof_by_sidx_index(root: &Mp4Box, target_time: VlcTick) -> Option<(u64, VlcTick)> {
    for sidx in root.children_of_type(ATOM_SIDX) {
        let Mp4BoxData::Sidx {
            timescale,
            first_offset,
            items,
            ..
        } = &sidx.data
        else {
            continue;
        };
        if *timescale == 0 {
            break;
        }
        let target = mp4_rescale_qtime(target_time, *timescale);
        let mut pos = first_offset + sidx.pos + sidx.size;
        let mut time: STime = 0;
        for item in items {
            if item.reference_type != 0 {
                continue;
            }
            if time + item.subsegment_duration as STime > target {
                return Some((pos, mp4_rescale_mtime(time, *timescale)));
            }
            pos += item.referenced_size as u64;
            time += item.subsegment_duration as STime;
        }
    }
    None
}

/// Looks up a fragment position and sample time in `mfra/tfra` (`FragGetMoofByTfraIndex`).
pub fn frag_get_moof_by_tfra_index(
    root: &Mp4Box,
    tracks: &[Mp4Track],
    target_time: VlcTick,
    track_id: u32,
) -> Option<(u64, VlcTick)> {
    let mfra = root.get("mfra")?;
    for tfra in mfra.children_of_type(ATOM_TFRA) {
        let Mp4BoxData::Tfra {
            version,
            track_id: id,
            entries,
        } = &tfra.data
        else {
            continue;
        };
        if *id != track_id {
            continue;
        }
        let track = tracks.iter().find(|t| t.track_id == *id)?;
        let track_target = mp4_rescale_qtime(target_time, track.timescale);
        let step = if *version == 1 { 2 } else { 1 };
        let mut prev_pos = 0u64;
        let mut i = 0usize;
        while i < entries.len() {
            let e = entries[i];
            if e.time >= track_target {
                if prev_pos == 0 {
                    break;
                }
                return Some((prev_pos, mp4_rescale_mtime(e.time, track.timescale)));
            }
            prev_pos = e.moof_offset;
            i += step;
        }
    }
    None
}

/* ============================================================================
 * Main Demuxer Engine (`demux_sys_t` + `Demux` / `DemuxFrag` / `Seek` / `Control`)
 * ============================================================================ */

/// Full MP4 demuxer state mirroring `demux_sys_t` in `modules/demux/mp4/mp4.c`.
#[derive(Debug, Clone)]
pub struct Mp4Demuxer {
    pub root: Mp4Box,
    pub pcr: VlcTick,
    pub moov_duration: u64,
    pub duration: u64,
    pub cumulated_duration: u64,
    pub timescale: u32,
    pub nztime: VlcTick,
    pub max_pts_offset: VlcTick,
    pub tracks: Vec<Mp4Track>,
    pub fps: f32,

    pub quicktime: bool,
    pub fragmented: bool,
    pub seekable: bool,
    pub fast_seekable: bool,
    pub error: bool,

    pub index_probed: bool,
    pub fragments_probed: bool,

    pub moov: Option<Mp4Box>,
    pub context: FragContext,

    pub seekpoint_changed: bool,
    pub seekpoint: i32,
    pub title: Option<InputTitle>,
    pub meta: VlcMeta,
    pub qt: QtMeta,

    pub es_cat_filter: EsCategory,
    pub frags_index: Option<Mp4FragmentsIndex>,

    pub m4a_audio_only: bool,
    pub use_editlist: bool,
}

impl Default for Mp4Demuxer {
    fn default() -> Self {
        Self {
            root: Mp4Box::new(ATOM_ROOT),
            pcr: VLC_TICK_INVALID,
            moov_duration: 0,
            duration: 0,
            cumulated_duration: 0,
            timescale: 0,
            nztime: 0,
            max_pts_offset: 0,
            tracks: Vec::new(),
            fps: 0.0,
            quicktime: false,
            fragmented: false,
            seekable: false,
            fast_seekable: false,
            error: false,
            index_probed: false,
            fragments_probed: false,
            moov: None,
            context: FragContext {
                last_seq_number: u32::MAX,
                ..FragContext::default()
            },
            seekpoint_changed: false,
            seekpoint: 0,
            title: None,
            meta: VlcMeta::new(),
            qt: QtMeta::default(),
            es_cat_filter: EsCategory::Unknown,
            frags_index: None,
            m4a_audio_only: false,
            use_editlist: true,
        }
    }
}

impl Mp4Demuxer {
    /// Initializes the demuxer from a parsed `MP4_Box_t` root (`Open`).
    pub fn open_with_root<S: Mp4Stream, E: EsOutput>(
        root: Mp4Box,
        stream: &mut S,
        es_out: &mut E,
        m4a_audio_only: bool,
        use_editlist: bool,
    ) -> VlcResult<Self> {
        let mut sys = Self {
            root,
            seekable: stream.can_seek(),
            fast_seekable: stream.can_seek() && stream.can_fast_seek(),
            m4a_audio_only,
            use_editlist,
            ..Self::default()
        };

        if let Some(ftyp) = sys.root.get("/ftyp") {
            if let Mp4BoxData::Ftyp { major_brand, .. } = &ftyp.data {
                if *major_brand == BRAND_QT {
                    sys.quicktime = true;
                } else if *major_brand == BRAND_M4A && sys.m4a_audio_only {
                    sys.es_cat_filter = EsCategory::Audio;
                }
            }
        }

        let moov = sys
            .root
            .get("/moov")
            .cloned()
            .or_else(|| {
                sys.root.get("/foov").cloned().map(|mut b| {
                    b.box_type = ATOM_MOOV;
                    b
                })
            })
            .ok_or_else(|| VlcError::Generic("no moov/foov box".into()))?;

        let mvhd = moov
            .get("mvhd")
            .ok_or_else(|| VlcError::Generic("cannot find /moov/mvhd".into()))?;
        let (ts, dur) = match mvhd.data {
            Mp4BoxData::Mvhd {
                timescale,
                duration,
            } => (timescale, duration),
            _ => return Err(VlcError::Generic("invalid mvhd".into())),
        };
        if ts == 0 || ts > 0x1000_0000 || dur >= i64::MAX as u64 {
            return Err(VlcError::Generic("bad mvhd timescale/duration".into()));
        }
        sys.timescale = ts;
        sys.moov_duration = dur;
        sys.duration = dur;
        sys.cumulated_duration = dur;
        sys.moov = Some(moov);

        let traks: Vec<Mp4Box> = sys
            .moov
            .as_ref()
            .map(|m| m.children_of_type(ATOM_TRAK).into_iter().cloned().collect())
            .unwrap_or_default();
        if traks.is_empty() {
            return Err(VlcError::Generic("cannot find any /moov/trak".into()));
        }
        if traks.len() == 1 {
            if let Some(hdlr) = traks[0].get("mdia/hdlr") {
                if let Mp4BoxData::Hdlr { handler_type } = hdlr.data {
                    if handler_type == HANDLER_M1V
                        || handler_type == HANDLER_M1S
                        || handler_type == HANDLER_MPEG
                    {
                        return Err(VlcError::Unsupported(
                            "raw MPEG/PS in MP4 not supported".into(),
                        ));
                    }
                }
            }
        }

        sys.tracks.resize(traks.len(), Mp4Track::default());
        for (i, trak) in traks.iter().enumerate() {
            sys.tracks[i].track_box = Some(trak.clone());
            if let Some(tkhd) = trak.get("tkhd") {
                if let Mp4BoxData::Tkhd { track_id, .. } = tkhd.data {
                    sys.tracks[i].track_id = track_id;
                }
            }
        }

        let mut any_enabled = false;
        for trak in &traks {
            if let Some(tkhd) = trak.get("tkhd") {
                if let Mp4BoxData::Tkhd { flags, .. } = tkhd.data {
                    if (flags & MP4_TRACK_ENABLED) != 0 {
                        any_enabled = true;
                    }
                }
            }
            if let Some(tref) = trak.get("tref") {
                for refbox in &tref.children {
                    if let Mp4BoxData::Tref { track_ids } = &refbox.data {
                        let mut flag = mp4_reftype_to_flag(refbox.box_type);
                        for &tid in track_ids {
                            if let Some(reftk) = sys.tracks.iter_mut().find(|t| t.track_id == tid) {
                                if flag == USEAS_CHAPTERS {
                                    if let Some(tb) = &reftk.track_box {
                                        if let Some(hdlr) = tb.get("mdia/hdlr") {
                                            if matches!(
                                                hdlr.data,
                                                Mp4BoxData::Hdlr { handler_type } if handler_type == ATOM_VIDE
                                            ) {
                                                flag = USEAS_NONE;
                                            }
                                        }
                                    }
                                }
                                reftk.use_flags |= flag;
                            }
                        }
                    }
                }
            }
        }

        for (i, trak) in traks.iter().enumerate() {
            sys.setup_track(i, trak, true, !any_enabled, es_out);
            if sys.tracks[i].ok && sys.tracks[i].cts_shift != 0 {
                let off = mp4_rescale_mtime(sys.tracks[i].cts_shift, sys.tracks[i].timescale);
                sys.tracks[i].pts_offset = off;
                if off > sys.max_pts_offset {
                    sys.max_pts_offset = off;
                }
            }
        }

        for tk in &mut sys.tracks {
            if tk.ok {
                tk.pts_offset = sys.max_pts_offset - tk.pts_offset;
            }
        }

        let mvex_frag_dur = sys
            .moov
            .as_ref()
            .and_then(|m| m.get("mvex"))
            .map(|mvex| {
                mvex.get("mehd").and_then(|mehd| match mehd.data {
                    Mp4BoxData::Mehd { fragment_duration } => Some(fragment_duration),
                    _ => None,
                })
            });
        if let Some(maybe_frag_dur) = mvex_frag_dur {
            if let Some(fragment_duration) = maybe_frag_dur {
                if fragment_duration > sys.duration {
                    sys.fragmented = true;
                    sys.duration = fragment_duration;
                }
            }
            if sys.root.get("sidx").is_some() {
                sys.fragmented = true;
            }
            if !sys.seekable {
                sys.context.fragment_atom = sys.moov.clone();
                sys.context.current_box_type = Some(ATOM_MOOV);
                sys.fragmented = true;
            }
        }

        if !sys.seekable && !sys.fragmented {
            return Err(VlcError::Unsupported(
                "non-fragmented MP4 requires seekable stream".into(),
            ));
        }

        if sys.tracks.len() > 1 && !sys.fast_seekable {
            let _ = mp4_get_interleaving(&mut sys.tracks);
        }

        sys.load_chapters(stream);
        sys.es_cat_filter = EsCategory::Unknown;

        Ok(sys)
    }

    fn setup_track<E: EsOutput>(
        &mut self,
        idx: usize,
        trak: &Mp4Box,
        create_es: bool,
        force_enable: bool,
        es_out: &mut E,
    ) {
        let Some(tkhd) = trak.get("tkhd") else {
            return;
        };
        let Mp4BoxData::Tkhd {
            track_id,
            flags,
            width,
            height,
            rotation,
            flip,
            ..
        } = tkhd.data
        else {
            return;
        };

        let Some(mdhd) = trak.get("mdia/mdhd") else {
            return;
        };
        let Mp4BoxData::Mdhd {
            timescale,
            language,
            mac_encoding,
            ..
        } = mdhd.data
        else {
            return;
        };
        if timescale == 0 {
            return;
        }
        let Some(hdlr) = trak.get("mdia/hdlr") else {
            return;
        };
        let Mp4BoxData::Hdlr { handler_type } = hdlr.data else {
            return;
        };

        let cat = if handler_type == ATOM_SOUN {
            if trak.get("mdia/minf/smhd").is_none() {
                return;
            }
            EsCategory::Audio
        } else if handler_type == ATOM_PICT {
            EsCategory::Video
        } else if handler_type == ATOM_VIDE {
            if trak.get("mdia/minf/vmhd").is_none() {
                return;
            }
            EsCategory::Video
        } else if handler_type == ATOM_HINT {
            if trak.get("mdia/minf/hmhd").is_none() || trak.get("mdia/minf/stbl/stsd/rrtp").is_none() {
                return;
            }
            let Some(sdp) = trak.get("udta/hnti/sdp ") else {
                return;
            };
            let Mp4BoxData::Sdp { text } = &sdp.data else {
                return;
            };
            if text.starts_with("m=audio") {
                EsCategory::Audio
            } else if text.starts_with("m=video") {
                EsCategory::Video
            } else {
                return;
            }
        } else if handler_type == ATOM_TX3G
            || handler_type == ATOM_TEXT
            || handler_type == ATOM_SUBP
            || handler_type == ATOM_SUBT
            || handler_type == ATOM_SBTL
            || handler_type == ATOM_CLCP
        {
            EsCategory::Spu
        } else {
            return;
        };

        let Some(stbl) = trak.get("mdia/minf/stbl").cloned() else {
            return;
        };
        let Some(stsd) = stbl.get("stsd").cloned() else {
            return;
        };

        let mut elst = Vec::new();
        if self.use_editlist {
            if let Some(elst_box) = trak.get("edts/elst") {
                if let Mp4BoxData::Elst { entries } = &elst_box.data {
                    let valid = entries.iter().all(|e| {
                        e.segment_duration <= i64::MAX / CLOCK_FREQ
                            && (e.media_time < 0 || e.media_time <= i64::MAX / CLOCK_FREQ)
                    });
                    if valid {
                        elst = entries.clone();
                    }
                }
            }
        }

        let lang_str = std::str::from_utf8(&language)
            .ok()
            .map(|s| s.trim_end_matches('\0').to_string())
            .filter(|s| !s.is_empty() && s != "```" && s != "und");

        let mut desc = None;
        if let Some(udta) = trak.get("udta") {
            for child in &udta.children {
                if child.box_type == ATOM_0XA9NAM || child.box_type == ATOM_NAME {
                    if let Mp4BoxData::Binary { blob } = &child.data {
                        desc = Some(String::from_utf8_lossy(blob).into_owned());
                    }
                }
            }
        }

        let mut tk = std::mem::take(&mut self.tracks[idx]);
        tk.track_id = track_id;
        tk.enable = (flags & MP4_TRACK_ENABLED) != 0;
        tk.width = width / BLOCK16x16;
        tk.height = height / BLOCK16x16;
        tk.rotation = rotation;
        tk.flip = flip;
        tk.timescale = timescale;
        tk.mac_encoding = mac_encoding;
        tk.elst = elst;
        tk.stbl_box = Some(stbl);
        tk.stsd_box = Some(stsd);
        tk.fmt.id = track_id;
        tk.fmt.cat = cat;
        tk.fmt.language = lang_str;
        tk.fmt.description = desc;

        if track_create_chunks_index(&mut tk).is_err() || track_create_samples_index(&mut tk).is_err() {
            self.tracks[idx] = tk;
            return;
        }

        if (tk.use_flags & USEAS_CHAPTERS) != 0 && !self.quicktime {
            tk.enable = false;
        }

        if force_enable && (cat == EsCategory::Video || cat == EsCategory::Audio) {
            tk.enable = true;
            tk.fmt.priority = ES_PRIORITY_SELECTABLE_MIN;
        } else if let Some(tsel) = trak.get("udta/tsel") {
            if let Mp4BoxData::Tsel { switch_group } = tsel.data {
                if switch_group != 0 {
                    tk.switch_group = switch_group;
                    let mut prio = ES_PRIORITY_SELECTABLE_MIN;
                    for other in &self.tracks {
                        if other.fmt.cat == cat && other.switch_group == switch_group {
                            prio = max(prio, other.fmt.priority + 1);
                        }
                    }
                    tk.fmt.priority = if cat == EsCategory::Video && prio > ES_PRIORITY_SELECTABLE_MIN {
                        ES_PRIORITY_NOT_DEFAULTABLE
                    } else {
                        prio
                    };
                }
            }
        } else if !tk.elst.is_empty() && tk.fmt.priority == ES_PRIORITY_SELECTABLE_MIN {
            const MAX_SELECTABLE: i64 = (i32::MAX - ES_PRIORITY_SELECTABLE_MIN) as i64;
            for edit in &tk.elst {
                if edit.media_time >= 0 && edit.segment_duration != 0 {
                    let t = min(MAX_SELECTABLE, edit.media_time) as i32;
                    tk.fmt.priority = ES_PRIORITY_SELECTABLE_MIN + (MAX_SELECTABLE as i32) - t;
                    break;
                }
            }
        }

        if self.es_cat_filter != EsCategory::Unknown && self.es_cat_filter != cat {
            tk.fmt.priority = ES_PRIORITY_NOT_DEFAULTABLE;
        }
        if !tk.enable || (tk.use_flags & USEAS_CHAPTERS) != 0 {
            tk.fmt.priority = ES_PRIORITY_NOT_DEFAULTABLE;
        }

        let should_create_es = if !self.quicktime || (tk.use_flags & USEAS_CHAPTERS) == 0 {
            create_es && !mp4_is_metadata(&tk)
        } else {
            create_es
        };

        let sd_index = if self.fragmented || tk.chunks.is_empty() {
            1
        } else {
            tk.chunks[0].sample_description_index
        };
        if sd_index == 0 {
            self.tracks[idx] = tk;
            return;
        }
        let sample_box = tk
            .stsd_box
            .as_ref()
            .and_then(|stsd| stsd.children.get((sd_index - 1) as usize))
            .cloned();
        if let Some(sb) = &sample_box {
            match &sb.data {
                Mp4BoxData::SampleSoun { codec, soun } => {
                    tk.fmt.codec = *codec;
                    tk.soun_sample = Some(*soun);
                    tk.fmt.audio_rate = soun.rate;
                    tk.fmt.audio_channels = soun.channel_count;
                }
                Mp4BoxData::SampleVide { codec, extra, .. } => {
                    tk.fmt.codec = *codec;
                    tk.fmt.extra = extra.clone();
                    if let Some(mdhd) = trak.get("mdia/mdhd") {
                        if let Mp4BoxData::Mdhd {
                            timescale: md_ts,
                            duration: md_dur,
                            ..
                        } = mdhd.data
                        {
                            let (num, den) = vlc_ureduce(
                                md_ts as u64 * tk.sample_count as u64,
                                md_dur,
                                u16::MAX as u64,
                            );
                            tk.fmt.frame_rate = num;
                            tk.fmt.frame_rate_base = den;
                            if den > 0 {
                                self.fps = num as f32 / den as f32;
                            }
                        }
                    }
                }
                Mp4BoxData::SampleSpu {
                    codec,
                    extra,
                    forced,
                } => {
                    tk.fmt.codec = *codec;
                    tk.fmt.extra = extra.clone();
                    tk.fmt.subs_forced = *forced;
                }
                _ => {}
            }
            tk.current_sample_box = Some(sb.clone());
        } else if cat != EsCategory::Spu {
            self.tracks[idx] = tk;
            return;
        }

        if cat == EsCategory::Audio {
            let rate = if tk.fmt.audio_rate > 0 {
                tk.fmt.audio_rate
            } else {
                tk.timescale
            };
            let first_neg = tk
                .elst
                .first()
                .filter(|e| e.media_time < 0)
                .map(|e| e.segment_duration);
            if let Some(seg_dur) = first_neg {
                tk.decoder_delay = mp4_rescale(seg_dur, self.timescale, tk.timescale);
            } else if self.qt.delay_samples > 0 {
                tk.decoder_delay = mp4_rescale(self.qt.delay_samples as i64, rate, tk.timescale);
            } else if tk.fmt.codec == VLC_CODEC_MP4A {
                tk.decoder_delay = mp4_rescale(2112, rate, tk.timescale);
            } else if tk.fmt.codec == VLC_CODEC_OPUS {
                tk.decoder_delay = mp4_rescale(80 * 48, 48000, tk.timescale);
            } else if tk.fmt.codec == VLC_CODEC_MP3 {
                tk.decoder_delay = mp4_rescale(576, rate, tk.timescale);
            } else if tk.fmt.codec == VLC_CODEC_MPGA || tk.fmt.codec == VLC_CODEC_MP2 {
                tk.decoder_delay = mp4_rescale(240, rate, tk.timescale);
            }
        }

        if should_create_es {
            let es_id = es_out.add_es(&tk.fmt);
            if tk.fmt.cat == EsCategory::Spu && tk.fmt.subs_forced {
                if let Some(id) = es_id {
                    es_out.set_es_default(id);
                }
            }
            tk.es_id = es_id;
            if tk.es_id.is_none() {
                self.tracks[idx] = tk;
                return;
            }
        }

        tk.ok = true;
        tk.selected = should_create_es;
        self.tracks[idx] = tk;
    }

    fn load_chapters<S: Mp4Stream>(&mut self, stream: &mut S) {
        if let Some(chap_idx) = self
            .tracks
            .iter()
            .position(|tk| tk.ok && (tk.use_flags & USEAS_CHAPTERS) != 0 && tk.fmt.cat == EsCategory::Spu)
        {
            self.load_chapter_apple(chap_idx, stream);
        } else if let Some(chpl) = self.root.get("/moov/udta/chpl").cloned() {
            if let Mp4BoxData::Chpl { chapters } = chpl.data {
                if !chapters.is_empty() {
                    let seekpoints = chapters
                        .into_iter()
                        .map(|c| SeekPoint {
                            name: c.name,
                            time_offset: (c.start_msftime / 10) as VlcTick,
                        })
                        .collect();
                    self.title = Some(InputTitle {
                        length: 0,
                        seekpoints,
                    });
                }
            }
        } else if let Some(hmmt) = self.root.get("/moov/udta/HMMT").cloned() {
            if let Mp4BoxData::Hmmt { chapter_starts_ms } = hmmt.data {
                if !chapter_starts_ms.is_empty() {
                    let seekpoints = chapter_starts_ms
                        .into_iter()
                        .enumerate()
                        .map(|(i, ms)| SeekPoint {
                            name: format!("HiLight tag #{}", i + 1),
                            time_offset: vlc_tick_from_ms(ms as i64),
                        })
                        .collect();
                    self.title = Some(InputTitle {
                        length: 0,
                        seekpoints,
                    });
                }
            }
        }

        if let Some(title) = &mut self.title {
            let dur = max(self.duration, self.cumulated_duration);
            title.length = mp4_rescale_mtime(dur as i64, self.timescale);
        }
    }

    fn load_chapter_apple<S: Mp4Stream>(&mut self, track_idx: usize, stream: &mut S) {
        let mut seekpoints = Vec::new();
        let sample_count = self.tracks[track_idx].sample_count;
        let movie_timescale = self.timescale;
        for s in 0..sample_count {
            let tk = &mut self.tracks[track_idx];
            tk.sample = s;
            if tk.chunk_idx + 1 < tk.chunks.len()
                && tk.sample >= tk.chunks[tk.chunk_idx].sample_first + tk.chunks[tk.chunk_idx].sample_count
            {
                tk.chunk_idx += 1;
            }
            track_update_sample_and_times(tk);
            let (_, pts) = mp4_track_get_dts_pts(tk, movie_timescale);
            let (size, nb_samples) = mp4_track_get_read_size(tk);
            if nb_samples > 1 {
                break;
            }
            let pos = mp4_track_get_pos(tk);
            if size > 0 && stream.seek(pos).is_ok() {
                if let Ok(buf) = stream.read(min(256, size as usize)) {
                    if buf.len() > 2 {
                        let slen = min(u16::from_be_bytes([buf[0], buf[1]]) as usize, buf.len() - 2);
                        let raw = &buf[2..2 + slen];
                        let name = if slen > 1 && raw[0] == 0xFF && raw[1] == 0xFE {
                            let units: Vec<u16> = raw[2..]
                                .chunks_exact(2)
                                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                                .collect();
                            String::from_utf16_lossy(&units)
                        } else {
                            String::from_utf8_lossy(raw).into_owned()
                        };
                        seekpoints.push(SeekPoint {
                            name,
                            time_offset: pts,
                        });
                    }
                }
            }
        }
        if !seekpoints.is_empty() {
            self.title = Some(InputTitle {
                length: 0,
                seekpoints,
            });
        }
    }

    pub fn update_seekpoint(&mut self, time: VlcTick) {
        let Some(title) = &self.title else {
            return;
        };
        let mut idx = 0isize;
        while (idx as usize) < title.seekpoints.len() {
            if time < title.seekpoints[idx as usize].time_offset {
                break;
            }
            idx += 1;
        }
        idx -= 1;
        if idx >= 0 && idx as i32 != self.seekpoint {
            self.seekpoint = idx as i32;
            self.seekpoint_changed = true;
        }
    }

    fn overflow_check(&self, read_pos: u64, sample_size: u64) -> u64 {
        if !self.seekable
            && self.fragmented
            && self.context.post_mdat_offset != 0
            && read_pos.saturating_add(sample_size) > self.context.post_mdat_offset
        {
            return self.context.post_mdat_offset.saturating_sub(read_pos);
        }
        sample_size
    }

    fn track_select<E: EsOutput>(&mut self, idx: usize, select: bool, es_out: &mut E) {
        let tk = &mut self.tracks[idx];
        if !tk.ok || mp4_is_metadata(tk) || tk.selected == select {
            return;
        }
        if !select {
            if let Some(es_id) = tk.es_id {
                es_out.set_es_state(es_id, false);
            }
        }
        tk.selected = select;
    }

    fn track_next_sample(&mut self, idx: usize, samples: u32) -> VlcResult<()> {
        let tk = &mut self.tracks[idx];
        tk.sample = tk.sample.saturating_add(samples);
        if tk.sample < tk.sample_count {
            while tk.chunk_idx + 1 < tk.chunks.len()
                && tk.sample >= tk.chunks[tk.chunk_idx].sample_first + tk.chunks[tk.chunk_idx].sample_count
            {
                tk.chunk_idx += 1;
            }
        }
        if !tk.elst.is_empty() {
            let prev_elst = tk.elst_idx;
            track_update_sample_and_times(tk);
            let _ = mp4_track_update_elst(tk, self.timescale, tk.next_dts, tk.sample);
            if tk.elst_idx != prev_elst {
                let start = tk.elst[tk.elst_idx].media_time;
                if start < 0 {
                    return Err(VlcError::Generic("negative elst start".into()));
                }
                let (c, s) = stts_to_sample_chunk(tk, start as u64)?;
                tk.chunk_idx = c;
                tk.sample = s;
            }
        }
        track_update_sample_and_times(tk);
        if !tk.selected || tk.sample >= tk.sample_count {
            return Err(VlcError::Eof);
        }
        Ok(())
    }

    fn track_seek(&mut self, idx: usize, start: VlcTick) -> VlcResult<()> {
        let movie_ts = self.timescale;
        let tk = &mut self.tracks[idx];
        if !tk.ok || mp4_is_metadata(tk) {
            return Err(VlcError::Generic("unseekable track".into()));
        }
        tk.selected = false;
        let (chunk_idx, sample) = track_time_to_sample_chunk(tk, movie_ts, start)?;
        tk.selected = true;
        tk.chunk_idx = chunk_idx;
        tk.sample = sample;
        track_update_sample_and_times(tk);
        track_update_starttimes(tk);
        Ok(())
    }

    fn send_block<E: EsOutput>(&mut self, idx: usize, block: VlcFrame, es_out: &mut E) {
        let tk = &mut self.tracks[idx];
        let Some(mut frame) = mp4_block_convert(tk, block) else {
            return;
        };
        frame.flags |= tk.block_flags | tk.next_block_flags;
        tk.next_block_flags = 0;
        if let Some(es_id) = tk.es_id {
            es_out.send(es_id, frame);
        }
    }

    fn demux_track<S: Mp4Stream, E: EsOutput>(
        &mut self,
        idx: usize,
        mut read_pos: u64,
        max_preload: VlcTick,
        stream: &mut S,
        es_out: &mut E,
    ) -> DemuxStatus {
        if !self.tracks[idx].ok || self.tracks[idx].sample >= self.tracks[idx].sample_count {
            return DemuxStatus::Eos;
        }
        if (self.tracks[idx].use_flags & USEAS_CHAPTERS) != 0 {
            return DemuxStatus::Success;
        }

        let run_seq = mp4_track_get_run_seq(&self.tracks[idx]);
        let (mut cur_nzdts, mut cur_nzpts) =
            mp4_track_get_dts_pts(&self.tracks[idx], self.timescale);
        let max_nzdts = if max_preload < INVALID_PRELOAD {
            cur_nzdts.saturating_add(max_preload)
        } else {
            VLC_TICK_MAX
        };

        while max_nzdts >= cur_nzdts {
            if self.tracks[idx].sample >= self.tracks[idx].sample_count {
                return DemuxStatus::Eos;
            }
            let (mut sample_size, nb_samples) = mp4_track_get_read_size(&self.tracks[idx]);
            if sample_size > 0 {
                if stream.tell() != read_pos && stream.seek(read_pos).is_err() {
                    self.track_select(idx, false, es_out);
                    return DemuxStatus::Error;
                }
                sample_size = self.overflow_check(read_pos, sample_size as u64) as u32;
                let Ok(data) = stream.read(sample_size as usize) else {
                    self.track_select(idx, false, es_out);
                    return DemuxStatus::Error;
                };
                if data.len() < sample_size as usize {
                    self.track_select(idx, false, es_out);
                    return DemuxStatus::Error;
                }

                if self.pcr == VLC_TICK_INVALID {
                    self.pcr = VLC_TICK_0 + cur_nzdts;
                    es_out.set_pcr(self.pcr);
                }

                let mut frame = VlcFrame::new(data);
                frame.dts = VLC_TICK_0 + cur_nzdts;
                frame.pts = if cur_nzpts != INVALID_PTS {
                    VLC_TICK_0 + cur_nzpts
                } else {
                    VLC_TICK_INVALID
                };
                frame.length = mp4_get_samples_duration(&self.tracks[idx], nb_samples);
                frame.nb_samples = nb_samples;
                self.send_block(idx, frame, es_out);
            }

            if nb_samples > 0 && self.track_next_sample(idx, nb_samples).is_err() {
                return DemuxStatus::Error;
            }

            let next_run_seq = mp4_track_get_run_seq(&self.tracks[idx]);
            if next_run_seq != run_seq {
                break;
            }

            let (nd, np) = mp4_track_get_dts_pts(&self.tracks[idx], self.timescale);
            cur_nzdts = nd;
            cur_nzpts = np;
            read_pos = mp4_track_get_pos(&self.tracks[idx]);
        }

        DemuxStatus::Success
    }

    /// Demuxes one round of a standard `moov`-indexed MP4 (`DemuxMoov`).
    pub fn demux_moov<S: Mp4Stream, E: EsOutput>(
        &mut self,
        stream: &mut S,
        es_out: &mut E,
    ) -> DemuxStatus {
        for i in 0..self.tracks.len() {
            if !self.tracks[i].ok || mp4_is_metadata(&self.tracks[i]) {
                continue;
            }
            let selected = if self.seekable {
                self.tracks[i].es_id.is_some_and(|id| es_out.get_es_state(id))
            } else {
                true
            };
            if self.tracks[i].selected && !selected {
                self.track_select(i, false, es_out);
            } else if !self.tracks[i].selected && selected {
                let _ = self.track_seek(i, self.nztime);
            }
        }

        let nztime = self.nztime;
        if self.pcr != VLC_TICK_INVALID {
            let mut eof = true;
            for tk in &self.tracks {
                if !tk.ok || mp4_is_metadata(tk) || tk.sample >= tk.sample_count {
                    continue;
                }
                let (dts, _) = mp4_track_get_dts_pts(tk, self.timescale);
                eof &= nztime > dts;
            }
            if eof {
                return DemuxStatus::Eos;
            }
        }

        let max_preload = if self.fast_seekable {
            0
        } else if self.seekable {
            DEMUX_TRACK_MAX_PRELOAD
        } else {
            INVALID_PRELOAD
        };

        let mut status;
        loop {
            let mut best_idx: Option<usize> = None;
            status = DemuxStatus::Eos;
            let mut min_nzdts = VLC_TICK_MAX;

            for i in 0..self.tracks.len() {
                let tk = &self.tracks[i];
                if !tk.ok
                    || mp4_is_metadata(tk)
                    || tk.sample >= tk.sample_count
                    || (!tk.selected && self.seekable)
                {
                    continue;
                }
                status = DemuxStatus::Success;
                let (nzdts, _) = mp4_track_get_dts_pts(tk, self.timescale);
                if nzdts <= nztime + DEMUX_INCREMENT
                    && best_idx.is_none_or(|b| mp4_track_get_pos(tk) < mp4_track_get_pos(&self.tracks[b]))
                {
                    best_idx = Some(i);
                }
                min_nzdts = min(min_nzdts, nzdts);
            }

            if let Some(mut idx) = best_idx {
                if max_preload != 0 {
                    for i in 0..self.tracks.len() {
                        if i == idx {
                            continue;
                        }
                        let tk = &self.tracks[i];
                        if !tk.ok
                            || mp4_is_metadata(tk)
                            || (!tk.selected && self.seekable)
                            || tk.sample >= tk.sample_count
                        {
                            continue;
                        }
                        let (nzdts, _) = mp4_track_get_dts_pts(tk, self.timescale);
                        if nzdts <= nztime + DEMUX_TRACK_MAX_PRELOAD
                            && mp4_track_get_pos(tk) < mp4_track_get_pos(&self.tracks[idx])
                        {
                            idx = i;
                        }
                    }
                }

                let pos = mp4_track_get_pos(&self.tracks[idx]);
                if self.demux_track(idx, pos, max_preload, stream, es_out) == DemuxStatus::Success {
                    status = DemuxStatus::Success;
                }
            }

            if min_nzdts != VLC_TICK_MAX && VLC_TICK_0 + min_nzdts > self.pcr {
                self.pcr = VLC_TICK_0 + min_nzdts;
                es_out.set_pcr(self.pcr);
            }

            if status != DemuxStatus::Success || best_idx.is_none() {
                break;
            }
        }

        self.nztime += DEMUX_INCREMENT;
        if self.pcr != VLC_TICK_INVALID && VLC_TICK_0 + self.nztime > self.pcr {
            self.pcr = VLC_TICK_0 + self.nztime;
            es_out.set_pcr(self.pcr);
        }

        self.update_seekpoint(nztime + DEMUX_INCREMENT);
        status
    }

    /// Demuxes one round of a fragmented `moof` (`FragDemuxTrack` + `DemuxMoof`).
    pub fn frag_demux_track<S: Mp4Stream, E: EsOutput>(
        &mut self,
        idx: usize,
        max_preload: VlcTick,
        stream: &mut S,
        es_out: &mut E,
    ) -> DemuxStatus {
        if !self.tracks[idx].ok
            || self.tracks[idx].context.current_run >= self.tracks[idx].context.runs.len()
        {
            return DemuxStatus::Eos;
        }

        let run_pos = self.tracks[idx].context.trun_sample_pos;
        if stream.tell() != run_pos && stream.seek(run_pos).is_err() {
            return DemuxStatus::Eof;
        }

        let track_ts = self.tracks[idx].timescale;
        let demux_max_dts = if max_preload < INVALID_PRELOAD {
            self.tracks[idx]
                .time
                .saturating_add(mp4_rescale_qtime(max_preload, track_ts))
        } else {
            VLC_TICK_MAX
        };

        let cur_run = self.tracks[idx].context.current_run;
        let trun = self.tracks[idx].context.runs[cur_run].trun.clone();
        let mut dur = self.tracks[idx].context.default_sample_duration;
        let mut len = self.tracks[idx].context.default_sample_size;
        let start_sample = self.tracks[idx].context.trun_sample as usize;

        for (i, sample) in trun.samples.iter().enumerate().skip(start_sample) {
            let dts = self.tracks[idx].time;
            let mut pts = dts;

            if (trun.flags & MP4_TRUN_SAMPLE_DURATION) != 0 {
                dur = sample.duration;
            }
            if dts > demux_max_dts {
                return DemuxStatus::Success;
            }

            self.tracks[idx].time += dur as STime;
            self.tracks[idx].context.trun_sample = (i + 1) as u64;

            if (trun.flags & MP4_TRUN_SAMPLE_TIME_OFFSET) != 0 {
                if trun.version == 1 {
                    pts += (sample.composition_time_offset as i32) as STime;
                } else if sample.composition_time_offset < 0xFF00_0000 {
                    pts += sample.composition_time_offset as STime;
                } else {
                    pts += (sample.composition_time_offset as i32) as STime;
                }
            }

            if (trun.flags & MP4_TRUN_SAMPLE_SIZE) != 0 {
                len = sample.size;
            }

            let read_len = self.overflow_check(stream.tell(), len as u64) as usize;
            let Ok(data) = stream.read(read_len) else {
                return DemuxStatus::Fatal;
            };
            self.tracks[idx].context.trun_sample_pos += data.len() as u64;
            if data.len() < read_len {
                return DemuxStatus::Fatal;
            }

            if self.tracks[idx].es_id.is_some() {
                let mut frame = VlcFrame::new(data);
                frame.dts = VLC_TICK_0 + mp4_rescale_mtime(dts, track_ts);
                if self.tracks[idx].fmt.cat == EsCategory::Video
                    && (trun.flags & MP4_TRUN_SAMPLE_TIME_OFFSET) == 0
                {
                    frame.pts = VLC_TICK_INVALID;
                } else {
                    frame.pts = VLC_TICK_0 + mp4_rescale_mtime(pts, track_ts);
                }
                frame.length = mp4_rescale_mtime(dur as i64, track_ts);
                self.send_block(idx, frame, es_out);
            }
        }

        if self.tracks[idx].context.trun_sample as usize == trun.samples.len() {
            self.tracks[idx].context.trun_sample = 0;
            self.tracks[idx].context.current_run += 1;
            let next_run = self.tracks[idx].context.current_run;
            if next_run < self.tracks[idx].context.runs.len() {
                self.tracks[idx].time = self.tracks[idx].context.runs[next_run].first_dts;
                self.tracks[idx].context.trun_sample_pos =
                    self.tracks[idx].context.runs[next_run].offset;
            }
        }

        DemuxStatus::Success
    }

    /// Demuxes one round of an active `moof` fragment (`DemuxMoof`).
    pub fn demux_moof<S: Mp4Stream, E: EsOutput>(
        &mut self,
        stream: &mut S,
        es_out: &mut E,
    ) -> DemuxStatus {
        let max_preload = if self.fast_seekable {
            0
        } else if self.seekable {
            DEMUX_TRACK_MAX_PRELOAD
        } else {
            INVALID_PRELOAD
        };

        let nztime = self.nztime;
        if self.pcr == VLC_TICK_INVALID {
            es_out.set_pcr(VLC_TICK_0 + nztime);
        }

        for tk in &mut self.tracks {
            tk.context.temp_status = Some(DemuxStatus::Success);
        }

        let mut status;
        loop {
            let mut best_idx: Option<usize> = None;
            status = DemuxStatus::Eos;
            let mut min_nzdts = VLC_TICK_MAX;

            for i in 0..self.tracks.len() {
                let tk = &self.tracks[i];
                if !tk.ok
                    || mp4_is_metadata(tk)
                    || (!tk.selected && self.seekable)
                    || tk.context.current_run >= tk.context.runs.len()
                    || tk.context.temp_status != Some(DemuxStatus::Success)
                {
                    continue;
                }
                status = DemuxStatus::Success;
                let nzdts = mp4_rescale_mtime(tk.time, tk.timescale);
                if nzdts <= nztime + DEMUX_INCREMENT
                    && best_idx.is_none_or(|b| {
                        tk.context.trun_sample_pos < self.tracks[b].context.trun_sample_pos
                    })
                {
                    best_idx = Some(i);
                }
                min_nzdts = min(min_nzdts, nzdts);
            }

            if let Some(mut idx) = best_idx {
                if max_preload != 0 {
                    for i in 0..self.tracks.len() {
                        if i == idx {
                            continue;
                        }
                        let tk = &self.tracks[i];
                        if !tk.ok
                            || mp4_is_metadata(tk)
                            || (!tk.selected && self.seekable)
                            || tk.context.current_run >= tk.context.runs.len()
                            || tk.context.temp_status != Some(DemuxStatus::Success)
                        {
                            continue;
                        }
                        let nzdts = mp4_rescale_mtime(tk.time, tk.timescale);
                        if nzdts <= nztime + DEMUX_TRACK_MAX_PRELOAD
                            && tk.context.trun_sample_pos
                                < self.tracks[idx].context.trun_sample_pos
                        {
                            idx = i;
                        }
                    }
                }

                let ret = self.frag_demux_track(idx, max_preload, stream, es_out);
                self.tracks[idx].context.temp_status = Some(ret);
                if ret == DemuxStatus::Success {
                    status = DemuxStatus::Success;
                } else if ret == DemuxStatus::Fatal {
                    status = DemuxStatus::Eof;
                }
            }

            if min_nzdts != VLC_TICK_MAX && VLC_TICK_0 + min_nzdts > self.pcr {
                self.pcr = VLC_TICK_0 + min_nzdts;
                es_out.set_pcr(self.pcr);
            }

            if status != DemuxStatus::Success || best_idx.is_none() {
                break;
            }
        }

        if status != DemuxStatus::Eos {
            self.nztime += DEMUX_INCREMENT;
            if VLC_TICK_0 + self.nztime > self.pcr {
                self.pcr = VLC_TICK_0 + self.nztime;
            }
            es_out.set_pcr(self.pcr);
        } else {
            let mut segment_end = VLC_TICK_MAX;
            for tk in &self.tracks {
                if tk.ok || mp4_is_metadata(tk) || (!tk.selected && !self.seekable) {
                    continue;
                }
                let track_end = mp4_rescale_mtime(tk.time, tk.timescale);
                if track_end < segment_end {
                    segment_end = track_end;
                }
            }
            if segment_end != VLC_TICK_MAX {
                self.nztime = segment_end;
                self.pcr = VLC_TICK_0 + self.nztime;
                es_out.set_pcr(self.pcr);
            }
        }

        status
    }

    /// Main demux entry point for non-fragmented MP4 (`Demux`).
    pub fn demux<S: Mp4Stream, E: EsOutput>(
        &mut self,
        stream: &mut S,
        es_out: &mut E,
    ) -> DemuxStatus {
        let status = self.demux_moov(stream, es_out);
        if status == DemuxStatus::Eos {
            DemuxStatus::Eof
        } else {
            status
        }
    }

    /// Seeks non-fragmented MP4 to `date` (`Seek`).
    pub fn seek<E: EsOutput>(
        &mut self,
        date: VlcTick,
        accurate: bool,
        es_out: &mut E,
    ) -> VlcResult<()> {
        let mut start = date;
        for i in 0..self.tracks.len() {
            let tk = &self.tracks[i];
            if tk.fmt.cat != EsCategory::Video || mp4_is_metadata(tk) || !tk.ok {
                continue;
            }
            if self.track_seek(i, date).is_ok() {
                let (seeked, _) = mp4_track_get_dts_pts(&self.tracks[i], self.timescale);
                if seeked < start {
                    start = seeked;
                }
            }
        }

        for i in 0..self.tracks.len() {
            self.tracks[i].next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
            if self.tracks[i].fmt.cat == EsCategory::Video || !self.tracks[i].ok {
                continue;
            }
            let _ = self.track_seek(i, start);
        }

        self.update_seekpoint(date);
        self.nztime = start;
        self.pcr = VLC_TICK_INVALID;

        if accurate {
            es_out.set_next_display_time(date);
        }
        Ok(())
    }

    /// Builds fragment `trun` runs for `moof` (`FragCreateTrunIndex`).
    pub fn frag_create_trun_index(
        &mut self,
        moof: &Mp4Box,
        chunk_sidx: Option<&Mp4Box>,
        moof_time: STime,
    ) -> VlcResult<()> {
        for tk in &mut self.tracks {
            tk.context.runs.clear();
            tk.context.current_run = 0;
        }

        let mut traf_idx = 0u32;
        let mut prev_traf_end = 0u64;

        for traf in moof.children_of_type(ATOM_TRAF) {
            let Some(tfhd_box) = traf.get("tfhd") else {
                continue;
            };
            let Mp4BoxData::Tfhd(tfhd) = tfhd_box.data else {
                continue;
            };
            let truns = traf.children_of_type(ATOM_TRUN);
            if truns.is_empty() {
                continue;
            }
            let Some(track_pos) = self.tracks.iter().position(|t| t.track_id == tfhd.track_id) else {
                continue;
            };

            let (default_size, default_duration) =
                mp4_get_default_size_and_duration(self.moov.as_ref(), &tfhd);
            self.tracks[track_pos].context.default_sample_size = default_size;
            self.tracks[track_pos].context.default_sample_duration = default_duration;

            let mut traf_start_time = self.tracks[track_pos].time;
            if self.tracks[track_pos].context.resync_time_offset {
                self.tracks[track_pos].context.resync_time_offset = false;
                let mut has_base = false;

                if let Some(tfdt) = traf.get("tfdt") {
                    if let Mp4BoxData::Tfdt {
                        base_media_decode_time,
                    } = tfdt.data
                    {
                        traf_start_time = base_media_decode_time as STime;
                        has_base = true;
                    }
                }

                if !has_base && self.tracks.len() == 1 {
                    for uuid_box in traf.children_of_type(ATOM_UUID) {
                        if uuid_box.uuid == TFXD_BOX_UUID {
                            if let Mp4BoxData::Tfxd { fragment_abs_time } = uuid_box.data {
                                traf_start_time = fragment_abs_time as STime;
                                has_base = true;
                                break;
                            }
                        }
                    }
                }

                if !has_base {
                    if let Some(fi) = &self.frags_index {
                        let t = fi.get_track_start_time(track_pos, moof.pos);
                        traf_start_time =
                            mp4_rescale(t, self.timescale, self.tracks[track_pos].timescale);
                        has_base = true;
                    }
                }

                if !has_base {
                    if let Some(sidx_box) = chunk_sidx {
                        if let Mp4BoxData::Sidx {
                            timescale,
                            earliest_presentation_time,
                            items,
                            ..
                        } = &sidx_box.data
                        {
                            if *timescale != 0 && items.len() == 1 {
                                traf_start_time = mp4_rescale(
                                    *earliest_presentation_time as i64,
                                    *timescale,
                                    self.tracks[track_pos].timescale,
                                );
                                has_base = true;
                            }
                        }
                    }
                }

                if !has_base && frag_get_moof_sequence_number(moof) == 1 {
                    let dur = self.get_moov_track_duration(self.tracks[track_pos].track_id);
                    traf_start_time =
                        mp4_rescale(dur, self.timescale, self.tracks[track_pos].timescale);
                    has_base = true;
                }

                if !has_base {
                    if moof_time != INVALID_SEGMENT_TIME {
                        traf_start_time =
                            mp4_rescale(moof_time, self.timescale, self.tracks[track_pos].timescale);
                    } else if self.nztime != VLC_TICK_MAX {
                        traf_start_time =
                            mp4_rescale_qtime(self.nztime, self.tracks[track_pos].timescale);
                    }
                }
            }

            let traf_base_data_offset = if (tfhd.flags & MP4_TFHD_BASE_DATA_OFFSET) != 0 {
                tfhd.base_data_offset
            } else if (tfhd.flags & MP4_TFHD_DEFAULT_BASE_IS_MOOF) != 0 || traf_idx == 0 {
                moof.pos
            } else {
                prev_traf_end
            };

            let mut trun_dts = traf_start_time;
            let mut trun_data_offset = traf_base_data_offset;
            let mut trun_size = 0u32;

            for trun_box in truns {
                let Mp4BoxData::Trun(trun) = &trun_box.data else {
                    continue;
                };
                if (trun.flags & MP4_TRUN_DATA_OFFSET) != 0 {
                    let signed_off = trun.data_offset as i64;
                    if (tfhd.flags & MP4_TFHD_BASE_DATA_OFFSET) == 0
                        && traf_idx == 0
                        && (traf_base_data_offset as i64 + signed_off)
                            < (moof.pos + moof.size + 8) as i64
                    {
                        trun_data_offset = trun_data_offset.saturating_add(moof.size + 8);
                    } else if (tfhd.flags & MP4_TFHD_BASE_DATA_OFFSET) != 0 {
                        trun_data_offset =
                            (tfhd.base_data_offset as i64 + signed_off).max(0) as u64;
                    } else if (tfhd.flags & MP4_TFHD_DEFAULT_BASE_IS_MOOF) != 0 {
                        trun_data_offset = (moof.pos as i64 + signed_off).max(0) as u64;
                    } else {
                        trun_data_offset = (trun_data_offset as i64 + signed_off).max(0) as u64;
                    }
                } else {
                    trun_data_offset = trun_data_offset.saturating_add(trun_size as u64);
                }

                trun_size = 0;
                self.tracks[track_pos].context.runs.push(Mp4Run {
                    offset: trun_data_offset,
                    first_dts: trun_dts,
                    trun: trun.clone(),
                });

                if (trun.flags & MP4_TRUN_SAMPLE_DURATION) != 0 {
                    for s in &trun.samples {
                        trun_dts += s.duration as STime;
                    }
                } else {
                    trun_dts += trun.samples.len() as STime * default_duration as STime;
                }

                if (trun.flags & MP4_TRUN_SAMPLE_SIZE) != 0 {
                    for s in &trun.samples {
                        trun_size = trun_size.saturating_add(s.size);
                    }
                } else {
                    trun_size = trun_size.saturating_add(trun.samples.len() as u32 * default_size);
                }

                prev_traf_end = trun_data_offset.saturating_add(trun_size as u64);
            }

            traf_idx += 1;
        }

        Ok(())
    }

    /// Prepares track run cursors for a fragment (`FragPrepareChunk`).
    pub fn frag_prepare_chunk(
        &mut self,
        moof: &Mp4Box,
        sidx: Option<&Mp4Box>,
        moof_time: STime,
        discontinuity: bool,
    ) -> VlcResult<()> {
        if discontinuity {
            for tk in &mut self.tracks {
                tk.context.resync_time_offset = true;
            }
        }
        self.frag_create_trun_index(moof, sidx, moof_time)?;
        for tk in &mut self.tracks {
            if let Some(first_run) = tk.context.runs.first() {
                tk.context.trun_sample_pos = first_run.offset;
                tk.context.trun_sample = 0;
                tk.time = first_run.first_dts;
            }
        }
        Ok(())
    }

    /// Returns `moov` track duration capped at `moov_duration` (`GetMoovTrackDuration`).
    pub fn get_moov_track_duration(&self, track_id: u32) -> STime {
        let Some(moov) = &self.moov else {
            return 0;
        };
        let Some(trak) = mp4_get_trak_by_track_id(moov, track_id) else {
            return 0;
        };
        if let Some(tkhd) = trak.get("tkhd") {
            if let Some(stsz) = trak.get("mdia/minf/stbl/stsz") {
                if let Mp4BoxData::Tkhd { duration, .. } = tkhd.data {
                    if let Mp4BoxData::Stsz { sample_count, .. } = stsz.data {
                        if sample_count > 0 {
                            return min(duration, self.moov_duration) as STime;
                        }
                    }
                }
            }
        }
        0
    }

    /// Computes cumulated duration across `moov` and `frags_index` (`GetCumulatedDuration`).
    pub fn get_cumulated_duration(&self) -> STime {
        let mut max_duration: STime = 0;
        for tk in &self.tracks {
            let d = self.get_moov_track_duration(tk.track_id);
            if d > max_duration {
                max_duration = d;
            }
        }
        if let Some(fi) = &self.frags_index {
            max_duration = max(max_duration, fi.get_tracks_duration());
        }
        max_duration
    }

    /// Probes tail of seekable stream for `mfro` box offset (`ProbeIndex`).
    pub fn probe_index<S: Mp4Stream>(&mut self, stream: &mut S) -> VlcResult<u64> {
        if !self.seekable {
            return Err(VlcError::Unsupported("not seekable".into()));
        }
        if self.root.count("/mfra") > 0 {
            return Err(VlcError::Generic("mfra already present".into()));
        }
        let stream_size = stream
            .size()
            .ok_or_else(|| VlcError::Generic("unknown stream size".into()))?;
        if stream_size < MP4_MFRO_BOXSIZE as u64 {
            return Err(VlcError::NotFound("stream too small for mfro".into()));
        }
        stream.seek(stream_size - MP4_MFRO_BOXSIZE as u64)?;
        let mfro = stream.read(MP4_MFRO_BOXSIZE)?;
        if mfro.len() == MP4_MFRO_BOXSIZE
            && VlcFourcc::from_bytes([mfro[4], mfro[5], mfro[6], mfro[7]]) == ATOM_MFRO
            && u32::from_be_bytes([mfro[0], mfro[1], mfro[2], mfro[3]]) == MP4_MFRO_BOXSIZE as u32
        {
            let offset = u32::from_be_bytes([mfro[12], mfro[13], mfro[14], mfro[15]]) as u64;
            if stream_size > offset {
                let mfra_pos = stream_size - offset;
                stream.seek(mfra_pos)?;
                return Ok(mfra_pos);
            }
            return Ok(0);
        }
        Err(VlcError::NotFound("mfro not found".into()))
    }

    /// Minimum current track time across active fragment tracks (`FragGetDemuxTimeFromTracksTime`).
    pub fn frag_get_demux_time_from_tracks_time(&self) -> VlcTick {
        let mut t = VLC_TICK_MAX;
        for tk in &self.tracks {
            if tk.context.runs.is_empty() {
                continue;
            }
            let tt = mp4_rescale_mtime(tk.time, tk.timescale);
            if tt < t {
                t = tt;
            }
        }
        t
    }

    /// Resets active fragment context (`FragResetContext`).
    pub fn frag_reset_context(&mut self) {
        self.context.fragment_atom = None;
        self.context.current_box_type = None;
        for tk in &mut self.tracks {
            tk.context.default_sample_size = 0;
            tk.context.default_sample_duration = 0;
        }
    }

    fn get_seek_track_index(&self) -> usize {
        let mut cand = 0usize;
        for (i, tk) in self.tracks.iter().enumerate() {
            if tk.fmt.cat == EsCategory::Video || tk.fmt.cat == EsCategory::Audio {
                if cand != i && !self.tracks[cand].selected {
                    cand = i;
                }
            }
        }
        cand
    }

    /// Seeks fragmented MP4 to `nztime` (`FragSeekToTime`) using `sidx`, `tfra`, or `frags_index`.
    pub fn frag_seek_to_time<S: Mp4Stream, E: EsOutput>(
        &mut self,
        nztime: VlcTick,
        accurate: bool,
        stream: &mut S,
        es_out: &mut E,
    ) -> VlcResult<()> {
        let total_dur = max(self.duration, self.cumulated_duration);
        if self.timescale == 0 || total_dur == 0 || !self.seekable || self.tracks.is_empty() {
            return Err(VlcError::Generic("cannot seek fragmented mp4".into()));
        }

        let backup_pos = stream.tell();
        if !self.fragments_probed && !self.index_probed && self.seekable {
            let _ = self.probe_index(stream);
            self.index_probed = true;
        }

        let seek_track_idx = self.get_seek_track_index();
        let seek_track_id = self.tracks[seek_track_idx].track_id;

        let mut target_pos = u64::MAX;
        let mut segment_type = ATOM_MOOF;
        let mut segment_time: STime = INVALID_SEGMENT_TIME;
        let mut sync_time = nztime;

        if mp4_rescale_qtime(nztime, self.timescale) < self.get_moov_track_duration(seek_track_id) {
            if let Some(moov) = &self.moov {
                target_pos = moov.pos;
                segment_type = ATOM_MOOV;
            }
        } else if let Some((pos, st)) = frag_get_moof_by_sidx_index(&self.root, nztime) {
            target_pos = pos;
            sync_time = st;
            segment_time = mp4_rescale_qtime(sync_time, self.timescale);
        } else if let Some((pos, st)) =
            frag_get_moof_by_tfra_index(&self.root, &self.tracks, nztime, seek_track_id)
        {
            target_pos = pos;
            sync_time = st;
        } else if let Some(fi) = &self.frags_index {
            let mut basetime = mp4_rescale_qtime(sync_time, self.timescale);
            if fi.lookup(&mut basetime, &mut target_pos, seek_track_idx) {
                sync_time = mp4_rescale_mtime(basetime, self.timescale);
            }
        }

        if target_pos == u64::MAX {
            self.error = stream.seek(backup_pos).is_err();
            return Err(VlcError::NotFound("seek by index failed".into()));
        }

        if stream.seek(target_pos).is_err() {
            self.error = stream.seek(backup_pos).is_err();
            return Err(VlcError::Io("seek failed".into()));
        }

        if segment_type == ATOM_MOOV {
            self.frag_reset_context();
            self.context.fragment_atom = self.moov.clone();
            self.context.current_box_type = Some(ATOM_MOOV);
            self.nztime = sync_time;
        } else {
            let moof = self
                .root
                .children
                .iter()
                .find(|b| b.box_type == ATOM_MOOF && b.pos == target_pos)
                .cloned();
            let Some(moof_box) = moof else {
                self.error = stream.seek(backup_pos).is_err();
                return Err(VlcError::NotFound("moof box not loaded at target offset".into()));
            };
            self.frag_reset_context();
            self.context.fragment_atom = Some(moof_box.clone());
            self.context.current_box_type = Some(ATOM_MOOF);
            self.frag_prepare_chunk(&moof_box, None, segment_time, true)?;
            self.context.last_seq_number = frag_get_moof_sequence_number(&moof_box);
            self.nztime = self.frag_get_demux_time_from_tracks_time();
        }

        self.pcr = VLC_TICK_INVALID;
        for i in 0..self.tracks.len() {
            if segment_type == ATOM_MOOV {
                let _ = self.track_seek(i, sync_time);
                self.pcr = VLC_TICK_INVALID;
            } else {
                let tst = mp4_rescale_qtime(sync_time, self.tracks[i].timescale);
                frag_trun_seek_to_time(&mut self.tracks[i], tst);
                self.tracks[i].next_block_flags |= BLOCK_FLAG_DISCONTINUITY;
            }
        }

        if accurate {
            es_out.set_next_display_time(VLC_TICK_0 + nztime);
        }
        Ok(())
    }

    /// Seeks fragmented MP4 to normalized position `f` in `[0.0, 1.0]` (`FragSeekToPos`).
    pub fn frag_seek_to_pos<S: Mp4Stream, E: EsOutput>(
        &mut self,
        pos: f64,
        accurate: bool,
        stream: &mut S,
        es_out: &mut E,
    ) -> VlcResult<()> {
        if !self.seekable || self.timescale == 0 {
            return Err(VlcError::Generic("not seekable".into()));
        }
        let duration = max(self.duration, self.cumulated_duration);
        if duration == 0 {
            return Err(VlcError::Generic("unknown fragmented duration".into()));
        }
        let target = (pos * mp4_rescale_mtime(duration as i64, self.timescale) as f64) as VlcTick;
        self.frag_seek_to_time(target, accurate, stream, es_out)
    }

    /// Handles a `Control` query (`Control`).
    pub fn control<S: Mp4Stream, E: EsOutput>(
        &mut self,
        query: DemuxControlQuery,
        stream: &mut S,
        es_out: &mut E,
    ) -> VlcResult<DemuxControlResult> {
        let total_duration = max(self.duration, self.cumulated_duration);
        match query {
            DemuxControlQuery::CanSeek => Ok(DemuxControlResult::Bool(self.seekable)),
            DemuxControlQuery::GetPosition => {
                let pos = if total_duration > 0 {
                    self.nztime as f64
                        / mp4_rescale_mtime(total_duration as i64, self.timescale) as f64
                } else {
                    0.0
                };
                Ok(DemuxControlResult::F64(pos))
            }
            DemuxControlQuery::GetSeekpoint => Ok(DemuxControlResult::I32(self.seekpoint)),
            DemuxControlQuery::SetPosition { pos, accurate } => {
                if self.fragmented {
                    self.frag_seek_to_pos(pos, accurate, stream, es_out)?;
                    Ok(DemuxControlResult::Unit)
                } else if self.timescale > 0 {
                    let target = (pos
                        * mp4_rescale_mtime(self.duration as i64, self.timescale) as f64)
                        as VlcTick;
                    self.seek(target, accurate, es_out)?;
                    Ok(DemuxControlResult::Unit)
                } else {
                    Err(VlcError::Generic("zero timescale".into()))
                }
            }
            DemuxControlQuery::GetTime => {
                let t = if self.max_pts_offset < self.nztime {
                    self.nztime - self.max_pts_offset
                } else {
                    0
                };
                Ok(DemuxControlResult::Tick(t))
            }
            DemuxControlQuery::SetTime { time, accurate } => {
                if self.fragmented {
                    self.frag_seek_to_time(time, accurate, stream, es_out)?;
                } else {
                    self.seek(time, accurate, es_out)?;
                }
                Ok(DemuxControlResult::Unit)
            }
            DemuxControlQuery::GetLength => {
                let len = if self.timescale > 0 {
                    mp4_rescale_mtime(total_duration as i64, self.timescale)
                } else {
                    0
                };
                Ok(DemuxControlResult::Tick(len))
            }
            DemuxControlQuery::GetFps => Ok(DemuxControlResult::F64(self.fps as f64)),
            DemuxControlQuery::GetTitleCount => {
                if self.title.is_some() {
                    Ok(DemuxControlResult::I32(1))
                } else {
                    Err(VlcError::Generic("no title".into()))
                }
            }
            DemuxControlQuery::SetTitle(title_idx) => {
                if self.title.is_none() || title_idx != 0 {
                    Err(VlcError::Generic("invalid title".into()))
                } else {
                    Ok(DemuxControlResult::Unit)
                }
            }
            DemuxControlQuery::SetSeekpoint(sp) => {
                let offset = self
                    .title
                    .as_ref()
                    .and_then(|t| t.seekpoints.get(sp))
                    .map(|p| p.time_offset)
                    .ok_or_else(|| VlcError::InvalidArg("invalid seekpoint".into()))?;
                self.seek(offset, true, es_out)?;
                Ok(DemuxControlResult::Unit)
            }
            DemuxControlQuery::TestAndClearUpdateSeekpoint => {
                let changed = self.seekpoint_changed;
                self.seekpoint_changed = false;
                Ok(DemuxControlResult::Bool(changed))
            }
            DemuxControlQuery::GetPtsDelay => {
                for tk in &self.tracks {
                    if let Some(tb) = &tk.track_box {
                        if let Some(load) = tb.get("load") {
                            if let Mp4BoxData::Load { duration } = load.data {
                                if duration > 0 {
                                    return Ok(DemuxControlResult::Tick(mp4_rescale_mtime(
                                        duration as i64,
                                        tk.timescale,
                                    )));
                                }
                            }
                        }
                    }
                }
                Ok(DemuxControlResult::Tick(vlc_tick_from_ms(300)))
            }
            DemuxControlQuery::CanPause
            | DemuxControlQuery::SetPauseState(_)
            | DemuxControlQuery::CanControlPace => Ok(DemuxControlResult::Bool(true)),
            DemuxControlQuery::Unsupported => {
                Err(VlcError::Unsupported("unsupported control".into()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_header_and_timescale_math() {
        let mut mp4_ftyp = *b"\x00\x00\x00\x18ftypisom";
        assert!(mp4_probe_header(&mp4_ftyp));
        mp4_ftyp[8..12].copy_from_slice(b"heic");
        assert!(!mp4_probe_header(&mp4_ftyp));
        assert!(!mp4_probe_header(&[0u8; 8]));

        let large = i64::MAX / 100;
        let res = mp4_rescale(large, 1_000_000, 1_000_000);
        assert_eq!(res, large);
        assert_eq!(mp4_rescale_mtime(90_000, 90_000), CLOCK_FREQ);
        assert_eq!(mp4_rescale_qtime(vlc_tick_from_sec(2), 48_000), 96_000);
        assert_eq!(vlc_ureduce(60_000, 2_002, u16::MAX as u64), (30_000, 1_001));
    }

    #[test]
    fn eia608_and_rtp_hint_conversions() {
        let mut pkt = Vec::new();
        pkt.extend_from_slice(&12u32.to_be_bytes());
        pkt.extend_from_slice(b"cdat");
        pkt.extend_from_slice(&[0x94, 0x20, 0x94, 0x2f]);
        pkt.extend_from_slice(&10u32.to_be_bytes());
        pkt.extend_from_slice(b"cdt2");
        pkt.extend_from_slice(&[0x11, 0x22]);

        let mut frame = VlcFrame::new(pkt);
        frame.dts = vlc_tick_from_ms(500);
        let converted = mp4_eia608_convert(frame).expect("eia608 conversion");
        assert_eq!(
            converted.data,
            vec![0xFC, 0x94, 0x20, 0xFC, 0x94, 0x2f, 0xFD, 0x11, 0x22]
        );
        assert_eq!(converted.pts, vlc_tick_from_ms(500));
        assert_eq!(converted.flags, BLOCK_FLAG_TYPE_P);

        let mut rtp = vec![0u8; SAMPLEHEADERSIZE + RTPPACKETSIZE + CONSTRUCTORSIZE + 3];
        rtp[0..2].copy_from_slice(&1u16.to_be_bytes());
        let tail = SAMPLEHEADERSIZE + RTPPACKETSIZE + CONSTRUCTORSIZE;
        rtp[tail..].copy_from_slice(&[0xAA, 0xBB, 0xCC]);
        let rtp_out = mp4_rtp_hint_convert(VlcFrame::new(rtp), VLC_CODEC_H264).expect("rtp hint");
        assert_eq!(rtp_out.data, vec![0xAA, 0xBB, 0xCC]);
    }

    #[test]
    fn chunk_sample_index_seek_and_demux_roundtrip() {
        let mdat_payload = vec![0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88];
        let mut stbl = Mp4Box::new(ATOM_STBL);
        let mut stsd = Mp4Box::new(ATOM_STSD);
        stsd.add_child(Mp4Box::new(ATOM_VIDE).with_data(Mp4BoxData::SampleVide {
            codec: VLC_CODEC_H264,
            width: 1280,
            height: 720,
            extra: vec![1, 2, 3],
        }));
        stbl.add_child(stsd);
        stbl.add_child(Mp4Box::new(ATOM_STCO).with_data(Mp4BoxData::Stco {
            chunk_offsets: vec![0, 4],
        }));
        stbl.add_child(Mp4Box::new(ATOM_STSC).with_data(Mp4BoxData::Stsc {
            entries: vec![StscEntry {
                first_chunk: 1,
                samples_per_chunk: 1,
                sample_description_index: 1,
            }],
        }));
        stbl.add_child(Mp4Box::new(ATOM_STSZ).with_data(Mp4BoxData::Stsz {
            sample_size: 4,
            sample_count: 2,
            entry_sizes: Vec::new(),
        }));
        stbl.add_child(Mp4Box::new(ATOM_STTS).with_data(Mp4BoxData::Stts {
            entries: vec![SttsEntry {
                sample_count: 2,
                sample_delta: 1000,
            }],
        }));
        stbl.add_child(Mp4Box::new(ATOM_STSS).with_data(Mp4BoxData::Stss {
            sample_numbers: vec![1],
        }));

        let mut minf = Mp4Box::new(ATOM_MINF);
        minf.add_child(Mp4Box::new(ATOM_VMHD));
        minf.add_child(stbl);

        let mut mdia = Mp4Box::new(ATOM_MDIA);
        mdia.add_child(Mp4Box::new(ATOM_MDHD).with_data(Mp4BoxData::Mdhd {
            timescale: 1000,
            duration: 2000,
            language: *b"eng",
            mac_encoding: false,
        }));
        mdia.add_child(Mp4Box::new(ATOM_HDLR).with_data(Mp4BoxData::Hdlr {
            handler_type: ATOM_VIDE,
        }));
        mdia.add_child(minf);

        let mut trak = Mp4Box::new(ATOM_TRAK);
        trak.add_child(Mp4Box::new(ATOM_TKHD).with_data(Mp4BoxData::Tkhd {
            track_id: 1,
            flags: MP4_TRACK_ENABLED,
            width: 1280 * BLOCK16x16,
            height: 720 * BLOCK16x16,
            rotation: 0.0,
            flip: 0,
            duration: 2000,
        }));
        trak.add_child(mdia);

        let mut moov = Mp4Box::new(ATOM_MOOV);
        moov.add_child(Mp4Box::new(ATOM_MVHD).with_data(Mp4BoxData::Mvhd {
            timescale: 1000,
            duration: 2000,
        }));
        moov.add_child(trak);

        let mut root = Mp4Box::new(ATOM_ROOT);
        root.add_child(moov);

        let mut stream = MemoryMp4Stream::new(mdat_payload);
        let mut es_out = RecordingEsOutput::default();
        let mut demuxer =
            Mp4Demuxer::open_with_root(root, &mut stream, &mut es_out, false, true)
                .expect("open demuxer");

        assert_eq!(demuxer.tracks.len(), 1);
        assert_eq!(demuxer.tracks[0].sample_count, 2);

        let status = demuxer.demux(&mut stream, &mut es_out);
        assert_eq!(status, DemuxStatus::Success);
        assert_eq!(es_out.sent.len(), 1);
        assert_eq!(es_out.sent[0].1.data, vec![0x11, 0x22, 0x33, 0x44]);

        demuxer.nztime = vlc_tick_from_ms(1000);
        let status2 = demuxer.demux(&mut stream, &mut es_out);
        // Second call emits the final sample and reaches EOF (matching upstream DemuxMoov -> Demux).
        assert_eq!(status2, DemuxStatus::Eof);
        assert_eq!(es_out.sent.len(), 2);
        assert_eq!(es_out.sent[1].1.data, vec![0x55, 0x66, 0x77, 0x88]);

        demuxer
            .seek(vlc_tick_from_ms(1500), true, &mut es_out)
            .expect("seek");
        assert_eq!(demuxer.tracks[0].sample, 0);
        assert_eq!(es_out.next_display_time, Some(vlc_tick_from_ms(1500)));

        let len = demuxer
            .control(DemuxControlQuery::GetLength, &mut stream, &mut es_out)
            .expect("get length");
        assert_eq!(len, DemuxControlResult::Tick(vlc_tick_from_sec(2)));
    }

    #[test]
    fn fragmented_moof_trun_sidx_and_control() {
        let mut stbl = Mp4Box::new(ATOM_STBL);
        let mut stsd = Mp4Box::new(ATOM_STSD);
        stsd.add_child(Mp4Box::new(ATOM_VIDE).with_data(Mp4BoxData::SampleVide {
            codec: VLC_CODEC_H264,
            width: 640,
            height: 360,
            extra: Vec::new(),
        }));
        stbl.add_child(stsd);
        stbl.add_child(Mp4Box::new(ATOM_STCO).with_data(Mp4BoxData::Stco {
            chunk_offsets: Vec::new(),
        }));
        stbl.add_child(Mp4Box::new(ATOM_STSC).with_data(Mp4BoxData::Stsc {
            entries: Vec::new(),
        }));
        stbl.add_child(Mp4Box::new(ATOM_STSZ).with_data(Mp4BoxData::Stsz {
            sample_size: 0,
            sample_count: 0,
            entry_sizes: Vec::new(),
        }));
        stbl.add_child(Mp4Box::new(ATOM_STTS).with_data(Mp4BoxData::Stts {
            entries: Vec::new(),
        }));

        let mut minf = Mp4Box::new(ATOM_MINF);
        minf.add_child(Mp4Box::new(ATOM_VMHD));
        minf.add_child(stbl);
        let mut mdia = Mp4Box::new(ATOM_MDIA);
        mdia.add_child(Mp4Box::new(ATOM_MDHD).with_data(Mp4BoxData::Mdhd {
            timescale: 1000,
            duration: 0,
            language: *b"und",
            mac_encoding: false,
        }));
        mdia.add_child(Mp4Box::new(ATOM_HDLR).with_data(Mp4BoxData::Hdlr {
            handler_type: ATOM_VIDE,
        }));
        mdia.add_child(minf);

        let mut trak = Mp4Box::new(ATOM_TRAK);
        trak.add_child(Mp4Box::new(ATOM_TKHD).with_data(Mp4BoxData::Tkhd {
            track_id: 1,
            flags: MP4_TRACK_ENABLED,
            width: 640 * BLOCK16x16,
            height: 360 * BLOCK16x16,
            rotation: 0.0,
            flip: 0,
            duration: 0,
        }));
        trak.add_child(mdia);

        let mut mvex = Mp4Box::new(ATOM_MVEX);
        mvex.add_child(Mp4Box::new(ATOM_MEHD).with_data(Mp4BoxData::Mehd {
            fragment_duration: 2000,
        }));
        mvex.add_child(Mp4Box::new(ATOM_TREX).with_data(Mp4BoxData::Trex {
            track_id: 1,
            default_sample_duration: 100,
            default_sample_size: 4,
        }));

        let mut moov = Mp4Box::new(ATOM_MOOV);
        moov.add_child(Mp4Box::new(ATOM_MVHD).with_data(Mp4BoxData::Mvhd {
            timescale: 1000,
            duration: 0,
        }));
        moov.add_child(mvex);
        moov.add_child(trak);

        let sidx = Mp4Box::new(ATOM_SIDX)
            .with_pos_size(0, 32)
            .with_data(Mp4BoxData::Sidx {
                timescale: 1000,
                earliest_presentation_time: 0,
                first_offset: 0,
                items: vec![SidxItem {
                    reference_type: 0,
                    referenced_size: 64,
                    subsegment_duration: 1000,
                }],
            });

        let mut traf = Mp4Box::new(ATOM_TRAF);
        traf.add_child(Mp4Box::new(ATOM_TFHD).with_data(Mp4BoxData::Tfhd(TfhdData {
            flags: MP4_TFHD_BASE_DATA_OFFSET,
            track_id: 1,
            base_data_offset: 0,
            default_sample_duration: 0,
            default_sample_size: 0,
        })));
        traf.add_child(Mp4Box::new(ATOM_TFDT).with_data(Mp4BoxData::Tfdt {
            base_media_decode_time: 500,
        }));
        traf.add_child(Mp4Box::new(ATOM_TRUN).with_data(Mp4BoxData::Trun(TrunData {
            version: 0,
            flags: MP4_TRUN_DATA_OFFSET,
            data_offset: 0,
            samples: vec![TrunSample::default(), TrunSample::default()],
        })));

        let mut moof = Mp4Box::new(ATOM_MOOF).with_pos_size(32, 64);
        moof.add_child(Mp4Box::new(ATOM_MFHD).with_data(Mp4BoxData::Mfhd {
            sequence_number: 2,
        }));
        moof.add_child(traf);

        let mut root = Mp4Box::new(ATOM_ROOT);
        root.add_child(moov);
        root.add_child(sidx);
        root.add_child(moof.clone());

        let mut stream = MemoryMp4Stream::new(vec![0xDE, 0xAD, 0xBE, 0xEF, 0xCA, 0xFE, 0xBA, 0xBE]);
        let mut es_out = RecordingEsOutput::default();
        let mut demuxer =
            Mp4Demuxer::open_with_root(root, &mut stream, &mut es_out, false, true)
                .expect("open fragmented demuxer");

        assert!(demuxer.fragmented);
        assert_eq!(frag_get_moof_sequence_number(&moof), 2);
        assert_eq!(
            frag_get_moof_by_sidx_index(&demuxer.root, vlc_tick_from_ms(500)),
            Some((32, 0))
        );

        demuxer
            .frag_prepare_chunk(&moof, None, INVALID_SEGMENT_TIME, true)
            .expect("prepare chunk");
        assert_eq!(demuxer.tracks[0].time, 500);
        demuxer.nztime = vlc_tick_from_ms(500);
        let st = demuxer.demux_moof(&mut stream, &mut es_out);
        // Both samples in the single run fall within DEMUX_INCREMENT, exhausting the moof -> Eos.
        assert_eq!(st, DemuxStatus::Eos);
        assert_eq!(es_out.sent.len(), 2);
        assert_eq!(es_out.sent[0].1.data, vec![0xDE, 0xAD, 0xBE, 0xEF]);
        assert_eq!(es_out.sent[1].1.data, vec![0xCA, 0xFE, 0xBA, 0xBE]);
    }
}
