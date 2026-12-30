//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/windows/controlsbar/VLCVideoPopoverController.h`.
//!
//! Upstream provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Upstream Objective-C interface:
//! ```objc
//! @interface VLCVideoPopoverController : VLCPlaybackSettingsPopoverController
//! @end
//! ```
//!
//! This module faithfully models `VLCVideoPopoverController` and its inherited
//! `VLCPlaybackSettingsPopoverController` contract in self-contained safe Rust.

use crate::prelude::*;

/// Elementary stream category associated with the video settings popover.
pub const VLC_VIDEO_POPOVER_CATEGORY: EsCategory = EsCategory::Video;

/// Lightweight handle identifying a `VLCPlayerController` instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlayerControllerHandle(pub u64);

/// Lightweight handle identifying an `NSPopover` presentation target.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PopoverHandle(pub u64);

/// Lightweight handle identifying an `NSView` anchor target.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ViewAnchorHandle(pub u64);

/// Lightweight handle identifying a `vout_thread_t` video output instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VideoOutputHandle(pub u64);

/// Playback change notification passed to `playbackChanged:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaybackNotification {
    /// Notification name (for example, media or track state changed).
    pub name: String,
    /// Optional active video output attached at the time of notification.
    pub video_output: Option<VideoOutputHandle>,
}

impl PlaybackNotification {
    /// Creates a new playback notification with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            video_output: None,
        }
    }

    /// Attaches an active video output handle to this notification.
    pub fn with_video_output(mut self, video_output: Option<VideoOutputHandle>) -> Self {
        self.video_output = video_output;
        self
    }
}

/// Shared state inherited from `VLCPlaybackSettingsPopoverController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaybackSettingsPopoverState {
    player_controller: PlayerControllerHandle,
    popover: Option<PopoverHandle>,
    anchor: Option<ViewAnchorHandle>,
    popover_visible: bool,
    video_output: Option<VideoOutputHandle>,
    refresh_count: u64,
    last_notification: Option<String>,
}

impl PlaybackSettingsPopoverState {
    /// Initializes popover state for the given player controller (`initWithPlayerController:`).
    pub fn new(player_controller: PlayerControllerHandle) -> VlcResult<Self> {
        if player_controller.0 == 0 {
            return Err(VlcError::InvalidArg(
                "player_controller handle must be non-zero".to_string(),
            ));
        }
        Ok(Self {
            player_controller,
            popover: None,
            anchor: None,
            popover_visible: false,
            video_output: None,
            refresh_count: 0,
            last_notification: None,
        })
    }

    /// Returns the associated player controller handle (`playerController`).
    pub fn player_controller(&self) -> PlayerControllerHandle {
        self.player_controller
    }

    /// Returns the bound popover handle (`popover`), if any.
    pub fn popover(&self) -> Option<PopoverHandle> {
        self.popover
    }

    /// Returns the anchor view handle (`anchor`), if any.
    pub fn anchor(&self) -> Option<ViewAnchorHandle> {
        self.anchor
    }

    /// Returns whether the popover is currently visible (`isPopoverVisible`).
    pub fn is_popover_visible(&self) -> bool {
        self.popover_visible
    }

    /// Returns the active video output handle (`videoOutput`), if any.
    pub fn video_output(&self) -> Option<VideoOutputHandle> {
        self.video_output
    }

    /// Sets the active video output handle.
    pub fn set_video_output(&mut self, video_output: Option<VideoOutputHandle>) {
        self.video_output = video_output;
    }

    /// Returns the number of times `refresh` has been invoked.
    pub fn refresh_count(&self) -> u64 {
        self.refresh_count
    }

    /// Returns the most recent notification name processed by `playbackChanged:`.
    pub fn last_notification(&self) -> Option<&str> {
        self.last_notification.as_deref()
    }
}

/// Contract corresponding to `VLCPlaybackSettingsPopoverController`,
/// inherited by `VLCVideoPopoverController`.
pub trait PlaybackSettingsPopover {
    /// Returns the associated player controller handle.
    fn player_controller(&self) -> PlayerControllerHandle;

    /// Returns the bound popover handle, if any.
    fn popover(&self) -> Option<PopoverHandle>;

    /// Returns the anchor view handle, if any.
    fn anchor(&self) -> Option<ViewAnchorHandle>;

    /// Returns whether the popover is currently visible.
    fn is_popover_visible(&self) -> bool;

    /// Prepares the popover and anchor view prior to display (`prepareForPopover:relativeToView:`).
    fn prepare_for_popover(
        &mut self,
        popover: PopoverHandle,
        anchor: ViewAnchorHandle,
    ) -> VlcResult<()>;

    /// Prepares and shows the popover relative to `anchor` (`showPopover:relativeToView:`).
    fn show_popover(
        &mut self,
        popover: PopoverHandle,
        anchor: ViewAnchorHandle,
    ) -> VlcResult<()>;

    /// Dismisses the currently visible popover.
    fn close_popover(&mut self);

    /// Refreshes popover UI state from the underlying player/vout.
    fn refresh(&mut self);

    /// Handles a player state change notification (`playbackChanged:`).
    fn playback_changed(&mut self, notification: &PlaybackNotification);

    /// Returns the currently associated video output, if available.
    fn video_output(&self) -> Option<VideoOutputHandle>;

    /// Returns the elementary stream category for delay controls (`delayCategory`).
    fn delay_category(&self) -> EsCategory;
}

/// Rust representation of `VLCVideoPopoverController`, inheriting from
/// `VLCPlaybackSettingsPopoverController` and targeting video playback settings.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVideoPopoverController {
    base: PlaybackSettingsPopoverState,
}

impl VlcVideoPopoverController {
    /// Creates a new `VlcVideoPopoverController` bound to `player_controller`.
    pub fn new(player_controller: PlayerControllerHandle) -> VlcResult<Self> {
        Ok(Self {
            base: PlaybackSettingsPopoverState::new(player_controller)?,
        })
    }

    /// Provides read-only access to the inherited base popover state.
    pub fn base(&self) -> &PlaybackSettingsPopoverState {
        &self.base
    }

    /// Provides mutable access to the inherited base popover state.
    pub fn base_mut(&mut self) -> &mut PlaybackSettingsPopoverState {
        &mut self.base
    }

    fn validate_targets(popover: PopoverHandle, anchor: ViewAnchorHandle) -> VlcResult<()> {
        if popover.0 == 0 {
            return Err(VlcError::InvalidArg(
                "popover handle must be non-zero".to_string(),
            ));
        }
        if anchor.0 == 0 {
            return Err(VlcError::InvalidArg(
                "anchor view handle must be non-zero".to_string(),
            ));
        }
        Ok(())
    }
}

impl PlaybackSettingsPopover for VlcVideoPopoverController {
    fn player_controller(&self) -> PlayerControllerHandle {
        self.base.player_controller()
    }

    fn popover(&self) -> Option<PopoverHandle> {
        self.base.popover()
    }

    fn anchor(&self) -> Option<ViewAnchorHandle> {
        self.base.anchor()
    }

    fn is_popover_visible(&self) -> bool {
        self.base.is_popover_visible()
    }

    fn prepare_for_popover(
        &mut self,
        popover: PopoverHandle,
        anchor: ViewAnchorHandle,
    ) -> VlcResult<()> {
        Self::validate_targets(popover, anchor)?;
        self.base.popover = Some(popover);
        self.base.anchor = Some(anchor);
        self.refresh();
        Ok(())
    }

    fn show_popover(
        &mut self,
        popover: PopoverHandle,
        anchor: ViewAnchorHandle,
    ) -> VlcResult<()> {
        self.prepare_for_popover(popover, anchor)?;
        self.base.popover_visible = true;
        Ok(())
    }

    fn close_popover(&mut self) {
        self.base.popover_visible = false;
    }

    fn refresh(&mut self) {
        self.base.refresh_count = self.base.refresh_count.saturating_add(1);
    }

    fn playback_changed(&mut self, notification: &PlaybackNotification) {
        self.base.last_notification = Some(notification.name.clone());
        self.base.video_output = notification.video_output;
        if self.base.popover_visible {
            self.refresh();
        }
    }

    fn video_output(&self) -> Option<VideoOutputHandle> {
        self.base.video_output()
    }

    fn delay_category(&self) -> EsCategory {
        VLC_VIDEO_POPOVER_CATEGORY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializes_with_valid_player_and_video_category() {
        assert!(VlcVideoPopoverController::new(PlayerControllerHandle(0)).is_err());

        let controller = VlcVideoPopoverController::new(PlayerControllerHandle(42))
            .expect("non-zero player controller handle should succeed");
        assert_eq!(controller.player_controller(), PlayerControllerHandle(42));
        assert_eq!(controller.delay_category(), EsCategory::Video);
        assert!(!controller.is_popover_visible());
        assert_eq!(controller.popover(), None);
        assert_eq!(controller.anchor(), None);
    }

    #[test]
    fn prepare_show_and_close_popover_transitions() {
        let mut controller = VlcVideoPopoverController::new(PlayerControllerHandle(7)).unwrap();
        let popover = PopoverHandle(100);
        let anchor = ViewAnchorHandle(200);

        controller
            .prepare_for_popover(popover, anchor)
            .expect("prepare should succeed");
        assert_eq!(controller.popover(), Some(popover));
        assert_eq!(controller.anchor(), Some(anchor));
        assert!(!controller.is_popover_visible());
        assert_eq!(controller.base().refresh_count(), 1);

        controller
            .show_popover(popover, anchor)
            .expect("show should succeed");
        assert!(controller.is_popover_visible());
        assert_eq!(controller.base().refresh_count(), 2);

        controller.close_popover();
        assert!(!controller.is_popover_visible());
    }

    #[test]
    fn rejects_invalid_popover_or_anchor_handles() {
        let mut controller = VlcVideoPopoverController::new(PlayerControllerHandle(1)).unwrap();

        let err_popover = controller
            .show_popover(PopoverHandle(0), ViewAnchorHandle(10))
            .unwrap_err();
        assert!(matches!(err_popover, VlcError::InvalidArg(_)));

        let err_anchor = controller
            .prepare_for_popover(PopoverHandle(10), ViewAnchorHandle(0))
            .unwrap_err();
        assert!(matches!(err_anchor, VlcError::InvalidArg(_)));
        assert!(!controller.is_popover_visible());
    }

    #[test]
    fn playback_changed_updates_vout_and_refreshes_when_visible() {
        let mut controller = VlcVideoPopoverController::new(PlayerControllerHandle(9)).unwrap();
        let hidden_note = PlaybackNotification::new("VLCPlayerStateChanged")
            .with_video_output(Some(VideoOutputHandle(55)));
        controller.playback_changed(&hidden_note);
        assert_eq!(controller.video_output(), Some(VideoOutputHandle(55)));
        assert_eq!(controller.base().refresh_count(), 0);
        assert_eq!(
            controller.base().last_notification(),
            Some("VLCPlayerStateChanged")
        );

        controller
            .show_popover(PopoverHandle(11), ViewAnchorHandle(22))
            .unwrap();
        let count_after_show = controller.base().refresh_count();
        let visible_note = PlaybackNotification::new("VLCPlayerTrackListChanged")
            .with_video_output(Some(VideoOutputHandle(56)));
        controller.playback_changed(&visible_note);
        assert_eq!(controller.video_output(), Some(VideoOutputHandle(56)));
        assert_eq!(controller.base().refresh_count(), count_after_show + 1);
    }
}
