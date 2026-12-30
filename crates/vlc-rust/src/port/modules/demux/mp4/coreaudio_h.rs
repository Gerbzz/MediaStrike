//! Pure-Rust port of `videolan/vlc` `modules/demux/mp4/coreaudio.h`.
//!
//! CoreAudio channel layout tags, channel bitmaps, and VLC audio-output
//! channel-order mappings for MP4 (`chan` box) demuxing.
//!
//! # Provenance
//! Upstream file: `modules/demux/mp4/coreaudio.h` (Copyright (C) 2014-2018
//! VideoLabs, VLC authors and VideoLAN), licensed under the GNU Lesser General
//! Public License v2.1 or later (LGPL-2.1-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Bitmask type matching `vlc_channel_mask` from `include/vlc_es.h`.
pub type VlcChannelMask = u16;

/// Maximum number of mapped channels (`AOUT_CHAN_MAX` from `include/vlc_es.h`).
pub const AOUT_CHAN_MAX: u8 = 15;

// VLC audio output channel bit constants (`include/vlc_es.h`, ECMA-407 / IEC 62574).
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

// VLC composite channel masks (`include/vlc_es.h`).
pub const AOUT_CHANS_MONO: VlcChannelMask = AOUT_CHAN_CENTER as VlcChannelMask;
pub const AOUT_CHANS_FRONT: VlcChannelMask = (AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT) as VlcChannelMask;
pub const AOUT_CHANS_MIDDLE: VlcChannelMask =
    (AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT) as VlcChannelMask;
pub const AOUT_CHANS_REAR: VlcChannelMask =
    (AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT) as VlcChannelMask;
pub const AOUT_CHANS_CENTER: VlcChannelMask =
    (AOUT_CHAN_CENTER | AOUT_CHAN_REARCENTER) as VlcChannelMask;

pub const AOUT_CHANS_1_0_1: VlcChannelMask = (AOUT_CHAN_CENTER | AOUT_CHAN_LFE) as VlcChannelMask;
pub const AOUT_CHANS_2_0: VlcChannelMask = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_STEREO: VlcChannelMask = AOUT_CHANS_2_0;
pub const AOUT_CHANS_2_1: VlcChannelMask = AOUT_CHANS_FRONT | (AOUT_CHAN_LFE as VlcChannelMask);
pub const AOUT_CHANS_3_0: VlcChannelMask = AOUT_CHANS_FRONT | (AOUT_CHAN_CENTER as VlcChannelMask);
pub const AOUT_CHANS_3_1: VlcChannelMask = AOUT_CHANS_3_0 | (AOUT_CHAN_LFE as VlcChannelMask);
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_4_1: VlcChannelMask = AOUT_CHANS_4_0 | (AOUT_CHAN_LFE as VlcChannelMask);
pub const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | (AOUT_CHAN_CENTER as VlcChannelMask);
pub const AOUT_CHANS_5_1: VlcChannelMask = AOUT_CHANS_5_0 | (AOUT_CHAN_LFE as VlcChannelMask);
pub const AOUT_CHANS_6_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_7_0: VlcChannelMask = AOUT_CHANS_6_0 | (AOUT_CHAN_CENTER as VlcChannelMask);
pub const AOUT_CHANS_7_1: VlcChannelMask = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_8_0: VlcChannelMask =
    AOUT_CHANS_7_0 | (AOUT_CHAN_REARCENTER as VlcChannelMask);

pub const AOUT_CHANS_4_0_MIDDLE: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_5_0_MIDDLE: VlcChannelMask =
    AOUT_CHANS_4_0_MIDDLE | (AOUT_CHAN_CENTER as VlcChannelMask);
pub const AOUT_CHANS_5_1_MIDDLE: VlcChannelMask =
    AOUT_CHANS_5_0_MIDDLE | (AOUT_CHAN_LFE as VlcChannelMask);
pub const AOUT_CHANS_6_1_MIDDLE: VlcChannelMask = AOUT_CHANS_5_0_MIDDLE
    | (AOUT_CHAN_REARCENTER as VlcChannelMask)
    | (AOUT_CHAN_LFE as VlcChannelMask);
pub const AOUT_CHANS_3_1_BACK: VlcChannelMask =
    AOUT_CHANS_2_1 | (AOUT_CHAN_REARCENTER as VlcChannelMask);
pub const AOUT_CHANS_4_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_4_1_BACK: VlcChannelMask =
    AOUT_CHANS_3_1 | (AOUT_CHAN_REARCENTER as VlcChannelMask);
pub const AOUT_CHANS_6_0_BACK: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_6_1_BACK: VlcChannelMask =
    AOUT_CHANS_5_1 | (AOUT_CHAN_REARCENTER as VlcChannelMask);

// Apple CoreAudio channel bitmap flags (`CoreAudio_Bitmap/CoreAudio_BitmapTypes.h`).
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
pub const COREAUDIO_BITMAP_TOPCENTERSURROUND: u32 = 1 << 11;
pub const COREAUDIO_BITMAP_VHEIGHTLEFT: u32 = 1 << 12;
pub const COREAUDIO_BITMAP_VHEIGHTCENTER: u32 = 1 << 13;
pub const COREAUDIO_BITMAP_VHEIGHTRIGHT: u32 = 1 << 14;
pub const COREAUDIO_BITMAP_TOPBACKLEFT: u32 = 1 << 15;
pub const COREAUDIO_BITMAP_TOPBACKCENTER: u32 = 1 << 16;
pub const COREAUDIO_BITMAP_TOPBACKRIGHT: u32 = 1 << 17;
pub const COREAUDIO_BITMAP_LEFTTOPFRONT: u32 = COREAUDIO_BITMAP_VHEIGHTLEFT;
pub const COREAUDIO_BITMAP_CENTERTOPFRONT: u32 = COREAUDIO_BITMAP_VHEIGHTCENTER;
pub const COREAUDIO_BITMAP_RIGHTTOPFRONT: u32 = COREAUDIO_BITMAP_VHEIGHTRIGHT;
pub const COREAUDIO_BITMAP_LEFTTOPMIDDLE: u32 = 1 << 21;
pub const COREAUDIO_BITMAP_CENTERTOPMIDDLE: u32 = COREAUDIO_BITMAP_TOPCENTERSURROUND;
pub const COREAUDIO_BITMAP_RIGHTTOPMIDDLE: u32 = 1 << 23;
pub const COREAUDIO_BITMAP_LEFTTOPREAR: u32 = 1 << 24;
pub const COREAUDIO_BITMAP_CENTERTOPREAR: u32 = 1 << 25;
pub const COREAUDIO_BITMAP_RIGHTTOPREAR: u32 = 1 << 26;

/// CoreAudio channel layout tag (`enum CoreAudio_Layout`).
///
/// Represented as a transparent `u32` newtype so aliases share identical
/// values and unknown/unlisted tags round-trip losslessly.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(transparent)]
pub struct CoreAudioLayout(pub u32);

impl CoreAudioLayout {
    pub const DESC: Self = Self(0);
    pub const BITMAP: Self = Self(1 << 16);

    pub const MONO: Self = Self((100 << 16) | 1);
    pub const STEREO: Self = Self((101 << 16) | 2);
    pub const STEREO_HEADPHONES: Self = Self((102 << 16) | 2);
    pub const MATRIX_STEREO: Self = Self((103 << 16) | 2);
    pub const MID_SIDE: Self = Self((104 << 16) | 2);
    pub const XY: Self = Self((105 << 16) | 2);
    pub const BINAURAL: Self = Self((106 << 16) | 2);
    pub const AMBISONIC_B_FORMAT: Self = Self((107 << 16) | 4);

    pub const QUADRAPHONIC: Self = Self((108 << 16) | 4);
    pub const PENTAGONAL: Self = Self((109 << 16) | 5);
    pub const HEXAGONAL: Self = Self((110 << 16) | 6);
    pub const OCTAGONAL: Self = Self((111 << 16) | 8);
    pub const CUBE: Self = Self((112 << 16) | 8);

    pub const MPEG_1_0: Self = Self::MONO;
    pub const MPEG_2_0: Self = Self::STEREO;
    pub const MPEG_3_0_A: Self = Self((113 << 16) | 3);
    pub const MPEG_3_0_B: Self = Self((114 << 16) | 3);
    pub const MPEG_4_0_A: Self = Self((115 << 16) | 4);
    pub const MPEG_4_0_B: Self = Self((116 << 16) | 4);
    pub const MPEG_5_0_A: Self = Self((117 << 16) | 5);
    pub const MPEG_5_0_B: Self = Self((118 << 16) | 5);
    pub const MPEG_5_0_C: Self = Self((119 << 16) | 5);
    pub const MPEG_5_0_D: Self = Self((120 << 16) | 5);
    pub const MPEG_5_1_A: Self = Self((121 << 16) | 6);
    pub const MPEG_5_1_B: Self = Self((122 << 16) | 6);
    pub const MPEG_5_1_C: Self = Self((123 << 16) | 6);
    pub const MPEG_5_1_D: Self = Self((124 << 16) | 6);
    pub const MPEG_6_1_A: Self = Self((125 << 16) | 7);
    pub const MPEG_7_1_A: Self = Self((126 << 16) | 8);
    pub const MPEG_7_1_B: Self = Self((127 << 16) | 8);
    pub const MPEG_7_1_C: Self = Self((128 << 16) | 8);
    pub const EMAGIC_DEFAULT_7_1: Self = Self((129 << 16) | 8);
    pub const SMPTE_DTV: Self = Self((130 << 16) | 8);

    pub const ITU_1_0: Self = Self::MONO;
    pub const ITU_2_0: Self = Self::STEREO;
    pub const ITU_2_1: Self = Self((131 << 16) | 3);
    pub const ITU_2_2: Self = Self((132 << 16) | 4);
    pub const ITU_3_0: Self = Self::MPEG_3_0_A;
    pub const ITU_3_1: Self = Self::MPEG_4_0_A;
    pub const ITU_3_2: Self = Self::MPEG_5_0_A;
    pub const ITU_3_2_1: Self = Self::MPEG_5_1_A;
    pub const ITU_3_4_1: Self = Self::MPEG_7_1_C;

    pub const DVD_0: Self = Self::MONO;
    pub const DVD_1: Self = Self::STEREO;
    pub const DVD_2: Self = Self::ITU_2_1;
    pub const DVD_3: Self = Self::ITU_2_2;
    pub const DVD_4: Self = Self((133 << 16) | 3);
    pub const DVD_5: Self = Self((134 << 16) | 4);
    pub const DVD_6: Self = Self((135 << 16) | 5);
    pub const DVD_7: Self = Self::MPEG_3_0_A;
    pub const DVD_8: Self = Self::MPEG_4_0_A;
    pub const DVD_9: Self = Self::MPEG_5_0_A;
    pub const DVD_10: Self = Self((136 << 16) | 4);
    pub const DVD_11: Self = Self((137 << 16) | 5);
    pub const DVD_12: Self = Self::MPEG_5_1_A;
    pub const DVD_13: Self = Self::DVD_8;
    pub const DVD_14: Self = Self::DVD_9;
    pub const DVD_15: Self = Self::DVD_10;
    pub const DVD_16: Self = Self::DVD_11;
    pub const DVD_17: Self = Self::DVD_12;
    pub const DVD_18: Self = Self((138 << 16) | 5);
    pub const DVD_19: Self = Self::MPEG_5_0_B;
    pub const DVD_20: Self = Self::MPEG_5_1_B;

    pub const AUDIO_UNIT_4: Self = Self::QUADRAPHONIC;
    pub const AUDIO_UNIT_5: Self = Self::PENTAGONAL;
    pub const AUDIO_UNIT_6: Self = Self::HEXAGONAL;
    pub const AUDIO_UNIT_8: Self = Self::OCTAGONAL;

    pub const AUDIO_UNIT_5_0: Self = Self::MPEG_5_0_B;
    pub const AUDIO_UNIT_6_0: Self = Self((139 << 16) | 6);
    pub const AUDIO_UNIT_7_0: Self = Self((140 << 16) | 7);
    pub const AUDIO_UNIT_7_0_FRONT: Self = Self((148 << 16) | 7);
    pub const AUDIO_UNIT_5_1: Self = Self::MPEG_5_1_A;
    pub const AUDIO_UNIT_6_1: Self = Self::MPEG_6_1_A;
    pub const AUDIO_UNIT_7_1: Self = Self::MPEG_7_1_C;
    pub const AUDIO_UNIT_7_1_FRONT: Self = Self::MPEG_7_1_A;

    pub const AAC_3_0: Self = Self::MPEG_3_0_B;
    pub const AAC_QUADRAPHONIC: Self = Self::QUADRAPHONIC;
    pub const AAC_4_0: Self = Self::MPEG_4_0_B;
    pub const AAC_5_0: Self = Self::MPEG_5_0_D;
    pub const AAC_5_1: Self = Self::MPEG_5_1_D;
    pub const AAC_6_0: Self = Self((141 << 16) | 6);
    pub const AAC_6_1: Self = Self((142 << 16) | 7);
    pub const AAC_7_0: Self = Self((143 << 16) | 7);
    pub const AAC_7_1: Self = Self::MPEG_7_1_B;
    pub const AAC_7_1_B: Self = Self((183 << 16) | 8);
    pub const AAC_OCTAGONAL: Self = Self((144 << 16) | 8);

    pub const TMH_10_2_STD: Self = Self((145 << 16) | 16);
    pub const TMH_10_2_FULL: Self = Self((146 << 16) | 21);

    pub const AC3_1_0_1: Self = Self((149 << 16) | 2);
    pub const AC3_3_0: Self = Self((150 << 16) | 3);
    pub const AC3_3_1: Self = Self((151 << 16) | 4);
    pub const AC3_3_0_1: Self = Self((152 << 16) | 4);
    pub const AC3_2_1_1: Self = Self((153 << 16) | 4);
    pub const AC3_3_1_1: Self = Self((154 << 16) | 5);

    pub const EAC_6_0_A: Self = Self((155 << 16) | 6);
    pub const EAC_7_0_A: Self = Self((156 << 16) | 7);

    pub const EAC3_6_1_A: Self = Self((157 << 16) | 7);
    pub const EAC3_6_1_B: Self = Self((158 << 16) | 7);
    pub const EAC3_6_1_C: Self = Self((159 << 16) | 7);
    pub const EAC3_7_1_A: Self = Self((160 << 16) | 8);
    pub const EAC3_7_1_B: Self = Self((161 << 16) | 8);
    pub const EAC3_7_1_C: Self = Self((162 << 16) | 8);
    pub const EAC3_7_1_D: Self = Self((163 << 16) | 8);
    pub const EAC3_7_1_E: Self = Self((164 << 16) | 8);

    pub const EAC3_7_1_F: Self = Self((165 << 16) | 8);
    pub const EAC3_7_1_G: Self = Self((166 << 16) | 8);
    pub const EAC3_7_1_H: Self = Self((167 << 16) | 8);

    pub const DTS_3_1: Self = Self((168 << 16) | 4);
    pub const DTS_4_1: Self = Self((169 << 16) | 5);
    pub const DTS_6_0_A: Self = Self((170 << 16) | 6);
    pub const DTS_6_0_B: Self = Self((171 << 16) | 6);
    pub const DTS_6_0_C: Self = Self((172 << 16) | 6);
    pub const DTS_6_1_A: Self = Self((173 << 16) | 7);
    pub const DTS_6_1_B: Self = Self((174 << 16) | 7);
    pub const DTS_6_1_C: Self = Self((175 << 16) | 7);
    pub const DTS_7_0: Self = Self((176 << 16) | 7);
    pub const DTS_7_1: Self = Self((177 << 16) | 8);
    pub const DTS_8_0_A: Self = Self((178 << 16) | 8);
    pub const DTS_8_0_B: Self = Self((179 << 16) | 8);
    pub const DTS_8_1_A: Self = Self((180 << 16) | 9);
    pub const DTS_8_1_B: Self = Self((181 << 16) | 9);
    pub const DTS_6_1_D: Self = Self((182 << 16) | 7);

    pub const WAVE_2_1: Self = Self::DVD_4;
    pub const WAVE_3_0: Self = Self::MPEG_3_0_A;
    pub const WAVE_4_0_A: Self = Self::ITU_2_2;
    pub const WAVE_4_0_B: Self = Self((185 << 16) | 4);
    pub const WAVE_5_0_A: Self = Self::MPEG_5_0_A;
    pub const WAVE_5_0_B: Self = Self((186 << 16) | 5);
    pub const WAVE_5_1_A: Self = Self::MPEG_5_1_A;
    pub const WAVE_5_1_B: Self = Self((187 << 16) | 6);
    pub const WAVE_6_1: Self = Self((188 << 16) | 7);
    pub const WAVE_7_1: Self = Self((189 << 16) | 8);

    pub const HOA_ACN_SN3D: Self = Self((190 << 16) | 0);
    pub const HOA_ACN_N3D: Self = Self((191 << 16) | 0);

    pub const ATMOS_7_1_4: Self = Self((192 << 16) | 12);
    pub const ATMOS_9_1_6: Self = Self((193 << 16) | 16);
    pub const ATMOS_5_1_2: Self = Self((194 << 16) | 8);

    pub const DISCRETE_IN_ORDER: Self = Self((147 << 16) | 0);
    pub const UNKNOWN: Self = Self(0xFFFF_0000);

    /// Construct from a raw `u32` layout tag.
    pub const fn from_u32(tag: u32) -> Self {
        Self(tag)
    }

    /// Return the raw `u32` layout tag.
    pub const fn to_u32(self) -> u32 {
        self.0
    }

    /// Return the encoded channel count in the low 8 bits (`tag & 0xFF`).
    pub const fn encoded_channels(self) -> u8 {
        (self.0 & 0xFF) as u8
    }
}

/// Channel description entry inside `CoreAudio_layout_s`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CoreAudioChannelDescription {
    pub channel_label: u32,
    pub channel_flags: u32,
    pub coordinates: [f32; 3],
}

/// CoreAudio channel layout container (`struct CoreAudio_layout_s`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CoreAudioLayoutDesc {
    pub channels_layout_tag: CoreAudioLayout,
    pub channels_bitmap: u32,
    pub descriptions: Vec<CoreAudioChannelDescription>,
}

impl CoreAudioLayoutDesc {
    /// Release channel descriptions (`CoreAudio_Layout_Clean`).
    pub fn clean(&mut self) {
        self.descriptions.clear();
    }

    /// Number of channel descriptions (`i_channels_description_count`).
    pub fn description_count(&self) -> u32 {
        self.descriptions.len() as u32
    }
}

/// Default CoreAudio channel ordering (`pi_vlc_chan_order_CoreAudio`).
pub const PI_VLC_CHAN_ORDER_COREAUDIO: &[u32] = &[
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

/// Mapping entry between a CoreAudio bitmap flag and a VLC channel mask.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CoreAudioBitmapEntry {
    pub bitmap: u32,
    pub vlc_bitmap: VlcChannelMask,
}

/// Bitmap-to-VLC channel mapping table (`CoreAudio_Bitmap_mapping`).
pub const COREAUDIO_BITMAP_MAPPING: &[CoreAudioBitmapEntry] = &[
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_LEFT,
        vlc_bitmap: AOUT_CHAN_LEFT as VlcChannelMask,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_RIGHT,
        vlc_bitmap: AOUT_CHAN_RIGHT as VlcChannelMask,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_CENTER,
        vlc_bitmap: AOUT_CHAN_CENTER as VlcChannelMask,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_LFESCREEN,
        vlc_bitmap: AOUT_CHAN_LFE as VlcChannelMask,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_LEFTSURROUND,
        vlc_bitmap: AOUT_CHAN_REARLEFT as VlcChannelMask,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_RIGHTSURROUND,
        vlc_bitmap: AOUT_CHAN_REARRIGHT as VlcChannelMask,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_LEFTCENTER,
        vlc_bitmap: AOUT_CHAN_LEFT as VlcChannelMask,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_RIGHTCENTER,
        vlc_bitmap: AOUT_CHAN_RIGHT as VlcChannelMask,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_CENTERSURROUND,
        vlc_bitmap: AOUT_CHAN_REARCENTER as VlcChannelMask,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_LEFTSURROUNDDIRECT,
        vlc_bitmap: AOUT_CHAN_MIDDLELEFT as VlcChannelMask,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_RIGHTSURROUNDDIRECT,
        vlc_bitmap: AOUT_CHAN_MIDDLERIGHT as VlcChannelMask,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_TOPCENTERSURROUND,
        vlc_bitmap: 0,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_VHEIGHTLEFT,
        vlc_bitmap: 0,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_VHEIGHTCENTER,
        vlc_bitmap: 0,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_VHEIGHTRIGHT,
        vlc_bitmap: 0,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_TOPBACKLEFT,
        vlc_bitmap: 0,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_TOPBACKCENTER,
        vlc_bitmap: 0,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_TOPBACKRIGHT,
        vlc_bitmap: 0,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_LEFTTOPMIDDLE,
        vlc_bitmap: 0,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_RIGHTTOPMIDDLE,
        vlc_bitmap: 0,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_LEFTTOPREAR,
        vlc_bitmap: 0,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_CENTERTOPREAR,
        vlc_bitmap: 0,
    },
    CoreAudioBitmapEntry {
        bitmap: COREAUDIO_BITMAP_RIGHTTOPREAR,
        vlc_bitmap: 0,
    },
];

pub const PI_VLC_CHAN_ORDER_C: &[u32] = &[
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

pub const PI_VLC_CHAN_ORDER_B: &[u32] = &[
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

pub const PI_VLC_CHAN_ORDER_AAC: &[u32] = &[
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

pub const PI_VLC_CHAN_ORDER_EAC: &[u32] = &[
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

pub const PI_VLC_CHAN_ORDER_DTS: &[u32] = &[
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

pub const PI_VLC_CHAN_ORDER_DTS_C: &[u32] = &[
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

pub const PI_VLC_CHAN_ORDER_ATMOS: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    // Lw, Rw, VHl, VHr
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    // Ltr, Rtr
    0,
];

/// Entry in `COREAUDIO_LAYOUT_MAPPING` (`struct CoreAudioTableEntry`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CoreAudioTableEntry {
    pub layout: CoreAudioLayout,
    pub chans_order: Option<&'static [u32]>,
    pub vlc_bitmap: VlcChannelMask,
}

/// CoreAudio layout tag to VLC channel bitmap & order table (`CoreAudio_Layout_mapping`).
pub const COREAUDIO_LAYOUT_MAPPING: &[CoreAudioTableEntry] = &[
    CoreAudioTableEntry {
        layout: CoreAudioLayout::MONO,
        chans_order: None,
        vlc_bitmap: AOUT_CHANS_MONO,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::STEREO,
        chans_order: None,
        vlc_bitmap: AOUT_CHANS_STEREO,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::STEREO_HEADPHONES,
        chans_order: None,
        vlc_bitmap: AOUT_CHANS_STEREO,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::BINAURAL,
        chans_order: None,
        vlc_bitmap: AOUT_CHANS_STEREO,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::QUADRAPHONIC,
        chans_order: None,
        vlc_bitmap: AOUT_CHANS_4_0_MIDDLE,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::PENTAGONAL,
        chans_order: Some(PI_VLC_CHAN_ORDER_B),
        vlc_bitmap: AOUT_CHANS_5_0,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::MPEG_3_0_A,
        chans_order: Some(PI_VLC_CHAN_ORDER_COREAUDIO),
        vlc_bitmap: AOUT_CHANS_3_0,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::MPEG_3_0_B,
        chans_order: None,
        vlc_bitmap: AOUT_CHANS_3_0,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::MPEG_4_0_A,
        chans_order: Some(PI_VLC_CHAN_ORDER_COREAUDIO),
        vlc_bitmap: AOUT_CHANS_4_0_BACK,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::MPEG_4_0_B,
        chans_order: None,
        vlc_bitmap: AOUT_CHANS_4_0_BACK,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::MPEG_5_0_A,
        chans_order: Some(PI_VLC_CHAN_ORDER_COREAUDIO),
        vlc_bitmap: AOUT_CHANS_5_0,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::MPEG_5_0_B,
        chans_order: Some(PI_VLC_CHAN_ORDER_B),
        vlc_bitmap: AOUT_CHANS_5_0,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::MPEG_5_0_C,
        chans_order: Some(PI_VLC_CHAN_ORDER_C),
        vlc_bitmap: AOUT_CHANS_5_0,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::MPEG_5_0_D,
        chans_order: None,
        vlc_bitmap: AOUT_CHANS_5_0,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::MPEG_5_1_A,
        chans_order: Some(PI_VLC_CHAN_ORDER_COREAUDIO),
        vlc_bitmap: AOUT_CHANS_5_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::MPEG_5_1_B,
        chans_order: Some(PI_VLC_CHAN_ORDER_B),
        vlc_bitmap: AOUT_CHANS_5_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::MPEG_5_1_C,
        chans_order: Some(PI_VLC_CHAN_ORDER_C),
        vlc_bitmap: AOUT_CHANS_5_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::MPEG_5_1_D,
        chans_order: None,
        vlc_bitmap: AOUT_CHANS_5_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::MPEG_6_1_A,
        chans_order: Some(PI_VLC_CHAN_ORDER_COREAUDIO),
        vlc_bitmap: AOUT_CHANS_6_1_BACK,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::MPEG_7_1_A,
        chans_order: Some(PI_VLC_CHAN_ORDER_COREAUDIO),
        vlc_bitmap: AOUT_CHANS_7_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::MPEG_7_1_B,
        chans_order: Some(PI_VLC_CHAN_ORDER_AAC),
        vlc_bitmap: AOUT_CHANS_7_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::MPEG_7_1_C,
        chans_order: Some(PI_VLC_CHAN_ORDER_COREAUDIO),
        vlc_bitmap: AOUT_CHANS_7_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::EMAGIC_DEFAULT_7_1,
        chans_order: Some(PI_VLC_CHAN_ORDER_B),
        vlc_bitmap: AOUT_CHANS_7_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::ITU_2_1,
        chans_order: Some(PI_VLC_CHAN_ORDER_COREAUDIO),
        vlc_bitmap: AOUT_CHANS_3_0,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::ITU_2_2,
        chans_order: Some(PI_VLC_CHAN_ORDER_COREAUDIO),
        vlc_bitmap: AOUT_CHANS_4_0,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::DVD_4,
        chans_order: Some(PI_VLC_CHAN_ORDER_COREAUDIO),
        vlc_bitmap: AOUT_CHANS_2_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::DVD_5,
        chans_order: Some(PI_VLC_CHAN_ORDER_COREAUDIO),
        vlc_bitmap: AOUT_CHANS_3_1_BACK,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::DVD_6,
        chans_order: Some(PI_VLC_CHAN_ORDER_COREAUDIO),
        vlc_bitmap: AOUT_CHANS_4_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::DVD_10,
        chans_order: Some(PI_VLC_CHAN_ORDER_COREAUDIO),
        vlc_bitmap: AOUT_CHANS_3_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::DVD_11,
        chans_order: Some(PI_VLC_CHAN_ORDER_COREAUDIO),
        vlc_bitmap: AOUT_CHANS_4_1_BACK,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::DVD_18,
        chans_order: Some(PI_VLC_CHAN_ORDER_B),
        vlc_bitmap: AOUT_CHANS_5_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::AUDIO_UNIT_6_0,
        chans_order: Some(PI_VLC_CHAN_ORDER_B),
        vlc_bitmap: AOUT_CHANS_6_0_BACK,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::AUDIO_UNIT_7_0_FRONT,
        chans_order: Some(PI_VLC_CHAN_ORDER_B),
        vlc_bitmap: AOUT_CHANS_7_0,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::AAC_6_0,
        chans_order: Some(PI_VLC_CHAN_ORDER_AAC),
        vlc_bitmap: AOUT_CHANS_6_0_BACK,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::AAC_6_1,
        chans_order: Some(PI_VLC_CHAN_ORDER_AAC),
        vlc_bitmap: AOUT_CHANS_6_1_BACK,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::AAC_7_0,
        chans_order: Some(PI_VLC_CHAN_ORDER_AAC),
        vlc_bitmap: AOUT_CHANS_7_0,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::AAC_7_1_B,
        chans_order: Some(PI_VLC_CHAN_ORDER_AAC),
        vlc_bitmap: AOUT_CHANS_7_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::AAC_OCTAGONAL,
        chans_order: Some(PI_VLC_CHAN_ORDER_AAC),
        vlc_bitmap: AOUT_CHANS_8_0,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::AC3_1_0_1,
        chans_order: Some(PI_VLC_CHAN_ORDER_C),
        vlc_bitmap: AOUT_CHANS_1_0_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::AC3_3_0,
        chans_order: Some(PI_VLC_CHAN_ORDER_C),
        vlc_bitmap: AOUT_CHANS_3_0,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::AC3_3_1,
        chans_order: Some(PI_VLC_CHAN_ORDER_C),
        vlc_bitmap: AOUT_CHANS_4_0_BACK,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::AC3_3_0_1,
        chans_order: Some(PI_VLC_CHAN_ORDER_C),
        vlc_bitmap: AOUT_CHANS_3_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::AC3_2_1_1,
        chans_order: Some(PI_VLC_CHAN_ORDER_C),
        vlc_bitmap: AOUT_CHANS_3_1_BACK,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::AC3_3_1_1,
        chans_order: Some(PI_VLC_CHAN_ORDER_C),
        vlc_bitmap: AOUT_CHANS_4_1_BACK,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::EAC_6_0_A,
        chans_order: Some(PI_VLC_CHAN_ORDER_C),
        vlc_bitmap: AOUT_CHANS_6_0_BACK,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::EAC_7_0_A,
        chans_order: Some(PI_VLC_CHAN_ORDER_C),
        vlc_bitmap: AOUT_CHANS_7_0,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::EAC3_6_1_A,
        chans_order: Some(PI_VLC_CHAN_ORDER_EAC),
        vlc_bitmap: AOUT_CHANS_6_1_BACK,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::EAC3_7_1_B,
        chans_order: Some(PI_VLC_CHAN_ORDER_EAC),
        vlc_bitmap: AOUT_CHANS_7_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::DTS_3_1,
        chans_order: None,
        vlc_bitmap: AOUT_CHANS_3_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::DTS_4_1,
        chans_order: None,
        vlc_bitmap: AOUT_CHANS_4_1_BACK,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::DTS_6_0_A,
        chans_order: None,
        vlc_bitmap: AOUT_CHANS_6_0,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::DTS_6_0_C,
        chans_order: Some(PI_VLC_CHAN_ORDER_DTS_C),
        vlc_bitmap: AOUT_CHANS_6_0,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::DTS_6_1_A,
        chans_order: None,
        vlc_bitmap: AOUT_CHANS_6_1_MIDDLE,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::DTS_6_1_C,
        chans_order: Some(PI_VLC_CHAN_ORDER_DTS_C),
        vlc_bitmap: AOUT_CHANS_6_1_MIDDLE,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::DTS_7_0,
        chans_order: Some(PI_VLC_CHAN_ORDER_DTS),
        vlc_bitmap: AOUT_CHANS_7_0,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::DTS_7_1,
        chans_order: Some(PI_VLC_CHAN_ORDER_DTS),
        vlc_bitmap: AOUT_CHANS_7_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::DTS_8_0_B,
        chans_order: Some(PI_VLC_CHAN_ORDER_DTS),
        vlc_bitmap: AOUT_CHANS_8_0,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::WAVE_4_0_B,
        chans_order: Some(PI_VLC_CHAN_ORDER_B),
        vlc_bitmap: AOUT_CHANS_4_0_MIDDLE,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::WAVE_5_0_B,
        chans_order: Some(PI_VLC_CHAN_ORDER_B),
        vlc_bitmap: AOUT_CHANS_5_0_MIDDLE,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::WAVE_5_1_B,
        chans_order: Some(PI_VLC_CHAN_ORDER_B),
        vlc_bitmap: AOUT_CHANS_5_1_MIDDLE,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::WAVE_7_1,
        chans_order: Some(PI_VLC_CHAN_ORDER_COREAUDIO),
        vlc_bitmap: AOUT_CHANS_7_1,
    },
    CoreAudioTableEntry {
        layout: CoreAudioLayout::ATMOS_5_1_2,
        chans_order: Some(PI_VLC_CHAN_ORDER_ATMOS),
        vlc_bitmap: AOUT_CHANS_7_1,
    },
];

/// Output of translating a CoreAudio channel layout or bitmap to VLC channel state.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CoreAudioVlcMapping {
    pub bitmap: VlcChannelMask,
    pub channels: u8,
    pub chans_order: Option<&'static [u32]>,
}

/// Convert a CoreAudio bitmap layout to a VLC channel mask and channel order
/// (`CoreAudio_Bitmap_to_vlc_bitmap`).
///
/// Mirrors upstream behavior: checks for conflicting double mappings or
/// exceeding `AOUT_CHAN_MAX` channels and returns `VlcError::Generic` on failure.
pub fn coreaudio_bitmap_to_vlc_bitmap(c: &CoreAudioLayoutDesc) -> VlcResult<CoreAudioVlcMapping> {
    let mut mapping: VlcChannelMask = 0;
    let channels: u8 = 0;
    for entry in COREAUDIO_BITMAP_MAPPING {
        if (entry.bitmap & c.channels_bitmap) != 0 {
            if (entry.vlc_bitmap & mapping) != 0 || channels >= AOUT_CHAN_MAX {
                return Err(VlcError::Generic(
                    "double mapping or unsupported number of CoreAudio bitmap channels".into(),
                ));
            }
            mapping |= entry.vlc_bitmap;
        }
    }
    Ok(CoreAudioVlcMapping {
        bitmap: mapping,
        channels,
        chans_order: Some(PI_VLC_CHAN_ORDER_COREAUDIO),
    })
}

/// Look up a `CoreAudioLayout` in `COREAUDIO_LAYOUT_MAPPING`.
pub fn lookup_coreaudio_layout(layout: CoreAudioLayout) -> Option<&'static CoreAudioTableEntry> {
    COREAUDIO_LAYOUT_MAPPING
        .iter()
        .find(|entry| entry.layout == layout)
}

/// Convert a CoreAudio layout description to a VLC channel mask, channel count,
/// and channel order (`CoreAudio_Layout_to_vlc`).
pub fn coreaudio_layout_to_vlc(c: &CoreAudioLayoutDesc) -> VlcResult<CoreAudioVlcMapping> {
    if c.channels_layout_tag == CoreAudioLayout::BITMAP {
        return coreaudio_bitmap_to_vlc_bitmap(c);
    }

    if let Some(entry) = lookup_coreaudio_layout(c.channels_layout_tag) {
        return Ok(CoreAudioVlcMapping {
            bitmap: entry.vlc_bitmap,
            channels: c.channels_layout_tag.encoded_channels(),
            chans_order: entry.chans_order,
        });
    }

    Ok(CoreAudioVlcMapping::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_tag_constants_and_aliases() {
        assert_eq!(CoreAudioLayout::DESC.to_u32(), 0);
        assert_eq!(CoreAudioLayout::BITMAP.to_u32(), 1 << 16);
        assert_eq!(CoreAudioLayout::UNKNOWN.to_u32(), 0xFFFF_0000);
        assert_eq!(CoreAudioLayout::MPEG_1_0, CoreAudioLayout::MONO);
        assert_eq!(CoreAudioLayout::MPEG_2_0, CoreAudioLayout::STEREO);
        assert_eq!(CoreAudioLayout::ITU_3_2_1, CoreAudioLayout::MPEG_5_1_A);
        assert_eq!(CoreAudioLayout::MPEG_5_1_A.encoded_channels(), 6);
        assert_eq!(CoreAudioLayout::ATMOS_9_1_6.encoded_channels(), 16);
    }

    #[test]
    fn bitmap_mapping_valid_and_double_mapping_rejection() {
        let mut desc = CoreAudioLayoutDesc {
            channels_layout_tag: CoreAudioLayout::BITMAP,
            channels_bitmap: COREAUDIO_BITMAP_LEFT
                | COREAUDIO_BITMAP_RIGHT
                | COREAUDIO_BITMAP_CENTER
                | COREAUDIO_BITMAP_LFESCREEN
                | COREAUDIO_BITMAP_LEFTSURROUND
                | COREAUDIO_BITMAP_RIGHTSURROUND,
            descriptions: Vec::new(),
        };

        let mapped = coreaudio_layout_to_vlc(&desc).expect("valid 5.1 bitmap should succeed");
        assert_eq!(mapped.bitmap, AOUT_CHANS_5_1);
        assert_eq!(mapped.chans_order, Some(PI_VLC_CHAN_ORDER_COREAUDIO));

        // LEFT and LEFTCENTER both map to AOUT_CHAN_LEFT -> double mapping error.
        desc.channels_bitmap = COREAUDIO_BITMAP_LEFT | COREAUDIO_BITMAP_LEFTCENTER;
        assert!(matches!(
            coreaudio_bitmap_to_vlc_bitmap(&desc),
            Err(VlcError::Generic(_))
        ));
    }

    #[test]
    fn layout_to_vlc_known_and_unknown_tags() {
        let mpeg51 = CoreAudioLayoutDesc {
            channels_layout_tag: CoreAudioLayout::MPEG_5_1_B,
            channels_bitmap: 0,
            descriptions: Vec::new(),
        };
        let res = coreaudio_layout_to_vlc(&mpeg51).unwrap();
        assert_eq!(res.bitmap, AOUT_CHANS_5_1);
        assert_eq!(res.channels, 6);
        assert_eq!(res.chans_order, Some(PI_VLC_CHAN_ORDER_B));

        let atmos = CoreAudioLayoutDesc {
            channels_layout_tag: CoreAudioLayout::ATMOS_5_1_2,
            channels_bitmap: 0,
            descriptions: Vec::new(),
        };
        let atmos_res = coreaudio_layout_to_vlc(&atmos).unwrap();
        assert_eq!(atmos_res.bitmap, AOUT_CHANS_7_1);
        assert_eq!(atmos_res.channels, 8);
        assert_eq!(atmos_res.chans_order, Some(PI_VLC_CHAN_ORDER_ATMOS));

        let unknown = CoreAudioLayoutDesc {
            channels_layout_tag: CoreAudioLayout::UNKNOWN,
            channels_bitmap: 0,
            descriptions: Vec::new(),
        };
        let unk_res = coreaudio_layout_to_vlc(&unknown).unwrap();
        assert_eq!(unk_res, CoreAudioVlcMapping::default());
    }

    #[test]
    fn layout_desc_clean_clears_descriptions() {
        let mut desc = CoreAudioLayoutDesc {
            channels_layout_tag: CoreAudioLayout::DESC,
            channels_bitmap: 0,
            descriptions: vec![CoreAudioChannelDescription {
                channel_label: 1,
                channel_flags: 0,
                coordinates: [0.0, 1.0, 0.0],
            }],
        };
        assert_eq!(desc.description_count(), 1);
        desc.clean();
        assert_eq!(desc.description_count(), 0);
    }
}
