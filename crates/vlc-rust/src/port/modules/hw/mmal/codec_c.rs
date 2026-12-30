//! Pure-Rust port of `videolan/vlc` `modules/hw/mmal/codec.c` (MMAL-based video decoder).
//!
//! Upstream provenance:
//! - Source file: `modules/hw/mmal/codec.c`
//! - Copyright © 2014 jusst technologies GmbH
//! - Authors: Dennis Hamester, Julian Scheel, John Cox
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;
use std::fmt;
use std::sync::Mutex;

use crate::prelude::*;

/// Extra picture buffers requested on MMAL opaque output.
/// Upstream comment: "This seems to be a bit high, but reducing it causes instabilities".
pub const NUM_EXTRA_BUFFERS: u32 = 5;

/// Number of buffer headers configured on the MMAL decoder output port (`mmal_picture.h`).
pub const NUM_DECODER_BUFFER_HEADERS: u32 = 30;

/// Extra picture buffers requested from vout once the decoder starts outputting frames.
pub const DEFAULT_EXTRA_PICTURE_BUFFERS: i32 = 10;

/// Default MMAL video decoder component name.
pub const MMAL_COMPONENT_DEFAULT_VIDEO_DECODER: &str = "vc.ril.video_decode";

/// MMAL sentinel timestamp for unknown PTS/DTS (`INT64_C(1) << 63`).
pub const MMAL_TIME_UNKNOWN: i64 = i64::MIN;

/// Maximum number of encodings cached in `SupportedMmalEnc`.
pub const MAX_SUPPORTED_ENCODINGS: usize = 64;

/// VLC frame/block discontinuity flag (`VLC_FRAME_FLAG_DISCONTINUITY` / `BLOCK_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;

/// VLC frame/block corrupted flag (`VLC_FRAME_FLAG_CORRUPTED` / `BLOCK_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// MMAL buffer header flags.
pub const MMAL_BUFFER_HEADER_FLAG_CONFIG: u32 = 1 << 5;
pub const MMAL_BUFFER_HEADER_FLAG_CORRUPTED: u32 = 1 << 7;
pub const MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED: u32 = 1 << 16;
pub const MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST: u32 = 1 << 17;

/// MMAL event command identifiers.
pub const MMAL_EVENT_ERROR: u32 = mmal_fourcc(*b"ERRO");
pub const MMAL_EVENT_FORMAT_CHANGED: u32 = mmal_fourcc(*b"EFCH");

/// Four-character MMAL encoding identifier (`MMAL_FOURCC_T`).
pub type MmalFourcc = u32;

/// Constructs an `MmalFourcc` from a 4-byte ASCII tag (little-endian, matching `MMAL_FOURCC`).
pub const fn mmal_fourcc(bytes: [u8; 4]) -> MmalFourcc {
    u32::from_le_bytes(bytes)
}

/// Converts a `VlcFourcc` into its underlying 32-bit value.
pub const fn vlc_fourcc_raw(fcc: VlcFourcc) -> u32 {
    fcc.0
}

// Upstream VLC codec FourCCs (`include/vlc_fourcc.h`).
pub const VLC_CODEC_MJPG: VlcFourcc = VlcFourcc::from_bytes(*b"MJPG");
pub const VLC_CODEC_MP1V: VlcFourcc = VlcFourcc::from_bytes(*b"mp1v");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
pub const VLC_CODEC_H263: VlcFourcc = VlcFourcc::from_bytes(*b"h263");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_VP6: VlcFourcc = VlcFourcc::from_bytes(*b"VP62");
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
pub const VLC_CODEC_WMV1: VlcFourcc = VlcFourcc::from_bytes(*b"WMV1");
pub const VLC_CODEC_WMV2: VlcFourcc = VlcFourcc::from_bytes(*b"WMV2");
pub const VLC_CODEC_WMV3: VlcFourcc = VlcFourcc::from_bytes(*b"WMV3");
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
pub const VLC_CODEC_THEORA: VlcFourcc = VlcFourcc::from_bytes(*b"theo");
pub const VLC_CODEC_MMAL_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"MMAL");

// Upstream MMAL encoding FourCCs (`interface/mmal/mmal_encodings.h`).
pub const MMAL_ENCODING_MJPEG: MmalFourcc = mmal_fourcc(*b"JPEG");
pub const MMAL_ENCODING_MP1V: MmalFourcc = mmal_fourcc(*b"MP1V");
pub const MMAL_ENCODING_MP2V: MmalFourcc = mmal_fourcc(*b"MP2V");
pub const MMAL_ENCODING_H263: MmalFourcc = mmal_fourcc(*b"H263");
pub const MMAL_ENCODING_MP4V: MmalFourcc = mmal_fourcc(*b"MP4V");
pub const MMAL_ENCODING_H264: MmalFourcc = mmal_fourcc(*b"H264");
pub const MMAL_ENCODING_VP6: MmalFourcc = mmal_fourcc(*b"VP6 ");
pub const MMAL_ENCODING_VP8: MmalFourcc = mmal_fourcc(*b"VP8 ");
pub const MMAL_ENCODING_WMV1: MmalFourcc = mmal_fourcc(*b"WMV1");
pub const MMAL_ENCODING_WMV2: MmalFourcc = mmal_fourcc(*b"WMV2");
pub const MMAL_ENCODING_WMV3: MmalFourcc = mmal_fourcc(*b"WMV3");
pub const MMAL_ENCODING_WVC1: MmalFourcc = mmal_fourcc(*b"WVC1");
pub const MMAL_ENCODING_THEORA: MmalFourcc = mmal_fourcc(*b"THEO");
pub const MMAL_ENCODING_OPAQUE: MmalFourcc = mmal_fourcc(*b"OPQV");

/// VLC module descriptor metadata matching `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MmalModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
    pub obsolete_bool: &'static str,
}

pub const MMAL_DECODER_MODULE: MmalModuleDescriptor = MmalModuleDescriptor {
    shortname: "MMAL decoder",
    description: "MMAL-based decoder plugin for Raspberry Pi",
    capability: "video decoder",
    score: 90,
    shortcut: "mmal_decoder",
    obsolete_bool: "mmal-opaque",
};

/// MMAL status codes (`MMAL_STATUS_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MmalStatus {
    #[default]
    Success,
    Enomem,
    Enospc,
    Einval,
    Efault,
    Enoent,
    Enxio,
    Eio,
    Espipe,
    Ecorrupt,
    Enotready,
    Econfig,
    Econnrefused,
    Econnreset,
    Enotconn,
    Eagain,
    Unknown(u32),
}

impl MmalStatus {
    /// Returns the numeric MMAL status code.
    pub const fn as_code(self) -> u32 {
        match self {
            Self::Success => 0,
            Self::Enomem => 1,
            Self::Enospc => 2,
            Self::Einval => 3,
            Self::Efault => 4,
            Self::Enoent => 5,
            Self::Enxio => 6,
            Self::Eio => 7,
            Self::Espipe => 8,
            Self::Ecorrupt => 9,
            Self::Enotready => 10,
            Self::Econfig => 11,
            Self::Econnrefused => 12,
            Self::Econnreset => 13,
            Self::Enotconn => 14,
            Self::Eagain => 15,
            Self::Unknown(code) => code,
        }
    }

    /// Mirrors `mmal_status_to_string`.
    pub const fn to_str(self) -> &'static str {
        match self {
            Self::Success => "SUCCESS",
            Self::Enomem => "ENOMEM",
            Self::Enospc => "ENOSPC",
            Self::Einval => "EINVAL",
            Self::Efault => "EFAULT",
            Self::Enoent => "ENOENT",
            Self::Enxio => "ENXIO",
            Self::Eio => "EIO",
            Self::Espipe => "ESPIPE",
            Self::Ecorrupt => "ECORRUPT",
            Self::Enotready => "ENOTREADY",
            Self::Econfig => "ECONFIG",
            Self::Econnrefused => "ECONNREFUSED",
            Self::Econnreset => "ECONNRESET",
            Self::Enotconn => "ENOTCONN",
            Self::Eagain => "EAGAIN",
            Self::Unknown(_) => "UNKNOWN",
        }
    }
}

impl fmt::Display for MmalStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:x} ({})", self.as_code(), self.to_str())
    }
}

/// Decoder `decode` return values (`VLCDEC_SUCCESS`, `VLCDEC_ECRITICAL`, `VLCDEC_RELOAD`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecodeStatus {
    Success,
    Critical,
    Reload,
}

impl DecodeStatus {
    pub const fn to_vlc_code(self) -> i32 {
        match self {
            Self::Success => 0,
            Self::Critical => -1,
            Self::Reload => -100,
        }
    }
}

/// MMAL interlace mode (`MMAL_INTERLACE_TYPE_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MmalInterlaceMode {
    #[default]
    Progressive,
    FieldSingleUpperFirst,
    FieldSingleLowerFirst,
    FieldsInterleavedUpperFirst,
    FieldsInterleavedLowerFirst,
    Mixed,
    Unknown(u32),
}

/// MMAL rectangle (`MMAL_RECT_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MmalRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// MMAL video elementary stream format (`MMAL_VIDEO_FORMAT_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MmalVideoFormat {
    pub width: u32,
    pub height: u32,
    pub crop: MmalRect,
    pub par: VlcRational,
    pub frame_rate: VlcRational,
}

impl Default for MmalVideoFormat {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            crop: MmalRect::default(),
            par: VlcRational::new(1, 1),
            frame_rate: VlcRational::default(),
        }
    }
}

/// MMAL elementary stream format (`MMAL_ES_FORMAT_T`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MmalEsFormat {
    pub encoding: MmalFourcc,
    pub video: MmalVideoFormat,
    pub extradata: Vec<u8>,
}

/// MMAL buffer header (`MMAL_BUFFER_HEADER_T`).
#[derive(Debug, Clone, PartialEq)]
pub struct MmalBufferHeader {
    pub cmd: u32,
    pub data: Vec<u8>,
    pub alloc_size: u32,
    pub length: u32,
    pub pts: i64,
    pub dts: i64,
    pub flags: u32,
    pub user_data: Option<VlcFrame>,
    pub format_event: Option<MmalEsFormat>,
    pub error_status: Option<MmalStatus>,
}

impl Default for MmalBufferHeader {
    fn default() -> Self {
        Self {
            cmd: 0,
            data: Vec::new(),
            alloc_size: 0,
            length: 0,
            pts: MMAL_TIME_UNKNOWN,
            dts: MMAL_TIME_UNKNOWN,
            flags: 0,
            user_data: None,
            format_event: None,
            error_status: None,
        }
    }
}

impl MmalBufferHeader {
    /// Mirrors `mmal_buffer_header_reset`.
    pub fn reset(&mut self) {
        self.cmd = 0;
        self.data.clear();
        self.length = 0;
        self.pts = MMAL_TIME_UNKNOWN;
        self.dts = MMAL_TIME_UNKNOWN;
        self.flags = 0;
        self.format_event = None;
        self.error_status = None;
    }
}

/// Cached list of supported MMAL input encodings (`supported_mmal_enc_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SupportedMmalEnc {
    pub encodings: Vec<MmalFourcc>,
    /// `-1` when unqueried (unknown -> optimistic true), `>= 0` once queried.
    pub n: i32,
}

impl Default for SupportedMmalEnc {
    fn default() -> Self {
        Self::new()
    }
}

impl SupportedMmalEnc {
    /// Mirrors `SUPPORTED_MMAL_ENC_INIT`.
    pub fn new() -> Self {
        Self {
            encodings: Vec::new(),
            n: -1,
        }
    }

    /// Mirrors `is_enc_supported`.
    pub fn is_enc_supported(&self, fcc: MmalFourcc) -> bool {
        if self.n == -1 {
            return true;
        }
        let count = (self.n.max(0) as usize).min(self.encodings.len());
        self.encodings[..count].contains(&fcc)
    }

    /// Mirrors `set_and_test_enc_supported`.
    pub fn set_and_test_enc_supported<B: MmalHardwareBackend>(
        &mut self,
        backend: &mut B,
        fcc: MmalFourcc,
    ) -> bool {
        if self.n == -1 {
            match backend.query_supported_encodings() {
                Ok(mut encs) => {
                    if encs.len() > MAX_SUPPORTED_ENCODINGS {
                        encs.truncate(MAX_SUPPORTED_ENCODINGS);
                    }
                    self.n = encs.len() as i32;
                    self.encodings = encs;
                }
                Err(_) => {
                    self.n = 0;
                    self.encodings.clear();
                    return false;
                }
            }
        }
        self.is_enc_supported(fcc)
    }
}

/// Input elementary stream format metadata (`es_format_t` subset needed by MMAL decoder).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormatIn {
    pub codec: VlcFourcc,
    pub level: i32,
    pub extra: Vec<u8>,
}

impl Default for EsFormatIn {
    fn default() -> Self {
        Self {
            codec: VlcFourcc::default(),
            level: -1,
            extra: Vec::new(),
        }
    }
}

impl EsFormatIn {
    pub fn new(codec: VlcFourcc) -> Self {
        Self {
            codec,
            level: -1,
            extra: Vec::new(),
        }
    }
}

/// Mirrors `es_format_HasVpxAlpha` from `include/vlc_es.h`.
pub const fn es_format_has_vpx_alpha(es: &EsFormatIn) -> bool {
    es.level != -1 && (es.level & 0x1000) == 0x1000
}

/// Maps VLC elementary stream format to MMAL FourCC encoding (`vlc_to_mmal_es_fourcc`).
/// Returns `0` when unsupported.
pub fn vlc_to_mmal_es_fourcc(es: &EsFormatIn) -> MmalFourcc {
    match es.codec {
        c if c == VLC_CODEC_MJPG => MMAL_ENCODING_MJPEG,
        c if c == VLC_CODEC_MP1V => MMAL_ENCODING_MP1V,
        c if c == VLC_CODEC_MPGV || c == VLC_CODEC_MP2V => MMAL_ENCODING_MP2V,
        c if c == VLC_CODEC_H263 => MMAL_ENCODING_H263,
        c if c == VLC_CODEC_MP4V => MMAL_ENCODING_MP4V,
        c if c == VLC_CODEC_H264 => MMAL_ENCODING_H264,
        c if c == VLC_CODEC_VP6 => MMAL_ENCODING_VP6,
        c if c == VLC_CODEC_VP8 => {
            if es_format_has_vpx_alpha(es) {
                0
            } else {
                MMAL_ENCODING_VP8
            }
        }
        c if c == VLC_CODEC_WMV1 => MMAL_ENCODING_WMV1,
        c if c == VLC_CODEC_WMV2 => MMAL_ENCODING_WMV2,
        c if c == VLC_CODEC_WMV3 => MMAL_ENCODING_WMV3,
        c if c == VLC_CODEC_VC1 => MMAL_ENCODING_WVC1,
        c if c == VLC_CODEC_THEORA => MMAL_ENCODING_THEORA,
        _ => 0,
    }
}

/// Output video format (`video_format_t` fields populated by `change_output_format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormatOut {
    pub codec: VlcFourcc,
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: i32,
    pub y_offset: i32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Decoded opaque MMAL picture (`picture_t` representation).
#[derive(Debug, Clone, PartialEq)]
pub struct DecoderPicture {
    pub progressive: bool,
    pub top_field_first: bool,
    pub date: VlcTick,
    pub buffer: MmalBufferHeader,
}

/// Mirrors `buf_to_pic_copy_props` from `modules/hw/mmal/mmal_picture.h`.
pub fn buf_to_pic_copy_props(pic: &mut DecoderPicture, buf: &MmalBufferHeader) {
    pic.progressive = (buf.flags & MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED) == 0;
    pic.top_field_first = (buf.flags & MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST) != 0;
    pic.date = if buf.pts != MMAL_TIME_UNKNOWN {
        buf.pts
    } else if buf.dts != MMAL_TIME_UNKNOWN {
        buf.dts
    } else {
        VLC_TICK_INVALID
    };
}

/// State of an MMAL port (`MMAL_PORT_T`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MmalPortState {
    pub name: String,
    pub is_enabled: bool,
    pub format: MmalEsFormat,
    pub buffer_size: u32,
    pub buffer_size_recommended: u32,
    pub buffer_num: u32,
    pub buffer_num_recommended: u32,
}

impl MmalPortState {
    pub fn new(name: impl Into<String>, buffer_size_recommended: u32, buffer_num_recommended: u32) -> Self {
        Self {
            name: name.into(),
            is_enabled: false,
            format: MmalEsFormat::default(),
            buffer_size: buffer_size_recommended,
            buffer_size_recommended,
            buffer_num: buffer_num_recommended,
            buffer_num_recommended,
        }
    }
}

/// Hardware/driver abstraction for MMAL component operations, enabling pure-Rust
/// testing and embedding without unsafe C FFI.
pub trait MmalHardwareBackend {
    fn create_decoder_component(&mut self) -> MmalStatus;
    fn release_component(&mut self);
    fn enable_component(&mut self) -> MmalStatus;
    fn disable_component(&mut self) -> MmalStatus;

    fn query_supported_encodings(&mut self) -> Result<Vec<MmalFourcc>, MmalStatus>;

    fn enable_control_port(&mut self) -> MmalStatus;
    fn disable_control_port(&mut self) -> MmalStatus;

    fn commit_input_format(&mut self, fmt: &MmalEsFormat) -> MmalStatus;
    fn enable_input_port(&mut self) -> MmalStatus;
    fn disable_input_port(&mut self) -> MmalStatus;
    fn send_input_buffer(&mut self, buf: MmalBufferHeader) -> MmalStatus;

    fn commit_output_format(&mut self, fmt: &MmalEsFormat) -> MmalStatus;
    fn enable_output_port(&mut self, buffer_num: u32, buffer_size: u32) -> MmalStatus;
    fn disable_output_port(&mut self) -> MmalStatus;
    fn setup_opaque_output(&mut self, extra_buffers: u32) -> MmalStatus;
    fn fill_output_port(&mut self) -> MmalStatus;
    fn query_output_interlace(&self) -> Result<MmalInterlaceMode, MmalStatus>;

    fn recycle_output_buffer(&mut self, buf: MmalBufferHeader);
    fn release_output_buffer(&mut self, buf: MmalBufferHeader);
    fn release_port_pool_ref(&mut self);

    fn update_video_output(&mut self, fmt_out: &VideoFormatOut) -> bool;
    fn can_alloc_picture(&self) -> bool;
}

/// Pure-Rust state machine corresponding to `decoder_sys_t` + `decoder_t` in `modules/hw/mmal/codec.c`.
pub struct MmalDecoder<B: MmalHardwareBackend> {
    pub backend: B,
    pub fmt_in: EsFormatIn,
    pub fmt_out: VideoFormatOut,
    pub extra_picture_buffers: i32,

    pub component_created: bool,
    pub component_enabled: bool,
    pub control_enabled: bool,
    pub input: MmalPortState,
    pub output: MmalPortState,
    pub input_pool: VecDeque<MmalBufferHeader>,
    pub output_format: Option<MmalEsFormat>,

    pub err_stream: MmalStatus,
    pub b_progressive: bool,
    pub b_flushed: bool,
    pub started: bool,
    pub has_video_context: bool,

    pub supported_decode_in_enc: SupportedMmalEnc,
    pub queued_pictures: VecDeque<DecoderPicture>,
    pub released_blocks: usize,
    pub pic_lock: Mutex<()>,
}

impl<B: MmalHardwareBackend> MmalDecoder<B> {
    /// Mirrors `OpenDecoder` in `modules/hw/mmal/codec.c`.
    pub fn open(
        mut backend: B,
        fmt_in: EsFormatIn,
        supported_cache: Option<SupportedMmalEnc>,
        has_decoder_device: bool,
    ) -> VlcResult<Self> {
        let mut supported_decode_in_enc = supported_cache.unwrap_or_default();
        let in_fcc = vlc_to_mmal_es_fourcc(&fmt_in);
        if in_fcc == 0 {
            return Err(VlcError::Unsupported(format!(
                "codec {} not supported by MMAL",
                fmt_in.codec
            )));
        }

        if !supported_decode_in_enc.is_enc_supported(in_fcc) {
            return Err(VlcError::Unsupported(format!(
                "codec {} (MMAL 0x{:08x}) not supported",
                fmt_in.codec, in_fcc
            )));
        }

        if !has_decoder_device {
            return Err(VlcError::Generic(
                "Could not find a MMAL decoder device".to_string(),
            ));
        }

        let status = backend.create_decoder_component();
        if status != MmalStatus::Success {
            return Err(VlcError::Generic(format!(
                "Failed to create MMAL component {MMAL_COMPONENT_DEFAULT_VIDEO_DECODER} ({status})"
            )));
        }

        let mut input = MmalPortState::new("video_decode.in", 81920, 4);
        input.format.encoding = in_fcc;

        if !supported_decode_in_enc.set_and_test_enc_supported(&mut backend, in_fcc) {
            backend.release_component();
            return Err(VlcError::Unsupported(format!(
                "codec {} not supported",
                fmt_in.codec
            )));
        }

        let mut dec = Self {
            backend,
            fmt_in,
            fmt_out: VideoFormatOut::default(),
            extra_picture_buffers: 0,
            component_created: true,
            component_enabled: false,
            control_enabled: false,
            input,
            output: MmalPortState::new("video_decode.out", 0, NUM_DECODER_BUFFER_HEADERS),
            input_pool: VecDeque::new(),
            output_format: None,
            err_stream: MmalStatus::Success,
            b_progressive: false,
            b_flushed: false,
            started: false,
            has_video_context: true,
            supported_decode_in_enc,
            queued_pictures: VecDeque::new(),
            released_blocks: 0,
            pic_lock: Mutex::new(()),
        };

        if let Err(err) = dec.finish_open() {
            dec.close();
            return Err(err);
        }

        Ok(dec)
    }

    fn finish_open(&mut self) -> VlcResult<()> {
        let status = self.backend.enable_control_port();
        if status != MmalStatus::Success {
            return Err(VlcError::Generic(format!(
                "Failed to enable control port ({status})"
            )));
        }
        self.control_enabled = true;

        let status = self.set_extradata_and_commit();
        if status != MmalStatus::Success {
            return Err(VlcError::Generic(format!(
                "Failed to commit format for input port {} ({status})",
                self.input.name
            )));
        }

        self.input.buffer_size = self.input.buffer_size_recommended;
        self.input.buffer_num = self.input.buffer_num_recommended;

        let status = self.backend.enable_input_port();
        if status != MmalStatus::Success {
            return Err(VlcError::Generic(format!(
                "Failed to enable input port {} ({status})",
                self.input.name
            )));
        }
        self.input.is_enabled = true;

        let status = self.backend.setup_opaque_output(NUM_EXTRA_BUFFERS);
        if status != MmalStatus::Success {
            return Err(VlcError::Generic(format!(
                "Failed to configure opaque output ({status})"
            )));
        }
        self.output.is_enabled = true;

        let status = self.backend.enable_component();
        if status != MmalStatus::Success {
            return Err(VlcError::Generic(format!(
                "Failed to enable component ({status})"
            )));
        }
        self.component_enabled = true;

        if self.input.buffer_num == 0 {
            return Err(VlcError::Generic("Failed to create input pool".to_string()));
        }
        for _ in 0..self.input.buffer_num {
            self.input_pool.push_back(MmalBufferHeader::default());
        }

        self.b_flushed = true;
        self.fmt_out.codec = VLC_CODEC_MMAL_OPAQUE;
        self.fmt_out.chroma = VLC_CODEC_MMAL_OPAQUE;

        let status = self.decoder_send_extradata();
        if status != MmalStatus::Success {
            return Err(VlcError::Generic(format!(
                "Failed to send extradata buffer to input port ({status})"
            )));
        }

        Ok(())
    }

    /// Mirrors `CloseDecoder` in `modules/hw/mmal/codec.c`.
    pub fn close(&mut self) {
        if self.component_created {
            if self.input.is_enabled {
                let _ = self.backend.disable_input_port();
                self.input.is_enabled = false;
            }
            if self.output.is_enabled {
                let _ = self.backend.disable_output_port();
                self.output.is_enabled = false;
            }
            if self.control_enabled {
                let _ = self.backend.disable_control_port();
                self.control_enabled = false;
            }
            if self.component_enabled {
                let _ = self.backend.disable_component();
                self.component_enabled = false;
            }
            self.backend.release_component();
            self.component_created = false;
        }

        self.input_pool.clear();
        self.output_format = None;
        self.backend.release_port_pool_ref();
        self.has_video_context = false;
    }

    /// Mirrors `alloc_opaque_pic`.
    fn alloc_opaque_pic(&mut self, mut buf: MmalBufferHeader) -> Option<DecoderPicture> {
        let can_alloc = {
            let _guard = self.pic_lock.lock().unwrap_or_else(|e| e.into_inner());
            self.backend.can_alloc_picture()
        };

        if !can_alloc || buf.length == 0 {
            self.backend.recycle_output_buffer(buf);
            return None;
        }

        let mut pic = DecoderPicture {
            progressive: true,
            top_field_first: false,
            date: VLC_TICK_INVALID,
            buffer: MmalBufferHeader::default(),
        };
        buf_to_pic_copy_props(&mut pic, &buf);
        buf.user_data = None;
        pic.buffer = buf;
        Some(pic)
    }

    /// Mirrors `control_port_cb`.
    pub fn control_port_cb(&mut self, buffer: MmalBufferHeader) {
        if buffer.cmd == MMAL_EVENT_ERROR {
            if let Some(status) = buffer.error_status {
                self.err_stream = status;
            } else {
                self.err_stream = MmalStatus::Eio;
            }
        }
    }

    /// Mirrors `input_port_cb`.
    pub fn input_port_cb(&mut self, mut buffer: MmalBufferHeader) {
        if buffer.user_data.take().is_some() {
            self.released_blocks += 1;
        }
        buffer.reset();
        self.input_pool.push_back(buffer);
    }

    /// Mirrors `decoder_output_cb`.
    pub fn decoder_output_cb(&mut self, mut buffer: MmalBufferHeader) {
        if buffer.cmd == 0 && buffer.length != 0 {
            if let Some(pic) = self.alloc_opaque_pic(buffer) {
                self.queued_pictures.push_back(pic);
            }
            return;
        }

        if buffer.cmd == MMAL_EVENT_FORMAT_CHANGED {
            if let Some(mut fmt) = buffer.format_event.take() {
                fmt.encoding = MMAL_ENCODING_OPAQUE;
                self.output_format = Some(fmt);
            }
        }

        buffer.reset();
        buffer.user_data = None;
        self.backend.release_output_buffer(buffer);
    }

    /// Mirrors `fill_output_port`.
    fn fill_output_port(&mut self) {
        if !self.backend.update_video_output(&self.fmt_out) {
            return;
        }
        let _ = self.backend.fill_output_port();
    }

    /// Mirrors `change_output_format`.
    fn change_output_format(&mut self) -> Result<(), MmalStatus> {
        let pending_fmt = match self.output_format.clone() {
            Some(fmt) => fmt,
            None => return Err(MmalStatus::Einval),
        };

        let mut fast_path_ok = false;
        if self.started {
            self.output.format = pending_fmt.clone();
            let status = self.backend.commit_output_format(&self.output.format);
            if status == MmalStatus::Success {
                fast_path_ok = true;
            }
        }

        if !fast_path_ok {
            let status = self.backend.disable_output_port();
            if status != MmalStatus::Success {
                return Err(status);
            }
            self.output.is_enabled = false;

            self.output.format = pending_fmt;
            let status = self.backend.commit_output_format(&self.output.format);
            if status != MmalStatus::Success {
                return Err(status);
            }

            self.output.buffer_num = NUM_DECODER_BUFFER_HEADERS;
            self.output.buffer_size = self.output.buffer_size_recommended;

            let status = self
                .backend
                .enable_output_port(self.output.buffer_num, self.output.buffer_size);
            if status != MmalStatus::Success {
                return Err(status);
            }
            self.output.is_enabled = true;

            if !self.started {
                self.started = true;
                self.extra_picture_buffers = DEFAULT_EXTRA_PICTURE_BUFFERS;
            }
        }

        let v = &self.output.format.video;
        self.fmt_out.width = v.width;
        self.fmt_out.height = v.height;
        self.fmt_out.x_offset = v.crop.x;
        self.fmt_out.y_offset = v.crop.y;
        self.fmt_out.visible_width = v.crop.width;
        self.fmt_out.visible_height = v.crop.height;
        self.fmt_out.sar_num = v.par.num;
        self.fmt_out.sar_den = v.par.den;
        self.fmt_out.frame_rate = v.frame_rate.num;
        self.fmt_out.frame_rate_base = v.frame_rate.den;

        if let Ok(mode) = self.backend.query_output_interlace() {
            self.b_progressive = mode == MmalInterlaceMode::Progressive;
        }

        let updated = {
            let _guard = self.pic_lock.lock().unwrap_or_else(|e| e.into_inner());
            self.backend.update_video_output(&self.fmt_out)
        };

        if updated {
            Ok(())
        } else {
            Err(MmalStatus::Eio)
        }
    }

    fn set_extradata_and_commit(&mut self) -> MmalStatus {
        self.backend.commit_input_format(&self.input.format)
    }

    /// Mirrors `decoder_send_extradata`.
    fn decoder_send_extradata(&mut self) -> MmalStatus {
        if self.fmt_in.codec == VLC_CODEC_H264 && !self.fmt_in.extra.is_empty() {
            let mut buf = match self.input_pool.pop_front() {
                Some(b) => b,
                None => return MmalStatus::Eagain,
            };
            buf.reset();
            buf.cmd = 0;
            buf.user_data = None;
            buf.alloc_size = self.input.buffer_size;
            buf.length = self.fmt_in.extra.len() as u32;
            buf.data = self.fmt_in.extra.clone();
            buf.flags = MMAL_BUFFER_HEADER_FLAG_CONFIG;

            let status = self.backend.send_input_buffer(buf);
            if status != MmalStatus::Success {
                return status;
            }
        }
        MmalStatus::Success
    }

    /// Mirrors `flush_decoder`.
    pub fn flush(&mut self) {
        if !self.b_flushed {
            let _ = self.backend.disable_input_port();
            self.input.is_enabled = false;
            let _ = self.backend.disable_output_port();
            self.output.is_enabled = false;

            // Leave input disabled, but re-enable output to sink returning buffers.
            if self
                .backend
                .enable_output_port(self.output.buffer_num, self.output.buffer_size)
                == MmalStatus::Success
            {
                self.output.is_enabled = true;
            }
            self.b_flushed = true;
        }
    }

    /// Mirrors `decode(decoder_t *dec, block_t *block)`.
    pub fn decode(&mut self, block: Option<VlcFrame>) -> DecodeStatus {
        if self.err_stream != MmalStatus::Success {
            self.flush();
            return DecodeStatus::Critical;
        }

        if self.output_format.is_some() {
            let _ = self.change_output_format();
            self.output_format = None;
        }

        let Some(mut frame) = block else {
            return DecodeStatus::Success;
        };

        if (frame.flags & BLOCK_FLAG_DISCONTINUITY) != 0 {
            self.flush();
        }

        if frame.data.is_empty() {
            self.released_blocks += 1;
            return DecodeStatus::Success;
        }

        if !self.output.is_enabled {
            if self
                .backend
                .enable_output_port(self.output.buffer_num, self.output.buffer_size)
                != MmalStatus::Success
            {
                self.flush();
                return DecodeStatus::Critical;
            }
            self.output.is_enabled = true;
        }

        if !self.input.is_enabled {
            if self.set_extradata_and_commit() != MmalStatus::Success {
                self.flush();
                return DecodeStatus::Critical;
            }
            if self.backend.enable_input_port() != MmalStatus::Success {
                self.flush();
                return DecodeStatus::Critical;
            }
            self.input.is_enabled = true;

            if self.decoder_send_extradata() != MmalStatus::Success {
                self.flush();
                return DecodeStatus::Critical;
            }
        }

        if self.started {
            self.fill_output_port();
        }

        let mut flags = 0u32;
        if (frame.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            flags |= MMAL_BUFFER_HEADER_FLAG_CORRUPTED;
        }

        let mut offset = 0usize;
        let total = frame.data.len();
        let alloc_size = self.input.buffer_size.max(1) as usize;

        while offset < total {
            let Some(mut buffer) = self.input_pool.pop_front() else {
                self.flush();
                return DecodeStatus::Critical;
            };

            buffer.reset();
            buffer.cmd = 0;
            buffer.pts = if frame.pts != VLC_TICK_INVALID {
                frame.pts
            } else if frame.dts != VLC_TICK_INVALID {
                frame.dts
            } else {
                MMAL_TIME_UNKNOWN
            };
            buffer.dts = frame.dts;
            buffer.alloc_size = self.input.buffer_size;

            let remaining = total - offset;
            let chunk_len = remaining.min(alloc_size);
            buffer.data = frame.data[offset..offset + chunk_len].to_vec();
            buffer.length = chunk_len as u32;
            buffer.flags = flags;

            offset += chunk_len;
            if offset >= total {
                // Transfer ownership of the frame on the final buffer chunk,
                // mirroring `buffer->user_data = block; block = NULL;`.
                buffer.user_data = Some(std::mem::replace(&mut frame, VlcFrame::new(Vec::new())));
            } else {
                buffer.user_data = None;
            }

            if self.backend.send_input_buffer(buffer) != MmalStatus::Success {
                self.flush();
                return DecodeStatus::Critical;
            }

            self.b_flushed = false;
        }

        DecodeStatus::Success
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockMmalBackend {
        supported_encodings: Vec<MmalFourcc>,
        sent_input_buffers: Vec<MmalBufferHeader>,
        recycled_buffers: usize,
        released_buffers: usize,
        filled_count: usize,
        interlace_mode: MmalInterlaceMode,
        video_output_ok: bool,
        can_alloc_pic: bool,
        component_released: bool,
    }

    impl MockMmalBackend {
        fn new(supported_encodings: Vec<MmalFourcc>) -> Self {
            Self {
                supported_encodings,
                sent_input_buffers: Vec::new(),
                recycled_buffers: 0,
                released_buffers: 0,
                filled_count: 0,
                interlace_mode: MmalInterlaceMode::Progressive,
                video_output_ok: true,
                can_alloc_pic: true,
                component_released: false,
            }
        }
    }

    impl MmalHardwareBackend for MockMmalBackend {
        fn create_decoder_component(&mut self) -> MmalStatus {
            MmalStatus::Success
        }
        fn release_component(&mut self) {
            self.component_released = true;
        }
        fn enable_component(&mut self) -> MmalStatus {
            MmalStatus::Success
        }
        fn disable_component(&mut self) -> MmalStatus {
            MmalStatus::Success
        }
        fn query_supported_encodings(&mut self) -> Result<Vec<MmalFourcc>, MmalStatus> {
            Ok(self.supported_encodings.clone())
        }
        fn enable_control_port(&mut self) -> MmalStatus {
            MmalStatus::Success
        }
        fn disable_control_port(&mut self) -> MmalStatus {
            MmalStatus::Success
        }
        fn commit_input_format(&mut self, _fmt: &MmalEsFormat) -> MmalStatus {
            MmalStatus::Success
        }
        fn enable_input_port(&mut self) -> MmalStatus {
            MmalStatus::Success
        }
        fn disable_input_port(&mut self) -> MmalStatus {
            MmalStatus::Success
        }
        fn send_input_buffer(&mut self, buf: MmalBufferHeader) -> MmalStatus {
            self.sent_input_buffers.push(buf);
            MmalStatus::Success
        }
        fn commit_output_format(&mut self, _fmt: &MmalEsFormat) -> MmalStatus {
            MmalStatus::Success
        }
        fn enable_output_port(&mut self, _buffer_num: u32, _buffer_size: u32) -> MmalStatus {
            MmalStatus::Success
        }
        fn disable_output_port(&mut self) -> MmalStatus {
            MmalStatus::Success
        }
        fn setup_opaque_output(&mut self, _extra_buffers: u32) -> MmalStatus {
            MmalStatus::Success
        }
        fn fill_output_port(&mut self) -> MmalStatus {
            self.filled_count += 1;
            MmalStatus::Success
        }
        fn query_output_interlace(&self) -> Result<MmalInterlaceMode, MmalStatus> {
            Ok(self.interlace_mode)
        }
        fn recycle_output_buffer(&mut self, _buf: MmalBufferHeader) {
            self.recycled_buffers += 1;
        }
        fn release_output_buffer(&mut self, _buf: MmalBufferHeader) {
            self.released_buffers += 1;
        }
        fn release_port_pool_ref(&mut self) {}
        fn update_video_output(&mut self, _fmt_out: &VideoFormatOut) -> bool {
            self.video_output_ok
        }
        fn can_alloc_picture(&self) -> bool {
            self.can_alloc_pic
        }
    }

    #[test]
    fn fourcc_mapping_and_vpx_alpha_rejection() {
        assert_eq!(
            vlc_to_mmal_es_fourcc(&EsFormatIn::new(VLC_CODEC_H264)),
            MMAL_ENCODING_H264
        );
        assert_eq!(
            vlc_to_mmal_es_fourcc(&EsFormatIn::new(VLC_CODEC_MPGV)),
            MMAL_ENCODING_MP2V
        );
        assert_eq!(
            vlc_to_mmal_es_fourcc(&EsFormatIn::new(VLC_CODEC_VC1)),
            MMAL_ENCODING_WVC1
        );

        let vp8_plain = EsFormatIn::new(VLC_CODEC_VP8);
        assert_eq!(vlc_to_mmal_es_fourcc(&vp8_plain), MMAL_ENCODING_VP8);

        let vp8_alpha = EsFormatIn {
            codec: VLC_CODEC_VP8,
            level: 0x1001,
            extra: Vec::new(),
        };
        assert!(es_format_has_vpx_alpha(&vp8_alpha));
        assert_eq!(vlc_to_mmal_es_fourcc(&vp8_alpha), 0);
    }

    #[test]
    fn open_sends_h264_extradata_and_chunks_large_frame() {
        let mut fmt_in = EsFormatIn::new(VLC_CODEC_H264);
        fmt_in.extra = vec![0x00, 0x00, 0x00, 0x01, 0x67];

        let backend = MockMmalBackend::new(vec![MMAL_ENCODING_H264, MMAL_ENCODING_MP2V]);
        let mut dec = MmalDecoder::open(backend, fmt_in, None, true).expect("open H264 decoder");
        dec.input.buffer_size = 4;

        // 1 buffer used for extradata config.
        assert_eq!(dec.backend.sent_input_buffers.len(), 1);
        assert_eq!(
            dec.backend.sent_input_buffers[0].flags,
            MMAL_BUFFER_HEADER_FLAG_CONFIG
        );

        // Refill pool so 10-byte frame (3 chunks of 4, 4, 2) succeeds.
        while dec.input_pool.len() < 4 {
            dec.input_pool.push_back(MmalBufferHeader::default());
        }

        let mut frame = VlcFrame::new((0u8..10u8).collect());
        frame.pts = 123_456;
        frame.flags = BLOCK_FLAG_CORRUPTED;

        assert_eq!(dec.decode(Some(frame)), DecodeStatus::Success);
        assert!(!dec.b_flushed);
        assert_eq!(dec.backend.sent_input_buffers.len(), 4);
        assert_eq!(dec.backend.sent_input_buffers[1].data, vec![0, 1, 2, 3]);
        assert!(dec.backend.sent_input_buffers[1].user_data.is_none());
        assert_eq!(dec.backend.sent_input_buffers[3].data, vec![8, 9]);
        assert!(dec.backend.sent_input_buffers[3].user_data.is_some());
        assert_eq!(
            dec.backend.sent_input_buffers[3].flags,
            MMAL_BUFFER_HEADER_FLAG_CORRUPTED
        );
        assert_eq!(dec.backend.sent_input_buffers[3].pts, 123_456);

        dec.close();
        assert!(dec.backend.component_released);
    }

    #[test]
    fn format_changed_event_and_output_picture_allocation() {
        let backend = MockMmalBackend::new(vec![MMAL_ENCODING_H264]);
        let mut dec = MmalDecoder::open(backend, EsFormatIn::new(VLC_CODEC_H264), None, true)
            .expect("open decoder");

        let fmt_evt = MmalBufferHeader {
            cmd: MMAL_EVENT_FORMAT_CHANGED,
            format_event: Some(MmalEsFormat {
                encoding: MMAL_ENCODING_H264,
                video: MmalVideoFormat {
                    width: 1920,
                    height: 1088,
                    crop: MmalRect {
                        x: 0,
                        y: 0,
                        width: 1920,
                        height: 1080,
                    },
                    par: VlcRational::new(1, 1),
                    frame_rate: VlcRational::new(30000, 1001),
                },
                extradata: Vec::new(),
            }),
            ..MmalBufferHeader::default()
        };

        dec.decoder_output_cb(fmt_evt);
        assert_eq!(
            dec.output_format.as_ref().map(|f| f.encoding),
            Some(MMAL_ENCODING_OPAQUE)
        );
        assert_eq!(dec.backend.released_buffers, 1);

        // Drain pending format change via decode(None).
        assert_eq!(dec.decode(None), DecodeStatus::Success);
        assert!(dec.started);
        assert_eq!(dec.extra_picture_buffers, DEFAULT_EXTRA_PICTURE_BUFFERS);
        assert_eq!(dec.fmt_out.width, 1920);
        assert_eq!(dec.fmt_out.height, 1088);
        assert_eq!(dec.fmt_out.visible_width, 1920);
        assert_eq!(dec.fmt_out.visible_height, 1080);
        assert_eq!(dec.fmt_out.frame_rate, 30000);
        assert_eq!(dec.fmt_out.frame_rate_base, 1001);
        assert!(dec.b_progressive);

        // Deliver a decoded frame buffer on output port.
        let pic_buf = MmalBufferHeader {
            cmd: 0,
            length: 64,
            data: vec![0xAA; 64],
            pts: 50_000,
            flags: MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED
                | MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST,
            ..MmalBufferHeader::default()
        };
        dec.decoder_output_cb(pic_buf);
        let pic = dec.queued_pictures.pop_front().expect("queued picture");
        assert!(!pic.progressive);
        assert!(pic.top_field_first);
        assert_eq!(pic.date, 50_000);
    }

    #[test]
    fn control_error_and_discontinuity_flush_behavior() {
        let backend = MockMmalBackend::new(vec![MMAL_ENCODING_H264]);
        let mut dec = MmalDecoder::open(backend, EsFormatIn::new(VLC_CODEC_H264), None, true)
            .expect("open decoder");

        // Send a normal frame so b_flushed becomes false.
        let frame = VlcFrame::new(vec![1, 2, 3, 4]);
        assert_eq!(dec.decode(Some(frame)), DecodeStatus::Success);
        assert!(!dec.b_flushed);

        // Empty discontinuity block flushes and keeps output enabled, input disabled.
        let mut disc = VlcFrame::new(Vec::new());
        disc.flags = BLOCK_FLAG_DISCONTINUITY;
        assert_eq!(dec.decode(Some(disc)), DecodeStatus::Success);
        assert!(dec.b_flushed);
        assert!(!dec.input.is_enabled);
        assert!(dec.output.is_enabled);

        // Control port error transitions decode() to DecodeStatus::Critical.
        let err_evt = MmalBufferHeader {
            cmd: MMAL_EVENT_ERROR,
            error_status: Some(MmalStatus::Enomem),
            ..MmalBufferHeader::default()
        };
        dec.control_port_cb(err_evt);
        assert_eq!(dec.err_stream, MmalStatus::Enomem);
        assert_eq!(dec.decode(None), DecodeStatus::Critical);
    }
}
