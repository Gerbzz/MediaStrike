//! Pure-Rust port of `modules/access/v4l2/linux/v4l2-controls.h` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/access/v4l2/linux/v4l2-controls.h` (Video for Linux Two controls header)
//! - Copyright (C) 1999-2012 the contributors
//! - License: GPL-2.0-or-later OR BSD-3-Clause (upstream kernel header);
//!   redistributed within `videolan/vlc` (LGPL-2.1-or-later / GPL-2.0-or-later).

use crate::prelude::*;

// ============================================================================
// Control classes
// ============================================================================

/// Old-style 'user' controls class.
pub const V4L2_CTRL_CLASS_USER: u32 = 0x0098_0000;
/// MPEG-compression controls class.
pub const V4L2_CTRL_CLASS_MPEG: u32 = 0x0099_0000;
/// Camera class controls.
pub const V4L2_CTRL_CLASS_CAMERA: u32 = 0x009a_0000;
/// FM Modulator control class.
pub const V4L2_CTRL_CLASS_FM_TX: u32 = 0x009b_0000;
/// Camera flash controls class.
pub const V4L2_CTRL_CLASS_FLASH: u32 = 0x009c_0000;
/// JPEG-compression controls class.
pub const V4L2_CTRL_CLASS_JPEG: u32 = 0x009d_0000;
/// Image source controls class.
pub const V4L2_CTRL_CLASS_IMAGE_SOURCE: u32 = 0x009e_0000;
/// Image processing controls class.
pub const V4L2_CTRL_CLASS_IMAGE_PROC: u32 = 0x009f_0000;
/// Digital Video controls class.
pub const V4L2_CTRL_CLASS_DV: u32 = 0x00a0_0000;

/// Strongly-typed V4L2 control class identifier.
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2CtrlClass {
    User = V4L2_CTRL_CLASS_USER,
    Mpeg = V4L2_CTRL_CLASS_MPEG,
    Camera = V4L2_CTRL_CLASS_CAMERA,
    FmTx = V4L2_CTRL_CLASS_FM_TX,
    Flash = V4L2_CTRL_CLASS_FLASH,
    Jpeg = V4L2_CTRL_CLASS_JPEG,
    ImageSource = V4L2_CTRL_CLASS_IMAGE_SOURCE,
    ImageProc = V4L2_CTRL_CLASS_IMAGE_PROC,
    Dv = V4L2_CTRL_CLASS_DV,
}

impl V4l2CtrlClass {
    /// Extracts the control class bits (`id & 0x0fff_0000`) from a control ID.
    pub const fn from_cid(cid: u32) -> Option<Self> {
        match cid & 0x0fff_0000 {
            V4L2_CTRL_CLASS_USER => Some(Self::User),
            V4L2_CTRL_CLASS_MPEG => Some(Self::Mpeg),
            V4L2_CTRL_CLASS_CAMERA => Some(Self::Camera),
            V4L2_CTRL_CLASS_FM_TX => Some(Self::FmTx),
            V4L2_CTRL_CLASS_FLASH => Some(Self::Flash),
            V4L2_CTRL_CLASS_JPEG => Some(Self::Jpeg),
            V4L2_CTRL_CLASS_IMAGE_SOURCE => Some(Self::ImageSource),
            V4L2_CTRL_CLASS_IMAGE_PROC => Some(Self::ImageProc),
            V4L2_CTRL_CLASS_DV => Some(Self::Dv),
            _ => None,
        }
    }

    pub const fn as_u32(self) -> u32 {
        self as u32
    }
}

impl TryFrom<u32> for V4l2CtrlClass {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            V4L2_CTRL_CLASS_USER => Ok(Self::User),
            V4L2_CTRL_CLASS_MPEG => Ok(Self::Mpeg),
            V4L2_CTRL_CLASS_CAMERA => Ok(Self::Camera),
            V4L2_CTRL_CLASS_FM_TX => Ok(Self::FmTx),
            V4L2_CTRL_CLASS_FLASH => Ok(Self::Flash),
            V4L2_CTRL_CLASS_JPEG => Ok(Self::Jpeg),
            V4L2_CTRL_CLASS_IMAGE_SOURCE => Ok(Self::ImageSource),
            V4L2_CTRL_CLASS_IMAGE_PROC => Ok(Self::ImageProc),
            V4L2_CTRL_CLASS_DV => Ok(Self::Dv),
            other => Err(VlcError::InvalidArg(format!(
                "unknown V4L2 control class: 0x{other:08x}"
            ))),
        }
    }
}

/// Extracts the control class ID from a V4L2 control ID (`V4L2_CTRL_ID2CLASS`).
pub const fn v4l2_ctrl_id2class(id: u32) -> u32 {
    id & 0x0fff_0000
}

// ============================================================================
// User-class control IDs
// ============================================================================

pub const V4L2_CID_BASE: u32 = V4L2_CTRL_CLASS_USER | 0x900;
pub const V4L2_CID_USER_BASE: u32 = V4L2_CID_BASE;
pub const V4L2_CID_USER_CLASS: u32 = V4L2_CTRL_CLASS_USER | 1;
pub const V4L2_CID_BRIGHTNESS: u32 = V4L2_CID_BASE + 0;
pub const V4L2_CID_CONTRAST: u32 = V4L2_CID_BASE + 1;
pub const V4L2_CID_SATURATION: u32 = V4L2_CID_BASE + 2;
pub const V4L2_CID_HUE: u32 = V4L2_CID_BASE + 3;
pub const V4L2_CID_AUDIO_VOLUME: u32 = V4L2_CID_BASE + 5;
pub const V4L2_CID_AUDIO_BALANCE: u32 = V4L2_CID_BASE + 6;
pub const V4L2_CID_AUDIO_BASS: u32 = V4L2_CID_BASE + 7;
pub const V4L2_CID_AUDIO_TREBLE: u32 = V4L2_CID_BASE + 8;
pub const V4L2_CID_AUDIO_MUTE: u32 = V4L2_CID_BASE + 9;
pub const V4L2_CID_AUDIO_LOUDNESS: u32 = V4L2_CID_BASE + 10;
/// Deprecated.
pub const V4L2_CID_BLACK_LEVEL: u32 = V4L2_CID_BASE + 11;
pub const V4L2_CID_AUTO_WHITE_BALANCE: u32 = V4L2_CID_BASE + 12;
pub const V4L2_CID_DO_WHITE_BALANCE: u32 = V4L2_CID_BASE + 13;
pub const V4L2_CID_RED_BALANCE: u32 = V4L2_CID_BASE + 14;
pub const V4L2_CID_BLUE_BALANCE: u32 = V4L2_CID_BASE + 15;
pub const V4L2_CID_GAMMA: u32 = V4L2_CID_BASE + 16;
/// Deprecated.
pub const V4L2_CID_WHITENESS: u32 = V4L2_CID_GAMMA;
pub const V4L2_CID_EXPOSURE: u32 = V4L2_CID_BASE + 17;
pub const V4L2_CID_AUTOGAIN: u32 = V4L2_CID_BASE + 18;
pub const V4L2_CID_GAIN: u32 = V4L2_CID_BASE + 19;
pub const V4L2_CID_HFLIP: u32 = V4L2_CID_BASE + 20;
pub const V4L2_CID_VFLIP: u32 = V4L2_CID_BASE + 21;

pub const V4L2_CID_POWER_LINE_FREQUENCY: u32 = V4L2_CID_BASE + 24;
pub const V4L2_CID_POWER_LINE_FREQUENCY_DISABLED: u32 = 0;
pub const V4L2_CID_POWER_LINE_FREQUENCY_50HZ: u32 = 1;
pub const V4L2_CID_POWER_LINE_FREQUENCY_60HZ: u32 = 2;
pub const V4L2_CID_POWER_LINE_FREQUENCY_AUTO: u32 = 3;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2PowerLineFrequency {
    Disabled = V4L2_CID_POWER_LINE_FREQUENCY_DISABLED,
    Freq50Hz = V4L2_CID_POWER_LINE_FREQUENCY_50HZ,
    Freq60Hz = V4L2_CID_POWER_LINE_FREQUENCY_60HZ,
    Auto = V4L2_CID_POWER_LINE_FREQUENCY_AUTO,
}

#[allow(non_camel_case_types)]
pub type v4l2_power_line_frequency = V4l2PowerLineFrequency;

impl TryFrom<u32> for V4l2PowerLineFrequency {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Disabled),
            1 => Ok(Self::Freq50Hz),
            2 => Ok(Self::Freq60Hz),
            3 => Ok(Self::Auto),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_power_line_frequency: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_HUE_AUTO: u32 = V4L2_CID_BASE + 25;
pub const V4L2_CID_WHITE_BALANCE_TEMPERATURE: u32 = V4L2_CID_BASE + 26;
pub const V4L2_CID_SHARPNESS: u32 = V4L2_CID_BASE + 27;
pub const V4L2_CID_BACKLIGHT_COMPENSATION: u32 = V4L2_CID_BASE + 28;
pub const V4L2_CID_CHROMA_AGC: u32 = V4L2_CID_BASE + 29;
pub const V4L2_CID_COLOR_KILLER: u32 = V4L2_CID_BASE + 30;

pub const V4L2_CID_COLORFX: u32 = V4L2_CID_BASE + 31;
pub const V4L2_COLORFX_NONE: u32 = 0;
pub const V4L2_COLORFX_BW: u32 = 1;
pub const V4L2_COLORFX_SEPIA: u32 = 2;
pub const V4L2_COLORFX_NEGATIVE: u32 = 3;
pub const V4L2_COLORFX_EMBOSS: u32 = 4;
pub const V4L2_COLORFX_SKETCH: u32 = 5;
pub const V4L2_COLORFX_SKY_BLUE: u32 = 6;
pub const V4L2_COLORFX_GRASS_GREEN: u32 = 7;
pub const V4L2_COLORFX_SKIN_WHITEN: u32 = 8;
pub const V4L2_COLORFX_VIVID: u32 = 9;
pub const V4L2_COLORFX_AQUA: u32 = 10;
pub const V4L2_COLORFX_ART_FREEZE: u32 = 11;
pub const V4L2_COLORFX_SILHOUETTE: u32 = 12;
pub const V4L2_COLORFX_SOLARIZATION: u32 = 13;
pub const V4L2_COLORFX_ANTIQUE: u32 = 14;
pub const V4L2_COLORFX_SET_CBCR: u32 = 15;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2Colorfx {
    None = V4L2_COLORFX_NONE,
    Bw = V4L2_COLORFX_BW,
    Sepia = V4L2_COLORFX_SEPIA,
    Negative = V4L2_COLORFX_NEGATIVE,
    Emboss = V4L2_COLORFX_EMBOSS,
    Sketch = V4L2_COLORFX_SKETCH,
    SkyBlue = V4L2_COLORFX_SKY_BLUE,
    GrassGreen = V4L2_COLORFX_GRASS_GREEN,
    SkinWhiten = V4L2_COLORFX_SKIN_WHITEN,
    Vivid = V4L2_COLORFX_VIVID,
    Aqua = V4L2_COLORFX_AQUA,
    ArtFreeze = V4L2_COLORFX_ART_FREEZE,
    Silhouette = V4L2_COLORFX_SILHOUETTE,
    Solarization = V4L2_COLORFX_SOLARIZATION,
    Antique = V4L2_COLORFX_ANTIQUE,
    SetCbcr = V4L2_COLORFX_SET_CBCR,
}

#[allow(non_camel_case_types)]
pub type v4l2_colorfx = V4l2Colorfx;

impl TryFrom<u32> for V4l2Colorfx {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::None),
            1 => Ok(Self::Bw),
            2 => Ok(Self::Sepia),
            3 => Ok(Self::Negative),
            4 => Ok(Self::Emboss),
            5 => Ok(Self::Sketch),
            6 => Ok(Self::SkyBlue),
            7 => Ok(Self::GrassGreen),
            8 => Ok(Self::SkinWhiten),
            9 => Ok(Self::Vivid),
            10 => Ok(Self::Aqua),
            11 => Ok(Self::ArtFreeze),
            12 => Ok(Self::Silhouette),
            13 => Ok(Self::Solarization),
            14 => Ok(Self::Antique),
            15 => Ok(Self::SetCbcr),
            _ => Err(VlcError::InvalidArg(format!("invalid v4l2_colorfx: {v}"))),
        }
    }
}

pub const V4L2_CID_AUTOBRIGHTNESS: u32 = V4L2_CID_BASE + 32;
pub const V4L2_CID_BAND_STOP_FILTER: u32 = V4L2_CID_BASE + 33;

pub const V4L2_CID_ROTATE: u32 = V4L2_CID_BASE + 34;
pub const V4L2_CID_BG_COLOR: u32 = V4L2_CID_BASE + 35;

pub const V4L2_CID_CHROMA_GAIN: u32 = V4L2_CID_BASE + 36;

pub const V4L2_CID_ILLUMINATORS_1: u32 = V4L2_CID_BASE + 37;
pub const V4L2_CID_ILLUMINATORS_2: u32 = V4L2_CID_BASE + 38;

pub const V4L2_CID_MIN_BUFFERS_FOR_CAPTURE: u32 = V4L2_CID_BASE + 39;
pub const V4L2_CID_MIN_BUFFERS_FOR_OUTPUT: u32 = V4L2_CID_BASE + 40;

pub const V4L2_CID_ALPHA_COMPONENT: u32 = V4L2_CID_BASE + 41;
pub const V4L2_CID_COLORFX_CBCR: u32 = V4L2_CID_BASE + 42;

/// Last CID + 1.
pub const V4L2_CID_LASTP1: u32 = V4L2_CID_BASE + 43;

/// Base for the `meye` driver controls (16 controls reserved).
pub const V4L2_CID_USER_MEYE_BASE: u32 = V4L2_CID_USER_BASE + 0x1000;

// ============================================================================
// MPEG-class control IDs
// ============================================================================

pub const V4L2_CID_MPEG_BASE: u32 = V4L2_CTRL_CLASS_MPEG | 0x900;
pub const V4L2_CID_MPEG_CLASS: u32 = V4L2_CTRL_CLASS_MPEG | 1;

// MPEG streams, specific to multiplexed streams
pub const V4L2_CID_MPEG_STREAM_TYPE: u32 = V4L2_CID_MPEG_BASE + 0;
pub const V4L2_MPEG_STREAM_TYPE_MPEG2_PS: u32 = 0;
pub const V4L2_MPEG_STREAM_TYPE_MPEG2_TS: u32 = 1;
pub const V4L2_MPEG_STREAM_TYPE_MPEG1_SS: u32 = 2;
pub const V4L2_MPEG_STREAM_TYPE_MPEG2_DVD: u32 = 3;
pub const V4L2_MPEG_STREAM_TYPE_MPEG1_VCD: u32 = 4;
pub const V4L2_MPEG_STREAM_TYPE_MPEG2_SVCD: u32 = 5;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegStreamType {
    Mpeg2Ps = V4L2_MPEG_STREAM_TYPE_MPEG2_PS,
    Mpeg2Ts = V4L2_MPEG_STREAM_TYPE_MPEG2_TS,
    Mpeg1Ss = V4L2_MPEG_STREAM_TYPE_MPEG1_SS,
    Mpeg2Dvd = V4L2_MPEG_STREAM_TYPE_MPEG2_DVD,
    Mpeg1Vcd = V4L2_MPEG_STREAM_TYPE_MPEG1_VCD,
    Mpeg2Svcd = V4L2_MPEG_STREAM_TYPE_MPEG2_SVCD,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_stream_type = V4l2MpegStreamType;

impl TryFrom<u32> for V4l2MpegStreamType {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Mpeg2Ps),
            1 => Ok(Self::Mpeg2Ts),
            2 => Ok(Self::Mpeg1Ss),
            3 => Ok(Self::Mpeg2Dvd),
            4 => Ok(Self::Mpeg1Vcd),
            5 => Ok(Self::Mpeg2Svcd),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_stream_type: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_STREAM_PID_PMT: u32 = V4L2_CID_MPEG_BASE + 1;
pub const V4L2_CID_MPEG_STREAM_PID_AUDIO: u32 = V4L2_CID_MPEG_BASE + 2;
pub const V4L2_CID_MPEG_STREAM_PID_VIDEO: u32 = V4L2_CID_MPEG_BASE + 3;
pub const V4L2_CID_MPEG_STREAM_PID_PCR: u32 = V4L2_CID_MPEG_BASE + 4;
pub const V4L2_CID_MPEG_STREAM_PES_ID_AUDIO: u32 = V4L2_CID_MPEG_BASE + 5;
pub const V4L2_CID_MPEG_STREAM_PES_ID_VIDEO: u32 = V4L2_CID_MPEG_BASE + 6;

pub const V4L2_CID_MPEG_STREAM_VBI_FMT: u32 = V4L2_CID_MPEG_BASE + 7;
pub const V4L2_MPEG_STREAM_VBI_FMT_NONE: u32 = 0;
pub const V4L2_MPEG_STREAM_VBI_FMT_IVTV: u32 = 1;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegStreamVbiFmt {
    None = V4L2_MPEG_STREAM_VBI_FMT_NONE,
    Ivtv = V4L2_MPEG_STREAM_VBI_FMT_IVTV,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_stream_vbi_fmt = V4l2MpegStreamVbiFmt;

impl TryFrom<u32> for V4l2MpegStreamVbiFmt {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::None),
            1 => Ok(Self::Ivtv),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_stream_vbi_fmt: {v}"
            ))),
        }
    }
}

// MPEG audio controls specific to multiplexed streams
pub const V4L2_CID_MPEG_AUDIO_SAMPLING_FREQ: u32 = V4L2_CID_MPEG_BASE + 100;
pub const V4L2_MPEG_AUDIO_SAMPLING_FREQ_44100: u32 = 0;
pub const V4L2_MPEG_AUDIO_SAMPLING_FREQ_48000: u32 = 1;
pub const V4L2_MPEG_AUDIO_SAMPLING_FREQ_32000: u32 = 2;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegAudioSamplingFreq {
    Freq44100 = V4L2_MPEG_AUDIO_SAMPLING_FREQ_44100,
    Freq48000 = V4L2_MPEG_AUDIO_SAMPLING_FREQ_48000,
    Freq32000 = V4L2_MPEG_AUDIO_SAMPLING_FREQ_32000,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_audio_sampling_freq = V4l2MpegAudioSamplingFreq;

impl V4l2MpegAudioSamplingFreq {
    /// Returns the sampling frequency in Hz.
    pub const fn hz(self) -> u32 {
        match self {
            Self::Freq44100 => 44_100,
            Self::Freq48000 => 48_000,
            Self::Freq32000 => 32_000,
        }
    }
}

impl TryFrom<u32> for V4l2MpegAudioSamplingFreq {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Freq44100),
            1 => Ok(Self::Freq48000),
            2 => Ok(Self::Freq32000),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_audio_sampling_freq: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_AUDIO_ENCODING: u32 = V4L2_CID_MPEG_BASE + 101;
pub const V4L2_MPEG_AUDIO_ENCODING_LAYER_1: u32 = 0;
pub const V4L2_MPEG_AUDIO_ENCODING_LAYER_2: u32 = 1;
pub const V4L2_MPEG_AUDIO_ENCODING_LAYER_3: u32 = 2;
pub const V4L2_MPEG_AUDIO_ENCODING_AAC: u32 = 3;
pub const V4L2_MPEG_AUDIO_ENCODING_AC3: u32 = 4;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegAudioEncoding {
    Layer1 = V4L2_MPEG_AUDIO_ENCODING_LAYER_1,
    Layer2 = V4L2_MPEG_AUDIO_ENCODING_LAYER_2,
    Layer3 = V4L2_MPEG_AUDIO_ENCODING_LAYER_3,
    Aac = V4L2_MPEG_AUDIO_ENCODING_AAC,
    Ac3 = V4L2_MPEG_AUDIO_ENCODING_AC3,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_audio_encoding = V4l2MpegAudioEncoding;

impl TryFrom<u32> for V4l2MpegAudioEncoding {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Layer1),
            1 => Ok(Self::Layer2),
            2 => Ok(Self::Layer3),
            3 => Ok(Self::Aac),
            4 => Ok(Self::Ac3),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_audio_encoding: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_AUDIO_L1_BITRATE: u32 = V4L2_CID_MPEG_BASE + 102;
pub const V4L2_MPEG_AUDIO_L1_BITRATE_32K: u32 = 0;
pub const V4L2_MPEG_AUDIO_L1_BITRATE_64K: u32 = 1;
pub const V4L2_MPEG_AUDIO_L1_BITRATE_96K: u32 = 2;
pub const V4L2_MPEG_AUDIO_L1_BITRATE_128K: u32 = 3;
pub const V4L2_MPEG_AUDIO_L1_BITRATE_160K: u32 = 4;
pub const V4L2_MPEG_AUDIO_L1_BITRATE_192K: u32 = 5;
pub const V4L2_MPEG_AUDIO_L1_BITRATE_224K: u32 = 6;
pub const V4L2_MPEG_AUDIO_L1_BITRATE_256K: u32 = 7;
pub const V4L2_MPEG_AUDIO_L1_BITRATE_288K: u32 = 8;
pub const V4L2_MPEG_AUDIO_L1_BITRATE_320K: u32 = 9;
pub const V4L2_MPEG_AUDIO_L1_BITRATE_352K: u32 = 10;
pub const V4L2_MPEG_AUDIO_L1_BITRATE_384K: u32 = 11;
pub const V4L2_MPEG_AUDIO_L1_BITRATE_416K: u32 = 12;
pub const V4L2_MPEG_AUDIO_L1_BITRATE_448K: u32 = 13;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegAudioL1Bitrate {
    Bitrate32K = V4L2_MPEG_AUDIO_L1_BITRATE_32K,
    Bitrate64K = V4L2_MPEG_AUDIO_L1_BITRATE_64K,
    Bitrate96K = V4L2_MPEG_AUDIO_L1_BITRATE_96K,
    Bitrate128K = V4L2_MPEG_AUDIO_L1_BITRATE_128K,
    Bitrate160K = V4L2_MPEG_AUDIO_L1_BITRATE_160K,
    Bitrate192K = V4L2_MPEG_AUDIO_L1_BITRATE_192K,
    Bitrate224K = V4L2_MPEG_AUDIO_L1_BITRATE_224K,
    Bitrate256K = V4L2_MPEG_AUDIO_L1_BITRATE_256K,
    Bitrate288K = V4L2_MPEG_AUDIO_L1_BITRATE_288K,
    Bitrate320K = V4L2_MPEG_AUDIO_L1_BITRATE_320K,
    Bitrate352K = V4L2_MPEG_AUDIO_L1_BITRATE_352K,
    Bitrate384K = V4L2_MPEG_AUDIO_L1_BITRATE_384K,
    Bitrate416K = V4L2_MPEG_AUDIO_L1_BITRATE_416K,
    Bitrate448K = V4L2_MPEG_AUDIO_L1_BITRATE_448K,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_audio_l1_bitrate = V4l2MpegAudioL1Bitrate;

impl V4l2MpegAudioL1Bitrate {
    pub const fn kbps(self) -> u32 {
        (self as u32 + 1) * 32
    }
}

impl TryFrom<u32> for V4l2MpegAudioL1Bitrate {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Bitrate32K),
            1 => Ok(Self::Bitrate64K),
            2 => Ok(Self::Bitrate96K),
            3 => Ok(Self::Bitrate128K),
            4 => Ok(Self::Bitrate160K),
            5 => Ok(Self::Bitrate192K),
            6 => Ok(Self::Bitrate224K),
            7 => Ok(Self::Bitrate256K),
            8 => Ok(Self::Bitrate288K),
            9 => Ok(Self::Bitrate320K),
            10 => Ok(Self::Bitrate352K),
            11 => Ok(Self::Bitrate384K),
            12 => Ok(Self::Bitrate416K),
            13 => Ok(Self::Bitrate448K),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_audio_l1_bitrate: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_AUDIO_L2_BITRATE: u32 = V4L2_CID_MPEG_BASE + 103;
pub const V4L2_MPEG_AUDIO_L2_BITRATE_32K: u32 = 0;
pub const V4L2_MPEG_AUDIO_L2_BITRATE_48K: u32 = 1;
pub const V4L2_MPEG_AUDIO_L2_BITRATE_56K: u32 = 2;
pub const V4L2_MPEG_AUDIO_L2_BITRATE_64K: u32 = 3;
pub const V4L2_MPEG_AUDIO_L2_BITRATE_80K: u32 = 4;
pub const V4L2_MPEG_AUDIO_L2_BITRATE_96K: u32 = 5;
pub const V4L2_MPEG_AUDIO_L2_BITRATE_112K: u32 = 6;
pub const V4L2_MPEG_AUDIO_L2_BITRATE_128K: u32 = 7;
pub const V4L2_MPEG_AUDIO_L2_BITRATE_160K: u32 = 8;
pub const V4L2_MPEG_AUDIO_L2_BITRATE_192K: u32 = 9;
pub const V4L2_MPEG_AUDIO_L2_BITRATE_224K: u32 = 10;
pub const V4L2_MPEG_AUDIO_L2_BITRATE_256K: u32 = 11;
pub const V4L2_MPEG_AUDIO_L2_BITRATE_320K: u32 = 12;
pub const V4L2_MPEG_AUDIO_L2_BITRATE_384K: u32 = 13;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegAudioL2Bitrate {
    Bitrate32K = V4L2_MPEG_AUDIO_L2_BITRATE_32K,
    Bitrate48K = V4L2_MPEG_AUDIO_L2_BITRATE_48K,
    Bitrate56K = V4L2_MPEG_AUDIO_L2_BITRATE_56K,
    Bitrate64K = V4L2_MPEG_AUDIO_L2_BITRATE_64K,
    Bitrate80K = V4L2_MPEG_AUDIO_L2_BITRATE_80K,
    Bitrate96K = V4L2_MPEG_AUDIO_L2_BITRATE_96K,
    Bitrate112K = V4L2_MPEG_AUDIO_L2_BITRATE_112K,
    Bitrate128K = V4L2_MPEG_AUDIO_L2_BITRATE_128K,
    Bitrate160K = V4L2_MPEG_AUDIO_L2_BITRATE_160K,
    Bitrate192K = V4L2_MPEG_AUDIO_L2_BITRATE_192K,
    Bitrate224K = V4L2_MPEG_AUDIO_L2_BITRATE_224K,
    Bitrate256K = V4L2_MPEG_AUDIO_L2_BITRATE_256K,
    Bitrate320K = V4L2_MPEG_AUDIO_L2_BITRATE_320K,
    Bitrate384K = V4L2_MPEG_AUDIO_L2_BITRATE_384K,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_audio_l2_bitrate = V4l2MpegAudioL2Bitrate;

impl V4l2MpegAudioL2Bitrate {
    pub const fn kbps(self) -> u32 {
        match self {
            Self::Bitrate32K => 32,
            Self::Bitrate48K => 48,
            Self::Bitrate56K => 56,
            Self::Bitrate64K => 64,
            Self::Bitrate80K => 80,
            Self::Bitrate96K => 96,
            Self::Bitrate112K => 112,
            Self::Bitrate128K => 128,
            Self::Bitrate160K => 160,
            Self::Bitrate192K => 192,
            Self::Bitrate224K => 224,
            Self::Bitrate256K => 256,
            Self::Bitrate320K => 320,
            Self::Bitrate384K => 384,
        }
    }
}

impl TryFrom<u32> for V4l2MpegAudioL2Bitrate {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Bitrate32K),
            1 => Ok(Self::Bitrate48K),
            2 => Ok(Self::Bitrate56K),
            3 => Ok(Self::Bitrate64K),
            4 => Ok(Self::Bitrate80K),
            5 => Ok(Self::Bitrate96K),
            6 => Ok(Self::Bitrate112K),
            7 => Ok(Self::Bitrate128K),
            8 => Ok(Self::Bitrate160K),
            9 => Ok(Self::Bitrate192K),
            10 => Ok(Self::Bitrate224K),
            11 => Ok(Self::Bitrate256K),
            12 => Ok(Self::Bitrate320K),
            13 => Ok(Self::Bitrate384K),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_audio_l2_bitrate: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_AUDIO_L3_BITRATE: u32 = V4L2_CID_MPEG_BASE + 104;
pub const V4L2_MPEG_AUDIO_L3_BITRATE_32K: u32 = 0;
pub const V4L2_MPEG_AUDIO_L3_BITRATE_40K: u32 = 1;
pub const V4L2_MPEG_AUDIO_L3_BITRATE_48K: u32 = 2;
pub const V4L2_MPEG_AUDIO_L3_BITRATE_56K: u32 = 3;
pub const V4L2_MPEG_AUDIO_L3_BITRATE_64K: u32 = 4;
pub const V4L2_MPEG_AUDIO_L3_BITRATE_80K: u32 = 5;
pub const V4L2_MPEG_AUDIO_L3_BITRATE_96K: u32 = 6;
pub const V4L2_MPEG_AUDIO_L3_BITRATE_112K: u32 = 7;
pub const V4L2_MPEG_AUDIO_L3_BITRATE_128K: u32 = 8;
pub const V4L2_MPEG_AUDIO_L3_BITRATE_160K: u32 = 9;
pub const V4L2_MPEG_AUDIO_L3_BITRATE_192K: u32 = 10;
pub const V4L2_MPEG_AUDIO_L3_BITRATE_224K: u32 = 11;
pub const V4L2_MPEG_AUDIO_L3_BITRATE_256K: u32 = 12;
pub const V4L2_MPEG_AUDIO_L3_BITRATE_320K: u32 = 13;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegAudioL3Bitrate {
    Bitrate32K = V4L2_MPEG_AUDIO_L3_BITRATE_32K,
    Bitrate40K = V4L2_MPEG_AUDIO_L3_BITRATE_40K,
    Bitrate48K = V4L2_MPEG_AUDIO_L3_BITRATE_48K,
    Bitrate56K = V4L2_MPEG_AUDIO_L3_BITRATE_56K,
    Bitrate64K = V4L2_MPEG_AUDIO_L3_BITRATE_64K,
    Bitrate80K = V4L2_MPEG_AUDIO_L3_BITRATE_80K,
    Bitrate96K = V4L2_MPEG_AUDIO_L3_BITRATE_96K,
    Bitrate112K = V4L2_MPEG_AUDIO_L3_BITRATE_112K,
    Bitrate128K = V4L2_MPEG_AUDIO_L3_BITRATE_128K,
    Bitrate160K = V4L2_MPEG_AUDIO_L3_BITRATE_160K,
    Bitrate192K = V4L2_MPEG_AUDIO_L3_BITRATE_192K,
    Bitrate224K = V4L2_MPEG_AUDIO_L3_BITRATE_224K,
    Bitrate256K = V4L2_MPEG_AUDIO_L3_BITRATE_256K,
    Bitrate320K = V4L2_MPEG_AUDIO_L3_BITRATE_320K,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_audio_l3_bitrate = V4l2MpegAudioL3Bitrate;

impl V4l2MpegAudioL3Bitrate {
    pub const fn kbps(self) -> u32 {
        match self {
            Self::Bitrate32K => 32,
            Self::Bitrate40K => 40,
            Self::Bitrate48K => 48,
            Self::Bitrate56K => 56,
            Self::Bitrate64K => 64,
            Self::Bitrate80K => 80,
            Self::Bitrate96K => 96,
            Self::Bitrate112K => 112,
            Self::Bitrate128K => 128,
            Self::Bitrate160K => 160,
            Self::Bitrate192K => 192,
            Self::Bitrate224K => 224,
            Self::Bitrate256K => 256,
            Self::Bitrate320K => 320,
        }
    }
}

impl TryFrom<u32> for V4l2MpegAudioL3Bitrate {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Bitrate32K),
            1 => Ok(Self::Bitrate40K),
            2 => Ok(Self::Bitrate48K),
            3 => Ok(Self::Bitrate56K),
            4 => Ok(Self::Bitrate64K),
            5 => Ok(Self::Bitrate80K),
            6 => Ok(Self::Bitrate96K),
            7 => Ok(Self::Bitrate112K),
            8 => Ok(Self::Bitrate128K),
            9 => Ok(Self::Bitrate160K),
            10 => Ok(Self::Bitrate192K),
            11 => Ok(Self::Bitrate224K),
            12 => Ok(Self::Bitrate256K),
            13 => Ok(Self::Bitrate320K),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_audio_l3_bitrate: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_AUDIO_MODE: u32 = V4L2_CID_MPEG_BASE + 105;
pub const V4L2_MPEG_AUDIO_MODE_STEREO: u32 = 0;
pub const V4L2_MPEG_AUDIO_MODE_JOINT_STEREO: u32 = 1;
pub const V4L2_MPEG_AUDIO_MODE_DUAL: u32 = 2;
pub const V4L2_MPEG_AUDIO_MODE_MONO: u32 = 3;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegAudioMode {
    Stereo = V4L2_MPEG_AUDIO_MODE_STEREO,
    JointStereo = V4L2_MPEG_AUDIO_MODE_JOINT_STEREO,
    Dual = V4L2_MPEG_AUDIO_MODE_DUAL,
    Mono = V4L2_MPEG_AUDIO_MODE_MONO,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_audio_mode = V4l2MpegAudioMode;

impl TryFrom<u32> for V4l2MpegAudioMode {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Stereo),
            1 => Ok(Self::JointStereo),
            2 => Ok(Self::Dual),
            3 => Ok(Self::Mono),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_audio_mode: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_AUDIO_MODE_EXTENSION: u32 = V4L2_CID_MPEG_BASE + 106;
pub const V4L2_MPEG_AUDIO_MODE_EXTENSION_BOUND_4: u32 = 0;
pub const V4L2_MPEG_AUDIO_MODE_EXTENSION_BOUND_8: u32 = 1;
pub const V4L2_MPEG_AUDIO_MODE_EXTENSION_BOUND_12: u32 = 2;
pub const V4L2_MPEG_AUDIO_MODE_EXTENSION_BOUND_16: u32 = 3;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegAudioModeExtension {
    Bound4 = V4L2_MPEG_AUDIO_MODE_EXTENSION_BOUND_4,
    Bound8 = V4L2_MPEG_AUDIO_MODE_EXTENSION_BOUND_8,
    Bound12 = V4L2_MPEG_AUDIO_MODE_EXTENSION_BOUND_12,
    Bound16 = V4L2_MPEG_AUDIO_MODE_EXTENSION_BOUND_16,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_audio_mode_extension = V4l2MpegAudioModeExtension;

impl TryFrom<u32> for V4l2MpegAudioModeExtension {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Bound4),
            1 => Ok(Self::Bound8),
            2 => Ok(Self::Bound12),
            3 => Ok(Self::Bound16),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_audio_mode_extension: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_AUDIO_EMPHASIS: u32 = V4L2_CID_MPEG_BASE + 107;
pub const V4L2_MPEG_AUDIO_EMPHASIS_NONE: u32 = 0;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_AUDIO_EMPHASIS_50_DIV_15_uS: u32 = 1;
pub const V4L2_MPEG_AUDIO_EMPHASIS_CCITT_J17: u32 = 2;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegAudioEmphasis {
    None = V4L2_MPEG_AUDIO_EMPHASIS_NONE,
    Emphasis50Div15Us = V4L2_MPEG_AUDIO_EMPHASIS_50_DIV_15_uS,
    CcittJ17 = V4L2_MPEG_AUDIO_EMPHASIS_CCITT_J17,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_audio_emphasis = V4l2MpegAudioEmphasis;

impl TryFrom<u32> for V4l2MpegAudioEmphasis {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::None),
            1 => Ok(Self::Emphasis50Div15Us),
            2 => Ok(Self::CcittJ17),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_audio_emphasis: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_AUDIO_CRC: u32 = V4L2_CID_MPEG_BASE + 108;
pub const V4L2_MPEG_AUDIO_CRC_NONE: u32 = 0;
pub const V4L2_MPEG_AUDIO_CRC_CRC16: u32 = 1;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegAudioCrc {
    None = V4L2_MPEG_AUDIO_CRC_NONE,
    Crc16 = V4L2_MPEG_AUDIO_CRC_CRC16,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_audio_crc = V4l2MpegAudioCrc;

impl TryFrom<u32> for V4l2MpegAudioCrc {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::None),
            1 => Ok(Self::Crc16),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_audio_crc: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_AUDIO_MUTE: u32 = V4L2_CID_MPEG_BASE + 109;
pub const V4L2_CID_MPEG_AUDIO_AAC_BITRATE: u32 = V4L2_CID_MPEG_BASE + 110;

pub const V4L2_CID_MPEG_AUDIO_AC3_BITRATE: u32 = V4L2_CID_MPEG_BASE + 111;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_32K: u32 = 0;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_40K: u32 = 1;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_48K: u32 = 2;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_56K: u32 = 3;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_64K: u32 = 4;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_80K: u32 = 5;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_96K: u32 = 6;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_112K: u32 = 7;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_128K: u32 = 8;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_160K: u32 = 9;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_192K: u32 = 10;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_224K: u32 = 11;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_256K: u32 = 12;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_320K: u32 = 13;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_384K: u32 = 14;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_448K: u32 = 15;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_512K: u32 = 16;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_576K: u32 = 17;
pub const V4L2_MPEG_AUDIO_AC3_BITRATE_640K: u32 = 18;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegAudioAc3Bitrate {
    Bitrate32K = V4L2_MPEG_AUDIO_AC3_BITRATE_32K,
    Bitrate40K = V4L2_MPEG_AUDIO_AC3_BITRATE_40K,
    Bitrate48K = V4L2_MPEG_AUDIO_AC3_BITRATE_48K,
    Bitrate56K = V4L2_MPEG_AUDIO_AC3_BITRATE_56K,
    Bitrate64K = V4L2_MPEG_AUDIO_AC3_BITRATE_64K,
    Bitrate80K = V4L2_MPEG_AUDIO_AC3_BITRATE_80K,
    Bitrate96K = V4L2_MPEG_AUDIO_AC3_BITRATE_96K,
    Bitrate112K = V4L2_MPEG_AUDIO_AC3_BITRATE_112K,
    Bitrate128K = V4L2_MPEG_AUDIO_AC3_BITRATE_128K,
    Bitrate160K = V4L2_MPEG_AUDIO_AC3_BITRATE_160K,
    Bitrate192K = V4L2_MPEG_AUDIO_AC3_BITRATE_192K,
    Bitrate224K = V4L2_MPEG_AUDIO_AC3_BITRATE_224K,
    Bitrate256K = V4L2_MPEG_AUDIO_AC3_BITRATE_256K,
    Bitrate320K = V4L2_MPEG_AUDIO_AC3_BITRATE_320K,
    Bitrate384K = V4L2_MPEG_AUDIO_AC3_BITRATE_384K,
    Bitrate448K = V4L2_MPEG_AUDIO_AC3_BITRATE_448K,
    Bitrate512K = V4L2_MPEG_AUDIO_AC3_BITRATE_512K,
    Bitrate576K = V4L2_MPEG_AUDIO_AC3_BITRATE_576K,
    Bitrate640K = V4L2_MPEG_AUDIO_AC3_BITRATE_640K,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_audio_ac3_bitrate = V4l2MpegAudioAc3Bitrate;

impl V4l2MpegAudioAc3Bitrate {
    pub const fn kbps(self) -> u32 {
        match self {
            Self::Bitrate32K => 32,
            Self::Bitrate40K => 40,
            Self::Bitrate48K => 48,
            Self::Bitrate56K => 56,
            Self::Bitrate64K => 64,
            Self::Bitrate80K => 80,
            Self::Bitrate96K => 96,
            Self::Bitrate112K => 112,
            Self::Bitrate128K => 128,
            Self::Bitrate160K => 160,
            Self::Bitrate192K => 192,
            Self::Bitrate224K => 224,
            Self::Bitrate256K => 256,
            Self::Bitrate320K => 320,
            Self::Bitrate384K => 384,
            Self::Bitrate448K => 448,
            Self::Bitrate512K => 512,
            Self::Bitrate576K => 576,
            Self::Bitrate640K => 640,
        }
    }
}

impl TryFrom<u32> for V4l2MpegAudioAc3Bitrate {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Bitrate32K),
            1 => Ok(Self::Bitrate40K),
            2 => Ok(Self::Bitrate48K),
            3 => Ok(Self::Bitrate56K),
            4 => Ok(Self::Bitrate64K),
            5 => Ok(Self::Bitrate80K),
            6 => Ok(Self::Bitrate96K),
            7 => Ok(Self::Bitrate112K),
            8 => Ok(Self::Bitrate128K),
            9 => Ok(Self::Bitrate160K),
            10 => Ok(Self::Bitrate192K),
            11 => Ok(Self::Bitrate224K),
            12 => Ok(Self::Bitrate256K),
            13 => Ok(Self::Bitrate320K),
            14 => Ok(Self::Bitrate384K),
            15 => Ok(Self::Bitrate448K),
            16 => Ok(Self::Bitrate512K),
            17 => Ok(Self::Bitrate576K),
            18 => Ok(Self::Bitrate640K),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_audio_ac3_bitrate: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_AUDIO_DEC_PLAYBACK: u32 = V4L2_CID_MPEG_BASE + 112;
pub const V4L2_MPEG_AUDIO_DEC_PLAYBACK_AUTO: u32 = 0;
pub const V4L2_MPEG_AUDIO_DEC_PLAYBACK_STEREO: u32 = 1;
pub const V4L2_MPEG_AUDIO_DEC_PLAYBACK_LEFT: u32 = 2;
pub const V4L2_MPEG_AUDIO_DEC_PLAYBACK_RIGHT: u32 = 3;
pub const V4L2_MPEG_AUDIO_DEC_PLAYBACK_MONO: u32 = 4;
pub const V4L2_MPEG_AUDIO_DEC_PLAYBACK_SWAPPED_STEREO: u32 = 5;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegAudioDecPlayback {
    Auto = V4L2_MPEG_AUDIO_DEC_PLAYBACK_AUTO,
    Stereo = V4L2_MPEG_AUDIO_DEC_PLAYBACK_STEREO,
    Left = V4L2_MPEG_AUDIO_DEC_PLAYBACK_LEFT,
    Right = V4L2_MPEG_AUDIO_DEC_PLAYBACK_RIGHT,
    Mono = V4L2_MPEG_AUDIO_DEC_PLAYBACK_MONO,
    SwappedStereo = V4L2_MPEG_AUDIO_DEC_PLAYBACK_SWAPPED_STEREO,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_audio_dec_playback = V4l2MpegAudioDecPlayback;

impl TryFrom<u32> for V4l2MpegAudioDecPlayback {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Auto),
            1 => Ok(Self::Stereo),
            2 => Ok(Self::Left),
            3 => Ok(Self::Right),
            4 => Ok(Self::Mono),
            5 => Ok(Self::SwappedStereo),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_audio_dec_playback: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_AUDIO_DEC_MULTILINGUAL_PLAYBACK: u32 = V4L2_CID_MPEG_BASE + 113;

// MPEG video controls specific to multiplexed streams
pub const V4L2_CID_MPEG_VIDEO_ENCODING: u32 = V4L2_CID_MPEG_BASE + 200;
pub const V4L2_MPEG_VIDEO_ENCODING_MPEG_1: u32 = 0;
pub const V4L2_MPEG_VIDEO_ENCODING_MPEG_2: u32 = 1;
pub const V4L2_MPEG_VIDEO_ENCODING_MPEG_4_AVC: u32 = 2;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegVideoEncoding {
    Mpeg1 = V4L2_MPEG_VIDEO_ENCODING_MPEG_1,
    Mpeg2 = V4L2_MPEG_VIDEO_ENCODING_MPEG_2,
    Mpeg4Avc = V4L2_MPEG_VIDEO_ENCODING_MPEG_4_AVC,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_video_encoding = V4l2MpegVideoEncoding;

impl TryFrom<u32> for V4l2MpegVideoEncoding {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Mpeg1),
            1 => Ok(Self::Mpeg2),
            2 => Ok(Self::Mpeg4Avc),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_video_encoding: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_VIDEO_ASPECT: u32 = V4L2_CID_MPEG_BASE + 201;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_ASPECT_1x1: u32 = 0;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_ASPECT_4x3: u32 = 1;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_ASPECT_16x9: u32 = 2;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_ASPECT_221x100: u32 = 3;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegVideoAspect {
    Aspect1x1 = V4L2_MPEG_VIDEO_ASPECT_1x1,
    Aspect4x3 = V4L2_MPEG_VIDEO_ASPECT_4x3,
    Aspect16x9 = V4L2_MPEG_VIDEO_ASPECT_16x9,
    Aspect221x100 = V4L2_MPEG_VIDEO_ASPECT_221x100,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_video_aspect = V4l2MpegVideoAspect;

impl V4l2MpegVideoAspect {
    /// Returns the display aspect ratio as a `VlcRational`.
    pub const fn rational(self) -> VlcRational {
        match self {
            Self::Aspect1x1 => VlcRational::new(1, 1),
            Self::Aspect4x3 => VlcRational::new(4, 3),
            Self::Aspect16x9 => VlcRational::new(16, 9),
            Self::Aspect221x100 => VlcRational::new(221, 100),
        }
    }
}

impl TryFrom<u32> for V4l2MpegVideoAspect {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Aspect1x1),
            1 => Ok(Self::Aspect4x3),
            2 => Ok(Self::Aspect16x9),
            3 => Ok(Self::Aspect221x100),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_video_aspect: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_VIDEO_B_FRAMES: u32 = V4L2_CID_MPEG_BASE + 202;
pub const V4L2_CID_MPEG_VIDEO_GOP_SIZE: u32 = V4L2_CID_MPEG_BASE + 203;
pub const V4L2_CID_MPEG_VIDEO_GOP_CLOSURE: u32 = V4L2_CID_MPEG_BASE + 204;
pub const V4L2_CID_MPEG_VIDEO_PULLDOWN: u32 = V4L2_CID_MPEG_BASE + 205;

pub const V4L2_CID_MPEG_VIDEO_BITRATE_MODE: u32 = V4L2_CID_MPEG_BASE + 206;
pub const V4L2_MPEG_VIDEO_BITRATE_MODE_VBR: u32 = 0;
pub const V4L2_MPEG_VIDEO_BITRATE_MODE_CBR: u32 = 1;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegVideoBitrateMode {
    Vbr = V4L2_MPEG_VIDEO_BITRATE_MODE_VBR,
    Cbr = V4L2_MPEG_VIDEO_BITRATE_MODE_CBR,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_video_bitrate_mode = V4l2MpegVideoBitrateMode;

impl TryFrom<u32> for V4l2MpegVideoBitrateMode {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Vbr),
            1 => Ok(Self::Cbr),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_video_bitrate_mode: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_VIDEO_BITRATE: u32 = V4L2_CID_MPEG_BASE + 207;
pub const V4L2_CID_MPEG_VIDEO_BITRATE_PEAK: u32 = V4L2_CID_MPEG_BASE + 208;
pub const V4L2_CID_MPEG_VIDEO_TEMPORAL_DECIMATION: u32 = V4L2_CID_MPEG_BASE + 209;
pub const V4L2_CID_MPEG_VIDEO_MUTE: u32 = V4L2_CID_MPEG_BASE + 210;
pub const V4L2_CID_MPEG_VIDEO_MUTE_YUV: u32 = V4L2_CID_MPEG_BASE + 211;
pub const V4L2_CID_MPEG_VIDEO_DECODER_SLICE_INTERFACE: u32 = V4L2_CID_MPEG_BASE + 212;
pub const V4L2_CID_MPEG_VIDEO_DECODER_MPEG4_DEBLOCK_FILTER: u32 = V4L2_CID_MPEG_BASE + 213;
pub const V4L2_CID_MPEG_VIDEO_CYCLIC_INTRA_REFRESH_MB: u32 = V4L2_CID_MPEG_BASE + 214;
pub const V4L2_CID_MPEG_VIDEO_FRAME_RC_ENABLE: u32 = V4L2_CID_MPEG_BASE + 215;

pub const V4L2_CID_MPEG_VIDEO_HEADER_MODE: u32 = V4L2_CID_MPEG_BASE + 216;
pub const V4L2_MPEG_VIDEO_HEADER_MODE_SEPARATE: u32 = 0;
pub const V4L2_MPEG_VIDEO_HEADER_MODE_JOINED_WITH_1ST_FRAME: u32 = 1;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegVideoHeaderMode {
    Separate = V4L2_MPEG_VIDEO_HEADER_MODE_SEPARATE,
    JoinedWith1stFrame = V4L2_MPEG_VIDEO_HEADER_MODE_JOINED_WITH_1ST_FRAME,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_video_header_mode = V4l2MpegVideoHeaderMode;

impl TryFrom<u32> for V4l2MpegVideoHeaderMode {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Separate),
            1 => Ok(Self::JoinedWith1stFrame),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_video_header_mode: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_VIDEO_MAX_REF_PIC: u32 = V4L2_CID_MPEG_BASE + 217;
pub const V4L2_CID_MPEG_VIDEO_MB_RC_ENABLE: u32 = V4L2_CID_MPEG_BASE + 218;
pub const V4L2_CID_MPEG_VIDEO_MULTI_SLICE_MAX_BYTES: u32 = V4L2_CID_MPEG_BASE + 219;
pub const V4L2_CID_MPEG_VIDEO_MULTI_SLICE_MAX_MB: u32 = V4L2_CID_MPEG_BASE + 220;

pub const V4L2_CID_MPEG_VIDEO_MULTI_SLICE_MODE: u32 = V4L2_CID_MPEG_BASE + 221;
pub const V4L2_MPEG_VIDEO_MULTI_SLICE_MODE_SINGLE: u32 = 0;
/// Note: upstream Linux `v4l2-controls.h` spells `SICE` instead of `SLICE`.
pub const V4L2_MPEG_VIDEO_MULTI_SICE_MODE_MAX_MB: u32 = 1;
/// Note: upstream Linux `v4l2-controls.h` spells `SICE` instead of `SLICE`.
pub const V4L2_MPEG_VIDEO_MULTI_SICE_MODE_MAX_BYTES: u32 = 2;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegVideoMultiSliceMode {
    Single = V4L2_MPEG_VIDEO_MULTI_SLICE_MODE_SINGLE,
    MaxMb = V4L2_MPEG_VIDEO_MULTI_SICE_MODE_MAX_MB,
    MaxBytes = V4L2_MPEG_VIDEO_MULTI_SICE_MODE_MAX_BYTES,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_video_multi_slice_mode = V4l2MpegVideoMultiSliceMode;

impl TryFrom<u32> for V4l2MpegVideoMultiSliceMode {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Single),
            1 => Ok(Self::MaxMb),
            2 => Ok(Self::MaxBytes),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_video_multi_slice_mode: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_VIDEO_VBV_SIZE: u32 = V4L2_CID_MPEG_BASE + 222;
pub const V4L2_CID_MPEG_VIDEO_DEC_PTS: u32 = V4L2_CID_MPEG_BASE + 223;
pub const V4L2_CID_MPEG_VIDEO_DEC_FRAME: u32 = V4L2_CID_MPEG_BASE + 224;
pub const V4L2_CID_MPEG_VIDEO_VBV_DELAY: u32 = V4L2_CID_MPEG_BASE + 225;

pub const V4L2_CID_MPEG_VIDEO_H263_I_FRAME_QP: u32 = V4L2_CID_MPEG_BASE + 300;
pub const V4L2_CID_MPEG_VIDEO_H263_P_FRAME_QP: u32 = V4L2_CID_MPEG_BASE + 301;
pub const V4L2_CID_MPEG_VIDEO_H263_B_FRAME_QP: u32 = V4L2_CID_MPEG_BASE + 302;
pub const V4L2_CID_MPEG_VIDEO_H263_MIN_QP: u32 = V4L2_CID_MPEG_BASE + 303;
pub const V4L2_CID_MPEG_VIDEO_H263_MAX_QP: u32 = V4L2_CID_MPEG_BASE + 304;

pub const V4L2_CID_MPEG_VIDEO_H264_I_FRAME_QP: u32 = V4L2_CID_MPEG_BASE + 350;
pub const V4L2_CID_MPEG_VIDEO_H264_P_FRAME_QP: u32 = V4L2_CID_MPEG_BASE + 351;
pub const V4L2_CID_MPEG_VIDEO_H264_B_FRAME_QP: u32 = V4L2_CID_MPEG_BASE + 352;
pub const V4L2_CID_MPEG_VIDEO_H264_MIN_QP: u32 = V4L2_CID_MPEG_BASE + 353;
pub const V4L2_CID_MPEG_VIDEO_H264_MAX_QP: u32 = V4L2_CID_MPEG_BASE + 354;
pub const V4L2_CID_MPEG_VIDEO_H264_8X8_TRANSFORM: u32 = V4L2_CID_MPEG_BASE + 355;
pub const V4L2_CID_MPEG_VIDEO_H264_CPB_SIZE: u32 = V4L2_CID_MPEG_BASE + 356;

pub const V4L2_CID_MPEG_VIDEO_H264_ENTROPY_MODE: u32 = V4L2_CID_MPEG_BASE + 357;
pub const V4L2_MPEG_VIDEO_H264_ENTROPY_MODE_CAVLC: u32 = 0;
pub const V4L2_MPEG_VIDEO_H264_ENTROPY_MODE_CABAC: u32 = 1;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegVideoH264EntropyMode {
    Cavlc = V4L2_MPEG_VIDEO_H264_ENTROPY_MODE_CAVLC,
    Cabac = V4L2_MPEG_VIDEO_H264_ENTROPY_MODE_CABAC,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_video_h264_entropy_mode = V4l2MpegVideoH264EntropyMode;

impl TryFrom<u32> for V4l2MpegVideoH264EntropyMode {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Cavlc),
            1 => Ok(Self::Cabac),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_video_h264_entropy_mode: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_VIDEO_H264_I_PERIOD: u32 = V4L2_CID_MPEG_BASE + 358;

pub const V4L2_CID_MPEG_VIDEO_H264_LEVEL: u32 = V4L2_CID_MPEG_BASE + 359;
pub const V4L2_MPEG_VIDEO_H264_LEVEL_1_0: u32 = 0;
pub const V4L2_MPEG_VIDEO_H264_LEVEL_1B: u32 = 1;
pub const V4L2_MPEG_VIDEO_H264_LEVEL_1_1: u32 = 2;
pub const V4L2_MPEG_VIDEO_H264_LEVEL_1_2: u32 = 3;
pub const V4L2_MPEG_VIDEO_H264_LEVEL_1_3: u32 = 4;
pub const V4L2_MPEG_VIDEO_H264_LEVEL_2_0: u32 = 5;
pub const V4L2_MPEG_VIDEO_H264_LEVEL_2_1: u32 = 6;
pub const V4L2_MPEG_VIDEO_H264_LEVEL_2_2: u32 = 7;
pub const V4L2_MPEG_VIDEO_H264_LEVEL_3_0: u32 = 8;
pub const V4L2_MPEG_VIDEO_H264_LEVEL_3_1: u32 = 9;
pub const V4L2_MPEG_VIDEO_H264_LEVEL_3_2: u32 = 10;
pub const V4L2_MPEG_VIDEO_H264_LEVEL_4_0: u32 = 11;
pub const V4L2_MPEG_VIDEO_H264_LEVEL_4_1: u32 = 12;
pub const V4L2_MPEG_VIDEO_H264_LEVEL_4_2: u32 = 13;
pub const V4L2_MPEG_VIDEO_H264_LEVEL_5_0: u32 = 14;
pub const V4L2_MPEG_VIDEO_H264_LEVEL_5_1: u32 = 15;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegVideoH264Level {
    Level1_0 = V4L2_MPEG_VIDEO_H264_LEVEL_1_0,
    Level1b = V4L2_MPEG_VIDEO_H264_LEVEL_1B,
    Level1_1 = V4L2_MPEG_VIDEO_H264_LEVEL_1_1,
    Level1_2 = V4L2_MPEG_VIDEO_H264_LEVEL_1_2,
    Level1_3 = V4L2_MPEG_VIDEO_H264_LEVEL_1_3,
    Level2_0 = V4L2_MPEG_VIDEO_H264_LEVEL_2_0,
    Level2_1 = V4L2_MPEG_VIDEO_H264_LEVEL_2_1,
    Level2_2 = V4L2_MPEG_VIDEO_H264_LEVEL_2_2,
    Level3_0 = V4L2_MPEG_VIDEO_H264_LEVEL_3_0,
    Level3_1 = V4L2_MPEG_VIDEO_H264_LEVEL_3_1,
    Level3_2 = V4L2_MPEG_VIDEO_H264_LEVEL_3_2,
    Level4_0 = V4L2_MPEG_VIDEO_H264_LEVEL_4_0,
    Level4_1 = V4L2_MPEG_VIDEO_H264_LEVEL_4_1,
    Level4_2 = V4L2_MPEG_VIDEO_H264_LEVEL_4_2,
    Level5_0 = V4L2_MPEG_VIDEO_H264_LEVEL_5_0,
    Level5_1 = V4L2_MPEG_VIDEO_H264_LEVEL_5_1,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_video_h264_level = V4l2MpegVideoH264Level;

impl TryFrom<u32> for V4l2MpegVideoH264Level {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Level1_0),
            1 => Ok(Self::Level1b),
            2 => Ok(Self::Level1_1),
            3 => Ok(Self::Level1_2),
            4 => Ok(Self::Level1_3),
            5 => Ok(Self::Level2_0),
            6 => Ok(Self::Level2_1),
            7 => Ok(Self::Level2_2),
            8 => Ok(Self::Level3_0),
            9 => Ok(Self::Level3_1),
            10 => Ok(Self::Level3_2),
            11 => Ok(Self::Level4_0),
            12 => Ok(Self::Level4_1),
            13 => Ok(Self::Level4_2),
            14 => Ok(Self::Level5_0),
            15 => Ok(Self::Level5_1),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_video_h264_level: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_VIDEO_H264_LOOP_FILTER_ALPHA: u32 = V4L2_CID_MPEG_BASE + 360;
pub const V4L2_CID_MPEG_VIDEO_H264_LOOP_FILTER_BETA: u32 = V4L2_CID_MPEG_BASE + 361;

pub const V4L2_CID_MPEG_VIDEO_H264_LOOP_FILTER_MODE: u32 = V4L2_CID_MPEG_BASE + 362;
pub const V4L2_MPEG_VIDEO_H264_LOOP_FILTER_MODE_ENABLED: u32 = 0;
pub const V4L2_MPEG_VIDEO_H264_LOOP_FILTER_MODE_DISABLED: u32 = 1;
pub const V4L2_MPEG_VIDEO_H264_LOOP_FILTER_MODE_DISABLED_AT_SLICE_BOUNDARY: u32 = 2;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegVideoH264LoopFilterMode {
    Enabled = V4L2_MPEG_VIDEO_H264_LOOP_FILTER_MODE_ENABLED,
    Disabled = V4L2_MPEG_VIDEO_H264_LOOP_FILTER_MODE_DISABLED,
    DisabledAtSliceBoundary = V4L2_MPEG_VIDEO_H264_LOOP_FILTER_MODE_DISABLED_AT_SLICE_BOUNDARY,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_video_h264_loop_filter_mode = V4l2MpegVideoH264LoopFilterMode;

impl TryFrom<u32> for V4l2MpegVideoH264LoopFilterMode {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Enabled),
            1 => Ok(Self::Disabled),
            2 => Ok(Self::DisabledAtSliceBoundary),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_video_h264_loop_filter_mode: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_VIDEO_H264_PROFILE: u32 = V4L2_CID_MPEG_BASE + 363;
pub const V4L2_MPEG_VIDEO_H264_PROFILE_BASELINE: u32 = 0;
pub const V4L2_MPEG_VIDEO_H264_PROFILE_CONSTRAINED_BASELINE: u32 = 1;
pub const V4L2_MPEG_VIDEO_H264_PROFILE_MAIN: u32 = 2;
pub const V4L2_MPEG_VIDEO_H264_PROFILE_EXTENDED: u32 = 3;
pub const V4L2_MPEG_VIDEO_H264_PROFILE_HIGH: u32 = 4;
pub const V4L2_MPEG_VIDEO_H264_PROFILE_HIGH_10: u32 = 5;
pub const V4L2_MPEG_VIDEO_H264_PROFILE_HIGH_422: u32 = 6;
pub const V4L2_MPEG_VIDEO_H264_PROFILE_HIGH_444_PREDICTIVE: u32 = 7;
pub const V4L2_MPEG_VIDEO_H264_PROFILE_HIGH_10_INTRA: u32 = 8;
pub const V4L2_MPEG_VIDEO_H264_PROFILE_HIGH_422_INTRA: u32 = 9;
pub const V4L2_MPEG_VIDEO_H264_PROFILE_HIGH_444_INTRA: u32 = 10;
pub const V4L2_MPEG_VIDEO_H264_PROFILE_CAVLC_444_INTRA: u32 = 11;
pub const V4L2_MPEG_VIDEO_H264_PROFILE_SCALABLE_BASELINE: u32 = 12;
pub const V4L2_MPEG_VIDEO_H264_PROFILE_SCALABLE_HIGH: u32 = 13;
pub const V4L2_MPEG_VIDEO_H264_PROFILE_SCALABLE_HIGH_INTRA: u32 = 14;
pub const V4L2_MPEG_VIDEO_H264_PROFILE_STEREO_HIGH: u32 = 15;
pub const V4L2_MPEG_VIDEO_H264_PROFILE_MULTIVIEW_HIGH: u32 = 16;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegVideoH264Profile {
    Baseline = V4L2_MPEG_VIDEO_H264_PROFILE_BASELINE,
    ConstrainedBaseline = V4L2_MPEG_VIDEO_H264_PROFILE_CONSTRAINED_BASELINE,
    Main = V4L2_MPEG_VIDEO_H264_PROFILE_MAIN,
    Extended = V4L2_MPEG_VIDEO_H264_PROFILE_EXTENDED,
    High = V4L2_MPEG_VIDEO_H264_PROFILE_HIGH,
    High10 = V4L2_MPEG_VIDEO_H264_PROFILE_HIGH_10,
    High422 = V4L2_MPEG_VIDEO_H264_PROFILE_HIGH_422,
    High444Predictive = V4L2_MPEG_VIDEO_H264_PROFILE_HIGH_444_PREDICTIVE,
    High10Intra = V4L2_MPEG_VIDEO_H264_PROFILE_HIGH_10_INTRA,
    High422Intra = V4L2_MPEG_VIDEO_H264_PROFILE_HIGH_422_INTRA,
    High444Intra = V4L2_MPEG_VIDEO_H264_PROFILE_HIGH_444_INTRA,
    Cavlc444Intra = V4L2_MPEG_VIDEO_H264_PROFILE_CAVLC_444_INTRA,
    ScalableBaseline = V4L2_MPEG_VIDEO_H264_PROFILE_SCALABLE_BASELINE,
    ScalableHigh = V4L2_MPEG_VIDEO_H264_PROFILE_SCALABLE_HIGH,
    ScalableHighIntra = V4L2_MPEG_VIDEO_H264_PROFILE_SCALABLE_HIGH_INTRA,
    StereoHigh = V4L2_MPEG_VIDEO_H264_PROFILE_STEREO_HIGH,
    MultiviewHigh = V4L2_MPEG_VIDEO_H264_PROFILE_MULTIVIEW_HIGH,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_video_h264_profile = V4l2MpegVideoH264Profile;

impl TryFrom<u32> for V4l2MpegVideoH264Profile {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Baseline),
            1 => Ok(Self::ConstrainedBaseline),
            2 => Ok(Self::Main),
            3 => Ok(Self::Extended),
            4 => Ok(Self::High),
            5 => Ok(Self::High10),
            6 => Ok(Self::High422),
            7 => Ok(Self::High444Predictive),
            8 => Ok(Self::High10Intra),
            9 => Ok(Self::High422Intra),
            10 => Ok(Self::High444Intra),
            11 => Ok(Self::Cavlc444Intra),
            12 => Ok(Self::ScalableBaseline),
            13 => Ok(Self::ScalableHigh),
            14 => Ok(Self::ScalableHighIntra),
            15 => Ok(Self::StereoHigh),
            16 => Ok(Self::MultiviewHigh),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_video_h264_profile: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_VIDEO_H264_VUI_EXT_SAR_HEIGHT: u32 = V4L2_CID_MPEG_BASE + 364;
pub const V4L2_CID_MPEG_VIDEO_H264_VUI_EXT_SAR_WIDTH: u32 = V4L2_CID_MPEG_BASE + 365;
pub const V4L2_CID_MPEG_VIDEO_H264_VUI_SAR_ENABLE: u32 = V4L2_CID_MPEG_BASE + 366;

pub const V4L2_CID_MPEG_VIDEO_H264_VUI_SAR_IDC: u32 = V4L2_CID_MPEG_BASE + 367;
pub const V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_UNSPECIFIED: u32 = 0;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_1x1: u32 = 1;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_12x11: u32 = 2;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_10x11: u32 = 3;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_16x11: u32 = 4;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_40x33: u32 = 5;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_24x11: u32 = 6;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_20x11: u32 = 7;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_32x11: u32 = 8;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_80x33: u32 = 9;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_18x11: u32 = 10;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_15x11: u32 = 11;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_64x33: u32 = 12;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_160x99: u32 = 13;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_4x3: u32 = 14;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_3x2: u32 = 15;
#[allow(non_upper_case_globals)]
pub const V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_2x1: u32 = 16;
pub const V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_EXTENDED: u32 = 17;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegVideoH264VuiSarIdc {
    Unspecified = V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_UNSPECIFIED,
    Sar1x1 = V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_1x1,
    Sar12x11 = V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_12x11,
    Sar10x11 = V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_10x11,
    Sar16x11 = V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_16x11,
    Sar40x33 = V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_40x33,
    Sar24x11 = V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_24x11,
    Sar20x11 = V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_20x11,
    Sar32x11 = V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_32x11,
    Sar80x33 = V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_80x33,
    Sar18x11 = V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_18x11,
    Sar15x11 = V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_15x11,
    Sar64x33 = V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_64x33,
    Sar160x99 = V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_160x99,
    Sar4x3 = V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_4x3,
    Sar3x2 = V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_3x2,
    Sar2x1 = V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_2x1,
    Extended = V4L2_MPEG_VIDEO_H264_VUI_SAR_IDC_EXTENDED,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_video_h264_vui_sar_idc = V4l2MpegVideoH264VuiSarIdc;

impl V4l2MpegVideoH264VuiSarIdc {
    /// Returns the sample aspect ratio for fixed H.264 VUI SAR IDC presets.
    pub const fn rational(self) -> Option<VlcRational> {
        match self {
            Self::Unspecified | Self::Extended => None,
            Self::Sar1x1 => Some(VlcRational::new(1, 1)),
            Self::Sar12x11 => Some(VlcRational::new(12, 11)),
            Self::Sar10x11 => Some(VlcRational::new(10, 11)),
            Self::Sar16x11 => Some(VlcRational::new(16, 11)),
            Self::Sar40x33 => Some(VlcRational::new(40, 33)),
            Self::Sar24x11 => Some(VlcRational::new(24, 11)),
            Self::Sar20x11 => Some(VlcRational::new(20, 11)),
            Self::Sar32x11 => Some(VlcRational::new(32, 11)),
            Self::Sar80x33 => Some(VlcRational::new(80, 33)),
            Self::Sar18x11 => Some(VlcRational::new(18, 11)),
            Self::Sar15x11 => Some(VlcRational::new(15, 11)),
            Self::Sar64x33 => Some(VlcRational::new(64, 33)),
            Self::Sar160x99 => Some(VlcRational::new(160, 99)),
            Self::Sar4x3 => Some(VlcRational::new(4, 3)),
            Self::Sar3x2 => Some(VlcRational::new(3, 2)),
            Self::Sar2x1 => Some(VlcRational::new(2, 1)),
        }
    }
}

impl TryFrom<u32> for V4l2MpegVideoH264VuiSarIdc {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Unspecified),
            1 => Ok(Self::Sar1x1),
            2 => Ok(Self::Sar12x11),
            3 => Ok(Self::Sar10x11),
            4 => Ok(Self::Sar16x11),
            5 => Ok(Self::Sar40x33),
            6 => Ok(Self::Sar24x11),
            7 => Ok(Self::Sar20x11),
            8 => Ok(Self::Sar32x11),
            9 => Ok(Self::Sar80x33),
            10 => Ok(Self::Sar18x11),
            11 => Ok(Self::Sar15x11),
            12 => Ok(Self::Sar64x33),
            13 => Ok(Self::Sar160x99),
            14 => Ok(Self::Sar4x3),
            15 => Ok(Self::Sar3x2),
            16 => Ok(Self::Sar2x1),
            17 => Ok(Self::Extended),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_video_h264_vui_sar_idc: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_VIDEO_H264_SEI_FRAME_PACKING: u32 = V4L2_CID_MPEG_BASE + 368;
pub const V4L2_CID_MPEG_VIDEO_H264_SEI_FP_CURRENT_FRAME_0: u32 = V4L2_CID_MPEG_BASE + 369;

pub const V4L2_CID_MPEG_VIDEO_H264_SEI_FP_ARRANGEMENT_TYPE: u32 = V4L2_CID_MPEG_BASE + 370;
pub const V4L2_MPEG_VIDEO_H264_SEI_FP_ARRANGEMENT_TYPE_CHECKERBOARD: u32 = 0;
pub const V4L2_MPEG_VIDEO_H264_SEI_FP_ARRANGEMENT_TYPE_COLUMN: u32 = 1;
pub const V4L2_MPEG_VIDEO_H264_SEI_FP_ARRANGEMENT_TYPE_ROW: u32 = 2;
pub const V4L2_MPEG_VIDEO_H264_SEI_FP_ARRANGEMENT_TYPE_SIDE_BY_SIDE: u32 = 3;
pub const V4L2_MPEG_VIDEO_H264_SEI_FP_ARRANGEMENT_TYPE_TOP_BOTTOM: u32 = 4;
pub const V4L2_MPEG_VIDEO_H264_SEI_FP_ARRANGEMENT_TYPE_TEMPORAL: u32 = 5;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegVideoH264SeiFpArrangementType {
    Checkerboard = V4L2_MPEG_VIDEO_H264_SEI_FP_ARRANGEMENT_TYPE_CHECKERBOARD,
    Column = V4L2_MPEG_VIDEO_H264_SEI_FP_ARRANGEMENT_TYPE_COLUMN,
    Row = V4L2_MPEG_VIDEO_H264_SEI_FP_ARRANGEMENT_TYPE_ROW,
    SideBySide = V4L2_MPEG_VIDEO_H264_SEI_FP_ARRANGEMENT_TYPE_SIDE_BY_SIDE,
    TopBottom = V4L2_MPEG_VIDEO_H264_SEI_FP_ARRANGEMENT_TYPE_TOP_BOTTOM,
    Temporal = V4L2_MPEG_VIDEO_H264_SEI_FP_ARRANGEMENT_TYPE_TEMPORAL,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_video_h264_sei_fp_arrangement_type = V4l2MpegVideoH264SeiFpArrangementType;

impl TryFrom<u32> for V4l2MpegVideoH264SeiFpArrangementType {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Checkerboard),
            1 => Ok(Self::Column),
            2 => Ok(Self::Row),
            3 => Ok(Self::SideBySide),
            4 => Ok(Self::TopBottom),
            5 => Ok(Self::Temporal),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_video_h264_sei_fp_arrangement_type: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_VIDEO_H264_FMO: u32 = V4L2_CID_MPEG_BASE + 371;

pub const V4L2_CID_MPEG_VIDEO_H264_FMO_MAP_TYPE: u32 = V4L2_CID_MPEG_BASE + 372;
pub const V4L2_MPEG_VIDEO_H264_FMO_MAP_TYPE_INTERLEAVED_SLICES: u32 = 0;
pub const V4L2_MPEG_VIDEO_H264_FMO_MAP_TYPE_SCATTERED_SLICES: u32 = 1;
pub const V4L2_MPEG_VIDEO_H264_FMO_MAP_TYPE_FOREGROUND_WITH_LEFT_OVER: u32 = 2;
pub const V4L2_MPEG_VIDEO_H264_FMO_MAP_TYPE_BOX_OUT: u32 = 3;
pub const V4L2_MPEG_VIDEO_H264_FMO_MAP_TYPE_RASTER_SCAN: u32 = 4;
pub const V4L2_MPEG_VIDEO_H264_FMO_MAP_TYPE_WIPE_SCAN: u32 = 5;
pub const V4L2_MPEG_VIDEO_H264_FMO_MAP_TYPE_EXPLICIT: u32 = 6;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegVideoH264FmoMapType {
    InterleavedSlices = V4L2_MPEG_VIDEO_H264_FMO_MAP_TYPE_INTERLEAVED_SLICES,
    ScatteredSlices = V4L2_MPEG_VIDEO_H264_FMO_MAP_TYPE_SCATTERED_SLICES,
    ForegroundWithLeftOver = V4L2_MPEG_VIDEO_H264_FMO_MAP_TYPE_FOREGROUND_WITH_LEFT_OVER,
    BoxOut = V4L2_MPEG_VIDEO_H264_FMO_MAP_TYPE_BOX_OUT,
    RasterScan = V4L2_MPEG_VIDEO_H264_FMO_MAP_TYPE_RASTER_SCAN,
    WipeScan = V4L2_MPEG_VIDEO_H264_FMO_MAP_TYPE_WIPE_SCAN,
    Explicit = V4L2_MPEG_VIDEO_H264_FMO_MAP_TYPE_EXPLICIT,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_video_h264_fmo_map_type = V4l2MpegVideoH264FmoMapType;

impl TryFrom<u32> for V4l2MpegVideoH264FmoMapType {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::InterleavedSlices),
            1 => Ok(Self::ScatteredSlices),
            2 => Ok(Self::ForegroundWithLeftOver),
            3 => Ok(Self::BoxOut),
            4 => Ok(Self::RasterScan),
            5 => Ok(Self::WipeScan),
            6 => Ok(Self::Explicit),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_video_h264_fmo_map_type: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_VIDEO_H264_FMO_SLICE_GROUP: u32 = V4L2_CID_MPEG_BASE + 373;

pub const V4L2_CID_MPEG_VIDEO_H264_FMO_CHANGE_DIRECTION: u32 = V4L2_CID_MPEG_BASE + 374;
pub const V4L2_MPEG_VIDEO_H264_FMO_CHANGE_DIR_RIGHT: u32 = 0;
pub const V4L2_MPEG_VIDEO_H264_FMO_CHANGE_DIR_LEFT: u32 = 1;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegVideoH264FmoChangeDir {
    Right = V4L2_MPEG_VIDEO_H264_FMO_CHANGE_DIR_RIGHT,
    Left = V4L2_MPEG_VIDEO_H264_FMO_CHANGE_DIR_LEFT,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_video_h264_fmo_change_dir = V4l2MpegVideoH264FmoChangeDir;

impl TryFrom<u32> for V4l2MpegVideoH264FmoChangeDir {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Right),
            1 => Ok(Self::Left),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_video_h264_fmo_change_dir: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_VIDEO_H264_FMO_CHANGE_RATE: u32 = V4L2_CID_MPEG_BASE + 375;
pub const V4L2_CID_MPEG_VIDEO_H264_FMO_RUN_LENGTH: u32 = V4L2_CID_MPEG_BASE + 376;
pub const V4L2_CID_MPEG_VIDEO_H264_ASO: u32 = V4L2_CID_MPEG_BASE + 377;
pub const V4L2_CID_MPEG_VIDEO_H264_ASO_SLICE_ORDER: u32 = V4L2_CID_MPEG_BASE + 378;
pub const V4L2_CID_MPEG_VIDEO_H264_HIERARCHICAL_CODING: u32 = V4L2_CID_MPEG_BASE + 379;

pub const V4L2_CID_MPEG_VIDEO_H264_HIERARCHICAL_CODING_TYPE: u32 = V4L2_CID_MPEG_BASE + 380;
pub const V4L2_MPEG_VIDEO_H264_HIERARCHICAL_CODING_B: u32 = 0;
pub const V4L2_MPEG_VIDEO_H264_HIERARCHICAL_CODING_P: u32 = 1;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegVideoH264HierarchicalCodingType {
    B = V4L2_MPEG_VIDEO_H264_HIERARCHICAL_CODING_B,
    P = V4L2_MPEG_VIDEO_H264_HIERARCHICAL_CODING_P,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_video_h264_hierarchical_coding_type = V4l2MpegVideoH264HierarchicalCodingType;

impl TryFrom<u32> for V4l2MpegVideoH264HierarchicalCodingType {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::B),
            1 => Ok(Self::P),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_video_h264_hierarchical_coding_type: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_VIDEO_H264_HIERARCHICAL_CODING_LAYER: u32 = V4L2_CID_MPEG_BASE + 381;
pub const V4L2_CID_MPEG_VIDEO_H264_HIERARCHICAL_CODING_LAYER_QP: u32 = V4L2_CID_MPEG_BASE + 382;

pub const V4L2_CID_MPEG_VIDEO_MPEG4_I_FRAME_QP: u32 = V4L2_CID_MPEG_BASE + 400;
pub const V4L2_CID_MPEG_VIDEO_MPEG4_P_FRAME_QP: u32 = V4L2_CID_MPEG_BASE + 401;
pub const V4L2_CID_MPEG_VIDEO_MPEG4_B_FRAME_QP: u32 = V4L2_CID_MPEG_BASE + 402;
pub const V4L2_CID_MPEG_VIDEO_MPEG4_MIN_QP: u32 = V4L2_CID_MPEG_BASE + 403;
pub const V4L2_CID_MPEG_VIDEO_MPEG4_MAX_QP: u32 = V4L2_CID_MPEG_BASE + 404;

pub const V4L2_CID_MPEG_VIDEO_MPEG4_LEVEL: u32 = V4L2_CID_MPEG_BASE + 405;
pub const V4L2_MPEG_VIDEO_MPEG4_LEVEL_0: u32 = 0;
pub const V4L2_MPEG_VIDEO_MPEG4_LEVEL_0B: u32 = 1;
pub const V4L2_MPEG_VIDEO_MPEG4_LEVEL_1: u32 = 2;
pub const V4L2_MPEG_VIDEO_MPEG4_LEVEL_2: u32 = 3;
pub const V4L2_MPEG_VIDEO_MPEG4_LEVEL_3: u32 = 4;
pub const V4L2_MPEG_VIDEO_MPEG4_LEVEL_3B: u32 = 5;
pub const V4L2_MPEG_VIDEO_MPEG4_LEVEL_4: u32 = 6;
pub const V4L2_MPEG_VIDEO_MPEG4_LEVEL_5: u32 = 7;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegVideoMpeg4Level {
    Level0 = V4L2_MPEG_VIDEO_MPEG4_LEVEL_0,
    Level0b = V4L2_MPEG_VIDEO_MPEG4_LEVEL_0B,
    Level1 = V4L2_MPEG_VIDEO_MPEG4_LEVEL_1,
    Level2 = V4L2_MPEG_VIDEO_MPEG4_LEVEL_2,
    Level3 = V4L2_MPEG_VIDEO_MPEG4_LEVEL_3,
    Level3b = V4L2_MPEG_VIDEO_MPEG4_LEVEL_3B,
    Level4 = V4L2_MPEG_VIDEO_MPEG4_LEVEL_4,
    Level5 = V4L2_MPEG_VIDEO_MPEG4_LEVEL_5,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_video_mpeg4_level = V4l2MpegVideoMpeg4Level;

impl TryFrom<u32> for V4l2MpegVideoMpeg4Level {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Level0),
            1 => Ok(Self::Level0b),
            2 => Ok(Self::Level1),
            3 => Ok(Self::Level2),
            4 => Ok(Self::Level3),
            5 => Ok(Self::Level3b),
            6 => Ok(Self::Level4),
            7 => Ok(Self::Level5),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_video_mpeg4_level: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_VIDEO_MPEG4_PROFILE: u32 = V4L2_CID_MPEG_BASE + 406;
pub const V4L2_MPEG_VIDEO_MPEG4_PROFILE_SIMPLE: u32 = 0;
pub const V4L2_MPEG_VIDEO_MPEG4_PROFILE_ADVANCED_SIMPLE: u32 = 1;
pub const V4L2_MPEG_VIDEO_MPEG4_PROFILE_CORE: u32 = 2;
pub const V4L2_MPEG_VIDEO_MPEG4_PROFILE_SIMPLE_SCALABLE: u32 = 3;
pub const V4L2_MPEG_VIDEO_MPEG4_PROFILE_ADVANCED_CODING_EFFICIENCY: u32 = 4;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegVideoMpeg4Profile {
    Simple = V4L2_MPEG_VIDEO_MPEG4_PROFILE_SIMPLE,
    AdvancedSimple = V4L2_MPEG_VIDEO_MPEG4_PROFILE_ADVANCED_SIMPLE,
    Core = V4L2_MPEG_VIDEO_MPEG4_PROFILE_CORE,
    SimpleScalable = V4L2_MPEG_VIDEO_MPEG4_PROFILE_SIMPLE_SCALABLE,
    AdvancedCodingEfficiency = V4L2_MPEG_VIDEO_MPEG4_PROFILE_ADVANCED_CODING_EFFICIENCY,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_video_mpeg4_profile = V4l2MpegVideoMpeg4Profile;

impl TryFrom<u32> for V4l2MpegVideoMpeg4Profile {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Simple),
            1 => Ok(Self::AdvancedSimple),
            2 => Ok(Self::Core),
            3 => Ok(Self::SimpleScalable),
            4 => Ok(Self::AdvancedCodingEfficiency),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_video_mpeg4_profile: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_VIDEO_MPEG4_QPEL: u32 = V4L2_CID_MPEG_BASE + 407;

// MPEG-class control IDs specific to the CX2341x driver
pub const V4L2_CID_MPEG_CX2341X_BASE: u32 = V4L2_CTRL_CLASS_MPEG | 0x1000;

pub const V4L2_CID_MPEG_CX2341X_VIDEO_SPATIAL_FILTER_MODE: u32 = V4L2_CID_MPEG_CX2341X_BASE + 0;
pub const V4L2_MPEG_CX2341X_VIDEO_SPATIAL_FILTER_MODE_MANUAL: u32 = 0;
pub const V4L2_MPEG_CX2341X_VIDEO_SPATIAL_FILTER_MODE_AUTO: u32 = 1;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegCx2341xVideoSpatialFilterMode {
    Manual = V4L2_MPEG_CX2341X_VIDEO_SPATIAL_FILTER_MODE_MANUAL,
    Auto = V4L2_MPEG_CX2341X_VIDEO_SPATIAL_FILTER_MODE_AUTO,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_cx2341x_video_spatial_filter_mode = V4l2MpegCx2341xVideoSpatialFilterMode;

impl TryFrom<u32> for V4l2MpegCx2341xVideoSpatialFilterMode {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Manual),
            1 => Ok(Self::Auto),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_cx2341x_video_spatial_filter_mode: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_CX2341X_VIDEO_SPATIAL_FILTER: u32 = V4L2_CID_MPEG_CX2341X_BASE + 1;

pub const V4L2_CID_MPEG_CX2341X_VIDEO_LUMA_SPATIAL_FILTER_TYPE: u32 =
    V4L2_CID_MPEG_CX2341X_BASE + 2;
pub const V4L2_MPEG_CX2341X_VIDEO_LUMA_SPATIAL_FILTER_TYPE_OFF: u32 = 0;
pub const V4L2_MPEG_CX2341X_VIDEO_LUMA_SPATIAL_FILTER_TYPE_1D_HOR: u32 = 1;
pub const V4L2_MPEG_CX2341X_VIDEO_LUMA_SPATIAL_FILTER_TYPE_1D_VERT: u32 = 2;
pub const V4L2_MPEG_CX2341X_VIDEO_LUMA_SPATIAL_FILTER_TYPE_2D_HV_SEPARABLE: u32 = 3;
pub const V4L2_MPEG_CX2341X_VIDEO_LUMA_SPATIAL_FILTER_TYPE_2D_SYM_NON_SEPARABLE: u32 = 4;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegCx2341xVideoLumaSpatialFilterType {
    Off = V4L2_MPEG_CX2341X_VIDEO_LUMA_SPATIAL_FILTER_TYPE_OFF,
    Filter1dHor = V4L2_MPEG_CX2341X_VIDEO_LUMA_SPATIAL_FILTER_TYPE_1D_HOR,
    Filter1dVert = V4L2_MPEG_CX2341X_VIDEO_LUMA_SPATIAL_FILTER_TYPE_1D_VERT,
    Filter2dHvSeparable = V4L2_MPEG_CX2341X_VIDEO_LUMA_SPATIAL_FILTER_TYPE_2D_HV_SEPARABLE,
    Filter2dSymNonSeparable = V4L2_MPEG_CX2341X_VIDEO_LUMA_SPATIAL_FILTER_TYPE_2D_SYM_NON_SEPARABLE,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_cx2341x_video_luma_spatial_filter_type =
    V4l2MpegCx2341xVideoLumaSpatialFilterType;

impl TryFrom<u32> for V4l2MpegCx2341xVideoLumaSpatialFilterType {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Off),
            1 => Ok(Self::Filter1dHor),
            2 => Ok(Self::Filter1dVert),
            3 => Ok(Self::Filter2dHvSeparable),
            4 => Ok(Self::Filter2dSymNonSeparable),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_cx2341x_video_luma_spatial_filter_type: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_CX2341X_VIDEO_CHROMA_SPATIAL_FILTER_TYPE: u32 =
    V4L2_CID_MPEG_CX2341X_BASE + 3;
pub const V4L2_MPEG_CX2341X_VIDEO_CHROMA_SPATIAL_FILTER_TYPE_OFF: u32 = 0;
pub const V4L2_MPEG_CX2341X_VIDEO_CHROMA_SPATIAL_FILTER_TYPE_1D_HOR: u32 = 1;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegCx2341xVideoChromaSpatialFilterType {
    Off = V4L2_MPEG_CX2341X_VIDEO_CHROMA_SPATIAL_FILTER_TYPE_OFF,
    Filter1dHor = V4L2_MPEG_CX2341X_VIDEO_CHROMA_SPATIAL_FILTER_TYPE_1D_HOR,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_cx2341x_video_chroma_spatial_filter_type =
    V4l2MpegCx2341xVideoChromaSpatialFilterType;

impl TryFrom<u32> for V4l2MpegCx2341xVideoChromaSpatialFilterType {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Off),
            1 => Ok(Self::Filter1dHor),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_cx2341x_video_chroma_spatial_filter_type: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_CX2341X_VIDEO_TEMPORAL_FILTER_MODE: u32 = V4L2_CID_MPEG_CX2341X_BASE + 4;
pub const V4L2_MPEG_CX2341X_VIDEO_TEMPORAL_FILTER_MODE_MANUAL: u32 = 0;
pub const V4L2_MPEG_CX2341X_VIDEO_TEMPORAL_FILTER_MODE_AUTO: u32 = 1;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegCx2341xVideoTemporalFilterMode {
    Manual = V4L2_MPEG_CX2341X_VIDEO_TEMPORAL_FILTER_MODE_MANUAL,
    Auto = V4L2_MPEG_CX2341X_VIDEO_TEMPORAL_FILTER_MODE_AUTO,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_cx2341x_video_temporal_filter_mode = V4l2MpegCx2341xVideoTemporalFilterMode;

impl TryFrom<u32> for V4l2MpegCx2341xVideoTemporalFilterMode {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Manual),
            1 => Ok(Self::Auto),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_cx2341x_video_temporal_filter_mode: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_CX2341X_VIDEO_TEMPORAL_FILTER: u32 = V4L2_CID_MPEG_CX2341X_BASE + 5;

pub const V4L2_CID_MPEG_CX2341X_VIDEO_MEDIAN_FILTER_TYPE: u32 = V4L2_CID_MPEG_CX2341X_BASE + 6;
pub const V4L2_MPEG_CX2341X_VIDEO_MEDIAN_FILTER_TYPE_OFF: u32 = 0;
pub const V4L2_MPEG_CX2341X_VIDEO_MEDIAN_FILTER_TYPE_HOR: u32 = 1;
pub const V4L2_MPEG_CX2341X_VIDEO_MEDIAN_FILTER_TYPE_VERT: u32 = 2;
pub const V4L2_MPEG_CX2341X_VIDEO_MEDIAN_FILTER_TYPE_HOR_VERT: u32 = 3;
pub const V4L2_MPEG_CX2341X_VIDEO_MEDIAN_FILTER_TYPE_DIAG: u32 = 4;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegCx2341xVideoMedianFilterType {
    Off = V4L2_MPEG_CX2341X_VIDEO_MEDIAN_FILTER_TYPE_OFF,
    Hor = V4L2_MPEG_CX2341X_VIDEO_MEDIAN_FILTER_TYPE_HOR,
    Vert = V4L2_MPEG_CX2341X_VIDEO_MEDIAN_FILTER_TYPE_VERT,
    HorVert = V4L2_MPEG_CX2341X_VIDEO_MEDIAN_FILTER_TYPE_HOR_VERT,
    Diag = V4L2_MPEG_CX2341X_VIDEO_MEDIAN_FILTER_TYPE_DIAG,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_cx2341x_video_median_filter_type = V4l2MpegCx2341xVideoMedianFilterType;

impl TryFrom<u32> for V4l2MpegCx2341xVideoMedianFilterType {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Off),
            1 => Ok(Self::Hor),
            2 => Ok(Self::Vert),
            3 => Ok(Self::HorVert),
            4 => Ok(Self::Diag),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_cx2341x_video_median_filter_type: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_CX2341X_VIDEO_LUMA_MEDIAN_FILTER_BOTTOM: u32 =
    V4L2_CID_MPEG_CX2341X_BASE + 7;
pub const V4L2_CID_MPEG_CX2341X_VIDEO_LUMA_MEDIAN_FILTER_TOP: u32 =
    V4L2_CID_MPEG_CX2341X_BASE + 8;
pub const V4L2_CID_MPEG_CX2341X_VIDEO_CHROMA_MEDIAN_FILTER_BOTTOM: u32 =
    V4L2_CID_MPEG_CX2341X_BASE + 9;
pub const V4L2_CID_MPEG_CX2341X_VIDEO_CHROMA_MEDIAN_FILTER_TOP: u32 =
    V4L2_CID_MPEG_CX2341X_BASE + 10;
pub const V4L2_CID_MPEG_CX2341X_STREAM_INSERT_NAV_PACKETS: u32 =
    V4L2_CID_MPEG_CX2341X_BASE + 11;

// MPEG-class control IDs specific to the Samsung MFC 5.1 driver
pub const V4L2_CID_MPEG_MFC51_BASE: u32 = V4L2_CTRL_CLASS_MPEG | 0x1100;

pub const V4L2_CID_MPEG_MFC51_VIDEO_DECODER_H264_DISPLAY_DELAY: u32 =
    V4L2_CID_MPEG_MFC51_BASE + 0;
pub const V4L2_CID_MPEG_MFC51_VIDEO_DECODER_H264_DISPLAY_DELAY_ENABLE: u32 =
    V4L2_CID_MPEG_MFC51_BASE + 1;

pub const V4L2_CID_MPEG_MFC51_VIDEO_FRAME_SKIP_MODE: u32 = V4L2_CID_MPEG_MFC51_BASE + 2;
pub const V4L2_MPEG_MFC51_VIDEO_FRAME_SKIP_MODE_DISABLED: u32 = 0;
pub const V4L2_MPEG_MFC51_VIDEO_FRAME_SKIP_MODE_LEVEL_LIMIT: u32 = 1;
pub const V4L2_MPEG_MFC51_VIDEO_FRAME_SKIP_MODE_BUF_LIMIT: u32 = 2;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegMfc51VideoFrameSkipMode {
    Disabled = V4L2_MPEG_MFC51_VIDEO_FRAME_SKIP_MODE_DISABLED,
    LevelLimit = V4L2_MPEG_MFC51_VIDEO_FRAME_SKIP_MODE_LEVEL_LIMIT,
    BufLimit = V4L2_MPEG_MFC51_VIDEO_FRAME_SKIP_MODE_BUF_LIMIT,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_mfc51_video_frame_skip_mode = V4l2MpegMfc51VideoFrameSkipMode;

impl TryFrom<u32> for V4l2MpegMfc51VideoFrameSkipMode {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Disabled),
            1 => Ok(Self::LevelLimit),
            2 => Ok(Self::BufLimit),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_mfc51_video_frame_skip_mode: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_MFC51_VIDEO_FORCE_FRAME_TYPE: u32 = V4L2_CID_MPEG_MFC51_BASE + 3;
pub const V4L2_MPEG_MFC51_VIDEO_FORCE_FRAME_TYPE_DISABLED: u32 = 0;
pub const V4L2_MPEG_MFC51_VIDEO_FORCE_FRAME_TYPE_I_FRAME: u32 = 1;
pub const V4L2_MPEG_MFC51_VIDEO_FORCE_FRAME_TYPE_NOT_CODED: u32 = 2;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2MpegMfc51VideoForceFrameType {
    Disabled = V4L2_MPEG_MFC51_VIDEO_FORCE_FRAME_TYPE_DISABLED,
    IFrame = V4L2_MPEG_MFC51_VIDEO_FORCE_FRAME_TYPE_I_FRAME,
    NotCoded = V4L2_MPEG_MFC51_VIDEO_FORCE_FRAME_TYPE_NOT_CODED,
}

#[allow(non_camel_case_types)]
pub type v4l2_mpeg_mfc51_video_force_frame_type = V4l2MpegMfc51VideoForceFrameType;

impl TryFrom<u32> for V4l2MpegMfc51VideoForceFrameType {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Disabled),
            1 => Ok(Self::IFrame),
            2 => Ok(Self::NotCoded),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_mpeg_mfc51_video_force_frame_type: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_MPEG_MFC51_VIDEO_PADDING: u32 = V4L2_CID_MPEG_MFC51_BASE + 4;
pub const V4L2_CID_MPEG_MFC51_VIDEO_PADDING_YUV: u32 = V4L2_CID_MPEG_MFC51_BASE + 5;
pub const V4L2_CID_MPEG_MFC51_VIDEO_RC_FIXED_TARGET_BIT: u32 = V4L2_CID_MPEG_MFC51_BASE + 6;
pub const V4L2_CID_MPEG_MFC51_VIDEO_RC_REACTION_COEFF: u32 = V4L2_CID_MPEG_MFC51_BASE + 7;
pub const V4L2_CID_MPEG_MFC51_VIDEO_H264_ADAPTIVE_RC_ACTIVITY: u32 =
    V4L2_CID_MPEG_MFC51_BASE + 50;
pub const V4L2_CID_MPEG_MFC51_VIDEO_H264_ADAPTIVE_RC_DARK: u32 = V4L2_CID_MPEG_MFC51_BASE + 51;
pub const V4L2_CID_MPEG_MFC51_VIDEO_H264_ADAPTIVE_RC_SMOOTH: u32 =
    V4L2_CID_MPEG_MFC51_BASE + 52;
pub const V4L2_CID_MPEG_MFC51_VIDEO_H264_ADAPTIVE_RC_STATIC: u32 =
    V4L2_CID_MPEG_MFC51_BASE + 53;
pub const V4L2_CID_MPEG_MFC51_VIDEO_H264_NUM_REF_PIC_FOR_P: u32 =
    V4L2_CID_MPEG_MFC51_BASE + 54;

// ============================================================================
// Camera class control IDs
// ============================================================================

pub const V4L2_CID_CAMERA_CLASS_BASE: u32 = V4L2_CTRL_CLASS_CAMERA | 0x900;
pub const V4L2_CID_CAMERA_CLASS: u32 = V4L2_CTRL_CLASS_CAMERA | 1;

pub const V4L2_CID_EXPOSURE_AUTO: u32 = V4L2_CID_CAMERA_CLASS_BASE + 1;
pub const V4L2_EXPOSURE_AUTO: u32 = 0;
pub const V4L2_EXPOSURE_MANUAL: u32 = 1;
pub const V4L2_EXPOSURE_SHUTTER_PRIORITY: u32 = 2;
pub const V4L2_EXPOSURE_APERTURE_PRIORITY: u32 = 3;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2ExposureAutoType {
    Auto = V4L2_EXPOSURE_AUTO,
    Manual = V4L2_EXPOSURE_MANUAL,
    ShutterPriority = V4L2_EXPOSURE_SHUTTER_PRIORITY,
    AperturePriority = V4L2_EXPOSURE_APERTURE_PRIORITY,
}

#[allow(non_camel_case_types)]
pub type v4l2_exposure_auto_type = V4l2ExposureAutoType;

impl TryFrom<u32> for V4l2ExposureAutoType {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Auto),
            1 => Ok(Self::Manual),
            2 => Ok(Self::ShutterPriority),
            3 => Ok(Self::AperturePriority),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_exposure_auto_type: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_EXPOSURE_ABSOLUTE: u32 = V4L2_CID_CAMERA_CLASS_BASE + 2;
pub const V4L2_CID_EXPOSURE_AUTO_PRIORITY: u32 = V4L2_CID_CAMERA_CLASS_BASE + 3;

pub const V4L2_CID_PAN_RELATIVE: u32 = V4L2_CID_CAMERA_CLASS_BASE + 4;
pub const V4L2_CID_TILT_RELATIVE: u32 = V4L2_CID_CAMERA_CLASS_BASE + 5;
pub const V4L2_CID_PAN_RESET: u32 = V4L2_CID_CAMERA_CLASS_BASE + 6;
pub const V4L2_CID_TILT_RESET: u32 = V4L2_CID_CAMERA_CLASS_BASE + 7;

pub const V4L2_CID_PAN_ABSOLUTE: u32 = V4L2_CID_CAMERA_CLASS_BASE + 8;
pub const V4L2_CID_TILT_ABSOLUTE: u32 = V4L2_CID_CAMERA_CLASS_BASE + 9;

pub const V4L2_CID_FOCUS_ABSOLUTE: u32 = V4L2_CID_CAMERA_CLASS_BASE + 10;
pub const V4L2_CID_FOCUS_RELATIVE: u32 = V4L2_CID_CAMERA_CLASS_BASE + 11;
pub const V4L2_CID_FOCUS_AUTO: u32 = V4L2_CID_CAMERA_CLASS_BASE + 12;

pub const V4L2_CID_ZOOM_ABSOLUTE: u32 = V4L2_CID_CAMERA_CLASS_BASE + 13;
pub const V4L2_CID_ZOOM_RELATIVE: u32 = V4L2_CID_CAMERA_CLASS_BASE + 14;
pub const V4L2_CID_ZOOM_CONTINUOUS: u32 = V4L2_CID_CAMERA_CLASS_BASE + 15;

pub const V4L2_CID_PRIVACY: u32 = V4L2_CID_CAMERA_CLASS_BASE + 16;

pub const V4L2_CID_IRIS_ABSOLUTE: u32 = V4L2_CID_CAMERA_CLASS_BASE + 17;
pub const V4L2_CID_IRIS_RELATIVE: u32 = V4L2_CID_CAMERA_CLASS_BASE + 18;

pub const V4L2_CID_AUTO_EXPOSURE_BIAS: u32 = V4L2_CID_CAMERA_CLASS_BASE + 19;

pub const V4L2_CID_AUTO_N_PRESET_WHITE_BALANCE: u32 = V4L2_CID_CAMERA_CLASS_BASE + 20;
pub const V4L2_WHITE_BALANCE_MANUAL: u32 = 0;
pub const V4L2_WHITE_BALANCE_AUTO: u32 = 1;
pub const V4L2_WHITE_BALANCE_INCANDESCENT: u32 = 2;
pub const V4L2_WHITE_BALANCE_FLUORESCENT: u32 = 3;
pub const V4L2_WHITE_BALANCE_FLUORESCENT_H: u32 = 4;
pub const V4L2_WHITE_BALANCE_HORIZON: u32 = 5;
pub const V4L2_WHITE_BALANCE_DAYLIGHT: u32 = 6;
pub const V4L2_WHITE_BALANCE_FLASH: u32 = 7;
pub const V4L2_WHITE_BALANCE_CLOUDY: u32 = 8;
pub const V4L2_WHITE_BALANCE_SHADE: u32 = 9;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2AutoNPresetWhiteBalance {
    Manual = V4L2_WHITE_BALANCE_MANUAL,
    Auto = V4L2_WHITE_BALANCE_AUTO,
    Incandescent = V4L2_WHITE_BALANCE_INCANDESCENT,
    Fluorescent = V4L2_WHITE_BALANCE_FLUORESCENT,
    FluorescentH = V4L2_WHITE_BALANCE_FLUORESCENT_H,
    Horizon = V4L2_WHITE_BALANCE_HORIZON,
    Daylight = V4L2_WHITE_BALANCE_DAYLIGHT,
    Flash = V4L2_WHITE_BALANCE_FLASH,
    Cloudy = V4L2_WHITE_BALANCE_CLOUDY,
    Shade = V4L2_WHITE_BALANCE_SHADE,
}

#[allow(non_camel_case_types)]
pub type v4l2_auto_n_preset_white_balance = V4l2AutoNPresetWhiteBalance;

impl TryFrom<u32> for V4l2AutoNPresetWhiteBalance {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Manual),
            1 => Ok(Self::Auto),
            2 => Ok(Self::Incandescent),
            3 => Ok(Self::Fluorescent),
            4 => Ok(Self::FluorescentH),
            5 => Ok(Self::Horizon),
            6 => Ok(Self::Daylight),
            7 => Ok(Self::Flash),
            8 => Ok(Self::Cloudy),
            9 => Ok(Self::Shade),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_auto_n_preset_white_balance: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_WIDE_DYNAMIC_RANGE: u32 = V4L2_CID_CAMERA_CLASS_BASE + 21;
pub const V4L2_CID_IMAGE_STABILIZATION: u32 = V4L2_CID_CAMERA_CLASS_BASE + 22;

pub const V4L2_CID_ISO_SENSITIVITY: u32 = V4L2_CID_CAMERA_CLASS_BASE + 23;
pub const V4L2_CID_ISO_SENSITIVITY_AUTO: u32 = V4L2_CID_CAMERA_CLASS_BASE + 24;
pub const V4L2_ISO_SENSITIVITY_MANUAL: u32 = 0;
pub const V4L2_ISO_SENSITIVITY_AUTO: u32 = 1;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2IsoSensitivityAutoType {
    Manual = V4L2_ISO_SENSITIVITY_MANUAL,
    Auto = V4L2_ISO_SENSITIVITY_AUTO,
}

#[allow(non_camel_case_types)]
pub type v4l2_iso_sensitivity_auto_type = V4l2IsoSensitivityAutoType;

impl TryFrom<u32> for V4l2IsoSensitivityAutoType {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Manual),
            1 => Ok(Self::Auto),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_iso_sensitivity_auto_type: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_EXPOSURE_METERING: u32 = V4L2_CID_CAMERA_CLASS_BASE + 25;
pub const V4L2_EXPOSURE_METERING_AVERAGE: u32 = 0;
pub const V4L2_EXPOSURE_METERING_CENTER_WEIGHTED: u32 = 1;
pub const V4L2_EXPOSURE_METERING_SPOT: u32 = 2;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2ExposureMetering {
    Average = V4L2_EXPOSURE_METERING_AVERAGE,
    CenterWeighted = V4L2_EXPOSURE_METERING_CENTER_WEIGHTED,
    Spot = V4L2_EXPOSURE_METERING_SPOT,
}

#[allow(non_camel_case_types)]
pub type v4l2_exposure_metering = V4l2ExposureMetering;

impl TryFrom<u32> for V4l2ExposureMetering {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Average),
            1 => Ok(Self::CenterWeighted),
            2 => Ok(Self::Spot),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_exposure_metering: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_SCENE_MODE: u32 = V4L2_CID_CAMERA_CLASS_BASE + 26;
pub const V4L2_SCENE_MODE_NONE: u32 = 0;
pub const V4L2_SCENE_MODE_BACKLIGHT: u32 = 1;
pub const V4L2_SCENE_MODE_BEACH_SNOW: u32 = 2;
pub const V4L2_SCENE_MODE_CANDLE_LIGHT: u32 = 3;
pub const V4L2_SCENE_MODE_DAWN_DUSK: u32 = 4;
pub const V4L2_SCENE_MODE_FALL_COLORS: u32 = 5;
pub const V4L2_SCENE_MODE_FIREWORKS: u32 = 6;
pub const V4L2_SCENE_MODE_LANDSCAPE: u32 = 7;
pub const V4L2_SCENE_MODE_NIGHT: u32 = 8;
pub const V4L2_SCENE_MODE_PARTY_INDOOR: u32 = 9;
pub const V4L2_SCENE_MODE_PORTRAIT: u32 = 10;
pub const V4L2_SCENE_MODE_SPORTS: u32 = 11;
pub const V4L2_SCENE_MODE_SUNSET: u32 = 12;
pub const V4L2_SCENE_MODE_TEXT: u32 = 13;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2SceneMode {
    None = V4L2_SCENE_MODE_NONE,
    Backlight = V4L2_SCENE_MODE_BACKLIGHT,
    BeachSnow = V4L2_SCENE_MODE_BEACH_SNOW,
    CandleLight = V4L2_SCENE_MODE_CANDLE_LIGHT,
    DawnDusk = V4L2_SCENE_MODE_DAWN_DUSK,
    FallColors = V4L2_SCENE_MODE_FALL_COLORS,
    Fireworks = V4L2_SCENE_MODE_FIREWORKS,
    Landscape = V4L2_SCENE_MODE_LANDSCAPE,
    Night = V4L2_SCENE_MODE_NIGHT,
    PartyIndoor = V4L2_SCENE_MODE_PARTY_INDOOR,
    Portrait = V4L2_SCENE_MODE_PORTRAIT,
    Sports = V4L2_SCENE_MODE_SPORTS,
    Sunset = V4L2_SCENE_MODE_SUNSET,
    Text = V4L2_SCENE_MODE_TEXT,
}

#[allow(non_camel_case_types)]
pub type v4l2_scene_mode = V4l2SceneMode;

impl TryFrom<u32> for V4l2SceneMode {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::None),
            1 => Ok(Self::Backlight),
            2 => Ok(Self::BeachSnow),
            3 => Ok(Self::CandleLight),
            4 => Ok(Self::DawnDusk),
            5 => Ok(Self::FallColors),
            6 => Ok(Self::Fireworks),
            7 => Ok(Self::Landscape),
            8 => Ok(Self::Night),
            9 => Ok(Self::PartyIndoor),
            10 => Ok(Self::Portrait),
            11 => Ok(Self::Sports),
            12 => Ok(Self::Sunset),
            13 => Ok(Self::Text),
            _ => Err(VlcError::InvalidArg(format!("invalid v4l2_scene_mode: {v}"))),
        }
    }
}

pub const V4L2_CID_3A_LOCK: u32 = V4L2_CID_CAMERA_CLASS_BASE + 27;
pub const V4L2_LOCK_EXPOSURE: u32 = 1 << 0;
pub const V4L2_LOCK_WHITE_BALANCE: u32 = 1 << 1;
pub const V4L2_LOCK_FOCUS: u32 = 1 << 2;

pub const V4L2_CID_AUTO_FOCUS_START: u32 = V4L2_CID_CAMERA_CLASS_BASE + 28;
pub const V4L2_CID_AUTO_FOCUS_STOP: u32 = V4L2_CID_CAMERA_CLASS_BASE + 29;
pub const V4L2_CID_AUTO_FOCUS_STATUS: u32 = V4L2_CID_CAMERA_CLASS_BASE + 30;
pub const V4L2_AUTO_FOCUS_STATUS_IDLE: u32 = 0 << 0;
pub const V4L2_AUTO_FOCUS_STATUS_BUSY: u32 = 1 << 0;
pub const V4L2_AUTO_FOCUS_STATUS_REACHED: u32 = 1 << 1;
pub const V4L2_AUTO_FOCUS_STATUS_FAILED: u32 = 1 << 2;

pub const V4L2_CID_AUTO_FOCUS_RANGE: u32 = V4L2_CID_CAMERA_CLASS_BASE + 31;
pub const V4L2_AUTO_FOCUS_RANGE_AUTO: u32 = 0;
pub const V4L2_AUTO_FOCUS_RANGE_NORMAL: u32 = 1;
pub const V4L2_AUTO_FOCUS_RANGE_MACRO: u32 = 2;
pub const V4L2_AUTO_FOCUS_RANGE_INFINITY: u32 = 3;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2AutoFocusRange {
    Auto = V4L2_AUTO_FOCUS_RANGE_AUTO,
    Normal = V4L2_AUTO_FOCUS_RANGE_NORMAL,
    Macro = V4L2_AUTO_FOCUS_RANGE_MACRO,
    Infinity = V4L2_AUTO_FOCUS_RANGE_INFINITY,
}

#[allow(non_camel_case_types)]
pub type v4l2_auto_focus_range = V4l2AutoFocusRange;

impl TryFrom<u32> for V4l2AutoFocusRange {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Auto),
            1 => Ok(Self::Normal),
            2 => Ok(Self::Macro),
            3 => Ok(Self::Infinity),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_auto_focus_range: {v}"
            ))),
        }
    }
}

// ============================================================================
// FM Modulator class control IDs
// ============================================================================

pub const V4L2_CID_FM_TX_CLASS_BASE: u32 = V4L2_CTRL_CLASS_FM_TX | 0x900;
pub const V4L2_CID_FM_TX_CLASS: u32 = V4L2_CTRL_CLASS_FM_TX | 1;

pub const V4L2_CID_RDS_TX_DEVIATION: u32 = V4L2_CID_FM_TX_CLASS_BASE + 1;
pub const V4L2_CID_RDS_TX_PI: u32 = V4L2_CID_FM_TX_CLASS_BASE + 2;
pub const V4L2_CID_RDS_TX_PTY: u32 = V4L2_CID_FM_TX_CLASS_BASE + 3;
pub const V4L2_CID_RDS_TX_PS_NAME: u32 = V4L2_CID_FM_TX_CLASS_BASE + 5;
pub const V4L2_CID_RDS_TX_RADIO_TEXT: u32 = V4L2_CID_FM_TX_CLASS_BASE + 6;

pub const V4L2_CID_AUDIO_LIMITER_ENABLED: u32 = V4L2_CID_FM_TX_CLASS_BASE + 64;
pub const V4L2_CID_AUDIO_LIMITER_RELEASE_TIME: u32 = V4L2_CID_FM_TX_CLASS_BASE + 65;
pub const V4L2_CID_AUDIO_LIMITER_DEVIATION: u32 = V4L2_CID_FM_TX_CLASS_BASE + 66;

pub const V4L2_CID_AUDIO_COMPRESSION_ENABLED: u32 = V4L2_CID_FM_TX_CLASS_BASE + 80;
pub const V4L2_CID_AUDIO_COMPRESSION_GAIN: u32 = V4L2_CID_FM_TX_CLASS_BASE + 81;
pub const V4L2_CID_AUDIO_COMPRESSION_THRESHOLD: u32 = V4L2_CID_FM_TX_CLASS_BASE + 82;
pub const V4L2_CID_AUDIO_COMPRESSION_ATTACK_TIME: u32 = V4L2_CID_FM_TX_CLASS_BASE + 83;
pub const V4L2_CID_AUDIO_COMPRESSION_RELEASE_TIME: u32 = V4L2_CID_FM_TX_CLASS_BASE + 84;

pub const V4L2_CID_PILOT_TONE_ENABLED: u32 = V4L2_CID_FM_TX_CLASS_BASE + 96;
pub const V4L2_CID_PILOT_TONE_DEVIATION: u32 = V4L2_CID_FM_TX_CLASS_BASE + 97;
pub const V4L2_CID_PILOT_TONE_FREQUENCY: u32 = V4L2_CID_FM_TX_CLASS_BASE + 98;

pub const V4L2_CID_TUNE_PREEMPHASIS: u32 = V4L2_CID_FM_TX_CLASS_BASE + 112;
pub const V4L2_PREEMPHASIS_DISABLED: u32 = 0;
#[allow(non_upper_case_globals)]
pub const V4L2_PREEMPHASIS_50_uS: u32 = 1;
#[allow(non_upper_case_globals)]
pub const V4L2_PREEMPHASIS_75_uS: u32 = 2;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2Preemphasis {
    Disabled = V4L2_PREEMPHASIS_DISABLED,
    Preemphasis50Us = V4L2_PREEMPHASIS_50_uS,
    Preemphasis75Us = V4L2_PREEMPHASIS_75_uS,
}

#[allow(non_camel_case_types)]
pub type v4l2_preemphasis = V4l2Preemphasis;

impl TryFrom<u32> for V4l2Preemphasis {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Disabled),
            1 => Ok(Self::Preemphasis50Us),
            2 => Ok(Self::Preemphasis75Us),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_preemphasis: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_TUNE_POWER_LEVEL: u32 = V4L2_CID_FM_TX_CLASS_BASE + 113;
pub const V4L2_CID_TUNE_ANTENNA_CAPACITOR: u32 = V4L2_CID_FM_TX_CLASS_BASE + 114;

// ============================================================================
// Flash and privacy (indicator) light controls
// ============================================================================

pub const V4L2_CID_FLASH_CLASS_BASE: u32 = V4L2_CTRL_CLASS_FLASH | 0x900;
pub const V4L2_CID_FLASH_CLASS: u32 = V4L2_CTRL_CLASS_FLASH | 1;

pub const V4L2_CID_FLASH_LED_MODE: u32 = V4L2_CID_FLASH_CLASS_BASE + 1;
pub const V4L2_FLASH_LED_MODE_NONE: u32 = 0;
pub const V4L2_FLASH_LED_MODE_FLASH: u32 = 1;
pub const V4L2_FLASH_LED_MODE_TORCH: u32 = 2;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2FlashLedMode {
    None = V4L2_FLASH_LED_MODE_NONE,
    Flash = V4L2_FLASH_LED_MODE_FLASH,
    Torch = V4L2_FLASH_LED_MODE_TORCH,
}

#[allow(non_camel_case_types)]
pub type v4l2_flash_led_mode = V4l2FlashLedMode;

impl TryFrom<u32> for V4l2FlashLedMode {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::None),
            1 => Ok(Self::Flash),
            2 => Ok(Self::Torch),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_flash_led_mode: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_FLASH_STROBE_SOURCE: u32 = V4L2_CID_FLASH_CLASS_BASE + 2;
pub const V4L2_FLASH_STROBE_SOURCE_SOFTWARE: u32 = 0;
pub const V4L2_FLASH_STROBE_SOURCE_EXTERNAL: u32 = 1;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2FlashStrobeSource {
    Software = V4L2_FLASH_STROBE_SOURCE_SOFTWARE,
    External = V4L2_FLASH_STROBE_SOURCE_EXTERNAL,
}

#[allow(non_camel_case_types)]
pub type v4l2_flash_strobe_source = V4l2FlashStrobeSource;

impl TryFrom<u32> for V4l2FlashStrobeSource {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Software),
            1 => Ok(Self::External),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_flash_strobe_source: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_FLASH_STROBE: u32 = V4L2_CID_FLASH_CLASS_BASE + 3;
pub const V4L2_CID_FLASH_STROBE_STOP: u32 = V4L2_CID_FLASH_CLASS_BASE + 4;
pub const V4L2_CID_FLASH_STROBE_STATUS: u32 = V4L2_CID_FLASH_CLASS_BASE + 5;

pub const V4L2_CID_FLASH_TIMEOUT: u32 = V4L2_CID_FLASH_CLASS_BASE + 6;
pub const V4L2_CID_FLASH_INTENSITY: u32 = V4L2_CID_FLASH_CLASS_BASE + 7;
pub const V4L2_CID_FLASH_TORCH_INTENSITY: u32 = V4L2_CID_FLASH_CLASS_BASE + 8;
pub const V4L2_CID_FLASH_INDICATOR_INTENSITY: u32 = V4L2_CID_FLASH_CLASS_BASE + 9;

pub const V4L2_CID_FLASH_FAULT: u32 = V4L2_CID_FLASH_CLASS_BASE + 10;
pub const V4L2_FLASH_FAULT_OVER_VOLTAGE: u32 = 1 << 0;
pub const V4L2_FLASH_FAULT_TIMEOUT: u32 = 1 << 1;
pub const V4L2_FLASH_FAULT_OVER_TEMPERATURE: u32 = 1 << 2;
pub const V4L2_FLASH_FAULT_SHORT_CIRCUIT: u32 = 1 << 3;
pub const V4L2_FLASH_FAULT_OVER_CURRENT: u32 = 1 << 4;
pub const V4L2_FLASH_FAULT_INDICATOR: u32 = 1 << 5;

pub const V4L2_CID_FLASH_CHARGE: u32 = V4L2_CID_FLASH_CLASS_BASE + 11;
pub const V4L2_CID_FLASH_READY: u32 = V4L2_CID_FLASH_CLASS_BASE + 12;

// ============================================================================
// JPEG-class control IDs
// ============================================================================

pub const V4L2_CID_JPEG_CLASS_BASE: u32 = V4L2_CTRL_CLASS_JPEG | 0x900;
pub const V4L2_CID_JPEG_CLASS: u32 = V4L2_CTRL_CLASS_JPEG | 1;

pub const V4L2_CID_JPEG_CHROMA_SUBSAMPLING: u32 = V4L2_CID_JPEG_CLASS_BASE + 1;
pub const V4L2_JPEG_CHROMA_SUBSAMPLING_444: u32 = 0;
pub const V4L2_JPEG_CHROMA_SUBSAMPLING_422: u32 = 1;
pub const V4L2_JPEG_CHROMA_SUBSAMPLING_420: u32 = 2;
pub const V4L2_JPEG_CHROMA_SUBSAMPLING_411: u32 = 3;
pub const V4L2_JPEG_CHROMA_SUBSAMPLING_410: u32 = 4;
pub const V4L2_JPEG_CHROMA_SUBSAMPLING_GRAY: u32 = 5;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2JpegChromaSubsampling {
    Subsampling444 = V4L2_JPEG_CHROMA_SUBSAMPLING_444,
    Subsampling422 = V4L2_JPEG_CHROMA_SUBSAMPLING_422,
    Subsampling420 = V4L2_JPEG_CHROMA_SUBSAMPLING_420,
    Subsampling411 = V4L2_JPEG_CHROMA_SUBSAMPLING_411,
    Subsampling410 = V4L2_JPEG_CHROMA_SUBSAMPLING_410,
    Gray = V4L2_JPEG_CHROMA_SUBSAMPLING_GRAY,
}

#[allow(non_camel_case_types)]
pub type v4l2_jpeg_chroma_subsampling = V4l2JpegChromaSubsampling;

impl TryFrom<u32> for V4l2JpegChromaSubsampling {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Subsampling444),
            1 => Ok(Self::Subsampling422),
            2 => Ok(Self::Subsampling420),
            3 => Ok(Self::Subsampling411),
            4 => Ok(Self::Subsampling410),
            5 => Ok(Self::Gray),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_jpeg_chroma_subsampling: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_JPEG_RESTART_INTERVAL: u32 = V4L2_CID_JPEG_CLASS_BASE + 2;
pub const V4L2_CID_JPEG_COMPRESSION_QUALITY: u32 = V4L2_CID_JPEG_CLASS_BASE + 3;

pub const V4L2_CID_JPEG_ACTIVE_MARKER: u32 = V4L2_CID_JPEG_CLASS_BASE + 4;
pub const V4L2_JPEG_ACTIVE_MARKER_APP0: u32 = 1 << 0;
pub const V4L2_JPEG_ACTIVE_MARKER_APP1: u32 = 1 << 1;
pub const V4L2_JPEG_ACTIVE_MARKER_COM: u32 = 1 << 16;
pub const V4L2_JPEG_ACTIVE_MARKER_DQT: u32 = 1 << 17;
pub const V4L2_JPEG_ACTIVE_MARKER_DHT: u32 = 1 << 18;

// ============================================================================
// Image source controls
// ============================================================================

pub const V4L2_CID_IMAGE_SOURCE_CLASS_BASE: u32 = V4L2_CTRL_CLASS_IMAGE_SOURCE | 0x900;
pub const V4L2_CID_IMAGE_SOURCE_CLASS: u32 = V4L2_CTRL_CLASS_IMAGE_SOURCE | 1;

pub const V4L2_CID_VBLANK: u32 = V4L2_CID_IMAGE_SOURCE_CLASS_BASE + 1;
pub const V4L2_CID_HBLANK: u32 = V4L2_CID_IMAGE_SOURCE_CLASS_BASE + 2;
pub const V4L2_CID_ANALOGUE_GAIN: u32 = V4L2_CID_IMAGE_SOURCE_CLASS_BASE + 3;

// ============================================================================
// Image processing controls
// ============================================================================

pub const V4L2_CID_IMAGE_PROC_CLASS_BASE: u32 = V4L2_CTRL_CLASS_IMAGE_PROC | 0x900;
pub const V4L2_CID_IMAGE_PROC_CLASS: u32 = V4L2_CTRL_CLASS_IMAGE_PROC | 1;

pub const V4L2_CID_LINK_FREQ: u32 = V4L2_CID_IMAGE_PROC_CLASS_BASE + 1;
pub const V4L2_CID_PIXEL_RATE: u32 = V4L2_CID_IMAGE_PROC_CLASS_BASE + 2;
pub const V4L2_CID_TEST_PATTERN: u32 = V4L2_CID_IMAGE_PROC_CLASS_BASE + 3;

// ============================================================================
// DV-class control IDs
// ============================================================================

pub const V4L2_CID_DV_CLASS_BASE: u32 = V4L2_CTRL_CLASS_DV | 0x900;
pub const V4L2_CID_DV_CLASS: u32 = V4L2_CTRL_CLASS_DV | 1;

pub const V4L2_CID_DV_TX_HOTPLUG: u32 = V4L2_CID_DV_CLASS_BASE + 1;
pub const V4L2_CID_DV_TX_RXSENSE: u32 = V4L2_CID_DV_CLASS_BASE + 2;
pub const V4L2_CID_DV_TX_EDID_PRESENT: u32 = V4L2_CID_DV_CLASS_BASE + 3;

pub const V4L2_CID_DV_TX_MODE: u32 = V4L2_CID_DV_CLASS_BASE + 4;
pub const V4L2_DV_TX_MODE_DVI_D: u32 = 0;
pub const V4L2_DV_TX_MODE_HDMI: u32 = 1;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2DvTxMode {
    DviD = V4L2_DV_TX_MODE_DVI_D,
    Hdmi = V4L2_DV_TX_MODE_HDMI,
}

#[allow(non_camel_case_types)]
pub type v4l2_dv_tx_mode = V4l2DvTxMode;

impl TryFrom<u32> for V4l2DvTxMode {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::DviD),
            1 => Ok(Self::Hdmi),
            _ => Err(VlcError::InvalidArg(format!("invalid v4l2_dv_tx_mode: {v}"))),
        }
    }
}

pub const V4L2_CID_DV_TX_RGB_RANGE: u32 = V4L2_CID_DV_CLASS_BASE + 5;
pub const V4L2_DV_RGB_RANGE_AUTO: u32 = 0;
pub const V4L2_DV_RGB_RANGE_LIMITED: u32 = 1;
pub const V4L2_DV_RGB_RANGE_FULL: u32 = 2;

#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum V4l2DvRgbRange {
    Auto = V4L2_DV_RGB_RANGE_AUTO,
    Limited = V4L2_DV_RGB_RANGE_LIMITED,
    Full = V4L2_DV_RGB_RANGE_FULL,
}

#[allow(non_camel_case_types)]
pub type v4l2_dv_rgb_range = V4l2DvRgbRange;

impl TryFrom<u32> for V4l2DvRgbRange {
    type Error = VlcError;
    fn try_from(v: u32) -> VlcResult<Self> {
        match v {
            0 => Ok(Self::Auto),
            1 => Ok(Self::Limited),
            2 => Ok(Self::Full),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid v4l2_dv_rgb_range: {v}"
            ))),
        }
    }
}

pub const V4L2_CID_DV_RX_POWER_PRESENT: u32 = V4L2_CID_DV_CLASS_BASE + 100;
pub const V4L2_CID_DV_RX_RGB_RANGE: u32 = V4L2_CID_DV_CLASS_BASE + 101;

// ============================================================================
// Unit tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_class_and_cid_offsets_match_upstream() {
        assert_eq!(V4L2_CID_BASE, 0x0098_0900);
        assert_eq!(V4L2_CID_USER_BASE, V4L2_CID_BASE);
        assert_eq!(V4L2_CID_BRIGHTNESS, 0x0098_0900);
        assert_eq!(V4L2_CID_WHITENESS, V4L2_CID_GAMMA);
        assert_eq!(V4L2_CID_LASTP1, V4L2_CID_BASE + 43);
        assert_eq!(V4L2_CID_USER_MEYE_BASE, V4L2_CID_BASE + 0x1000);

        assert_eq!(V4L2_CID_MPEG_BASE, 0x0099_0900);
        assert_eq!(V4L2_CID_MPEG_CX2341X_BASE, 0x0099_1000);
        assert_eq!(V4L2_CID_MPEG_MFC51_BASE, 0x0099_1100);
        assert_eq!(V4L2_CID_CAMERA_CLASS_BASE, 0x009a_0900);
        assert_eq!(V4L2_CID_FM_TX_CLASS_BASE, 0x009b_0900);
        assert_eq!(V4L2_CID_FLASH_CLASS_BASE, 0x009c_0900);
        assert_eq!(V4L2_CID_JPEG_CLASS_BASE, 0x009d_0900);
        assert_eq!(V4L2_CID_IMAGE_SOURCE_CLASS_BASE, 0x009e_0900);
        assert_eq!(V4L2_CID_IMAGE_PROC_CLASS_BASE, 0x009f_0900);
        assert_eq!(V4L2_CID_DV_CLASS_BASE, 0x00a0_0900);
        assert_eq!(V4L2_CID_DV_RX_RGB_RANGE, 0x00a0_0965);
    }

    #[test]
    fn ctrl_class_extraction_works_for_all_classes() {
        assert_eq!(
            V4l2CtrlClass::from_cid(V4L2_CID_BRIGHTNESS),
            Some(V4l2CtrlClass::User)
        );
        assert_eq!(
            V4l2CtrlClass::from_cid(V4L2_CID_MPEG_VIDEO_H264_PROFILE),
            Some(V4l2CtrlClass::Mpeg)
        );
        assert_eq!(
            V4l2CtrlClass::from_cid(V4L2_CID_AUTO_FOCUS_RANGE),
            Some(V4l2CtrlClass::Camera)
        );
        assert_eq!(
            V4l2CtrlClass::from_cid(V4L2_CID_TUNE_PREEMPHASIS),
            Some(V4l2CtrlClass::FmTx)
        );
        assert_eq!(
            V4l2CtrlClass::from_cid(V4L2_CID_FLASH_FAULT),
            Some(V4l2CtrlClass::Flash)
        );
        assert_eq!(
            V4l2CtrlClass::from_cid(V4L2_CID_JPEG_ACTIVE_MARKER),
            Some(V4l2CtrlClass::Jpeg)
        );
        assert_eq!(
            V4l2CtrlClass::from_cid(V4L2_CID_VBLANK),
            Some(V4l2CtrlClass::ImageSource)
        );
        assert_eq!(
            V4l2CtrlClass::from_cid(V4L2_CID_PIXEL_RATE),
            Some(V4l2CtrlClass::ImageProc)
        );
        assert_eq!(
            V4l2CtrlClass::from_cid(V4L2_CID_DV_TX_MODE),
            Some(V4l2CtrlClass::Dv)
        );
        assert_eq!(V4l2CtrlClass::from_cid(0x00ff_0000), None);
        assert_eq!(v4l2_ctrl_id2class(V4L2_CID_MPEG_MFC51_VIDEO_PADDING), V4L2_CTRL_CLASS_MPEG);
    }

    #[test]
    fn enum_try_from_and_helpers_are_consistent() {
        assert_eq!(
            V4l2MpegAudioSamplingFreq::try_from(1).map(|f| f.hz()),
            Ok(48_000)
        );
        assert_eq!(
            V4l2MpegAudioL1Bitrate::try_from(13).map(|b| b.kbps()),
            Ok(448)
        );
        assert_eq!(
            V4l2MpegAudioL2Bitrate::try_from(10).map(|b| b.kbps()),
            Ok(224)
        );
        assert_eq!(
            V4l2MpegAudioL3Bitrate::try_from(13).map(|b| b.kbps()),
            Ok(320)
        );
        assert_eq!(
            V4l2MpegAudioAc3Bitrate::try_from(18).map(|b| b.kbps()),
            Ok(640)
        );
        assert_eq!(
            V4l2MpegVideoAspect::Aspect16x9.rational(),
            VlcRational::new(16, 9)
        );
        assert_eq!(
            V4l2MpegVideoH264VuiSarIdc::Sar40x33.rational(),
            Some(VlcRational::new(40, 33))
        );
        assert_eq!(V4l2MpegVideoH264VuiSarIdc::Extended.rational(), None);
        assert!(V4l2Colorfx::try_from(99).is_err());
        assert!(V4l2SceneMode::try_from(14).is_err());
    }

    #[test]
    fn bitmask_flags_do_not_collide() {
        let lock_all = V4L2_LOCK_EXPOSURE | V4L2_LOCK_WHITE_BALANCE | V4L2_LOCK_FOCUS;
        assert_eq!(lock_all, 0b111);

        let af_bits =
            V4L2_AUTO_FOCUS_STATUS_BUSY | V4L2_AUTO_FOCUS_STATUS_REACHED | V4L2_AUTO_FOCUS_STATUS_FAILED;
        assert_eq!(V4L2_AUTO_FOCUS_STATUS_IDLE, 0);
        assert_eq!(af_bits, 0b111);

        let flash_faults = V4L2_FLASH_FAULT_OVER_VOLTAGE
            | V4L2_FLASH_FAULT_TIMEOUT
            | V4L2_FLASH_FAULT_OVER_TEMPERATURE
            | V4L2_FLASH_FAULT_SHORT_CIRCUIT
            | V4L2_FLASH_FAULT_OVER_CURRENT
            | V4L2_FLASH_FAULT_INDICATOR;
        assert_eq!(flash_faults, 0x3f);

        let jpeg_markers = V4L2_JPEG_ACTIVE_MARKER_APP0
            | V4L2_JPEG_ACTIVE_MARKER_APP1
            | V4L2_JPEG_ACTIVE_MARKER_COM
            | V4L2_JPEG_ACTIVE_MARKER_DQT
            | V4L2_JPEG_ACTIVE_MARKER_DHT;
        assert_eq!(jpeg_markers, 0x0007_0003);
    }
}
