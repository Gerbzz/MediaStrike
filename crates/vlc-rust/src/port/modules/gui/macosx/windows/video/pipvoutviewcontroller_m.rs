//! Pure-Rust port of `modules/gui/macosx/windows/video/PIPVoutViewController.m`
//! (and `PIPVoutViewController.h`) from `videolan/vlc`.
//!
//! Copyright (C) 2024 VLC authors and VideoLAN
//!
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!          Maxime Chapelet <umxprime at videolabs dot io>
//!
//! Upstream provenance: GPL-2.0-or-later (compatible with MediaStrike's
//! LGPL-2.1-or-later / GPL-2.0-or-later VLC port).
//!
//! Bridges VLC player state notifications and video output view layout updates
//! to macOS Picture-in-Picture (`PIPViewController`) playback state and
//! one-shot bounds-change callbacks.

use std::cell::RefCell;
use std::fmt;
use std::rc::{Rc, Weak};

use crate::prelude::*;

/// Clock drift tolerance (in seconds) before resynchronizing PiP playback time
/// during active playback (`PIPTimeTolerance` in `PIPVoutViewController.m`).
pub const PIP_TIME_TOLERANCE: f64 = 0.1;

/// Notification name posted when the VLC player state changes.
pub const VLC_PLAYER_STATE_CHANGED: &str = "VLCPlayerStateChanged";
/// Notification name posted when the VLC player buffer fill changes.
pub const VLC_PLAYER_BUFFER_CHANGED: &str = "VLCPlayerBufferChanged";
/// Notification name posted when player capabilities (e.g. seekable) change.
pub const VLC_PLAYER_CAPABILITIES_CHANGED: &str = "VLCPlayerCapabilitiesChanged";
/// Notification name posted when the current media length changes.
pub const VLC_PLAYER_LENGTH_CHANGED: &str = "VLCPlayerLengthChanged";
/// Notification name posted when the playback rate changes.
pub const VLC_PLAYER_RATE_CHANGED: &str = "VLCPlayerRateChanged";
/// Notification name posted when playback time or position changes.
pub const VLC_PLAYER_TIME_AND_POSITION_CHANGED: &str = "VLCPlayerTimeAndPositionChanged";

/// Notification names observed by `PIPVoutViewController` on `NSNotificationCenter`.
pub const OBSERVED_NOTIFICATIONS: [&str; 6] = [
    VLC_PLAYER_STATE_CHANGED,
    VLC_PLAYER_BUFFER_CHANGED,
    VLC_PLAYER_CAPABILITIES_CHANGED,
    VLC_PLAYER_LENGTH_CHANGED,
    VLC_PLAYER_RATE_CHANGED,
    VLC_PLAYER_TIME_AND_POSITION_CHANGED,
];

/// Converts a `VlcTick` into floating-point seconds (`secf_from_vlc_tick`).
#[inline]
pub fn secf_from_vlc_tick(tick: VlcTick) -> f64 {
    tick as f64 / CLOCK_FREQ as f64
}

/// Playback states mirrored from `enum vlc_player_state` in `vlc_player.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    #[default]
    Stopped = 0,
    Started = 1,
    Playing = 2,
    Paused = 3,
    Stopping = 4,
}

/// Picture-in-Picture content classification (`PIPContentType` in `PIPPlaybackState.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PipContentType {
    #[default]
    Unknown = 0,
    VideoOnDemand = 1,
}

/// AVFoundation player time control status (`AVPlayerTimeControlStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvPlayerTimeControlStatus {
    #[default]
    Paused = 0,
    WaitingToPlayAtSpecifiedRate = 1,
    Playing = 2,
}

/// Pure-Rust representation of AppKit's `NSRect` (`CGRect`) for view bounds tracking.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PipRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl PipRect {
    /// Equivalent to AppKit's `NSZeroRect`.
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };

    /// Creates a new rectangle with origin `(x, y)` and size `(width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Mirrors `NSIsEmptyRect`: returns `true` when width or height is non-positive
    /// or non-finite.
    pub fn is_empty(&self) -> bool {
        !self.width.is_finite()
            || !self.height.is_finite()
            || self.width <= 0.0
            || self.height <= 0.0
    }
}

/// Pure-Rust representation of `PIPMutablePlaybackState` (`PIPMutablePlaybackState.h`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PipMutablePlaybackState {
    pub content_type: PipContentType,
    pub content_duration: f64,
    pub requires_linear_playback: bool,
    pub playback_rate: f64,
    pub elapsed_time: f64,
    pub time_control_status: AvPlayerTimeControlStatus,
}

impl PipMutablePlaybackState {
    /// Mirrors `-[PIPMutablePlaybackState setPlaybackRate:elapsedTime:timeControlStatus:]`.
    pub fn set_playback_rate(
        &mut self,
        rate: f64,
        elapsed_time: f64,
        time_control_status: AvPlayerTimeControlStatus,
    ) {
        self.playback_rate = rate;
        self.elapsed_time = elapsed_time;
        self.time_control_status = time_control_status;
    }
}

/// Pure-Rust representation of `PIPViewController` (`private/PIPViewController.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct PipViewController {
    /// Legacy boolean playing flag used when `updatePlaybackStateUsingBlock:` is unavailable.
    pub playing: bool,
    /// Current Picture-in-Picture playback state (`playbackState`).
    pub playback_state: PipMutablePlaybackState,
    /// Whether the runtime `PIPViewController` responds to `playbackState`.
    pub supports_playback_state: bool,
    /// Whether the runtime `PIPViewController` responds to `updatePlaybackStateUsingBlock:`.
    pub supports_update_playback_state_using_block: bool,
}

impl Default for PipViewController {
    fn default() -> Self {
        Self::new()
    }
}

impl PipViewController {
    /// Creates a `PipViewController` supporting the modern `PIPPlaybackState` APIs.
    pub fn new() -> Self {
        Self {
            playing: false,
            playback_state: PipMutablePlaybackState::default(),
            supports_playback_state: true,
            supports_update_playback_state_using_block: true,
        }
    }

    /// Creates a `PipViewController` modeling older macOS versions that only expose `playing`.
    pub fn legacy() -> Self {
        Self {
            playing: false,
            playback_state: PipMutablePlaybackState::default(),
            supports_playback_state: false,
            supports_update_playback_state_using_block: false,
        }
    }

    /// Mirrors `-[PIPViewController updatePlaybackStateUsingBlock:]`.
    pub fn update_playback_state_using_block<F>(&mut self, block: F)
    where
        F: FnOnce(&mut PipMutablePlaybackState),
    {
        if self.supports_update_playback_state_using_block {
            block(&mut self.playback_state);
        }
    }
}

/// Snapshot of `VLCPlayerController` properties consumed by `PIPVoutViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlayerSnapshot {
    pub player_state: VlcPlayerState,
    pub length: VlcTick,
    pub time: VlcTick,
    pub buffer_fill: f64,
    pub playback_rate: f64,
    pub seekable: bool,
}

impl Default for VlcPlayerSnapshot {
    fn default() -> Self {
        Self {
            player_state: VlcPlayerState::Stopped,
            length: 0,
            time: 0,
            buffer_fill: 1.0,
            playback_rate: 1.0,
            seekable: false,
        }
    }
}

/// Pure-Rust representation of an `NSView` attached to `PIPVoutViewController`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PipVoutView {
    pub bounds: PipRect,
    pub has_superview: bool,
    pub constraints_applied_to_fill_superview: bool,
}

impl PipVoutView {
    /// Creates a new view with the given bounds and superview attachment state.
    pub fn new(bounds: PipRect, has_superview: bool) -> Self {
        Self {
            bounds,
            has_superview,
            constraints_applied_to_fill_superview: false,
        }
    }

    /// Mirrors `-[NSView(VLCAdditions) applyConstraintsToFillSuperview]`.
    pub fn apply_constraints_to_fill_superview(&mut self) {
        if self.has_superview {
            self.constraints_applied_to_fill_superview = true;
        }
    }
}

/// Pure-Rust port of `PIPVoutViewController` (`NSViewController`).
pub struct PipVoutViewController {
    pip_view_controller: Weak<RefCell<PipViewController>>,
    previous_bounds: PipRect,
    view: Option<PipVoutView>,
    observed_notifications: Vec<&'static str>,
    bounds_change_handler: Option<Box<dyn FnOnce()>>,
    pending_bounds_dispatches: usize,
}

impl fmt::Debug for PipVoutViewController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PipVoutViewController")
            .field("has_pip_view_controller", &self.pip_view_controller.strong_count())
            .field("previous_bounds", &self.previous_bounds)
            .field("view", &self.view)
            .field("observed_notifications", &self.observed_notifications)
            .field("has_bounds_change_handler", &self.bounds_change_handler.is_some())
            .field("pending_bounds_dispatches", &self.pending_bounds_dispatches)
            .finish()
    }
}

impl PipVoutViewController {
    /// Mirrors `-[PIPVoutViewController initWithPIPViewController:playerController:]`.
    ///
    /// Retains a weak reference to `pip_view_controller`, registers for the six
    /// `VLCPlayer*` notifications, and immediately synchronizes the PiP playback state.
    pub fn new(
        pip_view_controller: &Rc<RefCell<PipViewController>>,
        player_controller: &VlcPlayerSnapshot,
    ) -> Self {
        let controller = Self {
            pip_view_controller: Rc::downgrade(pip_view_controller),
            previous_bounds: PipRect::ZERO,
            view: None,
            observed_notifications: OBSERVED_NOTIFICATIONS.to_vec(),
            bounds_change_handler: None,
            pending_bounds_dispatches: 0,
        };
        controller.update_playback_state_for_player(player_controller);
        controller
    }

    /// Returns the list of player notification names registered on initialization.
    pub fn observed_notifications(&self) -> &[&'static str] {
        &self.observed_notifications
    }

    /// Returns the last non-empty bounds observed during `view_did_layout`.
    pub fn previous_bounds(&self) -> PipRect {
        self.previous_bounds
    }

    /// Returns a shared reference to the attached view, if any.
    pub fn view(&self) -> Option<&PipVoutView> {
        self.view.as_ref()
    }

    /// Returns a mutable reference to the attached view, if any.
    pub fn view_mut(&mut self) -> Option<&mut PipVoutView> {
        self.view.as_mut()
    }

    /// Sets the one-shot callback invoked on the main queue after bounds change (`boundsChangeHandler`).
    pub fn set_bounds_change_handler<F>(&mut self, handler: Option<F>)
    where
        F: FnOnce() + 'static,
    {
        self.bounds_change_handler = handler.map(|f| Box::new(f) as Box<dyn FnOnce()>);
    }

    /// Returns `true` if a one-shot `bounds_change_handler` is currently registered.
    pub fn has_bounds_change_handler(&self) -> bool {
        self.bounds_change_handler.is_some()
    }

    /// Returns the number of queued main-queue bounds-change notifications waiting to run.
    pub fn pending_bounds_dispatches(&self) -> usize {
        self.pending_bounds_dispatches
    }

    /// Mirrors `-[PIPVoutViewController playerChanged:]`.
    ///
    /// For `VLCPlayerTimeAndPositionChanged`, suppresses redundant updates during
    /// active playback when PiP's internal clock is within `PIP_TIME_TOLERANCE`
    /// of `player.time`, while keeping paused seeks frame-accurate.
    pub fn player_changed(&self, notification_name: &str, player: &VlcPlayerSnapshot) {
        if notification_name == VLC_PLAYER_TIME_AND_POSITION_CHANGED {
            let Some(pip_rc) = self.pip_view_controller.upgrade() else {
                return;
            };
            let pip = pip_rc.borrow();
            if player.length <= 0 || !pip.supports_playback_state {
                return;
            }

            // PiP advances its own clock during playback. Keep paused seeks frame-accurate.
            let drift = pip.playback_state.elapsed_time - secf_from_vlc_tick(player.time);
            if player.player_state == VlcPlayerState::Playing && drift.abs() < PIP_TIME_TOLERANCE {
                return;
            }
        }
        self.update_playback_state_for_player(player);
    }

    /// Mirrors `-[PIPVoutViewController updatePlaybackStateForPlayer:]`.
    pub fn update_playback_state_for_player(&self, player: &VlcPlayerSnapshot) {
        let Some(pip_rc) = self.pip_view_controller.upgrade() else {
            return;
        };
        let mut pip = pip_rc.borrow_mut();

        let playing = player.player_state == VlcPlayerState::Playing;
        if !pip.supports_update_playback_state_using_block {
            pip.playing = playing;
            return;
        }

        let status = if playing {
            if player.buffer_fill < 1.0 {
                AvPlayerTimeControlStatus::WaitingToPlayAtSpecifiedRate
            } else {
                AvPlayerTimeControlStatus::Playing
            }
        } else {
            AvPlayerTimeControlStatus::Paused
        };

        let has_duration = player.length > 0;
        pip.update_playback_state_using_block(|state| {
            state.content_type = if has_duration {
                PipContentType::VideoOnDemand
            } else {
                PipContentType::Unknown
            };
            state.content_duration = if has_duration {
                secf_from_vlc_tick(player.length)
            } else {
                0.0
            };
            state.requires_linear_playback = !player.seekable;
            state.set_playback_rate(
                player.playback_rate,
                secf_from_vlc_tick(player.time),
                status,
            );
        });
    }

    /// Mirrors `-[PIPVoutViewController setView:]`, resetting `_previousBounds` to `NSZeroRect`.
    pub fn set_view(&mut self, view: Option<PipVoutView>) {
        self.view = view;
        self.previous_bounds = PipRect::ZERO;
    }

    /// Mirrors `-[PIPVoutViewController viewWillAppear]`.
    pub fn view_will_appear(&mut self) {
        if let Some(view) = self.view.as_mut()
            && view.has_superview
        {
            view.apply_constraints_to_fill_superview();
        }
    }

    /// Mirrors `-[PIPVoutViewController viewDidLayout]`.
    ///
    /// When the view's bounds are non-empty and differ from `_previousBounds`,
    /// updates `_previousBounds` and enqueues a main-queue dispatch to invoke and
    /// clear `boundsChangeHandler`.
    pub fn view_did_layout(&mut self) {
        let Some(view) = self.view.as_ref() else {
            return;
        };
        let current_bounds = view.bounds;
        if !current_bounds.is_empty() && current_bounds != self.previous_bounds {
            self.previous_bounds = current_bounds;
            self.pending_bounds_dispatches += 1;
        }
    }

    /// Executes any queued main-queue bounds-change dispatches created by `view_did_layout`.
    ///
    /// Returns the number of times a registered `bounds_change_handler` was actually invoked.
    pub fn drain_main_queue(&mut self) -> usize {
        let mut invoked = 0;
        while self.pending_bounds_dispatches > 0 {
            self.pending_bounds_dispatches -= 1;
            if let Some(handler) = self.bounds_change_handler.take() {
                handler();
                invoked += 1;
            }
        }
        invoked
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn initializes_observers_and_syncs_vod_and_live_states() {
        let pip = Rc::new(RefCell::new(PipViewController::new()));
        let vod_player = VlcPlayerSnapshot {
            player_state: VlcPlayerState::Playing,
            length: vlc_tick_from_sec(120),
            time: vlc_tick_from_ms(12_500),
            buffer_fill: 0.5,
            playback_rate: 1.5,
            seekable: true,
        };

        let controller = PipVoutViewController::new(&pip, &vod_player);
        assert_eq!(controller.observed_notifications(), &OBSERVED_NOTIFICATIONS);

        {
            let state = &pip.borrow().playback_state;
            assert_eq!(state.content_type, PipContentType::VideoOnDemand);
            assert!((state.content_duration - 120.0).abs() < 1e-9);
            assert!(!state.requires_linear_playback);
            assert!((state.playback_rate - 1.5).abs() < 1e-9);
            assert!((state.elapsed_time - 12.5).abs() < 1e-9);
            assert_eq!(
                state.time_control_status,
                AvPlayerTimeControlStatus::WaitingToPlayAtSpecifiedRate
            );
        }

        let live_player = VlcPlayerSnapshot {
            player_state: VlcPlayerState::Playing,
            length: 0,
            time: vlc_tick_from_sec(5),
            buffer_fill: 1.0,
            playback_rate: 1.0,
            seekable: false,
        };
        controller.player_changed(VLC_PLAYER_LENGTH_CHANGED, &live_player);

        let state = &pip.borrow().playback_state;
        assert_eq!(state.content_type, PipContentType::Unknown);
        assert_eq!(state.content_duration, 0.0);
        assert!(state.requires_linear_playback);
        assert_eq!(state.time_control_status, AvPlayerTimeControlStatus::Playing);
    }

    #[test]
    fn time_and_position_respects_drift_tolerance_while_playing_and_seeks_while_paused() {
        let pip = Rc::new(RefCell::new(PipViewController::new()));
        let mut player = VlcPlayerSnapshot {
            player_state: VlcPlayerState::Playing,
            length: vlc_tick_from_sec(60),
            time: vlc_tick_from_sec(10),
            buffer_fill: 1.0,
            playback_rate: 1.0,
            seekable: true,
        };
        let controller = PipVoutViewController::new(&pip, &player);

        // Within PIP_TIME_TOLERANCE (50ms < 0.1s) while playing: update is suppressed.
        player.time = vlc_tick_from_ms(10_050);
        controller.player_changed(VLC_PLAYER_TIME_AND_POSITION_CHANGED, &player);
        assert!((pip.borrow().playback_state.elapsed_time - 10.0).abs() < 1e-9);

        // Exceeds PIP_TIME_TOLERANCE (250ms >= 0.1s) while playing: resynchronizes.
        player.time = vlc_tick_from_ms(10_250);
        controller.player_changed(VLC_PLAYER_TIME_AND_POSITION_CHANGED, &player);
        assert!((pip.borrow().playback_state.elapsed_time - 10.25).abs() < 1e-9);

        // Paused seek within tolerance still updates to remain frame-accurate.
        player.player_state = VlcPlayerState::Paused;
        controller.player_changed(VLC_PLAYER_STATE_CHANGED, &player);
        player.time = vlc_tick_from_ms(10_280);
        controller.player_changed(VLC_PLAYER_TIME_AND_POSITION_CHANGED, &player);
        assert!((pip.borrow().playback_state.elapsed_time - 10.28).abs() < 1e-9);
        assert_eq!(
            pip.borrow().playback_state.time_control_status,
            AvPlayerTimeControlStatus::Paused
        );
    }

    #[test]
    fn falls_back_to_legacy_playing_property_and_handles_weak_release() {
        let pip = Rc::new(RefCell::new(PipViewController::legacy()));
        let mut player = VlcPlayerSnapshot {
            player_state: VlcPlayerState::Playing,
            length: vlc_tick_from_sec(30),
            time: vlc_tick_from_sec(1),
            buffer_fill: 1.0,
            playback_rate: 1.0,
            seekable: true,
        };
        let controller = PipVoutViewController::new(&pip, &player);
        assert!(pip.borrow().playing);

        player.player_state = VlcPlayerState::Paused;
        controller.player_changed(VLC_PLAYER_STATE_CHANGED, &player);
        assert!(!pip.borrow().playing);

        // Dropping the PiP controller mirrors a released __weak reference cleanly.
        drop(pip);
        player.player_state = VlcPlayerState::Playing;
        controller.player_changed(VLC_PLAYER_TIME_AND_POSITION_CHANGED, &player);
        controller.update_playback_state_for_player(&player);
    }

    #[test]
    fn view_lifecycle_applies_constraints_and_fires_one_shot_bounds_handler() {
        let pip = Rc::new(RefCell::new(PipViewController::new()));
        let player = VlcPlayerSnapshot::default();
        let mut controller = PipVoutViewController::new(&pip, &player);

        let calls = Rc::new(Cell::new(0usize));
        let calls_clone = Rc::clone(&calls);
        controller.set_bounds_change_handler(Some(move || {
            calls_clone.set(calls_clone.get() + 1);
        }));

        controller.set_view(Some(PipVoutView::new(PipRect::ZERO, true)));
        controller.view_will_appear();
        assert!(
            controller
                .view()
                .expect("view should be attached")
                .constraints_applied_to_fill_superview
        );

        // Empty bounds do not enqueue a bounds-change callback.
        controller.view_did_layout();
        assert_eq!(controller.pending_bounds_dispatches(), 0);

        // Non-empty bounds change queues and runs the one-shot handler once.
        controller.view_mut().unwrap().bounds = PipRect::new(0.0, 0.0, 640.0, 360.0);
        controller.view_did_layout();
        // Repeating layout with identical bounds does not re-queue.
        controller.view_did_layout();
        assert_eq!(controller.pending_bounds_dispatches(), 1);

        assert_eq!(controller.drain_main_queue(), 1);
        assert_eq!(calls.get(), 1);
        assert!(!controller.has_bounds_change_handler());
        assert_eq!(controller.previous_bounds(), PipRect::new(0.0, 0.0, 640.0, 360.0));

        // Resetting view clears previous_bounds back to ZERO.
        controller.set_view(Some(PipVoutView::new(PipRect::new(0.0, 0.0, 640.0, 360.0), false)));
        assert_eq!(controller.previous_bounds(), PipRect::ZERO);
        controller.view_did_layout();
        assert_eq!(controller.pending_bounds_dispatches(), 1);
        assert_eq!(controller.drain_main_queue(), 0);
    }
}
