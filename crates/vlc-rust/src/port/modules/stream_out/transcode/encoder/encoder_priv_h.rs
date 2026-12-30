//! Pure-Rust port of `videolan/vlc` `modules/stream_out/transcode/encoder/encoder_priv.h`.
//!
//! Transcoding encoders private interface: defines [`transcode_encoder_t`],
//! encoder configuration and format descriptors, picture FIFO and synchronization
//! primitives, and the open/encode/drain/test/stop entry points for audio,
//! video, and SPU transcoding encoders.
//!
//! Upstream provenance:
//! - File: `modules/stream_out/transcode/encoder/encoder_priv.h`
//! - Copyright (C) 2018 VideoLabs, VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::collections::VecDeque;
use std::sync::{Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::prelude::*;

/// Default encoder framerate numerator (`ENC_FRAMERATE` in `encoder.h`).
pub const ENC_FRAMERATE: u32 = 25 * 1000;
/// Default encoder framerate denominator (`ENC_FRAMERATE_BASE` in `encoder.h`).
pub const ENC_FRAMERATE_BASE: u32 = 1000;

/// Counting semaphore mirroring VLC's `vlc_sem_t`.
#[derive(Debug)]
pub struct vlc_sem_t {
    state: Mutex<usize>,
    cond: Condvar,
}

pub type VlcSem = vlc_sem_t;

impl Default for vlc_sem_t {
    fn default() -> Self {
        Self::new(0)
    }
}

impl vlc_sem_t {
    /// Creates a new semaphore initialized with `initial` permits.
    pub fn new(initial: usize) -> Self {
        Self {
            state: Mutex::new(initial),
            cond: Condvar::new(),
        }
    }

    /// Increments the permit count by one and wakes one waiting thread.
    pub fn post(&self) {
        if let Ok(mut count) = self.state.lock() {
            *count = count.saturating_add(1);
            self.cond.notify_one();
        }
    }

    /// Attempts to acquire one permit without blocking.
    pub fn try_wait(&self) -> bool {
        if let Ok(mut count) = self.state.lock() {
            if *count > 0 {
                *count -= 1;
                return true;
            }
        }
        false
    }

    /// Waits up to `timeout` to acquire a permit, returning `true` if acquired.
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let Ok(mut count) = self.state.lock() else {
            return false;
        };
        if *count > 0 {
            *count -= 1;
            return true;
        }
        let Ok((mut guard, _)) = self.cond.wait_timeout_while(count, timeout, |c| *c == 0) else {
            return false;
        };
        if *guard > 0 {
            *guard -= 1;
            true
        } else {
            false
        }
    }

    /// Returns the current permit count snapshot.
    pub fn value(&self) -> usize {
        self.state.lock().map(|g| *g).unwrap_or(0)
    }
}

/// Video elementary stream format (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct video_format_t {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
}

pub type VideoFormat = video_format_t;

impl Default for video_format_t {
    fn default() -> Self {
        Self {
            i_chroma: VlcFourcc(0),
            i_width: 0,
            i_height: 0,
            i_visible_width: 0,
            i_visible_height: 0,
            i_x_offset: 0,
            i_y_offset: 0,
            i_frame_rate: 0,
            i_frame_rate_base: 1,
            i_sar_num: 1,
            i_sar_den: 1,
        }
    }
}

/// Audio elementary stream format (`audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct audio_format_t {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_channels: u16,
    pub i_physical_channels: u32,
    pub i_bitspersample: u16,
    pub i_bytes_per_frame: u32,
    pub i_frame_length: u32,
}

pub type AudioFormat = audio_format_t;

impl Default for audio_format_t {
    fn default() -> Self {
        Self {
            i_format: VlcFourcc(0),
            i_rate: 0,
            i_channels: 0,
            i_physical_channels: 0,
            i_bitspersample: 0,
            i_bytes_per_frame: 0,
            i_frame_length: 0,
        }
    }
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct es_format_t {
    pub i_cat: EsCategory,
    pub i_codec: VlcFourcc,
    pub i_original_fourcc: VlcFourcc,
    pub i_id: i32,
    pub i_group: i32,
    pub i_bitrate: u32,
    pub psz_language: Option<String>,
    pub video: video_format_t,
    pub audio: audio_format_t,
    pub p_extra: Vec<u8>,
}

pub type EsFormat = es_format_t;

impl Default for es_format_t {
    fn default() -> Self {
        Self::init(EsCategory::Unknown, VlcFourcc(0))
    }
}

impl es_format_t {
    /// Initializes an `es_format_t` for the given category and fourcc codec (`es_format_Init`).
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        let mut video = video_format_t::default();
        let mut audio = audio_format_t::default();
        match cat {
            EsCategory::Video => video.i_chroma = codec,
            EsCategory::Audio => audio.i_format = codec,
            _ => {}
        }
        Self {
            i_cat: cat,
            i_codec: codec,
            i_original_fourcc: codec,
            i_id: -1,
            i_group: 0,
            i_bitrate: 0,
            psz_language: None,
            video,
            audio,
            p_extra: Vec::new(),
        }
    }
}

/// Decoded video frame (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct picture_t {
    pub format: video_format_t,
    pub date: VlcTick,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub i_nb_fields: u32,
    pub data: Vec<u8>,
}

pub type Picture = picture_t;

impl picture_t {
    /// Creates a new `picture_t` with the given format and pixel buffer.
    pub fn new(format: video_format_t, data: Vec<u8>) -> Self {
        Self {
            format,
            date: VLC_TICK_INVALID,
            b_progressive: true,
            b_top_field_first: false,
            i_nb_fields: 2,
            data,
        }
    }
}

/// Subpicture unit (`subpicture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct subpicture_t {
    pub i_start: VlcTick,
    pub i_stop: VlcTick,
    pub b_ephemeral: bool,
    pub b_subtitle: bool,
    pub data: Vec<u8>,
}

pub type Subpicture = subpicture_t;

impl Default for subpicture_t {
    fn default() -> Self {
        Self {
            i_start: VLC_TICK_INVALID,
            i_stop: VLC_TICK_INVALID,
            b_ephemeral: false,
            b_subtitle: true,
            data: Vec::new(),
        }
    }
}

/// Thread-safe picture FIFO mirroring `<vlc_picture_fifo.h>` (`picture_fifo_t`).
#[derive(Debug, Default)]
pub struct picture_fifo_t {
    queue: Mutex<VecDeque<picture_t>>,
}

pub type PictureFifo = picture_fifo_t;

impl picture_fifo_t {
    /// Creates an empty picture FIFO (`picture_fifo_New`).
    pub fn new() -> Self {
        Self {
            queue: Mutex::new(VecDeque::new()),
        }
    }

    /// Appends a picture to the back of the FIFO (`picture_fifo_Push`).
    pub fn push(&self, pic: picture_t) -> VlcResult<()> {
        let mut q = self
            .queue
            .lock()
            .map_err(|_| VlcError::Generic("picture FIFO lock poisoned".into()))?;
        q.push_back(pic);
        Ok(())
    }

    /// Pops the oldest picture from the front of the FIFO (`picture_fifo_Pop`).
    pub fn pop(&self) -> Option<picture_t> {
        self.queue.lock().ok().and_then(|mut q| q.pop_front())
    }

    /// Discards all queued pictures (`picture_fifo_Flush`).
    pub fn flush(&self) {
        if let Ok(mut q) = self.queue.lock() {
            q.clear();
        }
    }

    /// Returns the number of pictures currently buffered.
    pub fn len(&self) -> usize {
        self.queue.lock().map(|q| q.len()).unwrap_or(0)
    }

    /// Returns `true` if the FIFO contains no pictures.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Thread pool settings for threaded video encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TranscodeVideoThreadsConfig {
    pub i_count: u32,
    pub pool_size: u32,
}

/// Video-specific transcode encoder settings.
#[derive(Debug, Clone, PartialEq)]
pub struct TranscodeVideoConfig {
    pub i_bitrate: u32,
    pub f_scale: f32,
    pub i_width: u32,
    pub i_maxwidth: u32,
    pub i_height: u32,
    pub i_maxheight: u32,
    pub b_hurry_up: bool,
    pub fps: VlcRational,
    pub threads: TranscodeVideoThreadsConfig,
}

impl Default for TranscodeVideoConfig {
    fn default() -> Self {
        Self {
            i_bitrate: 0,
            f_scale: 0.0,
            i_width: 0,
            i_maxwidth: 0,
            i_height: 0,
            i_maxheight: 0,
            b_hurry_up: false,
            fps: VlcRational::default(),
            threads: TranscodeVideoThreadsConfig::default(),
        }
    }
}

/// Audio-specific transcode encoder settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TranscodeAudioConfig {
    pub i_bitrate: u32,
    pub i_sample_rate: u32,
    pub i_channels: u32,
}

/// Subtitle/SPU-specific transcode encoder settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TranscodeSpuConfig {
    pub i_width: u32,
    pub i_height: u32,
}

/// Transcode encoder configuration (`transcode_encoder_config_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct transcode_encoder_config_t {
    pub i_codec: VlcFourcc,
    pub psz_name: Option<String>,
    pub psz_lang: Option<String>,
    pub config_chain: Vec<(String, String)>,
    pub video: TranscodeVideoConfig,
    pub audio: TranscodeAudioConfig,
    pub spu: TranscodeSpuConfig,
}

pub type TranscodeEncoderConfig = transcode_encoder_config_t;

/// Operations implemented by a concrete VLC encoder backend (`vlc_encoder_operations`).
pub trait EncoderOps: Send {
    /// Opens and validates formats for this encoder instance.
    fn open(
        &mut self,
        fmt_in: &mut es_format_t,
        fmt_out: &mut es_format_t,
        cfg: &transcode_encoder_config_t,
    ) -> VlcResult<()>;

    /// Encodes a video picture (or `None` to flush/drain).
    fn encode_video(&mut self, pic: Option<picture_t>) -> VlcResult<Vec<VlcFrame>> {
        let _ = pic;
        Err(VlcError::Unsupported("video encoding not supported by backend".into()))
    }

    /// Encodes an audio block (or `None` to flush/drain).
    fn encode_audio(&mut self, block: Option<VlcFrame>) -> VlcResult<Vec<VlcFrame>> {
        let _ = block;
        Err(VlcError::Unsupported("audio encoding not supported by backend".into()))
    }

    /// Encodes a subpicture unit.
    fn encode_spu(&mut self, spu: Option<subpicture_t>) -> VlcResult<Vec<VlcFrame>> {
        let _ = spu;
        Err(VlcError::Unsupported("spu encoding not supported by backend".into()))
    }

    /// Drains any remaining buffered packets from the encoder.
    fn drain(&mut self) -> VlcResult<Vec<VlcFrame>> {
        Ok(Vec::new())
    }

    /// Closes the encoder backend and releases internal resources.
    fn close(&mut self) {}
}

/// Core VLC encoder object (`encoder_t`).
pub struct encoder_t {
    pub fmt_in: es_format_t,
    pub fmt_out: es_format_t,
    pub p_cfg: Vec<(String, String)>,
    pub b_opened: bool,
    pub ops: Option<Box<dyn EncoderOps>>,
}

pub type Encoder = encoder_t;

impl Default for encoder_t {
    fn default() -> Self {
        Self::new(EsCategory::Unknown, VlcFourcc(0))
    }
}

impl encoder_t {
    /// Creates an un-opened `encoder_t` for the given stream category and codec.
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            fmt_in: es_format_t::init(cat, codec),
            fmt_out: es_format_t::init(cat, codec),
            p_cfg: Vec::new(),
            b_opened: false,
            ops: None,
        }
    }

    /// Attaches a concrete encoder backend implementation.
    pub fn with_ops(mut self, ops: Box<dyn EncoderOps>) -> Self {
        self.ops = Some(ops);
        self
    }

    /// Returns `true` if a backend module is opened.
    pub fn is_opened(&self) -> bool {
        self.b_opened && self.ops.is_some()
    }
}

/// Transcoding encoder wrapper (`struct transcode_encoder_t` in `encoder_priv.h`).
pub struct transcode_encoder_t {
    pub p_encoder: Option<Box<encoder_t>>,
    pub thread: Option<JoinHandle<()>>,
    pub lock_out: Mutex<()>,
    pub b_abort: bool,
    pub pp_pics: Option<picture_fifo_t>,
    pub picture_pool_has_room: vlc_sem_t,
    pub cond: Condvar,
    /// Output buffers chain (`block_t *p_buffers`).
    pub p_buffers: VecDeque<VlcFrame>,
    pub b_threaded: bool,
}

pub type TranscodeEncoder = transcode_encoder_t;

impl transcode_encoder_t {
    /// Allocates a new `transcode_encoder_t` wrapping `encoder` and initializing
    /// the video picture FIFO when `cat == EsCategory::Video`.
    pub fn new(encoder: encoder_t, cat: EsCategory) -> Self {
        let pp_pics = if cat == EsCategory::Video {
            Some(picture_fifo_t::new())
        } else {
            None
        };
        Self {
            p_encoder: Some(Box::new(encoder)),
            thread: None,
            lock_out: Mutex::new(()),
            b_abort: false,
            pp_pics,
            picture_pool_has_room: vlc_sem_t::new(0),
            cond: Condvar::new(),
            p_buffers: VecDeque::new(),
            b_threaded: false,
        }
    }

    /// Appends encoded output blocks to `p_buffers` under `lock_out`.
    pub fn push_output_buffers(&mut self, frames: Vec<VlcFrame>) -> VlcResult<()> {
        let _guard = self
            .lock_out
            .lock()
            .map_err(|_| VlcError::Generic("encoder output lock poisoned".into()))?;
        self.p_buffers.extend(frames);
        Ok(())
    }

    /// Drains all currently queued output blocks from `p_buffers` under `lock_out`.
    pub fn take_output_buffers(&mut self) -> VlcResult<Vec<VlcFrame>> {
        let _guard = self
            .lock_out
            .lock()
            .map_err(|_| VlcError::Generic("encoder output lock poisoned".into()))?;
        Ok(self.p_buffers.drain(..).collect())
    }
}

fn require_encoder(p_enc: &mut transcode_encoder_t) -> VlcResult<&mut encoder_t> {
    p_enc
        .p_encoder
        .as_deref_mut()
        .ok_or(VlcError::NoObj)
}

fn open_encoder_for_category(
    p_enc: &mut transcode_encoder_t,
    p_cfg: &transcode_encoder_config_t,
    expected_cat: EsCategory,
) -> VlcResult<()> {
    let encoder = require_encoder(p_enc)?;
    encoder.p_cfg = p_cfg.config_chain.clone();
    encoder.fmt_out.i_cat = expected_cat;
    encoder.fmt_out.i_codec = p_cfg.i_codec;
    if let Some(lang) = &p_cfg.psz_lang {
        encoder.fmt_in.psz_language = Some(lang.clone());
        encoder.fmt_out.psz_language = Some(lang.clone());
    }
    encoder.b_opened = false;

    let Some(ops) = encoder.ops.as_mut() else {
        return Err(VlcError::Unsupported(format!(
            "no encoder module attached for {:?} codec {}",
            expected_cat, p_cfg.i_codec
        )));
    };

    ops.open(&mut encoder.fmt_in, &mut encoder.fmt_out, p_cfg)?;
    encoder.b_opened = true;
    Ok(())
}

/// Opens the audio transcoding encoder (`transcode_encoder_audio_open`).
pub fn transcode_encoder_audio_open(
    p_enc: &mut transcode_encoder_t,
    p_cfg: &transcode_encoder_config_t,
) -> VlcResult<()> {
    open_encoder_for_category(p_enc, p_cfg, EsCategory::Audio)?;
    let encoder = require_encoder(p_enc)?;
    if encoder.fmt_out.audio.i_format == VlcFourcc(0) {
        encoder.fmt_out.audio.i_format = encoder.fmt_out.i_codec;
    }
    Ok(())
}

/// Opens the video transcoding encoder (`transcode_encoder_video_open`).
pub fn transcode_encoder_video_open(
    p_enc: &mut transcode_encoder_t,
    p_cfg: &transcode_encoder_config_t,
) -> VlcResult<()> {
    open_encoder_for_category(p_enc, p_cfg, EsCategory::Video)?;
    p_enc.b_abort = false;
    if p_enc.pp_pics.is_none() {
        p_enc.pp_pics = Some(picture_fifo_t::new());
    }
    if p_cfg.video.threads.i_count >= 1 {
        p_enc.b_threaded = true;
        let permits = p_cfg.video.threads.pool_size.max(1) as usize;
        p_enc.picture_pool_has_room = vlc_sem_t::new(permits);
    } else {
        p_enc.b_threaded = false;
    }
    Ok(())
}

/// Opens the subtitle/SPU transcoding encoder (`transcode_encoder_spu_open`).
pub fn transcode_encoder_spu_open(
    p_enc: &mut transcode_encoder_t,
    p_cfg: &transcode_encoder_config_t,
) -> VlcResult<()> {
    open_encoder_for_category(p_enc, p_cfg, EsCategory::Spu)
}

/// Signals abort, flushes queued video pictures, and joins any worker thread
/// (`transcode_encoder_video_stop`).
pub fn transcode_encoder_video_stop(p_enc: &mut transcode_encoder_t) {
    if p_enc.b_threaded {
        p_enc.b_abort = true;
        p_enc.picture_pool_has_room.post();
        p_enc.cond.notify_all();
        if let Some(handle) = p_enc.thread.take() {
            let _ = handle.join();
        }
        p_enc.b_threaded = false;
    } else {
        p_enc.b_abort = true;
    }
    if let Some(fifo) = &p_enc.pp_pics {
        fifo.flush();
    }
}

/// Encodes a video picture (`transcode_encoder_video_encode`).
///
/// In synchronous mode, encodes `p_pic` directly via the underlying encoder.
/// In threaded mode, waits for pool room (if needed), enqueues `p_pic` into
/// `pp_pics`, wakes the consumer via `cond`, and returns any ready output frames
/// from `p_buffers`.
pub fn transcode_encoder_video_encode(
    p_enc: &mut transcode_encoder_t,
    p_pic: Option<picture_t>,
) -> VlcResult<Vec<VlcFrame>> {
    if p_enc.b_abort {
        return Err(VlcError::Eof);
    }

    if p_enc.b_threaded {
        if let Some(pic) = p_pic {
            let _ = p_enc.picture_pool_has_room.try_wait();
            let fifo = p_enc
                .pp_pics
                .as_ref()
                .ok_or_else(|| VlcError::Generic("missing picture FIFO".into()))?;
            fifo.push(pic)?;
            p_enc.cond.notify_one();

            // If no external worker thread is attached, process immediately so
            // single-process callers still make forward progress without stalling.
            if p_enc.thread.is_none() {
                if let Some(queued) = fifo.pop() {
                    let frames = {
                        let encoder = require_encoder(p_enc)?;
                        let ops = encoder
                            .ops
                            .as_mut()
                            .ok_or_else(|| VlcError::Unsupported("encoder not opened".into()))?;
                        ops.encode_video(Some(queued))?
                    };
                    p_enc.picture_pool_has_room.post();
                    p_enc.push_output_buffers(frames)?;
                }
            }
        }
        return p_enc.take_output_buffers();
    }

    let encoder = require_encoder(p_enc)?;
    if !encoder.b_opened {
        return Err(VlcError::InvalidArg("video encoder is not opened".into()));
    }
    let ops = encoder
        .ops
        .as_mut()
        .ok_or_else(|| VlcError::Unsupported("encoder ops missing".into()))?;
    ops.encode_video(p_pic)
}

/// Encodes an audio frame block (`transcode_encoder_audio_encode`).
pub fn transcode_encoder_audio_encode(
    p_enc: &mut transcode_encoder_t,
    p_block: Option<VlcFrame>,
) -> VlcResult<Vec<VlcFrame>> {
    let encoder = require_encoder(p_enc)?;
    if !encoder.b_opened {
        return Err(VlcError::InvalidArg("audio encoder is not opened".into()));
    }
    let ops = encoder
        .ops
        .as_mut()
        .ok_or_else(|| VlcError::Unsupported("encoder ops missing".into()))?;
    ops.encode_audio(p_block)
}

/// Encodes a subpicture (`transcode_encoder_spu_encode`).
pub fn transcode_encoder_spu_encode(
    p_enc: &mut transcode_encoder_t,
    p_spu: Option<subpicture_t>,
) -> VlcResult<Vec<VlcFrame>> {
    let encoder = require_encoder(p_enc)?;
    if !encoder.b_opened {
        return Err(VlcError::InvalidArg("spu encoder is not opened".into()));
    }
    let ops = encoder
        .ops
        .as_mut()
        .ok_or_else(|| VlcError::Unsupported("encoder ops missing".into()))?;
    ops.encode_spu(p_spu)
}

/// Drains remaining encoded audio packets (`transcode_encoder_audio_drain`).
pub fn transcode_encoder_audio_drain(p_enc: &mut transcode_encoder_t) -> VlcResult<Vec<VlcFrame>> {
    let mut out = Vec::new();
    let encoder = require_encoder(p_enc)?;
    if !encoder.b_opened {
        return Ok(out);
    }
    if let Some(ops) = encoder.ops.as_mut() {
        out.extend(ops.encode_audio(None)?);
        out.extend(ops.drain()?);
    }
    Ok(out)
}

/// Drains remaining encoded video packets (`transcode_encoder_video_drain`).
pub fn transcode_encoder_video_drain(p_enc: &mut transcode_encoder_t) -> VlcResult<Vec<VlcFrame>> {
    let mut out = p_enc.take_output_buffers()?;

    // Flush any remaining pictures in pp_pics before draining the backend.
    while let Some(pic) = p_enc.pp_pics.as_ref().and_then(|fifo| fifo.pop()) {
        let encoder = require_encoder(p_enc)?;
        if let Some(ops) = encoder.ops.as_mut() {
            out.extend(ops.encode_video(Some(pic))?);
        }
        p_enc.picture_pool_has_room.post();
    }

    let encoder = require_encoder(p_enc)?;
    if !encoder.b_opened {
        return Ok(out);
    }
    if let Some(ops) = encoder.ops.as_mut() {
        out.extend(ops.encode_video(None)?);
        out.extend(ops.drain()?);
    }
    Ok(out)
}

/// Probes a video encoder configuration to determine the required input format
/// (`transcode_encoder_video_test`).
pub fn transcode_encoder_video_test(
    p_encoder: &mut encoder_t,
    p_cfg: &transcode_encoder_config_t,
    p_dec_fmtin: &es_format_t,
    i_codec_in: VlcFourcc,
    p_enc_wanted_in: &mut es_format_t,
) -> VlcResult<()> {
    let mut probe_in = p_dec_fmtin.clone();
    probe_in.i_cat = EsCategory::Video;
    probe_in.i_codec = i_codec_in;
    probe_in.video.i_chroma = i_codec_in;
    if probe_in.video.i_frame_rate == 0 || probe_in.video.i_frame_rate_base == 0 {
        probe_in.video.i_frame_rate = if p_cfg.video.fps.num > 0 {
            p_cfg.video.fps.num
        } else {
            ENC_FRAMERATE
        };
        probe_in.video.i_frame_rate_base = if p_cfg.video.fps.den > 0 {
            p_cfg.video.fps.den
        } else {
            ENC_FRAMERATE_BASE
        };
    }

    let mut probe_out = es_format_t::init(EsCategory::Video, p_cfg.i_codec);
    probe_out.i_bitrate = p_cfg.video.i_bitrate;
    probe_out.video.i_width = if p_cfg.video.i_width > 0 {
        p_cfg.video.i_width
    } else {
        probe_in.video.i_width
    };
    probe_out.video.i_height = if p_cfg.video.i_height > 0 {
        p_cfg.video.i_height
    } else {
        probe_in.video.i_height
    };
    probe_out.video.i_visible_width = probe_out.video.i_width;
    probe_out.video.i_visible_height = probe_out.video.i_height;
    probe_out.video.i_frame_rate = probe_in.video.i_frame_rate;
    probe_out.video.i_frame_rate_base = probe_in.video.i_frame_rate_base;

    let Some(ops) = p_encoder.ops.as_mut() else {
        return Err(VlcError::Unsupported(
            "no video encoder ops attached for probe".into(),
        ));
    };

    let res = ops.open(&mut probe_in, &mut probe_out, p_cfg);
    if res.is_ok() {
        *p_enc_wanted_in = probe_in;
        ops.close();
    }
    res
}

/// Probes an audio encoder configuration to determine the required input format
/// (`transcode_encoder_audio_test`).
pub fn transcode_encoder_audio_test(
    p_encoder: &mut encoder_t,
    p_cfg: &transcode_encoder_config_t,
    p_dec_out: &es_format_t,
    i_codec_in: VlcFourcc,
    p_enc_wanted_in: &mut es_format_t,
) -> VlcResult<()> {
    let mut probe_in = p_dec_out.clone();
    probe_in.i_cat = EsCategory::Audio;
    probe_in.i_codec = i_codec_in;
    probe_in.audio.i_format = i_codec_in;

    let mut probe_out = es_format_t::init(EsCategory::Audio, p_cfg.i_codec);
    probe_out.i_bitrate = p_cfg.audio.i_bitrate;
    probe_out.audio.i_rate = if p_cfg.audio.i_sample_rate > 0 {
        p_cfg.audio.i_sample_rate
    } else {
        p_dec_out.audio.i_rate
    };
    probe_out.audio.i_channels = if p_cfg.audio.i_channels > 0 {
        p_cfg.audio.i_channels as u16
    } else {
        p_dec_out.audio.i_channels
    };
    probe_out.audio.i_bitspersample = p_dec_out.audio.i_bitspersample;

    let Some(ops) = p_encoder.ops.as_mut() else {
        return Err(VlcError::Unsupported(
            "no audio encoder ops attached for probe".into(),
        ));
    };

    let res = ops.open(&mut probe_in, &mut probe_out, p_cfg);
    if res.is_ok() {
        *p_enc_wanted_in = probe_in;
        ops.close();
    }
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockVideoEncoder {
        wanted_chroma: VlcFourcc,
        buffered: Vec<VlcFrame>,
        closed: bool,
    }

    impl MockVideoEncoder {
        fn new(wanted_chroma: VlcFourcc) -> Self {
            Self {
                wanted_chroma,
                buffered: Vec::new(),
                closed: false,
            }
        }
    }

    impl EncoderOps for MockVideoEncoder {
        fn open(
            &mut self,
            fmt_in: &mut es_format_t,
            fmt_out: &mut es_format_t,
            cfg: &transcode_encoder_config_t,
        ) -> VlcResult<()> {
            if cfg.i_codec == VlcFourcc(0) {
                return Err(VlcError::InvalidArg("missing codec".into()));
            }
            fmt_in.i_codec = self.wanted_chroma;
            fmt_in.video.i_chroma = self.wanted_chroma;
            fmt_out.i_codec = cfg.i_codec;
            Ok(())
        }

        fn encode_video(&mut self, pic: Option<picture_t>) -> VlcResult<Vec<VlcFrame>> {
            match pic {
                Some(p) => {
                    let mut frame = VlcFrame::new(p.data);
                    frame.pts = p.date;
                    // Hold one frame in internal delay buffer to test drain.
                    let mut out = Vec::new();
                    if let Some(prev) = self.buffered.pop() {
                        out.push(prev);
                    }
                    self.buffered.push(frame);
                    Ok(out)
                }
                None => Ok(std::mem::take(&mut self.buffered)),
            }
        }

        fn close(&mut self) {
            self.closed = true;
        }
    }

    struct MockAudioEncoder;

    impl EncoderOps for MockAudioEncoder {
        fn open(
            &mut self,
            fmt_in: &mut es_format_t,
            fmt_out: &mut es_format_t,
            cfg: &transcode_encoder_config_t,
        ) -> VlcResult<()> {
            fmt_in.i_codec = VlcFourcc::from_bytes(*b"f32l");
            fmt_in.audio.i_format = fmt_in.i_codec;
            fmt_out.i_codec = cfg.i_codec;
            Ok(())
        }

        fn encode_audio(&mut self, block: Option<VlcFrame>) -> VlcResult<Vec<VlcFrame>> {
            match block {
                Some(mut b) => {
                    b.flags |= 1;
                    Ok(vec![b])
                }
                None => Ok(Vec::new()),
            }
        }

        fn drain(&mut self) -> VlcResult<Vec<VlcFrame>> {
            Ok(vec![VlcFrame::new(vec![0xAA])])
        }
    }

    #[test]
    fn video_open_encode_drain_and_stop_lifecycle() {
        let h264 = VlcFourcc::from_bytes(*b"h264");
        let i420 = VlcFourcc::from_bytes(*b"I420");
        let enc = encoder_t::new(EsCategory::Video, i420)
            .with_ops(Box::new(MockVideoEncoder::new(i420)));
        let mut trans = transcode_encoder_t::new(enc, EsCategory::Video);

        let mut cfg = transcode_encoder_config_t::default();
        cfg.i_codec = h264;
        cfg.video.threads.i_count = 2;
        cfg.video.threads.pool_size = 4;

        transcode_encoder_video_open(&mut trans, &cfg).expect("video open should succeed");
        assert!(trans.b_threaded);
        assert_eq!(trans.picture_pool_has_room.value(), 4);

        let mut pic1 = picture_t::new(video_format_t::default(), vec![1, 2, 3]);
        pic1.date = vlc_tick_from_ms(40);
        let mut pic2 = picture_t::new(video_format_t::default(), vec![4, 5, 6]);
        pic2.date = vlc_tick_from_ms(80);

        let out1 = transcode_encoder_video_encode(&mut trans, Some(pic1)).unwrap();
        assert!(out1.is_empty());
        let out2 = transcode_encoder_video_encode(&mut trans, Some(pic2)).unwrap();
        assert_eq!(out2.len(), 1);
        assert_eq!(out2[0].pts, vlc_tick_from_ms(40));

        let drained = transcode_encoder_video_drain(&mut trans).unwrap();
        assert_eq!(drained.len(), 1);
        assert_eq!(drained[0].pts, vlc_tick_from_ms(80));

        transcode_encoder_video_stop(&mut trans);
        assert!(trans.b_abort);
        assert!(!trans.b_threaded);
        assert_eq!(
            transcode_encoder_video_encode(&mut trans, None),
            Err(VlcError::Eof)
        );
    }

    #[test]
    fn audio_open_encode_and_drain() {
        let aac = VlcFourcc::from_bytes(*b"mp4a");
        let s16l = VlcFourcc::from_bytes(*b"s16l");
        let enc = encoder_t::new(EsCategory::Audio, s16l).with_ops(Box::new(MockAudioEncoder));
        let mut trans = transcode_encoder_t::new(enc, EsCategory::Audio);
        assert!(trans.pp_pics.is_none());

        let mut cfg = transcode_encoder_config_t::default();
        cfg.i_codec = aac;
        cfg.psz_lang = Some("eng".into());

        transcode_encoder_audio_open(&mut trans, &cfg).unwrap();
        let encoder = trans.p_encoder.as_ref().unwrap();
        assert_eq!(encoder.fmt_out.i_codec, aac);
        assert_eq!(encoder.fmt_out.psz_language.as_deref(), Some("eng"));

        let encoded =
            transcode_encoder_audio_encode(&mut trans, Some(VlcFrame::new(vec![10, 20]))).unwrap();
        assert_eq!(encoded.len(), 1);
        assert_eq!(encoded[0].flags, 1);

        let drained = transcode_encoder_audio_drain(&mut trans).unwrap();
        assert_eq!(drained.len(), 1);
        assert_eq!(drained[0].data, vec![0xAA]);
    }

    #[test]
    fn video_and_audio_test_negotiate_wanted_input_format() {
        let i420 = VlcFourcc::from_bytes(*b"I420");
        let nv12 = VlcFourcc::from_bytes(*b"NV12");
        let h264 = VlcFourcc::from_bytes(*b"h264");

        let mut v_enc =
            encoder_t::new(EsCategory::Video, nv12).with_ops(Box::new(MockVideoEncoder::new(i420)));
        let mut v_cfg = transcode_encoder_config_t::default();
        v_cfg.i_codec = h264;
        let dec_in = es_format_t::init(EsCategory::Video, nv12);
        let mut wanted_in = es_format_t::default();

        transcode_encoder_video_test(&mut v_enc, &v_cfg, &dec_in, nv12, &mut wanted_in).unwrap();
        assert_eq!(wanted_in.i_codec, i420);
        assert_eq!(wanted_in.video.i_chroma, i420);
        assert_eq!(wanted_in.video.i_frame_rate, ENC_FRAMERATE);

        let mut a_enc =
            encoder_t::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"s16l"))
                .with_ops(Box::new(MockAudioEncoder));
        let mut a_cfg = transcode_encoder_config_t::default();
        a_cfg.i_codec = VlcFourcc::from_bytes(*b"mp4a");
        let mut dec_out = es_format_t::init(EsCategory::Audio, VlcFourcc::from_bytes(*b"s16l"));
        dec_out.audio.i_rate = 48_000;
        dec_out.audio.i_channels = 2;
        let mut wanted_audio = es_format_t::default();

        transcode_encoder_audio_test(
            &mut a_enc,
            &a_cfg,
            &dec_out,
            VlcFourcc::from_bytes(*b"s16l"),
            &mut wanted_audio,
        )
        .unwrap();
        assert_eq!(wanted_audio.i_codec, VlcFourcc::from_bytes(*b"f32l"));
        assert_eq!(wanted_audio.audio.i_rate, 48_000);
    }

    #[test]
    fn semaphore_and_picture_fifo_behave_deterministically() {
        let sem = vlc_sem_t::new(1);
        assert!(sem.try_wait());
        assert!(!sem.try_wait());
        assert!(!sem.wait_timeout(Duration::from_millis(1)));
        sem.post();
        assert!(sem.wait_timeout(Duration::from_millis(1)));

        let fifo = picture_fifo_t::new();
        assert!(fifo.is_empty());
        fifo.push(picture_t::new(video_format_t::default(), vec![7])).unwrap();
        fifo.push(picture_t::new(video_format_t::default(), vec![8])).unwrap();
        assert_eq!(fifo.len(), 2);
        assert_eq!(fifo.pop().unwrap().data, vec![7]);
        fifo.flush();
        assert!(fifo.is_empty());
    }
}
