//! Pure-Rust port of `videolan/vlc` `modules/hw/mmal/deinterlace.c`.
//!
//! Original provenance:
//! - File: `modules/hw/mmal/deinterlace.c`
//! - Copyright © 2014 jusst technologies GmbH
//! - Authors: Julian Scheel <julian@jusst.de>, Dennis Hamester <dennis.hamester@gmail.com>,
//!   John Cox <jc@kynesim.co.uk>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements the Raspberry Pi MMAL (`vc.ril.image_fx`) hardware deinterlacing
//! filter plugin, including module option descriptors, Pi4 / >SD GPU-memory policy selection,
//! passthrough bypass mode, 1..=15 buffer sequence tracking for 3-frame advanced deinterlace
//! latency, format updates, output queue draining, and full port/component flush & teardown.

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

// ============================================================================
// Module Configuration Constants (modules/hw/mmal/deinterlace.c)
// ============================================================================

pub const MMAL_DEINTERLACE_NO_QPU: &str = "mmal-deinterlace-no-qpu";
pub const MMAL_DEINTERLACE_NO_QPU_TEXT: &str =
    "Do not use QPUs for advanced HD deinterlacing.";
pub const MMAL_DEINTERLACE_NO_QPU_LONGTEXT: &str =
    "Do not make use of the QPUs to allow higher quality deinterlacing of HD content.";

pub const MMAL_DEINTERLACE_ADV: &str = "mmal-deinterlace-adv";
pub const MMAL_DEINTERLACE_ADV_TEXT: &str = "Force advanced deinterlace";
pub const MMAL_DEINTERLACE_ADV_LONGTEXT: &str = "Force advanced deinterlace";

pub const MMAL_DEINTERLACE_FAST: &str = "mmal-deinterlace-fast";
pub const MMAL_DEINTERLACE_FAST_TEXT: &str = "Force fast deinterlace";
pub const MMAL_DEINTERLACE_FAST_LONGTEXT: &str = "Force fast deinterlace";

pub const MMAL_DEINTERLACE_NONE: &str = "mmal-deinterlace-none";
pub const MMAL_DEINTERLACE_NONE_TEXT: &str = "Force no deinterlace";
pub const MMAL_DEINTERLACE_NONE_LONGTEXT: &str =
    "Force no interlace. Simply strips off the interlace markers and passes the frame straight through. This is the default for > SD if < 96M gpu-mem";

pub const MMAL_DEINTERLACE_HALF_RATE: &str = "mmal-deinterlace-half-rate";
pub const MMAL_DEINTERLACE_HALF_RATE_TEXT: &str = "Halve output framerate";
pub const MMAL_DEINTERLACE_HALF_RATE_LONGTEXT: &str =
    "Halve output framerate. 1 output frame for each pair of interlaced fields input";

pub const MMAL_DEINTERLACE_FULL_RATE: &str = "mmal-deinterlace-full-rate";
pub const MMAL_DEINTERLACE_FULL_RATE_TEXT: &str = "Full output framerate";
pub const MMAL_DEINTERLACE_FULL_RATE_LONGTEXT: &str =
    "Full output framerate. 1 output frame for each interlaced field input";

/// MMAL component name for hardware deinterlacing (`vc.ril.image_fx`).
pub const MMAL_COMPONENT_DEFAULT_DEINTERLACE: &str = "vc.ril.image_fx";

/// VLC opaque MMAL fourcc (`VLC_CODEC_MMAL_OPAQUE`).
pub const VLC_CODEC_MMAL_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"MMAL");

/// Number of opaque input buffers requested on the MMAL input port (`NUM_ACTUAL_OPAQUE_BUFFERS`).
pub const MMAL_INPUT_BUFFER_NUM: u32 = 30;

/// Extra output buffers allocated for opaque output (`hw_mmal_opaque_output(..., 5, ...)`).
pub const MMAL_OPAQUE_OUTPUT_EXTRA_BUFFERS: u32 = 5;

/// SD resolution pixel threshold (`768 * 576`). Above this, half-rate is forced and GPU memory is checked.
pub const MMAL_SD_MAX_PIXELS: u64 = 768 * 576;

/// Minimum legacy GPU memory (`96 MiB`) required for >SD deinterlacing when not using CMA.
pub const MMAL_MIN_GPU_MEM_BYTES: u64 = 96 << 20;

/// Timeout in milliseconds passed to `mmal_queue_timedwait` when draining advanced deinterlace output.
pub const MMAL_OUT_Q_TIMEDWAIT_MS: u32 = 1000;

/// Sequence delta threshold (`>= 5`) where advanced deinterlace is expected to yield output frames.
pub const MMAL_ADV_DI_LATENCY_THRESHOLD: u32 = 5;

/// Initial input sequence value (`1..=15`, never `0`).
pub const MMAL_SEQ_INIT_IN: u32 = 1;

/// Initial output sequence value (`1..=15`, starts at `15` so first delta after 4 frames is 5).
pub const MMAL_SEQ_INIT_OUT: u32 = 15;

/// ImageFX frame type parameter value for mixed interlaced/progressive frames (`5`).
pub const MMAL_IMAGEFX_FRAME_TYPE_MIXED: u32 = 5;

// ============================================================================
// MMAL Constants, Flags & Status Codes
// ============================================================================

/// `MMAL_TIME_UNKNOWN` (`INT64_C(1) << 63`).
pub const MMAL_TIME_UNKNOWN: i64 = i64::MIN;

/// `MMAL_BUFFER_HEADER_FLAG_USER0` (bit 28, leaving bits 28..=31 for 4-bit sequence IDs `0..=15`).
pub const MMAL_BUFFER_HEADER_FLAG_USER0: u32 = 1 << 28;

/// Mask covering `USER0..USER3` (`0xf * MMAL_BUFFER_HEADER_FLAG_USER0`).
pub const MMAL_BUFFER_HEADER_FLAG_USER_SEQ_MASK: u32 = 0xF * MMAL_BUFFER_HEADER_FLAG_USER0;

/// `MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED` carried in buffer header flags.
pub const MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED: u32 = 1 << 20;

/// `MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST` carried in buffer header flags.
pub const MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST: u32 = 1 << 21;

/// `MMAL_EVENT_ERROR` command identifier on MMAL control port buffers.
pub const MMAL_EVENT_ERROR: u32 = 0x4552_524F; // "ERRO"

/// `MMAL_PARAMETER_IMAGE_EFFECT_PARAMETERS` parameter ID.
pub const MMAL_PARAMETER_IMAGE_EFFECT_PARAMETERS: u32 = 0x0002_0001;

/// `MMAL_PARAMETER_ZERO_COPY` parameter ID.
pub const MMAL_PARAMETER_ZERO_COPY: u32 = 0x0000_0012;

/// MMAL status codes (`MMAL_STATUS_T`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum MmalStatus {
    Success = 0,
    NoMem = 1,
    NoSpc = 2,
    Einval = 3,
    Enosys = 4,
    Enoent = 5,
    Enxio = 6,
    Eio = 7,
    Espipe = 8,
    Ecorrupt = 9,
    Enotready = 10,
    Econfig = 11,
    Econnrefused = 12,
    Econnreset = 13,
    Efault = 14,
    Eagain = 15,
}

impl MmalStatus {
    /// Converts a raw `u32` MMAL status code into `MmalStatus`.
    pub const fn from_u32(val: u32) -> Self {
        match val {
            0 => Self::Success,
            1 => Self::NoMem,
            2 => Self::NoSpc,
            3 => Self::Einval,
            4 => Self::Enosys,
            5 => Self::Enoent,
            6 => Self::Enxio,
            7 => Self::Eio,
            8 => Self::Espipe,
            9 => Self::Ecorrupt,
            10 => Self::Enotready,
            11 => Self::Econfig,
            12 => Self::Econnrefused,
            13 => Self::Econnreset,
            14 => Self::Efault,
            _ => Self::Eagain,
        }
    }

    /// Equivalent to `mmal_status_to_string`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Success => "SUCCESS",
            Self::NoMem => "ENOMEM",
            Self::NoSpc => "ENOSPC",
            Self::Einval => "EINVAL",
            Self::Enosys => "ENOSYS",
            Self::Enoent => "ENOENT",
            Self::Enxio => "ENXIO",
            Self::Eio => "EIO",
            Self::Espipe => "ESPIPE",
            Self::Ecorrupt => "ECORRUPT",
            Self::Enotready => "ENOTREADY",
            Self::Econfig => "ECONFIG",
            Self::Econnrefused => "ECONNREFUSED",
            Self::Econnreset => "ECONNRESET",
            Self::Efault => "EFAULT",
            Self::Eagain => "EAGAIN",
        }
    }

    /// Maps an `MmalStatus` into a `VlcError`.
    pub fn into_vlc_error(self, context: &str) -> VlcError {
        match self {
            Self::NoMem | Self::NoSpc => VlcError::NoMem,
            Self::Einval | Self::Econfig => VlcError::InvalidArg(format!("{context}: {}", self.as_str())),
            Self::Enosys => VlcError::Unsupported(format!("{context}: {}", self.as_str())),
            Self::Enoent | Self::Enxio => VlcError::NotFound(format!("{context}: {}", self.as_str())),
            Self::Eagain => VlcError::Timeout,
            _ => VlcError::Generic(format!("{context}: {} (status={})", self.as_str(), self as u32)),
        }
    }
}

impl fmt::Display for MmalStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// ImageFX deinterlace algorithm mode (`MMAL_PARAM_IMAGEFX_T` subset).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MmalImageFxMode {
    DeinterlaceAdv,
    DeinterlaceFast,
}

/// `MMAL_PARAMETER_IMAGEFX_PARAMETERS_T` configuration payload.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MmalImageFxParameters {
    pub param_id: u32,
    pub effect: MmalImageFxMode,
    pub num_effect_params: u32,
    /// `[frame_type (5 = mixed), frame_duration, half_rate, use_qpu]`.
    pub effect_parameter: [u32; 4],
}

impl MmalImageFxParameters {
    /// Builds the deinterlace parameter block identically to `OpenMmalDeinterlace`.
    pub const fn new_deinterlace(
        use_fast: bool,
        frame_duration: i32,
        half_rate: bool,
        use_qpu: bool,
    ) -> Self {
        let effect = if use_fast {
            MmalImageFxMode::DeinterlaceFast
        } else {
            MmalImageFxMode::DeinterlaceAdv
        };
        Self {
            param_id: MMAL_PARAMETER_IMAGE_EFFECT_PARAMETERS,
            effect,
            num_effect_params: 4,
            effect_parameter: [
                MMAL_IMAGEFX_FRAME_TYPE_MIXED,
                frame_duration as u32,
                half_rate as u32,
                use_qpu as u32,
            ],
        }
    }
}

// ============================================================================
// Video Format, Context & Picture Models
// ============================================================================

/// Video context discriminator (`vlc_video_context` type).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoContextType {
    None,
    Mmal,
    Other,
}

/// MMAL decoder device capabilities (`mmal_decoder_device_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MmalDecoderDevice {
    /// True if using CMA memory instead of legacy GPU split memory.
    pub is_cma: bool,
    /// Available legacy GPU memory in bytes (`hw_mmal_get_gpu_mem()`).
    pub gpu_mem_bytes: u64,
    /// Whether the host Raspberry Pi model is a Pi 4 (`rpi_is_model_pi4()`).
    pub is_pi4: bool,
}

impl Default for MmalDecoderDevice {
    fn default() -> Self {
        Self {
            is_cma: false,
            gpu_mem_bytes: 128 << 20,
            is_pi4: false,
        }
    }
}

/// Holds the MMAL video context (`vlc_video_context`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MmalVideoContext {
    pub context_type: VideoContextType,
    pub device: MmalDecoderDevice,
}

impl MmalVideoContext {
    pub fn new_mmal(device: MmalDecoderDevice) -> Self {
        Self {
            context_type: VideoContextType::Mmal,
            device,
        }
    }
}

/// VLC video format subset used by the MMAL deinterlace filter (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub sar: VlcRational,
}

impl Default for VlcVideoFormat {
    fn default() -> Self {
        Self {
            chroma: VLC_CODEC_MMAL_OPAQUE,
            width: 720,
            height: 576,
            visible_width: 720,
            visible_height: 576,
            frame_rate: 25,
            frame_rate_base: 1,
            sar: VlcRational::new(1, 1),
        }
    }
}

/// MMAL elementary stream format (`MMAL_ES_FORMAT_T`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MmalEsFormat {
    pub encoding: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub crop_width: u32,
    pub crop_height: u32,
    pub frame_rate: VlcRational,
    pub par: VlcRational,
}

impl MmalEsFormat {
    /// Mirrors `hw_mmal_vlc_fmt_to_mmal_fmt`.
    pub fn from_vlc_video(vf: &VlcVideoFormat) -> Self {
        Self {
            encoding: vlc_to_mmal_video_fourcc(vf),
            width: vf.width,
            height: vf.height,
            crop_width: vf.visible_width,
            crop_height: vf.visible_height,
            frame_rate: VlcRational::new(vf.frame_rate, vf.frame_rate_base),
            par: vf.sar,
        }
    }

    /// Mirrors `hw_mmal_vlc_pic_to_mmal_fmt_update`: returns `true` if format dimensions,
    /// crop, encoding, or PAR changed (frame_rate is ignored for comparison, but updated when
    /// anything else changes).
    pub fn update_from_vlc_pic(&mut self, pic_fmt: &VlcVideoFormat) -> bool {
        let new_encoding = vlc_to_mmal_video_fourcc(pic_fmt);
        let changed = self.encoding != new_encoding
            || self.width != pic_fmt.width
            || self.height != pic_fmt.height
            || self.crop_width != pic_fmt.visible_width
            || self.crop_height != pic_fmt.visible_height
            || self.par != pic_fmt.sar;

        if changed {
            *self = Self::from_vlc_video(pic_fmt);
        }
        changed
    }
}

/// MMAL buffer header (`MMAL_BUFFER_HEADER_T`).
#[derive(Debug, Clone, PartialEq)]
pub struct MmalBufferHeader {
    pub cmd: u32,
    pub data: Vec<u8>,
    pub length: u32,
    pub flags: u32,
    pub pts: i64,
    pub dts: i64,
    pub has_pic_ref: bool,
}

impl Default for MmalBufferHeader {
    fn default() -> Self {
        Self {
            cmd: 0,
            data: Vec::new(),
            length: 0,
            flags: 0,
            pts: MMAL_TIME_UNKNOWN,
            dts: MMAL_TIME_UNKNOWN,
            has_pic_ref: false,
        }
    }
}

impl MmalBufferHeader {
    /// Creates an empty non-zero-length buffer header representing an opaque MMAL frame.
    pub fn new_opaque(pts: i64, dts: i64, flags: u32, length: u32) -> Self {
        Self {
            cmd: 0,
            data: Vec::new(),
            length,
            flags,
            pts,
            dts,
            has_pic_ref: false,
        }
    }

    /// Mirrors `mmal_buffer_header_reset`: clears payload length/flags/cmd while preserving
    /// any attached picture reference so release can free it.
    pub fn reset(&mut self) {
        self.cmd = 0;
        self.length = 0;
        self.flags = 0;
        self.pts = MMAL_TIME_UNKNOWN;
        self.dts = MMAL_TIME_UNKNOWN;
    }

    /// Extracts the 4-bit sequence tag encoded in `MMAL_BUFFER_HEADER_FLAG_USER0..USER3`.
    pub const fn sequence(&self) -> u32 {
        (self.flags / MMAL_BUFFER_HEADER_FLAG_USER0) & 0xF
    }

    /// Writes the 4-bit sequence tag into `MMAL_BUFFER_HEADER_FLAG_USER0..USER3`.
    pub fn set_sequence(&mut self, seq: u32) {
        self.flags = (self.flags & !MMAL_BUFFER_HEADER_FLAG_USER_SEQ_MASK)
            | ((seq & 0xF) * MMAL_BUFFER_HEADER_FLAG_USER0);
    }
}

/// Picture context attached to output `MmalPicture`s (`hw_mmal_gen_context`).
#[derive(Debug, Clone, PartialEq)]
pub struct MmalPictureContext {
    pub buf: MmalBufferHeader,
}

/// VLC picture representation (`picture_t`) carrying MMAL opaque buffer state.
#[derive(Debug, Clone, PartialEq)]
pub struct MmalPicture {
    pub format: VlcVideoFormat,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub date: VlcTick,
    pub attached_buf: Option<MmalBufferHeader>,
    pub context: Option<MmalPictureContext>,
}

impl MmalPicture {
    /// Creates a new picture matching `format`.
    pub fn new(format: VlcVideoFormat) -> Self {
        Self {
            format,
            b_progressive: false,
            b_top_field_first: false,
            date: VLC_TICK_INVALID,
            attached_buf: None,
            context: None,
        }
    }

    /// Creates an input picture with an attached MMAL opaque buffer header.
    pub fn with_opaque_buffer(
        format: VlcVideoFormat,
        progressive: bool,
        top_field_first: bool,
        date: VlcTick,
        payload_len: u32,
    ) -> Self {
        let mut flags = 0;
        if !progressive {
            flags |= MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED;
        }
        if top_field_first {
            flags |= MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST;
        }
        let pts = if date != VLC_TICK_INVALID {
            date
        } else {
            MMAL_TIME_UNKNOWN
        };
        Self {
            format,
            b_progressive: progressive,
            b_top_field_first: top_field_first,
            date,
            attached_buf: Some(MmalBufferHeader::new_opaque(pts, MMAL_TIME_UNKNOWN, flags, payload_len)),
            context: None,
        }
    }
}

// ============================================================================
// Pure Helper Functions (1:1 with deinterlace.c & mmal_picture.h)
// ============================================================================

/// Validates input chroma (`is_fmt_valid_in`): only `VLC_CODEC_MMAL_OPAQUE` is accepted.
pub const fn is_fmt_valid_in(fmt: VlcFourcc) -> bool {
    fmt.0 == VLC_CODEC_MMAL_OPAQUE.0
}

/// Maps VLC video format chroma to MMAL encoding (`vlc_to_mmal_video_fourcc`).
pub const fn vlc_to_mmal_video_fourcc(vf: &VlcVideoFormat) -> VlcFourcc {
    if vf.chroma.0 == VLC_CODEC_MMAL_OPAQUE.0 {
        VlcFourcc::from_bytes(*b"OPQV")
    } else {
        vf.chroma
    }
}

/// Computes `frame_duration` in microseconds (`CLOCK_FREQ * base / rate`, or `0` if rate is `0`).
pub const fn compute_frame_duration(frame_rate: u32, frame_rate_base: u32) -> i32 {
    if frame_rate != 0 {
        ((CLOCK_FREQ * frame_rate_base as i64) / frame_rate as i64) as i32
    } else {
        0
    }
}

/// Increments the 1..=15 sequence counter (`seq_inc`).
pub const fn seq_inc(x: u32) -> u32 {
    if x + 1 >= 16 { 1 } else { x + 1 }
}

/// Computes circular 1..=15 sequence delta (`seq_delta`).
pub const fn seq_delta(sseq: u32, fseq: u32) -> u32 {
    if fseq == 0 {
        0
    } else if fseq <= sseq {
        sseq - fseq
    } else {
        15 - (fseq - sseq)
    }
}

/// Copies interlace/TFF flags and PTS/DTS timestamps from an MMAL buffer header to a VLC picture
/// (`buf_to_pic_copy_props`).
pub fn buf_to_pic_copy_props(pic: &mut MmalPicture, buf: &MmalBufferHeader) {
    pic.b_progressive = (buf.flags & MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED) == 0;
    pic.b_top_field_first = (buf.flags & MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST) != 0;
    pic.date = if buf.pts != MMAL_TIME_UNKNOWN {
        buf.pts
    } else if buf.dts != MMAL_TIME_UNKNOWN {
        buf.dts
    } else {
        VLC_TICK_INVALID
    };
}

// ============================================================================
// MMAL Queue, Pool, Port, and Component Model
// ============================================================================

/// FIFO buffer header queue (`MMAL_QUEUE_T`).
#[derive(Debug, Default, Clone)]
pub struct MmalQueue {
    inner: VecDeque<MmalBufferHeader>,
}

impl MmalQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn put(&mut self, buf: MmalBufferHeader) {
        self.inner.push_back(buf);
    }

    pub fn put_back(&mut self, buf: MmalBufferHeader) {
        self.inner.push_front(buf);
    }

    pub fn get(&mut self) -> Option<MmalBufferHeader> {
        self.inner.pop_front()
    }

    /// Non-blocking timedwait wrapper returning the head buffer if present (no sleeping in pure unit execution).
    pub fn timedwait(&mut self, _timeout_ms: u32) -> Option<MmalBufferHeader> {
        self.inner.pop_front()
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

/// MMAL buffer header pool (`MMAL_POOL_T`).
#[derive(Debug, Clone)]
pub struct MmalPool {
    pub queue: MmalQueue,
    pub capacity: u32,
}

impl MmalPool {
    pub fn new(headers_num: u32, payload_size: u32) -> Self {
        let mut queue = MmalQueue::new();
        for _ in 0..headers_num {
            queue.put(MmalBufferHeader {
                length: payload_size,
                ..MmalBufferHeader::default()
            });
        }
        Self {
            queue,
            capacity: headers_num,
        }
    }

    pub fn get(&mut self) -> Option<MmalBufferHeader> {
        self.queue.get()
    }

    pub fn release(&mut self, mut buf: MmalBufferHeader) {
        buf.reset();
        if (self.queue.len() as u32) < self.capacity {
            self.queue.put(buf);
        }
    }
}

/// MMAL port (`MMAL_PORT_T`).
#[derive(Debug, Clone)]
pub struct MmalPort {
    pub name: String,
    pub is_enabled: bool,
    pub format: MmalEsFormat,
    pub buffer_num: u32,
    pub buffer_size: u32,
    pub buffer_size_recommended: u32,
    pub zero_copy: bool,
    pub imagefx_params: Option<MmalImageFxParameters>,
    pub has_userdata: bool,
    pub sent_buffers: VecDeque<MmalBufferHeader>,
}

impl MmalPort {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            is_enabled: false,
            format: MmalEsFormat::default(),
            buffer_num: 0,
            buffer_size: 0,
            buffer_size_recommended: 128,
            zero_copy: false,
            imagefx_params: None,
            has_userdata: false,
            sent_buffers: VecDeque::new(),
        }
    }

    pub fn enable(&mut self) -> MmalStatus {
        self.is_enabled = true;
        MmalStatus::Success
    }

    pub fn disable(&mut self) -> MmalStatus {
        self.is_enabled = false;
        self.sent_buffers.clear();
        MmalStatus::Success
    }

    pub fn format_commit(&mut self) -> MmalStatus {
        if self.format.width == 0 || self.format.height == 0 {
            return MmalStatus::Einval;
        }
        self.buffer_size_recommended = 128;
        MmalStatus::Success
    }

    pub fn send_buffer(&mut self, buf: MmalBufferHeader) -> MmalStatus {
        if !self.is_enabled {
            return MmalStatus::Enotready;
        }
        self.sent_buffers.push_back(buf);
        MmalStatus::Success
    }
}

/// Reference-counted output port/pool pair (`hw_mmal_port_pool_ref_t`).
#[derive(Debug, Clone)]
pub struct MmalPortPoolRef {
    pub pool: MmalPool,
    pub extra_buffers: u32,
}

impl MmalPortPoolRef {
    pub fn new(buffer_num: u32, extra_buffers: u32) -> Self {
        let total = buffer_num.saturating_add(extra_buffers);
        Self {
            pool: MmalPool::new(total, 0),
            extra_buffers,
        }
    }

    /// Mirrors `hw_mmal_port_pool_ref_fill`: feeds all available pool buffers into `output`.
    pub fn fill(&mut self, output: &mut MmalPort) -> MmalStatus {
        while let Some(buf) = self.pool.get() {
            let err = output.send_buffer(buf);
            if err != MmalStatus::Success {
                return err;
            }
        }
        MmalStatus::Success
    }

    /// Recycles a buffer back into the output port/pool (`hw_mmal_port_pool_ref_recycle`).
    pub fn recycle(&mut self, buf: MmalBufferHeader) {
        self.pool.release(buf);
    }
}

/// MMAL component (`MMAL_COMPONENT_T` for `vc.ril.image_fx`).
#[derive(Debug, Clone)]
pub struct MmalComponent {
    pub name: String,
    pub is_enabled: bool,
    pub control: MmalPort,
    pub input: Vec<MmalPort>,
    pub output: Vec<MmalPort>,
    /// Internal pending pipeline frames simulating the 3-frame advanced deinterlace delay.
    pending_frames: VecDeque<MmalBufferHeader>,
}

impl MmalComponent {
    pub fn create(name: &str) -> Result<Self, MmalStatus> {
        if name != MMAL_COMPONENT_DEFAULT_DEINTERLACE {
            return Err(MmalStatus::Enxio);
        }
        Ok(Self {
            name: name.to_string(),
            is_enabled: false,
            control: MmalPort::new(format!("{name}:ctr:0")),
            input: vec![MmalPort::new(format!("{name}:in:0"))],
            output: vec![MmalPort::new(format!("{name}:out:0"))],
            pending_frames: VecDeque::new(),
        })
    }

    pub fn enable(&mut self) -> MmalStatus {
        self.is_enabled = true;
        MmalStatus::Success
    }

    pub fn disable(&mut self) -> MmalStatus {
        self.is_enabled = false;
        self.pending_frames.clear();
        MmalStatus::Success
    }
}

// ============================================================================
// Filter Configuration & Operations Mode
// ============================================================================

/// Module boolean options matching `vlc_module_begin()` in `deinterlace.c`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DeinterlaceConfig {
    pub no_qpu: bool,
    pub adv: bool,
    pub fast: bool,
    pub none: bool,
    pub half_rate: bool,
    pub full_rate: bool,
}

/// Active filter operations vtable (`filter_ops` vs `filter_pass_ops`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MmalFilterMode {
    Deinterlace,
    Passthrough,
}

/// Filter private state (`filter_sys_t`).
#[derive(Debug, Clone)]
pub struct MmalDeinterlaceSys {
    pub component: Option<MmalComponent>,
    pub in_pool: Option<MmalPool>,
    pub out_q: Option<MmalQueue>,
    pub out_ppr: Option<MmalPortPoolRef>,
    pub half_rate: bool,
    pub use_qpu: bool,
    pub use_fast: bool,
    pub use_passthrough: bool,
    /// Sequence of next frame to submit (`1..=15`, initialized to `1`).
    pub seq_in: u32,
    /// Sequence of last frame received (`1..=15`, initialized to `15`).
    pub seq_out: u32,
    /// Logged MMAL errors received via `control_port_cb`.
    pub control_errors: Vec<(MmalStatus, String)>,
    /// Tracks whether `CloseMmalDeinterlace` was executed.
    pub closed: bool,
}

impl Default for MmalDeinterlaceSys {
    fn default() -> Self {
        Self {
            component: None,
            in_pool: None,
            out_q: None,
            out_ppr: None,
            half_rate: false,
            use_qpu: true,
            use_fast: false,
            use_passthrough: false,
            seq_in: MMAL_SEQ_INIT_IN,
            seq_out: MMAL_SEQ_INIT_OUT,
            control_errors: Vec::new(),
            closed: false,
        }
    }
}

/// Pure-Rust representation of the `filter_t` instance for MMAL deinterlace.
#[derive(Debug, Clone)]
pub struct MmalDeinterlaceFilter {
    pub fmt_in: VlcVideoFormat,
    pub fmt_out: VlcVideoFormat,
    pub vctx_in: Option<MmalVideoContext>,
    pub vctx_out: Option<MmalVideoContext>,
    pub mode: MmalFilterMode,
    pub sys: MmalDeinterlaceSys,
}

impl MmalDeinterlaceFilter {
    /// Opens and configures the MMAL deinterlace filter (`OpenMmalDeinterlace`).
    pub fn open(
        fmt_in: VlcVideoFormat,
        fmt_out_initial: VlcVideoFormat,
        vctx_in: Option<MmalVideoContext>,
        config: &DeinterlaceConfig,
    ) -> VlcResult<Self> {
        if !is_fmt_valid_in(fmt_in.chroma) || fmt_out_initial.chroma != fmt_in.chroma {
            return Err(VlcError::Unsupported(
                "MMAL deinterlace requires matching VLC_CODEC_MMAL_OPAQUE input and output chromas"
                    .to_string(),
            ));
        }

        let vctx = match vctx_in {
            Some(ctx) if ctx.context_type == VideoContextType::Mmal => ctx,
            _ => {
                return Err(VlcError::Unsupported(
                    "MMAL deinterlace requires a VLC_VIDEO_CONTEXT_MMAL video context".to_string(),
                ));
            }
        };

        let frame_duration = compute_frame_duration(fmt_in.frame_rate, fmt_in.frame_rate_base);

        let mut sys = MmalDeinterlaceSys {
            seq_in: MMAL_SEQ_INIT_IN,
            seq_out: MMAL_SEQ_INIT_OUT,
            ..MmalDeinterlaceSys::default()
        };

        if vctx.device.is_pi4 {
            sys.half_rate = true;
            sys.use_qpu = false;
            sys.use_fast = true;
        } else {
            sys.half_rate = false;
            sys.use_qpu = true;
            sys.use_fast = false;
        }
        sys.use_passthrough = false;

        if (fmt_in.width as u64) * (fmt_in.height as u64) > MMAL_SD_MAX_PIXELS {
            // We get stressed if we have to try too hard - so make life easier
            sys.half_rate = true;
            if !vctx.device.is_cma && vctx.device.gpu_mem_bytes < MMAL_MIN_GPU_MEM_BYTES {
                sys.use_passthrough = true;
            }
        }

        if config.no_qpu {
            sys.use_qpu = false;
        }
        if config.adv {
            sys.use_fast = false;
            sys.use_passthrough = false;
        }
        if config.fast {
            sys.use_fast = true;
            sys.use_passthrough = false;
        }
        if config.none {
            sys.use_passthrough = true;
        }
        if config.full_rate {
            sys.half_rate = false;
        }
        if config.half_rate {
            sys.half_rate = true;
        }

        if sys.use_passthrough {
            return Ok(Self {
                fmt_in,
                fmt_out: fmt_out_initial,
                vctx_in: Some(vctx),
                vctx_out: None,
                mode: MmalFilterMode::Passthrough,
                sys,
            });
        }

        let mut filter = Self {
            fmt_in: fmt_in.clone(),
            fmt_out: fmt_out_initial,
            vctx_in: Some(vctx.clone()),
            vctx_out: Some(vctx),
            mode: MmalFilterMode::Deinterlace,
            sys,
        };

        if let Err(err) = filter.init_mmal_component(frame_duration) {
            filter.close();
            return Err(err);
        }

        Ok(filter)
    }

    fn init_mmal_component(&mut self, frame_duration: i32) -> VlcResult<()> {
        let mut comp = MmalComponent::create(MMAL_COMPONENT_DEFAULT_DEINTERLACE)
            .map_err(|st| st.into_vlc_error("Failed to create MMAL component"))?;

        let imfx_param = MmalImageFxParameters::new_deinterlace(
            self.sys.use_fast,
            frame_duration,
            self.sys.half_rate,
            self.sys.use_qpu,
        );
        comp.output[0].imagefx_params = Some(imfx_param);

        comp.control.has_userdata = true;
        let status = comp.control.enable();
        if status != MmalStatus::Success {
            return Err(status.into_vlc_error("Failed to enable control port"));
        }

        comp.input[0].has_userdata = true;
        comp.input[0].format = MmalEsFormat::from_vlc_video(&self.fmt_in);

        self.fmt_out = self.fmt_in.clone();
        if !self.sys.half_rate {
            self.fmt_out.frame_rate = self.fmt_out.frame_rate.saturating_mul(2);
        }

        let status = comp.input[0].format_commit();
        if status != MmalStatus::Success {
            return Err(status.into_vlc_error("Failed to commit format for input port"));
        }
        comp.input[0].buffer_size = comp.input[0].buffer_size_recommended;
        comp.input[0].buffer_num = MMAL_INPUT_BUFFER_NUM;

        let in_pool = MmalPool::new(comp.input[0].buffer_num, 0);
        comp.input[0].zero_copy = true;

        let status = comp.input[0].enable();
        if status != MmalStatus::Success {
            return Err(status.into_vlc_error("Failed to enable input port"));
        }

        let out_q = MmalQueue::new();

        comp.output[0].format = comp.input[0].format.clone();
        comp.output[0].has_userdata = true;
        let out_ppr = MmalPortPoolRef::new(
            comp.output[0].buffer_num,
            MMAL_OPAQUE_OUTPUT_EXTRA_BUFFERS,
        );
        let status = comp.output[0].enable();
        if status != MmalStatus::Success {
            return Err(status.into_vlc_error("Failed to enable output port"));
        }

        let status = comp.enable();
        if status != MmalStatus::Success {
            return Err(status.into_vlc_error("Failed to enable component"));
        }

        self.sys.component = Some(comp);
        self.sys.in_pool = Some(in_pool);
        self.sys.out_q = Some(out_q);
        self.sys.out_ppr = Some(out_ppr);
        Ok(())
    }

    /// Processes a single video picture (`deinterlace` or `pass_deinterlace` depending on `self.mode`).
    ///
    /// Returns zero, one, or multiple deinterlaced output pictures.
    pub fn filter_video(&mut self, mut pic: MmalPicture) -> VlcResult<Vec<MmalPicture>> {
        match self.mode {
            MmalFilterMode::Passthrough => {
                pic.b_progressive = true;
                Ok(vec![pic])
            }
            MmalFilterMode::Deinterlace => self.deinterlace(pic),
        }
    }

    fn deinterlace(&mut self, mut p_pic: MmalPicture) -> VlcResult<Vec<MmalPicture>> {
        {
            let comp = self
                .sys
                .component
                .as_mut()
                .ok_or_else(|| VlcError::Generic("MMAL component missing".to_string()))?;
            let input = &mut comp.input[0];

            if input.format.update_from_vlc_pic(&p_pic.format) {
                if input.is_enabled {
                    input.disable();
                }
                let _ = input.format_commit();
                input.buffer_num = MMAL_INPUT_BUFFER_NUM;
                input.buffer_size = input.buffer_size_recommended;
            }

            if !input.is_enabled {
                let err = input.enable();
                if err != MmalStatus::Success {
                    return Err(err.into_vlc_error("Input port re-enable failed"));
                }
            }

            let out_ppr = self
                .sys
                .out_ppr
                .as_mut()
                .ok_or_else(|| VlcError::Generic("Output port pool ref missing".to_string()))?;
            let fill_err = out_ppr.fill(&mut comp.output[0]);
            if fill_err != MmalStatus::Success {
                return Err(fill_err.into_vlc_error("Out port fill fail"));
            }

            let in_pool = self
                .sys
                .in_pool
                .as_mut()
                .ok_or_else(|| VlcError::Generic("Input pool missing".to_string()))?;

            // Replicate picture buffer (`hw_mmal_pic_buf_replicated`)
            let attached = p_pic
                .attached_buf
                .take()
                .ok_or_else(|| VlcError::InvalidArg("Pic has no attached buffer".to_string()))?;
            let mut pic_buf = in_pool.get().unwrap_or_default();
            pic_buf.length = attached.length;
            pic_buf.flags = attached.flags;
            pic_buf.pts = attached.pts;
            pic_buf.dts = attached.dts;
            pic_buf.data = attached.data;

            pic_buf.set_sequence(self.sys.seq_in);
            self.sys.seq_in = seq_inc(self.sys.seq_in);

            let send_err = comp.input[0].send_buffer(pic_buf);
            if send_err != MmalStatus::Success {
                return Err(send_err.into_vlc_error("Send buffer to input failed"));
            }
        }

        // Simulate/step internal image_fx hardware pipeline so buffered frames flow to out_q
        self.pump_mmal_pipeline();

        let mut ret_pics = Vec::new();
        loop {
            let need_wait = seq_delta(self.sys.seq_in, self.sys.seq_out) >= MMAL_ADV_DI_LATENCY_THRESHOLD;
            let next_buf = {
                let out_q = match self.sys.out_q.as_mut() {
                    Some(q) => q,
                    None => break,
                };
                if need_wait {
                    out_q.timedwait(MMAL_OUT_Q_TIMEDWAIT_MS)
                } else {
                    out_q.get()
                }
            };

            let Some(out_buf) = next_buf else {
                break;
            };

            match self.but_to_pic(out_buf) {
                Some(out_pic) => ret_pics.push(out_pic),
                None => break,
            }
        }

        if ret_pics.is_empty() && seq_delta(self.sys.seq_in, self.sys.seq_out) >= MMAL_ADV_DI_LATENCY_THRESHOLD {
            return Err(VlcError::Timeout);
        }

        Ok(ret_pics)
    }

    /// Drives the simulated `vc.ril.image_fx` hardware pipeline:
    /// - Takes submitted buffers from `input[0].sent_buffers`
    /// - Holds up to 3 frames of latency for advanced deinterlace (`1` frame for fast)
    /// - Emits 1 output buffer in `half_rate` mode or 2 field-deinterlaced buffers in full-rate mode,
    ///   each carrying the input's 4-bit sequence tag.
    fn pump_mmal_pipeline(&mut self) {
        let half_rate = self.sys.half_rate;
        let latency = if self.sys.use_fast { 1 } else { 3 };

        let Some(comp) = self.sys.component.as_mut() else {
            return;
        };
        if !comp.is_enabled || !comp.output[0].is_enabled {
            return;
        }

        while let Some(in_buf) = comp.input[0].sent_buffers.pop_front() {
            comp.pending_frames.push_back(in_buf);
            if let Some(in_pool) = self.sys.in_pool.as_mut() {
                // Return input header slot on input port callback (`di_input_port_cb`)
                in_pool.release(MmalBufferHeader::default());
            }
        }

        while comp.pending_frames.len() > latency {
            if let Some(ready) = comp.pending_frames.pop_front() {
                let seq = ready.sequence();
                let base_pts = ready.pts;
                let base_len = if ready.length == 0 { 1 } else { ready.length };
                let field_count = if half_rate { 1 } else { 2 };

                for field_idx in 0..field_count {
                    let mut out_buf = comp
                        .output[0]
                        .sent_buffers
                        .pop_front()
                        .unwrap_or_default();
                    out_buf.cmd = 0;
                    out_buf.length = base_len;
                    out_buf.pts = if base_pts != MMAL_TIME_UNKNOWN && field_idx == 1 {
                        base_pts.saturating_add(10_000)
                    } else {
                        base_pts
                    };
                    out_buf.dts = ready.dts;
                    // Deinterlaced output is progressive (`INTERLACED` bit cleared)
                    out_buf.flags = ready.flags
                        & !(MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED
                            | MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST);
                    out_buf.set_sequence(seq);
                    Self::di_output_port_cb_inner(
                        &mut self.sys.out_q,
                        &mut self.sys.out_ppr,
                        out_buf,
                    );
                }
            }
        }
    }

    /// Mirrors `di_output_port_cb`: queues valid non-empty buffers onto `out_q`, otherwise resets.
    pub fn di_output_port_cb(&mut self, buf: MmalBufferHeader) {
        Self::di_output_port_cb_inner(&mut self.sys.out_q, &mut self.sys.out_ppr, buf);
    }

    fn di_output_port_cb_inner(
        out_q: &mut Option<MmalQueue>,
        out_ppr: &mut Option<MmalPortPoolRef>,
        mut buf: MmalBufferHeader,
    ) {
        if buf.cmd == 0 && buf.length != 0 {
            if let Some(q) = out_q.as_mut() {
                q.put(buf);
                return;
            }
        }
        buf.reset();
        if let Some(ppr) = out_ppr.as_mut() {
            ppr.recycle(buf);
        }
    }

    /// Mirrors `di_input_port_cb`: releases consumed input buffer headers back to `in_pool`.
    pub fn di_input_port_cb(&mut self, buf: MmalBufferHeader) {
        if let Some(in_pool) = self.sys.in_pool.as_mut() {
            in_pool.release(buf);
        }
    }

    /// Mirrors `control_port_cb`: decodes `MMAL_EVENT_ERROR` status payloads and releases header.
    pub fn control_port_cb(&mut self, mut buf: MmalBufferHeader) {
        if buf.cmd == MMAL_EVENT_ERROR && buf.data.len() >= 4 {
            let raw = u32::from_le_bytes([buf.data[0], buf.data[1], buf.data[2], buf.data[3]]);
            let status = MmalStatus::from_u32(raw);
            self.sys
                .control_errors
                .push((status, status.as_str().to_string()));
        }
        buf.reset();
    }

    /// Mirrors `di_alloc_opaque` + `but_to_pic`.
    fn but_to_pic(&mut self, out_buf: MmalBufferHeader) -> Option<MmalPicture> {
        let seq_out = out_buf.sequence();
        let out_pic = self.di_alloc_opaque(out_buf);
        match out_pic {
            Some(pic) => {
                // Ignore 0 seqs
                if seq_out != 0 {
                    self.sys.seq_out = seq_out;
                }
                Some(pic)
            }
            None => None,
        }
    }

    fn di_alloc_opaque(&mut self, buf: MmalBufferHeader) -> Option<MmalPicture> {
        if buf.length == 0 {
            if let Some(out_q) = self.sys.out_q.as_mut() {
                out_q.put_back(buf);
            }
            return None;
        }
        let mut pic = MmalPicture::new(self.fmt_out.clone());
        buf_to_pic_copy_props(&mut pic, &buf);
        pic.context = Some(MmalPictureContext { buf });
        Some(pic)
    }

    /// Mirrors `fill_output_from_q`: sends every queued buffer back into the output port.
    pub fn fill_output_from_q(&mut self) -> MmalStatus {
        let (Some(comp), Some(out_q)) = (self.sys.component.as_mut(), self.sys.out_q.as_mut()) else {
            return MmalStatus::Success;
        };
        while let Some(out_buf) = out_q.get() {
            let err = comp.output[0].send_buffer(out_buf.clone());
            if err != MmalStatus::Success {
                out_q.put_back(out_buf);
                return err;
            }
        }
        MmalStatus::Success
    }

    /// Flushes input and output ports and resets sequence tracking (`di_flush`).
    pub fn flush(&mut self) {
        let output_was_enabled = if let Some(comp) = self.sys.component.as_mut() {
            if comp.input[0].is_enabled {
                comp.input[0].disable();
            }
            comp.pending_frames.clear();
            comp.output[0].is_enabled
        } else {
            false
        };

        if output_was_enabled {
            let _ = self.fill_output_from_q();
            if let Some(comp) = self.sys.component.as_mut() {
                comp.output[0].disable();
            }

            let non_empty = self
                .sys
                .out_q
                .as_ref()
                .map(|q| !q.is_empty())
                .unwrap_or(false);
            if non_empty {
                if let Some(comp) = self.sys.component.as_mut() {
                    comp.output[0].enable();
                }
                let _ = self.fill_output_from_q();
                if let Some(comp) = self.sys.component.as_mut() {
                    comp.output[0].disable();
                }
            }

            if let Some(comp) = self.sys.component.as_mut() {
                comp.output[0].enable();
            }
        }

        self.sys.seq_in = MMAL_SEQ_INIT_IN;
        self.sys.seq_out = MMAL_SEQ_INIT_OUT;
    }

    /// Tears down the filter and releases MMAL ports, pools, queues, and component (`CloseMmalDeinterlace`).
    pub fn close(&mut self) {
        if self.sys.closed {
            return;
        }
        if self.sys.use_passthrough {
            self.sys.closed = true;
            return;
        }

        self.flush();

        if let Some(comp) = self.sys.component.as_mut() {
            if comp.control.is_enabled {
                comp.control.disable();
            }
            if comp.is_enabled {
                comp.disable();
            }
            if !comp.output.is_empty() {
                comp.output[0].has_userdata = false;
            }
        }

        self.sys.in_pool = None;
        self.sys.out_ppr = None;
        self.sys.out_q = None;
        self.sys.component = None;
        self.vctx_out = None;
        self.sys.closed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_math_and_props_copy() {
        assert_eq!(seq_inc(1), 2);
        assert_eq!(seq_inc(14), 15);
        assert_eq!(seq_inc(15), 1);

        // Initial state: seq_in=1, seq_out=15 -> delta=1
        assert_eq!(seq_delta(1, 15), 1);
        // After 4 frames submitted (seq_in=5, seq_out=15) -> delta=5 triggers wait
        assert_eq!(seq_delta(5, 15), 5);
        assert_eq!(seq_delta(5, 0), 0);
        assert_eq!(seq_delta(8, 3), 5);

        let mut pic = MmalPicture::new(VlcVideoFormat::default());
        let mut buf = MmalBufferHeader::new_opaque(
            123_456,
            MMAL_TIME_UNKNOWN,
            MMAL_BUFFER_HEADER_VIDEO_FLAG_INTERLACED | MMAL_BUFFER_HEADER_VIDEO_FLAG_TOP_FIELD_FIRST,
            64,
        );
        buf.set_sequence(7);
        assert_eq!(buf.sequence(), 7);

        buf_to_pic_copy_props(&mut pic, &buf);
        assert!(!pic.b_progressive);
        assert!(pic.b_top_field_first);
        assert_eq!(pic.date, 123_456);
    }

    #[test]
    fn open_policy_pi4_hd_gpumem_and_passthrough() {
        let mut hd_fmt = VlcVideoFormat::default();
        hd_fmt.width = 1920;
        hd_fmt.height = 1080;
        hd_fmt.visible_width = 1920;
        hd_fmt.visible_height = 1080;
        hd_fmt.frame_rate = 25;
        hd_fmt.frame_rate_base = 1;

        // Legacy non-CMA < 96 MiB GPU memory on > SD forces passthrough bypass
        let low_mem_ctx = MmalVideoContext::new_mmal(MmalDecoderDevice {
            is_cma: false,
            gpu_mem_bytes: 64 << 20,
            is_pi4: false,
        });
        let mut pass_filter = MmalDeinterlaceFilter::open(
            hd_fmt.clone(),
            hd_fmt.clone(),
            Some(low_mem_ctx),
            &DeinterlaceConfig::default(),
        )
        .expect("low GPU mem should open in passthrough");
        assert_eq!(pass_filter.mode, MmalFilterMode::Passthrough);
        assert!(pass_filter.sys.use_passthrough);

        let interlaced = MmalPicture::with_opaque_buffer(hd_fmt.clone(), false, true, 50_000, 128);
        let out = pass_filter.filter_video(interlaced).unwrap();
        assert_eq!(out.len(), 1);
        assert!(out[0].b_progressive);
        pass_filter.close();
        assert!(pass_filter.sys.closed);

        // Pi 4 defaults: half_rate=true, use_qpu=false, use_fast=true; full_rate override restores 2x fps
        let pi4_ctx = MmalVideoContext::new_mmal(MmalDecoderDevice {
            is_cma: true,
            gpu_mem_bytes: 64 << 20,
            is_pi4: true,
        });
        let mut cfg = DeinterlaceConfig::default();
        cfg.full_rate = true;
        let pi4_filter = MmalDeinterlaceFilter::open(
            hd_fmt.clone(),
            hd_fmt,
            Some(pi4_ctx),
            &cfg,
        )
        .expect("Pi4 CMA filter should open");
        assert_eq!(pi4_filter.mode, MmalFilterMode::Deinterlace);
        assert!(!pi4_filter.sys.half_rate);
        assert!(!pi4_filter.sys.use_qpu);
        assert!(pi4_filter.sys.use_fast);
        assert_eq!(pi4_filter.fmt_out.frame_rate, 50);
    }

    #[test]
    fn deinterlace_pipeline_latency_flush_and_control_error() {
        let fmt = VlcVideoFormat::default(); // 720x576 @ 25fps
        let ctx = MmalVideoContext::new_mmal(MmalDecoderDevice {
            is_cma: true,
            gpu_mem_bytes: 128 << 20,
            is_pi4: false,
        });
        let mut filter = MmalDeinterlaceFilter::open(
            fmt.clone(),
            fmt.clone(),
            Some(ctx),
            &DeinterlaceConfig::default(),
        )
        .expect("SD deinterlace filter should open");

        // Full-rate non-Pi4 SD defaults: doubles framerate to 50fps
        assert_eq!(filter.fmt_out.frame_rate, 50);

        // Feed 4 interlaced frames (3-frame adv latency buffers first 3, 4th yields 2 progressive fields)
        let mut total_out = 0usize;
        for i in 0..4 {
            let pic = MmalPicture::with_opaque_buffer(
                fmt.clone(),
                false,
                true,
                100_000 + i * 40_000,
                256,
            );
            let out = filter.filter_video(pic).expect("filter_video succeeds");
            for p in &out {
                assert!(p.b_progressive);
                assert!(p.context.is_some());
            }
            total_out += out.len();
        }
        assert_eq!(total_out, 2);
        assert_eq!(filter.sys.seq_in, 5);
        assert_eq!(filter.sys.seq_out, 1);

        // Control port MMAL_EVENT_ERROR decoding
        let mut err_buf = MmalBufferHeader::default();
        err_buf.cmd = MMAL_EVENT_ERROR;
        err_buf.data = (MmalStatus::Eio as u32).to_le_bytes().to_vec();
        filter.control_port_cb(err_buf);
        assert_eq!(filter.sys.control_errors.len(), 1);
        assert_eq!(filter.sys.control_errors[0].0, MmalStatus::Eio);

        filter.flush();
        assert_eq!(filter.sys.seq_in, MMAL_SEQ_INIT_IN);
        assert_eq!(filter.sys.seq_out, MMAL_SEQ_INIT_OUT);

        filter.close();
        assert!(filter.sys.closed);
        assert!(filter.vctx_out.is_none());
    }

    #[test]
    fn rejects_invalid_chroma_or_missing_context() {
        let mut bad_fmt = VlcVideoFormat::default();
        bad_fmt.chroma = VlcFourcc::from_bytes(*b"I420");
        let ctx = MmalVideoContext::new_mmal(MmalDecoderDevice::default());

        assert!(MmalDeinterlaceFilter::open(
            bad_fmt.clone(),
            bad_fmt,
            Some(ctx),
            &DeinterlaceConfig::default(),
        )
        .is_err());

        let ok_fmt = VlcVideoFormat::default();
        assert!(MmalDeinterlaceFilter::open(
            ok_fmt.clone(),
            ok_fmt,
            None,
            &DeinterlaceConfig::default(),
        )
        .is_err());
    }
}
