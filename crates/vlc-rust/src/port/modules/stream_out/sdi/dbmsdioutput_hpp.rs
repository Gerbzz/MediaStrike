//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/DBMSDIOutput.hpp`.
//!
//! DeckLink SDI Output stream-out interface and state definitions.
//!
//! Upstream provenance:
//! - Source: `modules/stream_out/sdi/DBMSDIOutput.hpp`
//! - Copyright © 2014-2016 VideoLAN and VideoLAN Authors, 2018 VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::prelude::*;

/// DeckLink card buffer horizon (`CLOCK_FREQ` = 1s).
pub const DECKLINK_CARD_BUFFER: VlcTick = CLOCK_FREQ;
/// DeckLink preroll duration (`CLOCK_FREQ * 3 / 4` = 750ms).
pub const DECKLINK_PREROLL: VlcTick = (CLOCK_FREQ * 3) / 4;
/// DeckLink scheduling offset (`CLOCK_FREQ / 20` = 50ms).
pub const DECKLINK_SCHED_OFFSET: VlcTick = CLOCK_FREQ / 20;

/// Blackmagic DeckLink time scale (`BMDTimeScale`).
pub type BmdTimeScale = i64;
/// Blackmagic DeckLink time value (`BMDTimeValue`).
pub type BmdTimeValue = i64;

/// COM/Win32-compatible `HRESULT` status code used by DeckLink callbacks.
pub type HResult = i32;

/// `S_OK` (`0x0000_0000`).
pub const S_OK: HResult = 0;
/// `S_FALSE` (`0x0000_0001`).
pub const S_FALSE: HResult = 1;
/// `E_NOINTERFACE` (`0x8000_4002`).
pub const E_NOINTERFACE: HResult = -2_147_467_262;
/// `E_FAIL` (`0x8000_4005`).
pub const E_FAIL: HResult = -2_147_467_259;

/// Interface identifier (`REFIID`) passed to `QueryInterface`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct RefIid(pub [u8; 16]);

/// Frame completion status (`BMDOutputFrameCompletionResult`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum BmdOutputFrameCompletionResult {
    /// Frame displayed on schedule (`bmdOutputFrameCompleted`).
    #[default]
    Completed = 0,
    /// Frame displayed late (`bmdOutputFrameDisplayedLate`).
    DisplayedLate = 1,
    /// Frame dropped (`bmdOutputFrameDropped`).
    Dropped = 2,
    /// Frame flushed on stop (`bmdOutputFrameFlushed`).
    Flushed = 3,
}

impl BmdOutputFrameCompletionResult {
    /// Convert a raw SDK completion code into `BmdOutputFrameCompletionResult`.
    pub const fn from_raw(raw: u32) -> Option<Self> {
        match raw {
            0 => Some(Self::Completed),
            1 => Some(Self::DisplayedLate),
            2 => Some(Self::Dropped),
            3 => Some(Self::Flushed),
            _ => None,
        }
    }
}

/// Safe representation of `IDeckLinkVideoFrame`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeckLinkVideoFrame {
    pub width: u32,
    pub height: u32,
    pub row_bytes: u32,
    pub pixel_format: VlcFourcc,
    pub flags: u32,
    pub data: Vec<u8>,
}

impl DeckLinkVideoFrame {
    /// Construct a video frame buffer with the given dimensions and pixel format.
    pub fn new(width: u32, height: u32, row_bytes: u32, pixel_format: VlcFourcc) -> Self {
        let len = (row_bytes as usize).saturating_mul(height as usize);
        Self {
            width,
            height,
            row_bytes,
            pixel_format,
            flags: 0,
            data: vec![0; len],
        }
    }
}

/// Safe representation of a video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub chroma: VlcFourcc,
    pub pts: VlcTick,
    pub planes: Vec<Vec<u8>>,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: VlcRational,
    pub sar: VlcRational,
    pub progressive: bool,
    pub top_field_first: bool,
}

/// Audio format description (`audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u16,
    pub bitspersample: u16,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub id: i32,
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: Option<VideoFormat>,
    pub audio: Option<AudioFormat>,
}

/// Abstract stream descriptor returned by `SDIOutput::Add` / `DBMSDIOutput::Add`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdiStreamDescriptor {
    pub index: usize,
    pub es_id: i32,
    pub category: EsCategory,
    pub codec: VlcFourcc,
}

/// Video configuration state inherited from `SDIOutput`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SdiVideoState {
    pub configured_fmt: EsFormat,
    pub ten_bits: bool,
    pub nosignal_delay: i32,
    pub has_nosignal_pic: bool,
}

/// Audio configuration state inherited from `SDIOutput`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SdiAudioState {
    pub channels: u8,
    pub configured: bool,
}

/// Ancillary VANC configuration inherited from `SDIOutput`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct SdiAncillaryState {
    pub afd: u8,
    pub ar: u8,
    pub afd_line: u32,
    pub captions_line: u32,
}

/// Base state from `sdi_sout::SDIOutput`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdiOutputBase {
    pub stream_name: String,
    pub streams: Vec<SdiStreamDescriptor>,
    pub program: i32,
    pub video: SdiVideoState,
    pub audio: SdiAudioState,
    pub ancillary: SdiAncillaryState,
}

impl Default for SdiOutputBase {
    fn default() -> Self {
        Self {
            stream_name: String::from("sdi"),
            streams: Vec::new(),
            program: -1,
            video: SdiVideoState::default(),
            audio: SdiAudioState::default(),
            ancillary: SdiAncillaryState::default(),
        }
    }
}

/// Handle representing an attached `IDeckLink` device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckLinkCard {
    pub device_index: u32,
    pub model_name: String,
    pub display_name: String,
    pub supports_internal_keying: bool,
}

impl Default for DeckLinkCard {
    fn default() -> Self {
        Self {
            device_index: 0,
            model_name: String::from("DeckLink"),
            display_name: String::from("DeckLink SDI"),
            supports_internal_keying: false,
        }
    }
}

/// Scheduled video frame queued on `IDeckLinkOutput`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledVideoItem {
    pub frame: DeckLinkVideoFrame,
    pub display_time: BmdTimeValue,
    pub display_duration: BmdTimeValue,
    pub timescale: BmdTimeScale,
}

/// Handle representing an open `IDeckLinkOutput` instance.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeckLinkOutput {
    pub video_enabled: bool,
    pub audio_enabled: bool,
    pub playback_active: bool,
    pub playback_start_time: BmdTimeValue,
    pub scheduled_video: VecDeque<ScheduledVideoItem>,
    pub buffered_audio_samples: u32,
    pub hardware_clock_ticks: BmdTimeValue,
    pub stopped_at_time: BmdTimeValue,
}

impl DeckLinkOutput {
    /// Schedule a video frame (`IDeckLinkOutput::ScheduleVideoFrame`).
    pub fn schedule_video_frame(
        &mut self,
        frame: DeckLinkVideoFrame,
        display_time: BmdTimeValue,
        display_duration: BmdTimeValue,
        timescale: BmdTimeScale,
    ) -> HResult {
        if !self.video_enabled || timescale <= 0 || display_duration <= 0 {
            return E_FAIL;
        }
        self.scheduled_video.push_back(ScheduledVideoItem {
            frame,
            display_time,
            display_duration,
            timescale,
        });
        S_OK
    }

    /// Schedule audio sample frames (`IDeckLinkOutput::ScheduleAudioSamples`).
    pub fn schedule_audio_samples(&mut self, sample_frame_count: u32) -> HResult {
        if !self.audio_enabled {
            return E_FAIL;
        }
        self.buffered_audio_samples = self
            .buffered_audio_samples
            .saturating_add(sample_frame_count);
        S_OK
    }

    /// Begin scheduled playback (`IDeckLinkOutput::StartScheduledPlayback`).
    pub fn start_scheduled_playback(
        &mut self,
        playback_start_time: BmdTimeValue,
        timescale: BmdTimeScale,
    ) -> HResult {
        if timescale <= 0 {
            return E_FAIL;
        }
        self.playback_active = true;
        self.playback_start_time = playback_start_time;
        self.hardware_clock_ticks = playback_start_time;
        S_OK
    }

    /// Stop scheduled playback (`IDeckLinkOutput::StopScheduledPlayback`).
    pub fn stop_scheduled_playback(
        &mut self,
        stop_playback_at_time: BmdTimeValue,
        timescale: BmdTimeScale,
    ) -> Result<BmdTimeValue, HResult> {
        if timescale <= 0 {
            return Err(E_FAIL);
        }
        self.playback_active = false;
        self.stopped_at_time = stop_playback_at_time;
        Ok(self.stopped_at_time)
    }

    /// Query buffered video frame count (`IDeckLinkOutput::GetBufferedVideoFrameCount`).
    pub fn buffered_video_frame_count(&self) -> u32 {
        self.scheduled_video.len() as u32
    }

    /// Query buffered audio sample frame count (`IDeckLinkOutput::GetBufferedAudioSampleFrameCount`).
    pub fn buffered_audio_sample_frame_count(&self) -> u32 {
        self.buffered_audio_samples
    }

    /// Disable video output (`IDeckLinkOutput::DisableVideoOutput`).
    pub fn disable_video_output(&mut self) -> HResult {
        self.video_enabled = false;
        self.scheduled_video.clear();
        S_OK
    }

    /// Disable audio output (`IDeckLinkOutput::DisableAudioOutput`).
    pub fn disable_audio_output(&mut self) -> HResult {
        self.audio_enabled = false;
        self.buffered_audio_samples = 0;
        S_OK
    }
}

/// Clock drift compensation state (`DBMSDIOutput::clock`).
///
/// Tracks `offset > 0` when the DeckLink hardware clock runs slower than the
/// VLC system clock.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct DeckLinkClockState {
    /// Drift offset in `VlcTick` (`> 0` if card clock is slower).
    pub offset: VlcTick,
    /// Reference VLC system timestamp (`VLC_TICK_INVALID` until initialized).
    pub system_reference: VlcTick,
    /// Corresponding DeckLink hardware stream timestamp in `timescale` units.
    pub hardware_reference: BmdTimeValue,
}

impl DeckLinkClockState {
    /// Create an uninitialized clock drift state matching `DBMSDIOutput` construction.
    pub const fn new() -> Self {
        Self {
            offset: 0,
            system_reference: VLC_TICK_INVALID,
            hardware_reference: 0,
        }
    }

    /// Compute and update drift offset from current system and hardware timestamps.
    pub fn update_drift(
        &mut self,
        system_now: VlcTick,
        hardware_now: BmdTimeValue,
        timescale: BmdTimeScale,
    ) {
        if timescale <= 0 || system_now == VLC_TICK_INVALID {
            return;
        }
        if self.system_reference == VLC_TICK_INVALID {
            self.system_reference = system_now;
            self.hardware_reference = hardware_now;
            self.offset = 0;
            return;
        }
        let sys_elapsed = system_now.saturating_sub(self.system_reference);
        let hw_delta_units = hardware_now.saturating_sub(self.hardware_reference);
        let hw_elapsed_ticks =
            ((hw_delta_units as i128).saturating_mul(CLOCK_FREQ as i128) / (timescale as i128))
                .clamp(i64::MIN as i128, i64::MAX as i128) as VlcTick;
        self.offset = sys_elapsed.saturating_sub(hw_elapsed_ticks);
    }
}

/// Feeder thread coordination state (`DBMSDIOutput::feeder`).
#[derive(Debug)]
pub struct FeederState {
    lock: Mutex<FeederGuardState>,
    cond: Condvar,
    canceled: AtomicBool,
    thread: Option<JoinHandle<()>>,
}

#[derive(Debug, Default)]
struct FeederGuardState {
    pending_wakeups: u64,
}

impl Default for FeederState {
    fn default() -> Self {
        Self::new()
    }
}

impl FeederState {
    /// Initialize feeder synchronization primitives in an active (non-canceled) state.
    pub fn new() -> Self {
        Self {
            lock: Mutex::new(FeederGuardState { pending_wakeups: 0 }),
            cond: Condvar::new(),
            canceled: AtomicBool::new(false),
            thread: None,
        }
    }

    /// Signal feeder wakeups (used by `ScheduledFrameCompleted` and teardown).
    pub fn signal(&self) {
        if let Ok(mut guard) = self.lock.lock() {
            guard.pending_wakeups = guard.pending_wakeups.saturating_add(1);
            self.cond.notify_one();
        }
    }

    /// Mark the feeder as canceled and wake any waiting feeder thread.
    pub fn cancel(&self) {
        self.canceled.store(true, Ordering::Release);
        if let Ok(mut guard) = self.lock.lock() {
            guard.pending_wakeups = guard.pending_wakeups.saturating_add(1);
            self.cond.notify_all();
        }
    }

    /// Returns `true` if feeder cancellation has been requested.
    pub fn is_canceled(&self) -> bool {
        self.canceled.load(Ordering::Acquire)
    }

    /// Wait up to `timeout` for a wakeup signal or cancellation.
    ///
    /// Returns `true` if woken by a signal or cancellation, `false` on timeout.
    pub fn wait_for_signal(&self, timeout: Duration) -> bool {
        if self.is_canceled() {
            return true;
        }
        let Ok(mut guard) = self.lock.lock() else {
            return false;
        };
        if guard.pending_wakeups > 0 {
            guard.pending_wakeups -= 1;
            return true;
        }
        let (mut guard, result) = match self.cond.wait_timeout(guard, timeout) {
            Ok(pair) => pair,
            Err(poisoned) => poisoned.into_inner(),
        };
        if guard.pending_wakeups > 0 {
            guard.pending_wakeups -= 1;
            true
        } else {
            !result.timed_out() || self.is_canceled()
        }
    }

    /// Join any attached feeder thread handle.
    pub fn join_thread(&mut self) {
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

/// Trait mirroring `sdi_sout::SDIOutput` virtual methods.
pub trait SdiOutput {
    fn add(&mut self, fmt: &EsFormat) -> Option<SdiStreamDescriptor>;
    fn open(&mut self) -> VlcResult<()>;
    fn process(&mut self) -> VlcResult<()>;
    fn configure_video(&mut self, fmt: &VideoFormat) -> VlcResult<()>;
    fn configure_audio(&mut self, fmt: &AudioFormat) -> VlcResult<()>;
}

/// Trait mirroring `IDeckLinkVideoOutputCallback` COM methods.
pub trait DeckLinkVideoOutputCallback {
    fn query_interface(&self, iid: &RefIid) -> HResult;
    fn add_ref(&self) -> u32;
    fn release(&self) -> u32;
    fn scheduled_frame_completed(
        &mut self,
        frame: Option<&DeckLinkVideoFrame>,
        result: BmdOutputFrameCompletionResult,
    ) -> HResult;
    fn scheduled_playback_has_stopped(&mut self) -> HResult;
}

/// Pure-Rust representation of `sdi_sout::DBMSDIOutput`.
///
/// Manages Blackmagic DeckLink SDI output playback, frame/audio scheduling,
/// clock drift tracking, and callback synchronization.
#[derive(Debug)]
pub struct DbmsdiOutput {
    /// Inherited `SDIOutput` base state.
    pub base: SdiOutputBase,
    /// Attached DeckLink card (`p_card`).
    card: Option<DeckLinkCard>,
    /// Attached DeckLink output interface (`p_output`).
    output: Option<DeckLinkOutput>,
    /// Hardware time scale (`timescale`).
    timescale: BmdTimeScale,
    /// Frame duration in `timescale` units (`frameduration`).
    frameduration: BmdTimeValue,
    /// Last scheduled hardware/stream timestamp (`lasttimestamp`).
    lasttimestamp: VlcTick,
    /// Clock drift compensation state (`clock`).
    clock: DeckLinkClockState,
    /// Whether scheduled playback is currently running (`b_running`).
    running: bool,
    /// Stream start time (`streamStartTime`).
    stream_start_time: VlcTick,
    /// Feeder synchronization state (`feeder`).
    feeder: FeederState,
    /// COM-style reference counter (`AddRef` / `Release`).
    ref_count: Arc<AtomicU32>,
    /// Pending video frames waiting to be fed to the card.
    pending_video_frames: VecDeque<DeckLinkVideoFrame>,
    /// Pending audio frames waiting to be fed to the card.
    pending_audio_frames: VecDeque<VlcFrame>,
    /// Count of late frames reported by `ScheduledFrameCompleted`.
    pub late_frames: u64,
    /// Count of dropped frames reported by `ScheduledFrameCompleted`.
    pub dropped_frames: u64,
}

impl Default for DbmsdiOutput {
    fn default() -> Self {
        Self::new("decklink")
    }
}

impl DbmsdiOutput {
    /// Construct a new `DbmsdiOutput` mirroring `DBMSDIOutput::DBMSDIOutput(sout_stream_t *)`.
    pub fn new(stream_name: impl Into<String>) -> Self {
        let base = SdiOutputBase {
            stream_name: stream_name.into(),
            ..Default::default()
        };
        Self {
            base,
            card: None,
            output: None,
            timescale: 0,
            frameduration: 0,
            lasttimestamp: 0,
            clock: DeckLinkClockState::new(),
            running: false,
            stream_start_time: VLC_TICK_INVALID,
            feeder: FeederState::new(),
            ref_count: Arc::new(AtomicU32::new(1)),
            pending_video_frames: VecDeque::new(),
            pending_audio_frames: VecDeque::new(),
            late_frames: 0,
            dropped_frames: 0,
        }
    }

    /// Attach a DeckLink card and output handle for playback.
    pub fn attach_device(&mut self, card: DeckLinkCard, output: DeckLinkOutput) {
        self.card = Some(card);
        self.output = Some(output);
    }

    /// Return a reference to the attached DeckLink card, if any.
    pub fn card(&self) -> Option<&DeckLinkCard> {
        self.card.as_ref()
    }

    /// Return a reference to the attached DeckLink output, if any.
    pub fn output(&self) -> Option<&DeckLinkOutput> {
        self.output.as_ref()
    }

    /// Return a mutable reference to the attached DeckLink output, if any.
    pub fn output_mut(&mut self) -> Option<&mut DeckLinkOutput> {
        self.output.as_mut()
    }

    /// Return the configured DeckLink timescale.
    pub const fn timescale(&self) -> BmdTimeScale {
        self.timescale
    }

    /// Return the configured single-frame duration in `timescale` units.
    pub const fn frameduration(&self) -> BmdTimeValue {
        self.frameduration
    }

    /// Return the last scheduled timestamp.
    pub const fn last_timestamp(&self) -> VlcTick {
        self.lasttimestamp
    }

    /// Return the current clock drift compensation state.
    pub const fn clock_state(&self) -> DeckLinkClockState {
        self.clock
    }

    /// Return whether scheduled playback is active (`b_running`).
    pub const fn is_running(&self) -> bool {
        self.running
    }

    /// Return the stream start time (`streamStartTime`).
    pub const fn stream_start_time(&self) -> VlcTick {
        self.stream_start_time
    }

    /// Queue a raw video frame for scheduling.
    pub fn push_video_frame(&mut self, frame: DeckLinkVideoFrame) {
        self.pending_video_frames.push_back(frame);
    }

    /// Queue an audio frame for scheduling.
    pub fn push_audio_frame(&mut self, frame: VlcFrame) {
        self.pending_audio_frames.push_back(frame);
    }

    /// Signal and cancel the feeder coordination state.
    pub fn cancel_feeder(&self) {
        self.feeder.cancel();
    }

    /// Check whether the feeder has been canceled.
    pub fn is_feeder_canceled(&self) -> bool {
        self.feeder.is_canceled()
    }

    /// Wait on the feeder condition variable with a bounded timeout.
    pub fn wait_feeder(&self, timeout: Duration) -> bool {
        self.feeder.wait_for_signal(timeout)
    }

    /// Process a video picture/block (`DBMSDIOutput::ProcessVideo`).
    pub fn process_video(
        &mut self,
        pic: Option<&Picture>,
        block: Option<&VlcFrame>,
    ) -> VlcResult<()> {
        self.do_process_video(pic, block)
    }

    /// Process an audio block (`DBMSDIOutput::ProcessAudio`).
    pub fn process_audio(&mut self, block: &VlcFrame) -> VlcResult<()> {
        if !self.base.audio.configured {
            return Err(VlcError::Generic("audio output not configured".to_string()));
        }
        self.pending_audio_frames.push_back(block.clone());
        Ok(())
    }

    /// Start scheduled DeckLink playback (`DBMSDIOutput::StartPlayback`).
    pub fn start_playback(&mut self) -> VlcResult<()> {
        if self.timescale <= 0 {
            return Err(VlcError::InvalidArg(
                "invalid timescale before StartPlayback".to_string(),
            ));
        }
        let output = self.output.as_mut().ok_or(VlcError::NoObj)?;
        let hr = output.start_scheduled_playback(0, self.timescale);
        if hr != S_OK {
            return Err(VlcError::Generic(format!(
                "StartScheduledPlayback failed: 0x{:08x}",
                hr as u32
            )));
        }
        self.running = true;
        if self.stream_start_time == VLC_TICK_INVALID {
            self.stream_start_time = VLC_TICK_0;
        }
        Ok(())
    }

    /// Entry point matching `DBMSDIOutput::feederThreadCallback`.
    pub fn feeder_thread_callback(&mut self) {
        self.feeder_thread();
    }

    /// Feeder loop iteration matching `DBMSDIOutput::feederThread`.
    pub fn feeder_thread(&mut self) {
        if self.feeder.is_canceled() {
            return;
        }
        let _ = self.do_schedule();
    }

    /// Schedule buffered video/audio frames (`DBMSDIOutput::doSchedule`).
    pub fn do_schedule(&mut self) -> VlcResult<()> {
        if !self.running {
            self.start_playback()?;
        }
        while !self.pending_video_frames.is_empty() {
            self.feed_one_frame()?;
        }
        let start = self.lasttimestamp;
        let end = start.saturating_add(self.frame_duration_ticks());
        self.feed_audio(start, end, false)?;
        self.check_clock_drift();
        Ok(())
    }

    /// Internal video conversion/queuing (`DBMSDIOutput::doProcessVideo`).
    pub fn do_process_video(
        &mut self,
        pic: Option<&Picture>,
        block: Option<&VlcFrame>,
    ) -> VlcResult<()> {
        let Some(video_fmt) = self.base.video.configured_fmt.video.as_ref() else {
            return Err(VlcError::Generic("video output not configured".to_string()));
        };
        let frame = if let Some(p) = pic {
            let row_bytes = p.width.saturating_mul(if self.base.video.ten_bits { 4 } else { 2 });
            let mut out = DeckLinkVideoFrame::new(p.width, p.height, row_bytes, p.chroma);
            if let Some(first_plane) = p.planes.first() {
                let copy_len = out.data.len().min(first_plane.len());
                out.data[..copy_len].copy_from_slice(&first_plane[..copy_len]);
            }
            out
        } else if let Some(b) = block {
            let width = video_fmt.width.max(1);
            let height = video_fmt.height.max(1);
            let row_bytes = ((b.data.len() / height as usize) as u32).max(width * 2);
            let mut out = DeckLinkVideoFrame::new(width, height, row_bytes, video_fmt.chroma);
            let copy_len = out.data.len().min(b.data.len());
            out.data[..copy_len].copy_from_slice(&b.data[..copy_len]);
            out
        } else {
            return Err(VlcError::InvalidArg(
                "doProcessVideo requires either a picture or a block".to_string(),
            ));
        };
        self.pending_video_frames.push_back(frame);
        Ok(())
    }

    /// Schedule one pending video frame onto `IDeckLinkOutput` (`DBMSDIOutput::FeedOneFrame`).
    pub fn feed_one_frame(&mut self) -> VlcResult<()> {
        let frame = self
            .pending_video_frames
            .pop_front()
            .ok_or(VlcError::Eof)?;
        let timescale = self.timescale;
        let frameduration = self.frameduration;
        if timescale <= 0 || frameduration <= 0 {
            return Err(VlcError::InvalidArg(
                "timescale and frameduration must be positive".to_string(),
            ));
        }
        let output = self.output.as_mut().ok_or(VlcError::NoObj)?;
        let display_time = self.lasttimestamp;
        let hr = output.schedule_video_frame(frame, display_time, frameduration, timescale);
        if hr != S_OK {
            return Err(VlcError::Generic(format!(
                "ScheduleVideoFrame failed: 0x{:08x}",
                hr as u32
            )));
        }
        self.lasttimestamp = self.lasttimestamp.saturating_add(frameduration);
        Ok(())
    }

    /// Schedule audio frames within `[start, end)` (`DBMSDIOutput::FeedAudio`).
    pub fn feed_audio(&mut self, start: VlcTick, end: VlcTick, drain: bool) -> VlcResult<()> {
        if !self.base.audio.configured {
            return Ok(());
        }
        let output = self.output.as_mut().ok_or(VlcError::NoObj)?;
        let mut scheduled_samples: u32 = 0;
        while let Some(front) = self.pending_audio_frames.front() {
            let pts = front.pts;
            if !drain && pts != VLC_TICK_INVALID && pts > end {
                break;
            }
            if let Some(frame) = self.pending_audio_frames.pop_front() {
                let samples = if frame.nb_samples > 0 {
                    frame.nb_samples
                } else {
                    let ch = (self.base.audio.channels as usize).max(1);
                    (frame.data.len() / (ch * 2)) as u32
                };
                scheduled_samples = scheduled_samples.saturating_add(samples);
            }
        }
        if scheduled_samples > 0 {
            let hr = output.schedule_audio_samples(scheduled_samples);
            if hr != S_OK {
                return Err(VlcError::Generic(format!(
                    "ScheduleAudioSamples failed: 0x{:08x}",
                    hr as u32
                )));
            }
        }
        Ok(())
    }

    /// Update clock drift estimate (`DBMSDIOutput::checkClockDrift`).
    pub fn check_clock_drift(&mut self) {
        let Some(output) = self.output.as_ref() else {
            return;
        };
        let timescale = self.timescale;
        if timescale <= 0 || self.stream_start_time == VLC_TICK_INVALID {
            return;
        }
        let sys_now = self
            .stream_start_time
            .saturating_add(self.ticks_from_bmd_time(self.lasttimestamp));
        self.clock
            .update_drift(sys_now, output.hardware_clock_ticks, timescale);
    }

    /// Check whether video and audio hardware buffers are drained (`DBMSDIOutput::isDrained`).
    pub fn is_drained(&self) -> bool {
        if !self.pending_video_frames.is_empty() || !self.pending_audio_frames.is_empty() {
            return false;
        }
        match self.output.as_ref() {
            Some(out) => {
                out.buffered_video_frame_count() == 0
                    && out.buffered_audio_sample_frame_count() == 0
            }
            None => true,
        }
    }

    /// Convert a `BmdTimeValue` in `self.timescale` units to `VlcTick`.
    pub fn ticks_from_bmd_time(&self, value: BmdTimeValue) -> VlcTick {
        if self.timescale <= 0 {
            return 0;
        }
        ((value as i128).saturating_mul(CLOCK_FREQ as i128) / (self.timescale as i128))
            .clamp(i64::MIN as i128, i64::MAX as i128) as VlcTick
    }

    /// Return the single-frame duration converted to `VlcTick`.
    pub fn frame_duration_ticks(&self) -> VlcTick {
        self.ticks_from_bmd_time(self.frameduration)
    }
}

impl SdiOutput for DbmsdiOutput {
    fn add(&mut self, fmt: &EsFormat) -> Option<SdiStreamDescriptor> {
        match fmt.category {
            EsCategory::Video | EsCategory::Audio | EsCategory::Spu => {
                let desc = SdiStreamDescriptor {
                    index: self.base.streams.len(),
                    es_id: fmt.id,
                    category: fmt.category,
                    codec: fmt.codec,
                };
                self.base.streams.push(desc.clone());
                Some(desc)
            }
            EsCategory::Unknown | EsCategory::Data => None,
        }
    }

    fn open(&mut self) -> VlcResult<()> {
        if self.card.is_none() {
            self.card = Some(DeckLinkCard::default());
        }
        if self.output.is_none() {
            self.output = Some(DeckLinkOutput::default());
        }
        Ok(())
    }

    fn process(&mut self) -> VlcResult<()> {
        self.do_schedule()
    }

    fn configure_video(&mut self, fmt: &VideoFormat) -> VlcResult<()> {
        if fmt.width == 0 || fmt.height == 0 {
            return Err(VlcError::InvalidArg(
                "video dimensions must be non-zero".to_string(),
            ));
        }
        let num = fmt.frame_rate.num.max(1) as i64;
        let den = fmt.frame_rate.den.max(1) as i64;
        self.timescale = num;
        self.frameduration = den;
        self.base.video.configured_fmt = EsFormat {
            id: 0,
            category: EsCategory::Video,
            codec: fmt.chroma,
            video: Some(fmt.clone()),
            audio: None,
        };
        if let Some(output) = self.output.as_mut() {
            output.video_enabled = true;
        }
        Ok(())
    }

    fn configure_audio(&mut self, fmt: &AudioFormat) -> VlcResult<()> {
        if fmt.rate == 0 || fmt.channels == 0 {
            return Err(VlcError::InvalidArg(
                "audio rate and channels must be non-zero".to_string(),
            ));
        }
        self.base.audio.channels = fmt.channels.min(u8::MAX as u16) as u8;
        self.base.audio.configured = true;
        if let Some(output) = self.output.as_mut() {
            output.audio_enabled = true;
        }
        Ok(())
    }
}

impl DeckLinkVideoOutputCallback for DbmsdiOutput {
    fn query_interface(&self, _iid: &RefIid) -> HResult {
        E_NOINTERFACE
    }

    fn add_ref(&self) -> u32 {
        self.ref_count.fetch_add(1, Ordering::AcqRel) + 1
    }

    fn release(&self) -> u32 {
        let prev = self.ref_count.load(Ordering::Acquire);
        if prev == 0 {
            return 0;
        }
        self.ref_count.fetch_sub(1, Ordering::AcqRel) - 1
    }

    fn scheduled_frame_completed(
        &mut self,
        _frame: Option<&DeckLinkVideoFrame>,
        result: BmdOutputFrameCompletionResult,
    ) -> HResult {
        match result {
            BmdOutputFrameCompletionResult::Completed => {}
            BmdOutputFrameCompletionResult::DisplayedLate => {
                self.late_frames = self.late_frames.saturating_add(1);
            }
            BmdOutputFrameCompletionResult::Dropped => {
                self.dropped_frames = self.dropped_frames.saturating_add(1);
            }
            BmdOutputFrameCompletionResult::Flushed => {}
        }
        if let Some(output) = self.output.as_mut() {
            let _ = output.scheduled_video.pop_front();
            output.hardware_clock_ticks = output
                .hardware_clock_ticks
                .saturating_add(self.frameduration);
        }
        self.feeder.signal();
        S_OK
    }

    fn scheduled_playback_has_stopped(&mut self) -> HResult {
        self.running = false;
        if let Some(output) = self.output.as_mut() {
            output.playback_active = false;
        }
        self.feeder.signal();
        S_OK
    }
}

impl Drop for DbmsdiOutput {
    fn drop(&mut self) {
        self.feeder.cancel();
        self.feeder.join_thread();
        if let Some(output) = self.output.as_mut() {
            let _ = output.stop_scheduled_playback(self.lasttimestamp, self.timescale.max(1));
            output.disable_video_output();
            output.disable_audio_output();
        }
        self.output = None;
        self.card = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_and_constants_match_upstream() {
        assert!(DECKLINK_CARD_BUFFER > DECKLINK_PREROLL + DECKLINK_SCHED_OFFSET);
        let out = DbmsdiOutput::new("test-sdi");
        assert_eq!(out.timescale(), 0);
        assert_eq!(out.frameduration(), 0);
        assert_eq!(out.last_timestamp(), 0);
        assert!(!out.is_running());
        assert_eq!(out.stream_start_time(), VLC_TICK_INVALID);
        assert_eq!(out.clock_state(), DeckLinkClockState::new());
        assert!(out.is_drained());
    }

    #[test]
    fn configure_and_schedule_video_and_audio_frames() {
        let mut out = DbmsdiOutput::new("decklink");
        out.open().expect("open attaches default card/output");

        let vfmt = VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"UYVY"),
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            frame_rate: VlcRational::new(30_000, 1_001),
            sar: VlcRational::new(1, 1),
            progressive: true,
            top_field_first: false,
        };
        out.configure_video(&vfmt).expect("configure video");
        assert_eq!(out.timescale(), 30_000);
        assert_eq!(out.frameduration(), 1_001);

        let afmt = AudioFormat {
            format: VlcFourcc::from_bytes(*b"s16l"),
            rate: 48_000,
            channels: 2,
            bitspersample: 16,
        };
        out.configure_audio(&afmt).expect("configure audio");
        assert_eq!(out.base.audio.channels, 2);
        assert!(out.base.audio.configured);

        let added = out.add(&EsFormat {
            id: 1,
            category: EsCategory::Video,
            codec: vfmt.chroma,
            video: Some(vfmt),
            audio: None,
        });
        assert!(added.is_some());
        assert!(out
            .add(&EsFormat {
                id: 99,
                category: EsCategory::Data,
                codec: VlcFourcc::default(),
                video: None,
                audio: None,
            })
            .is_none());

        let pic = Picture {
            width: 1920,
            height: 1080,
            chroma: VlcFourcc::from_bytes(*b"UYVY"),
            pts: VLC_TICK_0,
            planes: vec![vec![0x80; 16]],
        };
        out.process_video(Some(&pic), None)
            .expect("process video queues frame");
        let mut a_frame = VlcFrame::new(vec![0; 1920]);
        a_frame.pts = VLC_TICK_0;
        a_frame.nb_samples = 480;
        out.process_audio(&a_frame)
            .expect("process audio queues samples");
        assert!(!out.is_drained());

        out.process().expect("do_schedule feeds video and audio");
        assert!(out.is_running());
        assert_eq!(out.last_timestamp(), 1_001);
        assert_eq!(
            out.output().unwrap().buffered_video_frame_count(),
            1
        );
        assert_eq!(
            out.output().unwrap().buffered_audio_sample_frame_count(),
            480
        );
    }

    #[test]
    fn callbacks_track_refcounts_completion_and_stop() {
        let mut out = DbmsdiOutput::new("cb-test");
        out.open().unwrap();
        out.configure_video(&VideoFormat {
            chroma: VlcFourcc::from_bytes(*b"v210"),
            width: 1280,
            height: 720,
            frame_rate: VlcRational::new(60, 1),
            ..Default::default()
        })
        .unwrap();
        out.push_video_frame(DeckLinkVideoFrame::new(
            1280,
            720,
            2560,
            VlcFourcc::from_bytes(*b"v210"),
        ));
        out.process().unwrap();

        assert_eq!(out.query_interface(&RefIid::default()), E_NOINTERFACE);
        assert_eq!(out.add_ref(), 2);
        assert_eq!(out.release(), 1);

        assert_eq!(
            out.scheduled_frame_completed(None, BmdOutputFrameCompletionResult::DisplayedLate),
            S_OK
        );
        assert_eq!(out.late_frames, 1);
        assert_eq!(out.output().unwrap().buffered_video_frame_count(), 0);

        assert_eq!(
            out.scheduled_frame_completed(None, BmdOutputFrameCompletionResult::Dropped),
            S_OK
        );
        assert_eq!(out.dropped_frames, 1);

        assert_eq!(out.scheduled_playback_has_stopped(), S_OK);
        assert!(!out.is_running());
        assert!(!out.output().unwrap().playback_active);
    }

    #[test]
    fn clock_drift_and_feeder_cancellation_behave_deterministically() {
        let mut clock = DeckLinkClockState::new();
        clock.update_drift(1_000_000, 0, 1_000);
        assert_eq!(clock.offset, 0);
        // System elapsed = 1_000_000 ticks (1s), hardware elapsed = 990 units at 1000Hz (0.99s)
        // Card clock is slower by 10ms => offset = +10_000 ticks.
        clock.update_drift(2_000_000, 990, 1_000);
        assert_eq!(clock.offset, 10_000);

        let feeder = FeederState::new();
        assert!(!feeder.is_canceled());
        feeder.signal();
        assert!(feeder.wait_for_signal(Duration::from_millis(1)));
        feeder.cancel();
        assert!(feeder.is_canceled());
        assert!(feeder.wait_for_signal(Duration::from_millis(1)));
    }
}
