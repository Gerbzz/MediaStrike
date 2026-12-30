//! Pure-Rust port of `videolan/vlc` `modules/mux/mp4/libmp4mux.c` (and `libmp4mux.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/mux/mp4/libmp4mux.c` (~2,590 LOC) and `libmp4mux.h`
//! - Authors: Laurent Aimar, Gildas Bazin, and VLC authors / VideoLAN
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)
//!
//! Implements ISOBMFF / QuickTime (`.mp4` / `.mov`) track management, edit lists,
//! sample tables (`stbl`, `stsd`, `stts`, `ctts`, `stsc`, `stsz`, `stco`, `co64`, `stss`),
//! codec descriptor boxes (`esds`, `avcC`, `hvcC`, `vvcC`, `dOps`, `dfLa`, `damr`, `d263`,
//! `SMI `, `wave`, `enda`, `frma`, `wfex`, `fiel`, `colr`, `mdcv`, `clli`, `srat`),
//! `ftyp` and `moov` (`mvhd`, `trak`, `tkhd`, `edts`, `mdia`, `mdhd`, `hdlr`, `minf`,
//! `smhd`, `vmhd`, `gmhd`, `dinf`, `udta`, `mvex`, `mehd`, `trex`) box generation,
//! and muxer capability checking (`mp4mux_can_mux`).

#![allow(non_camel_case_types, non_snake_case, dead_code)]

use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Package identifier string written into the `©enc` user-data atom.
pub const PACKAGE_STRING: &str = "VLC media player";

/// `VLC_FRAME_FLAG_TYPE_I` / `BLOCK_FLAG_TYPE_I` (`include/vlc_frame.h`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
/// `VLC_FRAME_FLAG_PRIVATE_SHIFT` (`include/vlc_frame.h`).
pub const BLOCK_FLAG_PRIVATE_SHIFT: u32 = 24;
/// Private muxer boundary flag (`libmp4mux.h`).
pub const MP4_MUX_BLOCK_FLAG_BOUNDARY: u32 = 0x1 << BLOCK_FLAG_PRIVATE_SHIFT;
/// Private muxer sync flag (`libmp4mux.h`).
pub const MP4_MUX_BLOCK_FLAG_SYNC: u32 = 0x2 << BLOCK_FLAG_PRIVATE_SHIFT;

/// Default subtitle font size (`include/vlc_text_style.h`).
pub const STYLE_DEFAULT_FONT_SIZE: u8 = 20;

/// TTML namespaces (`modules/codec/ttml/ttml.h`).
pub const TT_NS: &str = "http://www.w3.org/ns/ttml";
pub const TT_NS_STYLING: &str = "http://www.w3.org/ns/ttml#styling";

/// Epoch offset between 1904-01-01 (MP4/MOV epoch) and 1970-01-01 (Unix epoch) in seconds.
pub const MP4_EPOCH_OFFSET_SECS: i64 = 2_082_844_800;

// -----------------------------------------------------------------------------
// FourCC Codec and Brand Constants (`vlc_fourcc.h` & `libmp4.h`)
// -----------------------------------------------------------------------------

pub const fn fcc(bytes: [u8; 4]) -> VlcFourcc {
    VlcFourcc::from_bytes(bytes)
}

pub const BRAND_3GP4: VlcFourcc = fcc(*b"3gp4");
pub const BRAND_3GP5: VlcFourcc = fcc(*b"3gp5");
pub const BRAND_3GP6: VlcFourcc = fcc(*b"3gp6");
pub const BRAND_3GP7: VlcFourcc = fcc(*b"3gp7");
pub const BRAND_ISML: VlcFourcc = fcc(*b"isml");
pub const BRAND_ISOM: VlcFourcc = fcc(*b"isom");
pub const BRAND_ISO2: VlcFourcc = fcc(*b"iso2");
pub const BRAND_ISO6: VlcFourcc = fcc(*b"iso6");
pub const BRAND_QT__: VlcFourcc = fcc(*b"qt  ");
pub const BRAND_F4V: VlcFourcc = fcc(*b"f4v ");
pub const BRAND_DASH: VlcFourcc = fcc(*b"dash");
pub const BRAND_SMOO: VlcFourcc = fcc(*b"smoo");
pub const BRAND_MP41: VlcFourcc = fcc(*b"mp41");
pub const BRAND_AV01: VlcFourcc = fcc(*b"av01");
pub const BRAND_AVC1: VlcFourcc = fcc(*b"avc1");
pub const BRAND_M4A: VlcFourcc = fcc(*b"M4A ");
pub const BRAND_HEVC: VlcFourcc = fcc(*b"hevc");

pub const VLC_CODEC_UNKNOWN: VlcFourcc = fcc(*b"undf");

// Video codecs
pub const VLC_CODEC_MPGV: VlcFourcc = fcc(*b"mpgv");
pub const VLC_CODEC_MP1V: VlcFourcc = fcc(*b"mp1v");
pub const VLC_CODEC_MP2V: VlcFourcc = fcc(*b"mp2v");
pub const VLC_CODEC_MP4V: VlcFourcc = fcc(*b"mp4v");
pub const VLC_CODEC_DIV1: VlcFourcc = fcc(*b"DIV1");
pub const VLC_CODEC_DIV2: VlcFourcc = fcc(*b"DIV2");
pub const VLC_CODEC_DIV3: VlcFourcc = fcc(*b"DIV3");
pub const VLC_CODEC_SVQ1: VlcFourcc = fcc(*b"SVQ1");
pub const VLC_CODEC_SVQ3: VlcFourcc = fcc(*b"SVQ3");
pub const VLC_CODEC_H264: VlcFourcc = fcc(*b"h264");
pub const VLC_CODEC_H263: VlcFourcc = fcc(*b"h263");
pub const VLC_CODEC_HEVC: VlcFourcc = fcc(*b"hevc");
pub const VLC_CODEC_VVC: VlcFourcc = fcc(*b"h266");
pub const VLC_CODEC_AV1: VlcFourcc = fcc(*b"av01");
pub const VLC_CODEC_MJPG: VlcFourcc = fcc(*b"MJPG");
pub const VLC_CODEC_MJPGB: VlcFourcc = fcc(*b"mjpb");
pub const VLC_CODEC_VC1: VlcFourcc = fcc(*b"VC-1");
pub const VLC_CODEC_YV12: VlcFourcc = fcc(*b"YV12");
pub const VLC_CODEC_YUV4: VlcFourcc = fcc(*b"yuv4");
pub const VLC_CODEC_UYVY: VlcFourcc = fcc(*b"UYVY");
pub const VLC_CODEC_YUYV: VlcFourcc = fcc(*b"YUY2");
pub const VLC_CODEC_V210: VlcFourcc = fcc(*b"v210");
pub const VLC_CODEC_V308: VlcFourcc = fcc(*b"v308");
pub const VLC_CODEC_V408: VlcFourcc = fcc(*b"v408");
pub const VLC_CODEC_V410: VlcFourcc = fcc(*b"v410");

// Audio codecs
pub const VLC_CODEC_MPGA: VlcFourcc = fcc(*b"mpga");
pub const VLC_CODEC_MP2: VlcFourcc = fcc(*b"mp2 ");
pub const VLC_CODEC_MP3: VlcFourcc = fcc(*b"mp3 ");
pub const VLC_CODEC_MP4A: VlcFourcc = fcc(*b"mp4a");
pub const VLC_CODEC_A52: VlcFourcc = fcc(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = fcc(*b"eac3");
pub const VLC_CODEC_DTS: VlcFourcc = fcc(*b"dts ");
pub const VLC_CODEC_WMAP: VlcFourcc = fcc(*b"WMAP");
pub const VLC_CODEC_FLAC: VlcFourcc = fcc(*b"flac");
pub const VLC_CODEC_OPUS: VlcFourcc = fcc(*b"Opus");
pub const VLC_CODEC_AMR_NB: VlcFourcc = fcc(*b"samr");
pub const VLC_CODEC_AMR_WB: VlcFourcc = fcc(*b"sawb");
pub const VLC_CODEC_ALAW: VlcFourcc = fcc(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = fcc(*b"mlaw");
pub const VLC_CODEC_U8: VlcFourcc = fcc(*b"u8  ");
pub const VLC_CODEC_S16L: VlcFourcc = fcc(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = fcc(*b"s16b");
pub const VLC_CODEC_S24L: VlcFourcc = fcc(*b"s24l");
pub const VLC_CODEC_S24B: VlcFourcc = fcc(*b"s24b");
pub const VLC_CODEC_S32L: VlcFourcc = fcc(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = fcc(*b"s32b");
pub const VLC_CODEC_F32L: VlcFourcc = fcc(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = fcc(*b"f32b");
pub const VLC_CODEC_F64L: VlcFourcc = fcc(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = fcc(*b"f64b");

// Subtitle codecs
pub const VLC_CODEC_SPU: VlcFourcc = fcc(*b"spu ");
pub const VLC_CODEC_SUBT: VlcFourcc = fcc(*b"subt");
pub const VLC_CODEC_QTXT: VlcFourcc = fcc(*b"qtxt");
pub const VLC_CODEC_TX3G: VlcFourcc = fcc(*b"tx3g");
pub const VLC_CODEC_TTML: VlcFourcc = fcc(*b"stpp");
pub const VLC_CODEC_WEBVTT: VlcFourcc = fcc(*b"wvtt");

// H.264 profiles
pub const PROFILE_H264_BASELINE: u8 = 66;
pub const PROFILE_H264_MAIN: u8 = 77;
pub const PROFILE_H264_EXTENDED: u8 = 88;
pub const PROFILE_H264_HIGH: u8 = 100;
pub const PROFILE_H264_HIGH_10: u8 = 110;
pub const PROFILE_H264_HIGH_422: u8 = 122;
pub const PROFILE_H264_HIGH_444: u8 = 144;
pub const PROFILE_H264_HIGH_444_PREDICTIVE: u8 = 244;
pub const PROFILE_H264_CAVLC_INTRA: u8 = 44;
pub const PROFILE_H264_SVC_BASELINE: u8 = 83;
pub const PROFILE_H264_SVC_HIGH: u8 = 86;
pub const PROFILE_H264_MVC_MULTIVIEW_HIGH: u8 = 118;
pub const PROFILE_H264_MVC_STEREO_HIGH: u8 = 128;
pub const PROFILE_H264_MFC_HIGH: u8 = 134;
pub const PROFILE_H264_MVC_MULTIVIEW_DEPTH_HIGH: u8 = 138;
pub const PROFILE_H264_MVC_ENHANCED_MULTIVIEW_DEPTH_HIGH: u8 = 139;

const H264_SPS_ID_MAX: u32 = 31;
const H264_NAL_SLICE_IDR: u8 = 5;
const H264_NAL_SPS: u8 = 7;
const H264_NAL_PPS: u8 = 8;
const H264_NAL_SPS_EXT: u8 = 13;

// HEVC NAL types & limits
const HEVC_VPS_ID_MAX: u32 = 15;
const HEVC_SPS_ID_MAX: u32 = 15;
const HEVC_NAL_VPS: u8 = 32;
const HEVC_NAL_SPS: u8 = 33;
const HEVC_NAL_PPS: u8 = 34;
const HEVC_NAL_PREF_SEI: u8 = 39;
const HEVC_NAL_SUFF_SEI: u8 = 40;
const HEVC_MIN_HVCC_SIZE: usize = 23;
const HEVC_MAX_NUM_VPS: usize = 16;
const HEVC_MAX_NUM_SPS: usize = 16;
const HEVC_MAX_NUM_PPS: usize = 64;
const HEVC_MAX_NUM_SEI: usize = 16;
const HEVC_MAX_SHORT_TERM_REF_PIC_SET: usize = 65;
const HEVC_MAX_LONG_TERM_REF_PIC_SET: usize = 33;

// H.266 (VVC) NAL types & limits
const H266_VPS_ID_MAX: usize = 15;
const H266_SPS_ID_MAX: usize = 15;
const H266_PPS_ID_MAX: usize = 63;
const H266_MAX_NUM_VPS: usize = H266_VPS_ID_MAX;
const H266_MAX_NUM_SPS: usize = H266_SPS_ID_MAX + 1;
const H266_MAX_NUM_PPS: usize = H266_PPS_ID_MAX + 1;
const H266_MAX_NUM_SEI: usize = 16;
const H266_MIN_CONSTRAINT_BITS: usize = 71;
const H266_MAX_CONSTRAINT_ADDITIONAL_BITS: usize = 256;
const H266_MAX_CONSTRAINT_BYTES: usize =
    (H266_MIN_CONSTRAINT_BITS + H266_MAX_CONSTRAINT_ADDITIONAL_BITS + 7) / 8;
const H266_MAX_NUM_PTL_SUBLAYERS: usize = 7;
const H266_MAX_NUM_SUB_PROFILES: usize = 256;

const H266_NAL_OPI: u8 = 12;
const H266_NAL_DCI: u8 = 13;
const H266_NAL_VPS: u8 = 14;
const H266_NAL_SPS: u8 = 15;
const H266_NAL_PPS: u8 = 16;
const H266_NAL_PREFIX_SEI: u8 = 23;
const H266_NAL_SUFFIX_SEI: u8 = 24;

// -----------------------------------------------------------------------------
// Public Formats & Muxer Types (`libmp4mux.h` & `vlc_es.h`)
// -----------------------------------------------------------------------------

/// Picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal = 0,
    HFlipped = 1,
    VFlipped = 2,
    Rotated180 = 3,
    Transposed = 4,
    Rotated270 = 5,
    Rotated90 = 6,
    AntiTransposed = 7,
}

/// Video color primaries (`video_color_primaries_t`).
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

/// Video transfer function (`video_transfer_func_t`).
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

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// SMPTE ST 2086 mastering display color volume.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoMasteringData {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub max_luminance: u32,
    pub min_luminance: u32,
}

/// CTA-861.3 content light level.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoLightingData {
    pub max_cll: u16,
    pub max_fall: u16,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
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
    pub orientation: VideoOrientation,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub mastering: VideoMasteringData,
    pub lighting: VideoLightingData,
}

/// Audio format description (`audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u16,
    pub chan_mode: u16,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bitspersample: u32,
    pub blockalign: u32,
    pub channels: u8,
}

/// DVD/SPU palette (`subs_format_t::spu`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpuFormat {
    pub palette: [u32; 16],
    pub has_palette: bool,
}

impl Default for SpuFormat {
    fn default() -> Self {
        Self {
            palette: [0; 16],
            has_palette: false,
        }
    }
}

/// Subtitle format description (`subs_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SubsFormat {
    pub spu: SpuFormat,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub bitrate: u32,
    pub language: Option<String>,
    pub extra: Vec<u8>,
    pub video: VideoFormat,
    pub audio: AudioFormat,
    pub subs: SubsFormat,
}

impl EsFormat {
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            ..Default::default()
        }
    }
}

/// Muxer option flags (`enum mp4mux_options`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Mp4MuxOptions(pub u32);

impl Mp4MuxOptions {
    pub const NONE: Self = Self(0);
    pub const FRAGMENTED: Self = Self(1 << 0);
    pub const QUICKTIME: Self = Self(1 << 1);
    pub const USE64BITEXT: Self = Self(1 << 2);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Track interlacing mode (`enum mp4mux_interlacing`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Mp4MuxInterlacing {
    #[default]
    None = 0,
    SingleField = 1,
    TopBottom = 2,
    BottomTop = 3,
}

/// Edit list entry (`mp4mux_edit_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Mp4MuxEdit {
    pub duration: VlcTick,
    pub start_time: VlcTick,
    pub start_offset: VlcTick,
}

/// Muxed sample record (`mp4mux_sample_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Mp4MuxSample {
    pub pos: u64,
    pub size: i32,
    pub pts_dts: VlcTick,
    pub length: VlcTick,
    pub flags: u32,
}

/// Optional logger callback/collector mirroring `vlc_object_t` debug/warn/err messages.
#[derive(Debug, Default, Clone)]
pub struct MuxLog {
    pub entries: Vec<(MuxLogLevel, String)>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MuxLogLevel {
    Debug,
    Warn,
    Error,
}

impl MuxLog {
    fn dbg(&mut self, msg: String) {
        self.entries.push((MuxLogLevel::Debug, msg));
    }
    fn warn(&mut self, msg: String) {
        self.entries.push((MuxLogLevel::Warn, msg));
    }
    fn err(&mut self, msg: String) {
        self.entries.push((MuxLogLevel::Error, msg));
    }
}

/// MP4/MOV box byte builder (`bo_t` from `include/vlc_boxes.h`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Bo {
    pub data: Vec<u8>,
}

impl Bo {
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            data: Vec::with_capacity(cap),
        }
    }

    pub fn size(&self) -> usize {
        self.data.len()
    }

    pub fn add_8(&mut self, val: u8) {
        self.data.push(val);
    }

    pub fn add_16be(&mut self, val: u16) {
        self.data.extend_from_slice(&val.to_be_bytes());
    }

    pub fn add_16le(&mut self, val: u16) {
        self.data.extend_from_slice(&val.to_le_bytes());
    }

    pub fn add_24be(&mut self, val: u32) {
        self.data.push(((val >> 16) & 0xff) as u8);
        self.data.push(((val >> 8) & 0xff) as u8);
        self.data.push((val & 0xff) as u8);
    }

    pub fn add_32be(&mut self, val: u32) {
        self.data.extend_from_slice(&val.to_be_bytes());
    }

    pub fn add_32le(&mut self, val: u32) {
        self.data.extend_from_slice(&val.to_le_bytes());
    }

    pub fn add_64be(&mut self, val: u64) {
        self.data.extend_from_slice(&val.to_be_bytes());
    }

    pub fn set_32be(&mut self, offset: usize, val: u32) {
        let bytes = val.to_be_bytes();
        if offset + 4 <= self.data.len() {
            self.data[offset..offset + 4].copy_from_slice(&bytes);
        }
    }

    pub fn swap_32be(&mut self, pos: usize, val: u32) {
        self.set_32be(pos, val);
    }

    pub fn add_mem(&mut self, bytes: &[u8]) {
        self.data.extend_from_slice(bytes);
    }

    pub fn add_fourcc_str(&mut self, fcc: &str) {
        let b = fcc.as_bytes();
        let mut buf = [0u8; 4];
        let n = b.len().min(4);
        buf[..n].copy_from_slice(&b[..n]);
        self.data.extend_from_slice(&buf);
    }

    pub fn add_fourcc_bytes(&mut self, fcc: [u8; 4]) {
        self.data.extend_from_slice(&fcc);
    }

    pub fn add_fourcc(&mut self, fcc: VlcFourcc) {
        self.data.extend_from_slice(&fcc.to_bytes());
    }
}

/// Allocate a new MP4/MOV box with a 4-byte size placeholder and 4-byte FourCC (`box_new`).
pub fn box_new(fcc: &str) -> Bo {
    let mut box_ = Bo::with_capacity(1024);
    box_.add_32be(0);
    box_.add_fourcc_str(fcc);
    box_
}

/// Allocate a new MP4/MOV box with a raw 4-byte tag (needed for non-UTF-8 QuickTime tags like `"\xa9req"` / `"\xa9enc"`).
pub fn box_new_bytes(fcc: [u8; 4]) -> Bo {
    let mut box_ = Bo::with_capacity(1024);
    box_.add_32be(0);
    box_.add_fourcc_bytes(fcc);
    box_
}

/// Allocate a new FullBox with version and 24-bit flags (`box_full_new`).
pub fn box_full_new(fcc: &str, version: u8, flags: u32) -> Bo {
    let mut box_ = box_new(fcc);
    box_.add_8(version);
    box_.add_24be(flags);
    box_
}

/// Write the finalized 32-bit big-endian box size at offset 0 (`box_fix`).
pub fn box_fix(box_: &mut Bo, size: u32) {
    box_.set_32be(0, size);
}

/// Finalize `child` and append it to `parent` (`box_gather`).
pub fn box_gather(parent: &mut Bo, child: Option<Bo>) {
    if let Some(mut child_box) = child {
        let sz = child_box.size() as u32;
        box_fix(&mut child_box, sz);
        parent.add_mem(&child_box.data);
    }
}

#[inline]
fn bo_add_mp4_tag_descr(box_: &mut Bo, tag: u8, size: u32) {
    box_.add_8(tag);
    for i in (1..=3).rev() {
        box_.add_8((((size >> (7 * i)) & 0x7f) as u8) | 0x80);
    }
    box_.add_8((size & 0x7f) as u8);
}

// -----------------------------------------------------------------------------
// Tick / Sample Conversion Helpers (`include/vlc_tick.h`)
// -----------------------------------------------------------------------------

#[inline]
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        0
    } else {
        CLOCK_FREQ * samples / (samp_rate as i64)
    }
}

#[inline]
pub const fn samples_from_vlc_tick(t: VlcTick, samp_rate: u32) -> i64 {
    t * (samp_rate as i64) / CLOCK_FREQ
}

// -----------------------------------------------------------------------------
// Track & Muxer Handle (`mp4mux_trackinfo_t` & `mp4mux_handle_t`)
// -----------------------------------------------------------------------------

/// Per-track muxer state (`mp4mux_trackinfo_t`).
#[derive(Debug, Clone)]
pub struct Mp4MuxTrackInfo {
    track_id: u32,
    fmt: EsFormat,

    // sample index
    samples: Vec<Mp4MuxSample>,
    sample_priv: Vec<u8>,

    // stats
    read_duration: VlcTick,
    timescale: u32,
    has_bframes: bool,
    interlace: Mp4MuxInterlacing,

    // frags
    trex_default_length: VlcTick,
    trex_default_size: u32,

    // edit list
    edits: Vec<Mp4MuxEdit>,
}

impl Mp4MuxTrackInfo {
    fn new(id: u32, fmt: &EsFormat, timescale: u32) -> Self {
        Self {
            track_id: id,
            fmt: fmt.clone(),
            samples: Vec::new(),
            sample_priv: Vec::new(),
            read_duration: 0,
            timescale,
            has_bframes: false,
            interlace: Mp4MuxInterlacing::None,
            trex_default_length: 0,
            trex_default_size: 0,
            edits: Vec::new(),
        }
    }

    pub fn add_edit(&mut self, new_edit: Mp4MuxEdit) -> bool {
        self.edits.push(new_edit);
        true
    }

    pub fn get_last_edit(&self) -> Option<&Mp4MuxEdit> {
        self.edits.last()
    }

    pub fn debug_edits(&self, log: &mut MuxLog) {
        for edit in &self.edits {
            log.dbg(format!(
                "tk {} elst media time {} duration {} offset {}",
                self.track_id, edit.start_time, edit.duration, edit.start_offset
            ));
        }
    }

    pub fn add_sample(&mut self, entry: Mp4MuxSample) -> bool {
        self.samples.push(entry);
        if !self.has_bframes && entry.pts_dts != 0 {
            self.has_bframes = true;
        }
        self.read_duration += entry.length.max(0);
        true
    }

    pub fn get_last_sample(&self) -> Option<&Mp4MuxSample> {
        self.samples.last()
    }

    pub fn get_sample_count(&self) -> usize {
        self.samples.len()
    }

    pub fn update_last_sample(&mut self, entry: Mp4MuxSample) {
        if let Some(last) = self.samples.last_mut() {
            self.read_duration -= last.length;
            self.read_duration += entry.length;
            *last = entry;
        }
    }

    pub fn get_default_sample_duration(&self) -> VlcTick {
        self.trex_default_length
    }

    pub fn get_default_sample_size(&self) -> u32 {
        self.trex_default_size
    }

    pub fn get_fmt(&self) -> &EsFormat {
        &self.fmt
    }

    pub fn has_bframes(&self) -> bool {
        self.has_bframes
    }

    pub fn set_has_bframes(&mut self) {
        self.has_bframes = true;
    }

    pub fn get_timescale(&self) -> u32 {
        self.timescale
    }

    pub fn get_duration(&self) -> VlcTick {
        self.read_duration
    }

    pub fn force_duration(&mut self, d: VlcTick) {
        self.read_duration = d;
    }

    pub fn get_id(&self) -> u32 {
        self.track_id
    }

    pub fn change_id(&mut self, id: u32) {
        self.track_id = id;
    }

    pub fn set_interlacing(&mut self, i: Mp4MuxInterlacing) {
        self.interlace = i;
    }

    pub fn get_interlacing(&self) -> Mp4MuxInterlacing {
        self.interlace
    }

    pub fn set_sample_priv(&mut self, data: Option<&[u8]>) -> VlcResult<()> {
        self.sample_priv.clear();
        if let Some(bytes) = data {
            if !bytes.is_empty() {
                self.sample_priv.extend_from_slice(bytes);
            }
        }
        Ok(())
    }

    pub fn has_sample_priv(&self) -> bool {
        !self.sample_priv.is_empty()
    }
}

/// Top-level MP4/MOV muxer state (`mp4mux_handle_t`).
#[derive(Debug, Clone)]
pub struct Mp4MuxHandle {
    options: Mp4MuxOptions,
    tracks: Vec<Mp4MuxTrackInfo>,
    major_brand: VlcFourcc,
    minor_brand: u32,
    extra_brands: Vec<VlcFourcc>,
}

impl Mp4MuxHandle {
    pub fn new(options: Mp4MuxOptions) -> Self {
        Self {
            options,
            tracks: Vec::new(),
            major_brand: VlcFourcc(0),
            minor_brand: 0,
            extra_brands: Vec::new(),
        }
    }

    pub fn set_64bit_ext(&mut self) {
        // QuickTime actually doesn't like the 64-bit extensions
        if self.options.contains(Mp4MuxOptions::QUICKTIME) {
            return;
        }
        self.options = self.options.union(Mp4MuxOptions::USE64BITEXT);
    }

    pub fn is_option(&self, option: Mp4MuxOptions) -> bool {
        (self.options.0 & option.0) != 0
    }

    pub fn set_brand(&mut self, major: VlcFourcc, minor: u32) {
        self.major_brand = major;
        self.minor_brand = minor;
        self.add_extra_brand(major);
    }

    pub fn add_extra_brand(&mut self, brand: VlcFourcc) {
        if !self.extra_brands.contains(&brand) {
            self.extra_brands.push(brand);
        }
    }

    fn add_extra_brand_for_format(&mut self, fmt: &EsFormat) {
        match fmt.codec {
            c if c == VLC_CODEC_H264 => self.add_extra_brand(BRAND_AVC1),
            c if c == VLC_CODEC_HEVC => self.add_extra_brand(BRAND_HEVC),
            c if c == VLC_CODEC_AV1 => {
                self.add_extra_brand(BRAND_AV01);
                self.add_extra_brand(BRAND_ISO6);
            }
            c if c == VLC_CODEC_MP3
                || c == VLC_CODEC_MP2
                || c == VLC_CODEC_MPGA
                || c == VLC_CODEC_MP4V
                || c == VLC_CODEC_DIV1
                || c == VLC_CODEC_DIV2
                || c == VLC_CODEC_DIV3
                || c == VLC_CODEC_H263 =>
            {
                self.add_extra_brand(BRAND_MP41);
            }
            c if c == VLC_CODEC_MP4A => {
                self.add_extra_brand(BRAND_MP41);
                if self.tracks.len() == 1 {
                    self.add_extra_brand(BRAND_M4A);
                }
            }
            _ => {}
        }
    }

    /// Add a track and return its index (or `None` if `id == 0`).
    pub fn add_track(&mut self, id: u32, fmt: &EsFormat, timescale: u32) -> Option<usize> {
        if id == 0 {
            return None;
        }
        let idx = self.tracks.len();
        self.tracks.push(Mp4MuxTrackInfo::new(id, fmt, timescale));
        self.add_extra_brand_for_format(fmt);
        Some(idx)
    }

    pub fn track(&self, idx: usize) -> Option<&Mp4MuxTrackInfo> {
        self.tracks.get(idx)
    }

    pub fn track_mut(&mut self, idx: usize) -> Option<&mut Mp4MuxTrackInfo> {
        self.tracks.get_mut(idx)
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    pub fn shift_samples(&mut self, offset: i64) {
        for track in &mut self.tracks {
            for sample in &mut track.samples {
                if offset >= 0 {
                    sample.pos = sample.pos.wrapping_add(offset as u64);
                } else {
                    sample.pos = sample.pos.wrapping_sub(offset.unsigned_abs());
                }
            }
        }
    }

    pub fn get_ftyp(&self) -> Bo {
        let mut box_ = box_new("ftyp");
        box_.add_fourcc(self.major_brand);
        box_.add_32be(self.minor_brand);
        for &brand in &self.extra_brands {
            box_.add_fourcc(brand);
        }
        let sz = box_.size() as u32;
        box_fix(&mut box_, sz);
        box_
    }

    pub fn get_moov(&mut self, log: Option<&mut MuxLog>, duration: VlcTick) -> Bo {
        self.get_moov_with_timestamp(log, duration, get_timestamp())
    }

    /// Deterministic variant of `get_moov` accepting an explicit MP4 timestamp (seconds since 1904-01-01).
    pub fn get_moov_with_timestamp(
        &mut self,
        mut log: Option<&mut MuxLog>,
        mut duration: VlcTick,
        timestamp: i64,
    ) -> Bo {
        let mut movie_timescale: u32 = 90_000;
        if self.tracks.len() == 1 {
            movie_timescale = self.tracks[0].timescale;
        }

        let mut moov = box_new("moov");
        let fragmented = self.options.contains(Mp4MuxOptions::FRAGMENTED);
        let use64 = self.options.contains(Mp4MuxOptions::USE64BITEXT);
        let is_mov = self.options.contains(Mp4MuxOptions::QUICKTIME);

        if duration == 0 && !fragmented {
            for track in &self.tracks {
                duration = duration.max(track.read_duration);
            }
            if let Some(l) = log.as_deref_mut() {
                l.dbg(format!("movie duration {}s", sec_from_vlc_tick(duration)));
            }
        }
        let movie_duration = samples_from_vlc_tick(duration, movie_timescale);

        // /moov/mvhd
        let mut mvhd = if !use64 {
            let mut b = box_full_new("mvhd", 0, 0);
            b.add_32be(timestamp as u32);
            b.add_32be(timestamp as u32);
            b.add_32be(movie_timescale);
            b.add_32be(movie_duration as u32);
            b
        } else {
            let mut b = box_full_new("mvhd", 1, 0);
            b.add_64be(timestamp as u64);
            b.add_64be(timestamp as u64);
            b.add_32be(movie_timescale);
            b.add_64be(movie_duration as u64);
            b
        };
        mvhd.add_32be(0x10000); // rate
        mvhd.add_16be(0x100); // volume
        mvhd.add_16be(0); // reserved
        mvhd.add_32be(0);
        mvhd.add_32be(0);

        let mut mvhd_matrix: [u32; 9] = [0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x4000_0000];
        for v in mvhd_matrix {
            mvhd.add_32be(v);
        }
        for _ in 0..6 {
            mvhd.add_32be(0);
        }

        let next_track_id: u32 = match self.tracks.last() {
            Some(last) if last.track_id < u32::MAX => last.track_id + 1,
            Some(_) => u32::MAX,
            None => 1,
        };
        mvhd.add_32be(next_track_id);
        box_gather(&mut moov, Some(mvhd));

        // First find video dimensions for SPU presentation fallback
        let video_dims_for_spu: (u32, u32) = self
            .tracks
            .iter()
            .find(|tk| tk.fmt.cat == EsCategory::Video)
            .map(|tk| (apply_ar_to_width(&tk.fmt.video), tk.fmt.video.visible_height))
            .unwrap_or((320, 200));

        for idx in 0..self.tracks.len() {
            let stream = &self.tracks[idx];
            let stream_duration: i64 = if !fragmented {
                samples_from_vlc_tick(stream.read_duration, movie_timescale)
            } else {
                0
            };

            let mut trak = box_new("trak");

            // /moov/trak/tkhd
            let tkhd_flags = if is_mov { 0x0f } else { 1 };
            let mut tkhd = if !use64 {
                let mut b = box_full_new("tkhd", 0, tkhd_flags);
                b.add_32be(timestamp as u32);
                b.add_32be(timestamp as u32);
                b.add_32be(stream.track_id);
                b.add_32be(0);
                b.add_32be(stream_duration as u32);
                b
            } else {
                let mut b = box_full_new("tkhd", 1, tkhd_flags);
                b.add_64be(timestamp as u64);
                b.add_64be(timestamp as u64);
                b.add_32be(stream.track_id);
                b.add_32be(0);
                b.add_64be(stream_duration as u64);
                b
            };
            tkhd.add_32be(0);
            tkhd.add_32be(0);
            tkhd.add_16be(0); // layer
            tkhd.add_16be(0); // pre-defined
            tkhd.add_16be(if stream.fmt.cat == EsCategory::Audio {
                0x100
            } else {
                0
            });
            tkhd.add_16be(0);

            matrix_apply_rotation(&stream.fmt, &mut mvhd_matrix);
            for v in mvhd_matrix {
                tkhd.add_32be(v);
            }

            match stream.fmt.cat {
                EsCategory::Audio => {
                    tkhd.add_32be(0);
                    tkhd.add_32be(0);
                }
                EsCategory::Video => {
                    tkhd.add_32be(apply_ar_to_width(&stream.fmt.video) << 16);
                    tkhd.add_32be(stream.fmt.video.visible_height << 16);
                }
                _ => {
                    tkhd.add_32be(video_dims_for_spu.0 << 16);
                    tkhd.add_32be(video_dims_for_spu.1 << 16);
                }
            }
            box_gather(&mut trak, Some(tkhd));

            // /moov/trak/edts and elst
            if let Some(edts) = get_edts(stream, movie_timescale, use64) {
                box_gather(&mut trak, Some(edts));
            }

            // /moov/trak/mdia
            let mut mdia = box_new("mdia");
            let media_dur = if movie_timescale != 0 {
                stream_duration * (stream.timescale as i64) / (movie_timescale as i64)
            } else {
                0
            };
            let mut mdhd = if !use64 {
                let mut b = box_full_new("mdhd", 0, 0);
                b.add_32be(timestamp as u32);
                b.add_32be(timestamp as u32);
                b.add_32be(stream.timescale);
                b.add_32be(media_dur as u32);
                b
            } else {
                let mut b = box_full_new("mdhd", 1, 0);
                b.add_64be(timestamp as u64);
                b.add_64be(timestamp as u64);
                b.add_32be(stream.timescale);
                b.add_64be(media_dur as u64);
                b
            };

            let lang_code: u16 = stream
                .fmt
                .language
                .as_deref()
                .map(encode_iso639_mp4_lang)
                .unwrap_or(0);
            mdhd.add_16be(lang_code);
            mdhd.add_16be(0);
            box_gather(&mut mdia, Some(mdhd));

            // handler reference
            let mut hdlr = box_full_new("hdlr", 0, 0);
            if is_mov {
                hdlr.add_fourcc_str("mhlr");
            } else {
                hdlr.add_32be(0);
            }

            match stream.fmt.cat {
                EsCategory::Audio => hdlr.add_fourcc_str("soun"),
                EsCategory::Video => hdlr.add_fourcc_str("vide"),
                EsCategory::Spu => {
                    if stream.fmt.codec == VLC_CODEC_TX3G {
                        hdlr.add_fourcc_str(if is_mov { "sbtl" } else { "text" });
                    } else if stream.fmt.codec == VLC_CODEC_TTML {
                        hdlr.add_fourcc_str("sbtl");
                    } else if stream.fmt.codec == VLC_CODEC_SPU {
                        hdlr.add_fourcc_str("subp");
                    } else {
                        hdlr.add_fourcc_str("text");
                    }
                }
                _ => hdlr.add_32be(0),
            }

            hdlr.add_32be(0);
            hdlr.add_32be(0);
            hdlr.add_32be(0);

            if is_mov {
                hdlr.add_8(12); // Pascal string length
            }
            match stream.fmt.cat {
                EsCategory::Audio => hdlr.add_mem(b"SoundHandler"),
                EsCategory::Video => hdlr.add_mem(b"VideoHandler"),
                _ => {
                    if stream.fmt.codec == VLC_CODEC_SPU {
                        let mut lang_buf = [0u8; 12];
                        if let Some(ref lang) = stream.fmt.language {
                            let bytes = lang.as_bytes();
                            let n = bytes.len().min(12);
                            lang_buf[..n].copy_from_slice(&bytes[..n]);
                        }
                        hdlr.add_mem(&lang_buf);
                    } else {
                        hdlr.add_mem(b"Text Handler");
                    }
                }
            }
            if !is_mov {
                hdlr.add_8(0); // NUL terminator for .mp4
            }
            box_gather(&mut mdia, Some(hdlr));

            // minf
            let mut minf = box_new("minf");
            if stream.fmt.cat == EsCategory::Audio {
                let mut smhd = box_full_new("smhd", 0, 0);
                smhd.add_16be(0);
                smhd.add_16be(0);
                box_gather(&mut minf, Some(smhd));
            } else if stream.fmt.cat == EsCategory::Video {
                let mut vmhd = box_full_new("vmhd", 0, 1);
                vmhd.add_16be(0);
                for _ in 0..3 {
                    vmhd.add_16be(0);
                }
                box_gather(&mut minf, Some(vmhd));
            } else if stream.fmt.cat == EsCategory::Spu
                && is_mov
                && (stream.fmt.codec == VLC_CODEC_SUBT
                    || stream.fmt.codec == VLC_CODEC_TX3G
                    || stream.fmt.codec == VLC_CODEC_QTXT)
            {
                let mut gmin = box_full_new("gmin", 0, 1);
                gmin.add_16be(0);
                for _ in 0..3 {
                    gmin.add_16be(0);
                }
                gmin.add_16be(0);
                gmin.add_16be(0);
                let mut gmhd = box_new("gmhd");
                box_gather(&mut gmhd, Some(gmin));
                box_gather(&mut minf, Some(gmhd));
            }

            // dinf -> dref -> url
            let mut dref = box_full_new("dref", 0, 0);
            dref.add_32be(1);
            let url = box_full_new("url ", 0, 0x01);
            box_gather(&mut dref, Some(url));
            let mut dinf = box_new("dinf");
            box_gather(&mut dinf, Some(dref));
            box_gather(&mut minf, Some(dinf));

            // stbl
            let stbl = get_stbl_box(
                log.as_deref_mut(),
                stream,
                is_mov,
                use64,
                fragmented,
            );
            box_gather(&mut minf, stbl);
            box_gather(&mut mdia, Some(minf));
            box_gather(&mut trak, Some(mdia));
            box_gather(&mut moov, Some(trak));
        }

        // User data tags
        box_gather(&mut moov, Some(get_udta_tag(&self.tracks)));

        // mvex when fragmented
        if fragmented {
            let mut mvex = box_new("mvex");
            if movie_duration != 0 {
                let mut mehd = box_full_new("mehd", if use64 { 1 } else { 0 }, 0);
                if use64 {
                    mehd.add_64be(movie_duration as u64);
                } else {
                    mehd.add_32be(movie_duration as u32);
                }
                box_gather(&mut mvex, Some(mehd));
            }

            for stream in &mut self.tracks {
                if let Some(first) = stream.samples.first() {
                    stream.trex_default_length = first.length;
                    stream.trex_default_size = first.size.max(0) as u32;
                } else {
                    stream.trex_default_length = 1;
                    stream.trex_default_size = 1;
                }

                let mut trex = box_full_new("trex", 0, 0);
                trex.add_32be(stream.track_id);
                trex.add_32be(1); // sample desc index
                trex.add_32be(samples_from_vlc_tick(
                    stream.trex_default_length,
                    stream.timescale,
                ) as u32);
                trex.add_32be(stream.trex_default_size);
                trex.add_32be(0); // sample flags
                box_gather(&mut mvex, Some(trex));
            }
            box_gather(&mut moov, Some(mvex));
        }

        let sz = moov.size() as u32;
        box_fix(&mut moov, sz);
        moov
    }
}

// -----------------------------------------------------------------------------
// Internal Box Builders & Codec Helpers
// -----------------------------------------------------------------------------

fn get_timestamp() -> i64 {
    let unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    unix + MP4_EPOCH_OFFSET_SECS
}

fn matrix_apply_rotation(fmt: &EsFormat, mvhd_matrix: &mut [u32; 9]) {
    let orientation = if fmt.cat == EsCategory::Video {
        fmt.video.orientation
    } else {
        VideoOrientation::Normal
    };

    let (a, b): (i32, i32) = match orientation {
        VideoOrientation::Rotated90 => (1, 0),
        VideoOrientation::Rotated180 => (0, -1),
        VideoOrientation::Rotated270 => (-1, 0),
        _ => (0, 1),
    };
    mvhd_matrix[1] = (a as u32) << 16;
    mvhd_matrix[0] = (b as u32) << 16;
    mvhd_matrix[3] = if mvhd_matrix[0] != 0 { 0 } else { 0x10000 };
    mvhd_matrix[4] = if mvhd_matrix[1] != 0 { 0 } else { 0x10000 };
}

fn add_edit(
    elst: &mut Bo,
    movie_scaled_duration: i64,
    media_scaled_time: i64,
    use64: bool,
) {
    if use64 {
        elst.add_64be(movie_scaled_duration as u64);
        elst.add_64be(media_scaled_time as u64);
    } else {
        elst.add_32be(movie_scaled_duration as u32);
        elst.add_32be(media_scaled_time as u32);
    }
    elst.add_16be(1);
    elst.add_16be(0);
}

fn get_edts(track: &Mp4MuxTrackInfo, movie_timescale: u32, use64: bool) -> Option<Bo> {
    if track.edits.is_empty() {
        return None;
    }

    let mut edts = box_new("edts");
    let mut elst = box_full_new("elst", if use64 { 1 } else { 0 }, 0);

    let mut total_edits = track.edits.len() as u32;
    for edit in &track.edits {
        if edit.start_offset != 0 {
            total_edits += 1;
        }
    }
    elst.add_32be(total_edits);

    for edit in &track.edits {
        if edit.start_offset != 0 {
            add_edit(
                &mut elst,
                samples_from_vlc_tick(edit.start_offset, movie_timescale),
                -1,
                use64,
            );
        }
        add_edit(
            &mut elst,
            samples_from_vlc_tick(edit.duration, movie_timescale),
            samples_from_vlc_tick(edit.start_time, track.timescale),
            use64,
        );
    }

    box_gather(&mut edts, Some(elst));
    Some(edts)
}

fn get_esds(track: &Mp4MuxTrackInfo) -> Bo {
    let mut palette_bytes = [0u8; 64];
    let extradata: &[u8] = if track.fmt.codec == VLC_CODEC_SPU && track.fmt.subs.spu.has_palette {
        for (i, &entry) in track.fmt.subs.spu.palette.iter().enumerate() {
            palette_bytes[i * 4..(i + 1) * 4].copy_from_slice(&entry.to_be_bytes());
        }
        &palette_bytes
    } else {
        &track.fmt.extra
    };

    let decoder_specific_info_size: u32 = if !extradata.is_empty() {
        5 + extradata.len() as u32
    } else {
        0
    };

    let mut esds = box_full_new("esds", 0, 0);

    let mut bitrate_avg: i64 = 0;
    let mut bitrate_max: i64 = 0;
    for sample in &track.samples {
        bitrate_avg += sample.size as i64;
        if sample.length > 0 {
            let bitrate = CLOCK_FREQ * 8 * (sample.size as i64) / sample.length;
            if bitrate > bitrate_max {
                bitrate_max = bitrate;
            }
        }
    }

    if track.read_duration > 0 {
        bitrate_avg = CLOCK_FREQ * 8 * bitrate_avg / track.read_duration;
    } else {
        bitrate_avg = 0;
    }
    if bitrate_max <= 1 {
        bitrate_max = 0x7fff_ffff;
    }

    // ES_Descriptor ISO/IEC 14496-1
    bo_add_mp4_tag_descr(&mut esds, 0x03, 3 + 5 + 13 + decoder_specific_info_size + 5 + 1);
    esds.add_16be(track.track_id as u16);
    esds.add_8(0x1f); // flags=0 | streamPriority=0x1f

    // DecoderConfigDescr ISO/IEC 14496-1
    bo_add_mp4_tag_descr(&mut esds, 0x04, 13 + decoder_specific_info_size);

    let object_profile_indication: u8 = match track.fmt.codec {
        c if c == VLC_CODEC_MP4V => 0x20, // Visual 14496-2
        c if c == VLC_CODEC_MPGV => {
            if track.fmt.original_fourcc == VLC_CODEC_MP1V {
                0x6a // Visual ISO/IEC 11172-2
            } else {
                0x61 // Visual 13818-2 Main Profile
            }
        }
        c if c == VLC_CODEC_MP2V => 0x61,
        c if c == VLC_CODEC_MP1V => 0x6a,
        c if c == VLC_CODEC_MP4A => 0x40, // Audio 14496-3
        c if c == VLC_CODEC_MP3 || c == VLC_CODEC_MP2 || c == VLC_CODEC_MPGA => {
            if track.fmt.audio.rate < 32_000 {
                0x69 // Audio 13818-3
            } else {
                0x6b // Audio 11172-3
            }
        }
        c if c == VLC_CODEC_DTS => 0xa9, // Core Substream
        c if c == VLC_CODEC_SPU => 0xe0, // NeroDigital SPU mapping
        _ => 0xfe,
    };

    let stream_type: u8 = match track.fmt.cat {
        EsCategory::Video => 0x04,
        EsCategory::Audio => 0x05,
        EsCategory::Spu => 0x0d,
        _ => 0x20,
    };

    esds.add_8(object_profile_indication);
    esds.add_8((stream_type << 2) | 1);
    esds.add_24be(1024 * 1024); // bufferSizeDB
    esds.add_32be(bitrate_max as u32);
    esds.add_32be(bitrate_avg as u32);

    if !extradata.is_empty() {
        bo_add_mp4_tag_descr(&mut esds, 0x05, extradata.len() as u32);
        esds.add_mem(extradata);
    }

    // SL_Descr mandatory
    bo_add_mp4_tag_descr(&mut esds, 0x06, 1);
    esds.add_8(0x02);

    esds
}

fn get_enda_tag(le: bool) -> Bo {
    let mut enda = box_new("enda");
    enda.add_16be(if le { 1 } else { 0 });
    enda
}

fn get_frma_tag(format: [u8; 4]) -> Bo {
    let mut frma = box_new("frma");
    frma.add_mem(&format);
    frma
}

fn get_wave_tag(fcc: [u8; 4], extraboxes: Vec<Option<Bo>>) -> Bo {
    let mut wave = box_new("wave");
    box_gather(&mut wave, Some(get_frma_tag(fcc)));
    for b in extraboxes {
        box_gather(&mut wave, b);
    }
    // Terminator atom
    wave.add_32be(8);
    wave.add_32be(0);
    wave
}

fn get_damr_tag(fmt: &EsFormat) -> Bo {
    let mut damr = box_new("damr");
    damr.add_fourcc_str("REFC");
    damr.add_8(0);
    if fmt.codec == VLC_CODEC_AMR_NB {
        damr.add_16be(0x81ff);
    } else {
        damr.add_16be(0x83ff);
    }
    damr.add_16be(0x1);
    damr
}

const OPUS_HEAD_SIZE: usize = 19;
const XIPH_LACING_SIZE: usize = 2;

/// Opus in ISOBMFF (`dOps` box from Ogg `OpusHead` extradata).
pub fn get_dops_tag(extra: &[u8]) -> Option<Bo> {
    let header = if extra.len() > XIPH_LACING_SIZE + OPUS_HEAD_SIZE
        && &extra[XIPH_LACING_SIZE..XIPH_LACING_SIZE + 8] == b"OpusHead"
    {
        let header_size = extra[1] as usize;
        if header_size > extra.len() - XIPH_LACING_SIZE {
            return None;
        }
        &extra[XIPH_LACING_SIZE..XIPH_LACING_SIZE + header_size]
    } else {
        if extra.len() < OPUS_HEAD_SIZE || &extra[..8] != b"OpusHead" {
            return None;
        }
        extra
    };

    if header.len() < OPUS_HEAD_SIZE {
        return None;
    }

    let channels = header[9];
    let mapping_family = header[18];
    if channels == 0 {
        return None;
    }

    let mut maptable_size: usize = 0;
    if mapping_family != 0 {
        if mapping_family > 2 && mapping_family != 255 {
            return None;
        }
        maptable_size = 2 + channels as usize;
        if header.len() < OPUS_HEAD_SIZE + maptable_size {
            return None;
        }
    }

    let mut dops = box_new("dOps");
    dops.add_8(0); // Version 0
    dops.add_8(channels);
    dops.add_16be(u16::from_le_bytes([header[10], header[11]])); // PreSkip
    dops.add_32be(u32::from_le_bytes([
        header[12], header[13], header[14], header[15],
    ])); // InputSampleRate
    dops.add_16be(u16::from_le_bytes([header[16], header[17]])); // OutputGain
    dops.add_8(mapping_family);
    if maptable_size > 0 {
        dops.add_mem(&header[OPUS_HEAD_SIZE..OPUS_HEAD_SIZE + maptable_size]);
    }
    Some(dops)
}

const FLAC_MAGIC_SIZE: usize = 4;
const FLAC_BLOCK_HEADER_SIZE: usize = 4;
const FLAC_STREAMINFO_SIZE: usize = 34;

fn flac_stream_info(extra: &[u8]) -> Option<&[u8]> {
    if extra.len() >= FLAC_MAGIC_SIZE && &extra[..FLAC_MAGIC_SIZE] == b"fLaC" {
        let rest = &extra[FLAC_MAGIC_SIZE..];
        if rest.len() < FLAC_BLOCK_HEADER_SIZE + FLAC_STREAMINFO_SIZE {
            return None;
        }
        if (rest[0] & 0x7f) != 0 {
            return None;
        }
        let block_len = ((rest[1] as usize) << 16) | ((rest[2] as usize) << 8) | (rest[3] as usize);
        if block_len != FLAC_STREAMINFO_SIZE {
            return None;
        }
        return Some(&rest[FLAC_BLOCK_HEADER_SIZE..FLAC_BLOCK_HEADER_SIZE + FLAC_STREAMINFO_SIZE]);
    }

    if extra.len() >= FLAC_STREAMINFO_SIZE {
        Some(&extra[..FLAC_STREAMINFO_SIZE])
    } else {
        None
    }
}

/// FLAC in ISOBMFF (`dfLa` box).
pub fn get_dfla_tag(extra: &[u8]) -> Option<Bo> {
    let streaminfo = flac_stream_info(extra)?;
    let mut dfla = box_new("dfLa");
    dfla.add_32be(0); // FullBox: version 0, flags 0
    dfla.add_8(0x80); // last-metadata-block=1, BLOCK_TYPE=0
    dfla.add_24be(FLAC_STREAMINFO_SIZE as u32);
    dfla.add_mem(streaminfo);
    Some(dfla)
}

fn get_d263_tag() -> Bo {
    let mut d263 = box_new("d263");
    d263.add_fourcc_str("VLC ");
    d263.add_16be(0xa);
    d263.add_8(0);
    d263
}

fn get_xxxx_tag(extra: &[u8], tag: &str) -> Bo {
    let mut b = box_new(tag);
    b.add_mem(extra);
    b
}

fn get_fiel_box(interlacing: Mp4MuxInterlacing) -> Bo {
    let mut b = box_new("fiel");
    let val: u16 = match interlacing {
        Mp4MuxInterlacing::None => 0x0100,
        Mp4MuxInterlacing::SingleField => 0x0200,
        Mp4MuxInterlacing::TopBottom => 0x0201,
        Mp4MuxInterlacing::BottomTop => 0x0206,
    };
    b.add_16be(val);
    b
}

/// ISO/IEC 23001-8 color primaries mapping (`iso_color_tables.h`).
pub fn vlc_primaries_to_iso_23001_8_cp(v: VideoColorPrimaries) -> u16 {
    match v {
        VideoColorPrimaries::Bt709 => 1,
        VideoColorPrimaries::Fcc1953 => 4,
        VideoColorPrimaries::Bt601_625 => 5,
        VideoColorPrimaries::Bt601_525 => 6,
        VideoColorPrimaries::Bt2020 => 9,
        VideoColorPrimaries::DciP3 => 12,
        VideoColorPrimaries::Undef => 2,
    }
}

/// ISO/IEC 23001-8 transfer characteristics mapping (`iso_color_tables.h`).
pub fn vlc_xfer_to_iso_23001_8_tc(v: VideoTransferFunc) -> u16 {
    match v {
        VideoTransferFunc::Bt709 => 1,
        VideoTransferFunc::Bt470M => 4,
        VideoTransferFunc::Bt470Bg => 5,
        VideoTransferFunc::Smpte240 => 7,
        VideoTransferFunc::Linear => 8,
        VideoTransferFunc::Srgb => 13,
        VideoTransferFunc::SmpteSt2084 => 16,
        VideoTransferFunc::Hlg => 18,
        VideoTransferFunc::Undef => 2,
    }
}

/// ISO/IEC 23001-8 matrix coefficients mapping (`iso_color_tables.h`).
pub fn vlc_coeffs_to_iso_23001_8_mc(v: VideoColorSpace) -> u16 {
    match v {
        VideoColorSpace::Bt709 => 1,
        VideoColorSpace::Bt601 => 5,
        VideoColorSpace::Bt2020 => 9,
        VideoColorSpace::Undef => 2,
    }
}

fn get_colr_box(vfmt: &VideoFormat, is_mov: bool) -> Bo {
    let mut b = box_new("colr");
    b.add_mem(if is_mov { b"nclc" } else { b"nclx" });
    b.add_16be(vlc_primaries_to_iso_23001_8_cp(vfmt.primaries));
    b.add_16be(vlc_xfer_to_iso_23001_8_tc(vfmt.transfer));
    b.add_16be(vlc_coeffs_to_iso_23001_8_mc(vfmt.space));
    b.add_8(if vfmt.color_range == VideoColorRange::Full {
        0x80
    } else {
        0x00
    });
    b
}

fn get_mdcv(vfmt: &VideoFormat) -> Option<Bo> {
    if vfmt.mastering.max_luminance == 0 {
        return None;
    }
    let mut b = box_new("mdcv");
    for p in vfmt.mastering.primaries {
        b.add_16be(p);
    }
    b.add_16be(vfmt.mastering.white_point[0]);
    b.add_16be(vfmt.mastering.white_point[1]);
    b.add_32be(vfmt.mastering.max_luminance);
    b.add_32be(vfmt.mastering.min_luminance);
    Some(b)
}

fn get_clli(vfmt: &VideoFormat) -> Option<Bo> {
    if vfmt.lighting.max_fall == 0 {
        return None;
    }
    let mut b = box_new("clli");
    b.add_16be(vfmt.lighting.max_cll);
    b.add_16be(vfmt.lighting.max_fall);
    Some(b)
}

// -----------------------------------------------------------------------------
// Annex-B & RBSP Bitstream Helpers (H.264 / HEVC / H.266 DCR Construction)
// -----------------------------------------------------------------------------

fn find_annexb_startcode(data: &[u8], from: usize) -> Option<usize> {
    if data.len() < from + 3 {
        return None;
    }
    for i in from..=data.len() - 3 {
        if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            return Some(if i > from && data[i - 1] == 0 {
                i - 1
            } else {
                i
            });
        }
    }
    None
}

fn strip_annexb_startcode(slice: &[u8]) -> Option<&[u8]> {
    let mut bitflow: u32 = 0;
    let mut idx = 0;
    while idx < slice.len() && slice[idx] <= 1 {
        bitflow = (bitflow << 1) | u32::from(slice[idx] == 0);
        idx += 1;
        if (bitflow & 0x01) == 0 {
            if (bitflow & 0x06) == 0x06 {
                return Some(&slice[idx..]);
            }
            return None;
        }
    }
    None
}

fn annexb_iterate_nals(data: &[u8]) -> Vec<&[u8]> {
    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(start) = find_annexb_startcode(data, pos) {
        let search_after = (start + 3).min(data.len());
        let mut end = find_annexb_startcode(data, search_after).unwrap_or(data.len());
        while end > start && data[end - 1] == 0 {
            end -= 1;
        }
        if let Some(stripped) = strip_annexb_startcode(&data[start..end]) {
            out.push(stripped);
        }
        pos = end;
    }
    out
}

/// Remove RBSP emulation prevention bytes (`0x00 0x00 0x03` -> `0x00 0x00`).
fn unescape_rbsp(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut zeros = 0u8;
    for &b in data {
        if zeros == 2 && b == 0x03 {
            zeros = 0;
            continue;
        }
        if b == 0x00 {
            zeros = zeros.saturating_add(1);
        } else {
            zeros = 0;
        }
        out.push(b);
    }
    out
}

struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
    error: bool,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            bit_pos: 0,
            error: false,
        }
    }

    fn read_bit(&mut self) -> u32 {
        let byte_idx = self.bit_pos / 8;
        if byte_idx >= self.data.len() {
            self.error = true;
            return 0;
        }
        let shift = 7 - (self.bit_pos % 8);
        self.bit_pos += 1;
        ((self.data[byte_idx] >> shift) & 1) as u32
    }

    fn read(&mut self, bits: usize) -> u32 {
        let mut val = 0u32;
        for _ in 0..bits {
            val = (val << 1) | self.read_bit();
        }
        val
    }

    fn skip(&mut self, bits: usize) {
        if self.bit_pos + bits > self.data.len() * 8 {
            self.error = true;
            self.bit_pos = self.data.len() * 8;
        } else {
            self.bit_pos += bits;
        }
    }

    fn read_ue(&mut self) -> u32 {
        let mut zeros = 0usize;
        while !self.error && self.read_bit() == 0 {
            zeros += 1;
            if zeros >= 31 {
                self.error = true;
                return 0;
            }
        }
        if zeros == 0 {
            0
        } else {
            let suffix = self.read(zeros);
            ((1u32 << zeros) - 1).saturating_add(suffix)
        }
    }

    fn read_se(&mut self) -> i32 {
        let code = self.read_ue();
        if code & 1 != 0 {
            ((code + 1) >> 1) as i32
        } else {
            -((code >> 1) as i32)
        }
    }

    fn align(&mut self) {
        let rem = self.bit_pos % 8;
        if rem != 0 {
            self.skip(8 - rem);
        }
    }
}

struct BitWriter {
    buf: Vec<u8>,
    bit_pos: usize,
}

impl BitWriter {
    fn new(byte_len: usize) -> Self {
        Self {
            buf: vec![0u8; byte_len],
            bit_pos: 0,
        }
    }

    fn write(&mut self, bits: usize, val: u32) {
        for i in (0..bits).rev() {
            let byte_idx = self.bit_pos / 8;
            if byte_idx < self.buf.len() {
                let bit = ((val >> i) & 1) as u8;
                let shift = 7 - (self.bit_pos % 8);
                self.buf[byte_idx] |= bit << shift;
            }
            self.bit_pos += 1;
        }
    }
}

fn h264_annexb_get_spspps(extra: &[u8]) -> Option<(Option<&[u8]>, Option<&[u8]>, Option<&[u8]>)> {
    let mut sps: Option<&[u8]> = None;
    let mut pps: Option<&[u8]> = None;
    let mut ext: Option<&[u8]> = None;

    for nal in annexb_iterate_nals(extra) {
        if nal.len() < 2 {
            continue;
        }
        let nal_type = nal[0] & 0x1f;
        if nal_type <= H264_NAL_SLICE_IDR && nal_type != 0 {
            break;
        }
        match nal_type {
            H264_NAL_SPS if sps.is_none() => sps = Some(nal),
            H264_NAL_PPS if pps.is_none() => pps = Some(nal),
            H264_NAL_SPS_EXT if ext.is_none() => ext = Some(nal),
            _ => {}
        }
    }

    if sps.is_some() || pps.is_some() {
        Some((sps, pps, ext))
    } else {
        None
    }
}

fn h264_decode_sps_chroma_luma(sps_nal: &[u8]) -> Option<(u8, u8, u8)> {
    let rbsp = unescape_rbsp(sps_nal);
    let mut bs = BitReader::new(&rbsp);
    bs.skip(8); // nal_unit_header
    let profile_idc = bs.read(8) as u8;
    let _constraint_set_flags = bs.read(8);
    let _level_idc = bs.read(8);
    let sps_id = bs.read_ue();
    if sps_id > H264_SPS_ID_MAX || bs.error {
        return None;
    }

    let mut chroma_idc: u8 = 1;
    let mut bit_depth_luma: u8 = 8;
    let mut bit_depth_chroma: u8 = 8;

    if matches!(
        profile_idc,
        PROFILE_H264_HIGH
            | PROFILE_H264_HIGH_10
            | PROFILE_H264_HIGH_422
            | PROFILE_H264_HIGH_444
            | PROFILE_H264_HIGH_444_PREDICTIVE
            | PROFILE_H264_CAVLC_INTRA
            | PROFILE_H264_SVC_BASELINE
            | PROFILE_H264_SVC_HIGH
            | PROFILE_H264_MVC_MULTIVIEW_HIGH
            | PROFILE_H264_MVC_STEREO_HIGH
            | PROFILE_H264_MVC_MULTIVIEW_DEPTH_HIGH
            | PROFILE_H264_MVC_ENHANCED_MULTIVIEW_DEPTH_HIGH
            | PROFILE_H264_MFC_HIGH
    ) {
        let c = bs.read_ue();
        if c > 3 {
            return None;
        }
        chroma_idc = c as u8;
        if chroma_idc == 3 {
            let _separate_colour_planes = bs.read(1);
        }
        let luma = bs.read_ue() + 8;
        if luma > 14 {
            return None;
        }
        let chroma = bs.read_ue() + 8;
        if chroma > 14 || bs.error {
            return None;
        }
        bit_depth_luma = luma as u8;
        bit_depth_chroma = chroma as u8;
    }

    Some((chroma_idc, bit_depth_luma, bit_depth_chroma))
}

fn get_avcc_tag(extra: &[u8]) -> Bo {
    let mut avcc = box_new("avcC");
    let (sps_opt, pps_opt, ext_opt) = h264_annexb_get_spspps(extra).unwrap_or((None, None, None));

    let sps = sps_opt.unwrap_or(&[]);
    let pps = pps_opt.unwrap_or(&[]);
    let ext = ext_opt.unwrap_or(&[]);

    avcc.add_8(1); // configuration version
    avcc.add_8(if sps.len() > 3 {
        sps[1]
    } else {
        PROFILE_H264_MAIN
    });
    avcc.add_8(if sps.len() > 3 { sps[2] } else { 64 });
    avcc.add_8(if sps.len() > 3 { sps[3] } else { 30 });
    avcc.add_8(0xff); // 0b11111100 | lengthsize_minus1 = 3

    avcc.add_8(0xe0 | if !sps.is_empty() { 1 } else { 0 });
    if !sps.is_empty() {
        avcc.add_16be(sps.len() as u16);
        avcc.add_mem(sps);
    }

    avcc.add_8(if !pps.is_empty() { 1 } else { 0 });
    if !pps.is_empty() {
        avcc.add_16be(pps.len() as u16);
        avcc.add_mem(pps);
    }

    if sps.len() > 3
        && matches!(
            sps[1],
            PROFILE_H264_HIGH
                | PROFILE_H264_HIGH_10
                | PROFILE_H264_HIGH_422
                | PROFILE_H264_HIGH_444
                | PROFILE_H264_HIGH_444_PREDICTIVE
        )
    {
        if let Some((chroma_idc, bit_depth_luma, bit_depth_chroma)) =
            h264_decode_sps_chroma_luma(sps)
        {
            avcc.add_8(0xfc | chroma_idc);
            avcc.add_8(0xf8 | bit_depth_luma.saturating_sub(8));
            avcc.add_8(0xf8 | bit_depth_chroma.saturating_sub(8));
            avcc.add_8(if !ext.is_empty() { 1 } else { 0 });
            if !ext.is_empty() {
                avcc.add_16be(ext.len() as u16);
                avcc.add_mem(ext);
            }
        }
    }

    avcc
}

#[inline]
fn hevc_ishvcc(buf: &[u8]) -> bool {
    buf.len() >= HEVC_MIN_HVCC_SIZE && buf[0] != 0x00
}

#[inline]
fn hevc_get_nal_type(buf: &[u8]) -> u8 {
    (buf[0] & 0x7e) >> 1
}

struct HevcDcrValues {
    general_configuration: [u8; 12],
    num_temporal_layer: u8,
    chroma_idc: u8,
    bit_depth_luma_minus8: u8,
    bit_depth_chroma_minus8: u8,
    temporal_id_nested: bool,
}

fn hevc_dcr_params_from_vps(vps_nal: &[u8], values: &mut HevcDcrValues) {
    if vps_nal.len() < 19 {
        return;
    }
    let rbsp = unescape_rbsp(vps_nal);
    let mut bs = BitReader::new(&rbsp);
    bs.skip(16 + 4 + 2 + 6);
    values.num_temporal_layer = (bs.read(3) + 1) as u8;
    values.temporal_id_nested = bs.read(1) != 0;
    bs.skip(16);
    for b in &mut values.general_configuration {
        *b = bs.read(8) as u8;
    }
}

fn hevc_parse_profile_tier_level_rbsp(bs: &mut BitReader<'_>, profile_present: bool, max_sub_layers_minus1: u8) -> bool {
    if profile_present {
        bs.skip(8 + 32 + 4 + 43 + 1);
    }
    bs.skip(8); // general_level_idc
    if max_sub_layers_minus1 > 0 {
        let mut sub_layer_profile = [false; 8];
        let mut sub_layer_level = [false; 8];
        for i in 0..max_sub_layers_minus1 as usize {
            sub_layer_profile[i] = bs.read(1) != 0;
            sub_layer_level[i] = bs.read(1) != 0;
        }
        if max_sub_layers_minus1 < 8 {
            bs.skip(2 * (8 - max_sub_layers_minus1 as usize));
        }
        for i in 0..max_sub_layers_minus1 as usize {
            if sub_layer_profile[i] {
                bs.skip(88);
            }
            if sub_layer_level[i] {
                bs.skip(8);
            }
        }
    }
    !bs.error
}

fn hevc_decode_sps_chroma_depths(sps_nal: &[u8]) -> Option<(u8, u8, u8)> {
    let rbsp = unescape_rbsp(sps_nal);
    let mut bs = BitReader::new(&rbsp);
    bs.skip(16); // NAL header
    let _vps_id = bs.read(4);
    let max_sub_layers_minus1 = bs.read(3) as u8;
    let _temporal_id_nesting = bs.read(1);
    if !hevc_parse_profile_tier_level_rbsp(&mut bs, true, max_sub_layers_minus1) {
        return None;
    }
    let sps_id = bs.read_ue();
    if sps_id > HEVC_SPS_ID_MAX || bs.error {
        return None;
    }
    let chroma_format_idc = bs.read_ue();
    if chroma_format_idc == 3 {
        bs.skip(1);
    } else if chroma_format_idc > 3 {
        return None;
    }
    let w = bs.read_ue();
    let h = bs.read_ue();
    if w == 0 || h == 0 {
        return None;
    }
    let conf_win = bs.read(1) != 0;
    if conf_win {
        let _ = bs.read_ue();
        let _ = bs.read_ue();
        let _ = bs.read_ue();
        let _ = bs.read_ue();
    }
    let bit_depth_luma_minus8 = bs.read_ue();
    let bit_depth_chroma_minus8 = bs.read_ue();
    if bs.error {
        return None;
    }
    Some((
        chroma_format_idc as u8,
        bit_depth_luma_minus8 as u8,
        bit_depth_chroma_minus8 as u8,
    ))
}

fn get_hvcc_tag(extra: &[u8], completeness: bool) -> Option<Bo> {
    let mut hvcc = box_new("hvcC");
    if extra.is_empty() {
        return Some(hvcc);
    }
    if hevc_ishvcc(extra) {
        hvcc.add_mem(extra);
        return Some(hvcc);
    }

    let mut vps: Vec<&[u8]> = Vec::new();
    let mut sps: Vec<&[u8]> = Vec::new();
    let mut pps: Vec<&[u8]> = Vec::new();
    let mut sei_pref: Vec<&[u8]> = Vec::new();
    let mut sei_suff: Vec<&[u8]> = Vec::new();

    for nal in annexb_iterate_nals(extra) {
        if nal.is_empty() {
            continue;
        }
        match hevc_get_nal_type(nal) {
            HEVC_NAL_VPS if vps.len() < HEVC_MAX_NUM_VPS => vps.push(nal),
            HEVC_NAL_SPS if sps.len() < HEVC_MAX_NUM_SPS => sps.push(nal),
            HEVC_NAL_PPS if pps.len() < HEVC_MAX_NUM_PPS => pps.push(nal),
            HEVC_NAL_PREF_SEI if sei_pref.len() < HEVC_MAX_NUM_SEI => sei_pref.push(nal),
            HEVC_NAL_SUFF_SEI if sei_suff.len() < HEVC_MAX_NUM_SEI => sei_suff.push(nal),
            _ => {}
        }
    }

    if vps.is_empty() || sps.is_empty() {
        return None;
    }

    let mut values = HevcDcrValues {
        general_configuration: [0; 12],
        num_temporal_layer: 0,
        chroma_idc: 1,
        bit_depth_luma_minus8: 0,
        bit_depth_chroma_minus8: 0,
        temporal_id_nested: false,
    };
    hevc_dcr_params_from_vps(vps[0], &mut values);
    if let Some((c, l, ch)) = hevc_decode_sps_chroma_depths(sps[0]) {
        values.chroma_idc = c;
        values.bit_depth_luma_minus8 = l;
        values.bit_depth_chroma_minus8 = ch;
    }

    let nal_length_size: u8 = 4;
    let mut dcr = Vec::new();
    dcr.push(0x01);
    dcr.extend_from_slice(&values.general_configuration);
    dcr.extend_from_slice(&0xF000u16.to_be_bytes()); // min_spatial_segmentation_idc
    dcr.push(0xFC); // parallelismType
    dcr.push(0xFC | (values.chroma_idc & 0x03));
    dcr.push(0xF8 | (values.bit_depth_luma_minus8 & 0x07));
    dcr.push(0xF8 | (values.bit_depth_chroma_minus8 & 0x07));
    dcr.extend_from_slice(&0x0000u16.to_be_bytes()); // avgFrameRate
    dcr.push(
        ((values.num_temporal_layer & 0x07) << 3)
            | ((u8::from(values.temporal_id_nested)) << 2)
            | (nal_length_size - 1),
    );

    let num_arrays = u8::from(!vps.is_empty())
        + u8::from(!sps.is_empty())
        + u8::from(!pps.is_empty())
        + u8::from(!sei_pref.is_empty())
        + u8::from(!sei_suff.is_empty());
    dcr.push(num_arrays);

    let push_array = |out: &mut Vec<u8>, nal_type: u8, nals: &[&[u8]]| {
        if nals.is_empty() {
            return;
        }
        out.push(nal_type | if completeness { 0x80 } else { 0 });
        out.extend_from_slice(&(nals.len() as u16).to_be_bytes());
        for nal in nals {
            out.extend_from_slice(&(nal.len() as u16).to_be_bytes());
            out.extend_from_slice(nal);
        }
    };

    push_array(&mut dcr, HEVC_NAL_VPS, &vps);
    push_array(&mut dcr, HEVC_NAL_SPS, &sps);
    push_array(&mut dcr, HEVC_NAL_PPS, &pps);
    push_array(&mut dcr, HEVC_NAL_PREF_SEI, &sei_pref);
    push_array(&mut dcr, HEVC_NAL_SUFF_SEI, &sei_suff);

    hvcc.add_mem(&dcr);
    Some(hvcc)
}

#[inline]
fn h266_isvvcc(buf: &[u8]) -> bool {
    !buf.is_empty() && (buf[0] & 0xf8) == 0xf8
}

#[inline]
fn h266_get_nal_type(buf: &[u8]) -> u8 {
    buf[1] >> 3
}

struct H266SpsSummary {
    ptl_present: u8,
    num_sublayers: u8,
    chroma_format_idc: u8,
    bit_depth_minus8: u8,
    general_profile_idc: u8,
    general_tier_flag: u8,
    general_level_idc: u8,
    frame_only_constraint: u8,
    multilayer_enabled: u8,
    constraint_bytes: Vec<u8>,
    sublayer_level_present: [u8; H266_MAX_NUM_PTL_SUBLAYERS],
    sublayer_level_idc: [u8; H266_MAX_NUM_PTL_SUBLAYERS],
    sub_profiles: Vec<u32>,
    max_width: u16,
    max_height: u16,
}

fn h266_decode_sps_summary(sps_nal: &[u8]) -> Option<H266SpsSummary> {
    if sps_nal.len() < 3 {
        return None;
    }
    let rbsp = unescape_rbsp(sps_nal);
    let mut bs = BitReader::new(&rbsp);
    let zeroes = bs.read(2);
    let nuh_layer_id = bs.read(6);
    bs.skip(8);
    if zeroes != 0 || nuh_layer_id > 55 {
        return None;
    }

    let _sps_id = bs.read(4);
    let _vps_id = bs.read(4);
    let max_sublayers_minus1 = bs.read(3) as u8;
    let chroma_format_idc = bs.read(2) as u8;
    let _log2_ctu_size_minus5 = bs.read(2);
    let ptl_dpb_hrd_present = bs.read(1) as u8;

    let mut summary = H266SpsSummary {
        ptl_present: ptl_dpb_hrd_present,
        num_sublayers: max_sublayers_minus1 + 1,
        chroma_format_idc,
        bit_depth_minus8: 0,
        general_profile_idc: 0,
        general_tier_flag: 0,
        general_level_idc: 0,
        frame_only_constraint: 0,
        multilayer_enabled: 0,
        constraint_bytes: Vec::new(),
        sublayer_level_present: [0; H266_MAX_NUM_PTL_SUBLAYERS],
        sublayer_level_idc: [0; H266_MAX_NUM_PTL_SUBLAYERS],
        sub_profiles: Vec::new(),
        max_width: 0,
        max_height: 0,
    };

    if ptl_dpb_hrd_present != 0 {
        summary.general_profile_idc = bs.read(7) as u8;
        summary.general_tier_flag = bs.read(1) as u8;
        summary.general_level_idc = bs.read(8) as u8;
        summary.frame_only_constraint = bs.read(1) as u8;
        summary.multilayer_enabled = bs.read(1) as u8;
        let gci_present = bs.read(1) != 0;
        if gci_present {
            let mut bytes = Vec::new();
            for _ in 0..8 {
                bytes.push(bs.read(8) as u8);
            }
            let b8 = bs.read(7) as u8;
            let add_bits = bs.read(8) as usize;
            bytes.push(b8 << 1);
            let total_bytes = (H266_MIN_CONSTRAINT_BITS + add_bits + 7) / 8;
            if total_bytes <= H266_MAX_CONSTRAINT_BYTES {
                // Skip remaining additional constraint bits best-effort
                let remaining_bits = total_bytes.saturating_mul(8).saturating_sub(71);
                for _ in 0..(remaining_bits / 8) {
                    bytes.push(bs.read(8) as u8);
                }
                let rem = remaining_bits % 8;
                if rem > 0 {
                    bytes.push((bs.read(rem) as u8) << (8 - rem));
                }
            }
            summary.constraint_bytes = bytes;
        }
        bs.align();
        if max_sublayers_minus1 > 0 {
            for i in (0..max_sublayers_minus1 as usize).rev() {
                if i < H266_MAX_NUM_PTL_SUBLAYERS {
                    summary.sublayer_level_present[i] = bs.read(1) as u8;
                } else {
                    bs.skip(1);
                }
            }
            bs.align();
            for i in (0..max_sublayers_minus1 as usize).rev() {
                if i < H266_MAX_NUM_PTL_SUBLAYERS && summary.sublayer_level_present[i] != 0 {
                    summary.sublayer_level_idc[i] = bs.read(8) as u8;
                }
            }
        }
        let num_sub_profiles = bs.read(8) as usize;
        if num_sub_profiles <= H266_MAX_NUM_SUB_PROFILES {
            for _ in 0..num_sub_profiles {
                summary.sub_profiles.push(bs.read(32));
            }
        }
    }

    let _gdr_enabled = bs.read(1);
    let ref_pic_resampling = bs.read(1);
    if ref_pic_resampling != 0 {
        let _res_change = bs.read(1);
    }
    let pic_w = bs.read_ue();
    let pic_h = bs.read_ue();
    let conf_win = bs.read(1) != 0;
    let (mut left, mut right, mut top, mut bottom) = (0u32, 0u32, 0u32, 0u32);
    if conf_win {
        left = bs.read_ue();
        right = bs.read_ue();
        top = bs.read_ue();
        bottom = bs.read_ue();
    }
    let subpic_info = bs.read(1) != 0;
    if subpic_info {
        let num_subpics_minus1 = bs.read_ue();
        if num_subpics_minus1 > 0 {
            let indep = bs.read(1) != 0;
            let same_size = bs.read(1) != 0;
            if !same_size {
                // Skipping variable subpic layout is complex; compute uncropped if needed
                summary.max_width = pic_w as u16;
                summary.max_height = pic_h as u16;
                return Some(summary);
            }
            if !indep {
                bs.skip(1);
            }
        }
        let len_minus1 = bs.read_ue() as usize;
        bs.skip(len_minus1 + 1);
    }

    let sub_w_c = if chroma_format_idc == 1 || chroma_format_idc == 2 {
        2
    } else {
        1
    };
    let sub_h_c = if chroma_format_idc == 1 { 2 } else { 1 };
    let vis_w = pic_w.saturating_sub(sub_w_c * (left + right));
    let vis_h = pic_h.saturating_sub(sub_h_c * (top + bottom));
    summary.max_width = vis_w as u16;
    summary.max_height = vis_h as u16;

    summary.bit_depth_minus8 = bs.read_ue().min(7) as u8;
    if bs.error {
        return None;
    }
    Some(summary)
}

fn get_vvcc_tag(extra: &[u8], completeness: bool) -> Option<Bo> {
    let mut vvcc = box_full_new("vvcC", 0, 0);
    if extra.is_empty() {
        return Some(vvcc);
    }
    if h266_isvvcc(extra) {
        vvcc.add_mem(extra);
        return Some(vvcc);
    }

    let mut opi: Option<&[u8]> = None;
    let mut dci: Option<&[u8]> = None;
    let mut vps: Vec<&[u8]> = Vec::new();
    let mut sps: Vec<&[u8]> = Vec::new();
    let mut pps: Vec<&[u8]> = Vec::new();
    let mut sei_pref: Vec<&[u8]> = Vec::new();
    let mut sei_suff: Vec<&[u8]> = Vec::new();

    for nal in annexb_iterate_nals(extra) {
        if nal.len() < 2 || nal.len() > u16::MAX as usize {
            continue;
        }
        match h266_get_nal_type(nal) {
            H266_NAL_OPI => opi = Some(nal),
            H266_NAL_DCI => dci = Some(nal),
            H266_NAL_VPS if vps.len() < H266_MAX_NUM_VPS => vps.push(nal),
            H266_NAL_SPS if sps.len() < H266_MAX_NUM_SPS => sps.push(nal),
            H266_NAL_PPS if pps.len() < H266_MAX_NUM_PPS => pps.push(nal),
            H266_NAL_PREFIX_SEI if sei_pref.len() < H266_MAX_NUM_SEI => sei_pref.push(nal),
            H266_NAL_SUFFIX_SEI if sei_suff.len() < H266_MAX_NUM_SEI => sei_suff.push(nal),
            _ => {}
        }
    }

    if sps.is_empty() {
        return None;
    }
    let summary = h266_decode_sps_summary(sps[0])?;

    let nal_length_size: u8 = 4;
    let mut dcr = Vec::new();
    dcr.push(0xF8 | ((nal_length_size - 1) << 1) | summary.ptl_present);

    if summary.ptl_present != 0 {
        let num_bytes_constraint = summary.constraint_bytes.len().min(63);
        let mut ptl_size = 6 + num_bytes_constraint.max(1);
        if summary.num_sublayers > 1 {
            ptl_size += 1;
            for i in 0..(summary.num_sublayers as usize - 1).min(H266_MAX_NUM_PTL_SUBLAYERS) {
                ptl_size += usize::from(summary.sublayer_level_present[i] != 0);
            }
        }
        ptl_size += 1 + summary.sub_profiles.len() * 4 + 6;

        let mut bw = BitWriter::new(ptl_size);
        bw.write(9, 0); // ols_idx
        bw.write(3, summary.num_sublayers as u32);
        bw.write(2, 1); // constant_frame_rate
        bw.write(2, summary.chroma_format_idc as u32);
        bw.write(3, summary.bit_depth_minus8 as u32);
        bw.write(5, 0xff); // reserved
        bw.write(2, 0x00); // reserved
        bw.write(6, num_bytes_constraint.max(1) as u32);
        bw.write(7, summary.general_profile_idc as u32);
        bw.write(1, summary.general_tier_flag as u32);
        bw.write(8, summary.general_level_idc as u32);
        bw.write(1, summary.frame_only_constraint as u32);
        bw.write(1, summary.multilayer_enabled as u32);
        if num_bytes_constraint > 0 {
            for (i, &b) in summary.constraint_bytes.iter().take(num_bytes_constraint).enumerate() {
                bw.write(if i + 1 < num_bytes_constraint { 8 } else { 6 }, b as u32);
            }
        } else {
            bw.write(6, 0);
        }

        if summary.num_sublayers > 1 {
            let n = summary.num_sublayers as usize - 1;
            bw.write(8 - n, 0);
            for i in 0..n {
                bw.write(1, summary.sublayer_level_present[i] as u32);
            }
            for i in 0..n {
                if summary.sublayer_level_present[i] != 0 {
                    bw.write(8, summary.sublayer_level_idc[i] as u32);
                }
            }
        }
        bw.write(8, summary.sub_profiles.len() as u32);
        for &sp in &summary.sub_profiles {
            bw.write(32, sp);
        }
        bw.write(16, summary.max_width as u32);
        bw.write(16, summary.max_height as u32);
        bw.write(16, 0); // avg_frame_rate
        dcr.extend_from_slice(&bw.buf);
    }

    let num_arrays = u8::from(opi.is_some())
        + u8::from(dci.is_some())
        + u8::from(!vps.is_empty())
        + u8::from(!sps.is_empty())
        + u8::from(!pps.is_empty())
        + u8::from(!sei_pref.is_empty())
        + u8::from(!sei_suff.is_empty());
    dcr.push(num_arrays);

    let comp_bit = if completeness { 0x80 } else { 0 };
    if let Some(o) = opi {
        dcr.push(H266_NAL_OPI | comp_bit);
        dcr.extend_from_slice(&(o.len() as u16).to_be_bytes());
        dcr.extend_from_slice(o);
    }
    if let Some(d) = dci {
        dcr.push(H266_NAL_DCI | comp_bit);
        dcr.extend_from_slice(&(d.len() as u16).to_be_bytes());
        dcr.extend_from_slice(d);
    }

    let push_array = |out: &mut Vec<u8>, nal_type: u8, nals: &[&[u8]]| {
        if nals.is_empty() {
            return;
        }
        out.push(nal_type | comp_bit);
        out.extend_from_slice(&(nals.len() as u16).to_be_bytes());
        for nal in nals {
            out.extend_from_slice(&(nal.len() as u16).to_be_bytes());
            out.extend_from_slice(nal);
        }
    };
    push_array(&mut dcr, H266_NAL_VPS, &vps);
    push_array(&mut dcr, H266_NAL_SPS, &sps);
    push_array(&mut dcr, H266_NAL_PPS, &pps);
    push_array(&mut dcr, H266_NAL_PREFIX_SEI, &sei_pref);
    push_array(&mut dcr, H266_NAL_SUFFIX_SEI, &sei_suff);

    vvcc.add_mem(&dcr);
    Some(vvcc)
}

fn fourcc_to_wf_tag(codec: VlcFourcc) -> u16 {
    if codec == VLC_CODEC_WMAP {
        0x0162 // WAVE_FORMAT_WMAP
    } else if codec == VLC_CODEC_MP3 {
        0x0055 // WAVE_FORMAT_MPEGLAYER3
    } else if codec == VLC_CODEC_MP2 || codec == VLC_CODEC_MPGA {
        0x0050 // WAVE_FORMAT_MPEG
    } else if codec == VLC_CODEC_A52 {
        0x2000 // WAVE_FORMAT_A52
    } else if codec == VLC_CODEC_DTS {
        0x2001 // WAVE_FORMAT_DTS
    } else if codec == VLC_CODEC_MP4A {
        0x00FF // WAVE_FORMAT_AAC
    } else if codec == VLC_CODEC_ALAW {
        0x0006
    } else if codec == VLC_CODEC_MULAW {
        0x0007
    } else if codec == VLC_CODEC_S16L || codec == VLC_CODEC_S24L || codec == VLC_CODEC_S32L || codec == VLC_CODEC_U8 {
        0x0001 // WAVE_FORMAT_PCM
    } else if codec == VLC_CODEC_F32L || codec == VLC_CODEC_F64L {
        0x0003 // WAVE_FORMAT_IEEE_FLOAT
    } else if codec == VLC_CODEC_FLAC {
        0xF1AC
    } else if codec == VLC_CODEC_OPUS {
        0x704F
    } else {
        0x0000 // WAVE_FORMAT_UNKNOWN
    }
}

fn aout_bits_per_sample(codec: VlcFourcc) -> u32 {
    if codec == VLC_CODEC_U8 {
        8
    } else if codec == VLC_CODEC_S16L || codec == VLC_CODEC_S16B {
        16
    } else if codec == VLC_CODEC_S24L || codec == VLC_CODEC_S24B {
        24
    } else if codec == VLC_CODEC_S32L
        || codec == VLC_CODEC_S32B
        || codec == VLC_CODEC_F32L
        || codec == VLC_CODEC_F32B
    {
        32
    } else if codec == VLC_CODEC_F64L || codec == VLC_CODEC_F64B {
        64
    } else {
        0
    }
}

fn get_wave_format_ex_tag(fmt: &EsFormat, tag: &str) -> Bo {
    let mut box_ = box_new(tag);
    let w_format_tag = fourcc_to_wf_tag(fmt.codec);
    box_.add_16le(w_format_tag);
    box_.add_16le(fmt.audio.channels as u16);
    box_.add_32le(fmt.audio.rate);
    box_.add_32le(fmt.bitrate / 8);
    box_.add_16le(fmt.audio.blockalign as u16);
    box_.add_16le(fmt.audio.bitspersample as u16);
    box_.add_16le(fmt.extra.len() as u16);
    box_.add_mem(&fmt.extra);
    box_
}

fn get_svq3_tag(extra: &[u8]) -> Bo {
    let mut smi = box_new("SMI ");
    if extra.len() > 0x4e {
        let mut p = 0x46usize;
        while p + 8 < extra.len() {
            let size = i32::from_be_bytes([extra[p], extra[p + 1], extra[p + 2], extra[p + 3]]);
            if size <= 1 {
                break;
            }
            if &extra[p + 4..p + 8] == b"SMI " {
                smi.add_mem(&extra[p + 8..]);
                return smi;
            }
            p = p.saturating_add(size as usize);
        }
    }

    // Fallback dummy SEQH atom
    smi.add_fourcc_str("SEQH");
    smi.add_32be(0x5);
    smi.add_32be(0xe2c0_211d);
    smi.add_8(0xc0);
    smi
}

fn get_udta_tag(tracks: &[Mp4MuxTrackInfo]) -> Bo {
    let mut udta = box_new("udta");

    // Requirements
    for stream in tracks {
        let codec = stream.fmt.codec;
        if codec == VLC_CODEC_MP4V || codec == VLC_CODEC_MP4A {
            let mut b = box_new_bytes([0xa9, b'r', b'e', b'q']);
            let msg = b"QuickTime 6.0 or greater";
            b.add_16be(msg.len() as u16);
            b.add_16be(0);
            b.add_mem(msg);
            box_gather(&mut udta, Some(b));
            break;
        }
    }

    // Encoder
    {
        let mut b = box_new_bytes([0xa9, b'e', b'n', b'c']);
        let enc = format!("{PACKAGE_STRING} stream output");
        b.add_16be(enc.len() as u16);
        b.add_16be(0);
        b.add_mem(enc.as_bytes());
        box_gather(&mut udta, Some(b));
    }

    udta
}

fn get_srat_box(sample_rate: u32) -> Bo {
    let mut srat = box_full_new("srat", 0, 0);
    srat.add_32be(sample_rate);
    srat
}

fn fill_sample_desc_box_header(bo: &mut Bo, reference_index: u16) {
    for _ in 0..6 {
        bo.add_8(0);
    }
    bo.add_16be(reference_index);
}

fn get_soun_box(track: &Mp4MuxTrackInfo, is_mov: bool) -> Bo {
    let mut descr = false;
    let codec = track.fmt.codec;
    let afmt = &track.fmt.audio;
    let mut fcc_bytes: [u8; 4] = [0; 4];
    let mut specificbox: Option<Bo> = None;
    let mut qt_version: u16 = 1;
    let compression_id: u16 = 0xfffe;
    let mut uncompressed_bps: u32 = 0;
    let mut rate: u32 = afmt.rate;
    let mut samplesize: u16 = 16;
    let mut srat: Option<Bo> = None;

    let extradata: &[u8] = if !track.sample_priv.is_empty() {
        &track.sample_priv
    } else {
        &track.fmt.extra
    };

    match codec {
        c if c == VLC_CODEC_A52 => {
            fcc_bytes = *b"ac-3";
            if extradata.len() >= 3 {
                specificbox = Some(get_xxxx_tag(extradata, "dac3"));
                if is_mov {
                    specificbox = Some(get_wave_tag(fcc_bytes, vec![specificbox]));
                }
            }
        }
        c if c == VLC_CODEC_AMR_NB => {
            fcc_bytes = *b"samr";
            specificbox = Some(get_damr_tag(&track.fmt));
            if is_mov {
                specificbox = Some(get_wave_tag(fcc_bytes, vec![specificbox]));
            }
        }
        c if c == VLC_CODEC_DTS => {
            if is_mov {
                fcc_bytes = *b"dtsc";
            } else {
                fcc_bytes = *b"mp4a";
                descr = true;
            }
        }
        c if c == VLC_CODEC_EAC3 => {
            fcc_bytes = *b"ec-3";
            if extradata.len() >= 5 {
                specificbox = Some(get_xxxx_tag(extradata, "dec3"));
                if is_mov {
                    specificbox = Some(get_wave_tag(fcc_bytes, vec![specificbox]));
                }
            }
        }
        c if c == VLC_CODEC_MP4A => {
            fcc_bytes = *b"mp4a";
            if is_mov {
                let mut b0 = box_new("mp4a");
                b0.add_32be(0);
                let b1 = get_esds(track);
                specificbox = Some(get_wave_tag(*b"mp4a", vec![Some(b0), Some(b1)]));
            } else {
                descr = true;
            }
        }
        c if c == VLC_CODEC_OPUS => {
            fcc_bytes = *b"Opus";
            specificbox = get_dops_tag(extradata);
            qt_version = 0;
            rate = 48_000;
        }
        c if c == VLC_CODEC_FLAC => {
            fcc_bytes = *b"fLaC";
            specificbox = get_dfla_tag(extradata);
            qt_version = 0;
            if let Some(si) = flac_stream_info(extradata) {
                samplesize = ((((si[12] & 0x01) as u16) << 4) | ((si[13] >> 4) as u16)) + 1;
            }
        }
        c if c == VLC_CODEC_MPGA || c == VLC_CODEC_MP2 || c == VLC_CODEC_MP3 => {
            if is_mov {
                fcc_bytes = *b".mp3";
                qt_version = 0;
            } else {
                fcc_bytes = *b"mp4a";
                descr = true;
            }
        }
        c if c == VLC_CODEC_WMAP => {
            fcc_bytes = *b"wma ";
            specificbox = Some(get_wave_format_ex_tag(&track.fmt, "wfex"));
        }
        c if c == VLC_CODEC_U8 => {
            uncompressed_bps = 8;
            qt_version = 0;
            fcc_bytes = *b"raw ";
        }
        c if c == VLC_CODEC_ALAW => {
            qt_version = 0;
            fcc_bytes = *b"alaw";
        }
        c if c == VLC_CODEC_MULAW => {
            qt_version = 0;
            fcc_bytes = *b"ulaw";
        }
        c if c == VLC_CODEC_S16B => {
            uncompressed_bps = 16;
            qt_version = 0;
            fcc_bytes = *b"twos";
        }
        c if c == VLC_CODEC_S16L => {
            uncompressed_bps = 16;
            fcc_bytes = *b"sowt";
        }
        c if c == VLC_CODEC_S24B
            || c == VLC_CODEC_S24L
            || c == VLC_CODEC_S32B
            || c == VLC_CODEC_S32L
            || c == VLC_CODEC_F32B
            || c == VLC_CODEC_F32L
            || c == VLC_CODEC_F64B
            || c == VLC_CODEC_F64L =>
        {
            uncompressed_bps = aout_bits_per_sample(codec);
            fcc_bytes = if uncompressed_bps <= 32 {
                if uncompressed_bps == 24 {
                    *b"in24"
                } else if (fcc(*b"f\0\0\0").0 & codec.0) != fcc(*b"f\0\0\0").0 {
                    *b"in32"
                } else {
                    *b"fl32"
                }
            } else {
                *b"fl64"
            };
            let le = (codec.0 & fcc(*b"\0\0\0b").0) != fcc(*b"\0\0\0b").0;
            specificbox = Some(get_wave_tag(fcc_bytes, vec![Some(get_enda_tag(le))]));
        }
        _ => {
            fcc_bytes = codec.to_bytes();
        }
    }

    let mut soun = box_new_bytes(fcc_bytes);
    fill_sample_desc_box_header(&mut soun, 1);

    soun.add_16be(qt_version);
    soun.add_16be(0); // revision level
    soun.add_32be(0); // vendor

    // channel-count
    if qt_version == 0 && afmt.channels == 1 {
        soun.add_16be(1);
    } else if is_mov {
        soun.add_16be(if qt_version == 2 { 3 } else { 2 });
    } else {
        soun.add_16be(afmt.channels as u16);
    }

    // sample size
    if qt_version == 0 && uncompressed_bps == 8 {
        soun.add_16be(8);
    } else {
        soun.add_16be(samplesize);
    }

    // compression id & packet size
    soun.add_16be(if !is_mov { 0 } else { compression_id });
    soun.add_16be(0);

    if !is_mov && qt_version > 0 && rate >= (1 << 16) {
        soun.add_32be(1 << 16);
        srat = Some(get_srat_box(rate));
    } else {
        while rate >= (1 << 16) {
            rate /= 2;
        }
        soun.add_16be(rate as u16);
        soun.add_16be(0);
    }

    if qt_version == 1 {
        let samples_per_packet = if uncompressed_bps != 0 && uncompressed_bps < 16 {
            1
        } else {
            afmt.frame_length
        };
        let bytes_per_packet = if afmt.channels != 0 {
            afmt.frame_length / (afmt.channels as u32)
        } else {
            0
        };
        soun.add_32be(samples_per_packet);
        soun.add_32be(bytes_per_packet);
        soun.add_32be(afmt.bytes_per_frame);
        soun.add_32be(2); // bytes per sample
    }

    box_gather(&mut soun, specificbox);
    if descr {
        box_gather(&mut soun, Some(get_esds(track)));
    }
    box_gather(&mut soun, srat);

    soun
}

fn get_vide_box(track: &Mp4MuxTrackInfo, is_mov: bool) -> Bo {
    let mut b_colr = false;
    let mut b_fiel = false;
    let fcc_bytes: [u8; 4] = match track.fmt.codec {
        c if c == VLC_CODEC_MP4V || c == VLC_CODEC_MPGV => *b"mp4v",
        c if c == VLC_CODEC_MJPG => *b"mjpa",
        c if c == VLC_CODEC_SVQ1 => *b"SVQ1",
        c if c == VLC_CODEC_SVQ3 => *b"SVQ3",
        c if c == VLC_CODEC_H263 => *b"s263",
        c if c == VLC_CODEC_H264 => *b"avc1",
        c if c == VLC_CODEC_VC1 => *b"vc-1",
        c if c == VLC_CODEC_HEVC => *b"hev1",
        c if c == VLC_CODEC_VVC => *b"vvc1",
        c if c == VLC_CODEC_YV12 => {
            b_colr = true;
            b_fiel = true;
            *b"yv12"
        }
        c if c == VLC_CODEC_YUYV => {
            b_colr = true;
            b_fiel = true;
            *b"YUY2"
        }
        c if c == VLC_CODEC_UYVY => {
            b_colr = true;
            b_fiel = true;
            *b"2vuy"
        }
        c if c == VLC_CODEC_YUV4
            || c == VLC_CODEC_V210
            || c == VLC_CODEC_V308
            || c == VLC_CODEC_V408
            || c == VLC_CODEC_V410 =>
        {
            b_colr = true;
            b_fiel = true;
            c.to_bytes()
        }
        other => other.to_bytes(),
    };

    let mut vide = box_new_bytes(fcc_bytes);
    fill_sample_desc_box_header(&mut vide, 1);

    vide.add_16be(0); // predefined
    vide.add_16be(0); // reserved
    for _ in 0..3 {
        vide.add_32be(0); // predefined
    }

    vide.add_16be(track.fmt.video.visible_width as u16);
    vide.add_16be(track.fmt.video.visible_height as u16);
    vide.add_32be(0x0048_0000); // h 72dpi
    vide.add_32be(0x0048_0000); // v 72dpi
    vide.add_32be(0); // data size
    vide.add_16be(1); // frames count per sample

    let mut compressor_name = [0u8; 32];
    if track.fmt.codec == VLC_CODEC_AV1 {
        compressor_name[..11].copy_from_slice(b"\x0aAOM Coding");
    }
    vide.add_mem(&compressor_name);

    vide.add_16be(0x18); // depth
    vide.add_16be(0xffff); // predefined

    let extradata: &[u8] = if !track.sample_priv.is_empty() {
        &track.sample_priv
    } else {
        &track.fmt.extra
    };

    match track.fmt.codec {
        c if c == VLC_CODEC_AV1 => {
            box_gather(&mut vide, Some(get_xxxx_tag(extradata, "av1C")));
            b_colr = true;
        }
        c if c == VLC_CODEC_MP4V || c == VLC_CODEC_MPGV => {
            box_gather(&mut vide, Some(get_esds(track)));
        }
        c if c == VLC_CODEC_H263 => {
            box_gather(&mut vide, Some(get_d263_tag()));
        }
        c if c == VLC_CODEC_SVQ3 => {
            box_gather(&mut vide, Some(get_svq3_tag(extradata)));
        }
        c if c == VLC_CODEC_H264 => {
            box_gather(&mut vide, Some(get_avcc_tag(extradata)));
        }
        c if c == VLC_CODEC_VC1 => {
            box_gather(&mut vide, Some(get_xxxx_tag(extradata, "dvc1")));
        }
        c if c == VLC_CODEC_HEVC => {
            box_gather(&mut vide, get_hvcc_tag(extradata, false));
        }
        c if c == VLC_CODEC_VVC => {
            box_gather(&mut vide, get_vvcc_tag(extradata, false));
        }
        _ => {}
    }

    if b_colr {
        box_gather(&mut vide, Some(get_colr_box(&track.fmt.video, is_mov)));
    }
    if b_fiel {
        box_gather(&mut vide, Some(get_fiel_box(track.interlace)));
    }

    box_gather(&mut vide, get_mdcv(&track.fmt.video));
    box_gather(&mut vide, get_clli(&track.fmt.video));

    vide
}

fn get_text_box(track: &Mp4MuxTrackInfo, is_mov: bool) -> Option<Bo> {
    if track.fmt.codec == VLC_CODEC_QTXT {
        let mut text = box_new("text");
        fill_sample_desc_box_header(&mut text, 1);

        if track.fmt.extra.len() >= 44 {
            text.add_mem(&track.fmt.extra);
        } else {
            text.add_32be(0); // display flags
            text.add_32be(0); // justification
            for _ in 0..3 {
                text.add_16be(0); // background color
            }
            text.add_64be(0); // box text
            text.add_64be(0); // reserved
            text.add_16be(0); // font-number
            text.add_16be(0); // font-face
            text.add_8(0); // reserved
            text.add_16be(0); // reserved
            for _ in 0..3 {
                text.add_16be(0xff); // foreground color
            }
            text.add_8(5);
            text.add_mem(b"Serif");
        }
        Some(text)
    } else if track.fmt.codec == VLC_CODEC_SUBT || track.fmt.codec == VLC_CODEC_TX3G {
        let mut tx3g = box_new("tx3g");
        fill_sample_desc_box_header(&mut tx3g, 1);

        if track.fmt.codec == VLC_CODEC_TX3G && track.fmt.extra.len() >= 32 {
            tx3g.add_mem(&track.fmt.extra);
        } else {
            tx3g.add_32be(0); // display flags
            tx3g.add_16be(0); // justification
            tx3g.add_32be(0); // background color
            tx3g.add_64be(0); // BoxRecord
            // StyleRecord
            tx3g.add_16be(0); // startChar
            tx3g.add_16be(0); // endChar
            tx3g.add_16be(0); // default font ID
            tx3g.add_8(0); // face style flags
            tx3g.add_8(STYLE_DEFAULT_FONT_SIZE);
            tx3g.add_32be(0xFFFF_FFFF); // foreground color

            let mut ftab = box_new("ftab");
            ftab.add_16be(if is_mov { 2 } else { 3 });
            ftab.add_8(5);
            ftab.add_mem(b"Serif");
            ftab.add_8(10);
            ftab.add_mem(if is_mov { b"Sans-Serif" } else { b"Sans-serif" });
            if !is_mov {
                ftab.add_8(9);
                ftab.add_mem(b"Monospace");
            }
            box_gather(&mut tx3g, Some(ftab));
        }
        Some(tx3g)
    } else if track.fmt.codec == VLC_CODEC_WEBVTT {
        let mut wvtt = box_new("wvtt");
        fill_sample_desc_box_header(&mut wvtt, 1);
        let vttc = box_new("vttc");
        box_gather(&mut wvtt, Some(vttc));
        Some(wvtt)
    } else if track.fmt.codec == VLC_CODEC_TTML {
        let mut stpp = box_new("stpp");
        fill_sample_desc_box_header(&mut stpp, 1);
        stpp.add_mem(TT_NS.as_bytes());
        stpp.add_8(b' ');
        stpp.add_mem(TT_NS_STYLING.as_bytes());
        stpp.add_8(0); // NUL terminator of TT_NS_STYLING
        stpp.add_8(0); // schema
        stpp.add_8(0); // ext-mime
        Some(stpp)
    } else if track.fmt.codec == VLC_CODEC_SPU {
        let mut mp4s = box_full_new("mp4s", 0, 0);
        mp4s.add_32be(1);
        box_gather(&mut mp4s, Some(get_esds(track)));
        Some(mp4s)
    } else {
        None
    }
}

fn get_scaled_entry_duration(
    entry: &Mp4MuxSample,
    timescale: u32,
    total_mtime: &mut VlcTick,
    total_scaled: &mut i64,
) -> i64 {
    let total_scaled_to_mtime = vlc_tick_from_samples(*total_scaled, timescale);
    let diff = *total_mtime - total_scaled_to_mtime;
    let scaled = samples_from_vlc_tick(entry.length + diff, timescale);
    *total_mtime += entry.length;
    *total_scaled += scaled;
    scaled
}

fn get_stbl_box(
    mut log: Option<&mut MuxLog>,
    track: &Mp4MuxTrackInfo,
    is_mov: bool,
    stco64: bool,
    fragmented: bool,
) -> Option<Bo> {
    let mut stsd = box_full_new("stsd", 0, 0);
    stsd.add_32be(1);
    match track.fmt.cat {
        EsCategory::Audio => box_gather(&mut stsd, Some(get_soun_box(track, is_mov))),
        EsCategory::Video => box_gather(&mut stsd, Some(get_vide_box(track, is_mov))),
        EsCategory::Spu => box_gather(&mut stsd, get_text_box(track, is_mov)),
        _ => {}
    }

    let samples: &[Mp4MuxSample] = if fragmented { &[] } else { &track.samples };

    let mut stco = if stco64 {
        box_full_new("co64", 0, 0)
    } else {
        box_full_new("stco", 0, 0)
    };
    stco.add_32be(0); // entry-count (fixed later)

    let mut stsc = box_full_new("stsc", 0, 0);
    stsc.add_32be(0); // entry-count (fixed later)

    let mut chunk_count: u32 = 0;
    let mut stsc_last_val: usize = 0;
    let mut stsc_entries: u32 = 0;
    let mut i = 0usize;
    while i < samples.len() {
        let first = i;
        if stco64 {
            stco.add_64be(samples[i].pos);
        } else {
            stco.add_32be(samples[i].pos as u32);
        }

        while i < samples.len() {
            if i >= samples.len() - 1
                || samples[i].pos + (samples[i].size as u64) != samples[i + 1].pos
            {
                i += 1;
                break;
            }
            i += 1;
        }

        let count_in_chunk = i - first;
        if stsc_last_val != count_in_chunk {
            stsc.add_32be(1 + chunk_count);
            stsc.add_32be(count_in_chunk as u32);
            stsc.add_32be(1);
            stsc_last_val = count_in_chunk;
            stsc_entries += 1;
        }
        chunk_count += 1;
    }

    stco.swap_32be(12, chunk_count);
    if let Some(l) = log.as_deref_mut() {
        l.dbg(format!("created {chunk_count} chunks (stco)"));
    }
    stsc.swap_32be(12, stsc_entries);

    // stts
    let mut stts = box_full_new("stts", 0, 0);
    stts.add_32be(0); // entry-count (fixed later)

    let mut total_mtime: VlcTick = 0;
    let mut total_scaled: i64 = 0;
    let mut stts_index: u32 = 0;
    let mut i = 0usize;
    while i < samples.len() {
        let first = i;
        let scaled = get_scaled_entry_duration(
            &samples[i],
            track.timescale,
            &mut total_mtime,
            &mut total_scaled,
        );

        let mut j = i + 1;
        while j < samples.len() {
            let mut total_mtime_next = total_mtime;
            let mut total_scaled_next = total_scaled;
            let scaled_next = get_scaled_entry_duration(
                &samples[j],
                track.timescale,
                &mut total_mtime_next,
                &mut total_scaled_next,
            );
            if scaled_next != scaled {
                break;
            }
            total_mtime = total_mtime_next;
            total_scaled = total_scaled_next;
            i = j;
            j += 1;
        }

        i += 1;
        stts.add_32be((i - first) as u32);
        stts.add_32be(scaled as u32);
        stts_index += 1;
    }
    stts.swap_32be(12, stts_index);

    // ctts
    let mut ctts: Option<Bo> = None;
    if track.has_bframes {
        let mut ctts_box = box_full_new("ctts", 0, 0);
        ctts_box.add_32be(0);
        let mut ctts_index: u32 = 0;
        let mut i = 0usize;
        while i < samples.len() {
            let first = i;
            let offset = samples[i].pts_dts;
            while i < samples.len() && samples[i].pts_dts == offset {
                i += 1;
            }
            ctts_box.add_32be((i - first) as u32);
            ctts_box.add_32be(samples_from_vlc_tick(offset, track.timescale) as u32);
            ctts_index += 1;
        }
        ctts_box.swap_32be(12, ctts_index);
        ctts = Some(ctts_box);
    }

    // stsz
    let mut stsz = box_full_new("stsz", 0, 0);
    let mut const_size: i32 = 0;
    for (idx, sample) in samples.iter().enumerate() {
        if idx == 0 {
            const_size = sample.size;
        } else if sample.size != const_size {
            const_size = 0;
            break;
        }
    }
    stsz.add_32be(const_size as u32);
    stsz.add_32be(samples.len() as u32);
    if const_size == 0 {
        for sample in samples {
            stsz.add_32be(sample.size as u32);
        }
    }

    // stss
    let mut stss: Option<Bo> = None;
    let mut stss_index: u32 = 0;
    if track.fmt.cat == EsCategory::Video || track.fmt.cat == EsCategory::Audio {
        let mut interval: VlcTick = -1;
        for (idx, sample) in samples.iter().enumerate() {
            if interval != -1 {
                interval += sample.length + sample.pts_dts;
                if interval < vlc_tick_from_sec(2) {
                    continue;
                }
            }
            if (sample.flags & BLOCK_FLAG_TYPE_I) != 0 {
                let stss_box = stss.get_or_insert_with(|| {
                    let mut b = box_full_new("stss", 0, 0);
                    b.add_32be(0);
                    b
                });
                stss_box.add_32be((1 + idx) as u32);
                stss_index += 1;
                interval = 0;
            }
        }
    }
    if let Some(ref mut stss_box) = stss {
        stss_box.swap_32be(12, stss_index);
    }

    let mut stbl = box_new("stbl");
    box_gather(&mut stbl, Some(stsd));
    box_gather(&mut stbl, Some(stts));
    if stss.is_some() {
        box_gather(&mut stbl, stss);
    }
    if ctts.is_some() {
        box_gather(&mut stbl, ctts);
    }
    box_gather(&mut stbl, Some(stsc));
    box_gather(&mut stbl, Some(stsz));
    box_gather(&mut stbl, Some(stco));

    Some(stbl)
}

fn apply_ar_to_width(vfmt: &VideoFormat) -> u32 {
    if vfmt.sar_num > 0 && vfmt.sar_den > 0 {
        ((vfmt.sar_num as i64) * (vfmt.visible_width as i64) / (vfmt.sar_den as i64)) as u32
    } else {
        vfmt.visible_width
    }
}

// -----------------------------------------------------------------------------
// ISO-639 Language Packing (`vlc_find_iso639`)
// -----------------------------------------------------------------------------

/// Maps ISO-639-1 (2-letter), ISO-639-2/B, and ISO-639-2/T codes to canonical ISO-639-2/T.
const ISO639_MAP: &[(&str, &str, &str)] = &[
    ("aa", "aar", "aar"),
    ("ab", "abk", "abk"),
    ("af", "afr", "afr"),
    ("ak", "aka", "aka"),
    ("sq", "sqi", "alb"),
    ("am", "amh", "amh"),
    ("ar", "ara", "ara"),
    ("an", "arg", "arg"),
    ("hy", "hye", "arm"),
    ("as", "asm", "asm"),
    ("av", "ava", "ava"),
    ("ae", "ave", "ave"),
    ("ay", "aym", "aym"),
    ("az", "aze", "aze"),
    ("ba", "bak", "bak"),
    ("bm", "bam", "bam"),
    ("eu", "eus", "baq"),
    ("be", "bel", "bel"),
    ("bn", "ben", "ben"),
    ("bi", "bis", "bis"),
    ("bs", "bos", "bos"),
    ("br", "bre", "bre"),
    ("bg", "bul", "bul"),
    ("my", "mya", "bur"),
    ("ca", "cat", "cat"),
    ("ch", "cha", "cha"),
    ("ce", "che", "che"),
    ("zh", "zho", "chi"),
    ("cu", "chu", "chu"),
    ("cv", "chv", "chv"),
    ("kw", "cor", "cor"),
    ("co", "cos", "cos"),
    ("cr", "cre", "cre"),
    ("cs", "ces", "cze"),
    ("da", "dan", "dan"),
    ("dv", "div", "div"),
    ("nl", "nld", "dut"),
    ("dz", "dzo", "dzo"),
    ("en", "eng", "eng"),
    ("eo", "epo", "epo"),
    ("et", "est", "est"),
    ("ee", "ewe", "ewe"),
    ("fo", "fao", "fao"),
    ("fj", "fij", "fij"),
    ("fi", "fin", "fin"),
    ("fr", "fra", "fre"),
    ("fy", "fry", "fry"),
    ("ff", "ful", "ful"),
    ("ka", "kat", "geo"),
    ("de", "deu", "ger"),
    ("gd", "gla", "gla"),
    ("ga", "gle", "gle"),
    ("gl", "glg", "glg"),
    ("gv", "glv", "glv"),
    ("el", "ell", "gre"),
    ("gn", "grn", "grn"),
    ("gu", "guj", "guj"),
    ("ht", "hat", "hat"),
    ("ha", "hau", "hau"),
    ("he", "heb", "heb"),
    ("hz", "her", "her"),
    ("hi", "hin", "hin"),
    ("ho", "hmo", "hmo"),
    ("hr", "hrv", "hrv"),
    ("hu", "hun", "hun"),
    ("ig", "ibo", "ibo"),
    ("is", "isl", "ice"),
    ("io", "ido", "ido"),
    ("ii", "iii", "iii"),
    ("iu", "iku", "iku"),
    ("ie", "ile", "ile"),
    ("ia", "ina", "ina"),
    ("id", "ind", "ind"),
    ("ik", "ipk", "ipk"),
    ("it", "ita", "ita"),
    ("jv", "jav", "jav"),
    ("ja", "jpn", "jpn"),
    ("kl", "kal", "kal"),
    ("kn", "kan", "kan"),
    ("ks", "kas", "kas"),
    ("kr", "kau", "kau"),
    ("kk", "kaz", "kaz"),
    ("km", "khm", "khm"),
    ("ki", "kik", "kik"),
    ("rw", "kin", "kin"),
    ("ky", "kir", "kir"),
    ("kv", "kom", "kom"),
    ("kg", "kon", "kon"),
    ("ko", "kor", "kor"),
    ("kj", "kua", "kua"),
    ("ku", "kur", "kur"),
    ("lo", "lao", "lao"),
    ("la", "lat", "lat"),
    ("lv", "lav", "lav"),
    ("li", "lim", "lim"),
    ("ln", "lin", "lin"),
    ("lt", "lit", "lit"),
    ("lb", "ltz", "ltz"),
    ("lu", "lub", "lub"),
    ("lg", "lug", "lug"),
    ("mk", "mkd", "mac"),
    ("mh", "mah", "mah"),
    ("ml", "mal", "mal"),
    ("mi", "mri", "mao"),
    ("mr", "mar", "mar"),
    ("ms", "msa", "may"),
    ("mg", "mlg", "mlg"),
    ("mt", "mlt", "mlt"),
    ("mn", "mon", "mon"),
    ("na", "nau", "nau"),
    ("nv", "nav", "nav"),
    ("nr", "nbl", "nbl"),
    ("nd", "nde", "nde"),
    ("ng", "ndo", "ndo"),
    ("ne", "nep", "nep"),
    ("nn", "nno", "nno"),
    ("nb", "nob", "nob"),
    ("no", "nor", "nor"),
    ("ny", "nya", "nya"),
    ("oc", "oci", "oci"),
    ("oj", "oji", "oji"),
    ("or", "ori", "ori"),
    ("om", "orm", "orm"),
    ("os", "oss", "oss"),
    ("pa", "pan", "pan"),
    ("fa", "fas", "per"),
    ("pi", "pli", "pli"),
    ("pl", "pol", "pol"),
    ("pt", "por", "por"),
    ("ps", "pus", "pus"),
    ("qu", "que", "que"),
    ("rm", "roh", "roh"),
    ("ro", "ron", "rum"),
    ("rn", "run", "run"),
    ("ru", "rus", "rus"),
    ("sg", "sag", "sag"),
    ("sa", "san", "san"),
    ("si", "sin", "sin"),
    ("sk", "slk", "slo"),
    ("sl", "slv", "slv"),
    ("se", "sme", "sme"),
    ("sm", "smo", "smo"),
    ("sn", "sna", "sna"),
    ("sd", "snd", "snd"),
    ("so", "som", "som"),
    ("st", "sot", "sot"),
    ("es", "spa", "spa"),
    ("sc", "srd", "srd"),
    ("sr", "srp", "srp"),
    ("ss", "ssw", "ssw"),
    ("su", "sun", "sun"),
    ("sw", "swa", "swa"),
    ("sv", "swe", "swe"),
    ("ty", "tah", "tah"),
    ("ta", "tam", "tam"),
    ("tt", "tat", "tat"),
    ("te", "tel", "tel"),
    ("tg", "tgk", "tgk"),
    ("tl", "tgl", "tgl"),
    ("th", "tha", "tha"),
    ("bo", "bod", "tib"),
    ("ti", "tir", "tir"),
    ("to", "ton", "ton"),
    ("tn", "tsn", "tsn"),
    ("ts", "tso", "tso"),
    ("tk", "tuk", "tuk"),
    ("tr", "tur", "tur"),
    ("tw", "twi", "twi"),
    ("ug", "uig", "uig"),
    ("uk", "ukr", "ukr"),
    ("ur", "urd", "urd"),
    ("uz", "uzb", "uzb"),
    ("ve", "ven", "ven"),
    ("vi", "vie", "vie"),
    ("vo", "vol", "vol"),
    ("cy", "cym", "wel"),
    ("wa", "wln", "wln"),
    ("wo", "wol", "wol"),
    ("xh", "xho", "xho"),
    ("yi", "yid", "yid"),
    ("yo", "yor", "yor"),
    ("za", "zha", "zha"),
    ("zu", "zul", "zul"),
    ("", "und", "und"),
];

/// Resolve an ISO-639-1 or ISO-639-2 code into its 15-bit packed MP4 `mdhd` language field.
pub fn encode_iso639_mp4_lang(code: &str) -> u16 {
    let lower = code.trim().to_ascii_lowercase();
    let iso2t: Option<&str> = match lower.len() {
        2 => ISO639_MAP
            .iter()
            .find(|(c1, _, _)| *c1 == lower)
            .map(|(_, t, _)| *t),
        3 => ISO639_MAP
            .iter()
            .find(|(_, _, b)| *b == lower)
            .or_else(|| ISO639_MAP.iter().find(|(_, t, _)| *t == lower))
            .map(|(_, t, _)| *t),
        _ => None,
    };

    if let Some(t) = iso2t {
        let b = t.as_bytes();
        if b.len() == 3 && b.iter().all(|c| (0x61..=0x7a).contains(c)) {
            return (((b[0] - 0x60) as u16) << 10)
                | (((b[1] - 0x60) as u16) << 5)
                | ((b[2] - 0x60) as u16);
        }
    }
    0
}

// -----------------------------------------------------------------------------
// Mux Capability Check (`mp4mux_CanMux`)
// -----------------------------------------------------------------------------

/// Check whether `fmt` can be muxed into an MP4/MOV stream with `brand` and `fragmented` mode.
pub fn mp4mux_can_mux(
    mut log: Option<&mut MuxLog>,
    fmt: &EsFormat,
    brand: VlcFourcc,
    fragmented: bool,
) -> bool {
    match fmt.codec {
        c if c == VLC_CODEC_U8
            || c == VLC_CODEC_S16L
            || c == VLC_CODEC_S16B
            || c == VLC_CODEC_S24L
            || c == VLC_CODEC_S24B
            || c == VLC_CODEC_S32L
            || c == VLC_CODEC_S32B
            || c == VLC_CODEC_F32L
            || c == VLC_CODEC_F32B
            || c == VLC_CODEC_F64L
            || c == VLC_CODEC_F64B
            || c == VLC_CODEC_MULAW
            || c == VLC_CODEC_ALAW
            || c == VLC_CODEC_A52
            || c == VLC_CODEC_DTS
            || c == VLC_CODEC_EAC3
            || c == VLC_CODEC_MP4V
            || c == VLC_CODEC_MPGA
            || c == VLC_CODEC_MP2
            || c == VLC_CODEC_MP3
            || c == VLC_CODEC_MPGV
            || c == VLC_CODEC_MP2V
            || c == VLC_CODEC_MP1V
            || c == VLC_CODEC_MJPG
            || c == VLC_CODEC_MJPGB
            || c == VLC_CODEC_SVQ1
            || c == VLC_CODEC_SVQ3
            || c == VLC_CODEC_H263
            || c == VLC_CODEC_AMR_NB
            || c == VLC_CODEC_AMR_WB
            || c == VLC_CODEC_YUV4
            || c == VLC_CODEC_YV12
            || c == VLC_CODEC_UYVY
            || c == VLC_CODEC_YUYV
            || c == VLC_CODEC_V210
            || c == VLC_CODEC_V308
            || c == VLC_CODEC_V408
            || c == VLC_CODEC_V410
            || c == VLC_CODEC_VC1
            || c == VLC_CODEC_WMAP
            || c == VLC_CODEC_AV1 =>
        {
            true
        }
        c if c == VLC_CODEC_OPUS || c == VLC_CODEC_FLAC => {
            if brand == BRAND_QT__ {
                if let Some(l) = log.as_deref_mut() {
                    l.err(format!("{} has no QuickTime mapping", fmt.codec));
                }
                return false;
            }
            let config = if c == VLC_CODEC_OPUS {
                get_dops_tag(&fmt.extra)
            } else {
                get_dfla_tag(&fmt.extra)
            };
            if config.is_none() {
                if let Some(l) = log.as_deref_mut() {
                    l.err(format!("Missing or invalid extradata for {}", fmt.codec));
                }
                return false;
            }
            true
        }
        c if c == VLC_CODEC_MP4A => {
            if fmt.extra.is_empty() {
                if let Some(l) = log.as_deref_mut() {
                    l.err("Missing AudioDescriptor for AAC".to_string());
                }
                return false;
            }
            true
        }
        c if c == VLC_CODEC_H264 => {
            if !fmt.extra.is_empty() {
                if fmt.extra[0] == 0x01 {
                    if let Some(l) = log.as_deref_mut() {
                        l.err("H264 input is not annexB. Missing packetizer ?".to_string());
                    }
                    return false;
                }
            } else if let Some(l) = log.as_deref_mut() {
                l.warn(
                    "H264 muxing from AnnexB source will set an incorrect default profile"
                        .to_string(),
                );
            }
            true
        }
        c if c == VLC_CODEC_HEVC => {
            if fmt.extra.is_empty() {
                if let Some(l) = log.as_deref_mut() {
                    l.err("HEVC muxing from AnnexB source is unsupported".to_string());
                }
                return false;
            }
            true
        }
        c if c == VLC_CODEC_VVC => {
            if fmt.extra.is_empty() {
                if let Some(l) = log.as_deref_mut() {
                    l.err("H266 muxing from AnnexB source is unsupported".to_string());
                }
                return false;
            }
            true
        }
        c if c == VLC_CODEC_SPU => brand != BRAND_QT__,
        c if c == VLC_CODEC_SUBT => {
            if let Some(l) = log.as_deref_mut() {
                l.warn("subtitle track added like in .mov (even when creating .mp4)".to_string());
            }
            !fragmented
        }
        c if c == VLC_CODEC_TTML => true,
        c if c == VLC_CODEC_QTXT || c == VLC_CODEC_TX3G || c == VLC_CODEC_WEBVTT => !fragmented,
        _ => false,
    }
}

// -----------------------------------------------------------------------------
// Unit Tests
// -----------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ftyp_and_extra_brands_for_formats() {
        let mut h = Mp4MuxHandle::new(Mp4MuxOptions::NONE);
        h.set_brand(BRAND_ISOM, 0);
        let fmt = EsFormat::new(EsCategory::Audio, VLC_CODEC_MP4A);
        let idx = h.add_track(1, &fmt, 48_000).expect("track 1 added");
        assert_eq!(idx, 0);

        let ftyp = h.get_ftyp();
        assert_eq!(&ftyp.data[4..8], b"ftyp");
        assert_eq!(&ftyp.data[8..12], b"isom");
        assert_eq!(u32::from_be_bytes([ftyp.data[0], ftyp.data[1], ftyp.data[2], ftyp.data[3]]) as usize, ftyp.size());
        // Single MP4A track adds mp41 and M4A
        assert!(ftyp.data[16..].chunks_exact(4).any(|c| c == b"mp41"));
        assert!(ftyp.data[16..].chunks_exact(4).any(|c| c == b"M4A "));
    }

    #[test]
    fn dops_and_dfla_validation() {
        // Valid OpusHead (stereo, rate=48000, family=0)
        let mut opus_head = Vec::from(&b"OpusHead"[..]);
        opus_head.push(1); // version
        opus_head.push(2); // channels
        opus_head.extend_from_slice(&312u16.to_le_bytes()); // preskip
        opus_head.extend_from_slice(&48_000u32.to_le_bytes()); // input rate
        opus_head.extend_from_slice(&0u16.to_le_bytes()); // gain
        opus_head.push(0); // mapping family 0
        let dops = get_dops_tag(&opus_head).expect("valid OpusHead");
        assert_eq!(&dops.data[4..8], b"dOps");
        assert_eq!(dops.data[9], 2);

        // QuickTime rejects Opus; ISO accepts valid Opus
        let mut opus_fmt = EsFormat::new(EsCategory::Audio, VLC_CODEC_OPUS);
        opus_fmt.extra = opus_head;
        assert!(!mp4mux_can_mux(None, &opus_fmt, BRAND_QT__, false));
        assert!(mp4mux_can_mux(None, &opus_fmt, BRAND_ISOM, false));

        // Valid fLaC + STREAMINFO block
        let mut flac_extra = Vec::from(&b"fLaC"[..]);
        flac_extra.push(0x80); // last block, type 0
        flac_extra.extend_from_slice(&[0x00, 0x00, 34]);
        flac_extra.extend_from_slice(&[0u8; 34]);
        let dfla = get_dfla_tag(&flac_extra).expect("valid fLaC streaminfo");
        assert_eq!(&dfla.data[4..8], b"dfLa");
        assert_eq!(dfla.size(), 8 + 4 + 4 + 34);
    }

    #[test]
    fn moov_stbl_chunks_and_iso639_encoding() {
        assert_eq!(encode_iso639_mp4_lang("en"), encode_iso639_mp4_lang("eng"));
        assert_eq!(encode_iso639_mp4_lang("fre"), encode_iso639_mp4_lang("fra"));
        assert_ne!(encode_iso639_mp4_lang("eng"), 0);

        let mut h = Mp4MuxHandle::new(Mp4MuxOptions::NONE);
        h.set_brand(BRAND_ISOM, 0);
        let mut vfmt = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        vfmt.language = Some("en".to_string());
        vfmt.video.visible_width = 1280;
        vfmt.video.visible_height = 720;
        // Minimal Annex-B SPS + PPS
        vfmt.extra = vec![
            0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0xc0, 0x1f, 0x00, 0x00, 0x00, 0x01, 0x68, 0xce,
            0x3c, 0x80,
        ];

        let tidx = h.add_track(1, &vfmt, 90_000).expect("video track");
        let tk = h.track_mut(tidx).unwrap();
        tk.add_sample(Mp4MuxSample {
            pos: 48,
            size: 1000,
            pts_dts: 0,
            length: vlc_tick_from_ms(33),
            flags: BLOCK_FLAG_TYPE_I,
        });
        tk.add_sample(Mp4MuxSample {
            pos: 1048,
            size: 500,
            pts_dts: vlc_tick_from_ms(33),
            length: vlc_tick_from_ms(33),
            flags: 0,
        });
        assert!(tk.has_bframes());

        let mut log = MuxLog::default();
        let moov = h.get_moov_with_timestamp(Some(&mut log), 0, 3_000_000_000);
        assert_eq!(&moov.data[4..8], b"moov");
        let declared_size =
            u32::from_be_bytes([moov.data[0], moov.data[1], moov.data[2], moov.data[3]]) as usize;
        assert_eq!(declared_size, moov.size());
        assert!(moov.data.windows(4).any(|w| w == b"avcC"));
        assert!(moov.data.windows(4).any(|w| w == b"ctts"));
        assert!(moov.data.windows(4).any(|w| w == b"stss"));
    }

    #[test]
    fn fragmented_moov_contains_mvex_and_trex() {
        let mut h = Mp4MuxHandle::new(Mp4MuxOptions::FRAGMENTED);
        h.set_64bit_ext();
        assert!(h.is_option(Mp4MuxOptions::USE64BITEXT));

        let mut afmt = EsFormat::new(EsCategory::Audio, VLC_CODEC_MP4A);
        afmt.audio.channels = 2;
        afmt.audio.rate = 48_000;
        afmt.audio.frame_length = 1024;
        afmt.extra = vec![0x11, 0x90];

        let tidx = h.add_track(1, &afmt, 48_000).unwrap();
        h.track_mut(tidx).unwrap().add_sample(Mp4MuxSample {
            pos: 0,
            size: 256,
            pts_dts: 0,
            length: vlc_tick_from_ms(21),
            flags: BLOCK_FLAG_TYPE_I,
        });

        let moov = h.get_moov_with_timestamp(None, vlc_tick_from_sec(1), 3_000_000_000);
        assert!(moov.data.windows(4).any(|w| w == b"mvex"));
        assert!(moov.data.windows(4).any(|w| w == b"mehd"));
        assert!(moov.data.windows(4).any(|w| w == b"trex"));
        assert_eq!(h.track(tidx).unwrap().get_default_sample_size(), 256);
    }
}
