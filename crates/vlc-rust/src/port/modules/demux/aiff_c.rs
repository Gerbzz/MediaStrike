//! Pure-Rust port of `videolan/vlc` `modules/demux/aiff.c` (AIFF demuxer).
//!
//! Upstream provenance:
//! - Source: `modules/demux/aiff.c` (plus channel layout definitions from
//!   `modules/demux/mp4/coreaudio.h` and audio channel utilities from
//!   `include/vlc_es.h` / `src/audio_output/common.c`).
//! - Copyright (C) 2004-2007 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later / GPL-2.0-or-later, per upstream VLC headers).

use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

/// Module descriptor metadata mirroring `vlc_module_begin()` in `aiff.c`.
pub const MODULE_NAME: &str = "aiff";
pub const MODULE_DESCRIPTION: &str = "AIFF demuxer";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_SCORE: i32 = 10;
pub const MODULE_EXTENSIONS: &[&str] = &["aiff"];

/// Default big-endian signed PCM FourCC (`'t','w','o','s'`).
pub const VLC_CODEC_TWOS: VlcFourcc = VlcFourcc::from_bytes(*b"twos");
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_U16L: VlcFourcc = VlcFourcc::from_bytes(*b"u16l");
pub const VLC_CODEC_U16B: VlcFourcc = VlcFourcc::from_bytes(*b"u16b");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_U24L: VlcFourcc = VlcFourcc::from_bytes(*b"u24l");
pub const VLC_CODEC_U24B: VlcFourcc = VlcFourcc::from_bytes(*b"u24b");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_U32L: VlcFourcc = VlcFourcc::from_bytes(*b"u32l");
pub const VLC_CODEC_U32B: VlcFourcc = VlcFourcc::from_bytes(*b"u32b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");

/// Maximum number of mapped audio channels (`AOUT_CHAN_MAX` in `vlc_es.h`).
pub const AOUT_CHAN_MAX: usize = 15;
/// Maximum number of channels allowed in AIFF `COMM` chunk (`channels > 32` rejected).
pub const AIFF_MAX_CHANNELS: u16 = 32;

/// VLC audio channel bitmask constants (`vlc_es.h`).
pub const AOUT_CHAN_CENTER: u32 = 1 << 0;
pub const AOUT_CHAN_LEFT: u32 = 1 << 1;
pub const AOUT_CHAN_RIGHT: u32 = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u32 = 1 << 3;
pub const AOUT_CHAN_REARCENTER: u32 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u32 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u32 = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u32 = 1 << 7;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 1 << 8;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 1 << 9;
pub const AOUT_CHAN_LFE: u32 = 1 << 12;

pub const AOUT_CHANS_MONO: u32 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: u32 = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: u32 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_FRONT_CENTER: u32 =
    AOUT_CHAN_FRONT_LEFT_CENTER | AOUT_CHAN_FRONT_RIGHT_CENTER;

pub const AOUT_CHANS_1_0_1: u32 = AOUT_CHAN_CENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_2_1: u32 = AOUT_CHANS_FRONT | AOUT_CHAN_LFE;
pub const AOUT_CHANS_3_0: u32 = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_3_1: u32 = AOUT_CHANS_3_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_4_0: u32 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_4_1: u32 = AOUT_CHANS_4_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_5_0: u32 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: u32 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_0: u32 = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_7_0: u32 = AOUT_CHANS_6_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_7_1: u32 = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_8_0: u32 = AOUT_CHANS_7_0 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_8_1: u32 = AOUT_CHANS_7_1 | AOUT_CHAN_REARCENTER;

pub const AOUT_CHANS_4_0_MIDDLE: u32 = AOUT_CHANS_FRONT | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_5_0_MIDDLE: u32 = AOUT_CHANS_4_0_MIDDLE | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1_MIDDLE: u32 = AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_1_MIDDLE: u32 =
    AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_REARCENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_3_1_BACK: u32 = AOUT_CHANS_2_1 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_4_0_BACK: u32 = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_4_1_BACK: u32 = AOUT_CHANS_3_1 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_6_0_BACK: u32 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_6_1_BACK: u32 = AOUT_CHANS_5_1 | AOUT_CHAN_REARCENTER;

/// Default VLC WG4 channel order (`pi_vlc_chan_order_wg4`).
pub const VLC_CHAN_ORDER_WG4: &[u32] = &[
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
    0,
];

/// CoreAudio bitmap flags (`modules/demux/mp4/coreaudio.h`).
pub const COREAUDIO_BITMAP_LEFT: u32 = 1 << 0;
pub const COREAUDIO_BITMAP_RIGHT: u32 = 1 << 1;
pub const COREAUDIO_BITMAP_CENTER: u32 = 1 << 2;
pub const COREAUDIO_BITMAP_LFESCREEN: u32 = 1 << 3;
pub const COREAUDIO_BITMAP_LEFTSURROUND: u32 = 1 << 4;
pub const COREAUDIO_BITMAP_RIGHTSURROUND: u32 = 1 << 5;
pub const COREAUDIO_BITMAP_LEFTCENTER: u32 = 1 << 6;
pub const COREAUDIO_BITMAP_RIGHTCENTER: u32 = 1 << 7;
pub const COREAUDIO_BITMAP_CENTERSURROUND: u32 = 1 << 8;
pub const COREAUDIO_BITMAP_LEFTSURROUNDDIRECT: u32 = 1 << 9;
pub const COREAUDIO_BITMAP_RIGHTSURROUNDDIRECT: u32 = 1 << 10;

/// CoreAudio layout tags (`enum CoreAudio_Layout` in `coreaudio.h`).
pub const COREAUDIO_LAYOUT_DESC: u32 = 0;
pub const COREAUDIO_LAYOUT_BITMAP: u32 = 1 << 16;
pub const COREAUDIO_LAYOUT_MONO: u32 = (100 << 16) | 1;
pub const COREAUDIO_LAYOUT_STEREO: u32 = (101 << 16) | 2;
pub const COREAUDIO_LAYOUT_STEREO_HEADPHONES: u32 = (102 << 16) | 2;
pub const COREAUDIO_LAYOUT_BINAURAL: u32 = (106 << 16) | 2;
pub const COREAUDIO_LAYOUT_QUADRAPHONIC: u32 = (108 << 16) | 4;
pub const COREAUDIO_LAYOUT_PENTAGONAL: u32 = (109 << 16) | 5;
pub const COREAUDIO_LAYOUT_MPEG_3_0_A: u32 = (113 << 16) | 3;
pub const COREAUDIO_LAYOUT_MPEG_3_0_B: u32 = (114 << 16) | 3;
pub const COREAUDIO_LAYOUT_MPEG_4_0_A: u32 = (115 << 16) | 4;
pub const COREAUDIO_LAYOUT_MPEG_4_0_B: u32 = (116 << 16) | 4;
pub const COREAUDIO_LAYOUT_MPEG_5_0_A: u32 = (117 << 16) | 5;
pub const COREAUDIO_LAYOUT_MPEG_5_0_B: u32 = (118 << 16) | 5;
pub const COREAUDIO_LAYOUT_MPEG_5_0_C: u32 = (119 << 16) | 5;
pub const COREAUDIO_LAYOUT_MPEG_5_0_D: u32 = (120 << 16) | 5;
pub const COREAUDIO_LAYOUT_MPEG_5_1_A: u32 = (121 << 16) | 6;
pub const COREAUDIO_LAYOUT_MPEG_5_1_B: u32 = (122 << 16) | 6;
pub const COREAUDIO_LAYOUT_MPEG_5_1_C: u32 = (123 << 16) | 6;
pub const COREAUDIO_LAYOUT_MPEG_5_1_D: u32 = (124 << 16) | 6;
pub const COREAUDIO_LAYOUT_MPEG_6_1_A: u32 = (125 << 16) | 7;
pub const COREAUDIO_LAYOUT_MPEG_7_1_A: u32 = (126 << 16) | 8;
pub const COREAUDIO_LAYOUT_MPEG_7_1_B: u32 = (127 << 16) | 8;
pub const COREAUDIO_LAYOUT_MPEG_7_1_C: u32 = (128 << 16) | 8;
pub const COREAUDIO_LAYOUT_EMAGIC_DEFAULT_7_1: u32 = (129 << 16) | 8;
pub const COREAUDIO_LAYOUT_ITU_2_1: u32 = (131 << 16) | 3;
pub const COREAUDIO_LAYOUT_ITU_2_2: u32 = (132 << 16) | 4;
pub const COREAUDIO_LAYOUT_DVD_4: u32 = (133 << 16) | 3;
pub const COREAUDIO_LAYOUT_DVD_5: u32 = (134 << 16) | 4;
pub const COREAUDIO_LAYOUT_DVD_6: u32 = (135 << 16) | 5;
pub const COREAUDIO_LAYOUT_DVD_10: u32 = (136 << 16) | 4;
pub const COREAUDIO_LAYOUT_DVD_11: u32 = (137 << 16) | 5;
pub const COREAUDIO_LAYOUT_DVD_18: u32 = (138 << 16) | 5;
pub const COREAUDIO_LAYOUT_AUDIOUNIT_6_0: u32 = (139 << 16) | 6;
pub const COREAUDIO_LAYOUT_AUDIOUNIT_7_0_FRONT: u32 = (148 << 16) | 7;
pub const COREAUDIO_LAYOUT_AAC_6_0: u32 = (141 << 16) | 6;
pub const COREAUDIO_LAYOUT_AAC_6_1: u32 = (142 << 16) | 7;
pub const COREAUDIO_LAYOUT_AAC_7_0: u32 = (143 << 16) | 7;
pub const COREAUDIO_LAYOUT_AAC_7_1_B: u32 = (183 << 16) | 8;
pub const COREAUDIO_LAYOUT_AAC_OCTAGONAL: u32 = (144 << 16) | 8;
pub const COREAUDIO_LAYOUT_AC3_1_0_1: u32 = (149 << 16) | 2;
pub const COREAUDIO_LAYOUT_AC3_3_0: u32 = (150 << 16) | 3;
pub const COREAUDIO_LAYOUT_AC3_3_1: u32 = (151 << 16) | 4;
pub const COREAUDIO_LAYOUT_AC3_3_0_1: u32 = (152 << 16) | 4;
pub const COREAUDIO_LAYOUT_AC3_2_1_1: u32 = (153 << 16) | 4;
pub const COREAUDIO_LAYOUT_AC3_3_1_1: u32 = (154 << 16) | 5;
pub const COREAUDIO_LAYOUT_EAC_6_0_A: u32 = (155 << 16) | 6;
pub const COREAUDIO_LAYOUT_EAC_7_0_A: u32 = (156 << 16) | 7;
pub const COREAUDIO_LAYOUT_EAC3_6_1_A: u32 = (157 << 16) | 7;
pub const COREAUDIO_LAYOUT_EAC3_7_1_B: u32 = (161 << 16) | 8;
pub const COREAUDIO_LAYOUT_DTS_3_1: u32 = (168 << 16) | 4;
pub const COREAUDIO_LAYOUT_DTS_4_1: u32 = (169 << 16) | 5;
pub const COREAUDIO_LAYOUT_DTS_6_0_A: u32 = (170 << 16) | 6;
pub const COREAUDIO_LAYOUT_DTS_6_0_C: u32 = (172 << 16) | 6;
pub const COREAUDIO_LAYOUT_DTS_6_1_A: u32 = (173 << 16) | 7;
pub const COREAUDIO_LAYOUT_DTS_6_1_C: u32 = (175 << 16) | 7;
pub const COREAUDIO_LAYOUT_DTS_7_0: u32 = (176 << 16) | 7;
pub const COREAUDIO_LAYOUT_DTS_7_1: u32 = (177 << 16) | 8;
pub const COREAUDIO_LAYOUT_DTS_8_0_B: u32 = (179 << 16) | 8;
pub const COREAUDIO_LAYOUT_WAVE_4_0_B: u32 = (185 << 16) | 4;
pub const COREAUDIO_LAYOUT_WAVE_5_0_B: u32 = (186 << 16) | 5;
pub const COREAUDIO_LAYOUT_WAVE_5_1_B: u32 = (187 << 16) | 6;
pub const COREAUDIO_LAYOUT_WAVE_7_1: u32 = (189 << 16) | 8;
pub const COREAUDIO_LAYOUT_ATMOS_5_1_2: u32 = (194 << 16) | 8;

const CHAN_ORDER_COREAUDIO: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    0,
];

const CHAN_ORDER_C: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_LFE,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    0,
];

const CHAN_ORDER_B: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARCENTER,
    0,
];

const CHAN_ORDER_AAC: &[u32] = &[
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_LFE,
    0,
];

const CHAN_ORDER_EAC: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_LFE,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_REARRIGHT,
    0,
];

const CHAN_ORDER_DTS: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_LFE,
    0,
];

const CHAN_ORDER_DTS_C: &[u32] = &[
    AOUT_CHAN_CENTER,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_LFE,
    0,
];

const CHAN_ORDER_ATMOS: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    0,
];

const COREAUDIO_BITMAP_MAPPING: &[(u32, u32)] = &[
    (COREAUDIO_BITMAP_LEFT, AOUT_CHAN_LEFT),
    (COREAUDIO_BITMAP_RIGHT, AOUT_CHAN_RIGHT),
    (COREAUDIO_BITMAP_CENTER, AOUT_CHAN_CENTER),
    (COREAUDIO_BITMAP_LFESCREEN, AOUT_CHAN_LFE),
    (COREAUDIO_BITMAP_LEFTSURROUND, AOUT_CHAN_REARLEFT),
    (COREAUDIO_BITMAP_RIGHTSURROUND, AOUT_CHAN_REARRIGHT),
    (COREAUDIO_BITMAP_LEFTCENTER, AOUT_CHAN_LEFT),
    (COREAUDIO_BITMAP_RIGHTCENTER, AOUT_CHAN_RIGHT),
    (COREAUDIO_BITMAP_CENTERSURROUND, AOUT_CHAN_REARCENTER),
    (COREAUDIO_BITMAP_LEFTSURROUNDDIRECT, AOUT_CHAN_MIDDLELEFT),
    (COREAUDIO_BITMAP_RIGHTSURROUNDDIRECT, AOUT_CHAN_MIDDLERIGHT),
];

const COREAUDIO_LAYOUT_MAPPING: &[(u32, Option<&'static [u32]>, u32)] = &[
    (COREAUDIO_LAYOUT_MONO, None, AOUT_CHANS_MONO),
    (COREAUDIO_LAYOUT_STEREO, None, AOUT_CHANS_STEREO),
    (COREAUDIO_LAYOUT_STEREO_HEADPHONES, None, AOUT_CHANS_STEREO),
    (COREAUDIO_LAYOUT_BINAURAL, None, AOUT_CHANS_STEREO),
    (COREAUDIO_LAYOUT_QUADRAPHONIC, None, AOUT_CHANS_4_0_MIDDLE),
    (COREAUDIO_LAYOUT_PENTAGONAL, Some(CHAN_ORDER_B), AOUT_CHANS_5_0),
    (COREAUDIO_LAYOUT_MPEG_3_0_A, Some(CHAN_ORDER_COREAUDIO), AOUT_CHANS_3_0),
    (COREAUDIO_LAYOUT_MPEG_3_0_B, None, AOUT_CHANS_3_0),
    (COREAUDIO_LAYOUT_MPEG_4_0_A, Some(CHAN_ORDER_COREAUDIO), AOUT_CHANS_4_0_BACK),
    (COREAUDIO_LAYOUT_MPEG_4_0_B, None, AOUT_CHANS_4_0_BACK),
    (COREAUDIO_LAYOUT_MPEG_5_0_A, Some(CHAN_ORDER_COREAUDIO), AOUT_CHANS_5_0),
    (COREAUDIO_LAYOUT_MPEG_5_0_B, Some(CHAN_ORDER_B), AOUT_CHANS_5_0),
    (COREAUDIO_LAYOUT_MPEG_5_0_C, Some(CHAN_ORDER_C), AOUT_CHANS_5_0),
    (COREAUDIO_LAYOUT_MPEG_5_0_D, None, AOUT_CHANS_5_0),
    (COREAUDIO_LAYOUT_MPEG_5_1_A, Some(CHAN_ORDER_COREAUDIO), AOUT_CHANS_5_1),
    (COREAUDIO_LAYOUT_MPEG_5_1_B, Some(CHAN_ORDER_B), AOUT_CHANS_5_1),
    (COREAUDIO_LAYOUT_MPEG_5_1_C, Some(CHAN_ORDER_C), AOUT_CHANS_5_1),
    (COREAUDIO_LAYOUT_MPEG_5_1_D, None, AOUT_CHANS_5_1),
    (COREAUDIO_LAYOUT_MPEG_6_1_A, Some(CHAN_ORDER_COREAUDIO), AOUT_CHANS_6_1_BACK),
    (COREAUDIO_LAYOUT_MPEG_7_1_A, Some(CHAN_ORDER_COREAUDIO), AOUT_CHANS_7_1),
    (COREAUDIO_LAYOUT_MPEG_7_1_B, Some(CHAN_ORDER_AAC), AOUT_CHANS_7_1),
    (COREAUDIO_LAYOUT_MPEG_7_1_C, Some(CHAN_ORDER_COREAUDIO), AOUT_CHANS_7_1),
    (COREAUDIO_LAYOUT_EMAGIC_DEFAULT_7_1, Some(CHAN_ORDER_B), AOUT_CHANS_7_1),
    (COREAUDIO_LAYOUT_ITU_2_1, Some(CHAN_ORDER_COREAUDIO), AOUT_CHANS_3_0),
    (COREAUDIO_LAYOUT_ITU_2_2, Some(CHAN_ORDER_COREAUDIO), AOUT_CHANS_4_0),
    (COREAUDIO_LAYOUT_DVD_4, Some(CHAN_ORDER_COREAUDIO), AOUT_CHANS_2_1),
    (COREAUDIO_LAYOUT_DVD_5, Some(CHAN_ORDER_COREAUDIO), AOUT_CHANS_3_1_BACK),
    (COREAUDIO_LAYOUT_DVD_6, Some(CHAN_ORDER_COREAUDIO), AOUT_CHANS_4_1),
    (COREAUDIO_LAYOUT_DVD_10, Some(CHAN_ORDER_COREAUDIO), AOUT_CHANS_3_1),
    (COREAUDIO_LAYOUT_DVD_11, Some(CHAN_ORDER_COREAUDIO), AOUT_CHANS_4_1_BACK),
    (COREAUDIO_LAYOUT_DVD_18, Some(CHAN_ORDER_B), AOUT_CHANS_5_1),
    (COREAUDIO_LAYOUT_AUDIOUNIT_6_0, Some(CHAN_ORDER_B), AOUT_CHANS_6_0_BACK),
    (COREAUDIO_LAYOUT_AUDIOUNIT_7_0_FRONT, Some(CHAN_ORDER_B), AOUT_CHANS_7_0),
    (COREAUDIO_LAYOUT_AAC_6_0, Some(CHAN_ORDER_AAC), AOUT_CHANS_6_0_BACK),
    (COREAUDIO_LAYOUT_AAC_6_1, Some(CHAN_ORDER_AAC), AOUT_CHANS_6_1_BACK),
    (COREAUDIO_LAYOUT_AAC_7_0, Some(CHAN_ORDER_AAC), AOUT_CHANS_7_0),
    (COREAUDIO_LAYOUT_AAC_7_1_B, Some(CHAN_ORDER_AAC), AOUT_CHANS_7_1),
    (COREAUDIO_LAYOUT_AAC_OCTAGONAL, Some(CHAN_ORDER_AAC), AOUT_CHANS_8_0),
    (COREAUDIO_LAYOUT_AC3_1_0_1, Some(CHAN_ORDER_C), AOUT_CHANS_1_0_1),
    (COREAUDIO_LAYOUT_AC3_3_0, Some(CHAN_ORDER_C), AOUT_CHANS_3_0),
    (COREAUDIO_LAYOUT_AC3_3_1, Some(CHAN_ORDER_C), AOUT_CHANS_4_0_BACK),
    (COREAUDIO_LAYOUT_AC3_3_0_1, Some(CHAN_ORDER_C), AOUT_CHANS_3_1),
    (COREAUDIO_LAYOUT_AC3_2_1_1, Some(CHAN_ORDER_C), AOUT_CHANS_3_1_BACK),
    (COREAUDIO_LAYOUT_AC3_3_1_1, Some(CHAN_ORDER_C), AOUT_CHANS_4_1_BACK),
    (COREAUDIO_LAYOUT_EAC_6_0_A, Some(CHAN_ORDER_C), AOUT_CHANS_6_0_BACK),
    (COREAUDIO_LAYOUT_EAC_7_0_A, Some(CHAN_ORDER_C), AOUT_CHANS_7_0),
    (COREAUDIO_LAYOUT_EAC3_6_1_A, Some(CHAN_ORDER_EAC), AOUT_CHANS_6_1_BACK),
    (COREAUDIO_LAYOUT_EAC3_7_1_B, Some(CHAN_ORDER_EAC), AOUT_CHANS_7_1),
    (COREAUDIO_LAYOUT_DTS_3_1, None, AOUT_CHANS_3_1),
    (COREAUDIO_LAYOUT_DTS_4_1, None, AOUT_CHANS_4_1_BACK),
    (COREAUDIO_LAYOUT_DTS_6_0_A, None, AOUT_CHANS_6_0),
    (COREAUDIO_LAYOUT_DTS_6_0_C, Some(CHAN_ORDER_DTS_C), AOUT_CHANS_6_0),
    (COREAUDIO_LAYOUT_DTS_6_1_A, None, AOUT_CHANS_6_1_MIDDLE),
    (COREAUDIO_LAYOUT_DTS_6_1_C, Some(CHAN_ORDER_DTS_C), AOUT_CHANS_6_1_MIDDLE),
    (COREAUDIO_LAYOUT_DTS_7_0, Some(CHAN_ORDER_DTS), AOUT_CHANS_7_0),
    (COREAUDIO_LAYOUT_DTS_7_1, Some(CHAN_ORDER_DTS), AOUT_CHANS_7_1),
    (COREAUDIO_LAYOUT_DTS_8_0_B, Some(CHAN_ORDER_DTS), AOUT_CHANS_8_0),
    (COREAUDIO_LAYOUT_WAVE_4_0_B, Some(CHAN_ORDER_B), AOUT_CHANS_4_0_MIDDLE),
    (COREAUDIO_LAYOUT_WAVE_5_0_B, Some(CHAN_ORDER_B), AOUT_CHANS_5_0_MIDDLE),
    (COREAUDIO_LAYOUT_WAVE_5_1_B, Some(CHAN_ORDER_B), AOUT_CHANS_5_1_MIDDLE),
    (COREAUDIO_LAYOUT_WAVE_7_1, Some(CHAN_ORDER_COREAUDIO), AOUT_CHANS_7_1),
    (COREAUDIO_LAYOUT_ATMOS_5_1_2, Some(CHAN_ORDER_ATMOS), AOUT_CHANS_7_1),
];

/// Parsed header of a `CHAN` CoreAudio layout chunk (`struct CoreAudio_layout_s`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CoreAudioLayout {
    pub channels_layout_tag: u32,
    pub channels_bitmap: u32,
    pub channels_description_count: u32,
}

/// Converts a `CoreAudioLayout` to VLC physical channel bitmap, channel count,
/// and input channel ordering (`CoreAudio_Layout_to_vlc`).
pub fn coreaudio_layout_to_vlc(
    layout: &CoreAudioLayout,
    physical_channels: &mut u32,
    channels: &mut u8,
) -> VlcResult<Option<&'static [u32]>> {
    if layout.channels_layout_tag == COREAUDIO_LAYOUT_BITMAP {
        let mut mapping = 0u32;
        let mut count = 0u8;
        for &(bitmap_bit, vlc_bit) in COREAUDIO_BITMAP_MAPPING {
            if (bitmap_bit & layout.channels_bitmap) != 0 {
                if (vlc_bit & mapping) != 0 || usize::from(count) >= AOUT_CHAN_MAX {
                    *physical_channels = 0;
                    *channels = 0;
                    return Err(VlcError::Generic(
                        "invalid CoreAudio bitmap channel mapping".into(),
                    ));
                }
                mapping |= vlc_bit;
                if vlc_bit != 0 {
                    count = count.saturating_add(1);
                }
            }
        }
        *physical_channels = mapping;
        *channels = count;
        return Ok(Some(CHAN_ORDER_COREAUDIO));
    }

    for &(tag, chans_order, vlc_bitmap) in COREAUDIO_LAYOUT_MAPPING {
        if tag == layout.channels_layout_tag {
            *physical_channels = vlc_bitmap;
            *channels = (layout.channels_layout_tag & 0xFF) as u8;
            return Ok(chans_order);
        }
    }

    Ok(None)
}

/// Checks if channel reordering is needed and builds the mapping table
/// (`aout_CheckChannelReorder` from `src/audio_output/common.c`).
///
/// Returns `0` when no reordering is required, or the channel count when
/// `table[0..channels]` contains a non-identity permutation.
pub fn aout_check_channel_reorder(
    chans_in: Option<&[u32]>,
    chans_out: Option<&[u32]>,
    mask_in_out: u32,
    table: &mut [u8; AOUT_CHAN_MAX],
) -> u8 {
    let chans_in = chans_in.unwrap_or(VLC_CHAN_ORDER_WG4);
    let chans_out = chans_out.unwrap_or(VLC_CHAN_ORDER_WG4);
    let mut channels = 0usize;
    let mut seen_mask = 0u32;

    for &chan in chans_in {
        if chan == 0 {
            break;
        }
        if (mask_in_out & chan) == 0 || (seen_mask & chan) != 0 {
            continue;
        }
        seen_mask |= chan;

        let mut index_out = 0u8;
        let mut found = false;
        for &out_chan in chans_out {
            if out_chan == 0 {
                break;
            }
            if chan == out_chan {
                found = true;
                break;
            }
            if (mask_in_out & out_chan) != 0 {
                index_out = index_out.saturating_add(1);
            }
        }
        if !found || channels >= AOUT_CHAN_MAX {
            return 0;
        }

        table[channels] = index_out;
        channels += 1;
    }

    for (i, &mapped) in table.iter().take(channels).enumerate() {
        if usize::from(mapped) != i {
            return channels as u8;
        }
    }
    0
}

/// Maps `(codec, bits_per_sample)` to a concrete PCM audio FourCC
/// (`vlc_fourcc_GetCodecAudio`).
pub fn vlc_fourcc_get_codec_audio(codec: VlcFourcc, bits_per_sample: u32) -> VlcFourcc {
    if codec == VLC_CODEC_TWOS {
        match bits_per_sample {
            8 => VLC_CODEC_S8,
            16 => VLC_CODEC_S16B,
            24 => VLC_CODEC_S24B,
            32 => VLC_CODEC_S32B,
            _ => VlcFourcc(0),
        }
    } else if aout_bits_per_sample(codec) != 0 {
        codec
    } else {
        VlcFourcc(0)
    }
}

/// Returns bits per sample for linear PCM codecs (`aout_BitsPerSample`).
pub fn aout_bits_per_sample(format: VlcFourcc) -> u32 {
    if format == VLC_CODEC_U8 || format == VLC_CODEC_S8 {
        8
    } else if format == VLC_CODEC_U16L
        || format == VLC_CODEC_S16L
        || format == VLC_CODEC_U16B
        || format == VLC_CODEC_S16B
    {
        16
    } else if format == VLC_CODEC_U24L
        || format == VLC_CODEC_S24L
        || format == VLC_CODEC_U24B
        || format == VLC_CODEC_S24B
    {
        24
    } else if format == VLC_CODEC_U32L
        || format == VLC_CODEC_U32B
        || format == VLC_CODEC_S32L
        || format == VLC_CODEC_S32B
        || format == VLC_CODEC_F32L
        || format == VLC_CODEC_F32B
    {
        32
    } else if format == VLC_CODEC_F64L || format == VLC_CODEC_F64B {
        64
    } else {
        0
    }
}

/// Reorders interleaved audio channels in-place (`aout_ChannelReorder`).
pub fn aout_channel_reorder(
    buf: &mut [u8],
    channels: u8,
    chans_table: &[u8; AOUT_CHAN_MAX],
    fourcc: VlcFourcc,
) {
    if buf.is_empty() || channels == 0 {
        return;
    }

    let sample_size = (aout_bits_per_sample(fourcc) / 8) as usize;
    let ch_count = usize::from(channels);
    if sample_size == 0 || sample_size > 8 || ch_count > AOUT_CHAN_MAX {
        return;
    }

    for &idx in chans_table.iter().take(ch_count) {
        if usize::from(idx) >= ch_count {
            return;
        }
    }

    let frame_bytes = sample_size * ch_count;
    let frames = buf.len() / frame_bytes;
    let mut tmp = [0u8; AOUT_CHAN_MAX * 8];

    for frame in 0..frames {
        let base = frame * frame_bytes;
        let slice = &mut buf[base..base + frame_bytes];
        for (j, &dst_ch) in chans_table.iter().take(ch_count).enumerate() {
            let src_off = sample_size * j;
            let dst_off = sample_size * usize::from(dst_ch);
            tmp[dst_off..dst_off + sample_size]
                .copy_from_slice(&slice[src_off..src_off + sample_size]);
        }
        slice.copy_from_slice(&tmp[..frame_bytes]);
    }
}

/// Reads an 80-bit big-endian IEEE 754 extended float sample rate as an integer
/// (`GetF80BE` in `aiff.c`).
pub fn get_f80_be(p: &[u8; 10]) -> u32 {
    let mut mantissa = u32::from_be_bytes([p[2], p[3], p[4], p[5]]);
    let mut exp = 30i32 - i32::from(p[1]);
    let mut last = 0u32;

    while exp > 0 {
        exp -= 1;
        last = mantissa;
        mantissa >>= 1;
    }
    if (last & 0x01) != 0 {
        mantissa = mantissa.wrapping_add(1);
    }
    mantissa
}

/// Converts sample count and sample rate to VLC ticks (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as i128 * samples as i128) / (samp_rate as i128)) as VlcTick
}

/// Audio stream parameters (`audio_format_t` subset used by `aiff.c`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioFormat {
    pub rate: u32,
    pub physical_channels: u32,
    pub bits_per_sample: u32,
    pub channels: u8,
}

/// Elementary stream format (`es_format_t` subset used by `aiff.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub id: i32,
    pub codec: VlcFourcc,
    pub audio: AudioFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Audio,
            id: 0,
            codec: VLC_CODEC_TWOS,
            audio: AudioFormat::default(),
        }
    }
}

/// Return status of a `Demux` step (`VLC_DEMUXER_SUCCESS` / `VLC_DEMUXER_EOF`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eof,
}

/// Control queries handled by `Control()` in `aiff.c`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxQuery {
    CanSeek,
    GetPosition,
    SetPosition(f64),
    GetTime,
    GetLength,
    GetMeta,
    SetTime(VlcTick),
    GetFps,
    CanPause,
    SetPauseState(bool),
    CanControlPace,
    GetPtsDelay,
}

/// Response values returned from `AiffDemuxer::control()`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlValue {
    Bool(bool),
    Position(f64),
    Time(VlcTick),
    Length(VlcTick),
    Meta(VlcMeta),
    Ack,
}

/// Standard VLC metadata keys used by `ReadTextChunk` (`vlc_meta_Title`, etc.).
pub const META_TITLE: &str = "title";
pub const META_ARTIST: &str = "artist";
pub const META_COPYRIGHT: &str = "copyright";
pub const META_DESCRIPTION: &str = "description";

const TEXT_CHUNK_MAP: &[([u8; 4], &str)] = &[
    (*b"NAME", META_TITLE),
    (*b"AUTH", META_ARTIST),
    (*b"(c) ", META_COPYRIGHT),
    (*b"ANNO", META_DESCRIPTION),
];

/// Stream abstraction mirroring `vlc_stream_*` operations used in `aiff.c`.
pub trait DemuxStream {
    fn can_seek(&self) -> bool;
    fn tell(&mut self) -> VlcResult<u64>;
    fn size(&mut self) -> VlcResult<u64>;
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>>;
    fn skip(&mut self, len: u64) -> VlcResult<u64>;
    fn read_block(&mut self, len: usize) -> VlcResult<Option<VlcFrame>>;
}

/// `Read + Seek` adapter implementing `DemuxStream`.
#[derive(Debug)]
pub struct IoStream<R> {
    inner: R,
    seekable: bool,
}

impl<R: Read + Seek> IoStream<R> {
    pub fn new(inner: R, seekable: bool) -> Self {
        Self { inner, seekable }
    }

    pub fn into_inner(self) -> R {
        self.inner
    }
}

impl<R: Read + Seek> DemuxStream for IoStream<R> {
    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn tell(&mut self) -> VlcResult<u64> {
        self.inner
            .stream_position()
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn size(&mut self) -> VlcResult<u64> {
        let cur = self.tell()?;
        let end = self
            .inner
            .seek(SeekFrom::End(0))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        self.inner
            .seek(SeekFrom::Start(cur))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(end)
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Generic("stream is not seekable".into()));
        }
        self.inner
            .seek(SeekFrom::Start(pos))
            .map(|_| ())
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let cur = self.tell()?;
        let mut buf = vec![0u8; len];
        let mut total = 0usize;
        while total < len {
            let n = self
                .inner
                .read(&mut buf[total..])
                .map_err(|e| VlcError::Io(e.to_string()))?;
            if n == 0 {
                break;
            }
            total += n;
        }
        buf.truncate(total);
        self.inner
            .seek(SeekFrom::Start(cur))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(buf)
    }

    fn skip(&mut self, len: u64) -> VlcResult<u64> {
        let mut remaining = len;
        let mut scratch = [0u8; 4096];
        let mut skipped = 0u64;
        while remaining > 0 {
            let chunk = remaining.min(scratch.len() as u64) as usize;
            let n = self
                .inner
                .read(&mut scratch[..chunk])
                .map_err(|e| VlcError::Io(e.to_string()))?;
            if n == 0 {
                break;
            }
            skipped += n as u64;
            remaining -= n as u64;
        }
        Ok(skipped)
    }

    fn read_block(&mut self, len: usize) -> VlcResult<Option<VlcFrame>> {
        if len == 0 {
            return Ok(None);
        }
        let mut buf = vec![0u8; len];
        let mut total = 0usize;
        while total < len {
            let n = self
                .inner
                .read(&mut buf[total..])
                .map_err(|e| VlcError::Io(e.to_string()))?;
            if n == 0 {
                break;
            }
            total += n;
        }
        if total == 0 {
            return Ok(None);
        }
        buf.truncate(total);
        Ok(Some(VlcFrame::new(buf)))
    }
}

/// Elementary stream output sink mirroring `es_out_t` callbacks used in `aiff.c`.
pub trait EsOut {
    fn add_es(&mut self, fmt: &EsFormat) -> VlcResult<u32>;
    fn set_pcr(&mut self, pcr: VlcTick);
    fn send(&mut self, es_id: u32, frame: VlcFrame) -> VlcResult<()>;
}

/// In-memory `EsOut` collector for testing and synchronous demux pipelines.
#[derive(Debug, Default)]
pub struct VecEsOut {
    pub formats: Vec<EsFormat>,
    pub pcrs: Vec<VlcTick>,
    pub frames: Vec<(u32, VlcFrame)>,
}

impl EsOut for VecEsOut {
    fn add_es(&mut self, fmt: &EsFormat) -> VlcResult<u32> {
        let id = self.formats.len() as u32;
        self.formats.push(fmt.clone());
        Ok(id)
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn send(&mut self, es_id: u32, frame: VlcFrame) -> VlcResult<()> {
        self.frames.push((es_id, frame));
        Ok(())
    }
}

/// Internal state of the AIFF demuxer (`demux_sys_t` in `aiff.c`).
#[derive(Debug, Clone)]
pub struct DemuxSys {
    pub es_id: u32,
    pub rate: u32,
    pub ssnd_start: u64,
    pub ssnd_end: u64,
    pub ssnd_fsize: u32,
    pub time: VlcTick,
    pub chans_to_reorder: u8,
    pub chan_table: [u8; AOUT_CHAN_MAX],
    pub meta: Option<VlcMeta>,
    pub audio_fourcc: VlcFourcc,
    pub format: EsFormat,
}

impl Default for DemuxSys {
    fn default() -> Self {
        Self {
            es_id: 0,
            rate: 0,
            ssnd_start: 0,
            ssnd_end: 0,
            ssnd_fsize: 0,
            time: 0,
            chans_to_reorder: 0,
            chan_table: [0; AOUT_CHAN_MAX],
            meta: None,
            audio_fourcc: VlcFourcc(0),
            format: EsFormat::default(),
        }
    }
}

/// Parses an AIFF text chunk (`NAME`, `AUTH`, `(c) `, `ANNO`) into `meta`
/// (`ReadTextChunk` in `aiff.c`).
pub fn read_text_chunk<S: DemuxStream>(
    stream: &mut S,
    meta: &mut Option<VlcMeta>,
    chunk_size: u64,
    data_size: u32,
) -> VlcResult<()> {
    if data_size == u32::MAX {
        return Err(VlcError::NoMem);
    }

    let req = usize::try_from(chunk_size).map_err(|_| VlcError::NoMem)?;
    let peek = stream.peek(req)?;
    if peek.len() != req || peek.len() < 8usize.saturating_add(data_size as usize) {
        return Err(VlcError::Generic("truncated text chunk".into()));
    }

    let id = &peek[0..4];
    for &(chunk_id, meta_key) in TEXT_CHUNK_MAP {
        if id != chunk_id {
            continue;
        }
        let end = 8 + data_size as usize;
        let raw = &peek[8..end];
        let trimmed = raw.split(|&b| b == 0).next().unwrap_or(raw);
        let value = String::from_utf8_lossy(trimmed).into_owned();
        let m = meta.get_or_insert_with(VlcMeta::new);
        m.set(meta_key, value);
        return Ok(());
    }

    Err(VlcError::Generic("unrecognized text chunk".into()))
}

/// AIFF container demuxer (`modules/demux/aiff.c`).
#[derive(Debug)]
pub struct AiffDemuxer<S> {
    pub stream: S,
    pub sys: DemuxSys,
}

impl<S: DemuxStream> AiffDemuxer<S> {
    /// Opens and parses an AIFF stream (`Open()` in `aiff.c`).
    pub fn open(mut stream: S, es_out: &mut dyn EsOut) -> VlcResult<Self> {
        let header = stream.peek(12)?;
        if header.len() < 12 || &header[0..4] != b"FORM" || &header[8..12] != b"AIFF" {
            return Err(VlcError::Generic("not an AIFF stream".into()));
        }

        if !stream.can_seek() {
            return Err(VlcError::Generic("AIFF parsing requires seeking".into()));
        }

        if stream.skip(12)? != 12 {
            return Err(VlcError::Generic("failed to skip AIFF header".into()));
        }

        let mut sys = DemuxSys::default();
        let mut fmt = EsFormat::default();
        let mut chans_in: Option<&'static [u32]> = None;
        let mut ssnd_pos: Option<u64> = None;
        let mut ssnd_size: u32 = 0;
        let mut ssnd_offset: u32 = 0;

        loop {
            let hdr = stream.peek(8)?;
            if hdr.len() < 8 {
                break;
            }

            let data_size = u32::from_be_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]);
            let chunk_size = 8u64 + u64::from(data_size) + u64::from(data_size & 1);
            let fcc = [hdr[0], hdr[1], hdr[2], hdr[3]];

            if &fcc == b"COMM" {
                let comm = stream.peek(18 + 8)?;
                if comm.len() < 18 + 8 {
                    return Err(VlcError::Generic("truncated COMM chunk".into()));
                }
                let channels = u16::from_be_bytes([comm[8], comm[9]]);
                if channels > AIFF_MAX_CHANNELS {
                    return Err(VlcError::Unsupported(format!(
                        "Unsupported number of channels {channels}"
                    )));
                }
                fmt.audio.channels = channels as u8;
                fmt.audio.bits_per_sample = u32::from(u16::from_be_bytes([comm[14], comm[15]]));
                let mut f80 = [0u8; 10];
                f80.copy_from_slice(&comm[16..26]);
                let rate = get_f80_be(&f80);
                fmt.audio.rate = rate;
                sys.rate = rate;
            } else if &fcc == b"SSND" {
                let ssnd = stream.peek(8 + 8)?;
                if ssnd.len() < 8 + 8 {
                    return Err(VlcError::Generic("truncated SSND chunk".into()));
                }
                ssnd_pos = Some(stream.tell()?);
                ssnd_size = data_size;
                ssnd_offset = u32::from_be_bytes([ssnd[8], ssnd[9], ssnd[10], ssnd[11]]);
                let _ssnd_blocksize = u32::from_be_bytes([ssnd[12], ssnd[13], ssnd[14], ssnd[15]]);
            } else if &fcc == b"CHAN" && chunk_size > 8 + 12 {
                let req = usize::try_from(chunk_size).map_err(|_| VlcError::NoMem)?;
                let chan = stream.peek(req)?;
                if chan.len() != req {
                    return Err(VlcError::Generic("truncated CHAN chunk".into()));
                }
                let layout = CoreAudioLayout {
                    channels_layout_tag: u32::from_be_bytes([chan[8], chan[9], chan[10], chan[11]]),
                    channels_bitmap: u32::from_be_bytes([chan[12], chan[13], chan[14], chan[15]]),
                    channels_description_count: u32::from_be_bytes([
                        chan[16], chan[17], chan[18], chan[19],
                    ]),
                };
                if let Ok(order) = coreaudio_layout_to_vlc(
                    &layout,
                    &mut fmt.audio.physical_channels,
                    &mut fmt.audio.channels,
                ) {
                    chans_in = order;
                }
            } else {
                match read_text_chunk(&mut stream, &mut sys.meta, chunk_size, data_size) {
                    Err(VlcError::NoMem) => return Err(VlcError::NoMem),
                    Ok(()) | Err(_) => {}
                }
            }

            if stream.skip(chunk_size)? != chunk_size {
                return Err(VlcError::Generic("incomplete AIFF file".into()));
            }
        }

        let ssnd_pos = ssnd_pos.ok_or_else(|| VlcError::Generic("Missing SSND chunk".into()))?;

        if let Some(order) = chans_in {
            // Note: upstream `aiff.c` wrote `aout_CheckChannelReorder(...) > 0`, which
            // truncated the returned channel count to 0/1; preserving the full count
            // ensures `aout_channel_reorder` permutes all channels safely.
            sys.chans_to_reorder = aout_check_channel_reorder(
                Some(order),
                None,
                fmt.audio.physical_channels,
                &mut sys.chan_table,
            );
            sys.audio_fourcc = vlc_fourcc_get_codec_audio(fmt.codec, fmt.audio.bits_per_sample);
            if sys.audio_fourcc == VlcFourcc(0) {
                sys.chans_to_reorder = 0;
            }
        }

        sys.ssnd_start = ssnd_pos
            .checked_add(16)
            .and_then(|v| v.checked_add(u64::from(ssnd_offset)))
            .ok_or_else(|| VlcError::Generic("SSND start offset overflow".into()))?;
        sys.ssnd_end = if ssnd_size == 0 {
            0
        } else {
            sys.ssnd_start.saturating_add(u64::from(ssnd_size))
        };

        sys.ssnd_fsize = u32::from(fmt.audio.channels) * ((fmt.audio.bits_per_sample + 7) / 8);

        if sys.ssnd_fsize == 0 || sys.rate == 0 {
            return Err(VlcError::Generic("invalid audio parameters".into()));
        }

        stream.seek(sys.ssnd_start)?;

        fmt.id = 0;
        sys.es_id = es_out.add_es(&fmt)?;
        sys.format = fmt;

        Ok(Self { stream, sys })
    }

    /// Demuxes one ~100ms audio block (`Demux()` in `aiff.c`).
    pub fn demux(&mut self, es_out: &mut dyn EsOut) -> VlcResult<DemuxStatus> {
        let tell = self.stream.tell()?;

        if self.sys.ssnd_end != 0 && tell >= self.sys.ssnd_end {
            return Ok(DemuxStatus::Eof);
        }

        es_out.set_pcr(VLC_TICK_0 + self.sys.time);

        let mut to_read = u64::from(self.sys.ssnd_fsize) * u64::from(self.sys.rate / 10);
        if self.sys.ssnd_end != 0
            && self.sys.ssnd_end > tell
            && (self.sys.ssnd_end - tell) < to_read
        {
            to_read = self.sys.ssnd_end - tell;
        }

        let to_read_usize = usize::try_from(to_read).unwrap_or(usize::MAX);
        let Some(mut frame) = self.stream.read_block(to_read_usize)? else {
            return Ok(DemuxStatus::Eof);
        };

        frame.dts = VLC_TICK_0 + self.sys.time;
        frame.pts = VLC_TICK_0 + self.sys.time;

        let buf_len = i64::try_from(frame.data.len()).unwrap_or(i64::MAX);
        self.sys.time +=
            vlc_tick_from_samples(buf_len, self.sys.ssnd_fsize) / i64::from(self.sys.rate);

        if self.sys.chans_to_reorder != 0 {
            aout_channel_reorder(
                &mut frame.data,
                self.sys.chans_to_reorder,
                &self.sys.chan_table,
                self.sys.audio_fourcc,
            );
        }

        es_out.send(self.sys.es_id, frame)?;
        Ok(DemuxStatus::Success)
    }

    /// Handles demuxer control queries (`Control()` in `aiff.c`).
    pub fn control(&mut self, query: DemuxQuery) -> VlcResult<DemuxControlValue> {
        match query {
            DemuxQuery::CanSeek => Ok(DemuxControlValue::Bool(self.stream.can_seek())),
            DemuxQuery::GetPosition => {
                let start = self.sys.ssnd_start;
                let end = if self.sys.ssnd_end != 0 {
                    self.sys.ssnd_end
                } else {
                    self.stream.size()?
                };
                let tell = self.stream.tell()?;

                if start < end && start <= tell {
                    let pos = (tell - start) as f64 / (end - start) as f64;
                    Ok(DemuxControlValue::Position(pos))
                } else {
                    Err(VlcError::Generic("position unavailable".into()))
                }
            }
            DemuxQuery::SetPosition(f) => {
                let start = self.sys.ssnd_start;
                let end = if self.sys.ssnd_end != 0 {
                    self.sys.ssnd_end
                } else {
                    self.stream.size()?
                };

                if start < end && f.is_finite() && f >= 0.0 {
                    let clamped = f.min(1.0);
                    let frame =
                        ((clamped * (end - start) as f64) / f64::from(self.sys.ssnd_fsize)) as u64;
                    let new_pos = start + frame * u64::from(self.sys.ssnd_fsize);
                    self.stream.seek(new_pos)?;
                    self.sys.time = vlc_tick_from_samples(frame as i64, self.sys.rate);
                    Ok(DemuxControlValue::Ack)
                } else {
                    Err(VlcError::Generic("cannot set position".into()))
                }
            }
            DemuxQuery::GetTime => Ok(DemuxControlValue::Time(self.sys.time)),
            DemuxQuery::GetLength => {
                let end = if self.sys.ssnd_end != 0 {
                    self.sys.ssnd_end
                } else {
                    self.stream.size()?
                };

                if self.sys.ssnd_start < end {
                    let bytes = (end - self.sys.ssnd_start) as i64;
                    let len =
                        vlc_tick_from_samples(bytes, self.sys.ssnd_fsize) / i64::from(self.sys.rate);
                    Ok(DemuxControlValue::Length(len))
                } else {
                    Err(VlcError::Generic("length unavailable".into()))
                }
            }
            DemuxQuery::GetMeta => match &self.sys.meta {
                Some(meta) => Ok(DemuxControlValue::Meta(meta.clone())),
                None => Err(VlcError::Generic("no metadata available".into())),
            },
            DemuxQuery::SetTime(_) | DemuxQuery::GetFps => {
                Err(VlcError::Generic("unsupported demux query".into()))
            }
            DemuxQuery::CanPause => Ok(DemuxControlValue::Bool(true)),
            DemuxQuery::CanControlPace => Ok(DemuxControlValue::Bool(true)),
            DemuxQuery::SetPauseState(_) => Ok(DemuxControlValue::Ack),
            DemuxQuery::GetPtsDelay => Ok(DemuxControlValue::Time(vlc_tick_from_ms(300))),
        }
    }

    /// Releases the demuxer (`Close()` in `aiff.c`), returning any collected metadata.
    pub fn close(self) -> Option<VlcMeta> {
        self.sys.meta
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn push_chunk(out: &mut Vec<u8>, id: &[u8; 4], payload: &[u8]) {
        out.extend_from_slice(id);
        out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
        out.extend_from_slice(payload);
        if (payload.len() & 1) != 0 {
            out.push(0);
        }
    }

    fn build_aiff(
        channels: u16,
        num_frames: u32,
        bits_per_sample: u16,
        rate_f80: [u8; 10],
        extra_chunks: &[(&[u8; 4], &[u8])],
        ssnd_offset: u32,
        pcm_data: &[u8],
    ) -> Vec<u8> {
        let mut body = Vec::new();

        let mut comm = Vec::with_capacity(18);
        comm.extend_from_slice(&channels.to_be_bytes());
        comm.extend_from_slice(&num_frames.to_be_bytes());
        comm.extend_from_slice(&bits_per_sample.to_be_bytes());
        comm.extend_from_slice(&rate_f80);
        push_chunk(&mut body, b"COMM", &comm);

        for &(id, payload) in extra_chunks {
            push_chunk(&mut body, id, payload);
        }

        let mut ssnd = Vec::new();
        ssnd.extend_from_slice(&ssnd_offset.to_be_bytes());
        ssnd.extend_from_slice(&0u32.to_be_bytes()); // blocksize
        ssnd.resize(8 + ssnd_offset as usize, 0);
        ssnd.extend_from_slice(pcm_data);
        push_chunk(&mut body, b"SSND", &ssnd);

        let mut file = Vec::new();
        file.extend_from_slice(b"FORM");
        file.extend_from_slice(&((4 + body.len()) as u32).to_be_bytes());
        file.extend_from_slice(b"AIFF");
        file.extend_from_slice(&body);
        file
    }

    #[test]
    fn test_get_f80_be_rates_and_rounding() {
        let r44100 = [0x40, 0x0E, 0xAC, 0x44, 0, 0, 0, 0, 0, 0];
        let r48000 = [0x40, 0x0E, 0xBB, 0x80, 0, 0, 0, 0, 0, 0];
        let r8000 = [0x40, 0x0B, 0xFA, 0x00, 0, 0, 0, 0, 0, 0];
        let r96000 = [0x40, 0x0F, 0xBB, 0x80, 0, 0, 0, 0, 0, 0];
        assert_eq!(get_f80_be(&r44100), 44100);
        assert_eq!(get_f80_be(&r48000), 48000);
        assert_eq!(get_f80_be(&r8000), 8000);
        assert_eq!(get_f80_be(&r96000), 96000);

        // Bit shifted out last == 1 triggers +1 rounding.
        let rounded = [0x40, 0x1D, 0x00, 0x00, 0x00, 0x03, 0, 0, 0, 0];
        assert_eq!(get_f80_be(&rounded), 2);
    }

    #[test]
    fn test_open_demux_metadata_and_eof() {
        let pcm = vec![0x11u8; 4000]; // 1000 stereo 16-bit frames at 10000 Hz = 100ms
        let rate_10000 = [0x40, 0x0C, 0x9C, 0x40, 0, 0, 0, 0, 0, 0];
        let aiff = build_aiff(
            2,
            1000,
            16,
            rate_10000,
            &[
                (b"NAME", b"Track1"),
                (b"AUTH", b"OddAuthor"), // odd length exercises IFF word padding
                (b"(c) ", b"2026"),
                (b"ANNO", b"Note"),
            ],
            4,
            &pcm,
        );

        let stream = IoStream::new(Cursor::new(aiff), true);
        let mut es_out = VecEsOut::default();
        let mut demuxer = AiffDemuxer::open(stream, &mut es_out).expect("open valid AIFF");

        assert_eq!(demuxer.sys.rate, 10000);
        assert_eq!(demuxer.sys.ssnd_fsize, 4);
        assert_eq!(es_out.formats.len(), 1);
        assert_eq!(es_out.formats[0].codec, VLC_CODEC_TWOS);

        let meta = match demuxer.control(DemuxQuery::GetMeta).unwrap() {
            DemuxControlValue::Meta(m) => m,
            _ => panic!("expected Meta"),
        };
        assert_eq!(meta.get(META_TITLE), Some("Track1"));
        assert_eq!(meta.get(META_ARTIST), Some("OddAuthor"));
        assert_eq!(meta.get(META_COPYRIGHT), Some("2026"));
        assert_eq!(meta.get(META_DESCRIPTION), Some("Note"));

        assert_eq!(
            demuxer.demux(&mut es_out).unwrap(),
            DemuxStatus::Success
        );
        assert_eq!(es_out.frames.len(), 1);
        assert_eq!(es_out.frames[0].1.pts, VLC_TICK_0);
        assert_eq!(es_out.frames[0].1.data.len(), 4000);
        assert_eq!(demuxer.sys.time, vlc_tick_from_ms(100));

        assert_eq!(demuxer.demux(&mut es_out).unwrap(), DemuxStatus::Eof);
        assert!(demuxer.close().is_some());
    }

    #[test]
    fn test_control_position_and_seek() {
        let pcm = vec![0x22u8; 8000]; // 2000 stereo 16-bit frames at 10000 Hz = 200ms
        let rate_10000 = [0x40, 0x0C, 0x9C, 0x40, 0, 0, 0, 0, 0, 0];
        let aiff = build_aiff(2, 2000, 16, rate_10000, &[], 0, &pcm);

        let stream = IoStream::new(Cursor::new(aiff), true);
        let mut es_out = VecEsOut::default();
        let mut demuxer = AiffDemuxer::open(stream, &mut es_out).unwrap();

        // Upstream `aiff.c` computes `ssnd_end = ssnd_start + ssnd_size`, where
        // `ssnd_size` includes the 8-byte offset/blocksize header (8008 bytes = 2002 frames).
        assert_eq!(
            demuxer.control(DemuxQuery::GetLength).unwrap(),
            DemuxControlValue::Length(vlc_tick_from_samples(2002, 10000))
        );
        assert_eq!(
            demuxer.control(DemuxQuery::SetPosition(0.5)).unwrap(),
            DemuxControlValue::Ack
        );
        assert_eq!(
            demuxer.control(DemuxQuery::GetTime).unwrap(),
            DemuxControlValue::Time(vlc_tick_from_samples(1001, 10000))
        );
        match demuxer.control(DemuxQuery::GetPosition).unwrap() {
            DemuxControlValue::Position(p) => assert!((p - 0.5).abs() < 1e-6),
            _ => panic!("expected Position"),
        }
    }

    #[test]
    fn test_chan_chunk_and_channel_reorder() {
        // MPEG 5.1 A: L, R, C, LFE, Ls, Rs -> VLC WG4: L, R, Ls, Rs, C, LFE.
        let mut chan_payload = Vec::new();
        chan_payload.extend_from_slice(&COREAUDIO_LAYOUT_MPEG_5_1_A.to_be_bytes());
        chan_payload.extend_from_slice(&0u32.to_be_bytes());
        chan_payload.extend_from_slice(&0u32.to_be_bytes());
        chan_payload.extend_from_slice(&0u32.to_be_bytes()); // > 12 bytes payload

        // 1 frame of 6 8-bit channels: [L=1, R=2, C=3, LFE=4, Ls=5, Rs=6]
        let pcm = vec![1u8, 2, 3, 4, 5, 6];
        let rate_10 = [0x40, 0x02, 0xA0, 0x00, 0, 0, 0, 0, 0, 0]; // 10 Hz -> 1 frame/100ms
        let aiff = build_aiff(6, 1, 8, rate_10, &[(b"CHAN", &chan_payload)], 0, &pcm);

        let stream = IoStream::new(Cursor::new(aiff), true);
        let mut es_out = VecEsOut::default();
        let mut demuxer = AiffDemuxer::open(stream, &mut es_out).unwrap();

        assert_eq!(demuxer.sys.chans_to_reorder, 6);
        assert_eq!(demuxer.sys.audio_fourcc, VLC_CODEC_S8);

        assert_eq!(demuxer.demux(&mut es_out).unwrap(), DemuxStatus::Success);
        assert_eq!(es_out.frames[0].1.data, vec![1, 2, 5, 6, 3, 4]);
    }

    #[test]
    fn test_invalid_aiff_errors() {
        let mut es_out = VecEsOut::default();

        // Not AIFF
        let bad_magic = IoStream::new(Cursor::new(b"RIFF\x00\x00\x00\x04WAVE".to_vec()), true);
        assert!(AiffDemuxer::open(bad_magic, &mut es_out).is_err());

        // Non-seekable stream
        let rate_44100 = [0x40, 0x0E, 0xAC, 0x44, 0, 0, 0, 0, 0, 0];
        let valid_bytes = build_aiff(1, 1, 16, rate_44100, &[], 0, &[0, 0]);
        let non_seek = IoStream::new(Cursor::new(valid_bytes), false);
        assert!(AiffDemuxer::open(non_seek, &mut es_out).is_err());

        // Too many channels (> 32)
        let bad_ch = build_aiff(33, 1, 16, rate_44100, &[], 0, &[0; 66]);
        assert!(AiffDemuxer::open(IoStream::new(Cursor::new(bad_ch), true), &mut es_out).is_err());

        // Missing SSND chunk
        let mut no_ssnd = Vec::new();
        no_ssnd.extend_from_slice(b"FORM\x00\x00\x00\x1eAIFF");
        let mut comm = Vec::new();
        comm.extend_from_slice(&2u16.to_be_bytes());
        comm.extend_from_slice(&0u32.to_be_bytes());
        comm.extend_from_slice(&16u16.to_be_bytes());
        comm.extend_from_slice(&rate_44100);
        push_chunk(&mut no_ssnd, b"COMM", &comm);
        assert!(AiffDemuxer::open(IoStream::new(Cursor::new(no_ssnd), true), &mut es_out).is_err());
    }
}
