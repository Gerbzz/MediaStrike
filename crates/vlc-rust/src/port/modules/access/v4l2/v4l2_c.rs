//! Pure-Rust port of `videolan/vlc` `modules/access/v4l2/v4l2.c`
//! (Video4Linux2 input module option definitions, MRL parsing, device opening,
//! and video standard resolution).
//!
//! Upstream provenance:
//! - Source file: `modules/access/v4l2/v4l2.c`
//! - Copyright (C) 2002-2009 VLC authors and VideoLAN
//! - Copyright (C) 2011-2012 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Configuration variable prefix for the V4L2 module (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "v4l2-";

/// Maximum video output width (`VOUT_MAX_WIDTH`).
pub const VOUT_MAX_WIDTH: i64 = 4096;

/// V4L2 video standard bitmask (`v4l2_std_id`).
pub type V4l2StdId = u64;

/// V4L2 capability flag indicating `device_caps` is populated.
pub const V4L2_CAP_DEVICE_CAPS: u32 = 0x8000_0000;

// Power line frequency control values (`linux/v4l2-controls.h`).
pub const V4L2_CID_POWER_LINE_FREQUENCY_DISABLED: i32 = 0;
pub const V4L2_CID_POWER_LINE_FREQUENCY_50HZ: i32 = 1;
pub const V4L2_CID_POWER_LINE_FREQUENCY_60HZ: i32 = 2;
pub const V4L2_CID_POWER_LINE_FREQUENCY_AUTO: i32 = 3;

// Color effect control values (`linux/v4l2-controls.h`).
pub const V4L2_COLORFX_NONE: i32 = 0;
pub const V4L2_COLORFX_BW: i32 = 1;
pub const V4L2_COLORFX_SEPIA: i32 = 2;
pub const V4L2_COLORFX_NEGATIVE: i32 = 3;
pub const V4L2_COLORFX_EMBOSS: i32 = 4;
pub const V4L2_COLORFX_SKETCH: i32 = 5;
pub const V4L2_COLORFX_SKY_BLUE: i32 = 6;
pub const V4L2_COLORFX_GRASS_GREEN: i32 = 7;
pub const V4L2_COLORFX_SKIN_WHITEN: i32 = 8;
pub const V4L2_COLORFX_VIVID: i32 = 9;

// Tuner audio mode values (`linux/videodev2.h`).
pub const V4L2_TUNER_MODE_MONO: i32 = 0x0000;
pub const V4L2_TUNER_MODE_STEREO: i32 = 0x0001;
pub const V4L2_TUNER_MODE_LANG2: i32 = 0x0002;
pub const V4L2_TUNER_MODE_LANG1: i32 = 0x0003;
pub const V4L2_TUNER_MODE_LANG1_LANG2: i32 = 0x0004;

// Video standard bitmasks (`linux/videodev2.h`).
pub const V4L2_STD_PAL_B: V4l2StdId = 0x0000_0001;
pub const V4L2_STD_PAL_B1: V4l2StdId = 0x0000_0002;
pub const V4L2_STD_PAL_G: V4l2StdId = 0x0000_0004;
pub const V4L2_STD_PAL_H: V4l2StdId = 0x0000_0008;
pub const V4L2_STD_PAL_I: V4l2StdId = 0x0000_0010;
pub const V4L2_STD_PAL_D: V4l2StdId = 0x0000_0020;
pub const V4L2_STD_PAL_D1: V4l2StdId = 0x0000_0040;
pub const V4L2_STD_PAL_K: V4l2StdId = 0x0000_0080;

pub const V4L2_STD_PAL_M: V4l2StdId = 0x0000_0100;
pub const V4L2_STD_PAL_N: V4l2StdId = 0x0000_0200;
pub const V4L2_STD_PAL_NC: V4l2StdId = 0x0000_0400;
pub const V4L2_STD_PAL_60: V4l2StdId = 0x0000_0800;

pub const V4L2_STD_NTSC_M: V4l2StdId = 0x0000_1000;
pub const V4L2_STD_NTSC_M_JP: V4l2StdId = 0x0000_2000;
pub const V4L2_STD_NTSC_443: V4l2StdId = 0x0000_4000;
pub const V4L2_STD_NTSC_M_KR: V4l2StdId = 0x0000_8000;

pub const V4L2_STD_SECAM_B: V4l2StdId = 0x0001_0000;
pub const V4L2_STD_SECAM_D: V4l2StdId = 0x0002_0000;
pub const V4L2_STD_SECAM_G: V4l2StdId = 0x0004_0000;
pub const V4L2_STD_SECAM_H: V4l2StdId = 0x0008_0000;
pub const V4L2_STD_SECAM_K: V4l2StdId = 0x0010_0000;
pub const V4L2_STD_SECAM_K1: V4l2StdId = 0x0020_0000;
pub const V4L2_STD_SECAM_L: V4l2StdId = 0x0040_0000;
pub const V4L2_STD_SECAM_LC: V4l2StdId = 0x0080_0000;

pub const V4L2_STD_ATSC_8_VSB: V4l2StdId = 0x0100_0000;
pub const V4L2_STD_ATSC_16_VSB: V4l2StdId = 0x0200_0000;

pub const V4L2_STD_NTSC: V4l2StdId = V4L2_STD_NTSC_M | V4L2_STD_NTSC_M_JP | V4L2_STD_NTSC_M_KR;
pub const V4L2_STD_SECAM_DK: V4l2StdId = V4L2_STD_SECAM_D | V4L2_STD_SECAM_K | V4L2_STD_SECAM_K1;
pub const V4L2_STD_SECAM: V4l2StdId = V4L2_STD_SECAM_B
    | V4L2_STD_SECAM_G
    | V4L2_STD_SECAM_H
    | V4L2_STD_SECAM_DK
    | V4L2_STD_SECAM_L
    | V4L2_STD_SECAM_LC;
pub const V4L2_STD_PAL_BG: V4l2StdId = V4L2_STD_PAL_B | V4L2_STD_PAL_B1 | V4L2_STD_PAL_G;
pub const V4L2_STD_PAL_DK: V4l2StdId = V4L2_STD_PAL_D | V4L2_STD_PAL_D1 | V4L2_STD_PAL_K;
pub const V4L2_STD_PAL: V4l2StdId =
    V4L2_STD_PAL_BG | V4L2_STD_PAL_DK | V4L2_STD_PAL_H | V4L2_STD_PAL_I;

pub const V4L2_STD_B: V4l2StdId = V4L2_STD_PAL_B | V4L2_STD_PAL_B1 | V4L2_STD_SECAM_B;
pub const V4L2_STD_G: V4l2StdId = V4L2_STD_PAL_G | V4L2_STD_SECAM_G;
pub const V4L2_STD_H: V4l2StdId = V4L2_STD_PAL_H | V4L2_STD_SECAM_H;
pub const V4L2_STD_L: V4l2StdId = V4L2_STD_SECAM_L | V4L2_STD_SECAM_LC;
pub const V4L2_STD_GH: V4l2StdId = V4L2_STD_G | V4L2_STD_H;
pub const V4L2_STD_DK: V4l2StdId = V4L2_STD_PAL_DK | V4L2_STD_SECAM_DK;
pub const V4L2_STD_BG: V4l2StdId = V4L2_STD_B | V4L2_STD_G;
pub const V4L2_STD_MN: V4l2StdId =
    V4L2_STD_PAL_M | V4L2_STD_PAL_N | V4L2_STD_PAL_NC | V4L2_STD_NTSC;
pub const V4L2_STD_MTS: V4l2StdId =
    V4L2_STD_NTSC_M | V4L2_STD_PAL_M | V4L2_STD_PAL_N | V4L2_STD_PAL_NC;
pub const V4L2_STD_525_60: V4l2StdId =
    V4L2_STD_PAL_M | V4L2_STD_PAL_60 | V4L2_STD_NTSC | V4L2_STD_NTSC_443;
pub const V4L2_STD_625_50: V4l2StdId =
    V4L2_STD_PAL | V4L2_STD_PAL_N | V4L2_STD_PAL_NC | V4L2_STD_SECAM;
pub const V4L2_STD_ATSC: V4l2StdId = V4L2_STD_ATSC_8_VSB | V4L2_STD_ATSC_16_VSB;
pub const V4L2_STD_UNKNOWN: V4l2StdId = 0;
pub const V4L2_STD_ALL: V4l2StdId = V4L2_STD_525_60 | V4L2_STD_625_50;

// Option description strings from `v4l2.c`.
pub const VIDEO_DEVICE_TEXT: &str = "Video capture device";
pub const VIDEO_DEVICE_LONGTEXT: &str = "Video capture device node.";
pub const VBI_DEVICE_TEXT: &str = "VBI capture device";
pub const VBI_DEVICE_LONGTEXT: &str =
    "The device node where VBI data can be read (for closed captions).";
pub const STANDARD_TEXT: &str = "Standard";
pub const STANDARD_LONGTEXT: &str = "Video standard (Default, SECAM, PAL, or NTSC).";
pub const CHROMA_TEXT: &str = "Video input chroma format";
pub const CHROMA_LONGTEXT: &str = "Force the Video4Linux2 video device to use a specific chroma format (eg. I420 or I422 for raw images, MJPG for M-JPEG compressed input). Complete list: GREY, I240, RV16, RV15, RV24, RV32, YUY2, YUYV, UYVY, I41N, I422, I420, I411, I410, MJPG";
pub const INPUT_TEXT: &str = "Input";
pub const INPUT_LONGTEXT: &str = "Input of the card to use (see debug).";
pub const AUDIO_INPUT_TEXT: &str = "Audio input";
pub const AUDIO_INPUT_LONGTEXT: &str = "Audio input of the card to use (see debug).";
pub const WIDTH_TEXT: &str = "Width";
pub const HEIGHT_TEXT: &str = "Height";
pub const SIZE_LONGTEXT: &str =
    "The specified pixel resolution is forced (if both width and height are strictly positive).";
pub const FPS_TEXT: &str = "Frame rate";
pub const FPS_LONGTEXT: &str = "Maximum frame rate to use (0 = no limits).";

pub const RADIO_DEVICE_TEXT: &str = "Radio device";
pub const RADIO_DEVICE_LONGTEXT: &str = "Radio tuner device node.";
pub const FREQUENCY_TEXT: &str = "Frequency";
pub const FREQUENCY_LONGTEXT: &str = "Tuner frequency in Hz or kHz (see debug output).";
pub const TUNER_AUDIO_MODE_TEXT: &str = "Audio mode";
pub const TUNER_AUDIO_MODE_LONGTEXT: &str = "Tuner audio mono/stereo and track selection.";

pub const CTRL_RESET_TEXT: &str = "Reset controls";
pub const CTRL_RESET_LONGTEXT: &str = "Reset controls to defaults.";
pub const BRIGHTNESS_TEXT: &str = "Brightness";
pub const BRIGHTNESS_LONGTEXT: &str = "Picture brightness or black level.";
pub const BRIGHTNESS_AUTO_TEXT: &str = "Automatic brightness";
pub const BRIGHTNESS_AUTO_LONGTEXT: &str = "Automatically adjust the picture brightness.";
pub const CONTRAST_TEXT: &str = "Contrast";
pub const CONTRAST_LONGTEXT: &str = "Picture contrast or luma gain.";
pub const SATURATION_TEXT: &str = "Saturation";
pub const SATURATION_LONGTEXT: &str = "Picture saturation or chroma gain.";
pub const HUE_TEXT: &str = "Hue";
pub const HUE_LONGTEXT: &str = "Hue or color balance.";
pub const HUE_AUTO_TEXT: &str = "Automatic hue";
pub const HUE_AUTO_LONGTEXT: &str = "Automatically adjust the picture hue.";
pub const WHITE_BALANCE_TEMP_TEXT: &str = "White balance temperature (K)";
pub const WHITE_BALANCE_TEMP_LONGTEXT: &str = "White balance temperature as a color temperation in Kelvin (2800 is minimum incandescence, 6500 is maximum daylight).";
pub const AUTOWHITEBALANCE_TEXT: &str = "Automatic white balance";
pub const AUTOWHITEBALANCE_LONGTEXT: &str = "Automatically adjust the picture white balance.";
pub const REDBALANCE_TEXT: &str = "Red balance";
pub const REDBALANCE_LONGTEXT: &str = "Red chroma balance.";
pub const BLUEBALANCE_TEXT: &str = "Blue balance";
pub const BLUEBALANCE_LONGTEXT: &str = "Blue chroma balance.";
pub const GAMMA_TEXT: &str = "Gamma";
pub const GAMMA_LONGTEXT: &str = "Gamma adjust.";
pub const AUTOGAIN_TEXT: &str = "Automatic gain";
pub const AUTOGAIN_LONGTEXT: &str = "Automatically set the video gain.";
pub const GAIN_TEXT: &str = "Gain";
pub const GAIN_LONGTEXT: &str = "Picture gain.";
pub const SHARPNESS_TEXT: &str = "Sharpness";
pub const SHARPNESS_LONGTEXT: &str = "Sharpness filter adjust.";
pub const CHROMA_GAIN_TEXT: &str = "Chroma gain";
pub const CHROMA_GAIN_LONGTEXT: &str = "Chroma gain control.";
pub const CHROMA_GAIN_AUTO_TEXT: &str = "Automatic chroma gain";
pub const CHROMA_GAIN_AUTO_LONGTEXT: &str = "Automatically control the chroma gain.";
pub const POWER_FREQ_TEXT: &str = "Power line frequency";
pub const POWER_FREQ_LONGTEXT: &str = "Power line frequency anti-flicker filter.";
pub const BKLT_COMPENSATE_TEXT: &str = "Backlight compensation";
pub const BKLT_COMPENSATE_LONGTEXT: &str = BKLT_COMPENSATE_TEXT;
pub const BAND_STOP_FILTER_TEXT: &str = "Band-stop filter";
pub const BAND_STOP_FILTER_LONGTEXT: &str =
    "Cut a light band induced by fluorescent lighting (unit undocumented).";
pub const HFLIP_TEXT: &str = "Horizontal flip";
pub const HFLIP_LONGTEXT: &str = "Flip the picture horizontally.";
pub const VFLIP_TEXT: &str = "Vertical flip";
pub const VFLIP_LONGTEXT: &str = "Flip the picture vertically.";
pub const ROTATE_TEXT: &str = "Rotate (degrees)";
pub const ROTATE_LONGTEXT: &str = "Picture rotation angle (in degrees).";
pub const COLOR_KILLER_TEXT: &str = "Color killer";
pub const COLOR_KILLER_LONGTEXT: &str = "Enable the color killer, i.e. switch to black & white picture whenever the signal is weak.";
pub const COLOR_EFFECT_TEXT: &str = "Color effect";
pub const COLOR_EFFECT_LONGTEXT: &str = "Select a color effect.";

pub const AUDIO_VOLUME_TEXT: &str = "Audio volume";
pub const AUDIO_VOLUME_LONGTEXT: &str = "Volume of the audio input.";
pub const AUDIO_BALANCE_TEXT: &str = "Audio balance";
pub const AUDIO_BALANCE_LONGTEXT: &str = "Balance of the audio input.";
pub const AUDIO_BASS_TEXT: &str = "Bass level";
pub const AUDIO_BASS_LONGTEXT: &str = "Bass adjustment of the audio input.";
pub const AUDIO_TREBLE_TEXT: &str = "Treble level";
pub const AUDIO_TREBLE_LONGTEXT: &str = "Treble adjustment of the audio input.";
pub const AUDIO_MUTE_TEXT: &str = "Mute";
pub const AUDIO_MUTE_LONGTEXT: &str = "Mute the audio.";
pub const AUDIO_LOUDNESS_TEXT: &str = "Loudness mode";
pub const AUDIO_LOUDNESS_LONGTEXT: &str = "Loudness mode a.k.a. bass boost.";

pub const S_CTRLS_TEXT: &str = "v4l2 driver controls";
pub const S_CTRLS_LONGTEXT: &str = "Set the v4l2 driver controls to the values specified using a comma separated list optionally encapsulated by curly braces (e.g.: {video_bitrate=6000000,audio_crc=0,stream_type=3} ). To list available controls, increase verbosity (-vv) or use the v4l2-ctl application.";

pub const ASPECT_TEXT: &str = "Picture aspect-ratio n:m";
pub const ASPECT_LONGTEXT: &str = "Define input picture aspect-ratio to use. Default is 4:3";

pub const POWER_FREQ_VLC: [i32; 5] = [
    -1,
    V4L2_CID_POWER_LINE_FREQUENCY_DISABLED,
    V4L2_CID_POWER_LINE_FREQUENCY_50HZ,
    V4L2_CID_POWER_LINE_FREQUENCY_60HZ,
    V4L2_CID_POWER_LINE_FREQUENCY_AUTO,
];

pub const POWER_FREQ_USER: [&str; 5] = ["Unspecified", "Off", "50 Hz", "60 Hz", "Automatic"];

pub const COLORFX_VLC: [i32; 11] = [
    -1,
    V4L2_COLORFX_NONE,
    V4L2_COLORFX_BW,
    V4L2_COLORFX_SEPIA,
    V4L2_COLORFX_NEGATIVE,
    V4L2_COLORFX_EMBOSS,
    V4L2_COLORFX_SKETCH,
    V4L2_COLORFX_SKY_BLUE,
    V4L2_COLORFX_GRASS_GREEN,
    V4L2_COLORFX_SKIN_WHITEN,
    V4L2_COLORFX_VIVID,
];

pub const COLORFX_USER: [&str; 11] = [
    "Unspecified",
    "None",
    "Black & white",
    "Sepia",
    "Negative",
    "Emboss",
    "Sketch",
    "Sky blue",
    "Grass green",
    "Skin whiten",
    "Vivid",
];

pub const TRISTATE_VLC: [i32; 3] = [-1, 0, 1];
pub const TRISTATE_USER: [&str; 3] = ["Unspecified", "Off", "On"];

pub const STANDARDS_V4L2: [V4l2StdId; 46] = [
    V4L2_STD_UNKNOWN,
    V4L2_STD_ALL,
    V4L2_STD_PAL,
    V4L2_STD_PAL_BG,
    V4L2_STD_PAL_DK,
    V4L2_STD_NTSC,
    V4L2_STD_SECAM,
    V4L2_STD_SECAM_DK,
    V4L2_STD_MTS,
    V4L2_STD_525_60,
    V4L2_STD_625_50,
    V4L2_STD_ATSC,
    V4L2_STD_B,
    V4L2_STD_G,
    V4L2_STD_H,
    V4L2_STD_L,
    V4L2_STD_GH,
    V4L2_STD_DK,
    V4L2_STD_BG,
    V4L2_STD_MN,
    V4L2_STD_PAL_B,
    V4L2_STD_PAL_B1,
    V4L2_STD_PAL_G,
    V4L2_STD_PAL_H,
    V4L2_STD_PAL_I,
    V4L2_STD_PAL_D,
    V4L2_STD_PAL_D1,
    V4L2_STD_PAL_K,
    V4L2_STD_PAL_M,
    V4L2_STD_PAL_N,
    V4L2_STD_PAL_NC,
    V4L2_STD_PAL_60,
    V4L2_STD_NTSC_M,
    V4L2_STD_NTSC_M_JP,
    V4L2_STD_NTSC_443,
    V4L2_STD_NTSC_M_KR,
    V4L2_STD_SECAM_B,
    V4L2_STD_SECAM_D,
    V4L2_STD_SECAM_G,
    V4L2_STD_SECAM_H,
    V4L2_STD_SECAM_K,
    V4L2_STD_SECAM_K1,
    V4L2_STD_SECAM_L,
    V4L2_STD_SECAM_LC,
    V4L2_STD_ATSC_8_VSB,
    V4L2_STD_ATSC_16_VSB,
];

pub const STANDARDS_VLC: [&str; 46] = [
    "",
    "ALL",
    "PAL",
    "PAL_BG",
    "PAL_DK",
    "NTSC",
    "SECAM",
    "SECAM_DK",
    "MTS",
    "525_60",
    "625_50",
    "ATSC",
    "B",
    "G",
    "H",
    "L",
    "GH",
    "DK",
    "BG",
    "MN",
    "PAL_B",
    "PAL_B1",
    "PAL_G",
    "PAL_H",
    "PAL_I",
    "PAL_D",
    "PAL_D1",
    "PAL_K",
    "PAL_M",
    "PAL_N",
    "PAL_Nc",
    "PAL_60",
    "NTSC_M",
    "NTSC_M_JP",
    "NTSC_443",
    "NTSC_M_KR",
    "SECAM_B",
    "SECAM_D",
    "SECAM_G",
    "SECAM_H",
    "SECAM_K",
    "SECAM_K1",
    "SECAM_L",
    "SECAM_LC",
    "ATSC_8_VSB",
    "ATSC_16_VSB",
];

pub const STANDARDS_USER: [&str; 46] = [
    "Undefined",
    "All",
    "PAL",
    "PAL B/G",
    "PAL D/K",
    "NTSC",
    "SECAM",
    "SECAM D/K",
    "Multichannel television sound (MTS)",
    "525 lines / 60 Hz",
    "625 lines / 50 Hz",
    "ATSC",
    "PAL/SECAM B",
    "PAL/SECAM G",
    "PAL/SECAM H",
    "PAL/SECAM L",
    "PAL/SECAM G/H",
    "PAL/SECAM D/K",
    "PAL/SECAM B/G",
    "PAL/NTSC M/N",
    "PAL B",
    "PAL B1",
    "PAL G",
    "PAL H",
    "PAL I",
    "PAL D",
    "PAL D1",
    "PAL K",
    "PAL M",
    "PAL N",
    "PAL N Argentina",
    "PAL 60",
    "NTSC M",
    "NTSC M Japan",
    "NTSC 443",
    "NTSC M South Korea",
    "SECAM B",
    "SECAM D",
    "SECAM G",
    "SECAM H",
    "SECAM K",
    "SECAM K1",
    "SECAM L",
    "SECAM L/C",
    "ATSC 8-VSB",
    "ATSC 16-VSB",
];

pub const TUNER_AUDIO_MODES_LIST: [i32; 5] = [
    V4L2_TUNER_MODE_MONO,
    V4L2_TUNER_MODE_STEREO,
    V4L2_TUNER_MODE_LANG1,
    V4L2_TUNER_MODE_LANG2,
    V4L2_TUNER_MODE_LANG1_LANG2,
];

pub const TUNER_AUDIO_MODES_LIST_TEXT: [&str; 5] = [
    "Mono",
    "Stereo",
    "Primary language",
    "Secondary language or program",
    "Dual mono",
];

/// Option default value in module descriptor.
#[derive(Debug, Clone, PartialEq)]
pub enum V4l2OptionKind {
    LoadFile(Option<&'static str>),
    String(Option<&'static str>),
    Integer(i64),
    Bool(bool),
}

/// Option specification matching `vlc_module_begin` entries in `v4l2.c`.
#[derive(Debug, Clone, PartialEq)]
pub struct V4l2OptionSpec {
    pub name: &'static str,
    pub section: &'static str,
    pub kind: V4l2OptionKind,
    pub text: &'static str,
    pub longtext: &'static str,
    pub safe: bool,
    pub int_range: Option<(i64, i64)>,
}

/// Submodule registration metadata matching `add_submodule()` in `v4l2.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct V4l2SubmoduleSpec {
    pub description: &'static str,
    pub shortcuts: &'static [&'static str],
    pub capability: &'static str,
    pub score: i32,
    pub open_callback: &'static str,
    pub close_callback: &'static str,
}

/// Full module descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone)]
pub struct V4l2ModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub category: &'static str,
    pub shortcuts: &'static [&'static str],
    pub capability: &'static str,
    pub score: i32,
    pub open_callback: &'static str,
    pub close_callback: &'static str,
    pub options: Vec<V4l2OptionSpec>,
    pub submodules: Vec<V4l2SubmoduleSpec>,
}

/// Builds the V4L2 module descriptor mirroring `vlc_module_begin()` in `v4l2.c`.
pub fn v4l2_module_descriptor(zvbi_compiled: bool) -> V4l2ModuleDescriptor {
    let mut options = Vec::new();
    let s_video = "Video input";
    options.push(V4l2OptionSpec {
        name: "v4l2-dev",
        section: s_video,
        kind: V4l2OptionKind::LoadFile(Some("/dev/video0")),
        text: VIDEO_DEVICE_TEXT,
        longtext: VIDEO_DEVICE_LONGTEXT,
        safe: true,
        int_range: None,
    });
    if zvbi_compiled {
        options.push(V4l2OptionSpec {
            name: "v4l2-vbidev",
            section: s_video,
            kind: V4l2OptionKind::LoadFile(None),
            text: VBI_DEVICE_TEXT,
            longtext: VBI_DEVICE_LONGTEXT,
            safe: false,
            int_range: None,
        });
    }
    options.extend([
        V4l2OptionSpec {
            name: "v4l2-standard",
            section: s_video,
            kind: V4l2OptionKind::String(Some("")),
            text: STANDARD_TEXT,
            longtext: STANDARD_LONGTEXT,
            safe: true,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-chroma",
            section: s_video,
            kind: V4l2OptionKind::String(None),
            text: CHROMA_TEXT,
            longtext: CHROMA_LONGTEXT,
            safe: true,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-input",
            section: s_video,
            kind: V4l2OptionKind::Integer(0),
            text: INPUT_TEXT,
            longtext: INPUT_LONGTEXT,
            safe: true,
            int_range: Some((0, 0xFFFF_FFFE)),
        },
        V4l2OptionSpec {
            name: "v4l2-audio-input",
            section: s_video,
            kind: V4l2OptionKind::Integer(-1),
            text: AUDIO_INPUT_TEXT,
            longtext: AUDIO_INPUT_LONGTEXT,
            safe: true,
            int_range: Some((-1, 0xFFFF_FFFE)),
        },
        V4l2OptionSpec {
            name: "v4l2-width",
            section: s_video,
            kind: V4l2OptionKind::Integer(0),
            text: WIDTH_TEXT,
            longtext: SIZE_LONGTEXT,
            safe: true,
            int_range: Some((0, VOUT_MAX_WIDTH)),
        },
        V4l2OptionSpec {
            name: "v4l2-height",
            section: s_video,
            kind: V4l2OptionKind::Integer(0),
            text: HEIGHT_TEXT,
            longtext: SIZE_LONGTEXT,
            safe: true,
            int_range: Some((0, VOUT_MAX_WIDTH)),
        },
        V4l2OptionSpec {
            name: "v4l2-aspect-ratio",
            section: s_video,
            kind: V4l2OptionKind::String(Some("4:3")),
            text: ASPECT_TEXT,
            longtext: ASPECT_LONGTEXT,
            safe: true,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-fps",
            section: s_video,
            kind: V4l2OptionKind::String(Some("60")),
            text: FPS_TEXT,
            longtext: FPS_LONGTEXT,
            safe: true,
            int_range: None,
        },
    ]);

    let s_tuner = "Tuner";
    options.extend([
        V4l2OptionSpec {
            name: "v4l2-radio-dev",
            section: s_tuner,
            kind: V4l2OptionKind::LoadFile(Some("/dev/radio0")),
            text: RADIO_DEVICE_TEXT,
            longtext: RADIO_DEVICE_LONGTEXT,
            safe: true,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-tuner-frequency",
            section: s_tuner,
            kind: V4l2OptionKind::Integer(-1),
            text: FREQUENCY_TEXT,
            longtext: FREQUENCY_LONGTEXT,
            safe: true,
            int_range: Some((-1, 0xFFFF_FFFE)),
        },
        V4l2OptionSpec {
            name: "v4l2-tuner-audio-mode",
            section: s_tuner,
            kind: V4l2OptionKind::Integer(i64::from(V4L2_TUNER_MODE_LANG1)),
            text: TUNER_AUDIO_MODE_TEXT,
            longtext: TUNER_AUDIO_MODE_LONGTEXT,
            safe: true,
            int_range: None,
        },
    ]);

    let s_ctrl = "Controls";
    options.extend([
        V4l2OptionSpec {
            name: "v4l2-controls-reset",
            section: s_ctrl,
            kind: V4l2OptionKind::Bool(false),
            text: CTRL_RESET_TEXT,
            longtext: CTRL_RESET_LONGTEXT,
            safe: true,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-brightness",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: BRIGHTNESS_TEXT,
            longtext: BRIGHTNESS_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-brightness-auto",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: BRIGHTNESS_AUTO_TEXT,
            longtext: BRIGHTNESS_AUTO_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-contrast",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: CONTRAST_TEXT,
            longtext: CONTRAST_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-saturation",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: SATURATION_TEXT,
            longtext: SATURATION_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-hue",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: HUE_TEXT,
            longtext: HUE_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-hue-auto",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: HUE_AUTO_TEXT,
            longtext: HUE_AUTO_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-white-balance-temperature",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: WHITE_BALANCE_TEMP_TEXT,
            longtext: WHITE_BALANCE_TEMP_LONGTEXT,
            safe: false,
            int_range: Some((-1, 6500)),
        },
        V4l2OptionSpec {
            name: "v4l2-auto-white-balance",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: AUTOWHITEBALANCE_TEXT,
            longtext: AUTOWHITEBALANCE_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-red-balance",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: REDBALANCE_TEXT,
            longtext: REDBALANCE_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-blue-balance",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: BLUEBALANCE_TEXT,
            longtext: BLUEBALANCE_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-gamma",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: GAMMA_TEXT,
            longtext: GAMMA_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-autogain",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: AUTOGAIN_TEXT,
            longtext: AUTOGAIN_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-gain",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: GAIN_TEXT,
            longtext: GAIN_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-sharpness",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: SHARPNESS_TEXT,
            longtext: SHARPNESS_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-chroma-gain",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: CHROMA_GAIN_TEXT,
            longtext: CHROMA_GAIN_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-chroma-gain-auto",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: CHROMA_GAIN_AUTO_TEXT,
            longtext: CHROMA_GAIN_AUTO_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-power-line-frequency",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: POWER_FREQ_TEXT,
            longtext: POWER_FREQ_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-backlight-compensation",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: BKLT_COMPENSATE_TEXT,
            longtext: BKLT_COMPENSATE_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-band-stop-filter",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: BAND_STOP_FILTER_TEXT,
            longtext: BAND_STOP_FILTER_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-hflip",
            section: s_ctrl,
            kind: V4l2OptionKind::Bool(false),
            text: HFLIP_TEXT,
            longtext: HFLIP_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-vflip",
            section: s_ctrl,
            kind: V4l2OptionKind::Bool(false),
            text: VFLIP_TEXT,
            longtext: VFLIP_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-rotate",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: ROTATE_TEXT,
            longtext: ROTATE_LONGTEXT,
            safe: false,
            int_range: Some((-1, 359)),
        },
        V4l2OptionSpec {
            name: "v4l2-color-killer",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: COLOR_KILLER_TEXT,
            longtext: COLOR_KILLER_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-color-effect",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: COLOR_EFFECT_TEXT,
            longtext: COLOR_EFFECT_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-audio-volume",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: AUDIO_VOLUME_TEXT,
            longtext: AUDIO_VOLUME_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-audio-balance",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: AUDIO_BALANCE_TEXT,
            longtext: AUDIO_BALANCE_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-audio-mute",
            section: s_ctrl,
            kind: V4l2OptionKind::Bool(false),
            text: AUDIO_MUTE_TEXT,
            longtext: AUDIO_MUTE_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-audio-bass",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: AUDIO_BASS_TEXT,
            longtext: AUDIO_BASS_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-audio-treble",
            section: s_ctrl,
            kind: V4l2OptionKind::Integer(-1),
            text: AUDIO_TREBLE_TEXT,
            longtext: AUDIO_TREBLE_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-audio-loudness",
            section: s_ctrl,
            kind: V4l2OptionKind::Bool(false),
            text: AUDIO_LOUDNESS_TEXT,
            longtext: AUDIO_LOUDNESS_LONGTEXT,
            safe: false,
            int_range: None,
        },
        V4l2OptionSpec {
            name: "v4l2-set-ctrls",
            section: s_ctrl,
            kind: V4l2OptionKind::String(None),
            text: S_CTRLS_TEXT,
            longtext: S_CTRLS_LONGTEXT,
            safe: true,
            int_range: None,
        },
    ]);

    V4l2ModuleDescriptor {
        shortname: "V4L",
        description: "Video4Linux input",
        category: "SUBCAT_INPUT_ACCESS",
        shortcuts: &["v4l", "v4l2"],
        capability: "access",
        score: 2,
        open_callback: "DemuxOpen",
        close_callback: "DemuxClose",
        options,
        submodules: vec![
            V4l2SubmoduleSpec {
                description: "Video4Linux compressed A/V input",
                shortcuts: &["v4l", "v4l2", "v4l2c"],
                capability: "access",
                score: 0,
                open_callback: "AccessOpen",
                close_callback: "AccessClose",
            },
            V4l2SubmoduleSpec {
                description: "Video4Linux radio tuner",
                shortcuts: &["radio"],
                capability: "access",
                score: 1,
                open_callback: "RadioOpen",
                close_callback: "RadioClose",
            },
        ],
    }
}

/// Log severity level mirroring `msg_Dbg`, `msg_Warn`, `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Warn,
    Error,
}

/// Recorded VLC object diagnostic message.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Lightweight `vlc_object_t` variable & diagnostic container for V4L2.
#[derive(Debug, Default, Clone)]
pub struct V4l2Object {
    vars: HashMap<String, VlcValue>,
    option_types: HashMap<String, V4l2OptionSpec>,
    logs: Vec<VlcLogEntry>,
}

impl V4l2Object {
    /// Creates an empty `V4l2Object` with no pre-populated variables.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a `V4l2Object` seeded with all default option definitions from
    /// `v4l2_module_descriptor`.
    pub fn with_defaults(zvbi_compiled: bool) -> Self {
        let mut obj = Self::new();
        let desc = v4l2_module_descriptor(zvbi_compiled);
        for spec in desc.options {
            let val = match spec.kind {
                V4l2OptionKind::LoadFile(Some(s)) | V4l2OptionKind::String(Some(s)) => {
                    Some(VlcValue::String(s.to_string()))
                }
                V4l2OptionKind::LoadFile(None) | V4l2OptionKind::String(None) => None,
                V4l2OptionKind::Integer(i) => Some(VlcValue::Int(i)),
                V4l2OptionKind::Bool(b) => Some(VlcValue::Bool(b)),
            };
            if let Some(v) = val {
                obj.vars.insert(spec.name.to_string(), v);
            }
            obj.option_types.insert(spec.name.to_string(), spec);
        }
        obj
    }

    /// Creates or ensures existence of a string variable (`var_Create(..., VLC_VAR_STRING)`).
    pub fn var_create_string(&mut self, name: &str) {
        self.vars
            .entry(name.to_string())
            .or_insert_with(|| VlcValue::String(String::new()));
    }

    /// Sets a string variable (`var_SetString`).
    pub fn var_set_string(&mut self, name: &str, value: impl Into<String>) {
        self.vars
            .insert(name.to_string(), VlcValue::String(value.into()));
    }

    /// Sets an arbitrary `VlcValue`.
    pub fn var_set(&mut self, name: &str, value: VlcValue) {
        self.vars.insert(name.to_string(), value);
    }

    /// Reads an inherited string variable (`var_InheritString`).
    pub fn var_inherit_string(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Reads an inherited integer variable (`var_InheritInteger`).
    pub fn var_inherit_integer(&self, name: &str) -> Option<i64> {
        match self.vars.get(name) {
            Some(VlcValue::Int(i)) => Some(*i),
            _ => None,
        }
    }

    /// Reads an inherited boolean variable (`var_InheritBool`).
    pub fn var_inherit_bool(&self, name: &str) -> Option<bool> {
        match self.vars.get(name) {
            Some(VlcValue::Bool(b)) => Some(*b),
            _ => None,
        }
    }

    /// Reads any stored variable value.
    pub fn var_get(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }

    /// Appends a debug log entry (`msg_Dbg`).
    pub fn msg_dbg(&mut self, message: impl Into<String>) {
        self.logs.push(VlcLogEntry {
            level: LogLevel::Debug,
            message: message.into(),
        });
    }

    /// Appends a warning log entry (`msg_Warn`).
    pub fn msg_warn(&mut self, message: impl Into<String>) {
        self.logs.push(VlcLogEntry {
            level: LogLevel::Warn,
            message: message.into(),
        });
    }

    /// Appends an error log entry (`msg_Err`).
    pub fn msg_err(&mut self, message: impl Into<String>) {
        self.logs.push(VlcLogEntry {
            level: LogLevel::Error,
            message: message.into(),
        });
    }

    /// Returns recorded log entries.
    pub fn logs(&self) -> &[VlcLogEntry] {
        &self.logs
    }

    /// Parses colon-separated option tokens into prefixed variables,
    /// mirroring VLC's `var_LocationParse`.
    pub fn var_location_parse(&mut self, options: &str, prefix: &str) {
        for token in options.split(':') {
            if token.is_empty() {
                continue;
            }
            if let Some((raw_key, raw_val)) = token.split_once('=') {
                if raw_key.is_empty() {
                    continue;
                }
                let full_name = format!("{prefix}{raw_key}");
                let parsed = self.coerce_option_value(&full_name, raw_val);
                self.vars.insert(full_name, parsed);
            } else if let Some(stripped) = token.strip_prefix("no-") {
                if !stripped.is_empty() {
                    let full_name = format!("{prefix}{stripped}");
                    self.vars.insert(full_name, VlcValue::Bool(false));
                }
            } else {
                let full_name = format!("{prefix}{token}");
                self.vars.insert(full_name, VlcValue::Bool(true));
            }
        }
    }

    fn coerce_option_value(&mut self, full_name: &str, raw_val: &str) -> VlcValue {
        if let Some(spec) = self.option_types.get(full_name) {
            match spec.kind {
                V4l2OptionKind::Integer(_) => {
                    if let Ok(v) = parse_c_signed_i64(raw_val) {
                        if let Some((min, max)) = spec.int_range {
                            return VlcValue::Int(v.clamp(min, max));
                        }
                        return VlcValue::Int(v);
                    }
                    self.msg_warn(format!(
                        "invalid integer value '{raw_val}' for option '{full_name}'"
                    ));
                }
                V4l2OptionKind::Bool(_) => {
                    if let Some(b) = parse_bool_str(raw_val) {
                        return VlcValue::Bool(b);
                    }
                    self.msg_warn(format!(
                        "invalid boolean value '{raw_val}' for option '{full_name}'"
                    ));
                }
                V4l2OptionKind::LoadFile(_) | V4l2OptionKind::String(_) => {
                    return VlcValue::String(raw_val.to_string());
                }
            }
        }
        VlcValue::String(raw_val.to_string())
    }
}

fn parse_bool_str(s: &str) -> Option<bool> {
    if s.eq_ignore_ascii_case("true")
        || s.eq_ignore_ascii_case("yes")
        || s.eq_ignore_ascii_case("on")
        || s == "1"
    {
        Some(true)
    } else if s.eq_ignore_ascii_case("false")
        || s.eq_ignore_ascii_case("no")
        || s.eq_ignore_ascii_case("off")
        || s == "0"
    {
        Some(false)
    } else {
        None
    }
}

fn parse_c_signed_i64(s: &str) -> Result<i64, ()> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Err(());
    }
    let (neg, rest) = if let Some(r) = trimmed.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix('+') {
        (false, r)
    } else {
        (false, trimmed)
    };
    let val = parse_c_u64_radix0(rest)? as i64;
    Ok(if neg { val.wrapping_neg() } else { val })
}

/// Parses an unsigned 64-bit integer using C `strtoull(..., 0)` rules:
/// optional leading ASCII whitespace, optional `+`, `0x`/`0X` for base 16,
/// leading `0` for base 8, otherwise base 10; fails if empty or trailing chars exist.
fn parse_c_u64_radix0(s: &str) -> Result<u64, ()> {
    let trimmed = s.trim_start();
    let rest = trimmed.strip_prefix('+').unwrap_or(trimmed);
    if rest.is_empty() {
        return Err(());
    }
    if let Some(hex) = rest.strip_prefix("0x").or_else(|| rest.strip_prefix("0X")) {
        if hex.is_empty() {
            return Err(());
        }
        u64::from_str_radix(hex, 16).map_err(|_| ())
    } else if rest.starts_with('0') && rest.len() > 1 {
        u64::from_str_radix(&rest[1..], 8).map_err(|_| ())
    } else {
        rest.parse::<u64>().map_err(|_| ())
    }
}

/// Parses a V4L2 MRL into VLC object variables (`ParseMRL` in `v4l2.c`).
///
/// Format: `[<device_node>][:<option1>[=<val1>]:<option2>...]`.
/// If a device path precedes the first `':'` (or the whole MRL when no `':'`
/// is present and `mrl` is non-empty), creates/sets `v4l2-dev`.
pub fn parse_mrl(obj: &mut V4l2Object, mrl: &str) {
    let dev = if let Some((before_colon, after_colon)) = mrl.split_once(':') {
        obj.var_location_parse(after_colon, CFG_PREFIX);
        if !before_colon.is_empty() {
            Some(before_colon)
        } else {
            None
        }
    } else if !mrl.is_empty() {
        Some(mrl)
    } else {
        None
    };

    if let Some(device) = dev {
        let var_name = format!("{CFG_PREFIX}dev");
        obj.var_create_string(&var_name);
        obj.var_set_string(&var_name, device);
    }
}

/// Safe pure-Rust representation of `struct v4l2_capability`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct V4l2Capability {
    pub driver: String,
    pub card: String,
    pub bus_info: String,
    pub version: u32,
    pub capabilities: u32,
    pub device_caps: u32,
}

impl V4l2Capability {
    /// Formats kernel driver version `(major, minor, patch)` from `cap.version`.
    pub const fn version_tuple(&self) -> (u8, u8, u8) {
        (
            ((self.version >> 16) & 0xFF) as u8,
            ((self.version >> 8) & 0xFF) as u8,
            (self.version & 0xFF) as u8,
        )
    }
}

/// Handle to an opened V4L2 device returned by [`open_device`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct V4l2DeviceHandle {
    pub fd: i32,
    pub using_libv4l2: bool,
    pub capability: V4l2Capability,
    pub effective_caps: u32,
}

impl fmt::Display for V4l2DeviceHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (maj, min, pat) = self.capability.version_tuple();
        write!(
            f,
            "fd={} card={} driver={} ({maj}.{min}.{pat}) caps=0x{:08X}",
            self.fd, self.capability.card, self.capability.driver, self.effective_caps
        )
    }
}

/// Abstraction over kernel/user-space V4L2 device operations so `open_device`
/// operates in 100% safe pure Rust without `unsafe` FFI or OS assumptions.
pub trait V4l2DeviceBackend {
    /// Opens raw device node (`vlc_open(path, O_RDWR)`).
    fn open_raw(&mut self, path: &str) -> VlcResult<i32>;

    /// Wraps raw fd with user-space libv4l2 (`v4l2_fd_open(rawfd, 0)`).
    /// Returning an error triggers fallback to `rawfd` with a warning, matching `v4l2.c`.
    fn v4l2_fd_open(&mut self, raw_fd: i32, flags: i32) -> VlcResult<i32>;

    /// Queries device capabilities (`v4l2_ioctl(fd, VIDIOC_QUERYCAP, &cap)`).
    fn query_cap(&mut self, fd: i32) -> VlcResult<V4l2Capability>;

    /// Closes a V4L2 descriptor (`v4l2_close(fd)`).
    fn close(&mut self, fd: i32) -> VlcResult<()>;
}

/// Opens a V4L2 device node and queries its capabilities (`OpenDevice` in `v4l2.c`).
///
/// Mirrors the exact fallback and logging sequence of upstream `OpenDevice`:
/// 1. Opens `path` read-write via `backend.open_raw`.
/// 2. Attempts `backend.v4l2_fd_open(rawfd, 0)`, falling back to `rawfd` on failure.
/// 3. Queries `VIDIOC_QUERYCAP`; closes `fd` and returns `Err` on failure.
/// 4. Extracts `cap.device_caps` if `V4L2_CAP_DEVICE_CAPS` is set, otherwise `cap.capabilities`.
pub fn open_device<B: V4l2DeviceBackend>(
    obj: &mut V4l2Object,
    backend: &mut B,
    path: &str,
) -> VlcResult<V4l2DeviceHandle> {
    obj.msg_dbg(format!("opening device '{path}'"));

    let raw_fd = match backend.open_raw(path) {
        Ok(fd) => fd,
        Err(err) => {
            obj.msg_err(format!("cannot open device '{path}': {err}"));
            return Err(err);
        }
    };

    let (fd, using_libv4l2) = match backend.v4l2_fd_open(raw_fd, 0) {
        Ok(v4l_fd) => (v4l_fd, true),
        Err(err) => {
            obj.msg_warn(format!("cannot initialize user-space library: {err}"));
            (raw_fd, false)
        }
    };

    let cap = match backend.query_cap(fd) {
        Ok(cap) => cap,
        Err(err) => {
            obj.msg_err(format!("cannot get device capabilities: {err}"));
            let _ = backend.close(fd);
            return Err(err);
        }
    };

    let (v_maj, v_min, v_pat) = cap.version_tuple();
    obj.msg_dbg(format!(
        "device {} using driver {} (version {v_maj}.{v_min}.{v_pat}) on {}",
        cap.card, cap.driver, cap.bus_info
    ));

    let effective_caps = if (cap.capabilities & V4L2_CAP_DEVICE_CAPS) != 0 {
        obj.msg_dbg(format!(
            " with capabilities 0x{:08X} (overall 0x{:08X})",
            cap.device_caps, cap.capabilities
        ));
        cap.device_caps
    } else {
        obj.msg_dbg(format!(
            " with unknown capabilities  (overall 0x{:08X})",
            cap.capabilities
        ));
        cap.capabilities
    };

    Ok(V4l2DeviceHandle {
        fd,
        using_libv4l2,
        capability: cap,
        effective_caps,
    })
}

/// Resolves a V4L2 video standard string or numeric literal into a `V4l2StdId`
/// (`var_InheritStandard` in `v4l2.c`).
pub fn var_inherit_standard(obj: &mut V4l2Object, varname: &str) -> V4l2StdId {
    let Some(name) = obj.var_inherit_string(varname).map(str::to_owned) else {
        return V4L2_STD_UNKNOWN;
    };

    const {
        assert!(STANDARDS_VLC.len() == STANDARDS_V4L2.len());
        assert!(STANDARDS_VLC.len() == STANDARDS_USER.len());
    }

    for (idx, &std_name) in STANDARDS_VLC.iter().enumerate() {
        if name.eq_ignore_ascii_case(std_name) {
            return STANDARDS_V4L2[idx];
        }
    }

    // Backward compatibility with old versions using V4L2 magic numbers (`strtoull(name, &end, 0)`).
    if let Ok(std_id) = parse_c_u64_radix0(&name) {
        std_id
    } else {
        obj.msg_err(format!("unknown video standard \"{name}\""));
        V4L2_STD_UNKNOWN
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockV4l2Backend {
        fail_open: bool,
        fail_libv4l2: bool,
        fail_querycap: bool,
        cap: V4l2Capability,
        closed_fds: Vec<i32>,
    }

    impl Default for MockV4l2Backend {
        fn default() -> Self {
            Self {
                fail_open: false,
                fail_libv4l2: false,
                fail_querycap: false,
                cap: V4l2Capability {
                    driver: "uvcvideo".to_string(),
                    card: "USB Camera".to_string(),
                    bus_info: "usb-0000:00:14.0-1".to_string(),
                    version: (6 << 16) | (8 << 8) | 12,
                    capabilities: V4L2_CAP_DEVICE_CAPS | 0x0420_0001,
                    device_caps: 0x0420_0001,
                },
                closed_fds: Vec::new(),
            }
        }
    }

    impl V4l2DeviceBackend for MockV4l2Backend {
        fn open_raw(&mut self, _path: &str) -> VlcResult<i32> {
            if self.fail_open {
                Err(VlcError::Io("ENOENT".to_string()))
            } else {
                Ok(3)
            }
        }

        fn v4l2_fd_open(&mut self, raw_fd: i32, _flags: i32) -> VlcResult<i32> {
            if self.fail_libv4l2 {
                Err(VlcError::Unsupported("libv4l2 unavailable".to_string()))
            } else {
                Ok(raw_fd + 10)
            }
        }

        fn query_cap(&mut self, _fd: i32) -> VlcResult<V4l2Capability> {
            if self.fail_querycap {
                Err(VlcError::Io("ENOTTY".to_string()))
            } else {
                Ok(self.cap.clone())
            }
        }

        fn close(&mut self, fd: i32) -> VlcResult<()> {
            self.closed_fds.push(fd);
            Ok(())
        }
    }

    #[test]
    fn test_parse_mrl_device_and_options() {
        let mut obj = V4l2Object::with_defaults(false);
        parse_mrl(&mut obj, "/dev/video2:standard=PAL_BG:width=1280:height=720:hflip");

        assert_eq!(obj.var_inherit_string("v4l2-dev"), Some("/dev/video2"));
        assert_eq!(obj.var_inherit_string("v4l2-standard"), Some("PAL_BG"));
        assert_eq!(obj.var_inherit_integer("v4l2-width"), Some(1280));
        assert_eq!(obj.var_inherit_integer("v4l2-height"), Some(720));
        assert_eq!(obj.var_inherit_bool("v4l2-hflip"), Some(true));

        let mut obj_opts_only = V4l2Object::with_defaults(false);
        parse_mrl(&mut obj_opts_only, ":no-hflip:width=99999");
        assert_eq!(
            obj_opts_only.var_inherit_string("v4l2-dev"),
            Some("/dev/video0")
        );
        assert_eq!(obj_opts_only.var_inherit_bool("v4l2-hflip"), Some(false));
        assert_eq!(
            obj_opts_only.var_inherit_integer("v4l2-width"),
            Some(VOUT_MAX_WIDTH)
        );
    }

    #[test]
    fn test_inherit_standard_tables_and_numeric_fallback() {
        let mut obj = V4l2Object::new();
        assert_eq!(var_inherit_standard(&mut obj, "v4l2-standard"), V4L2_STD_UNKNOWN);

        obj.var_set_string("v4l2-standard", "pal_nc");
        assert_eq!(var_inherit_standard(&mut obj, "v4l2-standard"), V4L2_STD_PAL_NC);

        obj.var_set_string("v4l2-standard", "NTSC_M_JP");
        assert_eq!(var_inherit_standard(&mut obj, "v4l2-standard"), V4L2_STD_NTSC_M_JP);

        obj.var_set_string("v4l2-standard", "0x000000ff");
        assert_eq!(var_inherit_standard(&mut obj, "v4l2-standard"), 0xFF);

        obj.var_set_string("v4l2-standard", "invalid_std");
        assert_eq!(var_inherit_standard(&mut obj, "v4l2-standard"), V4L2_STD_UNKNOWN);
        assert_eq!(obj.logs().last().map(|l| l.level), Some(LogLevel::Error));
    }

    #[test]
    fn test_open_device_device_caps_and_libv4l2_fallback() {
        let mut obj = V4l2Object::new();
        let mut backend = MockV4l2Backend::default();

        let dev = open_device(&mut obj, &mut backend, "/dev/video0").expect("should open");
        assert_eq!(dev.fd, 13);
        assert!(dev.using_libv4l2);
        assert_eq!(dev.effective_caps, 0x0420_0001);
        assert_eq!(dev.capability.version_tuple(), (6, 8, 12));

        // Fallback to raw fd and overall capabilities when V4L2_CAP_DEVICE_CAPS is absent.
        backend.fail_libv4l2 = true;
        backend.cap.capabilities = 0x0400_0001;
        let dev_raw = open_device(&mut obj, &mut backend, "/dev/video1").expect("fallback open");
        assert_eq!(dev_raw.fd, 3);
        assert!(!dev_raw.using_libv4l2);
        assert_eq!(dev_raw.effective_caps, 0x0400_0001);

        // Querycap failure must close the opened fd.
        backend.fail_querycap = true;
        assert!(open_device(&mut obj, &mut backend, "/dev/video1").is_err());
        assert_eq!(backend.closed_fds, vec![3]);
    }

    #[test]
    fn test_module_descriptor_tables_consistency() {
        let desc = v4l2_module_descriptor(true);
        assert_eq!(desc.shortname, "V4L");
        assert_eq!(desc.shortcuts, &["v4l", "v4l2"]);
        assert_eq!(desc.submodules.len(), 2);
        assert!(desc.options.iter().any(|o| o.name == "v4l2-vbidev"));
        assert_eq!(POWER_FREQ_VLC.len(), POWER_FREQ_USER.len());
        assert_eq!(COLORFX_VLC.len(), COLORFX_USER.len());
        assert_eq!(TRISTATE_VLC.len(), TRISTATE_USER.len());
        assert_eq!(
            TUNER_AUDIO_MODES_LIST.len(),
            TUNER_AUDIO_MODES_LIST_TEXT.len()
        );
    }
}
