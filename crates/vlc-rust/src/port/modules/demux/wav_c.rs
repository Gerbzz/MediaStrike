//! Pure-Rust port of `videolan/vlc` `modules/demux/wav.c` (`WAV demuxer`).
//!
//! Original C module:
//! - Upstream path: `modules/demux/wav.c`
//! - Copyright (C) 2001-2008 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::cmp::Ordering;
use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin ()` in `modules/demux/wav.c`.
pub const MODULE_DESCRIPTION: &str = "WAV demuxer";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_SCORE: i32 = 142;

/// Maximum WAV channel count supported by this demuxer (`WAV_CHAN_MAX`).
pub const WAV_CHAN_MAX: u32 = 32;
/// Maximum input channel count (`INPUT_CHAN_MAX` in `vlc_es.h`).
pub const INPUT_CHAN_MAX: u32 = 64;
/// Maximum mapped audio output channels (`AOUT_CHAN_MAX` in `vlc_es.h`).
pub const AOUT_CHAN_MAX: usize = 15;

// ---------------------------------------------------------------------------
// Audio channel bitmasks (`vlc_es.h` & `vlc_codecs.h`)
// ---------------------------------------------------------------------------

pub const AOUT_CHAN_FRONT_CENTER: u32 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u32 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u32 = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u32 = 1 << 3;
pub const AOUT_CHAN_REARCENTER: u32 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u32 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u32 = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u32 = 1 << 7;
pub const AOUT_CHAN_SIDE_LEFT: u32 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u32 = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: u32 = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u32 = 1 << 11;
pub const AOUT_CHAN_FRONT_LFE_LEFT: u32 = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: u32 = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u32 = 1 << 14;

pub const AOUT_CHAN_LEFT: u32 = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: u32 = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: u32 = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: u32 = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: u32 = AOUT_CHAN_FRONT_LFE_LEFT;
pub const AOUT_CHANS_MONO: u32 = AOUT_CHAN_CENTER;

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
pub const WAVE_SPEAKER_TOP_BACK_LEFT: u32 = 0x8000;
pub const WAVE_SPEAKER_TOP_BACK_CENTER: u32 = 0x10000;
pub const WAVE_SPEAKER_TOP_BACK_RIGHT: u32 = 0x20000;

/// VLC internal WG4 audio channel order (`pi_vlc_chan_order_wg4` in `vlc_aout.h`),
/// terminated by `0`.
pub const PI_VLC_CHAN_ORDER_WG4: [u32; AOUT_CHAN_MAX + 1] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_FRONT_LEFT_CENTER,
    AOUT_CHAN_FRONT_RIGHT_CENTER,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_TOP_CENTER,
    AOUT_CHAN_TOP_FRONT_CENTER,
    AOUT_CHAN_TOP_FRONT_LEFT,
    AOUT_CHAN_TOP_FRONT_RIGHT,
    0,
];

/// WAVEFORMATEXTENSIBLE channel order expressed as VLC channels (`vlc_wave_channel_order`),
/// terminated by `0`.
pub const VLC_WAVE_CHANNEL_ORDER: [u32; AOUT_CHAN_MAX + 1] = [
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
    0,
];

/// Speaker flag remapping table (`wfx_remapping` in `windows_audio_commons.h`).
pub const WFX_REMAPPING: [(u32, u32); 15] = [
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

// ---------------------------------------------------------------------------
// FourCC Codec Constants (`vlc_fourcc.h`)
// ---------------------------------------------------------------------------

pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc::from_bytes(*b"undf");
pub const VLC_FOURCC_ARAW: VlcFourcc = VlcFourcc::from_bytes(*b"araw");
pub const VLC_FOURCC_AFLT: VlcFourcc = VlcFourcc::from_bytes(*b"aflt");
pub const VLC_FOURCC_ULAW: VlcFourcc = VlcFourcc::from_bytes(*b"ulaw");
pub const VLC_FOURCC_TWOS: VlcFourcc = VlcFourcc::from_bytes(*b"twos");
pub const VLC_FOURCC_SOWT: VlcFourcc = VlcFourcc::from_bytes(*b"sowt");

pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64L;
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32L;

pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_ADPCM_MS: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x00, 0x02]);
pub const VLC_CODEC_ADPCM_IMA_WAV: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x00, 0x11]);
pub const VLC_CODEC_ADPCM_YAMAHA: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x00, 0x20]);
pub const VLC_CODEC_ADPCM_DK4: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x00, 0x61]);
pub const VLC_CODEC_ADPCM_DK3: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x00, 0x62]);
pub const VLC_CODEC_ADPCM_CREATIVE: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x00, 0xC0]);
pub const VLC_CODEC_ADPCM_G726: VlcFourcc = VlcFourcc::from_bytes(*b"g726");
pub const VLC_CODEC_TRUESPEECH: VlcFourcc = VlcFourcc::from_bytes([0x22, 0x00, 0x00, 0x00]);
pub const VLC_CODEC_GSM_MS: VlcFourcc = VlcFourcc::from_bytes(*b"agsm");
pub const VLC_CODEC_G723_1: VlcFourcc = VlcFourcc::from_bytes([b'g', b'7', b'2', 0x31]);
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_AMR_NB: VlcFourcc = VlcFourcc::from_bytes(*b"samr");
pub const VLC_CODEC_AMR_WB: VlcFourcc = VlcFourcc::from_bytes(*b"sawb");
pub const VLC_CODEC_SIPR: VlcFourcc = VlcFourcc::from_bytes(*b"sipr");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_WMA1: VlcFourcc = VlcFourcc::from_bytes(*b"WMA1");
pub const VLC_CODEC_WMA2: VlcFourcc = VlcFourcc::from_bytes(*b"WMA2");
pub const VLC_CODEC_WMAP: VlcFourcc = VlcFourcc::from_bytes(*b"WMAP");
pub const VLC_CODEC_WMAL: VlcFourcc = VlcFourcc::from_bytes(*b"WMAL");
pub const VLC_CODEC_WMAS: VlcFourcc = VlcFourcc::from_bytes(*b"WMAS");
pub const VLC_CODEC_ATRAC3: VlcFourcc = VlcFourcc::from_bytes(*b"atrc");
pub const VLC_CODEC_ATRAC3P: VlcFourcc = VlcFourcc::from_bytes(*b"atrp");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_ALAC: VlcFourcc = VlcFourcc::from_bytes(*b"alac");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
pub const VLC_CODEC_SPEEX: VlcFourcc = VlcFourcc::from_bytes(*b"spx ");
pub const VLC_CODEC_FLAC: VlcFourcc = VlcFourcc::from_bytes(*b"flac");
pub const VLC_CODEC_ULEAD_DV_AUDIO_NTSC: VlcFourcc =
    VlcFourcc::from_bytes([b'm', b's', 0x02, 0x15]);
pub const VLC_CODEC_ULEAD_DV_AUDIO_PAL: VlcFourcc =
    VlcFourcc::from_bytes([b'm', b's', 0x02, 0x16]);
pub const VLC_CODEC_IMC: VlcFourcc = VlcFourcc::from_bytes([0x01, 0x04, 0x00, 0x00]);
pub const VLC_CODEC_INDEO_AUDIO: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x04, 0x02]);
pub const VLC_CODEC_METASOUND: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x00, 0x75]);
pub const VLC_CODEC_ON2AVC: VlcFourcc = VlcFourcc::from_bytes([b'm', b's', 0x05, 0x00]);
pub const VLC_CODEC_DFPWM: VlcFourcc = VlcFourcc::from_bytes(*b"DFPW");

// ---------------------------------------------------------------------------
// WAVE Format Tags & GUIDs (`vlc_codecs.h`)
// ---------------------------------------------------------------------------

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

/// Microsoft/RIFF GUID (`GUID` / `vlc_guid_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    /// Parses a 16-byte little-endian `GUID` from a byte slice.
    pub fn from_le_bytes(b: &[u8]) -> Option<Self> {
        if b.len() < 16 {
            return None;
        }
        Some(Self {
            data1: u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            data2: u16::from_le_bytes([b[4], b[5]]),
            data3: u16::from_le_bytes([b[6], b[7]]),
            data4: [b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]],
        })
    }

    /// Compares `Data2`, `Data3`, and `Data4` (`guidcmpbase`).
    pub fn eq_base(&self, other: &Self) -> bool {
        self.data2 == other.data2 && self.data3 == other.data3 && self.data4 == other.data4
    }
}

pub const VLC_KSDATAFORMAT_SUBTYPE_ATRAC3P: Guid = Guid {
    data1: 0xE923_AABF,
    data2: 0xCB58,
    data3: 0x4471,
    data4: [0xA1, 0x19, 0xFF, 0xFA, 0x01, 0xE4, 0xCE, 0x62],
};

pub const VLC_KSDATAFORMAT_SUBTYPE_UNKNOWN: Guid = Guid {
    data1: 0x0000_0000,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0x00; 8],
};

pub const VLC_WAVEFORMATEX_GUIDBASE: Guid = Guid {
    data1: 0x0000_0000,
    data2: 0x0000,
    data3: 0x0010,
    data4: [0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71],
};

pub const VLC_AMBISONIC_SUBTYPE_PCM: Guid = Guid {
    data1: 0x0000_0001,
    data2: 0x0721,
    data3: 0x11D3,
    data4: [0x86, 0x44, 0xC8, 0xC1, 0xCA, 0x00, 0x00, 0x00],
};

pub const VLC_AMBISONIC_SUBTYPE_IEEE_FLOAT: Guid = Guid {
    data1: 0x0000_0003,
    data2: 0x0721,
    data3: 0x11D3,
    data4: [0x86, 0x44, 0xC8, 0xC1, 0xCA, 0x00, 0x00, 0x00],
};

pub const VLC_DFPWM_SUBTYPE: Guid = Guid {
    data1: 0x38FA_C13A,
    data2: 0x1D81,
    data3: 0x6143,
    data4: [0xA4, 0x0D, 0xCE, 0x53, 0xCA, 0x60, 0x7C, 0xD1],
};

/// `WAVEFORMATEX` header (18 bytes on disk; `cbSize` defaults to 0 for 16-byte PCM fmt chunks).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WaveFormatEx {
    pub w_format_tag: u16,
    pub n_channels: u16,
    pub n_samples_per_sec: u32,
    pub n_avg_bytes_per_sec: u32,
    pub n_block_align: u16,
    pub w_bits_per_sample: u16,
    pub cb_size: u16,
}

impl WaveFormatEx {
    /// Wire size of `WAVEFORMATEX` (`sizeof(WAVEFORMATEX)`).
    pub const SIZE: usize = 18;

    /// Parses a `WAVEFORMATEX` from at least 16 bytes (padding `cbSize` to 0 if length < 18).
    pub fn from_le_bytes(b: &[u8]) -> Option<Self> {
        if b.len() < 16 {
            return None;
        }
        let cb_size = if b.len() >= 18 {
            u16::from_le_bytes([b[16], b[17]])
        } else {
            0
        };
        Some(Self {
            w_format_tag: u16::from_le_bytes([b[0], b[1]]),
            n_channels: u16::from_le_bytes([b[2], b[3]]),
            n_samples_per_sec: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            n_avg_bytes_per_sec: u32::from_le_bytes([b[8], b[9], b[10], b[11]]),
            n_block_align: u16::from_le_bytes([b[12], b[13]]),
            w_bits_per_sample: u16::from_le_bytes([b[14], b[15]]),
            cb_size,
        })
    }
}

/// `WAVEFORMATEXTENSIBLE` header (40 bytes on disk).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WaveFormatExtensible {
    pub format: WaveFormatEx,
    /// `wValidBitsPerSample` / `wSamplesPerBlock` / `wReserved`.
    pub samples: u16,
    pub dw_channel_mask: u32,
    pub sub_format: Guid,
}

impl WaveFormatExtensible {
    /// Wire size of `WAVEFORMATEXTENSIBLE` (`sizeof(WAVEFORMATEXTENSIBLE)`).
    pub const SIZE: usize = 40;

    /// Parses a `WAVEFORMATEXTENSIBLE` from at least 40 bytes.
    pub fn from_le_bytes(b: &[u8]) -> Option<Self> {
        if b.len() < Self::SIZE {
            return None;
        }
        let format = WaveFormatEx::from_le_bytes(b)?;
        let samples = u16::from_le_bytes([b[18], b[19]]);
        let dw_channel_mask = u32::from_le_bytes([b[20], b[21], b[22], b[23]]);
        let sub_format = Guid::from_le_bytes(&b[24..40])?;
        Some(Self {
            format,
            samples,
            dw_channel_mask,
            sub_format,
        })
    }
}

/// Maps a 16-bit WAVE format tag to `(VlcFourcc, name)` (`wf_tag_to_fourcc`).
pub fn wf_tag_to_fourcc(tag: u16) -> (VlcFourcc, &'static str) {
    match tag {
        WAVE_FORMAT_PCM => (VLC_FOURCC_ARAW, "Raw audio"),
        WAVE_FORMAT_ADPCM => (VLC_CODEC_ADPCM_MS, "ADPCM"),
        WAVE_FORMAT_IEEE_FLOAT => (VLC_FOURCC_AFLT, "IEEE Float audio"),
        WAVE_FORMAT_ALAW => (VLC_CODEC_ALAW, "A-Law"),
        WAVE_FORMAT_MULAW => (VLC_CODEC_MULAW, "Mu-Law"),
        WAVE_FORMAT_IMA_ADPCM => (VLC_CODEC_ADPCM_IMA_WAV, "Ima-ADPCM"),
        WAVE_FORMAT_CREATIVE_ADPCM => (VLC_CODEC_ADPCM_CREATIVE, "Creative ADPCM"),
        WAVE_FORMAT_YAMAHA_ADPCM => (VLC_CODEC_ADPCM_YAMAHA, "Yamaha ADPCM"),
        WAVE_FORMAT_TRUESPEECH => (VLC_CODEC_TRUESPEECH, "Truespeech"),
        WAVE_FORMAT_GSM610 => (VLC_CODEC_GSM_MS, "Microsoft WAV GSM"),
        WAVE_FORMAT_MSNAUDIO => (VLC_CODEC_GSM_MS, "Microsoft MSN Audio"),
        WAVE_FORMAT_SHARP_G726 | WAVE_FORMAT_G726_ADPCM => (VLC_CODEC_ADPCM_G726, "G.726 ADPCM"),
        WAVE_FORMAT_G723_1 => (VLC_CODEC_G723_1, "G.723.1"),
        WAVE_FORMAT_MSG723 => (VLC_CODEC_G723_1, "Microsoft G.723 [G723.1]"),
        WAVE_FORMAT_VIVOG723 => (VLC_CODEC_G723_1, "Vivo G.723.1"),
        WAVE_FORMAT_MPEGLAYER3 => (VLC_CODEC_MP3, "Mpeg Audio Layer 3"),
        WAVE_FORMAT_MPEG => (VLC_CODEC_MPGA, "Mpeg Audio"),
        WAVE_FORMAT_AMR_NARROWBAND | WAVE_FORMAT_AMR_NB | WAVE_FORMAT_AMR_NB_2 => {
            (VLC_CODEC_AMR_NB, "AMR NB")
        }
        WAVE_FORMAT_AMR_WIDEBAND | WAVE_FORMAT_AMR_WB => (VLC_CODEC_AMR_WB, "AMR Wideband"),
        WAVE_FORMAT_SIPRO => (VLC_CODEC_SIPR, "Sipr Audio"),
        WAVE_FORMAT_A52 => (VLC_CODEC_A52, "DVM AC-3"),
        WAVE_FORMAT_WMA1 => (VLC_CODEC_WMA1, "Window Media Audio v1"),
        WAVE_FORMAT_WMA2 => (VLC_CODEC_WMA2, "Window Media Audio v2"),
        WAVE_FORMAT_WMAP => (VLC_CODEC_WMAP, "Window Media Audio 9 Professional"),
        WAVE_FORMAT_WMAL => (VLC_CODEC_WMAL, "Window Media Audio 9 Lossless"),
        WAVE_FORMAT_WMAS => (VLC_CODEC_WMAS, "Window Media Audio 9 Speech"),
        WAVE_FORMAT_ATRAC3 | WAVE_FORMAT_SONY_ATRAC3 => (VLC_CODEC_ATRAC3, "Sony Atrac3"),
        WAVE_FORMAT_DK3 => (VLC_CODEC_ADPCM_DK3, "Duck DK3"),
        WAVE_FORMAT_DK4 => (VLC_CODEC_ADPCM_DK4, "Duck DK4"),
        WAVE_FORMAT_DTSINC_DTS | WAVE_FORMAT_DTS => (VLC_CODEC_DTS, "DTS Coherent Acoustics"),
        WAVE_FORMAT_DIVIO_AAC => (VLC_CODEC_MP4A, "MPEG-4 Audio (Divio)"),
        WAVE_FORMAT_QNAP_ADTS | WAVE_FORMAT_AAC_ADTS => (VLC_CODEC_MP4A, "MPEG-4 ADTS Audio"),
        WAVE_FORMAT_AAC_LATM => (VLC_CODEC_MP4A, "MPEG-4 LATM Audio"),
        WAVE_FORMAT_AAC
        | WAVE_FORMAT_AAC_2
        | WAVE_FORMAT_AAC_MS
        | WAVE_FORMAT_HEAAC
        | WAVE_FORMAT_AVCODEC_AAC => (VLC_CODEC_MP4A, "MPEG-4 Audio"),
        WAVE_FORMAT_ALAC => (VLC_CODEC_ALAC, "Apple Lossless"),
        WAVE_FORMAT_OPUS => (VLC_CODEC_OPUS, "Opus Audio"),
        WAVE_FORMAT_VORBIS => (VLC_CODEC_VORBIS, "Vorbis Audio"),
        WAVE_FORMAT_VORB_1 => (VlcFourcc::from_bytes(*b"vor1"), "Vorbis 1 Audio"),
        WAVE_FORMAT_VORB_1PLUS => (VlcFourcc::from_bytes(*b"vo1+"), "Vorbis 1+ Audio"),
        WAVE_FORMAT_VORB_2 => (VlcFourcc::from_bytes(*b"vor2"), "Vorbis 2 Audio"),
        WAVE_FORMAT_VORB_2PLUS => (VlcFourcc::from_bytes(*b"vo2+"), "Vorbis 2+ Audio"),
        WAVE_FORMAT_VORB_3 => (VlcFourcc::from_bytes(*b"vor3"), "Vorbis 3 Audio"),
        WAVE_FORMAT_VORB_3PLUS => (VlcFourcc::from_bytes(*b"vo3+"), "Vorbis 3+ Audio"),
        WAVE_FORMAT_SPEEX => (VLC_CODEC_SPEEX, "Speex Audio"),
        WAVE_FORMAT_FLAC => (VLC_CODEC_FLAC, "FLAC Audio"),
        WAVE_FORMAT_GSM_AMR_FIXED => (VLC_CODEC_AMR_NB, "GSM-AMR Audio CBR, no SID"),
        WAVE_FORMAT_GSM_AMR => (VLC_CODEC_AMR_NB, "GSM-AMR Audio VBR, SID"),
        WAVE_FORMAT_ULEAD_DV_AUDIO_NTSC => {
            (VLC_CODEC_ULEAD_DV_AUDIO_NTSC, "Ulead DV audio NTSC")
        }
        WAVE_FORMAT_ULEAD_DV_AUDIO_PAL => (VLC_CODEC_ULEAD_DV_AUDIO_PAL, "Ulead DV audio PAL"),
        WAVE_FORMAT_IMC => (VLC_CODEC_IMC, "IMC"),
        WAVE_FORMAT_INDEO_AUDIO => (VLC_CODEC_INDEO_AUDIO, "Indeo Audio Coder"),
        WAVE_FORMAT_VOXWARE_RT29 => (VLC_CODEC_METASOUND, "VoxWare MetaSound"),
        WAVE_FORMAT_ON2_AVC => (VLC_CODEC_ON2AVC, "On2 Audio for Video Codec (VP7)"),
        WAVE_FORMAT_ON2_AVC_2 => (VLC_CODEC_ON2AVC, "On2 Audio for Video Codec (VP6)"),
        _ => (VLC_CODEC_UNKNOWN, "Unknown"),
    }
}

/// Maps a `WAVEFORMATEXTENSIBLE` SubFormat GUID to `(VlcFourcc, name)` (`sf_tag_to_fourcc`).
pub fn sf_tag_to_fourcc(guid_tag: &Guid) -> (VlcFourcc, &'static str) {
    const TABLE: &[(Guid, VlcFourcc, &str)] = &[
        (
            VLC_AMBISONIC_SUBTYPE_PCM,
            VLC_FOURCC_ARAW,
            "Ambisonic B format (PCM)",
        ),
        (
            VLC_AMBISONIC_SUBTYPE_IEEE_FLOAT,
            VLC_FOURCC_AFLT,
            "Ambisonic B format (IEEE float)",
        ),
        (
            VLC_KSDATAFORMAT_SUBTYPE_ATRAC3P,
            VLC_CODEC_ATRAC3P,
            "Sony Atrac3+",
        ),
        (VLC_DFPWM_SUBTYPE, VLC_CODEC_DFPWM, "DFPWMa"),
    ];

    for (guid, fcc, name) in TABLE {
        if guid == guid_tag {
            return (*fcc, *name);
        }
    }

    if guid_tag.eq_base(&VLC_WAVEFORMATEX_GUIDBASE) {
        return wf_tag_to_fourcc(guid_tag.data1 as u16);
    }

    (VLC_CODEC_UNKNOWN, "Unknown")
}

/// Resolves an audio codec FourCC given bit depth (`vlc_fourcc_GetCodecAudio`).
/// Returns `VlcFourcc(0)` when the bit depth is unrecognized for `araw`/`aflt`/`twos`/`sowt`.
pub fn vlc_fourcc_get_codec_audio(fourcc: VlcFourcc, bits: u32) -> VlcFourcc {
    if fourcc == VLC_FOURCC_AFLT {
        return match bits {
            25..=32 => VLC_CODEC_FL32,
            57..=64 => VLC_CODEC_FL64,
            _ => VlcFourcc(0),
        };
    }
    if fourcc == VLC_FOURCC_ARAW {
        return match bits {
            1..=8 => VLC_CODEC_U8,
            9..=16 => VLC_CODEC_S16L,
            17..=24 => VLC_CODEC_S24L,
            25..=32 => VLC_CODEC_S32L,
            _ => VlcFourcc(0),
        };
    }
    if fourcc == VLC_FOURCC_TWOS {
        return match bits {
            1..=8 => VLC_CODEC_S8,
            9..=16 => VLC_CODEC_S16B,
            17..=24 => VLC_CODEC_S24B,
            25..=32 => VLC_CODEC_S32B,
            _ => VlcFourcc(0),
        };
    }
    if fourcc == VLC_FOURCC_SOWT {
        return match bits {
            1..=8 => VLC_CODEC_S8,
            9..=16 => VLC_CODEC_S16L,
            17..=24 => VLC_CODEC_S24L,
            25..=32 => VLC_CODEC_S32L,
            _ => VlcFourcc(0),
        };
    }
    if fourcc == VLC_FOURCC_ULAW {
        return VLC_CODEC_MULAW;
    }
    fourcc
}

// ---------------------------------------------------------------------------
// Channel Mask & Reordering (`windows_audio_commons.h` & `audio_output/common.c`)
// ---------------------------------------------------------------------------

/// Maps Windows `dwChannelMask` speaker flags into VLC channel bitmask (`getChannelMask`).
/// Clears recognized speaker flags from `wvfext_channel_mask` and returns `(vlc_mask, matched_count)`.
pub fn get_channel_mask(wvfext_channel_mask: &mut u32, channels: u32) -> (u32, u32) {
    let mut channel_mask = 0u32;
    let mut matched = 0u32;
    for &(wav_chan, vlc_chan) in &WFX_REMAPPING {
        if matched >= channels {
            break;
        }
        if (*wvfext_channel_mask & wav_chan) != 0 {
            matched += 1;
            *wvfext_channel_mask &= !wav_chan;
            channel_mask |= vlc_chan;
        }
    }
    (channel_mask, matched)
}

/// Computes the channel permutation needed to go from `chans_in` to `chans_out`
/// (`aout_CheckChannelReorder`).
/// Returns the number of channels to reorder (`0` if identity or invalid).
pub fn aout_check_channel_reorder(
    chans_in: Option<&[u32]>,
    chans_out: Option<&[u32]>,
    mask_in_out: u32,
    table: &mut [u8; AOUT_CHAN_MAX],
) -> u8 {
    let chans_in = chans_in.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);
    let chans_out = chans_out.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);

    let mut channels: usize = 0;
    for &chan in chans_in {
        if chan == 0 {
            break;
        }
        if (mask_in_out & chan) == 0 {
            continue;
        }

        let mut index_out: u8 = 0;
        let mut found = false;
        for &out_chan in chans_out {
            if out_chan == 0 {
                break;
            }
            if out_chan == chan {
                found = true;
                break;
            }
            if (mask_in_out & out_chan) != 0 {
                index_out += 1;
            }
        }
        if !found || channels >= AOUT_CHAN_MAX {
            return 0;
        }
        table[channels] = index_out;
        channels += 1;
    }

    for (i, &dst) in table[..channels].iter().enumerate() {
        if usize::from(dst) != i {
            return channels as u8;
        }
    }
    0
}

/// Returns bits per sample for linear PCM / float formats (`aout_BitsPerSample`).
pub fn aout_bits_per_sample(fourcc: VlcFourcc) -> u32 {
    if fourcc == VLC_CODEC_U8 || fourcc == VLC_CODEC_S8 || fourcc == VLC_CODEC_ALAW || fourcc == VLC_CODEC_MULAW {
        8
    } else if fourcc == VLC_CODEC_S16L || fourcc == VLC_CODEC_S16B {
        16
    } else if fourcc == VLC_CODEC_S24L || fourcc == VLC_CODEC_S24B {
        24
    } else if fourcc == VLC_CODEC_S32L || fourcc == VLC_CODEC_S32B || fourcc == VLC_CODEC_FL32 {
        32
    } else if fourcc == VLC_CODEC_FL64 {
        64
    } else {
        0
    }
}

/// Reorders interleaved linear audio samples in-place (`aout_ChannelReorder`).
pub fn aout_channel_reorder(
    buf: &mut [u8],
    channels: u8,
    chans_table: &[u8],
    fourcc: VlcFourcc,
) {
    if buf.is_empty() || channels == 0 {
        return;
    }
    let ch = usize::from(channels);
    if ch > chans_table.len() {
        return;
    }
    let sample_bytes = (aout_bits_per_sample(fourcc) / 8) as usize;
    if sample_bytes == 0 || sample_bytes > 8 {
        return;
    }
    let frame_bytes = sample_bytes * ch;
    let frames = buf.len() / frame_bytes;
    let mut tmp = vec![0u8; frame_bytes];

    for frame in 0..frames {
        let base = frame * frame_bytes;
        let frame_slice = &mut buf[base..base + frame_bytes];
        for j in 0..ch {
            let dst_chan = usize::from(chans_table[j]);
            if dst_chan < ch {
                let src = &frame_slice[j * sample_bytes..(j + 1) * sample_bytes];
                let dst = &mut tmp[dst_chan * sample_bytes..(dst_chan + 1) * sample_bytes];
                dst.copy_from_slice(src);
            }
        }
        frame_slice.copy_from_slice(&tmp);
    }
}

// ---------------------------------------------------------------------------
// Error-free Timestamp Tracking (`date_t` in `vlc_tick.h` / `src/misc/mtime.c`)
// ---------------------------------------------------------------------------

/// Error-free timestamp accumulator (`date_t`) using Bresenham remainder tracking.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DateTracker {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl DateTracker {
    pub fn init(&mut self, num: u32, den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = num;
        self.divider_den = den;
        self.remainder = 0;
    }

    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    pub fn get(&self) -> VlcTick {
        self.date
    }

    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = u128::from(nb_samples)
            * (CLOCK_FREQ as u128)
            * u128::from(self.divider_den);
        let div = u128::from(self.divider_num);
        self.date = self.date.saturating_add((dividend / div) as i64);
        self.remainder += (dividend % div) as u32;
        if self.remainder >= self.divider_num {
            self.date = self.date.saturating_add(1);
            self.remainder -= self.divider_num;
        }
        self.date
    }
}

/// Converts sample/bit counts to `VlcTick` (`vlc_tick_from_samples`).
pub fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return VLC_TICK_INVALID;
    }
    ((i128::from(CLOCK_FREQ) * i128::from(samples)) / i128::from(samp_rate)) as VlcTick
}

/// Converts `VlcTick` to sample/bit counts (`samples_from_vlc_tick`).
pub fn samples_from_vlc_tick(t: VlcTick, samp_rate: u32) -> i64 {
    ((i128::from(t) * i128::from(samp_rate)) / i128::from(CLOCK_FREQ)) as i64
}

// ---------------------------------------------------------------------------
// Audio ES Format & Chunk Identifiers
// ---------------------------------------------------------------------------

/// Audio elementary stream format descriptor (`es_format_t` subset for audio).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioEsFormat {
    pub id: i32,
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub channels: u32,
    pub rate: u32,
    pub blockalign: u32,
    pub bitrate: i64,
    pub bitspersample: u32,
    pub physical_channels: u32,
    pub extra: Vec<u8>,
}

impl AudioEsFormat {
    pub fn init_audio(&mut self) {
        *self = Self {
            id: 0,
            category: EsCategory::Audio,
            codec: VlcFourcc(0),
            channels: 0,
            rate: 0,
            blockalign: 0,
            bitrate: 0,
            bitspersample: 0,
            physical_channels: 0,
            extra: Vec::new(),
        };
    }

    pub fn clean(&mut self) {
        self.extra.clear();
        self.init_audio();
    }
}

/// Recognized RIFF/RF64 WAV chunk identifiers (`enum wav_chunk_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WavChunkId {
    Data,
    Ds64,
    Fmt,
}

/// Alphabetically sorted chunk lookup table (`wav_chunk_id_key_list`).
pub const WAV_CHUNK_ID_KEY_LIST: [(WavChunkId, [u8; 4]); 3] = [
    (WavChunkId::Data, *b"data"),
    (WavChunkId::Ds64, *b"ds64"),
    (WavChunkId::Fmt, *b"fmt "),
];

fn lookup_chunk_id(fourcc: &[u8; 4]) -> Option<WavChunkId> {
    WAV_CHUNK_ID_KEY_LIST
        .binary_search_by(|entry| entry.1.cmp(fourcc))
        .ok()
        .map(|idx| WAV_CHUNK_ID_KEY_LIST[idx].0)
}

// ---------------------------------------------------------------------------
// Frame Info Calculation (`FrameInfo_*` in `modules/demux/wav.c`)
// ---------------------------------------------------------------------------

/// Computes `(frame_size, frame_samples)` for PCM/A-law/Mu-law (`FrameInfo_PCM`).
pub fn frame_info_pcm(fmt: &AudioEsFormat) -> VlcResult<(u32, u32)> {
    if fmt.rate > 352_800 || fmt.bitspersample > 64 || fmt.channels > WAV_CHAN_MAX {
        return Err(VlcError::Generic("PCM format exceeds WAV limits".into()));
    }

    let samples = (fmt.rate / 20).max(1);
    let bytes_per_sample = (fmt.bitspersample + 7) / 8;
    let mut bytes = samples
        .checked_mul(fmt.channels)
        .and_then(|v| v.checked_mul(bytes_per_sample))
        .ok_or_else(|| VlcError::Generic("PCM frame byte size overflow".into()))?;

    if fmt.blockalign > 0 {
        let modulo = bytes % fmt.blockalign;
        if modulo > 0 {
            bytes = bytes
                .checked_add(fmt.blockalign - modulo)
                .ok_or_else(|| VlcError::Generic("PCM blockalign overflow".into()))?;
        }
    }

    Ok((bytes, samples))
}

/// Computes `(frame_size, frame_samples)` for Microsoft ADPCM (`FrameInfo_MS_ADPCM`).
pub fn frame_info_ms_adpcm(fmt: &AudioEsFormat) -> VlcResult<(u32, u32)> {
    if fmt.channels == 0 || fmt.blockalign < 7 * fmt.channels {
        return Err(VlcError::Generic("invalid MS ADPCM parameters".into()));
    }
    let samples = 2 + 2 * (fmt.blockalign - 7 * fmt.channels) / fmt.channels;
    Ok((fmt.blockalign, samples))
}

/// Computes `(frame_size, frame_samples)` for IMA ADPCM (`FrameInfo_IMA_ADPCM`).
pub fn frame_info_ima_adpcm(fmt: &AudioEsFormat) -> VlcResult<(u32, u32)> {
    if fmt.channels == 0 || fmt.blockalign < 4 * fmt.channels {
        return Err(VlcError::Generic("invalid IMA ADPCM parameters".into()));
    }
    let samples = 2 * (fmt.blockalign - 4 * fmt.channels) / fmt.channels;
    Ok((fmt.blockalign, samples))
}

/// Computes `(frame_size, frame_samples)` for Creative ADPCM (`FrameInfo_Creative_ADPCM`).
pub fn frame_info_creative_adpcm(fmt: &AudioEsFormat) -> VlcResult<(u32, u32)> {
    if fmt.channels == 0 {
        return Err(VlcError::Generic("invalid Creative ADPCM channels".into()));
    }
    let samples = fmt.blockalign * 2 / fmt.channels;
    Ok((fmt.blockalign, samples))
}

/// Computes `(frame_size, frame_samples)` for MS-GSM / fixed-block codecs (`FrameInfo_MSGSM`).
pub fn frame_info_msgsm(fmt: &AudioEsFormat) -> VlcResult<(u32, u32)> {
    if fmt.bitrate <= 0 {
        return Err(VlcError::Generic("invalid bitrate for MS-GSM/block codec".into()));
    }
    let samples = ((u64::from(fmt.blockalign) * u64::from(fmt.rate) * 8) / fmt.bitrate as u64) as u32;
    Ok((fmt.blockalign, samples))
}

// ---------------------------------------------------------------------------
// Stream I/O Helpers
// ---------------------------------------------------------------------------

fn stream_tell<S: Seek>(stream: &mut S) -> VlcResult<u64> {
    stream
        .stream_position()
        .map_err(|e| VlcError::Io(e.to_string()))
}

fn stream_size<S: Seek>(stream: &mut S) -> VlcResult<u64> {
    let cur = stream_tell(stream)?;
    let end = stream
        .seek(SeekFrom::End(0))
        .map_err(|e| VlcError::Io(e.to_string()))?;
    stream
        .seek(SeekFrom::Start(cur))
        .map_err(|e| VlcError::Io(e.to_string()))?;
    Ok(end)
}

fn stream_seek<S: Seek>(stream: &mut S, pos: u64) -> VlcResult<()> {
    stream
        .seek(SeekFrom::Start(pos))
        .map(|_| ())
        .map_err(|e| VlcError::Io(e.to_string()))
}

fn stream_peek<S: Read + Seek>(stream: &mut S, len: usize) -> VlcResult<Vec<u8>> {
    let pos = stream_tell(stream)?;
    let mut buf = vec![0u8; len];
    let mut filled = 0usize;
    while filled < len {
        match stream.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) => {
                let _ = stream_seek(stream, pos);
                return Err(VlcError::Io(e.to_string()));
            }
        }
    }
    stream_seek(stream, pos)?;
    buf.truncate(filled);
    Ok(buf)
}

fn stream_read_exact<S: Read>(stream: &mut S, len: usize) -> VlcResult<Vec<u8>> {
    let mut buf = vec![0u8; len];
    stream
        .read_exact(&mut buf)
        .map_err(|e| VlcError::Io(e.to_string()))?;
    Ok(buf)
}

fn stream_skip<S: Read>(stream: &mut S, len: usize) -> VlcResult<()> {
    let mut remaining = len;
    let mut discard = [0u8; 4096];
    while remaining > 0 {
        let to_read = remaining.min(discard.len());
        let n = stream
            .read(&mut discard[..to_read])
            .map_err(|e| VlcError::Io(e.to_string()))?;
        if n == 0 {
            return Err(VlcError::Eof);
        }
        remaining -= n;
    }
    Ok(())
}

fn stream_read_block<S: Read>(stream: &mut S, max_len: usize) -> VlcResult<Vec<u8>> {
    let mut buf = vec![0u8; max_len];
    let mut filled = 0usize;
    while filled < max_len {
        match stream.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) => return Err(VlcError::Io(e.to_string())),
        }
    }
    buf.truncate(filled);
    Ok(buf)
}

// ---------------------------------------------------------------------------
// Demux Control & Outcome Types
// ---------------------------------------------------------------------------

/// Demuxer control queries (`DEMUX_*` subset handled by `Control` + `demux_vaControlHelper`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControl {
    CanSeek,
    GetLength,
    GetTime,
    GetPosition,
    SetPosition(f64),
    SetTime(VlcTick),
}

/// Demuxer control responses.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlResult {
    Bool(bool),
    Tick(VlcTick),
    Position(f64),
    Ack,
}

/// Result of one `demux()` iteration (`VLC_DEMUXER_SUCCESS` / `VLC_DEMUXER_EOF`).
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxOutcome {
    Success { pcr: VlcTick, frame: VlcFrame },
    Eof,
}

// ---------------------------------------------------------------------------
// WavDemuxer (`demux_sys_t` + `Open` / `Demux` / `Control` / `Close`)
// ---------------------------------------------------------------------------

/// Stateful WAV / RF64 demuxer (`demux_sys_t`).
#[derive(Debug, Clone)]
pub struct WavDemuxer {
    pub fmt: AudioEsFormat,
    pub data_pos: u64,
    pub data_size: u64,
    pub frame_size: u32,
    pub frame_samples: u32,
    pub pts: DateTracker,
    pub chans_to_reorder: u8,
    pub chan_table: [u8; AOUT_CHAN_MAX],
}

impl Default for WavDemuxer {
    fn default() -> Self {
        let mut fmt = AudioEsFormat::default();
        fmt.init_audio();
        Self {
            fmt,
            data_pos: 0,
            data_size: 0,
            frame_size: 0,
            frame_samples: 0,
            pts: DateTracker::default(),
            chans_to_reorder: 0,
            chan_table: [0u8; AOUT_CHAN_MAX],
        }
    }
}

impl WavDemuxer {
    fn init_fmt(&mut self) {
        self.fmt.init_audio();
        self.frame_size = 0;
        self.frame_samples = 0;
        self.chans_to_reorder = 0;
    }

    fn chunk_skip<S: Read + Seek>(stream: &mut S, size: u32) -> VlcResult<()> {
        let padded = u64::from(size) + u64::from(size & 1);
        if padded >= 65536 {
            let pos = stream_tell(stream)?;
            stream_seek(stream, pos + padded)
        } else {
            stream_skip(stream, padded as usize)
        }
    }

    fn chunk_get_next<S: Read + Seek>(stream: &mut S) -> VlcResult<(WavChunkId, u32)> {
        debug_assert!(WAV_CHUNK_ID_KEY_LIST
            .windows(2)
            .all(|w| w[0].1.cmp(&w[1].1) == Ordering::Less));

        loop {
            let peek = stream_peek(stream, 8)?;
            if peek.len() < 8 {
                return Err(VlcError::Eof);
            }

            let fourcc = [peek[0], peek[1], peek[2], peek[3]];
            let size = u32::from_le_bytes([peek[4], peek[5], peek[6], peek[7]]);

            stream_skip(stream, 8)?;

            if let Some(id) = lookup_chunk_id(&fourcc) {
                return Ok((id, size));
            }
            Self::chunk_skip(stream, size)?;
        }
    }

    fn chunk_parse_ds64<S: Read + Seek>(&mut self, stream: &mut S, size: u32) -> VlcResult<()> {
        if size < 24 {
            return Err(VlcError::Generic("invalid 'ds64' chunk".into()));
        }
        let peek = stream_peek(stream, 24)?;
        if peek.len() < 24 {
            return Err(VlcError::Eof);
        }
        self.data_size = u64::from_le_bytes([
            peek[8], peek[9], peek[10], peek[11], peek[12], peek[13], peek[14], peek[15],
        ]);
        Self::chunk_skip(stream, size)
    }

    fn chunk_parse_fmt<S: Read + Seek>(&mut self, stream: &mut S, raw_size: u32) -> VlcResult<()> {
        let alloc_size = u64::from(raw_size) + 2;
        if alloc_size < WaveFormatEx::SIZE as u64
            || alloc_size > (WaveFormatEx::SIZE as u64 + u64::from(u16::MAX))
        {
            return Err(VlcError::Generic(format!(
                "invalid 'fmt ' chunk of size {alloc_size}"
            )));
        }

        let size = raw_size as usize;
        let mut buf = stream_read_exact(stream, size)?;
        if (size & 1) != 0 {
            stream_skip(stream, 1)?;
        }
        if buf.len() < WaveFormatEx::SIZE {
            buf.resize(WaveFormatEx::SIZE, 0);
        }

        let wf = WaveFormatEx::from_le_bytes(&buf)
            .ok_or_else(|| VlcError::Generic("cannot parse WAVEFORMATEX".into()))?;

        let (codec, _) = wf_tag_to_fourcc(wf.w_format_tag);
        let channels = u32::from(wf.n_channels);
        self.fmt.codec = codec;
        self.fmt.channels = channels;
        self.fmt.rate = wf.n_samples_per_sec;
        self.fmt.blockalign = u32::from(wf.n_block_align);
        self.fmt.bitrate = i64::from(wf.n_avg_bytes_per_sec) * 8;
        self.fmt.bitspersample = u32::from(wf.w_bits_per_sample);

        let mut extra_len = if size >= WaveFormatEx::SIZE {
            usize::from(wf.cb_size).min(size - WaveFormatEx::SIZE)
        } else {
            0
        };
        let mut extended = 0usize;
        let mut channel_mask = 0u32;

        if wf.w_format_tag == WAVE_FORMAT_EXTENSIBLE
            && size >= WaveFormatExtensible::SIZE
            && (extra_len + WaveFormatEx::SIZE) >= WaveFormatExtensible::SIZE
        {
            let wf_ext = WaveFormatExtensible::from_le_bytes(&buf)
                .ok_or_else(|| VlcError::Generic("cannot parse WAVEFORMATEXTENSIBLE".into()))?;

            let (sub_fcc, _) = sf_tag_to_fourcc(&wf_ext.sub_format);
            self.fmt.codec = sub_fcc;

            extended = WaveFormatExtensible::SIZE - WaveFormatEx::SIZE;
            extra_len -= extended;

            let mut dw_channel_mask = wf_ext.dw_channel_mask;
            if dw_channel_mask != 0 {
                let (mut mask, matched) = get_channel_mask(&mut dw_channel_mask, channels);
                if matched < channels {
                    let mut missing = channels - matched;
                    const PI_PAIR: [u32; 3] = [
                        AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT,
                        AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT,
                        AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT,
                    ];
                    for &pair in &PI_PAIR {
                        if missing >= 2 && (mask & pair) == 0 {
                            missing -= 2;
                            mask |= pair;
                        }
                    }
                    for &wchan in &VLC_WAVE_CHANNEL_ORDER {
                        if wchan == 0 || missing == 0 {
                            break;
                        }
                        if (mask & wchan) == 0 {
                            mask |= wchan;
                            missing -= 1;
                        }
                    }
                    if missing != 0 {
                        mask = 0;
                    }
                }
                channel_mask = mask;
            }
        }

        if channel_mask == 0 && channels != 0 && channels <= AOUT_CHAN_MAX as u32 {
            if channels == 1 {
                channel_mask = AOUT_CHANS_MONO;
            } else {
                for &wchan in VLC_WAVE_CHANNEL_ORDER
                    .iter()
                    .take(channels as usize)
                    .take(VLC_WAVE_CHANNEL_ORDER.len() - 1)
                {
                    channel_mask |= wchan;
                }
            }
        }

        if channel_mask != 0 {
            if self.fmt.codec == VLC_FOURCC_ARAW || self.fmt.codec == VLC_FOURCC_AFLT {
                self.chans_to_reorder = aout_check_channel_reorder(
                    Some(&VLC_WAVE_CHANNEL_ORDER),
                    None,
                    channel_mask,
                    &mut self.chan_table,
                );
            }
        }

        self.fmt.physical_channels = channel_mask;

        if extra_len > 0 {
            let start = WaveFormatEx::SIZE + extended;
            let end = start + extra_len;
            if end <= buf.len() {
                self.fmt.extra = buf[start..end].to_vec();
            } else {
                return Err(VlcError::Generic("extra fmt data truncated".into()));
            }
        }

        let res = self.finalize_fmt();
        if res.is_err() {
            self.fmt.clean();
            self.init_fmt();
        }
        res
    }

    fn finalize_fmt(&mut self) -> VlcResult<()> {
        let codec = self.fmt.codec;
        let (fsize, fsamples) = if codec == VLC_FOURCC_ARAW
            || codec == VLC_FOURCC_AFLT
            || codec == VLC_FOURCC_ULAW
            || codec == VLC_CODEC_ALAW
            || codec == VLC_CODEC_MULAW
        {
            let info = frame_info_pcm(&self.fmt)?;
            let resolved = vlc_fourcc_get_codec_audio(codec, self.fmt.bitspersample);
            if resolved == VlcFourcc(0) {
                return Err(VlcError::Unsupported("Unrecognized PCM codec".into()));
            }
            self.fmt.codec = resolved;
            info
        } else if codec == VLC_CODEC_ADPCM_MS
            || codec == VLC_CODEC_ADPCM_DK4
            || codec == VLC_CODEC_ADPCM_DK3
        {
            frame_info_ms_adpcm(&self.fmt)?
        } else if codec == VLC_CODEC_ADPCM_IMA_WAV {
            frame_info_ima_adpcm(&self.fmt)?
        } else if codec == VLC_CODEC_ADPCM_CREATIVE {
            frame_info_creative_adpcm(&self.fmt)?
        } else if codec == VLC_CODEC_MPGA || codec == VLC_CODEC_A52 {
            return Err(VlcError::Unsupported("MPGA/A52 in WAV unsupported".into()));
        } else if codec == VLC_CODEC_GSM_MS
            || codec == VLC_CODEC_ADPCM_G726
            || codec == VLC_CODEC_TRUESPEECH
            || codec == VLC_CODEC_ATRAC3P
            || codec == VLC_CODEC_ATRAC3
            || codec == VLC_CODEC_DFPWM
            || codec == VLC_CODEC_G723_1
            || codec == VLC_CODEC_WMA2
        {
            frame_info_msgsm(&self.fmt)?
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported codec ({})",
                self.fmt.codec
            )));
        };

        self.frame_size = fsize;
        self.frame_samples = fsamples;

        if self.frame_size == 0 || self.frame_samples == 0 {
            return Err(VlcError::Generic("invalid frame size: 0 0".into()));
        }
        if self.fmt.rate == 0 {
            return Err(VlcError::Generic("invalid sample rate: 0".into()));
        }
        Ok(())
    }

    /// Probes and opens a WAV or RF64 stream (`Open` in `modules/demux/wav.c`).
    pub fn open<S: Read + Seek>(stream: &mut S) -> VlcResult<Self> {
        let peek = stream_peek(stream, 12)?;
        if peek.len() < 12 {
            return Err(VlcError::Generic("stream too short for RIFF/RF64 header".into()));
        }

        let is_rf64 = &peek[0..4] == b"RF64";
        if (!is_rf64 && &peek[0..4] != b"RIFF") || &peek[8..12] != b"WAVE" {
            return Err(VlcError::Generic("not a RIFF/RF64 WAVE stream".into()));
        }

        stream_skip(stream, 12)?;

        let mut demux = Self::default();
        let mut eof = false;

        while !eof {
            let Ok((id, size)) = Self::chunk_get_next(stream) else {
                break;
            };
            if size == 0 {
                return Err(VlcError::Generic("invalid chunk with a size 0".into()));
            }

            match id {
                WavChunkId::Data => {
                    let total_size = stream_size(stream)?;
                    demux.data_pos = stream_tell(stream)?;

                    if !is_rf64 && total_size >= u64::from(size) + demux.data_pos {
                        demux.data_size = u64::from(size);
                    }

                    if is_rf64 || demux.data_pos + u64::from(size) == total_size {
                        eof = true;
                    } else {
                        Self::chunk_skip(stream, size)?;
                    }
                }
                WavChunkId::Ds64 => {
                    if is_rf64 {
                        demux.chunk_parse_ds64(stream, size)?;
                    } else {
                        return Err(VlcError::Generic(
                            "'ds64' chunk found but format not RF64".into(),
                        ));
                    }
                }
                WavChunkId::Fmt => {
                    if demux.frame_samples != 0 {
                        Self::chunk_skip(stream, size)?;
                    } else {
                        demux.chunk_parse_fmt(stream, size)?;
                    }
                }
            }
        }

        if demux.data_pos == 0 || demux.data_size == 0 || demux.frame_samples == 0 {
            let missing = if demux.data_pos == 0 {
                "data"
            } else if demux.frame_samples == 0 {
                "fmt "
            } else if is_rf64 {
                "ds64"
            } else {
                "data"
            };
            return Err(VlcError::Generic(format!("'{missing}' chunk not found")));
        }

        if stream_tell(stream)? != demux.data_pos {
            stream_seek(stream, demux.data_pos)?;
        }

        if demux.fmt.bitrate <= 0 {
            demux.fmt.bitrate = (i64::from(demux.frame_size) * i64::from(demux.fmt.rate) * 8)
                / i64::from(demux.frame_samples);
        }

        demux.fmt.id = 0;
        demux.pts.init(demux.fmt.rate, 1);
        demux.pts.set(VLC_TICK_0);

        Ok(demux)
    }

    /// Reads and emits the next demuxed audio frame (`Demux` in `modules/demux/wav.c`).
    pub fn demux<S: Read + Seek>(&mut self, stream: &mut S) -> VlcResult<DemuxOutcome> {
        let pos = stream_tell(stream)?;
        let mut read_size = self.frame_size;
        let mut read_samples = self.frame_samples;

        if self.data_size > 0 {
            let end = self.data_pos.saturating_add(self.data_size);
            if pos >= end {
                return Ok(DemuxOutcome::Eof);
            }
            if end < pos.saturating_add(u64::from(read_size)) {
                read_size = (end - pos) as u32;
                read_samples = (((u64::from(self.frame_size) - u64::from(read_size))
                    * u64::from(self.frame_samples))
                    / u64::from(self.frame_size)) as u32;
            }
        }

        let mut data = stream_read_block(stream, read_size as usize)?;
        if data.is_empty() {
            return Ok(DemuxOutcome::Eof);
        }

        let pts = self.pts.get();
        if self.chans_to_reorder != 0 {
            aout_channel_reorder(
                &mut data,
                self.chans_to_reorder,
                &self.chan_table,
                self.fmt.codec,
            );
        }

        let mut frame = VlcFrame::new(data);
        frame.pts = pts;
        frame.dts = pts;
        frame.nb_samples = read_samples;

        self.pts.increment(read_samples);

        Ok(DemuxOutcome::Success { pcr: pts, frame })
    }

    /// Handles demuxer control queries (`Control` + `demux_vaControlHelper`).
    pub fn control<S: Seek>(
        &mut self,
        stream: &mut S,
        query: DemuxControl,
    ) -> VlcResult<DemuxControlResult> {
        let start = self.data_pos as i64;
        let end = if self.data_size > 0 {
            self.data_pos.saturating_add(self.data_size) as i64
        } else {
            stream_size(stream)? as i64
        };
        let bitrate = self.fmt.bitrate;
        let align = if self.fmt.blockalign == 0 {
            1i64
        } else {
            i64::from(self.fmt.blockalign)
        };
        let tell = stream_tell(stream)? as i64;

        match query {
            DemuxControl::CanSeek => Ok(DemuxControlResult::Bool(bitrate > 0 || start < end)),
            DemuxControl::GetLength => {
                if bitrate > 0 && end > start {
                    Ok(DemuxControlResult::Tick(vlc_tick_from_samples(
                        (end - start) * 8,
                        bitrate as u32,
                    )))
                } else {
                    Err(VlcError::Generic("cannot determine WAV length".into()))
                }
            }
            DemuxControl::GetTime => {
                if bitrate > 0 && tell >= start {
                    Ok(DemuxControlResult::Tick(vlc_tick_from_samples(
                        (tell - start) * 8,
                        bitrate as u32,
                    )))
                } else {
                    Err(VlcError::Generic("cannot determine WAV time".into()))
                }
            }
            DemuxControl::GetPosition => {
                if start < end {
                    Ok(DemuxControlResult::Position(
                        (tell - start) as f64 / (end - start) as f64,
                    ))
                } else {
                    Err(VlcError::Generic("cannot determine WAV position".into()))
                }
            }
            DemuxControl::SetPosition(pos) => {
                if start < end && (0.0..=1.0).contains(&pos) {
                    let block = ((pos * (end - start) as f64) as i64) / align;
                    stream_seek(stream, (start + block * align) as u64)?;
                    self.update_pts_after_seek(stream);
                    Ok(DemuxControlResult::Ack)
                } else {
                    Err(VlcError::InvalidArg("position out of range".into()))
                }
            }
            DemuxControl::SetTime(time) => {
                if bitrate > 0 && time >= 0 {
                    let block = samples_from_vlc_tick(time, bitrate as u32) / (8 * align);
                    stream_seek(stream, (start + block * align) as u64)?;
                    self.update_pts_after_seek(stream);
                    Ok(DemuxControlResult::Ack)
                } else {
                    Err(VlcError::InvalidArg("time out of range".into()))
                }
            }
        }
    }

    fn update_pts_after_seek<S: Seek>(&mut self, stream: &mut S) {
        if let Ok(ofs) = stream_tell(stream) {
            if ofs >= self.data_pos && self.fmt.bitrate > 0 {
                let rel = ofs - self.data_pos;
                let pts = VLC_TICK_0 + vlc_tick_from_samples((rel * 8) as i64, self.fmt.bitrate as u32);
                self.pts.set(pts);
            }
        }
    }

    /// Cleans up format resources (`Close`).
    pub fn close(mut self) {
        self.fmt.clean();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn build_pcm_wav(sample_rate: u32, channels: u16, bits: u16, pcm_data: &[u8]) -> Vec<u8> {
        let block_align = channels * (bits / 8);
        let avg_bytes_per_sec = sample_rate * u32::from(block_align);
        let riff_size = 4 + (8 + 16) + (8 + pcm_data.len() as u32);

        let mut out = Vec::with_capacity((riff_size + 8) as usize);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&riff_size.to_le_bytes());
        out.extend_from_slice(b"WAVE");

        // 'fmt ' chunk (16 bytes PCM)
        out.extend_from_slice(b"fmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&WAVE_FORMAT_PCM.to_le_bytes());
        out.extend_from_slice(&channels.to_le_bytes());
        out.extend_from_slice(&sample_rate.to_le_bytes());
        out.extend_from_slice(&avg_bytes_per_sec.to_le_bytes());
        out.extend_from_slice(&block_align.to_le_bytes());
        out.extend_from_slice(&bits.to_le_bytes());

        // 'data' chunk
        out.extend_from_slice(b"data");
        out.extend_from_slice(&(pcm_data.len() as u32).to_le_bytes());
        out.extend_from_slice(pcm_data);
        out
    }

    #[test]
    fn test_pcm_wav_open_demux_and_seek() {
        // 1600 bytes = 400 stereo S16L frames @ 8000 Hz (exactly 50 ms = 1 WAV demux frame)
        let mut pcm = Vec::with_capacity(1600);
        for i in 0..800u16 {
            pcm.extend_from_slice(&i.to_le_bytes());
        }
        let wav = build_pcm_wav(8000, 2, 16, &pcm);
        let mut cursor = Cursor::new(wav);

        let mut demux = WavDemuxer::open(&mut cursor).expect("open valid PCM WAV");
        assert_eq!(demux.fmt.codec, VLC_CODEC_S16L);
        assert_eq!(demux.fmt.rate, 8000);
        assert_eq!(demux.fmt.channels, 2);
        assert_eq!(demux.fmt.bitspersample, 16);
        assert_eq!(demux.frame_samples, 400);
        assert_eq!(demux.frame_size, 1600);
        assert_eq!(demux.data_size, 1600);

        let len = demux.control(&mut cursor, DemuxControl::GetLength).unwrap();
        assert_eq!(len, DemuxControlResult::Tick(vlc_tick_from_ms(50)));

        match demux.demux(&mut cursor).unwrap() {
            DemuxOutcome::Success { pcr, frame } => {
                assert_eq!(pcr, VLC_TICK_0);
                assert_eq!(frame.pts, VLC_TICK_0);
                assert_eq!(frame.data.len(), 1600);
                assert_eq!(frame.nb_samples, 400);
            }
            DemuxOutcome::Eof => panic!("expected one audio frame"),
        }

        assert_eq!(demux.demux(&mut cursor).unwrap(), DemuxOutcome::Eof);

        // Seek back to start via SetPosition(0.0) and verify PTS reset
        demux
            .control(&mut cursor, DemuxControl::SetPosition(0.0))
            .unwrap();
        assert_eq!(demux.pts.get(), VLC_TICK_0);
    }

    #[test]
    fn test_rf64_ds64_and_extensible_channel_reorder() {
        // Build an RF64 file with ds64 + WAVEFORMATEXTENSIBLE (5.1 layout requiring WAVE->WG4 reorder) + data
        let mut buf = Vec::new();
        buf.extend_from_slice(b"RF64");
        buf.extend_from_slice(&u32::MAX.to_le_bytes());
        buf.extend_from_slice(b"WAVE");

        // 'ds64' chunk (28 bytes)
        let data_bytes = 24u64; // 1 frame of 6 channels * 32-bit float = 24 bytes
        buf.extend_from_slice(b"ds64");
        buf.extend_from_slice(&28u32.to_le_bytes());
        buf.extend_from_slice(&1000u64.to_le_bytes()); // riffSize
        buf.extend_from_slice(&data_bytes.to_le_bytes()); // dataSize
        buf.extend_from_slice(&1u64.to_le_bytes()); // sampleCount
        buf.extend_from_slice(&0u32.to_le_bytes()); // tableLength

        // 'fmt ' chunk (40 bytes WAVEFORMATEXTENSIBLE)
        buf.extend_from_slice(b"fmt ");
        buf.extend_from_slice(&40u32.to_le_bytes());
        buf.extend_from_slice(&WAVE_FORMAT_EXTENSIBLE.to_le_bytes());
        buf.extend_from_slice(&6u16.to_le_bytes()); // 6 channels
        buf.extend_from_slice(&48000u32.to_le_bytes());
        buf.extend_from_slice(&(48000u32 * 24).to_le_bytes());
        buf.extend_from_slice(&24u16.to_le_bytes());
        buf.extend_from_slice(&32u16.to_le_bytes());
        buf.extend_from_slice(&22u16.to_le_bytes()); // cbSize
        buf.extend_from_slice(&32u16.to_le_bytes()); // wValidBitsPerSample
        // 5.1 mask: FL | FR | FC | LFE | BL | BR (0x3F)
        buf.extend_from_slice(&0x3Fu32.to_le_bytes());
        // IEEE float GUID: {0x00000003, 0x0000, 0x0010, {0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71}}
        buf.extend_from_slice(&3u32.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0x0010u16.to_le_bytes());
        buf.extend_from_slice(&[0x80, 0x00, 0x00, 0xaa, 0x00, 0x38, 0x9b, 0x71]);

        // 'data' chunk
        buf.extend_from_slice(b"data");
        buf.extend_from_slice(&u32::MAX.to_le_bytes());
        // 6 float samples tagged with channel index 0..6 in WAVE order: FL, FR, FC, LFE, BL, BR
        for ch in 0u32..6 {
            buf.extend_from_slice(&(ch as f32).to_le_bytes());
        }

        let mut cursor = Cursor::new(buf);
        let mut demux = WavDemuxer::open(&mut cursor).expect("open RF64 extensible WAV");
        assert_eq!(demux.fmt.codec, VLC_CODEC_FL32);
        assert_eq!(demux.data_size, 24);
        assert_eq!(demux.chans_to_reorder, 6);

        match demux.demux(&mut cursor).unwrap() {
            DemuxOutcome::Success { frame, .. } => {
                // WG4 order for 5.1 is: FL(0), FR(1), BL(4), BR(5), FC(2), LFE(3)
                let vals: Vec<f32> = frame
                    .data
                    .chunks_exact(4)
                    .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                    .collect();
                assert_eq!(vals, vec![0.0, 1.0, 4.0, 5.0, 2.0, 3.0]);
            }
            DemuxOutcome::Eof => panic!("expected RF64 frame"),
        }
    }

    #[test]
    fn test_frame_info_adpcm_and_unknown_chunk_skip() {
        let mut fmt = AudioEsFormat::default();
        fmt.init_audio();
        fmt.channels = 2;
        fmt.blockalign = 256;

        let (sz, sp) = frame_info_ms_adpcm(&fmt).unwrap();
        assert_eq!(sz, 256);
        assert_eq!(sp, 2 + 2 * (256 - 14) / 2);

        let (sz_ima, sp_ima) = frame_info_ima_adpcm(&fmt).unwrap();
        assert_eq!(sz_ima, 256);
        assert_eq!(sp_ima, 2 * (256 - 8) / 2);

        // Odd-sized unknown chunk before 'fmt ' must be padded to even boundary
        let mut raw = Vec::new();
        raw.extend_from_slice(b"RIFF");
        raw.extend_from_slice(&100u32.to_le_bytes());
        raw.extend_from_slice(b"WAVE");
        raw.extend_from_slice(b"JUNK");
        raw.extend_from_slice(&3u32.to_le_bytes());
        raw.extend_from_slice(b"abc\x00"); // 3 bytes + 1 pad byte

        let tail = build_pcm_wav(44100, 1, 8, &[0x80; 8]);
        // Append fmt + data from build_pcm_wav (skipping its 12-byte RIFF header)
        raw.extend_from_slice(&tail[12..]);

        let mut cursor = Cursor::new(raw);
        let demux = WavDemuxer::open(&mut cursor).expect("skip odd JUNK chunk");
        assert_eq!(demux.fmt.codec, VLC_CODEC_U8);
        assert_eq!(demux.fmt.rate, 44100);
        assert_eq!(demux.data_size, 8);
    }

    #[test]
    fn test_reject_ds64_in_non_rf64() {
        let mut raw = Vec::new();
        raw.extend_from_slice(b"RIFF");
        raw.extend_from_slice(&60u32.to_le_bytes());
        raw.extend_from_slice(b"WAVE");
        raw.extend_from_slice(b"ds64");
        raw.extend_from_slice(&24u32.to_le_bytes());
        raw.extend_from_slice(&[0u8; 24]);

        let mut cursor = Cursor::new(raw);
        let err = WavDemuxer::open(&mut cursor).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }
}
