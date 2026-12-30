//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/matroska_segment_parse.cpp`.
//!
//! Upstream provenance:
//! - Source file: `modules/demux/mkv/matroska_segment_parse.cpp`
//! - Copyright (C) 2003-2010 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Steve Lhomme
//! - License: LGPL-2.1-or-later (SPDX-License-Identifier: LGPL-2.1-or-later)
//!
//! Implements Matroska EBML segment metadata parsing:
//! - `parse_seek_head`: SeekHead indexing for Clusters, Cues, Info, Chapters, Tags, Tracks, Attachments
//! - `parse_tracks` / `parse_track_entry`: Track descriptors, video colorimetry/HDR/Dolby Vision/projection/stereo/crop/SAR, audio parameters, content encodings
//! - `parse_info`: Segment UIDs, timescale, duration, muxing/writing apps, title, families, UTC date, chapter translations
//! - `parse_chapters` / `parse_chapter_atom`: Edition entries, hierarchical chapter atoms, displays, chapter processes
//! - `parse_attachments`: Attached files and cover art URL metadata
//! - `parse_cluster`: Cluster timestamp initialization and start-time tracking
//! - `track_init`: Codec ID dispatch (`V_*`, `A_*`, `S_*`, `D_WEBVTT/*`, `B_VOBBTN`), BITMAPINFOHEADER, WAVEFORMATEX/EXTENSIBLE, RealAudio, Xiph/Opus, AAC AudioSpecificConfig, ALAC, TTA, VP9 features, HEVC mkvmerge fixup, VobSub/DVB/ARIB subtitles.

use std::collections::BTreeMap;
use std::fmt;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Matroska & VLC Constants
// ---------------------------------------------------------------------------

pub const MKVD_TIMECODESCALE: u64 = 1_000_000;

pub const MATROSKA_COMPRESSION_NONE: i32 = -1;
pub const MATROSKA_COMPRESSION_ZLIB: i32 = 0;
pub const MATROSKA_COMPRESSION_BLIB: i32 = 1;
pub const MATROSKA_COMPRESSION_LZOX: i32 = 2;
pub const MATROSKA_COMPRESSION_HEADER: i32 = 3;

pub const MATROSKA_ENCODING_SCOPE_ALL_FRAMES: u32 = 1;
pub const MATROSKA_ENCODING_SCOPE_PRIVATE: u32 = 2;
pub const MATROSKA_ENCODING_SCOPE_NEXT: u32 = 4;

pub const MATROSKA_CHAPTER_CODEC_NATIVE: u32 = 0;
pub const MATROSKA_CHAPTER_CODEC_DVD: u32 = 1;

pub const TRACK_TYPE_VIDEO: u8 = 0x01;
pub const TRACK_TYPE_AUDIO: u8 = 0x02;
pub const TRACK_TYPE_COMPLEX: u8 = 0x03;
pub const TRACK_TYPE_LOGO: u8 = 0x10;
pub const TRACK_TYPE_SUBTITLE: u8 = 0x11;
pub const TRACK_TYPE_BUTTONS: u8 = 0x12;
pub const TRACK_TYPE_CONTROL: u8 = 0x20;

pub const SIZEOF_REALAUDIO_PRIVATE: usize = 48;
pub const SIZEOF_BITMAPINFOHEADER: usize = 40;
pub const SIZEOF_WAVEFORMATEX: usize = 18;
pub const SIZEOF_WAVEFORMATEXTENSIBLE: usize = 40;

pub const XIPH_MAX_HEADER_COUNT: usize = 256;
pub const VIDEO_PALETTE_CLUT_COUNT: usize = 16;
pub const AOUT_CHAN_MAX: usize = 15;

// Audio channel masks (ECMA-407 / IEC 62574 / vlc_es.h)
pub const AOUT_CHAN_CENTER: u16 = 1 << 0;
pub const AOUT_CHAN_LEFT: u16 = 1 << 1;
pub const AOUT_CHAN_RIGHT: u16 = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u16 = 1 << 3;
pub const AOUT_CHAN_REARCENTER: u16 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u16 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u16 = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u16 = 1 << 7;
pub const AOUT_CHAN_MIDDLELEFT: u16 = 1 << 8;
pub const AOUT_CHAN_MIDDLERIGHT: u16 = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: u16 = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u16 = 1 << 11;
pub const AOUT_CHAN_LFE: u16 = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: u16 = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u16 = 1 << 14;
pub const AOUT_CHANS_MONO: u16 = AOUT_CHAN_CENTER;

// Windows WAVEFORMATEX tags (vlc_codecs.h)
pub const WAVE_FORMAT_UNKNOWN: u16 = 0x0000;
pub const WAVE_FORMAT_PCM: u16 = 0x0001;
pub const WAVE_FORMAT_ADPCM: u16 = 0x0002;
pub const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;
pub const WAVE_FORMAT_ALAW: u16 = 0x0006;
pub const WAVE_FORMAT_MULAW: u16 = 0x0007;
pub const WAVE_FORMAT_DTS: u16 = 0x0008;
pub const WAVE_FORMAT_WMAS: u16 = 0x000a;
pub const WAVE_FORMAT_IMA_ADPCM: u16 = 0x0011;
pub const WAVE_FORMAT_YAMAHA_ADPCM: u16 = 0x0020;
pub const WAVE_FORMAT_TRUESPEECH: u16 = 0x0022;
pub const WAVE_FORMAT_GSM610: u16 = 0x0031;
pub const WAVE_FORMAT_MSNAUDIO: u16 = 0x0032;
pub const WAVE_FORMAT_AMR_NB_2: u16 = 0x0038;
pub const WAVE_FORMAT_MSG723: u16 = 0x0042;
pub const WAVE_FORMAT_SHARP_G726: u16 = 0x0045;
pub const WAVE_FORMAT_MPEG: u16 = 0x0050;
pub const WAVE_FORMAT_MPEGLAYER3: u16 = 0x0055;
pub const WAVE_FORMAT_AMR_NARROWBAND: u16 = 0x0057;
pub const WAVE_FORMAT_AMR_WIDEBAND: u16 = 0x0058;
pub const WAVE_FORMAT_DK4: u16 = 0x0061;
pub const WAVE_FORMAT_DK3: u16 = 0x0062;
pub const WAVE_FORMAT_G726_ADPCM: u16 = 0x0064;
pub const WAVE_FORMAT_VOXWARE_RT29: u16 = 0x0075;
pub const WAVE_FORMAT_AAC: u16 = 0x00FF;
pub const WAVE_FORMAT_VIVOG723: u16 = 0x0111;
pub const WAVE_FORMAT_SIPRO: u16 = 0x0130;
pub const WAVE_FORMAT_WMA1: u16 = 0x0160;
pub const WAVE_FORMAT_WMA2: u16 = 0x0161;
pub const WAVE_FORMAT_WMAP: u16 = 0x0162;
pub const WAVE_FORMAT_WMAL: u16 = 0x0163;
pub const WAVE_FORMAT_CREATIVE_ADPCM: u16 = 0x0200;
pub const WAVE_FORMAT_ULEAD_DV_AUDIO_NTSC: u16 = 0x0215;
pub const WAVE_FORMAT_ULEAD_DV_AUDIO_PAL: u16 = 0x0216;
pub const WAVE_FORMAT_ATRAC3: u16 = 0x0270;
pub const WAVE_FORMAT_SONY_ATRAC3: u16 = 0x0272;
pub const WAVE_FORMAT_IMC: u16 = 0x0401;
pub const WAVE_FORMAT_INDEO_AUDIO: u16 = 0x0402;
pub const WAVE_FORMAT_ON2_AVC: u16 = 0x0500;
pub const WAVE_FORMAT_ON2_AVC_2: u16 = 0x0501;
pub const WAVE_FORMAT_QNAP_ADTS: u16 = 0x0AAC;
pub const WAVE_FORMAT_AAC_ADTS: u16 = 0x1600;
pub const WAVE_FORMAT_AAC_2: u16 = 0x1601;
pub const WAVE_FORMAT_AAC_LATM: u16 = 0x1602;
pub const WAVE_FORMAT_HEAAC: u16 = 0x1610;
pub const WAVE_FORMAT_A52: u16 = 0x2000;
pub const WAVE_FORMAT_DTSINC_DTS: u16 = 0x2001;
pub const WAVE_FORMAT_DIVIO_AAC: u16 = 0x4143;
pub const WAVE_FORMAT_VORBIS: u16 = 0x566f;
pub const WAVE_FORMAT_VORB_1: u16 = 0x674f;
pub const WAVE_FORMAT_VORB_2: u16 = 0x6750;
pub const WAVE_FORMAT_VORB_3: u16 = 0x6751;
pub const WAVE_FORMAT_VORB_1PLUS: u16 = 0x676f;
pub const WAVE_FORMAT_VORB_2PLUS: u16 = 0x6770;
pub const WAVE_FORMAT_VORB_3PLUS: u16 = 0x6771;
pub const WAVE_FORMAT_ALAC: u16 = 0x6c61;
pub const WAVE_FORMAT_OPUS: u16 = 0x704f;
pub const WAVE_FORMAT_AVCODEC_AAC: u16 = 0x706D;
pub const WAVE_FORMAT_AMR_NB: u16 = 0x7361;
pub const WAVE_FORMAT_AMR_WB: u16 = 0x7362;
pub const WAVE_FORMAT_GSM_AMR_FIXED: u16 = 0x7A21;
pub const WAVE_FORMAT_GSM_AMR: u16 = 0x7A22;
pub const WAVE_FORMAT_G723_1: u16 = 0xa100;
pub const WAVE_FORMAT_AAC_MS: u16 = 0xa106;
pub const WAVE_FORMAT_SPEEX: u16 = 0xa109;
pub const WAVE_FORMAT_FLAC: u16 = 0xf1ac;
pub const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

// Microsoft speaker mask bits
pub const WAVE_SPEAKER_FRONT_LEFT: u32 = 0x1;
pub const WAVE_SPEAKER_FRONT_RIGHT: u32 = 0x2;
pub const WAVE_SPEAKER_FRONT_CENTER: u32 = 0x4;
pub const WAVE_SPEAKER_LOW_FREQUENCY: u32 = 0x8;
pub const WAVE_SPEAKER_BACK_LEFT: u32 = 0x10;
pub const WAVE_SPEAKER_BACK_RIGHT: u32 = 0x20;
pub const WAVE_SPEAKER_FRONT_LEFT_OF_CENTER: u32 = 0x40;
pub const WAVE_SPEAKER_FRONT_RIGHT_OF_CENTER: u32 = 0x80;
pub const WAVE_SPEAKER_BACK_CENTER: u32 = 0x100;
pub const WAVE_SPEAKER_SIDE_LEFT: u32 = 0x200;
pub const WAVE_SPEAKER_SIDE_RIGHT: u32 = 0x400;
pub const WAVE_SPEAKER_TOP_CENTER: u32 = 0x800;
pub const WAVE_SPEAKER_TOP_FRONT_LEFT: u32 = 0x1000;
pub const WAVE_SPEAKER_TOP_FRONT_CENTER: u32 = 0x2000;
pub const WAVE_SPEAKER_TOP_FRONT_RIGHT: u32 = 0x4000;

// VLC Codec FourCCs
pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc::from_bytes(*b"undf");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_THEORA: VlcFourcc = VlcFourcc::from_bytes(*b"theo");
pub const VLC_CODEC_RV10: VlcFourcc = VlcFourcc::from_bytes(*b"RV10");
pub const VLC_CODEC_RV20: VlcFourcc = VlcFourcc::from_bytes(*b"RV20");
pub const VLC_CODEC_RV30: VlcFourcc = VlcFourcc::from_bytes(*b"RV30");
pub const VLC_CODEC_RV40: VlcFourcc = VlcFourcc::from_bytes(*b"RV40");
pub const VLC_CODEC_DIRAC: VlcFourcc = VlcFourcc::from_bytes(*b"drac");
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
pub const VLC_CODEC_VP9: VlcFourcc = VlcFourcc::from_bytes(*b"VP90");
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
pub const VLC_CODEC_CAVS: VlcFourcc = VlcFourcc::from_bytes(*b"CAVS");
pub const VLC_CODEC_CAVS2: VlcFourcc = VlcFourcc::from_bytes(*b"AVS2");
pub const VLC_CODEC_CAVS3: VlcFourcc = VlcFourcc::from_bytes(*b"AVS3");
pub const VLC_CODEC_DIV3: VlcFourcc = VlcFourcc::from_bytes(*b"DIV3");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"vvc1");
pub const VLC_CODEC_MJPG: VlcFourcc = VlcFourcc::from_bytes(*b"MJPG");
pub const VLC_CODEC_FFV1: VlcFourcc = VlcFourcc::from_bytes(*b"FFV1");
pub const VLC_CODEC_PRORES: VlcFourcc = VlcFourcc::from_bytes(*b"apcn");

pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_ATRAC1: VlcFourcc = VlcFourcc::from_bytes(*b"atr1");
pub const VLC_CODEC_ATRAC3: VlcFourcc = VlcFourcc::from_bytes(*b"atrc");
pub const VLC_CODEC_ATRAC3P: VlcFourcc = VlcFourcc::from_bytes(*b"atrp");
pub const VLC_CODEC_COOK: VlcFourcc = VlcFourcc::from_bytes(*b"cook");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"trhd");
pub const VLC_CODEC_FLAC: VlcFourcc = VlcFourcc::from_bytes(*b"flac");
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_ALAC: VlcFourcc = VlcFourcc::from_bytes(*b"alac");
pub const VLC_CODEC_WAVPACK: VlcFourcc = VlcFourcc::from_bytes(*b"WVPK");
pub const VLC_CODEC_TTA: VlcFourcc = VlcFourcc::from_bytes(*b"TTA1");
pub const VLC_CODEC_RA_144: VlcFourcc = VlcFourcc::from_bytes(*b"14_4");
pub const VLC_CODEC_RA_288: VlcFourcc = VlcFourcc::from_bytes(*b"28_8");
pub const VLC_CODEC_QDM2: VlcFourcc = VlcFourcc::from_bytes(*b"QDM2");
pub const VLC_CODEC_QDMC: VlcFourcc = VlcFourcc::from_bytes(*b"QDMC");

pub const VLC_CODEC_ARAW: VlcFourcc = VlcFourcc::from_bytes(*b"araw");
pub const VLC_CODEC_AFLT: VlcFourcc = VlcFourcc::from_bytes(*b"aflt");
pub const VLC_CODEC_TWOS: VlcFourcc = VlcFourcc::from_bytes(*b"twos");
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_ADPCM_MS: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x00\x02");
pub const VLC_CODEC_ADPCM_IMA_WAV: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x00\x11");
pub const VLC_CODEC_ADPCM_CREATIVE: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x02\x00");
pub const VLC_CODEC_ADPCM_YAMAHA: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x00\x20");
pub const VLC_CODEC_ADPCM_G726: VlcFourcc = VlcFourcc::from_bytes(*b"g726");
pub const VLC_CODEC_ADPCM_DK3: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x00\x62");
pub const VLC_CODEC_ADPCM_DK4: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x00\x61");
pub const VLC_CODEC_TRUESPEECH: VlcFourcc = VlcFourcc::from_bytes(*b"trsp");
pub const VLC_CODEC_GSM_MS: VlcFourcc = VlcFourcc::from_bytes(*b"agsm");
pub const VLC_CODEC_G723_1: VlcFourcc = VlcFourcc::from_bytes(*b"g72\x31");
pub const VLC_CODEC_AMR_NB: VlcFourcc = VlcFourcc::from_bytes(*b"samr");
pub const VLC_CODEC_AMR_WB: VlcFourcc = VlcFourcc::from_bytes(*b"sawb");
pub const VLC_CODEC_SIPR: VlcFourcc = VlcFourcc::from_bytes(*b"sipr");
pub const VLC_CODEC_WMA1: VlcFourcc = VlcFourcc::from_bytes(*b"WMA1");
pub const VLC_CODEC_WMA2: VlcFourcc = VlcFourcc::from_bytes(*b"WMA2");
pub const VLC_CODEC_WMAP: VlcFourcc = VlcFourcc::from_bytes(*b"WMAP");
pub const VLC_CODEC_WMAL: VlcFourcc = VlcFourcc::from_bytes(*b"WMAL");
pub const VLC_CODEC_WMAS: VlcFourcc = VlcFourcc::from_bytes(*b"WMAS");
pub const VLC_CODEC_SPEEX: VlcFourcc = VlcFourcc::from_bytes(*b"spx ");
pub const VLC_CODEC_ULEAD_DV_AUDIO_NTSC: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x02\x15");
pub const VLC_CODEC_ULEAD_DV_AUDIO_PAL: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x02\x16");
pub const VLC_CODEC_IMC: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x04\x01");
pub const VLC_CODEC_INDEO_AUDIO: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x04\x02");
pub const VLC_CODEC_METASOUND: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x00\x75");
pub const VLC_CODEC_ON2AVC: VlcFourcc = VlcFourcc::from_bytes(*b"ms\x05\x00");
pub const VLC_CODEC_DFPWM: VlcFourcc = VlcFourcc::from_bytes(*b"dfpw");

pub const VLC_CODEC_KATE: VlcFourcc = VlcFourcc::from_bytes(*b"kate");
pub const VLC_CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
pub const VLC_CODEC_USF: VlcFourcc = VlcFourcc::from_bytes(*b"usf ");
pub const VLC_CODEC_SSA: VlcFourcc = VlcFourcc::from_bytes(*b"ssa ");
pub const VLC_CODEC_SPU: VlcFourcc = VlcFourcc::from_bytes(*b"spu ");
pub const VLC_CODEC_DVBS: VlcFourcc = VlcFourcc::from_bytes(*b"dvbs");
pub const VLC_CODEC_ARIB_A: VlcFourcc = VlcFourcc::from_bytes(*b"arba");
pub const VLC_CODEC_ARIB_C: VlcFourcc = VlcFourcc::from_bytes(*b"arbc");
pub const VLC_CODEC_BD_PG: VlcFourcc = VlcFourcc::from_bytes(*b"bdpg");
pub const VLC_CODEC_BD_TEXT: VlcFourcc = VlcFourcc::from_bytes(*b"bdtx");
pub const VLC_CODEC_WEBVTT: VlcFourcc = VlcFourcc::from_bytes(*b"wvtt");

// ---------------------------------------------------------------------------
// Matroska / EBML Element IDs
// ---------------------------------------------------------------------------

pub mod ebml_id {
    pub const VOID: u32 = 0xEC;
    pub const CRC32: u32 = 0xBF;

    pub const SEEK_HEAD: u32 = 0x114D_9B74;
    pub const SEEK: u32 = 0x4DBB;
    pub const SEEK_ID: u32 = 0x53AB;
    pub const SEEK_POSITION: u32 = 0x53AC;

    pub const INFO: u32 = 0x1549_A966;
    pub const SEGMENT_UID: u32 = 0x73A4;
    pub const SEGMENT_FILENAME: u32 = 0x7384;
    pub const PREV_UID: u32 = 0x3CB9_23;
    pub const NEXT_UID: u32 = 0x3EB9_23;
    pub const SEGMENT_FAMILY: u32 = 0x4444;
    pub const CHAPTER_TRANSLATE: u32 = 0x6924;
    pub const CHAPTER_TRANSLATE_EDITION_UID: u32 = 0x69FC;
    pub const CHAPTER_TRANSLATE_CODEC: u32 = 0x69BF;
    pub const CHAPTER_TRANSLATE_ID: u32 = 0x69A5;
    pub const TIMESTAMP_SCALE: u32 = 0x2AD7_B1;
    pub const DURATION: u32 = 0x4489;
    pub const DATE_UTC: u32 = 0x4461;
    pub const TITLE: u32 = 0x7BA9;
    pub const MUXING_APP: u32 = 0x4D80;
    pub const WRITING_APP: u32 = 0x5741;

    pub const CLUSTER: u32 = 0x1F43_B675;
    pub const CLUSTER_TIMESTAMP: u32 = 0xE7;

    pub const TRACKS: u32 = 0x1654_AE6B;
    pub const TRACK_ENTRY: u32 = 0xAE;
    pub const TRACK_NUMBER: u32 = 0xD7;
    pub const TRACK_UID: u32 = 0x73C5;
    pub const TRACK_TYPE: u32 = 0x83;
    pub const TRACK_FLAG_ENABLED: u32 = 0xB9;
    pub const TRACK_FLAG_DEFAULT: u32 = 0x88;
    pub const TRACK_FLAG_FORCED: u32 = 0x55AA;
    pub const TRACK_FLAG_LACING: u32 = 0x9C;
    pub const TRACK_MIN_CACHE: u32 = 0x6DE7;
    pub const TRACK_MAX_CACHE: u32 = 0x6DF8;
    pub const TRACK_DEFAULT_DURATION: u32 = 0x23E3_83;
    pub const TRACK_TIMESTAMP_SCALE: u32 = 0x2331_4F;
    pub const MAX_BLOCK_ADDITION_ID: u32 = 0x55EE;
    pub const BLOCK_ADDITION_MAPPING: u32 = 0x41E4;
    pub const BLOCK_ADD_ID_TYPE: u32 = 0x41E7;
    pub const BLOCK_ADD_ID_EXTRA_DATA: u32 = 0x41ED;
    pub const TRACK_NAME: u32 = 0x536E;
    pub const TRACK_LANGUAGE: u32 = 0x22B5_9C;
    pub const LANGUAGE_IETF: u32 = 0x22B5_9D;
    pub const CODEC_ID: u32 = 0x86;
    pub const CODEC_PRIVATE: u32 = 0x63A2;
    pub const CODEC_NAME: u32 = 0x2586_88;
    pub const CODEC_DECODE_ALL: u32 = 0xAA;
    pub const TRACK_OVERLAY: u32 = 0x6FAB;
    pub const CODEC_DELAY: u32 = 0x56AA;
    pub const SEEK_PREROLL: u32 = 0x56BB;

    pub const CONTENT_ENCODINGS: u32 = 0x6D80;
    pub const CONTENT_ENCODING: u32 = 0x6240;
    pub const CONTENT_ENCODING_ORDER: u32 = 0x5031;
    pub const CONTENT_ENCODING_SCOPE: u32 = 0x5032;
    pub const CONTENT_ENCODING_TYPE: u32 = 0x5033;
    pub const CONTENT_COMPRESSION: u32 = 0x5034;
    pub const CONTENT_COMP_ALGO: u32 = 0x4254;
    pub const CONTENT_COMP_SETTINGS: u32 = 0x4255;

    pub const TRACK_VIDEO: u32 = 0xE0;
    pub const VIDEO_FLAG_INTERLACED: u32 = 0x9A;
    pub const VIDEO_STEREO_MODE: u32 = 0x53B8;
    pub const VIDEO_ALPHA_MODE: u32 = 0x53C0;
    pub const VIDEO_PIXEL_WIDTH: u32 = 0xB0;
    pub const VIDEO_PIXEL_HEIGHT: u32 = 0xBA;
    pub const VIDEO_PIXEL_CROP_BOTTOM: u32 = 0x54AA;
    pub const VIDEO_PIXEL_CROP_TOP: u32 = 0x54BB;
    pub const VIDEO_PIXEL_CROP_LEFT: u32 = 0x54CC;
    pub const VIDEO_PIXEL_CROP_RIGHT: u32 = 0x54DD;
    pub const VIDEO_DISPLAY_WIDTH: u32 = 0x54B0;
    pub const VIDEO_DISPLAY_HEIGHT: u32 = 0x54BA;
    pub const VIDEO_DISPLAY_UNIT: u32 = 0x54B2;
    pub const VIDEO_ASPECT_RATIO: u32 = 0x54B3;
    pub const VIDEO_COLOUR_SPACE: u32 = 0x2EB5_24;
    pub const VIDEO_FRAME_RATE: u32 = 0x2383_E3;
    pub const VIDEO_COLOUR: u32 = 0x55B0;
    pub const VIDEO_COLOUR_MATRIX: u32 = 0x55B1;
    pub const VIDEO_CHROMA_SIT_HORZ: u32 = 0x55B7;
    pub const VIDEO_CHROMA_SIT_VERT: u32 = 0x55B8;
    pub const VIDEO_COLOUR_RANGE: u32 = 0x55B9;
    pub const VIDEO_COLOUR_TRANSFER: u32 = 0x55BA;
    pub const VIDEO_COLOUR_PRIMARIES: u32 = 0x55BB;
    pub const VIDEO_COLOUR_MAX_CLL: u32 = 0x55BC;
    pub const VIDEO_COLOUR_MAX_FALL: u32 = 0x55BD;
    pub const VIDEO_COLOUR_MASTER_META: u32 = 0x55D0;
    pub const VIDEO_R_CHROMA_X: u32 = 0x55D1;
    pub const VIDEO_R_CHROMA_Y: u32 = 0x55D2;
    pub const VIDEO_G_CHROMA_X: u32 = 0x55D3;
    pub const VIDEO_G_CHROMA_Y: u32 = 0x55D4;
    pub const VIDEO_B_CHROMA_X: u32 = 0x55D5;
    pub const VIDEO_B_CHROMA_Y: u32 = 0x55D6;
    pub const VIDEO_WHITE_POINT_CHROMA_X: u32 = 0x55D7;
    pub const VIDEO_WHITE_POINT_CHROMA_Y: u32 = 0x55D8;
    pub const VIDEO_LUMINANCE_MAX: u32 = 0x55D9;
    pub const VIDEO_LUMINANCE_MIN: u32 = 0x55DA;
    pub const VIDEO_PROJECTION: u32 = 0x7670;
    pub const VIDEO_PROJECTION_TYPE: u32 = 0x7671;
    pub const VIDEO_PROJECTION_POSE_YAW: u32 = 0x7673;
    pub const VIDEO_PROJECTION_POSE_PITCH: u32 = 0x7674;
    pub const VIDEO_PROJECTION_POSE_ROLL: u32 = 0x7675;

    pub const TRACK_AUDIO: u32 = 0xE1;
    pub const AUDIO_SAMPLING_FREQ: u32 = 0xB5;
    pub const AUDIO_OUTPUT_SAMPLING_FREQ: u32 = 0x78B5;
    pub const AUDIO_CHANNELS: u32 = 0x9F;
    pub const AUDIO_BIT_DEPTH: u32 = 0x6264;

    pub const CUES: u32 = 0x1C53_BB6B;

    pub const ATTACHMENTS: u32 = 0x1941_A469;
    pub const ATTACHED: u32 = 0x61A7;
    pub const FILE_NAME: u32 = 0x466E;
    pub const MIME_TYPE: u32 = 0x4660;
    pub const FILE_DATA: u32 = 0x465C;

    pub const CHAPTERS: u32 = 0x1043_A770;
    pub const EDITION_ENTRY: u32 = 0x45B9;
    pub const EDITION_UID: u32 = 0x45BC;
    pub const EDITION_FLAG_HIDDEN: u32 = 0x45BD;
    pub const EDITION_FLAG_DEFAULT: u32 = 0x45DB;
    pub const EDITION_FLAG_ORDERED: u32 = 0x45DD;
    pub const CHAPTER_ATOM: u32 = 0xB6;
    pub const CHAPTER_UID: u32 = 0x73C4;
    pub const CHAPTER_TIME_START: u32 = 0x91;
    pub const CHAPTER_TIME_END: u32 = 0x92;
    pub const CHAPTER_FLAG_HIDDEN: u32 = 0x98;
    pub const CHAPTER_SEGMENT_UID: u32 = 0x6E67;
    pub const CHAPTER_SEGMENT_EDITION_UID: u32 = 0x6EBC;
    pub const CHAPTER_DISPLAY: u32 = 0x80;
    pub const CHAPTER_STRING: u32 = 0x85;
    pub const CHAPTER_LANGUAGE: u32 = 0x437C;
    pub const CHAPTER_COUNTRY: u32 = 0x437E;
    pub const CHAPTER_PROCESS: u32 = 0x6944;
    pub const CHAPTER_PROCESS_CODEC_ID: u32 = 0x6955;
    pub const CHAPTER_PROCESS_PRIVATE: u32 = 0x450D;
    pub const CHAPTER_PROCESS_COMMAND: u32 = 0x6911;

    pub const TAGS: u32 = 0x1254_C367;
}

// ---------------------------------------------------------------------------
// Enums & Format Structures
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
    Fcc1953,
}

pub const COLOR_PRIMARIES_SMTPE_170: VideoColorPrimaries = VideoColorPrimaries::Bt601_525;
pub const COLOR_PRIMARIES_SMTPE_240: VideoColorPrimaries = VideoColorPrimaries::Bt601_525;
pub const COLOR_PRIMARIES_BT470_BG: VideoColorPrimaries = VideoColorPrimaries::Bt601_625;
pub const COLOR_PRIMARIES_BT470_M: VideoColorPrimaries = VideoColorPrimaries::Fcc1953;
pub const COLOR_PRIMARIES_EBU_3213: VideoColorPrimaries = VideoColorPrimaries::Bt601_625;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Smpte240,
    Hlg,
}

pub const TRANSFER_FUNC_BT2020: VideoTransferFunc = VideoTransferFunc::Bt709;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoChromaLocation {
    #[default]
    Undef,
    Left,
    Center,
    TopLeft,
    TopCenter,
    BottomLeft,
    BottomCenter,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoMultiviewMode {
    #[default]
    Mode2D,
    StereoSbs,
    StereoTb,
    StereoRow,
    StereoCol,
    StereoFrame,
    StereoCheckerboard,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoMasteringMeta {
    /// G, B, R / x, y in 0.00002 increments (value * 50000)
    pub primaries: [u16; 6],
    /// White point x, y in 0.00002 increments (value * 50000)
    pub white_point: [u16; 2],
    /// Max luminance in 0.0001 cd/m^2 increments (value * 10000)
    pub max_luminance: u32,
    /// Min luminance in 0.0001 cd/m^2 increments (value * 10000)
    pub min_luminance: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoContentLightLevel {
    pub max_cll: u16,
    pub max_fall: u16,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoDoviConfig {
    pub version_major: u8,
    pub version_minor: u8,
    pub profile: u8,
    pub level: u8,
    pub rpu_present: bool,
    pub el_present: bool,
    pub bl_present: bool,
    pub bl_signal_compatibility_id: u8,
    pub md_compression: u8,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub chroma_location: VideoChromaLocation,
    pub multiview_mode: VideoMultiviewMode,
    pub multiview_right_eye_first: bool,
    pub projection_mode: VideoProjectionMode,
    pub pose: VlcViewpoint,
    pub mastering: VideoMasteringMeta,
    pub lighting: VideoContentLightLevel,
    pub dovi: VideoDoviConfig,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u16,
    pub bitspersample: u32,
    pub blockalign: u32,
    pub channels: u8,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpuSubsFormat {
    pub original_frame_width: u32,
    pub original_frame_height: u32,
    pub palette: [u32; VIDEO_PALETTE_CLUT_COUNT],
    pub has_palette: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct SubsFormat {
    pub encoding: Option<String>,
    pub dvb_id: u32,
    pub spu: SpuSubsFormat,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub packetized: bool,
    pub language: Option<String>,
    pub description: Option<String>,
    pub extra: Vec<u8>,
    pub video: VideoFormat,
    pub audio: AudioFormat,
    pub subs: SubsFormat,
}

impl EsFormat {
    pub fn new(cat: EsCategory) -> Self {
        Self {
            cat,
            codec: VLC_CODEC_UNKNOWN,
            original_fourcc: VlcFourcc(0),
            bitrate: 0,
            profile: -1,
            level: -1,
            packetized: true,
            language: None,
            description: None,
            extra: Vec::new(),
            video: VideoFormat::default(),
            audio: AudioFormat::default(),
            subs: SubsFormat::default(),
        }
    }

    pub fn has_vpx_alpha(&self) -> bool {
        (self.level & 0x1000) != 0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CookPrivateTrackData {
    pub coded_frame_size: u32,
    pub sub_packet_h: u16,
    pub frame_size: u16,
    pub subpacket_size: u16,
    pub rate: u16,
    pub bitspersample: u16,
    pub channels: u16,
    pub subpacket_slots: usize,
}

impl CookPrivateTrackData {
    /// Parses `.ra` RealAudio private header (versions 4 and 5) matching `Cook_PrivateTrackData::Init`.
    pub fn parse(data: &[u8]) -> VlcResult<Self> {
        let mut r = ByteReader::new(data);
        r.skip(4)?; // fourcc ".ra\xfd"
        let version = r.get_be16()?;
        r.skip(2)?; // unknown1
        r.skip(12)?; // unknown2
        r.skip(2)?; // unknown3
        r.skip(2)?; // flavor
        let coded_frame_size = r.get_be32()?;
        r.skip(12)?; // unknown4[3]
        let sub_packet_h = r.get_be16()?;
        let frame_size = r.get_be16()?;
        let subpacket_size = r.get_be16()?;
        r.skip(2)?; // unknown5

        if subpacket_size == 0 {
            return Err(VlcError::InvalidArg("RealAudio subpacket_size is 0".into()));
        }

        let (rate, bitspersample, channels) = match version {
            4 => {
                let rate = r.get_be16()?;
                r.skip(2)?;
                let bps = r.get_be16()?;
                let ch = r.get_be16()?;
                (rate, bps, ch)
            }
            5 => {
                r.skip(4)?;
                r.skip(2)?;
                let rate = r.get_be16()?;
                r.skip(2)?;
                let bps = r.get_be16()?;
                let ch = r.get_be16()?;
                (rate, bps, ch)
            }
            _ => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported RealAudio private header version {version}"
                )));
            }
        };

        let subpacket_slots =
            (sub_packet_h as usize) * (frame_size as usize) / (subpacket_size as usize);

        Ok(Self {
            coded_frame_size,
            sub_packet_h,
            frame_size,
            subpacket_size,
            rate,
            bitspersample,
            channels,
            subpacket_slots,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MkvTrack {
    pub is_default: bool,
    pub is_enabled: bool,
    pub is_forced: bool,
    pub number: u32,
    pub uid: u64,
    pub extra_data: Vec<u8>,
    pub codec: String,
    pub dts_only: bool,
    pub pts_only: bool,
    pub no_duration: bool,
    pub default_duration: VlcTick,
    pub timecodescale: f32,
    pub last_dts: VlcTick,
    pub skip_until_fpos: u64,
    pub fmt: EsFormat,
    pub fps: f32,
    pub uncompressed_fourcc: VlcFourcc,
    pub original_rate: u32,
    pub chans_to_reorder: u8,
    pub chan_table: [u8; AOUT_CHAN_MAX],
    pub cook_data: Option<CookPrivateTrackData>,
    pub has_alpha: bool,
    pub str_codec_name: String,
    pub compression_type: i32,
    pub encoding_scope: u32,
    pub compression_data: Option<Vec<u8>>,
    pub seek_preroll: VlcTick,
    pub codec_delay: VlcTick,
}

impl MkvTrack {
    pub fn new(cat: EsCategory) -> Self {
        Self {
            is_default: true,
            is_enabled: true,
            is_forced: false,
            number: 0,
            uid: 0,
            extra_data: Vec::new(),
            codec: String::new(),
            dts_only: false,
            pts_only: false,
            no_duration: false,
            default_duration: 0,
            timecodescale: 1.0,
            last_dts: VLC_TICK_INVALID,
            skip_until_fpos: 0,
            fmt: EsFormat::new(cat),
            fps: 0.0,
            uncompressed_fourcc: VlcFourcc(0),
            original_rate: 0,
            chans_to_reorder: 0,
            chan_table: [0; AOUT_CHAN_MAX],
            cook_data: None,
            has_alpha: false,
            str_codec_name: String::new(),
            compression_type: MATROSKA_COMPRESSION_NONE,
            encoding_scope: MATROSKA_ENCODING_SCOPE_ALL_FRAMES,
            compression_data: None,
            seek_preroll: 0,
            codec_delay: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterCodecCmd {
    pub codec_id: u32,
    pub private_data: Vec<u8>,
    pub commands: Vec<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterItem {
    pub start_time: VlcTick,
    pub end_time: Option<VlcTick>,
    pub sub_chapters: Vec<ChapterItem>,
    pub segment_uid: Option<Vec<u8>>,
    pub segment_edition_uid: Option<Vec<u8>>,
    pub uid: u64,
    pub display_seekpoint: bool,
    pub user_display: bool,
    pub name: String,
    pub codecs: Vec<ChapterCodecCmd>,
}

impl Default for ChapterItem {
    fn default() -> Self {
        Self {
            start_time: 0,
            end_time: None,
            sub_chapters: Vec::new(),
            segment_uid: None,
            segment_edition_uid: None,
            uid: 0,
            display_seekpoint: true,
            user_display: false,
            name: String::new(),
            codecs: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChapterEdition {
    pub uid: u64,
    pub ordered: bool,
    pub is_default: bool,
    pub hidden: bool,
    pub sub_chapters: Vec<ChapterItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterTranslation {
    pub translated_id: Option<Vec<u8>>,
    pub codec_id: u32,
    pub editions: Vec<u64>,
}

impl Default for ChapterTranslation {
    fn default() -> Self {
        Self {
            translated_id: None,
            codec_id: u32::MAX,
            editions: Vec::new(),
        }
    }
}

impl ChapterTranslation {
    pub fn is_valid(&self) -> bool {
        self.translated_id.is_some() && self.codec_id != u32::MAX
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MkvAttachment {
    pub name: String,
    pub mime: String,
    pub description: Option<String>,
    pub data: Vec<u8>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SeekHeadItemKind {
    Cues,
    Info,
    Chapters,
    Tags,
    SeekHead,
    Tracks,
    Attachments,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SeekHeadEntry {
    pub kind: SeekHeadItemKind,
    pub global_position: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ClusterRecord {
    pub file_pos: u64,
    pub timecode: u64,
    pub global_timestamp_ns: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SegmentSeekerState {
    pub cluster_positions: Vec<i64>,
    pub clusters: Vec<ClusterRecord>,
}

impl SegmentSeekerState {
    pub fn add_cluster_position(&mut self, pos: i64) {
        if !self.cluster_positions.contains(&pos) {
            self.cluster_positions.push(pos);
        }
    }

    pub fn add_cluster(&mut self, cluster: ClusterRecord) {
        self.clusters.push(cluster);
    }
}

#[derive(Debug, Clone, Default)]
pub struct DemuxConfig {
    pub seekable: bool,
    pub use_chapter_codec: bool,
    pub use_ordered_chapters: bool,
}

impl DemuxConfig {
    pub fn new() -> Self {
        Self {
            seekable: true,
            use_chapter_codec: true,
            use_ordered_chapters: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MatroskaSegment {
    pub segment_data_offset: u64,
    pub timescale: u64,
    pub duration: VlcTick,
    pub mk_start_time: VlcTick,
    pub tracks: BTreeMap<u32, MkvTrack>,
    pub pcr_shift: VlcTick,
    pub seekhead_count: usize,
    pub seek_items: Vec<SeekHeadEntry>,
    pub seeker: SegmentSeekerState,
    pub segment_uid: Option<Vec<u8>>,
    pub prev_segment_uid: Option<Vec<u8>>,
    pub next_segment_uid: Option<Vec<u8>>,
    pub muxing_application: Option<String>,
    pub writing_application: Option<String>,
    pub title: Option<String>,
    pub stored_editions: Vec<ChapterEdition>,
    pub default_edition: usize,
    pub translations: Vec<ChapterTranslation>,
    pub families: Vec<Vec<u8>>,
    pub ref_external_segments: bool,
    pub stored_attachments: Vec<MkvAttachment>,
    pub meta: VlcMeta,
    pub config: DemuxConfig,
    pub logs: Vec<String>,
}

impl Default for MatroskaSegment {
    fn default() -> Self {
        Self::new(0, DemuxConfig::new())
    }
}

// ---------------------------------------------------------------------------
// Generic EBML Element Tree & Safe Binary EBML Reader
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum EbmlValue {
    Master(Vec<EbmlElement>),
    Uint(u64),
    Int(i64),
    Float(f64),
    String(String),
    Utf8(String),
    Binary(Vec<u8>),
    Date(i64),
    Void,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EbmlElement {
    pub id: u32,
    pub pos: u64,
    pub size: u64,
    pub value: EbmlValue,
}

impl EbmlElement {
    pub fn master(id: u32, children: Vec<EbmlElement>) -> Self {
        Self {
            id,
            pos: 0,
            size: 0,
            value: EbmlValue::Master(children),
        }
    }

    pub fn uint(id: u32, v: u64) -> Self {
        Self {
            id,
            pos: 0,
            size: 8,
            value: EbmlValue::Uint(v),
        }
    }

    pub fn float(id: u32, v: f64) -> Self {
        Self {
            id,
            pos: 0,
            size: 8,
            value: EbmlValue::Float(v),
        }
    }

    pub fn string(id: u32, s: impl Into<String>) -> Self {
        let s = s.into();
        let len = s.len() as u64;
        Self {
            id,
            pos: 0,
            size: len,
            value: EbmlValue::String(s),
        }
    }

    pub fn utf8(id: u32, s: impl Into<String>) -> Self {
        let s = s.into();
        let len = s.len() as u64;
        Self {
            id,
            pos: 0,
            size: len,
            value: EbmlValue::Utf8(s),
        }
    }

    pub fn binary(id: u32, data: Vec<u8>) -> Self {
        let len = data.len() as u64;
        Self {
            id,
            pos: 0,
            size: len,
            value: EbmlValue::Binary(data),
        }
    }

    pub fn as_master(&self) -> Option<&[EbmlElement]> {
        match &self.value {
            EbmlValue::Master(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_u64(&self) -> Option<u64> {
        match &self.value {
            EbmlValue::Uint(v) => Some(*v),
            EbmlValue::Int(v) if *v >= 0 => Some(*v as u64),
            EbmlValue::Binary(b) if b.len() <= 8 => Some(read_be_uint(b)),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match &self.value {
            EbmlValue::Int(v) => Some(*v),
            EbmlValue::Date(v) => Some(*v),
            EbmlValue::Uint(v) => i64::try_from(*v).ok(),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match &self.value {
            EbmlValue::Float(v) => Some(*v),
            EbmlValue::Uint(v) => Some(*v as f64),
            EbmlValue::Int(v) => Some(*v as f64),
            EbmlValue::Binary(b) => match b.len() {
                4 => Some(f32::from_be_bytes([b[0], b[1], b[2], b[3]]) as f64),
                8 => Some(f64::from_be_bytes([
                    b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
                ])),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match &self.value {
            EbmlValue::String(s) | EbmlValue::Utf8(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_bytes(&self) -> Option<&[u8]> {
        match &self.value {
            EbmlValue::Binary(b) => Some(b.as_slice()),
            EbmlValue::String(s) | EbmlValue::Utf8(s) => Some(s.as_bytes()),
            _ => None,
        }
    }

    pub fn find_child(&self, id: u32) -> Option<&EbmlElement> {
        self.as_master()?.iter().find(|c| c.id == id)
    }

    pub fn find_children(&self, id: u32) -> Vec<&EbmlElement> {
        match self.as_master() {
            Some(children) => children.iter().filter(|c| c.id == id).collect(),
            None => Vec::new(),
        }
    }
}

/// Reads an EBML VINT element ID (preserving the leading marker bit) from `buf`.
pub fn read_ebml_id(buf: &[u8]) -> VlcResult<(u32, usize)> {
    if buf.is_empty() {
        return Err(VlcError::Eof);
    }
    let first = buf[0];
    if first == 0 {
        return Err(VlcError::InvalidArg("invalid EBML ID leading zero".into()));
    }
    let len = first.leading_zeros() as usize + 1;
    if len > 4 {
        return Err(VlcError::InvalidArg(format!(
            "EBML ID length {len} exceeds 4 bytes"
        )));
    }
    if buf.len() < len {
        return Err(VlcError::Eof);
    }
    let mut id: u32 = 0;
    for &b in &buf[..len] {
        id = (id << 8) | (b as u32);
    }
    Ok((id, len))
}

/// Reads an EBML VINT data size (clearing the leading marker bit) from `buf`.
/// Returns `(Option<size>, bytes_consumed)` where `None` indicates unknown/infinite size.
pub fn read_ebml_size(buf: &[u8]) -> VlcResult<(Option<u64>, usize)> {
    if buf.is_empty() {
        return Err(VlcError::Eof);
    }
    let first = buf[0];
    if first == 0 {
        return Err(VlcError::InvalidArg("invalid EBML size leading zero".into()));
    }
    let len = first.leading_zeros() as usize + 1;
    if len > 8 {
        return Err(VlcError::InvalidArg("EBML size length exceeds 8".into()));
    }
    if buf.len() < len {
        return Err(VlcError::Eof);
    }
    let mask = 0xFFu8 >> len;
    let mut val = (first & mask) as u64;
    let mut all_ones = (first & mask) == mask;
    for &b in &buf[1..len] {
        val = (val << 8) | (b as u64);
        if b != 0xFF {
            all_ones = false;
        }
    }
    if all_ones {
        Ok((None, len))
    } else {
        Ok((Some(val), len))
    }
}

/// Converts a raw big-endian EBML ID byte slice (`KaxSeekID`) into `u32`.
pub fn ebml_id_from_bytes(bytes: &[u8]) -> Option<u32> {
    if bytes.is_empty() || bytes.len() > 4 {
        return None;
    }
    let mut v = 0u32;
    for &b in bytes {
        v = (v << 8) | (b as u32);
    }
    Some(v)
}

pub fn read_be_uint(bytes: &[u8]) -> u64 {
    let mut v = 0u64;
    for &b in bytes.iter().take(8) {
        v = (v << 8) | (b as u64);
    }
    v
}

pub fn read_be_float(bytes: &[u8]) -> Option<f64> {
    match bytes.len() {
        0 => Some(0.0),
        4 => Some(f32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f64),
        8 => Some(f64::from_be_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ])),
        _ => None,
    }
}

/// Decodes raw EBML child elements inside a master payload buffer.
pub fn parse_ebml_children(buf: &[u8], base_pos: u64, is_master_fn: fn(u32) -> bool) -> VlcResult<Vec<EbmlElement>> {
    let mut out = Vec::new();
    let mut offset = 0usize;
    while offset < buf.len() {
        let (id, id_len) = read_ebml_id(&buf[offset..])?;
        let (size_opt, sz_len) = read_ebml_size(&buf[offset + id_len..])?;
        let hdr_len = id_len + sz_len;
        let payload_start = offset + hdr_len;
        let payload_size = match size_opt {
            Some(s) => s as usize,
            None => buf.len() - payload_start,
        };
        let payload_end = payload_start.saturating_add(payload_size).min(buf.len());
        let payload = &buf[payload_start..payload_end];

        let value = if id == ebml_id::VOID {
            EbmlValue::Void
        } else if is_master_fn(id) {
            let children = parse_ebml_children(payload, base_pos + payload_start as u64, is_master_fn)?;
            EbmlValue::Master(children)
        } else {
            EbmlValue::Binary(payload.to_vec())
        };

        out.push(EbmlElement {
            id,
            pos: base_pos + offset as u64,
            size: (payload_end - payload_start) as u64,
            value,
        });
        offset = payload_end;
    }
    Ok(out)
}

pub fn is_known_matroska_master(id: u32) -> bool {
    matches!(
        id,
        ebml_id::SEEK_HEAD
            | ebml_id::SEEK
            | ebml_id::INFO
            | ebml_id::CHAPTER_TRANSLATE
            | ebml_id::CLUSTER
            | ebml_id::TRACKS
            | ebml_id::TRACK_ENTRY
            | ebml_id::BLOCK_ADDITION_MAPPING
            | ebml_id::CONTENT_ENCODINGS
            | ebml_id::CONTENT_ENCODING
            | ebml_id::CONTENT_COMPRESSION
            | ebml_id::TRACK_VIDEO
            | ebml_id::VIDEO_COLOUR
            | ebml_id::VIDEO_COLOUR_MASTER_META
            | ebml_id::VIDEO_PROJECTION
            | ebml_id::TRACK_AUDIO
            | ebml_id::ATTACHMENTS
            | ebml_id::ATTACHED
            | ebml_id::CHAPTERS
            | ebml_id::EDITION_ENTRY
            | ebml_id::CHAPTER_ATOM
            | ebml_id::CHAPTER_DISPLAY
            | ebml_id::CHAPTER_PROCESS
    )
}

// ---------------------------------------------------------------------------
// Low-level Binary & Helper Utilities
// ---------------------------------------------------------------------------

struct ByteReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> ByteReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn skip(&mut self, bytes: usize) -> VlcResult<()> {
        if self.pos.saturating_add(bytes) > self.data.len() {
            return Err(VlcError::Eof);
        }
        self.pos += bytes;
        Ok(())
    }

    fn get_be16(&mut self) -> VlcResult<u16> {
        if self.pos + 2 > self.data.len() {
            return Err(VlcError::Eof);
        }
        let v = u16::from_be_bytes([self.data[self.pos], self.data[self.pos + 1]]);
        self.pos += 2;
        Ok(v)
    }

    fn get_be32(&mut self) -> VlcResult<u32> {
        if self.pos + 4 > self.data.len() {
            return Err(VlcError::Eof);
        }
        let v = u32::from_be_bytes([
            self.data[self.pos],
            self.data[self.pos + 1],
            self.data[self.pos + 2],
            self.data[self.pos + 3],
        ]);
        self.pos += 4;
        Ok(v)
    }
}

#[inline]
pub fn get_fourcc(p: &[u8]) -> Option<VlcFourcc> {
    if p.len() < 4 {
        None
    } else {
        Some(VlcFourcc::from_bytes([p[0], p[1], p[2], p[3]]))
    }
}

#[inline]
fn get_wle(p: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([p[off], p[off + 1]])
}

#[inline]
fn get_dwle(p: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([p[off], p[off + 1], p[off + 2], p[off + 3]])
}

#[inline]
fn get_wbe(p: &[u8], off: usize) -> u16 {
    u16::from_be_bytes([p[off], p[off + 1]])
}

#[inline]
pub fn vlc_tick_from_ns(ns: u64) -> VlcTick {
    (ns / 1_000) as VlcTick
}

#[inline]
pub fn vlc_tick_from_f64_ns(ns: f64) -> VlcTick {
    if !ns.is_finite() || ns < 0.0 {
        VLC_TICK_INVALID
    } else {
        (ns / 1_000.0) as VlcTick
    }
}

/// Rational reduction mirroring VLC `vlc_ureduce`.
pub fn vlc_ureduce(num: u64, den: u64, max: u64) -> (u32, u32) {
    if num == 0 && den == 0 {
        return (0, 0);
    }
    if num == 0 {
        return (0, 1);
    }
    if den == 0 {
        return (1, 0);
    }
    let mut a = num;
    let mut b = den;
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    let mut r_num = num / a;
    let mut r_den = den / a;

    if max > 0 && (r_num > max || r_den > max) {
        let (mut p0, mut q0, mut p1, mut q1) = (0u64, 1u64, 1u64, 0u64);
        let mut x = r_num;
        let mut y = r_den;
        while y != 0 {
            let k = x / y;
            let next_p = p0.saturating_add(k.saturating_mul(p1));
            let next_q = q0.saturating_add(k.saturating_mul(q1));
            if next_p > max || next_q > max {
                let k_max = ((max - p0) / p1.max(1)).min((max - q0) / q1.max(1));
                let cand_p = p0 + k_max * p1;
                let cand_q = q0 + k_max * q1;
                if cand_q > 0 && (cand_p > 0 || p1 == 0) {
                    r_num = cand_p;
                    r_den = cand_q;
                } else {
                    r_num = p1;
                    r_den = q1;
                }
                return (r_num as u32, r_den as u32);
            }
            p0 = p1;
            q0 = q1;
            p1 = next_p;
            q1 = next_q;
            let rem = x % y;
            x = y;
            y = rem;
        }
        r_num = p1;
        r_den = q1;
    }

    (
        r_num.min(u32::MAX as u64) as u32,
        r_den.min(u32::MAX as u64) as u32,
    )
}

/// `fill_extra_data_alac`: Prepends 12-byte ALAC magic cookie atom header.
pub fn fill_extra_data_alac(tk: &mut MkvTrack) {
    if tk.extra_data.is_empty() {
        return;
    }
    let extra_len = tk.extra_data.len() as u32;
    let total_len = extra_len + 12;
    let mut out = Vec::with_capacity(total_len as usize);
    out.extend_from_slice(&total_len.to_be_bytes());
    out.extend_from_slice(b"alac");
    out.extend_from_slice(&extra_len.to_be_bytes());
    out.extend_from_slice(&tk.extra_data);
    tk.fmt.extra = out;
}

/// `fill_extra_data`: Copies `tk.extra_data[offset..]` into `tk.fmt.extra`.
pub fn fill_extra_data(tk: &mut MkvTrack, offset: usize) {
    if tk.extra_data.len() <= offset {
        return;
    }
    tk.fmt.extra = tk.extra_data[offset..].to_vec();
}

/// Packs Xiph-style headers (`xiph_PackHeaders` from `xiph.h`).
pub fn xiph_pack_headers(packets: &[&[u8]]) -> VlcResult<Vec<u8>> {
    let packet_count = packets.len();
    if packet_count == 0 || packet_count > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::InvalidArg("invalid xiph packet count".into()));
    }

    let mut payload_size = 0usize;
    let mut header_size = 1usize;
    for (i, pkt) in packets.iter().enumerate() {
        payload_size += pkt.len();
        if i < packet_count - 1 {
            header_size += 1 + pkt.len() / 255;
        }
    }

    let mut out = Vec::with_capacity(header_size + payload_size);
    out.push((packet_count - 1) as u8);
    for pkt in &packets[..packet_count - 1] {
        let mut t = pkt.len();
        loop {
            if t >= 255 {
                out.push(255);
                t -= 255;
            } else {
                out.push(t as u8);
                break;
            }
        }
    }
    for pkt in packets {
        out.extend_from_slice(pkt);
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// ISO/IEC 23001-8 Color Tables (from iso_color_tables.h & vlc_colors.c)
// ---------------------------------------------------------------------------

pub fn iso_23001_transfer_to_vlc(iso_transfer: u8) -> VideoTransferFunc {
    match iso_transfer {
        1 => VideoTransferFunc::Bt709,
        4 => VideoTransferFunc::Bt470M,
        5 => VideoTransferFunc::Bt470Bg,
        6 => VideoTransferFunc::Bt709, // BT.601 maps to BT.709 in VLC
        7 => VideoTransferFunc::Smpte240,
        8 => VideoTransferFunc::Linear,
        13 => VideoTransferFunc::Srgb,
        14 | 15 => TRANSFER_FUNC_BT2020,
        16 => VideoTransferFunc::SmpteSt2084,
        18 => VideoTransferFunc::Hlg,
        _ => VideoTransferFunc::Undef,
    }
}

pub fn iso_23001_primaries_to_vlc(iso_primaries: u8) -> VideoColorPrimaries {
    match iso_primaries {
        1 => VideoColorPrimaries::Bt709,
        4 => COLOR_PRIMARIES_BT470_M,
        5 => COLOR_PRIMARIES_BT470_BG,
        6 => COLOR_PRIMARIES_SMTPE_170,
        7 => COLOR_PRIMARIES_SMTPE_240,
        9 => VideoColorPrimaries::Bt2020,
        12 => VideoColorPrimaries::DciP3,
        22 => COLOR_PRIMARIES_EBU_3213,
        _ => VideoColorPrimaries::Undef,
    }
}

pub fn iso_23001_matrix_coeffs_to_vlc(iso_coefs: u8) -> VideoColorSpace {
    match iso_coefs {
        1 => VideoColorSpace::Bt709,
        5 | 6 => VideoColorSpace::Bt601,
        9 | 10 => VideoColorSpace::Bt2020,
        _ => VideoColorSpace::Undef,
    }
}

// ---------------------------------------------------------------------------
// VobSub Parsing (from vobsub.h)
// ---------------------------------------------------------------------------

pub fn vobsub_palette_argb2ayvu(src: &[u32; VIDEO_PALETTE_CLUT_COUNT]) -> [u32; VIDEO_PALETTE_CLUT_COUNT] {
    let mut dst = [0u32; VIDEO_PALETTE_CLUT_COUNT];
    for i in 0..VIDEO_PALETTE_CLUT_COUNT {
        let r = ((src[i] >> 16) & 0xff) as i32;
        let g = ((src[i] >> 8) & 0xff) as i32;
        let b = (src[i] & 0xff) as i32;
        let y = (((r * 2104 + g * 4130 + b * 802 + 4096 + 131_072).abs() >> 13).min(235)) as u32;
        let u = (((r * -1214 + g * -2384 + b * 3598 + 4096 + 1_048_576).abs() >> 13).min(240)) as u32;
        let v = (((r * 3598 + g * -3013 + b * -585 + 4096 + 1_048_576).abs() >> 13).min(240)) as u32;
        dst[i] = ((y & 0xff) << 16) | ((v & 0xff) << 8) | (u & 0xff);
    }
    dst
}

pub fn vobsub_extra_parse(subs: &mut SubsFormat, data: &[u8]) {
    let text = String::from_utf8_lossy(data);

    if let Some(pos) = text.find("size:") {
        let rest = text[pos + 5..].trim_start();
        let token = rest.split_whitespace().next().unwrap_or("");
        if let Some((w_str, h_str)) = token.split_once('x') {
            if let (Ok(w), Ok(h)) = (w_str.parse::<u32>(), h_str.parse::<u32>()) {
                subs.spu.original_frame_width = w;
                subs.spu.original_frame_height = h;
            }
        }
    }

    if let Some(pos) = text.find("palette:") {
        let rest = &text[pos + 8..];
        let line = rest.lines().next().unwrap_or(rest);
        let mut parsed = [0u32; VIDEO_PALETTE_CLUT_COUNT];
        let mut count = 0usize;
        for part in line.split(',') {
            if count >= VIDEO_PALETTE_CLUT_COUNT {
                break;
            }
            let hex_str = part.trim().trim_start_matches("0x").trim_start_matches("0X");
            if let Ok(val) = u32::from_str_radix(hex_str, 16) {
                parsed[count] = val;
                count += 1;
            } else {
                break;
            }
        }
        if count == VIDEO_PALETTE_CLUT_COUNT {
            subs.spu.palette = vobsub_palette_argb2ayvu(&parsed);
            subs.spu.has_palette = true;
        }
    }
}

// ---------------------------------------------------------------------------
// WAVEFORMATEX / WAVEFORMATEXTENSIBLE / Channel Mask Helpers
// ---------------------------------------------------------------------------

pub const WFX_REMAPPING: [(u32, u16); 15] = [
    (WAVE_SPEAKER_FRONT_LEFT, AOUT_CHAN_LEFT),
    (WAVE_SPEAKER_FRONT_RIGHT, AOUT_CHAN_RIGHT),
    (WAVE_SPEAKER_FRONT_CENTER, AOUT_CHAN_CENTER),
    (WAVE_SPEAKER_LOW_FREQUENCY, AOUT_CHAN_LFE),
    (WAVE_SPEAKER_BACK_LEFT, AOUT_CHAN_REARLEFT),
    (WAVE_SPEAKER_BACK_RIGHT, AOUT_CHAN_REARRIGHT),
    (WAVE_SPEAKER_FRONT_LEFT_OF_CENTER, AOUT_CHAN_FRONT_LEFT_CENTER),
    (WAVE_SPEAKER_FRONT_RIGHT_OF_CENTER, AOUT_CHAN_FRONT_RIGHT_CENTER),
    (WAVE_SPEAKER_BACK_CENTER, AOUT_CHAN_REARCENTER),
    (WAVE_SPEAKER_SIDE_LEFT, AOUT_CHAN_MIDDLELEFT),
    (WAVE_SPEAKER_SIDE_RIGHT, AOUT_CHAN_MIDDLERIGHT),
    (WAVE_SPEAKER_TOP_CENTER, AOUT_CHAN_TOP_CENTER),
    (WAVE_SPEAKER_TOP_FRONT_LEFT, AOUT_CHAN_TOP_FRONT_LEFT),
    (WAVE_SPEAKER_TOP_FRONT_CENTER, AOUT_CHAN_TOP_FRONT_CENTER),
    (WAVE_SPEAKER_TOP_FRONT_RIGHT, AOUT_CHAN_TOP_FRONT_RIGHT),
];

pub const VLC_WAVE_CHANNEL_ORDER: [u16; 15] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_FRONT_LEFT_CENTER,
    AOUT_CHAN_FRONT_RIGHT_CENTER,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_TOP_CENTER,
    AOUT_CHAN_TOP_FRONT_LEFT,
    AOUT_CHAN_TOP_FRONT_CENTER,
    AOUT_CHAN_TOP_FRONT_RIGHT,
];

pub const VLC_CHAN_ORDER_INTERNAL: [u16; 15] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_FRONT_LEFT_CENTER,
    AOUT_CHAN_FRONT_RIGHT_CENTER,
    AOUT_CHAN_TOP_CENTER,
    AOUT_CHAN_TOP_FRONT_LEFT,
    AOUT_CHAN_TOP_FRONT_CENTER,
    AOUT_CHAN_TOP_FRONT_RIGHT,
];

pub fn get_channel_mask(wfext_cm: &mut u32, channels: u32) -> (u16, u32) {
    let mut channel_mask = 0u16;
    let mut matched = 0u32;
    for &(wav_ch, vlc_ch) in &WFX_REMAPPING {
        if matched >= channels {
            break;
        }
        if (*wfext_cm & wav_ch) != 0 {
            matched += 1;
            *wfext_cm &= !wav_ch;
            channel_mask |= vlc_ch;
        }
    }
    (channel_mask, matched)
}

pub fn aout_check_channel_reorder(
    chans_in: &[u16],
    chans_out: Option<&[u16]>,
    mask: u16,
    table: &mut [u8; AOUT_CHAN_MAX],
) -> u8 {
    let out_order = chans_out.unwrap_or(&VLC_CHAN_ORDER_INTERNAL);
    let mut in_positions = Vec::new();
    for &ch in chans_in {
        if (mask & ch) != 0 {
            in_positions.push(ch);
        }
    }
    let mut out_positions = Vec::new();
    for &ch in out_order {
        if (mask & ch) != 0 {
            out_positions.push(ch);
        }
    }
    let mut need_reorder = false;
    for (out_idx, &ch) in out_positions.iter().enumerate() {
        if out_idx >= AOUT_CHAN_MAX {
            break;
        }
        if let Some(in_idx) = in_positions.iter().position(|&c| c == ch) {
            table[out_idx] = in_idx as u8;
            if in_idx != out_idx {
                need_reorder = true;
            }
        }
    }
    if need_reorder {
        out_positions.len().min(AOUT_CHAN_MAX) as u8
    } else {
        0
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct Guid {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

impl Guid {
    fn from_le_bytes(b: &[u8]) -> Option<Self> {
        if b.len() < 16 {
            return None;
        }
        Some(Self {
            data1: get_dwle(b, 0),
            data2: get_wle(b, 4),
            data3: get_wle(b, 6),
            data4: [b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]],
        })
    }

    fn eq_base(&self, other: &Self) -> bool {
        self.data2 == other.data2 && self.data3 == other.data3 && self.data4 == other.data4
    }
}

const VLC_WAVEFORMATEX_GUIDBASE: Guid = Guid {
    data1: 0x0000_0000,
    data2: 0x0000,
    data3: 0x0010,
    data4: [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
};

const SUBFORMAT_TABLE: &[(Guid, VlcFourcc)] = &[
    (
        Guid {
            data1: 0x0000_0001,
            data2: 0x0721,
            data3: 0x11D3,
            data4: [0x86, 0x44, 0xC8, 0xC1, 0xCA, 0x00, 0x00, 0x00],
        },
        VLC_CODEC_ARAW,
    ),
    (
        Guid {
            data1: 0x0000_0003,
            data2: 0x0721,
            data3: 0x11D3,
            data4: [0x86, 0x44, 0xC8, 0xC1, 0xCA, 0x00, 0x00, 0x00],
        },
        VLC_CODEC_AFLT,
    ),
    (
        Guid {
            data1: 0xE923_AABF,
            data2: 0xCB58,
            data3: 0x4471,
            data4: [0xA1, 0x19, 0xFF, 0xFA, 0x01, 0xE4, 0xCE, 0x62],
        },
        VLC_CODEC_ATRAC3P,
    ),
    (
        Guid {
            data1: 0x38FA_C13A,
            data2: 0x1D81,
            data3: 0x6143,
            data4: [0xA4, 0x0D, 0xCE, 0x53, 0xCA, 0x60, 0x7C, 0xD1],
        },
        VLC_CODEC_DFPWM,
    ),
];

pub fn wf_tag_to_fourcc(tag: u16) -> VlcFourcc {
    match tag {
        WAVE_FORMAT_PCM => VLC_CODEC_ARAW,
        WAVE_FORMAT_ADPCM => VLC_CODEC_ADPCM_MS,
        WAVE_FORMAT_IEEE_FLOAT => VLC_CODEC_AFLT,
        WAVE_FORMAT_ALAW => VLC_CODEC_ALAW,
        WAVE_FORMAT_MULAW => VLC_CODEC_MULAW,
        WAVE_FORMAT_IMA_ADPCM => VLC_CODEC_ADPCM_IMA_WAV,
        WAVE_FORMAT_CREATIVE_ADPCM => VLC_CODEC_ADPCM_CREATIVE,
        WAVE_FORMAT_YAMAHA_ADPCM => VLC_CODEC_ADPCM_YAMAHA,
        WAVE_FORMAT_TRUESPEECH => VLC_CODEC_TRUESPEECH,
        WAVE_FORMAT_GSM610 | WAVE_FORMAT_MSNAUDIO => VLC_CODEC_GSM_MS,
        WAVE_FORMAT_SHARP_G726 | WAVE_FORMAT_G726_ADPCM => VLC_CODEC_ADPCM_G726,
        WAVE_FORMAT_G723_1 | WAVE_FORMAT_MSG723 | WAVE_FORMAT_VIVOG723 => VLC_CODEC_G723_1,
        WAVE_FORMAT_MPEGLAYER3 => VLC_CODEC_MP3,
        WAVE_FORMAT_MPEG => VLC_CODEC_MPGA,
        WAVE_FORMAT_AMR_NARROWBAND
        | WAVE_FORMAT_AMR_NB
        | WAVE_FORMAT_AMR_NB_2
        | WAVE_FORMAT_GSM_AMR_FIXED
        | WAVE_FORMAT_GSM_AMR => VLC_CODEC_AMR_NB,
        WAVE_FORMAT_AMR_WIDEBAND | WAVE_FORMAT_AMR_WB => VLC_CODEC_AMR_WB,
        WAVE_FORMAT_SIPRO => VLC_CODEC_SIPR,
        WAVE_FORMAT_A52 => VLC_CODEC_A52,
        WAVE_FORMAT_WMA1 => VLC_CODEC_WMA1,
        WAVE_FORMAT_WMA2 => VLC_CODEC_WMA2,
        WAVE_FORMAT_WMAP => VLC_CODEC_WMAP,
        WAVE_FORMAT_WMAL => VLC_CODEC_WMAL,
        WAVE_FORMAT_WMAS => VLC_CODEC_WMAS,
        WAVE_FORMAT_ATRAC3 | WAVE_FORMAT_SONY_ATRAC3 => VLC_CODEC_ATRAC3,
        WAVE_FORMAT_DK3 => VLC_CODEC_ADPCM_DK3,
        WAVE_FORMAT_DK4 => VLC_CODEC_ADPCM_DK4,
        WAVE_FORMAT_DTSINC_DTS | WAVE_FORMAT_DTS => VLC_CODEC_DTS,
        WAVE_FORMAT_DIVIO_AAC
        | WAVE_FORMAT_AAC
        | WAVE_FORMAT_QNAP_ADTS
        | WAVE_FORMAT_AAC_ADTS
        | WAVE_FORMAT_AAC_2
        | WAVE_FORMAT_AAC_MS
        | WAVE_FORMAT_AAC_LATM
        | WAVE_FORMAT_HEAAC
        | WAVE_FORMAT_AVCODEC_AAC => VLC_CODEC_MP4A,
        WAVE_FORMAT_ALAC => VLC_CODEC_ALAC,
        WAVE_FORMAT_OPUS => VLC_CODEC_OPUS,
        WAVE_FORMAT_VORBIS => VLC_CODEC_VORBIS,
        WAVE_FORMAT_VORB_1 => VlcFourcc::from_bytes(*b"vor1"),
        WAVE_FORMAT_VORB_1PLUS => VlcFourcc::from_bytes(*b"vo1+"),
        WAVE_FORMAT_VORB_2 => VlcFourcc::from_bytes(*b"vor2"),
        WAVE_FORMAT_VORB_2PLUS => VlcFourcc::from_bytes(*b"vo2+"),
        WAVE_FORMAT_VORB_3 => VlcFourcc::from_bytes(*b"vor3"),
        WAVE_FORMAT_VORB_3PLUS => VlcFourcc::from_bytes(*b"vo3+"),
        WAVE_FORMAT_SPEEX => VLC_CODEC_SPEEX,
        WAVE_FORMAT_FLAC => VLC_CODEC_FLAC,
        WAVE_FORMAT_ULEAD_DV_AUDIO_NTSC => VLC_CODEC_ULEAD_DV_AUDIO_NTSC,
        WAVE_FORMAT_ULEAD_DV_AUDIO_PAL => VLC_CODEC_ULEAD_DV_AUDIO_PAL,
        WAVE_FORMAT_IMC => VLC_CODEC_IMC,
        WAVE_FORMAT_INDEO_AUDIO => VLC_CODEC_INDEO_AUDIO,
        WAVE_FORMAT_VOXWARE_RT29 => VLC_CODEC_METASOUND,
        WAVE_FORMAT_ON2_AVC | WAVE_FORMAT_ON2_AVC_2 => VLC_CODEC_ON2AVC,
        _ => VLC_CODEC_UNKNOWN,
    }
}

fn sf_tag_to_fourcc(guid: &Guid) -> VlcFourcc {
    for (g, fcc) in SUBFORMAT_TABLE {
        if g == guid {
            return *fcc;
        }
    }
    if guid.eq_base(&VLC_WAVEFORMATEX_GUIDBASE) {
        return wf_tag_to_fourcc((guid.data1 & 0xFFFF) as u16);
    }
    VLC_CODEC_UNKNOWN
}

pub fn vlc_fourcc_get_codec_audio(fourcc: VlcFourcc, bitspersample: u32) -> VlcFourcc {
    if fourcc == VLC_CODEC_ARAW {
        match bitspersample {
            8 => VLC_CODEC_S8,
            16 => VLC_CODEC_S16L,
            24 => VLC_CODEC_S24L,
            32 => VLC_CODEC_S32L,
            _ => fourcc,
        }
    } else if fourcc == VLC_CODEC_AFLT {
        match bitspersample {
            32 => VLC_CODEC_F32L,
            64 => VLC_CODEC_F64L,
            _ => fourcc,
        }
    } else {
        fourcc
    }
}

fn is_prores_fourcc(fcc: VlcFourcc) -> bool {
    matches!(
        &fcc.to_bytes(),
        b"apch" | b"apcn" | b"apcs" | b"apco" | b"ap4h" | b"ap4x"
    )
}

fn is_known_uncompressed_video(fcc: VlcFourcc) -> bool {
    matches!(
        &fcc.to_bytes(),
        b"RV24"
            | b"RV32"
            | b"RGB2"
            | b"RGBA"
            | b"BGRA"
            | b"ARGB"
            | b"I420"
            | b"IYUV"
            | b"YV12"
            | b"NV12"
            | b"NV21"
            | b"YUY2"
            | b"UYVY"
            | b"YVYU"
            | b"I422"
            | b"I444"
            | b"GREY"
            | b"Y800"
    )
}

fn is_known_iso639(lang: &str) -> bool {
    matches!(
        lang,
        "eng"
            | "en"
            | "und"
            | "fre"
            | "fra"
            | "fr"
            | "deu"
            | "ger"
            | "de"
            | "spa"
            | "es"
            | "ita"
            | "it"
            | "jpn"
            | "ja"
            | "zho"
            | "chi"
            | "zh"
            | "kor"
            | "ko"
            | "rus"
            | "ru"
            | "por"
            | "pt"
            | "ara"
            | "ar"
            | "hin"
            | "hi"
            | "nld"
            | "dut"
            | "nl"
            | "pol"
            | "pl"
            | "swe"
            | "sv"
            | "nor"
            | "no"
            | "dan"
            | "da"
            | "fin"
            | "fi"
            | "tur"
            | "tr"
            | "heb"
            | "he"
            | "tha"
            | "th"
            | "vie"
            | "vi"
            | "ces"
            | "cze"
            | "cs"
            | "ell"
            | "gre"
            | "el"
    )
}

/// Formats a UTC Unix epoch seconds timestamp as `"%a %b %d %H:%M:%S %Y"`.
pub fn format_utc_epoch(epoch_secs: i64) -> String {
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = epoch_secs.div_euclid(86_400);
    let rem = epoch_secs.rem_euclid(86_400);
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let sec = rem % 60;
    let dow = days.rem_euclid(7) as usize;

    // Civil-from-days algorithm (Howard Hinnant)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    format!(
        "{} {} {:02} {:02}:{:02}:{:02} {}",
        DAYS[dow],
        MONTHS[(m - 1) as usize],
        d,
        hour,
        min,
        sec,
        year
    )
}

// ---------------------------------------------------------------------------
// MatroskaSegment Parsing Methods
// ---------------------------------------------------------------------------

impl MatroskaSegment {
    pub fn new(segment_data_offset: u64, config: DemuxConfig) -> Self {
        Self {
            segment_data_offset,
            timescale: MKVD_TIMECODESCALE,
            duration: VLC_TICK_INVALID,
            mk_start_time: 0,
            tracks: BTreeMap::new(),
            pcr_shift: 0,
            seekhead_count: 0,
            seek_items: Vec::new(),
            seeker: SegmentSeekerState::default(),
            segment_uid: None,
            prev_segment_uid: None,
            next_segment_uid: None,
            muxing_application: None,
            writing_application: None,
            title: None,
            stored_editions: Vec::new(),
            default_edition: 0,
            translations: Vec::new(),
            families: Vec::new(),
            ref_external_segments: false,
            stored_attachments: Vec::new(),
            meta: VlcMeta::new(),
            config,
            logs: Vec::new(),
        }
    }

    fn log(&mut self, msg: impl Into<String>) {
        self.logs.push(msg.into());
    }

    fn load_seek_head_item(&mut self, kind: SeekHeadItemKind, global_position: i64) {
        self.seek_items.push(SeekHeadEntry {
            kind,
            global_position,
        });
    }

    /// Port of `matroska_segment_c::ParseSeekHead`.
    pub fn parse_seek_head(&mut self, seekhead: &EbmlElement) {
        self.seekhead_count += 1;
        if !self.config.seekable {
            return;
        }
        let Some(children) = seekhead.as_master() else {
            return;
        };

        for el in children {
            if el.id == ebml_id::SEEK {
                let mut target_id = ebml_id::VOID;
                let mut global_pos: i64 = -1;

                if let Some(seek_children) = el.as_master() {
                    for sub in seek_children {
                        if sub.id == ebml_id::SEEK_ID {
                            if let Some(bytes) = sub.as_bytes() {
                                if let Some(parsed_id) = ebml_id_from_bytes(bytes) {
                                    target_id = parsed_id;
                                }
                            }
                        } else if sub.id == ebml_id::SEEK_POSITION {
                            if let Some(rel_pos) = sub.as_u64() {
                                let abs = self.segment_data_offset.saturating_add(rel_pos);
                                global_pos = abs.min(i64::MAX as u64) as i64;
                            }
                        } else if sub.id != ebml_id::VOID && sub.id != ebml_id::CRC32 {
                            self.log(format!("Unknown Seek child (0x{:X})", sub.id));
                        }
                    }
                }

                if global_pos >= 0 {
                    match target_id {
                        ebml_id::CLUSTER => self.seeker.add_cluster_position(global_pos),
                        ebml_id::CUES => {
                            self.log(format!("cues at {global_pos}"));
                            self.load_seek_head_item(SeekHeadItemKind::Cues, global_pos);
                        }
                        ebml_id::INFO => {
                            self.log(format!("info at {global_pos}"));
                            self.load_seek_head_item(SeekHeadItemKind::Info, global_pos);
                        }
                        ebml_id::CHAPTERS => {
                            self.log(format!("chapters at {global_pos}"));
                            self.load_seek_head_item(SeekHeadItemKind::Chapters, global_pos);
                        }
                        ebml_id::TAGS => {
                            self.log(format!("tags at {global_pos}"));
                            self.load_seek_head_item(SeekHeadItemKind::Tags, global_pos);
                        }
                        ebml_id::SEEK_HEAD => {
                            self.log(format!("chained seekhead at {global_pos}"));
                            self.load_seek_head_item(SeekHeadItemKind::SeekHead, global_pos);
                        }
                        ebml_id::TRACKS => {
                            self.log(format!("tracks at {global_pos}"));
                            self.load_seek_head_item(SeekHeadItemKind::Tracks, global_pos);
                        }
                        ebml_id::ATTACHMENTS => {
                            self.log(format!("attachments at {global_pos}"));
                            self.load_seek_head_item(SeekHeadItemKind::Attachments, global_pos);
                        }
                        _ => {}
                    }
                }
            } else if el.id != ebml_id::VOID && el.id != ebml_id::CRC32 {
                self.log(format!("ParseSeekHead Unknown (0x{:X})", el.id));
            }
        }
    }

    /// Port of `matroska_segment_c::ParseTracks`.
    pub fn parse_tracks(&mut self, tracks_el: &EbmlElement) {
        let Some(children) = tracks_el.as_master() else {
            return;
        };
        for el in children {
            if el.id == ebml_id::TRACK_ENTRY {
                self.parse_track_entry(el);
            } else if el.id != ebml_id::VOID {
                self.log(format!("Unknown Tracks child (0x{:X})", el.id));
            }
        }
        for tk in self.tracks.values() {
            self.pcr_shift = self.pcr_shift.max(tk.codec_delay);
        }
    }

    /// Port of `matroska_segment_c::ParseTrackEntry`.
    pub fn parse_track_entry(&mut self, entry: &EbmlElement) {
        let Some(children) = entry.as_master() else {
            return;
        };

        let ttype = entry
            .find_child(ebml_id::TRACK_TYPE)
            .and_then(|e| e.as_u64())
            .map(|v| v as u8)
            .unwrap_or(0);

        let es_cat = match ttype {
            TRACK_TYPE_AUDIO => EsCategory::Audio,
            TRACK_TYPE_VIDEO => EsCategory::Video,
            TRACK_TYPE_SUBTITLE | TRACK_TYPE_BUTTONS => EsCategory::Spu,
            _ => EsCategory::Unknown,
        };

        let mut track = MkvTrack::new(es_cat);
        let mut capture = TrackMetaCapture {
            tk: &mut track,
            supported: true,
            lang: "eng".to_string(),
            lang_is_ietf: false,
            video_info: TrackVideoInfo::default(),
            pose_yaw: 0.0,
            pose_pitch: 0.0,
            pose_roll: 0.0,
            logs: Vec::new(),
        };

        capture.dispatch_track_children(children);

        for msg in capture.logs {
            self.logs.push(msg);
        }
        let supported = capture.supported;
        let lang = capture.lang;
        let pose_yaw = capture.pose_yaw;
        let pose_pitch = capture.pose_pitch;
        let pose_roll = capture.pose_roll;

        if track.number == 0 {
            self.log("Missing KaxTrackNumber, discarding track!");
            return;
        }

        if !supported {
            self.log(format!("Track Entry {} not supported", track.number));
            return;
        }

        if !is_known_iso639(&lang) {
            self.log(format!("Unknown language '{lang}'!"));
        }
        track.fmt.language = Some(lang);
        track.fmt.video.pose = VlcViewpoint {
            yaw: pose_yaw,
            pitch: pose_pitch,
            roll: pose_roll,
            fov: 80.0,
        };

        if (track.compression_type == MATROSKA_COMPRESSION_ZLIB
            || track.compression_type == MATROSKA_COMPRESSION_LZOX)
            && (track.encoding_scope & MATROSKA_ENCODING_SCOPE_PRIVATE) != 0
            && !track.extra_data.is_empty()
        {
            self.log(format!(
                "Track {} compressed private data (algo {}) requires external decompressor",
                track.number, track.compression_type
            ));
            return;
        }

        if track.compression_type == MATROSKA_COMPRESSION_HEADER && track.compression_data.is_none()
        {
            self.log(format!(
                "Track {} header compression missing header data",
                track.number
            ));
            return;
        }

        if !self.track_init(&mut track) {
            self.log(format!("Couldn't init track {}", track.number));
            return;
        }

        self.tracks.insert(track.number, track);
    }

    /// Port of `matroska_segment_c::ParseInfo`.
    pub fn parse_info(&mut self, info: &EbmlElement) {
        let Some(children) = info.as_master() else {
            return;
        };
        let mut f_duration: f64 = -1.0;

        for el in children {
            match el.id {
                ebml_id::SEGMENT_UID => {
                    if self.segment_uid.is_none() {
                        if let Some(b) = el.as_bytes() {
                            self.segment_uid = Some(b.to_vec());
                        }
                    }
                }
                ebml_id::PREV_UID => {
                    if self.prev_segment_uid.is_none() {
                        if let Some(b) = el.as_bytes() {
                            self.prev_segment_uid = Some(b.to_vec());
                            self.ref_external_segments = true;
                        }
                    }
                }
                ebml_id::NEXT_UID => {
                    if self.next_segment_uid.is_none() {
                        if let Some(b) = el.as_bytes() {
                            self.next_segment_uid = Some(b.to_vec());
                            self.ref_external_segments = true;
                        }
                    }
                }
                ebml_id::TIMESTAMP_SCALE => {
                    if let Some(v) = el.as_u64() {
                        self.timescale = v;
                        self.log(format!("TimecodeScale={}", self.timescale));
                    }
                }
                ebml_id::DURATION => {
                    if let Some(v) = el.as_f64() {
                        f_duration = v;
                        self.log(format!("Duration={f_duration:.0}"));
                    }
                }
                ebml_id::MUXING_APP => {
                    if let Some(s) = el.as_str() {
                        self.muxing_application = Some(s.to_string());
                        self.log(format!("Muxing Application={s}"));
                    }
                }
                ebml_id::WRITING_APP => {
                    if let Some(s) = el.as_str() {
                        self.writing_application = Some(s.to_string());
                        self.log(format!("Writing Application={s}"));
                    }
                }
                ebml_id::SEGMENT_FILENAME => {
                    if let Some(s) = el.as_str() {
                        self.log(format!("Segment Filename={s}"));
                    }
                }
                ebml_id::TITLE => {
                    if let Some(s) = el.as_str() {
                        self.title = Some(s.to_string());
                        self.meta.set("title", s);
                        self.log(format!("Title={s}"));
                    }
                }
                ebml_id::SEGMENT_FAMILY => {
                    if let Some(b) = el.as_bytes() {
                        self.families.push(b.to_vec());
                    }
                }
                ebml_id::DATE_UTC => {
                    if let Some(ns_since_2001) = el.as_i64() {
                        // Matroska DateUTC is nanoseconds relative to 2001-01-01T00:00:00Z
                        const MKV_EPOCH_OFFSET: i64 = 978_307_200;
                        let epoch_secs = MKV_EPOCH_OFFSET + ns_since_2001.div_euclid(1_000_000_000);
                        let formatted = format_utc_epoch(epoch_secs);
                        self.log(format!("Date={formatted}"));
                    }
                }
                ebml_id::CHAPTER_TRANSLATE => {
                    if let Some(t_children) = el.as_master() {
                        let mut trans = ChapterTranslation::default();
                        for sub in t_children {
                            match sub.id {
                                ebml_id::CHAPTER_TRANSLATE_EDITION_UID => {
                                    if let Some(v) = sub.as_u64() {
                                        trans.editions.push(v);
                                    }
                                }
                                ebml_id::CHAPTER_TRANSLATE_CODEC => {
                                    if let Some(v) = sub.as_u64() {
                                        trans.codec_id = v as u32;
                                    }
                                }
                                ebml_id::CHAPTER_TRANSLATE_ID => {
                                    if let Some(b) = sub.as_bytes() {
                                        trans.translated_id = Some(b.to_vec());
                                    }
                                }
                                _ => {}
                            }
                        }
                        if trans.is_valid() {
                            self.translations.push(trans);
                        }
                    }
                }
                ebml_id::VOID => {}
                _ => {
                    self.log(format!("Unknown Info child (0x{:X})", el.id));
                }
            }
        }

        if f_duration != -1.0 {
            self.duration = vlc_tick_from_f64_ns(f_duration * (self.timescale as f64));
        }
    }

    /// Port of `matroska_segment_c::ParseChapterAtom`.
    pub fn parse_chapter_atom(&mut self, level: usize, ca: &EbmlElement, chapter: &mut ChapterItem) {
        self.log(format!("ChapterAtom (level={level})"));
        let Some(children) = ca.as_master() else {
            return;
        };

        for el in children {
            match el.id {
                ebml_id::CHAPTER_UID => {
                    if let Some(v) = el.as_u64() {
                        chapter.uid = v;
                        self.log(format!("ChapterUID={:x}", chapter.uid));
                    }
                }
                ebml_id::CHAPTER_FLAG_HIDDEN => {
                    if let Some(v) = el.as_u64() {
                        chapter.display_seekpoint = (v as u8) == 0;
                    }
                }
                ebml_id::CHAPTER_SEGMENT_UID => {
                    if let Some(b) = el.as_bytes() {
                        chapter.segment_uid = Some(b.to_vec());
                        self.ref_external_segments = true;
                    }
                }
                ebml_id::CHAPTER_SEGMENT_EDITION_UID => {
                    if let Some(b) = el.as_bytes() {
                        chapter.segment_edition_uid = Some(b.to_vec());
                    }
                }
                ebml_id::CHAPTER_TIME_START => {
                    if let Some(v) = el.as_u64() {
                        chapter.start_time = vlc_tick_from_ns(v);
                    }
                }
                ebml_id::CHAPTER_TIME_END => {
                    if let Some(v) = el.as_u64() {
                        chapter.end_time = Some(vlc_tick_from_ns(v));
                    }
                }
                ebml_id::CHAPTER_DISPLAY => {
                    if let Some(disp_children) = el.as_master() {
                        for sub in disp_children {
                            match sub.id {
                                ebml_id::CHAPTER_STRING => {
                                    if let Some(name) = sub.as_str() {
                                        for _ in 0..level {
                                            chapter.name.push('+');
                                        }
                                        chapter.name.push(' ');
                                        chapter.name.push_str(name);
                                        chapter.user_display = true;
                                    }
                                }
                                ebml_id::CHAPTER_LANGUAGE => {
                                    if let Some(lang) = sub.as_str() {
                                        self.log(format!("ChapterLanguage={lang}"));
                                    }
                                }
                                ebml_id::CHAPTER_COUNTRY => {
                                    if let Some(ct) = sub.as_str() {
                                        self.log(format!("ChapterCountry={ct}"));
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                ebml_id::CHAPTER_PROCESS => {
                    if !self.config.use_chapter_codec {
                        continue;
                    }
                    if let Some(proc_children) = el.as_master() {
                        let codec_id = proc_children
                            .iter()
                            .find(|p| p.id == ebml_id::CHAPTER_PROCESS_CODEC_ID)
                            .and_then(|p| p.as_u64())
                            .map(|v| v as u32);
                        if let Some(cid) = codec_id {
                            if cid == MATROSKA_CHAPTER_CODEC_NATIVE
                                || cid == MATROSKA_CHAPTER_CODEC_DVD
                            {
                                let mut cmd = ChapterCodecCmd {
                                    codec_id: cid,
                                    private_data: Vec::new(),
                                    commands: Vec::new(),
                                };
                                for k in proc_children {
                                    if k.id == ebml_id::CHAPTER_PROCESS_PRIVATE {
                                        if let Some(b) = k.as_bytes() {
                                            cmd.private_data = b.to_vec();
                                        }
                                    } else if k.id == ebml_id::CHAPTER_PROCESS_COMMAND {
                                        if let Some(b) = k.as_bytes() {
                                            cmd.commands.push(b.to_vec());
                                        }
                                    }
                                }
                                chapter.codecs.push(cmd);
                            }
                        }
                    }
                }
                ebml_id::CHAPTER_ATOM => {
                    let mut sub_chapter = ChapterItem::default();
                    self.parse_chapter_atom(level + 1, el, &mut sub_chapter);
                    chapter.sub_chapters.push(sub_chapter);
                }
                _ => {}
            }
        }
    }

    /// Port of `matroska_segment_c::ParseAttachments`.
    pub fn parse_attachments(&mut self, attachments: &EbmlElement) {
        let Some(children) = attachments.as_master() else {
            return;
        };
        for el in children {
            if el.id != ebml_id::ATTACHED {
                continue;
            }
            let Some(file_data) = el.find_child(ebml_id::FILE_DATA).and_then(|e| e.as_bytes())
            else {
                self.log("Missing mandatory KaxFileData in attachment");
                continue;
            };
            let Some(file_name) = el.find_child(ebml_id::FILE_NAME).and_then(|e| e.as_str()) else {
                self.log("Missing mandatory KaxFileName in attachment");
                continue;
            };
            let Some(mime_type) = el.find_child(ebml_id::MIME_TYPE).and_then(|e| e.as_str()) else {
                self.log("Missing mandatory KaxMimeType in attachment");
                continue;
            };

            self.log(format!("{file_name} ({mime_type})"));
            if mime_type.starts_with("image/") {
                self.meta
                    .set("artwork_url", format!("attachment://{file_name}"));
            }
            self.stored_attachments.push(MkvAttachment {
                name: file_name.to_string(),
                mime: mime_type.to_string(),
                description: None,
                data: file_data.to_vec(),
            });
        }
    }

    /// Port of `matroska_segment_c::ParseChapters`.
    pub fn parse_chapters(&mut self, chapters: &EbmlElement) {
        let Some(children) = chapters.as_master() else {
            return;
        };
        for el in children {
            if el.id == ebml_id::EDITION_ENTRY {
                let mut edition = ChapterEdition::default();
                if let Some(ed_children) = el.as_master() {
                    for sub in ed_children {
                        match sub.id {
                            ebml_id::CHAPTER_ATOM => {
                                let mut sub_chapter = ChapterItem::default();
                                self.parse_chapter_atom(0, sub, &mut sub_chapter);
                                edition.sub_chapters.push(sub_chapter);
                            }
                            ebml_id::EDITION_UID => {
                                if let Some(v) = sub.as_u64() {
                                    edition.uid = v;
                                }
                            }
                            ebml_id::EDITION_FLAG_ORDERED => {
                                if let Some(v) = sub.as_u64() {
                                    edition.ordered =
                                        self.config.use_ordered_chapters && (v as u8) != 0;
                                }
                            }
                            ebml_id::EDITION_FLAG_DEFAULT => {
                                if let Some(v) = sub.as_u64() {
                                    if (v as u8) != 0 {
                                        edition.is_default = true;
                                        self.default_edition = self.stored_editions.len();
                                    }
                                }
                            }
                            ebml_id::EDITION_FLAG_HIDDEN => {
                                if let Some(v) = sub.as_u64() {
                                    edition.hidden = (v as u8) != 0;
                                }
                            }
                            ebml_id::VOID => {}
                            _ => {
                                self.log(format!("Unknown Edition child (0x{:X})", sub.id));
                            }
                        }
                    }
                }
                self.stored_editions.push(edition);
            } else if el.id != ebml_id::VOID {
                self.log(format!("Unknown Chapters child (0x{:X})", el.id));
            }
        }
    }

    /// Port of `matroska_segment_c::ParseCluster`.
    pub fn parse_cluster(&mut self, cluster: &EbmlElement, update_start_time: bool) -> bool {
        if !self.config.seekable {
            return false;
        }
        let Some(ts_el) = cluster.find_child(ebml_id::CLUSTER_TIMESTAMP) else {
            self.log("Detected cluster without mandatory timecode");
            return false;
        };
        let Some(timecode) = ts_el.as_u64() else {
            self.log("Detected cluster with invalid timecode");
            return false;
        };
        let global_ns = timecode.saturating_mul(self.timescale);
        self.seeker.add_cluster(ClusterRecord {
            file_pos: cluster.pos,
            timecode,
            global_timestamp_ns: global_ns,
        });
        if update_start_time {
            self.mk_start_time = vlc_tick_from_ns(global_ns);
        }
        true
    }

    /// Port of `matroska_segment_c::TrackInit`.
    pub fn track_init(&mut self, tk: &mut MkvTrack) -> bool {
        if tk.codec.is_empty() {
            self.log("Empty codec id");
            tk.fmt.codec = VLC_CODEC_UNKNOWN;
            return true;
        }

        if let Err(err) = self.track_init_dispatch(tk) {
            self.log(format!(
                "Error when trying to initiate track (codec: {}): {}",
                tk.codec, err
            ));
            tk.fmt.codec = VLC_CODEC_UNKNOWN;
        }
        true
    }

    fn track_init_dispatch(&mut self, tk: &mut MkvTrack) -> VlcResult<()> {
        let codec = tk.codec.clone();
        match codec.as_str() {
            "V_MS/VFW/FOURCC" => {
                if tk.extra_data.len() < SIZEOF_BITMAPINFOHEADER {
                    self.log("missing/invalid VLC_BITMAPINFOHEADER");
                    tk.fmt.codec = VLC_CODEC_UNKNOWN;
                } else {
                    require_cat(&tk.fmt, EsCategory::Video)?;
                    let bi_size = get_dwle(&tk.extra_data, 0) as usize;
                    tk.fmt.video.width = get_dwle(&tk.extra_data, 4);
                    tk.fmt.video.height = get_dwle(&tk.extra_data, 8);
                    let fcc = get_fourcc(&tk.extra_data[16..20]).unwrap_or(VLC_CODEC_UNKNOWN);
                    tk.fmt.codec = fcc;

                    if fcc == VLC_CODEC_COOK || fcc == VLC_CODEC_ATRAC3 {
                        return Err(VlcError::Unsupported(
                            "Unsupported Cook codec in V_MS/VFW/FOURCC".into(),
                        ));
                    }

                    let min_extra = bi_size.min(tk.extra_data.len());
                    if min_extra > SIZEOF_BITMAPINFOHEADER {
                        tk.fmt.extra = tk.extra_data[SIZEOF_BITMAPINFOHEADER..min_extra].to_vec();
                    } else if fcc == VlcFourcc::from_bytes(*b"WVC1") {
                        tk.fmt.video.width = 0;
                        tk.fmt.video.height = 0;
                        tk.fmt.packetized = false;
                    }
                }
                tk.dts_only = true;
            }
            "V_MPEG1" => {
                tk.fmt.codec = VLC_CODEC_MPGV;
                fill_extra_data(tk, 0);
            }
            "V_MPEG2" => {
                tk.fmt.codec = VLC_CODEC_MPGV;
                if let Some(ref app) = self.muxing_application {
                    if app.contains("libmakemkv") {
                        tk.fmt.packetized = false;
                    }
                }
                fill_extra_data(tk, 0);
            }
            "V_THEORA" => {
                tk.fmt.codec = VLC_CODEC_THEORA;
                tk.pts_only = true;
                fill_extra_data(tk, 0);
            }
            "V_REAL/RV10" => v_real_helper(VLC_CODEC_RV10, tk)?,
            "V_REAL/RV20" => v_real_helper(VLC_CODEC_RV20, tk)?,
            "V_REAL/RV30" => v_real_helper(VLC_CODEC_RV30, tk)?,
            "V_REAL/RV40" => v_real_helper(VLC_CODEC_RV40, tk)?,
            "V_DIRAC" => {
                tk.fmt.codec = VLC_CODEC_DIRAC;
            }
            "V_VP8" => {
                tk.fmt.codec = VLC_CODEC_VP8;
                if tk.has_alpha {
                    tk.fmt.level = 0x1000;
                }
                tk.pts_only = true;
            }
            "V_VP9" => {
                tk.fmt.codec = VLC_CODEC_VP9;
                if tk.has_alpha {
                    tk.fmt.level = 0x1000;
                }
                tk.pts_only = true;
                fill_extra_data(tk, 0);
                if !tk.fmt.extra.is_empty() {
                    let vpx_alpha = tk.fmt.has_vpx_alpha();
                    let mut idx = 0usize;
                    let extra = &tk.fmt.extra;
                    while extra.len() - idx >= 3 {
                        let feat_id = extra[idx];
                        let length = extra[idx + 1] as usize;
                        if extra.len() - idx < 2 + length {
                            break;
                        }
                        match feat_id {
                            1 if length == 1 => tk.fmt.profile = extra[idx + 2] as i32,
                            2 if length == 1 => {
                                let val = extra[idx + 2] as i32;
                                if vpx_alpha {
                                    tk.fmt.level |= val;
                                } else {
                                    tk.fmt.level = val;
                                }
                            }
                            _ => {}
                        }
                        idx += 2 + length;
                    }
                }
            }
            "V_AV1" => {
                tk.fmt.codec = VLC_CODEC_AV1;
                tk.pts_only = true;
                fill_extra_data(tk, 0);
                if tk.fmt.extra.len() <= 4 {
                    tk.fmt.packetized = false;
                }
            }
            "V_CAVS" => tk.fmt.codec = VLC_CODEC_CAVS,
            "V_AVS2" => tk.fmt.codec = VLC_CODEC_CAVS2,
            "V_AVS3" => tk.fmt.codec = VLC_CODEC_CAVS3,
            "V_MPEG4/MS/V3" => tk.fmt.codec = VLC_CODEC_DIV3,
            "V_MPEG4/ISO/AVC" => {
                tk.fmt.codec = VlcFourcc::from_bytes(*b"avc1");
                fill_extra_data(tk, 0);
            }
            c if c.starts_with("V_MPEG4/ISO") => {
                tk.fmt.codec = VLC_CODEC_MP4V;
                fill_extra_data(tk, 0);
            }
            "V_MPEGH/ISO/HEVC" => {
                tk.fmt.codec = VLC_CODEC_HEVC;
                if tk.extra_data.len() >= 3
                    && tk.extra_data[0] == 0
                    && (tk.extra_data[1] != 0 || tk.extra_data[2] > 1)
                {
                    let app = self
                        .writing_application
                        .as_deref()
                        .unwrap_or("unknown app")
                        .to_string();
                    self.log(format!(
                        "Invalid HEVC reserved bits in mkv file made by {app}, fixing it"
                    ));
                    tk.extra_data[0] = 0x01;
                }
                fill_extra_data(tk, 0);
            }
            "V_MPEGI/ISO/VVC" => {
                tk.fmt.codec = VLC_CODEC_VVC;
                fill_extra_data(tk, 0);
            }
            "V_QUICKTIME" => {
                require_cat(&tk.fmt, EsCategory::Video)?;
                if tk.extra_data.len() <= 4 {
                    return Err(VlcError::InvalidArg(
                        "invalid extradata when handling V_QUICKTIME/*".into(),
                    ));
                }
                let fcc = get_fourcc(&tk.extra_data[0..4]).unwrap_or(VLC_CODEC_UNKNOWN);
                tk.fmt.codec = fcc;
                // Minimal QuickTime ImageDescription sample entry parsing (offset 32..36 = width/height u16 BE)
                if tk.extra_data.len() >= 86 {
                    let w = get_wbe(&tk.extra_data, 32) as u32;
                    let h = get_wbe(&tk.extra_data, 34) as u32;
                    if w != 0 && h != 0 {
                        tk.fmt.video.width = w;
                        tk.fmt.video.height = h;
                    }
                }
                fill_extra_data(tk, 0);
            }
            "V_MJPEG" => {
                tk.fmt.codec = VLC_CODEC_MJPG;
                tk.pts_only = true;
            }
            "V_UNCOMPRESSED" => {
                if tk.uncompressed_fourcc.0 == 0 {
                    self.log("uncompressed format with no FourCC");
                } else if is_known_uncompressed_video(tk.uncompressed_fourcc) {
                    tk.fmt.codec = tk.uncompressed_fourcc;
                    self.log(format!(
                        "uncompressed format codec={}",
                        tk.uncompressed_fourcc
                    ));
                } else {
                    self.log(format!(
                        "uncompressed format unknown video codec={}",
                        tk.uncompressed_fourcc
                    ));
                }
            }
            "V_FFV1" => {
                tk.fmt.codec = VLC_CODEC_FFV1;
                fill_extra_data(tk, 0);
            }
            "V_PRORES" => {
                tk.fmt.codec = VLC_CODEC_PRORES;
                if let Some(fcc) = get_fourcc(&tk.extra_data) {
                    if is_prores_fourcc(fcc) {
                        tk.fmt.original_fourcc = fcc;
                    }
                }
                fill_extra_data(tk, 0);
            }
            "A_MS/ACM" => {
                if tk.extra_data.len() < SIZEOF_WAVEFORMATEX {
                    self.log("missing/invalid WAVEFORMATEX");
                    tk.fmt.codec = VLC_CODEC_UNKNOWN;
                } else {
                    require_cat(&tk.fmt, EsCategory::Audio)?;
                    let w_format_tag = get_wle(&tk.extra_data, 0);
                    let i_channels = get_wle(&tk.extra_data, 2) as u32;
                    tk.fmt.audio.channels = i_channels as u8;
                    tk.fmt.audio.rate = get_dwle(&tk.extra_data, 4);
                    tk.fmt.bitrate = get_dwle(&tk.extra_data, 8).saturating_mul(8);
                    tk.fmt.audio.blockalign = get_wle(&tk.extra_data, 12) as u32;
                    tk.fmt.audio.bitspersample = get_wle(&tk.extra_data, 14) as u32;

                    let mut cb_size = get_wle(&tk.extra_data, 16) as usize;
                    if cb_size > tk.extra_data.len() - SIZEOF_WAVEFORMATEX {
                        cb_size = 0;
                    }
                    if cb_size != 0 {
                        tk.fmt.extra =
                            tk.extra_data[SIZEOF_WAVEFORMATEX..SIZEOF_WAVEFORMATEX + cb_size]
                                .to_vec();
                    }

                    if w_format_tag == WAVE_FORMAT_EXTENSIBLE
                        && tk.extra_data.len() >= SIZEOF_WAVEFORMATEXTENSIBLE
                    {
                        if let Some(sub_format) = Guid::from_le_bytes(&tk.extra_data[24..40]) {
                            tk.fmt.codec = sf_tag_to_fourcc(&sub_format);
                        }
                        if i_channels != 0 && tk.fmt.codec != VLC_CODEC_UNKNOWN {
                            let mut channel_mask = 0u16;
                            let mut wfextcm = get_dwle(&tk.extra_data, 20);
                            if wfextcm != 0 {
                                let (mask, match_count) = get_channel_mask(&mut wfextcm, i_channels);
                                channel_mask = mask;
                                if wfextcm != 0 {
                                    self.log(format!(
                                        "Some channels are unrecognized or uselessly specified (0x{wfextcm:x})"
                                    ));
                                }
                                if match_count < i_channels {
                                    let mut missing = i_channels - match_count;
                                    self.log(format!(
                                        "Trying to fill up unspecified position for {missing} channels"
                                    ));
                                    let pairs = [
                                        AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT,
                                        AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT,
                                        AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT,
                                    ];
                                    for pair in pairs {
                                        if missing >= 2 && (channel_mask & pair) == 0 {
                                            missing -= 2;
                                            channel_mask |= pair;
                                        }
                                    }
                                    for &ch in &VLC_WAVE_CHANNEL_ORDER {
                                        if missing == 0 {
                                            break;
                                        }
                                        if (channel_mask & ch) == 0 {
                                            channel_mask |= ch;
                                            missing -= 1;
                                        }
                                    }
                                    if missing != 0 {
                                        self.log("Invalid/unsupported channel mask");
                                        channel_mask = 0;
                                    }
                                }
                            }

                            if channel_mask == 0 && (i_channels as usize) <= AOUT_CHAN_MAX {
                                if i_channels == 1 {
                                    channel_mask = AOUT_CHANS_MONO;
                                } else {
                                    for &ch in VLC_WAVE_CHANNEL_ORDER
                                        .iter()
                                        .take((i_channels as usize).min(VLC_WAVE_CHANNEL_ORDER.len() - 1))
                                    {
                                        channel_mask |= ch;
                                    }
                                }
                            }

                            if channel_mask != 0 {
                                if tk.fmt.codec == VLC_CODEC_ARAW
                                    || tk.fmt.codec == VLC_CODEC_AFLT
                                {
                                    tk.chans_to_reorder = aout_check_channel_reorder(
                                        &VLC_WAVE_CHANNEL_ORDER,
                                        None,
                                        channel_mask,
                                        &mut tk.chan_table,
                                    );
                                }
                                tk.fmt.audio.physical_channels = channel_mask;
                            }

                            tk.fmt.codec = vlc_fourcc_get_codec_audio(
                                tk.fmt.codec,
                                tk.fmt.audio.bitspersample,
                            );
                        }
                    } else {
                        tk.fmt.codec = wf_tag_to_fourcc(w_format_tag);
                        if w_format_tag == WAVE_FORMAT_AAC_LATM {
                            tk.fmt.original_fourcc = VlcFourcc::from_bytes(*b"LATM");
                        } else if w_format_tag == WAVE_FORMAT_AAC_ADTS {
                            tk.fmt.original_fourcc = VlcFourcc::from_bytes(*b"ADTS");
                        }
                    }

                    if tk.fmt.codec == VLC_CODEC_UNKNOWN {
                        self.log(format!("Unrecognized wf tag: 0x{w_format_tag:x}"));
                    }
                    if tk.fmt.codec == VLC_CODEC_COOK || tk.fmt.codec == VLC_CODEC_ATRAC3 {
                        return Err(VlcError::Unsupported(
                            "Unsupported Cook codec in A_MS/ACM".into(),
                        ));
                    }
                }
                tk.fmt.packetized = tk.fmt.audio.blockalign == 0;
            }
            "A_MPEG/L3" | "A_MPEG/L2" | "A_MPEG/L1" => {
                tk.fmt.codec = VLC_CODEC_MPGA;
                tk.fmt.packetized = false;
            }
            "A_AC3" => {
                require_cat(&tk.fmt, EsCategory::Audio)?;
                if tk.fmt.audio.rate == 8000 {
                    tk.no_duration = true;
                    tk.default_duration = 0;
                }
                tk.fmt.codec = VLC_CODEC_A52;
                tk.fmt.packetized = false;
            }
            "A_ATRAC/AT1" => {
                require_cat(&tk.fmt, EsCategory::Audio)?;
                tk.fmt.codec = VLC_CODEC_ATRAC1;
                tk.fmt.audio.blockalign = (tk.fmt.audio.channels as u32) * 212;
            }
            "A_EAC3" => {
                tk.fmt.codec = VLC_CODEC_EAC3;
                tk.fmt.packetized = false;
            }
            "A_DTS" => {
                tk.fmt.codec = VLC_CODEC_DTS;
                tk.fmt.packetized = false;
            }
            "A_MLP" => {
                tk.fmt.codec = VLC_CODEC_MLP;
            }
            "A_TRUEHD" => {
                tk.fmt.codec = VLC_CODEC_TRUEHD;
                tk.fmt.packetized = false;
            }
            "A_FLAC" => {
                tk.fmt.codec = VLC_CODEC_FLAC;
                fill_extra_data(tk, 0);
            }
            "A_VORBIS" => {
                tk.fmt.codec = VLC_CODEC_VORBIS;
                fill_extra_data(tk, 0);
            }
            "A_OPUS" | "A_OPUS/EXPERIMENTAL" => {
                require_cat(&tk.fmt, EsCategory::Audio)?;
                tk.fmt.codec = VLC_CODEC_OPUS;
                tk.no_duration = true;
                if tk.fmt.audio.rate == 0 {
                    self.log("No sampling rate, defaulting to 48kHz");
                    tk.fmt.audio.rate = 48000;
                }
                let tags: [u8; 16] = [b'O', b'p', b'u', b's', b'T', b'a', b'g', b's', 0, 0, 0, 0, 0, 0, 0, 0];
                match xiph_pack_headers(&[&tk.extra_data, &tags]) {
                    Ok(packed) => tk.fmt.extra = packed,
                    Err(_) => self.log("Couldn't pack OPUS headers"),
                }
            }
            "A_AAC/MPEG2/MAIN" | "A_AAC/MPEG4/MAIN" => a_aac_mpeg_helper(tk, 0, false)?,
            "A_AAC/MPEG2/LC" | "A_AAC/MPEG4/LC" => a_aac_mpeg_helper(tk, 1, false)?,
            "A_AAC/MPEG2/SSR" | "A_AAC/MPEG4/SSR" => a_aac_mpeg_helper(tk, 2, false)?,
            "A_AAC/MPEG4/LTP" | "A_AAC/MPEG4/" | "A_AAC/MPEG2/" => a_aac_mpeg_helper(tk, 3, false)?,
            "A_AAC/MPEG2/LC/SBR" | "A_AAC/MPEG4/LC/SBR" => a_aac_mpeg_helper(tk, 1, true)?,
            "A_AAC" => {
                tk.fmt.codec = VLC_CODEC_MP4A;
                fill_extra_data(tk, 0);
            }
            "A_ALAC" => {
                tk.fmt.codec = VLC_CODEC_ALAC;
                fill_extra_data_alac(tk);
            }
            "A_WAVPACK4" => {
                tk.fmt.codec = VLC_CODEC_WAVPACK;
                fill_extra_data(tk, 0);
            }
            "A_TTA1" => {
                require_cat(&tk.fmt, EsCategory::Audio)?;
                tk.fmt.codec = VLC_CODEC_TTA;
                if !tk.extra_data.is_empty() {
                    fill_extra_data(tk, 0);
                } else {
                    let mut extra = vec![0u8; 30];
                    extra[0..4].copy_from_slice(b"TTA1");
                    extra[4..6].copy_from_slice(&1u16.to_le_bytes());
                    extra[6..8].copy_from_slice(&(tk.fmt.audio.channels as u16).to_le_bytes());
                    extra[8..10].copy_from_slice(&(tk.fmt.audio.bitspersample as u16).to_le_bytes());
                    extra[10..14].copy_from_slice(&tk.fmt.audio.rate.to_le_bytes());
                    extra[14..18].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
                    tk.fmt.extra = extra;
                }
            }
            "A_PCM/INT/BIG" => a_pcm_helper(tk, VLC_CODEC_TWOS)?,
            "A_PCM/INT/LIT" => a_pcm_helper(tk, VLC_CODEC_ARAW)?,
            "A_PCM/FLOAT/IEEE" => a_pcm_helper(tk, VLC_CODEC_AFLT)?,
            "A_REAL/14_4" => {
                require_cat(&tk.fmt, EsCategory::Audio)?;
                tk.fmt.codec = VLC_CODEC_RA_144;
                tk.fmt.audio.channels = 1;
                tk.fmt.audio.rate = 8000;
                tk.fmt.audio.blockalign = 0x14;
            }
            "A_REAL/COOK" => {
                if a_real_is_valid(tk)? {
                    a_real_helper(tk, VLC_CODEC_COOK)?;
                }
            }
            "A_REAL/ATRC" => {
                if a_real_is_valid(tk)? {
                    a_real_helper(tk, VLC_CODEC_ATRAC3)?;
                }
            }
            "A_REAL/28_8" => {
                if a_real_is_valid(tk)? {
                    a_real_helper(tk, VLC_CODEC_RA_288)?;
                }
            }
            "A_QUICKTIME/QDM2" => {
                tk.fmt.cat = EsCategory::Audio;
                tk.fmt.codec = VLC_CODEC_QDM2;
                fill_extra_data(tk, 0);
            }
            "A_QUICKTIME/QDMC" => {
                tk.fmt.cat = EsCategory::Audio;
                tk.fmt.codec = VLC_CODEC_QDMC;
                fill_extra_data(tk, 0);
            }
            c if c.starts_with("A_QUICKTIME/") => {
                if tk.extra_data.len() < 4 {
                    return Err(VlcError::InvalidArg(
                        "invalid extradata when handling A_QUICKTIME/*".into(),
                    ));
                }
                tk.fmt.cat = EsCategory::Audio;
                let fcc = get_fourcc(&tk.extra_data).unwrap_or(VLC_CODEC_UNKNOWN);
                tk.fmt.codec = fcc;
                if fcc == VLC_CODEC_COOK || fcc == VLC_CODEC_ATRAC3 {
                    return Err(VlcError::Unsupported(
                        "Unsupported Cook codec in A_QUICKTIME/*".into(),
                    ));
                }
                fill_extra_data(tk, 0);
            }
            "S_KATE" => {
                require_cat(&tk.fmt, EsCategory::Spu)?;
                tk.fmt.codec = VLC_CODEC_KATE;
                tk.fmt.subs.encoding = Some("UTF-8".into());
                fill_extra_data(tk, 0);
            }
            "S_TEXT/ASCII" => {
                require_cat(&tk.fmt, EsCategory::Spu)?;
                tk.fmt.codec = VLC_CODEC_SUBT;
                tk.fmt.subs.encoding = Some("ASCII".into());
            }
            "S_TEXT/UTF8" => {
                require_cat(&tk.fmt, EsCategory::Spu)?;
                tk.fmt.codec = VLC_CODEC_SUBT;
                tk.fmt.subs.encoding = Some("UTF-8".into());
            }
            "S_TEXT/USF" => {
                require_cat(&tk.fmt, EsCategory::Spu)?;
                tk.fmt.codec = VLC_CODEC_USF;
                tk.fmt.subs.encoding = Some("UTF-8".into());
                fill_extra_data(tk, 0);
            }
            "S_TEXT/SSA" | "S_TEXT/ASS" | "S_SSA" | "S_ASS" => {
                require_cat(&tk.fmt, EsCategory::Spu)?;
                tk.fmt.codec = VLC_CODEC_SSA;
                tk.fmt.subs.encoding = Some("UTF-8".into());
                fill_extra_data(tk, 0);
            }
            "S_VOBSUB" => {
                require_cat(&tk.fmt, EsCategory::Spu)?;
                tk.fmt.codec = VLC_CODEC_SPU;
                tk.no_duration = true;
                if !tk.extra_data.is_empty() && tk.fmt.cat == EsCategory::Spu {
                    vobsub_extra_parse(&mut tk.fmt.subs, &tk.extra_data);
                }
            }
            "S_DVBSUB" => {
                require_cat(&tk.fmt, EsCategory::Spu)?;
                tk.fmt.codec = VLC_CODEC_DVBS;
                if tk.extra_data.len() < 4 {
                    return Err(VlcError::InvalidArg(
                        "not enough codec data for S_DVBSUB".into(),
                    ));
                }
                let page_id = get_wbe(&tk.extra_data, 0) as u32;
                let ancillary_id = get_wbe(&tk.extra_data, 2) as u32;
                tk.fmt.subs.dvb_id = (ancillary_id << 16) | page_id;
            }
            "S_ARIBSUB" => {
                require_cat(&tk.fmt, EsCategory::Spu)?;
                if tk.extra_data.len() < 3 {
                    return Err(VlcError::InvalidArg(
                        "not enough codec data for S_ARIBSUB".into(),
                    ));
                }
                let component_tag = tk.extra_data[0];
                let data_component_id = get_wbe(&tk.extra_data, 1);
                if data_component_id == 0x0008 && (0x30..=0x37).contains(&component_tag) {
                    tk.fmt.codec = VLC_CODEC_ARIB_A;
                } else if data_component_id == 0x0012
                    && (component_tag == 0x87 || component_tag == 0x88)
                {
                    tk.fmt.codec = VLC_CODEC_ARIB_C;
                } else {
                    self.log(format!(
                        "unknown ARIB profile= tag: `{component_tag:x}`, id: `{data_component_id:x}`"
                    ));
                    tk.fmt.codec = VLC_CODEC_UNKNOWN;
                }
            }
            "S_HDMV/PGS" => tk.fmt.codec = VLC_CODEC_BD_PG,
            "S_HDMV/TEXTST" => tk.fmt.codec = VLC_CODEC_BD_TEXT,
            "D_WEBVTT/SUBTITLES" => {
                require_cat(&tk.fmt, EsCategory::Spu)?;
                tk.fmt.codec = VLC_CODEC_WEBVTT;
                tk.fmt.subs.encoding = Some("UTF-8".into());
            }
            "S_TEXT/WEBVTT" => {
                require_cat(&tk.fmt, EsCategory::Spu)?;
                tk.fmt.codec = VLC_CODEC_WEBVTT;
                tk.fmt.subs.encoding = Some("UTF-8".into());
                fill_extra_data(tk, 0);
            }
            "B_VOBBTN" => {
                tk.fmt.cat = EsCategory::Data;
            }
            other => {
                self.log(format!("unknown codec id=`{other}'"));
                tk.fmt.codec = VLC_CODEC_UNKNOWN;
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Track Entry Metadata Capture & Codec Init Helpers
// ---------------------------------------------------------------------------

#[derive(Default)]
struct TrackVideoInfo {
    crop_right: u32,
    crop_left: u32,
    crop_top: u32,
    crop_bottom: u32,
    display_unit: u32,
    display_width: u32,
    display_height: u32,
    chroma_sit_vertical: u32,
    chroma_sit_horizontal: u32,
}

struct TrackMetaCapture<'a> {
    tk: &'a mut MkvTrack,
    supported: bool,
    lang: String,
    lang_is_ietf: bool,
    video_info: TrackVideoInfo,
    pose_yaw: f32,
    pose_pitch: f32,
    pose_roll: f32,
    logs: Vec<String>,
}

impl<'a> TrackMetaCapture<'a> {
    fn dispatch_track_children(&mut self, elements: &[EbmlElement]) {
        for el in elements {
            match el.id {
                ebml_id::TRACK_NUMBER => {
                    if let Some(v) = el.as_u64() {
                        self.tk.number = v as u32;
                    }
                }
                ebml_id::TRACK_UID => {
                    if let Some(v) = el.as_u64() {
                        self.tk.uid = v;
                    }
                }
                ebml_id::TRACK_FLAG_ENABLED => {
                    if let Some(v) = el.as_u64() {
                        self.tk.is_enabled = v != 0;
                    }
                }
                ebml_id::TRACK_FLAG_DEFAULT => {
                    if let Some(v) = el.as_u64() {
                        self.tk.is_default = v != 0;
                    }
                }
                ebml_id::TRACK_FLAG_FORCED => {
                    if let Some(v) = el.as_u64() {
                        self.tk.is_forced = v != 0;
                    }
                }
                ebml_id::TRACK_DEFAULT_DURATION => {
                    if let Some(v) = el.as_u64() {
                        self.tk.default_duration = vlc_tick_from_ns(v);
                    }
                }
                ebml_id::TRACK_TIMESTAMP_SCALE => {
                    if let Some(v) = el.as_f64() {
                        let s = v as f32;
                        self.tk.timecodescale = if s <= 0.0 { 1.0 } else { s };
                    }
                }
                ebml_id::BLOCK_ADDITION_MAPPING => {
                    if self.tk.fmt.cat == EsCategory::Video {
                        if let (Some(type_el), Some(extra_el)) = (
                            el.find_child(ebml_id::BLOCK_ADD_ID_TYPE),
                            el.find_child(ebml_id::BLOCK_ADD_ID_EXTRA_DATA),
                        ) {
                            if let (Some(type_u64), Some(extra)) =
                                (type_el.as_u64(), extra_el.as_bytes())
                            {
                                if extra.len() >= 4 {
                                    let fcc = VlcFourcc::from_bytes((type_u64 as u32).to_be_bytes());
                                    if fcc == VlcFourcc::from_bytes(*b"dvcC")
                                        || fcc == VlcFourcc::from_bytes(*b"dvvC")
                                        || fcc == VlcFourcc::from_bytes(*b"dvwC")
                                    {
                                        let flags = get_wbe(extra, 2);
                                        let dovi = &mut self.tk.fmt.video.dovi;
                                        dovi.version_major = extra[0];
                                        dovi.version_minor = extra[1];
                                        dovi.profile = ((flags >> 9) & 0x7f) as u8;
                                        dovi.level = ((flags >> 3) & 0x3f) as u8;
                                        dovi.rpu_present = ((flags >> 2) & 0x01) != 0;
                                        dovi.el_present = ((flags >> 1) & 0x01) != 0;
                                        dovi.bl_present = (flags & 0x01) != 0;
                                        if extra.len() > 4 {
                                            dovi.bl_signal_compatibility_id = extra[4] >> 4;
                                            dovi.md_compression = (extra[4] >> 2) & 0x03;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                ebml_id::TRACK_NAME => {
                    if let Some(s) = el.as_str() {
                        self.tk.fmt.description = Some(s.to_string());
                    }
                }
                ebml_id::TRACK_LANGUAGE => {
                    if let Some(s) = el.as_str() {
                        let base = s.split('-').next().unwrap_or(s);
                        if !self.lang_is_ietf {
                            self.lang = base.to_string();
                        }
                    }
                }
                ebml_id::LANGUAGE_IETF => {
                    if let Some(s) = el.as_str() {
                        self.lang_is_ietf = true;
                        let base = s.split('-').next().unwrap_or(s);
                        self.lang = base.to_string();
                    }
                }
                ebml_id::CODEC_ID => {
                    if let Some(s) = el.as_str() {
                        self.tk.codec = s.to_string();
                    }
                }
                ebml_id::CODEC_PRIVATE => {
                    if let Some(b) = el.as_bytes() {
                        self.tk.extra_data = b.to_vec();
                    }
                }
                ebml_id::CODEC_NAME => {
                    if let Some(s) = el.as_str() {
                        self.tk.str_codec_name = s.to_string();
                    }
                }
                ebml_id::CODEC_DELAY => {
                    if let Some(v) = el.as_u64() {
                        self.tk.codec_delay = vlc_tick_from_ns(v);
                    }
                }
                ebml_id::SEEK_PREROLL => {
                    if let Some(v) = el.as_u64() {
                        self.tk.seek_preroll = vlc_tick_from_ns(v);
                    }
                }
                ebml_id::CONTENT_ENCODINGS => {
                    if let Some(encs) = el.as_master() {
                        let encoding_count = encs
                            .iter()
                            .filter(|c| c.id == ebml_id::CONTENT_ENCODING)
                            .count();
                        if encoding_count > 1 {
                            self.logs
                                .push("Multiple Compression method not supported".into());
                            self.supported = false;
                        }
                        self.dispatch_content_encodings(encs);
                    }
                }
                ebml_id::TRACK_VIDEO => {
                    if self.tk.fmt.cat == EsCategory::Video {
                        self.tk.fps = 0.0;
                        if self.tk.default_duration > 1000 {
                            self.tk.fmt.video.frame_rate_base = self.tk.default_duration as u32;
                            self.tk.fmt.video.frame_rate = 1_000_000;
                        }
                        if let Some(v_children) = el.as_master() {
                            self.dispatch_video_children(v_children);
                        }
                        self.finalize_video_geometry();
                    }
                }
                ebml_id::TRACK_AUDIO => {
                    if self.tk.fmt.cat == EsCategory::Audio {
                        if let Some(a_children) = el.as_master() {
                            self.dispatch_audio_children(a_children);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn dispatch_content_encodings(&mut self, elements: &[EbmlElement]) {
        for el in elements {
            if el.id == ebml_id::CONTENT_ENCODING {
                if let Some(children) = el.as_master() {
                    for sub in children {
                        match sub.id {
                            ebml_id::CONTENT_ENCODING_SCOPE => {
                                if let Some(v) = sub.as_u64() {
                                    self.tk.encoding_scope = v as u32;
                                }
                            }
                            ebml_id::CONTENT_COMPRESSION => {
                                self.tk.compression_type = MATROSKA_COMPRESSION_ZLIB;
                                if let Some(comp_children) = sub.as_master() {
                                    for csub in comp_children {
                                        match csub.id {
                                            ebml_id::CONTENT_COMP_ALGO => {
                                                if let Some(algo) = csub.as_u64() {
                                                    let algo_i = algo as i32;
                                                    self.tk.compression_type = algo_i;
                                                    if algo_i != MATROSKA_COMPRESSION_ZLIB
                                                        && algo_i != MATROSKA_COMPRESSION_LZOX
                                                        && algo_i != MATROSKA_COMPRESSION_HEADER
                                                    {
                                                        self.logs.push(format!(
                                                            "Track Compression method {algo_i} not supported"
                                                        ));
                                                        self.supported = false;
                                                    }
                                                }
                                            }
                                            ebml_id::CONTENT_COMP_SETTINGS => {
                                                if let Some(b) = csub.as_bytes() {
                                                    self.tk.compression_data = Some(b.to_vec());
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }

    fn dispatch_video_children(&mut self, elements: &[EbmlElement]) {
        for el in elements {
            match el.id {
                ebml_id::VIDEO_ALPHA_MODE => {
                    if let Some(v) = el.as_u64() {
                        self.tk.has_alpha = (v as u8) == 1;
                    }
                }
                ebml_id::VIDEO_PROJECTION => {
                    if let Some(p_children) = el.as_master() {
                        for sub in p_children {
                            match sub.id {
                                ebml_id::VIDEO_PROJECTION_TYPE => {
                                    if let Some(v) = sub.as_u64() {
                                        self.tk.fmt.video.projection_mode = match v as u8 {
                                            0 => VideoProjectionMode::Rectangular,
                                            1 => VideoProjectionMode::Equirectangular,
                                            2 => VideoProjectionMode::CubemapLayoutStandard,
                                            other => {
                                                self.logs.push(format!(
                                                    "Track Video Projection {other} not supported"
                                                ));
                                                self.tk.fmt.video.projection_mode
                                            }
                                        };
                                    }
                                }
                                ebml_id::VIDEO_PROJECTION_POSE_YAW => {
                                    if let Some(v) = sub.as_f64() {
                                        self.pose_yaw = v as f32;
                                    }
                                }
                                ebml_id::VIDEO_PROJECTION_POSE_PITCH => {
                                    if let Some(v) = sub.as_f64() {
                                        self.pose_pitch = v as f32;
                                    }
                                }
                                ebml_id::VIDEO_PROJECTION_POSE_ROLL => {
                                    if let Some(v) = sub.as_f64() {
                                        self.pose_roll = v as f32;
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                ebml_id::VIDEO_STEREO_MODE => {
                    if let Some(v) = el.as_u64() {
                        self.tk.fmt.video.multiview_right_eye_first = false;
                        match v as u8 {
                            0 => self.tk.fmt.video.multiview_mode = VideoMultiviewMode::Mode2D,
                            1 => self.tk.fmt.video.multiview_mode = VideoMultiviewMode::StereoSbs,
                            2 => self.tk.fmt.video.multiview_mode = VideoMultiviewMode::StereoTb,
                            3 => {
                                self.tk.fmt.video.multiview_mode = VideoMultiviewMode::StereoTb;
                                self.tk.fmt.video.multiview_right_eye_first = true;
                            }
                            4 => {
                                self.tk.fmt.video.multiview_mode =
                                    VideoMultiviewMode::StereoCheckerboard;
                                self.tk.fmt.video.multiview_right_eye_first = true;
                            }
                            5 => {
                                self.tk.fmt.video.multiview_mode =
                                    VideoMultiviewMode::StereoCheckerboard;
                            }
                            6 => {
                                self.tk.fmt.video.multiview_mode = VideoMultiviewMode::StereoRow;
                                self.tk.fmt.video.multiview_right_eye_first = true;
                            }
                            7 => self.tk.fmt.video.multiview_mode = VideoMultiviewMode::StereoRow,
                            8 => {
                                self.tk.fmt.video.multiview_mode = VideoMultiviewMode::StereoCol;
                                self.tk.fmt.video.multiview_right_eye_first = true;
                            }
                            9 => self.tk.fmt.video.multiview_mode = VideoMultiviewMode::StereoCol,
                            11 => {
                                self.tk.fmt.video.multiview_mode = VideoMultiviewMode::StereoSbs;
                                self.tk.fmt.video.multiview_right_eye_first = true;
                            }
                            13 => {
                                self.tk.fmt.video.multiview_mode = VideoMultiviewMode::StereoFrame
                            }
                            14 => {
                                self.tk.fmt.video.multiview_mode = VideoMultiviewMode::StereoFrame;
                                self.tk.fmt.video.multiview_right_eye_first = true;
                            }
                            other => {
                                self.logs
                                    .push(format!("unsupported Stereo Mode={other}"));
                            }
                        }
                    }
                }
                ebml_id::VIDEO_PIXEL_WIDTH => {
                    if let Some(v) = el.as_u64() {
                        self.tk.fmt.video.width = self.tk.fmt.video.width.saturating_add(v as u32);
                    }
                }
                ebml_id::VIDEO_PIXEL_HEIGHT => {
                    if let Some(v) = el.as_u64() {
                        self.tk.fmt.video.height = self.tk.fmt.video.height.saturating_add(v as u32);
                    }
                }
                ebml_id::VIDEO_DISPLAY_WIDTH => {
                    if let Some(v) = el.as_u64() {
                        self.video_info.display_width = v as u32;
                    }
                }
                ebml_id::VIDEO_DISPLAY_HEIGHT => {
                    if let Some(v) = el.as_u64() {
                        self.video_info.display_height = v as u32;
                    }
                }
                ebml_id::VIDEO_PIXEL_CROP_BOTTOM => {
                    if let Some(v) = el.as_u64() {
                        self.video_info.crop_bottom = v as u32;
                    }
                }
                ebml_id::VIDEO_PIXEL_CROP_TOP => {
                    if let Some(v) = el.as_u64() {
                        self.video_info.crop_top = v as u32;
                    }
                }
                ebml_id::VIDEO_PIXEL_CROP_RIGHT => {
                    if let Some(v) = el.as_u64() {
                        self.video_info.crop_right = v as u32;
                    }
                }
                ebml_id::VIDEO_PIXEL_CROP_LEFT => {
                    if let Some(v) = el.as_u64() {
                        self.video_info.crop_left = v as u32;
                    }
                }
                ebml_id::VIDEO_DISPLAY_UNIT => {
                    if let Some(v) = el.as_u64() {
                        self.video_info.display_unit = (v as u8) as u32;
                    }
                }
                ebml_id::VIDEO_FRAME_RATE => {
                    if let Some(v) = el.as_f64() {
                        self.tk.fps = (v as f32).max(1.0);
                    }
                }
                ebml_id::VIDEO_COLOUR_SPACE => {
                    if let Some(b) = el.as_bytes() {
                        if let Some(fcc) = get_fourcc(b) {
                            self.tk.uncompressed_fourcc = fcc;
                        }
                    }
                }
                ebml_id::VIDEO_COLOUR => {
                    if let Some(c_children) = el.as_master() {
                        self.dispatch_video_colour(c_children);
                    }
                }
                _ => {}
            }
        }
    }

    fn dispatch_video_colour(&mut self, elements: &[EbmlElement]) {
        for el in elements {
            match el.id {
                ebml_id::VIDEO_COLOUR_RANGE => {
                    if let Some(v) = el.as_u64() {
                        self.tk.fmt.video.color_range = match v as u8 {
                            1 => VideoColorRange::Limited,
                            2 => VideoColorRange::Full,
                            _ => self.tk.fmt.video.color_range,
                        };
                    }
                }
                ebml_id::VIDEO_COLOUR_TRANSFER => {
                    if let Some(v) = el.as_u64() {
                        self.tk.fmt.video.transfer = iso_23001_transfer_to_vlc(v as u8);
                    }
                }
                ebml_id::VIDEO_COLOUR_PRIMARIES => {
                    if let Some(v) = el.as_u64() {
                        self.tk.fmt.video.primaries = iso_23001_primaries_to_vlc(v as u8);
                    }
                }
                ebml_id::VIDEO_COLOUR_MATRIX => {
                    if let Some(v) = el.as_u64() {
                        self.tk.fmt.video.space = iso_23001_matrix_coeffs_to_vlc(v as u8);
                    }
                }
                ebml_id::VIDEO_CHROMA_SIT_HORZ => {
                    if let Some(v) = el.as_u64() {
                        self.video_info.chroma_sit_horizontal = (v as u8) as u32;
                    }
                }
                ebml_id::VIDEO_CHROMA_SIT_VERT => {
                    if let Some(v) = el.as_u64() {
                        self.video_info.chroma_sit_vertical = (v as u8) as u32;
                    }
                }
                ebml_id::VIDEO_COLOUR_MAX_CLL => {
                    if let Some(v) = el.as_u64() {
                        self.tk.fmt.video.lighting.max_cll = v as u16;
                    }
                }
                ebml_id::VIDEO_COLOUR_MAX_FALL => {
                    if let Some(v) = el.as_u64() {
                        self.tk.fmt.video.lighting.max_fall = v as u16;
                    }
                }
                ebml_id::VIDEO_COLOUR_MASTER_META => {
                    if let Some(m_children) = el.as_master() {
                        for sub in m_children {
                            let Some(val) = sub.as_f64() else {
                                continue;
                            };
                            let val_f = val as f32;
                            match sub.id {
                                ebml_id::VIDEO_LUMINANCE_MAX => {
                                    self.tk.fmt.video.mastering.max_luminance =
                                        (val_f * 10_000.0) as u32;
                                }
                                ebml_id::VIDEO_LUMINANCE_MIN => {
                                    self.tk.fmt.video.mastering.min_luminance =
                                        (val_f * 10_000.0) as u32;
                                }
                                ebml_id::VIDEO_G_CHROMA_X => {
                                    self.tk.fmt.video.mastering.primaries[0] =
                                        (val_f * 50_000.0) as u16;
                                }
                                ebml_id::VIDEO_G_CHROMA_Y => {
                                    self.tk.fmt.video.mastering.primaries[1] =
                                        (val_f * 50_000.0) as u16;
                                }
                                ebml_id::VIDEO_B_CHROMA_X => {
                                    self.tk.fmt.video.mastering.primaries[2] =
                                        (val_f * 50_000.0) as u16;
                                }
                                ebml_id::VIDEO_B_CHROMA_Y => {
                                    self.tk.fmt.video.mastering.primaries[3] =
                                        (val_f * 50_000.0) as u16;
                                }
                                ebml_id::VIDEO_R_CHROMA_X => {
                                    self.tk.fmt.video.mastering.primaries[4] =
                                        (val_f * 50_000.0) as u16;
                                }
                                ebml_id::VIDEO_R_CHROMA_Y => {
                                    self.tk.fmt.video.mastering.primaries[5] =
                                        (val_f * 50_000.0) as u16;
                                }
                                ebml_id::VIDEO_WHITE_POINT_CHROMA_X => {
                                    self.tk.fmt.video.mastering.white_point[0] =
                                        (val_f * 50_000.0) as u16;
                                }
                                ebml_id::VIDEO_WHITE_POINT_CHROMA_Y => {
                                    self.tk.fmt.video.mastering.white_point[1] =
                                        (val_f * 50_000.0) as u16;
                                }
                                _ => {}
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn dispatch_audio_children(&mut self, elements: &[EbmlElement]) {
        for el in elements {
            match el.id {
                ebml_id::AUDIO_SAMPLING_FREQ => {
                    if let Some(v) = el.as_f64() {
                        let rate = (v as f32) as u32;
                        self.tk.original_rate = rate;
                        self.tk.fmt.audio.rate = rate;
                    }
                }
                ebml_id::AUDIO_OUTPUT_SAMPLING_FREQ => {
                    if let Some(v) = el.as_f64() {
                        self.tk.fmt.audio.rate = (v as f32) as u32;
                    }
                }
                ebml_id::AUDIO_CHANNELS => {
                    if let Some(v) = el.as_u64() {
                        self.tk.fmt.audio.channels = v as u8;
                    }
                }
                ebml_id::AUDIO_BIT_DEPTH => {
                    if let Some(v) = el.as_u64() {
                        self.tk.fmt.audio.bitspersample = (v as u8) as u32;
                    }
                }
                _ => {}
            }
        }
    }

    fn finalize_video_geometry(&mut self) {
        let mut crop_top = self.video_info.crop_top;
        let mut crop_right = self.video_info.crop_right;
        let mut crop_bottom = self.video_info.crop_bottom;
        let mut crop_left = self.video_info.crop_left;

        let display_unit = self.video_info.display_unit;
        let mut display_width = self.video_info.display_width;
        let mut display_height = self.video_info.display_height;

        if self.video_info.chroma_sit_vertical != 0 || self.video_info.chroma_sit_horizontal != 0 {
            match self.video_info.chroma_sit_vertical {
                0 | 2 => {
                    if self.video_info.chroma_sit_horizontal == 1 {
                        self.tk.fmt.video.chroma_location = VideoChromaLocation::Left;
                    } else if self.video_info.chroma_sit_horizontal == 2 {
                        self.tk.fmt.video.chroma_location = VideoChromaLocation::Center;
                    }
                }
                1 => {
                    if self.video_info.chroma_sit_horizontal == 1 {
                        self.tk.fmt.video.chroma_location = VideoChromaLocation::TopLeft;
                    } else if self.video_info.chroma_sit_horizontal == 2 {
                        self.tk.fmt.video.chroma_location = VideoChromaLocation::TopCenter;
                    }
                }
                _ => {}
            }
        }

        match crop_left.checked_add(crop_right) {
            Some(h_crop) if h_crop < self.tk.fmt.video.width => {}
            _ => {
                crop_left = 0;
                crop_right = 0;
            }
        }
        match crop_top.checked_add(crop_bottom) {
            Some(v_crop) if v_crop < self.tk.fmt.video.height => {}
            _ => {
                crop_top = 0;
                crop_bottom = 0;
            }
        }

        self.tk.fmt.video.x_offset = crop_left;
        self.tk.fmt.video.y_offset = crop_top;
        self.tk.fmt.video.visible_width = self.tk.fmt.video.width - (crop_left + crop_right);
        self.tk.fmt.video.visible_height = self.tk.fmt.video.height - (crop_top + crop_bottom);

        if display_unit == 0 && display_width == 0 {
            display_width = self.tk.fmt.video.width;
        }
        if display_unit == 0 && display_height == 0 {
            display_height = self.tk.fmt.video.height;
        }

        if display_height != 0 && display_width != 0 {
            let vw = self.tk.fmt.video.visible_width as u64;
            let vh = self.tk.fmt.video.visible_height as u64;
            let dw = display_width as u64;
            let dh = display_height as u64;
            match display_unit {
                0..=2 => {
                    let (num, den) = vlc_ureduce(dw * vh, dh * vw, 0);
                    self.tk.fmt.video.sar_num = num;
                    self.tk.fmt.video.sar_den = den;
                }
                3 => {
                    let (den, num) = vlc_ureduce(dh * vw, dw * vh, 0);
                    self.tk.fmt.video.sar_num = num;
                    self.tk.fmt.video.sar_den = den;
                }
                _ => {}
            }
        }
    }
}

fn require_cat(fmt: &EsFormat, expected: EsCategory) -> VlcResult<()> {
    if fmt.cat != expected {
        Err(VlcError::InvalidArg("Mismatching track type".into()))
    } else {
        Ok(())
    }
}

fn v_real_helper(codec: VlcFourcc, tk: &mut MkvTrack) -> VlcResult<()> {
    tk.fmt.codec = codec;
    if tk.extra_data.len() >= 26
        && &tk.extra_data[4..10] == b"VIDORV"
        && (tk.extra_data[10] == b'3' || tk.extra_data[10] == b'4')
        && tk.extra_data[11] == b'0'
    {
        require_cat(&tk.fmt, EsCategory::Video)?;
        tk.fmt.video.frame_rate = ((tk.extra_data[22] as u32) << 24)
            | ((tk.extra_data[23] as u32) << 16)
            | ((tk.extra_data[24] as u32) << 8)
            | (tk.extra_data[25] as u32);
        tk.fmt.video.frame_rate_base = 65536;
    }
    fill_extra_data(tk, 26);
    Ok(())
}

fn a_aac_mpeg_helper(tk: &mut MkvTrack, profile: i32, sbr: bool) -> VlcResult<()> {
    require_cat(&tk.fmt, EsCategory::Audio)?;
    const SAMPLE_RATES: [u32; 16] = [
        96000, 88200, 64000, 48000, 44100, 32000, 24000, 22050, 16000, 12000, 11025, 8000, 7350,
        0, 0, 0,
    ];
    tk.fmt.codec = VLC_CODEC_MP4A;
    let srate_idx = SAMPLE_RATES[..13]
        .iter()
        .position(|&r| r == tk.original_rate)
        .unwrap_or(13) as u8;

    let mut extra = Vec::with_capacity(if sbr { 5 } else { 2 });
    extra.push((((profile + 1) as u8) << 3) | ((srate_idx & 0x0e) >> 1));
    extra.push(((srate_idx & 0x01) << 7) | (tk.fmt.audio.channels << 3));

    if sbr {
        let sync_ext_type: u16 = 0x2B7;
        let dsri = SAMPLE_RATES[..13]
            .iter()
            .position(|&r| r == tk.fmt.audio.rate)
            .unwrap_or(13) as u8;
        extra.push(((sync_ext_type >> 3) & 0xFF) as u8);
        extra.push((((sync_ext_type & 0x7) << 5) as u8) | 5);
        extra.push((1 << 7) | (dsri << 3));
    }
    tk.fmt.extra = extra;
    Ok(())
}

fn a_pcm_helper(tk: &mut MkvTrack, codec: VlcFourcc) -> VlcResult<()> {
    require_cat(&tk.fmt, EsCategory::Audio)?;
    tk.fmt.codec = codec;
    tk.fmt.audio.blockalign =
        ((tk.fmt.audio.bitspersample + 7) / 8) * (tk.fmt.audio.channels as u32);
    Ok(())
}

fn a_real_is_valid(tk: &mut MkvTrack) -> VlcResult<bool> {
    require_cat(&tk.fmt, EsCategory::Audio)?;
    if tk.extra_data.len() <= SIZEOF_REALAUDIO_PRIVATE {
        return Ok(false);
    }
    if &tk.extra_data[0..3] != b".ra" {
        tk.fmt.codec = VLC_CODEC_UNKNOWN;
        return Ok(false);
    }
    Ok(true)
}

fn a_real_helper(tk: &mut MkvTrack, codec: VlcFourcc) -> VlcResult<()> {
    tk.fmt.codec = codec;
    let ra = CookPrivateTrackData::parse(&tk.extra_data)?;
    tk.fmt.audio.blockalign = if codec == VLC_CODEC_COOK || codec == VLC_CODEC_ATRAC3 {
        ra.subpacket_size as u32
    } else {
        ra.coded_frame_size
    };
    tk.fmt.audio.rate = ra.rate as u32;
    tk.fmt.audio.bitspersample = ra.bitspersample as u32;
    tk.fmt.audio.channels = ra.channels as u8;
    tk.cook_data = Some(ra);
    let offset = if tk.fmt.codec == VLC_CODEC_RA_288 { 0 } else { 78 };
    fill_extra_data(tk, offset);
    Ok(())
}

impl fmt::Display for SeekHeadItemKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cues => write!(f, "Cues"),
            Self::Info => write!(f, "Info"),
            Self::Chapters => write!(f, "Chapters"),
            Self::Tags => write!(f, "Tags"),
            Self::SeekHead => write!(f, "SeekHead"),
            Self::Tracks => write!(f, "Tracks"),
            Self::Attachments => write!(f, "Attachments"),
        }
    }
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_seek_head_and_info_parsing() {
        let mut seg = MatroskaSegment::new(100, DemuxConfig::new());

        let seek_head = EbmlElement::master(
            ebml_id::SEEK_HEAD,
            vec![
                EbmlElement::master(
                    ebml_id::SEEK,
                    vec![
                        EbmlElement::binary(ebml_id::SEEK_ID, vec![0x15, 0x49, 0xA9, 0x66]),
                        EbmlElement::uint(ebml_id::SEEK_POSITION, 20),
                    ],
                ),
                EbmlElement::master(
                    ebml_id::SEEK,
                    vec![
                        EbmlElement::binary(ebml_id::SEEK_ID, vec![0x1F, 0x43, 0xB6, 0x75]),
                        EbmlElement::uint(ebml_id::SEEK_POSITION, 500),
                    ],
                ),
            ],
        );
        seg.parse_seek_head(&seek_head);
        assert_eq!(seg.seekhead_count, 1);
        assert_eq!(
            seg.seek_items,
            vec![SeekHeadEntry {
                kind: SeekHeadItemKind::Info,
                global_position: 120,
            }]
        );
        assert_eq!(seg.seeker.cluster_positions, vec![600]);

        let info = EbmlElement::master(
            ebml_id::INFO,
            vec![
                EbmlElement::uint(ebml_id::TIMESTAMP_SCALE, 1_000_000),
                EbmlElement::float(ebml_id::DURATION, 2500.0),
                EbmlElement::utf8(ebml_id::TITLE, "Test Matroska"),
                EbmlElement::utf8(ebml_id::WRITING_APP, "mkvmerge v70.0.0"),
            ],
        );
        seg.parse_info(&info);
        assert_eq!(seg.duration, vlc_tick_from_ms(2500));
        assert_eq!(seg.title.as_deref(), Some("Test Matroska"));
        assert_eq!(seg.meta.get("title"), Some("Test Matroska"));
    }

    #[test]
    fn test_video_track_crop_sar_dovi_and_hevc_fix() {
        let mut seg = MatroskaSegment::new(0, DemuxConfig::new());
        let info = EbmlElement::master(
            ebml_id::INFO,
            vec![EbmlElement::utf8(ebml_id::WRITING_APP, "mkvmerge v15.0.0")],
        );
        seg.parse_info(&info);

        // Broken mkvmerge < 16 HEVC extra_data[0] == 0 with non-zero bytes 1..2
        let hevc_extra = vec![0x00, 0x01, 0x02, 0x03];
        // DoVi config: major=1, minor=0, profile=8, level=6, rpu=1, el=0, bl=1 => flags = (8<<9)|(6<<3)|(1<<2)|1 = 0x1035
        let dovi_extra = vec![1, 0, 0x10, 0x35, 0x14];

        let tracks = EbmlElement::master(
            ebml_id::TRACKS,
            vec![EbmlElement::master(
                ebml_id::TRACK_ENTRY,
                vec![
                    EbmlElement::uint(ebml_id::TRACK_NUMBER, 1),
                    EbmlElement::uint(ebml_id::TRACK_TYPE, TRACK_TYPE_VIDEO as u64),
                    EbmlElement::string(ebml_id::CODEC_ID, "V_MPEGH/ISO/HEVC"),
                    EbmlElement::binary(ebml_id::CODEC_PRIVATE, hevc_extra),
                    EbmlElement::string(ebml_id::LANGUAGE_IETF, "fr-FR"),
                    EbmlElement::master(
                        ebml_id::BLOCK_ADDITION_MAPPING,
                        vec![
                            EbmlElement::uint(
                                ebml_id::BLOCK_ADD_ID_TYPE,
                                u32::from_be_bytes(*b"dvvC") as u64,
                            ),
                            EbmlElement::binary(ebml_id::BLOCK_ADD_ID_EXTRA_DATA, dovi_extra),
                        ],
                    ),
                    EbmlElement::master(
                        ebml_id::TRACK_VIDEO,
                        vec![
                            EbmlElement::uint(ebml_id::VIDEO_PIXEL_WIDTH, 1920),
                            EbmlElement::uint(ebml_id::VIDEO_PIXEL_HEIGHT, 1088),
                            EbmlElement::uint(ebml_id::VIDEO_PIXEL_CROP_BOTTOM, 8),
                            EbmlElement::uint(ebml_id::VIDEO_DISPLAY_WIDTH, 1920),
                            EbmlElement::uint(ebml_id::VIDEO_DISPLAY_HEIGHT, 1080),
                            EbmlElement::master(
                                ebml_id::VIDEO_COLOUR,
                                vec![
                                    EbmlElement::uint(ebml_id::VIDEO_COLOUR_RANGE, 1),
                                    EbmlElement::uint(ebml_id::VIDEO_COLOUR_TRANSFER, 16),
                                    EbmlElement::uint(ebml_id::VIDEO_COLOUR_PRIMARIES, 9),
                                    EbmlElement::uint(ebml_id::VIDEO_COLOUR_MATRIX, 9),
                                ],
                            ),
                        ],
                    ),
                ],
            )],
        );

        seg.parse_tracks(&tracks);
        let tk = seg.tracks.get(&1).expect("track 1 present");
        assert_eq!(tk.fmt.codec, VLC_CODEC_HEVC);
        assert_eq!(tk.fmt.extra[0], 0x01);
        assert_eq!(tk.fmt.language.as_deref(), Some("fr"));
        assert_eq!(tk.fmt.video.visible_width, 1920);
        assert_eq!(tk.fmt.video.visible_height, 1080);
        assert_eq!(tk.fmt.video.sar_num, 1);
        assert_eq!(tk.fmt.video.sar_den, 1);
        assert_eq!(tk.fmt.video.transfer, VideoTransferFunc::SmpteSt2084);
        assert_eq!(tk.fmt.video.primaries, VideoColorPrimaries::Bt2020);
        assert_eq!(tk.fmt.video.space, VideoColorSpace::Bt2020);
        assert_eq!(tk.fmt.video.dovi.profile, 8);
        assert_eq!(tk.fmt.video.dovi.level, 6);
        assert!(tk.fmt.video.dovi.rpu_present);
        assert!(!tk.fmt.video.dovi.el_present);
        assert!(tk.fmt.video.dovi.bl_present);
        assert_eq!(tk.fmt.video.dovi.bl_signal_compatibility_id, 1);
        assert_eq!(tk.fmt.video.dovi.md_compression, 1);
    }

    #[test]
    fn test_audio_aac_sbr_alac_and_opus_xiph_packing() {
        let mut seg = MatroskaSegment::new(0, DemuxConfig::new());

        let tracks = EbmlElement::master(
            ebml_id::TRACKS,
            vec![
                EbmlElement::master(
                    ebml_id::TRACK_ENTRY,
                    vec![
                        EbmlElement::uint(ebml_id::TRACK_NUMBER, 2),
                        EbmlElement::uint(ebml_id::TRACK_TYPE, TRACK_TYPE_AUDIO as u64),
                        EbmlElement::string(ebml_id::CODEC_ID, "A_AAC/MPEG4/LC/SBR"),
                        EbmlElement::master(
                            ebml_id::TRACK_AUDIO,
                            vec![
                                EbmlElement::float(ebml_id::AUDIO_SAMPLING_FREQ, 24000.0),
                                EbmlElement::float(ebml_id::AUDIO_OUTPUT_SAMPLING_FREQ, 48000.0),
                                EbmlElement::uint(ebml_id::AUDIO_CHANNELS, 2),
                            ],
                        ),
                    ],
                ),
                EbmlElement::master(
                    ebml_id::TRACK_ENTRY,
                    vec![
                        EbmlElement::uint(ebml_id::TRACK_NUMBER, 3),
                        EbmlElement::uint(ebml_id::TRACK_TYPE, TRACK_TYPE_AUDIO as u64),
                        EbmlElement::string(ebml_id::CODEC_ID, "A_ALAC"),
                        EbmlElement::binary(ebml_id::CODEC_PRIVATE, vec![0xAA; 24]),
                    ],
                ),
                EbmlElement::master(
                    ebml_id::TRACK_ENTRY,
                    vec![
                        EbmlElement::uint(ebml_id::TRACK_NUMBER, 4),
                        EbmlElement::uint(ebml_id::TRACK_TYPE, TRACK_TYPE_AUDIO as u64),
                        EbmlElement::string(ebml_id::CODEC_ID, "A_OPUS"),
                        EbmlElement::binary(ebml_id::CODEC_PRIVATE, b"OpusHead\x01\x02".to_vec()),
                    ],
                ),
            ],
        );

        seg.parse_tracks(&tracks);

        let aac = seg.tracks.get(&2).unwrap();
        assert_eq!(aac.fmt.codec, VLC_CODEC_MP4A);
        // LC (profile 1 -> 2) @ 24kHz (idx 6), ch=2; SBR 48kHz (idx 3)
        assert_eq!(aac.fmt.extra, vec![0x13, 0x10, 0x56, 0xE5, 0x98]);

        let alac = seg.tracks.get(&3).unwrap();
        assert_eq!(alac.fmt.codec, VLC_CODEC_ALAC);
        assert_eq!(alac.fmt.extra.len(), 36);
        assert_eq!(&alac.fmt.extra[0..12], &[0, 0, 0, 36, b'a', b'l', b'a', b'c', 0, 0, 0, 24]);

        let opus = seg.tracks.get(&4).unwrap();
        assert_eq!(opus.fmt.codec, VLC_CODEC_OPUS);
        assert_eq!(opus.fmt.audio.rate, 48000);
        assert!(opus.no_duration);
        assert_eq!(opus.fmt.extra[0], 1); // 2 packets -> count-1 == 1
        assert_eq!(opus.fmt.extra[1], 10); // OpusHead len
        assert_eq!(&opus.fmt.extra[2..12], b"OpusHead\x01\x02");
        assert_eq!(&opus.fmt.extra[12..20], b"OpusTags");
    }

    #[test]
    fn test_subtitles_chapters_attachments_and_cluster() {
        let mut seg = MatroskaSegment::new(0, DemuxConfig::new());

        let vobsub_extra = b"size: 720x480\npalette: 000000, ffffff, 112233, 445566, 778899, aabbcc, ddeeff, 010203, 040506, 070809, 0a0b0c, 0d0e0f, 102030, 405060, 708090, abcdef\n";
        let tracks = EbmlElement::master(
            ebml_id::TRACKS,
            vec![
                EbmlElement::master(
                    ebml_id::TRACK_ENTRY,
                    vec![
                        EbmlElement::uint(ebml_id::TRACK_NUMBER, 5),
                        EbmlElement::uint(ebml_id::TRACK_TYPE, TRACK_TYPE_SUBTITLE as u64),
                        EbmlElement::string(ebml_id::CODEC_ID, "S_VOBSUB"),
                        EbmlElement::binary(ebml_id::CODEC_PRIVATE, vobsub_extra.to_vec()),
                    ],
                ),
                EbmlElement::master(
                    ebml_id::TRACK_ENTRY,
                    vec![
                        EbmlElement::uint(ebml_id::TRACK_NUMBER, 6),
                        EbmlElement::uint(ebml_id::TRACK_TYPE, TRACK_TYPE_SUBTITLE as u64),
                        EbmlElement::string(ebml_id::CODEC_ID, "S_DVBSUB"),
                        EbmlElement::binary(ebml_id::CODEC_PRIVATE, vec![0x00, 0x01, 0x00, 0x02]),
                    ],
                ),
            ],
        );
        seg.parse_tracks(&tracks);
        let vob = seg.tracks.get(&5).unwrap();
        assert_eq!(vob.fmt.codec, VLC_CODEC_SPU);
        assert_eq!(vob.fmt.subs.spu.original_frame_width, 720);
        assert_eq!(vob.fmt.subs.spu.original_frame_height, 480);
        assert!(vob.fmt.subs.spu.has_palette);

        let dvb = seg.tracks.get(&6).unwrap();
        assert_eq!(dvb.fmt.codec, VLC_CODEC_DVBS);
        assert_eq!(dvb.fmt.subs.dvb_id, 0x0002_0001);

        let attachments = EbmlElement::master(
            ebml_id::ATTACHMENTS,
            vec![EbmlElement::master(
                ebml_id::ATTACHED,
                vec![
                    EbmlElement::utf8(ebml_id::FILE_NAME, "cover.jpg"),
                    EbmlElement::string(ebml_id::MIME_TYPE, "image/jpeg"),
                    EbmlElement::binary(ebml_id::FILE_DATA, vec![0xFF, 0xD8, 0xFF]),
                ],
            )],
        );
        seg.parse_attachments(&attachments);
        assert_eq!(seg.stored_attachments.len(), 1);
        assert_eq!(seg.meta.get("artwork_url"), Some("attachment://cover.jpg"));

        let chapters = EbmlElement::master(
            ebml_id::CHAPTERS,
            vec![EbmlElement::master(
                ebml_id::EDITION_ENTRY,
                vec![
                    EbmlElement::uint(ebml_id::EDITION_UID, 42),
                    EbmlElement::uint(ebml_id::EDITION_FLAG_DEFAULT, 1),
                    EbmlElement::master(
                        ebml_id::CHAPTER_ATOM,
                        vec![
                            EbmlElement::uint(ebml_id::CHAPTER_UID, 7),
                            EbmlElement::uint(ebml_id::CHAPTER_TIME_START, 5_000_000_000),
                            EbmlElement::master(
                                ebml_id::CHAPTER_DISPLAY,
                                vec![EbmlElement::utf8(ebml_id::CHAPTER_STRING, "Intro")],
                            ),
                        ],
                    ),
                ],
            )],
        );
        seg.parse_chapters(&chapters);
        assert_eq!(seg.stored_editions.len(), 1);
        assert_eq!(seg.stored_editions[0].sub_chapters[0].name, " Intro");
        assert_eq!(
            seg.stored_editions[0].sub_chapters[0].start_time,
            vlc_tick_from_sec(5)
        );

        let cluster = EbmlElement::master(
            ebml_id::CLUSTER,
            vec![EbmlElement::uint(ebml_id::CLUSTER_TIMESTAMP, 1200)],
        );
        assert!(seg.parse_cluster(&cluster, true));
        assert_eq!(seg.mk_start_time, vlc_tick_from_ms(1200));
    }

    #[test]
    fn test_ebml_vint_and_raw_parse_roundtrip() {
        // SeekHead with one Seek entry: SeekID=Info (0x1549A966), SeekPosition=42
        let seek_id = [0x53, 0xAB, 0x84, 0x15, 0x49, 0xA9, 0x66];
        let seek_pos = [0x53, 0xAC, 0x81, 42];
        let mut seek_payload = Vec::new();
        seek_payload.extend_from_slice(&seek_id);
        seek_payload.extend_from_slice(&seek_pos);

        let mut seekhead_payload = Vec::new();
        seekhead_payload.extend_from_slice(&[0x4D, 0xBB]); // Seek ID
        seekhead_payload.push(0x80 | (seek_payload.len() as u8));
        seekhead_payload.extend_from_slice(&seek_payload);

        let children =
            parse_ebml_children(&seekhead_payload, 0, is_known_matroska_master).unwrap();
        let sh = EbmlElement::master(ebml_id::SEEK_HEAD, children);

        let mut seg = MatroskaSegment::new(1000, DemuxConfig::new());
        seg.parse_seek_head(&sh);
        assert_eq!(seg.seek_items.len(), 1);
        assert_eq!(seg.seek_items[0].kind, SeekHeadItemKind::Info);
        assert_eq!(seg.seek_items[0].global_position, 1042);
    }
}
