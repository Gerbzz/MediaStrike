//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/DBMSDIOutput.cpp`
//! (and its interface declarations from `modules/stream_out/sdi/DBMSDIOutput.hpp`).
//!
//! DeckLink SDI Output (`DBMSDIOutput`): manages Blackmagic DeckLink card
//! discovery, video/audio format negotiation, preroll scheduling, hardware
//! reference clock drift compensation, VANC (AFD + CEA captions) ancillary
//! framing, V210 10-bit packing, and no-signal fallback frame injection.
//!
//! # License
//! Copyright © 2014-2016 VideoLAN and VideoLAN Authors
//!           © 2018 VideoLabs
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.

use std::cmp::max;
use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Configuration option prefix from `sdiout.hpp`.
pub const CFG_PREFIX: &str = "sdiout-";

/// Compile-time toggle matching `#define FAKE_DRIVER 0` in `sdiout.hpp`.
pub const FAKE_DRIVER: bool = false;

/// Number of 48 kHz audio samples per interleaved slice (`SAMPLES_PER_FRAME = 1536 / 4`).
pub const SAMPLES_PER_FRAME: u32 = 1536 / 4;

/// Fixed SDI audio output sample rate required by DeckLink hardware.
pub const DECKLINK_AUDIO_SAMPLE_RATE: u32 = 48_000;

/// Maximum DeckLink hardware card buffer depth (`DECKLINK_CARD_BUFFER = CLOCK_FREQ`).
pub const DECKLINK_CARD_BUFFER: VlcTick = CLOCK_FREQ;

/// Preroll duration before starting scheduled playback (`DECKLINK_PREROLL = CLOCK_FREQ * 3 / 4`).
pub const DECKLINK_PREROLL: VlcTick = CLOCK_FREQ * 3 / 4;

/// Lead scheduling offset (`DECKLINK_SCHED_OFFSET = CLOCK_FREQ / 20`).
pub const DECKLINK_SCHED_OFFSET: VlcTick = CLOCK_FREQ / 20;

const _: () = assert!(DECKLINK_CARD_BUFFER > DECKLINK_PREROLL + DECKLINK_SCHED_OFFSET);

/// Default feeder loop wait delay (`CLOCK_FREQ / 60`).
pub const DEFAULT_FEEDER_DELAY: VlcTick = CLOCK_FREQ / 60;

/// Schedule offset used when injecting a no-signal picture (`VLC_TICK_FROM_MS(30)`).
pub const NOSIGNAL_SCHEDULE_OFFSET: VlcTick = vlc_tick_from_ms(30);

/// Drift threshold beyond current offset before updating (`VLC_TICK_FROM_MS(15)`).
pub const CLOCK_DRIFT_THRESHOLD: VlcTick = vlc_tick_from_ms(15);

/// VLC 8-bit packed 4:2:2 YUV chroma (`VLC_CODEC_UYVY`).
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");

/// VLC 10-bit planar 4:2:2 little-endian YUV chroma (`VLC_CODEC_I422_10L`).
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");

/// DeckLink time scale type (`BMDTimeScale`).
pub type BmdTimeScale = i64;

/// DeckLink time value type (`BMDTimeValue`).
pub type BmdTimeValue = i64;

/// COM/DeckLink result status (`HRESULT`).
pub type HResult = i32;

pub const S_OK: HResult = 0;
pub const E_NOINTERFACE: HResult = 0x8000_4002_u32 as i32;
pub const E_FAIL: HResult = 0x8000_4005_u32 as i32;

/// DeckLink display mode identifier (`BMDDisplayMode`).
pub type BmdDisplayMode = u32;

pub const BMD_MODE_UNKNOWN: BmdDisplayMode = 0;
pub const BMD_MODE_NTSC: BmdDisplayMode = u32::from_be_bytes(*b"ntsc");
pub const BMD_MODE_NTSC2398: BmdDisplayMode = u32::from_be_bytes(*b"nt23");
pub const BMD_MODE_PAL: BmdDisplayMode = u32::from_be_bytes(*b"pal ");

/// Physical video output connection (`BMDVideoConnection`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum BmdVideoConnection {
    #[default]
    Sdi,
    Hdmi,
    OpticalSdi,
    Component,
    Composite,
    SVideo,
}

/// Maps a `video-connection` configuration string to `BmdVideoConnection`
/// (`getVConn` in `DBMSDIOutput.cpp`).
pub fn get_vconn(psz: Option<&str>) -> BmdVideoConnection {
    match psz {
        None => BmdVideoConnection::Sdi,
        Some("sdi") => BmdVideoConnection::Sdi,
        Some("hdmi") => BmdVideoConnection::Hdmi,
        Some("opticalsdi") => BmdVideoConnection::OpticalSdi,
        Some("component") => BmdVideoConnection::Component,
        Some("composite") => BmdVideoConnection::Composite,
        Some("svideo") => BmdVideoConnection::SVideo,
        Some(_) => BmdVideoConnection::Sdi,
    }
}

/// Parses a 0..=4 character DeckLink mode tag as done via the `wanted_mode`
/// `union { BMDDisplayMode id; char str[4]; }` in `ConfigureVideo`.
pub fn parse_wanted_mode(mode_str: &str) -> VlcResult<BmdDisplayMode> {
    let bytes = mode_str.as_bytes();
    if bytes.len() > 4 {
        return Err(VlcError::InvalidArg(format!("Invalid mode {mode_str}")));
    }
    let mut raw = [0u8; 4];
    raw[..bytes.len()].copy_from_slice(bytes);
    Ok(u32::from_ne_bytes(raw))
}

/// Formats a `BmdDisplayMode` as up to 4 printable ASCII bytes (`%4.4s`).
pub fn format_display_mode(mode: BmdDisplayMode) -> String {
    mode.to_ne_bytes()
        .iter()
        .map(|&b| if b.is_ascii_graphic() || b == b' ' { b as char } else { '?' })
        .collect()
}

/// DeckLink pixel formats (`BMDPixelFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BmdPixelFormat {
    Format8BitYuv,
    Format10BitYuv,
}

/// DeckLink video output flags (`BMDVideoOutputFlags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BmdVideoOutputFlags {
    Vanc,
    Vitc,
}

/// Frame completion status passed to `ScheduledFrameCompleted`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BmdOutputFrameCompletionResult {
    Completed,
    Dropped,
    DisplayedLate,
    Flushed,
}

/// Audio sample rates supported by DeckLink (`BMDAudioSampleRate`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BmdAudioSampleRate {
    Rate48kHz = 48_000,
}

/// Audio sample bit depths (`BMDAudioSampleType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BmdAudioSampleType {
    Int16 = 16,
}

/// Audio scheduling mode (`BMDAudioOutputStreamType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BmdAudioOutputStreamType {
    Timestamped,
}

/// Log severity matching `msg_Dbg`, `msg_Info`, `msg_Warn`, `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SdiLogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

/// Structured log entry emitted by `DBMSDIOutput`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SdiLogEntry {
    pub level: SdiLogLevel,
    pub message: String,
}

/// Video plane buffer (`plane_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
}

/// Decoded video format (`video_format_t`).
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

/// Audio format (`audio_format_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioFormat {
    pub channels: u8,
    pub rate: u32,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub id: i32,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
    pub audio: AudioFormat,
}

/// Video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub planes: Vec<PicturePlane>,
    pub date: VlcTick,
    pub format: VideoFormat,
}

impl Picture {
    pub fn new(format: VideoFormat, date: VlcTick, planes: Vec<PicturePlane>) -> Self {
        Self { planes, date, format }
    }
}

/// Unique stream identifier (`sdi_sout::StreamID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct StreamId {
    pub stream_id: i32,
    pub sequence_id: u32,
}

impl fmt::Display for StreamId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "StreamID({}:{})", self.stream_id, self.sequence_id)
    }
}

/// Picture buffer matching `PictureStreamOutputBuffer` (`NextPictureTime`, `Dequeue`, `isEOS`).
#[derive(Debug, Default)]
pub struct PictureBuffer {
    queue: VecDeque<Picture>,
    draining: bool,
}

impl PictureBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(&mut self, pic: Picture) {
        self.queue.push_back(pic);
    }

    pub fn dequeue(&mut self) -> Option<Picture> {
        self.queue.pop_front()
    }

    pub fn next_picture_time(&self) -> VlcTick {
        self.queue.front().map_or(VLC_TICK_INVALID, |p| p.date)
    }

    pub fn drain(&mut self) {
        self.draining = true;
    }

    pub fn is_eos(&self) -> bool {
        self.draining && self.queue.is_empty()
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}

/// Closed-captions block buffer matching `BlockStreamOutputBuffer`.
#[derive(Debug, Default)]
pub struct BlockBuffer {
    queue: VecDeque<VlcFrame>,
    draining: bool,
}

impl BlockBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enqueue(&mut self, block: VlcFrame) {
        self.queue.push_back(block);
    }

    pub fn dequeue(&mut self) -> Option<VlcFrame> {
        self.queue.pop_front()
    }

    pub fn drain(&mut self) {
        self.draining = true;
    }

    pub fn is_eos(&self) -> bool {
        self.draining && self.queue.is_empty()
    }
}

/// Audio multiplex queue state consumed by `DBMSDIOutput::FeedAudio` and `ConfigureAudio`.
#[derive(Debug, Default)]
pub struct SdiAudioMultiplex {
    pub multiplexed_frames_count: u8,
    queued: VecDeque<VlcFrame>,
}

impl SdiAudioMultiplex {
    pub fn new(multiplexed_frames_count: u8) -> Self {
        Self {
            multiplexed_frames_count,
            queued: VecDeque::new(),
        }
    }

    pub fn push_frame(&mut self, frame: VlcFrame) {
        self.queued.push_back(frame);
    }

    pub fn buffer_start(&self) -> VlcTick {
        self.queued.front().map_or(VLC_TICK_INVALID, |f| f.pts)
    }

    pub fn available_virtual_samples(&self, start: VlcTick) -> u32 {
        if start == VLC_TICK_INVALID {
            return 0;
        }
        self.queued
            .iter()
            .filter(|f| f.pts >= start)
            .map(|f| f.nb_samples)
            .sum()
    }

    pub fn aligned_interleave_in_samples(&self, _start: VlcTick, requested: u32) -> u32 {
        requested
    }

    pub fn extract(&mut self, samples: u32) -> Option<VlcFrame> {
        let front = self.queued.front()?;
        if front.nb_samples < samples && self.queued.len() == 1 {
            return None;
        }
        self.queued.pop_front()
    }
}

/// Active Format Description (SMPTE 2016-1) VBI encoder (`sdi::AFD`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SdiAfd {
    pub afd: u8,
    pub aspect_ratio: u8,
}

impl SdiAfd {
    pub const fn new(afd: u8, aspect_ratio: u8) -> Self {
        Self { afd, aspect_ratio }
    }

    /// Writes the SMPTE 2016-1 AFD packet header and payload into the VANC line buffer.
    pub fn fill_buffer(&self, dst: &mut [u8], stride: usize) {
        let limit = dst.len().min(stride);
        if limit < 12 {
            return;
        }
        // Standard SMPTE 291M / 2016-1 DID=0x41, SDID=0x05, DC=0x08 payload encoding.
        let ar_flag = if self.aspect_ratio != 0 { 0x04u8 } else { 0x00u8 };
        let afd_byte = ((self.afd & 0x0f) << 3) | ar_flag;
        let payload: [u8; 12] = [
            0x00, 0x00, // ADF prefix
            0xff, 0xff, // ADF sync
            0x41, 0x05, // DID (AFD), SDID
            0x08, // DC = 8 user data bytes
            afd_byte, 0x00, 0x00, 0x00,
            0x00, // checksum placeholder updated below
        ];
        dst[..12].copy_from_slice(&payload);
        let csum: u8 = dst[4..11].iter().fold(0u8, |acc, &b| acc.wrapping_add(b));
        dst[11] = csum;
    }
}

/// CEA-708/608 closed-captions VANC encoder (`sdi::Captions`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SdiCaptions<'a> {
    pub buffer: &'a [u8],
    pub timescale: BmdTimeScale,
    pub frameduration: BmdTimeValue,
}

impl<'a> SdiCaptions<'a> {
    pub fn new(buffer: &'a [u8], timescale: BmdTimeScale, frameduration: BmdTimeValue) -> Self {
        Self {
            buffer,
            timescale,
            frameduration,
        }
    }

    /// Writes a SMPTE 334M / CDP ancillary packet into `dst` bounded by `stride`.
    pub fn fill_buffer(&self, dst: &mut [u8], stride: usize) {
        let limit = dst.len().min(stride);
        if limit < 8 || self.buffer.is_empty() {
            return;
        }
        // DID=0x61, SDID=0x01 (CEA-708 CDP), DC capped to available buffer space.
        let max_payload = (limit - 8).min(self.buffer.len()).min(255);
        dst[0] = 0x00;
        dst[1] = 0xff;
        dst[2] = 0xff;
        dst[3] = 0x61;
        dst[4] = 0x01;
        dst[5] = max_payload as u8;
        dst[6..6 + max_payload].copy_from_slice(&self.buffer[..max_payload]);
        let csum: u8 = dst[3..6 + max_payload]
            .iter()
            .fold(0u8, |acc, &b| acc.wrapping_add(b));
        dst[6 + max_payload] = csum;
        dst[7 + max_payload] = 0x00;
    }
}

/// Packs a 10-bit 4:2:2 planar (`I422_10L`) or 8-bit fallback picture into
/// Blackmagic V210 10-bit 4:2:2 packed words (`sdi::V210::Convert`).
pub fn v210_convert(picture: &Picture, stride: usize, dst: &mut [u8]) {
    let w = picture.format.visible_width as usize;
    let h = picture.format.visible_height as usize;
    if w == 0 || h == 0 || picture.planes.is_empty() {
        return;
    }

    let planar_10bit = picture.planes.len() >= 3 && picture.format.chroma == VLC_CODEC_I422_10L;

    for y in 0..h {
        let row_dst_start = y.saturating_mul(stride);
        if row_dst_start >= dst.len() {
            break;
        }
        let row_dst_end = row_dst_start.saturating_add(stride).min(dst.len());
        let row_dst = &mut dst[row_dst_start..row_dst_end];

        let mut x = 0usize;
        let mut out_off = 0usize;
        // Each V210 macro-block encodes 6 luma pixels (3 chroma pairs) into 4 x 32-bit words (16 bytes).
        while x < w && out_off + 16 <= row_dst.len() {
            let mut y_vals = [64u32; 6];
            let mut u_vals = [512u32; 3];
            let mut v_vals = [512u32; 3];

            if planar_10bit {
                let py = &picture.planes[0];
                let pu = &picture.planes[1];
                let pv = &picture.planes[2];
                for i in 0..6 {
                    let px = x + i;
                    if px < w {
                        let idx = y * py.pitch + px * 2;
                        if idx + 1 < py.pixels.len() {
                            y_vals[i] =
                                u16::from_le_bytes([py.pixels[idx], py.pixels[idx + 1]]) as u32
                                    & 0x3ff;
                        }
                    }
                }
                for i in 0..3 {
                    let cx = (x / 2) + i;
                    let c_idx_u = y * pu.pitch + cx * 2;
                    if c_idx_u + 1 < pu.pixels.len() {
                        u_vals[i] =
                            u16::from_le_bytes([pu.pixels[c_idx_u], pu.pixels[c_idx_u + 1]])
                                as u32
                                & 0x3ff;
                    }
                    let c_idx_v = y * pv.pitch + cx * 2;
                    if c_idx_v + 1 < pv.pixels.len() {
                        v_vals[i] =
                            u16::from_le_bytes([pv.pixels[c_idx_v], pv.pixels[c_idx_v + 1]])
                                as u32
                                & 0x3ff;
                    }
                }
            } else {
                // 8-bit UYVY source promotion to 10-bit V210 (left-shift by 2).
                let p0 = &picture.planes[0];
                for i in 0..3 {
                    let px = x + i * 2;
                    let idx = y * p0.pitch + px * 2;
                    if px + 1 < w && idx + 3 < p0.pixels.len() {
                        u_vals[i] = (p0.pixels[idx] as u32) << 2;
                        y_vals[i * 2] = (p0.pixels[idx + 1] as u32) << 2;
                        v_vals[i] = (p0.pixels[idx + 2] as u32) << 2;
                        y_vals[i * 2 + 1] = (p0.pixels[idx + 3] as u32) << 2;
                    }
                }
            }

            let w0 = (u_vals[0] & 0x3ff)
                | ((y_vals[0] & 0x3ff) << 10)
                | ((v_vals[0] & 0x3ff) << 20);
            let w1 = (y_vals[1] & 0x3ff)
                | ((u_vals[1] & 0x3ff) << 10)
                | ((y_vals[2] & 0x3ff) << 20);
            let w2 = (v_vals[1] & 0x3ff)
                | ((y_vals[3] & 0x3ff) << 10)
                | ((u_vals[2] & 0x3ff) << 20);
            let w3 = (y_vals[4] & 0x3ff)
                | ((v_vals[2] & 0x3ff) << 10)
                | ((y_vals[5] & 0x3ff) << 20);

            row_dst[out_off..out_off + 4].copy_from_slice(&w0.to_le_bytes());
            row_dst[out_off + 4..out_off + 8].copy_from_slice(&w1.to_le_bytes());
            row_dst[out_off + 8..out_off + 12].copy_from_slice(&w2.to_le_bytes());
            row_dst[out_off + 12..out_off + 16].copy_from_slice(&w3.to_le_bytes());

            x += 6;
            out_off += 16;
        }
    }
}

/// Display mode metadata returned by `IDeckLinkDisplayMode` / `MatchDisplayMode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DeckLinkDisplayModeInfo {
    pub mode: BmdDisplayMode,
    pub width: i32,
    pub height: i32,
    pub frame_duration: BmdTimeValue,
    pub time_scale: BmdTimeScale,
}

/// Ancillary VANC buffer (`IDeckLinkVideoFrameAncillary`).
pub trait DeckLinkAncillary: Send {
    fn get_buffer_for_vertical_blanking_line(&mut self, line: u32) -> Result<&mut [u8], HResult>;
}

/// Mutable DeckLink video frame (`IDeckLinkMutableVideoFrame`).
pub trait DeckLinkVideoFrame: Send {
    fn bytes_mut(&mut self) -> &mut [u8];
    fn row_bytes(&self) -> usize;
    fn set_ancillary_data(&mut self, vanc: Box<dyn DeckLinkAncillary>) -> HResult;
}

/// DeckLink output interface (`IDeckLinkOutput`).
pub trait DeckLinkOutput: Send {
    fn is_scheduled_playback_running(&self) -> Result<bool, HResult>;
    fn enable_audio_output(
        &mut self,
        sample_rate: BmdAudioSampleRate,
        sample_type: BmdAudioSampleType,
        channel_count: u32,
        stream_type: BmdAudioOutputStreamType,
    ) -> HResult;
    fn begin_audio_preroll(&mut self) -> HResult;
    fn end_audio_preroll(&mut self) -> HResult;
    fn disable_audio_output(&mut self) -> HResult;
    fn match_display_mode(
        &self,
        vfmt: &VideoFormat,
        wanted_mode: BmdDisplayMode,
    ) -> Option<DeckLinkDisplayModeInfo>;
    fn does_support_video_mode(
        &self,
        conn: BmdVideoConnection,
        mode: BmdDisplayMode,
        pixel_format: BmdPixelFormat,
        flags: BmdVideoOutputFlags,
    ) -> Result<bool, HResult>;
    fn enable_video_output(&mut self, mode: BmdDisplayMode, flags: BmdVideoOutputFlags) -> HResult;
    fn disable_video_output(&mut self) -> HResult;
    fn start_scheduled_playback(
        &mut self,
        playback_start_time: BmdTimeValue,
        time_scale: BmdTimeScale,
        playback_speed: f64,
    ) -> HResult;
    fn stop_scheduled_playback(
        &mut self,
        stop_playback_at_time: BmdTimeValue,
        time_scale: BmdTimeScale,
    ) -> Result<BmdTimeValue, HResult>;
    fn get_buffered_video_frame_count(&self) -> Result<u32, HResult>;
    fn get_buffered_audio_sample_frame_count(&self) -> Result<u32, HResult>;
    fn get_scheduled_stream_time(
        &self,
        desired_time_scale: BmdTimeScale,
    ) -> Result<(BmdTimeValue, f64), HResult>;
    fn schedule_audio_samples(
        &mut self,
        buffer: &[u8],
        sample_frame_count: u32,
        stream_time: BmdTimeValue,
        time_scale: BmdTimeScale,
    ) -> Result<u32, HResult>;
    fn create_video_frame(
        &mut self,
        width: i32,
        height: i32,
        row_bytes: i32,
        pixel_format: BmdPixelFormat,
    ) -> Result<Box<dyn DeckLinkVideoFrame>, HResult>;
    fn create_ancillary_data(
        &mut self,
        pixel_format: BmdPixelFormat,
    ) -> Result<Box<dyn DeckLinkAncillary>, HResult>;
    fn schedule_video_frame(
        &mut self,
        frame: Box<dyn DeckLinkVideoFrame>,
        display_time: BmdTimeValue,
        display_duration: BmdTimeValue,
        time_scale: BmdTimeScale,
    ) -> HResult;
    fn get_hardware_reference_clock(
        &self,
        desired_time_scale: BmdTimeScale,
    ) -> Result<(BmdTimeValue, BmdTimeValue, BmdTimeValue), HResult>;
}

/// DeckLink card device (`IDeckLink` + `IDeckLinkConfiguration` + `IDeckLinkProfileAttributes`).
pub trait DeckLinkCard: Send {
    fn model_name(&self) -> Result<String, HResult>;
    fn max_audio_channels(&self) -> Result<i64, HResult>;
    fn video_output_connections_mask(&self) -> Result<i64, HResult>;
    fn set_video_output_connection(&mut self, conn: BmdVideoConnection) -> HResult;
    fn open_output(&mut self) -> Result<Box<dyn DeckLinkOutput>, HResult>;
}

/// DeckLink device iterator (`IDeckLinkIterator`).
pub trait DeckLinkIterator {
    fn next_card(&mut self) -> Option<Box<dyn DeckLinkCard>>;
}

/// Translates DeckLink `HRESULT` codes to human-readable strings (`Decklink::Helper::ErrorToString`).
pub fn error_to_string(code: HResult) -> Option<&'static str> {
    match code {
        S_OK => Some("No error"),
        E_NOINTERFACE => Some("Interface not supported"),
        E_FAIL => Some("Operation failed"),
        _ => None,
    }
}

/// Configuration options inherited from VLC stream variables (`sdiout-*`).
#[derive(Debug, Clone)]
pub struct SdiOutputConfig {
    pub card_index: i32,
    pub mode: Option<String>,
    pub video_connection: Option<String>,
    pub nosignal_image: Option<String>,
    pub nosignal_delay: i32,
    pub tenbits: bool,
    pub audio_channels: u8,
    pub afd: u8,
    pub afd_ar: u8,
    pub afd_line: u32,
    pub captions_line: u32,
    pub fake_driver: bool,
    /// When `false`, `open()` initializes the card without spawning a background OS feeder thread.
    pub spawn_feeder_thread: bool,
}

impl Default for SdiOutputConfig {
    fn default() -> Self {
        Self {
            card_index: 0,
            mode: None,
            video_connection: None,
            nosignal_image: None,
            nosignal_delay: 5,
            tenbits: false,
            audio_channels: 2,
            afd: 0,
            afd_ar: 0,
            afd_line: 9,
            captions_line: 9,
            fake_driver: FAKE_DRIVER,
            spawn_feeder_thread: false,
        }
    }
}

/// Clock drift compensation state (`clock` struct in `DBMSDIOutput.hpp`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ClockDriftState {
    /// Positive if the card hardware clock is slower than the system monotonic clock.
    pub offset: VlcTick,
    pub system_reference: VlcTick,
    pub hardware_reference: BmdTimeValue,
}

impl Default for ClockDriftState {
    fn default() -> Self {
        Self {
            offset: 0,
            system_reference: VLC_TICK_INVALID,
            hardware_reference: 0,
        }
    }
}

/// Video state inherited from `SDIOutput::video`.
#[derive(Debug, Clone, Default)]
pub struct SdiVideoState {
    pub configured_fmt: EsFormat,
    pub tenbits: bool,
    pub nosignal_delay: i32,
    pub pic_nosignal: Option<Picture>,
}

/// Audio state inherited from `SDIOutput::audio`.
#[derive(Debug, Clone, Default)]
pub struct SdiAudioState {
    pub channels: u8,
    pub configured: bool,
}

/// Ancillary VBI state inherited from `SDIOutput::ancillary`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SdiAncillaryState {
    pub afd: u8,
    pub ar: u8,
    pub afd_line: u32,
    pub captions_line: u32,
}

impl Default for SdiAncillaryState {
    fn default() -> Self {
        Self {
            afd: 0,
            ar: 0,
            afd_line: 9,
            captions_line: 9,
        }
    }
}

#[derive(Debug, Default)]
struct FeederSyncInner {
    canceled: bool,
    signaled: bool,
}

/// Synchronization primitives for the DeckLink feeder loop (`feeder` in `DBMSDIOutput.hpp`).
#[derive(Debug, Default)]
struct FeederSync {
    lock: Mutex<FeederSyncInner>,
    cond: Condvar,
}

impl FeederSync {
    fn new() -> Self {
        Self::default()
    }

    fn signal(&self) {
        if let Ok(mut guard) = self.lock.lock() {
            guard.signaled = true;
            self.cond.notify_one();
        }
    }

    fn cancel(&self) {
        if let Ok(mut guard) = self.lock.lock() {
            guard.canceled = true;
            self.cond.notify_all();
        }
    }
}

/// Pure-Rust DeckLink SDI Output engine (`sdi_sout::DBMSDIOutput`).
pub struct DbmSdiOutput {
    pub config: SdiOutputConfig,
    pub video: SdiVideoState,
    pub audio: SdiAudioState,
    pub ancillary: SdiAncillaryState,
    pub video_buffer: PictureBuffer,
    pub captions_buffer: BlockBuffer,
    pub audio_multiplex: SdiAudioMultiplex,
    pub clock: ClockDriftState,

    card: Option<Box<dyn DeckLinkCard>>,
    output: Option<Box<dyn DeckLinkOutput>>,
    timescale: BmdTimeScale,
    frame_duration: BmdTimeValue,
    last_timestamp: VlcTick,
    running: bool,
    stream_start_time: VlcTick,
    video_stream_eos: bool,
    next_sequence_id: u32,

    feeder_sync: Arc<FeederSync>,
    feeder_thread: Option<JoinHandle<()>>,
    logs: Vec<SdiLogEntry>,
    playback_start_wall: Option<Instant>,
}

impl DbmSdiOutput {
    /// Constructs a new `DbmSdiOutput` (`DBMSDIOutput::DBMSDIOutput`).
    pub fn new(config: SdiOutputConfig) -> Self {
        let video = SdiVideoState {
            configured_fmt: EsFormat::default(),
            tenbits: config.tenbits,
            nosignal_delay: config.nosignal_delay,
            pic_nosignal: None,
        };
        let audio = SdiAudioState {
            channels: config.audio_channels,
            configured: false,
        };
        let ancillary = SdiAncillaryState {
            afd: config.afd,
            ar: config.afd_ar,
            afd_line: config.afd_line,
            captions_line: config.captions_line,
        };
        let multiplexed_frames = config.audio_channels.div_ceil(2).max(1);

        Self {
            config,
            video,
            audio,
            ancillary,
            video_buffer: PictureBuffer::new(),
            captions_buffer: BlockBuffer::new(),
            audio_multiplex: SdiAudioMultiplex::new(multiplexed_frames),
            clock: ClockDriftState::default(),
            card: None,
            output: None,
            timescale: 0,
            frame_duration: 0,
            last_timestamp: 0,
            running: false,
            stream_start_time: VLC_TICK_INVALID,
            video_stream_eos: false,
            next_sequence_id: 1,
            feeder_sync: Arc::new(FeederSync::new()),
            feeder_thread: None,
            logs: Vec::new(),
            playback_start_wall: None,
        }
    }

    fn log(&mut self, level: SdiLogLevel, message: impl Into<String>) {
        self.logs.push(SdiLogEntry {
            level,
            message: message.into(),
        });
    }

    fn check_hr(&mut self, context: &str, result: HResult) -> VlcResult<()> {
        if result == S_OK {
            return Ok(());
        }
        let msg = if let Some(err) = error_to_string(result) {
            format!("{context}: {err}")
        } else {
            format!("{context}:0x{:X}", result as u32)
        };
        self.log(SdiLogLevel::Error, msg.clone());
        Err(VlcError::Generic(msg))
    }

    /// Returns all collected diagnostic log entries.
    pub fn logs(&self) -> &[SdiLogEntry] {
        &self.logs
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn stream_start_time(&self) -> VlcTick {
        self.stream_start_time
    }

    pub fn last_timestamp(&self) -> VlcTick {
        self.last_timestamp
    }

    pub fn frame_timing(&self) -> (BmdTimeValue, BmdTimeScale) {
        (self.frame_duration, self.timescale)
    }

    pub fn set_frame_timing(&mut self, frame_duration: BmdTimeValue, timescale: BmdTimeScale) {
        self.frame_duration = frame_duration;
        self.timescale = timescale;
    }

    pub fn set_video_stream_eos(&mut self, eos: bool) {
        self.video_stream_eos = eos;
    }

    pub fn output_ref(&self) -> Option<&dyn DeckLinkOutput> {
        self.output.as_deref()
    }

    pub fn output_mut(&mut self) -> Option<&mut (dyn DeckLinkOutput + '_)> {
        match self.output.as_deref_mut() {
            Some(out) => Some(out),
            None => None,
        }
    }

    /// Registers an elementary stream (`DBMSDIOutput::Add`).
    pub fn add(&mut self, fmt: &EsFormat) -> Option<StreamId> {
        let accepted = matches!(
            fmt.category,
            EsCategory::Video | EsCategory::Audio | EsCategory::Spu
        );
        if accepted {
            let sid = StreamId {
                stream_id: fmt.id,
                sequence_id: self.next_sequence_id,
            };
            self.next_sequence_id = self.next_sequence_id.saturating_add(1);
            self.log(SdiLogLevel::Debug, format!("accepted {} {}", sid, fmt.codec));
            Some(sid)
        } else {
            self.log(
                SdiLogLevel::Error,
                format!("rejected es id {} {}", fmt.id, fmt.codec),
            );
            None
        }
    }

    /// COM interface query (`DBMSDIOutput::QueryInterface`).
    pub fn query_interface(&self) -> HResult {
        E_NOINTERFACE
    }

    /// COM reference increment (`DBMSDIOutput::AddRef`).
    pub fn add_ref(&self) -> u32 {
        1
    }

    /// COM reference release (`DBMSDIOutput::Release`).
    pub fn release(&self) -> u32 {
        1
    }

    /// Callback invoked by DeckLink when a scheduled frame finishes
    /// (`DBMSDIOutput::ScheduledFrameCompleted`).
    pub fn scheduled_frame_completed(&mut self, result: BmdOutputFrameCompletionResult) -> HResult {
        match result {
            BmdOutputFrameCompletionResult::Dropped => {
                self.log(SdiLogLevel::Warn, "dropped frame");
            }
            BmdOutputFrameCompletionResult::DisplayedLate => {
                self.log(SdiLogLevel::Warn, "late frame");
            }
            BmdOutputFrameCompletionResult::Completed
            | BmdOutputFrameCompletionResult::Flushed => {}
        }

        if let Some(output) = self.output.as_ref() {
            if let Ok(true) = output.is_scheduled_playback_running() {
                self.feeder_sync.signal();
            }
        }
        S_OK
    }

    /// Callback invoked when scheduled playback stops (`DBMSDIOutput::ScheduledPlaybackHasStopped`).
    pub fn scheduled_playback_has_stopped(&self) -> HResult {
        S_OK
    }

    /// Opens the configured DeckLink card and acquires its output interface (`DBMSDIOutput::Open`).
    pub fn open(&mut self, iterator: &mut dyn DeckLinkIterator) -> VlcResult<()> {
        let card_index = self.config.card_index;
        if card_index < 0 {
            self.log(
                SdiLogLevel::Error,
                format!("Invalid card index {card_index}"),
            );
            return Err(VlcError::InvalidArg(format!("Invalid card index {card_index}")));
        }

        let mut selected_card: Option<Box<dyn DeckLinkCard>> = None;
        for _ in 0..=card_index {
            selected_card = iterator.next_card();
            if selected_card.is_none() {
                self.log(SdiLogLevel::Error, "Card not found");
                return Err(VlcError::NotFound("Card not found".to_string()));
            }
        }

        let mut card = match selected_card {
            Some(c) => c,
            None => return Err(VlcError::NotFound("Card not found".to_string())),
        };

        let model_name = match card.model_name() {
            Ok(name) => name,
            Err(hr) => {
                let _ = self.check_hr("Unknown model name", hr);
                return Err(VlcError::Generic("Unknown model name".to_string()));
            }
        };
        self.log(
            SdiLogLevel::Debug,
            format!("Opened DeckLink PCI card {model_name}"),
        );

        let output = match card.open_output() {
            Ok(out) => out,
            Err(hr) => {
                let _ = self.check_hr("No outputs", hr);
                return Err(VlcError::Generic("No outputs".to_string()));
            }
        };

        self.card = Some(card);
        self.output = Some(output);
        self.playback_start_wall = Some(Instant::now());

        if self.config.spawn_feeder_thread {
            let sync = Arc::clone(&self.feeder_sync);
            let delay_us = DEFAULT_FEEDER_DELAY.max(1_000) as u64;
            let handle = thread::Builder::new()
                .name("vlc-DBMSDI".to_string())
                .spawn(move || {
                    let wait_dur = Duration::from_micros(delay_us);
                    loop {
                        let Ok(mut guard) = sync.lock.lock() else {
                            break;
                        };
                        while !guard.canceled && !guard.signaled {
                            let (next_guard, timeout) =
                                match sync.cond.wait_timeout(guard, wait_dur) {
                                    Ok(pair) => pair,
                                    Err(poisoned) => poisoned.into_inner(),
                                };
                            guard = next_guard;
                            if timeout.timed_out() {
                                break;
                            }
                        }
                        if guard.canceled {
                            break;
                        }
                        guard.signaled = false;
                    }
                })
                .map_err(|e| VlcError::Generic(format!("Failed to start feeder thread: {e}")))?;
            self.feeder_thread = Some(handle);
        }

        Ok(())
    }

    /// Configures DeckLink audio output (`DBMSDIOutput::ConfigureAudio`).
    pub fn configure_audio(&mut self, _afmt: &AudioFormat) -> VlcResult<()> {
        if self.config.fake_driver {
            return Ok(());
        }

        if self.output.is_none() {
            return Err(VlcError::Generic("DeckLink output not opened".to_string()));
        }

        if self.video.configured_fmt.codec == VlcFourcc::default() && self.running {
            return Err(VlcError::Generic(
                "Video format not configured before running audio".to_string(),
            ));
        }

        if self.audio.channels > 0 {
            let max_channels = self.audio_multiplex.multiplexed_frames_count.saturating_mul(2);
            let max_supported = {
                let card = self
                    .card
                    .as_ref()
                    .ok_or_else(|| VlcError::Generic("DeckLink card missing".to_string()))?;
                match card.max_audio_channels() {
                    Ok(v) => v,
                    Err(hr) => {
                        return self
                            .check_hr("Could not get BMDDeckLinkMaximumAudioChannels", hr);
                    }
                }
            };

            if max_supported < max_channels as i64 {
                self.log(
                    SdiLogLevel::Error,
                    format!(
                        "requested channels {} exceeds supported maximum: {}",
                        max_channels, max_supported
                    ),
                );
                return Err(VlcError::Unsupported(format!(
                    "requested channels {max_channels} exceeds supported maximum {max_supported}"
                )));
            }

            self.log(
                SdiLogLevel::Debug,
                format!("configuring audio output with {max_channels}"),
            );

            let enable_res = self
                .output
                .as_mut()
                .expect("checked above")
                .enable_audio_output(
                    BmdAudioSampleRate::Rate48kHz,
                    BmdAudioSampleType::Int16,
                    max_channels as u32,
                    BmdAudioOutputStreamType::Timestamped,
                );
            self.check_hr("Could not start audio output", enable_res)?;

            let preroll_res = self
                .output
                .as_mut()
                .expect("checked above")
                .begin_audio_preroll();
            if preroll_res != S_OK {
                let _ = self
                    .output
                    .as_mut()
                    .expect("checked above")
                    .disable_audio_output();
                return self.check_hr("Could not begin audio preroll", preroll_res);
            }

            self.audio.configured = true;
        }

        Ok(())
    }

    /// Configures DeckLink video output and negotiates display mode (`DBMSDIOutput::ConfigureVideo`).
    pub fn configure_video(&mut self, vfmt: &VideoFormat) -> VlcResult<()> {
        if self.config.fake_driver {
            let mut fmt = vfmt.clone();
            fmt.chroma = if !self.video.tenbits {
                VLC_CODEC_UYVY
            } else {
                VLC_CODEC_I422_10L
            };
            fmt.frame_rate = self.frame_duration as u32;
            fmt.frame_rate_base = self.timescale as u32;
            self.video.configured_fmt.codec = fmt.chroma;
            self.video.configured_fmt.video = fmt;
            return Ok(());
        }

        if self.output.is_none() {
            return Err(VlcError::Generic("DeckLink output not opened".to_string()));
        }

        if self.video.configured_fmt.codec == VlcFourcc::default() && self.running {
            return Err(VlcError::Generic("Already running without video".to_string()));
        }

        let wanted_mode = match self.config.mode.as_deref() {
            Some(m) => match parse_wanted_mode(m) {
                Ok(id) => id,
                Err(err) => {
                    self.log(SdiLogLevel::Error, format!("Invalid mode {m}"));
                    return Err(err);
                }
            },
            None => BMD_MODE_UNKNOWN,
        };

        let _connections_mask = {
            let card = self
                .card
                .as_ref()
                .ok_or_else(|| VlcError::Generic("DeckLink card missing".to_string()))?;
            match card.video_output_connections_mask() {
                Ok(mask) => mask,
                Err(hr) => {
                    return self.check_hr("Could not get BMDDeckLinkVideoOutputConnections", hr);
                }
            }
        };

        let vconn = get_vconn(self.config.video_connection.as_deref());
        let set_conn_hr = self
            .card
            .as_mut()
            .expect("checked above")
            .set_video_output_connection(vconn);
        self.check_hr("Could not set video output connection", set_conn_hr)?;

        let display_mode = self
            .output
            .as_ref()
            .expect("checked above")
            .match_display_mode(vfmt, wanted_mode)
            .ok_or_else(|| {
                self.log(
                    SdiLogLevel::Error,
                    "Could not negotiate a compatible display mode",
                );
                VlcError::Unsupported("Could not negotiate a compatible display mode".to_string())
            })?;

        self.log(
            SdiLogLevel::Debug,
            format!("Selected mode '{}'", format_display_mode(display_mode.mode)),
        );

        let pixel_format = if self.video.tenbits {
            BmdPixelFormat::Format10BitYuv
        } else {
            BmdPixelFormat::Format8BitYuv
        };

        let flags = if display_mode.mode == BMD_MODE_NTSC
            || display_mode.mode == BMD_MODE_NTSC2398
            || display_mode.mode == BMD_MODE_PAL
        {
            BmdVideoOutputFlags::Vitc
        } else {
            BmdVideoOutputFlags::Vanc
        };

        let supported = {
            let out = self.output.as_ref().expect("checked above");
            match out.does_support_video_mode(vconn, display_mode.mode, pixel_format, flags) {
                Ok(s) => s,
                Err(hr) => return self.check_hr("Does not support video mode", hr),
            }
        };

        if !supported {
            self.log(SdiLogLevel::Error, "Video mode not supported");
            return Err(VlcError::Unsupported("Video mode not supported".to_string()));
        }

        if display_mode.width <= 0 || (display_mode.width & 1) != 0 {
            self.log(SdiLogLevel::Error, "Unknown video mode specified.");
            return Err(VlcError::InvalidArg("Unknown video mode specified.".to_string()));
        }

        if display_mode.frame_duration <= 0 || display_mode.time_scale <= 0 {
            self.log(SdiLogLevel::Error, "Could not read frame rate");
            return Err(VlcError::Generic("Could not read frame rate".to_string()));
        }
        self.frame_duration = display_mode.frame_duration;
        self.timescale = display_mode.time_scale;

        let enable_hr = self
            .output
            .as_mut()
            .expect("checked above")
            .enable_video_output(display_mode.mode, flags);
        self.check_hr("Could not enable video output", enable_hr)?;

        let mut fmt = vfmt.clone();
        fmt.width = display_mode.width as u32;
        fmt.visible_width = display_mode.width as u32;
        fmt.height = display_mode.height as u32;
        fmt.visible_height = display_mode.height as u32;
        fmt.x_offset = 0;
        fmt.y_offset = 0;
        fmt.sar_num = 0;
        fmt.sar_den = 0;
        fmt.chroma = if !self.video.tenbits {
            VLC_CODEC_UYVY
        } else {
            VLC_CODEC_I422_10L
        };
        fmt.frame_rate = self.frame_duration as u32;
        fmt.frame_rate_base = self.timescale as u32;
        self.video.configured_fmt.codec = fmt.chroma;
        self.video.configured_fmt.video = fmt;

        Ok(())
    }

    /// Starts scheduled DeckLink playback (`DBMSDIOutput::StartPlayback`).
    pub fn start_playback(&mut self) -> VlcResult<()> {
        if self.config.fake_driver && !self.running {
            self.running = true;
            return Ok(());
        }
        if self.running {
            return Err(VlcError::Generic("Playback already running".to_string()));
        }

        let start_time = self.stream_start_time;
        let audio_configured = self.audio.configured;
        let output = self
            .output
            .as_mut()
            .ok_or_else(|| VlcError::Generic("DeckLink output not opened".to_string()))?;

        if audio_configured {
            let _ = output.end_audio_preroll();
        }

        let res = output.start_scheduled_playback(start_time, CLOCK_FREQ, 1.0);
        self.check_hr("Could not start playback", res)?;
        self.running = true;
        Ok(())
    }

    /// Dequeues and processes one picture + optional closed captions frame (`DBMSDIOutput::FeedOneFrame`).
    pub fn feed_one_frame(&mut self, now: VlcTick) -> VlcResult<()> {
        if let Some(picture) = self.video_buffer.dequeue() {
            let cc = self.captions_buffer.dequeue();
            return self.process_video(picture, cc, now);
        }
        Ok(())
    }

    /// Feeds interleaved audio samples up to `start + preroll` (`DBMSDIOutput::FeedAudio`).
    pub fn feed_audio(&mut self, start: VlcTick, preroll: VlcTick, truncate: bool) -> VlcResult<()> {
        let mut buffer_start = self.audio_multiplex.buffer_start();
        let mut samples_per_frame = self
            .audio_multiplex
            .aligned_interleave_in_samples(buffer_start, SAMPLES_PER_FRAME);

        let mut buffered: u32 = 0;
        while buffer_start != VLC_TICK_INVALID
            && buffer_start <= start.saturating_add(preroll)
            && self.audio_multiplex.available_virtual_samples(buffer_start) >= samples_per_frame
        {
            let Some(out) = self.audio_multiplex.extract(samples_per_frame) else {
                break;
            };
            if truncate && out.pts < start {
                // Drop stale pre-start samples during preroll truncation.
                drop(out);
            } else {
                let _ = self.process_audio(out);
            }

            buffer_start = self.audio_multiplex.buffer_start();
            samples_per_frame = self
                .audio_multiplex
                .aligned_interleave_in_samples(buffer_start, SAMPLES_PER_FRAME);
            buffered = buffered.saturating_add(samples_per_frame);
        }

        if buffered > 0 {
            Ok(())
        } else {
            Err(VlcError::Generic("No audio samples fed".to_string()))
        }
    }

    /// Signals the feeder thread that new frames/audio are available (`DBMSDIOutput::Process`).
    pub fn process(&self) -> VlcResult<()> {
        if self.output.is_none() && !self.config.fake_driver {
            return Ok(());
        }
        self.feeder_sync.signal();
        Ok(())
    }

    /// Evaluates whether the stream has reached playback threshold (matches `ReachedPlaybackTime`).
    pub fn reached_playback_time(&self, t: VlcTick, now: VlcTick) -> bool {
        if t == VLC_TICK_INVALID {
            return false;
        }
        now >= t
    }

    /// Runs one scheduling cycle (`DBMSDIOutput::doSchedule`).
    pub fn do_schedule(&mut self, now: VlcTick) -> VlcResult<()> {
        let preroll = DECKLINK_PREROLL;
        let next = self.video_buffer.next_picture_time();
        let audio_slice_ticks =
            (SAMPLES_PER_FRAME as i64) * CLOCK_FREQ / DECKLINK_AUDIO_SAMPLE_RATE as i64;
        if next == VLC_TICK_INVALID
            || (!self.running
                && !self.reached_playback_time(next + preroll + audio_slice_ticks, now))
        {
            return Ok(());
        }

        if self.config.fake_driver {
            let _ = self.feed_one_frame(now);
            let _ = self.feed_audio(next, preroll, false);
            self.running = true;
            return Ok(());
        }

        let mut buffered_frames_count = self
            .output
            .as_ref()
            .ok_or_else(|| VlcError::Generic("No DeckLink output".to_string()))?
            .get_buffered_video_frame_count()
            .map_err(|hr| VlcError::Generic(format!("GetBufferedVideoFrameCount: 0x{:X}", hr as u32)))?;

        if self.frame_duration <= 0 || self.timescale <= 0 {
            return Err(VlcError::Generic("Invalid frame timing".to_string()));
        }

        let buffered_frames_target = ((self.timescale as i128 * preroll as i128)
            / self.frame_duration as i128
            / CLOCK_FREQ as i128) as u32;

        if buffered_frames_target > buffered_frames_count {
            let needed = buffered_frames_target - buffered_frames_count;
            for _ in 0..needed {
                let _ = self.feed_one_frame(now);
                if self.running {
                    break;
                }
            }
            if let Some(out) = self.output.as_ref() {
                if let Ok(cnt) = out.get_buffered_video_frame_count() {
                    buffered_frames_count = cnt;
                }
            }
        }

        if self.stream_start_time == VLC_TICK_INVALID {
            return Err(VlcError::Generic("No frames scheduled in preroll".to_string()));
        }

        let mut buffered_audio_count = 0u32;
        if self.audio.configured {
            buffered_audio_count = self
                .output
                .as_ref()
                .expect("checked above")
                .get_buffered_audio_sample_frame_count()
                .map_err(|hr| {
                    VlcError::Generic(format!(
                        "GetBufferedAudioSampleFrameCount: 0x{:X}",
                        hr as u32
                    ))
                })?;

            let buffered_audio_target =
                (DECKLINK_AUDIO_SAMPLE_RATE as i64 * preroll / CLOCK_FREQ) as u32;
            if buffered_audio_count < buffered_audio_target {
                let audio_samples_duration = (buffered_audio_target - buffered_audio_count)
                    as VlcTick
                    * CLOCK_FREQ
                    / DECKLINK_AUDIO_SAMPLE_RATE as VlcTick;
                if self.running {
                    let _ = self.feed_audio(next, audio_samples_duration, false);
                } else {
                    let start = self.stream_start_time;
                    let _ = self.feed_audio(start, audio_samples_duration, true);
                }

                if let Some(out) = self.output.as_ref() {
                    if let Ok(cnt) = out.get_buffered_audio_sample_frame_count() {
                        buffered_audio_count = cnt;
                    }
                }
            }
        }

        if !self.running && buffered_frames_count >= buffered_frames_target {
            self.log(
                SdiLogLevel::Debug,
                format!(
                    "Preroll end with {} frames/{} samples",
                    buffered_frames_count, buffered_audio_count
                ),
            );
            let _ = self.start_playback();
        }

        if buffered_frames_count < buffered_frames_target {
            Err(VlcError::Generic("Buffered frames below preroll target".to_string()))
        } else {
            Ok(())
        }
    }

    /// Schedules an audio block on the DeckLink output (`DBMSDIOutput::ProcessAudio`).
    pub fn process_audio(&mut self, mut block: VlcFrame) -> VlcResult<()> {
        if self.config.fake_driver {
            return Ok(());
        }

        if self.output.is_none() {
            return Err(VlcError::Generic("No DeckLink output".to_string()));
        }

        let sample_frame_count = block.nb_samples;
        block.pts -= self.clock.offset;
        let schedule_time: BmdTimeValue = block.pts + DECKLINK_SCHED_OFFSET;

        let res = self
            .output
            .as_mut()
            .expect("checked above")
            .schedule_audio_samples(&block.data, sample_frame_count, schedule_time, CLOCK_FREQ);

        match res {
            Ok(written) => {
                self.last_timestamp = max(block.pts, self.last_timestamp);
                if sample_frame_count != written {
                    self.log(
                        SdiLogLevel::Error,
                        format!(
                            "Written only {} samples out of {}",
                            written, sample_frame_count
                        ),
                    );
                }
                Ok(())
            }
            Err(hr) => {
                self.log(
                    SdiLogLevel::Error,
                    format!("Failed to schedule audio sample:0x{:X}", hr as u32),
                );
                Err(VlcError::Generic(format!(
                    "Failed to schedule audio sample: 0x{:X}",
                    hr as u32
                )))
            }
        }
    }

    /// Processes a video picture (and optional closed captions), injecting a no-signal
    /// frame if the scheduled stream time lags behind (`DBMSDIOutput::ProcessVideo`).
    pub fn process_video(
        &mut self,
        picture: Picture,
        cc: Option<VlcFrame>,
        now: VlcTick,
    ) -> VlcResult<()> {
        self.check_clock_drift(now);

        if self.video.pic_nosignal.is_some() && !self.config.fake_driver {
            let stream_time_opt = self
                .output
                .as_ref()
                .and_then(|out| out.get_scheduled_stream_time(CLOCK_FREQ).ok());
            if let Some((stream_time, _playback_speed)) = stream_time_opt {
                let threshold = vlc_tick_from_sec(self.video.nosignal_delay as i64);
                if picture.date.saturating_sub(stream_time) > threshold {
                    self.log(SdiLogLevel::Info, "no signal");
                    if let Some(mut nosig) = self.video.pic_nosignal.clone() {
                        nosig.date = stream_time + NOSIGNAL_SCHEDULE_OFFSET;
                        let _ = self.do_process_video(nosig, None);
                    }
                }
            }
        }

        self.do_process_video(picture, cc)
    }

    /// Builds a DeckLink video frame, fills VANC/V210 or 8-bit UYVY lines, and schedules it
    /// (`DBMSDIOutput::doProcessVideo`).
    pub fn do_process_video(
        &mut self,
        mut picture: Picture,
        cc: Option<VlcFrame>,
    ) -> VlcResult<()> {
        let w = self.video.configured_fmt.video.visible_width as i32;
        let h = self.video.configured_fmt.video.visible_height as i32;

        if self.config.fake_driver {
            return Ok(());
        }

        let pixel_format = if self.video.tenbits {
            BmdPixelFormat::Format10BitYuv
        } else {
            BmdPixelFormat::Format8BitYuv
        };

        let mut dl_frame = {
            let out = self
                .output
                .as_mut()
                .ok_or_else(|| VlcError::Generic("No DeckLink output".to_string()))?;
            match out.create_video_frame(w, h, w.saturating_mul(3), pixel_format) {
                Ok(frame) => frame,
                Err(hr) => {
                    self.log(
                        SdiLogLevel::Error,
                        format!("Failed to create video frame:0x{:X}", hr as u32),
                    );
                    return Err(VlcError::Generic(format!(
                        "Failed to create video frame: 0x{:X}",
                        hr as u32
                    )));
                }
            }
        };

        let stride = dl_frame.row_bytes();

        if self.video.tenbits {
            let mut vanc = {
                let out = self.output.as_mut().expect("checked above");
                match out.create_ancillary_data(BmdPixelFormat::Format10BitYuv) {
                    Ok(v) => v,
                    Err(hr) => {
                        self.log(
                            SdiLogLevel::Error,
                            format!("Failed to create vanc:0x{:X}", hr as u32),
                        );
                        return Err(VlcError::Generic(format!(
                            "Failed to create vanc: 0x{:X}",
                            hr as u32
                        )));
                    }
                }
            };

            match vanc.get_buffer_for_vertical_blanking_line(self.ancillary.afd_line) {
                Ok(buf) => {
                    let afd = SdiAfd::new(self.ancillary.afd, self.ancillary.ar);
                    afd.fill_buffer(buf, stride);
                }
                Err(hr) => {
                    self.log(
                        SdiLogLevel::Error,
                        format!(
                            "Failed to get VBI line {}:0x{:X}",
                            self.ancillary.afd_line, hr as u32
                        ),
                    );
                    return Err(VlcError::Generic("Failed to get VBI AFD line".to_string()));
                }
            }

            if let Some(ref cc_block) = cc {
                match vanc.get_buffer_for_vertical_blanking_line(self.ancillary.captions_line) {
                    Ok(buf) => {
                        let captions = SdiCaptions::new(
                            &cc_block.data,
                            self.timescale,
                            self.frame_duration,
                        );
                        captions.fill_buffer(buf, stride);
                    }
                    Err(hr) => {
                        self.log(
                            SdiLogLevel::Error,
                            format!(
                                "Failed to get VBI line {}:0x{:X}",
                                self.ancillary.captions_line, hr as u32
                            ),
                        );
                        return Err(VlcError::Generic(
                            "Failed to get VBI captions line".to_string(),
                        ));
                    }
                }
            }

            v210_convert(&picture, stride, dl_frame.bytes_mut());

            let set_vanc_hr = dl_frame.set_ancillary_data(vanc);
            if set_vanc_hr != S_OK {
                self.log(
                    SdiLogLevel::Error,
                    format!("Failed to set vanc:0x{:X}", set_vanc_hr as u32),
                );
                return Err(VlcError::Generic("Failed to set vanc".to_string()));
            }
        } else if !picture.planes.is_empty() && h > 0 && w > 0 {
            let row_bytes_copy = (w as usize).saturating_mul(2);
            let src_pitch = picture.planes[0].pitch;
            let src_pixels = &picture.planes[0].pixels;
            let dst_pixels = dl_frame.bytes_mut();

            for y in 0..(h as usize) {
                let dst_off = y.saturating_mul(stride);
                let src_off = y.saturating_mul(src_pitch);
                if dst_off >= dst_pixels.len() || src_off >= src_pixels.len() {
                    break;
                }
                let avail = row_bytes_copy
                    .min(dst_pixels.len() - dst_off)
                    .min(src_pixels.len() - src_off);
                dst_pixels[dst_off..dst_off + avail]
                    .copy_from_slice(&src_pixels[src_off..src_off + avail]);
            }
        }

        if self.timescale <= 0 {
            return Err(VlcError::Generic("Invalid timescale".to_string()));
        }

        let length =
            ((self.frame_duration as i128 * CLOCK_FREQ as i128) / self.timescale as i128)
                as BmdTimeValue;
        picture.date -= self.clock.offset;
        let schedule_time: BmdTimeValue = picture.date + DECKLINK_SCHED_OFFSET;

        let sched_hr = self
            .output
            .as_mut()
            .expect("checked above")
            .schedule_video_frame(dl_frame, schedule_time, length, CLOCK_FREQ);
        if sched_hr != S_OK {
            self.log(
                SdiLogLevel::Error,
                format!(
                    "Dropped Video frame {}:0x{:X}",
                    picture.date, sched_hr as u32
                ),
            );
            return Err(VlcError::Generic(format!(
                "Dropped Video frame {}: 0x{:X}",
                picture.date, sched_hr as u32
            )));
        }

        self.last_timestamp = max(schedule_time, self.last_timestamp);

        if !self.running
            && (self.stream_start_time == VLC_TICK_INVALID
                || picture.date < self.stream_start_time)
        {
            self.stream_start_time = picture.date;
        }

        Ok(())
    }

    /// Compares DeckLink hardware reference clock against system time and adjusts
    /// `clock.offset` if drift exceeds `CLOCK_DRIFT_THRESHOLD` (`DBMSDIOutput::checkClockDrift`).
    pub fn check_clock_drift(&mut self, now: VlcTick) {
        if !self.running || self.config.fake_driver {
            return;
        }
        let Some(output) = self.output.as_ref() else {
            return;
        };
        let Ok((hardware_time, _time_in_frame, _ticks_per_frame)) =
            output.get_hardware_reference_clock(CLOCK_FREQ)
        else {
            return;
        };

        if self.clock.system_reference == VLC_TICK_INVALID {
            self.clock.system_reference = now;
            self.clock.hardware_reference = hardware_time;
        } else {
            let elapsed_system = now.saturating_sub(self.clock.system_reference);
            let elapsed_hardware = hardware_time.saturating_sub(self.clock.hardware_reference);
            let diff = elapsed_system.saturating_sub(elapsed_hardware);
            if diff.unsigned_abs()
                > self.clock.offset.unsigned_abs() + CLOCK_DRIFT_THRESHOLD.unsigned_abs()
            {
                self.clock.offset = diff;
                self.log(
                    SdiLogLevel::Info,
                    format!("offset now {} ms", self.clock.offset / 1_000),
                );
            }
        }
    }

    /// Returns true once the video stream and buffered video queue are drained
    /// (`DBMSDIOutput::isDrained`).
    pub fn is_drained(&self) -> bool {
        if self.running && (!self.video_stream_eos || !self.video_buffer.is_eos()) {
            return false;
        }
        true
    }
}

impl Drop for DbmSdiOutput {
    fn drop(&mut self) {
        if self.output.is_some() {
            self.feeder_sync.cancel();
            if let Some(handle) = self.feeder_thread.take() {
                let _ = handle.join();
            }
        }

        if let Some(output) = self.output.as_mut() {
            let _ = output.stop_scheduled_playback(self.last_timestamp, self.timescale);
            let _ = output.disable_video_output();
            let _ = output.disable_audio_output();
        }
        self.output = None;
        self.card = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockAncillary {
        lines: std::collections::HashMap<u32, Vec<u8>>,
    }

    impl MockAncillary {
        fn new() -> Self {
            Self {
                lines: std::collections::HashMap::new(),
            }
        }
    }

    impl DeckLinkAncillary for MockAncillary {
        fn get_buffer_for_vertical_blanking_line(&mut self, line: u32) -> Result<&mut [u8], HResult> {
            let entry = self.lines.entry(line).or_insert_with(|| vec![0u8; 256]);
            Ok(entry.as_mut_slice())
        }
    }

    struct MockFrame {
        data: Vec<u8>,
        row_bytes: usize,
        has_vanc: bool,
    }

    impl DeckLinkVideoFrame for MockFrame {
        fn bytes_mut(&mut self) -> &mut [u8] {
            &mut self.data
        }

        fn row_bytes(&self) -> usize {
            self.row_bytes
        }

        fn set_ancillary_data(&mut self, _vanc: Box<dyn DeckLinkAncillary>) -> HResult {
            self.has_vanc = true;
            S_OK
        }
    }

    struct MockDeckLinkOutput {
        running: bool,
        audio_enabled: bool,
        video_enabled: bool,
        preroll_ended: bool,
        scheduled_video_times: Vec<(BmdTimeValue, BmdTimeValue)>,
        scheduled_audio_times: Vec<(BmdTimeValue, u32)>,
        hw_clock_ticks: BmdTimeValue,
        stream_time: BmdTimeValue,
    }

    impl MockDeckLinkOutput {
        fn new() -> Self {
            Self {
                running: false,
                audio_enabled: false,
                video_enabled: false,
                preroll_ended: false,
                scheduled_video_times: Vec::new(),
                scheduled_audio_times: Vec::new(),
                hw_clock_ticks: 0,
                stream_time: 0,
            }
        }
    }

    impl DeckLinkOutput for MockDeckLinkOutput {
        fn is_scheduled_playback_running(&self) -> Result<bool, HResult> {
            Ok(self.running)
        }

        fn enable_audio_output(
            &mut self,
            _sample_rate: BmdAudioSampleRate,
            _sample_type: BmdAudioSampleType,
            _channel_count: u32,
            _stream_type: BmdAudioOutputStreamType,
        ) -> HResult {
            self.audio_enabled = true;
            S_OK
        }

        fn begin_audio_preroll(&mut self) -> HResult {
            S_OK
        }

        fn end_audio_preroll(&mut self) -> HResult {
            self.preroll_ended = true;
            S_OK
        }

        fn disable_audio_output(&mut self) -> HResult {
            self.audio_enabled = false;
            S_OK
        }

        fn match_display_mode(
            &self,
            vfmt: &VideoFormat,
            wanted_mode: BmdDisplayMode,
        ) -> Option<DeckLinkDisplayModeInfo> {
            let mode = if wanted_mode != BMD_MODE_UNKNOWN {
                wanted_mode
            } else {
                u32::from_be_bytes(*b"Hp60")
            };
            Some(DeckLinkDisplayModeInfo {
                mode,
                width: if vfmt.width > 0 { vfmt.width as i32 } else { 1920 },
                height: if vfmt.height > 0 { vfmt.height as i32 } else { 1080 },
                frame_duration: 1000,
                time_scale: 60000,
            })
        }

        fn does_support_video_mode(
            &self,
            _conn: BmdVideoConnection,
            _mode: BmdDisplayMode,
            _pixel_format: BmdPixelFormat,
            _flags: BmdVideoOutputFlags,
        ) -> Result<bool, HResult> {
            Ok(true)
        }

        fn enable_video_output(&mut self, _mode: BmdDisplayMode, _flags: BmdVideoOutputFlags) -> HResult {
            self.video_enabled = true;
            S_OK
        }

        fn disable_video_output(&mut self) -> HResult {
            self.video_enabled = false;
            S_OK
        }

        fn start_scheduled_playback(
            &mut self,
            _playback_start_time: BmdTimeValue,
            _time_scale: BmdTimeScale,
            _playback_speed: f64,
        ) -> HResult {
            self.running = true;
            S_OK
        }

        fn stop_scheduled_playback(
            &mut self,
            stop_playback_at_time: BmdTimeValue,
            _time_scale: BmdTimeScale,
        ) -> Result<BmdTimeValue, HResult> {
            self.running = false;
            Ok(stop_playback_at_time)
        }

        fn get_buffered_video_frame_count(&self) -> Result<u32, HResult> {
            Ok(self.scheduled_video_times.len() as u32)
        }

        fn get_buffered_audio_sample_frame_count(&self) -> Result<u32, HResult> {
            Ok(self.scheduled_audio_times.iter().map(|(_, c)| *c).sum())
        }

        fn get_scheduled_stream_time(
            &self,
            _desired_time_scale: BmdTimeScale,
        ) -> Result<(BmdTimeValue, f64), HResult> {
            Ok((self.stream_time, 1.0))
        }

        fn schedule_audio_samples(
            &mut self,
            _buffer: &[u8],
            sample_frame_count: u32,
            stream_time: BmdTimeValue,
            _time_scale: BmdTimeScale,
        ) -> Result<u32, HResult> {
            self.scheduled_audio_times.push((stream_time, sample_frame_count));
            Ok(sample_frame_count)
        }

        fn create_video_frame(
            &mut self,
            width: i32,
            height: i32,
            row_bytes: i32,
            _pixel_format: BmdPixelFormat,
        ) -> Result<Box<dyn DeckLinkVideoFrame>, HResult> {
            let rb = row_bytes.max(0) as usize;
            let h = height.max(0) as usize;
            let _ = width;
            Ok(Box::new(MockFrame {
                data: vec![0u8; rb * h],
                row_bytes: rb,
                has_vanc: false,
            }))
        }

        fn create_ancillary_data(
            &mut self,
            _pixel_format: BmdPixelFormat,
        ) -> Result<Box<dyn DeckLinkAncillary>, HResult> {
            Ok(Box::new(MockAncillary::new()))
        }

        fn schedule_video_frame(
            &mut self,
            _frame: Box<dyn DeckLinkVideoFrame>,
            display_time: BmdTimeValue,
            display_duration: BmdTimeValue,
            _time_scale: BmdTimeScale,
        ) -> HResult {
            self.scheduled_video_times.push((display_time, display_duration));
            S_OK
        }

        fn get_hardware_reference_clock(
            &self,
            _desired_time_scale: BmdTimeScale,
        ) -> Result<(BmdTimeValue, BmdTimeValue, BmdTimeValue), HResult> {
            Ok((self.hw_clock_ticks, 0, 16_666))
        }
    }

    struct MockDeckLinkCard {
        name: String,
        max_channels: i64,
        conn: BmdVideoConnection,
    }

    impl DeckLinkCard for MockDeckLinkCard {
        fn model_name(&self) -> Result<String, HResult> {
            Ok(self.name.clone())
        }

        fn max_audio_channels(&self) -> Result<i64, HResult> {
            Ok(self.max_channels)
        }

        fn video_output_connections_mask(&self) -> Result<i64, HResult> {
            Ok(0xff)
        }

        fn set_video_output_connection(&mut self, conn: BmdVideoConnection) -> HResult {
            self.conn = conn;
            S_OK
        }

        fn open_output(&mut self) -> Result<Box<dyn DeckLinkOutput>, HResult> {
            Ok(Box::new(MockDeckLinkOutput::new()))
        }
    }

    struct MockDeckLinkIterator {
        cards: VecDeque<Box<dyn DeckLinkCard>>,
    }

    impl DeckLinkIterator for MockDeckLinkIterator {
        fn next_card(&mut self) -> Option<Box<dyn DeckLinkCard>> {
            self.cards.pop_front()
        }
    }

    fn make_iterator(max_channels: i64) -> MockDeckLinkIterator {
        let mut cards: VecDeque<Box<dyn DeckLinkCard>> = VecDeque::new();
        cards.push_back(Box::new(MockDeckLinkCard {
            name: "DeckLink Duo 2".to_string(),
            max_channels,
            conn: BmdVideoConnection::Sdi,
        }));
        MockDeckLinkIterator { cards }
    }

    #[test]
    fn parses_connections_modes_and_timing_constants() {
        assert_eq!(get_vconn(None), BmdVideoConnection::Sdi);
        assert_eq!(get_vconn(Some("hdmi")), BmdVideoConnection::Hdmi);
        assert_eq!(get_vconn(Some("opticalsdi")), BmdVideoConnection::OpticalSdi);
        assert_eq!(get_vconn(Some("svideo")), BmdVideoConnection::SVideo);

        assert!(parse_wanted_mode("Hp60").is_ok());
        assert!(parse_wanted_mode("12345").is_err());
        assert_eq!(SAMPLES_PER_FRAME, 384);
        assert_eq!(DECKLINK_PREROLL, 750_000);
        assert_eq!(DECKLINK_SCHED_OFFSET, 50_000);
    }

    #[test]
    fn configures_video_and_audio_and_rejects_excess_channels() {
        let mut cfg = SdiOutputConfig::default();
        cfg.tenbits = true;
        cfg.audio_channels = 8;
        let mut out = DbmSdiOutput::new(cfg);

        let mut iter = make_iterator(16);
        out.open(&mut iter).expect("open should succeed");

        let vfmt = VideoFormat {
            width: 1920,
            height: 1080,
            ..Default::default()
        };
        out.configure_video(&vfmt).expect("video config should succeed");
        assert_eq!(out.video.configured_fmt.codec, VLC_CODEC_I422_10L);
        assert_eq!(out.frame_timing(), (1000, 60000));

        let afmt = AudioFormat {
            channels: 8,
            rate: 48_000,
        };
        out.configure_audio(&afmt).expect("audio config should succeed");
        assert!(out.audio.configured);

        // Card supporting only 2 channels must reject an 8-channel multiplex.
        let mut cfg_small = SdiOutputConfig::default();
        cfg_small.audio_channels = 8;
        let mut out_small = DbmSdiOutput::new(cfg_small);
        let mut iter_small = make_iterator(2);
        out_small.open(&mut iter_small).expect("open should succeed");
        assert!(out_small.configure_audio(&afmt).is_err());
    }

    #[test]
    fn schedules_preroll_video_vanc_v210_and_audio() {
        let mut cfg = SdiOutputConfig::default();
        cfg.tenbits = true;
        cfg.audio_channels = 2;
        let mut out = DbmSdiOutput::new(cfg);
        let mut iter = make_iterator(8);
        out.open(&mut iter).unwrap();

        let vfmt = VideoFormat {
            chroma: VLC_CODEC_UYVY,
            width: 12,
            height: 2,
            visible_width: 12,
            visible_height: 2,
            ..Default::default()
        };
        out.configure_video(&vfmt).unwrap();
        out.configure_audio(&AudioFormat {
            channels: 2,
            rate: 48_000,
        })
        .unwrap();

        // Feed enough 60fps frames to satisfy 750ms preroll (45 frames).
        let base_pts = vlc_tick_from_sec(10);
        for i in 0..46 {
            let pic_pts = base_pts + i * (CLOCK_FREQ / 60);
            let plane = PicturePlane {
                pixels: vec![0x80u8; 12 * 2 * 2],
                pitch: 12 * 2,
            };
            out.video_buffer
                .enqueue(Picture::new(out.video.configured_fmt.video.clone(), pic_pts, vec![plane]));
            let mut cc = VlcFrame::new(vec![0x96, 0x69, 0x01, 0x02]);
            cc.pts = pic_pts;
            out.captions_buffer.enqueue(cc);
        }

        for i in 0..100 {
            let mut aframe = VlcFrame::new(vec![0u8; SAMPLES_PER_FRAME as usize * 4]);
            aframe.pts = base_pts + (i as i64) * (SAMPLES_PER_FRAME as i64 * CLOCK_FREQ / 48_000);
            aframe.nb_samples = SAMPLES_PER_FRAME;
            out.audio_multiplex.push_frame(aframe);
        }

        let now = base_pts + DECKLINK_PREROLL + vlc_tick_from_ms(50);
        out.do_schedule(now).expect("preroll scheduling should finish");
        assert!(out.is_running());
        assert_eq!(out.stream_start_time(), base_pts);
        assert!(out.last_timestamp() >= base_pts + DECKLINK_SCHED_OFFSET);
    }

    #[test]
    fn tracks_clock_drift_and_drain_state() {
        let mut out = DbmSdiOutput::new(SdiOutputConfig::default());
        let mut iter = make_iterator(8);
        out.open(&mut iter).unwrap();
        out.configure_video(&VideoFormat {
            width: 1920,
            height: 1080,
            ..Default::default()
        })
        .unwrap();

        // Simulate playback running and check drift compensation.
        out.stream_start_time = vlc_tick_from_sec(1);
        out.start_playback().unwrap();
        assert!(!out.is_drained());

        out.check_clock_drift(vlc_tick_from_sec(2));
        assert_eq!(out.clock.system_reference, vlc_tick_from_sec(2));
        assert_eq!(out.clock.offset, 0);

        // Hardware stays at 0 while system advances by 20ms (> 15ms threshold).
        out.check_clock_drift(vlc_tick_from_sec(2) + vlc_tick_from_ms(20));
        assert_eq!(out.clock.offset, vlc_tick_from_ms(20));

        out.set_video_stream_eos(true);
        out.video_buffer.drain();
        assert!(out.is_drained());
    }
}
