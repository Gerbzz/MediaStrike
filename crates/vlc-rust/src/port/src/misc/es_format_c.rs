//! Pure-Rust port of `videolan/vlc` `src/misc/es_format.c` (`es_format_t` and `video_format_t` helpers).
//!
//! Upstream source: `videolan/vlc` `src/misc/es_format.c` (~516 LOC).
//! Copyright (C) 2008 VLC authors and VideoLAN
//! Author: Laurent Aimar <fenrir@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (compatible with GPL-2.0-or-later), matching upstream `videolan/vlc`.

use std::fmt;

use crate::prelude::*;

/// Maximum number of entries in a [`VideoPalette`] (`VIDEO_PALETTE_COLORS_MAX`).
pub const VIDEO_PALETTE_COLORS_MAX: usize = 256;

/// Number of CLUT palette entries in [`SubsSpuFormat`] (`VIDEO_PALETTE_CLUT_COUNT`).
pub const VIDEO_PALETTE_CLUT_COUNT: usize = 16;

/// Number of replay-gain slots (`AUDIO_REPLAY_GAIN_MAX`: track=0, album=1).
pub const AUDIO_REPLAY_GAIN_MAX: usize = 2;

/// ES priority constants (`ES_PRIORITY_*`).
pub const ES_PRIORITY_NOT_SELECTABLE: i32 = -2;
pub const ES_PRIORITY_NOT_DEFAULTABLE: i32 = -1;
pub const ES_PRIORITY_SELECTABLE_MIN: i32 = 0;
pub const ES_PRIORITY_MIN: i32 = ES_PRIORITY_NOT_SELECTABLE;

/// Default field of view in degrees (`FIELD_OF_VIEW_DEGREES_DEFAULT`).
pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;

/// Maximum SAR denominator/numerator cap used by `video_format_ScaleCropAr`.
const SAR_REDUCE_MAX: u64 = 65_536;

/// Video palette data (`video_palette_t`).
#[derive(Clone, Eq, PartialEq, Debug)]
pub struct VideoPalette {
    pub entries: usize,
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

/// Picture orientation (`video_orientation_t`).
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
    pub const TRANSPOSED: Self = Self::LeftTop;
    pub const ANTI_TRANSPOSED: Self = Self::RightBottom;
    pub const HFLIPPED: Self = Self::TopRight;
    pub const VFLIPPED: Self = Self::BottomLeft;
    pub const ROTATED_180: Self = Self::BottomRight;
    pub const ROTATED_270: Self = Self::LeftBottom;
    pub const ROTATED_90: Self = Self::RightTop;

    /// Construct from raw numeric value (`0..=7`).
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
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

    /// Mirrors `ORIENT_IS_MIRROR(orient)` (`vlc_parity(orient)`).
    pub const fn is_mirror(self) -> bool {
        ((self as u8).count_ones() & 1) != 0
    }

    /// Mirrors `ORIENT_IS_SWAP(orient)` (`((orient) & 4) != 0`).
    pub const fn is_swap(self) -> bool {
        ((self as u8) & 4) != 0
    }

    /// Mirrors `ORIENT_HFLIP(orient)`.
    pub const fn hflip(self) -> Self {
        match Self::from_u8((self as u8) ^ 1) {
            Some(o) => o,
            None => Self::TopLeft,
        }
    }

    /// Mirrors `ORIENT_VFLIP(orient)`.
    pub const fn vflip(self) -> Self {
        match Self::from_u8((self as u8) ^ 2) {
            Some(o) => o,
            None => Self::TopLeft,
        }
    }

    /// Mirrors `ORIENT_ROTATE_180(orient)`.
    pub const fn rotate_180(self) -> Self {
        match Self::from_u8((self as u8) ^ 3) {
            Some(o) => o,
            None => Self::TopLeft,
        }
    }

    /// Mirrors `orient_to_string[]` from `src/misc/es_format.c`.
    /// Note: upstream `es_format.c` literally maps `ORIENT_ROTATED_180` to `"80"`.
    pub const fn as_vlc_str(self) -> &'static str {
        match self {
            Self::TopLeft => "normal",
            Self::TopRight => "hflip",
            Self::BottomLeft => "vflip",
            Self::BottomRight => "80",
            Self::LeftTop => "transposed",
            Self::LeftBottom => "270",
            Self::RightTop => "90",
            Self::RightBottom => "antitransposed",
        }
    }
}

/// Video transform operation (`video_transform_t`).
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
    /// Converts a [`VideoOrientation`] into its corresponding [`VideoTransform`].
    pub const fn from_orientation(orient: VideoOrientation) -> Self {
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

    /// Converts this transform into its corresponding [`VideoOrientation`].
    pub const fn to_orientation(self) -> VideoOrientation {
        match self {
            Self::Identity => VideoOrientation::TopLeft,
            Self::HFlip => VideoOrientation::TopRight,
            Self::VFlip => VideoOrientation::BottomLeft,
            Self::R180 => VideoOrientation::BottomRight,
            Self::Transpose => VideoOrientation::LeftTop,
            Self::R270 => VideoOrientation::LeftBottom,
            Self::R90 => VideoOrientation::RightTop,
            Self::AntiTranspose => VideoOrientation::RightBottom,
        }
    }

    /// Mirrors `transform_Inverse(transform)`.
    pub const fn inverse(self) -> Self {
        match self {
            Self::R90 => Self::R270,
            Self::R270 => Self::R90,
            other => other,
        }
    }
}

/// Stereoscopic multiview mode (`video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoMultiviewMode {
    #[default]
    Mode2D = 0,
    StereoSbs = 1,
    StereoTb = 2,
    StereoRow = 3,
    StereoCol = 4,
    StereoFrame = 5,
    StereoCheckerboard = 6,
}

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

/// Video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoTransferFunc {
    #[default]
    Undef = 0,
    Linear = 1,
    Srgb = 2,
    Bt470Bg = 3,
    Bt470M = 4,
    Bt709 = 5,
    SmpteSt2084 = 6,
    Smpte240 = 7,
    Hlg = 8,
}

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoColorSpace {
    #[default]
    Undef = 0,
    Bt601 = 1,
    Bt709 = 2,
    Bt2020 = 3,
}

/// Video chroma sample location (`video_chroma_location_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum VideoChromaLocation {
    #[default]
    Undef = 0,
    Left = 1,
    Center = 2,
    TopLeft = 3,
    TopCenter = 4,
    BottomLeft = 5,
    BottomCenter = 6,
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

/// Viewpoint pose (`vlc_viewpoint_t`).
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
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }
}

/// SMPTE ST 2086 mastering display color volume.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MasteringDisplayVolume {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub max_luminance: u32,
    pub min_luminance: u32,
}

/// CTA-861.3 content light level.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ContentLightLevel {
    pub max_cll: u16,
    pub max_fall: u16,
}

/// Dolby Vision configuration metadata.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DolbyVisionInfo {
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
    pub palette: Option<Box<VideoPalette>>,
    pub orientation: VideoOrientation,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub chroma_location: VideoChromaLocation,
    pub multiview_mode: VideoMultiviewMode,
    pub multiview_right_eye_first: bool,
    pub projection_mode: VideoProjectionMode,
    pub pose: VlcViewpoint,
    pub mastering: MasteringDisplayVolume,
    pub lighting: ContentLightLevel,
    pub dovi: DolbyVisionInfo,
    pub cubemap_padding: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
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
            orientation: VideoOrientation::NORMAL,
            primaries: VideoColorPrimaries::Undef,
            transfer: VideoTransferFunc::Undef,
            space: VideoColorSpace::Undef,
            color_range: VideoColorRange::Undef,
            chroma_location: VideoChromaLocation::Undef,
            multiview_mode: VideoMultiviewMode::Mode2D,
            multiview_right_eye_first: false,
            projection_mode: VideoProjectionMode::Rectangular,
            pose: VlcViewpoint::default(),
            mastering: MasteringDisplayVolume::default(),
            lighting: ContentLightLevel::default(),
            dovi: DolbyVisionInfo::default(),
            cubemap_padding: 0,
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

/// Audio format description (`audio_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u16,
    pub chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bitspersample: u32,
    pub blockalign: u32,
    pub channels: u8,
}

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

/// SPU-specific subtitle format parameters.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubsSpuFormat {
    pub original_frame_width: u32,
    pub original_frame_height: u32,
    pub palette: [u32; VIDEO_PALETTE_CLUT_COUNT],
    pub has_palette: bool,
}

impl Default for SubsSpuFormat {
    fn default() -> Self {
        Self {
            original_frame_width: 0,
            original_frame_height: 0,
            palette: [0u32; VIDEO_PALETTE_CLUT_COUNT],
            has_palette: false,
        }
    }
}

/// Subtitles format description (`subs_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubsFormat {
    pub encoding: Option<String>,
    pub spu: SubsSpuFormat,
    pub dvb_id: i32,
    pub teletext_magazine: u8,
    pub teletext_page: u8,
    pub cc_channel: u8,
    pub cc_reorder_depth: i32,
    pub forced: bool,
}

impl Default for SubsFormat {
    fn default() -> Self {
        Self {
            encoding: None,
            spu: SubsSpuFormat::default(),
            dvb_id: 0,
            teletext_magazine: 0,
            teletext_page: 0,
            cc_channel: 0,
            cc_reorder_depth: 0,
            forced: false,
        }
    }
}

/// Extra ES language metadata (`extra_languages_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ExtraLanguage {
    pub language: Option<String>,
    pub description: Option<String>,
}

/// Elementary stream format description (`es_format_t`).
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
    pub extra_languages: Vec<ExtraLanguage>,
    pub audio: AudioFormat,
    pub audio_replay_gain: AudioReplayGain,
    pub video: VideoFormat,
    pub subs: SubsFormat,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub packetized: bool,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        let mut fmt = Self {
            cat: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            original_fourcc: VlcFourcc::default(),
            id: -1,
            group: 0,
            priority: ES_PRIORITY_SELECTABLE_MIN,
            language: None,
            description: None,
            extra_languages: Vec::new(),
            audio: AudioFormat::default(),
            audio_replay_gain: AudioReplayGain::default(),
            video: VideoFormat::default(),
            subs: SubsFormat::default(),
            bitrate: 0,
            profile: -1,
            level: -1,
            packetized: true,
            extra: Vec::new(),
        };
        video_format_init(&mut fmt.video, VlcFourcc::default());
        fmt
    }
}

/// Sink for diagnostic debug output (`struct vlc_logger` / `vlc_debug` / `msg_Dbg`).
pub trait VlcLogSink {
    fn debug(&mut self, msg: &str);
}

impl VlcLogSink for Vec<String> {
    fn debug(&mut self, msg: &str) {
        self.push(msg.to_owned());
    }
}

/// Formats a [`VlcFourcc`] as a 4-character string matching `%4.4s` in C diagnostics.
fn format_fourcc_4s(fourcc: VlcFourcc) -> String {
    let bytes = fourcc.to_bytes();
    let mut out = String::with_capacity(4);
    for b in bytes {
        if b == 0 {
            break;
        }
        out.push(if b.is_ascii_graphic() || b == b' ' {
            b as char
        } else {
            '?'
        });
    }
    out
}

/// Reduces rational fraction `nom / den` to terms fitting within `max` (`vlc_ureduce`).
///
/// Mirrors `vlc_ureduce` from `src/extras/libc.c`. Returns `(num, den, exact)`.
pub fn vlc_ureduce(mut nom: u64, mut den: u64, max: u64) -> (u32, u32, bool) {
    if den == 0 {
        return (0, 1, true);
    }

    let mut gcd = nom;
    let mut b = den;
    while b != 0 {
        let r = gcd % b;
        gcd = b;
        b = r;
    }
    nom /= gcd;
    den /= gcd;

    let max = if max == 0 || max > u32::MAX as u64 {
        u32::MAX as u64
    } else {
        max
    };

    let mut exact = true;
    if nom > max || den > max {
        let mut a0_num: u64 = 0;
        let mut a0_den: u64 = 1;
        let mut a1_num: u64 = 1;
        let mut a1_den: u64 = 0;
        exact = false;

        loop {
            let x = nom / den;
            if x > max {
                break;
            }
            let a2n = (x as u128) * (a1_num as u128) + (a0_num as u128);
            let a2d = (x as u128) * (a1_den as u128) + (a0_den as u128);
            if a2n > max as u128 || a2d > max as u128 {
                break;
            }

            nom %= den;
            a0_num = a1_num;
            a0_den = a1_den;
            a1_num = a2n as u64;
            a1_den = a2d as u64;

            if nom == 0 {
                break;
            }
            std::mem::swap(&mut nom, &mut den);
        }

        nom = a1_num;
        den = a1_den;

        if den == 0 {
            nom = max;
            den = 1;
        }
    }

    (nom as u32, den as u32, exact)
}

/// Canonicalizes common FourCC aliases (`vlc_fourcc_GetCodec`), returning `fourcc` when unknown.
pub fn vlc_fourcc_get_codec(cat: EsCategory, fourcc: VlcFourcc) -> VlcFourcc {
    if fourcc.0 == 0 {
        return fourcc;
    }
    let bytes = fourcc.to_bytes();
    let mapped = match cat {
        EsCategory::Video => match &bytes {
            b"IYUV" | b"i420" => Some(*b"I420"),
            b"yv12" => Some(*b"YV12"),
            b"avc1" | b"AVC1" | b"H264" | b"x264" | b"X264" => Some(*b"h264"),
            b"hvc1" | b"hev1" | b"HEVC" | b"H265" => Some(*b"hevc"),
            b"DIVX" | b"DX50" | b"XVID" | b"MP4V" => Some(*b"mp4v"),
            b"MP2V" | b"mpg2" => Some(*b"mpgv"),
            b"VP80" => Some(*b"VP80"),
            b"VP90" => Some(*b"VP90"),
            b"av01" => Some(*b"av01"),
            _ => None,
        },
        EsCategory::Audio => match &bytes {
            b"MP4A" | b"mp4a" => Some(*b"mp4a"),
            b"ac-3" | b"AC-3" => Some(*b"a52 "),
            b"ec-3" | b"EC-3" => Some(*b"eac3"),
            b".mp3" | b"MP3 " => Some(*b"mp3 "),
            b"fLaC" | b"FLAC" => Some(*b"flac"),
            _ => None,
        },
        EsCategory::Spu => match &bytes {
            b"tx3g" => Some(*b"tx3g"),
            b"subt" => Some(*b"subt"),
            _ => None,
        },
        EsCategory::Unknown | EsCategory::Data => None,
    };

    match mapped {
        Some(m) => VlcFourcc::from_bytes(m),
        None => fourcc,
    }
}

/// Initializes a [`VideoFormat`] structure with chroma `chroma` (`video_format_Init`).
pub fn video_format_init(fmt: &mut VideoFormat, chroma: VlcFourcc) {
    *fmt = VideoFormat::default();
    fmt.chroma = chroma;
    fmt.pose = VlcViewpoint::default();
}

/// Copies a [`VideoFormat`] including a deep clone of any palette (`video_format_Copy`).
pub fn video_format_copy(dst: &mut VideoFormat, src: &VideoFormat) {
    *dst = src.clone();
}

/// Checks whether two video formats share the same chroma (`video_format_IsSameChroma`).
pub fn video_format_is_same_chroma(f1: &VideoFormat, f2: &VideoFormat) -> bool {
    f1.chroma == f2.chroma
}

/// Populates a [`VideoFormat`] from dimensions and SAR (`video_format_Setup`).
pub fn video_format_setup(
    fmt: &mut VideoFormat,
    chroma: VlcFourcc,
    width: u32,
    height: u32,
    visible_width: u32,
    visible_height: u32,
    sar_num: u32,
    sar_den: u32,
) {
    fmt.chroma = vlc_fourcc_get_codec(EsCategory::Video, chroma);
    fmt.width = width;
    fmt.visible_width = visible_width;
    fmt.height = height;
    fmt.visible_height = visible_height;
    fmt.x_offset = 0;
    fmt.y_offset = 0;
    fmt.orientation = VideoOrientation::NORMAL;
    let (num, den, _) = vlc_ureduce(sar_num as u64, sar_den as u64, 0);
    fmt.sar_num = num;
    fmt.sar_den = den;
}

/// Copies crop properties (`x_offset`, `y_offset`, `visible_width`, `visible_height`)
/// from `src` to `dst` (`video_format_CopyCrop`).
pub fn video_format_copy_crop(dst: &mut VideoFormat, src: &VideoFormat) {
    dst.x_offset = src.x_offset;
    dst.y_offset = src.y_offset;
    dst.visible_width = src.visible_width;
    dst.visible_height = src.visible_height;
}

/// Scales crop and updates SAR when scaling from `src` to `dst` (`video_format_ScaleCropAr`).
pub fn video_format_scale_crop_ar(dst: &mut VideoFormat, src: &VideoFormat) {
    if src.width == 0 || src.height == 0 {
        return;
    }

    dst.x_offset = ((src.x_offset as u64 * dst.width as u64) / src.width as u64) as u32;
    dst.y_offset = ((src.y_offset as u64 * dst.height as u64) / src.height as u64) as u32;
    dst.visible_width =
        ((src.visible_width as u64 * dst.width as u64) / src.width as u64) as u32;
    dst.visible_height =
        ((src.visible_height as u64 * dst.height as u64) / src.height as u64) as u32;

    let (num1, den1, _) = vlc_ureduce(
        dst.sar_num as u64 * src.width as u64,
        dst.sar_den as u64 * dst.width as u64,
        SAR_REDUCE_MAX,
    );
    let (num2, den2, _) = vlc_ureduce(
        num1 as u64 * dst.height as u64,
        den1 as u64 * src.height as u64,
        SAR_REDUCE_MAX,
    );
    dst.sar_num = num2;
    dst.sar_den = den2;
}

/// Simplifies a transform into `(angle_degrees, hflip)` (`transform_GetBasicOps`).
fn transform_get_basic_ops(transform: VideoTransform) -> (u32, bool) {
    let hflip = transform.to_orientation().is_mirror();
    let angle = match transform {
        VideoTransform::R90 | VideoTransform::Transpose => 90,
        VideoTransform::R180 | VideoTransform::VFlip => 180,
        VideoTransform::R270 | VideoTransform::AntiTranspose => 270,
        VideoTransform::HFlip | VideoTransform::Identity => 0,
    };
    (angle, hflip)
}

/// Reconstructs a [`VideoTransform`] from `(angle_degrees, hflip)` (`transform_FromBasicOps`).
fn transform_from_basic_ops(angle: u32, hflip: bool) -> VideoTransform {
    match angle {
        90 => {
            if hflip {
                VideoTransform::Transpose
            } else {
                VideoTransform::R90
            }
        }
        180 => {
            if hflip {
                VideoTransform::VFlip
            } else {
                VideoTransform::R180
            }
        }
        270 => {
            if hflip {
                VideoTransform::AntiTranspose
            } else {
                VideoTransform::R270
            }
        }
        _ => {
            if hflip {
                VideoTransform::HFlip
            } else {
                VideoTransform::Identity
            }
        }
    }
}

/// Returns the transform operation required to turn `src` into `dst` (`video_format_GetTransform`).
pub fn video_format_get_transform(
    src: VideoOrientation,
    dst: VideoOrientation,
) -> VideoTransform {
    let (angle1, hflip1) = transform_get_basic_ops(VideoTransform::from_orientation(src));
    let (angle2, hflip2) =
        transform_get_basic_ops(VideoTransform::from_orientation(dst).inverse());

    let angle = (angle1 + angle2) % 360;
    let hflip = hflip1 ^ hflip2;

    transform_from_basic_ops(angle, hflip)
}

/// Applies `transform` to `fmt`, swapping dimensions and SAR when orientation parity changes
/// (`video_format_TransformBy`).
pub fn video_format_transform_by(fmt: &mut VideoFormat, transform: VideoTransform) {
    let (angle1, hflip1) = transform_get_basic_ops(transform);
    let (angle2, hflip2) =
        transform_get_basic_ops(VideoTransform::from_orientation(fmt.orientation));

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

    if fmt.orientation.is_swap() != dst_orient.is_swap() {
        std::mem::swap(&mut fmt.width, &mut fmt.height);
        std::mem::swap(&mut fmt.visible_width, &mut fmt.visible_height);
        std::mem::swap(&mut fmt.x_offset, &mut fmt.y_offset);
        std::mem::swap(&mut fmt.sar_num, &mut fmt.sar_den);
    }

    fmt.orientation = dst_orient;
}

/// Transforms `fmt` so its orientation becomes `dst_orientation` (`video_format_TransformTo`).
pub fn video_format_transform_to(fmt: &mut VideoFormat, dst_orientation: VideoOrientation) {
    let transform = video_format_get_transform(fmt.orientation, dst_orientation);
    video_format_transform_by(fmt, transform);
}

/// Normalizes `input` orientation to `VideoOrientation::NORMAL` into `out` (`video_format_ApplyRotation`).
pub fn video_format_apply_rotation(out: &mut VideoFormat, input: &VideoFormat) {
    *out = input.clone();
    video_format_transform_to(out, VideoOrientation::NORMAL);
}

/// Checks whether two video formats have equivalent geometry, chroma, SAR, orientation, and
/// multiview mode (`video_format_IsSimilar`).
pub fn video_format_is_similar(f1: &VideoFormat, f2: &VideoFormat) -> bool {
    if !video_format_is_same_chroma(f1, f2) {
        return false;
    }
    if f1.width != f2.width
        || f1.height != f2.height
        || f1.visible_width != f2.visible_width
        || f1.visible_height != f2.visible_height
        || f1.x_offset != f2.x_offset
        || f1.y_offset != f2.y_offset
    {
        return false;
    }
    if (f1.sar_num as u64) * (f2.sar_den as u64) != (f2.sar_num as u64) * (f1.sar_den as u64) {
        return false;
    }
    if f1.orientation != f2.orientation {
        return false;
    }
    if f1.multiview_mode != f2.multiview_mode {
        return false;
    }
    true
}

/// Logs field differences checked by [`video_format_is_similar`] (`video_format_LogDifferences`).
pub fn video_format_log_differences(
    log: &mut impl VlcLogSink,
    name_a: &str,
    a: &VideoFormat,
    name_b: &str,
    b: &VideoFormat,
) {
    if a.chroma != b.chroma {
        log.debug(&format!(
            "'{name_a}/{name_b}' i_chroma {} / {}",
            format_fourcc_4s(a.chroma),
            format_fourcc_4s(b.chroma)
        ));
    }
    if a.width != b.width {
        log.debug(&format!(
            "'{name_a}/{name_b}' i_width {} / {}",
            a.width, b.width
        ));
    }
    if a.height != b.height {
        log.debug(&format!(
            "'{name_a}/{name_b}' i_height {} / {}",
            a.height, b.height
        ));
    }
    if a.visible_width != b.visible_width {
        log.debug(&format!(
            "'{name_a}/{name_b}' i_visible_width {} / {}",
            a.visible_width, b.visible_width
        ));
    }
    if a.visible_height != b.visible_height {
        log.debug(&format!(
            "'{name_a}/{name_b}' i_visible_height {} / {}",
            a.visible_height, b.visible_height
        ));
    }
    if a.x_offset != b.x_offset {
        log.debug(&format!(
            "'{name_a}/{name_b}' i_x_offset {} / {}",
            a.x_offset, b.x_offset
        ));
    }
    if a.y_offset != b.y_offset {
        log.debug(&format!(
            "'{name_a}/{name_b}' i_y_offset {} / {}",
            a.y_offset, b.y_offset
        ));
    }
    if (a.sar_num as u64) * (b.sar_den as u64) != (b.sar_num as u64) * (a.sar_den as u64) {
        log.debug(&format!(
            "'{name_a}/{name_b}' SAR {}/{} / {}/{}",
            a.sar_den, a.sar_num, b.sar_den, b.sar_num
        ));
    }
    if a.orientation != b.orientation {
        log.debug(&format!(
            "'{name_a}/{name_b}' orientation {} / {}",
            a.orientation as u8, b.orientation as u8
        ));
    }
    if a.multiview_mode != b.multiview_mode {
        log.debug(&format!(
            "'{name_a}/{name_b}' multiview_mode {} / {}",
            a.multiview_mode as u32, b.multiview_mode as u32
        ));
    }
}

/// Logs a human-readable summary of a [`VideoFormat`] (`video_format_Print`).
pub fn video_format_print(log: &mut impl VlcLogSink, text: &str, fmt: &VideoFormat) {
    let orient = fmt.orientation.as_vlc_str();
    log.debug(&format!(
        "{text} sz {}x{}, of ({},{}), vsz {}x{}, 4cc {}, sar {}:{}, orient: {orient}",
        fmt.width,
        fmt.height,
        fmt.x_offset,
        fmt.y_offset,
        fmt.visible_width,
        fmt.visible_height,
        format_fourcc_4s(fmt.chroma),
        fmt.sar_num,
        fmt.sar_den
    ));
}

/// Initializes an [`EsFormat`] structure for the given category and codec (`es_format_Init`).
pub fn es_format_init(fmt: &mut EsFormat, cat: EsCategory, codec: VlcFourcc) {
    *fmt = EsFormat::default();
    fmt.cat = cat;
    fmt.codec = codec;
    fmt.profile = -1;
    fmt.level = -1;
    fmt.id = -1;
    fmt.priority = ES_PRIORITY_SELECTABLE_MIN;
    fmt.language = None;
    fmt.description = None;
    fmt.extra_languages.clear();

    if fmt.cat == EsCategory::Video {
        video_format_init(&mut fmt.video, VlcFourcc::default());
    }

    fmt.packetized = true;
    fmt.extra.clear();
}

/// Initializes a video [`EsFormat`] from an existing [`VideoFormat`] (`es_format_InitFromVideo`).
pub fn es_format_init_from_video(es: &mut EsFormat, fmt: &VideoFormat) {
    es_format_init(es, EsCategory::Video, fmt.chroma);
    video_format_copy(&mut es.video, fmt);
}

/// Deep-copies an [`EsFormat`] (`es_format_Copy`).
pub fn es_format_copy(dst: &mut EsFormat, src: &EsFormat) -> VlcResult<()> {
    *dst = src.clone();
    Ok(())
}

/// Releases all owned buffers/strings in an [`EsFormat`] and resets it to `Unknown`
/// (`es_format_Clean`). Safe to call repeatedly.
pub fn es_format_clean(fmt: &mut EsFormat) {
    fmt.language = None;
    fmt.description = None;
    fmt.extra.clear();
    if fmt.cat == EsCategory::Video {
        fmt.video = VideoFormat::default();
    }
    if fmt.cat == EsCategory::Spu {
        fmt.subs.encoding = None;
    }
    fmt.extra_languages.clear();
    es_format_init(fmt, EsCategory::Unknown, VlcFourcc::default());
}

/// Checks whether two [`EsFormat`] values describe the same media format (`es_format_IsSimilar`).
/// Descriptive fields (`language`, `description`, `id`, `bitrate`, etc.) are ignored.
pub fn es_format_is_similar(fmt1: &EsFormat, fmt2: &EsFormat) -> bool {
    if fmt1.cat != fmt2.cat
        || vlc_fourcc_get_codec(fmt1.cat, fmt1.codec)
            != vlc_fourcc_get_codec(fmt2.cat, fmt2.codec)
    {
        return false;
    }

    match fmt1.cat {
        EsCategory::Audio => {
            let a1 = &fmt1.audio;
            let a2 = &fmt2.audio;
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
            if fmt1.profile != fmt2.profile {
                return false;
            }
            true
        }
        EsCategory::Video => {
            if fmt1.profile != fmt2.profile {
                return false;
            }
            let mut v1 = fmt1.video.clone();
            let mut v2 = fmt2.video.clone();
            if v1.chroma.0 == 0 {
                v1.chroma = vlc_fourcc_get_codec(fmt1.cat, fmt1.codec);
            }
            if v2.chroma.0 == 0 {
                v2.chroma = vlc_fourcc_get_codec(fmt2.cat, fmt2.codec);
            }
            video_format_is_similar(&v1, &v2)
        }
        EsCategory::Spu | EsCategory::Unknown | EsCategory::Data => true,
    }
}

/// Logs field differences checked by [`es_format_is_similar`] (`es_format_LogDifferences`).
pub fn es_format_log_differences(
    log: &mut impl VlcLogSink,
    name_a: &str,
    a: &EsFormat,
    name_b: &str,
    b: &EsFormat,
) {
    if a.cat != b.cat {
        log.debug(&format!(
            "'{name_a}/{name_b}' category {:?} / {:?}",
            a.cat, b.cat
        ));
    }
    if a.codec != b.codec {
        let a_codec = vlc_fourcc_get_codec(a.cat, a.codec);
        let b_codec = vlc_fourcc_get_codec(b.cat, b.codec);
        log.debug(&format!(
            "'{name_a}/{name_b}' codec {}({}) / {}({})",
            format_fourcc_4s(a_codec),
            format_fourcc_4s(a.codec),
            format_fourcc_4s(b_codec),
            format_fourcc_4s(b.codec)
        ));
    }

    match a.cat {
        EsCategory::Audio => {
            let aa = &a.audio;
            let ab = &b.audio;
            if aa.format.0 != 0 && ab.format.0 != 0 && aa.format != ab.format {
                log.debug(&format!(
                    "'{name_a}/{name_b}' format {} / {}",
                    aa.format.0, ab.format.0
                ));
            }
            if aa.channel_type != ab.channel_type {
                log.debug(&format!(
                    "'{name_a}/{name_b}' channel_type {} / {}",
                    aa.channel_type as u32, ab.channel_type as u32
                ));
            }
            if aa.rate != ab.rate {
                log.debug(&format!(
                    "'{name_a}/{name_b}' i_rate {} / {}",
                    aa.rate, ab.rate
                ));
            }
            if aa.channels != ab.channels {
                log.debug(&format!(
                    "'{name_a}/{name_b}' i_channels {} / {}",
                    aa.channels, ab.channels
                ));
            }
            if aa.physical_channels != ab.physical_channels {
                log.debug(&format!(
                    "'{name_a}/{name_b}' i_physical_channels {} / {}",
                    aa.physical_channels, ab.physical_channels
                ));
            }
            if aa.chan_mode != ab.chan_mode {
                log.debug(&format!(
                    "'{name_a}/{name_b}' i_chan_mode {} / {}",
                    aa.chan_mode, ab.chan_mode
                ));
            }
            if a.profile != b.profile {
                log.debug(&format!(
                    "'{name_a}/{name_b}' profile {} / {}",
                    a.profile, b.profile
                ));
            }
        }
        EsCategory::Video => {
            if a.profile != b.profile {
                log.debug(&format!(
                    "'{name_a}/{name_b}' profile {} / {}",
                    a.profile, b.profile
                ));
            }
            let mut va = a.video.clone();
            let mut vb = b.video.clone();
            if va.chroma.0 == 0 {
                va.chroma = vlc_fourcc_get_codec(a.cat, a.codec);
            }
            if vb.chroma.0 == 0 {
                vb.chroma = vlc_fourcc_get_codec(b.cat, b.codec);
            }
            video_format_log_differences(log, name_a, &va, name_b, &vb);
        }
        _ => {}
    }
}

/// Formats an [`EsFormat`] summary via `Display` for quick diagnostics.
impl fmt::Display for EsFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "EsFormat(cat={:?}, codec={}, id={}, profile={}, level={})",
            self.cat, self.codec, self.id, self.profile, self.level
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_video_format_setup_and_scale_crop_ar() {
        let mut src = VideoFormat::default();
        video_format_setup(
            &mut src,
            VlcFourcc::from_bytes(*b"IYUV"),
            1920,
            1080,
            1920,
            1080,
            4,
            4,
        );
        assert_eq!(src.chroma, VlcFourcc::from_bytes(*b"I420"));
        assert_eq!(src.sar_num, 1);
        assert_eq!(src.sar_den, 1);
        assert_eq!(src.orientation, VideoOrientation::NORMAL);

        src.x_offset = 16;
        src.y_offset = 8;
        src.visible_width = 1888;
        src.visible_height = 1064;

        let mut dst = VideoFormat::default();
        video_format_setup(
            &mut dst,
            VlcFourcc::from_bytes(*b"I420"),
            960,
            540,
            960,
            540,
            1,
            1,
        );
        video_format_scale_crop_ar(&mut dst, &src);

        assert_eq!(dst.x_offset, 8);
        assert_eq!(dst.y_offset, 4);
        assert_eq!(dst.visible_width, 944);
        assert_eq!(dst.visible_height, 532);
        assert_eq!(dst.sar_num, 1);
        assert_eq!(dst.sar_den, 1);

        let mut zero_src = VideoFormat::default();
        video_format_copy_crop(&mut zero_src, &src);
        assert_eq!(zero_src.visible_width, 1888);
        video_format_scale_crop_ar(&mut dst, &zero_src);
        assert_eq!(dst.visible_width, 944);
    }

    #[test]
    fn test_video_format_transforms_and_rotation() {
        let mut fmt = VideoFormat::default();
        video_format_setup(
            &mut fmt,
            VlcFourcc::from_bytes(*b"I420"),
            1920,
            1080,
            1900,
            1060,
            4,
            3,
        );
        fmt.x_offset = 10;
        fmt.y_offset = 20;
        fmt.orientation = VideoOrientation::ROTATED_90;

        let xform = video_format_get_transform(fmt.orientation, VideoOrientation::NORMAL);
        assert_eq!(xform, VideoTransform::R90);

        let mut rotated = VideoFormat::default();
        video_format_apply_rotation(&mut rotated, &fmt);
        assert_eq!(rotated.orientation, VideoOrientation::NORMAL);
        assert_eq!(rotated.width, 1080);
        assert_eq!(rotated.height, 1920);
        assert_eq!(rotated.visible_width, 1060);
        assert_eq!(rotated.visible_height, 1900);
        assert_eq!(rotated.x_offset, 20);
        assert_eq!(rotated.y_offset, 10);
        assert_eq!(rotated.sar_num, 3);
        assert_eq!(rotated.sar_den, 4);

        video_format_transform_by(&mut rotated, VideoTransform::HFlip);
        assert_eq!(rotated.orientation, VideoOrientation::HFLIPPED);
        assert_eq!(rotated.width, 1080);
        video_format_transform_to(&mut rotated, VideoOrientation::TRANSPOSED);
        assert_eq!(rotated.orientation, VideoOrientation::TRANSPOSED);
        assert_eq!(rotated.width, 1920);
        assert_eq!(rotated.height, 1080);
    }

    #[test]
    fn test_video_format_similarity_and_logging() {
        let mut a = VideoFormat::default();
        let mut b = VideoFormat::default();
        video_format_setup(
            &mut a,
            VlcFourcc::from_bytes(*b"NV12"),
            1280,
            720,
            1280,
            720,
            4,
            3,
        );
        video_format_setup(
            &mut b,
            VlcFourcc::from_bytes(*b"NV12"),
            1280,
            720,
            1280,
            720,
            8,
            6,
        );
        assert!(video_format_is_similar(&a, &b));

        b.sar_num = 16;
        b.sar_den = 9;
        b.multiview_mode = VideoMultiviewMode::StereoSbs;
        assert!(!video_format_is_similar(&a, &b));

        let mut logs = Vec::new();
        video_format_log_differences(&mut logs, "in", &a, "out", &b);
        assert_eq!(logs.len(), 2);
        assert!(logs[0].contains("SAR 3/4 / 9/16"));
        assert!(logs[1].contains("multiview_mode 0 / 1"));

        logs.clear();
        video_format_print(&mut logs, "vout", &a);
        assert_eq!(logs.len(), 1);
        assert!(logs[0].contains("vout sz 1280x720, of (0,0), vsz 1280x720, 4cc NV12, sar 4:3, orient: normal"));
    }

    #[test]
    fn test_es_format_lifecycle_and_copy() {
        let mut vfmt = VideoFormat::default();
        video_format_setup(
            &mut vfmt,
            VlcFourcc::from_bytes(*b"RGBA"),
            64,
            64,
            64,
            64,
            1,
            1,
        );
        let mut pal = Box::new(VideoPalette::default());
        pal.entries = 2;
        pal.palette[0] = [255, 0, 0, 255];
        vfmt.palette = Some(pal);

        let mut src = EsFormat::default();
        es_format_init_from_video(&mut src, &vfmt);
        src.language = Some("eng".to_owned());
        src.description = Some("Main".to_owned());
        src.extra = vec![1, 2, 3, 4];
        src.extra_languages.push(ExtraLanguage {
            language: Some("fra".to_owned()),
            description: Some("Secondaire".to_owned()),
        });

        let mut dst = EsFormat::default();
        assert!(es_format_copy(&mut dst, &src).is_ok());
        assert_eq!(dst, src);

        es_format_clean(&mut dst);
        es_format_clean(&mut dst);
        assert_eq!(dst.cat, EsCategory::Unknown);
        assert_eq!(dst.id, -1);
        assert_eq!(dst.priority, ES_PRIORITY_SELECTABLE_MIN);
        assert!(dst.language.is_none());
        assert!(dst.extra.is_empty());
        assert!(dst.extra_languages.is_empty());
    }

    #[test]
    fn test_es_format_similarity_and_log_differences() {
        let mut a1 = EsFormat::default();
        es_format_init(&mut a1, EsCategory::Audio, VlcFourcc::from_bytes(*b"MP4A"));
        a1.audio.rate = 48_000;
        a1.audio.channels = 2;
        a1.profile = 1;

        let mut a2 = EsFormat::default();
        es_format_init(&mut a2, EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        a2.audio.rate = 48_000;
        a2.audio.channels = 2;
        a2.profile = 1;
        a2.language = Some("jpn".to_owned());
        assert!(es_format_is_similar(&a1, &a2));

        a2.audio.rate = 44_100;
        assert!(!es_format_is_similar(&a1, &a2));

        let mut logs = Vec::new();
        es_format_log_differences(&mut logs, "a1", &a1, "a2", &a2);
        assert!(logs.iter().any(|l| l.contains("i_rate 48000 / 44100")));

        let mut v1 = EsFormat::default();
        es_format_init(&mut v1, EsCategory::Video, VlcFourcc::from_bytes(*b"avc1"));
        v1.video.width = 1920;
        v1.video.height = 1080;

        let mut v2 = EsFormat::default();
        es_format_init(&mut v2, EsCategory::Video, VlcFourcc::from_bytes(*b"H264"));
        v2.video.width = 1920;
        v2.video.height = 1080;
        assert!(es_format_is_similar(&v1, &v2));
    }
}
