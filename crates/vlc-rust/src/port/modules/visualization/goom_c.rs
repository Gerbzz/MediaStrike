//! Pure-Rust port of `videolan/vlc` `modules/visualization/goom.c`.
//!
//! Based on `goom.c` (libgoom audio visualization filter plugin):
//! Copyright (C) 2003-2011 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@via.ecp.fr>, Gildas Bazin <gbazin@videolan.org>
//! Licensed under LGPL-2.1-or-later (compatible with GPL-2.0-or-later).

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use crate::prelude::*;

/// Module descriptor metadata mirroring `vlc_module_begin () ... vlc_module_end ()`.
pub const GOOM_SHORTNAME: &str = "Goom";
pub const GOOM_DESCRIPTION: &str = "Goom effect";
pub const GOOM_CAPABILITY: &str = "visualization";
pub const GOOM_SHORTCUT: &str = "goom";

pub const WIDTH_TEXT: &str = "Goom display width";
pub const HEIGHT_TEXT: &str = "Goom display height";
pub const RES_LONGTEXT: &str = "This allows you to set the resolution of the \
Goom display (bigger resolution will be prettier but more CPU intensive).";

pub const SPEED_TEXT: &str = "Goom animation speed";
pub const SPEED_LONGTEXT: &str = "This allows you to set the animation speed \
(between 1 and 10, defaults to 6).";

pub const GOOM_WIDTH_DEFAULT: u32 = 800;
pub const GOOM_HEIGHT_DEFAULT: u32 = 500;
pub const GOOM_SPEED_DEFAULT: i32 = 6;
pub const GOOM_SPEED_MIN: i32 = 1;
pub const MAX_SPEED: i32 = 10;

pub const MAX_BLOCKS: usize = 100;
pub const GOOM_DELAY: VlcTick = vlc_tick_from_ms(400);
pub const GOOM_SAMPLES_PER_FRAME: usize = 512;
pub const GOOM_PICTURE_POOL_SIZE: usize = 3;

pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"XRGB");
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"fl32");

/// Configuration options inherited from VLC module variables (`goom-width`, `goom-height`, `goom-speed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GoomConfig {
    pub width: u32,
    pub height: u32,
    pub speed: i32,
    pub sample_rate: u32,
    pub channels: u32,
}

impl Default for GoomConfig {
    fn default() -> Self {
        Self {
            width: GOOM_WIDTH_DEFAULT,
            height: GOOM_HEIGHT_DEFAULT,
            speed: GOOM_SPEED_DEFAULT,
            sample_rate: 44_100,
            channels: 2,
        }
    }
}

impl GoomConfig {
    /// Computes `i_speed = MAX_SPEED - goom_speed`, clamped to `>= 0`.
    pub const fn speed_skip(&self) -> u32 {
        let diff = MAX_SPEED.saturating_sub(self.speed);
        if diff < 0 { 0 } else { diff as u32 }
    }
}

/// Video output format configured by `Open` (`video_format_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GoomVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub full_color_range: bool,
}

impl GoomVideoFormat {
    /// Builds an XRGB full-range video format with 1:1 SAR.
    pub fn new(width: u32, height: u32) -> VlcResult<Self> {
        if width == 0 || height == 0 {
            return Err(VlcError::InvalidArg(
                "goom video dimensions must be non-zero".to_string(),
            ));
        }
        Ok(Self {
            chroma: VLC_CODEC_XRGB,
            width,
            height,
            visible_width: width,
            visible_height: height,
            sar: VlcRational::new(1, 1),
            full_color_range: true,
        })
    }

    /// Byte pitch per scanline (`width * 4` for XRGB).
    pub const fn pitch_bytes(&self) -> usize {
        (self.width as usize).saturating_mul(4)
    }
}

/// Audio format negotiated on `fmt_in.audio` / `fmt_out.audio`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GoomAudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u32,
}

/// Sub-tick sample-accurate timestamp accumulator mirroring VLC `date_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GoomDate {
    date: VlcTick,
    divider_num: u32,
    divider_den: u32,
    remainder: u32,
}

impl GoomDate {
    /// Mirrors `date_Init(date_t *, uint32_t num, uint32_t den)`.
    pub fn init(divider_num: u32, divider_den: u32) -> VlcResult<Self> {
        if divider_num == 0 || divider_den == 0 {
            return Err(VlcError::InvalidArg(
                "date_Init divider numerator and denominator must be non-zero".to_string(),
            ));
        }
        Ok(Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        })
    }

    /// Mirrors `date_Set(date_t *, vlc_tick_t)`.
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Mirrors `date_Get(const date_t *)`.
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Mirrors `date_Increment(date_t *, uint32_t nb_samples)`.
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        let num = self.divider_num as u128;
        let den = self.divider_den as u128;
        let total = (nb_samples as u128)
            .saturating_mul(CLOCK_FREQ as u128)
            .saturating_mul(den)
            .saturating_add(self.remainder as u128);
        let delta = (total / num) as i64;
        self.remainder = (total % num) as u32;
        self.date = self.date.saturating_add(delta);
        self.date
    }
}

/// Output video picture produced by the Goom visualization filter (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoomPicture {
    pub width: u32,
    pub height: u32,
    pub pitch: usize,
    pub pixels: Vec<u8>,
    pub date: VlcTick,
    pub progressive: bool,
}

/// Converts a normalized `f32` audio sample in `[-1.0, 1.0]` to `i16`.
///
/// Faithfully ports `FloatToInt16` from `modules/visualization/goom.c`.
#[inline]
pub fn float_to_int16(f: f32) -> i16 {
    if f.is_nan() {
        0
    } else if f >= 1.0 {
        i16::MAX
    } else if f < -1.0 {
        i16::MIN
    } else {
        ((f as f64) * 32768.0).clamp(i16::MIN as f64, i16::MAX as f64) as i16
    }
}

#[derive(Debug, Clone)]
struct QueuedAudioBlock {
    data: Vec<u8>,
    offset: usize,
    pts: VlcTick,
}

impl QueuedAudioBlock {
    fn from_frame(frame: &VlcFrame) -> Self {
        Self {
            data: frame.data.clone(),
            offset: 0,
            pts: frame.pts,
        }
    }

    fn remaining_bytes(&self) -> usize {
        self.data.len().saturating_sub(self.offset)
    }

    fn read_f32_at(&self, byte_offset: usize) -> Option<f32> {
        let start = self.offset.checked_add(byte_offset)?;
        let end = start.checked_add(4)?;
        let bytes: [u8; 4] = self.data.get(start..end)?.try_into().ok()?;
        Some(f32::from_ne_bytes(bytes))
    }
}

/// Accumulates 512 stereo `i16` samples across queued `fl32` audio blocks (`FillBuffer`).
#[derive(Debug, Clone)]
pub struct GoomSampleAccumulator {
    pub data: [[i16; GOOM_SAMPLES_PER_FRAME]; 2],
    pub filled: usize,
    pub pts: GoomDate,
}

impl GoomSampleAccumulator {
    pub fn new(sample_rate: u32) -> VlcResult<Self> {
        Ok(Self {
            data: [[0; GOOM_SAMPLES_PER_FRAME]; 2],
            filled: 0,
            pts: GoomDate::init(sample_rate, 1)?,
        })
    }

    /// Ports `FillBuffer` from `modules/visualization/goom.c`.
    ///
    /// Returns `Ok(())` once `GOOM_SAMPLES_PER_FRAME` (512) samples are ready in `self.data`,
    /// or `Err(VlcError::Generic)` when the queue runs dry before reaching 512 samples.
    pub fn fill_buffer(
        &mut self,
        blocks: &mut VecDeque<QueuedAudioBlock>,
        date_end: &mut GoomDate,
        channels: u32,
    ) -> VlcResult<()> {
        if channels == 0 {
            return Err(VlcError::InvalidArg("channels must be non-zero".to_string()));
        }
        let frame_stride = 4usize.saturating_mul(channels as usize);

        while self.filled < GOOM_SAMPLES_PER_FRAME {
            let Some(front) = blocks.front_mut() else {
                return Err(VlcError::Generic("insufficient audio samples".to_string()));
            };

            let avail_samples = front.remaining_bytes() / frame_stride;
            if avail_samples == 0 {
                blocks.pop_front();
                continue;
            }

            let needed = GOOM_SAMPLES_PER_FRAME - self.filled;
            let take_samples = needed.min(avail_samples);

            if front.pts != VLC_TICK_INVALID && front.pts != date_end.get() {
                date_end.set(front.pts);
            }
            front.pts = VLC_TICK_INVALID;

            date_end.increment(take_samples as u32);

            for _ in 0..take_samples {
                let s0 = front.read_f32_at(0).unwrap_or(0.0);
                self.data[0][self.filled] = float_to_int16(s0);
                if channels > 1 {
                    let s1 = front.read_f32_at(4).unwrap_or(0.0);
                    self.data[1][self.filled] = float_to_int16(s1);
                }
                self.filled += 1;
                front.offset = front.offset.saturating_add(frame_stride);
            }

            if front.remaining_bytes() < frame_stride {
                blocks.pop_front();
            }
        }

        self.pts = *date_end;
        self.filled = 0;
        Ok(())
    }
}

/// Pure-Rust Goom frame synthesis engine (ports the `PluginInfo` / `goom_init` /
/// `goom_update` / `goom_close` boundary without external C `libgoom`).
#[derive(Debug, Clone)]
pub struct GoomEngine {
    width: u32,
    height: u32,
    buffer: Vec<u32>,
    scratch: Vec<u32>,
    frame_index: u64,
}

impl GoomEngine {
    /// Ports `goom_init(width, height)`.
    pub fn init(width: u32, height: u32) -> VlcResult<Self> {
        if width == 0 || height == 0 {
            return Err(VlcError::InvalidArg(
                "goom engine dimensions must be non-zero".to_string(),
            ));
        }
        let len = (width as usize)
            .checked_mul(height as usize)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            width,
            height,
            buffer: vec![0; len],
            scratch: vec![0; len],
            frame_index: 0,
        })
    }

    pub const fn width(&self) -> u32 {
        self.width
    }

    pub const fn height(&self) -> u32 {
        self.height
    }

    pub const fn frame_index(&self) -> u64 {
        self.frame_index
    }

    /// Ports `goom_update(p_plugin_info, p_data, force_mode, song_title_fps, NULL, NULL)`.
    pub fn update(
        &mut self,
        data: &[[i16; GOOM_SAMPLES_PER_FRAME]; 2],
        force_mode: i32,
        _song_title_fps: f32,
    ) -> &[u32] {
        let w = self.width as usize;
        let h = self.height as usize;

        // Apply slight radial zoom + persistence decay into scratch, then swap back.
        let cx = (w / 2) as isize;
        let cy = (h / 2) as isize;
        for y in 0..h {
            let sy = cy + (((y as isize - cy) * 61) / 64);
            let sy_clamped = sy.clamp(0, (h as isize) - 1) as usize;
            let dst_row = y * w;
            let src_row = sy_clamped * w;
            for x in 0..w {
                let sx = cx + (((x as isize - cx) * 61) / 64);
                let sx_clamped = sx.clamp(0, (w as isize) - 1) as usize;
                let px = self.buffer[src_row + sx_clamped];
                let r = (((px >> 16) & 0xFF) * 232) >> 8;
                let g = (((px >> 8) & 0xFF) * 232) >> 8;
                let b = ((px & 0xFF) * 236) >> 8;
                self.scratch[dst_row + x] = (r << 16) | (g << 8) | b;
            }
        }
        std::mem::swap(&mut self.buffer, &mut self.scratch);

        // Compute stereo energy for color modulation.
        let mut energy_l: u64 = 0;
        let mut energy_r: u64 = 0;
        for i in 0..GOOM_SAMPLES_PER_FRAME {
            energy_l += (data[0][i] as i32).unsigned_abs() as u64;
            energy_r += (data[1][i] as i32).unsigned_abs() as u64;
        }
        let avg_l = (energy_l / GOOM_SAMPLES_PER_FRAME as u64).min(32767) as u32;
        let avg_r = (energy_r / GOOM_SAMPLES_PER_FRAME as u64).min(32767) as u32;

        let mode_shift = force_mode.unsigned_abs().wrapping_mul(37);
        let phase = ((self.frame_index as u32).wrapping_mul(7)).wrapping_add(mode_shift);
        let color_l = Self::color_from_energy(avg_l, phase);
        let color_r = Self::color_from_energy(avg_r, phase.wrapping_add(96));

        // Draw stereo oscilloscope traces across the frame.
        let mid_l = (h / 3) as isize;
        let mid_r = ((2 * h) / 3) as isize;
        let amp = ((h / 4) as isize).max(1);

        for x in 0..w {
            let sample_idx = (x * GOOM_SAMPLES_PER_FRAME) / w.max(1);
            let s_l = data[0][sample_idx] as isize;
            let s_r = data[1][sample_idx] as isize;

            let y_l = (mid_l - (s_l * amp) / 32768).clamp(0, (h as isize) - 1) as usize;
            let y_r = (mid_r - (s_r * amp) / 32768).clamp(0, (h as isize) - 1) as usize;

            self.buffer[y_l * w + x] = color_l;
            self.buffer[y_r * w + x] = color_r;
        }

        self.frame_index = self.frame_index.wrapping_add(1);
        &self.buffer
    }

    fn color_from_energy(energy: u32, phase: u32) -> u32 {
        let boost = (energy >> 7).min(191);
        let r = ((phase.wrapping_mul(3) + boost) & 0xFF).max(32);
        let g = ((phase.wrapping_mul(5) + boost) & 0xFF).max(48);
        let b = ((255u32.saturating_sub(phase & 0x7F) + (boost >> 1)) & 0xFF).max(64);
        (r << 16) | (g << 8) | b
    }

    /// Copies the internal XRGB pixel buffer into an output byte slice (`plane_CopyPixels`).
    pub fn copy_xrgb_bytes(&self, dst: &mut [u8]) {
        for (px, chunk) in self.buffer.iter().zip(dst.chunks_exact_mut(4)) {
            chunk.copy_from_slice(&px.to_ne_bytes());
        }
    }

    /// Ports `goom_close(p_plugin_info)`.
    pub fn close(mut self) {
        self.buffer.clear();
        self.scratch.clear();
    }
}

/// Deterministic pure-Rust Goom visualization filter (`filter_t` + `goom_thread_t` state).
#[derive(Debug)]
pub struct GoomFilter {
    config: GoomConfig,
    fmt_in: GoomAudioFormat,
    fmt_out: GoomAudioFormat,
    video_fmt: GoomVideoFormat,
    speed_skip: u32,
    blocks: VecDeque<QueuedAudioBlock>,
    date_end: GoomDate,
    accumulator: GoomSampleAccumulator,
    frame_counter: u32,
    engine: GoomEngine,
    flushed_count: u64,
}

impl GoomFilter {
    /// Ports `Open(vlc_object_t *)`.
    pub fn open(config: GoomConfig) -> VlcResult<Self> {
        if config.channels == 0 {
            return Err(VlcError::InvalidArg(
                "audio channel count must be non-zero".to_string(),
            ));
        }
        let video_fmt = GoomVideoFormat::new(config.width, config.height)?;
        let mut date_end = GoomDate::init(config.sample_rate, 1)?;
        date_end.set(VLC_TICK_0);
        let accumulator = GoomSampleAccumulator::new(config.sample_rate)?;
        let engine = GoomEngine::init(config.width, config.height)?;

        let audio_fmt = GoomAudioFormat {
            format: VLC_CODEC_FL32,
            rate: config.sample_rate,
            channels: config.channels,
        };

        Ok(Self {
            config,
            fmt_in: audio_fmt,
            fmt_out: audio_fmt,
            video_fmt,
            speed_skip: config.speed_skip(),
            blocks: VecDeque::with_capacity(MAX_BLOCKS),
            date_end,
            accumulator,
            frame_counter: 0,
            engine,
            flushed_count: 0,
        })
    }

    pub const fn fmt_in(&self) -> &GoomAudioFormat {
        &self.fmt_in
    }

    pub const fn fmt_out(&self) -> &GoomAudioFormat {
        &self.fmt_out
    }

    pub const fn video_fmt(&self) -> &GoomVideoFormat {
        &self.video_fmt
    }

    pub const fn speed_skip(&self) -> u32 {
        self.speed_skip
    }

    pub fn queued_blocks(&self) -> usize {
        self.blocks.len()
    }

    pub const fn flushed_count(&self) -> u64 {
        self.flushed_count
    }

    /// Ports `DoWork(filter_t *, block_t *)`: queues a copy of `in_buf` if queue < `MAX_BLOCKS`.
    pub fn do_work(&mut self, in_buf: &VlcFrame) -> bool {
        if self.blocks.len() >= MAX_BLOCKS {
            return false;
        }
        self.blocks.push_back(QueuedAudioBlock::from_frame(in_buf));
        true
    }

    /// Ports `Flush(filter_t *)` (`vout_FlushAll`).
    pub fn flush(&mut self) {
        self.flushed_count = self.flushed_count.saturating_add(1);
    }

    /// Runs one iteration of the Goom worker loop against the given monotonic `now` tick.
    ///
    /// Returns `Ok(Some(picture))` when a frame is rendered, `Ok(None)` when the frame was
    /// skipped due to speed throttling or late-frame dropping, or `Err` when fewer than
    /// 512 samples are queued.
    pub fn poll_picture(&mut self, now: VlcTick) -> VlcResult<Option<GoomPicture>> {
        self.accumulator
            .fill_buffer(&mut self.blocks, &mut self.date_end, self.config.channels)?;

        if self.speed_skip != 0 {
            self.frame_counter = self.frame_counter.wrapping_add(1);
            if self.frame_counter % (self.speed_skip + 1) != 0 {
                return Ok(None);
            }
        }

        let target_date = self.accumulator.pts.get().saturating_add(GOOM_DELAY);
        if target_date <= now {
            return Ok(None);
        }

        self.engine.update(&self.accumulator.data, 0, 0.0);

        let pitch = self.video_fmt.pitch_bytes();
        let mut pixels = vec![0u8; pitch.saturating_mul(self.video_fmt.height as usize)];
        self.engine.copy_xrgb_bytes(&mut pixels);

        Ok(Some(GoomPicture {
            width: self.video_fmt.width,
            height: self.video_fmt.height,
            pitch,
            pixels,
            date: target_date,
            progressive: true,
        }))
    }

    /// Drains all currently queued 512-sample windows into rendered pictures.
    pub fn drain_pictures(&mut self, now: VlcTick) -> Vec<GoomPicture> {
        let mut out = Vec::new();
        while let Ok(maybe_pic) = self.poll_picture(now) {
            if let Some(pic) = maybe_pic {
                out.push(pic);
            }
        }
        out
    }

    /// Ports `Close(filter_t *)`.
    pub fn close(mut self) {
        self.blocks.clear();
        self.engine.close();
    }
}

#[derive(Debug)]
struct SharedThreadState {
    config: GoomConfig,
    speed_skip: u32,
    blocks: VecDeque<QueuedAudioBlock>,
    date_end: GoomDate,
    exit: bool,
    pictures: VecDeque<GoomPicture>,
}

/// Threaded Goom session mirroring `goom_thread_t` (`vlc_clone` / `Thread` / `Close`).
#[derive(Debug)]
pub struct GoomThread {
    shared: Arc<(Mutex<SharedThreadState>, Condvar)>,
    fmt_in: GoomAudioFormat,
    fmt_out: GoomAudioFormat,
    video_fmt: GoomVideoFormat,
    handle: Option<JoinHandle<()>>,
}

impl GoomThread {
    /// Opens a background Goom worker thread mirroring `Open` + `vlc_clone`.
    pub fn open(config: GoomConfig) -> VlcResult<Self> {
        if config.channels == 0 {
            return Err(VlcError::InvalidArg(
                "audio channel count must be non-zero".to_string(),
            ));
        }
        let video_fmt = GoomVideoFormat::new(config.width, config.height)?;
        let mut date_end = GoomDate::init(config.sample_rate, 1)?;
        date_end.set(VLC_TICK_0);
        let mut accumulator = GoomSampleAccumulator::new(config.sample_rate)?;
        let mut engine = GoomEngine::init(config.width, config.height)?;

        let speed_skip = config.speed_skip();
        let audio_fmt = GoomAudioFormat {
            format: VLC_CODEC_FL32,
            rate: config.sample_rate,
            channels: config.channels,
        };

        let shared = Arc::new((
            Mutex::new(SharedThreadState {
                config,
                speed_skip,
                blocks: VecDeque::with_capacity(MAX_BLOCKS),
                date_end,
                exit: false,
                pictures: VecDeque::with_capacity(GOOM_PICTURE_POOL_SIZE),
            }),
            Condvar::new(),
        ));

        let thread_shared = Arc::clone(&shared);
        let start = Instant::now();
        let handle = thread::Builder::new()
            .name("vlc-goom".to_string())
            .spawn(move || {
                let mut i_count: u32 = 0;
                let (lock, cvar) = &*thread_shared;

                loop {
                    let filled_ok = {
                        let mut guard = match lock.lock() {
                            Ok(g) => g,
                            Err(_) => break,
                        };
                        while !guard.exit {
                            let channels = guard.config.channels;
                            let mut date_end_copy = guard.date_end;
                            let res = accumulator.fill_buffer(
                                &mut guard.blocks,
                                &mut date_end_copy,
                                channels,
                            );
                            guard.date_end = date_end_copy;
                            if res.is_ok() {
                                break;
                            }
                            guard = match cvar.wait(guard) {
                                Ok(g) => g,
                                Err(_) => return,
                            };
                        }
                        !guard.exit
                    };

                    if !filled_ok {
                        break;
                    }

                    if speed_skip != 0 {
                        i_count = i_count.wrapping_add(1);
                        if i_count % (speed_skip + 1) != 0 {
                            continue;
                        }
                    }

                    let elapsed_us = start.elapsed().as_micros().min(i64::MAX as u128) as i64;
                    let now = VLC_TICK_0.saturating_add(elapsed_us);
                    let target_date = accumulator.pts.get().saturating_add(GOOM_DELAY);
                    if target_date <= now {
                        continue;
                    }

                    engine.update(&accumulator.data, 0, 0.0);
                    let pitch = (engine.width() as usize).saturating_mul(4);
                    let mut pixels = vec![0u8; pitch.saturating_mul(engine.height() as usize)];
                    engine.copy_xrgb_bytes(&mut pixels);

                    let pic = GoomPicture {
                        width: engine.width(),
                        height: engine.height(),
                        pitch,
                        pixels,
                        date: target_date,
                        progressive: true,
                    };

                    if let Ok(mut guard) = lock.lock() {
                        if guard.pictures.len() >= GOOM_PICTURE_POOL_SIZE {
                            guard.pictures.pop_front();
                        }
                        guard.pictures.push_back(pic);
                    }
                }

                engine.close();
            })
            .map_err(|e| VlcError::Generic(format!("cannot launch goom thread: {e}")))?;

        Ok(Self {
            shared,
            fmt_in: audio_fmt,
            fmt_out: audio_fmt,
            video_fmt,
            handle: Some(handle),
        })
    }

    pub const fn fmt_in(&self) -> &GoomAudioFormat {
        &self.fmt_in
    }

    pub const fn fmt_out(&self) -> &GoomAudioFormat {
        &self.fmt_out
    }

    pub const fn video_fmt(&self) -> &GoomVideoFormat {
        &self.video_fmt
    }

    /// Queues an audio frame into the Goom worker thread (`DoWork`).
    pub fn do_work(&self, in_buf: &VlcFrame) -> bool {
        let (lock, cvar) = &*self.shared;
        let Ok(mut guard) = lock.lock() else {
            return false;
        };
        if guard.blocks.len() >= MAX_BLOCKS {
            return false;
        }
        guard.blocks.push_back(QueuedAudioBlock::from_frame(in_buf));
        cvar.notify_one();
        true
    }

    /// Flushes queued output pictures (`Flush` -> `vout_FlushAll`).
    pub fn flush(&self) {
        let (lock, _) = &*self.shared;
        if let Ok(mut guard) = lock.lock() {
            guard.pictures.clear();
        }
    }

    /// Drains any produced output pictures.
    pub fn take_pictures(&self) -> Vec<GoomPicture> {
        let (lock, _) = &*self.shared;
        let Ok(mut guard) = lock.lock() else {
            return Vec::new();
        };
        guard.pictures.drain(..).collect()
    }

    /// Signals exit, joins the worker thread, and releases remaining queued blocks (`Close`).
    pub fn close(mut self) {
        self.shutdown_inner();
    }

    fn shutdown_inner(&mut self) {
        let (lock, cvar) = &*self.shared;
        if let Ok(mut guard) = lock.lock() {
            guard.exit = true;
            cvar.notify_all();
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
        if let Ok(mut guard) = lock.lock() {
            guard.blocks.clear();
            guard.pictures.clear();
        }
    }
}

impl Drop for GoomThread {
    fn drop(&mut self) {
        self.shutdown_inner();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_stereo_fl32_frame(samples_per_channel: usize, val_l: f32, val_r: f32, pts: VlcTick) -> VlcFrame {
        let mut data = Vec::with_capacity(samples_per_channel * 8);
        for _ in 0..samples_per_channel {
            data.extend_from_slice(&val_l.to_ne_bytes());
            data.extend_from_slice(&val_r.to_ne_bytes());
        }
        let mut frame = VlcFrame::new(data);
        frame.pts = pts;
        frame.nb_samples = samples_per_channel as u32;
        frame
    }

    #[test]
    fn float_to_int16_matches_vlc_clamping() {
        assert_eq!(float_to_int16(1.5), i16::MAX);
        assert_eq!(float_to_int16(1.0), i16::MAX);
        assert_eq!(float_to_int16(-1.0), i16::MIN);
        assert_eq!(float_to_int16(-1.5), i16::MIN);
        assert_eq!(float_to_int16(0.0), 0);
        assert_eq!(float_to_int16(0.5), 16384);
        assert_eq!(float_to_int16(-0.5), -16384);
        assert_eq!(float_to_int16(f32::NAN), 0);
    }

    #[test]
    fn goom_date_increments_with_sample_remainder() {
        let mut d = GoomDate::init(48_000, 1).unwrap();
        d.set(VLC_TICK_0);
        assert_eq!(d.get(), VLC_TICK_0);

        let t1 = d.increment(48_000);
        assert_eq!(t1, VLC_TICK_0 + CLOCK_FREQ);

        let mut d44 = GoomDate::init(44_100, 1).unwrap();
        d44.set(VLC_TICK_0);
        let t2 = d44.increment(44_100);
        assert_eq!(t2, VLC_TICK_0 + CLOCK_FREQ);
    }

    #[test]
    fn goom_filter_accumulates_blocks_and_renders_picture() {
        let cfg = GoomConfig {
            width: 64,
            height: 48,
            speed: MAX_SPEED, // speed_skip == 0 (no skipped frames)
            sample_rate: 48_000,
            channels: 2,
        };
        let mut filter = GoomFilter::open(cfg).unwrap();
        assert_eq!(filter.speed_skip(), 0);
        assert_eq!(filter.fmt_in().format, VLC_CODEC_FL32);
        assert_eq!(filter.video_fmt().chroma, VLC_CODEC_XRGB);

        // Two 256-sample blocks make one 512-sample Goom frame.
        let pts = vlc_tick_from_sec(1);
        assert!(filter.do_work(&make_stereo_fl32_frame(256, 0.5, -0.5, pts)));
        assert_eq!(filter.queued_blocks(), 1);
        assert!(matches!(filter.poll_picture(pts), Err(VlcError::Generic(_))));
        assert_eq!(filter.queued_blocks(), 0);
        assert_eq!(filter.accumulator.filled, 256);

        assert!(filter.do_work(&make_stereo_fl32_frame(256, 0.25, -0.25, VLC_TICK_INVALID)));
        let pic = filter
            .poll_picture(pts)
            .expect("512 samples should succeed")
            .expect("frame should not be skipped or dropped");

        assert_eq!(pic.width, 64);
        assert_eq!(pic.height, 48);
        assert_eq!(pic.pitch, 64 * 4);
        assert_eq!(pic.pixels.len(), 64 * 48 * 4);
        assert!(pic.progressive);
        // 512 samples at 48 kHz = 10_666 us (remainder 32_000 / 48_000).
        assert_eq!(pic.date, pts + GOOM_DELAY + 10_666);
        assert_eq!(filter.queued_blocks(), 0);

        filter.close();
    }

    #[test]
    fn goom_thread_lifecycle_opens_flushes_and_closes_cleanly() {
        let cfg = GoomConfig {
            width: 32,
            height: 24,
            speed: MAX_SPEED,
            sample_rate: 48_000,
            channels: 2,
        };
        let worker = GoomThread::open(cfg).unwrap();
        assert_eq!(worker.fmt_in().format, VLC_CODEC_FL32);
        assert_eq!(worker.fmt_out().channels, 2);
        assert_eq!(worker.video_fmt().chroma, VLC_CODEC_XRGB);
        assert!(worker.do_work(&make_stereo_fl32_frame(64, 0.1, -0.1, VLC_TICK_0)));
        worker.flush();
        assert!(worker.take_pictures().is_empty());
        worker.close();
    }

    #[test]
    fn goom_filter_speed_skip_and_late_drop_and_queue_cap() {
        // Default speed (6) yields speed_skip = 4: renders only every 5th 512-sample frame.
        let cfg = GoomConfig {
            width: 32,
            height: 24,
            speed: GOOM_SPEED_DEFAULT,
            sample_rate: 48_000,
            channels: 2,
        };
        assert_eq!(cfg.speed_skip(), 4);
        let mut filter = GoomFilter::open(cfg).unwrap();

        let base_pts = vlc_tick_from_sec(10);
        for i in 0..5 {
            let f = make_stereo_fl32_frame(512, 0.4, 0.4, base_pts + vlc_tick_from_ms(i * 20));
            assert!(filter.do_work(&f));
        }

        let pics = filter.drain_pictures(base_pts);
        assert_eq!(pics.len(), 1);

        // Late frame (target_date <= now) must be dropped.
        let late_pts = vlc_tick_from_sec(1);
        filter.do_work(&make_stereo_fl32_frame(512, 0.2, 0.2, late_pts));
        // Advance counter to a non-skipped slot (i_count % 5 == 0 -> next 4 skipped, 5th hits drop check).
        for _ in 0..4 {
            assert!(filter.do_work(&make_stereo_fl32_frame(512, 0.2, 0.2, late_pts)));
        }
        let late_pics = filter.drain_pictures(vlc_tick_from_sec(20));
        assert!(late_pics.is_empty());

        // Queue capacity stops accepting after MAX_BLOCKS (100).
        for _ in 0..MAX_BLOCKS {
            assert!(filter.do_work(&make_stereo_fl32_frame(16, 0.0, 0.0, VLC_TICK_INVALID)));
        }
        assert!(!filter.do_work(&make_stereo_fl32_frame(16, 0.0, 0.0, VLC_TICK_INVALID)));
        assert_eq!(filter.queued_blocks(), MAX_BLOCKS);
    }
}
