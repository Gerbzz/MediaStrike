//! Pure-Rust port of `videolan/vlc` header
//! `modules/gui/macosx/os-integration/VLCRemoteControlService.h`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/os-integration/VLCRemoteControlService.h`
//! - Copyright (C) 2017, 2018 VLC authors and VideoLAN
//! - Authors: Carola Nitz <nitz.carola # gmail.com>,
//!            Felix Paul Kühne <fkuehne # videolan.org>
//! - License: GPL-2.0-or-later (within `videolan/vlc` LGPL-2.1-or-later / GPL-2.0-or-later tree)
//!
//! Declares the pure-Rust representation of the `VLCRemoteControlService`
//! Objective-C interface (`@interface VLCRemoteControlService : NSObject`),
//! exposing `subscribeToRemoteCommands` and `unsubscribeFromRemoteCommands`
//! along with deterministic `MPRemoteCommandCenter` / `MPNowPlayingInfoCenter`
//! state models for macOS media-key and Now Playing integration.

use std::collections::BTreeSet;

use crate::prelude::*;

/// Default forward skip interval in seconds (`kVLCSettingPlaybackForwardSkipLength`).
pub const DEFAULT_FORWARD_SKIP_INTERVAL_SECS: i64 = 60;

/// Default backward skip interval in seconds (`kVLCSettingPlaybackBackwardSkipLength`).
pub const DEFAULT_BACKWARD_SKIP_INTERVAL_SECS: i64 = 60;

/// Remote media commands exposed by macOS `MPRemoteCommandCenter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum RemoteCommandKind {
    /// `MPRemoteCommandCenter.playCommand`
    Play,
    /// `MPRemoteCommandCenter.pauseCommand`
    Pause,
    /// `MPRemoteCommandCenter.stopCommand`
    Stop,
    /// `MPRemoteCommandCenter.togglePlayPauseCommand`
    TogglePlayPause,
    /// `MPRemoteCommandCenter.nextTrackCommand`
    NextTrack,
    /// `MPRemoteCommandCenter.previousTrackCommand`
    PreviousTrack,
    /// `MPRemoteCommandCenter.skipForwardCommand`
    SkipForward,
    /// `MPRemoteCommandCenter.skipBackwardCommand`
    SkipBackward,
    /// `MPRemoteCommandCenter.changePlaybackPositionCommand`
    ChangePlaybackPosition,
    /// `MPRemoteCommandCenter.ratingCommand` (disabled by default)
    Rating,
    /// `MPRemoteCommandCenter.likeCommand` (disabled by default)
    Like,
    /// `MPRemoteCommandCenter.dislikeCommand` (disabled by default)
    Dislike,
    /// `MPRemoteCommandCenter.bookmarkCommand` (disabled by default)
    Bookmark,
    /// `MPRemoteCommandCenter.enableLanguageOptionCommand` (disabled by default)
    EnableLanguageOption,
    /// `MPRemoteCommandCenter.disableLanguageOptionCommand` (disabled by default)
    DisableLanguageOption,
    /// `MPRemoteCommandCenter.seekForwardCommand` (disabled by default)
    SeekForward,
    /// `MPRemoteCommandCenter.seekBackwardCommand` (disabled by default)
    SeekBackward,
    /// `MPRemoteCommandCenter.changeRepeatModeCommand`
    ChangeRepeatMode,
    /// `MPRemoteCommandCenter.changeShuffleModeCommand`
    ChangeShuffleMode,
}

/// Ordered list of remote commands handled by `VLCRemoteControlService`
/// (`RemoteCommandCenterCommandsToHandle()`).
pub const HANDLED_REMOTE_COMMANDS: [RemoteCommandKind; 9] = [
    RemoteCommandKind::Play,
    RemoteCommandKind::Pause,
    RemoteCommandKind::Stop,
    RemoteCommandKind::TogglePlayPause,
    RemoteCommandKind::NextTrack,
    RemoteCommandKind::PreviousTrack,
    RemoteCommandKind::SkipForward,
    RemoteCommandKind::SkipBackward,
    RemoteCommandKind::ChangePlaybackPosition,
];

/// Remote commands explicitly disabled when `VLCRemoteControlService` subscribes.
pub const DISABLED_REMOTE_COMMANDS: [RemoteCommandKind; 8] = [
    RemoteCommandKind::Rating,
    RemoteCommandKind::Like,
    RemoteCommandKind::Dislike,
    RemoteCommandKind::Bookmark,
    RemoteCommandKind::EnableLanguageOption,
    RemoteCommandKind::DisableLanguageOption,
    RemoteCommandKind::SeekForward,
    RemoteCommandKind::SeekBackward,
];

/// Pure-Rust representation of `MPNowPlayingInfoCenter` track metadata & timing state.
#[derive(Debug, Clone, PartialEq)]
pub struct NowPlayingInfoSnapshot {
    /// Track metadata (`title`, `artist`, `album`, `trackNumber`, etc.).
    pub metadata: VlcMeta,
    /// Total item duration (`MPMediaItemPropertyPlaybackDuration`).
    pub duration: VlcTick,
    /// Elapsed playback time (`MPNowPlayingInfoPropertyElapsedPlaybackTime`).
    pub elapsed_time: VlcTick,
    /// Normalized playback progress in `[0.0, 1.0]` (`MPNowPlayingInfoPropertyPlaybackProgress`).
    pub progress: f32,
    /// Current playback rate (`MPNowPlayingInfoPropertyPlaybackRate`).
    pub playback_rate: f32,
    /// Whether the media is treated as a live stream (`duration <= 0`).
    pub is_live_stream: bool,
}

impl Default for NowPlayingInfoSnapshot {
    fn default() -> Self {
        Self {
            metadata: VlcMeta::new(),
            duration: VLC_TICK_INVALID,
            elapsed_time: VLC_TICK_INVALID,
            progress: 0.0,
            playback_rate: 1.0,
            is_live_stream: true,
        }
    }
}

impl NowPlayingInfoSnapshot {
    /// Creates a Now Playing snapshot for the given duration and metadata.
    pub fn new(metadata: VlcMeta, duration: VlcTick) -> Self {
        Self {
            metadata,
            duration,
            elapsed_time: VLC_TICK_INVALID,
            progress: 0.0,
            playback_rate: 1.0,
            is_live_stream: duration <= 0,
        }
    }

    /// Returns elapsed playback time in whole seconds (`SEC_FROM_VLC_TICK`).
    pub const fn elapsed_secs(&self) -> i64 {
        sec_from_vlc_tick(self.elapsed_time)
    }

    /// Returns duration in whole seconds (`SEC_FROM_VLC_TICK`).
    pub const fn duration_secs(&self) -> i64 {
        sec_from_vlc_tick(self.duration)
    }
}

/// Pure-Rust representation of macOS `MPRemoteCommandCenter` subscription state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteCommandCenterState {
    /// Commands currently attached with target/action handlers.
    pub subscribed_commands: BTreeSet<RemoteCommandKind>,
    /// Commands explicitly disabled via `.enabled = NO`.
    pub disabled_commands: BTreeSet<RemoteCommandKind>,
    /// Preferred forward skip interval (`skipForwardCommand.preferredIntervals`).
    pub forward_skip_interval: VlcTick,
    /// Preferred backward skip interval (`skipBackwardCommand.preferredIntervals`).
    pub backward_skip_interval: VlcTick,
}

impl Default for RemoteCommandCenterState {
    fn default() -> Self {
        Self {
            subscribed_commands: BTreeSet::new(),
            disabled_commands: BTreeSet::new(),
            forward_skip_interval: vlc_tick_from_sec(DEFAULT_FORWARD_SKIP_INTERVAL_SECS),
            backward_skip_interval: vlc_tick_from_sec(DEFAULT_BACKWARD_SKIP_INTERVAL_SECS),
        }
    }
}

impl RemoteCommandCenterState {
    /// Returns `true` if `command` currently has an active target subscription.
    pub fn is_subscribed(&self, command: RemoteCommandKind) -> bool {
        self.subscribed_commands.contains(&command)
    }

    /// Returns `true` if `command` is enabled (not in `disabled_commands`).
    pub fn is_enabled(&self, command: RemoteCommandKind) -> bool {
        !self.disabled_commands.contains(&command)
    }

    /// Updates preferred forward and backward skip intervals, rejecting non-positive values.
    pub fn set_skip_intervals(&mut self, forward: VlcTick, backward: VlcTick) -> VlcResult<()> {
        if forward <= 0 || backward <= 0 {
            return Err(VlcError::InvalidArg(
                "skip intervals must be strictly positive".to_string(),
            ));
        }
        self.forward_skip_interval = forward;
        self.backward_skip_interval = backward;
        Ok(())
    }
}

/// Contract mirroring the Objective-C interface declared in `VLCRemoteControlService.h`.
pub trait RemoteControlService {
    /// Mirrors `- (void)subscribeToRemoteCommands;`.
    fn subscribe_to_remote_commands(&mut self);

    /// Mirrors `- (void)unsubscribeFromRemoteCommands;`.
    fn unsubscribe_from_remote_commands(&mut self);
}

/// Pure-Rust representation of `@interface VLCRemoteControlService : NSObject`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcRemoteControlService {
    subscribed: bool,
    command_center: RemoteCommandCenterState,
    now_playing_info: Option<NowPlayingInfoSnapshot>,
    subscription_generation: u64,
}

/// Upstream Objective-C symbol alias (`VLCRemoteControlService`).
pub type VLCRemoteControlService = VlcRemoteControlService;

impl Default for VlcRemoteControlService {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcRemoteControlService {
    /// Creates an unsubscribed `VLCRemoteControlService` instance (`init`).
    pub fn new() -> Self {
        Self {
            subscribed: false,
            command_center: RemoteCommandCenterState::default(),
            now_playing_info: None,
            subscription_generation: 0,
        }
    }

    /// Returns the slice of remote commands handled by `VLCRemoteControlService`.
    pub const fn handled_commands() -> &'static [RemoteCommandKind] {
        &HANDLED_REMOTE_COMMANDS
    }

    /// Returns the slice of remote commands disabled by `VLCRemoteControlService`.
    pub const fn disabled_commands() -> &'static [RemoteCommandKind] {
        &DISABLED_REMOTE_COMMANDS
    }

    /// Subscribes to macOS remote control commands (`- (void)subscribeToRemoteCommands;`).
    pub fn subscribe_to_remote_commands(&mut self) {
        self.command_center.disabled_commands.clear();
        for &cmd in &DISABLED_REMOTE_COMMANDS {
            self.command_center.disabled_commands.insert(cmd);
        }

        self.command_center.forward_skip_interval =
            vlc_tick_from_sec(DEFAULT_FORWARD_SKIP_INTERVAL_SECS);
        self.command_center.backward_skip_interval =
            vlc_tick_from_sec(DEFAULT_BACKWARD_SKIP_INTERVAL_SECS);

        self.command_center.subscribed_commands.clear();
        for &cmd in &HANDLED_REMOTE_COMMANDS {
            self.command_center.subscribed_commands.insert(cmd);
        }

        self.subscribed = true;
        self.subscription_generation = self.subscription_generation.saturating_add(1);
    }

    /// Unsubscribes from macOS remote control commands (`- (void)unsubscribeFromRemoteCommands;`)
    /// and clears `nowPlayingInfo`.
    pub fn unsubscribe_from_remote_commands(&mut self) {
        self.now_playing_info = None;
        for &cmd in &HANDLED_REMOTE_COMMANDS {
            self.command_center.subscribed_commands.remove(&cmd);
        }
        self.subscribed = false;
    }

    /// Returns `true` when currently subscribed to remote commands.
    pub const fn is_subscribed(&self) -> bool {
        self.subscribed
    }

    /// Returns how many times `subscribe_to_remote_commands` has been activated.
    pub const fn subscription_generation(&self) -> u64 {
        self.subscription_generation
    }

    /// Returns the current `MPRemoteCommandCenter` state.
    pub const fn command_center(&self) -> &RemoteCommandCenterState {
        &self.command_center
    }

    /// Returns a mutable reference to the `MPRemoteCommandCenter` state.
    pub fn command_center_mut(&mut self) -> &mut RemoteCommandCenterState {
        &mut self.command_center
    }

    /// Returns the active Now Playing info snapshot, if any.
    pub const fn now_playing_info(&self) -> Option<&NowPlayingInfoSnapshot> {
        self.now_playing_info.as_ref()
    }

    /// Updates or clears the Now Playing info snapshot.
    pub fn set_now_playing_info(&mut self, info: Option<NowPlayingInfoSnapshot>) {
        self.now_playing_info = info;
    }

    /// Returns `true` if `command` is currently subscribed.
    pub fn is_command_subscribed(&self, command: RemoteCommandKind) -> bool {
        self.command_center.is_subscribed(command)
    }

    /// Returns `true` if `command` is enabled in the command center.
    pub fn is_command_enabled(&self, command: RemoteCommandKind) -> bool {
        self.command_center.is_enabled(command)
    }
}

impl RemoteControlService for VlcRemoteControlService {
    fn subscribe_to_remote_commands(&mut self) {
        VlcRemoteControlService::subscribe_to_remote_commands(self);
    }

    fn unsubscribe_from_remote_commands(&mut self) {
        VlcRemoteControlService::unsubscribe_from_remote_commands(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_service_starts_unsubscribed_with_standard_skip_intervals() {
        let service = VLCRemoteControlService::new();
        assert!(!service.is_subscribed());
        assert_eq!(service.subscription_generation(), 0);
        assert!(service.now_playing_info().is_none());
        assert_eq!(
            service.command_center().forward_skip_interval,
            vlc_tick_from_sec(60)
        );
        assert_eq!(
            service.command_center().backward_skip_interval,
            vlc_tick_from_sec(60)
        );
        assert!(service.command_center().subscribed_commands.is_empty());
    }

    #[test]
    fn subscribe_configures_handled_and_disabled_commands() {
        let mut service = VlcRemoteControlService::new();
        service.subscribe_to_remote_commands();

        assert!(service.is_subscribed());
        assert_eq!(service.subscription_generation(), 1);
        for &cmd in VlcRemoteControlService::handled_commands() {
            assert!(service.is_command_subscribed(cmd));
            assert!(service.is_command_enabled(cmd));
        }
        for &cmd in VlcRemoteControlService::disabled_commands() {
            assert!(!service.is_command_subscribed(cmd));
            assert!(!service.is_command_enabled(cmd));
        }
    }

    #[test]
    fn unsubscribe_clears_now_playing_info_and_command_targets() {
        let mut service = VlcRemoteControlService::new();
        service.subscribe_to_remote_commands();

        let mut meta = VlcMeta::new();
        meta.set("title", "Sample Track");
        let mut info = NowPlayingInfoSnapshot::new(meta, vlc_tick_from_sec(180));
        info.elapsed_time = vlc_tick_from_sec(45);
        assert_eq!(info.duration_secs(), 180);
        assert_eq!(info.elapsed_secs(), 45);
        assert!(!info.is_live_stream);

        service.set_now_playing_info(Some(info));
        assert!(service.now_playing_info().is_some());

        RemoteControlService::unsubscribe_from_remote_commands(&mut service);
        assert!(!service.is_subscribed());
        assert!(service.now_playing_info().is_none());
        assert!(service.command_center().subscribed_commands.is_empty());
    }

    #[test]
    fn skip_interval_validation_rejects_non_positive_ticks() {
        let mut service = VlcRemoteControlService::new();
        assert!(matches!(
            service.command_center_mut().set_skip_intervals(0, vlc_tick_from_sec(30)),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            service.command_center_mut().set_skip_intervals(vlc_tick_from_sec(30), -5),
            Err(VlcError::InvalidArg(_))
        ));

        service
            .command_center_mut()
            .set_skip_intervals(vlc_tick_from_sec(15), vlc_tick_from_sec(30))
            .expect("positive skip intervals");
        assert_eq!(
            service.command_center().forward_skip_interval,
            vlc_tick_from_sec(15)
        );
        assert_eq!(
            service.command_center().backward_skip_interval,
            vlc_tick_from_sec(30)
        );
    }
}
