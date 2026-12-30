//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/private/PIPViewControllerDelegate.h`.
//!
//! Upstream source: `modules/gui/macosx/private/PIPViewControllerDelegate.h`
//! Copyright (C) 2024 VLC authors and VideoLAN
//! Authors: Maxime Chapelet <umxprime at videolabs dot io>
//! License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//! compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later licensing.

use crate::prelude::*;

/// Pure-Rust equivalent of Foundation's `NSTimeInterval` (duration in seconds).
pub type NsTimeInterval = f64;

/// Converts an `NsTimeInterval` (seconds) into a VLC microsecond tick (`VlcTick`).
///
/// Matches VLC's `vlc_tick_from_sec(interval)` usage in macOS PiP skip callbacks
/// while safely handling `NaN` (returns `VLC_TICK_INVALID`) and saturating on
/// infinities or out-of-range values.
pub fn vlc_tick_from_time_interval(interval: NsTimeInterval) -> VlcTick {
    if interval.is_nan() {
        return VLC_TICK_INVALID;
    }
    (interval * (CLOCK_FREQ as f64)) as VlcTick
}

/// Pure-Rust representation of an AppKit `NSRect` used for PiP return geometry.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PipRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl PipRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }
}

/// Pure-Rust representation of an AppKit `NSSize` used for PiP aspect ratios.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct PipSize {
    pub width: f64,
    pub height: f64,
}

impl PipSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Lifecycle state of a Picture-in-Picture controller session.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PipLifecycleState {
    #[default]
    Idle,
    Presented,
    Closing,
    Closed,
}

/// Forward-declared pure-Rust counterpart of `@class PIPViewController`.
///
/// Captures the mutable controller properties inspected or updated by
/// `PipViewControllerDelegate` callbacks (such as `replacement_window_id` and
/// `replacement_rect` in `pip_will_close`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PipViewController {
    pub playing: bool,
    pub user_can_resize: bool,
    pub aspect_ratio: PipSize,
    pub replacement_window_id: Option<u64>,
    pub replacement_rect: PipRect,
    pub lifecycle_state: PipLifecycleState,
}

impl PipViewController {
    /// Creates a new idle `PipViewController` handle.
    pub fn new() -> Self {
        Self::default()
    }

    /// Marks the controller as actively presented in Picture-in-Picture mode.
    pub fn present(&mut self) {
        self.lifecycle_state = PipLifecycleState::Presented;
    }

    /// Executes the standard PiP close sequence against `delegate`:
    /// `pip_should_close` -> (`pip_will_close` -> `pip_did_close`).
    ///
    /// Returns `true` if the close proceeded or `false` if the delegate vetoed it.
    pub fn request_close(&mut self, delegate: &mut dyn PipViewControllerDelegate) -> bool {
        if !delegate.pip_should_close(self) {
            return false;
        }
        self.lifecycle_state = PipLifecycleState::Closing;
        delegate.pip_will_close(self);
        self.playing = false;
        self.lifecycle_state = PipLifecycleState::Closed;
        delegate.pip_did_close(self);
        true
    }

    /// Dispatches a PiP play action (`pipActionPlay:`) to `delegate`.
    pub fn dispatch_play(&mut self, delegate: &mut dyn PipViewControllerDelegate) {
        self.playing = true;
        delegate.pip_action_play(self);
    }

    /// Dispatches a PiP pause action (`pipActionPause:`) to `delegate`.
    pub fn dispatch_pause(&mut self, delegate: &mut dyn PipViewControllerDelegate) {
        self.playing = false;
        delegate.pip_action_pause(self);
    }

    /// Dispatches a PiP stop action (`pipActionStop:`) to `delegate`.
    pub fn dispatch_stop(&mut self, delegate: &mut dyn PipViewControllerDelegate) {
        self.playing = false;
        delegate.pip_action_stop(self);
    }

    /// Dispatches a PiP relative seek action (`pipAction:skipInterval:`) to `delegate`.
    pub fn dispatch_skip_interval(
        &mut self,
        delegate: &mut dyn PipViewControllerDelegate,
        interval: NsTimeInterval,
    ) {
        delegate.pip_action_skip_interval(self, interval);
    }
}

/// Pure-Rust trait mirroring Objective-C `@protocol PIPViewControllerDelegate <NSObject>`.
///
/// All methods in the upstream Objective-C protocol are `@optional` and therefore
/// provide sensible default implementations here (`pip_should_close` defaults
/// to `true`; notification and action callbacks default to no-ops).
pub trait PipViewControllerDelegate {
    /// Asks the delegate whether the Picture-in-Picture window should close
    /// (`- (BOOL)pipShouldClose:(PIPViewController *)pip`).
    fn pip_should_close(&mut self, _pip: &mut PipViewController) -> bool {
        true
    }

    /// Notifies the delegate that Picture-in-Picture is about to close
    /// (`- (void)pipWillClose:(PIPViewController *)pip`).
    fn pip_will_close(&mut self, _pip: &mut PipViewController) {}

    /// Notifies the delegate that Picture-in-Picture has finished closing
    /// (`- (void)pipDidClose:(PIPViewController *)pip`).
    fn pip_did_close(&mut self, _pip: &mut PipViewController) {}

    /// Tells the delegate to start or resume playback
    /// (`- (void)pipActionPlay:(PIPViewController *)pip`).
    fn pip_action_play(&mut self, _pip: &mut PipViewController) {}

    /// Tells the delegate to pause playback
    /// (`- (void)pipActionPause:(PIPViewController *)pip`).
    fn pip_action_pause(&mut self, _pip: &mut PipViewController) {}

    /// Tells the delegate to stop playback
    /// (`- (void)pipActionStop:(PIPViewController *)pip`).
    fn pip_action_stop(&mut self, _pip: &mut PipViewController) {}

    /// Tells the delegate to skip playback by `interval` seconds
    /// (`- (void)pipAction:(PIPViewController *)pip skipInterval:(NSTimeInterval)interval`).
    fn pip_action_skip_interval(&mut self, _pip: &mut PipViewController, _interval: NsTimeInterval) {
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DefaultDelegate;
    impl PipViewControllerDelegate for DefaultDelegate {}

    struct VetoCloseDelegate;
    impl PipViewControllerDelegate for VetoCloseDelegate {
        fn pip_should_close(&mut self, _pip: &mut PipViewController) -> bool {
            false
        }
    }

    #[derive(Default)]
    struct RecordingDelegate {
        events: Vec<&'static str>,
        skipped_ticks: Vec<VlcTick>,
    }

    impl PipViewControllerDelegate for RecordingDelegate {
        fn pip_should_close(&mut self, _pip: &mut PipViewController) -> bool {
            self.events.push("should_close");
            true
        }

        fn pip_will_close(&mut self, pip: &mut PipViewController) {
            self.events.push("will_close");
            pip.replacement_window_id = Some(42);
            pip.replacement_rect = PipRect::new(10.0, 20.0, 1280.0, 720.0);
        }

        fn pip_did_close(&mut self, _pip: &mut PipViewController) {
            self.events.push("did_close");
        }

        fn pip_action_play(&mut self, _pip: &mut PipViewController) {
            self.events.push("play");
        }

        fn pip_action_pause(&mut self, _pip: &mut PipViewController) {
            self.events.push("pause");
        }

        fn pip_action_stop(&mut self, _pip: &mut PipViewController) {
            self.events.push("stop");
        }

        fn pip_action_skip_interval(
            &mut self,
            _pip: &mut PipViewController,
            interval: NsTimeInterval,
        ) {
            self.events.push("skip");
            self.skipped_ticks.push(vlc_tick_from_time_interval(interval));
        }
    }

    #[test]
    fn optional_defaults_allow_close_and_actions() {
        let mut pip = PipViewController::new();
        let mut delegate = DefaultDelegate;

        pip.present();
        pip.dispatch_play(&mut delegate);
        assert!(pip.playing);

        assert!(pip.request_close(&mut delegate));
        assert!(!pip.playing);
        assert_eq!(pip.lifecycle_state, PipLifecycleState::Closed);
    }

    #[test]
    fn vetoed_close_keeps_presented_state() {
        let mut pip = PipViewController::new();
        let mut delegate = VetoCloseDelegate;

        pip.present();
        pip.playing = true;

        assert!(!pip.request_close(&mut delegate));
        assert!(pip.playing);
        assert_eq!(pip.lifecycle_state, PipLifecycleState::Presented);
    }

    #[test]
    fn close_sequence_invokes_callbacks_in_order_and_updates_replacement_geometry() {
        let mut pip = PipViewController::new();
        let mut delegate = RecordingDelegate::default();

        pip.present();
        assert!(pip.request_close(&mut delegate));

        assert_eq!(delegate.events, vec!["should_close", "will_close", "did_close"]);
        assert_eq!(pip.replacement_window_id, Some(42));
        assert_eq!(pip.replacement_rect, PipRect::new(10.0, 20.0, 1280.0, 720.0));
        assert_eq!(pip.lifecycle_state, PipLifecycleState::Closed);
    }

    #[test]
    fn playback_actions_and_skip_interval_tick_conversion() {
        let mut pip = PipViewController::new();
        let mut delegate = RecordingDelegate::default();

        pip.dispatch_play(&mut delegate);
        assert!(pip.playing);

        pip.dispatch_skip_interval(&mut delegate, 15.0);
        pip.dispatch_skip_interval(&mut delegate, -10.5);

        pip.dispatch_pause(&mut delegate);
        assert!(!pip.playing);

        pip.dispatch_play(&mut delegate);
        pip.dispatch_stop(&mut delegate);
        assert!(!pip.playing);

        assert_eq!(delegate.events, vec!["play", "skip", "skip", "pause", "play", "stop"]);
        assert_eq!(
            delegate.skipped_ticks,
            vec![vlc_tick_from_sec(15), -vlc_tick_from_ms(10_500)]
        );
        assert_eq!(vlc_tick_from_time_interval(f64::NAN), VLC_TICK_INVALID);
        assert_eq!(vlc_tick_from_time_interval(f64::INFINITY), VlcTick::MAX);
        assert_eq!(vlc_tick_from_time_interval(f64::NEG_INFINITY), VlcTick::MIN);
    }
}
