//! Pure-Rust port of `videolan/vlc` `modules/video_output/apple/VLCPictureInPictureController.m`.
//!
//! Original C/Objective-C file:
//! `modules/video_output/apple/VLCPictureInPictureController.m`
//! Copyright (C) 2024 VLC authors and VideoLAN
//! Author: Maxime Chapelet <umxprime at videolabs dot io>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later).

use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Module description string matching `set_description(N_(...))`.
pub const MODULE_DESCRIPTION: &str = "Picture in picture controller for Apple systems";
/// Module capability string matching `set_capability("pictureinpicture", 100)`.
pub const MODULE_CAPABILITY: &str = "pictureinpicture";
/// Module capability priority score matching `set_capability("pictureinpicture", 100)`.
pub const MODULE_SCORE: i32 = 100;
/// KVO key path observed on `AVPictureInPictureController`.
pub const KVO_PIP_POSSIBLE_KEY: &str = "isPictureInPicturePossible";
/// Timescale used for `CMTimeMakeWithSeconds(..., 1000000)` (`CLOCK_FREQ`).
pub const CM_TIME_MICROSECOND_TIMESCALE: i32 = CLOCK_FREQ as i32;

/// Minimum OS availability versions required by `@available(macOS 12.0, iOS 15.0, tvos 15.0, *)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ApplePlatform {
    Ios { major: u32, minor: u32 },
    Tvos { major: u32, minor: u32 },
    MacOs { major: u32, minor: u32 },
}

impl ApplePlatform {
    /// Returns `true` when the runtime platform satisfies
    /// `API_AVAILABLE(ios(15.0), tvos(15.0), macosx(12.0))`.
    pub const fn is_pip_api_available(self) -> bool {
        match self {
            Self::Ios { major, .. } => major >= 15,
            Self::Tvos { major, .. } => major >= 15,
            Self::MacOs { major, .. } => major >= 12,
        }
    }

    /// Returns `true` on iOS targets where `canStartPictureInPictureAutomaticallyFromInline`
    /// is configured (`#if TARGET_OS_IOS`).
    pub const fn is_ios(self) -> bool {
        matches!(self, Self::Ios { .. })
    }
}

impl Default for ApplePlatform {
    fn default() -> Self {
        Self::MacOs { major: 12, minor: 0 }
    }
}

/// Video render dimensions (`CMVideoDimensions`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CmVideoDimensions {
    pub width: i32,
    pub height: i32,
}

/// Media time value (`CMTime`) supporting finite microsecond-scaled timestamps and +/- infinity.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum CmTime {
    Finite { value: i64, timescale: i32 },
    PositiveInfinity,
    NegativeInfinity,
    Invalid,
}

impl CmTime {
    /// Mirrors `CMTimeMakeWithSeconds(seconds, preferredTimescale)`.
    pub fn with_seconds(seconds: f64, timescale: i32) -> Self {
        if seconds.is_nan() || timescale <= 0 {
            return Self::Invalid;
        }
        if seconds.is_infinite() {
            return if seconds.is_sign_positive() {
                Self::PositiveInfinity
            } else {
                Self::NegativeInfinity
            };
        }
        let scaled = seconds * f64::from(timescale);
        let value = if scaled >= i64::MAX as f64 {
            i64::MAX
        } else if scaled <= i64::MIN as f64 {
            i64::MIN
        } else {
            scaled.round() as i64
        };
        Self::Finite { value, timescale }
    }

    /// Mirrors `CMTimeGetSeconds(time)`.
    pub fn seconds(self) -> f64 {
        match self {
            Self::Finite { value, timescale } => {
                if timescale == 0 {
                    f64::NAN
                } else {
                    (value as f64) / f64::from(timescale)
                }
            }
            Self::PositiveInfinity => f64::INFINITY,
            Self::NegativeInfinity => f64::NEG_INFINITY,
            Self::Invalid => f64::NAN,
        }
    }
}

/// Media playback time range (`CMTimeRange`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct CmTimeRange {
    pub start: CmTime,
    pub duration: CmTime,
}

impl CmTimeRange {
    /// Live / unknown-duration range: `CMTimeRangeMake(kCMTimeNegativeInfinity, kCMTimePositiveInfinity)`.
    pub const LIVE: Self = Self {
        start: CmTime::NegativeInfinity,
        duration: CmTime::PositiveInfinity,
    };

    pub const fn new(start: CmTime, duration: CmTime) -> Self {
        Self { start, duration }
    }
}

/// Completion callback passed to `seek_by` (`dispatch_block_t`).
pub type SeekCompletion = Box<dyn FnOnce() + Send>;

/// Event handler notified when Picture-in-Picture starts or stops
/// (`void (^stateChangeEventHandler)(BOOL isStarted)`).
pub type StateChangeEventHandler = Arc<dyn Fn(bool) + Send + Sync>;

/// Display state callback (`struct pip_controller_display_callbacks::state_changed`).
pub type DisplayStateChangedCallback = Arc<dyn Fn(bool) + Send + Sync>;

/// Pure-Rust representation of `struct pip_controller_display_callbacks` + `display_opaque`.
#[derive(Clone)]
pub struct PipDisplayCallbacks {
    pub state_changed: DisplayStateChangedCallback,
}

/// Protocol `VLCPictureInPictureMediaControlling` (`VLCDrawable.h`).
pub trait PipMediaControlling: Send + Sync {
    fn play(&self);
    fn pause(&self);
    fn seek_by(&self, offset_ms: i64, completion: SeekCompletion);
    fn media_length(&self) -> VlcTick;
    fn media_time(&self) -> VlcTick;
    fn is_media_seekable(&self) -> bool;
    fn is_media_playing(&self) -> bool;
}

/// Protocol `VLCPictureInPictureDrawable` (`VLCDrawable.h`).
pub trait PipDrawable: Send + Sync {
    fn media_controller(&self) -> Arc<dyn PipMediaControlling>;
    fn picture_in_picture_ready(&self, controller: Arc<VlcPictureInPictureController>);

    /// Optional selector `canStartPictureInPictureAutomaticallyFromInline`.
    /// Returning `None` models an unimplemented selector (defaults to `true` on iOS).
    fn can_start_picture_in_picture_automatically_from_inline(&self) -> Option<bool> {
        None
    }
}

/// Protocol `VLCPictureInPictureWindowControlling` (`VLCDrawable.h`).
pub trait PipWindowControlling: Send + Sync {
    fn set_state_change_event_handler(&self, handler: Option<StateChangeEventHandler>);
    fn start_picture_in_picture(&self);
    fn stop_picture_in_picture(&self);
    fn invalidate_playback_state(&self);
}

/// Display layer handle passed to `SetDisplayLayer` (`AVSampleBufferDisplayLayer`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DisplayLayer {
    pub id: u64,
    pub label: String,
}

impl DisplayLayer {
    pub fn new(id: u64, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// Log severity emitted by `msg_Err`, `msg_Warn`, and `msg_Dbg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PipLogLevel {
    Debug,
    Warn,
    Error,
}

/// Structured log entry recorded by the controller.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PipLogEntry {
    pub level: PipLogLevel,
    pub message: String,
}

/// Pure-Rust model of `AVPictureInPictureController` state and configuration.
#[derive(Debug, Clone)]
pub struct AvPictureInPictureState {
    pub content_source: Option<DisplayLayer>,
    pub requires_linear_playback: bool,
    pub can_start_automatically_from_inline: bool,
    pub is_picture_in_picture_active: bool,
    pub is_picture_in_picture_possible: bool,
    pub observing_pip_possible: bool,
    pub invalidate_playback_count: u64,
    pub delegate_attached: bool,
}

impl AvPictureInPictureState {
    fn new(layer: DisplayLayer, requires_linear_playback: bool) -> Self {
        Self {
            content_source: Some(layer),
            requires_linear_playback,
            can_start_automatically_from_inline: false,
            is_picture_in_picture_active: false,
            is_picture_in_picture_possible: false,
            observing_pip_possible: false,
            invalidate_playback_count: 0,
            delegate_attached: true,
        }
    }
}

/// Rust function-table mirror of `struct pip_controller_media_callbacks`.
#[derive(Clone)]
pub struct PipControllerMediaCallbacks {
    pub play: fn(&dyn PipMediaControlling),
    pub pause: fn(&dyn PipMediaControlling),
    pub seek_by: fn(VlcTick, SeekCompletion, &dyn PipMediaControlling),
    pub media_length: fn(&dyn PipMediaControlling) -> VlcTick,
    pub media_time: fn(&dyn PipMediaControlling) -> VlcTick,
    pub is_media_seekable: fn(&dyn PipMediaControlling) -> bool,
    pub is_media_playing: fn(&dyn PipMediaControlling) -> bool,
}

/// Default callback table matching `PipControllerMedia*` static functions.
pub const DEFAULT_MEDIA_CALLBACKS: PipControllerMediaCallbacks = PipControllerMediaCallbacks {
    play: pip_controller_media_play,
    pause: pip_controller_media_pause,
    seek_by: pip_controller_media_seek_by,
    media_length: pip_controller_media_get_length,
    media_time: pip_controller_media_get_time,
    is_media_seekable: pip_controller_media_is_seekable,
    is_media_playing: pip_controller_media_is_playing,
};

fn pip_controller_media_play(media_controller: &dyn PipMediaControlling) {
    media_controller.play();
}

fn pip_controller_media_pause(media_controller: &dyn PipMediaControlling) {
    media_controller.pause();
}

fn pip_controller_media_seek_by(
    time: VlcTick,
    completion: SeekCompletion,
    media_controller: &dyn PipMediaControlling,
) {
    media_controller.seek_by(time, completion);
}

fn pip_controller_media_get_length(media_controller: &dyn PipMediaControlling) -> VlcTick {
    media_controller.media_length()
}

fn pip_controller_media_get_time(media_controller: &dyn PipMediaControlling) -> VlcTick {
    media_controller.media_time()
}

fn pip_controller_media_is_seekable(media_controller: &dyn PipMediaControlling) -> bool {
    media_controller.is_media_seekable()
}

fn pip_controller_media_is_playing(media_controller: &dyn PipMediaControlling) -> bool {
    media_controller.is_media_playing()
}

/// Operations table mirror of `struct pip_controller_operations`.
#[derive(Copy, Clone)]
pub struct PipControllerOperations {
    pub set_display_layer: fn(&mut PipController, DisplayLayer) -> VlcResult<()>,
    pub close: fn(&mut PipController) -> VlcResult<()>,
}

/// Default operations table matching `OpenController`'s `static const struct pip_controller_operations ops`.
pub const DEFAULT_PIP_OPERATIONS: PipControllerOperations = PipControllerOperations {
    set_display_layer,
    close: close_controller,
};

/// Pure-Rust representation of `pip_controller_t`.
pub struct PipController {
    pub platform: ApplePlatform,
    pub pip_supported: bool,
    pub drawable: Option<Arc<dyn PipDrawable>>,
    pub sys: Option<Arc<VlcPictureInPictureController>>,
    pub ops: Option<PipControllerOperations>,
    pub media_cbs: Option<PipControllerMediaCallbacks>,
    pub display_cbs: Option<PipDisplayCallbacks>,
    pub logs: Arc<Mutex<Vec<PipLogEntry>>>,
}

impl PipController {
    pub fn new(platform: ApplePlatform, drawable: Option<Arc<dyn PipDrawable>>) -> Self {
        Self {
            platform,
            pip_supported: true,
            drawable,
            sys: None,
            ops: None,
            media_cbs: None,
            display_cbs: None,
            logs: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn with_display_callbacks(mut self, display_cbs: PipDisplayCallbacks) -> Self {
        self.display_cbs = Some(display_cbs);
        self
    }

    pub fn with_pip_supported(mut self, supported: bool) -> Self {
        self.pip_supported = supported;
        self
    }

    pub fn logs(&self) -> Vec<PipLogEntry> {
        self.logs
            .lock()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }
}

/// Pure-Rust port of `@interface VLCPictureInPictureController`.
pub struct VlcPictureInPictureController {
    platform: ApplePlatform,
    pip_supported: bool,
    drawable: Arc<dyn PipDrawable>,
    media_cbs: PipControllerMediaCallbacks,
    display_callbacks: Mutex<Option<PipDisplayCallbacks>>,
    av_pip_controller: Mutex<Option<AvPictureInPictureState>>,
    state_change_event_handler: Mutex<Option<StateChangeEventHandler>>,
    logs: Arc<Mutex<Vec<PipLogEntry>>>,
}

impl VlcPictureInPictureController {
    /// Mirrors `-[VLCPictureInPictureController initWithPipController:]`.
    pub fn from_pip_controller(pip_controller: &PipController) -> VlcResult<Arc<Self>> {
        if !pip_controller.platform.is_pip_api_available() {
            return Err(VlcError::Unsupported(
                "Picture in Picture requires macOS 12.0, iOS 15.0, or tvOS 15.0".to_string(),
            ));
        }

        let drawable = pip_controller.drawable.clone().ok_or_else(|| {
            VlcError::Generic("missing drawable-nsobject conforming to PipDrawable".to_string())
        })?;

        let media_cbs = pip_controller
            .media_cbs
            .clone()
            .unwrap_or(DEFAULT_MEDIA_CALLBACKS);

        Ok(Arc::new(Self {
            platform: pip_controller.platform,
            pip_supported: pip_controller.pip_supported,
            drawable,
            media_cbs,
            display_callbacks: Mutex::new(pip_controller.display_cbs.clone()),
            av_pip_controller: Mutex::new(None),
            state_change_event_handler: Mutex::new(None),
            logs: Arc::clone(&pip_controller.logs),
        }))
    }

    fn record_log(&self, level: PipLogLevel, message: impl Into<String>) {
        if let Ok(mut logs) = self.logs.lock() {
            logs.push(PipLogEntry {
                level,
                message: message.into(),
            });
        }
    }

    /// Mirrors `-[VLCPictureInPictureController notifyDisplayStateChanged:]`.
    pub fn notify_display_state_changed(&self, is_active: bool) {
        let cb = self
            .display_callbacks
            .lock()
            .ok()
            .and_then(|guard| guard.as_ref().map(|c| Arc::clone(&c.state_changed)));
        if let Some(state_changed) = cb {
            state_changed(is_active);
        }
    }

    /// Mirrors `-[VLCPictureInPictureController prepare:]`.
    pub fn prepare(self: &Arc<Self>, layer: DisplayLayer) -> VlcResult<()> {
        if !self.pip_supported {
            self.record_log(PipLogLevel::Error, "Picture In Picture isn't supported");
            return Err(VlcError::Unsupported(
                "Picture In Picture isn't supported".to_string(),
            ));
        }

        let media_controller = self.drawable.media_controller();
        let is_media_seekable = (self.media_cbs.is_media_seekable)(media_controller.as_ref());

        let mut state = AvPictureInPictureState::new(layer, !is_media_seekable);
        if self.platform.is_ios() {
            state.can_start_automatically_from_inline = self
                .drawable
                .can_start_picture_in_picture_automatically_from_inline()
                .unwrap_or(true);
        }
        state.observing_pip_possible = true;

        {
            let mut guard = self.av_pip_controller.lock().map_err(|_| {
                VlcError::Generic("avPipController mutex poisoned".to_string())
            })?;
            *guard = Some(state);
        }

        // Initial KVO observation notification (`NSKeyValueObservingOptionInitial`).
        self.observe_pip_possible_change(false);

        self.drawable.picture_in_picture_ready(Arc::clone(self));
        Ok(())
    }

    /// Mirrors `-[VLCPictureInPictureController observeValueForKeyPath:ofObject:change:context:]`
    /// for `"isPictureInPicturePossible"`.
    pub fn observe_pip_possible_change(&self, is_possible: bool) {
        let is_observing = self
            .av_pip_controller
            .lock()
            .ok()
            .and_then(|mut guard| {
                guard.as_mut().map(|state| {
                    state.is_picture_in_picture_possible = is_possible;
                    state.observing_pip_possible
                })
            })
            .unwrap_or(false);

        if is_observing {
            self.record_log(
                PipLogLevel::Debug,
                format!(
                    "{KVO_PIP_POSSIBLE_KEY}:{}",
                    if is_possible { 1 } else { 0 }
                ),
            );
        }
    }

    /// Mirrors `-[VLCPictureInPictureController close]`.
    pub fn close(&self) {
        if let Ok(mut display_guard) = self.display_callbacks.lock() {
            *display_guard = None;
        }

        let was_pip_active = if let Ok(mut av_guard) = self.av_pip_controller.lock() {
            let was_active = av_guard
                .as_ref()
                .is_some_and(|state| state.is_picture_in_picture_active);
            if let Some(state) = av_guard.as_mut() {
                state.content_source = None;
                state.observing_pip_possible = false;
                state.is_picture_in_picture_active = false;
            }
            *av_guard = None;
            was_active
        } else {
            false
        };

        if was_pip_active {
            let handler = self
                .state_change_event_handler
                .lock()
                .ok()
                .and_then(|guard| guard.clone());
            if let Some(cb) = handler {
                cb(false);
            }
        }
    }

    /// Returns a snapshot of the underlying `AVPictureInPictureController` state, if prepared.
    pub fn av_state(&self) -> Option<AvPictureInPictureState> {
        self.av_pip_controller
            .lock()
            .ok()
            .and_then(|guard| guard.clone())
    }

    /// Mirrors `pictureInPictureController:didTransitionToRenderSize:`.
    pub fn did_transition_to_render_size(&self, new_render_size: CmVideoDimensions) {
        let _ = new_render_size;
    }

    /// Mirrors `pictureInPictureController:setPlaying:`.
    pub fn set_playing(&self, playing: bool) {
        let media_controller = self.drawable.media_controller();
        let is_playing = (self.media_cbs.is_media_playing)(media_controller.as_ref());
        if is_playing && !playing {
            (self.media_cbs.pause)(media_controller.as_ref());
        }
        if !is_playing && playing {
            (self.media_cbs.play)(media_controller.as_ref());
        }
    }

    /// Mirrors `pictureInPictureController:skipByInterval:completionHandler:`.
    pub fn skip_by_interval(&self, skip_interval: CmTime, completion: SeekCompletion) {
        let time_sec = skip_interval.seconds();
        let offset_ms = if time_sec.is_finite() {
            (time_sec * 1e3) as i64
        } else {
            0
        };
        let media_controller = self.drawable.media_controller();
        (self.media_cbs.seek_by)(offset_ms, completion, media_controller.as_ref());
    }

    /// Mirrors `pictureInPictureControllerIsPlaybackPaused:`.
    pub fn is_playback_paused(&self) -> bool {
        let media_controller = self.drawable.media_controller();
        !(self.media_cbs.is_media_playing)(media_controller.as_ref())
    }

    /// Mirrors `pictureInPictureControllerTimeRangeForPlayback:` using an explicit
    /// `CACurrentMediaTime()` timestamp (in seconds) for deterministic evaluation.
    pub fn time_range_for_playback_at(&self, ca_now_seconds: f64) -> CmTimeRange {
        let media_controller = self.drawable.media_controller();
        let length = (self.media_cbs.media_length)(media_controller.as_ref());
        if length == VLC_TICK_INVALID {
            return CmTimeRange::LIVE;
        }

        let time = (self.media_cbs.media_time)(media_controller.as_ref());
        let time_sec = (time as f64) * 1e-3;
        let start = ca_now_seconds - time_sec;
        let duration = (length as f64) * 1e-3;

        CmTimeRange::new(
            CmTime::with_seconds(start, CM_TIME_MICROSECOND_TIMESCALE),
            CmTime::with_seconds(duration, CM_TIME_MICROSECOND_TIMESCALE),
        )
    }

    /// Mirrors `pictureInPictureControllerTimeRangeForPlayback:` using current system seconds.
    pub fn time_range_for_playback(&self) -> CmTimeRange {
        let ca_now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        self.time_range_for_playback_at(ca_now)
    }

    /// Mirrors `pictureInPictureControllerShouldProhibitBackgroundAudioPlayback:`.
    pub fn should_prohibit_background_audio_playback(&self) -> bool {
        false
    }

    /// Mirrors `pictureInPictureControllerWillStartPictureInPicture:`.
    pub fn will_start_picture_in_picture(&self) {
        self.invalidate_playback_state();
        self.notify_display_state_changed(true);
    }

    /// Mirrors `pictureInPictureControllerDidStartPictureInPicture:`.
    pub fn did_start_picture_in_picture(&self) {
        if let Ok(mut guard) = self.av_pip_controller.lock() {
            if let Some(state) = guard.as_mut() {
                state.is_picture_in_picture_active = true;
            }
        }
        let handler = self
            .state_change_event_handler
            .lock()
            .ok()
            .and_then(|guard| guard.clone());
        if let Some(cb) = handler {
            cb(true);
        }
    }

    /// Mirrors `pictureInPictureControllerDidStopPictureInPicture:`.
    pub fn did_stop_picture_in_picture(&self) {
        if let Ok(mut guard) = self.av_pip_controller.lock() {
            if let Some(state) = guard.as_mut() {
                state.is_picture_in_picture_active = false;
            }
        }
        self.notify_display_state_changed(false);

        let handler = self
            .state_change_event_handler
            .lock()
            .ok()
            .and_then(|guard| guard.clone());
        if let Some(cb) = handler {
            cb(false);
        }
    }

    /// Mirrors `pictureInPictureController:failedToStartPictureInPictureWithError:`.
    pub fn failed_to_start_picture_in_picture(&self, error_description: &str) {
        if let Ok(mut guard) = self.av_pip_controller.lock() {
            if let Some(state) = guard.as_mut() {
                state.is_picture_in_picture_active = false;
            }
        }
        self.notify_display_state_changed(false);
        self.record_log(
            PipLogLevel::Warn,
            format!("Picture in picture failed to start: {error_description}"),
        );
    }
}

impl PipWindowControlling for VlcPictureInPictureController {
    fn set_state_change_event_handler(&self, handler: Option<StateChangeEventHandler>) {
        if let Ok(mut guard) = self.state_change_event_handler.lock() {
            *guard = handler;
        }
    }

    fn start_picture_in_picture(&self) {
        if let Ok(mut guard) = self.av_pip_controller.lock() {
            if let Some(state) = guard.as_mut() {
                state.is_picture_in_picture_active = true;
            }
        }
    }

    fn stop_picture_in_picture(&self) {
        if let Ok(mut guard) = self.av_pip_controller.lock() {
            if let Some(state) = guard.as_mut() {
                state.is_picture_in_picture_active = false;
            }
        }
    }

    fn invalidate_playback_state(&self) {
        if let Ok(mut guard) = self.av_pip_controller.lock() {
            if let Some(state) = guard.as_mut() {
                state.invalidate_playback_count = state.invalidate_playback_count.saturating_add(1);
            }
        }
    }
}

/// Mirrors `SetDisplayLayer(pip_controller_t *pipcontroller, void *layer)`.
pub fn set_display_layer(pip_controller: &mut PipController, layer: DisplayLayer) -> VlcResult<()> {
    if !pip_controller.platform.is_pip_api_available() {
        return Ok(());
    }
    let sys = pip_controller.sys.as_ref().ok_or_else(|| {
        VlcError::Generic("PictureInPictureController is not initialized".to_string())
    })?;
    sys.prepare(layer)
}

/// Mirrors `CloseController(pip_controller_t *pipcontroller)`.
pub fn close_controller(pip_controller: &mut PipController) -> VlcResult<()> {
    if pip_controller.platform.is_pip_api_available() {
        if let Some(sys) = pip_controller.sys.take() {
            sys.close();
        }
    }
    Ok(())
}

/// Mirrors `OpenController(pip_controller_t *pipcontroller)`.
pub fn open_controller(pip_controller: &mut PipController) -> VlcResult<()> {
    pip_controller.ops = Some(DEFAULT_PIP_OPERATIONS);
    pip_controller.media_cbs = Some(DEFAULT_MEDIA_CALLBACKS);

    let sys = VlcPictureInPictureController::from_pip_controller(pip_controller)?;
    pip_controller.sys = Some(sys);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};

    struct MockMedia {
        playing: AtomicBool,
        seekable: bool,
        length_ms: AtomicI64,
        time_ms: AtomicI64,
        play_calls: AtomicUsize,
        pause_calls: AtomicUsize,
        last_seek_offset: AtomicI64,
        seek_completions: AtomicUsize,
    }

    impl MockMedia {
        fn new(seekable: bool, length_ms: i64, time_ms: i64) -> Self {
            Self {
                playing: AtomicBool::new(false),
                seekable,
                length_ms: AtomicI64::new(length_ms),
                time_ms: AtomicI64::new(time_ms),
                play_calls: AtomicUsize::new(0),
                pause_calls: AtomicUsize::new(0),
                last_seek_offset: AtomicI64::new(0),
                seek_completions: AtomicUsize::new(0),
            }
        }
    }

    impl PipMediaControlling for MockMedia {
        fn play(&self) {
            self.play_calls.fetch_add(1, Ordering::SeqCst);
            self.playing.store(true, Ordering::SeqCst);
        }

        fn pause(&self) {
            self.pause_calls.fetch_add(1, Ordering::SeqCst);
            self.playing.store(false, Ordering::SeqCst);
        }

        fn seek_by(&self, offset_ms: i64, completion: SeekCompletion) {
            self.last_seek_offset.store(offset_ms, Ordering::SeqCst);
            self.seek_completions.fetch_add(1, Ordering::SeqCst);
            completion();
        }

        fn media_length(&self) -> VlcTick {
            self.length_ms.load(Ordering::SeqCst)
        }

        fn media_time(&self) -> VlcTick {
            self.time_ms.load(Ordering::SeqCst)
        }

        fn is_media_seekable(&self) -> bool {
            self.seekable
        }

        fn is_media_playing(&self) -> bool {
            self.playing.load(Ordering::SeqCst)
        }
    }

    struct MockDrawable {
        media: Arc<MockMedia>,
        inline_auto: Option<bool>,
        ready_controller: Mutex<Option<Arc<VlcPictureInPictureController>>>,
    }

    impl MockDrawable {
        fn new(media: Arc<MockMedia>, inline_auto: Option<bool>) -> Self {
            Self {
                media,
                inline_auto,
                ready_controller: Mutex::new(None),
            }
        }
    }

    impl PipDrawable for MockDrawable {
        fn media_controller(&self) -> Arc<dyn PipMediaControlling> {
            Arc::clone(&self.media) as Arc<dyn PipMediaControlling>
        }

        fn picture_in_picture_ready(&self, controller: Arc<VlcPictureInPictureController>) {
            if let Ok(mut guard) = self.ready_controller.lock() {
                *guard = Some(controller);
            }
        }

        fn can_start_picture_in_picture_automatically_from_inline(&self) -> Option<bool> {
            self.inline_auto
        }
    }

    #[test]
    fn open_controller_validates_availability_and_drawable() {
        assert_eq!(MODULE_CAPABILITY, "pictureinpicture");
        assert_eq!(MODULE_SCORE, 100);

        let media = Arc::new(MockMedia::new(true, 10_000, 0));
        let drawable: Arc<dyn PipDrawable> = Arc::new(MockDrawable::new(media, None));

        let mut unsupported_os = PipController::new(
            ApplePlatform::Ios {
                major: 14,
                minor: 8,
            },
            Some(Arc::clone(&drawable)),
        );
        assert!(matches!(
            open_controller(&mut unsupported_os),
            Err(VlcError::Unsupported(_))
        ));

        let mut missing_drawable =
            PipController::new(ApplePlatform::MacOs { major: 12, minor: 0 }, None);
        assert!(matches!(
            open_controller(&mut missing_drawable),
            Err(VlcError::Generic(_))
        ));

        let mut valid = PipController::new(
            ApplePlatform::Ios {
                major: 15,
                minor: 0,
            },
            Some(drawable),
        );
        open_controller(&mut valid).expect("supported OS + drawable must succeed");
        assert!(valid.ops.is_some());
        assert!(valid.media_cbs.is_some());
        assert!(valid.sys.is_some());
    }

    #[test]
    fn prepare_configures_av_state_ios_inline_and_kvo_logs() {
        let media = Arc::new(MockMedia::new(false, 5_000, 1_000));
        let drawable = Arc::new(MockDrawable::new(media, None));
        let mut pip = PipController::new(
            ApplePlatform::Ios {
                major: 16,
                minor: 0,
            },
            Some(Arc::clone(&drawable) as Arc<dyn PipDrawable>),
        );
        open_controller(&mut pip).unwrap();

        set_display_layer(&mut pip, DisplayLayer::new(42, "sample-layer")).unwrap();
        let sys = pip.sys.as_ref().unwrap();
        let state = sys.av_state().unwrap();
        assert!(state.requires_linear_playback);
        assert!(state.can_start_automatically_from_inline);
        assert!(state.observing_pip_possible);
        assert!(drawable.ready_controller.lock().unwrap().is_some());

        sys.observe_pip_possible_change(true);
        let logs = pip.logs();
        assert!(logs.iter().any(|l| l.message == "isPictureInPicturePossible:0"));
        assert!(logs.iter().any(|l| l.message == "isPictureInPicturePossible:1"));

        let mut unsupported_hw = PipController::new(
            ApplePlatform::MacOs { major: 13, minor: 0 },
            Some(drawable as Arc<dyn PipDrawable>),
        )
        .with_pip_supported(false);
        open_controller(&mut unsupported_hw).unwrap();
        assert!(matches!(
            set_display_layer(&mut unsupported_hw, DisplayLayer::new(1, "layer")),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn playback_delegate_controls_play_pause_and_skip() {
        let media = Arc::new(MockMedia::new(true, 60_000, 15_000));
        let drawable = Arc::new(MockDrawable::new(Arc::clone(&media), Some(false)));
        let mut pip = PipController::new(
            ApplePlatform::Ios {
                major: 15,
                minor: 0,
            },
            Some(drawable as Arc<dyn PipDrawable>),
        );
        open_controller(&mut pip).unwrap();
        set_display_layer(&mut pip, DisplayLayer::new(7, "main")).unwrap();

        let sys = pip.sys.as_ref().unwrap();
        assert!(!sys.av_state().unwrap().can_start_automatically_from_inline);
        assert!(sys.is_playback_paused());
        assert!(!sys.should_prohibit_background_audio_playback());

        // Calling pause while already paused should not invoke pause().
        sys.set_playing(false);
        assert_eq!(media.pause_calls.load(Ordering::SeqCst), 0);

        // Transition paused -> playing.
        sys.set_playing(true);
        assert_eq!(media.play_calls.load(Ordering::SeqCst), 1);
        assert!(!sys.is_playback_paused());

        // Redundant play while playing should not invoke play() again.
        sys.set_playing(true);
        assert_eq!(media.play_calls.load(Ordering::SeqCst), 1);

        let completed = Arc::new(AtomicBool::new(false));
        let completed_flag = Arc::clone(&completed);
        sys.skip_by_interval(
            CmTime::with_seconds(12.5, 1_000),
            Box::new(move || completed_flag.store(true, Ordering::SeqCst)),
        );
        assert_eq!(media.last_seek_offset.load(Ordering::SeqCst), 12_500);
        assert_eq!(media.seek_completions.load(Ordering::SeqCst), 1);
        assert!(completed.load(Ordering::SeqCst));
    }

    #[test]
    fn time_range_for_playback_handles_live_and_finite_streams() {
        let media = Arc::new(MockMedia::new(true, VLC_TICK_INVALID, 0));
        let drawable = Arc::new(MockDrawable::new(Arc::clone(&media), None));
        let mut pip = PipController::new(
            ApplePlatform::MacOs { major: 12, minor: 0 },
            Some(drawable as Arc<dyn PipDrawable>),
        );
        open_controller(&mut pip).unwrap();
        let sys = pip.sys.as_ref().unwrap();

        assert_eq!(sys.time_range_for_playback_at(100.0), CmTimeRange::LIVE);

        media.length_ms.store(120_000, Ordering::SeqCst);
        media.time_ms.store(30_500, Ordering::SeqCst);
        let range = sys.time_range_for_playback_at(100.0);
        assert!((range.start.seconds() - 69.5).abs() < 1e-6);
        assert!((range.duration.seconds() - 120.0).abs() < 1e-6);
    }

    #[test]
    fn delegate_notifications_and_close_lifecycle() {
        let media = Arc::new(MockMedia::new(true, 10_000, 1_000));
        let drawable = Arc::new(MockDrawable::new(media, None));

        let display_events = Arc::new(Mutex::new(Vec::<bool>::new()));
        let display_events_ref = Arc::clone(&display_events);
        let handler_events = Arc::new(Mutex::new(Vec::<bool>::new()));
        let handler_events_ref = Arc::clone(&handler_events);

        let mut pip = PipController::new(
            ApplePlatform::Tvos {
                major: 15,
                minor: 0,
            },
            Some(drawable as Arc<dyn PipDrawable>),
        )
        .with_display_callbacks(PipDisplayCallbacks {
            state_changed: Arc::new(move |active| {
                display_events_ref.lock().unwrap().push(active);
            }),
        });

        open_controller(&mut pip).unwrap();
        set_display_layer(&mut pip, DisplayLayer::new(9, "tv")).unwrap();

        let sys = Arc::clone(pip.sys.as_ref().unwrap());
        sys.set_state_change_event_handler(Some(Arc::new(move |started| {
            handler_events_ref.lock().unwrap().push(started);
        })));

        sys.will_start_picture_in_picture();
        assert_eq!(sys.av_state().unwrap().invalidate_playback_count, 1);
        sys.did_start_picture_in_picture();
        sys.did_stop_picture_in_picture();
        sys.failed_to_start_picture_in_picture("timeout");
        assert!(pip
            .logs()
            .iter()
            .any(|l| l.level == PipLogLevel::Warn && l.message.contains("timeout")));

        // Mark active, then close -> close must emit state_change_event_handler(false)
        // and clear display callbacks so subsequent notifications are dropped.
        sys.did_start_picture_in_picture();
        close_controller(&mut pip).unwrap();

        sys.notify_display_state_changed(true);
        assert_eq!(&*display_events.lock().unwrap(), &[true, false, false]);
        assert_eq!(&*handler_events.lock().unwrap(), &[true, false, true, false]);
    }
}
