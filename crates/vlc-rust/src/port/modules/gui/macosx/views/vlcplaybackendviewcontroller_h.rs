//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/views/VLCPlaybackEndViewController.h`
//!
//! Copyright (C) 2025 VLC authors and VideoLAN
//! Original author: Claudio Cambra <developer@claudiocambra.com>
//! Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//! Ported for MediaStrike (`vlc-rust`, LGPL-2.1-or-later / GPL-2.0-or-later provenance).

use crate::prelude::*;

/// User defaults key controlling whether the playback-end overlay is enabled.
///
/// Upstream symbol: `VLCPlaybackEndViewEnabledKey`.
pub const VLC_PLAYBACK_END_VIEW_ENABLED_KEY: &str = "VLCPlaybackEndViewEnabledKey";

/// Notification posted when the user chooses (or times out) to return to the library.
///
/// Upstream symbol: `VLCPlaybackEndViewReturnToLibraryNotificationName`.
pub const VLC_PLAYBACK_END_VIEW_RETURN_TO_LIBRARY_NOTIFICATION_NAME: &str =
    "VLCPlaybackEndViewReturnToLibrary";

/// Notification posted when the playback-end view requests to be hidden.
///
/// Upstream symbol: `VLCPlaybackEndViewHideNotificationName`.
pub const VLC_PLAYBACK_END_VIEW_HIDE_NOTIFICATION_NAME: &str = "VLCPlaybackEndViewRequestHide";

/// Default countdown duration before automatic action (`10` seconds).
pub const VLC_PLAYBACK_END_TIMEOUT_TICKS: VlcTick = vlc_tick_from_sec(10);

/// Default countdown refresh cadence (`100` milliseconds).
pub const VLC_PLAYBACK_END_UPDATE_INTERVAL_TICKS: VlcTick = vlc_tick_from_ms(100);

/// Actions dispatched by the playback-end view controls.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlaybackEndAction {
    ReturnToLibrary,
    RestartPlayQueue,
    PlayNextItem,
}

/// Notifications emitted by [`VlcPlaybackEndViewController`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlaybackEndNotification {
    ReturnToLibrary,
    Hide,
}

impl PlaybackEndNotification {
    /// Returns the upstream Cocoa notification name string.
    pub const fn name(self) -> &'static str {
        match self {
            Self::ReturnToLibrary => VLC_PLAYBACK_END_VIEW_RETURN_TO_LIBRARY_NOTIFICATION_NAME,
            Self::Hide => VLC_PLAYBACK_END_VIEW_HIDE_NOTIFICATION_NAME,
        }
    }
}

/// Pure-Rust representation of an `NSTextField` outlet.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TextFieldOutlet {
    pub string_value: String,
    pub hidden: bool,
}

impl TextFieldOutlet {
    /// Creates a visible text field outlet initialized with `string_value`.
    pub fn new(string_value: impl Into<String>) -> Self {
        Self {
            string_value: string_value.into(),
            hidden: false,
        }
    }
}

/// Pure-Rust representation of an `NSButton` outlet.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ButtonOutlet {
    pub string_value: String,
    pub hidden: bool,
    pub action: Option<PlaybackEndAction>,
}

impl ButtonOutlet {
    /// Creates a visible button outlet bound to an optional [`PlaybackEndAction`].
    pub fn new(string_value: impl Into<String>, action: Option<PlaybackEndAction>) -> Self {
        Self {
            string_value: string_value.into(),
            hidden: false,
            action,
        }
    }
}

/// Pure-Rust state representing the readonly `NSTimer *countdownTimer` property.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CountdownTimerState {
    pub active: bool,
    pub repeats: bool,
    pub interval_ticks: VlcTick,
    pub started_at_ticks: VlcTick,
    pub deadline_ticks: VlcTick,
}

impl Default for CountdownTimerState {
    fn default() -> Self {
        Self {
            active: false,
            repeats: true,
            interval_ticks: VLC_PLAYBACK_END_UPDATE_INTERVAL_TICKS,
            started_at_ticks: VLC_TICK_INVALID,
            deadline_ticks: VLC_TICK_INVALID,
        }
    }
}

impl CountdownTimerState {
    /// Invalidates the countdown timer, stopping future updates.
    pub fn invalidate(&mut self) {
        self.active = false;
    }

    /// Returns whether the timer is currently scheduled and active.
    pub const fn is_valid(&self) -> bool {
        self.active
    }

    /// Returns the remaining time in ticks at `now_ticks`, clamped to zero.
    pub const fn remaining_ticks(&self, now_ticks: VlcTick) -> VlcTick {
        if !self.active || now_ticks == VLC_TICK_INVALID || self.deadline_ticks <= now_ticks {
            0
        } else {
            self.deadline_ticks.saturating_sub(now_ticks)
        }
    }
}

/// Pure-Rust port of `@interface VLCPlaybackEndViewController : NSViewController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcPlaybackEndViewController {
    pub large_title_label: TextFieldOutlet,
    pub countdown_label: TextFieldOutlet,
    pub return_to_library_button: ButtonOutlet,
    pub restart_play_queue_button: ButtonOutlet,
    pub play_next_item_button: ButtonOutlet,
    hide_library_controls: bool,
    countdown_timer: CountdownTimerState,
    next_item_title: Option<String>,
    notifications: Vec<PlaybackEndNotification>,
}

impl Default for VlcPlaybackEndViewController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPlaybackEndViewController {
    /// Creates a new [`VlcPlaybackEndViewController`] with default outlet labels and bindings.
    pub fn new() -> Self {
        let mut play_next_item_button =
            ButtonOutlet::new("Play next item", Some(PlaybackEndAction::PlayNextItem));
        play_next_item_button.hidden = true;

        Self {
            large_title_label: TextFieldOutlet::new("Reached the end of the play queue"),
            countdown_label: TextFieldOutlet::new(""),
            return_to_library_button: ButtonOutlet::new(
                "Return to library",
                Some(PlaybackEndAction::ReturnToLibrary),
            ),
            restart_play_queue_button: ButtonOutlet::new(
                "Restart play queue",
                Some(PlaybackEndAction::RestartPlayQueue),
            ),
            play_next_item_button,
            hide_library_controls: false,
            countdown_timer: CountdownTimerState::default(),
            next_item_title: None,
            notifications: Vec::new(),
        }
    }

    /// Returns whether library-related controls (`countdownLabel`, `returnToLibraryButton`) are hidden.
    pub const fn hide_library_controls(&self) -> bool {
        self.hide_library_controls
    }

    /// Sets `hideLibraryControls` and synchronizes outlet visibility matching `-setHideLibraryControls:`.
    pub fn set_hide_library_controls(&mut self, hide_library_controls: bool) {
        if self.hide_library_controls == hide_library_controls {
            return;
        }
        self.hide_library_controls = hide_library_controls;
        self.countdown_label.hidden = hide_library_controls;
        self.return_to_library_button.hidden = hide_library_controls;
    }

    /// Readonly access to `countdownTimer`.
    pub const fn countdown_timer(&self) -> &CountdownTimerState {
        &self.countdown_timer
    }

    /// Sets or clears the resolved next-item title and updates `playNextItemButton` visibility.
    pub fn set_next_item_title(&mut self, title: Option<String>) {
        self.play_next_item_button.hidden = title.is_none();
        self.next_item_title = title;
    }

    /// Returns the currently resolved next-item title, if any.
    pub fn next_item_title(&self) -> Option<&str> {
        self.next_item_title.as_deref()
    }

    /// Drains notifications emitted by controller actions.
    pub fn take_notifications(&mut self) -> Vec<PlaybackEndNotification> {
        std::mem::take(&mut self.notifications)
    }

    /// Starts the playback-end countdown from [`VLC_TICK_0`] (`- (void)startCountdown`).
    pub fn start_countdown(&mut self) {
        let _ = self.start_countdown_at(VLC_TICK_0);
    }

    /// Starts or restarts the playback-end countdown anchored at `now_ticks`.
    pub fn start_countdown_at(&mut self, now_ticks: VlcTick) -> VlcResult<()> {
        if now_ticks == VLC_TICK_INVALID {
            return Err(VlcError::InvalidArg(
                "start_countdown_at requires a valid VlcTick".to_owned(),
            ));
        }

        self.countdown_timer.invalidate();
        self.play_next_item_button.hidden = self.next_item_title.is_none();
        self.countdown_timer = CountdownTimerState {
            active: true,
            repeats: true,
            interval_ticks: VLC_PLAYBACK_END_UPDATE_INTERVAL_TICKS,
            started_at_ticks: now_ticks,
            deadline_ticks: now_ticks.saturating_add(VLC_PLAYBACK_END_TIMEOUT_TICKS),
        };
        self.update_countdown_label(now_ticks);
        Ok(())
    }

    /// Advances the countdown state to `now_ticks` and executes the timeout action if expired.
    pub fn tick_at(&mut self, now_ticks: VlcTick) -> VlcResult<Option<PlaybackEndAction>> {
        if now_ticks == VLC_TICK_INVALID {
            return Err(VlcError::InvalidArg(
                "tick_at requires a valid VlcTick".to_owned(),
            ));
        }
        if !self.countdown_timer.is_valid() {
            return Ok(None);
        }

        if now_ticks >= self.countdown_timer.deadline_ticks {
            if self.next_item_title.is_some() {
                self.play_next_item();
                return Ok(Some(PlaybackEndAction::PlayNextItem));
            }
            self.return_to_library();
            return Ok(Some(PlaybackEndAction::ReturnToLibrary));
        }

        self.update_countdown_label(now_ticks);
        Ok(None)
    }

    /// Stops the countdown and requests returning to the media library.
    pub fn return_to_library(&mut self) {
        self.countdown_timer.invalidate();
        self.notifications.push(PlaybackEndNotification::ReturnToLibrary);
        self.notifications.push(PlaybackEndNotification::Hide);
    }

    /// Stops the countdown and requests hiding the view while restarting the play queue.
    pub fn restart_play_queue(&mut self) {
        self.countdown_timer.invalidate();
        self.notifications.push(PlaybackEndNotification::Hide);
    }

    /// Stops the countdown and requests hiding the view if a next item is queued.
    pub fn play_next_item(&mut self) {
        self.countdown_timer.invalidate();
        if self.next_item_title.is_none() {
            return;
        }
        self.notifications.push(PlaybackEndNotification::Hide);
    }

    fn update_countdown_label(&mut self, now_ticks: VlcTick) {
        let remaining_ms = ms_from_vlc_tick(self.countdown_timer.remaining_ticks(now_ticks));
        let remaining_secs = (remaining_ms + 999) / 1_000;
        let label = match &self.next_item_title {
            Some(title) => format!("Playing {title} in {remaining_secs}s"),
            None => format!("Returning to library in {remaining_secs}s"),
        };
        self.countdown_label.string_value = label;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_upstream_identifiers() {
        assert_eq!(VLC_PLAYBACK_END_VIEW_ENABLED_KEY, "VLCPlaybackEndViewEnabledKey");
        assert_eq!(
            VLC_PLAYBACK_END_VIEW_RETURN_TO_LIBRARY_NOTIFICATION_NAME,
            "VLCPlaybackEndViewReturnToLibrary"
        );
        assert_eq!(
            VLC_PLAYBACK_END_VIEW_HIDE_NOTIFICATION_NAME,
            "VLCPlaybackEndViewRequestHide"
        );
        assert_eq!(
            PlaybackEndNotification::ReturnToLibrary.name(),
            VLC_PLAYBACK_END_VIEW_RETURN_TO_LIBRARY_NOTIFICATION_NAME
        );
        assert_eq!(
            PlaybackEndNotification::Hide.name(),
            VLC_PLAYBACK_END_VIEW_HIDE_NOTIFICATION_NAME
        );
    }

    #[test]
    fn hide_library_controls_syncs_outlet_visibility() {
        let mut controller = VlcPlaybackEndViewController::new();
        assert!(!controller.hide_library_controls());
        assert!(!controller.countdown_label.hidden);
        assert!(!controller.return_to_library_button.hidden);

        controller.set_hide_library_controls(true);
        assert!(controller.hide_library_controls());
        assert!(controller.countdown_label.hidden);
        assert!(controller.return_to_library_button.hidden);

        controller.set_hide_library_controls(false);
        assert!(!controller.hide_library_controls());
        assert!(!controller.countdown_label.hidden);
        assert!(!controller.return_to_library_button.hidden);
    }

    #[test]
    fn countdown_without_next_item_returns_to_library_on_timeout() {
        let mut controller = VlcPlaybackEndViewController::new();
        controller.start_countdown();
        assert!(controller.countdown_timer().is_valid());
        assert!(controller.play_next_item_button.hidden);
        assert_eq!(controller.countdown_label.string_value, "Returning to library in 10s");

        let mid_tick = VLC_TICK_0 + vlc_tick_from_sec(4);
        assert_eq!(controller.tick_at(mid_tick).unwrap(), None);
        assert_eq!(controller.countdown_label.string_value, "Returning to library in 6s");

        let end_tick = VLC_TICK_0 + VLC_PLAYBACK_END_TIMEOUT_TICKS;
        assert_eq!(
            controller.tick_at(end_tick).unwrap(),
            Some(PlaybackEndAction::ReturnToLibrary)
        );
        assert!(!controller.countdown_timer().is_valid());
        assert_eq!(
            controller.take_notifications(),
            vec![
                PlaybackEndNotification::ReturnToLibrary,
                PlaybackEndNotification::Hide,
            ]
        );
    }

    #[test]
    fn countdown_with_next_item_plays_next_and_rejects_invalid_tick() {
        let mut controller = VlcPlaybackEndViewController::new();
        assert!(controller.start_countdown_at(VLC_TICK_INVALID).is_err());
        assert!(controller.tick_at(VLC_TICK_INVALID).is_err());

        controller.set_next_item_title(Some("Episode 02".to_owned()));
        assert!(!controller.play_next_item_button.hidden);

        let t0 = vlc_tick_from_sec(100);
        controller.start_countdown_at(t0).unwrap();
        assert_eq!(controller.countdown_label.string_value, "Playing Episode 02 in 10s");

        let expired = t0 + VLC_PLAYBACK_END_TIMEOUT_TICKS;
        assert_eq!(
            controller.tick_at(expired).unwrap(),
            Some(PlaybackEndAction::PlayNextItem)
        );
        assert!(!controller.countdown_timer().is_valid());
        assert_eq!(
            controller.take_notifications(),
            vec![PlaybackEndNotification::Hide]
        );
    }
}
