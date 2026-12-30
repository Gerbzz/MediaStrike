//! Pure-Rust port of `modules/gui/macosx/windows/controlsbar/VLCSubtitlesPopoverController.h`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/windows/controlsbar/VLCSubtitlesPopoverController.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Declares `VlcSubtitlesPopoverController`, a specialized playback-settings
//! popover controller for subtitle (`EsCategory::Spu`) controls, inheriting the
//! base interface contract of `VLCPlaybackSettingsPopoverController`.

use crate::prelude::*;

/// Upstream Objective-C class name declared by this header.
pub const SUBTITLES_POPOVER_CLASS_NAME: &str = "VLCSubtitlesPopoverController";

/// Upstream Objective-C superclass imported from `VLCPlaybackSettingsPopoverController.h`.
pub const SUBTITLES_POPOVER_SUPERCLASS_NAME: &str = "VLCPlaybackSettingsPopoverController";

/// Elementary stream category handled by `VlcSubtitlesPopoverController` (`SPU_ES`).
pub const SUBTITLES_DELAY_CATEGORY: EsCategory = EsCategory::Spu;

/// Presentation lifecycle state for a controls-bar popover.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PopoverPresentationState {
    /// Popover is closed / not currently displayed.
    #[default]
    Hidden,
    /// Popover has been prepared relative to an anchor view, prior to display.
    Prepared,
    /// Popover is currently presented on screen.
    Visible,
}

/// Anchor view reference passed to `prepareForPopover:relativeToView:` and
/// `showPopover:relativeToView:`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct PopoverAnchor {
    pub view_id: String,
}

impl PopoverAnchor {
    /// Creates a validated anchor view identifier.
    pub fn new(view_id: impl Into<String>) -> VlcResult<Self> {
        let view_id = view_id.into();
        if view_id.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "popover anchor view_id must not be empty".to_owned(),
            ));
        }
        Ok(Self { view_id })
    }
}

/// Popover attachment context owned by the controller.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PopoverContext {
    pub popover_id: Option<String>,
    pub anchor: Option<PopoverAnchor>,
    pub state: PopoverPresentationState,
}

/// Inherited interface contract from `VLCPlaybackSettingsPopoverController.h`
/// that `VlcSubtitlesPopoverController` specializes.
pub trait PlaybackSettingsPopoverController {
    /// Returns the elementary stream category whose delay/settings this popover controls.
    fn delay_category(&self) -> EsCategory;

    /// Returns `true` when the popover is currently visible (`isPopoverVisible`).
    fn is_popover_visible(&self) -> bool;

    /// Prepares the popover for presentation relative to `anchor`
    /// (`prepareForPopover:relativeToView:`).
    fn prepare_for_popover(&mut self, popover_id: &str, anchor: PopoverAnchor) -> VlcResult<()>;

    /// Shows the popover relative to `anchor` (`showPopover:relativeToView:`).
    fn show_popover(&mut self, popover_id: &str, anchor: PopoverAnchor) -> VlcResult<()>;

    /// Closes the popover and clears active presentation state.
    fn close_popover(&mut self);

    /// Refreshes popover controls from the bound player controller state (`refresh`).
    fn refresh(&mut self);
}

/// Pure-Rust representation of
/// `@interface VLCSubtitlesPopoverController : VLCPlaybackSettingsPopoverController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcSubtitlesPopoverController {
    player_controller_id: String,
    popover: PopoverContext,
    refresh_count: u64,
}

impl VlcSubtitlesPopoverController {
    /// Designated initializer mirroring `initWithPlayerController:`.
    pub fn init_with_player_controller(player_controller_id: impl Into<String>) -> VlcResult<Self> {
        let player_controller_id = player_controller_id.into();
        if player_controller_id.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "player_controller_id must not be empty".to_owned(),
            ));
        }
        Ok(Self {
            player_controller_id,
            popover: PopoverContext::default(),
            refresh_count: 0,
        })
    }

    /// Returns the bound player controller identifier (`playerController`).
    pub fn player_controller(&self) -> &str {
        &self.player_controller_id
    }

    /// Returns the currently attached popover identifier, if any (`popover`).
    pub fn popover(&self) -> Option<&str> {
        self.popover.popover_id.as_deref()
    }

    /// Returns the current anchor view, if any (`anchor`).
    pub fn anchor(&self) -> Option<&PopoverAnchor> {
        self.popover.anchor.as_ref()
    }

    /// Returns the current popover presentation state.
    pub fn presentation_state(&self) -> PopoverPresentationState {
        self.popover.state
    }

    /// Returns the number of times `refresh` has been invoked on this controller.
    pub fn refresh_count(&self) -> u64 {
        self.refresh_count
    }

    /// Handles a playback-change notification (`playbackChanged:`) by refreshing when visible.
    pub fn playback_changed(&mut self) {
        if self.is_popover_visible() {
            self.refresh();
        }
    }
}

impl Default for VlcSubtitlesPopoverController {
    fn default() -> Self {
        Self {
            player_controller_id: "default-player-controller".to_owned(),
            popover: PopoverContext::default(),
            refresh_count: 0,
        }
    }
}

impl PlaybackSettingsPopoverController for VlcSubtitlesPopoverController {
    fn delay_category(&self) -> EsCategory {
        SUBTITLES_DELAY_CATEGORY
    }

    fn is_popover_visible(&self) -> bool {
        self.popover.state == PopoverPresentationState::Visible
    }

    fn prepare_for_popover(&mut self, popover_id: &str, anchor: PopoverAnchor) -> VlcResult<()> {
        if popover_id.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "popover_id must not be empty".to_owned(),
            ));
        }
        self.popover = PopoverContext {
            popover_id: Some(popover_id.to_owned()),
            anchor: Some(anchor),
            state: PopoverPresentationState::Prepared,
        };
        Ok(())
    }

    fn show_popover(&mut self, popover_id: &str, anchor: PopoverAnchor) -> VlcResult<()> {
        self.prepare_for_popover(popover_id, anchor)?;
        self.popover.state = PopoverPresentationState::Visible;
        self.refresh();
        Ok(())
    }

    fn close_popover(&mut self) {
        self.popover.state = PopoverPresentationState::Hidden;
        self.popover.popover_id = None;
        self.popover.anchor = None;
    }

    fn refresh(&mut self) {
        self.refresh_count = self.refresh_count.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_class_metadata_and_delay_category() {
        assert_eq!(
            SUBTITLES_POPOVER_CLASS_NAME,
            "VLCSubtitlesPopoverController"
        );
        assert_eq!(
            SUBTITLES_POPOVER_SUPERCLASS_NAME,
            "VLCPlaybackSettingsPopoverController"
        );
        assert_eq!(SUBTITLES_DELAY_CATEGORY, EsCategory::Spu);

        let controller = VlcSubtitlesPopoverController::default();
        assert_eq!(controller.delay_category(), EsCategory::Spu);
        assert!(!controller.is_popover_visible());
        assert_eq!(controller.presentation_state(), PopoverPresentationState::Hidden);
    }

    #[test]
    fn test_validation_rejects_empty_identifiers() {
        assert!(matches!(
            VlcSubtitlesPopoverController::init_with_player_controller(""),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcSubtitlesPopoverController::init_with_player_controller("   "),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            PopoverAnchor::new(""),
            Err(VlcError::InvalidArg(_))
        ));

        let mut controller =
            VlcSubtitlesPopoverController::init_with_player_controller("main-player").unwrap();
        let anchor = PopoverAnchor::new("subtitles-btn").unwrap();
        assert!(matches!(
            controller.prepare_for_popover("  ", anchor),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_popover_lifecycle_prepare_show_close() {
        let mut controller =
            VlcSubtitlesPopoverController::init_with_player_controller("player-1").unwrap();
        let anchor = PopoverAnchor::new("subtitles-button").unwrap();

        controller
            .prepare_for_popover("subtitles-popover", anchor.clone())
            .unwrap();
        assert_eq!(
            controller.presentation_state(),
            PopoverPresentationState::Prepared
        );
        assert!(!controller.is_popover_visible());
        assert_eq!(controller.popover(), Some("subtitles-popover"));
        assert_eq!(controller.anchor(), Some(&anchor));
        assert_eq!(controller.refresh_count(), 0);

        controller
            .show_popover("subtitles-popover", anchor.clone())
            .unwrap();
        assert_eq!(
            controller.presentation_state(),
            PopoverPresentationState::Visible
        );
        assert!(controller.is_popover_visible());
        assert_eq!(controller.refresh_count(), 1);

        controller.close_popover();
        assert_eq!(
            controller.presentation_state(),
            PopoverPresentationState::Hidden
        );
        assert!(!controller.is_popover_visible());
        assert_eq!(controller.popover(), None);
        assert_eq!(controller.anchor(), None);
    }

    #[test]
    fn test_playback_changed_refreshes_only_when_visible() {
        let mut controller =
            VlcSubtitlesPopoverController::init_with_player_controller("player-2").unwrap();
        let anchor = PopoverAnchor::new("controls-bar-sub-btn").unwrap();

        controller.playback_changed();
        assert_eq!(controller.refresh_count(), 0);

        controller.prepare_for_popover("pop-1", anchor.clone()).unwrap();
        controller.playback_changed();
        assert_eq!(controller.refresh_count(), 0);

        controller.show_popover("pop-1", anchor).unwrap();
        assert_eq!(controller.refresh_count(), 1);
        controller.playback_changed();
        assert_eq!(controller.refresh_count(), 2);
    }
}
