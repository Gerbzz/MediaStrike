//! Pure-Rust port of `videolan/vlc` `modules/codec/openapv.c` (OpenAPV video decoder).
//!
//! Upstream provenance:
//! - Source file: `modules/codec/openapv.c` (~379 LOC) and color mapping helpers from
//!   `modules/packetizer/iso_color_tables.h`.
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later).
//! - Copyright (C) 2025 VideoLabs, VLC authors and VideoLAN.
//! - Original author: Steve Lhomme <robux4@videolabs.io>.

use crate::prelude::*;
use std::sync::{Arc, Mutex};

/// Option description string for tile thread count (`THREAD_TILES_TEXT`).
pub const THREAD_TILES_TEXT: &str = "Tile Threads";
/// Detailed help string for tile thread count (`THREAD_TILES_LONGTEXT`).
pub const THREAD_TILES_LONGTEXT: &str =
    "Max number of threads used for decoding, default 0=auto";
/// VLC configuration variable name (`"openapv-threads"`).
pub const OPENAPV_THREADS_OPT: &str = "openapv-threads";
/// VLC module description.
pub const MODULE_DESCRIPTION: &str = "OpenAPV video decoder";
/// VLC module capability.
pub const MODULE_CAPABILITY: &str = "video decoder";
/// VLC module priority score.
pub const MODULE_SCORE: i32 = 10;

/// APV elementary stream FourCC (`VLC_CODEC_APV`).
pub const VLC_CODEC_APV: VlcFourcc = VlcFourcc::from_bytes(*b"apv1");
/// 10-bit 4:2:2 planar little-endian FourCC (`VLC_CODEC_I422_10L`).
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
/// 12-bit 4:2:2 planar little-endian FourCC (`VLC_CODEC_I422_12L`).
pub const VLC_CODEC_I422_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I2CL");
/// 16-bit 4:2:2 planar little-endian FourCC (`VLC_CODEC_I422_16L`).
pub const VLC_CODEC_I422_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I2FL");
/// 10-bit 4:4:4 planar little-endian FourCC (`VLC_CODEC_I444_10L`).
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
/// 12-bit 4:4:4 planar little-endian FourCC (`VLC_CODEC_I444_12L`).
pub const VLC_CODEC_I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");
/// 16-bit 4:4:4 planar little-endian FourCC (`VLC_CODEC_I444_16L`).
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");
/// 10-bit monochrome little-endian FourCC (`VLC_CODEC_GREY_10L`).
pub const VLC_CODEC_GREY_10L: VlcFourcc = VlcFourcc::from_bytes(*b"G0FL");
/// 12-bit monochrome little-endian FourCC (`VLC_CODEC_GREY_12L`).
pub const VLC_CODEC_GREY_12L: VlcFourcc = VlcFourcc::from_bytes(*b"G2FL");
/// 16-bit monochrome little-endian FourCC (`VLC_CODEC_GREY_16L`).
pub const VLC_CODEC_GREY_16L: VlcFourcc = VlcFourcc::from_bytes(*b"GRFL");

/// OpenAPV chroma format: YCbCr 4:0:0 (`OAPV_CF_YCBCR400`).
pub const OAPV_CF_YCBCR400: u8 = 0;
/// OpenAPV chroma format: YCbCr 4:2:0 (`OAPV_CF_YCBCR420`).
pub const OAPV_CF_YCBCR420: u8 = 1;
/// OpenAPV chroma format: YCbCr 4:2:2 (`OAPV_CF_YCBCR422`).
pub const OAPV_CF_YCBCR422: u8 = 2;
/// OpenAPV chroma format: YCbCr 4:4:4 (`OAPV_CF_YCBCR444`).
pub const OAPV_CF_YCBCR444: u8 = 3;

/// Maximum number of planes tracked in `OapvImgb`.
pub const OAPV_MAX_PLANES: usize = 4;

/// Pack OpenAPV color-space descriptor matching `OAPV_CS_SET(cf, bit_depth, pbu_type_or_le)`.
#[inline]
pub const fn oapv_cs_set(cf: u8, bit_depth: u8, endian: u8) -> i32 {
    ((cf as i32) & 0xFF)
        | (((bit_depth as i32) & 0xFF) << 8)
        | (((endian as i32) & 0xFF) << 16)
}

/// Mapping between VLC chroma FourCC and OpenAPV color-space descriptor.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcOapvChroma {
    pub vlc: VlcFourcc,
    pub oapv: i32,
}

/// Static chroma lookup table mirroring `vlc_oapv_chromas[]` in `openapv.c`.
pub const VLC_OAPV_CHROMAS: &[VlcOapvChroma] = &[
    VlcOapvChroma {
        vlc: VLC_CODEC_I422_10L,
        oapv: oapv_cs_set(OAPV_CF_YCBCR422, 10, 0),
    },
    VlcOapvChroma {
        vlc: VLC_CODEC_I422_12L,
        oapv: oapv_cs_set(OAPV_CF_YCBCR422, 12, 0),
    },
    VlcOapvChroma {
        vlc: VLC_CODEC_I422_16L,
        oapv: oapv_cs_set(OAPV_CF_YCBCR422, 16, 0),
    },
    VlcOapvChroma {
        vlc: VLC_CODEC_I444_10L,
        oapv: oapv_cs_set(OAPV_CF_YCBCR444, 10, 0),
    },
    VlcOapvChroma {
        vlc: VLC_CODEC_I444_12L,
        oapv: oapv_cs_set(OAPV_CF_YCBCR444, 12, 0),
    },
    VlcOapvChroma {
        vlc: VLC_CODEC_I444_16L,
        oapv: oapv_cs_set(OAPV_CF_YCBCR444, 16, 0),
    },
    VlcOapvChroma {
        vlc: VLC_CODEC_GREY_10L,
        oapv: oapv_cs_set(OAPV_CF_YCBCR400, 10, 0),
    },
    VlcOapvChroma {
        vlc: VLC_CODEC_GREY_12L,
        oapv: oapv_cs_set(OAPV_CF_YCBCR400, 12, 0),
    },
    VlcOapvChroma {
        vlc: VLC_CODEC_GREY_16L,
        oapv: oapv_cs_set(OAPV_CF_YCBCR400, 16, 0),
    },
];

/// VLC color primaries (`video_color_primaries_t`).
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

/// VLC transfer characteristics (`video_transfer_func_t`).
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

/// VLC YCbCr color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// VLC color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Map ISO/IEC 23001-8 colour_primaries code to `VideoColorPrimaries`.
#[inline]
pub fn iso_23001_8_cp_to_vlc_primaries(v: u8) -> VideoColorPrimaries {
    match v {
        1 => VideoColorPrimaries::Bt709,
        4 => VideoColorPrimaries::Fcc1953,
        5 => VideoColorPrimaries::Bt601_625,
        6 | 7 => VideoColorPrimaries::Bt601_525,
        9 => VideoColorPrimaries::Bt2020,
        12 => VideoColorPrimaries::DciP3,
        22 => VideoColorPrimaries::Bt601_625,
        _ => VideoColorPrimaries::Undef,
    }
}

/// Map ISO/IEC 23001-8 transfer_characteristics code to `VideoTransferFunc`.
#[inline]
pub fn iso_23001_8_tc_to_vlc_xfer(v: u8) -> VideoTransferFunc {
    match v {
        1 | 6 | 14 | 15 => VideoTransferFunc::Bt709,
        4 => VideoTransferFunc::Bt470M,
        5 => VideoTransferFunc::Bt470Bg,
        7 => VideoTransferFunc::Smpte240,
        8 => VideoTransferFunc::Linear,
        13 => VideoTransferFunc::Srgb,
        16 => VideoTransferFunc::SmpteSt2084,
        18 => VideoTransferFunc::Hlg,
        _ => VideoTransferFunc::Undef,
    }
}

/// Map ISO/IEC 23001-8 matrix_coefficients code to `VideoColorSpace`.
#[inline]
pub fn iso_23001_8_mc_to_vlc_coeffs(v: u8) -> VideoColorSpace {
    match v {
        1 => VideoColorSpace::Bt709,
        5 | 6 => VideoColorSpace::Bt601,
        9 | 10 => VideoColorSpace::Bt2020,
        _ => VideoColorSpace::Undef,
    }
}

/// Resolve VLC output chroma FourCC from APV `profile_idc`, `bit_depth_minus8`, and
/// `chroma_format_idc`, mirroring `FindVlcChroma` in `openapv.c`.
///
/// Returns `None` if the combination is unsupported or violates profile constraints.
#[inline]
pub fn find_vlc_chroma(
    profile_idc: u8,
    bit_depth_minus8: u8,
    chroma_format_idc: u8,
) -> Option<VlcFourcc> {
    match profile_idc {
        33 => {
            // 422-10 profile
            if chroma_format_idc == 2 && bit_depth_minus8 == 2 {
                Some(VLC_CODEC_I422_10L)
            } else {
                None
            }
        }
        44 => {
            // 422-12 profile
            if chroma_format_idc == 2 && (2..=4).contains(&bit_depth_minus8) {
                Some(VLC_CODEC_I422_12L)
            } else {
                None
            }
        }
        55 => {
            // 444-10 profile
            if (chroma_format_idc == 2 || chroma_format_idc == 3) && bit_depth_minus8 == 2 {
                Some(VLC_CODEC_I444_10L)
            } else {
                None
            }
        }
        66 => {
            // 444-12 profile
            if (chroma_format_idc == 2 || chroma_format_idc == 3)
                && (2..=4).contains(&bit_depth_minus8)
            {
                Some(VLC_CODEC_I444_12L)
            } else {
                None
            }
        }
        _ => match bit_depth_minus8 {
            2 => match chroma_format_idc {
                0 => Some(VLC_CODEC_GREY_10L),
                2 => Some(VLC_CODEC_I422_10L),
                3 => Some(VLC_CODEC_I444_10L),
                _ => None,
            },
            4 => match chroma_format_idc {
                0 => Some(VLC_CODEC_GREY_12L),
                2 => Some(VLC_CODEC_I422_12L),
                3 => Some(VLC_CODEC_I444_12L),
                _ => None,
            },
            8 => match chroma_format_idc {
                0 => Some(VLC_CODEC_GREY_16L),
                2 => Some(VLC_CODEC_I422_16L),
                3 => Some(VLC_CODEC_I444_16L),
                _ => None,
            },
            _ => None,
        },
    }
}

/// Look up OpenAPV color-space integer code for a VLC chroma FourCC.
#[inline]
pub fn find_oapv_cs(vlc_chroma: VlcFourcc) -> Option<i32> {
    VLC_OAPV_CHROMAS
        .iter()
        .find(|entry| entry.vlc == vlc_chroma)
        .map(|entry| entry.oapv)
}

/// MSB-first bitstream reader mirroring `vlc_bits.h` (`bs_t`) for extradata parsing.
struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, bit_pos: 0 }
    }

    fn remaining_bits(&self) -> usize {
        self.data.len().saturating_mul(8).saturating_sub(self.bit_pos)
    }

    fn read_bits(&mut self, count: usize) -> VlcResult<u32> {
        if count > 32 {
            return Err(VlcError::InvalidArg("bit read exceeds 32 bits".into()));
        }
        if self.remaining_bits() < count {
            return Err(VlcError::InvalidArg(
                "truncated APV decoder configuration extradata".into(),
            ));
        }
        let mut val: u32 = 0;
        for _ in 0..count {
            let byte_idx = self.bit_pos / 8;
            let shift = 7 - (self.bit_pos % 8);
            let bit = ((self.data[byte_idx] >> shift) & 1) as u32;
            val = (val << 1) | bit;
            self.bit_pos += 1;
        }
        Ok(val)
    }

    fn read_bit(&mut self) -> VlcResult<bool> {
        Ok(self.read_bits(1)? != 0)
    }

    fn skip_bits(&mut self, count: usize) -> VlcResult<()> {
        if self.remaining_bits() < count {
            return Err(VlcError::InvalidArg(
                "truncated APV decoder configuration extradata".into(),
            ));
        }
        self.bit_pos += count;
        Ok(())
    }
}

/// Parsed APV extradata configuration record (`OpenAPVDecoder` header fields).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ApvExtraConfig {
    pub configuration_version: u8,
    pub number_of_configuration_entry: u8,
    pub number_of_frame_info: u8,
    pub color_description_present_flag: bool,
    pub profile_idc: u8,
    pub frame_width: u32,
    pub frame_height: u32,
    pub chroma_format_idc: u8,
    pub bit_depth_minus8: u8,
    pub color_primaries: u8,
    pub transfer_characteristics: u8,
    pub matrix_coefficients: u8,
    pub full_range_flag: bool,
}

impl ApvExtraConfig {
    /// Parse `APVDecoderConfigurationRecord` extradata bytes, mirroring `OpenAPVDecoder`.
    pub fn parse(extra: &[u8]) -> VlcResult<Self> {
        let mut bs = BitReader::new(extra);

        let configuration_version = bs.read_bits(8)? as u8;
        if configuration_version != 1 {
            return Err(VlcError::Unsupported(format!(
                "unknown configuration {configuration_version}"
            )));
        }

        let number_of_configuration_entry = bs.read_bits(8)? as u8;
        if number_of_configuration_entry != 1 {
            return Err(VlcError::Generic(format!(
                "unsupported number of configurations ({number_of_configuration_entry})"
            )));
        }

        bs.skip_bits(8)?; // pbu_type
        let number_of_frame_info = bs.read_bits(8)? as u8;
        if number_of_frame_info != 1 {
            return Err(VlcError::Generic(format!(
                "unsupported number of frames ({number_of_frame_info})"
            )));
        }

        bs.skip_bits(6)?;
        let color_description_present_flag = bs.read_bit()?;
        bs.skip_bits(1)?; // capture_time_distance_ignored
        let profile_idc = bs.read_bits(8)? as u8;
        bs.skip_bits(8)?; // level_idc
        bs.skip_bits(8)?; // band_idc
        let frame_width = bs.read_bits(32)?;
        let frame_height = bs.read_bits(32)?;
        let chroma_format_idc = bs.read_bits(4)? as u8;
        let bit_depth_minus8 = bs.read_bits(4)? as u8;
        bs.skip_bits(8)?; // capture_time_distance

        let mut color_primaries = 2u8;
        let mut transfer_characteristics = 2u8;
        let mut matrix_coefficients = 2u8;
        let mut full_range_flag = false;

        if color_description_present_flag {
            color_primaries = bs.read_bits(8)? as u8;
            transfer_characteristics = bs.read_bits(8)? as u8;
            matrix_coefficients = bs.read_bits(8)? as u8;
            full_range_flag = bs.read_bit()?;
            bs.skip_bits(7)?; // reserved
        }

        Ok(Self {
            configuration_version,
            number_of_configuration_entry,
            number_of_frame_info,
            color_description_present_flag,
            profile_idc,
            frame_width,
            frame_height,
            chroma_format_idc,
            bit_depth_minus8,
            color_primaries,
            transfer_characteristics,
            matrix_coefficients,
            full_range_flag,
        })
    }
}

/// Video stream format (`es_format_t` / `video_format_t` subset used by OpenAPV).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub codec: VlcFourcc,
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub extra: Vec<u8>,
}

/// Single pixel plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub visible_pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub pitch: usize,
    pub lines: usize,
    pub pixels: Vec<u8>,
}

impl Plane {
    /// Construct a plane buffer for the given line/pitch geometry.
    pub fn new(
        visible_pitch: usize,
        pixel_pitch: usize,
        visible_lines: usize,
        pitch: usize,
        lines: usize,
    ) -> Self {
        Self {
            visible_pitch,
            pixel_pitch,
            visible_lines,
            pitch,
            lines,
            pixels: vec![0u8; pitch.saturating_mul(lines)],
        }
    }
}

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub planes: Vec<Plane>,
    pub date: VlcTick,
}

impl Picture {
    /// Allocate a picture from an output `VideoFormat`.
    pub fn from_format(fmt: &VideoFormat) -> VlcResult<Self> {
        let w = fmt.width as usize;
        let h = fmt.height as usize;
        if w == 0 || h == 0 {
            return Err(VlcError::InvalidArg(
                "cannot allocate picture with zero dimensions".into(),
            ));
        }

        // All OpenAPV VLC output formats (10/12/16-bit planar) use 2-byte samples.
        let pixel_pitch = 2usize;
        let planes = if fmt.chroma == VLC_CODEC_GREY_10L
            || fmt.chroma == VLC_CODEC_GREY_12L
            || fmt.chroma == VLC_CODEC_GREY_16L
        {
            let pitch = w * pixel_pitch;
            vec![Plane::new(pitch, pixel_pitch, h, pitch, h)]
        } else if fmt.chroma == VLC_CODEC_I422_10L
            || fmt.chroma == VLC_CODEC_I422_12L
            || fmt.chroma == VLC_CODEC_I422_16L
        {
            let y_pitch = w * pixel_pitch;
            let uv_w = w.div_ceil(2);
            let uv_pitch = uv_w * pixel_pitch;
            vec![
                Plane::new(y_pitch, pixel_pitch, h, y_pitch, h),
                Plane::new(uv_pitch, pixel_pitch, h, uv_pitch, h),
                Plane::new(uv_pitch, pixel_pitch, h, uv_pitch, h),
            ]
        } else if fmt.chroma == VLC_CODEC_I444_10L
            || fmt.chroma == VLC_CODEC_I444_12L
            || fmt.chroma == VLC_CODEC_I444_16L
        {
            let pitch = w * pixel_pitch;
            vec![
                Plane::new(pitch, pixel_pitch, h, pitch, h),
                Plane::new(pitch, pixel_pitch, h, pitch, h),
                Plane::new(pitch, pixel_pitch, h, pitch, h),
            ]
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported output chroma {}",
                fmt.chroma
            )));
        };

        Ok(Self {
            planes,
            date: VLC_TICK_INVALID,
        })
    }
}

/// Plane geometry exported to OpenAPV (`oapv_imgb_t` per-plane metadata).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct OapvPlaneGeometry {
    pub w: usize,
    pub h: usize,
    pub aw: usize,
    pub s: usize,
    pub ah: usize,
    pub e: usize,
    pub bsize: usize,
}

/// Safe Rust wrapper mirroring `oapv_imgb_t` (`imgb_addref`/`imgb_getref`/`imgb_release`).
#[derive(Debug, Clone)]
pub struct OapvImgb {
    pub cs: i32,
    pub np: usize,
    pub planes_geom: [OapvPlaneGeometry; OAPV_MAX_PLANES],
    inner: Arc<Mutex<OapvImgbInner>>,
}

#[derive(Debug)]
struct OapvImgbInner {
    refcnt: i32,
    picture: Option<Picture>,
}

impl OapvImgb {
    /// Wrap a newly allocated `Picture` into an `OapvImgb`, mirroring `GetImage`.
    pub fn from_picture(pic: Picture, cs: i32) -> VlcResult<Self> {
        if pic.planes.len() > OAPV_MAX_PLANES {
            return Err(VlcError::InvalidArg("too many planes for OapvImgb".into()));
        }
        let mut planes_geom = [OapvPlaneGeometry::default(); OAPV_MAX_PLANES];
        for (i, plane) in pic.planes.iter().enumerate() {
            let pixel_pitch = plane.pixel_pitch.max(1);
            let s = plane.pitch;
            let e = plane.lines;
            planes_geom[i] = OapvPlaneGeometry {
                w: plane.visible_pitch / pixel_pitch,
                h: plane.visible_lines,
                aw: plane.pitch / pixel_pitch,
                s,
                ah: plane.lines,
                e,
                bsize: s.saturating_mul(e),
            };
        }
        let np = pic.planes.len();
        Ok(Self {
            cs,
            np,
            planes_geom,
            inner: Arc::new(Mutex::new(OapvImgbInner {
                refcnt: 1,
                picture: Some(pic),
            })),
        })
    }

    /// Increment reference count and return the previous count (`imgb_addref`).
    pub fn addref(&self) -> i32 {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let prev = guard.refcnt;
        guard.refcnt += 1;
        prev
    }

    /// Query current reference count (`imgb_getref`).
    pub fn getref(&self) -> i32 {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.refcnt
    }

    /// Decrement reference count, dropping the underlying picture when it reaches zero
    /// (`imgb_release`). Returns the remaining reference count.
    pub fn release(&self) -> i32 {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.refcnt -= 1;
        if guard.refcnt <= 0 {
            guard.refcnt = 0;
            guard.picture = None;
            return 0;
        }
        guard.refcnt
    }

    /// Clone out the picture payload for downstream queuing (`picture_Hold` equivalent).
    pub fn hold_picture(&self) -> Option<Picture> {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.picture.clone()
    }

    /// Mutate the picture's plane pixels during decode.
    pub fn with_picture_mut<R>(&self, f: impl FnOnce(&mut Picture) -> R) -> Option<R> {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        guard.picture.as_mut().map(f)
    }
}

/// Configuration options for the OpenAPV decoder (`oapvd_cdesc_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct OpenApvConfig {
    /// Number of tile decoding threads (`0` = auto, clamped to `>= 0`).
    pub threads: i32,
}

impl Default for OpenApvConfig {
    fn default() -> Self {
        Self { threads: 0 }
    }
}

impl OpenApvConfig {
    /// Create a validated config clamping negative thread counts to `0` (`0..=i32::MAX`).
    pub fn new(threads: i64) -> Self {
        let clamped = threads.clamp(0, i32::MAX as i64) as i32;
        Self { threads: clamped }
    }
}

/// Decode statistics returned by an OpenAPV backend (`oapvd_stat_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct OapvDecodeStats {
    /// Number of frames decoded in the access unit (`stats.aui.num_frms`).
    pub num_frms: usize,
}

/// Backend trait abstracting the OpenAPV library (`oapvd_create`, `oapvd_decode`, `oapvd_delete`).
pub trait OpenApvBackend {
    /// Create/initialize the underlying decoder instance for `config`.
    fn create(&mut self, config: OpenApvConfig) -> VlcResult<()>;

    /// Decode an input bitstream packet into `imgb`, returning `OapvDecodeStats`.
    fn decode(&mut self, bitstream: &[u8], imgb: &OapvImgb) -> VlcResult<OapvDecodeStats>;

    /// Release backend resources (`oapvd_delete`).
    fn delete(&mut self);
}

/// Pure-Rust OpenAPV decoder state mirroring `struct oapv_sys` and `Decode`/`OpenAPVDecoder`.
pub struct OpenApvDecoder<B: OpenApvBackend> {
    backend: B,
    cs: i32,
    fmt_out: VideoFormat,
    closed: bool,
}

impl<B: OpenApvBackend> OpenApvDecoder<B> {
    /// Open and configure the APV decoder, mirroring `OpenAPVDecoder`.
    pub fn open(fmt_in: &VideoFormat, config: OpenApvConfig, mut backend: B) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_APV {
            return Err(VlcError::Unsupported(format!(
                "expected APV codec ({VLC_CODEC_APV}), got {}",
                fmt_in.codec
            )));
        }

        let extra_cfg = ApvExtraConfig::parse(&fmt_in.extra)?;
        let out_chroma = find_vlc_chroma(
            extra_cfg.profile_idc,
            extra_cfg.bit_depth_minus8,
            extra_cfg.chroma_format_idc,
        )
        .ok_or_else(|| {
            VlcError::Unsupported(format!(
                "unsupported APV chroma/profile: profile={} bit_depth_minus8={} chroma_format_idc={}",
                extra_cfg.profile_idc,
                extra_cfg.bit_depth_minus8,
                extra_cfg.chroma_format_idc
            ))
        })?;

        let cs = find_oapv_cs(out_chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("unmapped OpenAPV chroma {out_chroma}"))
        })?;

        backend.create(config)?;

        let primaries = if fmt_in.primaries == VideoColorPrimaries::Undef {
            iso_23001_8_cp_to_vlc_primaries(extra_cfg.color_primaries)
        } else {
            fmt_in.primaries
        };
        let transfer = if fmt_in.transfer == VideoTransferFunc::Undef {
            iso_23001_8_tc_to_vlc_xfer(extra_cfg.transfer_characteristics)
        } else {
            fmt_in.transfer
        };
        let space = if fmt_in.space == VideoColorSpace::Undef {
            iso_23001_8_mc_to_vlc_coeffs(extra_cfg.matrix_coefficients)
        } else {
            fmt_in.space
        };
        let color_range = if fmt_in.color_range == VideoColorRange::Undef {
            if extra_cfg.full_range_flag {
                VideoColorRange::Full
            } else {
                VideoColorRange::Limited
            }
        } else {
            fmt_in.color_range
        };

        let fmt_out = VideoFormat {
            codec: out_chroma,
            chroma: out_chroma,
            width: extra_cfg.frame_width,
            height: extra_cfg.frame_height,
            primaries,
            transfer,
            space,
            color_range,
            extra: Vec::new(),
        };

        // Validate output video picture geometry upfront (`decoder_UpdateVideoOutput` check).
        if let Err(err) = Picture::from_format(&fmt_out) {
            backend.delete();
            return Err(err);
        }

        Ok(Self {
            backend,
            cs,
            fmt_out,
            closed: false,
        })
    }

    /// Output `VideoFormat` negotiated during `open`.
    pub fn fmt_out(&self) -> &VideoFormat {
        &self.fmt_out
    }

    /// OpenAPV color-space code (`sys->cs`).
    pub fn color_space_code(&self) -> i32 {
        self.cs
    }

    /// Allocate a picture buffer wrapped in `OapvImgb`, mirroring `GetImage`.
    pub fn get_image(&self) -> VlcResult<OapvImgb> {
        let pic = Picture::from_format(&self.fmt_out)?;
        OapvImgb::from_picture(pic, self.cs)
    }

    /// Decode a packet (`Some(frame)`) or drain (`None`), mirroring `Decode`.
    pub fn decode(&mut self, block: Option<&VlcFrame>) -> VlcResult<Vec<Picture>> {
        let Some(block) = block else {
            // Drain: nothing to do (returns VLCDEC_SUCCESS).
            return Ok(Vec::new());
        };
        if self.closed {
            return Err(VlcError::Generic("decoder is closed".into()));
        }

        let imgb = self.get_image()?;
        let stats = match self.backend.decode(&block.data, &imgb) {
            Ok(s) => s,
            Err(err) => {
                imgb.release();
                return Err(err);
            }
        };

        if stats.num_frms > 1 {
            imgb.release();
            return Err(VlcError::Generic(format!(
                "unexpected decoded frame count: {}",
                stats.num_frms
            )));
        }

        let mut output = Vec::new();
        if stats.num_frms == 1 {
            if let Some(mut decoded) = imgb.hold_picture() {
                decoded.date = if block.pts != VLC_TICK_INVALID {
                    block.pts
                } else {
                    block.dts
                };
                output.push(decoded);
            }
            imgb.release();
        } else {
            // Even if 0 frames were emitted, release the initial GetImage ref.
            imgb.release();
        }

        Ok(output)
    }

    /// Close the decoder and release backend resources, mirroring `CloseAPVDecoder`.
    pub fn close(mut self) {
        if !self.closed {
            self.backend.delete();
            self.closed = true;
        }
    }
}

impl<B: OpenApvBackend> Drop for OpenApvDecoder<B> {
    fn drop(&mut self) {
        if !self.closed {
            self.backend.delete();
            self.closed = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockState {
        created_threads: Option<i32>,
        deleted: bool,
    }

    struct MockApvBackend {
        state: Arc<Mutex<MockState>>,
        frames_per_call: usize,
        fail_decode: bool,
    }

    impl MockApvBackend {
        fn new(frames_per_call: usize, state: Arc<Mutex<MockState>>) -> Self {
            Self {
                state,
                frames_per_call,
                fail_decode: false,
            }
        }
    }

    impl OpenApvBackend for MockApvBackend {
        fn create(&mut self, config: OpenApvConfig) -> VlcResult<()> {
            self.state.lock().unwrap().created_threads = Some(config.threads);
            Ok(())
        }

        fn decode(&mut self, bitstream: &[u8], imgb: &OapvImgb) -> VlcResult<OapvDecodeStats> {
            if self.fail_decode {
                return Err(VlcError::Generic("decoding error -1".into()));
            }
            imgb.with_picture_mut(|pic| {
                if let Some(plane0) = pic.planes.first_mut() {
                    let n = plane0.pixels.len().min(bitstream.len());
                    plane0.pixels[..n].copy_from_slice(&bitstream[..n]);
                }
            });
            Ok(OapvDecodeStats {
                num_frms: self.frames_per_call,
            })
        }

        fn delete(&mut self) {
            self.state.lock().unwrap().deleted = true;
        }
    }

    fn build_apv_extradata(
        profile_idc: u8,
        width: u32,
        height: u32,
        chroma_format_idc: u8,
        bit_depth_minus8: u8,
        color_info: Option<(u8, u8, u8, bool)>,
    ) -> Vec<u8> {
        let mut out = Vec::new();
        out.push(1); // configurationVersion
        out.push(1); // number_of_configuration_entry
        out.push(0); // pbu_type
        out.push(1); // number_of_frame_info
        let color_flag: u8 = if color_info.is_some() { 0b0000_0010 } else { 0 };
        out.push(color_flag); // 6 reserved + color_description_present_flag + capture_time_distance_ignored
        out.push(profile_idc);
        out.push(0); // level_idc
        out.push(0); // band_idc
        out.extend_from_slice(&width.to_be_bytes());
        out.extend_from_slice(&height.to_be_bytes());
        out.push(((chroma_format_idc & 0x0F) << 4) | (bit_depth_minus8 & 0x0F));
        out.push(0); // capture_time_distance
        if let Some((cp, tc, mc, full_range)) = color_info {
            out.push(cp);
            out.push(tc);
            out.push(mc);
            out.push(if full_range { 0x80 } else { 0x00 });
        }
        out
    }

    #[test]
    fn test_find_vlc_chroma_and_oapv_cs() {
        assert_eq!(find_vlc_chroma(33, 2, 2), Some(VLC_CODEC_I422_10L));
        assert_eq!(find_vlc_chroma(44, 4, 2), Some(VLC_CODEC_I422_12L));
        assert_eq!(find_vlc_chroma(55, 2, 3), Some(VLC_CODEC_I444_10L));
        assert_eq!(find_vlc_chroma(66, 4, 3), Some(VLC_CODEC_I444_12L));
        assert_eq!(find_vlc_chroma(0, 8, 0), Some(VLC_CODEC_GREY_16L));
        assert_eq!(find_vlc_chroma(0, 8, 2), Some(VLC_CODEC_I422_16L));
        assert_eq!(find_vlc_chroma(0, 8, 3), Some(VLC_CODEC_I444_16L));
        assert_eq!(find_vlc_chroma(33, 4, 2), None);
        assert_eq!(
            find_oapv_cs(VLC_CODEC_I422_10L),
            Some(oapv_cs_set(OAPV_CF_YCBCR422, 10, 0))
        );
        assert_eq!(
            find_oapv_cs(VLC_CODEC_GREY_16L),
            Some(oapv_cs_set(OAPV_CF_YCBCR400, 16, 0))
        );
    }

    #[test]
    fn test_iso_color_mappings() {
        assert_eq!(
            iso_23001_8_cp_to_vlc_primaries(1),
            VideoColorPrimaries::Bt709
        );
        assert_eq!(
            iso_23001_8_cp_to_vlc_primaries(9),
            VideoColorPrimaries::Bt2020
        );
        assert_eq!(
            iso_23001_8_cp_to_vlc_primaries(22),
            VideoColorPrimaries::Bt601_625
        );
        assert_eq!(
            iso_23001_8_tc_to_vlc_xfer(16),
            VideoTransferFunc::SmpteSt2084
        );
        assert_eq!(iso_23001_8_tc_to_vlc_xfer(18), VideoTransferFunc::Hlg);
        assert_eq!(iso_23001_8_mc_to_vlc_coeffs(9), VideoColorSpace::Bt2020);
        assert_eq!(iso_23001_8_mc_to_vlc_coeffs(6), VideoColorSpace::Bt601);
    }

    #[test]
    fn test_open_decode_drain_and_timestamps() {
        let extra = build_apv_extradata(33, 16, 8, 2, 2, Some((9, 16, 9, true)));
        let fmt_in = VideoFormat {
            codec: VLC_CODEC_APV,
            width: 16,
            height: 8,
            extra,
            ..VideoFormat::default()
        };

        let state = Arc::new(Mutex::new(MockState::default()));
        let mut dec = OpenApvDecoder::open(
            &fmt_in,
            OpenApvConfig::new(4),
            MockApvBackend::new(1, Arc::clone(&state)),
        )
        .expect("decoder should open cleanly");

        assert_eq!(state.lock().unwrap().created_threads, Some(4));
        assert_eq!(dec.fmt_out().codec, VLC_CODEC_I422_10L);
        assert_eq!(dec.fmt_out().width, 16);
        assert_eq!(dec.fmt_out().height, 8);
        assert_eq!(dec.fmt_out().primaries, VideoColorPrimaries::Bt2020);
        assert_eq!(dec.fmt_out().transfer, VideoTransferFunc::SmpteSt2084);
        assert_eq!(dec.fmt_out().space, VideoColorSpace::Bt2020);
        assert_eq!(dec.fmt_out().color_range, VideoColorRange::Full);
        assert_eq!(
            dec.color_space_code(),
            oapv_cs_set(OAPV_CF_YCBCR422, 10, 0)
        );

        // Drain returns empty without error.
        assert!(dec.decode(None).expect("drain ok").is_empty());

        // Packet with valid PTS prefers PTS; packet with invalid PTS falls back to DTS.
        let mut frame_pts = VlcFrame::new(vec![0xAA, 0xBB, 0xCC, 0xDD]);
        frame_pts.pts = vlc_tick_from_ms(120);
        frame_pts.dts = vlc_tick_from_ms(100);
        let pics = dec.decode(Some(&frame_pts)).expect("decode pts ok");
        assert_eq!(pics.len(), 1);
        assert_eq!(pics[0].date, vlc_tick_from_ms(120));
        assert_eq!(pics[0].planes.len(), 3);
        assert_eq!(&pics[0].planes[0].pixels[..4], &[0xAA, 0xBB, 0xCC, 0xDD]);

        let mut frame_dts = VlcFrame::new(vec![0x11, 0x22]);
        frame_dts.pts = VLC_TICK_INVALID;
        frame_dts.dts = vlc_tick_from_ms(200);
        let pics2 = dec.decode(Some(&frame_dts)).expect("decode dts ok");
        assert_eq!(pics2.len(), 1);
        assert_eq!(pics2[0].date, vlc_tick_from_ms(200));

        dec.close();
        assert!(state.lock().unwrap().deleted);
    }

    #[test]
    fn test_imgb_refcount_and_extradata_errors() {
        let fmt = VideoFormat {
            chroma: VLC_CODEC_GREY_10L,
            width: 8,
            height: 4,
            ..VideoFormat::default()
        };
        let pic = Picture::from_format(&fmt).unwrap();
        let imgb = OapvImgb::from_picture(pic, oapv_cs_set(OAPV_CF_YCBCR400, 10, 0)).unwrap();
        assert_eq!(imgb.getref(), 1);
        assert_eq!(imgb.addref(), 1);
        assert_eq!(imgb.getref(), 2);
        assert_eq!(imgb.release(), 1);
        assert!(imgb.hold_picture().is_some());
        assert_eq!(imgb.release(), 0);
        assert!(imgb.hold_picture().is_none());

        // Unsupported configurationVersion != 1.
        let mut bad_ver = build_apv_extradata(33, 16, 8, 2, 2, None);
        bad_ver[0] = 2;
        assert!(matches!(
            ApvExtraConfig::parse(&bad_ver),
            Err(VlcError::Unsupported(_))
        ));

        // Non-APV input codec rejected.
        let wrong_fmt = VideoFormat {
            codec: VLC_CODEC_I422_10L,
            ..VideoFormat::default()
        };
        assert!(matches!(
            OpenApvDecoder::open(
                &wrong_fmt,
                OpenApvConfig::default(),
                MockApvBackend::new(1, Arc::new(Mutex::new(MockState::default())))
            ),
            Err(VlcError::Unsupported(_))
        ));

        // Decode error propagates cleanly.
        let extra = build_apv_extradata(33, 8, 4, 2, 2, None);
        let ok_fmt = VideoFormat {
            codec: VLC_CODEC_APV,
            width: 8,
            height: 4,
            extra,
            ..VideoFormat::default()
        };
        let mut failing_backend = MockApvBackend::new(1, Arc::new(Mutex::new(MockState::default())));
        failing_backend.fail_decode = true;
        let mut dec =
            OpenApvDecoder::open(&ok_fmt, OpenApvConfig::default(), failing_backend).unwrap();
        let pkt = VlcFrame::new(vec![0x01, 0x02]);
        assert!(matches!(dec.decode(Some(&pkt)), Err(VlcError::Generic(_))));
    }
}
