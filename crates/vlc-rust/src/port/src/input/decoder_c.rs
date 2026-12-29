//! Pure-Rust port of `videolan/vlc` `src/input/decoder.c`.
//!
//! Upstream provenance: `src/input/decoder.c` (and accompanying declarations
//! from `src/input/decoder.h` / `src/input/decoder_prevframe.h`).
//! Copyright (C) 1999-2025 VLC authors, VideoLAN and Videolabs SAS.
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! Connects the input client pushing elementary-stream frames to a packetizer
//! and/or decoder implementation and routes decoded video pictures, audio
//! frames, subpictures, closed captions, and stream-output packets to their
//! corresponding outputs while preserving VLC's locking, preroll, pacing,
//! flushing, draining, pause/rate/delay, and previous/next-frame state
//! machines.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

// ============================================================================
// Constants & Frame Flags (from decoder.c / decoder_prevframe.h / vlc_frame.h)
// ============================================================================

/// Default PTS delay (300 ms in VLC microsecond ticks).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Pictures >= `DECODER_BOGUS_VIDEO_DELAY` in advance likely carry a bogus PTS.
pub const DECODER_BOGUS_VIDEO_DELAY: VlcTick = DEFAULT_PTS_DELAY * 30;

/// Wait interval when polling for a video output from an SPU decoder.
pub const DECODER_SPU_VOUT_WAIT_DURATION: VlcTick = vlc_tick_from_ms(200);

/// Maximum attempts to acquire a vout for an SPU buffer before dropping.
pub const DECODER_SPU_VOUT_MAX_ATTEMPTS: usize = 30;

/// Maximum unpaced decoder FIFO size in bytes (400 MiB, ~50 MiB/s for 8s / 50 Mb/s for 60s).
pub const DECODER_FIFO_MAX_BYTES: usize = 400 * 1024 * 1024;

/// Maximum queued frames before paced input waits for the decoder thread.
pub const DECODER_FIFO_PACING_MAX_COUNT: usize = 10;

/// Sentinel indicating no preroll end timestamp is active.
pub const PREROLL_NONE: VlcTick = i64::MIN;

/// Sentinel forcing preroll until a valid dated packet arrives.
pub const PREROLL_FORCED: VlcTick = i64::MAX;

/// Invalid SPU subpicture channel sentinel (`VOUT_SPU_CHANNEL_INVALID`).
pub const VOUT_SPU_CHANNEL_INVALID: isize = -1;

/// Previous-frame seek constants (`decoder_prevframe.h`).
pub const DEC_PF_SEEK_STEPS_NONE: i32 = i32::MAX;
pub const DEC_PF_SEEK_STEPS_INITIAL: i32 = 1;
pub const DEC_PF_SEEK_STEPS_MAX: i32 = 200;

/// Closed-caption channel limits per standard.
pub const CEA608_MAX_CHANNELS: usize = 4;
pub const CEA708_MAX_CHANNELS: usize = 64;

/// Frame / block flags referenced by `decoder.c`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;
pub const BLOCK_FLAG_PREROLL: u32 = 0x0800;
pub const BLOCK_FLAG_CORE_PRIVATE_SHIFT: u32 = 24;
pub const BLOCK_FLAG_CORE_PRIVATE_RELOADED: u32 = 1 << BLOCK_FLAG_CORE_PRIVATE_SHIFT;

/// Well-known VLC codec FourCCs referenced by `decoder.c`.
pub const VLC_CODEC_UNKNOWN: VlcFourcc = VlcFourcc(0);
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_DIRAC: VlcFourcc = VlcFourcc::from_bytes(*b"drac");
pub const VLC_CODEC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"vvc ");
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_VP5: VlcFourcc = VlcFourcc::from_bytes(*b"VP50");
pub const VLC_CODEC_VP6: VlcFourcc = VlcFourcc::from_bytes(*b"VP60");
pub const VLC_CODEC_VP6F: VlcFourcc = VlcFourcc::from_bytes(*b"VP6F");
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
pub const VLC_CODEC_CEA608: VlcFourcc = VlcFourcc::from_bytes(*b"c608");
pub const VLC_CODEC_CEA708: VlcFourcc = VlcFourcc::from_bytes(*b"c708");
pub const VLC_CODEC_TELETEXT: VlcFourcc = VlcFourcc::from_bytes(*b"telx");

/// Force-dolby-surround variable modes (`ModuleThread_UpdateAudioFormat`).
pub const FORCE_DOLBY_AUTO: i64 = 0;
pub const FORCE_DOLBY_ON: i64 = 1;
pub const FORCE_DOLBY_OFF: i64 = 2;

/// Audio channel bitmasks & mode flags.
pub const AOUT_CHANS_STEREO: u32 = 0x0003;
pub const AOUT_CHANMODE_DOLBYSTEREO: u32 = 0x0001;

/// Global monotonic ID allocator for decoder instances (used for subdec matching).
static NEXT_DECODER_UID: AtomicU64 = AtomicU64::new(1);

// ============================================================================
// Core Enums & Format Types
// ============================================================================

/// Atomic reload request stored in `p_owner->reload` (`enum reload`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(i32)]
pub enum ReloadRequest {
    #[default]
    NoRequest = 0,
    Decoder = 1,
    DecoderAout = 2,
}

impl ReloadRequest {
    pub fn from_i32(v: i32) -> Self {
        match v {
            1 => Self::Decoder,
            2 => Self::DecoderAout,
            _ => Self::NoRequest,
        }
    }
}

/// Decoder `pf_decode` return codes (`VLCDEC_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DecoderDecodeStatus {
    Success,
    Critical,
    Reload,
}

/// Audio output play status (`AOUT_DEC_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AoutPlayStatus {
    Success,
    Changed,
    Failed,
}

/// Video output ordering (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VoutOrder {
    #[default]
    None,
    Primary,
    Secondary,
}

/// Video output lifecycle state (`enum input_resource_vout_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum InputResourceVoutState {
    #[default]
    NotChanged,
    Started,
    Stopped,
}

/// Input pipeline mode (`enum input_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum InputType {
    #[default]
    Playback,
    Preparsing,
    Thumbnailing,
}

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    Transposed,
    AntiTransposed,
    HFlipped,
    VFlipped,
    Rotated180,
    Rotated270,
    Rotated90,
}

/// Video stereoscopy / multiview mode (`video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum MultiviewMode {
    #[default]
    Mono2D,
    StereoSbs,
    StereoTb,
    StereoRow,
    StereoCol,
    StereoFrame,
    StereoCheckerboard,
}

/// HDR mastering display metadata (`video_mastering_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoMasteringData {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub max_luminance: u32,
    pub min_luminance: u32,
}

/// HDR content light level metadata (`video_content_light_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoLightingData {
    pub max_cll: u16,
    pub max_fall: u16,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub sar: VlcRational,
    pub orientation: VideoOrientation,
    pub multiview_mode: MultiviewMode,
    pub mastering: VideoMasteringData,
    pub lighting: VideoLightingData,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VLC_CODEC_UNKNOWN,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            frame_rate: 0,
            frame_rate_base: 1,
            sar: VlcRational::new(1, 1),
            orientation: VideoOrientation::Normal,
            multiview_mode: MultiviewMode::Mono2D,
            mastering: VideoMasteringData::default(),
            lighting: VideoLightingData::default(),
        }
    }
}

/// Audio replay gain metadata (`audio_replay_gain_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct AudioReplayGain {
    pub pb_gain: [bool; 2],
    pub pf_gain: [f32; 2],
    pub pb_peak: [bool; 2],
    pub pf_peak: [f32; 2],
}

impl AudioReplayGain {
    /// Mirrors `replay_gain_Compare`: returns `true` when replay gain values differ.
    pub fn differs(&self, other: &Self) -> bool {
        for i in 0..2 {
            if self.pb_gain[i] != other.pb_gain[i]
                || (self.pb_gain[i] && self.pf_gain[i] != other.pf_gain[i])
                || self.pb_peak[i] != other.pb_peak[i]
                || (self.pb_peak[i] && self.pf_peak[i] != other.pf_peak[i])
            {
                return true;
            }
        }
        false
    }

    /// Mirrors `replay_gain_Merge`: fills unset entries from `other`.
    pub fn merge_from(&mut self, other: &Self) {
        for i in 0..2 {
            if !self.pb_gain[i] && other.pb_gain[i] {
                self.pb_gain[i] = true;
                self.pf_gain[i] = other.pf_gain[i];
            }
            if !self.pb_peak[i] && other.pb_peak[i] {
                self.pb_peak[i] = true;
                self.pf_peak[i] = other.pf_peak[i];
            }
        }
    }
}

/// Audio sample format (`audio_sample_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u16,
    pub physical_channels: u32,
    pub chan_mode: u32,
    pub bytes_per_frame: u32,
    pub bits_per_sample: u32,
    pub frame_length: u32,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_UNKNOWN,
            rate: 0,
            channels: 0,
            physical_channels: 0,
            chan_mode: 0,
            bytes_per_frame: 0,
            bits_per_sample: 0,
            frame_length: 0,
        }
    }
}

impl AudioFormat {
    /// Mirrors `aout_FormatPrepare`: derives channel count, bytes per frame, and frame length.
    pub fn prepare(&mut self) {
        if self.channels == 0 && self.physical_channels != 0 {
            self.channels = self.physical_channels.count_ones() as u16;
        }
        if self.frame_length == 0 {
            self.frame_length = 1;
        }
        if self.bits_per_sample == 0 {
            self.bits_per_sample = match self.format.to_bytes() {
                [b'f', b'3', b'2', b'l'] | [b's', b'3', b'2', b'l'] => 32,
                [b's', b'1', b'6', b'l'] => 16,
                [b'u', b'8', b' ', b' '] => 8,
                _ => 32,
            };
        }
        if self.bytes_per_frame == 0 && self.channels > 0 {
            self.bytes_per_frame =
                (self.channels as u32) * (self.bits_per_sample / 8).max(1) * self.frame_length;
        }
    }

    /// Mirrors `AOUT_FMTS_IDENTICAL`.
    pub fn is_identical(&self, other: &Self) -> bool {
        self.format == other.format
            && self.rate == other.rate
            && self.physical_channels == other.physical_channels
            && self.chan_mode == other.chan_mode
    }
}

/// Subtitle closed-caption descriptor inside `es_format_t.subs.cc`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SubCcFormat {
    pub channel: u32,
    pub reorder_depth: i32,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub id: i32,
    pub group: i32,
    pub packetized: bool,
    pub language: Option<String>,
    pub description: Option<String>,
    pub video: VideoFormat,
    pub audio: AudioFormat,
    pub audio_replay_gain: AudioReplayGain,
    pub cc: SubCcFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::new(EsCategory::Unknown, VLC_CODEC_UNKNOWN)
    }
}

impl EsFormat {
    /// Mirrors `es_format_Init`.
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            profile: -1,
            id: -1,
            group: 0,
            packetized: false,
            language: None,
            description: None,
            video: VideoFormat::default(),
            audio: AudioFormat::default(),
            audio_replay_gain: AudioReplayGain::default(),
            cc: SubCcFormat::default(),
        }
    }

    /// Mirrors `es_format_IsSimilar` for packetizer -> decoder format compatibility checks.
    pub fn is_similar(&self, other: &Self) -> bool {
        if self.cat != other.cat || self.codec != other.codec || self.profile != other.profile {
            return false;
        }
        match self.cat {
            EsCategory::Audio => {
                self.audio.rate == other.audio.rate
                    && self.audio.physical_channels == other.audio.physical_channels
                    && self.audio.channels == other.audio.channels
            }
            EsCategory::Video => {
                self.video.width == other.video.width
                    && self.video.height == other.video.height
                    && (self.video.sar.num as i64) * (other.video.sar.den as i64)
                        == (self.video.sar.den as i64) * (other.video.sar.num as i64)
                    && self.video.orientation == other.video.orientation
            }
            _ => true,
        }
    }

    /// Mirrors `es_format_LogDifferences`, returning human-readable descriptions of differences.
    pub fn describe_differences(&self, lhs_name: &str, other: &Self, rhs_name: &str) -> Vec<String> {
        let mut diffs = Vec::new();
        if self.cat != other.cat {
            diffs.push(format!("{lhs_name}.cat ({:?}) != {rhs_name}.cat ({:?})", self.cat, other.cat));
        }
        if self.codec != other.codec {
            diffs.push(format!(
                "{lhs_name}.codec ({}) != {rhs_name}.codec ({})",
                self.codec, other.codec
            ));
        }
        if self.profile != other.profile {
            diffs.push(format!(
                "{lhs_name}.profile ({}) != {rhs_name}.profile ({})",
                self.profile, other.profile
            ));
        }
        if self.cat == EsCategory::Video && other.cat == EsCategory::Video {
            if self.video.width != other.video.width || self.video.height != other.video.height {
                diffs.push(format!(
                    "{lhs_name}.size ({}x{}) != {rhs_name}.size ({}x{})",
                    self.video.width, self.video.height, other.video.width, other.video.height
                ));
            }
            if self.video.orientation != other.video.orientation {
                diffs.push(format!(
                    "{lhs_name}.orientation ({:?}) != {rhs_name}.orientation ({:?})",
                    self.video.orientation, other.video.orientation
                ));
            }
        }
        if self.cat == EsCategory::Audio && other.cat == EsCategory::Audio {
            if self.audio.rate != other.audio.rate {
                diffs.push(format!(
                    "{lhs_name}.rate ({}) != {rhs_name}.rate ({})",
                    self.audio.rate, other.audio.rate
                ));
            }
            if self.audio.channels != other.audio.channels {
                diffs.push(format!(
                    "{lhs_name}.channels ({}) != {rhs_name}.channels ({})",
                    self.audio.channels, other.audio.channels
                ));
            }
        }
        diffs
    }
}

// ============================================================================
// Media Picture, Subpicture, Mouse, Highlight, Attachments, & CC Descriptors
// ============================================================================

/// Decoded video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub date: VlcTick,
    pub force: bool,
    pub still: bool,
    pub data: Vec<u8>,
}

impl Picture {
    pub fn new(format: VideoFormat) -> Self {
        Self {
            format,
            date: VLC_TICK_INVALID,
            force: false,
            still: false,
            data: Vec::new(),
        }
    }

    /// Mirrors `picture_Reset`.
    pub fn reset(&mut self) {
        self.date = VLC_TICK_INVALID;
        self.force = false;
        self.still = false;
    }
}

/// Decoded subtitle picture (`subpicture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Subpicture {
    pub channel: isize,
    pub order: i64,
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub payload: Vec<u8>,
}

impl Default for Subpicture {
    fn default() -> Self {
        Self {
            channel: VOUT_SPU_CHANNEL_INVALID,
            order: 0,
            start: VLC_TICK_INVALID,
            stop: VLC_TICK_INVALID,
            ephemer: false,
            payload: Vec::new(),
        }
    }
}

/// Mouse state forwarded from vout (`vlc_mouse_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMouse {
    pub x: i32,
    pub y: i32,
    pub pressed_buttons: u32,
}

/// Subpicture DVD/BD menu highlight rectangle (`vlc_spu_highlight_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SpuHighlight {
    pub x_start: i32,
    pub x_end: i32,
    pub y_start: i32,
    pub y_end: i32,
    pub palette: [u32; 4],
}

/// Input stream attachment (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: Option<String>,
    pub data: Vec<u8>,
}

/// Closed-captions channel bitmap & reorder descriptor (`decoder_cc_desc_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DecoderCcDesc {
    pub i_608_channels: u64,
    pub i_708_channels: u64,
    pub i_reorder_depth: i32,
}

/// Sub-decoder ES descriptor list (`struct vlc_subdec_desc`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SubdecDesc {
    pub fmt_array: Vec<EsFormat>,
}

impl SubdecDesc {
    /// Mirrors `vlc_subdec_desc_Clean`.
    pub fn clean(&mut self) {
        self.fmt_array.clear();
    }
}

/// Decoder status returned alongside pushed input frames (`struct vlc_input_decoder_status`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InputDecoderStatus {
    pub format_changed: bool,
    pub format_fmt: Option<EsFormat>,
    pub format_meta: Option<VlcMeta>,
    pub subdec_desc: SubdecDesc,
}

// ============================================================================
// Previous-Frame LIFO Helper (`decoder_prevframe.h`)
// ============================================================================

/// Safe Rust equivalent of `struct decoder_prevframe` (`decoder_prevframe.h`).
#[derive(Debug, Clone, Default)]
pub struct DecoderPrevframe {
    pics: Vec<Picture>,
    pub req_count: u32,
    pub seek_steps: i32,
    pub flushing: bool,
    pub failed: bool,
}

impl DecoderPrevframe {
    /// Mirrors `decoder_prevframe_Init`.
    pub fn init(&mut self) {
        self.pics.clear();
        self.req_count = 0;
        self.seek_steps = DEC_PF_SEEK_STEPS_INITIAL;
        self.flushing = false;
        self.failed = false;
    }

    /// Mirrors `decoder_prevframe_Flush`.
    pub fn flush(&mut self) {
        self.pics.clear();
        self.flushing = false;
    }

    /// Mirrors `decoder_prevframe_Reset`.
    pub fn reset(&mut self) {
        self.pics.clear();
        self.req_count = 0;
        self.seek_steps = DEC_PF_SEEK_STEPS_INITIAL;
        self.flushing = false;
        self.failed = false;
    }

    /// Mirrors `decoder_prevframe_IsActive`.
    pub fn is_active(&self) -> bool {
        self.req_count > 0
    }

    /// Mirrors `decoder_prevframe_Request`.
    pub fn request(&mut self) -> i32 {
        self.req_count = self.req_count.saturating_add(1);
        if self.req_count == 1 {
            self.seek_steps = DEC_PF_SEEK_STEPS_INITIAL;
            self.failed = false;
            self.seek_steps
        } else if self.pics.is_empty() && !self.failed {
            DEC_PF_SEEK_STEPS_NONE
        } else {
            self.seek_steps
        }
    }

    /// Mirrors `decoder_prevframe_AddPic`.
    ///
    /// When `pic` is `Some`, pushes pictures decoded prior to `*inout_pts` into
    /// the LIFO; once a picture at or after `*inout_pts` arrives (or `pic` is
    /// `None` on drain), resolves the previous picture (and optional resume
    /// picture) or bumps `seek_steps` exponentially if no prior frame was found.
    pub fn add_pic(
        &mut self,
        pic: Option<Picture>,
        inout_pts: &mut VlcTick,
    ) -> (Option<(Picture, Picture)>, i32) {
        if !self.is_active() {
            return (None, DEC_PF_SEEK_STEPS_NONE);
        }

        if let Some(p) = pic {
            if *inout_pts == VLC_TICK_INVALID || p.date < *inout_pts {
                self.pics.push(p);
                return (None, DEC_PF_SEEK_STEPS_NONE);
            }

            if let Some(prev) = self.pics.pop() {
                *inout_pts = prev.date;
                self.req_count = self.req_count.saturating_sub(1);
                self.seek_steps = DEC_PF_SEEK_STEPS_INITIAL;
                self.failed = false;
                return (Some((prev, p)), DEC_PF_SEEK_STEPS_NONE);
            }
        }

        // No prior frame was captured before the target PTS: widen the seek step.
        self.failed = true;
        self.pics.clear();
        let next_steps = if self.seek_steps >= DEC_PF_SEEK_STEPS_MAX {
            DEC_PF_SEEK_STEPS_MAX + 1
        } else {
            (self.seek_steps.saturating_mul(2)).min(DEC_PF_SEEK_STEPS_MAX)
        };
        self.seek_steps = next_steps;
        (None, next_steps)
    }
}

// ============================================================================
// Block FIFO (`block_fifo_t`)
// ============================================================================

/// Thread-safe FIFO accounting for queued frames and total byte size.
#[derive(Debug, Default)]
pub struct BlockFifo {
    queue: VecDeque<VlcFrame>,
    bytes: usize,
}

impl BlockFifo {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn put(&mut self, frame: VlcFrame) {
        self.bytes = self.bytes.saturating_add(frame.data.len());
        self.queue.push_back(frame);
    }

    pub fn dequeue(&mut self) -> Option<VlcFrame> {
        let frame = self.queue.pop_front()?;
        self.bytes = self.bytes.saturating_sub(frame.data.len());
        Some(frame)
    }

    pub fn dequeue_all(&mut self) -> Vec<VlcFrame> {
        self.bytes = 0;
        self.queue.drain(..).collect()
    }

    pub fn empty(&mut self) {
        self.queue.clear();
        self.bytes = 0;
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    pub fn count(&self) -> usize {
        self.queue.len()
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }
}

// ============================================================================
// Callbacks & Output/Decoder Traits
// ============================================================================

/// Callbacks mirroring `struct vlc_input_decoder_callbacks` (`decoder.h`).
pub trait InputDecoderCallbacks: Send + Sync {
    fn on_vout_started(&self, _vout_id: u64, _vout_order: VoutOrder) {}
    fn on_vout_stopped(&self, _vout_id: u64) {}
    fn on_output_paused(&self, _paused: bool, _pause_date: VlcTick) {}
    fn on_thumbnail_ready(&self, _pic: &Picture) {}
    fn on_new_video_stats(&self, _decoded: u32, _lost: u32, _displayed: u32, _late: u32) {}
    fn on_new_audio_stats(&self, _decoded: u32, _lost: u32, _played: u32) {}
    fn frame_next_status(&self, _status: i32) {}
    fn frame_next_need_data(&self, _need_data: bool) {}
    fn frame_previous_status(&self, _status: i32) {}
    fn frame_previous_seek(
        &self,
        _pts: VlcTick,
        _frame_rate: u32,
        _frame_rate_base: u32,
        _steps: i32,
        _failed: bool,
    ) {
    }
    fn get_attachments(&self) -> VlcResult<Vec<InputAttachment>> {
        Err(VlcError::InvalidArg("no attachment callback".to_string()))
    }
}

/// Default no-op callback implementation.
#[derive(Debug, Default)]
pub struct NoopDecoderCallbacks;
impl InputDecoderCallbacks for NoopDecoderCallbacks {}

/// Output sink state and operations (vout, aout, spu, sout, clock, tracer).
pub trait DecoderOutputSink: Send {
    fn request_vout(
        &mut self,
        _existing_vout: Option<u64>,
        _fmt: Option<&VideoFormat>,
        _fade_in: VlcTick,
    ) -> (Option<u64>, VoutOrder, InputResourceVoutState) {
        (Some(1), VoutOrder::Primary, InputResourceVoutState::Started)
    }

    fn put_vout(&mut self, _vout_id: u64) -> InputResourceVoutState {
        InputResourceVoutState::Stopped
    }

    fn hold_vout(&mut self) -> Option<u64> {
        Some(1)
    }

    fn vout_put_picture(&mut self, _vout_id: u64, _pic: Picture) {}
    fn vout_flush(&mut self, _vout_id: u64, _date: VlcTick) {}
    fn vout_flush_all(&mut self, _vout_id: u64) -> VlcTick {
        VLC_TICK_INVALID
    }
    fn vout_is_empty(&self, _vout_id: u64) -> bool {
        true
    }
    fn vout_next_picture(&mut self, _vout_id: u64, _count: i32) -> i32 {
        0
    }
    fn vout_fade_out(&mut self, _vout_id: u64, _duration: VlcTick) {}
    fn vout_is_fading_out(&self, _vout_id: u64) -> bool {
        false
    }
    fn vout_change_pause(&mut self, _vout_id: u64, _paused: bool, _date: VlcTick) {}
    fn vout_change_rate(&mut self, _vout_id: u64, _rate: f32) {}
    fn vout_change_delay(&mut self, _vout_id: u64, _delay: VlcTick) {}
    fn vout_get_reset_statistic(&mut self, _vout_id: u64) -> (u32, u32, u32) {
        (0, 0, 0)
    }
    fn vout_register_spu_channel(&mut self, _vout_id: u64) -> (isize, VoutOrder) {
        (0, VoutOrder::Primary)
    }
    fn vout_unregister_spu_channel(&mut self, _vout_id: u64, _channel: isize) {}
    fn vout_put_subpicture(&mut self, _vout_id: u64, _subpic: Subpicture) {}
    fn vout_flush_subpicture_channel(&mut self, _vout_id: u64, _channel: isize) {}
    fn vout_change_spu_rate(&mut self, _vout_id: u64, _channel: isize, _rate: f32) {}
    fn vout_change_spu_delay(&mut self, _vout_id: u64, _channel: isize, _delay: VlcTick) {}
    fn vout_set_spu_highlight(&mut self, _vout_id: u64, _hl: &SpuHighlight) {}

    fn get_aout(&mut self, _fmt: &AudioFormat, _profile: i32) -> Option<(u64, u64)> {
        Some((1, 1))
    }
    fn put_aout(&mut self, _aout_id: u64, _stream_id: u64) {}
    fn aout_play(&mut self, _stream_id: u64, _frame: VlcFrame) -> AoutPlayStatus {
        AoutPlayStatus::Success
    }
    fn aout_flush(&mut self, _stream_id: u64) {}
    fn aout_drain(&mut self, _stream_id: u64) {}
    fn aout_is_drained(&self, _stream_id: u64) -> bool {
        true
    }
    fn aout_change_pause(&mut self, _stream_id: u64, _paused: bool, _date: VlcTick) {}
    fn aout_change_rate(&mut self, _stream_id: u64, _rate: f32) {}
    fn aout_change_delay(&mut self, _stream_id: u64, _delay: VlcTick) {}
    fn aout_get_reset_stats(&mut self, _stream_id: u64) -> (u32, u32) {
        (0, 0)
    }

    fn sout_wants_substreams(&self) -> bool {
        false
    }
    fn sout_input_new(&mut self, _fmt: &EsFormat, _es_id: &str) -> Option<u64> {
        Some(1)
    }
    fn sout_input_delete(&mut self, _sout_input_id: u64) {}
    fn sout_input_send(&mut self, _sout_input_id: u64, _frame: VlcFrame) -> VlcResult<()> {
        Ok(())
    }
    fn sout_input_flush(&mut self, _sout_input_id: u64) {}
    fn sout_set_spu_highlight(&mut self, _sout_input_id: u64, _hl: &SpuHighlight) {}

    fn clock_start(&mut self, _system_now: VlcTick, _first_ts: VlcTick) {}
    fn clock_convert_to_system(
        &self,
        _system_now: VlcTick,
        pts: VlcTick,
        _rate: f32,
    ) -> VlcTick {
        pts
    }
}

/// Decoded item emitted by a decoder implementation.
#[derive(Debug, Clone)]
pub enum DecodedOutput {
    Video(Picture),
    Audio(VlcFrame),
    Spu(Subpicture),
    Cc {
        frame: VlcFrame,
        desc: DecoderCcDesc,
    },
}

/// Trait representing a loaded VLC decoder or packetizer module (`decoder_t`).
pub trait DecoderModule: Send {
    fn decode(
        &mut self,
        _frame: Option<VlcFrame>,
        _fmt_out: &mut EsFormat,
    ) -> (DecoderDecodeStatus, Vec<DecodedOutput>) {
        (DecoderDecodeStatus::Success, Vec::new())
    }

    fn packetize(
        &mut self,
        frame: Option<VlcFrame>,
        _fmt_out: &mut EsFormat,
    ) -> Vec<VlcFrame> {
        frame.into_iter().collect()
    }

    fn get_cc(&mut self) -> Option<(VlcFrame, DecoderCcDesc)> {
        None
    }

    fn flush(&mut self) {}
}

/// Factory used when creating or reloading decoder/packetizer modules.
pub trait DecoderFactory: Send + Sync {
    fn open_decoder(
        &self,
        fmt_in: &EsFormat,
        is_packetizer: bool,
    ) -> VlcResult<(Box<dyn DecoderModule>, EsFormat)>;
}

// ============================================================================
// Internal Decoder Sub-State Structs (`decoder_video`, `decoder_audio`, `decoder_spu`)
// ============================================================================

/// Video output state (`struct decoder_video`).
#[derive(Debug, Default)]
pub struct DecoderVideoState {
    pub vout_id: Option<u64>,
    pub vout_order: VoutOrder,
    pub started: bool,
    pub drained: bool,
    pub fade_in: VlcTick,
    pub fade_out: VlcTick,
    pub pool_capacity: usize,
    pub has_vctx: bool,
    pub pf: DecoderPrevframe,
    pub pf_pts: VlcTick,
}

/// Audio output state (`struct decoder_audio`).
#[derive(Debug, Default)]
pub struct DecoderAudioState {
    pub aout_id: Option<u64>,
    pub stream_id: Option<u64>,
    pub drained: bool,
}

/// Subpicture output state (`struct decoder_spu`).
#[derive(Debug)]
pub struct DecoderSpuState {
    pub vout_id: Option<u64>,
    pub channel: isize,
    pub order: i64,
}

impl Default for DecoderSpuState {
    fn default() -> Self {
        Self {
            vout_id: None,
            channel: VOUT_SPU_CHANNEL_INVALID,
            order: 0,
        }
    }
}

/// Category-specific output union replacement in safe Rust.
#[derive(Debug)]
pub enum CategoryOutputState {
    Video(DecoderVideoState),
    Audio(DecoderAudioState),
    Spu(DecoderSpuState),
    Other,
}

/// Closed-caption tracking state (`p_owner->cc`).
#[derive(Debug, Default)]
pub struct CcState {
    pub count: usize,
    pub selected_codec: VlcFourcc,
    pub b_supported: bool,
    pub desc: DecoderCcDesc,
    pub desc_changed: bool,
    pub b_sout_created: bool,
    pub sout_input_id: Option<u64>,
    pub sout_es_id: Option<String>,
}

/// Configuration structure (`struct vlc_input_decoder_cfg`).
pub struct InputDecoderConfig {
    pub fmt: EsFormat,
    pub str_id: String,
    pub has_clock: bool,
    pub is_sout: bool,
    pub input_type: InputType,
    pub hw_dec: bool,
    pub video_fade_in: VlcTick,
    pub cc_decoder: u32,
    pub force_dolby_surround: i64,
    pub extra_picture_buffers: usize,
    pub cbs: Arc<dyn InputDecoderCallbacks>,
}

impl InputDecoderConfig {
    pub fn new(fmt: EsFormat, str_id: impl Into<String>) -> Self {
        Self {
            fmt,
            str_id: str_id.into(),
            has_clock: true,
            is_sout: false,
            input_type: InputType::Playback,
            hw_dec: false,
            video_fade_in: 0,
            cc_decoder: 608,
            force_dolby_surround: FORCE_DOLBY_AUTO,
            extra_picture_buffers: 0,
            cbs: Arc::new(NoopDecoderCallbacks),
        }
    }
}

/// Mouse event callback wrapper.
pub type MouseEventCallback = Box<dyn Fn(&VlcMouse) + Send + Sync>;

/// Sub-decoder registry protected by `subdecs.lock`.
#[derive(Default)]
struct SubdecRegistry {
    list: Vec<Arc<DecoderShared>>,
}

/// Mutable state protected by the decoder's FIFO lock (`p_fifo`).
struct DecoderInner {
    cat: EsCategory,
    str_id: String,
    has_clock: bool,
    is_sout: bool,
    input_type: InputType,
    hw_dec: bool,
    force_dolby_surround: i64,
    extra_picture_buffers: usize,

    dec_fmt_in: EsFormat,
    dec_fmt_out: EsFormat,
    pktz_fmt_in: EsFormat,
    pktz_fmt_out: EsFormat,
    has_packetizer: bool,
    fmt: EsFormat,

    b_fmt_description: bool,
    description: Option<VlcMeta>,
    dec_description: Option<VlcMeta>,

    fifo: BlockFifo,
    category_state: CategoryOutputState,
    sout_input_id: Option<u64>,

    // Preroll
    preroll_end: VlcTick,

    // Pause, rate, delay, frame-step
    pause_date: VlcTick,
    output_pause_date: VlcTick,
    delay: VlcTick,
    output_delay: VlcTick,
    rate: f32,
    output_rate: f32,
    frames_countdown: i32,
    paused: bool,
    output_paused: bool,

    error: bool,

    // Waiting / startup sync
    b_waiting: bool,
    b_first: bool,
    b_has_data: bool,
    out_started: bool,
    out_first_ts: VlcTick,

    // Lifecycle flags
    flushing: bool,
    b_draining: bool,
    b_idle: bool,
    aborting: bool,

    // CC state (mirrored / synchronized with subdecs_lock)
    cc: CcState,

    // VBI variables for Teletext decoders
    vbi_page: i64,
    vbi_opaque: bool,

    // Virtual time source counter for deterministic non-blocking timestamps
    clock_ticks: VlcTick,

    // Active output sink & loaded modules
    sink: Box<dyn DecoderOutputSink>,
    dec_module: Option<Box<dyn DecoderModule>>,
    pktz_module: Option<Box<dyn DecoderModule>>,
}

struct DecoderShared {
    uid: u64,
    inner: Mutex<DecoderInner>,
    wait_request: Condvar,
    wait_acknowledge: Condvar,
    wait_fifo: Condvar,
    reload: AtomicI32,
    subdecs_lock: Mutex<SubdecRegistry>,
    mouse_lock: Mutex<Option<MouseEventCallback>>,
    cbs: Arc<dyn InputDecoderCallbacks>,
    factory: Arc<dyn DecoderFactory>,
    master_dec: Option<Arc<DecoderShared>>,
}

// ============================================================================
// Pure Helper Functions Ported Directly from `src/input/decoder.c`
// ============================================================================

/// Returns the VLC thread name for an elementary stream category (`DecoderThread`).
pub fn decoder_thread_name(cat: EsCategory) -> &'static str {
    match cat {
        EsCategory::Video => "vlc-dec-video",
        EsCategory::Audio => "vlc-dec-audio",
        EsCategory::Spu => "vlc-dec-spu",
        EsCategory::Data => "vlc-dec-data",
        EsCategory::Unknown => "vlc-decoder",
    }
}

/// Computes the DPB picture pool baseline size for a codec (`ModuleThread_UpdateVideoFormat`).
pub fn dpb_size_for_codec(codec: VlcFourcc) -> usize {
    if codec == VLC_CODEC_HEVC
        || codec == VLC_CODEC_H264
        || codec == VLC_CODEC_DIRAC
        || codec == VLC_CODEC_VVC
    {
        18
    } else if codec == VLC_CODEC_AV1 {
        8
    } else if codec == VLC_CODEC_MP4V
        || codec == VLC_CODEC_VP5
        || codec == VLC_CODEC_VP6
        || codec == VLC_CODEC_VP6F
        || codec == VLC_CODEC_VP8
    {
        3
    } else {
        2
    }
}

/// Computes total picture pool count (`dpb_size + extra + 1 vout + 1 prevframe/filter`).
pub fn compute_video_pool_count(codec: VlcFourcc, extra_picture_buffers: usize) -> usize {
    dpb_size_for_codec(codec) + extra_picture_buffers + 2
}

/// Updates the preroll cutoff timestamp from an incoming packet (`DecoderUpdatePreroll`).
pub fn decoder_update_preroll(preroll_end: &mut VlcTick, frame: &VlcFrame) {
    if (frame.flags & BLOCK_FLAG_PREROLL) != 0 {
        *preroll_end = PREROLL_FORCED;
    } else if (frame.flags & BLOCK_FLAG_DISCONTINUITY) != 0
        && (frame.data.is_empty() || (frame.flags & BLOCK_FLAG_CORRUPTED) != 0)
    {
        *preroll_end = PREROLL_FORCED;
    } else if frame.dts != VLC_TICK_INVALID {
        *preroll_end = (*preroll_end).min(frame.dts);
    } else if frame.pts != VLC_TICK_INVALID {
        *preroll_end = (*preroll_end).min(frame.pts);
    }
}

/// Allocates an audio output frame for `samples` samples (`decoder_NewAudioBuffer`).
pub fn decoder_new_audio_buffer(fmt_out: &EsFormat, samples: u32) -> VlcResult<VlcFrame> {
    if fmt_out.audio.frame_length == 0 || fmt_out.audio.bytes_per_frame == 0 {
        return Err(VlcError::InvalidArg(
            "audio frame_length and bytes_per_frame must be non-zero".to_string(),
        ));
    }
    let length = (samples as usize)
        .checked_mul(fmt_out.audio.bytes_per_frame as usize)
        .map(|n| n / fmt_out.audio.frame_length as usize)
        .ok_or(VlcError::NoMem)?;
    let mut frame = VlcFrame::new(vec![0u8; length]);
    frame.nb_samples = samples;
    frame.pts = VLC_TICK_INVALID;
    frame.length = 0;
    Ok(frame)
}

/// Returns `(max_channels, active_bitmap)` for the selected CC codec (`GetCcChannels`).
pub fn get_cc_channels(selected_codec: VlcFourcc, desc: &DecoderCcDesc) -> Option<(usize, u64)> {
    if selected_codec == VLC_CODEC_CEA608 {
        Some((CEA608_MAX_CHANNELS, desc.i_608_channels))
    } else if selected_codec == VLC_CODEC_CEA708 {
        Some((CEA708_MAX_CHANNELS, desc.i_708_channels))
    } else {
        None
    }
}

/// Checks whether a sub-decoder format represents CEA-608 or CEA-708 closed captions (`SubDecoderIsCc`).
pub fn sub_decoder_is_cc(fmt_in: &EsFormat) -> bool {
    fmt_in.cat == EsCategory::Spu
        && (fmt_in.codec == VLC_CODEC_CEA608 || fmt_in.codec == VLC_CODEC_CEA708)
}

/// Checks whether a decoder format supports Teletext VBI page controls (`DecoderHasVbi`).
pub fn decoder_has_vbi(fmt_in: &EsFormat) -> bool {
    fmt_in.cat == EsCategory::Spu && fmt_in.codec == VLC_CODEC_TELETEXT
}

/// Checks whether a video format change requires recreating the vout and/or picture pool (`CreateVoutIfNeeded`).
pub fn video_vout_needs_update(
    dec_out: &EsFormat,
    current: &EsFormat,
    has_vout: bool,
) -> (bool, bool) {
    let mut need_vout = !has_vout;
    let mut need_pool = !has_vout;

    if dec_out.video.width != current.video.width || dec_out.video.height != current.video.height {
        need_vout = true;
        need_pool = true;
    }
    if dec_out.video.visible_width != current.video.visible_width
        || dec_out.video.visible_height != current.video.visible_height
        || dec_out.video.x_offset != current.video.x_offset
        || dec_out.video.y_offset != current.video.y_offset
    {
        need_vout = true;
        need_pool = true;
    }
    if dec_out.codec != current.video.chroma {
        need_vout = true;
        need_pool = true;
    }
    if (dec_out.video.sar.num as i64) * (current.video.sar.den as i64)
        != (dec_out.video.sar.den as i64) * (current.video.sar.num as i64)
    {
        need_vout = true;
        need_pool = true;
    }
    if dec_out.video.orientation != current.video.orientation {
        need_vout = true;
        need_pool = true;
    }
    if dec_out.video.multiview_mode != current.video.multiview_mode {
        need_vout = true;
    }

    (need_vout, need_pool)
}

// ============================================================================
// DecoderInner Helpers (Locked under `DecoderShared::inner`)
// ============================================================================

impl DecoderInner {
    fn is_synchronous(&self) -> bool {
        self.is_sout
    }

    fn update_format_locked(&mut self) {
        self.fmt = self.dec_fmt_out.clone();
        if let Some(desc) = self.dec_description.take() {
            self.description = Some(desc);
        }
        self.b_fmt_description = true;
    }

    fn change_output_pause(&mut self, paused: bool, date: VlcTick) {
        match self.cat {
            EsCategory::Video => {
                if let CategoryOutputState::Video(v) = &self.category_state {
                    if v.started {
                        if let Some(vout_id) = v.vout_id {
                            self.sink.vout_change_pause(vout_id, paused, date);
                        }
                    }
                }
            }
            EsCategory::Audio => {
                if let CategoryOutputState::Audio(a) = &self.category_state {
                    if let Some(stream_id) = a.stream_id {
                        self.sink.aout_change_pause(stream_id, paused, date);
                    }
                }
            }
            EsCategory::Spu | EsCategory::Data | EsCategory::Unknown => {}
        }
        self.output_paused = paused;
    }

    fn change_output_rate(&mut self, rate: f32) {
        match self.cat {
            EsCategory::Video => {
                if let CategoryOutputState::Video(v) = &self.category_state {
                    if v.started {
                        if let Some(vout_id) = v.vout_id {
                            self.sink.vout_change_rate(vout_id, rate);
                        }
                    }
                }
            }
            EsCategory::Audio => {
                if let CategoryOutputState::Audio(a) = &self.category_state {
                    if let Some(stream_id) = a.stream_id {
                        self.sink.aout_change_rate(stream_id, rate);
                    }
                }
            }
            EsCategory::Spu => {
                if let CategoryOutputState::Spu(s) = &self.category_state {
                    if let Some(vout_id) = s.vout_id {
                        if s.channel != VOUT_SPU_CHANNEL_INVALID {
                            self.sink.vout_change_spu_rate(vout_id, s.channel, rate);
                        }
                    }
                }
            }
            EsCategory::Data | EsCategory::Unknown => {}
        }
        self.output_rate = rate;
    }

    fn change_output_delay(&mut self, delay: VlcTick) {
        match self.cat {
            EsCategory::Video => {
                if let CategoryOutputState::Video(v) = &self.category_state {
                    if v.started {
                        if let Some(vout_id) = v.vout_id {
                            self.sink.vout_change_delay(vout_id, delay);
                        }
                    }
                }
            }
            EsCategory::Audio => {
                if let CategoryOutputState::Audio(a) = &self.category_state {
                    if let Some(stream_id) = a.stream_id {
                        self.sink.aout_change_delay(stream_id, delay);
                    }
                }
            }
            EsCategory::Spu => {
                if let CategoryOutputState::Spu(s) = &self.category_state {
                    if let Some(vout_id) = s.vout_id {
                        if s.channel != VOUT_SPU_CHANNEL_INVALID {
                            self.sink.vout_change_spu_delay(vout_id, s.channel, delay);
                        }
                    }
                }
            }
            EsCategory::Data | EsCategory::Unknown => {}
        }
        self.output_delay = delay;
    }

    fn reapply_out_state(&mut self) {
        if self.output_paused {
            let date = self.pause_date;
            self.change_output_pause(true, date);
        }
        if (self.output_rate - 1.0).abs() > f32::EPSILON {
            let rate = self.output_rate;
            self.change_output_rate(rate);
        }
        if self.output_delay != 0 {
            let delay = self.output_delay;
            self.change_output_delay(delay);
        }
    }

    fn paused_for_next_frame(&mut self, cbs: &dyn InputDecoderCallbacks) {
        let vout_id = match &self.category_state {
            CategoryOutputState::Video(v) => match v.vout_id {
                Some(id) => id,
                None => return,
            },
            _ => return,
        };
        if self.frames_countdown <= 0 {
            return;
        }
        let next_request_count = self.frames_countdown;
        self.frames_countdown = self.sink.vout_next_picture(vout_id, next_request_count);
        let processed = (next_request_count - self.frames_countdown).max(0);
        for _ in 0..processed {
            cbs.frame_next_status(0);
        }
    }

    fn seek_previous_frame(&mut self, steps: i32, failed: bool, cbs: &dyn InputDecoderCallbacks) {
        if steps > DEC_PF_SEEK_STEPS_MAX {
            cbs.frame_previous_status(-1);
            return;
        }
        let pts = match &self.category_state {
            CategoryOutputState::Video(v) => v.pf_pts,
            _ => VLC_TICK_INVALID,
        };
        cbs.frame_previous_seek(
            pts,
            self.fmt.video.frame_rate,
            self.fmt.video.frame_rate_base,
            steps,
            failed,
        );
    }

    fn display_previous_frame(&mut self, pic: Picture, cbs: &dyn InputDecoderCallbacks) {
        let vout_id = match &self.category_state {
            CategoryOutputState::Video(v) => v.vout_id,
            _ => None,
        };
        if let Some(id) = vout_id {
            self.sink.vout_put_picture(id, pic);
            self.sink.vout_next_picture(id, 1);
            cbs.frame_previous_status(0);
        }
    }

    fn stop_frame_next_locked(&mut self) {
        if let CategoryOutputState::Video(v) = &mut self.category_state {
            v.pf.reset();
            v.pf_pts = VLC_TICK_INVALID;
        }
        if self.frames_countdown == -1 {
            self.frames_countdown = 0;
        }
    }

    fn video_drained(&mut self, cbs: &dyn InputDecoderCallbacks) {
        let (vout_id, pf_empty_check, seek_steps) = match &mut self.category_state {
            CategoryOutputState::Video(v) => {
                v.drained = true;
                let empty = v.vout_id.is_none_or(|id| self.sink.vout_is_empty(id));
                let mut steps = DEC_PF_SEEK_STEPS_NONE;
                if self.frames_countdown == -1 {
                    let (_, s) = v.pf.add_pic(None, &mut v.pf_pts);
                    steps = s;
                }
                (v.vout_id, empty, steps)
            }
            _ => return,
        };

        if self.frames_countdown > 0 && vout_id.is_some() && pf_empty_check {
            self.frames_countdown = 0;
            cbs.frame_next_status(-1);
        } else if self.frames_countdown == -1 && seek_steps != DEC_PF_SEEK_STEPS_NONE {
            self.seek_previous_frame(seek_steps, true, cbs);
        }
    }

    fn get_cc_desc_locked(&mut self) -> SubdecDesc {
        if !self.cc.desc_changed {
            return SubdecDesc::default();
        }
        self.cc.desc_changed = false;

        let Some((_max_channels, bitmap)) = get_cc_channels(self.cc.selected_codec, &self.cc.desc)
        else {
            return SubdecDesc::default();
        };

        if bitmap == 0 {
            return SubdecDesc::default();
        }

        let prefix = if self.cc.selected_codec == VLC_CODEC_CEA608 {
            "Closed captions"
        } else {
            "DTVCC Closed captions"
        };

        let mut fmt_array = Vec::with_capacity(bitmap.count_ones() as usize);
        let mut remaining = bitmap;
        let mut i = 0u32;
        while remaining > 0 {
            if (remaining & 1) != 0 {
                let mut fmt = EsFormat::new(EsCategory::Spu, self.cc.selected_codec);
                fmt.id = (i + 1) as i32;
                fmt.cc.channel = i;
                fmt.cc.reorder_depth = self.cc.desc.i_reorder_depth;
                fmt.description = Some(format!("{prefix} {}", fmt.id));
                fmt_array.push(fmt);
            }
            remaining >>= 1;
            i += 1;
        }

        SubdecDesc { fmt_array }
    }

    fn get_status_locked(&mut self) -> InputDecoderStatus {
        let mut changed = self.b_fmt_description;
        self.b_fmt_description = false;

        if changed && self.fmt.cat == EsCategory::Unknown {
            changed = false;
        }

        let (format_fmt, format_meta) = if changed {
            (Some(self.fmt.clone()), self.description.clone())
        } else {
            (None, None)
        };

        let subdec_desc = self.get_cc_desc_locked();
        InputDecoderStatus {
            format_changed: changed,
            format_fmt,
            format_meta,
            subdec_desc,
        }
    }

    fn is_drained_locked(&self) -> bool {
        if self.b_draining {
            return false;
        }
        if self.sout_input_id.is_some() {
            return true;
        }
        match &self.category_state {
            CategoryOutputState::Video(v) => {
                if let Some(vout_id) = v.vout_id {
                    self.sink.vout_is_empty(vout_id)
                        && (v.fade_out == 0 || !v.started || !self.sink.vout_is_fading_out(vout_id))
                } else {
                    true
                }
            }
            CategoryOutputState::Audio(a) => {
                if let Some(stream_id) = a.stream_id {
                    self.sink.aout_is_drained(stream_id)
                } else {
                    true
                }
            }
            CategoryOutputState::Spu(_) | CategoryOutputState::Other => true,
        }
    }

    fn send_substream(&mut self, cc_frame: Option<(VlcFrame, DecoderCcDesc)>) {
        let Some((p_cc, desc)) = cc_frame else {
            return;
        };
        if !self.sink.sout_wants_substreams() {
            return;
        }
        if self.cc.sout_input_id.is_none() && self.cc.b_sout_created {
            return;
        }
        if !self.cc.b_sout_created {
            let mut ccfmt = EsFormat::new(EsCategory::Spu, VLC_CODEC_CEA608);
            ccfmt.group = self.fmt.group;
            ccfmt.cc.reorder_depth = desc.i_reorder_depth;
            let es_id = format!("{}/cc", self.str_id);
            let sout_id = self.sink.sout_input_new(&ccfmt, &es_id);
            self.cc.sout_es_id = Some(es_id);
            self.cc.sout_input_id = sout_id;
            self.cc.b_sout_created = true;
        }
        if let Some(sout_id) = self.cc.sout_input_id {
            let _ = self.sink.sout_input_send(sout_id, p_cc);
        }
    }

    fn process_sout(&mut self, mut frame: Option<VlcFrame>) {
        let mut pktz = match self.dec_module.take() {
            Some(m) => m,
            None => return,
        };

        let sout_frames = pktz.packetize(frame.take(), &mut self.dec_fmt_out);
        let cc_from_pktz = pktz.get_cc();
        self.dec_module = Some(pktz);

        for sout_frame in sout_frames {
            if self.sout_input_id.is_none() {
                self.update_format_locked();
                self.fmt.group = self.dec_fmt_in.group;
                self.fmt.id = self.dec_fmt_in.id;
                if let Some(lang) = &self.dec_fmt_in.language {
                    self.fmt.language = Some(lang.clone());
                }
                self.sout_input_id = self.sink.sout_input_new(&self.fmt, &self.str_id);
                if self.sout_input_id.is_none() {
                    self.error = true;
                    return;
                }
            }

            self.send_substream(cc_from_pktz.clone());

            if let Some(sout_id) = self.sout_input_id {
                if self.sink.sout_input_send(sout_id, sout_frame).is_err() {
                    self.error = true;
                    return;
                }
            }
        }
    }

    fn update_audio_format(&mut self) -> VlcResult<()> {
        if let CategoryOutputState::Audio(a) = &mut self.category_state {
            if let (Some(aout_id), Some(stream_id)) = (a.aout_id, a.stream_id) {
                if !self.dec_fmt_out.audio.is_identical(&self.fmt.audio)
                    || self.dec_fmt_out.codec != self.dec_fmt_out.audio.format
                    || self.dec_fmt_out.profile != self.fmt.profile
                {
                    a.stream_id = None;
                    a.aout_id = None;
                    self.sink.put_aout(aout_id, stream_id);
                }
            }
        }

        if self
            .dec_fmt_in
            .audio_replay_gain
            .differs(&self.fmt.audio_replay_gain)
        {
            self.dec_fmt_out.audio_replay_gain = self.dec_fmt_in.audio_replay_gain;
            let has_aout = matches!(&self.category_state, CategoryOutputState::Audio(a) if a.aout_id.is_some());
            if has_aout {
                self.fmt.audio_replay_gain = self.dec_fmt_in.audio_replay_gain;
            }
        }

        let need_aout = matches!(&self.category_state, CategoryOutputState::Audio(a) if a.aout_id.is_none());
        if need_aout {
            self.dec_fmt_out.audio.format = self.dec_fmt_out.codec;
            let mut format = self.dec_fmt_out.audio.clone();
            format.prepare();

            if self.force_dolby_surround != 0 && format.physical_channels == AOUT_CHANS_STEREO {
                if self.force_dolby_surround == FORCE_DOLBY_ON {
                    format.chan_mode |= AOUT_CHANMODE_DOLBYSTEREO;
                } else if self.force_dolby_surround == FORCE_DOLBY_OFF {
                    format.chan_mode &= !AOUT_CHANMODE_DOLBYSTEREO;
                }
            }

            let res = self.sink.get_aout(&format, self.dec_fmt_out.profile);
            let (aout_id, stream_id) = match res {
                Some((a_id, s_id)) => (Some(a_id), Some(s_id)),
                None => (None, None),
            };

            if let CategoryOutputState::Audio(a) = &mut self.category_state {
                a.aout_id = aout_id;
                a.stream_id = stream_id;
                a.drained = false;
            }

            self.update_format_locked();
            self.fmt.audio.prepare();

            if aout_id.is_none() {
                return Err(VlcError::Generic("failed to acquire audio output".to_string()));
            }

            self.dec_fmt_out.audio.bytes_per_frame = self.fmt.audio.bytes_per_frame;
            self.dec_fmt_out.audio.bits_per_sample = self.fmt.audio.bits_per_sample;
            self.dec_fmt_out.audio.frame_length = self.fmt.audio.frame_length;

            self.reapply_out_state();
        }
        Ok(())
    }

    fn create_vout_if_needed(&mut self) -> VlcResult<bool> {
        let existing_vout = match &self.category_state {
            CategoryOutputState::Video(v) => v.vout_id,
            _ => return Err(VlcError::InvalidArg("not a video decoder".to_string())),
        };

        let (need_vout, need_pool) =
            video_vout_needs_update(&self.dec_fmt_out, &self.fmt, existing_vout.is_some());

        if !need_vout && !need_pool {
            return Ok(false);
        }

        if let CategoryOutputState::Video(v) = &mut self.category_state {
            v.vout_id = None;
            v.started = false;
        }

        let (new_vout, order, _state) = self.sink.request_vout(existing_vout, None, 0);

        if let CategoryOutputState::Video(v) = &mut self.category_state {
            v.vout_id = new_vout;
            v.vout_order = order;
            if need_pool {
                v.pool_capacity = 0;
            }
        }

        self.update_format_locked();
        self.fmt.video.chroma = self.dec_fmt_out.codec;

        if new_vout.is_none() {
            return Err(VlcError::Generic("failed to create video output".to_string()));
        }

        Ok(true)
    }

    fn update_video_format(
        &mut self,
        has_vctx: bool,
        cbs: &dyn InputDecoderCallbacks,
    ) -> VlcResult<()> {
        let created = self.create_vout_if_needed()?;
        let cur_vctx = match &self.category_state {
            CategoryOutputState::Video(v) => v.has_vctx,
            _ => return Err(VlcError::InvalidArg("not a video decoder".to_string())),
        };
        if !created && cur_vctx == has_vctx {
            return Ok(());
        }

        let (vout_id, fade_in) = match &mut self.category_state {
            CategoryOutputState::Video(v) => {
                v.has_vctx = has_vctx;
                if v.pool_capacity == 0 {
                    v.pool_capacity = compute_video_pool_count(
                        self.dec_fmt_in.codec,
                        self.extra_picture_buffers,
                    );
                }
                v.started = false;
                (v.vout_id, v.fade_in)
            }
            _ => unreachable!(),
        };

        let (req_vout, _order, vout_state) =
            self.sink
                .request_vout(vout_id, Some(&self.dec_fmt_out.video), fade_in);

        if let Some(p_vout) = req_vout {
            if let CategoryOutputState::Video(v) = &mut self.category_state {
                v.vout_id = Some(p_vout);
                v.started = true;
            }
            if vout_state == InputResourceVoutState::Started {
                self.reapply_out_state();
                let vout_order = match &self.category_state {
                    CategoryOutputState::Video(v) => v.vout_order,
                    _ => VoutOrder::None,
                };
                cbs.on_vout_started(p_vout, vout_order);
            }
            Ok(())
        } else {
            if vout_state == InputResourceVoutState::Stopped {
                if let Some(old_id) = vout_id {
                    cbs.on_vout_stopped(old_id);
                }
            }
            self.fmt = EsFormat::new(self.cat, VLC_CODEC_UNKNOWN);
            if let CategoryOutputState::Video(v) = &mut self.category_state {
                v.has_vctx = false;
            }
            Err(VlcError::Generic("vout start failed".to_string()))
        }
    }

    /// Mirrors `ModuleThread_GetDecoderDevice` HDR mastering/lighting update path.
    fn get_decoder_device(&mut self) -> VlcResult<Option<u64>> {
        if self.cat != EsCategory::Video {
            return Err(VlcError::InvalidArg("not a video decoder".to_string()));
        }
        if !self.hw_dec {
            return Ok(None);
        }
        let created = self.create_vout_if_needed()?;
        let vout_id = match &self.category_state {
            CategoryOutputState::Video(v) => v.vout_id,
            _ => None,
        };
        if created {
            return Ok(vout_id);
        }
        let need_format_update = self.dec_fmt_out.video.mastering != self.fmt.video.mastering
            || self.dec_fmt_out.video.lighting != self.fmt.video.lighting;
        if need_format_update {
            self.update_format_locked();
        }
        Ok(vout_id)
    }

    fn flush_decoder_and_packetizer(&mut self) {
        if let Some(pktz) = &mut self.pktz_module {
            pktz.flush();
        }
        if let Some(dec) = &mut self.dec_module {
            dec.flush();
        }
        self.error = false;
    }

    fn reload_decoder(&mut self, fmt: &EsFormat, reload: ReloadRequest, factory: &dyn DecoderFactory) -> VlcResult<()> {
        let fmt_in = fmt.clone();
        self.dec_module = None;
        self.error = false;

        if reload == ReloadRequest::DecoderAout {
            if let CategoryOutputState::Audio(a) = &mut self.category_state {
                let aout_id = a.aout_id.take();
                let stream_id = a.stream_id.take();
                if let (Some(a_id), Some(s_id)) = (aout_id, stream_id) {
                    self.sink.put_aout(a_id, s_id);
                }
            }
        }

        match factory.open_decoder(&fmt_in, false) {
            Ok((module, fmt_out)) => {
                self.dec_fmt_in = fmt_in;
                self.dec_fmt_out = fmt_out;
                self.dec_module = Some(module);
                Ok(())
            }
            Err(e) => {
                self.error = true;
                Err(e)
            }
        }
    }
}

// ============================================================================
// DecoderShared Orchestration (Locking, Waiting, Playback, CC Routing, Thread)
// ============================================================================

fn wait_unblock_guard<'a>(
    shared: &'a DecoderShared,
    mut guard: std::sync::MutexGuard<'a, DecoderInner>,
    date: VlcTick,
) -> (std::sync::MutexGuard<'a, DecoderInner>, VlcResult<()>) {
    if guard.b_waiting {
        guard.b_has_data = true;
        shared.wait_acknowledge.notify_all();
    }

    while guard.b_waiting && guard.b_has_data && !guard.flushing {
        guard = shared.wait_request.wait(guard).unwrap_or_else(|p| p.into_inner());
    }

    if !guard.out_started {
        guard.out_started = true;
        let first_ts = if guard.out_first_ts != VLC_TICK_INVALID {
            guard.out_first_ts
        } else {
            date
        };
        guard.out_first_ts = VLC_TICK_INVALID;
        guard.clock_ticks = guard.clock_ticks.saturating_add(1);
        let now = guard.clock_ticks;
        guard.sink.clock_start(now, first_ts);
    }

    if guard.flushing {
        guard.b_has_data = false;
        shared.wait_acknowledge.notify_all();
        return (guard, Err(VlcError::NotFound("flushed while waiting".to_string())));
    }

    (guard, Ok(()))
}

fn play_cc_locked(shared: &DecoderShared, inner: &mut DecoderInner, cc_frame: VlcFrame, desc: &DecoderCcDesc) {
    if inner.flushing || inner.aborting {
        return;
    }

    let mut subdecs = shared.subdecs_lock.lock().unwrap_or_else(|p| p.into_inner());
    if inner.cc.desc != *desc {
        inner.cc.desc = *desc;
        inner.cc.desc_changed = true;
    }

    if inner.cc.count == 0 {
        return;
    }

    let mut cc_idx = 0usize;
    let total_cc = inner.cc.count;
    let mut pending_frame = Some(cc_frame);

    for sub in &subdecs.list {
        let mut sub_inner = sub.inner.lock().unwrap_or_else(|p| p.into_inner());
        if !sub_decoder_is_cc(&sub_inner.dec_fmt_in) {
            continue;
        }
        cc_idx += 1;
        if cc_idx == total_cc {
            if let Some(f) = pending_frame.take() {
                sub_inner.fifo.put(f);
                sub.wait_fifo.notify_all();
            }
        } else if let Some(ref f) = pending_frame {
            sub_inner.fifo.put(f.clone());
            sub.wait_fifo.notify_all();
        }
    }
    let _ = &mut subdecs;
}

fn handle_previous_frame<'a>(
    shared: &'a DecoderShared,
    mut guard: std::sync::MutexGuard<'a, DecoderInner>,
    pic: Picture,
) -> (std::sync::MutexGuard<'a, DecoderInner>, Option<Picture>) {
    let (resolved, seek_steps) = match &mut guard.category_state {
        CategoryOutputState::Video(v) => v.pf.add_pic(Some(pic), &mut v.pf_pts),
        _ => return (guard, None),
    };

    let mut resume_pic = None;
    let mut found_prev = false;
    if let Some((prev, resume)) = resolved {
        guard.b_first = false;
        guard.display_previous_frame(prev, shared.cbs.as_ref());
        resume_pic = Some(resume);
        found_prev = true;
    }

    if seek_steps != DEC_PF_SEEK_STEPS_NONE {
        guard.seek_previous_frame(seek_steps, !found_prev, shared.cbs.as_ref());
    }

    if resume_pic.is_none() {
        return (guard, None);
    }

    while guard.frames_countdown == -1 {
        let pf_active = matches!(
            &guard.category_state,
            CategoryOutputState::Video(v) if v.pf.is_active()
        );
        if pf_active {
            break;
        }
        guard = shared.wait_fifo.wait(guard).unwrap_or_else(|p| p.into_inner());
    }

    let pf_active = matches!(
        &guard.category_state,
        CategoryOutputState::Video(v) if v.pf.is_active()
    );
    if pf_active {
        return (guard, None);
    }

    (guard, resume_pic)
}

fn play_video<'a>(
    shared: &'a DecoderShared,
    mut guard: std::sync::MutexGuard<'a, DecoderInner>,
    mut pic: Picture,
) -> (std::sync::MutexGuard<'a, DecoderInner>, VlcResult<()>) {
    if pic.date == VLC_TICK_INVALID {
        return (guard, Err(VlcError::Generic("non-dated video buffer".to_string())));
    }

    if guard.flushing || guard.aborting {
        return (guard, Ok(()));
    }

    let vout_id = match &guard.category_state {
        CategoryOutputState::Video(v) => v.vout_id,
        _ => return (guard, Err(VlcError::InvalidArg("not video".to_string()))),
    };

    let prerolled = guard.preroll_end != PREROLL_NONE;
    if prerolled && guard.preroll_end > pic.date {
        return (guard, Ok(()));
    }
    guard.preroll_end = PREROLL_NONE;
    if prerolled {
        if let Some(id) = vout_id {
            guard.sink.vout_flush_all(id);
        }
    }

    let pf_active = matches!(
        &guard.category_state,
        CategoryOutputState::Video(v) if v.pf.is_active()
    );
    if guard.paused && vout_id.is_some() && pf_active {
        let (g, maybe_pic) = handle_previous_frame(shared, guard, pic);
        guard = g;
        match maybe_pic {
            Some(p) => pic = p,
            None => return (guard, Err(VlcError::NotFound("consumed by prevframe".to_string()))),
        }
    }

    if guard.b_first && guard.b_waiting {
        guard.b_first = false;
        guard.out_first_ts = pic.date;
        pic.force = true;
    } else {
        let (g, res) = wait_unblock_guard(shared, guard, pic.date);
        guard = g;
        if let Err(e) = res {
            return (guard, Err(e));
        }
    }

    let Some(vout_id) = (match &guard.category_state {
        CategoryOutputState::Video(v) => v.vout_id,
        _ => None,
    }) else {
        return (guard, Err(VlcError::Generic("missing vout".to_string())));
    };

    if let CategoryOutputState::Video(v) = &mut guard.category_state {
        v.fade_in = 0;
    }

    if guard.output_paused && guard.frames_countdown > 0 {
        guard.frames_countdown -= 1;
        guard.sink.vout_put_picture(vout_id, pic);
        shared.cbs.frame_next_status(0);
        return (guard, Ok(()));
    }

    if pic.still {
        guard.sink.vout_flush(vout_id, pic.date);
    }
    guard.sink.vout_put_picture(vout_id, pic);
    (guard, Ok(()))
}

fn queue_video<'a>(
    shared: &'a DecoderShared,
    guard: std::sync::MutexGuard<'a, DecoderInner>,
    pic: Picture,
) -> std::sync::MutexGuard<'a, DecoderInner> {
    if guard.input_type == InputType::Thumbnailing {
        let mut guard = guard;
        if guard.b_first {
            shared.cbs.on_thumbnail_ready(&pic);
        }
        guard.b_first = false;
        return guard;
    }

    let (mut guard, res) = play_video(shared, guard, pic);
    let (mut displayed, mut vout_lost, mut vout_late) = (0u32, 0u32, 0u32);
    if let CategoryOutputState::Video(v) = &guard.category_state {
        if let Some(vout_id) = v.vout_id {
            (displayed, vout_lost, vout_late) = guard.sink.vout_get_reset_statistic(vout_id);
        }
    }
    if res.is_err() {
        vout_lost += 1;
    }
    shared
        .cbs
        .on_new_video_stats(1, vout_lost, displayed, vout_late);
    guard
}

fn play_audio<'a>(
    shared: &'a DecoderShared,
    mut guard: std::sync::MutexGuard<'a, DecoderInner>,
    frame: VlcFrame,
) -> (std::sync::MutexGuard<'a, DecoderInner>, VlcResult<()>) {
    if frame.pts == VLC_TICK_INVALID {
        return (guard, Err(VlcError::Generic("non-dated audio buffer".to_string())));
    }

    let stream_id = match &guard.category_state {
        CategoryOutputState::Audio(a) => a.stream_id,
        _ => None,
    };
    let Some(stream_id) = stream_id else {
        return (guard, Err(VlcError::Generic("discarded audio buffer".to_string())));
    };

    if guard.flushing || guard.aborting {
        return (guard, Ok(()));
    }

    let prerolled = guard.preroll_end != PREROLL_NONE;
    if prerolled && guard.preroll_end > frame.pts {
        return (guard, Ok(()));
    }
    guard.preroll_end = PREROLL_NONE;
    if prerolled {
        guard.sink.aout_flush(stream_id);
    }

    let pts = frame.pts;
    let (g, res) = wait_unblock_guard(shared, guard, pts);
    guard = g;
    if let Err(e) = res {
        return (guard, Err(e));
    }

    match guard.sink.aout_play(stream_id, frame) {
        AoutPlayStatus::Success => {}
        AoutPlayStatus::Changed => {
            let _ = shared.reload.compare_exchange(
                ReloadRequest::NoRequest as i32,
                ReloadRequest::Decoder as i32,
                Ordering::SeqCst,
                Ordering::SeqCst,
            );
        }
        AoutPlayStatus::Failed => {
            shared
                .reload
                .store(ReloadRequest::DecoderAout as i32, Ordering::SeqCst);
        }
    }
    (guard, Ok(()))
}

fn queue_audio<'a>(
    shared: &'a DecoderShared,
    guard: std::sync::MutexGuard<'a, DecoderInner>,
    frame: VlcFrame,
) -> std::sync::MutexGuard<'a, DecoderInner> {
    let (mut guard, res) = play_audio(shared, guard, frame);
    let (mut aout_lost, mut played) = (0u32, 0u32);
    if let CategoryOutputState::Audio(a) = &guard.category_state {
        if let Some(stream_id) = a.stream_id {
            (aout_lost, played) = guard.sink.aout_get_reset_stats(stream_id);
        }
    }
    if res.is_err() {
        aout_lost += 1;
    }
    shared.cbs.on_new_audio_stats(1, aout_lost, played);
    guard
}

fn queue_spu<'a>(
    shared: &'a DecoderShared,
    mut guard: std::sync::MutexGuard<'a, DecoderInner>,
    mut subpic: Subpicture,
) -> std::sync::MutexGuard<'a, DecoderInner> {
    // Ensure SPU channel is bound to the active vout (`ModuleThread_NewSpuBuffer`).
    let mut held_vout = None;
    for _ in 0..DECODER_SPU_VOUT_MAX_ATTEMPTS {
        if guard.error {
            break;
        }
        held_vout = guard.sink.hold_vout();
        if held_vout.is_some() {
            break;
        }
    }

    if let Some(p_vout) = held_vout {
        let existing = match &guard.category_state {
            CategoryOutputState::Spu(s) => s.vout_id,
            _ => None,
        };
        if existing != Some(p_vout) {
            if let Some(old_vout) = existing {
                shared.cbs.on_vout_stopped(old_vout);
                let inner = &mut *guard;
                if let CategoryOutputState::Spu(s) = &mut inner.category_state {
                    if s.channel != VOUT_SPU_CHANNEL_INVALID {
                        inner.sink.vout_unregister_spu_channel(old_vout, s.channel);
                    }
                    s.vout_id = None;
                }
            }
            let (channel, order) = guard.sink.vout_register_spu_channel(p_vout);
            if channel != VOUT_SPU_CHANNEL_INVALID {
                if let CategoryOutputState::Spu(s) = &mut guard.category_state {
                    s.channel = channel;
                    s.order = 0;
                    s.vout_id = Some(p_vout);
                }
                guard.reapply_out_state();
                shared.cbs.on_vout_started(p_vout, order);
            }
        }
        if let CategoryOutputState::Spu(s) = &mut guard.category_state {
            subpic.channel = s.channel;
            subpic.order = s.order;
            s.order += 1;
        }
    } else {
        let inner = &mut *guard;
        if let CategoryOutputState::Spu(s) = &mut inner.category_state {
            if let Some(old_vout) = s.vout_id.take() {
                shared.cbs.on_vout_stopped(old_vout);
                if s.channel != VOUT_SPU_CHANNEL_INVALID {
                    inner.sink.vout_unregister_spu_channel(old_vout, s.channel);
                    s.channel = VOUT_SPU_CHANNEL_INVALID;
                }
            }
        }
        return guard;
    }

    // Preroll check & playback (`ModuleThread_QueueSpu` / `ModuleThread_PlaySpu`).
    if subpic.start != VLC_TICK_INVALID
        && subpic.start < guard.preroll_end
        && (subpic.stop == VLC_TICK_INVALID || subpic.stop < guard.preroll_end)
    {
        return guard;
    }
    if subpic.start == VLC_TICK_INVALID {
        return guard;
    }

    let start = subpic.start;
    let (g, res) = wait_unblock_guard(shared, guard, start);
    guard = g;
    if res.is_err() {
        return guard;
    }

    if let CategoryOutputState::Spu(s) = &guard.category_state {
        if let Some(vout_id) = s.vout_id {
            guard.sink.vout_put_subpicture(vout_id, subpic);
        }
    }
    guard
}

fn dispatch_decoded_outputs<'a>(
    shared: &'a DecoderShared,
    mut guard: std::sync::MutexGuard<'a, DecoderInner>,
    outputs: Vec<DecodedOutput>,
) -> std::sync::MutexGuard<'a, DecoderInner> {
    for out in outputs {
        match out {
            DecodedOutput::Video(pic) => {
                if guard.cat == EsCategory::Video && guard.input_type != InputType::Thumbnailing {
                    let _ = guard.update_video_format(false, shared.cbs.as_ref());
                }
                guard = queue_video(shared, guard, pic);
            }
            DecodedOutput::Audio(frame) => {
                if guard.cat == EsCategory::Audio {
                    let _ = guard.update_audio_format();
                }
                guard = queue_audio(shared, guard, frame);
            }
            DecodedOutput::Spu(subpic) => {
                guard = queue_spu(shared, guard, subpic);
            }
            DecodedOutput::Cc { frame, desc } => {
                let pktz_has_cc = guard.has_packetizer;
                if guard.cc.b_supported && !pktz_has_cc {
                    play_cc_locked(shared, &mut guard, frame, &desc);
                }
            }
        }
    }
    guard
}

fn decode_block<'a>(
    shared: &'a DecoderShared,
    mut guard: std::sync::MutexGuard<'a, DecoderInner>,
    frame: Option<VlcFrame>,
) -> std::sync::MutexGuard<'a, DecoderInner> {
    let mut dec = match guard.dec_module.take() {
        Some(m) => m,
        None => return guard,
    };

    let mut fmt_out = guard.dec_fmt_out.clone();
    let frame_flags = frame.as_ref().map_or(0, |f| f.flags);
    let mut frame_for_reload = frame.clone();
    let (status, outputs) = dec.decode(frame, &mut fmt_out);
    guard.dec_fmt_out = fmt_out;
    guard.dec_module = Some(dec);

    guard = dispatch_decoded_outputs(shared, guard, outputs);

    match status {
        DecoderDecodeStatus::Success => {}
        DecoderDecodeStatus::Critical => {
            guard.error = true;
        }
        DecoderDecodeStatus::Reload => {
            let _ = shared.reload.compare_exchange(
                ReloadRequest::NoRequest as i32,
                ReloadRequest::Decoder as i32,
                Ordering::SeqCst,
                Ordering::SeqCst,
            );
            if let Some(ref mut f) = frame_for_reload {
                if (frame_flags & BLOCK_FLAG_CORE_PRIVATE_RELOADED) == 0 {
                    f.flags |= BLOCK_FLAG_CORE_PRIVATE_RELOADED;
                    guard = process_input(shared, guard, Some(f.clone()));
                }
            }
        }
    }
    guard
}

fn process_input<'a>(
    shared: &'a DecoderShared,
    mut guard: std::sync::MutexGuard<'a, DecoderInner>,
    mut frame: Option<VlcFrame>,
) -> std::sync::MutexGuard<'a, DecoderInner> {
    if guard.error {
        return guard;
    }

    let reload = ReloadRequest::from_i32(
        shared
            .reload
            .swap(ReloadRequest::NoRequest as i32, Ordering::SeqCst),
    );
    if reload != ReloadRequest::NoRequest {
        let fmt_in = guard.dec_fmt_in.clone();
        if guard
            .reload_decoder(&fmt_in, reload, shared.factory.as_ref())
            .is_err()
        {
            return guard;
        }
    }

    let mut packetize = guard.has_packetizer;
    if let Some(ref f) = frame {
        if f.data.is_empty() {
            return guard;
        }
        decoder_update_preroll(&mut guard.preroll_end, f);
        if (f.flags & BLOCK_FLAG_CORE_PRIVATE_RELOADED) != 0 {
            packetize = false;
        }
    }

    if guard.is_sout {
        guard.process_sout(frame);
        return guard;
    }

    if packetize {
        let is_drain = frame.is_none();
        let mut pktz = match guard.pktz_module.take() {
            Some(p) => p,
            None => return decode_block(shared, guard, frame),
        };
        let mut pktz_fmt_out = guard.pktz_fmt_out.clone();
        let packetized_frames = pktz.packetize(frame.take(), &mut pktz_fmt_out);
        let pktz_cc = pktz.get_cc();
        guard.pktz_fmt_out = pktz_fmt_out;
        guard.pktz_module = Some(pktz);

        for p_frame in packetized_frames {
            if !guard.dec_fmt_in.is_similar(&guard.pktz_fmt_out) {
                guard = decode_block(shared, guard, None);
                let new_fmt = guard.pktz_fmt_out.clone();
                if guard
                    .reload_decoder(&new_fmt, ReloadRequest::Decoder, shared.factory.as_ref())
                    .is_err()
                {
                    return guard;
                }
            }

            if guard.cc.b_supported {
                if let Some((ref cc_frame, ref cc_desc)) = pktz_cc {
                    play_cc_locked(shared, &mut guard, cc_frame.clone(), cc_desc);
                }
            }

            guard = decode_block(shared, guard, Some(p_frame));
            if guard.error {
                return guard;
            }
        }

        if is_drain {
            guard = decode_block(shared, guard, None);
        }
    } else {
        guard = decode_block(shared, guard, frame);
    }

    guard
}

fn decoder_thread_loop(shared: Arc<DecoderShared>) {
    let mut guard = shared.inner.lock().unwrap_or_else(|p| p.into_inner());

    while !guard.aborting || guard.flushing {
        if guard.flushing {
            guard.flush_decoder_and_packetizer();
            guard.flushing = false;
            guard.out_started = false;
            guard.out_first_ts = VLC_TICK_INVALID;
            guard.preroll_end = PREROLL_NONE;
            continue;
        }

        if guard.paused != guard.output_paused || guard.pause_date != guard.output_pause_date {
            if guard.paused != guard.output_paused {
                let paused = guard.paused;
                let pause_date = guard.pause_date;
                guard.change_output_pause(paused, pause_date);
            }
            guard.output_pause_date = guard.pause_date;
            shared
                .cbs
                .on_output_paused(guard.paused, guard.pause_date);
            if guard.paused && guard.cat == EsCategory::Video && guard.frames_countdown != 0 {
                guard.paused_for_next_frame(shared.cbs.as_ref());
            }
            continue;
        }

        if (guard.rate - guard.output_rate).abs() > f32::EPSILON {
            let rate = guard.rate;
            guard.change_output_rate(rate);
            continue;
        }

        if guard.delay != guard.output_delay {
            let delay = guard.delay;
            guard.change_output_delay(delay);
            continue;
        }

        if guard.paused && guard.frames_countdown == 0 {
            guard.b_idle = true;
            shared.wait_acknowledge.notify_all();
            guard = shared.wait_fifo.wait(guard).unwrap_or_else(|p| p.into_inner());
            guard.b_idle = false;
            continue;
        }

        shared.wait_fifo.notify_all();

        let frame = guard.fifo.dequeue();
        if frame.is_none() && !guard.b_draining {
            guard.b_idle = true;
            shared.wait_acknowledge.notify_all();
            if guard.cat == EsCategory::Video && guard.frames_countdown > 0 {
                shared.cbs.frame_next_need_data(true);
            }
            guard = shared.wait_fifo.wait(guard).unwrap_or_else(|p| p.into_inner());
            guard.b_idle = false;
            continue;
        }

        let was_drain_frame = frame.is_none();
        guard = process_input(&shared, guard, frame);

        if guard.b_draining && was_drain_frame {
            guard.b_draining = false;
            match guard.cat {
                EsCategory::Audio => {
                    if let CategoryOutputState::Audio(a) = &mut guard.category_state {
                        if let Some(stream_id) = a.stream_id {
                            if !a.drained {
                                a.drained = true;
                                guard.sink.aout_drain(stream_id);
                            }
                        }
                    }
                }
                EsCategory::Video => {
                    guard.video_drained(shared.cbs.as_ref());
                }
                _ => {}
            }
        }

        shared.wait_acknowledge.notify_all();
    }
}

// ============================================================================
// Public `VlcInputDecoder` API (`vlc_input_decoder_*`)
// ============================================================================

/// Pure-Rust representation of `vlc_input_decoder_t` from `src/input/decoder.c`.
pub struct VlcInputDecoder {
    shared: Arc<DecoderShared>,
    thread: Option<JoinHandle<()>>,
}

impl VlcInputDecoder {
    /// Creates a new input decoder (`vlc_input_decoder_New` / `decoder_New`).
    pub fn new(
        cfg: InputDecoderConfig,
        factory: Arc<dyn DecoderFactory>,
        sink: Box<dyn DecoderOutputSink>,
    ) -> VlcResult<Self> {
        Self::new_internal(cfg, factory, sink, None, true)
    }

    /// Creates a synchronous/step-driven decoder without spawning a background OS thread
    /// (useful for deterministic unit tests and synchronous stream-output pipelines).
    pub fn new_without_thread(
        cfg: InputDecoderConfig,
        factory: Arc<dyn DecoderFactory>,
        sink: Box<dyn DecoderOutputSink>,
    ) -> VlcResult<Self> {
        Self::new_internal(cfg, factory, sink, None, false)
    }

    /// Simplified constructor matching `vlc_input_decoder_Create`.
    pub fn create(
        fmt: EsFormat,
        es_id: impl Into<String>,
        has_clock: bool,
        hw_dec: bool,
        factory: Arc<dyn DecoderFactory>,
        sink: Box<dyn DecoderOutputSink>,
    ) -> VlcResult<Self> {
        let mut cfg = InputDecoderConfig::new(fmt, es_id);
        cfg.has_clock = has_clock;
        cfg.hw_dec = hw_dec;
        Self::new(cfg, factory, sink)
    }

    fn new_internal(
        cfg: InputDecoderConfig,
        factory: Arc<dyn DecoderFactory>,
        sink: Box<dyn DecoderOutputSink>,
        master_dec: Option<Arc<DecoderShared>>,
        spawn_thread: bool,
    ) -> VlcResult<Self> {
        if cfg.input_type == InputType::Preparsing {
            return Err(VlcError::InvalidArg(
                "INPUT_TYPE_PREPARSING is invalid for input decoder".to_string(),
            ));
        }

        let cat = cfg.fmt.cat;
        if cat == EsCategory::Unknown {
            return Err(VlcError::Unsupported("unknown ES format".to_string()));
        }

        // Load packetizer if input is not packetized and not in sout mode.
        let mut pktz_module = None;
        let mut pktz_fmt_in = EsFormat::default();
        let mut pktz_fmt_out = cfg.fmt.clone();
        if !cfg.is_sout && !cfg.fmt.packetized {
            if let Ok((module, mut fmt_out)) = factory.open_decoder(&cfg.fmt, true) {
                fmt_out.packetized = true;
                pktz_fmt_in = cfg.fmt.clone();
                pktz_fmt_out = fmt_out;
                pktz_module = Some(module);
            }
        }

        let dec_fmt_in = if pktz_module.is_some() {
            pktz_fmt_out.clone()
        } else {
            cfg.fmt.clone()
        };

        let (dec_module, mut dec_fmt_out) = factory.open_decoder(&dec_fmt_in, cfg.is_sout)?;
        if dec_fmt_in.cat == EsCategory::Audio {
            dec_fmt_out
                .audio_replay_gain
                .merge_from(&dec_fmt_in.audio_replay_gain);
        }

        let category_state = match cat {
            EsCategory::Video => {
                let mut pf = DecoderPrevframe::default();
                pf.init();
                CategoryOutputState::Video(DecoderVideoState {
                    fade_in: cfg.video_fade_in,
                    pf,
                    pf_pts: VLC_TICK_INVALID,
                    ..DecoderVideoState::default()
                })
            }
            EsCategory::Audio => CategoryOutputState::Audio(DecoderAudioState::default()),
            EsCategory::Spu => CategoryOutputState::Spu(DecoderSpuState::default()),
            EsCategory::Data | EsCategory::Unknown => CategoryOutputState::Other,
        };

        let mut sink = sink;
        let mut sout_input_id = None;
        let mut error = false;
        if cfg.is_sout && cfg.fmt.packetized && cat != EsCategory::Video && cat != EsCategory::Audio {
            sout_input_id = sink.sout_input_new(&cfg.fmt, &cfg.str_id);
            if sout_input_id.is_none() {
                error = true;
            }
        }

        let cc = CcState {
            count: 0,
            selected_codec: if cfg.cc_decoder == 708 {
                VLC_CODEC_CEA708
            } else {
                VLC_CODEC_CEA608
            },
            b_supported: !cfg.is_sout,
            desc: DecoderCcDesc::default(),
            desc_changed: false,
            b_sout_created: false,
            sout_input_id: None,
            sout_es_id: None,
        };

        let has_packetizer = pktz_module.is_some();
        let inner = DecoderInner {
            cat,
            str_id: cfg.str_id,
            has_clock: cfg.has_clock,
            is_sout: cfg.is_sout,
            input_type: cfg.input_type,
            hw_dec: cfg.hw_dec,
            force_dolby_surround: cfg.force_dolby_surround,
            extra_picture_buffers: cfg.extra_picture_buffers,
            dec_fmt_in,
            dec_fmt_out,
            pktz_fmt_in,
            pktz_fmt_out,
            has_packetizer,
            fmt: EsFormat::new(cat, VLC_CODEC_UNKNOWN),
            b_fmt_description: false,
            description: None,
            dec_description: None,
            fifo: BlockFifo::new(),
            category_state,
            sout_input_id,
            preroll_end: PREROLL_NONE,
            pause_date: VLC_TICK_INVALID,
            output_pause_date: VLC_TICK_INVALID,
            delay: 0,
            output_delay: 0,
            rate: 1.0,
            output_rate: 1.0,
            frames_countdown: 0,
            paused: false,
            output_paused: false,
            error,
            b_waiting: false,
            b_first: true,
            b_has_data: false,
            out_started: false,
            out_first_ts: VLC_TICK_INVALID,
            flushing: false,
            b_draining: false,
            b_idle: false,
            aborting: false,
            cc,
            vbi_page: 100,
            vbi_opaque: true,
            clock_ticks: VLC_TICK_0,
            sink,
            dec_module: Some(dec_module),
            pktz_module,
        };

        let shared = Arc::new(DecoderShared {
            uid: NEXT_DECODER_UID.fetch_add(1, Ordering::Relaxed),
            inner: Mutex::new(inner),
            wait_request: Condvar::new(),
            wait_acknowledge: Condvar::new(),
            wait_fifo: Condvar::new(),
            reload: AtomicI32::new(ReloadRequest::NoRequest as i32),
            subdecs_lock: Mutex::new(SubdecRegistry::default()),
            mouse_lock: Mutex::new(None),
            cbs: cfg.cbs,
            factory,
            master_dec,
        });

        let thread = if spawn_thread && !cfg.is_sout {
            let thread_shared = Arc::clone(&shared);
            let name = decoder_thread_name(cat).to_string();
            let handle = thread::Builder::new()
                .name(name)
                .spawn(move || decoder_thread_loop(thread_shared))
                .map_err(|e| VlcError::Generic(format!("cannot spawn decoder thread: {e}")))?;
            Some(handle)
        } else {
            None
        };

        Ok(Self { shared, thread })
    }

    /// Mirrors `vlc_input_decoder_IsSynchronous`.
    pub fn is_synchronous(&self) -> bool {
        let inner = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        inner.is_synchronous()
    }

    /// Processes a single pending FIFO / state iteration synchronously (helpful when constructed
    /// via `new_without_thread` for deterministic testing).
    pub fn step_once(&self) -> bool {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if guard.aborting && !guard.flushing {
            return false;
        }
        if guard.flushing {
            guard.flush_decoder_and_packetizer();
            guard.flushing = false;
            guard.out_started = false;
            guard.out_first_ts = VLC_TICK_INVALID;
            guard.preroll_end = PREROLL_NONE;
            return true;
        }
        if guard.paused != guard.output_paused || guard.pause_date != guard.output_pause_date {
            if guard.paused != guard.output_paused {
                let paused = guard.paused;
                let pause_date = guard.pause_date;
                guard.change_output_pause(paused, pause_date);
            }
            guard.output_pause_date = guard.pause_date;
            self.shared
                .cbs
                .on_output_paused(guard.paused, guard.pause_date);
            if guard.paused && guard.cat == EsCategory::Video && guard.frames_countdown != 0 {
                guard.paused_for_next_frame(self.shared.cbs.as_ref());
            }
            return true;
        }
        if (guard.rate - guard.output_rate).abs() > f32::EPSILON {
            let rate = guard.rate;
            guard.change_output_rate(rate);
            return true;
        }
        if guard.delay != guard.output_delay {
            let delay = guard.delay;
            guard.change_output_delay(delay);
            return true;
        }
        if guard.paused && guard.frames_countdown == 0 {
            guard.b_idle = true;
            return false;
        }

        let frame = guard.fifo.dequeue();
        if frame.is_none() && !guard.b_draining {
            guard.b_idle = true;
            if guard.cat == EsCategory::Video && guard.frames_countdown > 0 {
                self.shared.cbs.frame_next_need_data(true);
            }
            return false;
        }

        let was_drain_frame = frame.is_none();
        guard = process_input(&self.shared, guard, frame);

        if guard.b_draining && was_drain_frame {
            guard.b_draining = false;
            match guard.cat {
                EsCategory::Audio => {
                    if let CategoryOutputState::Audio(a) = &mut guard.category_state {
                        if let Some(stream_id) = a.stream_id {
                            if !a.drained {
                                a.drained = true;
                                guard.sink.aout_drain(stream_id);
                            }
                        }
                    }
                }
                EsCategory::Video => {
                    guard.video_drained(self.shared.cbs.as_ref());
                }
                _ => {}
            }
        }
        self.shared.wait_acknowledge.notify_all();
        true
    }

    /// Mirrors `vlc_input_decoder_Decode`.
    pub fn decode(&self, frame: VlcFrame, do_pace: bool) {
        self.decode_with_status(frame, do_pace, None);
    }

    /// Mirrors `vlc_input_decoder_DecodeWithStatus`.
    pub fn decode_with_status(
        &self,
        mut frame: VlcFrame,
        do_pace: bool,
        status: Option<&mut InputDecoderStatus>,
    ) {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if guard.is_synchronous() {
            guard = process_input(&self.shared, guard, Some(frame));
            if let Some(st) = status {
                *st = guard.get_status_locked();
            }
            return;
        }

        if !do_pace {
            if guard.fifo.bytes() > DECODER_FIFO_MAX_BYTES {
                guard.fifo.empty();
                frame.flags |= BLOCK_FLAG_DISCONTINUITY;
            }
        } else if !guard.b_waiting && self.thread.is_some() {
            while guard.fifo.count() >= DECODER_FIFO_PACING_MAX_COUNT {
                guard = self
                    .shared
                    .wait_fifo
                    .wait(guard)
                    .unwrap_or_else(|p| p.into_inner());
            }
        }

        if guard.cat == EsCategory::Video && guard.fifo.is_empty() && guard.frames_countdown > 0 {
            self.shared.cbs.frame_next_need_data(false);
        }

        guard.fifo.put(frame);
        self.shared.wait_fifo.notify_all();
        if let Some(st) = status {
            *st = guard.get_status_locked();
        }
    }

    /// Mirrors `vlc_input_decoder_Drain`.
    pub fn drain(&self) {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if guard.is_synchronous() {
            drop(process_input(&self.shared, guard, None));
            return;
        }
        guard.b_draining = true;
        self.shared.wait_fifo.notify_all();
    }

    /// Mirrors `vlc_input_decoder_Flush`.
    pub fn flush(&self) {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        let cat = guard.cat;

        guard.fifo.empty();
        guard.flushing = true;
        guard.b_draining = false;

        if guard.paused
            && (cat == EsCategory::Video || cat == EsCategory::Spu)
            && guard.frames_countdown == 0
        {
            guard.frames_countdown = 1;
        }

        if let Some(sout_id) = guard.sout_input_id {
            guard.sink.sout_input_flush(sout_id);
        } else {
            let frames_countdown = guard.frames_countdown;
            let inner = &mut *guard;
            match &mut inner.category_state {
                CategoryOutputState::Audio(a) => {
                    a.drained = false;
                    if let Some(stream_id) = a.stream_id {
                        inner.sink.aout_flush(stream_id);
                    }
                }
                CategoryOutputState::Video(v) => {
                    v.drained = false;
                    v.fade_out = 0;
                    if let Some(vout_id) = v.vout_id {
                        if v.started && frames_countdown != -1 {
                            inner.sink.vout_flush_all(vout_id);
                        }
                    }
                    v.pf.flush();
                }
                CategoryOutputState::Spu(s) => {
                    if let Some(vout_id) = s.vout_id {
                        if s.channel != VOUT_SPU_CHANNEL_INVALID {
                            inner.sink.vout_flush_subpicture_channel(vout_id, s.channel);
                        }
                    }
                }
                CategoryOutputState::Other => {}
            }
        }
        self.shared.wait_fifo.notify_all();

        if guard.b_waiting && guard.b_has_data {
            self.shared.wait_request.notify_all();
            if self.thread.is_some() {
                while guard.b_has_data {
                    guard = self
                        .shared
                        .wait_acknowledge
                        .wait(guard)
                        .unwrap_or_else(|p| p.into_inner());
                }
            }
        }

        if guard.is_synchronous() {
            guard.flush_decoder_and_packetizer();
            guard.flushing = false;
            guard.preroll_end = PREROLL_NONE;
        }
    }

    /// Mirrors `vlc_input_decoder_IsDrained`.
    pub fn is_drained(&self) -> bool {
        let guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        guard.is_drained_locked()
    }

    /// Mirrors `vlc_input_decoder_IsEmpty`.
    pub fn is_empty(&self) -> bool {
        let guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if !guard.fifo.is_empty() {
            return false;
        }
        guard.is_drained_locked()
    }

    /// Mirrors `vlc_input_decoder_FadeOut`.
    pub fn fade_out(&self, duration: VlcTick) {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if guard.cat != EsCategory::Video {
            return;
        }
        let frames_countdown = guard.frames_countdown;
        let maybe_vout = match &mut guard.category_state {
            CategoryOutputState::Video(v)
                if v.fade_out == 0 && v.drained && v.started && frames_countdown != -1 =>
            {
                v.fade_out = duration;
                v.vout_id
            }
            _ => None,
        };
        if let Some(vout_id) = maybe_vout {
            guard.sink.vout_fade_out(vout_id, duration);
        }
    }

    /// Mirrors `vlc_input_decoder_CreateSubDec`.
    pub fn create_sub_dec(&self, cfg: InputDecoderConfig) -> VlcResult<Self> {
        let mut subdecs = self
            .shared
            .subdecs_lock
            .lock()
            .unwrap_or_else(|p| p.into_inner());

        let sub = Self::new_internal(
            cfg,
            Arc::clone(&self.shared.factory),
            Box::new(NoopOutputSink),
            Some(Arc::clone(&self.shared)),
            self.thread.is_some(),
        )?;

        subdecs.list.push(Arc::clone(&sub.shared));
        drop(subdecs);

        let mut inner = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        inner.cc.count += 1;

        Ok(sub)
    }

    /// Mirrors `vlc_input_decoder_ChangePause`.
    pub fn change_pause(&self, paused: bool, date: VlcTick) {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        guard.paused = paused;
        guard.pause_date = date;
        guard.frames_countdown = 0;
        self.shared.wait_fifo.notify_all();
    }

    /// Mirrors `vlc_input_decoder_ChangeRate`.
    pub fn change_rate(&self, rate: f32) {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        guard.rate = rate;
    }

    /// Mirrors `vlc_input_decoder_ChangeDelay`.
    pub fn change_delay(&self, delay: VlcTick) {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        guard.delay = delay;
    }

    /// Mirrors `vlc_input_decoder_StartWait`.
    pub fn start_wait(&self) {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if guard.is_synchronous() {
            return;
        }
        guard.b_has_data = false;
        guard.b_first = true;
        guard.out_first_ts = VLC_TICK_INVALID;
        guard.b_waiting = true;
        self.shared.wait_request.notify_all();
    }

    /// Mirrors `vlc_input_decoder_StopWait`.
    pub fn stop_wait(&self) {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if guard.is_synchronous() {
            return;
        }
        guard.b_waiting = false;
        self.shared.wait_request.notify_all();
    }

    /// Mirrors `vlc_input_decoder_Wait`.
    pub fn wait(&self) {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if guard.is_synchronous() {
            return;
        }
        while !guard.b_has_data {
            if guard.paused {
                break;
            }
            if guard.b_idle && guard.fifo.is_empty() {
                break;
            }
            guard = self
                .shared
                .wait_acknowledge
                .wait(guard)
                .unwrap_or_else(|p| p.into_inner());
        }
    }

    /// Mirrors `vlc_input_decoder_StopFrameNext`.
    pub fn stop_frame_next(&self) {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        guard.stop_frame_next_locked();
        self.shared.wait_fifo.notify_all();
    }

    /// Mirrors `vlc_input_decoder_FrameNext`.
    pub fn frame_next(&self) {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if guard.cat != EsCategory::Video {
            return;
        }

        let (vout_id, drained) = match &guard.category_state {
            CategoryOutputState::Video(v) => (v.vout_id, v.drained),
            _ => (None, false),
        };

        let Some(vout_id) = vout_id else {
            self.shared.cbs.frame_next_status(-16); // -EBUSY
            return;
        };

        if guard.frames_countdown == i32::MAX {
            self.shared.cbs.frame_next_status(-22); // -EINVAL
            return;
        }

        if drained && guard.sink.vout_is_empty(vout_id) {
            guard.frames_countdown = 0;
            self.shared.cbs.frame_next_status(-11); // -EAGAIN
            return;
        }

        guard.stop_frame_next_locked();
        self.shared.wait_fifo.notify_all();

        if !guard.output_paused {
            guard.frames_countdown += 1;
            return;
        }

        let needed_count = guard.sink.vout_next_picture(vout_id, 1);
        if needed_count > guard.frames_countdown {
            guard.frames_countdown += 1;
        } else {
            self.shared.cbs.frame_next_status(0);
        }
    }

    /// Mirrors `vlc_input_decoder_FramePrevious`.
    pub fn frame_previous(&self) {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if guard.cat != EsCategory::Video {
            return;
        }

        let (started, vout_id) = match &guard.category_state {
            CategoryOutputState::Video(v) => (v.started, v.vout_id),
            _ => (false, None),
        };

        if !started {
            self.shared.cbs.frame_previous_status(-16); // -EBUSY
            return;
        }

        if guard.frames_countdown != -1 {
            guard.frames_countdown = -1;
            if let Some(id) = vout_id {
                let flushed_pts = guard.sink.vout_flush_all(id);
                if let CategoryOutputState::Video(v) = &mut guard.category_state {
                    v.pf_pts = flushed_pts;
                }
            }
        }

        let pf_pts = match &guard.category_state {
            CategoryOutputState::Video(v) => v.pf_pts,
            _ => VLC_TICK_INVALID,
        };
        if pf_pts == VLC_TICK_INVALID {
            self.shared.cbs.frame_previous_status(0);
            return;
        }

        let seek_steps = match &mut guard.category_state {
            CategoryOutputState::Video(v) => v.pf.request(),
            _ => DEC_PF_SEEK_STEPS_NONE,
        };
        if seek_steps != DEC_PF_SEEK_STEPS_NONE {
            guard.seek_previous_frame(seek_steps, false, self.shared.cbs.as_ref());
        }
        self.shared.wait_fifo.notify_all();
    }

    /// Mirrors `vlc_input_decoder_GetFifoSize`.
    pub fn get_fifo_size(&self) -> usize {
        let guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        guard.fifo.bytes()
    }

    /// Mirrors `vlc_input_decoder_GetVbiPage`.
    pub fn get_vbi_page(&self) -> Option<(i64, bool)> {
        let guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if !decoder_has_vbi(&guard.dec_fmt_in) {
            return None;
        }
        Some((guard.vbi_page, guard.vbi_opaque))
    }

    /// Mirrors `vlc_input_decoder_SetVbiPage`.
    pub fn set_vbi_page(&self, page: u32) -> VlcResult<()> {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if !decoder_has_vbi(&guard.dec_fmt_in) {
            return Err(VlcError::Generic("decoder has no VBI support".to_string()));
        }
        guard.vbi_page = page as i64;
        Ok(())
    }

    /// Mirrors `vlc_input_decoder_SetVbiOpaque`.
    pub fn set_vbi_opaque(&self, opaque: bool) -> VlcResult<()> {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if !decoder_has_vbi(&guard.dec_fmt_in) {
            return Err(VlcError::Generic("decoder has no VBI support".to_string()));
        }
        guard.vbi_opaque = opaque;
        Ok(())
    }

    /// Mirrors `vlc_input_decoder_SetVoutMouseEvent`.
    pub fn set_vout_mouse_event(&self, cb: Option<MouseEventCallback>) {
        let mut mouse_guard = self
            .shared
            .mouse_lock
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        *mouse_guard = cb;
    }

    /// Dispatches a mouse event from the vout (`MouseEvent`).
    pub fn dispatch_mouse_event(&self, mouse: &VlcMouse) {
        let mouse_guard = self
            .shared
            .mouse_lock
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        if let Some(ref cb) = *mouse_guard {
            cb(mouse);
        }
    }

    /// Mirrors `vlc_input_decoder_AddVoutOverlay`.
    pub fn add_vout_overlay(&self, mut sub: Subpicture) -> VlcResult<usize> {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if guard.cat != EsCategory::Video {
            return Err(VlcError::InvalidArg("not a video decoder".to_string()));
        }
        let vout_id = match &guard.category_state {
            CategoryOutputState::Video(v) => v.vout_id,
            _ => None,
        };
        let Some(vout_id) = vout_id else {
            return Err(VlcError::Generic("no active vout".to_string()));
        };

        let (channel_id, _) = guard.sink.vout_register_spu_channel(vout_id);
        if channel_id < 0 {
            return Err(VlcError::Generic("cannot register SPU channel".to_string()));
        }
        guard.clock_ticks = guard.clock_ticks.saturating_add(1);
        let now = guard.clock_ticks;
        sub.start = now;
        sub.stop = now;
        sub.channel = channel_id;
        sub.order = 0;
        sub.ephemer = true;
        guard.sink.vout_put_subpicture(vout_id, sub);
        Ok(channel_id as usize)
    }

    /// Mirrors `vlc_input_decoder_DelVoutOverlay`.
    pub fn del_vout_overlay(&self, channel: usize) -> VlcResult<()> {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if guard.cat != EsCategory::Video {
            return Err(VlcError::InvalidArg("not a video decoder".to_string()));
        }
        let vout_id = match &guard.category_state {
            CategoryOutputState::Video(v) => v.vout_id,
            _ => None,
        };
        let Some(vout_id) = vout_id else {
            return Err(VlcError::Generic("no active vout".to_string()));
        };
        guard.sink.vout_unregister_spu_channel(vout_id, channel as isize);
        Ok(())
    }

    /// Mirrors `vlc_input_decoder_SetSpuHighlight`.
    pub fn set_spu_highlight(&self, spu_hl: &SpuHighlight) -> VlcResult<()> {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if guard.cat != EsCategory::Spu {
            return Err(VlcError::InvalidArg("not an SPU decoder".to_string()));
        }
        if let Some(sout_id) = guard.sout_input_id {
            guard.sink.sout_set_spu_highlight(sout_id, spu_hl);
        }
        let vout_id = match &guard.category_state {
            CategoryOutputState::Spu(s) => s.vout_id,
            _ => None,
        };
        let Some(vout_id) = vout_id else {
            return Err(VlcError::Generic("no active SPU vout".to_string()));
        };
        guard.sink.vout_set_spu_highlight(vout_id, spu_hl);
        Ok(())
    }

    /// Requests attachments via the input decoder owner callbacks (`InputThread_GetInputAttachments`).
    pub fn get_input_attachments(&self) -> VlcResult<Vec<InputAttachment>> {
        self.shared.cbs.get_attachments()
    }

    /// Computes display date (`ModuleThread_GetDisplayDate`).
    pub fn get_display_date(&self, system_now: VlcTick, mut ts: VlcTick) -> VlcTick {
        let guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if guard.b_waiting || guard.paused {
            ts = VLC_TICK_INVALID;
        }
        if !guard.has_clock || ts == VLC_TICK_INVALID {
            return ts;
        }
        guard
            .sink
            .clock_convert_to_system(system_now, ts, guard.output_rate)
    }

    /// Computes display rate (`ModuleThread_GetDisplayRate`).
    pub fn get_display_rate(&self) -> f32 {
        let guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if !guard.has_clock {
            1.0
        } else {
            guard.output_rate
        }
    }

    /// Returns a snapshot of the current output format (`p_owner->fmt`).
    pub fn current_format(&self) -> EsFormat {
        let guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        guard.fmt.clone()
    }

    /// Returns whether the decoder is currently in an error state.
    pub fn has_error(&self) -> bool {
        let guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        guard.error
    }

    /// Queries the video decoder device and propagates HDR mastering/lighting updates (`ModuleThread_GetDecoderDevice`).
    pub fn get_decoder_device(&self) -> VlcResult<Option<u64>> {
        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        guard.get_decoder_device()
    }

    /// Returns whether hardware decoding is enabled for this decoder.
    pub fn hw_dec_enabled(&self) -> bool {
        let guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        guard.hw_dec
    }

    /// Returns a snapshot of the packetizer's input format if a packetizer is active.
    pub fn packetizer_input_format(&self) -> Option<EsFormat> {
        let guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        if guard.has_packetizer {
            Some(guard.pktz_fmt_in.clone())
        } else {
            None
        }
    }

    /// Shuts down and deletes the decoder (`vlc_input_decoder_Delete` / `DeleteDecoder`).
    pub fn delete(mut self) {
        self.shutdown_internal();
    }

    fn shutdown_internal(&mut self) {
        if let Some(ref master) = self.shared.master_dec {
            let mut subdecs = master.subdecs_lock.lock().unwrap_or_else(|p| p.into_inner());
            let removed = if let Some(pos) = subdecs.list.iter().position(|s| s.uid == self.shared.uid) {
                subdecs.list.remove(pos);
                true
            } else {
                false
            };
            drop(subdecs);
            if removed {
                let mut master_inner = master.inner.lock().unwrap_or_else(|p| p.into_inner());
                master_inner.cc.count = master_inner.cc.count.saturating_sub(1);
            }
        }

        {
            let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
            guard.aborting = true;
            guard.b_waiting = false;
            self.shared.wait_fifo.notify_all();
            self.shared.wait_request.notify_all();
        }

        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }

        let mut guard = self.shared.inner.lock().unwrap_or_else(|p| p.into_inner());
        guard.dec_module = None;
        guard.pktz_module = None;
        guard.fifo.empty();

        if let Some(sout_id) = guard.sout_input_id.take() {
            guard.sink.sout_input_delete(sout_id);
            if let Some(cc_sout_id) = guard.cc.sout_input_id.take() {
                guard.sink.sout_input_delete(cc_sout_id);
            }
            guard.cc.sout_es_id = None;
        }

        let cat = guard.cat;
        let inner = &mut *guard;
        match cat {
            EsCategory::Audio => {
                if let CategoryOutputState::Audio(a) = &mut inner.category_state {
                    if let (Some(aout_id), Some(stream_id)) = (a.aout_id.take(), a.stream_id.take()) {
                        inner.sink.put_aout(aout_id, stream_id);
                    }
                }
            }
            EsCategory::Video => {
                if let CategoryOutputState::Video(v) = &mut inner.category_state {
                    v.pool_capacity = 0;
                    v.has_vctx = false;
                    if let Some(vout_id) = v.vout_id.take() {
                        let state = inner.sink.put_vout(vout_id);
                        if state == InputResourceVoutState::Stopped {
                            self.shared.cbs.on_vout_stopped(vout_id);
                        }
                    }
                }
            }
            EsCategory::Spu => {
                if let CategoryOutputState::Spu(s) = &mut inner.category_state {
                    if let Some(vout_id) = s.vout_id.take() {
                        self.shared.cbs.on_vout_stopped(vout_id);
                        if s.channel != VOUT_SPU_CHANNEL_INVALID {
                            inner.sink.vout_unregister_spu_channel(vout_id, s.channel);
                            s.channel = VOUT_SPU_CHANNEL_INVALID;
                        }
                    }
                }
            }
            EsCategory::Data | EsCategory::Unknown => {}
        }
        guard.description = None;
    }
}

impl Drop for VlcInputDecoder {
    fn drop(&mut self) {
        self.shutdown_internal();
    }
}

/// Default no-op `DecoderOutputSink` (used for closed-caption sub-decoders or headless setups).
#[derive(Debug, Default)]
pub struct NoopOutputSink;
impl DecoderOutputSink for NoopOutputSink {}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    struct TestMockFactory;
    impl DecoderFactory for TestMockFactory {
        fn open_decoder(
            &self,
            fmt_in: &EsFormat,
            is_packetizer: bool,
        ) -> VlcResult<(Box<dyn DecoderModule>, EsFormat)> {
            let mut fmt_out = fmt_in.clone();
            if !is_packetizer && fmt_in.cat == EsCategory::Video {
                fmt_out.codec = VlcFourcc::from_bytes(*b"I420");
                fmt_out.video.chroma = fmt_out.codec;
            }
            Ok((Box::new(TestEchoDecoder { is_packetizer }), fmt_out))
        }
    }

    struct TestEchoDecoder {
        is_packetizer: bool,
    }

    impl DecoderModule for TestEchoDecoder {
        fn decode(
            &mut self,
            frame: Option<VlcFrame>,
            fmt_out: &mut EsFormat,
        ) -> (DecoderDecodeStatus, Vec<DecodedOutput>) {
            let Some(f) = frame else {
                return (DecoderDecodeStatus::Success, Vec::new());
            };
            match fmt_out.cat {
                EsCategory::Video => {
                    let mut pic = Picture::new(fmt_out.video.clone());
                    pic.date = f.pts;
                    pic.data = f.data;
                    (DecoderDecodeStatus::Success, vec![DecodedOutput::Video(pic)])
                }
                EsCategory::Audio => (DecoderDecodeStatus::Success, vec![DecodedOutput::Audio(f)]),
                _ => (DecoderDecodeStatus::Success, Vec::new()),
            }
        }

        fn get_cc(&mut self) -> Option<(VlcFrame, DecoderCcDesc)> {
            if self.is_packetizer {
                let mut f = VlcFrame::new(vec![0x80, 0x20]);
                f.pts = vlc_tick_from_ms(100);
                Some((
                    f,
                    DecoderCcDesc {
                        i_608_channels: 0b0101,
                        i_708_channels: 0,
                        i_reorder_depth: 2,
                    },
                ))
            } else {
                None
            }
        }
    }

    #[derive(Default)]
    struct RecordingSink {
        pictures: Vec<Picture>,
        sout_packets: Vec<VlcFrame>,
        vout_flushes: usize,
    }

    impl DecoderOutputSink for RecordingSink {
        fn vout_put_picture(&mut self, _vout_id: u64, pic: Picture) {
            self.pictures.push(pic);
        }

        fn vout_flush_all(&mut self, _vout_id: u64) -> VlcTick {
            self.vout_flushes += 1;
            self.pictures.last().map_or(VLC_TICK_INVALID, |p| p.date)
        }

        fn sout_input_send(&mut self, _sout_input_id: u64, frame: VlcFrame) -> VlcResult<()> {
            self.sout_packets.push(frame);
            Ok(())
        }
    }

    #[test]
    fn test_constants_dpb_and_preroll_state_machine() {
        assert_eq!(DECODER_BOGUS_VIDEO_DELAY, vlc_tick_from_ms(9_000));
        assert_eq!(DECODER_SPU_VOUT_WAIT_DURATION, vlc_tick_from_ms(200));
        assert_eq!(compute_video_pool_count(VLC_CODEC_H264, 4), 24);
        assert_eq!(compute_video_pool_count(VLC_CODEC_AV1, 2), 12);
        assert_eq!(compute_video_pool_count(VLC_CODEC_VP8, 0), 5);
        assert_eq!(compute_video_pool_count(VLC_CODEC_UNKNOWN, 1), 5);

        let mut preroll = PREROLL_NONE;
        let mut normal_pkt = VlcFrame::new(vec![1, 2, 3]);
        normal_pkt.dts = vlc_tick_from_ms(50);
        decoder_update_preroll(&mut preroll, &normal_pkt);
        assert_eq!(preroll, PREROLL_NONE);

        let mut preroll_pkt = VlcFrame::new(vec![4, 5]);
        preroll_pkt.flags = BLOCK_FLAG_PREROLL;
        decoder_update_preroll(&mut preroll, &preroll_pkt);
        assert_eq!(preroll, PREROLL_FORCED);

        decoder_update_preroll(&mut preroll, &normal_pkt);
        assert_eq!(preroll, vlc_tick_from_ms(50));
    }

    #[test]
    fn test_audio_buffer_allocation_and_vout_diff_checks() {
        let mut fmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"f32l"));
        fmt.audio.physical_channels = AOUT_CHANS_STEREO;
        fmt.audio.frame_length = 4;
        fmt.audio.prepare();
        assert_eq!(fmt.audio.channels, 2);
        assert_eq!(fmt.audio.bytes_per_frame, 2 * 4 * 4);

        let buf = decoder_new_audio_buffer(&fmt, 128).expect("audio buffer allocation");
        assert_eq!(buf.nb_samples, 128);
        assert_eq!(buf.data.len(), 128 * 32 / 4);

        let mut cur = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        cur.video.width = 1920;
        cur.video.height = 1080;
        cur.video.chroma = VlcFourcc::from_bytes(*b"I420");
        let mut next = cur.clone();
        next.codec = cur.video.chroma;
        assert_eq!(video_vout_needs_update(&next, &cur, true), (false, false));

        next.video.multiview_mode = MultiviewMode::StereoSbs;
        assert_eq!(video_vout_needs_update(&next, &cur, true), (true, false));

        next.video.width = 1280;
        assert_eq!(video_vout_needs_update(&next, &cur, true), (true, true));
    }

    #[test]
    fn test_decoder_prevframe_lifo_and_step_expansion() {
        let mut pf = DecoderPrevframe::default();
        pf.init();
        assert!(!pf.is_active());
        assert_eq!(pf.request(), DEC_PF_SEEK_STEPS_INITIAL);
        assert!(pf.is_active());

        let mut pts = vlc_tick_from_ms(300);
        let mut p1 = Picture::new(VideoFormat::default());
        p1.date = vlc_tick_from_ms(200);
        let mut p2 = Picture::new(VideoFormat::default());
        p2.date = vlc_tick_from_ms(250);
        let mut p3 = Picture::new(VideoFormat::default());
        p3.date = vlc_tick_from_ms(300);

        assert_eq!(pf.add_pic(Some(p1), &mut pts), (None, DEC_PF_SEEK_STEPS_NONE));
        assert_eq!(pf.add_pic(Some(p2), &mut pts), (None, DEC_PF_SEEK_STEPS_NONE));
        let (resolved, seek) = pf.add_pic(Some(p3), &mut pts);
        assert_eq!(seek, DEC_PF_SEEK_STEPS_NONE);
        let (prev, resume) = resolved.expect("previous picture found");
        assert_eq!(prev.date, vlc_tick_from_ms(250));
        assert_eq!(resume.date, vlc_tick_from_ms(300));
        assert_eq!(pts, vlc_tick_from_ms(250));
        assert!(!pf.is_active());

        // Request again when empty -> exponential seek step expansion on failure.
        pf.request();
        let (resolved_miss, next_seek) = pf.add_pic(None, &mut pts);
        assert!(resolved_miss.is_none());
        assert_eq!(next_seek, 2);
    }

    #[test]
    fn test_packetizer_cc_subdec_discovery_and_synchronous_sout() {
        let mut fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        fmt.video.width = 640;
        fmt.video.height = 360;
        let cfg = InputDecoderConfig::new(fmt, "video/0");
        let decoder = VlcInputDecoder::new_without_thread(
            cfg,
            Arc::new(TestMockFactory),
            Box::new(RecordingSink::default()),
        )
        .expect("decoder created");

        let mut pkt = VlcFrame::new(vec![0x00, 0x00, 0x01, 0x65]);
        pkt.pts = vlc_tick_from_ms(40);
        let mut status = InputDecoderStatus::default();
        decoder.decode_with_status(pkt, false, Some(&mut status));
        assert!(decoder.step_once());

        // Pull status after packetizer + decoder ran to collect CC channels (0b0101 -> channels 1 and 3).
        let mut pkt2 = VlcFrame::new(vec![0x00, 0x00, 0x01, 0x41]);
        pkt2.pts = vlc_tick_from_ms(80);
        decoder.decode_with_status(pkt2, false, Some(&mut status));
        assert_eq!(status.subdec_desc.fmt_array.len(), 2);
        assert_eq!(status.subdec_desc.fmt_array[0].id, 1);
        assert_eq!(status.subdec_desc.fmt_array[1].id, 3);
        assert!(sub_decoder_is_cc(&status.subdec_desc.fmt_array[0]));

        // Synchronous sout mode executes inline without spawning a thread.
        let mut sout_fmt = EsFormat::new(EsCategory::Video, VLC_CODEC_H264);
        sout_fmt.packetized = true;
        let mut sout_cfg = InputDecoderConfig::new(sout_fmt, "sout/0");
        sout_cfg.is_sout = true;
        let sout_dec = VlcInputDecoder::new(
            sout_cfg,
            Arc::new(TestMockFactory),
            Box::new(RecordingSink::default()),
        )
        .expect("sout decoder created");
        assert!(sout_dec.is_synchronous());
        let mut sout_pkt = VlcFrame::new(vec![0xAA, 0xBB]);
        sout_pkt.pts = vlc_tick_from_ms(10);
        sout_dec.decode(sout_pkt, false);
        assert!(!sout_dec.has_error());
    }
}
