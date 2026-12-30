//! Picture in Picture private controller API (`PIPViewController.h`).
//!
//! Pure-Rust port of upstream `videolan/vlc`
//! `modules/gui/macosx/private/PIPViewController.h`.
//!
//! Upstream provenance:
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Authors: Maxime Chapelet <umxprime at videolabs dot io>
//! - License: GNU General Public License as published by the Free Software
//!   Foundation; either version 2 of the License, or (at your option) any later
//!   version (GPL-2.0-or-later).

use std::sync::Weak;

use crate::prelude::*;

/// 2D point in AppKit screen/window coordinates (`NSPoint`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    /// Creates a new `NsPoint`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D dimensions in AppKit coordinate space (`NSSize`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    /// Creates a new `NsSize`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Returns `true` if both dimensions are finite and strictly positive.
    pub fn is_positive(self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }

    /// Returns the width-to-height aspect ratio, or `None` if `height <= 0` or non-finite.
    pub fn aspect_ratio(self) -> Option<f64> {
        if self.is_positive() {
            Some(self.width / self.height)
        } else {
            None
        }
    }
}

/// Rectangle in AppKit coordinate space (`NSRect`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    /// Creates a new `NsRect` from coordinates and dimensions.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }

    /// Returns `true` if the rectangle has finite coordinates and non-positive area.
    pub fn is_empty(self) -> bool {
        !self.origin.x.is_finite()
            || !self.origin.y.is_finite()
            || !self.size.is_positive()
    }
}

/// Minimal pure-Rust model of an AppKit window (`NSWindow`) referenced weakly as a
/// PiP replacement target.
#[derive(Debug, Clone, PartialEq)]
pub struct PipWindow {
    pub window_number: u64,
    pub title: String,
    pub frame: NsRect,
}

impl PipWindow {
    /// Creates a new window descriptor.
    pub fn new(window_number: u64, title: impl Into<String>, frame: NsRect) -> Self {
        Self {
            window_number,
            title: title.into(),
            frame,
        }
    }
}

/// Minimal pure-Rust model of an AppKit view controller (`NSViewController`)
/// presented inside a Picture-in-Picture container.
#[derive(Debug, Clone, PartialEq)]
pub struct NsViewController {
    pub identifier: String,
    pub title: String,
    pub preferred_content_size: NsSize,
}

impl NsViewController {
    /// Creates a new view controller descriptor.
    pub fn new(
        identifier: impl Into<String>,
        title: impl Into<String>,
        preferred_content_size: NsSize,
    ) -> Self {
        Self {
            identifier: identifier.into(),
            title: title.into(),
            preferred_content_size,
        }
    }
}

/// Picture-in-Picture content classification (`PIPContentType`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(isize)]
pub enum PipContentType {
    #[default]
    Unknown = 0,
    VideoOnDemand = 1,
}

/// AVFoundation playback time-control state (`AVPlayerTimeControlStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(isize)]
pub enum AvPlayerTimeControlStatus {
    #[default]
    Paused = 0,
    WaitingToPlayAtSpecifiedRate = 1,
    Playing = 2,
}

/// Immutable Picture-in-Picture playback state snapshot (`PIPPlaybackState`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PipPlaybackState {
    elapsed_time: f64,
    content_type: PipContentType,
    content_duration: f64,
    requires_linear_playback: bool,
    playback_rate: f64,
    time_control_status: AvPlayerTimeControlStatus,
}

impl Default for PipPlaybackState {
    fn default() -> Self {
        Self {
            elapsed_time: 0.0,
            content_type: PipContentType::Unknown,
            content_duration: 0.0,
            requires_linear_playback: false,
            playback_rate: 0.0,
            time_control_status: AvPlayerTimeControlStatus::Paused,
        }
    }
}

impl PipPlaybackState {
    /// Elapsed playback time in seconds (`elapsedTime`, `NSTimeInterval`).
    pub const fn elapsed_time(&self) -> f64 {
        self.elapsed_time
    }

    /// Elapsed playback time converted to a `VlcTick`, or `VLC_TICK_INVALID` if negative/non-finite.
    pub fn elapsed_tick(&self) -> VlcTick {
        seconds_to_vlc_tick(self.elapsed_time)
    }

    /// Content classification (`contentType`).
    pub const fn content_type(&self) -> PipContentType {
        self.content_type
    }

    /// Total content duration in seconds (`contentDuration`).
    pub const fn content_duration(&self) -> f64 {
        self.content_duration
    }

    /// Total content duration converted to a `VlcTick`, or `VLC_TICK_INVALID` if negative/non-finite.
    pub fn content_duration_tick(&self) -> VlcTick {
        seconds_to_vlc_tick(self.content_duration)
    }

    /// Whether linear playback is required without free seeking (`requiresLinearPlayback`).
    pub const fn requires_linear_playback(&self) -> bool {
        self.requires_linear_playback
    }

    /// Effective playback rate (`playbackRate`).
    pub const fn playback_rate(&self) -> f64 {
        self.playback_rate
    }

    /// Time-control status (`timeControlStatus`).
    pub const fn time_control_status(&self) -> AvPlayerTimeControlStatus {
        self.time_control_status
    }
}

/// Mutable Picture-in-Picture playback state passed into
/// `PipViewController::update_playback_state_using_block` (`PIPMutablePlaybackState`).
#[derive(Debug, Clone, PartialEq)]
pub struct PipMutablePlaybackState {
    pub content_type: PipContentType,
    pub content_duration: f64,
    pub requires_linear_playback: bool,
    elapsed_time: f64,
    playback_rate: f64,
    time_control_status: AvPlayerTimeControlStatus,
}

impl From<&PipPlaybackState> for PipMutablePlaybackState {
    fn from(state: &PipPlaybackState) -> Self {
        Self {
            content_type: state.content_type,
            content_duration: state.content_duration,
            requires_linear_playback: state.requires_linear_playback,
            elapsed_time: state.elapsed_time,
            playback_rate: state.playback_rate,
            time_control_status: state.time_control_status,
        }
    }
}

impl PipMutablePlaybackState {
    /// Sets playback rate, elapsed time (seconds), and time-control status
    /// (`setPlaybackRate:elapsedTime:timeControlStatus:`).
    pub fn set_playback_rate(
        &mut self,
        rate: f64,
        elapsed_time: f64,
        status: AvPlayerTimeControlStatus,
    ) {
        self.playback_rate = if rate.is_finite() { rate } else { 0.0 };
        self.elapsed_time = sanitize_non_negative_seconds(elapsed_time);
        self.time_control_status = status;
    }

    /// Convenience helper setting rate and elapsed time from a `VlcTick`.
    pub fn set_playback_rate_tick(
        &mut self,
        rate: f64,
        elapsed_tick: VlcTick,
        status: AvPlayerTimeControlStatus,
    ) {
        let elapsed_sec = vlc_tick_to_seconds(elapsed_tick);
        self.set_playback_rate(rate, elapsed_sec, status);
    }

    /// Current elapsed time in seconds.
    pub const fn elapsed_time(&self) -> f64 {
        self.elapsed_time
    }

    /// Current playback rate.
    pub const fn playback_rate(&self) -> f64 {
        self.playback_rate
    }

    /// Current time-control status.
    pub const fn time_control_status(&self) -> AvPlayerTimeControlStatus {
        self.time_control_status
    }

    fn commit(&self) -> PipPlaybackState {
        let duration = sanitize_non_negative_seconds(self.content_duration);
        let elapsed = if duration > 0.0 {
            self.elapsed_time.min(duration)
        } else {
            self.elapsed_time
        };
        PipPlaybackState {
            elapsed_time: elapsed,
            content_type: self.content_type,
            content_duration: duration,
            requires_linear_playback: self.requires_linear_playback,
            playback_rate: self.playback_rate,
            time_control_status: self.time_control_status,
        }
    }
}

/// Delegate protocol for Picture-in-Picture lifecycle and transport actions
/// (`@protocol PIPViewControllerDelegate`).
///
/// All methods mirror the `@optional` Objective-C protocol methods and provide
/// default no-op / permissive implementations.
pub trait PipViewControllerDelegate {
    /// Asks the delegate whether the PiP window should close (`pipShouldClose:`).
    fn pip_should_close(&self, _pip: &PipViewController) -> bool {
        true
    }

    /// Notifies the delegate that the PiP window is about to close (`pipWillClose:`).
    fn pip_will_close(&self, _pip: &PipViewController) {}

    /// Notifies the delegate that the PiP window finished closing (`pipDidClose:`).
    fn pip_did_close(&self, _pip: &PipViewController) {}

    /// Requests playback start/resume (`pipActionPlay:`).
    fn pip_action_play(&self, _pip: &PipViewController) {}

    /// Requests playback pause (`pipActionPause:`).
    fn pip_action_pause(&self, _pip: &PipViewController) {}

    /// Requests playback stop (`pipActionStop:`).
    fn pip_action_stop(&self, _pip: &PipViewController) {}

    /// Requests skipping by `interval` seconds (`pipAction:skipInterval:`).
    fn pip_action_skip_interval(&self, _pip: &PipViewController, _interval: f64) {}
}

/// Picture-in-Picture view controller (`@interface PIPViewController : NSViewController`).
pub struct PipViewController {
    /// Weak reference to the delegate (`delegate`).
    pub delegate: Option<Weak<dyn PipViewControllerDelegate>>,
    /// Weak reference to the replacement window (`replacementWindow`).
    pub replacement_window: Option<Weak<PipWindow>>,
    /// Replacement target rectangle in window coordinates (`replacementRect`).
    pub replacement_rect: NsRect,
    /// Whether playback is currently active (`playing`).
    pub playing: bool,
    /// Whether the user may resize the PiP window (`userCanResize`).
    pub user_can_resize: bool,
    /// Preferred PiP aspect ratio (`aspectRatio`).
    pub aspect_ratio: NsSize,
    playback_state: PipPlaybackState,
    presented_view_controller: Option<NsViewController>,
}

impl Default for PipViewController {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for PipViewController {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PipViewController")
            .field("has_delegate", &self.delegate.is_some())
            .field("has_replacement_window", &self.replacement_window.is_some())
            .field("replacement_rect", &self.replacement_rect)
            .field("playing", &self.playing)
            .field("user_can_resize", &self.user_can_resize)
            .field("aspect_ratio", &self.aspect_ratio)
            .field("playback_state", &self.playback_state)
            .field("presented_view_controller", &self.presented_view_controller)
            .finish()
    }
}

impl PipViewController {
    /// Creates a new `PipViewController` with default state (`user_can_resize = true`,
    /// 16:9 default aspect ratio).
    pub fn new() -> Self {
        Self {
            delegate: None,
            replacement_window: None,
            replacement_rect: NsRect::default(),
            playing: false,
            user_can_resize: true,
            aspect_ratio: NsSize::new(16.0, 9.0),
            playback_state: PipPlaybackState::default(),
            presented_view_controller: None,
        }
    }

    /// Read-only access to the current playback state (`playbackState`).
    pub const fn playback_state(&self) -> &PipPlaybackState {
        &self.playback_state
    }

    /// Returns the currently presented Picture-in-Picture child view controller, if any.
    pub const fn presented_view_controller(&self) -> Option<&NsViewController> {
        self.presented_view_controller.as_ref()
    }

    /// Returns `true` when a view controller is actively presented in PiP.
    pub const fn is_presenting(&self) -> bool {
        self.presented_view_controller.is_some()
    }

    /// Atomically updates `playbackState` through a scoped mutable state proxy
    /// (`updatePlaybackStateUsingBlock:`).
    pub fn update_playback_state_using_block<F>(&mut self, block: F)
    where
        F: FnOnce(&mut PipMutablePlaybackState),
    {
        let mut mutable = PipMutablePlaybackState::from(&self.playback_state);
        block(&mut mutable);
        self.playback_state = mutable.commit();
        self.playing = matches!(
            self.playback_state.time_control_status,
            AvPlayerTimeControlStatus::Playing
        );
    }

    /// Presents `view_controller` in Picture-in-Picture mode
    /// (`presentViewControllerAsPictureInPicture:`).
    pub fn present_view_controller_as_picture_in_picture(
        &mut self,
        view_controller: NsViewController,
    ) -> VlcResult<()> {
        if view_controller.identifier.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "PIPViewController requires a non-empty view controller identifier".into(),
            ));
        }
        if !self.aspect_ratio.is_positive() {
            return Err(VlcError::InvalidArg(
                "PIPViewController aspect_ratio must have positive finite dimensions".into(),
            ));
        }
        self.presented_view_controller = Some(view_controller);
        Ok(())
    }

    /// Attempts to close the Picture-in-Picture presentation, consulting the delegate
    /// lifecycle callbacks (`pipShouldClose:` -> `pipWillClose:` -> `pipDidClose:`).
    ///
    /// Returns `true` if the PiP session closed, or `false` if the delegate vetoed it
    /// or no session was active.
    pub fn close_picture_in_picture(&mut self) -> bool {
        if self.presented_view_controller.is_none() {
            return false;
        }
        let delegate = self.delegate.as_ref().and_then(Weak::upgrade);
        if let Some(ref d) = delegate
            && !d.pip_should_close(self)
        {
            return false;
        }
        if let Some(ref d) = delegate {
            d.pip_will_close(self);
        }
        self.presented_view_controller = None;
        self.playing = false;
        if let Some(ref d) = delegate {
            d.pip_did_close(self);
        }
        true
    }

    /// Forwards a PiP play action to the delegate (`pipActionPlay:`).
    pub fn dispatch_action_play(&mut self) {
        self.playing = true;
        if let Some(d) = self.delegate.as_ref().and_then(Weak::upgrade) {
            d.pip_action_play(self);
        }
    }

    /// Forwards a PiP pause action to the delegate (`pipActionPause:`).
    pub fn dispatch_action_pause(&mut self) {
        self.playing = false;
        if let Some(d) = self.delegate.as_ref().and_then(Weak::upgrade) {
            d.pip_action_pause(self);
        }
    }

    /// Forwards a PiP stop action to the delegate (`pipActionStop:`).
    pub fn dispatch_action_stop(&mut self) {
        self.playing = false;
        if let Some(d) = self.delegate.as_ref().and_then(Weak::upgrade) {
            d.pip_action_stop(self);
        }
    }

    /// Forwards a PiP skip action (in seconds) to the delegate (`pipAction:skipInterval:`).
    pub fn dispatch_action_skip_interval(&self, interval: f64) {
        if !interval.is_finite() {
            return;
        }
        if let Some(d) = self.delegate.as_ref().and_then(Weak::upgrade) {
            d.pip_action_skip_interval(self, interval);
        }
    }
}

/// Converts seconds (`NSTimeInterval`) to `VlcTick`, returning `VLC_TICK_INVALID`
/// when negative or non-finite.
fn seconds_to_vlc_tick(seconds: f64) -> VlcTick {
    if !seconds.is_finite() || seconds < 0.0 {
        return VLC_TICK_INVALID;
    }
    let ticks = (seconds * CLOCK_FREQ as f64).round();
    if ticks >= i64::MAX as f64 {
        i64::MAX
    } else {
        ticks as i64
    }
}

/// Converts `VlcTick` to seconds (`NSTimeInterval`).
fn vlc_tick_to_seconds(tick: VlcTick) -> f64 {
    if tick <= VLC_TICK_INVALID {
        0.0
    } else {
        tick as f64 / CLOCK_FREQ as f64
    }
}

fn sanitize_non_negative_seconds(value: f64) -> f64 {
    if value.is_finite() && value >= 0.0 {
        value
    } else {
        0.0
    }
}

/// Upstream Objective-C symbol aliases for source compatibility.
pub type PIPViewController = PipViewController;
pub type PIPPlaybackState = PipPlaybackState;
pub type PIPMutablePlaybackState = PipMutablePlaybackState;
pub type PIPContentType = PipContentType;
pub type NSRect = NsRect;
pub type NSPoint = NsPoint;
pub type NSSize = NsSize;
pub type NSWindow = PipWindow;
pub type NSViewController = NsViewController;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct RecordingDelegate {
        allow_close: bool,
        events: Mutex<Vec<String>>,
    }

    impl PipViewControllerDelegate for RecordingDelegate {
        fn pip_should_close(&self, _pip: &PipViewController) -> bool {
            self.events
                .lock()
                .expect("lock poisoned")
                .push("should_close".to_string());
            self.allow_close
        }

        fn pip_will_close(&self, _pip: &PipViewController) {
            self.events
                .lock()
                .expect("lock poisoned")
                .push("will_close".to_string());
        }

        fn pip_did_close(&self, _pip: &PipViewController) {
            self.events
                .lock()
                .expect("lock poisoned")
                .push("did_close".to_string());
        }

        fn pip_action_play(&self, _pip: &PipViewController) {
            self.events
                .lock()
                .expect("lock poisoned")
                .push("play".to_string());
        }

        fn pip_action_pause(&self, _pip: &PipViewController) {
            self.events
                .lock()
                .expect("lock poisoned")
                .push("pause".to_string());
        }

        fn pip_action_stop(&self, _pip: &PipViewController) {
            self.events
                .lock()
                .expect("lock poisoned")
                .push("stop".to_string());
        }

        fn pip_action_skip_interval(&self, _pip: &PipViewController, interval: f64) {
            self.events
                .lock()
                .expect("lock poisoned")
                .push(format!("skip:{interval:.1}"));
        }
    }

    #[test]
    fn update_playback_state_block_commits_and_syncs_playing_flag() {
        let mut pip = PipViewController::new();
        assert!(!pip.playing);
        assert_eq!(pip.playback_state().elapsed_time(), 0.0);

        pip.update_playback_state_using_block(|state| {
            state.content_type = PipContentType::VideoOnDemand;
            state.content_duration = 120.0;
            state.requires_linear_playback = false;
            state.set_playback_rate(1.5, 42.5, AvPlayerTimeControlStatus::Playing);
        });

        assert!(pip.playing);
        assert_eq!(
            pip.playback_state().content_type(),
            PipContentType::VideoOnDemand
        );
        assert_eq!(pip.playback_state().content_duration(), 120.0);
        assert_eq!(pip.playback_state().elapsed_time(), 42.5);
        assert_eq!(pip.playback_state().elapsed_tick(), 42_500_000);
        assert_eq!(pip.playback_state().playback_rate(), 1.5);
        assert_eq!(
            pip.playback_state().time_control_status(),
            AvPlayerTimeControlStatus::Playing
        );

        // Elapsed time clamps to duration and non-finite inputs sanitize to 0.
        pip.update_playback_state_using_block(|state| {
            state.set_playback_rate(f64::NAN, 999.0, AvPlayerTimeControlStatus::Paused);
        });
        assert!(!pip.playing);
        assert_eq!(pip.playback_state().playback_rate(), 0.0);
        assert_eq!(pip.playback_state().elapsed_time(), 120.0);
        assert_eq!(pip.playback_state().content_duration_tick(), 120_000_000);

        pip.update_playback_state_using_block(|state| {
            state.set_playback_rate_tick(
                1.0,
                vlc_tick_from_ms(15_500),
                AvPlayerTimeControlStatus::WaitingToPlayAtSpecifiedRate,
            );
        });
        assert!(!pip.playing);
        assert_eq!(pip.playback_state().elapsed_time(), 15.5);
        assert_eq!(pip.playback_state().elapsed_tick(), 15_500_000);
    }

    #[test]
    fn present_validates_inputs_and_delegate_lifecycle_controls_close() {
        let mut pip = PipViewController::new();
        let invalid_vc = NsViewController::new("  ", "Empty", NsSize::new(640.0, 360.0));
        assert!(pip
            .present_view_controller_as_picture_in_picture(invalid_vc)
            .is_err());

        let vc = NsViewController::new("vlc.pip.video", "VLC PiP", NsSize::new(640.0, 360.0));
        pip.present_view_controller_as_picture_in_picture(vc)
            .expect("valid view controller should present");
        assert!(pip.is_presenting());

        let veto_delegate = Arc::new(RecordingDelegate {
            allow_close: false,
            events: Mutex::new(Vec::new()),
        });
        let veto_dyn: Arc<dyn PipViewControllerDelegate> = veto_delegate.clone();
        pip.delegate = Some(Arc::downgrade(&veto_dyn));
        assert!(!pip.close_picture_in_picture());
        assert!(pip.is_presenting());
        assert_eq!(
            *veto_delegate.events.lock().expect("lock poisoned"),
            vec!["should_close"]
        );

        let allow_delegate = Arc::new(RecordingDelegate {
            allow_close: true,
            events: Mutex::new(Vec::new()),
        });
        let allow_dyn: Arc<dyn PipViewControllerDelegate> = allow_delegate.clone();
        pip.delegate = Some(Arc::downgrade(&allow_dyn));
        assert!(pip.close_picture_in_picture());
        assert!(!pip.is_presenting());
        assert_eq!(
            *allow_delegate.events.lock().expect("lock poisoned"),
            vec!["should_close", "will_close", "did_close"]
        );
    }

    #[test]
    fn transport_actions_and_geometry_helpers_behave_deterministically() {
        let mut pip = PipViewController::new();
        let delegate = Arc::new(RecordingDelegate {
            allow_close: true,
            events: Mutex::new(Vec::new()),
        });
        let delegate_dyn: Arc<dyn PipViewControllerDelegate> = delegate.clone();
        pip.delegate = Some(Arc::downgrade(&delegate_dyn));

        let win = Arc::new(PipWindow::new(42, "Player", NsRect::new(0.0, 0.0, 1280.0, 720.0)));
        pip.replacement_window = Some(Arc::downgrade(&win));
        pip.replacement_rect = NsRect::new(10.0, 20.0, 320.0, 180.0);
        assert!(!pip.replacement_rect.is_empty());
        assert_eq!(pip.aspect_ratio.aspect_ratio(), Some(16.0 / 9.0));

        pip.dispatch_action_play();
        assert!(pip.playing);
        pip.dispatch_action_skip_interval(15.0);
        pip.dispatch_action_skip_interval(f64::NAN);
        pip.dispatch_action_pause();
        assert!(!pip.playing);
        pip.dispatch_action_stop();
        assert!(!pip.playing);

        assert_eq!(
            *delegate.events.lock().expect("lock poisoned"),
            vec!["play", "skip:15.0", "pause", "stop"]
        );
    }
}
