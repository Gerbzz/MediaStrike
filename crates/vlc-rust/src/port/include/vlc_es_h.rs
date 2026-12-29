//! Pure-Rust port of `videolan/vlc` `include/vlc_es.h` (Elementary stream formats descriptions).
//!
//! Upstream source: `videolan/vlc` `include/vlc_es.h` (and associated inline/core helpers
//! from `src/misc/es_format.c`, `include/vlc_viewpoint.h`, `include/vlc_replay_gain.h`).
//!
//! Copyright (C) 1999-2012 VLC authors and VideoLAN
//! Licensed under LGPL-2.1-or-later (compatible with GPL-2.0-or-later).

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Maximum number of entries in a [`VideoPalette`].
pub const VIDEO_PALETTE_COLORS_MAX: usize = 256;

/// Number of CLUT palette entries in [`SpuFormat`].
pub const VIDEO_PALETTE_CLUT_COUNT: usize = 16;

/// Video palette data (`video_palette_t`).
///
/// Each entry holds 4-byte RGBA/YUVA color components.
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct VideoPalette {
    /// Number of in-use palette entries (`<= VIDEO_PALETTE_COLORS_MAX`).
    pub entries: usize,
    /// 4-byte RGBA/YUVA palette table.
    pub palette: [[u8; 4]; VIDEO_PALETTE_COLORS_MAX],
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            entries: 0,
            palette: [[0u8; 4]; VIDEO_PALETTE_COLORS_MAX],
        }
    }
}

/// Audio channel type (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum AudioChannelType {
    #[default]
    Bitmap = 0,
    Ambisonics = 1,
}

/// Bit or bitfield from `AOUT_CHAN_*` / `AOUT_CHANS_*` values (`vlc_channel_mask`).
pub type VlcChannelMask = u16;

// Audio channel bit flags with their ECMA-407 / IEC 62574 names.
pub const AOUT_CHAN_FRONT_CENTER: VlcChannelMask = 1 << 0; // C - FC
pub const AOUT_CHAN_FRONT_LEFT: VlcChannelMask = 1 << 1; // L - FL
pub const AOUT_CHAN_FRONT_RIGHT: VlcChannelMask = 1 << 2; // R - FR
pub const AOUT_CHAN_FRONT_LEFT_CENTER: VlcChannelMask = 1 << 3; // Lc - FLc
pub const AOUT_CHAN_REARCENTER: VlcChannelMask = 1 << 4; // Cs - BC
pub const AOUT_CHAN_REARLEFT: VlcChannelMask = 1 << 5; // Ls - LS
pub const AOUT_CHAN_REARRIGHT: VlcChannelMask = 1 << 6; // Rs - RS
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: VlcChannelMask = 1 << 7; // Rc - FRc
pub const AOUT_CHAN_SIDE_LEFT: VlcChannelMask = 1 << 8; // Lss - SiL - SL
pub const AOUT_CHAN_SIDE_RIGHT: VlcChannelMask = 1 << 9; // Rss - SiR - SR
pub const AOUT_CHAN_TOP_CENTER: VlcChannelMask = 1 << 10; // Ts - TpC
pub const AOUT_CHAN_TOP_FRONT_CENTER: VlcChannelMask = 1 << 11; // Cv - TpFC
pub const AOUT_CHAN_FRONT_LFE_LEFT: VlcChannelMask = 1 << 12; // LFE - LFE1
pub const AOUT_CHAN_TOP_FRONT_LEFT: VlcChannelMask = 1 << 13; // Lv - TpFL
pub const AOUT_CHAN_TOP_FRONT_RIGHT: VlcChannelMask = 1 << 14; // Rv - TpFR

pub const AOUT_CHAN_LEFT: VlcChannelMask = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: VlcChannelMask = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: VlcChannelMask = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: VlcChannelMask = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: VlcChannelMask = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: VlcChannelMask = AOUT_CHAN_FRONT_LFE_LEFT;

pub const AOUT_CHANS_MONO: VlcChannelMask = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: VlcChannelMask = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: VlcChannelMask = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_CENTER: VlcChannelMask = AOUT_CHAN_CENTER | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_FRONT_CENTER: VlcChannelMask =
    AOUT_CHAN_FRONT_LEFT_CENTER | AOUT_CHAN_FRONT_RIGHT_CENTER;

pub const AOUT_CHANS_1_0_1: VlcChannelMask = AOUT_CHAN_CENTER | AOUT_CHAN_LFE;

pub const AOUT_CHANS_2_0: VlcChannelMask = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_STEREO: VlcChannelMask = AOUT_CHANS_2_0;
pub const AOUT_CHANS_2_1: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_LFE;
pub const AOUT_CHANS_3_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_3_1: VlcChannelMask = AOUT_CHANS_3_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_4_1: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: VlcChannelMask = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_7_0: VlcChannelMask = AOUT_CHANS_6_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_7_1: VlcChannelMask = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_8_0: VlcChannelMask = AOUT_CHANS_7_0 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_8_1: VlcChannelMask = AOUT_CHANS_7_1 | AOUT_CHAN_REARCENTER;

pub const AOUT_CHANS_4_0_MIDDLE: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_4_1_MIDDLE: VlcChannelMask = AOUT_CHANS_4_0_MIDDLE | AOUT_CHAN_LFE;
pub const AOUT_CHANS_5_0_MIDDLE: VlcChannelMask = AOUT_CHANS_4_0_MIDDLE | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1_MIDDLE: VlcChannelMask = AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_1_MIDDLE: VlcChannelMask =
    AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_REARCENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_0_FRONT: VlcChannelMask = AOUT_CHANS_4_0_MIDDLE | AOUT_CHANS_FRONT_CENTER;
pub const AOUT_CHANS_6_1_FRONT: VlcChannelMask = AOUT_CHANS_6_0_FRONT | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_0_FRONT: VlcChannelMask = AOUT_CHANS_5_0_MIDDLE | AOUT_CHANS_FRONT_CENTER;
pub const AOUT_CHANS_3_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_3_1_BACK: VlcChannelMask = AOUT_CHANS_2_1 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_4_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_4_1_BACK: VlcChannelMask = AOUT_CHANS_3_1 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_6_0_BACK: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_6_1_BACK: VlcChannelMask = AOUT_CHANS_5_1 | AOUT_CHAN_REARCENTER;

/// Maximum number of mapped channels (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 15;

/// Maximum number of unmapped channels (`INPUT_CHAN_MAX`).
pub const INPUT_CHAN_MAX: usize = 64;

/// Default VLC channel layout for a given channel count (`vlc_chan_maps`).
pub const VLC_CHAN_MAPS: [VlcChannelMask; 10] = [
    0,
    AOUT_CHANS_MONO,
    AOUT_CHANS_2_0,
    AOUT_CHANS_3_0,
    AOUT_CHANS_4_0,
    AOUT_CHANS_5_0,
    AOUT_CHANS_5_1,
    AOUT_CHANS_7_0,
    AOUT_CHANS_7_1,
    AOUT_CHANS_8_1,
];

// Values available for `AudioFormat::chan_mode`.
pub const AOUT_CHANMODE_DUALMONO: u16 = 0x1;
pub const AOUT_CHANMODE_DOLBYSTEREO: u16 = 0x2;
pub const AOUT_CHANMODE_BINAURAL: u16 = 0x4;
pub const AOUT_CHANMODE_KARAOKE: u16 = 0x8;

/// Audio format description (`audio_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    /// Audio format fourcc (`i_format`).
    pub format: VlcFourcc,
    /// Audio sample rate in Hz (`i_rate`).
    pub rate: u32,
    /// Physical channels configuration mask (`i_physical_channels`).
    pub physical_channels: VlcChannelMask,
    /// Channel mode flags (`i_chan_mode`).
    pub chan_mode: u16,
    /// Channel type (`channel_type`).
    pub channel_type: AudioChannelType,
    /// Bytes used by one compressed frame (`i_bytes_per_frame`).
    pub bytes_per_frame: u32,
    /// Number of sample frames contained in one compressed frame (`i_frame_length`).
    pub frame_length: u32,
    /// Bits per sample (`i_bitspersample`).
    pub bits_per_sample: u32,
    /// Block alignment (`i_blockalign`).
    pub block_align: u32,
    /// Number of channels (`i_channels`, `<= 32` for mapped/standard audio).
    pub channels: u8,
}

/// Replay Gain index for track values (`AUDIO_REPLAY_GAIN_TRACK`).
pub const AUDIO_REPLAY_GAIN_TRACK: usize = 0;
/// Replay Gain index for album values (`AUDIO_REPLAY_GAIN_ALBUM`).
pub const AUDIO_REPLAY_GAIN_ALBUM: usize = 1;
/// Number of Replay Gain value slots (`AUDIO_REPLAY_GAIN_MAX`).
pub const AUDIO_REPLAY_GAIN_MAX: usize = 2;

/// Audio replay gain metadata (`audio_replay_gain_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct AudioReplayGain {
    pub has_reference_loudness: bool,
    pub reference_loudness: f32,
    pub has_gain: [bool; AUDIO_REPLAY_GAIN_MAX],
    pub gain: [f32; AUDIO_REPLAY_GAIN_MAX],
    pub has_peak: [bool; AUDIO_REPLAY_GAIN_MAX],
    pub peak: [f32; AUDIO_REPLAY_GAIN_MAX],
}

impl AudioReplayGain {
    /// Merge unset replay gain values from `src` into `self` (`replay_gain_Merge`).
    pub fn merge(&mut self, src: &Self) {
        if !self.has_reference_loudness && src.has_reference_loudness {
            self.has_reference_loudness = true;
            self.reference_loudness = src.reference_loudness;
        }
        for i in 0..AUDIO_REPLAY_GAIN_MAX {
            if !self.has_gain[i] && src.has_gain[i] {
                self.has_gain[i] = true;
                self.gain[i] = src.gain[i];
            }
            if !self.has_peak[i] && src.has_peak[i] {
                self.has_peak[i] = true;
                self.peak[i] = src.peak[i];
            }
        }
    }

    /// Returns `true` if `self` and `other` differ (`replay_gain_Compare`).
    pub fn differs_from(&self, other: &Self) -> bool {
        if self.has_reference_loudness != other.has_reference_loudness
            || (self.has_reference_loudness
                && self.reference_loudness != other.reference_loudness)
        {
            return true;
        }
        for i in 0..AUDIO_REPLAY_GAIN_MAX {
            if self.has_gain[i] != other.has_gain[i] || self.has_peak[i] != other.has_peak[i] {
                return true;
            }
            if (self.has_gain[i] && self.gain[i] != other.gain[i])
                || (self.has_peak[i] && self.peak[i] != other.peak[i])
            {
                return true;
            }
        }
        false
    }

    /// Reset all replay gain fields (`replay_gain_Reset`).
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    /// Top line represents top, left column left (`ORIENT_NORMAL`).
    #[default]
    TopLeft = 0,
    /// Flipped horizontally (`ORIENT_HFLIPPED`).
    TopRight = 1,
    /// Flipped vertically (`ORIENT_VFLIPPED`).
    BottomLeft = 2,
    /// Rotated 180 degrees (`ORIENT_ROTATED_180`).
    BottomRight = 3,
    /// Transposed (`ORIENT_TRANSPOSED`).
    LeftTop = 4,
    /// Rotated 90 degrees anti-clockwise (`ORIENT_ROTATED_270`).
    LeftBottom = 5,
    /// Rotated 90 degrees clockwise (`ORIENT_ROTATED_90`).
    RightTop = 6,
    /// Anti-transposed (`ORIENT_ANTI_TRANSPOSED`).
    RightBottom = 7,
}

pub const ORIENT_MAX: usize = VideoOrientation::RightBottom as usize;

impl VideoOrientation {
    pub const NORMAL: Self = Self::TopLeft;
    pub const TRANSPOSED: Self = Self::LeftTop;
    pub const ANTI_TRANSPOSED: Self = Self::RightBottom;
    pub const HFLIPPED: Self = Self::TopRight;
    pub const VFLIPPED: Self = Self::BottomLeft;
    pub const ROTATED_180: Self = Self::BottomRight;
    pub const ROTATED_270: Self = Self::LeftBottom;
    pub const ROTATED_90: Self = Self::RightTop;

    /// Convert raw integer (`0..=7`) to `VideoOrientation`.
    pub const fn from_raw(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::TopLeft),
            1 => Some(Self::TopRight),
            2 => Some(Self::BottomLeft),
            3 => Some(Self::BottomRight),
            4 => Some(Self::LeftTop),
            5 => Some(Self::LeftBottom),
            6 => Some(Self::RightTop),
            7 => Some(Self::RightBottom),
            _ => None,
        }
    }

    /// Convert EXIF orientation (`1..=8`) to [`VideoOrientation`] (`ORIENT_FROM_EXIF`).
    pub const fn from_exif(exif: u8) -> Option<Self> {
        if exif < 1 || exif > 8 {
            return None;
        }
        let raw = ((0x5764_2310u32 >> (4 * (exif as u32 - 1))) & 7) as u8;
        Self::from_raw(raw)
    }

    /// Convert [`VideoOrientation`] to EXIF orientation (`ORIENT_TO_EXIF`).
    pub const fn to_exif(self) -> u8 {
        ((0x7685_3421u32 >> (4 * (self as u32))) & 15) as u8
    }

    /// Returns `true` if the orientation is mirrored (`ORIENT_IS_MIRROR`).
    pub const fn is_mirror(self) -> bool {
        ((self as u8).count_ones() & 1) != 0
    }

    /// Returns `true` if the orientation swaps dimensions (`ORIENT_IS_SWAP`).
    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }

    /// Applies horizontal flip to an orientation (`ORIENT_HFLIP`).
    pub const fn hflip(self) -> Self {
        match Self::from_raw((self as u8) ^ 1) {
            Some(o) => o,
            None => Self::TopLeft,
        }
    }

    /// Applies vertical flip to an orientation (`ORIENT_VFLIP`).
    pub const fn vflip(self) -> Self {
        match Self::from_raw((self as u8) ^ 2) {
            Some(o) => o,
            None => Self::TopLeft,
        }
    }

    /// Applies 180-degree rotation to an orientation (`ORIENT_ROTATE_180`).
    pub const fn rotate_180(self) -> Self {
        match Self::from_raw((self as u8) ^ 3) {
            Some(o) => o,
            None => Self::TopLeft,
        }
    }

    /// Returns the human-readable orientation name matching `video_format_Print`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TopLeft => "normal",
            Self::TopRight => "hflip",
            Self::BottomLeft => "vflip",
            Self::BottomRight => "180",
            Self::LeftTop => "transposed",
            Self::LeftBottom => "270",
            Self::RightTop => "90",
            Self::RightBottom => "antitransposed",
        }
    }
}

/// Default field-of-view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;
/// Maximum field-of-view in degrees (`FIELD_OF_VIEW_DEGREES_MAX`).
pub const FIELD_OF_VIEW_DEGREES_MAX: f32 = 150.0;
/// Minimum field-of-view in degrees (`FIELD_OF_VIEW_DEGREES_MIN`).
pub const FIELD_OF_VIEW_DEGREES_MIN: f32 = 20.0;

/// Viewpoint pose (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    /// Yaw in degrees.
    pub yaw: f32,
    /// Pitch in degrees.
    pub pitch: f32,
    /// Roll in degrees.
    pub roll: f32,
    /// Field of view in degrees.
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcViewpoint {
    /// Initialize a viewpoint with zero rotation and default FOV (`vlc_viewpoint_init`).
    pub const fn new() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }

    /// Populate Euler angles on a viewpoint (`vlc_viewpoint_from_euler`).
    pub fn from_euler(&mut self, yaw: f32, pitch: f32, roll: f32) {
        self.yaw = yaw;
        self.pitch = pitch;
        self.roll = roll;
    }

    /// Initialize viewpoint angles from a [`VideoOrientation`] (`vlc_viewpoint_from_orientation`).
    pub fn from_orientation(orient: VideoOrientation) -> Self {
        let mut vp = Self::new();
        vlc_viewpoint_from_orientation(&mut vp, orient);
        vp
    }
}

/// Set viewpoint Euler angles from a [`VideoOrientation`] (`vlc_viewpoint_from_orientation`).
pub fn vlc_viewpoint_from_orientation(vp: &mut VlcViewpoint, orient: VideoOrientation) {
    match orient {
        VideoOrientation::TopLeft | VideoOrientation::TopRight => {
            vp.from_euler(0.0, 0.0, 0.0);
        }
        VideoOrientation::RightTop | VideoOrientation::RightBottom => {
            vp.from_euler(0.0, 0.0, -90.0);
        }
        VideoOrientation::BottomRight | VideoOrientation::BottomLeft => {
            vp.from_euler(0.0, 0.0, -180.0);
        }
        VideoOrientation::LeftBottom | VideoOrientation::LeftTop => {
            vp.from_euler(0.0, 0.0, -270.0);
        }
    }
}

/// Video transform operation (`video_transform_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoTransform {
    #[default]
    Identity = VideoOrientation::TopLeft as u8,
    HFlip = VideoOrientation::TopRight as u8,
    VFlip = VideoOrientation::BottomLeft as u8,
    R180 = VideoOrientation::BottomRight as u8,
    Transpose = VideoOrientation::LeftTop as u8,
    R270 = VideoOrientation::LeftBottom as u8,
    R90 = VideoOrientation::RightTop as u8,
    AntiTranspose = VideoOrientation::RightBottom as u8,
}

impl VideoTransform {
    /// Returns the inverse transform (`transform_Inverse`).
    pub const fn inverse(self) -> Self {
        match self {
            Self::R90 => Self::R270,
            Self::R270 => Self::R90,
            other => other,
        }
    }

    const fn from_orientation(orient: VideoOrientation) -> Self {
        match orient {
            VideoOrientation::TopLeft => Self::Identity,
            VideoOrientation::TopRight => Self::HFlip,
            VideoOrientation::BottomLeft => Self::VFlip,
            VideoOrientation::BottomRight => Self::R180,
            VideoOrientation::LeftTop => Self::Transpose,
            VideoOrientation::LeftBottom => Self::R270,
            VideoOrientation::RightTop => Self::R90,
            VideoOrientation::RightBottom => Self::AntiTranspose,
        }
    }

    const fn to_basic_ops(self) -> (u32, bool) {
        let hflip = ((self as u8).count_ones() & 1) != 0;
        let angle = match self {
            Self::R90 | Self::Transpose => 90,
            Self::R180 | Self::VFlip => 180,
            Self::R270 | Self::AntiTranspose => 270,
            Self::HFlip | Self::Identity => 0,
        };
        (angle, hflip)
    }

    const fn from_basic_ops(angle: u32, hflip: bool) -> Self {
        match angle {
            90 => {
                if hflip {
                    Self::Transpose
                } else {
                    Self::R90
                }
            }
            180 => {
                if hflip {
                    Self::VFlip
                } else {
                    Self::R180
                }
            }
            270 => {
                if hflip {
                    Self::AntiTranspose
                } else {
                    Self::R270
                }
            }
            _ => {
                if hflip {
                    Self::HFlip
                } else {
                    Self::Identity
                }
            }
        }
    }
}

/// Inverse of `transform` (`transform_Inverse`).
pub const fn transform_inverse(transform: VideoTransform) -> VideoTransform {
    transform.inverse()
}

/// Stereoscopic multiview mode (`video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoMultiviewMode {
    /// No stereoscopy: 2D picture.
    #[default]
    Mode2D = 0,
    /// Side-by-side with left eye first.
    StereoSbs = 1,
    /// Top-bottom with left eye first.
    StereoTb = 2,
    /// Row sequential with left eye first.
    StereoRow = 3,
    /// Column sequential with left eye first.
    StereoCol = 4,
    /// Frame sequential with left eye first.
    StereoFrame = 5,
    /// Checkerboard pattern with left eye first.
    StereoCheckerboard = 6,
}

pub const MULTIVIEW_STEREO_MAX: VideoMultiviewMode = VideoMultiviewMode::StereoCheckerboard;

/// Video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular = 0,
    Equirectangular = 1,
    CubemapLayoutStandard = 0x100,
}

/// Video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoColorPrimaries {
    #[default]
    Undef = 0,
    Bt601_525 = 1,
    Bt601_625 = 2,
    Bt709 = 3,
    Bt2020 = 4,
    DciP3 = 5,
    Fcc1953 = 6,
}

impl VideoColorPrimaries {
    pub const SRGB: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt601_525;
    pub const SMPTE_240: Self = Self::Bt601_525;
    pub const SMPTE_RP145: Self = Self::Bt601_525;
    pub const EBU_3213: Self = Self::Bt601_625;
    pub const BT470_BG: Self = Self::Bt601_625;
    pub const BT470_M: Self = Self::Fcc1953;
    pub const MAX: Self = Self::Fcc1953;
}

/// Video transfer functions (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoTransferFunc {
    #[default]
    Undef = 0,
    Linear = 1,
    /// Gamma 2.2
    Srgb = 2,
    Bt470Bg = 3,
    Bt470M = 4,
    Bt709 = 5,
    SmpteSt2084 = 6,
    Smpte240 = 7,
    Hlg = 8,
}

impl VideoTransferFunc {
    pub const BT2020: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt709;
    pub const SMPTE_274: Self = Self::Bt709;
    pub const SMPTE_293: Self = Self::Bt709;
    pub const SMPTE_296: Self = Self::Bt709;
    pub const ARIB_B67: Self = Self::Hlg;
    pub const MAX: Self = Self::Hlg;
}

/// Video YCbCr color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoColorSpace {
    #[default]
    Undef = 0,
    Bt601 = 1,
    Bt709 = 2,
    Bt2020 = 3,
}

impl VideoColorSpace {
    pub const SRGB: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt601;
    pub const SMPTE_240: Self = Self::Bt601;
    pub const MAX: Self = Self::Bt2020;
}

/// Video chroma sample location (`video_chroma_location_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoChromaLocation {
    #[default]
    Undef = 0,
    /// Most common in MPEG-2 Video, H.264/265
    Left = 1,
    /// Most common in MPEG-1 Video, JPEG
    Center = 2,
    TopLeft = 3,
    TopCenter = 4,
    BottomLeft = 5,
    BottomCenter = 6,
}

impl VideoChromaLocation {
    pub const MAX: Self = Self::BottomCenter;
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoColorRange {
    #[default]
    Undef = 0,
    Full = 1,
    Limited = 2,
}

impl VideoColorRange {
    pub const STUDIO: Self = Self::Limited;
    pub const MAX: Self = Self::Limited;
}

/// SMPTE ST 2086 mastering display color volume metadata.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MasteringDisplay {
    /// G, B, R / x, y primaries.
    pub primaries: [u16; 6],
    /// White point x, y.
    pub white_point: [u16; 2],
    pub max_luminance: u32,
    pub min_luminance: u32,
}

/// CTA-861.3 content light level metadata.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ContentLightLevel {
    /// Max content light level (`MaxCLL`).
    pub max_cll: u16,
    /// Max frame average light level (`MaxFALL`).
    pub max_fall: u16,
}

/// Dolby Vision configuration metadata.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DolbyVisionConfig {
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

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoFormat {
    /// Picture chroma (`i_chroma`).
    pub chroma: VlcFourcc,
    /// Picture width (`i_width`).
    pub width: u32,
    /// Picture height (`i_height`).
    pub height: u32,
    /// Start X offset of visible area (`i_x_offset`).
    pub x_offset: u32,
    /// Start Y offset of visible area (`i_y_offset`).
    pub y_offset: u32,
    /// Width of visible area (`i_visible_width`).
    pub visible_width: u32,
    /// Height of visible area (`i_visible_height`).
    pub visible_height: u32,
    /// Sample/pixel aspect ratio numerator (`i_sar_num`).
    pub sar_num: u32,
    /// Sample/pixel aspect ratio denominator (`i_sar_den`).
    pub sar_den: u32,
    /// Frame rate numerator (`i_frame_rate`).
    pub frame_rate: u32,
    /// Frame rate denominator (`i_frame_rate_base`).
    pub frame_rate_base: u32,
    /// Optional video palette (`p_palette`).
    pub palette: Option<Box<VideoPalette>>,
    /// Picture orientation (`orientation`).
    pub orientation: VideoOrientation,
    /// Color primaries (`primaries`).
    pub primaries: VideoColorPrimaries,
    /// Transfer function (`transfer`).
    pub transfer: VideoTransferFunc,
    /// YCbCr color space (`space`).
    pub space: VideoColorSpace,
    /// Full (0-255) vs limited (16-235) color range (`color_range`).
    pub color_range: VideoColorRange,
    /// YCbCr chroma location (`chroma_location`).
    pub chroma_location: VideoChromaLocation,
    /// Multiview mode: 2D or stereoscopic 3D (`multiview_mode`).
    pub multiview_mode: VideoMultiviewMode,
    /// Multiview right-eye-first flag (`b_multiview_right_eye_first`).
    pub multiview_right_eye_first: bool,
    /// Projection mode (`projection_mode`).
    pub projection_mode: VideoProjectionMode,
    /// Viewpoint pose (`pose`).
    pub pose: VlcViewpoint,
    /// Mastering display color volume (`mastering`).
    pub mastering: MasteringDisplay,
    /// Content light level (`lighting`).
    pub lighting: ContentLightLevel,
    /// Dolby Vision configuration (`dovi`).
    pub dovi: DolbyVisionConfig,
    /// Cubemap face padding in pixels (`i_cubemap_padding`).
    pub cubemap_padding: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self::init(VlcFourcc(0))
    }
}

/// Reduce `num / den` into `u32` numerator and denominator bounded by `max` (`vlc_ureduce`).
///
/// Returns `true` if the reduction was exact, `false` if continued-fraction
/// approximation or saturation was required.
pub fn vlc_ureduce(mut num: u64, mut den: u64, mut max: u64) -> (u32, u32, bool) {
    if den == 0 {
        return (0, 1, true);
    }

    let mut gcd = num;
    let mut b = den;
    while b != 0 {
        let r = gcd % b;
        gcd = b;
        b = r;
    }
    num /= gcd;
    den /= gcd;

    let u32_max = u32::MAX as u64;
    if max == 0 || max > u32_max {
        max = u32_max;
    }

    let mut exact = true;
    if num > max || den > max {
        let (mut a0_n, mut a0_d) = (0u64, 1u64);
        let (mut a1_n, mut a1_d) = (1u64, 0u64);
        exact = false;

        loop {
            let x = num / den;
            if x > max {
                break;
            }
            let Some(a2_n) = x.checked_mul(a1_n).and_then(|v| v.checked_add(a0_n)) else {
                break;
            };
            let Some(a2_d) = x.checked_mul(a1_d).and_then(|v| v.checked_add(a0_d)) else {
                break;
            };
            if a2_n > max || a2_d > max {
                break;
            }

            num %= den;
            a0_n = a1_n;
            a0_d = a1_d;
            a1_n = a2_n;
            a1_d = a2_d;
            if num == 0 {
                break;
            }
            std::mem::swap(&mut num, &mut den);
        }

        num = a1_n;
        den = a1_d;
        if den == 0 {
            num = max;
            den = 1;
        }
    }

    (num as u32, den as u32, exact)
}

/// Returns `true` if `fcc` is a recognized YUV fourcc (`vlc_fourcc_IsYUV`).
pub const fn is_yuv_fourcc(fcc: VlcFourcc) -> bool {
    matches!(
        &fcc.to_bytes(),
        b"I444"
            | b"I49L"
            | b"I49B"
            | b"I4AL"
            | b"I4AB"
            | b"I4CL"
            | b"I4CB"
            | b"I4FL"
            | b"I4FB"
            | b"I420"
            | b"YV12"
            | b"IYUV"
            | b"I422"
            | b"I440"
            | b"I411"
            | b"I410"
            | b"YVU9"
            | b"I40L"
            | b"I40B"
            | b"I409"
            | b"I42L"
            | b"I42B"
            | b"I429"
            | b"I40C"
            | b"I40D"
            | b"I42C"
            | b"I42D"
            | b"I40E"
            | b"I40F"
            | b"J420"
            | b"J422"
            | b"J440"
            | b"J444"
            | b"YUVP"
            | b"YUVA"
            | b"I42A"
            | b"I40A"
            | b"YA0L"
            | b"YA0B"
            | b"YA2L"
            | b"YA2B"
            | b"NV12"
            | b"NV21"
            | b"NV16"
            | b"NV61"
            | b"NV24"
            | b"NV42"
            | b"P010"
            | b"P012"
            | b"P016"
            | b"P210"
            | b"P410"
            | b"yuv4"
            | b"UYVY"
            | b"VYUY"
            | b"YUY2"
            | b"yuv2"
            | b"YVYU"
            | b"Y211"
            | b"cyuv"
            | b"v210"
            | b"v308"
            | b"v408"
            | b"v410"
            | b"r420"
            | b"Y210"
            | b"Y212"
            | b"Y410"
            | b"Y412"
            | b"VUYA"
            | b"VUYX"
    )
}

impl VideoFormat {
    /// Initialize a [`VideoFormat`] with `chroma` and default pose (`video_format_Init`).
    pub fn init(chroma: VlcFourcc) -> Self {
        Self {
            chroma,
            width: 0,
            height: 0,
            x_offset: 0,
            y_offset: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 0,
            sar_den: 0,
            frame_rate: 0,
            frame_rate_base: 0,
            palette: None,
            orientation: VideoOrientation::TopLeft,
            primaries: VideoColorPrimaries::Undef,
            transfer: VideoTransferFunc::Undef,
            space: VideoColorSpace::Undef,
            color_range: VideoColorRange::Undef,
            chroma_location: VideoChromaLocation::Undef,
            multiview_mode: VideoMultiviewMode::Mode2D,
            multiview_right_eye_first: false,
            projection_mode: VideoProjectionMode::Rectangular,
            pose: VlcViewpoint::new(),
            mastering: MasteringDisplay::default(),
            lighting: ContentLightLevel::default(),
            dovi: DolbyVisionConfig::default(),
            cubemap_padding: 0,
        }
    }

    /// Deep copy including palette (`video_format_Copy`).
    pub fn copy_to(&self, dst: &mut Self) {
        *dst = self.clone();
    }

    /// Infer undefined colorimetry fields from resolution and chroma (`video_format_AdjustColorSpace`).
    pub fn adjust_color_space(&mut self) {
        if self.primaries == VideoColorPrimaries::Undef {
            if self.visible_height > 576 {
                self.primaries = VideoColorPrimaries::Bt709;
            } else if self.visible_height > 525 {
                self.primaries = VideoColorPrimaries::Bt601_625;
            } else {
                self.primaries = VideoColorPrimaries::Bt601_525;
            }
        }

        if self.transfer == VideoTransferFunc::Undef {
            if self.visible_height > 576 {
                self.transfer = VideoTransferFunc::Bt709;
            } else {
                self.transfer = VideoTransferFunc::Srgb;
            }
        }

        if self.space == VideoColorSpace::Undef {
            if self.visible_height > 576 {
                self.space = VideoColorSpace::Bt709;
            } else {
                self.space = VideoColorSpace::Bt601;
            }
        }

        if self.color_range == VideoColorRange::Undef {
            if is_yuv_fourcc(self.chroma) {
                self.color_range = VideoColorRange::Limited;
            } else {
                self.color_range = VideoColorRange::Full;
            }
        }
    }

    /// Cleanup and release palette, resetting fields (`video_format_Clean`).
    pub fn clean(&mut self) {
        self.palette = None;
        *self = Self {
            pose: VlcViewpoint {
                yaw: 0.0,
                pitch: 0.0,
                roll: 0.0,
                fov: 0.0,
            },
            ..Self::init(VlcFourcc(0))
        };
    }

    /// Populate dimensions and reduced SAR (`video_format_Setup`).
    pub fn setup(
        &mut self,
        chroma: VlcFourcc,
        width: u32,
        height: u32,
        visible_width: u32,
        visible_height: u32,
        sar_num: u32,
        sar_den: u32,
    ) {
        self.chroma = chroma;
        self.width = width;
        self.visible_width = visible_width;
        self.height = height;
        self.visible_height = visible_height;
        self.x_offset = 0;
        self.y_offset = 0;
        self.orientation = VideoOrientation::NORMAL;
        let (num, den, _) = vlc_ureduce(sar_num as u64, sar_den as u64, 0);
        self.sar_num = num;
        self.sar_den = den;
    }

    /// Copy crop properties from `src` (`video_format_CopyCrop`).
    pub fn copy_crop(&mut self, src: &Self) {
        self.x_offset = src.x_offset;
        self.y_offset = src.y_offset;
        self.visible_width = src.visible_width;
        self.visible_height = src.visible_height;
    }

    /// Copy crop and aspect ratio properties from `src` (`video_format_CopyCropAr`).
    pub fn copy_crop_ar(&mut self, src: &Self) {
        self.copy_crop(src);
        self.sar_num = src.sar_num;
        self.sar_den = src.sar_den;
    }

    /// Scale crop and adjust SAR when scaling from `src` (`video_format_ScaleCropAr`).
    pub fn scale_crop_ar(&mut self, src: &Self) {
        if src.width != 0 {
            self.x_offset = (src.x_offset as u64 * self.width as u64 / src.width as u64) as u32;
            self.visible_width =
                (src.visible_width as u64 * self.width as u64 / src.width as u64) as u32;
        }
        if src.height != 0 {
            self.y_offset = (src.y_offset as u64 * self.height as u64 / src.height as u64) as u32;
            self.visible_height =
                (src.visible_height as u64 * self.height as u64 / src.height as u64) as u32;
        }

        let (num, den, _) = vlc_ureduce(
            self.sar_num as u64 * src.width as u64,
            self.sar_den as u64 * self.width as u64,
            65536,
        );
        let (num, den, _) = vlc_ureduce(
            num as u64 * self.height as u64,
            den as u64 * src.height as u64,
            65536,
        );
        self.sar_num = num;
        self.sar_den = den;
    }

    /// Compute the [`VideoTransform`] needed to transform `src` into `dst` (`video_format_GetTransform`).
    pub const fn get_transform(src: VideoOrientation, dst: VideoOrientation) -> VideoTransform {
        let (angle1, hflip1) = VideoTransform::from_orientation(src).to_basic_ops();
        let (angle2, hflip2) = VideoTransform::from_orientation(dst)
            .inverse()
            .to_basic_ops();
        let angle = (angle1 + angle2) % 360;
        let hflip = hflip1 ^ hflip2;
        VideoTransform::from_basic_ops(angle, hflip)
    }

    /// Apply `transform` to `self` (`video_format_TransformBy`).
    pub fn transform_by(&mut self, transform: VideoTransform) {
        let (angle1, hflip1) = transform.to_basic_ops();
        let (angle2, hflip2) = VideoTransform::from_orientation(self.orientation).to_basic_ops();

        let angle = (angle2 + 360 - angle1) % 360;
        let hflip = hflip2 ^ hflip1;

        let dst_orient = if hflip {
            match angle {
                0 => VideoOrientation::HFLIPPED,
                90 => VideoOrientation::ANTI_TRANSPOSED,
                180 => VideoOrientation::VFLIPPED,
                270 => VideoOrientation::TRANSPOSED,
                _ => VideoOrientation::NORMAL,
            }
        } else {
            match angle {
                90 => VideoOrientation::ROTATED_90,
                180 => VideoOrientation::ROTATED_180,
                270 => VideoOrientation::ROTATED_270,
                _ => VideoOrientation::NORMAL,
            }
        };

        if self.orientation.is_swap() != dst_orient.is_swap() {
            std::mem::swap(&mut self.width, &mut self.height);
            std::mem::swap(&mut self.visible_width, &mut self.visible_height);
            std::mem::swap(&mut self.x_offset, &mut self.y_offset);
            std::mem::swap(&mut self.sar_num, &mut self.sar_den);
        }

        self.orientation = dst_orient;
    }

    /// Transform `self` so its orientation becomes `dst_orientation` (`video_format_TransformTo`).
    pub fn transform_to(&mut self, dst_orientation: VideoOrientation) {
        let transform = Self::get_transform(self.orientation, dst_orientation);
        self.transform_by(transform);
    }

    /// Normalize orientation to `ORIENT_NORMAL` by rotating dimensions/SAR (`video_format_ApplyRotation`).
    pub fn apply_rotation(&self) -> Self {
        let mut out = self.clone();
        out.transform_to(VideoOrientation::NORMAL);
        out
    }

    /// Check whether `self` and `other` are similar (`video_format_IsSimilar`).
    pub fn is_similar(&self, other: &Self) -> bool {
        if !self.is_same_chroma(other) {
            return false;
        }
        if self.width != other.width
            || self.height != other.height
            || self.visible_width != other.visible_width
            || self.visible_height != other.visible_height
            || self.x_offset != other.x_offset
            || self.y_offset != other.y_offset
        {
            return false;
        }
        if (self.sar_num as u64) * (other.sar_den as u64)
            != (other.sar_num as u64) * (self.sar_den as u64)
        {
            return false;
        }
        if self.orientation != other.orientation {
            return false;
        }
        if self.multiview_mode != other.multiview_mode {
            return false;
        }
        true
    }

    /// Check whether two video formats have the same chroma (`video_format_IsSameChroma`).
    pub const fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma.0 == other.chroma.0
    }

    /// Collect human-readable differences between two video formats (`video_format_LogDifferences`).
    pub fn diff_descriptions(&self, name_a: &str, other: &Self, name_b: &str) -> Vec<String> {
        let mut diffs = Vec::new();
        if self.chroma != other.chroma {
            diffs.push(format!(
                "'{name_a}/{name_b}' i_chroma {} / {}",
                self.chroma, other.chroma
            ));
        }
        if self.width != other.width {
            diffs.push(format!(
                "'{name_a}/{name_b}' i_width {} / {}",
                self.width, other.width
            ));
        }
        if self.height != other.height {
            diffs.push(format!(
                "'{name_a}/{name_b}' i_height {} / {}",
                self.height, other.height
            ));
        }
        if self.visible_width != other.visible_width {
            diffs.push(format!(
                "'{name_a}/{name_b}' i_visible_width {} / {}",
                self.visible_width, other.visible_width
            ));
        }
        if self.visible_height != other.visible_height {
            diffs.push(format!(
                "'{name_a}/{name_b}' i_visible_height {} / {}",
                self.visible_height, other.visible_height
            ));
        }
        if self.x_offset != other.x_offset {
            diffs.push(format!(
                "'{name_a}/{name_b}' i_x_offset {} / {}",
                self.x_offset, other.x_offset
            ));
        }
        if self.y_offset != other.y_offset {
            diffs.push(format!(
                "'{name_a}/{name_b}' i_y_offset {} / {}",
                self.y_offset, other.y_offset
            ));
        }
        if (self.sar_num as i64) * (other.sar_den as i64)
            != (other.sar_num as i64) * (self.sar_den as i64)
        {
            diffs.push(format!(
                "'{name_a}/{name_b}' SAR {}/{} / {}/{}",
                self.sar_den, self.sar_num, other.sar_den, other.sar_num
            ));
        }
        if self.orientation != other.orientation {
            diffs.push(format!(
                "'{name_a}/{name_b}' orientation {:?} / {:?}",
                self.orientation, other.orientation
            ));
        }
        if self.multiview_mode != other.multiview_mode {
            diffs.push(format!(
                "'{name_a}/{name_b}' multiview_mode {:?} / {:?}",
                self.multiview_mode, other.multiview_mode
            ));
        }
        diffs
    }

    /// Format a one-line summary of the video format (`video_format_Print`).
    pub fn format_summary(&self, label: &str) -> String {
        format!(
            "{label} sz {}x{}, of ({},{}), vsz {}x{}, 4cc {}, sar {}:{}, orient: {}",
            self.width,
            self.height,
            self.x_offset,
            self.y_offset,
            self.visible_width,
            self.visible_height,
            self.chroma,
            self.sar_num,
            self.sar_den,
            self.orientation.as_str(),
        )
    }
}

/// SPU subtitle metadata inside [`SubsFormat`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SpuFormat {
    pub original_frame_width: u32,
    pub original_frame_height: u32,
    /// CLUT Palette AYVU (`palette`).
    pub palette: [u32; VIDEO_PALETTE_CLUT_COUNT],
    pub has_palette: bool,
}

/// DVB subtitle metadata inside [`SubsFormat`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DvbSubsFormat {
    pub id: i32,
}

/// Teletext metadata inside [`SubsFormat`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TeletextFormat {
    /// Magazine value (3 bits; `> 8` for any).
    pub magazine: u8,
    /// BCD packet address value (4+4 bits).
    pub page: u8,
}

/// Closed captions metadata inside [`SubsFormat`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CcFormat {
    pub channel: u8,
    /// Reorder depth of transport video, `-1` for no reordering.
    pub reorder_depth: i32,
}

impl Default for CcFormat {
    fn default() -> Self {
        Self {
            channel: 0,
            reorder_depth: -1,
        }
    }
}

/// Subtitle format description (`subs_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubsFormat {
    /// Character encoding of text subtitles (`psz_encoding`).
    pub encoding: Option<String>,
    pub spu: SpuFormat,
    pub dvb: DvbSubsFormat,
    pub teletext: TeletextFormat,
    pub cc: CcFormat,
    /// Track marked as forced (`b_forced`).
    pub forced: bool,
}

/// Extra ES language entry (`extra_languages_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ExtraLanguage {
    pub language: Option<String>,
    pub description: Option<String>,
}

/// Number of [`EsCategory`] variants (`ES_CATEGORY_COUNT`).
pub const ES_CATEGORY_COUNT: usize = 5;

/// Convert a numeric `es_format_category_e` discriminant to [`EsCategory`].
pub const fn es_category_from_i32(cat: i32) -> EsCategory {
    match cat {
        1 => EsCategory::Video,
        2 => EsCategory::Audio,
        3 => EsCategory::Spu,
        4 => EsCategory::Data,
        _ => EsCategory::Unknown,
    }
}

/// Convert an [`EsCategory`] to its C `es_format_category_e` discriminant.
pub const fn es_category_to_i32(cat: EsCategory) -> i32 {
    match cat {
        EsCategory::Unknown => 0,
        EsCategory::Video => 1,
        EsCategory::Audio => 2,
        EsCategory::Spu => 3,
        EsCategory::Data => 4,
    }
}

/// ES not selectable by the user (`ES_PRIORITY_NOT_SELECTABLE`).
pub const ES_PRIORITY_NOT_SELECTABLE: i32 = -2;
/// ES not selected by default even when no other stream (`ES_PRIORITY_NOT_DEFAULTABLE`).
pub const ES_PRIORITY_NOT_DEFAULTABLE: i32 = -1;
/// Minimum priority for selectable streams (`ES_PRIORITY_SELECTABLE_MIN`).
pub const ES_PRIORITY_SELECTABLE_MIN: i32 = 0;
/// Minimum ES priority value (`ES_PRIORITY_MIN`).
pub const ES_PRIORITY_MIN: i32 = ES_PRIORITY_NOT_SELECTABLE;

/// Category-specific payload of [`EsFormat`].
#[derive(Debug, Clone, PartialEq, Default)]
pub enum EsFormatData {
    #[default]
    None,
    Audio {
        audio: AudioFormat,
        replay_gain: AudioReplayGain,
    },
    Video(VideoFormat),
    Subs(SubsFormat),
}

/// Elementary stream format description (`es_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    /// ES category (`i_cat`).
    pub cat: EsCategory,
    /// FOURCC value as used in VLC (`i_codec`).
    pub codec: VlcFourcc,
    /// Original FOURCC from the container (`i_original_fourcc`).
    pub original_fourcc: VlcFourcc,
    /// ES identifier (`-1` lets the core assign an id; `>= 0` is a valid id).
    pub id: i32,
    /// Group (program) identifier (`-1` standalone; `>= 0` program id).
    pub group: i32,
    /// Selection priority (`ES_PRIORITY_*`).
    pub priority: i32,
    /// Human-readable language name (`psz_language`).
    pub language: Option<String>,
    /// Human-readable description of language (`psz_description`).
    pub description: Option<String>,
    /// Extra language entries (`p_extra_languages`).
    pub extra_languages: Vec<ExtraLanguage>,
    /// Category-specific format payload.
    pub data: EsFormatData,
    /// Bitrate of this ES (`i_bitrate`).
    pub bitrate: u32,
    /// Codec-specific profile (`i_profile`, `-1` if unset).
    pub profile: i32,
    /// Codec-specific level (`i_level`, `-1` if unset).
    pub level: i32,
    /// Whether the data is packetized (`b_packetized`).
    pub packetized: bool,
    /// Codec/muxer extra data (`p_extra`).
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::init(EsCategory::Unknown, VlcFourcc(0))
    }
}

impl EsFormat {
    /// Initialize an [`EsFormat`] structure (`es_format_Init`).
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        let data = match cat {
            EsCategory::Video => EsFormatData::Video(VideoFormat::init(VlcFourcc(0))),
            EsCategory::Audio => EsFormatData::Audio {
                audio: AudioFormat::default(),
                replay_gain: AudioReplayGain::default(),
            },
            EsCategory::Spu => EsFormatData::Subs(SubsFormat::default()),
            EsCategory::Unknown | EsCategory::Data => EsFormatData::None,
        };
        Self {
            cat,
            codec,
            original_fourcc: VlcFourcc(0),
            id: -1,
            group: 0,
            priority: ES_PRIORITY_SELECTABLE_MIN,
            language: None,
            description: None,
            extra_languages: Vec::new(),
            data,
            bitrate: 0,
            profile: -1,
            level: -1,
            packetized: true,
            extra: Vec::new(),
        }
    }

    /// Initialize an [`EsFormat`] from a [`VideoFormat`] (`es_format_InitFromVideo`).
    pub fn init_from_video(video: &VideoFormat) -> Self {
        let mut es = Self::init(EsCategory::Video, video.chroma);
        es.data = EsFormatData::Video(video.clone());
        es
    }

    /// Clean up and reset an [`EsFormat`] (`es_format_Clean`).
    ///
    /// Safe to call multiple times on the same structure.
    pub fn clean(&mut self) {
        *self = Self::init(EsCategory::Unknown, VlcFourcc(0));
    }

    /// Change an [`EsFormat`] to another category and codec (`es_format_Change`).
    pub fn change(&mut self, cat: EsCategory, codec: VlcFourcc) {
        self.clean();
        *self = Self::init(cat, codec);
    }

    /// Copy `self` into `dst` (`es_format_Copy`).
    pub fn copy_to(&self, dst: &mut Self) {
        *dst = self.clone();
    }

    /// Check if `self` is similar to `other`, ignoring descriptive fields (`es_format_IsSimilar`).
    pub fn is_similar(&self, other: &Self) -> bool {
        if self.cat != other.cat || self.codec != other.codec {
            return false;
        }
        match (&self.data, &other.data) {
            (
                EsFormatData::Audio { audio: a1, .. },
                EsFormatData::Audio { audio: a2, .. },
            ) => {
                if a1.format.0 != 0 && a2.format.0 != 0 && a1.format != a2.format {
                    return false;
                }
                if a1.channel_type != a2.channel_type
                    || a1.rate != a2.rate
                    || a1.channels != a2.channels
                    || a1.physical_channels != a2.physical_channels
                    || a1.chan_mode != a2.chan_mode
                {
                    return false;
                }
                self.profile == other.profile
            }
            (EsFormatData::Video(v1), EsFormatData::Video(v2)) => {
                if self.profile != other.profile {
                    return false;
                }
                let mut v1_eff = v1.clone();
                let mut v2_eff = v2.clone();
                if v1_eff.chroma.0 == 0 {
                    v1_eff.chroma = self.codec;
                }
                if v2_eff.chroma.0 == 0 {
                    v2_eff.chroma = other.codec;
                }
                v1_eff.is_similar(&v2_eff)
            }
            _ => true,
        }
    }

    /// Collect human-readable differences between two ES formats (`es_format_LogDifferences`).
    pub fn diff_descriptions(&self, name_a: &str, other: &Self, name_b: &str) -> Vec<String> {
        let mut diffs = Vec::new();
        if self.cat != other.cat {
            diffs.push(format!(
                "'{name_a}/{name_b}' category {:?} / {:?}",
                self.cat, other.cat
            ));
        }
        if self.codec != other.codec {
            diffs.push(format!(
                "'{name_a}/{name_b}' codec {} / {}",
                self.codec, other.codec
            ));
        }
        match (&self.data, &other.data) {
            (
                EsFormatData::Audio { audio: aa, .. },
                EsFormatData::Audio { audio: ab, .. },
            ) => {
                if aa.format.0 != 0 && ab.format.0 != 0 && aa.format != ab.format {
                    diffs.push(format!(
                        "'{name_a}/{name_b}' format {} / {}",
                        aa.format, ab.format
                    ));
                }
                if aa.channel_type != ab.channel_type {
                    diffs.push(format!(
                        "'{name_a}/{name_b}' channel_type {:?} / {:?}",
                        aa.channel_type, ab.channel_type
                    ));
                }
                if aa.rate != ab.rate {
                    diffs.push(format!(
                        "'{name_a}/{name_b}' i_rate {} / {}",
                        aa.rate, ab.rate
                    ));
                }
                if aa.channels != ab.channels {
                    diffs.push(format!(
                        "'{name_a}/{name_b}' i_channels {} / {}",
                        aa.channels, ab.channels
                    ));
                }
                if aa.physical_channels != ab.physical_channels {
                    diffs.push(format!(
                        "'{name_a}/{name_b}' i_physical_channels {} / {}",
                        aa.physical_channels, ab.physical_channels
                    ));
                }
                if aa.chan_mode != ab.chan_mode {
                    diffs.push(format!(
                        "'{name_a}/{name_b}' i_chan_mode {} / {}",
                        aa.chan_mode, ab.chan_mode
                    ));
                }
                if self.profile != other.profile {
                    diffs.push(format!(
                        "'{name_a}/{name_b}' profile {} / {}",
                        self.profile, other.profile
                    ));
                }
            }
            (EsFormatData::Video(va), EsFormatData::Video(vb)) => {
                if self.profile != other.profile {
                    diffs.push(format!(
                        "'{name_a}/{name_b}' profile {} / {}",
                        self.profile, other.profile
                    ));
                }
                let mut va_eff = va.clone();
                let mut vb_eff = vb.clone();
                if va_eff.chroma.0 == 0 {
                    va_eff.chroma = self.codec;
                }
                if vb_eff.chroma.0 == 0 {
                    vb_eff.chroma = other.codec;
                }
                diffs.extend(va_eff.diff_descriptions(name_a, &vb_eff, name_b));
            }
            _ => {}
        }
        diffs
    }

    /// Returns `true` if the ES carries VPX alpha level signaling (`es_format_HasVpxAlpha`).
    pub const fn has_vpx_alpha(&self) -> bool {
        self.level != -1 && (self.level & 0x1000) == 0x1000
    }
}

/// Reference-counted ES track identifier (`vlc_es_id_t`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct VlcEsId {
    inner: Arc<VlcEsIdInner>,
}

#[derive(Debug, Eq, PartialEq, Hash)]
struct VlcEsIdInner {
    input_id: i32,
    cat: EsCategory,
    stable: bool,
    str_id: String,
}

impl VlcEsId {
    /// Create a new ES track identifier.
    pub fn new(input_id: i32, cat: EsCategory, stable: bool, str_id: impl Into<String>) -> Self {
        Self {
            inner: Arc::new(VlcEsIdInner {
                input_id,
                cat,
                stable,
                str_id: str_id.into(),
            }),
        }
    }

    /// Increase the ES track id reference count (`vlc_es_id_Hold`).
    pub fn hold(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }

    /// Decrease the ES track id reference count (`vlc_es_id_Release`).
    pub fn release(self) {
        drop(self);
    }

    /// Get the ES track input id (`vlc_es_id_GetInputId`).
    pub fn input_id(&self) -> i32 {
        self.inner.input_id
    }

    /// Return whether the ES track string identifier is stable (`vlc_es_id_IsStrIdStable`).
    pub fn is_str_id_stable(&self) -> bool {
        self.inner.stable
    }

    /// Get the unique string identifier (`vlc_es_id_GetStrId`).
    pub fn str_id(&self) -> &str {
        &self.inner.str_id
    }

    /// Get the ES category (`vlc_es_id_GetCat`).
    pub fn cat(&self) -> EsCategory {
        self.inner.cat
    }
}

impl fmt::Display for VlcEsId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.inner.str_id)
    }
}

// 32-bit RGB/BGR fourcc constants used by `vlc_rgb_chroma_to_mask`.
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");

/// Component bitmasks for a 32-bit RGB/RGBA fourcc.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct RgbMasks {
    pub rmask: u32,
    pub gmask: u32,
    pub bmask: u32,
    pub amask: u32,
}

/// Get the native endianness component masks for an RGB fourcc (`vlc_RGBChromaToMask`).
///
/// The alpha mask is `0` when the chroma does not contain an alpha component.
pub fn vlc_rgb_chroma_to_mask(fcc: VlcFourcc) -> VlcResult<RgbMasks> {
    let masks = match fcc {
        VLC_CODEC_BGRA => RgbMasks {
            bmask: 0xff00_0000,
            gmask: 0x00ff_0000,
            rmask: 0x0000_ff00,
            amask: 0x0000_00ff,
        },
        VLC_CODEC_BGRX => RgbMasks {
            bmask: 0xff00_0000,
            gmask: 0x00ff_0000,
            rmask: 0x0000_ff00,
            amask: 0,
        },
        VLC_CODEC_RGBA => RgbMasks {
            rmask: 0xff00_0000,
            gmask: 0x00ff_0000,
            bmask: 0x0000_ff00,
            amask: 0x0000_00ff,
        },
        VLC_CODEC_RGBX => RgbMasks {
            rmask: 0xff00_0000,
            gmask: 0x00ff_0000,
            bmask: 0x0000_ff00,
            amask: 0,
        },
        VLC_CODEC_ABGR => RgbMasks {
            amask: 0xff00_0000,
            bmask: 0x00ff_0000,
            gmask: 0x0000_ff00,
            rmask: 0x0000_00ff,
        },
        VLC_CODEC_XBGR => RgbMasks {
            amask: 0,
            bmask: 0x00ff_0000,
            gmask: 0x0000_ff00,
            rmask: 0x0000_00ff,
        },
        VLC_CODEC_ARGB => RgbMasks {
            amask: 0xff00_0000,
            rmask: 0x00ff_0000,
            gmask: 0x0000_ff00,
            bmask: 0x0000_00ff,
        },
        VLC_CODEC_XRGB => RgbMasks {
            amask: 0,
            rmask: 0x00ff_0000,
            gmask: 0x0000_ff00,
            bmask: 0x0000_00ff,
        },
        _ => {
            return Err(VlcError::InvalidArg(format!(
                "unsupported RGB chroma fourcc: {fcc}"
            )));
        }
    };
    Ok(masks)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orientation_exif_and_mirror_swap_roundtrip() {
        for exif in 1u8..=8 {
            let orient = VideoOrientation::from_exif(exif).expect("valid EXIF 1..=8");
            assert_eq!(orient.to_exif(), exif);
        }
        assert_eq!(VideoOrientation::from_exif(0), None);
        assert_eq!(VideoOrientation::from_exif(9), None);

        assert!(!VideoOrientation::NORMAL.is_mirror());
        assert!(VideoOrientation::HFLIPPED.is_mirror());
        assert!(VideoOrientation::VFLIPPED.is_mirror());
        assert!(!VideoOrientation::ROTATED_180.is_mirror());
        assert!(VideoOrientation::TRANSPOSED.is_mirror());
        assert!(!VideoOrientation::ROTATED_90.is_mirror());
        assert!(!VideoOrientation::ROTATED_270.is_mirror());
        assert!(VideoOrientation::ANTI_TRANSPOSED.is_mirror());

        assert!(VideoOrientation::ROTATED_90.is_swap());
        assert!(!VideoOrientation::ROTATED_180.is_swap());
        assert_eq!(
            VideoOrientation::NORMAL.hflip(),
            VideoOrientation::HFLIPPED
        );
        assert_eq!(
            VideoOrientation::NORMAL.rotate_180(),
            VideoOrientation::ROTATED_180
        );
    }

    #[test]
    fn video_format_rotation_and_color_space_adjustment() {
        let mut fmt = VideoFormat::init(VlcFourcc::from_bytes(*b"I420"));
        fmt.setup(VlcFourcc::from_bytes(*b"I420"), 1920, 1080, 1920, 1080, 1, 1);
        fmt.x_offset = 4;
        fmt.y_offset = 8;
        fmt.sar_num = 4;
        fmt.sar_den = 3;

        fmt.transform_to(VideoOrientation::ROTATED_90);
        assert_eq!(fmt.orientation, VideoOrientation::ROTATED_90);
        assert_eq!(fmt.width, 1080);
        assert_eq!(fmt.height, 1920);
        assert_eq!(fmt.x_offset, 8);
        assert_eq!(fmt.y_offset, 4);
        assert_eq!((fmt.sar_num, fmt.sar_den), (3, 4));

        let normalized = fmt.apply_rotation();
        assert_eq!(normalized.orientation, VideoOrientation::NORMAL);
        assert_eq!(normalized.width, 1920);
        assert_eq!(normalized.height, 1080);
        assert_eq!((normalized.sar_num, normalized.sar_den), (4, 3));

        fmt.adjust_color_space();
        assert_eq!(fmt.primaries, VideoColorPrimaries::Bt709);
        assert_eq!(fmt.transfer, VideoTransferFunc::Bt709);
        assert_eq!(fmt.space, VideoColorSpace::Bt709);
        assert_eq!(fmt.color_range, VideoColorRange::Limited);
    }

    #[test]
    fn es_format_similarity_and_vpx_alpha() {
        let mut es1 = EsFormat::init(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        if let EsFormatData::Audio { audio, .. } = &mut es1.data {
            audio.rate = 48_000;
            audio.channels = 2;
            audio.physical_channels = AOUT_CHANS_STEREO;
        }
        let mut es2 = es1.clone();
        es2.language = Some("eng".to_string());
        es2.description = Some("English".to_string());
        assert!(es1.is_similar(&es2));

        if let EsFormatData::Audio { audio, .. } = &mut es2.data {
            audio.rate = 44_100;
        }
        assert!(!es1.is_similar(&es2));

        let mut vpx = EsFormat::init(EsCategory::Video, VlcFourcc::from_bytes(*b"VP90"));
        assert!(!vpx.has_vpx_alpha());
        vpx.level = 0x1001;
        assert!(vpx.has_vpx_alpha());

        es2.clean();
        assert_eq!(es2.cat, EsCategory::Unknown);
        assert_eq!(es2.profile, -1);
    }

    #[test]
    fn rgb_chroma_masks_and_channel_maps() {
        let rgba = vlc_rgb_chroma_to_mask(VLC_CODEC_RGBA).expect("RGBA supported");
        assert_eq!(
            rgba,
            RgbMasks {
                rmask: 0xff00_0000,
                gmask: 0x00ff_0000,
                bmask: 0x0000_ff00,
                amask: 0x0000_00ff,
            }
        );
        let bgrx = vlc_rgb_chroma_to_mask(VLC_CODEC_BGRX).expect("BGRX supported");
        assert_eq!(bgrx.amask, 0);
        assert!(vlc_rgb_chroma_to_mask(VlcFourcc::from_bytes(*b"I420")).is_err());

        assert_eq!(VLC_CHAN_MAPS[2], AOUT_CHANS_STEREO);
        assert_eq!(VLC_CHAN_MAPS[6], AOUT_CHANS_5_1);
        assert_eq!(VLC_CHAN_MAPS[8], AOUT_CHANS_7_1);
    }

    #[test]
    fn es_id_hold_and_ureduce() {
        let es_id = VlcEsId::new(7, EsCategory::Video, true, "video/0");
        let held = es_id.hold();
        assert_eq!(held.input_id(), 7);
        assert_eq!(held.cat(), EsCategory::Video);
        assert!(held.is_str_id_stable());
        assert_eq!(held.str_id(), "video/0");
        held.release();
        assert_eq!(es_id.str_id(), "video/0");

        let (num, den, exact) = vlc_ureduce(1920, 1080, 0);
        assert_eq!((num, den, exact), (16, 9, true));

        let (num0, den0, exact0) = vlc_ureduce(5, 0, 0);
        assert_eq!((num0, den0, exact0), (0, 1, true));
    }
}
