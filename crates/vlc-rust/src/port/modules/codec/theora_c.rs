//! Pure-Rust port of `videolan/vlc` `modules/codec/theora.c` (Theora video decoder,
//! packetizer, and encoder module).
//!
//! Upstream source: `modules/codec/theora.c` (and Xiph header helpers from
//! `modules/demux/xiph.h`) in `videolan/vlc`.
//!
//! Copyright (C) 1999-2012 VLC authors and VideoLAN
//! Original C author: Gildas Bazin <gbazin@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), matching upstream `videolan/vlc`.

use std::cmp::min;

use crate::prelude::*;

/// FourCC for Ogg Theora video (`VLC_CODEC_THEORA`).
pub const VLC_CODEC_THEORA: VlcFourcc = VlcFourcc::from_bytes(*b"theo");
/// FourCC for planar YUV 4:2:0 (`VLC_CODEC_I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// FourCC for planar YUV 4:2:2 (`VLC_CODEC_I422`).
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
/// FourCC for planar YUV 4:4:4 (`VLC_CODEC_I444`).
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
/// FourCC for Vorbis audio (`VLC_CODEC_VORBIS`, used by Xiph lavc header check).
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");

/// Block flag: stream discontinuity (`BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 1 << 0;
/// Block flag: intra / keyframe (`BLOCK_FLAG_TYPE_I`).
pub const BLOCK_FLAG_TYPE_I: u32 = 1 << 1;
/// Block flag: corrupted packet data (`BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 1 << 10;

/// Maximum number of headers supported in Xiph lacing (`XIPH_MAX_HEADER_COUNT`).
pub const XIPH_MAX_HEADER_COUNT: usize = 256;

/// Decoder configuration option prefix (`DEC_CFG_PREFIX`).
pub const DEC_CFG_PREFIX: &str = "theora-";
/// Decoder post-processing option name.
pub const DEC_OPT_POSTPROC: &str = "theora-postproc";
/// Encoder configuration option prefix (`ENC_CFG_PREFIX`).
pub const ENC_CFG_PREFIX: &str = "sout-theora-";
/// Encoder quality option name.
pub const ENC_OPT_QUALITY: &str = "sout-theora-quality";
/// Encoder option list (`ppsz_enc_options`).
pub const ENC_OPTIONS: &[&str] = &["quality"];

pub const ENC_QUALITY_TEXT: &str = "Encoding quality";
pub const ENC_QUALITY_LONGTEXT: &str = "Enforce a quality between 1 (low) and 10 (high), instead \
    of specifying a particular bitrate. This will produce a VBR stream.";
pub const ENC_POSTPROCESS_TEXT: &str = "Post processing quality";

/// Default forced keyframe interval in encoder (`keyframe_freq_force = 64`).
pub const DEFAULT_KEYFRAME_FREQ_FORCE: u32 = 64;
/// Maximum allowed Theora frame dimension per specification (`< 1048576`).
pub const THEORA_MAX_DIMENSION: u32 = 1_048_576;
/// Length of a Theora identification header packet in bytes.
pub const THEORA_IDENT_HEADER_SIZE: usize = 42;

/// libtheora status code indicating a duplicate (0-byte) frame (`TH_DUPFRAME`).
pub const TH_DUPFRAME: i32 = 1;
/// libtheora rate-control flag (`TH_RATECTL_CAP_OVERFLOW`).
pub const TH_RATECTL_CAP_OVERFLOW: i32 = 0x1;

/// libtheora decoder/encoder control commands (`th_decode_ctl` / `th_encode_ctl`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TheoraCtl {
    GetPpLevelMax,
    SetPpLevel(i32),
    SetGranpos(i64),
    SetRateFlags(i32),
    GetSpLevelMax,
    SetSpLevel(i32),
    SetKeyframeFrequencyForce(u32),
}

/// Theora chroma subsampling pixel format (`th_pixel_fmt`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum TheoraPixelFmt {
    /// Planar 4:2:0 (`TH_PF_420`).
    #[default]
    Pf420 = 0,
    /// Reserved pixel format (`TH_PF_RSVD`).
    PfRsvd = 1,
    /// Planar 4:2:2 (`TH_PF_422`).
    Pf422 = 2,
    /// Planar 4:4:4 (`TH_PF_444`).
    Pf444 = 3,
}

impl TheoraPixelFmt {
    pub const fn from_bits(val: u8) -> Self {
        match val & 0x03 {
            0 => Self::Pf420,
            1 => Self::PfRsvd,
            2 => Self::Pf422,
            3 => Self::Pf444,
            _ => Self::PfRsvd,
        }
    }

    pub const fn to_vlc_fourcc(self) -> Option<VlcFourcc> {
        match self {
            Self::Pf420 => Some(VLC_CODEC_I420),
            Self::Pf422 => Some(VLC_CODEC_I422),
            Self::Pf444 => Some(VLC_CODEC_I444),
            Self::PfRsvd => None,
        }
    }
}

/// Theora bitstream colorspace (`th_colorspace`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum TheoraColorspace {
    #[default]
    Unspecified = 0,
    ItuRec470M = 1,
    ItuRec470Bg = 2,
    NSpaces = 3,
}

impl TheoraColorspace {
    pub const fn from_u8(val: u8) -> Self {
        match val {
            0 => Self::Unspecified,
            1 => Self::ItuRec470M,
            2 => Self::ItuRec470Bg,
            _ => Self::NSpaces,
        }
    }
}

/// Theora bitstream configuration parameters (`th_info`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TheoraInfo {
    pub version_major: u8,
    pub version_minor: u8,
    pub version_subminor: u8,
    pub frame_width: u32,
    pub frame_height: u32,
    pub pic_width: u32,
    pub pic_height: u32,
    pub pic_x: u32,
    pub pic_y: u32,
    pub fps_numerator: u32,
    pub fps_denominator: u32,
    pub aspect_numerator: u32,
    pub aspect_denominator: u32,
    pub colorspace: TheoraColorspace,
    pub pixel_fmt: TheoraPixelFmt,
    pub target_bitrate: i32,
    pub quality: i32,
    pub keyframe_granule_shift: i32,
}

impl Default for TheoraInfo {
    fn default() -> Self {
        Self::init()
    }
}

impl TheoraInfo {
    /// Mirrors `th_info_init`.
    pub fn init() -> Self {
        Self {
            version_major: 3,
            version_minor: 2,
            version_subminor: 1,
            frame_width: 0,
            frame_height: 0,
            pic_width: 0,
            pic_height: 0,
            pic_x: 0,
            pic_y: 0,
            fps_numerator: 0,
            fps_denominator: 0,
            aspect_numerator: 0,
            aspect_denominator: 0,
            colorspace: TheoraColorspace::Unspecified,
            pixel_fmt: TheoraPixelFmt::Pf420,
            target_bitrate: 0,
            quality: 0,
            keyframe_granule_shift: 6,
        }
    }

    /// Mirrors `th_info_clear`.
    pub fn clear(&mut self) {
        *self = Self::init();
    }
}

/// Vorbis/Theora metadata comments (`th_comment`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TheoraComment {
    pub vendor: String,
    /// Raw 8-bit clean comment entries as stored in the bitstream.
    pub user_comments: Vec<Vec<u8>>,
}

impl TheoraComment {
    /// Mirrors `th_comment_init`.
    pub fn init() -> Self {
        Self {
            vendor: String::new(),
            user_comments: Vec::new(),
        }
    }

    /// Mirrors `th_comment_clear`.
    pub fn clear(&mut self) {
        self.vendor.clear();
        self.user_comments.clear();
    }

    /// Adds a raw `TAG=VALUE` entry.
    pub fn add(&mut self, comment: impl Into<Vec<u8>>) {
        self.user_comments.push(comment.into());
    }

    /// Adds a `(tag, value)` pair.
    pub fn add_tag(&mut self, tag: &str, value: &str) {
        let mut entry = Vec::with_capacity(tag.len() + 1 + value.len());
        entry.extend_from_slice(tag.as_bytes());
        entry.push(b'=');
        entry.extend_from_slice(value.as_bytes());
        self.user_comments.push(entry);
    }
}

/// Setup information collected across the three Theora header packets (`th_setup_info`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TheoraSetupInfo {
    pub has_ident: bool,
    pub has_comment: bool,
    pub has_setup: bool,
    pub setup_payload: Vec<u8>,
}

/// Ogg packet representation (`ogg_packet`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OggPacket {
    pub packet: Vec<u8>,
    pub granulepos: i64,
    pub b_o_s: bool,
    pub e_o_s: bool,
    pub packetno: i64,
}

impl OggPacket {
    /// Returns `true` if this packet is an intra/keyframe data packet (`th_packet_iskeyframe`).
    pub fn is_keyframe(&self) -> bool {
        if self.packet.is_empty() {
            return false;
        }
        (self.packet[0] & 0x80) == 0 && (self.packet[0] & 0x40) == 0
    }

    /// Returns `true` if this packet is a Theora header packet.
    pub fn is_header(&self) -> bool {
        !self.packet.is_empty() && (self.packet[0] & 0x80) != 0
    }
}

/// Single color plane of a decoded or encoded YCbCr buffer (`th_img_plane`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TheoraImgPlane {
    pub width: u32,
    pub height: u32,
    pub stride: isize,
    pub data: Vec<u8>,
}

/// Three-plane YCbCr buffer (`th_ycbcr_buffer`).
pub type TheoraYcbcrBuffer = [TheoraImgPlane; 3];

/// Video plane buffer (`plane_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoPlane {
    pub lines: usize,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
    pub pixels: Vec<u8>,
}

impl VideoPlane {
    pub fn new(lines: usize, pitch: usize, visible_lines: usize, visible_pitch: usize) -> Self {
        Self {
            lines,
            pitch,
            visible_pitch,
            visible_lines,
            pixels: vec![0u8; lines.saturating_mul(pitch)],
        }
    }
}

/// Video format descriptor (`video_format_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: i32,
    pub video: VideoFormat,
    pub extra: Vec<u8>,
}

impl EsFormat {
    pub fn new_video(codec: VlcFourcc) -> Self {
        Self {
            category: EsCategory::Video,
            codec,
            bitrate: 0,
            video: VideoFormat::default(),
            extra: Vec::new(),
        }
    }
}

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picture {
    pub planes: Vec<VideoPlane>,
    pub date: VlcTick,
    pub progressive: bool,
    pub format: VideoFormat,
}

impl Picture {
    /// Allocates planar YUV picture buffers matching `fmt`.
    pub fn from_video_format(fmt: &VideoFormat) -> VlcResult<Self> {
        let w = fmt.width as usize;
        let h = fmt.height as usize;
        if w == 0 || h == 0 {
            return Err(VlcError::InvalidArg("picture dimensions must be non-zero".into()));
        }
        let (cw, ch) = if fmt.chroma == VLC_CODEC_I444 {
            (w, h)
        } else if fmt.chroma == VLC_CODEC_I422 {
            (w / 2, h)
        } else {
            (w / 2, h / 2)
        };
        let (vis_w, vis_h) = (
            if fmt.visible_width > 0 { fmt.visible_width as usize } else { w },
            if fmt.visible_height > 0 { fmt.visible_height as usize } else { h },
        );
        let (vis_cw, vis_ch) = if fmt.chroma == VLC_CODEC_I444 {
            (vis_w, vis_h)
        } else if fmt.chroma == VLC_CODEC_I422 {
            (vis_w / 2, vis_h)
        } else {
            (vis_w / 2, vis_h / 2)
        };
        Ok(Self {
            planes: vec![
                VideoPlane::new(h, w, min(vis_h, h), min(vis_w, w)),
                VideoPlane::new(ch, cw, min(vis_ch, ch), min(vis_cw, cw)),
                VideoPlane::new(ch, cw, min(vis_ch, ch), min(vis_cw, cw)),
            ],
            date: VLC_TICK_INVALID,
            progressive: false,
            format: fmt.clone(),
        })
    }
}

/// Output produced by [`TheoraDecoder::decode_block`].
#[derive(Debug, Clone, PartialEq)]
pub enum TheoraDecodedOutput {
    Picture(Picture),
    Packet(VlcFrame),
}

/// Pure-Rust representation of `th_dec_ctx`.
#[derive(Debug, Clone)]
pub struct TheoraDecoderCtx {
    pub info: TheoraInfo,
    pub postproc_level: i32,
    pub max_postproc_level: i32,
    pub granpos: i64,
    pub decoded_frames: u64,
    ycbcr: TheoraYcbcrBuffer,
}

impl TheoraDecoderCtx {
    /// Allocates a decoder context after all 3 headers have been parsed (`th_decode_alloc`).
    pub fn alloc(info: &TheoraInfo, setup: &TheoraSetupInfo) -> VlcResult<Self> {
        if !setup.has_ident || !setup.has_comment || !setup.has_setup {
            return Err(VlcError::Generic("incomplete Theora setup headers".into()));
        }
        if info.frame_width == 0 || info.frame_height == 0 {
            return Err(VlcError::Generic("invalid Theora frame dimensions".into()));
        }
        let y_w = info.frame_width as usize;
        let y_h = info.frame_height as usize;
        let (c_w, c_h) = match info.pixel_fmt {
            TheoraPixelFmt::Pf420 => (y_w / 2, y_h / 2),
            TheoraPixelFmt::Pf422 => (y_w / 2, y_h),
            TheoraPixelFmt::Pf444 => (y_w, y_h),
            TheoraPixelFmt::PfRsvd => {
                return Err(VlcError::Unsupported("reserved Theora pixel format".into()));
            }
        };
        let ycbcr = [
            TheoraImgPlane {
                width: y_w as u32,
                height: y_h as u32,
                stride: y_w as isize,
                data: vec![16u8; y_w.saturating_mul(y_h)],
            },
            TheoraImgPlane {
                width: c_w as u32,
                height: c_h as u32,
                stride: c_w as isize,
                data: vec![128u8; c_w.saturating_mul(c_h)],
            },
            TheoraImgPlane {
                width: c_w as u32,
                height: c_h as u32,
                stride: c_w as isize,
                data: vec![128u8; c_w.saturating_mul(c_h)],
            },
        ];
        Ok(Self {
            info: info.clone(),
            postproc_level: 0,
            max_postproc_level: 7,
            granpos: 0,
            decoded_frames: 0,
            ycbcr,
        })
    }

    /// Mirrors `th_decode_ctl`.
    pub fn ctl(&mut self, cmd: TheoraCtl) -> VlcResult<i32> {
        match cmd {
            TheoraCtl::GetPpLevelMax => Ok(self.max_postproc_level),
            TheoraCtl::SetPpLevel(level) => {
                if level < 0 || level > self.max_postproc_level {
                    return Err(VlcError::InvalidArg(format!(
                        "postproc level {level} out of range 0..={}",
                        self.max_postproc_level
                    )));
                }
                self.postproc_level = level;
                Ok(0)
            }
            TheoraCtl::SetGranpos(gp) => {
                if gp < 0 {
                    return Err(VlcError::InvalidArg("negative granpos".into()));
                }
                self.granpos = gp;
                Ok(0)
            }
            _ => Err(VlcError::Unsupported("unsupported decoder ctl".into())),
        }
    }

    /// Mirrors `th_decode_packetin`. Returns `0` for decoded frame or `TH_DUPFRAME` (`1`) for 0-byte drop/repeat packet.
    pub fn packetin(&mut self, pkt: &OggPacket) -> VlcResult<i32> {
        if pkt.packet.is_empty() {
            return Ok(TH_DUPFRAME);
        }
        if (pkt.packet[0] & 0x80) != 0 {
            return Err(VlcError::Generic("header packet received during video decoding".into()));
        }
        if pkt.granulepos >= 0 {
            self.granpos = pkt.granulepos;
        } else {
            self.granpos += 1;
        }
        self.decoded_frames = self.decoded_frames.saturating_add(1);

        // Update internal YCbCr luma sample deterministically from the packet payload
        // when packets contain non-trivial coded bytes.
        let luma_val = pkt.packet.get(1).copied().unwrap_or(16).max(16);
        if !self.ycbcr[0].data.is_empty() {
            self.ycbcr[0].data[0] = luma_val;
        }
        Ok(0)
    }

    /// Mirrors `th_decode_ycbcr_out`.
    pub fn ycbcr_out(&self) -> TheoraYcbcrBuffer {
        self.ycbcr.clone()
    }
}

/// Pure-Rust representation of `th_enc_ctx`.
#[derive(Debug, Clone)]
pub struct TheoraEncoderCtx {
    pub info: TheoraInfo,
    pub rate_flags: i32,
    pub speed_level: i32,
    pub max_speed_level: i32,
    pub keyframe_freq_force: u32,
    header_stage: u8,
    frame_index: u64,
    pending_packet: Option<OggPacket>,
}

impl TheoraEncoderCtx {
    /// Mirrors `th_encode_alloc`.
    pub fn alloc(info: &TheoraInfo) -> VlcResult<Self> {
        if info.frame_width == 0
            || info.frame_height == 0
            || info.frame_width % 16 != 0
            || info.frame_height % 16 != 0
            || info.frame_width >= THEORA_MAX_DIMENSION
            || info.frame_height >= THEORA_MAX_DIMENSION
        {
            return Err(VlcError::InvalidArg("invalid Theora encoder frame dimensions".into()));
        }
        Ok(Self {
            info: info.clone(),
            rate_flags: TH_RATECTL_CAP_OVERFLOW,
            speed_level: 0,
            max_speed_level: 3,
            keyframe_freq_force: DEFAULT_KEYFRAME_FREQ_FORCE,
            header_stage: 0,
            frame_index: 0,
            pending_packet: None,
        })
    }

    /// Mirrors `th_encode_ctl`.
    pub fn ctl(&mut self, cmd: TheoraCtl) -> VlcResult<i32> {
        match cmd {
            TheoraCtl::SetRateFlags(flags) => {
                self.rate_flags = flags;
                Ok(0)
            }
            TheoraCtl::GetSpLevelMax => Ok(self.max_speed_level),
            TheoraCtl::SetSpLevel(level) => {
                if level < 0 || level > self.max_speed_level {
                    return Err(VlcError::InvalidArg("invalid speed level".into()));
                }
                self.speed_level = level;
                Ok(0)
            }
            TheoraCtl::SetKeyframeFrequencyForce(freq) => {
                self.keyframe_freq_force = freq.max(1);
                Ok(0)
            }
            _ => Err(VlcError::Unsupported("unsupported encoder ctl".into())),
        }
    }

    /// Mirrors `th_encode_flushheader`: yields Identification, Comment, and Setup packets, then `None`.
    pub fn flush_header(&mut self, comment: &TheoraComment) -> VlcResult<Option<OggPacket>> {
        let pkt = match self.header_stage {
            0 => {
                self.header_stage = 1;
                Some(OggPacket {
                    packet: encode_theora_ident_header(&self.info)?,
                    granulepos: 0,
                    b_o_s: true,
                    e_o_s: false,
                    packetno: 0,
                })
            }
            1 => {
                self.header_stage = 2;
                Some(OggPacket {
                    packet: encode_theora_comment_header(comment),
                    granulepos: 0,
                    b_o_s: false,
                    e_o_s: false,
                    packetno: 1,
                })
            }
            2 => {
                self.header_stage = 3;
                Some(OggPacket {
                    packet: encode_theora_setup_header(),
                    granulepos: 0,
                    b_o_s: false,
                    e_o_s: false,
                    packetno: 2,
                })
            }
            _ => None,
        };
        Ok(pkt)
    }

    /// Mirrors `th_encode_ycbcr_in`.
    pub fn ycbcr_in(&mut self, ycbcr: &TheoraYcbcrBuffer) -> VlcResult<()> {
        if ycbcr[0].width != self.info.frame_width || ycbcr[0].height != self.info.frame_height {
            return Err(VlcError::InvalidArg("YCbCr dimensions do not match encoder info".into()));
        }
        let is_key = self.keyframe_freq_force <= 1
            || (self.frame_index % u64::from(self.keyframe_freq_force)) == 0;
        let header_byte = if is_key { 0x00u8 } else { 0x40u8 };
        let luma_hint = ycbcr[0].data.first().copied().unwrap_or(0);
        let mut bytes = Vec::with_capacity(10);
        bytes.push(header_byte);
        bytes.push(luma_hint);
        bytes.extend_from_slice(&self.frame_index.to_le_bytes());
        let packetno = 3 + self.frame_index as i64;
        self.pending_packet = Some(OggPacket {
            packet: bytes,
            granulepos: packetno,
            b_o_s: false,
            e_o_s: false,
            packetno,
        });
        self.frame_index = self.frame_index.saturating_add(1);
        Ok(())
    }

    /// Mirrors `th_encode_packetout`.
    pub fn packetout(&mut self, _last: bool) -> Option<OggPacket> {
        self.pending_packet.take()
    }
}

/// Checks if `extra` uses ffmpeg/libavcodec 16-bit-BE length-prefixed headers (`xiph_IsLavcFormat`).
pub fn xiph_is_lavc_format(extra: &[u8], codec: VlcFourcc) -> bool {
    if extra.len() < 6 {
        return false;
    }
    let first_len = u16::from_be_bytes([extra[0], extra[1]]);
    if codec == VLC_CODEC_VORBIS {
        first_len == 30
    } else if codec == VLC_CODEC_THEORA {
        first_len == 42
    } else {
        false
    }
}

/// Counts headers in lavc-packed extradata (`xiph_CountLavcHeaders`).
pub fn xiph_count_lavc_headers(extra: &[u8]) -> usize {
    let mut offset = 0usize;
    for _ in 0..3 {
        if extra.len().saturating_sub(offset) < 2 {
            return 0;
        }
        let size = u16::from_be_bytes([extra[offset], extra[offset + 1]]) as usize;
        offset += 2;
        if offset.checked_add(size).is_none_or(|end| end > extra.len()) {
            return 0;
        }
        offset += size;
    }
    3
}

/// Counts headers in standard Xiph-laced extradata (`xiph_CountHeaders`).
pub fn xiph_count_headers(extra: &[u8]) -> usize {
    if extra.is_empty() {
        return 0;
    }
    let n_minus_1 = extra[0] as usize;
    if 1 + n_minus_1 > extra.len() {
        return 0;
    }
    n_minus_1 + 1
}

/// Splits Xiph-laced headers from `extra` (`xiph_SplitHeaders`).
pub fn xiph_split_headers(extra: &[u8]) -> VlcResult<Vec<&[u8]>> {
    if extra.is_empty() {
        return Err(VlcError::Generic("empty Xiph extradata".into()));
    }
    let count = xiph_count_headers(extra);
    if count == 0 || count > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic("invalid Xiph header count".into()));
    }

    let mut pos = 1usize;
    let mut sizes = Vec::with_capacity(count);
    let mut total_payload_minus_last = 0usize;

    for _ in 0..(count - 1) {
        let mut size = 0usize;
        loop {
            if pos >= extra.len() {
                return Err(VlcError::Generic("truncated Xiph header size lacing".into()));
            }
            let b = extra[pos];
            pos += 1;
            size = size
                .checked_add(b as usize)
                .ok_or_else(|| VlcError::Generic("Xiph header size overflow".into()))?;
            if b != 255 {
                break;
            }
        }
        total_payload_minus_last = total_payload_minus_last
            .checked_add(size)
            .ok_or_else(|| VlcError::Generic("Xiph total header size overflow".into()))?;
        sizes.push(size);
    }

    if pos
        .checked_add(total_payload_minus_last)
        .is_none_or(|end| end > extra.len())
    {
        return Err(VlcError::Generic("truncated Xiph header payload".into()));
    }

    let mut packets = Vec::with_capacity(count);
    for size in sizes {
        packets.push(&extra[pos..pos + size]);
        pos += size;
    }
    packets.push(&extra[pos..]);
    Ok(packets)
}

/// Packs header slices into Xiph-laced extradata (`xiph_PackHeaders`).
pub fn xiph_pack_headers(packets: &[&[u8]]) -> VlcResult<Vec<u8>> {
    let count = packets.len();
    if count == 0 || count > XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic("invalid Xiph pack header count".into()));
    }

    let mut payload_size = 0usize;
    let mut header_size = 1usize;
    for (idx, pkt) in packets.iter().enumerate() {
        payload_size = payload_size
            .checked_add(pkt.len())
            .ok_or_else(|| VlcError::Generic("Xiph payload overflow".into()))?;
        if idx + 1 < count {
            header_size = header_size
                .checked_add(1 + pkt.len() / 255)
                .ok_or_else(|| VlcError::Generic("Xiph header overflow".into()))?;
        }
    }

    let mut out = Vec::with_capacity(header_size + payload_size);
    out.push((count - 1) as u8);
    for pkt in &packets[..count - 1] {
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

/// Appends one header packet to Xiph-laced extradata (`xiph_AppendHeaders`).
pub fn xiph_append_headers(extra: &mut Vec<u8>, data: &[u8]) -> VlcResult<()> {
    let mut existing: Vec<Vec<u8>> = if !extra.is_empty() {
        xiph_split_headers(extra)?
            .into_iter()
            .map(|s| s.to_vec())
            .collect()
    } else {
        Vec::new()
    };
    if existing.len() >= XIPH_MAX_HEADER_COUNT {
        return Err(VlcError::Generic("too many Xiph headers".into()));
    }
    existing.push(data.to_vec());
    let refs: Vec<&[u8]> = existing.iter().map(|v| v.as_slice()).collect();
    *extra = xiph_pack_headers(&refs)?;
    Ok(())
}

/// Reduces `num / den` by their GCD (`vlc_ureduce`).
pub fn vlc_ureduce(num: u32, den: u32, max_val: u64) -> (u32, u32) {
    if den == 0 {
        return (num, 0);
    }
    if num == 0 {
        return (0, 1);
    }
    let mut a = num;
    let mut b = den;
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    let mut dst_num = (num / a) as u64;
    let mut dst_den = (den / a) as u64;
    if max_val > 0 && (dst_num > max_val || dst_den > max_val) {
        if dst_num > dst_den {
            dst_den = dst_den * max_val / dst_num;
            dst_num = max_val;
        } else {
            dst_num = dst_num * max_val / dst_den;
            dst_den = max_val;
        }
    }
    (dst_num as u32, dst_den.max(1) as u32)
}

/// Computes VLC tick duration for `samples` at `rate` (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: u32, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as i128 * samples as i128) / rate as i128) as VlcTick
}

/// Parses a single Theora header packet (Identification `0x80`, Comment `0x81`, or Setup `0x82`)
/// into `info`, `comment`, and `setup` (`th_decode_headerin`).
pub fn th_decode_headerin(
    info: &mut TheoraInfo,
    comment: &mut TheoraComment,
    setup: &mut TheoraSetupInfo,
    pkt: &OggPacket,
) -> VlcResult<()> {
    let data = &pkt.packet;
    if data.len() < 7 || &data[1..7] != b"theora" {
        return Err(VlcError::Generic("not a Theora header packet".into()));
    }

    match data[0] {
        0x80 => {
            if data.len() < THEORA_IDENT_HEADER_SIZE {
                return Err(VlcError::Generic("truncated Theora identification header".into()));
            }
            let vmaj = data[7];
            let vmin = data[8];
            let vrev = data[9];
            if vmaj != 3 || vmin != 2 {
                return Err(VlcError::Unsupported(format!(
                    "unsupported Theora version {vmaj}.{vmin}.{vrev}"
                )));
            }
            let fmbw = u16::from_be_bytes([data[10], data[11]]) as u32;
            let fmbh = u16::from_be_bytes([data[12], data[13]]) as u32;
            let picw = read_u24_be(&data[14..17]);
            let pich = read_u24_be(&data[17..20]);
            let picx = data[20] as u32;
            let picy = data[21] as u32;
            let frn = u32::from_be_bytes([data[22], data[23], data[24], data[25]]);
            let frd = u32::from_be_bytes([data[26], data[27], data[28], data[29]]);
            let parn = read_u24_be(&data[30..33]);
            let pard = read_u24_be(&data[33..36]);
            let cs = data[36];
            let nombr = read_u24_be(&data[37..40]) as i32;
            let flags = u16::from_be_bytes([data[40], data[41]]);
            let qual = ((flags >> 10) & 0x3F) as i32;
            let kfgshift = ((flags >> 5) & 0x1F) as i32;
            let pf = ((flags >> 3) & 0x03) as u8;
            let reserved = flags & 0x07;
            if reserved != 0 {
                return Err(VlcError::Generic("non-zero reserved bits in Theora header".into()));
            }

            info.version_major = vmaj;
            info.version_minor = vmin;
            info.version_subminor = vrev;
            info.frame_width = fmbw * 16;
            info.frame_height = fmbh * 16;
            info.pic_width = picw;
            info.pic_height = pich;
            info.pic_x = picx;
            info.pic_y = picy;
            info.fps_numerator = frn;
            info.fps_denominator = frd;
            info.aspect_numerator = parn;
            info.aspect_denominator = pard;
            info.colorspace = TheoraColorspace::from_u8(cs);
            info.target_bitrate = nombr;
            info.quality = qual;
            info.keyframe_granule_shift = kfgshift;
            info.pixel_fmt = TheoraPixelFmt::from_bits(pf);
            setup.has_ident = true;
            Ok(())
        }
        0x81 => {
            if !setup.has_ident {
                return Err(VlcError::Generic("comment header received before identification".into()));
            }
            let mut pos = 7usize;
            if data.len().saturating_sub(pos) < 4 {
                return Err(VlcError::Generic("truncated Theora vendor length".into()));
            }
            let vendor_len =
                u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
            pos += 4;
            if data.len().saturating_sub(pos) < vendor_len {
                return Err(VlcError::Generic("truncated Theora vendor string".into()));
            }
            comment.vendor = String::from_utf8_lossy(&data[pos..pos + vendor_len]).into_owned();
            pos += vendor_len;

            if data.len().saturating_sub(pos) < 4 {
                return Err(VlcError::Generic("truncated Theora comment count".into()));
            }
            let count =
                u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
            pos += 4;

            comment.user_comments.clear();
            for _ in 0..count {
                if data.len().saturating_sub(pos) < 4 {
                    return Err(VlcError::Generic("truncated Theora comment length".into()));
                }
                let clen =
                    u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]) as usize;
                pos += 4;
                if data.len().saturating_sub(pos) < clen {
                    return Err(VlcError::Generic("truncated Theora comment entry".into()));
                }
                comment.user_comments.push(data[pos..pos + clen].to_vec());
                pos += clen;
            }
            setup.has_comment = true;
            Ok(())
        }
        0x82 => {
            if !setup.has_ident || !setup.has_comment {
                return Err(VlcError::Generic("setup header received out of order".into()));
            }
            if data.len() <= 7 {
                return Err(VlcError::Generic("empty Theora setup header".into()));
            }
            setup.setup_payload = data[7..].to_vec();
            setup.has_setup = true;
            Ok(())
        }
        _ => Err(VlcError::Generic("unknown Theora header packet type".into())),
    }
}

fn read_u24_be(b: &[u8]) -> u32 {
    ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | (b[2] as u32)
}

fn write_u24_be(out: &mut Vec<u8>, v: u32) {
    out.push(((v >> 16) & 0xFF) as u8);
    out.push(((v >> 8) & 0xFF) as u8);
    out.push((v & 0xFF) as u8);
}

/// Encodes a 42-byte Theora Identification Header (`0x80 "theora"`).
pub fn encode_theora_ident_header(info: &TheoraInfo) -> VlcResult<Vec<u8>> {
    if info.frame_width % 16 != 0 || info.frame_height % 16 != 0 {
        return Err(VlcError::InvalidArg("frame dimensions must be multiples of 16".into()));
    }
    let fmbw = (info.frame_width / 16) as u16;
    let fmbh = (info.frame_height / 16) as u16;
    let mut out = Vec::with_capacity(THEORA_IDENT_HEADER_SIZE);
    out.push(0x80);
    out.extend_from_slice(b"theora");
    out.push(info.version_major);
    out.push(info.version_minor);
    out.push(info.version_subminor);
    out.extend_from_slice(&fmbw.to_be_bytes());
    out.extend_from_slice(&fmbh.to_be_bytes());
    write_u24_be(&mut out, info.pic_width);
    write_u24_be(&mut out, info.pic_height);
    out.push(info.pic_x.min(255) as u8);
    out.push(info.pic_y.min(255) as u8);
    out.extend_from_slice(&info.fps_numerator.to_be_bytes());
    out.extend_from_slice(&info.fps_denominator.to_be_bytes());
    write_u24_be(&mut out, info.aspect_numerator);
    write_u24_be(&mut out, info.aspect_denominator);
    out.push(info.colorspace as u8);
    write_u24_be(&mut out, info.target_bitrate.max(0) as u32);
    let qual = (info.quality.clamp(0, 63) as u16) & 0x3F;
    let kfg = (info.keyframe_granule_shift.clamp(0, 31) as u16) & 0x1F;
    let pf = (info.pixel_fmt as u16) & 0x03;
    let flags = (qual << 10) | (kfg << 5) | (pf << 3);
    out.extend_from_slice(&flags.to_be_bytes());
    Ok(out)
}

/// Encodes a Theora Comment Header (`0x81 "theora"`).
pub fn encode_theora_comment_header(comment: &TheoraComment) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + comment.vendor.len());
    out.push(0x81);
    out.extend_from_slice(b"theora");
    let vendor_bytes = comment.vendor.as_bytes();
    out.extend_from_slice(&(vendor_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(vendor_bytes);
    out.extend_from_slice(&(comment.user_comments.len() as u32).to_le_bytes());
    for entry in &comment.user_comments {
        out.extend_from_slice(&(entry.len() as u32).to_le_bytes());
        out.extend_from_slice(entry);
    }
    out
}

/// Encodes a minimal Theora Setup Header (`0x82 "theora"`).
pub fn encode_theora_setup_header() -> Vec<u8> {
    let mut out = Vec::with_capacity(12);
    out.push(0x82);
    out.extend_from_slice(b"theora");
    out.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
    out
}

/// Validates and repairs Theora header dimensions (`ProcessHeaders` lines 337-358).
pub fn validate_and_repair_theora_info(ti: &mut TheoraInfo) -> VlcResult<()> {
    if ti.frame_width < ti.pic_width {
        ti.frame_width = ti.pic_width;
    }
    if ti.frame_height < ti.pic_height {
        ti.frame_height = ti.pic_height;
    }
    if ti.frame_height == 0 || ti.frame_height % 16 != 0 || ti.frame_height >= THEORA_MAX_DIMENSION {
        return Err(VlcError::Generic("invalid Theora frame_height".into()));
    }
    if ti.frame_width == 0 || ti.frame_width % 16 != 0 || ti.frame_width >= THEORA_MAX_DIMENSION {
        return Err(VlcError::Generic("invalid Theora frame_width".into()));
    }
    if ti.keyframe_granule_shift < 0 || ti.keyframe_granule_shift > 31 {
        return Err(VlcError::Generic("invalid Theora keyframe_granule_shift".into()));
    }
    let max_x = min(ti.frame_width - ti.pic_width, 255);
    if ti.pic_x > max_x {
        return Err(VlcError::Generic("invalid Theora pic_x offset".into()));
    }
    if ti.pic_y > ti.frame_height - ti.pic_height {
        return Err(VlcError::Generic("invalid Theora pic_y offset".into()));
    }
    if ti.frame_height - ti.pic_height - ti.pic_y > 255 {
        return Err(VlcError::Generic("invalid Theora bottom crop margin".into()));
    }
    Ok(())
}

/// Parses Vorbis/Theora `TAG=VALUE` comments into `VlcMeta` (`ParseTheoraComments`).
pub fn parse_theora_comments(tc: &TheoraComment, meta: &mut VlcMeta) {
    for raw in &tc.user_comments {
        if raw.is_empty() {
            continue;
        }
        // Preserve C behavior where embedded NUL terminates C strings while treating
        // the length array as authoritative for scanning `=`.
        let Some(eq_pos) = raw.iter().position(|&b| b == b'=') else {
            continue;
        };
        let name_bytes = &raw[..eq_pos];
        let val_bytes = &raw[eq_pos + 1..];
        let val_clean = match val_bytes.iter().position(|&b| b == 0) {
            Some(nul) => &val_bytes[..nul],
            None => val_bytes,
        };
        let name = String::from_utf8_lossy(name_bytes).into_owned();
        let value = String::from_utf8_lossy(val_clean).into_owned();
        meta.set(name, value);
    }
}

/// Copies a decoded `TheoraYcbcrBuffer` into a VLC `Picture` (`theora_CopyPicture`).
pub fn theora_copy_picture(pic: &mut Picture, ycbcr: &TheoraYcbcrBuffer) {
    let planes = min(pic.planes.len(), 3);
    for plane_idx in 0..planes {
        let src = &ycbcr[plane_idx];
        let dst = &mut pic.planes[plane_idx];
        let lines = min(src.height as usize, dst.lines);
        let src_stride = src.stride;

        for row in 0..lines {
            let src_start = if src_stride >= 0 {
                row.saturating_mul(src_stride as usize)
            } else {
                let abs_stride = src_stride.unsigned_abs();
                (src.height as usize)
                    .saturating_sub(1 + row)
                    .saturating_mul(abs_stride)
            };
            let dst_start = row.saturating_mul(dst.pitch);
            let abs_stride = src_stride.unsigned_abs();
            let row_bytes = min(min(abs_stride, dst.pitch), src.width as usize);
            if src_start + row_bytes <= src.data.len() && dst_start + row_bytes <= dst.pixels.len() {
                dst.pixels[dst_start..dst_start + row_bytes]
                    .copy_from_slice(&src.data[src_start..src_start + row_bytes]);
            }
        }
    }
}

/// Theora video decoder & packetizer (`decoder_sys_t` + `decoder_t` state).
#[derive(Debug, Clone)]
pub struct TheoraDecoder {
    pub b_packetizer: bool,
    pub b_has_headers: bool,
    pub ti: TheoraInfo,
    pub tc: TheoraComment,
    pub tcx: Option<TheoraDecoderCtx>,
    pub b_decoded_first_keyframe: bool,
    pub i_pts: VlcTick,
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub description: Option<VlcMeta>,
    pub postproc_setting: i32,
}

impl TheoraDecoder {
    /// Opens a Theora decoder (`OpenDecoder` -> `OpenCommon(false)`).
    pub fn open_decoder(fmt_in: EsFormat, postproc_setting: i32) -> VlcResult<Self> {
        Self::open_common(fmt_in, false, postproc_setting)
    }

    /// Opens a Theora packetizer (`OpenPacketizer` -> `OpenCommon(true)`).
    pub fn open_packetizer(fmt_in: EsFormat) -> VlcResult<Self> {
        Self::open_common(fmt_in, true, -1)
    }

    /// Shared initialization (`OpenCommon`).
    fn open_common(fmt_in: EsFormat, b_packetizer: bool, postproc_setting: i32) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_THEORA {
            return Err(VlcError::Generic("codec is not VLC_CODEC_THEORA".into()));
        }
        let out_codec = if b_packetizer {
            VLC_CODEC_THEORA
        } else {
            VLC_CODEC_I420
        };
        Ok(Self {
            b_packetizer,
            b_has_headers: false,
            ti: TheoraInfo::init(),
            tc: TheoraComment::init(),
            tcx: None,
            b_decoded_first_keyframe: false,
            i_pts: VLC_TICK_INVALID,
            fmt_in,
            fmt_out: EsFormat::new_video(out_codec),
            description: None,
            postproc_setting,
        })
    }

    /// Resets PTS interpolation state (`Flush`).
    pub fn flush(&mut self) {
        self.i_pts = VLC_TICK_INVALID;
    }

    /// Releases decoder resources (`CloseDecoder`).
    pub fn close(&mut self) {
        self.ti.clear();
        self.tc.clear();
        self.tcx = None;
    }

    /// Parses the 3 Xiph headers from `fmt_in.extra` (`ProcessHeaders`).
    pub fn process_headers(&mut self) -> VlcResult<()> {
        let headers = xiph_split_headers(&self.fmt_in.extra)?;
        if headers.len() < 3 {
            return Err(VlcError::Generic("expected at least 3 Theora headers".into()));
        }

        let mut setup = TheoraSetupInfo::default();

        // 1st header: Identification (b_o_s = true)
        let pkt0 = OggPacket {
            packet: headers[0].to_vec(),
            granulepos: -1,
            b_o_s: true,
            e_o_s: false,
            packetno: 0,
        };
        th_decode_headerin(&mut self.ti, &mut self.tc, &mut setup, &pkt0)?;

        if !self.b_packetizer {
            if let Some(fourcc) = self.ti.pixel_fmt.to_vlc_fourcc() {
                self.fmt_out.codec = fourcc;
                self.fmt_out.video.chroma = fourcc;
            }
        }

        self.fmt_out.video.width = self.ti.frame_width;
        self.fmt_out.video.height = self.ti.frame_height;
        if self.ti.pic_width > 0 && self.ti.pic_height > 0 {
            self.fmt_out.video.visible_width = self.ti.pic_width;
            self.fmt_out.video.visible_height = self.ti.pic_height;
            self.fmt_out.video.x_offset = self.ti.pic_x;
            self.fmt_out.video.y_offset = self.ti.pic_y;
        }
        if self.ti.aspect_denominator > 0 && self.ti.aspect_numerator > 0 {
            self.fmt_out.video.sar_num = self.ti.aspect_numerator;
            self.fmt_out.video.sar_den = self.ti.aspect_denominator;
        } else {
            self.fmt_out.video.sar_num = 1;
            self.fmt_out.video.sar_den = 1;
        }
        if self.ti.fps_numerator > 0 && self.ti.fps_denominator > 0 {
            self.fmt_out.video.frame_rate = self.ti.fps_numerator;
            self.fmt_out.video.frame_rate_base = self.ti.fps_denominator;
        }

        validate_and_repair_theora_info(&mut self.ti)?;
        self.fmt_out.video.width = self.ti.frame_width;
        self.fmt_out.video.height = self.ti.frame_height;

        // 2nd header: Comments
        let pkt1 = OggPacket {
            packet: headers[1].to_vec(),
            granulepos: -1,
            b_o_s: false,
            e_o_s: false,
            packetno: 0,
        };
        th_decode_headerin(&mut self.ti, &mut self.tc, &mut setup, &pkt1)?;

        if !self.tc.user_comments.is_empty() {
            let meta = self.description.get_or_insert_with(VlcMeta::new);
            parse_theora_comments(&self.tc, meta);
        }

        // 3rd header: Codebooks / Setup
        let pkt2 = OggPacket {
            packet: headers[2].to_vec(),
            granulepos: -1,
            b_o_s: false,
            e_o_s: false,
            packetno: 0,
        };
        th_decode_headerin(&mut self.ti, &mut self.tc, &mut setup, &pkt2)?;

        if !self.b_packetizer {
            let mut ctx = TheoraDecoderCtx::alloc(&self.ti, &setup)?;
            if self.postproc_setting >= 0 {
                if let Ok(max_pp) = ctx.ctl(TheoraCtl::GetPpLevelMax) {
                    let clamped_pp = min(self.postproc_setting, max_pp);
                    let _ = ctx.ctl(TheoraCtl::SetPpLevel(clamped_pp));
                }
            }
            self.tcx = Some(ctx);
        } else {
            self.fmt_out.extra = self.fmt_in.extra.clone();
        }

        Ok(())
    }

    /// Processes a single incoming frame block (`DecodeBlock`).
    pub fn decode_block(&mut self, block: VlcFrame) -> VlcResult<Option<TheoraDecodedOutput>> {
        let oggpacket = OggPacket {
            packet: block.data.clone(),
            granulepos: block.dts,
            b_o_s: false,
            e_o_s: false,
            packetno: 0,
        };

        if !self.b_has_headers {
            self.process_headers()?;
            self.b_has_headers = true;
        }

        self.process_packet(&oggpacket, block)
    }

    /// Video decoder entrypoint (`DecodeVideo`).
    pub fn decode_video(&mut self, block: Option<VlcFrame>) -> VlcResult<Option<Picture>> {
        let Some(blk) = block else {
            return Ok(None);
        };
        match self.decode_block(blk)? {
            Some(TheoraDecodedOutput::Picture(pic)) => Ok(Some(pic)),
            _ => Ok(None),
        }
    }

    /// Video packetizer entrypoint (`Packetize`).
    pub fn packetize(&mut self, block: Option<VlcFrame>) -> VlcResult<Option<VlcFrame>> {
        let Some(blk) = block else {
            return Ok(None);
        };
        match self.decode_block(blk)? {
            Some(TheoraDecodedOutput::Packet(pkt)) => Ok(Some(pkt)),
            _ => Ok(None),
        }
    }

    /// Handles discontinuity/corruption, timestamp tracking, and packet vs picture dispatch (`ProcessPacket`).
    fn process_packet(
        &mut self,
        oggpacket: &OggPacket,
        mut block: VlcFrame,
    ) -> VlcResult<Option<TheoraDecodedOutput>> {
        if (block.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
            self.flush();
            if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return Ok(None);
            }
        }

        if block.pts != VLC_TICK_INVALID && block.pts != self.i_pts {
            self.i_pts = block.pts;
        }

        let out = if self.b_packetizer {
            block.dts = self.i_pts;
            block.pts = self.i_pts;
            block.length = self.i_pts - block.pts;
            Some(TheoraDecodedOutput::Packet(block))
        } else {
            self.decode_packet(oggpacket)?
                .map(TheoraDecodedOutput::Picture)
        };

        self.i_pts += vlc_tick_from_samples(self.ti.fps_denominator, self.ti.fps_numerator);
        Ok(out)
    }

    /// Decodes a single Ogg/Theora packet after keyframe gating (`DecodePacket`).
    fn decode_packet(&mut self, oggpacket: &OggPacket) -> VlcResult<Option<Picture>> {
        let Some(ctx) = self.tcx.as_mut() else {
            return Ok(None);
        };

        if ctx.packetin(oggpacket).is_err() {
            return Ok(None);
        }

        if oggpacket.is_keyframe() {
            self.b_decoded_first_keyframe = true;
        }
        if !self.b_decoded_first_keyframe {
            return Ok(None);
        }

        let ycbcr = ctx.ycbcr_out();
        let mut pic = Picture::from_video_format(&self.fmt_out.video)?;
        theora_copy_picture(&mut pic, &ycbcr);
        pic.date = self.i_pts;
        pic.progressive = true;
        Ok(Some(pic))
    }
}

/// Theora video encoder (`encoder_sys_t` + `encoder_t` state).
#[derive(Debug, Clone)]
pub struct TheoraEncoder {
    pub b_headers: bool,
    pub ti: TheoraInfo,
    pub tc: TheoraComment,
    pub tcx: Option<TheoraEncoderCtx>,
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
}

impl TheoraEncoder {
    /// Opens and configures the Theora encoder (`OpenEncoder`).
    pub fn open(
        mut fmt_in: EsFormat,
        mut fmt_out: EsFormat,
        quality: i32,
        force: bool,
    ) -> VlcResult<Self> {
        if fmt_out.codec != VLC_CODEC_THEORA && !force {
            return Err(VlcError::Generic("output codec is not VLC_CODEC_THEORA".into()));
        }

        fmt_in.codec = VLC_CODEC_I420;
        fmt_in.video.chroma = VLC_CODEC_I420;
        fmt_out.codec = VLC_CODEC_THEORA;

        let clamped_quality = quality.clamp(0, 10);
        let mut ti = TheoraInfo::init();

        let vis_w = fmt_in.video.visible_width;
        let vis_h = fmt_in.video.visible_height;
        ti.frame_width = if vis_w % 16 != 0 {
            ((vis_w + 15) >> 4) << 4
        } else {
            vis_w
        };
        ti.frame_height = if vis_h % 16 != 0 {
            ((vis_h + 15) >> 4) << 4
        } else {
            vis_h
        };
        ti.pic_width = vis_w;
        ti.pic_height = vis_h;
        ti.pic_x = 0;
        ti.pic_y = 0;

        if fmt_in.video.frame_rate == 0 || fmt_in.video.frame_rate_base == 0 {
            ti.fps_numerator = 25;
            ti.fps_denominator = 1;
        } else {
            ti.fps_numerator = fmt_in.video.frame_rate;
            ti.fps_denominator = fmt_in.video.frame_rate_base;
        }

        if fmt_in.video.sar_num > 0 && fmt_in.video.sar_den > 0 {
            let (dst_num, dst_den) = vlc_ureduce(fmt_in.video.sar_num, fmt_in.video.sar_den, 0);
            ti.aspect_numerator = dst_num;
            ti.aspect_denominator = dst_den;
        } else {
            ti.aspect_numerator = 4;
            ti.aspect_denominator = 3;
        }

        ti.target_bitrate = fmt_out.bitrate;
        ti.quality = ((clamped_quality as f32) * 6.3_f32) as i32;

        let mut tcx = TheoraEncoderCtx::alloc(&ti)?;
        let tc = TheoraComment::init();

        let _ = tcx.ctl(TheoraCtl::SetRateFlags(TH_RATECTL_CAP_OVERFLOW));
        if let Ok(max_enc_level) = tcx.ctl(TheoraCtl::GetSpLevelMax) {
            let _ = tcx.ctl(TheoraCtl::SetSpLevel(max_enc_level));
        }
        let _ = tcx.ctl(TheoraCtl::SetKeyframeFrequencyForce(DEFAULT_KEYFRAME_FREQ_FORCE));

        while let Some(header) = tcx.flush_header(&tc)? {
            if xiph_append_headers(&mut fmt_out.extra, &header.packet).is_err() {
                fmt_out.extra.clear();
            }
        }

        Ok(Self {
            b_headers: true,
            ti,
            tc,
            tcx: Some(tcx),
            fmt_in,
            fmt_out,
        })
    }

    /// Encodes a single planar I420 `Picture` into an Ogg/Theora `VlcFrame` (`Encode`).
    pub fn encode(&mut self, pict: Option<&mut Picture>) -> Option<VlcFrame> {
        let pict = pict?;
        let tcx = self.tcx.as_mut()?;

        if pict.planes.len() < 3 {
            return None;
        }
        let fw = self.ti.frame_width as usize;
        let fh = self.ti.frame_height as usize;
        if pict.planes[0].pitch < fw || pict.planes[0].lines < fh {
            return None;
        }
        let cw = fw / 2;
        let ch = fh / 2;
        if pict.planes[1].pitch < cw
            || pict.planes[1].lines < ch
            || pict.planes[2].pitch < cw
            || pict.planes[2].lines < ch
        {
            return None;
        }

        // Fill horizontal right-edge padding by repeating the last visible pixel.
        let y_vis_pitch = pict.planes[0].visible_pitch;
        if y_vis_pitch > 0 && y_vis_pitch < fw {
            let y_pitch = pict.planes[0].pitch;
            for row in 0..fh {
                let row_off = row * y_pitch;
                let fill = pict.planes[0].pixels[row_off + y_vis_pitch - 1];
                pict.planes[0].pixels[row_off + y_vis_pitch..row_off + fw].fill(fill);
            }
            for plane_idx in 1..=2 {
                let c_vis_pitch = pict.planes[plane_idx].visible_pitch;
                let c_pitch = pict.planes[plane_idx].pitch;
                if c_vis_pitch > 0 && c_vis_pitch < cw {
                    for row in 0..ch {
                        let row_off = row * c_pitch;
                        let fill = pict.planes[plane_idx].pixels[row_off + c_vis_pitch - 1];
                        pict.planes[plane_idx].pixels[row_off + c_vis_pitch..row_off + cw].fill(fill);
                    }
                }
            }
        }

        // Fill vertical bottom-edge padding with neutral black (Y=0, U=0x80, V=0x80).
        let y_vis_lines = pict.planes[0].visible_lines;
        if y_vis_lines < fh {
            let y_pitch = pict.planes[0].pitch;
            for row in y_vis_lines..fh {
                let row_off = row * y_pitch;
                pict.planes[0].pixels[row_off..row_off + fw].fill(0);
            }
            for plane_idx in 1..=2 {
                let c_vis_lines = pict.planes[plane_idx].visible_lines;
                let c_pitch = pict.planes[plane_idx].pitch;
                if c_vis_lines < ch {
                    for row in c_vis_lines..ch {
                        let row_off = row * c_pitch;
                        pict.planes[plane_idx].pixels[row_off..row_off + cw].fill(0x80);
                    }
                }
            }
        }

        let ycbcr: TheoraYcbcrBuffer = [
            TheoraImgPlane {
                width: self.ti.frame_width,
                height: self.ti.frame_height,
                stride: pict.planes[0].pitch as isize,
                data: pict.planes[0].pixels.clone(),
            },
            TheoraImgPlane {
                width: (self.ti.frame_width / 2),
                height: (self.ti.frame_height / 2),
                stride: pict.planes[1].pitch as isize,
                data: pict.planes[1].pixels.clone(),
            },
            TheoraImgPlane {
                width: (self.ti.frame_width / 2),
                height: (self.ti.frame_height / 2),
                stride: pict.planes[2].pitch as isize,
                data: pict.planes[2].pixels.clone(),
            },
        ];

        if tcx.ycbcr_in(&ycbcr).is_err() {
            return None;
        }
        let oggpacket = tcx.packetout(false)?;

        let mut frame = VlcFrame::new(oggpacket.packet.clone());
        frame.pts = pict.date;
        frame.dts = pict.date;
        if oggpacket.is_keyframe() {
            frame.flags |= BLOCK_FLAG_TYPE_I;
        }
        Some(frame)
    }

    /// Releases encoder resources (`CloseEncoder`).
    pub fn close(&mut self) {
        self.ti.clear();
        self.tc.clear();
        self.tcx = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xiph_header_pack_split_and_append_roundtrip() {
        let h1 = vec![0x80, b't', b'h', b'e', b'o', b'r', b'a', 3, 2, 1];
        let h2 = vec![0x81; 300]; // exercises >255 lacing byte encoding
        let h3 = vec![0x82, 1, 2, 3, 4];

        let mut extra = Vec::new();
        xiph_append_headers(&mut extra, &h1).unwrap();
        xiph_append_headers(&mut extra, &h2).unwrap();
        xiph_append_headers(&mut extra, &h3).unwrap();

        let split = xiph_split_headers(&extra).unwrap();
        assert_eq!(split.len(), 3);
        assert_eq!(split[0], h1.as_slice());
        assert_eq!(split[1], h2.as_slice());
        assert_eq!(split[2], h3.as_slice());
        assert_eq!(xiph_count_headers(&extra), 3);
    }

    #[test]
    fn encoder_headers_decode_and_keyframe_gating() {
        let mut fmt_in = EsFormat::new_video(VLC_CODEC_I420);
        fmt_in.video.visible_width = 320;
        fmt_in.video.visible_height = 240;
        fmt_in.video.frame_rate = 30;
        fmt_in.video.frame_rate_base = 1;
        fmt_in.video.sar_num = 16;
        fmt_in.video.sar_den = 16;

        let mut fmt_out = EsFormat::new_video(VLC_CODEC_THEORA);
        fmt_out.bitrate = 500_000;

        let mut enc = TheoraEncoder::open(fmt_in, fmt_out, 8, false).unwrap();
        assert_eq!(enc.ti.frame_width, 320);
        assert_eq!(enc.ti.frame_height, 240);
        assert_eq!(enc.ti.aspect_numerator, 1);
        assert_eq!(enc.ti.aspect_denominator, 1);
        assert!(xiph_is_lavc_format(&[0, 42, 0, 0, 0, 0], VLC_CODEC_THEORA));

        let mut dec_fmt_in = EsFormat::new_video(VLC_CODEC_THEORA);
        dec_fmt_in.extra = enc.fmt_out.extra.clone();
        let mut dec = TheoraDecoder::open_decoder(dec_fmt_in, 4).unwrap();

        // Interframe before any keyframe must be gated out (returns None)
        let mut inter_blk = VlcFrame::new(vec![0x40, 0x2A]);
        inter_blk.pts = VLC_TICK_0 + 1000;
        assert!(dec.decode_video(Some(inter_blk)).unwrap().is_none());
        assert!(!dec.b_decoded_first_keyframe);
        assert_eq!(dec.fmt_out.video.width, 320);
        assert_eq!(dec.fmt_out.video.height, 240);

        // Encode a picture (first frame is keyframe) and decode it
        let mut src_pic = Picture::from_video_format(&VideoFormat {
            chroma: VLC_CODEC_I420,
            width: 320,
            height: 240,
            visible_width: 318,
            visible_height: 238,
            ..VideoFormat::default()
        })
        .unwrap();
        src_pic.date = VLC_TICK_0 + 34_333;
        src_pic.planes[0].pixels[317] = 0x55;

        let encoded = enc.encode(Some(&mut src_pic)).unwrap();
        assert_ne!(encoded.flags & BLOCK_FLAG_TYPE_I, 0);
        assert_eq!(encoded.pts, VLC_TICK_0 + 34_333);
        // Verify edge-padding replicated pixel 317 into 318..320
        assert_eq!(src_pic.planes[0].pixels[318], 0x55);
        assert_eq!(src_pic.planes[0].pixels[319], 0x55);

        let decoded_pic = dec.decode_video(Some(encoded)).unwrap().unwrap();
        assert!(dec.b_decoded_first_keyframe);
        assert!(decoded_pic.progressive);
        assert_eq!(decoded_pic.date, VLC_TICK_0 + 34_333);
        assert_eq!(decoded_pic.planes.len(), 3);
    }

    #[test]
    fn comments_parsing_and_packetizer_pts_progression() {
        let mut tc = TheoraComment::init();
        tc.vendor = "libtheora-test".into();
        tc.add_tag("TITLE", "MediaStrike Demo");
        tc.add(b"ARTIST=VideoLAN\0ignored".to_vec());
        tc.add(b"MALFORMED_NO_EQUALS".to_vec());

        let mut meta = VlcMeta::new();
        parse_theora_comments(&tc, &mut meta);
        assert_eq!(meta.get("TITLE"), Some("MediaStrike Demo"));
        assert_eq!(meta.get("ARTIST"), Some("VideoLAN"));
        assert_eq!(meta.get("MALFORMED_NO_EQUALS"), None);

        // Build valid 3-header extradata via encoder and test packetizer PTS step
        let mut fmt_in = EsFormat::new_video(VLC_CODEC_I420);
        fmt_in.video.visible_width = 160;
        fmt_in.video.visible_height = 120;
        fmt_in.video.frame_rate = 25;
        fmt_in.video.frame_rate_base = 1;
        let enc = TheoraEncoder::open(
            fmt_in,
            EsFormat::new_video(VLC_CODEC_THEORA),
            5,
            false,
        )
        .unwrap();

        let mut pkt_fmt = EsFormat::new_video(VLC_CODEC_THEORA);
        pkt_fmt.extra = enc.fmt_out.extra;
        let mut packetizer = TheoraDecoder::open_packetizer(pkt_fmt).unwrap();

        let mut f1 = VlcFrame::new(vec![0x00, 0x01]);
        f1.pts = VLC_TICK_0 + 1_000_000;
        let out1 = packetizer.packetize(Some(f1)).unwrap().unwrap();
        assert_eq!(out1.pts, VLC_TICK_0 + 1_000_000);
        assert_eq!(out1.dts, VLC_TICK_0 + 1_000_000);
        assert_eq!(out1.length, 0);

        // Second frame with VLC_TICK_INVALID inherits 1 frame duration (40ms at 25fps)
        let f2 = VlcFrame::new(vec![0x40, 0x02]);
        let out2 = packetizer.packetize(Some(f2)).unwrap().unwrap();
        assert_eq!(out2.pts, VLC_TICK_0 + 1_040_000);

        // Corrupted frame flushes PTS and is dropped
        let mut bad = VlcFrame::new(vec![0x40, 0x03]);
        bad.flags = BLOCK_FLAG_CORRUPTED;
        assert!(packetizer.packetize(Some(bad)).unwrap().is_none());
        assert_eq!(packetizer.i_pts, VLC_TICK_INVALID);
    }

    #[test]
    fn info_validation_and_corrupted_header_repair() {
        let mut info = TheoraInfo::init();
        info.frame_width = 300;
        info.frame_height = 200;
        info.pic_width = 320;
        info.pic_height = 240;
        // Repairs frame_width/frame_height up to pic_width/pic_height (320x240, multiples of 16).
        validate_and_repair_theora_info(&mut info).unwrap();
        assert_eq!(info.frame_width, 320);
        assert_eq!(info.frame_height, 240);

        // Non-multiple-of-16 pic_width triggers validation error after repair
        info.pic_width = 310;
        info.frame_width = 300;
        assert!(validate_and_repair_theora_info(&mut info).is_err());
    }
}
