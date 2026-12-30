//! Pure-Rust port of VLC `modules/codec/vpx.c` (libvpx VP8/VP9 decoder & encoder).
//!
//! Upstream source: `videolan/vlc` `modules/codec/vpx.c`
//! Copyright (C) 2013 Rafaël Carré
//! Authors: Rafaël Carré <funman@videolanorg>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::fmt;

use crate::prelude::*;

/// Module capability / descriptor metadata matching `vlc_module_begin ()` in `vpx.c`.
pub const MODULE_SHORTNAME: &str = "vpx";
pub const DECODER_DESCRIPTION: &str = "WebM video decoder";
pub const DECODER_CAPABILITY: &str = "video decoder";
pub const DECODER_SCORE: i32 = 60;
pub const VIDEO_ENCODER_DESCRIPTION: &str = "WebM video encoder";
pub const VIDEO_ENCODER_CAPABILITY: &str = "video encoder";
pub const VIDEO_ENCODER_SCORE: i32 = 60;
pub const IMAGE_ENCODER_DESCRIPTION: &str = "WebP image encoder";
pub const IMAGE_ENCODER_CAPABILITY: &str = "image encoder";
pub const IMAGE_ENCODER_SCORE: i32 = 60;

/// Option names and help texts from `vpx.c`.
pub const CFG_VPX_THREADS: &str = "vpx-threads";
pub const THREADS_TEXT: &str = "Threads";
pub const THREADS_LONGTEXT: &str = "Number of threads used for decoding, 0 meaning auto";

pub const ENC_CFG_PREFIX: &str = "sout-vpx-";
pub const CFG_QUALITY_MODE: &str = "sout-vpx-quality-mode";
pub const SOUT_OPTIONS: [&str; 1] = ["quality-mode"];
pub const QUALITY_MODE_TEXT: &str = "Quality mode";
pub const QUALITY_MODE_LONGTEXT: &str = "Quality setting which will determine max encoding time.";

/// libvpx deadline constants (`vpx/vpx_encoder.h`).
pub const VPX_DL_REALTIME: u64 = 1;
pub const VPX_DL_GOOD_QUALITY: u64 = 1_000_000;
pub const VPX_DL_BEST_QUALITY: u64 = 0;

pub const QUALITY_VALUES: [u64; 3] = [
    VPX_DL_GOOD_QUALITY,
    VPX_DL_REALTIME,
    VPX_DL_BEST_QUALITY,
];
pub const QUALITY_DESC: [&str; 3] = ["Good", "Realtime", "Best"];

/// Maximum thread caps used in `OpenDecoder` (`__MIN(i_thread_count, 16)`)
/// and `OpenEncoder` (`__MIN(vlc_GetCPUCount(), 4)`).
pub const MAX_DECODER_THREADS: u32 = 16;
pub const MAX_ENCODER_THREADS: u32 = 4;

/// VLC codec and planar chroma FourCC constants (`include/vlc_fourcc.h`).
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
pub const VLC_CODEC_VP8ALPHA_ES: VlcFourcc = VlcFourcc::from_bytes(*b"VP8a");
pub const VLC_CODEC_VP9: VlcFourcc = VlcFourcc::from_bytes(*b"VP90");
pub const VLC_CODEC_VP9ALPHA_ES: VlcFourcc = VlcFourcc::from_bytes(*b"VP9a");
pub const VLC_CODEC_WEBP: VlcFourcc = VlcFourcc::from_bytes(*b"WEBP");

pub const VLC_CODEC_GBR_PLANAR: VlcFourcc = VlcFourcc::from_bytes(*b"GBR8");
pub const VLC_CODEC_GBR_PLANAR_10L: VlcFourcc = VlcFourcc::from_bytes(*b"GBAL");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I440: VlcFourcc = VlcFourcc::from_bytes(*b"I440");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I420_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I0CL");
pub const VLC_CODEC_I422_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I2CL");
pub const VLC_CODEC_I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");

/// Block/frame flags matching `include/vlc_frame.h`.
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Packet keyframe flag matching `VPX_FRAME_IS_KEY`.
pub const VPX_FRAME_IS_KEY: u32 = 0x1;

/// Alpha extradata flag bit checked by `es_format_HasVpxAlpha` in `vlc_es.h`.
pub const VPX_ALPHA_EXTRADATA_FLAG: i32 = 0x1000;

/// WebP simple lossy RIFF header size (`sizeof(webp_simple_lossy_header)` = 20 bytes).
pub const WEBP_SIMPLE_LOSSY_HEADER_SIZE: usize = 20;

/// Static template for `webp_simple_lossy_header[5]` in `vpx.c`.
pub const WEBP_SIMPLE_LOSSY_HEADER: [u32; 5] = [
    VlcFourcc::from_bytes(*b"RIFF").0,
    0,
    VlcFourcc::from_bytes(*b"WEBP").0,
    VlcFourcc::from_bytes(*b"VP8 ").0,
    0,
];

/// libvpx error codes (`vpx_codec_err_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum VpxCodecErr {
    Ok = 0,
    Error = 1,
    MemError = 2,
    AbiMismatch = 3,
    Incapable = 4,
    UnsupBitstream = 5,
    UnsupFeature = 6,
    CorruptFrame = 7,
    InvalidParam = 8,
    ListEnd = 9,
}

impl fmt::Display for VpxCodecErr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Ok => "Success",
            Self::Error => "Unspecified internal error",
            Self::MemError => "Memory allocation error",
            Self::AbiMismatch => "ABI version mismatch",
            Self::Incapable => "Codec does not implement requested capability",
            Self::UnsupBitstream => "Bitstream not supported by this decoder",
            Self::UnsupFeature => "Bitstream required feature not supported by this decoder",
            Self::CorruptFrame => "Corrupt frame detected",
            Self::InvalidParam => "Invalid parameter",
            Self::ListEnd => "End of iterated list",
        };
        f.write_str(s)
    }
}

/// VLC decoder status (`VLCDEC_SUCCESS`, `VLCDEC_ECRITICAL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecodeStatus {
    Success,
    Critical,
}

/// libvpx image pixel formats (`enum vpx_img_fmt`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VpxImgFmt {
    #[default]
    None,
    I420,
    I422,
    I444,
    I440,
    Yv12,
    I42016,
    I42216,
    I44416,
    I44016,
}

impl VpxImgFmt {
    /// Returns the number of planar buffers (3 for YUV/YV12 planar formats).
    pub const fn plane_count(self) -> usize {
        match self {
            Self::None => 0,
            Self::I420
            | Self::I422
            | Self::I444
            | Self::I440
            | Self::Yv12
            | Self::I42016
            | Self::I42216
            | Self::I44416
            | Self::I44016 => 3,
        }
    }

    /// Returns whether chroma planes are subsampled horizontally.
    pub const fn chroma_shift_x(self) -> u32 {
        match self {
            Self::I420 | Self::Yv12 | Self::I422 | Self::I42016 | Self::I42216 => 1,
            _ => 0,
        }
    }

    /// Returns whether chroma planes are subsampled vertically.
    pub const fn chroma_shift_y(self) -> u32 {
        match self {
            Self::I420 | Self::Yv12 | Self::I440 | Self::I42016 | Self::I44016 => 1,
            _ => 0,
        }
    }

    /// Returns bytes per sample (1 for 8-bit, 2 for 16-bit containers).
    pub const fn bytes_per_sample(self) -> usize {
        match self {
            Self::I42016 | Self::I42216 | Self::I44416 | Self::I44016 => 2,
            Self::None => 0,
            _ => 1,
        }
    }
}

/// libvpx color spaces (`enum vpx_color_space`), ordered to index `VPX_COLOR_MAPPING_TABLE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum VpxColorSpace {
    #[default]
    Unknown = 0,
    Bt601 = 1,
    Bt709 = 2,
    Smpte170 = 3,
    Smpte240 = 4,
    Bt2020 = 5,
    Reserved = 6,
    Srgb = 7,
}

/// libvpx color range (`enum vpx_color_range`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VpxColorRange {
    #[default]
    StudioRange = 0,
    FullRange = 1,
}

/// VLC video color primaries (`video_color_primaries_t`).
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
    pub const SRGB: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt601_525;
    pub const SMPTE_240: Self = Self::Bt601_525;
}

/// VLC video transfer functions (`video_transfer_func_t`).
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

/// VLC video color spaces (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// VLC video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// VLC video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
}

/// VLC video stereoscopic multiview mode (`video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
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

/// VLC viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

/// Color mapping tuple (`struct video_color` in `vpx.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoColor {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
}

/// Mapping from `VpxColorSpace` index to VLC `VideoColor` (`vpx_color_mapping_table`).
pub const VPX_COLOR_MAPPING_TABLE: [VideoColor; 8] = [
    // VPX_CS_UNKNOWN
    VideoColor {
        primaries: VideoColorPrimaries::Undef,
        transfer: VideoTransferFunc::Undef,
        space: VideoColorSpace::Undef,
    },
    // VPX_CS_BT_601
    VideoColor {
        primaries: VideoColorPrimaries::Bt601_525,
        transfer: VideoTransferFunc::Bt709,
        space: VideoColorSpace::Bt601,
    },
    // VPX_CS_BT_709
    VideoColor {
        primaries: VideoColorPrimaries::Bt709,
        transfer: VideoTransferFunc::Bt709,
        space: VideoColorSpace::Bt709,
    },
    // VPX_CS_SMPTE_170
    VideoColor {
        primaries: VideoColorPrimaries::SMPTE_170,
        transfer: VideoTransferFunc::Bt709,
        space: VideoColorSpace::Bt601,
    },
    // VPX_CS_SMPTE_240
    VideoColor {
        primaries: VideoColorPrimaries::SMPTE_240,
        transfer: VideoTransferFunc::Smpte240,
        space: VideoColorSpace::Undef,
    },
    // VPX_CS_BT_2020
    VideoColor {
        primaries: VideoColorPrimaries::Bt2020,
        transfer: VideoTransferFunc::BT2020,
        space: VideoColorSpace::Bt2020,
    },
    // VPX_CS_RESERVED
    VideoColor {
        primaries: VideoColorPrimaries::Undef,
        transfer: VideoTransferFunc::Undef,
        space: VideoColorSpace::Undef,
    },
    // VPX_CS_SRGB
    VideoColor {
        primaries: VideoColorPrimaries::SRGB,
        transfer: VideoTransferFunc::Srgb,
        space: VideoColorSpace::Undef,
    },
];

/// Entry in `chroma_table` mapping libvpx image format + bitdepth + colorspace to VLC FourCC.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaMapping {
    pub chroma: VlcFourcc,
    pub chroma_id: VpxImgFmt,
    pub bitdepth: u8,
    pub cs: VpxColorSpace,
}

/// Exact `chroma_table[]` from `vpx.c` (transfer characteristic-dependent entries first).
pub const CHROMA_TABLE: [ChromaMapping; 14] = [
    ChromaMapping {
        chroma: VLC_CODEC_GBR_PLANAR,
        chroma_id: VpxImgFmt::I444,
        bitdepth: 8,
        cs: VpxColorSpace::Srgb,
    },
    ChromaMapping {
        chroma: VLC_CODEC_GBR_PLANAR_10L,
        chroma_id: VpxImgFmt::I44416,
        bitdepth: 10,
        cs: VpxColorSpace::Srgb,
    },
    ChromaMapping {
        chroma: VLC_CODEC_I420,
        chroma_id: VpxImgFmt::I420,
        bitdepth: 8,
        cs: VpxColorSpace::Unknown,
    },
    ChromaMapping {
        chroma: VLC_CODEC_I422,
        chroma_id: VpxImgFmt::I422,
        bitdepth: 8,
        cs: VpxColorSpace::Unknown,
    },
    ChromaMapping {
        chroma: VLC_CODEC_I444,
        chroma_id: VpxImgFmt::I444,
        bitdepth: 8,
        cs: VpxColorSpace::Unknown,
    },
    ChromaMapping {
        chroma: VLC_CODEC_I440,
        chroma_id: VpxImgFmt::I440,
        bitdepth: 8,
        cs: VpxColorSpace::Unknown,
    },
    ChromaMapping {
        chroma: VLC_CODEC_YV12,
        chroma_id: VpxImgFmt::Yv12,
        bitdepth: 8,
        cs: VpxColorSpace::Unknown,
    },
    ChromaMapping {
        chroma: VLC_CODEC_I420_10L,
        chroma_id: VpxImgFmt::I42016,
        bitdepth: 10,
        cs: VpxColorSpace::Unknown,
    },
    ChromaMapping {
        chroma: VLC_CODEC_I422_10L,
        chroma_id: VpxImgFmt::I42216,
        bitdepth: 10,
        cs: VpxColorSpace::Unknown,
    },
    ChromaMapping {
        chroma: VLC_CODEC_I444_10L,
        chroma_id: VpxImgFmt::I44416,
        bitdepth: 10,
        cs: VpxColorSpace::Unknown,
    },
    ChromaMapping {
        chroma: VLC_CODEC_I420_12L,
        chroma_id: VpxImgFmt::I42016,
        bitdepth: 12,
        cs: VpxColorSpace::Unknown,
    },
    ChromaMapping {
        chroma: VLC_CODEC_I422_12L,
        chroma_id: VpxImgFmt::I42216,
        bitdepth: 12,
        cs: VpxColorSpace::Unknown,
    },
    ChromaMapping {
        chroma: VLC_CODEC_I444_12L,
        chroma_id: VpxImgFmt::I44416,
        bitdepth: 12,
        cs: VpxColorSpace::Unknown,
    },
    ChromaMapping {
        chroma: VLC_CODEC_I444_16L,
        chroma_id: VpxImgFmt::I44416,
        bitdepth: 16,
        cs: VpxColorSpace::Unknown,
    },
];

/// Port of `FindVlcChroma(struct vpx_image *img)` in `vpx.c`.
pub fn find_vlc_chroma(img: &VpxImage) -> Option<VlcFourcc> {
    for entry in &CHROMA_TABLE {
        if entry.chroma_id == img.fmt
            && entry.bitdepth == img.bit_depth
            && (entry.cs == VpxColorSpace::Unknown || entry.cs == img.cs)
        {
            return Some(entry.chroma);
        }
    }
    None
}

/// Port of `es_format_HasVpxAlpha(const es_format_t *es)` from `include/vlc_es.h`.
pub const fn es_format_has_vpx_alpha(es: &EsFormat) -> bool {
    es.level != -1 && (es.level & VPX_ALPHA_EXTRADATA_FLAG) == VPX_ALPHA_EXTRADATA_FLAG
}

/// Formats libvpx diagnostic strings identically to `vpx_err_msg` / `VPX_ERR`.
pub fn format_vpx_err(msg: &str, error: VpxCodecErr, detail: Option<&str>) -> String {
    let detail_str = detail.filter(|d| !d.is_empty()).unwrap_or("no specific information");
    format!("{msg}: {error} ({detail_str})")
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub multiview_mode: VideoMultiviewMode,
    pub projection_mode: VideoProjectionMode,
    pub pose: VlcViewpoint,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 0,
            sar_den: 0,
            primaries: VideoColorPrimaries::Undef,
            transfer: VideoTransferFunc::Undef,
            space: VideoColorSpace::Undef,
            color_range: VideoColorRange::Undef,
            multiview_mode: VideoMultiviewMode::Mode2D,
            projection_mode: VideoProjectionMode::Rectangular,
            pose: VlcViewpoint::default(),
        }
    }
}

/// Elementary stream format (`es_format_t`) subset used by `vpx.c`.
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub level: i32,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Video,
            codec: VlcFourcc::default(),
            level: -1,
            video: VideoFormat::default(),
        }
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl PicturePlane {
    /// Allocates a zero-initialized plane for the given dimensions and bytes-per-sample.
    pub fn allocate(width: u32, height: u32, bytes_per_sample: usize) -> Self {
        let visible_pitch = (width as usize).saturating_mul(bytes_per_sample);
        let visible_lines = height as usize;
        let pitch = visible_pitch;
        let lines = visible_lines;
        Self {
            pixels: vec![0u8; pitch.saturating_mul(lines)],
            lines,
            pitch,
            visible_lines,
            visible_pitch,
        }
    }
}

/// Decoded/raw video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
    pub progressive: bool,
    pub date: VlcTick,
}

impl Picture {
    /// Allocates a planar picture matching `fmt` and `img_fmt`.
    pub fn from_video_format(fmt: &VideoFormat, img_fmt: VpxImgFmt) -> Self {
        let n_planes = img_fmt.plane_count();
        let bps = img_fmt.bytes_per_sample();
        let shift_x = img_fmt.chroma_shift_x();
        let shift_y = img_fmt.chroma_shift_y();

        let mut planes = Vec::with_capacity(n_planes);
        for plane in 0..n_planes {
            let (w, h) = if plane == 0 {
                (fmt.visible_width, fmt.visible_height)
            } else {
                (
                    (fmt.visible_width + ((1 << shift_x) - 1)) >> shift_x,
                    (fmt.visible_height + ((1 << shift_y) - 1)) >> shift_y,
                )
            };
            planes.push(PicturePlane::allocate(w, h, bps));
        }

        Self {
            format: fmt.clone(),
            planes,
            progressive: false,
            date: VLC_TICK_INVALID,
        }
    }
}

/// Decoded libvpx image (`struct vpx_image`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VpxImage {
    pub fmt: VpxImgFmt,
    pub cs: VpxColorSpace,
    pub range: VpxColorRange,
    pub w: u32,
    pub h: u32,
    pub d_w: u32,
    pub d_h: u32,
    pub bit_depth: u8,
    pub planes: [Vec<u8>; 4],
    pub stride: [usize; 4],
    pub user_priv: Option<VlcTick>,
}

impl Default for VpxImage {
    fn default() -> Self {
        Self {
            fmt: VpxImgFmt::None,
            cs: VpxColorSpace::Unknown,
            range: VpxColorRange::StudioRange,
            w: 0,
            h: 0,
            d_w: 0,
            d_h: 0,
            bit_depth: 8,
            planes: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            stride: [0; 4],
            user_priv: None,
        }
    }
}

impl VpxImage {
    /// Wraps a `Picture`'s I420 planes into a `VpxImage` for encoding, mirroring `vpx_img_wrap`.
    pub fn wrap_i420_from_picture(pict: &Picture, width: u32, height: u32) -> VlcResult<Self> {
        if width == 0 || height == 0 || pict.planes.is_empty() {
            return Err(VlcError::InvalidArg(
                "Failed to wrap image: invalid dimensions or empty planes".into(),
            ));
        }

        let mut img = Self {
            fmt: VpxImgFmt::I420,
            cs: VpxColorSpace::Unknown,
            range: VpxColorRange::StudioRange,
            w: width,
            h: height,
            d_w: width,
            d_h: height,
            bit_depth: 8,
            planes: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            stride: [0; 4],
            user_priv: None,
        };

        for (idx, plane) in pict.planes.iter().take(4).enumerate() {
            img.planes[idx] = plane.pixels.clone();
            img.stride[idx] = plane.pitch;
        }
        Ok(img)
    }
}

/// Selected libvpx codec interface (`vpx_codec_iface_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VpxCodecIface {
    Vp8Dx,
    Vp9Dx,
    Vp8Cx,
    Vp9Cx,
}

impl VpxCodecIface {
    /// Returns the VP generation (`8` or `9`).
    pub const fn vp_version(self) -> u8 {
        match self {
            Self::Vp8Dx | Self::Vp8Cx => 8,
            Self::Vp9Dx | Self::Vp9Cx => 9,
        }
    }

    /// Returns whether this interface is a decoder (`dx`) or encoder (`cx`).
    pub const fn is_decoder(self) -> bool {
        matches!(self, Self::Vp8Dx | Self::Vp9Dx)
    }
}

/// libvpx decoder configuration (`struct vpx_codec_dec_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VpxCodecDecCfg {
    pub threads: u32,
}

/// libvpx encoder configuration (`struct vpx_codec_enc_cfg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VpxCodecEncCfg {
    pub g_threads: u32,
    pub g_w: u32,
    pub g_h: u32,
}

/// Packet kind in `vpx_codec_cx_pkt_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VpxCodecCxPktKind {
    FramePkt,
    StatsPkt,
    FpmbStatsPkt,
    PsnrPkt,
    CustomPkt,
}

/// Output packet from libvpx encoder (`vpx_codec_cx_pkt_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VpxCodecCxPkt {
    pub kind: VpxCodecCxPktKind,
    pub buf: Vec<u8>,
    pub pts: VlcTick,
    pub flags: u32,
}

/// Pure-Rust abstraction over a libvpx decoder instance (`vpx_codec_ctx`).
pub trait VpxDecoderBackend {
    fn init(&mut self, iface: VpxCodecIface, cfg: &VpxCodecDecCfg) -> Result<(), (VpxCodecErr, String)>;
    fn decode(&mut self, data: &[u8], user_priv: VlcTick) -> Result<(), (VpxCodecErr, String)>;
    fn next_frame(&mut self) -> Option<VpxImage>;
    fn destroy(&mut self) -> Result<(), (VpxCodecErr, String)>;
}

/// Pure-Rust abstraction over a libvpx encoder instance (`vpx_codec_ctx`).
pub trait VpxEncoderBackend {
    fn default_config(&self, iface: VpxCodecIface) -> VpxCodecEncCfg;
    fn init(&mut self, iface: VpxCodecIface, cfg: &VpxCodecEncCfg) -> Result<(), (VpxCodecErr, String)>;
    fn encode(
        &mut self,
        img: &VpxImage,
        pts: VlcTick,
        duration: u64,
        flags: u32,
        deadline: u64,
    ) -> Result<(), (VpxCodecErr, String)>;
    fn drain_cx_packets(&mut self) -> Vec<VpxCodecCxPkt>;
    fn destroy(&mut self) -> Result<(), (VpxCodecErr, String)>;
}

/// Copies a planar image buffer row-by-row into a `PicturePlane` (`plane_CopyPixels`).
fn copy_plane_pixels(dst: &mut PicturePlane, src_pixels: &[u8], src_stride: usize) {
    let copy_rows = dst.visible_lines;
    let copy_cols = dst.visible_pitch.min(dst.pitch).min(src_stride);
    if copy_rows == 0 || copy_cols == 0 || src_pixels.is_empty() || dst.pixels.is_empty() {
        return;
    }

    for row in 0..copy_rows {
        let src_start = row.saturating_mul(src_stride);
        let dst_start = row.saturating_mul(dst.pitch);
        if src_start >= src_pixels.len() || dst_start >= dst.pixels.len() {
            break;
        }
        let avail = (src_pixels.len() - src_start)
            .min(dst.pixels.len() - dst_start)
            .min(copy_cols);
        dst.pixels[dst_start..dst_start + avail]
            .copy_from_slice(&src_pixels[src_start..src_start + avail]);
    }
}

/// Selects the libvpx decoder interface for `fmt_in` (`OpenDecoder` switch).
pub fn select_decoder_iface(fmt_in: &EsFormat) -> VlcResult<VpxCodecIface> {
    if fmt_in.codec == VLC_CODEC_VP8 {
        if es_format_has_vpx_alpha(fmt_in) {
            return Err(VlcError::Unsupported(
                "VP8 stream contains alpha extradata".into(),
            ));
        }
        return Ok(VpxCodecIface::Vp8Dx);
    }
    if fmt_in.codec == VLC_CODEC_WEBP || fmt_in.codec == VLC_CODEC_VP8ALPHA_ES {
        return Ok(VpxCodecIface::Vp8Dx);
    }
    if fmt_in.codec == VLC_CODEC_VP9 {
        if es_format_has_vpx_alpha(fmt_in) {
            return Err(VlcError::Unsupported(
                "VP9 stream contains alpha extradata".into(),
            ));
        }
        return Ok(VpxCodecIface::Vp9Dx);
    }
    if fmt_in.codec == VLC_CODEC_VP9ALPHA_ES {
        return Ok(VpxCodecIface::Vp9Dx);
    }

    Err(VlcError::Generic(format!(
        "unsupported VPX decoder codec: {}",
        fmt_in.codec
    )))
}

/// Selects the libvpx encoder interface for `fmt_out` (`OpenEncoder` switch).
pub fn select_encoder_iface(fmt_out: &EsFormat) -> VlcResult<VpxCodecIface> {
    if fmt_out.codec == VLC_CODEC_VP8 {
        if es_format_has_vpx_alpha(fmt_out) {
            return Err(VlcError::Unsupported(
                "VP8 output contains alpha extradata".into(),
            ));
        }
        return Ok(VpxCodecIface::Vp8Cx);
    }
    if fmt_out.codec == VLC_CODEC_WEBP {
        return Ok(VpxCodecIface::Vp8Cx);
    }
    if fmt_out.codec == VLC_CODEC_VP9 {
        if es_format_has_vpx_alpha(fmt_out) {
            return Err(VlcError::Unsupported(
                "VP9 output contains alpha extradata".into(),
            ));
        }
        return Ok(VpxCodecIface::Vp9Cx);
    }

    Err(VlcError::Generic(format!(
        "unsupported VPX encoder codec: {}",
        fmt_out.codec
    )))
}

/// Writes the 20-byte WebP simple lossy RIFF header (`webp_write_header` in `vpx.c`).
pub fn webp_write_header(header: &mut [u8], vp8_data_size: u32) -> VlcResult<()> {
    if header.len() != WEBP_SIMPLE_LOSSY_HEADER_SIZE {
        return Err(VlcError::InvalidArg(format!(
            "expected {WEBP_SIMPLE_LOSSY_HEADER_SIZE}-byte WebP header slice, got {}",
            header.len()
        )));
    }

    for (idx, word) in WEBP_SIMPLE_LOSSY_HEADER.iter().enumerate() {
        let offset = idx * 4;
        header[offset..offset + 4].copy_from_slice(&word.to_le_bytes());
    }
    // RIFF total payload size = vp8_data_size + 4 ("WEBP") + 8 ("VP8 " chunk header)
    header[4..8].copy_from_slice(&vp8_data_size.saturating_add(4 + 8).to_le_bytes());
    header[16..20].copy_from_slice(&vp8_data_size.to_le_bytes());
    Ok(())
}

/// Pure-Rust libvpx decoder wrapper (`decoder_t` + `decoder_sys_t`).
pub struct VpxDecoder<B: VpxDecoderBackend> {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub iface: VpxCodecIface,
    pub vp_version: u8,
    pub threads: u32,
    pub backend: B,
    pub errors: Vec<String>,
    pub output_queue: Vec<Picture>,
    closed: bool,
}

impl<B: VpxDecoderBackend> VpxDecoder<B> {
    /// Port of `OpenDecoder`: probes codec, computes clamped thread count, and initializes `ctx`.
    pub fn open(
        fmt_in: EsFormat,
        configured_threads: i32,
        cpu_count: u32,
        mut backend: B,
    ) -> VlcResult<Self> {
        let iface = select_decoder_iface(&fmt_in)?;
        let vp_version = iface.vp_version();

        let raw_threads = if configured_threads <= 0 {
            cpu_count.max(1)
        } else {
            configured_threads as u32
        };
        let threads = raw_threads.min(MAX_DECODER_THREADS);
        let deccfg = VpxCodecDecCfg { threads };

        if let Err((err, detail)) = backend.init(iface, &deccfg) {
            return Err(VlcError::Generic(format_vpx_err(
                "Failed to initialize decoder",
                err,
                Some(&detail),
            )));
        }

        let mut fmt_out = EsFormat {
            cat: EsCategory::Video,
            ..EsFormat::default()
        };
        fmt_out.video.width = fmt_in.video.width;
        fmt_out.video.height = fmt_in.video.height;
        if fmt_in.video.sar_num > 0 && fmt_in.video.sar_den > 0 {
            fmt_out.video.sar_num = fmt_in.video.sar_num;
            fmt_out.video.sar_den = fmt_in.video.sar_den;
        }

        Ok(Self {
            fmt_in,
            fmt_out,
            iface,
            vp_version,
            threads,
            backend,
            errors: Vec::new(),
            output_queue: Vec::new(),
            closed: false,
        })
    }

    /// Port of `Decode`: decodes one packet and pushes any resulting picture to `output_queue`.
    pub fn decode(&mut self, block: Option<&VlcFrame>) -> DecodeStatus {
        let Some(block) = block else {
            return DecodeStatus::Success;
        };

        if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return DecodeStatus::Success;
        }

        let pkt_pts = if block.pts != VLC_TICK_INVALID {
            block.pts
        } else {
            block.dts
        };

        let decode_res = self.backend.decode(&block.data, pkt_pts);
        let mut corrupt_frame = false;

        if let Err((err, detail)) = decode_res {
            if err != VpxCodecErr::CorruptFrame {
                self.errors.push(format_vpx_err(
                    "Failed to decode frame",
                    err,
                    Some(&detail),
                ));
                return if err == VpxCodecErr::UnsupBitstream {
                    DecodeStatus::Critical
                } else {
                    DecodeStatus::Success
                };
            }
            corrupt_frame = true;
        }

        let Some(img) = self.backend.next_frame() else {
            return DecodeStatus::Success;
        };

        if corrupt_frame {
            self.errors.push(format_vpx_err(
                "Failed to decode frame",
                VpxCodecErr::CorruptFrame,
                None,
            ));
            return DecodeStatus::Success;
        }

        let pts = img.user_priv.unwrap_or(pkt_pts);

        let Some(chroma) = find_vlc_chroma(&img) else {
            self.errors
                .push(format!("Unsupported output colorspace {:?}", img.fmt));
            return DecodeStatus::Success;
        };
        self.fmt_out.codec = chroma;
        self.fmt_out.video.chroma = chroma;

        if img.d_w != self.fmt_out.video.visible_width
            || img.d_h != self.fmt_out.video.visible_height
        {
            self.fmt_out.video.visible_width = img.d_w;
            self.fmt_out.video.width = img.d_w;
            self.fmt_out.video.visible_height = img.d_h;
            self.fmt_out.video.height = img.d_h;
        }

        if self.fmt_out.video.sar_num == 0 || self.fmt_out.video.sar_den == 0 {
            self.fmt_out.video.sar_num = 1;
            self.fmt_out.video.sar_den = 1;
        }

        if self.fmt_in.video.primaries == VideoColorPrimaries::Undef {
            let cs_idx = img.cs as usize;
            if let Some(mapped) = VPX_COLOR_MAPPING_TABLE.get(cs_idx) {
                self.fmt_out.video.primaries = mapped.primaries;
                self.fmt_out.video.transfer = mapped.transfer;
                self.fmt_out.video.space = mapped.space;
                self.fmt_out.video.color_range = match img.range {
                    VpxColorRange::FullRange => VideoColorRange::Full,
                    VpxColorRange::StudioRange => VideoColorRange::Limited,
                };
            }
        }

        self.fmt_out.video.projection_mode = self.fmt_in.video.projection_mode;
        self.fmt_out.video.multiview_mode = self.fmt_in.video.multiview_mode;
        self.fmt_out.video.pose = self.fmt_in.video.pose;

        let mut pic = Picture::from_video_format(&self.fmt_out.video, img.fmt);
        for (plane_idx, dst_plane) in pic.planes.iter_mut().enumerate() {
            if plane_idx < 4 {
                copy_plane_pixels(dst_plane, &img.planes[plane_idx], img.stride[plane_idx]);
            }
        }

        pic.progressive = true;
        pic.date = pts;
        self.output_queue.push(pic);

        DecodeStatus::Success
    }

    /// Port of `CloseDecoder`: drains pending frames/PTS handles and destroys the context.
    pub fn close(mut self) -> VlcResult<()> {
        if !self.closed {
            while self.backend.next_frame().is_some() {}
            self.closed = true;
            if let Err((err, detail)) = self.backend.destroy() {
                return Err(VlcError::Generic(format_vpx_err(
                    "Failed to destroy codec",
                    err,
                    Some(&detail),
                )));
            }
        }
        Ok(())
    }
}

/// Pure-Rust libvpx encoder wrapper (`encoder_t` + `encoder_sys_t`).
pub struct VpxEncoder<B: VpxEncoderBackend> {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub iface: VpxCodecIface,
    pub vp_version: u8,
    pub quality: u64,
    pub backend: B,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
    closed: bool,
}

impl<B: VpxEncoderBackend> VpxEncoder<B> {
    /// Port of `OpenEncoder`: probes encoder, configures threads/resolution/quality, initializes `ctx`.
    pub fn open(
        mut fmt_in: EsFormat,
        fmt_out: EsFormat,
        quality_mode: u64,
        cpu_count: u32,
        mut backend: B,
    ) -> VlcResult<Self> {
        let iface = select_encoder_iface(&fmt_out)?;
        let vp_version = iface.vp_version();

        let mut enccfg = backend.default_config(iface);
        enccfg.g_threads = cpu_count.max(1).min(MAX_ENCODER_THREADS);
        enccfg.g_w = fmt_in.video.visible_width;
        enccfg.g_h = fmt_in.video.visible_height;

        if let Err((err, detail)) = backend.init(iface, &enccfg) {
            return Err(VlcError::Generic(format_vpx_err(
                "Failed to initialize encoder",
                err,
                Some(&detail),
            )));
        }

        fmt_in.codec = VLC_CODEC_I420;
        fmt_in.video.chroma = VLC_CODEC_I420;

        let mut warnings = Vec::new();
        let quality = match quality_mode {
            VPX_DL_REALTIME | VPX_DL_BEST_QUALITY | VPX_DL_GOOD_QUALITY => quality_mode,
            other => {
                warnings.push(format!(
                    "Unexpected quality {other}, forcing {VPX_DL_BEST_QUALITY}"
                ));
                VPX_DL_BEST_QUALITY
            }
        };

        Ok(Self {
            fmt_in,
            fmt_out,
            iface,
            vp_version,
            quality,
            backend,
            warnings,
            errors: Vec::new(),
            closed: false,
        })
    }

    /// Port of `Encode`: wraps an I420 picture, encodes it, and wraps WebP RIFF headers if needed.
    pub fn encode(&mut self, pict: Option<&Picture>) -> Vec<VlcFrame> {
        let Some(pict) = pict else {
            return Vec::new();
        };

        let w = self.fmt_in.video.visible_width;
        let h = self.fmt_in.video.visible_height;

        let img = match VpxImage::wrap_i420_from_picture(pict, w, h) {
            Ok(img) => img,
            Err(err) => {
                self.errors.push(format!("Failed to wrap image: {err}"));
                return Vec::new();
            }
        };

        if let Err((err, detail)) = self.backend.encode(&img, pict.date, 1, 0, self.quality) {
            self.errors.push(format_vpx_err(
                "Failed to encode frame",
                err,
                Some(&detail),
            ));
            return Vec::new();
        }

        let is_webp = self.fmt_out.codec == VLC_CODEC_WEBP;
        let mut out = Vec::new();
        let mut has_webp_header = false;
        let mut vp8_data_size: u32 = 0;

        for pkt in self.backend.drain_cx_packets() {
            if pkt.kind != VpxCodecCxPktKind::FramePkt {
                continue;
            }

            let needs_padding_byte = is_webp && (pkt.buf.len() & 1 != 0);
            let is_keyframe = (pkt.flags & VPX_FRAME_IS_KEY) != 0;

            let data = if is_webp && !has_webp_header {
                has_webp_header = true;
                vp8_data_size = vp8_data_size.saturating_add(pkt.buf.len() as u32);
                let total = WEBP_SIMPLE_LOSSY_HEADER_SIZE
                    + pkt.buf.len()
                    + usize::from(needs_padding_byte);
                let mut buf = Vec::with_capacity(total);
                buf.resize(WEBP_SIMPLE_LOSSY_HEADER_SIZE, 0);
                buf.extend_from_slice(&pkt.buf);
                if needs_padding_byte {
                    buf.push(0);
                }
                buf
            } else {
                pkt.buf
            };

            let mut frame = VlcFrame::new(data);
            frame.dts = pkt.pts;
            frame.pts = pkt.pts;
            if is_keyframe {
                frame.flags |= BLOCK_FLAG_TYPE_I;
            }
            out.push(frame);
        }

        if is_webp && has_webp_header {
            if let Some(first) = out.first_mut() {
                if first.data.len() >= WEBP_SIMPLE_LOSSY_HEADER_SIZE {
                    if let Err(err) = webp_write_header(
                        &mut first.data[..WEBP_SIMPLE_LOSSY_HEADER_SIZE],
                        vp8_data_size,
                    ) {
                        self.errors.push(format!("Failed to write WebP header: {err}"));
                    }
                }
            }
        }

        out
    }

    /// Port of `CloseEncoder`: destroys encoder context.
    pub fn close(mut self) -> VlcResult<()> {
        if !self.closed {
            self.closed = true;
            if let Err((err, detail)) = self.backend.destroy() {
                return Err(VlcError::Generic(format_vpx_err(
                    "Failed to destroy codec",
                    err,
                    Some(&detail),
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockDecoder {
        last_cfg: Option<VpxCodecDecCfg>,
        next_err: Option<(VpxCodecErr, String)>,
        queued_images: Vec<VpxImage>,
    }

    impl MockDecoder {
        fn new() -> Self {
            Self {
                last_cfg: None,
                next_err: None,
                queued_images: Vec::new(),
            }
        }
    }

    impl VpxDecoderBackend for MockDecoder {
        fn init(
            &mut self,
            _iface: VpxCodecIface,
            cfg: &VpxCodecDecCfg,
        ) -> Result<(), (VpxCodecErr, String)> {
            self.last_cfg = Some(*cfg);
            Ok(())
        }

        fn decode(&mut self, _data: &[u8], user_priv: VlcTick) -> Result<(), (VpxCodecErr, String)> {
            if let Some(err) = self.next_err.take() {
                return Err(err);
            }
            if let Some(img) = self.queued_images.first_mut() {
                img.user_priv = Some(user_priv);
            }
            Ok(())
        }

        fn next_frame(&mut self) -> Option<VpxImage> {
            if self.queued_images.is_empty() {
                None
            } else {
                Some(self.queued_images.remove(0))
            }
        }

        fn destroy(&mut self) -> Result<(), (VpxCodecErr, String)> {
            Ok(())
        }
    }

    struct MockEncoder {
        last_cfg: Option<VpxCodecEncCfg>,
        last_deadline: Option<u64>,
        packets: Vec<VpxCodecCxPkt>,
    }

    impl MockEncoder {
        fn new(packets: Vec<VpxCodecCxPkt>) -> Self {
            Self {
                last_cfg: None,
                last_deadline: None,
                packets,
            }
        }
    }

    impl VpxEncoderBackend for MockEncoder {
        fn default_config(&self, _iface: VpxCodecIface) -> VpxCodecEncCfg {
            VpxCodecEncCfg::default()
        }

        fn init(
            &mut self,
            _iface: VpxCodecIface,
            cfg: &VpxCodecEncCfg,
        ) -> Result<(), (VpxCodecErr, String)> {
            self.last_cfg = Some(*cfg);
            Ok(())
        }

        fn encode(
            &mut self,
            _img: &VpxImage,
            _pts: VlcTick,
            _duration: u64,
            _flags: u32,
            deadline: u64,
        ) -> Result<(), (VpxCodecErr, String)> {
            self.last_deadline = Some(deadline);
            Ok(())
        }

        fn drain_cx_packets(&mut self) -> Vec<VpxCodecCxPkt> {
            std::mem::take(&mut self.packets)
        }

        fn destroy(&mut self) -> Result<(), (VpxCodecErr, String)> {
            Ok(())
        }
    }

    #[test]
    fn chroma_table_prefers_srgb_gbr_before_generic_i444() {
        let mut img = VpxImage {
            fmt: VpxImgFmt::I444,
            bit_depth: 8,
            cs: VpxColorSpace::Srgb,
            ..VpxImage::default()
        };
        assert_eq!(find_vlc_chroma(&img), Some(VLC_CODEC_GBR_PLANAR));

        img.cs = VpxColorSpace::Bt709;
        assert_eq!(find_vlc_chroma(&img), Some(VLC_CODEC_I444));

        img.fmt = VpxImgFmt::I44416;
        img.bit_depth = 10;
        img.cs = VpxColorSpace::Srgb;
        assert_eq!(find_vlc_chroma(&img), Some(VLC_CODEC_GBR_PLANAR_10L));

        img.cs = VpxColorSpace::Bt2020;
        assert_eq!(find_vlc_chroma(&img), Some(VLC_CODEC_I444_10L));
    }

    #[test]
    fn alpha_extradata_rejects_vp8_and_vp9_but_allows_alpha_es() {
        let mut fmt = EsFormat {
            codec: VLC_CODEC_VP9,
            level: VPX_ALPHA_EXTRADATA_FLAG,
            ..EsFormat::default()
        };
        assert!(es_format_has_vpx_alpha(&fmt));
        assert!(matches!(
            select_decoder_iface(&fmt),
            Err(VlcError::Unsupported(_))
        ));

        fmt.codec = VLC_CODEC_VP9ALPHA_ES;
        assert_eq!(select_decoder_iface(&fmt).unwrap(), VpxCodecIface::Vp9Dx);

        fmt.codec = VLC_CODEC_VP8;
        assert!(matches!(
            select_encoder_iface(&fmt),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn decoder_maps_colorspace_planes_and_handles_critical_errors() {
        let mut fmt_in = EsFormat {
            codec: VLC_CODEC_VP9,
            ..EsFormat::default()
        };
        fmt_in.video.width = 4;
        fmt_in.video.height = 2;

        let mut backend = MockDecoder::new();
        backend.queued_images.push(VpxImage {
            fmt: VpxImgFmt::I420,
            cs: VpxColorSpace::Bt709,
            range: VpxColorRange::FullRange,
            w: 4,
            h: 2,
            d_w: 4,
            d_h: 2,
            bit_depth: 8,
            planes: [
                vec![10, 20, 30, 40, 50, 60, 70, 80],
                vec![1, 2],
                vec![3, 4],
                Vec::new(),
            ],
            stride: [4, 2, 2, 0],
            user_priv: None,
        });

        let mut dec = VpxDecoder::open(fmt_in, 0, 32, backend).unwrap();
        assert_eq!(dec.threads, MAX_DECODER_THREADS);

        let mut blk = VlcFrame::new(vec![0xaa, 0xbb]);
        blk.pts = vlc_tick_from_ms(120);
        assert_eq!(dec.decode(Some(&blk)), DecodeStatus::Success);
        assert_eq!(dec.output_queue.len(), 1);

        let pic = &dec.output_queue[0];
        assert!(pic.progressive);
        assert_eq!(pic.date, vlc_tick_from_ms(120));
        assert_eq!(pic.format.chroma, VLC_CODEC_I420);
        assert_eq!(pic.format.primaries, VideoColorPrimaries::Bt709);
        assert_eq!(pic.format.color_range, VideoColorRange::Full);
        assert_eq!(pic.planes[0].pixels, vec![10, 20, 30, 40, 50, 60, 70, 80]);

        dec.backend.next_err = Some((VpxCodecErr::UnsupBitstream, "bad profile".into()));
        assert_eq!(dec.decode(Some(&blk)), DecodeStatus::Critical);
        dec.close().unwrap();
    }

    #[test]
    fn encoder_writes_padded_webp_riff_header_and_keyframe_flag() {
        let mut fmt_in = EsFormat::default();
        fmt_in.video.visible_width = 2;
        fmt_in.video.visible_height = 2;

        let fmt_out = EsFormat {
            codec: VLC_CODEC_WEBP,
            ..EsFormat::default()
        };

        let pkt = VpxCodecCxPkt {
            kind: VpxCodecCxPktKind::FramePkt,
            buf: vec![0x11, 0x22, 0x33], // odd size -> needs 1 byte RIFF padding
            pts: VLC_TICK_0 + 500,
            flags: VPX_FRAME_IS_KEY,
        };
        let backend = MockEncoder::new(vec![pkt]);

        let mut enc = VpxEncoder::open(fmt_in, fmt_out, 999, 16, backend).unwrap();
        assert_eq!(enc.quality, VPX_DL_BEST_QUALITY);
        assert_eq!(enc.warnings.len(), 1);
        assert_eq!(enc.backend.last_cfg.unwrap().g_threads, MAX_ENCODER_THREADS);

        let mut pic = Picture::from_video_format(&enc.fmt_in.video, VpxImgFmt::I420);
        pic.date = VLC_TICK_0 + 500;
        let frames = enc.encode(Some(&pic));
        assert_eq!(frames.len(), 1);

        let out = &frames[0];
        assert_ne!(out.flags & BLOCK_FLAG_TYPE_I, 0);
        assert_eq!(&out.data[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(out.data[4..8].try_into().unwrap()), 3 + 12);
        assert_eq!(&out.data[8..12], b"WEBP");
        assert_eq!(&out.data[12..16], b"VP8 ");
        assert_eq!(u32::from_le_bytes(out.data[16..20].try_into().unwrap()), 3);
        assert_eq!(&out.data[20..24], &[0x11, 0x22, 0x33, 0x00]);
        enc.close().unwrap();
    }

    #[test]
    fn decoder_ignores_corrupted_or_drain_blocks_and_uses_dts_fallback() {
        let fmt_in = EsFormat {
            codec: VLC_CODEC_VP8,
            ..EsFormat::default()
        };
        let mut backend = MockDecoder::new();
        backend.queued_images.push(VpxImage {
            fmt: VpxImgFmt::I420,
            cs: VpxColorSpace::Bt601,
            range: VpxColorRange::StudioRange,
            w: 2,
            h: 2,
            d_w: 2,
            d_h: 2,
            bit_depth: 8,
            planes: [
                vec![1, 2, 3, 4],
                vec![5],
                vec![6],
                Vec::new(),
            ],
            stride: [2, 1, 1, 0],
            user_priv: None,
        });

        let mut dec = VpxDecoder::open(fmt_in, 4, 8, backend).unwrap();
        assert_eq!(dec.threads, 4);
        assert_eq!(dec.decode(None), DecodeStatus::Success);
        assert!(dec.output_queue.is_empty());

        let mut corrupted = VlcFrame::new(vec![0xff]);
        corrupted.flags = BLOCK_FLAG_CORRUPTED;
        assert_eq!(dec.decode(Some(&corrupted)), DecodeStatus::Success);
        assert!(dec.output_queue.is_empty());

        let mut dts_only = VlcFrame::new(vec![0x01, 0x02]);
        dts_only.pts = VLC_TICK_INVALID;
        dts_only.dts = vlc_tick_from_ms(42);
        assert_eq!(dec.decode(Some(&dts_only)), DecodeStatus::Success);
        assert_eq!(dec.output_queue.len(), 1);
        assert_eq!(dec.output_queue[0].date, vlc_tick_from_ms(42));
        assert_eq!(dec.output_queue[0].format.color_range, VideoColorRange::Limited);

        let mut short_hdr = [0u8; 4];
        assert!(matches!(
            webp_write_header(&mut short_hdr, 10),
            Err(VlcError::InvalidArg(_))
        ));
        dec.close().unwrap();
    }
}
