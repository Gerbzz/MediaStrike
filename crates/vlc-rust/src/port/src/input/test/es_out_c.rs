//! Pure-Rust port of `videolan/vlc` `src/input/test/es_out.c`.
//!
//! Test harness and state-machine verification for the elementary-stream output
//! (`es_out`) buffering, multi-program PCR, preroll rate, and pause/discontinuity
//! clock behavior.
//!
//! Upstream provenance:
//! - File: `src/input/test/es_out.c`
//! - Copyright (C) 2024 VideoLabs (Alexandre Janniaux <ajanni@videolabs.io>)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use crate::prelude::*;

pub const VLC_MODULE_NAME: &str = "test_es_out_mock";
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);
pub const INPUT_PTS_DELAY_MAX: VlcTick = vlc_tick_from_sec(60);
pub const CR_MAX_GAP: VlcTick = vlc_tick_from_sec(60);
pub const CR_BUFFERING_RATE: i64 = 48;
pub const CR_BUFFERING_TARGET: VlcTick = vlc_tick_from_ms(100);
pub const MAX_PCR_DELAY: VlcTick = vlc_tick_from_sec(10);
pub const INPUT_CLOCK_LATE_COUNT: usize = 3;

pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");

pub const AOUT_CHAN_LEFT: u32 = 0x1;
pub const AOUT_CHAN_RIGHT: u32 = 0x2;
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;

static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();

fn monotonic_tick_now() -> VlcTick {
    let base = MONOTONIC_EPOCH.get_or_init(Instant::now);
    let elapsed_us = base.elapsed().as_micros();
    let clamped = i64::try_from(elapsed_us).unwrap_or(i64::MAX / 2);
    VLC_TICK_0.saturating_add(vlc_tick_from_sec(10)).saturating_add(clamped)
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum InputType {
    #[default]
    Playback,
    Preparation,
    Thumbnailing,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum EsOutMode {
    #[default]
    None,
    All,
    Auto,
    Partial,
    End,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Info = 0,
    Error = 1,
    Warning = 2,
    Debug = 3,
}

impl LogLevel {
    pub const fn as_suffix(self) -> &'static str {
        match self {
            Self::Info => "",
            Self::Error => " error",
            Self::Warning => " warning",
            Self::Debug => " debug",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLogMeta {
    pub module: String,
}

#[derive(Debug, Clone, Default)]
pub struct TestLogger {
    pub entries: Vec<String>,
}

impl TestLogger {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `LogText` in `src/input/test/es_out.c`.
    pub fn log_text(&mut self, level: LogLevel, meta: &VlcLogMeta, message: &str) {
        let formatted = format!("{}{}: {}", meta.module, level.as_suffix(), message);
        self.entries.push(formatted);
    }

    pub fn msg_dbg(&mut self, module: &str, message: &str) {
        let meta = VlcLogMeta {
            module: module.to_string(),
        };
        self.log_text(LogLevel::Debug, &meta, message);
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ClockPoint {
    pub system: VlcTick,
    pub stream: VlcTick,
}

impl ClockPoint {
    pub const fn invalid() -> Self {
        Self {
            system: VLC_TICK_INVALID,
            stream: VLC_TICK_INVALID,
        }
    }

    pub const fn create(system: VlcTick, stream: VlcTick) -> Self {
        Self { system, stream }
    }
}

/// Output clock model mirroring `vlc_clock_main_t` and `vlc_clock_t` interactions
/// exercised by `es_out.c` and `test/es_out.c`.
#[derive(Debug, Clone)]
pub struct VlcClockMain {
    pub first_pcr: ClockPoint,
    pub wait_sync_ref: ClockPoint,
    pub wait_sync_ref_priority: u32,
    pub last: ClockPoint,
    pub rate: f64,
    pub input_dejitter: VlcTick,
    pub output_dejitter: VlcTick,
    pub delay: VlcTick,
    pub paused: bool,
    pub pause_date: VlcTick,
}

impl Default for VlcClockMain {
    fn default() -> Self {
        Self {
            first_pcr: ClockPoint::invalid(),
            wait_sync_ref: ClockPoint::invalid(),
            wait_sync_ref_priority: u32::MAX,
            last: ClockPoint::invalid(),
            rate: 1.0,
            input_dejitter: DEFAULT_PTS_DELAY,
            output_dejitter: DEFAULT_PTS_DELAY,
            delay: 0,
            paused: false,
            pause_date: VLC_TICK_INVALID,
        }
    }
}

impl VlcClockMain {
    pub fn reset(&mut self) {
        self.wait_sync_ref = ClockPoint::invalid();
        self.wait_sync_ref_priority = u32::MAX;
        self.last = ClockPoint::invalid();
    }

    pub fn set_first_pcr(&mut self, system_now: VlcTick, ts: VlcTick) {
        self.reset();
        self.first_pcr = ClockPoint::create(system_now, ts);
    }

    pub fn set_input_dejitter(&mut self, delay: VlcTick) {
        self.input_dejitter = delay;
    }

    pub fn set_dejitter(&mut self, dejitter: VlcTick) {
        self.output_dejitter = dejitter;
    }

    pub fn change_pause(&mut self, now: VlcTick, paused: bool) {
        debug_assert_ne!(paused, self.paused);
        self.paused = paused;
        if paused {
            self.pause_date = now;
            return;
        }
        debug_assert_ne!(self.pause_date, VLC_TICK_INVALID);
        let delay = now - self.pause_date;
        if self.wait_sync_ref.system != VLC_TICK_INVALID {
            self.wait_sync_ref.system += delay;
        }
        if self.last.system != VLC_TICK_INVALID {
            self.last.system += delay;
        }
        if self.first_pcr.system != VLC_TICK_INVALID {
            self.first_pcr.system += delay;
        }
        self.pause_date = VLC_TICK_INVALID;
    }
}

#[derive(Debug, Clone)]
pub struct VlcClock {
    pub main: Arc<Mutex<VlcClockMain>>,
    pub priority: u32,
    pub delay: VlcTick,
    pub last_conversion: VlcTick,
    pub is_input: bool,
}

impl VlcClock {
    pub fn new(main: Arc<Mutex<VlcClockMain>>, priority: u32, is_input: bool) -> Self {
        Self {
            main,
            priority,
            delay: 0,
            last_conversion: VLC_TICK_INVALID,
            is_input,
        }
    }

    pub fn update(&mut self, system_now: VlcTick, ts: VlcTick, rate: f64) {
        if let Ok(mut main) = self.main.lock() {
            main.last = ClockPoint::create(system_now, ts);
            main.rate = if rate > 0.0 { rate } else { 1.0 };
        }
    }

    pub fn reset(&mut self) {
        if let Ok(mut main) = self.main.lock() {
            main.last = ClockPoint::invalid();
        }
    }

    pub fn convert_to_system(
        &mut self,
        system_now: VlcTick,
        ts: VlcTick,
        rate: f64,
        clock_id: Option<&mut u32>,
    ) -> VlcTick {
        let mut main = self.main.lock().expect("clock mutex poisoned");
        if let Some(id) = clock_id {
            *id = 0;
        }

        let eff_rate = if rate > 0.0 { rate } else { 1.0 };

        let sys = if main.last.system != VLC_TICK_INVALID && main.last.stream != VLC_TICK_INVALID {
            let main_rate = if main.rate > 0.0 { main.rate } else { eff_rate };
            (((ts - main.last.stream) as f64) / main_rate) as VlcTick + main.last.system
        } else {
            // Fallback to monotonic ref using `first_pcr` as in `vlc_clock_monotonic_to_system`.
            if self.priority < main.wait_sync_ref_priority
                && main.first_pcr.system != VLC_TICK_INVALID
            {
                let mut now = system_now;
                if main.paused && main.pause_date != VLC_TICK_INVALID {
                    now = main.pause_date;
                }

                let mut pcr_delay = (((ts - main.first_pcr.stream) as f64) / eff_rate) as VlcTick
                    + main.first_pcr.system
                    - now;
                if pcr_delay > MAX_PCR_DELAY {
                    pcr_delay = 0;
                }

                let input_delay = main.input_dejitter + pcr_delay;
                let delay = input_delay.max(main.output_dejitter);

                main.wait_sync_ref_priority = self.priority;
                main.wait_sync_ref = ClockPoint::create(now + delay, ts);
            }

            if main.wait_sync_ref.system != VLC_TICK_INVALID {
                (((ts - main.wait_sync_ref.stream) as f64) / eff_rate) as VlcTick
                    + main.wait_sync_ref.system
            } else {
                system_now
            }
        };

        let converted = sys + (((self.delay - main.delay) as f64) * eff_rate) as VlcTick;
        self.last_conversion = converted;
        converted
    }
}

/// Input clock mirroring `src/clock/input_clock.c`.
#[derive(Debug, Clone)]
pub struct InputClock {
    pub has_reference: bool,
    pub origin_changed: bool,
    pub ref_pt: ClockPoint,
    pub last: ClockPoint,
    pub buffering_duration: VlcTick,
    pub drift: i64,
    pub late_values: [VlcTick; INPUT_CLOCK_LATE_COUNT],
    pub late_index: usize,
    pub rate: f32,
    pub pts_delay: VlcTick,
    pub paused: bool,
    pub pause_date: VlcTick,
    pub listener_clock: Option<Arc<Mutex<VlcClock>>>,
}

impl InputClock {
    pub fn new(rate: f32) -> Self {
        Self {
            has_reference: false,
            origin_changed: false,
            ref_pt: ClockPoint::invalid(),
            last: ClockPoint::invalid(),
            buffering_duration: 0,
            drift: 0,
            late_values: [0; INPUT_CLOCK_LATE_COUNT],
            late_index: 0,
            rate: if rate > 0.0 { rate } else { 1.0 },
            pts_delay: 0,
            paused: false,
            pause_date: VLC_TICK_INVALID,
            listener_clock: None,
        }
    }

    pub fn attach_listener(&mut self, clock: Arc<Mutex<VlcClock>>) {
        self.listener_clock = Some(clock);
    }

    fn clock_stream_to_system(&self, stream: VlcTick) -> VlcTick {
        if !self.has_reference {
            return VLC_TICK_INVALID;
        }
        (((stream - self.ref_pt.stream) as f64) / (self.rate as f64)) as VlcTick
            + self.ref_pt.system
    }

    fn clock_get_ts_offset(&self) -> VlcTick {
        ((self.pts_delay as f64) * (1.0_f64 / (self.rate as f64) - 1.0_f64)) as VlcTick
    }

    fn update_listener(&self, discontinuity: bool) {
        let Some(ref clk) = self.listener_clock else {
            return;
        };
        if !discontinuity {
            return;
        }
        let system_expected = self.clock_stream_to_system(self.last.stream + self.drift)
            + self.pts_delay
            + self.clock_get_ts_offset();
        if let Ok(mut guard) = clk.lock() {
            guard.update(system_expected, self.last.stream, self.rate as f64);
        }
    }

    pub fn update(
        &mut self,
        mut can_pace_control: bool,
        buffering: bool,
        extra_buffering_allowed: bool,
        ck_stream: VlcTick,
        ck_system: VlcTick,
    ) -> VlcTick {
        let mut reset_reference = false;
        let mut discontinuity = false;

        can_pace_control |= buffering;

        debug_assert_ne!(ck_stream, VLC_TICK_INVALID);
        debug_assert_ne!(ck_system, VLC_TICK_INVALID);

        if !self.has_reference {
            reset_reference = true;
        } else if !buffering && self.last.stream != VLC_TICK_INVALID {
            debug_assert_ne!(self.last.system, VLC_TICK_INVALID);
            let stream_diff = ck_stream - self.last.stream;
            let system_diff = (((ck_system - self.last.system) as f64) * (self.rate as f64)) as VlcTick;
            let diff = stream_diff - system_diff;

            if (!self.origin_changed && diff > CR_MAX_GAP) || stream_diff < 0 {
                reset_reference = true;
                discontinuity = true;
            }
        }
        self.origin_changed = false;

        if reset_reference {
            self.drift = 0;
            self.has_reference = true;
            self.ref_pt = ClockPoint::create(ck_system, ck_stream);
        }

        if !can_pace_control || reset_reference {
            self.buffering_duration = 0;
        } else if extra_buffering_allowed {
            let duration = (ck_stream - self.last.stream).max(0);
            self.buffering_duration += (duration * CR_BUFFERING_RATE + 255) / 256;
            if self.buffering_duration > CR_BUFFERING_TARGET {
                self.buffering_duration = CR_BUFFERING_TARGET;
            }
        }

        self.last = ClockPoint::create(ck_system, ck_stream);

        let system_expected = self.clock_stream_to_system(ck_stream + self.drift);
        let late = (ck_system - self.pts_delay) - system_expected;
        if late > 0 {
            self.late_values[self.late_index] = late;
            self.late_index = (self.late_index + 1) % INPUT_CLOCK_LATE_COUNT;
        }

        self.update_listener(discontinuity);
        late
    }

    pub fn reset(&mut self) {
        self.has_reference = false;
        self.origin_changed = false;
        self.ref_pt = ClockPoint::invalid();
        self.last = ClockPoint::invalid();
        if let Some(ref clk) = self.listener_clock {
            if let Ok(mut guard) = clk.lock() {
                guard.reset();
            }
        }
    }

    pub fn change_rate(&mut self, rate: f32) {
        let old_rate = self.rate;
        self.rate = if rate > 0.0 { rate } else { 1.0 };
        if self.has_reference {
            let span = (self.last.system - self.ref_pt.system) as f64;
            self.ref_pt.system =
                self.last.system - ((span / (self.rate as f64)) * (old_rate as f64)) as VlcTick;
            self.update_listener(false);
        }
    }

    pub fn change_pause(&mut self, paused: bool, date: VlcTick) {
        debug_assert_ne!(self.paused, paused);
        if self.paused {
            let duration = date - self.pause_date;
            if self.has_reference && duration > 0 {
                self.ref_pt.system += duration;
                self.last.system += duration;
                self.update_listener(false);
            }
        }
        self.pause_date = date;
        self.paused = paused;
    }

    pub fn get_wakeup(&self) -> VlcTick {
        if self.has_reference {
            self.clock_stream_to_system(self.last.stream + self.drift - self.buffering_duration)
        } else {
            0
        }
    }

    pub fn get_state(&self) -> Option<(VlcTick, VlcTick, VlcTick, VlcTick)> {
        if !self.has_reference {
            return None;
        }
        Some((
            self.ref_pt.stream,
            self.ref_pt.system,
            self.last.stream - self.ref_pt.stream,
            self.last.system - self.ref_pt.system,
        ))
    }

    pub fn get_buffering_duration(&self) -> Option<(VlcTick, VlcTick)> {
        if !self.has_reference {
            return None;
        }
        Some((
            self.last.stream - self.ref_pt.stream,
            self.last.system - self.ref_pt.system,
        ))
    }

    pub fn change_system_origin(&mut self, system: VlcTick) {
        debug_assert!(self.has_reference);
        self.origin_changed = true;
        let offset = system - self.ref_pt.system - self.clock_get_ts_offset();
        self.ref_pt.system += offset;
        self.last.system += offset;
        self.update_listener(false);
    }

    pub fn set_jitter(&mut self, pts_delay: VlcTick, _cr_average: i32) {
        let delay_delta = pts_delay - self.pts_delay;
        let mut pi_late = [0 as VlcTick; INPUT_CLOCK_LATE_COUNT];
        for (i, slot) in pi_late.iter_mut().enumerate() {
            let idx = (self.late_index + 1 + i) % INPUT_CLOCK_LATE_COUNT;
            *slot = (self.late_values[idx] - delay_delta).max(0);
        }
        self.late_values = [0; INPUT_CLOCK_LATE_COUNT];
        self.late_index = 0;
        for val in pi_late {
            if val > 0 {
                self.late_values[self.late_index] = val;
                self.late_index = (self.late_index + 1) % INPUT_CLOCK_LATE_COUNT;
            }
        }
        if self.pts_delay < pts_delay {
            self.pts_delay = pts_delay;
        }
    }

    pub fn get_jitter(&self) -> VlcTick {
        let p = self.late_values;
        let min_v = p[0].min(p[1]).min(p[2]);
        let max_v = p[0].max(p[1]).max(p[2]);
        let late_median = p[0] + p[1] + p[2] - min_v - max_v;
        self.pts_delay + late_median
    }
}

/// Format types mirroring `video_format_t`, `audio_format_t`, `es_format_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: VlcRational,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            frame_rate: VlcRational::default(),
        }
    }
}

impl VideoFormat {
    pub fn init(&mut self, chroma: VlcFourcc) {
        *self = Self {
            chroma,
            ..Self::default()
        };
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub channels: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub video: VideoFormat,
    pub audio: AudioFormat,
}

impl EsFormat {
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            ..Self::default()
        }
    }
}

/// Mock decoder configuration (`struct vlc_input_decoder_cfg`).
#[derive(Debug, Clone)]
pub struct VlcInputDecoderCfg {
    pub fmt: EsFormat,
    pub str_id: Option<String>,
    pub clock: Option<Arc<Mutex<VlcClock>>>,
    pub input_type: InputType,
}

/// Mock decoder decode status (`struct vlc_input_decoder_status`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcInputDecoderStatus {
    pub format_changed: bool,
}

/// Sub-decoder descriptor (`struct vlc_subdec_desc`).
#[derive(Debug, Clone, Default)]
pub struct VlcSubdecDesc {
    pub name: Option<String>,
}

/// Mock `vlc_input_decoder_t` from `src/input/test/es_out.c`.
#[derive(Debug)]
pub struct VlcInputDecoder {
    pub id: usize,
    pub clock: Option<Arc<Mutex<VlcClock>>>,
    pub drained: bool,
    pub started: bool,
    pub flush_count: u32,
    pub vbi_page: u32,
    pub vbi_opaque: bool,
    pub overlay_count: usize,
}

impl VlcInputDecoder {
    pub fn new(id: usize, cfg: &VlcInputDecoderCfg) -> Self {
        Self {
            id,
            clock: cfg.clock.clone(),
            drained: false,
            started: false,
            flush_count: 0,
            vbi_page: 0,
            vbi_opaque: false,
            overlay_count: 0,
        }
    }

    pub fn change_delay(&mut self, _delay: VlcTick) {}

    pub fn change_pause(&mut self, _paused: bool, _date: VlcTick) {}

    pub fn change_rate(&mut self, _rate: f32) {}

    pub fn start_wait(&mut self) {}

    pub fn wait(&mut self) {}

    pub fn stop_wait(&mut self) {
        self.started = true;
    }

    pub fn is_drained(&self) -> bool {
        self.drained
    }

    pub fn is_empty(&self) -> bool {
        self.is_drained()
    }

    pub fn decode_with_status(
        &mut self,
        _frame: VlcFrame,
        _do_pace: bool,
        status: Option<&mut VlcInputDecoderStatus>,
    ) {
        if let Some(st) = status {
            st.format_changed = false;
        }
    }

    pub fn drain(&mut self) {
        self.drained = true;
    }

    pub fn fade_out(&mut self, _duration: VlcTick) {}

    pub fn flush(&mut self) {
        self.flush_count += 1;
    }

    pub fn get_fifo_size(&self) -> usize {
        0
    }

    pub fn get_vbi_page(&self, _opaque: Option<&mut bool>) -> i32 {
        0
    }

    pub fn set_vbi_page(&mut self, _page: u32) -> i32 {
        0
    }

    pub fn set_vbi_opaque(&mut self, _opaque: bool) -> i32 {
        0
    }

    pub fn add_vout_overlay(&mut self) -> i32 {
        0
    }

    pub fn del_vout_overlay(&mut self, _id: usize) -> i32 {
        0
    }

    pub fn frame_next(&mut self) {}

    pub fn frame_previous(&mut self) {}

    pub fn stop_frame_next(&mut self) {}

    pub fn create_sub_dec(&mut self, _cfg: &VlcInputDecoderCfg) -> Option<VlcInputDecoder> {
        None
    }
}

/// Shared mock runtime holding `opened_decoders`, `mock_now`, `can_pace_control`, and logs.
#[derive(Debug, Default)]
pub struct MockRuntime {
    pub mock_now: VlcTick,
    pub can_pace_control: bool,
    pub opened_decoders: Vec<Arc<Mutex<VlcInputDecoder>>>,
    pub next_decoder_id: usize,
    pub logger: TestLogger,
}

impl MockRuntime {
    pub fn new() -> Self {
        Self {
            mock_now: VLC_TICK_INVALID,
            can_pace_control: false,
            opened_decoders: Vec::new(),
            next_decoder_id: 1,
            logger: TestLogger::new(),
        }
    }

    /// Mirrors `vlc_tick_now(void)` in `src/input/test/es_out.c`.
    pub fn vlc_tick_now(&self) -> VlcTick {
        if self.mock_now != VLC_TICK_INVALID {
            return self.mock_now;
        }
        monotonic_tick_now()
    }

    /// Mirrors `vlc_input_decoder_New` in `src/input/test/es_out.c`.
    pub fn decoder_new(&mut self, cfg: &VlcInputDecoderCfg) -> Arc<Mutex<VlcInputDecoder>> {
        self.logger
            .msg_dbg(VLC_MODULE_NAME, "Creating input decoder from test");
        let id = self.next_decoder_id;
        self.next_decoder_id += 1;
        let dec = Arc::new(Mutex::new(VlcInputDecoder::new(id, cfg)));
        self.opened_decoders.push(Arc::clone(&dec));
        dec
    }

    /// Mirrors `vlc_input_decoder_Create` in `src/input/test/es_out.c`.
    pub fn decoder_create(
        &mut self,
        fmt: &EsFormat,
        es_id: Option<&str>,
        clock: Option<Arc<Mutex<VlcClock>>>,
    ) -> Arc<Mutex<VlcInputDecoder>> {
        let cfg = VlcInputDecoderCfg {
            fmt: fmt.clone(),
            str_id: es_id.map(str::to_string),
            clock,
            input_type: InputType::Playback,
        };
        self.decoder_new(&cfg)
    }

    /// Mirrors `vlc_input_decoder_Delete` in `src/input/test/es_out.c`.
    pub fn decoder_delete(&mut self, decoder_id: usize) {
        self.opened_decoders.retain(|d| {
            d.lock().map(|g| g.id != decoder_id).unwrap_or(true)
        });
    }
}

/// Stub input helpers matching lines 279–344 of `src/input/test/es_out.c`.
pub fn var_option_parse(_chain: &str, _trusted: bool) {}

pub fn input_can_pace_control(runtime: &MockRuntime) -> bool {
    runtime.can_pace_control
}

pub fn input_get_attachments() -> VlcResult<Vec<String>> {
    Ok(Vec::new())
}

pub fn input_extract_attachment_and_cache_art(_name: &str) {}

pub fn input_resource_stop_free_vout() {}

pub fn input_rate_add(_val: u64) {}

pub fn vlc_subdec_desc_clean(desc: &mut VlcSubdecDesc) {
    desc.name = None;
}

pub fn input_stopped() -> bool {
    false
}

pub fn input_control_push(_ctrl_type: i32) -> i32 {
    0
}

pub fn sout_new_instance(_dest: &str) -> Option<()> {
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    pub fn new_stream(uri: &str, name: &str, duration: VlcTick) -> Self {
        Self {
            uri: uri.to_string(),
            name: name.to_string(),
            duration,
            meta: VlcMeta::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct InputSource {
    pub rc: usize,
    pub i_normal_time: VlcTick,
}

impl InputSource {
    /// Mirrors `InputSourceNew` in `src/input/test/es_out.c`.
    pub fn new() -> Self {
        Self {
            rc: 1,
            i_normal_time: VLC_TICK_0,
        }
    }
}

impl Default for InputSource {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Default)]
pub struct VlcObjectVars {
    pub vars: HashMap<String, VlcValue>,
}

impl VlcObjectVars {
    pub fn create(&mut self, name: &str, default: VlcValue) {
        self.vars.entry(name.to_string()).or_insert(default);
    }

    pub fn set_bool(&mut self, name: &str, value: bool) {
        self.vars.insert(name.to_string(), VlcValue::Bool(value));
    }

    pub fn set_int(&mut self, name: &str, value: i64) {
        self.vars.insert(name.to_string(), VlcValue::Int(value));
    }

    pub fn set_string(&mut self, name: &str, value: &str) {
        self.vars
            .insert(name.to_string(), VlcValue::String(value.to_string()));
    }

    pub fn get_bool(&self, name: &str) -> bool {
        matches!(self.vars.get(name), Some(VlcValue::Bool(true)))
    }
}

#[derive(Debug, Clone)]
pub struct InputThread {
    pub item: InputItem,
    pub vars: VlcObjectVars,
    pub out_pace_control: bool,
    pub low_delay: bool,
    pub jitter_max: VlcTick,
}

impl InputThread {
    pub fn new(item: InputItem) -> Self {
        Self {
            item,
            vars: VlcObjectVars::default(),
            out_pace_control: false,
            low_delay: false,
            jitter_max: vlc_tick_from_ms(5000),
        }
    }

    pub fn get_item(&self) -> &InputItem {
        &self.item
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EsOutId(pub usize);

#[derive(Debug)]
struct EsTrack {
    id: EsOutId,
    fmt: EsFormat,
    group_id: i32,
    decoder: Option<Arc<Mutex<VlcInputDecoder>>>,
    clock: Option<Arc<Mutex<VlcClock>>>,
}

#[derive(Debug)]
struct EsProgram {
    group_id: i32,
    input_clock: InputClock,
    main_clock: Arc<Mutex<VlcClockMain>>,
    input_clock_listener: Arc<Mutex<VlcClock>>,
    last_pcr: VlcTick,
}

impl EsProgram {
    fn new(group_id: i32, rate: f32, pts_delay: VlcTick, cr_average: i32) -> Self {
        let main_clock = Arc::new(Mutex::new(VlcClockMain::default()));
        if let Ok(mut m) = main_clock.lock() {
            m.set_input_dejitter(pts_delay);
            m.set_dejitter(DEFAULT_PTS_DELAY);
        }
        let listener = Arc::new(Mutex::new(VlcClock::new(
            Arc::clone(&main_clock),
            0,
            true,
        )));
        let mut input_clock = InputClock::new(rate);
        input_clock.set_jitter(pts_delay, cr_average);
        input_clock.attach_listener(Arc::clone(&listener));

        Self {
            group_id,
            input_clock,
            main_clock,
            input_clock_listener: listener,
            last_pcr: VLC_TICK_INVALID,
        }
    }
}

#[derive(Debug, Clone)]
pub enum EsOutControlQuery {
    SetGroupPcr { group: i32, pcr: VlcTick },
    ResetPcr,
    SetGroup(i32),
    SetNextDisplayTime(VlcTick),
    IsEmpty,
}

/// Self-contained `es_out` state machine mirroring `src/input/es_out.c` behavior
/// exercised by `src/input/test/es_out.c`.
pub struct VlcInputEsOut {
    pub runtime: Arc<Mutex<MockRuntime>>,
    pub input: InputThread,
    pub source: InputSource,
    pub mode: EsOutMode,
    pub rate: f32,
    pub active: bool,
    pub buffering: bool,
    pub rebuffering: bool,
    pub paused: bool,
    pub pause_date: VlcTick,
    pub pts_delay: VlcTick,
    pub pts_jitter: VlcTick,
    pub tracks_pts_delay: VlcTick,
    pub cr_average: i32,
    pub preroll_end: VlcTick,
    pub prev_stream_level: i32,
    pub selected_group_id: i32,
    programs: Vec<EsProgram>,
    active_program_idx: Option<usize>,
    tracks: Vec<EsTrack>,
    next_track_id: usize,
}

impl VlcInputEsOut {
    pub fn new(
        runtime: Arc<Mutex<MockRuntime>>,
        input: InputThread,
        source: InputSource,
        rate: f32,
        _input_type: InputType,
    ) -> Self {
        Self {
            runtime,
            input,
            source,
            mode: EsOutMode::None,
            rate: if rate > 0.0 { rate } else { 1.0 },
            active: true,
            buffering: true,
            rebuffering: false,
            paused: false,
            pause_date: VLC_TICK_INVALID,
            pts_delay: DEFAULT_PTS_DELAY,
            pts_jitter: 0,
            tracks_pts_delay: 0,
            cr_average: 40,
            preroll_end: -1,
            prev_stream_level: -1,
            selected_group_id: 0,
            programs: Vec::new(),
            active_program_idx: None,
            tracks: Vec::new(),
            next_track_id: 1,
        }
    }

    pub fn set_mode(&mut self, mode: EsOutMode) {
        self.mode = mode;
        if mode == EsOutMode::End {
            self.active = false;
        }
    }

    pub fn set_jitter(&mut self, pts_delay: VlcTick, pts_jitter: VlcTick, cr_average: i32) {
        self.pts_delay = pts_delay;
        self.pts_jitter = pts_jitter;
        self.cr_average = cr_average;
        let total = self.pts_delay + self.pts_jitter + self.tracks_pts_delay;
        for pgrm in &mut self.programs {
            pgrm.input_clock.set_jitter(total, cr_average);
            if let Ok(mut main) = pgrm.main_clock.lock() {
                main.set_input_dejitter(total);
            }
        }
    }

    fn ensure_program(&mut self, group_id: i32) -> usize {
        if let Some(idx) = self.programs.iter().position(|p| p.group_id == group_id) {
            return idx;
        }
        let total = self.pts_delay + self.pts_jitter + self.tracks_pts_delay;
        let mut pgrm = EsProgram::new(group_id, self.rate, total, self.cr_average);
        if self.paused {
            pgrm.input_clock.change_pause(true, self.pause_date);
            if let Ok(mut main) = pgrm.main_clock.lock() {
                main.change_pause(self.pause_date, true);
            }
        }
        self.programs.push(pgrm);
        let idx = self.programs.len() - 1;
        if self.active_program_idx.is_none() {
            self.active_program_idx = Some(idx);
            self.selected_group_id = group_id;
        }
        idx
    }

    fn is_track_selected_by_mode(&self, fmt: &EsFormat) -> bool {
        match self.mode {
            EsOutMode::None | EsOutMode::End => false,
            EsOutMode::All => true,
            EsOutMode::Auto | EsOutMode::Partial => match fmt.cat {
                EsCategory::Video => self.input.vars.get_bool("video"),
                EsCategory::Audio => self.input.vars.get_bool("audio"),
                EsCategory::Spu | EsCategory::Data | EsCategory::Unknown => false,
            },
        }
    }

    pub fn add(&mut self, fmt: &EsFormat) -> Option<EsOutId> {
        let pgrm_idx = self.ensure_program(fmt.group);
        let track_id = EsOutId(self.next_track_id);
        self.next_track_id += 1;

        let mut decoder = None;
        let mut track_clock = None;

        if self.is_track_selected_by_mode(fmt) {
            let main_clock = Arc::clone(&self.programs[pgrm_idx].main_clock);
            let priority = match fmt.cat {
                EsCategory::Audio => 1,
                EsCategory::Video => 2,
                _ => 3,
            };
            let clk = Arc::new(Mutex::new(VlcClock::new(main_clock, priority, false)));
            let dec = {
                let mut rt = self.runtime.lock().expect("runtime mutex poisoned");
                rt.decoder_create(fmt, None, Some(Arc::clone(&clk)))
            };
            if self.paused {
                if let Ok(mut d) = dec.lock() {
                    d.change_pause(true, self.pause_date);
                }
            }
            track_clock = Some(clk);
            decoder = Some(dec);
        }

        self.tracks.push(EsTrack {
            id: track_id,
            fmt: fmt.clone(),
            group_id: fmt.group,
            decoder,
            clock: track_clock,
        });
        Some(track_id)
    }

    pub fn send(&mut self, id: EsOutId, frame: VlcFrame) {
        if let Some(track) = self.tracks.iter().find(|t| t.id == id) {
            if let Some(ref dec) = track.decoder {
                let mut status = VlcInputDecoderStatus::default();
                let do_pace = !self.input.out_pace_control;
                if let Ok(mut d) = dec.lock() {
                    d.decode_with_status(frame, do_pace, Some(&mut status));
                }
            }
        }
    }

    pub fn del(&mut self, id: EsOutId) {
        if let Some(pos) = self.tracks.iter().position(|t| t.id == id) {
            let track = self.tracks.remove(pos);
            if let Some(dec) = track.decoder {
                let dec_id = dec.lock().map(|d| d.id).unwrap_or(0);
                let mut rt = self.runtime.lock().expect("runtime mutex poisoned");
                rt.decoder_delete(dec_id);
            }
            let _ = track.clock;
        }
    }

    pub fn track_group(&self, id: EsOutId) -> Option<i32> {
        self.tracks.iter().find(|t| t.id == id).map(|t| t.group_id)
    }

    fn is_paused(&self) -> bool {
        self.paused || self.rebuffering
    }

    fn is_buffering(&self) -> bool {
        self.buffering || self.rebuffering
    }

    fn now(&self) -> VlcTick {
        self.runtime.lock().expect("runtime mutex poisoned").vlc_tick_now()
    }

    fn can_pace_control(&self) -> bool {
        let rt = self.runtime.lock().expect("runtime mutex poisoned");
        input_can_pace_control(&rt)
    }

    fn change_position(&mut self) {
        for pgrm in &mut self.programs {
            pgrm.input_clock.reset();
            pgrm.last_pcr = VLC_TICK_INVALID;
            if let Ok(mut clk) = pgrm.input_clock_listener.lock() {
                clk.reset();
            }
        }
        for track in &mut self.tracks {
            if let Some(ref dec) = track.decoder {
                if let Ok(mut d) = dec.lock() {
                    d.flush();
                    if !self.buffering {
                        d.start_wait();
                    }
                }
            }
        }
        self.buffering = true;
        self.preroll_end = -1;
        self.prev_stream_level = -1;
    }

    fn decoders_stop_buffering(&mut self, forced: bool) {
        let Some(pgrm_idx) = self.active_program_idx else {
            return;
        };

        let Some((stream_start, _system_start, stream_duration, _system_duration)) =
            self.programs[pgrm_idx].input_clock.get_state()
        else {
            return;
        };

        if stream_duration < 0 {
            self.change_position();
            return;
        }

        let preroll_duration = if self.preroll_end >= 0 {
            (self.preroll_end - stream_start).max(0)
        } else {
            0
        };

        let buffering_duration =
            self.pts_delay + self.pts_jitter + self.tracks_pts_delay + preroll_duration;

        if stream_duration < buffering_duration && !forced {
            let level = if buffering_duration == 0 {
                0
            } else {
                ((100.0 * (stream_duration as f64) / (buffering_duration as f64)).max(0.0)) as i32
            };
            self.prev_stream_level = level;
            return;
        }

        self.buffering = false;
        self.preroll_end = -1;
        self.prev_stream_level = -1;

        for track in &self.tracks {
            if track.fmt.cat == EsCategory::Spu {
                continue;
            }
            if let Some(ref dec) = track.decoder {
                if let Ok(mut d) = dec.lock() {
                    d.wait();
                }
            }
        }

        let current_date = if self.is_paused() {
            self.pause_date
        } else {
            self.now()
        };

        let rate_f64 = self.rate as f64;
        let update = current_date
            - buffering_duration
            - ((preroll_duration as f64) * (1.0_f64 / rate_f64 - 1.0_f64)) as VlcTick;

        self.programs[pgrm_idx]
            .input_clock
            .change_system_origin(update);

        if let Ok(mut main) = self.programs[pgrm_idx].main_clock.lock() {
            main.set_first_pcr(update, stream_start);
        }

        for track in &self.tracks {
            if track.fmt.cat == EsCategory::Spu {
                continue;
            }
            if let Some(ref dec) = track.decoder {
                if let Ok(mut d) = dec.lock() {
                    d.stop_wait();
                }
            }
        }
    }

    pub fn set_pcr(&mut self, pcr: VlcTick) -> VlcResult<()> {
        let group = if let Some(idx) = self.active_program_idx {
            self.programs[idx].group_id
        } else {
            0
        };
        self.set_group_pcr_internal(Some(group), false, pcr)
    }

    fn set_group_pcr_internal(
        &mut self,
        group_opt: Option<i32>,
        explicit_group: bool,
        pcr: VlcTick,
    ) -> VlcResult<()> {
        if pcr == VLC_TICK_INVALID {
            return Err(VlcError::InvalidArg("Invalid PCR value".into()));
        }

        let pgrm_idx = if !explicit_group {
            if let Some(idx) = self.active_program_idx {
                idx
            } else {
                self.ensure_program(0)
            }
        } else {
            self.ensure_program(group_opt.unwrap_or(0))
        };

        self.programs[pgrm_idx].last_pcr = pcr;

        let can_pace = self.can_pace_control();
        let buffering = self.is_buffering();
        let extra_buffering_allowed = !self.input.low_delay && self.mode != EsOutMode::None;
        let system_now = if self.is_paused() {
            self.pause_date
        } else {
            self.now()
        };

        let late = self.programs[pgrm_idx].input_clock.update(
            can_pace,
            buffering,
            extra_buffering_allowed,
            pcr,
            system_now,
        );

        let Some(active_idx) = self.active_program_idx else {
            return Ok(());
        };

        if self.buffering {
            self.decoders_stop_buffering(false);
            return Ok(());
        }

        if self.rebuffering || pgrm_idx != active_idx || late <= 0 || self.input.out_pace_control {
            return Ok(());
        }

        let clock_total_delay = self.programs[pgrm_idx].input_clock.get_jitter();
        let mut new_jitter = clock_total_delay - self.tracks_pts_delay - self.pts_delay;
        if new_jitter > self.input.jitter_max
            || clock_total_delay > INPUT_PTS_DELAY_MAX
            || (self.input.low_delay && late > self.input.jitter_max)
        {
            new_jitter = self.pts_jitter;
        }

        self.change_position();
        self.set_jitter(self.pts_delay, new_jitter, self.cr_average);
        Ok(())
    }

    pub fn control(&mut self, query: EsOutControlQuery) -> VlcResult<bool> {
        match query {
            EsOutControlQuery::SetGroupPcr { group, pcr } => {
                self.set_group_pcr_internal(Some(group), true, pcr)?;
                Ok(true)
            }
            EsOutControlQuery::ResetPcr => {
                self.change_position();
                Ok(true)
            }
            EsOutControlQuery::SetGroup(group) => {
                self.selected_group_id = group;
                if let Some(idx) = self.programs.iter().position(|p| p.group_id == group) {
                    self.active_program_idx = Some(idx);
                    Ok(true)
                } else {
                    Err(VlcError::NotFound(format!("group {group} not found")))
                }
            }
            EsOutControlQuery::SetNextDisplayTime(date) => {
                if date < 0 {
                    return Err(VlcError::InvalidArg("negative next display time".into()));
                }
                self.preroll_end = date;
                Ok(true)
            }
            EsOutControlQuery::IsEmpty => Ok(self.is_empty()),
        }
    }

    pub fn is_empty(&self) -> bool {
        if self.buffering {
            return true;
        }
        for track in &self.tracks {
            if let Some(ref dec) = track.decoder {
                if let Ok(d) = dec.lock() {
                    if !d.is_empty() {
                        return false;
                    }
                }
            }
        }
        true
    }

    pub fn get_wakeup(&self) -> VlcTick {
        let Some(idx) = self.active_program_idx else {
            return 0;
        };
        if !self.can_pace_control() || self.input.out_pace_control || self.is_buffering() {
            return 0;
        }
        self.programs[idx].input_clock.get_wakeup()
    }

    pub fn get_buffering(&self) -> bool {
        self.buffering
    }

    pub fn set_pause_state(
        &mut self,
        _source_paused: bool,
        paused: bool,
        date: VlcTick,
    ) -> VlcResult<()> {
        let was_paused = self.is_paused();
        self.paused = paused;
        let is_paused = self.is_paused();

        if was_paused != is_paused {
            if is_paused {
                for track in &self.tracks {
                    if let Some(ref dec) = track.decoder {
                        if let Ok(mut d) = dec.lock() {
                            d.change_pause(true, date);
                        }
                    }
                }
                for pgrm in &mut self.programs {
                    pgrm.input_clock.change_pause(true, date);
                    if let Ok(mut main) = pgrm.main_clock.lock() {
                        main.change_pause(date, true);
                    }
                }
            } else {
                for pgrm in &mut self.programs {
                    pgrm.input_clock.change_pause(false, date);
                    if let Ok(mut main) = pgrm.main_clock.lock() {
                        main.change_pause(date, false);
                    }
                }
                for track in &self.tracks {
                    if let Some(ref dec) = track.decoder {
                        if let Ok(mut d) = dec.lock() {
                            d.change_pause(false, date);
                        }
                    }
                }
            }
            self.pause_date = date;
        }
        Ok(())
    }

    pub fn delete(mut self) {
        let ids: Vec<EsOutId> = self.tracks.iter().map(|t| t.id).collect();
        for id in ids {
            self.del(id);
        }
        self.programs.clear();
    }
}

/// Test context mirroring `struct test_ctx` in `src/input/test/es_out.c`.
pub struct TestCtx {
    pub runtime: Arc<Mutex<MockRuntime>>,
    pub out: VlcInputEsOut,
}

impl TestCtx {
    /// Mirrors `test_ctx_Init` in `src/input/test/es_out.c`.
    pub fn init(rate: f32, pts_delay: VlcTick) -> Self {
        let runtime = Arc::new(Mutex::new(MockRuntime::new()));

        let mut root_vars = VlcObjectVars::default();
        root_vars.create("clock-master", VlcValue::String("auto".into()));
        root_vars.create("captions", VlcValue::Int(608));
        root_vars.create("mouse-pause-policy", VlcValue::String("auto".into()));
        root_vars.create("video-fade-in", VlcValue::Int(0));
        root_vars.create("video-fade-out", VlcValue::Int(0));

        let item = InputItem::new_stream("mock://", "mock", 0);
        let mut input = InputThread::new(item);
        input.vars.create("video", VlcValue::Bool(true));
        input.vars.set_bool("video", true);
        input.vars.create("audio", VlcValue::Bool(true));
        input.vars.set_bool("audio", true);

        let source = InputSource::new();
        let mut out = VlcInputEsOut::new(
            Arc::clone(&runtime),
            input,
            source,
            rate,
            InputType::Playback,
        );
        out.set_mode(EsOutMode::Auto);
        out.set_jitter(pts_delay, 0, (40 * pts_delay / DEFAULT_PTS_DELAY) as i32);

        Self { runtime, out }
    }

    /// Mirrors `test_ctx_Destroy` in `src/input/test/es_out.c`.
    pub fn destroy(mut self) {
        self.out.set_mode(EsOutMode::End);
        self.out.delete();
    }

    /// Mirrors `AddVideoTrack` in `src/input/test/es_out.c`.
    pub fn add_video_track(&mut self) -> EsOutId {
        let mut fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_RGBA);
        fmt.id = 1;
        fmt.group = 1;
        fmt.video.init(VLC_CODEC_RGBA);
        fmt.video.width = 64;
        fmt.video.visible_width = 64;
        fmt.video.height = 64;
        fmt.video.visible_height = 64;
        self.out.add(&fmt).expect("video track add should succeed")
    }

    /// Mirrors `AddAudioTrack` in `src/input/test/es_out.c`.
    pub fn add_audio_track(&mut self) -> EsOutId {
        let mut fmt = EsFormat::init(EsCategory::Audio, VLC_CODEC_F32L);
        fmt.id = 2;
        fmt.audio.format = VLC_CODEC_F32L;
        fmt.audio.rate = 44100;
        fmt.audio.physical_channels = AOUT_CHANS_STEREO;
        fmt.audio.channels = 2;
        self.out.add(&fmt).expect("audio track add should succeed")
    }

    /// Mirrors `SendBlock` in `src/input/test/es_out.c`.
    pub fn send_block(&mut self, track: EsOutId) {
        let frame = VlcFrame::new(vec![0u8; 10]);
        self.out.send(track, frame);
    }

    pub fn set_can_pace_control(&self, can_pace: bool) {
        if let Ok(mut rt) = self.runtime.lock() {
            rt.can_pace_control = can_pace;
        }
    }

    pub fn set_mock_now(&self, now: VlcTick) {
        if let Ok(mut rt) = self.runtime.lock() {
            rt.mock_now = now;
        }
    }

    pub fn mock_now(&self) -> VlcTick {
        self.runtime.lock().expect("runtime mutex poisoned").mock_now
    }

    pub fn tick_now(&self) -> VlcTick {
        self.runtime
            .lock()
            .expect("runtime mutex poisoned")
            .vlc_tick_now()
    }

    pub fn opened_decoders(&self) -> Vec<Arc<Mutex<VlcInputDecoder>>> {
        self.runtime
            .lock()
            .expect("runtime mutex poisoned")
            .opened_decoders
            .clone()
    }

    /// Mirrors `ConvertToSystem` in `src/input/test/es_out.c`.
    pub fn convert_to_system(&self, clock: &Arc<Mutex<VlcClock>>, ts: VlcTick, rate: f64) -> VlcTick {
        let now = self.tick_now();
        let mut clk = clock.lock().expect("clock mutex poisoned");
        clk.convert_to_system(now, ts, rate, None)
    }
}

/// Mirrors `test_playback` in `src/input/test/es_out.c`.
pub fn test_playback() {
    let mut ctx = TestCtx::init(1.0, vlc_tick_from_ms(300));

    let video_track = ctx.add_video_track();
    let audio_track = ctx.add_audio_track();

    ctx.send_block(video_track);
    ctx.send_block(audio_track);

    ctx.out.set_pcr(VLC_TICK_0).unwrap();
    ctx.out
        .set_pcr(VLC_TICK_0 + vlc_tick_from_ms(100))
        .unwrap();
    ctx.out
        .set_pcr(VLC_TICK_0 + vlc_tick_from_ms(200))
        .unwrap();
    ctx.out
        .set_pcr(VLC_TICK_0 + vlc_tick_from_ms(300) - 1)
        .unwrap();

    {
        let decoders = ctx.opened_decoders();
        assert_eq!(decoders.len(), 2);
        for dec in &decoders {
            assert!(!dec.lock().unwrap().started);
        }
    }

    ctx.out
        .set_pcr(VLC_TICK_0 + vlc_tick_from_ms(300))
        .unwrap();

    {
        let decoders = ctx.opened_decoders();
        assert_eq!(decoders.len(), 2);
        for dec in &decoders {
            assert!(dec.lock().unwrap().started);
        }
    }

    ctx.out.del(audio_track);
    ctx.out.del(video_track);
    ctx.destroy();
}

/// Mirrors `test_multiple_programs` in `src/input/test/es_out.c`.
pub fn test_multiple_programs() {
    let mut ctx = TestCtx::init(1.0, vlc_tick_from_ms(300));

    let video_track = ctx.add_video_track();
    let audio_track = ctx.add_audio_track();

    ctx.send_block(video_track);
    ctx.send_block(audio_track);

    ctx.out
        .control(EsOutControlQuery::SetGroupPcr {
            group: 1,
            pcr: VLC_TICK_0,
        })
        .unwrap();
    ctx.out
        .control(EsOutControlQuery::SetGroupPcr {
            group: 1,
            pcr: VLC_TICK_0 + vlc_tick_from_ms(100),
        })
        .unwrap();
    ctx.out
        .control(EsOutControlQuery::SetGroupPcr {
            group: 2,
            pcr: VLC_TICK_0 + vlc_tick_from_ms(200),
        })
        .unwrap();
    ctx.out
        .control(EsOutControlQuery::SetGroupPcr {
            group: 2,
            pcr: VLC_TICK_0 + vlc_tick_from_ms(300) - 1,
        })
        .unwrap();

    ctx.out.del(audio_track);
    ctx.out.del(video_track);
    ctx.destroy();
}

/// Mirrors `test_preroll_rate` in `src/input/test/es_out.c`.
pub fn test_preroll_rate(rate: f32) {
    let pts_delay = vlc_tick_from_sec(1);
    let mut ctx = TestCtx::init(rate, pts_delay);
    ctx.set_can_pace_control(true);

    let video_track = ctx.add_video_track();
    ctx.send_block(video_track);

    let target = VLC_TICK_0 + vlc_tick_from_sec(4);
    ctx.out
        .control(EsOutControlQuery::SetNextDisplayTime(target))
        .unwrap();

    let before = ctx.tick_now();
    let mut pcr = VLC_TICK_0;
    while pcr <= target + pts_delay {
        ctx.out.set_pcr(pcr).unwrap();
        pcr += vlc_tick_from_ms(100);
    }

    let decoders = ctx.opened_decoders();
    let dec_arc = decoders.first().expect("expected opened decoder");
    let dec_clock = {
        let dec = dec_arc.lock().unwrap();
        assert!(dec.started);
        dec.clock.clone().expect("decoder clock must be present")
    };

    let now = ctx.tick_now();
    let date = {
        let mut clk = dec_clock.lock().unwrap();
        clk.convert_to_system(now, target, rate as f64, None)
    };
    assert!(date >= now);
    assert!(date < now + pts_delay);

    let wakeup = ctx.out.get_wakeup();
    assert!(wakeup <= ctx.tick_now());
    assert!(wakeup >= before - pts_delay);

    ctx.out.del(video_track);
    ctx.destroy();
}

/// Mirrors `test_pcr_while_paused` in `src/input/test/es_out.c`.
pub fn test_pcr_while_paused(pts_delay: VlcTick, last_pcr: VlcTick, discontinuity: bool) {
    let mut ctx = TestCtx::init(1.0, pts_delay);
    ctx.set_can_pace_control(true);
    ctx.set_mock_now(vlc_tick_from_sec(100));

    let video_track = ctx.add_video_track();
    ctx.send_block(video_track);

    let mut pcr = 0;
    while pcr <= pts_delay {
        ctx.out.set_pcr(VLC_TICK_0 + pcr).unwrap();
        pcr += vlc_tick_from_ms(100);
    }

    let decoders = ctx.opened_decoders();
    let dec_arc = decoders.first().expect("expected opened decoder");
    let dec_clock = {
        let dec = dec_arc.lock().unwrap();
        assert!(dec.started);
        dec.clock.clone().expect("decoder clock must be present")
    };

    let mut now = ctx.mock_now() + vlc_tick_from_sec(1);
    ctx.set_mock_now(now);
    ctx.out.set_pause_state(true, true, now).unwrap();

    now += vlc_tick_from_sec(1);
    ctx.set_mock_now(now);
    ctx.out.control(EsOutControlQuery::ResetPcr).unwrap();

    let seek_ts = VLC_TICK_0 + vlc_tick_from_sec(10);
    ctx.send_block(video_track);

    let mut rel_pcr = 0;
    while rel_pcr <= last_pcr {
        ctx.out.set_pcr(seek_ts + rel_pcr).unwrap();
        rel_pcr += vlc_tick_from_ms(100);
    }

    ctx.convert_to_system(&dec_clock, seek_ts, 1.0);

    let flush_count = dec_arc.lock().unwrap().flush_count;
    now += vlc_tick_from_sec(3);
    ctx.set_mock_now(now);
    ctx.send_block(video_track);
    ctx.out
        .set_pcr(seek_ts + last_pcr + vlc_tick_from_ms(100))
        .unwrap();

    assert!(!ctx.out.get_buffering());
    assert_eq!(dec_arc.lock().unwrap().flush_count, flush_count);

    let mut cur_pcr = seek_ts + last_pcr + vlc_tick_from_ms(100);
    if discontinuity {
        cur_pcr += vlc_tick_from_sec(100);
        ctx.out.set_pcr(cur_pcr).unwrap();
    }

    now += vlc_tick_from_sec(3);
    ctx.set_mock_now(now);
    ctx.out.set_pause_state(false, false, now).unwrap();

    let resume_date = ctx.mock_now();
    let origin = if discontinuity { cur_pcr } else { seek_ts };
    let start_date = if discontinuity {
        resume_date + pts_delay
    } else {
        resume_date
    };
    let system = ctx.convert_to_system(&dec_clock, origin, 1.0);

    assert!(system >= start_date);
    assert!(system <= start_date + pts_delay);

    ctx.out.del(video_track);
    ctx.destroy();
}

/// Mirrors `main()` in `src/input/test/es_out.c`.
pub fn run_all_tests() {
    test_playback();
    test_multiple_programs();
    test_preroll_rate(0.25);
    test_preroll_rate(2.0);
    test_pcr_while_paused(vlc_tick_from_ms(300), vlc_tick_from_ms(300), false);
    test_pcr_while_paused(vlc_tick_from_ms(300), vlc_tick_from_ms(500), false);
    test_pcr_while_paused(vlc_tick_from_ms(300), vlc_tick_from_ms(300), true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playback_and_multiple_programs() {
        test_playback();
        test_multiple_programs();
    }

    #[test]
    fn preroll_rates_quarter_and_double() {
        test_preroll_rate(0.25);
        test_preroll_rate(2.0);
    }

    #[test]
    fn pcr_while_paused_at_and_after_buffering() {
        test_pcr_while_paused(vlc_tick_from_ms(300), vlc_tick_from_ms(300), false);
        test_pcr_while_paused(vlc_tick_from_ms(300), vlc_tick_from_ms(500), false);
    }

    #[test]
    fn pcr_while_paused_with_discontinuity() {
        test_pcr_while_paused(vlc_tick_from_ms(300), vlc_tick_from_ms(300), true);
    }

    #[test]
    fn constants_and_mock_decoder_edge_cases() {
        assert_eq!(VLC_MODULE_NAME, "test_es_out_mock");
        assert_eq!(DEFAULT_PTS_DELAY, vlc_tick_from_ms(300));
        assert_eq!(VLC_CODEC_RGBA.to_bytes(), *b"RGBA");
        assert_eq!(VLC_CODEC_F32L.to_bytes(), *b"f32l");

        let mut rt = MockRuntime::new();
        rt.mock_now = vlc_tick_from_sec(42);
        assert_eq!(rt.vlc_tick_now(), vlc_tick_from_sec(42));

        let fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_RGBA);
        let dec = rt.decoder_create(&fmt, Some("video/0"), None);
        assert_eq!(rt.opened_decoders.len(), 1);

        let dec_id = {
            let mut d = dec.lock().unwrap();
            assert!(!d.is_drained());
            d.drain();
            assert!(d.is_empty());
            d.flush();
            assert_eq!(d.flush_count, 1);
            let mut st = VlcInputDecoderStatus {
                format_changed: true,
            };
            d.decode_with_status(VlcFrame::new(vec![1, 2, 3]), true, Some(&mut st));
            assert!(!st.format_changed);
            d.id
        };

        rt.decoder_delete(dec_id);
        assert!(rt.opened_decoders.is_empty());
    }
}
