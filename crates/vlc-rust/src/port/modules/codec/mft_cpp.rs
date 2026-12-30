//! Pure-Rust port of `videolan/vlc` `modules/codec/mft.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/codec/mft.cpp` (Media Foundation Transform audio/video decoder & encoder)
//! - Copyright (C) 2014 VLC authors and VideoLAN (Felix Abecassis)
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later (per upstream VLC licensing)
//!
//! This module provides a 100% safe, self-contained Rust representation of VLC's
//! Windows Media Foundation Transform (MFT) decoder and encoder pipeline:
//! GUID/FourCC codec and chroma mapping tables, MFT attribute and media-type
//! negotiation, synchronous/asynchronous transform event state machine,
//! H.264 Annex-B parameter-set injection helper, packed-plane picture copy,
//! sample allocation, and decoder/encoder stream processing.

use std::collections::{HashMap, VecDeque};
use std::fmt;

use crate::prelude::*;

// ============================================================================
// Constants: VLC / Media Foundation FourCCs, GUIDs, HRESULTs, and Channel Maps
// ============================================================================

/// Extra MFT Debug option name (`mft-debug`).
pub const CFG_MFT_DEBUG: &str = "mft-debug";
pub const MFT_DEBUG_TEXT: &str = "Extra MFT Debug";
pub const MFT_DEBUG_LONGTEXT: &str =
    "Show more MediaFoundation debug info, may be slower to load";

/// Block flags mirrored from `vlc_block.h` / `vlc_frame.h`.
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x1000;

/// Audio channel bitmasks from `vlc_aout.h` used by `PI_CHANNELS_MAPS`.
pub const AOUT_CHAN_LEFT: u32 = 0x0001;
pub const AOUT_CHAN_RIGHT: u32 = 0x0002;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 0x0010;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 0x0020;
pub const AOUT_CHAN_REARLEFT: u32 = 0x0100;
pub const AOUT_CHAN_REARRIGHT: u32 = 0x0200;
pub const AOUT_CHAN_REARCENTER: u32 = 0x1000;
pub const AOUT_CHAN_CENTER: u32 = 0x2000;
pub const AOUT_CHAN_LFE: u32 = 0x1_0000;

pub const AOUT_CHANS_MONO: u32 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_2_0: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_3_0: u32 = AOUT_CHANS_2_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_4_0: u32 = AOUT_CHANS_2_0 | AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_5_0: u32 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: u32 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_1_MIDDLE: u32 =
    AOUT_CHANS_5_1 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_7_1: u32 =
    AOUT_CHANS_5_1 | AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;

/// Channel-count to VLC physical channel mask table (`pi_channels_maps[9]`).
pub const PI_CHANNELS_MAPS: [u32; 9] = [
    0,
    AOUT_CHANS_MONO,
    AOUT_CHANS_2_0,
    AOUT_CHANS_3_0,
    AOUT_CHANS_4_0,
    AOUT_CHANS_5_0,
    AOUT_CHANS_5_1,
    AOUT_CHANS_6_1_MIDDLE,
    AOUT_CHANS_7_1,
];

/// Common VLC FourCC constants referenced in `modules/codec/mft.cpp`.
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
pub const VLC_CODEC_MP1V: VlcFourcc = VlcFourcc::from_bytes(*b"mp1v");
pub const VLC_CODEC_MJPG: VlcFourcc = VlcFourcc::from_bytes(*b"MJPG");
pub const VLC_CODEC_WMV1: VlcFourcc = VlcFourcc::from_bytes(*b"WMV1");
pub const VLC_CODEC_WMV2: VlcFourcc = VlcFourcc::from_bytes(*b"WMV2");
pub const VLC_CODEC_WMV3: VlcFourcc = VlcFourcc::from_bytes(*b"WMV3");
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");

pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");

pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_WMA2: VlcFourcc = VlcFourcc::from_bytes(*b"WMA2");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");

/// H.264 encoder profile values (`eAVEncH264VProfile`).
pub const E_AV_ENC_H264_VPROFILE_MAIN: u32 = 77;
pub const E_AV_ENC_H264_VPROFILE_HIGH: u32 = 100;

/// Video interlace mode (`MFVideoInterlace_Progressive`).
pub const MF_VIDEO_INTERLACE_PROGRESSIVE: u32 = 2;

/// D3D11 shader resource bind flag (`D3D11_BIND_SHADER_RESOURCE`).
pub const D3D11_BIND_SHADER_RESOURCE: u32 = 0x8;

/// MFT enumeration flags (`MFT_ENUM_FLAG`).
pub const MFT_ENUM_FLAG_SYNCMFT: u32 = 0x0000_0001;
pub const MFT_ENUM_FLAG_ASYNCMFT: u32 = 0x0000_0002;
pub const MFT_ENUM_FLAG_HARDWARE: u32 = 0x0000_0004;
pub const MFT_ENUM_FLAG_LOCALMFT: u32 = 0x0000_0010;
pub const MFT_ENUM_FLAG_SORTANDFILTER: u32 = 0x0000_0040;

pub const MFT_DEFAULT_ENUM_FLAGS: u32 = MFT_ENUM_FLAG_SORTANDFILTER
    | MFT_ENUM_FLAG_LOCALMFT
    | MFT_ENUM_FLAG_SYNCMFT
    | MFT_ENUM_FLAG_ASYNCMFT
    | MFT_ENUM_FLAG_HARDWARE;

/// `MFT_OUTPUT_STREAM_INFO` flags.
pub const MFT_OUTPUT_STREAM_WHOLE_SAMPLES: u32 = 0x0000_0001;
pub const MFT_OUTPUT_STREAM_SINGLE_SAMPLE_PER_BUFFER: u32 = 0x0000_0002;
pub const MFT_OUTPUT_STREAM_FIXED_SAMPLE_SIZE: u32 = 0x0000_0004;
pub const MFT_OUTPUT_STREAM_PROVIDES_SAMPLES: u32 = 0x0000_0100;
pub const MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES: u32 = 0x0000_0200;

/// `HEAACWAVEINFO` header offset beyond `WAVEFORMATEX` (12 bytes: version, payload, profile, reserved).
pub const HEAAC_EXTRA_HEADER_OFFSET: usize = 12;

/// HRESULT status wrapper mirroring Win32 / Media Foundation status codes.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct HResult(pub u32);

impl HResult {
    pub const S_OK: Self = Self(0x0000_0000);
    pub const S_FALSE: Self = Self(0x0000_0001);
    pub const E_NOTIMPL: Self = Self(0x8000_4001);
    pub const E_ABORT: Self = Self(0x8000_4004);
    pub const E_UNEXPECTED: Self = Self(0x8000_FFFF);
    pub const E_OUTOFMEMORY: Self = Self(0x8007_000E);
    pub const E_INVALIDARG: Self = Self(0x8007_0057);
    pub const MF_E_NO_MORE_TYPES: Self = Self(0xC00D_36B9);
    pub const MF_E_ATTRIBUTENOTFOUND: Self = Self(0xC00D_36E6);
    pub const MF_E_NO_EVENTS_AVAILABLE: Self = Self(0xC00D_3E80);
    pub const MF_E_TRANSFORM_TYPE_NOT_SET: Self = Self(0xC00D_6D60);
    pub const MF_E_TRANSFORM_STREAM_CHANGE: Self = Self(0xC00D_6D61);
    pub const MF_E_TRANSFORM_NEED_MORE_INPUT: Self = Self(0xC00D_6D72);

    pub const fn succeeded(self) -> bool {
        (self.0 & 0x8000_0000) == 0
    }

    pub const fn failed(self) -> bool {
        !self.succeeded()
    }

    pub fn to_vlc_error(self) -> VlcError {
        if self == Self::E_INVALIDARG {
            VlcError::InvalidArg("MFT invalid argument".into())
        } else if self == Self::E_OUTOFMEMORY {
            VlcError::NoMem
        } else if self == Self::E_NOTIMPL {
            VlcError::Unsupported("MFT not implemented".into())
        } else {
            VlcError::Generic(format!("MFT error 0x{:08X}", self.0))
        }
    }

    pub fn to_vlc_result(self) -> VlcResult<()> {
        if self.succeeded() {
            Ok(())
        } else {
            Err(self.to_vlc_error())
        }
    }
}

impl fmt::Debug for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HResult(0x{:08X})", self.0)
    }
}

impl fmt::Display for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:08X}", self.0)
    }
}

/// 128-bit COM/Media Foundation GUID (`GUID`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MftGuid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl MftGuid {
    pub const NULL: Self = Self {
        data1: 0,
        data2: 0,
        data3: 0,
        data4: [0; 8],
    };

    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Construct a standard Media Foundation media type GUID from a `data1` value
    /// (`DEFINE_MEDIATYPE_GUID` macro: `xxxxxxxx-0000-0010-8000-00AA00389B71`).
    pub const fn mediatype_u32(data1: u32) -> Self {
        Self {
            data1,
            data2: 0x0000,
            data3: 0x0010,
            data4: [0x80, 0x00, 0x00, 0xAA, 0x00, 0x38, 0x9B, 0x71],
        }
    }

    /// Construct a standard Media Foundation media type GUID from a 4-byte FourCC.
    pub const fn mediatype_fcc(fcc: [u8; 4]) -> Self {
        Self::mediatype_u32(u32::from_le_bytes(fcc))
    }

    pub const fn is_null(self) -> bool {
        self.data1 == 0
            && self.data2 == 0
            && self.data3 == 0
            && self.data4[0] == 0
            && self.data4[1] == 0
            && self.data4[2] == 0
            && self.data4[3] == 0
            && self.data4[4] == 0
            && self.data4[5] == 0
            && self.data4[6] == 0
            && self.data4[7] == 0
    }
}

impl fmt::Debug for MftGuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
            self.data1,
            self.data2,
            self.data3,
            self.data4[0],
            self.data4[1],
            self.data4[2],
            self.data4[3],
            self.data4[4],
            self.data4[5],
            self.data4[6],
            self.data4[7],
        )
    }
}

// Major types
pub const MF_MEDIA_TYPE_VIDEO: MftGuid = MftGuid::mediatype_fcc(*b"vids");
pub const MF_MEDIA_TYPE_AUDIO: MftGuid = MftGuid::mediatype_fcc(*b"auds");

// MFT Categories
pub const MFT_CATEGORY_VIDEO_DECODER: MftGuid = MftGuid::new(
    0xD6C0_2D4B,
    0x6833,
    0x45B4,
    [0x97, 0x1A, 0x05, 0xA4, 0xB0, 0x4B, 0xAB, 0x91],
);
pub const MFT_CATEGORY_VIDEO_ENCODER: MftGuid = MftGuid::new(
    0xF79E_AC7D,
    0xE545,
    0x4387,
    [0xBD, 0xEE, 0xD6, 0x47, 0xD7, 0xBD, 0xE4, 0x2A],
);
pub const MFT_CATEGORY_AUDIO_DECODER: MftGuid = MftGuid::new(
    0x9EA7_3FB4,
    0xEF7A,
    0x4559,
    [0x8D, 0x5D, 0x71, 0x9D, 0x8F, 0x04, 0x26, 0xC7],
);
pub const MFT_CATEGORY_AUDIO_ENCODER: MftGuid = MftGuid::new(
    0x91C6_4BD0,
    0xF91E,
    0x4DDE,
    [0x98, 0x9D, 0x5F, 0xEB, 0xBE, 0xFE, 0xC1, 0x5A],
);

// CodecAPI GUIDs from lines 58-63
pub const CODECAPI_AVDEC_VIDEO_ACCELERATION_H264: MftGuid = MftGuid::new(
    0xF7DB_8A2F,
    0x4F48,
    0x4EE8,
    [0xAE, 0x31, 0x8B, 0x6E, 0xBE, 0x55, 0x8A, 0xE2],
);
pub const CODECAPI_AVDEC_VIDEO_ACCELERATION_VC1: MftGuid = MftGuid::new(
    0xF7DB_8A30,
    0x4F48,
    0x4EE8,
    [0xAE, 0x31, 0x8B, 0x6E, 0xBE, 0x55, 0x8A, 0xE2],
);
pub const CODECAPI_AVDEC_VIDEO_ACCELERATION_MPEG2: MftGuid = MftGuid::new(
    0xF7DB_8A2E,
    0x4F48,
    0x4EE8,
    [0xAE, 0x31, 0x8B, 0x6E, 0xBE, 0x55, 0x8A, 0xE2],
);

// Video codec GUIDs
pub const MF_VIDEO_FORMAT_BASE: MftGuid = MftGuid::mediatype_u32(0);
pub const MF_VIDEO_FORMAT_H264: MftGuid = MftGuid::mediatype_fcc(*b"H264");
pub const MF_VIDEO_FORMAT_MPEG2: MftGuid = MftGuid::new(
    0xE06D_8026,
    0xDB46,
    0x11CF,
    [0xB4, 0xD1, 0x00, 0x80, 0x5F, 0x6C, 0xBB, 0xEA],
);
pub const MF_VIDEO_FORMAT_MPG1: MftGuid = MftGuid::new(
    0xE436_EB81,
    0x524F,
    0x11CE,
    [0x9F, 0x53, 0x00, 0x20, 0xAF, 0x0B, 0xA7, 0x70],
);
pub const MF_VIDEO_FORMAT_MJPG: MftGuid = MftGuid::mediatype_fcc(*b"MJPG");
pub const MF_VIDEO_FORMAT_WMV1: MftGuid = MftGuid::mediatype_fcc(*b"WMV1");
pub const MF_VIDEO_FORMAT_WMV2: MftGuid = MftGuid::mediatype_fcc(*b"WMV2");
pub const MF_VIDEO_FORMAT_WMV3: MftGuid = MftGuid::mediatype_fcc(*b"WMV3");
pub const MF_VIDEO_FORMAT_WVC1: MftGuid = MftGuid::mediatype_fcc(*b"WVC1");
pub const MF_VIDEO_FORMAT_AV1: MftGuid = MftGuid::mediatype_fcc(*b"AV01");

// Chroma GUIDs
pub const MF_VIDEO_FORMAT_NV12: MftGuid = MftGuid::mediatype_fcc(*b"NV12");
pub const MF_VIDEO_FORMAT_I420: MftGuid = MftGuid::mediatype_fcc(*b"I420");
pub const MF_VIDEO_FORMAT_YV12: MftGuid = MftGuid::mediatype_fcc(*b"YV12");
pub const MF_VIDEO_FORMAT_IYUV: MftGuid = MftGuid::mediatype_fcc(*b"IYUV");
pub const MF_VIDEO_FORMAT_YUY2: MftGuid = MftGuid::mediatype_fcc(*b"YUY2");
pub const MF_VIDEO_FORMAT_RGB32: MftGuid = MftGuid::mediatype_u32(22);
pub const MF_VIDEO_FORMAT_RGB24: MftGuid = MftGuid::mediatype_u32(20);
pub const MF_VIDEO_FORMAT_ARGB32: MftGuid = MftGuid::mediatype_u32(21);
pub const MF_VIDEO_FORMAT_L8: MftGuid = MftGuid::mediatype_u32(50);

// Audio codec / format GUIDs (WAVE_FORMAT tags mapped via mediatype_u32)
pub const MF_AUDIO_FORMAT_PCM: MftGuid = MftGuid::mediatype_u32(0x0001);
pub const MF_AUDIO_FORMAT_FLOAT: MftGuid = MftGuid::mediatype_u32(0x0003);
pub const MF_AUDIO_FORMAT_DTS: MftGuid = MftGuid::mediatype_u32(0x0008);
pub const MF_AUDIO_FORMAT_MPEG: MftGuid = MftGuid::mediatype_u32(0x0050);
pub const MF_AUDIO_FORMAT_MP3: MftGuid = MftGuid::mediatype_u32(0x0055);
pub const MF_AUDIO_FORMAT_WMAUDIO_V8: MftGuid = MftGuid::mediatype_u32(0x0161);
pub const MF_AUDIO_FORMAT_AAC: MftGuid = MftGuid::mediatype_u32(0x1610);
pub const MF_AUDIO_FORMAT_DOLBY_AC3: MftGuid = MftGuid::new(
    0xE06D_802C,
    0xDB46,
    0x11CF,
    [0xB4, 0xD1, 0x00, 0x80, 0x5F, 0x6C, 0xBB, 0xEA],
);

// Well-known attribute keys
pub const MF_MT_MAJOR_TYPE: MftGuid = MftGuid::new(
    0x48EB_A18E,
    0xF8C9,
    0x4687,
    [0xBF, 0x11, 0x0A, 0x74, 0xC9, 0xF9, 0x6A, 0x8F],
);
pub const MF_MT_SUBTYPE: MftGuid = MftGuid::new(
    0xF7E3_4C9A,
    0x42E8,
    0x4714,
    [0xB7, 0x4B, 0xCB, 0x29, 0xD7, 0x2C, 0x35, 0xE5],
);
pub const MF_MT_FRAME_SIZE: MftGuid = MftGuid::new(
    0x1652_C33D,
    0xD6B2,
    0x4012,
    [0xB8, 0x34, 0x72, 0x03, 0x08, 0x49, 0xA3, 0x7D],
);
pub const MF_MT_FRAME_RATE: MftGuid = MftGuid::new(
    0xC459_A2E8,
    0x3D2C,
    0x4E44,
    [0xB1, 0x32, 0xFE, 0xE5, 0x15, 0x6C, 0x7B, 0xB0],
);
pub const MF_MT_PIXEL_ASPECT_RATIO: MftGuid = MftGuid::new(
    0xC637_6A1E,
    0x8D0A,
    0x4027,
    [0xBE, 0x45, 0x6D, 0x9A, 0x0A, 0xD3, 0x9B, 0xB6],
);
pub const MF_MT_AVG_BITRATE: MftGuid = MftGuid::new(
    0x2033_2624,
    0xFB0D,
    0x4D9E,
    [0xBD, 0x0D, 0xCB, 0xF6, 0x78, 0x6C, 0x10, 0x2E],
);
pub const MF_MT_INTERLACE_MODE: MftGuid = MftGuid::new(
    0xE272_4BB8,
    0xE676,
    0x4806,
    [0xB4, 0xB2, 0xA8, 0xD6, 0xEF, 0x44, 0xF5, 0xE1],
);
pub const MF_MT_FIXED_SIZE_SAMPLES: MftGuid = MftGuid::new(
    0xB8EB_EFAF,
    0xB718,
    0x4E04,
    [0xB0, 0xA9, 0x11, 0x67, 0x75, 0xE3, 0x32, 0x1B],
);
pub const MF_MT_ALL_SAMPLES_INDEPENDENT: MftGuid = MftGuid::new(
    0xC917_3739,
    0x5E56,
    0x461C,
    [0xB7, 0x13, 0x46, 0xFB, 0x99, 0x5C, 0xB9, 0x5F],
);
pub const MF_MT_MPEG2_PROFILE: MftGuid = MftGuid::new(
    0xAD76_A80B,
    0x2D5C,
    0x4E0B,
    [0x92, 0xFD, 0x38, 0xBE, 0xB2, 0x6E, 0x9A, 0x2F],
);
pub const MF_MT_MPEG_SEQUENCE_HEADER: MftGuid = MftGuid::new(
    0x3C03_6D19,
    0x3987,
    0x42F5,
    [0x9B, 0xDC, 0x02, 0xB5, 0xC6, 0x21, 0x3E, 0x54],
);
pub const MF_MT_USER_DATA: MftGuid = MftGuid::new(
    0xB60E_215B,
    0xB3A0,
    0x4A9D,
    [0x8B, 0xF7, 0xC8, 0x9D, 0x8C, 0x3E, 0xA3, 0x66],
);
pub const MF_MT_ORIGINAL_WAVE_FORMAT_TAG: MftGuid = MftGuid::new(
    0x8CBB_84AF,
    0xA0EF,
    0x4767,
    [0x94, 0xD1, 0x5A, 0x3E, 0x0C, 0x23, 0x9A, 0x11],
);
pub const MF_MT_AUDIO_SAMPLES_PER_SECOND: MftGuid = MftGuid::new(
    0x5FAE_E7C2,
    0xF644,
    0x4C7B,
    [0x90, 0x2F, 0x20, 0x11, 0x20, 0xFA, 0xA0, 0x01],
);
pub const MF_MT_AUDIO_NUM_CHANNELS: MftGuid = MftGuid::new(
    0x37E4_8BF5,
    0x645E,
    0x4C5B,
    [0x89, 0xDE, 0xAD, 0xA9, 0xE2, 0x9B, 0x69, 0x6A],
);
pub const MF_MT_AUDIO_BITS_PER_SAMPLE: MftGuid = MftGuid::new(
    0xF2DE_B57F,
    0x40FA,
    0x4764,
    [0xAA, 0x33, 0xED, 0x4F, 0x2D, 0x1F, 0xF6, 0x69],
);
pub const MF_MT_AUDIO_BLOCK_ALIGNMENT: MftGuid = MftGuid::new(
    0x322D_E230,
    0x9EEB,
    0x43BD,
    [0xAB, 0x7A, 0xFF, 0x41, 0x22, 0x51, 0x54, 0x1D],
);
pub const MF_MT_AUDIO_AVG_BYTES_PER_SECOND: MftGuid = MftGuid::new(
    0x1AAB_75C8,
    0xCFEF,
    0x451C,
    [0xAB, 0x95, 0xAC, 0x03, 0x4B, 0x8E, 0x17, 0x31],
);
pub const MF_TRANSFORM_ASYNC: MftGuid = MftGuid::new(
    0xF81A_699A,
    0x649A,
    0x497D,
    [0x8C, 0x73, 0x29, 0xF8, 0xFE, 0xD6, 0xAD, 0x7A],
);
pub const MF_TRANSFORM_ASYNC_UNLOCK: MftGuid = MftGuid::new(
    0xE566_6D6B,
    0x3422,
    0x4EB6,
    [0xA4, 0x21, 0xDA, 0x7D, 0xB1, 0xF8, 0xE2, 0x07],
);
pub const MF_SA_D3D11_AWARE: MftGuid = MftGuid::new(
    0x206B_4FC8,
    0xFCF9,
    0x4C51,
    [0xAF, 0xE3, 0x97, 0x64, 0x36, 0x9E, 0x33, 0xA0],
);
pub const MF_SA_D3D11_BINDFLAGS: MftGuid = MftGuid::new(
    0xEACF_97AD,
    0x065C,
    0x4408,
    [0xBE, 0xE3, 0xFD, 0xCB, 0xFD, 0x12, 0x8B, 0xE2],
);
pub const MF_SAMPLE_EXT_DISCONTINUITY: MftGuid = MftGuid::new(
    0x9FB9_2414,
    0x1105,
    0x4E8D,
    [0x9B, 0x2C, 0xA1, 0x90, 0xE4, 0x11, 0x1D, 0x01],
);
pub const MF_SAMPLE_EXT_INTERLACED: MftGuid = MftGuid::new(
    0xB1D5_830A,
    0xDEB8,
    0x40E3,
    [0x90, 0xFA, 0x38, 0x99, 0x43, 0x71, 0x64, 0x61],
);
pub const MF_SAMPLE_EXT_DECODE_TIMESTAMP: MftGuid = MftGuid::new(
    0x73A9_54D4,
    0x09E2,
    0x4861,
    [0xBE, 0xFC, 0x94, 0xBD, 0x97, 0xC0, 0x8E, 0x6E],
);
pub const MF_SAMPLE_EXT_CLEAN_POINT: MftGuid = MftGuid::new(
    0x9CDF_01D8,
    0xA0F0,
    0x43BA,
    [0xB0, 0x77, 0xEA, 0xA0, 0x6C, 0xBD, 0x72, 0x8A],
);

// ============================================================================
// Mapping Tables (`pair_format_guid`)
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PairFormatGuid {
    pub fourcc: VlcFourcc,
    pub guid: MftGuid,
}

/// Video codec table (`video_codec_table[]`).
pub const VIDEO_CODEC_TABLE: &[PairFormatGuid] = &[
    PairFormatGuid {
        fourcc: VLC_CODEC_H264,
        guid: MF_VIDEO_FORMAT_H264,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_MPGV,
        guid: MF_VIDEO_FORMAT_MPEG2,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_MP2V,
        guid: MF_VIDEO_FORMAT_MPEG2,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_MP1V,
        guid: MF_VIDEO_FORMAT_MPG1,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_MJPG,
        guid: MF_VIDEO_FORMAT_MJPG,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_WMV1,
        guid: MF_VIDEO_FORMAT_WMV1,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_WMV2,
        guid: MF_VIDEO_FORMAT_WMV2,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_WMV3,
        guid: MF_VIDEO_FORMAT_WMV3,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_VC1,
        guid: MF_VIDEO_FORMAT_WVC1,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_AV1,
        guid: MF_VIDEO_FORMAT_AV1,
    },
];

/// Raw chroma format table (`chroma_format_table[]`).
pub const CHROMA_FORMAT_TABLE: &[PairFormatGuid] = &[
    PairFormatGuid {
        fourcc: VLC_CODEC_NV12,
        guid: MF_VIDEO_FORMAT_NV12,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_I420,
        guid: MF_VIDEO_FORMAT_I420,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_YV12,
        guid: MF_VIDEO_FORMAT_YV12,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_YV12,
        guid: MF_VIDEO_FORMAT_IYUV,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_YUYV,
        guid: MF_VIDEO_FORMAT_YUY2,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_BGRX,
        guid: MF_VIDEO_FORMAT_RGB32,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_BGR24,
        guid: MF_VIDEO_FORMAT_RGB24,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_BGRA,
        guid: MF_VIDEO_FORMAT_ARGB32,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_GREY,
        guid: MF_VIDEO_FORMAT_L8,
    },
];

/// Audio codec table (`audio_codec_table[]`).
pub const AUDIO_CODEC_TABLE: &[PairFormatGuid] = &[
    PairFormatGuid {
        fourcc: VLC_CODEC_MPGA,
        guid: MF_AUDIO_FORMAT_MPEG,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_MP3,
        guid: MF_AUDIO_FORMAT_MP3,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_DTS,
        guid: MF_AUDIO_FORMAT_DTS,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_MP4A,
        guid: MF_AUDIO_FORMAT_AAC,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_WMA2,
        guid: MF_AUDIO_FORMAT_WMAUDIO_V8,
    },
    PairFormatGuid {
        fourcc: VLC_CODEC_A52,
        guid: MF_AUDIO_FORMAT_DOLBY_AC3,
    },
];

/// MFT registration type info (`MFT_REGISTER_TYPE_INFO`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MftRegisterTypeInfo {
    pub major_type: MftGuid,
    pub subtype: MftGuid,
}

/// Convert a VLC tick (microseconds) to 100-nanosecond Media Foundation time (`MSFTIME_FROM_VLC_TICK`).
#[inline]
pub const fn msftime_from_vlc_tick(tick: VlcTick) -> i64 {
    tick.saturating_mul(10)
}

/// Convert 100-nanosecond Media Foundation time to a VLC tick (`VLC_TICK_FROM_MSFTIME`).
#[inline]
pub const fn vlc_tick_from_msftime(msftime: i64) -> VlcTick {
    msftime / 10
}

/// Map a codec FourCC and major type (`MFMediaType_Video` / `MFMediaType_Audio`) to `MftRegisterTypeInfo`.
pub fn mf_type_from_codec(major_type: MftGuid, codec: VlcFourcc) -> Result<MftRegisterTypeInfo, HResult> {
    let table = if major_type == MF_MEDIA_TYPE_VIDEO {
        VIDEO_CODEC_TABLE
    } else {
        AUDIO_CODEC_TABLE
    };
    for entry in table {
        if entry.fourcc == codec {
            return Ok(MftRegisterTypeInfo {
                major_type,
                subtype: entry.guid,
            });
        }
    }
    Err(HResult::E_INVALIDARG)
}

/// Map a Media Foundation subtype GUID to a raw VLC chroma FourCC (`MFFormatToChroma`).
pub fn mf_format_to_chroma(guid: MftGuid) -> Option<VlcFourcc> {
    CHROMA_FORMAT_TABLE
        .iter()
        .find(|entry| entry.guid == guid)
        .map(|entry| entry.fourcc)
}

/// Map a raw PCM/float audio format FourCC to `MftRegisterTypeInfo` (`MFTypeFromAudio`).
pub fn mf_type_from_audio(audio_format: VlcFourcc) -> Result<MftRegisterTypeInfo, HResult> {
    if audio_format == VLC_CODEC_F32L {
        Ok(MftRegisterTypeInfo {
            major_type: MF_MEDIA_TYPE_AUDIO,
            subtype: MF_AUDIO_FORMAT_FLOAT,
        })
    } else if audio_format == VLC_CODEC_S16L {
        Ok(MftRegisterTypeInfo {
            major_type: MF_MEDIA_TYPE_AUDIO,
            subtype: MF_AUDIO_FORMAT_PCM,
        })
    } else {
        Err(HResult::E_INVALIDARG)
    }
}

/// Lookup a codec FourCC in a `PairFormatGuid` table (`MFFormatToCodec`).
pub fn mf_format_to_codec(table: &[PairFormatGuid], guid: MftGuid) -> Option<VlcFourcc> {
    table
        .iter()
        .find(|entry| entry.guid == guid)
        .map(|entry| entry.fourcc)
}

/// Map a VLC chroma FourCC (or D3D11VA opaque video context) to `MftRegisterTypeInfo` (`MFTypeFromChroma`).
pub fn mf_type_from_chroma(
    mut chroma: VlcFourcc,
    vctx_d3d11_fourcc: Option<VlcFourcc>,
) -> Result<MftRegisterTypeInfo, HResult> {
    if let Some(underlying) = vctx_d3d11_fourcc {
        chroma = underlying;
    }
    for entry in CHROMA_FORMAT_TABLE {
        if entry.fourcc == chroma {
            return Ok(MftRegisterTypeInfo {
                major_type: MF_MEDIA_TYPE_VIDEO,
                subtype: entry.guid,
            });
        }
    }
    Err(HResult::E_INVALIDARG)
}

/// Map a Windows `WAVE_FORMAT_*` tag (`subtype.data1`) to a VLC audio FourCC (`wf_tag_to_fourcc`).
pub fn wf_tag_to_fourcc(tag: u32, bits_per_sample: u32) -> VlcFourcc {
    match tag {
        0x0001 => match bits_per_sample {
            8 => VlcFourcc::from_bytes(*b"u8  "),
            24 => VlcFourcc::from_bytes(*b"s24l"),
            32 => VlcFourcc::from_bytes(*b"s32l"),
            _ => VLC_CODEC_S16L,
        },
        0x0003 => VLC_CODEC_F32L,
        0x0050 => VLC_CODEC_MPGA,
        0x0055 => VLC_CODEC_MP3,
        0x0008 => VLC_CODEC_DTS,
        0x0161 => VLC_CODEC_WMA2,
        0x1610 => VLC_CODEC_MP4A,
        _ => VlcFourcc(tag),
    }
}

/// Return bits per sample for known raw audio FourCCs (`aout_BitsPerSample`).
pub fn aout_bits_per_sample(codec: VlcFourcc) -> u32 {
    if codec == VLC_CODEC_F32L {
        32
    } else if codec == VLC_CODEC_S16L {
        16
    } else {
        0
    }
}

// ============================================================================
// Media Foundation Attributes, Media Types, Samples, and Buffers
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MftAttributeValue {
    U32(u32),
    U64(u64),
    Guid(MftGuid),
    Blob(Vec<u8>),
    String(String),
}

/// Pure-Rust `IMFAttributes` container.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MftAttributes {
    entries: HashMap<MftGuid, MftAttributeValue>,
}

impl MftAttributes {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_u32(&mut self, key: MftGuid, val: u32) {
        self.entries.insert(key, MftAttributeValue::U32(val));
    }

    pub fn get_u32(&self, key: MftGuid) -> Result<u32, HResult> {
        match self.entries.get(&key) {
            Some(MftAttributeValue::U32(v)) => Ok(*v),
            _ => Err(HResult::MF_E_ATTRIBUTENOTFOUND),
        }
    }

    pub fn set_u64(&mut self, key: MftGuid, val: u64) {
        self.entries.insert(key, MftAttributeValue::U64(val));
    }

    pub fn get_u64(&self, key: MftGuid) -> Result<u64, HResult> {
        match self.entries.get(&key) {
            Some(MftAttributeValue::U64(v)) => Ok(*v),
            _ => Err(HResult::MF_E_ATTRIBUTENOTFOUND),
        }
    }

    pub fn set_guid(&mut self, key: MftGuid, val: MftGuid) {
        self.entries.insert(key, MftAttributeValue::Guid(val));
    }

    pub fn get_guid(&self, key: MftGuid) -> Result<MftGuid, HResult> {
        match self.entries.get(&key) {
            Some(MftAttributeValue::Guid(v)) => Ok(*v),
            _ => Err(HResult::MF_E_ATTRIBUTENOTFOUND),
        }
    }

    pub fn set_blob(&mut self, key: MftGuid, val: Vec<u8>) {
        self.entries.insert(key, MftAttributeValue::Blob(val));
    }

    pub fn get_blob(&self, key: MftGuid) -> Result<&[u8], HResult> {
        match self.entries.get(&key) {
            Some(MftAttributeValue::Blob(v)) => Ok(v.as_slice()),
            _ => Err(HResult::MF_E_ATTRIBUTENOTFOUND),
        }
    }

    pub fn get_blob_size(&self, key: MftGuid) -> Result<usize, HResult> {
        self.get_blob(key).map(|b| b.len())
    }

    pub fn set_string(&mut self, key: MftGuid, val: impl Into<String>) {
        self.entries
            .insert(key, MftAttributeValue::String(val.into()));
    }

    pub fn get_string(&self, key: MftGuid) -> Result<&str, HResult> {
        match self.entries.get(&key) {
            Some(MftAttributeValue::String(s)) => Ok(s.as_str()),
            _ => Err(HResult::MF_E_ATTRIBUTENOTFOUND),
        }
    }

    /// `MFSetAttributeSize` / `MFSetAttributeRatio`: pack two `u32` values into a `u64`.
    pub fn set_attribute_2xu32(&mut self, key: MftGuid, high: u32, low: u32) {
        let packed = ((high as u64) << 32) | (low as u64);
        self.set_u64(key, packed);
    }

    /// `MFGetAttributeSize` / `MFGetAttributeRatio`.
    pub fn get_attribute_2xu32(&self, key: MftGuid) -> Result<(u32, u32), HResult> {
        let packed = self.get_u64(key)?;
        Ok(((packed >> 32) as u32, (packed & 0xFFFF_FFFF) as u32))
    }
}

/// Pure-Rust `IMFMediaType`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MftMediaType {
    pub attrs: MftAttributes,
}

impl MftMediaType {
    pub fn new(major_type: MftGuid, subtype: MftGuid) -> Self {
        let mut attrs = MftAttributes::new();
        attrs.set_guid(MF_MT_MAJOR_TYPE, major_type);
        attrs.set_guid(MF_MT_SUBTYPE, subtype);
        Self { attrs }
    }

    pub fn subtype(&self) -> Result<MftGuid, HResult> {
        self.attrs.get_guid(MF_MT_SUBTYPE)
    }

    pub fn major_type(&self) -> Result<MftGuid, HResult> {
        self.attrs.get_guid(MF_MT_MAJOR_TYPE)
    }
}

/// Pure-Rust `IMFMediaBuffer`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MftMediaBuffer {
    pub data: Vec<u8>,
    pub current_length: usize,
    pub max_length: usize,
    pub alignment: usize,
    pub dxgi_surface_id: Option<u32>,
}

impl MftMediaBuffer {
    pub fn new(allocation_size: usize, alignment: usize) -> Self {
        Self {
            data: vec![0u8; allocation_size],
            current_length: 0,
            max_length: allocation_size,
            alignment,
            dxgi_surface_id: None,
        }
    }

    pub fn set_current_length(&mut self, len: usize) -> Result<(), HResult> {
        if len > self.max_length {
            return Err(HResult::E_INVALIDARG);
        }
        self.current_length = len;
        Ok(())
    }

    pub fn write_bytes(&mut self, src: &[u8]) -> Result<(), HResult> {
        if src.len() > self.max_length {
            return Err(HResult::E_INVALIDARG);
        }
        self.data[..src.len()].copy_from_slice(src);
        self.current_length = src.len();
        Ok(())
    }
}

/// Pure-Rust `IMFSample`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MftSample {
    pub buffers: Vec<MftMediaBuffer>,
    pub sample_time: i64,
    pub sample_duration: i64,
    pub attrs: MftAttributes,
}

impl MftSample {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_buffer(&mut self, buf: MftMediaBuffer) {
        self.buffers.push(buf);
    }

    pub fn remove_all_buffers(&mut self) {
        self.buffers.clear();
    }

    pub fn buffer_count(&self) -> usize {
        self.buffers.len()
    }
}

/// `MFT_INPUT_STREAM_INFO`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct MftInputStreamInfo {
    pub max_latency: i64,
    pub flags: u32,
    pub cb_size: usize,
    pub cb_max_lookahead: usize,
    pub cb_alignment: usize,
}

/// `MFT_OUTPUT_STREAM_INFO`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct MftOutputStreamInfo {
    pub flags: u32,
    pub cb_size: usize,
    pub cb_alignment: usize,
}

/// `MFT_MESSAGE_TYPE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MftMessageType {
    CommandFlush,
    CommandDrain,
    NotifyStartOfStream,
    NotifyEndOfStream,
}

/// `MediaEventType` for async MFTs.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MediaEventType {
    TransformNeedInput,
    TransformHaveOutput,
    TransformDrainComplete,
    Unsupported(u32),
}

// ============================================================================
// VLC Format, Picture, Plane, and H.264 Annex-B Helper Equivalents
// ============================================================================

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u32,
    pub bitspersample: u32,
    pub blockalign: u32,
    pub physical_channels: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub extra: Vec<u8>,
    pub video: VideoFormat,
    pub audio: AudioFormat,
}

/// Plane descriptor (`plane_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub visible_lines: usize,
    pub pitch: usize,
    pub visible_pitch: usize,
}

impl Plane {
    pub fn new(lines: usize, pitch: usize, visible_lines: usize, visible_pitch: usize) -> Self {
        Self {
            pixels: vec![0u8; lines * pitch],
            lines,
            visible_lines,
            pitch,
            visible_pitch,
        }
    }
}

/// Chroma plane ratio description (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaPlaneRatio {
    pub w_num: u32,
    pub w_den: u32,
    pub h_num: u32,
    pub h_den: u32,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub planes: Vec<ChromaPlaneRatio>,
    pub pixel_size: u32,
}

/// Lookup chroma plane layout (`vlc_fourcc_GetChromaDescription`) for MFT raw formats.
pub fn vlc_fourcc_get_chroma_description(chroma: VlcFourcc) -> Option<ChromaDescription> {
    if chroma == VLC_CODEC_NV12 {
        Some(ChromaDescription {
            planes: vec![
                ChromaPlaneRatio {
                    w_num: 1,
                    w_den: 1,
                    h_num: 1,
                    h_den: 1,
                },
                ChromaPlaneRatio {
                    w_num: 1,
                    w_den: 1,
                    h_num: 1,
                    h_den: 2,
                },
            ],
            pixel_size: 1,
        })
    } else if chroma == VLC_CODEC_I420 || chroma == VLC_CODEC_YV12 {
        Some(ChromaDescription {
            planes: vec![
                ChromaPlaneRatio {
                    w_num: 1,
                    w_den: 1,
                    h_num: 1,
                    h_den: 1,
                },
                ChromaPlaneRatio {
                    w_num: 1,
                    w_den: 2,
                    h_num: 1,
                    h_den: 2,
                },
                ChromaPlaneRatio {
                    w_num: 1,
                    w_den: 2,
                    h_num: 1,
                    h_den: 2,
                },
            ],
            pixel_size: 1,
        })
    } else if chroma == VLC_CODEC_YUYV {
        Some(ChromaDescription {
            planes: vec![ChromaPlaneRatio {
                w_num: 1,
                w_den: 1,
                h_num: 1,
                h_den: 1,
            }],
            pixel_size: 2,
        })
    } else if chroma == VLC_CODEC_BGR24 {
        Some(ChromaDescription {
            planes: vec![ChromaPlaneRatio {
                w_num: 1,
                w_den: 1,
                h_num: 1,
                h_den: 1,
            }],
            pixel_size: 3,
        })
    } else if chroma == VLC_CODEC_BGRX || chroma == VLC_CODEC_BGRA {
        Some(ChromaDescription {
            planes: vec![ChromaPlaneRatio {
                w_num: 1,
                w_den: 1,
                h_num: 1,
                h_den: 1,
            }],
            pixel_size: 4,
        })
    } else if chroma == VLC_CODEC_GREY {
        Some(ChromaDescription {
            planes: vec![ChromaPlaneRatio {
                w_num: 1,
                w_den: 1,
                h_num: 1,
                h_den: 1,
            }],
            pixel_size: 1,
        })
    } else {
        None
    }
}

/// Decoded / input video picture (`picture_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
    pub progressive: bool,
    pub hw_context_surface_id: Option<u32>,
}

/// Copy a packed buffer (no padding) into a `Picture` (`CopyPackedBufferToPicture`).
pub fn copy_packed_buffer_to_picture(pic: &mut Picture, src: &[u8]) -> Result<(), HResult> {
    let mut offset = 0usize;
    for plane in &mut pic.planes {
        if plane.visible_pitch == plane.pitch {
            let plane_size = plane.pitch * plane.visible_lines;
            if offset + plane_size > src.len() {
                return Err(HResult::E_INVALIDARG);
            }
            plane.pixels[..plane_size].copy_from_slice(&src[offset..offset + plane_size]);
            offset += plane_size;
        } else {
            for line in 0..plane.visible_lines {
                if offset + plane.visible_pitch > src.len() {
                    return Err(HResult::E_INVALIDARG);
                }
                let dst_start = line * plane.pitch;
                plane.pixels[dst_start..dst_start + plane.visible_pitch]
                    .copy_from_slice(&src[offset..offset + plane.visible_pitch]);
                offset += plane.visible_pitch;
            }
        }
    }
    Ok(())
}

/// Minimal pure-Rust H.264 AVCC -> Annex-B conversion helper mirroring `hxxx_helper`.
#[derive(Debug, Clone, Default)]
pub struct HxxxHelper {
    pub input_nal_length_size: u8,
    pub sps_list: Vec<Vec<u8>>,
    pub pps_list: Vec<Vec<u8>>,
}

impl HxxxHelper {
    pub fn set_extra(&mut self, extra: &[u8]) {
        self.input_nal_length_size = 0;
        self.sps_list.clear();
        self.pps_list.clear();

        // Check AVCC configuration record (configurationVersion == 1, at least 7 bytes)
        if extra.len() < 7 || extra[0] != 1 {
            return;
        }
        self.input_nal_length_size = (extra[4] & 0x03) + 1;
        let mut idx = 5usize;
        let num_sps = (extra[idx] & 0x1F) as usize;
        idx += 1;
        for _ in 0..num_sps {
            if idx + 2 > extra.len() {
                return;
            }
            let len = u16::from_be_bytes([extra[idx], extra[idx + 1]]) as usize;
            idx += 2;
            if idx + len > extra.len() {
                return;
            }
            self.sps_list.push(extra[idx..idx + len].to_vec());
            idx += len;
        }
        if idx >= extra.len() {
            return;
        }
        let num_pps = extra[idx] as usize;
        idx += 1;
        for _ in 0..num_pps {
            if idx + 2 > extra.len() {
                return;
            }
            let len = u16::from_be_bytes([extra[idx], extra[idx + 1]]) as usize;
            idx += 2;
            if idx + len > extra.len() {
                return;
            }
            self.pps_list.push(extra[idx..idx + len].to_vec());
            idx += len;
        }
    }

    /// Build Annex-B extradata block (`hxxx_helper_get_extradata_block`).
    pub fn get_extradata_block(&self) -> Option<VlcFrame> {
        if self.sps_list.is_empty() && self.pps_list.is_empty() {
            return None;
        }
        let mut out = Vec::new();
        for nalu in self.sps_list.iter().chain(self.pps_list.iter()) {
            out.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
            out.extend_from_slice(nalu);
        }
        Some(VlcFrame::new(out))
    }

    /// Convert an AVCC length-prefixed packet to Annex-B (`hxxx_helper_process_block`).
    pub fn process_frame(&self, mut frame: VlcFrame) -> VlcFrame {
        let nal_len_size = self.input_nal_length_size as usize;
        if nal_len_size == 0 || nal_len_size > 4 {
            return frame;
        }
        let mut out = Vec::with_capacity(frame.data.len() + 16);
        let mut pos = 0usize;
        while pos + nal_len_size <= frame.data.len() {
            let mut nalu_len = 0usize;
            for b in &frame.data[pos..pos + nal_len_size] {
                nalu_len = (nalu_len << 8) | (*b as usize);
            }
            pos += nal_len_size;
            if nalu_len == 0 || pos + nalu_len > frame.data.len() {
                return frame;
            }
            out.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
            out.extend_from_slice(&frame.data[pos..pos + nalu_len]);
            pos += nalu_len;
        }
        if !out.is_empty() {
            frame.data = out;
        }
        frame
    }
}

// ============================================================================
// Direct3D Hardware Acceleration Stub/State (`vlc_mft_d3d` / `MFHW_d3d`)
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DecoderDeviceType {
    None,
    D3D11Va,
}

#[derive(Debug, Clone, Default)]
pub struct MfHwD3d {
    pub device_type: Option<DecoderDeviceType>,
    pub d3d11_fourcc: Option<VlcFourcc>,
    pub video_context_ready: bool,
}

impl MfHwD3d {
    pub fn release(&mut self) {
        self.video_context_ready = false;
    }
}

// ============================================================================
// Abstract MFT Trait (`IMFTransform` + `IMFMediaEventGenerator` + `IMFShutdown`)
// ============================================================================

pub enum ProcessOutputOutcome {
    Sample(MftSample),
    NeedMoreInput,
    StreamChange,
    TypeNotSet,
}

pub trait MftTransform {
    fn friendly_name(&self) -> &str {
        "<unknown>"
    }

    fn attributes(&self) -> Result<&MftAttributes, HResult>;
    fn attributes_mut(&mut self) -> Result<&mut MftAttributes, HResult>;

    fn output_stream_attributes_mut(&mut self, _stream_id: u32) -> Result<&mut MftAttributes, HResult> {
        Err(HResult::E_NOTIMPL)
    }

    fn get_stream_count(&self) -> Result<(u32, u32), HResult>;
    fn get_stream_ids(&self) -> Result<(u32, u32), HResult>;

    fn get_input_available_type(&self, stream_id: u32, index: usize) -> Result<MftMediaType, HResult>;
    fn set_input_type(&mut self, stream_id: u32, media_type: MftMediaType) -> Result<(), HResult>;

    fn get_output_available_type(&self, stream_id: u32, index: usize) -> Result<MftMediaType, HResult>;
    fn set_output_type(&mut self, stream_id: u32, media_type: MftMediaType) -> Result<(), HResult>;
    fn get_output_current_type(&self, stream_id: u32) -> Result<MftMediaType, HResult>;

    fn get_input_stream_info(&self, stream_id: u32) -> Result<MftInputStreamInfo, HResult>;
    fn get_output_stream_info(&self, stream_id: u32) -> Result<MftOutputStreamInfo, HResult>;

    fn process_message(&mut self, msg: MftMessageType) -> Result<(), HResult>;
    fn process_input(&mut self, stream_id: u32, sample: MftSample) -> Result<(), HResult>;
    fn process_output(
        &mut self,
        stream_id: u32,
        provided_sample: Option<&mut MftSample>,
    ) -> Result<ProcessOutputOutcome, HResult>;

    fn get_event(&mut self, no_wait: bool) -> Result<MediaEventType, HResult>;
    fn shutdown(&mut self) -> Result<(), HResult>;
}

// ============================================================================
// `mft_sys_t` and Subtypes (`mft_dec_*`, `mft_enc_*`)
// ============================================================================

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MftRole {
    AudioDecoder,
    VideoDecoder,
    AudioEncoder,
    VideoEncoder,
}

impl MftRole {
    pub const fn is_encoder(self) -> bool {
        matches!(self, Self::AudioEncoder | Self::VideoEncoder)
    }

    pub const fn category(self) -> EsCategory {
        match self {
            Self::AudioDecoder | Self::AudioEncoder => EsCategory::Audio,
            Self::VideoDecoder | Self::VideoEncoder => EsCategory::Video,
        }
    }
}

/// Unified Rust counterpart to `mft_sys_t`, `mft_dec_audio`, `mft_dec_video`,
/// `mft_enc_audio`, `mft_enc_video`, and `vlc_mft_d3d`.
pub struct MftSys {
    pub role: MftRole,
    pub mft: Option<Box<dyn MftTransform>>,
    pub is_async: bool,
    pub pending_input_events: i32,
    pub pending_output_events: i32,
    pub pending_drain_events: i32,
    pub input_stream_id: u32,
    pub input_type: Option<MftMediaType>,
    pub output_stream_id: u32,
    pub output_sample: Option<MftSample>,
    pub stream_started: bool,
    pub hw_d3d: Option<MfHwD3d>,
    pub hh: HxxxHelper,
    pub b_xps_pushed: bool,
    pub is_first_picture: bool,
    pub logs: Vec<String>,
}

impl MftSys {
    pub fn new(role: MftRole) -> Self {
        Self {
            role,
            mft: None,
            is_async: false,
            pending_input_events: 0,
            pending_output_events: 0,
            pending_drain_events: 0,
            input_stream_id: 0,
            input_type: None,
            output_stream_id: 0,
            output_sample: None,
            stream_started: false,
            hw_d3d: None,
            hh: HxxxHelper::default(),
            b_xps_pushed: false,
            is_first_picture: true,
            logs: Vec::new(),
        }
    }

    pub const fn is_encoder(&self) -> bool {
        self.role.is_encoder()
    }

    pub fn start_stream(&mut self) -> Result<(), HResult> {
        debug_assert!(!self.stream_started);
        let mft = self.mft.as_mut().ok_or(HResult::E_UNEXPECTED)?;
        mft.process_message(MftMessageType::NotifyStartOfStream)?;
        self.stream_started = true;
        Ok(())
    }

    pub fn end_stream(&mut self) -> Result<(), HResult> {
        if !self.stream_started {
            return Ok(());
        }
        let mft = self.mft.as_mut().ok_or(HResult::E_UNEXPECTED)?;
        mft.process_message(MftMessageType::NotifyEndOfStream)?;
        self.stream_started = false;
        Ok(())
    }

    pub fn flush_stream(&mut self) -> Result<(), HResult> {
        let mft = self.mft.as_mut().ok_or(HResult::E_UNEXPECTED)?;
        mft.process_message(MftMessageType::CommandFlush)?;
        self.stream_started = false;
        Ok(())
    }

    pub fn shutdown_stream(&mut self) -> Result<(), HResult> {
        let mft = self.mft.as_mut().ok_or(HResult::E_UNEXPECTED)?;
        mft.shutdown()
    }

    /// `mft_sys_t::DequeueMediaEvent`.
    pub fn dequeue_media_event(&mut self, wait: bool) -> Result<(), HResult> {
        let mft = self.mft.as_mut().ok_or(HResult::E_UNEXPECTED)?;
        let ev = mft.get_event(!wait)?;
        match ev {
            MediaEventType::TransformNeedInput => self.pending_input_events += 1,
            MediaEventType::TransformHaveOutput => self.pending_output_events += 1,
            MediaEventType::TransformDrainComplete => self.pending_drain_events += 1,
            MediaEventType::Unsupported(code) => {
                self.logs
                    .push(format!("Unsupported asynchronous event {code}."));
            }
        }
        Ok(())
    }

    /// `mft_sys_t::SetInputType`.
    pub fn set_input_type(
        &mut self,
        fmt_in: &EsFormat,
        reg_type: &MftRegisterTypeInfo,
    ) -> Result<(), HResult> {
        self.input_type = None;
        let mft = self.mft.as_mut().ok_or(HResult::E_UNEXPECTED)?;

        let mut idx = 0usize;
        let mut input_mt = loop {
            match mft.get_input_available_type(self.input_stream_id, idx) {
                Ok(mt) => {
                    let subtype = mt.subtype()?;
                    if subtype == reg_type.subtype {
                        break mt;
                    }
                    idx += 1;
                }
                Err(HResult::MF_E_NO_MORE_TYPES) => return Err(HResult::MF_E_NO_MORE_TYPES),
                Err(HResult::MF_E_TRANSFORM_TYPE_NOT_SET) => {
                    return Err(HResult::MF_E_TRANSFORM_TYPE_NOT_SET);
                }
                Err(e) => return Err(e),
            }
        };

        if fmt_in.cat == EsCategory::Video {
            input_mt.attrs.set_attribute_2xu32(
                MF_MT_FRAME_SIZE,
                fmt_in.video.visible_width,
                fmt_in.video.visible_height,
            );
            if fmt_in.video.frame_rate != 0 && fmt_in.video.frame_rate_base != 0 {
                input_mt.attrs.set_attribute_2xu32(
                    MF_MT_FRAME_RATE,
                    fmt_in.video.frame_rate,
                    fmt_in.video.frame_rate_base,
                );
            }
        } else {
            input_mt
                .attrs
                .set_u32(MF_MT_ORIGINAL_WAVE_FORMAT_TAG, reg_type.subtype.data1);
            if fmt_in.audio.rate != 0 {
                input_mt
                    .attrs
                    .set_u32(MF_MT_AUDIO_SAMPLES_PER_SECOND, fmt_in.audio.rate);
            }
            if fmt_in.audio.channels != 0 {
                input_mt
                    .attrs
                    .set_u32(MF_MT_AUDIO_NUM_CHANNELS, fmt_in.audio.channels);
            }
            if fmt_in.audio.bitspersample != 0 {
                input_mt
                    .attrs
                    .set_u32(MF_MT_AUDIO_BITS_PER_SAMPLE, fmt_in.audio.bitspersample);
            }
            if fmt_in.audio.blockalign != 0 {
                input_mt
                    .attrs
                    .set_u32(MF_MT_AUDIO_BLOCK_ALIGNMENT, fmt_in.audio.blockalign);
            }
            if fmt_in.bitrate != 0 {
                input_mt
                    .attrs
                    .set_u32(MF_MT_AUDIO_AVG_BYTES_PER_SECOND, fmt_in.bitrate / 8);
            }
        }

        if !fmt_in.extra.is_empty()
            && matches!(
                input_mt.attrs.get_blob_size(MF_MT_USER_DATA),
                Err(HResult::MF_E_ATTRIBUTENOTFOUND)
            )
        {
            input_mt
                .attrs
                .set_blob(MF_MT_USER_DATA, fmt_in.extra.clone());
        }

        mft.set_input_type(self.input_stream_id, input_mt.clone())?;
        self.input_type = Some(input_mt);
        Ok(())
    }

    /// `mft_sys_t::SetOutputType`.
    pub fn set_output_type(
        &mut self,
        req_subtype: MftGuid,
        fmt_out: &mut EsFormat,
    ) -> Result<(), HResult> {
        let is_encoder = self.is_encoder();
        let output_stream_id = self.output_stream_id;
        let mft = self.mft.as_mut().ok_or(HResult::E_UNEXPECTED)?;

        let mut best_bitrate: u32 = 0;
        let mut best_index: usize = 0;
        let mut output_type_index: Option<usize> = None;

        let mut i = 0usize;
        while output_type_index.is_none() {
            let mt = match mft.get_output_available_type(output_stream_id, i) {
                Ok(mt) => mt,
                Err(HResult::MF_E_NO_MORE_TYPES) => break,
                Err(HResult::MF_E_TRANSFORM_TYPE_NOT_SET) => {
                    return Err(HResult::MF_E_TRANSFORM_TYPE_NOT_SET);
                }
                Err(e) => return Err(e),
            };
            let subtype = mt.subtype()?;
            if !req_subtype.is_null() && subtype != req_subtype {
                i += 1;
                continue;
            }

            if fmt_out.cat == EsCategory::Video {
                if is_encoder {
                    if mf_format_to_codec(VIDEO_CODEC_TABLE, subtype).is_some() {
                        output_type_index = Some(i);
                    }
                } else if mf_format_to_chroma(subtype).is_some() {
                    output_type_index = Some(i);
                }
            } else if req_subtype.is_null() {
                if let Ok(bits_per_sample) = mt.attrs.get_u32(MF_MT_AUDIO_BITS_PER_SAMPLE) {
                    if (bits_per_sample == 32 && subtype == MF_AUDIO_FORMAT_FLOAT)
                        || (bits_per_sample == 16 && subtype == MF_AUDIO_FORMAT_PCM)
                    {
                        output_type_index = Some(i);
                    }
                }
            } else {
                let rate = mt
                    .attrs
                    .get_u32(MF_MT_AUDIO_SAMPLES_PER_SECOND)
                    .unwrap_or(0);
                let channels = mt.attrs.get_u32(MF_MT_AUDIO_NUM_CHANNELS).unwrap_or(0);
                let abps = mt
                    .attrs
                    .get_u32(MF_MT_AUDIO_AVG_BYTES_PER_SECOND)
                    .unwrap_or(0);
                if rate == fmt_out.audio.rate
                    && channels == fmt_out.audio.channels
                    && abps > best_bitrate
                    && (fmt_out.bitrate == 0 || (8 * abps) <= fmt_out.bitrate)
                {
                    best_bitrate = abps;
                    best_index = i;
                }
            }
            i += 1;
        }

        let chosen_idx = output_type_index.unwrap_or(best_index);
        let mut output_mt = mft.get_output_available_type(output_stream_id, chosen_idx)?;
        let mut subtype = output_mt.subtype()?;

        if fmt_out.cat == EsCategory::Video {
            if is_encoder {
                if let Some(codec) = mf_format_to_codec(VIDEO_CODEC_TABLE, subtype) {
                    fmt_out.codec = codec;
                }
            } else {
                fmt_out.codec = match mf_format_to_chroma(subtype) {
                    Some(c) => c,
                    None => {
                        if subtype == MF_VIDEO_FORMAT_IYUV {
                            subtype = MF_VIDEO_FORMAT_I420;
                        }
                        VlcFourcc(subtype.data1)
                    }
                };
            }
        }

        if fmt_out.cat == EsCategory::Video && is_encoder {
            if fmt_out.bitrate != 0 {
                fmt_out.bitrate = 1_000_000;
            }
            output_mt.attrs.set_u32(MF_MT_AVG_BITRATE, fmt_out.bitrate);

            if fmt_out.video.frame_rate != 0 && fmt_out.video.frame_rate_base != 0 {
                output_mt.attrs.set_attribute_2xu32(
                    MF_MT_FRAME_RATE,
                    fmt_out.video.frame_rate,
                    fmt_out.video.frame_rate_base,
                );
            }

            output_mt.attrs.set_attribute_2xu32(
                MF_MT_FRAME_SIZE,
                fmt_out.video.visible_width,
                fmt_out.video.visible_height,
            );
            output_mt
                .attrs
                .set_attribute_2xu32(MF_MT_PIXEL_ASPECT_RATIO, 1, 1);
            output_mt
                .attrs
                .set_u32(MF_MT_INTERLACE_MODE, MF_VIDEO_INTERLACE_PROGRESSIVE);
            output_mt.attrs.set_u32(MF_MT_FIXED_SIZE_SAMPLES, 0);
            output_mt.attrs.set_u32(MF_MT_ALL_SAMPLES_INDEPENDENT, 1);

            if fmt_out.codec == VLC_CODEC_H264 {
                output_mt
                    .attrs
                    .set_u32(MF_MT_MPEG2_PROFILE, E_AV_ENC_H264_VPROFILE_HIGH);
            }
        }

        mft.set_output_type(output_stream_id, output_mt)?;
        let current_mt = mft.get_output_current_type(output_stream_id)?;

        if fmt_out.cat == EsCategory::Video {
            if fmt_out.codec == VLC_CODEC_H264 {
                if let Ok(blob) = current_mt.attrs.get_blob(MF_MT_MPEG_SEQUENCE_HEADER) {
                    if !blob.is_empty() {
                        fmt_out.extra = blob.to_vec();
                    }
                }
            }
        } else {
            if let Ok(bps) = current_mt.attrs.get_u32(MF_MT_AUDIO_BITS_PER_SAMPLE) {
                if bps != 0 {
                    fmt_out.audio.bitspersample = bps;
                }
            }
            if let Ok(ch) = current_mt.attrs.get_u32(MF_MT_AUDIO_NUM_CHANNELS) {
                if ch != 0 {
                    fmt_out.audio.channels = ch;
                }
            }
            if let Ok(rate) = current_mt.attrs.get_u32(MF_MT_AUDIO_SAMPLES_PER_SECOND) {
                if rate != 0 {
                    fmt_out.audio.rate = rate;
                }
            }

            fmt_out.codec = wf_tag_to_fourcc(subtype.data1, fmt_out.audio.bitspersample);
            let ch_idx = (fmt_out.audio.channels as usize).min(PI_CHANNELS_MAPS.len() - 1);
            fmt_out.audio.physical_channels = PI_CHANNELS_MAPS[ch_idx];

            if fmt_out.codec == VLC_CODEC_MP4A {
                if let Ok(blob) = current_mt.attrs.get_blob(MF_MT_USER_DATA) {
                    if blob.len() > HEAAC_EXTRA_HEADER_OFFSET {
                        fmt_out.extra = blob[HEAAC_EXTRA_HEADER_OFFSET..].to_vec();
                    }
                }
            }
        }

        Ok(())
    }

    /// `AllocateInputSample`.
    pub fn allocate_input_sample(&self, size: usize) -> Result<MftSample, HResult> {
        let mft = self.mft.as_ref().ok_or(HResult::E_UNEXPECTED)?;
        let input_info = mft.get_input_stream_info(self.input_stream_id)?;
        let allocation_size = input_info.cb_size.max(size);
        let mut sample = MftSample::new();
        sample.add_buffer(MftMediaBuffer::new(allocation_size, input_info.cb_alignment));
        Ok(sample)
    }

    /// `mft_sys_t::AllocateOutputSample`.
    /// Returns `Ok(None)` when the MFT provides its own output sample (`S_FALSE` in upstream).
    pub fn allocate_output_sample(&self, cat: EsCategory) -> Result<Option<MftSample>, HResult> {
        let mft = self.mft.as_ref().ok_or(HResult::E_UNEXPECTED)?;
        let output_info = mft.get_output_stream_info(self.output_stream_id)?;

        if (output_info.flags
            & (MFT_OUTPUT_STREAM_PROVIDES_SAMPLES | MFT_OUTPUT_STREAM_CAN_PROVIDE_SAMPLES))
            != 0
        {
            return Ok(None);
        }

        if cat == EsCategory::Video && !self.is_encoder() {
            let expected_flags = MFT_OUTPUT_STREAM_WHOLE_SAMPLES
                | MFT_OUTPUT_STREAM_SINGLE_SAMPLE_PER_BUFFER
                | MFT_OUTPUT_STREAM_FIXED_SAMPLE_SIZE;
            if (output_info.flags & expected_flags) != expected_flags {
                return Err(HResult::E_UNEXPECTED);
            }
        }

        let mut sample = MftSample::new();
        sample.add_buffer(MftMediaBuffer::new(
            output_info.cb_size,
            output_info.cb_alignment,
        ));
        Ok(Some(sample))
    }

    /// `EnableHardwareAcceleration`.
    pub fn enable_hardware_acceleration(&mut self, fmt_in: &EsFormat) -> Result<(), HResult> {
        let mft = self.mft.as_mut().ok_or(HResult::E_UNEXPECTED)?;
        let attrs = match mft.attributes_mut() {
            Ok(a) => a,
            Err(HResult::E_NOTIMPL) => return Ok(()),
            Err(e) => return Err(e),
        };
        if fmt_in.codec == VLC_CODEC_H264 {
            attrs.set_u32(CODECAPI_AVDEC_VIDEO_ACCELERATION_H264, 1);
        } else if fmt_in.codec == VLC_CODEC_WMV1
            || fmt_in.codec == VLC_CODEC_WMV2
            || fmt_in.codec == VLC_CODEC_WMV3
            || fmt_in.codec == VLC_CODEC_VC1
        {
            attrs.set_u32(CODECAPI_AVDEC_VIDEO_ACCELERATION_VC1, 1);
        } else if fmt_in.codec == VLC_CODEC_MPGV || fmt_in.codec == VLC_CODEC_MP2V {
            attrs.set_u32(CODECAPI_AVDEC_VIDEO_ACCELERATION_MPEG2, 1);
        }
        Ok(())
    }

    /// `vlc_mft_d3d::SetD3D`.
    pub fn set_d3d(&mut self, device_type: DecoderDeviceType, fourcc: Option<VlcFourcc>) -> Result<(), HResult> {
        if device_type != DecoderDeviceType::D3D11Va {
            return Err(HResult::E_ABORT);
        }
        let can_d3d11 = {
            let mft = self.mft.as_ref().ok_or(HResult::E_UNEXPECTED)?;
            let attrs = mft.attributes()?;
            attrs.get_u32(MF_SA_D3D11_AWARE).unwrap_or(0) != 0
        };
        if !can_d3d11 {
            return Err(HResult::E_ABORT);
        }
        self.hw_d3d = Some(MfHwD3d {
            device_type: Some(DecoderDeviceType::D3D11Va),
            d3d11_fourcc: fourcc,
            video_context_ready: false,
        });
        if let Some(mft) = self.mft.as_mut() {
            if let Ok(out_attrs) = mft.output_stream_attributes_mut(self.output_stream_id) {
                out_attrs.set_u32(MF_SA_D3D11_BINDFLAGS, D3D11_BIND_SHADER_RESOURCE);
            }
        }
        Ok(())
    }

    /// `InitializeMFT` for decoder initialization.
    pub fn initialize_mft(
        &mut self,
        fmt_in: &EsFormat,
        fmt_out: &mut EsFormat,
        reg_type: &MftRegisterTypeInfo,
        dec_dev: Option<(DecoderDeviceType, Option<VlcFourcc>)>,
    ) -> VlcResult<()> {
        let res = (|| -> Result<(), HResult> {
            let is_async = {
                let mft = self.mft.as_mut().ok_or(HResult::E_UNEXPECTED)?;
                match mft.attributes_mut() {
                    Ok(attrs) => {
                        let async_flag = attrs.get_u32(MF_TRANSFORM_ASYNC).unwrap_or(0) != 0;
                        if async_flag {
                            attrs.set_u32(MF_TRANSFORM_ASYNC_UNLOCK, 1);
                        }
                        async_flag
                    }
                    Err(HResult::E_NOTIMPL) => false,
                    Err(e) => return Err(e),
                }
            };
            self.is_async = is_async;

            let (in_count, out_count) = {
                let mft = self.mft.as_ref().ok_or(HResult::E_UNEXPECTED)?;
                mft.get_stream_count()?
            };
            if in_count != 1 || out_count != 1 {
                self.logs
                    .push("MFT decoder should have 1 input stream and 1 output stream.".into());
                return Err(HResult::E_UNEXPECTED);
            }

            match self.mft.as_ref().unwrap().get_stream_ids() {
                Ok((in_id, out_id)) => {
                    self.input_stream_id = in_id;
                    self.output_stream_id = out_id;
                }
                Err(HResult::E_NOTIMPL) => {
                    self.input_stream_id = 0;
                    self.output_stream_id = 0;
                }
                Err(e) => return Err(e),
            }

            match self.set_input_type(fmt_in, reg_type) {
                Ok(()) | Err(HResult::MF_E_TRANSFORM_TYPE_NOT_SET) => {}
                Err(e) => return Err(e),
            }

            if fmt_in.cat == EsCategory::Video {
                let _ = self.enable_hardware_acceleration(fmt_in);
                if fmt_in.video.width != 0 {
                    if let Some((dev_type, d3d11_fcc)) = dec_dev {
                        let _ = self.set_d3d(dev_type, d3d11_fcc);
                    }
                }
                fmt_out.video = fmt_in.video.clone();
            } else {
                fmt_out.audio = fmt_in.audio.clone();
            }
            fmt_out.cat = fmt_in.cat;

            self.set_output_type(MftGuid::NULL, fmt_out)?;

            if self.input_type.is_none() {
                self.set_input_type(fmt_in, reg_type)?;
                if self.input_type.is_none() {
                    return Err(HResult::E_UNEXPECTED);
                }
            }

            self.start_stream()?;

            if fmt_in.codec == VLC_CODEC_H264 {
                self.hh.set_extra(&fmt_in.extra);
            }

            self.output_sample = self.allocate_output_sample(fmt_in.cat)?;
            Ok(())
        })();

        if let Err(e) = res {
            self.destroy_mft();
            return e.to_vlc_result();
        }
        Ok(())
    }

    /// `InitializeEncoder`.
    pub fn initialize_encoder(&mut self) -> VlcResult<()> {
        let res = (|| -> Result<(), HResult> {
            let is_async = {
                let mft = self.mft.as_mut().ok_or(HResult::E_UNEXPECTED)?;
                match mft.attributes_mut() {
                    Ok(attrs) => {
                        let async_flag = attrs.get_u32(MF_TRANSFORM_ASYNC).unwrap_or(0) != 0;
                        if async_flag {
                            attrs.set_u32(MF_TRANSFORM_ASYNC_UNLOCK, 1);
                        }
                        async_flag
                    }
                    Err(HResult::E_NOTIMPL) => false,
                    Err(e) => return Err(e),
                }
            };
            self.is_async = is_async;

            let (in_count, out_count) = {
                let mft = self.mft.as_ref().ok_or(HResult::E_UNEXPECTED)?;
                mft.get_stream_count()?
            };
            if in_count != 1 || out_count != 1 {
                self.logs
                    .push("MFT encoder should have 1 input stream and 1 output stream.".into());
                return Err(HResult::E_UNEXPECTED);
            }

            match self.mft.as_ref().unwrap().get_stream_ids() {
                Ok((in_id, out_id)) => {
                    self.input_stream_id = in_id;
                    self.output_stream_id = out_id;
                }
                Err(HResult::E_NOTIMPL) => {
                    self.input_stream_id = 0;
                    self.output_stream_id = 0;
                }
                Err(e) => return Err(e),
            }
            Ok(())
        })();

        res.map_err(|_| VlcError::Unsupported("InitializeEncoder failed".into()))
    }

    /// `DestroyMFT`.
    pub fn destroy_mft(&mut self) {
        if self.mft.is_some() {
            let _ = self.end_stream();

            if self.output_sample.is_none() {
                if let Some(mft) = self.mft.as_mut() {
                    if mft.process_message(MftMessageType::CommandDrain).is_ok() {
                        loop {
                            match mft.process_output(self.output_stream_id, None) {
                                Ok(ProcessOutputOutcome::NeedMoreInput)
                                | Ok(ProcessOutputOutcome::TypeNotSet)
                                | Err(HResult::MF_E_TRANSFORM_NEED_MORE_INPUT)
                                | Err(HResult::MF_E_TRANSFORM_TYPE_NOT_SET) => break,
                                Ok(_) => continue,
                                Err(_) => break,
                            }
                        }
                    }
                }
            }

            let _ = self.flush_stream();
            let _ = self.shutdown_stream();
        }
        if let Some(hw) = self.hw_d3d.as_mut() {
            hw.release();
        }
    }

    /// `ProcessInputStream` for encoded packets or raw audio blocks.
    pub fn process_input_stream(&mut self, frame: &VlcFrame) -> VlcResult<()> {
        let mut sample = self
            .allocate_input_sample(frame.data.len())
            .map_err(|e| VlcError::Generic(format!("AllocateInputSample failed: {e}")))?;

        let buf = sample
            .buffers
            .get_mut(0)
            .ok_or_else(|| VlcError::Generic("missing input buffer".into()))?;
        buf.write_bytes(&frame.data)
            .map_err(|e| VlcError::Generic(format!("write input buffer failed: {e}")))?;

        let ts = if frame.pts == VLC_TICK_INVALID {
            frame.dts
        } else {
            frame.pts
        };
        sample.sample_time = msftime_from_vlc_tick(ts);

        let mft = self
            .mft
            .as_mut()
            .ok_or_else(|| VlcError::Generic("missing MFT instance".into()))?;
        mft.process_input(self.input_stream_id, sample)
            .map_err(|e| VlcError::Generic(format!("ProcessInput failed: {e}")))
    }

    /// `mft_enc_video::ProcessInputPicture`.
    pub fn process_input_picture(&mut self, pic: &Picture) -> Result<(), HResult> {
        let chroma_desc = vlc_fourcc_get_chroma_description(pic.format.chroma)
            .ok_or(HResult::E_INVALIDARG)?;

        let mut alloc_size = 0usize;
        let mut dst_planes = Vec::with_capacity(chroma_desc.planes.len());
        for ratio in &chroma_desc.planes {
            let lines = (pic.format.visible_height as usize) * (ratio.h_num as usize)
                / (ratio.h_den as usize);
            let pitch = (pic.format.visible_width as usize) * (ratio.w_num as usize)
                / (ratio.w_den as usize)
                * (chroma_desc.pixel_size as usize);
            alloc_size += pitch * lines;
            dst_planes.push((lines, pitch));
        }

        let mut sample = self.allocate_input_sample(alloc_size)?;
        let buf = sample.buffers.get_mut(0).ok_or(HResult::E_UNEXPECTED)?;

        let mut offset = 0usize;
        for (idx, &(lines, pitch)) in dst_planes.iter().enumerate() {
            let src_plane = pic.planes.get(idx).ok_or(HResult::E_INVALIDARG)?;
            let copy_w = pitch.min(src_plane.visible_pitch);
            let copy_h = lines.min(src_plane.visible_lines);
            for y in 0..copy_h {
                let src_start = y * src_plane.pitch;
                let dst_start = offset + y * pitch;
                if src_start + copy_w > src_plane.pixels.len() {
                    return Err(HResult::E_INVALIDARG);
                }
                buf.data[dst_start..dst_start + copy_w]
                    .copy_from_slice(&src_plane.pixels[src_start..src_start + copy_w]);
            }
            offset += pitch * lines;
        }
        buf.set_current_length(offset)?;

        sample.sample_time = msftime_from_vlc_tick(pic.date);
        if pic.format.frame_rate != 0 {
            sample.sample_duration =
                10_000_000i64 * (pic.format.frame_rate_base as i64) / (pic.format.frame_rate as i64);
        }
        if self.is_first_picture {
            sample.attrs.set_u32(MF_SAMPLE_EXT_DISCONTINUITY, 1);
            self.is_first_picture = false;
        }

        let mft = self.mft.as_mut().ok_or(HResult::E_UNEXPECTED)?;
        mft.process_input(self.input_stream_id, sample)
    }

    /// `ProcessOutputStream` for decoder output.
    /// Returns `(keep_reading, decoded_video_pictures, decoded_audio_frames)`.
    pub fn process_output_stream(
        &mut self,
        fmt_in: &EsFormat,
        fmt_out: &mut EsFormat,
    ) -> VlcResult<(bool, Vec<Picture>, Vec<VlcFrame>)> {
        let mft = self
            .mft
            .as_mut()
            .ok_or_else(|| VlcError::Generic("missing MFT".into()))?;
        let outcome = mft
            .process_output(self.output_stream_id, self.output_sample.as_mut())
            .map_err(|e| VlcError::Generic(format!("ProcessOutput error: {e}")))?;

        match outcome {
            ProcessOutputOutcome::NeedMoreInput => Ok((false, Vec::new(), Vec::new())),
            ProcessOutputOutcome::StreamChange | ProcessOutputOutcome::TypeNotSet => {
                let keep_reading = matches!(outcome, ProcessOutputOutcome::StreamChange);
                if fmt_in.cat == EsCategory::Video {
                    fmt_out.video = fmt_in.video.clone();
                } else {
                    fmt_out.audio = fmt_in.audio.clone();
                }
                self.set_output_type(MftGuid::NULL, fmt_out)
                    .map_err(|e| VlcError::Generic(format!("SetOutputType failed: {e}")))?;
                self.output_sample = self
                    .allocate_output_sample(fmt_in.cat)
                    .map_err(|e| VlcError::Generic(format!("AllocateOutputSample failed: {e}")))?;
                Ok((keep_reading, Vec::new(), Vec::new()))
            }
            ProcessOutputOutcome::Sample(sample) => {
                let samp_time = vlc_tick_from_msftime(sample.sample_time);
                let mut pictures = Vec::new();
                let mut audio_frames = Vec::new();

                for buf in &sample.buffers {
                    if fmt_in.cat == EsCategory::Video {
                        let interlaced = sample.attrs.get_u32(MF_SAMPLE_EXT_INTERLACED).unwrap_or(0);
                        let mut pic = Picture {
                            format: fmt_out.video.clone(),
                            planes: Vec::new(),
                            date: samp_time,
                            progressive: interlaced == 0,
                            hw_context_surface_id: buf.dxgi_surface_id,
                        };
                        pic.format.chroma = fmt_out.codec;

                        if buf.dxgi_surface_id.is_none() {
                            if let Some(desc) = vlc_fourcc_get_chroma_description(fmt_out.codec) {
                                for ratio in &desc.planes {
                                    let lines = (fmt_out.video.visible_height as usize)
                                        * (ratio.h_num as usize)
                                        / (ratio.h_den as usize);
                                    let pitch = (fmt_out.video.visible_width as usize)
                                        * (ratio.w_num as usize)
                                        / (ratio.w_den as usize)
                                        * (desc.pixel_size as usize);
                                    pic.planes.push(Plane::new(lines, pitch, lines, pitch));
                                }
                                copy_packed_buffer_to_picture(
                                    &mut pic,
                                    &buf.data[..buf.current_length],
                                )
                                .map_err(|e| VlcError::Generic(format!("copy picture failed: {e}")))?;
                            }
                        }
                        pictures.push(pic);
                    } else {
                        if fmt_out.audio.bitspersample == 0 || fmt_out.audio.channels == 0 {
                            return Err(VlcError::InvalidArg("invalid audio output format".into()));
                        }
                        let frame_bytes =
                            (fmt_out.audio.bitspersample * fmt_out.audio.channels / 8) as usize;
                        if frame_bytes == 0 {
                            return Err(VlcError::InvalidArg("zero audio frame size".into()));
                        }
                        let mut frame = VlcFrame::new(buf.data[..buf.current_length].to_vec());
                        frame.pts = samp_time;
                        frame.nb_samples = (buf.current_length / frame_bytes) as u32;
                        audio_frames.push(frame);
                    }
                }

                if let Some(stored) = self.output_sample.as_mut() {
                    for b in &mut stored.buffers {
                        b.current_length = 0;
                    }
                }

                Ok((true, pictures, audio_frames))
            }
        }
    }

    /// `Flush`.
    pub fn flush(&mut self) {
        if self.flush_stream().is_ok() {
            let _ = self.start_stream();
        }
    }

    /// `DecodeSync`.
    pub fn decode_sync(
        &mut self,
        fmt_in: &EsFormat,
        fmt_out: &mut EsFormat,
        input: Option<VlcFrame>,
    ) -> VlcResult<(Vec<Picture>, Vec<VlcFrame>)> {
        if let Some(ref f) = input {
            if (f.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return Ok((Vec::new(), Vec::new()));
            }
        }

        if input.is_none() {
            if let Some(mft) = self.mft.as_mut() {
                mft.process_message(MftMessageType::CommandDrain)
                    .map_err(|e| VlcError::Generic(format!("draining failed: {e}")))?;
            }
        }

        let mut all_pics = Vec::new();
        let mut all_audio = Vec::new();

        loop {
            let (keep_reading, pics, audio) = self.process_output_stream(fmt_in, fmt_out)?;
            all_pics.extend(pics);
            all_audio.extend(audio);
            if !keep_reading {
                break;
            }
        }

        if let Some(mut frame) = input {
            if fmt_in.codec == VLC_CODEC_H264 {
                frame = self.hh.process_frame(frame);
                if self.hh.input_nal_length_size != 0 && !self.b_xps_pushed {
                    if let Some(xps) = self.hh.get_extradata_block() {
                        self.process_input_stream(&xps)?;
                        self.b_xps_pushed = true;
                    }
                }
            }
            self.process_input_stream(&frame)?;
        }

        Ok((all_pics, all_audio))
    }

    /// `DecodeAsync`.
    pub fn decode_async(
        &mut self,
        fmt_in: &EsFormat,
        fmt_out: &mut EsFormat,
        input: Option<VlcFrame>,
    ) -> VlcResult<(Vec<Picture>, Vec<VlcFrame>)> {
        let Some(frame) = input else {
            return Ok((Vec::new(), Vec::new()));
        };
        if (frame.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return Ok((Vec::new(), Vec::new()));
        }

        loop {
            match self.dequeue_media_event(false) {
                Ok(()) => continue,
                Err(HResult::MF_E_NO_EVENTS_AVAILABLE) => break,
                Err(e) => return Err(e.to_vlc_error()),
            }
        }

        let mut all_pics = Vec::new();
        let mut all_audio = Vec::new();

        if self.pending_output_events > 0 {
            self.pending_output_events -= 1;
            loop {
                let (keep_reading, pics, audio) = self.process_output_stream(fmt_in, fmt_out)?;
                all_pics.extend(pics);
                all_audio.extend(audio);
                if !keep_reading {
                    break;
                }
            }
        }

        while self.pending_input_events == 0 {
            match self.dequeue_media_event(true) {
                Ok(()) => {
                    if self.pending_output_events > 0 {
                        self.pending_output_events -= 1;
                        loop {
                            let (keep_reading, pics, audio) =
                                self.process_output_stream(fmt_in, fmt_out)?;
                            all_pics.extend(pics);
                            all_audio.extend(audio);
                            if !keep_reading {
                                break;
                            }
                        }
                        break;
                    }
                }
                Err(HResult::MF_E_NO_EVENTS_AVAILABLE) => break,
                Err(e) => return Err(e.to_vlc_error()),
            }
        }

        if self.pending_input_events > 0 {
            self.pending_input_events -= 1;
        }
        self.process_input_stream(&frame)?;
        Ok((all_pics, all_audio))
    }

    /// `mft_enc_video::ProcessOutput`.
    pub fn process_encoder_video_output(&mut self) -> Result<Vec<VlcFrame>, HResult> {
        let mut outputs = Vec::new();
        while !self.is_async || self.pending_output_events > 0 {
            let mut allocated = self.allocate_output_sample(EsCategory::Video)?;
            let mft = self.mft.as_mut().ok_or(HResult::E_UNEXPECTED)?;
            let outcome = mft.process_output(self.output_stream_id, allocated.as_mut())?;
            let sample = match outcome {
                ProcessOutputOutcome::NeedMoreInput => break,
                ProcessOutputOutcome::StreamChange | ProcessOutputOutcome::TypeNotSet => break,
                ProcessOutputOutcome::Sample(s) => s,
            };
            if self.is_async {
                self.pending_output_events -= 1;
            }

            let pts = vlc_tick_from_msftime(sample.sample_time);
            let dts = sample
                .attrs
                .get_u64(MF_SAMPLE_EXT_DECODE_TIMESTAMP)
                .map(|v| vlc_tick_from_msftime(v as i64))
                .unwrap_or(pts);
            let is_keyframe = sample
                .attrs
                .get_u32(MF_SAMPLE_EXT_CLEAN_POINT)
                .unwrap_or(0)
                != 0;

            for buf in &sample.buffers {
                let mut frame = VlcFrame::new(buf.data[..buf.current_length].to_vec());
                frame.pts = pts;
                frame.dts = dts;
                if is_keyframe {
                    frame.flags |= BLOCK_FLAG_TYPE_I;
                }
                outputs.push(frame);
            }
        }
        Ok(outputs)
    }

    /// `EncodeVideo`.
    pub fn encode_video(&mut self, pic: Option<&Picture>) -> VlcResult<Vec<VlcFrame>> {
        if pic.is_none() {
            if let Some(mft) = self.mft.as_mut() {
                mft.process_message(MftMessageType::CommandDrain)
                    .map_err(|e| VlcError::Generic(format!("draining failed: {e}")))?;
            }
        }
        let output = self
            .process_encoder_video_output()
            .map_err(|e| VlcError::Generic(format!("ProcessOutput failed: {e}")))?;
        if let Some(p) = pic {
            self.process_input_picture(p)
                .map_err(|e| VlcError::Generic(format!("ProcessInputPicture failed: {e}")))?;
        }
        Ok(output)
    }

    /// `EncodeVideoAsync`.
    pub fn encode_video_async(&mut self, pic: Option<&Picture>) -> VlcResult<Vec<VlcFrame>> {
        let mut output = Vec::new();
        if pic.is_none() {
            if let Some(mft) = self.mft.as_mut() {
                mft.process_message(MftMessageType::CommandDrain)
                    .map_err(|e| VlcError::Generic(format!("draining failed: {e}")))?;
            }
            while self.pending_drain_events == 0 {
                self.dequeue_media_event(true)
                    .map_err(|e| VlcError::Generic(format!("DequeueMediaEvent failed: {e}")))?;
                while self.pending_output_events > 0 {
                    let batch = self
                        .process_encoder_video_output()
                        .map_err(|e| VlcError::Generic(format!("ProcessOutput failed: {e}")))?;
                    output.extend(batch);
                }
            }
            self.pending_drain_events = 0;
            return Ok(output);
        }

        loop {
            match self.dequeue_media_event(false) {
                Ok(()) => continue,
                Err(HResult::MF_E_NO_EVENTS_AVAILABLE) => break,
                Err(e) => return Err(e.to_vlc_error()),
            }
        }

        while self.pending_output_events > 0 {
            match self.process_encoder_video_output() {
                Ok(batch) => output.extend(batch),
                Err(_) => break,
            }
        }

        if let Some(p) = pic {
            while self.pending_input_events == 0 {
                self.dequeue_media_event(true)
                    .map_err(|e| VlcError::Generic(format!("DequeueMediaEvent failed: {e}")))?;
                while self.pending_output_events > 0 {
                    let batch = self
                        .process_encoder_video_output()
                        .map_err(|e| VlcError::Generic(format!("ProcessOutput failed: {e}")))?;
                    output.extend(batch);
                }
            }
            self.pending_input_events -= 1;
            self.process_input_picture(p)
                .map_err(|e| VlcError::Generic(format!("ProcessInputPicture failed: {e}")))?;
        }

        Ok(output)
    }

    /// `EncodeAudio`.
    pub fn encode_audio(&mut self, input: Option<&VlcFrame>) -> VlcResult<Vec<VlcFrame>> {
        if let Some(f) = input {
            if (f.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return Ok(Vec::new());
            }
        }
        if input.is_none() {
            if let Some(mft) = self.mft.as_mut() {
                mft.process_message(MftMessageType::CommandDrain)
                    .map_err(|e| VlcError::Generic(format!("draining failed: {e}")))?;
            }
        }

        let mut outputs = Vec::new();
        loop {
            let mut allocated = self
                .allocate_output_sample(EsCategory::Audio)
                .map_err(|e| VlcError::Generic(format!("AllocateOutputSample failed: {e}")))?;
            let mft = self
                .mft
                .as_mut()
                .ok_or_else(|| VlcError::Generic("missing MFT".into()))?;
            let outcome = mft
                .process_output(self.output_stream_id, allocated.as_mut())
                .map_err(|e| VlcError::Generic(format!("ProcessOutput failed: {e}")))?;

            let sample = match outcome {
                ProcessOutputOutcome::NeedMoreInput
                | ProcessOutputOutcome::StreamChange
                | ProcessOutputOutcome::TypeNotSet => break,
                ProcessOutputOutcome::Sample(s) => s,
            };

            let samp_time = vlc_tick_from_msftime(sample.sample_time);
            for buf in &sample.buffers {
                let mut frame = VlcFrame::new(buf.data[..buf.current_length].to_vec());
                frame.pts = samp_time;
                outputs.push(frame);
            }
        }

        if let Some(frame) = input {
            self.process_input_stream(frame)?;
        }

        Ok(outputs)
    }
}

// ============================================================================
// Discovery / Enumeration Helper (`ListTransforms`, `FindMFT`)
// ============================================================================

/// Determine the `MFT_REGISTER_TYPE_INFO` for a decoder input format (`FindMFT` setup).
pub fn resolve_decoder_input_type(fmt_in: &EsFormat) -> VlcResult<(MftGuid, MftRegisterTypeInfo)> {
    if fmt_in.cat == EsCategory::Video {
        let info = mf_type_from_codec(MF_MEDIA_TYPE_VIDEO, fmt_in.codec).unwrap_or_else(|_| {
            let mut fallback = MF_VIDEO_FORMAT_BASE;
            fallback.data1 = fmt_in.codec.0;
            MftRegisterTypeInfo {
                major_type: MF_MEDIA_TYPE_VIDEO,
                subtype: fallback,
            }
        });
        Ok((MFT_CATEGORY_VIDEO_DECODER, info))
    } else {
        let info = mf_type_from_codec(MF_MEDIA_TYPE_AUDIO, fmt_in.codec)
            .or_else(|_| mf_type_from_audio(fmt_in.codec))
            .map_err(|_| {
                VlcError::Unsupported(format!("unsupported MFT audio codec {}", fmt_in.codec))
            })?;
        Ok((MFT_CATEGORY_AUDIO_DECODER, info))
    }
}

/// Pure-Rust in-memory software MFT transform usable for unit verification or pipelines.
pub struct MockPassthroughMft {
    pub name: String,
    pub attrs: MftAttributes,
    pub output_attrs: MftAttributes,
    pub available_inputs: Vec<MftMediaType>,
    pub available_outputs: Vec<MftMediaType>,
    pub input_set: Option<MftMediaType>,
    pub output_set: Option<MftMediaType>,
    pub input_info: MftInputStreamInfo,
    pub output_info: MftOutputStreamInfo,
    pub queue: VecDeque<MftSample>,
    pub events: VecDeque<MediaEventType>,
    pub is_shutdown: bool,
}

impl MockPassthroughMft {
    pub fn new(
        name: impl Into<String>,
        available_inputs: Vec<MftMediaType>,
        available_outputs: Vec<MftMediaType>,
    ) -> Self {
        Self {
            name: name.into(),
            attrs: MftAttributes::new(),
            output_attrs: MftAttributes::new(),
            available_inputs,
            available_outputs,
            input_set: None,
            output_set: None,
            input_info: MftInputStreamInfo {
                cb_size: 64,
                cb_alignment: 0,
                ..Default::default()
            },
            output_info: MftOutputStreamInfo {
                flags: MFT_OUTPUT_STREAM_WHOLE_SAMPLES
                    | MFT_OUTPUT_STREAM_SINGLE_SAMPLE_PER_BUFFER
                    | MFT_OUTPUT_STREAM_FIXED_SAMPLE_SIZE,
                cb_size: 64,
                cb_alignment: 0,
            },
            queue: VecDeque::new(),
            events: VecDeque::new(),
            is_shutdown: false,
        }
    }
}

impl MftTransform for MockPassthroughMft {
    fn friendly_name(&self) -> &str {
        &self.name
    }

    fn attributes(&self) -> Result<&MftAttributes, HResult> {
        Ok(&self.attrs)
    }

    fn attributes_mut(&mut self) -> Result<&mut MftAttributes, HResult> {
        Ok(&mut self.attrs)
    }

    fn output_stream_attributes_mut(&mut self, _stream_id: u32) -> Result<&mut MftAttributes, HResult> {
        Ok(&mut self.output_attrs)
    }

    fn get_stream_count(&self) -> Result<(u32, u32), HResult> {
        Ok((1, 1))
    }

    fn get_stream_ids(&self) -> Result<(u32, u32), HResult> {
        Err(HResult::E_NOTIMPL)
    }

    fn get_input_available_type(&self, _stream_id: u32, index: usize) -> Result<MftMediaType, HResult> {
        self.available_inputs
            .get(index)
            .cloned()
            .ok_or(HResult::MF_E_NO_MORE_TYPES)
    }

    fn set_input_type(&mut self, _stream_id: u32, media_type: MftMediaType) -> Result<(), HResult> {
        self.input_set = Some(media_type);
        Ok(())
    }

    fn get_output_available_type(&self, _stream_id: u32, index: usize) -> Result<MftMediaType, HResult> {
        self.available_outputs
            .get(index)
            .cloned()
            .ok_or(HResult::MF_E_NO_MORE_TYPES)
    }

    fn set_output_type(&mut self, _stream_id: u32, media_type: MftMediaType) -> Result<(), HResult> {
        self.output_set = Some(media_type);
        Ok(())
    }

    fn get_output_current_type(&self, _stream_id: u32) -> Result<MftMediaType, HResult> {
        self.output_set
            .clone()
            .ok_or(HResult::MF_E_TRANSFORM_TYPE_NOT_SET)
    }

    fn get_input_stream_info(&self, _stream_id: u32) -> Result<MftInputStreamInfo, HResult> {
        Ok(self.input_info)
    }

    fn get_output_stream_info(&self, _stream_id: u32) -> Result<MftOutputStreamInfo, HResult> {
        Ok(self.output_info)
    }

    fn process_message(&mut self, msg: MftMessageType) -> Result<(), HResult> {
        if msg == MftMessageType::CommandFlush {
            self.queue.clear();
        }
        Ok(())
    }

    fn process_input(&mut self, _stream_id: u32, sample: MftSample) -> Result<(), HResult> {
        self.queue.push_back(sample);
        Ok(())
    }

    fn process_output(
        &mut self,
        _stream_id: u32,
        provided_sample: Option<&mut MftSample>,
    ) -> Result<ProcessOutputOutcome, HResult> {
        let Some(sample) = self.queue.pop_front() else {
            return Ok(ProcessOutputOutcome::NeedMoreInput);
        };
        if let Some(dst) = provided_sample {
            dst.sample_time = sample.sample_time;
            dst.sample_duration = sample.sample_duration;
            dst.attrs = sample.attrs.clone();
            if let (Some(src_buf), Some(dst_buf)) = (sample.buffers.first(), dst.buffers.first_mut()) {
                let len = src_buf.current_length;
                if dst_buf.data.len() < len {
                    dst_buf.data.resize(len, 0);
                    dst_buf.max_length = len;
                }
                dst_buf.data[..len].copy_from_slice(&src_buf.data[..len]);
                dst_buf.current_length = len;
            }
            return Ok(ProcessOutputOutcome::Sample(dst.clone()));
        }
        Ok(ProcessOutputOutcome::Sample(sample))
    }

    fn get_event(&mut self, _no_wait: bool) -> Result<MediaEventType, HResult> {
        self.events
            .pop_front()
            .ok_or(HResult::MF_E_NO_EVENTS_AVAILABLE)
    }

    fn shutdown(&mut self) -> Result<(), HResult> {
        self.is_shutdown = true;
        Ok(())
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_codec_and_chroma_mapping_tables() {
        let h264 = mf_type_from_codec(MF_MEDIA_TYPE_VIDEO, VLC_CODEC_H264).unwrap();
        assert_eq!(h264.major_type, MF_MEDIA_TYPE_VIDEO);
        assert_eq!(h264.subtype, MF_VIDEO_FORMAT_H264);
        assert_eq!(
            mf_format_to_codec(VIDEO_CODEC_TABLE, MF_VIDEO_FORMAT_H264),
            Some(VLC_CODEC_H264)
        );

        let aac = mf_type_from_codec(MF_MEDIA_TYPE_AUDIO, VLC_CODEC_MP4A).unwrap();
        assert_eq!(aac.subtype, MF_AUDIO_FORMAT_AAC);
        assert_eq!(mf_format_to_chroma(MF_VIDEO_FORMAT_NV12), Some(VLC_CODEC_NV12));
        assert_eq!(mf_format_to_chroma(MF_VIDEO_FORMAT_IYUV), Some(VLC_CODEC_YV12));

        let raw_f32 = mf_type_from_audio(VLC_CODEC_F32L).unwrap();
        assert_eq!(raw_f32.subtype, MF_AUDIO_FORMAT_FLOAT);
        assert_eq!(
            mf_type_from_chroma(VLC_CODEC_BGRA, Some(VLC_CODEC_NV12))
                .unwrap()
                .subtype,
            MF_VIDEO_FORMAT_NV12
        );
    }

    #[test]
    fn test_msftime_conversions_and_channel_maps() {
        let tick: VlcTick = vlc_tick_from_ms(250);
        let mft_time = msftime_from_vlc_tick(tick);
        assert_eq!(mft_time, 2_500_000);
        assert_eq!(vlc_tick_from_msftime(mft_time), tick);

        assert_eq!(PI_CHANNELS_MAPS[0], 0);
        assert_eq!(PI_CHANNELS_MAPS[2], AOUT_CHANS_2_0);
        assert_eq!(PI_CHANNELS_MAPS[6], AOUT_CHANS_5_1);
        assert_eq!(PI_CHANNELS_MAPS[8], AOUT_CHANS_7_1);
    }

    #[test]
    fn test_copy_packed_buffer_with_stride_padding() {
        let mut pic = Picture {
            format: VideoFormat {
                chroma: VLC_CODEC_GREY,
                width: 4,
                height: 2,
                visible_width: 4,
                visible_height: 2,
                ..Default::default()
            },
            planes: vec![Plane::new(2, 6, 2, 4)],
            date: 100,
            progressive: true,
            hw_context_surface_id: None,
        };
        let packed = [1, 2, 3, 4, 5, 6, 7, 8];
        copy_packed_buffer_to_picture(&mut pic, &packed).unwrap();
        assert_eq!(&pic.planes[0].pixels[0..4], &[1, 2, 3, 4]);
        assert_eq!(&pic.planes[0].pixels[6..10], &[5, 6, 7, 8]);
    }

    #[test]
    fn test_hxxx_helper_avcc_to_annex_b() {
        // Minimal AVCC extradata: version=1, profile=100, compat=0, level=40, lenSizeMinusOne=3 (4 bytes),
        // numSPS=1 (len=3: [0x67, 0x64, 0x00]), numPPS=1 (len=2: [0x68, 0xEE])
        let avcc_extra = vec![
            1, 100, 0, 40, 0xFF, 0xE1, 0x00, 0x03, 0x67, 0x64, 0x00, 0x01, 0x00, 0x02, 0x68, 0xEE,
        ];
        let mut hh = HxxxHelper::default();
        hh.set_extra(&avcc_extra);
        assert_eq!(hh.input_nal_length_size, 4);

        let xps = hh.get_extradata_block().unwrap();
        assert_eq!(
            xps.data,
            vec![0, 0, 0, 1, 0x67, 0x64, 0x00, 0, 0, 0, 1, 0x68, 0xEE]
        );

        let avcc_pkt = VlcFrame::new(vec![0, 0, 0, 3, 0x65, 0x88, 0x84]);
        let annexb_pkt = hh.process_frame(avcc_pkt);
        assert_eq!(annexb_pkt.data, vec![0, 0, 0, 1, 0x65, 0x88, 0x84]);
    }

    #[test]
    fn test_mft_sys_sync_audio_decode_lifecycle() {
        let mut in_mt = MftMediaType::new(MF_MEDIA_TYPE_AUDIO, MF_AUDIO_FORMAT_AAC);
        in_mt.attrs.set_u32(MF_MT_AUDIO_SAMPLES_PER_SECOND, 48_000);
        in_mt.attrs.set_u32(MF_MT_AUDIO_NUM_CHANNELS, 2);

        let mut out_mt = MftMediaType::new(MF_MEDIA_TYPE_AUDIO, MF_AUDIO_FORMAT_FLOAT);
        out_mt.attrs.set_u32(MF_MT_AUDIO_BITS_PER_SAMPLE, 32);
        out_mt.attrs.set_u32(MF_MT_AUDIO_NUM_CHANNELS, 2);
        out_mt.attrs.set_u32(MF_MT_AUDIO_SAMPLES_PER_SECOND, 48_000);

        let mock = MockPassthroughMft::new("MockAAC", vec![in_mt], vec![out_mt]);
        let mut sys = MftSys::new(MftRole::AudioDecoder);
        sys.mft = Some(Box::new(mock));

        let fmt_in = EsFormat {
            cat: EsCategory::Audio,
            codec: VLC_CODEC_MP4A,
            bitrate: 128_000,
            extra: vec![0x11, 0x90],
            audio: AudioFormat {
                format: VLC_CODEC_MP4A,
                rate: 48_000,
                channels: 2,
                bitspersample: 0,
                blockalign: 0,
                physical_channels: 0,
            },
            ..Default::default()
        };
        let mut fmt_out = EsFormat::default();
        let (_, reg_info) = resolve_decoder_input_type(&fmt_in).unwrap();

        sys.initialize_mft(&fmt_in, &mut fmt_out, &reg_info, None)
            .unwrap();
        assert!(sys.stream_started);
        assert_eq!(fmt_out.codec, VLC_CODEC_F32L);
        assert_eq!(fmt_out.audio.physical_channels, AOUT_CHANS_2_0);

        let mut pkt = VlcFrame::new(vec![0u8; 16]);
        pkt.pts = vlc_tick_from_ms(100);
        let (_, audio1) = sys.decode_sync(&fmt_in, &mut fmt_out, Some(pkt)).unwrap();
        assert!(audio1.is_empty());

        let (_, audio2) = sys.decode_sync(&fmt_in, &mut fmt_out, None).unwrap();
        assert_eq!(audio2.len(), 1);
        assert_eq!(audio2[0].pts, vlc_tick_from_ms(100));
        assert_eq!(audio2[0].nb_samples, 2);

        sys.flush();
        assert!(sys.stream_started);
        sys.destroy_mft();
        assert!(!sys.stream_started);
    }

    #[test]
    fn test_process_input_picture_and_encode_video_sync() {
        let in_mt = MftMediaType::new(MF_MEDIA_TYPE_VIDEO, MF_VIDEO_FORMAT_L8);
        let out_mt = MftMediaType::new(MF_MEDIA_TYPE_VIDEO, MF_VIDEO_FORMAT_H264);

        let mut mock = MockPassthroughMft::new("MockH264Enc", vec![in_mt], vec![out_mt]);
        mock.output_info.flags = MFT_OUTPUT_STREAM_PROVIDES_SAMPLES;

        let mut sys = MftSys::new(MftRole::VideoEncoder);
        sys.mft = Some(Box::new(mock));
        sys.initialize_encoder().unwrap();

        let mut plane = Plane::new(2, 6, 2, 4);
        plane.pixels[0..4].copy_from_slice(&[10, 20, 30, 40]);
        plane.pixels[6..10].copy_from_slice(&[50, 60, 70, 80]);

        let pic = Picture {
            format: VideoFormat {
                chroma: VLC_CODEC_GREY,
                width: 4,
                height: 2,
                visible_width: 4,
                visible_height: 2,
                frame_rate: 30,
                frame_rate_base: 1,
            },
            planes: vec![plane],
            date: vlc_tick_from_ms(40),
            progressive: true,
            hw_context_surface_id: None,
        };

        let first_out = sys.encode_video(Some(&pic)).unwrap();
        assert!(first_out.is_empty());
        assert!(!sys.is_first_picture);

        let drained = sys.encode_video(None).unwrap();
        assert_eq!(drained.len(), 1);
        assert_eq!(drained[0].pts, vlc_tick_from_ms(40));
        assert_eq!(drained[0].data, vec![10, 20, 30, 40, 50, 60, 70, 80]);
    }

    struct TestAsyncMft {
        inner: MockPassthroughMft,
        fail_nonblocking_event: Option<HResult>,
        fail_blocking_event: Option<HResult>,
    }

    impl TestAsyncMft {
        fn new(inner: MockPassthroughMft) -> Self {
            Self {
                inner,
                fail_nonblocking_event: None,
                fail_blocking_event: None,
            }
        }
    }

    impl MftTransform for TestAsyncMft {
        fn friendly_name(&self) -> &str {
            self.inner.friendly_name()
        }
        fn attributes(&self) -> Result<&MftAttributes, HResult> {
            self.inner.attributes()
        }
        fn attributes_mut(&mut self) -> Result<&mut MftAttributes, HResult> {
            self.inner.attributes_mut()
        }
        fn output_stream_attributes_mut(&mut self, stream_id: u32) -> Result<&mut MftAttributes, HResult> {
            self.inner.output_stream_attributes_mut(stream_id)
        }
        fn get_stream_count(&self) -> Result<(u32, u32), HResult> {
            self.inner.get_stream_count()
        }
        fn get_stream_ids(&self) -> Result<(u32, u32), HResult> {
            self.inner.get_stream_ids()
        }
        fn get_input_available_type(&self, stream_id: u32, index: usize) -> Result<MftMediaType, HResult> {
            self.inner.get_input_available_type(stream_id, index)
        }
        fn set_input_type(&mut self, stream_id: u32, media_type: MftMediaType) -> Result<(), HResult> {
            self.inner.set_input_type(stream_id, media_type)
        }
        fn get_output_available_type(&self, stream_id: u32, index: usize) -> Result<MftMediaType, HResult> {
            self.inner.get_output_available_type(stream_id, index)
        }
        fn set_output_type(&mut self, stream_id: u32, media_type: MftMediaType) -> Result<(), HResult> {
            self.inner.set_output_type(stream_id, media_type)
        }
        fn get_output_current_type(&self, stream_id: u32) -> Result<MftMediaType, HResult> {
            self.inner.get_output_current_type(stream_id)
        }
        fn get_input_stream_info(&self, stream_id: u32) -> Result<MftInputStreamInfo, HResult> {
            self.inner.get_input_stream_info(stream_id)
        }
        fn get_output_stream_info(&self, stream_id: u32) -> Result<MftOutputStreamInfo, HResult> {
            self.inner.get_output_stream_info(stream_id)
        }
        fn process_message(&mut self, msg: MftMessageType) -> Result<(), HResult> {
            if msg == MftMessageType::CommandDrain {
                self.inner.events.push_back(MediaEventType::TransformDrainComplete);
            }
            self.inner.process_message(msg)
        }
        fn process_input(&mut self, stream_id: u32, sample: MftSample) -> Result<(), HResult> {
            self.inner.process_input(stream_id, sample)?;
            self.inner.events.push_back(MediaEventType::TransformHaveOutput);
            self.inner.events.push_back(MediaEventType::TransformNeedInput);
            Ok(())
        }
        fn process_output(
            &mut self,
            stream_id: u32,
            provided_sample: Option<&mut MftSample>,
        ) -> Result<ProcessOutputOutcome, HResult> {
            self.inner.process_output(stream_id, provided_sample)
        }
        fn get_event(&mut self, no_wait: bool) -> Result<MediaEventType, HResult> {
            if no_wait {
                if let Some(err) = self.fail_nonblocking_event {
                    return Err(err);
                }
            } else if let Some(err) = self.fail_blocking_event {
                return Err(err);
            }
            self.inner.get_event(no_wait)
        }
        fn shutdown(&mut self) -> Result<(), HResult> {
            self.inner.shutdown()
        }
    }

    #[test]
    fn test_decode_async_and_encode_video_async_with_events() {
        // Async audio decode happy path
        let mut in_mt = MftMediaType::new(MF_MEDIA_TYPE_AUDIO, MF_AUDIO_FORMAT_AAC);
        in_mt.attrs.set_u32(MF_MT_AUDIO_SAMPLES_PER_SECOND, 48_000);
        in_mt.attrs.set_u32(MF_MT_AUDIO_NUM_CHANNELS, 2);

        let mut out_mt = MftMediaType::new(MF_MEDIA_TYPE_AUDIO, MF_AUDIO_FORMAT_FLOAT);
        out_mt.attrs.set_u32(MF_MT_AUDIO_BITS_PER_SAMPLE, 32);
        out_mt.attrs.set_u32(MF_MT_AUDIO_NUM_CHANNELS, 2);
        out_mt.attrs.set_u32(MF_MT_AUDIO_SAMPLES_PER_SECOND, 48_000);

        let mut mock = MockPassthroughMft::new("MockAsyncAAC", vec![in_mt.clone()], vec![out_mt.clone()]);
        mock.attrs.set_u32(MF_TRANSFORM_ASYNC, 1);
        mock.events.push_back(MediaEventType::TransformNeedInput);

        let mut sys = MftSys::new(MftRole::AudioDecoder);
        sys.mft = Some(Box::new(TestAsyncMft::new(mock)));

        let fmt_in = EsFormat {
            cat: EsCategory::Audio,
            codec: VLC_CODEC_MP4A,
            audio: AudioFormat {
                format: VLC_CODEC_MP4A,
                rate: 48_000,
                channels: 2,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut fmt_out = EsFormat::default();
        let (_, reg_info) = resolve_decoder_input_type(&fmt_in).unwrap();
        sys.initialize_mft(&fmt_in, &mut fmt_out, &reg_info, None)
            .unwrap();
        assert!(sys.is_async);

        let mut pkt1 = VlcFrame::new(vec![1u8; 16]);
        pkt1.pts = vlc_tick_from_ms(10);
        let (_, out1) = sys.decode_async(&fmt_in, &mut fmt_out, Some(pkt1)).unwrap();
        assert!(out1.is_empty());

        let mut pkt2 = VlcFrame::new(vec![2u8; 16]);
        pkt2.pts = vlc_tick_from_ms(20);
        let (_, out2) = sys.decode_async(&fmt_in, &mut fmt_out, Some(pkt2)).unwrap();
        assert_eq!(out2.len(), 1);
        assert_eq!(out2[0].pts, vlc_tick_from_ms(10));

        // Async decode error paths (non-blocking and blocking event dequeue)
        let mut err_mock1 = MockPassthroughMft::new("ErrAsync1", vec![in_mt.clone()], vec![out_mt.clone()]);
        err_mock1.attrs.set_u32(MF_TRANSFORM_ASYNC, 1);
        let mut err_async1 = TestAsyncMft::new(err_mock1);
        err_async1.fail_nonblocking_event = Some(HResult::E_ABORT);
        let mut err_sys1 = MftSys::new(MftRole::AudioDecoder);
        err_sys1.mft = Some(Box::new(err_async1));
        assert!(matches!(
            err_sys1.decode_async(&fmt_in, &mut fmt_out, Some(VlcFrame::new(vec![0u8; 8]))),
            Err(VlcError::Generic(_))
        ));

        let mut err_mock2 = MockPassthroughMft::new("ErrAsync2", vec![in_mt], vec![out_mt]);
        err_mock2.attrs.set_u32(MF_TRANSFORM_ASYNC, 1);
        let mut err_async2 = TestAsyncMft::new(err_mock2);
        err_async2.fail_blocking_event = Some(HResult::E_INVALIDARG);
        let mut err_sys2 = MftSys::new(MftRole::AudioDecoder);
        err_sys2.mft = Some(Box::new(err_async2));
        assert!(matches!(
            err_sys2.decode_async(&fmt_in, &mut fmt_out, Some(VlcFrame::new(vec![0u8; 8]))),
            Err(VlcError::InvalidArg(_))
        ));

        // Async video encode + drain happy path
        let v_in = MftMediaType::new(MF_MEDIA_TYPE_VIDEO, MF_VIDEO_FORMAT_L8);
        let v_out = MftMediaType::new(MF_MEDIA_TYPE_VIDEO, MF_VIDEO_FORMAT_H264);
        let mut enc_mock = MockPassthroughMft::new("MockAsyncH264Enc", vec![v_in.clone()], vec![v_out.clone()]);
        enc_mock.attrs.set_u32(MF_TRANSFORM_ASYNC, 1);
        enc_mock.output_info.flags = MFT_OUTPUT_STREAM_PROVIDES_SAMPLES;
        enc_mock.events.push_back(MediaEventType::TransformNeedInput);

        let mut enc_sys = MftSys::new(MftRole::VideoEncoder);
        enc_sys.mft = Some(Box::new(TestAsyncMft::new(enc_mock)));
        enc_sys.initialize_encoder().unwrap();
        assert!(enc_sys.is_async);

        let mut plane = Plane::new(2, 4, 2, 4);
        plane.pixels.copy_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        let pic = Picture {
            format: VideoFormat {
                chroma: VLC_CODEC_GREY,
                width: 4,
                height: 2,
                visible_width: 4,
                visible_height: 2,
                frame_rate: 25,
                frame_rate_base: 1,
            },
            planes: vec![plane],
            date: vlc_tick_from_ms(80),
            progressive: true,
            hw_context_surface_id: None,
        };

        let enc_out1 = enc_sys.encode_video_async(Some(&pic)).unwrap();
        assert!(enc_out1.is_empty());
        let enc_out2 = enc_sys.encode_video_async(None).unwrap();
        assert_eq!(enc_out2.len(), 1);
        assert_eq!(enc_out2[0].pts, vlc_tick_from_ms(80));
        assert_eq!(enc_out2[0].data, vec![1, 2, 3, 4, 5, 6, 7, 8]);

        // Async video encode error path
        let mut enc_err_mock = MockPassthroughMft::new("ErrAsyncEnc", vec![v_in], vec![v_out]);
        enc_err_mock.attrs.set_u32(MF_TRANSFORM_ASYNC, 1);
        let mut enc_err_async = TestAsyncMft::new(enc_err_mock);
        enc_err_async.fail_nonblocking_event = Some(HResult::E_OUTOFMEMORY);
        let mut enc_err_sys = MftSys::new(MftRole::VideoEncoder);
        enc_err_sys.mft = Some(Box::new(enc_err_async));
        assert_eq!(enc_err_sys.encode_video_async(Some(&pic)), Err(VlcError::NoMem));
    }
}
