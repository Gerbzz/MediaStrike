//! Pure-Rust port of `videolan/vlc` `modules/codec/gstreamer/gstdecode.c`.
//!
//! Upstream provenance:
//! - Source: `modules/codec/gstreamer/gstdecode.c` (~1032 LOC)
//! - Copyright (C) 2014-2016 VLC authors and VideoLAN (Vikram Fugro)
//! - License: LGPL-2.1-or-later
//!
//! Provides the GStreamer-based video decoder module (`gstdecode`), including
//! VLC-to-GStreamer `GstCaps`/`GstStructure` conversion, decoder factory
//! discovery and rank-based selection, `appsrc -> decodebin/decoder ->
//! vlcvideosink` pipeline orchestration, `decodebin` pad/query callbacks,
//! DMABuf / `GstVlcPicturePlane` zero-copy and frame-copy output paths,
//! bus message handling, seek-based flushing, and decoder device setup.

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Module short name (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "GstDecode";
/// Module shortcut (`add_shortcut`).
pub const MODULE_SHORTCUT: &str = "gstdecode";
/// Module description (`MODULE_DESCRIPTION`).
pub const MODULE_DESCRIPTION: &str =
    "Uses GStreamer framework's plugins to decode the media codecs";
/// Capability string (`set_capability`).
pub const MODULE_CAPABILITY: &str = "video decoder";
/// Capability priority score.
pub const MODULE_SCORE: i32 = 50;
/// Decoder device submodule priority score.
pub const DECODER_DEVICE_SCORE: i32 = 1;

/// Option name and help text for `use-decodebin`.
pub const OPT_USE_DECODEBIN: &str = "use-decodebin";
pub const USEDECODEBIN_TEXT: &str = "Use DecodeBin";
pub const USEDECODEBIN_LONGTEXT: &str = "DecodeBin is a container element, that can add and \
    manage multiple elements. Apart from adding the decoders, \
    decodebin also adds elementary stream parsers which can provide \
    more info such as codec profile, level and other attributes, \
    in the form of GstCaps (Stream Capabilities) to decoder.";

/// Option name and help text for `use-vlcpool`.
pub const OPT_USE_VLCPOOL: &str = "use-vlcpool";
pub const USEVLCPOOL_TEXT: &str = "Use VLCPool";
pub const USEVLCPOOL_LONGTEXT: &str = "Allow the gstreamer decoders to directly decode (direct render) \
    into the buffers provided and managed by the (downstream)VLC modules \
    that follow. Note: Currently this feature is unstable, enable it at \
    your own risk.";

/// GStreamer time units (nanoseconds).
pub const GST_SECOND: u64 = 1_000_000_000;
pub const GST_MSECOND: u64 = 1_000_000;
/// Sentinel for invalid GStreamer timestamp (`GST_CLOCK_TIME_NONE`).
pub const GST_CLOCK_TIME_NONE: u64 = u64::MAX;
/// EOS bus wait timeout on close (2 seconds in nanoseconds, `2000000000ULL`).
pub const CLOSE_EOS_TIMEOUT_NS: u64 = 2_000_000_000;
/// Maximum iterations when draining the output queue during caps renegotiation.
pub const ENSURE_EMPTY_QUEUE_MAX_ITERS: usize = 60;
/// Default sleep step per iteration in `gst_vlc_dec_ensure_empty_queue` (15 ms).
pub const ENSURE_EMPTY_QUEUE_STEP_MS: i64 = 15;

/// GStreamer rank constants.
pub const GST_RANK_NONE: i32 = 0;
pub const GST_RANK_MARGINAL: i32 = 64;
pub const GST_RANK_SECONDARY: i32 = 128;
pub const GST_RANK_PRIMARY: i32 = 256;

/// VLC block/frame flags mirrored from `vlc_frame.h`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0004;

/// Common VLC video codec and chroma FourCCs referenced by `gstdecode.c`.
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
pub const VLC_CODEC_VP9: VlcFourcc = VlcFourcc::from_bytes(*b"VP90");
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_FLV1: VlcFourcc = VlcFourcc::from_bytes(*b"FLV1");
pub const VLC_CODEC_WMV1: VlcFourcc = VlcFourcc::from_bytes(*b"WMV1");
pub const VLC_CODEC_WMV2: VlcFourcc = VlcFourcc::from_bytes(*b"WMV2");
pub const VLC_CODEC_WMV3: VlcFourcc = VlcFourcc::from_bytes(*b"WMV3");
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_GST_MEM_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"GSTM");

/// Status returned by `DecodeBlock` (`VLCDEC_SUCCESS` / `VLCDEC_ECRITICAL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DecoderStatus {
    Success,
    Critical,
}

/// Decoder device type (`VLC_DECODER_DEVICE_GSTDECODE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcDecoderDeviceType {
    GstDecode,
}

/// Video context type (`VLC_VIDEO_CONTEXT_GSTDECODE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum VlcVideoContextType {
    GstDecode,
}

/// Operations table for `vlc_decoder_device` (`gstdecode_device_ops`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct VlcDecoderDeviceOps {
    pub has_close: bool,
}

/// Static decoder device ops matching `gstdecode_device_ops = { .close = NULL }`.
pub const GSTDECODE_DEVICE_OPS: VlcDecoderDeviceOps = VlcDecoderDeviceOps { has_close: false };

/// Represents `vlc_decoder_device`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcDecoderDevice {
    pub device_type: VlcDecoderDeviceType,
    pub ops: VlcDecoderDeviceOps,
}

impl Default for VlcDecoderDevice {
    fn default() -> Self {
        Self {
            device_type: VlcDecoderDeviceType::GstDecode,
            ops: GSTDECODE_DEVICE_OPS,
        }
    }
}

/// Represents `vlc_video_context`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVideoContext {
    pub context_type: VlcVideoContextType,
    pub device: VlcDecoderDevice,
}

impl VlcVideoContext {
    /// Creates a new `VlcVideoContext` bound to `device`.
    pub fn create(device: VlcDecoderDevice, context_type: VlcVideoContextType) -> Arc<Self> {
        Arc::new(Self {
            context_type,
            device,
        })
    }
}

/// Opens the GStreamer decoder device (`OpenDecoderDevice`).
pub fn open_decoder_device(device: &mut VlcDecoderDevice) -> VlcResult<()> {
    device.ops = GSTDECODE_DEVICE_OPS;
    device.device_type = VlcDecoderDeviceType::GstDecode;
    Ok(())
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub frame_rate: VlcRational,
    pub sar: VlcRational,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
    pub extra: Vec<u8>,
    pub has_vpx_alpha: bool,
}

/// Mirrors `es_format_HasVpxAlpha(p_fmt)`.
pub fn es_format_has_vpx_alpha(fmt: &EsFormat) -> bool {
    fmt.has_vpx_alpha
}

/// Typed field value stored in a [`GstStructure`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GstFieldValue {
    String(String),
    Int(i32),
    Bool(bool),
    Fraction { num: i32, den: i32 },
    Buffer(Vec<u8>),
}

impl fmt::Display for GstFieldValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::String(s) => write!(f, "(string){s}"),
            Self::Int(v) => write!(f, "(int){v}"),
            Self::Bool(b) => write!(f, "(boolean){b}"),
            Self::Fraction { num, den } => write!(f, "(fraction){num}/{den}"),
            Self::Buffer(buf) => write!(f, "(buffer)[{} bytes]", buf.len()),
        }
    }
}

/// Mirrors GStreamer `GstStructure`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstStructure {
    pub name: String,
    pub fields: Vec<(String, GstFieldValue)>,
}

impl GstStructure {
    /// Creates an empty `GstStructure` with media type `name`.
    pub fn new_empty(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            fields: Vec::new(),
        }
    }

    /// Sets or updates a named field on the structure.
    pub fn set(&mut self, key: impl Into<String>, value: GstFieldValue) {
        let key = key.into();
        if let Some((_, existing)) = self.fields.iter_mut().find(|(k, _)| k == &key) {
            *existing = value;
        } else {
            self.fields.push((key, value));
        }
    }

    /// Retrieves a field value by name.
    pub fn get(&self, key: &str) -> Option<&GstFieldValue> {
        self.fields.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }

    /// Returns true if two structures match by media name and overlapping field values.
    pub fn can_intersect(&self, other: &Self) -> bool {
        if self.name != other.name {
            return false;
        }
        for (k, v) in &self.fields {
            if let Some(ov) = other.get(k) {
                if v != ov {
                    return false;
                }
            }
        }
        true
    }
}

impl fmt::Display for GstStructure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.name)?;
        for (k, v) in &self.fields {
            write!(f, ", {k}={v}")?;
        }
        Ok(())
    }
}

/// Mirrors GStreamer `GstCaps`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GstCaps {
    pub structures: Vec<GstStructure>,
}

impl GstCaps {
    /// Creates empty `GstCaps`.
    pub fn new_empty() -> Self {
        Self {
            structures: Vec::new(),
        }
    }

    /// Creates `GstCaps` containing a single empty structure `media_type`.
    pub fn new_empty_simple(media_type: impl Into<String>) -> Self {
        Self {
            structures: vec![GstStructure::new_empty(media_type)],
        }
    }

    /// Appends a structure to the caps.
    pub fn append_structure(&mut self, structure: GstStructure) {
        self.structures.push(structure);
    }

    /// Returns true if any structure in `self` can intersect any structure in `other`.
    pub fn can_intersect(&self, other: &Self) -> bool {
        self.structures.iter().any(|a| {
            other
                .structures
                .iter()
                .any(|b| a.can_intersect(b))
        })
    }
}

impl fmt::Display for GstCaps {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.structures.is_empty() {
            return write!(f, "EMPTY");
        }
        for (idx, st) in self.structures.iter().enumerate() {
            if idx > 0 {
                write!(f, "; ")?;
            }
            write!(f, "{st}")?;
        }
        Ok(())
    }
}

/// Sink/source capability pair (`sink_src_caps_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SinkSrcCaps {
    pub sink_caps: GstCaps,
    pub src_caps: GstCaps,
}

/// GStreamer video interlace mode (`GstVideoInterlaceMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum GstVideoInterlaceMode {
    #[default]
    Progressive,
    Interleaved,
    Mixed,
    Fields,
}

/// GStreamer video alignment (`GstVideoAlignment`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GstVideoAlignment {
    pub padding_top: u32,
    pub padding_bottom: u32,
    pub padding_left: u32,
    pub padding_right: u32,
    pub stride_align: [u32; 4],
}

impl GstVideoAlignment {
    /// Mirrors `gst_video_alignment_reset`.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// GStreamer negotiated video stream metadata (`GstVideoInfo`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstVideoInfo {
    pub width: u32,
    pub height: u32,
    pub chroma: VlcFourcc,
    pub fps_n: u32,
    pub fps_d: u32,
    pub par_n: u32,
    pub par_d: u32,
    pub interlace_mode: GstVideoInterlaceMode,
    pub strides: Vec<usize>,
    pub offsets: Vec<usize>,
    pub size: usize,
}

impl Default for GstVideoInfo {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            chroma: VLC_CODEC_I420,
            fps_n: 0,
            fps_d: 1,
            par_n: 1,
            par_d: 1,
            interlace_mode: GstVideoInterlaceMode::Progressive,
            strides: Vec::new(),
            offsets: Vec::new(),
            size: 0,
        }
    }
}

impl GstVideoInfo {
    /// Parses `GstVideoInfo` from `video/x-raw` caps (`gst_video_info_from_caps`).
    pub fn from_caps(caps: &GstCaps) -> Option<Self> {
        let st = caps.structures.first()?;
        if st.name != "video/x-raw" {
            return None;
        }
        let width = match st.get("width") {
            Some(GstFieldValue::Int(w)) if *w > 0 => *w as u32,
            _ => return None,
        };
        let height = match st.get("height") {
            Some(GstFieldValue::Int(h)) if *h > 0 => *h as u32,
            _ => return None,
        };
        let chroma = match st.get("format") {
            Some(GstFieldValue::String(s)) => gst_vlc_to_map_format(s),
            _ => VLC_CODEC_I420,
        };
        let (fps_n, fps_d) = match st.get("framerate") {
            Some(GstFieldValue::Fraction { num, den }) if *num >= 0 && *den > 0 => {
                (*num as u32, *den as u32)
            }
            _ => (0, 1),
        };
        let (par_n, par_d) = match st.get("pixel-aspect-ratio") {
            Some(GstFieldValue::Fraction { num, den }) if *num > 0 && *den > 0 => {
                (*num as u32, *den as u32)
            }
            _ => (1, 1),
        };
        let interlace_mode = match st.get("interlace-mode") {
            Some(GstFieldValue::String(m)) if m == "interleaved" => {
                GstVideoInterlaceMode::Interleaved
            }
            Some(GstFieldValue::String(m)) if m == "mixed" => GstVideoInterlaceMode::Mixed,
            Some(GstFieldValue::String(m)) if m == "fields" => GstVideoInterlaceMode::Fields,
            _ => GstVideoInterlaceMode::Progressive,
        };

        let (strides, offsets, size) = if chroma == VLC_CODEC_NV12 {
            let y_stride = width as usize;
            let y_size = y_stride * height as usize;
            let uv_size = y_stride * (height as usize).div_ceil(2);
            (vec![y_stride, y_stride], vec![0, y_size], y_size + uv_size)
        } else {
            let y_stride = width as usize;
            let uv_stride = (width as usize).div_ceil(2);
            let y_size = y_stride * height as usize;
            let uv_size = uv_stride * (height as usize).div_ceil(2);
            (
                vec![y_stride, uv_stride, uv_stride],
                vec![0, y_size, y_size + uv_size],
                y_size + uv_size * 2,
            )
        };

        Some(Self {
            width,
            height,
            chroma,
            fps_n,
            fps_d,
            par_n,
            par_d,
            interlace_mode,
            strides,
            offsets,
            size,
        })
    }
}

/// Maps a GStreamer raw video format string to a VLC FourCC (`gst_vlc_to_map_format`).
pub fn gst_vlc_to_map_format(fourcc: &str) -> VlcFourcc {
    match fourcc {
        "NV12" => VLC_CODEC_NV12,
        "I420" => VLC_CODEC_I420,
        _ if fourcc.len() == 4 => {
            let b = fourcc.as_bytes();
            VlcFourcc::from_bytes([b[0], b[1], b[2], b[3]])
        }
        _ => VLC_CODEC_I420,
    }
}

/// VLC picture buffer (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub planes: Vec<Vec<u8>>,
    pub date: VlcTick,
    pub progressive: bool,
    pub context: Option<GstMemPicContext>,
}

impl Picture {
    /// Allocates a new picture for `fmt`.
    pub fn new_from_format(fmt: &VideoFormat) -> Self {
        let w = fmt.width as usize;
        let h = fmt.height as usize;
        let planes = if fmt.chroma == VLC_CODEC_NV12 || fmt.chroma == VLC_CODEC_GST_MEM_OPAQUE {
            vec![vec![0u8; w * h], vec![0u8; w * h.div_ceil(2)]]
        } else {
            let cw = w.div_ceil(2);
            let ch = h.div_ceil(2);
            vec![vec![0u8; w * h], vec![0u8; cw * ch], vec![0u8; cw * ch]]
        };
        Self {
            chroma: fmt.chroma,
            width: fmt.width,
            height: fmt.height,
            planes,
            date: VLC_TICK_INVALID,
            progressive: true,
            context: None,
        }
    }
}

/// Backing memory variant carried by a `GstBuffer`.
#[derive(Debug, Clone, PartialEq)]
pub enum GstMemory {
    System(Vec<u8>),
    VlcPicturePlane(Arc<Picture>),
    DmaBuf { handle: u64, data: Vec<u8> },
}

/// GStreamer buffer (`GstBuffer`).
#[derive(Debug, Clone, PartialEq)]
pub struct GstBuffer {
    pub memory: Vec<GstMemory>,
    pub pts: u64,
    pub dts: u64,
    pub duration: u64,
    pub readonly: bool,
}

impl GstBuffer {
    /// Wraps input bytes into a read-only `GstBuffer` (`gst_buffer_new_wrapped_full`).
    pub fn new_wrapped(data: Vec<u8>, readonly: bool) -> Self {
        Self {
            memory: vec![GstMemory::System(data)],
            pts: GST_CLOCK_TIME_NONE,
            dts: GST_CLOCK_TIME_NONE,
            duration: GST_CLOCK_TIME_NONE,
            readonly,
        }
    }

    /// Returns true if `pts` is valid (`GST_BUFFER_PTS_IS_VALID`).
    pub fn pts_is_valid(&self) -> bool {
        self.pts != GST_CLOCK_TIME_NONE
    }

    /// Peeks the first memory block (`gst_buffer_peek_memory(buf, 0)`).
    pub fn peek_memory(&self) -> Option<&GstMemory> {
        self.memory.first()
    }
}

/// Picture context holding a DMABuf-backed GStreamer buffer (`struct gst_mem_pic_context`).
#[derive(Debug, Clone, PartialEq)]
pub struct GstMemPicContext {
    pub vctx: Arc<VlcVideoContext>,
    pub buffer: Arc<GstBuffer>,
    pub vinfo: GstVideoInfo,
}

impl GstMemPicContext {
    /// Mirrors `gst_mem_pic_context_Copy`.
    pub fn copy_context(&self) -> Self {
        Self {
            vctx: Arc::clone(&self.vctx),
            buffer: Arc::clone(&self.buffer),
            vinfo: self.vinfo.clone(),
        }
    }
}

/// Exact 128-bit `gst_util_uint64_scale(val, num, den)` equivalent.
pub fn gst_util_uint64_scale(val: u64, num: u64, den: u64) -> u64 {
    if den == 0 {
        return 0;
    }
    ((val as u128 * num as u128) / den as u128) as u64
}

/// Converts a VLC microsecond tick to a GStreamer nanosecond timestamp.
pub fn vlc_tick_to_gst_ns(tick: VlcTick) -> u64 {
    if tick == VLC_TICK_INVALID || tick < 0 {
        GST_CLOCK_TIME_NONE
    } else {
        gst_util_uint64_scale(tick as u64, GST_SECOND, GST_MSECOND)
    }
}

/// Converts a GStreamer nanosecond timestamp to a VLC tick.
pub fn gst_ns_to_vlc_tick(ns: u64) -> VlcTick {
    if ns == GST_CLOCK_TIME_NONE {
        VLC_TICK_INVALID
    } else {
        gst_util_uint64_scale(ns, GST_MSECOND, GST_SECOND) as VlcTick
    }
}

/// Copies pixels from a mapped `GstBuffer` frame into a VLC [`Picture`] (`gst_CopyPicture`).
pub fn gst_copy_picture(pic: &mut Picture, vinfo: &GstVideoInfo, buf: &GstBuffer) -> VlcResult<()> {
    let raw = match buf.peek_memory() {
        Some(GstMemory::System(bytes)) => bytes.as_slice(),
        Some(GstMemory::DmaBuf { data, .. }) => data.as_slice(),
        Some(GstMemory::VlcPicturePlane(src_pic)) => {
            pic.planes = src_pic.planes.clone();
            return Ok(());
        }
        None => return Err(VlcError::InvalidArg("empty GstBuffer".into())),
    };

    if vinfo.offsets.is_empty() {
        if let Some(plane0) = pic.planes.first_mut() {
            let copy_len = plane0.len().min(raw.len());
            plane0[..copy_len].copy_from_slice(&raw[..copy_len]);
        }
        return Ok(());
    }

    for (idx, plane) in pic.planes.iter_mut().enumerate() {
        let offset = *vinfo.offsets.get(idx).unwrap_or(&0);
        if offset < raw.len() {
            let avail = raw.len() - offset;
            let copy_len = plane.len().min(avail);
            plane[..copy_len].copy_from_slice(&raw[offset..offset + copy_len]);
        }
    }
    Ok(())
}

/// GStreamer pipeline state (`GstState`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum GstState {
    #[default]
    Null,
    Ready,
    Paused,
    Playing,
}

/// Result of pushing a buffer to `appsrc` (`GstFlowReturn`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum GstFlowReturn {
    Ok,
    Flushing,
    Eos,
    Error,
}

impl GstFlowReturn {
    /// Mirrors `gst_flow_get_name`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Flushing => "flushing",
            Self::Eos => "eos",
            Self::Error => "error",
        }
    }
}

/// GStreamer pad direction (`GstPadDirection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum GstPadDirection {
    Unknown,
    Src,
    Sink,
}

/// Pad link status (`GstPadLinkReturn`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum GstPadLinkReturn {
    Ok,
    WrongDirection,
    NoFormat,
    Refused,
}

/// Pad representation for `pad_added_cb` and `autoplug_query_cb`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstPad {
    pub name: String,
    pub direction: GstPadDirection,
    pub current_caps: Option<GstCaps>,
}

impl GstPad {
    /// Mirrors `gst_pad_has_current_caps`.
    pub fn has_current_caps(&self) -> bool {
        self.current_caps.is_some()
    }
}

/// Query variants handled by `autoplug_query_cb`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GstQuery {
    Caps {
        filter: Option<GstCaps>,
        result: Option<GstCaps>,
    },
    Allocation {
        caps: Option<GstCaps>,
        need_pool: bool,
        proposed: bool,
    },
    Other,
}

/// GStreamer bus message variants (`GstMessageType`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GstMessage {
    Error {
        src: String,
        message: String,
        debug: Option<String>,
    },
    Warning {
        src: String,
        message: String,
        debug: Option<String>,
    },
    Info {
        src: String,
        message: String,
        debug: Option<String>,
    },
    Eos {
        src: String,
    },
    AsyncDone {
        src: String,
    },
}

/// Bitmask constants for `gst_bus_pop_filtered` / `gst_bus_timed_pop_filtered`.
pub const GST_MESSAGE_EOS: u32 = 1 << 0;
pub const GST_MESSAGE_ERROR: u32 = 1 << 1;
pub const GST_MESSAGE_WARNING: u32 = 1 << 2;
pub const GST_MESSAGE_INFO: u32 = 1 << 3;
pub const GST_MESSAGE_ASYNC_DONE: u32 = 1 << 4;

impl GstMessage {
    /// Returns the bitmask flag corresponding to this message variant.
    pub const fn message_type_mask(&self) -> u32 {
        match self {
            Self::Eos { .. } => GST_MESSAGE_EOS,
            Self::Error { .. } => GST_MESSAGE_ERROR,
            Self::Warning { .. } => GST_MESSAGE_WARNING,
            Self::Info { .. } => GST_MESSAGE_INFO,
            Self::AsyncDone { .. } => GST_MESSAGE_ASYNC_DONE,
        }
    }
}

/// Thread-safe queue mirroring `GstAtomicQueue`.
#[derive(Debug, Default)]
pub struct GstAtomicQueue<T> {
    inner: Mutex<VecDeque<T>>,
}

impl<T> GstAtomicQueue<T> {
    /// Creates a new empty queue (`gst_atomic_queue_new`).
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(VecDeque::new()),
        }
    }

    /// Pushes an element (`gst_atomic_queue_push`).
    pub fn push(&self, item: T) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.push_back(item);
        }
    }

    /// Pops the oldest element (`gst_atomic_queue_pop`).
    pub fn pop(&self) -> Option<T> {
        self.inner.lock().ok().and_then(|mut g| g.pop_front())
    }

    /// Returns true if an element is available (`gst_atomic_queue_peek != NULL`).
    pub fn has_item(&self) -> bool {
        self.inner
            .lock()
            .map(|g| !g.is_empty())
            .unwrap_or(false)
    }

    /// Returns the current queue length (`gst_atomic_queue_length`).
    pub fn length(&self) -> usize {
        self.inner.lock().map(|g| g.len()).unwrap_or(0)
    }
}

/// Thread-safe GStreamer message bus (`GstBus`).
#[derive(Debug, Default)]
pub struct GstBus {
    messages: Mutex<VecDeque<GstMessage>>,
}

impl GstBus {
    /// Creates a new empty bus (`gst_bus_new`).
    pub fn new() -> Self {
        Self {
            messages: Mutex::new(VecDeque::new()),
        }
    }

    /// Posts a message onto the bus.
    pub fn post(&self, msg: GstMessage) {
        if let Ok(mut guard) = self.messages.lock() {
            guard.push_back(msg);
        }
    }

    /// Pops the first message matching `mask` (`gst_bus_pop_filtered`).
    pub fn pop_filtered(&self, mask: u32) -> Option<GstMessage> {
        let mut guard = self.messages.lock().ok()?;
        let pos = guard
            .iter()
            .position(|m| (m.message_type_mask() & mask) != 0)?;
        guard.remove(pos)
    }

    /// Polls for a message matching `mask` up to `timeout_ns` (`gst_bus_timed_pop_filtered`).
    pub fn timed_pop_filtered(&self, timeout_ns: u64, mask: u32) -> Option<GstMessage> {
        if let Some(msg) = self.pop_filtered(mask) {
            return Some(msg);
        }
        if timeout_ns == 0 {
            return None;
        }
        let deadline = Instant::now() + Duration::from_nanos(timeout_ns);
        while Instant::now() < deadline {
            if let Some(msg) = self.pop_filtered(mask) {
                return Some(msg);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        self.pop_filtered(mask)
    }
}

/// Element factory metadata used for decoder discovery (`GstElementFactory`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GstElementFactory {
    pub name: String,
    pub rank: i32,
    pub is_decoder: bool,
    pub is_video_decoder: bool,
    pub sink_caps: GstCaps,
    pub src_caps: GstCaps,
}

impl GstElementFactory {
    /// Mirrors `gst_element_factory_can_sink_any_caps`.
    pub fn can_sink_any_caps(&self, caps: &GstCaps) -> bool {
        self.sink_caps.can_intersect(caps)
    }

    /// Mirrors `gst_element_factory_can_src_any_caps`.
    pub fn can_src_any_caps(&self, caps: &GstCaps) -> bool {
        self.src_caps.can_intersect(caps)
    }
}

/// Mirrors `find_decoder_func(p_factory, p_caps)`: returns `true` when `factory`
/// supports both `caps.sink_caps` and `caps.src_caps`.
pub fn find_decoder_func(factory: &GstElementFactory, caps: &SinkSrcCaps) -> bool {
    factory.can_sink_any_caps(&caps.sink_caps) && factory.can_src_any_caps(&caps.src_caps)
}

/// Mirrors `gst_plugin_feature_rank_compare_func` (descending rank order).
pub fn compare_factory_rank_desc(a: &GstElementFactory, b: &GstElementFactory) -> std::cmp::Ordering {
    b.rank.cmp(&a.rank)
}

/// Selects a matching decoder factory from `registry` with at least `min_rank`.
pub fn select_decoder_factory(
    registry: &[GstElementFactory],
    caps: &SinkSrcCaps,
    min_rank: i32,
    sort_by_rank: bool,
) -> Option<GstElementFactory> {
    let mut candidates: Vec<&GstElementFactory> = registry
        .iter()
        .filter(|f| f.is_decoder && f.rank >= min_rank)
        .collect();
    if sort_by_rank {
        candidates.sort_by(|a, b| compare_factory_rank_desc(a, b));
    }
    candidates
        .into_iter()
        .find(|f| find_decoder_func(f, caps))
        .cloned()
}

/// Static once-initialized GStreamer plugin registration state (`vlc_gst_init`).
static VLC_GST_REGISTERED: OnceLock<bool> = OnceLock::new();

/// Thread-safe one-time GStreamer initialization & `vlcvideosink` plugin registration.
pub fn vlc_gst_init() -> bool {
    *VLC_GST_REGISTERED.get_or_init(|| vlc_gst_plugin_init("vlcvideosink", GST_RANK_NONE))
}

/// Registers the static `vlcvideosink` element (`vlc_gst_plugin_init`).
pub fn vlc_gst_plugin_init(element_name: &str, rank: i32) -> bool {
    element_name == "vlcvideosink" && rank >= GST_RANK_NONE
}

/// Converts a VLC [`EsFormat`] into a GStreamer [`GstStructure`] (`vlc_to_gst_fmt`).
///
/// Returns `None` for unsupported codecs or VP8/VP9 streams carrying alpha extradata.
pub fn vlc_to_gst_fmt(fmt: &EsFormat) -> Option<GstStructure> {
    let vfmt = &fmt.video;
    let mut structure = match fmt.codec {
        c if c == VLC_CODEC_H264 => {
            let mut s = GstStructure::new_empty("video/x-h264");
            s.set("alignment", GstFieldValue::String("au".into()));
            let stream_fmt = if !fmt.extra.is_empty() {
                "avc"
            } else {
                "byte-stream"
            };
            s.set("stream-format", GstFieldValue::String(stream_fmt.into()));
            s
        }
        c if c == VLC_CODEC_HEVC => {
            let mut s = GstStructure::new_empty("video/x-h265");
            s.set("alignment", GstFieldValue::String("au".into()));
            s.set("stream-format", GstFieldValue::String("hvc1".into()));
            s
        }
        c if c == VLC_CODEC_MP4V => {
            let mut s = GstStructure::new_empty("video/mpeg");
            s.set("mpegversion", GstFieldValue::Int(4));
            s.set("systemstream", GstFieldValue::Bool(false));
            s
        }
        c if c == VLC_CODEC_VP8 => {
            if es_format_has_vpx_alpha(fmt) {
                return None;
            }
            GstStructure::new_empty("video/x-vp8")
        }
        c if c == VLC_CODEC_VP9 => {
            if es_format_has_vpx_alpha(fmt) {
                return None;
            }
            GstStructure::new_empty("video/x-vp9")
        }
        c if c == VLC_CODEC_AV1 => GstStructure::new_empty("video/x-av1"),
        c if c == VLC_CODEC_MPGV => {
            let mut s = GstStructure::new_empty("video/mpeg");
            s.set("mpegversion", GstFieldValue::Int(2));
            s.set("systemstream", GstFieldValue::Bool(false));
            s
        }
        c if c == VLC_CODEC_FLV1 => {
            let mut s = GstStructure::new_empty("video/x-flash-video");
            s.set("flvversion", GstFieldValue::Int(1));
            s
        }
        c if c == VLC_CODEC_WMV1 => {
            let mut s = GstStructure::new_empty("video/x-wmv");
            s.set("wmvversion", GstFieldValue::Int(1));
            s.set("format", GstFieldValue::String("WMV1".into()));
            s
        }
        c if c == VLC_CODEC_WMV2 => {
            let mut s = GstStructure::new_empty("video/x-wmv");
            s.set("wmvversion", GstFieldValue::Int(2));
            s.set("format", GstFieldValue::String("WMV2".into()));
            s
        }
        c if c == VLC_CODEC_WMV3 => {
            let mut s = GstStructure::new_empty("video/x-wmv");
            s.set("wmvversion", GstFieldValue::Int(3));
            s.set("format", GstFieldValue::String("WMV3".into()));
            s
        }
        c if c == VLC_CODEC_VC1 => {
            let mut s = GstStructure::new_empty("video/x-wmv");
            s.set("wmvversion", GstFieldValue::Int(3));
            s.set("format", GstFieldValue::String("WVC1".into()));
            s
        }
        _ => return None,
    };

    if vfmt.width != 0 && vfmt.height != 0 {
        structure.set("width", GstFieldValue::Int(vfmt.width as i32));
        structure.set("height", GstFieldValue::Int(vfmt.height as i32));
    }

    if vfmt.frame_rate.num != 0 && vfmt.frame_rate.den != 0 {
        structure.set(
            "framerate",
            GstFieldValue::Fraction {
                num: vfmt.frame_rate.num as i32,
                den: vfmt.frame_rate.den as i32,
            },
        );
    }

    if vfmt.sar.num != 0 && vfmt.sar.den != 0 {
        structure.set(
            "pixel-aspect-ratio",
            GstFieldValue::Fraction {
                num: vfmt.sar.num as i32,
                den: vfmt.sar.den as i32,
            },
        );
    }

    if !fmt.extra.is_empty() {
        structure.set("codec_data", GstFieldValue::Buffer(fmt.extra.clone()));
    }

    Some(structure)
}

/// Configuration options for `GstDecoder` (`use-decodebin`, `use-vlcpool`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GstDecodeConfig {
    pub use_decodebin: bool,
    pub use_vlcpool: bool,
    pub eos_timeout_ns: u64,
    pub queue_wait_step_ms: u64,
}

impl Default for GstDecodeConfig {
    fn default() -> Self {
        Self {
            use_decodebin: true,
            use_vlcpool: false,
            eos_timeout_ns: CLOSE_EOS_TIMEOUT_NS,
            queue_wait_step_ms: ENSURE_EMPTY_QUEUE_STEP_MS as u64,
        }
    }
}

/// Built-in default GStreamer element factory registry for pure-Rust simulation.
pub fn default_gst_decoder_registry() -> Vec<GstElementFactory> {
    let raw_src = GstCaps::new_empty_simple("video/x-raw");
    let make_factory = |name: &str, rank: i32, media_types: &[&str]| GstElementFactory {
        name: name.to_string(),
        rank,
        is_decoder: true,
        is_video_decoder: true,
        sink_caps: GstCaps {
            structures: media_types
                .iter()
                .map(|m| GstStructure::new_empty(*m))
                .collect(),
        },
        src_caps: raw_src.clone(),
    };
    vec![
        make_factory("avdec_h264", GST_RANK_MARGINAL, &["video/x-h264"]),
        make_factory("avdec_h265", GST_RANK_MARGINAL, &["video/x-h265"]),
        make_factory("avdec_mpeg4", GST_RANK_MARGINAL, &["video/mpeg"]),
        make_factory("vp8dec", GST_RANK_PRIMARY, &["video/x-vp8"]),
        make_factory("vp9dec", GST_RANK_PRIMARY, &["video/x-vp9"]),
        make_factory("dav1ddec", GST_RANK_PRIMARY, &["video/x-av1"]),
        make_factory("avdec_flv", GST_RANK_MARGINAL, &["video/x-flash-video"]),
        make_factory("avdec_wmv3", GST_RANK_MARGINAL, &["video/x-wmv"]),
    ]
}

/// Abstraction over the underlying GStreamer pipeline execution engine.
pub trait GstPipelineBackend {
    /// Pushes an input buffer into `appsrc` (`gst_app_src_push_buffer`).
    fn push_buffer(
        &mut self,
        buffer: GstBuffer,
        bus: &GstBus,
        queue: &GstAtomicQueue<Arc<GstBuffer>>,
    ) -> GstFlowReturn;

    /// Performs a flushing seek on the pipeline (`gst_element_seek_simple`).
    fn seek_flush(&mut self) -> bool;

    /// Sends EOS to `appsrc` (`gst_app_src_end_of_stream`).
    fn end_of_stream(&mut self, bus: &GstBus) -> GstFlowReturn;

    /// Sets the pipeline state (`gst_element_set_state`).
    fn set_state(&mut self, state: GstState) -> VlcResult<()>;
}

/// Default deterministic software pipeline backend mirroring `appsrc -> decode -> vlcvideosink`.
#[derive(Debug, Default)]
pub struct DefaultGstBackend {
    pub state: GstState,
    pub pushed_count: usize,
    pub flush_count: usize,
    pub eos_sent: bool,
}

impl GstPipelineBackend for DefaultGstBackend {
    fn push_buffer(
        &mut self,
        buffer: GstBuffer,
        bus: &GstBus,
        queue: &GstAtomicQueue<Arc<GstBuffer>>,
    ) -> GstFlowReturn {
        if self.state != GstState::Playing {
            return GstFlowReturn::Flushing;
        }
        self.pushed_count += 1;
        if self.pushed_count == 1 {
            bus.post(GstMessage::AsyncDone {
                src: "decoder".to_string(),
            });
        }
        let raw_bytes = match buffer.peek_memory() {
            Some(GstMemory::System(b)) => b.clone(),
            Some(GstMemory::DmaBuf { data, .. }) => data.clone(),
            Some(GstMemory::VlcPicturePlane(_)) => Vec::new(),
            None => Vec::new(),
        };
        let mut out_buf = GstBuffer::new_wrapped(raw_bytes, false);
        out_buf.pts = buffer.pts;
        out_buf.dts = buffer.dts;
        out_buf.duration = buffer.duration;
        queue.push(Arc::new(out_buf));
        GstFlowReturn::Ok
    }

    fn seek_flush(&mut self) -> bool {
        self.flush_count += 1;
        true
    }

    fn end_of_stream(&mut self, bus: &GstBus) -> GstFlowReturn {
        self.eos_sent = true;
        bus.post(GstMessage::Eos {
            src: "appsrc".to_string(),
        });
        GstFlowReturn::Ok
    }

    fn set_state(&mut self, state: GstState) -> VlcResult<()> {
        self.state = state;
        Ok(())
    }
}

/// Diagnostic log severity emitted by the decoder.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

/// Captured diagnostic message from `msg_Dbg` / `msg_Info` / `msg_Warn` / `msg_Err`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecoderLog {
    pub level: LogLevel,
    pub message: String,
}

/// Pure-Rust representation of `decoder_t` + `decoder_sys_t` for `gstdecode`.
pub struct GstDecoder<B: GstPipelineBackend = DefaultGstBackend> {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub config: GstDecodeConfig,
    pub selected_factory: Option<GstElementFactory>,
    pub use_decodebin: bool,
    pub use_vlcpool: bool,
    pub decodebin_linked: bool,
    pub prerolled: bool,
    pub running: bool,
    pub vinfo: GstVideoInfo,
    pub alignment: GstVideoAlignment,
    pub bus: GstBus,
    pub queue: GstAtomicQueue<Arc<GstBuffer>>,
    pub vctx: Option<Arc<VlcVideoContext>>,
    pub video_output_updated: bool,
    pub video_format_updated: bool,
    pub queued_pictures: Vec<Picture>,
    pub logs: Vec<DecoderLog>,
    pub backend: B,
}

impl GstDecoder<DefaultGstBackend> {
    /// Opens a `GstDecoder` using the default registry and software backend (`OpenDecoder`).
    pub fn open(fmt_in: EsFormat, config: GstDecodeConfig) -> VlcResult<Self> {
        Self::open_with_backend(
            fmt_in,
            config,
            &default_gst_decoder_registry(),
            DefaultGstBackend::default(),
        )
    }
}

impl<B: GstPipelineBackend> GstDecoder<B> {
    /// Opens a `GstDecoder` with a custom factory registry and backend (`OpenDecoder`).
    pub fn open_with_backend(
        fmt_in: EsFormat,
        config: GstDecodeConfig,
        registry: &[GstElementFactory],
        mut backend: B,
    ) -> VlcResult<Self> {
        if !vlc_gst_init() {
            return Err(VlcError::Generic(
                "failed to register vlcvideosink".to_string(),
            ));
        }

        let sink_structure = vlc_to_gst_fmt(&fmt_in)
            .ok_or_else(|| VlcError::Generic("unsupported input codec format".to_string()))?;

        let mut sink_caps = GstCaps::new_empty();
        sink_caps.append_structure(sink_structure);
        let src_caps = GstCaps::new_empty_simple("video/x-raw");
        let caps_pair = SinkSrcCaps {
            sink_caps,
            src_caps,
        };

        let selected_factory = select_decoder_factory(
            registry,
            &caps_pair,
            GST_RANK_MARGINAL,
            !config.use_decodebin,
        )
        .ok_or_else(|| VlcError::Unsupported("no suitable decoder found".to_string()))?;

        backend.set_state(GstState::Playing)?;

        let mut dec_device = VlcDecoderDevice::default();
        open_decoder_device(&mut dec_device)?;
        let vctx = VlcVideoContext::create(dec_device, VlcVideoContextType::GstDecode);

        let mut fmt_out = EsFormat {
            category: EsCategory::Video,
            codec: VLC_CODEC_I420,
            video: VideoFormat {
                chroma: VLC_CODEC_I420,
                width: fmt_in.video.width,
                height: fmt_in.video.height,
                frame_rate: fmt_in.video.frame_rate,
                sar: fmt_in.video.sar,
            },
            extra: Vec::new(),
            has_vpx_alpha: false,
        };
        if fmt_out.video.width == 0 {
            fmt_out.video.width = 640;
        }
        if fmt_out.video.height == 0 {
            fmt_out.video.height = 480;
        }

        let mut logs = Vec::new();
        logs.push(DecoderLog {
            level: LogLevel::Debug,
            message: format!(
                "Using decodebin? {}",
                if config.use_decodebin { "yes" } else { "no" }
            ),
        });
        logs.push(DecoderLog {
            level: LogLevel::Debug,
            message: format!(
                "Using vlc pool? {}",
                if config.use_vlcpool { "yes" } else { "no" }
            ),
        });

        let vinfo = GstVideoInfo {
            width: fmt_out.video.width,
            height: fmt_out.video.height,
            chroma: fmt_out.video.chroma,
            fps_n: fmt_out.video.frame_rate.num,
            fps_d: fmt_out.video.frame_rate.den,
            par_n: fmt_out.video.sar.num,
            par_d: fmt_out.video.sar.den,
            interlace_mode: GstVideoInterlaceMode::Progressive,
            strides: Vec::new(),
            offsets: Vec::new(),
            size: 0,
        };

        Ok(Self {
            fmt_in,
            fmt_out,
            config,
            selected_factory: Some(selected_factory),
            use_decodebin: config.use_decodebin,
            use_vlcpool: config.use_vlcpool,
            decodebin_linked: !config.use_decodebin,
            prerolled: false,
            running: true,
            vinfo,
            alignment: GstVideoAlignment::default(),
            bus: GstBus::new(),
            queue: GstAtomicQueue::new(),
            vctx: Some(vctx),
            video_output_updated: false,
            video_format_updated: false,
            queued_pictures: Vec::new(),
            logs,
            backend,
        })
    }

    fn log(&mut self, level: LogLevel, msg: impl Into<String>) {
        self.logs.push(DecoderLog {
            level,
            message: msg.into(),
        });
    }

    /// Mirrors `gst_vlc_dec_ensure_empty_queue`.
    pub fn ensure_empty_queue(&mut self) {
        self.log(LogLevel::Debug, "Ensuring the decoder queue is empty");
        let mut count = 0usize;
        while self.running && count < ENSURE_EMPTY_QUEUE_MAX_ITERS && self.queue.length() > 0 {
            if self.config.queue_wait_step_ms > 0 {
                std::thread::sleep(Duration::from_millis(self.config.queue_wait_step_ms));
            }
            count += 1;
        }
        if self.running {
            if self.queue.length() == 0 {
                self.log(LogLevel::Debug, "Ensured the decoder queue is empty");
            } else {
                self.log(LogLevel::Warn, "Timed out when ensuring an empty queue");
            }
        } else {
            self.log(
                LogLevel::Debug,
                "Ensuring empty decoder queue not required; decoder not running",
            );
        }
    }

    /// Mirrors `seek_data_cb`.
    pub fn seek_data_cb(&mut self, offset: u64) -> bool {
        self.log(LogLevel::Debug, format!("appsrc seeking to {offset}"));
        true
    }

    /// Mirrors `autoplug_query_cb` for `decodebin`.
    pub fn autoplug_query_cb(
        &mut self,
        pad: &GstPad,
        is_video_decoder: bool,
        query: &mut GstQuery,
    ) -> bool {
        if pad.direction == GstPadDirection::Src && is_video_decoder {
            match query {
                GstQuery::Caps { filter, result } => {
                    let sink_caps = GstCaps::new_empty_simple("video/x-raw");
                    if let Some(f) = filter {
                        if sink_caps.can_intersect(f) {
                            *result = Some(f.clone());
                        } else {
                            *result = Some(sink_caps);
                        }
                    } else {
                        *result = Some(sink_caps);
                    }
                    true
                }
                GstQuery::Allocation { proposed, .. } => {
                    *proposed = true;
                    true
                }
                GstQuery::Other => false,
            }
        } else {
            false
        }
    }

    /// Mirrors `pad_added_cb` for `decodebin -> vlcvideosink` linking.
    pub fn pad_added_cb(&mut self, pad: &GstPad) -> GstPadLinkReturn {
        if pad.has_current_caps() {
            self.log(LogLevel::Debug, "linking the decoder with the vsink");
            if pad.direction == GstPadDirection::Src {
                self.decodebin_linked = true;
                GstPadLinkReturn::Ok
            } else {
                self.log(LogLevel::Error, "failed to link decoder with vsink");
                GstPadLinkReturn::WrongDirection
            }
        } else {
            self.log(LogLevel::Error, "decodebin src pad has no caps");
            self.bus.post(GstMessage::Error {
                src: "decoder".to_string(),
                message: "vlc stream error".to_string(),
                debug: None,
            });
            GstPadLinkReturn::NoFormat
        }
    }

    /// Mirrors `caps_handoff_cb`: negotiates `GstVideoInfo`, drains queue, and updates vout format.
    pub fn caps_handoff_cb(&mut self, caps: &GstCaps) -> bool {
        self.log(LogLevel::Info, format!("got new caps {caps}"));
        let Some(vinfo) = GstVideoInfo::from_caps(caps) else {
            self.log(LogLevel::Error, "failed to negotiate");
            return false;
        };
        self.vinfo = vinfo;
        self.ensure_empty_queue();
        self.alignment.reset();
        self.set_vout_fmt()
    }

    /// Mirrors `gst_vlc_set_vout_fmt` updating `fmt_out` from negotiated `vinfo`.
    fn set_vout_fmt(&mut self) -> bool {
        if self.vinfo.width == 0 || self.vinfo.height == 0 {
            return false;
        }
        self.fmt_out.video.width = self.vinfo.width;
        self.fmt_out.video.height = self.vinfo.height;
        self.fmt_out.video.chroma = self.vinfo.chroma;
        self.fmt_out.codec = self.vinfo.chroma;
        if self.vinfo.fps_n != 0 && self.vinfo.fps_d != 0 {
            self.fmt_out.video.frame_rate = VlcRational::new(self.vinfo.fps_n, self.vinfo.fps_d);
        }
        if self.vinfo.par_n != 0 && self.vinfo.par_d != 0 {
            self.fmt_out.video.sar = VlcRational::new(self.vinfo.par_n, self.vinfo.par_d);
        }
        true
    }

    /// Mirrors `frame_handoff_cb`: pushes an output buffer onto the decoder queue.
    pub fn frame_handoff_cb(&self, buf: Arc<GstBuffer>) {
        self.queue.push(buf);
    }

    /// Mirrors `default_msg_handler`; returns `true` when an error message was observed.
    pub fn default_msg_handler(&mut self, msg: &GstMessage) -> bool {
        match msg {
            GstMessage::Error { src, message, .. } => {
                self.log(LogLevel::Error, format!("Error from {src}: {message}"));
                true
            }
            GstMessage::Warning { src, message, .. } => {
                self.log(LogLevel::Warn, format!("Warning from {src}: {message}"));
                false
            }
            GstMessage::Info { src, message, .. } => {
                self.log(LogLevel::Info, format!("Info from {src}: {message}"));
                false
            }
            GstMessage::Eos { .. } | GstMessage::AsyncDone { .. } => false,
        }
    }

    /// Flushes pipeline buffers and resets preroll state (`Flush`).
    pub fn flush(&mut self) {
        let ret = self.backend.seek_flush();
        self.log(LogLevel::Debug, format!("new segment event : {ret}"));
        while self.queue.pop().is_some() {}
        self.prerolled = false;
    }

    /// Decodes a single input [`VlcFrame`] (`DecodeBlock`).
    pub fn decode_block(&mut self, block: Option<VlcFrame>) -> DecoderStatus {
        let Some(block) = block else {
            return DecoderStatus::Success;
        };

        let mut pic: Option<Picture> = None;

        if (block.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
            if (block.flags & BLOCK_FLAG_DISCONTINUITY) != 0 {
                self.flush();
            }
            if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return DecoderStatus::Success;
            }
        }

        if !block.data.is_empty() {
            let mut gbuf = GstBuffer::new_wrapped(block.data, true);
            if block.dts != VLC_TICK_INVALID {
                gbuf.dts = vlc_tick_to_gst_ns(block.dts);
            }
            if block.pts == VLC_TICK_INVALID {
                gbuf.pts = gbuf.dts;
            } else {
                gbuf.pts = vlc_tick_to_gst_ns(block.pts);
            }
            if block.length != VLC_TICK_INVALID && block.length > 0 {
                gbuf.duration = vlc_tick_to_gst_ns(block.length);
            }
            if self.fmt_in.video.frame_rate.num != 0 && self.fmt_in.video.frame_rate.den != 0 {
                gbuf.duration = gst_util_uint64_scale(
                    GST_SECOND,
                    self.fmt_in.video.frame_rate.den as u64,
                    self.fmt_in.video.frame_rate.num as u64,
                );
            }

            if self
                .backend
                .push_buffer(gbuf, &self.bus, &self.queue)
                != GstFlowReturn::Ok
            {
                self.log(LogLevel::Error, "failed to push buffer");
                return DecoderStatus::Critical;
            }
        }

        let mask = GST_MESSAGE_ASYNC_DONE
            | GST_MESSAGE_ERROR
            | GST_MESSAGE_EOS
            | GST_MESSAGE_WARNING
            | GST_MESSAGE_INFO;
        if let Some(msg) = self.bus.pop_filtered(mask) {
            match msg {
                GstMessage::Eos { .. } => {
                    self.log(LogLevel::Warn, "got unexpected eos");
                }
                GstMessage::AsyncDone { .. } => {
                    self.prerolled = true;
                    self.log(LogLevel::Debug, "Pipeline is prerolled");
                }
                ref other => {
                    if self.default_msg_handler(other) {
                        return DecoderStatus::Critical;
                    }
                }
            }
        }

        if self.queue.has_item() {
            if let Some(out_buf) = self.queue.pop() {
                let mut copy_picture = true;
                match out_buf.peek_memory() {
                    Some(GstMemory::VlcPicturePlane(plane_pic)) => {
                        copy_picture = false;
                        pic = Some((**plane_pic).clone());
                    }
                    Some(GstMemory::DmaBuf { .. }) => {
                        copy_picture = false;
                        if self.fmt_out.video.chroma == VLC_CODEC_NV12 {
                            self.fmt_out.video.chroma = VLC_CODEC_GST_MEM_OPAQUE;
                            self.fmt_out.codec = VLC_CODEC_GST_MEM_OPAQUE;
                        } else if self.fmt_out.video.chroma != VLC_CODEC_GST_MEM_OPAQUE {
                            copy_picture = true;
                        }

                        if !copy_picture {
                            self.video_output_updated = true;
                            let mut new_pic = Picture::new_from_format(&self.fmt_out.video);
                            if let Some(vctx) = &self.vctx {
                                new_pic.context = Some(GstMemPicContext {
                                    vctx: Arc::clone(vctx),
                                    buffer: Arc::clone(&out_buf),
                                    vinfo: self.vinfo.clone(),
                                });
                            }
                            pic = Some(new_pic);
                        }
                    }
                    _ => {}
                }

                if copy_picture {
                    self.video_format_updated = true;
                    let mut new_pic = Picture::new_from_format(&self.fmt_out.video);
                    if gst_copy_picture(&mut new_pic, &self.vinfo, &out_buf).is_err() {
                        self.log(LogLevel::Error, "failed to map gst video frame");
                        return DecoderStatus::Critical;
                    }
                    pic = Some(new_pic);
                }

                if let Some(p) = pic.as_mut() {
                    p.progressive =
                        self.vinfo.interlace_mode == GstVideoInterlaceMode::Progressive;
                    if out_buf.pts_is_valid() {
                        p.date = gst_ns_to_vlc_tick(out_buf.pts);
                    } else {
                        self.log(LogLevel::Warn, "Gst Buffer has no timestamp");
                    }
                }
            }
        }

        if let Some(ready) = pic {
            self.queued_pictures.push(ready);
        }
        DecoderStatus::Success
    }

    /// Closes the decoder gracefully (`CloseDecoder`).
    pub fn close(&mut self) {
        let was_running = self.running;
        if was_running {
            self.running = false;
            let ret = self.backend.end_of_stream(&self.bus);
            self.log(LogLevel::Debug, format!("app src eos: {}", ret.as_str()));

            if let Some(msg) = self
                .bus
                .timed_pop_filtered(self.config.eos_timeout_ns, GST_MESSAGE_EOS | GST_MESSAGE_ERROR)
            {
                match msg {
                    GstMessage::Eos { .. } => {
                        self.log(LogLevel::Debug, "got eos");
                    }
                    ref other => {
                        if self.default_msg_handler(other) {
                            self.log(LogLevel::Error, "pipeline may not close gracefully");
                            return;
                        }
                    }
                }
            } else {
                self.log(
                    LogLevel::Warn,
                    "no message, pipeline may not close gracefully",
                );
            }
        }

        while self.queue.pop().is_some() {}

        if was_running && self.backend.set_state(GstState::Null).is_err() {
            self.log(
                LogLevel::Error,
                "failed to change the state to NULL, pipeline may not close gracefully",
            );
        }

        self.vctx = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h264_format(extra: Vec<u8>) -> EsFormat {
        EsFormat {
            category: EsCategory::Video,
            codec: VLC_CODEC_H264,
            video: VideoFormat {
                chroma: VLC_CODEC_I420,
                width: 1920,
                height: 1080,
                frame_rate: VlcRational::new(30_000, 1001),
                sar: VlcRational::new(1, 1),
            },
            extra,
            has_vpx_alpha: false,
        }
    }

    #[test]
    fn vlc_to_gst_fmt_maps_codecs_and_rejects_vpx_alpha() {
        let avc = vlc_to_gst_fmt(&h264_format(vec![1, 2, 3])).expect("h264 avc");
        assert_eq!(avc.name, "video/x-h264");
        assert_eq!(
            avc.get("stream-format"),
            Some(&GstFieldValue::String("avc".into()))
        );
        assert_eq!(avc.get("width"), Some(&GstFieldValue::Int(1920)));
        assert_eq!(
            avc.get("codec_data"),
            Some(&GstFieldValue::Buffer(vec![1, 2, 3]))
        );

        let byte_stream = vlc_to_gst_fmt(&h264_format(Vec::new())).expect("h264 byte-stream");
        assert_eq!(
            byte_stream.get("stream-format"),
            Some(&GstFieldValue::String("byte-stream".into()))
        );

        let vc1 = vlc_to_gst_fmt(&EsFormat {
            codec: VLC_CODEC_VC1,
            ..Default::default()
        })
        .expect("vc1");
        assert_eq!(vc1.name, "video/x-wmv");
        assert_eq!(vc1.get("wmvversion"), Some(&GstFieldValue::Int(3)));
        assert_eq!(vc1.get("format"), Some(&GstFieldValue::String("WVC1".into())));

        let vp9_alpha = EsFormat {
            codec: VLC_CODEC_VP9,
            has_vpx_alpha: true,
            ..Default::default()
        };
        assert!(vlc_to_gst_fmt(&vp9_alpha).is_none());

        let unknown = EsFormat {
            codec: VlcFourcc::from_bytes(*b"XXXX"),
            ..Default::default()
        };
        assert!(vlc_to_gst_fmt(&unknown).is_none());
    }

    #[test]
    fn tick_and_timestamp_scaling_roundtrips() {
        let tick = vlc_tick_from_ms(1_250);
        let ns = vlc_tick_to_gst_ns(tick);
        assert_eq!(ns, 1_250_000_000);
        assert_eq!(gst_ns_to_vlc_tick(ns), tick);
        assert_eq!(vlc_tick_to_gst_ns(VLC_TICK_INVALID), GST_CLOCK_TIME_NONE);
        assert_eq!(gst_ns_to_vlc_tick(GST_CLOCK_TIME_NONE), VLC_TICK_INVALID);
    }

    #[test]
    fn decode_block_handles_discontinuity_corrupted_and_copy_output() {
        let cfg = GstDecodeConfig {
            use_decodebin: false,
            use_vlcpool: false,
            eos_timeout_ns: 0,
            queue_wait_step_ms: 0,
        };
        let mut dec = GstDecoder::open(h264_format(vec![0x67, 0x42]), cfg).expect("open");
        assert!(dec.running);
        assert_eq!(
            dec.selected_factory.as_ref().map(|f| f.name.as_str()),
            Some("avdec_h264")
        );

        let mut frame = VlcFrame::new(vec![0x00, 0x00, 0x01, 0x65]);
        frame.pts = vlc_tick_from_ms(40);
        frame.dts = vlc_tick_from_ms(33);
        assert_eq!(dec.decode_block(Some(frame)), DecoderStatus::Success);
        assert!(dec.prerolled);
        assert_eq!(dec.queued_pictures.len(), 1);
        assert_eq!(dec.queued_pictures[0].date, vlc_tick_from_ms(40));
        assert!(dec.video_format_updated);

        let mut corrupted = VlcFrame::new(vec![0xff]);
        corrupted.flags = BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED;
        assert_eq!(dec.decode_block(Some(corrupted)), DecoderStatus::Success);
        assert!(!dec.prerolled);
        assert_eq!(dec.backend.flush_count, 1);

        dec.close();
        assert!(!dec.running);
        assert!(dec.backend.eos_sent);
        assert_eq!(dec.backend.state, GstState::Null);
    }

    #[test]
    fn dmabuf_and_plane_allocator_zero_copy_paths_work() {
        let cfg = GstDecodeConfig {
            eos_timeout_ns: 0,
            queue_wait_step_ms: 0,
            ..Default::default()
        };
        let mut dec = GstDecoder::open(h264_format(Vec::new()), cfg).expect("open");

        let mut caps = GstCaps::new_empty();
        let mut st = GstStructure::new_empty("video/x-raw");
        st.set("format", GstFieldValue::String("NV12".into()));
        st.set("width", GstFieldValue::Int(1280));
        st.set("height", GstFieldValue::Int(720));
        caps.append_structure(st);
        assert!(dec.caps_handoff_cb(&caps));
        assert_eq!(dec.fmt_out.video.chroma, VLC_CODEC_NV12);

        let dmabuf = GstBuffer {
            memory: vec![GstMemory::DmaBuf {
                handle: 42,
                data: vec![1, 2, 3, 4],
            }],
            pts: 500_000_000,
            dts: 500_000_000,
            duration: GST_CLOCK_TIME_NONE,
            readonly: true,
        };
        dec.frame_handoff_cb(Arc::new(dmabuf));
        assert_eq!(dec.decode_block(None), DecoderStatus::Success);
        // `None` means no drain; feed an empty frame to pop the queued DMABuf output.
        assert_eq!(
            dec.decode_block(Some(VlcFrame::new(Vec::new()))),
            DecoderStatus::Success
        );
        assert_eq!(dec.fmt_out.video.chroma, VLC_CODEC_GST_MEM_OPAQUE);
        assert!(dec.video_output_updated);
        let pic = dec.queued_pictures.pop().expect("dmabuf picture");
        let ctx = pic.context.expect("gst_mem_pic_context");
        let copied = ctx.copy_context();
        assert_eq!(copied.buffer.pts, 500_000_000);
        assert_eq!(pic.date, vlc_tick_from_ms(500));

        // VlcPicturePlane zero-copy path
        let plane_pic = Arc::new(Picture::new_from_format(&dec.fmt_out.video));
        let plane_buf = GstBuffer {
            memory: vec![GstMemory::VlcPicturePlane(Arc::clone(&plane_pic))],
            pts: 1_000_000_000,
            dts: 1_000_000_000,
            duration: GST_CLOCK_TIME_NONE,
            readonly: false,
        };
        dec.frame_handoff_cb(Arc::new(plane_buf));
        assert_eq!(
            dec.decode_block(Some(VlcFrame::new(Vec::new()))),
            DecoderStatus::Success
        );
        let held = dec.queued_pictures.pop().expect("plane picture");
        assert_eq!(held.date, vlc_tick_from_sec(1));
    }

    #[test]
    fn decodebin_callbacks_and_bus_error_handling() {
        let cfg = GstDecodeConfig {
            eos_timeout_ns: 0,
            queue_wait_step_ms: 0,
            ..Default::default()
        };
        let mut dec = GstDecoder::open(h264_format(Vec::new()), cfg).expect("open");

        let mut query = GstQuery::Caps {
            filter: None,
            result: None,
        };
        let src_pad = GstPad {
            name: "src".into(),
            direction: GstPadDirection::Src,
            current_caps: Some(GstCaps::new_empty_simple("video/x-raw")),
        };
        assert!(dec.autoplug_query_cb(&src_pad, true, &mut query));
        assert!(matches!(query, GstQuery::Caps { result: Some(_), .. }));
        assert_eq!(dec.pad_added_cb(&src_pad), GstPadLinkReturn::Ok);
        assert!(dec.decodebin_linked);

        let no_caps_pad = GstPad {
            name: "src".into(),
            direction: GstPadDirection::Src,
            current_caps: None,
        };
        assert_eq!(dec.pad_added_cb(&no_caps_pad), GstPadLinkReturn::NoFormat);
        assert_eq!(
            dec.decode_block(Some(VlcFrame::new(Vec::new()))),
            DecoderStatus::Critical
        );
    }
}
