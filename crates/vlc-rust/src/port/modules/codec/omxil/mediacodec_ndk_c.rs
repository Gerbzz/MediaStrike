//! Pure-Rust port of `videolan/vlc` `modules/codec/omxil/mediacodec_ndk.c`.
//!
//! Original C header notice:
//! `mediacodec_ndk.c: mc_api implementation using NDK`
//! Copyright © 2015 VLC authors and VideoLAN, VideoLabs
//! Licensed under LGPL-2.1-or-later (and compatible GPL-2.0-or-later redistribution).
//!
//! This module implements the VLC `mc_api` codec abstraction over Android NDK
//! `AMediaCodec` / `AMediaFormat` semantics in 100% safe pure Rust.

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, OnceLock};

use crate::prelude::*;

/// Thread name identifier from `mediacodec_ndk.c`.
pub const THREAD_NAME: &str = "mediacodec_ndk";

/// Not in NdkMedia API header, used to send config data via input buffers
/// rather than `"csd-*"` keys in `AMediaFormat`.
pub const AMEDIACODEC_FLAG_CODEC_CONFIG: u32 = 2;

/// Android NDK `AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM`.
pub const AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM: u32 = 4;

/// NDK `AMEDIA_OK` status code.
pub const AMEDIA_OK: i32 = 0;

/// NDK `AMediaCodec` dequeue status codes.
pub const AMEDIACODEC_INFO_TRY_AGAIN_LATER: isize = -1;
pub const AMEDIACODEC_INFO_OUTPUT_FORMAT_CHANGED: isize = -2;
pub const AMEDIACODEC_INFO_OUTPUT_BUFFERS_CHANGED: isize = -3;

/// `mc_api` status / info codes (`mediacodec.h`).
pub const MC_API_ERROR: i32 = -1;
pub const MC_API_INFO_TRYAGAIN: i32 = -11;
pub const MC_API_INFO_OUTPUT_FORMAT_CHANGED: i32 = -12;
pub const MC_API_INFO_OUTPUT_BUFFERS_CHANGED: i32 = -13;

/// OMX / MediaCodec shared quirk flags (`omxil_utils.h` & `mediacodec.h`).
pub const OMXCODEC_NO_QUIRKS: u32 = 0;
pub const OMXCODEC_QUIRKS_NEED_CSD: u32 = 0x1;
pub const OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING: u32 = 0x2;
pub const OMXCODEC_VIDEO_QUIRKS_SUPPORT_INTERLACED: u32 = 0x4;
pub const OMXCODEC_AUDIO_QUIRKS_NEED_CHANNELS: u32 = 0x8;

pub const MC_API_NO_QUIRKS: u32 = 0;
pub const MC_API_QUIRKS_NEED_CSD: u32 = 0x1;
pub const MC_API_VIDEO_QUIRKS_IGNORE_PADDING: u32 = 0x2;
pub const MC_API_VIDEO_QUIRKS_SUPPORT_INTERLACED: u32 = 0x4;
pub const MC_API_AUDIO_QUIRKS_NEED_CHANNELS: u32 = 0x8;

/// MediaCodec-only quirks (`mediacodec.h`).
pub const MC_API_VIDEO_QUIRKS_ADAPTIVE: u32 = 0x1000;
pub const MC_API_VIDEO_QUIRKS_IGNORE_SIZE: u32 = 0x2000;

const _: () = {
    assert!(MC_API_NO_QUIRKS == OMXCODEC_NO_QUIRKS);
    assert!(MC_API_QUIRKS_NEED_CSD == OMXCODEC_QUIRKS_NEED_CSD);
    assert!(MC_API_VIDEO_QUIRKS_IGNORE_PADDING == OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING);
    assert!(MC_API_VIDEO_QUIRKS_SUPPORT_INTERLACED == OMXCODEC_VIDEO_QUIRKS_SUPPORT_INTERLACED);
    assert!(MC_API_AUDIO_QUIRKS_NEED_CHANNELS == OMXCODEC_AUDIO_QUIRKS_NEED_CHANNELS);
};

/// Color range (`mc_media_format_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum McColorRange {
    #[default]
    Unspecified = 0x0,
    Full = 0x1,
    Limited = 0x2,
}

impl From<i32> for McColorRange {
    fn from(v: i32) -> Self {
        match v {
            0x1 => Self::Full,
            0x2 => Self::Limited,
            _ => Self::Unspecified,
        }
    }
}

/// Color standard (`mc_media_format_color_standard_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum McColorStandard {
    #[default]
    Unspecified = 0x0,
    Bt709 = 0x1,
    Bt601_625 = 0x2,
    Bt601_625Unadjusted = 0x3,
    Bt601_525 = 0x4,
    Bt601_525_240M = 0x5,
    Bt2020Nc = 0x6,
    Bt2020 = 0x7,
    Bt470M = 0x8,
    Film = 0x9,
}

impl From<i32> for McColorStandard {
    fn from(v: i32) -> Self {
        match v {
            0x1 => Self::Bt709,
            0x2 => Self::Bt601_625,
            0x3 => Self::Bt601_625Unadjusted,
            0x4 => Self::Bt601_525,
            0x5 => Self::Bt601_525_240M,
            0x6 => Self::Bt2020Nc,
            0x7 => Self::Bt2020,
            0x8 => Self::Bt470M,
            0x9 => Self::Film,
            _ => Self::Unspecified,
        }
    }
}

/// Color transfer (`mc_media_format_color_transfer_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum McColorTransfer {
    #[default]
    Unspecified = 0x0,
    Linear = 0x1,
    Srgb = 0x2,
    Bt709 = 0x3,
    Gamma22 = 0x4,
    Gamma28 = 0x5,
    St2084 = 0x6,
    Hlg = 0x7,
}

impl From<i32> for McColorTransfer {
    fn from(v: i32) -> Self {
        match v {
            0x1 => Self::Linear,
            0x2 => Self::Srgb,
            0x3 => Self::Bt709,
            0x4 => Self::Gamma22,
            0x5 => Self::Gamma28,
            0x6 => Self::St2084,
            0x7 => Self::Hlg,
            _ => Self::Unspecified,
        }
    }
}

/// Video color metadata (`mc_video_color_info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct McVideoColorInfo {
    pub range: McColorRange,
    pub standard: McColorStandard,
    pub transfer: McColorTransfer,
}

/// Rectangle returned by `AMediaFormat_getRect`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AMediaRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Value stored inside an [`AMediaFormat`] dictionary.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum AMediaFormatValue {
    Int32(i32),
    String(String),
    Rect(AMediaRect),
}

/// Safe pure-Rust representation of Android NDK `AMediaFormat`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AMediaFormat {
    entries: HashMap<String, AMediaFormatValue>,
}

impl AMediaFormat {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_int32(&mut self, name: impl Into<String>, value: i32) {
        self.entries
            .insert(name.into(), AMediaFormatValue::Int32(value));
    }

    pub fn get_int32(&self, name: &str) -> Option<i32> {
        match self.entries.get(name) {
            Some(AMediaFormatValue::Int32(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn set_string(&mut self, name: impl Into<String>, value: impl Into<String>) {
        self.entries
            .insert(name.into(), AMediaFormatValue::String(value.into()));
    }

    pub fn get_string(&self, name: &str) -> Option<&str> {
        match self.entries.get(name) {
            Some(AMediaFormatValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn set_rect(&mut self, name: impl Into<String>, rect: AMediaRect) {
        self.entries
            .insert(name.into(), AMediaFormatValue::Rect(rect));
    }

    pub fn get_rect(&self, name: &str) -> Option<AMediaRect> {
        match self.entries.get(name) {
            Some(AMediaFormatValue::Rect(r)) => Some(*r),
            _ => None,
        }
    }
}

/// Equivalent of `GetFormatInteger(AMediaFormat *, const char *)` in `mediacodec_ndk.c`.
pub fn get_format_integer(format: &AMediaFormat, name: &str) -> i32 {
    format.get_int32(name).unwrap_or(0)
}

/// Mirror of NDK `AMediaCodecBufferInfo`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AMediaCodecBufferInfo {
    pub offset: i32,
    pub size: i32,
    pub presentation_time_us: i64,
    pub flags: u32,
}

/// Resolved NDK dynamic symbols (`struct syms` in `mediacodec_ndk.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct NdkSymbols {
    /// Whether `AMediaFormat_getRect` (API 28+) is available.
    pub has_media_format_get_rect: bool,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum InitState {
    Uninitialized,
    Failed,
    Initialized(NdkSymbols),
}

static NDK_INIT_LOCK: OnceLock<Mutex<InitState>> = OnceLock::new();

fn init_lock() -> &'static Mutex<InitState> {
    NDK_INIT_LOCK.get_or_init(|| Mutex::new(InitState::Uninitialized))
}

/// One-time thread-safe initialization of NDK symbols (`InitSymbols`).
pub fn init_symbols(probe_get_rect: bool) -> Result<NdkSymbols, VlcError> {
    let mut guard = init_lock()
        .lock()
        .map_err(|_| VlcError::Generic("MediaCodec NDK init lock poisoned".to_string()))?;

    match *guard {
        InitState::Initialized(syms) => Ok(syms),
        InitState::Failed => Err(VlcError::Generic("MediaCodec NDK init failed".to_string())),
        InitState::Uninitialized => {
            let syms = NdkSymbols {
                has_media_format_get_rect: probe_get_rect,
            };
            *guard = InitState::Initialized(syms);
            Ok(syms)
        }
    }
}

/// Surface handle abstraction (`ANativeWindow *` in `mediacodec_ndk.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NativeSurfaceHandle {
    pub id: u64,
}

/// Video configuration arguments (`mc_api_args.video`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct McApiVideoArgs {
    pub surface: Option<NativeSurfaceHandle>,
    pub width: i32,
    pub height: i32,
    pub angle: i32,
    pub tunneled_playback: bool,
    pub adaptive_playback: bool,
    pub low_latency: bool,
    pub color: McVideoColorInfo,
}

/// Audio configuration arguments (`mc_api_args.audio`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct McApiAudioArgs {
    pub sample_rate: i32,
    pub channel_count: i32,
}

/// Union equivalent of `union mc_api_args`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum McApiArgs {
    Video(McApiVideoArgs),
    Audio(McApiAudioArgs),
}

/// Video output format configuration (`mc_api_out.conf.video`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct McApiVideoConf {
    pub width: u32,
    pub height: u32,
    pub stride: u32,
    pub slice_height: u32,
    pub pixel_format: i32,
    pub crop_left: i32,
    pub crop_top: i32,
    pub crop_right: i32,
    pub crop_bottom: i32,
    pub color: McVideoColorInfo,
}

/// Audio output format configuration (`mc_api_out.conf.audio`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct McApiAudioConf {
    pub channel_count: i32,
    pub channel_mask: i32,
    pub sample_rate: i32,
}

/// Decoded output buffer payload (`mc_api_out.buf`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct McApiBufferOut {
    pub index: i32,
    pub ts: VlcTick,
    pub data: Vec<u8>,
}

/// Output format configuration (`mc_api_out.conf`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum McApiConfOut {
    Video(McApiVideoConf),
    Audio(McApiAudioConf),
}

/// Payload variant of [`McApiOut`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum McApiOutKind {
    Buf(McApiBufferOut),
    Conf(McApiConfOut),
}

/// Output descriptor (`struct mc_api_out`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct McApiOut {
    pub eos: bool,
    pub kind: McApiOutKind,
}

/// Result of [`MediaCodecNdk::get_out`] mirroring `get_out` return convention (`1`, `0`, `MC_API_ERROR`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum GetOutputStatus {
    /// Output unchanged (corresponds to `0`).
    Unchanged,
    /// Valid output payload or configuration (corresponds to `1`).
    Valid(McApiOut),
}

/// Status returned by [`MediaCodecNdk::dequeue_in`] and [`MediaCodecNdk::dequeue_out`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DequeueStatus {
    BufferIndex(usize),
    TryAgain,
    OutputFormatChanged,
    OutputBuffersChanged,
}

impl DequeueStatus {
    /// Converts to the C `mc_api` integer convention (`>= 0` index or negative `MC_API_*` code).
    pub fn to_mc_code(self) -> i32 {
        match self {
            Self::BufferIndex(idx) => i32::try_from(idx).unwrap_or(MC_API_ERROR),
            Self::TryAgain => MC_API_INFO_TRYAGAIN,
            Self::OutputFormatChanged => MC_API_INFO_OUTPUT_FORMAT_CHANGED,
            Self::OutputBuffersChanged => MC_API_INFO_OUTPUT_BUFFERS_CHANGED,
        }
    }
}

/// Lifecycle state of an NDK `AMediaCodec` instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum NdkCodecState {
    Uninitialized,
    Configured,
    Executing,
    Flushed,
    Stopped,
}

/// Queued output item inside the pure-Rust NDK codec buffer model.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum NdkOutputEvent {
    Buffer {
        data: Vec<u8>,
        info: AMediaCodecBufferInfo,
    },
    FormatChanged(AMediaFormat),
    BuffersChanged,
}

/// Pure-Rust model of an `AMediaCodec` instance (`AMediaCodec` in `libmediandk.so`).
#[derive(Debug, Clone)]
pub struct NdkMediaCodec {
    pub name: String,
    pub state: NdkCodecState,
    pub configured_format: Option<AMediaFormat>,
    pub surface: Option<NativeSurfaceHandle>,
    pub output_format: AMediaFormat,
    input_buffers: Vec<Vec<u8>>,
    free_input_indices: VecDeque<usize>,
    queued_inputs: VecDeque<(usize, usize, usize, i64, u32)>,
    output_events: VecDeque<NdkOutputEvent>,
    output_buffers: Vec<Option<Vec<u8>>>,
}

impl NdkMediaCodec {
    /// Creates a new codec instance by name (`AMediaCodec_createCodecByName`).
    pub fn create_by_name(name: &str) -> Option<Self> {
        if name.is_empty() {
            return None;
        }
        Some(Self {
            name: name.to_string(),
            state: NdkCodecState::Uninitialized,
            configured_format: None,
            surface: None,
            output_format: AMediaFormat::new(),
            input_buffers: vec![vec![0u8; 4096]; 4],
            free_input_indices: VecDeque::from([0, 1, 2, 3]),
            queued_inputs: VecDeque::new(),
            output_events: VecDeque::new(),
            output_buffers: vec![None; 4],
        })
    }

    /// Configures the codec (`AMediaCodec_configure`).
    pub fn configure(
        &mut self,
        format: &AMediaFormat,
        surface: Option<NativeSurfaceHandle>,
    ) -> i32 {
        if self.state != NdkCodecState::Uninitialized && self.state != NdkCodecState::Stopped {
            return MC_API_ERROR;
        }
        if format.get_string("mime").is_none() {
            return MC_API_ERROR;
        }
        self.configured_format = Some(format.clone());
        self.output_format = format.clone();
        self.surface = surface;
        self.state = NdkCodecState::Configured;
        AMEDIA_OK
    }

    /// Starts the codec (`AMediaCodec_start`).
    pub fn start(&mut self) -> i32 {
        if self.state != NdkCodecState::Configured {
            return MC_API_ERROR;
        }
        self.state = NdkCodecState::Executing;
        AMEDIA_OK
    }

    /// Stops the codec (`AMediaCodec_stop`).
    pub fn stop(&mut self) -> i32 {
        self.state = NdkCodecState::Stopped;
        self.queued_inputs.clear();
        self.output_events.clear();
        AMEDIA_OK
    }

    /// Flushes queued input/output buffers (`AMediaCodec_flush`).
    pub fn flush(&mut self) -> i32 {
        if self.state != NdkCodecState::Executing && self.state != NdkCodecState::Flushed {
            return MC_API_ERROR;
        }
        self.queued_inputs.clear();
        self.output_events.clear();
        self.free_input_indices = (0..self.input_buffers.len()).collect();
        for slot in &mut self.output_buffers {
            *slot = None;
        }
        self.state = NdkCodecState::Flushed;
        AMEDIA_OK
    }

    /// Dequeues an available input buffer (`AMediaCodec_dequeueInputBuffer`).
    pub fn dequeue_input_buffer(&mut self, _timeout_us: VlcTick) -> isize {
        if self.state != NdkCodecState::Executing && self.state != NdkCodecState::Flushed {
            return -1000;
        }
        self.state = NdkCodecState::Executing;
        match self.free_input_indices.pop_front() {
            Some(idx) => idx as isize,
            None => AMEDIACODEC_INFO_TRY_AGAIN_LATER,
        }
    }

    /// Returns mutable access to an input buffer (`AMediaCodec_getInputBuffer`).
    pub fn get_input_buffer_mut(&mut self, index: usize) -> Option<&mut Vec<u8>> {
        self.input_buffers.get_mut(index)
    }

    /// Queues an input buffer (`AMediaCodec_queueInputBuffer`).
    pub fn queue_input_buffer(
        &mut self,
        index: usize,
        offset: usize,
        size: usize,
        presentation_time_us: i64,
        flags: u32,
    ) -> i32 {
        let Some(buf) = self.input_buffers.get(index) else {
            return MC_API_ERROR;
        };
        if offset.saturating_add(size) > buf.len() {
            return MC_API_ERROR;
        }
        let payload = buf[offset..offset + size].to_vec();
        self.queued_inputs
            .push_back((index, offset, size, presentation_time_us, flags));

        // Deterministic pure-Rust loopback behavior when codec is executing:
        // codec-config packets update state without emitting frames; EOS or normal
        // packets enqueue an output buffer unless caller injected custom events.
        if (flags & AMEDIACODEC_FLAG_CODEC_CONFIG) == 0 {
            let out_flags = flags & AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM;
            self.output_events.push_back(NdkOutputEvent::Buffer {
                data: payload,
                info: AMediaCodecBufferInfo {
                    offset: 0,
                    size: size as i32,
                    presentation_time_us,
                    flags: out_flags,
                },
            });
        }
        self.free_input_indices.push_back(index);
        AMEDIA_OK
    }

    /// Injects an output event (buffer, format change, or buffers-changed) for testing/simulation.
    pub fn push_output_event(&mut self, event: NdkOutputEvent) {
        self.output_events.push_back(event);
    }

    /// Dequeues the next output event (`AMediaCodec_dequeueOutputBuffer`).
    pub fn dequeue_output_buffer(
        &mut self,
        info: &mut AMediaCodecBufferInfo,
        _timeout_us: VlcTick,
    ) -> isize {
        if self.state != NdkCodecState::Executing && self.state != NdkCodecState::Flushed {
            return -1000;
        }
        let Some(event) = self.output_events.pop_front() else {
            return AMEDIACODEC_INFO_TRY_AGAIN_LATER;
        };
        match event {
            NdkOutputEvent::BuffersChanged => AMEDIACODEC_INFO_OUTPUT_BUFFERS_CHANGED,
            NdkOutputEvent::FormatChanged(fmt) => {
                self.output_format = fmt;
                AMEDIACODEC_INFO_OUTPUT_FORMAT_CHANGED
            }
            NdkOutputEvent::Buffer { data, info: b_info } => {
                *info = b_info;
                if let Some(slot_idx) = self.output_buffers.iter().position(|s| s.is_none()) {
                    self.output_buffers[slot_idx] = if data.is_empty()
                        && (b_info.flags & AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM) != 0
                    {
                        None
                    } else {
                        Some(data)
                    };
                    slot_idx as isize
                } else {
                    let idx = self.output_buffers.len();
                    self.output_buffers.push(Some(data));
                    idx as isize
                }
            }
        }
    }

    /// Reads an output buffer slice (`AMediaCodec_getOutputBuffer`).
    pub fn get_output_buffer(&self, index: usize) -> Option<&[u8]> {
        self.output_buffers
            .get(index)
            .and_then(|opt| opt.as_deref())
    }

    /// Returns the current output format (`AMediaCodec_getOutputFormat`).
    pub fn get_output_format(&self) -> Option<&AMediaFormat> {
        Some(&self.output_format)
    }

    /// Releases an output buffer (`AMediaCodec_releaseOutputBuffer`).
    pub fn release_output_buffer(&mut self, index: usize, _render: bool) -> i32 {
        let Some(slot) = self.output_buffers.get_mut(index) else {
            return MC_API_ERROR;
        };
        *slot = None;
        AMEDIA_OK
    }

    /// Releases an output buffer scheduled at `timestamp_ns` (`AMediaCodec_releaseOutputBufferAtTime`).
    pub fn release_output_buffer_at_time(&mut self, index: usize, _timestamp_ns: i64) -> i32 {
        self.release_output_buffer(index, true)
    }
}

/// Internal system state (`struct mc_api_sys`).
#[derive(Debug, Default)]
pub struct McApiSys {
    pub codec: Option<NdkMediaCodec>,
    pub format: Option<AMediaFormat>,
    pub info: AMediaCodecBufferInfo,
}

/// Resolved codec name and quirks returned by [`CodecResolver`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ResolvedCodec {
    pub name: String,
    pub quirks: u32,
}

/// Resolver hook mirroring `MediaCodec_GetName` + `OMXCodec_GetQuirks`.
pub trait CodecResolver {
    fn resolve(
        &self,
        category: EsCategory,
        codec: VlcFourcc,
        mime: &str,
        profile: i32,
        hardware_only: bool,
    ) -> Option<ResolvedCodec>;
}

/// Default built-in MediaCodec / OMX quirk resolver.
#[derive(Debug, Copy, Clone, Default)]
pub struct DefaultCodecResolver;

impl CodecResolver for DefaultCodecResolver {
    fn resolve(
        &self,
        category: EsCategory,
        codec: VlcFourcc,
        mime: &str,
        _profile: i32,
        hardware_only: bool,
    ) -> Option<ResolvedCodec> {
        if mime.is_empty() {
            return None;
        }
        let suffix = match mime {
            "video/avc" => "avc",
            "video/hevc" => "hevc",
            "video/mp4v-es" => "mpeg4",
            "video/x-vnd.on2.vp8" => "vp8",
            "video/x-vnd.on2.vp9" => "vp9",
            "audio/mp4a-latm" => "aac",
            "audio/mpeg" => "mp3",
            _ => return Some(ResolvedCodec {
                name: format!(
                    "{}.generic.{:08x}",
                    if hardware_only { "OMX.hw" } else { "c2.android" },
                    codec.0
                ),
                quirks: MC_API_NO_QUIRKS,
            }),
        };
        let prefix = if hardware_only { "OMX.qcom" } else { "c2.android" };
        let mut quirks = MC_API_NO_QUIRKS;
        if category == EsCategory::Audio && mime == "audio/mp4a-latm" {
            quirks |= MC_API_AUDIO_QUIRKS_NEED_CHANNELS;
        }
        if category == EsCategory::Video && mime == "video/avc" {
            quirks |= MC_API_QUIRKS_NEED_CSD;
        }
        Some(ResolvedCodec {
            name: format!("{prefix}.{suffix}.decoder"),
            quirks,
        })
    }
}

/// Pure-Rust `mc_api` state initialized by [`media_codec_ndk_init`].
#[derive(Debug)]
pub struct MediaCodecNdk {
    pub sys: McApiSys,
    pub mime: String,
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub quirks: u32,
    pub name: Option<String>,
    pub support_rotation: bool,
    pub started: bool,
    pub direct_rendering: bool,
    pub symbols: NdkSymbols,
    pub log: Vec<String>,
}

impl MediaCodecNdk {
    fn msg_err(&mut self, msg: impl Into<String>) {
        self.log.push(format!("ERR: {}", msg.into()));
    }

    fn msg_dbg(&mut self, msg: impl Into<String>) {
        self.log.push(format!("DBG: {}", msg.into()));
    }

    /// Equivalent of `Prepare(mc_api *api, int i_profile, bool b_hardware_only)`.
    pub fn prepare<R: CodecResolver>(
        &mut self,
        resolver: &R,
        profile: i32,
        hardware_only: bool,
    ) -> i32 {
        self.name = None;
        self.quirks = 0;

        let Some(resolved) =
            resolver.resolve(self.cat, self.codec, &self.mime, profile, hardware_only)
        else {
            return MC_API_ERROR;
        };

        self.quirks = resolved.quirks | MC_API_VIDEO_QUIRKS_SUPPORT_INTERLACED;
        self.name = Some(resolved.name);
        0
    }

    /// Equivalent of `ConfigureDecoder(mc_api *api, union mc_api_args *p_args)`.
    pub fn configure_decoder(&mut self, args: &McApiArgs) -> i32 {
        if self.mime.is_empty() {
            self.msg_err("missing MIME type");
            return MC_API_ERROR;
        }
        let Some(codec_name) = self.name.as_deref() else {
            self.msg_err("missing codec name (Prepare not called)");
            return MC_API_ERROR;
        };

        let Some(mut codec) = NdkMediaCodec::create_by_name(codec_name) else {
            self.msg_err(format!(
                "AMediaCodec.createCodecByName for {codec_name} failed"
            ));
            return MC_API_ERROR;
        };

        let mut format = AMediaFormat::new();
        let mut surface: Option<NativeSurfaceHandle> = None;

        match args {
            McApiArgs::Video(v) => {
                if v.low_latency {
                    format.set_int32("low-latency", 1);
                }
                format.set_int32("encoder", 0);
                format.set_string("mime", &self.mime);
                format.set_int32("max-input-size", 0);

                if self.cat == EsCategory::Video {
                    format.set_int32("width", v.width);
                    format.set_int32("height", v.height);
                    format.set_int32("rotation-degrees", v.angle);
                    format.set_int32("color-range", v.color.range as i32);
                    format.set_int32("color-standard", v.color.standard as i32);
                    format.set_int32("color-transfer", v.color.transfer as i32);

                    if let Some(surf) = &v.surface {
                        surface = Some(surf.clone());
                        if v.tunneled_playback {
                            format.set_int32("feature-tunneled-playback", 1);
                        }
                        if v.adaptive_playback {
                            format.set_int32("feature-adaptive-playback", 1);
                        }
                    }
                }
            }
            McApiArgs::Audio(a) => {
                format.set_int32("encoder", 0);
                format.set_string("mime", &self.mime);
                format.set_int32("max-input-size", 0);
                if self.cat != EsCategory::Video {
                    format.set_int32("sample-rate", a.sample_rate);
                    format.set_int32("channel-count", a.channel_count);
                }
            }
        }

        let has_surface = surface.is_some();
        if codec.configure(&format, surface) != AMEDIA_OK {
            self.msg_err("AMediaCodec.configure failed");
            self.sys.codec = Some(codec);
            self.sys.format = Some(format);
            return MC_API_ERROR;
        }

        self.sys.codec = Some(codec);
        self.sys.format = Some(format);
        self.direct_rendering = has_surface;
        0
    }

    /// Equivalent of `Start(mc_api *api)`.
    pub fn start(&mut self) -> i32 {
        let started_ok = match self.sys.codec.as_mut() {
            Some(codec) => codec.start() == AMEDIA_OK,
            None => false,
        };
        if !started_ok {
            self.msg_err("AMediaCodec.start failed");
            self.stop();
            return MC_API_ERROR;
        }
        self.started = true;
        self.msg_dbg("MediaCodec via NDK opened");
        0
    }

    /// Equivalent of `Stop(mc_api *api)`.
    pub fn stop(&mut self) -> i32 {
        self.direct_rendering = false;

        if let Some(mut codec) = self.sys.codec.take() {
            if self.started {
                codec.stop();
                self.started = false;
            }
        }
        self.sys.format = None;

        self.msg_dbg("MediaCodec via NDK closed");
        0
    }

    /// Equivalent of `Flush(mc_api *api)`.
    pub fn flush(&mut self) -> i32 {
        match self.sys.codec.as_mut() {
            Some(codec) => {
                if codec.flush() == AMEDIA_OK {
                    0
                } else {
                    MC_API_ERROR
                }
            }
            None => MC_API_ERROR,
        }
    }

    /// Equivalent of `DequeueInput(mc_api *api, vlc_tick_t i_timeout)`.
    pub fn dequeue_in(&mut self, timeout: VlcTick) -> Result<DequeueStatus, i32> {
        let Some(codec) = self.sys.codec.as_mut() else {
            self.msg_err("AMediaCodec.dequeueInputBuffer failed");
            return Err(MC_API_ERROR);
        };
        let index = codec.dequeue_input_buffer(timeout);
        if index >= 0 {
            Ok(DequeueStatus::BufferIndex(index as usize))
        } else if index == AMEDIACODEC_INFO_TRY_AGAIN_LATER {
            Ok(DequeueStatus::TryAgain)
        } else {
            self.msg_err("AMediaCodec.dequeueInputBuffer failed");
            Err(MC_API_ERROR)
        }
    }

    /// Equivalent of `QueueInput(mc_api *api, int i_index, const void *p_buf, size_t i_size, vlc_tick_t i_ts, bool b_config)`.
    ///
    /// Pass `data: None` to signal end-of-stream (`AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM`).
    pub fn queue_in(
        &mut self,
        index: i32,
        data: Option<&[u8]>,
        ts: VlcTick,
        config: bool,
    ) -> i32 {
        if index < 0 {
            return MC_API_ERROR;
        }
        let idx = index as usize;
        let flags = (if config {
            AMEDIACODEC_FLAG_CODEC_CONFIG
        } else {
            0
        }) | (if data.is_none() {
            AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM
        } else {
            0
        });

        let Some(codec) = self.sys.codec.as_mut() else {
            return MC_API_ERROR;
        };
        let Some(mc_buf) = codec.get_input_buffer_mut(idx) else {
            return MC_API_ERROR;
        };

        let copy_len = match data {
            Some(src) => {
                let len = mc_buf.len().min(src.len());
                mc_buf[..len].copy_from_slice(&src[..len]);
                len
            }
            None => 0,
        };

        if codec.queue_input_buffer(idx, 0, copy_len, ts, flags) == AMEDIA_OK {
            0
        } else {
            self.msg_err("AMediaCodec.queueInputBuffer failed");
            MC_API_ERROR
        }
    }

    /// Equivalent of `DequeueOutput(mc_api *api, vlc_tick_t i_timeout)`.
    pub fn dequeue_out(&mut self, timeout: VlcTick) -> Result<DequeueStatus, i32> {
        let Some(codec) = self.sys.codec.as_mut() else {
            return Err(MC_API_ERROR);
        };
        let index = codec.dequeue_output_buffer(&mut self.sys.info, timeout);
        if index >= 0 {
            Ok(DequeueStatus::BufferIndex(index as usize))
        } else if index == AMEDIACODEC_INFO_TRY_AGAIN_LATER {
            Ok(DequeueStatus::TryAgain)
        } else if index == AMEDIACODEC_INFO_OUTPUT_BUFFERS_CHANGED {
            Ok(DequeueStatus::OutputBuffersChanged)
        } else if index == AMEDIACODEC_INFO_OUTPUT_FORMAT_CHANGED {
            Ok(DequeueStatus::OutputFormatChanged)
        } else {
            Err(MC_API_ERROR)
        }
    }

    /// Equivalent of `GetOutput(mc_api *api, int i_index, mc_api_out *p_out)`.
    pub fn get_out(&mut self, index: i32) -> Result<GetOutputStatus, i32> {
        if index >= 0 {
            let eos = (self.sys.info.flags & AMEDIACODEC_BUFFER_FLAG_END_OF_STREAM) != 0;
            let ts = self.sys.info.presentation_time_us;

            let data = if self.direct_rendering {
                Vec::new()
            } else {
                let Some(codec) = self.sys.codec.as_ref() else {
                    return Err(MC_API_ERROR);
                };
                match codec.get_output_buffer(index as usize) {
                    None if !eos => {
                        self.msg_err("AMediaCodec.getOutputBuffer failed");
                        return Err(MC_API_ERROR);
                    }
                    None => Vec::new(),
                    Some(mc_buf) => {
                        let offset = usize::try_from(self.sys.info.offset).unwrap_or(0);
                        let size = usize::try_from(self.sys.info.size).unwrap_or(0);
                        let end = offset.saturating_add(size);
                        if end > mc_buf.len() {
                            self.msg_err("AMediaCodec.getOutputBuffer bounds exceeded");
                            return Err(MC_API_ERROR);
                        }
                        mc_buf[offset..end].to_vec()
                    }
                }
            };

            Ok(GetOutputStatus::Valid(McApiOut {
                eos,
                kind: McApiOutKind::Buf(McApiBufferOut { index, ts, data }),
            }))
        } else if index == MC_API_INFO_OUTPUT_FORMAT_CHANGED {
            let Some(codec) = self.sys.codec.as_ref() else {
                return Err(MC_API_ERROR);
            };
            let Some(format) = codec.get_output_format() else {
                return Err(MC_API_ERROR);
            };

            let conf = if self.cat == EsCategory::Video {
                let mut crop_left = get_format_integer(format, "crop-left");
                let mut crop_top = get_format_integer(format, "crop-top");
                let mut crop_right = get_format_integer(format, "crop-right");
                let mut crop_bottom = get_format_integer(format, "crop-bottom");

                if self.symbols.has_media_format_get_rect {
                    if let Some(rect) = format.get_rect("crop") {
                        crop_left = rect.left;
                        crop_top = rect.top;
                        crop_right = rect.right;
                        crop_bottom = rect.bottom;
                    }
                }

                McApiConfOut::Video(McApiVideoConf {
                    width: u32::try_from(get_format_integer(format, "width")).unwrap_or(0),
                    height: u32::try_from(get_format_integer(format, "height")).unwrap_or(0),
                    stride: u32::try_from(get_format_integer(format, "stride")).unwrap_or(0),
                    slice_height: u32::try_from(get_format_integer(format, "slice-height"))
                        .unwrap_or(0),
                    pixel_format: get_format_integer(format, "color-format"),
                    crop_left,
                    crop_top,
                    crop_right,
                    crop_bottom,
                    color: McVideoColorInfo {
                        range: McColorRange::from(get_format_integer(format, "color-range")),
                        standard: McColorStandard::from(get_format_integer(
                            format,
                            "color-standard",
                        )),
                        transfer: McColorTransfer::from(get_format_integer(
                            format,
                            "color-transfer",
                        )),
                    },
                })
            } else {
                McApiConfOut::Audio(McApiAudioConf {
                    channel_count: get_format_integer(format, "channel-count"),
                    channel_mask: get_format_integer(format, "channel-mask"),
                    sample_rate: get_format_integer(format, "sample-rate"),
                })
            };

            Ok(GetOutputStatus::Valid(McApiOut {
                eos: false,
                kind: McApiOutKind::Conf(conf),
            }))
        } else {
            Ok(GetOutputStatus::Unchanged)
        }
    }

    /// Equivalent of `ReleaseOutput(mc_api *api, int i_index, bool b_render)`.
    pub fn release_out(&mut self, index: i32, render: bool) -> i32 {
        if index < 0 {
            return MC_API_ERROR;
        }
        match self.sys.codec.as_mut() {
            Some(codec) => {
                if codec.release_output_buffer(index as usize, render) == AMEDIA_OK {
                    0
                } else {
                    MC_API_ERROR
                }
            }
            None => MC_API_ERROR,
        }
    }

    /// Equivalent of `ReleaseOutputAtTime(mc_api *api, int i_index, int64_t i_ts_ns)`.
    pub fn release_out_ts(&mut self, index: i32, ts_ns: i64) -> i32 {
        if index < 0 {
            return MC_API_ERROR;
        }
        match self.sys.codec.as_mut() {
            Some(codec) => {
                if codec.release_output_buffer_at_time(index as usize, ts_ns) == AMEDIA_OK {
                    0
                } else {
                    MC_API_ERROR
                }
            }
            None => MC_API_ERROR,
        }
    }

    /// Equivalent of `Clean(mc_api *api)`.
    pub fn clean(&mut self) {
        let _ = self.stop();
        self.name = None;
        self.sys = McApiSys::default();
    }
}

/// Entry point equivalent of `MediaCodecNdk_Init(mc_api *api)`.
pub fn media_codec_ndk_init(
    cat: EsCategory,
    codec: VlcFourcc,
    mime: impl Into<String>,
) -> Result<MediaCodecNdk, i32> {
    let symbols = init_symbols(true).map_err(|_| MC_API_ERROR)?;
    Ok(MediaCodecNdk {
        sys: McApiSys::default(),
        mime: mime.into(),
        cat,
        codec,
        quirks: MC_API_NO_QUIRKS,
        name: None,
        support_rotation: true,
        started: false,
        direct_rendering: false,
        symbols,
        log: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constants_and_quirks_sync() {
        assert_eq!(MC_API_NO_QUIRKS, OMXCODEC_NO_QUIRKS);
        assert_eq!(MC_API_QUIRKS_NEED_CSD, OMXCODEC_QUIRKS_NEED_CSD);
        assert_eq!(
            MC_API_VIDEO_QUIRKS_IGNORE_PADDING,
            OMXCODEC_VIDEO_QUIRKS_IGNORE_PADDING
        );
        assert_eq!(
            MC_API_VIDEO_QUIRKS_SUPPORT_INTERLACED,
            OMXCODEC_VIDEO_QUIRKS_SUPPORT_INTERLACED
        );
        assert_eq!(
            MC_API_AUDIO_QUIRKS_NEED_CHANNELS,
            OMXCODEC_AUDIO_QUIRKS_NEED_CHANNELS
        );
        assert_eq!(DequeueStatus::TryAgain.to_mc_code(), MC_API_INFO_TRYAGAIN);
        assert_eq!(
            DequeueStatus::OutputFormatChanged.to_mc_code(),
            MC_API_INFO_OUTPUT_FORMAT_CHANGED
        );
        assert_eq!(
            DequeueStatus::OutputBuffersChanged.to_mc_code(),
            MC_API_INFO_OUTPUT_BUFFERS_CHANGED
        );
    }

    #[test]
    fn test_configure_start_direct_rendering_and_stop() {
        let mut api = media_codec_ndk_init(
            EsCategory::Video,
            VlcFourcc::from_bytes(*b"h264"),
            "video/avc",
        )
        .expect("init");
        assert!(api.support_rotation);

        assert_eq!(api.prepare(&DefaultCodecResolver, 8, false), 0);
        assert_eq!(api.name.as_deref(), Some("c2.android.avc.decoder"));
        assert_ne!(api.quirks & MC_API_VIDEO_QUIRKS_SUPPORT_INTERLACED, 0);

        let args = McApiArgs::Video(McApiVideoArgs {
            surface: Some(NativeSurfaceHandle { id: 42 }),
            width: 1920,
            height: 1080,
            angle: 90,
            tunneled_playback: true,
            adaptive_playback: true,
            low_latency: true,
            color: McVideoColorInfo {
                range: McColorRange::Limited,
                standard: McColorStandard::Bt709,
                transfer: McColorTransfer::Bt709,
            },
        });
        assert_eq!(api.configure_decoder(&args), 0);
        assert!(api.direct_rendering);

        let fmt = api.sys.format.as_ref().expect("format");
        assert_eq!(get_format_integer(fmt, "low-latency"), 1);
        assert_eq!(get_format_integer(fmt, "width"), 1920);
        assert_eq!(get_format_integer(fmt, "rotation-degrees"), 90);
        assert_eq!(get_format_integer(fmt, "feature-tunneled-playback"), 1);
        assert_eq!(get_format_integer(fmt, "feature-adaptive-playback"), 1);

        assert_eq!(api.start(), 0);
        assert!(api.started);
        assert_eq!(api.flush(), 0);
        assert_eq!(api.stop(), 0);
        assert!(!api.started);
        assert!(!api.direct_rendering);
        api.clean();
        assert!(api.name.is_none());
    }

    #[test]
    fn test_input_output_buffer_flow_and_eos() {
        let mut api = media_codec_ndk_init(
            EsCategory::Video,
            VlcFourcc::from_bytes(*b"h264"),
            "video/avc",
        )
        .expect("init");
        assert_eq!(api.prepare(&DefaultCodecResolver, 0, true), 0);
        assert_eq!(
            api.configure_decoder(&McApiArgs::Video(McApiVideoArgs {
                width: 1280,
                height: 720,
                ..Default::default()
            })),
            0
        );
        assert!(!api.direct_rendering);
        assert_eq!(api.start(), 0);

        let idx = match api.dequeue_in(vlc_tick_from_ms(10)).expect("dequeue_in") {
            DequeueStatus::BufferIndex(i) => i as i32,
            other => panic!("unexpected status: {other:?}"),
        };
        assert_eq!(api.queue_in(idx, Some(b"SPS_PPS"), 0, true), 0);
        // Codec config packet should not produce an output frame yet.
        assert_eq!(api.dequeue_out(0).expect("dequeue_out"), DequeueStatus::TryAgain);

        let idx2 = match api.dequeue_in(0).expect("dequeue_in") {
            DequeueStatus::BufferIndex(i) => i as i32,
            other => panic!("unexpected status: {other:?}"),
        };
        assert_eq!(
            api.queue_in(idx2, Some(b"FRAME_1"), vlc_tick_from_ms(33), false),
            0
        );

        let out_idx = match api.dequeue_out(0).expect("dequeue_out") {
            DequeueStatus::BufferIndex(i) => i as i32,
            other => panic!("unexpected status: {other:?}"),
        };
        let out = api.get_out(out_idx).expect("get_out");
        assert_eq!(
            out,
            GetOutputStatus::Valid(McApiOut {
                eos: false,
                kind: McApiOutKind::Buf(McApiBufferOut {
                    index: out_idx,
                    ts: vlc_tick_from_ms(33),
                    data: b"FRAME_1".to_vec(),
                }),
            })
        );
        assert_eq!(api.release_out_ts(out_idx, 33_000_000), 0);

        // Signal EOS with None buffer.
        let eos_in = match api.dequeue_in(0).expect("dequeue_in") {
            DequeueStatus::BufferIndex(i) => i as i32,
            other => panic!("unexpected status: {other:?}"),
        };
        assert_eq!(api.queue_in(eos_in, None, vlc_tick_from_ms(66), false), 0);
        let eos_out = match api.dequeue_out(0).expect("dequeue_out") {
            DequeueStatus::BufferIndex(i) => i as i32,
            other => panic!("unexpected status: {other:?}"),
        };
        let eos_res = api.get_out(eos_out).expect("get_out eos");
        assert_eq!(
            eos_res,
            GetOutputStatus::Valid(McApiOut {
                eos: true,
                kind: McApiOutKind::Buf(McApiBufferOut {
                    index: eos_out,
                    ts: vlc_tick_from_ms(66),
                    data: Vec::new(),
                }),
            })
        );
        assert_eq!(api.release_out(eos_out, false), 0);
    }

    #[test]
    fn test_output_format_changed_video_crop_and_audio() {
        let mut video_api = media_codec_ndk_init(
            EsCategory::Video,
            VlcFourcc::from_bytes(*b"hevc"),
            "video/hevc",
        )
        .expect("init");
        assert_eq!(video_api.prepare(&DefaultCodecResolver, 0, false), 0);
        assert_eq!(
            video_api.configure_decoder(&McApiArgs::Video(McApiVideoArgs {
                width: 3840,
                height: 2160,
                ..Default::default()
            })),
            0
        );
        assert_eq!(video_api.start(), 0);

        let mut fmt = AMediaFormat::new();
        fmt.set_int32("width", 3840);
        fmt.set_int32("height", 2160);
        fmt.set_int32("stride", 3840);
        fmt.set_int32("slice-height", 2176);
        fmt.set_int32("color-format", 19);
        fmt.set_rect(
            "crop",
            AMediaRect {
                left: 0,
                top: 0,
                right: 3839,
                bottom: 2159,
            },
        );
        fmt.set_int32("color-range", McColorRange::Full as i32);
        fmt.set_int32("color-standard", McColorStandard::Bt2020Nc as i32);
        fmt.set_int32("color-transfer", McColorTransfer::St2084 as i32);

        video_api
            .sys
            .codec
            .as_mut()
            .expect("codec")
            .push_output_event(NdkOutputEvent::FormatChanged(fmt));

        assert_eq!(
            video_api.dequeue_out(0).expect("dequeue_out"),
            DequeueStatus::OutputFormatChanged
        );
        let conf_out = video_api
            .get_out(MC_API_INFO_OUTPUT_FORMAT_CHANGED)
            .expect("get_out conf");
        assert_eq!(
            conf_out,
            GetOutputStatus::Valid(McApiOut {
                eos: false,
                kind: McApiOutKind::Conf(McApiConfOut::Video(McApiVideoConf {
                    width: 3840,
                    height: 2160,
                    stride: 3840,
                    slice_height: 2176,
                    pixel_format: 19,
                    crop_left: 0,
                    crop_top: 0,
                    crop_right: 3839,
                    crop_bottom: 2159,
                    color: McVideoColorInfo {
                        range: McColorRange::Full,
                        standard: McColorStandard::Bt2020Nc,
                        transfer: McColorTransfer::St2084,
                    },
                })),
            })
        );

        let mut audio_api = media_codec_ndk_init(
            EsCategory::Audio,
            VlcFourcc::from_bytes(*b"mp4a"),
            "audio/mp4a-latm",
        )
        .expect("init");
        assert_eq!(audio_api.prepare(&DefaultCodecResolver, 0, false), 0);
        assert_ne!(audio_api.quirks & MC_API_AUDIO_QUIRKS_NEED_CHANNELS, 0);
        assert_eq!(
            audio_api.configure_decoder(&McApiArgs::Audio(McApiAudioArgs {
                sample_rate: 48_000,
                channel_count: 2,
            })),
            0
        );
        assert_eq!(audio_api.start(), 0);

        let mut afmt = AMediaFormat::new();
        afmt.set_int32("channel-count", 6);
        afmt.set_int32("channel-mask", 0xFC);
        afmt.set_int32("sample-rate", 48_000);
        audio_api
            .sys
            .codec
            .as_mut()
            .expect("codec")
            .push_output_event(NdkOutputEvent::FormatChanged(afmt));
        assert_eq!(
            audio_api.dequeue_out(0).expect("dequeue_out"),
            DequeueStatus::OutputFormatChanged
        );
        assert_eq!(
            audio_api
                .get_out(MC_API_INFO_OUTPUT_FORMAT_CHANGED)
                .expect("get_out audio"),
            GetOutputStatus::Valid(McApiOut {
                eos: false,
                kind: McApiOutKind::Conf(McApiConfOut::Audio(McApiAudioConf {
                    channel_count: 6,
                    channel_mask: 0xFC,
                    sample_rate: 48_000,
                })),
            })
        );
    }
}
