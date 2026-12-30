//! Pure-Rust port of `videolan/vlc` `modules/demux/mp4/essetup.c` (~1456 LOC).
//!
//! Elementary stream setup from MP4 `stsd` sample descriptions and extension
//! boxes (`esds`, `avcC`, `hvcC`, `av1C`, `vpcC`, `vvcC`, `apvC`, `clap`,
//! `pasp`, `fiel`, `colr`, `SmDm`/`mdcv`, `CoLL`/`clli`, `dvcC`/`dvvC`/`dvwC`,
//! `sv3d`/`st3d`, `chan`, `srat`, `enda`, `pcmC`, `dac3`, `dec3`, `dOps`,
//! `dfLa`, `SA3D`, `WMA2`/`wfex`/`strf`, `sdp `/`tims` RTP reception hint
//! tracks, AVC-Intra Annex-B synthesis, QuickTime palettes, and Xiph header
//! packing).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/demux/mp4/essetup.c`
//! - License: GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later, preserving upstream VLC copyright
//!   and licensing provenance (Copyright (C) 2001-2004, 2010, 2014-2024 VLC
//!   authors and VideoLAN).

use crate::prelude::*;

// ---------------------------------------------------------------------------
// FourCC / Atom / Codec constants
// ---------------------------------------------------------------------------

pub const fn fourcc(a: u8, b: u8, c: u8, d: u8) -> VlcFourcc {
    VlcFourcc::from_bytes([a, b, c, d])
}

pub const ATOM_UUID: VlcFourcc = fourcc(b'u', b'u', b'i', b'd');
pub const ATOM_MP4V: VlcFourcc = fourcc(b'm', b'p', b'4', b'v');
pub const ATOM_MP4A: VlcFourcc = fourcc(b'm', b'p', b'4', b'a');
pub const ATOM_AV01: VlcFourcc = fourcc(b'a', b'v', b'0', b'1');
pub const ATOM_APV1: VlcFourcc = fourcc(b'a', b'p', b'v', b'1');
pub const ATOM_VP08: VlcFourcc = fourcc(b'v', b'p', b'0', b'8');
pub const ATOM_VP09: VlcFourcc = fourcc(b'v', b'p', b'0', b'9');
pub const ATOM_VP10: VlcFourcc = fourcc(b'v', b'p', b'1', b'0');
pub const ATOM_WMV3: VlcFourcc = fourcc(b'W', b'M', b'V', b'3');
pub const ATOM_H264: VlcFourcc = fourcc(b'H', b'2', b'6', b'4');
pub const ATOM_AGSM: VlcFourcc = fourcc(b'a', b'g', b's', b'm');
pub const ATOM_XIVS: VlcFourcc = fourcc(b'X', b'i', b'V', b's');
pub const ATOM_XIFL: VlcFourcc = fourcc(b'X', b'i', b'F', b'L');
pub const ATOM_FLAC: VlcFourcc = fourcc(b'f', b'L', b'a', b'C');
pub const ATOM_OPUS: VlcFourcc = fourcc(b'O', b'p', b'u', b's');
pub const ATOM_EAC3: VlcFourcc = fourcc(b'e', b'c', b'-', b'3');
pub const ATOM_AC3_UPPER: VlcFourcc = fourcc(b'A', b'C', b'-', b'3');
pub const ATOM_AC3_LOWER: VlcFourcc = fourcc(b'a', b'c', b'-', b'3');
pub const ATOM_DTSC: VlcFourcc = fourcc(b'd', b't', b's', b'c');
pub const ATOM_DTSE: VlcFourcc = fourcc(b'd', b't', b's', b'e');
pub const ATOM_DTSH: VlcFourcc = fourcc(b'd', b't', b's', b'h');
pub const ATOM_DTSL: VlcFourcc = fourcc(b'd', b't', b's', b'l');
pub const ATOM_IPCM: VlcFourcc = fourcc(b'i', b'p', b'c', b'm');
pub const ATOM_FPCM: VlcFourcc = fourcc(b'f', b'p', b'c', b'm');
pub const ATOM_IN24: VlcFourcc = fourcc(b'i', b'n', b'2', b'4');
pub const ATOM_IN32: VlcFourcc = fourcc(b'i', b'n', b'3', b'2');
pub const ATOM_FL32: VlcFourcc = fourcc(b'f', b'l', b'3', b'2');
pub const ATOM_FL64: VlcFourcc = fourcc(b'f', b'l', b'6', b'4');
pub const ATOM_WMA2: VlcFourcc = fourcc(b'W', b'M', b'A', b'2');
pub const ATOM_WMA: VlcFourcc = fourcc(b'w', b'm', b'a', b' ');
pub const ATOM_WVTT: VlcFourcc = fourcc(b'w', b'v', b't', b't');
pub const ATOM_C608: VlcFourcc = fourcc(b'c', b'6', b'0', b'8');
pub const ATOM_C708: VlcFourcc = fourcc(b'c', b'7', b'0', b'8');

pub const VLC_CODEC_NONE: VlcFourcc = VlcFourcc(0);
pub const VLC_CODEC_UNKNOWN: VlcFourcc = fourcc(b'u', b'n', b'd', b'f');

// Video codecs
pub const VLC_CODEC_MPGV: VlcFourcc = fourcc(b'm', b'p', b'g', b'v');
pub const VLC_CODEC_MP4V: VlcFourcc = fourcc(b'm', b'p', b'4', b'v');
pub const VLC_CODEC_SVQ1: VlcFourcc = fourcc(b'S', b'V', b'Q', b'1');
pub const VLC_CODEC_SVQ3: VlcFourcc = fourcc(b'S', b'V', b'Q', b'3');
pub const VLC_CODEC_H264: VlcFourcc = fourcc(b'h', b'2', b'6', b'4');
pub const VLC_CODEC_H263: VlcFourcc = fourcc(b'h', b'2', b'6', b'3');
pub const VLC_CODEC_VVC: VlcFourcc = fourcc(b'h', b'2', b'6', b'6');
pub const VLC_CODEC_MJPG: VlcFourcc = fourcc(b'M', b'J', b'P', b'G');
pub const VLC_CODEC_VC1: VlcFourcc = fourcc(b'V', b'C', b'-', b'1');
pub const VLC_CODEC_DIRAC: VlcFourcc = fourcc(b'd', b'r', b'a', b'c');
pub const VLC_CODEC_FFV1: VlcFourcc = fourcc(b'F', b'F', b'V', b'1');
pub const VLC_CODEC_VP8: VlcFourcc = fourcc(b'V', b'P', b'8', b'0');
pub const VLC_CODEC_VP9: VlcFourcc = fourcc(b'V', b'P', b'9', b'0');
pub const VLC_CODEC_VP10: VlcFourcc = fourcc(b'V', b'P', b':', b'0');
pub const VLC_CODEC_AV1: VlcFourcc = fourcc(b'a', b'v', b'0', b'1');
pub const VLC_CODEC_JPEG2000: VlcFourcc = fourcc(b'J', b'P', b'2', b'K');
pub const VLC_CODEC_HEVC: VlcFourcc = fourcc(b'h', b'e', b'v', b'c');
pub const VLC_CODEC_PNG: VlcFourcc = fourcc(b'p', b'n', b'g', b' ');
pub const VLC_CODEC_JPEG: VlcFourcc = fourcc(b'j', b'p', b'e', b'g');
pub const VLC_CODEC_YV12: VlcFourcc = fourcc(b'Y', b'V', b'1', b'2');
pub const VLC_CODEC_YUV2: VlcFourcc = fourcc(b'y', b'u', b'v', b'2');
pub const VLC_CODEC_RGB24: VlcFourcc = fourcc(b'R', b'V', b'2', b'4');
pub const VLC_CODEC_BGR24: VlcFourcc = fourcc(b'B', b'G', b'R', b'3');
pub const VLC_CODEC_RGB555BE: VlcFourcc = fourcc(b'R', b'B', b'1', b'5');
pub const VLC_CODEC_ARGB: VlcFourcc = fourcc(b'A', b'R', b'G', b'B');
pub const VLC_CODEC_GREY: VlcFourcc = fourcc(b'G', b'R', b'E', b'Y');

// Audio codecs
pub const VLC_CODEC_MPGA: VlcFourcc = fourcc(b'm', b'p', b'g', b'a');
pub const VLC_CODEC_MP4A: VlcFourcc = fourcc(b'm', b'p', b'4', b'a');
pub const VLC_CODEC_ALS: VlcFourcc = fourcc(b'a', b'l', b's', b' ');
pub const VLC_CODEC_A52: VlcFourcc = fourcc(b'a', b'5', b'2', b' ');
pub const VLC_CODEC_EAC3: VlcFourcc = fourcc(b'e', b'a', b'c', b'3');
pub const VLC_CODEC_DTS: VlcFourcc = fourcc(b'd', b't', b's', b' ');
pub const VLC_CODEC_WMA1: VlcFourcc = fourcc(b'W', b'M', b'A', b'1');
pub const VLC_CODEC_WMA2: VlcFourcc = fourcc(b'W', b'M', b'A', b'2');
pub const VLC_CODEC_WMAP: VlcFourcc = fourcc(b'W', b'M', b'A', b'P');
pub const VLC_CODEC_WMAL: VlcFourcc = fourcc(b'W', b'M', b'A', b'L');
pub const VLC_CODEC_WMAS: VlcFourcc = fourcc(b'W', b'M', b'A', b'S');
pub const VLC_CODEC_FLAC: VlcFourcc = fourcc(b'f', b'l', b'a', b'c');
pub const VLC_CODEC_TRUEHD: VlcFourcc = fourcc(b'm', b'l', b'p', b'a');
pub const VLC_CODEC_SPEEX: VlcFourcc = fourcc(b's', b'p', b'x', b' ');
pub const VLC_CODEC_OPUS: VlcFourcc = fourcc(b'O', b'p', b'u', b's');
pub const VLC_CODEC_VORBIS: VlcFourcc = fourcc(b'v', b'o', b'r', b'b');
pub const VLC_CODEC_ADPCM_MS: VlcFourcc = fourcc(b'm', b's', 0x00, 0x02);
pub const VLC_CODEC_ADPCM_IMA_WAV: VlcFourcc = fourcc(b'm', b's', 0x00, 0x11);
pub const VLC_CODEC_ADPCM_YAMAHA: VlcFourcc = fourcc(b'm', b's', 0x00, 0x20);
pub const VLC_CODEC_ADPCM_DK3: VlcFourcc = fourcc(b'm', b's', 0x00, 0x62);
pub const VLC_CODEC_ADPCM_DK4: VlcFourcc = fourcc(b'm', b's', 0x00, 0x61);
pub const VLC_CODEC_ADPCM_CREATIVE: VlcFourcc = fourcc(b'm', b's', 0x00, 0xC0);
pub const VLC_CODEC_ADPCM_G726: VlcFourcc = fourcc(b'g', b'7', b'2', b'6');
pub const VLC_CODEC_G723_1: VlcFourcc = fourcc(b'g', b'7', b'2', 0x31);
pub const VLC_CODEC_AMR_NB: VlcFourcc = fourcc(b's', b'a', b'm', b'r');
pub const VLC_CODEC_AMR_WB: VlcFourcc = fourcc(b's', b'a', b'w', b'b');
pub const VLC_CODEC_ALAC: VlcFourcc = fourcc(b'a', b'l', b'a', b'c');
pub const VLC_CODEC_QDM2: VlcFourcc = fourcc(b'Q', b'D', b'M', b'2');
pub const VLC_CODEC_QDMC: VlcFourcc = fourcc(b'Q', b'D', b'M', b'C');
pub const VLC_CODEC_SIPR: VlcFourcc = fourcc(b's', b'i', b'p', b'r');
pub const VLC_CODEC_GSM: VlcFourcc = fourcc(b'g', b's', b'm', b' ');
pub const VLC_CODEC_GSM_MS: VlcFourcc = fourcc(b'a', b'g', b's', b'm');
pub const VLC_CODEC_ATRAC3: VlcFourcc = fourcc(b'a', b't', b'r', b'c');
pub const VLC_CODEC_IMC: VlcFourcc = fourcc(0x01, 0x04, 0x00, 0x00);
pub const VLC_CODEC_TRUESPEECH: VlcFourcc = fourcc(0x22, 0x00, 0x00, 0x00);
pub const VLC_CODEC_QCELP: VlcFourcc = fourcc(b'Q', b'c', b'l', b'p');
pub const VLC_CODEC_DVD_LPCM: VlcFourcc = fourcc(b'l', b'p', b'c', b'm');
pub const VLC_CODEC_ULEAD_DV_AUDIO_NTSC: VlcFourcc = fourcc(b'm', b's', 0x02, 0x15);
pub const VLC_CODEC_ULEAD_DV_AUDIO_PAL: VlcFourcc = fourcc(b'm', b's', 0x02, 0x16);
pub const VLC_CODEC_INDEO_AUDIO: VlcFourcc = fourcc(b'm', b's', 0x04, 0x02);
pub const VLC_CODEC_METASOUND: VlcFourcc = fourcc(b'm', b's', 0x00, 0x75);
pub const VLC_CODEC_ON2AVC: VlcFourcc = fourcc(b'm', b's', 0x05, 0x00);
pub const VLC_CODEC_S8: VlcFourcc = fourcc(b's', b'8', b' ', b' ');
pub const VLC_CODEC_U8: VlcFourcc = fourcc(b'u', b'8', b' ', b' ');
pub const VLC_CODEC_S16L: VlcFourcc = fourcc(b's', b'1', b'6', b'l');
pub const VLC_CODEC_S16B: VlcFourcc = fourcc(b's', b'1', b'6', b'b');
pub const VLC_CODEC_U16L: VlcFourcc = fourcc(b'u', b'1', b'6', b'l');
pub const VLC_CODEC_U16B: VlcFourcc = fourcc(b'u', b'1', b'6', b'b');
pub const VLC_CODEC_S24L: VlcFourcc = fourcc(b's', b'2', b'4', b'l');
pub const VLC_CODEC_S24B: VlcFourcc = fourcc(b's', b'2', b'4', b'b');
pub const VLC_CODEC_U24L: VlcFourcc = fourcc(b'u', b'2', b'4', b'l');
pub const VLC_CODEC_U24B: VlcFourcc = fourcc(b'u', b'2', b'4', b'b');
pub const VLC_CODEC_S24L32: VlcFourcc = fourcc(b's', b'2', b'4', b'4');
pub const VLC_CODEC_S24B32: VlcFourcc = fourcc(b'S', b'2', b'4', b'4');
pub const VLC_CODEC_S32L: VlcFourcc = fourcc(b's', b'3', b'2', b'l');
pub const VLC_CODEC_S32B: VlcFourcc = fourcc(b's', b'3', b'2', b'b');
pub const VLC_CODEC_U32L: VlcFourcc = fourcc(b'u', b'3', b'2', b'l');
pub const VLC_CODEC_U32B: VlcFourcc = fourcc(b'u', b'3', b'2', b'b');
pub const VLC_CODEC_F32L: VlcFourcc = fourcc(b'f', b'3', b'2', b'l');
pub const VLC_CODEC_F32B: VlcFourcc = fourcc(b'f', b'3', b'2', b'b');
pub const VLC_CODEC_F64L: VlcFourcc = fourcc(b'f', b'6', b'4', b'l');
pub const VLC_CODEC_F64B: VlcFourcc = fourcc(b'f', b'6', b'4', b'b');
pub const VLC_CODEC_ALAW: VlcFourcc = fourcc(b'a', b'l', b'a', b'w');
pub const VLC_CODEC_MULAW: VlcFourcc = fourcc(b'm', b'l', b'a', b'w');
pub const VLC_CODEC_MP3: VlcFourcc = fourcc(b'm', b'p', b'3', b' ');

// Subtitle codecs
pub const VLC_CODEC_SPU: VlcFourcc = fourcc(b's', b'p', b'u', b' ');
pub const VLC_CODEC_QTXT: VlcFourcc = fourcc(b'q', b't', b'x', b't');
pub const VLC_CODEC_TX3G: VlcFourcc = fourcc(b't', b'x', b'3', b'g');
pub const VLC_CODEC_CEA608: VlcFourcc = fourcc(b'c', b'6', b'0', b'8');
pub const VLC_CODEC_CEA708: VlcFourcc = fourcc(b'c', b'7', b'0', b'8');
pub const VLC_CODEC_TTML: VlcFourcc = fourcc(b's', b't', b'p', b'p');
pub const VLC_CODEC_WEBVTT: VlcFourcc = fourcc(b'w', b'v', b't', b't');

pub const PROFILE_DTS: i32 = 0;
pub const PROFILE_DTS_HD: i32 = 1;
pub const PROFILE_DTS_EXPRESS: i32 = 2;

pub const ES_PRIORITY_SELECTABLE_MIN: i32 = 0;
pub const AOUT_CHAN_MAX: usize = 15;
pub const VIDEO_PALETTE_COLORS_MAX: usize = 256;
pub const VIDEO_PALETTE_CLUT_COUNT: usize = 16;

pub const XML360_BOX_UUID: [u8; 16] = [
    0xff, 0xcc, 0x82, 0x63, 0xf8, 0x55, 0x4a, 0x93, 0x88, 0x14, 0x58, 0x7a, 0x02, 0x52, 0x1f, 0xdd,
];

pub const PS3DDS_BOX_UUID: [u8; 16] = [
    0x33, 0x44, 0x44, 0x53, 0x21, 0xd2, 0x4f, 0xce, 0xbb, 0x88, 0x69, 0x5c, 0xfa, 0xc9, 0xc7, 0x40,
];

// ---------------------------------------------------------------------------
// Video / Audio / Subtitle format types (mirroring `include/vlc_es.h`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoPalette {
    pub entries: usize,
    pub palette: [[u8; 4]; VIDEO_PALETTE_COLORS_MAX],
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            entries: 0,
            palette: [[0; 4]; VIDEO_PALETTE_COLORS_MAX],
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

impl VideoOrientation {
    pub const NORMAL: Self = Self::TopLeft;
    pub const H_FLIPPED: Self = Self::TopRight;
    pub const V_FLIPPED: Self = Self::BottomLeft;
    pub const ROTATED_180: Self = Self::BottomRight;
    pub const TRANSPOSED: Self = Self::LeftTop;
    pub const ROTATED_270: Self = Self::LeftBottom;
    pub const ROTATED_90: Self = Self::RightTop;
    pub const ANTI_TRANSPOSED: Self = Self::RightBottom;

    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoTransform {
    #[default]
    Identity = 0,
    HFlip = 1,
    VFlip = 2,
    R180 = 3,
    Transpose = 4,
    R270 = 5,
    R90 = 6,
    AntiTranspose = 7,
}

impl VideoTransform {
    pub const fn from_orientation(o: VideoOrientation) -> Self {
        match o {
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

    const fn basic_ops(self) -> (u32, bool) {
        match self {
            Self::R90 => (90, false),
            Self::Transpose => (90, true),
            Self::R180 => (180, false),
            Self::VFlip => (180, true),
            Self::R270 => (270, false),
            Self::AntiTranspose => (270, true),
            Self::HFlip => (0, true),
            Self::Identity => (0, false),
        }
    }
}

pub fn video_format_transform_by(fmt: &mut VideoFormat, transform: VideoTransform) {
    let (angle1, hflip1) = transform.basic_ops();
    let (angle2, hflip2) = VideoTransform::from_orientation(fmt.orientation).basic_ops();
    let angle = (angle2 + 360 - angle1) % 360;
    let hflip = hflip2 ^ hflip1;

    let dst_orient = if hflip {
        match angle {
            0 => VideoOrientation::H_FLIPPED,
            90 => VideoOrientation::ANTI_TRANSPOSED,
            180 => VideoOrientation::V_FLIPPED,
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

    if fmt.orientation.is_swap() != dst_orient.is_swap() {
        std::mem::swap(&mut fmt.width, &mut fmt.height);
        std::mem::swap(&mut fmt.visible_width, &mut fmt.visible_height);
        std::mem::swap(&mut fmt.x_offset, &mut fmt.y_offset);
        std::mem::swap(&mut fmt.sar_num, &mut fmt.sar_den);
    }

    fmt.orientation = dst_orient;
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoMultiviewMode {
    #[default]
    Multiview2d,
    StereoSbs,
    StereoTb,
    StereoRow,
    StereoCol,
    StereoFrame,
    StereoCheckerboard,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular = 0,
    Equirectangular = 1,
    CubemapLayoutStandard = 0x100,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

impl VideoColorPrimaries {
    pub const SMTPE_170: Self = Self::Bt601_525;
    pub const SMTPE_240: Self = Self::Bt601_525;
    pub const EBU_3213: Self = Self::Bt601_625;
    pub const BT470_BG: Self = Self::Bt601_625;
    pub const BT470_M: Self = Self::Fcc1953;
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

impl VideoTransferFunc {
    pub const BT2020: Self = Self::Bt709;
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

impl VideoColorSpace {
    pub const SRGB: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt601;
    pub const SMPTE_240: Self = Self::Bt601;
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 80.0,
        }
    }
}

pub fn vlc_viewpoint_from_euler(vp: &mut VlcViewpoint, yaw: f32, pitch: f32, roll: f32) {
    vp.yaw = yaw;
    vp.pitch = pitch;
    vp.roll = roll;
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MasteringDisplayColorVolume {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub max_luminance: u32,
    pub min_luminance: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ContentLightLevel {
    pub max_cll: u16,
    pub max_fall: u16,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DoviMetadata {
    pub version_major: u8,
    pub version_minor: u8,
    pub profile: u8,
    pub level: u8,
    pub rpu_present: u8,
    pub el_present: u8,
    pub bl_present: u8,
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
    pub palette: Option<VideoPalette>,
    pub orientation: VideoOrientation,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub multiview_mode: VideoMultiviewMode,
    pub projection_mode: VideoProjectionMode,
    pub pose: VlcViewpoint,
    pub mastering: MasteringDisplayColorVolume,
    pub lighting: ContentLightLevel,
    pub dovi: DoviMetadata,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u16,
    pub chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bits_per_sample: u32,
    pub blockalign: u32,
    pub channels: u8,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SpuSubsInfo {
    pub original_frame_width: u32,
    pub original_frame_height: u32,
    pub palette: [u32; VIDEO_PALETTE_CLUT_COUNT],
    pub has_palette: bool,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CcSubsInfo {
    pub channel: u8,
    pub reorder_depth: i32,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SubsFormat {
    pub encoding: Option<String>,
    pub spu: SpuSubsInfo,
    pub cc: CcSubsInfo,
    pub forced: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub video: VideoFormat,
    pub audio: AudioFormat,
    pub subs: SubsFormat,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub packetized: bool,
    pub extra: Vec<u8>,
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            original_fourcc: VLC_CODEC_NONE,
            id: -1,
            group: -1,
            priority: ES_PRIORITY_SELECTABLE_MIN,
            language: None,
            description: None,
            video: VideoFormat::default(),
            audio: AudioFormat::default(),
            subs: SubsFormat::default(),
            bitrate: 0,
            profile: -1,
            level: -1,
            packetized: true,
            extra: Vec::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// ISO/IEC 23001-8 color tables (`modules/packetizer/iso_color_tables.h`)
// ---------------------------------------------------------------------------

pub fn iso_23001_8_cp_to_vlc_primaries(v: u16) -> VideoColorPrimaries {
    match v {
        1 => VideoColorPrimaries::Bt709,
        4 => VideoColorPrimaries::BT470_M,
        5 => VideoColorPrimaries::BT470_BG,
        6 => VideoColorPrimaries::SMTPE_170,
        7 => VideoColorPrimaries::SMTPE_240,
        9 => VideoColorPrimaries::Bt2020,
        12 => VideoColorPrimaries::DciP3,
        22 => VideoColorPrimaries::EBU_3213,
        _ => VideoColorPrimaries::Undef,
    }
}

pub fn iso_23001_8_tc_to_vlc_xfer(v: u16) -> VideoTransferFunc {
    match v {
        1 | 6 => VideoTransferFunc::Bt709,
        4 => VideoTransferFunc::Bt470M,
        5 => VideoTransferFunc::Bt470Bg,
        7 => VideoTransferFunc::Smpte240,
        8 => VideoTransferFunc::Linear,
        13 => VideoTransferFunc::Srgb,
        14 | 15 => VideoTransferFunc::BT2020,
        16 => VideoTransferFunc::SmpteSt2084,
        18 => VideoTransferFunc::Hlg,
        _ => VideoTransferFunc::Undef,
    }
}

pub fn iso_23001_8_mc_to_vlc_coeffs(v: u16) -> VideoColorSpace {
    match v {
        1 => VideoColorSpace::Bt709,
        5 | 6 => VideoColorSpace::Bt601,
        9 | 10 => VideoColorSpace::Bt2020,
        _ => VideoColorSpace::Undef,
    }
}

// ---------------------------------------------------------------------------
// MPEG-4 Systems ObjectType lookup (`modules/packetizer/mpeg4systems.h`)
// ---------------------------------------------------------------------------

pub fn mpeg4_get_codec_by_object_type(
    oti: u8,
    dsi: &[u8],
    codec: &mut VlcFourcc,
    profile: &mut i32,
) -> bool {
    match oti {
        0x20 => *codec = VLC_CODEC_MP4V,
        0x21 => *codec = VLC_CODEC_H264,
        0x23 => *codec = VLC_CODEC_HEVC,
        0x33 => *codec = VLC_CODEC_VVC,
        0x40 | 0x41 => {
            *codec = VLC_CODEC_MP4A;
            if dsi.len() >= 2 && dsi[0] == 0xF8 && (dsi[1] & 0xE0) == 0x80 {
                *codec = VLC_CODEC_ALS;
            }
        }
        0x60..=0x65 | 0x6A => *codec = VLC_CODEC_MPGV,
        0x66..=0x68 => *codec = VLC_CODEC_MP4A,
        0x69 | 0x6B => *codec = VLC_CODEC_MPGA,
        0x6C => *codec = VLC_CODEC_JPEG,
        0x6D => *codec = VLC_CODEC_PNG,
        0x6E => *codec = fourcc(b'M', b'J', b'2', b'C'),
        0xA3 => *codec = VLC_CODEC_VC1,
        0xA4 => *codec = VLC_CODEC_DIRAC,
        0xA5 => *codec = VLC_CODEC_A52,
        0xA6 => *codec = VLC_CODEC_EAC3,
        0xA9 => *codec = VLC_CODEC_DTS,
        0xAA | 0xAB => {
            *profile = PROFILE_DTS_HD;
            *codec = VLC_CODEC_DTS;
        }
        0xAC => {
            *profile = PROFILE_DTS_EXPRESS;
            *codec = VLC_CODEC_DTS;
        }
        0xAD => *codec = VLC_CODEC_OPUS,
        0xB1 => *codec = VLC_CODEC_VP9,
        0xDD => *codec = VLC_CODEC_VORBIS,
        0xE1 => *codec = VLC_CODEC_QCELP,
        _ => return false,
    }
    true
}

// ---------------------------------------------------------------------------
// AVC-Intra Annex-B extradata synthesis (`modules/demux/mp4/avci.h`)
// ---------------------------------------------------------------------------

const AVCI_HIGH_422_1080P_SPS: &[u8] = &[
    0x7a, 0x10, 0x29, 0xb6, 0xd4, 0x20, 0x22, 0x33, 0x19, 0xc6, 0x63, 0x23, 0x21, 0x01, 0x11, 0x98,
    0xce, 0x33, 0x19, 0x18, 0x21, 0x02, 0x56, 0xb9, 0x3d, 0x7d, 0x7e, 0x4f, 0xe3, 0x3f, 0x11, 0xf1,
    0x9e, 0x08, 0xb8, 0x8c, 0x54, 0x43, 0xc0, 0x78, 0x02, 0x27, 0xe2, 0x70, 0x1e, 0x30, 0x10, 0x10,
    0x14, 0x00, 0x00, 0x03, 0x00, 0x04, 0x00, 0x00, 0x03, 0x00, 0xca, 0x10,
];

const AVCI_HIGH_422_1080I_SPS: &[u8] = &[
    0x7a, 0x10, 0x29, 0xb6, 0xd4, 0x20, 0x22, 0x33, 0x19, 0xc6, 0x63, 0x23, 0x21, 0x01, 0x11, 0x98,
    0xce, 0x33, 0x19, 0x18, 0x21, 0x03, 0x3a, 0x46, 0x65, 0x6a, 0x65, 0x24, 0xad, 0xe9, 0x12, 0x32,
    0x14, 0x1a, 0x26, 0x34, 0xad, 0xa4, 0x41, 0x82, 0x23, 0x01, 0x50, 0x2b, 0x1a, 0x24, 0x69, 0x48,
    0x30, 0x40, 0x2e, 0x11, 0x12, 0x08, 0xc6, 0x8c, 0x04, 0x41, 0x28, 0x4c, 0x34, 0xf0, 0x1e, 0x01,
    0x13, 0xf2, 0xe0, 0x3c, 0x60, 0x20, 0x20, 0x28, 0x00, 0x00, 0x03, 0x00, 0x08, 0x00, 0x00, 0x03,
    0x01, 0x94, 0x20,
];

const AVCI_HIGH_422_720P_SPS: &[u8] = &[
    0x7a, 0x10, 0x29, 0xb6, 0xd4, 0x20, 0x2a, 0x33, 0x1d, 0xc7, 0x62, 0xa1, 0x08, 0x40, 0x54, 0x66,
    0x3b, 0x8e, 0xc5, 0x42, 0x02, 0x10, 0x25, 0x64, 0x2c, 0x89, 0xe8, 0x85, 0xe4, 0x21, 0x4b, 0x90,
    0x83, 0x06, 0x95, 0xd1, 0x06, 0x46, 0x97, 0x20, 0xc8, 0xd7, 0x43, 0x08, 0x11, 0xc2, 0x1e, 0x4c,
    0x91, 0x0f, 0x01, 0x40, 0x16, 0xec, 0x07, 0x8c, 0x04, 0x04, 0x05, 0x00, 0x00, 0x03, 0x00, 0x01,
    0x00, 0x00, 0x03, 0x00, 0x64, 0x84,
];

const AVCI_HIGH_10_1080P_SPS: &[u8] = &[
    0x6e, 0x10, 0x28, 0xa6, 0xd4, 0x20, 0x32, 0x33, 0x0c, 0x71, 0x18, 0x88, 0x62, 0x10, 0x19, 0x19,
    0x86, 0x38, 0x8c, 0x44, 0x30, 0x21, 0x02, 0x56, 0x4e, 0x6f, 0x37, 0xcd, 0xf9, 0xbf, 0x81, 0x6b,
    0xf3, 0x7c, 0xde, 0x6e, 0x6c, 0xd3, 0x3c, 0x05, 0xa0, 0x22, 0x7e, 0x5f, 0xfc, 0x00, 0x0c, 0x00,
    0x13, 0x8c, 0x04, 0x04, 0x05, 0x00, 0x00, 0x03, 0x00, 0x01, 0x00, 0x00, 0x03, 0x00, 0x32, 0x84,
];

const AVCI_HIGH_10_1080I_SPS: &[u8] = &[
    0x6e, 0x10, 0x28, 0xa6, 0xd4, 0x20, 0x32, 0x33, 0x0c, 0x71, 0x18, 0x88, 0x62, 0x10, 0x19, 0x19,
    0x86, 0x38, 0x8c, 0x44, 0x30, 0x21, 0x02, 0x56, 0x4e, 0x6e, 0x61, 0x87, 0x3e, 0x73, 0x4d, 0x98,
    0x0c, 0x03, 0x06, 0x9c, 0x0b, 0x73, 0xe6, 0xc0, 0xb5, 0x18, 0x63, 0x0d, 0x39, 0xe0, 0x5b, 0x02,
    0xd4, 0xc6, 0x19, 0x1a, 0x79, 0x8c, 0x32, 0x34, 0x24, 0xf0, 0x16, 0x81, 0x13, 0xf7, 0xff, 0x80,
    0x02, 0x00, 0x01, 0xf1, 0x80, 0x80, 0x80, 0xa0, 0x00, 0x00, 0x03, 0x00, 0x20, 0x00, 0x00, 0x06,
    0x50, 0x80,
];

const AVCI_HIGH_10_720P_SPS: &[u8] = &[
    0x6e, 0x10, 0x20, 0xa6, 0xd4, 0x20, 0x32, 0x33, 0x0c, 0x71, 0x18, 0x88, 0x62, 0x10, 0x19, 0x19,
    0x86, 0x38, 0x8c, 0x44, 0x30, 0x21, 0x02, 0x56, 0x4e, 0x6f, 0x37, 0xcd, 0xf9, 0xbf, 0x81, 0x6b,
    0xf3, 0x7c, 0xde, 0x6e, 0x6c, 0xd3, 0x3c, 0x0f, 0x01, 0x6e, 0xff, 0xc0, 0x00, 0xc0, 0x01, 0x38,
    0xc0, 0x40, 0x40, 0x50, 0x00, 0x00, 0x03, 0x00, 0x10, 0x00, 0x00, 0x06, 0x48, 0x40,
];

const AVCI_HIGH_422_1080X_PPS: &[u8] = &[0xce, 0x33, 0x48, 0xd0];
const AVCI_HIGH_422_720P_PPS: &[u8] = &[0xce, 0x31, 0x12, 0x11];
const AVCI_HIGH_10_PPS: &[u8] = &[0xee, 0x31, 0x12, 0x11];

pub fn avci_lookup(res: u16, interlaced: bool) -> Option<(&'static [u8], &'static [u8])> {
    match (res, interlaced) {
        (1920, true) => Some((AVCI_HIGH_422_1080I_SPS, AVCI_HIGH_422_1080X_PPS)),
        (1920, false) => Some((AVCI_HIGH_422_1080P_SPS, AVCI_HIGH_422_1080X_PPS)),
        (1280, false) => Some((AVCI_HIGH_422_720P_SPS, AVCI_HIGH_422_720P_PPS)),
        (1440, true) => Some((AVCI_HIGH_10_1080I_SPS, AVCI_HIGH_10_PPS)),
        (1440, false) => Some((AVCI_HIGH_10_1080P_SPS, AVCI_HIGH_10_PPS)),
        (960, false) => Some((AVCI_HIGH_10_720P_SPS, AVCI_HIGH_10_PPS)),
        _ => None,
    }
}

pub fn avci_create_annex_b(res: u16, interlaced: bool) -> Option<Vec<u8>> {
    let (sps, pps) = avci_lookup(res, interlaced)?;
    let mut out = Vec::with_capacity(10 + sps.len() + pps.len());
    out.extend_from_slice(&[0, 0, 0, 1, 0x67]);
    out.extend_from_slice(sps);
    out.extend_from_slice(&[0, 0, 0, 1, 0x68]);
    out.extend_from_slice(pps);
    Some(out)
}

// ---------------------------------------------------------------------------
// QuickTime default palettes (`modules/demux/mp4/qt_palette.h`)
// ---------------------------------------------------------------------------

const QT_DEFAULT_PALETTE_2: &[u8] = &[0xFF, 0xFF, 0xFF, 0x00, 0x00, 0x00];

const QT_DEFAULT_PALETTE_4: &[u8] = &[
    0xFF, 0xFF, 0xFF, 0xAC, 0xAC, 0xAC, 0x55, 0x55, 0x55, 0x00, 0x00, 0x00,
];

const QT_DEFAULT_PALETTE_16: &[u8] = &[
    0xFF, 0xFF, 0xFF, 0xFC, 0xF3, 0x05, 0xFF, 0x64, 0x02, 0xDD, 0x08, 0x06,
    0xF2, 0x08, 0x84, 0x46, 0x00, 0xA5, 0x00, 0x00, 0xD4, 0x02, 0xAB, 0xEA,
    0x1F, 0xB7, 0x14, 0x00, 0x64, 0x11, 0x56, 0x2C, 0x05, 0x90, 0x71, 0x3A,
    0xC0, 0xC0, 0xC0, 0x80, 0x80, 0x80, 0x40, 0x40, 0x40, 0x00, 0x00, 0x00,
];

const QT_DEFAULT_PALETTE_256: &[u8] = &[
    0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xCC, 0xFF, 0xFF, 0x99, 0xFF, 0xFF, 0x66,
    0xFF, 0xFF, 0x33, 0xFF, 0xFF, 0x00, 0xFF, 0xCC, 0xFF, 0xFF, 0xCC, 0xCC,
    0xFF, 0xCC, 0x99, 0xFF, 0xCC, 0x66, 0xFF, 0xCC, 0x33, 0xFF, 0xCC, 0x00,
    0xFF, 0x99, 0xFF, 0xFF, 0x99, 0xCC, 0xFF, 0x99, 0x99, 0xFF, 0x99, 0x66,
    0xFF, 0x99, 0x33, 0xFF, 0x99, 0x00, 0xFF, 0x66, 0xFF, 0xFF, 0x66, 0xCC,
    0xFF, 0x66, 0x99, 0xFF, 0x66, 0x66, 0xFF, 0x66, 0x33, 0xFF, 0x66, 0x00,
    0xFF, 0x33, 0xFF, 0xFF, 0x33, 0xCC, 0xFF, 0x33, 0x99, 0xFF, 0x33, 0x66,
    0xFF, 0x33, 0x33, 0xFF, 0x33, 0x00, 0xFF, 0x00, 0xFF, 0xFF, 0x00, 0xCC,
    0xFF, 0x00, 0x99, 0xFF, 0x00, 0x66, 0xFF, 0x00, 0x33, 0xFF, 0x00, 0x00,
    0xCC, 0xFF, 0xFF, 0xCC, 0xFF, 0xCC, 0xCC, 0xFF, 0x99, 0xCC, 0xFF, 0x66,
    0xCC, 0xFF, 0x33, 0xCC, 0xFF, 0x00, 0xCC, 0xCC, 0xFF, 0xCC, 0xCC, 0xCC,
    0xCC, 0xCC, 0x99, 0xCC, 0xCC, 0x66, 0xCC, 0xCC, 0x33, 0xCC, 0xCC, 0x00,
    0xCC, 0x99, 0xFF, 0xCC, 0x99, 0xCC, 0xCC, 0x99, 0x99, 0xCC, 0x99, 0x66,
    0xCC, 0x99, 0x33, 0xCC, 0x99, 0x00, 0xCC, 0x66, 0xFF, 0xCC, 0x66, 0xCC,
    0xCC, 0x66, 0x99, 0xCC, 0x66, 0x66, 0xCC, 0x66, 0x33, 0xCC, 0x66, 0x00,
    0xCC, 0x33, 0xFF, 0xCC, 0x33, 0xCC, 0xCC, 0x33, 0x99, 0xCC, 0x33, 0x66,
    0xCC, 0x33, 0x33, 0xCC, 0x33, 0x00, 0xCC, 0x00, 0xFF, 0xCC, 0x00, 0xCC,
    0xCC, 0x00, 0x99, 0xCC, 0x00, 0x66, 0xCC, 0x00, 0x33, 0xCC, 0x00, 0x00,
    0x99, 0xFF, 0xFF, 0x99, 0xFF, 0xCC, 0x99, 0xFF, 0x99, 0x99, 0xFF, 0x66,
    0x99, 0xFF, 0x33, 0x99, 0xFF, 0x00, 0x99, 0xCC, 0xFF, 0x99, 0xCC, 0xCC,
    0x99, 0xCC, 0x99, 0x99, 0xCC, 0x66, 0x99, 0xCC, 0x33, 0x99, 0xCC, 0x00,
    0x99, 0x99, 0xFF, 0x99, 0x99, 0xCC, 0x99, 0x99, 0x99, 0x99, 0x99, 0x66,
    0x99, 0x99, 0x33, 0x99, 0x99, 0x00, 0x99, 0x66, 0xFF, 0x99, 0x66, 0xCC,
    0x99, 0x66, 0x99, 0x99, 0x66, 0x66, 0x99, 0x66, 0x33, 0x99, 0x66, 0x00,
    0x99, 0x33, 0xFF, 0x99, 0x33, 0xCC, 0x99, 0x33, 0x99, 0x99, 0x33, 0x66,
    0x99, 0x33, 0x33, 0x99, 0x33, 0x00, 0x99, 0x00, 0xFF, 0x99, 0x00, 0xCC,
    0x99, 0x00, 0x99, 0x99, 0x00, 0x66, 0x99, 0x00, 0x33, 0x99, 0x00, 0x00,
    0x66, 0xFF, 0xFF, 0x66, 0xFF, 0xCC, 0x66, 0xFF, 0x99, 0x66, 0xFF, 0x66,
    0x66, 0xFF, 0x33, 0x66, 0xFF, 0x00, 0x66, 0xCC, 0xFF, 0x66, 0xCC, 0xCC,
    0x66, 0xCC, 0x99, 0x66, 0xCC, 0x66, 0x66, 0xCC, 0x33, 0x66, 0xCC, 0x00,
    0x66, 0x99, 0xFF, 0x66, 0x99, 0xCC, 0x66, 0x99, 0x99, 0x66, 0x99, 0x66,
    0x66, 0x99, 0x33, 0x66, 0x99, 0x00, 0x66, 0x66, 0xFF, 0x66, 0x66, 0xCC,
    0x66, 0x66, 0x99, 0x66, 0x66, 0x66, 0x66, 0x66, 0x33, 0x66, 0x66, 0x00,
    0x66, 0x33, 0xFF, 0x66, 0x33, 0xCC, 0x66, 0x33, 0x99, 0x66, 0x33, 0x66,
    0x66, 0x33, 0x33, 0x66, 0x33, 0x00, 0x66, 0x00, 0xFF, 0x66, 0x00, 0xCC,
    0x66, 0x00, 0x99, 0x66, 0x00, 0x66, 0x66, 0x00, 0x33, 0x66, 0x00, 0x00,
    0x33, 0xFF, 0xFF, 0x33, 0xFF, 0xCC, 0x33, 0xFF, 0x99, 0x33, 0xFF, 0x66,
    0x33, 0xFF, 0x33, 0x33, 0xFF, 0x00, 0x33, 0xCC, 0xFF, 0x33, 0xCC, 0xCC,
    0x33, 0xCC, 0x99, 0x33, 0xCC, 0x66, 0x33, 0xCC, 0x33, 0x33, 0xCC, 0x00,
    0x33, 0x99, 0xFF, 0x33, 0x99, 0xCC, 0x33, 0x99, 0x99, 0x33, 0x99, 0x66,
    0x33, 0x99, 0x33, 0x33, 0x99, 0x00, 0x33, 0x66, 0xFF, 0x33, 0x66, 0xCC,
    0x33, 0x66, 0x99, 0x33, 0x66, 0x66, 0x33, 0x66, 0x33, 0x33, 0x66, 0x00,
    0x33, 0x33, 0xFF, 0x33, 0x33, 0xCC, 0x33, 0x33, 0x99, 0x33, 0x33, 0x66,
    0x33, 0x33, 0x33, 0x33, 0x33, 0x00, 0x33, 0x00, 0xFF, 0x33, 0x00, 0xCC,
    0x33, 0x00, 0x99, 0x33, 0x00, 0x66, 0x33, 0x00, 0x33, 0x33, 0x00, 0x00,
    0x00, 0xFF, 0xFF, 0x00, 0xFF, 0xCC, 0x00, 0xFF, 0x99, 0x00, 0xFF, 0x66,
    0x00, 0xFF, 0x33, 0x00, 0xFF, 0x00, 0x00, 0xCC, 0xFF, 0x00, 0xCC, 0xCC,
    0x00, 0xCC, 0x99, 0x00, 0xCC, 0x66, 0x00, 0xCC, 0x33, 0x00, 0xCC, 0x00,
    0x00, 0x99, 0xFF, 0x00, 0x99, 0xCC, 0x00, 0x99, 0x99, 0x00, 0x99, 0x66,
    0x00, 0x99, 0x33, 0x00, 0x99, 0x00, 0x00, 0x66, 0xFF, 0x00, 0x66, 0xCC,
    0x00, 0x66, 0x99, 0x00, 0x66, 0x66, 0x00, 0x66, 0x33, 0x00, 0x66, 0x00,
    0x00, 0x33, 0xFF, 0x00, 0x33, 0xCC, 0x00, 0x33, 0x99, 0x00, 0x33, 0x66,
    0x00, 0x33, 0x33, 0x00, 0x33, 0x00, 0x00, 0x00, 0xFF, 0x00, 0x00, 0xCC,
    0x00, 0x00, 0x99, 0x00, 0x00, 0x66, 0x00, 0x00, 0x33, 0xEE, 0x00, 0x00,
    0xDD, 0x00, 0x00, 0xBB, 0x00, 0x00, 0xAA, 0x00, 0x00, 0x88, 0x00, 0x00,
    0x77, 0x00, 0x00, 0x55, 0x00, 0x00, 0x44, 0x00, 0x00, 0x22, 0x00, 0x00,
    0x11, 0x00, 0x00, 0x00, 0xEE, 0x00, 0x00, 0xDD, 0x00, 0x00, 0xBB, 0x00,
    0x00, 0xAA, 0x00, 0x00, 0x88, 0x00, 0x00, 0x77, 0x00, 0x00, 0x55, 0x00,
    0x00, 0x44, 0x00, 0x00, 0x22, 0x00, 0x00, 0x11, 0x00, 0x00, 0x00, 0xEE,
    0x00, 0x00, 0xDD, 0x00, 0x00, 0xBB, 0x00, 0x00, 0xAA, 0x00, 0x00, 0x88,
    0x00, 0x00, 0x77, 0x00, 0x00, 0x55, 0x00, 0x00, 0x44, 0x00, 0x00, 0x22,
    0x00, 0x00, 0x11, 0xEE, 0xEE, 0xEE, 0xDD, 0xDD, 0xDD, 0xBB, 0xBB, 0xBB,
    0xAA, 0xAA, 0xAA, 0x88, 0x88, 0x88, 0x77, 0x77, 0x77, 0x55, 0x55, 0x55,
    0x44, 0x44, 0x44, 0x22, 0x22, 0x22, 0x11, 0x11, 0x11, 0x00, 0x00, 0x00,
];

fn qt_get_default_palette(depth: u16) -> Option<&'static [u8]> {
    match depth {
        1 => Some(QT_DEFAULT_PALETTE_2),
        2 => Some(QT_DEFAULT_PALETTE_4),
        4 => Some(QT_DEFAULT_PALETTE_16),
        8 => Some(QT_DEFAULT_PALETTE_256),
        _ => None,
    }
}

pub fn qt_palette_depth_has_default(depth: u16) -> bool {
    qt_get_default_palette(depth).is_some()
}

pub fn qt_make_palette(depth: u16) -> Option<VideoPalette> {
    let srcpal = qt_get_default_palette(depth)?;
    let colors = 1usize << depth;
    let mut pal = VideoPalette::default();
    for i in 0..colors {
        let base = i * 3;
        pal.palette[i][0] = srcpal[base];
        pal.palette[i][1] = srcpal[base + 1];
        pal.palette[i][2] = srcpal[base + 2];
        pal.palette[i][3] = 0xff;
    }
    pal.entries = colors;
    Some(pal)
}

// ---------------------------------------------------------------------------
// Xiph header packing (`modules/demux/xiph.h`)
// ---------------------------------------------------------------------------

const XIPH_MAX_HEADER_COUNT: usize = 256;

pub fn xiph_pack_headers(packets: &[&[u8]]) -> VlcResult<Vec<u8>> {
    let packet_count = packets.len();
    if packet_count == 0 || packet_count > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic("invalid xiph header packet count".into()));
    }

    let mut payload_size: usize = 0;
    let mut header_size: usize = 1;
    for (i, pkt) in packets.iter().enumerate() {
        payload_size = payload_size.saturating_add(pkt.len());
        if i < packet_count - 1 {
            header_size = header_size.saturating_add(1 + pkt.len() / 255);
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
// WaveFormatEx tag mapping (`include/vlc_codecs.h`)
// ---------------------------------------------------------------------------

pub fn wf_tag_to_fourcc(tag: u16) -> VlcFourcc {
    match tag {
        0x0001 => fourcc(b'a', b'r', b'a', b'w'),
        0x0002 => VLC_CODEC_ADPCM_MS,
        0x0003 => fourcc(b'a', b'f', b'l', b't'),
        0x0006 => VLC_CODEC_ALAW,
        0x0007 => VLC_CODEC_MULAW,
        0x0008 | 0x2001 => VLC_CODEC_DTS,
        0x000A => VLC_CODEC_WMAS,
        0x0011 => VLC_CODEC_ADPCM_IMA_WAV,
        0x0020 => VLC_CODEC_ADPCM_YAMAHA,
        0x0022 => VLC_CODEC_TRUESPEECH,
        0x0031 | 0x0032 => VLC_CODEC_GSM_MS,
        0x0038 | 0x0057 | 0x7361 | 0x7A21 | 0x7A22 => VLC_CODEC_AMR_NB,
        0x0042 | 0x0111 | 0xA100 => VLC_CODEC_G723_1,
        0x0045 | 0x0064 => VLC_CODEC_ADPCM_G726,
        0x0050 => VLC_CODEC_MPGA,
        0x0055 => VLC_CODEC_MP3,
        0x0058 | 0x7362 => VLC_CODEC_AMR_WB,
        0x0061 => VLC_CODEC_ADPCM_DK4,
        0x0062 => VLC_CODEC_ADPCM_DK3,
        0x0075 => VLC_CODEC_METASOUND,
        0x00FF | 0x0AAC | 0x1600 | 0x1601 | 0x1602 | 0x1610 | 0x4143 | 0x706D | 0xA106 => {
            VLC_CODEC_MP4A
        }
        0x0130 => VLC_CODEC_SIPR,
        0x0160 => VLC_CODEC_WMA1,
        0x0161 => VLC_CODEC_WMA2,
        0x0162 => VLC_CODEC_WMAP,
        0x0163 => VLC_CODEC_WMAL,
        0x0200 => VLC_CODEC_ADPCM_CREATIVE,
        0x0215 => VLC_CODEC_ULEAD_DV_AUDIO_NTSC,
        0x0216 => VLC_CODEC_ULEAD_DV_AUDIO_PAL,
        0x0270 | 0x0272 => VLC_CODEC_ATRAC3,
        0x0401 => VLC_CODEC_IMC,
        0x0402 => VLC_CODEC_INDEO_AUDIO,
        0x0500 | 0x0501 => VLC_CODEC_ON2AVC,
        0x2000 => VLC_CODEC_A52,
        0x566F => VLC_CODEC_VORBIS,
        0x674F => fourcc(b'v', b'o', b'r', b'1'),
        0x6750 => fourcc(b'v', b'o', b'r', b'2'),
        0x6751 => fourcc(b'v', b'o', b'r', b'3'),
        0x676F => fourcc(b'v', b'o', b'1', b'+'),
        0x6770 => fourcc(b'v', b'o', b'2', b'+'),
        0x6771 => fourcc(b'v', b'o', b'3', b'+'),
        0x6C61 => VLC_CODEC_ALAC,
        0x704F => VLC_CODEC_OPUS,
        0xA109 => VLC_CODEC_SPEEX,
        0xF1AC => VLC_CODEC_FLAC,
        _ => VLC_CODEC_UNKNOWN,
    }
}

// ---------------------------------------------------------------------------
// Audio channel masks & CoreAudio layouts (`vlc_aout.h` / `coreaudio.h`)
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

pub const AOUT_CHANS_MONO: u16 = AOUT_CHAN_CENTER as u16;
pub const AOUT_CHANS_FRONT: u16 = (AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT) as u16;
pub const AOUT_CHANS_MIDDLE: u16 = (AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT) as u16;
pub const AOUT_CHANS_REAR: u16 = (AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT) as u16;

pub const AOUT_CHANS_1_0_1: u16 = (AOUT_CHAN_CENTER | AOUT_CHAN_LFE) as u16;
pub const AOUT_CHANS_STEREO: u16 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_2_1: u16 = AOUT_CHANS_FRONT | (AOUT_CHAN_LFE as u16);
pub const AOUT_CHANS_3_0: u16 = AOUT_CHANS_FRONT | (AOUT_CHAN_CENTER as u16);
pub const AOUT_CHANS_3_1: u16 = AOUT_CHANS_3_0 | (AOUT_CHAN_LFE as u16);
pub const AOUT_CHANS_4_0: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_4_1: u16 = AOUT_CHANS_4_0 | (AOUT_CHAN_LFE as u16);
pub const AOUT_CHANS_5_0: u16 = AOUT_CHANS_4_0 | (AOUT_CHAN_CENTER as u16);
pub const AOUT_CHANS_5_1: u16 = AOUT_CHANS_5_0 | (AOUT_CHAN_LFE as u16);
pub const AOUT_CHANS_6_0: u16 = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_7_0: u16 = AOUT_CHANS_6_0 | (AOUT_CHAN_CENTER as u16);
pub const AOUT_CHANS_7_1: u16 = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_8_0: u16 = AOUT_CHANS_7_0 | (AOUT_CHAN_REARCENTER as u16);

pub const AOUT_CHANS_4_0_MIDDLE: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_5_0_MIDDLE: u16 = AOUT_CHANS_4_0_MIDDLE | (AOUT_CHAN_CENTER as u16);
pub const AOUT_CHANS_5_1_MIDDLE: u16 = AOUT_CHANS_5_0_MIDDLE | (AOUT_CHAN_LFE as u16);
pub const AOUT_CHANS_6_1_MIDDLE: u16 =
    AOUT_CHANS_5_0_MIDDLE | (AOUT_CHAN_REARCENTER as u16) | (AOUT_CHAN_LFE as u16);
pub const AOUT_CHANS_3_1_BACK: u16 = AOUT_CHANS_2_1 | (AOUT_CHAN_REARCENTER as u16);
pub const AOUT_CHANS_4_0_BACK: u16 = AOUT_CHANS_FRONT | (AOUT_CHAN_CENTER as u16);
pub const AOUT_CHANS_4_1_BACK: u16 = AOUT_CHANS_3_1 | (AOUT_CHAN_REARCENTER as u16);
pub const AOUT_CHANS_6_0_BACK: u16 = AOUT_CHANS_4_0 | (AOUT_CHAN_CENTER as u16);
pub const AOUT_CHANS_6_1_BACK: u16 = AOUT_CHANS_5_1 | (AOUT_CHAN_REARCENTER as u16);

const PI_VLC_CHAN_ORDER_WG4: &[u32] = &[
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
];

const PI_VLC_CHAN_ORDER_COREAUDIO: &[u32] = &[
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
];

const PI_VLC_CHAN_ORDER_C: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_LFE,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
];

const PI_VLC_CHAN_ORDER_B: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARCENTER,
];

const PI_VLC_CHAN_ORDER_AAC: &[u32] = &[
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_LFE,
];

const PI_VLC_CHAN_ORDER_EAC: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_LFE,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_REARRIGHT,
];

const PI_VLC_CHAN_ORDER_DTS: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_LFE,
];

const PI_VLC_CHAN_ORDER_DTS_C: &[u32] = &[
    AOUT_CHAN_CENTER,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_LFE,
];

const PI_VLC_CHAN_ORDER_ATMOS: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
];

pub fn aout_bits_per_sample(format: VlcFourcc) -> u32 {
    let canonical = if format == fourcc(b'u', b'l', b'a', b'w') {
        VLC_CODEC_MULAW
    } else if format == fourcc(b't', b'w', b'o', b's') {
        VLC_CODEC_S16B
    } else if format == fourcc(b's', b'o', b'w', b't') {
        VLC_CODEC_S16L
    } else {
        format
    };

    if canonical == VLC_CODEC_U8
        || canonical == VLC_CODEC_S8
        || canonical == VLC_CODEC_ALAW
        || canonical == VLC_CODEC_MULAW
    {
        8
    } else if canonical == VLC_CODEC_U16L
        || canonical == VLC_CODEC_S16L
        || canonical == VLC_CODEC_U16B
        || canonical == VLC_CODEC_S16B
    {
        16
    } else if canonical == VLC_CODEC_U24L
        || canonical == VLC_CODEC_S24L
        || canonical == VLC_CODEC_U24B
        || canonical == VLC_CODEC_S24B
    {
        24
    } else if canonical == VLC_CODEC_S24L32
        || canonical == VLC_CODEC_S24B32
        || canonical == VLC_CODEC_U32L
        || canonical == VLC_CODEC_U32B
        || canonical == VLC_CODEC_S32L
        || canonical == VLC_CODEC_S32B
        || canonical == VLC_CODEC_F32L
        || canonical == VLC_CODEC_F32B
    {
        32
    } else if canonical == VLC_CODEC_F64L || canonical == VLC_CODEC_F64B {
        64
    } else {
        0
    }
}

pub fn aout_check_channel_reorder(
    chans_in: Option<&[u32]>,
    chans_out: Option<&[u32]>,
    mask_in_out: u32,
    table: &mut [u8; AOUT_CHAN_MAX],
) -> u8 {
    let chans_in = chans_in.unwrap_or(PI_VLC_CHAN_ORDER_WG4);
    let chans_out = chans_out.unwrap_or(PI_VLC_CHAN_ORDER_WG4);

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
            if chan == out_chan {
                found = true;
                break;
            }
            if (mask_in_out & out_chan) != 0 {
                index_out = index_out.saturating_add(1);
            }
        }
        if !found {
            return 0;
        }
        if channels >= AOUT_CHAN_MAX {
            return 0;
        }
        table[channels] = index_out;
        channels += 1;
    }

    for (i, &entry) in table[..channels].iter().enumerate() {
        if entry as usize != i {
            return channels as u8;
        }
    }
    0
}

pub mod coreaudio_layout {
    pub const DESC: u32 = 0;
    pub const BITMAP: u32 = 1 << 16;

    pub const MONO: u32 = (100 << 16) | 1;
    pub const STEREO: u32 = (101 << 16) | 2;
    pub const STEREO_HEADPHONES: u32 = (102 << 16) | 2;
    pub const BINAURAL: u32 = (106 << 16) | 2;
    pub const QUADRAPHONIC: u32 = (108 << 16) | 4;
    pub const PENTAGONAL: u32 = (109 << 16) | 5;

    pub const MPEG_3_0_A: u32 = (113 << 16) | 3;
    pub const MPEG_3_0_B: u32 = (114 << 16) | 3;
    pub const MPEG_4_0_A: u32 = (115 << 16) | 4;
    pub const MPEG_4_0_B: u32 = (116 << 16) | 4;
    pub const MPEG_5_0_A: u32 = (117 << 16) | 5;
    pub const MPEG_5_0_B: u32 = (118 << 16) | 5;
    pub const MPEG_5_0_C: u32 = (119 << 16) | 5;
    pub const MPEG_5_0_D: u32 = (120 << 16) | 5;
    pub const MPEG_5_1_A: u32 = (121 << 16) | 6;
    pub const MPEG_5_1_B: u32 = (122 << 16) | 6;
    pub const MPEG_5_1_C: u32 = (123 << 16) | 6;
    pub const MPEG_5_1_D: u32 = (124 << 16) | 6;
    pub const MPEG_6_1_A: u32 = (125 << 16) | 7;
    pub const MPEG_7_1_A: u32 = (126 << 16) | 8;
    pub const MPEG_7_1_B: u32 = (127 << 16) | 8;
    pub const MPEG_7_1_C: u32 = (128 << 16) | 8;
    pub const EMAGIC_DEFAULT_7_1: u32 = (129 << 16) | 8;

    pub const ITU_2_1: u32 = (131 << 16) | 3;
    pub const ITU_2_2: u32 = (132 << 16) | 4;
    pub const DVD_4: u32 = (133 << 16) | 3;
    pub const DVD_5: u32 = (134 << 16) | 4;
    pub const DVD_6: u32 = (135 << 16) | 5;
    pub const DVD_10: u32 = (136 << 16) | 4;
    pub const DVD_11: u32 = (137 << 16) | 5;
    pub const DVD_18: u32 = (138 << 16) | 5;

    pub const AUDIO_UNIT_6_0: u32 = (139 << 16) | 6;
    pub const AUDIO_UNIT_7_0_FRONT: u32 = (148 << 16) | 7;

    pub const AAC_6_0: u32 = (141 << 16) | 6;
    pub const AAC_6_1: u32 = (142 << 16) | 7;
    pub const AAC_7_0: u32 = (143 << 16) | 7;
    pub const AAC_7_1_B: u32 = (183 << 16) | 8;
    pub const AAC_OCTAGONAL: u32 = (144 << 16) | 8;

    pub const AC3_1_0_1: u32 = (149 << 16) | 2;
    pub const AC3_3_0: u32 = (150 << 16) | 3;
    pub const AC3_3_1: u32 = (151 << 16) | 4;
    pub const AC3_3_0_1: u32 = (152 << 16) | 4;
    pub const AC3_2_1_1: u32 = (153 << 16) | 4;
    pub const AC3_3_1_1: u32 = (154 << 16) | 5;

    pub const EAC_6_0_A: u32 = (155 << 16) | 6;
    pub const EAC_7_0_A: u32 = (156 << 16) | 7;
    pub const EAC3_6_1_A: u32 = (157 << 16) | 7;
    pub const EAC3_7_1_B: u32 = (161 << 16) | 8;

    pub const DTS_3_1: u32 = (168 << 16) | 4;
    pub const DTS_4_1: u32 = (169 << 16) | 5;
    pub const DTS_6_0_A: u32 = (170 << 16) | 6;
    pub const DTS_6_0_C: u32 = (172 << 16) | 6;
    pub const DTS_6_1_A: u32 = (173 << 16) | 7;
    pub const DTS_6_1_C: u32 = (175 << 16) | 7;
    pub const DTS_7_0: u32 = (176 << 16) | 7;
    pub const DTS_7_1: u32 = (177 << 16) | 8;
    pub const DTS_8_0_B: u32 = (179 << 16) | 8;

    pub const WAVE_4_0_B: u32 = (185 << 16) | 4;
    pub const WAVE_5_0_B: u32 = (186 << 16) | 5;
    pub const WAVE_5_1_B: u32 = (187 << 16) | 6;
    pub const WAVE_7_1: u32 = (189 << 16) | 8;

    pub const ATMOS_5_1_2: u32 = (194 << 16) | 8;
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CoreAudioLayout {
    pub channels_layout_tag: u32,
    pub channels_bitmap: u32,
}

const COREAUDIO_BITMAP_MAPPING: &[(u32, u16)] = &[
    (1 << 0, AOUT_CHAN_LEFT as u16),
    (1 << 1, AOUT_CHAN_RIGHT as u16),
    (1 << 2, AOUT_CHAN_CENTER as u16),
    (1 << 3, AOUT_CHAN_LFE as u16),
    (1 << 4, AOUT_CHAN_REARLEFT as u16),
    (1 << 5, AOUT_CHAN_REARRIGHT as u16),
    (1 << 6, AOUT_CHAN_LEFT as u16),
    (1 << 7, AOUT_CHAN_RIGHT as u16),
    (1 << 8, AOUT_CHAN_REARCENTER as u16),
    (1 << 9, AOUT_CHAN_MIDDLELEFT as u16),
    (1 << 10, AOUT_CHAN_MIDDLERIGHT as u16),
];

fn coreaudio_bitmap_to_vlc_bitmap(
    c: &CoreAudioLayout,
) -> VlcResult<(u16, u8, Option<&'static [u32]>)> {
    let mut mapping: u16 = 0;
    for &(bitmap_bit, vlc_bit) in COREAUDIO_BITMAP_MAPPING {
        if (bitmap_bit & c.channels_bitmap) != 0 {
            if (vlc_bit & mapping) != 0 {
                return Err(VlcError::Generic("duplicate CoreAudio bitmap mapping".into()));
            }
            mapping |= vlc_bit;
        }
    }
    Ok((mapping, 0, Some(PI_VLC_CHAN_ORDER_COREAUDIO)))
}

const COREAUDIO_LAYOUT_MAPPING: &[(u32, Option<&'static [u32]>, u16)] = &[
    (coreaudio_layout::MONO, None, AOUT_CHANS_MONO),
    (coreaudio_layout::STEREO, None, AOUT_CHANS_STEREO),
    (coreaudio_layout::STEREO_HEADPHONES, None, AOUT_CHANS_STEREO),
    (coreaudio_layout::BINAURAL, None, AOUT_CHANS_STEREO),
    (coreaudio_layout::QUADRAPHONIC, None, AOUT_CHANS_4_0_MIDDLE),
    (coreaudio_layout::PENTAGONAL, Some(PI_VLC_CHAN_ORDER_B), AOUT_CHANS_5_0),
    (coreaudio_layout::MPEG_3_0_A, Some(PI_VLC_CHAN_ORDER_COREAUDIO), AOUT_CHANS_3_0),
    (coreaudio_layout::MPEG_3_0_B, None, AOUT_CHANS_3_0),
    (coreaudio_layout::MPEG_4_0_A, Some(PI_VLC_CHAN_ORDER_COREAUDIO), AOUT_CHANS_4_0_BACK),
    (coreaudio_layout::MPEG_4_0_B, None, AOUT_CHANS_4_0_BACK),
    (coreaudio_layout::MPEG_5_0_A, Some(PI_VLC_CHAN_ORDER_COREAUDIO), AOUT_CHANS_5_0),
    (coreaudio_layout::MPEG_5_0_B, Some(PI_VLC_CHAN_ORDER_B), AOUT_CHANS_5_0),
    (coreaudio_layout::MPEG_5_0_C, Some(PI_VLC_CHAN_ORDER_C), AOUT_CHANS_5_0),
    (coreaudio_layout::MPEG_5_0_D, None, AOUT_CHANS_5_0),
    (coreaudio_layout::MPEG_5_1_A, Some(PI_VLC_CHAN_ORDER_COREAUDIO), AOUT_CHANS_5_1),
    (coreaudio_layout::MPEG_5_1_B, Some(PI_VLC_CHAN_ORDER_B), AOUT_CHANS_5_1),
    (coreaudio_layout::MPEG_5_1_C, Some(PI_VLC_CHAN_ORDER_C), AOUT_CHANS_5_1),
    (coreaudio_layout::MPEG_5_1_D, None, AOUT_CHANS_5_1),
    (coreaudio_layout::MPEG_6_1_A, Some(PI_VLC_CHAN_ORDER_COREAUDIO), AOUT_CHANS_6_1_BACK),
    (coreaudio_layout::MPEG_7_1_A, Some(PI_VLC_CHAN_ORDER_COREAUDIO), AOUT_CHANS_7_1),
    (coreaudio_layout::MPEG_7_1_B, Some(PI_VLC_CHAN_ORDER_AAC), AOUT_CHANS_7_1),
    (coreaudio_layout::MPEG_7_1_C, Some(PI_VLC_CHAN_ORDER_COREAUDIO), AOUT_CHANS_7_1),
    (coreaudio_layout::EMAGIC_DEFAULT_7_1, Some(PI_VLC_CHAN_ORDER_B), AOUT_CHANS_7_1),
    (coreaudio_layout::ITU_2_1, Some(PI_VLC_CHAN_ORDER_COREAUDIO), AOUT_CHANS_3_0),
    (coreaudio_layout::ITU_2_2, Some(PI_VLC_CHAN_ORDER_COREAUDIO), AOUT_CHANS_4_0),
    (coreaudio_layout::DVD_4, Some(PI_VLC_CHAN_ORDER_COREAUDIO), AOUT_CHANS_2_1),
    (coreaudio_layout::DVD_5, Some(PI_VLC_CHAN_ORDER_COREAUDIO), AOUT_CHANS_3_1_BACK),
    (coreaudio_layout::DVD_6, Some(PI_VLC_CHAN_ORDER_COREAUDIO), AOUT_CHANS_4_1),
    (coreaudio_layout::DVD_10, Some(PI_VLC_CHAN_ORDER_COREAUDIO), AOUT_CHANS_3_1),
    (coreaudio_layout::DVD_11, Some(PI_VLC_CHAN_ORDER_COREAUDIO), AOUT_CHANS_4_1_BACK),
    (coreaudio_layout::DVD_18, Some(PI_VLC_CHAN_ORDER_B), AOUT_CHANS_5_1),
    (coreaudio_layout::AUDIO_UNIT_6_0, Some(PI_VLC_CHAN_ORDER_B), AOUT_CHANS_6_0_BACK),
    (coreaudio_layout::AUDIO_UNIT_7_0_FRONT, Some(PI_VLC_CHAN_ORDER_B), AOUT_CHANS_7_0),
    (coreaudio_layout::AAC_6_0, Some(PI_VLC_CHAN_ORDER_AAC), AOUT_CHANS_6_0_BACK),
    (coreaudio_layout::AAC_6_1, Some(PI_VLC_CHAN_ORDER_AAC), AOUT_CHANS_6_1_BACK),
    (coreaudio_layout::AAC_7_0, Some(PI_VLC_CHAN_ORDER_AAC), AOUT_CHANS_7_0),
    (coreaudio_layout::AAC_7_1_B, Some(PI_VLC_CHAN_ORDER_AAC), AOUT_CHANS_7_1),
    (coreaudio_layout::AAC_OCTAGONAL, Some(PI_VLC_CHAN_ORDER_AAC), AOUT_CHANS_8_0),
    (coreaudio_layout::AC3_1_0_1, Some(PI_VLC_CHAN_ORDER_C), AOUT_CHANS_1_0_1),
    (coreaudio_layout::AC3_3_0, Some(PI_VLC_CHAN_ORDER_C), AOUT_CHANS_3_0),
    (coreaudio_layout::AC3_3_1, Some(PI_VLC_CHAN_ORDER_C), AOUT_CHANS_4_0_BACK),
    (coreaudio_layout::AC3_3_0_1, Some(PI_VLC_CHAN_ORDER_C), AOUT_CHANS_3_1),
    (coreaudio_layout::AC3_2_1_1, Some(PI_VLC_CHAN_ORDER_C), AOUT_CHANS_3_1_BACK),
    (coreaudio_layout::AC3_3_1_1, Some(PI_VLC_CHAN_ORDER_C), AOUT_CHANS_4_1_BACK),
    (coreaudio_layout::EAC_6_0_A, Some(PI_VLC_CHAN_ORDER_C), AOUT_CHANS_6_0_BACK),
    (coreaudio_layout::EAC_7_0_A, Some(PI_VLC_CHAN_ORDER_C), AOUT_CHANS_7_0),
    (coreaudio_layout::EAC3_6_1_A, Some(PI_VLC_CHAN_ORDER_EAC), AOUT_CHANS_6_1_BACK),
    (coreaudio_layout::EAC3_7_1_B, Some(PI_VLC_CHAN_ORDER_EAC), AOUT_CHANS_7_1),
    (coreaudio_layout::DTS_3_1, None, AOUT_CHANS_3_1),
    (coreaudio_layout::DTS_4_1, None, AOUT_CHANS_4_1_BACK),
    (coreaudio_layout::DTS_6_0_A, None, AOUT_CHANS_6_0),
    (coreaudio_layout::DTS_6_0_C, Some(PI_VLC_CHAN_ORDER_DTS_C), AOUT_CHANS_6_0),
    (coreaudio_layout::DTS_6_1_A, None, AOUT_CHANS_6_1_MIDDLE),
    (coreaudio_layout::DTS_6_1_C, Some(PI_VLC_CHAN_ORDER_DTS_C), AOUT_CHANS_6_1_MIDDLE),
    (coreaudio_layout::DTS_7_0, Some(PI_VLC_CHAN_ORDER_DTS), AOUT_CHANS_7_0),
    (coreaudio_layout::DTS_7_1, Some(PI_VLC_CHAN_ORDER_DTS), AOUT_CHANS_7_1),
    (coreaudio_layout::DTS_8_0_B, Some(PI_VLC_CHAN_ORDER_DTS), AOUT_CHANS_8_0),
    (coreaudio_layout::WAVE_4_0_B, Some(PI_VLC_CHAN_ORDER_B), AOUT_CHANS_4_0_MIDDLE),
    (coreaudio_layout::WAVE_5_0_B, Some(PI_VLC_CHAN_ORDER_B), AOUT_CHANS_5_0_MIDDLE),
    (coreaudio_layout::WAVE_5_1_B, Some(PI_VLC_CHAN_ORDER_B), AOUT_CHANS_5_1_MIDDLE),
    (coreaudio_layout::WAVE_7_1, Some(PI_VLC_CHAN_ORDER_COREAUDIO), AOUT_CHANS_7_1),
    (coreaudio_layout::ATMOS_5_1_2, Some(PI_VLC_CHAN_ORDER_ATMOS), AOUT_CHANS_7_1),
];

pub fn coreaudio_layout_to_vlc(
    c: &CoreAudioLayout,
) -> VlcResult<(u16, u8, Option<&'static [u32]>)> {
    if c.channels_layout_tag == coreaudio_layout::BITMAP {
        return coreaudio_bitmap_to_vlc_bitmap(c);
    }
    for &(layout, order, bitmap) in COREAUDIO_LAYOUT_MAPPING {
        if layout == c.channels_layout_tag {
            return Ok((bitmap, (c.channels_layout_tag & 0xFF) as u8, order));
        }
    }
    Ok((0, 0, None))
}

// ---------------------------------------------------------------------------
// MP4 Box data structures & tree lookup (`modules/demux/mp4/libmp4.h`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct Mp4SampleVideData {
    pub width: i16,
    pub height: i16,
    pub depth: u16,
    pub palette: Option<VideoPalette>,
    pub qt_image_description: Vec<u8>,
}

impl Default for Mp4SampleVideData {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            depth: 24,
            palette: None,
            qt_image_description: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mp4SampleSounData {
    pub qt_version: u16,
    pub channel_count: u16,
    pub sample_size: u16,
    pub sample_rate_hi: u16,
    pub sample_rate_lo: u16,
    pub bytes_per_frame: u32,
    pub const_bits_per_channel: u32,
    pub format_flags: u32,
    pub qt_description: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mp4SampleGenericData {
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mp4DecoderConfig {
    pub object_profile_indication: u8,
    pub stream_type: u8,
    pub avg_bitrate: u32,
    pub decoder_specific_info: Vec<u8>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(u8)]
pub enum Xml360StereoMode {
    #[default]
    Monoscopic = 0,
    StereoscopicTopBottom = 1,
    StereoscopicLeftRight = 2,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Mp4Xml360Data {
    pub projection_mode: VideoProjectionMode,
    pub stereo_mode: Xml360StereoMode,
}

pub const ST3D_MONOSCOPIC: u8 = 0;
pub const ST3D_STEREOSCOPIC_TOP_BOTTOM: u8 = 1;
pub const ST3D_STEREOSCOPIC_LEFT_RIGHT: u8 = 2;

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Mp4ColrData {
    pub colr_type: VlcFourcc,
    pub primary_idx: u16,
    pub transfer_function_idx: u16,
    pub matrix_idx: u16,
    pub full_range: u8,
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Mp4SmDmData {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub luminance_max: u32,
    pub luminance_min: u32,
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Mp4CoLLData {
    pub max_cll: u16,
    pub max_fall: u16,
}

#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Mp4DvcCData {
    pub version_major: u8,
    pub version_minor: u8,
    pub profile: u8,
    pub level: u8,
    pub rpu_present: u8,
    pub el_present: u8,
    pub bl_present: u8,
    pub bl_signal_compatibility_id: u8,
    pub md_compression: u8,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mp4VpcCData {
    pub version: u8,
    pub profile: u8,
    pub level: u8,
    pub bit_depth: u8,
    pub chroma_subsampling: u8,
    pub color_primaries: u8,
    pub xfer_function: u8,
    pub matrix_coeffs: u8,
    pub fullrange: u8,
    pub codec_init_data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaveFormatEx {
    pub format_tag: u16,
    pub channels: u16,
    pub samples_per_sec: u32,
    pub avg_bytes_per_sec: u32,
    pub block_align: u16,
    pub bits_per_sample: u16,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct BitmapInfoHeader {
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mp4Wma2Data {
    pub format: WaveFormatEx,
    pub extra: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mp4StrfData {
    pub bmi_header: BitmapInfoHeader,
    pub extra: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mp4AsfData {
    pub stream_number: u32,
    pub packet_size: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mp4Dac3Data {
    pub fscod: u8,
    pub bsid: u8,
    pub bsmod: u8,
    pub acmod: u8,
    pub lfeon: u8,
    pub bitrate_code: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Mp4BoxData {
    None,
    Frma { orig_type: VlcFourcc },
    Btrt { avg_bitrate: u32 },
    Binary(Vec<u8>),
    Sdp(String),
    Tims { timescale: u32 },
    SampleVide(Mp4SampleVideData),
    SampleSoun(Mp4SampleSounData),
    SampleGeneric(Mp4SampleGenericData),
    Xml360(Mp4Xml360Data),
    St3d { stereo_mode: u8 },
    Prhd {
        pose_yaw_degrees: f32,
        pose_pitch_degrees: f32,
        pose_roll_degrees: f32,
    },
    Equi,
    Cbmp,
    Clap {
        width: u32,
        height: u32,
        x_offset: u32,
        y_offset: u32,
    },
    Pasp {
        horizontal_spacing: u32,
        vertical_spacing: u32,
    },
    Fiel { flags: u32 },
    Colr(Mp4ColrData),
    SmDm(Mp4SmDmData),
    CoLL(Mp4CoLLData),
    DvcC(Mp4DvcCData),
    Esds(Option<Mp4DecoderConfig>),
    Dvc1 { vc1: Vec<u8> },
    Av1C {
        profile: u8,
        level: u8,
        av1c: Vec<u8>,
    },
    AvcC {
        profile: u8,
        level: u8,
        avcc: Vec<u8>,
    },
    VpcC(Mp4VpcCData),
    Strf(Mp4StrfData),
    Wma2(Mp4Wma2Data),
    Asf(Mp4AsfData),
    Enda { little_endian: u16 },
    PcmC {
        format_flags: u8,
        sample_size: u8,
    },
    Dec3 { data_rate: u16 },
    Dac3(Mp4Dac3Data),
    Chan(CoreAudioLayout),
    Srat { sample_rate: u32 },
    Sa3d,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mp4Box {
    pub box_type: VlcFourcc,
    pub uuid: [u8; 16],
    pub data: Mp4BoxData,
    pub children: Vec<Mp4Box>,
}

impl Mp4Box {
    pub fn new(box_type: VlcFourcc, data: Mp4BoxData) -> Self {
        Self {
            box_type,
            uuid: [0; 16],
            data,
            children: Vec::new(),
        }
    }

    pub fn with_children(mut self, children: Vec<Mp4Box>) -> Self {
        self.children = children;
        self
    }

    pub fn with_uuid(mut self, uuid: [u8; 16]) -> Self {
        self.uuid = uuid;
        self
    }

    /// Lookup a descendant box by `'/'`-separated 4-character box path
    /// (mirrors `MP4_BoxGet`).
    pub fn box_get(&self, path: &str) -> Option<&Mp4Box> {
        let mut cur = self;
        for part in path.split('/') {
            let b = part.as_bytes();
            if b.len() != 4 {
                return None;
            }
            let target = fourcc(b[0], b[1], b[2], b[3]);
            cur = cur.children.iter().find(|c| c.box_type == target)?;
        }
        Some(cur)
    }

    /// Return all direct child boxes matching `box_type` (mirrors iterating
    /// `MP4_BoxGet(parent, "uuid")` through `p_next`).
    pub fn children_of_type(&self, box_type: VlcFourcc) -> impl Iterator<Item = &Mp4Box> {
        self.children.iter().filter(move |c| c.box_type == box_type)
    }
}

// ---------------------------------------------------------------------------
// Demuxer / Track / Config structures (`modules/demux/mp4/mp4.h`)
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxLogLevel {
    Error,
    Warn,
    Debug,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DemuxLogEntry {
    pub level: DemuxLogLevel,
    pub message: String,
}

#[derive(Debug, Clone, Default)]
pub struct DemuxContext {
    pub logs: Vec<DemuxLogEntry>,
}

impl DemuxContext {
    pub fn err(&mut self, msg: impl Into<String>) {
        self.logs.push(DemuxLogEntry {
            level: DemuxLogLevel::Error,
            message: msg.into(),
        });
    }

    pub fn warn(&mut self, msg: impl Into<String>) {
        self.logs.push(DemuxLogEntry {
            level: DemuxLogLevel::Warn,
            message: msg.into(),
        });
    }

    pub fn dbg(&mut self, msg: impl Into<String>) {
        self.logs.push(DemuxLogEntry {
            level: DemuxLogLevel::Debug,
            message: msg.into(),
        });
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TrackConfig {
    pub timescale_override: u32,
    pub sample_size_override: u32,
    pub asf: Option<Mp4Box>,
    pub chans_reordering: [u8; AOUT_CHAN_MAX],
    pub chans_to_reorder: u8,
    pub ignore_implicit_pts: bool,
    pub block_flags: u32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mp4Track {
    pub track_id: u32,
    pub mac_encoding: bool,
    pub width: i32,
    pub height: i32,
    pub rotation: f32,
    pub flip: i32,
    pub timescale: u32,
    pub track_box: Option<Mp4Box>,
}

// ---------------------------------------------------------------------------
// Internal helpers ported directly from `modules/demux/mp4/essetup.c`
// ---------------------------------------------------------------------------

pub fn copy_extradata(extra: &[u8], fmt: &mut EsFormat) {
    if !extra.is_empty() && fmt.extra.is_empty() {
        fmt.extra = extra.to_vec();
    }
}

pub fn get_sample_type(demux: &mut DemuxContext, sample: &Mp4Box) -> VlcFourcc {
    if let Some(frma) = sample.box_get("sinf/frma") {
        if let Mp4BoxData::Frma { orig_type } = frma.data {
            demux.warn(format!("Original Format Box: {}", orig_type));
            return orig_type;
        }
    }
    sample.box_type
}

fn setup_global_extensions(sample: &Mp4Box, fmt: &mut EsFormat) {
    if fmt.bitrate == 0 {
        if let Some(btrt) = sample.box_get("btrt") {
            if let Mp4BoxData::Btrt { avg_bitrate } = btrt.data {
                fmt.bitrate = avg_bitrate;
            }
        }
    }

    if let Some(glbl) = sample.box_get("glbl") {
        if let Mp4BoxData::Binary(ref blob) = glbl.data {
            copy_extradata(blob, fmt);
        }
    }
}

pub fn setup_esds(
    demux: &mut DemuxContext,
    track: &Mp4Track,
    decconfig: &Mp4DecoderConfig,
    fmt: &mut EsFormat,
) {
    match decconfig.object_profile_indication {
        // NeroDigital: dvd subs
        0xe0 => {
            if fmt.cat == EsCategory::Spu {
                fmt.codec = VLC_CODEC_SPU;
                if track.width > 0 {
                    fmt.subs.spu.original_frame_width = track.width as u32;
                }
                if track.height > 0 {
                    fmt.subs.spu.original_frame_height = track.height as u32;
                }
            }
        }
        // QCelp for 3gp
        0xe1 => {
            if fmt.cat == EsCategory::Audio {
                fmt.codec = VLC_CODEC_QCELP;
            }
        }
        oti => {
            if !mpeg4_get_codec_by_object_type(
                oti,
                &decconfig.decoder_specific_info,
                &mut fmt.codec,
                &mut fmt.profile,
            ) {
                demux.warn(format!(
                    "unknown objectProfileIndication(0x{:x}) (Track[ID 0x{:x}])",
                    decconfig.object_profile_indication, track.track_id
                ));
                return;
            }
        }
    }

    fmt.original_fourcc = VLC_CODEC_NONE; // avoid MP4A as original fourcc
    fmt.bitrate = decconfig.avg_bitrate;

    copy_extradata(&decconfig.decoder_specific_info, fmt);

    if fmt.codec == VLC_CODEC_SPU && fmt.extra.len() >= VIDEO_PALETTE_CLUT_COUNT * 4 {
        for i in 0..VIDEO_PALETTE_CLUT_COUNT {
            let off = i * 4;
            fmt.subs.spu.palette[i] = u32::from_be_bytes([
                fmt.extra[off],
                fmt.extra[off + 1],
                fmt.extra[off + 2],
                fmt.extra[off + 3],
            ]);
        }
        fmt.subs.spu.has_palette = true;
    }
}

/// Tokenizes an SDP string in the exact manner of `strtok_r` in `essetup.c`.
struct SdpTokenizer<'a> {
    rest: &'a [u8],
}

impl<'a> SdpTokenizer<'a> {
    fn new(s: &'a str) -> Self {
        Self { rest: s.as_bytes() }
    }

    fn next(&mut self, delims: &[u8]) -> Option<&'a str> {
        let start = self.rest.iter().position(|b| !delims.contains(b))?;
        let after_start = &self.rest[start..];
        let end = after_start
            .iter()
            .position(|b| delims.contains(b))
            .unwrap_or(after_start.len());
        self.rest = &after_start[end..];
        std::str::from_utf8(&after_start[..end]).ok()
    }
}

fn c_atoi(s: &str) -> i32 {
    let trimmed = s.trim_start();
    let bytes = trimmed.as_bytes();
    if bytes.is_empty() {
        return 0;
    }
    let (neg, digits_start) = if bytes[0] == b'-' {
        (true, 1)
    } else if bytes[0] == b'+' {
        (false, 1)
    } else {
        (false, 0)
    };
    let mut val: i32 = 0;
    for &b in &bytes[digits_start..] {
        if !b.is_ascii_digit() {
            break;
        }
        val = val.saturating_mul(10).saturating_add((b - b'0') as i32);
    }
    if neg { -val } else { val }
}

pub fn setup_rtp_reception_hint_track(
    demux: &mut DemuxContext,
    track: &Mp4Track,
    sample: &Mp4Box,
    fmt: &mut EsFormat,
    params: &mut TrackConfig,
) -> bool {
    let i_sample_type = get_sample_type(demux, sample);
    fmt.original_fourcc = i_sample_type;

    let sdp_text = track
        .track_box
        .as_ref()
        .and_then(|b| b.box_get("udta/hnti/sdp "))
        .and_then(|b| match &b.data {
            Mp4BoxData::Sdp(s) if !s.is_empty() => Some(s.as_str()),
            _ => None,
        });

    let Some(sdp_text) = sdp_text else {
        demux.err("Required 'sdp '-box not found");
        return false;
    };

    let mut tok = SdpTokenizer::new(sdp_text);
    let pch = tok.next(b" =\n");
    if let Some(m) = pch {
        if !m.starts_with('m') {
            demux.err(format!("No Media entry found in SDP:{m}"));
            return false;
        }
    }

    let Some(media_type) = tok.next(b" =\n") else {
        return false;
    };
    demux.dbg(format!("sdp: media type:{media_type}"));
    let Some(port) = tok.next(b" =\n") else {
        return false;
    };
    demux.dbg(format!("sdp: port:{port}"));
    let Some(proto) = tok.next(b" =\n") else {
        return false;
    };
    demux.dbg(format!("sdp: protocol:{proto}"));

    let mut cur = tok.next(b" =\n");
    if cur.is_none() {
        return false;
    }

    let mut codec_set = false;
    while let Some(p) = cur {
        if p.starts_with('a') {
            break;
        }
        let rtp_payload = c_atoi(p);
        demux.dbg(format!("sdp: payload type:{rtp_payload}"));
        if !codec_set && rtp_payload == 3 {
            fmt.codec = VLC_CODEC_GSM;
            codec_set = true;
        }
        cur = tok.next(b" =\n");
        if cur.is_none() && !codec_set {
            return false;
        }
    }

    while let Some(p) = cur {
        if !p.starts_with('a') {
            break;
        }
        let Some(attr_type) = tok.next(b" :=\n") else {
            return false;
        };
        demux.dbg(format!("sdp: attribute type:{attr_type}"));

        if attr_type == "rtpmap" {
            let Some(payload_type) = tok.next(b" :=\n") else {
                return false;
            };
            demux.dbg(format!("sdp: payload type:{payload_type}"));
            let Some(enc_name) = tok.next(b" /:=\n") else {
                return false;
            };
            demux.dbg(format!("sdp: encoding name:{enc_name}"));

            match enc_name {
                "H264" => {
                    fmt.codec = VLC_CODEC_H264;
                    fmt.packetized = false;
                }
                "GSM" => {
                    fmt.codec = VLC_CODEC_GSM;
                }
                "Speex" => {
                    fmt.codec = VLC_CODEC_SPEEX;
                }
                _ if !codec_set => {
                    demux.err(
                        "Support for codec contained in RTP Reception Hint Track RTP stream has not been added",
                    );
                    return false;
                }
                _ => {}
            }

            let Some(clock_str) = tok.next(b" :=\n") else {
                return false;
            };
            let clock_rate = c_atoi(clock_str);
            demux.dbg(format!("sdp clock rate:{clock_rate}"));
            if fmt.cat == EsCategory::Audio && clock_rate >= 0 {
                fmt.audio.rate = clock_rate as u32;
            }
        }
        cur = tok.next(b" =\n");
    }

    if let Some(tims) = sample.box_get("tims") {
        if let Mp4BoxData::Tims { timescale } = tims.data {
            if timescale != 0 {
                params.timescale_override = timescale;
                return true;
            }
        }
    }
    demux.warn("Missing mandatory box tims");
    false
}

// ---------------------------------------------------------------------------
// Public ES Setup Entrypoints (`SetupVideoES`, `SetupAudioES`, `SetupSpuES`)
// ---------------------------------------------------------------------------

pub fn setup_video_es(
    demux: &mut DemuxContext,
    track: &Mp4Track,
    sample: &Mp4Box,
    fmt: &mut EsFormat,
    cfg: &mut TrackConfig,
) -> bool {
    let mut trackparams = TrackConfig::default();

    let Mp4BoxData::SampleVide(ref vide) = sample.data else {
        return false;
    };

    let i_sample_type = get_sample_type(demux, sample);

    fmt.video.width = if vide.width > 0 { vide.width as u32 } else { 0 };
    fmt.video.height = if vide.height > 0 { vide.height as u32 } else { 0 };

    // Fall back on display size
    if fmt.video.width == 0 && track.width > 0 {
        fmt.video.width = track.width as u32;
    }
    if fmt.video.height == 0 && track.height > 0 {
        fmt.video.height = track.height as u32;
    }

    // Aspect ratio from display size
    if track.width > 0 && track.height > 0 && (vide.width as i32) != track.width {
        fmt.video.sar_num = (track.width as u32).saturating_mul(fmt.video.height);
        fmt.video.sar_den = (track.height as u32).saturating_mul(fmt.video.width);
    }

    // Support for cropping
    fmt.video.visible_width = fmt.video.width;
    fmt.video.visible_height = fmt.video.height;

    // Rotation
    match track.rotation as i32 {
        90 => fmt.video.orientation = VideoOrientation::ROTATED_90,
        180 => {
            if track.flip == 1 {
                fmt.video.orientation = VideoOrientation::V_FLIPPED;
            } else {
                fmt.video.orientation = VideoOrientation::ROTATED_180;
            }
        }
        270 => fmt.video.orientation = VideoOrientation::ROTATED_270,
        _ => {}
    }

    // Flip, unless already flipped
    if track.flip == 1 && (track.rotation as i32) != 180 {
        let transform = VideoTransform::from_orientation(fmt.video.orientation);
        fmt.video.orientation = VideoOrientation::H_FLIPPED;
        video_format_transform_by(&mut fmt.video, transform);
    }

    // Set 360 video mode
    fmt.video.projection_mode = VideoProjectionMode::Rectangular;
    if let Some(ref track_box) = track.track_box {
        for uuid_box in track_box.children_of_type(ATOM_UUID) {
            if uuid_box.uuid == XML360_BOX_UUID {
                if let Mp4BoxData::Xml360(ref x360) = uuid_box.data {
                    fmt.video.projection_mode = x360.projection_mode;
                    fmt.video.multiview_mode = match x360.stereo_mode {
                        Xml360StereoMode::StereoscopicTopBottom => VideoMultiviewMode::StereoTb,
                        Xml360StereoMode::StereoscopicLeftRight => VideoMultiviewMode::StereoSbs,
                        Xml360StereoMode::Monoscopic => VideoMultiviewMode::Multiview2d,
                    };
                }
            }
        }
    }

    if let Some(st3d) = sample.box_get("st3d") {
        if let Mp4BoxData::St3d { stereo_mode } = st3d.data {
            match stereo_mode {
                ST3D_MONOSCOPIC => fmt.video.multiview_mode = VideoMultiviewMode::Multiview2d,
                ST3D_STEREOSCOPIC_TOP_BOTTOM => {
                    fmt.video.multiview_mode = VideoMultiviewMode::StereoTb;
                }
                ST3D_STEREOSCOPIC_LEFT_RIGHT => {
                    fmt.video.multiview_mode = VideoMultiviewMode::StereoSbs;
                }
                other => demux.warn(format!("Unknown stereo mode {other}")),
            }
        }
    } else {
        for uuid_box in sample.children_of_type(ATOM_UUID) {
            if uuid_box.uuid == PS3DDS_BOX_UUID {
                if let Mp4BoxData::Binary(ref blob) = uuid_box.data {
                    if blob.as_slice() == [0x82, 0x81, 0x10, 0x02] {
                        fmt.video.multiview_mode = VideoMultiviewMode::StereoFrame;
                        break;
                    }
                }
            }
        }
    }

    if let Some(prhd) = sample.box_get("sv3d/proj/prhd") {
        if let Mp4BoxData::Prhd {
            pose_yaw_degrees,
            pose_pitch_degrees,
            pose_roll_degrees,
        } = prhd.data
        {
            vlc_viewpoint_from_euler(
                &mut fmt.video.pose,
                pose_yaw_degrees,
                pose_pitch_degrees,
                pose_roll_degrees,
            );
        }
    }

    let equi = sample.box_get("sv3d/proj/equi");
    let cbmp = sample.box_get("sv3d/proj/cbmp");
    if equi.is_some() {
        fmt.video.projection_mode = VideoProjectionMode::Equirectangular;
    } else if cbmp.is_some() {
        fmt.video.projection_mode = VideoProjectionMode::CubemapLayoutStandard;
    }

    // Special sample type mapping
    if i_sample_type == fourcc(b's', b'2', b'6', b'3') {
        fmt.codec = VLC_CODEC_H263;
    } else if i_sample_type == fourcc(b'y', b'v', b'1', b'2') {
        fmt.codec = VLC_CODEC_YV12;
    } else if i_sample_type == fourcc(b'y', b'u', b'v', b'2') {
        fmt.codec = VLC_CODEC_YUV2;
    } else if i_sample_type == fourcc(b'A', b'B', b'G', b'R') {
        fmt.codec = VLC_CODEC_ARGB;
    } else if i_sample_type == fourcc(b'2', b'4', b'B', b'G') {
        fmt.codec = VLC_CODEC_BGR24;
    } else if i_sample_type == fourcc(b'r', b'a', b'w', b' ') {
        match vide.depth {
            16 => fmt.codec = VLC_CODEC_RGB555BE,
            24 => fmt.codec = VLC_CODEC_RGB24,
            32 => fmt.codec = VLC_CODEC_ARGB,
            40 => fmt.codec = VLC_CODEC_GREY,
            depth => {
                demux.dbg(format!("Unrecognized raw video format (depth = {depth})"));
                fmt.codec = i_sample_type;
            }
        }
    } else if i_sample_type == fourcc(b'r', b'r', b't', b'p') {
        if !setup_rtp_reception_hint_track(demux, track, sample, fmt, &mut trackparams) {
            fmt.codec = i_sample_type;
        }
    } else {
        fmt.codec = i_sample_type;
    }

    // Read extensions
    if let Some(clap) = sample.box_get("clap") {
        if let Mp4BoxData::Clap {
            width,
            height,
            x_offset,
            y_offset,
        } = clap.data
        {
            if width.saturating_add(x_offset) <= fmt.video.width
                && height.saturating_add(y_offset) <= fmt.video.height
            {
                fmt.video.visible_width = width;
                fmt.video.visible_height = height;
                fmt.video.x_offset = x_offset;
                fmt.video.y_offset = y_offset;
            }
        }
    }

    if let Some(pasp) = sample.box_get("pasp") {
        if let Mp4BoxData::Pasp {
            horizontal_spacing,
            vertical_spacing,
        } = pasp.data
        {
            if horizontal_spacing > 0 && vertical_spacing > 0 {
                fmt.video.sar_num = horizontal_spacing;
                fmt.video.sar_den = vertical_spacing;
            }
        }
    }

    let fiel_flags = sample.box_get("fiel").and_then(|b| match b.data {
        Mp4BoxData::Fiel { flags } => Some(flags),
        _ => None,
    });
    if let Some(flags) = fiel_flags {
        cfg.block_flags = flags;
    }

    if let Some(colr) = sample.box_get("colr") {
        if let Mp4BoxData::Colr(ref c) = colr.data {
            if c.colr_type == fourcc(b'n', b'c', b'l', b'c')
                || c.colr_type == fourcc(b'n', b'c', b'l', b'x')
            {
                fmt.video.primaries = iso_23001_8_cp_to_vlc_primaries(c.primary_idx);
                fmt.video.transfer = iso_23001_8_tc_to_vlc_xfer(c.transfer_function_idx);
                fmt.video.space = iso_23001_8_mc_to_vlc_coeffs(c.matrix_idx);
                if c.colr_type == fourcc(b'n', b'c', b'l', b'x') && (c.full_range >> 7) != 0 {
                    fmt.video.color_range = VideoColorRange::Full;
                } else {
                    fmt.video.color_range = VideoColorRange::Limited;
                }
            }
        }
    }

    if let Some(smdm) = sample.box_get("SmDm").or_else(|| sample.box_get("mdcv")) {
        if let Mp4BoxData::SmDm(ref s) = smdm.data {
            fmt.video.mastering.primaries = s.primaries;
            fmt.video.mastering.white_point = s.white_point;
            fmt.video.mastering.max_luminance = s.luminance_max;
            fmt.video.mastering.min_luminance = s.luminance_min;
        }
    }

    if let Some(coll) = sample.box_get("CoLL").or_else(|| sample.box_get("clli")) {
        if let Mp4BoxData::CoLL(ref c) = coll.data {
            fmt.video.lighting.max_cll = c.max_cll;
            fmt.video.lighting.max_fall = c.max_fall;
        }
    }

    if let Some(dvcc) = sample
        .box_get("dvcC")
        .or_else(|| sample.box_get("dvvC"))
        .or_else(|| sample.box_get("dvwC"))
    {
        if let Mp4BoxData::DvcC(ref d) = dvcc.data {
            fmt.video.dovi = DoviMetadata {
                version_major: d.version_major,
                version_minor: d.version_minor,
                profile: d.profile,
                level: d.level,
                rpu_present: d.rpu_present,
                el_present: d.el_present,
                bl_present: d.bl_present,
                bl_signal_compatibility_id: d.bl_signal_compatibility_id,
                md_compression: d.md_compression,
            };
        }
    }

    setup_global_extensions(sample, fmt);

    let esds_cfg = sample.box_get("esds").and_then(|b| match &b.data {
        Mp4BoxData::Esds(Some(c)) => Some(c),
        _ => None,
    });
    if let Some(decconfig) = esds_cfg {
        if i_sample_type != ATOM_MP4V {
            demux.warn(format!("Unexpected ESDS for {}", i_sample_type));
        }
        setup_esds(demux, track, decconfig, fmt);
    } else if i_sample_type == fourcc(b'h', b'd', b'v', b'1')
        || i_sample_type == fourcc(b'h', b'd', b'v', b'2')
        || i_sample_type == fourcc(b'h', b'd', b'v', b'3')
        || i_sample_type == fourcc(b'h', b'd', b'v', b'5')
        || i_sample_type == fourcc(b'm', b'x', b'5', b'n')
        || i_sample_type == fourcc(b'm', b'x', b'5', b'p')
        || i_sample_type == fourcc(b'm', b'x', b'4', b'n')
        || i_sample_type == fourcc(b'm', b'x', b'4', b'p')
        || i_sample_type == fourcc(b'm', b'x', b'3', b'n')
        || i_sample_type == fourcc(b'm', b'x', b'3', b'p')
        || i_sample_type == fourcc(b'x', b'd', b'v', b'2')
        || i_sample_type == fourcc(b'A', b'V', b'm', b'p')
    {
        fmt.codec = VLC_CODEC_MPGV;
    } else if i_sample_type == VLC_CODEC_SVQ1
        || i_sample_type == VLC_CODEC_SVQ3
        || i_sample_type == fourcc(b'V', b'P', b'3', b'1')
        || i_sample_type == fourcc(b'3', b'I', b'V', b'1')
        || i_sample_type == fourcc(b'Z', b'y', b'G', b'o')
    {
        copy_extradata(&vide.qt_image_description, fmt);
    } else if i_sample_type == fourcc(b'A', b'V', b'j', b'2') {
        fmt.codec = VLC_CODEC_JPEG2000;
    } else if i_sample_type == fourcc(b'j', b'p', b'e', b'g') {
        fmt.codec = VLC_CODEC_MJPG;
    } else if i_sample_type == VLC_CODEC_FFV1 {
        if let Some(glbl) = sample.box_get("glbl") {
            if let Mp4BoxData::Binary(ref blob) = glbl.data {
                copy_extradata(blob, fmt);
            }
        }
    } else if i_sample_type == fourcc(b'v', b'c', b'-', b'1') {
        if let Some(Mp4BoxData::Dvc1 { vc1 }) = sample.box_get("dvc1").map(|b| &b.data) {
            copy_extradata(vc1, fmt);
        } else {
            demux.err("missing dvc1");
        }
    } else if i_sample_type == ATOM_AV01 {
        if let Some(Mp4BoxData::Av1C {
            profile,
            level,
            av1c,
        }) = sample.box_get("av1C").map(|b| &b.data)
        {
            fmt.profile = *profile as i32;
            fmt.level = *level as i32;
            copy_extradata(av1c, fmt);
            if fmt.extra.len() <= 4 {
                fmt.packetized = false;
            }
        }
    } else if i_sample_type == fourcc(b'v', b'v', b'c', b'1') {
        if let Some(Mp4BoxData::Binary(blob)) = sample.box_get("vvcC").map(|b| &b.data) {
            if blob.len() > 4 {
                copy_extradata(&blob[4..], fmt);
            }
        }
    } else if i_sample_type == ATOM_APV1 {
        if let Some(Mp4BoxData::Binary(blob)) = sample.box_get("apvC").map(|b| &b.data) {
            if blob.len() > 4 && u32::from_be_bytes([blob[0], blob[1], blob[2], blob[3]]) == 0 {
                fmt.extra = blob[4..].to_vec();
            }
        }
    } else if i_sample_type == fourcc(b'a', b'v', b'c', b'3')
        || i_sample_type == fourcc(b'a', b'v', b'c', b'1')
        || i_sample_type == fourcc(b'd', b'v', b'a', b'1')
        || i_sample_type == fourcc(b'd', b'v', b'a', b'v')
    {
        if let Some(Mp4BoxData::AvcC {
            profile,
            level,
            avcc,
        }) = sample.box_get("avcC").map(|b| &b.data)
        {
            fmt.profile = *profile as i32;
            fmt.level = *level as i32;
            copy_extradata(avcc, fmt);
        } else {
            demux.err("missing avcC");
        }
    } else if i_sample_type == fourcc(b'h', b'v', b'c', b'1')
        || i_sample_type == fourcc(b'h', b'e', b'v', b'1')
        || i_sample_type == fourcc(b'd', b'v', b'h', b'e')
        || i_sample_type == fourcc(b'd', b'v', b'h', b'1')
    {
        if i_sample_type == fourcc(b'd', b'v', b'h', b'1') {
            fmt.codec = fourcc(b'd', b'v', b'h', b'e');
        }
        if let Some(Mp4BoxData::Binary(blob)) = sample.box_get("hvcC").map(|b| &b.data) {
            copy_extradata(blob, fmt);
        } else {
            demux.err("missing hvcC");
        }
    } else if i_sample_type == ATOM_VP08
        || i_sample_type == ATOM_VP09
        || i_sample_type == ATOM_VP10
    {
        if let Some(Mp4BoxData::VpcC(data)) = sample.box_get("vpcC").map(|b| &b.data) {
            fmt.codec = if i_sample_type == ATOM_VP10 {
                VLC_CODEC_VP10
            } else if i_sample_type == ATOM_VP09 {
                VLC_CODEC_VP9
            } else {
                VLC_CODEC_VP8
            };
            fmt.profile = data.profile as i32;
            fmt.level = data.level as i32;

            if data.version == 0 {
                const COLORSPACES_MAPPING: &[VideoColorSpace] = &[
                    VideoColorSpace::Undef,
                    VideoColorSpace::Bt601,
                    VideoColorSpace::Bt709,
                    VideoColorSpace::SMPTE_170,
                    VideoColorSpace::SMPTE_240,
                    VideoColorSpace::Bt2020,
                    VideoColorSpace::Bt2020,
                    VideoColorSpace::SRGB,
                ];
                if (data.color_primaries as usize) < COLORSPACES_MAPPING.len() {
                    fmt.video.space = COLORSPACES_MAPPING[data.color_primaries as usize];
                }
                if data.xfer_function == 0 {
                    fmt.video.transfer = VideoTransferFunc::Bt709;
                } else if data.xfer_function == 1 {
                    fmt.video.transfer = VideoTransferFunc::SmpteSt2084;
                }
            } else {
                fmt.video.primaries =
                    iso_23001_8_cp_to_vlc_primaries(data.color_primaries as u16);
                fmt.video.transfer = iso_23001_8_tc_to_vlc_xfer(data.xfer_function as u16);
                fmt.video.space = iso_23001_8_mc_to_vlc_coeffs(data.matrix_coeffs as u16);
            }

            fmt.video.color_range = if data.fullrange != 0 {
                VideoColorRange::Full
            } else {
                VideoColorRange::Limited
            };
            if fmt.profile == -1 && fmt.level == -1 {
                fmt.level = data.bit_depth as i32;
            }
            copy_extradata(&data.codec_init_data, fmt);
        }
    } else if i_sample_type == ATOM_WMV3
        || i_sample_type == ATOM_H264
        || i_sample_type == fourcc(b'W', b'V', b'C', b'1')
    {
        if i_sample_type == ATOM_WMV3 {
            cfg.asf = sample.box_get("ASF ").cloned();
        }
        if let Some(Mp4BoxData::Strf(strf)) = sample.box_get("strf").map(|b| &b.data) {
            fmt.video.width = strf.bmi_header.width;
            fmt.video.visible_width = fmt.video.width;
            fmt.video.height = strf.bmi_header.height;
            fmt.video.visible_height = fmt.video.height;
            fmt.video.x_offset = 0;
            fmt.video.y_offset = 0;
            copy_extradata(&strf.extra, fmt);
        }
        cfg.ignore_implicit_pts = true;
    } else if i_sample_type == fourcc(b'a', b'i', b'5', b'p')
        || i_sample_type == fourcc(b'a', b'i', b'5', b'q')
        || i_sample_type == fourcc(b'a', b'i', b'5', b'2')
        || i_sample_type == fourcc(b'a', b'i', b'5', b'3')
        || i_sample_type == fourcc(b'a', b'i', b'5', b'5')
        || i_sample_type == fourcc(b'a', b'i', b'5', b'6')
        || i_sample_type == fourcc(b'a', b'i', b'1', b'p')
        || i_sample_type == fourcc(b'a', b'i', b'1', b'q')
        || i_sample_type == fourcc(b'a', b'i', b'1', b'2')
        || i_sample_type == fourcc(b'a', b'i', b'1', b'3')
        || i_sample_type == fourcc(b'a', b'i', b'1', b'5')
        || i_sample_type == fourcc(b'a', b'i', b'1', b'6')
    {
        if fmt.extra.is_empty() && fmt.video.width < u16::MAX as u32 {
            if let Some(flags) = fiel_flags {
                if let Some(extra) = avci_create_annex_b(fmt.video.width as u16, flags != 0) {
                    fmt.extra = extra;
                }
            }
        }
    } else if i_sample_type == fourcc(b's', b'm', b'c', b' ')
        || i_sample_type == fourcc(b'8', b'B', b'P', b'S')
    {
        if let Some(ref pal) = vide.palette {
            fmt.video.palette = Some(pal.clone());
        } else if qt_palette_depth_has_default(vide.depth) {
            fmt.video.palette = qt_make_palette(vide.depth);
        }
    } else {
        demux.dbg(format!("Unrecognized FourCC {i_sample_type}"));
    }

    // Codec like QTRLE needs depth
    if fmt.profile == -1 && fmt.level == -1 && fmt.video.chroma == VLC_CODEC_NONE {
        fmt.level = vide.depth as i32;
    }

    true
}

pub fn setup_audio_from_wave_format_ex(wma2: Option<&Mp4Box>, fmt: &mut EsFormat) -> bool {
    let Some(box_node) = wma2 else {
        return false;
    };
    let Mp4BoxData::Wma2(ref data) = box_node.data else {
        return false;
    };
    fmt.codec = wf_tag_to_fourcc(data.format.format_tag);
    fmt.audio.channels = data.format.channels as u8;
    fmt.audio.rate = data.format.samples_per_sec;
    fmt.bitrate = data.format.avg_bytes_per_sec.saturating_mul(8);
    fmt.audio.blockalign = data.format.block_align as u32;
    fmt.audio.bits_per_sample = data.format.bits_per_sample as u32;
    copy_extradata(&data.extra, fmt);
    true
}

pub fn setup_audio_es(
    demux: &mut DemuxContext,
    track: &Mp4Track,
    sample: &Mp4Box,
    fmt: &mut EsFormat,
    cfg: &mut TrackConfig,
) -> bool {
    let Mp4BoxData::SampleSoun(ref soun) = sample.data else {
        return false;
    };

    let i_sample_type = get_sample_type(demux, sample);
    fmt.original_fourcc = i_sample_type;

    fmt.audio.channels = soun.channel_count as u8;
    fmt.audio.rate = soun.sample_rate_hi as u32;
    if soun.qt_version == 0 {
        fmt.audio.bits_per_sample = soun.sample_size as u32;
        fmt.bitrate = (soun.channel_count as u32)
            .saturating_mul(soun.sample_rate_hi as u32)
            .saturating_mul(soun.sample_size as u32);
    }

    let enda_le = sample
        .box_get("wave/enda")
        .or_else(|| sample.box_get("enda"))
        .and_then(|b| match b.data {
            Mp4BoxData::Enda { little_endian } => Some(little_endian == 1),
            _ => None,
        })
        .unwrap_or(false);

    if i_sample_type == fourcc(b'r', b'r', b't', b'p') {
        if !setup_rtp_reception_hint_track(demux, track, sample, fmt, cfg) {
            return false;
        }
    } else if i_sample_type == ATOM_AGSM {
        fmt.codec = VLC_CODEC_GSM;
    } else if i_sample_type == fourcc(b'.', b'm', b'p', b'3')
        || i_sample_type == fourcc(b'm', b's', 0x00, 0x55)
    {
        fmt.codec = VLC_CODEC_MP3;
        fmt.packetized = false;
    } else if i_sample_type == ATOM_XIVS {
        let vcth = sample.box_get("wave/vCtH");
        let vctd = sample.box_get("wave/vCt#");
        let vctc = sample.box_get("wave/vCtC");
        if let (
            Some(Mp4BoxData::Binary(h)),
            Some(Mp4BoxData::Binary(d)),
            Some(Mp4BoxData::Binary(c)),
        ) = (
            vcth.map(|b| &b.data),
            vctd.map(|b| &b.data),
            vctc.map(|b| &b.data),
        ) {
            if let Ok(packed) = xiph_pack_headers(&[h.as_slice(), d.as_slice(), c.as_slice()]) {
                fmt.extra = packed;
                fmt.codec = VLC_CODEC_VORBIS;
                fmt.packetized = false;
            }
        }
    } else if i_sample_type == ATOM_XIFL {
        if let Some(Mp4BoxData::Binary(blob)) = sample.box_get("wave/fCtS").map(|b| &b.data) {
            let mut extra = Vec::with_capacity(8 + blob.len());
            extra.extend_from_slice(b"fLaC");
            let mut len_be = (blob.len() as u32).to_be_bytes();
            len_be[0] = 0x80; // Last metablock | StreamInfo
            extra.extend_from_slice(&len_be);
            extra.extend_from_slice(blob);
            fmt.extra = extra;
            fmt.codec = VLC_CODEC_FLAC;
            fmt.packetized = false;
        }
    } else if i_sample_type == ATOM_FLAC {
        if let Some(Mp4BoxData::Binary(blob)) = sample.box_get("dfLa").map(|b| &b.data) {
            if blob.len() > 4 && u32::from_be_bytes([blob[0], blob[1], blob[2], blob[3]]) == 0 {
                let mut extra = blob.clone();
                extra[..4].copy_from_slice(b"fLaC");
                fmt.extra = extra;
                fmt.codec = VLC_CODEC_FLAC;
            }
        }
    } else if i_sample_type == ATOM_OPUS {
        if let Some(Mp4BoxData::Binary(src)) = sample.box_get("dOps").map(|b| &b.data) {
            if src.len() > 10 && src[0] == 0x00 && src.len() <= usize::MAX - 26 {
                let mut dst = Vec::with_capacity(2 + 8 + src.len() + 16);
                dst.push(0x01);
                dst.push((8 + src.len()) as u8);
                dst.extend_from_slice(b"OpusHead");
                dst.extend_from_slice(src);
                dst[10] = 0x01; // set version != ISOBMFF mapping
                // Swap endianness for PreSkip, InputSampleRate, OutputGain
                let pre_skip = u16::from_be_bytes([dst[12], dst[13]]);
                dst[12..14].copy_from_slice(&pre_skip.to_le_bytes());
                let input_rate = u32::from_be_bytes([dst[14], dst[15], dst[16], dst[17]]);
                dst[14..18].copy_from_slice(&input_rate.to_le_bytes());
                let output_gain = u16::from_be_bytes([dst[18], dst[19]]);
                dst[18..20].copy_from_slice(&output_gain.to_le_bytes());
                dst.extend_from_slice(b"OpusTags\x00\x00\x00\x00\x00\x00\x00\x00");
                fmt.extra = dst;
                fmt.codec = VLC_CODEC_OPUS;
            }
        }
    } else if i_sample_type == ATOM_EAC3 {
        fmt.codec = VLC_CODEC_EAC3;
        fmt.audio.channels = 0;
        fmt.audio.bits_per_sample = 0;
        if let Some(Mp4BoxData::Dec3 { data_rate }) = sample.box_get("dec3").map(|b| &b.data) {
            fmt.bitrate = (*data_rate as u32).saturating_mul(1000);
        }
    } else if i_sample_type == ATOM_AC3_UPPER || i_sample_type == ATOM_AC3_LOWER {
        fmt.codec = VLC_CODEC_A52;
        fmt.audio.channels = 0;
        fmt.audio.bits_per_sample = 0;
        if let Some(Mp4BoxData::Dac3(dac3)) = sample.box_get("dac3").map(|b| &b.data) {
            const PI_BITRATE: &[u32] = &[
                32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 448, 512, 576,
                640,
            ];
            fmt.bitrate = 0;
            if let Some(&kbps) = PI_BITRATE.get(dac3.bitrate_code as usize) {
                fmt.bitrate = kbps * 1000;
                if kbps == 640 && dac3.acmod == 7 && dac3.lfeon == 1 {
                    fmt.packetized = false;
                }
            }
        }
    } else if i_sample_type == fourcc(b'm', b'l', b'p', b'a') {
        fmt.codec = VLC_CODEC_TRUEHD;
        fmt.audio.rate = ((soun.sample_rate_hi as u32) << 16) | (soun.sample_rate_lo as u32);
    } else if i_sample_type == ATOM_DTSC {
        fmt.codec = VLC_CODEC_DTS;
        fmt.profile = PROFILE_DTS;
    } else if i_sample_type == ATOM_DTSE {
        fmt.codec = VLC_CODEC_DTS;
        fmt.profile = PROFILE_DTS_EXPRESS;
    } else if i_sample_type == ATOM_DTSH || i_sample_type == ATOM_DTSL {
        fmt.codec = VLC_CODEC_DTS;
        fmt.profile = PROFILE_DTS_HD;
    } else if i_sample_type == fourcc(b't', b'w', b'o', b's') {
        fmt.codec = VLC_CODEC_S16B;
        fmt.original_fourcc = i_sample_type;
        fmt.audio.bits_per_sample = 16;
    } else if i_sample_type == fourcc(b's', b'o', b'w', b't') {
        fmt.codec = VLC_CODEC_S16L;
        fmt.original_fourcc = i_sample_type;
        fmt.audio.bits_per_sample = 16;
    } else if i_sample_type == VLC_CODEC_NONE
        || i_sample_type == fourcc(b'r', b'a', b'w', b' ')
        || i_sample_type == fourcc(b'N', b'O', b'N', b'E')
    {
        if (soun.sample_size + 7) / 8 == 1 {
            fmt.codec = VLC_CODEC_U8;
            fmt.audio.bits_per_sample = 8;
        } else {
            fmt.codec = VLC_CODEC_S16B;
            fmt.audio.bits_per_sample = 16;
        }
        fmt.original_fourcc = fmt.codec;

        if track.timescale != soun.sample_rate_hi as u32 && soun.qt_version == 0 {
            demux.warn(format!(
                "i_timescale ({}) != i_sampleratehi ({}), making both equal (report any problem).",
                track.timescale, soun.sample_rate_hi
            ));
            if soun.sample_rate_hi != 0 {
                cfg.timescale_override = soun.sample_rate_hi as u32;
            } else {
                fmt.audio.rate = track.timescale;
            }
        }
    } else if i_sample_type == ATOM_IPCM || i_sample_type == ATOM_FPCM {
        if let Some(Mp4BoxData::PcmC {
            format_flags,
            sample_size,
        }) = sample.box_get("pcmC").map(|b| &b.data)
        {
            let lookup = i_sample_type
                .0
                .wrapping_add(*sample_size as u32)
                .wrapping_add((*format_flags & 0x01) as u32);
            let table: [(u32, VlcFourcc); 10] = [
                (ATOM_FPCM.0.wrapping_add(32), VLC_CODEC_F32B),
                (ATOM_FPCM.0.wrapping_add(33), VLC_CODEC_F32L),
                (ATOM_FPCM.0.wrapping_add(64), VLC_CODEC_F64B),
                (ATOM_FPCM.0.wrapping_add(65), VLC_CODEC_F64L),
                (ATOM_IPCM.0.wrapping_add(16), VLC_CODEC_S16B),
                (ATOM_IPCM.0.wrapping_add(17), VLC_CODEC_S16L),
                (ATOM_IPCM.0.wrapping_add(24), VLC_CODEC_S24B),
                (ATOM_IPCM.0.wrapping_add(25), VLC_CODEC_S24L),
                (ATOM_IPCM.0.wrapping_add(32), VLC_CODEC_S32B),
                (ATOM_IPCM.0.wrapping_add(33), VLC_CODEC_S32L),
            ];
            for (k, codec) in table {
                if k == lookup {
                    fmt.codec = codec;
                }
            }
        }
    } else if i_sample_type == ATOM_IN24 {
        fmt.codec = if enda_le { VLC_CODEC_S24L } else { VLC_CODEC_S24B };
        fmt.original_fourcc = fmt.codec;
    } else if i_sample_type == ATOM_IN32 {
        fmt.codec = if enda_le { VLC_CODEC_S32L } else { VLC_CODEC_S32B };
        fmt.original_fourcc = fmt.codec;
    } else if i_sample_type == ATOM_FL32 {
        fmt.codec = if enda_le { VLC_CODEC_F32L } else { VLC_CODEC_F32B };
        fmt.original_fourcc = fmt.codec;
    } else if i_sample_type == ATOM_FL64 {
        fmt.codec = if enda_le { VLC_CODEC_F64L } else { VLC_CODEC_F64B };
        fmt.original_fourcc = fmt.codec;
    } else if i_sample_type == VLC_CODEC_DVD_LPCM {
        if soun.qt_version == 2 {
            const LPCM_FORMATS: &[(u32, u32, u32, VlcFourcc)] = &[
                (0x01, 0x03, 32, VLC_CODEC_F32L),
                (0x01, 0x03, 64, VLC_CODEC_F64L),
                (0x01 | 0x02, 0x03, 32, VLC_CODEC_F32B),
                (0x01 | 0x02, 0x03, 64, VLC_CODEC_F64B),
                (0x00, 0x05, 8, VLC_CODEC_U8),
                (0x04, 0x05, 8, VLC_CODEC_S8),
                (0x00, 0x07, 16, VLC_CODEC_U16L),
                (0x02, 0x07, 16, VLC_CODEC_U16B),
                (0x04, 0x07, 16, VLC_CODEC_S16L),
                (0x02 | 0x04, 0x07, 16, VLC_CODEC_S16B),
                (0x00, 0x07, 24, VLC_CODEC_U24L),
                (0x02, 0x07, 24, VLC_CODEC_U24B),
                (0x04, 0x07, 24, VLC_CODEC_S24L),
                (0x02 | 0x04, 0x07, 24, VLC_CODEC_S24B),
                (0x00, 0x07, 32, VLC_CODEC_U32L),
                (0x02, 0x07, 32, VLC_CODEC_U32B),
                (0x04, 0x07, 32, VLC_CODEC_S32L),
                (0x02 | 0x04, 0x07, 32, VLC_CODEC_S32B),
            ];
            for &(flags, mask, bits, codec) in LPCM_FORMATS {
                if bits == soun.const_bits_per_channel && (soun.format_flags & mask) == flags {
                    fmt.codec = codec;
                    fmt.audio.bits_per_sample = soun.const_bits_per_channel;
                    fmt.audio.blockalign =
                        (soun.channel_count as u32).saturating_mul(soun.const_bits_per_channel)
                            / 8;
                    cfg.sample_size_override = fmt.audio.blockalign;
                    break;
                }
            }
        }
    } else {
        fmt.codec = i_sample_type;
    }

    // Channel mapping (`chan` box)
    if let Some(Mp4BoxData::Chan(layout)) = sample.box_get("chan").map(|b| &b.data) {
        match coreaudio_layout_to_vlc(layout) {
            Err(_) => demux.warn("discarding chan mapping"),
            Ok((vlc_mapping, _chans, chans_order)) if vlc_mapping != 0 => {
                let bps = aout_bits_per_sample(fmt.codec);
                if bps != 0 {
                    cfg.chans_to_reorder = aout_check_channel_reorder(
                        chans_order,
                        None,
                        vlc_mapping as u32,
                        &mut cfg.chans_reordering,
                    );
                    fmt.audio.channels = vlc_mapping.count_ones() as u8;
                    fmt.audio.physical_channels = vlc_mapping;
                }
            }
            Ok(_) => {}
        }
    }

    if let Some(Mp4BoxData::Srat { sample_rate }) = sample.box_get("srat").map(|b| &b.data) {
        fmt.audio.rate = *sample_rate;
    }

    setup_global_extensions(sample, fmt);

    let esds_cfg = sample
        .box_get("esds")
        .or_else(|| sample.box_get("wave/esds"))
        .and_then(|b| match &b.data {
            Mp4BoxData::Esds(Some(c)) => Some(c),
            _ => None,
        });
    if let Some(decconfig) = esds_cfg {
        if i_sample_type != ATOM_MP4A {
            demux.warn(format!("Unexpected ESDS for {}", i_sample_type));
        }
        setup_esds(demux, track, decconfig, fmt);
    } else if i_sample_type == VLC_CODEC_AMR_NB {
        fmt.audio.rate = 8000;
    } else if i_sample_type == VLC_CODEC_AMR_WB {
        fmt.audio.rate = 16000;
    } else if i_sample_type == VLC_CODEC_QDMC
        || i_sample_type == VLC_CODEC_QDM2
        || i_sample_type == VLC_CODEC_ALAC
    {
        copy_extradata(&soun.qt_description, fmt);
        if fmt.extra.len() == 56 && i_sample_type == VLC_CODEC_ALAC {
            fmt.audio.channels = fmt.extra[41];
            fmt.audio.rate = u32::from_be_bytes([
                fmt.extra[52],
                fmt.extra[53],
                fmt.extra[54],
                fmt.extra[55],
            ]);
        }
    } else if i_sample_type == VLC_CODEC_ADPCM_MS
        || i_sample_type == VLC_CODEC_ADPCM_IMA_WAV
        || i_sample_type == VLC_CODEC_QCELP
    {
        fmt.audio.blockalign = soun.bytes_per_frame;
    } else if i_sample_type == ATOM_WMA2 {
        if setup_audio_from_wave_format_ex(sample.box_get("wave/WMA2"), fmt) {
            cfg.asf = sample.box_get("wave/ASF ").cloned();
        } else {
            demux.err(format!("missing WMA2 {}", sample.box_type));
        }
    } else if i_sample_type == ATOM_WMA {
        if !setup_audio_from_wave_format_ex(sample.box_get("wfex"), fmt) {
            demux.err("missing wfex for wma");
        }
    } else if fmt.codec == VLC_CODEC_NONE {
        demux.dbg(format!("Unrecognized FourCC {i_sample_type}"));
    }

    if let Some(b) = sample.box_get("SA3D") {
        if !matches!(b.data, Mp4BoxData::None) {
            fmt.audio.channel_type = AudioChannelType::Ambisonics;
        }
    }

    if aout_bits_per_sample(fmt.codec) != 0 && soun.channel_count == 0 {
        return false;
    }

    true
}

pub fn setup_spu_es(
    demux: &mut DemuxContext,
    track: &Mp4Track,
    sample: &Mp4Box,
    fmt: &mut EsFormat,
    _cfg: &mut TrackConfig,
) -> bool {
    let i_sample_type = get_sample_type(demux, sample);

    if i_sample_type == fourcc(b's', b't', b'p', b'p') {
        fmt.codec = VLC_CODEC_TTML;
    } else if i_sample_type == ATOM_WVTT {
        fmt.codec = VLC_CODEC_WEBVTT;
    } else if i_sample_type == ATOM_C608 {
        fmt.codec = VLC_CODEC_CEA608;
        fmt.subs.cc.reorder_depth = -1;
    } else if i_sample_type == ATOM_C708 {
        fmt.codec = VLC_CODEC_CEA708;
        fmt.subs.cc.reorder_depth = -1;
    } else if i_sample_type == fourcc(b't', b'e', b'x', b't')
        || i_sample_type == fourcc(b't', b'x', b'3', b'g')
    {
        let Mp4BoxData::SampleGeneric(ref text) = sample.data else {
            return false;
        };

        fmt.codec = if i_sample_type == fourcc(b't', b'e', b'x', b't') {
            VLC_CODEC_QTXT
        } else {
            VLC_CODEC_TX3G
        };

        if text.data.len() > 4
            && (u32::from_be_bytes([text.data[0], text.data[1], text.data[2], text.data[3]])
                & 0xC000_0000)
                != 0
        {
            fmt.priority = ES_PRIORITY_SELECTABLE_MIN + 1;
            fmt.subs.forced = true;
            fmt.description = Some("Forced caption".to_string());
        }

        copy_extradata(&text.data, fmt);

        fmt.subs.encoding = Some(
            if track.mac_encoding { "MAC" } else { "UTF-8" }.to_string(),
        );
    } else {
        fmt.codec = i_sample_type;
    }

    setup_global_extensions(sample, fmt);

    let esds_cfg = sample.box_get("esds").and_then(|b| match &b.data {
        Mp4BoxData::Esds(Some(c)) => Some(c),
        _ => None,
    });
    if let Some(decconfig) = esds_cfg {
        setup_esds(demux, track, decconfig, fmt);
    }

    true
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_avc1_extensions_and_rotation_flip() {
        let mut demux = DemuxContext::default();
        let track = Mp4Track {
            track_id: 1,
            width: 1920,
            height: 1080,
            rotation: 180.0,
            flip: 1,
            ..Mp4Track::default()
        };
        let sample = Mp4Box::new(
            fourcc(b'a', b'v', b'c', b'1'),
            Mp4BoxData::SampleVide(Mp4SampleVideData {
                width: 1920,
                height: 1080,
                depth: 24,
                ..Mp4SampleVideData::default()
            }),
        )
        .with_children(vec![
            Mp4Box::new(
                fourcc(b'a', b'v', b'c', b'C'),
                Mp4BoxData::AvcC {
                    profile: 100,
                    level: 41,
                    avcc: vec![0x01, 0x64, 0x00, 0x29],
                },
            ),
            Mp4Box::new(
                fourcc(b'c', b'l', b'a', b'p'),
                Mp4BoxData::Clap {
                    width: 1900,
                    height: 1060,
                    x_offset: 10,
                    y_offset: 10,
                },
            ),
            Mp4Box::new(
                fourcc(b'p', b'a', b's', b'p'),
                Mp4BoxData::Pasp {
                    horizontal_spacing: 4,
                    vertical_spacing: 3,
                },
            ),
            Mp4Box::new(
                fourcc(b'c', b'o', b'l', b'r'),
                Mp4BoxData::Colr(Mp4ColrData {
                    colr_type: fourcc(b'n', b'c', b'l', b'x'),
                    primary_idx: 9,
                    transfer_function_idx: 16,
                    matrix_idx: 9,
                    full_range: 0x80,
                }),
            ),
            Mp4Box::new(fourcc(b'b', b't', b'r', b't'), Mp4BoxData::Btrt { avg_bitrate: 5_000_000 }),
        ]);

        let mut fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_NONE);
        let mut cfg = TrackConfig::default();
        assert!(setup_video_es(&mut demux, &track, &sample, &mut fmt, &mut cfg));

        assert_eq!(fmt.codec, fourcc(b'a', b'v', b'c', b'1'));
        assert_eq!(fmt.profile, 100);
        assert_eq!(fmt.level, 41);
        assert_eq!(fmt.bitrate, 5_000_000);
        assert_eq!(fmt.extra, vec![0x01, 0x64, 0x00, 0x29]);
        assert_eq!(fmt.video.visible_width, 1900);
        assert_eq!(fmt.video.visible_height, 1060);
        assert_eq!(fmt.video.sar_num, 4);
        assert_eq!(fmt.video.sar_den, 3);
        assert_eq!(fmt.video.primaries, VideoColorPrimaries::Bt2020);
        assert_eq!(fmt.video.transfer, VideoTransferFunc::SmpteSt2084);
        assert_eq!(fmt.video.space, VideoColorSpace::Bt2020);
        assert_eq!(fmt.video.color_range, VideoColorRange::Full);
        // R180 combined with HFLIP -> V_FLIPPED (dimensions unswapped, so clap applies)
        assert_eq!(fmt.video.orientation, VideoOrientation::V_FLIPPED);

        // R90 + HFLIP -> Transposed (swaps width/height), R270 + HFLIP -> AntiTransposed
        let mut fmt_r90 = EsFormat::new(EsCategory::Video, VLC_CODEC_NONE);
        let mut cfg_r90 = TrackConfig::default();
        let track_r90 = Mp4Track {
            rotation: 90.0,
            flip: 1,
            ..track.clone()
        };
        assert!(setup_video_es(&mut demux, &track_r90, &sample, &mut fmt_r90, &mut cfg_r90));
        assert_eq!(fmt_r90.video.orientation, VideoOrientation::TRANSPOSED);
        assert_eq!(fmt_r90.video.width, 1080);
        assert_eq!(fmt_r90.video.height, 1920);

        let mut fmt_r270 = EsFormat::new(EsCategory::Video, VLC_CODEC_NONE);
        let mut cfg_r270 = TrackConfig::default();
        let track_r270 = Mp4Track {
            rotation: 270.0,
            flip: 1,
            ..track
        };
        assert!(setup_video_es(&mut demux, &track_r270, &sample, &mut fmt_r270, &mut cfg_r270));
        assert_eq!(fmt_r270.video.orientation, VideoOrientation::ANTI_TRANSPOSED);
        assert_eq!(fmt_r270.video.width, 1080);
        assert_eq!(fmt_r270.video.height, 1920);
    }

    #[test]
    fn video_avci_annex_b_and_qt_palette() {
        let mut demux = DemuxContext::default();
        let track = Mp4Track::default();

        let avci_sample = Mp4Box::new(
            fourcc(b'a', b'i', b'1', b'p'),
            Mp4BoxData::SampleVide(Mp4SampleVideData {
                width: 1440,
                height: 1080,
                depth: 24,
                ..Mp4SampleVideData::default()
            }),
        )
        .with_children(vec![Mp4Box::new(
            fourcc(b'f', b'i', b'e', b'l'),
            Mp4BoxData::Fiel { flags: 0 },
        )]);

        let mut fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_NONE);
        let mut cfg = TrackConfig::default();
        assert!(setup_video_es(&mut demux, &track, &avci_sample, &mut fmt, &mut cfg));
        assert!(fmt.extra.starts_with(&[0, 0, 0, 1, 0x67]));
        assert_eq!(fmt.extra.len(), 10 + AVCI_HIGH_10_1080P_SPS.len() + AVCI_HIGH_10_PPS.len());

        let smc_sample = Mp4Box::new(
            fourcc(b's', b'm', b'c', b' '),
            Mp4BoxData::SampleVide(Mp4SampleVideData {
                width: 320,
                height: 240,
                depth: 4,
                ..Mp4SampleVideData::default()
            }),
        );
        let mut smc_fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_NONE);
        let mut smc_cfg = TrackConfig::default();
        assert!(setup_video_es(&mut demux, &track, &smc_sample, &mut smc_fmt, &mut smc_cfg));
        let pal = smc_fmt.video.palette.expect("default 4-bit QT palette");
        assert_eq!(pal.entries, 16);
        assert_eq!(pal.palette[0], [0xFF, 0xFF, 0xFF, 0xFF]);
        assert_eq!(pal.palette[15], [0x00, 0x00, 0x00, 0xFF]);
    }

    #[test]
    fn audio_opus_ac3_and_coreaudio_channel_reorder() {
        let mut demux = DemuxContext::default();
        let track = Mp4Track::default();

        // Opus dOps -> OpusHead / OpusTags endian swap
        let dops_blob = vec![
            0x00, // version 0 in ISOBMFF
            0x02, // channels
            0x01, 0x38, // pre-skip BE = 312
            0x00, 0x00, 0xBB, 0x80, // input sample rate BE = 48000
            0x00, 0x00, // output gain
            0x00, // mapping family
        ];
        let opus_sample = Mp4Box::new(
            ATOM_OPUS,
            Mp4BoxData::SampleSoun(Mp4SampleSounData {
                channel_count: 2,
                sample_rate_hi: 48000,
                ..Mp4SampleSounData::default()
            }),
        )
        .with_children(vec![Mp4Box::new(
            fourcc(b'd', b'O', b'p', b's'),
            Mp4BoxData::Binary(dops_blob),
        )]);
        let mut opus_fmt = EsFormat::new(EsCategory::Audio, VLC_CODEC_NONE);
        let mut opus_cfg = TrackConfig::default();
        assert!(setup_audio_es(&mut demux, &track, &opus_sample, &mut opus_fmt, &mut opus_cfg));
        assert_eq!(opus_fmt.codec, VLC_CODEC_OPUS);
        assert_eq!(&opus_fmt.extra[2..10], b"OpusHead");
        assert_eq!(opus_fmt.extra[10], 0x01);
        assert_eq!(u16::from_le_bytes([opus_fmt.extra[12], opus_fmt.extra[13]]), 312);
        assert_eq!(
            u32::from_le_bytes([
                opus_fmt.extra[14],
                opus_fmt.extra[15],
                opus_fmt.extra[16],
                opus_fmt.extra[17],
            ]),
            48000
        );
        assert_eq!(&opus_fmt.extra[21..29], b"OpusTags");

        // AC-3 640kbps 5.1 forces packetized = false
        let ac3_sample = Mp4Box::new(
            ATOM_AC3_LOWER,
            Mp4BoxData::SampleSoun(Mp4SampleSounData {
                channel_count: 6,
                sample_rate_hi: 48000,
                ..Mp4SampleSounData::default()
            }),
        )
        .with_children(vec![Mp4Box::new(
            fourcc(b'd', b'a', b'c', b'3'),
            Mp4BoxData::Dac3(Mp4Dac3Data {
                fscod: 0,
                bsid: 8,
                bsmod: 0,
                acmod: 7,
                lfeon: 1,
                bitrate_code: 18,
            }),
        )]);
        let mut ac3_fmt = EsFormat::new(EsCategory::Audio, VLC_CODEC_NONE);
        let mut ac3_cfg = TrackConfig::default();
        assert!(setup_audio_es(&mut demux, &track, &ac3_sample, &mut ac3_fmt, &mut ac3_cfg));
        assert_eq!(ac3_fmt.codec, VLC_CODEC_A52);
        assert_eq!(ac3_fmt.bitrate, 640_000);
        assert!(!ac3_fmt.packetized);

        // PCM ipcm 24-bit LE + CoreAudio MPEG 5.1 A reordering
        let pcm_sample = Mp4Box::new(
            ATOM_IPCM,
            Mp4BoxData::SampleSoun(Mp4SampleSounData {
                channel_count: 6,
                sample_rate_hi: 48000,
                ..Mp4SampleSounData::default()
            }),
        )
        .with_children(vec![
            Mp4Box::new(
                fourcc(b'p', b'c', b'm', b'C'),
                Mp4BoxData::PcmC {
                    format_flags: 0x01,
                    sample_size: 24,
                },
            ),
            Mp4Box::new(
                fourcc(b'c', b'h', b'a', b'n'),
                Mp4BoxData::Chan(CoreAudioLayout {
                    channels_layout_tag: coreaudio_layout::MPEG_5_1_A,
                    channels_bitmap: 0,
                }),
            ),
        ]);
        let mut pcm_fmt = EsFormat::new(EsCategory::Audio, VLC_CODEC_NONE);
        let mut pcm_cfg = TrackConfig::default();
        assert!(setup_audio_es(&mut demux, &track, &pcm_sample, &mut pcm_fmt, &mut pcm_cfg));
        assert_eq!(pcm_fmt.codec, VLC_CODEC_S24L);
        assert_eq!(pcm_fmt.audio.channels, 6);
        assert_eq!(pcm_fmt.audio.physical_channels, AOUT_CHANS_5_1);
        assert_eq!(pcm_cfg.chans_to_reorder, 6);
    }

    #[test]
    fn audio_esds_als_and_raw_zero_channel_rejection() {
        let mut demux = DemuxContext::default();
        let track = Mp4Track {
            track_id: 2,
            ..Mp4Track::default()
        };
        let mp4a_sample = Mp4Box::new(
            ATOM_MP4A,
            Mp4BoxData::SampleSoun(Mp4SampleSounData {
                channel_count: 2,
                sample_rate_hi: 44100,
                ..Mp4SampleSounData::default()
            }),
        )
        .with_children(vec![Mp4Box::new(
            fourcc(b'e', b's', b'd', b's'),
            Mp4BoxData::Esds(Some(Mp4DecoderConfig {
                object_profile_indication: 0x40,
                stream_type: 0x05,
                avg_bitrate: 256_000,
                decoder_specific_info: vec![0xF8, 0x80, 0x00, 0x00],
            })),
        )]);
        let mut fmt = EsFormat::new(EsCategory::Audio, VLC_CODEC_NONE);
        let mut cfg = TrackConfig::default();
        assert!(setup_audio_es(&mut demux, &track, &mp4a_sample, &mut fmt, &mut cfg));
        assert_eq!(fmt.codec, VLC_CODEC_ALS);
        assert_eq!(fmt.original_fourcc, VLC_CODEC_NONE);
        assert_eq!(fmt.bitrate, 256_000);

        // Uncompressed raw PCM with 0 channels must be rejected
        let bad_raw = Mp4Box::new(
            fourcc(b's', b'o', b'w', b't'),
            Mp4BoxData::SampleSoun(Mp4SampleSounData {
                channel_count: 0,
                sample_rate_hi: 48000,
                ..Mp4SampleSounData::default()
            }),
        );
        let mut bad_fmt = EsFormat::new(EsCategory::Audio, VLC_CODEC_NONE);
        let mut bad_cfg = TrackConfig::default();
        assert!(!setup_audio_es(&mut demux, &track, &bad_raw, &mut bad_fmt, &mut bad_cfg));
    }

    #[test]
    fn spu_tx3g_forced_and_esds_dvd_clut_palette() {
        let mut demux = DemuxContext::default();
        let track = Mp4Track {
            track_id: 3,
            mac_encoding: true,
            width: 720,
            height: 480,
            ..Mp4Track::default()
        };

        let tx3g = Mp4Box::new(
            fourcc(b't', b'x', b'3', b'g'),
            Mp4BoxData::SampleGeneric(Mp4SampleGenericData {
                data: vec![0xC0, 0x00, 0x00, 0x00, 0x01],
            }),
        );
        let mut fmt = EsFormat::new(EsCategory::Spu, VLC_CODEC_NONE);
        let mut cfg = TrackConfig::default();
        assert!(setup_spu_es(&mut demux, &track, &tx3g, &mut fmt, &mut cfg));
        assert_eq!(fmt.codec, VLC_CODEC_TX3G);
        assert!(fmt.subs.forced);
        assert_eq!(fmt.priority, ES_PRIORITY_SELECTABLE_MIN + 1);
        assert_eq!(fmt.description.as_deref(), Some("Forced caption"));
        assert_eq!(fmt.subs.encoding.as_deref(), Some("MAC"));

        // NeroDigital DVD SPU via esds OTI 0xe0 with 64-byte CLUT
        let mut dsi = Vec::with_capacity(64);
        for i in 0..16u32 {
            dsi.extend_from_slice(&(0x1000_0000 + i).to_be_bytes());
        }
        let mp4s = Mp4Box::new(
            fourcc(b'm', b'p', b'4', b's'),
            Mp4BoxData::SampleGeneric(Mp4SampleGenericData::default()),
        )
        .with_children(vec![Mp4Box::new(
            fourcc(b'e', b's', b'd', b's'),
            Mp4BoxData::Esds(Some(Mp4DecoderConfig {
                object_profile_indication: 0xe0,
                stream_type: 0x20,
                avg_bitrate: 0,
                decoder_specific_info: dsi,
            })),
        )]);
        let mut spu_fmt = EsFormat::new(EsCategory::Spu, VLC_CODEC_NONE);
        assert!(setup_spu_es(&mut demux, &track, &mp4s, &mut spu_fmt, &mut cfg));
        assert_eq!(spu_fmt.codec, VLC_CODEC_SPU);
        assert!(spu_fmt.subs.spu.has_palette);
        assert_eq!(spu_fmt.subs.spu.palette[0], 0x1000_0000);
        assert_eq!(spu_fmt.subs.spu.palette[15], 0x1000_000F);
        assert_eq!(spu_fmt.subs.spu.original_frame_width, 720);
        assert_eq!(spu_fmt.subs.spu.original_frame_height, 480);
    }
}
